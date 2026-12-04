// Páginas de Negocio (como src/negocio-paginas.js y negocio-enlaces.js de la web):
// notas, guías, briefs y actas hechas de bloques, que cuelgan unas de otras y
// nombran tareas (CF-12), documentos (FAC-2026-0001) u otras [[páginas]].

import { findTaskByKey, ngUid, projectName, taskKey } from "./negocio-calc";
import type { NgData, NgDoc, NgPage, NgTask } from "./negocio-types";

export type PageBlockKind =
  | "p"
  | "h1"
  | "h2"
  | "h3"
  | "bullet"
  | "number"
  | "todo"
  | "quote"
  | "callout"
  | "code"
  | "divider"
  | "image"
  | "link"
  | "subpage"
  | "toggle"
  | "table"
  | "bookmark"
  | "video"
  | "file"
  | "toc";

export interface PageBlock {
  id: string;
  kind: PageBlockKind | string;
  text?: string;
  body?: string;
  open?: boolean;
  rows?: string[][];
  header?: boolean;
  size?: number;
  checked?: boolean;
  emoji?: string;
  url?: string;
  target?: "page" | "task" | "doc" | string;
  ref?: string;
  [key: string]: unknown;
}

type GravityName =
  | "list-ul"
  | "list-check"
  | "square-check"
  | "comment"
  | "bulb"
  | "code-fork"
  | "minus"
  | "picture"
  | "link"
  | "square-article"
  | "chevron-right"
  | "layout-cells-large"
  | "globe"
  | "video"
  | "paperclip"
  | "file-text";

export const PAGE_KINDS: Record<string, { label: string; icon: GravityName; placeholder: string }> = {
  p: { label: "Texto", icon: "square-article", placeholder: "Escribe aquí. Usa # para títulos, - para listas o [] para pendientes" },
  h1: { label: "Título", icon: "square-article", placeholder: "Título" },
  h2: { label: "Subtítulo", icon: "square-article", placeholder: "Subtítulo" },
  h3: { label: "Encabezado", icon: "square-article", placeholder: "Encabezado" },
  bullet: { label: "Lista", icon: "list-ul", placeholder: "Elemento" },
  number: { label: "Lista numerada", icon: "list-check", placeholder: "Elemento" },
  todo: { label: "Pendiente", icon: "square-check", placeholder: "Por hacer" },
  quote: { label: "Cita", icon: "comment", placeholder: "Cita" },
  callout: { label: "Destacado", icon: "bulb", placeholder: "Algo que no se debe pasar por alto" },
  code: { label: "Código", icon: "code-fork", placeholder: "Código" },
  divider: { label: "Separador", icon: "minus", placeholder: "" },
  image: { label: "Imagen", icon: "picture", placeholder: "Pie de foto (opcional)" },
  link: { label: "Enlace", icon: "link", placeholder: "" },
  subpage: { label: "Subpágina", icon: "file-text", placeholder: "" },
  toggle: { label: "Desplegable", icon: "chevron-right", placeholder: "Título del desplegable" },
  table: { label: "Tabla", icon: "layout-cells-large", placeholder: "" },
  bookmark: { label: "Enlace web", icon: "globe", placeholder: "Título del enlace (opcional)" },
  video: { label: "Vídeo", icon: "video", placeholder: "Pie del vídeo (opcional)" },
  file: { label: "PDF", icon: "paperclip", placeholder: "Nombre del documento" },
  toc: { label: "Índice", icon: "list-ul", placeholder: "" },
};

/** Los tipos convertibles al editar en el teléfono. */
export const EDITABLE_KINDS: PageBlockKind[] = [
  "p",
  "h1",
  "h2",
  "h3",
  "bullet",
  "number",
  "todo",
  "quote",
  "callout",
  "code",
  "toggle",
  "divider",
];
export const TEXTUAL_KINDS = new Set([
  "p",
  "h1",
  "h2",
  "h3",
  "bullet",
  "number",
  "todo",
  "quote",
  "callout",
  "code",
  "toggle",
]);

