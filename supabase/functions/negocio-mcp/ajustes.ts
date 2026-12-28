// Mi negocio por el conector: los datos del estudio, la facturación, las formas de cobro, los espacios
// y la biblioteca de archivos, con las mismas reglas que las apps (`schwarck-core/src/negocio.rs`,
// `spaces.rs` y `formas_view.rs`).
//
// Lo que no hace, a propósito:
// - No cambia los datos de una forma de cobro que ya existe ni elige cuál sale por defecto: son las
//   cuentas a las que pagan los clientes, y eso solo lo toca el dueño en la app.
// - No cambia la moneda principal, de la que dependen todas las cuentas.
// - No quita espacios: se archivan.

import { ICONS, crmId, has, json, list, money, norm, nowIso, reply, round2, store, str, text } from './comun.ts';
import { BLOCK_PROPS, bloques } from './bloques.ts';
import type { Conn, Ctx, Row, Tool } from './comun.ts';
import { billingProfileFor } from './ventas.ts';

/** `METHODS` del escritorio: clave, nombre y los datos que pide cada forma de cobro. */
const METHODS: Record<string, [string, string, string[]]> = {
  transferencia: ['transfer', 'Transferencia bancaria', ['Banco', 'Titular', 'RIF / NIF', 'Cuenta / IBAN']],
  pago_movil: ['pagomovil', 'Pago Móvil', ['Banco', 'Cédula o RIF', 'Teléfono']],
  stripe: ['stripe', 'Stripe', ['Enlace o cuenta']],
  tarjeta: ['card', 'Tarjeta de crédito', ['Pasarela', 'Instrucciones']],
  paypal: ['paypal', 'PayPal', ['Correo']],
  zelle: ['zelle', 'Zelle', ['Titular', 'Correo o teléfono']],
  binance: ['binance', 'Binance Pay', ['Pay ID', 'Usuario o correo']],
  usdt: ['usdt', 'USDT en red', ['Red', 'Dirección']],
  cripto: ['crypto', 'Criptomonedas', ['Moneda / Red', 'Dirección']],
  wise: ['wise', 'Wise', ['Titular', 'Correo', 'IBAN o cuenta']],
  revolut: ['revolut', 'Revolut', ['Titular', 'Revtag o IBAN']],
  efectivo: ['cash', 'Efectivo', []],
  cheque: ['check', 'Cheque', ['A nombre de', 'Instrucciones']],
  otro: ['other', 'Otro', ['Detalle']],
};
/** La letra de la marca (`portal::FONTS`) y los tipos de sección de la biblioteca (`LIB_CATEGORIES`). */
const FONTS = ['inter', 'dm-sans', 'poppins', 'montserrat', 'outfit', 'space-grotesk', 'nunito', 'playfair', 'fraunces'];
const LIB_CATEGORIES = ['Términos', 'Pagos', 'Entrega', 'Garantía', 'Legal', 'Otros'];
const methodLabel = (key: unknown) => Object.values(METHODS).find((m) => m[0] === key)?.[1] ?? 'Otro';
/** `SPACE_COLORS`. */
const COLORS: Row = { azul: 'blue', verde: 'green', turquesa: 'teal', ambar: 'amber', morado: 'purple', rosa: 'pink', naranja: 'orange', gris: 'gray' };
const colorName = (key: unknown) => Object.keys(COLORS).find((k) => COLORS[k] === key) ?? 'gris';

/** Los campos de texto de los ajustes: cómo se piden, su clave y su tope. */
const TEXTS: Record<string, [string, number]> = {
  nombre: ['name', 120], frase: ['tagline', 200], sector: ['industry', 120], desde: ['founded', 4], firma: ['signature', 120], rif: ['taxId', 40], correo: ['email', 200], telefono: ['phone', 40], web: ['website', 200], direccion: ['address', 400],
  impuesto_nombre: ['taxLabel', 40], nota_al_pie: ['notes', 4000], terminos: ['terms', 8000],
};
const SOCIALS = ['instagram', 'linkedin', 'whatsapp', 'github', 'facebook', 'telegram'];

