// Las reglas de lo que el teléfono hace ahora igual que el escritorio: Mi negocio (perfil, marca y
// facturación), la Biblioteca, las Formas de cobro, el Catálogo completo, los Espacios, los Cobros
// y las Copias de seguridad. Son las de `desktop/crates/schwarck-core/src/{negocio,catalog,spaces,
// dinero,backup}.rs`, en el mismo orden y con los mismos textos.

import { todayIso } from "./format";
import { docCounts, docTotals, fold, inBase, ngMoney, paymentBase, round2 } from "./negocio-calc";
import type { NgCatalogItem, NgData, NgDoc, NgPayTemplate, NgSettings, NgSpace } from "./negocio-types";

/* ── Leer los ajustes ── */

/** `s[k]` como texto (los números se escriben tal cual; lo demás, vacío). */
export function sText(s: NgSettings, k: string): string {
  const v = s[k];
  if (typeof v === "string") return v;
  if (typeof v === "number" && Number.isFinite(v)) return String(v);
  return "";
}

/** `Number(s[k]) || 0` (también si viene escrito). */
export function sNum(s: NgSettings, k: string): number {
  const v = s[k];
  if (typeof v === "number") return Number.isFinite(v) ? v : 0;
  if (typeof v === "string") return Number(v.trim().replace(",", ".")) || 0;
  return v === true ? 1 : 0;
}

export type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => Boolean(v) && typeof v === "object" && !Array.isArray(v);

/** `settings.brand || {}`. */
export const brandOf = (s: NgSettings): Obj => (isObj(s.brand) ? s.brand : {});

/** `setBrand(patch)`: fusiona en `settings.brand`. */
export const withBrand = (s: NgSettings, patch: Obj): NgSettings => ({ ...s, brand: { ...brandOf(s), ...patch } });

export const brandText = (s: NgSettings, k: string): string => {
  const v = brandOf(s)[k];
  return typeof v === "string" ? v : "";
};

/* ── La marca ── */

export interface BrandColor {
  id: string;
  name: string;
  hex: string;
}

export const COLOR_ROLES = ["Principal", "Secundario", "Acento", "Fondo", "Texto", "Apoyo"];
export const MAX_COLORS = 8;

export function brandColors(s: NgSettings): BrandColor[] {
  const list = brandOf(s).colors;
  if (!Array.isArray(list)) return [];
  return list
    .filter(isObj)
    .map((c, i) => ({ id: String(c.id || `c${i}`), name: String(c.name || ""), hex: normalizeHex(String(c.hex || "")) || "" }))
    .filter((c) => c.hex);
}

export const isHex = (v: string): boolean => /^#?[0-9a-f]{6}$/i.test(v.trim()) || /^#?[0-9a-f]{3}$/i.test(v.trim());

