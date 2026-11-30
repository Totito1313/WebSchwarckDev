import AsyncStorage from "@react-native-async-storage/async-storage";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useMemo, useState } from "react";
import { Linking, Share, Text, View } from "react-native";

import {
  Bubble,
  ChipGroup,
  CollapsibleSection,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  FormSection,
  HeroSlider,
  Hoja,
  HorizontalScrollShadow,
  NumberStepper,
  PillButton,
  PortalIcon,
  ScalePressable,
  Segment,
  StatusStepper,
  SwitchRow,
  TagPill,
  TimeQuickPicker,
  Tone,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import { SlideButton } from "@/components/PortalActions";
import { ChoicePopover, StepHoja } from "@/components/PortalFlow";
import type { FlowStep } from "@/components/PortalFlow";
import { DateField } from "@/components/PortalPickers";
import type { IoniconName } from "@/components/PortalUI";
import {
  CHANNEL_META,
  addDaysIso,
  formatDateTime,
  formatShortDate,
  formatWeekDay,
  parseContactAction,
  todayIso,
} from "@/lib/format";
import { claudeInstructions, parseCalendar, parseNexusReport } from "@/lib/importers";
import { usePortal } from "@/lib/portal-store";
import type {
  PortalContent,
  PortalLead,
  PortalMeeting,
  PortalPost,
  PortalResource,
  PortalTask,
  PortalWork,
} from "@/lib/types";

const MEET_LINK_STORAGE_KEY = "schwarck_portal_last_meet_link_v1";
const TEMPLATES_STORAGE_KEY = "schwarck_portal_templates_v1";

interface SavedTemplate<T = unknown> {
  id: string;
  kind: "task" | "content";
  name: string;
  data: T;
  builtin?: boolean;
}

const BUILTIN_TASK_TEMPLATES: SavedTemplate<{
  title: string;
  description: string;
  expects: string;
  priority: string;
}>[] = [
  {
    id: "bt-logo",
    kind: "task",
    name: "Logo vectorial",
    builtin: true,
    data: {
      title: "Logo oficial en alta calidad (SVG / PDF / PNG)",
      description: "Envíanos las versiones principal y monocromática para piezas y portadas.",
      expects: "file",
      priority: "normal",
    },
  },
  {
    id: "bt-photos",
    kind: "task",
    name: "Fotos del local",
    builtin: true,
    data: {
      title: "Fotos o vídeos recientes del equipo / producto",
      description: "En vertical (9:16) y con buena luz natural para los Reels del mes.",
      expects: "link",
      priority: "normal",
    },
  },
  {
    id: "bt-meta",
    kind: "task",
    name: "Accesos Meta",
    builtin: true,
    data: {
      title: "Confirmar acceso a Business Manager / Instagram",
      description: "Necesitamos permisos de publicación y métricas para programar el mes.",
      expects: "text",
      priority: "high",
    },
  },
  {
    id: "bt-promos",
    kind: "task",
    name: "Promos del mes",
    builtin: true,
    data: {
      title: "Promociones, fechas clave o lanzamientos del mes",
      description:
        "Cuéntanos precios especiales, feriados o eventos para incluirlos en el calendario.",
      expects: "text",
      priority: "normal",
    },
  },
];

const BUILTIN_CONTENT_TEMPLATES: SavedTemplate<{
  title: string;
  channels: string[];
  format: string;
  funnel: string;
  duration?: string;
  script?: string;
  slides?: string[];
  cta?: string;
}>[] = [
  {
    id: "bc-reel",
    kind: "content",
    name: "Reel tendencia",
    builtin: true,
    data: {
      title: "Reel: ",
      channels: ["instagram", "tiktok"],
      format: "reel",
      funnel: "atraccion",
      duration: "30 s",
      script:
        "0–3 s: Gancho visual o pregunta directa\n3–20 s: Demostración ágil del valor\n20–30 s: Cierre con llamada a la acción",
      cta: "Guárdalo y escríbenos por DM",
    },
  },
  {
    id: "bc-carrusel",
    kind: "content",
    name: "Carrusel educativo",
    builtin: true,
    data: {
      title: "Carrusel: 3 claves sobre ",
      channels: ["instagram"],
      format: "carrusel",
      funnel: "autoridad",
      slides: [
        "Portada: Titular llamativo con beneficio claro",
        "Clave 1: El error más común y cómo evitarlo",
        "Clave 2: Paso práctico que puedes aplicar hoy",
        "Clave 3: Resultado esperado",
        "Cierre: Guarda este post o envíanos mensaje",
      ],
      cta: "Guarda este carrusel para consultarlo luego",
    },
  },
  {
    id: "bc-historia",
    kind: "content",
    name: "Secuencia historias",
    builtin: true,
    data: {
      title: "Historias: Detrás de cámaras + encuesta",
      channels: ["instagram"],
      format: "historia",
      funnel: "comunidad",
      slides: [
        "Pantalla 1: Contexto rápido con foto real",
        "Pantalla 2: Encuesta interactiva para la audiencia",
        "Pantalla 3: Invitación a escribir por DM o enlace",
      ],
    },
  },
  {
    id: "bc-oferta",
    kind: "content",
    name: "Post conversión",
    builtin: true,
    data: {
      title: "Post: Oferta / Testimonio destacado",
      channels: ["instagram", "facebook"],
      format: "post",
      funnel: "conversion",
      cta: "Escríbenos por WhatsApp para reservar",
    },
  },
];

function useCustomTemplates<T>(kind: "task" | "content"): {
  custom: SavedTemplate<T>[];
  saveCustom: (name: string, data: T) => Promise<void>;
  removeCustom: (id: string) => Promise<void>;
} {
  const [all, setAll] = useState<SavedTemplate[]>([]);

  useEffect(() => {
    let alive = true;
    AsyncStorage.getItem(TEMPLATES_STORAGE_KEY)
      .then((raw) => {
        if (!alive || !raw) return;
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) setAll(parsed);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const custom = useMemo(
    () => all.filter((t) => t.kind === kind) as SavedTemplate<T>[],
    [all, kind]
  );

  async function saveCustom(name: string, data: T): Promise<void> {
    const clean = name.trim().slice(0, 60);
    if (!clean) return;
    const item: SavedTemplate<T> = {
      id: `tpl-${Date.now()}`,
      kind,
      name: clean,
      data,
    };
    const next = [item, ...all.filter((x) => !(x.kind === kind && x.name === clean))].slice(0, 30);
    setAll(next);
    await AsyncStorage.setItem(TEMPLATES_STORAGE_KEY, JSON.stringify(next)).catch(() => {});
  }

  async function removeCustom(id: string): Promise<void> {
    const next = all.filter((x) => x.id !== id);
    setAll(next);
    await AsyncStorage.setItem(TEMPLATES_STORAGE_KEY, JSON.stringify(next)).catch(() => {});
  }

  return { custom, saveCustom, removeCustom };
}

function durLabel(mins: number): string {
  if (mins < 60) return `${mins} min`;
  const h = Math.floor(mins / 60);
  const rem = mins % 60;
  return rem === 0 ? `${h} h` : `${h} h ${rem}`;
}

function generateMeetingLink(clientName?: string | null, topic?: string | null): string {
  const slug = (s: string) =>
    s
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "")
      .slice(0, 16);
  const c = slug(clientName || "schwarck") || "schwarck";
  const t = slug(topic || "sesion") || "sesion";
  const code = Math.random().toString(36).slice(2, 6);
  return `https://meet.jit.si/schwarck-${c}-${t}-${code}`;
}

function nextWorkdays(count: number): { label: string; iso: string }[] {
  const out: { label: string; iso: string }[] = [];
  const d = new Date();
  while (out.length < count) {
    d.setDate(d.getDate() + 1);
    const day = d.getDay();
    if (day !== 0 && day !== 6) {
      const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      out.push({ label: formatWeekDay(iso), iso });
    }
  }
  return out;
}

function buildIsoFromDateAndTime(dayIso: string, hhmm: string): string | null {
  const cleanDay = dayIso.trim();
  const cleanTime = hhmm.trim();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(cleanDay)) return null;
  if (!/^\d{1,2}:\d{2}$/.test(cleanTime)) return null;
  const [h, m] = cleanTime.split(":").map(Number);
  if (h < 0 || h > 23 || m < 0 || m > 59) return null;
  const d = new Date(`${cleanDay}T${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:00`);
  if (Number.isNaN(d.getTime())) return null;
  return d.toISOString();
}

function formatTimeRange(hhmm: string, durationMins: number): string {
  if (!/^\d{1,2}:\d{2}$/.test(hhmm.trim())) return hhmm;
  const [h, m] = hhmm.trim().split(":").map(Number);
  const totalStart = h * 60 + m;
  const totalEnd = (totalStart + durationMins) % (24 * 60);
  const sh = String(Math.floor(totalStart / 60)).padStart(2, "0");
  const sm = String(totalStart % 60).padStart(2, "0");
  const eh = String(Math.floor(totalEnd / 60)).padStart(2, "0");
  const em = String(totalEnd % 60).padStart(2, "0");
  return `${sh}:${sm} – ${eh}:${em}`;
}

function formatIsoRange(iso: string, durationMins = 45): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const baseDay = formatDateTime(iso).split(" · ")[0];
  return `${baseDay} · ${formatTimeRange(`${hh}:${mm}`, durationMins)}`;
}

function isoToDayAndTime(iso?: string | null): { day: string; time: string } {
  if (!iso) return { day: nextWorkdays(1)[0]?.iso || todayIso(), time: "10:00" };
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return { day: todayIso(), time: "10:00" };
  }
  const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  const time = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  return { day, time };
}

function hostOfUrl(raw: string): string {
  try {
    return new URL(raw).hostname.replace(/^www\./, "");
  } catch {
    return raw;
  }
}

function isValidUrl(raw: string): boolean {
  return /^https?:\/\/.+/i.test(raw.trim());
}

/* ── 1. Anuncio / Avance (portal_posts) ─────────────────────────────────── */

const POST_KIND_OPTIONS: {
  id: string;
  label: string;
  description: string;
  color: string;
  icon: IoniconName;
}[] = [
  {
    id: "announcement",
    label: "Anuncio",
    description: "Aviso importante para el tablón e Inicio",
    color: "#ff9800",
    icon: "megaphone-outline",
  },
  {
    id: "update",
    label: "Avance",
    description: "Progreso reciente del equipo en el proyecto",
    color: "#00b8d4",
    icon: "sparkles-outline",
  },
  {
    id: "milestone",
    label: "Hito",
    description: "Logro clave o cierre de etapa",
    color: "#9c27b0",
    icon: "trophy-outline",
  },
  {
    id: "delivery",
    label: "Entrega",
    description: "Entregable listo para descargar o revisar",
    color: "#34c759",
    icon: "gift-outline",
  },
  {
    id: "report",
    label: "Informe",
    description: "Resumen periódico de resultados",
    color: "#387aff",
    icon: "stats-chart-outline",
  },
];