const SETTINGS_PROPS: Row = {
  nombre: { type: 'string', description: 'El nombre o la razón social. Sale en los documentos.' },
  frase: { type: 'string', description: 'La frase que dice qué hace el negocio.' },
  sector: { type: 'string' },
  desde: { type: 'string', description: 'El año en que empezó.' },
  firma: { type: 'string', description: 'El nombre que sale firmado al pie.' },
  rif: { type: 'string', description: 'Su RIF, cédula o NIF. Sale en los documentos.' },
  correo: { type: 'string' },
  telefono: { type: 'string' },
  web: { type: 'string' },
  direccion: { type: 'string', description: 'Sale en los documentos.' },
  redes: { type: 'object', properties: Object.fromEntries(SOCIALS.map((k) => [k, { type: 'string' }])), additionalProperties: false, description: 'Solo las que mandes; vacía la quita.' },
  tarifa: { type: 'number', description: 'Lo que vale la hora, en la moneda principal.' },
  dias_para_pagar: { type: 'number', description: 'Cuándo vence una factura nueva, de 0 a 365 días.' },
  dias_de_validez: { type: 'number', description: 'Cuánto vale una cotización nueva, de 0 a 365 días.' },
  impuesto_automatico: { type: 'boolean', description: 'Si las facturas y cotizaciones nuevas llevan el impuesto solas.' },
  impuesto_nombre: { type: 'string', description: 'IVA, IGV…' },
  impuesto_tasa: { type: 'number', description: 'En %, de 0 a 100.' },
  nota_al_pie: { type: 'string', description: 'Sale al pie de cada documento nuevo.' },
  terminos: { type: 'string', description: 'Los términos y condiciones de cada documento nuevo. Vacío, no se añaden.' },
  voz: { type: 'string', description: 'Cómo habla la marca del estudio.' },
  pautas: { type: 'string', description: 'Sus pautas de diseño.' },
  colores: { type: 'array', maxItems: 8, items: { type: 'object', properties: { nombre: { type: 'string', description: 'Principal, Secundario, Acento, Fondo, Texto…' }, color: { type: 'string', description: '#rrggbb' } }, required: ['color'], additionalProperties: false }, description: 'La paleta del estudio, en orden. Sustituye a la de antes.' },
  letra_titulos: { type: 'string', enum: FONTS },
  letra_textos: { type: 'string', enum: FONTS },
};
const SPACE_PROPS: Row = {
  clave: { type: 'string', description: 'De 2 a 4 letras o números, empezando por letra (GTC).' },
  nombre: { type: 'string', description: 'Máx. 80.' },
  dentro_de: { type: 'string', description: 'El espacio del que es una subdivisión: su clave. Vacío, ninguno.' },
  grupo: { type: 'string', description: 'Para ver varios juntos (por ejemplo, las empresas de un mismo cliente).' },
  color: { type: 'string', enum: Object.keys(COLORS) },
  icono: { type: 'string', enum: ICONS, description: 'Un icono para reconocerlo en la app.' },
  moneda: { type: 'string', enum: ['USD', 'EUR', 'USDT', 'VES'], description: 'La de su tarifa y su presupuesto.' },
  factura: { type: 'boolean', description: 'Si se factura desde la app. En false solo lleva tareas y horas, como GTC.' },
  interno: { type: 'boolean', description: 'Si es trabajo propio del estudio.' },
  tarifa: { type: ['number', 'null'], description: 'Su tarifa por hora, si no es la del negocio.' },
  presupuesto_mensual: { type: 'number', description: 'El tope de gasto del mes; 0, sin presupuesto.' },
  cliente: { type: 'string', description: 'A quién se factura lo de este espacio: su id, su correo o su nombre.' },
  datos_fiscales: {
    type: 'object',
    properties: { razon_social: { type: 'string' }, rif: { type: 'string' }, direccion: { type: 'string' }, correo: { type: 'string' } },
    additionalProperties: false,
    description: 'Con qué datos de su cliente factura este espacio, si el cliente tiene varias empresas. Pide el permiso de escribir clientes. Solo cambia lo que mandes.',
  },
  archivado: { type: 'boolean', description: 'Archivado deja de salir en los menús; lo suyo no se pierde.' },
};
const FILE_KINDS: Row = { imagen: 'image/', video: 'video/', audio: 'audio/', pdf: 'application/pdf' };
const FILE_OWNERS: Row = { biblioteca: '', marcas: 'crm_brands', publicaciones: 'crm_posts', catalogo: 'crm_catalog', gastos: 'crm_expenses', paginas: 'crm_pages', documentos: 'crm_docs' };

