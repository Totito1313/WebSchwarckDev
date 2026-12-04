// Negocio ↔ Portal de clientes en móvil (port de src/negocio-puente.js).
//
// Sincroniza en segundo plano (o bajo demanda) cuando el estudio está en modo vivo:
//   · Documentos (portal_documents): pagos, aperturas, firmas/rechazos (`data.pub`), importes.
//   · Proyectos (portal_projects): etapas, tareas, horas del mes/totales y próximas entregas.
//   · Hitos automáticos (portal_posts): cada etapa completada entra una sola vez (`negocio:stage:<id>`).
//   · Datos del cliente (portal_clients ⇄ customers): rellena correo/teléfono/dirección/web que falten.
//   · Reporte de hoy (portal_work): envía tareas completadas y horas registradas hoy, sin duplicar.

import { todayIso } from "./format";
import { nowIso } from "./negocio-calc";
import { portalDocRow } from "./negocio-send";
import type { NgCustomer, NgData, NgDoc, NgProject } from "./negocio-types";
import { supabase } from "./supabase";

export interface BridgePortal {
  id: string;
  name: string;
  crm_customer_id: string | null;
  archived: boolean;
  email: string | null;
  phone: string | null;
  address: string | null;
  website: string | null;
}

export interface BridgeDocRecord {
  id: string;
  client_id: string;
  status: string;
  updated_at: string | null;
}

export interface WorkReportItem {
  source: string;
  title: string;
  minutes?: number | null;
  category?: string | null;
}

export interface BridgeSyncResult {
  projects: number;
  milestones: number;
  docs: number;
  toPortal: number;
  toNegocio: number;
  error?: string;
}

let portalsCache: BridgePortal[] | null = null;
let portalsAt = 0;

export function clearBridgeCache(): void {
  portalsCache = null;
  portalsAt = 0;
}

async function hasStudioAdminSession(): Promise<boolean> {
  try {
    const { data } = await supabase.auth.getSession();
    return data.session?.user?.app_metadata?.role === "admin";
  } catch {
    return false;
  }
}

export async function linkedPortals(fresh = false): Promise<BridgePortal[]> {
  if (!fresh && portalsCache && Date.now() - portalsAt < 60_000) return portalsCache;
  const { data, error } = await supabase
    .from("portal_clients")
    .select("id,name,crm_customer_id,archived,email,phone,address,website")
    .eq("archived", false);
  if (error) throw new Error(error.message || "No se pudieron cargar los portales.");
  portalsCache = (data || []) as BridgePortal[];
  portalsAt = Date.now();
  return portalsCache;
}

export function portalForCustomer(
  portals: BridgePortal[],
  customerId?: string | null
): BridgePortal | null {
  if (!customerId) return null;
  return portals.find((p) => p.crm_customer_id === customerId) || null;
}

// ── Documentos ──

export async function docInPortal(docId: string): Promise<BridgeDocRecord | null> {
  if (!docId) return null;
  const { data, error } = await supabase
    .from("portal_documents")
    .select("id,client_id,status,updated_at")
    .eq("crm_doc_id", docId)
    .limit(1);
  if (error) throw new Error(error.message || "No se pudo consultar el portal.");
  return ((data || [])[0] as BridgeDocRecord | undefined) || null;
}

export async function unpublishDocFromPortal(docId: string): Promise<void> {
  const { error } = await supabase.from("portal_documents").delete().eq("crm_doc_id", docId);
  if (error) throw new Error(error.message || "No se pudo quitar el documento del portal.");
}

const SAME_DOC_KEYS = [
  "number",
  "title",
  "issue_date",
  "due_date",
  "currency",
  "total",
  "paid",
  "status",
  "url",
  "locked",
] as const;

