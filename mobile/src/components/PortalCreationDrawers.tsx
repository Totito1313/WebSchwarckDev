import AsyncStorage from "@react-native-async-storage/async-storage";
import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useMemo, useState } from "react";
import { Linking, ScrollView, Share, Text, View, useWindowDimensions } from "react-native";

import { openSafeContactUrl, openSafeHttpUrl } from "@/lib/safe-url";

import {
  Bubble,
  ChipGroup,
  CollapsibleSection,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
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
import {
  FinishAction,
  FlowNote,
  FlowSummary,
  StepHoja,
  notifyChoices,
} from "@/components/PortalFlow";
import type { FlowStep } from "@/components/PortalFlow";
import { DateField } from "@/components/PortalPickers";
import { SwipeableTabs } from "@/components/SwipeableTabs";
import type { IoniconName } from "@/components/PortalUI";
import {
  CHANNEL_META,
  addDaysIso,
  formatDateTime,
  formatShortDate,
  formatWeekDay,
  parseContactAction,
  todayIso,
  contentFormatLabel,
} from "@/lib/format";
import { claudeInstructions, parseCalendar, parseNexusReport } from "@/lib/importers";
import { AdjuntosField } from "@/components/Adjuntos";
import type { Adjunto } from "@/components/Adjuntos";
import { useOpciones } from "@/lib/opciones";
import { formatFileSize, pickPortalMedia } from "@/lib/portal-media";
import type { PickedPortalFile } from "@/lib/portal-media";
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
import { useToast } from "@/components/PortalToast";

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
  const { mode, studio, loadTemplates, saveTemplate, removeTemplate } = usePortal();
  const [all, setAll] = useState<SavedTemplate[]>([]);

  useEffect(() => {
    let alive = true;
    // Caché local inmediata (sin parpadeo) + sincronización con public.portal_templates en Supabase.
    AsyncStorage.getItem(TEMPLATES_STORAGE_KEY)
      .then((raw) => {
        if (!alive || !raw) return;
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) setAll(parsed);
      })
      .catch(() => {});

    if (mode === "live" && studio) {
      loadTemplates()
        .then((remote) => {
          if (!alive) return;
          const mapped: SavedTemplate[] = remote.map((r) => ({
            id: r.id,
            kind: r.kind,
            name: r.name,
            data: r.data,
          }));
          setAll(mapped);
          void AsyncStorage.setItem(TEMPLATES_STORAGE_KEY, JSON.stringify(mapped)).catch(() => {});
        })
        .catch(() => {});
    }
    return () => {
      alive = false;
    };
  }, [mode, studio, loadTemplates]);

  const custom = useMemo(
    () => all.filter((t) => t.kind === kind) as SavedTemplate<T>[],
    [all, kind],
  );

  async function saveCustom(name: string, data: T): Promise<void> {
    const clean = name.trim().slice(0, 120);
    if (!clean) return;
    let item: SavedTemplate<T>;
    if (mode === "live" && studio) {
      const saved = await saveTemplate({
        kind,
        name: clean,
        data: data as Record<string, unknown>,
      });
      item = {
        id: saved.id,
        kind: saved.kind,
        name: saved.name,
        data: saved.data as T,
      };
    } else {
      item = {
        id: `tpl-${Date.now()}`,
        kind,
        name: clean,
        data,
      };
    }
    const next = [item, ...all.filter((x) => x.id !== item.id && !(x.kind === kind && x.name === clean))].slice(0, 40);
    setAll(next);
    await AsyncStorage.setItem(TEMPLATES_STORAGE_KEY, JSON.stringify(next)).catch(() => {});
  }

  async function removeCustom(id: string): Promise<void> {
    if (mode === "live" && studio && /^[0-9a-f-]{36}$/i.test(id)) {
      await removeTemplate(id);
    }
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

/* ── Piezas comunes de los asistentes de creación ───────────────────────── */

/** El pie del último paso al editar algo que ya existe: borrar (si se puede) y guardar. */
function EditFooter({
  busy,
  onSave,
  remove,
}: {
  busy: boolean;
  onSave: () => void;
  remove?: { title: string; message: string; label?: string; run: () => Promise<void> };
}): JSX.Element {
  return (
    <View className="w-full flex-row items-center gap-2">
      {remove ? (
        <PillButton
          icon="trash-bin"
          variant="danger-soft"
          accessibilityLabel={remove.label || "Borrar"}
          disabled={busy}
          onPress={() =>
            confirmAction({
              title: remove.title,
              message: remove.message,
              confirmLabel: remove.label || "Borrar",
              onConfirm: remove.run,
            })
          }
        />
      ) : null}
      <View className="flex-1">
        <PillButton
          label={busy ? "Guardando…" : "Guardar cambios"}
          icon="check"
          disabled={busy}
          onPress={onSave}
        />
      </View>
    </View>
  );
}

/**
 * El próximo «empiece de turno»: las 9:00 de Venezuela (13:00 UTC, allí no hay horario de
 * verano), la misma hora de los recordatorios de la mañana. Si ya pasó, la de mañana.
 */
function nextShiftStart(): { iso: string; text: string } {
  const now = new Date();
  const at = new Date(
    Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate(), 13, 0, 0)
  );
  if (at.getTime() <= now.getTime() + 60_000) at.setUTCDate(at.getUTCDate() + 1);
  const dayIso = `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, "0")}-${String(at.getDate()).padStart(2, "0")}`;
  const today = todayIso();
  const text =
    dayIso === today
      ? "hoy a las 9:00"
      : dayIso === addDaysIso(today, 1)
        ? "mañana a las 9:00"
        : `el ${formatWeekDay(dayIso).toLowerCase()} a las 9:00`;
  return { iso: at.toISOString(), text };
}

const shiftOption = (text: string) => ({
  label: "Cuando empiece su turno",
  description: `Sin aviso ahora: le llega ${text}.`,
});

/**
 * Cuándo le llega el recordatorio de la mañana de algo que vence: la base lo
 * manda a las 9:00 (hora de Venezuela) a lo pendiente que vence hoy o mañana,
 * así que el primero sale el día antes, o la próxima mañana si ya está encima.
 */