export function blockHasVisibleContent(b: PageBlock): boolean {
  if ((b.text || "").trim()) return true;
  if (b.kind === "toggle" && (b.body || "").trim()) return true;
  if (b.kind === "table" && Array.isArray(b.rows) && b.rows.length > 0) return true;
  if (
    b.kind === "link" ||
    b.kind === "subpage" ||
    b.kind === "image" ||
    b.kind === "divider" ||
    b.kind === "toc" ||
    ((b.kind === "bookmark" || b.kind === "video" || b.kind === "file") && Boolean(b.url))
  ) {
    return true;
  }
  return false;
}

export function pageHeadings(blocks: PageBlock[]): { id: string; level: 1 | 2 | 3; text: string }[] {
  const out: { id: string; level: 1 | 2 | 3; text: string }[] = [];
  for (const b of blocks) {
    if ((b.kind === "h1" || b.kind === "h2" || b.kind === "h3") && (b.text || "").trim()) {
      out.push({
        id: b.id,
        level: b.kind === "h1" ? 1 : b.kind === "h2" ? 2 : 3,
        text: (b.text || "").trim(),
      });
    }
  }
  return out;
}

export function videoProvider(url?: string | null): string {
  try {
    const host = new URL(String(url || "").trim()).hostname.replace(/^www\.|^m\./, "");
    if (host === "youtu.be" || host.endsWith("youtube.com")) return "YouTube";
    if (host.endsWith("vimeo.com")) return "Vimeo";
    if (host.endsWith("loom.com")) return "Loom";
    return host || "Vídeo";
  } catch {
    return "Vídeo";
  }
}

