// Onboarding 1-clic (F1): «Lead Ganado → Cliente + Portal + Proyecto + Propuesta + Invitación».
//
// Orquesta en un solo paso todo lo que ocurre al cerrar un cliente:
//   1. Crea o vincula el cliente en Negocio (`customers`).
//   2. Crea (o reutiliza) su portal en Supabase (`portal_clients`, vinculado a `crm_customer_id`).
//   3. Opcionalmente crea el proyecto inicial (`projects`) y lo sincroniza a `portal_projects`.
//   4. Opcionalmente prepara una propuesta borrador con su interés e importe.
//   5. Invita al contacto como dueño (`owner`) en `portal_members`, genera contraseña y enlace mágico,
//      y deja un primer mensaje de bienvenida en el chat directo (`portal_comments`).

import { todayIso } from "./format";
import { clearBridgeCache, linkedPortals, portalForCustomer } from "./negocio-bridge";
import {
  DEFAULT_STAGES,
  codeFrom,
  newDocFor,
  ngUid,
  takenCodes,
} from "./negocio-calc";
import { NEGOCIO_ORIGIN } from "./negocio-config";
import { applyStage, leadToCustomer, logActivity } from "./negocio-leads";
import { applyProposalTemplate } from "./negocio-proposals";
import type { NgCol, NgCustomer, NgData, NgDoc, NgLead, NgProject } from "./negocio-types";
import { ALL_PERM_KEYS, permDefault } from "./portal-perms";
import { FUNCTION_URL, SUPABASE_KEY, friendlyError, supabase } from "./supabase";

export const ONBOARDING_ACCENTS = [
  "#00b8d4",
  "#387aff",
  "#34c759",
  "#8e5bd6",
  "#ff9800",
  "#e1306c",
  "#16181b",
] as const;

export type OnboardingPresetId = "base" | "colabora" | "ver" | "todo";

export const ONBOARDING_PRESETS: {
  id: OnboardingPresetId;
  label: string;
  description: string;
  build: () => Record<string, boolean>;
}[] = [
  {
    id: "base",
    label: "Estándar",
    description: "Ve avances, aprueba contenido y hace entregas",
    build: () => ({}),
  },
  {
    id: "colabora",
    label: "Colaborar",
    description: "Además propone ideas, publica, sube recursos y lleva leads",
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
    id: "ver",
    label: "Solo ver",
    description: "Consulta avances y documentos sin editar ni subir",
    build: () => Object.fromEntries(ALL_PERM_KEYS.map((k) => [k, k.endsWith(".view")])),
  },
  {
    id: "todo",
    label: "Todo",
    description: "Todos los permisos habilitados",
    build: () => Object.fromEntries(ALL_PERM_KEYS.map((k) => [k, true])),
  },
];

export interface OnboardingInput {
  lead: NgLead;
  data: NgData;
  source: "live" | "demo" | string;
  portalLive: boolean;
  studioName: string;
  /** Crear/vincular portal en Supabase */
  createPortal: boolean;
  portalName: string;
  portalAccent: string;
  portalPreset: OnboardingPresetId;
  welcomeText: string;
  /** Crear proyecto inicial */
  createProject: boolean;
  projectName: string;
  /** Crear propuesta borrador */
  createProposal: boolean;
  proposalTemplate: string;
  /** Invitar contacto al portal y generar enlace mágico */
  inviteClient: boolean;
  contactEmail: string;
  contactName: string;
  /** Dejar primer mensaje en el chat directo del portal */
  sendWelcomeChat: boolean;
  /** Callbacks para persistir en Negocio */
  put: <K extends NgCol>(col: K, item: NgData[K][number]) => void;
  onStep?: (label: string) => void;
}

export interface OnboardingResult {
  lead: NgLead;
  customer: NgCustomer;
  customerCreated: boolean;
  portal: { id: string; name: string; created: boolean } | null;
  project: NgProject | null;
  proposal: NgDoc | null;
  invite: {
    email: string;
    password: string | null;
    existed: boolean;
    magicLink: string | null;
  } | null;
  welcomeMessage: string;
  warnings: string[];
}

const PORTAL_APP_URL = `${NEGOCIO_ORIGIN}/cliente-nuevo/`;

