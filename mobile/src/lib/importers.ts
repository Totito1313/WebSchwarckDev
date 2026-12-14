import type { PortalContent } from "@/lib/types";

const clean = (s: unknown): string =>
  String(s ?? "")
    .replace(/\r/g, "")
    .replace(/[\u200B\uFE0F]/g, "");

const NOTHING =
  /^(ning[uú]n[oa]?|nada|n\/?a|no|sin (novedad(es)?|pendientes?|bloqueos?)|-+|—)\.?$/i;

const bullet = (line: string): string =>
  line.replace(/^\s*(?:[-–—•*·▪●◦]|\d+[.)]|[✔✅☑️🔹🔸▫️]+)\s*/u, "").trim();

function isoDate(text: unknown): string | null {
  const t = String(text || "").trim();
  let m = /(\d{4})-(\d{1,2})-(\d{1,2})/.exec(t);
  if (m) return `${m[1]}-${m[2].padStart(2, "0")}-${m[3].padStart(2, "0")}`;
  m = /(\d{1,2})[/.-](\d{1,2})[/.-](\d{2,4})/.exec(t);
  if (!m) return null;
  const year = m[3].length === 2 ? `20${m[3]}` : m[3];
  const iso = `${year}-${m[2].padStart(2, "0")}-${m[1].padStart(2, "0")}`;
  return Number.isNaN(Date.parse(`${iso}T12:00:00`)) ? null : iso;
}

function isoTime(text: unknown): string | null {
  const m = /(\d{1,2})[:.h](\d{2})\s*(a\.?\s*m\.?|p\.?\s*m\.?)?/i.exec(String(text || ""));
  if (!m) return null;
  let h = Number(m[1]);
  if (m[3] && /p/i.test(m[3]) && h < 12) h += 12;
  if (m[3] && /a/i.test(m[3]) && h === 12) h = 0;
  return h < 24 && Number(m[2]) < 60 ? `${String(h).padStart(2, "0")}:${m[2]}` : null;
}

/* ── Reporte diario de Nexus ────────────────────────────────────────────── */

const SECTIONS: ["done" | "doing" | "blockers" | "notes", RegExp][] = [
  ["done", /tareas?\s+realizadas?|lo\s+que\s+hice|completad[ao]s/i],
  ["doing", /pendientes?|en\s+proceso|en\s+curso/i],
  ["blockers", /dificultades|bloqueos?|problemas/i],
  ["notes", /observaciones|sugerencias|comentarios|notas/i],
];

export interface ParsedNexusReport {
  day: string | null;
  author: string | null;
  sentAt: string | null;
  done: string[];
  doing: string[];
  blockers: string | null;
  notes: string | null;
}

export function isNexusReport(text: string): boolean {
  return /reporte\s+diario/i.test(text || "") && /tareas?\s+realizadas?/i.test(text || "");
}

export function parseNexusReport(text: string): ParsedNexusReport {
  const out: ParsedNexusReport = {
    day: null,
    author: null,
    sentAt: null,
    done: [],
    doing: [],
    blockers: null,
    notes: null,
  };
  const free = { blockers: [] as string[], notes: [] as string[] };
  let section: "done" | "doing" | "blockers" | "notes" | null = null;

  for (const raw of clean(text).split("\n")) {
    const line = raw.trim();
    if (!line) continue;
    const label = line.replace(/^[^\p{L}\p{N}]+/u, "");
    const [, key = "", value = ""] = /^([^:]{2,60}):\s*(.*)$/.exec(label) || [];

    if (/^fecha$/i.test(key.trim())) {
      out.day = isoDate(value) || out.day;
      section = null;
      continue;
    }
    if (/asistente|nombre|responsable|enviado por/i.test(key)) {
      out.author = value.trim().slice(0, 120) || out.author;
      section = null;
      continue;
    }
    if (/hora/i.test(key)) {
      out.sentAt = isoTime(value) || out.sentAt;
      section = null;
      continue;
    }
    const header = SECTIONS.find(
      ([, re]) => re.test(key || label) && (key || /:\s*$/.test(label) || label.length < 60),
    );
    if (header && (key || /:\s*$/.test(line))) {
      section = header[0];
      const rest = value.trim();
      if (rest && !NOTHING.test(rest)) {
        if (section === "done" || section === "doing") out[section].push(bullet(rest));
        else free[section].push(bullet(rest));
      }
      continue;
    }
    if (/reporte\s+diario/i.test(label)) continue;
    if (!section) continue;
    const item = bullet(line);
    if (!item || NOTHING.test(item)) continue;
    if (section === "done" || section === "doing") out[section].push(item.slice(0, 200));
    else free[section].push(item);
  }
  out.blockers = free.blockers.join("\n").slice(0, 4000) || null;
  out.notes = free.notes.join("\n").slice(0, 4000) || null;
  return out;
}

/* ── Calendario JSON generado por Claude ────────────────────────────────── */

const CHANNELS = [
  "instagram",
  "facebook",
  "tiktok",
  "youtube",
  "linkedin",
  "web",
  "email",
  "otro",
];
const FORMATS = ["post", "carrusel", "reel", "historia", "video", "articulo", "otro"];
const FUNNELS = ["atraccion", "autoridad", "conversion", "comunidad"];

const clip = (v: unknown, max: number): string | null =>
  typeof v === "string" && v.trim() ? v.trim().slice(0, max) : null;

const clipList = (v: unknown, max: number, each: number): string[] =>
  Array.isArray(v)
    ? v
        .map((x) => clip(x, each))
        .filter((x): x is string => Boolean(x))
        .slice(0, max)
    : [];

