// Ventas por el conector: clientes, leads, catálogo, documentos (propuestas, cotizaciones y
// facturas) y cobros, con las mismas reglas que las apps:
// - Los cálculos son `docTotals` y `docStatus` del teléfono (`mobile/src/lib/negocio-calc.ts`),
//   probados con los casos que comparten el escritorio y el teléfono (`shared/domain-fixtures`).
// - Un documento nuevo es `newDocFor` del teléfono: los datos del negocio, la forma de cobro por
//   defecto, el impuesto si toca y los términos; con los datos fiscales del espacio si el cliente
//   factura con varias empresas (`withDocBilling`).
// - Se escribe con `negocio_conector_push`, que es `crm_sync_push` de las apps: Supabase numera al
//   emitir (FAC-2026-0001) y no deja tocar lo que el cliente aceptó.
// - Un lead cambia de etapa como `apply_stage` del escritorio y pasa a cliente como `lead_to_customer`.
// Nunca cambia un documento emitido, ni lo anula, ni lo borra.

type Row = Record<string, any>;
interface Conn {
  id: string;
  name: string;
  scopes: string[];
}
export interface Ctx {
  rest: (table: string, query?: string, opts?: Row) => Promise<any>;
  rpc: (name: string, args: Row) => Promise<any>;
  fail: (message: string) => Error;
  can: (c: Conn, scope: string) => boolean;
  need: (c: Conn, scope: string) => void;
  today: () => string;
}

// ── Lo que se puede elegir (las mismas claves que guardan el escritorio y el teléfono) ──

export const CURRENCIES = ['USD', 'EUR', 'USDT', 'VES'];
export const LEAD_STAGES: Record<string, [string, number]> = {
  new: ['Nuevo', 10], contacted: ['Contactado', 20], qualified: ['Calificado', 40], proposal: ['Propuesta', 60], negotiation: ['Negociación', 80], won: ['Ganado', 100], lost: ['Perdido', 0],
};
const OPEN_STAGES = ['new', 'contacted', 'qualified', 'proposal', 'negotiation'];
export const LEAD_SOURCES: Record<string, string> = {
  instagram: 'Instagram', facebook: 'Facebook', tiktok: 'TikTok', whatsapp: 'WhatsApp', web: 'Web', google: 'Google', referral: 'Recomendación', ads: 'Anuncios', event: 'Evento', email: 'Correo', other: 'Otro',
};
export const ACTIVITIES: Record<string, string> = { message: 'Mensaje', call: 'Llamada', email: 'Correo', meeting: 'Reunión', note: 'Nota' };
/** Cómo se cobra un servicio: `fijo` es la clave vacía del escritorio. */
export const UNITS: Record<string, string> = { fijo: '', hora: 'hora', dia: 'dia', mes: 'mes', año: 'año', pieza: 'pieza', pagina: 'pagina', sesion: 'sesion' };
const UNIT_NAME: Record<string, string> = Object.fromEntries(Object.entries(UNITS).map(([k, v]) => [v, k]));
export const DOC_TYPES: Record<string, string> = { factura: 'invoice', cotizacion: 'quote', propuesta: 'proposal' };
const TYPE_NAME: Record<string, string> = { invoice: 'Factura', quote: 'Cotización', proposal: 'Propuesta', receipt: 'Recibo' };
const STATUS_NAME: Record<string, string> = {
  draft: 'borrador', sent: 'enviada', viewed: 'vista', accepted: 'aceptada', declined: 'rechazada', expired: 'vencida', void: 'anulada',
  pending: 'pendiente', partial: 'pago parcial', paid: 'pagada', overdue: 'vencida sin pagar', issued: 'emitido',
};
const METHOD_NAMES: Record<string, string> = { pagomovil: 'Pago Móvil', transfer: 'Transferencia en Bs', zelle: 'Zelle', binance: 'Binance Pay', usdt: 'USDT en red' };

// ── Utilidades ──