/** «#0af» o «0AAFFF» → «#00aaff»; lo que no es un color, nada. */
export function normalizeHex(v: string): string | null {
  const t = v.trim().replace(/^#/, "").toLowerCase();
  if (/^[0-9a-f]{6}$/.test(t)) return `#${t}`;
  if (/^[0-9a-f]{3}$/.test(t)) return `#${t[0]}${t[0]}${t[1]}${t[1]}${t[2]}${t[2]}`;
  return null;
}

/** El texto que se lee sobre un color: oscuro sobre los claros, blanco sobre los oscuros. */
export function inkOn(hex: string): string {
  const h = normalizeHex(hex) || "#000000";
  const n = parseInt(h.slice(1), 16);
  const lin = (c: number) => {
    const x = c / 255;
    return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
  };
  const l = 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
  return l > 0.45 ? "#111111" : "#ffffff";
}

/** Los tres tonos de la ficha: los de la marca, o el cian de Schwarck. */
export function brandHues(s: NgSettings): [string, string, string] {
  const c = brandColors(s).map((x) => x.hex);
  const accent = normalizeHex(sText(s, "accent")) || "#0097b2";
  return [c[0] || accent, c[1] || c[0] || accent, c[2] || c[1] || c[0] || accent];
}

/** Las redes de la ficha: clave, nombre y lo que se propone. */
export const SOCIALS: [string, string, string][] = [
  ["instagram", "Instagram", "@tuestudio"],
  ["linkedin", "LinkedIn", "linkedin.com/in/…"],
  ["whatsapp", "WhatsApp", "+58 412…"],
  ["github", "GitHub", "github.com/…"],
  ["facebook", "Facebook", "facebook.com/…"],
  ["telegram", "Telegram", "@usuario"],
];

/* ── Lo que le falta al perfil ── */

export interface ProfileCheck {
  key: string;
  label: string;
  cta: string;
  /** perfil, marca o vacío (Formas de cobro). */
  tab: string;
}

export const CHECKS: ProfileCheck[] = [
  { key: "logo", label: "logo", cta: "Sube tu logo", tab: "perfil" },
  { key: "name", label: "nombre", cta: "Escribe tu nombre", tab: "perfil" },
  { key: "tagline", label: "frase", cta: "Añade tu frase", tab: "perfil" },
  { key: "taxId", label: "RIF o NIF", cta: "Añade tu RIF o NIF", tab: "perfil" },
  { key: "email", label: "correo", cta: "Añade tu correo", tab: "perfil" },
  { key: "phone", label: "teléfono", cta: "Añade tu teléfono", tab: "perfil" },
  { key: "address", label: "dirección", cta: "Añade tu dirección", tab: "perfil" },
  { key: "colors", label: "colores", cta: "Elige tus colores", tab: "marca" },
  { key: "fonts", label: "tipografía", cta: "Elige tu letra", tab: "marca" },
  { key: "pay", label: "forma de cobro", cta: "Añade cómo te pagan", tab: "" },
];

export function checkDone(c: ProfileCheck, s: NgSettings, payTemplates: number): boolean {
  if (c.key === "logo") return Boolean(sText(s, "logo"));
  if (c.key === "colors") return brandColors(s).length > 0;
  if (c.key === "fonts") return Boolean(brandText(s, "headingFont"));
  if (c.key === "pay") return payTemplates > 0;
  return Boolean(sText(s, c.key).trim());
}

export function profileOf(s: NgSettings, payTemplates: number): { pct: number; missing: ProfileCheck[]; title: string; missingText: string } {
  const missing = CHECKS.filter((c) => !checkDone(c, s, payTemplates));
  const pct = Math.round(((CHECKS.length - missing.length) / CHECKS.length) * 100);
  const more = missing.length > 3 ? ` y ${missing.length - 3} más` : "";
  return {
    pct,
    missing,
    title: pct === 100 ? "Tu perfil está completo" : "Completa tu perfil",
    missingText: missing.length
      ? `Falta: ${missing
          .slice(0, 3)
          .map((c) => c.label)
          .join(", ")}${more}.`
      : "Tus documentos salen con todo lo tuyo.",
  };
}

/** «Estudio de diseño · desde 2019». */
export function eyebrowOf(s: NgSettings): string {
  const parts = [sText(s, "industry") || "Tu negocio"];
  const founded = sText(s, "founded");
  if (founded) parts.push(`desde ${founded}`);
  return parts.join(" · ");
}

/** La web sin `https://` ni la barra del final. */
export const siteText = (w: string): string => w.replace(/^https?:\/\//, "").replace(/\/$/, "");

/* ── Numeración ── */

export const DOC_PREFIX: Record<string, string> = { invoice: "FAC", quote: "COT", proposal: "PRO", receipt: "REC" };

/** El número que llevará el próximo documento de ese tipo este año. */
export function nextNumber(type: string, docs: NgDoc[], today = todayIso()): string {
  const series = `${DOC_PREFIX[type] || "REC"}-${today.slice(0, 4)}-`;
  let top = 0;
  for (const d of docs) {
    const n = typeof d.number === "string" ? d.number : "";
    if (n.startsWith(series)) top = Math.max(top, Number(n.slice(series.length)) || 0);
  }
  return `${series}${String(top + 1).padStart(4, "0")}`;
}

/** Un ejemplo de factura con los ajustes: horas a la tarifa, impuesto y total. */
export function billingExample(s: NgSettings, hours = 10): { lines: [string, string][]; total: string } {
  const cur = sText(s, "currency") || "USD";
  const rate = sNum(s, "hourlyRate");
  const base = round2(hours * rate);
  const taxRate = "taxRate" in s ? sNum(s, "taxRate") : 16;
  const tax = s.autoTax === true ? round2((base * taxRate) / 100) : 0;
  const lines: [string, string][] = [[`${hours} horas a ${ngMoney(rate, cur)}`, ngMoney(base, cur)]];
  if (tax) lines.push([`${sText(s, "taxLabel") || "Impuesto"} (${taxRate} %)`, ngMoney(tax, cur)]);
  return { lines, total: ngMoney(base + tax, cur) };
}

/* ── Biblioteca ── */

export const LIB_CATEGORIES = ["Términos", "Pagos", "Entrega", "Garantía", "Legal", "Otros"];

export interface LibItem {
  section: boolean;
  id: string;
  i: number;
  title: string;
  category: string;
  body: string;
  block: Obj | null;
}

const listOf = (s: NgSettings, key: string): Obj[] => (Array.isArray(s[key]) ? (s[key] as unknown[]).filter(isObj) : []);
const str = (o: Obj | null | undefined, k: string): string => (o && typeof o[k] === "string" ? (o[k] as string) : "");

export function library(s: NgSettings): LibItem[] {
  const sections = listOf(s, "sections").map((x, i) => ({
    section: true,
    id: str(x, "id"),
    i,
    title: str(x, "title"),
    category: str(x, "category"),
    body: str(x, "body"),
    block: null,
  }));
  const blocks = listOf(s, "savedBlocks").map((x, i) => ({
    section: false,
    id: str(x, "id"),
    i,
    title: str(x, "label"),
    category: "",
    body: "",
    block: isObj(x.block) ? x.block : {},
  }));
  return [...sections, ...blocks];
}

/** El texto de la tarjeta. */
export function libExcerpt(x: LibItem): string {
  if (x.section) return x.body;
  const b = x.block || {};
  if (str(b, "body")) return str(b, "body");
  if (Array.isArray(b.items)) {
    return (b.items as unknown[])
      .filter(isObj)
      .map((it) => [str(it, "when"), str(it, "title") || str(it, "name"), str(it, "text") || str(it, "quote")].filter(Boolean).join(" · "))
      .filter(Boolean)
      .join("  ·  ");
  }
  return str(b, "caption") || str(b, "image");
}

/** En cuántos documentos aparece cada sección (por su título). */
export function libUses(docs: NgDoc[]): Map<string, number> {
  const n = new Map<string, number>();
  for (const d of docs) {
    const secs = Array.isArray(d.sections) ? (d.sections as unknown[]).filter(isObj) : [];
    for (const sec of secs) {
      const t = str(sec, "title");
      if (t) n.set(t, (n.get(t) || 0) + 1);
    }
  }
  return n;
}

export function libFoot(x: LibItem, uses: Map<string, number>): string {
  if (x.section) {
    const n = uses.get(x.title) || 0;
    return n === 0 ? "Aún sin usar" : n === 1 ? "En 1 documento" : `En ${n} documentos`;
  }
  const items = Array.isArray(x.block?.items) ? (x.block?.items as unknown[]).length : null;
  return items == null ? "Para propuestas" : items === 1 ? "1 elemento" : `${items} elementos`;
}

export function libSaveSection(s: NgSettings, id: string, title: string, body: string, category: string): NgSettings {
  const list = listOf(s, "sections");
  const entry = { id, title, body, category };
  const at = list.findIndex((x) => str(x, "id") === id);
  return { ...s, sections: at >= 0 ? list.map((x, i) => (i === at ? entry : x)) : [...list, entry] };
}

export function libRename(s: NgSettings, x: LibItem, title: string): NgSettings {
  if (x.section) return libSaveSection(s, x.id, title, x.body, x.category);
  return { ...s, savedBlocks: listOf(s, "savedBlocks").map((y) => (str(y, "id") === x.id ? { ...y, label: title } : y)) };
}

export function libDuplicate(s: NgSettings, x: LibItem, newId: string): NgSettings {
  const title = `${x.title} (copia)`;
  if (x.section) return libSaveSection(s, newId, title, x.body, x.category);
  return { ...s, savedBlocks: [...listOf(s, "savedBlocks"), { id: newId, label: title, block: x.block || {} }] };
}

export function libRemove(s: NgSettings, x: LibItem): NgSettings {
  const key = x.section ? "sections" : "savedBlocks";
  return { ...s, [key]: listOf(s, key).filter((y) => str(y, "id") !== x.id) };
}

export function libMove(s: NgSettings, x: LibItem, step: number): NgSettings {
  const key = x.section ? "sections" : "savedBlocks";
  const list = listOf(s, key);
  const to = x.i + step;
  if (x.i >= list.length || to < 0 || to >= list.length) return s;
  const next = list.slice();
  const [it] = next.splice(x.i, 1);
  next.splice(to, 0, it);
  return { ...s, [key]: next };
}

/* ── Formas de cobro ── */

export const PAY_METHODS: { id: string; label: string; fields: string[]; color: string; ink: string }[] = [
  { id: "pagomovil", label: "Pago Móvil", fields: ["Banco", "Cédula o RIF", "Teléfono"], color: "#0f766e", ink: "#ffffff" },
  { id: "transfer", label: "Transferencia en Bs", fields: ["Banco", "Titular", "Cédula o RIF", "Cuenta"], color: "#475569", ink: "#ffffff" },
  { id: "zelle", label: "Zelle", fields: ["Titular", "Correo o teléfono"], color: "#6d1ed4", ink: "#ffffff" },
  { id: "binance", label: "Binance Pay", fields: ["Pay ID", "Usuario o correo"], color: "#f0b90b", ink: "#1e1600" },
  { id: "usdt", label: "USDT en red", fields: ["Red", "Dirección"], color: "#26a17b", ink: "#ffffff" },
  { id: "wise", label: "Wise", fields: ["Titular", "Correo", "IBAN o cuenta"], color: "#9fe870", ink: "#163300" },
  { id: "paypal", label: "PayPal", fields: ["Correo"], color: "#003087", ink: "#ffffff" },
  { id: "cash", label: "Efectivo", fields: [], color: "#15803d", ink: "#ffffff" },
  { id: "other", label: "Otro", fields: ["Detalle"], color: "#71717a", ink: "#ffffff" },
];

export const payMethod = (m?: string) => PAY_METHODS.find((x) => x.id === m) || PAY_METHODS[PAY_METHODS.length - 1];

/** El nombre que se ve: el suyo o el del método. */
export const payName = (t: NgPayTemplate): string => (t.name || "").trim() || payMethod(t.method).label;

/** Los datos con valor (las de antes guardaban todo en una nota, `details`). */
export function payFields(t: NgPayTemplate): { label: string; value: string }[] {
  const list = (t.fields || []).map((f) => ({ label: String(f.label || ""), value: String(f.value || "") })).filter((f) => f.value);
  if (!list.length && typeof t.details === "string" && t.details.trim()) return [{ label: "Detalle", value: t.details.trim() }];
  return list;
}

/* ── Catálogo ── */

/** Cómo se cobra un servicio: clave guardada, nombre y plural. */
export const UNITS: [string, string, string][] = [
  ["", "Precio fijo", ""],
  ["hora", "Por hora", "horas"],
  ["dia", "Por día", "días"],
  ["mes", "Por mes", "meses"],
  ["año", "Por año", "años"],
  ["pieza", "Por pieza", "piezas"],
  ["pagina", "Por página", "páginas"],
  ["sesion", "Por sesión", "sesiones"],
];

const ONE: Record<string, string> = { dia: "día", pagina: "página", sesion: "sesión" };

/** «1 hora», «3 horas». Una clave que no está en la lista sale tal cual. */
export function unitText(unit: string, qty = 1): string {
  const u = UNITS.find((x) => x[0] === unit);
  if (!u) return unit;
  if (!u[2]) return "";
  return Math.abs(qty - 1) < 1e-9 ? ONE[u[0]] || u[0] : u[2];
}

export const catalogUnit = (it: NgCatalogItem): string => (typeof it.unit === "string" ? it.unit : "");
export const catalogCategory = (it: NgCatalogItem): string => (typeof it.category === "string" ? it.category : "");
export const catalogArchived = (it: NgCatalogItem): boolean => it.archived === true;
export const catalogTaxed = (it: NgCatalogItem): boolean => it.taxed === true;

/** «$25,00 / hora», o el precio solo si es fijo. */
export function catalogPrice(it: NgCatalogItem): string {
  const price = ngMoney(Number(it.price) || 0, it.currency || "USD");
  const u = unitText(catalogUnit(it), 1);
  return u ? `${price} / ${u}` : price;
}

export interface CatalogUse {
  docs: number;
  invoices: number;
  billedYear: number;
  last: string;
}

/**
 * El uso de cada servicio: una línea es suya si guarda su `catalogId` o, en los documentos de
 * antes, si se llama igual. Ni borradores, ni anulados, ni recibos.
 */
export function catalogUsage(catalog: NgCatalogItem[], docs: NgDoc[], today = todayIso()): Map<string, CatalogUse> {
  const year = today.slice(0, 4);
  const byName = new Map<string, string>();
  for (const it of catalog) if (it.name?.trim()) byName.set(fold(it.name.trim()), it.id);
  const out = new Map<string, CatalogUse>(catalog.map((it) => [it.id, { docs: 0, invoices: 0, billedYear: 0, last: "" }]));
  for (const d of docs) {
    if (d.type === "receipt" || d.status === "draft" || d.status === "void") continue;
    const seen = new Set<string>();
    for (const line of d.items || []) {
      const cid = typeof line.catalogId === "string" && out.has(line.catalogId) ? line.catalogId : byName.get(fold((line.name || "").trim()));
      if (!cid) continue;
      const u = out.get(cid);
      if (!u) continue;
      if (!seen.has(cid)) {
        u.docs += 1;
        if (d.type === "invoice") u.invoices += 1;
        seen.add(cid);
      }
      if ((d.issueDate || "") >= u.last) u.last = d.issueDate || "";
      if (d.type === "invoice" && (d.issueDate || "").startsWith(year)) u.billedYear += Math.max(0, Number(line.qty) || 0) * (Number(line.price) || 0);
    }
  }
  return out;
}

/** Las categorías que se usan, con cuántos servicios activos hay en cada una. */
export function catalogCategories(catalog: NgCatalogItem[]): { name: string; n: number }[] {
  const by = new Map<string, { name: string; n: number }>();
  for (const it of catalog) {
    const name = catalogCategory(it).trim();
    if (catalogArchived(it) || !name) continue;
    const k = fold(name);
    const hit = by.get(k);
    if (hit) hit.n += 1;
    else by.set(k, { name, n: 1 });
  }
  return [...by.values()].sort((a, b) => a.name.localeCompare(b.name, "es"));
}

/* ── Espacios ── */

export const SPACE_COLORS = ["blue", "green", "teal", "amber", "purple", "pink", "orange", "gray"];
export const SPACE_SWATCHES = ["#0071bc", "#1f9d46", "#00a3a3", "#d9a406", "#8e5bd6", "#d63b8f", "#f97316", "#71717a"];
export const PATRICIO_GROUP = "Patricio Fernández";

export const spaceHex = (color?: string): string => SPACE_SWATCHES[Math.max(0, SPACE_COLORS.indexOf(color || "gray"))] || SPACE_SWATCHES[7];

export const spaceLabel = (s: NgSpace): string => (s.key ? `${s.key} · ${s.name}` : s.name);

/** Una clave válida: 2 a 4 caracteres, empieza por letra, solo mayúsculas y cifras. */
export const validSpaceKey = (key: string): boolean => /^[A-Z][A-Z0-9]{1,3}$/.test(key);

/** Una clave libre sacada del nombre («Lion Fitness» → LF, «Estudio» → EST). */
export function spaceKeyFrom(name: string, taken: string[]): string {
  const clean = name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^A-Za-z0-9\s]/g, "")
    .toUpperCase();
  const words = clean.split(/\s+/).filter((w) => /^[A-Z]/.test(w));
  let base = words.length >= 2 ? words.slice(0, 4).map((w) => w[0]).join("") : (words[0] || "").slice(0, 3);
  if (base.length < 2) base = "ESP";
  if (!taken.includes(base)) return base;
  const stem = base.slice(0, 3);
  for (let n = 2; n <= 9; n += 1) if (!taken.includes(`${stem}${n}`)) return `${stem}${n}`;
  return `E${taken.length % 1000}`;
}

