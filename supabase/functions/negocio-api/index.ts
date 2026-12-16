// API de Negocio: marcas, campañas y publicaciones del estudio para otras aplicaciones.
//
//   https://<proyecto>.supabase.co/functions/v1/negocio-api/v1/<recurso>
//   Authorization: Bearer nk_…
//
// Cada integración tiene su llave con permisos concretos (Mi negocio › Conexiones del escritorio) y
// 120 peticiones por minuto. Escribe las mismas filas que el escritorio y el teléfono, que reciben
// el cambio en la siguiente sincronización. No borra nada. No lleva CORS a propósito: una llave no
// puede ir en una página web. Se despliega con verify_jwt = false: la llave es la comprobación.
// La guía está en docs/api-negocio.md.

const env = (k: string) => (globalThis as any).Deno?.env.get(k) ?? '';
const SUPABASE_URL = env('SUPABASE_URL');
const SECRET_KEY = (() => {
  try {
    return JSON.parse(env('SUPABASE_SECRET_KEYS'))['default'] as string;
  } catch {
    return env('SUPABASE_SERVICE_ROLE_KEY');
  }
})();

type Row = Record<string, any>;

/** Un error que se le cuenta a quien llama. */
export class Fail extends Error {
  status: number;
  code: string;
  fields?: Row;
  constructor(status: number, code: string, message: string, fields?: Row) {
    super(message);
    this.status = status;
    this.code = code;
    this.fields = fields;
  }
}

