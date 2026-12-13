// Conector de Claude (MCP) para el calendario de las marcas del estudio (Crecer › Marketing).
//
// El estudio tiene una dirección secreta, que se crea (y se cambia o se revoca) en el escritorio,
// Crecer › Marketing › «Conectar Claude»:
//   https://<proyecto>.supabase.co/functions/v1/negocio-mcp/<secreto>
// En Claude: Ajustes › Conectores › Añadir conector personalizado, con esa dirección. Así Claude ve
// las marcas (tono, público, pilares, cadencia), las campañas y el calendario, y carga de una vez
// lo planificado para el mes.
//
// MCP por HTTP («Streamable HTTP») sin sesión: cada POST trae un mensaje JSON-RPC y la respuesta va
// en JSON. Toca crm_posts, crm_brands y crm_campaigns. Lo que crea entra como «Idea» o «Guion» (las
// mismas etapas del escritorio y del teléfono) y llega a los dos en la siguiente sincronización; las
// marcas y las campañas que importa no duplican las que ya hay. Nunca aprueba, programa, publica ni
// borra lo que no creó él, ni borra marcas ni campañas, ni termina una campaña ni toca sus anuncios
// o lo gastado. Se despliega con verify_jwt = false: la dirección secreta es la llave.

const env = (k: string) => (globalThis as any).Deno?.env.get(k) ?? '';
const SUPABASE_URL = env('SUPABASE_URL');
const named = (key: string, legacy: string) => {
  try {
    return JSON.parse(env(key))['default'] as string;
  } catch {
    return env(legacy);
  }
};
const SECRET_KEY = named('SUPABASE_SECRET_KEYS', 'SUPABASE_SERVICE_ROLE_KEY');

type Row = Record<string, any>;

export class Fail extends Error {}

