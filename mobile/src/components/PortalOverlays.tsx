import AsyncStorage from "@react-native-async-storage/async-storage";
import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import { Chip, ListGroup, Separator, useThemeColor } from "heroui-native";
import type { JSX, MutableRefObject } from "react";
import { useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Image, Pressable, ScrollView, Share, StyleSheet, Text, View } from "react-native";
import { useUniwind } from "uniwind";

import { HojaPresence } from "@/components/HojaPresence";
import { NotificationCenterHoja } from "@/components/NotificationCenterHoja";
import { formatFileSize, pickPortalMedia, useStorageUrl } from "@/lib/portal-media";
import type { PickedPortalFile } from "@/lib/portal-media";
import { openSafeHttpUrl } from "@/lib/safe-url";
import type { ActiveOverlay, ChatAttachment, ChatRef } from "@/lib/types";
import { CommandPalette } from "@/components/CommandPalette";
import {
  ConfirmMeetingHoja,
  CreateEntityHoja,
  ImportCalendarHoja,
  ReunionesListHoja,
} from "@/components/PortalCreationDrawers";
import {
  ApprovalCard,
  Bubble,
  ChatMessage,
  ChatThread,
  ChatTyping,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  HorizontalScrollShadow,
  KpiGrid,
  PillButton,
  PortalIcon,
  PortalLogo,
  ProgressRing,
  ScalePressable,
  SearchBar,
  Segment,
  StatusStepper,
  SwitchRow,
  TagPill,
  Tone,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import {
  CHANNEL_META,
  CONTENT_STATUS_META,
  DOC_STATUS_META,
  DOC_TYPE_META,
  LEAD_STAGE_META,
  POST_KIND_META,
  RESOURCE_KIND_META,
  VERDICT_META,
  addDaysIso,
  dueInfo,
  foldText,
  formatAgo,
  formatDayHeading,
  formatCompact,
  formatDateTime,
  formatMinutes,
  formatMoney,
  formatMonthFull,
  formatShortDate,
  shiftMonthYm,
  todayIso,
  contentFormatLabel,
} from "@/lib/format";
import {
  CLIENT_WIDGET_CATALOG,
  SHORTCUT_CATALOG,
  STUDIO_WIDGET_CATALOG,
} from "@/lib/home-catalog";
import { markThreadRead, unreadByThread, useChatRead } from "@/lib/chat-read";
import { useChatLive } from "@/lib/chat-live";
import { pickPhoto } from "@/lib/negocio-media";
import type { PickedPhoto } from "@/lib/negocio-media";
import { CompartirHoja } from "@/components/Compartir";
import { ChoicePopover } from "@/components/PortalFlow";
import { piezaDelPortal } from "@/lib/compartir-piezas";
import type { PiezaCompartida } from "@/lib/compartir";
import { ngUid } from "@/lib/negocio-calc";
import { useOpciones } from "@/lib/opciones";
import { targetRatingMonth } from "@/lib/portal-perms";
import { setChatOnScreen } from "@/lib/avisos";
import { usePortal, usePortalOverlay } from "@/lib/portal-store";
import { useToast } from "@/components/PortalToast";

/** Lo que se escribe solo cuando el mensaje es una foto o una mención (la web lee este texto). */
function autoBody(photos: number, refs: ChatRef[]): string {
  if (photos) return photos > 1 ? "Fotos adjuntas" : "Foto adjunta";
  if (refs.length) return `Sobre ${refs.map((r) => `«${r.title}»`).join(", ")}`;
  return "";
}

const REF_META: Record<ChatRef["target"], { icon: IoniconName; color: string; label: string }> = {
  content: { icon: "sparkles", color: "#00b8d4", label: "Pieza" },
  task: { icon: "tray", color: "#ff9800", label: "Petición" },
  post: { icon: "megaphone", color: "#9c27b0", label: "Anuncio" },
  meeting: { icon: "video", color: "#7c4dff", label: "Reunión" },
};

function ChatPhotoViewerHoja({
  uri,
  onClose,
}: {
  uri: string | null;
  onClose: () => void;
}): JSX.Element {
  return (
    <HojaPresence presenceKey={uri ? "viewer" : null}>
      {uri ? (
        <Hoja
          open
          onClose={onClose}
          eyebrow="Chat"
          title="Foto"
          footer={
            <PillButton
              label="Compartir"
              icon="arrow-shape-turn-up-right"
              variant="secondary"
              onPress={() => void Share.share({ url: uri, message: uri })}
            />
          }
        >
          <View className="overflow-hidden rounded-2xl bg-default">
            <Image source={{ uri }} resizeMode="contain" style={{ width: "100%", height: 420 }} />
          </View>
        </Hoja>
      ) : null}
    </HojaPresence>
  );
}

function collectContentMedia(item: {
  image_url?: string | null;
  assets?: ({ path?: string | null; url?: string | null; kind?: string | null; name?: string | null } | string)[] | null;
}): { path: string; isVideo: boolean }[] {
  const out: { path: string; isVideo: boolean }[] = [];
  const push = (raw?: string | null, kind?: string | null) => {
    const p = String(raw || "").trim();
    if (!p || out.some((x) => x.path === p)) return;
    const isVideo =
      kind === "video" || /\.(mp4|mov|webm|m4v)(\?|$)/i.test(p);
    out.push({ path: p, isVideo });
  };
  push(item.image_url, null);
  if (Array.isArray(item.assets)) {
    for (const a of item.assets) {
      if (typeof a === "string") push(a, null);
      else if (a && typeof a === "object") push(a.path || a.url, a.kind);
    }
  }
  return out;
}

/**
 * Una imagen de la publicación, siempre entera: quien la aprueba tiene que verla toda. Sola,
 * el marco toma su proporción (entre 4:5 y panorámica); en un carrusel el marco es 4:5. Lo que
 * sobre alrededor, en una historia por ejemplo, se rellena con la misma imagen desenfocada.
 */
function ContentMediaSlide({
  path,
  isVideo,
  width,
  index,
  total,
  onPress,
}: {
  path: string;
  isVideo: boolean;
  /** Ancho fijo dentro de un carrusel; sin él ocupa todo el ancho. */
  width?: number;
  index: number;
  total: number;
  onPress: (uri: string) => void;
}): JSX.Element {
  const url = useStorageUrl(path);
  const muted = useThemeColor("muted");
  const [ratio, setRatio] = useState(isVideo ? 1.6 : 0.8);
  return (
    <ScalePressable
      onPress={() => {
        if (url && !isVideo) onPress(url);
      }}
      scaleTo={0.99}
      className="relative overflow-hidden rounded-2xl border border-border bg-surface-secondary"
      style={{ width: width ?? "100%", aspectRatio: width ? 0.8 : ratio }}
    >
      {url && !isVideo ? (
        <>
          <Image source={{ uri: url }} resizeMode="cover" blurRadius={22} style={[StyleSheet.absoluteFill, { opacity: 0.55 }]} />
          <Image
            source={{ uri: url }}
            resizeMode="contain"
            onLoad={(e) => {
              const size = e.nativeEvent.source;
              if (size?.width && size?.height) setRatio(Math.min(1.91, Math.max(0.8, size.width / size.height)));
            }}
            style={{ width: "100%", height: "100%" }}
          />
        </>
      ) : (
        <View className="flex-1 items-center justify-center gap-1.5">
          <PortalIcon name={isVideo ? "videocam-outline" : "image-outline"} size={28} color={muted} />
          <Text className="text-[11.5px] text-muted">
            {isVideo ? "Vídeo adjunto" : "Cargando visual…"}
          </Text>
        </View>
      )}
      {total > 1 ? (
        <View className="absolute right-2.5 top-2.5 rounded-full bg-black/65 px-2.5 py-1">
          <Text className="text-[10.5px] font-semibold text-white">
            {index + 1} / {total}
          </Text>
        </View>
      ) : null}
      {url && !isVideo ? (
        <View className="absolute bottom-2.5 right-2.5 flex-row items-center gap-1 rounded-full bg-black/60 px-2 py-1">
          <PortalIcon name="open-outline" size={11} color="#ffffff" />
          <Text className="text-[10px] font-medium text-white">Ampliar</Text>
        </View>
      ) : null}
    </ScalePressable>
  );
}

function PiezaHoja({ id }: { id: string }): JSX.Element | null {
  const {
    data,
    studio,
    can,
    closeOverlay,
    openOverlay,
    verdictContent,
    updateContent,
    duplicateContent,
    removeContent,
    addComment,
    openResourceUrl,
  } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const [note, setNote] = useState("");
  const [comment, setComment] = useState("");
  const [changing, setChanging] = useState(false);
  const [busy, setBusy] = useState(false);
  const [viewer, setViewer] = useState<string | null>(null);
  const [share, setShare] = useState<PiezaCompartida | null>(null);

  const item = (data?.content ?? []).find((c) => c.id === id);
  const comments = useMemo(
    () => (data?.comments ?? []).filter((c) => c.target === "content" && c.target_id === id),
    [data?.comments, id],
  );

  const pendingQueue = useMemo(
    () =>
      (data?.content ?? [])
        .filter((c) => c.status === "review" && !c.client_verdict)
        .sort((a, b) =>
          `${a.date || ""}${a.time || ""}`.localeCompare(`${b.date || ""}${b.time || ""}`),
        ),
    [data?.content],
  );
  const nextPending = useMemo(
    () => pendingQueue.find((c) => c.id !== id) ?? null,
    [pendingQueue, id],
  );

  if (!item) return null;
  const current = item;

  const st = CONTENT_STATUS_META[current.status] ?? {
    label: current.status,
    tone: "default" as const,
  };
  const verdict = current.client_verdict ? VERDICT_META[current.client_verdict] : null;
  const channels = current.channels?.length
    ? current.channels
    : current.channel
      ? [current.channel]
      : [];
  const canApprove = can("content.approve");
  const canReject = can("content.reject");
  const canComment = can("comment");
  const canDecide =
    !studio &&
    (canApprove || canReject) &&
    (current.status === "review" || !current.client_verdict || changing);
  const prod = (current.production || {}) as {
    headline?: string;
    design_notes?: string;
    slides?: string[];
    frames?: string[];
    outline?: string;
    keyword?: string;
  };
  const prodSlides = prod.slides?.length ? prod.slides : prod.frames?.length ? prod.frames : [];
  const refs = current.refs ?? [];

  async function decide(v: "approved" | "changes" | "rejected"): Promise<void> {
    setBusy(true);
    try {
      await verdictContent(id, v, note);
      setNote("");
      setChanging(false);
      toast.show({
        label:
          v === "approved"
            ? "Pieza aprobada"
            : v === "changes"
              ? "Solicitud de cambios enviada"
              : "Pieza marcada como descartada",
        variant: v === "approved" ? "success" : v === "changes" ? "warning" : "danger",
      });
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo guardar",
        variant: "danger",
      });
    } finally {
      setBusy(false);
    }
  }

  async function sendComment(): Promise<void> {
    if (!comment.trim()) return;
    setBusy(true);
    try {
      await addComment("content", id, comment);
      setComment("");
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "Error al comentar",
        variant: "danger",
      });
    } finally {
      setBusy(false);
    }
  }

  const openChatRef = (r: ChatRef) => {
    if (r.target === "content") openOverlay({ type: "pieza", id: r.id });
    else if (r.target === "task") {
      const task = data?.tasks.find((t) => t.id === r.id) || null;
      if (studio) openOverlay({ type: "crear", kind: "task", task });
      else if (can("tasks.submit") || can("send")) openOverlay({ type: "enviar", taskId: r.id });
      else openOverlay({ type: "chat", target: "task", targetId: r.id });
    } else if (r.target === "meeting") {
      const m = data?.meetings.find((x) => x.id === r.id);
      openOverlay(
        studio && m?.status === "requested" ? { type: "confirmar-reunion", id: r.id } : { type: "reuniones" },
      );
    } else {
      openOverlay({ type: "chat", target: "post", targetId: r.id });
    }
  };

  return (
    <>
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={[contentFormatLabel(item.format) || "Publicación", item.pillar].filter(Boolean).join(" · ")}
      title={item.title}
      subtitle={[
        channels.map((ch) => CHANNEL_META[ch]?.label || ch).join(", "),
        formatShortDate(item.date),
        item.time?.slice(0, 5),
      ]
        .filter(Boolean)
        .join(" · ")}
      footer={
        !studio && nextPending ? (
          <View className="w-full flex-row items-center justify-between gap-2">
            <Text className="flex-1 text-[12px] text-muted" numberOfLines={1}>
              {pendingQueue.length === 1 && current.client_verdict
                ? "1 pieza más por aprobar"
                : `Siguiente: ${nextPending.title}`}
            </Text>
            <PillButton
              label={`Siguiente (${pendingQueue.filter((c) => c.id !== id).length})`}
              icon="arrow-forward"
              size="sm"
              variant={current.client_verdict ? "primary" : "secondary"}
              onPress={() => openOverlay({ type: "pieza", id: nextPending.id })}
            />
          </View>
        ) : undefined
      }
    >
      <View className="flex-row flex-wrap gap-1.5">
        <Tone label={st.label} tone={st.tone} />
        {verdict ? <Tone label={verdict.label} tone={verdict.tone} /> : null}
        {item.campaign ? <Tone label={item.campaign} tone="default" /> : null}
        <View className="flex-1" />
        <PillButton label="Compartir" icon="arrow-shape-turn-up-right" size="sm" variant="secondary" onPress={() => void piezaDelPortal(item, data?.client).then(setShare)} />
      </View>
      <CompartirHoja que={share ? { kind: "pieza", pieza: share } : null} onClose={() => setShare(null)} />

      {(() => {
        const media = collectContentMedia(current);
        if (media.length === 0) return null;
        if (media.length === 1) {
          return (
            <ContentMediaSlide
              path={media[0].path}
              isVideo={media[0].isVideo}
              index={0}
              total={1}
              onPress={setViewer}
            />
          );
        }
        return (
          <View className="gap-1.5">
            <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
              Creatividades ({media.length})
            </Text>
            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              contentContainerStyle={{ gap: 10 }}
            >
              {media.map((m, idx) => (
                <ContentMediaSlide
                  key={`${m.path}-${idx}`}
                  path={m.path}
                  isVideo={m.isVideo}
                  width={260}
                  index={idx}
                  total={media.length}
                  onPress={setViewer}
                />
              ))}
            </ScrollView>
          </View>
        );
      })()}

      {item.objective ? (
        <View className="rounded-2xl bg-surface-secondary p-3.5">
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Objetivo
          </Text>
          <Text className="mt-1 text-[13.5px] leading-5 text-foreground">{item.objective}</Text>
        </View>
      ) : null}

      {item.caption ? (
        <View className="rounded-2xl bg-surface-secondary p-3.5">
          <View className="flex-row items-center justify-between gap-2">
            <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
              Texto / Copy
            </Text>
            <ScalePressable
              onPress={() => {
                const text = [item.caption, item.hashtags].filter(Boolean).join("\n\n");
                void Share.share({ message: text });
              }}
              className="flex-row items-center gap-1 rounded-full bg-surface px-2.5 py-1"
            >
              <PortalIcon name="share-outline" size={12} color={accent} />
              <Text className="text-[11px] font-semibold text-accent">Compartir copy</Text>
            </ScalePressable>
          </View>
          <Text className="mt-1.5 text-[13.5px] leading-5 text-foreground">{item.caption}</Text>
          {item.hashtags ? (
            <Text className="mt-2 text-[12px] text-accent">{item.hashtags}</Text>
          ) : null}
        </View>
      ) : null}

      {item.script ? (
        <View className="rounded-2xl bg-surface-secondary p-3.5">
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Guion {item.duration ? `· ${item.duration}` : ""}
          </Text>
          <Text className="mt-1.5 text-[13px] leading-5 text-foreground">{item.script}</Text>
        </View>
      ) : null}

      {item.cta || item.notes ? (
        <View className="rounded-2xl bg-surface-secondary p-3.5 gap-2">
          {item.cta ? (
            <View>
              <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Llamada a la acción
              </Text>
              <Text className="mt-0.5 text-[13px] text-foreground">{item.cta}</Text>
            </View>
          ) : null}
          {item.notes ? (
            <View>
              <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Notas
              </Text>
              <Text className="mt-0.5 text-[13px] text-muted">{item.notes}</Text>
            </View>
          ) : null}
        </View>
      ) : null}

      {prod.headline || prodSlides.length > 0 || prod.design_notes || prod.outline || prod.keyword ? (
        <View className="gap-2.5 rounded-2xl bg-surface-secondary p-3.5">
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Producción y diseño
          </Text>
          {prod.headline ? (
            <View>
              <Text className="text-[11px] font-semibold text-muted">Titular en la pieza</Text>
              <Text className="mt-0.5 text-[13.5px] font-semibold text-foreground">
                {prod.headline}
              </Text>
            </View>
          ) : null}
          {prodSlides.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11px] font-semibold text-muted">
                {prod.slides?.length ? "Diapositivas" : "Pantallas"} ({prodSlides.length})
              </Text>
              {prodSlides.map((slide, i) => (
                <View key={i} className="flex-row items-start gap-2 rounded-xl bg-surface p-2.5">
                  <View className="h-5 w-5 items-center justify-center rounded-full bg-surface-secondary">
                    <Text className="text-[10.5px] font-bold text-muted">{i + 1}</Text>
                  </View>
                  <Text className="flex-1 text-[12.5px] leading-[18px] text-foreground">
                    {slide}
                  </Text>
                </View>
              ))}
            </View>
          ) : null}
          {prod.design_notes ? (
            <View>
              <Text className="text-[11px] font-semibold text-muted">Indicaciones de diseño</Text>
              <Text className="mt-0.5 text-[13px] leading-5 text-foreground">
                {prod.design_notes}
              </Text>
            </View>
          ) : null}
          {prod.outline ? (
            <View>
              <Text className="text-[11px] font-semibold text-muted">Esquema</Text>
              <Text className="mt-0.5 text-[13px] leading-5 text-foreground">{prod.outline}</Text>
            </View>
          ) : null}
          {prod.keyword ? (
            <Text className="text-[12px] text-accent">SEO: {prod.keyword}</Text>
          ) : null}
        </View>
      ) : null}

      {refs.length > 0 ? (
        <View className="gap-1.5 rounded-2xl bg-surface-secondary p-3.5">
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Referencias ({refs.length})
          </Text>
          {refs.map((r, i) => (
            <ScalePressable
              key={`${r.url}-${i}`}
              onPress={() => void openResourceUrl(r.url)}
              className="flex-row items-center gap-2 rounded-xl bg-surface px-3 py-2"
            >
              <PortalIcon name="link" size={14} color={accent} />
              <Text className="flex-1 text-[12.5px] font-medium text-accent" numberOfLines={1}>
                {r.label || r.url}
              </Text>
              <PortalIcon name="open-outline" size={13} color={muted} />
            </ScalePressable>
          ))}
        </View>
      ) : null}

      {item.link ? (
        <PillButton
          label="Abrir enlace de la pieza"
          icon="open-outline"
          variant="secondary"
          onPress={() => void openResourceUrl(item.link)}
        />
      ) : null}

      {studio ? (
        <FormCard title="Acciones de estudio" icon="git-branch-outline">
          <StatusStepper
            scrollable
            label="Etapa actual"
            steps={[
              { id: "idea", label: "Idea", color: "#8e8e93", icon: "bulb-outline" },
              { id: "production", label: "Producción", color: "#ff9800", icon: "color-palette-outline" },
              { id: "review", label: "Revisión", color: "#00b8d4", icon: "eye-outline" },
              { id: "approved", label: "Aprobado", color: "#34c759", icon: "checkmark" },
              { id: "scheduled", label: "Programado", color: "#387aff", icon: "calendar-outline" },
              { id: "published", label: "Publicado", color: "#9c27b0", icon: "rocket-outline" },
            ]}
            value={current.status}
            onChange={async (nextSt) => {
              if (nextSt === current.status) return;
              await updateContent(current.id, {
                status: nextSt,
                ...(nextSt === "review"
                  ? { client_verdict: null, client_note: null, client_verdict_at: null }
                  : null),
              });
              toast.show({
                label: `Estado: ${CONTENT_STATUS_META[nextSt]?.label || nextSt}`,
                variant: "success",
              });
            }}
          />

          <View className="gap-1.5">
            <Text className="text-[11.5px] font-semibold text-muted">Mover de día</Text>
            <View className="flex-row flex-wrap gap-1.5">
              {[
                ...(current.date
                  ? [
                      { label: "−1 día", iso: addDaysIso(current.date, -1) },
                      { label: "+1 día", iso: addDaysIso(current.date, 1) },
                    ]
                  : []),
                { label: "Hoy", iso: todayIso() },
                { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
                { label: "+1 semana", iso: addDaysIso(todayIso(), 7) },
              ].map((opt) => (
                <TagPill
                  key={opt.label}
                  label={opt.label}
                  active={current.date === opt.iso}
                  onPress={async () => {
                    await updateContent(current.id, { date: opt.iso });
                    toast.show({
                      label: `Movida al ${formatShortDate(opt.iso)}`,
                      variant: "success",
                    });
                  }}
                />
              ))}
            </View>
          </View>

          <View className="flex-row flex-wrap gap-2 pt-1">
            <PillButton
              label="Editar"
              icon="create-outline"
              size="sm"
              variant="secondary"
              onPress={() => openOverlay({ type: "crear", kind: "content", content: current })}
            />
            <PillButton
              label="Duplicar"
              icon="copy-outline"
              size="sm"
              variant="secondary"
              onPress={async () => {
                await duplicateContent(current.id);
                toast.show({ label: "Duplicada como idea", variant: "success" });
              }}
            />
            <PillButton
              label="Borrar"
              icon="trash-outline"
              size="sm"
              variant="danger-soft"
              onPress={() =>
                confirmAction({
                  title: "¿Borrar esta publicación?",
                  message: `«${current.title}» dejará de aparecer en el calendario.`,
                  confirmLabel: "Borrar",
                  onConfirm: async () => {
                    await removeContent(current.id);
                    toast.show({ label: "Publicación borrada", variant: "default" });
                    closeOverlay();
                  },
                })
              }
            />
          </View>
        </FormCard>
      ) : null}

      {!studio && (canApprove || canReject || item.client_verdict) ? (
        <ApprovalCard
          media={
            <Bubble
              icon="sparkles"
              color={CHANNEL_META[channels[0] || ""]?.color || accent}
              size={40}
            />
          }
          title="Tu visto bueno"
          subtitle={
            item.client_verdict && !changing
              ? `Decisión actual: ${verdict?.label || item.client_verdict}`
              : "Revisa la pieza y aprueba, pide cambios o descártala."
          }
          details={[
            ["Formato", contentFormatLabel(item.format) || "Publicación"],
            ["Canal", channels.map((ch) => CHANNEL_META[ch]?.label || ch).join(", ") || "General"],
            ...(item.date ? ([["Fecha", formatShortDate(item.date)]] as [string, string][]) : []),
            ...(item.pillar ? ([["Pilar", item.pillar]] as [string, string][]) : []),
          ]}
          status={
            !changing &&
            (item.client_verdict === "approved" ||
              item.client_verdict === "rejected" ||
              item.client_verdict === "changes")
              ? item.client_verdict
              : null
          }
          note={
            item.client_note
              ? { label: `Nota: «${item.client_note}»`, tone: "warning" }
              : undefined
          }
          approveLabel="Aprobar"
          rejectLabel="Descartar"
          isBusy={busy}
          onApprove={
            canDecide && canApprove && (!item.client_verdict || changing)
              ? () => void decide("approved")
              : undefined
          }
          onReject={
            canDecide && canReject && (!item.client_verdict || changing)
              ? () => void decide("rejected")
              : undefined
          }
          middle={
            canDecide && canApprove && (!item.client_verdict || changing)
              ? { label: "Pedir cambios", onPress: () => void decide("changes") }
              : undefined
          }
        >
          {canDecide && (!item.client_verdict || changing) ? (
            <FieldBox
              value={note}
              onChangeText={setNote}
              placeholder="Comentario opcional si pides ajustes…"
            />
          ) : item.client_verdict && !changing && (canApprove || canReject) ? (
            <View className="flex-row items-center justify-between">
              <Text className="text-[12px] text-muted">¿Quieres actualizar tu decisión?</Text>
              <PillButton
                label="Cambiar"
                size="sm"
                variant="secondary"
                onPress={() => setChanging(true)}
              />
            </View>
          ) : item.client_verdict ? null : (
            <Text className="text-[12px] text-muted">
              El estudio está preparando esta pieza.
            </Text>
          )}
        </ApprovalCard>
      ) : null}

      <View className="gap-2.5 pt-1">
        <View className="flex-row items-center justify-between gap-2">
          <Text className="text-[13px] font-semibold text-foreground">
            Conversación ({comments.length})
          </Text>
          <ScalePressable
            onPress={() => openOverlay({ type: "chat", target: "content", targetId: id })}
            scaleTo={0.96}
            className="flex-row items-center gap-1 rounded-full bg-surface-secondary px-2.5 py-1"
          >
            <PortalIcon name="comments" size={12} color={accent} />
            <Text className="text-[11.5px] font-semibold text-accent">Abrir en Chat</Text>
          </ScalePressable>
        </View>
        {comments.length === 0 ? (
          <Text className="text-[12px] text-muted">Todavía no hay comentarios en esta pieza.</Text>
        ) : (
          <ChatThread>
            {comments.map((c) => {
              const mine = studio ? Boolean(c.from_studio) : !c.from_studio;
              const photos = (c.attachments ?? []).map((a, i) => ({
                key: `${c.id}-${i}`,
                uri: a.path ? null : a.uri || null,
                path: a.path || null,
                width: a.width,
                height: a.height,
              }));
              const cRefs = c.refs ?? [];
              const shownText =
                c.body === autoBody(photos.length, photos.length ? [] : cRefs) ? "" : c.body;
              return (
                <ChatMessage
                  key={c.id}
                  mine={mine}
                  author={mine ? "Tú" : c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                  time={formatAgo(c.created_at)}
                  text={shownText}
                  accentColor={accent}
                  images={photos}
                  refs={cRefs.map((r) => ({
                    key: `${r.target}:${r.id}`,
                    label: r.title,
                    icon: REF_META[r.target]?.icon || "link",
                    color: REF_META[r.target]?.color || accent,
                    onPress: () => openChatRef(r),
                  }))}
                  onImagePress={setViewer}
                />
              );
            })}
          </ChatThread>
        )}

        {canComment ? (
          <View className="flex-row items-center gap-2 pt-1">
            <View className="flex-1">
              <FieldBox
                value={comment}
                onChangeText={setComment}
                placeholder="Escribe un comentario…"
                returnKeyType="send"
                onSubmitEditing={() => void sendComment()}
              />
            </View>
            <PillButton
              icon="paper-plane"
              variant="primary"
              disabled={busy || !comment.trim()}
              onPress={() => void sendComment()}
            />
          </View>
        ) : null}
      </View>
    </Hoja>
    <ChatPhotoViewerHoja uri={viewer} onClose={() => setViewer(null)} />
    </>
  );
}

