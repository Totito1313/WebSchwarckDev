// Paleta de comandos estilo ⌘K (como negocio-cmdk.js de la web): acciones, pantallas,
// Negocio y una búsqueda rápida por piezas, peticiones, documentos y tareas.

import AsyncStorage from "@react-native-async-storage/async-storage";
import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import { ListGroup, SearchField, Separator, useThemeColor } from "heroui-native";
import type { ComponentRef, JSX } from "react";
import { useDeferredValue, useEffect, useRef, useState } from "react";
import { Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";
import { useUniwind } from "uniwind";

import { EmptyCard, Hoja, PortalIcon, hexWithAlpha } from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { CONTENT_STATUS_META, formatShortDate } from "@/lib/format";
import {
  DOC_TYPE_COLOR,
  DOC_WORD,
  NG_TASK_STATUS,
  clockText,
  docCustomerName,
  elapsedMs,
  findTaskByKey,
  fold,
  ngMoney,
  docTotals,
  nowIso,
  runningEntry,
  taskKey,
} from "@/lib/negocio-calc";
import { newPage, pageText, pageTitle } from "@/lib/negocio-pages";
import { leadName, stageOf } from "@/lib/negocio-leads";
import { campaignStatusOf, postStatusOf, postTitle } from "@/lib/negocio-marketing";
import { useNegocio } from "@/lib/negocio-store";
import { activeRatingMonth } from "@/lib/portal-perms";
import { pauseUntilIso } from "@/lib/notifications";
import { hapticTap, usePortal } from "@/lib/portal-store";

const RECENT_KEY = "schwarck:mobile:cmdk-recent:v1";

interface Command {
  id: string;
  group: "Acciones" | "Ir a" | "Negocio" | "Resultados" | "Preferencias";
  title: string;
  subtitle?: string;
  icon: IoniconName;
  color?: string;
  keywords?: string;
  /** Se guarda en «Recientes» (las búsquedas de elementos no). */
  remember?: boolean;
  run: () => void;
}

const GROUP_ORDER: Command["group"][] = ["Resultados", "Acciones", "Negocio", "Ir a", "Preferencias"];

function score(cmd: Command, needle: string, tokens: string[]): number {
  const title = fold(cmd.title);
  const hay = fold(`${cmd.title} ${cmd.subtitle || ""} ${cmd.keywords || ""}`);
  if (!tokens.every((t) => hay.includes(t))) return 0;
  if (title.startsWith(needle)) return 3;
  if (title.includes(needle)) return 2;
  return 1;
}

export function CommandPalette(): JSX.Element {
  const router = useRouter();
  const { theme } = useUniwind();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const portal = usePortal();
  const {
    data,
    studio,
    can,
    dnd,
    dndStatus,
    openOverlay,
    closeOverlay,
    setThemePref,
    updateDnd,
    portals,
    mode,
    enterDemo,
  } = portal;
  const ng = useNegocio();
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const inputRef = useRef<ComponentRef<typeof SearchField.Input>>(null);
  const [recent, setRecent] = useState<string[]>([]);

  // Espera a que la hoja termine de subir antes de levantar el teclado (evita el salto brusco en Android).
  useEffect(() => {
    const t = setTimeout(() => {
      inputRef.current?.focus();
    }, 260);
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    let alive = true;
    void AsyncStorage.getItem(RECENT_KEY).then((raw) => {
      if (!alive || !raw) return;
      try {
        setRecent((JSON.parse(raw) as string[]).slice(0, 6));
      } catch {
        // Recientes ilegibles: se empieza de cero.
      }
    });
    return () => {
      alive = false;
    };
  }, []);

  const go = (href: Href) => {
    closeOverlay();
    router.push(href);
  };
  const negocio = (params: Record<string, string> = {}) =>
    go({ pathname: "/negocio", params } as unknown as Href);

  // El React Compiler memoiza estas listas; son baratas de rehacer.
  const commands: Command[] = (() => {
    const list: Command[] = [];
    const add = (c: Omit<Command, "remember"> & { remember?: boolean }) => list.push({ remember: true, ...c });

    // ── Acciones del portal ──
    add({ id: "notificaciones", group: "Acciones", title: "Centro de notificaciones", subtitle: dndStatus.active ? dndStatus.summary : "Bandeja unificada por urgencia", icon: dndStatus.active ? "bell-slash" : "bell", color: dndStatus.active ? "#ff9800" : "#ff3b30", keywords: "avisos bandeja alertas revisar novedades urgentes firmas", run: () => openOverlay({ type: "notificaciones" }) });
    add({ id: "chat", group: "Acciones", title: "Abrir chat", subtitle: studio ? `Con ${data?.client.name || "el cliente"}` : "Con el equipo de Schwarck", icon: "comments", color: accent, keywords: "mensaje conversacion hablar", run: () => openOverlay({ type: "chat" }) });
    add({ id: "buscar", group: "Acciones", title: "Buscar en el portal", icon: "magnifier", keywords: "encontrar", run: () => openOverlay({ type: "buscar" }) });
    if (studio) {
      add({ id: "crear-report", group: "Acciones", title: "Reporte del día", subtitle: "Lo que se hizo hoy para el cliente", icon: "list-check", color: "#34c759", keywords: "reportar trabajo nexus", run: () => openOverlay({ type: "crear", kind: "report" }) });
      add({ id: "crear-post", group: "Acciones", title: "Publicar anuncio o avance", icon: "megaphone", color: "#9c27b0", keywords: "aviso cronologia novedad", run: () => openOverlay({ type: "crear", kind: "post" }) });
      add({ id: "crear-content", group: "Acciones", title: "Nueva pieza de marketing", icon: "sparkles", color: "#00b8d4", keywords: "publicacion post calendario contenido", run: () => openOverlay({ type: "crear", kind: "content" }) });
      add({ id: "crear-task", group: "Acciones", title: "Pedir algo al cliente", subtitle: "Nueva petición", icon: "tray", color: "#ff9800", keywords: "peticion solicitar archivo", run: () => openOverlay({ type: "crear", kind: "task" }) });
      add({ id: "crear-meeting", group: "Acciones", title: "Agendar reunión", icon: "video", color: "#387aff", keywords: "llamada cita videollamada", run: () => openOverlay({ type: "crear", kind: "meeting" }) });
      add({ id: "crear-lead", group: "Acciones", title: "Registrar lead", icon: "funnel", color: "#9c27b0", keywords: "cliente potencial contacto", run: () => openOverlay({ type: "crear", kind: "lead" }) });
      add({ id: "crear-resource", group: "Acciones", title: "Compartir recurso", icon: "folder", color: "#387aff", keywords: "archivo enlace documento", run: () => openOverlay({ type: "crear", kind: "resource" }) });
      add({ id: "revisar", group: "Acciones", title: "Revisar entregas del cliente", icon: "bell", keywords: "avisos pendientes", run: () => openOverlay({ type: "revisar" }) });
      add({ id: "metricas", group: "Acciones", title: "Cargar métricas del mes", icon: "chart-line", keywords: "rendimiento alcance seguidores", run: () => openOverlay({ type: "metricas" }) });
      add({ id: "importar-calendario", group: "Acciones", title: "Importar calendario", subtitle: "Desde un bloque JSON o una hoja", icon: "arrow-down-to-line", keywords: "claude csv publicaciones", run: () => openOverlay({ type: "importar-calendario" }) });
      if (portals.length > 1) {
        add({ id: "portales", group: "Acciones", title: "Cambiar de cliente", icon: "arrows-opposite-to-dots", keywords: "portal espacio", run: () => openOverlay({ type: "portales" }) });
        add({ id: "todos", group: "Acciones", title: "Hoy en todos los clientes", icon: "sun", keywords: "resumen general", run: () => openOverlay({ type: "todos" }) });
      }
    } else {
      if (can("send")) {
        add({ id: "enviar", group: "Acciones", title: "Enviar a Schwarck", subtitle: "Archivos, enlaces o notas", icon: "paper-plane", color: accent, keywords: "subir entregar compartir", run: () => openOverlay({ type: "enviar", taskId: null }) });
      }
      if (can("rating.send") && activeRatingMonth()) {
        add({ id: "valorar", group: "Acciones", title: "Valorar el mes", icon: "star", color: "#ffca28", keywords: "opinion puntuar", run: () => openOverlay({ type: "valorar" }) });
      }
      add({ id: "novedades", group: "Acciones", title: "Ver novedades", icon: "bell", keywords: "avisos notificaciones", run: () => openOverlay({ type: "novedades" }) });
    }
    add({ id: "reuniones", group: "Acciones", title: "Reuniones", subtitle: "Agenda y solicitudes", icon: "calendar", keywords: "cita llamada", run: () => openOverlay({ type: "reuniones" }) });
    if (can("metrics.view")) {
      add({ id: "informe", group: "Acciones", title: "Informe del mes", icon: "chart-column", keywords: "resultados resumen", run: () => openOverlay({ type: "informe" }) });
    }
    if (can("project.view")) {
      add({ id: "proyecto", group: "Acciones", title: "Proyecto y etapas", icon: "flag", keywords: "avance progreso", run: () => openOverlay({ type: "proyecto" }) });
    }

    // ── Navegación ──
    add({ id: "ir-inicio", group: "Ir a", title: "Inicio", icon: "house", run: () => go("/") });
    add({ id: "ir-cronologia", group: "Ir a", title: "Cronología", icon: "list-timeline", keywords: "agenda calendario semana", run: () => go("/agenda") });
    if (can("content.view") || can("metrics.view") || can("leads.view")) {
      add({ id: "ir-marketing", group: "Ir a", title: "Marketing", icon: "chart-column", keywords: "publicaciones leads metricas", run: () => go({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href) });
    }
    if (can("resources.view") || can("docs.view")) {
      add({ id: "ir-recursos", group: "Ir a", title: "Recursos", icon: "folder", keywords: "documentos archivos plantillas", run: () => go({ pathname: "/empresa", params: { tab: "documentos" } } as unknown as Href) });
    }
    if (can("tasks.view")) {
      add({ id: "ir-peticiones", group: "Ir a", title: "Peticiones", icon: "tray", keywords: "entregas solicitudes", run: () => go({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href) });
    }
    add({ id: "ir-marca", group: "Ir a", title: "Identidad de marca", icon: "palette", keywords: "logo colores tipografia diseño sistema marca", run: () => go({ pathname: "/empresa", params: { tab: "marca" } } as unknown as Href) });
    add({ id: "ir-perfil", group: "Ir a", title: "Perfil y ajustes", icon: "person", keywords: "cuenta biometria negocio", run: () => go("/perfil") });

    // ── Negocio (solo estudio) ──
    if (ng.available) {
      add({ id: "ng-abrir", group: "Negocio", title: "Abrir Negocio", subtitle: "Facturas, gastos, proyectos, tareas y horas", icon: "briefcase", color: accent, keywords: "panel admin crm", run: () => negocio() });
      add({ id: "ng-calendario", group: "Negocio", title: "Calendario de la empresa", subtitle: "Cobros, tareas, seguimientos, entregas y publicaciones", icon: "calendar", color: "#7c4dff", keywords: "agenda fechas vencimientos", run: () => negocio({ s: "calendario" }) });
      add({ id: "ng-conexiones", group: "Negocio", title: "Conexiones y servidor", subtitle: "Si todo responde, y qué está conectado por MCP", icon: "globe", color: "#0071bc", keywords: "mcp supabase estado api llave", run: () => negocio({ s: "minegocio", id: "conexiones" }) });
      add({ id: "ng-factura", group: "Negocio", title: "Nueva factura", icon: "file-dollar", color: DOC_TYPE_COLOR.invoice, keywords: "cobrar facturar", run: () => negocio({ nuevo: "factura", s: "documentos" }) });
      add({ id: "ng-cotizacion", group: "Negocio", title: "Nueva cotización", icon: "file-text", color: DOC_TYPE_COLOR.quote, keywords: "presupuesto precio", run: () => negocio({ nuevo: "cotizacion", s: "documentos" }) });
      add({ id: "ng-propuesta", group: "Negocio", title: "Nueva propuesta", icon: "file-text", color: DOC_TYPE_COLOR.proposal, keywords: "comercial", run: () => negocio({ nuevo: "propuesta", s: "documentos" }) });
      add({ id: "ng-cliente", group: "Negocio", title: "Nuevo cliente", icon: "persons", color: "#387aff", keywords: "contacto empresa crm", run: () => negocio({ nuevo: "cliente", s: "clientes" }) });
      add({ id: "ng-lead", group: "Negocio", title: "Nuevo lead del estudio", subtitle: "Alguien que te escribió y aún no es cliente", icon: "funnel", color: "#00b8d4", keywords: "prospecto interesado embudo venta oportunidad", run: () => negocio({ nuevo: "lead", s: "leads" }) });
      add({ id: "ng-publicacion", group: "Negocio", title: "Nueva publicación", subtitle: "Para el calendario de contenido de una marca", icon: "megaphone", color: "#e1306c", keywords: "post reel carrusel historia instagram facebook contenido redes marketing", run: () => negocio({ nuevo: "publicacion", s: "marketing" }) });
      add({ id: "ng-campana", group: "Negocio", title: "Nueva campaña de marketing", subtitle: "Publicaciones y leads con un presupuesto", icon: "rocket", color: "#f97316", keywords: "campana anuncios lanzamiento promocion presupuesto", run: () => negocio({ nuevo: "campana", s: "marketing" }) });
      add({ id: "ng-marca", group: "Negocio", title: "Nueva marca", subtitle: "Identidad, colores, pilares y hashtags", icon: "palette", color: "#9c27b0", keywords: "marca branding identidad colores marketing", run: () => negocio({ nuevo: "marca", s: "marketing" }) });
      add({ id: "ng-gasto", group: "Negocio", title: "Anotar gasto", icon: "receipt", color: "#ff3b30", keywords: "pago compra suscripcion", run: () => negocio({ nuevo: "gasto", s: "gastos" }) });
      add({ id: "ng-tarea", group: "Negocio", title: "Nueva tarea", icon: "square-check", color: "#8e5bd6", keywords: "pendiente todo", run: () => negocio({ nuevo: "tarea", s: "trabajo" }) });
      add({ id: "ng-proyecto", group: "Negocio", title: "Nuevo proyecto", icon: "briefcase", keywords: "cliente trabajo", run: () => negocio({ nuevo: "proyecto", s: "trabajo" }) });
      add({ id: "ng-horas", group: "Negocio", title: "Registrar horas", icon: "stopwatch", color: "#387aff", keywords: "tiempo trabajado", run: () => negocio({ nuevo: "horas", s: "horas" }) });
      add({ id: "ng-portales-admin", group: "Negocio", title: "Administrar portales, permisos y MCP", subtitle: "Crear portales, invitar usuarios, QR y conector MCP", icon: "globe", color: "#00b8d4", keywords: "portal admin usuarios permisos qr mcp claude accesos", run: () => negocio({ s: "portales" }) });
      if (ng.data) {
        add({
          id: "ng-pagina",
          group: "Negocio",
          title: "Nueva página",
          subtitle: "Notas, brief, guía o checklist",
          icon: "square-article",
          color: "#8e5bd6",
          keywords: "nota documento acta wiki",
          run: () => {
            if (!ng.data) return;
            const page = newPage(ng.data, {});
            ng.put("pages", { ...page, updatedAt: nowIso() });
            go({ pathname: "/pagina", params: { id: page.id } } as unknown as Href);
          },
        });
      }
      const running = runningEntry(ng.data);
      if (running) {
        if (running.resumedAt) {
          add({ id: "ng-pausar", group: "Negocio", title: "Pausar temporizador", subtitle: clockText(elapsedMs(running)), icon: "pause", color: "#ff9800", keywords: "parar cronometro", remember: false, run: () => { ng.pauseTimer(); closeOverlay(); } });
        } else {
          add({ id: "ng-reanudar", group: "Negocio", title: "Reanudar temporizador", subtitle: clockText(elapsedMs(running)), icon: "play-fill", color: accent, keywords: "seguir cronometro", remember: false, run: () => { ng.resumeTimer(); closeOverlay(); } });
        }
        add({ id: "ng-detener", group: "Negocio", title: "Detener y guardar horas", icon: "stop-fill", color: "#ff3b30", keywords: "parar cronometro", remember: false, run: () => { ng.stopTimer(); negocio({ s: "horas" }); } });
      } else if (ng.data) {
        add({ id: "ng-iniciar", group: "Negocio", title: "Iniciar temporizador", subtitle: "Sin proyecto: lo eliges después", icon: "play-fill", color: accent, keywords: "cronometrar tiempo empezar", run: () => { ng.startTimer({}); negocio({ s: "horas" }); } });
      }
      for (const [s, label] of [["documentos", "Documentos"], ["clientes", "Clientes"], ["leads", "Leads"], ["marketing", "Marketing"], ["gastos", "Gastos"], ["trabajo", "Trabajo"], ["horas", "Horas"], ["paginas", "Páginas"], ["portales", "Portales"], ["actividad", "Actividad"]] as const) {
        add({ id: `ng-ir-${s}`, group: "Ir a", title: `Negocio · ${label}`, icon: "briefcase", keywords: "negocio", run: () => negocio({ s }) });
      }
    }

    // ── Preferencias ──
    add({ id: "dnd-toggle", group: "Preferencias", title: dndStatus.active ? "Reanudar notificaciones" : "Pausar notificaciones 1 hora", subtitle: dndStatus.summary, icon: dndStatus.active ? "bell" : "bell-slash", color: "#ff9800", keywords: "no molestar silencio turno dnd pausar", remember: false, run: () => { void updateDnd(dndStatus.active ? { pausedUntil: null, ...(dndStatus.reason !== "paused" ? { enabled: false } : {}) } : { pausedUntil: pauseUntilIso("1h", dnd.end) }); closeOverlay(); } });
    add({ id: "dnd-config", group: "Preferencias", title: "Configurar modo No molestar / Turno", subtitle: dndStatus.summary, icon: "moon", keywords: "horario silencioso turno noches fines de semana dnd", run: () => openOverlay({ type: "notificaciones", openDnd: true }) });
    add({ id: "tema", group: "Preferencias", title: theme === "dark" ? "Usar tema claro" : "Usar tema oscuro", icon: theme === "dark" ? "sun" : "moon", keywords: "apariencia modo noche", run: () => { void setThemePref(theme === "dark" ? "light" : "dark"); closeOverlay(); } });
    add({ id: "personalizar", group: "Preferencias", title: "Personalizar Inicio", icon: "sliders-vertical", keywords: "widgets bloques", run: () => openOverlay({ type: "personalizar-inicio" }) });
    if (mode !== "live") {
      add({ id: "demo-switch", group: "Preferencias", title: `Cambiar a vista ${studio ? "Cliente" : "Estudio"}`, subtitle: "Modo demostración", icon: "arrows-opposite-to-dots", remember: false, run: () => { closeOverlay(); enterDemo(!studio); } });
    }
    return list;
  })();

  // Elementos que coinciden con lo escrito (usa deferredQuery para que teclear nunca se trabe).
  const results: Command[] = (() => {
    const trimmed = deferredQuery.trim();
    const needle = fold(trimmed);
    if (needle.length < 2) return [];
    const out: Command[] = [];
    const tokens = needle.split(/\s+/).filter(Boolean);
    const hit = (text: string) => tokens.every((t) => fold(text).includes(t));

    // Clave de tarea exacta: «WEB-3» abre la tarea.
    if (ng.data && /^[a-z][a-z0-9]{0,5}-\d{1,5}$/i.test(trimmed)) {
      const t = findTaskByKey(ng.data, trimmed);
      if (t) {
        out.push({ id: `k-${t.id}`, group: "Resultados", title: t.title || "Tarea", subtitle: `${taskKey(t, ng.data)} · ${NG_TASK_STATUS[t.status]?.label || t.status}`, icon: "square-check", color: NG_TASK_STATUS[t.status]?.color, run: () => negocio({ s: "trabajo", id: t.id }) });
      }
    }

    const pushBucket = <T,>(items: readonly T[], cap: number, map: (item: T) => Command | null) => {
      let added = 0;
      for (const item of items) {
        if (added >= cap) break;
        const cmd = map(item);
        if (!cmd) continue;
        out.push(cmd);
        added += 1;
      }
    };

    if (can("content.view")) {
      pushBucket(data?.content ?? [], 6, (c) => {
        if (!hit(`${c.title} ${c.caption || ""} ${c.campaign || ""}`)) return null;
        return {
          id: `c-${c.id}`,
          group: "Resultados",
          title: c.title,
          subtitle: `Pieza · ${CONTENT_STATUS_META[c.status]?.label || c.status}${c.date ? ` · ${formatShortDate(c.date)}` : ""}`,
          icon: "sparkles",
          color: "#00b8d4",
          run: () => openOverlay({ type: "pieza", id: c.id }),
        };
      });
    }
    if (can("tasks.view")) {
      pushBucket(data?.tasks ?? [], 6, (t) => {
        if (!hit(`${t.title} ${t.description || ""}`)) return null;
        return {
          id: `t-${t.id}`,
          group: "Resultados",
          title: t.title,
          subtitle: `Petición${t.due_date ? ` · ${formatShortDate(t.due_date)}` : ""}`,
          icon: "tray",
          color: "#ff9800",
          run: () =>
            studio
              ? openOverlay({ type: "crear", kind: "task", task: t })
              : can("tasks.submit") || can("send")
                ? openOverlay({ type: "enviar", taskId: t.id })
                : openOverlay({ type: "chat", target: "task", targetId: t.id }),
        };
      });
    }
    if (can("timeline.view")) {
      pushBucket(data?.posts ?? [], 5, (p) => {
        if (!hit(`${p.title} ${p.body || ""}`)) return null;
        return {
          id: `p-${p.id}`,
          group: "Resultados",
          title: p.title,
          subtitle: `Cronología · ${formatShortDate(p.occurred_at)}`,
          icon: "megaphone",
          color: "#9c27b0",
          run: () => openOverlay({ type: "hilo", target: "post", id: p.id, title: p.title }),
        };
      });
    }
    if (ng.data) {
      const ngData = ng.data;
      const base = ngData.settings.currency || "USD";
      pushBucket(ngData.docs, 6, (d) => {
        if (!hit(`${d.number || ""} ${d.title || ""} ${docCustomerName(d, ngData)} ${DOC_WORD[d.type] || ""}`)) return null;
        return {
          id: `d-${d.id}`,
          group: "Resultados",
          title: `${d.number || "Borrador"} · ${docCustomerName(d, ngData)}`,
          subtitle: `${DOC_WORD[d.type] || "Documento"} · ${ngMoney(docTotals(d).total, d.currency || base)}`,
          icon: "file-dollar",
          color: DOC_TYPE_COLOR[d.type],
          run: () => negocio({ s: "documentos", id: d.id }),
        };
      });
      pushBucket(ngData.tasks, 6, (t) => {
        if (out.some((x) => x.id === `k-${t.id}`)) return null;
        if (!hit(`${t.title} ${taskKey(t, ngData)}`)) return null;
        return {
          id: `nt-${t.id}`,
          group: "Resultados",
          title: t.title || "Tarea",
          subtitle: `${taskKey(t, ngData)} · ${NG_TASK_STATUS[t.status]?.label || t.status}`,
          icon: "square-check",
          color: NG_TASK_STATUS[t.status]?.color,
          run: () => negocio({ s: "trabajo", id: t.id }),
        };
      });
      pushBucket(ngData.projects, 5, (p) => {
        if (!hit(`${p.name} ${p.code || ""}`)) return null;
        return {
          id: `pr-${p.id}`,
          group: "Resultados",
          title: p.name,
          subtitle: "Proyecto de Negocio",
          icon: "briefcase",
          run: () => negocio({ s: "trabajo", id: p.id }),
        };
      });
      pushBucket(ngData.customers, 5, (c) => {
        if (!hit(`${c.name} ${c.company || ""} ${c.email || ""}`)) return null;
        return {
          id: `cu-${c.id}`,
          group: "Resultados",
          title: c.company || c.name,
          subtitle: c.company ? `Cliente · ${c.name}` : "Cliente",
          icon: "persons",
          color: "#387aff",
          run: () => negocio({ s: "clientes", id: c.id }),
        };
      });
      pushBucket(ngData.leads, 5, (l) => {
        if (!hit(`${l.name} ${l.company || ""} ${l.email || ""} ${l.phone || ""} ${l.interest || ""}`)) return null;
        return {
          id: `ld-${l.id}`,
          group: "Resultados",
          title: leadName(l),
          subtitle: `Lead · ${stageOf(l).label}${l.interest ? ` · ${l.interest}` : ""}`,
          icon: "funnel",
          color: stageOf(l).color,
          run: () => negocio({ s: "leads", id: l.id }),
        };
      });
      pushBucket(ngData.brands || [], 4, (b) => {
        if (!hit(`${b.name} ${b.handle || ""} ${b.industry || ""} marca`)) return null;
        return {
          id: `br-${b.id}`,
          group: "Resultados",
          title: b.name,
          subtitle: ["Marca", b.handle, b.industry].filter(Boolean).join(" · "),
          icon: "palette",
          color: (typeof b.colors?.primary === "string" && b.colors.primary) || "#9c27b0",
          run: () => negocio({ s: "marketing", id: b.id }),
        };
      });
      pushBucket(ngData.posts || [], 5, (p) => {
        if (!hit(`${p.title || ""} ${p.copyIg || ""} ${p.hashtags || ""} ${p.category || ""}`)) return null;
        const st = postStatusOf(p);
        return {
          id: `po-${p.id}`,
          group: "Resultados",
          title: postTitle(p),
          subtitle: `Publicación · ${st.label}${p.date ? ` · ${formatShortDate(p.date)}` : ""}`,
          icon: "megaphone",
          color: st.color,
          run: () => negocio({ s: "marketing", id: p.id }),
        };
      });
      pushBucket(ngData.campaigns || [], 4, (c) => {
        if (!hit(`${c.name || ""} ${c.goal || ""} campaña`)) return null;
        return {
          id: `cmp-${c.id}`,
          group: "Resultados",
          title: c.name || "Campaña",
          subtitle: `Campaña · ${campaignStatusOf(c).label}`,
          icon: "rocket",
          color: c.color || "#387aff",
          run: () => negocio({ s: "marketing", id: c.id }),
        };
      });
      pushBucket(ngData.pages, 5, (pg) => {
        if (!hit(pageText(pg))) return null;
        return {
          id: `pg-${pg.id}`,
          group: "Resultados",
          title: pageTitle(pg),
          subtitle: "Página de Negocio",
          icon: "square-article",
          color: "#8e5bd6",
          run: () => go({ pathname: "/pagina", params: { id: pg.id } } as unknown as Href),
        };
      });
      pushBucket(ngData.expenses, 5, (e) => {
        if (!hit(`${e.title} ${e.vendor || ""}`)) return null;
        return {
          id: `e-${e.id}`,
          group: "Resultados",
          title: e.title,
          subtitle: `Gasto · ${ngMoney(Number(e.amount) || 0, e.currency || base)} · ${formatShortDate(e.date)}`,
          icon: "receipt",
          color: "#ff3b30",
          run: () => negocio({ s: "gastos", id: e.id }),
        };
      });
    }
    return out;
  })();

  const sections = (() => {
    const needle = fold(deferredQuery.trim());
    const tokens = needle.split(/\s+/).filter(Boolean);
    let visible: Command[];
    if (!needle) {
      const byId = new Map(commands.map((c) => [c.id, c]));
      const recents = recent.map((id) => byId.get(id)).filter((c): c is Command => Boolean(c));
      const suggested = commands.filter((c) => c.group === "Acciones" || c.group === "Negocio").slice(0, studio ? 9 : 7);
      const out: { title: string; items: Command[] }[] = [];
      if (recents.length) out.push({ title: "Recientes", items: recents });
      out.push({ title: "Sugeridos", items: suggested.filter((c) => !recent.includes(c.id)) });
      out.push({ title: "Ir a", items: commands.filter((c) => c.group === "Ir a" && !c.id.startsWith("ng-ir-")) });
      return out;
    }
    visible = commands
      .map((c) => ({ c, s: score(c, needle, tokens) }))
      .filter((x) => x.s > 0)
      .sort((a, b) => b.s - a.s)
      .map((x) => x.c);
    visible = [...results, ...visible];
    return GROUP_ORDER.map((g) => ({ title: g, items: visible.filter((c) => c.group === g) })).filter((g) => g.items.length);
  })();

  const first = sections[0]?.items[0];

  function run(cmd: Command): void {
    void hapticTap();
    if (cmd.remember) {
      const next = [cmd.id, ...recent.filter((id) => id !== cmd.id)].slice(0, 6);
      setRecent(next);
      void AsyncStorage.setItem(RECENT_KEY, JSON.stringify(next)).catch(() => {});
    }
    cmd.run();
  }

  const total = sections.reduce((s, g) => s + g.items.length, 0);

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Paleta de comandos"
      title="¿Qué necesitas?"
      subtitle={studio ? "Acciones del portal, Negocio y búsqueda rápida" : "Acciones, pantallas y búsqueda rápida"}
    >
      <SearchField value={query} onChange={setQuery}>
        <SearchField.Group>
          <SearchField.SearchIcon>
            <PortalIcon name="magnifier" size={15} color={muted} />
          </SearchField.SearchIcon>
          <SearchField.Input
            ref={inputRef}
            placeholder="Escribe un comando, una pieza o una clave (WEB-3)…"
            returnKeyType="go"
            onSubmitEditing={() => {
              if (first) run(first);
            }}
            className="rounded-2xl border border-border text-[14px]"
          />
          <SearchField.ClearButton aria-label="Limpiar">
            <PortalIcon name="circle-xmark-fill" size={15} color={muted} />
          </SearchField.ClearButton>
        </SearchField.Group>
      </SearchField>

      {total === 0 ? (
        <EmptyCard icon="magnifier" title="Nada coincide" description="Prueba con otra palabra: «factura», «reunión», «gasto» o el título de una pieza." />
      ) : (
        sections.map((g) => (
          <Animated.View key={g.title} entering={FadeIn.duration(140)} className="gap-1.5">
            <Text className="px-1.5 text-[10.5px] font-semibold uppercase tracking-[0.8px] text-muted">{g.title}</Text>
            <ListGroup variant="secondary" className="rounded-[20px] border border-border">
              {g.items.slice(0, query ? 12 : 10).map((c, i) => {
                const col = c.color || muted;
                const isFirst = Boolean(query) && c === first;
                return (
                  <View key={c.id}>
                    {i > 0 ? <Separator className="mx-3.5" /> : null}
                    <ListGroup.Item onPress={() => run(c)}>
                      <ListGroup.ItemPrefix>
                        <View style={{ backgroundColor: hexWithAlpha(col, 0.14) }} className="h-8 w-8 items-center justify-center rounded-xl">
                          <PortalIcon name={c.icon} size={15} color={col} />
                        </View>
                      </ListGroup.ItemPrefix>
                      <ListGroup.ItemContent>
                        <ListGroup.ItemTitle className="text-[13.5px]" numberOfLines={1}>
                          {c.title}
                        </ListGroup.ItemTitle>
                        {c.subtitle ? (
                          <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
                            {c.subtitle}
                          </ListGroup.ItemDescription>
                        ) : null}
                      </ListGroup.ItemContent>
                      <ListGroup.ItemSuffix>
                        {isFirst ? (
                          <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="rounded-md px-1.5 py-0.5">
                            <Text style={{ color: accent }} className="text-[10px] font-bold">
                              Intro
                            </Text>
                          </View>
                        ) : (
                          <PortalIcon name="chevron-right" size={13} color={muted} />
                        )}
                      </ListGroup.ItemSuffix>
                    </ListGroup.Item>
                  </View>
                );
              })}
            </ListGroup>
          </Animated.View>
        ))
      )}
    </Hoja>
  );
}