async function callPortalAdmin<T>(action: string, body: Record<string, unknown>): Promise<T> {
  const { data: ses } = await supabase.auth.getSession();
  const token = ses.session?.access_token;
  if (!token) throw new Error("Inicia sesión con tu cuenta del estudio en el portal.");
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

export function buildOnboardingShareMessage(params: {
  contactName?: string;
  portalName?: string;
  studioName?: string;
  email?: string;
  password?: string | null;
  existed?: boolean;
  magicLink?: string | null;
}): string {
  const first = (params.contactName || "").trim().split(/\s+/)[0] || "";
  const studio = params.studioName?.trim() || "Schwarck";
  const lines: string[] = [
    `Hola${first ? ` ${first}` : ""}: ¡bienvenido/a! Ya tienes listo tu portal${params.portalName ? ` de ${params.portalName}` : ""} con ${studio}.`,
    "",
    `Acceso al portal: ${PORTAL_APP_URL}`,
  ];
  if (params.email) {
    lines.push(`Correo: ${params.email}`);
    if (params.password) {
      lines.push(`Contraseña temporal: ${params.password}`);
    } else if (params.existed) {
      lines.push("Usa tu contraseña habitual (ya tenías cuenta activa).");
    }
  }
  if (params.magicLink) {
    lines.push("", `Entrar directo sin contraseña (caduca en 1 hora):`, params.magicLink);
  }
  lines.push(
    "",
    "Ábrelo desde el teléfono, toca «Instalar» y activa las notificaciones para seguir cada avance del proyecto.",
  );
  return lines.join("\n");
}

export async function runLeadOnboarding(input: OnboardingInput): Promise<OnboardingResult> {
  const warnings: string[] = [];
  const today = todayIso();

  // 1. Marcar como Ganado y convertir a Cliente en Negocio
  input.onStep?.("Creando cliente en Negocio…");
  let nextLead = input.lead.stage === "won" ? input.lead : applyStage(input.lead, "won");
  const cleanEmail = input.contactEmail.trim();
  if (cleanEmail && !nextLead.email) {
    nextLead = { ...nextLead, email: cleanEmail };
  }
  const conv = leadToCustomer(input.data, nextLead);
  const customer: NgCustomer = {
    ...conv.customer,
    ...(cleanEmail && !conv.customer.email ? { email: cleanEmail } : null),
  };
  nextLead = conv.lead;
  if (conv.created || cleanEmail !== (conv.customer.email || "")) {
    input.put("customers", customer);
  }

  // 2. Proyecto inicial en Negocio
  let project: NgProject | null = null;
  if (input.createProject) {
    input.onStep?.("Creando proyecto inicial…");
    const pName =
      input.projectName.trim() ||
      input.lead.interest?.trim() ||
      `${customer.company || customer.name} · Proyecto`;
    const brand = input.lead.brandId
      ? input.data.brands.find((b) => b.id === input.lead.brandId)
      : null;
    project = {
      id: ngUid(),
      name: pName,
      code: codeFrom(pName, takenCodes(input.data)),
      customerId: customer.id,
      status: "active",
      currency: input.lead.currency || customer.currency || input.data.settings.currency || "USD",
      budget: Number(input.lead.value) || 0,
      rate: Number(input.data.settings.hourlyRate) || 0,
      startDate: today,
      dueDate: "",
      description: [input.lead.interest?.trim(), brand ? `Marca: ${brand.name}` : ""]
        .filter(Boolean)
        .join("\n"),
      stages: DEFAULT_STAGES.map((name) => ({ id: ngUid(), name, done: false })),
    };
    input.put("projects", project);
    nextLead = logActivity(nextLead, "note", `Proyecto inicial creado: ${project.name}`);
  }

  // 3. Propuesta borrador en Negocio
  let proposal: NgDoc | null = null;
  if (input.createProposal) {
    input.onStep?.("Preparando propuesta borrador…");
    const baseData: NgData = {
      ...input.data,
      customers: conv.created ? [customer, ...input.data.customers] : input.data.customers,
    };
    let doc = newDocFor(baseData, "proposal", customer.id, today);
    const tplId = input.proposalTemplate || "blank";
    doc = applyProposalTemplate(doc, tplId, false);
    const leadVal = Number(input.lead.value) || 0;
    const itemTitle =
      input.lead.interest?.trim() ||
      project?.name ||
      `Propuesta para ${customer.company || customer.name}`;
    doc = {
      ...doc,
      title: input.lead.interest?.trim() || doc.title || itemTitle,
      currency: input.lead.currency || doc.currency,
      leadId: nextLead.id,
      ...(project ? { projectId: project.id } : null),
      items: [
        {
          id: ngUid(),
          name: itemTitle,
          description: input.lead.notes?.trim().slice(0, 240) || "",
          qty: 1,
          price: leadVal,
        },
      ],
    };
    proposal = doc;
    input.put("docs", proposal);
    nextLead = logActivity(nextLead, "note", `Propuesta borrador preparada: ${proposal.title || itemTitle}`);
  }

  // 4. Portal en Supabase (+ proyecto enlazado + invitación + bienvenida)
  let portal: { id: string; name: string; created: boolean } | null = null;
  let inviteRes: OnboardingResult["invite"] = null;

  if (input.createPortal) {
    const pName = input.portalName.trim() || customer.company || customer.name;
    const presetObj =
      ONBOARDING_PRESETS.find((p) => p.id === input.portalPreset) || ONBOARDING_PRESETS[0];
    const welcome =
      input.welcomeText.trim() ||
      `Hola, ${pName}: aquí verás cada avance de tu proyecto, los entregables y todo lo que necesites de nosotros.`;

    if (!input.portalLive || input.source !== "live") {
      // Simulación limpia en modo demo
      portal = { id: `demo-portal-${ngUid()}`, name: pName, created: true };
      if (input.inviteClient && cleanEmail) {
        inviteRes = {
          email: cleanEmail.toLowerCase(),
          password: `demo-${ngUid().slice(0, 8)}`,
          existed: false,
          magicLink: `${PORTAL_APP_URL}?demo`,
        };
      }
    } else {
      try {
        input.onStep?.("Creando portal del cliente…");
        const existingPortals = await linkedPortals(true).catch(() => []);
        const found = portalForCustomer(existingPortals, customer.id);
        if (found) {
          portal = { id: found.id, name: found.name, created: false };
        } else {
          const { data: createdRow, error: createErr } = await supabase
            .from("portal_clients")
            .insert({
              name: pName.slice(0, 120),
              crm_customer_id: customer.id,
              accent: /^#[0-9a-f]{6}$/i.test(input.portalAccent) ? input.portalAccent : "#00b8d4",
              welcome,
              email: cleanEmail || null,
              phone: customer.phone?.trim() || null,
              website: customer.website?.trim() || null,
              perms: presetObj.build(),
            })
            .select("id,name")
            .single();
          if (createErr || !createdRow) {
            throw new Error(friendlyError(createErr?.message || "No se pudo crear el portal."));
          }
          clearBridgeCache();
          portal = { id: String(createdRow.id), name: String(createdRow.name), created: true };
          nextLead = logActivity(nextLead, "note", `Portal creado en Supabase: ${portal.name}`);
        }

        // 4b. Proyecto inicial directo a portal_projects
        if (project && portal) {
          input.onStep?.("Sincronizando proyecto en el portal…");
          const { error: projErr } = await supabase.from("portal_projects").upsert(
            {
              client_id: portal.id,
              crm_project_id: project.id,
              name: project.name,
              status: project.status,
              start_date: project.startDate || null,
              due_date: project.dueDate || null,
              stages: (project.stages || []).map((s) => ({
                id: s.id,
                name: s.name,
                done: Boolean(s.done),
                done_at: s.doneAt || null,
              })),
              tasks_total: 0,
              tasks_done: 0,
              minutes_total: 0,
              minutes_month: 0,
              next_items: [],
            },
            { onConflict: "crm_project_id" },
          );
          if (projErr) warnings.push(`Proyecto creado en Negocio, pero faltó en portal: ${projErr.message}`);
        }

        // 4c. Invitar al cliente + enlace mágico
        if (input.inviteClient && cleanEmail && portal) {
          if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(cleanEmail)) {
            warnings.push("El correo no parece válido: el portal se creó sin invitación.");
          } else {
            input.onStep?.("Creando acceso e invitación…");
            try {
              const inv = await callPortalAdmin<{
                password: string | null;
                existed: boolean;
              }>("invite", {
                client_id: portal.id,
                email: cleanEmail,
                name: input.contactName.trim() || customer.name,
                role: "owner",
              });
              let magicLink: string | null = null;
              try {
                const lnk = await callPortalAdmin<{ link: string }>("link", {
                  email: cleanEmail,
                  redirect_to: PORTAL_APP_URL,
                });
                magicLink = lnk.link || null;
              } catch {
                // El enlace mágico es un extra: si falla, igual tienen usuario y contraseña.
              }
              inviteRes = {
                email: cleanEmail.toLowerCase(),
                password: inv.password,
                existed: Boolean(inv.existed),
                magicLink,
              };
              nextLead = logActivity(
                nextLead,
                "note",
                `Invitación enviada al portal para ${cleanEmail.toLowerCase()}`,
              );
            } catch (err) {
              warnings.push(
                `El portal se creó, pero falló la invitación: ${err instanceof Error ? err.message : "error"}`,
              );
            }
          }
        }

        // 4d. Primer mensaje de bienvenida en el chat directo
        if (input.sendWelcomeChat && portal) {
          input.onStep?.("Publicando bienvenida en el chat…");
          const first = (input.contactName || customer.name || "").trim().split(/\s+/)[0] || "";
          const { error: chatErr } = await supabase.from("portal_comments").insert({
            client_id: portal.id,
            target: "portal",
            target_id: portal.id,
            body: `¡Hola${first ? ` ${first}` : ""}! Bienvenido/a a tu portal de ${portal.name}. Por este chat podemos coordinar cualquier detalle del proyecto en tiempo real.`,
            from_studio: true,
            author: input.studioName || "Schwarck",
          });
          if (chatErr) {
            warnings.push(`No se pudo publicar el mensaje de bienvenida: ${chatErr.message}`);
          }
        }
      } catch (err) {
        warnings.push(
          `Cliente creado en Negocio, pero el portal falló: ${err instanceof Error ? err.message : "error"}`,
        );
      }
    }
  }

  input.put("leads", nextLead);

  const welcomeMessage = buildOnboardingShareMessage({
    contactName: input.contactName || customer.name,
    portalName: portal?.name || customer.company || customer.name,
    studioName: input.studioName,
    email: inviteRes?.email || cleanEmail || undefined,
    password: inviteRes?.password,
    existed: inviteRes?.existed,
    magicLink: inviteRes?.magicLink,
  });

  return {
    lead: nextLead,
    customer,
    customerCreated: conv.created,
    portal,
    project,
    proposal,
    invite: inviteRes,
    welcomeMessage,
    warnings,
  };
}
