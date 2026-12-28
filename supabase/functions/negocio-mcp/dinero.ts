// Dinero por el conector: gastos con su recibo, proveedores, categorías y cómo va el mes, con las
// mismas reglas que las apps (`schwarck-core/src/dinero.rs`):
// - Un gasto en otra moneda lleva la tasa del día para pasarlo a la principal; sin ella no cuenta en
//   las sumas, y se dice.
// - El proveedor se crea solo al nombrarlo, y se reutiliza si ya existe con ese nombre.
// - El recibo se sube con `subir_archivo` (para = recibo).

import { addDays, convert, crmId, has, json, list, money, norm, nowIso, reply, round2, store, str, text } from './comun.ts';
import type { Conn, Ctx, Row, Tool } from './comun.ts';
import { docTotals } from './ventas.ts';

/** `DEFAULT_CATEGORIES`: las que se proponen la primera vez. */
const DEFAULT_CATEGORIES: [string, string][] = [['Software y suscripciones', 'cyan'], ['Nube y servidores', 'blue'], ['Equipos', 'violet'], ['Publicidad', 'bs'], ['Servicios profesionales', 'income'], ['Oficina e internet', 'usdt'], ['Impuestos y comisiones', 'expense'], ['Otros', 'body']];
const COLORS: Row = { cian: 'cyan', azul: 'blue', violeta: 'violet', naranja: 'bs', verde: 'income', dorado: 'usdt', rojo: 'expense', gris: 'body' };
/** Cada cuánto se repite un gasto (`EXPENSE_RECURRENCE`). */
const REPEAT: Row = { unico: '', semanal: 'weekly', mensual: 'monthly', trimestral: 'quarterly', anual: 'yearly' };
const repeatName = (v: unknown) => Object.keys(REPEAT).find((k) => REPEAT[k] === str(v)) ?? 'unico';
const PERIODS = ['este_mes', 'ultimos_30_dias', 'este_ano', 'todo'];
/** Todas las fechas. */
const [ALWAYS, FOREVER] = ['0000-01-01', '9999-12-31'];

// ── Las cuentas ──

/** El gasto en la moneda principal, o null si está en otra y no tiene su tasa (`expense_base`). */
export function expenseBase(e: Row, base: string): number | null {
  const cur = str(e.currency) || base;
  if (cur === base) return Number(e.amount) || 0;
  if (e.rateBase && e.rateBase !== base) return null;
  return convert(Number(e.amount) || 0, cur, base, e.rate);
}
const counts = (d: Row) => d.type === 'invoice' && d.status !== 'draft' && d.status !== 'void';
/** Un importe de un documento en la moneda principal (`in_base`). */
function inBase(d: Row, value: number, base: string): number | null {
  const cur = str(d.currency) || base;
  if (cur === base) return value;
  return d.equiv?.currency === base ? convert(value, cur, base, d.equiv.rate) : null;
}
/** Un cobro, a la tasa del día en que entró (`payment_base`). */
function paymentBase(d: Row, p: Row, base: string): number | null {
  const cur = str(d.currency) || base;
  const value = Number(p.amount) || 0;
  return cur !== base && Number(p.rate) > 0 && p.rateBase === base ? convert(value, cur, base, p.rate) : inBase(d, value, base);
}

interface Sum {
  sum: number;
  /** Los que no se pudieron pasar a la moneda principal. */
  skipped: number;
}
const sumOf = (values: (number | null)[]): Sum => ({ sum: round2(values.reduce((s: number, v) => s + (v ?? 0), 0)), skipped: values.filter((v) => v === null).length });
const within = (date: unknown, from: string, to: string) => str(date) !== '' && str(date) >= from && str(date) <= to;
export const spent = (expenses: Row[], from: string, to: string, base: string): Sum => sumOf(expenses.filter((e) => within(e.date, from, to)).map((e) => expenseBase(e, base)));
export const collected = (docs: Row[], from: string, to: string, base: string): Sum => sumOf(docs.filter(counts).flatMap((d) => list(d.payments).filter((p) => within(p.date, from, to)).map((p) => paymentBase(d, p, base))));

