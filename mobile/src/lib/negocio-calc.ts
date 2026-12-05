// Cuentas de Negocio: las mismas reglas que src/negocio-core.js, negocio-work.js y
// negocio-gastos.js de la web, para que el teléfono y el panel den las mismas cifras.

import type { SemanticTone } from "./format";
import { addDaysIso, formatShortDate, todayIso } from "./format";
import type {
  NgData,
  NgDoc,
  NgDocItem,
  NgDocPub,
  NgExpense,
  NgPayment,
  NgProject,
  NgTask,
  NgTimeEntry,
} from "./negocio-types";

// ── Identificadores y fechas ──

export function ngUid(): string {
  const rand = () => Math.random().toString(36).slice(2, 10);
  return `m${Date.now().toString(36)}${rand()}${rand()}`.slice(0, 28);
}

export const nowIso = (): string => new Date().toISOString();

export const round2 = (n: number): number => Math.round((Number(n) || 0) * 100) / 100;

// ── Monedas ──

export const NG_CURRENCIES: Record<string, { label: string; sign: string; after?: boolean }> = {
  USD: { label: "Dólares", sign: "$" },
  EUR: { label: "Euros", sign: "€" },
  USDT: { label: "USDT", sign: "USDT", after: true },
  VES: { label: "Bolívares", sign: "Bs" },
};
export const NG_CURRENCY_CODES = Object.keys(NG_CURRENCIES);

const STRENGTH: Record<string, number> = { EUR: 4, USD: 3, USDT: 2, VES: 1 };
export const strongest = (a: string, b: string): string =>
  (STRENGTH[a] || 0) >= (STRENGTH[b] || 0) ? a : b;
export const unitName = (code: string): string => (code === "VES" ? "Bs" : code);

/** Convierte con una tasa escrita como "1 [más fuerte] = tasa [más débil]". */
export function convert(amount: number, from: string, to: string, rate?: number): number | null {
  if (from === to) return amount;
  if (!(Number(rate) > 0)) return null;
  return strongest(from, to) === from ? amount * Number(rate) : amount / Number(rate);
}

function groupThousands(int: string): string {
  return int.replace(/\B(?=(\d{3})+(?!\d))/g, ".");
}

/** Importe con dos decimales al estilo de Venezuela: 1.234,56. */
export function amountText(value: number): string {
  const n = Math.abs(Number(value) || 0);
  const [int, dec] = n.toFixed(2).split(".");
  return `${groupThousands(int)},${dec}`;
}

/** Importe con su moneda: $1.234,56 · 1.234,56 USDT · Bs 1.234,56. */
export function ngMoney(value: number, code = "USD"): string {
  const c = NG_CURRENCIES[code] || { sign: code, after: true };
  const n = amountText(value);
  const text = c.after ? `${n} ${c.sign}` : c.sign.length > 1 ? `${c.sign} ${n}` : `${c.sign}${n}`;
  return value < -0.004 ? `−${text}` : text;
}

/** Cifra corta para KPIs: $12,4k. */
export function ngMoneyShort(value: number, code = "USD"): string {
  const v = Math.abs(Number(value) || 0);
  const c = NG_CURRENCIES[code] || { sign: code, after: true };
  let body: string;
  if (v >= 1_000_000) body = `${(v / 1_000_000).toFixed(1).replace(".", ",")}M`;
  else if (v >= 10_000) body = `${(v / 1000).toFixed(1).replace(".", ",")}k`;
  else body = groupThousands(String(Math.round(v)));
  const text = c.after ? `${body} ${c.sign}` : c.sign.length > 1 ? `${c.sign} ${body}` : `${c.sign}${body}`;
  return value < -0.004 ? `−${text}` : text;
}

/** Lee "1.234,56", "1234.56", "1234,5" o "1.234" (mil). */
export function parseAmount(text: string): number {
  const raw = String(text || "").trim().replace(/\s/g, "").replace(/[^\d.,-]/g, "");
  if (!raw) return 0;
  const lastComma = raw.lastIndexOf(",");
  const lastDot = raw.lastIndexOf(".");
  let normalized: string;
  if (lastComma > lastDot) {
    normalized = raw.replace(/\./g, "").replace(",", ".");
  } else if (lastDot > lastComma) {
    const decimals = raw.length - lastDot - 1;
    // "1.234" con tres cifras tras el punto es mil; "12.5" es decimal.
    normalized = lastComma === -1 && decimals === 3 && raw.split(".").length === 2
      ? raw.replace(/\./g, "")
      : raw.replace(/,/g, "");
  } else {
    normalized = raw;
  }
  const n = Number(normalized);
  return Number.isFinite(n) ? n : 0;
}

// ── Duraciones ──

export function durationText(minutes: number): string {
  const total = Math.round(minutes || 0);
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (!h) return `${m} min`;
  return m ? `${h} h ${m} min` : `${h} h`;
}