function EnviarHoja({ initialTaskId }: { initialTaskId?: string | null }): JSX.Element {
  const { data, studio, can, closeOverlay, openOverlay, submitDelivery } = usePortal();
  const { toast } = useToast();

  const pending = useMemo(
    () => (data?.tasks ?? []).filter((t) => t.status === "pending"),
    [data?.tasks],
  );
  const task = initialTaskId ? pending.find((t) => t.id === initialTaskId) ?? null : null;

  const [kind, setKind] = useState<"file" | "link" | "message">(
    task?.expects === "file" ? "file" : task?.expects === "link" ? "link" : "message",
  );
  const [taskId, setTaskId] = useState<string>(task?.id || "");
  const [body, setBody] = useState("");
  const [url, setUrl] = useState("");
  const [file, setFile] = useState<PickedPortalFile | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const canSubmitHere = studio || (taskId ? can("tasks.submit") || can("send") : can("send"));

  async function pickMedia(source: "gallery" | "camera" | "document"): Promise<void> {
    try {
      const picked = await pickPortalMedia(source);
      if (picked) setFile(picked);
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo elegir el archivo",
        variant: "warning",
      });
    }
  }

  async function handleSend(): Promise<void> {
    if (!canSubmitHere) {
      toast.show({ label: "Tu rol no tiene permiso para realizar envíos.", variant: "warning" });
      return;
    }
    if (kind === "file" && !file) {
      toast.show({ label: "Elige una foto, vídeo o archivo primero.", variant: "warning" });
      return;
    }
    if (kind === "message" && !body.trim()) {
      toast.show({ label: "Escribe un mensaje primero.", variant: "warning" });
      return;
    }
    if (kind === "link" && !/^https?:\/\//i.test(url.trim())) {
      toast.show({
        label: "Pega un enlace válido (que empiece por https://).",
        variant: "warning",
      });
      return;
    }
    setBusy(true);
    if (kind === "file" && file) setProgress(0);
    try {
      await submitDelivery({
        taskId: taskId || null,
        kind: kind === "file" && file ? (file.kind === "video" ? "video" : "file") : kind,
        body: body.trim() || undefined,
        url: kind === "link" ? url.trim() : undefined,
        file: kind === "file" && file ? file : undefined,
        onProgress: kind === "file" ? (r) => setProgress(r) : undefined,
      });
      toast.show({
        label: taskId ? "Entregado. ¡Gracias!" : "Enviado a Schwarck",
        variant: "success",
      });
      closeOverlay();
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo enviar",
        variant: "danger",
      });
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={task ? "Entregar petición" : "Envío directo"}
      title={task ? task.title : "Enviar a Schwarck"}
      subtitle={
        task
          ? task.description || "Al enviarlo esta petición quedará marcada en revisión."
          : "Sube fotos, vídeos o archivos, pega un enlace o escribe un mensaje"
      }
      footer={
        <>
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={
              busy
                ? progress != null
                  ? `Subiendo ${Math.round(progress * 100)} %`
                  : "Enviando…"
                : task
                  ? "Entregar"
                  : "Enviar"
            }
            icon="paper-plane-outline"
            isLoading={busy}
            disabled={!canSubmitHere}
            onPress={() => void handleSend()}
          />
        </>
      }
    >
      {!task && !studio && can("meetings.request") ? (
        <Pressable
          onPress={() => openOverlay({ type: "reuniones" })}
          className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5 active:opacity-80"
        >
          <Bubble icon="calendar-outline" color="#34c759" size={36} />
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground">¿Mejor hablarlo?</Text>
            <Text className="text-[11.5px] text-muted">
              Pide una reunión con los horarios que te vienen bien
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={15} color={muted} />
        </Pressable>
      ) : null}

      <Segment
        items={[
          { id: "file", label: "Archivo" },
          { id: "link", label: "Enlace" },
          { id: "message", label: "Mensaje" },
        ]}
        value={kind}
        onChange={(id) => setKind(id as "file" | "link" | "message")}
      />

      {kind === "file" ? (
        <View className="gap-2.5">
          <View className="flex-row flex-wrap gap-2">
            <PillButton
              label="Foto o vídeo"
              icon="image-outline"
              size="sm"
              variant="secondary"
              disabled={busy}
              onPress={() => void pickMedia("gallery")}
            />
            <PillButton
              label="Cámara"
              icon="camera"
              size="sm"
              variant="secondary"
              disabled={busy}
              onPress={() => void pickMedia("camera")}
            />
            <PillButton
              label="Documento"
              icon="attach-outline"
              size="sm"
              variant="secondary"
              disabled={busy}
              onPress={() => void pickMedia("document")}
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
                  {[
                    file.kind === "video"
                      ? "Vídeo"
                      : file.kind === "image"
                        ? "Imagen"
                        : "Archivo",
                    formatFileSize(file.size),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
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
          ) : (
            <Text className="text-[12px] text-muted">
              Hasta 50 MB (fotos, vídeos, PDF, ZIP o cualquier documento).
            </Text>
          )}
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
        </View>
      ) : null}

      {kind === "link" ? (
        <FieldBox
          label="Enlace"
          value={url}
          onChangeText={setUrl}
          placeholder="https://drive.google.com/…"
          autoCapitalize="none"
          keyboardType="url"
        />
      ) : null}

      <FieldBox
        label={kind === "message" ? "Mensaje" : "Comentario (opcional)"}
        value={body}
        onChangeText={setBody}
        placeholder={
          kind === "message" ? "Escribe tu mensaje para el estudio…" : "Algo que debamos saber…"
        }
        multiline
      />

      {!task && pending.length > 0 ? (
        <View className="gap-2">
          <Text className="text-[12px] font-semibold text-foreground">¿Es para una petición?</Text>
          <View className="flex-row flex-wrap gap-1.5">
            <TagPill label="Nada en concreto" active={!taskId} onPress={() => setTaskId("")} />
            {pending.map((t) => (
              <TagPill
                key={t.id}
                label={t.title}
                active={taskId === t.id}
                onPress={() => setTaskId(t.id)}
              />
            ))}
          </View>
        </View>
      ) : null}
    </Hoja>
  );
}

const RECENT_SEARCH_KEY = "schwarck_portal_search_recent_v1";

function MarkedText({
  text,
  words,
  highlightBg,
}: {
  text: string;
  words: string[];
  highlightBg: string;
}): JSX.Element {
  const raw = String(text ?? "");
  if (!words.length || !raw) return <>{raw}</>;
  const folded = foldText(raw);
  const spans: [number, number][] = [];
  for (const w of words) {
    if (!w) continue;
    let i = folded.indexOf(w);
    while (i >= 0 && spans.length < 8) {
      spans.push([i, i + w.length]);
      i = folded.indexOf(w, i + w.length);
    }
  }
  if (!spans.length) return <>{raw}</>;
  spans.sort((a, b) => a[0] - b[0]);
  const parts: JSX.Element[] = [];
  let cursor = 0;
  spans.forEach(([start, end], idx) => {
    if (start < cursor) return;
    if (start > cursor) {
      parts.push(<Text key={`p-${idx}`}>{raw.slice(cursor, start)}</Text>);
    }
    parts.push(
      <Text key={`m-${idx}`} style={{ backgroundColor: highlightBg }} className="font-bold text-foreground">
        {raw.slice(start, end)}
      </Text>,
    );
    cursor = end;
  });
  if (cursor < raw.length) {
    parts.push(<Text key="tail">{raw.slice(cursor)}</Text>);
  }
  return <>{parts}</>;
}

