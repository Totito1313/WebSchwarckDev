// Los archivos que sube el conector: al bucket privado `negocio`, con su fila en `crm_files`, igual
// que los sube el escritorio (`schwarck-core/src/storage.rs`) y el teléfono (`negocio-storage.ts`).
// Las fichas guardan `storage://negocio/{ruta}`, que las dos apps firman al enseñarlo.
//
// Tres maneras de traer el archivo:
// - `enlace`: una dirección https pública (también un enlace de Google Drive o de Dropbox compartido
//   con «cualquiera con el enlace»). La baja el servidor, con tope de tamaño y sin entrar en la red
//   interna.
// - `contenido`: el archivo en base64, para los pequeños (un SVG, un icono).
// - una subida en dos pasos para quien puede mandar archivos por HTTP (Claude Code, un programa):
//   `pedir_subida` da una dirección firmada para un PUT y `terminar_subida` lo engancha a su ficha.

type Row = Record<string, any>;

export class FileFail extends Error {}

export const BUCKET = 'negocio';
/** El tope del bucket (50 MB). */
export const MAX_BYTES = 52_428_800;
/** Lo que se admite en `contenido` (base64): para lo pequeño. */
export const MAX_INLINE_BYTES = 8_000_000;

const EXT_BY_MIME: Record<string, string> = {
  'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif', 'image/avif': 'avif', 'image/heic': 'heic', 'image/svg+xml': 'svg',
  'application/pdf': 'pdf', 'video/mp4': 'mp4', 'video/webm': 'webm', 'video/quicktime': 'mov',
  'audio/mpeg': 'mp3', 'audio/mp4': 'm4a', 'audio/webm': 'weba', 'audio/ogg': 'ogg', 'audio/wav': 'wav',
  'font/ttf': 'ttf', 'font/otf': 'otf', 'font/woff': 'woff', 'font/woff2': 'woff2', 'application/zip': 'zip', 'text/plain': 'txt', 'text/csv': 'csv',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document': 'docx',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet': 'xlsx',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation': 'pptx',
};
/** Lo que admite el bucket `negocio` (la misma lista que su configuración). */
export const ALLOWED = Object.keys(EXT_BY_MIME);
const MIME_BY_EXT: Record<string, string> = Object.fromEntries(Object.entries(EXT_BY_MIME).map(([m, e]) => [e, m]));
Object.assign(MIME_BY_EXT, { jpeg: 'image/jpeg', jpg: 'image/jpeg', webm: 'video/webm', heif: 'image/heic' });

/** La carpeta de cada tipo, como `FOLDER` del teléfono. */
const FOLDER: Record<string, string> = { receipt: 'receipts', photo: 'photos', logo: 'logos', brand_asset: 'brand', page_asset: 'pages', portal_asset: 'portal', attachment: 'attachments', doc_pdf: 'docs' };

export const IMAGES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif', 'image/avif', 'image/svg+xml', 'image/heic'];
export const VIDEOS = ['video/mp4', 'video/webm', 'video/quicktime'];

export const mimeForName = (name: string) => MIME_BY_EXT[(name.split('.').pop() ?? '').toLowerCase()] ?? 'application/octet-stream';
export const extForMime = (mime: string) => EXT_BY_MIME[mime] ?? 'bin';

let seq = 0;
export const fileId = () => `mfl_${Date.now().toString(16)}_${(seq++ + Math.floor(Math.random() * 4096)).toString(16)}`;

/** `{carpeta}/{año}/{mes}/{id}.{ext}`, como `objectPath` del teléfono y `NewFile` del escritorio. */
export function objectPath(kind: string, id: string, ext: string, date = new Date()): string {
  const y = String(date.getUTCFullYear()).padStart(4, '0');
  const m = String(date.getUTCMonth() + 1).padStart(2, '0');
  return `${FOLDER[kind] ?? 'other'}/${y}/${m}/${id}.${ext}`;
}

export const storageUri = (path: string) => `storage://${BUCKET}/${path}`;
export const pathOfUri = (uri: unknown) => (typeof uri === 'string' && uri.startsWith(`storage://${BUCKET}/`) ? uri.slice(`storage://${BUCKET}/`.length) : '');

/** Un nombre de archivo limpio (sin rutas ni caracteres raros), con su extensión. */
export function cleanName(name: unknown, mime: string): string {
  const base = String(name ?? '').split(/[\\/]/).pop()!.replace(/[\u0000-\u001f<>:"|?*]+/g, '').trim().slice(0, 120);
  if (!base) return `archivo.${extForMime(mime)}`;
  return /\.[A-Za-z0-9]{2,5}$/.test(base) ? base : `${base}.${extForMime(mime)}`;
}

// ── Traer el archivo ──

/** Un enlace de Google Drive o de Dropbox compartido, cambiado por el que baja el archivo. */
export function directLink(raw: string): string {
  const u = new URL(raw);
  if (u.hostname === 'drive.google.com' || u.hostname === 'docs.google.com') {
    const id = /\/d\/([A-Za-z0-9_-]{10,})/.exec(u.pathname)?.[1] ?? u.searchParams.get('id');
    if (id) return `https://drive.usercontent.google.com/download?id=${id}&export=download&confirm=t`;
  }
  if (/(^|\.)dropbox\.com$/.test(u.hostname)) {
    u.searchParams.set('dl', '1');
    return u.toString();
  }
  return raw;
}

/** Sin entrar en la red interna: nada de `localhost`, direcciones privadas ni nombres internos. */
export function publicHost(u: URL): boolean {
  const h = u.hostname.toLowerCase().replace(/^\[|\]$/g, '');
  if (!h || h === 'localhost' || h.endsWith('.localhost') || h.endsWith('.local') || h.endsWith('.internal') || !h.includes('.') && !h.includes(':')) return false;
  const v4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(h);
  if (v4) {
    const [a, b] = [Number(v4[1]), Number(v4[2])];
    if (a === 0 || a === 10 || a === 127 || a >= 224 || (a === 169 && b === 254) || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 100 && b >= 64 && b <= 127)) return false;
  }
  if (h.includes(':') && (h === '::' || h === '::1' || /^f[cd]/.test(h) || /^fe[89ab]/.test(h) || h.startsWith('::ffff:'))) return false;
  return true;
}

function nameFromHeaders(res: Response, url: URL): string {
  const cd = res.headers.get('content-disposition') ?? '';
  const star = /filename\*=(?:UTF-8'')?([^;]+)/i.exec(cd)?.[1];
  const plain = /filename="?([^";]+)"?/i.exec(cd)?.[1];
  const raw = star ? decodeURIComponent(star.trim()) : plain ?? decodeURIComponent(url.pathname.split('/').pop() ?? '');
  return raw.trim();
}

