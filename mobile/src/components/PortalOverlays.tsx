import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, Text, View } from "react-native";
import { useUniwind } from "uniwind";

import {
  Bubble,
  EmptyCard,
  FieldBox,
  Hoja,
  KpiGrid,
  PillButton,
  PortalLogo,
  ScalePressable,
  Segment,
  TagPill,
  Tone,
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
  foldText,
  formatAgo,
  formatCompact,
  formatDateTime,
  formatMinutes,
  formatMoney,
  formatMonthFull,
  formatShortDate,
  todayIso,
} from "@/lib/format";
import {
  CLIENT_WIDGET_CATALOG,
  SHORTCUT_CATALOG,
  STUDIO_WIDGET_CATALOG,
} from "@/lib/home-catalog";
import { usePortal } from "@/lib/portal-store";
import type { PortalLead } from "@/lib/types";

function PiezaHoja({ id }: { id: string }): JSX.Element | null {
  const { data, studio, closeOverlay, verdictContent, addComment, openResourceUrl } = usePortal();
  const { toast } = useToast();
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

  const st = CONTENT_STATUS_META[item.status] ?? { label: item.status, tone: "default" as const };
  const verdict = item.client_verdict ? VERDICT_META[item.client_verdict] : null;
  const channels = item.channels?.length ? item.channels : item.channel ? [item.channel] : [];
  const canDecide = !studio && (item.status === "review" || !item.client_verdict || changing);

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
          <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
            Texto / Copy
          </Text>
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

      {item.link ? (
        <PillButton
          label="Abrir enlace de la pieza"
          icon="open-outline"
          variant="secondary"
          onPress={() => void openResourceUrl(item.link)}
        />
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
          comments.map((c) => (
            <View
              key={c.id}
              className={`rounded-2xl p-3 ${
                c.from_studio
                  ? "bg-surface-secondary"
                  : "border border-border bg-background"
              }`}
            >
              <View className="flex-row items-center justify-between gap-2">
                <Text className="text-[11.5px] font-semibold text-foreground">
                  {c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                </Text>
                <Text className="text-[10.5px] text-muted">{formatAgo(c.created_at)}</Text>
              </View>
              <Text className="mt-1 text-[13px] leading-5 text-muted">{c.body}</Text>
            </View>
          ))
        )}

        <View className="flex-row items-center gap-2 pt-1">
          <View className="flex-1">
            <FieldBox
              value={comment}
              onChangeText={setComment}
              placeholder="Escribe un comentario…"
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
      <FieldBox
        value={q}
        onChangeText={setQ}
        placeholder="Publicaciones, trabajo, recursos, documentos, leads…"
        autoFocus
      />

      {!q.trim() ? (
        <EmptyCard
          icon="search-outline"
          title="Busca en todo el proyecto"
          description="Escribe cualquier palabra para encontrar publicaciones, tareas, documentos o recursos."
        />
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
              onPress={() => openOverlay({ type: "reuniones" })}
              className="flex-row items-start gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon="calendar-outline" color="#387aff" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[12px] font-semibold text-foreground">Pide reunión</Text>
                <Text className="mt-0.5 text-[12px] text-muted">{m.topic}</Text>
              </View>
              <Tone label="Ver" tone="blue" />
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
  const { data, closeOverlay, addComment } = usePortal();
  const { toast } = useToast();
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
          {comments.map((c) => (
            <View
              key={c.id}
              className={`rounded-2xl p-3.5 ${
                c.from_studio ? "bg-surface-secondary" : "border border-border bg-background"
              }`}
            >
              <View className="flex-row items-center justify-between gap-2">
                <Text className="text-[12px] font-semibold text-foreground">
                  {c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                </Text>
                <Text className="text-[11px] text-muted">{formatAgo(c.created_at)}</Text>
              </View>
              <Text className="mt-1 text-[13.5px] leading-5 text-muted">{c.body}</Text>
            </View>
          ))}
        </View>
      )}
    </Hoja>
  );
}

function CreateFormHoja({
  kind,
  lead,
  date,
}: {
  kind: "post" | "work" | "report" | "content" | "task" | "resource" | "lead" | "meeting";
  lead?: PortalLead | null;
  date?: string;
}): JSX.Element {
  const {
    closeOverlay,
    createPost,
    createWork,
    createContent,
    createTask,
    createResource,
    saveLead,
    removeLead,
    createMeeting,
  } = usePortal();
  const { toast } = useToast();

  const [title, setTitle] = useState(lead?.name || "");
  const [body, setBody] = useState(lead?.notes || "");
  const [extra1, setExtra1] = useState(lead?.contact || date || todayIso());
  const [extra2, setExtra2] = useState(lead?.value ? String(lead.value) : "");
  const [choice, setChoice] = useState<string>(
    kind === "post"
      ? "announcement"
      : kind === "content"
        ? "instagram"
        : kind === "task"
          ? "normal"
          : kind === "resource"
            ? "link"
            : kind === "lead"
              ? lead?.stage || "nuevo"
              : kind === "meeting"
                ? "video"
                : "done",
  );
  const [busy, setBusy] = useState(false);

  const titles: Record<string, string> = {
    post: "Publicar anuncio o avance",
    work: "Añadir trabajo de hoy",
    report: "Añadir tarea al reporte",
    content: "Nueva publicación",
    task: "Nueva petición al cliente",
    resource: "Añadir recurso",
    lead: lead ? "Editar lead" : "Nuevo lead",
    meeting: "Solicitar / agendar reunión",
  };

  async function save(): Promise<void> {
    if (!title.trim()) {
      toast.show({ label: "Completa el campo principal primero.", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      if (kind === "post") {
        await createPost({ title, body, kind: choice });
      } else if (kind === "work" || kind === "report") {
        await createWork({
          title,
          category: body || "Estudio",
          minutes: Number(extra2) || 30,
          status: choice,
        });
      } else if (kind === "content") {
        await createContent({
          title,
          date: extra1 || todayIso(),
          channel: choice,
          caption: body,
        });
      } else if (kind === "task") {
        await createTask({
          title,
          description: body,
          due_date: extra1,
          priority: choice,
        });
      } else if (kind === "resource") {
        await createResource({
          title,
          kind: choice,
          category: extra2 || "General",
          url: extra1,
          description: body,
        });
      } else if (kind === "lead") {
        await saveLead({
          id: lead?.id,
          name: title,
          contact: extra1,
          value: Number(extra2) || undefined,
          stage: choice,
          notes: body,
        });
      } else if (kind === "meeting") {
        await createMeeting({ topic: title, mode: choice, notes: body });
      }
      toast.show({ label: "Guardado correctamente", variant: "success" });
      closeOverlay();
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo guardar",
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
      title={titles[kind]}
      footer={
        <>
          {kind === "lead" && lead?.id ? (
            <PillButton
              label="Borrar"
              variant="danger-soft"
              disabled={busy}
              onPress={async () => {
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
              }}
            />
          ) : null}
          <PillButton label="Cancelar" variant="secondary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar"}
            disabled={busy}
            onPress={() => void save()}
          />
        </>
      }
    >
      <FieldBox
        label={kind === "lead" ? "Nombre del contacto" : kind === "meeting" ? "Tema" : "Título"}
        value={title}
        onChangeText={setTitle}
        placeholder={
          kind === "lead"
            ? "Ej. María Gómez"
            : kind === "meeting"
              ? "Ej. Revisión de campaña"
              : "Escribe un título claro…"
        }
      />

      {kind === "post" ? (
        <Segment
          items={[
            { id: "announcement", label: "Aviso" },
            { id: "delivery", label: "Entrega" },
            { id: "milestone", label: "Hito" },
          ]}
          value={choice}
          onChange={setChoice}
        />
      ) : null}

      {kind === "work" || kind === "report" ? (
        <>
          <Segment
            items={[
              { id: "done", label: "Hecha" },
              { id: "doing", label: "En curso" },
              { id: "planned", label: "Plan" },
            ]}
            value={choice}
            onChange={setChoice}
          />
          <FieldBox
            label="Minutos invertidos"
            value={extra2}
            onChangeText={setExtra2}
            placeholder="45"
            keyboardType="numeric"
          />
        </>
      ) : null}

      {kind === "content" ? (
        <>
          <Segment
            items={[
              { id: "instagram", label: "Instagram" },
              { id: "tiktok", label: "TikTok" },
              { id: "facebook", label: "Facebook" },
            ]}
            value={choice}
            onChange={setChoice}
          />
          <FieldBox
            label="Fecha (AAAA-MM-DD)"
            value={extra1}
            onChangeText={setExtra1}
            placeholder="2026-11-30"
          />
        </>
      ) : null}

      {kind === "task" ? (
        <>
          <Segment
            items={[
              { id: "normal", label: "Normal" },
              { id: "high", label: "Urgente" },
            ]}
            value={choice}
            onChange={setChoice}
          />
          <FieldBox
            label="Fecha límite (AAAA-MM-DD)"
            value={extra1}
            onChangeText={setExtra1}
            placeholder="2026-12-05"
          />
        </>
      ) : null}

      {kind === "resource" ? (
        <>
          <Segment
            items={[
              { id: "link", label: "Enlace" },
              { id: "doc", label: "Doc" },
              { id: "video", label: "Vídeo" },
              { id: "image", label: "Fotos" },
            ]}
            value={choice}
            onChange={setChoice}
          />
          <FieldBox
            label="URL del recurso"
            value={extra1}
            onChangeText={setExtra1}
            placeholder="https://…"
            autoCapitalize="none"
          />
          <FieldBox
            label="Categoría"
            value={extra2}
            onChangeText={setExtra2}
            placeholder="Diseño, Marca, Guías…"
          />
        </>
      ) : null}

      {kind === "lead" ? (
        <>
          <View className="flex-row flex-wrap gap-1.5">
            {Object.entries(LEAD_STAGE_META).map(([k, meta]) => (
              <TagPill key={k} label={meta.label} active={choice === k} onPress={() => setChoice(k)} />
            ))}
          </View>
          <FieldBox
            label="Teléfono o correo"
            value={extra1}
            onChangeText={setExtra1}
            placeholder="+58 412…"
          />
          <FieldBox
            label="Valor estimado (USD)"
            value={extra2}
            onChangeText={setExtra2}
            placeholder="150"
            keyboardType="numeric"
          />
        </>
      ) : null}

      {kind === "meeting" ? (
        <Segment
          items={[
            { id: "video", label: "Videollamada" },
            { id: "in_person", label: "Presencial" },
            { id: "call", label: "Llamada" },
          ]}
          value={choice}
          onChange={setChoice}
        />
      ) : null}

      <FieldBox
        label={
          kind === "work" || kind === "report"
            ? "Categoría"
            : kind === "content"
              ? "Texto / Copy"
              : "Detalles / Notas"
        }
        value={body}
        onChangeText={setBody}
        placeholder="Añade contexto o detalles…"
        multiline={kind !== "work" && kind !== "report"}
      />
    </Hoja>
  );
}

function ValorarHoja({ preset = 5 }: { preset?: number }): JSX.Element {
  const { closeOverlay, saveRating } = usePortal();
  const { toast } = useToast();
  const [score, setScore] = useState(preset);
  const [comment, setComment] = useState("");
  const [busy, setBusy] = useState(false);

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
            disabled={busy}
            onPress={async () => {
              setBusy(true);
              try {
                await saveRating({ score, comment });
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
      <View className="flex-row items-center justify-center gap-3 py-2">
        {[1, 2, 3, 4, 5].map((n) => (
          <Pressable key={n} onPress={() => setScore(n)} className="p-1 active:scale-90">
            <Ionicons
              name={n <= score ? "star" : "star-outline"}
              size={34}
              color={n <= score ? "#ffca28" : "#8e8e93"}
            />
          </Pressable>
        ))}
      </View>
      <FieldBox
        label="Comentario (opcional)"
        value={comment}
        onChangeText={setComment}
        placeholder="¿Qué te gustó más o qué podemos mejorar?"
        multiline
      />
    </Hoja>
  );
}

function DocumentoHoja({ id }: { id: string }): JSX.Element | null {
  const { data, closeOverlay, openResourceUrl } = usePortal();
  const doc = (data?.documents ?? []).find((d) => d.id === id);
  if (!doc) return null;

  const typeMeta = DOC_TYPE_META[doc.type] || DOC_TYPE_META.invoice;
  const stMeta =
    doc.type === "receipt"
      ? { label: "Recibido", tone: "success" as const }
      : DOC_STATUS_META[doc.status || "open"] || DOC_STATUS_META.open;
  const pending = Math.max(0, (doc.total || 0) - (doc.paid || 0));

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={`${typeMeta.label} ${doc.number || ""}`.trim()}
      title={doc.title || `${typeMeta.label} ${doc.number || ""}`}
      subtitle={doc.issue_date ? `Emitido el ${formatShortDate(doc.issue_date)}` : undefined}
      footer={
        doc.url ? (
          <PillButton
            label="Abrir documento"
            icon="open-outline"
            onPress={() => void openResourceUrl(doc.url)}
          />
        ) : (
          <PillButton label="Cerrar" variant="secondary" onPress={closeOverlay} />
        )
      }
    >
      <Tone label={stMeta.label} tone={stMeta.tone} />
      <KpiGrid
        items={[
          { label: "Total", value: formatMoney(doc.total, doc.currency || "USD") },
          {
            label: "Pagado",
            value: formatMoney(doc.paid, doc.currency || "USD"),
            tone: (doc.paid || 0) > 0 ? "success" : "default",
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

function MetricasHoja(): JSX.Element {
  const { data, closeOverlay, upsertMetrics } = usePortal();
  const { toast } = useToast();
  const latest = (data?.metrics ?? []).find((m) => m.channel === "total");

  const [month, setMonth] = useState(latest?.month.slice(0, 7) || todayIso().slice(0, 7));
  const [reach, setReach] = useState(String(latest?.reach ?? ""));
  const [engagement, setEngagement] = useState(String(latest?.engagement ?? ""));
  const [followers, setFollowers] = useState(String(latest?.followers ?? ""));
  const [leads, setLeads] = useState(String(latest?.leads ?? ""));
  const [sales, setSales] = useState(String(latest?.sales ?? ""));
  const [spend, setSpend] = useState(String(latest?.spend ?? ""));
  const [busy, setBusy] = useState(false);

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Rendimiento mensual"
      title="Subir cifras del mes"
      subtitle="Se reflejan al instante en las gráficas y KPIs."
      footer={
        <>
          <PillButton label="Cancelar" variant="secondary" disabled={busy} onPress={closeOverlay} />
          <PillButton
            label={busy ? "Guardando…" : "Guardar cifras"}
            disabled={busy}
            onPress={async () => {
              setBusy(true);
              try {
                await upsertMetrics({
                  month,
                  reach: Number(reach) || 0,
                  impressions: Math.round((Number(reach) || 0) * 2.1),
                  engagement: Number(engagement) || 0,
                  followers: Number(followers) || 0,
                  leads: Number(leads) || 0,
                  sales: Number(sales) || 0,
                  spend: Number(spend) || 0,
                });
                toast.show({ label: "Cifras del mes guardadas", variant: "success" });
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
      <FieldBox label="Mes (AAAA-MM)" value={month} onChangeText={setMonth} placeholder="2026-11" />
      <View className="flex-row gap-2.5">
        <View className="flex-1">
          <FieldBox label="Alcance" value={reach} onChangeText={setReach} keyboardType="numeric" />
        </View>
        <View className="flex-1">
          <FieldBox
            label="Interacciones"
            value={engagement}
            onChangeText={setEngagement}
            keyboardType="numeric"
          />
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
          <FieldBox label="Leads" value={leads} onChangeText={setLeads} keyboardType="numeric" />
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

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow="Inicio a medida"
      title="Personalizar Inicio"
      subtitle="Activa, oculta o reordena los widgets y gestiona tus accesos directos."
      footer={
        <>
          <PillButton
            label="Restaurar"
            icon="refresh-outline"
            variant="secondary"
            onPress={async () => {
              await resetHomeConfig();
              toast.show({ label: "Inicio restaurado", variant: "success" });
            }}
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
          Toca para añadir o quitar atajos rápidos en Inicio (Reuniones, Recursos, Informe, Proyecto…).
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
                scaleTo={0.86}
                className={`h-8 w-8 items-center justify-center rounded-full bg-surface ${
                  idx === 0 ? "opacity-30" : ""
                }`}
              >
                <Ionicons name="arrow-up" size={14} color={fg} />
              </ScalePressable>
              <ScalePressable
                disabled={idx === activeDefs.length - 1}
                onPress={() => moveWidget(idx, 1)}
                scaleTo={0.86}
                className={`h-8 w-8 items-center justify-center rounded-full bg-surface ${
                  idx === activeDefs.length - 1 ? "opacity-30" : ""
                }`}
              >
                <Ionicons name="arrow-down" size={14} color={fg} />
              </ScalePressable>
              <ScalePressable
                onPress={() => removeWidget(w.id)}
                scaleTo={0.86}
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
    portals,
    activeEntry,
    studio,
    userName,
    userEmail,
    selectPortal,
    setThemePref,
    signOut,
    openResourceUrl,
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
      <CreateFormHoja
        key={`${overlay.kind}-${overlay.lead?.id || overlay.date || "new"}`}
        kind={overlay.kind}
        lead={overlay.lead}
        date={overlay.date}
      />
    );
  }
  if (overlay.type === "valorar") return <ValorarHoja preset={overlay.preset} />;
  if (overlay.type === "documento") return <DocumentoHoja id={overlay.id} />;
  if (overlay.type === "personalizar-inicio") return <PersonalizarInicioHoja />;
  if (overlay.type === "metricas") return <MetricasHoja />;

  if (overlay.type === "portales" || overlay.type === "todos") {
    return (
      <Hoja
        open
        onClose={closeOverlay}
        title={overlay.type === "todos" ? "Hoy en todos tus clientes" : "Cambiar de proyecto"}
        subtitle={`${portals.length} portales activos`}
      >
        <View className="gap-2">
          {portals.map((entry) => {
            const active = entry.client.id === activeEntry?.client.id;
            return (
              <Pressable
                key={entry.client.id}
                onPress={() => void selectPortal(entry.client.id)}
                className={`flex-row items-center gap-3 rounded-2xl border p-3 active:opacity-80 ${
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
                  <Ionicons name="chevron-forward" size={16} color={muted} />
                )}
              </Pressable>
            );
          })}
        </View>
      </Hoja>
    );
  }

  if (overlay.type === "cuenta") {
    const isDark = theme === "dark";
    return (
      <Hoja
        open
        onClose={closeOverlay}
        title={userName}
        subtitle={userEmail || (studio ? "Cuenta de estudio" : "Portal del cliente")}
      >
        <View className="gap-2">
          {[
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
          ].map((row) => (
            <Pressable
              key={row.title}
              onPress={row.onPress}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <Bubble icon={row.icon} color={row.color} size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[14px] font-semibold text-foreground">{row.title}</Text>
                <Text className="text-[11.5px] text-muted">{row.sub}</Text>
              </View>
              <Ionicons name="chevron-forward" size={16} color={muted} />
            </Pressable>
          ))}

          <PillButton
            label="Cerrar sesión"
            icon="log-out-outline"
            variant="danger-soft"
            size="lg"
            className="mt-2"
            onPress={() => void signOut()}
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
      { kind: "report", label: "Reporte / Trabajo", sub: "Añadir tarea de hoy", icon: "checkmark-done-outline", color: "#34c759" },
      { kind: "post", label: "Anuncio o avance", sub: "En la cronología con aviso", icon: "megaphone-outline", color: "#ff9800" },
      { kind: "content", label: "Publicación", sub: "Añadir al calendario", icon: "calendar-outline", color: "#00b8d4" },
      { kind: "task", label: "Petición", sub: "Pedir algo al cliente", icon: "file-tray-outline", color: "#ff3b30" },
      { kind: "resource", label: "Recurso", sub: "Enlace, doc o guía", icon: "folder-outline", color: "#387aff" },
      { kind: "lead", label: "Lead", sub: "Registrar interesado", icon: "people-outline", color: "#9c27b0" },
      { kind: "meeting", label: "Reunión", sub: "Agendar llamada", icon: "videocam-outline", color: "#387aff" },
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
                    <Text className="text-[13.5px] font-medium text-foreground">{s.name}</Text>
                  </View>
                ))}
              </View>
            ) : null}
          </>
        )}
      </Hoja>
    );
  }

  if (overlay.type === "reuniones") {
    const meetings = data?.meetings ?? [];
    return (
      <Hoja
        open
        onClose={closeOverlay}
        title="Reuniones"
        subtitle="Próximas sesiones y solicitudes"
        footer={
          <PillButton
            label="Pedir reunión"
            icon="add"
            onPress={() => openOverlay({ type: "crear", kind: "meeting" })}
          />
        }
      >
        {meetings.length === 0 ? (
          <EmptyCard
            icon="calendar-outline"
            title="Sin reuniones programadas"
            description="Pulsa Pedir reunión para proponer un tema y horario."
          />
        ) : (
          <View className="gap-2.5">
            {meetings.map((m) => (
              <View key={m.id} className="gap-2 rounded-2xl bg-surface-secondary p-3.5">
                <View className="flex-row items-start justify-between gap-2">
                  <View className="min-w-0 flex-1">
                    <Text className="text-[14px] font-semibold text-foreground">{m.topic}</Text>
                    <Text className="mt-0.5 text-[12px] text-muted">
                      {m.starts_at ? formatDateTime(m.starts_at) : "Horario por confirmar"}
                    </Text>
                  </View>
                  <Tone
                    label={
                      m.status === "confirmed"
                        ? "Confirmada"
                        : m.status === "requested"
                          ? "Solicitada"
                          : "Hecha"
                    }
                    tone={
                      m.status === "confirmed"
                        ? "success"
                        : m.status === "requested"
                          ? "warning"
                          : "default"
                    }
                  />
                </View>
                {m.notes ? <Text className="text-[12.5px] text-muted">{m.notes}</Text> : null}
                {m.link ? (
                  <PillButton
                    label="Unirse a la reunión"
                    icon="videocam-outline"
                    size="sm"
                    variant="secondary"
                    onPress={() => void openResourceUrl(m.link)}
                  />
                ) : null}
              </View>
            ))}
          </View>
        )}
      </Hoja>
    );
  }

  if (overlay.type === "informe") {
    const m = data?.metrics[0];
    return (
      <Hoja
        open
        onClose={closeOverlay}
        eyebrow="Resumen ejecutivo"
        title={m ? `Informe · ${formatMonthFull(m.month)}` : "Informe del mes"}
        subtitle={data?.client.name}
      >
        {!m ? (
          <EmptyCard
            icon="stats-chart-outline"
            title="Aún sin informe cerrado"
            description="El estudio carga el informe al cierre de cada mes."
          />
        ) : (
          <KpiGrid
            items={[
              { label: "Alcance", value: formatCompact(m.reach), tone: "accent" },
              { label: "Interacciones", value: formatCompact(m.engagement) },
              { label: "Seguidores", value: formatCompact(m.followers), sub: m.new_followers ? `+${m.new_followers} nuevos` : undefined, tone: "success" },
              { label: "Leads", value: m.leads ?? 0, sub: m.sales ? formatMoney(m.sales) : undefined },
              { label: "Publicaciones", value: m.posts ?? 0 },
              { label: "Clics", value: formatCompact(m.clicks) },
            ]}
          />
        )}
      </Hoja>
    );
  }

  return null;
}
