// Tipos de Negocio (el panel del estudio en /admin): facturas, gastos, proyectos,
// tareas y horas. Son los mismos objetos que guarda el Worker en `crm:*`; cada
// uno admite campos extra que la app no toca, porque al guardar se manda el
// objeto entero y el servidor lo reemplaza tal cual.

export type NgCol =
  | "customers"
  | "catalog"
  | "paytemplates"
  | "docs"
  | "projects"
  | "tasks"
  | "time"
  | "expenses"
  | "vendors"
  | "categories"
  | "pages"
  | "leads"
  | "brands"
  | "campaigns"
  | "posts"
  | "spaces";

export interface NgSettings {
  name?: string;
  currency?: string;
  hourlyRate?: number;
  dueDays?: number;
  quoteDays?: number;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgCustomer {
  id: string;
  name: string;
  company?: string;
  email?: string;
  phone?: string;
  website?: string;
  taxId?: string;
  address?: string;
  notes?: string;
  currency?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgCatalogItem {
  id: string;
  name: string;
  description?: string;
  price: number;
  currency?: string;
  [key: string]: unknown;
}

export interface NgPayTemplate {
  id: string;
  method?: string;
  name?: string;
  fields?: { label?: string; value?: string; [key: string]: unknown }[];
  link?: string;
  isDefault?: boolean;
  [key: string]: unknown;
}

export interface NgDocItem {
  id: string;
  name: string;
  description?: string;
  qty: number;
  price: number;
  [key: string]: unknown;
}

export interface NgPayment {
  id: string;
  date: string;
  amount: number;
  method?: string;
  note?: string;
  receiptId?: string;
  rate?: number;
  rateBase?: string;
  rateSource?: string;
  [key: string]: unknown;
}

export type NgDocType = "invoice" | "quote" | "proposal" | "receipt";

export interface NgDoc {
  id: string;
  type: NgDocType | string;
  status: string;
  number?: string;
  title?: string;
  issueDate?: string;
  dueDate?: string;
  validUntil?: string;
  currency?: string;
  equiv?: { currency: string; rate: number; source?: string; date?: string } | null;
  customerId?: string;
  customer?: { name?: string; company?: string; email?: string; [key: string]: unknown };
  items?: NgDocItem[];
  discount?: { type?: "amount" | "percent" | string; value?: number } | null;
  tax?: { rate?: number; [key: string]: unknown } | null;
  withholding?: { rate?: number; on?: string; [key: string]: unknown } | null;
  shipping?: { amount?: number; [key: string]: unknown } | null;
  payments?: NgPayment[];
  share?: { token?: string; [key: string]: unknown } | null;
  projectId?: string;
  invoiceId?: string;
  notes?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgStage {
  id: string;
  name: string;
  done: boolean;
  doneAt?: string;
  [key: string]: unknown;
}

export type NgProjectStatus = "pending" | "active" | "paused" | "completed";

/**
 * Un espacio: un frente de trabajo por encima de los proyectos (como en el escritorio,
 * `schwarck-core/src/spaces.rs`). Cada fila guarda el suyo en `spaceId`.
 */
export interface NgSpace {
  id: string;
  /** De 2 a 4 letras o cifras en mayúsculas («GTC»). */
  key: string;
  name: string;
  /** blue, green, teal, amber, purple, pink, orange o gray. */
  color?: string;
  group?: string;
  parentId?: string;
  order?: number;
  /** Si se le emiten facturas y cotizaciones desde la app. */
  invoicing?: boolean;
  internal?: boolean;
  currency?: string;
  rate?: number | null;
  monthlyBudget?: number;
  customerId?: string;
  billingProfileId?: string;
  archived?: boolean;
  icon?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgProject {
  id: string;
  name: string;
  code?: string;
  customerId?: string;
  status: NgProjectStatus | string;
  currency?: string;
  budget?: number;
  rate?: number;
  startDate?: string;
  dueDate?: string;
  description?: string;
  stages?: NgStage[];
  log?: { at: string; kind: string; text: string }[];
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export type NgTaskStatus = "request" | "todo" | "doing" | "review" | "done";
export type NgPriority = "" | "low" | "medium" | "high";

export interface NgCheckItem {
  id: string;
  text: string;
  done: boolean;
  [key: string]: unknown;
}

export interface NgTaskComment {
  id: string;
  text: string;
  at: string;
  [key: string]: unknown;
}

export interface NgTask {
  id: string;
  num?: number;
  projectId?: string;
  parentId?: string;
  title: string;
  status: NgTaskStatus | string;
  priority?: NgPriority | string;
  startDate?: string;
  dueDate?: string;
  value?: number;
  rate?: number | null;
  description?: string;
  checklist?: NgCheckItem[];
  comments?: NgTaskComment[];
  links?: unknown[];
  refs?: unknown[];
  order?: number;
  doneAt?: string;
  invoiceId?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgTimeEntry {
  id: string;
  projectId?: string;
  taskId?: string;
  note?: string;
  date: string;
  start?: string;
  end?: string;
  minutes: number;
  running?: boolean;
  accMs?: number;
  resumedAt?: string;
  rate?: number | null;
  billable?: boolean;
  invoiceId?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgExpense {
  id: string;
  title: string;
  amount: number;
  currency: string;
  rate?: number;
  rateSource?: string;
  rateBase?: string;
  vendorId?: string;
  vendor?: string;
  categoryId?: string;
  date: string;
  method?: string;
  notes?: string;
  receipt?: { id: string; name?: string; type?: string; size?: number; bucket?: string; path?: string; localUri?: string; [key: string]: unknown } | null;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgVendor {
  id: string;
  name: string;
  domain?: string;
  categoryId?: string;
  [key: string]: unknown;
}

export interface NgCategory {
  id: string;
  name: string;
  color?: string;
  order?: number;
  archived?: boolean;
  [key: string]: unknown;
}

export interface NgPage {
  id: string;
  title?: string;
  icon?: string;
  projectId?: string;
  blocks?: { id: string; kind?: string; text?: string; [key: string]: unknown }[];
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

// ── Leads y su origen (marcas, campañas y publicaciones de Marketing) ──

export type NgLeadStage = "new" | "contacted" | "qualified" | "proposal" | "negotiation" | "won" | "lost";

export interface NgLeadActivity {
  id: string;
  /** message, call, email, meeting, note o stage (cambio de etapa). */
  type: string;
  text: string;
  at: string;
}

export interface NgLead {
  id: string;
  name: string;
  company?: string;
  email?: string;
  phone?: string;
  website?: string;
  source?: string;
  brandId?: string;
  campaignId?: string;
  postId?: string;
  interest?: string;
  value?: number;
  currency?: string;
  stage: NgLeadStage | string;
  /** Vacía (null), la de su etapa. */
  probability?: number | null;
  /** Día del siguiente paso (YYYY-MM-DD) y qué hay que hacer. */
  nextAt?: string;
  nextNote?: string;
  lostReason?: string;
  lostFrom?: string;
  customerId?: string;
  notes?: string;
  activities?: NgLeadActivity[];
  createdOn?: string;
  stageAt?: string;
  wonAt?: string;
  lostAt?: string;
  lastContactAt?: string;
  createdAt?: string;
  updatedAt?: string;
  [key: string]: unknown;
}

export interface NgBrandAsset {
  id: string;
  title?: string;
  url: string;
  darkUrl?: string;
  note?: string;
}

/** Marca: su identidad (colores, tono, público, pilares) y sus recursos. */
export interface NgBrand {
  id: string;
  name: string;
  handle?: string;
  industry?: string;
  tone?: string;
  fonts?: string;
  logo?: string;
  colors?: { primary?: string; secondary?: string; accent?: string; [key: string]: unknown };
  guidelines?: string;
  audience?: string;
  /** Pilares de contenido, uno por línea. */
  pillars?: string;
  hashtags?: string;
  /** Grupos de hashtags: «Nombre: #uno #dos», uno por línea. */
  hashtagSets?: string;
  /** Publicaciones por semana que se quieren sacar. */
  cadence?: number;
  /** Seguidores, para la vista del feed. */
  followers?: number;
  cta?: string;
  link?: string;
  assets?: NgBrandAsset[];
  order?: number;
  [key: string]: unknown;
}

export type NgCampaignStatus = "planned" | "active" | "done";

/** Campaña: junta las publicaciones y los leads de un objetivo, con fechas y presupuesto. */
export interface NgCampaign {
  id: string;
  name: string;
  brandId?: string;
  status?: NgCampaignStatus | string;
  start?: string;
  end?: string;
  goal?: string;
  budget?: number;
  spent?: number;
  currency?: string;
  leadsTarget?: number;
  color?: string;
  notes?: string;
  [key: string]: unknown;
}

export type NgPostStatus = "idea" | "guion" | "diseno" | "aprobado" | "programado" | "publicado";
export type NgPostRole = "tof" | "mof" | "bof" | "com";
export type NgPostFormat = "reel" | "carrusel" | "imagen" | "historia" | "video";

/** Resultados que se apuntan a mano al publicarla. */
export interface NgPostMetrics {
  reach?: number;
  likes?: number;
  comments?: number;
  saves?: number;
  shares?: number;
  clicks?: number;
  follows?: number;
  [key: string]: number | undefined;
}

/** Publicación del calendario de contenido de una marca. */
export interface NgPost {
  id: string;
  title?: string;
  brandId?: string;
  campaignId?: string;
  date?: string;
  time?: string;
  format?: NgPostFormat | string;
  category?: string;
  /** Su papel en el embudo: atracción, autoridad, conversión o comunidad. */
  role?: NgPostRole | string;
  status?: NgPostStatus | string;
  assignee?: string;
  /** Color de portada cuando no hay imagen. */
  color?: string;
  /** La portada: un `storage://…` de `media` (o una dirección de antes). */
  assetUrl?: string;
  /** Sus imágenes y vídeos, en orden (los sube el conector de IA). */
  media?: { id: string; bucket: string; path: string; type: string; name: string; size: number }[];
  visualScript?: string;
  copyIg?: string;
  copyFb?: string;
  hashtags?: string;
  notes?: string;
  pillar?: string;
  url?: string;
  metrics?: NgPostMetrics;
  [key: string]: unknown;
}

/** Lo que pasó en el enlace público (/documento/#token) de un documento: aperturas, firma o rechazo. */
export interface NgDocPub {
  views?: number;
  viewedAt?: string;
  lastViewAt?: number;
  acceptedAt?: string;
  name?: string;
  mode?: "drawn" | "typed" | string;
  declinedAt?: string;
  reason?: string;
}

export interface NgData {
  settings: NgSettings;
  customers: NgCustomer[];
  catalog: NgCatalogItem[];
  paytemplates: NgPayTemplate[];
  docs: NgDoc[];
  projects: NgProject[];
  tasks: NgTask[];
  time: NgTimeEntry[];
  expenses: NgExpense[];
  vendors: NgVendor[];
  categories: NgCategory[];
  pages: NgPage[];
  leads: NgLead[];
  brands: NgBrand[];
  campaigns: NgCampaign[];
  posts: NgPost[];
  spaces: NgSpace[];
  /** Estado en vivo de enlaces públicos (/documento/#token) indexado por doc.id. */
  pub?: Record<string, NgDocPub>;
}

export type NgItem =
  | NgCustomer
  | NgCatalogItem
  | NgPayTemplate
  | NgDoc
  | NgProject
  | NgTask
  | NgTimeEntry
  | NgExpense
  | NgVendor
  | NgCategory
  | NgPage
  | NgLead
  | NgBrand
  | NgCampaign
  | NgPost
  | NgSpace;

export type NgOp =
  | { op: "put"; col: NgCol; id: string; item: NgItem; base?: string }
  | { op: "put"; col: "settings"; id: string; item: NgSettings }
  | { op: "delete"; col: NgCol; id: string };

export type NgSource = "demo" | "live" | "none";

export type NgSection =
  | "resumen"
  | "calendario"
  | "documentos"
  | "clientes"
  | "gastos"
  | "trabajo"
  | "horas"
  | "paginas"
  | "leads"
  | "marketing"
  | "portales"
  | "actividad"
  | "cobros"
  | "minegocio";
