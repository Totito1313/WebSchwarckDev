// API del sitio: novedades de CeroFiao, reseñas y el panel de administración.
//
// Solo atiende /api/*; el resto del sitio son archivos estáticos que Cloudflare
// sirve sin pasar por aquí (ver `run_worker_first` en wrangler.jsonc).
//
// Almacén: un espacio KV enlazado como SITE.
//   changelog            lista de novedades (JSON). Si falta, vale data/changelog.json
//   cerofiao:download    el botón de descarga de CeroFiao: estado, enlaces y textos
//   portal:app:release   última versión del APK de Schwarck · Mi proyecto (autoactualización)
//   review:<id>          una reseña; todo su contenido va en los metadatos de la
//                        clave, así listar las reseñas es una sola lectura
//   reviews:public       las aprobadas, ya ordenadas, para servirlas de una lectura
//   rl:<cubo>            contadores con caducidad para limitar abusos
//   crm:settings         datos del negocio para facturar (solo el panel)
//   crm:share:<token>    a qué documento lleva un enlace público, y su contraseña
//   crm:pub:<docId>      aperturas, firma o rechazo de ese enlace (en metadatos)
//   crm:sig:<docId>      la firma dibujada, como imagen PNG en texto
//   crm:file:<id>        un archivo subido (recibo, imagen de una línea o de una tarea…)
//   crm:seq              el último número usado por serie (FAC-2026…): nunca baja
//   portal:ticket:<t>    pase de un solo uso (2 min) para crear la cuenta del estudio del portal
//   site:photo           la foto del titular en la portada (/#fundador); tipo y fecha en metadatos
//   apps:custom          apps creadas en el panel y lo editado de las de fábrica
//   app-icon:<app>       el icono de una app; app-media:<app>:<sitio>, las imágenes de su ficha
//   crm:<colección>      clientes, catálogo, formas de cobro, documentos, proyectos,
//                        tareas, horas, páginas, leads, campañas…, cada colección en una sola clave
//                        (ver CRM más abajo)
//
// Limitadores (opcionales, ver `ratelimits` en wrangler.jsonc): LOGIN_LIMIT y
// WRITE_LIMIT frenan ráfagas por visitante sin escribir nada en el almacén.
//
// Secretos: ADMIN_PASSWORD (lo define el dueño en Cloudflare; sin él no hay panel) y,
// si se quiere, SESSION_SECRET (cambiarlo cierra todas las sesiones abiertas).
// CEROFIAO_AI_KEY abre el modelo en línea de CeroFiao (/api/cerofiao/ai, ver abajo).

import seed from '../data/changelog.json';
import portalAppSeed from '../data/portal-app.json';

const enc = new TextEncoder();
const SESSION_HOURS = 12;
const DAILY_REVIEWS = 120; // tope de reseñas aceptadas al día en todo el sitio
const PENDING_DAYS = 60; // una reseña sin revisar caduca sola
const REJECTED_DAYS = 30; // una rechazada, también
const COOKIE = 'sd_admin';
const MIN_PASSWORD = 10;

const json = (data, status = 200, headers = {}) =>
  new Response(JSON.stringify(data), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', 'x-content-type-options': 'nosniff', 'cache-control': 'no-store', ...headers },
  });
const fail = (status, error) => json({ error }, status);

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    if (!url.pathname.startsWith('/api/')) return env.ASSETS.fetch(request);
    try {
      return await route(request, env, url, ctx);
    } catch (err) {
      if (err instanceof HttpError) return fail(err.status, err.message);
      console.error(err);
      return fail(500, 'Algo falló en el servidor.');
    }
  },
  // Cron (wrangler.jsonc › triggers): la copia de seguridad diaria de Negocio.
  async scheduled(event, env, ctx) {
    ctx.waitUntil(scheduledBackup(env).catch((err) => console.error('copia automática', err)));
  },
};

class HttpError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function route(request, env, url, ctx) {
  const { pathname } = url;
  const { method } = request;

  if (pathname === '/api/changelog' && method === 'GET') {
    const entries = (await readChangelog(env)).filter((e) => e.published !== false);
    return json({ entries }, 200, { 'cache-control': 'public, max-age=120' });
  }
  if (pathname === '/api/download' && method === 'GET') {
    return json(await readDownload(env), 200, { 'cache-control': 'public, max-age=60' });
  }
  if (pathname === '/api/portal-app/version' && method === 'GET') {
    return json(await readPortalRelease(env), 200, {
      'cache-control': 'public, max-age=60',
      'access-control-allow-origin': '*',
    });
  }
  if (pathname === '/api/perfil/foto' && (method === 'GET' || method === 'HEAD')) return publicPhoto(request, env);
  const icon = /^\/api\/apps\/icono\/([a-z0-9][a-z0-9-]{1,30})$/.exec(pathname);
  if (icon && method === 'GET' && env.SITE) return imageResponse(env, `app-icon:${icon[1]}`, 'public, max-age=86400');
  if (pathname === '/api/reviews' && method === 'GET') return publicReviews(env);
  if (pathname === '/api/reviews' && method === 'POST') return submitReview(request, env, url);
  if (pathname.startsWith('/api/public/doc/')) return publicDoc(request, env, url, ctx);
  if (pathname.startsWith('/api/admin/')) return admin(request, env, url);
  if (pathname === '/api/cerofiao/ai' && method === 'POST') return cerofiaoAi(request, env);
  if (pathname === '/api/portal-ticket' && method === 'POST') return redeemPortalTicket(request, env);
  return fail(404, 'No existe.');
}

// ── Portal de clientes ──

/** La función `portal` de Supabase canjea aquí el pase: vale una vez, para un propósito y caduca en dos minutos. */
async function redeemPortalTicket(request, env) {
  if (!env.SITE) throw new HttpError(503, 'Falta el almacén de datos.');
  if (env.PORTAL_TICKET_SECRET) {
    const givenSecret = request.headers.get('X-Portal-Ticket-Secret') || '';
    if (!givenSecret || !(await samePassword(givenSecret, env.PORTAL_TICKET_SECRET))) {
      throw new HttpError(401, 'No autorizado.');
    }
  }
  const { ticket, purpose } = await readJson(request, 256);
  if (typeof ticket !== 'string' || !/^[A-Za-z0-9_-]{40,60}$/.test(ticket)) throw new HttpError(400, 'Pase no válido.');
  if (purpose !== undefined && purpose !== 'claim' && purpose !== 'ticket_login') {
    throw new HttpError(400, 'Propósito no válido.');
  }
  if (!(await burstOk(env.LOGIN_LIMIT, `ticket:${await caller(request, env)}`))) throw new HttpError(429, 'Demasiados intentos.');
  const key = `portal:ticket:${ticket}`;
  const usedHash = hex(await crypto.subtle.digest('SHA-256', enc.encode(ticket))).slice(0, 32);
  const usedKey = `portal:ticket:used:${usedHash}`;
  const [raw, alreadyUsed] = await Promise.all([env.SITE.get(key), env.SITE.get(usedKey)]);
  if (!raw || alreadyUsed) throw new HttpError(404, 'El pase no existe o ya se usó.');
  if (raw !== '1') {
    let stored = null;
    try {
      stored = JSON.parse(raw);
    } catch {
      stored = null;
    }
    if (stored?.purpose && purpose && stored.purpose !== purpose) {
      throw new HttpError(403, 'Este pase no sirve para esa acción.');
    }
  }
  await Promise.all([
    env.SITE.delete(key),
    env.SITE.put(usedKey, '1', { expirationTtl: 180 }),
  ]);
  return json({ ok: true });
}

// ── Utilidades ──

/** Las peticiones que cambian algo tienen que venir de esta misma web. */
function sameOrigin(request, url) {
  if (request.headers.get('Origin') !== url.origin) throw new HttpError(403, 'Origen no permitido.');
}

async function readJson(request, maxBytes) {
  if (!(request.headers.get('content-type') || '').includes('application/json')) throw new HttpError(415, 'Se esperaba JSON.');
  // El tamaño se comprueba antes de leer: un cuerpo enorme no llega a cargarse.
  const declared = Number(request.headers.get('content-length'));
  if (!Number.isFinite(declared) || declared <= 0) throw new HttpError(411, 'Falta el tamaño del cuerpo.');
  if (declared > maxBytes) throw new HttpError(413, 'Demasiado grande.');
  const raw = await request.text();
  if (raw.length > maxBytes) throw new HttpError(413, 'Demasiado grande.');
  let body;
  try {
    body = JSON.parse(raw);
  } catch {
    throw new HttpError(400, 'JSON no válido.');
  }
  if (!body || typeof body !== 'object' || Array.isArray(body)) throw new HttpError(400, 'Se esperaba un objeto JSON.');
  return body;
}