async function sb(path: string, { method = 'GET', body, headers = {} }: { method?: string; body?: unknown; headers?: Record<string, string> } = {}) {
  const auth: Record<string, string> = SECRET_KEY.startsWith('sb_') ? { apikey: SECRET_KEY } : { apikey: SECRET_KEY, authorization: `Bearer ${SECRET_KEY}` };
  const res = await fetch(`${SUPABASE_URL}${path}`, {
    method,
    headers: { ...auth, ...(body !== undefined ? { 'content-type': 'application/json' } : {}), ...headers },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) throw new Error(data?.message || `Supabase respondió ${res.status}.`);
  return data;
}
const rest = (table: string, query = '', opts = {}) => sb(`/rest/v1/${table}${query}`, opts);
/** El valor de un filtro sencillo (`id=eq.…`). Sin comillas: PostgREST las toma como parte del valor. */
const raw = (v: string) => encodeURIComponent(v);
/** El valor dentro de `or=(…)`, donde sí hay que envolverlo. */
const q = (v: string) => encodeURIComponent(`"${v.replaceAll('\\', '\\\\').replaceAll('"', '\\"')}"`);

// ── Los campos de cada recurso: cómo se llaman aquí y cómo los guarda el escritorio ──

type Kind = 'text' | 'lines' | 'date' | 'time' | 'num' | 'url' | 'enum' | 'brand' | 'campaign' | 'colors' | 'metrics' | 'meta_metrics' | 'ads' | 'monthly';
interface Field {
  api: string;
  key: string;
  kind: Kind;
  max?: number;
  values?: Record<string, string>;
  required?: boolean;
  initial?: unknown;
}
const same = (list: string[]) => Object.fromEntries(list.map((x) => [x, x]));

const ROLES = { atraccion: 'tof', autoridad: 'mof', conversion: 'bof', comunidad: 'com' };
const POST_STATUS = same(['idea', 'guion', 'diseno', 'aprobado', 'programado', 'publicado']);
/** Las etapas que piden el permiso de publicar. */
const FINAL = ['aprobado', 'programado', 'publicado'];
const METRICS: Record<string, string> = { alcance: 'reach', me_gusta: 'likes', comentarios: 'comments', guardados: 'saves', compartidos: 'shares', clics: 'clicks', seguidores: 'follows' };
const CAMPAIGN_META_NUMS: Record<string, [string, boolean]> = {
  impresiones: ['impressions', true], alcance: ['reach', true], resultados: ['results', true],
  coste_por_resultado: ['costPerResult', false], clics_enlace: ['linkClicks', true], clics_todos: ['clicks', true],
  cpc: ['cpc', false], coste_visita_destino: ['costPerLpv', false], visitas_destino: ['landingPageViews', true], compras: ['purchases', true],
};
const AD_CHANNELS = ['instagram', 'tiktok', 'facebook', 'youtube', 'linkedin', 'whatsapp'];
const AD_STATUS: Record<string, string> = { borrador: 'draft', activo: 'active', pausado: 'paused', terminado: 'ended' };
const COLORS: Record<string, string> = { principal: 'primary', secundario: 'secondary', acento: 'accent' };

interface Resource {
  table: string;
  scope: string;
  prefix: string;
  one: string;
  fields: Field[];
  columns: (d: Row) => Row;
  blank: Row;
}

export const RESOURCES: Record<string, Resource> = {
  marcas: {
    table: 'crm_brands',
    scope: 'marcas',
    prefix: 'mbrd',
    one: 'marca',
    columns: (d) => ({ name: d.name }),
    blank: { handle: '', industry: '', tone: '', fonts: '', guidelines: '', audience: '', pillars: '', hashtags: '', hashtagSets: '', cta: '', link: '', logo: '', cadence: 0, followers: 0, colors: { primary: '#1d2126', secondary: '#00b8d4', accent: '#1f9d46' }, assets: [], svgs: [] },
    fields: [
      { api: 'nombre', key: 'name', kind: 'text', max: 80, required: true },
      { api: 'usuario', key: 'handle', kind: 'text', max: 60 },
      { api: 'sector', key: 'industry', kind: 'text', max: 160 },
      { api: 'tono', key: 'tone', kind: 'text', max: 1000 },
      { api: 'publico', key: 'audience', kind: 'text', max: 2000 },
      { api: 'pilares', key: 'pillars', kind: 'lines', max: 2000 },
      { api: 'hashtags', key: 'hashtags', kind: 'text', max: 1000 },
      { api: 'cadencia', key: 'cadence', kind: 'num', max: 50 },
      { api: 'seguidores', key: 'followers', kind: 'num', max: 1e10 },
      { api: 'llamada_a_la_accion', key: 'cta', kind: 'text', max: 200 },
      { api: 'enlace', key: 'link', kind: 'url', max: 300 },
      { api: 'tipografia', key: 'fonts', kind: 'text', max: 160 },
      { api: 'pautas', key: 'guidelines', kind: 'text', max: 3000 },
      { api: 'colores', key: 'colors', kind: 'colors' },
    ],
  },
  campanas: {
    table: 'crm_campaigns',
    scope: 'campanas',
    prefix: 'mcmp',
    one: 'campaña',
    columns: (d) => ({ name: d.name, brand_id: d.brandId, status: d.status, start_date: d.start, end_date: d.end }),
    blank: { brandId: '', status: 'planned', start: '', end: '', goal: '', budget: 0, spent: 0, currency: 'USD', leadsTarget: 0, color: '#00b8d4', notes: '' },
    fields: [
      { api: 'nombre', key: 'name', kind: 'text', max: 120, required: true },
      { api: 'marca', key: 'brandId', kind: 'brand', required: true },
      { api: 'estado', key: 'status', kind: 'enum', values: { planificada: 'planned', en_marcha: 'active', pausada: 'paused', terminada: 'done' } },
      { api: 'plataforma', key: 'platform', kind: 'enum', values: { meta: 'meta', google: 'google', tiktok: 'tiktok', linkedin: 'linkedin', organica: 'organic', otra: 'other' } },
      { api: 'tipo_campana', key: 'campaignType', kind: 'enum', values: { pago: 'paid', organica: 'organic', mixta: 'mixed', lanzamiento: 'launch', siempre_activa: 'evergreen', testing: 'testing' } },
      { api: 'desde', key: 'start', kind: 'date' },
      { api: 'hasta', key: 'end', kind: 'date' },
      { api: 'objetivo', key: 'goal', kind: 'text', max: 1000 },
      { api: 'tipo', key: 'objective', kind: 'enum', values: { reconocimiento: 'awareness', trafico: 'traffic', interaccion: 'engagement', clientes_potenciales: 'leads', app: 'app', ventas: 'sales' } },
      { api: 'enlace', key: 'url', kind: 'url', max: 500 },
      { api: 'presupuesto', key: 'budget', kind: 'num', max: 1e9 },
      { api: 'tipo_presupuesto', key: 'budgetType', kind: 'enum', values: { diario: 'daily', total: 'lifetime' } },
      { api: 'gastado', key: 'spent', kind: 'num', max: 1e9 },
      { api: 'moneda', key: 'currency', kind: 'enum', values: same(['USD', 'EUR', 'USDT', 'VES']) },
      { api: 'leads_esperados', key: 'leadsTarget', kind: 'num', max: 1e6 },
      { api: 'entrega', key: 'delivery', kind: 'text', max: 60 },
      { api: 'periodo_desde', key: 'reportStart', kind: 'date' },
      { api: 'periodo_hasta', key: 'reportEnd', kind: 'date' },
      { api: 'atribucion', key: 'attribution', kind: 'text', max: 200 },
      { api: 'metricas', key: 'meta', kind: 'meta_metrics' },
      { api: 'anuncios', key: 'ads', kind: 'ads' },
      { api: 'mensual', key: 'monthly', kind: 'monthly' },
      { api: 'notas', key: 'notes', kind: 'text', max: 4000 },
    ],
  },
  publicaciones: {
    table: 'crm_posts',
    scope: 'publicaciones',
    prefix: 'mpst',
    one: 'publicación',
    columns: (d) => ({ title: d.title, brand_id: d.brandId, campaign_id: d.campaignId, status: d.status, date: d.date }),
    blank: { campaignId: '', time: '12:00', format: 'reel', category: 'Producto', role: 'tof', status: 'idea', color: '#00b8d4', pillar: '', visualScript: '', copyIg: '', copyFb: '', notes: '', url: '', assignee: '', assetUrl: '', metrics: {} },
    fields: [
      { api: 'titulo', key: 'title', kind: 'text', max: 160, required: true },
      { api: 'marca', key: 'brandId', kind: 'brand', required: true },
      { api: 'fecha', key: 'date', kind: 'date', required: true },
      { api: 'hora', key: 'time', kind: 'time' },
      { api: 'formato', key: 'format', kind: 'enum', values: same(['reel', 'carrusel', 'imagen', 'historia', 'video']) },
      { api: 'papel', key: 'role', kind: 'enum', values: ROLES },
      { api: 'categoria', key: 'category', kind: 'enum', values: same(['Lanzamiento', 'Producto', 'Educativo', 'Testimonio', 'Detrás de cámaras', 'Promoción', 'Comunidad', 'Tendencia']) },
      { api: 'estado', key: 'status', kind: 'enum', values: POST_STATUS },
      { api: 'campana', key: 'campaignId', kind: 'campaign' },
      { api: 'pilar', key: 'pillar', kind: 'text', max: 120 },
      { api: 'guion', key: 'visualScript', kind: 'text', max: 4000 },
      { api: 'copy', key: 'copyIg', kind: 'text', max: 2200 },
      { api: 'copy_facebook', key: 'copyFb', kind: 'text', max: 5000 },
      { api: 'hashtags', key: 'hashtags', kind: 'text', max: 600 },
      { api: 'notas', key: 'notes', kind: 'text', max: 2000 },
      { api: 'enlace', key: 'url', kind: 'url', max: 500 },
      { api: 'resultados', key: 'metrics', kind: 'metrics' },
    ],
  },
};

export const SCOPES = ['marcas:leer', 'marcas:escribir', 'campanas:leer', 'campanas:escribir', 'publicaciones:leer', 'publicaciones:escribir', 'publicaciones:publicar', 'resultados:escribir'];
/** Los campos que son resultados: los apunta quien tiene `resultados:escribir`. */
const RESULT_FIELDS = ['resultados', 'enlace'];

// ── Validar lo que llega ──

const ID = /^[A-Za-z0-9_-]{6,64}$/;
const HEX = /^#[0-9a-fA-F]{6}$/;
export const validDate = (s: unknown) => typeof s === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(s) && !Number.isNaN(Date.parse(`${s}T12:00:00Z`)) && new Date(`${s}T12:00:00Z`).toISOString().startsWith(s);

/** Las marcas y las campañas que nombra una petición (se leen una vez). */
interface Known {
  brands: Row[];
  campaigns: Row[];
}

/** El valor guardado de un campo, o un mensaje de por qué no vale. */
function parse(f: Field, v: unknown, known: Known): { value: unknown } | { error: string } {
  const bad = (error: string) => ({ error });
  if (v === null || v === '') {
    if (f.required) return bad('No puede quedar vacío.');
    if (f.kind === 'enum') return bad(`Tiene que ser uno de: ${Object.keys(f.values!).join(', ')}.`);
    if (f.kind === 'num') return { value: 0 };
    if (f.kind === 'metrics' || f.kind === 'colors' || f.kind === 'meta_metrics') return { value: {} };
    if (f.kind === 'ads' || f.kind === 'monthly') return { value: [] };
    return { value: '' };
  }
  switch (f.kind) {
    case 'text': {
      if (typeof v !== 'string') return bad('Tiene que ser texto.');
      const t = v.trim();
      if (f.required && !t) return bad('No puede quedar vacío.');
      return t.length > f.max! ? bad(`Como mucho ${f.max} caracteres (tiene ${t.length}).`) : { value: t };
    }
    case 'lines': {
      if (!Array.isArray(v) || v.some((x) => typeof x !== 'string')) return bad('Tiene que ser una lista de textos.');
      const t = v.map((x: string) => x.replaceAll('\n', ' ').trim()).filter(Boolean).join('\n');
      return t.length > f.max! ? bad(`Como mucho ${f.max} caracteres en total.`) : { value: t };
    }
    case 'date':
      return validDate(v) ? { value: v } : bad('Tiene que ser una fecha AAAA-MM-DD.');
    case 'time':
      return typeof v === 'string' && /^([01]\d|2[0-3]):[0-5]\d$/.test(v) ? { value: v } : bad('Tiene que ser una hora HH:MM.');
    case 'num':
      return typeof v === 'number' && Number.isFinite(v) && v >= 0 && v <= f.max! ? { value: v } : bad(`Tiene que ser un número entre 0 y ${f.max}.`);
    case 'url':
      return typeof v === 'string' && /^https?:\/\/\S+$/.test(v) && v.length <= f.max! ? { value: v } : bad('Tiene que ser una dirección http(s)://…');
    case 'enum':
      return typeof v === 'string' && Object.hasOwn(f.values!, v) ? { value: f.values![v] } : bad(`Tiene que ser uno de: ${Object.keys(f.values!).join(', ')}.`);
    case 'brand':
      return known.brands.some((b) => b.id === v) ? { value: v } : bad('No hay ninguna marca con ese id.');
    case 'campaign':
      return known.campaigns.some((c) => c.id === v) ? { value: v } : bad('No hay ninguna campaña con ese id.');
    case 'colors': {
      if (typeof v !== 'object' || Array.isArray(v)) return bad('Tiene que ser { principal, secundario, acento }.');
      const out: Row = {};
      for (const [k, c] of Object.entries(v as Row)) {
        if (!Object.hasOwn(COLORS, k)) return bad(`«${k}» no es un color: usa ${Object.keys(COLORS).join(', ')}.`);
        if (!HEX.test(String(c))) return bad(`«${k}» tiene que ir en hexadecimal (#1d2126).`);
        out[COLORS[k]] = String(c).toLowerCase();
      }
      return { value: out };
    }
    case 'metrics': {
      if (typeof v !== 'object' || Array.isArray(v)) return bad(`Tiene que ser un objeto con: ${Object.keys(METRICS).join(', ')}.`);
      const out: Row = {};
      for (const [k, n] of Object.entries(v as Row)) {
        if (!Object.hasOwn(METRICS, k)) return bad(`«${k}» no es un resultado: usa ${Object.keys(METRICS).join(', ')}.`);
        if (typeof n !== 'number' || !Number.isFinite(n) || n < 0 || n > 1e12) return bad(`«${k}» tiene que ser un número de 0 en adelante.`);
        out[METRICS[k]] = Math.round(n);
      }
      return { value: out };
    }
    case 'meta_metrics': {
      if (typeof v !== 'object' || Array.isArray(v)) return bad('Tiene que ser un objeto con las métricas de la campaña.');
      const out: Row = {};
      for (const [k, val] of Object.entries(v as Row)) {
        if (k === 'indicador_resultado') {
          if (typeof val !== 'string' || val.length > 120) return bad('«indicador_resultado» tiene que ser texto de hasta 120 caracteres.');
          out.resultIndicator = val.trim();
        } else if (Object.hasOwn(CAMPAIGN_META_NUMS, k)) {
          const [key, isInt] = CAMPAIGN_META_NUMS[k];
          if (typeof val !== 'number' || !Number.isFinite(val) || val < 0 || val > 1e12) return bad(`«${k}» tiene que ser un número de 0 en adelante.`);
          out[key] = isInt ? Math.round(val) : Math.round(val * 10000) / 10000;
        } else {
          return bad(`«${k}» no es una métrica válida.`);
        }
      }
      return { value: out };
    }
    case 'ads': {
      if (!Array.isArray(v) || v.length > 40) return bad('Tiene que ser una lista de hasta 40 anuncios.');
      const out: Row[] = [];
      for (const raw of v) {
        if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) return bad('Cada anuncio tiene que ser un objeto.');
        const name = typeof raw.nombre === 'string' ? raw.nombre.trim().slice(0, 120) : '';
        if (!name) return bad('Cada anuncio necesita «nombre».');
        const channel = raw.red ? String(raw.red).toLowerCase() : 'instagram';
        if (!AD_CHANNELS.includes(channel)) return bad(`La red del anuncio tiene que ser: ${AD_CHANNELS.join(', ')}.`);
        const status = raw.estado ? AD_STATUS[String(raw.estado).toLowerCase()] : 'active';
        if (!status) return bad(`El estado del anuncio tiene que ser: ${Object.keys(AD_STATUS).join(', ')}.`);
        const ad: Row = { id: typeof raw.id === 'string' && raw.id.trim() ? raw.id.trim().slice(0, 64) : `mad_${crypto.randomUUID().slice(0, 12)}`, name, channel, status, budget: 0, spent: 0, reach: 0, clicks: 0, leads: 0 };
        const mapNum: [string, string, boolean][] = [
          ['presupuesto', 'budget', false], ['gastado', 'spent', false], ['alcance', 'reach', true], ['impresiones', 'impressions', true],
          ['clics', 'clicks', true], ['clics_enlace', 'linkClicks', true], ['leads', 'leads', true], ['resultados', 'results', true],
          ['coste_por_resultado', 'costPerResult', false], ['cpc', 'cpc', false], ['coste_visita_destino', 'costPerLpv', false],
          ['visitas_destino', 'landingPageViews', true], ['compras', 'purchases', true],
        ];
        for (const [apiK, storeK, isInt] of mapNum) {
          if (raw[apiK] === undefined) continue;
          if (typeof raw[apiK] !== 'number' || !Number.isFinite(raw[apiK]) || raw[apiK] < 0) return bad(`«${apiK}» en el anuncio «${name}» tiene que ser un número >= 0.`);
          ad[storeK] = isInt ? Math.round(raw[apiK]) : Math.round(raw[apiK] * 10000) / 10000;
        }
        if (typeof raw.indicador_resultado === 'string') ad.resultIndicator = raw.indicador_resultado.trim().slice(0, 120);
        if (typeof raw.notas === 'string') ad.notes = raw.notas.trim().slice(0, 1000);
        if (ad.results > 0 && !ad.leads) ad.leads = ad.results;
        out.push(ad);
      }
      return { value: out };
    }
    case 'monthly': {
      if (!Array.isArray(v) || v.length > 36) return bad('Tiene que ser una lista de hasta 36 meses.');
      const out: Row[] = [];
      for (const raw of v) {
        if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) return bad('Cada mes tiene que ser un objeto.');
        const month = String(raw.mes ?? '').trim();
        if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(month)) return bad(`«${month}» no es un mes AAAA-MM.`);
        const item: Row = { month };
        for (const [apiK, storeK, isInt] of [['gastado', 'spent', false], ['resultados', 'results', true], ['coste_por_resultado', 'costPerResult', false], ['impresiones', 'impressions', true], ['alcance', 'reach', true], ['clics', 'clicks', true]] as const) {
          if (raw[apiK] === undefined) continue;
          if (typeof raw[apiK] !== 'number' || !Number.isFinite(raw[apiK]) || raw[apiK] < 0) return bad(`«${apiK}» en ${month} tiene que ser un número >= 0.`);
          item[storeK] = isInt ? Math.round(raw[apiK]) : Math.round(raw[apiK] * 10000) / 10000;
        }
        out.push(item);
      }
      return { value: out.sort((a, b) => a.month.localeCompare(b.month)) };
    }
  }
}