function BuscarHoja(): JSX.Element {
  const router = useRouter();
  const { data, studio, can, closeOverlay, openOverlay, openResourceUrl } = usePortal();
  const [q, setQ] = useState("");
  const [recent, setRecent] = useState<string[]>([]);
  const [groupFilter, setGroupFilter] = useState<string>("todos");
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const highlightBg = hexWithAlpha("#ff9800", 0.28);

  useEffect(() => {
    let active = true;
    AsyncStorage.getItem(RECENT_SEARCH_KEY)
      .then((raw) => {
        if (!active || !raw) return;
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) setRecent(parsed.slice(0, 6));
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  function rememberSearch(termRaw: string): void {
    const term = termRaw.trim();
    if (!term) return;
    setRecent((prev) => {
      const next = [term, ...prev.filter((x) => foldText(x) !== foldText(term))].slice(0, 6);
      void AsyncStorage.setItem(RECENT_SEARCH_KEY, JSON.stringify(next)).catch(() => {});
      return next;
    });
  }

  function clearRecent(): void {
    setRecent([]);
    void AsyncStorage.removeItem(RECENT_SEARCH_KEY).catch(() => {});
  }

  const deferredQ = useDeferredValue(q);
  const words = useMemo(() => foldText(deferredQ.trim()).split(/\s+/).filter(Boolean), [deferredQ]);

  const hits = useMemo(() => {
    if (!words.length || !data) return [];
    const out: {
      id: string;
      group: string;
      title: string;
      sub: string;
      icon: IoniconName;
      color: string;
      at: string;
      onPress: () => void;
    }[] = [];
    const match = (s: string) => {
      const f = foldText(s);
      return words.every((w) => f.includes(w));
    };

    if (can("content.view")) {
      for (const c of data.content) {
        const chs = c.channels?.length ? c.channels : c.channel ? [c.channel] : [];
        if (
          match(
            `${c.title} ${c.caption || ""} ${c.hashtags || ""} ${c.pillar || ""} ${c.format || ""} ${c.campaign || ""} ${chs.map((k) => CHANNEL_META[k]?.label || k).join(" ")}`,
          )
        ) {
          out.push({
            id: `c-${c.id}`,
            group: "Publicaciones",
            title: c.title,
            sub: [CONTENT_STATUS_META[c.status]?.label || c.status, contentFormatLabel(c.format), formatShortDate(c.date)]
              .filter(Boolean)
              .join(" · "),
            icon: "sparkles-outline",
            color: CHANNEL_META[chs[0] || ""]?.color || "#00b8d4",
            at: c.date || "",
            onPress: () => {
              rememberSearch(q);
              openOverlay({ type: "pieza", id: c.id });
            },
          });
        }
      }
    }

    if (can("report.view")) {
      for (const w of data.work) {
        if (match(`${w.title} ${w.category || ""} ${w.description || ""}`)) {
          out.push({
            id: `w-${w.id}`,
            group: "Trabajo",
            title: w.title,
            sub: [formatShortDate(w.day), w.category, w.minutes ? formatMinutes(w.minutes) : null]
              .filter(Boolean)
              .join(" · "),
            icon: "checkmark-done-outline",
            color: "#34c759",
            at: w.day || "",
            onPress: () => {
              rememberSearch(q);
              if (studio) {
                openOverlay({ type: "crear", kind: "work", work: w });
              } else {
                closeOverlay();
                router.navigate("/agenda");
              }
            },
          });
        }
      }
    }

    if (can("timeline.view")) {
      for (const p of data.posts) {
        const meta = POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
        if (match(`${p.title} ${p.body || ""} ${p.author || ""} ${meta.label}`)) {
          out.push({
            id: `p-${p.id}`,
            group: "Anuncios y avances",
            title: p.title,
            sub: `${meta.label} · ${formatShortDate(p.occurred_at)}`,
            icon:
              p.kind === "delivery"
                ? "gift-outline"
                : p.kind === "milestone"
                  ? "trophy-outline"
                  : "megaphone-outline",
            color: meta.color,
            at: p.occurred_at || "",
            onPress: () => {
              rememberSearch(q);
              openOverlay({ type: "hilo", target: "post", id: p.id, title: p.title });
            },
          });
        }
      }
    }

    if (can("tasks.view")) {
      for (const t of data.tasks) {
        if (match(`${t.title} ${t.description || ""} ${t.client_note || ""}`)) {
          out.push({
            id: `t-${t.id}`,
            group: "Peticiones",
            title: t.title,
            sub:
              t.status === "done"
                ? "Revisada"
                : t.status === "submitted"
                  ? "En revisión"
                  : t.due_date
                    ? `Por hacer · ${formatShortDate(t.due_date)}`
                    : "Por hacer",
            icon: "file-tray-outline",
            color: "#ff9800",
            at: t.due_date || t.created_at || "",
            onPress: () => {
              rememberSearch(q);
              if (studio) {
                openOverlay({ type: "crear", kind: "task", task: t });
              } else if (t.status === "pending" && (can("tasks.submit") || can("send"))) {
                openOverlay({ type: "enviar", taskId: t.id });
              } else {
                openOverlay({ type: "chat", target: "task", targetId: t.id });
              }
            },
          });
        }
      }
    }

    if (can("resources.view")) {
      for (const r of data.resources) {
        if (match(`${r.title} ${r.description || ""} ${r.category || ""} ${r.url || ""}`)) {
          out.push({
            id: `r-${r.id}`,
            group: "Recursos",
            title: r.title,
            sub: [RESOURCE_KIND_META[r.kind || "link"]?.label, r.category].filter(Boolean).join(" · "),
            icon: "folder-outline",
            color: RESOURCE_KIND_META[r.kind || "link"]?.color || "#387aff",
            at: r.created_at || "",
            onPress: () => {
              rememberSearch(q);
              if (r.url || r.storage_path) {
                void openResourceUrl(r.url, r.storage_path);
              } else {
                closeOverlay();
                router.navigate({ pathname: "/empresa", params: { tab: "documentos" } } as unknown as Href);
              }
            },
          });
        }
      }
    }

    if (can("docs.view")) {
      for (const d of data.documents) {
        if (match(`${d.title || ""} ${d.number || ""} ${DOC_TYPE_META[d.type]?.label || ""}`)) {
          out.push({
            id: `d-${d.id}`,
            group: "Documentos",
            title: d.title || d.number || "Documento",
            sub: `${DOC_TYPE_META[d.type]?.label || d.type} · ${formatMoney(d.total, d.currency || "USD")}`,
            icon: "document-text-outline",
            color: DOC_TYPE_META[d.type]?.color || "#387aff",
            at: d.issue_date || "",
            onPress: () => {
              rememberSearch(q);
              openOverlay({ type: "documento", id: d.id });
            },
          });
        }
      }
    }

    if (can("leads.view")) {
      for (const l of data.leads) {
        if (match(`${l.name} ${l.contact || ""} ${l.campaign || ""} ${l.source || ""} ${l.notes || ""}`)) {
          out.push({
            id: `l-${l.id}`,
            group: "Leads",
            title: l.name,
            sub: [LEAD_STAGE_META[l.stage]?.label || l.stage, l.campaign, l.value ? formatMoney(l.value) : null]
              .filter(Boolean)
              .join(" · "),
            icon: "people-outline",
            color: "#9c27b0",
            at: l.date || "",
            onPress: () => {
              rememberSearch(q);
              if (can("leads.edit")) {
                openOverlay({ type: "crear", kind: "lead", lead: l });
              } else {
                closeOverlay();
                router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href);
              }
            },
          });
        }
      }
    }

    for (const m of data.meetings) {
      if (match(`${m.topic} ${m.notes || ""} ${m.studio_note || ""}`)) {
        out.push({
          id: `mt-${m.id}`,
          group: "Reuniones",
          title: m.topic,
          sub: [
            m.status === "confirmed"
              ? "Confirmada"
              : m.status === "requested"
                ? "Por confirmar"
                : m.status === "done"
                  ? "Hecha"
                  : "Cancelada",
            m.starts_at ? formatShortDate(m.starts_at) : null,
          ]
            .filter(Boolean)
            .join(" · "),
          icon: "videocam-outline",
          color: "#34c759",
          at: m.starts_at || m.created_at || "",
          onPress: () => {
            rememberSearch(q);
            if (studio && m.status === "requested") {
              openOverlay({ type: "confirmar-reunion", id: m.id });
            } else {
              openOverlay({ type: "reuniones" });
            }
          },
        });
      }
    }

    for (const cm of data.comments) {
      if (match(`${cm.body} ${cm.author || ""}`)) {
        const targetTitle =
          cm.target === "portal"
            ? `Chat directo · ${data.client.name}`
            : cm.target === "content"
              ? data.content.find((x) => x.id === cm.target_id)?.title || "Publicación"
              : cm.target === "post"
                ? data.posts.find((x) => x.id === cm.target_id)?.title || "Publicación"
                : cm.target === "task"
                  ? data.tasks.find((x) => x.id === cm.target_id)?.title || "Petición"
                  : cm.target === "meeting"
                    ? data.meetings.find((x) => x.id === cm.target_id)?.topic || "Reunión"
                    : "Hilo";
        out.push({
          id: `cm-${cm.id}`,
          group: "Conversaciones",
          title: cm.body,
          sub: `${cm.from_studio ? "Schwarck" : cm.author || "Cliente"} en «${targetTitle}»`,
          icon: "comments",
          color: accent,
          at: cm.created_at || "",
          onPress: () => {
            rememberSearch(q);
            openOverlay({ type: "chat", target: cm.target, targetId: cm.target_id });
          },
        });
      }
    }

    return out.sort((a, b) => b.at.localeCompare(a.at));
  }, [words, q, data, studio, can, accent, openOverlay, closeOverlay, openResourceUrl, router]);

  const grouped = useMemo(() => {
    const map = new Map<string, typeof hits>();
    for (const h of hits) {
      if (!map.has(h.group)) map.set(h.group, []);
      map.get(h.group)?.push(h);
    }
    return Array.from(map.entries());
  }, [hits]);

  const effectiveFilter =
    groupFilter !== "todos" && grouped.some(([g]) => g === groupFilter) ? groupFilter : "todos";
  const visibleGroups =
    effectiveFilter === "todos" ? grouped : grouped.filter(([g]) => g === effectiveFilter);

  return (
    <Hoja
      open
      onClose={closeOverlay}
      title="Buscar"
      subtitle={`En ${data?.client.name || "tu proyecto"}`}
    >
      <SearchBar
        value={q}
        onChangeText={(next) => {
          setQ(next);
          if (!next.trim()) setGroupFilter("todos");
        }}
        placeholder="Publicaciones, trabajo, leads, reuniones, chats…"
      />

      {!q.trim() ? (
        <View className="gap-3.5">
          {recent.length > 0 ? (
            <View className="gap-2">
              <View className="flex-row items-center justify-between">
                <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                  Búsquedas recientes
                </Text>
                <ScalePressable onPress={clearRecent} scaleTo={0.95}>
                  <Text className="text-[11.5px] font-semibold text-accent">Limpiar</Text>
                </ScalePressable>
              </View>
              <View className="flex-row flex-wrap gap-1.5">
                {recent.map((term) => (
                  <ScalePressable
                    key={term}
                    onPress={() => setQ(term)}
                    scaleTo={0.96}
                    className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface-secondary px-3 py-1.5"
                  >
                    <PortalIcon name="clock" size={12.5} color={muted} />
                    <Text className="text-[12.5px] font-medium text-foreground">{term}</Text>
                  </ScalePressable>
                ))}
              </View>
            </View>
          ) : null}

          <View className="gap-2">
            <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
              Accesos rápidos
            </Text>
            <View className="flex-row flex-wrap gap-2">
              {[
                {
                  label: "Reuniones",
                  icon: "videocam-outline" as IoniconName,
                  show: true,
                  onPress: () => openOverlay({ type: "reuniones" }),
                },
                {
                  label: "Informe del mes",
                  icon: "stats-chart-outline" as IoniconName,
                  show: can("metrics.view"),
                  onPress: () => openOverlay({ type: "informe" }),
                },
                {
                  label: "Proyecto",
                  icon: "cube-outline" as IoniconName,
                  show: can("project.view"),
                  onPress: () => openOverlay({ type: "proyecto" }),
                },
                {
                  label: "Calendario",
                  icon: "calendar-outline" as IoniconName,
                  show: can("content.view"),
                  onPress: () => {
                    closeOverlay();
                    router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href);
                  },
                },
                {
                  label: "Peticiones",
                  icon: "file-tray-outline" as IoniconName,
                  show: can("tasks.view"),
                  onPress: () => {
                    closeOverlay();
                    router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href);
                  },
                },
                {
                  label: "Recursos",
                  icon: "folder-outline" as IoniconName,
                  show: can("resources.view") || can("docs.view"),
                  onPress: () => {
                    closeOverlay();
                    router.navigate({ pathname: "/empresa", params: { tab: "documentos" } } as unknown as Href);
                  },
                },
              ]
                .filter((x) => x.show)
                .map((item) => (
                <ScalePressable
                  key={item.label}
                  onPress={item.onPress}
                  className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface-secondary px-3 py-2"
                >
                  <PortalIcon name={item.icon} size={13.5} color={muted} />
                  <Text className="text-[12.5px] font-semibold text-foreground">{item.label}</Text>
                </ScalePressable>
              ))}
            </View>
          </View>

          <EmptyCard
            icon="search-outline"
            title="Busca en todo el proyecto"
            description="Publicaciones, trabajo, anuncios, peticiones, recursos, documentos, leads, reuniones y conversaciones."
          />
        </View>
      ) : hits.length === 0 ? (
        <EmptyCard
          icon="search-outline"
          title="Sin resultados"
          description={`Nada coincide con «${q.trim()}». Prueba con otra palabra.`}
        />
      ) : (
        <View className="gap-3">
          <View className="flex-row items-center justify-between">
            <Text className="text-[11.5px] text-muted">
              {hits.length} {hits.length === 1 ? "resultado" : "resultados"} en {grouped.length}{" "}
              {grouped.length === 1 ? "sección" : "secciones"}
            </Text>
          </View>

          {grouped.length > 1 ? (
            <HorizontalScrollShadow surface="surface" size={24}>
              <View className="flex-row gap-1.5">
                <TagPill
                  label={`Todos · ${hits.length}`}
                  active={effectiveFilter === "todos"}
                  onPress={() => setGroupFilter("todos")}
                />
                {grouped.map(([grp, list]) => (
                  <TagPill
                    key={grp}
                    label={`${grp} · ${list.length}`}
                    active={effectiveFilter === grp}
                    onPress={() => setGroupFilter(grp)}
                  />
                ))}
              </View>
            </HorizontalScrollShadow>
          ) : null}

          <View className="gap-3.5">
            {visibleGroups.map(([grp, list]) => (
              <View key={grp} className="gap-1.5">
                <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                  {grp} · {list.length}
                </Text>
                {list.slice(0, 8).map((h) => (
                  <ScalePressable
                    key={h.id}
                    onPress={h.onPress}
                    scaleTo={0.98}
                    className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <Bubble icon={h.icon} color={h.color} size={36} />
                    <View className="min-w-0 flex-1">
                      <Text
                        className="text-[13.5px] font-semibold text-foreground"
                        numberOfLines={1}
                      >
                        <MarkedText text={h.title} words={words} highlightBg={highlightBg} />
                      </Text>
                      <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                        <MarkedText text={h.sub} words={words} highlightBg={highlightBg} />
                      </Text>
                    </View>
                    <PortalIcon name="chevron-right" size={14} color={muted} />
                  </ScalePressable>
                ))}
                {list.length > 8 ? (
                  <Text className="px-2 text-[11px] text-muted">
                    y {list.length - 8} más en {grp}: afina tu búsqueda
                  </Text>
                ) : null}
              </View>
            ))}
          </View>
        </View>
      )}
    </Hoja>
  );
}

function NovedadesHoja(): JSX.Element {
  const { data, can, closeOverlay, openOverlay, markPortalSeen } = usePortal();
  const { toast } = useToast();

  const review =
    can("content.view") && can("content.approve")
      ? (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict)
      : [];
  const asks = can("tasks.view") ? (data?.tasks ?? []).filter((t) => t.status === "pending") : [];
  const meetings = (data?.meetings ?? []).filter((m) => m.status === "confirmed").slice(0, 2);
  const posts = can("timeline.view") ? (data?.posts ?? []).slice(0, 5) : [];

  return (
    <Hoja
      open
      onClose={closeOverlay}
      title="Novedades"
      subtitle="Lo reciente y lo que espera tu respuesta"
      footer={
        <PillButton
          label="Marcar como visto"
          icon="checkmark-done-outline"
          onPress={async () => {
            await markPortalSeen();
            toast.show({ label: "Marcado como visto", variant: "success" });
            closeOverlay();
          }}
        />
      }
    >
      {review.length === 0 && asks.length === 0 && meetings.length === 0 && posts.length === 0 ? (
        <EmptyCard
          icon="notifications-off-outline"
          title="Estás al día"
          description="Te avisaremos aquí de cada avance, petición o publicación para revisar."
        />
      ) : (
        <View className="gap-2.5">
          {meetings.map((mt) => (
            <ScalePressable
              key={mt.id}
              onPress={() => openOverlay({ type: "reuniones" })}
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="videocam-outline" color="#34c759" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold text-success">Reunión confirmada</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {mt.topic}
                </Text>
                {mt.starts_at ? (
                  <Text className="text-[11px] text-muted">{formatDateTime(mt.starts_at)}</Text>
                ) : null}
              </View>
              <Tone label="Ver" tone="success" />
            </ScalePressable>
          ))}

          {review.map((c) => (
            <ScalePressable
              key={c.id}
              onPress={() => openOverlay({ type: "pieza", id: c.id })}
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="sparkles-outline" color="#00b8d4" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold text-accent">Por aprobar</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {c.title}
                </Text>
              </View>
              <Tone label="Revisar" tone="accent" />
            </ScalePressable>
          ))}

          {asks.map((t) => (
            <ScalePressable
              key={t.id}
              onPress={() =>
                can("tasks.submit") || can("send")
                  ? openOverlay({ type: "enviar", taskId: t.id })
                  : openOverlay({ type: "chat", target: "task", targetId: t.id })
              }
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="file-tray-outline" color="#ff9800" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold text-warning">Te pedimos</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {t.title}
                </Text>
              </View>
              {can("tasks.submit") || can("send") ? (
                <Tone label="Entregar" tone="warning" />
              ) : (
                <Tone label="Ver" tone="default" />
              )}
            </ScalePressable>
          ))}

          {posts.map((p) => {
            const meta = POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
            return (
              <ScalePressable
                key={p.id}
                onPress={() =>
                  openOverlay({ type: "hilo", target: "post", id: p.id, title: p.title })
                }
                scaleTo={0.98}
                className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
              >
                <Bubble icon="megaphone-outline" color={meta.color} size={36} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[11px] text-muted">
                    {meta.label} · {formatAgo(p.occurred_at)}
                  </Text>
                  <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                    {p.title}
                  </Text>
                  {p.body ? (
                    <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                      {p.body}
                    </Text>
                  ) : null}
                </View>
              </ScalePressable>
            );
          })}
        </View>
      )}
    </Hoja>
  );
}

function RevisarHoja(): JSX.Element {
  const {
    data,
    closeOverlay,
    openOverlay,
    markSubmissionSeen,
    markAllSubmissionsSeen,
    markTaskSubmitted,
    openResourceUrl,
  } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");

  const unseenSubs = (data?.submissions ?? []).filter((s) => !s.seen_at);
  const submittedTasks = (data?.tasks ?? []).filter((t) => t.status === "submitted");
  const changedContent = (data?.content ?? []).filter(
    (c) => c.client_verdict === "changes" || c.client_verdict === "rejected",
  );
  const clientIdeas = (data?.content ?? []).filter(
    (c) => c.origin === "client" && c.status === "idea",
  );
  const reqMeetings = (data?.meetings ?? []).filter((m) => m.status === "requested");
  const clientComments = [...(data?.comments ?? [])]
    .filter((c) => !c.from_studio)
    .sort((a, b) => b.created_at.localeCompare(a.created_at))
    .slice(0, 4);

  const total =
    unseenSubs.length +
    submittedTasks.length +
    changedContent.length +
    clientIdeas.length +
    reqMeetings.length;

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Bandeja del estudio"
      title="Para revisar"
      subtitle={total ? `${total} elementos esperan revisión` : "Todo revisado"}
      footer={
        unseenSubs.length > 0 ? (
          <PillButton
            label="Marcar envíos vistos"
            icon="checkmark-done-outline"
            onPress={async () => {
              await markAllSubmissionsSeen();
              toast.show({ label: "Envíos marcados como vistos", variant: "success" });
            }}
          />
        ) : undefined
      }
    >
      {total === 0 && clientComments.length === 0 ? (
        <EmptyCard
          icon="checkmark-circle-outline"
          title="Todo al día"
          description={`Nada pendiente por revisar en ${data?.client.name || "este portal"}.`}
        />
      ) : (
        <View className="gap-3">
          {unseenSubs.map((s) => (
            <View
              key={s.id}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="paper-plane-outline" color="#34c759" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">
                  {s.author || "El cliente"} envió{" "}
                  {s.kind === "video"
                    ? "un vídeo"
                    : s.kind === "file"
                      ? "un archivo"
                      : s.kind === "link"
                        ? "un enlace"
                        : "un mensaje"}
                </Text>
                <Text className="mt-0.5 text-[12.5px] text-muted" numberOfLines={3}>
                  {s.body || s.file_name || s.url}
                </Text>
                <View className="mt-1.5 flex-row items-center gap-2">
                  {s.url || s.storage_path ? (
                    <ScalePressable
                      onPress={() => void openResourceUrl(s.url, s.storage_path)}
                      scaleTo={0.96}
                      className="flex-row items-center gap-1"
                    >
                      <PortalIcon
                        name={s.storage_path ? "arrow-down-to-line" : "open-outline"}
                        size={12}
                        color={accent}
                      />
                      <Text className="text-[11.5px] font-semibold text-accent">
                        {s.storage_path ? s.file_name || "Descargar archivo" : "Abrir enlace"}
                      </Text>
                    </ScalePressable>
                  ) : null}
                </View>
              </View>
              <PillButton
                label="Visto"
                size="sm"
                variant="secondary"
                onPress={() => void markSubmissionSeen(s.id)}
              />
            </View>
          ))}

          {submittedTasks.map((t) => (
            <View
              key={t.id}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="file-tray-outline" color="#ff9800" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">Petición entregada</Text>
                <Text className="mt-0.5 text-[12.5px] text-muted">{t.title}</Text>
              </View>
              <PillButton
                label="Aprobar"
                size="sm"
                onPress={async () => {
                  await markTaskSubmitted(t.id);
                  toast.show({ label: "Petición aprobada", variant: "success" });
                }}
              />
            </View>
          ))}

          {changedContent.map((c) => (
            <ScalePressable
              key={c.id}
              onPress={() => openOverlay({ type: "pieza", id: c.id })}
              scaleTo={0.98}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="create-outline" color="#ff9800" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">{c.title}</Text>
                <Text className="mt-0.5 text-[12px] text-muted">
                  {c.client_note || VERDICT_META[c.client_verdict || "changes"]?.label}
                </Text>
              </View>
              <Tone label="Abrir" tone="warning" />
            </ScalePressable>
          ))}

          {clientIdeas.map((c) => (
            <ScalePressable
              key={c.id}
              onPress={() => openOverlay({ type: "pieza", id: c.id })}
              scaleTo={0.98}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="sparkles-outline" color="#9c27b0" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">
                  Propone una publicación
                </Text>
                <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                  {c.title}
                </Text>
              </View>
              <Tone label="Idea" tone="accent" />
            </ScalePressable>
          ))}

          {reqMeetings.map((m) => (
            <ScalePressable
              key={m.id}
              onPress={() => openOverlay({ type: "confirmar-reunion", id: m.id })}
              scaleTo={0.98}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon="calendar-outline" color="#387aff" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">Pide reunión</Text>
                <Text className="mt-0.5 text-[12px] text-muted">{m.topic}</Text>
              </View>
              <Tone label="Confirmar" tone="blue" />
            </ScalePressable>
          ))}

          {clientComments.length > 0 ? (
            <View className="gap-2 border-t border-border pt-2">
              <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                Comentarios recientes del cliente
              </Text>
              {clientComments.map((cm) => {
                const targetTitle =
                  cm.target === "portal"
                    ? `Chat directo · ${data?.client.name || "Portal"}`
                    : cm.target === "content"
                      ? data?.content.find((x) => x.id === cm.target_id)?.title || "Publicación"
                      : cm.target === "post"
                        ? data?.posts.find((x) => x.id === cm.target_id)?.title || "Publicación"
                        : cm.target === "task"
                          ? data?.tasks.find((x) => x.id === cm.target_id)?.title || "Petición"
                          : cm.target === "meeting"
                            ? data?.meetings.find((x) => x.id === cm.target_id)?.topic || "Reunión"
                            : "Conversación";
                return (
                  <ScalePressable
                    key={cm.id}
                    onPress={() =>
                      openOverlay({
                        type: "chat",
                        target: cm.target,
                        targetId: cm.target_id,
                      })
                    }
                    scaleTo={0.98}
                    className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3"
                  >
                    <Bubble icon="chatbubble-outline" color={accent} size={34} />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[11.5px] font-semibold text-foreground" numberOfLines={1}>
                        {cm.author || "Cliente"} en «{targetTitle}»
                      </Text>
                      <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                        {cm.body}
                      </Text>
                    </View>
                    <Text className="text-[10.5px] text-muted">{formatAgo(cm.created_at)}</Text>
                  </ScalePressable>
                );
              })}
            </View>
          ) : null}
        </View>
      )}
    </Hoja>
  );
}

