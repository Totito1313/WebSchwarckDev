// Calendario de la empresa: todo lo de Negocio que tiene fecha, como eventos de la
// agenda. Lo usan la sección Calendario y el resumen de cada mañana (avisos.ts).

import { addDays, addMinutes, dayKey, fromDayTime, startOfDay } from "./agenda";
import type { AgendaEvent } from "./agenda";
import { todayIso } from "./format";
import { DOC_WORD, docCustomerName, docStatus, docTotals, ngMoney, pubOf } from "./negocio-calc";
import { leadName } from "./negocio-leads";
import type { NgData } from "./negocio-types";

export type BusinessKind = "cobro" | "tarea" | "lead" | "proyecto" | "publicacion" | "campana";

export const BUSINESS_KINDS: { id: BusinessKind; label: string; color: string }[] = [
  { id: "cobro", label: "Cobros", color: "#34c759" },
  { id: "tarea", label: "Tareas", color: "#387aff" },
  { id: "lead", label: "Seguimientos", color: "#ff9800" },
  { id: "proyecto", label: "Entregas", color: "#7c4dff" },
  { id: "publicacion", label: "Publicaciones", color: "#e1306c" },
  { id: "campana", label: "Campañas", color: "#00b8d4" },
];
const COLOR = Object.fromEntries(BUSINESS_KINDS.map((k) => [k.id, k.color])) as Record<BusinessKind, string>;

const LATE = "#ff3b30";
const OPEN_LEAD = (stage: string): boolean => stage !== "won" && stage !== "lost";

export function businessEvents(data: NgData | null, today = todayIso()): AgendaEvent[] {
  if (!data) return [];
  const out: AgendaEvent[] = [];
  const base = data.settings.currency || "USD";

  const allDay = (kind: BusinessKind, refId: string, day: string, title: string, more: Partial<AgendaEvent> = {}) => {
    const start = fromDayTime(day);
    if (!start) return;
    out.push({
      id: `${kind}-${refId}-${day}`,
      kind,
      refId,
      title,
      start,
      end: addMinutes(start, 24 * 60),
      allDay: true,
      color: COLOR[kind],
      readOnly: true,
      ...more,
    });
  };

  for (const doc of data.docs) {
    if (doc.type === "receipt" || doc.status === "draft" || doc.status === "void") continue;
    const st = docStatus(doc, today, pubOf(doc, data));
    const who = docCustomerName(doc, data);
    if (doc.type === "invoice" && doc.dueDate && ["pending", "partial", "overdue", "sent", "viewed"].includes(st)) {
      const t = docTotals(doc);
      allDay("cobro", doc.id, doc.dueDate, `Cobrar ${ngMoney(t.due > 0 ? t.due : t.total, doc.currency || base)} · ${who}`, {
        color: doc.dueDate < today ? LATE : COLOR.cobro,
        subtitle: doc.number,
        icon: "circle-dollar",
      });
    } else if ((doc.type === "quote" || doc.type === "proposal") && doc.validUntil && ["sent", "viewed", "open", "pending"].includes(st)) {
      allDay("cobro", doc.id, doc.validUntil, `Vence ${(DOC_WORD[doc.type] || "documento").toLowerCase()} · ${who}`, {
        status: "unconfirmed",
        subtitle: doc.number,
        icon: "file-text",
      });
    }
  }

  for (const t of data.tasks) {
    if (!t.dueDate || t.status === "done") continue;
    allDay("tarea", t.id, t.dueDate, t.title || "Tarea", {
      color: t.dueDate < today ? LATE : COLOR.tarea,
      icon: "list-check",
      // Cambiar el día de una tarea es solo cambiar su fecha de entrega.
      readOnly: false,
      noResize: true,
    });
  }

  for (const l of data.leads) {
    if (!l.nextAt || !OPEN_LEAD(String(l.stage))) continue;
    allDay("lead", l.id, l.nextAt, `${leadName(l)}${l.nextNote ? `: ${l.nextNote}` : ""}`, {
      color: l.nextAt < today ? LATE : COLOR.lead,
      icon: "funnel",
    });
  }

  for (const p of data.projects) {
    if (!p.dueDate || p.status === "completed") continue;
    allDay("proyecto", p.id, p.dueDate, `Entregar ${p.name}`, {
      color: p.dueDate < today ? LATE : COLOR.proyecto,
      icon: "folder",
    });
  }

  for (const p of data.posts) {
    if (!p.date) continue;
    const brand = data.brands.find((b) => b.id === p.brandId)?.name;
    const title = `${p.title || "Publicación"}${brand ? ` · ${brand}` : ""}`;
    const start = p.time ? fromDayTime(p.date, p.time) : null;
    const status = p.status === "idea" ? "unconfirmed" : "confirmed";
    if (start) {
      out.push({ id: `publicacion-${p.id}`, kind: "publicacion", refId: p.id, title, start, end: addMinutes(start, 30), color: COLOR.publicacion, status, readOnly: true, icon: "megaphone" });
    } else allDay("publicacion", p.id, p.date, title, { status, icon: "megaphone" });
  }

  for (const c of data.campaigns) {
    if (!c.start) continue;
    const from = fromDayTime(c.start);
    const to = fromDayTime(c.end || c.start);
    if (!from || !to || to < from) continue;
    out.push({ id: `campana-${c.id}`, kind: "campana", refId: c.id, title: `Campaña: ${c.name}`, start: from, end: addDays(to, 1), allDay: true, color: c.color || COLOR.campana, readOnly: true, icon: "megaphone" });
  }
  return out;
}

export interface DaySummary {
  day: string;
  count: number;
  title: string;
  lines: string[];
}

/**
 * Lo que hay cada día, de hoy en adelante, para el aviso de la mañana. Lo atrasado se
 * cuenta solo en el primer día: si no, se repetiría en todos.
 */
export function daySummaries(data: NgData | null, days = 7, from = new Date()): DaySummary[] {
  const events = businessEvents(data).filter((e) => e.kind !== "campana");
  const first = startOfDay(from);
  const out: DaySummary[] = [];
  for (let i = 0; i < days; i++) {
    const d = addDays(first, i);
    const key = dayKey(d);
    const mine = events.filter((e) => dayKey(e.start) === key);
    const late = i === 0 ? events.filter((e) => e.color === LATE && dayKey(e.start) < key).length : 0;
    const count = mine.length + late;
    if (!count) continue;
    const lines = mine.slice(0, 4).map((e) => e.title);
    if (mine.length > 4) lines.push(`Y ${mine.length - 4} más`);
    if (late) lines.push(late === 1 ? "1 cosa atrasada" : `${late} cosas atrasadas`);
    out.push({ day: key, count, title: count === 1 ? "Hoy tienes 1 cosa" : `Hoy tienes ${count} cosas`, lines });
  }
  return out;
}
