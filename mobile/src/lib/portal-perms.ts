// Motor de permisos (22 claves), visibilidad de borradores y ventana de valoración.
// Espejo exacto de src/portal/brand.js y private.perm() en Supabase.

import type {
  PortalClient,
  PortalContent,
  PortalDataset,
  PortalMember,
  PortalWork,
} from "./types";

export type PortalPermKey =
  | "timeline.view"
  | "report.view"
  | "content.view"
  | "metrics.view"
  | "leads.view"
  | "resources.view"
  | "tasks.view"
  | "project.view"
  | "docs.view"
  | "content.approve"
  | "content.reject"
  | "content.propose"
  | "posts.create"
  | "tasks.submit"
  | "resources.upload"
  | "leads.add"
  | "leads.edit"
  | "send"
  | "comment"
  | "meetings.request"
  | "rating.send"
  | "business.edit";

export const ALL_PERM_KEYS: PortalPermKey[] = [
  "timeline.view",
  "report.view",
  "content.view",
  "metrics.view",
  "leads.view",
  "resources.view",
  "tasks.view",
  "project.view",
  "docs.view",
  "content.approve",
  "content.reject",
  "content.propose",
  "posts.create",
  "tasks.submit",
  "resources.upload",
  "leads.add",
  "leads.edit",
  "send",
  "comment",
  "meetings.request",
  "rating.send",
  "business.edit",
];

export const SECTION_PERM: Record<string, PortalPermKey> = {
  cronologia: "timeline.view",
  reporte: "report.view",
  calendario: "content.view",
  rendimiento: "metrics.view",
  leads: "leads.view",
  recursos: "resources.view",
  peticiones: "tasks.view",
  enviar: "send",
};

const PERM_SECTION: Partial<Record<PortalPermKey, string>> = {
  "timeline.view": "cronologia",
  "report.view": "reporte",
  "content.view": "calendario",
  "metrics.view": "rendimiento",
  "leads.view": "leads",
  "resources.view": "recursos",
  "tasks.view": "peticiones",
  send: "enviar",
};

const DEFAULT_ALLOWED = new Set<PortalPermKey>([
  "content.approve",
  "content.reject",
  "comment",
  "tasks.submit",
  "send",
  "business.edit",
  "meetings.request",
  "rating.send",
]);

export function roleAllows(role: string | null | undefined, perm: PortalPermKey): boolean {
  const r = role || "member";
  if (r === "owner") return true;
  if (r === "member") return perm !== "business.edit";
  return perm.endsWith(".view");
}

export function permDefault(perm: PortalPermKey): boolean {
  return perm.endsWith(".view") || DEFAULT_ALLOWED.has(perm);
}

/**
 * Comprueba si el usuario actual puede ejecutar una acción o ver una sección.
 * Estudio (`studio === true`) siempre tiene acceso completo.
 */
export function memberCan(
  member: PortalMember | null | undefined,
  portal: PortalClient | null | undefined,
  perm: PortalPermKey,
  studio = false,
): boolean {
  if (studio || member?.studio) return true;
  if (!member || !portal) return false;
  const section = PERM_SECTION[perm];
  if (section) {
    if (portal.hidden?.includes(section) || member.hidden?.includes(section)) return false;
  }
  if (member.perms && perm in member.perms) {
    return member.perms[perm] === true;
  }
  const portalAllows = portal.perms && perm in portal.perms ? portal.perms[perm] === true : permDefault(perm);
  return roleAllows(member.role, perm) && portalAllows;
}

/** Comprueba si una sección clásica del portal es visible para la persona actual. */
export function isSectionVisible(
  member: PortalMember | null | undefined,
  portal: PortalClient | null | undefined,
  section: string,
  studio = false,
): boolean {
  if (studio || member?.studio) return true;
  const perm = SECTION_PERM[section];
  if (perm) return memberCan(member, portal, perm, false);
  if (portal?.hidden?.includes(section) || member?.hidden?.includes(section)) return false;
  return true;
}

/** Los borradores de Claude sin revisar (`origin='claude'`, `status='idea'`) solo los ve el estudio. */
export function isVisibleContent(item: Pick<PortalContent, "origin" | "status">, studio: boolean): boolean {
  if (studio) return true;
  return !(item.origin === "claude" && item.status === "idea");
}

/** El trabajo interno planificado (`status='planned'`) solo lo ve el estudio. */
export function isVisibleWork(item: Pick<PortalWork, "status">, studio: boolean): boolean {
  if (studio) return true;
  return item.status !== "planned";
}

/** Limpia borradores internos cuando la sesión es de cliente. */
export function sanitizeDatasetForRole(dataset: PortalDataset, studio: boolean): PortalDataset {
  if (studio) return dataset;
  return {
    ...dataset,
    content: dataset.content.filter((c) => isVisibleContent(c, false)),
    work: dataset.work.filter((w) => isVisibleWork(w, false)),
  };
}

function monthStartIso(year: number, monthIndex0: number): string {
  const d = new Date(year, monthIndex0, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-01`;
}

/**
 * Mes objetivo para la valoración mensual (espejo exacto de src/ui/portal/screens/Valoracion.jsx):
 * - Del día 20 en adelante: mes en curso.
 * - Del día 1 al 7: mes anterior recién cerrado.
 * - Del día 8 al 19: fuera de ventana (null).
 */
export function activeRatingMonth(today = new Date()): string | null {
  const day = today.getDate();
  if (day >= 20) return monthStartIso(today.getFullYear(), today.getMonth());
  if (day <= 7) return monthStartIso(today.getFullYear(), today.getMonth() - 1);
  return null;
}

/** Mes al que se guarda una valoración (en ventana activa usa ese mes; fuera de ventana usa el mes actual). */
export function targetRatingMonth(today = new Date()): string {
  return activeRatingMonth(today) ?? monthStartIso(today.getFullYear(), today.getMonth());
}