function HiloHoja({
  target,
  id,
  title,
}: {
  target: string;
  id: string;
  title: string;
}): JSX.Element {
  const { data, studio, can, closeOverlay, openOverlay, addComment } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [viewer, setViewer] = useState<string | null>(null);
  const canComment = can("comment");

  const comments = useMemo(
    () => (data?.comments ?? []).filter((c) => c.target === target && c.target_id === id),
    [data?.comments, target, id],
  );

  const openChatRef = (r: ChatRef) => {
    if (r.target === "content") openOverlay({ type: "pieza", id: r.id });
    else if (r.target === "task") {
      const task = data?.tasks.find((t) => t.id === r.id) || null;
      if (studio) openOverlay({ type: "crear", kind: "task", task });
      else if (can("tasks.submit") || can("send")) openOverlay({ type: "enviar", taskId: r.id });
      else openOverlay({ type: "chat", target: "task", targetId: r.id });
    } else if (r.target === "meeting") {
      const m = data?.meetings.find((x) => x.id === r.id);
      openOverlay(
        studio && m?.status === "requested" ? { type: "confirmar-reunion", id: r.id } : { type: "reuniones" },
      );
    } else {
      openOverlay({ type: "chat", target: "post", targetId: r.id });
    }
  };

  async function send(): Promise<void> {
    if (!canComment || !text.trim()) return;
    setBusy(true);
    try {
      await addComment(target, id, text);
      setText("");
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow="Conversación"
        title={title}
        subtitle={`${comments.length} ${comments.length === 1 ? "mensaje" : "mensajes"}`}
        footer={
          canComment ? (
            <View className="w-full flex-row items-center gap-2">
              <View className="flex-1">
                <FieldBox
                  value={text}
                  onChangeText={setText}
                  placeholder="Escribe tu mensaje…"
                  returnKeyType="send"
                  onSubmitEditing={() => void send()}
                />
              </View>
              <PillButton
                icon="send"
                disabled={busy || !text.trim()}
                onPress={() => void send()}
              />
            </View>
          ) : undefined
        }
      >
        <View className="flex-row items-center justify-end">
          <ScalePressable
            onPress={() => openOverlay({ type: "chat", target, targetId: id })}
            scaleTo={0.96}
            className="flex-row items-center gap-1 rounded-full bg-surface-secondary px-2.5 py-1"
          >
            <PortalIcon name="comments" size={12} color={accent} />
            <Text className="text-[11.5px] font-semibold text-accent">Abrir en Chat completo</Text>
          </ScalePressable>
        </View>
        {comments.length === 0 ? (
          <EmptyCard
            icon="comments"
            title="Empieza la conversación"
            description="Lo que escribas aquí le llegará al equipo enseguida."
          />
        ) : (
          <ChatThread>
            {comments.map((c) => {
              const mine = studio ? Boolean(c.from_studio) : !c.from_studio;
              const photos = (c.attachments ?? []).map((a, i) => ({
                key: `${c.id}-${i}`,
                uri: a.path ? null : a.uri || null,
                path: a.path || null,
                width: a.width,
                height: a.height,
              }));
              const cRefs = c.refs ?? [];
              const shownText =
                c.body === autoBody(photos.length, photos.length ? [] : cRefs) ? "" : c.body;
              return (
                <ChatMessage
                  key={c.id}
                  mine={mine}
                  author={mine ? "Tú" : c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                  time={formatAgo(c.created_at)}
                  text={shownText}
                  accentColor={accent}
                  images={photos}
                  refs={cRefs.map((r) => ({
                    key: `${r.target}:${r.id}`,
                    label: r.title,
                    icon: REF_META[r.target]?.icon || "link",
                    color: REF_META[r.target]?.color || accent,
                    onPress: () => openChatRef(r),
                  }))}
                  onImagePress={setViewer}
                />
              );
            })}
          </ChatThread>
        )}
      </Hoja>
      <ChatPhotoViewerHoja uri={viewer} onClose={() => setViewer(null)} />
    </>
  );
}

const CHAT_QUICK_PROMPTS_CLIENT = [
  "¿Cómo vamos esta semana?",
  "Ya revisé el calendario",
  "¿Podemos agendar una llamada?",
  "Te comparto un detalle nuevo",
];

const CHAT_QUICK_PROMPTS_STUDIO = [
  "Subimos piezas nuevas para tu visto bueno",
  "Ya quedó listo el avance de hoy",
  "¿Confirmamos la reunión de esta semana?",
];

const CHAT_QUICK_PROMPTS_MEETING_CLIENT = [
  "Ahí estaré",
  "¿Podemos moverla un poco?",
  "Quiero tocar un tema más",
];

const CHAT_QUICK_PROMPTS_MEETING_STUDIO = [
  "Te comparto la agenda",
  "Te esperamos a la hora",
  "¿Te queda bien este horario?",
];

type ChatFilter = "all" | "unread" | "portal" | "content" | "task" | "meeting" | "post";

interface ChatThreadMeta {
  key: string;
  target: string;
  targetId: string;
  title: string;
  subtitle: string;
  short: string;
  icon: IoniconName;
  color: string;
  count: number;
  lastAt: string;
  lastBody: string;
}

const TASK_STATE_LABEL: Record<string, { label: string; tone: "warning" | "accent" | "success" | "default" }> = {
  pending: { label: "Pendiente", tone: "warning" },
  submitted: { label: "Entregada", tone: "accent" },
  done: { label: "Resuelta", tone: "success" },
};

/** Día local de un instante, para separar la conversación por días. */
function chatDay(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function chatTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

type PendingMessage = {
  id: string;
  key: string;
  body: string;
  photos: PickedPhoto[];
  refs: ChatRef[];
  failed?: boolean;
};

/** Centro unificado de Chat del portal: hilos por canal, no leídos, contexto y acciones inline. */
/**
 * Compositor aislado del chat: guarda `draft` localmente para que escribir cada letra
 * NO re-renderice los hilos ni la lista de mensajes de ChatHoja.
 */
function ChatDraftInputRow({
  placeholder,
  hasAttachments,
  draftRef,
  clearRef,
  onOpenAttach,
  onTyping,
  onSend,
}: {
  placeholder: string;
  hasAttachments: boolean;
  draftRef: MutableRefObject<string>;
  clearRef: MutableRefObject<() => void>;
  onOpenAttach: () => void;
  onTyping: () => void;
  onSend: (text: string) => void;
}): JSX.Element {
  const [draft, setDraft] = useState("");
  useLayoutEffect(() => {
    clearRef.current = () => {
      draftRef.current = "";
      setDraft("");
    };
  }, [clearRef, draftRef]);
  const canSend = Boolean(draft.trim() || hasAttachments);
  const submit = () => {
    if (!canSend) return;
    const text = draft;
    draftRef.current = "";
    setDraft("");
    onSend(text);
  };
  return (
    <View className="w-full flex-row items-center gap-2">
      <PillButton
        icon="plus"
        variant="secondary"
        size="sm"
        accessibilityLabel="Añadir una foto o mencionar algo del proyecto"
        onPress={onOpenAttach}
      />
      <View className="flex-1">
        <FieldBox
          value={draft}
          onChangeText={(v) => {
            draftRef.current = v;
            setDraft(v);
            if (v.trim()) onTyping();
          }}
          placeholder={placeholder}
          returnKeyType="send"
          onSubmitEditing={submit}
        />
      </View>
      <PillButton
        icon="paper-plane"
        accessibilityLabel="Enviar"
        disabled={!canSend}
        onPress={submit}
      />
    </View>
  );
}

function ChatHoja({
  initialTarget,
  initialTargetId,
}: {
  initialTarget?: string;
  initialTargetId?: string;
}): JSX.Element {
  const router = useRouter();
  const {
    data,
    studio,
    mode,
    userId,
    userName,
    can,
    closeOverlay,
    openOverlay,
    addComment,
    uploadChatPhoto,
    verdictContent,
  } = usePortal();
  const canComment = can("comment");
  const canApproveContent = can("content.approve");
  const canDeliverTask = can("tasks.submit") || can("send");
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const clientId = data?.client.id || "portal";
  const read = useChatRead(data?.client.id);
  const [view, setView] = useState<"chat" | "threads">("chat");
  const [filter, setFilter] = useState<ChatFilter>("all");
  const [activeKey, setActiveKey] = useState<string>(
    initialTarget && initialTargetId ? `${initialTarget}:${initialTargetId}` : `portal:${clientId}`,
  );
  // Mientras se lee una conversación, lo que llegue a ella no necesita aviso.
  useEffect(() => {
    setChatOnScreen(activeKey);
    return () => setChatOnScreen(null);
  }, [activeKey]);
  const [draftPhotos, setDraftPhotos] = useState<PickedPhoto[]>([]);
  const [draftRefs, setDraftRefs] = useState<ChatRef[]>([]);
  const [pending, setPending] = useState<PendingMessage[]>([]);
  const [pickerMode, setPickerMode] = useState<"thread" | "mention" | null>(null);
  const [attachOpen, setAttachOpen] = useState(false);
  const [viewer, setViewer] = useState<string | null>(null);
  const [verdictBusy, setVerdictBusy] = useState(false);
  const [msgLimitState, setMsgLimitState] = useState<{ key: string; n: number }>({
    key: "",
    n: 50,
  });
  const draftRef = useRef("");
  const clearDraftRef = useRef<() => void>(() => {});

  const comments = useMemo(() => data?.comments ?? [], [data?.comments]);
  const unread = useMemo(() => unreadByThread(comments, read, studio), [comments, read, studio]);
  const totalUnreadCount = [...unread.values()].reduce((s, n) => s + n, 0);

  const metaFor = (target: string, targetId: string): Omit<ChatThreadMeta, "key" | "target" | "targetId" | "count" | "lastAt" | "lastBody"> => {
    if (target === "portal") {
      return {
        title: studio ? `Directo · ${data?.client.name || "Cliente"}` : "Equipo Schwarck",
        subtitle: "Canal directo del portal",
        short: "Directo",
        icon: "comments",
        color: data?.client.accent || accent,
      };
    }
    if (target === "content") {
      const title = data?.content.find((x) => x.id === targetId)?.title || "Publicación";
      return { title, subtitle: "Pieza de Marketing", short: title, icon: "sparkles", color: "#00b8d4" };
    }
    if (target === "task") {
      const title = data?.tasks.find((x) => x.id === targetId)?.title || "Petición";
      return { title, subtitle: "Petición", short: title, icon: "tray", color: "#ff9800" };
    }
    if (target === "meeting") {
      const title = data?.meetings.find((x) => x.id === targetId)?.topic || "Reunión";
      return { title, subtitle: "Reunión", short: title, icon: "video", color: "#7c4dff" };
    }
    const title = data?.posts.find((x) => x.id === targetId)?.title || "Anuncio";
    return { title, subtitle: "Cronología", short: title, icon: "megaphone", color: "#9c27b0" };
  };

  const threads = (() => {
    const map = new Map<string, ChatThreadMeta>();
    const directKey = `portal:${clientId}`;
    map.set(directKey, {
      key: directKey,
      target: "portal",
      targetId: clientId,
      ...metaFor("portal", clientId),
      count: 0,
      lastAt: "",
      lastBody: "Inicia una conversación directa",
    });
    for (const c of comments) {
      const key = `${c.target}:${c.target_id}`;
      const prev = map.get(key);
      if (prev) {
        prev.count += 1;
        if (c.created_at >= prev.lastAt) {
          prev.lastAt = c.created_at;
          prev.lastBody = c.body;
        }
        continue;
      }
      map.set(key, {
        key,
        target: c.target,
        targetId: c.target_id,
        ...metaFor(c.target, c.target_id),
        count: 1,
        lastAt: c.created_at,
        lastBody: c.body,
      });
    }
    // Un hilo recién referenciado (sin mensajes aún) también se puede abrir.
    if (!map.has(activeKey)) {
      const [target, ...rest] = activeKey.split(":");
      const targetId = rest.join(":");
      if (target && targetId) {
        map.set(activeKey, {
          key: activeKey,
          target,
          targetId,
          ...metaFor(target, targetId),
          count: 0,
          lastAt: "",
          lastBody: "Empieza la conversación sobre este elemento",
        });
      }
    }
    const list = Array.from(map.values());
    const direct = list.find((t) => t.key === directKey);
    const rest = list.filter((t) => t.key !== directKey).sort((a, b) => b.lastAt.localeCompare(a.lastAt));
    return direct ? [direct, ...rest] : rest;
  })();

  const activeThread = threads.find((t) => t.key === activeKey) ?? threads[0];
  const activeThreadKey = activeThread?.key || "";
  const messages = activeThreadKey
    ? comments
        .filter((c) => `${c.target}:${c.target_id}` === activeThreadKey)
        .sort((a, b) => a.created_at.localeCompare(b.created_at))
    : [];

  // En vivo: «escribiendo…» del otro lado y hasta dónde leyó este hilo.
  const live = useChatLive({
    live: mode === "live",
    clientId: data?.client.id,
    userId,
    studio,
    name: studio ? "Schwarck" : userName,
    thread: activeThreadKey,
  });

  const msgLimit = msgLimitState.key === activeThreadKey ? msgLimitState.n : 50;

  // «Nuevos mensajes»: lo leído al abrir el hilo, para marcar dónde empieza lo nuevo.
  const [openedAt, setOpenedAt] = useState<{ key: string; at: string }>({ key: "", at: "" });
  if (activeThread && openedAt.key !== activeThread.key) {
    setOpenedAt({ key: activeThread.key, at: read[activeThread.key] || "" });
  }

  const lastMessageAt = messages.length ? messages[messages.length - 1].created_at : "";
  const readClientId = data?.client.id || "";
  const markLiveRead = live.markRead;
  useEffect(() => {
    if (view !== "chat" || !activeThreadKey || !readClientId || !lastMessageAt) return;
    markThreadRead(readClientId, activeThreadKey, lastMessageAt);
    markLiveRead(activeThreadKey, lastMessageAt);
  }, [view, activeThreadKey, readClientId, lastMessageAt, markLiveRead]);

  async function deliver(p: PendingMessage): Promise<void> {
    const t = threads.find((x) => x.key === p.key);
    if (!t) return;
    try {
      const attachments: ChatAttachment[] = [];
      for (const photo of p.photos) attachments.push(await uploadChatPhoto(photo));
      await addComment(t.target, t.targetId, p.body, { attachments, refs: p.refs });
      setPending((prev) => prev.filter((x) => x.id !== p.id));
    } catch (e) {
      setPending((prev) => prev.map((x) => (x.id === p.id ? { ...x, failed: true } : x)));
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo enviar el mensaje",
        variant: "danger",
      });
    }
  }

  function sendMessage(text?: string, quickReply = false): void {
    if (!activeThread) return;
    const photos = quickReply ? [] : draftPhotos;
    const refs = quickReply ? [] : draftRefs;
    const body = (text ?? "").trim() || autoBody(photos.length, refs);
    if (!body) return;
    const p: PendingMessage = { id: `p-${ngUid()}`, key: activeThread.key, body, photos, refs };
    setPending((prev) => [...prev, p]);
    if (!quickReply) {
      setDraftPhotos([]);
      setDraftRefs([]);
    }
    void deliver(p);
  }

  function retry(p: PendingMessage): void {
    setPending((prev) => prev.map((x) => (x.id === p.id ? { ...x, failed: false } : x)));
    void deliver({ ...p, failed: false });
  }

  async function addPhoto(source: "camera" | "library"): Promise<void> {
    try {
      const photo = await pickPhoto(source, { base64: mode === "live" });
      if (photo) setDraftPhotos((prev) => [...prev, photo].slice(0, 4));
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo usar la foto", variant: "danger" });
    }
  }

  async function verdict(contentId: string, v: "approved" | "changes"): Promise<void> {
    setVerdictBusy(true);
    try {
      const noteText = draftRef.current.trim();
      await verdictContent(contentId, v, v === "changes" ? noteText || undefined : undefined);
      if (v === "changes" && noteText) clearDraftRef.current();
      toast.show({
        label: v === "approved" ? "Pieza aprobada" : "Pediste cambios en la pieza",
        variant: "success",
      });
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo guardar", variant: "danger" });
    } finally {
      setVerdictBusy(false);
    }
  }

  /** Abre lo mencionado en un mensaje. */
  const openRef = (r: ChatRef) => {
    if (r.target === "content") openOverlay({ type: "pieza", id: r.id });
    else if (r.target === "task") {
      const task = data?.tasks.find((t) => t.id === r.id) || null;
      openOverlay(studio ? { type: "crear", kind: "task", task } : { type: "enviar", taskId: r.id });
    } else if (r.target === "meeting") {
      const m = data?.meetings.find((x) => x.id === r.id);
      openOverlay(studio && m?.status === "requested" ? { type: "confirmar-reunion", id: r.id } : { type: "reuniones" });
    } else {
      closeOverlay();
      router.navigate("/agenda");
    }
  };
  const refItems = (refs: ChatRef[] | null | undefined) =>
    (refs ?? []).map((r) => ({
      key: `${r.target}:${r.id}`,
      label: r.title,
      icon: REF_META[r.target]?.icon || "link",
      color: REF_META[r.target]?.color || accent,
      onPress: () => openRef(r),
    }));

  const quickPrompts =
    activeThread?.target === "meeting"
      ? studio
        ? CHAT_QUICK_PROMPTS_MEETING_STUDIO
        : CHAT_QUICK_PROMPTS_MEETING_CLIENT
      : studio
        ? CHAT_QUICK_PROMPTS_STUDIO
        : CHAT_QUICK_PROMPTS_CLIENT;
  const threadPending = pending.filter((p) => p.key === activeThread?.key);
  const lastMine = [...messages].reverse().find((c) => (studio ? Boolean(c.from_studio) : !c.from_studio));

  const filteredThreads = threads.filter((t) => {
    if (filter === "all") return true;
    if (filter === "unread") return (unread.get(t.key) || 0) > 0;
    return t.target === filter;
  });

  // Contexto del hilo: la pieza, petición, anuncio o reunión del que se habla, con acciones.
  let contextCard: JSX.Element | null = null;
  if (activeThread?.target === "content") {
    const piece = data?.content.find((x) => x.id === activeThread.targetId);
    if (piece) {
      const st = CONTENT_STATUS_META[piece.status];
      const ver = piece.client_verdict ? VERDICT_META[piece.client_verdict] : null;
      const canDecide = !studio && canApproveContent && piece.status === "review" && !piece.client_verdict;
      contextCard = (
        <View className="gap-2.5 rounded-[20px] border border-border bg-surface-secondary p-3">
          <ScalePressable
            onPress={() => openOverlay({ type: "pieza", id: piece.id })}
            scaleTo={0.98}
            className="flex-row items-center gap-2.5"
          >
            <Bubble icon="sparkles" color={CHANNEL_META[piece.channel || ""]?.color || "#00b8d4"} size={36} />
            <View className="min-w-0 flex-1">
              <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                {piece.title}
              </Text>
              <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                {[st?.label || piece.status, piece.date ? formatShortDate(piece.date) : "", CHANNEL_META[piece.channel || ""]?.label]
                  .filter(Boolean)
                  .join(" · ")}
              </Text>
            </View>
            <PortalIcon name="chevron-right" size={14} color={muted} />
          </ScalePressable>
          {ver ? <Tone label={studio ? ver.label.replace("por ti", "por el cliente") : ver.label} tone={ver.tone} /> : null}
          {canDecide ? (
            <View className="flex-row gap-2">
              <PillButton
                label="Pedir cambios"
                icon="pencil"
                size="sm"
                variant="secondary"
                className="flex-1"
                isLoading={verdictBusy}
                onPress={() => void verdict(piece.id, "changes")}
              />
              <PillButton
                label="Aprobar"
                icon="check"
                size="sm"
                className="flex-1"
                isLoading={verdictBusy}
                onPress={() => void verdict(piece.id, "approved")}
              />
            </View>
          ) : null}
          {canDecide ? (
            <Text className="text-[11px] text-muted">
              Si pides cambios, lo que escribas abajo se guarda como nota para el equipo.
            </Text>
          ) : null}
        </View>
      );
    }
  } else if (activeThread?.target === "task") {
    const task = data?.tasks.find((x) => x.id === activeThread.targetId);
    if (task) {
      const st = TASK_STATE_LABEL[task.status] || { label: task.status, tone: "default" as const };
      const due = task.status === "pending" && task.due_date ? dueInfo(task.due_date) : null;
      contextCard = (
        <View className="gap-2.5 rounded-[20px] border border-border bg-surface-secondary p-3">
          <View className="flex-row items-center gap-2.5">
            <Bubble icon="tray" color="#ff9800" size={36} />
            <View className="min-w-0 flex-1">
              <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                {task.title}
              </Text>
              <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                {due ? due.text : task.description || "Petición del portal"}
              </Text>
            </View>
            <Tone label={st.label} tone={st.tone} />
          </View>
          {!studio && canDeliverTask && task.status === "pending" ? (
            <PillButton
              label="Entregar ahora"
              icon="arrow-up-from-line"
              size="sm"
              onPress={() => openOverlay({ type: "enviar", taskId: task.id })}
            />
          ) : studio ? (
            <PillButton
              label="Ver peticiones"
              icon="tray"
              size="sm"
              variant="secondary"
              onPress={() => {
                closeOverlay();
                router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href);
              }}
            />
          ) : null}
        </View>
      );
    }
  } else if (activeThread?.target === "meeting") {
    const m = data?.meetings.find((x) => x.id === activeThread.targetId);
    if (m) {
      const confirmed = m.status === "confirmed";
      contextCard = (
        <View className="gap-2.5 rounded-[20px] border border-border bg-surface-secondary p-3">
          <View className="flex-row items-center gap-2.5">
            <Bubble icon="video" color="#7c4dff" size={36} />
            <View className="min-w-0 flex-1">
              <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                {m.topic}
              </Text>
              <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                {m.starts_at
                  ? formatDateTime(m.starts_at)
                  : `${m.options?.length || 0} ${(m.options?.length || 0) === 1 ? "horario propuesto" : "horarios propuestos"}`}
              </Text>
            </View>
            <Tone
              label={confirmed ? "Confirmada" : m.status === "requested" ? "Pedida" : m.status === "done" ? "Hecha" : "Cancelada"}
              tone={confirmed ? "success" : m.status === "requested" ? "warning" : "default"}
            />
          </View>
          <View className="flex-row gap-2">
            {confirmed && m.link ? (
              <PillButton
                label="Unirse"
                icon="video"
                size="sm"
                className="flex-1"
                onPress={() => void openSafeHttpUrl(m.link, { inApp: false })}
              />
            ) : null}
            {studio && m.status === "requested" ? (
              <PillButton
                label="Confirmar"
                icon="check"
                size="sm"
                className="flex-1"
                onPress={() => openOverlay({ type: "confirmar-reunion", id: m.id })}
              />
            ) : null}
            <PillButton
              label="Reuniones"
              icon="calendar"
              size="sm"
              variant="secondary"
              className="flex-1"
              onPress={() => openOverlay({ type: "reuniones" })}
            />
          </View>
        </View>
      );
    }
  } else if (activeThread?.target === "post") {
    const post = data?.posts.find((x) => x.id === activeThread.targetId);
    if (post) {
      contextCard = (
        <ScalePressable
          onPress={() => {
            closeOverlay();
            router.navigate("/agenda");
          }}
          scaleTo={0.98}
          className="flex-row items-center gap-2.5 rounded-[20px] border border-border bg-surface-secondary p-3"
        >
          <Bubble icon="megaphone" color="#9c27b0" size={36} />
          <View className="min-w-0 flex-1">
            <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
              {post.title}
            </Text>
            <Text className="text-[11.5px] text-muted">Cronología · {formatShortDate(post.occurred_at)}</Text>
          </View>
          <PortalIcon name="chevron-right" size={14} color={muted} />
        </ScalePressable>
      );
    }
  }

  // Conversación con ventana inicial de 50 mensajes (evita inflar 600 burbujas de golpe al abrir).
  const hiddenCount = Math.max(0, messages.length - msgLimit);
  const visibleMessages = hiddenCount > 0 ? messages.slice(hiddenCount) : messages;
  const rows: JSX.Element[] = [];
  if (hiddenCount > 0) {
    rows.push(
      <View key="load-older" className="items-center pb-1">
        <PillButton
          label={`Ver mensajes anteriores (${hiddenCount})`}
          size="sm"
          variant="secondary"
          onPress={() =>
            setMsgLimitState((prev) => ({
              key: activeThreadKey,
              n: (prev.key === activeThreadKey ? prev.n : 50) + 60,
            }))
          }
        />
      </View>,
    );
  }
  let prevDay = "";
  let prevAuthor = "";
  let prevAt = 0;
  let dividerShown = false;
  for (const c of visibleMessages) {
    const day = chatDay(c.created_at);
    const mine = studio ? Boolean(c.from_studio) : !c.from_studio;
    const authorKey = `${mine ? "me" : "other"}:${c.author || ""}`;
    const at = new Date(c.created_at).getTime();
    if (day !== prevDay) {
      rows.push(
        <View key={`day-${day}`} className="flex-row items-center gap-2 py-1">
          <Separator className="flex-1" />
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.6px] text-muted">
            {formatDayHeading(day)}
          </Text>
          <Separator className="flex-1" />
        </View>,
      );
      prevAuthor = "";
    }
    if (!dividerShown && !mine && openedAt.at && c.created_at > openedAt.at) {
      dividerShown = true;
      rows.push(
        <View key={`new-${c.id}`} className="flex-row items-center gap-2">
          <View style={{ backgroundColor: accent }} className="h-px flex-1" />
          <Text style={{ color: accent }} className="text-[10.5px] font-bold uppercase tracking-[0.6px]">
            Nuevos mensajes
          </Text>
          <View style={{ backgroundColor: accent }} className="h-px flex-1" />
        </View>,
      );
      prevAuthor = "";
    }
    const grouped = authorKey === prevAuthor && at - prevAt < 6 * 60_000;
    const photos = (c.attachments ?? []).map((a, i) => ({
      key: `${c.id}-${i}`,
      uri: a.path ? null : a.uri || null,
      path: a.path || null,
      width: a.width,
      height: a.height,
    }));
    const refs = c.refs ?? [];
    // El texto automático (para la web) no se repite en la app: ya se ven la foto o la mención.
    const shownText = c.body === autoBody(photos.length, photos.length ? [] : refs) ? "" : c.body;
    const isLastMine = mine && c.id === lastMine?.id && !threadPending.length;
    rows.push(
      <ChatMessage
        key={c.id}
        mine={mine}
        author={mine ? "Tú" : c.author || (c.from_studio ? "Schwarck" : data?.client.name || "Cliente")}
        time={chatTime(c.created_at)}
        text={shownText}
        accentColor={accent}
        showAuthor={!grouped}
        status={isLastMine ? (live.seenAt && live.seenAt >= c.created_at ? "seen" : "sent") : undefined}
        images={photos}
        refs={refItems(refs)}
        onImagePress={setViewer}
      />,
    );
    prevDay = day;
    prevAuthor = authorKey;
    prevAt = at;
  }
  for (const p of threadPending) {
    rows.push(
      <ChatMessage
        key={p.id}
        mine
        author="Tú"
        text={p.body === autoBody(p.photos.length, p.photos.length ? [] : p.refs) ? "" : p.body}
        accentColor={accent}
        showAuthor={!prevAuthor.startsWith("me:")}
        status={p.failed ? "failed" : "sending"}
        onRetry={() => retry(p)}
        images={p.photos.map((ph, i) => ({ key: `${p.id}-${i}`, uri: ph.uri, width: ph.width, height: ph.height }))}
        refs={refItems(p.refs)}
        onImagePress={setViewer}
      />,
    );
    prevAuthor = "me:";
  }
  if (live.typing) rows.push(<ChatTyping key="typing" name={live.typing} />);

  const pickerItems = !pickerMode
    ? []
    : [
    ...(data?.content ?? [])
      .filter((c) => c.status !== "published")
      .sort((a, b) => (a.status === "review" ? -1 : 0) - (b.status === "review" ? -1 : 0) || (b.date || "").localeCompare(a.date || ""))
      .slice(0, 10)
      .map((c) => ({
        key: `content:${c.id}`,
        ref: { target: "content" as const, id: c.id, title: c.title },
        title: c.title,
        subtitle: `Pieza · ${CONTENT_STATUS_META[c.status]?.label || c.status}${c.date ? ` · ${formatShortDate(c.date)}` : ""}`,
        icon: "sparkles" as IoniconName,
        color: "#00b8d4",
      })),
    ...(data?.tasks ?? [])
      .filter((t) => t.status !== "done")
      .slice(0, 8)
      .map((t) => ({
        key: `task:${t.id}`,
        ref: { target: "task" as const, id: t.id, title: t.title },
        title: t.title,
        subtitle: `Petición · ${TASK_STATE_LABEL[t.status]?.label || t.status}`,
        icon: "tray" as IoniconName,
        color: "#ff9800",
      })),
    ...(data?.meetings ?? [])
      .filter((m) => m.status === "confirmed" || m.status === "requested")
      .slice(0, 6)
      .map((m) => ({
        key: `meeting:${m.id}`,
        ref: { target: "meeting" as const, id: m.id, title: m.topic || "Reunión" },
        title: m.topic || "Reunión",
        subtitle: `Reunión · ${m.starts_at ? formatDateTime(m.starts_at) : "por confirmar"}`,
        icon: "video" as IoniconName,
        color: "#7c4dff",
      })),
    ...(data?.posts ?? []).slice(0, 5).map((p) => ({
      key: `post:${p.id}`,
      ref: { target: "post" as const, id: p.id, title: p.title },
      title: p.title,
      subtitle: `Anuncio · ${formatShortDate(p.occurred_at)}`,
      icon: "megaphone" as IoniconName,
      color: "#9c27b0",
    })),
  ];

  const attachChoices = [
    { id: "camera", label: "Tomar una foto", description: "Se manda en este hilo.", icon: "camera" as const },
    { id: "library", label: "Foto de la galería", description: "Hasta cuatro por mensaje.", icon: "picture" as const, color: "#9c27b0" },
    {
      id: "mention",
      label: "Mencionar algo del proyecto",
      description: "Una pieza, petición, reunión o anuncio, dentro del mensaje.",
      icon: "at" as const,
      color: "#00b8d4",
    },
    {
      id: "thread",
      label: "Hablar de otro tema",
      description: "Abre el hilo propio de una pieza, petición o reunión.",
      icon: "comments" as const,
      color: "#ff9800",
    },
    ...(!studio && canDeliverTask
      ? [
          {
            id: "deliver",
            label: "Entregar una petición",
            description: "Mándanos el archivo, enlace o mensaje que te pedimos.",
            icon: "arrow-up-from-line" as const,
            color: "#34c759",
          },
        ]
      : []),
  ];

  return (
    <>
      <Hoja
        open
        onClose={closeOverlay}
        stickToEnd={view === "chat"}
        eyebrow={view === "threads" ? "Mensajería del portal" : activeThread?.subtitle || "Mensajería del portal"}
        title={view === "threads" ? "Hilos del proyecto" : activeThread?.title || "Chat"}
        subtitle={
          view === "threads"
            ? `${threads.length} ${threads.length === 1 ? "conversación" : "conversaciones"}${totalUnreadCount ? ` · ${totalUnreadCount} sin leer` : ""}`
            : `${messages.length} ${messages.length === 1 ? "mensaje" : "mensajes"}`
        }
        footer={
          view === "chat" && canComment ? (
            <View className="w-full">
            <ChoicePopover
              isOpen={attachOpen}
              onOpenChange={setAttachOpen}
              title="Añadir al mensaje"
              description={activeThread ? `En «${activeThread.short}».` : undefined}
              choices={attachChoices}
              onChoose={(id) => {
                setAttachOpen(false);
                if (id === "camera" || id === "library") void addPhoto(id);
                else if (id === "mention") setPickerMode("mention");
                else if (id === "thread") setPickerMode("thread");
                else if (id === "deliver")
                  openOverlay({ type: "enviar", taskId: activeThread?.target === "task" ? activeThread.targetId : null });
              }}
            >
              <View className="w-full gap-2">
                {draftPhotos.length || draftRefs.length ? (
                  <HorizontalScrollShadow surface="surface" size={20}>
                    <View className="flex-row items-center gap-2">
                      {draftPhotos.map((ph, i) => (
                        <View key={`${ph.uri}-${i}`} className="h-14 w-14 overflow-hidden rounded-xl bg-default">
                          <Image source={{ uri: ph.uri }} style={{ width: "100%", height: "100%" }} />
                          <ScalePressable
                            onPress={() => setDraftPhotos((prev) => prev.filter((_, j) => j !== i))}
                            hitSlop={6}
                            accessibilityLabel="Quitar la foto"
                            className="absolute right-1 top-1 h-5 w-5 items-center justify-center rounded-full bg-black/60"
                          >
                            <PortalIcon name="xmark" size={10} color="#ffffff" />
                          </ScalePressable>
                        </View>
                      ))}
                      {draftRefs.map((r) => {
                        const meta = REF_META[r.target];
                        return (
                          <View
                            key={`${r.target}:${r.id}`}
                            style={{ backgroundColor: hexWithAlpha(meta.color, 0.14) }}
                            className="max-w-[220px] flex-row items-center gap-1.5 rounded-full py-1 pl-2.5 pr-1"
                          >
                            <PortalIcon name={meta.icon} size={12} color={meta.color} />
                            <Text numberOfLines={1} style={{ color: meta.color }} className="shrink text-[12px] font-semibold">
                              {r.title}
                            </Text>
                            <ScalePressable
                              onPress={() =>
                                setDraftRefs((prev) => prev.filter((x) => !(x.target === r.target && x.id === r.id)))
                              }
                              hitSlop={6}
                              accessibilityLabel={`Quitar la mención de ${r.title}`}
                              className="h-5 w-5 items-center justify-center rounded-full"
                            >
                              <PortalIcon name="xmark" size={10} color={meta.color} />
                            </ScalePressable>
                          </View>
                        );
                      })}
                    </View>
                  </HorizontalScrollShadow>
                ) : null}
                <ChatDraftInputRow
                  placeholder={`Escribir a ${studio ? data?.client.name || "cliente" : "Schwarck"}…`}
                  hasAttachments={Boolean(draftPhotos.length || draftRefs.length)}
                  draftRef={draftRef}
                  clearRef={clearDraftRef}
                  onOpenAttach={() => setAttachOpen(true)}
                  onTyping={live.notifyTyping}
                  onSend={(text) => sendMessage(text, false)}
                />
              </View>
            </ChoicePopover>
            </View>
          ) : undefined
        }
      >
        <Segment
          items={[
            { id: "chat", label: "Conversación" },
            { id: "threads", label: `Hilos (${threads.length})${totalUnreadCount ? ` · ${totalUnreadCount}` : ""}` },
          ]}
          value={view}
          onChange={(v) => setView(v as "chat" | "threads")}
        />

        {view === "threads" ? (
          <View className="gap-3">
            <HorizontalScrollShadow surface="surface" size={24}>
              <View className="flex-row gap-1.5">
                {(
                  [
                    ["all", "Todos"],
                    ["unread", totalUnreadCount ? `Sin leer · ${totalUnreadCount}` : "Sin leer"],
                    ["portal", "Directo"],
                    ["content", "Piezas"],
                    ["task", "Peticiones"],
                    ["meeting", "Reuniones"],
                    ["post", "Anuncios"],
                  ] as [ChatFilter, string][]
                ).map(([id, label]) => (
                  <TagPill key={id} label={label} active={filter === id} onPress={() => setFilter(id)} />
                ))}
              </View>
            </HorizontalScrollShadow>
            {filteredThreads.length === 0 ? (
              <EmptyCard
                icon="comments"
                title={filter === "unread" ? "Todo leído" : "Sin hilos aquí"}
                description={filter === "unread" ? "No tienes mensajes nuevos." : "Usa el botón + para hablar de una pieza, petición o reunión."}
              />
            ) : (
              <ListGroup variant="secondary" className="rounded-[20px] border border-border">
                {filteredThreads.map((t, idx) => {
                  const n = unread.get(t.key) || 0;
                  return (
                    <View key={t.key}>
                      {idx > 0 ? <Separator className="mx-3.5" /> : null}
                      <ListGroup.Item
                        onPress={() => {
                          setActiveKey(t.key);
                          setView("chat");
                        }}
                      >
                        <ListGroup.ItemPrefix>
                          <Bubble icon={t.icon} color={t.color} size={36} />
                        </ListGroup.ItemPrefix>
                        <ListGroup.ItemContent>
                          <View className="flex-row items-center justify-between gap-2">
                            <ListGroup.ItemTitle className={`flex-1 text-[13.5px] ${n ? "font-bold" : ""}`} numberOfLines={1}>
                              {t.title}
                            </ListGroup.ItemTitle>
                            {t.lastAt ? <Text className="text-[10.5px] text-muted">{formatAgo(t.lastAt)}</Text> : null}
                          </View>
                          <ListGroup.ItemDescription className={`text-[12px] ${n ? "text-foreground" : ""}`} numberOfLines={1}>
                            {t.lastBody}
                          </ListGroup.ItemDescription>
                        </ListGroup.ItemContent>
                        <ListGroup.ItemSuffix>
                          {n > 0 ? (
                            <View style={{ backgroundColor: accent }} className="min-w-[20px] items-center rounded-full px-1.5 py-0.5">
                              <Text className="text-[10.5px] font-bold text-white">{n > 99 ? "99+" : n}</Text>
                            </View>
                          ) : t.key === activeThread?.key ? (
                            <Chip size="sm" variant="soft" color="accent">
                              <Chip.Label className="text-[10px] font-bold">Activo</Chip.Label>
                            </Chip>
                          ) : (
                            <PortalIcon name="chevron-right" size={14} color={muted} />
                          )}
                        </ListGroup.ItemSuffix>
                      </ListGroup.Item>
                    </View>
                  );
                })}
              </ListGroup>
            )}
          </View>
        ) : (
          <View className="gap-3.5">
            {threads.length > 1 ? (
              <HorizontalScrollShadow surface="surface" size={24}>
                <View className="flex-row gap-1.5">
                  {threads.map((t) => {
                    const n = unread.get(t.key) || 0;
                    const base = t.target === "portal" ? "Directo" : t.short.slice(0, 22).trim();
                    return (
                      <TagPill
                        key={t.key}
                        label={n ? `${base} · ${n}` : base}
                        active={t.key === activeThread?.key}
                        onPress={() => setActiveKey(t.key)}
                      />
                    );
                  })}
                </View>
              </HorizontalScrollShadow>
            ) : null}

            {contextCard}

            {rows.length === 0 ? (
              <EmptyCard
                icon="comments"
                title="Empieza la conversación"
                description={
                  activeThread && activeThread.target !== "portal"
                    ? "Lo que escribas aquí queda unido a este elemento."
                    : studio
                      ? `Escribe directo a ${data?.client.name || "tu cliente"}. Todo queda guardado en el portal.`
                      : "Habla directo con el equipo de Schwarck. Te responderemos aquí mismo."
                }
              />
            ) : (
              <ChatThread>{rows}</ChatThread>
            )}

            {canComment ? (
              <View className="gap-1.5 pt-1">
                <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                  Mensajes rápidos
                </Text>
                <HorizontalScrollShadow surface="surface" size={24}>
                  <View className="flex-row gap-1.5">
                    {quickPrompts.map((prompt) => (
                      <ScalePressable
                        key={prompt}
                        onPress={() => sendMessage(prompt, true)}
                        scaleTo={0.96}
                        className="rounded-full border border-border bg-surface-secondary px-3 py-1.5"
                      >
                        <Text className="text-[12px] font-medium text-foreground">{prompt}</Text>
                      </ScalePressable>
                    ))}
                  </View>
                </HorizontalScrollShadow>
              </View>
            ) : null}
          </View>
        )}
      </Hoja>

      <HojaPresence presenceKey={pickerMode}>
        {pickerMode ? (
          <Hoja
            open
            onClose={() => setPickerMode(null)}
            eyebrow={pickerMode === "mention" ? "Mencionar en el mensaje" : "Hablar de…"}
            title={pickerMode === "mention" ? "¿Qué quieres mencionar?" : "Elige una pieza, petición o reunión"}
            subtitle={
              pickerMode === "mention"
                ? "Va dentro del mensaje, como un chip que se toca."
                : "La conversación queda unida a ese elemento."
            }
          >
            {pickerItems.length === 0 ? (
              <EmptyCard icon="link" title="Nada para referenciar" description="Aún no hay piezas, peticiones, reuniones ni anuncios en el portal." />
            ) : (
              <ListGroup variant="secondary" className="rounded-[20px] border border-border">
                {pickerItems.map((it, idx) => (
                  <View key={it.key}>
                    {idx > 0 ? <Separator className="mx-3.5" /> : null}
                    <ListGroup.Item
                      onPress={() => {
                        if (pickerMode === "mention") {
                          setDraftRefs((prev) =>
                            prev.some((r) => r.target === it.ref.target && r.id === it.ref.id)
                              ? prev
                              : [...prev, it.ref].slice(0, 4),
                          );
                        } else {
                          setActiveKey(it.key);
                          setView("chat");
                        }
                        setPickerMode(null);
                      }}
                    >
                      <ListGroup.ItemPrefix>
                        <Bubble icon={it.icon} color={it.color} size={34} />
                      </ListGroup.ItemPrefix>
                      <ListGroup.ItemContent>
                        <ListGroup.ItemTitle className="text-[13.5px]" numberOfLines={1}>
                          {it.title}
                        </ListGroup.ItemTitle>
                        <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
                          {it.subtitle}
                        </ListGroup.ItemDescription>
                      </ListGroup.ItemContent>
                      <ListGroup.ItemSuffix iconProps={{ size: 14, color: muted }} />
                    </ListGroup.Item>
                  </View>
                ))}
              </ListGroup>
            )}
          </Hoja>
        ) : null}
      </HojaPresence>

      <ChatPhotoViewerHoja uri={viewer} onClose={() => setViewer(null)} />
    </>
  );
}

