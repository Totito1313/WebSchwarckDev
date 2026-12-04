// Marketing de Negocio: marcas, publicaciones y campañas (las mismas reglas que
// src/negocio-contenido.js, src/negocio-marketing.js y src/negocio-calendario.js
// de la web). Cada publicación pertenece a una marca y tiene fecha, formato,
// categoría, su papel en el embudo y un estado editorial; las campañas juntan
// publicaciones y leads con un presupuesto, para saber cuánto costó cada lead.
// Todo aquí es puro: devuelve objetos nuevos.

import type { PortalIconName } from "@/components/PortalIcon";

import { addDaysIso, formatShortDate, todayIso } from "./format";
import { docCounts, docTotals, ngUid, periodRange, round2, within } from "./negocio-calc";
import type { NgPeriod } from "./negocio-calc";
import { createdDay, isOpenLead } from "./negocio-leads";
import type {
  NgBrand,
  NgCampaign,
  NgCampaignStatus,
  NgData,
  NgLead,
  NgPost,
  NgPostFormat,
  NgPostMetrics,
  NgPostRole,
  NgPostStatus,
} from "./negocio-types";

// ── Catálogos ──

export const POST_STATUS: Record<NgPostStatus, { label: string; color: string; icon: PortalIconName }> = {
  idea: { label: "Idea", color: "#8a9096", icon: "bulb" },
  guion: { label: "Guion", color: "#9c27b0", icon: "pencil" },
  diseno: { label: "Diseño", color: "#387aff", icon: "brush" },
  aprobado: { label: "Aprobado", color: "#00b8d4", icon: "circle-check" },
  programado: { label: "Programado", color: "#26a17b", icon: "clock" },
  publicado: { label: "Publicado", color: "#34c759", icon: "paper-plane" },
};
export const STATUS_ORDER: NgPostStatus[] = ["idea", "guion", "diseno", "aprobado", "programado", "publicado"];

/** Su papel en el embudo: a quién le habla. */
export const ROLES: Record<NgPostRole, { label: string; code: string; color: string; hint: string }> = {
  tof: { label: "Atracción", code: "TOF", color: "#00b8d4", hint: "Llega a gente nueva: problemas comunes, tendencias, curiosidades." },
  mof: { label: "Autoridad", code: "MOF", color: "#9c27b0", hint: "Enseña y genera confianza: tutoriales, comparativas, procesos." },
  bof: { label: "Conversión", code: "BOF", color: "#34c759", hint: "Lleva a la acción: lanzamientos, ofertas, testimonios, llamadas a descargar." },
  com: { label: "Comunidad", code: "COM", color: "#ff9800", hint: "Cuida a quien ya te sigue: preguntas, respuestas, detrás de cámaras." },
};
export const ROLE_ORDER: NgPostRole[] = ["tof", "mof", "bof", "com"];

export const FORMATS: Record<NgPostFormat, { label: string; icon: PortalIconName }> = {
  reel: { label: "Reel", icon: "video" },
  carrusel: { label: "Carrusel", icon: "layers-3-diagonal" },
  imagen: { label: "Imagen", icon: "picture" },
  historia: { label: "Historia", icon: "circle-dashed" },
  video: { label: "Video largo", icon: "circle-play" },
};
export const FORMAT_ORDER: NgPostFormat[] = ["reel", "carrusel", "imagen", "historia", "video"];

export const POST_CATEGORIES = [
  "Lanzamiento",
  "Producto",
  "Educativo",
  "Testimonio",
  "Detrás de cámaras",
  "Promoción",
  "Comunidad",
  "Tendencia",
];
export const COVER_COLORS = ["#1d2126", "#00b8d4", "#0071bc", "#1f9d46", "#8e5bd6", "#f97316", "#d9a406", "#e0352b"];

export const CAMPAIGN_STATUS: Record<NgCampaignStatus, { label: string; color: string }> = {
  planned: { label: "Planificada", color: "#9c27b0" },
  active: { label: "En marcha", color: "#387aff" },
  done: { label: "Terminada", color: "#34c759" },
};
export const CAMPAIGN_ORDER: NgCampaignStatus[] = ["active", "planned", "done"];
export const CAMPAIGN_COLORS = ["#00b8d4", "#0071bc", "#8e5bd6", "#1f9d46", "#f97316", "#d9a406", "#e0352b", "#1d2126"];