const plain = (s: unknown): string =>
  String(s ?? "")
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .trim();

const hostOfUrl = (u: string): string => {
  try {
    return new URL(u).hostname.replace(/^www\./, "");
  } catch {
    return u;
  }
};

export type ImportedContentRow = Omit<PortalContent, "id" | "client_id" | "created_at">;

export function pieceToRow(raw: unknown): ImportedContentRow {
  const p = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const title = clip(p.titulo ?? p.title, 200);
  if (!title) throw new Error("falta el título");

  const date = isoDate(p.fecha ?? p.date);
  if (!date) throw new Error(p.fecha ? `«${String(p.fecha)}» no es una fecha` : "falta la fecha");

  const rawChannels = Array.isArray(p.redes)
    ? p.redes
    : Array.isArray(p.channels)
      ? p.channels
      : [p.redes ?? p.red ?? p.channel];
  const redes = [...new Set(rawChannels.map(plain).filter((x) => CHANNELS.includes(x)))];
  if (!redes.length) throw new Error("falta la red (instagram, tiktok…)");

  const format = plain(p.formato ?? p.format);
  if (!FORMATS.includes(format)) throw new Error(`«${String(p.formato ?? "")}» no es un formato`);

  const production: Record<string, unknown> = {};
  const put = (k: string, v: unknown) => {
    if (v != null && !(Array.isArray(v) && !v.length)) production[k] = v;
  };
  put("headline", clip(p.texto_en_pieza, 500));
  put("design_notes", clip(p.indicaciones_diseno, 3000));
  put("slides", clipList(p.diapositivas, 20, 1000));
  put("frames", clipList(p.historias, 20, 500));
  put("outline", clip(p.esquema, 5000));
  put("keyword", clip(p.palabra_clave, 100));

  const stRaw = plain(p.estado ?? p.status);
  const status =
    stRaw === "production" || stRaw === "produccion"
      ? "production"
      : stRaw === "review" || stRaw === "revision"
        ? "review"
        : "idea";
  const funnelRaw = plain(p.embudo ?? p.funnel);

  return {
    title,
    date,
    time: isoTime(p.hora ?? p.time),
    channels: redes,
    channel: redes[0],
    format,
    status,
    funnel: FUNNELS.includes(funnelRaw) ? funnelRaw : null,
    pillar: clip(p.pilar ?? p.pillar, 80),
    objective: clip(p.objetivo ?? p.objective, 500),
    cta: clip(p.cta, 200),
    campaign: clip(p.campana ?? p["campaña"] ?? p.campaign, 120),
    caption: clip(p.copy ?? p.caption, 5000),
    hashtags: clip(p.hashtags, 1000),
    script: clip(p.guion ?? p.script, 8000),
    duration: clip(p.duracion ?? p.duration, 40),
    notes: clip(p.notas ?? p.notes, 5000),
    refs: clipList(p.referencias, 10, 500)
      .filter((u) => /^https?:\/\//i.test(u))
      .map((u) => ({ url: u, label: hostOfUrl(u) })),
    production,
    origin: "claude",
  };
}

export function parseCalendar(raw: string): {
  rows: ImportedContentRow[];
  errors: string[];
  skipped: number;
} {
  const body = clean(raw)
    .replace(/^[\s\S]*?```(?:json)?\s*/i, (m) => (m.includes("```") ? "" : m))
    .replace(/```[\s\S]*$/, "")
    .trim();
  const start = body.search(/[[{]/);
  if (start < 0) {
    throw new Error("No encuentro el bloque JSON: pega el bloque del calendario empezando por [ o {.");
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(body.slice(start));
  } catch {
    throw new Error("El bloque JSON está incompleto o mal copiado: vuelve a copiarlo entero.");
  }
  const items = Array.isArray(parsed)
    ? parsed
    : parsed && typeof parsed === "object" && Array.isArray((parsed as Record<string, unknown>).publicaciones)
      ? ((parsed as Record<string, unknown>).publicaciones as unknown[])
      : null;
  if (!items?.length) throw new Error("No hay publicaciones dentro del bloque JSON.");

  const rows: ImportedContentRow[] = [];
  const errors: string[] = [];
  items.slice(0, 120).forEach((p, i) => {
    try {
      rows.push(pieceToRow(p));
    } catch (err) {
      const titleHint =
        p && typeof p === "object" && (p as Record<string, unknown>).titulo
          ? `«${String((p as Record<string, unknown>).titulo).slice(0, 42)}»`
          : "";
      errors.push(
        `#${i + 1} ${titleHint}: ${err instanceof Error ? err.message : "formato inválido"}`,
      );
    }
  });
  return { rows, errors, skipped: Math.max(0, items.length - 120) };
}

export function claudeInstructions(clientName: string): string {
  return `Cuando terminemos de idear el calendario de ${clientName}, entrégamelo como UN solo bloque JSON (una lista), sin texto antes ni después, para pegarlo en la app del portal Schwarck. Cada publicación:

{
  "titulo": "Reel: …",
  "fecha": "AAAA-MM-DD",
  "hora": "HH:MM",
  "redes": ["instagram", "tiktok"],
  "formato": "reel",
  "estado": "idea",
  "embudo": "atraccion",
  "pilar": "", "objetivo": "", "cta": "", "campana": "",
  "copy": "", "hashtags": "",
  "texto_en_pieza": "", "indicaciones_diseno": "",
  "diapositivas": ["…", "…"],
  "historias": ["…", "…"],
  "guion": "0–3 s: …", "duracion": "30 s", "notas": "",
  "esquema": "", "palabra_clave": "",
  "referencias": ["https://…"]
}

Usa solo los campos que apliquen a cada formato.`;
}