const SCORE_LABELS: Record<number, string> = {
  1: "Necesitamos mejorar mucho",
  2: "Regular, hay puntos por ajustar",
  3: "Bien, con margen de mejora",
  4: "Muy bien, gran ritmo",
  5: "¡Excelente mes!",
};

const QUICK_PRAISE = [
  "Comunicación",
  "Diseño",
  "Creatividad",
  "Rapidez",
  "Resultados",
  "Organización",
];

function ValorarHoja({ preset = 5 }: { preset?: number }): JSX.Element {
  const { closeOverlay, saveRating } = usePortal();
  const { toast } = useToast();
  const [score, setScore] = useState(preset);
  const [tags, setTags] = useState<string[]>([]);
  const [comment, setComment] = useState("");
  const [busy, setBusy] = useState(false);
  const ratingMonthLabel = formatMonthFull(targetRatingMonth());

  function toggleTag(t: string): void {
    setTags((prev) => (prev.includes(t) ? prev.filter((x) => x !== t) : [...prev, t]));
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Tu opinión cuenta"
      title={`¿Cómo te fue en ${ratingMonthLabel}?`}
      subtitle="Ayúdanos a mejorar el ritmo y los resultados."
      footer={
        <>
          <PillButton label="Ahora no" variant="tertiary" onPress={closeOverlay} />
          <PillButton
            label={busy ? "Enviando…" : "Enviar valoración"}
            icon="checkmark"
            isLoading={busy}
            onPress={async () => {
              setBusy(true);
              try {
                const fullComment = [
                  tags.length ? `Destacado: ${tags.join(", ")}` : "",
                  comment.trim(),
                ]
                  .filter(Boolean)
                  .join(" · ");
                await saveRating({ score, comment: fullComment || undefined });
                toast.show({ label: "¡Gracias por tu valoración!", variant: "success" });
                closeOverlay();
              } catch (e) {
                toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
              } finally {
                setBusy(false);
              }
            }}
          />
        </>
      }
    >
      <View className="items-center gap-2 py-1">
        <View className="flex-row items-center justify-center gap-3">
          {[1, 2, 3, 4, 5].map((n) => (
            <ScalePressable key={n} onPress={() => setScore(n)} scaleTo={0.93} className="p-1">
              <PortalIcon
                name={n <= score ? "star-fill" : "star"}
                size={34}
                color={n <= score ? "#ffca28" : "#8e8e93"}
              />
            </ScalePressable>
          ))}
        </View>
        <Text className="text-[13px] font-semibold text-foreground">
          {SCORE_LABELS[score] || ""}
        </Text>
      </View>

      <View className="gap-1.5">
        <Text className="text-[12px] font-semibold text-foreground">
          {score >= 4 ? "¿Qué te gustó más?" : "¿Dónde podemos mejorar?"}
        </Text>
        <View className="flex-row flex-wrap gap-1.5">
          {QUICK_PRAISE.map((tag) => (
            <TagPill
              key={tag}
              label={tag}
              active={tags.includes(tag)}
              onPress={() => toggleTag(tag)}
            />
          ))}
        </View>
      </View>

      <FieldBox
        label="Comentario adicional (opcional)"
        value={comment}
        onChangeText={setComment}
        placeholder="Cuéntanos algún detalle o sugerencia…"
        multiline
      />
    </Hoja>
  );
}