/** `data` nuevo a partir de lo que llega; `prev` es el de antes cuando se edita. */
export function build(res: Resource, input: Row, known: Known, prev?: Row): Row {
  const errors: Row = {};
  if (typeof input !== 'object' || input === null || Array.isArray(input)) throw new Fail(422, 'no_valido', 'Manda un objeto con los campos.');
  const allowed = new Set([...res.fields.map((f) => f.api), ...(prev ? [] : ['referencia'])]);
  for (const k of Object.keys(input)) if (!allowed.has(k)) errors[k] = 'Ese campo no existe o no se puede cambiar.';
  const d: Row = prev ? structuredClone(prev) : structuredClone(res.blank);
  for (const f of res.fields) {
    if (!Object.hasOwn(input, f.api)) {
      if (f.required && !prev) errors[f.api] = 'Falta.';
      continue;
    }
    const r = parse(f, input[f.api], known);
    if ('error' in r) errors[f.api] = r.error;
    // Los colores y los resultados se completan; los demás se sustituyen.
    else if (f.kind === 'colors' || f.kind === 'metrics' || f.kind === 'meta_metrics') d[f.key] = input[f.api] === null ? {} : { ...(d[f.key] ?? {}), ...(r.value as Row) };
    else d[f.key] = r.value;
  }
  if (!errors.hasta && d.start && d.end && res.table === 'crm_campaigns' && d.end < d.start) errors.hasta = 'No puede ser antes de «desde».';
  if (Object.keys(errors).length) throw new Fail(422, 'no_valido', 'Hay campos que corregir.', errors);
  // Como el escritorio: la publicación y la campaña van en el espacio de su marca, y una
  // publicación nueva lleva los hashtags de la marca.
  if (d.brandId) {
    const brand = known.brands.find((b) => b.id === d.brandId);
    if (brand?.data?.spaceId) d.spaceId = brand.data.spaceId;
    if (!prev && res.table === 'crm_posts' && d.hashtags === undefined) d.hashtags = String(brand?.data?.hashtags ?? '');
  }
  return d;
}