/** Resultados que se apuntan a mano en cada publicación. */
export const METRICS: { key: keyof NgPostMetrics & string; label: string }[] = [
  { key: "reach", label: "Alcance" },
  { key: "likes", label: "Me gusta" },
  { key: "comments", label: "Comentarios" },
  { key: "saves", label: "Guardados" },
  { key: "shares", label: "Compartidos" },
  { key: "clicks", label: "Clics en el enlace" },
  { key: "follows", label: "Seguidores nuevos" },
];

export const COPY_TEMPLATES: { id: "aida" | "pas" | "launch"; label: string; note: string }[] = [
  { id: "aida", label: "AIDA", note: "Atención, interés, deseo y acción" },
  { id: "pas", label: "PAS", note: "Problema, agitación y solución" },
  { id: "launch", label: "Lanzamiento", note: "Para anunciar algo nuevo" },
];

export const postStatusOf = (p: NgPost): { label: string; color: string; icon: PortalIconName } =>
  POST_STATUS[p.status as NgPostStatus] || POST_STATUS.idea;
export const formatOf = (p: NgPost): { label: string; icon: PortalIconName } =>
  FORMATS[p.format as NgPostFormat] || FORMATS.imagen;
export const roleOf = (p: NgPost): { label: string; code: string; color: string; hint: string } | null =>
  ROLES[p.role as NgPostRole] || null;
export const campaignStatusOf = (c: NgCampaign): { label: string; color: string } =>
  CAMPAIGN_STATUS[c.status as NgCampaignStatus] || CAMPAIGN_STATUS.planned;
export const postTitle = (p: NgPost): string => p.title?.trim() || "Sin título";

// ── Números ──

/** 12.400 (sin decimales y con punto de miles). */
export function bigNum(n?: number | null): string {
  const v = Math.round(Number(n) || 0);
  const s = String(Math.abs(v));
  let out = "";
  for (let i = 0; i < s.length; i++) {
    if (i && (s.length - i) % 3 === 0) out += ".";
    out += s[i];
  }
  return v < 0 ? `-${out}` : out;
}

/** 4,3 % (o «—» si no hay con qué calcularlo). */
export const pctText = (v: number | null | undefined): string =>
  v == null ? "—" : `${String(Math.round(v * 1000) / 10).replace(".", ",")} %`;

// ── Marcas ──

export const sortedBrands = (data: NgData): NgBrand[] =>
  [...(data.brands || [])].sort((a, b) => (a.order ?? 0) - (b.order ?? 0) || a.name.localeCompare(b.name));

export const brandById = (data: NgData, id?: string | null): NgBrand | undefined =>
  id ? (data.brands || []).find((b) => b.id === id) : undefined;

export function newBrand(data: NgData): NgBrand {
  return {
    id: ngUid(),
    order: (data.brands || []).length,
    name: "Marca nueva",
    handle: "",
    industry: "",
    tone: "",
    fonts: "",
    colors: { primary: "#1d2126", secondary: "#00b8d4", accent: "#1f9d46" },
    guidelines: "",
    audience: "",
    pillars: "",
    hashtags: "",
    hashtagSets: "",
    cadence: 3,
    cta: "",
    link: "",
    logo: "",
    assets: [],
  };
}

export const pillarsOf = (b?: NgBrand | null): string[] =>
  String(b?.pillars || "")
    .split("\n")
    .map((x) => x.trim())
    .filter(Boolean);

const TAG_RE = /#[0-9A-Za-z_À-ɏ]+/g;

export const tagsIn = (text?: string | null): string[] => String(text || "").match(TAG_RE) || [];
export const countTags = (text?: string | null): number => tagsIn(text).length;

