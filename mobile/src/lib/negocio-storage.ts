// Archivos de Negocio en Supabase Storage, igual que el escritorio
// (`desktop/crates/schwarck-core/src/storage.rs`): tres buckets privados y un índice, `crm_files`.
// La fila que usa un archivo (un gasto, una marca, un servicio) guarda su referencia
// `{ id, bucket, path, type, name, size }`, nunca un enlace firmado: los enlaces caducan y se piden
// al abrirlo. Los campos que guardan un texto (la foto de un servicio, una imagen de página) llevan
// `storage://{bucket}/{path}` y se firman al mostrarlos.

import { SUPABASE_KEY, SUPABASE_URL, supabase } from "./supabase";

export const BUCKET_FILES = "negocio";
export const BUCKET_EXPORTS = "negocio-exports";
export const BUCKET_BACKUPS = "negocio-backups";
/** El límite de los tres buckets (50 MB). */
export const MAX_STORAGE_BYTES = 52_428_800;
/** Cuánto vale un enlace firmado (una hora). */
export const SIGNED_URL_SECS = 3600;
export const STORAGE_SCHEME = "storage://";

/** La referencia que guarda la fila dueña del archivo. */
export interface NgFileRef {
  id: string;
  bucket: string;
  path: string;
  type: string;
  name: string;
  size: number;
}

/** Una fila de `crm_files`. */
export interface NgFileRow {
  id: string;
  bucket: string;
  path: string;
  name: string;
  mime: string;
  size_bytes: number;
  kind: string;
  owner_table: string | null;
  owner_id: string | null;
  space_id: string | null;
  meta: Record<string, unknown> | null;
  created_at: string;
  deleted_at: string | null;
}

/** El tipo de archivo de cada fila (la lista de la migración). */
export type NgFileKind =
  | "receipt"
  | "photo"
  | "logo"
  | "brand_asset"
  | "page_asset"
  | "portal_asset"
  | "attachment"
  | "doc_pdf"
  | "export"
  | "backup"
  | "other";

let seq = 0;
/** Un id como los del escritorio (`gen_crm_id`): `m{prefijo}_{ms en hex}_{secuencia}`. */
export function genCrmId(prefix: string): string {
  seq += 1;
  return `m${prefix}_${Date.now().toString(16)}_${(seq + Math.floor(Math.random() * 4096)).toString(16)}`;
}

const EXT_BY_MIME: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/webp": "webp",
  "image/gif": "gif",
  "image/avif": "avif",
  "image/heic": "heic",
  "image/svg+xml": "svg",
  "application/pdf": "pdf",
  "video/mp4": "mp4",
  "video/webm": "webm",
  "video/quicktime": "mov",
  "audio/mpeg": "mp3",
  "audio/mp4": "m4a",
  "text/plain": "txt",
  "text/csv": "csv",
  "application/json": "json",
  "application/zip": "zip",
};

export const extForMime = (mime: string): string => EXT_BY_MIME[mime] || "bin";

/** El tipo por la extensión del nombre (cuando el selector no lo da). */
export function mimeForName(name: string): string {
  const ext = (name.split(".").pop() || "").toLowerCase();
  const hit = Object.entries(EXT_BY_MIME).find(([, e]) => e === ext || (ext === "jpeg" && e === "jpg"));
  return hit ? hit[0] : "application/octet-stream";
}

/** Si el bucket acepta ese tipo (la misma lista que la migración y el escritorio). */
export function bucketAccepts(bucket: string, mime: string): boolean {
  if (bucket === BUCKET_FILES) return !["application/json", "application/gzip", "application/octet-stream"].includes(mime);
  if (bucket === BUCKET_EXPORTS) {
    return ["application/pdf", "text/csv", "application/json", "application/zip", "image/png"].includes(mime);
  }
  if (bucket === BUCKET_BACKUPS) return ["application/json", "application/gzip", "application/zip", "application/octet-stream"].includes(mime);
  return false;
}