/** Una fila como la ve quien llama. */
export function show(res: Resource, row: Row): Row {
  const d = row.data ?? {};
  const out: Row = { id: row.id };
  for (const f of res.fields) {
    const v = d[f.key];
    if (f.kind === 'enum') out[f.api] = Object.entries(f.values!).find(([, stored]) => stored === v)?.[0] ?? null;
    else if (f.kind === 'lines') out[f.api] = String(v ?? '').split('\n').map((x) => x.trim()).filter(Boolean);
    else if (f.kind === 'num') out[f.api] = Number(v) || 0;
    else if (f.kind === 'colors') out[f.api] = Object.fromEntries(Object.entries(COLORS).map(([k, key]) => [k, v?.[key] || null]));
    else if (f.kind === 'metrics') out[f.api] = Object.fromEntries(Object.entries(METRICS).filter(([, key]) => v?.[key] !== undefined).map(([k, key]) => [k, Number(v[key]) || 0]));
    else if (f.kind === 'meta_metrics') out[f.api] = v && typeof v === 'object' && Object.keys(v).length ? v : null;
    else if (f.kind === 'ads' || f.kind === 'monthly') out[f.api] = Array.isArray(v) ? v : [];
    else out[f.api] = v || null;
  }
  out.creada = row.created_at ?? null;
  out.cambiada = row.server_updated_at ?? null;
  return out;
}

