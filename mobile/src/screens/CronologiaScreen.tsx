import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";
import Animated, { FadeInDown } from "react-native-reanimated";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  EmptyCard,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  Segment,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { POST_KIND_META, foldText, formatAgo, formatDayHeading, formatMinutes } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type {
  PortalContent,
  PortalPost,
  PortalReport,
  PortalSubmission,
  PortalWork,
} from "@/lib/types";
import { useToast } from "@/components/PortalToast";

const FILTERS = [
  { id: "todo", label: "Todo" },
  { id: "reportes", label: "Reportes" },
  { id: "avances", label: "Avances" },
  { id: "marketing", label: "Marketing" },
  { id: "anuncios", label: "Anuncios" },
  { id: "tuyo", label: "Lo tuyo" },
];

interface TimelineEvent {
  id: string;
  day: string;
  at: string;
  group: string;
  icon: IoniconName;
  color: string;
  title: string;
  label?: string;
  body?: string | null;
  post?: PortalPost;
  content?: PortalContent;
  report?: { work: PortalWork[]; meta?: PortalReport };
}

function DayReportCard({ work, meta }: { work: PortalWork[]; meta?: PortalReport }): JSX.Element {
  const { studio, cycleWorkStatus, openOverlay } = usePortal();
  const [notesOpen, setNotesOpen] = useState(false);
  const muted = useThemeColor("muted");

  const done = work.filter((w) => w.status === "done");
  const doing = work.filter((w) => w.status === "doing");
  const planned = work.filter((w) => w.status === "planned");
  const mins = done.reduce((s, w) => s + (w.minutes || 0), 0);

  return (
    <View className="mt-2 gap-2.5 rounded-2xl bg-surface-secondary p-3.5">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="text-[12.5px] font-semibold text-foreground">Reporte diario</Text>
        <Text className="text-[11.5px] text-muted">
          {done.length} hechas{mins ? ` · ${formatMinutes(mins)}` : ""}
        </Text>
      </View>

      <View className="gap-1.5">
        {done.map((w) => (
          <View key={w.id} className="flex-row items-start gap-2">
            <Pressable
              disabled={!studio}
              onPress={() => void cycleWorkStatus(w.id)}
              className="flex-1 flex-row items-start gap-2"
            >
              <View className="mt-0.5">
                <PortalIcon name="circle-check-fill" size={15} color="#34c759" />
              </View>
              <Text className="flex-1 text-[13px] leading-[18px] text-foreground">{w.title}</Text>
              {w.minutes ? (
                <Text className="text-[11px] text-muted">{formatMinutes(w.minutes)}</Text>
              ) : null}
            </Pressable>
            {studio ? (
              <ScalePressable
                onPress={() => openOverlay({ type: "crear", kind: "work", work: w })}
                scaleTo={0.92}
                hitSlop={6}
                className="h-6 w-6 items-center justify-center rounded-full"
              >
                <PortalIcon name="pencil" size={13} color={muted} />
              </ScalePressable>
            ) : null}
          </View>
        ))}

        {doing.map((w) => (
          <View key={w.id} className="flex-row items-start gap-2">
            <Pressable
              disabled={!studio}
              onPress={() => void cycleWorkStatus(w.id)}
              className="flex-1 flex-row items-start gap-2"
            >
              <View className="mt-0.5">
                <PortalIcon name="thunderbolt-fill" size={15} color="#ff9800" />
              </View>
              <Text className="flex-1 text-[13px] leading-[18px] text-foreground">{w.title}</Text>
              <Text className="text-[11px] text-warning">en curso</Text>
            </Pressable>
            {studio ? (
              <ScalePressable
                onPress={() => openOverlay({ type: "crear", kind: "work", work: w })}
                scaleTo={0.92}
                hitSlop={6}
                className="h-6 w-6 items-center justify-center rounded-full"
              >
                <PortalIcon name="pencil" size={13} color={muted} />
              </ScalePressable>
            ) : null}
          </View>
        ))}

        {planned.map((w) => (
          <View key={w.id} className="flex-row items-start gap-2">
            <Pressable
              disabled={!studio}
              onPress={() => void cycleWorkStatus(w.id)}
              className="flex-1 flex-row items-start gap-2"
            >
              <View className="mt-0.5">
                <PortalIcon name="circle" size={14} color={muted} />
              </View>
              <Text className="flex-1 text-[13px] leading-[18px] text-muted">{w.title}</Text>
            </Pressable>
            {studio ? (
              <ScalePressable
                onPress={() => openOverlay({ type: "crear", kind: "work", work: w })}
                scaleTo={0.92}
                hitSlop={6}
                className="h-6 w-6 items-center justify-center rounded-full"
              >
                <PortalIcon name="pencil" size={13} color={muted} />
              </ScalePressable>
            ) : null}
          </View>
        ))}
      </View>

      {meta && (meta.author || meta.blockers || meta.notes) ? (
        <View className="border-t border-border pt-2">
          <ScalePressable
            onPress={() => setNotesOpen((v) => !v)}
            scaleTo={0.97}
            className="flex-row items-center gap-1.5 self-start"
          >
            <Text className="text-[12px] font-semibold text-accent">Notas del día</Text>
            <PortalIcon
              name={notesOpen ? "chevron-up" : "chevron-down"}
              size={13}
              color="#00b8d4"
            />
          </ScalePressable>
          {notesOpen ? (
            <Animated.View entering={FadeInDown.duration(180)} className="mt-2 gap-1">
              {meta.author ? (
                <Text className="text-[12px] text-muted">
                  Lo mandó {meta.author}
                  {meta.sent_at ? ` a las ${meta.sent_at.slice(0, 5)}` : ""}
                </Text>
              ) : null}
              {meta.blockers ? (
                <Text className="text-[12.5px] text-foreground">
                  <Text className="font-semibold">Dificultades: </Text>
                  {meta.blockers}
                </Text>
              ) : null}
              {meta.notes ? (
                <Text className="text-[12.5px] text-foreground">
                  <Text className="font-semibold">Observaciones: </Text>
                  {meta.notes}
                </Text>
              ) : null}
            </Animated.View>
          ) : null}
        </View>
      ) : null}
    </View>
  );
}

