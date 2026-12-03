// Leads de Negocio: quienes todavía no son clientes (las mismas reglas que
// src/negocio-leads.js de la web). De dónde llegaron (la red, la marca, la campaña
// y la publicación), en qué etapa del embudo están, cuánto valen y cuándo toca
// volver a escribirles. Al ganarlos pasan a clientes y desde su ficha se les
// prepara la propuesta. Todo aquí es puro: devuelve objetos nuevos.

import type { PortalIconName } from "@/components/PortalIcon";

import { addDaysIso, todayIso } from "./format";
import { localDay, ngUid, nowIso, periodRange, round2, within } from "./negocio-calc";
import type { NgPeriod } from "./negocio-calc";
import type { NgBrand, NgCustomer, NgData, NgDoc, NgLead, NgLeadStage } from "./negocio-types";

// ── Catálogos ──

/** Etapas del embudo: nombre, color y probabilidad de cierre por defecto. */
export const LEAD_STAGES: Record<NgLeadStage, { label: string; color: string; prob: number }> = {
  new: { label: "Nuevo", color: "#8e5bd6", prob: 10 },
  contacted: { label: "Contactado", color: "#387aff", prob: 20 },
  qualified: { label: "Calificado", color: "#00b8d4", prob: 40 },
  proposal: { label: "Propuesta", color: "#26a17b", prob: 60 },
  negotiation: { label: "Negociación", color: "#ff9800", prob: 80 },
  won: { label: "Ganado", color: "#34c759", prob: 100 },
  lost: { label: "Perdido", color: "#ff3b30", prob: 0 },
};
export const STAGE_ORDER: NgLeadStage[] = ["new", "contacted", "qualified", "proposal", "negotiation", "won", "lost"];
export const OPEN_STAGES: NgLeadStage[] = ["new", "contacted", "qualified", "proposal", "negotiation"];

export const LEAD_SOURCES: Record<string, { label: string; icon: PortalIconName; color: string }> = {
  instagram: { label: "Instagram", icon: "logo-instagram", color: "#e1306c" },
  facebook: { label: "Facebook", icon: "logo-facebook", color: "#1877f2" },
  tiktok: { label: "TikTok", icon: "music-note", color: "#fe2c55" },
  whatsapp: { label: "WhatsApp", icon: "logo-whatsapp", color: "#25d366" },
  web: { label: "Web", icon: "globe", color: "#387aff" },
  google: { label: "Google", icon: "magnifier", color: "#ea4335" },
  referral: { label: "Recomendación", icon: "persons", color: "#8e5bd6" },
  ads: { label: "Anuncios", icon: "megaphone", color: "#ff9800" },
  event: { label: "Evento", icon: "calendar", color: "#00b8d4" },
  email: { label: "Correo", icon: "envelope", color: "#5856d6" },
  other: { label: "Otro", icon: "ellipsis", color: "#8e8e93" },
};

export const LEAD_ACTIVITIES: Record<string, { label: string; icon: PortalIconName }> = {
  message: { label: "Mensaje", icon: "comment" },
  call: { label: "Llamada", icon: "handset" },
  email: { label: "Correo", icon: "envelope" },
  meeting: { label: "Reunión", icon: "persons" },
  note: { label: "Nota", icon: "pencil" },
};

export const LOST_REASONS = [
  "Precio",
  "No respondió",
  "Eligió a otro",
  "No era el momento",
  "No encaja con lo que hacemos",
  "Otro",
];

// ── Lecturas ──

export const leadName = (l: NgLead): string => l.name?.trim() || l.company?.trim() || "Sin nombre";

export const stageOf = (l: NgLead): { label: string; color: string; prob: number } =>
  LEAD_STAGES[l.stage as NgLeadStage] || LEAD_STAGES.new;

export const sourceOf = (l: NgLead): { label: string; icon: PortalIconName; color: string } =>
  LEAD_SOURCES[l.source || ""] || LEAD_SOURCES.other;

export const probOf = (l: NgLead): number =>
  l.probability != null && String(l.probability) !== "" ? Number(l.probability) : stageOf(l).prob;

export const isOpenLead = (l: NgLead): boolean => OPEN_STAGES.includes(l.stage as NgLeadStage);

