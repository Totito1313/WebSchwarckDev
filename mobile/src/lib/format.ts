import type { ChipColor } from "heroui-native";

const MONTHS_SHORT = [
  "ene",
  "feb",
  "mar",
  "abr",
  "may",
  "jun",
  "jul",
  "ago",
  "sep",
  "oct",
  "nov",
  "dic",
];

const WEEKDAYS = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

export function todayIso(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function formatShortDate(iso?: string | null): string {
  if (!iso) return "";
  const d = iso.length === 10 ? new Date(`${iso}T12:00:00`) : new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

export function formatDayHeading(dayIso: string): string {
  const today = todayIso();
  if (dayIso === today) return "Hoy";
  const d = new Date(`${dayIso}T12:00:00`);
  if (Number.isNaN(d.getTime())) return dayIso;
  const yesterday = new Date();
  yesterday.setDate(yesterday.getDate() - 1);
  const yIso = `${yesterday.getFullYear()}-${String(yesterday.getMonth() + 1).padStart(2, "0")}-${String(yesterday.getDate()).padStart(2, "0")}`;
  if (dayIso === yIso) return "Ayer";
  return `${WEEKDAYS[d.getDay()]} ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

export function formatDateTime(iso?: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${WEEKDAYS[d.getDay()]} ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]} · ${hh}:${mm}`;
}

export function formatMonth(monthIso?: string | null): string {
  if (!monthIso) return "";
  const d = new Date(`${monthIso.slice(0, 7)}-01T12:00:00`);
  if (Number.isNaN(d.getTime())) return monthIso;
  const name = MONTHS_SHORT[d.getMonth()];
  return `${name.charAt(0).toUpperCase()}${name.slice(1)} ${d.getFullYear()}`;
}

export function formatMinutes(mins?: number | null): string {
  if (!mins || mins <= 0) return "—";
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (h === 0) return `${m} min`;
  if (m === 0) return `${h} h`;
  return `${h} h ${m} min`;
}

export function formatMoney(amount?: number | null, currency = "USD"): string {
  const n = Number(amount || 0);
  const formatted = n.toLocaleString("es-VE", {
    minimumFractionDigits: n % 1 === 0 ? 0 : 2,
    maximumFractionDigits: 2,
  });
  if (currency === "VES" || currency === "BS") return `Bs. ${formatted}`;
  if (currency === "EUR") return `€${formatted}`;
  return `$${formatted}`;
}

export function formatCompact(n?: number | null): string {
  const v = Number(n || 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`;
  return String(v);
}

/** Calcula color de texto legible (#0b0b0c o #ffffff) sobre cualquier hex de marca. */
export function contrastText(hex?: string | null): "#0b0b0c" | "#ffffff" {
  const raw = String(hex || "").replace("#", "").trim();
  const full =
    raw.length === 3
      ? raw
          .split("")
          .map((c) => c + c)
          .join("")
      : raw;
  if (full.length !== 6) return "#ffffff";
  const r = parseInt(full.slice(0, 2), 16) / 255;
  const g = parseInt(full.slice(2, 4), 16) / 255;
  const b = parseInt(full.slice(4, 6), 16) / 255;
  if ([r, g, b].some((x) => Number.isNaN(x))) return "#ffffff";
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.62 ? "#0b0b0c" : "#ffffff";
}

export const CONTENT_STATUS: Record<string, { label: string; color: ChipColor }> = {
  idea: { label: "Idea", color: "default" },
  production: { label: "En producción", color: "accent" },
  review: { label: "Por aprobar", color: "warning" },
  approved: { label: "Aprobada", color: "success" },
  scheduled: { label: "Programada", color: "accent" },
  published: { label: "Publicada", color: "success" },
};

export const VERDICT_META: Record<string, { label: string; color: ChipColor }> = {
  approved: { label: "Aprobada por ti", color: "success" },
  changes: { label: "Cambios pedidos", color: "warning" },
  rejected: { label: "Descartada", color: "danger" },
};

export const DOC_STATUS: Record<string, { label: string; color: ChipColor }> = {
  open: { label: "Pendiente", color: "warning" },
  sent: { label: "Enviada", color: "accent" },
  viewed: { label: "Vista", color: "accent" },
  partial: { label: "Parcial", color: "warning" },
  overdue: { label: "Vencida", color: "danger" },
  paid: { label: "Pagada", color: "success" },
  accepted: { label: "Aceptada", color: "success" },
};

export const DOC_TYPE: Record<string, string> = {
  invoice: "Factura",
  quote: "Cotización",
  proposal: "Propuesta",
  receipt: "Recibo",
};

export const LEAD_STAGE: Record<string, { label: string; color: ChipColor }> = {
  nuevo: { label: "Nuevo", color: "accent" },
  contactado: { label: "Contactado", color: "default" },
  calificado: { label: "Calificado", color: "accent" },
  propuesta: { label: "Propuesta", color: "warning" },
  ganado: { label: "Ganado", color: "success" },
  perdido: { label: "Perdido", color: "danger" },
};

export const POST_KIND: Record<string, { label: string; color: ChipColor }> = {
  announcement: { label: "Aviso", color: "accent" },
  delivery: { label: "Entrega", color: "success" },
  milestone: { label: "Hito", color: "success" },
  report: { label: "Reporte", color: "warning" },
};

export const CHANNEL_LABEL: Record<string, string> = {
  instagram: "Instagram",
  tiktok: "TikTok",
  facebook: "Facebook",
  youtube: "YouTube",
  linkedin: "LinkedIn",
  whatsapp: "WhatsApp",
  web: "Web",
  referido: "Referido",
};