export default function CronologiaScreen(): JSX.Element {
  const { topPadding, scrollRef } = useHideOnScroll("cronologia");
  const { data, refreshing, offline, pendingOutbox, refresh, studio, can, openOverlay, removePost, openResourceUrl } =
    usePortal();
  const { toast } = useToast();
  const [filter, setFilter] = useState("todo");
  const [query, setQuery] = useState("");
  const accent = useThemeColor("accent");
  const border = useThemeColor("border");
  const muted = useThemeColor("muted");

  const canReport = can("report.view");
  const canTimeline = can("timeline.view");
  const canContent = can("content.view");
  const canSubs = can("tasks.view") || can("send");
  const canCreatePost = can("posts.create");
  const canComment = can("comment");
  const canApprove = can("content.approve");

  const allEvents = useMemo(() => {
    if (!data) return [];
    const events: TimelineEvent[] = [];

    if (canReport) {
      const workByDay = new Map<string, PortalWork[]>();
      for (const w of data.work) {
        const d = (w.day || "").slice(0, 10);
        if (!d) continue;
        if (!workByDay.has(d)) workByDay.set(d, []);
        workByDay.get(d)?.push(w);
      }
      const reportByDay = new Map<string, PortalReport>();
      for (const r of data.reports) {
        reportByDay.set(r.day.slice(0, 10), r);
      }
      for (const [day, list] of workByDay) {
        const done = list.filter((w) => w.status === "done");
        events.push({
          id: `rep-${day}`,
          day,
          at: `${day}T18:00:00`,
          group: "reportes",
          icon: "checkmark-done-outline",
          color: "#34c759",
          title: `Trabajo del día (${done.length}/${list.length})`,
          label: "Reporte",
          report: { work: list, meta: reportByDay.get(day) },
        });
      }
    }

    if (canTimeline) {
      for (const p of data.posts) {
        const day = (p.occurred_at || "").slice(0, 10);
        if (!day) continue;
        const meta = POST_KIND_META[p.kind || "announcement"] || POST_KIND_META.announcement;
        const grp =
          p.origin === "client" ? "tuyo" : p.kind === "announcement" ? "anuncios" : "avances";
        events.push({
          id: `post-${p.id}`,
          day,
          at: p.occurred_at,
          group: grp,
          icon:
            p.kind === "delivery"
              ? "gift-outline"
              : p.kind === "milestone"
                ? "trophy-outline"
                : p.kind === "report"
                  ? "stats-chart-outline"
                  : "megaphone-outline",
          color: meta.color,
          title: p.title,
          label: p.origin === "client" ? p.author || "Tu equipo" : meta.label,
          body: p.body,
          post: p,
        });
      }
    }

    if (canContent) {
      for (const c of data.content) {
        if (!c.date || !["review", "published", "approved"].includes(c.status)) continue;
        const day = c.date.slice(0, 10);
        events.push({
          id: `cnt-${c.id}`,
          day,
          at: `${day}T${c.time || "12:00"}:00`,
          group: "marketing",
          icon: "sparkles-outline",
          color: "#00b8d4",
          title: c.title,
          label:
            c.status === "review"
              ? "Por aprobar"
              : c.status === "published"
                ? "Publicada"
                : "Aprobada",
          body: c.caption,
          content: c,
        });
      }
    }

    if (canSubs) {
      for (const s of data.submissions as PortalSubmission[]) {
        const day = (s.created_at || "").slice(0, 10);
        if (!day) continue;
        events.push({
          id: `sub-${s.id}`,
          day,
          at: s.created_at,
          group: "tuyo",
          icon: "paper-plane-outline",
          color: "#00b8d4",
          title: s.file_name || s.url || "Envío al estudio",
          label: "Lo tuyo",
          body: s.body,
        });
      }
    }

    return events;
  }, [data, canReport, canTimeline, canContent, canSubs]);

  const filterItems = useMemo(
    () =>
      FILTERS.map((f) => {
        const n =
          f.id === "todo" ? allEvents.length : allEvents.filter((e) => e.group === f.id).length;
        return { id: f.id, label: n > 0 ? `${f.label} · ${n}` : f.label };
      }),
    [allEvents]
  );

  const days = useMemo(() => {
    const q = foldText(query.trim());
    const filtered = allEvents.filter((e) => {
      if (filter !== "todo" && e.group !== filter) return false;
      if (!q) return true;
      const workTitles = (e.report?.work ?? []).map((w) => w.title).join(" ");
      return foldText(`${e.title} ${e.body || ""} ${e.label || ""} ${workTitles}`).includes(q);
    });
    const byDay = new Map<string, TimelineEvent[]>();
    for (const ev of filtered) {
      if (!byDay.has(ev.day)) byDay.set(ev.day, []);
      byDay.get(ev.day)?.push(ev);
    }

    return Array.from(byDay.entries()).sort((a, b) => (a[0] < b[0] ? 1 : -1));
  }, [allEvents, filter, query]);
  const hasFilters = filter !== "todo" || Boolean(query.trim());

  return (
    <View className="flex-1 bg-background">
      <ScrollShadow size={42} className="flex-1">
        <ScrollView
          ref={scrollRef}
          contentContainerStyle={{
            paddingHorizontal: 14,
            paddingTop: topPadding + 4,
            paddingBottom: 118,
            gap: 14,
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
            title="Cronología"
            description="Todo lo que pasó en tu proyecto, por días."
            actions={
              studio ? (
                <>
                  <PillButton
                    label="Reporte"
                    icon="checkmark-done-outline"
                    size="sm"
                    variant="secondary"
                    onPress={() => openOverlay({ type: "crear", kind: "report" })}
                  />
                  <PillButton
                    label="Publicar"
                    icon="add"
                    size="sm"
                    onPress={() => openOverlay({ type: "crear", kind: "post" })}
                  />
                </>
              ) : canCreatePost ? (
                <PillButton
                  label="Aviso"
                  icon="add"
                  size="sm"
                  variant="secondary"
                  onPress={() => openOverlay({ type: "crear", kind: "post" })}
                />
              ) : undefined
            }
          />

          <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

          <SearchBar
            value={query}
            onChangeText={setQuery}
            placeholder="Buscar reportes, anuncios o avances…"
          />

          <Segment items={filterItems} value={filter} onChange={setFilter} scrollable />

          {days.length === 0 ? (
            <Widget>
              <EmptyCard
                icon="time-outline"
                title={hasFilters ? "Sin coincidencias" : "Nada por aquí todavía"}
                description={
                  hasFilters
                    ? "Prueba con otra palabra o vuelve a ver toda la cronología."
                    : "Lo que vaya pasando en tu proyecto aparecerá ordenado día por día."
                }
                action={
                  hasFilters ? (
                    <PillButton
                      label="Ver todo"
                      size="sm"
                      variant="secondary"
                      onPress={() => {
                        setFilter("todo");
                        setQuery("");
                      }}
                    />
                  ) : undefined
                }
              />
            </Widget>
          ) : (
            days.map(([day, list]) => (
              <Widget
                key={day}
                title={formatDayHeading(day)}
                action={
                  <Text className="text-[11.5px] text-muted">
                    {list.length === 1 ? "1 evento" : `${list.length} eventos`}
                  </Text>
                }
              >
                <View className="gap-4">
                  {list.map((ev, idx) => {
                    const isLast = idx === list.length - 1;
                    const commentCount = ev.post
                      ? (data?.comments ?? []).filter(
                          (c) => c.target === "post" && c.target_id === ev.post?.id
                        ).length
                      : 0;

                    return (
                      <View key={ev.id} className="flex-row gap-3">
                        <View className="items-center">
                          <View
                            style={{ backgroundColor: hexWithAlpha(ev.color, 0.16) }}
                            className="h-8 w-8 items-center justify-center rounded-full"
                          >
                            <PortalIcon name={ev.icon} size={14.5} color={ev.color} />
                          </View>
                          {!isLast ? (
                            <View
                              style={{ backgroundColor: border }}
                              className="mt-1.5 w-[1.5px] flex-1"
                            />
                          ) : null}
                        </View>

                        <View className="min-w-0 flex-1 pb-1">
                          <View className="flex-row items-center justify-between gap-2">
                            {ev.label ? <Tone label={ev.label} tone="default" /> : <View />}
                            <Text className="text-[11px] text-muted">{formatAgo(ev.at)}</Text>
                          </View>

                          <Pressable
                            disabled={!ev.content && !ev.post}
                            onPress={() => {
                              if (ev.content) openOverlay({ type: "pieza", id: ev.content.id });
                              else if (ev.post) {
                                openOverlay({
                                  type: "hilo",
                                  target: "post",
                                  id: ev.post.id,
                                  title: ev.post.title,
                                });
                              }
                            }}
                          >
                            <Text className="mt-1.5 text-[14px] font-semibold text-foreground">
                              {ev.title}
                            </Text>
                          </Pressable>

                          {ev.body ? (
                            <Text
                              className="mt-1 text-[13px] leading-[18px] text-muted"
                              numberOfLines={4}
                            >
                              {ev.body}
                            </Text>
                          ) : null}

                          {ev.report ? (
                            <DayReportCard work={ev.report.work} meta={ev.report.meta} />
                          ) : null}

                          {ev.post ? (
                            <View className="mt-2 flex-row flex-wrap items-center gap-4">
                              {canComment || commentCount > 0 ? (
                                <ScalePressable
                                  onPress={() =>
                                    openOverlay({
                                      type: "hilo",
                                      target: "post",
                                      id: ev.post!.id,
                                      title: ev.post!.title,
                                    })
                                  }
                                  scaleTo={0.96}
                                  className="flex-row items-center gap-1"
                                >
                                  <PortalIcon name="comment" size={12.5} color={accent} />
                                  <Text className="text-[12px] font-semibold text-accent">
                                    {commentCount
                                      ? `${commentCount} ${commentCount === 1 ? "comentario" : "comentarios"}`
                                      : "Comentar"}
                                  </Text>
                                </ScalePressable>
                              ) : null}

                              {ev.post.link ? (
                                <ScalePressable
                                  onPress={() => void openResourceUrl(ev.post!.link)}
                                  scaleTo={0.96}
                                  className="flex-row items-center gap-1"
                                >
                                  <PortalIcon name="open-outline" size={12.5} color={accent} />
                                  <Text className="text-[12px] font-semibold text-accent">
                                    Abrir enlace
                                  </Text>
                                </ScalePressable>
                              ) : null}

                              {studio ? (
                                <>
                                  <ScalePressable
                                    onPress={() =>
                                      openOverlay({ type: "crear", kind: "post", post: ev.post })
                                    }
                                    scaleTo={0.96}
                                    className="flex-row items-center gap-1"
                                  >
                                    <PortalIcon name="pencil" size={12.5} color={muted} />
                                    <Text className="text-[12px] text-muted">Editar</Text>
                                  </ScalePressable>
                                  <ScalePressable
                                    onPress={() =>
                                      confirmAction({
                                        title: "¿Eliminar de la cronología?",
                                        message: `Se borrará «${ev.post!.title}» del portal.`,
                                        confirmLabel: "Borrar",
                                        onConfirm: async () => {
                                          await removePost(ev.post!.id);
                                          toast.show({
                                            label: "Eliminado de la cronología",
                                            variant: "default",
                                          });
                                        },
                                      })
                                    }
                                    scaleTo={0.96}
                                    className="flex-row items-center gap-1"
                                  >
                                    <PortalIcon name="trash-bin" size={12.5} color={muted} />
                                    <Text className="text-[12px] text-muted">Borrar</Text>
                                  </ScalePressable>
                                </>
                              ) : null}
                            </View>
                          ) : null}

                          {ev.content ? (
                            <ScalePressable
                              onPress={() => openOverlay({ type: "pieza", id: ev.content!.id })}
                              scaleTo={0.95}
                              className="mt-2 flex-row items-center gap-1 self-start"
                            >
                              <Text className="text-[12px] font-semibold text-accent">
                                {canApprove ? "Abrir pieza y aprobar" : "Abrir pieza"}
                              </Text>
                              <PortalIcon name="arrow-right" size={12} color={accent} />
                            </ScalePressable>
                          ) : null}
                        </View>
                      </View>
                    );
                  })}
                </View>
              </Widget>
            ))
          )}
        </ScrollView>
      </ScrollShadow>
    </View>
  );
}
