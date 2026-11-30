// Agenda: el modelo de eventos y las cuentas de fechas y de colocación.
//
// Fechas locales con Date (sin zona: el teléfono manda). Semanas de lunes a
// domingo, como en el resto del portal.

import type { PortalIconName } from "@/components/PortalIcon";

export type AgendaView = "day" | "week" | "month";

export interface AgendaEvent {
  id: string;
  title: string;
  start: Date;
  end: Date;
  allDay?: boolean;
  color: string;
  /** No se mueve ni se estira (solo se abre). */
  readOnly?: boolean;
  /** Se mueve pero no se estira (p. ej. una publicación: no tiene duración). */
  noResize?: boolean;
  /** «unconfirmed» se dibuja con borde discontinuo (p. ej. una reunión pedida). */
  status?: "confirmed" | "unconfirmed";
  subtitle?: string;
  icon?: PortalIconName;
  /** Lo que la pantalla necesita para abrirlo o guardarlo. */
  kind: string;
  refId: string;
}

export const DAY_MS = 86_400_000;
const MONTHS = [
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
const MONTHS_SHORT = [
  "ene",
  "feb",
  "mar",
  "abr",
  "may",
  "jun",
  "jul",
  "ago",
  "sept",
  "oct",
  "nov",
  "dic",
];
const WEEKDAYS = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
export const WEEK_LETTERS = ["L", "M", "X", "J", "V", "S", "D"];
export const WEEK_SHORT = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];

const cap = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1);

export function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}
export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, d.getHours(), d.getMinutes());
}
export function addMinutes(d: Date, n: number): Date {
  return new Date(d.getTime() + n * 60_000);
}
/** Mismo día del mes siguiente (o el último si no existe: 31 → 30). */
export function addMonths(d: Date, n: number): Date {
  const target = new Date(d.getFullYear(), d.getMonth() + n, 1);
  const last = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate();
  return new Date(target.getFullYear(), target.getMonth(), Math.min(d.getDate(), last));
}
/** Lunes de la semana. */
export function startOfWeek(d: Date): Date {
  const s = startOfDay(d);
  return addDays(s, -((s.getDay() + 6) % 7));
}
export const sameDay = (a: Date, b: Date): boolean =>
  a.getFullYear() === b.getFullYear() &&
  a.getMonth() === b.getMonth() &&
  a.getDate() === b.getDate();
export const dayKey = (d: Date): string =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
export const minutesOfDay = (d: Date): number => d.getHours() * 60 + d.getMinutes();