const hex = (buffer) => [...new Uint8Array(buffer)].map((b) => b.toString(16).padStart(2, '0')).join('');
const b64url = (buffer) => btoa(String.fromCharCode(...new Uint8Array(buffer))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
function fromB64url(text) {
  const bin = atob(text.replace(/-/g, '+').replace(/_/g, '/'));
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

/** Una conexión IPv6 de casa es dueña de todo su /64: se cuenta la red, no cada dirección. */
function network(ip) {
  if (!ip.includes(':')) return ip;
  const [head, tail = ''] = ip.split('::');
  const left = head ? head.split(':') : [];
  const right = tail ? tail.split(':') : [];
  const groups = ip.includes('::') ? [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill('0'), ...right] : left;
  return groups.slice(0, 4).map((g) => g.toLowerCase().replace(/^0+(?=.)/, '')).join(':');
}

/** Huella de quien llama, sin guardar su IP: cambia cada día y no se puede invertir. */
async function caller(request, env) {
  const ip = network(request.headers.get('CF-Connecting-IP') || 'local');
  const day = new Date().toISOString().slice(0, 10);
  const digest = await crypto.subtle.digest('SHA-256', enc.encode(`${ip}|${day}|${env.ADMIN_PASSWORD || 'sin-secreto'}`));
  return hex(digest).slice(0, 20);
}

/** Usos anotados en un cubo. KV no da un contador exacto: es un tope aproximado, no una barrera. */
const used = async (env, bucket) => Number(await env.SITE.get(`rl:${bucket}`)) || 0;

/** Anota un uso. Si el almacén no admite más escrituras hoy, no se rompe nada por eso. */
async function count(env, bucket, current, ttlSeconds) {
  try {
    await env.SITE.put(`rl:${bucket}`, String(current + 1), { expirationTtl: ttlSeconds });
  } catch (err) {
    console.error('contador', err);
  }
}

/** Cuenta un uso en un cubo; false si ya se pasó del límite. */
async function allow(env, bucket, limit, ttlSeconds) {
  const current = await used(env, bucket);
  if (current >= limit) return false;
  await count(env, bucket, current, ttlSeconds);
  return true;
}

/** Freno de ráfagas con el limitador de Cloudflare; si no está enlazado, deja pasar. */
async function burstOk(limiter, key) {
  if (!limiter) return true;
  try {
    return (await limiter.limit({ key })).success;
  } catch {
    return true;
  }
}

/** La fecha de hoy en Venezuela, donde está el negocio: el último día de validez dura hasta su medianoche. */
const todayHere = () => new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Caracas' }).format(new Date());

const clean = (text) => String(text ?? '').replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g, '').trim();

// ── Novedades ──

async function readChangelog(env) {
  if (!env.SITE) return seed;
  const saved = await env.SITE.get('changelog', 'json');
  return Array.isArray(saved) ? saved : seed;
}

function validateChangelog(list) {
  if (!Array.isArray(list) || list.length > 100) throw new HttpError(400, 'La lista de novedades no es válida.');
  const seen = new Set();
  return list.map((raw, i) => {
    const title = clean(raw?.title);
    if (title.length < 1 || title.length > 80) throw new HttpError(400, `Entrada ${i + 1}: el título debe tener entre 1 y 80 caracteres.`);
    const date = clean(raw?.date);
    if (date && !/^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/.test(date)) throw new HttpError(400, `«${title}»: la fecha no es válida.`);
    const tag = clean(raw?.tag);
    if (tag.length > 40) throw new HttpError(400, `«${title}»: la etiqueta es demasiado larga.`);
    const items = (Array.isArray(raw?.items) ? raw.items : []).map(clean).filter(Boolean);
    if (items.length < 1 || items.length > 40) throw new HttpError(400, `«${title}»: necesita entre 1 y 40 cambios.`);
    if (items.some((item) => item.length > 500)) throw new HttpError(400, `«${title}»: un cambio pasa de 500 caracteres.`);
    let id = clean(raw?.id).toLowerCase().replace(/[^a-z0-9-]/g, '').slice(0, 60);
    if (!id || seen.has(id)) id = `e-${Date.now().toString(36)}-${i}`;
    seen.add(id);
    return { id, title, date, tag, published: raw?.published !== false, items };
  });
}

// ── Botón de descarga de CeroFiao ──
//
// El panel decide en qué punto está la app y qué dicen sus botones: próximamente
// (la página lleva a la descarga y el cierre pide acceso por correo), prueba
// abierta (todos llevan al enlace para unirse) o en Google Play (todos llevan a la
// ficha). Los textos vacíos usan los de cada estado (src/cf-download.js).

const DOWNLOAD_KEY = 'cerofiao:download';
const DOWNLOAD_MODES = ['soon', 'test', 'play'];
const DOWNLOAD_DEFAULT = { mode: 'soon', testUrl: '', playUrl: '', hero: '', bar: '', final: '', note: '' };

async function readDownload(env) {
  const saved = env.SITE ? await env.SITE.get(DOWNLOAD_KEY, 'json') : null;
  return { ...DOWNLOAD_DEFAULT, ...(saved && typeof saved === 'object' ? saved : {}) };
}

function validateDownload(body) {
  if (!DOWNLOAD_MODES.includes(body?.mode)) throw new HttpError(400, 'Elige en qué punto está la app.');
  const link = (value, label) => {
    const text = clean(value);
    if (!text) return '';
    let url;
    try {
      url = new URL(text);
    } catch {
      throw new HttpError(400, `${label}: no es un enlace válido.`);
    }
    if (url.protocol !== 'https:' && url.protocol !== 'mailto:') throw new HttpError(400, `${label}: usa un enlace que empiece por https:// o mailto:.`);
    if (text.length > 500) throw new HttpError(400, `${label}: es demasiado largo.`);
    return text;
  };
  const words = (value, max, label) => {
    const text = clean(value).replace(/\s+/g, ' ');
    if (text.length > max) throw new HttpError(400, `${label}: como mucho ${max} caracteres.`);
    return text;
  };
  const out = {
    mode: body.mode,
    testUrl: link(body.testUrl, 'Enlace de la prueba'),
    playUrl: link(body.playUrl, 'Enlace de Google Play'),
    hero: words(body.hero, 48, 'Botón principal'),
    bar: words(body.bar, 24, 'Botón de la barra'),
    final: words(body.final, 48, 'Botón del cierre'),
    note: words(body.note, 160, 'Nota del cierre'),
    updatedAt: new Date().toISOString(),
  };
  if (out.mode === 'play' && !out.playUrl) throw new HttpError(400, 'Para «En Google Play» falta el enlace de la ficha.');
  if (out.mode === 'test' && !out.testUrl) throw new HttpError(400, 'Para «Prueba abierta» falta el enlace para unirse.');
  return out;
}

// ── Ficha de Google Play de cada app (panel › Apps › Google Play) ──
//
// Un solo documento con el estado de cada paso por app: { studio: { textos: 'done', … } }.
// El panel pone encima el punto de partida (src/apps-data.js); aquí solo se guarda lo tocado.

const APPS_PLAY_KEY = 'apps:play';
const PLAY_STEP_IDS = ['textos', 'icono', 'privacidad', 'acceso', 'capturas', 'grafico', 'contenido', 'interna', 'cerrada', 'produccion'];
const PLAY_STATES = ['none', 'doing', 'done'];

async function readAppsPlay(env) {
  const [saved, ids] = await Promise.all([env.SITE.get(APPS_PLAY_KEY, 'json'), appIds(env)]);
  const out = {};
  for (const app of ids) {
    const steps = saved && typeof saved[app] === 'object' && saved[app] ? saved[app] : {};
    out[app] = Object.fromEntries(Object.entries(steps).filter(([k, v]) => PLAY_STEP_IDS.includes(k) && PLAY_STATES.includes(v)));
  }
  return out;
}

function validatePlaySteps(steps) {
  if (!steps || typeof steps !== 'object' || Array.isArray(steps)) throw new HttpError(400, 'Faltan los pasos de la ficha.');
  const out = {};
  for (const [k, v] of Object.entries(steps)) {
    if (!PLAY_STEP_IDS.includes(k)) throw new HttpError(400, `Paso desconocido: ${k}.`);
    if (!PLAY_STATES.includes(v)) throw new HttpError(400, `Estado no válido en ${k}.`);
    out[k] = v;
  }
  return out;
}

// ── Apps del panel: las de fábrica con lo editado encima y las creadas ahí ──
//
// Las tres de fábrica están en src/apps-data.js. Aquí se guarda, en un solo documento,
// lo que cambia de ellas y las nuevas: { studio: { kind: '…' }, mi-app: { name: '…' } }.

const APPS_KEY = 'apps:custom';
const BUILTIN_APPS = ['cerofiao', 'studio', 'lion'];
const APP_FIELDS = { name: 40, full: 60, kind: 120, pkg: 120, category: 40, support: 120, page: 300, privacy: 300, deletion: 300 };
const MAX_APPS = 24;

const readApps = async (env) => (await env.SITE.get(APPS_KEY, 'json')) || {};
const appList = (saved) => Object.entries(saved).map(([id, a]) => ({ ...a, id }));
async function appIds(env) {
  return [...new Set([...BUILTIN_APPS, ...Object.keys(await readApps(env))])];
}
async function knownApp(env, id) {
  if (!(await appIds(env)).includes(id)) throw new HttpError(404, 'Esa app no existe.');
  return id;
}

function validateApp(body, before = {}) {
  const out = { ...before };
  for (const [field, max] of Object.entries(APP_FIELDS)) {
    if (body[field] === undefined) continue;
    const value = clean(body[field]).replace(/\s+/g, ' ');
    if (value.length > max) throw new HttpError(400, `${field}: hasta ${max} caracteres.`);
    if (['page', 'privacy', 'deletion'].includes(field) && value && !/^(\/[^/]|https:\/\/)/.test(value)) throw new HttpError(400, 'Las direcciones empiezan por https:// o por / si son de este sitio.');
    if (field === 'pkg' && value && !/^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/i.test(value)) throw new HttpError(400, 'El paquete tiene la forma com.empresa.app.');
    out[field] = value;
  }
  if (body.color !== undefined) {
    if (!/^#[0-9a-f]{6}$/i.test(String(body.color))) throw new HttpError(400, 'Color no válido.');
    out.color = String(body.color).toLowerCase();
  }
  return out;
}

async function saveApp(env, id, body) {
  const saved = await readApps(env);
  const builtin = BUILTIN_APPS.includes(id);
  const isNew = !builtin && !saved[id];
  if (isNew && Object.keys(saved).filter((k) => !BUILTIN_APPS.includes(k)).length >= MAX_APPS) throw new HttpError(400, `Hasta ${MAX_APPS} apps.`);
  const app = validateApp(body, saved[id]);
  if (!builtin && !app.name) throw new HttpError(400, 'Ponle un nombre a la app.');
  if (isNew) app.createdAt = new Date().toISOString();
  saved[id] = app;
  await env.SITE.put(APPS_KEY, JSON.stringify(saved));
  return appList(saved);
}

/** Quita una app creada en el panel, con sus imágenes y su ficha. Las de fábrica no se quitan. */
async function removeApp(env, id) {
  if (BUILTIN_APPS.includes(id)) throw new HttpError(400, 'Esta app viene con el sitio y no se puede quitar.');
  const saved = await readApps(env);
  if (!saved[id]) throw new HttpError(404, 'Esa app no existe.');
  delete saved[id];
  await env.SITE.put(APPS_KEY, JSON.stringify(saved));
  const { keys } = await env.SITE.list({ prefix: `app-media:${id}:` });
  await Promise.all([...keys.map((k) => env.SITE.delete(k.name)), env.SITE.delete(`app-icon:${id}`)]);
  return appList(saved);
}

// Imágenes: el icono de cada app (público) y las de su ficha de Google Play (solo el panel).
const MEDIA_BYTES = 8_000_000;
const MEDIA_SLOT = /^(shot-[1-8]|feature)$/;

async function readImage(request, max) {
  const declared = Number(request.headers.get('content-length'));
  if (!Number.isFinite(declared) || declared <= 0) throw new HttpError(411, 'Falta el tamaño de la imagen.');
  const body = declared > max ? null : await request.arrayBuffer();
  if (!body || body.byteLength > max) throw new HttpError(413, `La imagen pasa de ${Math.round(max / 1e6)} MB.`);
  const type = imageType(new Uint8Array(body, 0, Math.min(body.byteLength, 16)));
  if (!type) throw new HttpError(415, 'Solo imágenes JPG, PNG o WebP.');
  return { body, metadata: { type, size: body.byteLength, updatedAt: new Date().toISOString() } };
}

async function imageResponse(env, key, cache) {
  const { value, metadata } = await env.SITE.getWithMetadata(key, 'arrayBuffer');
  if (!value || !metadata?.type) throw new HttpError(404, 'Esa imagen no existe.');
  return new Response(value, { headers: { 'content-type': metadata.type, 'cache-control': cache, 'x-content-type-options': 'nosniff' } });
}

async function appMedia(env, app) {
  const prefix = `app-media:${app}:`;
  const { keys } = await env.SITE.list({ prefix });
  return Object.fromEntries(keys.map((k) => [k.name.slice(prefix.length), k.metadata]));
}

async function appsAdmin(request, env, path, method) {
  if (path === '/apps' && method === 'GET') return json({ apps: appList(await readApps(env)) });

  const one = /^\/apps\/app\/([a-z0-9][a-z0-9-]{1,30})(\/icono)?$/.exec(path);
  if (one && !one[2] && method === 'PUT') return json({ apps: await saveApp(env, one[1], await readJson(request, 6000)) });
  if (one && !one[2] && method === 'DELETE') return json({ apps: await removeApp(env, one[1]) });
  if (one && one[2] && method === 'PUT') {
    const id = await knownApp(env, one[1]);
    const { body, metadata } = await readImage(request, 1_000_000);
    await env.SITE.put(`app-icon:${id}`, body, { metadata });
    const saved = await readApps(env);
    saved[id] = { ...saved[id], iconAt: metadata.updatedAt };
    await env.SITE.put(APPS_KEY, JSON.stringify(saved));
    return json({ apps: appList(saved) });
  }

  const media = /^\/apps\/media\/([a-z0-9][a-z0-9-]{1,30})(?:\/([a-z0-9-]+))?$/.exec(path);
  if (!media) return null;
  const app = await knownApp(env, media[1]);
  if (!media[2] && method === 'GET') return json({ media: await appMedia(env, app) });
  if (!media[2] || !MEDIA_SLOT.test(media[2])) return null;
  const key = `app-media:${app}:${media[2]}`;
  if (method === 'GET') return imageResponse(env, key, 'private, max-age=3600');
  // Al listar, un cambio tarda en verse: la respuesta lleva ya lo que se acaba de hacer.
  if (method === 'PUT') {
    const { body, metadata } = await readImage(request, MEDIA_BYTES);
    await env.SITE.put(key, body, { metadata });
    return json({ media: { ...(await appMedia(env, app)), [media[2]]: metadata } });
  }
  if (method === 'DELETE') {
    await env.SITE.delete(key);
    const left = await appMedia(env, app);
    delete left[media[2]];
    return json({ media: left });
  }
  return null;
}

// ── Última versión del APK del Portal (autoactualización en Android) ──
//
// La app «Schwarck · Mi proyecto» (distribución directa APK) consulta /api/portal-app/version
// al abrirse. El archivo .apk suele pesar ~40–60 MB (por encima del tope de 25 MB de los
// archivos estáticos de Cloudflare Workers), así que aquí se guarda el enlace HTTPS directo
// (Cloudflare R2, GitHub Releases o similar) junto con la versión, notas y huella SHA-256.

const PORTAL_APP_KEY = 'portal:app:release';
const PORTAL_APP_DEFAULT = {
  versionCode: 1,
  versionName: '1.0.0',
  minVersionCode: 1,
  required: false,
  apkUrl: '',
  sha256: '',
  sizeBytes: 0,
  playUrl: 'https://play.google.com/store/apps/details?id=com.schwarckdev.portal',
  notes: [],
  releasedAt: '',
  ...portalAppSeed,
};

async function readPortalRelease(env) {
  const saved = env.SITE ? await env.SITE.get(PORTAL_APP_KEY, 'json') : null;
  return { ...PORTAL_APP_DEFAULT, ...(saved && typeof saved === 'object' ? saved : {}) };
}

function validatePortalRelease(body) {
  const versionCode = Number(body?.versionCode);
  if (!Number.isInteger(versionCode) || versionCode < 1 || versionCode > 999999) {
    throw new HttpError(400, 'El código de versión (versionCode) debe ser un número entero entre 1 y 999999.');
  }
  const versionName = clean(body?.versionName).replace(/\s+/g, ' ');
  if (!versionName || versionName.length > 32) {
    throw new HttpError(400, 'Escribe un nombre de versión válido (por ejemplo, 1.2.0).');
  }
  const minRaw = body?.minVersionCode === '' || body?.minVersionCode == null ? 0 : Number(body.minVersionCode);
  if (!Number.isInteger(minRaw) || minRaw < 0 || minRaw > versionCode) {
    throw new HttpError(400, 'La versión mínima obligatoria debe estar entre 0 y el versionCode actual.');
  }
  const httpsUrl = (value, label, max) => {
    const text = clean(value);
    if (!text) return '';
    if (text.length > max) throw new HttpError(400, `${label}: como mucho ${max} caracteres.`);
    let u;
    try {
      u = new URL(text);
    } catch {
      throw new HttpError(400, `${label}: no es una URL válida.`);
    }
    if (u.protocol !== 'https:') throw new HttpError(400, `${label}: debe empezar por https://.`);
    return u.toString();
  };
  const shaRaw = clean(body?.sha256).toLowerCase();
  if (shaRaw && !/^[a-f0-9]{64}$/.test(shaRaw)) {
    throw new HttpError(400, 'La huella SHA-256 debe tener exactamente 64 caracteres hexadecimales (o dejarse vacía).');
  }
  const sizeRaw = body?.sizeBytes === '' || body?.sizeBytes == null ? 0 : Number(body.sizeBytes);
  if (!Number.isInteger(sizeRaw) || sizeRaw < 0 || sizeRaw > 500_000_000) {
    throw new HttpError(400, 'El tamaño en bytes debe ser un entero positivo (máx. 500 MB).');
  }
  const rawNotes = Array.isArray(body?.notes) ? body.notes : String(body?.notes ?? '').split('\n');
  const notes = rawNotes
    .map((line) => clean(line).replace(/\s+/g, ' ').slice(0, 200))
    .filter(Boolean)
    .slice(0, 20);
  const releasedAt = /^\d{4}-\d{2}-\d{2}$/.test(String(body?.releasedAt ?? '').trim())
    ? String(body.releasedAt).trim()
    : new Date().toISOString().slice(0, 10);
  return {
    versionCode,
    versionName,
    minVersionCode: minRaw,
    required: Boolean(body?.required),
    apkUrl: httpsUrl(body?.apkUrl, 'Enlace del APK', 1000),
    sha256: shaRaw,
    sizeBytes: sizeRaw,
    playUrl: httpsUrl(body?.playUrl, 'Enlace de Google Play', 500),
    notes,
    releasedAt,
    updatedAt: new Date().toISOString(),
  };
}

// ── Perfil público: la foto del titular ──
//
// La portada la pide siempre a /api/perfil/foto (así sale en el HTML aunque no haya
// JavaScript). El panel (/admin/sitio/) la sube ya reducida; aquí solo se acepta si
// sus primeros bytes son de una imagen JPG, PNG o WebP, y se sirve con ese tipo.

const PHOTO_KEY = 'site:photo';
const PHOTO_BYTES = 2_000_000;

/** El tipo real de la imagen, por su firma: no vale lo que diga la petición. */
function imageType(bytes) {
  const ascii = (from, to) => String.fromCharCode(...bytes.subarray(from, to));
  if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) return 'image/jpeg';
  if (ascii(0, 8) === '\x89PNG\r\n\x1a\n') return 'image/png';
  if (ascii(0, 4) === 'RIFF' && ascii(8, 12) === 'WEBP') return 'image/webp';
  return '';
}

async function photoMeta(env) {
  const { keys } = await env.SITE.list({ prefix: PHOTO_KEY, limit: 1 });
  return keys[0]?.name === PHOTO_KEY ? keys[0].metadata || null : null;
}

async function publicPhoto(request, env) {
  const none = () => json({ error: 'Todavía no hay foto.' }, 404, { 'cache-control': 'public, max-age=60' });
  if (!env.SITE) return none();
  const { value, metadata } = await env.SITE.getWithMetadata(PHOTO_KEY, 'arrayBuffer');
  if (!value || !metadata?.type) return none();
  const etag = `"${metadata.updatedAt || metadata.size}"`;
  const headers = { 'content-type': metadata.type, 'cache-control': 'public, max-age=300, stale-while-revalidate=86400', etag, 'x-content-type-options': 'nosniff' };
  if (request.headers.get('if-none-match') === etag) return new Response(null, { status: 304, headers });
  return new Response(request.method === 'HEAD' ? null : value, { headers });
}

async function savePhoto(request, env) {
  const { body, metadata } = await readImage(request, PHOTO_BYTES);
  await env.SITE.put(PHOTO_KEY, body, { metadata });
  return metadata;
}

// ── Reseñas ──

async function publicReviews(env) {
  if (!env.SITE) return json({ enabled: false, reviews: [], count: 0, average: 0 });
  const reviews = (await env.SITE.get('reviews:public', 'json')) || [];
  const average = reviews.length ? reviews.reduce((sum, r) => sum + r.rating, 0) / reviews.length : 0;
  return json({ enabled: true, reviews, count: reviews.length, average: Math.round(average * 10) / 10 }, 200, { 'cache-control': 'public, max-age=120' });
}

async function submitReview(request, env, url) {
  if (!env.SITE) throw new HttpError(503, 'Las reseñas todavía no están abiertas.');
  sameOrigin(request, url);
  const body = await readJson(request, 4000);

  // Campo trampa relleno o envío instantáneo: un robot. Se le dice que sí y no se guarda nada.
  if (clean(body.website) || !(Number(body.elapsed) >= 3000)) return json({ ok: true });

  const name = clean(body.name).replace(/\s+/g, ' ');
  const text = clean(body.text).replace(/[ \t]+/g, ' ').replace(/\n{3,}/g, '\n\n');
  const rating = Number(body.rating);
  if (name.length < 2 || name.length > 40) throw new HttpError(400, 'Escribe un nombre de entre 2 y 40 caracteres.');
  if (!Number.isInteger(rating) || rating < 1 || rating > 5) throw new HttpError(400, 'Elige una calificación de 1 a 5.');
  if (text.length < 10 || text.length > 500) throw new HttpError(400, 'La reseña debe tener entre 10 y 500 caracteres.');
  if (/https?:\/\/|www\./i.test(`${name} ${text}`)) throw new HttpError(400, 'Sin enlaces, por favor.');

  const review = { name, rating, text, createdAt: new Date().toISOString(), status: 'pending' };
  // Los metadatos de una clave admiten 1024 bytes; emojis y acentos pesan más que una letra.
  if (enc.encode(JSON.stringify(review)).length > 1000) throw new HttpError(400, 'La reseña es demasiado larga. Prueba con menos texto o menos emojis.');

  // De aquí en adelante se escribe en el almacén. Primero el freno de ráfagas (no escribe) y
  // los dos topes, leídos antes de anotar nada: pasado el tope del día no se gasta ni una escritura.
  const who = await caller(request, env);
  if (!(await burstOk(env.WRITE_LIMIT, who))) throw new HttpError(429, 'Demasiadas peticiones. Espera un minuto.');
  const dayBucket = `reviews-day:${new Date().toISOString().slice(0, 10)}`;
  const [mine, today] = await Promise.all([used(env, `review:${who}`), used(env, dayBucket)]);
  if (mine >= 3) throw new HttpError(429, 'Ya enviaste varias reseñas hoy. Vuelve a intentarlo mañana.');
  if (today >= DAILY_REVIEWS) throw new HttpError(429, 'Hoy ya recibimos muchas reseñas. Vuelve a intentarlo mañana.');

  try {
    await env.SITE.put(`review:${newReviewId()}`, '1', { metadata: review, expirationTtl: PENDING_DAYS * 86400 });
  } catch (err) {
    console.error('reseña', err);
    throw new HttpError(503, 'No pudimos guardar tu reseña ahora. Inténtalo más tarde.');
  }
  await Promise.all([count(env, `review:${who}`, mine, 86400), count(env, dayBucket, today, 172800)]);
  return json({ ok: true }, 201);
}

/** El id empieza por una cuenta atrás: KV lista por orden alfabético y así salen primero las nuevas. */
function newReviewId() {
  const countdown = (9e15 - Date.now()).toString(36).padStart(11, '0');
  return `${countdown}-${hex(crypto.getRandomValues(new Uint8Array(4)))}`;
}

async function listReviewKeys(env) {
  const keys = [];
  let cursor;
  do {
    const page = await env.SITE.list({ prefix: 'review:', cursor });
    keys.push(...page.keys);
    cursor = page.list_complete ? undefined : page.cursor;
  } while (cursor && keys.length < 5000);
  return keys;
}

/** Todas las reseñas, la más nueva primero. `patch` corrige lo que el listado aún no refleja. */
async function allReviews(env, patch = {}) {
  const reviews = new Map();
  for (const key of await listReviewKeys(env)) {
    if (key.metadata) reviews.set(key.name.slice('review:'.length), key.metadata);
  }
  for (const [id, review] of Object.entries(patch)) {
    if (review) reviews.set(id, review);
    else reviews.delete(id);
  }
  return [...reviews].map(([id, review]) => ({ id, ...review })).sort((a, b) => (a.createdAt < b.createdAt ? 1 : -1));
}

/** Rehace la lista pública: solo lo aprobado y solo lo que se muestra. */
async function rebuildPublic(env, patch) {
  const reviews = (await allReviews(env, patch))
    .filter((r) => r.status === 'approved')
    .slice(0, 60)
    .map(({ id, name, rating, text, createdAt }) => ({ id, name, rating, text, createdAt }));
  await env.SITE.put('reviews:public', JSON.stringify(reviews));
}

// ── Negocio: clientes, catálogo, formas de cobro, documentos y trabajo ──
//
// Es una herramienta para una sola persona: cada colección vive en una clave y el
// panel la carga entera al abrir. Las escrituras llegan en lotes (`ops`) que se
// aplican juntos, así un pago y su recibo se guardan a la vez. KV admite una
// escritura por segundo en cada clave; el panel pone las suyas en fila.
// Con miles de documentos esto pediría una base de datos (D1).

const CRM = {
  customers: { key: 'crm:customers', max: 3000 },
  catalog: { key: 'crm:catalog', max: 1000 },
  paytemplates: { key: 'crm:paytemplates', max: 100 },
  docs: { key: 'crm:docs', max: 10000 },
  projects: { key: 'crm:projects', max: 1000 },
  tasks: { key: 'crm:tasks', max: 10000 },
  time: { key: 'crm:time', max: 30000 },
  expenses: { key: 'crm:expenses', max: 20000 },
  vendors: { key: 'crm:vendors', max: 2000 },
  categories: { key: 'crm:categories', max: 200 },
  brands: { key: 'crm:brands', max: 50 },
  posts: { key: 'crm:posts', max: 10000 },
  pages: { key: 'crm:pages', max: 1000, bytes: 150_000 },
  leads: { key: 'crm:leads', max: 5000 },
  campaigns: { key: 'crm:campaigns', max: 300 },
};
const CRM_ITEM_BYTES = 80_000;
const CRM_SETTINGS_BYTES = 400_000; // el logo va dentro, como imagen en texto
const DOC_PREFIX = { invoice: 'FAC', quote: 'COT', receipt: 'REC', proposal: 'PRO' };
const CRM_ID = /^[A-Za-z0-9_-]{6,64}$/;
const CRM_FIELD = /^[A-Za-z][A-Za-z0-9_]{0,39}$/;

async function readCrm(env) {
  const names = Object.keys(CRM);
  const [settings, ...lists] = await Promise.all([
    env.SITE.get('crm:settings', 'json'),
    ...names.map((name) => env.SITE.get(CRM[name].key, 'json')),
  ]);
  const data = { settings: settings && typeof settings === 'object' ? settings : {} };
  names.forEach((name, i) => {
    data[name] = Array.isArray(lists[i]) ? lists[i] : [];
  });
  return data;
}

/** Copia limpia de lo que manda el panel: solo datos simples y con tamaños acotados. */
function tidy(value, depth = 0) {
  if (value === null || typeof value === 'boolean') return value;
  if (typeof value === 'number') return Number.isFinite(value) ? value : 0;
  if (typeof value === 'string') return value.replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g, '').slice(0, 300_000);
  if (depth > 6) throw new HttpError(400, 'Datos demasiado anidados.');
  if (Array.isArray(value)) {
    if (value.length > 500) throw new HttpError(400, 'Una lista tiene demasiados elementos.');
    return value.map((v) => tidy(v, depth + 1));
  }
  if (typeof value === 'object') {
    const keys = Object.keys(value);
    if (keys.length > 120) throw new HttpError(400, 'Demasiados campos.');
    const out = {};
    for (const key of keys) {
      if (!CRM_FIELD.test(key)) throw new HttpError(400, 'Hay un campo con un nombre no válido.');
      out[key] = tidy(value[key], depth + 1);
    }
    return out;
  }
  throw new HttpError(400, 'Tipo de dato no válido.');
}