/** El espacio y todas sus subdivisiones (ids). */
export function withDescendants(spaces: NgSpace[], id: string): string[] {
  const out = [id];
  for (let i = 0; i < out.length; i += 1) {
    for (const s of spaces) if (s.parentId === out[i] && !out.includes(s.id)) out.push(s.id);
  }
  return out;
}

/** El árbol de espacios en orden, con la profundidad de cada uno. */
export function spaceTree(spaces: NgSpace[], withArchived: boolean): { space: NgSpace; depth: number }[] {
  const sort = (v: NgSpace[]) => v.sort((a, b) => (a.order ?? 0) - (b.order ?? 0) || a.name.localeCompare(b.name, "es"));
  const exists = (id?: string) => Boolean(id) && spaces.some((s) => s.id === id);
  const roots = sort(spaces.filter((s) => !exists(s.parentId) || s.parentId === s.id));
  const out: { space: NgSpace; depth: number }[] = [];
  const seen = new Set<string>();
  const walk = (s: NgSpace, depth: number) => {
    if (seen.has(s.id) || (s.archived && !withArchived)) return;
    seen.add(s.id);
    out.push({ space: s, depth });
    for (const k of sort(spaces.filter((c) => c.parentId === s.id && c.id !== s.id))) walk(k, depth + 1);
  };
  for (const r of roots) walk(r, 0);
  if (withArchived) for (const s of spaces) if (!seen.has(s.id)) out.push({ space: s, depth: 0 });
  return out;
}

