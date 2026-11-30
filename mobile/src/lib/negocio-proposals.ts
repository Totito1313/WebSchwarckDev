// Propuestas hechas de bloques (como src/negocio-propuesta.js): introducción,
// objetivos, alcance, calendario, equipo, testimonios, trabajos, imagen,
// precio y texto libre, con las mismas plantillas que el panel web.

import { ngUid } from "./negocio-calc";
import type { NgDoc, NgSettings } from "./negocio-types";

export type ProposalKind =
  | "intro"
  | "goals"
  | "scope"
  | "timeline"
  | "team"
  | "testimonials"
  | "work"
  | "image"
  | "pricing"
  | "text";

export interface ProposalItem {
  id: string;
  title?: string;
  text?: string;
  when?: string;
  name?: string;
  role?: string;
  quote?: string;
  image?: string;
  [key: string]: unknown;
}

export interface ProposalBlock {
  id: string;
  kind: ProposalKind | string;
  title?: string;
  body?: string;
  items?: ProposalItem[];
  image?: string;
  caption?: string;
  [key: string]: unknown;
}

type IconName = "square-article" | "flag" | "layout-cells-large" | "calendar" | "persons" | "comment" | "picture" | "circle-dollar";

export const PROPOSAL_BLOCKS: Record<string, { label: string; icon: IconName; make: () => Partial<ProposalBlock> }> = {
  intro: { label: "Introducción", icon: "square-article", make: () => ({ title: "Introducción", body: "" }) },
  goals: { label: "Objetivos", icon: "flag", make: () => ({ title: "Objetivos", items: [item({ title: "", text: "" })] }) },
  scope: { label: "Alcance", icon: "layout-cells-large", make: () => ({ title: "Qué incluye", items: [item({ title: "", text: "" })] }) },
  timeline: {
    label: "Calendario",
    icon: "calendar",
    make: () => ({ title: "Calendario", items: [item({ when: "Semana 1", title: "", text: "" })] }),
  },
  team: { label: "Equipo", icon: "persons", make: () => ({ title: "Quién lo hace", items: [item({ name: "", role: "", text: "" })] }) },
  testimonials: {
    label: "Testimonios",
    icon: "comment",
    make: () => ({ title: "Lo que dicen", items: [item({ quote: "", name: "", role: "" })] }),
  },
  work: {
    label: "Trabajos",
    icon: "picture",
    make: () => ({ title: "Trabajos anteriores", items: [item({ title: "", text: "", image: "" })] }),
  },
  image: { label: "Imagen", icon: "picture", make: () => ({ title: "", image: "", caption: "" }) },
  pricing: { label: "Precio", icon: "circle-dollar", make: () => ({ title: "Inversión" }) },
  text: { label: "Texto libre", icon: "square-article", make: () => ({ title: "", body: "" }) },
};

/** Los campos de cada elemento, con su etiqueta en pantalla. */
export const ITEM_FIELDS: Record<string, { key: keyof ProposalItem; label: string; multiline?: boolean }[]> = {
  goals: [
    { key: "title", label: "Objetivo" },
    { key: "text", label: "Detalle", multiline: true },
  ],
  scope: [
    { key: "title", label: "Qué incluye" },
    { key: "text", label: "Detalle", multiline: true },
  ],
  timeline: [
    { key: "when", label: "Cuándo" },
    { key: "title", label: "Fase" },
    { key: "text", label: "Qué pasa", multiline: true },
  ],
  team: [
    { key: "name", label: "Nombre" },
    { key: "role", label: "Rol" },
    { key: "text", label: "Qué aporta", multiline: true },
  ],
  testimonials: [
    { key: "quote", label: "Lo que dijo", multiline: true },
    { key: "name", label: "Quién" },
    { key: "role", label: "Cargo o empresa" },
  ],
  work: [
    { key: "title", label: "Trabajo" },
    { key: "text", label: "Detalle", multiline: true },
  ],
};

const ITEM_DEFAULTS: Record<string, Partial<ProposalItem>> = {
  goals: { title: "", text: "" },
  scope: { title: "", text: "" },
  timeline: { when: "", title: "", text: "" },
  team: { name: "", role: "", text: "" },
  testimonials: { quote: "", name: "", role: "" },
  work: { title: "", text: "", image: "" },
};

function item(fields: Partial<ProposalItem>): ProposalItem {
  return { id: ngUid(), ...fields };
}

export function newItem(block: ProposalBlock): ProposalItem {
  const fields: Partial<ProposalItem> = { ...(ITEM_DEFAULTS[block.kind] || { title: "", text: "" }) };
  if (block.kind === "timeline") {
    const items = block.items || [];
    const last = items[items.length - 1];
    const m = last?.when ? /^Semana\s+(\d+)$/i.exec(last.when) : null;
    fields.when = m ? `Semana ${Number(m[1]) + 1}` : `Semana ${items.length + 1}`;
  }
  return item(fields);
}

