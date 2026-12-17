import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Image, Pressable, RefreshControl, ScrollView, StyleSheet, Text, View } from "react-native";
import Animated, { FadeInDown } from "react-native-reanimated";

import { CompartirHoja } from "@/components/Compartir";
import { useStorageUrl } from "@/lib/portal-media";
import { openSafeContactUrl } from "@/lib/safe-url";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  Bubble,
  DonutChartSvg,
  EmptyCard,
  HorizontalScrollShadow,
  KpiGrid,
  MiniBarChart,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  Segment,
  TagPill,
  Tone,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import {
  CHANNEL_META,
  CONTENT_STATUS_META,
  FUNNEL_META,
  LEAD_STAGE_META,
  addDaysIso,
  foldText,
  formatCompact,
  formatFullDay,
  formatMoney,
  formatMonthFull,
  formatMonthShort,
  formatShortDate,
  formatWeekDay,
  mondayOfIso,
  parseContactAction,
  shiftMonthYm,
  todayIso,
  contentFormatLabel,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalContent } from "@/lib/types";
import { useToast } from "@/components/PortalToast";

const WEEK_LETTERS = ["L", "M", "X", "J", "V", "S", "D"];

const STAGE_HEX: Record<string, string> = {
  nuevo: "#00b8d4",
  contactado: "#387aff",
  calificado: "#9c27b0",
  propuesta: "#ff9800",
  ganado: "#34c759",
  perdido: "#ff3b30",
};

function sourceIcon(source?: string | null): IoniconName {
  if (source === "instagram") return "logo-instagram";
  if (source === "whatsapp") return "logo-whatsapp";
  if (source === "tiktok") return "musical-notes-outline";
  if (source === "web") return "globe-outline";
  if (source === "facebook") return "logo-facebook";
  return "person-outline";
}

/** El icono de cada red, para reconocerla de un vistazo (sin rayas de color). */
function channelIcon(channel?: string | null): IoniconName {
  if (channel === "instagram") return "logo-instagram";
  if (channel === "facebook") return "logo-facebook";
  if (channel === "whatsapp") return "logo-whatsapp";
  if (channel === "tiktok") return "musical-notes-outline";
  if (channel === "youtube") return "videocam-outline";
  if (channel === "web") return "globe-outline";
  return "megaphone-outline";
}

function firstContentMediaPath(item: PortalContent): string | null {
  if (item.image_url && item.image_url.trim()) return item.image_url.trim();
  if (Array.isArray(item.assets)) {
    for (const a of item.assets) {
      if (typeof a === "string" && a.trim()) return a.trim();
      if (a && typeof a === "object") {
        const p = (a.path || a.url || "").trim();
        if (p) return p;
      }
    }
  }
  return null;
}

/** Un día del mes: la portada de su primera publicación de fondo y un punto por cada una. */
function DayCell({
  day,
  list,
  isToday,
  isSelected,
  out,
}: {
  day: string;
  list: PortalContent[];
  isToday: boolean;
  isSelected: boolean;
  out: boolean;
}): JSX.Element {
  const withImage = list.find((c) => firstContentMediaPath(c));
  const cover = useStorageUrl(withImage ? firstContentMediaPath(withImage) : null);
  return (
    <View
      className={`h-[58px] items-center justify-between overflow-hidden rounded-xl bg-surface-secondary py-1.5 ${
        isSelected ? "border-2 border-accent" : ""
      } ${out ? "opacity-35" : ""}`}
    >
      {cover ? (
        <>
          <Image source={{ uri: cover }} resizeMode="cover" style={StyleSheet.absoluteFill} />
          <View style={StyleSheet.absoluteFill} className="bg-black/40" />
        </>
      ) : null}
      <View className={`h-6 w-6 items-center justify-center rounded-full ${isToday ? "bg-accent" : ""}`}>
        <Text
          className={`text-[11.5px] font-semibold ${
            isToday ? "text-accent-foreground" : cover ? "text-white" : "text-foreground"
          }`}
        >
          {Number(day.slice(8, 10))}
        </Text>
      </View>
      <View className="flex-row flex-wrap justify-center gap-0.5 px-1">
        {list.slice(0, 4).map((c) => (
          <View
            key={c.id}
            style={{ backgroundColor: CHANNEL_META[c.channel || ""]?.color || "#00b8d4" }}
            className={`h-1.5 w-1.5 rounded-full ${cover ? "border border-white/70" : ""}`}
          />
        ))}
      </View>
    </View>
  );
}

function PieceRow({ item }: { item: PortalContent }): JSX.Element {
  const { openOverlay } = usePortal();
  const chColor = CHANNEL_META[item.channel || ""]?.color || "#00b8d4";
  const st = CONTENT_STATUS_META[item.status] || { label: item.status, tone: "default" as const };
  const channels = item.channels?.length ? item.channels : item.channel ? [item.channel] : [];
  const thumbUrl = useStorageUrl(firstContentMediaPath(item));
  const assetCount = Array.isArray(item.assets) ? item.assets.length : item.image_url ? 1 : 0;

  return (
    <ScalePressable
      onPress={() => openOverlay({ type: "pieza", id: item.id })}
      scaleTo={0.98}
      className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface p-3"
    >
      {thumbUrl ? (
        <View className="relative h-11 w-11 overflow-hidden rounded-xl bg-surface-secondary">
          <Image source={{ uri: thumbUrl }} resizeMode="cover" style={{ width: 44, height: 44 }} />
          {assetCount > 1 ? (
            <View className="absolute bottom-0.5 right-0.5 rounded-md bg-black/70 px-1 py-[1px]">
              <Text className="text-[9px] font-bold text-white">+{assetCount - 1}</Text>
            </View>
          ) : null}
        </View>
      ) : (
        <Bubble icon={channelIcon(item.channel)} color={chColor} size={40} />
      )}
      <View className="min-w-0 flex-1">
        <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
          {item.title}
        </Text>
        <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={1}>
          {[
            item.time?.slice(0, 5),
            contentFormatLabel(item.format) || "Post",
            channels.map((ch) => CHANNEL_META[ch]?.label || ch).join(", "),
          ]
            .filter(Boolean)
            .join(" · ")}
        </Text>
      </View>
      <Tone label={st.label} tone={st.tone} />
    </ScalePressable>
  );
}