export const AJUSTES_TOOLS: Tool[] = [
  { name: 'ver_ajustes', scopes: ['ajustes:leer'], annotations: { readOnlyHint: true }, description: 'Los datos del negocio: quién es, cómo factura (tarifa, vencimientos, impuesto, notas y términos), la voz de su marca y sus formas de cobro. Dice qué falta por completar.', inputSchema: { type: 'object', properties: {}, additionalProperties: false } },
  { name: 'editar_ajustes', scopes: ['ajustes:escribir'], description: 'Cambia los datos del negocio o de su facturación: solo lo que mandes. Cambia los documentos nuevos, no los que ya existen. La moneda principal se cambia en la app; el logo se sube con subir_archivo (para = logo_negocio).', inputSchema: { type: 'object', properties: { cambios: { type: 'object', properties: SETTINGS_PROPS, additionalProperties: false } }, required: ['cambios'], additionalProperties: false } },
  {
    name: 'crear_forma_de_cobro',
    scopes: ['ajustes:escribir'],
    description: 'Añade una forma de cobro con los datos que dé el dueño. No queda por defecto ni sale en ningún documento hasta que él la elija en la app. Las que ya existen se cambian solo en la app, porque son las cuentas a las que pagan los clientes.',
    inputSchema: {
      type: 'object',
      properties: {
        metodo: { type: 'string', enum: Object.keys(METHODS) },
        nombre: { type: 'string', description: 'Cómo se llama, si no es el nombre del método (máx. 80).' },
        datos: { type: 'array', maxItems: 12, items: { type: 'object', properties: { dato: { type: 'string', description: 'Banco, Titular, Teléfono…' }, valor: { type: 'string' } }, required: ['dato', 'valor'], additionalProperties: false } },
        enlace: { type: 'string', description: 'Un enlace de pago, https://…' },
      },
      required: ['metodo'],
      additionalProperties: false,
    },
  },
  { name: 'ver_biblioteca', scopes: ['ajustes:leer', 'documentos:leer'], annotations: { readOnlyHint: true }, description: 'La biblioteca de Mi negocio: las secciones (términos, garantía…) y los bloques de propuesta guardados, y las plantillas de documento del dueño. Míralas antes de redactar unas condiciones.', inputSchema: { type: 'object', properties: {}, additionalProperties: false } },
  {
    name: 'guardar_en_biblioteca',
    scopes: ['ajustes:escribir'],
    description: 'Guarda en la biblioteca una sección (titulo y texto) o un bloque de propuesta (bloque), o cambia uno con su id. Los documentos que ya los llevan no cambian. Se quitan en la app.',
    inputSchema: { type: 'object', properties: { id: { type: 'string', description: 'Para cambiarlo (mira ver_biblioteca). Sin él, se crea.' }, titulo: { type: 'string', description: 'Su nombre (máx. 160).' }, texto: { type: 'string', description: 'Una sección: su texto (máx. 8000).' }, categoria: { type: 'string', enum: LIB_CATEGORIES }, bloque: BLOCK_PROPS }, required: ['titulo'], additionalProperties: false },
  },
];
export const ESPACIOS_TOOLS: Tool[] = [
  { name: 'ver_espacios', scopes: ['espacios:leer'], annotations: { readOnlyHint: true }, description: 'Los espacios del estudio (los frentes de trabajo), con su clave, grupo, cliente, si facturan, su tarifa, su presupuesto del mes y sus datos fiscales.', inputSchema: { type: 'object', properties: { archivados: { type: 'boolean', description: 'true para ver también los archivados.' } }, additionalProperties: false } },
  { name: 'guardar_espacio', scopes: ['espacios:escribir'], description: 'Crea un espacio (con clave y nombre) o cambia uno (con espacio): solo lo que mandes. Una subdivisión nueva hereda lo de su espacio. No se quitan: se archivan.', inputSchema: { type: 'object', properties: { espacio: { type: 'string', description: 'Para cambiarlo: su clave, su nombre o su id.' }, datos: { type: 'object', properties: SPACE_PROPS, additionalProperties: false } }, required: ['datos'], additionalProperties: false } },
];
export const ARCHIVOS_TOOLS: Tool[] = [
  { name: 'ver_archivos', scopes: ['archivos:leer'], annotations: { readOnlyHint: true }, description: 'Los archivos guardados (hasta 200, lo último primero), con su tipo, su tamaño y de dónde son. Con id da un enlace para abrir ese archivo durante una hora.', inputSchema: { type: 'object', properties: { id: { type: 'string', description: 'El id de un archivo, para abrirlo.' }, buscar: { type: 'string', description: 'En su nombre.' }, tipo: { type: 'string', enum: Object.keys(FILE_KINDS) }, de: { type: 'string', enum: Object.keys(FILE_OWNERS), description: 'biblioteca: los sueltos de Mi negocio › Archivos.' } }, additionalProperties: false } },
];
export const AJUSTES_SCOPE_TEXT: Record<string, string> = { 'ajustes:leer': 'ver los datos del negocio', 'ajustes:escribir': 'cambiar los datos del negocio', 'espacios:leer': 'ver los espacios', 'espacios:escribir': 'cambiar los espacios' };

