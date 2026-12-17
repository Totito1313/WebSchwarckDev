import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX, ReactNode } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  Bubble,
  EmptyCard,
  KpiGrid,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalLogo,
  PortalIcon,
  PortalSkeleton,
  ProgressRing,
  ScalePressable,
  Tone,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import {
  CHANNEL_META,
  CONTENT_STATUS_META,
  DOC_STATUS_META,
  DOC_TYPE_META,
  POST_KIND_META,
  dueInfo,
  formatAgo,
  formatCompact,
  formatDateTime,
  formatLongToday,
  formatMinutes,
  formatMoney,
  formatMonthFull,
  formatMonthShort,
  formatShortDate,
  greeting,
  todayIso,
} from "@/lib/format";
import { NegocioHomeWidget } from "@/components/negocio/NegocioHomeWidget";
import { SHORTCUT_CATALOG } from "@/lib/home-catalog";
import { useOpciones } from "@/lib/opciones";
import { activeRatingMonth } from "@/lib/portal-perms";
import type { PortalPermKey } from "@/lib/portal-perms";
import { usePortal } from "@/lib/portal-store";

/** Un icono por tipo de novedad, para distinguirlas de un vistazo (no solo por el color). */
const POST_KIND_ICON: Record<string, IoniconName> = {
  announcement: "megaphone-outline",
  update: "rocket-outline",
  delivery: "folder-open-outline",
  milestone: "flag-outline",
  report: "stats-chart-outline",
};
const postIcon = (kind?: string | null): IoniconName => POST_KIND_ICON[kind || ""] || "megaphone-outline";