export const createdDay = (l: NgLead): string => l.createdOn || (l.createdAt ? localDay(l.createdAt) : "") || todayIso();

export const daysBetween = (a: string, b: string): number =>
  Math.round((new Date(`${b}T12:00:00`).getTime() - new Date(`${a}T12:00:00`).getTime()) / 86400000);

/** Días que lleva en su etapa actual. */
export const daysInStage = (l: NgLead, today = todayIso()): number =>
  Math.max(0, daysBetween((l.stageAt ? localDay(l.stageAt) : "") || createdDay(l), today));

/** Valor en la moneda principal; los de otras monedas no se suman. */
export const leadValueIn = (l: NgLead, base: string): number | null =>
  l.currency === base || !l.currency ? Number(l.value) || 0 : null;

export function sumLeadValues(list: NgLead[], base: string, weighted = false): { sum: number; other: number } {
  let sum = 0;
  let other = 0;
  for (const l of list) {
    const v = leadValueIn(l, base);
    if (v == null) {
      if (Number(l.value) > 0) other += 1;
    }
    else sum += weighted ? (v * probOf(l)) / 100 : v;
  }
  return { sum: round2(sum), other };
}

/** «Hoy», «Mañana», «Hace 3 d» o la fecha corta. */
export function followText(iso?: string, today = todayIso()): string {
  if (!iso) return "";
  if (iso === today) return "Hoy";
  if (iso === addDaysIso(today, 1)) return "Mañana";
  if (iso < today) return `Hace ${daysBetween(iso, today)} d`;
  const [, m, d] = iso.split("-").map(Number);
  const months = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
  return `${d} ${months[(m || 1) - 1]}`;
}

export type FollowTone = "late" | "today" | "soon" | "none";

export function followTone(l: NgLead, today = todayIso()): FollowTone {
  if (!isOpenLead(l) || !l.nextAt) return "none";
  if (l.nextAt < today) return "late";
  if (l.nextAt === today) return "today";
  return "soon";
}

export const isDue = (l: NgLead, today = todayIso()): boolean =>
  isOpenLead(l) && Boolean(l.nextAt) && String(l.nextAt) <= today;

/** Hasta qué etapa llegó: los ganados, hasta el final; los perdidos, hasta donde se perdieron. */
export function reached(l: NgLead): number {
  if (l.stage === "won") return OPEN_STAGES.length;
  if (l.stage === "lost") return Math.max(0, OPEN_STAGES.indexOf((l.lostFrom || "new") as NgLeadStage));
  return Math.max(0, OPEN_STAGES.indexOf(l.stage as NgLeadStage));
}

/** Seguimientos de hoy y atrasados, el más viejo primero. */
export function dueLeads(data: NgData, today = todayIso()): NgLead[] {
  return (data.leads || [])
    .filter((l) => isDue(l, today))
    .sort((a, b) => String(a.nextAt).localeCompare(String(b.nextAt)));
}

export const brandColor = (b?: NgBrand | null): string =>
  (typeof b?.colors?.secondary === "string" && b.colors.secondary) ||
  (typeof b?.colors?.primary === "string" && b.colors.primary) ||
  "#8a9096";

export const brandInitials = (b?: NgBrand | null): string =>
  String(b?.name || "?")
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();

/** Propuestas y documentos del lead (o de su cliente, sin recibos). */
export const leadDocs = (data: NgData, l: NgLead): NgDoc[] =>
  data.docs
    .filter((d) => d.leadId === l.id || (Boolean(l.customerId) && d.customerId === l.customerId && d.type !== "receipt"))
    .sort((a, b) => String(b.issueDate || "").localeCompare(String(a.issueDate || "")));

// ── Cambios ──

export function newLead(data: NgData, over: Partial<NgLead> = {}): NgLead {
  const today = todayIso();
  return {
    id: ngUid(),
    name: "",
    company: "",
    email: "",
    phone: "",
    website: "",
    source: "instagram",
    brandId: "",
    campaignId: "",
    postId: "",
    interest: "",
    value: 0,
    currency: data.settings.currency || "USD",
    stage: "new",
    probability: null,
    nextAt: today,
    nextNote: "Primer contacto",
    lostReason: "",
    lostFrom: "",
    customerId: "",
    notes: "",
    activities: [],
    createdOn: today,
    stageAt: nowIso(),
    wonAt: "",
    lostAt: "",
    ...over,
  };
}