function DocumentoHoja({ id }: { id: string }): JSX.Element | null {
  const { data, studio, can, closeOverlay, openOverlay, openResourceUrl } = usePortal();
  const doc = (data?.documents ?? []).find((d) => d.id === id);
  if (!doc) return null;

  const typeMeta = DOC_TYPE_META[doc.type] || DOC_TYPE_META.invoice;
  const stMeta =
    doc.type === "receipt"
      ? { label: "Recibido", tone: "success" as const }
      : DOC_STATUS_META[doc.status || "open"] || DOC_STATUS_META.open;
  const total = doc.total || 0;
  const paid = doc.paid || 0;
  const pending = Math.max(0, total - paid);
  const paidPct = total > 0 ? Math.min(100, Math.round((paid / total) * 100)) : 0;
  const due = dueInfo(doc.due_date);

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={`${typeMeta.label} ${doc.number || ""}`.trim()}
      title={doc.title || `${typeMeta.label} ${doc.number || ""}`}
      subtitle={doc.issue_date ? `Emitido el ${formatShortDate(doc.issue_date)}` : undefined}
      footer={
        <>
          {!studio && (can("send") || can("comment")) ? (
            <PillButton
              label="Consultar"
              icon="chatbubble-outline"
              variant="secondary"
              onPress={() =>
                can("send")
                  ? openOverlay({ type: "enviar", taskId: null })
                  : openOverlay({ type: "chat" })
              }
            />
          ) : null}
          {doc.url ? (
            <PillButton
              label="Abrir documento"
              icon="open-outline"
              onPress={() => void openResourceUrl(doc.url)}
            />
          ) : (
            <PillButton label="Cerrar" variant="secondary" onPress={closeOverlay} />
          )}
        </>
      }
    >
      <ApprovalCard
        media={<Bubble icon="file-text" color={typeMeta.color} size={42} />}
        title={doc.title || `${typeMeta.label} ${doc.number || ""}`}
        subtitle={`${typeMeta.label}${doc.number ? ` · ${doc.number}` : ""}`}
        status={doc.status === "paid" || doc.status === "accepted" ? "approved" : null}
        details={[
          ["Estado", stMeta.label],
          ["Emisión", doc.issue_date ? formatShortDate(doc.issue_date) : "—"],
          ["Vencimiento", doc.due_date ? formatShortDate(doc.due_date) : "Sin fecha"],
          ["Moneda", doc.currency || "USD"],
        ]}
        lines={[
          ["Subtotal / Total", formatMoney(total, doc.currency || "USD")],
          ["Pagado", formatMoney(paid, doc.currency || "USD")],
        ]}
        total={["Saldo pendiente", formatMoney(pending, doc.currency || "USD")]}
        note={
          doc.due_date && pending > 0
            ? {
                label: due.text,
                tone: due.tone === "late" ? "danger" : due.tone === "soon" ? "warning" : "default",
              }
            : undefined
        }
      >
        {doc.type === "invoice" && total > 0 ? (
          <View className="gap-1.5 rounded-2xl bg-surface-secondary p-3">
            <View className="flex-row items-center justify-between">
              <Text className="text-[12px] font-semibold text-foreground">Progreso de pago</Text>
              <Text className="text-[12px] font-bold text-success">{paidPct}%</Text>
            </View>
            <View className="h-2 overflow-hidden rounded-full bg-default">
              <View
                style={{ width: `${paidPct}%` }}
                className={`h-full rounded-full ${paidPct >= 100 ? "bg-success" : "bg-accent"}`}
              />
            </View>
          </View>
        ) : null}
      </ApprovalCard>
    </Hoja>
  );
}

const METRIC_CHANNELS: {
  id: string;
  label: string;
  description: string;
  color: string;
  icon: IoniconName;
}[] = [
  { id: "total", label: "Total mensual", description: "Resumen consolidado de todos los canales", color: "#00b8d4", icon: "stats-chart-outline" },
  { id: "instagram", label: "Instagram", description: "Alcance, interacciones y perfil IG", color: "#e1306c", icon: "logo-instagram" },
  { id: "tiktok", label: "TikTok", description: "Reproducciones y tráfico TikTok", color: "#25c2d9", icon: "musical-notes-outline" },
  { id: "facebook", label: "Facebook", description: "Página y pauta en Facebook", color: "#1877f2", icon: "logo-facebook" },
  { id: "web", label: "Web / Landing", description: "Visitas, clics y conversiones web", color: "#387aff", icon: "globe-outline" },
];

function MetricasHoja(): JSX.Element {
  const { data, closeOverlay, upsertMetrics } = usePortal();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");

  const initialYm =
    (data?.metrics ?? []).find((m) => m.channel === "total")?.month.slice(0, 7) ||
    todayIso().slice(0, 7);

  const findRow = (ym: string, ch: string) =>
    (data?.metrics ?? []).find((m) => m.month.slice(0, 7) === ym && m.channel === ch);

  const [month, setMonth] = useState(initialYm);
  const [channel, setChannel] = useState("total");
  const initialRow = findRow(initialYm, "total");

  const [reach, setReach] = useState(String(initialRow?.reach ?? ""));
  const [impressions, setImpressions] = useState(String(initialRow?.impressions ?? ""));
  const [engagement, setEngagement] = useState(String(initialRow?.engagement ?? ""));
  const [followers, setFollowers] = useState(String(initialRow?.followers ?? ""));
  const [newFollowers, setNewFollowers] = useState(String(initialRow?.new_followers ?? ""));
  const [clicks, setClicks] = useState(String(initialRow?.clicks ?? ""));
  const [leads, setLeads] = useState(String(initialRow?.leads ?? ""));
  const [posts, setPosts] = useState(String(initialRow?.posts ?? ""));
  const [sales, setSales] = useState(String(initialRow?.sales ?? ""));
  const [spend, setSpend] = useState(String(initialRow?.spend ?? ""));
  const [busy, setBusy] = useState(false);

  function pickPeriod(nextYm: string, nextCh: string): void {
    setMonth(nextYm);
    setChannel(nextCh);
    const row = findRow(nextYm, nextCh);
    setReach(row?.reach != null ? String(row.reach) : "");
    setImpressions(row?.impressions != null ? String(row.impressions) : "");
    setEngagement(row?.engagement != null ? String(row.engagement) : "");
    setFollowers(row?.followers != null ? String(row.followers) : "");
    setNewFollowers(row?.new_followers != null ? String(row.new_followers) : "");
    setClicks(row?.clicks != null ? String(row.clicks) : "");
    setLeads(row?.leads != null ? String(row.leads) : "");
    setPosts(row?.posts != null ? String(row.posts) : "");
    setSales(row?.sales != null ? String(row.sales) : "");
    setSpend(row?.spend != null ? String(row.spend) : "");
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Rendimiento mensual"
      title="Cifras del mes"
      subtitle="Edita Total o por red; se refleja al instante en las gráficas."
      footer={
        <>
          <PillButton label="Cancelar" variant="tertiary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar cifras"}
            icon="checkmark"
            isLoading={busy}
            onPress={async () => {
              setBusy(true);
              try {
                const reachNum = Number(reach) || 0;
                await upsertMetrics({
                  month,
                  channel,
                  reach: reachNum,
                  impressions: Number(impressions) || Math.round(reachNum * 2),
                  engagement: Number(engagement) || 0,
                  followers: Number(followers) || 0,
                  new_followers: Number(newFollowers) || 0,
                  clicks: Number(clicks) || 0,
                  leads: Number(leads) || 0,
                  posts: Number(posts) || 0,
                  sales: Number(sales) || 0,
                  spend: Number(spend) || 0,
                });
                toast.show({
                  label: `Cifras de ${formatMonthFull(month)} guardadas`,
                  variant: "success",
                });
                closeOverlay();
              } catch (e) {
                toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
              } finally {
                setBusy(false);
              }
            }}
          />
        </>
      }
    >
      <FormCard title="Periodo y canal" icon="calendar-outline">
        <View className="flex-row items-center justify-between rounded-2xl border border-border bg-surface px-2 py-2">
          <ScalePressable
            onPress={() => pickPeriod(shiftMonthYm(month, -1), channel)}
            className="h-9 w-9 items-center justify-center rounded-full bg-surface-secondary"
          >
            <PortalIcon name="chevron-left" size={15} color={fg} />
          </ScalePressable>
          <View className="items-center">
            <Text className="text-[14px] font-bold capitalize text-foreground">
              {formatMonthFull(month)}
            </Text>
            <Text className="text-[11px] text-muted">{month}</Text>
          </View>
          <ScalePressable
            onPress={() => pickPeriod(shiftMonthYm(month, 1), channel)}
            className="h-9 w-9 items-center justify-center rounded-full bg-surface-secondary"
          >
            <PortalIcon name="chevron-right" size={15} color={fg} />
          </ScalePressable>
        </View>

        <DropdownSelect
          label="Canal"
          options={METRIC_CHANNELS}
          value={channel}
          onChange={(v) => pickPeriod(month, v)}
        />
      </FormCard>

      <FormCard title="Alcance y audiencia" icon="eye-outline">
        <View className="flex-row gap-2.5">
          <View className="flex-1">
            <FieldBox label="Alcance" value={reach} onChangeText={setReach} keyboardType="numeric" />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Impresiones"
              value={impressions}
              onChangeText={setImpressions}
              keyboardType="numeric"
            />
          </View>
        </View>
        <View className="flex-row gap-2.5">
          <View className="flex-1">
            <FieldBox
              label="Interacciones"
              value={engagement}
              onChangeText={setEngagement}
              keyboardType="numeric"
            />
          </View>
          <View className="flex-1">
            <FieldBox label="Clics" value={clicks} onChangeText={setClicks} keyboardType="numeric" />
          </View>
        </View>
        <View className="flex-row gap-2.5">
          <View className="flex-1">
            <FieldBox
              label="Seguidores"
              value={followers}
              onChangeText={setFollowers}
              keyboardType="numeric"
            />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Seguidores nuevos"
              value={newFollowers}
              onChangeText={setNewFollowers}
              keyboardType="numeric"
            />
          </View>
        </View>
      </FormCard>

      <FormCard title="Resultados comerciales" icon="cash-outline">
        <View className="flex-row gap-2.5">
          <View className="flex-1">
            <FieldBox label="Leads" value={leads} onChangeText={setLeads} keyboardType="numeric" />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Publicaciones"
              value={posts}
              onChangeText={setPosts}
              keyboardType="numeric"
            />
          </View>
        </View>
        <View className="flex-row gap-2.5">
          <View className="flex-1">
            <FieldBox label="Ventas (USD)" value={sales} onChangeText={setSales} keyboardType="numeric" />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Inversión (USD)"
              value={spend}
              onChangeText={setSpend}
              keyboardType="numeric"
            />
          </View>
        </View>
      </FormCard>
    </Hoja>
  );
}