export async function syncDocsToPortal(data: NgData): Promise<number> {
  const { data: rows, error } = await supabase.from("portal_documents").select("*");
  if (error) throw new Error(error.message || "No se pudieron sincronizar documentos.");
  let changed = 0;
  for (const row of (rows || []) as Record<string, unknown>[]) {
    const crmId = String(row.crm_doc_id || "");
    const doc = data.docs.find((d) => d.id === crmId);
    if (!doc) continue;
    const next = portalDocRow(doc, String(row.client_id), data.pub?.[doc.id]);
    const same = (k: (typeof SAME_DOC_KEYS)[number]): boolean =>
      k === "total" || k === "paid"
        ? Number(next[k]) === Number(row[k])
        : String(next[k] ?? "") === String(row[k] ?? "");
    if (SAME_DOC_KEYS.every(same)) continue;
    const patch = Object.fromEntries(SAME_DOC_KEYS.map((k) => [k, next[k]]));
    const { error: upErr } = await supabase
      .from("portal_documents")
      .update(patch)
      .eq("id", String(row.id));
    if (upErr) throw new Error(upErr.message || "Error actualizando documento en el portal.");
    changed++;
  }
  return changed;
}

// ── Proyectos y etapas ──

const monthOf = (iso?: string | null): string => String(iso || "").slice(0, 7);
const sumMinutes = (list: { minutes?: number }[]): number =>
  list.reduce((s, e) => s + (Number(e.minutes) || 0), 0);

function buildProjectRow(p: NgProject, data: NgData, clientId: string): Record<string, unknown> {
  const tasks = data.tasks.filter((t) => t.projectId === p.id);
  const time = data.time.filter((e) => e.projectId === p.id && !e.running);
  const month = monthOf(todayIso());
  const upcoming = tasks
    .filter((t) => t.status !== "done" && t.dueDate)
    .sort((a, b) => String(a.dueDate || "").localeCompare(String(b.dueDate || "")))
    .slice(0, 5)
    .map((t) => ({
      title: String(t.title || "").slice(0, 200),
      due: t.dueDate || null,
      status: t.status,
    }));
  const validStatuses = new Set(["pending", "active", "paused", "completed"]);
  return {
    client_id: clientId,
    crm_project_id: p.id,
    name: String(p.name || "Proyecto").slice(0, 200),
    code: p.code || null,
    status: validStatuses.has(String(p.status)) ? p.status : "active",
    stages: (p.stages || []).map((s) => ({
      name: s.name,
      done: Boolean(s.done),
      done_at: s.doneAt || null,
    })),
    tasks_done: tasks.filter((t) => t.status === "done").length,
    tasks_total: tasks.length,
    minutes_month: sumMinutes(time.filter((e) => monthOf(e.date) === month)),
    minutes_total: sumMinutes(time),
    start_date: p.startDate || null,
    due_date: p.dueDate || null,
    upcoming,
    description: String(p.description || "").slice(0, 2000) || null,
  };
}

const PROJECT_COMPARE_KEYS = [
  "name",
  "code",
  "status",
  "stages",
  "tasks_done",
  "tasks_total",
  "minutes_month",
  "minutes_total",
  "start_date",
  "due_date",
  "upcoming",
  "description",
] as const;