export function ajustes(ctx: Ctx) {
  const fail = ctx.fail;
  const { load, loadSpaces, settings, push, upsert, find, findSpace, amount, currency, option, changes, origin } = store(ctx);
  const { whole, toBlocks, blockView } = bloques(ctx);
  const saveSettings = (next: Row) => push([{ table: 'crm_settings', op: 'upsert', id: 'default', row: { id: 'default', data: { ...next, updatedAt: nowIso() } } }]);

  const httpsLink = (v: unknown, max = 300): string => {
    const link = text(v, max);
    if (link && !/^https:\/\/\S+$/i.test(link)) throw fail(`«${link}» tiene que ser un enlace https://…`);
    return link;
  };
  function days(v: unknown, what: string): number {
    const n = Math.round(Number(v));
    if (v === null || v === '' || !Number.isFinite(n) || n < 0 || n > 365) throw fail(`${what} va de 0 a 365 días.`);
    return n;
  }
  const payView = (t: Row) => ({ id: t.id, nombre: str(t.name).trim() || methodLabel(t.method), metodo: methodLabel(t.method), datos: list(t.fields).filter((f) => f.value).map((f) => ({ dato: f.label, valor: f.value })), enlace: t.link || null, por_defecto: t.isDefault === true });

  /** El espacio y todo lo que cuelga de él. */
  const withDescendants = (spaces: Row[], id: string): string[] => {
    const out = [id];
    for (let i = 0; i < out.length; i += 1) for (const s of spaces) if (s.parentId === out[i] && !out.includes(s.id)) out.push(s.id);
    return out;
  };

  async function run(name: string, args: Row, conn: Conn): Promise<Row | null> {
    switch (name) {
      case 'ver_ajustes': {
        const [s, pays] = await Promise.all([settings(), load('crm_paytemplates')]);
        const t = (k: string) => str(s[k]).trim() || null;
        const missing = [['logo', s.logo], ['nombre', s.name], ['frase', s.tagline], ['RIF o NIF', s.taxId], ['correo', s.email], ['teléfono', s.phone], ['dirección', s.address], ['colores', list(s.brand?.colors).length], ['tipografía', s.brand?.headingFont], ['forma de cobro', pays.length]].filter(([, v]) => !v).map(([k]) => k);
        return json({
          negocio: { nombre: t('name'), frase: t('tagline'), sector: t('industry'), desde: s.founded ? String(s.founded) : null, firma: t('signature'), rif: t('taxId'), correo: t('email'), telefono: t('phone'), web: t('website'), direccion: t('address'), redes: s.social ?? {} },
          facturacion: {
            moneda_principal: str(s.currency) || 'USD', tarifa: Number(s.hourlyRate) || 0, dias_para_pagar: s.dueDays == null ? null : Number(s.dueDays) || 0, dias_de_validez: s.quoteDays == null ? null : Number(s.quoteDays) || 0,
            impuesto_automatico: s.autoTax === true, impuesto_nombre: t('taxLabel') ?? 'IVA', impuesto_tasa: s.taxRate == null || s.taxRate === '' ? 16 : Number(s.taxRate) || 0, nota_al_pie: t('notes'), terminos: t('terms'),
          },
          marca: { voz: str(s.brand?.voice) || null, pautas: str(s.brand?.guidelines) || null, colores: list(s.brand?.colors).map((c) => ({ nombre: c.name, color: c.hex })), letra_titulos: str(s.brand?.headingFont) || null, letra_textos: str(s.brand?.bodyFont) || null, tiene_logo: !!s.logo, documentos: list(s.brand?.files).map((f) => f.name) },
          formas_de_cobro: pays.map(payView), falta: missing,
        });
      }
      case 'editar_ajustes': {
        const c = changes(args);
        const next: Row = { ...(await settings()) };
        for (const [k, [key, max]] of Object.entries(TEXTS)) if (has(c, k)) next[key] = text(c[k] == null ? '' : String(c[k]), max);
        if (has(c, 'nombre') && !next.name) throw fail('El negocio no puede quedarse sin nombre.');
        if (next.email && has(c, 'correo') && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(next.email)) throw fail(`«${c.correo}» no es un correo.`);
        if (next.founded && has(c, 'desde') && !/^(19|20)\d{2}$/.test(next.founded)) throw fail(`«${c.desde}» no es un año.`);
        if (has(c, 'redes')) next.social = { ...(next.social ?? {}), ...Object.fromEntries(SOCIALS.filter((k) => has(c.redes ?? {}, k)).map((k) => [k, text(c.redes[k], 200)])) };
        if (has(c, 'tarifa')) next.hourlyRate = amount(c.tarifa, 'La tarifa');
        if (has(c, 'dias_para_pagar')) next.dueDays = days(c.dias_para_pagar, 'El plazo para pagar');
        if (has(c, 'dias_de_validez')) next.quoteDays = days(c.dias_de_validez, 'La validez');
        if (has(c, 'impuesto_automatico')) next.autoTax = c.impuesto_automatico === true;
        if (has(c, 'impuesto_tasa')) {
          next.taxRate = amount(c.impuesto_tasa, 'La tasa');
          if (next.taxRate > 100) throw fail('La tasa no pasa del 100 %.');
        }
        if (has(c, 'voz') || has(c, 'pautas')) next.brand = { ...(next.brand ?? {}), ...(has(c, 'voz') ? { voice: text(c.voz, 2000) } : {}), ...(has(c, 'pautas') ? { guidelines: text(c.pautas, 4000) } : {}) };
        if (has(c, 'colores')) {
          const before = list(next.brand?.colors);
          const colors = list(c.colores).slice(0, 8).map((x) => {
            if (!/^#[0-9a-fA-F]{6}$/.test(str(x?.color))) throw fail(`El color «${str(x?.color)}» tiene que ir como #00b8d4.`);
            const hex = x.color.toLowerCase();
            return { id: str(before.find((b) => norm(b.hex) === hex)?.id) || crmId('col'), name: text(x.nombre, 40), hex };
          });
          next.brand = { ...(next.brand ?? {}), colors };
        }
        for (const [k, key] of [['letra_titulos', 'headingFont'], ['letra_textos', 'bodyFont']] as const) {
          if (!has(c, k)) continue;
          if (!FONTS.includes(c[k])) throw fail(`La letra tiene que ser: ${FONTS.join(', ')}.`);
          next.brand = { ...(next.brand ?? {}), [key]: c[k] };
        }
        await saveSettings(next);
        return reply(`Guardado: ${Object.keys(c).join(', ')}. Vale para los documentos nuevos; los que ya existen no cambian.`);
      }
      case 'ver_biblioteca': {
        const s = await settings();
        const kind: Row = { invoice: 'factura', quote: 'cotizacion', proposal: 'propuesta' };
        return json({
          secciones: list(s.sections).map((x) => ({ id: x.id, titulo: str(x.title), categoria: str(x.category) || 'Otros', texto: str(x.body) })),
          bloques: list(s.savedBlocks).map((x) => ({ id: x.id, titulo: str(x.label), bloque: blockView(x.block ?? {}) })),
          plantillas: list(s.savedTemplates).map((x) => ({ id: x.id, nombre: str(x.label), tipo: kind[str(x.docType)] ?? 'cualquiera', lineas: list(x.payload?.items).length, bloques: list(x.payload?.blocks).length, secciones: list(x.payload?.sections).map((y) => str(y.title)) })),
        });
      }
      case 'guardar_en_biblioteca': {
        const s = await settings();
        const title = whole(args.titulo, 160, 'El título');
        if (!title) throw fail('Ponle un título.');
        const key = args.bloque ? 'savedBlocks' : 'sections';
        const all = list(s[key]);
        const at = args.id ? all.findIndex((x) => x.id === args.id) : -1;
        if (args.id && at < 0) throw fail(`No hay ${args.bloque ? 'ningún bloque guardado' : 'ninguna sección'} con ese id.`);
        const nameKey = args.bloque ? 'label' : 'title';
        const twin = all.find((x, i) => i !== at && norm(x[nameKey]) === norm(title));
        if (twin) throw fail(`Ya está «${title}» en la biblioteca (id ${twin.id}): cámbialo con su id.`);
        const id = at >= 0 ? all[at].id : crmId('lib');
        let entry: Row;
        if (args.bloque) {
          const prev = at >= 0 ? [all[at].block ?? {}] : [];
          const [made] = await toBlocks([args.bloque], prev, false);
          if (made.kind === 'pricing') throw fail('El bloque de precio no se guarda: sale de cada propuesta.');
          const { id: _i, ...block } = made;
          entry = { id, label: title, block };
        } else {
          if (args.categoria !== undefined && !LIB_CATEGORIES.includes(args.categoria)) throw fail(`La categoría tiene que ser: ${LIB_CATEGORIES.join(', ')}.`);
          const body = args.texto === undefined && at >= 0 ? str(all[at].body) : whole(args.texto, 8000, 'El texto');
          if (!body) throw fail('Le falta el texto.');
          entry = { id, title, body, category: args.categoria ?? (at >= 0 ? str(all[at].category) : 'Otros') };
        }
        await saveSettings({ ...s, [key]: at >= 0 ? all.map((x, i) => (i === at ? entry : x)) : [...all, entry] });
        return reply(`${at >= 0 ? 'Cambiado' : 'Guardado'} en la biblioteca: «${title}» · id ${id}.`);
      }
      case 'crear_forma_de_cobro': {
        const [method, label, asks] = option(METHODS, args.metodo, 'El método') as [string, string, string[]];
        const fields = list(args.datos).map((f) => ({ label: text(f?.dato, 60), value: text(f?.valor, 200) })).filter((f) => f.label && f.value);
        const link = httpsLink(args.enlace);
        if (!fields.length && !link && asks.length) throw fail(`Faltan sus datos: ${asks.join(', ')}.`);
        const pays = await load('crm_paytemplates');
        const title = text(args.nombre, 80) || label;
        if (pays.some((p) => norm(str(p.name).trim() || methodLabel(p.method)) === norm(title))) throw fail(`Ya hay una forma de cobro «${title}»: para cambiarla, en la app (Negocio › Formas de cobro).`);
        const t: Row = { id: crmId('pay'), name: title, method, fields, link, isDefault: false, ...origin(conn), createdAt: nowIso(), updatedAt: nowIso() };
        await push([upsert('crm_paytemplates', t)]);
        return reply(`Añadida: ${title}${fields.length ? ` (${fields.map((f) => `${f.label}: ${f.value}`).join(', ')})` : ''} · id ${t.id}. Todavía no sale en las facturas: el dueño la elige, o la pone por defecto, en Negocio › Formas de cobro. Conviene que revise ahí los datos.`);
      }
      case 'ver_espacios': {
        const [spaces, customers] = await Promise.all([loadSpaces(), load('crm_customers')]);
        const rows = spaces.filter((s) => args.archivados === true || !s.archived).sort((a, b) => (Number(a.order) || 0) - (Number(b.order) || 0) || str(a.name).localeCompare(str(b.name), 'es'));
        return json(rows.map((s) => {
          const c = customers.find((x) => s.customerId && x.id === s.customerId);
          const b = c ? billingProfileFor(s, c) : null;
          return {
            id: s.id, clave: s.key, nombre: s.name, grupo: s.group || null, dentro_de: spaces.find((x) => x.id === s.parentId)?.key ?? null, color: colorName(s.color), icono: str(s.icon).startsWith('i:') ? s.icon.slice(2) : null, factura: s.invoicing !== false, interno: s.internal === true,
            moneda: s.currency || null, tarifa: s.rate ?? null, presupuesto_mensual: Number(s.monthlyBudget) || 0, cliente: c ? c.company || c.name : null,
            datos_fiscales: b ? { razon_social: b.legalName || null, rif: b.taxId || null, direccion: b.address || null, correo: b.email || null } : null, archivado: s.archived === true,
          };
        }));
      }
      case 'guardar_espacio': {
        const d = args.datos ?? {};
        if (!Object.keys(d).length) throw fail('No mandaste ningún dato.');
        const spaces = await loadSpaces();
        const prev = args.espacio ? findSpace(spaces, args.espacio) : null;
        const parent = d.dentro_de ? findSpace(spaces, d.dentro_de) : null;
        // Uno nuevo dentro de otro hereda lo suyo (`Space::child_of`).
        const s: Row = prev
          ? { ...prev }
          : { id: crmId('spc'), color: 'gray', group: '', order: Math.max(0, ...spaces.map((x) => Number(x.order) || 0)) + 1, invoicing: true, internal: false, currency: 'USD', rate: null, monthlyBudget: 0, customerId: '', billingProfileId: '', archived: false, ...(parent ? { color: parent.color, group: parent.group, order: parent.order, invoicing: parent.invoicing, internal: parent.internal, currency: parent.currency, rate: parent.rate ?? null, customerId: parent.customerId, billingProfileId: parent.billingProfileId } : {}), ...origin(conn), createdAt: nowIso() };
        if (!prev || has(d, 'nombre')) s.name = text(d.nombre, 80);
        if (!prev || has(d, 'clave')) s.key = String(d.clave ?? '').trim().toUpperCase();
        if (!s.name) throw fail('Ponle un nombre al espacio.');
        if (!/^[A-Z][A-Z0-9]{1,3}$/.test(s.key)) throw fail('La clave va de 2 a 4 letras o números y empieza por letra (por ejemplo GTC).');
        if (spaces.some((x) => x.id !== s.id && norm(x.key) === norm(s.key))) throw fail(`Ya hay un espacio con la clave ${s.key}.`);
        if (has(d, 'dentro_de')) {
          if (parent && prev && withDescendants(spaces, prev.id).includes(parent.id)) throw fail('No puede ir dentro de sí mismo ni de una de sus subdivisiones.');
          s.parentId = parent?.id ?? '';
        }
        if (has(d, 'grupo')) s.group = text(d.grupo, 80);
        if (has(d, 'color')) s.color = option(COLORS, d.color, 'El color');
        if (has(d, 'icono')) s.icon = ICONS.includes(d.icono) ? `i:${d.icono}` : '';
        if (has(d, 'moneda')) s.currency = currency(d.moneda);
        if (has(d, 'factura')) s.invoicing = d.factura === true;
        if (has(d, 'interno')) s.internal = d.interno === true;
        if (has(d, 'tarifa')) s.rate = d.tarifa === null ? null : amount(d.tarifa, 'La tarifa') || null;
        if (has(d, 'presupuesto_mensual')) s.monthlyBudget = amount(d.presupuesto_mensual, 'El presupuesto');
        if (has(d, 'archivado')) s.archived = d.archivado === true;
        const customers = has(d, 'cliente') || has(d, 'datos_fiscales') ? await load('crm_customers') : [];
        if (has(d, 'cliente')) s.customerId = d.cliente ? find(customers, d.cliente, 'cliente').id : '';
        s.updatedAt = nowIso();
        const ops = [upsert('crm_spaces', s)];
        if (has(d, 'datos_fiscales')) {
          // Van en la ficha de su cliente (`space_save_billing`).
          ctx.need(conn, 'clientes:escribir');
          const c = customers.find((x) => s.customerId && x.id === s.customerId);
          if (!c) throw fail('Para poner datos fiscales, el espacio necesita su cliente.');
          const f = d.datos_fiscales ?? {};
          const profiles = list(c.billingProfiles).map((b) => ({ ...b }));
          let b = profiles.find((x) => x.spaceId === s.id) ?? profiles.find((x) => s.billingProfileId && x.id === s.billingProfileId && !x.spaceId);
          if (!b) profiles.push((b = { id: crmId('bp'), legalName: '', taxId: '', address: '', email: '' }));
          Object.assign(b, { spaceId: s.id, label: s.name });
          for (const [k, key, max] of [['razon_social', 'legalName', 160], ['rif', 'taxId', 40], ['direccion', 'address', 400], ['correo', 'email', 200]] as const) if (has(f, k)) b[key] = text(f[k], max);
          if (b.email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(b.email)) throw fail(`«${b.email}» no es un correo.`);
          // Sin ningún dato propio, el espacio vuelve a facturar con los del cliente.
          if (![b.legalName, b.taxId, b.address, b.email].some((v) => str(v))) b.spaceId = '';
          ops.push(upsert('crm_customers', { ...c, billingProfiles: profiles, updatedAt: nowIso() }));
        }
        await push(ops);
        return reply(`${prev ? 'Guardado' : 'Creado'}: ${s.key} · ${s.name}${s.archived ? ' (archivado)' : ''}${s.invoicing === false ? ' · no factura desde la app' : ''}${s.monthlyBudget ? ` · presupuesto ${money(s.monthlyBudget, s.currency || 'USD')} al mes` : ''} · id ${s.id}`);
      }
      case 'ver_archivos': {
        if (args.id) {
          const f = (await ctx.rest('crm_files', `?id=eq.${encodeURIComponent(String(args.id))}&deleted_at=is.null&select=id,bucket,path,name,mime,size_bytes,created_at`))[0];
          if (!f || f.bucket !== 'negocio') throw fail('No hay ningún archivo con ese id.');
          return json({ id: f.id, nombre: f.name, tipo: f.mime, kb: Math.round(Number(f.size_bytes) / 1000), subido: str(f.created_at).slice(0, 10), enlace: await ctx.signed(`storage://negocio/${f.path}`) });
        }
        const prefix = args.tipo ? option(FILE_KINDS, args.tipo, 'El tipo') : '';
        const owner = args.de ? option(FILE_OWNERS, args.de, '«de»') : null;
        const k = norm(args.buscar);
        const all: Row[] = await ctx.rest('crm_files', `?bucket=eq.negocio&deleted_at=is.null&select=id,name,mime,size_bytes,owner_table,created_at&order=created_at.desc&limit=1000`);
        const rows = all.filter((f) => (!prefix || str(f.mime).startsWith(prefix)) && (owner === null || str(f.owner_table) === owner) && (!k || norm(f.name).includes(k)));
        const from = (f: Row) => Object.keys(FILE_OWNERS).find((key) => FILE_OWNERS[key] === str(f.owner_table)) ?? 'otra ficha';
        return reply(rows.length ? `${rows.length} archivos:\n${rows.slice(0, 200).map((f) => `${str(f.created_at).slice(0, 10)} · ${f.name} · ${f.mime} · ${round2(Number(f.size_bytes) / 1_000_000)} MB · ${from(f)} · id ${f.id}`).join('\n')}` : 'No hay archivos con eso.');
      }
      case 'borrar': {
        if (args.tipo !== 'archivo') return null;
        if (args.confirmado !== true) throw fail('Solo se borra si el dueño lo pidió y lo confirmó: entonces manda confirmado = true.');
        ctx.need(conn, 'archivos:escribir');
        const f = (await ctx.rest('crm_files', `?id=eq.${encodeURIComponent(String(args.id ?? ''))}&deleted_at=is.null&select=id,name,owner_table`))[0];
        if (!f) throw fail('No hay ningún archivo con ese id.');
        if (f.owner_table) throw fail('Ese archivo es de una ficha: se quita desde ella con quitar_archivo.');
        await ctx.rest('crm_files', `?id=eq.${encodeURIComponent(f.id)}`, { method: 'PATCH', body: { deleted_at: nowIso() } });
        return reply(`Quitado «${f.name}» de la biblioteca. Sigue guardado en Supabase por si hay que recuperarlo.`);
      }
    }
    return null;
  }

  return { run };
}