const monthBack = (month: string, n: number) => {
  const t = Number(month.slice(0, 4)) * 12 + Number(month.slice(5, 7)) - 1 - n;
  return `${String(Math.floor(t / 12)).padStart(4, '0')}-${String((t % 12) + 1).padStart(2, '0')}`;
};
/** Sin acentos ni mayúsculas, para buscar y comparar. */
const plain = (s: unknown) => norm(String(s ?? '').normalize('NFD').replace(/[̀-ͯ]/g, ''));
const recurringKey = (e: Row) => plain(str(e.vendor).trim() || e.title);
/** Los que estuvieron en los dos meses anteriores y faltan en este (`missing_recurring`). */
export function missingRecurring(expenses: Row[], month: string): Row[] {
  const [one, two] = [monthBack(month, 1), monthBack(month, 2)];
  const inMonth = (m: string, k: string) => expenses.some((e) => str(e.date).startsWith(m) && recurringKey(e) === k);
  const out: Row[] = [];
  for (const e of expenses.filter((x) => str(x.date).startsWith(one)).sort((a, b) => str(b.date).localeCompare(str(a.date)))) {
    const k = recurringKey(e);
    if (k && !out.some((x) => recurringKey(x) === k) && inMonth(two, k) && !inMonth(month, k)) out.push(e);
  }
  return out.sort((a, b) => str(a.date).slice(8).localeCompare(str(b.date).slice(8)));
}
/** El último de cada gasto que se repite (`recurring_expenses`). */
export function recurring(expenses: Row[]): Row[] {
  const out: Row[] = [];
  for (const e of expenses.filter((x) => str(x.recurrence).trim()).sort((a, b) => str(b.date).localeCompare(str(a.date)))) {
    const k = recurringKey(e);
    if (!k || !out.some((x) => recurringKey(x) === k)) out.push(e);
  }
  return out;
}
/** Lo que suman al mes, en la moneda principal (`monthly_recurring_total`). */
export const monthlyFixed = (expenses: Row[], base: string): number =>
  round2(recurring(expenses).reduce((s, e) => s + (expenseBase(e, base) ?? 0) * ({ weekly: 4.333, quarterly: 1 / 3, yearly: 1 / 12 }[str(e.recurrence)] ?? 1), 0));