let seq = 0;
/** Un id como `gen_crm_id` del escritorio y `genCrmId` del teléfono: `m{tipo}_{ms}_{n}`. */
export const crmId = (prefix: string) => `m${prefix}_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 4096)).toString(16)}`;
export const round2 = (n: unknown) => Math.round((Number(n) || 0) * 100) / 100;
const str = (v: unknown) => (typeof v === 'string' ? v : '');
const text = (v: unknown, max: number) => (typeof v === 'string' && v.trim() ? v.trim().slice(0, max) : '');
const norm = (s: unknown) => String(s ?? '').trim().toLowerCase();
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const validDate = (s: unknown) => typeof s === 'string' && DATE.test(s) && !Number.isNaN(Date.parse(`${s}T12:00:00Z`)) && new Date(`${s}T12:00:00Z`).toISOString().startsWith(s);
export const addDays = (day: string, n: number) => new Date(Date.parse(`${day}T12:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
const nowIso = () => new Date().toISOString();
/** «1.234,56 USD». */
export const money = (n: number, cur: string) => `${round2(n).toLocaleString('es-ES', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} ${cur || 'USD'}`;

// ── Las cuentas de un documento (`docTotals` y `docStatus` del teléfono) ──

export interface Totals {
  subtotal: number;
  discount: number;
  base: number;
  tax: number;
  withholding: number;
  shipping: number;
  total: number;
  paid: number;
  due: number;
}

export function docTotals(doc: Row): Totals {
  const items: Row[] = Array.isArray(doc.items) ? doc.items : [];
  const subtotal = round2(items.reduce((s, it) => s + (Number(it.qty) || 0) * (Number(it.price) || 0), 0));
  const discount = doc.discount ? round2(doc.discount.type === 'amount' ? Number(doc.discount.value) || 0 : (subtotal * (Number(doc.discount.value) || 0)) / 100) : 0;
  const base = round2(subtotal - discount);
  const tax = doc.tax ? round2((base * (Number(doc.tax.rate) || 0)) / 100) : 0;
  const withholding = doc.withholding ? round2(((doc.withholding.on === 'tax' ? tax : base) * (Number(doc.withholding.rate) || 0)) / 100) : 0;
  const shipping = doc.shipping ? round2(Number(doc.shipping.amount) || 0) : 0;
  const total = round2(base + tax - withholding + shipping);
  const paid = round2((Array.isArray(doc.payments) ? doc.payments : []).reduce((s: number, p: Row) => s + (Number(p.amount) || 0), 0));
  return { subtotal, discount, base, tax, withholding, shipping, total, paid, due: round2(Math.max(0, total - paid)) };
}

const SIGNABLE = ['quote', 'proposal'];

/** El estado que se ve (sin el enlace público, que el conector no lee). */
export function docStatus(doc: Row, today: string): string {
  if (doc.type === 'receipt') return 'issued';
  if (SIGNABLE.includes(doc.type)) {
    if (['draft', 'void', 'accepted', 'declined'].includes(doc.status)) return doc.status;
    if (doc.validUntil && doc.validUntil < today) return 'expired';
    return doc.status === 'viewed' ? 'viewed' : 'sent';
  }
  if (doc.status === 'draft' || doc.status === 'void') return doc.status;
  const t = docTotals(doc);
  if (t.total > 0 && t.paid >= t.total - 0.005) return 'paid';
  if (doc.dueDate && doc.dueDate < today) return 'overdue';
  return t.paid > 0 ? 'partial' : 'pending';
}

// ── Documentos nuevos (`newDocFor` del teléfono) ──

const DEFAULT_STYLE = { layout: 'bold', font: 'inter', accent: 'ink', cover: 'none', logoSize: 44 };

export function snapshotCustomer(c: Row | null): Row {
  return { name: str(c?.name), company: str(c?.company), email: str(c?.email), phone: str(c?.phone), address: str(c?.address), taxId: str(c?.taxId), website: str(c?.website) };
}

export function newDoc(s: Row, templates: Row[], type: string, customer: Row | null, today: string): Row {
  const template = templates.find((t) => t.isDefault) || templates[0] || null;
  const autoTax = Boolean(s.autoTax) && (type === 'invoice' || type === 'quote');
  const taxRate = Number.isFinite(Number(s.taxRate)) && s.taxRate !== '' && s.taxRate != null ? Number(s.taxRate) : 16;
  const terms = str(s.terms);
  const style = { ...DEFAULT_STYLE, ...(s.style && typeof s.style === 'object' ? s.style : {}), ...(type === 'proposal' ? { cover: 'sky' } : {}) };
  return {
    id: crmId('doc'),
    type,
    status: 'draft',
    number: '',
    issueDate: today,
    dueDate: type === 'invoice' ? addDays(today, Number(s.dueDays) || 15) : '',
    validUntil: type === 'quote' || type === 'proposal' ? addDays(today, Number(s.quoteDays) || 15) : '',
    currency: str(customer?.currency) || str(s.currency) || 'USD',
    equiv: null,
    customerId: customer?.id || '',
    customer: snapshotCustomer(customer),
    from: { name: str(s.name), taxId: str(s.taxId), email: str(s.email), phone: str(s.phone), address: str(s.address), website: str(s.website), signature: str(s.signature) },
    items: [],
    discount: null,
    tax: autoTax ? { label: str(s.taxLabel).trim() || 'IVA', rate: taxRate } : null,
    withholding: null,
    shipping: null,
    payment: template
      ? { templateId: template.id, method: template.method, name: template.name || METHOD_NAMES[template.method || ''] || 'Otro', fields: (Array.isArray(template.fields) ? template.fields : []).map((f: Row) => ({ ...f })), link: str(template.link) }
      : null,
    notes: str(s.notes),
    sections: terms ? [{ id: crmId('sec'), title: 'Términos y condiciones', body: terms }] : [],
    payments: [],
    signature: true,
    style,
  };
}

/** La línea de un servicio del catálogo (`line_from` del escritorio). */
export function lineFrom(it: Row): Row {
  const line: Row = { id: crmId('itm'), name: str(it.name), description: str(it.description), qty: 1, price: Number(it.price) || 0, image: str(it.image), catalogId: it.id };
  if (str(it.unit)) line.unit = it.unit;
  return line;
}

// ── Datos fiscales por espacio (`withDocBilling` del teléfono) ──

export function billingProfileFor(space: Row, customer: Row): Row | null {
  const list: Row[] = Array.isArray(customer.billingProfiles) ? customer.billingProfiles.filter((b: unknown) => b && typeof b === 'object') : [];
  return list.find((b) => b.spaceId && b.spaceId === space.id) || list.find((b) => space.billingProfileId && b.id === space.billingProfileId) || null;
}

export function docCustomerWith(copy: Row, b: Row): Row {
  const out = { ...copy };
  if (str(b.legalName).trim()) out.company = str(b.legalName).trim();
  if (str(b.taxId).trim()) out.taxId = str(b.taxId).trim();
  if (str(b.address).trim()) out.address = str(b.address).trim();
  if (str(b.email).trim()) out.email = str(b.email).trim();
  return out;
}

// ── Recibos (`receiptForDoc` del teléfono) ──

export function receiptFor(doc: Row, pay: Row, balanceAfter: number): Row {
  return {
    id: crmId('doc'),
    type: 'receipt',
    status: 'issued',
    number: '',
    issueDate: pay.date,
    currency: doc.currency,
    equiv: doc.equiv ? { ...doc.equiv, date: doc.equiv.date || doc.issueDate || '' } : null,
    customerId: doc.customerId,
    customer: doc.customer ? { ...doc.customer } : undefined,
    from: doc.from ? { ...doc.from } : undefined,
    items: [{ id: crmId('itm'), name: `Pago de la factura ${doc.number || ''}`.trim(), description: pay.note || '', qty: 1, price: pay.amount }],
    invoiceId: doc.id,
    invoiceNumber: doc.number || '',
    paymentId: pay.id,
    method: pay.method || '',
    balanceAfter: round2(Math.max(0, balanceAfter)),
    notes: 'Gracias por tu pago.',
    sections: [],
    payments: [],
    signature: doc.signature !== false,
    style: doc.style ? { ...doc.style } : undefined,
  };
}

// ── Leads (`apply_stage`, `log_activity` y `lead_to_customer` del escritorio) ──

export function logActivity(l: Row, kind: string, body: string): Row {
  const activities = [{ id: crmId('act'), type: kind, text: body, at: nowIso() }, ...(Array.isArray(l.activities) ? l.activities : [])].slice(0, 300);
  return { ...l, activities };
}

export function applyStage(l: Row, stage: string, reason: string): Row {
  if (l.stage === stage) return l;
  const from = str(l.stage);
  let out: Row = { ...l, stage, stageAt: nowIso(), probability: null };
  if (stage === 'won') out = { ...out, wonAt: nowIso(), lostAt: '', nextAt: null };
  else if (stage === 'lost') out = { ...out, lostAt: nowIso(), lostFrom: OPEN_STAGES.includes(from) ? from : str(l.lostFrom) || 'new', lostReason: reason, wonAt: '', nextAt: null };
  else out = { ...out, wonAt: '', lostAt: '' };
  const label = LEAD_STAGES[from]?.[0] ?? 'Sin etapa';
  return logActivity(out, 'stage', `${label} → ${LEAD_STAGES[stage]?.[0] ?? 'Nuevo'}${reason ? ` · ${reason}` : ''}`);
}

const longDate = (iso: string) => {
  const d = new Date(`${iso}T12:00:00Z`);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleDateString('es-ES', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
};

/** El cliente nuevo que sale de un lead (`lead_to_customer` del escritorio). */
export function customerFromLead(l: Row, today: string): Row {
  const created = str(l.createdOn) || today;
  const src = LEAD_SOURCES[str(l.source)] ?? 'otra vía';
  let notes = `Llegó como lead por ${src} el ${longDate(created)}.`;
  if (str(l.notes).trim()) notes += `\n\n${l.notes}`;
  const name = str(l.name).trim() || str(l.company).trim() || 'Cliente';
  const now = nowIso();
  return { id: crmId('cus'), name, company: str(l.company), email: str(l.email), phone: str(l.phone), website: str(l.website), currency: str(l.currency) || 'USD', notes, leadId: l.id, taxId: '', address: '', createdAt: now, updatedAt: now };
}

// ── Las herramientas ──

const CUSTOMER_PROPS: Row = {
  nombre: { type: 'string', description: 'Nombre de la persona o de la empresa (máx. 120).' },
  empresa: { type: 'string', description: 'La empresa (máx. 120).' },
  correo: { type: 'string', description: 'Su correo.' },
  telefono: { type: 'string', description: 'Su teléfono, con el código del país.' },
  rif: { type: 'string', description: 'Su RIF, NIF o número fiscal.' },
  web: { type: 'string', description: 'Su web.' },
  direccion: { type: 'string', description: 'Su dirección fiscal (máx. 400).' },
  moneda: { type: 'string', enum: CURRENCIES, description: 'En qué moneda se le factura. Por defecto, USD.' },
  notas: { type: 'string', description: 'Notas internas (máx. 4000).' },
};
const LEAD_PROPS: Row = {
  nombre: { type: 'string', description: 'Nombre de la persona (máx. 120).' },
  empresa: { type: 'string' },
  correo: { type: 'string' },
  telefono: { type: 'string' },
  web: { type: 'string' },
  etapa: { type: 'string', enum: Object.keys(LEAD_STAGES), description: 'new (nuevo), contacted, qualified, proposal, negotiation, won (ganado) o lost (perdido, con motivo).' },
  motivo: { type: 'string', description: 'Por qué se perdió (al pasarlo a lost): Precio, No respondió, Eligió a otro, No era el momento, No encaja con lo que hacemos u Otro.' },
  fuente: { type: 'string', enum: Object.keys(LEAD_SOURCES), description: 'De dónde vino.' },
  valor: { type: 'number', description: 'Lo que vale la venta.' },
  moneda: { type: 'string', enum: CURRENCIES },
  probabilidad: { type: 'number', description: 'De 0 a 100. Si no, la de su etapa.' },
  interes: { type: 'string', description: 'Qué le interesa (máx. 300).' },
  notas: { type: 'string', description: 'Notas (máx. 4000).' },
  proximo_paso: { type: 'string', description: 'Cuándo volver a contactarlo, AAAA-MM-DD.' },
  nota_proximo: { type: 'string', description: 'Qué hacer ese día (máx. 300).' },
  marca: { type: 'string', description: 'La marca por la que llegó: su id o su nombre.' },
  campana: { type: 'string', description: 'La campaña por la que llegó: su id o su nombre.' },
};
const SERVICE_PROPS: Row = {
  nombre: { type: 'string', description: 'El nombre del servicio (máx. 120).' },
  descripcion: { type: 'string', description: 'Lo que incluye (máx. 2000).' },
  precio: { type: 'number', description: 'El precio, 0 o más.' },
  moneda: { type: 'string', enum: CURRENCIES, description: 'Por defecto, la del negocio.' },
  categoria: { type: 'string', description: 'Su grupo: Diseño, Desarrollo… (máx. 60).' },
  unidad: { type: 'string', enum: Object.keys(UNITS), description: 'Cómo se cobra: fijo (precio fijo), hora, dia, mes, año, pieza, pagina o sesion.' },
  con_impuesto: { type: 'boolean', description: 'Si lleva impuesto: al ponerlo en un documento sin impuesto, se le añade el del negocio.' },
  archivado: { type: 'boolean', description: 'Archivado: no se ofrece al facturar.' },
};
const LINE_PROPS: Row = {
  type: 'object',
  properties: {
    servicio: { type: 'string', description: 'Un servicio del catálogo (id o nombre): pone su nombre, detalle, precio, unidad y foto.' },
    concepto: { type: 'string', description: 'El concepto de la línea (máx. 300). Hace falta si no hay servicio.' },
    detalle: { type: 'string', description: 'El detalle de debajo (máx. 2000).' },
    cantidad: { type: 'number', description: 'Por defecto, 1.' },
    precio: { type: 'number', description: 'El precio de una unidad. Con servicio, si no se dice, el del catálogo.' },
  },
  additionalProperties: false,
};
const DOC_PROPS: Row = {
  tipo: { type: 'string', enum: Object.keys(DOC_TYPES) },
  cliente: { type: 'string', description: 'El cliente: su id, su correo o su nombre.' },
  lineas: { type: 'array', minItems: 1, maxItems: 100, items: LINE_PROPS, description: 'Las líneas, en orden. Al editar, sustituyen a todas las de antes.' },
  moneda: { type: 'string', enum: CURRENCIES, description: 'Por defecto, la del cliente o la del negocio.' },
  fecha: { type: 'string', description: 'Fecha del documento, AAAA-MM-DD. Por defecto, hoy.' },
  vence: { type: 'string', description: 'Facturas: cuándo vence, AAAA-MM-DD. Por defecto, los días de Mi negocio.' },
  valida_hasta: { type: 'string', description: 'Cotizaciones y propuestas: hasta cuándo vale, AAAA-MM-DD.' },
  descuento: { type: 'object', properties: { tipo: { type: 'string', enum: ['porcentaje', 'importe'] }, valor: { type: 'number' } }, additionalProperties: false },
  impuesto: { type: 'object', properties: { nombre: { type: 'string', description: 'IVA, IGV…' }, tasa: { type: 'number', description: 'En %.' } }, additionalProperties: false, description: 'Si no se dice, el de Mi negocio cuando está puesto que se añada solo.' },
  sin_impuesto: { type: 'boolean', description: 'true para que no lleve impuesto.' },
  retencion: { type: 'object', properties: { tasa: { type: 'number', description: 'En %.' }, sobre: { type: 'string', enum: ['base', 'impuesto'] } }, additionalProperties: false, description: 'Lo que retiene el cliente: un % de la base o del impuesto.' },
  envio: { type: 'number', description: 'Gastos de envío.' },
  notas: { type: 'string', description: 'Notas al pie (máx. 4000).' },
  titulo: { type: 'string', description: 'Propuestas: el título (máx. 160).' },
  proyecto: { type: 'string', description: 'El proyecto (id o nombre).' },
  espacio: { type: 'string', description: 'El espacio (su clave, su nombre o su id): lleva sus datos fiscales si el cliente factura con varias empresas.' },
};
const DOC_REF = { type: 'string', description: 'El documento: su id o su número (FAC-2026-0001).' };

export const VENTAS_TOOLS = [
  { name: 'ver_clientes', scopes: ['clientes:leer'], annotations: { readOnlyHint: true }, description: 'Los clientes del estudio (hasta 300), con su id, empresa, correo, teléfono y moneda. Se pueden buscar por nombre, empresa o correo.', inputSchema: { type: 'object', properties: { buscar: { type: 'string' } }, additionalProperties: false } },
  { name: 'ver_cliente', scopes: ['clientes:leer'], annotations: { readOnlyHint: true }, description: 'Todo lo de un cliente: sus datos, sus datos fiscales por empresa y, con permiso de documentos, lo que se le ha facturado, lo cobrado y lo pendiente.', inputSchema: { type: 'object', properties: { cliente: { type: 'string', description: 'Su id, su correo o su nombre.' } }, required: ['cliente'], additionalProperties: false } },
  { name: 'crear_clientes', scopes: ['clientes:escribir'], description: 'Crea clientes (hasta 50 de una vez). No repite uno que ya existe con el mismo correo, o con el mismo nombre si no tiene correo: usa editar_cliente.', inputSchema: { type: 'object', properties: { clientes: { type: 'array', minItems: 1, maxItems: 50, items: { type: 'object', properties: CUSTOMER_PROPS, required: ['nombre'], additionalProperties: false } } }, required: ['clientes'], additionalProperties: false } },
  { name: 'editar_cliente', scopes: ['clientes:escribir'], description: 'Completa o corrige un cliente: solo lo que mandes. Sus datos fiscales por empresa se cambian en la ficha del espacio, en la app.', inputSchema: { type: 'object', properties: { cliente: { type: 'string', description: 'Su id, su correo o su nombre.' }, cambios: { type: 'object', properties: CUSTOMER_PROPS, additionalProperties: false } }, required: ['cliente', 'cambios'], additionalProperties: false } },
  { name: 'ver_leads', scopes: ['leads:leer'], annotations: { readOnlyHint: true }, description: 'Los leads (hasta 300), con su etapa, fuente, valor y el próximo paso. Se filtran por etapa o se buscan por nombre, empresa o correo.', inputSchema: { type: 'object', properties: { etapa: { type: 'string', enum: Object.keys(LEAD_STAGES) }, buscar: { type: 'string' } }, additionalProperties: false } },
  { name: 'crear_leads', scopes: ['leads:escribir'], description: 'Crea leads (hasta 50 de una vez). Entran como «Nuevo» si no se dice otra etapa.', inputSchema: { type: 'object', properties: { leads: { type: 'array', minItems: 1, maxItems: 50, items: { type: 'object', properties: LEAD_PROPS, additionalProperties: false } } }, required: ['leads'], additionalProperties: false } },
  { name: 'editar_lead', scopes: ['leads:escribir'], description: 'Cambia un lead: solo lo que mandes. Al cambiar la etapa se apunta en su historial, con las fechas de ganado o perdido; perderlo pide el motivo.', inputSchema: { type: 'object', properties: { lead: { type: 'string', description: 'Su id, su correo o su nombre.' }, cambios: { type: 'object', properties: LEAD_PROPS, additionalProperties: false } }, required: ['lead', 'cambios'], additionalProperties: false } },
  { name: 'anotar_lead', scopes: ['leads:escribir'], description: 'Apunta en el historial de un lead lo hablado: un mensaje, una llamada, un correo, una reunión o una nota.', inputSchema: { type: 'object', properties: { lead: { type: 'string', description: 'Su id, su correo o su nombre.' }, tipo: { type: 'string', enum: Object.keys(ACTIVITIES) }, texto: { type: 'string', description: 'Lo que pasó (máx. 2000).' } }, required: ['lead', 'tipo', 'texto'], additionalProperties: false } },
  { name: 'lead_a_cliente', scopes: ['leads:escribir'], description: 'Pasa un lead a cliente, o lo enlaza con el cliente que ya tiene su correo. No cambia su etapa. Pide también el permiso de escribir clientes.', inputSchema: { type: 'object', properties: { lead: { type: 'string', description: 'Su id, su correo o su nombre.' } }, required: ['lead'], additionalProperties: false } },
  { name: 'ver_catalogo', scopes: ['catalogo:leer'], annotations: { readOnlyHint: true }, description: 'Los servicios del catálogo, con su precio, unidad, categoría y si llevan impuesto. Sin los archivados, salvo que se pidan.', inputSchema: { type: 'object', properties: { buscar: { type: 'string' }, categoria: { type: 'string' }, archivados: { type: 'boolean' } }, additionalProperties: false } },
  { name: 'crear_servicios', scopes: ['catalogo:escribir'], description: 'Añade servicios al catálogo (hasta 50 de una vez). No repite uno con el mismo nombre: usa editar_servicio. Su foto se sube con subir_archivo (para = servicio).', inputSchema: { type: 'object', properties: { servicios: { type: 'array', minItems: 1, maxItems: 50, items: { type: 'object', properties: SERVICE_PROPS, required: ['nombre'], additionalProperties: false } } }, required: ['servicios'], additionalProperties: false } },
  { name: 'editar_servicio', scopes: ['catalogo:escribir'], description: 'Cambia un servicio del catálogo: solo lo que mandes. Los documentos que ya lo llevan no cambian.', inputSchema: { type: 'object', properties: { servicio: { type: 'string', description: 'Su id o su nombre.' }, cambios: { type: 'object', properties: SERVICE_PROPS, additionalProperties: false } }, required: ['servicio', 'cambios'], additionalProperties: false } },
  { name: 'ver_documentos', scopes: ['documentos:leer'], annotations: { readOnlyHint: true }, description: 'Propuestas, cotizaciones, facturas y recibos (hasta 300, lo más nuevo primero), con su número, cliente, total, lo pendiente y su estado. Se filtran por tipo, estado, cliente y fechas.', inputSchema: { type: 'object', properties: { tipo: { type: 'string', enum: [...Object.keys(DOC_TYPES), 'recibo'] }, estado: { type: 'string', enum: Object.keys(STATUS_NAME) }, cliente: { type: 'string' }, desde: { type: 'string', description: 'AAAA-MM-DD' }, hasta: { type: 'string', description: 'AAAA-MM-DD' } }, additionalProperties: false } },
  { name: 'ver_documento', scopes: ['documentos:leer'], annotations: { readOnlyHint: true }, description: 'Todo lo de un documento: cliente, líneas, descuento, impuesto, retención, totales, cobros y fechas.', inputSchema: { type: 'object', properties: { documento: DOC_REF }, required: ['documento'], additionalProperties: false } },
  { name: 'crear_documento', scopes: ['documentos:escribir'], description: 'Crea una factura, una cotización o una propuesta en borrador, con los datos del negocio, la forma de cobro por defecto y los mismos cálculos que las apps. Emitirla es aparte (emitir_documento), cuando el dueño lo pida.', inputSchema: { type: 'object', properties: DOC_PROPS, required: ['tipo', 'cliente', 'lineas'], additionalProperties: false } },
  { name: 'editar_documento', scopes: ['documentos:escribir'], description: 'Cambia un documento que sigue en borrador: solo lo que mandes (las líneas, si llegan, sustituyen a todas). Uno emitido no se cambia.', inputSchema: { type: 'object', properties: { documento: DOC_REF, cambios: { type: 'object', properties: (({ tipo: _t, ...rest }) => rest)(DOC_PROPS), additionalProperties: false } }, required: ['documento', 'cambios'], additionalProperties: false } },
  { name: 'emitir_documento', scopes: ['documentos:emitir'], description: 'Emite un borrador cuando el dueño lo pide: Supabase le pone su número (FAC-2026-0001) y desde ahí no se cambia. No se lo envía al cliente.', inputSchema: { type: 'object', properties: { documento: DOC_REF }, required: ['documento'], additionalProperties: false } },
  {
    name: 'apuntar_cobro',
    scopes: ['cobros:escribir'],
    description: 'Apunta un cobro en una factura emitida, como «Registrar pago» de las apps, y si se pide crea su recibo. Si la factura no está en la moneda principal, hace falta la tasa del día. Si el cobro pasa del saldo, hace falta confirmado = true.',
    inputSchema: {
      type: 'object',
      properties: {
        documento: DOC_REF,
        importe: { type: 'number', description: 'En la moneda de la factura.' },
        fecha: { type: 'string', description: 'AAAA-MM-DD. Por defecto, hoy.' },
        forma: { type: 'string', description: 'Cómo pagó: Zelle, Pago Móvil, Transferencia… Por defecto, la de la factura.' },
        nota: { type: 'string', description: 'Referencia o nota (máx. 300).' },
        tasa: { type: 'number', description: 'La tasa del día frente a la moneda principal, si la factura está en otra.' },
        fuente_tasa: { type: 'string', description: 'De dónde sale la tasa: BCV, Binance… (máx. 60).' },
        recibo: { type: 'boolean', description: 'true para crear también el recibo del cobro.' },
        confirmado: { type: 'boolean', description: 'true si el dueño confirmó un cobro mayor que el saldo, u otro igual a uno ya apuntado.' },
      },
      required: ['documento', 'importe'],
      additionalProperties: false,
    },
  },
  {
    name: 'borrar',
    scopes: ['borrar'],
    annotations: { destructiveHint: true },
    description: 'Quita un cliente (sin documentos), un lead, un servicio del catálogo o un documento en borrador, solo si el dueño lo pidió y lo confirmó: manda confirmado = true. Se puede recuperar desde Supabase. Pide también el permiso de escribir esa parte.',
    inputSchema: { type: 'object', properties: { tipo: { type: 'string', enum: ['cliente', 'lead', 'servicio', 'documento'] }, id: { type: 'string', description: 'Su id (o, para un documento, su número).' }, confirmado: { type: 'boolean' } }, required: ['tipo', 'id', 'confirmado'], additionalProperties: false },
  },
];

export const VENTAS_SCOPE_TEXT: Record<string, string> = {
  'clientes:leer': 'ver los clientes', 'clientes:escribir': 'cambiar los clientes', 'leads:leer': 'ver los leads', 'leads:escribir': 'cambiar los leads',
  'catalogo:leer': 'ver el catálogo', 'catalogo:escribir': 'cambiar el catálogo', 'documentos:leer': 'ver los documentos', 'documentos:escribir': 'preparar documentos',
  'documentos:emitir': 'emitir documentos', 'cobros:escribir': 'apuntar cobros',
};

/** Cuántas filas se piden de una vez: el tope de PostgREST en Supabase. */
const PAGE = 1000;

export function ventas(ctx: Ctx) {
  const fail = ctx.fail;
  const reply = (body: string) => ({ content: [{ type: 'text', text: body }] });
  const json = (v: unknown) => reply(JSON.stringify(v, null, 2));
  const ALIVE = 'deleted_at=is.null';

  /** Todas las filas vivas, de mil en mil (PostgREST no da más de mil por petición). */
  async function rows(table: string, select: string): Promise<Row[]> {
    const out: Row[] = [];
    for (let last = ''; ; ) {
      const page: Row[] = await ctx.rest(table, `?${ALIVE}&select=${select}&order=id.asc&limit=${PAGE}${last ? `&id=gt.${encodeURIComponent(last)}` : ''}`);
      out.push(...page);
      if (page.length < PAGE) return out;
      last = page[page.length - 1].id;
    }
  }
  const load = async (table: string): Promise<Row[]> => (await rows(table, 'id,data')).map((r: Row) => ({ ...(r.data ?? {}), id: r.id }));
  const loadDocs = async (): Promise<Row[]> =>
    (await rows('crm_docs', 'id,number,type,status,data')).map((r: Row) => ({ ...(r.data ?? {}), id: r.id, number: r.number || r.data?.number || '', type: r.data?.type || r.type, status: r.data?.status || r.status }));
  const settings = async (): Promise<Row> => (await ctx.rest('crm_settings', `?id=eq.default&select=data`))[0]?.data ?? {};

  /** Escribe como las apps (`crm_sync_push`): devuelve lo que dijo el servidor de cada fila. */
  async function push(ops: Row[]): Promise<Row[]> {
    const out = await ctx.rpc('negocio_conector_push', { p_ops: ops });
    const results: Row[] = Array.isArray(out?.results) ? out.results : [];
    for (const op of ops) {
      const r = results.find((x) => x.table === op.table && x.id === op.id);
      if (!r || (r.ok !== true && r.locked !== true)) throw fail('Supabase no guardó el cambio; vuelve a intentarlo.');
    }
    return results;
  }
  const upsert = (table: string, data: Row, extra: Row = {}) => ({ table, op: 'upsert', id: data.id, row: { id: data.id, ...extra, data } });

  /** Uno por id, correo o nombre (o empresa); si el nombre lo comparten varios, pide el id. */
  function find(list: Row[], key: unknown, what: string, fields = ['email', 'name', 'company']): Row {
    const k = norm(key);
    if (!k) throw fail(`Falta ${what}.`);
    const byId = list.find((x) => norm(x.id) === k);
    if (byId) return byId;
    for (const f of fields) {
      const hits = list.filter((x) => norm(x[f]) === k);
      if (hits.length === 1) return hits[0];
      if (hits.length > 1) throw fail(`Hay ${hits.length} con ${f === 'email' ? 'ese correo' : 'ese nombre'}: usa su id (${hits.map((h) => h.id).join(', ')}).`);
    }
    throw fail(`No hay ningún ${what} «${String(key ?? '')}».`);
  }

  function findDoc(docs: Row[], key: unknown): Row {
    const k = norm(key);
    const d = docs.find((x) => norm(x.id) === k) ?? docs.find((x) => x.number && norm(x.number) === k);
    if (!d) throw fail(`No hay ningún documento «${String(key ?? '')}».`);
    return d;
  }

  // ── Clientes ──

  function toCustomer(p: Row, prev?: Row): Row {
    const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
    const c: Row = prev ? { ...prev } : {};
    if (!prev || has('nombre')) {
      const n = text(p.nombre, 120);
      if (!n) throw fail('Le falta el nombre.');
      c.name = n;
    }
    const set = (k: string, key: string, max: number) => {
      if (has(k)) c[key] = text(p[k], max);
    };
    set('empresa', 'company', 120);
    set('telefono', 'phone', 40);
    set('rif', 'taxId', 40);
    set('web', 'website', 200);
    set('direccion', 'address', 400);
    set('notas', 'notes', 4000);
    if (has('correo')) {
      const mail = text(p.correo, 200).toLowerCase();
      if (mail && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(mail)) throw fail(`«${p.correo}» no es un correo.`);
      c.email = mail;
    }
    if (has('moneda')) {
      if (!CURRENCIES.includes(p.moneda)) throw fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
      c.currency = p.moneda;
    }
    const now = nowIso();
    if (!prev) {
      c.id = crmId('cus');
      c.currency ||= 'USD';
      for (const k of ['company', 'email', 'phone', 'taxId', 'website', 'address', 'notes']) c[k] ??= '';
      c.createdAt = now;
    }
    c.updatedAt = now;
    return c;
  }

  const customerLine = (c: Row) => [c.name, c.company && c.company !== c.name ? c.company : '', c.email, c.phone, c.currency].filter(Boolean).join(' · ') + ` · id ${c.id}`;

  // ── Leads ──

  async function toLead(p: Row, prev: Row | undefined, conn: Conn): Promise<Row> {
    const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
    let l: Row = prev ? { ...prev } : {};
    const set = (k: string, key: string, max: number) => {
      if (has(k)) l[key] = text(p[k], max);
    };
    set('nombre', 'name', 120);
    set('empresa', 'company', 120);
    set('telefono', 'phone', 40);
    set('web', 'website', 200);
    set('interes', 'interest', 300);
    set('notas', 'notes', 4000);
    set('nota_proximo', 'nextNote', 300);
    if (has('correo')) {
      const mail = text(p.correo, 200).toLowerCase();
      if (mail && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(mail)) throw fail(`«${p.correo}» no es un correo.`);
      l.email = mail;
    }
    if (!prev && !str(l.name) && !str(l.company)) throw fail('Le falta el nombre o la empresa.');
    if (has('fuente')) {
      if (!LEAD_SOURCES[p.fuente]) throw fail(`La fuente tiene que ser una de: ${Object.keys(LEAD_SOURCES).join(', ')}.`);
      l.source = p.fuente;
    }
    if (has('valor')) l.value = Math.max(0, round2(p.valor));
    if (has('moneda')) {
      if (!CURRENCIES.includes(p.moneda)) throw fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
      l.currency = p.moneda;
    }
    if (has('probabilidad')) l.probability = p.probabilidad == null ? null : Math.max(0, Math.min(100, Math.round(Number(p.probabilidad) || 0)));
    if (has('proximo_paso')) {
      if (p.proximo_paso && !validDate(p.proximo_paso)) throw fail(`«${p.proximo_paso}» no es una fecha AAAA-MM-DD.`);
      l.nextAt = p.proximo_paso || null;
    }
    if (has('marca') || has('campana')) {
      const [brands, campaigns] = await Promise.all([ctx.rest('crm_brands', `?${ALIVE}&select=id,name,data`), ctx.rest('crm_campaigns', `?${ALIVE}&select=id,name,brand_id,data`)]);
      if (has('marca')) {
        if (!p.marca) l.brandId = '';
        else {
          const b = find(brands.map((x: Row) => ({ ...x, name: x.name || x.data?.name })), p.marca, 'marca', ['name']);
          l.brandId = b.id;
          if (!prev && b.data?.spaceId) l.spaceId = b.data.spaceId;
        }
      }
      if (has('campana')) l.campaignId = p.campana ? find(campaigns.map((x: Row) => ({ ...x, name: x.name || x.data?.name })), p.campana, 'campaña', ['name']).id : '';
    }
    const now = nowIso();
    if (!prev) {
      l = { id: crmId('led'), stage: 'new', source: 'other', currency: 'USD', value: 0, createdOn: ctx.today(), activities: [], origin: 'claude', ...(conn.id !== 'estudio' ? { originName: conn.name } : {}), ...l };
      for (const k of ['name', 'company', 'email', 'phone', 'website', 'interest', 'notes', 'nextNote', 'brandId', 'campaignId', 'postId', 'lostReason', 'lostFrom', 'stageAt', 'wonAt', 'lostAt']) l[k] ??= '';
      l.nextAt ??= null;
      l.probability ??= null;
      l.customerId ??= null;
    }
    if (has('etapa')) {
      if (!LEAD_STAGES[p.etapa]) throw fail(`La etapa tiene que ser una de: ${Object.keys(LEAD_STAGES).join(', ')}.`);
      const reason = text(p.motivo, 200);
      if (p.etapa === 'lost' && (!prev || l.stage !== 'lost') && !reason) throw fail('Para darlo por perdido hace falta el motivo.');
      if (prev) l = applyStage(l, p.etapa, p.etapa === 'lost' ? reason : '');
      else {
        // Nace en esa etapa: sin apuntar un cambio que no hubo, pero con su fecha si ya está cerrado.
        l.stage = p.etapa;
        if (p.etapa === 'won') l.wonAt = now;
        if (p.etapa === 'lost') Object.assign(l, { lostAt: now, lostFrom: 'new', lostReason: reason });
        if (!OPEN_STAGES.includes(p.etapa)) l.nextAt = null;
      }
    }
    l.updatedAt = now;
    return l;
  }

  const leadLine = (l: Row) => {
    const parts = [str(l.name) || str(l.company) || 'Sin nombre', l.company && l.company !== l.name ? l.company : '', LEAD_STAGES[l.stage]?.[0] ?? 'Nuevo', LEAD_SOURCES[l.source] ?? '', Number(l.value) ? money(l.value, l.currency) : '', l.nextAt ? `próximo paso ${l.nextAt}` : ''];
    return parts.filter(Boolean).join(' · ') + ` · id ${l.id}`;
  };

  // ── Catálogo ──

  function toService(p: Row, prev: Row | undefined, s: Row): Row {
    const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
    const it: Row = prev ? { ...prev } : {};
    if (!prev || has('nombre')) {
      const n = text(p.nombre, 120);
      if (!n) throw fail('Le falta el nombre.');
      it.name = n;
    }
    if (has('descripcion')) it.description = text(p.descripcion, 2000);
    if (has('precio')) {
      const n = Number(p.precio);
      if (!Number.isFinite(n) || n < 0) throw fail('El precio tiene que ser un número de 0 en adelante.');
      it.price = round2(n);
    }
    if (has('moneda')) {
      if (!CURRENCIES.includes(p.moneda)) throw fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
      it.currency = p.moneda;
    }
    if (has('categoria')) it.category = text(p.categoria, 60);
    if (has('unidad')) {
      if (!(p.unidad in UNITS)) throw fail(`La unidad tiene que ser una de: ${Object.keys(UNITS).join(', ')}.`);
      it.unit = UNITS[p.unidad];
    }
    if (has('con_impuesto')) it.taxed = p.con_impuesto === true;
    if (has('archivado')) it.archived = p.archivado === true;
    const now = nowIso();
    if (!prev) {
      it.id = crmId('cat');
      it.description ??= '';
      it.price ??= 0;
      it.currency ||= str(s.currency) || 'USD';
      it.image = '';
      it.createdAt = now;
    }
    it.updatedAt = now;
    return it;
  }

  const serviceLine = (it: Row) =>
    [it.name, `${money(it.price, it.currency)}${it.unit ? ` / ${it.unit}` : ''}`, it.category, it.taxed ? 'con impuesto' : '', it.archived ? 'archivado' : ''].filter(Boolean).join(' · ') + ` · id ${it.id}`;

  // ── Documentos ──

  const docLine = (d: Row, today: string) => {
    const t = docTotals(d);
    const st = docStatus(d, today);
    const who = d.customer?.company || d.customer?.name || 'Sin cliente';
    const due = d.type === 'invoice' && st !== 'draft' && t.due > 0 ? ` · pendiente ${money(t.due, d.currency)}` : '';
    return `${d.number || 'borrador'} · ${TYPE_NAME[d.type] ?? d.type} · ${who} · ${d.issueDate || ''} · ${money(t.total, d.currency)}${due} · ${STATUS_NAME[st] ?? st} · id ${d.id}`;
  };

  /** Aplica a un documento lo que llega (`newDoc` al crear, o el borrador de antes al editar). */
  async function shapeDoc(doc: Row, p: Row, created: boolean): Promise<Row> {
    const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
    const [customers, catalog, s, spaces, projects] = await Promise.all([load('crm_customers'), load('crm_catalog'), settings(), ctx.rest('crm_spaces', `?${ALIVE}&select=id,key,name,data`), load('crm_projects')]);
    let d: Row = { ...doc };
    if (has('cliente')) {
      const c = find(customers, p.cliente, 'cliente');
      d.customerId = c.id;
      d.customer = snapshotCustomer(c);
      if (created && !has('moneda')) d.currency = str(c.currency) || str(s.currency) || 'USD';
    }
    if (has('moneda')) {
      if (!CURRENCIES.includes(p.moneda)) throw fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
      d.currency = p.moneda;
    }
    const date = (k: string, key: string) => {
      if (!has(k)) return;
      if (p[k] && !validDate(p[k])) throw fail(`«${p[k]}» no es una fecha AAAA-MM-DD.`);
      d[key] = p[k] || '';
    };
    date('fecha', 'issueDate');
    if (!d.issueDate) d.issueDate = ctx.today();
    date('vence', 'dueDate');
    date('valida_hasta', 'validUntil');
    if (has('notas')) d.notes = text(p.notas, 4000);
    if (has('titulo')) d.title = text(p.titulo, 160);
    let taxFromCatalog = false;
    if (has('lineas')) {
      const lines: Row[] = Array.isArray(p.lineas) ? p.lineas : [];
      if (!lines.length) throw fail('Hace falta al menos una línea.');
      d.items = lines.map((ln, i) => {
        let item: Row;
        if (ln.servicio) {
          const it = find(catalog, ln.servicio, 'servicio del catálogo', ['name']);
          item = lineFrom(it);
          if (it.taxed) taxFromCatalog = true;
        } else {
          item = { id: crmId('itm'), name: '', description: '', qty: 1, price: 0 };
        }
        if (ln.concepto !== undefined) item.name = text(ln.concepto, 300);
        if (ln.detalle !== undefined) item.description = text(ln.detalle, 2000);
        if (ln.cantidad !== undefined) {
          const n = Number(ln.cantidad);
          if (!Number.isFinite(n) || n <= 0) throw fail(`Línea ${i + 1}: la cantidad tiene que ser mayor que 0.`);
          item.qty = n;
        }
        if (ln.precio !== undefined) {
          const n = Number(ln.precio);
          if (!Number.isFinite(n) || n < 0) throw fail(`Línea ${i + 1}: el precio tiene que ser 0 o más.`);
          item.price = round2(n);
        }
        if (!str(item.name).trim()) throw fail(`Línea ${i + 1}: le falta el concepto (o un servicio del catálogo).`);
        return item;
      });
    }
    if (has('descuento')) {
      const x = p.descuento;
      if (!x) d.discount = null;
      else {
        const v = Number(x.valor);
        if (!['porcentaje', 'importe'].includes(x.tipo) || !Number.isFinite(v) || v < 0) throw fail('El descuento es {tipo: porcentaje o importe, valor: 0 o más}.');
        if (x.tipo === 'porcentaje' && v > 100) throw fail('Un descuento no pasa del 100 %.');
        d.discount = v ? { type: x.tipo === 'importe' ? 'amount' : 'percent', value: v } : null;
      }
    }
    if (p.sin_impuesto === true) d.tax = null;
    else if (has('impuesto')) {
      const x = p.impuesto;
      const r = Number(x?.tasa);
      if (!x || !Number.isFinite(r) || r < 0 || r > 100) throw fail('El impuesto es {nombre, tasa en %}.');
      d.tax = { label: text(x.nombre, 40) || str(s.taxLabel).trim() || 'IVA', rate: r };
    } else if (taxFromCatalog && !d.tax && ['invoice', 'quote', 'proposal'].includes(d.type)) {
      // Como `add_to_doc` del escritorio: un servicio con impuesto pone el del negocio si no había.
      const rate = Number.isFinite(Number(s.taxRate)) && s.taxRate !== '' && s.taxRate != null ? Number(s.taxRate) : 16;
      d.tax = { label: str(s.taxLabel).trim() || 'IVA', rate };
    }
    if (has('retencion')) {
      const x = p.retencion;
      const r = Number(x?.tasa);
      if (!x) d.withholding = null;
      else if (!Number.isFinite(r) || r < 0 || r > 100 || !['base', 'impuesto'].includes(x.sobre)) throw fail('La retención es {tasa en %, sobre: base o impuesto}.');
      else d.withholding = r ? { on: x.sobre === 'impuesto' ? 'tax' : 'base', rate: r } : null;
    }
    if (has('envio')) {
      const n = Number(p.envio);
      if (!Number.isFinite(n) || n < 0) throw fail('El envío tiene que ser 0 o más.');
      d.shipping = n ? { amount: round2(n) } : null;
    }
    if (has('proyecto')) {
      if (!p.proyecto) d.projectId = '';
      else {
        const pr = find(projects, p.proyecto, 'proyecto', ['name', 'code']);
        d.projectId = pr.id;
        if (pr.spaceId && !has('espacio')) d.spaceId = pr.spaceId;
      }
    }
    if (has('espacio')) {
      if (!p.espacio) delete d.spaceId;
      else d.spaceId = find(spaces.map((x: Row) => ({ ...(x.data ?? {}), id: x.id, key: x.key, name: x.name })), p.espacio, 'espacio', ['key', 'name']).id;
    }
    // Un cliente con datos fiscales por empresa: el documento lleva los de su espacio.
    const c = customers.find((x) => x.id === d.customerId);
    if (c && Array.isArray(c.billingProfiles) && c.billingProfiles.length) {
      const pr = projects.find((x) => x.id === d.projectId);
      const sid = pr?.spaceId || d.spaceId;
      const sp = spaces.find((x: Row) => x.id === sid);
      const b = sp ? billingProfileFor({ ...(sp.data ?? {}), id: sp.id }, c) : null;
      d.customer = b ? docCustomerWith(snapshotCustomer(c), b) : snapshotCustomer(c);
    }
    d.updatedAt = nowIso();
    return d;
  }

  function docView(d: Row, today: string): Row {
    const t = docTotals(d);
    const st = docStatus(d, today);
    return {
      id: d.id, tipo: TYPE_NAME[d.type] ?? d.type, numero: d.number || null, estado: STATUS_NAME[st] ?? st, titulo: d.title || null,
      cliente: d.customer ?? null, cliente_id: d.customerId || null, fecha: d.issueDate || null, vence: d.dueDate || null, valida_hasta: d.validUntil || null, moneda: d.currency,
      lineas: (Array.isArray(d.items) ? d.items : []).map((i: Row) => ({ concepto: i.name || i.description || '', detalle: i.name ? i.description || null : null, cantidad: Number(i.qty) || 0, precio: Number(i.price) || 0, importe: round2((Number(i.qty) || 0) * (Number(i.price) || 0)), unidad: UNIT_NAME[str(i.unit)] && i.unit ? UNIT_NAME[i.unit] : null, servicio: i.catalogId || null })),
      descuento: d.discount ? { tipo: d.discount.type === 'amount' ? 'importe' : 'porcentaje', valor: Number(d.discount.value) || 0 } : null,
      impuesto: d.tax ? { nombre: d.tax.label || 'IVA', tasa: Number(d.tax.rate) || 0 } : null,
      retencion: d.withholding ? { tasa: Number(d.withholding.rate) || 0, sobre: d.withholding.on === 'tax' ? 'impuesto' : 'base' } : null,
      totales: { subtotal: t.subtotal, descuento: t.discount, base: t.base, impuesto: t.tax, retencion: t.withholding, envio: t.shipping, total: t.total, cobrado: t.paid, pendiente: t.due },
      cobros: (Array.isArray(d.payments) ? d.payments : []).map((x: Row) => ({ id: x.id, fecha: x.date, importe: Number(x.amount) || 0, forma: x.method || null, nota: x.note || null, tasa: x.rate || null, recibo: x.receiptId || null })),
      forma_de_cobro: d.payment?.name || null, notas: d.notes || null, proyecto: d.projectId || null, espacio: d.spaceId || null,
      de_cotizacion: d.fromQuote || null, factura: d.invoiceNumber || null,
    };
  }

  // ── Lo que hace cada herramienta ──

  async function run(name: string, args: Row, conn: Conn): Promise<Row | null> {
    const today = ctx.today();
    switch (name) {
      case 'ver_clientes': {
        const k = norm(args.buscar);
        const list = (await load('crm_customers')).filter((c) => !k || [c.name, c.company, c.email].some((x) => norm(x).includes(k))).sort((a, b) => str(a.name).localeCompare(str(b.name), 'es'));
        return reply(list.length ? `${list.length} clientes:\n${list.slice(0, 300).map(customerLine).join('\n')}` : 'No hay clientes con eso.');
      }
      case 'ver_cliente': {
        const c = find(await load('crm_customers'), args.cliente, 'cliente');
        const out: Row = {
          id: c.id, nombre: c.name, empresa: c.company || null, correo: c.email || null, telefono: c.phone || null, rif: c.taxId || null, web: c.website || null, direccion: c.address || null, moneda: c.currency || 'USD', notas: c.notes || null,
          datos_fiscales_por_empresa: (Array.isArray(c.billingProfiles) ? c.billingProfiles : []).map((b: Row) => ({ nombre: b.label || null, razon_social: b.legalName || null, rif: b.taxId || null, direccion: b.address || null, correo: b.email || null, espacio: b.spaceId || null })),
        };
        if (ctx.can(conn, 'documentos:leer')) {
          const docs = (await loadDocs()).filter((d) => d.customerId === c.id);
          out.documentos = docs.sort((a, b) => str(b.issueDate).localeCompare(str(a.issueDate))).map((d) => docLine(d, today));
          const byCur: Row = {};
          for (const d of docs) {
            if (d.type !== 'invoice' || d.status === 'draft' || d.status === 'void') continue;
            const t = docTotals(d);
            const m = (byCur[d.currency] ??= { facturado: 0, cobrado: 0, pendiente: 0 });
            m.facturado = round2(m.facturado + t.total);
            m.cobrado = round2(m.cobrado + t.paid);
            m.pendiente = round2(m.pendiente + t.due);
          }
          out.facturas_por_moneda = byCur;
        }
        return json(out);
      }
      case 'crear_clientes': {
        const items: Row[] = Array.isArray(args.clientes) ? args.clientes : [];
        if (!items.length || items.length > 50) throw fail('Manda de 1 a 50 clientes.');
        const existing = await load('crm_customers');
        const taken = (c: Row) => existing.find((x) => (c.email && norm(x.email) === c.email) || (!c.email && norm(x.name) === norm(c.name) && norm(x.company) === norm(c.company)));
        const rows: Row[] = [];
        const skipped: string[] = [];
        const errors: string[] = [];
        items.forEach((p, i) => {
          try {
            const c = toCustomer(p);
            const dup = taken(c) || rows.find((x) => (c.email && x.email === c.email) || (!c.email && norm(x.name) === norm(c.name) && norm(x.company) === norm(c.company)));
            if (dup) skipped.push(`${c.name} (ya es ${dup.id})`);
            else rows.push(c);
          } catch (e) {
            errors.push(`#${i + 1} «${String(p?.nombre ?? '').slice(0, 60)}»: ${(e as Error).message}`);
          }
        });
        if (errors.length) throw fail(`No se creó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
        if (rows.length) await push(rows.map((c) => upsert('crm_customers', c)));
        const tail = skipped.length ? `\nYa existían (usa editar_cliente): ${skipped.join(', ')}.` : '';
        return reply(rows.length ? `Creados ${rows.length} clientes (llegan al escritorio y al teléfono al sincronizar):\n${rows.map(customerLine).join('\n')}${tail}` : `No había clientes nuevos.${tail}`);
      }
      case 'editar_cliente': {
        const list = await load('crm_customers');
        const prev = find(list, args.cliente, 'cliente');
        const changes = args.cambios ?? {};
        if (!Object.keys(changes).length) throw fail('No mandaste ningún cambio.');
        const next = toCustomer(changes, prev);
        if (next.email && list.some((x) => x.id !== prev.id && norm(x.email) === next.email)) throw fail(`Ya hay otro cliente con el correo ${next.email}.`);
        await push([upsert('crm_customers', next)]);
        return reply(`Actualizado: ${customerLine(next)}`);
      }
      case 'ver_leads': {
        if (args.etapa && !LEAD_STAGES[args.etapa]) throw fail(`La etapa tiene que ser una de: ${Object.keys(LEAD_STAGES).join(', ')}.`);
        const k = norm(args.buscar);
        const list = (await load('crm_leads'))
          .filter((l) => (!args.etapa || (l.stage || 'new') === args.etapa) && (!k || [l.name, l.company, l.email].some((x) => norm(x).includes(k))))
          .sort((a, b) => str(b.updatedAt).localeCompare(str(a.updatedAt)));
        return reply(list.length ? `${list.length} leads:\n${list.slice(0, 300).map(leadLine).join('\n')}` : 'No hay leads con eso.');
      }
      case 'crear_leads': {
        const items: Row[] = Array.isArray(args.leads) ? args.leads : [];
        if (!items.length || items.length > 50) throw fail('Manda de 1 a 50 leads.');
        const rows: Row[] = [];
        const errors: string[] = [];
        for (const [i, p] of items.entries()) {
          try {
            rows.push(await toLead(p, undefined, conn));
          } catch (e) {
            errors.push(`#${i + 1} «${String(p?.nombre ?? p?.empresa ?? '').slice(0, 60)}»: ${(e as Error).message}`);
          }
        }
        if (errors.length) throw fail(`No se creó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
        await push(rows.map((l) => upsert('crm_leads', l)));
        return reply(`Creados ${rows.length} leads (llegan al escritorio y al teléfono al sincronizar):\n${rows.map(leadLine).join('\n')}`);
      }
      case 'editar_lead': {
        const prev = find(await load('crm_leads'), args.lead, 'lead');
        const changes = args.cambios ?? {};
        if (!Object.keys(changes).length) throw fail('No mandaste ningún cambio.');
        const next = await toLead(changes, prev, conn);
        await push([upsert('crm_leads', next)]);
        return reply(`Actualizado: ${leadLine(next)}`);
      }
      case 'anotar_lead': {
        if (!ACTIVITIES[args.tipo]) throw fail(`El tipo tiene que ser uno de: ${Object.keys(ACTIVITIES).join(', ')}.`);
        const body = text(args.texto, 2000);
        if (!body) throw fail('Falta el texto.');
        const prev = find(await load('crm_leads'), args.lead, 'lead');
        const next = { ...logActivity(prev, args.tipo, body), updatedAt: nowIso() };
        await push([upsert('crm_leads', next)]);
        return reply(`Apuntado en ${leadLine(next)}`);
      }
      case 'lead_a_cliente': {
        ctx.need(conn, 'clientes:escribir');
        const [leads, customers] = await Promise.all([load('crm_leads'), load('crm_customers')]);
        const lead = find(leads, args.lead, 'lead');
        const mail = norm(lead.email);
        const existing = (lead.customerId && customers.find((c) => c.id === lead.customerId)) || (mail ? customers.find((c) => norm(c.email) === mail) : undefined);
        if (existing) {
          if (lead.customerId !== existing.id) await push([upsert('crm_leads', { ...logActivity({ ...lead, customerId: existing.id }, 'note', `Enlazado con el cliente ${existing.name}`), updatedAt: nowIso() })]);
          return reply(`Ya era cliente: ${customerLine(existing)}. El lead queda enlazado.`);
        }
        const c = customerFromLead(lead, today);
        const linked = { ...logActivity({ ...lead, customerId: c.id }, 'note', `Ahora es cliente: ${c.name}`), updatedAt: nowIso() };
        await push([upsert('crm_customers', c), upsert('crm_leads', linked)]);
        return reply(`Ahora es cliente: ${customerLine(c)}`);
      }
      case 'ver_catalogo': {
        const k = norm(args.buscar);
        const cat = norm(args.categoria);
        const list = (await load('crm_catalog'))
          .filter((it) => (args.archivados === true || !it.archived) && (!cat || norm(it.category) === cat) && (!k || [it.name, it.description].some((x) => norm(x).includes(k))))
          .sort((a, b) => str(a.name).localeCompare(str(b.name), 'es'));
        return reply(list.length ? `${list.length} servicios:\n${list.map(serviceLine).join('\n')}` : 'No hay servicios con eso.');
      }
      case 'crear_servicios': {
        const items: Row[] = Array.isArray(args.servicios) ? args.servicios : [];
        if (!items.length || items.length > 50) throw fail('Manda de 1 a 50 servicios.');
        const [existing, s] = await Promise.all([load('crm_catalog'), settings()]);
        const names = new Set(existing.map((x) => norm(x.name)));
        const rows: Row[] = [];
        const skipped: string[] = [];
        const errors: string[] = [];
        items.forEach((p, i) => {
          try {
            const it = toService(p, undefined, s);
            if (names.has(norm(it.name))) skipped.push(it.name);
            else {
              rows.push(it);
              names.add(norm(it.name));
            }
          } catch (e) {
            errors.push(`#${i + 1} «${String(p?.nombre ?? '').slice(0, 60)}»: ${(e as Error).message}`);
          }
        });
        if (errors.length) throw fail(`No se creó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
        if (rows.length) await push(rows.map((it) => upsert('crm_catalog', it)));
        const tail = skipped.length ? `\nYa existían (usa editar_servicio): ${skipped.join(', ')}.` : '';
        return reply(rows.length ? `Añadidos ${rows.length} servicios al catálogo:\n${rows.map(serviceLine).join('\n')}${tail}` : `No había servicios nuevos.${tail}`);
      }
      case 'editar_servicio': {
        const [list, s] = await Promise.all([load('crm_catalog'), settings()]);
        const prev = find(list, args.servicio, 'servicio', ['name']);
        const changes = args.cambios ?? {};
        if (!Object.keys(changes).length) throw fail('No mandaste ningún cambio.');
        const next = toService(changes, prev, s);
        if (list.some((x) => x.id !== prev.id && norm(x.name) === norm(next.name))) throw fail(`Ya hay otro servicio llamado «${next.name}».`);
        await push([upsert('crm_catalog', next)]);
        return reply(`Actualizado: ${serviceLine(next)}`);
      }
      case 'ver_documentos': {
        const docs = await loadDocs();
        const type = args.tipo === 'recibo' ? 'receipt' : DOC_TYPES[args.tipo] ?? '';
        let customerId = '';
        if (args.cliente) customerId = find(await load('crm_customers'), args.cliente, 'cliente').id;
        for (const k of ['desde', 'hasta']) if (args[k] && !validDate(args[k])) throw fail(`«${args[k]}» no es una fecha AAAA-MM-DD.`);
        const list = docs
          .filter((d) => (!type || d.type === type) && (!customerId || d.customerId === customerId) && (!args.desde || str(d.issueDate) >= args.desde) && (!args.hasta || str(d.issueDate) <= args.hasta) && (!args.estado || docStatus(d, today) === args.estado))
          .sort((a, b) => str(b.issueDate).localeCompare(str(a.issueDate)) || str(b.number).localeCompare(str(a.number)));
        return reply(list.length ? `${list.length} documentos:\n${list.slice(0, 300).map((d) => docLine(d, today)).join('\n')}` : 'No hay documentos con eso.');
      }
      case 'ver_documento':
        return json(docView(findDoc(await loadDocs(), args.documento), today));
      case 'crear_documento': {
        const type = DOC_TYPES[args.tipo];
        if (!type) throw fail('El tipo tiene que ser factura, cotizacion o propuesta.');
        if (!String(args.cliente ?? '').trim()) throw fail('Falta el cliente.');
        if (!Array.isArray(args.lineas) || !args.lineas.length) throw fail('Hace falta al menos una línea.');
        const [s, templates] = await Promise.all([settings(), load('crm_paytemplates')]);
        const base = newDoc(s, templates, type, null, today);
        const doc = await shapeDoc({ ...base, origin: 'claude', ...(conn.id !== 'estudio' ? { originName: conn.name } : {}), createdAt: nowIso() }, args, true);
        await push([upsert('crm_docs', doc)]);
        return reply(`Creado en borrador: ${docLine(doc, today)}. Emitirlo es aparte, cuando el dueño lo pida.`);
      }
      case 'editar_documento': {
        const prev = findDoc(await loadDocs(), args.documento);
        if (prev.status !== 'draft' || prev.number) throw fail(`${prev.number || 'Ese documento'} ya está emitido: no se cambia.`);
        if (prev.type === 'receipt') throw fail('Los recibos no se cambian.');
        const changes = args.cambios ?? {};
        if (!Object.keys(changes).length) throw fail('No mandaste ningún cambio.');
        const next = await shapeDoc(prev, changes, false);
        await push([upsert('crm_docs', next)]);
        return reply(`Actualizado: ${docLine(next, today)}`);
      }
      case 'emitir_documento': {
        const prev = findDoc(await loadDocs(), args.documento);
        if (prev.status !== 'draft') throw fail(`${prev.number || 'Ese documento'} ya está emitido.`);
        if (prev.type === 'receipt') throw fail('Los recibos se emiten solos con su cobro.');
        const items: Row[] = Array.isArray(prev.items) ? prev.items : [];
        if (!str(prev.customer?.name) && !str(prev.customer?.company)) throw fail('Le falta el cliente: ponlo con editar_documento.');
        if (!items.some((i) => str(i.name).trim())) throw fail('Le falta al menos una línea con concepto.');
        if (prev.type === 'invoice' && !(docTotals(prev).total > 0)) throw fail('Una factura en 0 no se emite: revisa las líneas.');
        const next = { ...prev, status: 'sent', updatedAt: nowIso() };
        const [res] = await push([upsert('crm_docs', next)]);
        const number = res?.number || '';
        return reply(`Emitido${number ? ` con el número ${number}` : ''}: ${docLine({ ...next, number }, today)}. No se le ha enviado al cliente.`);
      }
      case 'apuntar_cobro': {
        const doc = findDoc(await loadDocs(), args.documento);
        if (doc.type !== 'invoice') throw fail('Los cobros se apuntan en las facturas.');
        if (doc.status === 'draft' || !doc.number) throw fail('Esa factura sigue en borrador: emítela antes de apuntar cobros.');
        if (doc.status === 'void') throw fail('Esa factura está anulada.');
        const t = docTotals(doc);
        if (docStatus(doc, today) === 'paid' || t.due <= 0) throw fail('Esa factura ya está pagada.');
        const amount = round2(args.importe);
        if (!(amount > 0)) throw fail('El importe tiene que ser mayor que cero.');
        if (amount > t.due + 0.005 && args.confirmado !== true) throw fail(`El cobro (${money(amount, doc.currency)}) pasa del saldo (${money(t.due, doc.currency)}): si el dueño lo confirma, manda confirmado = true.`);
        if (args.fecha && !validDate(args.fecha)) throw fail(`«${args.fecha}» no es una fecha AAAA-MM-DD.`);
        // La misma petición repetida (se cortó y se reintentó) no debe cobrar dos veces.
        const twin = (Array.isArray(doc.payments) ? doc.payments : []).find((x: Row) => round2(x.amount) === amount && x.date === (args.fecha || today) && str(x.note).trim() === text(args.nota, 300));
        if (twin && args.confirmado !== true) throw fail(`Ya hay un cobro igual (${money(amount, doc.currency)} del ${twin.date}, id ${twin.id}): si es otro distinto, manda confirmado = true.`);
        const s = await settings();
        const base = str(s.currency) || 'USD';
        const pay: Row = { id: crmId('pay'), date: args.fecha || today, amount, method: text(args.forma, 60) || str(doc.payment?.name), note: text(args.nota, 300), receiptId: '' };
        if (doc.currency !== base) {
          const fallback = doc.equiv?.currency === base && Number(doc.equiv.rate) > 0 ? Number(doc.equiv.rate) : 0;
          const rate = args.tasa !== undefined ? Number(args.tasa) : fallback;
          if (!(rate > 0)) throw fail(`La factura está en ${doc.currency}: hace falta la tasa del día para pasarlo a ${base}.`);
          Object.assign(pay, { rate, rateBase: base, rateSource: text(args.fuente_tasa, 60) });
        }
        const ops: Row[] = [];
        let receipt: Row | null = null;
        if (args.recibo === true) {
          receipt = receiptFor(doc, pay, round2(t.due - amount));
          pay.receiptId = receipt.id;
          ops.push(upsert('crm_docs', receipt));
        }
        ops.push({ table: 'crm_doc_payments', op: 'upsert', id: pay.id, row: { id: pay.id, doc_id: doc.id, data: { ...pay, docId: doc.id } } });
        ops.push(upsert('crm_docs', { ...doc, payments: [...(Array.isArray(doc.payments) ? doc.payments : []), pay], updatedAt: nowIso() }));
        const results = await push(ops);
        const receiptNumber = receipt ? results.find((r) => r.id === receipt!.id)?.number : '';
        const after = round2(Math.max(0, t.due - amount));
        return reply(`Cobro de ${money(amount, doc.currency)} apuntado en ${doc.number}. Queda pendiente ${money(after, doc.currency)}.${receipt ? ` Recibo ${receiptNumber || 'creado'}.` : ''} Id del cobro: ${pay.id}.`);
      }
      case 'borrar': {
        if (args.confirmado !== true) throw fail('Solo se borra si el dueño lo pidió y lo confirmó: entonces manda confirmado = true.');
        const area: Record<string, [string, string]> = { cliente: ['crm_customers', 'clientes:escribir'], lead: ['crm_leads', 'leads:escribir'], servicio: ['crm_catalog', 'catalogo:escribir'], documento: ['crm_docs', 'documentos:escribir'] };
        const pair = area[args.tipo];
        if (!pair) throw fail('El tipo tiene que ser cliente, lead, servicio o documento.');
        ctx.need(conn, pair[1]);
        let id = String(args.id ?? '');
        let label = '';
        if (args.tipo === 'documento') {
          const d = findDoc(await loadDocs(), id);
          if (d.status !== 'draft' || d.number) throw fail(`${d.number || 'Ese documento'} ya está emitido: no se borra.`);
          id = d.id;
          label = `el borrador ${TYPE_NAME[d.type] ?? ''} de ${d.customer?.name || 'sin cliente'}`;
        } else {
          const list = await load(pair[0]);
          const row = list.find((x) => x.id === id);
          if (!row) throw fail(`No hay ningún ${args.tipo} con ese id.`);
          if (args.tipo === 'cliente') {
            const n = (await loadDocs()).filter((d) => d.customerId === id).length;
            if (n) throw fail(`${row.name} tiene ${n} documentos: no se borra.`);
          }
          label = `${args.tipo} «${row.name || row.company || id}»`;
        }
        await push([{ table: pair[0], op: 'delete', id }]);
        return reply(`Quitado ${label}. Se puede recuperar desde Supabase.`);
      }
    }
    return null;
  }

  return { run };
}