const isRecord = (v) => Boolean(v) && typeof v === 'object' && !Array.isArray(v);

/**
 * Facturas, cotizaciones y recibos se numeran aquí, por tipo y por año: FAC-2026-0001.
 * El último número de cada serie queda en crm:seq: borrar la última factura no
 * libera su número para la siguiente. Devuelve true si se usó un número nuevo.
 */
function numberDoc(doc, list, before, seq) {
  if (!DOC_PREFIX[doc.type]) throw new HttpError(400, 'Tipo de documento no válido.');
  if (before?.number && before.type === doc.type) {
    doc.number = before.number;
    return false;
  }
  const year = /^\d{4}-\d{2}-\d{2}$/.test(doc.issueDate || '') ? doc.issueDate.slice(0, 4) : todayHere().slice(0, 4);
  const series = `${DOC_PREFIX[doc.type]}-${year}`;
  const prefix = `${series}-`;
  let top = Number(seq[series]) || 0;
  for (const other of list) {
    if (typeof other.number === 'string' && other.number.startsWith(prefix)) top = Math.max(top, Number(other.number.slice(prefix.length)) || 0);
  }
  doc.number = prefix + String(top + 1).padStart(4, '0');
  seq[series] = top + 1;
  return true;
}

async function writeCrm(env, ops) {
  if (!Array.isArray(ops) || ops.length < 1 || ops.length > 50) throw new HttpError(400, 'Lote de cambios no válido.');
  const data = await readCrm(env);
  const now = new Date().toISOString();
  const touched = new Set();
  const cleanup = [];
  const saved = [];
  const conflicts = [];
  let seq = null;

  for (const op of ops) {
    if (op?.col === 'settings') {
      const settings = tidy(op.item);
      if (op.op !== 'put' || !isRecord(settings)) throw new HttpError(400, 'Datos del negocio no válidos.');
      if (enc.encode(JSON.stringify(settings)).length > CRM_SETTINGS_BYTES) throw new HttpError(413, 'Los datos del negocio pesan demasiado. Prueba con un logo más pequeño.');
      data.settings = { ...settings, updatedAt: now };
      touched.add('settings');
      saved.push({ col: 'settings', item: data.settings });
      continue;
    }

    const spec = CRM[op?.col];
    const id = String(op?.id ?? '');
    if (!spec || !CRM_ID.test(id)) throw new HttpError(400, 'Cambio no válido.');
    const list = data[op.col];
    const at = list.findIndex((x) => x.id === id);

    if (op.op === 'delete') {
      if (at >= 0) {
        // Con el documento se van su enlace público, sus respuestas y su firma.
        if (op.col === 'docs') {
          const token = list[at].share?.token;
          cleanup.push(`crm:pub:${id}`, `crm:sig:${id}`);
          if (token && SHARE_TOKEN.test(token)) cleanup.push(`crm:share:${token}`);
        }
        list.splice(at, 1);
        touched.add(op.col);
      }
      continue;
    }
    if (op.op !== 'put') throw new HttpError(400, 'Operación no válida.');

    let item = tidy(op.item);
    if (!isRecord(item)) throw new HttpError(400, 'Elemento no válido.');
    const before = at >= 0 ? list[at] : null;
    // Un documento editado a la vez en dos sitios: si el panel partió de una versión
    // vieja, no pisa la nueva (con sus pagos). Se le devuelve la del servidor.
    if (op.col === 'docs' && before && typeof op.base === 'string' && op.base && before.updatedAt && op.base !== before.updatedAt) {
      conflicts.push({ col: op.col, item: before });
      continue;
    }
    // Lo que el cliente firmó ya no cambia: solo su estado y a qué factura o proyecto llevó.
    let locked = false;
    if (op.col === 'docs' && before && SIGNABLE.includes(before.type) && (await pubMeta(env, id)).acceptedAt) {
      item = { ...before, status: item.status, invoiceId: item.invoiceId ?? before.invoiceId ?? '', projectId: item.projectId ?? before.projectId ?? '', share: item.share ?? null };
      locked = true;
    }
    item.id = id;
    if (op.col === 'docs') {
      if (!seq && !(before?.number && before.type === item.type)) seq = (await env.SITE.get('crm:seq', 'json')) || {};
      if (numberDoc(item, list, before, seq || {})) touched.add('seq');
    }
    item.createdAt = before?.createdAt || now;
    item.updatedAt = now;
    if (enc.encode(JSON.stringify(item)).length > (spec.bytes || CRM_ITEM_BYTES)) throw new HttpError(413, 'Ese elemento pesa demasiado.');
    if (before) list[at] = item;
    else if (list.length >= spec.max) throw new HttpError(400, 'Llegaste al máximo de elementos de esa lista.');
    else list.push(item);
    touched.add(op.col);
    saved.push(locked ? { col: op.col, item, locked } : { col: op.col, item });
  }

  const keyOf = (col) => (col === 'settings' ? 'crm:settings' : col === 'seq' ? 'crm:seq' : CRM[col].key);
  const valueOf = (col) => JSON.stringify(col === 'seq' ? seq : data[col]);
  try {
    await Promise.all([...touched].map((col) => env.SITE.put(keyOf(col), valueOf(col))));
    await Promise.all(cleanup.map((key) => env.SITE.delete(key)));
  } catch (err) {
    if (/429|too many/i.test(String(err?.message))) throw new HttpError(429, 'Demasiados cambios seguidos.');
    throw err;
  }
  return { ok: true, saved, conflicts };
}

