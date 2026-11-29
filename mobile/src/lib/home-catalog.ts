import type { IoniconName } from "@/components/PortalUI";

export interface WidgetDef {
  id: string;
  title: string;
  description: string;
  icon: IoniconName;
  color: string;
}

export const CLIENT_WIDGET_CATALOG: WidgetDef[] = [
  {
    id: "resumen",
    title: "Tu resumen",
    description: "4 cifras clave de hoy, aprobaciones, peticiones y documentos.",
    icon: "grid-outline",
    color: "#00b8d4",
  },
  {
    id: "hoy",
    title: "Hoy en tu proyecto",
    description: "Anillo de progreso diario y tareas activas del estudio.",
    icon: "checkmark-circle-outline",
    color: "#34c759",
  },
  {
    id: "tablon",
    title: "Tablón de avisos",
    description: "Anuncios recientes del estudio y de tu equipo.",
    icon: "megaphone-outline",
    color: "#00b8d4",
  },
  {
    id: "aprobar",
    title: "Para aprobar",
    description: "Publicaciones que esperan tu visto bueno directo.",
    icon: "sparkles-outline",
    color: "#e1306c",
  },
  {
    id: "pedimos",
    title: "Te pedimos",
    description: "Materiales o datos pendientes de entregar.",
    icon: "file-tray-outline",
    color: "#ff9800",
  },
  {
    id: "documentos",
    title: "Facturas y documentos",
    description: "Pagos, propuestas y recibos pendientes.",
    icon: "document-text-outline",
    color: "#387aff",
  },
  {
    id: "reunion",
    title: "Próxima reunión",
    description: "Fecha, notas y enlace directo a videollamada.",
    icon: "videocam-outline",
    color: "#34c759",
  },
  {
    id: "proyecto",
    title: "Tu proyecto",
    description: "Avance de tareas y etapas completadas.",
    icon: "cube-outline",
    color: "#9c27b0",
  },
  {
    id: "calendario",
    title: "Próximo en el calendario",
    description: "Siguientes piezas programadas en redes.",
    icon: "calendar-outline",
    color: "#00b8d4",
  },
  {
    id: "valoracion",
    title: "Valoración del mes",
    description: "Califica del 1 al 5 cómo te fue este mes.",
    icon: "star-outline",
    color: "#ffca28",
  },
  {
    id: "informe",
    title: "Informe del mes",
    description: "Acceso directo al resumen ejecutivo de resultados y trabajo.",
    icon: "stats-chart-outline",
    color: "#00b8d4",
  },
  {
    id: "ultimo",
    title: "Lo último",
    description: "Actividad y entregas más recientes.",
    icon: "time-outline",
    color: "#8e8e93",
  },
  {
    id: "chat",
    title: "Chat directo",
    description: "Últimos mensajes y acceso instantáneo a la conversación.",
    icon: "comments",
    color: "#00b8d4",
  },
  {
    id: "accesos",
    title: "Accesos directos",
    description: "Atajos rápidos a Proyecto, Reuniones, Recursos, Informe…",
    icon: "flash-outline",
    color: "#00b8d4",
  },
];

export const STUDIO_WIDGET_CATALOG: WidgetDef[] = [
  {
    id: "atencion",
    title: "Para revisar y Hoy en todos",
    description: "Alertas del cliente abierto y vista rápida de todos los portales.",
    icon: "notifications-outline",
    color: "#ff9800",
  },
  {
    id: "negocio",
    title: "Negocio del estudio",
    description: "Cobrado, por cobrar, gastos del mes, temporizador y atajos.",
    icon: "briefcase",
    color: "#00b8d4",
  },
  {
    id: "resumen",
    title: "Resumen del portal",
    description: "Peticiones, piezas en revisión, calendario y leads.",
    icon: "grid-outline",
    color: "#00b8d4",
  },
  {
    id: "crear",
    title: "Crear en el portal",
    description: "Atajos rápidos para publicar reportes, piezas, tareas o leads.",
    icon: "add-circle-outline",
    color: "#34c759",
  },
  {
    id: "trabajo",
    title: "Trabajo de hoy",
    description: "Lista interactiva de tareas del día (toca para cambiar estado).",
    icon: "checkmark-done-outline",
    color: "#34c759",
  },
  {
    id: "reunion",
    title: "Próxima reunión",
    description: "Sesión confirmada o pendiente con el cliente.",
    icon: "videocam-outline",
    color: "#387aff",
  },
  {
    id: "valoracion",
    title: "Valoración del cliente",
    description: "Puntuación mensual y comentarios que dejó el cliente.",
    icon: "star-outline",
    color: "#ffca28",
  },
  {
    id: "proyecto",
    title: "Proyecto vinculado",
    description: "Progreso y etapas actuales del cliente.",
    icon: "cube-outline",
    color: "#9c27b0",
  },
  {
    id: "chat",
    title: "Chat con el cliente",
    description: "Últimos mensajes del canal directo y respuesta rápida.",
    icon: "comments",
    color: "#00b8d4",
  },
  {
    id: "accesos",
    title: "Accesos directos",
    description: "Atajos configurables a Reuniones, Recursos, Informe y Proyecto.",
    icon: "flash-outline",
    color: "#00b8d4",
  },
];

export interface ShortcutDef {
  id: string;
  label: string;
  icon: IoniconName;
  color: string;
  /** Solo se ofrece al estudio (Negocio). */
  studioOnly?: boolean;
}

export const SHORTCUT_CATALOG: ShortcutDef[] = [
  { id: "chat", label: "Chat", icon: "comments", color: "#00b8d4" },
  { id: "proyecto", label: "Proyecto", icon: "cube-outline", color: "#9c27b0" },
  { id: "recursos", label: "Recursos y docs", icon: "folder-outline", color: "#387aff" },
  { id: "reuniones", label: "Reuniones", icon: "calendar-outline", color: "#34c759" },
  { id: "informe", label: "Informe del mes", icon: "stats-chart-outline", color: "#00b8d4" },
  { id: "calendario", label: "Calendario", icon: "megaphone-outline", color: "#e1306c" },
  { id: "peticiones", label: "Peticiones", icon: "file-tray-outline", color: "#ff9800" },
  { id: "cronologia", label: "Cronología", icon: "time-outline", color: "#34c759" },
  { id: "enviar", label: "Enviar", icon: "paper-plane-outline", color: "#00b8d4" },
  { id: "buscar", label: "Buscar", icon: "search-outline", color: "#8e8e93" },
  { id: "comandos", label: "Comandos", icon: "keyboard", color: "#8e8e93" },
  { id: "negocio", label: "Negocio", icon: "briefcase", color: "#00b8d4", studioOnly: true },
];
