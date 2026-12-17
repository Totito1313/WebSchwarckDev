// Archivos del bucket privado del portal (logos, portadas): la base guarda la ruta
// y se muestran con una URL firmada, como hace el panel (createSignedUrl, 1 h).

import * as DocumentPicker from "expo-document-picker";
import * as ImagePicker from "expo-image-picker";
import { useEffect, useState } from "react";

import { BUCKET, SUPABASE_KEY, SUPABASE_URL, friendlyError, supabase } from "./supabase";

export const MAX_PORTAL_FILE_BYTES = 50 * 1024 * 1024;

export interface PickedPortalFile {
  uri: string;
  name: string;
  mime: string;
  size?: number;
  kind: "video" | "image" | "doc" | "file";
}

export function safePortalFileName(name?: string | null): string {
  return (
    String(name || "archivo")
      .normalize("NFKD")
      .replace(/[^\w.-]+/g, "-")
      .replace(/-+/g, "-")
      .slice(-80) || "archivo"
  );
}

/**
 * Los tipos que admite el bucket `portal`: la misma lista que
 * `supabase/migrations/20261204180000_portal_security_hardening.sql` y que el escritorio
 * (`PORTAL_MIME_TYPES`). Quedan fuera las páginas web, los SVG y los instaladores.
 */
export const PORTAL_MIME_TYPES: ReadonlySet<string> = new Set([
  "image/jpeg",
  "image/png",
  "image/webp",
  "image/gif",
  "image/heic",
  "image/heif",
  "image/avif",
  "application/pdf",
  "video/mp4",
  "video/quicktime",
  "video/webm",
  "audio/mpeg",
  "audio/mp4",
  "audio/ogg",
  "audio/webm",
  "audio/wav",
  "audio/aac",
  "application/msword",
  "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  "application/vnd.ms-excel",
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  "application/vnd.ms-powerpoint",
  "application/vnd.openxmlformats-officedocument.presentationml.presentation",
  "text/plain",
  "text/csv",
  "application/zip",
]);

const MIME_BY_EXT: Record<string, string> = {
  pdf: "application/pdf",
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  gif: "image/gif",
  heic: "image/heic",
  heif: "image/heif",
  avif: "image/avif",
  mp4: "video/mp4",
  mov: "video/quicktime",
  webm: "video/webm",
  mp3: "audio/mpeg",
  m4a: "audio/mp4",
  ogg: "audio/ogg",
  wav: "audio/wav",
  aac: "audio/aac",
  doc: "application/msword",
  docx: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  xls: "application/vnd.ms-excel",
  xlsx: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  ppt: "application/vnd.ms-powerpoint",
  pptx: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
  txt: "text/plain",
  csv: "text/csv",
  zip: "application/zip",
};

/** El tipo de un archivo: el que da el teléfono o, si no lo sabe, el de su extensión. */
export function portalMime(mime?: string | null, name?: string | null): string {
  const given = String(mime || "").toLowerCase().split(";")[0].trim();
  if (given && given !== "application/octet-stream") return given === "image/jpg" ? "image/jpeg" : given;
  const ext = String(name || "").toLowerCase().split(".").pop() || "";
  return MIME_BY_EXT[ext] || "application/octet-stream";
}

/** Por qué no se puede subir ese tipo al portal y qué hacer en su lugar, o null si se puede. */
export function portalTypeProblem(mime: string): string | null {
  if (PORTAL_MIME_TYPES.has(mime)) return null;
  if (mime === "image/svg+xml") {
    return "El portal no admite SVG, porque puede llevar código dentro. Mándalo en PNG o en PDF.";
  }
  return "El portal no admite ese tipo de archivo. Mándalo en PDF, imagen, vídeo, audio u Office, o comprímelo en un ZIP.";
}

export function inferPortalFileKind(
  mime?: string | null,
  name?: string | null,
): "video" | "image" | "doc" | "file" {
  const m = String(mime || "").toLowerCase();
  const n = String(name || "").toLowerCase();
  if (m.startsWith("video/") || /\.(mp4|mov|m4v|webm|mkv|avi)$/.test(n)) return "video";
  if (m.startsWith("image/") || /\.(png|jpe?g|webp|gif|heic|svg)$/.test(n)) return "image";
  if (m === "application/pdf" || /\.(pdf|docx?|xlsx?|pptx?|txt|csv)$/.test(n)) return "doc";
  return "file";
}