/** Cronómetro: "04:09" o "1:02:03". */
export function clockText(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** Lee "1:30", "1,5" (horas), "90 min", "2 h" o "1 h 15 min". Devuelve minutos. */
export function parseDuration(text: string): number {
  const t = String(text || "").trim().toLowerCase();
  if (!t) return 0;
  const clock = /^(\d{1,3}):(\d{1,2})$/.exec(t);
  if (clock) return Number(clock[1]) * 60 + Number(clock[2]);
  const hm = /^(?:(\d+(?:[.,]\d+)?)\s*h)?\s*(?:(\d+)\s*(?:m|min))?$/.exec(t);
  if (hm && (hm[1] || hm[2])) {
    return Math.round(Number((hm[1] || "0").replace(",", ".")) * 60 + Number(hm[2] || 0));
  }
  const n = Number(t.replace(",", "."));
  return Number.isFinite(n) ? Math.round(n * 60) : 0;
}

// ── Periodos ──

export type NgPeriod = "30d" | "month" | "year" | "all";

export const NG_PERIODS: { id: NgPeriod; label: string }[] = [
  { id: "30d", label: "30 días" },
  { id: "month", label: "Este mes" },
  { id: "year", label: "Este año" },
  { id: "all", label: "Todo" },
];

export const PREV_TEXT: Record<NgPeriod, string> = {
  "30d": "vs. 30 días previos",
  month: "vs. el mes pasado",
  year: "vs. el año pasado",
  all: "",
};

export interface NgRange {
  from: string;
  to: string;
  prev: { from: string; to: string } | null;
}

export function periodRange(p: NgPeriod, today = todayIso()): NgRange {
  if (p === "all") return { from: "0000-01-01", to: "9999-12-31", prev: null };
  if (p === "year") {
    const y = Number(today.slice(0, 4));
    return {
      from: `${y}-01-01`,
      to: today,
      prev: { from: `${y - 1}-01-01`, to: `${y - 1}${today.slice(4)}` },
    };
  }
  if (p === "month") {
    const from = `${today.slice(0, 7)}-01`;
    const lastPrev = addDaysIso(from, -1);
    const sameDay = `${lastPrev.slice(0, 7)}${today.slice(7)}`;
    return {
      from,
      to: today,
      prev: { from: `${lastPrev.slice(0, 7)}-01`, to: sameDay < lastPrev ? sameDay : lastPrev },
    };
  }
  return {
    from: addDaysIso(today, -29),
    to: today,
    prev: { from: addDaysIso(today, -59), to: addDaysIso(today, -30) },
  };
}

export const within = (iso: string | undefined | null, r: { from: string; to: string }): boolean =>
  Boolean(iso) && String(iso).slice(0, 10) >= r.from && String(iso).slice(0, 10) <= r.to;

/** Variación entre dos cifras; null si antes no había nada con qué comparar. */
export const change = (now: number, before: number): number | null =>
  before > 0 ? (now - before) / before : null;

// ── Documentos ──

export const DOC_WORD: Record<string, string> = {
  invoice: "Factura",
  quote: "Cotización",
  receipt: "Recibo",
  proposal: "Propuesta",
};

export const DOC_WORD_PLURAL: Record<string, string> = {
  invoice: "Facturas",
  quote: "Cotizaciones",
  receipt: "Recibos",
  proposal: "Propuestas",
};

export const DOC_TYPE_COLOR: Record<string, string> = {
  invoice: "#387aff",
  quote: "#9c27b0",
  proposal: "#00b8d4",
  receipt: "#34c759",
};

export const NG_DOC_STATUS: Record<string, { label: string; tone: SemanticTone }> = {
  draft: { label: "Borrador", tone: "default" },
  pending: { label: "Pendiente", tone: "warning" },
  partial: { label: "Pago parcial", tone: "blue" },
  overdue: { label: "Vencida", tone: "danger" },
  paid: { label: "Pagada", tone: "success" },
  void: { label: "Anulada", tone: "default" },
  sent: { label: "Enviada", tone: "blue" },
  viewed: { label: "Vista", tone: "purple" },
  accepted: { label: "Aceptada", tone: "success" },
  declined: { label: "Rechazada", tone: "danger" },
  expired: { label: "Caducada", tone: "warning" },
  issued: { label: "Emitido", tone: "accent" },
};

export interface NgTotals {
  subtotal: number;
  discount: number;
  base: number;
  tax: number;
  withholding: number;
  shipping: number;
  total: number;
  paid: number;
  due: number;
}

export function docTotals(doc: NgDoc): NgTotals {
  const items = doc.items || [];
  const subtotal = round2(
    items.reduce((s, it) => s + (Number(it.qty) || 0) * (Number(it.price) || 0), 0),
  );
  const discount = doc.discount
    ? round2(
        doc.discount.type === "amount"
          ? Number(doc.discount.value) || 0
          : (subtotal * (Number(doc.discount.value) || 0)) / 100,
      )
    : 0;
  const base = round2(subtotal - discount);
  const tax = doc.tax ? round2((base * (Number(doc.tax.rate) || 0)) / 100) : 0;
  const withholding = doc.withholding
    ? round2(
        ((doc.withholding.on === "tax" ? tax : base) * (Number(doc.withholding.rate) || 0)) / 100,
      )
    : 0;
  const shipping = doc.shipping ? round2(Number(doc.shipping.amount) || 0) : 0;
  const total = round2(base + tax - withholding + shipping);
  const paid = round2((doc.payments || []).reduce((s, p) => s + (Number(p.amount) || 0), 0));
  return { subtotal, discount, base, tax, withholding, shipping, total, paid, due: round2(Math.max(0, total - paid)) };
}

const SIGNABLE = ["quote", "proposal"];
export const isSignable = (doc: NgDoc): boolean => SIGNABLE.includes(String(doc.type));

/** Estado del enlace público (/documento/#token) de un documento, si existe. */
export const pubOf = (doc: NgDoc, data?: NgData | null): NgDocPub | null =>
  data?.pub?.[doc.id] || null;

/** Firmado por el cliente: su contenido ya no debe modificarse. */
export const isDocLocked = (doc: NgDoc, data?: NgData | null): boolean =>
  isSignable(doc) && Boolean(pubOf(doc, data)?.acceptedAt || doc.status === "accepted");

/** Estado que se ve: lo guardado más respuestas del enlace público (`pub`), pagos y fechas. */
export function docStatus(doc: NgDoc, today = todayIso(), pub?: NgDocPub | null): string {
  if (doc.type === "receipt") return "issued";
  if (isSignable(doc)) {
    // Lo que respondió el cliente en /documento/#token manda sobre lo marcado a mano.
    if (pub?.acceptedAt) return "accepted";
    if (pub?.declinedAt) return "declined";
    if (["draft", "void", "accepted", "declined"].includes(doc.status)) return doc.status;
    if (doc.validUntil && doc.validUntil < today) return "expired";
    return pub?.viewedAt || doc.status === "viewed" ? "viewed" : "sent";
  }
  if (doc.status === "draft" || doc.status === "void") return doc.status;
  const t = docTotals(doc);
  if (t.total > 0 && t.paid >= t.total - 0.005) return "paid";
  if (doc.dueDate && doc.dueDate < today) return "overdue";
  return t.paid > 0 ? "partial" : "pending";
}

/** Cuenta para los informes: ni recibos, ni borradores, ni anuladas. */
export const docCounts = (doc: NgDoc): boolean =>
  doc.type !== "receipt" && doc.status !== "draft" && doc.status !== "void";

/** Un importe del documento en la moneda principal, si se puede saber. */
export function inBase(doc: NgDoc, amount: number, base: string): number | null {
  if ((doc.currency || base) === base) return amount;
  if (doc.equiv?.currency === base) return convert(amount, doc.currency || base, base, doc.equiv.rate);
  return null;
}

/** Un pago en la moneda principal: con su tasa del día o con la equivalencia del documento. */
export function paymentBase(doc: NgDoc, p: { amount: number; rate?: number; rateBase?: string }, base: string): number | null {
  const amount = Number(p.amount) || 0;
  const cur = doc.currency || base;
  if (cur === base) return amount;
  if (Number(p.rate) > 0 && p.rateBase === base) return convert(amount, cur, base, p.rate);
  if (doc.equiv?.currency === base) return convert(amount, cur, base, doc.equiv.rate);
  return null;
}

export const docCustomerName = (doc: NgDoc, data?: NgData | null): string =>
  doc.customer?.company ||
  doc.customer?.name ||
  data?.customers.find((c) => c.id === doc.customerId)?.name ||
  "Sin cliente";

export const docTitle = (doc: NgDoc): string =>
  `${DOC_WORD[doc.type] || "Documento"} ${doc.number || "(borrador)"}`;

/** Fase 4 — F4: genera mensaje y enlace WhatsApp 1-toque USD/VES a tasa BCV (paridad con schwarck-core). */
export function buildReminderWhatsAppUrl(params: {
  customerName: string;
  phone?: string | null;
  dueUsd: number;
  bcvRate: number;
}): { message: string; url: string; dueVes: number } {
  const dueUsd = round2(params.dueUsd);
  const bcvRate = params.bcvRate > 0 ? round2(params.bcvRate) : 52.4;
  const dueVes = round2(convert(dueUsd, "USD", "VES", bcvRate) ?? 0);
  const message =
    `Hola ${params.customerName}, te compartimos tu estado de cuenta actualizado con Schwarck Developer.\n` +
    `Saldo pendiente: USD ${dueUsd.toFixed(2)} (equivalente a Bs. ${dueVes.toFixed(2)} a tasa BCV ${bcvRate.toFixed(2)}).\n` +
    `Quedamos atentos para cualquier consulta.`;
  const digits = String(params.phone || "").replace(/\D/g, "");
  const encoded = encodeURIComponent(message);
  const url = digits ? `https://wa.me/${digits}?text=${encoded}` : `https://wa.me/?text=${encoded}`;
  return { message, url, dueVes };
}

// ── Gastos ──

/** El gasto en la moneda principal, o null si está en otra moneda y no tiene tasa. */
export function expenseBase(e: NgExpense, base: string): number | null {
  const amount = Number(e.amount) || 0;
  if ((e.currency || base) === base) return amount;
  if (e.rateBase && e.rateBase !== base) return null;
  return convert(amount, e.currency, base, e.rate);
}

export function sumExpenses(expenses: NgExpense[], base: string): { sum: number; missing: number } {
  let sum = 0;
  let missing = 0;
  for (const e of expenses) {
    const v = expenseBase(e, base);
    if (v == null) missing += 1;
    else sum += v;
  }
  return { sum: round2(sum), missing };
}

export const NG_CATEGORY_COLORS: Record<string, string> = {
  cyan: "#00b8d4",
  blue: "#387aff",
  violet: "#8e5bd6",
  bs: "#f97316",
  income: "#34c759",
  usdt: "#d9a406",
  expense: "#ff3b30",
  body: "#8e8e93",
};

export const categoryColor = (color?: string): string =>
  NG_CATEGORY_COLORS[color || "body"] || NG_CATEGORY_COLORS.body;

export const DEFAULT_CATEGORIES: [string, string][] = [
  ["Software y suscripciones", "cyan"],
  ["Nube y servidores", "blue"],
  ["Equipos", "violet"],
  ["Publicidad", "bs"],
  ["Servicios profesionales", "income"],
  ["Oficina e internet", "usdt"],
  ["Impuestos y comisiones", "expense"],
  ["Otros", "body"],
];

export const RATE_SOURCES = ["BCV", "Paralelo", "Binance P2P", "Banco", "Acordada"];
export const PAY_METHODS = ["Tarjeta", "Zelle", "Pago Móvil", "Transferencia", "Binance", "Efectivo", "PayPal"];

// ── Proyectos y tareas ──

export const NG_PROJECT_STATUS: Record<string, { label: string; tone: SemanticTone; color: string }> = {
  pending: { label: "Pendiente", tone: "warning", color: "#d9a406" },
  active: { label: "En curso", tone: "blue", color: "#387aff" },
  paused: { label: "En pausa", tone: "default", color: "#8e8e93" },
  completed: { label: "Completado", tone: "success", color: "#34c759" },
};

export const NG_TASK_STATUS: Record<string, { label: string; tone: SemanticTone; color: string }> = {
  request: { label: "Solicitud", tone: "purple", color: "#8e5bd6" },
  todo: { label: "Por hacer", tone: "default", color: "#8e8e93" },
  doing: { label: "En curso", tone: "blue", color: "#387aff" },
  review: { label: "Revisión", tone: "warning", color: "#d9a406" },
  done: { label: "Hecho", tone: "success", color: "#34c759" },
};
export const NG_TASK_ORDER = ["request", "todo", "doing", "review", "done"] as const;

export const NG_PRIORITY: Record<string, { label: string; color: string }> = {
  low: { label: "Baja", color: "#00b8d4" },
  medium: { label: "Media", color: "#d9a406" },
  high: { label: "Alta", color: "#ff3b30" },
};

export const DEFAULT_STAGES = ["Arranque", "En curso", "Revisión", "Entregado"];
export const NO_PROJECT_CODE = "TAR";

const SMALL_WORDS = new Set(["Y", "E", "O", "U", "A", "AL", "DE", "DEL", "LA", "LAS", "EL", "LOS", "EN", "PARA", "POR", "CON", "UN", "UNA", "TU", "MI", "SU", "THE", "OF", "AND"]);
const plain = (s?: string): string =>
  String(s || "").normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase();

/** Clave libre a partir del nombre: iniciales de dos o tres palabras, o las tres primeras letras. */
export function codeFrom(name?: string, taken: Set<string> = new Set()): string {
  const all = plain(name).split(/[^A-Z0-9]+/).filter(Boolean);
  const strong = all.filter((w) => !SMALL_WORDS.has(w));
  const words = strong.length ? strong : all;
  let code = words.length > 1 ? words.slice(0, 3).map((w) => w[0]).join("") : (words[0] || "PRY").slice(0, 3);
  if (!/^[A-Z]/.test(code)) code = `P${code}`.slice(0, 4);
  if (code === NO_PROJECT_CODE) code = "TA";
  let out = code;
  for (let i = 2; taken.has(out); i += 1) out = `${code}${i}`;
  return out;
}

export const cleanCode = (text: string): string => plain(text).replace(/[^A-Z0-9]/g, "").slice(0, 6);

export const projectCode = (p?: NgProject | null): string => p?.code || codeFrom(p?.name);

export function taskKey(task: NgTask, data?: NgData | null): string {
  if (!task.num) return "";
  const p = task.projectId ? data?.projects.find((x) => x.id === task.projectId) : null;
  return `${p ? projectCode(p) : NO_PROJECT_CODE}-${task.num}`;
}

/** El siguiente número libre del proyecto; los de tareas que se fueron a otro no se reutilizan. */
export function nextNum(data: NgData, projectId = ""): number {
  const p = projectId ? data.projects.find((x) => x.id === projectId) : null;
  const oldCodes = Array.isArray(p?.oldCodes) ? (p?.oldCodes as string[]) : [];
  const codes = p ? [projectCode(p), ...oldCodes] : [NO_PROJECT_CODE];
  let top = 0;
  for (const t of data.tasks) {
    if ((t.projectId || "") === (projectId || "")) top = Math.max(top, Number(t.num) || 0);
    const oldKeys = Array.isArray(t.oldKeys) ? (t.oldKeys as string[]) : [];
    for (const key of oldKeys) {
      const [prefix, n] = String(key).split("-");
      if (codes.includes(prefix)) top = Math.max(top, Number(n) || 0);
    }
  }
  return top + 1;
}

/** La tarea de una clave como «CF-12», también de las viejas. */
export function findTaskByKey(data: NgData, key: string): NgTask | null {
  const m = /^([A-Z][A-Z0-9]{0,5})-(\d{1,5})$/.exec(String(key || "").trim().toUpperCase());
  if (!m) return null;
  const [, prefix, n] = m;
  const num = Number(n);
  const codesOf = (t: NgTask): string[] => {
    const p = t.projectId ? data.projects.find((x) => x.id === t.projectId) : null;
    const old = Array.isArray(p?.oldCodes) ? (p?.oldCodes as string[]) : [];
    return p ? [projectCode(p), ...old] : [NO_PROJECT_CODE];
  };
  return (
    data.tasks.find((t) => t.num === num && codesOf(t).includes(prefix)) ||
    data.tasks.find((t) => Array.isArray(t.oldKeys) && (t.oldKeys as string[]).includes(`${prefix}-${num}`)) ||
    null
  );
}

export function nextOrder(data: NgData, status: string): number {
  const orders = data.tasks.filter((t) => t.status === status).map((t) => Number(t.order) || 0);
  return (orders.length ? Math.max(...orders) : 0) + 1;
}

export function projectProgress(p: NgProject, data?: NgData | null): number {
  const stages = p.stages || [];
  if (stages.length) return Math.round((stages.filter((s) => s.done).length / stages.length) * 100);
  const tasks = (data?.tasks || []).filter((t) => t.projectId === p.id && !t.parentId);
  if (!tasks.length) return p.status === "completed" ? 100 : 0;
  return Math.round((tasks.filter((t) => t.status === "done").length / tasks.length) * 100);
}

/** Las etapas van en orden: completar una completa las anteriores y reabrirla reabre las siguientes. */
export function toggleStage(p: NgProject, index: number): NgProject {
  const stages = (p.stages || []).map((s) => ({ ...s }));
  if (!stages[index]) return p;
  const done = !stages[index].done;
  const stamp = nowIso();
  stages.forEach((s, i) => {
    if (done && i <= index && !s.done) Object.assign(s, { done: true, doneAt: stamp });
    if (!done && i >= index) Object.assign(s, { done: false, doneAt: "" });
  });
  const count = stages.filter((s) => s.done).length;
  let status = p.status;
  if (p.status !== "paused") {
    if (count === stages.length) status = "completed";
    else if (count > 0) status = "active";
    else if (p.status === "completed") status = "pending";
  }
  const next: NgProject = { ...p, stages, status };
  if (status !== p.status) {
    next.log = [
      { at: stamp, kind: "status", text: `Pasó a «${NG_PROJECT_STATUS[status]?.label || status}»` },
      ...(p.log || []),
    ].slice(0, 120);
  }
  return next;
}

export function setProjectStatus(p: NgProject, status: string): NgProject {
  const stamp = nowIso();
  const next: NgProject = { ...p, status };
  if (p.status !== status) {
    next.log = [
      { at: stamp, kind: "status", text: `Pasó a «${NG_PROJECT_STATUS[status]?.label || status}»` },
      ...(p.log || []),
    ].slice(0, 120);
  }
  if (status === "completed") {
    next.stages = (p.stages || []).map((s) => (s.done ? s : { ...s, done: true, doneAt: stamp }));
  }
  return next;
}

export function setTaskStatus(task: NgTask, status: string, data: NgData): NgTask {
  if (task.status === status) return task;
  return {
    ...task,
    status,
    order: nextOrder(data, status),
    doneAt: status === "done" ? nowIso() : "",
  };
}

export const projectName = (data: NgData | null | undefined, id?: string): string =>
  (id && data?.projects.find((p) => p.id === id)?.name) || "";

export const projectCurrency = (p: NgProject | null | undefined, data: NgData): string =>
  p?.currency || data.settings.currency || "USD";

// ── Horas ──

export function elapsedMs(e: NgTimeEntry, now = Date.now()): number {
  if (!e.running) return (Number(e.minutes) || 0) * 60000;
  return (Number(e.accMs) || 0) + (e.resumedAt ? Math.max(0, now - Date.parse(e.resumedAt)) : 0);
}

export const entryMinutes = (e: NgTimeEntry, now = Date.now()): number =>
  e.running ? elapsedMs(e, now) / 60000 : Number(e.minutes) || 0;

const isFixedTask = (t?: NgTask | null): boolean => Number(t?.value) > 0;

export function taskRate(task: NgTask, data: NgData): number {
  if (task.rate != null && String(task.rate) !== "") return Number(task.rate) || 0;
  const p = task.projectId ? data.projects.find((x) => x.id === task.projectId) : null;
  return p ? Number(p.rate) || 0 : Number(data.settings.hourlyRate) || 0;
}

export function rateOf(e: NgTimeEntry, data: NgData): number {
  if (e.rate != null && String(e.rate) !== "") return Number(e.rate) || 0;
  const task = e.taskId ? data.tasks.find((t) => t.id === e.taskId) : null;
  if (task) return taskRate(task, data);
  const p = e.projectId ? data.projects.find((x) => x.id === e.projectId) : null;
  return p ? Number(p.rate) || 0 : Number(data.settings.hourlyRate) || 0;
}

export function entryValue(e: NgTimeEntry, data: NgData): number {
  const task = e.taskId ? data.tasks.find((t) => t.id === e.taskId) : null;
  if (e.billable === false || isFixedTask(task)) return 0;
  return round2((entryMinutes(e) / 60) * rateOf(e, data));
}

export function billedDocOf(
  item: { invoiceId?: string } | null | undefined,
  data: NgData,
): NgDoc | null {
  if (!item?.invoiceId) return null;
  const doc = data.docs.find((d) => d.id === item.invoiceId) || null;
  return doc && doc.status !== "void" ? doc : null;
}

export function isUnbilled(e: NgTimeEntry, data: NgData): boolean {
  const task = e.taskId ? data.tasks.find((t) => t.id === e.taskId) : null;
  if (e.running || e.billable === false || !(Number(e.minutes) > 0) || isFixedTask(task)) return false;
  return !billedDocOf(e, data);
}

export const runningEntry = (data?: NgData | null): NgTimeEntry | null =>
  data?.time.find((e) => e.running) || null;

export interface NgProjectStats {
  tasksTotal: number;
  tasksDone: number;
  minutes: number;
  value: number;
  invoiced: number;
  progress: number;
  unbilledMinutes: number;
  unbilledTasksCount: number;
  unbilledValue: number;
}

export function projectStats(p: NgProject, data: NgData): NgProjectStats {
  const tasks = data.tasks.filter((t) => t.projectId === p.id && !t.parentId);
  const allProjectTasks = data.tasks.filter((t) => t.projectId === p.id);
  const entries = data.time.filter((e) => e.projectId === p.id);
  let minutes = 0;
  let timeValue = 0;
  let unbilledMinutes = 0;
  let unbilledValue = 0;
  for (const e of entries) {
    const m = entryMinutes(e);
    const v = entryValue(e, data);
    minutes += m;
    timeValue += v;
    if (isUnbilled(e, data)) {
      unbilledMinutes += m;
      unbilledValue += v;
    }
  }
  const fixedDone = allProjectTasks.filter((t) => t.status === "done" && isFixedTask(t));
  const fixedValue = fixedDone.reduce((s, t) => s + (Number(t.value) || 0), 0);
  const unbilledTasks = fixedDone.filter((t) => !billedDocOf(t, data));
  unbilledValue += unbilledTasks.reduce((s, t) => s + (Number(t.value) || 0), 0);
  const value = round2(timeValue + fixedValue);
  const invoiced = round2(
    data.docs
      .filter((d) => d.projectId === p.id && d.type === "invoice" && docCounts(d))
      .reduce((s, d) => s + docTotals(d).total, 0),
  );
  return {
    tasksTotal: tasks.length,
    tasksDone: tasks.filter((t) => t.status === "done").length,
    minutes: Math.round(minutes),
    value,
    invoiced,
    progress: projectProgress(p, data),
    unbilledMinutes: Math.round(unbilledMinutes),
    unbilledTasksCount: unbilledTasks.length,
    unbilledValue: round2(unbilledValue),
  };
}

// ── Facturar horas y tareas a precio fijo (como negocio-work.js) ──

export type BillPeriod = "all" | "month" | "last" | "7d" | "30d";
export type BillGroup = "task" | "day" | "entry";

export const BILL_PERIODS: { id: BillPeriod; label: string }[] = [
  { id: "all", label: "Todo lo pendiente" },
  { id: "month", label: "Este mes" },
  { id: "last", label: "El mes pasado" },
  { id: "7d", label: "Últimos 7 días" },
  { id: "30d", label: "Últimos 30 días" },
];

export function billPeriodRange(period: BillPeriod, today = todayIso()): [string, string] {
  const d = new Date(`${today}T12:00:00`);
  const iso = (x: Date) =>
    `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}-${String(x.getDate()).padStart(2, "0")}`;
  if (period === "month") return [`${today.slice(0, 7)}-01`, today];
  if (period === "last") {
    const first = new Date(d.getFullYear(), d.getMonth() - 1, 1, 12);
    const last = new Date(d.getFullYear(), d.getMonth(), 0, 12);
    return [iso(first), iso(last)];
  }
  if (period === "7d" || period === "30d") {
    d.setDate(d.getDate() - (period === "7d" ? 6 : 29));
    return [iso(d), today];
  }
  return ["", ""];
}

export function unbilledWork(
  p: NgProject,
  data: NgData,
  period: BillPeriod = "all",
  today = todayIso(),
): { entries: NgTimeEntry[]; tasks: NgTask[]; minutes: number; total: number } {
  const [from, to] = billPeriodRange(period, today);
  const entries = data.time
    .filter(
      (e) =>
        e.projectId === p.id &&
        isUnbilled(e, data) &&
        (!from || (e.date >= from && e.date <= to)),
    )
    .sort((a, b) => (a.date || "").localeCompare(b.date || "") || (a.start || "").localeCompare(b.start || ""));
  const tasks = data.tasks.filter(
    (t) => t.projectId === p.id && t.status === "done" && isFixedTask(t) && !billedDocOf(t, data),
  );
  const minutes = entries.reduce((s, e) => s + (Number(e.minutes) || 0), 0);
  const total = round2(
    entries.reduce((s, e) => s + entryValue(e, data), 0) +
      tasks.reduce((s, t) => s + (Number(t.value) || 0), 0),
  );
  return { entries, tasks, minutes: Math.round(minutes), total };
}

function rangeText(dates: string[]): string {
  const sorted = [...dates].filter(Boolean).sort();
  if (!sorted.length) return "";
  if (sorted.length < 2 || sorted[0] === sorted[sorted.length - 1]) {
    return formatShortDate(sorted[0]);
  }
  return `del ${formatShortDate(sorted[0])} al ${formatShortDate(sorted[sorted.length - 1])}`;
}

export function billLines(
  p: NgProject,
  data: NgData,
  opts: { entries: NgTimeEntry[]; tasks?: NgTask[]; group?: BillGroup },
): NgDocItem[] {
  const group = opts.group || "task";
  const taskTitle = (id?: string): string =>
    (id && data.tasks.find((t) => t.id === id)?.title?.trim()) || "";
  const groups = new Map<string, { list: NgTimeEntry[]; rate: number }>();
  for (const e of opts.entries) {
    const rate = rateOf(e, data);
    const key = group === "entry" ? e.id : `${group === "day" ? e.date : e.taskId || ""}|${rate}`;
    const existing = groups.get(key);
    if (existing) existing.list.push(e);
    else groups.set(key, { list: [e], rate });
  }
  const lines: NgDocItem[] = [];
  for (const { list, rate } of groups.values()) {
    const first = list[0];
    const mins = list.reduce((s, e) => s + (Number(e.minutes) || 0), 0);
    const notes = [...new Set(list.map((e) => e.note?.trim()).filter(Boolean))];
    let name: string;
    let detail: string;
    if (group === "day") {
      name = `Trabajo del ${formatShortDate(first.date)}`;
      detail = [...new Set(list.map((e) => taskTitle(e.taskId) || e.note?.trim()).filter(Boolean))].join(" · ");
    } else if (group === "entry") {
      name = taskTitle(first.taskId) || first.note?.trim() || `Horas de ${p.name}`;
      detail = [formatShortDate(first.date), taskTitle(first.taskId) && first.note?.trim()]
        .filter(Boolean)
        .join(" · ");
    } else {
      name = taskTitle(first.taskId) || `Horas de ${p.name || "proyecto"}`;
      detail = [rangeText(list.map((e) => e.date)), notes.join(" · ")].filter(Boolean).join(" · ");
    }
    lines.push({
      id: ngUid(),
      name,
      description: [durationText(mins), detail].filter(Boolean).join(" · ").slice(0, 600),
      qty: round2(mins / 60),
      price: rate,
    });
  }
  for (const t of opts.tasks || []) {
    lines.push({
      id: ngUid(),
      name: t.title?.trim() || "Tarea",
      description: "Tarea terminada, a precio cerrado",
      qty: 1,
      price: Number(t.value) || 0,
    });
  }
  return lines;
}

export function billWorkPlan(
  p: NgProject,
  data: NgData,
  opts: { entries: NgTimeEntry[]; tasks?: NgTask[]; group?: BillGroup },
  today = todayIso(),
): { invoice: NgDoc; updatedEntries: NgTimeEntry[]; updatedTasks: NgTask[] } {
  const invoice = newDocFor(data, "invoice", p.customerId || "", today);
  invoice.currency = projectCurrency(p, data);
  invoice.projectId = p.id;
  invoice.items = billLines(p, data, opts);
  const updatedEntries = opts.entries.map((e) => ({ ...e, invoiceId: invoice.id }));
  const updatedTasks = (opts.tasks || []).map((t) => ({ ...t, invoiceId: invoice.id }));
  return { invoice, updatedEntries, updatedTasks };
}

// ── Resumen del negocio ──

export interface NgSummary {
  invoiced: number;
  collected: number;
  receivable: number;
  overdue: number;
  overdueCount: number;
  expenses: number;
  expensesMissing: number;
  margin: number;
  prevInvoiced: number | null;
  prevCollected: number | null;
  prevExpenses: number | null;
  openQuotes: number;
  openQuotesValue: number;
  unbilledMinutes: number;
  unbilledValue: number;
}

export function businessSummary(data: NgData, period: NgPeriod, today = todayIso()): NgSummary {
  const base = data.settings.currency || "USD";
  const r = periodRange(period, today);
  const invoices = data.docs.filter((d) => d.type === "invoice" && docCounts(d));

  const invoicedIn = (range: { from: string; to: string }) =>
    round2(
      invoices
        .filter((d) => within(d.issueDate, range))
        .reduce((s, d) => s + (inBase(d, docTotals(d).total, base) ?? 0), 0),
    );
  const collectedIn = (range: { from: string; to: string }) =>
    round2(
      invoices.reduce(
        (s, d) =>
          s +
          (d.payments || [])
            .filter((p) => within(p.date, range))
            .reduce((acc, p) => acc + (paymentBase(d, p, base) ?? 0), 0),
        0,
      ),
    );
  const expensesIn = (range: { from: string; to: string }) =>
    sumExpenses(data.expenses.filter((e) => within(e.date, range)), base);

  let receivable = 0;
  let overdue = 0;
  let overdueCount = 0;
  for (const d of invoices) {
    const st = docStatus(d, today);
    if (st === "paid") continue;
    const due = inBase(d, docTotals(d).due, base) ?? 0;
    receivable += due;
    if (st === "overdue") {
      overdue += due;
      overdueCount += 1;
    }
  }

  const quotes = data.docs.filter(
    (d) => isSignable(d) && ["sent", "viewed"].includes(docStatus(d, today, data.pub?.[d.id])),
  );
  const unbilled = data.time.filter((e) => isUnbilled(e, data));
  const exp = expensesIn(r);
  const collected = collectedIn(r);

  return {
    invoiced: invoicedIn(r),
    collected,
    receivable: round2(receivable),
    overdue: round2(overdue),
    overdueCount,
    expenses: exp.sum,
    expensesMissing: exp.missing,
    margin: round2(collected - exp.sum),
    prevInvoiced: r.prev ? invoicedIn(r.prev) : null,
    prevCollected: r.prev ? collectedIn(r.prev) : null,
    prevExpenses: r.prev ? expensesIn(r.prev).sum : null,
    openQuotes: quotes.length,
    openQuotesValue: round2(quotes.reduce((s, d) => s + (inBase(d, docTotals(d).total, base) ?? 0), 0)),
    unbilledMinutes: Math.round(unbilled.reduce((s, e) => s + entryMinutes(e), 0)),
    unbilledValue: round2(unbilled.reduce((s, e) => s + entryValue(e, data), 0)),
  };
}

/** Cobrado y gastado por mes en los últimos `months` meses (para el gráfico). */
export function monthlyFlow(
  data: NgData,
  months = 6,
  today = todayIso(),
): { ym: string; collected: number; expenses: number }[] {
  const base = data.settings.currency || "USD";
  const out: { ym: string; collected: number; expenses: number }[] = [];
  const d = new Date(`${today.slice(0, 7)}-15T12:00:00`);
  for (let i = months - 1; i >= 0; i -= 1) {
    const x = new Date(d);
    x.setMonth(d.getMonth() - i);
    const ym = `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}`;
    out.push({ ym, collected: 0, expenses: 0 });
  }
  const idx = new Map(out.map((o, i) => [o.ym, i]));
  for (const doc of data.docs) {
    if (doc.type !== "invoice" || !docCounts(doc)) continue;
    for (const p of doc.payments || []) {
      const i = idx.get(String(p.date || "").slice(0, 7));
      if (i == null) continue;
      out[i].collected += paymentBase(doc, p, base) ?? 0;
    }
  }
  for (const e of data.expenses) {
    const i = idx.get(String(e.date || "").slice(0, 7));
    if (i == null) continue;
    out[i].expenses += expenseBase(e, base) ?? 0;
  }
  return out.map((o) => ({ ...o, collected: round2(o.collected), expenses: round2(o.expenses) }));
}

// ── Actividad ──

export type NgEventKind =
  | "doc"
  | "payment"
  | "task-done"
  | "task-new"
  | "stage"
  | "project"
  | "expense"
  | "time"
  | "page"
  | "lead"
  | "post"
  | "campaign";

export interface NgEvent {
  id: string;
  kind: NgEventKind;
  at: string;
  title: string;
  detail?: string;
  color: string;
  icon:
    | "file-dollar"
    | "circle-dollar"
    | "circle-check-fill"
    | "circle-xmark"
    | "eye"
    | "circle-plus"
    | "flag"
    | "briefcase"
    | "receipt"
    | "stopwatch"
    | "square-article"
    | "funnel"
    | "megaphone"
    | "rocket";
  ref?: {
    col: "docs" | "tasks" | "projects" | "expenses" | "time" | "pages" | "leads" | "posts" | "campaigns";
    id: string;
  };
}

export function buildActivity(data: NgData, limit = 120): NgEvent[] {
  const customerById = new Map(data.customers.map((c) => [c.id, c]));
  const projectById = new Map(data.projects.map((p) => [p.id, p]));
  const brandById = new Map((data.brands || []).map((b) => [b.id, b]));
  const fastBrand = (bid?: string): string => (bid ? brandById.get(bid)?.name || "" : "");
  const fastCustomer = (d: NgDoc): string => {
    const snap = d.customer?.name?.trim();
    if (snap) return snap;
    const found = d.customerId ? customerById.get(d.customerId) : undefined;
    return found?.name?.trim() || "Sin cliente";
  };
  const fastProject = (pid?: string): string => (pid ? projectById.get(pid)?.name || "" : "");
  const fastTaskKey = (t: NgTask): string => {
    if (!t.num) return "";
    const p = t.projectId ? projectById.get(t.projectId) : null;
    return `${p ? projectCode(p) : NO_PROJECT_CODE}-${t.num}`;
  };
  const base = data.settings.currency || "USD";
  const events: NgEvent[] = [];

  for (const d of data.docs) {
    if (d.createdAt) {
      events.push({
        id: `doc-${d.id}`,
        kind: "doc",
        at: d.createdAt,
        title: `${DOC_WORD[d.type] || "Documento"} ${d.number || "nueva"}`,
        detail: `${fastCustomer(d)} · ${ngMoney(docTotals(d).total, d.currency || base)}`,
        color: DOC_TYPE_COLOR[d.type] || "#387aff",
        icon: "file-dollar",
        ref: { col: "docs", id: d.id },
      });
    }
    for (const p of d.payments || []) {
      events.push({
        id: `pay-${d.id}-${p.id}`,
        kind: "payment",
        at: p.date,
        title: `Cobro de ${ngMoney(Number(p.amount) || 0, d.currency || base)}`,
        detail: `${d.number || DOC_WORD[d.type]} · ${fastCustomer(d)}${p.method ? ` · ${p.method}` : ""}`,
        color: "#34c759",
        icon: "circle-dollar",
        ref: { col: "docs", id: d.id },
      });
    }
    const pub = data.pub?.[d.id];
    if (pub?.acceptedAt) {
      events.push({
        id: `pub-acc-${d.id}`,
        kind: "doc",
        at: pub.acceptedAt,
        title: `${DOC_WORD[d.type] || "Documento"} ${d.number || ""} firmada`.trim(),
        detail: `${pub.name || fastCustomer(d)} · ${ngMoney(docTotals(d).total, d.currency || base)}`,
        color: "#34c759",
        icon: "circle-check-fill",
        ref: { col: "docs", id: d.id },
      });
    } else if (pub?.declinedAt) {
      events.push({
        id: `pub-dec-${d.id}`,
        kind: "doc",
        at: pub.declinedAt,
        title: `${DOC_WORD[d.type] || "Documento"} ${d.number || ""} rechazada`.trim(),
        detail: [fastCustomer(d), pub.reason].filter(Boolean).join(" · "),
        color: "#ff3b30",
        icon: "circle-xmark",
        ref: { col: "docs", id: d.id },
      });
    } else if (pub?.viewedAt) {
      const views = Number(pub.views) || 1;
      events.push({
        id: `pub-view-${d.id}`,
        kind: "doc",
        at: pub.viewedAt,
        title: `${DOC_WORD[d.type] || "Documento"} ${d.number || ""} vista`.trim(),
        detail: `${fastCustomer(d)} · ${views === 1 ? "1 apertura" : `${views} aperturas`}`,
        color: "#9c27b0",
        icon: "eye",
        ref: { col: "docs", id: d.id },
      });
    }
  }

  for (const t of data.tasks) {
    if (t.status === "done" && t.doneAt) {
      events.push({
        id: `taskdone-${t.id}`,
        kind: "task-done",
        at: t.doneAt,
        title: t.title || "Tarea",
        detail: `${fastTaskKey(t)}${t.projectId ? ` · ${fastProject(t.projectId)}` : ""} · completada`,
        color: "#34c759",
        icon: "circle-check-fill",
        ref: { col: "tasks", id: t.id },
      });
    } else if (t.createdAt) {
      events.push({
        id: `tasknew-${t.id}`,
        kind: "task-new",
        at: t.createdAt,
        title: t.title || "Tarea",
        detail: `${fastTaskKey(t)}${t.projectId ? ` · ${fastProject(t.projectId)}` : ""} · creada`,
        color: "#8e8e93",
        icon: "circle-plus",
        ref: { col: "tasks", id: t.id },
      });
    }
  }

  for (const p of data.projects) {
    for (const s of p.stages || []) {
      if (s.done && s.doneAt) {
        events.push({
          id: `stage-${p.id}-${s.id}`,
          kind: "stage",
          at: s.doneAt,
          title: `Etapa «${s.name}» completada`,
          detail: p.name,
          color: "#00b8d4",
          icon: "flag",
          ref: { col: "projects", id: p.id },
        });
      }
    }
    for (const l of (p.log || []).slice(0, 10)) {
      events.push({
        id: `plog-${p.id}-${l.at}`,
        kind: "project",
        at: l.at,
        title: p.name,
        detail: l.text,
        color: NG_PROJECT_STATUS[p.status]?.color || "#387aff",
        icon: "briefcase",
        ref: { col: "projects", id: p.id },
      });
    }
  }

  for (const e of data.expenses) {
    events.push({
      id: `exp-${e.id}`,
      kind: "expense",
      at: e.createdAt || e.date,
      title: e.title || "Gasto",
      detail: `${ngMoney(Number(e.amount) || 0, e.currency || base)}${e.vendor ? ` · ${e.vendor}` : ""}`,
      color: "#ff3b30",
      icon: "receipt",
      ref: { col: "expenses", id: e.id },
    });
  }

  for (const e of data.time) {
    if (e.running || !(Number(e.minutes) > 0)) continue;
    events.push({
      id: `time-${e.id}`,
      kind: "time",
      at: e.end || e.createdAt || e.date,
      title: `${durationText(Number(e.minutes) || 0)} registradas`,
      detail: [fastProject(e.projectId), e.note].filter(Boolean).join(" · ") || "Sin proyecto",
      color: "#387aff",
      icon: "stopwatch",
      ref: { col: "time", id: e.id },
    });
  }

  for (const pg of data.pages) {
    if (!pg.updatedAt) continue;
    events.push({
      id: `page-${pg.id}`,
      kind: "page",
      at: pg.updatedAt,
      title: pg.title?.trim() || "Página sin título",
      detail: "Página editada",
      color: "#8e5bd6",
      icon: "square-article",
      ref: { col: "pages", id: pg.id },
    });
  }

  for (const l of data.leads || []) {
    const name = l.name?.trim() || l.company?.trim() || "Lead";
    if (l.stage === "won" && l.wonAt) {
      events.push({
        id: `lead-won-${l.id}`,
        kind: "lead",
        at: l.wonAt,
        title: `Lead ganado · ${name}`,
        detail: [l.company && l.company !== name ? l.company : "", l.value ? ngMoney(Number(l.value) || 0, l.currency || base) : ""]
          .filter(Boolean)
          .join(" · ") || "Oportunidad cerrada",
        color: "#34c759",
        icon: "funnel",
        ref: { col: "leads", id: l.id },
      });
    } else if (l.createdAt || l.createdOn) {
      events.push({
        id: `lead-${l.id}`,
        kind: "lead",
        at: l.createdAt || l.createdOn || "",
        title: `Nuevo lead · ${name}`,
        detail: [l.company && l.company !== name ? l.company : "", l.interest || l.source || ""].filter(Boolean).join(" · ") || "Embudo de ventas",
        color: "#00b8d4",
        icon: "funnel",
        ref: { col: "leads", id: l.id },
      });
    }
  }

  for (const p of data.posts || []) {
    const at =
      (typeof p.updatedAt === "string" && p.updatedAt) ||
      (typeof p.createdAt === "string" && p.createdAt) ||
      p.date ||
      "";
    if (!at) continue;
    events.push({
      id: `post-${p.id}`,
      kind: "post",
      at,
      title: p.title?.trim() || "Publicación",
      detail: [fastBrand(p.brandId), p.status === "publicado" ? "Publicada" : p.status || "Marketing"]
        .filter(Boolean)
        .join(" · "),
      color: p.status === "publicado" ? "#34c759" : "#e1306c",
      icon: "megaphone",
      ref: { col: "posts", id: p.id },
    });
  }

  for (const c of data.campaigns || []) {
    const at =
      (typeof c.updatedAt === "string" && c.updatedAt) ||
      (typeof c.createdAt === "string" && c.createdAt) ||
      c.start ||
      "";
    if (!at) continue;
    events.push({
      id: `camp-${c.id}`,
      kind: "campaign",
      at,
      title: c.name?.trim() || "Campaña",
      detail: [fastBrand(c.brandId), c.goal || (c.status === "active" ? "Activa" : c.status === "done" ? "Cerrada" : "Planificada")]
        .filter(Boolean)
        .join(" · "),
      color: c.color || "#f97316",
      icon: "rocket",
      ref: { col: "campaigns", id: c.id },
    });
  }

  return events
    .filter((e) => e.at && !Number.isNaN(Date.parse(e.at)))
    .sort((a, b) => b.at.localeCompare(a.at))
    .slice(0, limit);
}

/** Día local (AAAA-MM-DD) de un instante ISO. */
export function localDay(iso: string): string {
  if (/^\d{4}-\d{2}-\d{2}$/.test(iso)) return iso;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function timeOfDay(iso?: string): string {
  if (!iso || iso.length <= 10) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** Texto plano para buscar sin tildes ni mayúsculas. */
export const fold = (s?: string | null): string =>
  String(s || "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

// ── Documentos nuevos (igual que newDoc de la web) ──

const DEFAULT_STYLE = { layout: "bold", font: "inter", accent: "ink", cover: "none", logoSize: 44 };

export function newDocFor(
  data: NgData,
  type: "invoice" | "quote" | "proposal",
  customerId = "",
  today = todayIso(),
): NgDoc {
  const s = data.settings;
  const customer = customerId ? data.customers.find((c) => c.id === customerId) || null : null;
  const template = data.paytemplates.find((t) => t.isDefault) || data.paytemplates[0] || null;
  const methodNames: Record<string, string> = {
    pagomovil: "Pago Móvil",
    transfer: "Transferencia en Bs",
    zelle: "Zelle",
    binance: "Binance Pay",
    usdt: "USDT en red",
  };
  const str = (v: unknown): string => (typeof v === "string" ? v : "");
  const autoTax = Boolean(s.autoTax) && (type === "invoice" || type === "quote");
  const taxRate = Number.isFinite(Number(s.taxRate)) ? Number(s.taxRate) : 16;
  const terms = str(s.terms);
  const style = { ...DEFAULT_STYLE, ...((s.style as Record<string, unknown>) || {}), ...(type === "proposal" ? { cover: "sky" } : {}) };
  return {
    id: ngUid(),
    type,
    status: "draft",
    number: "",
    issueDate: today,
    dueDate: type === "invoice" ? addDaysIso(today, Number(s.dueDays) || 15) : "",
    validUntil: type === "quote" || type === "proposal" ? addDaysIso(today, Number(s.quoteDays) || 15) : "",
    currency: customer?.currency || s.currency || "USD",
    equiv: null,
    customerId: customer?.id || "",
    customer: {
      name: customer?.name || "",
      company: customer?.company || "",
      email: customer?.email || "",
      phone: customer?.phone || "",
      address: str(customer?.address),
      taxId: str(customer?.taxId),
      website: str(customer?.website),
    },
    from: {
      name: s.name || "",
      taxId: str(s.taxId),
      email: str(s.email),
      phone: str(s.phone),
      address: str(s.address),
      website: str(s.website),
      signature: str(s.signature),
    },
    items: [{ id: ngUid(), name: "", description: "", qty: 1, price: 0 }],
    discount: null,
    tax: autoTax ? { label: str(s.taxLabel).trim() || "IVA", rate: taxRate } : null,
    withholding: null,
    shipping: null,
    payment: template
      ? {
          templateId: template.id,
          method: template.method,
          name: template.name || methodNames[template.method || ""] || "Otro",
          fields: (template.fields || []).map((f) => ({ ...f })),
          link: template.link || "",
        }
      : null,
    notes: str(s.notes),
    sections: terms ? [{ id: ngUid(), title: "Términos y condiciones", body: terms }] : [],
    payments: [],
    signature: true,
    style,
  };
}

export const publicDocUrl = (doc: NgDoc, origin: string): string | null =>
  doc.share?.token ? `${origin}/documento/?vista=panel#${doc.share.token}` : null;

// ── Planes de cambios en varios elementos (los aplica la pantalla con put/remove) ──

/** La tarea con todas sus subtareas, a cualquier profundidad. */
export function familyOf(data: NgData, task: NgTask): NgTask[] {
  const out: NgTask[] = [task];
  const seen = new Set([task.id]);
  for (let i = 0; i < out.length; i += 1) {
    for (const t of data.tasks) {
      if (t.parentId === out[i].id && !seen.has(t.id)) {
        seen.add(t.id);
        out.push(t);
      }
    }
  }
  return out;
}

/** Pasa la tarea (y sus subtareas) a otro proyecto con número nuevo; la clave vieja sigue valiendo. */
export function moveTaskPlan(
  data: NgData,
  task: NgTask,
  projectId: string,
): { tasks: NgTask[]; time: NgTimeEntry[] } {
  let work: NgData = data;
  const tasks: NgTask[] = [];
  const time: NgTimeEntry[] = [];
  for (const t of familyOf(data, task)) {
    if ((t.projectId || "") === (projectId || "")) continue;
    const old = taskKey(t, work);
    const num = nextNum(work, projectId);
    const oldKeys = Array.isArray(t.oldKeys) ? (t.oldKeys as string[]) : [];
    const moved: NgTask = {
      ...t,
      projectId,
      num,
      ...(old ? { oldKeys: [...new Set([...oldKeys, old])].slice(-10) } : null),
    };
    tasks.push(moved);
    work = { ...work, tasks: work.tasks.map((x) => (x.id === moved.id ? moved : x)) };
    for (const e of data.time) {
      if (e.taskId === t.id && !billedDocOf(e, data)) time.push({ ...e, projectId });
    }
  }
  return { tasks, time };
}

/** Borra la tarea con sus subtareas; sus horas se quedan en el proyecto, sin tarea. */
export function removeTaskPlan(
  data: NgData,
  task: NgTask,
): { removeTasks: string[]; putTime: NgTimeEntry[]; putTasks: NgTask[]; putProject: NgProject | null } {
  const gone = new Set(familyOf(data, task).map((t) => t.id));
  const project = task.projectId ? data.projects.find((p) => p.id === task.projectId) || null : null;
  const putProject =
    project && task.createdAt
      ? {
          ...project,
          log: [
            { at: nowIso(), kind: "task-deleted", text: `Se eliminó la tarea «${task.title?.trim() || "Sin título"}»` },
            ...(project.log || []),
          ].slice(0, 120),
        }
      : null;
  const putTime = data.time.filter((e) => e.taskId && gone.has(e.taskId)).map((e) => ({ ...e, taskId: "" }));
  const putTasks = data.tasks
    .filter((t) => !gone.has(t.id))
    .filter((t) => Array.isArray(t.links) && (t.links as { to?: string }[]).some((l) => l?.to && gone.has(l.to)))
    .map((t) => ({ ...t, links: (t.links as { to?: string }[]).filter((l) => !(l?.to && gone.has(l.to))) }));
  return { removeTasks: [...gone], putTime, putTasks, putProject };
}

/** Borra el proyecto con sus tareas y sus horas; documentos y páginas se quedan sin proyecto. */
export function removeProjectPlan(
  data: NgData,
  p: NgProject,
): { removeTasks: string[]; removeTime: string[]; putDocs: NgDoc[]; putPages: NgData["pages"] } {
  return {
    removeTasks: data.tasks.filter((t) => t.projectId === p.id).map((t) => t.id),
    removeTime: data.time.filter((e) => e.projectId === p.id).map((e) => e.id),
    putDocs: data.docs.filter((d) => d.projectId === p.id).map((d) => ({ ...d, projectId: "" })),
    putPages: data.pages.filter((pg) => pg.projectId === p.id).map((pg) => ({ ...pg, projectId: "" })),
  };
}

export function takenCodes(data: NgData, except = ""): Set<string> {
  const out = new Set<string>();
  for (const p of data.projects) {
    if (p.id === except) continue;
    out.add(projectCode(p));
    if (Array.isArray(p.oldCodes)) for (const c of p.oldCodes as string[]) out.add(c);
  }
  return out;
}

// ── Clientes ──

export interface NgCustomerStats {
  docs: NgDoc[];
  billed: number;
  collected: number;
  settled: number;
  due: number;
  pending: number;
  overdue: number;
  quotes: number;
}

function computeStatsFromDocs(docs: NgDoc[], base: string): NgCustomerStats {
  let billed = 0;
  let collected = 0;
  let settled = 0;
  let due = 0;
  let openCount = 0;
  let overdue = 0;
  let quotes = 0;
  for (const d of docs) {
    if (d.type === "quote") quotes++;
    if (d.type !== "invoice" || !docCounts(d)) continue;
    const t = docTotals(d);
    billed += inBase(d, t.total, base) ?? 0;
    settled += inBase(d, t.paid, base) ?? 0;
    for (const p of d.payments || []) collected += paymentBase(d, p, base) ?? 0;
    if (t.due > 0) {
      openCount++;
      due += inBase(d, t.due, base) ?? 0;
      if (docStatus(d) === "overdue") overdue++;
    }
  }
  return {
    docs,
    billed: round2(billed),
    collected: round2(collected),
    settled: round2(settled),
    due: round2(due),
    pending: openCount - overdue,
    overdue,
    quotes,
  };
}

/** Lo facturado, cobrado y pendiente de un cliente, en la moneda principal (como customerStats de la web). */
export function customerStats(data: NgData, id: string): NgCustomerStats {
  const base = data.settings.currency || "USD";
  const docs = data.docs.filter((d) => d.customerId === id);
  return computeStatsFromDocs(docs, base);
}

/** Calcula estadísticas de todos los clientes en una sola pasada O(D) en vez de O(C × D). */
export function allCustomerStats(data: NgData): Map<string, NgCustomerStats> {
  const base = data.settings.currency || "USD";
  const byCustomer = new Map<string, NgDoc[]>();
  for (const d of data.docs) {
    if (!d.customerId) continue;
    const arr = byCustomer.get(d.customerId);
    if (arr) arr.push(d);
    else byCustomer.set(d.customerId, [d]);
  }
  const out = new Map<string, NgCustomerStats>();
  for (const c of data.customers) {
    out.set(c.id, computeStatsFromDocs(byCustomer.get(c.id) || [], base));
  }
  return out;
}

export const initials = (name?: string): string =>
  String(name || "?")
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase() || "?";

// ── Recibos automáticos y conversión Cotización/Propuesta → Factura (como payments.jsx) ──

export function receiptForDoc(doc: NgDoc, payment: NgPayment, balanceAfter: number): NgDoc {
  return {
    id: ngUid(),
    type: "receipt",
    status: "issued",
    number: "",
    issueDate: payment.date || todayIso(),
    currency: doc.currency,
    equiv: doc.equiv
      ? {
          ...doc.equiv,
          date:
            ((doc.equiv as Record<string, unknown>).date as string | undefined) ||
            doc.issueDate ||
            "",
        }
      : null,
    customerId: doc.customerId,
    customer: doc.customer ? { ...doc.customer } : undefined,
    from: doc.from ? { ...(doc.from as Record<string, unknown>) } : undefined,
    items: [
      {
        id: ngUid(),
        name: `Pago de la factura ${doc.number || ""}`.trim(),
        description: payment.note || "",
        qty: 1,
        price: payment.amount,
      },
    ],
    invoiceId: doc.id,
    invoiceNumber: doc.number || "",
    paymentId: payment.id,
    method: payment.method || "",
    balanceAfter: round2(Math.max(0, balanceAfter)),
    notes: "Gracias por tu pago.",
    sections: [],
    payments: [],
    signature: doc.signature !== false,
    style: doc.style ? { ...(doc.style as Record<string, unknown>) } : undefined,
  };
}

export function convertDocToInvoice(
  doc: NgDoc,
  data: NgData,
  opts: { project?: boolean } = {},
  today = todayIso(),
): { invoice: NgDoc; updatedSource: NgDoc; createdProject: NgProject | null } {
  const baseInvoice = newDocFor(data, "invoice", doc.customerId || "", today);
  const rawStyle = (doc.style as Record<string, unknown> | undefined) || {};
  const settingsStyle = (data.settings.style as Record<string, unknown> | undefined) || {};
  const clone: Record<string, unknown> = { ...doc };
  delete clone.createdAt;
  delete clone.updatedAt;
  delete clone.blocks;
  delete clone.title;

  const invoice: NgDoc = {
    ...(clone as NgDoc),
    id: ngUid(),
    type: "invoice",
    status: "draft",
    number: "",
    issueDate: today,
    dueDate: addDaysIso(today, Number(data.settings.dueDays) || 15),
    validUntil: "",
    equiv: doc.equiv
      ? {
          ...doc.equiv,
          date:
            ((doc.equiv as Record<string, unknown>).date as string | undefined) ||
            doc.issueDate ||
            "",
        }
      : null,
    items: (doc.items || []).map((i) => ({ ...i, id: ngUid() })),
    payments: [],
    payment: doc.payment || baseInvoice.payment || null,
    fromQuoteId: doc.id,
    fromQuote: doc.number || "",
    share: null,
    style: { ...rawStyle, cover: (settingsStyle.cover as string) || "none" },
  };

  let createdProject: NgProject | null = null;
  if (opts.project) {
    const customer = doc.customerId ? data.customers.find((c) => c.id === doc.customerId) || null : null;
    const pName =
      doc.title?.trim() ||
      `${doc.customer?.company || doc.customer?.name || customer?.company || customer?.name || "Cliente"}${doc.number ? ` · ${doc.number}` : ""}`;
    const blocks = Array.isArray(doc.blocks)
      ? (doc.blocks as { kind?: string; body?: string }[])
      : [];
    const intro = blocks.find((b) => b.kind === "intro")?.body || "";
    createdProject = {
      id: ngUid(),
      name: pName,
      code: codeFrom(pName, takenCodes(data)),
      customerId: doc.customerId || "",
      status: "active",
      currency: doc.currency || customer?.currency || data.settings.currency || "USD",
      budget: docTotals(doc).total,
      rate: Number(data.settings.hourlyRate) || 0,
      startDate: today,
      dueDate: "",
      description: intro,
      stages: DEFAULT_STAGES.map((name) => ({ id: ngUid(), name, done: false })),
    };
    invoice.projectId = createdProject.id;
  }

  const updatedSource: NgDoc = {
    ...doc,
    status: "accepted",
    invoiceId: invoice.id,
    ...(createdProject ? { projectId: createdProject.id } : null),
  };

  return { invoice, updatedSource, createdProject };
}