function PostFormHoja({ post }: { post?: PortalPost | null }): JSX.Element {
  const { closeOverlay, createPost, removePost, studio } = usePortal();
  const { toast } = useToast();
  const now = new Date();
  const defaultTime = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
  const initDT = post?.occurred_at
    ? isoToDayAndTime(post.occurred_at)
    : { day: todayIso(), time: defaultTime };

  const [kind, setKind] = useState(post?.kind || "announcement");
  const [title, setTitle] = useState(post?.title || "");
  const [body, setBody] = useState(post?.body || "");
  const [link, setLink] = useState(post?.link || "");
  const [day, setDay] = useState(initDT.day);
  const [time, setTime] = useState(initDT.time);
  const [pinned, setPinned] = useState(Boolean(post?.pinned));
  const [notify, setNotify] = useState(!post);
  const [busy, setBusy] = useState(false);

  async function save(): Promise<void> {
    if (!title.trim()) {
      toast.show({ label: "Ponle un título primero.", variant: "warning" });
      return;
    }
    if (link.trim() && !isValidUrl(link)) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      const occurredAt =
        buildIsoFromDateAndTime(day, time) || post?.occurred_at || new Date().toISOString();
      await createPost({
        id: post?.id,
        kind,
        title,
        body,
        link: link.trim() || undefined,
        occurred_at: occurredAt,
        pinned: studio ? pinned : false,
        notify,
      });
      toast.show({
        label: post ? "Publicación actualizada" : notify ? "Publicado y avisado" : "Publicado",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se publicó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Cronología"
      title={
        post ? "Editar publicación" : studio ? "Publicar anuncio o avance" : "Publicar en el tablón"
      }
      subtitle={
        studio
          ? "Aparecerá en la cronología y, si lo fijas, arriba en Inicio."
          : "Lo ve tu equipo y le llega al estudio al momento."
      }
      footer={
        <>
          {studio && post?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Eliminar esta publicación?",
                  message: `Se borrará «${post.title}» de la cronología.`,
                  confirmLabel: "Borrar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removePost(post.id);
                      toast.show({ label: "Publicación eliminada", variant: "default" });
                      closeOverlay();
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? (post ? "Guardando…" : "Publicando…") : post ? "Guardar" : "Publicar"}
            icon={post ? "checkmark" : "paper-plane-outline"}
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FormCard title="Contenido" icon="megaphone-outline">
        {studio ? (
          <DropdownSelect
            label="Tipo de publicación"
            options={POST_KIND_OPTIONS}
            value={kind}
            onChange={setKind}
          />
        ) : null}
        <FieldBox
          label="Título"
          value={title}
          onChangeText={setTitle}
          placeholder={
            studio ? "Arrancamos la campaña de diciembre" : "El sábado cerramos a las 15:00"
          }
        />
        <FieldBox
          label="Texto"
          value={body}
          onChangeText={setBody}
          multiline
          placeholder="Qué pasó, qué sigue, qué necesitas comunicar…"
        />
        <FieldBox
          label="Enlace (opcional)"
          value={link}
          onChangeText={setLink}
          placeholder="https://…"
          autoCapitalize="none"
          keyboardType="url"
        />
      </FormCard>

      {studio ? (
        <FormCard title="Fecha y difusión" icon="calendar-outline">
          <DateField
            label="Fecha en cronología"
            value={day}
            onChange={setDay}
            presets={[
              { label: "Ayer", iso: addDaysIso(todayIso(), -1) },
              { label: "Hoy", iso: todayIso() },
              { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
            ]}
          />
          <TimeQuickPicker label="Hora" value={time} onChange={setTime} />
          <SwitchRow
            label="Fijar arriba de su Inicio"
            description="Destaca este aviso en la parte superior del portal."
            value={pinned}
            onChange={setPinned}
          />
          <SwitchRow
            label="Avisar al teléfono"
            description="Envía una notificación al cliente al publicar."
            value={notify}
            onChange={setNotify}
          />
        </FormCard>
      ) : null}
    </Hoja>
  );
}

/* ── 2. Trabajo individual del estudio (portal_work) ────────────────────── */

const WORK_CAT_OPTIONS: { id: string; label: string; icon: IoniconName; color: string }[] = [
  { id: "Diseño", label: "Diseño", icon: "color-palette-outline", color: "#e1306c" },
  { id: "Contenido", label: "Contenido", icon: "sparkles-outline", color: "#00b8d4" },
  { id: "Vídeo", label: "Vídeo", icon: "videocam-outline", color: "#ff3b30" },
  { id: "Redes", label: "Redes", icon: "share-social-outline", color: "#387aff" },
  { id: "Fotografía", label: "Fotografía", icon: "camera-outline", color: "#9c27b0" },
  { id: "Comunidad", label: "Comunidad", icon: "chatbubbles-outline", color: "#34c759" },
  { id: "Análisis", label: "Análisis", icon: "bar-chart-outline", color: "#ff9800" },
  { id: "Web", label: "Web", icon: "globe-outline", color: "#00b8d4" },
  { id: "Publicidad", label: "Publicidad", icon: "megaphone-outline", color: "#ff9800" },
  { id: "Reunión", label: "Reunión", icon: "people-outline", color: "#387aff" },
];

const WORK_STATUS_STEPS: { id: string; label: string; color: string; icon: IoniconName }[] = [
  { id: "planned", label: "Planificada", color: "#8e8e93", icon: "time-outline" },
  { id: "doing", label: "En curso", color: "#ff9800", icon: "flash" },
  { id: "done", label: "Hecha", color: "#34c759", icon: "checkmark" },
];

function WorkFormHoja({ work }: { work?: PortalWork | null }): JSX.Element {
  const { closeOverlay, createWork, removeWork } = usePortal();
  const { toast } = useToast();

  const [title, setTitle] = useState(work?.title || "");
  const [status, setStatus] = useState(work?.status || "done");
  const [day, setDay] = useState((work?.day || todayIso()).slice(0, 10));
  const [minutes, setMinutes] = useState<number>(work?.minutes ?? 45);
  const [category, setCategory] = useState(work ? work.category || "" : "Diseño");
  const [description, setDescription] = useState(work?.description || "");
  const [link, setLink] = useState(work?.link || "");
  const [notify, setNotify] = useState(!work);
  const [busy, setBusy] = useState(false);

  async function save(): Promise<void> {
    if (!title.trim()) {
      toast.show({ label: "Escribe qué hiciste.", variant: "warning" });
      return;
    }
    if (link.trim() && !isValidUrl(link)) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      await createWork({
        id: work?.id,
        title,
        status,
        day,
        minutes: minutes || undefined,
        category: category || undefined,
        description: description.trim() || undefined,
        link: link.trim() || undefined,
        notify,
      });
      toast.show({
        label: work ? "Trabajo actualizado" : "Añadido al reporte",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Trabajo del estudio"
      title={work ? "Editar trabajo" : "Añadir trabajo"}
      subtitle="Se suma al avance del día en la cronología del cliente."
      footer={
        <>
          {work?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Borrar este trabajo?",
                  message: `«${work.title}» se quitará del reporte del día.`,
                  confirmLabel: "Borrar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removeWork(work.id);
                      toast.show({ label: "Trabajo borrado", variant: "default" });
                      closeOverlay();
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar"}
            icon="checkmark"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FormCard title="Actividad y estado" icon="flash-outline">
        <FieldBox
          label="Qué hiciste"
          value={title}
          onChangeText={setTitle}
          placeholder="Diseñar la plantilla de historias"
        />
        <StatusStepper
          label="Estado de la tarea"
          steps={WORK_STATUS_STEPS}
          value={status}
          onChange={setStatus}
        />
        <DropdownSelect
          label="Categoría"
          allowEmpty
          emptyLabel="Sin categoría"
          options={WORK_CAT_OPTIONS}
          value={category}
          onChange={setCategory}
        />
      </FormCard>

      <FormCard title="Fecha y tiempo" icon="time-outline">
        <DateField
          label="Día"
          value={day}
          onChange={setDay}
          presets={[
            { label: "Ayer", iso: addDaysIso(todayIso(), -1) },
            { label: "Hoy", iso: todayIso() },
            { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
          ]}
        />
        <HeroSlider
          label="Tiempo invertido"
          value={minutes}
          onChange={setMinutes}
          min={0}
          max={240}
          step={15}
          formatValue={(m) => (m === 0 ? "Sin tiempo" : durLabel(m))}
          ticks={[
            { value: 15, label: "15m" },
            { value: 45, label: "45m" },
            { value: 60, label: "1h" },
            { value: 120, label: "2h" },
            { value: 180, label: "3h" },
            { value: 240, label: "4h" },
          ]}
        />
      </FormCard>

      <FormCard title="Detalles y entrega" icon="document-text-outline">
        <FieldBox
          label="Detalles (opcional)"
          value={description}
          onChangeText={setDescription}
          multiline
          placeholder="Resumen de entregables o contexto…"
        />
        <FieldBox
          label="Enlace de avance (opcional)"
          value={link}
          onChangeText={setLink}
          placeholder="https://figma.com/… o Drive"
          autoCapitalize="none"
          keyboardType="url"
        />
        <SwitchRow
          label="Avisar al teléfono"
          description="Un solo aviso por día, que se va actualizando."
          value={notify}
          onChange={setNotify}
        />
      </FormCard>
    </Hoja>
  );
}

/* ── 3. Reporte diario completo (portal_work[] + portal_reports) ────────── */

interface ReportLineDraft {
  id: number;
  title: string;
  status: "done" | "doing" | "planned";
  minutes: string;
}

const WORK_STATUS_STYLE: Record<
  ReportLineDraft["status"],
  { label: string; color: string; icon: IoniconName }
> = {
  done: { label: "Hecha", color: "#34c759", icon: "checkmark" },
  doing: { label: "En curso", color: "#ff9800", icon: "flash" },
  planned: { label: "Plan", color: "#8e8e93", icon: "time-outline" },
};

function ReportDayFormHoja({ initialNexus = false }: { initialNexus?: boolean }): JSX.Element {
  const { data, closeOverlay, saveReportDay, cycleWorkStatus } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");

  const [day, setDay] = useState(todayIso());
  const [lines, setLines] = useState<ReportLineDraft[]>([
    { id: 1, title: "", status: "done", minutes: "30" },
  ]);
  const [notesOpen, setNotesOpen] = useState(false);
  const [nexusOpen, setNexusOpen] = useState(initialNexus);
  const [nexusText, setNexusText] = useState("");

  const prevReport = useMemo(
    () => (data?.reports ?? []).find((r) => r.day === day),
    [data?.reports, day]
  );
  const existingWork = useMemo(
    () => (data?.work ?? []).filter((w) => w.day === day),
    [data?.work, day]
  );

  const [author, setAuthor] = useState(prevReport?.author || "");
  const [blockers, setBlockers] = useState(prevReport?.blockers || "");
  const [notes, setNotes] = useState(prevReport?.notes || "");
  const [notify, setNotify] = useState(true);
  const [busy, setBusy] = useState(false);

  function importFromNexus(): void {
    const raw = nexusText.trim();
    if (!raw) {
      toast.show({ label: "Pega primero el texto del reporte de Nexus.", variant: "warning" });
      return;
    }
    const parsed = parseNexusReport(raw);
    const totalTasks = parsed.done.length + parsed.doing.length;
    if (totalTasks === 0 && !parsed.blockers && !parsed.notes) {
      toast.show({
        label: "No encontré tareas en el texto. Verifica que tenga «Tareas realizadas:».",
        variant: "warning",
      });
      return;
    }
    if (parsed.day) setDay(parsed.day);
    if (parsed.author) setAuthor(parsed.author);
    if (parsed.blockers) setBlockers(parsed.blockers);
    if (parsed.notes) setNotes(parsed.notes);
    if (parsed.author || parsed.blockers || parsed.notes) setNotesOpen(true);

    if (totalTasks > 0) {
      const baseId = Date.now();
      const importedLines: ReportLineDraft[] = [
        ...parsed.done.map((t, i) => ({
          id: baseId + i,
          title: t,
          status: "done" as const,
          minutes: "",
        })),
        ...parsed.doing.map((t, i) => ({
          id: baseId + 1000 + i,
          title: t,
          status: "doing" as const,
          minutes: "",
        })),
      ];
      setLines(importedLines);
    }
    setNexusText("");
    setNexusOpen(false);
    toast.show({
      label: `Nexus cargado: ${parsed.done.length} hechas${parsed.doing.length ? ` · ${parsed.doing.length} en curso` : ""}`,
      variant: "success",
    });
  }

  function updateLine(id: number, patch: Partial<ReportLineDraft>): void {
    setLines((prev) => prev.map((l) => (l.id === id ? { ...l, ...patch } : l)));
  }

  function addLine(): void {
    setLines((prev) => [
      ...prev,
      { id: Date.now() + prev.length, title: "", status: "done", minutes: "" },
    ]);
  }

  function removeLine(id: number): void {
    setLines((prev) =>
      prev.length > 1
        ? prev.filter((l) => l.id !== id)
        : [{ id: Date.now(), title: "", status: "done", minutes: "" }]
    );
  }

  async function save(): Promise<void> {
    const filled = lines.filter((l) => l.title.trim());
    const hasNotes = Boolean(author.trim() || blockers.trim() || notes.trim());
    if (filled.length === 0 && !hasNotes) {
      toast.show({ label: "Escribe al menos una tarea o una nota del día.", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      await saveReportDay({
        day,
        lines: filled.map((l) => ({
          title: l.title.trim(),
          status: l.status,
          minutes: Number(l.minutes) || null,
        })),
        author,
        blockers,
        notes,
        notify,
      });
      toast.show({
        label:
          filled.length > 0
            ? `${filled.length} ${filled.length === 1 ? "tarea añadida" : "tareas añadidas"} al reporte`
            : "Notas del día guardadas",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se publicó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Reporte diario"
      title="Reporte del día"
      subtitle="Toca el círculo de cada línea para alternar Hecha, En curso o Planificada."
      footer={
        <>
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Publicando…" : "Publicar reporte"}
            icon="checkmark-done-outline"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <CollapsibleSection
        open={nexusOpen}
        onToggle={() => setNexusOpen((v) => !v)}
        title="Pegar reporte de Nexus"
        icon="clipboard-outline"
        badge={<Tone label="Auto" tone="accent" />}
      >
        <View className="gap-2.5">
          <FieldBox
            label="Texto copiado de Nexus"
            value={nexusText}
            onChangeText={setNexusText}
            multiline
            placeholder={
              "Reporte diario\nFecha: 2026-11-29\nTareas realizadas:\n- Diseño de carrusel\nPendientes:\n- Editar reel"
            }
          />
          <View className="self-start">
            <PillButton
              label="Analizar y cargar líneas"
              icon="sparkles-outline"
              size="sm"
              onPress={importFromNexus}
            />
          </View>
        </View>
      </CollapsibleSection>

      <DateField
        label="Día del reporte"
        value={day}
        onChange={setDay}
        presets={[
          { label: "Ayer", iso: addDaysIso(todayIso(), -1) },
          { label: "Hoy", iso: todayIso() },
          { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
        ]}
      />

      {existingWork.length > 0 ? (
        <View className="gap-1.5">
          <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
            Ya registrado este día ({existingWork.length})
          </Text>
          {existingWork.map((w) => {
            const st =
              WORK_STATUS_STYLE[(w.status as ReportLineDraft["status"]) || "done"] ||
              WORK_STATUS_STYLE.done;
            return (
              <ScalePressable
                key={w.id}
                onPress={() => void cycleWorkStatus(w.id)}
                className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2"
              >
                <View
                  style={{ backgroundColor: hexWithAlpha(st.color, 0.16) }}
                  className="h-7 w-7 items-center justify-center rounded-full"
                >
                  <PortalIcon name={st.icon} size={13.5} color={st.color} />
                </View>
                <Text className="min-w-0 flex-1 text-[13px] text-foreground" numberOfLines={1}>
                  {w.title}
                </Text>
                <Text className="text-[11px] text-muted">{st.label}</Text>
              </ScalePressable>
            );
          })}
        </View>
      ) : null}

      <FormCard
        title="Líneas nuevas"
        icon="list-outline"
        badge={<Tone label={`${lines.length}`} tone="accent" />}
      >
        <View className="gap-3">
          {lines.map((l, idx) => (
            <View key={l.id} className="gap-2.5 rounded-2xl border border-border bg-surface p-3">
              <View className="flex-row items-center justify-between gap-2">
                <Text className="text-[11.5px] font-bold uppercase tracking-[0.6px] text-muted">
                  Tarea {idx + 1}
                </Text>
                <View className="flex-row items-center gap-2">
                  <NumberStepper
                    value={Number(l.minutes) || 0}
                    onChange={(n) => updateLine(l.id, { minutes: n ? String(n) : "" })}
                    min={0}
                    max={300}
                    step={15}
                    size="sm"
                    formatValue={(n) => (n === 0 ? "—" : durLabel(n))}
                  />
                  <ScalePressable
                    onPress={() => removeLine(l.id)}
                    hitSlop={6}
                    className="h-7 w-7 items-center justify-center rounded-full bg-surface-secondary"
                  >
                    <PortalIcon name="xmark" size={13} color={muted} />
                  </ScalePressable>
                </View>
              </View>
              <FieldBox
                value={l.title}
                onChangeText={(v) => updateLine(l.id, { title: v })}
                placeholder="Qué hiciste…"
              />
              <StatusStepper
                compact
                steps={WORK_STATUS_STEPS}
                value={l.status}
                onChange={(next) => updateLine(l.id, { status: next as ReportLineDraft["status"] })}
              />
            </View>
          ))}

          <View className="self-start">
            <PillButton
              label="Añadir otra línea"
              icon="add"
              size="sm"
              variant="secondary"
              onPress={addLine}
            />
          </View>
        </View>
      </FormCard>

      <CollapsibleSection
        open={notesOpen}
        onToggle={() => setNotesOpen((v) => !v)}
        title="Notas del día (bloqueos y observaciones)"
        icon="document-text-outline"
      >
        <View className="gap-3">
          <FieldBox
            label="Quién lo manda"
            value={author}
            onChangeText={setAuthor}
            placeholder="Opcional"
          />
          <FieldBox
            label="Dificultades o bloqueos"
            value={blockers}
            onChangeText={setBlockers}
            multiline
            placeholder="Algo pendiente que frena el avance…"
          />
          <FieldBox
            label="Observaciones o sugerencias"
            value={notes}
            onChangeText={setNotes}
            multiline
            placeholder="El cliente las verá debajo del reporte de este día."
          />
        </View>
      </CollapsibleSection>

      <SwitchRow
        label="Avisar al teléfono"
        description="Un solo aviso con lo hecho ese día."
        value={notify}
        onChange={setNotify}
      />
    </Hoja>
  );
}

/* ── 4. Publicación de calendario (portal_content) ──────────────────────── */

const CHANNEL_OPTIONS = [
  { id: "instagram", label: "Instagram", color: "#e1306c" },
  { id: "facebook", label: "Facebook", color: "#1877f2" },
  { id: "tiktok", label: "TikTok", color: "#25c2d9" },
  { id: "youtube", label: "YouTube", color: "#ff2d2d" },
  { id: "linkedin", label: "LinkedIn", color: "#0a66c2" },
  { id: "web", label: "Web", color: "#00b8d4" },
  { id: "email", label: "Correo", color: "#ff9800" },
];

const FORMAT_OPTIONS: {
  id: string;
  label: string;
  description: string;
  icon: IoniconName;
  color: string;
}[] = [
  {
    id: "reel",
    label: "Reel",
    description: "Vídeo vertical corto (9:16)",
    icon: "videocam-outline",
    color: "#e1306c",
  },
  {
    id: "post",
    label: "Post estático",
    description: "Diseño gráfico o fotografía",
    icon: "image-outline",
    color: "#00b8d4",
  },
  {
    id: "carrusel",
    label: "Carrusel",
    description: "Varias diapositivas deslizables",
    icon: "albums-outline",
    color: "#387aff",
  },
  {
    id: "historia",
    label: "Historia",
    description: "Secuencia rápida de 24 h",
    icon: "sparkles-outline",
    color: "#ff9800",
  },
  {
    id: "video",
    label: "Vídeo largo",
    description: "YouTube o formato horizontal",
    icon: "play-circle-outline",
    color: "#ff3b30",
  },
  {
    id: "articulo",
    label: "Artículo / Blog",
    description: "Contenido escrito con SEO",
    icon: "document-text-outline",
    color: "#34c759",
  },
  {
    id: "otro",
    label: "Otro formato",
    description: "Formato especial o campaña",
    icon: "ellipsis-horizontal-circle-outline",
    color: "#8e8e93",
  },
];

const CONTENT_STATUS_STEPS: { id: string; label: string; color: string; icon: IoniconName }[] = [
  { id: "idea", label: "Idea", color: "#8e8e93", icon: "bulb-outline" },
  { id: "production", label: "Producción", color: "#ff9800", icon: "color-palette-outline" },
  { id: "review", label: "Revisión", color: "#00b8d4", icon: "eye-outline" },
  { id: "approved", label: "Aprobado", color: "#34c759", icon: "checkmark" },
  { id: "scheduled", label: "Programado", color: "#387aff", icon: "calendar-outline" },
  { id: "published", label: "Publicado", color: "#9c27b0", icon: "rocket-outline" },
];

const FUNNEL_OPTIONS: {
  id: string;
  label: string;
  description: string;
  color: string;
  icon: IoniconName;
}[] = [
  {
    id: "atraccion",
    label: "Atracción",
    description: "Llevar audiencia nueva al perfil",
    color: "#22c9a6",
    icon: "magnet-outline",
  },
  {
    id: "autoridad",
    label: "Autoridad",
    description: "Educar y demostrar experiencia",
    color: "#387aff",
    icon: "ribbon-outline",
  },
  {
    id: "conversion",
    label: "Conversión",
    description: "Generar mensajes, leads o ventas",
    color: "#ff9800",
    icon: "cash-outline",
  },
  {
    id: "comunidad",
    label: "Comunidad",
    description: "Fidelizar y conversar con clientes",
    color: "#9c27b0",
    icon: "heart-outline",
  },
];

const VIDEO_DURATIONS = ["15 s", "20 s", "30 s", "45 s", "60 s", "90 s"];

function ContentFormHoja({
  content,
  preDate,
}: {
  content?: PortalContent | null;
  preDate?: string;
}): JSX.Element {
  const { closeOverlay, createContent, removeContent, studio } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");

  const prod0 = (content?.production || {}) as {
    headline?: string;
    design_notes?: string;
    slides?: string[];
    frames?: string[];
    outline?: string;
    keyword?: string;
  };
  const initialChannels = content?.channels?.length
    ? content.channels
    : content?.channel
      ? [content.channel]
      : ["instagram"];

  const [title, setTitle] = useState(content?.title || "");
  const [date, setDate] = useState(
    content?.date || preDate || addDaysIso(todayIso(), studio ? 1 : 3)
  );
  const [time, setTime] = useState(content?.time?.slice(0, 5) || "18:00");
  const [channels, setChannels] = useState<string[]>(initialChannels);
  const [format, setFormat] = useState(content?.format || (studio ? "reel" : "post"));
  const [status, setStatus] = useState(content?.status || (studio ? "review" : "idea"));

  // Estrategia
  const [strategyOpen, setStrategyOpen] = useState(
    Boolean(
      content?.funnel || content?.pillar || content?.campaign || content?.objective || content?.cta
    )
  );
  const [funnel, setFunnel] = useState(content?.funnel || "");
  const [pillar, setPillar] = useState(content?.pillar || "");
  const [campaign, setCampaign] = useState(content?.campaign || "");
  const [objective, setObjective] = useState(content?.objective || "");
  const [cta, setCta] = useState(content?.cta || "");

  // Texto
  const [caption, setCaption] = useState(content?.caption || "");
  const [hashtags, setHashtags] = useState(content?.hashtags || "");

  // Producción dinámica según formato
  const [prodOpen, setProdOpen] = useState(
    Boolean(
      content?.script ||
      prod0.headline ||
      prod0.design_notes ||
      prod0.slides?.length ||
      prod0.frames?.length ||
      prod0.outline
    )
  );
  const [headline, setHeadline] = useState(prod0.headline || "");
  const [designNotes, setDesignNotes] = useState(prod0.design_notes || "");
  const [slides, setSlides] = useState<string[]>(prod0.slides || prod0.frames || []);
  const [script, setScript] = useState(content?.script || "");
  const [duration, setDuration] = useState(content?.duration || "");
  const [outline, setOutline] = useState(prod0.outline || "");
  const [keyword, setKeyword] = useState(prod0.keyword || "");
  const [notes, setNotes] = useState(content?.notes || "");

  // Material y referencias
  const [refs, setRefs] = useState<{ url: string; label: string }[]>(
    (content?.refs ?? []).map((r) => ({ url: r.url, label: r.label || hostOfUrl(r.url) }))
  );
  const [refInput, setRefInput] = useState("");
  const [link, setLink] = useState(content?.link || "");
  const [notify, setNotify] = useState(studio && !content);
  const [busy, setBusy] = useState(false);

  const {
    custom: customContentTpls,
    saveCustom: saveContentTpl,
    removeCustom: removeContentTpl,
  } = useCustomTemplates<{
    title: string;
    channels: string[];
    format: string;
    funnel: string;
    duration?: string;
    script?: string;
    slides?: string[];
    cta?: string;
  }>("content");

  function applyContentTemplate(tpl: {
    title: string;
    channels: string[];
    format: string;
    funnel: string;
    duration?: string;
    script?: string;
    slides?: string[];
    cta?: string;
  }): void {
    setTitle(tpl.title);
    if (tpl.channels?.length) setChannels(tpl.channels);
    if (tpl.format) setFormat(tpl.format);
    if (tpl.funnel) {
      setFunnel(tpl.funnel);
      setStrategyOpen(true);
    }
    if (tpl.cta) {
      setCta(tpl.cta);
      setStrategyOpen(true);
    }
    if (tpl.duration) setDuration(tpl.duration);
    if (tpl.script) {
      setScript(tpl.script);
      setProdOpen(true);
    }
    if (tpl.slides?.length) {
      setSlides(tpl.slides);
      setProdOpen(true);
    }
    toast.show({ label: "Plantilla aplicada", variant: "default" });
  }

  const isVideo = format === "reel" || format === "video";
  const isSlides = format === "carrusel" || format === "historia";
  const isDesign = format === "post";
  const isArticle = format === "articulo";

  function addRef(): void {
    const clean = refInput.trim();
    if (!isValidUrl(clean)) {
      toast.show({ label: "Pega un enlace que empiece por https://", variant: "warning" });
      return;
    }
    setRefs((prev) => [...prev, { url: clean, label: hostOfUrl(clean) }]);
    setRefInput("");
  }

  async function save(): Promise<void> {
    if (!title.trim()) {
      toast.show({ label: "Ponle un título a la publicación.", variant: "warning" });
      return;
    }
    if (channels.length === 0) {
      toast.show({ label: "Elige al menos una red.", variant: "warning" });
      return;
    }
    if (link.trim() && !isValidUrl(link)) {
      toast.show({ label: "El enlace de la pieza debe empezar por https://", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      const production: Record<string, unknown> = {};
      if (headline.trim()) production.headline = headline.trim();
      if (designNotes.trim()) production.design_notes = designNotes.trim();
      const cleanSlides = slides.map((s) => s.trim()).filter(Boolean);
      if (format === "carrusel" && cleanSlides.length > 0) production.slides = cleanSlides;
      if (format === "historia" && cleanSlides.length > 0) production.frames = cleanSlides;
      if (outline.trim()) production.outline = outline.trim();
      if (keyword.trim()) production.keyword = keyword.trim();

      const allRefs = [...refs];
      if (!studio && refInput.trim() && isValidUrl(refInput)) {
        allRefs.push({ url: refInput.trim(), label: hostOfUrl(refInput.trim()) });
      }

      await createContent({
        id: content?.id,
        title,
        date: date || todayIso(),
        time,
        channel: channels[0],
        channels,
        format,
        status: studio ? status : "idea",
        funnel: funnel || undefined,
        pillar: pillar || undefined,
        campaign: campaign || undefined,
        objective: objective || undefined,
        cta: cta || undefined,
        caption: caption || undefined,
        hashtags: hashtags || undefined,
        script: script || undefined,
        duration: duration || undefined,
        notes: notes || undefined,
        link: link.trim() || undefined,
        refs: allRefs.length > 0 ? allRefs : undefined,
        production: Object.keys(production).length > 0 ? production : undefined,
        notify: studio ? notify : false,
      });
      toast.show({
        label: content
          ? "Publicación actualizada"
          : studio
            ? "Publicación añadida al calendario"
            : "Idea enviada al estudio",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Calendario de contenido"
      title={content ? "Editar publicación" : studio ? "Nueva publicación" : "Proponer publicación"}
      subtitle={
        studio
          ? "Ficha completa para el calendario del cliente."
          : "Le llega al estudio como idea para prepararla y enviártela a revisar."
      }
      footer={
        <>
          {studio && content?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Borrar esta publicación?",
                  message: `«${content.title}» se eliminará del calendario.`,
                  confirmLabel: "Borrar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removeContent(content.id);
                      toast.show({ label: "Publicación borrada", variant: "default" });
                      closeOverlay();
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : content ? "Guardar" : studio ? "Añadir" : "Proponer"}
            icon="calendar-outline"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      {studio && !content ? (
        <View className="gap-1.5">
          <View className="flex-row items-center justify-between">
            <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
              Plantillas rápidas
            </Text>
            {title.trim() ? (
              <ScalePressable
                onPress={async () => {
                  const cleanName = title
                    .trim()
                    .replace(/^(reel|post|carrusel|historia|v[ií]deo)\s*:\s*/i, "");
                  await saveContentTpl(cleanName || title.trim(), {
                    title: title.trim(),
                    channels,
                    format,
                    funnel,
                    duration: duration || undefined,
                    script: script.trim() || undefined,
                    slides: slides.filter((s) => s.trim()),
                    cta: cta.trim() || undefined,
                  });
                  toast.show({ label: "Plantilla guardada", variant: "success" });
                }}
                scaleTo={0.96}
              >
                <Text className="text-[11.5px] font-semibold text-accent">+ Guardar esta</Text>
              </ScalePressable>
            ) : null}
          </View>
          <HorizontalScrollShadow surface="surface" size={24}>
            <View className="flex-row gap-1.5">
              {[...customContentTpls, ...BUILTIN_CONTENT_TEMPLATES].map((tpl) => (
                <View key={tpl.id} className="flex-row items-center">
                  <TagPill
                    label={tpl.name}
                    active={title === tpl.data.title}
                    onPress={() => applyContentTemplate(tpl.data)}
                  />
                  {!tpl.builtin ? (
                    <ScalePressable
                      onPress={() => void removeContentTpl(tpl.id)}
                      hitSlop={6}
                      className="-ml-1 mr-1 h-5 w-5 items-center justify-center rounded-full bg-surface-secondary"
                    >
                      <PortalIcon name="xmark" size={10} color="#8e8e93" />
                    </ScalePressable>
                  ) : null}
                </View>
              ))}
            </View>
          </HorizontalScrollShadow>
        </View>
      ) : null}

      <FormCard title="Lo básico y programación" icon="calendar-outline">
        <FieldBox
          label="Título"
          value={title}
          onChangeText={setTitle}
          placeholder="Reel: así preparamos tu pedido"
        />
        <DateField
          label={studio ? "Día de publicación" : "¿Para cuándo te gustaría?"}
          value={date}
          onChange={setDate}
          presets={[
            { label: "Hoy", iso: todayIso() },
            { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
            { label: "+3 días", iso: addDaysIso(todayIso(), 3) },
            { label: "1 semana", iso: addDaysIso(todayIso(), 7) },
          ]}
        />
        <TimeQuickPicker
          label="Hora de publicación"
          value={time}
          onChange={setTime}
          presets={["09:00", "12:00", "15:00", "18:00", "20:00", "21:00"]}
        />
        <ChipGroup
          label="Redes"
          description="Puedes elegir varias redes para la misma pieza."
          multiple
          options={studio ? CHANNEL_OPTIONS : CHANNEL_OPTIONS.slice(0, 5)}
          value={channels}
          onChange={(v) => setChannels(Array.isArray(v) ? v : [v])}
        />
        <DropdownSelect
          label="Formato"
          options={FORMAT_OPTIONS}
          value={format}
          onChange={setFormat}
        />
      </FormCard>

      {studio ? (
        <>
          <FormCard title="Etapa de producción" icon="git-branch-outline">
            <StatusStepper
              scrollable
              label="Estado actual"
              steps={CONTENT_STATUS_STEPS}
              value={status}
              onChange={setStatus}
            />
            <Text className="text-[11px] text-muted">
              En «Revisión», el cliente recibe el botón para aprobarla o pedir cambios.
            </Text>
          </FormCard>

          <FormCard title="Copy y hashtags" icon="create-outline">
            <FieldBox
              label="Copy / Caption"
              value={caption}
              onChangeText={setCaption}
              multiline
              placeholder="El texto que acompaña la publicación…"
              hint={`${caption.length}/2200 caracteres`}
            />
            <FieldBox
              label="Hashtags"
              value={hashtags}
              onChangeText={setHashtags}
              placeholder="#marca #novedad #consejo"
            />
          </FormCard>

          <CollapsibleSection
            open={strategyOpen}
            onToggle={() => setStrategyOpen((v) => !v)}
            title="Estrategia (embudo, pilar, campaña, CTA)"
            icon="compass-outline"
          >
            <View className="gap-3">
              <DropdownSelect
                label="Embudo"
                allowEmpty
                emptyLabel="Sin embudo"
                options={FUNNEL_OPTIONS}
                value={funnel}
                onChange={setFunnel}
              />
              <FieldBox
                label="Pilar de contenido"
                value={pillar}
                onChangeText={setPillar}
                placeholder="Proceso, Educación, Promociones…"
              />
              <FieldBox
                label="Campaña"
                value={campaign}
                onChangeText={setCampaign}
                placeholder="Diciembre, Lanzamiento…"
              />
              <FieldBox
                label="Objetivo"
                value={objective}
                onChangeText={setObjective}
                multiline
                placeholder="Para qué sirve esta pieza"
              />
              <FieldBox
                label="Llamada a la acción (CTA)"
                value={cta}
                onChangeText={setCta}
                placeholder="Escríbenos por WhatsApp"
              />
            </View>
          </CollapsibleSection>

          <CollapsibleSection
            open={prodOpen}
            onToggle={() => setProdOpen((v) => !v)}
            title={
              isVideo
                ? "Grabación (guion y duración)"
                : isSlides
                  ? format === "carrusel"
                    ? "Diapositivas y diseño"
                    : "Pantallas y diseño"
                  : isArticle
                    ? "Esquema y SEO"
                    : "Producción y diseño"
            }
            icon={isVideo ? "videocam-outline" : "color-palette-outline"}
          >
            <View className="gap-3">
              {isDesign ? (
                <FieldBox
                  label="Texto principal en la pieza"
                  value={headline}
                  onChangeText={setHeadline}
                  placeholder="El titular grande de la gráfica"
                />
              ) : null}

              {isSlides ? (
                <View className="gap-2">
                  <Text className="text-[12px] font-semibold text-foreground">
                    {format === "carrusel" ? "Diapositivas" : "Pantallas"}
                  </Text>
                  {slides.map((s, idx) => (
                    <View key={idx} className="flex-row items-start gap-2">
                      <View className="mt-2 h-6 w-6 items-center justify-center rounded-full bg-surface-secondary">
                        <Text className="text-[11px] font-bold text-muted">{idx + 1}</Text>
                      </View>
                      <View className="flex-1">
                        <FieldBox
                          value={s}
                          onChangeText={(txt) =>
                            setSlides((prev) => prev.map((x, j) => (j === idx ? txt : x)))
                          }
                          placeholder={`Texto de la ${format === "carrusel" ? "diapositiva" : "pantalla"} ${idx + 1}`}
                        />
                      </View>
                      <ScalePressable
                        onPress={() => setSlides((prev) => prev.filter((_, j) => j !== idx))}
                        className="mt-2 h-7 w-7 items-center justify-center rounded-full bg-surface-secondary"
                      >
                        <PortalIcon name="xmark" size={13} color={muted} />
                      </ScalePressable>
                    </View>
                  ))}
                  <View className="self-start">
                    <PillButton
                      label={format === "carrusel" ? "Añadir diapositiva" : "Añadir pantalla"}
                      icon="add"
                      size="sm"
                      variant="secondary"
                      onPress={() => setSlides((prev) => [...prev, ""])}
                    />
                  </View>
                </View>
              ) : null}

              {isDesign || isSlides ? (
                <FieldBox
                  label="Indicaciones de diseño"
                  value={designNotes}
                  onChangeText={setDesignNotes}
                  multiline
                  placeholder="Foto o fondo, colores, composición, logo…"
                />
              ) : null}

              {isVideo ? (
                <>
                  <FieldBox
                    label="Guion"
                    value={script}
                    onChangeText={setScript}
                    multiline
                    placeholder={"0–3 s: gancho…\n3–15 s: desarrollo…"}
                  />
                  <ChipGroup
                    label="Duración estimada"
                    allowEmpty
                    options={VIDEO_DURATIONS.map((d) => ({ id: d, label: d }))}
                    value={duration}
                    onChange={(v) => setDuration(String(v))}
                  />
                  <FieldBox
                    label="Notas de grabación"
                    value={notes}
                    onChangeText={setNotes}
                    multiline
                    placeholder="Lugar, música, tono, qué debe saber el cliente…"
                  />
                </>
              ) : null}

              {isArticle ? (
                <>
                  <FieldBox
                    label="Esquema"
                    value={outline}
                    onChangeText={setOutline}
                    multiline
                    placeholder="Introducción, puntos clave, cierre…"
                  />
                  <FieldBox
                    label="Palabra clave SEO"
                    value={keyword}
                    onChangeText={setKeyword}
                    placeholder="café de especialidad en Caracas"
                  />
                </>
              ) : null}

              {format === "otro" ? (
                <FieldBox
                  label="Notas de producción"
                  value={notes}
                  onChangeText={setNotes}
                  multiline
                  placeholder="Indicaciones para producir la pieza…"
                />
              ) : null}
            </View>
          </CollapsibleSection>

          <FormSection title="Material y referencias" />
          {refs.length > 0 ? (
            <View className="gap-1.5">
              {refs.map((r, i) => (
                <View
                  key={`${r.url}-${i}`}
                  className="flex-row items-center gap-2 rounded-2xl bg-surface-secondary px-3 py-2"
                >
                  <PortalIcon name="link" size={13.5} color={muted} />
                  <Text className="min-w-0 flex-1 text-[12.5px] text-foreground" numberOfLines={1}>
                    {r.label}
                  </Text>
                  <ScalePressable
                    onPress={() => setRefs((prev) => prev.filter((_, j) => j !== i))}
                    className="h-6 w-6 items-center justify-center rounded-full bg-surface"
                  >
                    <PortalIcon name="xmark" size={12.5} color={muted} />
                  </ScalePressable>
                </View>
              ))}
            </View>
          ) : null}
          <View className="flex-row items-end gap-2">
            <View className="flex-1">
              <FieldBox
                label="Añadir enlace de referencia"
                value={refInput}
                onChangeText={setRefInput}
                placeholder="https://… (inspiración)"
                autoCapitalize="none"
                keyboardType="url"
              />
            </View>
            <PillButton label="Añadir" size="sm" variant="secondary" onPress={addRef} />
          </View>
          <FieldBox
            label="Enlace a la pieza final (Drive / Canva)"
            value={link}
            onChangeText={setLink}
            placeholder="https://…"
            autoCapitalize="none"
            keyboardType="url"
          />
          <SwitchRow
            label="Avisar al teléfono"
            description="Si está «Para revisar», le pide que la apruebe."
            value={notify}
            onChange={setNotify}
          />
        </>
      ) : (
        <>
          <FieldBox
            label="La idea"
            value={notes}
            onChangeText={setNotes}
            multiline
            placeholder="Qué se ve, qué dice, por qué ahora…"
          />
          <FieldBox
            label="Un ejemplo que te guste (opcional)"
            value={refInput}
            onChangeText={setRefInput}
            placeholder="https://…"
            autoCapitalize="none"
            keyboardType="url"
          />
        </>
      )}
    </Hoja>
  );
}

/* ── 5. Petición al cliente (portal_tasks) ──────────────────────────────── */

const EXPECTS_OPTIONS: {
  id: string;
  label: string;
  description: string;
  icon: IoniconName;
  color: string;
}[] = [
  {
    id: "file",
    label: "Un archivo",
    description: "Logo, PDF, foto o vídeo",
    icon: "document-attach-outline",
    color: "#387aff",
  },
  {
    id: "link",
    label: "Un enlace",
    description: "Carpeta de Drive, Canva o web",
    icon: "link-outline",
    color: "#00b8d4",
  },
  {
    id: "text",
    label: "Un mensaje",
    description: "Dato, acceso o respuesta escrita",
    icon: "chatbubble-outline",
    color: "#9c27b0",
  },
  {
    id: "none",
    label: "Solo márcala",
    description: "Confirmación rápida sin adjuntos",
    icon: "checkmark-circle-outline",
    color: "#34c759",
  },
  {
    id: "any",
    label: "Lo que tengas",
    description: "Mensaje, enlace o archivo",
    icon: "sparkles-outline",
    color: "#ff9800",
  },
];

const PRIORITY_SLIDER_IDS = ["low", "normal", "high"] as const;
const PRIORITY_META: Record<string, { idx: number; label: string; color: string }> = {
  low: { idx: 0, label: "Sin prisa", color: "#8e8e93" },
  normal: { idx: 1, label: "Normal", color: "#387aff" },
  high: { idx: 2, label: "Urgente", color: "#ff3b30" },
};

const TASK_STATUS_STEPS: { id: string; label: string; color: string; icon: IoniconName }[] = [
  { id: "pending", label: "Por hacer", color: "#ff9800", icon: "time-outline" },
  { id: "submitted", label: "En revisión", color: "#00b8d4", icon: "paper-plane-outline" },
  { id: "done", label: "Revisada", color: "#34c759", icon: "checkmark" },
];

function TaskFormHoja({ task }: { task?: PortalTask | null }): JSX.Element {
  const { closeOverlay, createTask, removeTask, data } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");

  const [title, setTitle] = useState(task?.title || "");
  const [description, setDescription] = useState(task?.description || "");
  const [dueDate, setDueDate] = useState(task ? task.due_date || "" : addDaysIso(todayIso(), 3));
  const [expects, setExpects] = useState(task?.expects || "file");
  const [priority, setPriority] = useState(task?.priority || "normal");
  const [status, setStatus] = useState(task?.status || "pending");
  const [notify, setNotify] = useState(false);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);
  const [askNotify, setAskNotify] = useState(false);
  const [slideReset, setSlideReset] = useState(0);

  const {
    custom: customTaskTpls,
    saveCustom: saveTaskTpl,
    removeCustom: removeTaskTpl,
  } = useCustomTemplates<{
    title: string;
    description: string;
    expects: string;
    priority: string;
  }>("task");

  function applyTaskTemplate(tpl: {
    title: string;
    description: string;
    expects: string;
    priority: string;
  }): void {
    setTitle(tpl.title);
    setDescription(tpl.description || "");
    setExpects(tpl.expects || "file");
    setPriority(tpl.priority || "normal");
    toast.show({ label: "Plantilla aplicada", variant: "default" });
  }

  async function save(opts: { notify: boolean; due?: string }): Promise<void> {
    if (!title.trim()) {
      toast.show({ label: "Escribe qué necesitas del cliente.", variant: "warning" });
      setStep(0);
      setSlideReset((n) => n + 1);
      return;
    }
    setBusy(true);
    try {
      const due = opts.due ?? dueDate;
      await createTask({
        id: task?.id,
        title,
        description,
        due_date: due || undefined,
        expects,
        priority,
        status,
        notify: opts.notify,
      });
      const who = data?.client.name || "el cliente";
      toast.show({
        label: task
          ? "Petición actualizada"
          : opts.notify
            ? `Petición enviada: ${who} ya tiene el aviso`
            : "Petición creada sin avisar",
        description: !task && due ? `Vence el ${formatShortDate(due)}` : undefined,
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      setSlideReset((n) => n + 1);
    } finally {
      setBusy(false);
    }
  }

  const expectsMeta = EXPECTS_OPTIONS.find((o) => o.id === expects) || EXPECTS_OPTIONS[0];
  const prio = PRIORITY_META[priority] || PRIORITY_META.normal;
  const fallbackDue = addDaysIso(todayIso(), 1);

  const steps: FlowStep[] = [
    {
      id: "que",
      title: "La solicitud",
      icon: "file-tray-outline",
      canContinue: title.trim().length > 0,
      hint: "Escribe qué necesitas",
      content: (
        <>
          {!task ? (
            <View className="gap-1.5">
              <View className="flex-row items-center justify-between">
                <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                  Plantillas rápidas
                </Text>
                {title.trim() ? (
                  <ScalePressable
                    onPress={async () => {
                      await saveTaskTpl(title.trim(), {
                        title: title.trim(),
                        description: description.trim(),
                        expects,
                        priority,
                      });
                      toast.show({ label: "Plantilla guardada", variant: "success" });
                    }}
                    scaleTo={0.96}
                  >
                    <Text className="text-[11.5px] font-semibold text-accent">+ Guardar esta</Text>
                  </ScalePressable>
                ) : null}
              </View>
              <HorizontalScrollShadow surface="surface" size={24}>
                <View className="flex-row gap-1.5">
                  {[...customTaskTpls, ...BUILTIN_TASK_TEMPLATES].map((tpl) => (
                    <View key={tpl.id} className="flex-row items-center">
                      <TagPill
                        label={tpl.name}
                        active={title === tpl.data.title}
                        onPress={() => applyTaskTemplate(tpl.data)}
                      />
                      {!tpl.builtin ? (
                        <ScalePressable
                          onPress={() => void removeTaskTpl(tpl.id)}
                          hitSlop={6}
                          accessibilityLabel={`Quitar plantilla ${tpl.name}`}
                          className="-ml-1 mr-1 h-5 w-5 items-center justify-center rounded-full bg-surface-secondary"
                        >
                          <PortalIcon name="xmark" size={10} color={muted} />
                        </ScalePressable>
                      ) : null}
                    </View>
                  ))}
                </View>
              </HorizontalScrollShadow>
            </View>
          ) : null}
          <FieldBox
            label="Qué necesitas"
            value={title}
            onChangeText={setTitle}
            placeholder="Mándanos el logo en vectorial"
          />
          <FieldBox
            label="Detalles e instrucciones"
            value={description}
            onChangeText={setDescription}
            multiline
            placeholder="Formato exacto, resolución, ejemplos o dónde encontrarlo…"
          />
          <DropdownSelect
            label="Cómo te lo manda"
            options={EXPECTS_OPTIONS}
            value={expects}
            onChange={setExpects}
          />
        </>
      ),
    },
    {
      id: "plazo",
      title: "Plazo y prioridad",
      icon: "flame-outline",
      content: (
        <>
          <DateField
            label="Para cuándo"
            value={dueDate}
            onChange={setDueDate}
            allowEmpty
            presets={[
              { label: "Hoy", iso: todayIso() },
              { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
              { label: "+3 días", iso: addDaysIso(todayIso(), 3) },
              { label: "1 semana", iso: addDaysIso(todayIso(), 7) },
            ]}
          />
          <HeroSlider
            label="Prioridad"
            value={prio.idx}
            onChange={(idx) => setPriority(PRIORITY_SLIDER_IDS[Math.round(idx)] || "normal")}
            min={0}
            max={2}
            step={1}
            discreteHaptics
            color={prio.color}
            formatValue={(idx) =>
              PRIORITY_META[PRIORITY_SLIDER_IDS[Math.round(idx)] || "normal"].label
            }
            ticks={[
              { value: 0, label: "Sin prisa" },
              { value: 1, label: "Normal" },
              { value: 2, label: "Urgente" },
            ]}
          />
          {task ? (
            <StatusStepper
              label="Estado"
              steps={TASK_STATUS_STEPS}
              value={status}
              onChange={setStatus}
            />
          ) : null}
        </>
      ),
    },
    {
      id: "revisar",
      title: task ? "Revisar y guardar" : "Revisar y pedir",
      icon: "paper-plane-outline",
      content: (
        <>
          <View className="gap-2.5 rounded-2xl border border-border bg-surface-secondary p-3.5">
            <Text className="text-[15px] font-bold text-foreground" numberOfLines={3}>
              {title.trim() || "Sin título"}
            </Text>
            {description.trim() ? (
              <Text className="text-[12.5px] leading-[18px] text-muted" numberOfLines={4}>
                {description.trim()}
              </Text>
            ) : null}
            <View className="flex-row flex-wrap gap-1.5">
              <View className="flex-row items-center gap-1 rounded-full bg-surface px-2.5 py-1">
                <PortalIcon name={expectsMeta.icon} size={12} color={expectsMeta.color} />
                <Text className="text-[11.5px] font-semibold text-foreground">
                  {expectsMeta.label}
                </Text>
              </View>
              <View className="flex-row items-center gap-1 rounded-full bg-surface px-2.5 py-1">
                <PortalIcon name="calendar" size={12} color={muted} />
                <Text className="text-[11.5px] font-semibold text-foreground">
                  {dueDate ? `Vence ${formatShortDate(dueDate)}` : "Sin fecha"}
                </Text>
              </View>
              <View
                style={{ backgroundColor: hexWithAlpha(prio.color, 0.14) }}
                className="flex-row items-center gap-1 rounded-full px-2.5 py-1"
              >
                <PortalIcon name="flame" size={12} color={prio.color} />
                <Text style={{ color: prio.color }} className="text-[11.5px] font-semibold">
                  {prio.label}
                </Text>
              </View>
            </View>
          </View>
          {task ? (
            <SwitchRow
              label="Avisar al teléfono"
              description="Le llega de nuevo la notificación con los cambios."
              icon="bell"
              value={notify}
              onChange={setNotify}
            />
          ) : (
            <Text className="px-1 text-[12px] leading-[17px] text-muted">
              Desliza para pedirlo; luego eliges si le avisamos ahora, si queda con recordatorio en
              su cronograma o si solo aparece en su lista.
            </Text>
          )}
        </>
      ),
    },
  ];

  const finalAction = task ? (
    <View className="w-full flex-row items-center gap-2">
      {task.id ? (
        <PillButton
          icon="trash-bin"
          variant="danger-soft"
          accessibilityLabel="Borrar petición"
          disabled={busy}
          onPress={() =>
            confirmAction({
              title: "¿Borrar esta petición?",
              message: `«${task.title}» dejará de aparecer en el portal.`,
              confirmLabel: "Borrar",
              onConfirm: async () => {
                setBusy(true);
                try {
                  await removeTask(task.id);
                  toast.show({ label: "Petición borrada", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            })
          }
        />
      ) : null}
      <View className="flex-1">
        <PillButton
          label={busy ? "Guardando…" : "Guardar cambios"}
          icon="check"
          disabled={busy}
          onPress={() => void save({ notify })}
        />
      </View>
    </View>
  ) : (
    <ChoicePopover
      isOpen={askNotify}
      onOpenChange={(open) => {
        setAskNotify(open);
        // Cerró sin elegir (fondo o atrás): el deslizador vuelve al inicio.
        if (!open) setSlideReset((n) => n + 1);
      }}
      title="¿Cómo le avisamos?"
      description={`${data?.client.name || "El cliente"} verá la petición en su portal.`}
      choices={[
        {
          id: "now",
          label: "Avisar ahora",
          description: "Le llega una notificación al teléfono en este momento.",
          icon: "bell",
        },
        {
          id: "agenda",
          label: "Avisar y dejar en su cronograma",
          description: `Aviso ahora y recordatorio la mañana del ${formatShortDate(dueDate || fallbackDue)}.`,
          icon: "calendar",
          color: "#ff9800",
        },
        {
          id: "silent",
          label: "Crear sin avisar",
          description: "La verá la próxima vez que abra su portal.",
          icon: "bell-slash",
          color: "#8e8e93",
        },
      ]}
      onChoose={(id) => {
        setAskNotify(false);
        if (id === "silent") void save({ notify: false });
        else if (id === "agenda") void save({ notify: true, due: dueDate || fallbackDue });
        else void save({ notify: true });
      }}
    >
      <SlideButton
        label="Desliza para pedir"
        completedLabel="Elige cómo avisar"
        icon="paper-plane"
        variant="accent"
        isLoading={busy}
        resetKey={slideReset}
        onComplete={() => setAskNotify(true)}
      />
    </ChoicePopover>
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Peticiones"
      title={task ? "Editar petición" : "Pedirle algo al cliente"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      finalAction={finalAction}
    />
  );
}

/* ── 6. Recurso (portal_resources) ──────────────────────────────────────── */

const RESOURCE_KIND_OPTIONS: {
  id: string;
  label: string;
  description: string;
  color: string;
  icon: IoniconName;
}[] = [
  {
    id: "link",
    label: "Enlace",
    description: "Web, carpeta Drive, Canva o Notion",
    color: "#387aff",
    icon: "link-outline",
  },
  {
    id: "doc",
    label: "Documento",
    description: "PDF, manual de marca o presentación",
    color: "#ff9800",
    icon: "document-text-outline",
  },
  {
    id: "video",
    label: "Vídeo",
    description: "YouTube, Vimeo, Loom o reel",
    color: "#ff3b30",
    icon: "play-circle-outline",
  },
  {
    id: "image",
    label: "Imágenes",
    description: "Galería de fotos o recursos gráficos",
    color: "#9c27b0",
    icon: "image-outline",
  },
  {
    id: "file",
    label: "Archivo",
    description: "Plantilla, ZIP o descargable",
    color: "#34c759",
    icon: "attach-outline",
  },
];

const RESOURCE_CAT_OPTIONS: { id: string; label: string; icon: IoniconName; color: string }[] = [
  { id: "Marca", label: "Marca", icon: "color-palette-outline", color: "#e1306c" },
  { id: "Guías", label: "Guías", icon: "book-outline", color: "#00b8d4" },
  { id: "Diseño", label: "Diseño", icon: "brush-outline", color: "#9c27b0" },
  { id: "Fotos", label: "Fotos", icon: "camera-outline", color: "#ff9800" },
  { id: "Vídeos", label: "Vídeos", icon: "videocam-outline", color: "#ff3b30" },
  { id: "Accesos", label: "Accesos", icon: "key-outline", color: "#34c759" },
  { id: "Contratos", label: "Contratos", icon: "document-outline", color: "#387aff" },
  { id: "Web", label: "Web", icon: "globe-outline", color: "#00b8d4" },
  { id: "General", label: "General", icon: "folder-outline", color: "#8e8e93" },
];

function ResourceFormHoja({ resource }: { resource?: PortalResource | null }): JSX.Element {
  const { closeOverlay, createResource, removeResource, studio } = usePortal();
  const { toast } = useToast();

  const [url, setUrl] = useState(resource?.url || "");
  const [title, setTitle] = useState(resource?.title || "");
  const [kind, setKind] = useState(resource?.kind || "link");
  const [category, setCategory] = useState(
    resource?.category || (studio ? "Marca" : "Del cliente")
  );
  const [description, setDescription] = useState(resource?.description || "");
  const [notify, setNotify] = useState(studio && !resource);
  const [busy, setBusy] = useState(false);

  function onUrlChange(next: string): void {
    setUrl(next);
    if (/youtu|vimeo|loom/i.test(next)) setKind("video");
    else if (/\.pdf($|\?)|docs\.google/i.test(next)) setKind("doc");
    else if (/\.(png|jpe?g|webp|svg)($|\?)/i.test(next)) setKind("image");
  }

  async function save(): Promise<void> {
    const cleanUrl = url.trim();
    if (!resource?.storage_path && (!cleanUrl || !isValidUrl(cleanUrl))) {
      toast.show({ label: "Pega un enlace válido que empiece por https://", variant: "warning" });
      return;
    }
    const finalTitle = title.trim() || (cleanUrl ? hostOfUrl(cleanUrl) : "Recurso");
    setBusy(true);
    try {
      await createResource({
        id: resource?.id,
        title: finalTitle,
        kind,
        category: category.trim() || "General",
        url: cleanUrl || undefined,
        description: description.trim() || undefined,
        notify,
      });
      toast.show({
        label: resource ? "Recurso actualizado" : "Recurso añadido",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Recursos y docs"
      title={resource ? "Editar recurso" : "Añadir recurso"}
      subtitle="Carpetas de Drive, guías de marca, documentos o enlaces útiles."
      footer={
        <>
          {studio && resource?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Borrar este recurso?",
                  message: `«${resource.title}» dejará de aparecer en Recursos.`,
                  confirmLabel: "Borrar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removeResource(resource.id);
                      toast.show({ label: "Recurso borrado", variant: "default" });
                      closeOverlay();
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar"}
            icon="folder-outline"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FormCard title="Enlace y clasificación" icon="folder-outline">
        <FieldBox
          label="Enlace (URL)"
          value={url}
          onChangeText={onUrlChange}
          placeholder="https://drive.google.com/…"
          autoCapitalize="none"
          keyboardType="url"
          hint="Detecta automáticamente si es Vídeo, Documento o Imagen."
        />
        <FieldBox
          label="Título"
          value={title}
          onChangeText={setTitle}
          placeholder="Manual de marca, carpeta de fotos…"
        />
        <DropdownSelect
          label="Tipo de recurso"
          options={RESOURCE_KIND_OPTIONS}
          value={kind}
          onChange={setKind}
        />
        <DropdownSelect
          label="Categoría"
          options={RESOURCE_CAT_OPTIONS}
          value={RESOURCE_CAT_OPTIONS.some((c) => c.id === category) ? category : "General"}
          onChange={setCategory}
        />
        <FieldBox
          label="Etiqueta personalizada (opcional)"
          value={category}
          onChangeText={setCategory}
          placeholder="Marca, Guías, Accesos…"
        />
      </FormCard>

      <FormCard title="Descripción y aviso" icon="document-text-outline">
        <FieldBox
          label="Descripción (opcional)"
          value={description}
          onChangeText={setDescription}
          multiline
          placeholder="Qué contiene o instrucciones para usarlo…"
        />
        {studio ? (
          <SwitchRow
            label="Avisar al teléfono"
            description="Notifica al cliente que tiene un nuevo recurso disponible."
            value={notify}
            onChange={setNotify}
          />
        ) : null}
      </FormCard>
    </Hoja>
  );
}

/* ── 7. Lead (portal_leads) ─────────────────────────────────────────────── */

const LEAD_SOURCE_OPTIONS: {
  id: string;
  label: string;
  icon: IoniconName;
  color: string;
}[] = [
  { id: "instagram", label: "Instagram", icon: "logo-instagram", color: "#e1306c" },
  { id: "whatsapp", label: "WhatsApp", icon: "logo-whatsapp", color: "#34c759" },
  { id: "facebook", label: "Facebook", icon: "logo-facebook", color: "#1877f2" },
  { id: "tiktok", label: "TikTok", icon: "musical-notes-outline", color: "#25c2d9" },
  { id: "web", label: "Web", icon: "globe-outline", color: "#00b8d4" },
  { id: "google", label: "Google", icon: "search-outline", color: "#387aff" },
  { id: "referido", label: "Referido", icon: "people-outline", color: "#9c27b0" },
  { id: "otro", label: "Otro", icon: "ellipsis-horizontal-outline", color: "#8e8e93" },
];

const LEAD_PIPELINE_STEPS: { id: string; label: string; color: string; icon: IoniconName }[] = [
  { id: "nuevo", label: "Nuevo", color: "#387aff", icon: "sparkles-outline" },
  { id: "contactado", label: "Contactado", color: "#22c9a6", icon: "chatbubble-outline" },
  { id: "calificado", label: "Calificado", color: "#9c27b0", icon: "star-outline" },
  { id: "propuesta", label: "Propuesta", color: "#ff9800", icon: "document-text-outline" },
  { id: "ganado", label: "Ganado", color: "#34c759", icon: "trophy-outline" },
];

function LeadFormHoja({ lead }: { lead?: PortalLead | null }): JSX.Element {
  const { closeOverlay, saveLead, removeLead } = usePortal();
  const { toast } = useToast();

  const [name, setName] = useState(lead?.name || "");
  const [contact, setContact] = useState(lead?.contact || "");
  const [source, setSource] = useState(lead?.source || "instagram");
  const [stage, setStage] = useState(lead?.stage || "nuevo");
  const [value, setValue] = useState(lead?.value ? String(lead.value) : "");
  const [date, setDate] = useState(lead?.date || todayIso());
  const [campaign, setCampaign] = useState(lead?.campaign || "");
  const [notes, setNotes] = useState(lead?.notes || "");
  const [busy, setBusy] = useState(false);

  async function save(): Promise<void> {
    if (!name.trim()) {
      toast.show({ label: "Escribe el nombre del contacto o empresa.", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      await saveLead({
        id: lead?.id,
        name,
        contact,
        source,
        stage,
        value: Number(value) || undefined,
        date: date || todayIso(),
        campaign,
        notes,
      });
      toast.show({ label: lead ? "Lead actualizado" : "Lead registrado", variant: "success" });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Embudo de leads"
      title={lead ? "Editar lead" : "Nuevo lead"}
      subtitle="Registra interesados, su origen, etapa y valor estimado."
      footer={
        <>
          {lead?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Eliminar este lead?",
                  message: `«${lead.name}» se eliminará del embudo.`,
                  confirmLabel: "Eliminar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removeLead(lead.id);
                      toast.show({ label: "Lead eliminado", variant: "default" });
                      closeOverlay();
                    } catch (e) {
                      toast.show({
                        label: e instanceof Error ? e.message : "No se pudo borrar",
                        variant: "danger",
                      });
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar"}
            icon="checkmark"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FormCard title="Contacto y origen" icon="person-outline">
        <FieldBox
          label="Quién (nombre o empresa)"
          value={name}
          onChangeText={setName}
          placeholder="Ej. María Gómez · Estudio Norte"
        />
        <FieldBox
          label="Contacto"
          value={contact}
          onChangeText={setContact}
          placeholder="Teléfono, WhatsApp, correo o @usuario"
          autoCapitalize="none"
        />
        {parseContactAction(contact) ? (
          <View className="self-start">
            <PillButton
              label={`Abrir en ${parseContactAction(contact)!.label}`}
              icon={
                parseContactAction(contact)!.kind === "whatsapp"
                  ? "logo-whatsapp"
                  : parseContactAction(contact)!.kind === "instagram"
                    ? "logo-instagram"
                    : "mail-outline"
              }
              size="sm"
              variant="secondary"
              onPress={() => void Linking.openURL(parseContactAction(contact)!.url).catch(() => {})}
            />
          </View>
        ) : null}
        <DropdownSelect
          label="Llegó por (origen)"
          options={LEAD_SOURCE_OPTIONS}
          value={source}
          onChange={setSource}
        />
      </FormCard>

      <FormCard
        title="Embudo y valor"
        icon="funnel-outline"
        badge={stage === "perdido" ? <Tone label="Perdido" tone="danger" /> : undefined}
      >
        <StatusStepper
          scrollable
          label="Etapa del embudo"
          steps={LEAD_PIPELINE_STEPS}
          value={stage === "perdido" ? "nuevo" : stage}
          onChange={setStage}
        />
        <View className="flex-row items-center justify-between pt-0.5">
          <Text className="text-[11.5px] text-muted">¿Se cayó esta oportunidad?</Text>
          <TagPill
            label={stage === "perdido" ? "Marcado como perdido" : "Marcar perdido"}
            active={stage === "perdido"}
            onPress={() => setStage((s) => (s === "perdido" ? "nuevo" : "perdido"))}
          />
        </View>

        <HeroSlider
          label="Valor estimado (USD)"
          value={Math.min(5000, Number(value) || 0)}
          onChange={(v) => setValue(v > 0 ? String(v) : "")}
          min={0}
          max={5000}
          step={50}
          color="#34c759"
          formatValue={(v) => (v === 0 ? "Sin monto" : `$${v.toLocaleString("es-ES")}`)}
          ticks={[
            { value: 0, label: "$0" },
            { value: 500, label: "$500" },
            { value: 1500, label: "$1.5k" },
            { value: 3000, label: "$3k" },
            { value: 5000, label: "$5k+" },
          ]}
        />
        <FieldBox
          label="Monto exacto (USD)"
          value={value}
          onChangeText={setValue}
          placeholder="850"
          keyboardType="numeric"
        />
      </FormCard>

      <FormCard title="Fecha y seguimiento" icon="calendar-outline">
        <DateField
          label="Fecha"
          value={date}
          onChange={setDate}
          presets={[
            { label: "Hoy", iso: todayIso() },
            { label: "Ayer", iso: addDaysIso(todayIso(), -1) },
            { label: "Hace 3 días", iso: addDaysIso(todayIso(), -3) },
          ]}
        />
        <FieldBox
          label="Campaña (opcional)"
          value={campaign}
          onChangeText={setCampaign}
          placeholder="Reel de ofertas, Meta Ads Noviembre…"
        />
        <FieldBox
          label="Notas"
          value={notes}
          onChangeText={setNotes}
          multiline
          placeholder="Qué busca, presupuesto, próximo paso…"
        />
      </FormCard>
    </Hoja>
  );
}

/* ── 8. Reunión completa (Pedir cliente / Agendar estudio + enlace automático) ── */

interface SlotDraft {
  id: number;
  day: string;
  time: string;
}

const MEETING_TIME_PRESETS = [
  "09:00",
  "10:00",
  "11:00",
  "14:00",
  "15:00",
  "16:00",
  "17:00",
  "18:00",
];

function MeetingLinkCard({
  link,
  onChangeLink,
  clientName,
  topic,
}: {
  link: string;
  onChangeLink: (next: string) => void;
  clientName?: string | null;
  topic?: string | null;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const isAutoUrl = /^https:\/\/meet\.jit\.si\/schwarck-/i.test(link.trim());
  const [linkMode, setLinkMode] = useState<"auto" | "custom">(
    link.trim() && !isAutoUrl ? "custom" : "auto"
  );

  function regenerate(): void {
    const fresh = generateMeetingLink(clientName, topic);
    onChangeLink(fresh);
    setLinkMode("auto");
  }

  return (
    <View className="gap-2.5">
      <Segment
        items={[
          { id: "auto", label: "Sala automática" },
          { id: "custom", label: "Enlace propio" },
        ]}
        value={linkMode}
        onChange={(m) => {
          const nextMode = m as "auto" | "custom";
          setLinkMode(nextMode);
          if (nextMode === "auto" && !isAutoUrl) {
            onChangeLink(generateMeetingLink(clientName, topic));
          }
        }}
      />

      {linkMode === "auto" ? (
        <View
          style={{
            backgroundColor: hexWithAlpha(accent, 0.1),
            borderColor: hexWithAlpha(accent, 0.3),
          }}
          className="gap-2.5 rounded-2xl border p-3"
        >
          <View className="flex-row items-center gap-2">
            <PortalIcon name="video" size={15} color={accent} />
            <Text className="text-[11px] font-bold uppercase tracking-[0.7px] text-accent">
              Sala generada automáticamente
            </Text>
          </View>
          <Text className="text-[12.5px] font-semibold text-foreground" numberOfLines={2}>
            {link || generateMeetingLink(clientName, topic)}
          </Text>
          <Text className="text-[11px] text-muted">
            Funciona al instante desde móvil o navegador sin iniciar sesión.
          </Text>
          <View className="flex-row flex-wrap gap-2">
            <PillButton
              label="Regenerar"
              icon="refresh-outline"
              size="sm"
              variant="secondary"
              onPress={regenerate}
            />
            {link ? (
              <PillButton
                label="Probar sala"
                icon="open-outline"
                size="sm"
                variant="secondary"
                onPress={() => void Linking.openURL(link).catch(() => {})}
              />
            ) : null}
          </View>
        </View>
      ) : (
        <View className="gap-2">
          <FieldBox
            label="Enlace personalizado (Meet, Zoom, Teams…)"
            value={link}
            onChangeText={onChangeLink}
            placeholder="https://meet.google.com/…"
            autoCapitalize="none"
            keyboardType="url"
          />
          <View className="flex-row flex-wrap gap-2">
            <PillButton
              label="Crear en Google Meet"
              icon="open-outline"
              size="sm"
              variant="secondary"
              onPress={() => void Linking.openURL("https://meet.google.com/new").catch(() => {})}
            />
            <PillButton
              label="Usar sala automática"
              icon="sparkles-outline"
              size="sm"
              variant="ghost"
              onPress={regenerate}
            />
          </View>
        </View>
      )}
    </View>
  );
}

function MeetingFormHoja({ meeting }: { meeting?: PortalMeeting | null }): JSX.Element {
  const { data, closeOverlay, createMeeting, removeMeeting, studio } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const workdays = useMemo(() => nextWorkdays(5), []);
  const initialStart = useMemo(() => isoToDayAndTime(meeting?.starts_at), [meeting?.starts_at]);

  const [topic, setTopic] = useState(meeting?.topic || "");
  const [mode, setMode] = useState(meeting?.mode || "video");
  const [duration, setDuration] = useState<number>(meeting?.duration || 45);
  const [day, setDay] = useState(initialStart.day);
  const [time, setTime] = useState(initialStart.time);
  const [slots, setSlots] = useState<SlotDraft[]>(() => [
    { id: 1, day: workdays[0]?.iso || addDaysIso(todayIso(), 1), time: "10:00" },
    { id: 2, day: workdays[1]?.iso || addDaysIso(todayIso(), 2), time: "16:00" },
  ]);
  const [link, setLink] = useState<string>(
    () => meeting?.link || generateMeetingLink(data?.client.name, meeting?.topic)
  );
  const [place, setPlace] = useState(meeting?.place || "");
  const [notes, setNotes] = useState(meeting?.notes || "");
  const [busy, setBusy] = useState(false);

  function updateSlot(id: number, patch: Partial<SlotDraft>): void {
    setSlots((prev) => prev.map((s) => (s.id === id ? { ...s, ...patch } : s)));
  }

  function addSlot(): void {
    if (slots.length >= 3) return;
    const nextDay = workdays[slots.length]?.iso || addDaysIso(todayIso(), slots.length + 1);
    setSlots((prev) => [...prev, { id: Date.now(), day: nextDay, time: "11:00" }]);
  }

  function removeSlot(id: number): void {
    if (slots.length <= 1) return;
    setSlots((prev) => prev.filter((s) => s.id !== id));
  }

  async function save(): Promise<void> {
    if (!topic.trim()) {
      toast.show({ label: "Escribe el tema de la reunión.", variant: "warning" });
      return;
    }

    const finalLink =
      mode === "in_person"
        ? undefined
        : link.trim() || generateMeetingLink(data?.client.name, topic);

    if (finalLink && !isValidUrl(finalLink)) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      return;
    }

    if (studio) {
      const startsAt = buildIsoFromDateAndTime(day, time);
      if (!startsAt) {
        toast.show({ label: "Elige una fecha y hora válidas.", variant: "warning" });
        return;
      }
      setBusy(true);
      try {
        if (finalLink && !/^https:\/\/meet\.jit\.si\/schwarck-/i.test(finalLink)) {
          await AsyncStorage.setItem(MEET_LINK_STORAGE_KEY, finalLink).catch(() => {});
        }
        await createMeeting({
          id: meeting?.id,
          topic,
          mode,
          duration,
          starts_at: startsAt,
          link: finalLink,
          place: mode === "in_person" ? place.trim() || undefined : undefined,
          notes,
          status: meeting?.status || "confirmed",
        });
        toast.show({
          label: meeting ? "Reunión actualizada" : "Reunión agendada con sala lista",
          variant: "success",
        });
        closeOverlay();
      } catch (e) {
        toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      } finally {
        setBusy(false);
      }
      return;
    }

    const optionIsos = [
      ...new Set(
        slots
          .map((s) => buildIsoFromDateAndTime(s.day, s.time))
          .filter((x): x is string => Boolean(x))
      ),
    ].sort();

    if (optionIsos.length === 0) {
      toast.show({
        label: "Propón al menos un horario válido en el calendario.",
        variant: "warning",
      });
      return;
    }

    setBusy(true);
    try {
      await createMeeting({
        topic,
        mode,
        duration,
        options: optionIsos,
        link: finalLink,
        place: mode === "in_person" ? place.trim() || undefined : undefined,
        notes,
        status: "requested",
      });
      toast.show({
        label: "Reunión solicitada · Sala lista para confirmar",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se envió", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Reuniones"
      title={meeting ? "Editar reunión" : studio ? "Agendar reunión" : "Pedir una reunión"}
      subtitle={
        studio
          ? "Asigna fecha, duración y sala automática o enlace propio."
          : "Propón hasta 3 horarios con el calendario; la sala se genera automáticamente."
      }
      footer={
        <>
          {studio && meeting?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={() =>
                confirmAction({
                  title: "¿Eliminar esta reunión?",
                  message: `«${meeting.topic}» dejará de aparecer en el portal.`,
                  confirmLabel: "Eliminar",
                  onConfirm: async () => {
                    setBusy(true);
                    try {
                      await removeMeeting(meeting.id);
                      toast.show({ label: "Reunión eliminada", variant: "default" });
                      closeOverlay();
                    } catch (e) {
                      toast.show({
                        label: e instanceof Error ? e.message : "No se pudo borrar",
                        variant: "danger",
                      });
                    } finally {
                      setBusy(false);
                    }
                  },
                })
              }
            />
          ) : null}
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : meeting ? "Guardar" : studio ? "Agendar" : "Pedir reunión"}
            icon="calendar-outline"
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FormCard title="Tema y formato" icon="videocam-outline">
        <FieldBox
          label="Tema"
          value={topic}
          onChangeText={setTopic}
          placeholder="Revisión del calendario de diciembre"
        />

        <View className="gap-1.5">
          <Text className="text-[12px] font-semibold text-foreground">Modalidad</Text>
          <Segment
            items={[
              { id: "video", label: "Videollamada" },
              { id: "call", label: "Llamada" },
              { id: "in_person", label: "Presencial" },
            ]}
            value={mode}
            onChange={setMode}
          />
        </View>

        <HeroSlider
          label="Duración"
          value={duration}
          onChange={setDuration}
          min={15}
          max={120}
          step={15}
          formatValue={durLabel}
          ticks={[
            { value: 15, label: "15m" },
            { value: 30, label: "30m" },
            { value: 45, label: "45m" },
            { value: 60, label: "1h" },
            { value: 90, label: "1h 30" },
            { value: 120, label: "2h" },
          ]}
        />
      </FormCard>

      {studio ? (
        <FormCard title="Fecha y horario de ingreso" icon="calendar-outline">
          <DateField
            label="Día"
            value={day}
            onChange={setDay}
            presets={[{ label: "Hoy", iso: todayIso() }, ...workdays.slice(0, 4)]}
          />
          <TimeQuickPicker
            label="Hora de inicio"
            value={time}
            onChange={setTime}
            presets={MEETING_TIME_PRESETS}
          />
          <View
            style={{
              backgroundColor: hexWithAlpha(accent, 0.12),
              borderColor: hexWithAlpha(accent, 0.3),
            }}
            className="flex-row items-center gap-2.5 rounded-2xl border px-3.5 py-2.5"
          >
            <PortalIcon name="clock" size={16} color={accent} />
            <View className="min-w-0 flex-1">
              <Text className="text-[10.5px] font-bold uppercase tracking-[0.7px] text-accent">
                Periodo asignado
              </Text>
              <Text className="text-[13.5px] font-semibold text-foreground">
                {formatWeekDay(day)} · {formatTimeRange(time, duration)} ({durLabel(duration)})
              </Text>
            </View>
          </View>
        </FormCard>
      ) : (
        <FormCard
          title="Horarios disponibles"
          icon="calendar-outline"
          badge={<Tone label={`${slots.length}/3`} tone="accent" />}
        >
          <View className="gap-3">
            {slots.map((slot, idx) => (
              <View
                key={slot.id}
                className="gap-2.5 rounded-2xl border border-border bg-surface p-3"
              >
                <View className="flex-row items-center justify-between gap-2">
                  <View className="flex-row items-center gap-2">
                    <View
                      style={{ backgroundColor: hexWithAlpha(accent, 0.18) }}
                      className="rounded-full px-2.5 py-0.5"
                    >
                      <Text style={{ color: accent }} className="text-[11px] font-bold">
                        Opción {idx + 1}
                      </Text>
                    </View>
                    <Text className="text-[12px] font-semibold text-foreground">
                      {formatWeekDay(slot.day)} · {formatTimeRange(slot.time, duration)}
                    </Text>
                  </View>
                  {slots.length > 1 ? (
                    <ScalePressable
                      onPress={() => removeSlot(slot.id)}
                      hitSlop={6}
                      className="h-7 w-7 items-center justify-center rounded-full bg-surface-secondary"
                    >
                      <PortalIcon name="xmark" size={13} color={muted} />
                    </ScalePressable>
                  ) : null}
                </View>

                <DateField
                  label="Día"
                  value={slot.day}
                  onChange={(d) => updateSlot(slot.id, { day: d })}
                  presets={workdays.slice(0, 4)}
                />
                <TimeQuickPicker
                  label="Hora de ingreso"
                  value={slot.time}
                  onChange={(t) => updateSlot(slot.id, { time: t })}
                  presets={MEETING_TIME_PRESETS}
                />
              </View>
            ))}

            {slots.length < 3 ? (
              <View className="self-start">
                <PillButton
                  label="Añadir otra opción de horario"
                  icon="add"
                  size="sm"
                  variant="secondary"
                  onPress={addSlot}
                />
              </View>
            ) : null}
          </View>
        </FormCard>
      )}

      <FormCard
        title={mode === "in_person" ? "Ubicación" : "Enlace de sala"}
        icon={mode === "in_person" ? "location-outline" : "link-outline"}
      >
        {mode === "in_person" ? (
          <FieldBox
            label={studio ? "Dónde (dirección o lugar)" : "Lugar sugerido (opcional)"}
            value={place}
            onChangeText={setPlace}
            placeholder="Oficina, café o dirección exacta"
          />
        ) : (
          <MeetingLinkCard
            link={link}
            onChangeLink={setLink}
            clientName={data?.client.name}
            topic={topic}
          />
        )}
      </FormCard>

      <FormCard title="Agenda y notas" icon="document-text-outline">
        <FieldBox
          label="Notas / agenda (opcional)"
          value={notes}
          onChangeText={setNotes}
          multiline
          placeholder="De qué quieres hablar, puntos clave o enlaces previos…"
        />
      </FormCard>
    </Hoja>
  );
}

/* ── 9. Confirmar / responder reunión pedida (Estudio) ──────────────────── */

export function ConfirmMeetingHoja({ meetingId }: { meetingId: string }): JSX.Element | null {
  const { data, closeOverlay, updateMeeting } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const m = (data?.meetings ?? []).find((x) => x.id === meetingId);
  const workdays = useMemo(() => nextWorkdays(4), []);
  const options = useMemo(() => m?.options ?? [], [m?.options]);

  const [pick, setPick] = useState<string>(options[0] || "otra");
  const [otherDay, setOtherDay] = useState(workdays[0]?.iso || addDaysIso(todayIso(), 1));
  const [otherTime, setOtherTime] = useState("10:00");
  const [link, setLink] = useState<string>(
    () => m?.link || generateMeetingLink(data?.client.name, m?.topic)
  );
  const [place, setPlace] = useState(m?.place || "");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);

  if (!m) return null;
  const target = m;
  const duration = target.duration || 45;

  async function confirm(): Promise<void> {
    const startsAt = pick === "otra" ? buildIsoFromDateAndTime(otherDay, otherTime) : pick;
    if (!startsAt) {
      toast.show({ label: "Elige un horario válido.", variant: "warning" });
      return;
    }
    const finalLink =
      target.mode === "in_person"
        ? null
        : link.trim() || generateMeetingLink(data?.client.name, target.topic);
    if (finalLink && !isValidUrl(finalLink)) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      if (finalLink && !/^https:\/\/meet\.jit\.si\/schwarck-/i.test(finalLink)) {
        await AsyncStorage.setItem(MEET_LINK_STORAGE_KEY, finalLink).catch(() => {});
      }
      await updateMeeting(target.id, {
        status: "confirmed",
        starts_at: startsAt,
        link: finalLink,
        place: target.mode === "in_person" ? place.trim() || null : null,
        studio_note: note.trim() || null,
      });
      toast.show({ label: "Reunión confirmada · Sala enviada", variant: "success" });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se confirmó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  async function decline(): Promise<void> {
    if (!note.trim()) {
      toast.show({
        label: "Escribe en el mensaje por qué no puedes y qué horario propones.",
        variant: "warning",
      });
      return;
    }
    setBusy(true);
    try {
      await updateMeeting(target.id, { status: "declined", studio_note: note.trim() });
      toast.show({ label: "Le avisamos para buscar otra hora", variant: "default" });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Solicitud de reunión"
      title={m.topic}
      subtitle={`La pidió ${m.author || "el cliente"} · ${
        m.mode === "in_person" ? "Presencial" : m.mode === "call" ? "Llamada" : "Videollamada"
      } · ${durLabel(duration)}`}
      footer={
        <>
          <PillButton
            label="No puedo"
            variant="danger-soft"
            disabled={busy}
            onPress={() => void decline()}
          />
          <PillButton
            label={busy ? "Confirmando…" : "Confirmar"}
            icon="checkmark"
            disabled={busy}
            onPress={() => void confirm()}
          />
        </>
      }
    >
      {m.notes ? (
        <FormCard title="Notas del cliente" icon="chatbubble-outline">
          <Text className="text-[13px] leading-5 text-foreground">{m.notes}</Text>
        </FormCard>
      ) : null}

      <FormCard title="Horario confirmado" icon="calendar-outline">
        <View className="gap-2">
          {options.map((iso) => {
            const active = pick === iso;
            return (
              <ScalePressable
                key={iso}
                onPress={() => setPick(iso)}
                style={
                  active
                    ? {
                        backgroundColor: hexWithAlpha(accent, 0.14),
                        borderColor: hexWithAlpha(accent, 0.48),
                      }
                    : undefined
                }
                className={`flex-row items-center gap-2.5 rounded-2xl border px-3.5 py-3 ${
                  active ? "" : "border-border bg-surface"
                }`}
              >
                <PortalIcon name="clock" size={15} color={active ? accent : muted} />
                <Text className="flex-1 text-[13px] font-semibold text-foreground">
                  {formatIsoRange(iso, duration)}
                </Text>
                {active ? <PortalIcon name="circle-check-fill" size={17} color={accent} /> : null}
              </ScalePressable>
            );
          })}

          <ScalePressable
            onPress={() => setPick("otra")}
            style={
              pick === "otra"
                ? {
                    backgroundColor: hexWithAlpha(accent, 0.14),
                    borderColor: hexWithAlpha(accent, 0.48),
                  }
                : undefined
            }
            className={`flex-row items-center gap-2.5 rounded-2xl border px-3.5 py-3 ${
              pick === "otra" ? "" : "border-border bg-surface"
            }`}
          >
            <PortalIcon name="calendar" size={15} color={pick === "otra" ? accent : muted} />
            <Text className="flex-1 text-[13px] font-semibold text-foreground">
              Proponer otro día y hora
            </Text>
            {pick === "otra" ? (
              <PortalIcon name="circle-check-fill" size={17} color={accent} />
            ) : null}
          </ScalePressable>
        </View>

        {pick === "otra" ? (
          <View className="gap-3 rounded-2xl border border-border bg-surface p-3">
            <DateField
              label="Día"
              value={otherDay}
              onChange={setOtherDay}
              presets={[{ label: "Hoy", iso: todayIso() }, ...workdays]}
            />
            <TimeQuickPicker
              label="Hora de inicio"
              value={otherTime}
              onChange={setOtherTime}
              presets={MEETING_TIME_PRESETS}
            />
          </View>
        ) : null}
      </FormCard>

      <FormCard
        title={m.mode === "in_person" ? "Ubicación" : "Enlace de sala"}
        icon={m.mode === "in_person" ? "location-outline" : "videocam-outline"}
      >
        {m.mode === "in_person" ? (
          <FieldBox
            label="Dónde"
            value={place}
            onChangeText={setPlace}
            placeholder="Dirección exacta"
          />
        ) : (
          <MeetingLinkCard
            link={link}
            onChangeLink={setLink}
            clientName={data?.client.name}
            topic={m.topic}
          />
        )}
      </FormCard>

      <FormCard title="Respuesta al cliente" icon="chatbubble-ellipses-outline">
        <FieldBox
          label="Mensaje para el cliente"
          value={note}
          onChangeText={setNote}
          multiline
          placeholder="Opcional al confirmar; obligatorio si pulsas «No puedo»"
        />
      </FormCard>
    </Hoja>
  );
}

/* ── 10. Hoja de listado de Reuniones (con acciones completas) ──────────── */

export function ReunionesListHoja(): JSX.Element {
  const { data, studio, closeOverlay, openOverlay, updateMeeting, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");

  const meetings = data?.meetings ?? [];
  const modeIcon = (m?: string): IoniconName =>
    m === "in_person" ? "location-outline" : m === "call" ? "call-outline" : "videocam-outline";
  const modeLabel = (m?: string): string =>
    m === "in_person" ? "Presencial" : m === "call" ? "Llamada" : "Videollamada";

  return (
    <Hoja
      open
      onClose={closeOverlay}
      title="Reuniones"
      subtitle="Sesiones confirmadas, solicitudes y ventanas horarias"
      footer={
        <PillButton
          label={studio ? "Agendar reunión" : "Pedir reunión"}
          icon="add"
          onPress={() => openOverlay({ type: "crear", kind: "meeting" })}
        />
      }
    >
      {meetings.length === 0 ? (
        <EmptyCard
          icon="calendar-outline"
          title="Sin reuniones programadas"
          description={
            studio
              ? "Pulsa Agendar reunión para asignar fecha, hora y enlace."
              : "Pulsa Pedir reunión para proponer un tema y hasta 3 ventanas horarias."
          }
        />
      ) : (
        <View className="gap-3">
          {meetings.map((m) => {
            const dur = m.duration || 45;
            const statusTone =
              m.status === "confirmed"
                ? { label: "Confirmada", tone: "success" as const }
                : m.status === "requested"
                  ? { label: "Solicitada", tone: "warning" as const }
                  : m.status === "cancelled" || m.status === "declined"
                    ? {
                        label: m.status === "declined" ? "Reprogramar" : "Cancelada",
                        tone: "danger" as const,
                      }
                    : { label: "Hecha", tone: "default" as const };

            return (
              <View
                key={m.id}
                className="gap-2.5 rounded-[22px] border border-border bg-surface-secondary p-3.5"
              >
                <View className="flex-row items-start justify-between gap-2">
                  <View className="flex-row items-start gap-2.5 flex-1 min-w-0">
                    <Bubble
                      icon={modeIcon(m.mode)}
                      color={m.status === "confirmed" ? "#34c759" : "#387aff"}
                      size={38}
                    />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[14px] font-semibold text-foreground">{m.topic}</Text>
                      <Text className="mt-0.5 text-[12px] text-muted">
                        {modeLabel(m.mode)} · {durLabel(dur)}
                      </Text>
                    </View>
                  </View>
                  <Tone label={statusTone.label} tone={statusTone.tone} />
                </View>

                {m.starts_at ? (
                  <View className="flex-row items-center gap-2 rounded-2xl bg-surface px-3 py-2">
                    <PortalIcon name="calendar" size={13.5} color={muted} />
                    <Text className="text-[12.5px] font-semibold text-foreground">
                      {formatIsoRange(m.starts_at, dur)}
                    </Text>
                  </View>
                ) : m.options && m.options.length > 0 ? (
                  <View className="gap-1.5">
                    <Text className="text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
                      {studio ? "Horarios que propuso" : "Horarios propuestos"}
                    </Text>
                    {m.options.map((opt) => (
                      <View
                        key={opt}
                        className="flex-row items-center gap-2 rounded-2xl bg-surface px-3 py-1.5"
                      >
                        <PortalIcon name="clock" size={12.5} color={muted} />
                        <Text className="text-[12px] font-medium text-foreground">
                          {formatIsoRange(opt, dur)}
                        </Text>
                      </View>
                    ))}
                  </View>
                ) : (
                  <Text className="text-[12px] text-muted">Horario por confirmar</Text>
                )}

                {m.place ? (
                  <View className="flex-row items-center gap-1.5">
                    <PortalIcon name="map-pin" size={12.5} color={muted} />
                    <Text className="text-[12px] text-muted">{m.place}</Text>
                  </View>
                ) : null}

                {m.notes ? <Text className="text-[12.5px] text-muted">{m.notes}</Text> : null}

                {m.studio_note ? (
                  <View className="rounded-2xl bg-accent/10 px-3 py-2">
                    <Text className="text-[12px] text-foreground">
                      «{m.studio_note}» — Schwarck
                    </Text>
                  </View>
                ) : null}

                <View className="flex-row flex-wrap gap-2 pt-0.5">
                  {m.link && m.status === "confirmed" ? (
                    <PillButton
                      label="Unirse"
                      icon="videocam-outline"
                      size="sm"
                      onPress={() => void openResourceUrl(m.link)}
                    />
                  ) : null}

                  {studio && m.status === "requested" ? (
                    <PillButton
                      label="Confirmar / responder"
                      icon="checkmark-circle-outline"
                      size="sm"
                      onPress={() => openOverlay({ type: "confirmar-reunion", id: m.id })}
                    />
                  ) : null}

                  {studio ? (
                    <PillButton
                      label="Editar"
                      icon="create-outline"
                      size="sm"
                      variant="secondary"
                      onPress={() => openOverlay({ type: "crear", kind: "meeting", meeting: m })}
                    />
                  ) : null}

                  {studio && m.status === "confirmed" ? (
                    <PillButton
                      label="Hecha"
                      icon="checkmark"
                      size="sm"
                      variant="secondary"
                      onPress={async () => {
                        await updateMeeting(m.id, { status: "done" });
                        toast.show({ label: "Reunión marcada como hecha", variant: "success" });
                      }}
                    />
                  ) : null}

                  {m.status === "requested" || m.status === "confirmed" ? (
                    <PillButton
                      label="Cancelar"
                      size="sm"
                      variant="danger-soft"
                      onPress={() =>
                        confirmAction({
                          title: "¿Cancelar la reunión?",
                          message: `Se cancelará «${m.topic}» y se avisará al equipo.`,
                          confirmLabel: "Cancelar reunión",
                          onConfirm: async () => {
                            await updateMeeting(m.id, { status: "cancelled" });
                            toast.show({ label: "Reunión cancelada", variant: "default" });
                          },
                        })
                      }
                    />
                  ) : null}
                </View>
              </View>
            );
          })}
        </View>
      )}
    </Hoja>
  );
}

/* ── Importar calendario JSON desde Claude ──────────────────────────────── */

export function ImportCalendarHoja(): JSX.Element {
  const { data, closeOverlay, bulkCreateContent } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const [raw, setRaw] = useState("");
  const [busy, setBusy] = useState(false);

  const preview = useMemo(() => {
    if (!raw.trim()) return null;
    try {
      return { ok: true as const, ...parseCalendar(raw) };
    } catch (e) {
      return {
        ok: false as const,
        message: e instanceof Error ? e.message : "JSON no válido",
      };
    }
  }, [raw]);

  async function doImport(): Promise<void> {
    if (!preview || !preview.ok || preview.rows.length === 0) {
      toast.show({ label: "Pega un bloque JSON válido con publicaciones.", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      const count = await bulkCreateContent(preview.rows);
      toast.show({
        label: `${count} ${count === 1 ? "publicación importada" : "publicaciones importadas"}`,
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se importó", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Calendario en bloque"
      title="Importar de Claude"
      subtitle={`Pega el JSON del calendario para ${data?.client.name || "este cliente"}.`}
      footer={
        <>
          <PillButton
            label="Prompt"
            icon="share-social-outline"
            variant="secondary"
            disabled={busy}
            onPress={() =>
              void Share.share({
                title: "Instrucciones JSON para Claude",
                message: claudeInstructions(data?.client.name || "el cliente"),
              }).catch(() => {})
            }
          />
          <PillButton
            label={
              busy
                ? "Importando…"
                : preview?.ok && preview.rows.length > 0
                  ? `Importar (${preview.rows.length})`
                  : "Importar"
            }
            icon="sparkles-outline"
            disabled={busy || !preview?.ok || preview.rows.length === 0}
            onPress={() => void doImport()}
          />
        </>
      }
    >
      <View className="flex-row items-start gap-2.5 rounded-2xl bg-surface-secondary p-3">
        <View className="mt-0.5">
          <PortalIcon name="sparkles" size={16} color={accent} />
        </View>
        <Text className="flex-1 text-[12px] leading-[18px] text-muted">
          Toca <Text className="font-semibold text-foreground">Prompt</Text> para compartir o copiar
          las instrucciones exactas para Claude, y luego pega aquí el bloque JSON que te devuelva.
        </Text>
      </View>

      <FieldBox
        label="Bloque JSON de publicaciones"
        value={raw}
        onChangeText={setRaw}
        multiline
        autoCapitalize="none"
        placeholder={
          '[\n  {\n    "titulo": "Reel: detrás de cámaras",\n    "fecha": "2026-12-03",\n    "redes": ["instagram", "tiktok"],\n    "formato": "reel"\n  }\n]'
        }
      />

      {preview && !preview.ok ? (
        <View className="rounded-2xl border border-danger/40 bg-danger/10 p-3">
          <Text className="text-[12.5px] font-semibold text-danger">{preview.message}</Text>
        </View>
      ) : null}

      {preview?.ok ? (
        <View className="gap-2">
          <View className="flex-row items-center justify-between">
            <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
              Vista previa ({preview.rows.length})
            </Text>
            {preview.errors.length > 0 ? (
              <Tone label={`${preview.errors.length} avisos`} tone="warning" />
            ) : (
              <Tone label="Listo para importar" tone="success" />
            )}
          </View>

          {preview.rows.slice(0, 8).map((r, i) => (
            <View
              key={`${r.title}-${i}`}
              className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2"
            >
              <View
                style={{ backgroundColor: CHANNEL_META[r.channel || ""]?.color || accent }}
                className="h-6 w-1 rounded-full"
              />
              <View className="min-w-0 flex-1">
                <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                  {r.title}
                </Text>
                <Text className="text-[11px] text-muted">
                  {[
                    formatShortDate(r.date),
                    r.time,
                    r.format,
                    (r.channels ?? []).map((c) => CHANNEL_META[c]?.label || c).join(", "),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </Text>
              </View>
            </View>
          ))}
          {preview.rows.length > 8 ? (
            <Text className="px-1 text-[11.5px] text-muted">
              y {preview.rows.length - 8} publicaciones más…
            </Text>
          ) : null}

          {preview.errors.length > 0 ? (
            <View className="gap-1 rounded-2xl border border-warning/40 bg-warning/10 p-3">
              <Text className="text-[11.5px] font-semibold text-warning">
                Filas omitidas ({preview.errors.length}):
              </Text>
              {preview.errors.slice(0, 4).map((err, i) => (
                <Text key={i} className="text-[11.5px] text-muted">
                  • {err}
                </Text>
              ))}
            </View>
          ) : null}
        </View>
      ) : null}
    </Hoja>
  );
}

/* ── Despachador unificado de creación/edición ──────────────────────────── */

export function CreateEntityHoja({
  kind,
  post,
  work,
  lead,
  meeting,
  content,
  task,
  resource,
  date,
  nexus,
}: {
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
}): JSX.Element {
  if (kind === "post") return <PostFormHoja post={post} />;
  if (kind === "work") return <WorkFormHoja work={work} />;
  if (kind === "report") return <ReportDayFormHoja initialNexus={nexus} />;
  if (kind === "content") return <ContentFormHoja content={content} preDate={date} />;
  if (kind === "task") return <TaskFormHoja task={task} />;
  if (kind === "resource") return <ResourceFormHoja resource={resource} />;
  if (kind === "lead") return <LeadFormHoja lead={lead} />;
  return <MeetingFormHoja meeting={meeting} />;
}