/** Grupos de hashtags de una marca: «Nombre: #uno #dos», uno por línea. */
export function hashtagSets(b?: NgBrand | null): { name: string; tags: string }[] {
  return String(b?.hashtagSets || "")
    .split("\n")
    .map((line) => {
      const m = /^\s*([^:#]+?)\s*:\s*(.+)$/.exec(line);
      return m ? { name: m[1], tags: m[2].trim() } : null;
    })
    .filter((x): x is { name: string; tags: string } => Boolean(x) && /#/.test((x as { tags: string }).tags));
}

/** Añade los hashtags que faltan; dice cuántos eran nuevos. */
export function addTags(current: string, tags: string): { text: string; added: number } {
  const have = new Set(tagsIn(current).map((t) => t.toLowerCase()));
  const add = tagsIn(tags).filter((t) => !have.has(t.toLowerCase()));
  if (!add.length) return { text: current, added: 0 };
  return { text: `${current.trim()} ${add.join(" ")}`.trim(), added: add.length };
}

// ── Publicaciones ──

export function newPost(data: NgData, over: Partial<NgPost> = {}): NgPost {
  const b = brandById(data, over.brandId) || sortedBrands(data)[0];
  return {
    id: ngUid(),
    brandId: b?.id || "",
    title: "",
    date: todayIso(),
    time: "12:00",
    format: "reel",
    category: "Producto",
    role: "tof",
    status: "idea",
    assignee: "",
    color: COVER_COLORS[1],
    assetUrl: "",
    visualScript: "",
    copyIg: "",
    copyFb: "",
    hashtags: b?.hashtags || "",
    notes: "",
    campaignId: "",
    pillar: "",
    url: "",
    metrics: {},
    ...over,
  };
}

export const byDate = (a: NgPost, b: NgPost): number =>
  `${a.date || ""} ${a.time || ""}`.localeCompare(`${b.date || ""} ${b.time || ""}`);

export interface PostFilter {
  brand: string;
  role: string;
  status: string;
}

export const postsOf = (data: NgData, f: Partial<PostFilter> = {}): NgPost[] =>
  (data.posts || []).filter(
    (p) =>
      (!f.brand || f.brand === "all" || p.brandId === f.brand) &&
      (!f.role || f.role === "all" || p.role === f.role) &&
      (!f.status || f.status === "all" || p.status === f.status),
  );

export const leadsOfPost = (data: NgData, p: NgPost): NgLead[] => (data.leads || []).filter((l) => l.postId === p.id);

/** El estado siguiente del flujo editorial, o null si ya está publicada. */
export function nextPostStatus(p: NgPost): NgPostStatus | null {
  const i = STATUS_ORDER.indexOf(p.status as NgPostStatus);
  return i < 0 ? "guion" : i < STATUS_ORDER.length - 1 ? STATUS_ORDER[i + 1] : null;
}

/** Marcada como publicada (si estaba en el futuro, con fecha de hoy). */
export const markPublished = (p: NgPost, today = todayIso()): NgPost => ({
  ...p,
  status: "publicado",
  date: (p.date || today) > today ? today : p.date || today,
});

/** La misma idea una semana después, como idea y sin resultados. */
export function duplicatePost(p: NgPost, today = todayIso()): NgPost {
  const copy: NgPost = {
    ...p,
    id: ngUid(),
    title: `${postTitle(p)} (copia)`,
    status: "idea",
    url: "",
    metrics: {},
    date: addDaysIso(p.date || today, 7),
  };
  delete copy.createdAt;
  delete copy.updatedAt;
  return copy;
}

/** Interacción sobre alcance: me gusta, comentarios, guardados y compartidos. */
export function engagement(p?: NgPost | null): number | null {
  const m = p?.metrics || {};
  const reach = Number(m.reach) || 0;
  const touches = (["likes", "comments", "saves", "shares"] as const).reduce((sum, k) => sum + (Number(m[k]) || 0), 0);
  return reach ? touches / reach : null;
}

export const hasMetrics = (p?: NgPost | null): boolean => METRICS.some((m) => Number(p?.metrics?.[m.key]) > 0);

// ── Copys ──

/** Texto completo para Instagram: el copy y, si no los lleva ya, los hashtags. */
export function igText(p: NgPost): string {
  const copy = (p.copyIg || "").trim();
  const tags = (p.hashtags || "").trim();
  return tags && !copy.includes(tags) ? `${copy}\n\n${tags}`.trim() : copy;
}

/** Pasa un copy de Instagram a Facebook: sin bloque de hashtags, con el enlace en vez de «link en la bio». */
export function toFacebook(ig: string, brand?: NgBrand | null): string {
  const tagLine = (line: string) => /^\s*(#[0-9A-Za-z_À-ɏ]+\s*)+$/.test(line);
  let text = ig
    .split("\n")
    .filter((line) => !tagLine(line))
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
  const link = brand?.link || "";
  text = text.replace(
    /(?:el |en el )?(?:link|enlace) (?:en|de|del) (?:(?:la|mi|nuestra|el|nuestro) )?(?:bio|perfil)/gi,
    link || "el enlace",
  );
  if (link && !text.includes(link)) text += `\n\n${link}`;
  const tags = [...new Set(tagsIn(ig))].slice(0, 3).join(" ");
  return tags ? `${text}\n\n${tags}` : text;
}

/** Esqueleto de copy: lo que va entre corchetes es para reescribir. */
export function copyTemplate(kind: "aida" | "pas" | "launch", post: NgPost, brand?: NgBrand | null): string {
  const title = post.title?.trim() || "[tema]";
  const name = brand?.name || "la marca";
  const cta = brand?.cta || "[llamada a la acción]";
  if (kind === "pas") {
    return [
      title,
      "",
      "[El problema, dicho como lo diría tu cliente.]",
      "",
      "[Lo que cuesta no resolverlo: tiempo, dinero, tranquilidad.]",
      "",
      `La solución: ${name}. [Cómo lo resuelve, en una o dos frases.]`,
      "",
      `👉 ${cta}`,
    ].join("\n");
  }
  if (kind === "launch") {
    return [
      `Nuevo en ${name}: ${title}`,
      "",
      "✅ [Lo primero que puedes hacer]",
      "✅ [Lo segundo]",
      "✅ [Lo tercero]",
      "",
      `Desde el ${post.date ? formatShortDate(post.date) : "[fecha]"}.`,
      `👉 ${cta}`,
    ].join("\n");
  }
  return [
    title,
    "",
    "¿Te ha pasado que [el problema o la duda de tu público]?",
    "",
    `Con ${name} [cómo lo resuelves, en una frase].`,
    "",
    "Imagina [el resultado que quiere].",
    "",
    `👉 ${cta}`,
  ].join("\n");
}

export type CopyScope = "upcoming" | "missing" | "all";

/** Las publicaciones de la vista «Copias»: próximas sin publicar, sin copy o todas. */
export function copyPosts(data: NgData, f: Partial<PostFilter>, scope: CopyScope, today = todayIso()): NgPost[] {
  const list = postsOf(data, f).filter((p) =>
    scope === "upcoming"
      ? (p.date || "") >= today && p.status !== "publicado"
      : scope === "missing"
        ? !p.copyIg?.trim()
        : true,
  );
  return list.sort(scope === "all" ? (a, b) => byDate(b, a) : byDate);
}

// ── Campañas ──

export const sortedCampaigns = (data: NgData): NgCampaign[] =>
  [...(data.campaigns || [])].sort(
    (a, b) => String(b.start || "").localeCompare(String(a.start || "")) || (a.name || "").localeCompare(b.name || ""),
  );

export const campaignById = (data: NgData, id?: string | null): NgCampaign | undefined =>
  id ? (data.campaigns || []).find((c) => c.id === id) : undefined;

/** Activa en una fecha: entre su inicio y su final (o sin final), y sin terminar. */
export const campaignOn = (c: NgCampaign, iso: string): boolean =>
  Boolean(c.start) && String(c.start) <= iso && (!c.end || String(c.end) >= iso) && c.status !== "done";

export function newCampaign(data: NgData, over: Partial<NgCampaign> = {}): NgCampaign {
  const today = todayIso();
  return {
    id: ngUid(),
    name: "",
    brandId: sortedBrands(data)[0]?.id || "",
    status: "planned",
    start: today,
    end: addDaysIso(today, 30),
    goal: "",
    budget: 0,
    spent: 0,
    currency: data.settings.currency || "USD",
    leadsTarget: 0,
    color: CAMPAIGN_COLORS[(data.campaigns || []).length % CAMPAIGN_COLORS.length],
    notes: "",
    ...over,
  };
}

export interface CampaignStats {
  posts: NgPost[];
  published: NgPost[];
  leads: NgLead[];
  won: NgLead[];
  wonValue: number;
  spent: number;
  cost: number;
  reach: number;
  /** Coste por lead (con lo gastado o, si no, con el presupuesto). */
  cpl: number | null;
  /** Retorno: se ve cuando ya hay ventas o la campaña terminó (antes sería siempre −100 %). */
  roi: number | null;
  target: number;
}

export function campaignStats(data: NgData, c: NgCampaign): CampaignStats {
  const posts = (data.posts || []).filter((p) => p.campaignId === c.id);
  const published = posts.filter((p) => p.status === "publicado");
  const leads = (data.leads || []).filter((l) => l.campaignId === c.id);
  const won = leads.filter((l) => l.stage === "won");
  const wonValue = round2(
    won.reduce((sum, l) => sum + (l.currency === c.currency || !l.currency ? Number(l.value) || 0 : 0), 0),
  );
  const spent = Number(c.spent) || 0;
  const cost = spent || Number(c.budget) || 0;
  const reach = published.reduce((sum, p) => sum + (Number(p.metrics?.reach) || 0), 0);
  return {
    posts,
    published,
    leads,
    won,
    wonValue,
    spent,
    cost,
    reach,
    cpl: leads.length && cost ? cost / leads.length : null,
    roi: spent && (won.length || c.status === "done") ? (wonValue - spent) / spent : null,
    target: Number(c.leadsTarget) || 0,
  };
}

/** Al borrar una campaña, sus publicaciones y leads se quedan, sin campaña. */
export function detachCampaign(data: NgData, id: string): { posts: NgPost[]; leads: NgLead[] } {
  return {
    posts: (data.posts || []).filter((p) => p.campaignId === id).map((p) => ({ ...p, campaignId: "" })),
    leads: (data.leads || []).filter((l) => l.campaignId === id).map((l) => ({ ...l, campaignId: "" })),
  };
}

/** Al borrar una marca, sus publicaciones, campañas y leads se quedan sin marca. */
export function detachBrand(
  data: NgData,
  id: string,
): { posts: NgPost[]; campaigns: NgCampaign[]; leads: NgLead[] } {
  return {
    posts: (data.posts || []).filter((p) => p.brandId === id).map((p) => ({ ...p, brandId: "" })),
    campaigns: (data.campaigns || []).filter((c) => c.brandId === id).map((c) => ({ ...c, brandId: "" })),
    leads: (data.leads || []).filter((l) => l.brandId === id).map((l) => ({ ...l, brandId: "" })),
  };
}

// ── Calendario ──

export type DayExtraKind = "task" | "invoice" | "lead";

export interface DayExtra {
  kind: DayExtraKind;
  id: string;
  label: string;
}

/** Lo que no es una publicación pero conviene ver ese día: tareas, cobros y seguimientos. */
export function dayExtras(data: NgData, day: string, show: Record<DayExtraKind, boolean>): DayExtra[] {
  const out: DayExtra[] = [];
  if (show.task) {
    for (const t of data.tasks || []) {
      if (t.dueDate === day && t.status !== "done") out.push({ kind: "task", id: t.id, label: t.title || "Tarea" });
    }
  }
  if (show.invoice) {
    for (const d of data.docs || []) {
      if (d.type === "invoice" && docCounts(d) && d.dueDate === day && docTotals(d).due > 0.004) {
        out.push({ kind: "invoice", id: d.id, label: `Vence ${d.number || "la factura"}` });
      }
    }
  }
  if (show.lead) {
    for (const l of data.leads || []) {
      if (l.nextAt === day && isOpenLead(l)) out.push({ kind: "lead", id: l.id, label: l.name?.trim() || l.company?.trim() || "Lead" });
    }
  }
  return out;
}

// ── Resultados ──

export interface RoleResult {
  key: NgPostRole;
  posts: number;
  eng: number | null;
  leads: number;
}

export interface FormatResult {
  key: NgPostFormat;
  posts: number;
  eng: number | null;
  reach: number;
}

export interface MarketingResults {
  published: number;
  publishedBefore: number;
  reach: number;
  reachBefore: number;
  follows: number;
  avgEng: number | null;
  measured: number;
  missing: number;
  leads: number;
  social: number;
  won: number;
  ranked: { post: NgPost; eng: number | null; leads: number }[];
  roles: RoleResult[];
  formats: FormatResult[];
}

const avg = (list: number[]): number | null => (list.length ? list.reduce((s, x) => s + x, 0) / list.length : null);

export function marketingResults(data: NgData, period: NgPeriod, brand: string, today = todayIso()): MarketingResults {
  const r = periodRange(period, today);
  const inBrand = (x: { brandId?: string }) => brand === "all" || x.brandId === brand;
  const isPub = (p: NgPost) => inBrand(p) && p.status === "publicado";
  const published = (data.posts || []).filter((p) => isPub(p) && within(p.date, r));
  const before = r.prev ? (data.posts || []).filter((p) => isPub(p) && within(p.date, r.prev as { from: string; to: string })) : [];
  const sum = (posts: NgPost[], k: string) => posts.reduce((s, p) => s + (Number(p.metrics?.[k]) || 0), 0);
  const engs = (posts: NgPost[]) => posts.map(engagement).filter((e): e is number => e != null);
  const leadsIn = (data.leads || []).filter((l) => inBrand(l) && within(createdDay(l), r));
  const social = leadsIn.filter((l) => l.postId || ["instagram", "facebook", "tiktok"].includes(String(l.source)));
  const leadCount = (p: NgPost) => leadsOfPost(data, p).length;
  const ranked = published
    .map((post) => ({ post, eng: engagement(post), leads: leadCount(post) }))
    .sort((a, b) => b.leads - a.leads || (b.eng ?? -1) - (a.eng ?? -1));
  return {
    published: published.length,
    publishedBefore: before.length,
    reach: sum(published, "reach"),
    reachBefore: sum(before, "reach"),
    follows: sum(published, "follows"),
    avgEng: avg(engs(published)),
    measured: engs(published).length,
    missing: published.filter((p) => !hasMetrics(p)).length,
    leads: leadsIn.length,
    social: social.length,
    won: leadsIn.filter((l) => l.stage === "won").length,
    ranked,
    roles: ROLE_ORDER.map((key) => {
      const posts = published.filter((p) => p.role === key);
      return { key, posts: posts.length, eng: avg(engs(posts)), leads: posts.reduce((s, p) => s + leadCount(p), 0) };
    }),
    formats: FORMAT_ORDER.map((key) => {
      const posts = published.filter((p) => p.format === key);
      return { key, posts: posts.length, eng: avg(engs(posts)), reach: sum(posts, "reach") };
    }).filter((x) => x.posts),
  };
}

// ── Marcas: cifras y feed ──

export function brandStats(data: NgData, b: NgBrand, today = todayIso()): { month: number; upcoming: number; leadsMonth: number } {
  const month = today.slice(0, 7);
  const posts = (data.posts || []).filter((p) => p.brandId === b.id);
  return {
    month: posts.filter((p) => String(p.date || "").startsWith(month)).length,
    upcoming: posts.filter((p) => (p.date || "") >= today && p.status !== "publicado").length,
    leadsMonth: (data.leads || []).filter((l) => l.brandId === b.id && createdDay(l).startsWith(month)).length,
  };
}

/** La cuadrícula del perfil: lo más nuevo primero, sin historias; con o sin borradores. */
export function feedPosts(data: NgData, brandId: string, drafts: boolean): NgPost[] {
  const shown = (p: NgPost) => drafts || ["aprobado", "programado", "publicado"].includes(String(p.status));
  return (data.posts || [])
    .filter((p) => p.brandId === brandId && p.format !== "historia" && shown(p))
    .sort((a, b) => byDate(b, a));
}

/** Cuántas publicaciones de cada papel lleva la marca este mes. */
export function roleMix(data: NgData, brandId: string, today = todayIso()): { key: NgPostRole; count: number }[] {
  const month = today.slice(0, 7);
  const posts = (data.posts || []).filter((p) => p.brandId === brandId && String(p.date || "").startsWith(month));
  return ROLE_ORDER.map((key) => ({ key, count: posts.filter((p) => p.role === key).length }));
}