/** Al empezar una línea con #, ##, -, 1., [], > o ``` se convierte sola, como en la web. */
const SHORTCUTS: [RegExp, PageBlockKind][] = [
  [/^###\s/, "h3"],
  [/^##\s/, "h2"],
  [/^#\s/, "h1"],
  [/^[-*]\s/, "bullet"],
  [/^1[.)]\s/, "number"],
  [/^\[ ?\]\s/, "todo"],
  [/^>\s/, "quote"],
  [/^```$/, "code"],
  [/^---$/, "divider"],
];

export function applyShortcut(text: string): { kind: PageBlockKind; text: string } | null {
  for (const [re, kind] of SHORTCUTS) {
    const m = re.exec(text);
    if (m) return { kind, text: text.slice(m[0].length) };
  }
  return null;
}

export const pageBlock = (kind: PageBlockKind, text = "", extra: Partial<PageBlock> = {}): PageBlock => ({
  id: ngUid(),
  kind,
  text,
  checked: false,
  ...extra,
});

// Las mismas plantillas que la web. El icono (un emoji) es un dato de la página:
// la web lo muestra; el teléfono usa sus iconos de siempre.
export const PAGE_TEMPLATES: Record<
  string,
  { label: string; emoji: string; note: string; icon: "file-text" | "persons" | "flag" | "book" | "rocket" | "megaphone" | "arrows-rotate-right"; blocks: () => PageBlock[] }
> = {
  blank: { label: "En blanco", emoji: "", note: "Una página vacía.", icon: "file-text", blocks: () => [] },
  meeting: {
    label: "Notas de reunión",
    emoji: "🤝",
    note: "Asistentes, temas, acuerdos y próximos pasos.",
    icon: "persons",
    blocks: () => [
      pageBlock("callout", "Fecha, lugar y objetivo de la reunión.", { emoji: "📅" }),
      pageBlock("h2", "Asistentes"),
      pageBlock("bullet"),
      pageBlock("h2", "Temas"),
      pageBlock("bullet"),
      pageBlock("h2", "Acuerdos"),
      pageBlock("todo"),
      pageBlock("h2", "Próximos pasos"),
      pageBlock("todo", "Crear las tareas: escribe su clave (CF-12) para enlazarlas"),
    ],
  },
  brief: {
    label: "Brief de proyecto",
    emoji: "🎯",
    note: "Objetivos, público, alcance y fechas clave.",
    icon: "flag",
    blocks: () => [
      pageBlock("callout", "En una frase: qué vamos a hacer y para quién.", { emoji: "🎯" }),
      pageBlock("h2", "Objetivos"),
      pageBlock("number"),
      pageBlock("h2", "Público"),
      pageBlock("p"),
      pageBlock("h2", "Qué incluye"),
      pageBlock("bullet"),
      pageBlock("h2", "Qué no incluye"),
      pageBlock("bullet"),
      pageBlock("h2", "Fechas clave"),
      pageBlock("bullet"),
      pageBlock("h2", "Enlaces"),
      pageBlock("p", "Tareas, documentos o páginas: escribe su clave, su número o [[su título]]."),
    ],
  },
  guide: {
    label: "Guía o proceso",
    emoji: "📚",
    note: "Cómo se hace algo, paso a paso.",
    icon: "book",
    blocks: () => [
      pageBlock("p", "Para qué sirve esta guía y cuándo usarla."),
      pageBlock("h2", "Pasos"),
      pageBlock("number"),
      pageBlock("h2", "Herramientas"),
      pageBlock("bullet"),
      pageBlock("h2", "Preguntas frecuentes"),
      pageBlock("h3"),
      pageBlock("p"),
    ],
  },
  launch: {
    label: "Checklist de lanzamiento",
    emoji: "🚀",
    note: "Lo que hay que tener listo antes, durante y después.",
    icon: "rocket",
    blocks: () => [
      pageBlock("h2", "Antes"),
      pageBlock("todo", "Textos y capturas listos"),
      pageBlock("todo", "Pruebas en teléfonos reales"),
      pageBlock("todo", "Ficha de la tienda revisada"),
      pageBlock("h2", "El día"),
      pageBlock("todo", "Publicar"),
      pageBlock("todo", "Anunciarlo en redes"),
      pageBlock("h2", "Después"),
      pageBlock("todo", "Responder reseñas y mensajes"),
      pageBlock("todo", "Medir resultados"),
    ],
  },
  content: {
    label: "Idea de contenido",
    emoji: "📣",
    note: "Gancho, guion y copy para una publicación.",
    icon: "megaphone",
    blocks: () => [
      pageBlock("callout", "Marca, formato y objetivo (atraer, enseñar, vender o cuidar a la comunidad).", { emoji: "📣" }),
      pageBlock("h2", "Gancho"),
      pageBlock("p"),
      pageBlock("h2", "Guion"),
      pageBlock("number"),
      pageBlock("h2", "Copy"),
      pageBlock("p"),
      pageBlock("h2", "Llamada a la acción"),
      pageBlock("p"),
    ],
  },
  retro: {
    label: "Retrospectiva",
    emoji: "🔁",
    note: "Qué salió bien, qué mejorar y qué cambiar.",
    icon: "arrows-rotate-right",
    blocks: () => [
      pageBlock("h2", "Qué salió bien"),
      pageBlock("bullet"),
      pageBlock("h2", "Qué mejorar"),
      pageBlock("bullet"),
      pageBlock("h2", "Qué haremos distinto"),
      pageBlock("todo"),
    ],
  },
};

export function newPage(
  data: NgData,
  { title = "", parentId = "", projectId = "", customerId = "", template = "blank" }: {
    title?: string;
    parentId?: string;
    projectId?: string;
    customerId?: string;
    template?: string;
  } = {},
): NgPage {
  const t = PAGE_TEMPLATES[template] || PAGE_TEMPLATES.blank;
  const parent = parentId ? data.pages.find((p) => p.id === parentId) : null;
  const blocks = t.blocks();
  return {
    id: ngUid(),
    title,
    icon: template === "blank" ? "" : t.emoji,
    cover: null,
    parentId,
    customerId: customerId || (parent?.customerId as string) || "",
    projectId: projectId || parent?.projectId || "",
    favorite: false,
    order: Date.now(),
    blocks: blocks.length ? blocks : [pageBlock("p")],
  };
}

// ── Árbol ──

export const pageTitle = (p?: NgPage | null): string => (p?.title || "").trim() || "Sin título";
export const pageBlocks = (p?: NgPage | null): PageBlock[] => (p?.blocks || []) as PageBlock[];
const byOrder = (a: NgPage, b: NgPage) =>
  (Number(a.order) || 0) - (Number(b.order) || 0) || pageTitle(a).localeCompare(pageTitle(b));

export const childrenOf = (data: NgData, id: string): NgPage[] =>
  data.pages.filter((p) => p.parentId === id).sort(byOrder);

export const isRootPage = (data: NgData, p: NgPage): boolean =>
  !p.parentId || !data.pages.some((x) => x.id === p.parentId);

export function ancestors(data: NgData, p: NgPage): NgPage[] {
  const out: NgPage[] = [];
  const seen = new Set<string>();
  let cur = p.parentId ? data.pages.find((x) => x.id === p.parentId) : undefined;
  while (cur && !seen.has(cur.id)) {
    seen.add(cur.id);
    out.unshift(cur);
    cur = cur.parentId ? data.pages.find((x) => x.id === cur?.parentId) : undefined;
  }
  return out;
}

/** La página y todo lo que cuelga de ella. */
export function pageFamily(data: NgData, p: NgPage): NgPage[] {
  const out = [p];
  for (let i = 0; i < out.length; i += 1) out.push(...childrenOf(data, out[i].id));
  return out;
}

export const pageText = (p: NgPage): string =>
  [p.title || "", ...pageBlocks(p).map((b) => b.text || "")].join("\n");

const PROSE_KINDS = new Set(["p", "callout", "quote", "bullet", "number", "todo"]);

/** Texto plano de una línea: sin **, ~~, `, [[ ]] ni enlaces en Markdown. */
export function plainText(text: string): string {
  return String(text || "")
    .replace(/\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/g, "$1")
    .replace(/\[\[([^\]\n]+)\]\]/g, "$1")
    .replace(/\*\*([^*\n]+)\*\*/g, "$1")
    .replace(/~~([^~\n]+)~~/g, "$1")
    .replace(/`([^`\n]+)`/g, "$1")
    .replace(/(^|\s)\*([^*\n]+)\*(?=\s|$)/g, "$1$2")
    .replace(/\s+/g, " ")
    .trim();
}

export function pageSummary(p: NgPage): string {
  const blocks = pageBlocks(p);
  const first =
    blocks.find((b) => PROSE_KINDS.has(String(b.kind)) && (b.text || "").trim()) ||
    blocks.find((b) => TEXTUAL_KINDS.has(String(b.kind)) && (b.text || "").trim());
  return plainText(first?.text || "").slice(0, 140);
}

export function todoProgress(p: NgPage): { done: number; total: number } {
  const todos = pageBlocks(p).filter((b) => b.kind === "todo");
  return { done: todos.filter((b) => b.checked).length, total: todos.length };
}

// ── Texto con enlaces ──

export type RichSegment =
  | { type: "text"; value: string }
  | { type: "code" | "bold" | "strike" | "em"; value: string }
  | { type: "url"; value: string; href: string }
  | { type: "page"; value: string; page: NgPage | null }
  | { type: "doc"; value: string; doc: NgDoc }
  | { type: "task"; value: string; task: NgTask };

// Sin grupos con nombre ni lookbehind, para que valga en cualquier motor.
const TOKENS =
  /(`[^`\n]+`)|(\[[^\]\n]+\]\(https?:\/\/[^\s)]+\))|(\[\[[^\]\n]{1,120}\]\])|(https?:\/\/[^\s<>]+[^\s<>().,;:!?'"\]])|(\b(?:FAC|COT|REC|PRO)-\d{4}-\d{4,}\b)|(\b[A-Z][A-Z0-9]{0,5}-\d{1,5}\b)|(\*\*[^*\n]+\*\*)|(~~[^~\n]+~~)|(\*[^*\n]+\*)/g;

const safeHref = (href: string): string | null => (/^https?:\/\//i.test(href) ? href : null);

export function pageByTitle(data: NgData, title: string): NgPage | null {
  const t = title.trim().toLowerCase();
  return t ? data.pages.find((p) => (p.title || "").trim().toLowerCase() === t) || null : null;
}

/** El texto en piezas: trozos sueltos y enlaces a tareas, documentos, páginas o webs. */
export function tokenize(text: string, data: NgData | null): RichSegment[] {
  const s = String(text || "");
  const out: RichSegment[] = [];
  let last = 0;
  const push = (seg: RichSegment) => {
    const prev = out[out.length - 1];
    if (seg.type === "text" && prev?.type === "text") prev.value += seg.value;
    else out.push(seg);
  };
  TOKENS.lastIndex = 0;
  let m: RegExpExecArray | null;
  while ((m = TOKENS.exec(s))) {
    const raw = m[0];
    const at = m.index;
    if (at > last) push({ type: "text", value: s.slice(last, at) });
    last = at + raw.length;
    const [, code, mdlink, page, url, doc, task, bold, strike, em] = m;
    if (code) push({ type: "code", value: raw.slice(1, -1) });
    else if (mdlink) {
      const mm = /^\[([^\]]+)\]\((.+)\)$/.exec(raw);
      const href = mm ? safeHref(mm[2]) : null;
      push(href && mm ? { type: "url", value: mm[1], href } : { type: "text", value: raw });
    } else if (page) {
      const title = raw.slice(2, -2).trim();
      push({ type: "page", value: title, page: data ? pageByTitle(data, title) : null });
    } else if (url) push({ type: "url", value: raw.replace(/^https?:\/\/(www\.)?/, ""), href: raw });
    else if (doc) {
      const d = data?.docs.find((x) => x.number === raw);
      push(d ? { type: "doc", value: raw, doc: d } : { type: "text", value: raw });
    } else if (task) {
      const t = data ? findTaskByKey(data, raw) : null;
      push(t ? { type: "task", value: raw, task: t } : { type: "text", value: raw });
    } else if (bold) push({ type: "bold", value: raw.slice(2, -2) });
    else if (strike) push({ type: "strike", value: raw.slice(2, -2) });
    else if (em) {
      const before = at > 0 ? s[at - 1] : "";
      const after = s[at + raw.length] || "";
      if (/[\w*]/.test(before) || /[\w*]/.test(after)) push({ type: "text", value: raw });
      else push({ type: "em", value: raw.slice(1, -1) });
    } else push({ type: "text", value: raw });
  }
  if (last < s.length) push({ type: "text", value: s.slice(last) });
  return out;
}

/** Qué tareas, páginas y documentos nombra un texto. */
export function mentionsIn(text: string, data: NgData): { task: Set<string>; page: Set<string>; doc: Set<string> } {
  const found = { task: new Set<string>(), page: new Set<string>(), doc: new Set<string>() };
  for (const seg of tokenize(text, data)) {
    if (seg.type === "task") found.task.add(seg.task.id);
    else if (seg.type === "doc") found.doc.add(seg.doc.id);
    else if (seg.type === "page" && seg.page) found.page.add(seg.page.id);
  }
  return found;
}

/** Quién nombra algo: páginas y tareas que lo mencionan o lo enlazan. */
export function backlinks(
  data: NgData,
  kind: "page" | "task" | "doc",
  id: string,
): { kind: "page" | "task"; item: NgPage | NgTask }[] {
  const out: { kind: "page" | "task"; item: NgPage | NgTask }[] = [];
  for (const p of data.pages) {
    if (kind === "page" && p.id === id) continue;
    const named =
      mentionsIn(pageText(p), data)[kind].has(id) ||
      pageBlocks(p).some(
        (b) =>
          (b.kind === "link" && b.target === kind && b.ref === id) ||
          (kind === "page" && b.kind === "subpage" && b.ref === id),
      );
    if (named) out.push({ kind: "page", item: p });
  }
  for (const t of data.tasks) {
    if (kind === "task" && t.id === id) continue;
    const text = [t.description || "", ...(t.comments || []).map((c) => c.text)].join("\n");
    const refs = Array.isArray(t.refs) ? (t.refs as { kind?: string; ref?: string }[]) : [];
    if (mentionsIn(text, data)[kind].has(id) || refs.some((r) => r.kind === kind && r.ref === id)) {
      out.push({ kind: "task", item: t });
    }
  }
  return out;
}

/** Al renombrar una página, los [[enlaces]] que la nombran siguen apuntándola. */
export function renamePageRefs(data: NgData, from: string, to: string): NgPage[] {
  const a = from.trim();
  const b = to.trim();
  if (!a || !b || a.toLowerCase() === b.toLowerCase()) return [];
  const re = new RegExp(`\\[\\[\\s*${a.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*\\]\\]`, "gi");
  const changed: NgPage[] = [];
  for (const p of data.pages) {
    const blocks = pageBlocks(p);
    if (!blocks.some((x) => re.test(x.text || ""))) continue;
    re.lastIndex = 0;
    changed.push({
      ...p,
      blocks: blocks.map((x) => ({ ...x, text: (x.text || "").replace(re, `[[${b}]]`) })),
    });
  }
  return changed;
}

// ── Markdown (para compartir) ──

export function toMarkdown(page: NgPage, data: NgData, origin: string): string {
  const lines = [`# ${pageTitle(page)}`, ""];
  let n = 0;
  for (const b of pageBlocks(page)) {
    n = b.kind === "number" ? n + 1 : 0;
    const t = b.text || "";
    switch (b.kind) {
      case "h1":
        lines.push(`## ${t}`, "");
        break;
      case "h2":
        lines.push(`### ${t}`, "");
        break;
      case "h3":
        lines.push(`#### ${t}`, "");
        break;
      case "bullet":
        lines.push(`- ${t}`);
        break;
      case "number":
        lines.push(`${n}. ${t}`);
        break;
      case "todo":
        lines.push(`- [${b.checked ? "x" : " "}] ${t}`);
        break;
      case "quote":
        lines.push(`> ${t.split("\n").join("\n> ")}`, "");
        break;
      case "callout":
        lines.push(`> ${t.split("\n").join("\n> ")}`, "");
        break;
      case "code":
        lines.push("```", t, "```", "");
        break;
      case "divider":
        lines.push("---", "");
        break;
      case "image":
        if (b.url) lines.push(`![${t}](${/^https?:/.test(b.url) ? b.url : origin + b.url})`, "");
        break;
      case "toggle":
        lines.push("<details>", `<summary>${t}</summary>`, "", String(b.body || ""), "", "</details>", "");
        break;
      case "table": {
        const rows = Array.isArray(b.rows) ? b.rows : [];
        if (rows.length) {
          const esc = (c: unknown) => String(c || "").replace(/\|/g, "\\|").replace(/\n/g, " ");
          const rowLine = (r: string[]) => `| ${r.map(esc).join(" | ")} |`;
          const headerOn = b.header !== false;
          const head = headerOn ? rows[0] : rows[0].map(() => "");
          const body = headerOn ? rows.slice(1) : rows;
          lines.push(rowLine(head), `| ${head.map(() => "---").join(" | ")} |`, ...body.map(rowLine), "");
        }
        break;
      }
      case "bookmark":
        if (b.url) lines.push(`[${t || b.url}](${b.url})`, "");
        break;
      case "video":
        if (b.url) lines.push(b.url, ...(t ? [t] : []), "");
        break;
      case "file":
        if (b.url) lines.push(`[${t || "Documento"}](${/^https?:/.test(b.url) ? b.url : origin + b.url})`, "");
        break;
      case "toc":
        break;
      case "subpage": {
        const sub = b.ref ? data.pages.find((x) => x.id === b.ref) : null;
        if (sub) lines.push(`[[${pageTitle(sub)}]]`, "");
        break;
      }
      case "link": {
        const target = linkTarget(data, b);
        if (target) lines.push(target.label, "");
        break;
      }
      default:
        lines.push(t, "");
    }
  }
  return lines.join("\n").replace(/\n{3,}/g, "\n\n").trim();
}

/** A qué apunta un bloque de enlace, ya resuelto. */
export function linkTarget(
  data: NgData,
  b: PageBlock,
): { kind: "page" | "task" | "doc"; id: string; label: string; sub: string } | null {
  if (b.target === "page") {
    const p = data.pages.find((x) => x.id === b.ref);
    return p ? { kind: "page", id: p.id, label: `[[${pageTitle(p)}]]`, sub: "Página" } : null;
  }
  if (b.target === "task") {
    const t = data.tasks.find((x) => x.id === b.ref);
    return t
      ? {
          kind: "task",
          id: t.id,
          label: `${taskKey(t, data)} ${t.title || ""}`.trim(),
          sub: projectName(data, t.projectId) || "Tarea",
        }
      : null;
  }
  const d = data.docs.find((x) => x.id === b.ref);
  return d ? { kind: "doc", id: d.id, label: d.number || "Documento", sub: d.title || d.customer?.name || "Documento" } : null;
}
