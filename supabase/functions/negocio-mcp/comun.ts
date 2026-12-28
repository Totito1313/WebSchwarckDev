// Lo que comparten las partes del conector (Ventas, Trabajo, Páginas y Dinero): los textos, las
// fechas y el dinero, y cómo se lee y se escribe en la base.
//
// Se escribe con `negocio_conector_push`, que es `crm_sync_push` de las apps: las mismas filas, con
// la numeración de los documentos y los candados de Supabase.

export type Row = Record<string, any>;
export interface Conn {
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
  /** Un enlace de una hora para abrir un archivo guardado (`storage://…`). */
  signed: (uri: unknown) => Promise<string | null>;
}
/** Una herramienta: `scopes`, con cualquiera de ellos se ve; `also`, además hacen falta todos estos. */
export interface Tool {
  name: string;
  scopes: string[];
  also?: string[];
  description: string;
  inputSchema: Row;
  annotations?: Row;
}

export const CURRENCIES = ['USD', 'EUR', 'USDT', 'VES'];
export const ALIVE = 'deleted_at=is.null';
/** Los iconos que se pueden elegir para una marca, una campaña o un espacio (`MARK_ICONS`). */
export const ICONS = ['briefcase', 'rocket', 'megaphone', 'heart', 'star', 'bulb', 'globe', 'house', 'persons', 'shield', 'bolt', 'palette', 'code', 'book', 'chart', 'box', 'phone', 'wallet', 'flag', 'sparkles', 'tag', 'display', 'money', 'calendar', 'picture', 'wrench', 'thumbs', 'pin'];

// ── Textos, números y fechas ──