export function formatFileSize(bytes?: number | null): string {
  const b = Number(bytes) || 0;
  if (b <= 0) return "";
  if (b >= 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1).replace(".", ",")} MB`;
  if (b >= 1024) return `${Math.round(b / 1024)} KB`;
  return `${b} B`;
}

/** Elegir foto, vídeo o documento del teléfono (hasta 50 MB). Devuelve null si se cancela. */
export async function pickPortalMedia(
  mode: "gallery" | "camera" | "document",
): Promise<PickedPortalFile | null> {
  if (mode === "document") {
    const res = await DocumentPicker.getDocumentAsync({
      type: "*/*",
      copyToCacheDirectory: true,
      multiple: false,
    });
    if (res.canceled || !res.assets?.length) return null;
    const a = res.assets[0];
    if (a.size && a.size > MAX_PORTAL_FILE_BYTES) {
      throw new Error("El archivo pasa de 50 MB. Compártelo mejor con un enlace de Drive.");
    }
    const name = a.name || `archivo-${Date.now()}`;
    const mime = portalMime(a.mimeType, name);
    const problem = portalTypeProblem(mime);
    if (problem) throw new Error(problem);
    return {
      uri: a.uri,
      name,
      mime,
      size: a.size ?? undefined,
      kind: inferPortalFileKind(mime, name),
    };
  }

  if (mode === "camera") {
    const perm = await ImagePicker.requestCameraPermissionsAsync();
    if (!perm.granted) {
      throw new Error("Sin permiso para la cámara: actívalo en los ajustes del teléfono.");
    }
  }

  const options: ImagePicker.ImagePickerOptions = {
    mediaTypes: ["images", "videos"],
    quality: 0.9,
    allowsEditing: false,
    videoMaxDuration: 300,
  };
  const res =
    mode === "camera"
      ? await ImagePicker.launchCameraAsync(options)
      : await ImagePicker.launchImageLibraryAsync(options);
  if (res.canceled || !res.assets?.length) return null;
  return fromGallery(res.assets[0]);
}

/** Varias fotos y vídeos de la galería a la vez, en el orden en que se eligieron. */
export async function pickPortalMany(limit: number): Promise<PickedPortalFile[]> {
  const res = await ImagePicker.launchImageLibraryAsync({
    mediaTypes: ["images", "videos"],
    quality: 0.9,
    allowsMultipleSelection: true,
    orderedSelection: true,
    selectionLimit: limit,
  });
  return res.canceled ? [] : (res.assets ?? []).slice(0, limit).map(fromGallery);
}

/** Lo que da la galería, ya con su nombre y su tipo, o el motivo por el que no vale. */
function fromGallery(a: ImagePicker.ImagePickerAsset): PickedPortalFile {
  if (a.fileSize && a.fileSize > MAX_PORTAL_FILE_BYTES) {
    throw new Error("El archivo pasa de 50 MB. Compártelo mejor con un enlace de Drive.");
  }
  const isVid = a.type === "video" || String(a.mimeType || "").startsWith("video/");
  const name = a.fileName || `${isVid ? "video" : "foto"}-${Date.now()}.${isVid ? "mp4" : "jpg"}`;
  const mime = portalMime(a.mimeType || (isVid ? "video/mp4" : "image/jpeg"), name);
  const problem = portalTypeProblem(mime);
  if (problem) throw new Error(problem);
  return { uri: a.uri, name, mime, size: a.fileSize ?? undefined, kind: inferPortalFileKind(mime, name) };
}

/** Sube un archivo al bucket privado del portal vía FormData nativo con progreso real. */
export async function uploadPortalFile(params: {
  clientId: string;
  userId: string;
  folder: "entregas" | "recursos" | "chat" | "contenido";
  file: PickedPortalFile;
  onProgress?: (ratio: number) => void;
}): Promise<string> {
  const { clientId, userId, folder, file, onProgress } = params;
  if (file.size && file.size > MAX_PORTAL_FILE_BYTES) {
    throw new Error("El archivo pasa de 50 MB.");
  }
  const mime = portalMime(file.mime, file.name);
  const problem = portalTypeProblem(mime);
  if (problem) throw new Error(problem);
  const { data: ses } = await supabase.auth.getSession();
  const token = ses.session?.access_token;
  if (!token) throw new Error("Inicia sesión para subir archivos.");
  const rand = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
  const path = `${clientId}/${folder}/${userId}/${rand}-${safePortalFileName(file.name)}`;
  const encoded = path.split("/").map(encodeURIComponent).join("/");

  const form = new FormData();
  form.append("cacheControl", "3600");
  form.append("", {
    uri: file.uri,
    name: file.name,
    type: mime,
  } as unknown as Blob);

  await new Promise<void>((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", `${SUPABASE_URL}/storage/v1/object/${BUCKET}/${encoded}`);
    xhr.setRequestHeader("apikey", SUPABASE_KEY);
    xhr.setRequestHeader("authorization", `Bearer ${token}`);
    xhr.setRequestHeader("x-upsert", "false");
    xhr.upload.onprogress = (e) => {
      if (e.lengthComputable && e.total > 0) {
        onProgress?.(Math.min(1, e.loaded / e.total));
      }
    };
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) {
        onProgress?.(1);
        resolve();
        return;
      }
      let msg = `No se pudo subir (${xhr.status}).`;
      try {
        const parsed = JSON.parse(xhr.responseText) as { message?: string; error?: string };
        msg = parsed.message || parsed.error || msg;
      } catch {
        // sin JSON
      }
      reject(new Error(friendlyError(msg)));
    };
    xhr.onerror = () => reject(new Error("Sin conexión: no se pudo subir el archivo."));
    xhr.send(form);
  });

  return path;
}

const TTL_S = 3600;
/** Se renueva un poco antes de que caduque. */
const MARGIN_MS = 5 * 60 * 1000;

const cache = new Map<string, { url: string; until: number }>();
const pending = new Map<string, Promise<string | null>>();

/** Solo URLs remotas http(s): nunca confiar en file: o data: guardados en la base. */
const isRemoteHttp = (v: string): boolean => /^https?:\/\//i.test(v);

/** La excepción: las fotos que esta persona acaba de elegir en la demo, que no se suben. */
const ownPicks = new Set<string>();
export function keepLocalPick(uri: string): string {
  ownPicks.add(uri);
  return uri;
}
const isReady = (v: string): boolean => isRemoteHttp(v) || ownPicks.has(v);

/** Comprueba que una ruta relativa del bucket no contenga traversal ni esquemas inyectados. */
export function isSafeStoragePath(v: string): boolean {
  if (!v || v.includes("..") || v.includes(":")) return false;
  return /^[a-zA-Z0-9._/-]+$/.test(v);
}

/** Limpia URLs firmadas en memoria al cerrar sesión. */
export function clearPortalMediaCache(): void {
  cache.clear();
  pending.clear();
}

function cached(path: string): string | null {
  const hit = cache.get(path);
  return hit && hit.until > Date.now() ? hit.url : null;
}

/** URL lista para <Image> de una ruta del bucket (o la misma si ya es http/https). */
export async function signedUrl(path?: string | null): Promise<string | null> {
  const p = String(path || "").trim();
  if (!p) return null;
  if (isReady(p)) return p;
  if (!isSafeStoragePath(p)) return null;
  const hit = cached(p);
  if (hit) return hit;
  const running = pending.get(p);
  if (running) return running;
  const job = (async () => {
    try {
      const { data, error } = await supabase.storage.from(BUCKET).createSignedUrl(p, TTL_S);
      if (error || !data?.signedUrl) return null;
      cache.set(p, { url: data.signedUrl, until: Date.now() + TTL_S * 1000 - MARGIN_MS });
      return data.signedUrl;
    } catch {
      return null;
    } finally {
      pending.delete(p);
    }
  })();
  pending.set(p, job);
  return job;
}

/** Hook: la URL firmada de una ruta del bucket; null mientras llega o si no hay. */
export function useStorageUrl(path?: string | null): string | null {
  const p = String(path || "").trim();
  const validPath = Boolean(p) && (isReady(p) || isSafeStoragePath(p));
  const now = !validPath ? null : isReady(p) ? p : cached(p);
  const [state, setState] = useState<{ path: string; url: string | null }>({ path: p, url: now });

  useEffect(() => {
    if (!validPath || isReady(p) || cached(p)) return;
    let alive = true;
    void signedUrl(p).then((url) => {
      if (alive) setState({ path: p, url });
    });
    return () => {
      alive = false;
    };
  }, [p, validPath]);

  if (now) return now;
  return state.path === p ? state.url : null;
}