const keyHeaders = (key: string) => (key.startsWith('sb_') ? { apikey: key } : { apikey: key, authorization: `Bearer ${key}` });
async function sb(path: string, { method = 'GET', body, headers = {} }: { method?: string; body?: unknown; headers?: Record<string, string> } = {}) {
  const res = await fetch(`${SUPABASE_URL}${path}`, {
    method,
    headers: { ...keyHeaders(SECRET_KEY), ...(body !== undefined ? { 'content-type': 'application/json' } : {}), ...headers },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) throw new Error(data?.message || `Supabase respondió ${res.status}.`);
  return data;
}
const rest = (table: string, query = '', opts = {}) => sb(`/rest/v1/${table}${query}`, opts);
const rpc = (name: string, args: Record<string, unknown>) => sb(`/rest/v1/rpc/${name}`, { method: 'POST', body: args });
/** Qué busca una campaña (los objetivos de Meta, como los guarda el escritorio). */
const OBJECTIVES: Record<string, string> = { awareness: 'Reconocimiento', traffic: 'Tráfico', engagement: 'Interacción', leads: 'Clientes potenciales', app: 'Promoción de la app', sales: 'Ventas' };
/** El valor de un filtro sencillo (`id=eq.…`). Sin comillas: PostgREST las toma como parte del valor
 *  y no encuentra nada (solo envuelven dentro de `in.(…)` y de `or=(…)`). */
const q = (v: string) => encodeURIComponent(v);

// ── Las publicaciones (las mismas claves que guardan el escritorio y el teléfono) ──

export const STATUS: Record<string, string> = { idea: 'Idea', guion: 'Guion', diseno: 'Diseño', aprobado: 'Aprobado', programado: 'Programado', publicado: 'Publicado' };
const EDITABLE = ['idea', 'guion'];
const FORMATS = ['reel', 'carrusel', 'imagen', 'historia', 'video'];
const ROLES: Record<string, string> = { atraccion: 'tof', autoridad: 'mof', conversion: 'bof', comunidad: 'com' };
const ROLE_NAME: Record<string, string> = { tof: 'atraccion', mof: 'autoridad', bof: 'conversion', com: 'comunidad' };
const CATEGORIES = ['Lanzamiento', 'Producto', 'Educativo', 'Testimonio', 'Detrás de cámaras', 'Promoción', 'Comunidad', 'Tendencia'];
const today = () => new Date().toLocaleDateString('en-CA', { timeZone: 'America/Caracas' });

const PIECE_PROPS: Row = {
  marca: { type: 'string', description: 'La marca: su id o su nombre (mira ver_negocio).' },
  titulo: { type: 'string', description: 'De qué va la publicación (máx. 160).' },
  fecha: { type: 'string', description: 'Día de publicación, AAAA-MM-DD.' },
  hora: { type: 'string', description: 'Hora de publicación, HH:MM (24 h). Por defecto 12:00.' },
  formato: { type: 'string', enum: FORMATS, description: 'imagen = estático de una imagen; video = video largo.' },
  papel: { type: 'string', enum: Object.keys(ROLES), description: 'Su papel en el embudo: atraccion (gente nueva), autoridad (enseña), conversion (lleva a la acción) o comunidad.' },
  categoria: { type: 'string', enum: CATEGORIES },
  pilar: { type: 'string', description: 'Pilar de contenido de la marca (mira sus pilares en ver_negocio).' },
  campana: { type: 'string', description: 'La campaña: su id o su nombre (opcional).' },
  estado: { type: 'string', enum: EDITABLE, description: 'idea (por defecto) o guion si ya trae guion y copy. Nunca más allá.' },
  guion: { type: 'string', description: 'Guion visual o por tiempos (0–3 s: gancho…), o qué va en cada diapositiva.' },
  copy: { type: 'string', description: 'El texto de la publicación para Instagram (máx. 2200).' },
  hashtags: { type: 'string', description: 'Hashtags separados por espacios (si no, los de la marca).' },
  notas: { type: 'string', description: 'Notas para producir la pieza.' },
};

// Las marcas, con las claves que guardan el escritorio y el teléfono (`crm_brands.data`).
const BRAND_ICONS = ['briefcase', 'rocket', 'megaphone', 'heart', 'star', 'bulb', 'globe', 'house', 'persons', 'shield', 'bolt', 'palette', 'code', 'book', 'chart', 'box', 'phone', 'wallet', 'flag', 'sparkles', 'tag', 'display', 'money', 'calendar', 'picture', 'wrench', 'thumbs', 'pin'];
const BRAND_PROPS: Row = {
  nombre: { type: 'string', description: 'El nombre de la marca (máx. 80).' },
  usuario: { type: 'string', description: 'Su usuario en redes, con @ (p. ej. @cerofiao).' },
  sector: { type: 'string', description: 'A qué se dedica, en una línea.' },
  tono: { type: 'string', description: 'Su tono de voz: cómo habla y cómo no.' },
  publico: { type: 'string', description: 'Su público (buyer persona).' },
  pilares: { type: 'array', items: { type: 'string' }, description: 'Sus pilares de contenido, uno por elemento.' },
  hashtags: { type: 'string', description: 'Los hashtags de la marca, separados por espacios.' },
  grupos_hashtags: { type: 'array', items: { type: 'string' }, description: 'Grupos con nombre: «Finanzas: #ahorro #presupuesto».' },
  cadencia: { type: 'number', description: 'Publicaciones por semana.' },
  seguidores: { type: 'number' },
  cta: { type: 'string', description: 'Su llamada a la acción habitual.' },
  enlace: { type: 'string', description: 'El enlace del perfil (https://…).' },
  colores: { type: 'object', properties: { principal: { type: 'string' }, secundario: { type: 'string' }, acento: { type: 'string' } }, additionalProperties: false, description: 'En hexadecimal: #1d2126.' },
  tipografia: { type: 'string' },
  pautas: { type: 'string', description: 'Pautas de diseño: qué imágenes, qué evitar.' },
  icono: { type: 'string', enum: BRAND_ICONS, description: 'Un icono para reconocerla en la app.' },
};

// Las campañas, con las claves que guardan el escritorio y el teléfono (`crm_campaigns.data`).
// «terminada» no está: terminar una campaña lo decide el estudio desde su app.
const CAMPAIGN_STATUS: Record<string, string> = { planificada: 'planned', en_marcha: 'active' };
const CAMPAIGN_TYPES: Record<string, string> = { reconocimiento: 'awareness', trafico: 'traffic', interaccion: 'engagement', clientes_potenciales: 'leads', app: 'app', ventas: 'sales' };
const CHANNELS = ['instagram', 'tiktok', 'facebook', 'youtube', 'linkedin', 'whatsapp'];
const CURRENCIES = ['USD', 'EUR', 'USDT', 'VES'];
const CAMPAIGN_COLORS = ['#00b8d4', '#0071bc', '#8e5bd6', '#1f9d46', '#f97316', '#d9a406', '#e0352b', '#1d2126'];
const CAMPAIGN_PROPS: Row = {
  nombre: { type: 'string', description: 'El nombre de la campaña (máx. 120).' },
  marca: { type: 'string', description: 'La marca: su id o su nombre (mira ver_negocio).' },
  estado: { type: 'string', enum: Object.keys(CAMPAIGN_STATUS), description: 'planificada (por defecto) o en_marcha. Terminarla se hace desde el escritorio.' },
  desde: { type: 'string', description: 'Primer día, AAAA-MM-DD. Por defecto, hoy.' },
  hasta: { type: 'string', description: 'Último día, AAAA-MM-DD. Por defecto, 30 días después de «desde».' },
  objetivo: { type: 'string', description: 'Lo que se quiere conseguir, con sus palabras (máx. 1000).' },
  tipo: { type: 'string', enum: Object.keys(CAMPAIGN_TYPES), description: 'El tipo de resultado que busca (los objetivos de Meta).' },
  enlace: { type: 'string', description: 'La página a la que llevan sus publicaciones y sus anuncios (https://…).' },
  mensaje_clave: { type: 'string', description: 'La idea que repiten todas sus piezas (máx. 300).' },
  por_semana: { type: 'number', description: 'Publicaciones por semana, de 0 a 30.' },
  redes: { type: 'array', items: { type: 'string', enum: CHANNELS }, description: 'En qué redes sale.' },
  presupuesto: { type: 'number', description: 'Lo que se piensa gastar en anuncios.' },
  moneda: { type: 'string', enum: CURRENCIES, description: 'La del presupuesto. Por defecto, USD.' },
  leads_esperados: { type: 'number', description: 'Cuántos clientes potenciales se esperan.' },
  notas: { type: 'string', description: 'Notas para el equipo (máx. 4000).' },
};

const TOOLS = [
  {
    name: 'ver_negocio',
    description: 'Las marcas del estudio (tono, público, pilares, hashtags, cadencia semanal y llamada a la acción), sus campañas vivas, cómo va el mes y lo próximo que sale. Úsala antes de planificar.',
    inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    annotations: { readOnlyHint: true },
  },
  {
    name: 'ver_calendario',
    description: 'Las publicaciones entre dos fechas (por defecto, de hoy a 45 días), de todas las marcas o de una, con su etapa.',
    inputSchema: {
      type: 'object',
      properties: {
        desde: { type: 'string', description: 'AAAA-MM-DD' },
        hasta: { type: 'string', description: 'AAAA-MM-DD' },
        marca: { type: 'string', description: 'Id o nombre de la marca.' },
        estado: { type: 'string', enum: Object.keys(STATUS) },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
  },
  {
    name: 'ver_publicacion',
    description: 'Todo lo de una publicación: marca, fecha, formato, papel, guion, copy, hashtags, notas y resultados.',
    inputSchema: { type: 'object', properties: { id: { type: 'string', description: 'El id de la publicación.' } }, required: ['id'], additionalProperties: false },
    annotations: { readOnlyHint: true },
  },
  {
    name: 'crear_publicaciones',
    description: 'Carga varias publicaciones de una vez en el calendario (hasta 60). Entran como «Idea» (o «Guion» si ya traen guion y copy); el estudio las sigue desde el escritorio o el teléfono por diseño, aprobado, programado y publicado.',
    inputSchema: {
      type: 'object',
      properties: { publicaciones: { type: 'array', minItems: 1, maxItems: 60, items: { type: 'object', properties: PIECE_PROPS, required: ['marca', 'titulo', 'fecha', 'formato'], additionalProperties: false } } },
      required: ['publicaciones'],
      additionalProperties: false,
    },
  },
  {
    name: 'editar_publicacion',
    description: 'Cambia una publicación que todavía está en «Idea» o «Guion». Solo los campos que mandes; el resto queda igual. Lo que ya pasó a diseño o más allá se cambia desde el escritorio.',
    inputSchema: {
      type: 'object',
      properties: { id: { type: 'string', description: 'El id de la publicación.' }, cambios: { type: 'object', properties: PIECE_PROPS, additionalProperties: false } },
      required: ['id', 'cambios'],
      additionalProperties: false,
    },
  },
  {
    name: 'crear_marcas',
    description: 'Importa al estudio las marcas que ya conoces (hasta 20 de una vez), con su tono, público, pilares, hashtags, cadencia, colores y pautas. Una con el mismo nombre que otra que ya existe no se duplica: usa editar_marca para completarla.',
    inputSchema: {
      type: 'object',
      properties: { marcas: { type: 'array', minItems: 1, maxItems: 20, items: { type: 'object', properties: BRAND_PROPS, required: ['nombre'], additionalProperties: false } } },
      required: ['marcas'],
      additionalProperties: false,
    },
  },
  {
    name: 'editar_marca',
    description: 'Completa o corrige una marca: solo los campos que mandes; el resto queda igual. No borra marcas.',
    inputSchema: {
      type: 'object',
      properties: { marca: { type: 'string', description: 'Su id o su nombre.' }, cambios: { type: 'object', properties: BRAND_PROPS, additionalProperties: false } },
      required: ['marca', 'cambios'],
      additionalProperties: false,
    },
  },
  {
    name: 'borrar_publicacion',
    description: 'Quita una publicación que creó este conector y sigue en «Idea». No borra nada del estudio.',
    inputSchema: { type: 'object', properties: { id: { type: 'string' } }, required: ['id'], additionalProperties: false },
    annotations: { destructiveHint: true },
  },
  {
    name: 'crear_campanas',
    description: 'Crea campañas (hasta 10 de una vez), con su marca, fechas, objetivo, tipo, enlace, mensaje clave, ritmo, redes y presupuesto. Una con el mismo nombre que otra de la misma marca no se duplica: usa editar_campana. Los anuncios y lo gastado se llevan desde el escritorio.',
    inputSchema: {
      type: 'object',
      properties: { campanas: { type: 'array', minItems: 1, maxItems: 10, items: { type: 'object', properties: CAMPAIGN_PROPS, required: ['nombre', 'marca'], additionalProperties: false } } },
      required: ['campanas'],
      additionalProperties: false,
    },
  },
  {
    name: 'editar_campana',
    description: 'Completa o corrige una campaña que no ha terminado: solo los campos que mandes; el resto (sus anuncios, lo gastado y el reparto por formato) queda igual. No termina ni borra campañas.',
    inputSchema: {
      type: 'object',
      properties: { campana: { type: 'string', description: 'Su id o su nombre.' }, cambios: { type: 'object', properties: CAMPAIGN_PROPS, additionalProperties: false } },
      required: ['campana', 'cambios'],
      additionalProperties: false,
    },
  },
];

const INSTRUCTIONS = 'Calendario de contenido de las marcas del estudio Schwarck (Crecer › Marketing). Antes de cargar, mira ver_negocio (tono, pilares, cadencia y campañas de cada marca) y ver_calendario para no repetir fechas ni ideas. Si una marca que conoces no está, impórtala con crear_marcas (o complétala con editar_marca) antes de planificar. Si el plan va dentro de una campaña que no existe, créala con crear_campanas (o corrígela con editar_campana) y nómbrala en cada publicación. crear_publicaciones carga de una vez todo lo del mes. Lo creado entra como Idea (o Guion) y el estudio lo lleva desde su app. Fechas en AAAA-MM-DD, hora de Venezuela.';

// ── De lo que manda Claude a una fila de crm_posts ──

const DATE = /^\d{4}-\d{2}-\d{2}$/;
const TIME = /^([01]?\d|2[0-3]):[0-5]\d$/;
const ID = /^[A-Za-z0-9_-]{6,64}$/;
const text = (v: unknown, max: number) => (typeof v === 'string' && v.trim() ? v.trim().slice(0, max) : '');
export const validDate = (s: string) => DATE.test(s) && !Number.isNaN(Date.parse(`${s}T12:00:00Z`)) && new Date(`${s}T12:00:00Z`).toISOString().startsWith(s);
const norm = (s: unknown) => String(s ?? '').trim().toLowerCase();

/** Una marca o una campaña por su id o por su nombre (sin mayúsculas). */
export function pick(list: Row[], key: unknown, what: string): Row {
  const k = norm(key);
  const found = list.find((x) => norm(x.id) === k) ?? list.find((x) => norm(x.name ?? x.data?.name) === k);
  if (!found) throw new Fail(`No hay ninguna ${what} «${String(key ?? '')}». Mira ver_negocio.`);
  return found;
}

let seq = 0;
export const newId = () => `mpst_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 0xffffff)).toString(16)}`;

/** Valida y traduce; `prev` es la fila de antes cuando se edita (solo cambia lo que viene). */
export function toPost(p: Row, brands: Row[], campaigns: Row[], prev?: Row): Row {
  const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
  // Al editar se parte de la fila guardada (sus columnas y su `data`).
  const d: Row = prev
    ? { title: prev.title, brandId: prev.brand_id, campaignId: prev.campaign_id, status: prev.status, date: prev.date, ...(prev.data ?? {}) }
    : {};
  let brand: Row | undefined;
  if (!prev || has('marca')) {
    brand = pick(brands, p.marca, 'marca');
    d.brandId = brand.id;
    const space = brand.data?.spaceId;
    if (space) d.spaceId = space;
  }
  if (!prev || has('titulo')) {
    const t = text(p.titulo, 160);
    if (!t) throw new Fail('Falta el título.');
    d.title = t;
  }
  if (!prev || has('fecha')) {
    if (typeof p.fecha !== 'string' || !validDate(p.fecha)) throw new Fail(p.fecha ? `«${p.fecha}» no es una fecha AAAA-MM-DD.` : 'Le falta la fecha (AAAA-MM-DD).');
    d.date = p.fecha;
  }
  if (has('hora') || !prev) {
    if (p.hora && !TIME.test(String(p.hora))) throw new Fail(`«${p.hora}» no es una hora HH:MM.`);
    d.time = p.hora ? String(p.hora).padStart(5, '0') : prev?.data?.time || '12:00';
  }
  if (!prev || has('formato')) {
    if (!FORMATS.includes(p.formato)) throw new Fail(`El formato tiene que ser uno de: ${FORMATS.join(', ')}.`);
    d.format = p.formato;
  }
  if (has('papel') || !prev) d.role = ROLES[p.papel] ?? prev?.data?.role ?? 'tof';
  if (has('categoria') || !prev) d.category = CATEGORIES.includes(p.categoria) ? p.categoria : prev?.data?.category || 'Producto';
  if (has('estado') || !prev) d.status = p.estado === 'guion' ? 'guion' : 'idea';
  if (has('pilar')) d.pillar = text(p.pilar, 120);
  if (has('campana')) d.campaignId = p.campana ? pick(campaigns, p.campana, 'campaña').id : '';
  if (has('guion')) d.visualScript = text(p.guion, 4000);
  if (has('copy')) d.copyIg = text(p.copy, 2200);
  if (has('notas')) d.notes = text(p.notas, 2000);
  if (has('hashtags')) d.hashtags = text(p.hashtags, 600);
  if (!prev) {
    d.hashtags ??= String(brand?.data?.hashtags ?? '');
    d.color = '#00b8d4';
    d.origin = 'claude';
    for (const k of ['campaignId', 'pillar', 'visualScript', 'copyIg', 'copyFb', 'notes', 'url', 'assignee', 'assetUrl']) d[k] ??= '';
    d.metrics ??= {};
    d.createdAt = new Date().toISOString();
  }
  d.updatedAt = new Date().toISOString();
  const id = prev?.id ?? newId();
  d.id = id;
  return { id, title: d.title, brand_id: d.brandId, campaign_id: d.campaignId ?? '', status: d.status, date: d.date, data: d };
}

const HEX = /^#[0-9a-fA-F]{6}$/;
export const newBrandId = () => `mbrd_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 0xffffff)).toString(16)}`;

/** Lo que manda Claude, como `data` de `crm_brands`; `prev` es la de antes cuando se edita. */
export function toBrand(p: Row, prev?: Row, order = 0): Row {
  const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
  const d: Row = { ...(prev?.data ?? {}) };
  if (!prev || has('nombre')) {
    const n = text(p.nombre, 80);
    if (!n) throw new Fail('Le falta el nombre.');
    d.name = n;
  }
  const str = (k: string, key: string, max: number) => {
    if (has(k)) d[key] = text(p[k], max);
  };
  str('usuario', 'handle', 60);
  str('sector', 'industry', 200);
  str('tono', 'tone', 1500);
  str('publico', 'audience', 1500);
  str('hashtags', 'hashtags', 600);
  str('cta', 'cta', 300);
  str('tipografia', 'fonts', 200);
  str('pautas', 'guidelines', 2000);
  if (has('usuario') && d.handle && !String(d.handle).startsWith('@')) d.handle = `@${d.handle}`;
  if (has('enlace')) {
    const link = text(p.enlace, 300);
    if (link && !/^https?:\/\//.test(link)) throw new Fail(`«${link}» no es un enlace https://…`);
    d.link = link;
  }
  if (has('pilares')) d.pillars = (Array.isArray(p.pilares) ? p.pilares : []).map((x: unknown) => text(x, 160)).filter(Boolean).slice(0, 12).join('\n');
  if (has('grupos_hashtags')) d.hashtagSets = (Array.isArray(p.grupos_hashtags) ? p.grupos_hashtags : []).map((x: unknown) => text(x, 300)).filter(Boolean).slice(0, 12).join('\n');
  if (has('cadencia')) d.cadence = Math.max(0, Math.min(30, Number(p.cadencia) || 0));
  if (has('seguidores')) d.followers = Math.max(0, Number(p.seguidores) || 0);
  if (has('colores')) {
    const c = p.colores ?? {};
    const colors: Row = { ...(d.colors ?? {}) };
    for (const [from, to] of [['principal', 'primary'], ['secundario', 'secondary'], ['acento', 'accent']]) {
      if (c[from] === undefined) continue;
      if (c[from] && !HEX.test(String(c[from]))) throw new Fail(`El color «${c[from]}» tiene que ir en hexadecimal (#1d2126).`);
      colors[to] = c[from] ? String(c[from]).toLowerCase() : '';
    }
    d.colors = colors;
  }
  if (has('icono')) d.icon = p.icono && BRAND_ICONS.includes(p.icono) ? `i:${p.icono}` : '';
  if (!prev) {
    d.colors ??= { primary: '#1d2126', secondary: '#00b8d4', accent: '#1f9d46' };
    d.cadence ??= 3;
    d.order = order;
    d.origin = 'claude';
    for (const k of ['handle', 'industry', 'tone', 'fonts', 'guidelines', 'audience', 'pillars', 'hashtags', 'hashtagSets', 'cta', 'link', 'logo']) d[k] ??= '';
    d.assets ??= [];
    d.svgs ??= [];
  }
  d.updatedAt = new Date().toISOString();
  const id = prev?.id ?? newBrandId();
  d.id = id;
  return { id, name: d.name, data: d };
}

export const newCampaignId = () => `mcmp_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 0xffffff)).toString(16)}`;
const addDays = (day: string, n: number) => new Date(Date.parse(`${day}T12:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
const amount = (v: unknown, max: number) => Math.max(0, Math.min(max, Number(v) || 0));

/** Lo que manda Claude, como fila de `crm_campaigns`; `prev` es la de antes cuando se edita. Como
 *  `new_campaign` del escritorio: planificada, de hoy a 30 días, en USD y con el color que toca. */
export function toCampaign(p: Row, brands: Row[], prev?: Row, count = 0): Row {
  const has = (k: string) => Object.prototype.hasOwnProperty.call(p, k);
  const d: Row = prev
    ? structuredClone({ name: prev.name, brandId: prev.brand_id, status: prev.status, start: prev.start_date ?? '', end: prev.end_date ?? '', ...(prev.data ?? {}) })
    : {};
  if (!prev || has('nombre')) {
    const n = text(p.nombre, 120);
    if (!n) throw new Fail('Le falta el nombre.');
    d.name = n;
  }
  if (!prev || has('marca')) {
    const brand = pick(brands, p.marca, 'marca');
    d.brandId = brand.id;
    // Como el escritorio: la campaña va en el espacio de su marca.
    if (brand.data?.spaceId) d.spaceId = brand.data.spaceId;
  }
  if (has('estado') || !prev) {
    if (has('estado') && !CAMPAIGN_STATUS[p.estado]) throw new Fail('El estado tiene que ser planificada o en_marcha. Terminarla se hace desde el escritorio.');
    d.status = CAMPAIGN_STATUS[p.estado] ?? 'planned';
  }
  for (const [k, key] of [['desde', 'start'], ['hasta', 'end']]) {
    if (!has(k)) continue;
    if (p[k] === '' && prev) d[key] = '';
    else if (typeof p[k] !== 'string' || !validDate(p[k])) throw new Fail(p[k] ? `«${p[k]}» no es una fecha AAAA-MM-DD.` : `«${k}» tiene que ser una fecha AAAA-MM-DD.`);
    else d[key] = p[k];
  }
  if (!prev) {
    d.start ||= today();
    d.end ||= addDays(d.start, 30);
  }
  if (d.start && d.end && d.end < d.start) throw new Fail('«hasta» no puede ser antes de «desde».');
  if (has('objetivo')) d.goal = text(p.objetivo, 1000);
  if (has('tipo')) {
    if (p.tipo && !CAMPAIGN_TYPES[p.tipo]) throw new Fail(`El tipo tiene que ser uno de: ${Object.keys(CAMPAIGN_TYPES).join(', ')}.`);
    d.objective = p.tipo ? CAMPAIGN_TYPES[p.tipo] : '';
  }
  if (has('enlace')) {
    const link = text(p.enlace, 500);
    if (link && !/^https?:\/\//i.test(link)) throw new Fail(`«${link}» no es un enlace https://…`);
    d.url = link;
  }
  if (has('mensaje_clave') || has('por_semana') || has('redes')) {
    const plan: Row = { ...(d.plan ?? {}) };
    if (has('mensaje_clave')) plan.message = text(p.mensaje_clave, 300);
    if (has('por_semana')) plan.perWeek = Math.round(amount(p.por_semana, 30));
    if (has('redes')) {
      const list = Array.isArray(p.redes) ? p.redes.map((x: unknown) => norm(x)) : [];
      const wrong = list.filter((x: string) => !CHANNELS.includes(x));
      if (wrong.length) throw new Fail(`Las redes tienen que ser de: ${CHANNELS.join(', ')}.`);
      plan.channels = [...new Set(list)];
    }
    plan.perWeek ??= 0;
    d.plan = plan;
  }
  if (has('presupuesto')) d.budget = Math.round(amount(p.presupuesto, 1e9) * 100) / 100;
  if (has('moneda')) {
    if (!CURRENCIES.includes(p.moneda)) throw new Fail(`La moneda tiene que ser una de: ${CURRENCIES.join(', ')}.`);
    d.currency = p.moneda;
  }
  if (has('leads_esperados')) d.leadsTarget = Math.round(amount(p.leads_esperados, 1e6));
  if (has('notas')) d.notes = text(p.notas, 4000);
  if (!prev) {
    d.currency ??= 'USD';
    d.color = CAMPAIGN_COLORS[count % CAMPAIGN_COLORS.length];
    d.origin = 'claude';
    for (const k of ['goal', 'notes']) d[k] ??= '';
    d.budget ??= 0;
    d.spent = 0;
    d.leadsTarget ??= 0;
    d.createdAt = new Date().toISOString();
  }
  d.updatedAt = new Date().toISOString();
  const id = prev?.id ?? newCampaignId();
  d.id = id;
  return { id, name: d.name, brand_id: d.brandId, status: d.status, start_date: d.start ?? '', end_date: d.end ?? '', data: d };
}

function campaignLine(c: Row, brands: Row[]): string {
  const brand = brands.find((b) => b.id === c.brand_id)?.name ?? 'sin marca';
  const dates = c.start_date || c.end_date ? ` · ${c.start_date || '…'} a ${c.end_date || '…'}` : '';
  const status = c.status === 'active' ? 'en marcha' : c.status === 'done' ? 'terminada' : 'planificada';
  return `${c.name} · ${brand}${dates} · ${status} · id ${c.id}`;
}

export function summary(c: Row, brands: Row[]): string {
  const d = c.data ?? {};
  const brand = brands.find((b) => b.id === c.brand_id)?.name ?? 'sin marca';
  return `${c.date}${d.time ? ` ${d.time}` : ''} · ${c.title} · ${brand} · ${d.format ?? ''} · ${STATUS[c.status] ?? c.status} · id ${c.id}`;
}

function detail(c: Row, brands: Row[], campaigns: Row[]) {
  const d = c.data ?? {};
  const metrics = d.metrics && Object.keys(d.metrics).length ? d.metrics : null;
  return {
    id: c.id, marca: brands.find((b) => b.id === c.brand_id)?.name ?? null, titulo: c.title, fecha: c.date, hora: d.time ?? null, formato: d.format,
    papel: ROLE_NAME[d.role] ?? d.role, categoria: d.category, pilar: d.pillar || null, campana: campaigns.find((x) => x.id === c.campaign_id)?.name ?? null,
    etapa: STATUS[c.status] ?? c.status, guion: d.visualScript || null, copy: d.copyIg || null, hashtags: d.hashtags || null, notas: d.notes || null,
    enlace: d.url || null, resultados: metrics, origen: d.origin ?? 'estudio',
  };
}

// ── Las herramientas ──

const ALIVE = 'deleted_at=is.null';
const POST_FIELDS = 'id,title,brand_id,campaign_id,status,date,data';

async function loadBrands(): Promise<Row[]> {
  return rest('crm_brands', `?${ALIVE}&select=id,name,data&order=name.asc`);
}
async function loadCampaigns(): Promise<Row[]> {
  const rows = await rest('crm_campaigns', `?${ALIVE}&select=id,name,brand_id,status,start_date,end_date,data&order=start_date.desc`);
  return rows.map((c: Row) => ({ ...c, name: c.name || c.data?.name || '' }));
}

export async function callTool(name: string, args: Row): Promise<Row> {
  const reply = (body: string) => ({ content: [{ type: 'text', text: body }] });
  switch (name) {
    case 'ver_negocio': {
      const from = today();
      const month = from.slice(0, 7);
      const [brands, campaigns, monthPosts, next] = await Promise.all([
        loadBrands(),
        loadCampaigns(),
        rest('crm_posts', `?${ALIVE}&date=like.${month}*&select=status,brand_id`),
        rest('crm_posts', `?${ALIVE}&date=gte.${from}&status=neq.publicado&order=date.asc&limit=15&select=${POST_FIELDS}`),
      ]);
      const count: Row = {};
      for (const c of monthPosts) count[STATUS[c.status] ?? c.status] = (count[STATUS[c.status] ?? c.status] ?? 0) + 1;
      return reply(JSON.stringify({
        hoy: from,
        marcas: brands.map((b: Row) => ({
          id: b.id, nombre: b.name || b.data?.name, usuario: b.data?.handle || null, sector: b.data?.industry || null, tono: b.data?.tone || null,
          publico: b.data?.audience || null, pilares: String(b.data?.pillars ?? '').split('\n').map((x: string) => x.trim()).filter(Boolean),
          hashtags: b.data?.hashtags || null, cadencia_semanal: Number(b.data?.cadence) || null, llamada_a_la_accion: b.data?.cta || null, enlace: b.data?.link || null,
        })),
        campanas: campaigns.filter((c: Row) => c.status !== 'done').map((c: Row) => ({
          id: c.id, nombre: c.name, marca: brands.find((b: Row) => b.id === c.brand_id)?.name ?? null, estado: c.status, desde: c.start_date || null, hasta: c.end_date || null, objetivo: c.data?.goal || null,
          tipo: OBJECTIVES[c.data?.objective] ?? null, enlace: c.data?.url || brands.find((b: Row) => b.id === c.brand_id)?.data?.link || null, mensaje_clave: c.data?.plan?.message || null, por_semana: Number(c.data?.plan?.perWeek) || null,
        })),
        este_mes_por_etapa: count,
        proximas: next.map((c: Row) => summary(c, brands)),
        formatos: FORMATS, papeles: Object.keys(ROLES), categorias: CATEGORIES,
      }, null, 2));
    }
    case 'ver_calendario': {
      const from = args.desde && validDate(args.desde) ? args.desde : today();
      const to = args.hasta && validDate(args.hasta) ? args.hasta : new Date(Date.parse(`${from}T12:00:00Z`) + 45 * 86_400_000).toISOString().slice(0, 10);
      const brands = await loadBrands();
      const brand = args.marca ? `&brand_id=eq.${q(pick(brands, args.marca, 'marca').id)}` : '';
      const status = args.estado && STATUS[args.estado] ? `&status=eq.${args.estado}` : '';
      const rows = await rest('crm_posts', `?${ALIVE}&date=gte.${from}&date=lte.${to}${brand}${status}&order=date.asc&limit=300&select=${POST_FIELDS}`);
      return reply(rows.length ? `${rows.length} publicaciones del ${from} al ${to}:\n${rows.map((c: Row) => summary(c, brands)).join('\n')}` : `No hay publicaciones del ${from} al ${to}.`);
    }
    case 'ver_publicacion': {
      if (!ID.test(String(args.id))) throw new Fail('Ese id no es válido.');
      const [[c], brands, campaigns] = await Promise.all([rest('crm_posts', `?id=eq.${q(args.id)}&${ALIVE}&select=${POST_FIELDS}`), loadBrands(), loadCampaigns()]);
      if (!c) throw new Fail('No hay ninguna publicación con ese id.');
      return reply(JSON.stringify(detail(c, brands, campaigns), null, 2));
    }
    case 'crear_publicaciones': {
      const items = Array.isArray(args.publicaciones) ? args.publicaciones : [];
      if (!items.length) throw new Fail('Manda al menos una publicación.');
      if (items.length > 60) throw new Fail('Como mucho 60 por vez: divide la carga.');
      const [brands, campaigns] = await Promise.all([loadBrands(), loadCampaigns()]);
      if (!brands.length) throw new Fail('El estudio todavía no tiene marcas: créalas en Crecer › Marketing › Marcas.');
      const rows: Row[] = [];
      const errors: string[] = [];
      items.forEach((p: Row, i: number) => {
        try {
          rows.push(toPost(p, brands, campaigns));
        } catch (e) {
          errors.push(`#${i + 1} «${String(p?.titulo ?? '').slice(0, 60)}»: ${(e as Error).message}`);
        }
      });
      if (errors.length) throw new Fail(`No se cargó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
      const saved = await rest('crm_posts', '', { method: 'POST', body: rows, headers: { prefer: 'return=representation' } });
      return reply(`Cargadas ${saved.length} publicaciones (llegan al escritorio y al teléfono al sincronizar):\n${saved.map((c: Row) => summary(c, brands)).join('\n')}`);
    }
    case 'editar_publicacion': {
      if (!ID.test(String(args.id))) throw new Fail('Ese id no es válido.');
      const [[prev], brands, campaigns] = await Promise.all([rest('crm_posts', `?id=eq.${q(args.id)}&${ALIVE}&select=${POST_FIELDS}`), loadBrands(), loadCampaigns()]);
      if (!prev) throw new Fail('No hay ninguna publicación con ese id.');
      if (!EDITABLE.includes(prev.status)) throw new Fail(`Está en «${STATUS[prev.status] ?? prev.status}»: cámbiala desde el escritorio.`);
      const changes = args.cambios ?? {};
      if (!Object.keys(changes).length) throw new Fail('No mandaste ningún cambio.');
      const next = toPost(changes, brands, campaigns, prev);
      const { id: _id, ...patch } = next;
      const [saved] = await rest('crm_posts', `?id=eq.${q(prev.id)}`, { method: 'PATCH', body: patch, headers: { prefer: 'return=representation' } });
      return reply(`Actualizada: ${summary(saved, brands)}`);
    }
    case 'crear_marcas': {
      const items = Array.isArray(args.marcas) ? args.marcas : [];
      if (!items.length) throw new Fail('Manda al menos una marca.');
      if (items.length > 20) throw new Fail('Como mucho 20 por vez.');
      const brands = await loadBrands();
      const taken = new Set(brands.map((b) => norm(b.name || b.data?.name)));
      const rows: Row[] = [];
      const skipped: string[] = [];
      const errors: string[] = [];
      items.forEach((m: Row, i: number) => {
        const key = norm(m?.nombre);
        if (key && taken.has(key)) {
          skipped.push(String(m.nombre));
          return;
        }
        try {
          rows.push(toBrand(m, undefined, brands.length + rows.length));
          taken.add(key);
        } catch (e) {
          errors.push(`#${i + 1} «${String(m?.nombre ?? '').slice(0, 60)}»: ${(e as Error).message}`);
        }
      });
      if (errors.length) throw new Fail(`No se importó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
      const saved = rows.length ? await rest('crm_brands', '', { method: 'POST', body: rows, headers: { prefer: 'return=representation' } }) : [];
      const lines = saved.map((b: Row) => `${b.name} · id ${b.id}`);
      const tail = skipped.length ? `\nYa existían (usa editar_marca para completarlas): ${skipped.join(', ')}.` : '';
      return reply(saved.length ? `Importadas ${saved.length} marcas (llegan al escritorio y al teléfono al sincronizar):\n${lines.join('\n')}${tail}` : `No había marcas nuevas que importar.${tail}`);
    }
    case 'editar_marca': {
      const brands = await loadBrands();
      const prev = pick(brands, args.marca, 'marca');
      const changes = args.cambios ?? {};
      if (!Object.keys(changes).length) throw new Fail('No mandaste ningún cambio.');
      if (changes.nombre && norm(changes.nombre) !== norm(prev.name) && brands.some((b) => b.id !== prev.id && norm(b.name) === norm(changes.nombre))) throw new Fail(`Ya hay otra marca llamada «${changes.nombre}».`);
      const next = toBrand(changes, prev);
      const [saved] = await rest('crm_brands', `?id=eq.${q(prev.id)}`, { method: 'PATCH', body: { name: next.name, data: next.data }, headers: { prefer: 'return=representation' } });
      return reply(`Actualizada: ${saved?.name ?? next.name} · id ${prev.id}`);
    }
    case 'borrar_publicacion': {
      if (!ID.test(String(args.id))) throw new Fail('Ese id no es válido.');
      const [prev] = await rest('crm_posts', `?id=eq.${q(args.id)}&${ALIVE}&select=id,title,status,data`);
      if (!prev) throw new Fail('No hay ninguna publicación con ese id.');
      if (prev.data?.origin !== 'claude' || prev.status !== 'idea') throw new Fail('Solo se quitan las ideas que cargó este conector y siguen sin tocar.');
      // Baja suave: así el escritorio y el teléfono también la quitan al sincronizar.
      await rest('crm_posts', `?id=eq.${q(prev.id)}`, { method: 'PATCH', body: { deleted_at: new Date().toISOString() } });
      return reply(`Quitada «${prev.title}».`);
    }
    case 'crear_campanas': {
      const items = Array.isArray(args.campanas) ? args.campanas : [];
      if (!items.length) throw new Fail('Manda al menos una campaña.');
      if (items.length > 10) throw new Fail('Como mucho 10 por vez.');
      const [brands, campaigns] = await Promise.all([loadBrands(), loadCampaigns()]);
      if (!brands.length) throw new Fail('El estudio todavía no tiene marcas: créalas con crear_marcas.');
      // Una por marca y nombre, contando las que ya hay y las de esta misma carga.
      const taken = new Set(campaigns.map((c) => `${c.brand_id}|${norm(c.name)}`));
      const rows: Row[] = [];
      const skipped: string[] = [];
      const errors: string[] = [];
      items.forEach((m: Row, i: number) => {
        try {
          const next = toCampaign(m, brands, undefined, campaigns.length + rows.length);
          const key = `${next.brand_id}|${norm(next.name)}`;
          if (taken.has(key)) {
            skipped.push(next.name);
            return;
          }
          rows.push(next);
          taken.add(key);
        } catch (e) {
          errors.push(`#${i + 1} «${String(m?.nombre ?? '').slice(0, 60)}»: ${(e as Error).message}`);
        }
      });
      if (errors.length) throw new Fail(`No se creó nada. Corrige esto y vuelve a intentarlo:\n${errors.join('\n')}`);
      const saved = rows.length ? await rest('crm_campaigns', '', { method: 'POST', body: rows, headers: { prefer: 'return=representation' } }) : [];
      const tail = skipped.length ? `\nYa existían en su marca (usa editar_campana para completarlas): ${skipped.join(', ')}.` : '';
      return reply(saved.length ? `Creadas ${saved.length} campañas (llegan al escritorio y al teléfono al sincronizar):\n${saved.map((c: Row) => campaignLine(c, brands)).join('\n')}${tail}` : `No había campañas nuevas que crear.${tail}`);
    }
    case 'editar_campana': {
      const [brands, campaigns] = await Promise.all([loadBrands(), loadCampaigns()]);
      const found = pick(campaigns, args.campana, 'campaña');
      const changes = args.cambios ?? {};
      if (!Object.keys(changes).length) throw new Fail('No mandaste ningún cambio.');
      const [prev] = await rest('crm_campaigns', `?id=eq.${q(found.id)}&${ALIVE}&select=id,name,brand_id,status,start_date,end_date,data,server_updated_at`);
      if (!prev) throw new Fail('No hay ninguna campaña con ese id.');
      if (prev.status === 'done') throw new Fail('Esa campaña ya terminó: cámbiala desde el escritorio.');
      const next = toCampaign(changes, brands, prev);
      const clash = campaigns.find((c) => c.id !== prev.id && c.brand_id === next.brand_id && norm(c.name) === norm(next.name));
      if (clash) throw new Fail(`Esa marca ya tiene otra campaña llamada «${clash.name}».`);
      const { id: _id, ...patch } = next;
      // Solo si nadie la cambió desde que se leyó: así no se pisa lo que hizo el escritorio.
      const [saved] = await rest('crm_campaigns', `?id=eq.${q(prev.id)}&${ALIVE}&server_updated_at=eq.${encodeURIComponent(prev.server_updated_at)}`, { method: 'PATCH', body: patch, headers: { prefer: 'return=representation' } });
      if (!saved) throw new Fail('Cambió mientras la editabas: vuelve a pedirlo.');
      return reply(`Actualizada: ${campaignLine(saved, brands)}`);
    }
  }
  throw new Fail(`No existe la herramienta «${name}».`);
}