const FOLDER: Record<string, string> = {
  receipt: "receipts",
  photo: "photos",
  logo: "logos",
  brand_asset: "brand",
  page_asset: "pages",
  portal_asset: "portal",
  attachment: "attachments",
  doc_pdf: "docs",
  export: "exports",
  backup: "backups",
};

/** `{carpeta}/{año}/{mes}/{id}.{ext}`, como `object_path` del escritorio. */
export function objectPath(kind: string, id: string, ext: string, date = new Date()): string {
  const y = String(date.getFullYear()).padStart(4, "0");
  const m = String(date.getMonth() + 1).padStart(2, "0");
  return `${FOLDER[kind] || "other"}/${y}/${m}/${id}.${ext}`;
}

/** `storage://bucket/path` de una referencia. */
export const storageUri = (r: Pick<NgFileRef, "bucket" | "path">): string => `${STORAGE_SCHEME}${r.bucket}/${r.path}`;

/** `{ bucket, path }` de un `storage://…`, o nada. */
export function parseStorageUri(s?: string | null): { bucket: string; path: string } | null {
  if (!s || !s.startsWith(STORAGE_SCHEME)) return null;
  const rest = s.slice(STORAGE_SCHEME.length);
  const i = rest.indexOf("/");
  if (i <= 0 || i === rest.length - 1) return null;
  const bucket = rest.slice(0, i);
  const path = rest.slice(i + 1);
  return isSafePath(path) ? { bucket, path } : null;
}

/** Una referencia de Storage (no las del panel viejo, que solo traen `id`). */
export function asFileRef(v: unknown): NgFileRef | null {
  if (!v || typeof v !== "object") return null;
  const r = v as Record<string, unknown>;
  const id = String(r.id || "");
  const bucket = String(r.bucket || "");
  const path = String(r.path || "");
  if (!id || !bucket || !path || !isSafePath(path)) return null;
  return { id, bucket, path, type: String(r.type || r.mime || ""), name: String(r.name || ""), size: Number(r.size || r.size_bytes) || 0 };
}

const isSafePath = (p: string): boolean => Boolean(p) && !p.includes("..") && /^[a-zA-Z0-9._/-]+$/.test(p);

/* ── Enlaces firmados ── */

const signed = new Map<string, { url: string; until: number }>();

/** Un enlace firmado de una hora (se reutiliza hasta cinco minutos antes de caducar). */
export async function signStorage(bucket: string, path: string): Promise<string | null> {
  const key = `${bucket}/${path}`;
  const hit = signed.get(key);
  if (hit && hit.until > Date.now()) return hit.url;
  const { data, error } = await supabase.storage.from(bucket).createSignedUrl(path, SIGNED_URL_SECS);
  if (error || !data?.signedUrl) return null;
  signed.set(key, { url: data.signedUrl, until: Date.now() + (SIGNED_URL_SECS - 300) * 1000 });
  return data.signedUrl;
}

export function clearSignedStorage(): void {
  signed.clear();
}

/* ── Subir y quitar ── */

export interface NewNgFile {
  kind: NgFileKind;
  /** Vacío: `negocio`. */
  bucket?: string;
  name: string;
  mime: string;
  /** Un archivo del teléfono (`file://`, `content://`) o el texto a guardar. */
  uri?: string;
  text?: string;
  size?: number;
  ownerTable?: string;
  ownerId?: string;
  spaceId?: string;
  meta?: Record<string, unknown>;
  /** Ruta fija (las copias); vacía: `{carpeta}/{año}/{mes}/{id}.{ext}`. */
  path?: string;
}

async function accessToken(): Promise<string> {
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) throw new Error("Inicia sesión para subir archivos.");
  return token;
}

