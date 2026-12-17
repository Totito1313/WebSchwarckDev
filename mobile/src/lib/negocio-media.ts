// Fotos para Negocio: elegirlas de la cámara o la galería, reducirlas antes de
// subir (como `shrink` de negocio-gastos.js: lado mayor de 1800 px) y mostrar
// las que guarda el panel, que solo se sirven con la sesión iniciada.

import * as ImagePicker from "expo-image-picker";
import { ImageManipulator, SaveFormat } from "expo-image-manipulator";
import { useEffect, useState } from "react";
import { Alert } from "react-native";

import { NEGOCIO_ORIGIN } from "./negocio-config";
import { parseStorageUri, signStorage, storageUri } from "./negocio-storage";

export const MAX_FILE_BYTES = 3_000_000;
const MAX_SIDE = 1800;

export interface PickedPhoto {
  uri: string;
  type: "image/jpeg";
  name: string;
  width: number;
  height: number;
  /** Solo si se pidió (para subirla a Supabase desde el teléfono). */
  base64?: string;
}

/** Ruta de un archivo de Negocio, igual que fileUrl() en la web. */
export const fileUrl = (id: string): string => `/api/admin/crm/files/${id}`;

/**
 * Dónde se ve un archivo subido: la copia del teléfono (demo), `storage://…` si está en Supabase
 * (como lo guarda el escritorio) o la ruta del panel viejo (solo `id`).
 */
export function fileUrlOf(f: { id: string; bucket?: string; path?: string; localUri?: string }): string {
  if (f.localUri) return f.localUri;
  if (f.bucket && f.path) return storageUri({ bucket: f.bucket, path: f.path });
  return fileUrl(f.id);
}

/** Un `storage://…` firmado (una hora); lo demás, tal cual. */
export async function resolveUrl(url: string): Promise<string | null> {
  const st = parseStorageUri(url);
  if (st) return signStorage(st.bucket, st.path);
  return /^https?:\/\//i.test(url) ? url : `${NEGOCIO_ORIGIN}${url}`;
}

export const isLocalUri = (uri?: string | null): boolean =>
  Boolean(uri && /^(file|content|data|ph|asset):/i.test(uri));

/** Pregunta de dónde sacar la foto. */
export function chooseSource(title = "Añadir foto"): Promise<"camera" | "library" | null> {
  return new Promise((resolve) => {
    Alert.alert(
      title,
      undefined,
      [
        { text: "Tomar foto", onPress: () => resolve("camera") },
        { text: "Elegir de la galería", onPress: () => resolve("library") },
        { text: "Cancelar", style: "cancel", onPress: () => resolve(null) },
      ],
      { cancelable: true, onDismiss: () => resolve(null) },
    );
  });
}

/** Saca una foto y la deja lista para subir (JPEG reducido). Devuelve null si se cancela. */
export async function pickPhoto(
  source: "camera" | "library",
  opts: { base64?: boolean } = {}
): Promise<PickedPhoto | null> {
  if (source === "camera") {
    const perm = await ImagePicker.requestCameraPermissionsAsync();
    if (!perm.granted) {
      throw new Error("Sin permiso para la cámara: actívalo en los ajustes del teléfono.");
    }
  }
  const options: ImagePicker.ImagePickerOptions = {
    mediaTypes: ["images"],
    quality: 1,
    allowsEditing: false,
    exif: false,
  };
  const result =
    source === "camera" ? await ImagePicker.launchCameraAsync(options) : await ImagePicker.launchImageLibraryAsync(options);
  if (result.canceled || !result.assets?.length) return null;
  return preparePhoto(result.assets[0], opts);
}

/** Reduce la foto (lado mayor de 1800 px) y la guarda como JPEG listo para subir. */
export async function preparePhoto(
  asset: ImagePicker.ImagePickerAsset,
  opts: { base64?: boolean } = {}
): Promise<PickedPhoto> {
  const w = asset.width || MAX_SIDE;
  const h = asset.height || MAX_SIDE;
  const scale = Math.min(1, MAX_SIDE / Math.max(w, h));
  const ctx = ImageManipulator.manipulate(asset.uri);
  if (scale < 1) {
    if (w >= h) ctx.resize({ width: Math.round(w * scale) });
    else ctx.resize({ height: Math.round(h * scale) });
  }
  const ref = await ctx.renderAsync();
  const saved = await ref.saveAsync({
    compress: 0.78,
    format: SaveFormat.JPEG,
    base64: Boolean(opts.base64),
  });
  return {
    uri: saved.uri,
    type: "image/jpeg",
    name: asset.fileName || `foto-${Date.now()}.jpg`,
    width: saved.width,
    height: saved.height,
    base64: saved.base64 || undefined,
  };
}