/** La ruta de un espacio desde arriba («PBR › Lanzamiento»). */
export function spacePath(spaces: NgSpace[], id: string): string {
  const parts: string[] = [];
  let cur = spaces.find((s) => s.id === id);
  while (cur && parts.length <= 8) {
    parts.push(cur.key || cur.name);
    const parent: string | undefined = cur.parentId;
    const self: string = cur.id;
    cur = parent ? spaces.find((p) => p.id === parent && p.id !== self) : undefined;
  }
  return parts.reverse().join(" › ");
}

/** El problema de un espacio antes de guardarlo, en palabras, o nada. */
export function spaceProblem(space: NgSpace, spaces: NgSpace[]): string | null {
  if (!space.name.trim()) return "Ponle un nombre al espacio.";
  const key = space.key.trim().toUpperCase();
  if (!validSpaceKey(key)) return "La clave va de 2 a 4 letras o números y empieza por letra (por ejemplo GTC).";
  if (spaces.some((s) => s.id !== space.id && s.key.toUpperCase() === key)) return `Ya hay un espacio con la clave ${key}.`;
  if (space.parentId) {
    if (space.parentId === space.id) return "Un espacio no puede ir dentro de sí mismo.";
    if (!spaces.some((s) => s.id === space.parentId)) return "El espacio padre ya no existe.";
    if (withDescendants(spaces, space.id).includes(space.parentId)) return "No puede ir dentro de una de sus propias subdivisiones.";
  }
  return null;
}

/** Un espacio nuevo dentro de otro: hereda grupo, color, facturación, moneda, tarifa y cliente. */
export function childSpace(parent: NgSpace, id: string): NgSpace {
  return {
    id,
    key: "",
    name: "",
    parentId: parent.id,
    color: parent.color || "gray",
    group: parent.group || "",
    invoicing: parent.invoicing !== false,
    internal: parent.internal === true,
    currency: parent.currency || "",
    rate: parent.rate ?? null,
    customerId: parent.customerId || "",
    billingProfileId: parent.billingProfileId || "",
    order: parent.order ?? 0,
  };
}

/** El espacio que guarda una fila en sus datos (`spaceId`). */
export function spaceOf(x: object): string {
  const v = (x as Record<string, unknown>).spaceId;
  return typeof v === "string" ? v : "";
}

/** Lo que tiene un espacio (sin contar sus subdivisiones): proyectos, tareas abiertas y horas del mes. */
export function spaceUsage(data: NgData, id: string, today = todayIso()): { projects: number; openTasks: number; minutes: number; docs: number } {
  const month = today.slice(0, 7);
  const projectIds = new Set(data.projects.filter((p) => spaceOf(p) === id).map((p) => p.id));
  const taskSpace = (t: { projectId?: string }) => (t.projectId && projectIds.has(t.projectId)) || (!t.projectId && spaceOf(t) === id);
  const openTasks = data.tasks.filter((t) => t.status !== "done" && taskSpace(t)).length;
  let minutes = 0;
  for (const e of data.time) {
    if (!(e.date || e.start || "").startsWith(month)) continue;
    const task = e.taskId ? data.tasks.find((t) => t.id === e.taskId) : null;
    const inSpace = e.projectId ? projectIds.has(e.projectId) : task ? taskSpace(task) : spaceOf(e) === id;
    if (inSpace) minutes += Number(e.minutes) || 0;
  }
  const docs = data.docs.filter((d) => (d.projectId ? projectIds.has(d.projectId) : spaceOf(d) === id)).length;
  return { projects: projectIds.size, openTasks, minutes, docs };
}