/** Sube un archivo del teléfono con FormData (no lo carga entero en memoria). */
function uploadUri(bucket: string, path: string, uri: string, name: string, mime: string, token: string): Promise<void> {
  const encoded = path.split("/").map(encodeURIComponent).join("/");
  const form = new FormData();
  form.append("cacheControl", "3600");
  form.append("", { uri, name, type: mime } as unknown as Blob);
  return new Promise<void>((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", `${SUPABASE_URL}/storage/v1/object/${bucket}/${encoded}`);
    xhr.setRequestHeader("apikey", SUPABASE_KEY);
    xhr.setRequestHeader("authorization", `Bearer ${token}`);
    xhr.setRequestHeader("x-upsert", "true");
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) return resolve();
      let msg = `No se pudo subir (${xhr.status}).`;
      try {
        const parsed = JSON.parse(xhr.responseText) as { message?: string; error?: string };
        msg = parsed.message || parsed.error || msg;
      } catch {
        // sin JSON
      }
      reject(new Error(msg));
    };
    xhr.onerror = () => reject(new Error("Sin conexión: no se pudo subir el archivo."));
    xhr.send(form);
  });
}

/**
 * Sube un archivo a Storage y registra su fila en `crm_files` (así el escritorio y la web lo ven
 * en Archivos). Devuelve la referencia para guardarla en la fila que lo usa.
 */
export async function uploadNgFile(f: NewNgFile): Promise<NgFileRef> {
  const bucket = f.bucket || BUCKET_FILES;
  const mime = f.mime || mimeForName(f.name);
  if (!bucketAccepts(bucket, mime)) throw new Error("Ese tipo de archivo no se puede guardar aquí.");
  if ((f.size || 0) > MAX_STORAGE_BYTES) throw new Error("El archivo pasa de 50 MB.");
  const id = genCrmId("fl");
  const path = f.path || objectPath(f.kind, id, extForMime(mime));
  const name = (f.name || "").trim() || path.split("/").pop() || "archivo";
  let size = f.size || 0;
  if (f.text != null) {
    size = new TextEncoder().encode(f.text).length;
    if (size > MAX_STORAGE_BYTES) throw new Error("El archivo pasa de 50 MB.");
    const { error } = await supabase.storage.from(bucket).upload(path, f.text, { contentType: mime, upsert: true });
    if (error) throw new Error(error.message || "No se pudo subir el archivo.");
  } else if (f.uri) {
    await uploadUri(bucket, path, f.uri, name, mime, await accessToken());
  } else {
    throw new Error("El archivo está vacío.");
  }
  const ref: NgFileRef = { id, bucket, path, type: mime, name, size };
  const { error } = await supabase.from("crm_files").upsert({
    id,
    bucket,
    path,
    name,
    mime,
    size_bytes: size,
    kind: f.kind,
    owner_table: f.ownerTable ?? null,
    owner_id: f.ownerId ?? null,
    space_id: f.spaceId ?? null,
    meta: f.meta ?? {},
  });
  if (error) {
    // Sin su fila nadie más lo vería: se quita para no dejar huérfanos.
    void supabase.storage.from(bucket).remove([path]).then(
      () => undefined,
      () => undefined,
    );
    throw new Error(error.message || "No se pudo registrar el archivo.");
  }
  return ref;
}

/** Quita un archivo: lo borra de Storage y marca su fila como borrada. */
export async function forgetNgFile(ref: Pick<NgFileRef, "id" | "bucket" | "path">): Promise<void> {
  await supabase.storage.from(ref.bucket).remove([ref.path]);
  await supabase.from("crm_files").update({ deleted_at: new Date().toISOString() }).eq("id", ref.id);
  signed.delete(`${ref.bucket}/${ref.path}`);
}

/** Los archivos que no están borrados, el más nuevo primero. */
export async function listNgFiles(limit = 500): Promise<NgFileRow[]> {
  const { data, error } = await supabase
    .from("crm_files")
    .select("id,bucket,path,name,mime,size_bytes,kind,owner_table,owner_id,space_id,meta,created_at,deleted_at")
    .is("deleted_at", null)
    .order("created_at", { ascending: false })
    .limit(limit);
  if (error) throw new Error(error.message || "No se pudieron leer los archivos.");
  return (data || []) as NgFileRow[];
}

/** «12 KB», «1,4 MB» (como `size_text` del escritorio). */
export function sizeText(bytes: number): string {
  if (bytes > 1_000_000) return `${(bytes / 1_000_000).toFixed(1).replace(".", ",")} MB`;
  return `${Math.max(1, Math.round(bytes / 1000))} KB`;
}
