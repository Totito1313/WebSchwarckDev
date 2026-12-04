// Administración de portales, usuarios, 22 permisos y conector Claude MCP desde el móvil.
// Habla directamente con Supabase (portal_clients, portal_members) y el Edge Function `portal`
// con el JWT del estudio, igual que src/ui/negocio/screens/PortalAdmin.jsx en la web.

import { clearBridgeCache } from "./negocio-bridge";
import { NEGOCIO_ORIGIN } from "./negocio-config";
import { ALL_PERM_KEYS, SECTION_PERM, permDefault } from "./portal-perms";
import type { PortalPermKey } from "./portal-perms";
import { FUNCTION_URL, SUPABASE_KEY, friendlyError, supabase } from "./supabase";
import type { PortalClient, PortalMember } from "./types";

export const PORTAL_COLORS = [
  "#00b8d4",
  "#387aff",
  "#5b4cff",
  "#7c4dff",
  "#e1306c",
  "#ff5a36",
  "#c26a3d",
  "#ff9800",
  "#f5b800",
  "#34c759",
  "#14b8a6",
  "#111111",
] as const;

export const PORTAL_APP_ORIGIN_URL = `${NEGOCIO_ORIGIN}/cliente-nuevo/`;

export const PORTAL_ROLES: { id: "owner" | "member" | "viewer"; label: string; description: string }[] = [
  { id: "owner", label: "Dueño", description: "Ve y hace todo, y edita datos de su negocio" },
  { id: "member", label: "Equipo", description: "Ve, aprueba, comenta y envía" },
  { id: "viewer", label: "Solo lectura", description: "Solo mira: no aprueba, no comenta ni envía" },
];

export const PERM_GROUPS: {
  id: string;
  title: string;
  items: { key: PortalPermKey; label: string; description: string }[];
}[] = [
  {
    id: "view",
    title: "Ve",
    items: [
      { key: "timeline.view", label: "Cronología", description: "Todo lo que pasa, día a día" },
      { key: "report.view", label: "Reporte diario", description: "Lo que el estudio hace cada día" },
      { key: "content.view", label: "Calendario de contenido", description: "Publicaciones y su estado" },
      { key: "metrics.view", label: "Rendimiento", description: "Alcance, seguidores, ventas…" },
      { key: "leads.view", label: "Leads", description: "Clientes potenciales y su embudo" },
      { key: "resources.view", label: "Recursos", description: "Guías, archivos y enlaces" },
      { key: "tasks.view", label: "Peticiones", description: "Lo que el estudio le pide" },
      { key: "project.view", label: "Proyecto", description: "Etapas, avance y próximas entregas" },
      { key: "docs.view", label: "Facturas y documentos", description: "Por pagar o por firmar" },
    ],
  },
  {
    id: "content",
    title: "Contenido",
    items: [
      { key: "content.approve", label: "Aprobar o pedir cambios", description: "En piezas listas para revisar" },
      { key: "content.reject", label: "Rechazar publicaciones", description: "Hasta que se programan" },
      { key: "content.propose", label: "Proponer publicaciones", description: "Entran como «Idea del cliente»" },
    ],
  },
  {
    id: "create",
    title: "Crea y envía",
    items: [
      { key: "posts.create", label: "Publicar anuncios", description: "En el tablón del portal" },
      { key: "tasks.submit", label: "Entregar peticiones", description: "Marcar enviadas y adjuntar" },
      { key: "resources.upload", label: "Subir recursos", description: "Archivos y enlaces a Recursos" },
      { key: "leads.add", label: "Añadir leads", description: "Registrar clientes potenciales" },
      { key: "leads.edit", label: "Mover leads", description: "Cambiar etapa y datos" },
      { key: "send", label: "Enviar mensajes y archivos", description: "Botón «Enviar»" },
      { key: "comment", label: "Comentar", description: "En piezas, peticiones, anuncios y chat" },
      { key: "meetings.request", label: "Pedir reuniones", description: "Proponer día y hora" },
      { key: "rating.send", label: "Valorar el mes", description: "Nota del 1 al 5 cada mes" },
    ],
  },
  {
    id: "business",
    title: "Su negocio",
    items: [
      { key: "business.edit", label: "Editar datos del negocio", description: "Sector, web, redes, horario…" },
    ],
  },
];