/** Lo anota en el historial (lo más nuevo arriba, hasta 300). */
export function logActivity(l: NgLead, type: string, text: string): NgLead {
  return {
    ...l,
    activities: [{ id: ngUid(), type, text, at: nowIso() }, ...(l.activities || [])].slice(0, 300),
  };
}

/** Cambia la etapa y lo anota. Para perderlo hace falta el motivo. */
export function applyStage(l: NgLead, stage: NgLeadStage, reason = ""): NgLead {
  if (l.stage === stage) return l;
  const from = l.stage as NgLeadStage;
  let next: NgLead = { ...l, stage, stageAt: nowIso(), probability: null };
  if (stage === "won") {
    next = { ...next, wonAt: nowIso(), lostAt: "", nextAt: "" };
  } else if (stage === "lost") {
    next = {
      ...next,
      lostAt: nowIso(),
      lostFrom: OPEN_STAGES.includes(from) ? from : l.lostFrom || "new",
      lostReason: reason,
      wonAt: "",
      nextAt: "",
    };
  } else {
    next = { ...next, wonAt: "", lostAt: "" };
    // Al reabrir sin siguiente paso, toca escribirle hoy.
    if (!OPEN_STAGES.includes(from) && !next.nextAt) next = { ...next, nextAt: todayIso(), nextNote: "Retomar el contacto" };
  }
  return logActivity(
    next,
    "stage",
    `${LEAD_STAGES[from]?.label || "Sin etapa"} → ${LEAD_STAGES[stage].label}${reason ? ` · ${reason}` : ""}`,
  );
}

/**
 * Lo pasa a cliente. Si ya lo era (por su ficha o por su correo) lo enlaza con ese
 * en vez de crear otro igual. Devuelve qué guardar y qué decir.
 */
export function leadToCustomer(
  data: NgData,
  l: NgLead,
): { customer: NgCustomer; created: boolean; lead: NgLead; message: string } {
  const mail = (l.email || "").trim().toLowerCase();
  const existing =
    (l.customerId ? data.customers.find((c) => c.id === l.customerId) : undefined) ||
    (mail ? data.customers.find((c) => (c.email || "").trim().toLowerCase() === mail) : undefined);
  if (existing) {
    if (l.customerId === existing.id) return { customer: existing, created: false, lead: l, message: "" };
    return {
      customer: existing,
      created: false,
      lead: logActivity({ ...l, customerId: existing.id }, "note", `Enlazado con el cliente ${existing.name}`),
      message: `${existing.company || existing.name} ya estaba en tus clientes: quedó enlazado.`,
    };
  }
  const brand = l.brandId ? data.brands.find((b) => b.id === l.brandId) : undefined;
  const [y, m, d] = createdDay(l).split("-");
  const customer: NgCustomer = {
    id: ngUid(),
    name: l.name?.trim() || l.company?.trim() || "Cliente",
    company: l.company || "",
    email: l.email || "",
    phone: l.phone || "",
    website: l.website || "",
    taxId: "",
    address: "",
    currency: l.currency || data.settings.currency || "USD",
    notes: [
      `Llegó como lead por ${sourceOf(l).label}${brand ? ` (${brand.name})` : ""} el ${d}/${m}/${y}.`,
      l.notes,
    ]
      .filter(Boolean)
      .join("\n\n"),
    leadId: l.id,
  };
  return {
    customer,
    created: true,
    lead: logActivity({ ...l, customerId: customer.id }, "note", `Ahora es cliente: ${customer.name}`),
    message: `${customer.company || customer.name} ya está en tus clientes.`,
  };
}

/** «Hecho» en el siguiente paso: se anota y el próximo queda en tres días. */
export function completeNextStep(l: NgLead, today = todayIso()): NgLead {
  let next = logActivity(l, "note", `Hecho: ${l.nextNote || "seguimiento"}`);
  next = { ...next, nextAt: addDaysIso(today, 3), nextNote: "Volver a escribirle", lastContactAt: nowIso() };
  return l.stage === "new" ? applyStage(next, "contacted") : next;
}