/* ── Cobros ── */

/** Las facturas que cuentan (ni borradores, ni anuladas). */
export const liveInvoices = (docs: NgDoc[]): NgDoc[] => docs.filter((d) => d.type === "invoice" && docCounts(d));

/** Lo que falta por cobrar hoy, en la moneda principal (y cuántas no se pudieron pasar). */
export function receivable(docs: NgDoc[], base: string): { sum: number; skipped: number; open: NgDoc[] } {
  const open = liveInvoices(docs).filter((d) => docTotals(d).due > 0.004);
  let sum = 0;
  let skipped = 0;
  for (const d of open) {
    const v = inBase(d, docTotals(d).due, base);
    if (v == null) skipped += 1;
    else sum += v;
  }
  open.sort((a, b) => {
    const da = a.dueDate || "9999";
    const db = b.dueDate || "9999";
    return da.localeCompare(db) || (a.number || "").localeCompare(b.number || "");
  });
  return { sum: round2(sum), skipped, open };
}

/** Lo cobrado (cada pago a su tasa del día) con fecha de pago entre `from` y `to`. */
export function collectedBetween(docs: NgDoc[], base: string, from: string, to: string): number {
  let sum = 0;
  for (const d of liveInvoices(docs)) {
    for (const p of d.payments || []) {
      const day = (p.date || "").slice(0, 10);
      if (day && day >= from && day <= to) sum += paymentBase(d, p, base) ?? 0;
    }
  }
  return round2(sum);
}

/** Al día, 1 a 30, 31 a 60 y más de 60 días tarde. */
export function aging(open: NgDoc[], base: string, today = todayIso()): { key: string; label: string; value: number; n: number }[] {
  const b = [
    { key: "ok", label: "Al día", value: 0, n: 0 },
    { key: "30", label: "1 a 30 días tarde", value: 0, n: 0 },
    { key: "60", label: "31 a 60 días tarde", value: 0, n: 0 },
    { key: "old", label: "Más de 60 días tarde", value: 0, n: 0 },
  ];
  const t = Date.parse(`${today}T12:00:00`);
  for (const d of open) {
    const v = inBase(d, docTotals(d).due, base);
    if (v == null) continue;
    const due = d.dueDate || "";
    const late = due && due < today ? Math.round((t - Date.parse(`${due.slice(0, 10)}T12:00:00`)) / 86_400_000) : 0;
    const i = late <= 0 ? 0 : late <= 30 ? 1 : late <= 60 ? 2 : 3;
    b[i].value = round2(b[i].value + v);
    b[i].n += 1;
  }
  return b;
}