export const ADMIN_PRESETS: {
  id: "ver" | "base" | "colabora" | "todo";
  label: string;
  description: string;
  build: () => Record<string, boolean>;
}[] = [
  {
    id: "ver",
    label: "Solo ver",
    description: "Ve todo; no aprueba ni envía",
    build: () => Object.fromEntries(ALL_PERM_KEYS.map((k) => [k, k.endsWith(".view")])),
  },
  {
    id: "base",
    label: "Estándar",
    description: "Ve, aprueba contenido y entrega",
    build: () => ({}),
  },
  {
    id: "colabora",
    label: "Colaborar",
    description: "Además propone, sube y lleva leads",
    build: () =>
      Object.fromEntries(
        ALL_PERM_KEYS.map((k) => [
          k,
          permDefault(k) ||
            ["content.propose", "posts.create", "resources.upload", "leads.add", "leads.edit"].includes(k),
        ]),
      ),
  },
  {
    id: "todo",
    label: "Todo",
    description: "Los 22 permisos encendidos",
    build: () => Object.fromEntries(ALL_PERM_KEYS.map((k) => [k, true])),
  },
];

export function hiddenToPerms(hidden?: string[] | null): Record<string, boolean> {
  if (!hidden?.length) return {};
  const out: Record<string, boolean> = {};
  for (const [sec, key] of Object.entries(SECTION_PERM)) {
    if (hidden.includes(sec)) out[key] = false;
  }
  return out;
}

export function changedPermsCount(p: Pick<PortalClient, "perms" | "hidden">): number {
  const merged = { ...hiddenToPerms(p.hidden), ...(p.perms || {}) };
  return Object.entries(merged).filter(([k, v]) => v !== permDefault(k as PortalPermKey)).length;
}

export interface AdminAuthUser {
  id: string;
  email: string;
  name?: string | null;
  studio: boolean;
  last_sign_in_at?: string | null;
  created_at?: string | null;
}

export interface McpStatus {
  created_at?: string | null;
  last_used_at?: string | null;
}

export interface AdminSnapshot {
  clients: PortalClient[];
  members: PortalMember[];
  users: AdminAuthUser[];
}

async function callPortalFn<T>(action: string, body: Record<string, unknown> = {}): Promise<T> {
  const { data: ses } = await supabase.auth.getSession();
  const token = ses.session?.access_token;
  if (!token) throw new Error("Inicia sesión con tu cuenta del estudio.");
  const res = await fetch(FUNCTION_URL, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      apikey: SUPABASE_KEY,
      authorization: `Bearer ${token}`,
    },
    body: JSON.stringify({ action, ...body }),
  });
  const json = (await res.json().catch(() => ({}))) as T & { error?: string };
  if (!res.ok) throw new Error(json.error || `Error ${res.status}`);
  return json;
}

export async function fetchAdminSnapshot(): Promise<AdminSnapshot> {
  const [clientsRes, membersRes, usersRes] = await Promise.all([
    supabase.from("portal_clients").select("*").order("archived").order("name"),
    supabase.from("portal_members").select("*").order("created_at"),
    callPortalFn<{ users: AdminAuthUser[] }>("users"),
  ]);
  if (clientsRes.error) throw new Error(friendlyError(clientsRes.error.message));
  if (membersRes.error) throw new Error(friendlyError(membersRes.error.message));
  return {
    clients: (clientsRes.data ?? []) as PortalClient[],
    members: (membersRes.data ?? []) as PortalMember[],
    users: usersRes.users ?? [],
  };
}

export async function createAdminPortal(params: {
  name: string;
  accent?: string;
  welcome?: string;
  industry?: string;
  crm_customer_id?: string | null;
  perms?: Record<string, boolean>;
}): Promise<PortalClient> {
  const { data, error } = await supabase
    .from("portal_clients")
    .insert({
      name: params.name.trim().slice(0, 120),
      accent: /^#[0-9a-f]{6}$/i.test(params.accent || "") ? params.accent : PORTAL_COLORS[0],
      welcome: params.welcome?.trim() || null,
      industry: params.industry?.trim() || null,
      crm_customer_id: params.crm_customer_id || null,
      perms: params.perms ?? {},
    })
    .select("*")
    .single();
  if (error || !data) throw new Error(friendlyError(error?.message || "No se pudo crear el portal."));
  clearBridgeCache();
  return data as PortalClient;
}