/** "2026-11-30" + "10:30" → Date local. */
export function fromDayTime(day: string, time?: string | null): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(day || "");
  if (!m) return null;
  const t = /^(\d{1,2}):(\d{2})/.exec(time || "");
  return new Date(
    Number(m[1]),
    Number(m[2]) - 1,
    Number(m[3]),
    t ? Number(t[1]) : 0,
    t ? Number(t[2]) : 0
  );
}
export const hhmm = (d: Date): string =>
  `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** Las semanas del mes (lunes a domingo), con los días de los meses vecinos. */
export function monthWeeks(d: Date, fixedSix = false): Date[][] {
  const first = new Date(d.getFullYear(), d.getMonth(), 1);
  const start = startOfWeek(first);
  const weeks: Date[][] = [];
  for (let w = 0; w < 6; w++) {
    const row = Array.from({ length: 7 }, (_, i) => addDays(start, w * 7 + i));
    if (!fixedSix && w > 3 && row[0].getMonth() !== d.getMonth()) break;
    weeks.push(row);
  }
  return weeks;
}

/** Los días que muestra una página. */
export function pageDays(view: AgendaView, d: Date): Date[] {
  if (view === "day") return [startOfDay(d)];
  if (view === "week") {
    const s = startOfWeek(d);
    return Array.from({ length: 7 }, (_, i) => addDays(s, i));
  }
  return monthWeeks(d, true).flat();
}

/** Un paso adelante o atrás según la vista. */
export function shiftDate(view: AgendaView, d: Date, dir: number): Date {
  if (view === "day") return addDays(startOfDay(d), dir);
  if (view === "week") return addDays(startOfDay(d), dir * 7);
  return addMonths(startOfDay(d), dir);
}

export function heading(view: AgendaView, d: Date): string {
  if (view === "day")
    return `${cap(WEEKDAYS[d.getDay()])}, ${d.getDate()} de ${MONTHS[d.getMonth()]}`;
  if (view === "week") {
    const s = startOfWeek(d);
    const e = addDays(s, 6);
    return s.getMonth() === e.getMonth()
      ? `${s.getDate()} – ${e.getDate()} de ${MONTHS[e.getMonth()]}`
      : `${s.getDate()} ${MONTHS_SHORT[s.getMonth()]} – ${e.getDate()} ${MONTHS_SHORT[e.getMonth()]}`;
  }
  return `${cap(MONTHS[d.getMonth()])} ${d.getFullYear()}`;
}
export const monthTitle = (d: Date): string => `${cap(MONTHS[d.getMonth()])} ${d.getFullYear()}`;
export const timeRange = (e: AgendaEvent): string =>
  e.allDay ? "Todo el día" : `${hhmm(e.start)} – ${hhmm(e.end)}`;

// ── Colocación ──

const overlaps = (e: AgendaEvent, from: Date, to: Date): boolean => e.start < to && e.end > from;

/** Eventos con hora que tocan un día (los de todo el día van aparte). */
export function timedOn(events: AgendaEvent[], day: Date): AgendaEvent[] {
  const from = startOfDay(day);
  const to = addDays(from, 1);
  return events.filter((e) => !e.allDay && overlaps(e, from, to));
}

export interface Placed {
  event: AgendaEvent;
  /** Minutos desde las 00:00 de ese día (recortados al día). */
  startMin: number;
  endMin: number;
  col: number;
  cols: number;
}

/** Columnas para los que se solapan (como un calendario de escritorio). */
export function layoutDay(events: AgendaEvent[], day: Date): Placed[] {
  const from = startOfDay(day).getTime();
  const items = timedOn(events, day)
    .map((event) => ({
      event,
      startMin: Math.max(0, (event.start.getTime() - from) / 60_000),
      endMin: Math.min(24 * 60, (event.end.getTime() - from) / 60_000),
    }))
    .sort((a, b) => a.startMin - b.startMin || b.endMin - a.endMin);
  const out: Placed[] = [];
  let cluster: Placed[] = [];
  let clusterEnd = -1;
  const flush = () => {
    const cols = Math.max(1, ...cluster.map((p) => p.col + 1));
    for (const p of cluster) p.cols = cols;
    out.push(...cluster);
    cluster = [];
  };
  for (const it of items) {
    const end = Math.max(it.endMin, it.startMin + 15);
    if (cluster.length && it.startMin >= clusterEnd) flush();
    const used = new Set(
      cluster.filter((p) => Math.max(p.endMin, p.startMin + 15) > it.startMin).map((p) => p.col)
    );
    let col = 0;
    while (used.has(col)) col++;
    cluster.push({ ...it, col, cols: 1 });
    clusterEnd = Math.max(clusterEnd, end);
  }
  if (cluster.length) flush();
  return out;
}

export interface Bar {
  event: AgendaEvent;
  /** Índice del primer día visible y cuántos ocupa dentro de la fila. */
  from: number;
  span: number;
  lane: number;
}

/** Barras de todo el día (o de varios días) apiladas en carriles sobre una fila de días. */
export function barsFor(events: AgendaEvent[], days: Date[], onlyAllDay = true): Bar[] {
  if (!days.length) return [];
  const first = startOfDay(days[0]);
  const last = addDays(startOfDay(days[days.length - 1]), 1);
  const list = events
    .filter(
      (e) =>
        (onlyAllDay ? e.allDay : e.allDay || e.end.getTime() - e.start.getTime() >= DAY_MS) &&
        overlaps(e, first, last)
    )
    .sort((a, b) => a.start.getTime() - b.start.getTime() || b.end.getTime() - a.end.getTime());
  const lanes: number[] = [];
  const bars: Bar[] = [];
  for (const e of list) {
    const from = Math.max(
      0,
      Math.floor((startOfDay(e.start).getTime() - first.getTime()) / DAY_MS)
    );
    // El fin es exclusivo: un evento de un día termina a las 00:00 del siguiente.
    const endDay =
      e.end.getTime() > startOfDay(e.end).getTime()
        ? addDays(startOfDay(e.end), 1)
        : startOfDay(e.end);
    const to = Math.min(
      days.length,
      Math.round(
        (Math.max(endDay.getTime(), startOfDay(e.start).getTime() + DAY_MS) - first.getTime()) /
          DAY_MS
      )
    );
    const span = Math.max(1, to - from);
    let lane = 0;
    while (lanes[lane] !== undefined && lanes[lane] > from) lane++;
    lanes[lane] = from + span;
    bars.push({ event: e, from, span, lane });
  }
  return bars;
}

/** Días que tienen algo (para los puntos del calendario). */
export function busyDays(events: AgendaEvent[]): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const e of events) {
    let d = startOfDay(e.start);
    const end = e.allDay ? e.end : addMinutes(e.end, -1);
    let guard = 0;
    while (d <= end && guard < 62) {
      const k = dayKey(d);
      const list = out.get(k) || [];
      if (list.length < 3 && !list.includes(e.color)) list.push(e.color);
      out.set(k, list);
      d = addDays(d, 1);
      guard++;
    }
  }
  return out;
}

export const snapMinutes = (min: number, step = 15): number => Math.round(min / step) * step;