// ── MCP (JSON-RPC por HTTP) ──

const CORS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': 'content-type, accept, mcp-protocol-version, mcp-session-id, authorization',
  'access-control-allow-methods': 'POST, OPTIONS',
};
const VERSIONS = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const ok = (id: unknown, result: unknown) => ({ jsonrpc: '2.0', id, result });
const err = (id: unknown, code: number, message: string) => ({ jsonrpc: '2.0', id, error: { code, message } });

export async function handle(msg: Row) {
  if (!msg || msg.jsonrpc !== '2.0' || typeof msg.method !== 'string') return err(msg?.id ?? null, -32600, 'Invalid Request');
  const notification = msg.id === undefined;
  switch (msg.method) {
    case 'initialize': {
      const asked = String(msg.params?.protocolVersion ?? '');
      return ok(msg.id, {
        protocolVersion: VERSIONS.includes(asked) || /^\d{4}-\d{2}-\d{2}$/.test(asked) ? asked : VERSIONS[0],
        capabilities: { tools: { listChanged: false } },
        serverInfo: { name: 'schwarck-negocio', title: 'Negocio de Schwarck', version: '1.2.0' },
        instructions: INSTRUCTIONS,
      });
    }
    case 'ping':
      return ok(msg.id, {});
    case 'tools/list':
      return ok(msg.id, { tools: TOOLS });
    case 'tools/call': {
      try {
        return ok(msg.id, await callTool(String(msg.params?.name ?? ''), msg.params?.arguments ?? {}));
      } catch (e) {
        if (!(e instanceof Fail)) console.error(e);
        return ok(msg.id, { content: [{ type: 'text', text: e instanceof Fail ? e.message : 'Algo falló en el servidor; vuelve a intentarlo.' }], isError: true });
      }
    }
  }
  return notification ? null : err(msg.id, -32601, `Method not found: ${msg.method}`);
}