// ── Permisos ──

export interface Key {
  id: string;
  name: string;
  scopes: string[];
  limit: number;
  remaining: number;
  limited: boolean;
  retry_after: number;
}
const need = (key: Key, scope: string) => {
  if (!key.scopes.includes(scope)) throw new Fail(403, 'sin_permiso', `Esta llave no tiene el permiso «${scope}». Se dan al crearla, en Mi negocio › Conexiones.`);
};

/** Los permisos que pide escribir `input` sobre una publicación que está en `before`. */
export function checkPostWrite(key: Key, input: Row, before?: string) {
  const fields = Object.keys(input).filter((k) => k !== 'referencia');
  const onlyResults = fields.length > 0 && fields.every((k) => RESULT_FIELDS.includes(k));
  if (Object.hasOwn(input, 'resultados')) need(key, 'resultados:escribir');
  if (onlyResults && before !== undefined && key.scopes.includes('resultados:escribir')) return;
  need(key, 'publicaciones:escribir');
  const after = Object.hasOwn(input, 'estado') ? String(input.estado) : (before ?? 'idea');
  if (FINAL.includes(after) || (before && FINAL.includes(before))) need(key, 'publicaciones:publicar');
}

// ── Leer y escribir ──

const ALIVE = 'deleted_at=is.null';
const COLS = 'id,data,created_at,server_updated_at';