/**
 * Si Android cerró la app mientras la cámara estaba abierta (poca memoria, o un
 * permiso «solo esta vez» que caducó), la foto no se pierde: se recoge al volver.
 */
export async function recoverPendingPhoto(): Promise<PickedPhoto | null> {
  try {
    const result = await ImagePicker.getPendingResultAsync();
    if (!result || !("assets" in result) || result.canceled || !result.assets?.length) return null;
    return await preparePhoto(result.assets[0]);
  } catch {
    return null;
  }
}

// ── Mostrar archivos del panel ──
// Se piden con la sesión (la cookie del panel) y se guardan unos pocos en memoria.

const cache = new Map<string, string>();
const CACHE_MAX = 40;
const PANEL_ORIGIN = new URL(NEGOCIO_ORIGIN).origin;

/** Solo manda la cookie de sesión del panel a peticiones del mismo origen (schwarckdev.com). */
function isSamePanelOrigin(abs: string): boolean {
  try {
    return new URL(abs).origin === PANEL_ORIGIN;
  } catch {
    return false;
  }
}

/** Vacía la caché en memoria de recibos y archivos del panel al desconectar. */
export function clearPanelImageCache(): void {
  cache.clear();
}

function remember(key: string, value: string): void {
  if (cache.size >= CACHE_MAX) {
    const first = cache.keys().next().value;
    if (first) cache.delete(first);
  }
  cache.set(key, value);
}

function blobToDataUri(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("No se pudo leer la imagen."));
    reader.onload = () => resolve(String(reader.result || ""));
    reader.readAsDataURL(blob);
  });
}

/**
 * Una imagen como data: URI, para incrustarla en una hoja (vista previa o PDF):
 * las del panel se piden con la sesión; las locales (demo) se leen del teléfono.
 */