function PersonalizarInicioHoja(): JSX.Element {
  const {
    studio,
    can,
    homeWidgets,
    homeShortcuts,
    dockShowLabels,
    setHomeWidgets,
    setHomeShortcuts,
    setDockShowLabels,
    resetHomeConfig,
    closeOverlay,
  } = usePortal();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const accent = useThemeColor("accent");

  const shortcutAllowed = (id: string): boolean => {
    if (studio) return true;
    if (id === "proyecto") return can("project.view");
    if (id === "recursos") return can("resources.view") || can("docs.view");
    if (id === "informe") return can("metrics.view");
    if (id === "calendario") return can("content.view");
    if (id === "peticiones") return can("tasks.view");
    if (id === "cronologia") return can("timeline.view") || can("report.view");
    if (id === "enviar") return can("send");
    return true;
  };

  const catalog = studio ? STUDIO_WIDGET_CATALOG : CLIENT_WIDGET_CATALOG;
  const activeSet = new Set(homeWidgets);
  const activeDefs = homeWidgets
    .map((id) => catalog.find((w) => w.id === id))
    .filter((x): x is (typeof catalog)[number] => Boolean(x));
  const inactiveDefs = catalog.filter((w) => !activeSet.has(w.id));

  function moveWidget(index: number, delta: -1 | 1): void {
    const target = index + delta;
    if (target < 0 || target >= homeWidgets.length) return;
    const next = [...homeWidgets];
    const [moved] = next.splice(index, 1);
    next.splice(target, 0, moved);
    void setHomeWidgets(next);
  }

  function removeWidget(id: string): void {
    if (homeWidgets.length <= 1) {
      toast.show({ label: "Deja al menos un widget en Inicio.", variant: "warning" });
      return;
    }
    void setHomeWidgets(homeWidgets.filter((x) => x !== id));
  }

  function addWidget(id: string): void {
    if (activeSet.has(id)) return;
    void setHomeWidgets([...homeWidgets, id]);
  }

  function toggleShortcut(id: string): void {
    const exists = homeShortcuts.includes(id);
    const next = exists ? homeShortcuts.filter((x) => x !== id) : [...homeShortcuts, id];
    void setHomeShortcuts(next);
  }

  function moveShortcut(index: number, delta: -1 | 1): void {
    const target = index + delta;
    if (target < 0 || target >= homeShortcuts.length) return;
    const next = [...homeShortcuts];
    const [moved] = next.splice(index, 1);
    next.splice(target, 0, moved);
    void setHomeShortcuts(next);
  }

  const activeShortcutDefs = homeShortcuts
    .map((id) => SHORTCUT_CATALOG.find((s) => s.id === id))
    .filter((x): x is (typeof SHORTCUT_CATALOG)[number] => Boolean(x));

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Inicio a medida"
      title="Personalizar Inicio"
      subtitle="Activa, oculta o reordena los widgets y gestiona el orden de tus accesos directos."
      footer={
        <>
          <PillButton
            label="Restaurar"
            icon="refresh-outline"
            variant="secondary"
            onPress={() =>
              confirmAction({
                title: "¿Restaurar Inicio por defecto?",
                message: "Se restablecerán los widgets y accesos directos originales.",
                confirmLabel: "Restaurar",
                destructive: false,
                onConfirm: async () => {
                  await resetHomeConfig();
                  toast.show({ label: "Inicio restaurado", variant: "success" });
                },
              })
            }
          />
          <PillButton label="Listo" icon="checkmark" onPress={closeOverlay} />
        </>
      }
    >
      <SwitchRow
        label="Etiquetas en la barra inferior"
        description={
          dockShowLabels
            ? "Muestra icono y nombre en cada pestaña"
            : "Modo minimalista: solo iconos en el dock"
        }
        value={dockShowLabels}
        onChange={(v) => void setDockShowLabels(v)}
      />

      <View className="gap-2">
        <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
          Accesos directos ({homeShortcuts.length})
        </Text>
        <Text className="text-[12px] text-muted">
          Toca para activar o desactivar atajos y usa las flechas para elegir su orden.
        </Text>
        <View className="flex-row flex-wrap gap-1.5 pt-1">
          {SHORTCUT_CATALOG.filter((s) => (studio || !s.studioOnly) && shortcutAllowed(s.id)).map((s) => (
            <TagPill
              key={s.id}
              label={s.label}
              active={homeShortcuts.includes(s.id)}
              onPress={() => toggleShortcut(s.id)}
            />
          ))}
        </View>
        {activeShortcutDefs.length > 1 ? (
          <View className="gap-1.5 pt-1">
            {activeShortcutDefs.map((s, idx) => (
              <View
                key={s.id}
                className="flex-row items-center gap-2 rounded-2xl bg-surface-secondary px-3 py-2"
              >
                <PortalIcon name={s.icon} size={14.5} color={s.color} />
                <Text className="flex-1 text-[12.5px] font-semibold text-foreground">{s.label}</Text>
                <ScalePressable
                  disabled={idx === 0}
                  onPress={() => moveShortcut(idx, -1)}
                  className={`h-7 w-7 items-center justify-center rounded-full bg-surface ${
                    idx === 0 ? "opacity-30" : ""
                  }`}
                >
                  <PortalIcon name="arrow-up" size={12.5} color={fg} />
                </ScalePressable>
                <ScalePressable
                  disabled={idx === activeShortcutDefs.length - 1}
                  onPress={() => moveShortcut(idx, 1)}
                  className={`h-7 w-7 items-center justify-center rounded-full bg-surface ${
                    idx === activeShortcutDefs.length - 1 ? "opacity-30" : ""
                  }`}
                >
                  <PortalIcon name="arrow-down" size={12.5} color={fg} />
                </ScalePressable>
              </View>
            ))}
          </View>
        ) : null}
      </View>

      <View className="gap-2 pt-2">
        <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
          Widgets activos ({activeDefs.length})
        </Text>
        {activeDefs.map((w, idx) => (
          <View
            key={w.id}
            className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary p-2.5"
          >
            <Bubble icon={w.icon} color={w.color} size={34} />
            <View className="min-w-0 flex-1">
              <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                {w.title}
              </Text>
              <Text className="text-[11px] text-muted" numberOfLines={1}>
                {w.description}
              </Text>
            </View>
            <View className="flex-row items-center gap-1">
              <ScalePressable
                disabled={idx === 0}
                onPress={() => moveWidget(idx, -1)}
                scaleTo={0.95}
                className={`h-8 w-8 items-center justify-center rounded-full bg-surface ${
                  idx === 0 ? "opacity-30" : ""
                }`}
              >
                <PortalIcon name="arrow-up" size={13.5} color={fg} />
              </ScalePressable>
              <ScalePressable
                disabled={idx === activeDefs.length - 1}
                onPress={() => moveWidget(idx, 1)}
                scaleTo={0.95}
                className={`h-8 w-8 items-center justify-center rounded-full bg-surface ${
                  idx === activeDefs.length - 1 ? "opacity-30" : ""
                }`}
              >
                <PortalIcon name="arrow-down" size={13.5} color={fg} />
              </ScalePressable>
              <ScalePressable
                onPress={() => removeWidget(w.id)}
                scaleTo={0.95}
                className="h-8 w-8 items-center justify-center rounded-full bg-danger/15"
              >
                <PortalIcon name="xmark" size={13.5} color="#ff3b30" />
              </ScalePressable>
            </View>
          </View>
        ))}
      </View>

      {inactiveDefs.length > 0 ? (
        <View className="gap-2 pt-2">
          <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Widgets ocultos (toca para añadir)
          </Text>
          {inactiveDefs.map((w) => (
            <ScalePressable
              key={w.id}
              onPress={() => addWidget(w.id)}
              scaleTo={0.97}
              className="flex-row items-center gap-2.5 rounded-2xl border border-dashed border-border bg-background p-2.5"
            >
              <Bubble icon={w.icon} color={w.color} size={34} />
              <View className="min-w-0 flex-1">
                <Text className="text-[13.5px] font-semibold text-foreground">{w.title}</Text>
                <Text className="text-[11px] text-muted" numberOfLines={1}>
                  {w.description}
                </Text>
              </View>
              <PortalIcon name="circle-plus-fill" size={20} color={accent} />
            </ScalePressable>
          ))}
        </View>
      ) : null}
    </Hoja>
  );
}

const PROJECT_STATUS_META: Record<
  string,
  { label: string; tone: "default" | "accent" | "warning" | "success" }
> = {
  pending: { label: "Por empezar", tone: "default" },
  active: { label: "En curso", tone: "accent" },
  paused: { label: "En pausa", tone: "warning" },
  completed: { label: "Completado", tone: "success" },
};

const UPCOMING_STATUS_META: Record<string, { label: string; color: string }> = {
  request: { label: "Solicitud", color: "#8e8e93" },
  todo: { label: "Por hacer", color: "#8e8e93" },
  doing: { label: "En curso", color: "#ff9800" },
  review: { label: "En revisión", color: "#00b8d4" },
};

