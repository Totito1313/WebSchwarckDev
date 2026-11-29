import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, Share, Text, View } from "react-native";
import { useUniwind } from "uniwind";

import {
  ConfirmMeetingHoja,
  CreateEntityHoja,
  ReunionesListHoja,
} from "@/components/PortalCreationDrawers";
import {
  Bubble,
  ChipGroup,
  EmptyCard,
  FieldBox,
  Hoja,
  KpiGrid,
  PillButton,
  PortalLogo,
  ScalePressable,
  SearchBar,
  Segment,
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
  formatCompact,
  formatMinutes,
  formatMoney,
  formatMonthFull,
  formatShortDate,
  shiftMonthYm,
  todayIso,
} from "@/lib/format";
import {
  CLIENT_WIDGET_CATALOG,
  SHORTCUT_CATALOG,
  STUDIO_WIDGET_CATALOG,
} from "@/lib/home-catalog";
import { usePortal } from "@/lib/portal-store";

function PiezaHoja({ id }: { id: string }): JSX.Element | null {
  const {
    data,
    studio,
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

  const item = (data?.content ?? []).find((c) => c.id === id);
  const comments = useMemo(
    () => (data?.comments ?? []).filter((c) => c.target === "content" && c.target_id === id),
    [data?.comments, id],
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
  const canDecide = !studio && (current.status === "review" || !current.client_verdict || changing);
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

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={[item.format || "Publicación", item.pillar].filter(Boolean).join(" · ")}
      title={item.title}
      subtitle={[
        channels.map((ch) => CHANNEL_META[ch]?.label || ch).join(", "),
        formatShortDate(item.date),
        item.time?.slice(0, 5),
      ]
        .filter(Boolean)
        .join(" · ")}
    >
      <View className="flex-row flex-wrap gap-1.5">
        <Tone label={st.label} tone={st.tone} />
        {verdict ? <Tone label={verdict.label} tone={verdict.tone} /> : null}
        {item.campaign ? <Tone label={item.campaign} tone="default" /> : null}
      </View>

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
              <Ionicons name="share-outline" size={12} color={accent} />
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
              <Ionicons name="link-outline" size={14} color={accent} />
              <Text className="flex-1 text-[12.5px] font-medium text-accent" numberOfLines={1}>
                {r.label || r.url}
              </Text>
              <Ionicons name="open-outline" size={13} color={muted} />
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
        <View className="gap-3 rounded-[22px] border border-border bg-surface-secondary p-3.5">
          <Text className="text-[12px] font-semibold text-foreground">Acciones de estudio</Text>
          <ChipGroup
            label="Estado"
            options={[
              { id: "idea", label: "Idea", color: "#8e8e93" },
              { id: "production", label: "Producción", color: "#ff9800" },
              { id: "review", label: "Para revisar", color: "#00b8d4" },
              { id: "approved", label: "Aprobado", color: "#34c759" },
              { id: "scheduled", label: "Programado", color: "#387aff" },
              { id: "published", label: "Publicado", color: "#9c27b0" },
            ]}
            value={current.status}
            onChange={async (v) => {
              const nextSt = String(v);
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
                { label: "Mañana", iso: addDaysIso(todayIso(), 1) },
                { label: "+3 días", iso: addDaysIso(todayIso(), 3) },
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
        </View>
      ) : null}

      {!studio ? (
        <View className="rounded-[22px] border border-border bg-surface-secondary p-3.5 gap-3">
          <View className="flex-row items-center justify-between">
            <Text className="text-[13px] font-semibold text-foreground">Tu visto bueno</Text>
            {item.client_verdict && !changing ? (
              <PillButton
                label="Cambiar"
                size="sm"
                variant="ghost"
                onPress={() => setChanging(true)}
              />
            ) : null}
          </View>

          {item.client_note ? (
            <Text className="text-[12px] text-muted">Nota anterior: «{item.client_note}»</Text>
          ) : null}

          {canDecide && (!item.client_verdict || changing) ? (
            <>
              <FieldBox
                value={note}
                onChangeText={setNote}
                placeholder="Comentario opcional si pides ajustes…"
              />
              <View className="flex-row gap-2">
                <PillButton
                  label="Aprobar"
                  icon="checkmark-circle-outline"
                  variant="primary"
                  disabled={busy}
                  className="flex-1"
                  onPress={() => void decide("approved")}
                />
                <PillButton
                  label="Cambios"
                  icon="create-outline"
                  variant="secondary"
                  disabled={busy}
                  className="flex-1"
                  onPress={() => void decide("changes")}
                />
              </View>
              <PillButton
                label="Descartar esta idea"
                variant="danger-soft"
                size="sm"
                disabled={busy}
                onPress={() => void decide("rejected")}
              />
            </>
          ) : (
            <Text className="text-[12px] text-muted">
              {verdict ? `Estado actual: ${verdict.label}.` : "El estudio está preparando esta pieza."}
            </Text>
          )}
        </View>
      ) : null}

      <View className="gap-2.5 pt-1">
        <Text className="text-[13px] font-semibold text-foreground">
          Conversación ({comments.length})
        </Text>
        {comments.length === 0 ? (
          <Text className="text-[12px] text-muted">Todavía no hay comentarios en esta pieza.</Text>
        ) : (
          <View className="gap-2">
            {comments.map((c) => {
              const mine = studio ? Boolean(c.from_studio) : !c.from_studio;
              return (
                <View
                  key={c.id}
                  style={
                    mine
                      ? {
                          backgroundColor: hexWithAlpha(accent, 0.14),
                          borderColor: hexWithAlpha(accent, 0.3),
                        }
                      : undefined
                  }
                  className={`max-w-[88%] rounded-[20px] border px-3.5 py-2.5 ${
                    mine
                      ? "self-end rounded-br-md"
                      : "self-start rounded-bl-md border-border bg-surface-secondary"
                  }`}
                >
                  <View className="flex-row items-center justify-between gap-3">
                    <Text className="text-[11px] font-semibold text-foreground">
                      {mine ? "Tú" : c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                    </Text>
                    <Text className="text-[10px] text-muted">{formatAgo(c.created_at)}</Text>
                  </View>
                  <Text className="mt-1 text-[13px] leading-[19px] text-foreground">{c.body}</Text>
                </View>
              );
            })}
          </View>
        )}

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
            icon="send"
            variant="primary"
            disabled={busy || !comment.trim()}
            onPress={() => void sendComment()}
          />
        </View>
      </View>
    </Hoja>
  );
}

function EnviarHoja({ initialTaskId }: { initialTaskId?: string | null }): JSX.Element {
  const { data, studio, closeOverlay, openOverlay, submitDelivery } = usePortal();
  const { toast } = useToast();

  const pending = useMemo(
    () => (data?.tasks ?? []).filter((t) => t.status === "pending"),
    [data?.tasks],
  );
  const task = initialTaskId ? pending.find((t) => t.id === initialTaskId) ?? null : null;

  const [kind, setKind] = useState<"message" | "link">(
    task?.expects === "link" ? "link" : "message",
  );
  const [taskId, setTaskId] = useState<string>(task?.id || "");
  const [body, setBody] = useState("");
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const muted = useThemeColor("muted");

  async function handleSend(): Promise<void> {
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
    try {
      await submitDelivery({
        taskId: taskId || null,
        kind,
        body: body.trim() || undefined,
        url: kind === "link" ? url.trim() : undefined,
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
          : "Comparte un mensaje o pega un enlace (Drive, Canva, WeTransfer…)"
      }
      footer={
        <>
          <PillButton label="Cancelar" variant="secondary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Enviando…" : task ? "Entregar" : "Enviar"}
            icon="paper-plane-outline"
            disabled={busy}
            onPress={() => void handleSend()}
          />
        </>
      }
    >
      {!task && !studio ? (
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
          <Ionicons name="chevron-forward" size={16} color={muted} />
        </Pressable>
      ) : null}

      <Segment
        items={[
          { id: "message", label: "Mensaje" },
          { id: "link", label: "Enlace" },
        ]}
        value={kind}
        onChange={(id) => setKind(id as "message" | "link")}
      />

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
        label={kind === "link" ? "Comentario (opcional)" : "Mensaje"}
        value={body}
        onChangeText={setBody}
        placeholder={
          kind === "link" ? "Algo que debamos saber…" : "Escribe tu mensaje para el estudio…"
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

function BuscarHoja(): JSX.Element {
  const router = useRouter();
  const { data, closeOverlay, openOverlay } = usePortal();
  const [q, setQ] = useState("");
  const muted = useThemeColor("muted");

  const hits = useMemo(() => {
    const words = foldText(q.trim()).split(/\s+/).filter(Boolean);
    if (!words.length || !data) return [];
    const out: {
      id: string;
      group: string;
      title: string;
      sub: string;
      icon: IoniconName;
      color: string;
      onPress: () => void;
    }[] = [];
    const match = (s: string) => {
      const f = foldText(s);
      return words.every((w) => f.includes(w));
    };

    for (const c of data.content) {
      if (match(`${c.title} ${c.caption || ""} ${c.pillar || ""} ${c.format || ""}`)) {
        out.push({
          id: `c-${c.id}`,
          group: "Publicaciones",
          title: c.title,
          sub: `${CONTENT_STATUS_META[c.status]?.label || c.status} · ${formatShortDate(c.date)}`,
          icon: "sparkles-outline",
          color: CHANNEL_META[c.channel || ""]?.color || "#00b8d4",
          onPress: () => openOverlay({ type: "pieza", id: c.id }),
        });
      }
    }
    for (const w of data.work) {
      if (match(`${w.title} ${w.category || ""}`)) {
        out.push({
          id: `w-${w.id}`,
          group: "Trabajo",
          title: w.title,
          sub: `${formatShortDate(w.day)} ${w.category ? `· ${w.category}` : ""}`,
          icon: "checkmark-done-outline",
          color: "#34c759",
          onPress: () => {
            closeOverlay();
            router.push("/(tabs)/cronologia");
          },
        });
      }
    }
    for (const t of data.tasks) {
      if (match(`${t.title} ${t.description || ""}`)) {
        out.push({
          id: `t-${t.id}`,
          group: "Peticiones",
          title: t.title,
          sub: t.status === "done" ? "Revisada" : t.status === "submitted" ? "En revisión" : "Por hacer",
          icon: "file-tray-outline",
          color: "#ff9800",
          onPress: () => {
            closeOverlay();
            router.push("/(tabs)/peticiones");
          },
        });
      }
    }
    for (const r of data.resources) {
      if (match(`${r.title} ${r.description || ""} ${r.category || ""}`)) {
        out.push({
          id: `r-${r.id}`,
          group: "Recursos",
          title: r.title,
          sub: r.category || "Recurso",
          icon: "folder-outline",
          color: RESOURCE_KIND_META[r.kind || "link"]?.color || "#387aff",
          onPress: () => {
            closeOverlay();
            router.push("/(tabs)/recursos");
          },
        });
      }
    }
    for (const d of data.documents) {
      if (match(`${d.title || ""} ${d.number || ""}`)) {
        out.push({
          id: `d-${d.id}`,
          group: "Documentos",
          title: d.title || d.number || "Documento",
          sub: `${DOC_TYPE_META[d.type]?.label || d.type} · ${formatMoney(d.total, d.currency || "USD")}`,
          icon: "document-text-outline",
          color: DOC_TYPE_META[d.type]?.color || "#387aff",
          onPress: () => {
            closeOverlay();
            router.push("/(tabs)/recursos");
          },
        });
      }
    }
    for (const l of data.leads) {
      if (match(`${l.name} ${l.contact || ""} ${l.notes || ""}`)) {
        out.push({
          id: `l-${l.id}`,
          group: "Leads",
          title: l.name,
          sub: LEAD_STAGE_META[l.stage]?.label || l.stage,
          icon: "people-outline",
          color: "#9c27b0",
          onPress: () => {
            closeOverlay();
            router.push("/(tabs)/marketing");
          },
        });
      }
    }
    return out;
  }, [q, data, openOverlay, closeOverlay, router]);

  return (
    <Hoja
      open
      onClose={closeOverlay}
      title="Buscar"
      subtitle={`En ${data?.client.name || "tu proyecto"}`}
    >
      <SearchBar
        value={q}
        onChangeText={setQ}
        placeholder="Publicaciones, trabajo, recursos, documentos, leads…"
      />

      {!q.trim() ? (
        <View className="gap-3">
          <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Accesos rápidos
          </Text>
          <View className="flex-row flex-wrap gap-2">
            {[
              {
                label: "Reuniones",
                icon: "videocam-outline" as IoniconName,
                onPress: () => openOverlay({ type: "reuniones" }),
              },
              {
                label: "Informe del mes",
                icon: "stats-chart-outline" as IoniconName,
                onPress: () => openOverlay({ type: "informe" }),
              },
              {
                label: "Proyecto",
                icon: "cube-outline" as IoniconName,
                onPress: () => openOverlay({ type: "proyecto" }),
              },
              {
                label: "Calendario",
                icon: "calendar-outline" as IoniconName,
                onPress: () => {
                  closeOverlay();
                  router.push("/(tabs)/marketing");
                },
              },
              {
                label: "Peticiones",
                icon: "file-tray-outline" as IoniconName,
                onPress: () => {
                  closeOverlay();
                  router.push("/(tabs)/peticiones");
                },
              },
              {
                label: "Recursos",
                icon: "folder-outline" as IoniconName,
                onPress: () => {
                  closeOverlay();
                  router.push("/(tabs)/recursos");
                },
              },
            ].map((item) => (
              <ScalePressable
                key={item.label}
                onPress={item.onPress}
                className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface-secondary px-3 py-2"
              >
                <Ionicons name={item.icon} size={14} color={muted} />
                <Text className="text-[12.5px] font-semibold text-foreground">{item.label}</Text>
              </ScalePressable>
            ))}
          </View>
          <EmptyCard
            icon="search-outline"
            title="Busca en todo el proyecto"
            description="Escribe cualquier palabra para encontrar publicaciones, tareas, documentos o recursos."
          />
        </View>
      ) : hits.length === 0 ? (
        <EmptyCard
          icon="search-outline"
          title="Sin resultados"
          description={`Nada coincide con «${q.trim()}».`}
        />
      ) : (
        <View className="gap-2">
          <Text className="text-[11.5px] text-muted">
            {hits.length} {hits.length === 1 ? "resultado" : "resultados"}
          </Text>
          {hits.slice(0, 20).map((h) => (
            <Pressable
              key={h.id}
              onPress={h.onPress}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5 active:opacity-80"
            >
              <Bubble icon={h.icon} color={h.color} size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[10.5px] font-semibold text-muted">{h.group}</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {h.title}
                </Text>
                <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                  {h.sub}
                </Text>
              </View>
              <Ionicons name="chevron-forward" size={16} color={muted} />
            </Pressable>
          ))}
        </View>
      )}
    </Hoja>
  );
}

function NovedadesHoja(): JSX.Element {
  const router = useRouter();
  const { data, closeOverlay, openOverlay, markPortalSeen } = usePortal();
  const { toast } = useToast();

  const review = (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict);
  const asks = (data?.tasks ?? []).filter((t) => t.status === "pending");
  const posts = (data?.posts ?? []).slice(0, 5);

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
      {review.length === 0 && asks.length === 0 && posts.length === 0 ? (
        <EmptyCard
          icon="notifications-off-outline"
          title="Estás al día"
          description="Te avisaremos aquí de cada avance, petición o publicación para revisar."
        />
      ) : (
        <View className="gap-2.5">
          {review.map((c) => (
            <Pressable
              key={c.id}
              onPress={() => openOverlay({ type: "pieza", id: c.id })}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon="sparkles-outline" color="#00b8d4" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold text-accent">Por aprobar</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {c.title}
                </Text>
              </View>
              <Tone label="Revisar" tone="accent" />
            </Pressable>
          ))}

          {asks.map((t) => (
            <Pressable
              key={t.id}
              onPress={() => openOverlay({ type: "enviar", taskId: t.id })}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon="file-tray-outline" color="#ff9800" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold text-warning">Te pedimos</Text>
                <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                  {t.title}
                </Text>
              </View>
              <Tone label="Entregar" tone="warning" />
            </Pressable>
          ))}

          {posts.map((p) => {
            const meta = POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
            return (
              <Pressable
                key={p.id}
                onPress={() => {
                  closeOverlay();
                  router.push("/(tabs)/cronologia");
                }}
                className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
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
              </Pressable>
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
  } = usePortal();
  const { toast } = useToast();

  const unseenSubs = (data?.submissions ?? []).filter((s) => !s.seen_at);
  const submittedTasks = (data?.tasks ?? []).filter((t) => t.status === "submitted");
  const changedContent = (data?.content ?? []).filter(
    (c) => c.client_verdict === "changes" || c.client_verdict === "rejected",
  );
  const reqMeetings = (data?.meetings ?? []).filter((m) => m.status === "requested");
  const total = unseenSubs.length + submittedTasks.length + changedContent.length + reqMeetings.length;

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
      {total === 0 ? (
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
                  {s.author || "El cliente"} envió {s.kind === "link" ? "un enlace" : "un mensaje"}
                </Text>
                <Text className="mt-0.5 text-[12.5px] text-muted">
                  {s.body || s.url || s.file_name}
                </Text>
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
            <Pressable
              key={c.id}
              onPress={() => openOverlay({ type: "pieza", id: c.id })}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon="create-outline" color="#ff9800" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">{c.title}</Text>
                <Text className="mt-0.5 text-[12px] text-muted">
                  {c.client_note || VERDICT_META[c.client_verdict || "changes"]?.label}
                </Text>
              </View>
              <Tone label="Abrir" tone="warning" />
            </Pressable>
          ))}

          {reqMeetings.map((m) => (
            <Pressable
              key={m.id}
              onPress={() => openOverlay({ type: "confirmar-reunion", id: m.id })}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon="calendar-outline" color="#387aff" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">Pide reunión</Text>
                <Text className="mt-0.5 text-[12px] text-muted">{m.topic}</Text>
              </View>
              <Tone label="Confirmar" tone="blue" />
            </Pressable>
          ))}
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
  const { data, studio, closeOverlay, addComment } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);

  const comments = useMemo(
    () => (data?.comments ?? []).filter((c) => c.target === target && c.target_id === id),
    [data?.comments, target, id],
  );

  async function send(): Promise<void> {
    if (!text.trim()) return;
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
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Conversación"
      title={title}
      subtitle={`${comments.length} ${comments.length === 1 ? "mensaje" : "mensajes"}`}
      footer={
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
      }
    >
      {comments.length === 0 ? (
        <EmptyCard
          icon="chatbubbles-outline"
          title="Empieza la conversación"
          description="Lo que escribas aquí le llegará al equipo enseguida."
        />
      ) : (
        <View className="gap-2.5">
          {comments.map((c) => {
            const mine = studio ? Boolean(c.from_studio) : !c.from_studio;
            return (
              <View
                key={c.id}
                style={
                  mine
                    ? {
                        backgroundColor: hexWithAlpha(accent, 0.14),
                        borderColor: hexWithAlpha(accent, 0.3),
                      }
                    : undefined
                }
                className={`max-w-[88%] rounded-[20px] border px-3.5 py-2.5 ${
                  mine
                    ? "self-end rounded-br-md"
                    : "self-start rounded-bl-md border-border bg-surface-secondary"
                }`}
              >
                <View className="flex-row items-center justify-between gap-3">
                  <Text className="text-[11.5px] font-semibold text-foreground">
                    {mine ? "Tú" : c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                  </Text>
                  <Text className="text-[10.5px] text-muted">{formatAgo(c.created_at)}</Text>
                </View>
                <Text className="mt-1 text-[13.5px] leading-5 text-foreground">{c.body}</Text>
              </View>
            );
          })}
        </View>
      )}
    </Hoja>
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

  function toggleTag(t: string): void {
    setTags((prev) => (prev.includes(t) ? prev.filter((x) => x !== t) : [...prev, t]));
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Tu opinión cuenta"
      title="¿Cómo te fue este mes?"
      subtitle="Ayúdanos a mejorar el ritmo y los resultados."
      footer={
        <>
          <PillButton label="Ahora no" variant="secondary" onPress={closeOverlay} />
          <PillButton
            label={busy ? "Enviando…" : "Enviar valoración"}
            icon="checkmark"
            disabled={busy}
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
              <Ionicons
                name={n <= score ? "star" : "star-outline"}
                size={36}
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
  const { data, studio, closeOverlay, openOverlay, openResourceUrl } = usePortal();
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
          {!studio ? (
            <PillButton
              label="Consultar"
              icon="chatbubble-outline"
              variant="secondary"
              onPress={() => openOverlay({ type: "enviar", taskId: null })}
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
      <View className="flex-row flex-wrap items-center gap-2">
        <Tone label={stMeta.label} tone={stMeta.tone} />
        {doc.due_date && pending > 0 ? (
          <Tone
            label={due.text}
            tone={due.tone === "late" ? "danger" : due.tone === "soon" ? "warning" : "default"}
          />
        ) : null}
      </View>

      {doc.type === "invoice" && total > 0 ? (
        <View className="gap-2 rounded-2xl bg-surface-secondary p-3.5">
          <View className="flex-row items-center justify-between">
            <Text className="text-[12px] font-semibold text-foreground">Progreso de pago</Text>
            <Text className="text-[12px] font-bold text-success">{paidPct}%</Text>
          </View>
          <View className="h-2.5 overflow-hidden rounded-full bg-default">
            <View
              style={{ width: `${paidPct}%` }}
              className={`h-full rounded-full ${paidPct >= 100 ? "bg-success" : "bg-accent"}`}
            />
          </View>
        </View>
      ) : null}

      <KpiGrid
        items={[
          { label: "Total", value: formatMoney(total, doc.currency || "USD") },
          {
            label: "Pagado",
            value: formatMoney(paid, doc.currency || "USD"),
            tone: paid > 0 ? "success" : "default",
          },
          {
            label: "Pendiente",
            value: formatMoney(pending, doc.currency || "USD"),
            tone: pending > 0 ? "warning" : "success",
          },
          {
            label: "Vencimiento",
            value: doc.due_date ? formatShortDate(doc.due_date) : "Sin fecha",
          },
        ]}
      />
    </Hoja>
  );
}

const METRIC_CHANNELS = [
  { id: "total", label: "Total", color: "#00b8d4" },
  { id: "instagram", label: "Instagram", color: "#e1306c" },
  { id: "tiktok", label: "TikTok", color: "#25c2d9" },
  { id: "facebook", label: "Facebook", color: "#1877f2" },
  { id: "web", label: "Web", color: "#387aff" },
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
          <PillButton label="Cancelar" variant="secondary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar cifras"}
            icon="checkmark"
            disabled={busy}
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
      <View className="flex-row items-center justify-between rounded-2xl border border-border bg-surface-secondary px-2 py-2">
        <ScalePressable
          onPress={() => pickPeriod(shiftMonthYm(month, -1), channel)}
          className="h-9 w-9 items-center justify-center rounded-full bg-surface"
        >
          <Ionicons name="chevron-back" size={16} color={fg} />
        </ScalePressable>
        <View className="items-center">
          <Text className="text-[14px] font-bold capitalize text-foreground">
            {formatMonthFull(month)}
          </Text>
          <Text className="text-[11px] text-muted">{month}</Text>
        </View>
        <ScalePressable
          onPress={() => pickPeriod(shiftMonthYm(month, 1), channel)}
          className="h-9 w-9 items-center justify-center rounded-full bg-surface"
        >
          <Ionicons name="chevron-forward" size={16} color={fg} />
        </ScalePressable>
      </View>

      <ChipGroup
        label="Canal"
        options={METRIC_CHANNELS}
        value={channel}
        onChange={(v) => pickPeriod(month, String(v))}
      />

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
    </Hoja>
  );
}

function PersonalizarInicioHoja(): JSX.Element {
  const {
    studio,
    homeWidgets,
    homeShortcuts,
    setHomeWidgets,
    setHomeShortcuts,
    resetHomeConfig,
    closeOverlay,
  } = usePortal();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const accent = useThemeColor("accent");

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
      <View className="gap-2">
        <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
          Accesos directos ({homeShortcuts.length})
        </Text>
        <Text className="text-[12px] text-muted">
          Toca para activar o desactivar atajos y usa las flechas para elegir su orden.
        </Text>
        <View className="flex-row flex-wrap gap-1.5 pt-1">
          {SHORTCUT_CATALOG.map((s) => (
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
                <Ionicons name={s.icon} size={15} color={s.color} />
                <Text className="flex-1 text-[12.5px] font-semibold text-foreground">{s.label}</Text>
                <ScalePressable
                  disabled={idx === 0}
                  onPress={() => moveShortcut(idx, -1)}
                  className={`h-7 w-7 items-center justify-center rounded-full bg-surface ${
                    idx === 0 ? "opacity-30" : ""
                  }`}
                >
                  <Ionicons name="arrow-up" size={13} color={fg} />
                </ScalePressable>
                <ScalePressable
                  disabled={idx === activeShortcutDefs.length - 1}
                  onPress={() => moveShortcut(idx, 1)}
                  className={`h-7 w-7 items-center justify-center rounded-full bg-surface ${
                    idx === activeShortcutDefs.length - 1 ? "opacity-30" : ""
                  }`}
                >
                  <Ionicons name="arrow-down" size={13} color={fg} />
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
                <Ionicons name="arrow-up" size={14} color={fg} />
              </ScalePressable>
              <ScalePressable
                disabled={idx === activeDefs.length - 1}
                onPress={() => moveWidget(idx, 1)}
                scaleTo={0.95}
                className={`h-8 w-8 items-center justify-center rounded-full bg-surface ${
                  idx === activeDefs.length - 1 ? "opacity-30" : ""
                }`}
              >
                <Ionicons name="arrow-down" size={14} color={fg} />
              </ScalePressable>
              <ScalePressable
                onPress={() => removeWidget(w.id)}
                scaleTo={0.95}
                className="h-8 w-8 items-center justify-center rounded-full bg-danger/15"
              >
                <Ionicons name="close" size={15} color="#ff3b30" />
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
              <Ionicons name="add-circle" size={22} color={accent} />
            </ScalePressable>
          ))}
        </View>
      ) : null}
    </Hoja>
  );
}

export function PortalOverlays(): JSX.Element | null {
  const router = useRouter();
  const { theme } = useUniwind();
  const {
    overlay,
    closeOverlay,
    openOverlay,
    data,
    mode,
    portals,
    activeEntry,
    studio,
    userName,
    userEmail,
    enterDemo,
    selectPortal,
    setThemePref,
    signOut,
  } = usePortal();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");

  if (!overlay) return null;

  if (overlay.type === "pieza") return <PiezaHoja id={overlay.id} />;
  if (overlay.type === "enviar") return <EnviarHoja initialTaskId={overlay.taskId} />;
  if (overlay.type === "buscar") return <BuscarHoja />;
  if (overlay.type === "novedades") return <NovedadesHoja />;
  if (overlay.type === "revisar") return <RevisarHoja />;
  if (overlay.type === "hilo") {
    return <HiloHoja target={overlay.target} id={overlay.id} title={overlay.title} />;
  }
  if (overlay.type === "crear") {
    return (
      <CreateEntityHoja
        key={`${overlay.kind}-${overlay.post?.id || overlay.work?.id || overlay.lead?.id || overlay.meeting?.id || overlay.content?.id || overlay.task?.id || overlay.resource?.id || overlay.date || "new"}`}
        kind={overlay.kind}
        post={overlay.post}
        work={overlay.work}
        lead={overlay.lead}
        meeting={overlay.meeting}
        content={overlay.content}
        task={overlay.task}
        resource={overlay.resource}
        date={overlay.date}
      />
    );
  }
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
                  <Ionicons name="checkmark-circle" size={20} color={accent} />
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
        icon: "cube-outline" as IoniconName,
        color: "#387aff",
        title: "Tu proyecto",
        sub: "Etapas, horas invertidas y avances",
        onPress: () => openOverlay({ type: "proyecto" }),
      },
      {
        icon: "calendar-outline" as IoniconName,
        color: "#34c759",
        title: "Reuniones",
        sub: "Próximas llamadas o pedir una nueva",
        onPress: () => openOverlay({ type: "reuniones" }),
      },
      {
        icon: "stats-chart-outline" as IoniconName,
        color: "#9c27b0",
        title: "Informe del mes",
        sub: "Resumen ejecutivo de resultados",
        onPress: () => openOverlay({ type: "informe" }),
      },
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
              <Ionicons name="chevron-forward" size={16} color={muted} />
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
      kind: "report" | "post" | "task" | "content" | "resource" | "lead" | "meeting" | "work";
      label: string;
      sub: string;
      icon: IoniconName;
      color: string;
    }[] = [
      { kind: "report", label: "Reporte del día", sub: "Varias líneas + bloqueos y notas", icon: "clipboard-outline", color: "#34c759" },
      { kind: "work", label: "Trabajo puntual", sub: "Tarea con categoría, tiempo y enlace", icon: "checkmark-done-outline", color: "#22c9a6" },
      { kind: "post", label: "Anuncio o avance", sub: "En cronología, con fecha y fijado", icon: "megaphone-outline", color: "#ff9800" },
      { kind: "content", label: "Publicación", sub: "Ficha completa en el calendario", icon: "calendar-outline", color: "#00b8d4" },
      { kind: "task", label: "Petición", sub: "Pedir archivo, enlace o aprobación", icon: "file-tray-outline", color: "#ff3b30" },
      { kind: "resource", label: "Recurso", sub: "Enlace, doc, vídeo o guía", icon: "folder-outline", color: "#387aff" },
      { kind: "lead", label: "Lead", sub: "Contacto, origen, etapa y valor", icon: "people-outline", color: "#9c27b0" },
      { kind: "meeting", label: "Reunión", sub: "Agendar fecha, hora y enlace", icon: "videocam-outline", color: "#387aff" },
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
          {options.map((o) => (
            <Pressable
              key={o.kind}
              onPress={() => openOverlay({ type: "crear", kind: o.kind })}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon={o.icon} color={o.color} size={38} />
              <View className="min-w-0 flex-1">
                <Text className="text-[14px] font-semibold text-foreground">{o.label}</Text>
                <Text className="text-[11.5px] text-muted">{o.sub}</Text>
              </View>
              <Ionicons name="chevron-forward" size={16} color={muted} />
            </Pressable>
          ))}
        </View>
      </Hoja>
    );
  }

  if (overlay.type === "proyecto") {
    const p = data?.projects[0];
    const progressPct = p?.tasks_total
      ? Math.min(100, Math.round(((p.tasks_done || 0) / p.tasks_total) * 100))
      : 0;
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
            <View className="gap-2 rounded-2xl bg-surface-secondary p-3.5">
              <View className="flex-row items-center justify-between">
                <Text className="text-[12px] font-semibold text-foreground">Avance general</Text>
                <Text className="text-[12.5px] font-bold text-accent">{progressPct}%</Text>
              </View>
              <View className="h-2.5 overflow-hidden rounded-full bg-default">
                <View
                  style={{ width: `${progressPct}%` }}
                  className="h-full rounded-full bg-accent"
                />
              </View>
              {p.start_date || p.due_date ? (
                <Text className="text-[11.5px] text-muted">
                  {[
                    p.start_date ? `Inicio ${formatShortDate(p.start_date)}` : null,
                    p.due_date ? `Entrega ${formatShortDate(p.due_date)}` : null,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </Text>
              ) : null}
            </View>

            <KpiGrid
              items={[
                { label: "Tareas hechas", value: `${p.tasks_done ?? 0}/${p.tasks_total ?? 0}`, tone: "accent" },
                { label: "Este mes", value: formatMinutes(p.minutes_month) || "—", tone: "success" },
                { label: "Total invertido", value: formatMinutes(p.minutes_total) || "—" },
                { label: "Entrega", value: formatShortDate(p.due_date) || "En curso" },
              ]}
            />

            {p.stages?.length ? (
              <View className="gap-2">
                <Text className="text-[12px] font-semibold text-foreground">Etapas</Text>
                {p.stages.map((s) => (
                  <View
                    key={s.name}
                    className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <Ionicons
                      name={s.done ? "checkmark-circle" : "ellipse-outline"}
                      size={18}
                      color={s.done ? "#34c759" : muted}
                    />
                    <Text className="flex-1 text-[13.5px] font-medium text-foreground">{s.name}</Text>
                    {s.done_at ? (
                      <Text className="text-[11px] text-muted">{formatShortDate(s.done_at)}</Text>
                    ) : null}
                  </View>
                ))}
              </View>
            ) : null}

            {p.upcoming?.length ? (
              <View className="gap-2">
                <Text className="text-[12px] font-semibold text-foreground">
                  Próximos entregables
                </Text>
                {p.upcoming.map((u, idx) => (
                  <View
                    key={`${u.title}-${idx}`}
                    className="flex-row items-center justify-between gap-2 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <View className="min-w-0 flex-1 flex-row items-center gap-2">
                      <Ionicons name="flag-outline" size={15} color={accent} />
                      <Text className="flex-1 text-[13px] font-medium text-foreground" numberOfLines={2}>
                        {u.title}
                      </Text>
                    </View>
                    {u.due ? (
                      <Text className="text-[11.5px] font-semibold text-muted">
                        {formatShortDate(u.due)}
                      </Text>
                    ) : null}
                  </View>
                ))}
              </View>
            ) : null}
          </>
        )}
      </Hoja>
    );
  }

  if (overlay.type === "informe") {
    const totals = [...(data?.metrics ?? [])]
      .filter((x) => x.channel === "total")
      .sort((a, b) => b.month.localeCompare(a.month));
    const m = totals[0];
    const prev = totals[1];
    const pctDelta = (a?: number | null, b?: number | null) =>
      b && b > 0 ? ((a || 0) - b) / b : null;
    const engRate = m && m.reach ? (((m.engagement || 0) / m.reach) * 100).toFixed(1) : null;
    const cpl = m && m.leads ? formatMoney((m.spend || 0) / m.leads) : null;

    return (
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow="Resumen ejecutivo"
        title={m ? `Informe · ${formatMonthFull(m.month)}` : "Informe del mes"}
        subtitle={
          m && prev
            ? `${data?.client.name} · comparado con ${formatMonthFull(prev.month)}`
            : data?.client.name
        }
        footer={
          <PillButton
            label="Ver gráficas en Marketing"
            icon="bar-chart-outline"
            onPress={() => {
              closeOverlay();
              router.push("/(tabs)/marketing");
            }}
          />
        }
      >
        {!m ? (
          <EmptyCard
            icon="stats-chart-outline"
            title="Aún sin informe cerrado"
            description="El estudio carga el informe al cierre de cada mes."
          />
        ) : (
          <>
            <KpiGrid
              items={[
                {
                  label: "Alcance",
                  value: formatCompact(m.reach),
                  delta: pctDelta(m.reach, prev?.reach),
                  tone: "accent",
                },
                {
                  label: "Interacciones",
                  value: formatCompact(m.engagement),
                  delta: pctDelta(m.engagement, prev?.engagement),
                  sub: engRate ? `Engagement ${engRate}%` : undefined,
                },
                {
                  label: "Seguidores",
                  value: formatCompact(m.followers),
                  delta: pctDelta(m.followers, prev?.followers),
                  sub: m.new_followers ? `+${m.new_followers} nuevos` : undefined,
                  tone: "success",
                },
                {
                  label: "Leads",
                  value: m.leads ?? 0,
                  delta: pctDelta(m.leads, prev?.leads),
                  sub: m.sales ? formatMoney(m.sales) : undefined,
                },
                { label: "Publicaciones", value: m.posts ?? 0 },
                {
                  label: "Coste por lead",
                  value: cpl || "—",
                  sub: m.spend ? `Inversión ${formatMoney(m.spend)}` : undefined,
                },
              ]}
            />
          </>
        )}
      </Hoja>
    );
  }

  return null;
}