function morningReminderText(dueIso: string): string {
  const today = todayIso();
  let first = addDaysIso(dueIso, -1);
  if (first < today) first = today;
  if (first === today && new Date().getHours() >= 9) first = addDaysIso(today, 1);
  if (first === today) return "hoy a las 9:00";
  if (first === addDaysIso(today, 1)) return "mañana a las 9:00";
  return `el ${formatWeekDay(first).toLowerCase()} a las 9:00`;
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
  const { closeOverlay, createPost, removePost, studio, data } = usePortal();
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
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);

  const who = data?.client.name || "El cliente";
  const linkOk = !link.trim() || isValidUrl(link);
  const kindMeta = POST_KIND_OPTIONS.find((o) => o.id === kind) || POST_KIND_OPTIONS[0];
  const shift = nextShiftStart();

  async function save(notify: boolean, notifyAt?: string): Promise<boolean> {
    if (!title.trim() || !linkOk) {
      toast.show({
        label: !title.trim() ? "Ponle un título primero." : "El enlace debe empezar por https://",
        variant: "warning",
      });
      setStep(0);
      return false;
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
        ...(notifyAt ? { notify_at: notifyAt } : {}),
      });
      toast.show({
        label: post
          ? "Publicación actualizada"
          : !studio
            ? "Publicado en el tablón"
            : notifyAt
              ? `Publicado: le llega ${nextShiftStart().text}`
              : notify
                ? `Publicado: ${who} ya tiene el aviso`
                : "Publicado sin avisar",
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se publicó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const summary = (
    <FlowSummary
      eyebrow={studio ? kindMeta.label : "Anuncio"}
      icon={kindMeta.icon}
      color={kindMeta.color}
      title={title.trim() || "Sin título"}
      body={body.trim() || undefined}
      chips={[
        { icon: "calendar", label: `${formatWeekDay(day)} · ${time}` },
        ...(studio && pinned
          ? [{ icon: "pin" as const, label: "Fijado en su Inicio", color: "#ff9800" }]
          : []),
        ...(link.trim() ? [{ icon: "link" as const, label: hostOfUrl(link) }] : []),
      ]}
    />
  );

  const contentStep: FlowStep = {
    id: "contenido",
    title: studio ? "Contenido" : "Tu anuncio",
    icon: "megaphone",
    canContinue: title.trim().length > 0 && linkOk,
    hint: !title.trim() ? "Ponle un título" : "El enlace debe empezar por https://",
    content: (
      <>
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
      </>
    ),
  };

  const steps: FlowStep[] = studio
    ? [
        contentStep,
        {
          id: "difusion",
          title: "Fecha y difusión",
          icon: "calendar",
          content: (
            <>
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
              {summary}
            </>
          ),
        },
      ]
    : [
        contentStep,
        {
          id: "revisar",
          title: "Revisar y publicar",
          icon: "paper-plane",
          content: (
            <>
              {summary}
              <FlowNote icon="persons">
                Lo ve tu equipo en el tablón y le llega al estudio al momento.
              </FlowNote>
            </>
          ),
        },
      ];

  const finalAction = post ? (
    <EditFooter
      busy={busy}
      onSave={() => void save(false)}
      remove={
        studio && post.id
          ? {
              title: "¿Eliminar esta publicación?",
              message: `Se borrará «${post.title}» de la cronología.`,
              run: async () => {
                setBusy(true);
                try {
                  await removePost(post.id);
                  toast.show({ label: "Publicación eliminada", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="hold"
      label="Mantén para publicar"
      completedLabel="Publicando…"
      icon="paper-plane"
      busy={busy}
      ask={
        studio
          ? {
              title: "¿Le avisamos?",
              description: `${who} lo verá en su cronología${pinned ? " y fijado en su Inicio" : ""}.`,
              choices: notifyChoices({
                now: {
                  label: "Publicar y avisar ahora",
                  description: "Le llega al teléfono con el título del aviso.",
                },
                later: shiftOption(shift.text),
                silent: {
                  label: "Publicar sin avisar",
                  description: "Lo verá la próxima vez que abra su portal.",
                },
              }),
            }
          : null
      }
      onFinish={(choice) =>
        choice === "later" ? save(true, shift.iso) : save(choice !== "silent")
      }
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Cronología"
      title={
        post ? "Editar publicación" : studio ? "Publicar anuncio o avance" : "Publicar en el tablón"
      }
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(post)}
      finalAction={finalAction}
    />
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
  const { closeOverlay, createWork, removeWork, data } = usePortal();
  const { toast } = useToast();

  const [title, setTitle] = useState(work?.title || "");
  const [status, setStatus] = useState(work?.status || "done");
  const [day, setDay] = useState((work?.day || todayIso()).slice(0, 10));
  const [minutes, setMinutes] = useState<number>(work?.minutes ?? 45);
  const [category, setCategory] = useState(work ? work.category || "" : "Diseño");
  const [description, setDescription] = useState(work?.description || "");
  const [link, setLink] = useState(work?.link || "");
  // Solo al editar: si el cambio de estado debe avisar.
  const [notify, setNotify] = useState(false);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);

  const who = data?.client.name || "El cliente";
  const linkOk = !link.trim() || isValidUrl(link);
  const statusMeta = WORK_STATUS_STEPS.find((s) => s.id === status) || WORK_STATUS_STEPS[2];
  const catMeta = WORK_CAT_OPTIONS.find((c) => c.id === category);
  const reportName = day === todayIso() ? "Reporte de hoy" : `Reporte del ${formatShortDate(day)}`;
  const shift = nextShiftStart();

  async function save(notifyNow: boolean, notifyAt?: string): Promise<boolean> {
    if (!title.trim()) {
      toast.show({ label: "Escribe qué hiciste.", variant: "warning" });
      setStep(0);
      return false;
    }
    if (!linkOk) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      setStep(2);
      return false;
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
        notify: notifyNow,
        ...(notifyAt ? { notify_at: notifyAt } : {}),
      });
      toast.show({
        label: work
          ? "Trabajo actualizado"
          : notifyAt
            ? `Añadido al reporte: le llega ${nextShiftStart().text}`
            : notifyNow && status !== "planned"
            ? `Añadido al reporte: ${who} ya tiene el aviso`
            : "Añadido al reporte",
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const steps: FlowStep[] = [
    {
      id: "que",
      title: "Qué hiciste",
      icon: "thunderbolt",
      canContinue: title.trim().length > 0,
      hint: "Escribe qué hiciste",
      content: (
        <>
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
        </>
      ),
    },
    {
      id: "cuando",
      title: "Fecha y tiempo",
      icon: "clock",
      content: (
        <>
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
        </>
      ),
    },
    {
      id: "detalles",
      title: "Detalles y entrega",
      icon: "file-text",
      content: (
        <>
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
          {work ? (
            <SwitchRow
              label="Avisar al teléfono"
              description="Si la pasas a «En curso» o «Hecha», le llega el aviso del día."
              icon="bell"
              value={notify}
              onChange={setNotify}
            />
          ) : null}
          <FlowSummary
            eyebrow={`${statusMeta.label} · ${reportName}`}
            icon={statusMeta.icon}
            color={statusMeta.color}
            title={title.trim() || "Sin título"}
            body={description.trim() || undefined}
            chips={[
              ...(minutes ? [{ icon: "stopwatch" as const, label: durLabel(minutes) }] : []),
              ...(catMeta
                ? [{ icon: catMeta.icon, label: catMeta.label, color: catMeta.color }]
                : []),
              ...(link.trim() ? [{ icon: "link" as const, label: hostOfUrl(link) }] : []),
            ]}
          />
        </>
      ),
    },
  ];

  const finalAction = work ? (
    <EditFooter
      busy={busy}
      onSave={() => void save(notify)}
      remove={
        work.id
          ? {
              title: "¿Borrar este trabajo?",
              message: `«${work.title}» se quitará del reporte del día.`,
              run: async () => {
                setBusy(true);
                try {
                  await removeWork(work.id);
                  toast.show({ label: "Trabajo borrado", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="hold"
      label="Mantén para añadir al reporte"
      completedLabel="Añadiendo…"
      icon="list-check"
      busy={busy}
      ask={
        // Lo planificado no avisa (la base solo avisa de lo que está en curso o hecho).
        status === "planned"
          ? null
          : {
              title: "¿Le avisamos?",
              description:
                status === "done"
                  ? "Es un solo aviso por día, que se va actualizando con lo hecho."
                  : `${who} verá en qué estás trabajando.`,
              choices: notifyChoices({
                now: {
                  label: "Añadir y avisar",
                  description:
                    status === "done"
                      ? `Le llega «${reportName}» con las tareas hechas.`
                      : "Le llega «Estamos trabajando en…» al teléfono.",
                },
                later: shiftOption(shift.text),
                silent: {
                  label: "Añadir sin avisar",
                  description: "Lo verá en el reporte del día cuando abra su portal.",
                },
              }),
            }
      }
      onFinish={(choice) =>
        choice === "later" ? save(true, shift.iso) : save(choice !== "silent")
      }
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Trabajo del estudio"
      title={work ? "Editar trabajo" : "Añadir trabajo"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(work)}
      finalAction={finalAction}
    />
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
  const { nexus } = useOpciones();
  const [nexusOpen, setNexusOpen] = useState(initialNexus);
  const [nexusText, setNexusText] = useState("");
  const [step, setStep] = useState(0);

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
  const [busy, setBusy] = useState(false);

  const filled = lines.filter((l) => l.title.trim());
  const hasNotes = Boolean(author.trim() || blockers.trim() || notes.trim());
  const count = (st: ReportLineDraft["status"]) => filled.filter((l) => l.status === st).length;
  const totalMinutes = filled.reduce((sum, l) => sum + (Number(l.minutes) || 0), 0);
  const reportName = day === todayIso() ? "Reporte de hoy" : `Reporte del ${formatShortDate(day)}`;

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

  async function save(notify: boolean, notifyAt?: string): Promise<boolean> {
    if (filled.length === 0 && !hasNotes) {
      toast.show({ label: "Escribe al menos una tarea o una nota del día.", variant: "warning" });
      setStep(0);
      return false;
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
        ...(notifyAt ? { notify_at: notifyAt } : {}),
      });
      toast.show({
        label:
          filled.length > 0
            ? `${filled.length} ${filled.length === 1 ? "tarea añadida" : "tareas añadidas"} al reporte`
            : "Notas del día guardadas",
        description: notifyAt ? `Le llega el aviso ${nextShiftStart().text}.` : undefined,
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se publicó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const steps: FlowStep[] = [
    {
      id: "tareas",
      title: "Tareas del día",
      icon: "list-check",
      canContinue: filled.length > 0 || hasNotes,
      hint: "Escribe al menos una tarea",
      content: (
        <>
          {nexus ? (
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
          ) : null}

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
                    accessibilityLabel={`${w.title}: ${st.label}. Toca para cambiar el estado`}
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
                      accessibilityLabel={`Quitar la tarea ${idx + 1}`}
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
                  onChange={(next) =>
                    updateLine(l.id, { status: next as ReportLineDraft["status"] })
                  }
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
        </>
      ),
    },
    {
      id: "notas",
      title: "Notas del día",
      icon: "file-text",
      content: (
        <>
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
          <FlowNote>Todo es opcional: si no hay nada que contar, sigue.</FlowNote>
        </>
      ),
    },
    {
      id: "revisar",
      title: "Revisar y publicar",
      icon: "paper-plane",
      content: (
        <>
          <FlowSummary
            eyebrow={reportName}
            icon="list-check"
            title={
              filled.length > 0
                ? `${filled.length} ${filled.length === 1 ? "línea" : "líneas"} en el reporte`
                : "Solo notas del día"
            }
            body={blockers.trim() ? `Bloqueos: ${blockers.trim()}` : notes.trim() || undefined}
            chips={[
              ...(count("done")
                ? [
                    {
                      icon: "check" as const,
                      label: `${count("done")} ${count("done") === 1 ? "hecha" : "hechas"}`,
                      color: "#34c759",
                    },
                  ]
                : []),
              ...(count("doing")
                ? [
                    {
                      icon: "thunderbolt" as const,
                      label: `${count("doing")} en curso`,
                      color: "#ff9800",
                    },
                  ]
                : []),
              ...(count("planned")
                ? [
                    {
                      icon: "clock" as const,
                      label: `${count("planned")} ${count("planned") === 1 ? "planificada" : "planificadas"}`,
                    },
                  ]
                : []),
              ...(totalMinutes ? [{ icon: "stopwatch" as const, label: durLabel(totalMinutes) }] : []),
            ]}
          />
          {filled.length > 0 ? (
            <View className="gap-1.5">
              {filled.slice(0, 6).map((l) => {
                const st = WORK_STATUS_STYLE[l.status];
                return (
                  <View key={l.id} className="flex-row items-center gap-2.5 px-1">
                    <PortalIcon name={st.icon} size={13} color={st.color} />
                    <Text numberOfLines={1} className="min-w-0 flex-1 text-[13px] text-foreground">
                      {l.title.trim()}
                    </Text>
                    {Number(l.minutes) ? (
                      <Text className="text-[11px] text-muted">{durLabel(Number(l.minutes))}</Text>
                    ) : null}
                  </View>
                );
              })}
              {filled.length > 6 ? (
                <Text className="px-1 text-[11.5px] text-muted">
                  y {filled.length - 6} más
                </Text>
              ) : null}
            </View>
          ) : null}
        </>
      ),
    },
  ];

  const willNotify = count("done") + count("doing") > 0;
  const shift = nextShiftStart();

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Reporte diario"
      title="Reporte del día"
      steps={steps}
      index={step}
      onIndexChange={setStep}
      finalAction={
        <FinishAction
          kind="hold"
          label="Mantén para publicar el reporte"
          completedLabel="Publicando…"
          icon="list-check"
          busy={busy}
          ask={
            willNotify
              ? {
                  title: "¿Le avisamos?",
                  description: "Es un solo aviso con lo hecho ese día.",
                  choices: notifyChoices({
                    now: {
                      label: "Publicar y avisar",
                      description: `Le llega «${reportName}» al teléfono.`,
                    },
                    later: shiftOption(shift.text),
                    silent: {
                      label: "Publicar sin avisar",
                      description: "Lo verá en su cronología cuando abra el portal.",
                    },
                  }),
                }
              : null
          }
          onFinish={(choice) =>
            choice === "later" ? save(true, shift.iso) : save(choice !== "silent")
          }
        />
      }
    />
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

/** Lo que ya tiene subido una publicación, con su portada la primera. */
function assetsOf(content?: PortalContent | null): Adjunto[] {
  const list = (content?.assets ?? []).map((a) => (typeof a === "string" ? { path: a } : a)).filter((a) => a?.path || a?.url);
  const cover = content?.image_url?.trim();
  if (cover && !list.some((a) => (a.path || a.url) === cover)) list.unshift({ path: cover });
  return list.map((asset) => ({ asset }));
}

function ContentFormHoja({
  content,
  preDate,
}: {
  content?: PortalContent | null;
  preDate?: string;
}): JSX.Element {
  const { closeOverlay, createContent, removeContent, studio, data } = usePortal();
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
    content?.date || (preDate && (studio || preDate >= todayIso()) ? preDate : addDaysIso(todayIso(), studio ? 1 : 3))
  );
  const [time, setTime] = useState(content?.time?.slice(0, 5) || "18:00");
  const [channels, setChannels] = useState<string[]>(initialChannels);
  const [format, setFormat] = useState(content?.format || (studio ? "reel" : "post"));
  const [status, setStatus] = useState(content?.status || (studio ? "review" : "idea"));

  // Estrategia
  const [funnel, setFunnel] = useState(content?.funnel || "");
  const [pillar, setPillar] = useState(content?.pillar || "");
  const [campaign, setCampaign] = useState(content?.campaign || "");
  const [objective, setObjective] = useState(content?.objective || "");
  const [cta, setCta] = useState(content?.cta || "");

  // Texto
  const [caption, setCaption] = useState(content?.caption || "");
  const [hashtags, setHashtags] = useState(content?.hashtags || "");

  // Producción según el formato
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
  const [adjuntos, setAdjuntos] = useState<Adjunto[]>(() => assetsOf(content));
  // Solo al editar: si el cambio (a «Revisión» o «Publicado») debe avisar.
  const [notify, setNotify] = useState(false);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);
  const [prodTab, setProdTab] = useState("copy");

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
    title?: string;
    channels?: string[];
    channel?: string;
    format?: string;
    funnel?: string;
    duration?: string;
    script?: string;
    slides?: string[];
    cta?: string;
  }): void {
    if (tpl.title) setTitle(tpl.title);
    if (tpl.channels?.length) setChannels(tpl.channels);
    else if (tpl.channel) setChannels([tpl.channel]);
    if (tpl.format) setFormat(tpl.format);
    if (tpl.funnel) setFunnel(tpl.funnel);
    if (tpl.cta) setCta(tpl.cta);
    if (tpl.duration) setDuration(tpl.duration);
    if (tpl.script) setScript(tpl.script);
    if (tpl.slides?.length) setSlides(tpl.slides);
    toast.show({ label: "Plantilla aplicada", variant: "default" });
  }

  const isVideo = format === "reel" || format === "video";
  const isSlides = format === "carrusel" || format === "historia";
  const isDesign = format === "post";
  const isArticle = format === "articulo";
  const linkOk = !link.trim() || isValidUrl(link);
  const lastStep = studio ? 3 : 1;
  const who = data?.client.name || "El cliente";
  const statusMeta =
    CONTENT_STATUS_STEPS.find((s) => s.id === status) || CONTENT_STATUS_STEPS[0];
  const formatMeta = FORMAT_OPTIONS.find((f) => f.id === format) || FORMAT_OPTIONS[0];
  const funnelMeta = FUNNEL_OPTIONS.find((f) => f.id === funnel);
  const channelText = channels
    .map((c) => CHANNEL_OPTIONS.find((o) => o.id === c)?.label || c)
    .join(" · ");

  function addRef(): void {
    const clean = refInput.trim();
    if (!isValidUrl(clean)) {
      toast.show({ label: "Pega un enlace que empiece por https://", variant: "warning" });
      return;
    }
    setRefs((prev) => [...prev, { url: clean, label: hostOfUrl(clean) }]);
    setRefInput("");
  }

  async function save(notifyNow: boolean): Promise<boolean> {
    if (!title.trim()) {
      toast.show({ label: "Ponle un título a la publicación.", variant: "warning" });
      setStep(0);
      return false;
    }
    if (channels.length === 0) {
      toast.show({ label: "Elige al menos una red.", variant: "warning" });
      setStep(studio ? 0 : 1);
      return false;
    }
    if (!linkOk) {
      toast.show({ label: "El enlace de la pieza debe empezar por https://", variant: "warning" });
      setStep(lastStep);
      return false;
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
        media: adjuntos,
        notify: studio ? notifyNow : false,
      });
      toast.show({
        label: content
          ? "Publicación actualizada"
          : !studio
            ? "Idea enviada al estudio"
            : notifyNow
              ? status === "review"
                ? `Enviada a revisión: ${who} ya tiene el aviso`
                : `Añadida: ${who} ya tiene el aviso`
              : "Añadida al calendario sin avisar",
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const dateField = (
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
  );
  const timeField = (
    <TimeQuickPicker
      label="Hora de publicación"
      value={time}
      onChange={setTime}
      presets={["09:00", "12:00", "15:00", "18:00", "20:00", "21:00"]}
    />
  );
  const channelsField = (
    <ChipGroup
      label="Redes"
      description="Puedes elegir varias redes para la misma pieza."
      multiple
      options={studio ? CHANNEL_OPTIONS : CHANNEL_OPTIONS.slice(0, 5)}
      value={channels}
      onChange={(v) => setChannels(Array.isArray(v) ? v : [v])}
    />
  );
  const formatField = (
    <DropdownSelect label="Formato" options={FORMAT_OPTIONS} value={format} onChange={setFormat} />
  );

  const mediaField = (
    <AdjuntosField
      label="Imágenes y vídeos"
      value={adjuntos}
      onChange={(next) => {
        setAdjuntos(next);
        // Varias imágenes juntas son un carrusel; si luego lo cambia, se respeta.
        if (!content && format === "post" && next.length > 1) setFormat("carrusel");
      }}
      hint={studio ? "La primera es la portada. En un carrusel, van en este orden." : "Sube fotos o un carrusel entero. Salen en el orden en que las elijas."}
    />
  );

  const prodLabel = isVideo
    ? "Grabación"
    : isSlides
      ? format === "carrusel"
        ? "Diapositivas"
        : "Pantallas"
      : isArticle
        ? "Esquema"
        : "Producción";

  const productionFields = (
    <>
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
                accessibilityLabel={`Quitar la ${format === "carrusel" ? "diapositiva" : "pantalla"} ${idx + 1}`}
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
    </>
  );

  const studioSteps: FlowStep[] = [
    {
      id: "pieza",
      title: "La pieza",
      icon: "picture",
      canContinue: title.trim().length > 0 && channels.length > 0,
      hint: !title.trim() ? "Ponle un título" : "Elige al menos una red",
      content: (
        <>
          {!content ? (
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
            label="Título"
            value={title}
            onChangeText={setTitle}
            placeholder="Reel: así preparamos tu pedido"
          />
          {channelsField}
          {formatField}
        </>
      ),
    },
    {
      id: "fecha",
      title: "Fecha y etapa",
      icon: "calendar",
      content: (
        <>
          {dateField}
          {timeField}
          <StatusStepper
            scrollable
            label="Estado actual"
            steps={CONTENT_STATUS_STEPS}
            value={status}
            onChange={setStatus}
          />
          <FlowNote>
            En «Revisión», el cliente recibe el botón para aprobarla o pedir cambios.
          </FlowNote>
        </>
      ),
    },
    {
      id: "produccion",
      title: "Texto y producción",
      icon: "pencil",
      content: (
        <>
          <Segment
            items={[
              { id: "copy", label: "Copy" },
              { id: "produccion", label: prodLabel },
              { id: "estrategia", label: "Estrategia" },
            ]}
            value={prodTab}
            onChange={setProdTab}
          />
          {prodTab === "copy" ? (
            <>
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
            </>
          ) : prodTab === "produccion" ? (
            productionFields
          ) : (
            <>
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
            </>
          )}
        </>
      ),
    },
    {
      id: "material",
      title: "Material y revisión",
      icon: "paperclip",
      content: (
        <>
          {mediaField}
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
                    accessibilityLabel={`Quitar la referencia ${r.label}`}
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
          {content ? (
            <SwitchRow
              label="Avisar al teléfono"
              description="Si la pasas a «Revisión» o «Publicado», le llega el aviso."
              icon="bell"
              value={notify}
              onChange={setNotify}
            />
          ) : null}
          <FlowSummary
            eyebrow={statusMeta.label}
            icon={statusMeta.icon}
            color={statusMeta.color}
            title={title.trim() || "Sin título"}
            body={caption.trim() || undefined}
            chips={[
              { icon: "calendar", label: `${formatWeekDay(date)} · ${time}` },
              { icon: formatMeta.icon, label: formatMeta.label, color: formatMeta.color },
              ...(channelText ? [{ icon: "globe" as const, label: channelText }] : []),
              ...(funnelMeta
                ? [{ icon: funnelMeta.icon, label: funnelMeta.label, color: funnelMeta.color }]
                : []),
            ]}
          />
        </>
      ),
    },
  ];

  const clientSteps: FlowStep[] = [
    {
      id: "idea",
      title: "Tu idea",
      icon: "bulb",
      canContinue: title.trim().length > 0,
      hint: "Ponle un título",
      content: (
        <>
          <FieldBox
            label="Título"
            value={title}
            onChangeText={setTitle}
            placeholder="Reel: así preparamos tu pedido"
          />
          <FieldBox
            label="La idea"
            value={notes}
            onChangeText={setNotes}
            multiline
            placeholder="Qué se ve, qué dice, por qué ahora…"
          />
          {mediaField}
          <FieldBox
            label="Un ejemplo que te guste (opcional)"
            value={refInput}
            onChangeText={setRefInput}
            placeholder="https://…"
            autoCapitalize="none"
            keyboardType="url"
          />
        </>
      ),
    },
    {
      id: "cuando",
      title: "Cuándo y dónde",
      icon: "calendar",
      content: (
        <>
          {dateField}
          {timeField}
          {channelsField}
          {formatField}
          <FlowNote icon="paper-plane">
            Le llega al estudio como idea para prepararla y enviártela a revisar.
          </FlowNote>
        </>
      ),
    },
  ];

  const finalAction = content ? (
    <EditFooter
      busy={busy}
      onSave={() => void save(notify)}
      remove={
        studio && content.id
          ? {
              title: "¿Borrar esta publicación?",
              message: `«${content.title}» se eliminará del calendario.`,
              run: async () => {
                setBusy(true);
                try {
                  await removeContent(content.id);
                  toast.show({ label: "Publicación borrada", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            }
          : undefined
      }
    />
  ) : studio ? (
    <FinishAction
      kind="hold"
      label="Mantén para añadir al calendario"
      completedLabel="Guardando…"
      icon="calendar"
      busy={busy}
      ask={
        status === "review"
          ? {
              title: "¿Le pedimos que la revise?",
              description: `${who} la tendrá en su calendario con el botón para aprobarla.`,
              choices: notifyChoices({
                now: {
                  label: "Pedir su aprobación ahora",
                  description: "Le llega «Para revisar» al teléfono en este momento.",
                },
                later: {
                  label: "Cuando empiece su turno",
                  description:
                    "Sin aviso ahora: si no la ha revisado, el recordatorio de las 9:00 se la pide.",
                },
              }),
            }
          : {
              title: "¿Le avisamos?",
              description: `${who} la verá en su calendario y en su agenda.`,
              choices: notifyChoices({
                now: {
                  label: "Añadir y avisar",
                  description: "Le llega «Nuevo en tu calendario» al teléfono.",
                },
                silent: {
                  label: "Añadir sin avisar",
                  description: "La verá en su agenda cuando abra el portal.",
                },
              }),
            }
      }
      onFinish={(choice) => save(choice === "now")}
    />
  ) : (
    <FinishAction
      kind="hold"
      label="Mantén para proponer"
      completedLabel="Enviando…"
      icon="bulb"
      busy={busy}
      onFinish={() => save(false)}
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Calendario de contenido"
      title={content ? "Editar publicación" : studio ? "Nueva publicación" : "Proponer publicación"}
      dirty={adjuntos.some((a) => "file" in a)}
      steps={studio ? studioSteps : clientSteps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(content)}
      finalAction={finalAction}
    />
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

  async function save(opts: { notify: boolean; due?: string }): Promise<boolean> {
    if (!title.trim()) {
      toast.show({ label: "Escribe qué necesitas del cliente.", variant: "warning" });
      setStep(0);
      return false;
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
            : due
              ? `Petición creada: le llega ${morningReminderText(due)}`
              : "Petición creada sin avisar",
        description: !task && due ? `Vence el ${formatShortDate(due)}` : undefined,
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const expectsMeta = EXPECTS_OPTIONS.find((o) => o.id === expects) || EXPECTS_OPTIONS[0];
  const prio = PRIORITY_META[priority] || PRIORITY_META.normal;
  const fallbackDue = addDaysIso(todayIso(), 1);
  const dueForAlert = dueDate || fallbackDue;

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
          <FlowSummary
            title={title.trim() || "Sin título"}
            body={description.trim() || undefined}
            chips={[
              { icon: expectsMeta.icon, label: expectsMeta.label, color: expectsMeta.color },
              {
                icon: "calendar",
                label: dueDate ? `Vence ${formatShortDate(dueDate)}` : "Sin fecha",
              },
              { icon: "flame", label: prio.label, color: prio.color },
            ]}
          />
          {task ? (
            <SwitchRow
              label="Avisar al teléfono"
              description="Le llega de nuevo la notificación con los cambios."
              icon="bell"
              value={notify}
              onChange={setNotify}
            />
          ) : (
            <FlowNote>
              Desliza para pedirlo; luego eliges si le avisamos ahora o cuando empiece su turno,
              con el recordatorio de las 9:00.
            </FlowNote>
          )}
        </>
      ),
    },
  ];

  const finalAction = task ? (
    <EditFooter
      busy={busy}
      onSave={() => void save({ notify })}
      remove={
        task.id
          ? {
              title: "¿Borrar esta petición?",
              message: `«${task.title}» dejará de aparecer en el portal.`,
              run: async () => {
                setBusy(true);
                try {
                  await removeTask(task.id);
                  toast.show({ label: "Petición borrada", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="slide"
      label="Desliza para pedir"
      completedLabel="Enviando…"
      icon="paper-plane"
      busy={busy}
      ask={{
        title: "¿Cómo le avisamos?",
        description: `${data?.client.name || "El cliente"} verá la petición en su portal.`,
        choices: notifyChoices({
          now: {
            label: "Avisar ahora",
            description: "Le llega una notificación al teléfono en este momento.",
          },
          later: {
            label: "Cuando empiece su turno",
            description: `Sin aviso ahora: le llega ${morningReminderText(dueForAlert)}, con lo que tiene pendiente${dueDate ? "" : " (vencerá mañana)"}.`,
          },
          silent: dueDate
            ? undefined
            : {
                label: "Solo dejarla en su lista",
                description: "Sin avisos ni fecha: la verá cuando abra su portal.",
              },
        }),
      }}
      onFinish={(choice) =>
        choice === "later"
          ? save({ notify: false, due: dueForAlert })
          : save({ notify: choice === "now" })
      }
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Peticiones"
      title={task ? "Editar petición" : "Pedirle algo al cliente"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(task)}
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
  const { closeOverlay, createResource, removeResource, studio, data } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const [sourceMode, setSourceMode] = useState<"file" | "link">(
    resource ? (resource.storage_path && !resource.url ? "file" : "link") : studio ? "link" : "file",
  );
  const [file, setFile] = useState<PickedPortalFile | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [url, setUrl] = useState(resource?.url || "");
  const [title, setTitle] = useState(resource?.title || "");
  const [kind, setKind] = useState(resource?.kind || "link");
  const [category, setCategory] = useState(
    resource?.category || (studio ? "Marca" : "Del cliente"),
  );
  const [description, setDescription] = useState(resource?.description || "");
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);

  const who = data?.client.name || "El cliente";
  const cleanUrl = url.trim();
  const sourceOk =
    sourceMode === "file"
      ? Boolean(file || resource?.storage_path)
      : isValidUrl(cleanUrl);
  const kindMeta = RESOURCE_KIND_OPTIONS.find((k) => k.id === kind) || RESOURCE_KIND_OPTIONS[0];
  const catMeta = RESOURCE_CAT_OPTIONS.find((c) => c.id === category);
  const shift = nextShiftStart();

  function onUrlChange(next: string): void {
    setUrl(next);
    if (/youtu|vimeo|loom/i.test(next)) setKind("video");
    else if (/\.pdf($|\?)|docs\.google/i.test(next)) setKind("doc");
    else if (/\.(png|jpe?g|webp|svg)($|\?)/i.test(next)) setKind("image");
  }

  async function pickResourceFile(source: "gallery" | "camera" | "document"): Promise<void> {
    try {
      const picked = await pickPortalMedia(source);
      if (!picked) return;
      setFile(picked);
      setKind(picked.kind);
      if (!title.trim()) {
        setTitle(picked.name.replace(/\.[^.]+$/, ""));
      }
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo elegir el archivo",
        variant: "warning",
      });
    }
  }

  async function save(notify: boolean, notifyAt?: string): Promise<boolean> {
    if (!sourceOk) {
      toast.show({
        label:
          sourceMode === "file"
            ? "Elige una foto, vídeo o archivo primero."
            : "Pega un enlace válido que empiece por https://",
        variant: "warning",
      });
      setStep(0);
      return false;
    }
    const finalTitle =
      title.trim() ||
      (file ? file.name.replace(/\.[^.]+$/, "") : "") ||
      (cleanUrl ? hostOfUrl(cleanUrl) : "Recurso");
    setBusy(true);
    if (sourceMode === "file" && file) setProgress(0);
    try {
      await createResource({
        id: resource?.id,
        title: finalTitle,
        kind: sourceMode === "file" && file ? file.kind : kind,
        category: category.trim() || "General",
        url: sourceMode === "link" ? cleanUrl || undefined : undefined,
        file: sourceMode === "file" && file ? file : undefined,
        onProgress: sourceMode === "file" && file ? (r) => setProgress(r) : undefined,
        description: description.trim() || undefined,
        notify,
        ...(notifyAt ? { notify_at: notifyAt } : {}),
      });
      toast.show({
        label: resource
          ? "Recurso actualizado"
          : !studio
            ? "Compartido con el estudio"
            : notifyAt
              ? `Compartido: le llega ${nextShiftStart().text}`
              : notify
                ? `Compartido: ${who} ya tiene el aviso`
                : "Recurso añadido sin avisar",
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  const steps: FlowStep[] = [
    {
      id: "enlace",
      title: sourceMode === "file" ? "El archivo" : "El enlace",
      icon: sourceMode === "file" ? "attach-outline" : "link",
      canContinue: sourceOk,
      hint: sourceMode === "file" ? "Elige un archivo hasta 50 MB" : "Pega un enlace https://",
      content: (
        <>
          <Segment
            items={[
              { id: "file", label: "Archivo" },
              { id: "link", label: "Enlace" },
            ]}
            value={sourceMode}
            onChange={(id) => setSourceMode(id as "file" | "link")}
          />
          {sourceMode === "file" ? (
            <View className="gap-2.5">
              <View className="flex-row flex-wrap gap-2">
                <PillButton
                  label="Foto o vídeo"
                  icon="image-outline"
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onPress={() => void pickResourceFile("gallery")}
                />
                <PillButton
                  label="Cámara"
                  icon="camera"
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onPress={() => void pickResourceFile("camera")}
                />
                <PillButton
                  label="Documento"
                  icon="attach-outline"
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onPress={() => void pickResourceFile("document")}
                />
              </View>
              {file ? (
                <View className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5">
                  <Bubble
                    icon={
                      file.kind === "video"
                        ? "play-circle-outline"
                        : file.kind === "image"
                          ? "image-outline"
                          : "document-text-outline"
                    }
                    color={accent}
                    size={36}
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                      {file.name}
                    </Text>
                    <Text className="text-[11.5px] text-muted">
                      {[kindMeta.label, formatFileSize(file.size)].filter(Boolean).join(" · ")}
                    </Text>
                  </View>
                  {!busy ? (
                    <ScalePressable
                      onPress={() => setFile(null)}
                      scaleTo={0.9}
                      hitSlop={8}
                      accessibilityLabel="Quitar archivo"
                      className="p-1.5"
                    >
                      <PortalIcon name="xmark" size={14} color={muted} />
                    </ScalePressable>
                  ) : null}
                </View>
              ) : resource?.storage_path ? (
                <Text className="text-[12px] text-muted">
                  Archivo actual: {resource.file_name || "adjunto subido"}. Elige otro si quieres reemplazarlo.
                </Text>
              ) : (
                <Text className="text-[12px] text-muted">
                  Hasta 50 MB (fotos, vídeos, PDF, manuales o carpetas ZIP).
                </Text>
              )}
            </View>
          ) : (
            <FieldBox
              label="Enlace (URL)"
              value={url}
              onChangeText={onUrlChange}
              placeholder="https://drive.google.com/…"
              autoCapitalize="none"
              keyboardType="url"
              hint="Detecta solo si es vídeo, documento o imagen."
            />
          )}
          <FieldBox
            label="Título"
            value={title}
            onChangeText={setTitle}
            placeholder={
              file
                ? file.name.replace(/\.[^.]+$/, "")
                : cleanUrl
                  ? hostOfUrl(cleanUrl)
                  : "Manual de marca, carpeta de fotos…"
            }
          />
          <DropdownSelect
            label="Tipo de recurso"
            options={RESOURCE_KIND_OPTIONS}
            value={kind}
            onChange={setKind}
          />
        </>
      ),
    },
    {
      id: "organizar",
      title: "Organizar",
      icon: "folder",
      content: (
        <>
          <DropdownSelect
            label="Categoría"
            options={RESOURCE_CAT_OPTIONS}
            value={catMeta ? category : "General"}
            onChange={setCategory}
          />
          <FieldBox
            label="Etiqueta personalizada (opcional)"
            value={category}
            onChangeText={setCategory}
            placeholder="Marca, Guías, Accesos…"
          />
          <FieldBox
            label="Descripción (opcional)"
            value={description}
            onChangeText={setDescription}
            multiline
            placeholder="Qué contiene o instrucciones para usarlo…"
          />
          {progress != null ? (
            <View className="gap-1">
              <View className="h-1.5 overflow-hidden rounded-full bg-surface-secondary">
                <View
                  style={{
                    width: `${Math.max(4, Math.round(progress * 100))}%`,
                    backgroundColor: accent,
                  }}
                  className="h-full rounded-full"
                />
              </View>
              <Text className="text-[11px] text-muted">
                Subiendo archivo… {Math.round(progress * 100)} %
              </Text>
            </View>
          ) : null}
          <FlowSummary
            eyebrow={kindMeta.label}
            icon={kindMeta.icon}
            color={kindMeta.color}
            title={
              title.trim() ||
              (file ? file.name : "") ||
              (cleanUrl ? hostOfUrl(cleanUrl) : "Recurso")
            }
            body={description.trim() || undefined}
            chips={[
              {
                icon: catMeta?.icon || "folder",
                label: category.trim() || "General",
                color: catMeta?.color,
              },
              ...(file
                ? [
                    {
                      icon: "attach-outline" as const,
                      label: [file.name, formatFileSize(file.size)].filter(Boolean).join(" · "),
                    },
                  ]
                : cleanUrl
                  ? [{ icon: "link" as const, label: hostOfUrl(cleanUrl) }]
                  : []),
            ]}
          />
          {!studio && !resource ? (
            <FlowNote icon="paper-plane">Le llega al estudio en cuanto lo compartas.</FlowNote>
          ) : null}
        </>
      ),
    },
  ];

  const finalAction = resource ? (
    <EditFooter
      busy={busy}
      onSave={() => void save(false)}
      remove={
        studio && resource.id
          ? {
              title: "¿Borrar este recurso?",
              message: `«${resource.title}» dejará de aparecer en Recursos.`,
              run: async () => {
                setBusy(true);
                try {
                  await removeResource(resource.id);
                  toast.show({ label: "Recurso borrado", variant: "default" });
                  closeOverlay();
                } finally {
                  setBusy(false);
                }
              },
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="hold"
      label="Mantén para compartir"
      completedLabel="Compartiendo…"
      icon="folder"
      busy={busy}
      ask={
        studio
          ? {
              title: "¿Le avisamos?",
              description: `${who} lo encontrará en Documentos.`,
              choices: notifyChoices({
                now: {
                  label: "Compartir y avisar",
                  description: "Le llega «Recurso nuevo» al teléfono.",
                },
                later: shiftOption(shift.text),
                silent: {
                  label: "Compartir sin avisar",
                  description: "Lo verá en Documentos cuando abra su portal.",
                },
              }),
            }
          : null
      }
      onFinish={(choice) =>
        choice === "later" ? save(true, shift.iso) : save(choice !== "silent")
      }
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Recursos y docs"
      title={resource ? "Editar recurso" : "Añadir recurso"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(resource)}
      finalAction={finalAction}
    />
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
  const [step, setStep] = useState(0);

  const contactAction = parseContactAction(contact);
  const sourceMeta = LEAD_SOURCE_OPTIONS.find((s) => s.id === source) || LEAD_SOURCE_OPTIONS[0];
  const stageMeta =
    stage === "perdido"
      ? { label: "Perdido", color: "#ff3b30", icon: "circle-xmark" as const }
      : LEAD_PIPELINE_STEPS.find((s) => s.id === stage) || LEAD_PIPELINE_STEPS[0];
  const amount = Number(value) || 0;

  async function save(): Promise<boolean> {
    if (!name.trim()) {
      toast.show({ label: "Escribe el nombre del contacto o empresa.", variant: "warning" });
      setStep(0);
      return false;
    }
    setBusy(true);
    try {
      await saveLead({
        id: lead?.id,
        name,
        contact,
        source,
        stage,
        value: amount || undefined,
        date: date || todayIso(),
        campaign,
        notes,
      });
      toast.show({ label: lead ? "Lead actualizado" : "Lead añadido al embudo", variant: "success" });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const steps: FlowStep[] = [
    {
      id: "contacto",
      title: "Contacto y origen",
      icon: "person",
      canContinue: name.trim().length > 0,
      hint: "Escribe quién es",
      content: (
        <>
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
          {contactAction ? (
            <View className="self-start">
              <PillButton
                label={`Abrir en ${contactAction.label}`}
                icon={
                  contactAction.kind === "whatsapp"
                    ? "logo-whatsapp"
                    : contactAction.kind === "instagram"
                      ? "logo-instagram"
                      : "mail-outline"
                }
                size="sm"
                variant="secondary"
                onPress={() => void openSafeContactUrl(contactAction.url)}
              />
            </View>
          ) : null}
          <DropdownSelect
            label="Llegó por (origen)"
            options={LEAD_SOURCE_OPTIONS}
            value={source}
            onChange={setSource}
          />
        </>
      ),
    },
    {
      id: "embudo",
      title: "Embudo y valor",
      icon: "funnel",
      content: (
        <>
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
            value={Math.min(5000, amount)}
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
        </>
      ),
    },
    {
      id: "seguimiento",
      title: "Fecha y seguimiento",
      icon: "calendar",
      content: (
        <>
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
          <FlowSummary
            eyebrow={stageMeta.label}
            icon={stageMeta.icon}
            color={stageMeta.color}
            title={name.trim() || "Sin nombre"}
            body={notes.trim() || undefined}
            chips={[
              { icon: sourceMeta.icon, label: sourceMeta.label, color: sourceMeta.color },
              ...(amount
                ? [
                    {
                      icon: "circle-dollar" as const,
                      label: `$${amount.toLocaleString("es-ES")}`,
                      color: "#34c759",
                    },
                  ]
                : []),
              { icon: "calendar", label: formatShortDate(date) },
              ...(campaign.trim() ? [{ icon: "megaphone" as const, label: campaign.trim() }] : []),
            ]}
          />
        </>
      ),
    },
  ];

  const finalAction = lead ? (
    <EditFooter
      busy={busy}
      onSave={() => void save()}
      remove={
        lead.id
          ? {
              title: "¿Eliminar este lead?",
              message: `«${lead.name}» se eliminará del embudo.`,
              label: "Eliminar",
              run: async () => {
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
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="slide"
      label="Desliza para añadir al embudo"
      completedLabel="Guardando…"
      icon="funnel"
      busy={busy}
      onFinish={() => save()}
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Embudo de leads"
      title={lead ? "Editar lead" : "Nuevo lead"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(lead)}
      finalAction={finalAction}
    />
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
                onPress={() => void openSafeHttpUrl(link, { inApp: false })}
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

const MEETING_MODES: { id: string; label: string; icon: IoniconName }[] = [
  { id: "video", label: "Videollamada", icon: "video" },
  { id: "call", label: "Llamada", icon: "handset" },
  { id: "in_person", label: "Presencial", icon: "map-pin" },
];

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
  const [step, setStep] = useState(0);

  const inPerson = mode === "in_person";
  const linkOk = inPerson || !link.trim() || isValidUrl(link.trim());
  const modeMeta = MEETING_MODES.find((m) => m.id === mode) || MEETING_MODES[0];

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

  async function save(): Promise<boolean> {
    if (!topic.trim()) {
      toast.show({ label: "Escribe el tema de la reunión.", variant: "warning" });
      setStep(0);
      return false;
    }

    const finalLink = inPerson
      ? undefined
      : link.trim() || generateMeetingLink(data?.client.name, topic);

    if (finalLink && !isValidUrl(finalLink)) {
      toast.show({ label: "El enlace debe empezar por https://", variant: "warning" });
      setStep(2);
      return false;
    }

    if (studio) {
      const startsAt = buildIsoFromDateAndTime(day, time);
      if (!startsAt) {
        toast.show({ label: "Elige una fecha y hora válidas.", variant: "warning" });
        setStep(1);
        return false;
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
          place: inPerson ? place.trim() || undefined : undefined,
          notes,
          status: meeting?.status || "confirmed",
        });
        toast.show({
          label: meeting ? "Reunión actualizada" : "Reunión agendada con sala lista",
          description: meeting ? undefined : "Le llegó «Reunión confirmada» al cliente.",
          variant: "success",
        });
        closeOverlay();
        return true;
      } catch (e) {
        toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
        return false;
      } finally {
        setBusy(false);
      }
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
      setStep(1);
      return false;
    }

    setBusy(true);
    try {
      await createMeeting({
        topic,
        mode,
        duration,
        options: optionIsos,
        link: finalLink,
        place: inPerson ? place.trim() || undefined : undefined,
        notes,
        status: "requested",
      });
      toast.show({
        label: "Reunión solicitada",
        description: "El estudio elige uno de tus horarios y te confirma.",
        variant: "success",
      });
      closeOverlay();
      return true;
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se envió", variant: "danger" });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const whenStep: FlowStep = studio
    ? {
        id: "cuando",
        title: "Día y hora",
        icon: "calendar",
        content: (
          <>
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
          </>
        ),
      }
    : {
        id: "horarios",
        title: "Tus horarios",
        icon: "calendar",
        content: (
          <>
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
                      accessibilityLabel={`Quitar la opción ${idx + 1}`}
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
          </>
        ),
      };

  const steps: FlowStep[] = [
    {
      id: "tema",
      title: "Tema y formato",
      icon: "video",
      canContinue: topic.trim().length > 0,
      hint: "Escribe el tema",
      content: (
        <>
          <FieldBox
            label="Tema"
            value={topic}
            onChangeText={setTopic}
            placeholder="Revisión del calendario de diciembre"
          />
          <View className="gap-1.5">
            <Text className="text-[12px] font-semibold text-foreground">Modalidad</Text>
            <Segment
              items={MEETING_MODES.map((m) => ({ id: m.id, label: m.label }))}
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
        </>
      ),
    },
    whenStep,
    {
      id: "sala",
      title: inPerson ? "Lugar y notas" : "Sala y notas",
      icon: inPerson ? "map-pin" : "link",
      content: (
        <>
          {inPerson ? (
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
          <FieldBox
            label="Notas / agenda (opcional)"
            value={notes}
            onChangeText={setNotes}
            multiline
            placeholder="De qué quieres hablar, puntos clave o enlaces previos…"
          />
          <FlowSummary
            eyebrow={modeMeta.label}
            icon={modeMeta.icon}
            title={topic.trim() || "Sin tema"}
            body={notes.trim() || undefined}
            chips={[
              studio
                ? {
                    icon: "calendar",
                    label: `${formatWeekDay(day)} · ${formatTimeRange(time, duration)}`,
                  }
                : {
                    icon: "calendar",
                    label: `${slots.length} ${slots.length === 1 ? "horario" : "horarios"} propuestos`,
                  },
              { icon: "stopwatch", label: durLabel(duration) },
              ...(inPerson
                ? place.trim()
                  ? [{ icon: "map-pin" as const, label: place.trim() }]
                  : []
                : link.trim() && linkOk
                  ? [{ icon: "link" as const, label: hostOfUrl(link) }]
                  : []),
            ]}
          />
          {!meeting ? (
            <FlowNote icon={studio ? "bell" : "paper-plane"}>
              {studio
                ? "Le llega «Reunión confirmada» al momento y, el día de la reunión, un recordatorio a las 9:00."
                : "El estudio elige uno de tus horarios y te confirma con la sala lista."}
            </FlowNote>
          ) : null}
        </>
      ),
    },
  ];

  const finalAction = meeting ? (
    <EditFooter
      busy={busy}
      onSave={() => void save()}
      remove={
        studio && meeting.id
          ? {
              title: "¿Eliminar esta reunión?",
              message: `«${meeting.topic}» dejará de aparecer en el portal.`,
              label: "Eliminar",
              run: async () => {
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
            }
          : undefined
      }
    />
  ) : (
    <FinishAction
      kind="slide"
      label={studio ? "Desliza para agendar" : "Desliza para pedir la reunión"}
      completedLabel={studio ? "Agendando…" : "Enviando…"}
      icon="calendar"
      busy={busy}
      onFinish={() => save()}
    />
  );

  return (
    <StepHoja
      onClose={closeOverlay}
      eyebrow="Reuniones"
      title={meeting ? "Editar reunión" : studio ? "Agendar reunión" : "Pedir una reunión"}
      steps={steps}
      index={step}
      onIndexChange={setStep}
      freeNav={Boolean(meeting)}
      finalAction={finalAction}
    />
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
  const { data, studio, can, closeOverlay, openOverlay, updateMeeting, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const canRequestMeeting = studio || can("meetings.request");
  const muted = useThemeColor("muted");
  const surface = useThemeColor("surface");
  const { height: winH } = useWindowDimensions();

  const meetings = data?.meetings ?? [];
  const modeIcon = (m?: string): IoniconName =>
    m === "in_person" ? "location-outline" : m === "call" ? "call-outline" : "videocam-outline";
  const modeLabel = (m?: string): string =>
    m === "in_person" ? "Presencial" : m === "call" ? "Llamada" : "Videollamada";

  // Por estado: lo que viene, lo que falta confirmar (o reprogramar) y lo pasado.
  const nowMs = new Date().getTime();
  const endMs = (m: PortalMeeting) =>
    m.starts_at ? new Date(m.starts_at).getTime() + (m.duration || 45) * 60_000 : 0;
  const upcoming = meetings
    .filter((m) => m.status === "confirmed" && endMs(m) >= nowMs)
    .sort((a, b) => endMs(a) - endMs(b));
  const pending = meetings.filter((m) => m.status === "requested" || m.status === "declined");
  const past = meetings
    .filter((m) => !upcoming.includes(m) && !pending.includes(m))
    .sort((a, b) => endMs(b) - endMs(a));
  const [tab, setTab] = useState(() =>
    upcoming.length === 0 && pending.length > 0 ? "pendientes" : "proximas"
  );

  const card = (m: PortalMeeting) => {
    const dur = m.duration || 45;
    const statusTone =
      m.status === "confirmed"
        ? endMs(m) >= nowMs
          ? { label: "Confirmada", tone: "success" as const }
          : { label: "Pasó", tone: "default" as const }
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
          <View className="min-w-0 flex-1 flex-row items-start gap-2.5">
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
            <Text className="text-[12px] text-foreground">«{m.studio_note}» — Schwarck</Text>
          </View>
        ) : null}

        <View className="flex-row flex-wrap gap-2 pt-0.5">
          {m.link && m.status === "confirmed" && endMs(m) >= nowMs ? (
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

          {canRequestMeeting &&
          (m.status === "requested" || (m.status === "confirmed" && endMs(m) >= nowMs)) ? (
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
  };

  const page = (list: PortalMeeting[], empty: { title: string; description: string }) => (
    <ScrollShadow size={28} color={surface} className="flex-1">
      <ScrollView
        showsVerticalScrollIndicator={false}
        contentContainerStyle={{ gap: 12, paddingTop: 12, paddingBottom: 4 }}
      >
        {list.length ? (
          list.map(card)
        ) : (
          <EmptyCard icon="calendar-outline" title={empty.title} description={empty.description} />
        )}
      </ScrollView>
    </ScrollShadow>
  );

  return (
    <Hoja
      open
      onClose={closeOverlay}
      title="Reuniones"
      subtitle="Sesiones confirmadas, solicitudes y ventanas horarias"
      scroll={false}
      footer={
        canRequestMeeting ? (
          <PillButton
            label={studio ? "Agendar reunión" : "Pedir reunión"}
            icon="add"
            onPress={() => openOverlay({ type: "crear", kind: "meeting" })}
          />
        ) : undefined
      }
    >
      <View style={{ height: Math.min(winH * 0.58, 540) }}>
        <SwipeableTabs
          value={tab}
          onValueChange={setTab}
          tabs={[
            {
              value: "proximas",
              label: "Próximas",
              icon: "calendar",
              badge: upcoming.length || undefined,
              content: page(upcoming, {
                title: "Nada agendado",
                description: studio
                  ? "Pulsa Agendar reunión para asignar fecha, hora y enlace."
                  : "Pulsa Pedir reunión para proponer un tema y hasta 3 horarios.",
              }),
            },
            {
              value: "pendientes",
              label: "Pedidas",
              icon: "clock",
              badge: pending.length || undefined,
              content: page(pending, {
                title: "Nada por confirmar",
                description: studio
                  ? "Aquí llegan las reuniones que pide el cliente."
                  : "Aquí verás las reuniones que pidas hasta que te las confirmemos.",
              }),
            },
            {
              value: "pasadas",
              label: "Pasadas",
              icon: "clock-arrow-rotate-left",
              content: page(past, {
                title: "Sin historial",
                description: "Las reuniones hechas o canceladas quedan aquí.",
              }),
            },
          ]}
        />
      </View>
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
      title="Importar calendario"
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
                title: "Instrucciones JSON del calendario",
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
          las instrucciones exactas del calendario, y luego pega aquí el bloque JSON que te devuelvan.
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
                className="h-2 w-2 rounded-full"
              />
              <View className="min-w-0 flex-1">
                <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                  {r.title}
                </Text>
                <Text className="text-[11px] text-muted">
                  {[
                    formatShortDate(r.date),
                    r.time,
                    contentFormatLabel(r.format),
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
