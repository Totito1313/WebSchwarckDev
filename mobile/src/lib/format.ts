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

const MONTHS_FULL = [
  "enero",
  "febrero",
  "marzo",
  "abril",
  "mayo",
  "junio",
  "julio",
  "agosto",
  "septiembre",
  "octubre",
  "noviembre",
  "diciembre",
];

const WEEKDAYS_FULL = [
  "domingo",
  "lunes",
  "martes",
  "miércoles",
  "jueves",
  "viernes",
  "sábado",
];

const WEEKDAYS_SHORT = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

export function todayIso(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function addDaysIso(dayIso: string, delta: number): string {
  const d = new Date(`${dayIso.slice(0, 10)}T12:00:00`);
  d.setDate(d.getDate() + delta);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function mondayOfIso(dayIso: string): string {
  const d = new Date(`${dayIso.slice(0, 10)}T12:00:00`);
  const diff = (d.getDay() + 6) % 7;
  return addDaysIso(dayIso, -diff);
}

export function shiftMonthYm(ym: string, delta: number): string {
  const d = new Date(`${ym}-15T12:00:00`);
  d.setMonth(d.getMonth() + delta);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export function formatLongToday(): string {
  const d = new Date();
  const wd = WEEKDAYS_FULL[d.getDay()];
  return `${wd.charAt(0).toUpperCase()}${wd.slice(1)}, ${d.getDate()} de ${MONTHS_FULL[d.getMonth()]}`;
}

export function greeting(name?: string | null): string {
  const h = new Date().getHours();
  // De madrugada (antes de las 6) también son «buenas noches».
  const hello = h >= 6 && h < 12 ? "Buenos días" : h >= 12 && h < 19 ? "Buenas tardes" : "Buenas noches";
  const first = String(name || "")
    .trim()
    .split(/\s+/)[0];
  return first ? `${hello}, ${first}` : hello;
}

export function formatShortDate(iso?: string | null): string {
  if (!iso) return "";
  const d = iso.length === 10 ? new Date(`${iso}T12:00:00`) : new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

export function formatWeekDay(dayIso: string): string {
  const d = new Date(`${dayIso.slice(0, 10)}T12:00:00`);
  if (Number.isNaN(d.getTime())) return dayIso;
  return `${WEEKDAYS_SHORT[d.getDay()]} ${d.getDate()}`;
}

export function formatFullDay(dayIso: string): string {
  const d = new Date(`${dayIso.slice(0, 10)}T12:00:00`);
  if (Number.isNaN(d.getTime())) return dayIso;
  const wd = WEEKDAYS_FULL[d.getDay()];
  return `${wd.charAt(0).toUpperCase()}${wd.slice(1)}, ${d.getDate()} de ${MONTHS_FULL[d.getMonth()]}`;
}

export function formatDayHeading(dayIso: string): string {
  const today = todayIso();
  if (dayIso === today) return "Hoy";
  if (dayIso === addDaysIso(today, -1)) return "Ayer";
  const d = new Date(`${dayIso.slice(0, 10)}T12:00:00`);
  if (Number.isNaN(d.getTime())) return dayIso;
  return `${WEEKDAYS_SHORT[d.getDay()]} ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

export function formatDateTime(iso?: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${WEEKDAYS_SHORT[d.getDay()]} ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]} · ${hh}:${mm}`;
}

export function formatMonthFull(ymOrIso?: string | null): string {
  if (!ymOrIso) return "";
  const d = new Date(`${ymOrIso.slice(0, 7)}-15T12:00:00`);
  if (Number.isNaN(d.getTime())) return ymOrIso;
  const name = MONTHS_FULL[d.getMonth()];
  return `${name.charAt(0).toUpperCase()}${name.slice(1)} ${d.getFullYear()}`;
}

export function formatMonthShort(ymOrIso?: string | null): string {
  if (!ymOrIso) return "";
  const d = new Date(`${ymOrIso.slice(0, 7)}-15T12:00:00`);
  if (Number.isNaN(d.getTime())) return ymOrIso;
  return MONTHS_SHORT[d.getMonth()];
}

export function formatAgo(iso?: string | null): string {
  if (!iso) return "";
  const ts = new Date(iso).getTime();
  if (Number.isNaN(ts)) return "";
  const diffMin = Math.max(0, Math.round((Date.now() - ts) / 60000));
  if (diffMin < 2) return "ahora";
  if (diffMin < 60) return `hace ${diffMin} min`;
  const diffH = Math.round(diffMin / 60);
  if (diffH < 24) return `hace ${diffH} h`;
  const diffD = Math.round(diffH / 24);
  if (diffD === 1) return "ayer";
  if (diffD < 30) return `hace ${diffD} d`;
  return formatShortDate(iso);
}

export function dueInfo(dueDate?: string | null): { text: string; tone: "late" | "soon" | "ok" } {
  if (!dueDate) return { text: "Sin fecha", tone: "ok" };
  const today = todayIso();
  const d1 = new Date(`${today}T12:00:00`).getTime();
  const d2 = new Date(`${dueDate.slice(0, 10)}T12:00:00`).getTime();
  const days = Math.round((d2 - d1) / 86_400_000);
  if (days < 0) return { text: `Atrasada ${Math.abs(days)} d`, tone: "late" };
  if (days === 0) return { text: "Para hoy", tone: "soon" };
  if (days === 1) return { text: "Para mañana", tone: "soon" };
  if (days <= 3) return { text: `En ${days} días`, tone: "soon" };
  return { text: `Para el ${formatShortDate(dueDate)}`, tone: "ok" };
}

export function formatMinutes(mins?: number | null): string {
  if (!mins || mins <= 0) return "";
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
  return `USD ${formatted}`;
}

export function formatCompact(n?: number | null): string {
  const v = Number(n || 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`;
  return String(v);
}

export function hostOf(url?: string | null): string {
  if (!url) return "";
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

export function foldText(s?: string | null): string {
  return String(s ?? "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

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

export type SemanticTone = "default" | "accent" | "success" | "warning" | "danger" | "purple" | "blue";

export const CHANNEL_META: Record<string, { label: string; color: string }> = {
  instagram: { label: "Instagram", color: "#e1306c" },
  tiktok: { label: "TikTok", color: "#00b8d4" },
  facebook: { label: "Facebook", color: "#387aff" },
  youtube: { label: "YouTube", color: "#ff3b30" },
  linkedin: { label: "LinkedIn", color: "#0a66c2" },
  whatsapp: { label: "WhatsApp", color: "#34c759" },
  web: { label: "Web", color: "#9c27b0" },
  referido: { label: "Referido", color: "#ff9800" },
};

const CONTENT_FORMATS: Record<string, string> = { reel: "Reel", post: "Post", carrusel: "Carrusel", historia: "Historia", video: "Vídeo", articulo: "Artículo" };
/** El formato de una publicación para leerlo: se guarda la clave («post») y se enseña «Post». */
export function contentFormatLabel(format?: string | null): string {
  const f = String(format || "").trim();
  return CONTENT_FORMATS[f.toLowerCase()] ?? (f ? f[0].toUpperCase() + f.slice(1) : "");
}

export const FUNNEL_META: Record<string, { label: string; color: string }> = {
  atraccion: { label: "Atracción", color: "#00b8d4" },
  autoridad: { label: "Autoridad", color: "#387aff" },
  conversion: { label: "Conversión", color: "#34c759" },
  comunidad: { label: "Comunidad", color: "#9c27b0" },
};

export const CONTENT_STATUS_META: Record<string, { label: string; tone: SemanticTone }> = {
  idea: { label: "Idea", tone: "default" },
  production: { label: "Producción", tone: "blue" },
  review: { label: "Por aprobar", tone: "warning" },
  approved: { label: "Aprobada", tone: "success" },
  scheduled: { label: "Programada", tone: "accent" },
  published: { label: "Publicada", tone: "success" },
};

export const VERDICT_META: Record<string, { label: string; tone: SemanticTone }> = {
  approved: { label: "Aprobada por ti", tone: "success" },
  changes: { label: "Cambios pedidos", tone: "warning" },
  rejected: { label: "Descartada", tone: "danger" },
};

export const DOC_STATUS_META: Record<string, { label: string; tone: SemanticTone }> = {
  open: { label: "Por pagar", tone: "warning" },
  sent: { label: "Por responder", tone: "warning" },
  viewed: { label: "Por responder", tone: "warning" },
  partial: { label: "Pago parcial", tone: "warning" },
  overdue: { label: "Vencida", tone: "danger" },
  paid: { label: "Pagada", tone: "success" },
  accepted: { label: "Aceptada", tone: "success" },
};

export const DOC_TYPE_META: Record<string, { label: string; color: string }> = {
  invoice: { label: "Factura", color: "#387aff" },
  quote: { label: "Cotización", color: "#00b8d4" },
  proposal: { label: "Propuesta", color: "#00b8d4" },
  receipt: { label: "Recibo", color: "#34c759" },
};

export const LEAD_STAGE_META: Record<string, { label: string; tone: SemanticTone }> = {
  nuevo: { label: "Nuevo", tone: "accent" },
  contactado: { label: "Contactado", tone: "blue" },
  calificado: { label: "Calificado", tone: "purple" },
  propuesta: { label: "Propuesta", tone: "warning" },
  ganado: { label: "Ganado", tone: "success" },
  perdido: { label: "Perdido", tone: "danger" },
};

export const POST_KIND_META: Record<string, { label: string; tone: SemanticTone; color: string }> = {
  announcement: { label: "Aviso", tone: "accent", color: "#ff9800" },
  update: { label: "Avance", tone: "accent", color: "#00b8d4" },
  delivery: { label: "Entrega", tone: "success", color: "#34c759" },
  milestone: { label: "Hito", tone: "purple", color: "#9c27b0" },
  report: { label: "Resultados", tone: "blue", color: "#387aff" },
};

export const RESOURCE_KIND_META: Record<string, { label: string; color: string }> = {
  link: { label: "Enlace", color: "#00b8d4" },
  doc: { label: "Documento", color: "#387aff" },
  video: { label: "Vídeo", color: "#9c27b0" },
  image: { label: "Fotos", color: "#34c759" },
  file: { label: "Archivo", color: "#ff9800" },
};

/** Detecta si un contacto es correo, @usuario o teléfono/WhatsApp para abrirlo en 1 toque. */
export function parseContactAction(contact?: string | null): {
  label: string;
  kind: "whatsapp" | "email" | "instagram";
  url: string;
} | null {
  const raw = String(contact || "").trim();
  if (!raw) return null;
  if (!/[\r\n\s?&<>]/.test(raw) && /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(raw)) {
    return { label: "Correo", kind: "email", url: `mailto:${raw}` };
  }
  if (raw.startsWith("@") && raw.length > 2) {
    const handle = raw.slice(1).replace(/[^a-zA-Z0-9._]/g, "");
    if (handle) return { label: "Instagram", kind: "instagram", url: `https://instagram.com/${handle}` };
  }
  const digits = raw.replace(/\D/g, "");
  if (digits.length >= 7) {
    return { label: "WhatsApp", kind: "whatsapp", url: `https://wa.me/${digits}` };
  }
  return null;
}