export async function updateAdminPortal(
  id: string,
  patch: Partial<{
    name: string;
    accent: string;
    welcome: string | null;
    industry: string | null;
    crm_customer_id: string | null;
    archived: boolean;
    perms: Record<string, boolean>;
    hidden: string[];
  }>,
): Promise<PortalClient> {
  const { data, error } = await supabase
    .from("portal_clients")
    .update(patch)
    .eq("id", id)
    .select("*")
    .single();
  if (error || !data) throw new Error(friendlyError(error?.message || "No se pudo actualizar el portal."));
  clearBridgeCache();
  return data as PortalClient;
}

export async function deleteAdminPortal(id: string): Promise<void> {
  const { error } = await supabase.from("portal_clients").delete().eq("id", id);
  if (error) throw new Error(friendlyError(error.message));
  clearBridgeCache();
}

export async function invitePortalMember(params: {
  client_id: string;
  email: string;
  name?: string;
  role?: "owner" | "member" | "viewer";
}): Promise<{ member: PortalMember; password: string | null; existed: boolean }> {
  return callPortalFn("invite", {
    client_id: params.client_id,
    email: params.email.trim().toLowerCase(),
    name: params.name?.trim() || "",
    role: params.role || "owner",
  });
}

export async function createAdminUser(params: {
  email: string;
  name?: string;
  studio?: boolean;
  password?: string;
  portals?: { client_id: string; role: "owner" | "member" | "viewer"; perms?: Record<string, boolean> }[];
}): Promise<{ user: AdminAuthUser; members: PortalMember[]; password: string | null }> {
  return callPortalFn("create_user", {
    email: params.email.trim().toLowerCase(),
    name: params.name?.trim() || "",
    studio: Boolean(params.studio),
    ...(params.password ? { password: params.password } : {}),
    portals: params.portals ?? [],
  });
}

export async function updatePortalMember(
  clientId: string,
  userId: string,
  patch: { role?: "owner" | "member" | "viewer"; perms?: Record<string, boolean> },
): Promise<void> {
  const { error } = await supabase
    .from("portal_members")
    .update({ ...patch, hidden: [] })
    .eq("client_id", clientId)
    .eq("user_id", userId);
  if (error) throw new Error(friendlyError(error.message));
}

export async function removePortalMember(clientId: string, userId: string): Promise<void> {
  const { error } = await supabase
    .from("portal_members")
    .delete()
    .eq("client_id", clientId)
    .eq("user_id", userId);
  if (error) throw new Error(friendlyError(error.message));
}

export async function resetAdminUserPassword(userId: string): Promise<string> {
  const res = await callPortalFn<{ password: string }>("password", { user_id: userId });
  return res.password;
}

export async function generatePortalMagicLink(email: string): Promise<string> {
  const res = await callPortalFn<{ link: string }>("link", {
    email: email.trim().toLowerCase(),
    redirect_to: PORTAL_APP_ORIGIN_URL,
  });
  return res.link;
}

export async function setAdminUserStudio(userId: string, studio: boolean): Promise<void> {
  await callPortalFn("set_studio", { user_id: userId, studio });
}

export async function deleteAdminUser(userId: string): Promise<void> {
  await callPortalFn("delete_user", { user_id: userId });
}

export async function getPortalMcpStatus(clientId: string): Promise<McpStatus | null> {
  const res = await callPortalFn<{ status: McpStatus | null }>("mcp_status", { client_id: clientId });
  return res.status ?? null;
}

export async function issuePortalMcpKey(clientId: string): Promise<string> {
  const res = await callPortalFn<{ url: string }>("mcp_key", { client_id: clientId });
  return res.url;
}

export async function revokePortalMcpKey(clientId: string): Promise<void> {
  await callPortalFn("mcp_revoke", { client_id: clientId });
}

export function buildCredentialsMessage(params: {
  name?: string | null;
  email: string;
  password: string;
  portalName?: string | null;
}): string {
  const first = (params.name || "").trim().split(/\s+/)[0] || "";
  return [
    `Hola${first ? ` ${first}` : ""}: ya tienes tu acceso${params.portalName ? ` al proyecto ${params.portalName}` : ""} con Schwarck.`,
    "",
    PORTAL_APP_ORIGIN_URL,
    `Correo: ${params.email}`,
    `Contraseña: ${params.password}`,
    "",
    "Ábrelo en el teléfono, toca «Instalar» y activa las notificaciones.",
  ].join("\n");
}