// Recibos de los gastos: imágenes o PDF, cada uno en su clave (crm:file:<id>).
// Se comprueba la firma binaria (magic bytes) al subir y se sirve aislado con sandbox CSP.
const FILE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'application/pdf'];
const FILE_BYTES = 3_000_000;

function sniffFileType(buffer) {
  const b = new Uint8Array(buffer);
  if (b.length >= 8 && b[0] === 0x89 && b[1] === 0x50 && b[2] === 0x4e && b[3] === 0x47 && b[4] === 0x0d && b[5] === 0x0a && b[6] === 0x1a && b[7] === 0x0a) {
    return 'image/png';
  }
  if (b.length >= 3 && b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff) {
    return 'image/jpeg';
  }
  if (b.length >= 12 && b[0] === 0x52 && b[1] === 0x49 && b[2] === 0x46 && b[3] === 0x46 && b[8] === 0x57 && b[9] === 0x45 && b[10] === 0x42 && b[11] === 0x50) {
    return 'image/webp';
  }
  if (b.length >= 5 && b[0] === 0x25 && b[1] === 0x50 && b[2] === 0x44 && b[3] === 0x46 && b[4] === 0x2d) {
    return 'application/pdf';
  }
  return null;
}

async function crmFile(request, env, method, id) {
  const key = `crm:file:${id}`;
  if (method === 'GET') {
    const { value, metadata } = await env.SITE.getWithMetadata(key, 'arrayBuffer');
    if (!value) throw new HttpError(404, 'Ese archivo ya no existe.');
    const type = FILE_TYPES.includes(metadata?.type) ? metadata.type : 'application/octet-stream';
    const disposition = type.startsWith('image/') ? 'inline' : 'attachment';
    return new Response(value, {
      headers: {
        'content-type': type,
        'content-disposition': disposition,
        'content-security-policy': "sandbox; default-src 'none'",
        'x-content-type-options': 'nosniff',
        'cache-control': 'private, max-age=86400',
      },
    });
  }
  if (method === 'PUT') {
    const type = (request.headers.get('content-type') || '').split(';')[0].trim();
    if (!FILE_TYPES.includes(type)) throw new HttpError(415, 'Solo imágenes PNG, JPG o WebP, o un PDF.');
    const declared = Number(request.headers.get('content-length'));
    if (!Number.isFinite(declared) || declared <= 0) throw new HttpError(411, 'Falta el tamaño del archivo.');
    if (declared > FILE_BYTES) throw new HttpError(413, 'El archivo pasa de 3 MB.');
    const body = await request.arrayBuffer();
    if (body.byteLength > FILE_BYTES) throw new HttpError(413, 'El archivo pasa de 3 MB.');
    const sniffed = sniffFileType(body);
    if (!sniffed || sniffed !== type) throw new HttpError(415, 'El contenido del archivo no coincide con un PNG, JPG, WebP o PDF válido.');
    await env.SITE.put(key, body, { metadata: { type: sniffed, size: body.byteLength } });
    return json({ ok: true, id, type: sniffed, size: body.byteLength }, 201);
  }
  if (method === 'DELETE') {
    await env.SITE.delete(key);
    return json({ ok: true });
  }
  throw new HttpError(405, 'Método no permitido.');
}

