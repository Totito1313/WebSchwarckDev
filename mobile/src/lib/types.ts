export type ThemePref = "system" | "light" | "dark";

export interface PortalClient {
  id: string;
  name: string;
  accent?: string | null;
  logo_url?: string | null;
  archived?: boolean;
  welcome?: string | null;
  industry?: string | null;
  website?: string | null;
  instagram?: string | null;
  phone?: string | null;
  address?: string | null;
  hours?: string | null;
  description?: string | null;
  perms?: Record<string, boolean> | null;
  hidden?: string[] | null;
  /** Cliente de Negocio enlazado a este portal (documentos, proyectos). */
  crm_customer_id?: string | null;
  /** Identidad: accent2, font, radius, hero, theme, cover (ruta del bucket), app_name. */
  brand?: Record<string, unknown> | null;
}

export interface PortalMember {
  client_id?: string;
  user_id: string;
  email: string;
  name?: string | null;
  position?: string | null;
  phone?: string | null;
  role?: string | null;
  studio?: boolean;
  last_seen_at?: string | null;
  prefs?: Record<string, unknown> | null;
  perms?: Record<string, boolean> | null;
  hidden?: string[] | null;
}

export interface PortalEntry {
  client: PortalClient;
  member: PortalMember;
  alerts?: number;
}

export interface PortalPost {
  id: string;
  client_id: string;
  kind?: "announcement" | "update" | "delivery" | "milestone" | "report" | string;
  pinned?: boolean;
  origin?: "studio" | "client" | string;
  author?: string | null;
  created_by?: string | null;
  title: string;
  body?: string | null;
  link?: string | null;
  occurred_at: string;
  /** Aviso programado («cuando empiece su turno»). */
  notify_at?: string | null;
}

export interface PortalWork {
  id: string;
  client_id: string;
  title: string;
  status: "planned" | "doing" | "done" | string;
  day: string;
  minutes?: number | null;
  category?: string | null;
  description?: string | null;
  link?: string | null;
  done_at?: string | null;
  created_at?: string | null;
  notify_at?: string | null;
}

export interface PortalReport {
  client_id: string;
  day: string;
  author?: string | null;
  sent_at?: string | null;
  blockers?: string | null;
  notes?: string | null;
}

export interface PortalContentAsset {
  path?: string | null;
  url?: string | null;
  kind?: "image" | "video" | string | null;
  name?: string | null;
  order?: number | null;
}

export interface PortalContent {
  id: string;
  client_id: string;
  crm_post_id?: string | null;
  title: string;
  date?: string | null;
  time?: string | null;
  channel?: string | null;
  channels?: string[] | null;
  format?: string | null;
  status: "idea" | "production" | "review" | "approved" | "scheduled" | "published" | string;
  funnel?: "atraccion" | "autoridad" | "conversion" | "comunidad" | string | null;
  pillar?: string | null;
  objective?: string | null;
  cta?: string | null;
  caption?: string | null;
  hashtags?: string | null;
  script?: string | null;
  duration?: string | null;
  campaign?: string | null;
  notes?: string | null;
  link?: string | null;
  image_url?: string | null;
  assets?: (PortalContentAsset | string)[] | null;
  refs?: { url: string; label?: string }[] | null;
  production?: Record<string, unknown> | null;
  origin?: "studio" | "client" | string;
  client_verdict?: "approved" | "changes" | "rejected" | null | string;
  client_verdict_at?: string | null;
  client_verdict_name?: string | null;
  client_note?: string | null;
  created_at?: string | null;
}

export interface PortalResource {
  id: string;
  client_id: string;
  title: string;
  kind?: "link" | "doc" | "video" | "image" | "file" | string;
  category?: string | null;
  description?: string | null;
  url?: string | null;
  storage_path?: string | null;
  file_name?: string | null;
  size?: number | null;
  mime?: string | null;
  origin?: string | null;
  created_at?: string | null;
  notify_at?: string | null;
}

export interface PortalTemplate<T = Record<string, unknown>> {
  id: string;
  kind: "content" | "task";
  name: string;
  data: T;
  created_at?: string | null;
}

export interface PortalTask {
  id: string;
  client_id: string;
  title: string;
  description?: string | null;
  due_date?: string | null;
  expects?: "file" | "text" | "link" | "none" | "any" | string;
  priority?: "high" | "normal" | "low" | string;
  status: "pending" | "submitted" | "done" | string;
  submitted_at?: string | null;
  done_at?: string | null;
  client_note?: string | null;
  created_at?: string | null;
}

export interface PortalSubmission {
  id: string;
  client_id: string;
  task_id?: string | null;
  kind: "message" | "link" | "file" | "video" | string;
  body?: string | null;
  url?: string | null;
  author?: string | null;
  file_name?: string | null;
  size?: number | null;
  mime?: string | null;
  storage_path?: string | null;
  seen_at?: string | null;
  created_at: string;
}

export interface PortalMetric {
  id: string;
  client_id: string;
  month: string;
  channel: string;
  reach?: number | null;
  impressions?: number | null;
  engagement?: number | null;
  followers?: number | null;
  new_followers?: number | null;
  clicks?: number | null;
  leads?: number | null;
  sales?: number | null;
  spend?: number | null;
  posts?: number | null;
}