/** Los últimos `n` meses («2026-11»), del más viejo al actual. */
export function monthKeys(n: number, today = todayIso()): string[] {
  const y = Number(today.slice(0, 4));
  const m = Number(today.slice(5, 7)) - 1;
  const out: string[] = [];
  for (let i = n - 1; i >= 0; i -= 1) {
    const d = new Date(y, m - i, 15);
    out.push(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`);
  }
  return out;
}

/** Lo facturado (por fecha de emisión) y lo cobrado (por fecha de cada pago), mes a mes. */
export function billedAndCollected(docs: NgDoc[], base: string, n = 12, today = todayIso()): { key: string; billed: number; collected: number }[] {
  return monthKeys(n, today).map((key) => {
    let billed = 0;
    for (const d of liveInvoices(docs)) {
      if ((d.issueDate || "").slice(0, 7) !== key) continue;
      billed += inBase(d, docTotals(d).total, base) ?? 0;
    }
    return { key, billed: round2(billed), collected: collectedBetween(docs, base, `${key}-01`, `${key}-31`) };
  });
}

/** Cada pago de cada factura, el más reciente primero, con lo que vale en la moneda principal. */
export function paymentHistory(docs: NgDoc[], base: string): { doc: NgDoc; payment: NonNullable<NgDoc["payments"]>[number]; inBase: number | null }[] {
  const out: { doc: NgDoc; payment: NonNullable<NgDoc["payments"]>[number]; inBase: number | null }[] = [];
  for (const d of liveInvoices(docs)) for (const p of d.payments || []) out.push({ doc: d, payment: p, inBase: paymentBase(d, p, base) });
  return out.sort((a, b) => (b.payment.date || "").localeCompare(a.payment.date || ""));
}

/* ── Copias de seguridad ── */

/** Las listas que guarda una copia (las de la web y el escritorio), con su palabra. */
export const BACKUP_COLS: [keyof NgData, string, string][] = [
  ["customers", "cliente", "clientes"],
  ["catalog", "servicio", "servicios"],
  ["paytemplates", "forma de cobro", "formas de cobro"],
  ["docs", "documento", "documentos"],
  ["projects", "proyecto", "proyectos"],
  ["tasks", "tarea", "tareas"],
  ["time", "registro de horas", "registros de horas"],
  ["expenses", "gasto", "gastos"],
  ["vendors", "proveedor", "proveedores"],
  ["categories", "categoría", "categorías"],
  ["brands", "marca", "marcas"],
  ["posts", "publicación", "publicaciones"],
  ["pages", "página", "páginas"],
  ["leads", "lead", "leads"],
  ["campaigns", "campaña", "campañas"],
];

export const BACKUP_KIND_LABEL: Record<string, string> = { auto: "Automática", manual: "A mano", restore: "Antes de restaurar" };

export interface BackupMeta {
  id: string;
  at: string;
  kind: string;
  hash: string;
  bytes: number;
  counts: Record<string, number>;
  db: string;
}

export const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/** Lo de Negocio en el formato de la web y el escritorio (`{ settings, customers, docs, … }`). */
export function backupData(data: NgData): Obj {
  const settings: Obj = { ...data.settings };
  delete settings.updatedAt;
  const out: Obj = { settings };
  for (const [col] of BACKUP_COLS) out[col] = data[col] || [];
  return out;
}

export function backupCounts(data: Obj): Record<string, number> {
  const out: Record<string, number> = {};
  for (const [col] of BACKUP_COLS) out[col] = Array.isArray(data[col]) ? (data[col] as unknown[]).length : 0;
  return out;
}

/** Una huella corta del contenido (para ver si cambió desde la última copia). */
export function backupHash(text: string): string {
  let h1 = 0x811c9dc5;
  let h2 = 0x01000193;
  for (let i = 0; i < text.length; i += 1) {
    const c = text.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 16777619) >>> 0;
    h2 = Math.imul(h2 + c, 2246822519) >>> 0;
  }
  return `${h1.toString(16).padStart(8, "0")}${h2.toString(16).padStart(8, "0")}`;
}

/** El archivo de una copia y sus cifras. */
export function makeBackup(data: NgData, kind: string, db: string): { text: string; meta: BackupMeta } {
  const body = backupData(data);
  const inner = JSON.stringify(body);
  const at = new Date().toISOString();
  const meta: BackupMeta = {
    id: at.replace(/[:.]/g, "-"),
    at,
    kind,
    hash: backupHash(inner),
    bytes: inner.length,
    counts: backupCounts(body),
    db,
  };
  return { text: `{"version":1,"kind":"${kind}","at":"${at}","data":${inner}}`, meta };
}

/** Lee una copia (de aquí, del escritorio o del panel web). Lanza un error si no lo es. */
export function cleanBackup(input: unknown): Obj {
  const src = isObj(input) && isObj(input.data) ? input.data : isObj(input) ? input : null;
  if (!src || !BACKUP_COLS.some(([c]) => Array.isArray(src[c]))) throw new Error("Ese archivo no es una copia de Negocio.");
  const out: Obj = {};
  if (isObj(src.settings)) {
    const s = { ...src.settings };
    delete s.updatedAt;
    out.settings = s;
  }
  for (const [col] of BACKUP_COLS) {
    const seen = new Set<string>();
    out[col] = (Array.isArray(src[col]) ? (src[col] as unknown[]) : []).filter((x) => {
      if (!isObj(x)) return false;
      const id = typeof x.id === "string" ? x.id : "";
      if (!id || id.length > 80 || seen.has(id)) return false;
      seen.add(id);
      return true;
    });
  }
  return out;
}

/* ── Campañas: objetivo, enlace y anuncios (como `campaigns.rs` del escritorio) ── */

/** Los objetivos, con los nombres de Meta: clave, nombre y para qué sirve. */
export const OBJECTIVES: [string, string, string][] = [
  ["awareness", "Reconocimiento", "Que te conozca más gente"],
  ["traffic", "Tráfico", "Que entren a tu página"],
  ["engagement", "Interacción", "Que comenten, guarden y escriban"],
  ["leads", "Clientes potenciales", "Que dejen sus datos o pidan precio"],
  ["app", "Promoción de la app", "Que la instalen y la usen"],
  ["sales", "Ventas", "Que compren o contraten"],
];

/** Cómo va un anuncio. */
export const AD_STATUS: [string, string][] = [
  ["draft", "Preparado"],
  ["active", "En circulación"],
  ["paused", "En pausa"],
  ["done", "Terminado"],
];

export interface NgAd {
  id: string;
  name: string;
  postId?: string;
  channel: string;
  status: string;
  url?: string;
  budget: number;
  spent: number;
  reach: number;
  clicks: number;
  leads: number;
  [key: string]: unknown;
}

/** La dirección tal como se guarda: con `https://` si no lo trae; nada si no es una dirección web. */
export function cleanLink(v: string): string | null {
  const t = v.trim();
  if (!t) return "";
  const lower = t.toLowerCase();
  let full: string;
  if (lower.startsWith("https://") || lower.startsWith("http://")) full = t;
  else if (t.includes("://") || t.startsWith("/")) return null;
  else full = `https://${t}`;
  const host = (full.split("://")[1] || "").split(/[/?#]/)[0] || "";
  const ok = host.includes(".") && !host.startsWith(".") && !host.endsWith(".") && !/\s/.test(full) && /^[\p{L}\p{N}.:-]+$/u.test(host);
  return ok ? full.slice(0, 500) : null;
}

export function adsOf(c: object): NgAd[] {
  const ads = (c as Record<string, unknown>).ads;
  return Array.isArray(ads) ? ads.filter(isObj).map((a) => a as NgAd) : [];
}

export function adTotals(ads: NgAd[]): { active: number; budget: number; spent: number; reach: number; clicks: number; leads: number; cpc: number | null } {
  const sum = (f: (a: NgAd) => number) => round2(ads.reduce((s, a) => s + (Number(f(a)) || 0), 0));
  const spent = sum((a) => a.spent);
  const clicks = sum((a) => a.clicks);
  return {
    active: ads.filter((a) => a.status === "active").length,
    budget: sum((a) => a.budget),
    spent,
    reach: sum((a) => a.reach),
    clicks,
    leads: sum((a) => a.leads),
    cpc: clicks > 0 && spent > 0 ? spent / clicks : null,
  };
}

/** Guarda un anuncio y pone al día lo gastado de la campaña (nunca menos que lo de sus anuncios). */
export function withAd<C extends { spent?: number }>(c: C, ad: NgAd): C {
  const ads = adsOf(c);
  const before = Number(ads.find((a) => a.id === ad.id)?.spent) || 0;
  const next = ads.some((a) => a.id === ad.id) ? ads.map((a) => (a.id === ad.id ? ad : a)) : [...ads, ad];
  const spent = Math.max(0, (Number(c.spent) || 0) - before + (Number(ad.spent) || 0));
  return { ...c, ads: next, spent: round2(Math.max(spent, next.reduce((s, a) => s + (Number(a.spent) || 0), 0))) };
}

export function withoutAd<C extends { spent?: number }>(c: C, id: string): C {
  const ads = adsOf(c);
  const gone = Number(ads.find((a) => a.id === id)?.spent) || 0;
  const next = ads.filter((a) => a.id !== id);
  const spent = Math.max(0, (Number(c.spent) || 0) - gone);
  return { ...c, ads: next, spent: round2(Math.max(spent, next.reduce((s, a) => s + (Number(a.spent) || 0), 0))) };
}

/* ── Logos extra y documentos de marca (como `negocio.rs` del escritorio) ── */

/** Las versiones del logo: clave, nombre y la nota. La principal es `settings.logo`. */
export const LOGO_SLOTS: [string, string, string][] = [
  ["main", "Principal", "Sale en tus documentos."],
  ["light", "Para fondos oscuros", "La versión clara."],
  ["icon", "Icono", "El símbolo solo."],
  ["mono", "Un solo color", "Para sellos y grabados."],
];

/** Un archivo de «Documentos de marca» (`brand.files[]`) o un logo extra (`brand.logos[slot]`). */
export interface BrandFile {
  id: string;
  fileId: string;
  bucket?: string;
  path?: string;
  name: string;
  type: string;
  size: number;
  addedAt: string;
}

function brandFileOf(v: Obj): BrandFile {
  return {
    id: str(v, "id"),
    fileId: str(v, "fileId"),
    bucket: str(v, "bucket") || undefined,
    path: str(v, "path") || undefined,
    name: str(v, "name"),
    type: str(v, "type"),
    size: Number(v.size) || 0,
    addedAt: str(v, "addedAt"),
  };
}

/** La entrada de un archivo subido a Supabase Storage (la misma forma que guarda el escritorio). */
export function brandFileEntry(
  ref: { id: string; bucket: string; path: string; name: string; type: string; size: number },
  entryId: string,
  addedAt: string,
): BrandFile {
  return { id: entryId, fileId: ref.id, bucket: ref.bucket, path: ref.path, name: ref.name, type: ref.type, size: ref.size, addedAt };
}

export const brandFiles = (s: NgSettings): BrandFile[] => {
  const list = brandOf(s).files;
  return Array.isArray(list) ? list.filter(isObj).map(brandFileOf) : [];
};

export function brandLogo(s: NgSettings, slot: string): BrandFile | null {
  const logos = brandOf(s).logos;
  const v = isObj(logos) ? logos[slot] : null;
  return isObj(v) ? brandFileOf(v) : null;
}

/** Añade un documento de marca (el más nuevo primero). */
export const withBrandFile = (s: NgSettings, f: BrandFile): NgSettings => withBrand(s, { files: [f, ...(Array.isArray(brandOf(s).files) ? (brandOf(s).files as unknown[]) : [])] });

export const withoutBrandFile = (s: NgSettings, id: string): NgSettings =>
  withBrand(s, { files: (Array.isArray(brandOf(s).files) ? (brandOf(s).files as unknown[]) : []).filter((x) => !(isObj(x) && x.id === id)) });

export const withBrandLogo = (s: NgSettings, slot: string, f: BrandFile): NgSettings =>
  withBrand(s, { logos: { ...(isObj(brandOf(s).logos) ? (brandOf(s).logos as Obj) : {}), [slot]: f } });

/** Quita un logo; el principal es `settings.logo`. */
export function withoutLogo(s: NgSettings, slot: string): NgSettings {
  if (slot === "main") return { ...s, logo: "" };
  const logos = { ...(isObj(brandOf(s).logos) ? (brandOf(s).logos as Obj) : {}) };
  delete logos[slot];
  return withBrand(s, { logos });
}

/** «PDF · 1,2 MB · 3 dic». */
export function brandFileMeta(f: BrandFile, date: (iso: string) => string): string {
  const size = f.size > 1_000_000 ? `${(f.size / 1_000_000).toFixed(1).replace(".", ",")} MB` : `${Math.max(1, Math.round(f.size / 1000))} KB`;
  return [f.type === "application/pdf" ? "PDF" : "Imagen", size, f.addedAt ? date(f.addedAt) : ""].filter(Boolean).join(" · ");
}

/** Tu identidad como una marca más en Marketing (la que ya estaba se pone al día), como `to_marketing`. */
export function toMarketing(s: NgSettings, existing: NgBrandLike | null, id: string, order: number): NgBrandLike {
  const hexes = brandColors(s).map((c) => c.hex);
  const family = (k: string) => FONT_NAMES[k];
  const fonts: string[] = [];
  for (const k of [brandText(s, "headingFont"), brandText(s, "bodyFont")]) {
    const f = family(k);
    if (f && !fonts.includes(f)) fonts.push(f);
  }
  const b: NgBrandLike = existing ? { ...existing } : { id, name: "", order, cadence: 3 };
  b.name = sText(s, "name") || "Mi negocio";
  if (sText(s, "industry")) b.industry = sText(s, "industry");
  if (brandText(s, "voice")) b.tone = brandText(s, "voice");
  b.fonts = fonts.join(", ");
  b.colors = {
    ...(isObj(b.colors) ? b.colors : {}),
    primary: hexes[0] || "#1d2126",
    secondary: hexes[1] || "#00b8d4",
    accent: hexes[2] || "#1f9d46",
  };
  if (brandText(s, "guidelines")) b.guidelines = brandText(s, "guidelines");
  const site = sText(s, "website");
  if (site) b.link = /^https?:\/\//.test(site) ? site : `https://${site}`;
  b.own = true;
  return b;
}

export interface NgBrandLike {
  id: string;
  name: string;
  [key: string]: unknown;
}

const FONT_NAMES: Record<string, string> = {
  inter: "Inter",
  "dm-sans": "DM Sans",
  poppins: "Poppins",
  montserrat: "Montserrat",
  outfit: "Outfit",
  "space-grotesk": "Space Grotesk",
  nunito: "Nunito",
  playfair: "Playfair Display",
  fraunces: "Fraunces",
};

/* ── Datos fiscales por espacio (un cliente que factura con varias empresas) ── */

export interface BillingProfile {
  id: string;
  label: string;
  legalName: string;
  taxId: string;
  address: string;
  email: string;
  spaceId?: string;
  [key: string]: unknown;
}

export function billingProfiles(c: object | null | undefined): BillingProfile[] {
  const list = c ? (c as Obj).billingProfiles : null;
  return Array.isArray(list)
    ? list.filter(isObj).map((b) => ({
        ...b,
        id: str(b, "id"),
        label: str(b, "label"),
        legalName: str(b, "legalName"),
        taxId: str(b, "taxId"),
        address: str(b, "address"),
        email: str(b, "email"),
        spaceId: str(b, "spaceId") || undefined,
      }))
    : [];
}

/** Los datos fiscales que tocan a un espacio con ese cliente: los atados al espacio, o los elegidos. */
export function billingProfileFor(space: NgSpace, customer: object): BillingProfile | null {
  const list = billingProfiles(customer);
  return list.find((b) => b.spaceId && b.spaceId === space.id) || list.find((b) => space.billingProfileId && b.id === space.billingProfileId) || null;
}

/** La copia del cliente en un documento con los datos del perfil encima (razón social, RIF, dirección y correo). */
export function docCustomerWith(copy: Obj, b: BillingProfile): Obj {
  const out = { ...copy };
  if (b.legalName.trim()) out.company = b.legalName.trim();
  if (b.taxId.trim()) out.taxId = b.taxId.trim();
  if (b.address.trim()) out.address = b.address.trim();
  if (b.email.trim()) out.email = b.email.trim();
  return out;
}

/**
 * Guarda en el cliente los datos fiscales con los que factura un espacio (como `space_save_billing`).
 * Devuelve el cliente cambiado, o nada si no hay que cambiarlo.
 */
export function customerWithSpaceBilling(
  c: Obj,
  space: NgSpace,
  fields: { legalName: string; taxId: string; address: string; email: string },
  newId: string,
): Obj | null {
  const list = billingProfiles(c);
  const empty = !fields.legalName.trim() && !fields.taxId.trim() && !fields.address.trim() && !fields.email.trim();
  let i = list.findIndex((b) => b.spaceId === space.id);
  if (i < 0) i = list.findIndex((b) => space.billingProfileId && b.id === space.billingProfileId && !b.spaceId);
  if (i < 0 && empty) return null;
  const raw = Array.isArray(c.billingProfiles) ? (c.billingProfiles as unknown[]).filter(isObj) : [];
  let next: Obj[];
  if (i >= 0 && empty) {
    // Sin datos propios: el espacio vuelve a facturar con los del cliente.
    next = raw.map((b, j) => {
      if (j !== i) return b;
      const out = { ...b };
      delete out.spaceId;
      return out;
    });
  } else if (i >= 0) {
    next = raw.map((b, j) =>
      j === i
        ? { ...b, spaceId: space.id, label: space.name, legalName: fields.legalName.trim(), taxId: fields.taxId.trim(), address: fields.address.trim(), email: fields.email.trim() }
        : b,
    );
  } else {
    next = [
      ...raw,
      { id: newId, label: space.name, legalName: fields.legalName.trim(), taxId: fields.taxId.trim(), address: fields.address.trim(), email: fields.email.trim(), spaceId: space.id },
    ];
  }
  return { ...c, billingProfiles: next };
}

/* ── El filtro por espacio (como `filter_snapshot_in` del escritorio) ── */

const projectSpaceOf = (data: NgData, projectId?: string): string => {
  const p = projectId ? data.projects.find((x) => x.id === projectId) : null;
  return p ? spaceOf(p) : "";
};
const brandSpaceOf = (data: NgData, own: string, brandId?: string): string => {
  if (own) return own;
  const b = brandId ? data.brands.find((x) => x.id === brandId) : null;
  return b ? spaceOf(b) : "";
};

/** El espacio efectivo de una tarea: el de su proyecto; sin proyecto, el suyo. */
export const taskSpaceOf = (data: NgData, t: { projectId?: string }): string => projectSpaceOf(data, t.projectId) || spaceOf(t);

/**
 * Lo de un solo espacio (y sus subdivisiones): proyectos, tareas, horas, documentos, gastos, leads,
 * campañas, publicaciones y páginas. Clientes, catálogo, formas de cobro, proveedores, categorías,
 * marcas y espacios se quedan todos (son del negocio entero). Vacío: todo tal cual.
 */
export function filterBySpace(data: NgData, spaceId: string): NgData {
  if (!spaceId) return data;
  const allowed = new Set(withDescendants(data.spaces, spaceId));
  const ok = (s: string) => Boolean(s) && allowed.has(s);
  const entrySpace = (e: { projectId?: string; taskId?: string }) => {
    const byProject = projectSpaceOf(data, e.projectId);
    if (byProject) return byProject;
    const t = e.taskId ? data.tasks.find((x) => x.id === e.taskId) : null;
    return (t && taskSpaceOf(data, t)) || spaceOf(e);
  };
  return {
    ...data,
    projects: data.projects.filter((p) => ok(spaceOf(p))),
    tasks: data.tasks.filter((t) => ok(taskSpaceOf(data, t))),
    time: data.time.filter((e) => ok(entrySpace(e))),
    docs: data.docs.filter((d) => ok(projectSpaceOf(data, d.projectId) || spaceOf(d))),
    expenses: data.expenses.filter((x) => ok(spaceOf(x))),
    leads: data.leads.filter((l) => ok(brandSpaceOf(data, spaceOf(l), l.brandId))),
    campaigns: data.campaigns.filter((c) => ok(brandSpaceOf(data, spaceOf(c), c.brandId))),
    posts: data.posts.filter((p) => ok(brandSpaceOf(data, spaceOf(p), p.brandId))),
    pages: data.pages.filter((pg) => ok(projectSpaceOf(data, typeof pg.projectId === "string" ? pg.projectId : "") || spaceOf(pg))),
  };
}

/** Las colecciones cuyas filas pueden llevar su espacio en `spaceId`. */
export const SPACED_COLS = ["projects", "tasks", "time", "docs", "expenses", "leads", "campaigns", "posts", "pages", "brands"] as const;

/**
 * Lo nuevo creado con un espacio a la vista se queda en ese espacio, si no tiene otro por su
 * proyecto o su marca (como `stamp_space` del escritorio), para que no desaparezca al guardarse.
 */
export function stampSpace(data: NgData, col: string, item: Obj, spaceId: string): Obj {
  if (!spaceId || !(SPACED_COLS as readonly string[]).includes(col) || spaceOf(item)) return item;
  if (typeof item.projectId === "string" && projectSpaceOf(data, item.projectId)) return item;
  if (typeof item.brandId === "string" && item.brandId) {
    const b = data.brands.find((x) => x.id === item.brandId);
    if (b && spaceOf(b)) return item;
  }
  return { ...item, spaceId };
}

/* ── Copias automáticas (como `scheduled_backup` del escritorio) ── */

/** Si se hacen copias automáticas (salvo que se apagaran). */
export const backupAutoOn = (s: NgSettings): boolean => !(isObj(s.backup) && s.backup.auto === false);

/** Cuántas automáticas se guardan (de 3 a 60, 14 si no se dice). */
export function backupKeep(s: NgSettings): number {
  const n = Math.round(Number(isObj(s.backup) ? s.backup.keep : 0) || 0);
  return n <= 0 ? 14 : Math.min(60, Math.max(3, n));
}

/** El día (en la hora del teléfono) de una fecha ISO. */
export function localDayOf(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** Un documento nuevo de un cliente con datos fiscales por espacio lleva los de su espacio. */
export function withDocBilling(data: NgData, doc: NgDoc): NgDoc {
  if (!doc.customerId) return doc;
  const c = data.customers.find((x) => x.id === doc.customerId);
  if (!c || !billingProfiles(c).length) return doc;
  const sid = projectSpaceOf(data, doc.projectId) || spaceOf(doc);
  const space = data.spaces.find((x) => x.id === sid);
  const b = space ? billingProfileFor(space, c) : null;
  return b ? { ...doc, customer: docCustomerWith((doc.customer || {}) as Obj, b) as NgDoc["customer"] } : doc;
}