// ── Copias de seguridad ──
//
// Una copia es todo lo de Negocio (lo que devuelve readCrm) en una clave
// crm:backup:<fecha>, con lo justo en sus metadatos (cuándo, de qué tipo, cuánto
// pesa, su huella y cuántos elementos tiene cada lista) para listarlas sin
// abrirlas. Las automáticas las hace el cron del Worker (wrangler.jsonc, una vez al
// día) solo si algo cambió desde la última, y se guardan las últimas `keep` (14 si
// no se dice otra cosa, de 3 a 60). Antes de restaurar se guarda siempre lo que
// había. Los archivos (recibos, documentos de marca) no van dentro: siguen en sus
// claves y la copia solo los nombra.

const BACKUP_PREFIX = 'crm:backup:';
const BACKUP_ID = /^\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}-\d{3}Z$/;
const BACKUP_KEEP = 14;
const BACKUP_OTHERS = 20; // a mano y de antes de restaurar
const BACKUP_BYTES = 24_000_000;

const keepOf = (settings) => Math.max(3, Math.min(60, Math.round(Number(settings?.backup?.keep)) || BACKUP_KEEP));

async function listBackups(env) {
  const out = [];
  let cursor;
  do {
    const page = await env.SITE.list({ prefix: BACKUP_PREFIX, cursor });
    for (const k of page.keys) out.push({ id: k.name.slice(BACKUP_PREFIX.length), ...(k.metadata || {}) });
    cursor = page.list_complete ? null : page.cursor;
  } while (cursor);
  return out.sort((a, b) => (a.id < b.id ? 1 : -1));
}

async function makeBackup(env, kind, { onlyIfChanged = false } = {}) {
  const data = await readCrm(env);
  const text = JSON.stringify(data);
  const hash = b64url(await crypto.subtle.digest('SHA-256', enc.encode(text))).slice(0, 22);
  const list = await listBackups(env);
  if (onlyIfChanged && list[0]?.hash === hash) return { skipped: true, backup: list[0] };
  const bytes = enc.encode(text).length;
  if (bytes > BACKUP_BYTES) throw new HttpError(413, 'Tus datos pasan de lo que cabe en una copia del servidor. Descárgala desde el panel.');
  const at = new Date().toISOString();
  const id = at.replace(/[:.]/g, '-');
  const meta = { at, kind, hash, bytes, counts: Object.fromEntries(Object.keys(CRM).map((name) => [name, data[name].length])) };
  await env.SITE.put(BACKUP_PREFIX + id, `{"version":1,"kind":"${kind}","at":"${at}","data":${text}}`, { metadata: meta });
  // Las automáticas más viejas que las últimas `keep` se van; las demás, a partir de 20.
  const all = [{ id, ...meta }, ...list];
  const autos = all.filter((b) => b.kind === 'auto');
  const others = all.filter((b) => b.kind !== 'auto');
  const old = [...autos.slice(keepOf(data.settings)), ...others.slice(BACKUP_OTHERS)];
  await Promise.all(old.map((b) => env.SITE.delete(BACKUP_PREFIX + b.id)));
  return { backup: { id, ...meta } };
}

/** Lo que llega para restaurar (una copia del servidor o un archivo descargado del panel), limpio y con sus topes. */
function cleanBackup(input) {
  const src = isRecord(input?.data) ? input.data : input;
  if (!isRecord(src) || !Object.keys(CRM).some((name) => Array.isArray(src[name]))) throw new HttpError(400, 'Ese archivo no es una copia de Negocio.');
  const out = { settings: null };
  if (isRecord(src.settings)) {
    const { updatedAt, ...settings } = tidy(src.settings);
    if (enc.encode(JSON.stringify(settings)).length > CRM_SETTINGS_BYTES) throw new HttpError(413, 'Los datos del negocio de la copia pesan demasiado.');
    out.settings = settings;
  }
  for (const [name, spec] of Object.entries(CRM)) {
    const list = Array.isArray(src[name]) ? src[name].filter(isRecord) : [];
    if (list.length > spec.max) throw new HttpError(400, `La copia trae más elementos de los que admite una lista (${name}).`);
    const seen = new Set();
    out[name] = [];
    for (const raw of list) {
      const item = tidy(raw);
      if (!CRM_ID.test(String(item.id ?? '')) || seen.has(item.id)) continue;
      if (enc.encode(JSON.stringify(item)).length > (spec.bytes || CRM_ITEM_BYTES)) throw new HttpError(413, 'Un elemento de la copia pesa demasiado.');
      seen.add(item.id);
      out[name].push(item);
    }
  }
  return out;
}

