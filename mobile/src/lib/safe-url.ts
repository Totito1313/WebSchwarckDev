// Validación estricta de enlaces externos y contactos antes de pasarlos a Linking o WebBrowser.
// Bloquea esquemas peligrosos (javascript:, file:, intent:, content:, data:) en datos remotos.

import * as Linking from "expo-linking";
import * as WebBrowser from "expo-web-browser";

import { NEGOCIO_ORIGIN } from "./negocio-config";

const HTTP_SCHEMES = new Set(["https:", "http:"]);

/** Devuelve la URL normalizada solo si es http(s) válida; si no, null. */
export function safeHttpUrl(raw?: string | null): string | null {
  const trimmed = String(raw || "").trim();
  if (!trimmed || /[\r\n]/.test(trimmed)) return null;
  try {
    const u = new URL(trimmed);
    return HTTP_SCHEMES.has(u.protocol) ? u.href : null;
  } catch {
    return null;
  }
}

/** Acepta URLs http(s) o rutas relativas del sitio (p. ej. /documento/#…), bloqueando // y esquemas raros. */
export function safePortalUrl(raw?: string | null): string | null {
  const trimmed = String(raw || "").trim();
  if (!trimmed || /[\r\n]/.test(trimmed)) return null;
  if (/^\/[^/\\]/.test(trimmed)) {
    return safeHttpUrl(`${NEGOCIO_ORIGIN}${trimmed}`);
  }
  return safeHttpUrl(trimmed);
}

/** Normaliza un sitio web escrito por el usuario (con o sin https://) validando el esquema resultante. */
export function safeWebsiteUrl(raw?: string | null): string | null {
  const trimmed = String(raw || "").trim();
  if (!trimmed || /[\r\n]/.test(trimmed)) return null;
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(trimmed)) {
    return safeHttpUrl(trimmed);
  }
  return safeHttpUrl(`https://${trimmed.replace(/^\/+/, "")}`);
}

/** Construye un enlace mailto: sin saltos de línea ni parámetros inyectados (?subject=, &bcc=…). */
export function safeMailtoUrl(email?: string | null): string | null {
  const clean = String(email || "").trim();
  if (!clean || /[\r\n\s?&<>]/.test(clean)) return null;
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(clean)) return null;
  return `mailto:${clean}`;
}

/** Construye un enlace tel: solo con dígitos y prefijo + opcional. */
export function safeTelUrl(phone?: string | null): string | null {
  const clean = String(phone || "").replace(/[^\d+]/g, "");
  if (!clean || clean.replace(/\+/g, "").length < 3) return null;
  return `tel:${clean}`;
}

/** Acepta solo http(s), mailto: sanitizado o tel: sanitizado. */
export function safeContactUrl(raw?: string | null): string | null {
  const trimmed = String(raw || "").trim();
  if (!trimmed || /[\r\n]/.test(trimmed)) return null;
  if (/^mailto:/i.test(trimmed)) return safeMailtoUrl(trimmed.slice(7));
  if (/^tel:/i.test(trimmed)) return safeTelUrl(trimmed.slice(4));
  return safeHttpUrl(trimmed);
}

/** Abre una URL http(s) (o ruta /documento/…) solo tras validar el esquema. */
export async function openSafeHttpUrl(
  raw?: string | null,
  opts?: { inApp?: boolean },
): Promise<boolean> {
  const target = safePortalUrl(raw);
  if (!target) return false;
  try {
    if (opts?.inApp === false) {
      await Linking.openURL(target);
    } else {
      await WebBrowser.openBrowserAsync(target);
    }
    return true;
  } catch {
    return false;
  }
}

/** Abre un enlace de contacto (https:, http:, mailto:, tel:) tras validar el esquema. */
export async function openSafeContactUrl(raw?: string | null): Promise<boolean> {
  const target = safeContactUrl(raw);
  if (!target) return false;
  try {
    await Linking.openURL(target);
    return true;
  } catch {
    return false;
  }
}