/** Baja un archivo de una dirección https pública, con su nombre y su tipo. */
export async function fromLink(raw: unknown, fetcher: typeof fetch = fetch): Promise<{ bytes: Uint8Array<ArrayBuffer>; mime: string; name: string }> {
  let url: URL;
  try {
    url = new URL(directLink(String(raw ?? '').trim()));
  } catch {
    throw new FileFail('Ese enlace no es una dirección válida.');
  }
  let res: Response | undefined;
  for (let hop = 0; hop < 6; hop++) {
    if (url.protocol !== 'https:' || !publicHost(url)) throw new FileFail('El enlace tiene que ser una dirección https pública.');
    try {
      res = await fetcher(url.toString(), { redirect: 'manual', signal: AbortSignal.timeout(60_000), headers: { 'user-agent': 'Schwarck-Negocio/1.0' } });
    } catch {
      throw new FileFail('No se pudo bajar el archivo de ese enlace.');
    }
    const next = res.status >= 300 && res.status < 400 ? res.headers.get('location') : null;
    if (!next) break;
    url = new URL(next, url);
    res = undefined;
  }
  if (!res) throw new FileFail('El enlace da demasiadas vueltas.');
  if (!res.ok) throw new FileFail(`El enlace respondió ${res.status}: compártelo como «cualquiera con el enlace».`);
  const declared = Number(res.headers.get('content-length') ?? 0);
  if (declared > MAX_BYTES) throw new FileFail('El archivo pasa de 50 MB.');
  const name = nameFromHeaders(res, url);
  let mime = (res.headers.get('content-type') ?? '').split(';')[0].trim().toLowerCase();
  if (mime === 'text/html') throw new FileFail('El enlace lleva a una página, no al archivo. Si es de Drive, compártelo como «cualquiera con el enlace».');
  if (!mime || mime === 'application/octet-stream' || mime === 'binary/octet-stream') mime = mimeForName(name);
  if (mime === 'image/jpg') mime = 'image/jpeg';
  const reader = res.body?.getReader();
  if (!reader) throw new FileFail('El enlace no trajo ningún archivo.');
  const parts: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_BYTES) {
      await reader.cancel().catch(() => undefined);
      throw new FileFail('El archivo pasa de 50 MB.');
    }
    parts.push(value);
  }
  if (!size) throw new FileFail('El archivo del enlace está vacío.');
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const p of parts) {
    bytes.set(p, at);
    at += p.length;
  }
  return { bytes, mime, name };
}

/** El archivo que llega en base64 (con o sin `data:…;base64,` delante). */
export function fromBase64(content: unknown, name: unknown): { bytes: Uint8Array<ArrayBuffer>; mime: string; name: string } {
  const text = String(content ?? '').trim();
  const m = /^data:([\w.+/-]+);base64,(.*)$/s.exec(text);
  const b64 = (m ? m[2] : text).replace(/\s+/g, '');
  if (!b64 || !/^[A-Za-z0-9+/_-]+={0,2}$/.test(b64)) throw new FileFail('El contenido no es base64.');
  if (b64.length * 0.75 > MAX_INLINE_BYTES) throw new FileFail('Por aquí solo caben archivos de hasta 8 MB: usa un enlace o pedir_subida.');
  const raw = atob(b64.replaceAll('-', '+').replaceAll('_', '/'));
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  const n = String(name ?? '').trim();
  const mime = m ? m[1].toLowerCase() : mimeForName(n);
  return { bytes, mime, name: n };
}

export async function sha256(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

// ── Firmar las subidas en dos pasos ──

const b64url = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
const fromB64url = (s: string) => Uint8Array.from(atob(s.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));

async function hmac(secret: string, text: string): Promise<string> {
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return b64url(new Uint8Array(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(text))));
}

/** Un vale de subida: qué ficha, qué ruta y de qué conexión, firmado con la llave del servidor. */
export async function sealTicket(secret: string, data: Row): Promise<string> {
  const body = b64url(new TextEncoder().encode(JSON.stringify(data)));
  return `${body}.${await hmac(secret, body)}`;
}

export async function openTicket(secret: string, ticket: unknown): Promise<Row> {
  const [body, sig] = String(ticket ?? '').split('.');
  if (!body || !sig || (await hmac(secret, body)) !== sig) throw new FileFail('Ese vale de subida no vale.');
  const data = JSON.parse(new TextDecoder().decode(fromB64url(body)));
  if (Number(data.exp) < Date.now()) throw new FileFail('El vale de subida caducó: pide otro con pedir_subida.');
  return data;
}