async function restoreCrm(env, data) {
  const before = await makeBackup(env, 'restore');
  const writes = Object.keys(CRM).map((name) => env.SITE.put(CRM[name].key, JSON.stringify(data[name])));
  if (data.settings) writes.push(env.SITE.put('crm:settings', JSON.stringify({ ...data.settings, updatedAt: new Date().toISOString() })));
  // La numeración no retrocede: el último número de cada serie sigue siendo el mayor conocido.
  const seq = (await env.SITE.get('crm:seq', 'json')) || {};
  for (const doc of data.docs) {
    const m = /^([A-Z]{3}-\d{4})-(\d+)$/.exec(String(doc.number || ''));
    if (m) seq[m[1]] = Math.max(Number(seq[m[1]]) || 0, Number(m[2]));
  }
  writes.push(env.SITE.put('crm:seq', JSON.stringify(seq)));
  await Promise.all(writes);
  return { ok: true, before: before.backup, counts: Object.fromEntries(Object.keys(CRM).map((name) => [name, data[name].length])) };
}

async function crmBackups(request, env, path, method) {
  if (path === '/crm/backups' && method === 'GET') return json({ backups: await listBackups(env), keep: keepOf(await env.SITE.get('crm:settings', 'json')) });
  if (path === '/crm/backups' && method === 'POST') return json(await makeBackup(env, 'manual'), 201);
  if (path === '/crm/restore' && method === 'POST') return json(await restoreCrm(env, cleanBackup(await readJson(request, BACKUP_BYTES))));
  const one = /^\/crm\/backups\/([0-9TZ-]{24})(\/restore)?$/.exec(path);
  if (!one || !BACKUP_ID.test(one[1])) return null;
  const key = BACKUP_PREFIX + one[1];
  if (!one[2] && method === 'GET') {
    const text = await env.SITE.get(key);
    if (!text) throw new HttpError(404, 'Esa copia ya no existe.');
    return new Response(text, {
      headers: { 'content-type': 'application/json; charset=utf-8', 'content-disposition': `attachment; filename="negocio-${one[1].slice(0, 10)}.json"`, 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' },
    });
  }
  if (!one[2] && method === 'DELETE') {
    await env.SITE.delete(key);
    return json({ ok: true });
  }
  if (one[2] && method === 'POST') {
    const saved = await env.SITE.get(key, 'json');
    if (!saved) throw new HttpError(404, 'Esa copia ya no existe.');
    return json(await restoreCrm(env, cleanBackup(saved)));
  }
  throw new HttpError(405, 'Método no permitido.');
}

/** El cron diario: una copia si hay algo nuevo (y si no se apagaron en el panel). */
async function scheduledBackup(env) {
  if (!env.SITE) return;
  const settings = await env.SITE.get('crm:settings', 'json');
  if (settings?.backup?.auto === false) return;
  await makeBackup(env, 'auto', { onlyIfChanged: true });
}

// ── Enlaces públicos de documentos ──
//
// Un enlace es un token largo y aleatorio: crm:share:<token> guarda a qué
// documento lleva, su contraseña (resumida con PBKDF2, nunca en claro) y cuándo
// caduca. Lo que pasa en el enlace (aperturas, firma, rechazo) va aparte, en los
// metadatos de crm:pub:<docId>, y la firma dibujada en crm:sig:<docId>: la
// página pública nunca reescribe la lista de documentos del panel.

const SHARE_TOKEN = /^[A-Za-z0-9_-]{32}$/;
const SIGNABLE = ['quote', 'proposal'];
const VIEW_GAP = 30 * 60 * 1000; // una apertura cada media hora como mucho
const SHARE_DAYS = [0, 7, 30, 90];
const PUBLIC_FIELDS = ['type', 'number', 'status', 'issueDate', 'dueDate', 'validUntil', 'currency', 'equiv', 'customer', 'from', 'items',
  'discount', 'tax', 'withholding', 'shipping', 'payment', 'notes', 'sections', 'signature', 'style', 'title', 'blocks', 'method',
  'balanceAfter', 'invoiceNumber'];

const pubMeta = async (env, docId) => (await env.SITE.getWithMetadata(`crm:pub:${docId}`)).metadata || {};

/** Igual que readPub, pero si KV no deja listar (cuota del día agotada) el panel carga igual. */
async function readPubSafe(env) {
  try {
    return await readPub(env);
  } catch (err) {
    console.error('pub', err);
    return null;
  }
}

async function readPub(env) {
  const pub = {};
  let cursor;
  do {
    const page = await env.SITE.list({ prefix: 'crm:pub:', cursor });
    for (const key of page.keys) if (key.metadata) pub[key.name.slice('crm:pub:'.length)] = key.metadata;
    cursor = page.list_complete ? undefined : page.cursor;
  } while (cursor);
  return pub;
}

async function hashSharePassword(password, salt) {
  const key = await crypto.subtle.importKey('raw', enc.encode(password), 'PBKDF2', false, ['deriveBits']);
  const bits = await crypto.subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt: enc.encode(salt), iterations: 100_000 }, key, 256);
  return hex(bits);
}

/** Llave para que la página pública cargue las imágenes del documento sin volver a pedir la contraseña. */
async function fileKey(token, fileId, salt) {
  return hex(await crypto.subtle.digest('SHA-256', enc.encode(`${token}|${fileId}|${salt}`))).slice(0, 32);
}

async function createShare(env, body) {
  const docId = String(body.docId || '');
  if (!CRM_ID.test(docId)) throw new HttpError(400, 'Documento no válido.');
  const docs = (await env.SITE.get(CRM.docs.key, 'json')) || [];
  if (!docs.some((d) => d.id === docId)) throw new HttpError(404, 'Guarda el documento antes de compartirlo.');
  const password = String(body.password ?? '');
  if (password && (password.length < 4 || password.length > 100)) throw new HttpError(400, 'La contraseña debe tener entre 4 y 100 caracteres.');
  const days = Number(body.days) || 0;
  if (!SHARE_DAYS.includes(days)) throw new HttpError(400, 'Caducidad no válida.');
  const token = b64url(crypto.getRandomValues(new Uint8Array(24)));
  const salt = hex(crypto.getRandomValues(new Uint8Array(16)));
  const record = {
    docId,
    salt,
    hash: password ? await hashSharePassword(password, salt) : '',
    expiresAt: days ? Date.now() + days * 86400000 : 0,
    createdAt: new Date().toISOString(),
  };
  await env.SITE.put(`crm:share:${token}`, JSON.stringify(record), days ? { expirationTtl: (days + 1) * 86400 } : undefined);
  return { token, expiresAt: record.expiresAt, hasPassword: Boolean(password), createdAt: record.createdAt };
}

/** Solo lo que se ve en la hoja: nada de notas internas, enlaces a proyectos ni identificadores. */
function publicView(doc) {
  const out = {};
  for (const key of PUBLIC_FIELDS) if (doc[key] !== undefined) out[key] = doc[key];
  out.payments = (doc.payments || []).map((p) => ({ amount: p.amount, date: p.date }));
  return out;
}

/** Las imágenes subidas al panel se sirven por el enlace, con una llave por imagen. */
async function exposeFiles(data, token, salt) {
  let text = JSON.stringify(data);
  const ids = new Set([...text.matchAll(/\/api\/admin\/crm\/files\/([A-Za-z0-9_-]{6,64})/g)].map((m) => m[1]));
  for (const id of ids) text = text.replaceAll(`/api/admin/crm/files/${id}`, `/api/public/doc/${token}/file/${id}?k=${await fileKey(token, id, salt)}`);
  return JSON.parse(text);
}

const publicResponse = (pub) => ({ acceptedAt: pub.acceptedAt || '', name: pub.name || '', mode: pub.mode || '', declinedAt: pub.declinedAt || '' });

const DEFAULT_PORTAL_FUNCTION_URL = 'https://zblcnysojrogwbflived.supabase.co/functions/v1/portal';

/** Avisa a Supabase (sin bloquear la respuesta al cliente) cuando se abre, firma o rechaza un documento. */
function notifyPortalDoc(env, ctx, docId, status) {
  const hookSecret = env.PORTAL_HOOK_SECRET || '';
  const ticketSecret = env.PORTAL_TICKET_SECRET || '';
  if (!hookSecret && !ticketSecret) return;
  const target = env.PORTAL_FUNCTION_URL || DEFAULT_PORTAL_FUNCTION_URL;
  const headers = {
    'content-type': 'application/json',
    ...(hookSecret ? { 'x-portal-hook': hookSecret } : { 'x-portal-ticket-secret': ticketSecret }),
  };
  const job = fetch(target, {
    method: 'POST',
    headers,
    body: JSON.stringify({ action: 'doc_event', crm_doc_id: docId, status }),
    signal: typeof AbortSignal !== 'undefined' && AbortSignal.timeout ? AbortSignal.timeout(5000) : undefined,
  })
    .then((res) => res.body?.cancel())
    .catch((err) => console.error('portal-doc-webhook', err?.message || err));
  if (ctx?.waitUntil) ctx.waitUntil(job);
}