export const proposalBlock = (kind: string, over: Partial<ProposalBlock> = {}): ProposalBlock => ({
  id: ngUid(),
  kind,
  ...(PROPOSAL_BLOCKS[kind]?.make() || {}),
  ...over,
});

const steps = (list: [string, string, string][]) => list.map(([when, title, text]) => item({ when, title, text }));
const pairs = (list: [string, string][]) => list.map(([title, text]) => item({ title, text }));

export const PROPOSAL_TEMPLATES: Record<
  string,
  { label: string; note: string; icon: "smartphone" | "globe" | "palette" | "file-text"; title: string; blocks: () => ProposalBlock[]; items: [string, string][] }
> = {
  app: {
    label: "App para Android",
    note: "De la idea a Google Play",
    icon: "smartphone",
    title: "Tu app para Android, de la idea a Google Play",
    blocks: () => [
      proposalBlock("intro", {
        body: "Hola [nombre]:\n\nGracias por contarnos tu idea. Esta propuesta explica cómo la convertimos en una app nativa para Android: rápida, cuidada y con tus datos donde deben estar.",
      }),
      proposalBlock("goals", {
        items: pairs([
          ["Una app que se use a diario", "Pantallas claras, pocas pulsaciones y nada que estorbe."],
          ["Publicada en Google Play", "Con su ficha, sus capturas y lista para crecer."],
          ["Fácil de mantener", "Código ordenado para añadir funciones sin empezar de cero."],
        ]),
      }),
      proposalBlock("scope", {
        items: pairs([
          ["Diseño de pantallas", "Flujos y diseño en claro y en oscuro."],
          ["Desarrollo nativo", "Kotlin y Jetpack Compose."],
          ["Datos y sincronización", "[Guardado local, copia de seguridad o servidor]."],
          ["Pruebas", "En teléfonos reales y en Play Console."],
          ["Publicación", "Ficha de Google Play y primera versión."],
          ["Acompañamiento", "[30] días de ajustes tras el lanzamiento."],
        ]),
      }),
      proposalBlock("timeline", {
        items: steps([
          ["Semana 1", "Descubrimiento", "Objetivos, funciones y prioridades."],
          ["Semanas 2–3", "Diseño", "Pantallas y prototipo navegable."],
          ["Semanas 4–7", "Desarrollo", "La app funcionando, con entregas semanales."],
          ["Semana 8", "Pruebas y lanzamiento", "Ajustes finales y publicación en Google Play."],
        ]),
      }),
      proposalBlock("pricing"),
    ],
    items: [
      ["Diseño de la app", "Flujos y pantallas en claro y en oscuro"],
      ["Desarrollo para Android", "Kotlin y Jetpack Compose"],
      ["Publicación en Google Play", "Ficha, capturas y primera versión"],
    ],
  },
  web: {
    label: "Sitio web",
    note: "Diseño y desarrollo",
    icon: "globe",
    title: "Diseño y desarrollo de tu sitio web",
    blocks: () => [
      proposalBlock("intro", {
        body: "Hola [nombre]:\n\nEsta propuesta resume cómo vamos a diseñar y construir tu sitio web para que explique bien lo que haces y convierta visitas en clientes.",
      }),
      proposalBlock("goals", {
        items: pairs([
          ["Presencia clara y moderna", "Que se entienda en segundos qué ofreces."],
          ["Más contactos", "Llamadas a la acción claras en cada página."],
          ["Rápido en el teléfono", "Pensado primero para pantallas pequeñas."],
        ]),
      }),
      proposalBlock("scope", {
        items: pairs([
          ["Estructura y contenidos", "Mapa del sitio y textos de cada página."],
          ["Diseño", "Diseño propio en claro y en oscuro."],
          ["Desarrollo", "Sitio rápido, accesible y fácil de actualizar."],
          ["SEO básico", "Títulos, descripciones y velocidad."],
          ["Publicación", "Dominio, alojamiento y certificado."],
          ["Formación", "Una sesión para que lo actualices tú."],
        ]),
      }),
      proposalBlock("timeline", {
        items: steps([
          ["Semana 1", "Estrategia", "Objetivos, público y estructura."],
          ["Semanas 2–3", "Diseño", "Propuesta visual de las páginas principales."],
          ["Semanas 3–4", "Desarrollo", "El sitio funcionando con sus contenidos."],
          ["Semana 5", "Lanzamiento", "Revisión, ajustes y publicación."],
        ]),
      }),
      proposalBlock("pricing"),
    ],
    items: [
      ["Estrategia y estructura", "Mapa del sitio y contenidos"],
      ["Diseño", "Páginas principales en claro y en oscuro"],
      ["Desarrollo y publicación", "Sitio rápido, accesible y en línea"],
    ],
  },
  brand: {
    label: "Identidad de marca",
    note: "Logo, colores y manual",
    icon: "palette",
    title: "Identidad de marca",
    blocks: () => [
      proposalBlock("intro", {
        body: "Hola [nombre]:\n\nUna marca clara hace que te reconozcan y te recuerden. Esta propuesta explica cómo vamos a construir la tuya.",
      }),
      proposalBlock("scope", {
        items: pairs([
          ["Logotipo", "Versión principal, secundaria e isotipo."],
          ["Colores y tipografía", "Paleta y letras para todo lo que publiques."],
          ["Aplicaciones", "[Redes, tarjetas, papelería]."],
          ["Manual de marca", "Cómo usarla bien, en un documento."],
        ]),
      }),
      proposalBlock("timeline", {
        items: steps([
          ["Semana 1", "Investigación", "Tu negocio, tu público y tu competencia."],
          ["Semana 2", "Propuestas", "Dos caminos creativos para elegir."],
          ["Semana 3", "Desarrollo", "El camino elegido, completo."],
          ["Semana 4", "Entrega", "Archivos finales y manual de marca."],
        ]),
      }),
      proposalBlock("pricing"),
    ],
    items: [
      ["Logotipo e isotipo", "Versiones y archivos finales"],
      ["Sistema visual", "Colores, tipografía y aplicaciones"],
      ["Manual de marca", "Guía de uso en PDF"],
    ],
  },
  blank: {
    label: "En blanco",
    note: "Introducción y precio",
    icon: "file-text",
    title: "",
    blocks: () => [proposalBlock("intro"), proposalBlock("pricing")],
    items: [],
  },
};