function ProyectoHoja(): JSX.Element {
  const { data, closeOverlay, openOverlay } = usePortal();
  const accent = useThemeColor("accent");
  const border = useThemeColor("border");
  const muted = useThemeColor("muted");

  const visibleProjects = useMemo(
    () => (data?.projects ?? []).filter((x) => !x.hidden),
    [data?.projects],
  );
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const p =
    visibleProjects.find((x) => x.id === selectedId) ?? visibleProjects[0] ?? data?.projects[0];
  const others = visibleProjects.filter((x) => x.id !== p?.id);

  const progressPct = p?.tasks_total
    ? Math.min(100, Math.round(((p.tasks_done || 0) / p.tasks_total) * 100))
    : 0;
  const stMeta = PROJECT_STATUS_META[p?.status || "active"] || PROJECT_STATUS_META.active;
  const stages = p?.stages ?? [];
  const currentStageIdx = stages.findIndex((s) => !s.done);
  const milestones = useMemo(
    () =>
      (data?.posts ?? [])
        .filter((x) => x.kind === "milestone" || x.kind === "delivery")
        .sort((a, b) => b.occurred_at.localeCompare(a.occurred_at))
        .slice(0, 6),
    [data?.posts],
  );

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={p?.code || "Proyecto"}
      title={p?.name || "Tu proyecto"}
      subtitle={p?.description || undefined}
    >
      {!p ? (
        <EmptyCard
          icon="cube-outline"
          title="Sin proyecto vinculado"
          description="Cuando el estudio enlace el proyecto de Negocio aparecerá aquí."
        />
      ) : (
        <>
          <View className="flex-row items-center gap-4 rounded-2xl bg-surface-secondary p-4">
            <ProgressRing percent={progressPct} size={72} stroke={6.5} color={accent} />
            <View className="min-w-0 flex-1 gap-1">
              <View className="flex-row items-center gap-2">
                <Tone label={stMeta.label} tone={stMeta.tone} />
              </View>
              <Text className="text-[14.5px] font-bold text-foreground">
                {p.tasks_done ?? 0} de {p.tasks_total ?? 0} tareas hechas
              </Text>
              <Text className="text-[12px] text-muted">
                {[
                  p.minutes_total ? `${formatMinutes(p.minutes_total)} en total` : null,
                  p.minutes_month ? `${formatMinutes(p.minutes_month)} este mes` : null,
                ]
                  .filter(Boolean)
                  .join(" · ") || "Sin horas apuntadas aún"}
              </Text>
            </View>
          </View>

          {p.start_date || p.due_date ? (
            <View className="flex-row gap-2.5">
              {p.start_date ? (
                <View className="flex-1 rounded-2xl bg-surface-secondary px-3.5 py-2.5">
                  <Text className="text-[11px] text-muted">Empezó</Text>
                  <Text className="mt-0.5 text-[13.5px] font-semibold text-foreground">
                    {formatShortDate(p.start_date)}
                  </Text>
                </View>
              ) : null}
              {p.due_date ? (
                <View className="flex-1 rounded-2xl bg-surface-secondary px-3.5 py-2.5">
                  <Text className="text-[11px] text-muted">Entrega estimada</Text>
                  <Text className="mt-0.5 text-[13.5px] font-semibold text-foreground">
                    {formatShortDate(p.due_date)}
                  </Text>
                </View>
              ) : null}
            </View>
          ) : null}

          {stages.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Etapas del proyecto ({stages.filter((s) => s.done).length}/{stages.length})
              </Text>
              <View className="rounded-2xl bg-surface-secondary p-3.5">
                {stages.map((s, idx) => {
                  const isCurrent = idx === currentStageIdx;
                  const isLast = idx === stages.length - 1;
                  return (
                    <View key={`${s.name}-${idx}`} className="flex-row gap-3">
                      <View className="items-center">
                        <View
                          style={
                            s.done
                              ? { backgroundColor: "#34c759" }
                              : isCurrent
                                ? { backgroundColor: hexWithAlpha(accent, 0.2), borderColor: accent }
                                : { borderColor: border }
                          }
                          className={`h-6 w-6 items-center justify-center rounded-full ${
                            s.done ? "" : "border-2"
                          }`}
                        >
                          {s.done ? (
                            <PortalIcon name="check" size={13} color="#ffffff" />
                          ) : isCurrent ? (
                            <View
                              style={{ backgroundColor: accent }}
                              className="h-2 w-2 rounded-full"
                            />
                          ) : null}
                        </View>
                        {!isLast ? (
                          <View
                            style={{ backgroundColor: s.done ? "#34c759" : border }}
                            className="my-1 w-[2px] flex-1 min-h-[18px]"
                          />
                        ) : null}
                      </View>
                      <View className={`min-w-0 flex-1 ${isLast ? "" : "pb-3"}`}>
                        <View className="flex-row items-center justify-between gap-2">
                          <Text
                            className={`flex-1 text-[13.5px] ${
                              s.done || isCurrent
                                ? "font-semibold text-foreground"
                                : "font-medium text-muted"
                            }`}
                          >
                            {s.name}
                          </Text>
                          {isCurrent ? <Tone label="Ahora" tone="accent" /> : null}
                        </View>
                        {s.done && s.done_at ? (
                          <Text className="mt-0.5 text-[11px] text-muted">
                            Hecha el {formatShortDate(s.done_at)}
                          </Text>
                        ) : null}
                      </View>
                    </View>
                  );
                })}
              </View>
            </View>
          ) : null}

          {p.upcoming?.length ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Lo próximo ({p.upcoming.length})
              </Text>
              <View className="gap-1.5">
                {p.upcoming.map((u, idx) => {
                  const uMeta = UPCOMING_STATUS_META[u.status || "todo"] || UPCOMING_STATUS_META.todo;
                  const due = u.due ? dueInfo(u.due) : null;
                  return (
                    <View
                      key={`${u.title}-${idx}`}
                      className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3.5 py-2.5"
                    >
                      <View
                        style={{ backgroundColor: uMeta.color }}
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                      />
                      <View className="min-w-0 flex-1">
                        <Text
                          className="text-[13px] font-semibold text-foreground"
                          numberOfLines={2}
                        >
                          {u.title}
                        </Text>
                        <Text
                          className={`mt-0.5 text-[11.5px] ${
                            due?.tone === "late"
                              ? "font-medium text-danger"
                              : due?.tone === "soon"
                                ? "font-medium text-warning"
                                : "text-muted"
                          }`}
                        >
                          {[uMeta.label, due?.text].filter(Boolean).join(" · ")}
                        </Text>
                      </View>
                    </View>
                  );
                })}
              </View>
            </View>
          ) : null}

          {milestones.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Hitos y entregas
              </Text>
              <View className="gap-1.5">
                {milestones.map((m) => {
                  const meta = POST_KIND_META[m.kind || "milestone"] || POST_KIND_META.milestone;
                  return (
                    <ScalePressable
                      key={m.id}
                      onPress={() =>
                        openOverlay({ type: "hilo", target: "post", id: m.id, title: m.title })
                      }
                      scaleTo={0.98}
                      className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
                    >
                      <Bubble
                        icon={m.kind === "delivery" ? "gift-outline" : "trophy-outline"}
                        color={meta.color}
                        size={34}
                      />
                      <View className="min-w-0 flex-1">
                        <Text
                          className="text-[13px] font-semibold text-foreground"
                          numberOfLines={1}
                        >
                          {m.title}
                        </Text>
                        <Text className="text-[11px] text-muted">
                          {meta.label} · {formatAgo(m.occurred_at)}
                        </Text>
                      </View>
                      <PortalIcon name="chevron-right" size={13} color={muted} />
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
          ) : null}

          {others.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Otros proyectos ({others.length})
              </Text>
              <View className="gap-1.5">
                {others.map((o) => {
                  const oSt = PROJECT_STATUS_META[o.status || "active"] || PROJECT_STATUS_META.active;
                  return (
                    <ScalePressable
                      key={o.id}
                      onPress={() => setSelectedId(o.id)}
                      scaleTo={0.98}
                      className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5"
                    >
                      <Bubble icon="flag-outline" color={accent} size={34} />
                      <View className="min-w-0 flex-1">
                        <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                          {o.name}
                        </Text>
                        <Text className="text-[11.5px] text-muted">
                          {o.tasks_done ?? 0} de {o.tasks_total ?? 0} tareas
                        </Text>
                      </View>
                      <Tone label={oSt.label} tone={oSt.tone} />
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
          ) : null}
        </>
      )}
    </Hoja>
  );
}

function InformeHoja(): JSX.Element {
  const router = useRouter();
  const { data, closeOverlay, openOverlay } = usePortal();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const totals = useMemo(
    () =>
      [...(data?.metrics ?? [])]
        .filter((x) => x.channel === "total")
        .sort((a, b) => b.month.localeCompare(a.month)),
    [data?.metrics],
  );
  const currentYm = todayIso().slice(0, 7);
  const maxYm = totals[0] && totals[0].month.slice(0, 7) > currentYm
    ? totals[0].month.slice(0, 7)
    : currentYm;
  const [month, setMonth] = useState<string>(totals[0]?.month.slice(0, 7) || currentYm);
  const prevYm = shiftMonthYm(month, -1);

  const curMetric = totals.find((x) => x.month.slice(0, 7) === month);
  const prevMetric = totals.find((x) => x.month.slice(0, 7) === prevYm);

  const workDone = useMemo(
    () =>
      (data?.work ?? [])
        .filter((w) => w.status === "done" && (w.day || "").slice(0, 7) === month)
        .sort((a, b) => b.day.localeCompare(a.day)),
    [data?.work, month],
  );
  const workMins = workDone.reduce((s, w) => s + (w.minutes || 0), 0);
  const catBreakdown = useMemo(() => {
    const map = new Map<string, number>();
    for (const w of workDone) {
      const cat = w.category || "General";
      map.set(cat, (map.get(cat) || 0) + (w.minutes || 30));
    }
    return Array.from(map.entries()).sort((a, b) => b[1] - a[1]);
  }, [workDone]);
  const topCatVal = Math.max(1, ...catBreakdown.map(([, v]) => v));

  const published = useMemo(
    () =>
      (data?.content ?? [])
        .filter((c) => c.status === "published" && (c.date || "").slice(0, 7) === month)
        .sort((a, b) => (a.date || "").localeCompare(b.date || "")),
    [data?.content, month],
  );
  const leadsMonth = useMemo(
    () => (data?.leads ?? []).filter((l) => (l.date || "").slice(0, 7) === month),
    [data?.leads, month],
  );
  const wonLeads = leadsMonth.filter((l) => l.stage === "ganado");
  const milestonesMonth = useMemo(
    () =>
      (data?.posts ?? []).filter(
        (p) =>
          ["milestone", "delivery", "report"].includes(p.kind || "") &&
          (p.occurred_at || "").slice(0, 7) === month,
      ),
    [data?.posts, month],
  );
  const meetingsMonth = useMemo(
    () =>
      (data?.meetings ?? []).filter(
        (m) =>
          ["confirmed", "done"].includes(m.status) &&
          (m.starts_at || "").slice(0, 7) === month,
      ),
    [data?.meetings, month],
  );

  const pctDelta = (a?: number | null, b?: number | null) =>
    b && b > 0 ? ((a || 0) - b) / b : null;
  const engRate =
    curMetric && curMetric.reach
      ? (((curMetric.engagement || 0) / curMetric.reach) * 100).toFixed(1)
      : null;
  const cpl = curMetric && curMetric.leads ? formatMoney((curMetric.spend || 0) / curMetric.leads) : null;
  const isEmpty =
    !curMetric &&
    workDone.length === 0 &&
    published.length === 0 &&
    leadsMonth.length === 0 &&
    milestonesMonth.length === 0 &&
    meetingsMonth.length === 0;

  async function shareReport(): Promise<void> {
    const lines = [
      `Informe de ${formatMonthFull(month)} · ${data?.client.name || "Schwarck"}`,
      "",
      workDone.length
        ? `- ${workDone.length} tareas completadas${workMins ? ` (${formatMinutes(workMins)})` : ""}`
        : null,
      published.length ? `- ${published.length} publicaciones` : null,
      curMetric?.reach ? `- ${formatCompact(curMetric.reach)} de alcance` : null,
      curMetric?.engagement ? `- ${formatCompact(curMetric.engagement)} interacciones` : null,
      curMetric?.leads || leadsMonth.length
        ? `- ${curMetric?.leads ?? leadsMonth.length} leads${wonLeads.length ? ` (${wonLeads.length} ganados)` : ""}`
        : null,
      curMetric?.sales ? `- Ventas: ${formatMoney(curMetric.sales)}` : null,
      meetingsMonth.length ? `- ${meetingsMonth.length} reuniones` : null,
      "",
      "Preparado con Schwarck Portal",
    ]
      .filter((line) => line !== null)
      .join("\n");
    try {
      await Share.share({ title: `Informe ${formatMonthFull(month)}`, message: lines });
    } catch {
      toast.show({ label: "No se pudo compartir", variant: "warning" });
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Resumen ejecutivo"
      title={`Informe · ${formatMonthFull(month)}`}
      subtitle={
        curMetric && prevMetric
          ? `${data?.client.name || "Portal"} · comparado con ${formatMonthFull(prevYm)}`
          : data?.client.name || "Schwarck Developer"
      }
      footer={
        <>
          <PillButton
            label="Compartir"
            icon="share-social-outline"
            variant="secondary"
            disabled={isEmpty}
            onPress={() => void shareReport()}
          />
          <PillButton
            label="Ver gráficas"
            icon="bar-chart-outline"
            onPress={() => {
              closeOverlay();
              router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href);
            }}
          />
        </>
      }
    >
      <View className="flex-row items-center justify-between rounded-2xl border border-border bg-surface-secondary px-2 py-2">
        <ScalePressable
          onPress={() => setMonth((m) => shiftMonthYm(m, -1))}
          className="h-9 w-9 items-center justify-center rounded-full bg-surface"
        >
          <PortalIcon name="chevron-left" size={15} color={fg} />
        </ScalePressable>
        <View className="flex-row items-center gap-2.5">
          <PortalLogo client={data?.client} size={26} />
          <View>
            <Text className="text-[13.5px] font-bold capitalize text-foreground">
              {formatMonthFull(month)}
            </Text>
            <Text className="text-[10.5px] text-muted">
              {meetingsMonth.length
                ? `${meetingsMonth.length} ${meetingsMonth.length === 1 ? "reunión" : "reuniones"} · `
                : ""}
              Schwarck Developer
            </Text>
          </View>
        </View>
        <ScalePressable
          disabled={month >= maxYm}
          onPress={() => setMonth((m) => shiftMonthYm(m, 1))}
          className={`h-9 w-9 items-center justify-center rounded-full bg-surface ${
            month >= maxYm ? "opacity-30" : ""
          }`}
        >
          <PortalIcon name="chevron-right" size={15} color={fg} />
        </ScalePressable>
      </View>

      {isEmpty ? (
        <EmptyCard
          icon="stats-chart-outline"
          title="Nada registrado este mes"
          description={`No hay trabajo, publicaciones ni métricas cargadas en ${formatMonthFull(month)}. Usa las flechas para revisar meses anteriores.`}
        />
      ) : (
        <>
          <KpiGrid
            items={[
              {
                label: "Tareas hechas",
                value: workDone.length,
                sub: workMins ? formatMinutes(workMins) : "En el mes",
                tone: workDone.length ? "success" : "default",
              },
              {
                label: "Publicaciones",
                value: curMetric?.posts ?? published.length,
                sub: published.length ? `${published.length} en calendario` : undefined,
              },
              ...(curMetric
                ? [
                    {
                      label: "Alcance",
                      value: formatCompact(curMetric.reach),
                      delta: pctDelta(curMetric.reach, prevMetric?.reach),
                      tone: "accent" as const,
                    },
                    {
                      label: "Interacciones",
                      value: formatCompact(curMetric.engagement),
                      delta: pctDelta(curMetric.engagement, prevMetric?.engagement),
                      sub: engRate ? `Engagement ${engRate}%` : undefined,
                    },
                    {
                      label: "Leads",
                      value: curMetric.leads ?? leadsMonth.length,
                      delta: pctDelta(curMetric.leads, prevMetric?.leads),
                      sub: wonLeads.length
                        ? `${wonLeads.length} ${wonLeads.length === 1 ? "ganado" : "ganados"}`
                        : curMetric.sales
                          ? formatMoney(curMetric.sales)
                          : undefined,
                      tone: "success" as const,
                    },
                    {
                      label: "Coste por lead",
                      value: cpl || "—",
                      sub: curMetric.spend ? `Inversión ${formatMoney(curMetric.spend)}` : undefined,
                    },
                  ]
                : leadsMonth.length > 0
                  ? [
                      {
                        label: "Leads",
                        value: leadsMonth.length,
                        sub: wonLeads.length ? `${wonLeads.length} ganados` : "Registrados",
                        tone: "accent" as const,
                      },
                    ]
                  : []),
            ]}
          />

          {workDone.length > 0 ? (
            <View className="gap-2">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Trabajo por área ({workDone.length})
              </Text>
              {catBreakdown.length > 0 ? (
                <View className="gap-2 rounded-2xl bg-surface-secondary p-3.5">
                  {catBreakdown.map(([cat, mins]) => (
                    <View key={cat} className="gap-1">
                      <View className="flex-row items-center justify-between">
                        <Text className="text-[12px] font-medium text-foreground">{cat}</Text>
                        <Text className="text-[11.5px] font-semibold text-muted">
                          {formatMinutes(mins)}
                        </Text>
                      </View>
                      <View className="h-1.5 overflow-hidden rounded-full bg-default">
                        <View
                          style={{
                            width: `${Math.max(8, Math.round((mins / topCatVal) * 100))}%`,
                            backgroundColor: accent,
                          }}
                          className="h-full rounded-full"
                        />
                      </View>
                    </View>
                  ))}
                </View>
              ) : null}

              <View className="gap-1.5 rounded-2xl bg-surface-secondary p-3">
                {workDone.slice(0, 6).map((w) => (
                  <View key={w.id} className="flex-row items-center gap-2">
                    <PortalIcon name="circle-check-fill" size={14} color="#34c759" />
                    <Text className="flex-1 text-[12.5px] text-foreground" numberOfLines={1}>
                      {w.title}
                    </Text>
                    <Text className="text-[11px] text-muted">{formatShortDate(w.day)}</Text>
                  </View>
                ))}
                {workDone.length > 6 ? (
                  <Text className="pt-1 text-[11px] text-muted">
                    y {workDone.length - 6} tareas más en Cronología
                  </Text>
                ) : null}
              </View>
            </View>
          ) : null}

          {published.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Lo que se publicó ({published.length})
              </Text>
              <View className="gap-1.5">
                {published.slice(0, 8).map((c) => {
                  const chs = c.channels?.length ? c.channels : c.channel ? [c.channel] : [];
                  return (
                    <ScalePressable
                      key={c.id}
                      onPress={() => openOverlay({ type: "pieza", id: c.id })}
                      scaleTo={0.98}
                      className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                    >
                      <View className="flex-row gap-1">
                        {chs.slice(0, 2).map((ch) => (
                          <View
                            key={ch}
                            style={{ backgroundColor: CHANNEL_META[ch]?.color || accent }}
                            className="h-2.5 w-2.5 rounded-full"
                          />
                        ))}
                      </View>
                      <Text
                        className="min-w-0 flex-1 text-[13px] font-medium text-foreground"
                        numberOfLines={1}
                      >
                        {c.title}
                      </Text>
                      <Text className="text-[11px] text-muted">
                        {[contentFormatLabel(c.format), formatShortDate(c.date)].filter(Boolean).join(" · ")}
                      </Text>
                      <PortalIcon name="chevron-right" size={13} color={muted} />
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
          ) : null}

          {milestonesMonth.length > 0 || meetingsMonth.length > 0 ? (
            <View className="gap-1.5">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Hitos y reuniones
              </Text>
              <View className="gap-1.5">
                {milestonesMonth.map((m) => (
                  <ScalePressable
                    key={m.id}
                    onPress={() =>
                      openOverlay({ type: "hilo", target: "post", id: m.id, title: m.title })
                    }
                    scaleTo={0.98}
                    className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <PortalIcon name="cup" size={14} color="#9c27b0" />
                    <Text className="flex-1 text-[13px] font-medium text-foreground" numberOfLines={1}>
                      {m.title}
                    </Text>
                    <Text className="text-[11px] text-muted">
                      {formatShortDate(m.occurred_at)}
                    </Text>
                  </ScalePressable>
                ))}
                {meetingsMonth.map((mt) => (
                  <ScalePressable
                    key={mt.id}
                    onPress={() => openOverlay({ type: "reuniones" })}
                    scaleTo={0.98}
                    className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <PortalIcon name="video" size={14} color="#34c759" />
                    <Text className="flex-1 text-[13px] font-medium text-foreground" numberOfLines={1}>
                      {mt.topic}
                    </Text>
                    <Text className="text-[11px] text-muted">
                      {formatShortDate(mt.starts_at)}
                    </Text>
                  </ScalePressable>
                ))}
              </View>
            </View>
          ) : null}
        </>
      )}
    </Hoja>
  );
}

/** Clave estable de un overlay: tipo + campos simples (+ id de los objetos). */
function overlayKey(o: NonNullable<ActiveOverlay>): string {
  const parts: string[] = [o.type];
  for (const [k, v] of Object.entries(o)) {
    if (k === "type" || v == null) continue;
    if (typeof v === "object") {
      const id = (v as { id?: unknown }).id;
      if (id != null) parts.push(`${k}=${String(id)}`);
    } else {
      parts.push(`${k}=${String(v)}`);
    }
  }
  return parts.join("|");
}

/**
 * Anfitrión de las hojas del portal. Envuelve el enrutador en HojaPresence para
 * que, al cerrarse un overlay desde el código, la hoja baje con su animación
 * en lugar de desaparecer de golpe.
 */
export function PortalOverlays(): JSX.Element | null {
  const overlay = usePortalOverlay();
  return (
    <HojaPresence presenceKey={overlay ? overlayKey(overlay) : null}>
      {overlay ? <OverlayRouter overlay={overlay} /> : null}
    </HojaPresence>
  );
}

function OverlayRouter({ overlay }: { overlay: NonNullable<ActiveOverlay> }): JSX.Element | null {
  const router = useRouter();
  const { theme } = useUniwind();
  const {
    closeOverlay,
    openOverlay,
    data,
    mode,
    portals,
    activeEntry,
    studio,
    can,
    userName,
    userEmail,
    enterDemo,
    selectPortal,
    dockShowLabels,
    setDockShowLabels,
    setThemePref,
    signOut,
  } = usePortal();
  const { nexus } = useOpciones();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");

  if (overlay.type === "pieza") return <PiezaHoja key={overlay.id} id={overlay.id} />;
  if (overlay.type === "enviar") return <EnviarHoja initialTaskId={overlay.taskId} />;
  if (overlay.type === "buscar") return <BuscarHoja />;
  if (overlay.type === "comando") return <CommandPalette />;
  if (overlay.type === "novedades") return <NovedadesHoja />;
  if (overlay.type === "revisar") return <RevisarHoja />;
  if (overlay.type === "notificaciones") {
    return (
      <NotificationCenterHoja
        initialFilter={overlay.filter}
        initialOpenDnd={overlay.openDnd}
      />
    );
  }
  if (overlay.type === "chat") {
    return <ChatHoja initialTarget={overlay.target} initialTargetId={overlay.targetId} />;
  }
  if (overlay.type === "hilo") {
    return <HiloHoja target={overlay.target} id={overlay.id} title={overlay.title} />;
  }
  if (overlay.type === "crear") {
    return (
      <CreateEntityHoja
        key={`${overlay.kind}-${overlay.post?.id || overlay.work?.id || overlay.lead?.id || overlay.meeting?.id || overlay.content?.id || overlay.task?.id || overlay.resource?.id || overlay.date || (overlay.nexus ? "nexus" : "new")}`}
        kind={overlay.kind}
        post={overlay.post}
        work={overlay.work}
        lead={overlay.lead}
        meeting={overlay.meeting}
        content={overlay.content}
        task={overlay.task}
        resource={overlay.resource}
        date={overlay.date}
        nexus={overlay.nexus}
      />
    );
  }
  if (overlay.type === "importar-calendario") return <ImportCalendarHoja />;
  if (overlay.type === "confirmar-reunion") {
    return <ConfirmMeetingHoja key={overlay.id} meetingId={overlay.id} />;
  }
  if (overlay.type === "reuniones") return <ReunionesListHoja />;
  if (overlay.type === "valorar") return <ValorarHoja preset={overlay.preset} />;
  if (overlay.type === "documento") return <DocumentoHoja id={overlay.id} />;
  if (overlay.type === "personalizar-inicio") return <PersonalizarInicioHoja />;
  if (overlay.type === "metricas") return <MetricasHoja />;

  if (overlay.type === "portales" || overlay.type === "todos") {
    const isTodos = overlay.type === "todos";
    const totalAlerts = portals.reduce((s, e) => s + (e.alerts || 0), 0);
    const withAlerts = portals.filter((e) => (e.alerts || 0) > 0).length;
    const sortedPortals = isTodos
      ? [...portals].sort((a, b) => (b.alerts || 0) - (a.alerts || 0))
      : portals;

    return (
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow={isTodos ? "Resumen multi-cliente" : "Espacios de trabajo"}
        title={isTodos ? "Hoy en todos tus clientes" : "Cambiar de proyecto"}
        subtitle={
          isTodos
            ? totalAlerts
              ? `${totalAlerts} pendientes repartidos en ${withAlerts} ${withAlerts === 1 ? "portal" : "portales"}`
              : "Todos los portales están al día"
            : `${portals.length} portales activos`
        }
      >
        {isTodos ? (
          <KpiGrid
            items={[
              { label: "Portales", value: portals.length, sub: "Activos" },
              {
                label: "Pendientes",
                value: totalAlerts,
                sub: withAlerts ? `En ${withAlerts} clientes` : "Todo revisado",
                tone: totalAlerts ? "warning" : "success",
              },
            ]}
          />
        ) : null}

        <View className="gap-2">
          {sortedPortals.map((entry) => {
            const active = entry.client.id === activeEntry?.client.id;
            return (
              <ScalePressable
                key={entry.client.id}
                onPress={() => void selectPortal(entry.client.id)}
                scaleTo={0.98}
                className={`flex-row items-center gap-3 rounded-2xl border p-3 ${
                  active ? "border-accent bg-surface-secondary" : "border-border bg-surface-secondary"
                }`}
              >
                <PortalLogo client={entry.client} size={38} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[14px] font-semibold text-foreground" numberOfLines={1}>
                    {entry.client.name}
                  </Text>
                  <Text className="text-[12px] text-muted" numberOfLines={1}>
                    {entry.client.industry || "Portal activo"}
                  </Text>
                </View>
                {entry.alerts ? (
                  <Tone label={`${entry.alerts} pend.`} tone="warning" />
                ) : active ? (
                  <PortalIcon name="circle-check-fill" size={19} color={accent} />
                ) : (
                  <Tone label="Al día" tone="success" />
                )}
              </ScalePressable>
            );
          })}
        </View>
      </Hoja>
    );
  }

  if (overlay.type === "cuenta") {
    const isDark = theme === "dark";
    const rows = [
      ...(mode !== "live"
        ? [
            {
              icon: "swap-horizontal-outline" as IoniconName,
              color: "#9c27b0",
              title: studio ? "Cambiar a Demo Cliente" : "Cambiar a Demo Estudio",
              sub: studio
                ? "Ver el portal como lo ve tu cliente"
                : "Probar herramientas y creación del estudio",
              onPress: () => {
                enterDemo(!studio);
                closeOverlay();
              },
            },
          ]
        : []),
      {
        icon: "options-outline" as IoniconName,
        color: "#00b8d4",
        title: "Personalizar Inicio",
        sub: "Widgets visibles, orden y accesos directos",
        onPress: () => openOverlay({ type: "personalizar-inicio" }),
      },
      {
        icon: "settings-outline" as IoniconName,
        color: "#00b8d4",
        title: "Perfil y ajustes",
        sub: "Biometría, apariencia y datos de cuenta",
        onPress: () => {
          closeOverlay();
          router.push("/perfil");
        },
      },
      {
        icon: isDark ? ("sunny-outline" as IoniconName) : ("moon-outline" as IoniconName),
        color: "#ff9800",
        title: isDark ? "Cambiar a modo claro" : "Cambiar a modo oscuro",
        sub: isDark ? "Fondo claro #f1f2f3" : "Negro puro AMOLED",
        onPress: () => {
          void setThemePref(isDark ? "light" : "dark");
          closeOverlay();
        },
      },
      {
        icon: dockShowLabels ? ("apps-outline" as IoniconName) : ("albums-outline" as IoniconName),
        color: "#00b8d4",
        title: dockShowLabels ? "Barra inferior: solo iconos" : "Barra inferior: con etiquetas",
        sub: dockShowLabels
          ? "Ocultar nombres para un dock más limpio"
          : "Mostrar icono + nombre en cada pestaña",
        onPress: () => {
          void setDockShowLabels(!dockShowLabels);
        },
      },
      ...(can("project.view")
        ? [
            {
              icon: "cube-outline" as IoniconName,
              color: "#387aff",
              title: "Tu proyecto",
              sub: "Etapas, horas invertidas y avances",
              onPress: () => openOverlay({ type: "proyecto" }),
            },
          ]
        : []),
      {
        icon: "calendar-outline" as IoniconName,
        color: "#34c759",
        title: "Reuniones",
        sub: "Próximas llamadas o pedir una nueva",
        onPress: () => openOverlay({ type: "reuniones" }),
      },
      ...(can("metrics.view")
        ? [
            {
              icon: "stats-chart-outline" as IoniconName,
              color: "#9c27b0",
              title: "Informe del mes",
              sub: "Resumen ejecutivo de resultados",
              onPress: () => openOverlay({ type: "informe" }),
            },
          ]
        : []),
    ];

    return (
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow={mode !== "live" ? (studio ? "Demo · Estudio" : "Demo · Cliente") : undefined}
        title={userName}
        subtitle={userEmail || (studio ? "Cuenta de estudio" : "Portal del cliente")}
      >
        <View className="gap-2">
          {rows.map((row) => (
            <ScalePressable
              key={row.title}
              onPress={row.onPress}
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon={row.icon} color={row.color} size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[14px] font-semibold text-foreground">{row.title}</Text>
                <Text className="text-[11.5px] text-muted">{row.sub}</Text>
              </View>
              <PortalIcon name="chevron-right" size={15} color={muted} />
            </ScalePressable>
          ))}

          <PillButton
            label="Cerrar sesión"
            icon="log-out-outline"
            variant="danger-soft"
            size="lg"
            className="mt-2"
            onPress={() =>
              confirmAction({
                title: "¿Cerrar sesión?",
                message: "Volverás a la pantalla de acceso.",
                confirmLabel: "Cerrar sesión",
                onConfirm: () => signOut(),
              })
            }
          />
        </View>
      </Hoja>
    );
  }

  if (overlay.type === "crear-menu") {
    const options: {
      key: string;
      label: string;
      sub: string;
      icon: IoniconName;
      color: string;
      onPress: () => void;
    }[] = [
      {
        key: "report",
        label: "Reporte del día",
        sub: "Varias líneas + bloqueos y notas",
        icon: "clipboard-outline",
        color: "#34c759",
        onPress: () => openOverlay({ type: "crear", kind: "report" }),
      },
      {
        key: "nexus",
        label: "Pegar de Nexus",
        sub: "Pega el reporte y lo divide tarea por tarea",
        icon: "copy-outline",
        color: "#22c9a6",
        onPress: () => openOverlay({ type: "crear", kind: "report", nexus: true }),
      },
      {
        key: "work",
        label: "Trabajo puntual",
        sub: "Tarea con categoría, tiempo y enlace",
        icon: "checkmark-done-outline",
        color: "#34c759",
        onPress: () => openOverlay({ type: "crear", kind: "work" }),
      },
      {
        key: "post",
        label: "Anuncio o avance",
        sub: "En cronología, con fecha y fijado",
        icon: "megaphone-outline",
        color: "#ff9800",
        onPress: () => openOverlay({ type: "crear", kind: "post" }),
      },
      {
        key: "content",
        label: "Publicación",
        sub: "Ficha completa en el calendario",
        icon: "calendar-outline",
        color: "#00b8d4",
        onPress: () => openOverlay({ type: "crear", kind: "content" }),
      },
      {
        key: "import",
        label: "Importar calendario",
        sub: "Carga varias publicaciones desde JSON",
        icon: "sparkles-outline",
        color: "#00b8d4",
        onPress: () => openOverlay({ type: "importar-calendario" }),
      },
      {
        key: "task",
        label: "Petición",
        sub: "Pedir archivo, enlace o aprobación",
        icon: "file-tray-outline",
        color: "#ff3b30",
        onPress: () => openOverlay({ type: "crear", kind: "task" }),
      },
      {
        key: "resource",
        label: "Recurso",
        sub: "Enlace, doc, vídeo o guía",
        icon: "folder-outline",
        color: "#387aff",
        onPress: () => openOverlay({ type: "crear", kind: "resource" }),
      },
      {
        key: "lead",
        label: "Lead",
        sub: "Contacto, origen, etapa y valor",
        icon: "people-outline",
        color: "#9c27b0",
        onPress: () => openOverlay({ type: "crear", kind: "lead" }),
      },
      {
        key: "metrics",
        label: "Cifras del mes",
        sub: "Alcance, leads, ventas y canales",
        icon: "bar-chart-outline",
        color: "#00b8d4",
        onPress: () => openOverlay({ type: "metricas" }),
      },
      {
        key: "meeting",
        label: "Reunión",
        sub: "Agendar fecha, hora y enlace",
        icon: "videocam-outline",
        color: "#387aff",
        onPress: () => openOverlay({ type: "crear", kind: "meeting" }),
      },
    ];
    return (
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow="Modo estudio"
        title="Crear en el portal"
        subtitle={`Lo que publiques le llega a ${data?.client.name || "el cliente"} al momento.`}
      >
        <View className="gap-2">
          {options.filter((o) => nexus || o.key !== "nexus").map((o) => (
            <ScalePressable
              key={o.key}
              onPress={o.onPress}
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
            >
              <Bubble icon={o.icon} color={o.color} size={38} />
              <View className="min-w-0 flex-1">
                <Text className="text-[14px] font-semibold text-foreground">{o.label}</Text>
                <Text className="text-[11.5px] text-muted">{o.sub}</Text>
              </View>
              <PortalIcon name="chevron-right" size={15} color={muted} />
            </ScalePressable>
          ))}
        </View>
      </Hoja>
    );
  }

  if (overlay.type === "proyecto") return <ProyectoHoja />;
  if (overlay.type === "informe") return <InformeHoja />;

  return null;
}