async function publicDoc(request, env, url, ctx) {
  if (!env.SITE) throw new HttpError(503, 'No disponible.');
  const m = /^\/api\/public\/doc\/([A-Za-z0-9_-]{32})(?:\/(accept|decline)|\/file\/([A-Za-z0-9_-]{6,64}))?$/.exec(url.pathname);
  if (!m) throw new HttpError(404, 'No existe.');
  const [, token, action, fileId] = m;
  const share = await env.SITE.get(`crm:share:${token}`, 'json');
  const gone = !share || (share.expiresAt && share.expiresAt < Date.now());

  if (fileId) {
    if (request.method !== 'GET' || gone) throw new HttpError(404, 'No existe.');
    if (url.searchParams.get('k') !== (await fileKey(token, fileId, share.salt))) throw new HttpError(403, 'Enlace no válido.');
    return crmFile(request, env, 'GET', fileId);
  }
  if (request.method !== 'POST') throw new HttpError(405, 'Método no permitido.');
  sameOrigin(request, url);
  if (gone) throw new HttpError(410, 'Este enlace ya no está disponible. Pide uno nuevo a quien te lo envió.');
  const body = await readJson(request, 200_000);
  const who = await caller(request, env);

  if (share.hash) {
    const given = String(body.password ?? '');
    if (!given) return json({ needsPassword: true }, 401);
    if (!(await burstOk(env.LOGIN_LIMIT, `${who}|${token}`))) throw new HttpError(429, 'Demasiados intentos. Espera un minuto.');
    if (!(await samePassword(await hashSharePassword(given, share.salt), share.hash))) return json({ needsPassword: true, error: 'Contraseña incorrecta.' }, 401);
  }

  const docs = (await env.SITE.get(CRM.docs.key, 'json')) || [];
  const doc = docs.find((d) => d.id === share.docId);
  if (!doc) throw new HttpError(410, 'Este documento ya no existe.');
  const pubKey = `crm:pub:${doc.id}`;
  const pub = await pubMeta(env, doc.id);

  if (!action) {
    const now = Date.now();
    const wasViewed = Boolean(pub.viewedAt);
    // Lo que abre el dueño desde su panel («Abrir») no cuenta como visita del cliente.
    if (body.own !== true && (!pub.lastViewAt || now - pub.lastViewAt > VIEW_GAP)) {
      const next = { ...pub, views: (pub.views || 0) + 1, viewedAt: pub.viewedAt || new Date(now).toISOString(), lastViewAt: now };
      try {
        await env.SITE.put(pubKey, '1', { metadata: next });
        Object.assign(pub, next);
        if (!wasViewed && SIGNABLE.includes(doc.type) && !pub.acceptedAt && !pub.declinedAt) {
          notifyPortalDoc(env, ctx, doc.id, 'viewed');
        }
      } catch (err) {
        console.error('apertura', err);
      }
    }
    const settings = (await env.SITE.get('crm:settings', 'json')) || {};
    const drawn = pub.acceptedAt && pub.mode === 'drawn' ? await env.SITE.get(`crm:sig:${doc.id}`) : null;
    const data = { doc: publicView(doc), business: { name: settings.name || '', logo: settings.logo || '' }, response: publicResponse(pub), drawn };
    return json(await exposeFiles(data, token, share.salt));
  }

  if (!SIGNABLE.includes(doc.type)) throw new HttpError(400, 'Este documento no se firma.');
  if (pub.acceptedAt || pub.declinedAt) throw new HttpError(409, 'Este documento ya tiene respuesta.');
  if (doc.status === 'void' || doc.status === 'declined') throw new HttpError(409, 'Este documento ya no admite respuesta. Pide uno actualizado.');
  if (doc.validUntil && doc.validUntil < todayHere()) throw new HttpError(410, 'Este documento ya venció. Pide uno actualizado.');
  if (!(await burstOk(env.WRITE_LIMIT, who))) throw new HttpError(429, 'Demasiadas peticiones. Espera un minuto.');

  if (action === 'accept') {
    const name = clean(body.name).replace(/\s+/g, ' ').slice(0, 80);
    if (name.length < 2) throw new HttpError(400, 'Escribe tu nombre completo.');
    if (body.agree !== true) throw new HttpError(400, 'Marca la casilla para aceptar.');
    const mode = body.mode === 'drawn' ? 'drawn' : 'typed';
    if (mode === 'drawn') {
      const image = String(body.image || '');
      if (!/^data:image\/png;base64,[A-Za-z0-9+/]+=*$/.test(image) || image.length > 150_000) throw new HttpError(400, 'La firma dibujada no es válida. Prueba a escribirla.');
      await env.SITE.put(`crm:sig:${doc.id}`, image);
    }
    const next = { ...pub, acceptedAt: new Date().toISOString(), name, mode, by: who.slice(0, 12) };
    await env.SITE.put(pubKey, '1', { metadata: next });
    notifyPortalDoc(env, ctx, doc.id, 'accepted');
    return json({ ok: true, response: publicResponse(next) });
  }

  const reason = clean(body.reason).replace(/\s+/g, ' ').slice(0, 160);
  const next = { ...pub, declinedAt: new Date().toISOString(), reason };
  await env.SITE.put(pubKey, '1', { metadata: next });
  notifyPortalDoc(env, ctx, doc.id, 'declined');
  return json({ ok: true, response: publicResponse(next) });
}

// ── Panel ──

const passwordOk = (env) => typeof env.ADMIN_PASSWORD === 'string' && env.ADMIN_PASSWORD.length >= MIN_PASSWORD;

async function sessionKey(env) {
  // SESSION_SECRET es opcional: cambiarlo cierra todas las sesiones sin tocar la contraseña.
  const material = await crypto.subtle.digest('SHA-256', enc.encode(`sd-admin-session|${env.ADMIN_PASSWORD}|${env.SESSION_SECRET || ''}`));
  return crypto.subtle.importKey('raw', material, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);
}

async function cookieRevokeKey(rawCookie) {
  const digest = await crypto.subtle.digest('SHA-256', enc.encode(rawCookie));
  return `crm:revoked:${hex(digest).slice(0, 32)}`;
}

function readAdminCookie(request) {
  const header = request.headers.get('Cookie') || '';
  const m3 = new RegExp(`(?:^|;\\s*)${COOKIE}=(\\d+)\\.([A-Za-z0-9_-]{8,32})\\.([A-Za-z0-9_-]+)`).exec(header);
  if (m3) return { raw: `${m3[1]}.${m3[2]}.${m3[3]}`, expires: Number(m3[1]), payload: `admin|${m3[1]}|${m3[2]}`, sig: m3[3] };
  const m2 = new RegExp(`(?:^|;\\s*)${COOKIE}=(\\d+)\\.([A-Za-z0-9_-]+)`).exec(header);
  if (m2) return { raw: `${m2[1]}.${m2[2]}`, expires: Number(m2[1]), payload: `admin|${m2[1]}`, sig: m2[2] };
  return null;
}

async function issueCookie(env) {
  const expires = Date.now() + SESSION_HOURS * 3600 * 1000;
  const jti = b64url(crypto.getRandomValues(new Uint8Array(12)));
  const signature = await crypto.subtle.sign('HMAC', await sessionKey(env), enc.encode(`admin|${expires}|${jti}`));
  return `${COOKIE}=${expires}.${jti}.${b64url(signature)}; Path=/api/admin; HttpOnly; Secure; SameSite=Strict; Max-Age=${SESSION_HOURS * 3600}`;
}

async function isAdmin(request, env) {
  if (!passwordOk(env)) return false;
  const parsed = readAdminCookie(request);
  if (!parsed || parsed.expires < Date.now()) return false;
  try {
    const valid = await crypto.subtle.verify('HMAC', await sessionKey(env), fromB64url(parsed.sig), enc.encode(parsed.payload));
    if (!valid) return false;
    if (env.SITE && (await env.SITE.get(await cookieRevokeKey(parsed.raw)))) return false;
    return true;
  } catch {
    return false;
  }
}