const NEXT_LEAD_STAGE: Record<string, { next: string; label: string }> = {
  nuevo: { next: "contactado", label: "Contactado" },
  contactado: { next: "calificado", label: "Calificado" },
  calificado: { next: "propuesta", label: "Propuesta" },
  propuesta: { next: "ganado", label: "Ganado" },
};

export default function MarketingScreen(): JSX.Element {
  const { topPadding, scrollRef } = useHideOnScroll("marketing");
  const { data, refreshing, offline, pendingOutbox, refresh, studio, can, openOverlay, saveLead } = usePortal();
  const { toast } = useToast();

  const [tab, setTab] = useState("calendario");
  const [calView, setCalView] = useState<"dia" | "semana" | "mes">("mes");
  const [anchor, setAnchor] = useState(todayIso());
  const [monthScope, setMonthScope] = useState<"all" | "day">("all");
  const [weekScope, setWeekScope] = useState<"day" | "all">("all");
  const [calFilter, setCalFilter] = useState<string>("todas");
  const [metricIdx, setMetricIdx] = useState(0);
  const [sharing, setSharing] = useState(false);
  const [leadStageFilter, setLeadStageFilter] = useState("todos");
  const [leadSourceFilter, setLeadSourceFilter] = useState("todos");
  const [leadQuery, setLeadQuery] = useState("");

  const accent = useThemeColor("accent");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");

  const ym = anchor.slice(0, 7);
  const rawContent = useMemo(
    () =>
      [...(data?.content ?? [])].sort((a, b) =>
        `${a.date || ""}${a.time || ""}`.localeCompare(`${b.date || ""}${b.time || ""}`)
      ),
    [data?.content]
  );
  const pendingApprovalItems = useMemo(
    () => rawContent.filter((c) => c.status === "review" && !c.client_verdict),
    [rawContent]
  );
  const pendingApprovalCount = pendingApprovalItems.length;
  const allContent = useMemo(() => {
    if (calFilter === "todas") return rawContent;
    if (calFilter === "review")
      return rawContent.filter((c) => c.status === "review" && !c.client_verdict);
    return rawContent.filter((c) => {
      const chs = c.channels?.length ? c.channels : c.channel ? [c.channel] : [];
      return chs.includes(calFilter);
    });
  }, [rawContent, calFilter]);
  const monthItems = useMemo(
    () => allContent.filter((c) => (c.date || "").slice(0, 7) === ym),
    [allContent, ym]
  );
  const byDay = (day: string) => allContent.filter((c) => (c.date || "").slice(0, 10) === day);

  const monday = mondayOfIso(anchor);
  const weekDays = useMemo(
    () => Array.from({ length: 7 }, (_, i) => addDaysIso(monday, i)),
    [monday]
  );
  const weekItems = useMemo(
    () => allContent.filter((c) => weekDays.includes((c.date || "").slice(0, 10))),
    [allContent, weekDays]
  );

  const monthCells = useMemo(() => {
    const start = mondayOfIso(`${ym}-01`);
    return Array.from({ length: 42 }, (_, i) => addDaysIso(start, i)).filter(
      (d, i) => i < 35 || d.slice(0, 7) === ym
    );
  }, [ym]);

  const funnelTotal = Math.max(1, monthItems.filter((c) => c.funnel).length);

  function stepCalendar(dir: -1 | 1): void {
    if (calView === "mes") setAnchor(`${shiftMonthYm(ym, dir)}-01`);
    else if (calView === "semana") setAnchor(addDaysIso(anchor, dir * 7));
    else setAnchor(addDaysIso(anchor, dir));
  }

  const calTitle =
    calView === "mes"
      ? formatMonthFull(ym)
      : calView === "semana"
        ? `Semana del ${formatWeekDay(monday)}`
        : formatFullDay(anchor);

  // Rendimiento
  const metrics = useMemo(
    () =>
      [...(data?.metrics ?? [])]
        .filter((m) => m.channel === "total")
        .sort((a, b) => b.month.localeCompare(a.month)),
    [data?.metrics]
  );
  const safeMetricIdx = Math.min(metricIdx, Math.max(0, metrics.length - 1));
  const nowM = metrics[safeMetricIdx];
  const prevM = metrics[safeMetricIdx + 1];
  const sixM = useMemo(() => metrics.slice(0, 6).reverse(), [metrics]);
  const delta = (a?: number | null, b?: number | null) => (b && b > 0 ? ((a || 0) - b) / b : null);

  const channelRows = useMemo(() => {
    if (!nowM) return [];
    return (data?.metrics ?? [])
      .filter((m) => m.month === nowM.month && m.channel !== "total")
      .sort((a, b) => (b.reach || 0) - (a.reach || 0));
  }, [data?.metrics, nowM]);

  const channelParts = useMemo(
    () =>
      channelRows
        .filter((m) => (m.reach || 0) > 0)
        .map((m) => ({
          key: m.channel,
          label: CHANNEL_META[m.channel]?.label || m.channel,
          value: m.reach || 0,
          color: CHANNEL_META[m.channel]?.color || "#00b8d4",
        })),
    [channelRows]
  );

  const logoUrl = useStorageUrl(data?.client.logo_url);
  const engagementRate = nowM && nowM.reach ? ((nowM.engagement || 0) / nowM.reach) * 100 : 0;
  const ctrRate = nowM && nowM.impressions ? ((nowM.clicks || 0) / nowM.impressions) * 100 : 0;
  const leadConvRate = nowM && nowM.clicks ? ((nowM.leads || 0) / nowM.clicks) * 100 : 0;

  // Leads
  const allLeads = useMemo(
    () => [...(data?.leads ?? [])].sort((a, b) => (b.date || "").localeCompare(a.date || "")),
    [data?.leads]
  );
  const filteredLeads = useMemo(() => {
    const q = foldText(leadQuery.trim());
    return allLeads.filter((l) => {
      if (leadStageFilter !== "todos" && l.stage !== leadStageFilter) return false;
      if (leadSourceFilter !== "todos" && (l.source || "otro") !== leadSourceFilter) return false;
      if (!q) return true;
      return foldText(
        `${l.name} ${l.contact || ""} ${l.campaign || ""} ${l.source || ""} ${l.notes || ""}`
      ).includes(q);
    });
  }, [allLeads, leadStageFilter, leadSourceFilter, leadQuery]);

  const won = allLeads.filter((l) => l.stage === "ganado");
  const closed = allLeads.filter((l) => l.stage === "ganado" || l.stage === "perdido");
  const wonValue = won.reduce((s, l) => s + (l.value || 0), 0);
  const activeValue = allLeads
    .filter((l) => l.stage !== "perdido")
    .reduce((s, l) => s + (l.value || 0), 0);

  const sourcesSummary = useMemo(() => {
    const map = new Map<string, number>();
    for (const l of allLeads) {
      const k = l.source || "otro";
      map.set(k, (map.get(k) || 0) + 1);
    }
    return Array.from(map.entries()).sort((a, b) => b[1] - a[1]);
  }, [allLeads]);

  const segItems = [
    ...(can("content.view") ? [{ id: "calendario", label: "Calendario" }] : []),
    ...(can("metrics.view") ? [{ id: "rendimiento", label: "Rendimiento" }] : []),
    ...(can("leads.view") ? [{ id: "leads", label: `Leads · ${allLeads.length}` }] : []),
  ];
  const activeTab = segItems.some((s) => s.id === tab) ? tab : (segItems[0]?.id ?? "");
  const canProposeContent = studio || can("content.propose");
  const canApproveContent = can("content.approve");
  const canAddLead = can("leads.add");
  const canEditLead = can("leads.edit");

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
            title="Marketing"
            description="Calendario de publicaciones, resultados y embudo de leads."
            actions={
              activeTab === "leads" ? (
                canAddLead ? (
                  <PillButton
                    label="Lead"
                    icon="add"
                    size="sm"
                    onPress={() => openOverlay({ type: "crear", kind: "lead", lead: null })}
                  />
                ) : undefined
              ) : activeTab === "rendimiento" ? (
                studio ? (
                  <PillButton
                    label="Cifras"
                    icon="arrow-up-outline"
                    size="sm"
                    variant="secondary"
                    onPress={() => openOverlay({ type: "metricas" })}
                  />
                ) : undefined
              ) : activeTab === "calendario" && canProposeContent ? (
                <View className="flex-row items-center gap-1.5">
                  {studio ? (
                    <PillButton
                      label="Importar"
                      icon="sparkles-outline"
                      size="sm"
                      variant="secondary"
                      onPress={() => openOverlay({ type: "importar-calendario" })}
                    />
                  ) : null}
                  <PillButton
                    label={studio ? "Añadir" : "Proponer"}
                    icon="add"
                    size="sm"
                    variant={studio ? "primary" : "secondary"}
                    onPress={() => openOverlay({ type: "crear", kind: "content", date: anchor })}
                  />
                </View>
              ) : undefined
            }
          />

          <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

          {segItems.length > 1 ? (
            <Segment items={segItems} value={activeTab} onChange={setTab} />
          ) : null}

          {segItems.length === 0 ? (
            <Widget>
              <EmptyCard
                icon="bar-chart-outline"
                title="Sección no habilitada"
                description="Esta sección no está activa para tu perfil en el portal."
              />
            </Widget>
          ) : null}

          {activeTab === "calendario" ? (
            <Animated.View key="tab-cal" entering={FadeInDown.duration(180)} className="gap-3.5">
              {!studio && canApproveContent && pendingApprovalCount > 0 ? (
                <ScalePressable
                  onPress={() => openOverlay({ type: "pieza", id: pendingApprovalItems[0].id })}
                  scaleTo={0.98}
                  style={{
                    backgroundColor: hexWithAlpha(accent, 0.12),
                    borderColor: hexWithAlpha(accent, 0.35),
                  }}
                  className="flex-row items-center gap-3 rounded-[22px] border px-3.5 py-3"
                >
                  <Bubble icon="sparkles-outline" color={accent} size={38} />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-bold text-foreground">
                      {pendingApprovalCount === 1
                        ? "1 pieza lista para aprobar"
                        : `${pendingApprovalCount} piezas listas para aprobar`}
                    </Text>
                    <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={1}>
                      Revísalas seguidas sin salir: «{pendingApprovalItems[0].title}»
                    </Text>
                  </View>
                  <View className="flex-row items-center gap-1 rounded-full bg-accent px-3 py-1.5">
                    <Text className="text-[11.5px] font-bold text-accent-foreground">Revisar</Text>
                    <PortalIcon name="arrow-right" size={12} color="#050a0e" />
                  </View>
                </ScalePressable>
              ) : null}

              <HorizontalScrollShadow surface="background" size={24}>
                <View className="flex-row gap-1.5">
                  <TagPill
                    label={`Todas · ${rawContent.length}`}
                    active={calFilter === "todas"}
                    onPress={() => setCalFilter("todas")}
                  />
                  {pendingApprovalCount > 0 ? (
                    <TagPill
                      label={`Por aprobar · ${pendingApprovalCount}`}
                      active={calFilter === "review"}
                      onPress={() => setCalFilter("review")}
                    />
                  ) : null}
                  {(["instagram", "tiktok", "facebook", "youtube", "linkedin"] as const).map(
                    (net) => {
                      const n = rawContent.filter((c) => {
                        const chs = c.channels?.length ? c.channels : c.channel ? [c.channel] : [];
                        return chs.includes(net);
                      }).length;
                      if (!n && calFilter !== net) return null;
                      return (
                        <TagPill
                          key={net}
                          label={`${CHANNEL_META[net]?.label || net} · ${n}`}
                          active={calFilter === net}
                          onPress={() => setCalFilter(net)}
                        />
                      );
                    }
                  )}
                </View>
              </HorizontalScrollShadow>

              <Widget
                title={calTitle}
                action={
                  <View className="flex-row items-center gap-1">
                    <ScalePressable
                      onPress={() => stepCalendar(-1)}
                      scaleTo={0.95}
                      className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
                    >
                      <PortalIcon name="chevron-left" size={15} color={fg} />
                    </ScalePressable>
                    <ScalePressable
                      onPress={() => setAnchor(todayIso())}
                      scaleTo={0.96}
                      className="rounded-full px-2.5 py-1"
                    >
                      <Text className="text-[12px] font-semibold text-foreground">Hoy</Text>
                    </ScalePressable>
                    <ScalePressable
                      onPress={() => stepCalendar(1)}
                      scaleTo={0.95}
                      className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
                    >
                      <PortalIcon name="chevron-right" size={15} color={fg} />
                    </ScalePressable>
                  </View>
                }
              >
                <View className="gap-3">
                  <View className="flex-row items-center justify-between gap-2">
                    <View className="w-[216px]">
                      <Segment
                        items={[
                          { id: "dia", label: "Día" },
                          { id: "semana", label: "Semana" },
                          { id: "mes", label: "Mes" },
                        ]}
                        value={calView}
                        onChange={(v) => setCalView(v as "dia" | "semana" | "mes")}
                      />
                    </View>
                    <Text className="text-[12px] text-muted">
                      {calView === "semana"
                        ? `${weekItems.length} sem.`
                        : `${monthItems.length} ${monthItems.length === 1 ? "pieza" : "piezas"}`}
                    </Text>
                  </View>

                  {calView === "mes" ? (
                    <View className="gap-1.5">
                      <View className="flex-row">
                        {WEEK_LETTERS.map((l) => (
                          <Text
                            key={l}
                            className="flex-1 text-center text-[11px] font-semibold text-muted"
                          >
                            {l}
                          </Text>
                        ))}
                      </View>
                      <View className="flex-row flex-wrap">
                        {monthCells.map((day) => {
                          const list = byDay(day);
                          const out = day.slice(0, 7) !== ym;
                          const isToday = day === todayIso();
                          const isSelected = day === anchor;
                          return (
                            <Pressable
                              key={day}
                              onPress={() => {
                                setAnchor(day);
                                setMonthScope("day");
                              }}
                              style={{ width: "14.285%" }}
                              className="p-0.5"
                            >
                              <DayCell
                                day={day}
                                list={list}
                                isToday={isToday}
                                isSelected={isSelected}
                                out={out}
                              />
                            </Pressable>
                          );
                        })}
                      </View>

                      <View className="mt-2 flex-row flex-wrap items-center gap-1.5">
                        <TagPill
                          label={`Todo el mes (${monthItems.length})`}
                          active={monthScope === "all"}
                          onPress={() => setMonthScope("all")}
                        />
                        <TagPill
                          label={`${formatWeekDay(anchor)} (${byDay(anchor).length})`}
                          active={monthScope === "day"}
                          onPress={() => setMonthScope("day")}
                        />
                      </View>

                      {monthScope === "day" ? (
                        byDay(anchor).length > 0 ? (
                          <View className="mt-1 gap-2">
                            {byDay(anchor).map((c) => (
                              <PieceRow key={c.id} item={c} />
                            ))}
                          </View>
                        ) : (
                          <EmptyCard
                            icon="calendar-outline"
                            title={`Sin piezas el ${formatWeekDay(anchor)}`}
                            description="Toca otro día del mes o programa una publicación."
                            action={
                              canProposeContent ? (
                                <PillButton
                                  label={studio ? "Añadir para este día" : "Proponer para este día"}
                                  icon="add"
                                  size="sm"
                                  onPress={() =>
                                    openOverlay({ type: "crear", kind: "content", date: anchor })
                                  }
                                />
                              ) : undefined
                            }
                          />
                        )
                      ) : monthItems.length > 0 ? (
                        <View className="mt-1 gap-2">
                          {monthItems.map((c) => (
                            <PieceRow key={c.id} item={c} />
                          ))}
                        </View>
                      ) : (
                        <EmptyCard
                          icon="calendar-outline"
                          title="Sin piezas en este mes"
                          description={
                            calFilter !== "todas"
                              ? "Prueba quitando el filtro activo arriba."
                              : "Añade una publicación para empezar el calendario."
                          }
                        />
                      )}
                    </View>
                  ) : null}

                  {calView === "semana" ? (
                    <View className="gap-3">
                      {/* Cuadrilla visual de 7 columnas (L–D) con estado y piezas por día */}
                      <View className="flex-row gap-1">
                        {weekDays.map((day, idx) => {
                          const list = byDay(day);
                          const isToday = day === todayIso();
                          const isSelected = day === anchor;
                          return (
                            <View key={day} className="flex-1">
                              <ScalePressable
                                onPress={() => {
                                  setAnchor(day);
                                  setWeekScope("day");
                                }}
                                scaleTo={0.96}
                                style={
                                  isSelected
                                    ? {
                                        borderColor: accent,
                                        backgroundColor: hexWithAlpha(accent, 0.14),
                                      }
                                    : undefined
                                }
                                className={`min-h-[82px] items-center justify-between rounded-2xl border py-2 ${
                                  isSelected ? "" : "border-border bg-surface-secondary"
                                }`}
                              >
                                <Text
                                  className={`text-[10.5px] font-semibold ${
                                    isSelected ? "text-accent" : "text-muted"
                                  }`}
                                >
                                  {WEEK_LETTERS[idx]}
                                </Text>

                                <View
                                  className={`h-7 w-7 items-center justify-center rounded-full ${
                                    isToday ? "bg-accent" : ""
                                  }`}
                                >
                                  <Text
                                    className={`text-[13px] font-bold ${
                                      isToday ? "text-accent-foreground" : "text-foreground"
                                    }`}
                                  >
                                    {Number(day.slice(8, 10))}
                                  </Text>
                                </View>

                                <View className="h-4 items-center justify-center">
                                  {list.length > 0 ? (
                                    <View className="flex-row items-center gap-0.5">
                                      {list.slice(0, 3).map((c) => (
                                        <View
                                          key={c.id}
                                          style={{
                                            backgroundColor:
                                              CHANNEL_META[c.channel || ""]?.color || "#00b8d4",
                                          }}
                                          className="h-1.5 w-1.5 rounded-full"
                                        />
                                      ))}
                                    </View>
                                  ) : (
                                    <Text className="text-[10px] text-muted">·</Text>
                                  )}
                                </View>
                              </ScalePressable>
                            </View>
                          );
                        })}
                      </View>

                      <View className="flex-row items-center justify-between gap-2">
                        <View className="flex-row gap-1.5">
                          <TagPill
                            label={`Toda la semana (${weekItems.length})`}
                            active={weekScope === "all"}
                            onPress={() => setWeekScope("all")}
                          />
                          <TagPill
                            label={`${formatWeekDay(anchor)} (${byDay(anchor).length})`}
                            active={weekScope === "day"}
                            onPress={() => setWeekScope("day")}
                          />
                        </View>
                      </View>

                      {weekScope === "day" ? (
                        byDay(anchor).length > 0 ? (
                          <View className="gap-2">
                            {byDay(anchor).map((c) => (
                              <PieceRow key={c.id} item={c} />
                            ))}
                          </View>
                        ) : (
                          <EmptyCard
                            icon="calendar-outline"
                            title={`Sin piezas el ${formatWeekDay(anchor)}`}
                            description="Toca otro día de la cuadrilla o programa una publicación."
                            action={
                              canProposeContent ? (
                                <PillButton
                                  label={studio ? "Añadir para este día" : "Proponer para este día"}
                                  icon="add"
                                  size="sm"
                                  onPress={() =>
                                    openOverlay({ type: "crear", kind: "content", date: anchor })
                                  }
                                />
                              ) : undefined
                            }
                          />
                        )
                      ) : weekItems.length === 0 ? (
                        <EmptyCard
                          icon="calendar-outline"
                          title="Semana despejada"
                          description="No hay publicaciones programadas en estos 7 días."
                        />
                      ) : (
                        <View className="gap-2.5">
                          {weekDays.map((day) => {
                            const list = byDay(day);
                            if (!list.length) return null;
                            return (
                              <View key={day} className="gap-1.5">
                                <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                                  {formatWeekDay(day)}
                                </Text>
                                {list.map((c) => (
                                  <PieceRow key={c.id} item={c} />
                                ))}
                              </View>
                            );
                          })}
                        </View>
                      )}
                    </View>
                  ) : null}

                  {calView === "dia" ? (
                    byDay(anchor).length ? (
                      <View className="gap-2">
                        {byDay(anchor).map((c) => (
                          <PieceRow key={c.id} item={c} />
                        ))}
                      </View>
                    ) : (
                      <EmptyCard
                        icon="calendar-outline"
                        title="Nada este día"
                        description="Cambia a Semana o Mes, o añade una nueva publicación."
                        action={
                          canProposeContent ? (
                            <PillButton
                              label={studio ? "Añadir publicación" : "Proponer publicación"}
                              icon="add"
                              size="sm"
                              onPress={() =>
                                openOverlay({ type: "crear", kind: "content", date: anchor })
                              }
                            />
                          ) : undefined
                        }
                      />
                    )
                  ) : null}
                </View>
              </Widget>

              {calView === "mes" && monthItems.some((c) => c.funnel) ? (
                <Widget
                  title="Equilibrio del mes"
                  description="Distribución por objetivo de contenido"
                >
                  <View className="flex-row flex-wrap gap-3">
                    {Object.entries(FUNNEL_META).map(([k, meta]) => {
                      const count = monthItems.filter((c) => c.funnel === k).length;
                      const pct = Math.round((count / funnelTotal) * 100);
                      return (
                        <View key={k} className="min-w-[45%] flex-1 gap-1.5">
                          <View className="flex-row justify-between">
                            <Text className="text-[12px] font-medium text-foreground">
                              {meta.label}
                            </Text>
                            <Text className="text-[12px] font-semibold text-muted">{count}</Text>
                          </View>
                          <View className="h-2 overflow-hidden rounded-full bg-default">
                            <View
                              style={{ width: `${pct}%`, backgroundColor: meta.color }}
                              className="h-full rounded-full"
                            />
                          </View>
                        </View>
                      );
                    })}
                  </View>
                </Widget>
              ) : null}
            </Animated.View>
          ) : null}

          {activeTab === "rendimiento" ? (
            <Animated.View key="tab-rend" entering={FadeInDown.duration(200)} className="gap-3.5">
              {!nowM ? (
                <Widget>
                  <EmptyCard
                    icon="bar-chart-outline"
                    title="Todavía no hay resultados"
                    description="El estudio carga las cifras del mes al cerrarlo."
                    action={
                      studio ? (
                        <PillButton
                          label="Subir cifras del mes"
                          icon="arrow-up-outline"
                          size="sm"
                          onPress={() => openOverlay({ type: "metricas" })}
                        />
                      ) : undefined
                    }
                  />
                </Widget>
              ) : (
                <>
                  <Widget
                    title={formatMonthFull(nowM.month)}
                    description={prevM ? "Comparado con el mes anterior" : "Resumen del mes"}
                    action={
                      <View className="flex-row items-center gap-1">
                        <PillButton label="Compartir" icon="arrow-shape-turn-up-right" size="sm" variant="secondary" onPress={() => setSharing(true)} />
                        {metrics.length > 1 ? (
                        <>
                          <ScalePressable
                            disabled={safeMetricIdx >= metrics.length - 1}
                            onPress={() => setMetricIdx((i) => Math.min(metrics.length - 1, i + 1))}
                            scaleTo={0.95}
                            className={`h-8 w-8 items-center justify-center rounded-full bg-surface-secondary ${
                              safeMetricIdx >= metrics.length - 1 ? "opacity-35" : ""
                            }`}
                          >
                            <PortalIcon name="chevron-left" size={14} color={fg} />
                          </ScalePressable>
                          <ScalePressable
                            disabled={safeMetricIdx <= 0}
                            onPress={() => setMetricIdx((i) => Math.max(0, i - 1))}
                            scaleTo={0.95}
                            className={`h-8 w-8 items-center justify-center rounded-full bg-surface-secondary ${
                              safeMetricIdx <= 0 ? "opacity-35" : ""
                            }`}
                          >
                            <PortalIcon name="chevron-right" size={14} color={fg} />
                          </ScalePressable>
                        </>
                        ) : null}
                      </View>
                    }
                  >
                    <KpiGrid
                      items={[
                        {
                          label: "Alcance",
                          value: formatCompact(nowM.reach),
                          delta: delta(nowM.reach, prevM?.reach),
                          trend: sixM.map((m) => m.reach || 0),
                          tone: "accent",
                        },
                        {
                          label: "Seguidores",
                          value: formatCompact(nowM.followers),
                          delta: delta(nowM.followers, prevM?.followers),
                          trend: sixM.map((m) => m.followers || 0),
                        },
                        {
                          label: "Leads",
                          value: nowM.leads ?? 0,
                          delta: delta(nowM.leads, prevM?.leads),
                          trend: sixM.map((m) => m.leads || 0),
                          tone: "success",
                        },
                        {
                          label: "Ventas",
                          value: formatMoney(nowM.sales),
                          delta: delta(nowM.sales, prevM?.sales),
                          trend: sixM.map((m) => m.sales || 0),
                        },
                      ]}
                    />
                  </Widget>

                  <Widget
                    title="Alcance e interacciones"
                    description="Toca cualquier barra para ver cifras exactas"
                  >
                    <MiniBarChart
                      data={sixM.map((m) => ({
                        label: formatMonthShort(m.month),
                        value: m.reach || 0,
                        secondary: m.engagement || 0,
                      }))}
                      color="#0097b2"
                      secondaryColor="#8e8e93"
                      primaryLabel="Alcance"
                      secondaryLabel="Interac."
                    />
                  </Widget>

                  {channelParts.length > 0 ? (
                    <Widget title="Alcance por red" description={formatMonthFull(nowM.month)}>
                      <View className="gap-4">
                        <DonutChartSvg parts={channelParts} totalLabel="Alcance" />
                        {channelRows.length > 0 ? (
                          <View className="gap-2 border-t border-border pt-3">
                            <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                              Comparativa por red
                            </Text>
                            {channelRows.map((ch) => {
                              const meta = CHANNEL_META[ch.channel] || {
                                label: ch.channel,
                                color: accent,
                              };
                              const chEng = ch.reach
                                ? (((ch.engagement || 0) / ch.reach) * 100).toFixed(1)
                                : null;
                              return (
                                <View
                                  key={ch.channel}
                                  className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
                                >
                                  <Bubble icon={channelIcon(ch.channel)} color={meta.color} size={34} />
                                  <View className="min-w-0 flex-1">
                                    <Text className="text-[13px] font-semibold text-foreground">
                                      {meta.label}
                                    </Text>
                                    <Text className="text-[11px] text-muted">
                                      {[
                                        chEng ? `${chEng}% eng.` : null,
                                        ch.clicks ? `${formatCompact(ch.clicks)} clics` : null,
                                        ch.leads ? `${ch.leads} leads` : null,
                                      ]
                                        .filter(Boolean)
                                        .join(" · ") || "Actividad registrada"}
                                    </Text>
                                  </View>
                                  <View className="items-end">
                                    <Text className="text-[13.5px] font-bold text-foreground">
                                      {formatCompact(ch.reach)}
                                    </Text>
                                    <Text className="text-[10.5px] text-muted">alcance</Text>
                                  </View>
                                </View>
                              );
                            })}
                          </View>
                        ) : null}
                      </View>
                    </Widget>
                  ) : null}

                  <Widget
                    title="Embudo de conversión"
                    description={`Engagement ${engagementRate.toFixed(1)}% · CTR ${ctrRate.toFixed(1)}% · Clic→Lead ${leadConvRate.toFixed(1)}%`}
                  >
                    <View className="gap-2.5">
                      {[
                        {
                          label: "Impresiones",
                          value: nowM.impressions || (nowM.reach || 0) * 2,
                          color: "#387aff",
                        },
                        { label: "Alcance", value: nowM.reach || 0, color: "#00b8d4" },
                        { label: "Interacciones", value: nowM.engagement || 0, color: "#9c27b0" },
                        {
                          label: "Clics al perfil / web",
                          value: nowM.clicks || 0,
                          color: "#ff9800",
                        },
                        { label: "Leads generados", value: nowM.leads || 0, color: "#34c759" },
                      ].map((step, idx, arr) => {
                        const base = Math.max(1, arr[0].value);
                        const pct = Math.max(6, Math.round((step.value / base) * 100));
                        return (
                          <View key={step.label} className="gap-1">
                            <View className="flex-row items-center justify-between">
                              <Text className="text-[12px] font-medium text-foreground">
                                {idx + 1}. {step.label}
                              </Text>
                              <Text className="text-[12px] font-bold text-foreground">
                                {formatCompact(step.value)}
                              </Text>
                            </View>
                            <View className="h-2 overflow-hidden rounded-full bg-default">
                              <View
                                style={{ width: `${pct}%`, backgroundColor: step.color }}
                                className="h-full rounded-full"
                              />
                            </View>
                          </View>
                        );
                      })}
                    </View>
                  </Widget>

                  <Widget title="Leads por mes" description="Evolución de los últimos 6 meses">
                    <MiniBarChart
                      data={sixM.map((m) => ({
                        label: formatMonthShort(m.month),
                        value: m.leads || 0,
                      }))}
                      color="#34c759"
                      primaryLabel="Leads"
                    />
                  </Widget>

                  <Widget title="Eficiencia y detalle">
                    <KpiGrid
                      items={[
                        {
                          label: "Interacciones",
                          value: formatCompact(nowM.engagement),
                          delta: delta(nowM.engagement, prevM?.engagement),
                        },
                        {
                          label: "Clics",
                          value: formatCompact(nowM.clicks),
                          delta: delta(nowM.clicks, prevM?.clicks),
                        },
                        {
                          label: "Publicaciones",
                          value: nowM.posts ?? 0,
                          sub: nowM.new_followers ? `+${nowM.new_followers} seg.` : undefined,
                        },
                        {
                          label: "Coste por lead",
                          value: nowM.leads ? formatMoney((nowM.spend || 0) / nowM.leads) : "—",
                          sub: `Inversión: ${formatMoney(nowM.spend)}`,
                          tone: "accent",
                        },
                      ]}
                    />
                  </Widget>
                </>
              )}
            </Animated.View>
          ) : null}

          {activeTab === "leads" ? (
            <Animated.View key="tab-leads" entering={FadeInDown.duration(200)} className="gap-3.5">
              <Widget
                title="Resumen de leads"
                action={
                  canAddLead ? (
                    <PillButton
                      label="Nuevo lead"
                      icon="add"
                      size="sm"
                      variant="secondary"
                      onPress={() => openOverlay({ type: "crear", kind: "lead", lead: null })}
                    />
                  ) : undefined
                }
              >
                <KpiGrid
                  items={[
                    { label: "Total leads", value: allLeads.length, sub: "Registrados" },
                    {
                      label: "Ganados",
                      value: won.length,
                      sub: wonValue ? formatMoney(wonValue) : "Cerrados con éxito",
                      tone: won.length ? "success" : "default",
                    },
                    {
                      label: "Conversión",
                      value: closed.length
                        ? `${Math.round((won.length / closed.length) * 100)}%`
                        : "—",
                      sub: closed.length ? `De ${closed.length} cerrados` : "Sin cerrados aún",
                    },
                    {
                      label: "Valor activo",
                      value: formatMoney(activeValue),
                      sub: `${allLeads.length - closed.length} en curso`,
                      tone: "accent",
                    },
                  ]}
                />
              </Widget>

              {allLeads.length > 0 ? (
                <Widget
                  title="Embudo por etapa"
                  description="Toca una etapa para filtrar el listado"
                >
                  <View className="gap-3">
                    <View className="h-3 flex-row overflow-hidden rounded-full bg-default">
                      {Object.keys(LEAD_STAGE_META).map((stage) => {
                        const n = allLeads.filter((l) => l.stage === stage).length;
                        if (!n) return null;
                        return (
                          <View
                            key={stage}
                            style={{
                              flex: n,
                              backgroundColor: STAGE_HEX[stage] || "#8e8e93",
                            }}
                          />
                        );
                      })}
                    </View>

                    <View className="flex-row flex-wrap gap-1.5">
                      <TagPill
                        label={`Todos · ${allLeads.length}`}
                        active={leadStageFilter === "todos"}
                        onPress={() => setLeadStageFilter("todos")}
                      />
                      {Object.entries(LEAD_STAGE_META).map(([k, meta]) => {
                        const n = allLeads.filter((l) => l.stage === k).length;
                        if (!n && leadStageFilter !== k) return null;
                        return (
                          <TagPill
                            key={k}
                            label={`${meta.label} · ${n}`}
                            active={leadStageFilter === k}
                            onPress={() => setLeadStageFilter(k)}
                          />
                        );
                      })}
                    </View>

                    {sourcesSummary.length > 0 ? (
                      <View className="border-t border-border pt-2.5">
                        <Text className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                          Origen de contactos (toca para filtrar)
                        </Text>
                        <View className="flex-row flex-wrap gap-2">
                          {sourcesSummary.map(([src, n]) => {
                            const active = leadSourceFilter === src;
                            const chCol = CHANNEL_META[src]?.color || accent;
                            return (
                              <ScalePressable
                                key={src}
                                onPress={() =>
                                  setLeadSourceFilter((cur) => (cur === src ? "todos" : src))
                                }
                                scaleTo={0.96}
                                style={
                                  active
                                    ? {
                                        backgroundColor: hexWithAlpha(chCol, 0.16),
                                        borderColor: hexWithAlpha(chCol, 0.45),
                                      }
                                    : undefined
                                }
                                className={`flex-row items-center gap-1.5 rounded-full border px-2.5 py-1 ${
                                  active ? "" : "border-transparent bg-surface-secondary"
                                }`}
                              >
                                <PortalIcon
                                  name={sourceIcon(src)}
                                  size={12}
                                  color={active ? chCol : CHANNEL_META[src]?.color || muted}
                                />
                                <Text
                                  style={active ? { color: chCol } : undefined}
                                  className={`text-[11.5px] font-semibold ${
                                    active ? "" : "text-foreground"
                                  }`}
                                >
                                  {CHANNEL_META[src]?.label || src} · {n}
                                </Text>
                              </ScalePressable>
                            );
                          })}
                        </View>
                      </View>
                    ) : null}
                  </View>
                </Widget>
              ) : null}

              {allLeads.length > 0 ? (
                <SearchBar
                  value={leadQuery}
                  onChangeText={setLeadQuery}
                  placeholder="Buscar lead por nombre, campaña o canal…"
                />
              ) : null}

              {filteredLeads.length === 0 ? (
                <Widget>
                  <EmptyCard
                    icon="people-outline"
                    title={allLeads.length ? "Sin coincidencias" : "Todavía no hay leads"}
                    description={
                      allLeads.length
                        ? "Cambia de etapa, canal o borra el texto del buscador."
                        : "Las personas interesadas que lleguen por tus redes aparecerán aquí."
                    }
                    action={
                      allLeads.length ? (
                        <PillButton
                          label="Limpiar filtros"
                          size="sm"
                          variant="secondary"
                          onPress={() => {
                            setLeadStageFilter("todos");
                            setLeadSourceFilter("todos");
                            setLeadQuery("");
                          }}
                        />
                      ) : undefined
                    }
                  />
                </Widget>
              ) : (
                <Widget
                  title="Listado"
                  description={
                    canEditLead
                      ? `${filteredLeads.length} ${filteredLeads.length === 1 ? "contacto" : "contactos"} · toca para editar o avanza de etapa`
                      : `${filteredLeads.length} ${filteredLeads.length === 1 ? "contacto" : "contactos"}`
                  }
                  flush
                >
                  <View className="gap-1.5">
                    {filteredLeads.map((l) => {
                      const st = LEAD_STAGE_META[l.stage] || {
                        label: l.stage,
                        tone: "default" as const,
                      };
                      const nextStep = NEXT_LEAD_STAGE[l.stage];
                      const contactAct = parseContactAction(l.contact);
                      return (
                        <View
                          key={l.id}
                          className="rounded-2xl border border-border bg-surface-secondary/50 p-2.5 gap-2"
                        >
                          <ScalePressable
                            disabled={!canEditLead}
                            onPress={() => openOverlay({ type: "crear", kind: "lead", lead: l })}
                            scaleTo={0.98}
                            className="flex-row items-center gap-3"
                          >
                            <Bubble
                              icon={sourceIcon(l.source)}
                              color={CHANNEL_META[l.source || ""]?.color || "#9c27b0"}
                              size={36}
                            />
                            <View className="min-w-0 flex-1">
                              <Text
                                className="text-[13.5px] font-semibold text-foreground"
                                numberOfLines={1}
                              >
                                {l.name}
                              </Text>
                              <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={1}>
                                {[
                                  CHANNEL_META[l.source || ""]?.label || l.source || "Otro",
                                  l.campaign,
                                  l.value ? formatMoney(l.value) : null,
                                  formatShortDate(l.date),
                                ]
                                  .filter(Boolean)
                                  .join(" · ")}
                              </Text>
                              {l.notes ? (
                                <Text className="mt-0.5 text-[11px] text-muted" numberOfLines={1}>
                                  {l.notes}
                                </Text>
                              ) : null}
                            </View>
                            <Tone label={st.label} tone={st.tone} />
                          </ScalePressable>

                          {contactAct || (nextStep && canEditLead) ? (
                            <View className="flex-row flex-wrap items-center justify-between gap-2 border-t border-border/70 pt-2">
                              {contactAct ? (
                                <ScalePressable
                                  onPress={() =>
                                    void openSafeContactUrl(contactAct.url)
                                  }
                                  scaleTo={0.96}
                                  className="flex-row items-center gap-1 rounded-full bg-surface px-2.5 py-1"
                                >
                                  <PortalIcon
                                    name={
                                      contactAct.kind === "whatsapp"
                                        ? "logo-whatsapp"
                                        : contactAct.kind === "instagram"
                                          ? "logo-instagram"
                                          : "envelope"
                                    }
                                    size={12}
                                    color={
                                      contactAct.kind === "whatsapp"
                                        ? "#34c759"
                                        : contactAct.kind === "instagram"
                                          ? "#e1306c"
                                          : accent
                                    }
                                  />
                                  <Text className="text-[11px] font-semibold text-foreground">
                                    {contactAct.label}
                                  </Text>
                                </ScalePressable>
                              ) : (
                                <Text className="text-[11px] text-muted" numberOfLines={1}>
                                  {l.contact || "Sin contacto"}
                                </Text>
                              )}

                              {nextStep && canEditLead ? (
                                <ScalePressable
                                  onPress={async () => {
                                    await saveLead({
                                      id: l.id,
                                      name: l.name,
                                      contact: l.contact || undefined,
                                      source: l.source || "instagram",
                                      stage: nextStep.next,
                                      value: l.value || undefined,
                                      date: l.date || undefined,
                                      campaign: l.campaign || undefined,
                                      notes: l.notes || undefined,
                                    });
                                    toast.show({
                                      label: `${l.name} → ${nextStep.label}`,
                                      variant: nextStep.next === "ganado" ? "success" : "default",
                                    });
                                  }}
                                  scaleTo={0.96}
                                  className="flex-row items-center gap-1 rounded-full bg-surface px-2.5 py-1"
                                >
                                  <Text className="text-[11px] font-semibold text-accent">
                                    Pasar a {nextStep.label}
                                  </Text>
                                  <PortalIcon name="arrow-right" size={11} color={accent} />
                                </ScalePressable>
                              ) : null}
                            </View>
                          ) : null}
                        </View>
                      );
                    })}
                  </View>
                </Widget>
              )}
            </Animated.View>
          ) : null}
        </ScrollView>
      </ScrollShadow>
      <CompartirHoja
        que={
          sharing && nowM && data
            ? { kind: "mes", mes: { now: nowM, prev: prevM, months: sixM, channels: channelParts }, brand: data.client.name, color: data.client.accent || "#00b8d4", logoUrl }
            : null
        }
        onClose={() => setSharing(false)}
      />
    </View>
  );
}