/** Registrar un contacto: un mensaje o una llamada a un lead nuevo lo pasa a «Contactado». */
export function registerContact(l: NgLead, type: string, text: string): NgLead {
  const label = LEAD_ACTIVITIES[type]?.label || "Nota";
  let next = logActivity(l, type, text.trim() || `${label} sin detalle`);
  next = { ...next, lastContactAt: nowIso() };
  return next.stage === "new" && type !== "note" ? applyStage(next, "contacted") : next;
}

export const isBlankLead = (l: NgLead): boolean =>
  !l.name.trim() && !l.company?.trim() && !l.phone?.trim() && !l.email?.trim() && !(l.activities || []).length;

// ── Cifras ──

export interface LeadFilter {
  source: string;
  brand: string;
}

export const filterLeads = (data: NgData, f: LeadFilter): NgLead[] =>
  (data.leads || []).filter(
    (l) => (f.source === "all" || l.source === f.source) && (f.brand === "all" || l.brandId === f.brand),
  );

export interface LeadKpis {
  born: number;
  bornDelta: number | null;
  won: number;
  wonDelta: number | null;
  wonValue: number;
  closed: number;
  conversion: number | null;
  open: number;
  pipeline: number;
  pipelineRaw: number;
  otherCurrency: number;
  due: number;
  late: number;
}

const delta = (now: number, before: number): number | null => (before > 0 ? (now - before) / before : null);

export function leadKpis(list: NgLead[], period: NgPeriod, base: string, today = todayIso()): LeadKpis {
  const r = periodRange(period, today);
  const born = list.filter((l) => within(createdDay(l), r));
  const bornBefore = r.prev ? list.filter((l) => within(createdDay(l), r.prev as { from: string; to: string })).length : 0;
  const wonDay = (l: NgLead) => (l.wonAt ? localDay(l.wonAt) : "");
  const won = list.filter((l) => l.stage === "won" && within(wonDay(l), r));
  const wonBefore = r.prev
    ? list.filter((l) => l.stage === "won" && within(wonDay(l), r.prev as { from: string; to: string })).length
    : 0;
  const lost = list.filter((l) => l.stage === "lost" && within(l.lostAt ? localDay(l.lostAt) : "", r));
  const open = list.filter(isOpenLead);
  const weighted = sumLeadValues(open, base, true);
  const raw = sumLeadValues(open, base);
  const closed = won.length + lost.length;
  const due = list.filter((l) => isDue(l, today));
  return {
    born: born.length,
    bornDelta: r.prev ? delta(born.length, bornBefore) : null,
    won: won.length,
    wonDelta: r.prev ? delta(won.length, wonBefore) : null,
    wonValue: sumLeadValues(won, base).sum,
    closed,
    conversion: closed ? won.length / closed : null,
    open: open.length,
    pipeline: weighted.sum,
    pipelineRaw: raw.sum,
    otherCurrency: weighted.other,
    due: due.length,
    late: due.filter((l) => String(l.nextAt) < today).length,
  };
}

export interface LeadBar {
  key: string;
  label: string;
  value: number;
  color: string;
  note?: string;
  icon?: PortalIconName;
}

export interface LeadAnalysis {
  born: number;
  funnel: LeadBar[];
  bySource: LeadBar[];
  byBrand: LeadBar[];
  reasons: LeadBar[];
  lost: number;
  avgDaysToWin: number | null;
  perMonth: { month: string; born: number; won: number }[];
  campaigns: { id: string; name: string; color: string; leads: number; won: number; wonValue: number; cpl: number | null; currency: string }[];
}

const pct = (a: number, b: number): string => (b ? `${Math.round((a / b) * 100)} %` : "—");