export async function syncProjectsToPortal(
  data: NgData
): Promise<{ projects: number; milestones: number }> {
  const portals = await linkedPortals();
  const linked = portals.filter((p) => p.crm_customer_id);
  if (!linked.length) return { projects: 0, milestones: 0 };
  const ids = linked.map((p) => p.id);
  const [projRes, postRes] = await Promise.all([
    supabase.from("portal_projects").select("*").in("client_id", ids),
    supabase
      .from("portal_posts")
      .select("client_id,source")
      .in("client_id", ids)
      .like("source", "negocio:stage:%"),
  ]);
  if (projRes.error) throw new Error(projRes.error.message);
  if (postRes.error) throw new Error(postRes.error.message);
  const rows = (projRes.data || []) as Record<string, unknown>[];
  const seen = new Set(
    ((postRes.data || []) as { client_id: string; source: string }[]).map(
      (x) => `${x.client_id}|${x.source}`
    )
  );
  let projects = 0;
  let milestones = 0;
  const twoDaysAgo = Date.now() - 2 * 86_400_000;

  for (const portal of linked) {
    for (const p of data.projects.filter((x) => x.customerId === portal.crm_customer_id)) {
      const next = buildProjectRow(p, data, portal.id);
      const before = rows.find(
        (r) => r.client_id === portal.id && r.crm_project_id === p.id
      );
      const changed =
        !before ||
        !PROJECT_COMPARE_KEYS.every(
          (k) => JSON.stringify(next[k] ?? null) === JSON.stringify(before[k] ?? null)
        );
      if (changed) {
        const { error: upErr } = await supabase
          .from("portal_projects")
          .upsert(next, { onConflict: "client_id,crm_project_id" });
        if (upErr) throw new Error(upErr.message);
        projects++;
      }

      const stages = p.stages || [];
      const fresh = stages.filter(
        (x) => x.done && x.id && !seen.has(`${portal.id}|negocio:stage:${x.id}`)
      );
      const newest = fresh.reduce<(typeof fresh)[number] | null>(
        (top, x) => (!top || (x.doneAt || "") >= (top.doneAt || "") ? x : top),
        null
      );
      for (const s of fresh) {
        const source = `negocio:stage:${s.id}`;
        const at = s.doneAt || nowIso();
        const isLast = s === stages[stages.length - 1];
        const { error: insErr } = await supabase.from("portal_posts").insert({
          client_id: portal.id,
          kind: isLast ? "delivery" : "milestone",
          title: (isLast ? `Proyecto entregado: ${p.name}` : `Etapa completada: ${s.name}`).slice(
            0,
            200
          ),
          body: isLast ? null : p.name,
          occurred_at: at,
          source,
          notify: s === newest && new Date(at).getTime() > twoDaysAgo,
        });
        if (!insErr) milestones++;
        seen.add(`${portal.id}|${source}`);
      }
    }
  }
  return { projects, milestones };
}

// ── Datos del cliente (bidireccional sin pisar conflictos) ──

const CUSTOMER_FIELDS = ["email", "phone", "address", "website"] as const;
const FIELD_MAX: Record<(typeof CUSTOMER_FIELDS)[number], number> = {
  email: 200,
  phone: 40,
  address: 300,
  website: 300,
};

export async function syncCustomersBidirectional(
  data: NgData,
  putCustomer?: (c: NgCustomer) => void
): Promise<{ toPortal: number; toNegocio: number }> {
  const portals = await linkedPortals(true);
  let toPortal = 0;
  let toNegocio = 0;
  for (const portal of portals.filter((p) => p.crm_customer_id)) {
    const customer = data.customers.find((c) => c.id === portal.crm_customer_id);
    if (!customer) continue;
    const patch: Record<string, string> = {};
    const customerPatch: Partial<NgCustomer> = {};
    let touched = false;
    for (const f of CUSTOMER_FIELDS) {
      const a = String(customer[f] || "").trim();
      const b = String(portal[f] || "").trim();
      if (a && !b) {
        patch[f] = a.slice(0, FIELD_MAX[f]);
      } else if (b && !a && putCustomer) {
        customerPatch[f] = b;
        touched = true;
      }
    }
    if (Object.keys(patch).length) {
      const { error } = await supabase.from("portal_clients").update(patch).eq("id", portal.id);
      if (error) throw new Error(error.message);
      Object.assign(portal, patch);
      toPortal++;
    }
    if (touched && putCustomer) {
      putCustomer({ ...customer, ...customerPatch });
      toNegocio++;
    }
  }
  return { toPortal, toNegocio };
}

// ── Reporte diario (portal_work) ──