let seq = 0;
/** Un id como `gen_crm_id` del escritorio y `genCrmId` del teléfono: `m{tipo}_{ms}_{n}`. */
export const crmId = (prefix: string) => `m${prefix}_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 4096)).toString(16)}`;
export const round2 = (n: unknown) => Math.round((Number(n) || 0) * 100) / 100;
export const str = (v: unknown) => (typeof v === 'string' ? v : '');
export const text = (v: unknown, max: number) => (typeof v === 'string' && v.trim() ? v.trim().slice(0, max) : '');
export const norm = (s: unknown) => String(s ?? '').trim().toLowerCase();
export const list = (v: unknown): Row[] => (Array.isArray(v) ? v : []);
export const has = (o: Row, k: string) => Object.prototype.hasOwnProperty.call(o, k);
const DATE = /^\d{4}-\d{2}-\d{2}$/;
export const validDate = (s: unknown): s is string => typeof s === 'string' && DATE.test(s) && !Number.isNaN(Date.parse(`${s}T12:00:00Z`)) && new Date(`${s}T12:00:00Z`).toISOString().startsWith(s);
export const addDays = (day: string, n: number) => new Date(Date.parse(`${day}T12:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
export const nowIso = () => new Date().toISOString();
/** «1.234,56 USD», como `amountText` de las apps (con el punto también en los miles de cuatro cifras). */
export function money(n: number, cur: string): string {
  const v = round2(n);
  const [int, dec] = Math.abs(v).toFixed(2).split('.');
  return `${v < 0 ? '-' : ''}${int.replace(/\B(?=(\d{3})+(?!\d))/g, '.')},${dec} ${cur || 'USD'}`;
}

const MONTHS = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sept', 'oct', 'nov', 'dic'];
/** «7 dic» (`short_date_es`). */
export const shortDate = (iso: string) => (validDate(iso) ? `${Number(iso.slice(8))} ${MONTHS[Number(iso.slice(5, 7)) - 1]}` : '');
/** «7 dic 2026» (`date_text_es`). */
export const dateText = (iso: string) => (validDate(iso) ? `${shortDate(iso)} ${iso.slice(0, 4)}` : '');

const STRENGTH: Row = { EUR: 4, USD: 3, USDT: 2, VES: 1 };
/** Pasa un importe de una moneda a otra con la tasa «1 [la más fuerte] = tasa [la más débil]». */
export function convert(amount: number, from: string, to: string, rate: unknown): number | null {
  if (from === to) return amount;
  if (!(Number(rate) > 0)) return null;
  return (STRENGTH[from] ?? 0) >= (STRENGTH[to] ?? 0) ? amount * Number(rate) : amount / Number(rate);
}

// ── La base ──

/** Cuántas filas se piden de una vez: el tope de PostgREST en Supabase. */
const PAGE = 1000;
/** Cuántas operaciones admite `crm_sync_push` de una vez (y van juntas: o todas o ninguna). */
export const MAX_OPS = 100;

export function store(ctx: Ctx) {
  const fail = ctx.fail;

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
  const loadSpaces = async (): Promise<Row[]> => (await rows('crm_spaces', 'id,key,name,data')).map((x: Row) => ({ ...(x.data ?? {}), id: x.id, key: x.key, name: x.name }));
  const settings = async (): Promise<Row> => (await ctx.rest('crm_settings', `?id=eq.default&select=data`))[0]?.data ?? {};

  /** Escribe como las apps (`crm_sync_push`): devuelve lo que dijo el servidor de cada fila. */
  async function push(ops: Row[]): Promise<Row[]> {
    const results: Row[] = [];
    for (let i = 0; i < ops.length; i += MAX_OPS) {
      const out = await ctx.rpc('negocio_conector_push', { p_ops: ops.slice(i, i + MAX_OPS) }).catch((e: Error) => {
        // Cada fila tiene un tope de tamaño en la base.
        throw /check constraint/i.test(String(e?.message)) ? fail('No cabe: ese texto es demasiado largo para guardarlo en una sola ficha.') : e;
      });
      results.push(...list(out?.results));
    }
    for (const op of ops) {
      const r = results.find((x) => x.table === op.table && x.id === op.id);
      if (!r || (r.ok !== true && r.locked !== true)) throw fail('Supabase no guardó el cambio; vuelve a intentarlo.');
    }
    return results;
  }
  const upsert = (table: string, data: Row): Row => ({ table, op: 'upsert', id: data.id, row: { id: data.id, data } });
  const remove = (table: string, id: string): Row => ({ table, op: 'delete', id });

  /** Uno por id, correo o nombre (o empresa); si el nombre lo comparten varios, pide el id. */
  function find(all: Row[], key: unknown, what: string, fields = ['email', 'name', 'company']): Row {
    const k = norm(key);
    if (!k) throw fail(`Falta ${what}.`);
    const byId = all.find((x) => norm(x.id) === k);
    if (byId) return byId;
    for (const f of fields) {
      const hits = all.filter((x) => norm(x[f]) === k);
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
  const findSpace = (spaces: Row[], key: unknown): Row => find(spaces, key, 'espacio', ['key', 'name']);

  /** Una fecha que llega (vacía la quita), o el aviso. */
  function day(v: unknown): string {
    if (v === '' || v == null) return '';
    if (!validDate(v)) throw fail(`«${String(v)}» no es una fecha AAAA-MM-DD.`);
    return v;
  }
  /** Un número de 0 en adelante, o el aviso. */
  function amount(v: unknown, what: string): number {
    const n = Number(v);
    if (v === null || v === '' || !Number.isFinite(n) || n < 0) throw fail(`${what} tiene que ser un número de 0 en adelante.`);
    return round2(n);
  }
  function currency(v: unknown): string {
    if (!CURRENCIES.includes(String(v))) throw fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
    return String(v);
  }
  /** Una de las opciones de un campo, traducida a la clave que guardan las apps. */
  function option(map: Row, v: unknown, what: string): any {
    if (typeof v !== 'string' || !has(map, v)) throw fail(`${what} tiene que ser: ${Object.keys(map).join(', ')}.`);
    return map[v];
  }
  /** Los cambios de una edición: hace falta al menos uno. */
  function changes(args: Row): Row {
    const c = args.cambios ?? {};
    if (typeof c !== 'object' || !Object.keys(c).length) throw fail('No mandaste ningún cambio.');
    return c;
  }
  /** Crea varios de una vez: todo o nada, con cada error en su línea. */
  async function every<T>(items: unknown, max: number, what: string, make: (p: Row, i: number) => T | Promise<T>): Promise<T[]> {
    const all = list(items);
    if (!all.length || all.length > max) throw fail(`Manda de 1 a ${max} ${what}.`);
    const out: T[] = [];
    const errors: string[] = [];
    for (const [i, p] of all.entries()) {
      try {
        out.push(await make(p ?? {}, i));
      } catch (e) {
        errors.push(`#${i + 1} «${String(p?.titulo ?? p?.nombre ?? p?.tarea ?? p?.proyecto ?? '').slice(0, 60)}»: ${(e as Error).message}`);
      }
    }
    if (errors.length) throw fail(`No se guardó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
    return out;
  }
  /** De dónde viene una fila nueva: sale como «agregado por MCP». */
  const origin = (conn: Conn): Row => ({ origin: 'mcp', ...(conn.id !== 'estudio' ? { originName: conn.name } : {}) });

  return { rows, load, loadDocs, loadSpaces, settings, push, upsert, remove, find, findDoc, findSpace, day, amount, currency, option, changes, every, origin };
}

export const reply = (body: string): Row => ({ content: [{ type: 'text', text: body }] });
export const json = (v: unknown): Row => reply(JSON.stringify(v, null, 2));