/** «https://www.figma.com/precios» → «figma.com»; si no parece un dominio, nada (`clean_domain`). */
export function cleanDomain(v: unknown): string {
  const d = norm(v).replace(/^https?:\/\//, '').replace(/^www\./, '').split(/[/?#]/)[0];
  return d.length >= 3 && d.length <= 120 && /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(d) ? d : '';
}

// ── Las herramientas ──

const EXPENSE_PROPS: Row = {
  titulo: { type: 'string', description: 'El concepto (máx. 120).' },
  importe: { type: 'number', description: 'Mayor que cero, en su moneda.' },
  moneda: { type: 'string', enum: ['USD', 'EUR', 'USDT', 'VES'], description: 'Por defecto, la principal del negocio.' },
  tasa: { type: 'number', description: 'Si no está en la moneda principal: la tasa del día. Para bolívares, cuántos Bs vale 1 USD.' },
  fuente_tasa: { type: 'string', description: 'De dónde sale la tasa: BCV, Paralelo, Binance P2P, Banco o Acordada.' },
  proveedor: { type: 'string', description: 'A quién se le pagó. Se crea solo si no existe.' },
  web_proveedor: { type: 'string', description: 'La web del proveedor (figma.com): con ella sale su logo.' },
  categoria: { type: 'string', description: 'Su categoría: nombre o id (mira ver_categorias). Si no, la de su proveedor.' },
  fecha: { type: 'string', description: 'AAAA-MM-DD. Por defecto, hoy.' },
  forma: { type: 'string', description: 'Cómo se pagó: Tarjeta, Zelle, Pago Móvil, Transferencia, Binance, Efectivo, PayPal…' },
  repeticion: { type: 'string', enum: Object.keys(REPEAT), description: 'Cada cuánto se paga: suscripciones, hosting… Por defecto, unico.' },
  notas: { type: 'string', description: 'Máx. 2000.' },
  espacio: { type: 'string', description: 'De qué espacio es el gasto: clave, nombre o id.' },
};
const ID = { type: 'string', description: 'El id del gasto (mira ver_gastos).' };

export const DINERO_TOOLS: Tool[] = [
  { name: 'ver_gastos', scopes: ['gastos:leer'], annotations: { readOnlyHint: true }, description: 'Los gastos de un periodo (hasta 300, lo último primero), con su proveedor, categoría, importe y si tienen recibo, y las sumas por categoría en la moneda principal. Por defecto, los de este mes.', inputSchema: { type: 'object', properties: { periodo: { type: 'string', enum: PERIODS }, desde: { type: 'string', description: 'AAAA-MM-DD, en vez del periodo.' }, hasta: { type: 'string', description: 'AAAA-MM-DD' }, categoria: { type: 'string' }, proveedor: { type: 'string' }, espacio: { type: 'string' }, buscar: { type: 'string' }, sin_recibo: { type: 'boolean', description: 'true para ver solo los que no tienen recibo.' } }, additionalProperties: false } },
  { name: 'ver_gasto', scopes: ['gastos:leer'], annotations: { readOnlyHint: true }, description: 'Todo lo de un gasto, con un enlace a su recibo durante una hora.', inputSchema: { type: 'object', properties: { id: ID }, required: ['id'], additionalProperties: false } },
  { name: 'crear_gastos', scopes: ['gastos:escribir'], description: 'Apunta gastos (hasta 50 de una vez). Si ya hay uno con el mismo concepto, importe y fecha, no lo repite salvo con repetir = true. Su recibo se sube después con subir_archivo (para = recibo).', inputSchema: { type: 'object', properties: { gastos: { type: 'array', minItems: 1, maxItems: 50, items: { type: 'object', properties: EXPENSE_PROPS, required: ['titulo', 'importe'], additionalProperties: false } }, repetir: { type: 'boolean', description: 'true para apuntarlos aunque ya haya otros iguales.' } }, required: ['gastos'], additionalProperties: false } },
  { name: 'editar_gasto', scopes: ['gastos:escribir'], description: 'Corrige un gasto: solo lo que mandes.', inputSchema: { type: 'object', properties: { id: ID, cambios: { type: 'object', properties: EXPENSE_PROPS, additionalProperties: false } }, required: ['id', 'cambios'], additionalProperties: false } },
  { name: 'ver_proveedores', scopes: ['gastos:leer'], annotations: { readOnlyHint: true }, description: 'Los proveedores, con su web, su categoría y lo gastado con cada uno este año.', inputSchema: { type: 'object', properties: { buscar: { type: 'string' } }, additionalProperties: false } },
  { name: 'editar_proveedor', scopes: ['gastos:escribir'], description: 'Cambia el nombre, la web o la categoría de un proveedor. Sus gastos siguen con él.', inputSchema: { type: 'object', properties: { proveedor: { type: 'string', description: 'Su nombre o su id.' }, cambios: { type: 'object', properties: { nombre: { type: 'string' }, web: { type: 'string' }, categoria: { type: 'string', description: 'Nombre o id.' } }, additionalProperties: false } }, required: ['proveedor', 'cambios'], additionalProperties: false } },
  { name: 'ver_categorias', scopes: ['gastos:leer'], annotations: { readOnlyHint: true }, description: 'Las categorías de gasto, en su orden, con las archivadas al final.', inputSchema: { type: 'object', properties: {}, additionalProperties: false } },
  { name: 'guardar_categoria', scopes: ['gastos:escribir'], description: 'Crea una categoría de gasto (con nombre) o cambia una que ya existe (con categoria). Para dejar de usarla, archívala: sus gastos la conservan.', inputSchema: { type: 'object', properties: { categoria: { type: 'string', description: 'Para cambiarla: su nombre o su id.' }, nombre: { type: 'string', description: 'Máx. 60.' }, color: { type: 'string', enum: Object.keys(COLORS) }, archivada: { type: 'boolean' } }, additionalProperties: false } },
  { name: 'resumen_dinero', scopes: ['gastos:leer'], also: ['documentos:leer'], annotations: { readOnlyHint: true }, description: 'Cómo va un mes en la moneda principal: lo cobrado, lo gastado por categoría y lo que queda; lo que falta por cobrar, con lo vencido; y los gastos de cada mes que aún no se han apuntado.', inputSchema: { type: 'object', properties: { mes: { type: 'string', description: 'AAAA-MM. Por defecto, este mes.' } }, additionalProperties: false } },
];

export const DINERO_SCOPE_TEXT: Record<string, string> = { 'gastos:leer': 'ver los gastos', 'gastos:escribir': 'cambiar los gastos' };

export function dinero(ctx: Ctx) {
  const fail = ctx.fail;
  const { load, loadDocs, loadSpaces, settings, push, upsert, remove, find, findSpace, day, currency, option, changes, every, origin } = store(ctx);

  interface Book {
    cats: Row[];
    vendors: Row[];
    spaces: Row[];
    base: string;
    /** Los proveedores y las categorías que hay que guardar con el gasto. */
    extra: Map<string, Row>;
  }
  async function book(): Promise<Book> {
    const [cats, vendors, spaces, s] = await Promise.all([load('crm_categories'), load('crm_vendors'), loadSpaces(), settings()]);
    return { cats, vendors, spaces, base: str(s.currency) || 'USD', extra: new Map() };
  }
  const sorted = (cats: Row[]) => [...cats].sort((a, b) => Number(a.archived === true) - Number(b.archived === true) || (Number(a.order) || 0) - (Number(b.order) || 0) || str(a.name).localeCompare(str(b.name), 'es'));
  function findCategory(cats: Row[], key: unknown): Row {
    const hit = cats.find((c) => c.id === key) ?? cats.find((c) => plain(c.name) === plain(key));
    if (!hit) throw fail(`No hay ninguna categoría «${String(key)}». Están: ${sorted(cats).filter((c) => !c.archived).map((c) => c.name).join(', ') || 'ninguna todavía'}. Se crean con guardar_categoria.`);
    return hit;
  }
  const vendorName = (e: Row, b: Book) => str(b.vendors.find((v) => e.vendorId && v.id === e.vendorId)?.name) || str(e.vendor);
  const catName = (id: unknown, b: Book) => str(b.cats.find((c) => id && c.id === id)?.name);
  function line(e: Row, b: Book): string {
    const v = expenseBase(e, b.base);
    const other = (str(e.currency) || b.base) !== b.base;
    return [e.date, e.title || e.concept, vendorName(e, b), catName(e.categoryId, b) || 'sin categoría', money(e.amount, e.currency || b.base), other ? (v === null ? 'sin tasa' : money(v, b.base)) : '', e.method, e.recurrence ? `se repite: ${repeatName(e.recurrence)}` : '', e.receipt?.id ? 'con recibo' : 'sin recibo'].filter(Boolean).join(' · ') + ` · id ${e.id}`;
  }

  /** `upsert_vendor`: se crea al nombrarlo; si llegan su web o su primera categoría, se pone al día. */
  function vendorFor(name: string, domain: string, categoryId: string, b: Book): string {
    if (!name) return '';
    let v = b.vendors.find((x) => norm(x.name) === norm(name));
    if (!v) {
      v = { id: crmId('ven'), name, domain, categoryId, updatedAt: nowIso() };
      b.vendors.push(v);
    } else if ((domain && domain !== v.domain) || (categoryId && !v.categoryId)) {
      Object.assign(v, { domain: domain || str(v.domain), categoryId: str(v.categoryId) || categoryId, updatedAt: nowIso() });
    } else return v.id;
    b.extra.set(v.id, upsert('crm_vendors', v));
    return v.id;
  }
  function toExpense(p: Row, prev: Row | undefined, b: Book, conn: Conn): Row {
    const out: Row = prev ? { ...prev } : { id: crmId('exp'), title: '', amount: 0, currency: b.base, rate: 0, rateBase: '', rateSource: '', vendorId: '', vendor: '', categoryId: '', date: ctx.today(), method: '', notes: '', receipt: null, ...origin(conn), createdAt: nowIso() };
    if (!prev || has(p, 'titulo')) {
      out.title = text(p.titulo, 120);
      if (!out.title) throw fail('Le falta el concepto.');
      delete out.concept;
    }
    if (!prev || has(p, 'importe')) {
      out.amount = round2(p.importe);
      if (!(out.amount > 0)) throw fail('El importe tiene que ser mayor que cero.');
    }
    if (has(p, 'moneda')) {
      // La tasa de la moneda de antes no vale para la nueva.
      if (prev && currency(p.moneda) !== prev.currency) out.rate = 0;
      out.currency = currency(p.moneda);
    }
    if (has(p, 'tasa')) out.rate = Number(p.tasa) || 0;
    if (has(p, 'fuente_tasa')) out.rateSource = text(p.fuente_tasa, 60);
    if ((str(out.currency) || b.base) === b.base) Object.assign(out, { rate: 0, rateBase: '', rateSource: '' });
    else {
      if (!(Number(out.rate) > 0)) throw fail(`Está en ${out.currency}: hace falta la tasa del día para pasarlo a ${b.base}.`);
      out.rateBase = b.base;
    }
    if (has(p, 'fecha')) out.date = day(p.fecha) || ctx.today();
    if (has(p, 'forma')) out.method = text(p.forma, 60);
    if (has(p, 'repeticion')) out.recurrence = option(REPEAT, p.repeticion, 'La repetición');
    if (has(p, 'notas')) out.notes = text(p.notas, 2000);
    if (has(p, 'categoria')) out.categoryId = p.categoria ? findCategory(b.cats, p.categoria).id : '';
    if (has(p, 'proveedor')) {
      out.vendor = text(p.proveedor, 120);
      // Sin categoría, la de su proveedor.
      if (!out.categoryId) out.categoryId = str(b.vendors.find((v) => out.vendor && norm(v.name) === norm(out.vendor))?.categoryId);
    }
    if (has(p, 'proveedor') || has(p, 'web_proveedor')) {
      const domain = cleanDomain(p.web_proveedor);
      if (p.web_proveedor && !domain) throw fail(`«${p.web_proveedor}» no es una web: escribe algo como figma.com.`);
      if (domain && !out.vendor) throw fail('Para poner la web hace falta el proveedor.');
      out.vendorId = vendorFor(str(out.vendor), domain, str(out.categoryId), b);
    }
    if (has(p, 'espacio')) {
      if (p.espacio) out.spaceId = findSpace(b.spaces, p.espacio).id;
      else delete out.spaceId;
    }
    out.updatedAt = nowIso();
    return out;
  }
  /** La primera vez, las categorías de siempre (`ensure_categories`). */
  function ensureCategories(b: Book) {
    if (b.cats.length) return;
    DEFAULT_CATEGORIES.forEach(([name, color], order) => {
      const c = { id: crmId('cat'), name, color, order, archived: false, updatedAt: nowIso() };
      b.cats.push(c);
      b.extra.set(c.id, upsert('crm_categories', c));
    });
  }
  function byCategory(rows: Row[], b: Book): Row {
    const sums = new Map<string, number>();
    for (const e of rows) {
      const v = expenseBase(e, b.base);
      const k = catName(e.categoryId, b) || 'Sin categoría';
      if (v !== null) sums.set(k, (sums.get(k) ?? 0) + v);
    }
    return Object.fromEntries([...sums.entries()].sort((x, y) => y[1] - x[1]).map(([k, v]) => [k, round2(v)]));
  }

  async function run(name: string, args: Row, conn: Conn): Promise<Row | null> {
    if (!DINERO_TOOLS.some((t) => t.name === name) && !(name === 'borrar' && args.tipo === 'gasto')) return null;
    const today = ctx.today();
    const b = await book();
    switch (name) {
      case 'ver_gastos': {
        if (args.periodo && !PERIODS.includes(args.periodo)) throw fail(`El periodo tiene que ser: ${PERIODS.join(', ')}.`);
        const period: string = args.periodo ?? (args.desde || args.hasta ? 'todo' : 'este_mes');
        const start: Row = { este_mes: `${today.slice(0, 7)}-01`, ultimos_30_dias: addDays(today, -29), este_ano: `${today.slice(0, 4)}-01-01`, todo: ALWAYS };
        const from = args.desde ? day(args.desde) : start[period];
        const to = args.hasta ? day(args.hasta) : period === 'todo' ? FOREVER : today;
        const cat = args.categoria ? findCategory(b.cats, args.categoria).id : '';
        const vendor = args.proveedor ? find(b.vendors, args.proveedor, 'proveedor', ['name']).id : '';
        const space = args.espacio ? findSpace(b.spaces, args.espacio).id : '';
        const k = plain(args.buscar);
        const rows = (await load('crm_expenses'))
          .filter((e) => within(e.date, from, to) && (!cat || e.categoryId === cat) && (!vendor || e.vendorId === vendor) && (!space || e.spaceId === space) && (args.sin_recibo !== true || !e.receipt?.id) && (!k || plain([e.title, vendorName(e, b), e.notes, e.method].join(' ')).includes(k)))
          .sort((x, y) => str(y.date).localeCompare(str(x.date)));
        if (!rows.length) return reply('No hay gastos con eso.');
        const total = spent(rows, ALWAYS, FOREVER, b.base);
        const cats = Object.entries(byCategory(rows, b)).map(([n, v]) => `${n}: ${money(v as number, b.base)}`).join(' · ');
        return reply(`${rows.length} gastos: ${money(total.sum, b.base)}${total.skipped ? ` (${total.skipped} sin tasa, no cuentan)` : ''}\n${cats}\n${rows.slice(0, 300).map((e) => line(e, b)).join('\n')}`);
      }
      case 'ver_gasto': {
        const e = (await load('crm_expenses')).find((x) => x.id === args.id);
        if (!e) throw fail('No hay ningún gasto con ese id.');
        const r = e.receipt?.id ? e.receipt : null;
        return json({
          id: e.id, titulo: e.title || e.concept, importe: Number(e.amount) || 0, moneda: e.currency || b.base, tasa: Number(e.rate) || null, fuente_tasa: e.rateSource || null, en_moneda_principal: expenseBase(e, b.base), fecha: e.date || null,
          proveedor: vendorName(e, b) || null, categoria: catName(e.categoryId, b) || null, forma: e.method || null, repeticion: repeatName(e.recurrence), notas: e.notes || null, espacio: b.spaces.find((x) => x.id === e.spaceId)?.key ?? null,
          recibo: r ? { nombre: r.name || null, tipo: r.type || null, enlace: r.path ? await ctx.signed(`storage://${r.bucket || 'negocio'}/${r.path}`) : null } : null,
        });
      }
      case 'crear_gastos': {
        ensureCategories(b);
        const before = await load('crm_expenses');
        const skipped: string[] = [];
        const rows: Row[] = [];
        await every(args.gastos, 50, 'gastos', (x) => {
          const e = toExpense(x, undefined, b, conn);
          const twin = [...before, ...rows].find((y) => norm(y.title) === norm(e.title) && round2(y.amount) === e.amount && (str(y.currency) || b.base) === e.currency && y.date === e.date);
          if (twin && args.repetir !== true) return void skipped.push(line(twin, b));
          rows.push(e);
        });
        // Con los gastos van solo sus proveedores, y las categorías de siempre si son las primeras.
        const used = new Set(rows.map((e) => e.vendorId));
        const extra = [...b.extra.entries()].filter(([id, op]) => op.table === 'crm_categories' || used.has(id)).map(([, op]) => op);
        if (rows.length) await push([...extra, ...rows.map((e) => upsert('crm_expenses', e))]);
        const tail = skipped.length ? `\nYa estaban apuntados (si son otros, manda repetir = true):\n${skipped.join('\n')}` : '';
        return reply(rows.length ? `Apuntados ${rows.length} gastos, ${money(spent(rows, ALWAYS, FOREVER, b.base).sum, b.base)} en total (llegan al escritorio y al teléfono al sincronizar):\n${rows.map((e) => line(e, b)).join('\n')}${tail}` : `No había gastos nuevos.${tail}`);
      }
      case 'editar_gasto': {
        const c = changes(args);
        const prev = (await load('crm_expenses')).find((x) => x.id === args.id);
        if (!prev) throw fail('No hay ningún gasto con ese id.');
        const next = toExpense(c, prev, b, conn);
        await push([...b.extra.values(), upsert('crm_expenses', next)]);
        return reply(`Corregido: ${line(next, b)}`);
      }
      case 'ver_proveedores': {
        const year = (await load('crm_expenses')).filter((e) => str(e.date) >= `${today.slice(0, 4)}-01-01`);
        const k = plain(args.buscar);
        const rows = b.vendors
          .filter((v) => !k || plain(`${v.name} ${v.domain}`).includes(k))
          .map((v) => ({ v, sum: spent(year.filter((e) => e.vendorId === v.id), ALWAYS, FOREVER, b.base).sum }))
          .sort((x, y) => y.sum - x.sum || str(x.v.name).localeCompare(str(y.v.name), 'es'));
        return reply(rows.length ? `${rows.length} proveedores:\n${rows.slice(0, 300).map(({ v, sum }) => [v.name, v.domain, catName(v.categoryId, b), `${money(sum, b.base)} este año`].filter(Boolean).join(' · ') + ` · id ${v.id}`).join('\n')}` : 'No hay proveedores con eso.');
      }
      case 'editar_proveedor': {
        const c = changes(args);
        const prev = find(b.vendors, args.proveedor, 'proveedor', ['name']);
        const next: Row = { ...prev, updatedAt: nowIso() };
        const ops: Row[] = [];
        if (has(c, 'nombre')) {
          next.name = text(c.nombre, 120);
          if (!next.name) throw fail('Le falta el nombre.');
          if (b.vendors.some((v) => v.id !== prev.id && norm(v.name) === norm(next.name))) throw fail(`Ya hay otro proveedor llamado «${next.name}».`);
          // Cada gasto lleva escrito el nombre de su proveedor.
          if (next.name !== prev.name) ops.push(...(await load('crm_expenses')).filter((e) => e.vendorId === prev.id).map((e) => upsert('crm_expenses', { ...e, vendor: next.name, updatedAt: nowIso() })));
        }
        if (has(c, 'web')) {
          next.domain = cleanDomain(c.web);
          if (c.web && !next.domain) throw fail(`«${c.web}» no es una web: escribe algo como figma.com.`);
        }
        if (has(c, 'categoria')) next.categoryId = c.categoria ? findCategory(b.cats, c.categoria).id : '';
        await push([upsert('crm_vendors', next), ...ops]);
        return reply(`Actualizado: ${[next.name, next.domain, catName(next.categoryId, b)].filter(Boolean).join(' · ')} · id ${next.id}${ops.length ? `. También en ${ops.length} gastos.` : ''}`);
      }
      case 'ver_categorias': {
        const colorName = (c: Row) => Object.keys(COLORS).find((k) => COLORS[k] === c.color) ?? 'gris';
        return reply(b.cats.length ? `${b.cats.length} categorías:\n${sorted(b.cats).map((c) => `${c.name} · ${colorName(c)}${c.archived ? ' · archivada' : ''} · id ${c.id}`).join('\n')}` : `Todavía no hay categorías. Al apuntar el primer gasto se crean las de siempre: ${DEFAULT_CATEGORIES.map(([n]) => n).join(', ')}.`);
      }
      case 'guardar_categoria': {
        const label = text(args.nombre, 60);
        const prev = args.categoria ? findCategory(b.cats, args.categoria) : null;
        if (!label && (!prev || has(args, 'nombre'))) throw fail('Le falta el nombre.');
        if (prev && !label && !args.color && !has(args, 'archivada')) throw fail('No mandaste ningún cambio.');
        if (label && b.cats.some((c) => c.id !== prev?.id && plain(c.name) === plain(label))) throw fail(`Ya hay una categoría «${label}».`);
        if (!prev) ensureCategories(b);
        // Si era una de las de siempre, acaba de crearse con ellas.
        const same = prev ?? b.cats.find((c) => plain(c.name) === plain(label));
        const next: Row = same ? { ...same } : { id: crmId('cat'), color: Object.values(COLORS)[b.cats.length % 8], order: Math.max(-1, ...b.cats.map((c) => Number(c.order) || 0)) + 1, archived: false };
        if (label) next.name = label;
        if (args.color) next.color = option(COLORS, args.color, 'El color');
        if (has(args, 'archivada')) next.archived = args.archivada === true;
        next.updatedAt = nowIso();
        b.extra.delete(next.id);
        await push([...b.extra.values(), upsert('crm_categories', next)]);
        return reply(`${prev ? 'Actualizada' : 'Creada'}: ${next.name}${next.archived ? ' (archivada)' : ''} · id ${next.id}`);
      }
      case 'resumen_dinero': {
        const month = String(args.mes ?? today.slice(0, 7));
        if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(month)) throw fail(`«${month}» no es un mes AAAA-MM.`);
        const [from, to] = [`${month}-01`, `${month}-31`];
        const [expenses, docs] = await Promise.all([load('crm_expenses'), loadDocs()]);
        const inc = collected(docs, from, to, b.base);
        const out = spent(expenses, from, to, b.base);
        const open = docs.filter(counts).map((d) => ({ d, due: docTotals(d).due })).filter((x) => x.due > 0.004).sort((x, y) => (str(x.d.dueDate) || '9999').localeCompare(str(y.d.dueDate) || '9999'));
        const isLate = (d: Row) => str(d.dueDate) !== '' && d.dueDate < today;
        const owed = sumOf(open.map((x) => inBase(x.d, x.due, b.base)));
        const late = sumOf(open.filter((x) => isLate(x.d)).map((x) => inBase(x.d, x.due, b.base)));
        const missing = month === today.slice(0, 7) ? missingRecurring(expenses, month) : [];
        return json({
          mes: month, moneda: b.base, cobrado: inc.sum, gastado: out.sum, queda: round2(inc.sum - out.sum), gastado_por_categoria: byCategory(expenses.filter((e) => within(e.date, from, to)), b),
          por_cobrar_hoy: owed.sum, vencido_hoy: late.sum, facturas_por_cobrar: open.slice(0, 50).map((x) => `${x.d.number} · ${x.d.customer?.company || x.d.customer?.name || 'Sin cliente'} · ${money(x.due, x.d.currency)}${x.d.dueDate ? ` · ${isLate(x.d) ? 'venció' : 'vence'} ${x.d.dueDate}` : ''}`),
          gastos_de_cada_mes_sin_apuntar: missing.map((e) => `${e.title} · ${vendorName(e, b) || 'sin proveedor'} · ${money(e.amount, e.currency || b.base)} · el mes pasado, el día ${Number(str(e.date).slice(8))}`),
          gastos_que_se_repiten: recurring(expenses).map((e) => `${e.title} · ${money(e.amount, e.currency || b.base)} · ${repeatName(e.recurrence)} · último el ${e.date}`), gastos_fijos_al_mes: monthlyFixed(expenses, b.base),
          sin_tasa: inc.skipped + out.skipped + owed.skipped,
        });
      }
      case 'borrar': {
        if (args.confirmado !== true) throw fail('Solo se borra si el dueño lo pidió y lo confirmó: entonces manda confirmado = true.');
        ctx.need(conn, 'gastos:escribir');
        const e = (await load('crm_expenses')).find((x) => x.id === args.id);
        if (!e) throw fail('No hay ningún gasto con ese id.');
        await push([remove('crm_expenses', e.id)]);
        return reply(`Quitado el gasto «${e.title}» de ${money(e.amount, e.currency || b.base)}.${e.receipt?.id ? ' Su recibo sigue guardado.' : ''} Se puede recuperar desde Supabase.`);
      }
    }
    return null;
  }

  return { run };
}
