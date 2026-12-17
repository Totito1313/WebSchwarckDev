// Centro de Notificaciones Unificado + modo «No molestar / Turno» (F3).
//
// Combina alertas accionables de todos los portales + Negocio (firmas, aprobaciones,
// entregas, mensajes, reuniones, facturas vencidas, leads y tareas) agrupadas por
// urgencia, junto al motor de horarios silenciosos sincronizado con Web y Supabase.

import type { PortalIconName } from "@/components/PortalIcon";
import { addDaysIso, formatDateTime, formatMoney, formatShortDate, todayIso } from "./format";
import {
  DOC_WORD,
  docCustomerName,
  docStatus,
  docTotals,
  ngMoney,
  pubOf,
  taskKey,
} from "./negocio-calc";
import { dueLeads, followText, leadName } from "./negocio-leads";
import type { NgData } from "./negocio-types";
import type { PortalPermKey } from "./portal-perms";
import { supabase } from "./supabase";
import type {
  PortalDataset,
  PortalEntry,
} from "./types";

// ── Modo «No molestar / Turno» ──

export interface DndPrefs {
  /** Horario silencioso automático activado. */
  enabled: boolean;
  /** Pausa manual temporal hasta fecha ISO (ej. 1h, 2h, hasta mañana). */
  pausedUntil: string | null;
  /** Inicio del silencio (HH:MM). */
  start: string;
  /** Fin del silencio (HH:MM). */
  end: string;
  /** Silenciar sábados y domingos completos. */
  weekends: boolean;
  /** Dejar pasar avisos críticos (firmas, rechazos, peticiones urgentes, facturas vencidas). */
  allowUrgent: boolean;
  /** Zona horaria IANA. */
  tz: string;
}

export interface DndStatus {
  active: boolean;
  reason: "paused" | "weekend" | "schedule" | null;
  untilLabel: string | null;
  summary: string;
}

export const DND_STORAGE_KEY = "schwarck:mobile:dnd:v1";
export const NOTIF_DISMISSED_KEY = "schwarck:mobile:notif-dismissed:v1";

export const DEFAULT_DND: DndPrefs = {
  enabled: false,
  pausedUntil: null,
  start: "20:00",
  end: "09:00",
  weekends: false,
  allowUrgent: true,
  tz: "America/Caracas",
};

export const DND_PRESETS: {
  id: string;
  label: string;
  sub: string;
  patch: Partial<DndPrefs>;
}[] = [
  {
    id: "turno",
    label: "Turno laboral",
    sub: "Silencio 19:00–09:00 · lun–vie",
    patch: { enabled: true, start: "19:00", end: "09:00", weekends: true },
  },
  {
    id: "noche",
    label: "Noche tranquila",
    sub: "Silencio 21:00–08:00 todos los días",
    patch: { enabled: true, start: "21:00", end: "08:00", weekends: false },
  },
  {
    id: "descanso",
    label: "Descanso nocturno",
    sub: "Silencio 22:00–07:30 todos los días",
    patch: { enabled: true, start: "22:00", end: "07:30", weekends: false },
  },
];

export const NOTIFICATION_CATEGORIES: {
  key: string;
  label: string;
  description: string;
  icon: PortalIconName;
  color: string;
}[] = [
  {
    key: "peticiones",
    label: "Peticiones y recordatorios",
    description: "Material que te pedimos y fechas límite",
    icon: "tray",
    color: "#ff9800",
  },
  {
    key: "trabajo",
    label: "Reporte diario",
    description: "Tareas hechas y avances del día",
    icon: "list-check",
    color: "#34c759",
  },
  {
    key: "marketing",
    label: "Contenido y resultados",
    description: "Piezas por aprobar, publicaciones y métricas",
    icon: "megaphone",
    color: "#00b8d4",
  },
  {
    key: "avisos",
    label: "Anuncios, documentos y reuniones",
    description: "Tablón, facturas, propuestas y citas",
    icon: "bell",
    color: "#387aff",
  },
  {
    key: "mensajes",
    label: "Respuestas y chat",
    description: "Mensajes del estudio en hilos y chat directo",
    icon: "comments",
    color: "#9c27b0",
  },
];

function validHm(value: unknown, fallback: string): string {
  const m = /^(\d{1,2}):(\d{2})$/.exec(String(value ?? "").trim());
  if (!m) return fallback;
  const h = Number(m[1]);
  const min = Number(m[2]);
  if (h < 0 || h > 23 || min < 0 || min > 59) return fallback;
  return `${String(h).padStart(2, "0")}:${String(min).padStart(2, "0")}`;
}

export function normalizeDnd(raw: unknown): DndPrefs {
  const src = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  let fallbackTz = "America/Caracas";
  try {
    fallbackTz = Intl.DateTimeFormat().resolvedOptions().timeZone || "America/Caracas";
  } catch {
    // ignore
  }
  const tz = typeof src.tz === "string" && src.tz.trim() ? src.tz.trim() : fallbackTz;
  const pausedUntil =
    typeof src.pausedUntil === "string" && Number.isFinite(Date.parse(src.pausedUntil))
      ? src.pausedUntil
      : null;
  return {
    enabled: Boolean(src.enabled),
    pausedUntil,
    start: validHm(src.start, DEFAULT_DND.start),
    end: validHm(src.end, DEFAULT_DND.end),
    weekends: Boolean(src.weekends),
    allowUrgent: src.allowUrgent !== false,
    tz,
  };
}

