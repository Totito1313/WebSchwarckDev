// De una publicación (del portal del cliente o de Negocio) a lo que enseña su tarjeta.

import { contentMedia } from "./compartir";
import type { PiezaCompartida } from "./compartir";
import { CHANNEL_META, CONTENT_STATUS_META, contentFormatLabel, formatShortDate, formatWeekDay } from "./format";
import { FORMATS, brandById, campaignById, postStatusOf, postTitle } from "./negocio-marketing";
import { resolveUrl } from "./negocio-media";
import type { NgData, NgPost, NgPostFormat } from "./negocio-types";
import { signedUrl } from "./portal-media";
import type { PortalClient, PortalContent } from "./types";

const STATUS_COLOR: Record<string, string> = { idea: "#8e8e93", production: "#387aff", review: "#ff9800", approved: "#34c759", scheduled: "#00b8d4", published: "#34c759" };
const VERDICT: Record<string, { label: string; color: string }> = {
  approved: { label: "Aprobada", color: "#34c759" },
  changes: { label: "Con cambios pedidos", color: "#ff9800" },
  rejected: { label: "Descartada", color: "#ff3b30" },
};

const cap = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1);
const when = (date?: string | null, time?: string | null): string =>
  date ? `${cap(formatWeekDay(date).split(" ")[0])} ${formatShortDate(date)}${time ? `, ${time.slice(0, 5)}` : ""}` : "Sin fecha";
const present = (list: (string | null)[]): string[] => list.filter((x): x is string => Boolean(x));

export async function piezaDelPortal(c: PortalContent, client?: PortalClient | null): Promise<PiezaCompartida> {
  const media = contentMedia(c);
  const [logoUrl, ...images] = await Promise.all([signedUrl(client?.logo_url), ...media.images.map(signedUrl)]);
  const channels = c.channels?.length ? c.channels : c.channel ? [c.channel] : [];
  return {
    title: c.title,
    brand: client?.name || "Schwarck Studio",
    color: client?.accent || "#00b8d4",
    logoUrl,
    images: present(images),
    videos: media.videos,
    when: when(c.date, c.time),
    channels: channels.map((x) => CHANNEL_META[x]?.label || cap(x)),
    format: contentFormatLabel(c.format) || "Publicación",
    status: (c.client_verdict && VERDICT[c.client_verdict]) || { label: CONTENT_STATUS_META[c.status]?.label || cap(c.status), color: STATUS_COLOR[c.status] || "#8e8e93" },
    campaign: c.campaign,
    caption: c.caption,
    hashtags: c.hashtags,
    brief: c.objective,
  };
}

export async function piezaDeNegocio(p: NgPost, data: NgData): Promise<PiezaCompartida> {
  const brand = brandById(data, p.brandId);
  const files = p.media ?? [];
  const isVideo = (type?: string): boolean => Boolean(type?.startsWith("video/"));
  const paths = [...new Set([...(p.assetUrl ? [p.assetUrl] : []), ...files.filter((f) => !isVideo(f.type)).map((f) => `storage://${f.bucket}/${f.path}`)])];
  const logo = brand?.logo;
  const [logoUrl, ...images] = await Promise.all([logo ? resolveUrl(logo) : null, ...paths.map(resolveUrl)]);
  const status = postStatusOf(p);
  return {
    title: postTitle(p),
    brand: brand?.name || data.settings.name || "Schwarck Studio",
    color: brand?.colors?.primary || "#00b8d4",
    logoUrl,
    images: present(images),
    videos: files.filter((f) => isVideo(f.type)).length,
    when: when(p.date, p.time),
    channels: present([p.copyIg ? "Instagram" : null, p.copyFb ? "Facebook" : null]),
    format: FORMATS[p.format as NgPostFormat]?.label || "Publicación",
    status: { label: status.label, color: status.color },
    campaign: p.campaignId ? campaignById(data, p.campaignId)?.name : null,
    caption: p.copyIg || p.copyFb,
    hashtags: p.hashtags,
    brief: p.visualScript,
  };
}