export interface PortalLead {
  id: string;
  client_id: string;
  name: string;
  contact?: string | null;
  source?: string | null;
  stage: "nuevo" | "contactado" | "calificado" | "propuesta" | "ganado" | "perdido" | string;
  value?: number | null;
  date?: string | null;
  campaign?: string | null;
  notes?: string | null;
}

/** Foto de un mensaje: ruta del bucket «portal» (o, en la demo, la del teléfono). */
export interface ChatAttachment {
  path: string;
  uri?: string;
  name?: string;
  mime?: string;
  width?: number;
  height?: number;
}

/** Algo del proyecto mencionado en un mensaje. */
export interface ChatRef {
  target: "content" | "task" | "post" | "meeting";
  id: string;
  title: string;
}

export interface PortalComment {
  id: string;
  client_id: string;
  target: string;
  target_id: string;
  user_id?: string | null;
  author?: string | null;
  from_studio?: boolean;
  body: string;
  created_at: string;
  attachments?: ChatAttachment[] | null;
  refs?: ChatRef[] | null;
}

export interface PortalProjectStage {
  name: string;
  done: boolean;
  done_at?: string | null;
}

export interface PortalProject {
  id: string;
  client_id: string;
  name: string;
  code?: string | null;
  status?: string | null;
  stages?: PortalProjectStage[] | null;
  tasks_done?: number | null;
  tasks_total?: number | null;
  minutes_month?: number | null;
  minutes_total?: number | null;
  start_date?: string | null;
  due_date?: string | null;
  description?: string | null;
  upcoming?: { title: string; due?: string; status?: string }[] | null;
  hidden?: boolean | null;
  updated_at?: string | null;
}

export interface PortalDocument {
  id: string;
  client_id: string;
  type: "invoice" | "quote" | "proposal" | "receipt" | string;
  number?: string | null;
  title?: string | null;
  issue_date?: string | null;
  due_date?: string | null;
  currency?: string | null;
  total?: number | null;
  paid?: number | null;
  status?: "draft" | "open" | "sent" | "viewed" | "accepted" | "partial" | "paid" | "overdue" | string;
  url?: string | null;
}

export interface PortalMeeting {
  id: string;
  client_id: string;
  origin?: "studio" | "client" | string;
  author?: string | null;
  topic: string;
  notes?: string | null;
  studio_note?: string | null;
  mode?: "video" | "in_person" | "call" | string;
  starts_at?: string | null;
  options?: string[] | null;
  duration?: number | null;
  status: "requested" | "confirmed" | "done" | "cancelled" | "declined" | string;
  link?: string | null;
  place?: string | null;
  created_at?: string | null;
}

export interface PortalRating {
  client_id: string;
  month: string;
  user_id?: string;
  author?: string | null;
  score: number;
  comment?: string | null;
  created_at?: string | null;
}

/** Fase 4 — F7: anotación visual sobre imagen/video (paridad 1:1 con schwarck-core). */
export interface PortalContentAnnotation {
  id: string;
  content_id: string;
  client_id: string;
  asset_idx: number;
  x: number;
  y: number;
  timestamp_ms?: number | null;
  author: string;
  note: string;
  resolved: boolean;
  created_at: string;
}

export interface PortalDataset {
  client: PortalClient;
  members: PortalMember[];
  posts: PortalPost[];
  content: PortalContent[];
  resources: PortalResource[];
  tasks: PortalTask[];
  submissions: PortalSubmission[];
  work: PortalWork[];
  metrics: PortalMetric[];
  leads: PortalLead[];
  comments: PortalComment[];
  reports: PortalReport[];
  projects: PortalProject[];
  documents: PortalDocument[];
  meetings: PortalMeeting[];
  ratings: PortalRating[];
  syncedAt?: string;
}

export type ActiveOverlay =
  | null
  | { type: "pieza"; id: string }
  | { type: "enviar"; taskId?: string | null }
  | { type: "buscar" }
  | { type: "comando" }
  | { type: "novedades" }
  | { type: "revisar" }
  | { type: "notificaciones"; filter?: string; openDnd?: boolean }
  | { type: "todos" }
  | { type: "chat"; target?: string; targetId?: string }
  | { type: "hilo"; target: string; id: string; title: string }
  | { type: "portales" }
  | { type: "cuenta" }
  | { type: "proyecto" }
  | { type: "reuniones" }
  | { type: "informe" }
  | { type: "valorar"; preset?: number }
  | { type: "documento"; id: string }
  | { type: "personalizar-inicio" }
  | { type: "metricas" }
  | { type: "importar-calendario" }
  | { type: "crear-menu" }
  | { type: "confirmar-reunion"; id: string }
  | {
      type: "crear";
      kind: "post" | "work" | "report" | "content" | "task" | "resource" | "lead" | "meeting";
      post?: PortalPost | null;
      work?: PortalWork | null;
      lead?: PortalLead | null;
      meeting?: PortalMeeting | null;
      content?: PortalContent | null;
      task?: PortalTask | null;
      resource?: PortalResource | null;
      date?: string;
      nexus?: boolean;
    };