async function known(inputs: Row[]): Promise<Known> {
  const ids = (k: string) => [...new Set(inputs.map((x) => x?.[k]).filter((v) => typeof v === 'string' && ID.test(v)))] as string[];
  const load = (table: string, list: string[]) => (list.length ? rest(table, `?id=in.(${list.map(q).join(',')})&${ALIVE}&select=id,data`) : Promise.resolve([]));
  const [brands, campaigns] = await Promise.all([load('crm_brands', ids('marca')), load('crm_campaigns', ids('campana'))]);
  return { brands, campaigns };
}

const cursorOf = (parts: string[]) => btoa(JSON.stringify(parts)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
function readCursor(v: string, n: number): string[] {
  try {
    const parts = JSON.parse(atob(v.replaceAll('-', '+').replaceAll('_', '/')));
    if (Array.isArray(parts) && parts.length === n && parts.every((x) => typeof x === 'string')) return parts;
  } catch {
    // Cae al error de abajo.
  }
  throw new Fail(422, 'no_valido', 'Ese cursor no vale.', { cursor: 'Usa el «siguiente» de la respuesta anterior, sin cambiarlo.' });
}

async function list(name: string, res: Resource, params: URLSearchParams): Promise<Row> {
  const posts = name === 'publicaciones';
  const filters: Record<string, (v: string) => string> = { cambiadas_desde: (v) => (Number.isNaN(Date.parse(v)) ? '' : `server_updated_at=gt.${encodeURIComponent(new Date(v).toISOString())}`) };
  if (name !== 'marcas') filters.marca = (v) => (ID.test(v) ? `brand_id=eq.${raw(v)}` : '');
  if (name !== 'marcas') {
    const states = res.fields.find((f) => f.api === 'estado')!.values!;
    filters.estado = (v) => (Object.hasOwn(states, v) ? `status=eq.${states[v]}` : '');
  }
  if (posts) {
    filters.campana = (v) => (ID.test(v) ? `campaign_id=eq.${raw(v)}` : '');
    filters.desde = (v) => (validDate(v) ? `date=gte.${v}` : '');
    filters.hasta = (v) => (validDate(v) ? `date=lte.${v}` : '');
  }
  const errors: Row = {};
  const query = [ALIVE, `select=${COLS}${posts ? ',date' : ''}`];
  for (const [k, v] of params) {
    if (k === 'limite' || k === 'cursor') continue;
    const made = Object.hasOwn(filters, k) ? filters[k](v) : undefined;
    if (made === undefined) errors[k] = `No existe ese filtro. Hay: ${[...Object.keys(filters), 'limite', 'cursor'].join(', ')}.`;
    else if (!made) errors[k] = 'Ese valor no vale.';
    else query.push(made);
  }
  const limit = params.has('limite') ? Number(params.get('limite')) : 50;
  if (!Number.isInteger(limit) || limit < 1 || limit > 200) errors.limite = 'De 1 a 200.';
  if (Object.keys(errors).length) throw new Fail(422, 'no_valido', 'Hay filtros que corregir.', errors);
  const cursor = params.get('cursor');
  if (posts) {
    if (cursor) {
      const [date, id] = readCursor(cursor, 2);
      query.push(`or=(date.gt.${q(date)},and(date.eq.${q(date)},id.gt.${q(id)}))`);
    }
    query.push('order=date.asc,id.asc');
  } else {
    if (cursor) query.push(`id=gt.${raw(readCursor(cursor, 1)[0])}`);
    query.push('order=id.asc');
  }
  // Una de más, para saber si hay otra página.
  const rows: Row[] = await rest(res.table, `?${query.join('&')}&limit=${limit + 1}`);
  const page = rows.slice(0, limit);
  const last = page.at(-1);
  return { datos: page.map((r) => show(res, r)), siguiente: rows.length > limit && last ? cursorOf(posts ? [last.date, last.id] : [last.id]) : null };
}

async function one(res: Resource, id: string): Promise<Row> {
  if (!ID.test(id)) throw new Fail(404, 'no_existe', `No hay ninguna ${res.one} con ese id.`);
  const [row] = await rest(res.table, `?id=eq.${raw(id)}&${ALIVE}&select=${COLS}`);
  if (!row) throw new Fail(404, 'no_existe', `No hay ninguna ${res.one} con ese id.`);
  return row;
}

const hex = (buf: ArrayBuffer) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
/** El id de una fila nueva. Con `referencia`, siempre el mismo para esa llave: si la otra app
 *  reintenta, no se duplica. */
async function idFor(res: Resource, key: Key, ref: string): Promise<string> {
  const seed = ref ? `${key.id}:${res.table}:${ref}` : crypto.randomUUID();
  return `${res.prefix}_${hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(seed))).slice(0, 32)}`;
}

async function create(name: string, res: Resource, key: Key, body: unknown): Promise<{ status: number; body: Row }> {
  const many = Array.isArray(body);
  const items: Row[] = many ? (body as Row[]) : [body as Row];
  if (!items.length || items.length > 60) throw new Fail(422, 'no_valido', 'Manda de 1 a 60 por vez.');
  const k = await known(items);
  const rows: Row[] = [];
  const errors: Row = {};
  for (const [i, item] of items.entries()) {
    try {
      if (name === 'publicaciones' && item && typeof item === 'object') checkPostWrite(key, item);
      const ref = item?.referencia ?? '';
      if (typeof ref !== 'string' || ref.length > 80) throw new Fail(422, 'no_valido', '', { referencia: 'Tiene que ser texto de hasta 80 caracteres.' });
      const id = await idFor(res, key, ref.trim());
      const now = new Date().toISOString();
      const d = { ...build(res, item, k), id, origin: 'api', originName: key.name, createdAt: now, updatedAt: now };
      rows.push({ id, ...res.columns(d), data: d });
    } catch (e) {
      if (!(e instanceof Fail) || e.status !== 422 || !many) throw e;
      errors[String(i)] = e.fields ?? e.message;
    }
  }
  if (Object.keys(errors).length) throw new Fail(422, 'no_valido', 'No se creó nada: corrige los que fallan (por su posición en la lista).', errors);
  if (new Set(rows.map((r) => r.id)).size !== rows.length) throw new Fail(422, 'no_valido', 'Hay dos con la misma «referencia».');
  // Las que ya existían con esa referencia se quedan como están.
  const made: Row[] = await rest(res.table, '?on_conflict=id', { method: 'POST', body: rows, headers: { prefer: 'resolution=ignore-duplicates,return=representation' } });
  const all: Row[] = await rest(res.table, `?id=in.(${rows.map((r) => q(r.id)).join(',')})&${ALIVE}&select=${COLS}`);
  const out = rows.map((r) => all.find((x) => x.id === r.id)).filter(Boolean).map((r) => show(res, r!));
  if (out.length !== rows.length) throw new Fail(409, 'ya_borrada', 'Alguna ya existió con esa «referencia» y se quitó en el escritorio: usa otra.');
  return { status: made.length ? 201 : 200, body: many ? { datos: out, creadas: made.length } : out[0] };
}

async function edit(name: string, res: Resource, key: Key, id: string, body: unknown): Promise<Row> {
  if (typeof body !== 'object' || body === null || Array.isArray(body) || !Object.keys(body).length) throw new Fail(422, 'no_valido', 'Manda un objeto con lo que cambia.');
  const input = body as Row;
  const row = await one(res, id);
  if (name === 'publicaciones') checkPostWrite(key, input, row.data?.status ?? 'idea');
  // La marca de ahora también cuenta: de ella sale el espacio.
  const k = await known([input, { marca: row.data?.brandId, campana: row.data?.campaignId }]);
  const d = { ...build(res, input, k, row.data ?? {}), id, updatedAt: new Date().toISOString() };
  // Solo si nadie la cambió desde que se leyó: así no se pisa lo que hizo el escritorio.
  const [saved] = await rest(res.table, `?id=eq.${raw(id)}&${ALIVE}&server_updated_at=eq.${encodeURIComponent(row.server_updated_at)}`, { method: 'PATCH', body: { ...res.columns(d), data: d }, headers: { prefer: 'return=representation' } });
  if (!saved) throw new Fail(409, 'cambio_mientras', 'Cambió mientras la editabas: vuelve a leerla e inténtalo otra vez.');
  return show(res, saved);
}

// ── La entrada ──

const MAX_BODY = 1_000_000;

async function readBody(req: Request): Promise<unknown> {
  if (Number(req.headers.get('content-length') ?? 0) > MAX_BODY) throw new Fail(413, 'muy_grande', 'Como mucho 1 MB por petición.');
  const text = await req.text();
  if (text.length > MAX_BODY) throw new Fail(413, 'muy_grande', 'Como mucho 1 MB por petición.');
  try {
    return JSON.parse(text);
  } catch {
    throw new Fail(400, 'json_roto', 'El cuerpo no es JSON.');
  }
}

async function route(req: Request, key: Key): Promise<{ status: number; body: Row; headers?: Record<string, string> }> {
  const url = new URL(req.url);
  const segs = url.pathname.split('/').filter(Boolean);
  const at = segs.lastIndexOf('negocio-api');
  const [version, name, id, ...more] = segs.slice(at + 1).map(decodeURIComponent);
  if (version !== 'v1' || more.length) throw new Fail(404, 'no_existe', 'Esa dirección no existe. Empieza en /negocio-api/v1.');
  if (!name) {
    if (req.method !== 'GET') throw new Fail(405, 'metodo', 'Aquí solo GET.');
    return { status: 200, body: { llave: key.name, permisos: key.scopes, peticiones_por_minuto: key.limit, recursos: Object.keys(RESOURCES) } };
  }
  if (!Object.hasOwn(RESOURCES, name)) throw new Fail(404, 'no_existe', `No existe «${name}». Hay: ${Object.keys(RESOURCES).join(', ')}.`);
  const res = RESOURCES[name];
  const methods = id ? 'GET, PATCH' : 'GET, POST';
  if (req.method === 'GET') {
    need(key, `${res.scope}:leer`);
    return { status: 200, body: id ? show(res, await one(res, id)) : await list(name, res, url.searchParams) };
  }
  if (req.method === 'POST' && !id) {
    // Las publicaciones miran sus permisos una a una (según su etapa y sus campos).
    if (name !== 'publicaciones') need(key, `${res.scope}:escribir`);
    return await create(name, res, key, await readBody(req));
  }
  if (req.method === 'PATCH' && id) {
    if (name !== 'publicaciones') need(key, `${res.scope}:escribir`);
    return { status: 200, body: await edit(name, res, key, id, await readBody(req)) };
  }
  throw new Fail(405, 'metodo', `Aquí solo ${methods}. La API no borra: eso se hace en el escritorio.`);
}

export async function serve(req: Request): Promise<Response> {
  const send = (status: number, body: unknown, headers: Record<string, string> = {}) =>
    new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store', ...headers } });
  const fail = (e: Fail, headers: Record<string, string> = {}) => send(e.status, { error: { codigo: e.code, mensaje: e.message, ...(e.fields ? { campos: e.fields } : {}) } }, headers);
  if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: { allow: 'GET, POST, PATCH' } });
  let limits: Record<string, string> = {};
  try {
    const token = /^Bearer\s+(nk_[A-Za-z0-9_-]{43})$/.exec(req.headers.get('authorization') ?? '')?.[1];
    if (!token) throw new Fail(401, 'sin_llave', 'Falta la llave: Authorization: Bearer nk_…');
    const key = (await sb('/rest/v1/rpc/negocio_api_check', { method: 'POST', body: { p_token: token } })) as Key | null;
    if (!key) throw new Fail(401, 'llave_no_vale', 'Esa llave no existe o se revocó.');
    limits = { 'x-ratelimit-limit': String(key.limit), 'x-ratelimit-remaining': String(key.remaining) };
    if (key.limited) return fail(new Fail(429, 'demasiadas', `Demasiadas peticiones: espera ${key.retry_after} s.`), { ...limits, 'retry-after': String(key.retry_after) });
    const out = await route(req, key);
    return send(out.status, out.body, limits);
  } catch (e) {
    if (e instanceof Fail) return fail(e, e.status === 401 ? { 'www-authenticate': 'Bearer' } : limits);
    console.error('negocio-api', e);
    return fail(new Fail(500, 'interno', 'Algo falló en el servidor; vuelve a intentarlo.'), limits);
  }
}

(globalThis as any).Deno?.serve(serve);