export function leadAnalysis(
  data: NgData,
  list: NgLead[],
  period: NgPeriod,
  base: string,
  today = todayIso(),
): LeadAnalysis {
  const r = periodRange(period, today);
  const born = list.filter((l) => within(createdDay(l), r));
  const won = list.filter((l) => l.stage === "won" && within(l.wonAt ? localDay(l.wonAt) : "", r));
  const lost = list.filter((l) => l.stage === "lost" && within(l.lostAt ? localDay(l.lostAt) : "", r));

  // Embudo: de los que llegaron en el periodo, cuántos alcanzaron cada etapa.
  const funnel: LeadBar[] = [...OPEN_STAGES, "won" as NgLeadStage].map((s, i) => ({
    key: s,
    label: LEAD_STAGES[s].label,
    color: LEAD_STAGES[s].color,
    value: born.filter((l) => reached(l) >= i).length,
  }));
  for (const f of funnel) f.note = pct(f.value, funnel[0].value);

  const group = (keyOf: (l: NgLead) => string, labelOf: (k: string) => string, colorOf: (k: string) => string, iconOf?: (k: string) => PortalIconName): LeadBar[] => {
    const map = new Map<string, NgLead[]>();
    for (const l of born) {
      const k = keyOf(l);
      if (!map.has(k)) map.set(k, []);
      map.get(k)?.push(l);
    }
    return [...map.entries()]
      .map(([k, items]) => {
        const w = items.filter((l) => l.stage === "won").length;
        const closed = items.filter((l) => l.stage === "won" || l.stage === "lost").length;
        return {
          key: k || "none",
          label: labelOf(k),
          value: items.length,
          color: colorOf(k),
          icon: iconOf?.(k),
          note: closed ? `${pct(w, closed)} ganados` : "Sin cerrar",
        };
      })
      .sort((a, b) => b.value - a.value);
  };
  const bySource = group(
    (l) => l.source || "other",
    (k) => LEAD_SOURCES[k]?.label || "Otro",
    (k) => LEAD_SOURCES[k]?.color || LEAD_SOURCES.other.color,
    (k) => LEAD_SOURCES[k]?.icon || "ellipsis",
  );
  const byBrand = group(
    (l) => l.brandId || "",
    (k) => data.brands.find((b) => b.id === k)?.name || "Sin marca",
    (k) => brandColor(data.brands.find((b) => b.id === k)),
  );

  const reasonMap = new Map<string, number>();
  for (const l of lost) reasonMap.set(l.lostReason || "Sin motivo", (reasonMap.get(l.lostReason || "Sin motivo") || 0) + 1);
  const reasons: LeadBar[] = [...reasonMap.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([label, value]) => ({ key: label, label, value, color: LEAD_STAGES.lost.color, note: pct(value, lost.length) }));

  const winDays = won.map((l) => daysBetween(createdDay(l), localDay(String(l.wonAt)))).filter((d) => d >= 0);
  const avgDaysToWin = winDays.length ? Math.round(winDays.reduce((s, d) => s + d, 0) / winDays.length) : null;

  // Leads por mes: los últimos seis, nuevos y ganados.
  const months: string[] = [];
  const m0 = new Date(`${today.slice(0, 7)}-15T12:00:00`);
  m0.setMonth(m0.getMonth() - 5);
  for (let i = 0; i < 6; i++) {
    months.push(`${m0.getFullYear()}-${String(m0.getMonth() + 1).padStart(2, "0")}`);
    m0.setMonth(m0.getMonth() + 1);
  }
  const perMonth = months.map((month) => ({
    month,
    born: list.filter((l) => createdDay(l).slice(0, 7) === month).length,
    won: list.filter((l) => l.stage === "won" && l.wonAt && localDay(l.wonAt).slice(0, 7) === month).length,
  }));

  // Campañas: leads, ganados y lo que costó cada lead (con lo gastado o, si falta, el presupuesto).
  const campaigns = (data.campaigns || [])
    .map((c) => {
      const items = list.filter((l) => l.campaignId === c.id);
      const w = items.filter((l) => l.stage === "won");
      const spent = Number(c.spent) || Number(c.budget) || 0;
      return {
        id: c.id,
        name: c.name || "Campaña",
        color: c.color || "#8a9096",
        leads: items.length,
        won: w.length,
        wonValue: sumLeadValues(w, base).sum,
        cpl: items.length && spent ? spent / items.length : null,
        currency: c.currency || base,
      };
    })
    .filter((x) => x.leads || x.cpl != null);

  return { born: born.length, funnel, bySource, byBrand, reasons, lost: lost.length, avgDaysToWin, perMonth, campaigns };
}