export default function InicioScreen(): JSX.Element {
  const router = useRouter();
  const { topPadding, scrollRef } = useHideOnScroll("index");
  const {
    data,
    loadingData,
    refreshing,
    offline,
    refresh,
    studio,
    portals,
    userId,
    userName,
    unreadCount,
    homeWidgets,
    homeShortcuts,
    can,
    openOverlay,
    openResourceUrl,
    cycleWorkStatus,
    pendingOutbox,
  } = usePortal();
  const { nexus } = useOpciones();

  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const today = todayIso();
  const workToday = (data?.work ?? []).filter((w) => w.day === today);
  const doneToday = workToday.filter((w) => w.status === "done");
  const doingToday = workToday.filter((w) => w.status === "doing");
  const minsToday = doneToday.reduce((s, w) => s + (w.minutes || 0), 0);
  const pctToday = workToday.length ? Math.round((doneToday.length / workToday.length) * 100) : 0;

  const pinned = (data?.posts ?? []).find((p) => p.pinned && p.kind === "announcement");
  const board = (data?.posts ?? [])
    .filter((p) => p.kind === "announcement" && !p.pinned)
    .slice(0, 3);
  const toReview = (data?.content ?? []).filter(
    (c) => c.status === "review" && !c.client_verdict,
  );
  const asks = (data?.tasks ?? []).filter((t) => t.status === "pending");
  const openDocs = (data?.documents ?? []).filter((d) =>
    ["open", "sent", "viewed", "partial", "overdue"].includes(d.status || ""),
  );
  const nextMeeting = (data?.meetings ?? []).find((m) => m.status === "confirmed");
  const requestedMeeting = (data?.meetings ?? []).find((m) => m.status === "requested");
  const activeMeeting = nextMeeting || requestedMeeting;
  const project = data?.projects[0];
  const stagesDone = (project?.stages ?? []).filter((s) => s.done).length;
  const upcoming = (data?.content ?? [])
    .filter((c) => (c.date || "") >= today && c.status !== "idea")
    .slice(0, 4);
  const latestPosts = (data?.posts ?? []).slice(0, 5);
  const ratingTarget = activeRatingMonth();
  const ratedTargetMonth = Boolean(
    ratingTarget &&
      (data?.ratings ?? []).some(
        (r) => r.month === ratingTarget && (!userId || !r.user_id || r.user_id === userId),
      ),
  );
  const latestTotalMetric = [...(data?.metrics ?? [])]
    .filter((m) => m.channel === "total")
    .sort((a, b) => b.month.localeCompare(a.month))[0];
  const latestRatingMonth = [...(data?.ratings ?? [])]
    .map((r) => r.month)
    .sort()
    .at(-1);
  const latestRatings = latestRatingMonth
    ? (data?.ratings ?? []).filter((r) => r.month === latestRatingMonth)
    : [];
  const avgRating = latestRatings.length
    ? latestRatings.reduce((s, r) => s + r.score, 0) / latestRatings.length
    : 0;

  const studioAttentionPreview = [
    ...(data?.meetings ?? [])
      .filter((m) => m.status === "requested")
      .map((m) => `Pide reunión: ${m.topic}`),
    ...(data?.tasks ?? [])
      .filter((t) => t.status === "submitted")
      .map((t) => `Entregada: ${t.title}`),
    ...(data?.content ?? [])
      .filter((c) => c.client_verdict === "changes" || c.client_verdict === "rejected")
      .map((c) => `Cambios: ${c.title}`),
    ...(data?.content ?? [])
      .filter((c) => c.origin === "client" && c.status === "idea")
      .map((c) => `Idea: ${c.title}`),
    ...(data?.submissions ?? [])
      .filter((s) => !s.seen_at)
      .map((s) => `${s.author || "Cliente"} envió ${s.kind === "link" ? "un enlace" : "algo"}`),
  ]
    .slice(0, 2)
    .join(" · ");

  const quickStudio: {
    kind: "report" | "post" | "task" | "content" | "resource" | "lead" | "meeting" | "work";
    label: string;
    icon: IoniconName;
    color: string;
  }[] = [
    { kind: "report", label: "Reporte", icon: "checkmark-done-outline", color: "#34c759" },
    { kind: "post", label: "Anuncio", icon: "megaphone-outline", color: "#ff9800" },
    { kind: "task", label: "Petición", icon: "file-tray-outline", color: "#ff3b30" },
    { kind: "content", label: "Publicación", icon: "calendar-outline", color: "#00b8d4" },
    { kind: "resource", label: "Recurso", icon: "folder-outline", color: "#387aff" },
    { kind: "lead", label: "Lead", icon: "funnel-outline", color: "#9c27b0" },
    { kind: "meeting", label: "Reunión", icon: "videocam-outline", color: "#387aff" },
    { kind: "work", label: "Trabajo", icon: "flash-outline", color: "#8e8e93" },
  ];

  function runShortcut(id: string): void {
    if (id === "chat") openOverlay({ type: "chat" });
    else if (id === "proyecto") openOverlay({ type: "proyecto" });
    else if (id === "reuniones") openOverlay({ type: "reuniones" });
    else if (id === "informe") openOverlay({ type: "informe" });
    else if (id === "enviar") openOverlay(studio ? { type: "crear-menu" } : { type: "enviar", taskId: null });
    else if (id === "buscar") openOverlay({ type: "buscar" });
    else if (id === "recursos") router.navigate({ pathname: "/empresa", params: { tab: "documentos" } } as unknown as Href);
    else if (id === "calendario") router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href);
    else if (id === "peticiones") router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href);
    else if (id === "cronologia") router.navigate("/agenda");
    else if (id === "comandos") openOverlay({ type: "comando" });
    else if (id === "negocio" && studio) router.push("/negocio");
  }

  function renderChatWidget(): ReactNode {
    if (!data) return null;
    const directMsgs = data.comments
      .filter((c) => c.target === "portal" && c.target_id === data.client.id)
      .sort((a, b) => b.created_at.localeCompare(a.created_at));
    const latest = directMsgs[0] ?? [...data.comments].sort((a, b) => b.created_at.localeCompare(a.created_at))[0];
    return (
      <ScalePressable
        key="chat"
        onPress={() => openOverlay({ type: "chat" })}
        scaleTo={0.98}
        className="flex-row items-center gap-3 rounded-[24px] border border-border bg-surface p-3.5"
      >
        <Bubble icon={latest ? "comments-dot" : "comments"} color={accent} size={42} />
        <View className="min-w-0 flex-1">
          <View className="flex-row items-center justify-between gap-2">
            <Text className="text-[13.5px] font-bold text-foreground" numberOfLines={1}>
              {studio ? `Chat con ${data.client.name}` : "Chat con Schwarck"}
            </Text>
            {latest ? (
              <Text className="text-[10.5px] text-muted">{formatAgo(latest.created_at)}</Text>
            ) : null}
          </View>
          <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
            {latest
              ? `${latest.author || (latest.from_studio ? "Schwarck" : "Cliente")}: ${latest.body}`
              : "Abre la conversación directa o revisa hilos activos."}
          </Text>
        </View>
        <PortalIcon name="chevron-right" size={14} color={muted} />
      </ScalePressable>
    );
  }

  function shortcutAllowed(id: string): boolean {
    if (studio) return true;
    const permByShortcut: Partial<Record<string, PortalPermKey>> = {
      proyecto: "project.view",
      informe: "metrics.view",
      calendario: "content.view",
      peticiones: "tasks.view",
      enviar: "send",
    };
    if (id === "recursos") return can("resources.view") || can("docs.view");
    if (id === "cronologia") return can("timeline.view") || can("report.view");
    const perm = permByShortcut[id];
    return perm ? can(perm) : true;
  }

  function renderShortcutsWidget(): ReactNode {
    const activeShortcuts = homeShortcuts
      .map((id) => SHORTCUT_CATALOG.find((s) => s.id === id))
      .filter((x): x is (typeof SHORTCUT_CATALOG)[number] => Boolean(x))
      .filter((x) => (studio || !x.studioOnly) && shortcutAllowed(x.id));

    return (
      <Widget
        key="accesos"
        title="Accesos directos"
        description="Atajos configurables del portal"
        action={
          <PillButton
            label="Editar"
            icon="options-outline"
            size="sm"
            variant="ghost"
            onPress={() => openOverlay({ type: "personalizar-inicio" })}
          />
        }
      >
        {activeShortcuts.length === 0 ? (
          <Text className="text-[12.5px] text-muted">
            Sin accesos seleccionados. Toca Editar para elegir tus atajos favoritos.
          </Text>
        ) : (
          <View className="flex-row flex-wrap gap-2">
            {activeShortcuts.map((s) => (
              <ScalePressable
                key={s.id}
                onPress={() => runShortcut(s.id)}
                scaleTo={0.96}
                className="flex-row items-center gap-2 rounded-full border border-border bg-surface-secondary px-3.5 py-2"
              >
                <PortalIcon name={s.icon} size={14} color={s.color} />
                <Text className="text-[12.5px] font-semibold text-foreground">{s.label}</Text>
              </ScalePressable>
            ))}
          </View>
        )}
      </Widget>
    );
  }

  function renderStudioWidget(id: string): ReactNode {
    if (!data) return null;
    if (id === "negocio") return <NegocioHomeWidget key="negocio" />;
    if (id === "atencion") {
      return (
        <View key="atencion" className="gap-2.5">
          <ScalePressable
            onPress={() => openOverlay({ type: "revisar" })}
            scaleTo={0.98}
            className="flex-row items-center gap-3 rounded-[22px] border border-border bg-surface p-3.5"
          >
            <Bubble
              icon={unreadCount ? "file-tray-outline" : "checkmark-circle-outline"}
              color={unreadCount ? "#ff9800" : "#34c759"}
              size={40}
            />
            <View className="min-w-0 flex-1">
              <Text className="text-[14.5px] font-semibold text-foreground">
                {unreadCount
                  ? `${unreadCount} ${unreadCount === 1 ? "cosa" : "cosas"} para revisar`
                  : "Todo revisado"}
              </Text>
              <Text className="text-[12px] text-muted" numberOfLines={1}>
                {unreadCount
                  ? studioAttentionPreview || "Entregas, peticiones o comentarios nuevos"
                  : `Nada pendiente de ${data.client.name}.`}
              </Text>
            </View>
            {unreadCount > 0 ? (
              <View className="min-w-[24px] items-center justify-center rounded-full bg-danger px-1.5 py-0.5">
                <Text className="text-[11px] font-bold text-white">{unreadCount}</Text>
              </View>
            ) : null}
            <PortalIcon name="chevron-right" size={14} color={muted} />
          </ScalePressable>

          {portals.length > 1 ? (
            <ScalePressable
              onPress={() => openOverlay({ type: "todos" })}
              scaleTo={0.98}
              className="flex-row items-center gap-3 rounded-[22px] border border-border bg-surface p-3.5"
            >
              <Bubble icon="sunny-outline" color="#ff9800" size={40} />
              <View className="min-w-0 flex-1">
                <Text className="text-[14.5px] font-semibold text-foreground">Hoy en todos</Text>
                <Text className="text-[12px] text-muted">{portals.length} portales activos</Text>
              </View>
              <PortalIcon name="chevron-right" size={14} color={muted} />
            </ScalePressable>
          ) : null}
        </View>
      );
    }

    if (id === "resumen") {
      return (
        <Widget key="resumen" title="Resumen del portal">
          <KpiGrid
            items={[
              {
                label: "Peticiones",
                value: asks.length,
                sub: "Esperando respuesta",
                tone: asks.length ? "warning" : "default",
                onPress: () => router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href),
              },
              {
                label: "En revisión",
                value: toReview.length,
                sub: "Piezas por aprobar",
                tone: toReview.length ? "accent" : "default",
                onPress: () => router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href),
              },
              {
                label: "Publicaciones",
                value: data.content.length,
                sub: "En el calendario",
                onPress: () => router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href),
              },
              {
                label: "Leads",
                value: data.leads.length,
                sub: "Registrados",
                onPress: () => router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href),
              },
            ]}
          />
        </Widget>
      );
    }

    if (id === "crear") {
      return (
        <Widget key="crear" title="Crear en el portal" description="Le llega al cliente al momento">
          <View className="flex-row flex-wrap gap-2">
            {quickStudio.map((q) => (
              <View key={q.kind} className="min-w-[46%] flex-1">
                <ScalePressable
                  onPress={() => openOverlay({ type: "crear", kind: q.kind })}
                  scaleTo={0.95}
                  className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-2.5 py-2.5"
                >
                  <View
                    style={{ backgroundColor: hexWithAlpha(q.color, 0.16) }}
                    className="h-8 w-8 items-center justify-center rounded-xl"
                  >
                    <PortalIcon name={q.icon} size={15} color={q.color} />
                  </View>
                  <Text className="text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
                    {q.label}
                  </Text>
                </ScalePressable>
              </View>
            ))}
          </View>
        </Widget>
      );
    }

    if (id === "trabajo") {
      return (
        <Widget
          key="trabajo"
          title="Trabajo de hoy"
          description={
            workToday.length
              ? `${doneToday.length} de ${workToday.length} hechas${minsToday ? ` · ${formatMinutes(minsToday)}` : ""}`
              : "Lo que hagas hoy forma su reporte diario"
          }
          action={
            <View className="flex-row items-center gap-1.5">
              {nexus ? (
                <PillButton
                  label="Nexus"
                  icon="copy-outline"
                  size="sm"
                  variant="ghost"
                  onPress={() => openOverlay({ type: "crear", kind: "report", nexus: true })}
                />
              ) : null}
              <PillButton
                label="Reporte"
                icon="add"
                size="sm"
                variant="secondary"
                onPress={() => openOverlay({ type: "crear", kind: "report" })}
              />
            </View>
          }
        >
          {workToday.length === 0 ? (
            <Text className="text-[13px] text-muted">
              Sin trabajo hoy. Añade lo que vas haciendo: el cliente lo ve en su cronología.
            </Text>
          ) : (
            <View className="gap-1.5">
              {workToday.map((w) => (
                <View key={w.id} className="flex-row items-center gap-1.5">
                  <ScalePressable
                    onPress={() => void cycleWorkStatus(w.id)}
                    scaleTo={0.98}
                    className="flex-1 flex-row items-center gap-2.5 rounded-2xl px-2 py-2"
                  >
                    <PortalIcon
                      name={
                        w.status === "done"
                          ? "circle-check-fill"
                          : w.status === "doing"
                            ? "thunderbolt-fill"
                            : "circle"
                      }
                      size={17}
                      color={
                        w.status === "done"
                          ? "#34c759"
                          : w.status === "doing"
                            ? "#ff9800"
                            : muted
                      }
                    />
                    <Text
                      className="flex-1 text-[13.5px] font-medium text-foreground"
                      numberOfLines={2}
                    >
                      {w.title}
                    </Text>
                    {w.minutes ? (
                      <Text className="text-[11.5px] text-muted">{formatMinutes(w.minutes)}</Text>
                    ) : null}
                  </ScalePressable>
                  <ScalePressable
                    onPress={() => openOverlay({ type: "crear", kind: "work", work: w })}
                    scaleTo={0.92}
                    hitSlop={6}
                    className="h-7 w-7 items-center justify-center rounded-full bg-surface-secondary"
                  >
                    <PortalIcon name="pencil" size={13} color={muted} />
                  </ScalePressable>
                </View>
              ))}
            </View>
          )}
        </Widget>
      );
    }

    if (id === "reunion" && activeMeeting) {
      const isReq = activeMeeting.status === "requested";
      const durText = activeMeeting.duration
        ? activeMeeting.duration < 60
          ? `${activeMeeting.duration} min`
          : activeMeeting.duration === 60
            ? "1 h"
            : `1 h ${activeMeeting.duration - 60}`
        : "";
      return (
        <Widget
          key="reunion"
          title={isReq ? "Reunión solicitada" : "Próxima reunión"}
          description={
            activeMeeting.starts_at
              ? `${formatDateTime(activeMeeting.starts_at)}${durText ? ` · ${durText}` : ""}`
              : activeMeeting.options?.length
                ? `${activeMeeting.options.length} ${activeMeeting.options.length === 1 ? "horario propuesto" : "horarios propuestos"}`
                : "Esperando confirmación de horario"
          }
          action={
            <Pressable onPress={() => openOverlay({ type: "reuniones" })}>
              <Text className="text-[12px] font-semibold text-accent">Todas</Text>
            </Pressable>
          }
        >
          <View className="gap-2.5">
            <View className="flex-row items-start justify-between gap-2">
              <Text className="flex-1 text-[14px] font-semibold text-foreground">
                {activeMeeting.topic}
              </Text>
              <Tone label={isReq ? "Por confirmar" : "Confirmada"} tone={isReq ? "warning" : "success"} />
            </View>
            {isReq ? (
              <PillButton
                label="Responder y confirmar"
                icon="checkmark-circle-outline"
                size="sm"
                onPress={() => openOverlay({ type: "confirmar-reunion", id: activeMeeting.id })}
              />
            ) : activeMeeting.link ? (
              <PillButton
                label="Abrir videollamada"
                icon="videocam-outline"
                size="sm"
                variant="secondary"
                onPress={() => void openResourceUrl(activeMeeting.link)}
              />
            ) : null}
          </View>
        </Widget>
      );
    }

    if (id === "valoracion" && latestRatings.length > 0 && latestRatingMonth) {
      return (
        <Widget
          key="valoracion"
          title={`Valoración · ${formatMonthFull(latestRatingMonth.slice(0, 7))}`}
          description={`${latestRatings.length} ${latestRatings.length === 1 ? "respuesta del cliente" : "respuestas del cliente"}`}
        >
          <View className="gap-2.5">
            <View className="flex-row items-center gap-3">
              <Text className="text-[28px] font-bold tracking-tight text-foreground">
                {avgRating.toFixed(1).replace(".", ",")}
              </Text>
              <View className="flex-row items-center gap-1">
                {[1, 2, 3, 4, 5].map((n) => (
                  <PortalIcon
                    key={n}
                    name={n <= Math.round(avgRating) ? "star-fill" : "star"}
                    size={16.5}
                    color={n <= Math.round(avgRating) ? "#ffca28" : muted}
                  />
                ))}
              </View>
            </View>
            {latestRatings
              .filter((r) => r.comment)
              .slice(0, 2)
              .map((r, i) => (
                <View key={`${r.user_id || i}`} className="rounded-2xl bg-surface-secondary px-3 py-2">
                  <Text className="text-[12.5px] leading-[18px] text-foreground">«{r.comment}»</Text>
                  <Text className="mt-0.5 text-[11px] text-muted">
                    — {r.author || "Equipo del cliente"}
                  </Text>
                </View>
              ))}
          </View>
        </Widget>
      );
    }

    if (id === "proyecto" && can("project.view") && project) {
      return (
        <Widget
          key="proyecto"
          title={project.name}
          description={`${stagesDone} de ${(project.stages ?? []).length} etapas`}
          action={
            <Pressable
              onPress={() => openOverlay({ type: "proyecto" })}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Ver</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="flex-row flex-wrap gap-1.5">
            {(project.stages ?? []).map((s) => (
              <Tone key={s.name} label={s.name} tone={s.done ? "success" : "default"} />
            ))}
          </View>
        </Widget>
      );
    }

    if (id === "chat") return renderChatWidget();
    if (id === "accesos") return renderShortcutsWidget();
    return null;
  }

  function renderClientWidget(id: string): ReactNode {
    if (!data) return null;

    if (id === "valoracion" && can("rating.send") && ratingTarget && !ratedTargetMonth) {
      return (
        <Widget
          key="valoracion"
          title={`¿Cómo te fue en ${formatMonthFull(ratingTarget)}?`}
          description="Toca una estrella para valorar al equipo"
        >
          <View className="flex-row items-center justify-between px-2 py-1">
            {[1, 2, 3, 4, 5].map((n) => (
              <ScalePressable
                key={n}
                onPress={() => openOverlay({ type: "valorar", preset: n })}
                scaleTo={0.95}
                className="h-11 w-11 items-center justify-center rounded-full bg-surface-secondary"
              >
                <PortalIcon name="star" size={20} color="#ffca28" />
              </ScalePressable>
            ))}
          </View>
        </Widget>
      );
    }

    if (id === "informe" && can("metrics.view") && latestTotalMetric) {
      return (
        <ScalePressable
          key="informe"
          onPress={() => openOverlay({ type: "informe" })}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-[24px] border border-border bg-surface p-4"
        >
          <Bubble icon="stats-chart-outline" color={accent} size={42} />
          <View className="min-w-0 flex-1">
            <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-accent">
              Informe disponible
            </Text>
            <Text className="mt-0.5 text-[14.5px] font-bold text-foreground">
              Resumen de {formatMonthFull(latestTotalMetric.month).toLowerCase()}
            </Text>
            <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={1}>
              {[
                latestTotalMetric.reach ? `${formatCompact(latestTotalMetric.reach)} alcance` : null,
                latestTotalMetric.leads ? `${latestTotalMetric.leads} leads` : null,
                latestTotalMetric.posts ? `${latestTotalMetric.posts} posts` : null,
              ]
                .filter(Boolean)
                .join(" · ") || "Trabajo, publicaciones y resultados del mes"}
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={14} color={muted} />
        </ScalePressable>
      );
    }

    if (id === "resumen") {
      const kpis = [
        ...(can("report.view")
          ? [
              {
                label: "Hoy",
                value: `${doneToday.length}/${workToday.length}`,
                sub: minsToday ? formatMinutes(minsToday) : "Tareas del día",
                tone: (doneToday.length > 0 && doneToday.length === workToday.length
                  ? "success"
                  : "default") as "success" | "default",
                onPress: () => router.navigate("/agenda"),
              },
            ]
          : []),
        ...(can("content.view")
          ? [
              {
                label: "Por aprobar",
                value: toReview.length,
                sub: toReview.length ? "Esperan tu visto bueno" : "Todo aprobado",
                tone: (toReview.length ? "accent" : "default") as "accent" | "default",
                onPress: () =>
                  router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href),
              },
            ]
          : []),
        ...(can("tasks.view")
          ? [
              {
                label: "Te pedimos",
                value: asks.length,
                sub: asks.length ? "Pendientes de entrega" : "Nada pendiente",
                tone: (asks.length ? "warning" : "default") as "warning" | "default",
                onPress: () =>
                  router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href),
              },
            ]
          : []),
        ...(can("docs.view")
          ? [
              {
                label: "Documentos",
                value: openDocs.length,
                sub: openDocs.length ? "Esperan algo de ti" : "Todo al día",
                tone: (openDocs.length ? "warning" : "default") as "warning" | "default",
                onPress: () =>
                  router.navigate({ pathname: "/empresa", params: { tab: "documentos" } } as unknown as Href),
              },
            ]
          : []),
      ];
      if (kpis.length === 0) return null;
      return (
        <Widget key="resumen" title="Tu resumen">
          <KpiGrid items={kpis} />
        </Widget>
      );
    }

    if (id === "hoy" && can("report.view")) {
      return (
        <Widget
          key="hoy"
          title="Hoy en tu proyecto"
          description={
            doneToday.length
              ? `${doneToday.length} hechas${minsToday ? ` · ${formatMinutes(minsToday)}` : ""}`
              : "Actividad en vivo del estudio"
          }
          action={
            <Pressable
              onPress={() => router.navigate("/agenda")}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Reportes</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="gap-3.5">
            <View className="flex-row items-center gap-4">
              <ProgressRing percent={pctToday} />
              <View className="min-w-0 flex-1">
                <Text className="text-[26px] font-bold tracking-tight text-foreground">
                  {doneToday.length}
                  <Text className="text-muted">/{workToday.length}</Text>
                </Text>
                <Text className="text-[12px] text-muted">
                  {doneToday.length
                    ? `tareas completadas${minsToday ? ` · ${formatMinutes(minsToday)}` : ""}`
                    : "Todavía no hay tareas hechas hoy"}
                </Text>
              </View>
            </View>

            {doingToday.map((w) => (
              <View
                key={w.id}
                className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
              >
                <PortalIcon name="thunderbolt-fill" size={15} color="#ff9800" />
                <Text className="flex-1 text-[13.5px] font-medium text-foreground" numberOfLines={1}>
                  {w.title}
                </Text>
                <Tone label="Ahora" tone="warning" />
              </View>
            ))}

            {doneToday.length > 0 ? (
              <View className="gap-2">
                {doneToday.slice(0, 4).map((w) => (
                  <View key={w.id} className="flex-row items-center gap-2.5">
                    <PortalIcon name="circle-check-fill" size={16} color="#34c759" />
                    <Text className="flex-1 text-[13.5px] text-foreground" numberOfLines={1}>
                      {w.title}
                    </Text>
                    {w.minutes ? (
                      <Text className="text-[11.5px] text-muted">{formatMinutes(w.minutes)}</Text>
                    ) : null}
                  </View>
                ))}
              </View>
            ) : null}
          </View>
        </Widget>
      );
    }

    if (id === "tablon" && can("timeline.view")) {
      return (
        <Widget
          key="tablon"
          title="Tablón"
          description="Avisos para tu equipo y para el estudio"
          flush={board.length > 0}
          action={
            can("posts.create") ? (
              <PillButton
                label="Publicar"
                icon="add"
                size="sm"
                variant="secondary"
                onPress={() => openOverlay({ type: "crear", kind: "post" })}
              />
            ) : undefined
          }
        >
          {board.length === 0 ? (
            <Text className="text-[13px] text-muted">
              Comparte un aviso con tu equipo y con el estudio.
            </Text>
          ) : (
            <View className="gap-1">
              {board.map((p) => {
                const meta =
                  POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
                return (
                  <ScalePressable
                    key={p.id}
                    onPress={() =>
                      openOverlay({ type: "hilo", target: "post", id: p.id, title: p.title })
                    }
                    scaleTo={0.98}
                    className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                  >
                    <Bubble icon={postIcon(p.kind)} color={meta.color} size={38} />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                        {p.title}
                      </Text>
                      <Text className="text-[11.5px] text-muted">
                        {p.origin === "client" ? p.author || "Tu equipo" : "Schwarck"} ·{" "}
                        {formatAgo(p.occurred_at)}
                      </Text>
                    </View>
                  </ScalePressable>
                );
              })}
            </View>
          )}
        </Widget>
      );
    }

    if (id === "aprobar" && can("content.view") && can("content.approve") && toReview.length > 0) {
      return (
        <Widget
          key="aprobar"
          title="Para aprobar"
          description={`${toReview.length} ${toReview.length === 1 ? "publicación espera" : "publicaciones esperan"} tu visto bueno`}
          flush
        >
          <View className="gap-1">
            {toReview.map((c) => (
              <ScalePressable
                key={c.id}
                onPress={() => openOverlay({ type: "pieza", id: c.id })}
                scaleTo={0.98}
                className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
              >
                <Bubble
                  icon="sparkles-outline"
                  color={CHANNEL_META[c.channel || ""]?.color || "#00b8d4"}
                  size={38}
                />
                <View className="min-w-0 flex-1">
                  <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                    {c.title}
                  </Text>
                  <Text className="text-[11.5px] text-muted">
                    {formatShortDate(c.date)} {c.time ? `· ${c.time.slice(0, 5)}` : ""}
                  </Text>
                </View>
                <Tone label="Revisar" tone="accent" />
              </ScalePressable>
            ))}
          </View>
        </Widget>
      );
    }

    if (id === "pedimos" && can("tasks.view") && asks.length > 0) {
      const canSubmitTask = can("tasks.submit") || can("send");
      return (
        <Widget
          key="pedimos"
          title="Te pedimos"
          description={`${asks.length} ${asks.length === 1 ? "petición pendiente" : "peticiones pendientes"}`}
          flush
          action={
            <Pressable
              onPress={() => router.navigate({ pathname: "/empresa", params: { tab: "peticiones" } } as unknown as Href)}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Todas</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="gap-1">
            {asks.slice(0, 3).map((t) => {
              const d = dueInfo(t.due_date);
              return (
                <ScalePressable
                  key={t.id}
                  onPress={() =>
                    canSubmitTask
                      ? openOverlay({ type: "enviar", taskId: t.id })
                      : openOverlay({ type: "hilo", target: "task", id: t.id, title: t.title })
                  }
                  scaleTo={0.98}
                  className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                >
                  <Bubble
                    icon="file-tray-outline"
                    color={t.priority === "high" ? "#ff3b30" : "#ff9800"}
                    size={38}
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                      {t.title}
                    </Text>
                    <Text
                      className={`text-[11.5px] ${
                        d.tone === "late" ? "text-danger" : "text-muted"
                      }`}
                    >
                      {d.text}
                    </Text>
                  </View>
                  {canSubmitTask ? (
                    <Tone label="Entregar" tone={t.priority === "high" ? "danger" : "warning"} />
                  ) : null}
                </ScalePressable>
              );
            })}
          </View>
        </Widget>
      );
    }

    if (id === "documentos" && can("docs.view") && openDocs.length > 0) {
      return (
        <Widget key="documentos" title="Facturas y documentos" description="Esperan algo de ti" flush>
          <View className="gap-1">
            {openDocs.map((d) => {
              const meta = DOC_TYPE_META[d.type] || DOC_TYPE_META.invoice;
              const st = DOC_STATUS_META[d.status || "open"] || DOC_STATUS_META.open;
              return (
                <ScalePressable
                  key={d.id}
                  onPress={() => openOverlay({ type: "documento", id: d.id })}
                  scaleTo={0.98}
                  className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                >
                  <Bubble
                    icon={d.type === "proposal" ? "paper-plane-outline" : "document-text-outline"}
                    color={meta.color}
                    size={38}
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                      {d.title || `${meta.label} ${d.number}`}
                    </Text>
                    <Text className="text-[11.5px] text-muted">
                      {formatMoney(Math.max(0, (d.total || 0) - (d.paid || 0)), d.currency || "USD")}
                    </Text>
                  </View>
                  <Tone label={st.label} tone={st.tone} />
                </ScalePressable>
              );
            })}
          </View>
        </Widget>
      );
    }

    if (id === "reunion" && activeMeeting) {
      const isReq = activeMeeting.status === "requested";
      const durText = activeMeeting.duration
        ? activeMeeting.duration < 60
          ? `${activeMeeting.duration} min`
          : activeMeeting.duration === 60
            ? "1 h"
            : `1 h ${activeMeeting.duration - 60}`
        : "";
      return (
        <Widget
          key="reunion"
          title={isReq ? "Pediste una reunión" : "Próxima reunión"}
          description={
            activeMeeting.starts_at
              ? `${formatDateTime(activeMeeting.starts_at)}${durText ? ` · ${durText}` : ""}`
              : activeMeeting.options?.length
                ? `Propusiste ${activeMeeting.options.length} ${activeMeeting.options.length === 1 ? "horario" : "horarios"} · esperando confirmación`
                : "Esperando confirmación de horario"
          }
          action={
            <Pressable onPress={() => openOverlay({ type: "reuniones" })}>
              <Text className="text-[12px] font-semibold text-accent">Todas</Text>
            </Pressable>
          }
        >
          <View className="gap-3">
            <View className="flex-row items-start justify-between gap-2">
              <View className="min-w-0 flex-1">
                <Text className="text-[14px] font-semibold text-foreground">
                  {activeMeeting.topic}
                </Text>
                {activeMeeting.notes ? (
                  <Text className="mt-1 text-[12.5px] leading-5 text-muted">
                    {activeMeeting.notes}
                  </Text>
                ) : null}
              </View>
              <Tone label={isReq ? "Solicitada" : "Confirmada"} tone={isReq ? "warning" : "success"} />
            </View>
            {!isReq && activeMeeting.link ? (
              <PillButton
                label="Unirse a la reunión"
                icon="videocam-outline"
                size="sm"
                variant="secondary"
                onPress={() => void openResourceUrl(activeMeeting.link)}
              />
            ) : (
              <PillButton
                label="Ver detalles y horarios"
                icon="calendar-outline"
                size="sm"
                variant="secondary"
                onPress={() => openOverlay({ type: "reuniones" })}
              />
            )}
          </View>
        </Widget>
      );
    }

    if (id === "proyecto" && can("project.view") && project) {
      return (
        <Widget
          key="proyecto"
          title={project.name}
          description={`${stagesDone} de ${(project.stages ?? []).length} etapas`}
          action={
            <Pressable
              onPress={() => openOverlay({ type: "proyecto" })}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Ver</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="gap-3">
            <View className="gap-1.5">
              <View className="flex-row justify-between">
                <Text className="text-[12.5px] text-foreground">Tareas hechas</Text>
                <Text className="text-[12.5px] font-semibold text-muted">
                  {project.tasks_done ?? 0}/{project.tasks_total ?? 0}
                </Text>
              </View>
              <View className="h-2 overflow-hidden rounded-full bg-default">
                <View
                  style={{
                    width: `${
                      project.tasks_total
                        ? Math.min(
                            100,
                            Math.round(((project.tasks_done || 0) / project.tasks_total) * 100),
                          )
                        : 0
                    }%`,
                  }}
                  className="h-full rounded-full bg-accent"
                />
              </View>
            </View>
            <View className="flex-row flex-wrap gap-1.5">
              {(project.stages ?? []).map((s) => (
                <Tone key={s.name} label={s.name} tone={s.done ? "success" : "default"} />
              ))}
            </View>
          </View>
        </Widget>
      );
    }

    if (id === "calendario" && can("content.view") && upcoming.length > 0) {
      return (
        <Widget
          key="calendario"
          title="Próximo en el calendario"
          flush
          action={
            <Pressable
              onPress={() => router.navigate({ pathname: "/empresa", params: { tab: "marketing" } } as unknown as Href)}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Calendario</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="gap-1">
            {upcoming.map((c) => {
              const st = CONTENT_STATUS_META[c.status] || {
                label: c.status,
                tone: "default" as const,
              };
              const dayNum = c.date ? Number(c.date.slice(8, 10)) : "—";
              return (
                <ScalePressable
                  key={c.id}
                  onPress={() => openOverlay({ type: "pieza", id: c.id })}
                  scaleTo={0.98}
                  className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                >
                  <View className="w-10 items-center rounded-xl bg-surface-secondary py-1">
                    <Text className="text-[9.5px] font-semibold uppercase text-muted">
                      {formatMonthShort(c.date)}
                    </Text>
                    <Text className="text-[16px] font-bold text-foreground">{dayNum}</Text>
                  </View>
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                      {c.title}
                    </Text>
                    <Text className="text-[11.5px] text-muted">{(c.time || "").slice(0, 5)}</Text>
                  </View>
                  <Tone label={st.label} tone={st.tone} />
                </ScalePressable>
              );
            })}
          </View>
        </Widget>
      );
    }

    if (id === "ultimo" && can("timeline.view") && latestPosts.length > 0) {
      return (
        <Widget
          key="ultimo"
          title="Lo último"
          flush
          action={
            <Pressable
              onPress={() => router.navigate("/agenda")}
              className="flex-row items-center gap-1"
            >
              <Text className="text-[12px] font-semibold text-accent">Cronología</Text>
              <PortalIcon name="arrow-right" size={12.5} color={accent} />
            </Pressable>
          }
        >
          <View className="gap-1">
            {latestPosts.map((p) => {
              const meta = POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
              return (
                <ScalePressable
                  key={p.id}
                  onPress={() =>
                    openOverlay({ type: "hilo", target: "post", id: p.id, title: p.title })
                  }
                  scaleTo={0.98}
                  className="flex-row items-start gap-3 rounded-2xl px-2 py-2.5"
                >
                  <Bubble icon={postIcon(p.kind)} color={meta.color} size={38} />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[11px] text-muted">{meta.label}</Text>
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                      {p.title}
                    </Text>
                    {p.body ? (
                      <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                        {p.body}
                      </Text>
                    ) : null}
                  </View>
                  <Text className="text-[11px] text-muted">{formatAgo(p.occurred_at)}</Text>
                </ScalePressable>
              );
            })}
          </View>
        </Widget>
      );
    }

    if (id === "chat") return renderChatWidget();
    if (id === "accesos") return renderShortcutsWidget();
    return null;
  }

  return (
    <View className="flex-1 bg-background">
      {loadingData && !data ? (
        <PortalSkeleton topPadding={topPadding} />
      ) : !data ? (
        <View className="flex-1 justify-center px-5">
          <Widget>
            <EmptyCard
              icon="folder-open-outline"
              title="Sin portal asignado"
              description="Tu cuenta todavía no tiene un portal activo."
            />
          </Widget>
        </View>
      ) : (
        <ScrollShadow size={42} className="flex-1">
          <ScrollView
            ref={scrollRef}
            contentContainerStyle={{
              paddingHorizontal: 14,
              paddingTop: topPadding + 4,
              paddingBottom: 118,
              gap: 16,
            }}
            showsVerticalScrollIndicator={false}
            refreshControl={
              <RefreshControl
                refreshing={refreshing}
                onRefresh={() => void refresh()}
                tintColor={accent}
                progressViewOffset={topPadding}
              />
            }
          >
          <PageHeader
            leading={<PortalLogo client={data.client} size={46} />}
            eyebrow={studio ? `Estudio · ${formatLongToday()}` : formatLongToday()}
            title={studio ? data.client.name : greeting(userName)}
            description={
              studio
                ? `${data.client.industry || "Portal del cliente"} · lo que crees aquí le llega al momento.`
                : data.client.welcome || undefined
            }
            actions={
              <PillButton
                label="Personalizar"
                icon="options-outline"
                size="sm"
                variant="secondary"
                onPress={() => openOverlay({ type: "personalizar-inicio" })}
              />
            }
          />

          <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

          {!studio &&
          ((can("content.view") && can("content.approve") && toReview.length > 0) ||
            (can("tasks.view") && (can("tasks.submit") || can("send")) && asks.length > 0)) ? (
            (() => {
              const reviewFirst = can("content.view") && can("content.approve") && toReview.length > 0;
              return (
                <ScalePressable
                  onPress={() =>
                    reviewFirst
                      ? openOverlay({ type: "pieza", id: toReview[0].id })
                      : openOverlay({ type: "enviar", taskId: asks[0].id })
                  }
                  scaleTo={0.98}
                  style={{
                    backgroundColor: hexWithAlpha(reviewFirst ? accent : "#ff9800", 0.12),
                    borderColor: hexWithAlpha(reviewFirst ? accent : "#ff9800", 0.32),
                  }}
                  className="flex-row items-center gap-3 rounded-[22px] border p-3.5"
                >
                  <Bubble
                    icon={reviewFirst ? "sparkles-outline" : "file-tray-outline"}
                    color={reviewFirst ? accent : "#ff9800"}
                    size={40}
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[11px] font-bold uppercase tracking-[0.7px] text-accent">
                      Siguiente acción sugerida
                    </Text>
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                      {reviewFirst
                        ? `Revisar «${toReview[0].title}»`
                        : `Entregar «${asks[0].title}»`}
                    </Text>
                    <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                      {reviewFirst
                        ? `${toReview.length} ${toReview.length === 1 ? "publicación lista" : "publicaciones listas"} para tu visto bueno`
                        : `${asks.length} ${asks.length === 1 ? "petición pendiente" : "peticiones pendientes"} del equipo`}
                    </Text>
                  </View>
                  <PortalIcon name="chevron-right" size={14} color={muted} />
                </ScalePressable>
              );
            })()
          ) : null}

          {!studio && can("timeline.view") && pinned ? (
            <ScalePressable
              onPress={() =>
                openOverlay({ type: "hilo", target: "post", id: pinned.id, title: pinned.title })
              }
              scaleTo={0.98}
              style={{
                backgroundColor: hexWithAlpha(accent, 0.12),
                borderColor: hexWithAlpha(accent, 0.28),
              }}
              className="flex-row items-start gap-3 rounded-[22px] border p-3.5"
            >
              <View className="mt-0.5">
                <PortalIcon name="circle-info" size={18} color={accent} />
              </View>
              <View className="min-w-0 flex-1">
                <Text className="text-[13.5px] font-semibold text-foreground">{pinned.title}</Text>
                {pinned.body ? (
                  <Text className="mt-0.5 text-[12.5px] leading-[18px] text-muted" numberOfLines={3}>
                    {pinned.body}
                  </Text>
                ) : null}
              </View>
              <View className="mt-0.5">
                <PortalIcon name="chevron-right" size={14} color={accent} />
              </View>
            </ScalePressable>
          ) : null}

          {homeWidgets.map((wid) =>
            studio ? renderStudioWidget(wid) : renderClientWidget(wid),
          )}
          </ScrollView>
        </ScrollShadow>
      )}
    </View>
  );
}