/** Reúne las tareas terminadas hoy y las horas registradas hoy para los proyectos de un cliente. */
export function collectTodayWorkForCustomer(
  data: NgData,
  customerId: string,
  projectId?: string
): WorkReportItem[] {
  const today = todayIso();
  const projectIds = new Set(
    data.projects
      .filter((p) => p.customerId === customerId && (!projectId || p.id === projectId))
      .map((p) => p.id)
  );
  if (!projectIds.size) return [];
  const projectName = (pid?: string) =>
    data.projects.find((p) => p.id === pid)?.name || "Proyecto";
  const items: WorkReportItem[] = [];

  for (const t of data.tasks) {
    if (!t.projectId || !projectIds.has(t.projectId)) continue;
    if (t.status !== "done") continue;
    const doneDay = String(t.doneAt || t.updatedAt || "").slice(0, 10);
    if (doneDay !== today) continue;
    items.push({
      source: `negocio:task:${t.id}`,
      title: String(t.title || "Tarea completada").slice(0, 200),
      minutes: null,
      category: projectName(t.projectId).slice(0, 60),
    });
  }

  for (const e of data.time) {
    if (e.running || !e.projectId || !projectIds.has(e.projectId)) continue;
    if (String(e.date || "").slice(0, 10) !== today) continue;
    const mins = Math.round(Number(e.minutes) || 0);
    if (mins <= 0) continue;
    const taskTitle = e.taskId ? data.tasks.find((t) => t.id === e.taskId)?.title : "";
    const title = String(e.note || taskTitle || `Trabajo en ${projectName(e.projectId)}`).slice(
      0,
      200
    );
    items.push({
      source: `negocio:time:${e.id}`,
      title,
      minutes: Math.min(1440, mins),
      category: projectName(e.projectId).slice(0, 60),
    });
  }

  return items;
}

/** Publica en el reporte de hoy de su portal lo que todavía no se haya enviado. */
export async function sendWorkToPortal(
  customerId: string,
  items: WorkReportItem[]
): Promise<{ portal: BridgePortal; sent: number }> {
  const portals = await linkedPortals();
  const portal = portalForCustomer(portals, customerId);
  if (!portal) throw new Error("Este cliente no tiene portal enlazado.");
  if (!items.length) return { portal, sent: 0 };
  const sources = items.map((it) => it.source).filter(Boolean);
  const { data: existing, error: selErr } = await supabase
    .from("portal_work")
    .select("source")
    .eq("client_id", portal.id)
    .in("source", sources);
  if (selErr) throw new Error(selErr.message);
  const have = new Set(((existing || []) as { source: string }[]).map((r) => r.source));
  const fresh = items.filter((it) => !have.has(it.source));
  if (!fresh.length) return { portal, sent: 0 };
  const day = todayIso();
  const now = nowIso();
  const { error: insErr } = await supabase.from("portal_work").insert(
    fresh.map((it) => ({
      client_id: portal.id,
      title: String(it.title).slice(0, 200),
      status: "done",
      day,
      minutes: it.minutes ? Math.min(1440, Math.round(it.minutes)) : null,
      category: it.category || null,
      source: it.source,
      done_at: now,
    }))
  );
  if (insErr) throw new Error(insErr.message);
  return { portal, sent: fresh.length };
}

// ── Orquestador con protección contra concurrencia ──

let bridgeRunning = false;

export async function syncBridgeNow(
  data: NgData,
  opts?: { customers?: boolean; putCustomer?: (c: NgCustomer) => void }
): Promise<BridgeSyncResult | null> {
  if (bridgeRunning) return null;
  bridgeRunning = true;
  try {
    if (!(await hasStudioAdminSession())) return null;
    const errors: string[] = [];
    const [projRes, docsRes, custRes] = await Promise.all([
      syncProjectsToPortal(data).catch((e: unknown) => {
        errors.push(e instanceof Error ? e.message : String(e));
        return { projects: 0, milestones: 0 };
      }),
      syncDocsToPortal(data).catch((e: unknown) => {
        errors.push(e instanceof Error ? e.message : String(e));
        return 0;
      }),
      opts?.customers
        ? syncCustomersBidirectional(data, opts.putCustomer).catch((e: unknown) => {
            errors.push(e instanceof Error ? e.message : String(e));
            return { toPortal: 0, toNegocio: 0 };
          })
        : Promise.resolve({ toPortal: 0, toNegocio: 0 }),
    ]);
    return {
      projects: projRes.projects,
      milestones: projRes.milestones,
      docs: docsRes,
      toPortal: custRes.toPortal,
      toNegocio: custRes.toNegocio,
      ...(errors.length ? { error: errors[0] } : null),
    };
  } finally {
    bridgeRunning = false;
  }
}

export function describeDocPortalSync(doc: NgDoc, data: NgData): {
  status: string;
  hasLink: boolean;
} {
  const row = portalDocRow(doc, "", data.pub?.[doc.id]);
  return {
    status: String(row.status || "open"),
    hasLink: Boolean(doc.share?.token),
  };
}