/** Compara sin filtrar por el tiempo cuántos caracteres coinciden. */
async function samePassword(given, real) {
  const key = await crypto.subtle.generateKey({ name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const [a, b] = (await Promise.all([given, real].map((v) => crypto.subtle.sign('HMAC', key, enc.encode(v))))).map((v) => new Uint8Array(v));
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

async function admin(request, env, url) {
  const path = url.pathname.slice('/api/admin'.length);
  const { method } = request;
  if (method !== 'GET') sameOrigin(request, url);

  if (path === '/session' && method === 'GET') {
    return json({ configured: passwordOk(env), storage: Boolean(env.SITE), authed: await isAdmin(request, env) });
  }

  if (path === '/login' && method === 'POST') {
    if (!passwordOk(env)) throw new HttpError(503, 'Falta definir la contraseña del panel.');
    if (!env.SITE) throw new HttpError(503, 'Falta el almacén de datos.');
    // Con el limitador enlazado no hace falta gastar escrituras del almacén en contar intentos.
    const who = await caller(request, env);
    const calm = env.LOGIN_LIMIT ? await burstOk(env.LOGIN_LIMIT, who) : await allow(env, `login:${who}`, 8, 900);
    if (!calm) throw new HttpError(429, 'Demasiados intentos. Espera un minuto.');
    const body = await readJson(request, 1000);
    if (!(await samePassword(String(body.password ?? ''), env.ADMIN_PASSWORD))) throw new HttpError(401, 'Contraseña incorrecta.');
    return json({ ok: true }, 200, { 'set-cookie': await issueCookie(env) });
  }

  if (path === '/logout' && method === 'POST') {
    const parsed = readAdminCookie(request);
    if (parsed && env.SITE && parsed.expires > Date.now() && passwordOk(env)) {
      const valid = await crypto.subtle.verify('HMAC', await sessionKey(env), fromB64url(parsed.sig), enc.encode(parsed.payload)).catch(() => false);
      if (valid) {
        const ttl = Math.max(60, Math.ceil((parsed.expires - Date.now()) / 1000));
        await env.SITE.put(await cookieRevokeKey(parsed.raw), '1', { expirationTtl: ttl });
      }
    }
    return json({ ok: true }, 200, { 'set-cookie': `${COOKIE}=; Path=/api/admin; HttpOnly; Secure; SameSite=Strict; Max-Age=0` });
  }

  if (!(await isAdmin(request, env))) throw new HttpError(401, 'Inicia sesión.');
  if (!env.SITE) throw new HttpError(503, 'Falta el almacén de datos.');

  if (path === '/changelog' && method === 'GET') return json({ entries: await readChangelog(env) });
  if (path === '/changelog' && method === 'PUT') {
    const entries = validateChangelog((await readJson(request, 400000)).entries);
    await env.SITE.put('changelog', JSON.stringify(entries));
    return json({ ok: true, entries });
  }

  if (path === '/reviews' && method === 'GET') return json({ reviews: await allReviews(env) });
  if (path === '/download' && method === 'GET') return json(await readDownload(env));
  if (path === '/download' && method === 'PUT') {
    const download = validateDownload(await readJson(request, 4000));
    await env.SITE.put(DOWNLOAD_KEY, JSON.stringify(download));
    return json(download);
  }

  if (path === '/portal-app' && method === 'GET') return json(await readPortalRelease(env));
  if (path === '/portal-app' && method === 'PUT') {
    const rel = validatePortalRelease(await readJson(request, 8000));
    await env.SITE.put(PORTAL_APP_KEY, JSON.stringify(rel));
    return json(rel);
  }

  if (path === '/apps/play' && method === 'GET') return json({ play: await readAppsPlay(env) });
  if (path === '/apps/play' && method === 'PUT') {
    const body = await readJson(request, 4000);
    const app = String(body?.app || '');
    await knownApp(env, app);
    const play = await readAppsPlay(env);
    play[app] = validatePlaySteps(body.steps);
    await env.SITE.put(APPS_PLAY_KEY, JSON.stringify(play));
    return json({ play });
  }
  if (path === '/apps' || path.startsWith('/apps/')) {
    const res = await appsAdmin(request, env, path, method);
    if (res) return res;
  }

  if (path === '/perfil' && method === 'GET') return json({ photo: await photoMeta(env) });
  if (path === '/perfil/foto' && method === 'PUT') return json({ photo: await savePhoto(request, env) });
  if (path === '/perfil/foto' && method === 'DELETE') {
    await env.SITE.delete(PHOTO_KEY);
    return json({ photo: null });
  }

  // Pase de un solo uso para el portal de clientes: prueba ante la función de Supabase
  // que quien pide crear o abrir la cuenta del estudio tiene abierta la sesión del panel.
  if (path === '/portal-ticket' && method === 'POST') {
    let purpose = 'claim';
    const len = Number(request.headers.get('content-length'));
    if (Number.isFinite(len) && len > 0) {
      const body = await readJson(request, 200);
      if (body.purpose === 'claim' || body.purpose === 'ticket_login') purpose = body.purpose;
      else if (body.purpose !== undefined) throw new HttpError(400, 'Propósito no válido.');
    }
    const ticket = b64url(crypto.getRandomValues(new Uint8Array(32)));
    await env.SITE.put(`portal:ticket:${ticket}`, JSON.stringify({ purpose }), { expirationTtl: 120 });
    return json({ ticket });
  }
  if (path === '/crm' && method === 'GET') return json({ ...(await readCrm(env)), pub: await readPubSafe(env) });
  if (path === '/crm/pub' && method === 'GET') return json({ pub: await readPubSafe(env) });
  if (path === '/crm/share' && method === 'POST') return json(await createShare(env, await readJson(request, 2000)), 201);
  const shareKey = /^\/crm\/share\/([A-Za-z0-9_-]{32})$/.exec(path);
  if (shareKey && method === 'DELETE') {
    await env.SITE.delete(`crm:share:${shareKey[1]}`);
    return json({ ok: true });
  }
  const sig = /^\/crm\/signature\/([A-Za-z0-9_-]{6,64})$/.exec(path);
  if (sig && method === 'GET') {
    const image = await env.SITE.get(`crm:sig:${sig[1]}`);
    if (!image) throw new HttpError(404, 'Sin firma dibujada.');
    const bytes = Uint8Array.from(atob(image.slice(image.indexOf(',') + 1)), (c) => c.charCodeAt(0));
    return new Response(bytes, { headers: { 'content-type': 'image/png', 'cache-control': 'private, max-age=3600', 'x-content-type-options': 'nosniff' } });
  }
  if (path === '/crm/batch' && method === 'POST') return json(await writeCrm(env, (await readJson(request, 2_000_000)).ops));
  if (path === '/crm/backups' || path === '/crm/restore' || path.startsWith('/crm/backups/')) {
    const res = await crmBackups(request, env, path, method);
    if (res) return res;
  }
  const file = /^\/crm\/files\/([A-Za-z0-9_-]{6,64})$/.exec(path);
  if (file) return crmFile(request, env, method, file[1]);

  const one = /^\/reviews\/([a-z0-9-]{6,40})$/.exec(path);
  if (one) {
    const key = `review:${one[1]}`;
    if (method === 'DELETE') {
      await env.SITE.delete(key);
      await rebuildPublic(env, { [one[1]]: null });
      return json({ ok: true });
    }
    if (method === 'POST') {
      const { status } = await readJson(request, 200);
      if (!['approved', 'rejected', 'pending'].includes(status)) throw new HttpError(400, 'Estado no válido.');
      const found = await env.SITE.getWithMetadata(key);
      if (!found.metadata) throw new HttpError(404, 'Esa reseña ya no existe.');
      const review = { ...found.metadata, status };
      const days = { approved: 0, pending: PENDING_DAYS, rejected: REJECTED_DAYS }[status];
      await env.SITE.put(key, '1', days ? { metadata: review, expirationTtl: days * 86400 } : { metadata: review });
      await rebuildPublic(env, { [one[1]]: review });
      return json({ ok: true, review: { id: one[1], ...review } });
    }
  }

  return fail(404, 'No existe.');
}

// ── CeroFiao: el modelo en línea (CF-2057) ──
//
// Si la persona lo enciende en la app (Ajustes › Escáner y voz › Modelo en línea),
// la app manda aquí lo que preguntó o el texto leído de una factura, y las cifras que
// ella misma le pasa al modelo para contestar. Este punto se lo da a Workers AI y
// devuelve la respuesta. No guarda nada: ni en el almacén ni en los registros.
//
// El modelo lo fija el servidor; la app no puede pedir otro. Con la clave
// CEROFIAO_AI_KEY (un secreto que pone el dueño en Cloudflare, y la misma en la app)
// y el enlace AI de wrangler.jsonc. Sin cualquiera de los dos, no atiende.

const AI_MODEL = '@cf/google/gemma-4-26b-a4b-it';
const AI_MAX_BYTES = 64_000;
const AI_MAX_MESSAGES = 24;
const AI_MAX_TOOLS = 16;
const AI_MAX_TOKENS = 1024;

async function cerofiaoAi(request, env) {
  if (!env.AI || !env.CEROFIAO_AI_KEY) throw new HttpError(503, 'El modelo en línea no está activado.');
  const given = (request.headers.get('Authorization') || '').replace(/^Bearer\s+/i, '');
  if (!given || !(await samePassword(given, env.CEROFIAO_AI_KEY))) throw new HttpError(401, 'Clave incorrecta.');
  if (!(await burstOk(env.AI_LIMIT, await caller(request, env)))) throw new HttpError(429, 'Demasiadas preguntas seguidas. Espera un minuto.');

  const body = await readJson(request, AI_MAX_BYTES);
  const messages = (Array.isArray(body.messages) ? body.messages : []).map((m, i) => aiMessage(m, i)).filter(Boolean);
  if (!messages.length || messages.length > AI_MAX_MESSAGES) throw new HttpError(400, 'Faltan los mensajes, o son demasiados.');
  const input = {
    messages,
    max_completion_tokens: Math.min(Math.max(Number(body.max_tokens) || 512, 1), AI_MAX_TOKENS),
    temperature: Math.min(Math.max(Number(body.temperature ?? 0.3) || 0, 0), 1.5),
  };
  if (Array.isArray(body.tools) && body.tools.length) {
    const cleanTools = body.tools.slice(0, AI_MAX_TOOLS).map(aiTool).filter(Boolean);
    if (cleanTools.length) input.tools = cleanTools;
  }
  if (body.response_format && typeof body.response_format === 'object') {
    const rfType = body.response_format.type;
    if (rfType === 'text' || rfType === 'json_object') {
      input.response_format = { type: rfType };
    } else if (rfType === 'json_schema' && body.response_format.json_schema && typeof body.response_format.json_schema === 'object') {
      input.response_format = { type: 'json_schema', json_schema: body.response_format.json_schema };
    }
  }

  let result;
  try {
    result = await env.AI.run(AI_MODEL, input);
  } catch (err) {
    // Solo el tipo de error: nada de lo que se preguntó queda en los registros.
    console.error('cerofiao-ai', err?.name || 'error');
    throw new HttpError(502, 'La IA no contestó. Prueba otra vez.');
  }
  return json(aiReply(result));
}

/** Un mensaje de la conversación, solo con lo que el modelo necesita. */
function aiMessage(m, idx = 0) {
  if (!m || typeof m !== 'object') return null;
  const role = String(m.role || '');
  const content = typeof m.content === 'string' ? m.content.slice(0, 16_000) : '';
  // Solo se acepta un mensaje `system` al principio de la conversación.
  if (role === 'system') return idx === 0 ? { role, content } : null;
  if (role === 'user') return { role, content };
  if (role === 'assistant') {
    const calls = Array.isArray(m.tool_calls) ? m.tool_calls.slice(0, 8).map(aiCall) : [];
    return calls.length ? { role, content, tool_calls: calls } : { role, content };
  }
  if (role === 'tool') return { role, content, tool_call_id: String(m.tool_call_id || '').slice(0, 80), ...(m.name ? { name: String(m.name).slice(0, 64) } : {}) };
  return null;
}

/** Valida la forma de una herramienta para no reenviar propiedades arbitrarias a Workers AI. */
function aiTool(t) {
  if (!t || typeof t !== 'object' || t.type !== 'function' || !t.function || typeof t.function !== 'object') return null;
  const name = String(t.function.name || '');
  if (!/^[a-zA-Z0-9_-]{1,64}$/.test(name)) return null;
  const out = { type: 'function', function: { name } };
  if (typeof t.function.description === 'string') out.function.description = t.function.description.slice(0, 500);
  if (t.function.parameters && typeof t.function.parameters === 'object') out.function.parameters = t.function.parameters;
  return out;
}

/** Una llamada a una herramienta, como la escribe la API de OpenAI (la que sigue Workers AI). */
function aiCall(call, i) {
  const fn = call?.function || call || {};
  const args = fn.arguments;
  return {
    id: String(call?.id || `llamada_${i}`),
    type: 'function',
    function: { name: String(fn.name || ''), arguments: typeof args === 'string' ? args : JSON.stringify(args ?? {}) },
  };
}

/** La respuesta de Workers AI, en la forma que lee la app: texto y llamadas a herramientas. */
function aiReply(result) {
  const message = result?.choices?.[0]?.message;
  const raw = message ? message.content : result?.response;
  const text = typeof raw === 'string' ? raw : raw == null ? '' : JSON.stringify(raw);
  const calls = (message ? message.tool_calls : result?.tool_calls) || [];
  return { text, tool_calls: calls.map(aiCall), usage: result?.usage ?? null };
}