function hmToMinutes(hm: string): number {
  const [h, m] = hm.split(":").map(Number);
  return h * 60 + m;
}

/** Avanza o retrocede una hora HH:MM en incrementos de `stepMinutes` (ej. ±30 min). */
export function shiftHm(hm: string, stepMinutes: number): string {
  const total = (hmToMinutes(validHm(hm, "09:00")) + stepMinutes + 1440) % 1440;
  const h = Math.floor(total / 60);
  const m = total % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

export function pauseUntilIso(
  kind: "1h" | "2h" | "tomorrow" | "off",
  endHm = "09:00",
  now = new Date(),
): string | null {
  if (kind === "off") return null;
  if (kind === "1h") return new Date(now.getTime() + 3_600_000).toISOString();
  if (kind === "2h") return new Date(now.getTime() + 7_200_000).toISOString();
  const [h, m] = validHm(endHm, "09:00").split(":").map(Number);
  const target = new Date(now);
  target.setDate(target.getDate() + 1);
  target.setHours(h, m, 0, 0);
  return target.toISOString();
}

export function getDndStatus(raw: DndPrefs | null | undefined, now = new Date()): DndStatus {
  const dnd = normalizeDnd(raw);
  if (dnd.pausedUntil) {
    const until = Date.parse(dnd.pausedUntil);
    if (Number.isFinite(until) && until > now.getTime()) {
      const target = new Date(until);
      const hhmm = `${String(target.getHours()).padStart(2, "0")}:${String(target.getMinutes()).padStart(2, "0")}`;
      const sameDay = target.toDateString() === now.toDateString();
      const untilLabel = sameDay ? `las ${hhmm}` : `mañana ${hhmm}`;
      return {
        active: true,
        reason: "paused",
        untilLabel,
        summary: `En pausa hasta ${untilLabel}`,
      };
    }
  }

  if (!dnd.enabled) {
    return {
      active: false,
      reason: null,
      untilLabel: null,
      summary: "Nada silenciado",
    };
  }

  let weekday = "";
  let minutes = 0;
  try {
    const parts = new Intl.DateTimeFormat("en-US", {
      timeZone: dnd.tz,
      weekday: "short",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    }).formatToParts(now);
    const get = (t: string) => parts.find((p) => p.type === t)?.value || "";
    weekday = get("weekday").toLowerCase();
    minutes = (Number(get("hour")) % 24) * 60 + Number(get("minute"));
  } catch {
    minutes = now.getHours() * 60 + now.getMinutes();
    weekday = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"][now.getDay()];
  }

  if (dnd.weekends && (weekday.startsWith("sat") || weekday.startsWith("sun"))) {
    return {
      active: true,
      reason: "weekend",
      untilLabel: `lunes ${dnd.end}`,
      summary: `Fin de semana en silencio · vuelve el lunes ${dnd.end}`,
    };
  }

  const startMin = hmToMinutes(dnd.start);
  const endMin = hmToMinutes(dnd.end);
  const inWindow =
    startMin !== endMin &&
    (startMin > endMin
      ? minutes >= startMin || minutes < endMin
      : minutes >= startMin && minutes < endMin);

  if (inWindow) {
    return {
      active: true,
      reason: "schedule",
      untilLabel: `las ${dnd.end}`,
      summary: `No molestar hasta las ${dnd.end}`,
    };
  }

  return {
    active: false,
    reason: null,
    untilLabel: null,
    summary: `Turno activo · silencio ${dnd.start}–${dnd.end}`,
  };
}

// ── Centro de Notificaciones Unificado ──

export type NotificationUrgency = "urgent" | "today" | "recent";
export type NotificationSource = "portal" | "negocio";
export type NotificationCategory =
  | "signature"
  | "overdue"
  | "approval"
  | "submission"
  | "task"
  | "meeting"
  | "message"
  | "lead"
  | "post";

export type NotificationTarget =
  | { kind: "portal-pieza"; clientId: string; id: string }
  | { kind: "portal-chat"; clientId: string; target: string; targetId: string }
  | { kind: "portal-enviar"; clientId: string; taskId?: string | null }
  | { kind: "portal-task"; clientId: string; id: string }
  | { kind: "portal-meeting"; clientId: string; id?: string; confirm?: boolean }
  | { kind: "portal-doc"; clientId: string; id: string }
  | { kind: "portal-hilo"; clientId: string; target: string; id: string; title: string }
  | { kind: "portal-open"; clientId: string }
  | { kind: "negocio"; section: "documentos" | "leads" | "trabajo"; id: string };

export interface UnifiedNotification {
  id: string;
  urgency: NotificationUrgency;
  source: NotificationSource;
  category: NotificationCategory;
  icon: PortalIconName;
  color: string;
  eyebrow: string;
  title: string;
  body?: string | null;
  at: string;
  /** Nombre del portal cuando viene de un cliente (permite distinguir portales en vista estudio). */
  portalId?: string;
  portalName?: string;
  portalColor?: string | null;
  badgeLabel?: string;
  badgeTone?: "danger" | "warning" | "accent" | "success" | "blue" | "default";
  target: NotificationTarget;
  /** Acción rápida directa sobre la fila (sin tener que abrir nada). */
  quickAction?: {
    kind: "mark-submission-seen" | "approve-task";
    label: string;
    entityId: string;
    clientId: string;
  };
  /** Enlace o archivo descargable directo (entregas del cliente). */
  attachment?: { url?: string | null; storagePath?: string | null; label: string };
}

export interface CrossPortalSnapshot {
  submissions: {
    id: string;
    client_id: string;
    kind: string;
    body?: string | null;
    url?: string | null;
    author?: string | null;
    file_name?: string | null;
    storage_path?: string | null;
    created_at: string;
  }[];
  tasks: {
    id: string;
    client_id: string;
    title: string;
    status: string;
    priority?: string | null;
    due_date?: string | null;
    submitted_at?: string | null;
    created_at?: string | null;
    client_note?: string | null;
  }[];
  content: {
    id: string;
    client_id: string;
    title: string;
    status: string;
    origin?: string | null;
    client_verdict?: string | null;
    client_verdict_at?: string | null;
    client_verdict_name?: string | null;
    client_note?: string | null;
    created_at?: string | null;
  }[];
  meetings: {
    id: string;
    client_id: string;
    topic: string;
    status: string;
    author?: string | null;
    starts_at?: string | null;
    created_at?: string | null;
  }[];
  comments: {
    id: string;
    client_id: string;
    target: string;
    target_id: string;
    author?: string | null;
    from_studio?: boolean | null;
    body: string;
    created_at: string;
  }[];
  documents: {
    id: string;
    client_id: string;
    type: string;
    number?: string | null;
    title?: string | null;
    status?: string | null;
    total?: number | null;
    paid?: number | null;
    currency?: string | null;
    due_date?: string | null;
    crm_doc_id?: string | null;
    updated_at?: string | null;
    created_at?: string | null;
  }[];
}

/**
 * Carga en paralelo todas las alertas abiertas de TODOS los portales no archivados
 * para el modo estudio (sin descargar tablas pesadas ni métricas).
 */
export async function fetchCrossPortalSnapshot(
  activeClientIds: string[],
): Promise<CrossPortalSnapshot> {
  if (!activeClientIds.length) {
    return { submissions: [], tasks: [], content: [], meetings: [], comments: [], documents: [] };
  }
  const today = todayIso();
  const since14d = new Date(Date.now() - 14 * 86_400_000).toISOString();
  const dayStart = `${today}T00:00:00`;
  const dayEnd = `${addDaysIso(today, 2)}T00:00:00`;

  const [subsRes, tasksRes, contentRes, meetingsRes, commentsRes, docsRes] = await Promise.all([
    supabase
      .from("portal_submissions")
      .select("id,client_id,kind,body,url,author,file_name,storage_path,created_at")
      .in("client_id", activeClientIds)
      .is("seen_at", null)
      .order("created_at", { ascending: false })
      .limit(120),
    supabase
      .from("portal_tasks")
      .select("id,client_id,title,status,priority,due_date,submitted_at,created_at,client_note")
      .in("client_id", activeClientIds)
      .or(`status.eq.submitted,and(status.eq.pending,due_date.lte.${today})`)
      .order("created_at", { ascending: false })
      .limit(120),
    supabase
      .from("portal_content")
      .select(
        "id,client_id,title,status,origin,client_verdict,client_verdict_at,client_verdict_name,client_note,created_at",
      )
      .in("client_id", activeClientIds)
      .or("client_verdict.in.(changes,rejected),and(origin.eq.client,status.eq.idea)")
      .order("created_at", { ascending: false })
      .limit(120),
    supabase
      .from("portal_meetings")
      .select("id,client_id,topic,status,author,starts_at,created_at")
      .in("client_id", activeClientIds)
      .or(`status.eq.requested,and(status.eq.confirmed,starts_at.gte.${dayStart},starts_at.lt.${dayEnd})`)
      .order("created_at", { ascending: false })
      .limit(80),
    supabase
      .from("portal_comments")
      .select("id,client_id,target,target_id,author,from_studio,body,created_at")
      .in("client_id", activeClientIds)
      .gte("created_at", since14d)
      .order("created_at", { ascending: false })
      .limit(200),
    supabase
      .from("portal_documents")
      .select(
        "id,client_id,type,number,title,status,total,paid,currency,due_date,crm_doc_id,updated_at,created_at",
      )
      .in("client_id", activeClientIds)
      .in("status", ["accepted", "declined"])
      .gte("updated_at", since14d)
      .order("updated_at", { ascending: false })
      .limit(60),
  ]);

  return {
    submissions: (subsRes.error ? [] : (subsRes.data ?? [])) as CrossPortalSnapshot["submissions"],
    tasks: (tasksRes.error ? [] : (tasksRes.data ?? [])) as CrossPortalSnapshot["tasks"],
    content: (contentRes.error ? [] : (contentRes.data ?? [])) as CrossPortalSnapshot["content"],
    meetings: (meetingsRes.error ? [] : (meetingsRes.data ?? [])) as CrossPortalSnapshot["meetings"],
    comments: (commentsRes.error ? [] : (commentsRes.data ?? [])) as CrossPortalSnapshot["comments"],
    documents: (docsRes.error ? [] : (docsRes.data ?? [])) as CrossPortalSnapshot["documents"],
  };
}

const URGENCY_RANK: Record<NotificationUrgency, number> = {
  urgent: 0,
  today: 1,
  recent: 2,
};

function sentKindLabel(kind: string): string {
  if (kind === "video") return "un vídeo";
  if (kind === "file") return "un archivo";
  if (kind === "link") return "un enlace";
  return "un mensaje";
}

export function buildUnifiedNotifications({
  studio,
  data,
  activeEntry,
  portals,
  crossPortal,
  ngData,
  can,
  chatRead,
  dismissedIds,
  nowMs,
}: {
  studio: boolean;
  data: PortalDataset | null;
  activeEntry: PortalEntry | null;
  portals: PortalEntry[];
  crossPortal?: CrossPortalSnapshot | null;
  ngData?: NgData | null;
  can: (perm: PortalPermKey) => boolean;
  chatRead: Record<string, string>;
  dismissedIds?: Set<string>;
  nowMs?: number;
}): UnifiedNotification[] {
  const now = nowMs ?? Date.now();
  const today = todayIso();
  const soon3d = addDaysIso(today, 3);
  const cutoff14d = now - 14 * 86_400_000;
  const cutoff48h = now - 48 * 3_600_000;
  const items: UnifiedNotification[] = [];

  const portalMap = new Map<string, PortalEntry>();
  for (const p of portals) portalMap.set(p.client.id, p);

  const portalMeta = (clientId: string) => {
    const p = portalMap.get(clientId);
    return {
      portalId: clientId,
      portalName: p?.client.name || (clientId === data?.client.id ? data?.client.name : "Portal"),
      portalColor: p?.client.accent || null,
    };
  };

  if (studio) {
    // ── 1. Fuente Portales (todos si existe crossPortal; si no, el portal activo) ──
    const subs = crossPortal
      ? crossPortal.submissions
      : (data?.submissions ?? []).filter((s) => !s.seen_at);
    const tasks = crossPortal
      ? crossPortal.tasks
      : (data?.tasks ?? []).filter(
          (t) => t.status === "submitted" || (t.status === "pending" && Boolean(t.due_date) && t.due_date! <= today),
        );
    const content = crossPortal
      ? crossPortal.content
      : (data?.content ?? []).filter(
          (c) =>
            c.client_verdict === "changes" ||
            c.client_verdict === "rejected" ||
            (c.origin === "client" && c.status === "idea"),
        );
    const meetings = crossPortal
      ? crossPortal.meetings
      : (data?.meetings ?? []).filter(
          (m) =>
            m.status === "requested" ||
            (m.status === "confirmed" &&
              Boolean(m.starts_at) &&
              m.starts_at!.slice(0, 10) >= today &&
              m.starts_at!.slice(0, 10) <= addDaysIso(today, 1)),
        );
    const comments = crossPortal ? crossPortal.comments : (data?.comments ?? []);
    const portalDocs = crossPortal
      ? crossPortal.documents
      : (data?.documents ?? []).filter((d) => d.status === "accepted" || d.status === "declined");

    // Firmas y rechazos en Negocio (para deduplicar con portal_documents)
    const seenCrmDocIds = new Set<string>();

    if (ngData) {
      const base = ngData.settings.currency || "USD";
      for (const doc of ngData.docs) {
        if (doc.type === "receipt" || doc.status === "draft" || doc.status === "void") continue;
        const pub = pubOf(doc, ngData);
        const st = docStatus(doc, today, pub);
        const customer = docCustomerName(doc, ngData);
        const label = `${DOC_WORD[doc.type] || "Documento"}${doc.number ? ` ${doc.number}` : ""}`;
        const totals = docTotals(doc);
        const amountStr = ngMoney(totals.due > 0 ? totals.due : totals.total, doc.currency || base);

        // Firmas o rechazos recientes en /documento/#token
        if (pub?.acceptedAt && Date.parse(pub.acceptedAt) >= cutoff14d) {
          seenCrmDocIds.add(doc.id);
          items.push({
            id: `ng-sign-${doc.id}`,
            urgency: "urgent",
            source: "negocio",
            category: "signature",
            icon: "circle-check-fill",
            color: "#34c759",
            eyebrow: `Firmado · ${customer}`,
            title: `${pub.name || customer} firmó ${label}`,
            body: doc.title ? `${doc.title} · ${amountStr}` : amountStr,
            at: pub.acceptedAt,
            badgeLabel: "Firmada",
            badgeTone: "success",
            target: { kind: "negocio", section: "documentos", id: doc.id },
          });
        } else if (pub?.declinedAt && Date.parse(pub.declinedAt) >= cutoff14d) {
          seenCrmDocIds.add(doc.id);
          items.push({
            id: `ng-decl-${doc.id}`,
            urgency: "urgent",
            source: "negocio",
            category: "signature",
            icon: "circle-xmark-fill",
            color: "#ff3b30",
            eyebrow: `Rechazado · ${customer}`,
            title: `${customer} rechazó ${label}`,
            body: pub.reason || doc.title || amountStr,
            at: pub.declinedAt,
            badgeLabel: "Rechazada",
            badgeTone: "danger",
            target: { kind: "negocio", section: "documentos", id: doc.id },
          });
        } else if (
          pub?.viewedAt &&
          (st === "viewed" || st === "sent") &&
          Date.parse(pub.viewedAt) >= cutoff48h
        ) {
          items.push({
            id: `ng-view-${doc.id}`,
            urgency: "recent",
            source: "negocio",
            category: "signature",
            icon: "eye",
            color: "#9c27b0",
            eyebrow: `Visto en línea · ${customer}`,
            title: `Abrieron ${label}`,
            body: `${pub.views && pub.views > 1 ? `${pub.views} visitas` : "1 visita"} · ${amountStr}`,
            at: pub.viewedAt,
            badgeLabel: "Vista",
            badgeTone: "accent",
            target: { kind: "negocio", section: "documentos", id: doc.id },
          });
        }

        // Facturas vencidas o por vencer en <= 3 días
        if (doc.type === "invoice" && st === "overdue") {
          items.push({
            id: `ng-overdue-${doc.id}`,
            urgency: "urgent",
            source: "negocio",
            category: "overdue",
            icon: "triangle-exclamation",
            color: "#ff3b30",
            eyebrow: `Factura vencida · ${customer}`,
            title: `${label} · ${amountStr}`,
            body: doc.dueDate ? `Venció el ${formatShortDate(doc.dueDate)}` : "Pendiente de cobro",
            at: doc.dueDate ? `${doc.dueDate}T12:00:00Z` : doc.updatedAt || new Date(now).toISOString(),
            badgeLabel: "Vencida",
            badgeTone: "danger",
            target: { kind: "negocio", section: "documentos", id: doc.id },
          });
        } else if (
          doc.type === "invoice" &&
          (st === "pending" || st === "partial") &&
          doc.dueDate &&
          doc.dueDate >= today &&
          doc.dueDate <= soon3d
        ) {
          items.push({
            id: `ng-soon-${doc.id}`,
            urgency: "today",
            source: "negocio",
            category: "overdue",
            icon: "clock",
            color: "#ff9800",
            eyebrow: `Cobro próximo · ${customer}`,
            title: `${label} · ${amountStr}`,
            body:
              doc.dueDate === today
                ? "Vence hoy"
                : `Vence el ${formatShortDate(doc.dueDate)}`,
            at: `${doc.dueDate}T12:00:00Z`,
            badgeLabel: doc.dueDate === today ? "Hoy" : "Pronto",
            badgeTone: "warning",
            target: { kind: "negocio", section: "documentos", id: doc.id },
          });
        }
      }

      // Seguimientos de leads atrasados o de hoy
      for (const l of dueLeads(ngData, today)) {
        const late = Boolean(l.nextAt && l.nextAt < today);
        items.push({
          id: `ng-lead-${l.id}`,
          urgency: late ? "urgent" : "today",
          source: "negocio",
          category: "lead",
          icon: "funnel",
          color: late ? "#ff3b30" : "#ff9800",
          eyebrow: late ? `Lead atrasado · ${followText(l.nextAt, today)}` : "Seguimiento hoy",
          title: leadName(l),
          body: l.nextNote || l.interest || l.company || "Contactar al prospecto",
          at: l.nextAt ? `${l.nextAt}T10:00:00Z` : l.updatedAt || new Date(now).toISOString(),
          badgeLabel: late ? "Atrasado" : "Hoy",
          badgeTone: late ? "danger" : "warning",
          target: { kind: "negocio", section: "leads", id: l.id },
        });
      }

      // Tareas de Negocio vencidas o para hoy
      for (const t of ngData.tasks) {
        if (t.status === "done" || !t.dueDate || t.dueDate > today) continue;
        const late = t.dueDate < today;
        items.push({
          id: `ng-task-${t.id}`,
          urgency: late ? "urgent" : "today",
          source: "negocio",
          category: "task",
          icon: "list-check",
          color: late ? "#ff3b30" : "#387aff",
          eyebrow: `${taskKey(t, ngData)} · ${late ? "Tarea vencida" : "Vence hoy"}`,
          title: t.title || "Tarea pendiente",
          body: late ? `Venció el ${formatShortDate(t.dueDate)}` : "Programada para hoy",
          at: `${t.dueDate}T11:00:00Z`,
          badgeLabel: late ? "Vencida" : "Hoy",
          badgeTone: late ? "danger" : "blue",
          target: { kind: "negocio", section: "trabajo", id: t.id },
        });
      }
    }

    // Firmas/rechazos en portal_documents (solo si no están ya cubiertos por Negocio)
    for (const d of portalDocs) {
      const crmId = (d as { crm_doc_id?: string | null }).crm_doc_id;
      if (crmId && seenCrmDocIds.has(crmId)) continue;
      const pm = portalMeta(d.client_id);
      const accepted = d.status === "accepted";
      items.push({
        id: `p-doc-${d.id}`,
        urgency: "urgent",
        source: "portal",
        category: "signature",
        icon: accepted ? "circle-check-fill" : "circle-xmark-fill",
        color: accepted ? "#34c759" : "#ff3b30",
        eyebrow: `${accepted ? "Firmó" : "Rechazó"} documento`,
        title: d.title || `${DOC_WORD[d.type] || "Documento"} ${d.number || ""}`.trim(),
        body: d.total ? formatMoney(d.total, d.currency || "USD") : undefined,
        at: (d as { updated_at?: string | null }).updated_at || new Date(now).toISOString(),
        ...pm,
        badgeLabel: accepted ? "Firmada" : "Rechazada",
        badgeTone: accepted ? "success" : "danger",
        target: { kind: "portal-doc", clientId: d.client_id, id: d.id },
      });
    }

    // Piezas con solicitud de cambios, rechazo o propuesta de idea
    for (const c of content) {
      const pm = portalMeta(c.client_id);
      if (c.client_verdict === "changes" || c.client_verdict === "rejected") {
        const rejected = c.client_verdict === "rejected";
        items.push({
          id: `p-content-${c.id}`,
          urgency: "urgent",
          source: "portal",
          category: "approval",
          icon: rejected ? "circle-xmark" : "pencil",
          color: rejected ? "#ff3b30" : "#ff9800",
          eyebrow: rejected ? "Pieza rechazada" : "Pide cambios",
          title: c.title,
          body: c.client_note || `${c.client_verdict_name || "El cliente"} dejó su veredicto`,
          at: c.client_verdict_at || c.created_at || new Date(now).toISOString(),
          ...pm,
          badgeLabel: rejected ? "Rechazada" : "Cambios",
          badgeTone: rejected ? "danger" : "warning",
          target: { kind: "portal-pieza", clientId: c.client_id, id: c.id },
        });
      } else if (c.origin === "client" && c.status === "idea") {
        items.push({
          id: `p-idea-${c.id}`,
          urgency: "recent",
          source: "portal",
          category: "approval",
          icon: "sparkles",
          color: "#9c27b0",
          eyebrow: "Propone publicación",
          title: c.title,
          body: "Idea nueva enviada desde el portal",
          at: c.created_at || new Date(now).toISOString(),
          ...pm,
          badgeLabel: "Idea",
          badgeTone: "accent",
          target: { kind: "portal-pieza", clientId: c.client_id, id: c.id },
        });
      }
    }

    // Reuniones solicitadas y reuniones confirmadas próximas
    for (const m of meetings) {
      const pm = portalMeta(m.client_id);
      if (m.status === "requested") {
        items.push({
          id: `p-meet-req-${m.id}`,
          urgency: "urgent",
          source: "portal",
          category: "meeting",
          icon: "video",
          color: "#387aff",
          eyebrow: "Solicitud de reunión",
          title: m.topic,
          body: `${m.author || "El cliente"} propuso horarios para agendar`,
          at: m.created_at || new Date(now).toISOString(),
          ...pm,
          badgeLabel: "Confirmar",
          badgeTone: "blue",
          target: { kind: "portal-meeting", clientId: m.client_id, id: m.id, confirm: true },
        });
      } else if (m.status === "confirmed" && m.starts_at) {
        items.push({
          id: `p-meet-up-${m.id}`,
          urgency: "today",
          source: "portal",
          category: "meeting",
          icon: "calendar",
          color: "#34c759",
          eyebrow: "Reunión confirmada",
          title: m.topic,
          body: formatDateTime(m.starts_at),
          at: m.starts_at,
          ...pm,
          badgeLabel: "Próxima",
          badgeTone: "success",
          target: { kind: "portal-meeting", clientId: m.client_id, id: m.id },
        });
      }
    }

    // Entregas sin ver del cliente
    for (const s of subs) {
      const pm = portalMeta(s.client_id);
      items.push({
        id: `p-sub-${s.id}`,
        urgency: "today",
        source: "portal",
        category: "submission",
        icon: "paper-plane",
        color: "#34c759",
        eyebrow: `${s.author || "El cliente"} envió ${sentKindLabel(s.kind)}`,
        title: s.file_name || s.url || s.body || "Entrega recibida",
        body: s.body && (s.file_name || s.url) ? s.body : undefined,
        at: s.created_at,
        ...pm,
        badgeLabel: "Sin ver",
        badgeTone: "success",
        target: { kind: "portal-open", clientId: s.client_id },
        quickAction: {
          kind: "mark-submission-seen",
          label: "Visto",
          entityId: s.id,
          clientId: s.client_id,
        },
        attachment:
          s.url || s.storage_path
            ? {
                url: s.url,
                storagePath: s.storage_path,
                label: s.storage_path ? s.file_name || "Archivo" : "Abrir enlace",
              }
            : undefined,
      });
    }

    // Peticiones entregadas (por aprobar) o vencidas
    for (const t of tasks) {
      const pm = portalMeta(t.client_id);
      if (t.status === "submitted") {
        items.push({
          id: `p-task-sub-${t.id}`,
          urgency: "today",
          source: "portal",
          category: "task",
          icon: "tray",
          color: "#ff9800",
          eyebrow: "Petición entregada",
          title: t.title,
          body: t.client_note || "Lista para revisar y dar por buena",
          at: t.submitted_at || t.created_at || new Date(now).toISOString(),
          ...pm,
          badgeLabel: "Entregada",
          badgeTone: "warning",
          target: { kind: "portal-task", clientId: t.client_id, id: t.id },
          quickAction: {
            kind: "approve-task",
            label: "Aprobar",
            entityId: t.id,
            clientId: t.client_id,
          },
        });
      } else if (t.status === "pending" && t.due_date && t.due_date <= today) {
        const late = t.due_date < today;
        items.push({
          id: `p-task-due-${t.id}`,
          urgency: late ? "urgent" : "today",
          source: "portal",
          category: "task",
          icon: "tray",
          color: late ? "#ff3b30" : "#ff9800",
          eyebrow: late ? "Petición sin respuesta (vencida)" : "Petición vence hoy",
          title: t.title,
          body: `Fecha límite: ${formatShortDate(t.due_date)}`,
          at: `${t.due_date}T12:00:00Z`,
          ...pm,
          badgeLabel: late ? "Vencida" : "Hoy",
          badgeTone: late ? "danger" : "warning",
          target: { kind: "portal-task", clientId: t.client_id, id: t.id },
        });
      }
    }

    // Mensajes/comentarios del cliente sin respuesta del estudio (último mensaje por hilo)
    const lastStudioByThread = new Map<string, string>();
    const latestClientByThread = new Map<string, (typeof comments)[number]>();
    for (const cm of comments) {
      const key = `${cm.client_id}:${cm.target}:${cm.target_id}`;
      if (cm.from_studio) {
        const prev = lastStudioByThread.get(key);
        if (!prev || cm.created_at > prev) lastStudioByThread.set(key, cm.created_at);
      } else {
        const prev = latestClientByThread.get(key);
        if (!prev || cm.created_at > prev.created_at) latestClientByThread.set(key, cm);
      }
    }
    for (const [key, cm] of latestClientByThread.entries()) {
      const studioAt = lastStudioByThread.get(key);
      if (studioAt && studioAt >= cm.created_at) continue;
      const pm = portalMeta(cm.client_id);
      const isDirect = cm.target === "portal";
      items.push({
        id: `p-msg-${cm.id}`,
        urgency: isDirect ? "today" : "recent",
        source: "portal",
        category: "message",
        icon: "comments",
        color: "#00b8d4",
        eyebrow: isDirect
          ? `${cm.author || "El cliente"} en chat directo`
          : `${cm.author || "El cliente"} comentó`,
        title: cm.body,
        body: isDirect ? "Sin respuesta del estudio" : undefined,
        at: cm.created_at,
        ...pm,
        badgeLabel: "Responder",
        badgeTone: "accent",
        target: {
          kind: "portal-chat",
          clientId: cm.client_id,
          target: cm.target,
          targetId: cm.target_id,
        },
      });
    }
  } else if (data) {
    // ── Modo Cliente (respetando todos los permisos granulares) ──
    const cid = data.client.id;
    const lastSeenMs = activeEntry?.member.last_seen_at
      ? Date.parse(activeEntry.member.last_seen_at)
      : 0;

    // Documentos por pagar o por firmar
    if (can("docs.view")) {
      for (const d of data.documents) {
        const waitingInvoice =
          d.type === "invoice" && ["open", "partial", "viewed", "overdue"].includes(String(d.status));
        const waitingSign =
          (d.type === "quote" || d.type === "proposal") &&
          ["open", "sent", "viewed"].includes(String(d.status));
        if (!waitingInvoice && !waitingSign) continue;
        const overdue = Boolean(waitingInvoice && d.due_date && d.due_date < today);
        const amountDue = Math.max(0, (Number(d.total) || 0) - (Number(d.paid) || 0));
        items.push({
          id: `c-doc-${d.id}`,
          urgency: overdue || waitingSign ? "urgent" : "today",
          source: "portal",
          category: waitingSign ? "signature" : "overdue",
          icon: "file-text",
          color: overdue ? "#ff3b30" : "#ff9800",
          eyebrow: waitingSign
            ? `${DOC_WORD[d.type] || "Documento"} por revisar`
            : overdue
              ? "Factura vencida"
              : "Factura pendiente",
          title: d.title || `${DOC_WORD[d.type] || "Documento"} ${d.number || ""}`.trim(),
          body: [
            amountDue > 0 ? formatMoney(amountDue, d.currency || "USD") : null,
            d.due_date ? `Vence ${formatShortDate(d.due_date)}` : null,
          ]
            .filter(Boolean)
            .join(" · "),
          at: d.due_date ? `${d.due_date}T12:00:00Z` : d.issue_date ? `${d.issue_date}T12:00:00Z` : new Date(now).toISOString(),
          badgeLabel: waitingSign ? "Firmar" : overdue ? "Vencida" : "Pagar",
          badgeTone: overdue ? "danger" : "warning",
          target: { kind: "portal-doc", clientId: cid, id: d.id },
        });
      }
    }

    // Peticiones pendientes
    if (can("tasks.view")) {
      for (const t of data.tasks) {
        if (t.status !== "pending") continue;
        const urgent =
          t.priority === "high" || (Boolean(t.due_date) && String(t.due_date) <= today);
        items.push({
          id: `c-task-${t.id}`,
          urgency: urgent ? "urgent" : "today",
          source: "portal",
          category: "task",
          icon: "tray",
          color: urgent ? "#ff3b30" : "#ff9800",
          eyebrow:
            t.priority === "high"
              ? "Petición urgente"
              : t.due_date && t.due_date < today
                ? "Petición vencida"
                : "Te pedimos",
          title: t.title,
          body: t.due_date ? `Para el ${formatShortDate(t.due_date)}` : t.description,
          at: t.created_at || new Date(now).toISOString(),
          badgeLabel: can("tasks.submit") || can("send") ? "Entregar" : "Ver",
          badgeTone: urgent ? "danger" : "warning",
          target:
            can("tasks.submit") || can("send")
              ? { kind: "portal-enviar", clientId: cid, taskId: t.id }
              : { kind: "portal-chat", clientId: cid, target: "task", targetId: t.id },
        });
      }
    }

    // Piezas por aprobar
    if (can("content.view") && can("content.approve")) {
      for (const c of data.content) {
        if (c.status !== "review" || c.client_verdict) continue;
        const soon = Boolean(c.date && c.date <= addDaysIso(today, 2));
        items.push({
          id: `c-review-${c.id}`,
          urgency: soon ? "urgent" : "today",
          source: "portal",
          category: "approval",
          icon: "sparkles",
          color: "#00b8d4",
          eyebrow: "Esperando tu aprobación",
          title: c.title,
          body: c.date ? `Programada para el ${formatShortDate(c.date)}` : c.format,
          at: c.created_at || (c.date ? `${c.date}T12:00:00Z` : new Date(now).toISOString()),
          badgeLabel: "Aprobar",
          badgeTone: "accent",
          target: { kind: "portal-pieza", clientId: cid, id: c.id },
        });
      }
    }

    // Reuniones confirmadas próximas
    for (const m of data.meetings) {
      if (m.status !== "confirmed" || !m.starts_at) continue;
      const ms = Date.parse(m.starts_at);
      if (!Number.isFinite(ms) || ms + (m.duration || 30) * 60_000 < now) continue;
      const within48h = ms - now <= 48 * 3_600_000;
      items.push({
        id: `c-meet-${m.id}`,
        urgency: within48h ? "urgent" : "today",
        source: "portal",
        category: "meeting",
        icon: "video",
        color: "#34c759",
        eyebrow: within48h ? "Reunión próxima" : "Reunión confirmada",
        title: m.topic,
        body: formatDateTime(m.starts_at),
        at: m.starts_at,
        badgeLabel: "Ver",
        badgeTone: "success",
        target: { kind: "portal-meeting", clientId: cid, id: m.id },
      });
    }

    // Mensajes del estudio no leídos
    const latestStudioByThread = new Map<string, (typeof data.comments)[number]>();
    for (const cm of data.comments) {
      if (!cm.from_studio) continue;
      const threadKey = `${cm.target}:${cm.target_id}`;
      const seenAt = chatRead[threadKey];
      if (seenAt && cm.created_at <= seenAt) continue;
      const prev = latestStudioByThread.get(threadKey);
      if (!prev || cm.created_at > prev.created_at) latestStudioByThread.set(threadKey, cm);
    }
    for (const cm of latestStudioByThread.values()) {
      items.push({
        id: `c-msg-${cm.id}`,
        urgency: "today",
        source: "portal",
        category: "message",
        icon: "comments",
        color: "#9c27b0",
        eyebrow: "Mensaje de Schwarck",
        title: cm.body,
        at: cm.created_at,
        badgeLabel: "Abrir",
        badgeTone: "accent",
        target: { kind: "portal-chat", clientId: cid, target: cm.target, targetId: cm.target_id },
      });
    }

    // Anuncios y avances recientes
    if (can("timeline.view")) {
      const recentPosts = data.posts
        .filter((p) => !p.notify_at || Date.parse(p.notify_at) <= now)
        .slice(0, 6);
      for (const p of recentPosts) {
        const isNew = Date.parse(p.occurred_at) > lastSeenMs;
        if (!isNew && items.length >= 6) continue;
        items.push({
          id: `c-post-${p.id}`,
          urgency: "recent",
          source: "portal",
          category: "post",
          icon: "megaphone",
          color: "#387aff",
          eyebrow: isNew ? "Novedad" : "Reciente en cronología",
          title: p.title,
          body: p.body,
          at: p.occurred_at,
          badgeLabel: isNew ? "Nuevo" : undefined,
          badgeTone: isNew ? "blue" : undefined,
          target: { kind: "portal-hilo", clientId: cid, target: "post", id: p.id, title: p.title },
        });
      }
    }
  }

  return items
    .filter((item) => !dismissedIds?.has(item.id))
    .sort((a, b) => {
      const u = URGENCY_RANK[a.urgency] - URGENCY_RANK[b.urgency];
      if (u !== 0) return u;
      return b.at.localeCompare(a.at);
    });
}
