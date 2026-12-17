// Compartir imágenes (WhatsApp, correo…): varias a la vez y con su texto.

import { cacheDirectory, deleteAsync, downloadAsync, getInfoAsync, makeDirectoryAsync } from "expo-file-system/legacy";
import * as Sharing from "expo-sharing";
import { NativeModules, Platform } from "react-native";

import type { PortalContent, PortalMetric } from "./types";

const Native = NativeModules.Compartir as { shareImages(files: string[], text: string | null, title: string | null): Promise<void> } | undefined;

/** Abre el selector del teléfono con esas imágenes. Sin el módulo nativo (iPhone), de una en una. */
export async function shareImages(files: string[], text = "", title = "Compartir"): Promise<void> {
  if (!files.length) throw new Error("No hay imágenes para compartir.");
  if (Platform.OS === "android" && Native) {
    await Native.shareImages(files, text || null, title);
    return;
  }
  for (const file of files) await Sharing.shareAsync(file, { dialogTitle: title, mimeType: "image/*" });
}

const DIR = `${cacheDirectory ?? ""}compartir/`;

/** Baja las imágenes a la caché, con nombres que se entienden. Las que fallen se saltan. */
export async function downloadImages(urls: string[], name: string): Promise<string[]> {
  await deleteAsync(DIR, { idempotent: true }).catch(() => {});
  await makeDirectoryAsync(DIR, { intermediates: true });
  const base = name.normalize("NFKD").replace(/[^\w-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "imagen";
  const out = await Promise.all(
    urls.map(async (url, i) => {
      const ext = /\.(png|webp|gif|jpe?g)(\?|$)/i.exec(url)?.[1]?.toLowerCase() ?? "jpg";
      const to = `${DIR}${base}-${String(i + 1).padStart(2, "0")}.${ext}`;
      try {
        if (url.startsWith("file:")) return url;
        const res = await downloadAsync(url, to);
        return res.status === 200 && (await getInfoAsync(to)).exists ? to : null;
      } catch {
        return null;
      }
    }),
  );
  return out.filter((x): x is string => Boolean(x));
}

/** Una publicación lista para enseñar en una tarjeta, venga del portal o de Negocio. */
export interface PiezaCompartida {
  title: string;
  /** La marca o el cliente, con su color y su logo. */
  brand: string;
  color: string;
  logoUrl?: string | null;
  /** Imágenes en orden (ya con su dirección de verdad). Los vídeos se cuentan aparte. */
  images: string[];
  videos: number;
  when: string;
  channels: string[];
  format: string;
  status: { label: string; color: string };
  campaign?: string | null;
  caption?: string | null;
  hashtags?: string | null;
  /** El objetivo o el guion: el porqué de la pieza. */
  brief?: string | null;
}

/** El texto que acompaña a las imágenes. */
export function piezaText(p: PiezaCompartida, full = true): string {
  return [
    `*${p.title}*`,
    [p.when, p.channels.join(" y "), p.format].filter(Boolean).join(" · "),
    `Estado: ${p.status.label}${p.campaign ? ` · Campaña: ${p.campaign}` : ""}`,
    full && p.caption ? `\n${p.caption}` : "",
    full && p.hashtags ? `\n${p.hashtags}` : "",
  ]
    .filter(Boolean)
    .join("\n");
}

const VIDEO = /\.(mp4|mov|webm|m4v)(\?|$)/i;
/** Las rutas de imagen de una pieza del portal, sin repetir, y cuántos vídeos lleva. */
export function contentMedia(c: Pick<PortalContent, "image_url" | "assets">): { images: string[]; videos: number } {
  const all = [
    { path: c.image_url, kind: "" },
    ...(c.assets ?? []).map((a) => (typeof a === "string" ? { path: a, kind: "" } : { path: a?.path || a?.url, kind: a?.kind || "" })),
  ].flatMap((m) => {
    const path = String(m.path || "").trim();
    return path ? [{ path, video: m.kind === "video" || VIDEO.test(path) }] : [];
  });
  return {
    images: [...new Set(all.filter((m) => !m.video).map((m) => m.path))],
    videos: new Set(all.filter((m) => m.video).map((m) => m.path)).size,
  };
}

export interface MesCompartido {
  now: PortalMetric;
  prev?: PortalMetric;
  /** Los últimos meses, del más viejo al más nuevo. */
  months: PortalMetric[];
  channels: { label: string; color: string; value: number }[];
}