export async function loadPanelImage(url: string): Promise<string | null> {
  if (!url) return null;
  if (/^data:image\//i.test(url)) return url;
  const hit = cache.get(url);
  if (hit) return hit;
  try {
    const local = isLocalUri(url);
    const abs = local ? url : await resolveUrl(url);
    if (!abs) return null;
    const sameOrigin = !local && isSamePanelOrigin(abs);
    const res = await fetch(
      abs,
      local
        ? undefined
        : sameOrigin
          ? { credentials: "include", headers: { Origin: NEGOCIO_ORIGIN } }
          : { credentials: "omit" },
    );
    if (!local && !res.ok) return null;
    const blob = await res.blob();
    if (!local && !String(blob.type || "").startsWith("image/")) return null;
    const dataUri = await blobToDataUri(blob);
    remember(url, dataUri);
    return dataUri;
  } catch {
    return null;
  }
}

/** La imagen lista para <Image>: local tal cual, o descargada con la sesión del panel. */
export function usePanelImage(url?: string | null): { uri: string | null; failed: boolean; loading: boolean } {
  const local = url && (isLocalUri(url) || (/^https?:\/\//i.test(url) && !url.includes("/api/admin/")));
  const cached = url ? cache.get(url) || null : null;
  const [state, setState] = useState<{ url: string; uri: string | null; failed: boolean }>({
    url: url || "",
    uri: null,
    failed: false,
  });

  useEffect(() => {
    if (!url || local || cache.has(url)) return;
    let alive = true;
    void resolveUrl(url)
      .then((abs) => {
        if (!abs) throw new Error("no-url");
        return fetch(
          abs,
          isSamePanelOrigin(abs)
            ? { credentials: "include", headers: { Origin: NEGOCIO_ORIGIN } }
            : { credentials: "omit" },
        );
      })
      .then(async (res) => {
        if (!res.ok) throw new Error(String(res.status));
        const type = res.headers.get("content-type") || "";
        if (!type.startsWith("image/")) throw new Error("no-image");
        return blobToDataUri(await res.blob());
      })
      .then((dataUri) => {
        remember(url, dataUri);
        if (alive) setState({ url, uri: dataUri, failed: false });
      })
      .catch(() => {
        if (alive) setState({ url, uri: null, failed: true });
      });
    return () => {
      alive = false;
    };
  }, [url, local]);

  if (!url) return { uri: null, failed: false, loading: false };
  if (local) return { uri: url, failed: false, loading: false };
  if (cached) return { uri: cached, failed: false, loading: false };
  if (state.url === url) return { uri: state.uri, failed: state.failed, loading: !state.uri && !state.failed };
  return { uri: null, failed: false, loading: true };
}

/** Si un archivo es un vídeo, por su tipo o por su extensión. */
export const isVideoFile = (type?: string | null, url?: string | null): boolean =>
  String(type || "").startsWith("video/") || /\.(mp4|webm|mov)(\?|$)/i.test(String(url || ""));

/** Un SVG no se puede pintar con <Image>: quien lo enseñe pone otra cosa. */
export const isSvgFile = (url?: string | null): boolean => /^data:image\/svg/i.test(String(url || "")) || /\.svg(\?|$)/i.test(String(url || ""));

/**
 * La dirección para enseñar un archivo en <Image> o abrirlo, sin bajarlo entero: `storage://…`
 * firmado durante una hora (como hace el escritorio); `https://`, `data:` y lo local, tal cual.
 */
export function useStorageUrl(url?: string | null): string | null {
  const [state, setState] = useState<{ url: string; signed: string | null }>({ url: "", signed: null });
  const st = parseStorageUri(url);
  useEffect(() => {
    if (!st || !url) return;
    let alive = true;
    void signStorage(st.bucket, st.path).then((signed) => {
      if (alive) setState({ url, signed });
    });
    return () => {
      alive = false;
    };
    // `st` sale de `url`: basta con mirar la dirección.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [url]);
  if (!url) return null;
  if (!st) return /^(https:\/\/|data:image\/)/i.test(url) || isLocalUri(url) ? url : null;
  return state.url === url ? state.signed : null;
}

/** El lado del logo que viaja dentro de los ajustes, como en el escritorio (`LOGO_SIDE`). */
const LOGO_SIDE = 360;
/** Lo que puede ocupar el logo en los ajustes (`PNG_INLINE_MAX` del escritorio). */
const LOGO_MAX_BYTES = 250_000;

/**
 * Elige el logo de la galería y lo devuelve como `data:` URL de 360 px (PNG, para que conserve
 * la transparencia; JPEG si así pesaría demasiado). Nada si se cancela.
 */
export async function pickLogo(): Promise<string | null> {
  const result = await ImagePicker.launchImageLibraryAsync({ mediaTypes: ["images"], quality: 1, allowsEditing: false, exif: false });
  if (result.canceled || !result.assets?.length) return null;
  const a = result.assets[0];
  const w = a.width || LOGO_SIDE;
  const h = a.height || LOGO_SIDE;
  const render = async (format: SaveFormat) => {
    const ctx = ImageManipulator.manipulate(a.uri);
    if (Math.max(w, h) > LOGO_SIDE) {
      if (w >= h) ctx.resize({ width: LOGO_SIDE });
      else ctx.resize({ height: LOGO_SIDE });
    }
    const ref = await ctx.renderAsync();
    return ref.saveAsync({ format, compress: 0.9, base64: true });
  };
  let saved = await render(SaveFormat.PNG);
  let mime = "image/png";
  if (!saved.base64 || saved.base64.length * 0.75 > LOGO_MAX_BYTES) {
    saved = await render(SaveFormat.JPEG);
    mime = "image/jpeg";
  }
  if (!saved.base64) throw new Error("No se pudo leer la imagen.");
  if (saved.base64.length * 0.75 > LOGO_MAX_BYTES) throw new Error("El logo pesa demasiado: prueba con uno más sencillo.");
  return `data:${mime};base64,${saved.base64}`;
}

/**
 * Elige una imagen tal cual (sin pasarla a JPEG), para los logos extra: conservan su transparencia.
 * Nada si se cancela.
 */
export async function pickImageRaw(): Promise<{ uri: string; type: string; name: string; size?: number } | null> {
  const result = await ImagePicker.launchImageLibraryAsync({ mediaTypes: ["images"], quality: 1, allowsEditing: false, exif: false });
  if (result.canceled || !result.assets?.length) return null;
  const a = result.assets[0];
  const type = a.mimeType || (/\.png$/i.test(a.uri) ? "image/png" : /\.webp$/i.test(a.uri) ? "image/webp" : "image/jpeg");
  return { uri: a.uri, type, name: a.fileName || `logo.${type.split("/")[1] || "png"}`, size: a.fileSize ?? undefined };
}