/** Pone la plantilla: título, bloques y (si se pide) los conceptos sugeridos con precio cero. */
export function applyProposalTemplate(doc: NgDoc, kind: string, withItems: boolean): NgDoc {
  const t = PROPOSAL_TEMPLATES[kind] || PROPOSAL_TEMPLATES.blank;
  const next: NgDoc = { ...doc, title: t.title || doc.title || "", blocks: t.blocks() };
  if (withItems) {
    next.items = t.items.length
      ? t.items.map(([name, description]) => ({ id: ngUid(), name, description, qty: 1, price: 0 }))
      : [{ id: ngUid(), name: "", description: "", qty: 1, price: 0 }];
  }
  return next;
}

export const proposalBlocks = (doc: NgDoc): ProposalBlock[] =>
  Array.isArray(doc.blocks) ? (doc.blocks as ProposalBlock[]) : [];

/** Bloques guardados en Ajustes (biblioteca) y secciones reutilizables, listos para añadir. */
export function blockLibrary(settings: NgSettings): { id: string; label: string; note: string; make: () => ProposalBlock }[] {
  const saved = Array.isArray(settings.savedBlocks)
    ? (settings.savedBlocks as { id: string; label?: string; block?: ProposalBlock }[])
    : [];
  const sections = Array.isArray(settings.sections)
    ? (settings.sections as { id?: string; title?: string; body?: string }[])
    : [];
  return [
    ...saved
      .filter((x) => x.block?.kind)
      .map((x) => ({
        id: `saved-${x.id}`,
        label: x.label || PROPOSAL_BLOCKS[x.block?.kind || ""]?.label || "Bloque",
        note: PROPOSAL_BLOCKS[x.block?.kind || ""]?.label || "Bloque guardado",
        make: (): ProposalBlock => ({
          ...JSON.parse(JSON.stringify(x.block)),
          id: ngUid(),
          items: (x.block?.items || []).map((it) => ({ ...it, id: ngUid() })),
        }),
      })),
    ...sections.map((x, i) => ({
      id: `section-${x.id || i}`,
      label: x.title || "Sin título",
      note: "Sección",
      make: () => proposalBlock("text", { title: x.title || "", body: x.body || "" }),
    })),
  ];
}

/** ¿Tiene algo que mostrar? Los bloques vacíos no salen en el enlace público. */
export function blockHasContent(b: ProposalBlock): boolean {
  if (b.kind === "pricing") return true;
  if (b.kind === "image") return Boolean(b.image);
  if (b.body?.trim()) return true;
  return (b.items || []).some((it) => Object.entries(it).some(([k, v]) => k !== "id" && typeof v === "string" && v.trim()));
}