export async function serve(req: Request): Promise<Response> {
  if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: CORS });
  const send = (data: unknown, status = 200) => new Response(JSON.stringify(data), { status, headers: { ...CORS, 'content-type': 'application/json' } });
  if (req.method !== 'POST') return new Response(null, { status: 405, headers: { ...CORS, allow: 'POST, OPTIONS' } });

  // La llave va al final de la dirección (lo que admiten los conectores de Claude) o, si el cliente
  // MCP deja poner cabeceras, como «Authorization: Bearer …».
  const bearer = /^Bearer\s+(\S+)$/.exec(req.headers.get('authorization') ?? '')?.[1];
  const token = bearer ?? new URL(req.url).pathname.split('/').filter(Boolean).pop() ?? '';
  if (!/^[A-Za-z0-9_-]{40,64}$/.test(token)) return send(err(null, -32001, 'Falta la dirección secreta del estudio.'), 404);
  let valid = false;
  try {
    valid = (await rpc('negocio_mcp_check', { token })) === true;
  } catch (e) {
    console.error(e);
    return send(err(null, -32603, 'No se pudo comprobar la dirección.'), 500);
  }
  if (!valid) return send(err(null, -32001, 'Esta dirección no vale o se revocó: crea otra en el escritorio (Crecer › Marketing › Conectar Claude).'), 404);

  const body = await req.json().catch(() => undefined);
  if (body === undefined) return send(err(null, -32700, 'Parse error'), 400);
  const batch = Array.isArray(body);
  if (batch && body.length > 20) return send(err(null, -32600, 'Demasiadas peticiones en un lote (máx. 20).'), 400);
  const list = batch ? body : [body];
  const replies: unknown[] = [];
  for (const m of list) {
    const r = await handle(m as Row);
    if (r) replies.push(r);
  }
  if (!replies.length) return new Response(null, { status: 202, headers: CORS });
  return send(batch ? replies : replies[0]);
}

(globalThis as any).Deno?.serve(serve);
