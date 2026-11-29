import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import { FloatingTopBar } from "@/components/PortalChrome";
import {
  EmptyCard,
  KpiGrid,
  MiniBarChart,
  PageHeader,
  PillButton,
  Segment,
  Tone,
  Widget,
} from "@/components/PortalUI";
import {
  CHANNEL_META,
  CONTENT_STATUS_META,
  FUNNEL_META,
  LEAD_STAGE_META,
  addDaysIso,
  formatCompact,
  formatFullDay,
  formatMoney,
  formatMonthFull,
  formatMonthShort,
  formatShortDate,
  formatWeekDay,
  mondayOfIso,
  shiftMonthYm,
  todayIso,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalContent } from "@/lib/types";

const WEEK_LETTERS = ["L", "M", "X", "J", "V", "S", "D"];

function PieceRow({ item }: { item: PortalContent }): JSX.Element {
  const { openOverlay } = usePortal();
  const chColor = CHANNEL_META[item.channel || ""]?.color || "#00b8d4";
  const st = CONTENT_STATUS_META[item.status] || { label: item.status, tone: "default" as const };
  const channels = item.channels?.length ? item.channels : item.channel ? [item.channel] : [];

  return (
    <Pressable
      onPress={() => openOverlay({ type: "pieza", id: item.id })}
      className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface p-3 active:opacity-80"
    >
      <View style={{ backgroundColor: chColor }} className="h-9 w-1 rounded-full" />
      <View className="min-w-0 flex-1">
        <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
          {item.title}
        </Text>
        <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={1}>
          {[
            item.time?.slice(0, 5),
            item.format || "Post",
            channels.map((ch) => CHANNEL_META[ch]?.label || ch).join(", "),
          ]
            .filter(Boolean)
            .join(" · ")}
        </Text>
      </View>
      <Tone label={st.label} tone={st.tone} />
    </Pressable>
  );
}

export default function MarketingScreen(): JSX.Element {
  const { data, refreshing, refresh, studio, openOverlay } = usePortal();
  const [tab, setTab] = useState("calendario");
  const [calView, setCalView] = useState<"dia" | "semana" | "mes">("mes");
  const [anchor, setAnchor] = useState(todayIso());
  const accent = useThemeColor("accent");
  const fg = useThemeColor("foreground");

  const ym = anchor.slice(0, 7);
  const allContent = useMemo(
    () =>
      [...(data?.content ?? [])].sort((a, b) =>
        `${a.date || ""}${a.time || ""}`.localeCompare(`${b.date || ""}${b.time || ""}`),
      ),
    [data?.content],
  );
  const monthItems = useMemo(
    () => allContent.filter((c) => (c.date || "").slice(0, 7) === ym),
    [allContent, ym],
  );
  const byDay = (day: string) => allContent.filter((c) => (c.date || "").slice(0, 10) === day);

  const monday = mondayOfIso(anchor);
  const monthCells = useMemo(() => {
    const start = mondayOfIso(`${ym}-01`);
    return Array.from({ length: 42 }, (_, i) => addDaysIso(start, i)).filter(
      (d, i) => i < 35 || d.slice(0, 7) === ym,
    );
  }, [ym]);

  const funnelTotal = Math.max(1, monthItems.filter((c) => c.funnel).length);

  function stepCalendar(dir: -1 | 1): void {
    if (calView === "mes") {
      setAnchor(`${shiftMonthYm(ym, dir)}-01`);
    } else if (calView === "semana") {
      setAnchor(addDaysIso(anchor, dir * 7));
    } else {
      setAnchor(addDaysIso(anchor, dir));
    }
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
    [data?.metrics],
  );
  const nowM = metrics[0];
  const prevM = metrics[1];
  const sixM = useMemo(() => metrics.slice(0, 6).reverse(), [metrics]);
  const delta = (a?: number | null, b?: number | null) =>
    b && b > 0 ? ((a || 0) - b) / b : null;

  // Leads
  const leads = useMemo(
    () => [...(data?.leads ?? [])].sort((a, b) => (b.date || "").localeCompare(a.date || "")),
    [data?.leads],
  );
  const won = leads.filter((l) => l.stage === "ganado");
  const closed = leads.filter((l) => l.stage === "ganado" || l.stage === "perdido");
  const wonValue = won.reduce((s, l) => s + (l.value || 0), 0);

  return (
    <View className="flex-1 bg-background">
      <FloatingTopBar section="Marketing" />

      <ScrollView
        contentContainerStyle={{ paddingHorizontal: 14, paddingTop: 10, paddingBottom: 112, gap: 14 }}
        showsVerticalScrollIndicator={false}
        refreshControl={
          <RefreshControl
            refreshing={refreshing}
            onRefresh={() => void refresh()}
            tintColor={accent}
          />
        }
      >
        <PageHeader
          title="Marketing"
          description="Calendario de publicaciones, resultados y leads."
          actions={
            <PillButton
              label={studio ? "Añadir" : "Proponer"}
              icon="add"
              size="sm"
              variant={studio ? "primary" : "secondary"}
              onPress={() => openOverlay({ type: "crear", kind: "content", date: anchor })}
            />
          }
        />

        <Segment
          items={[
            { id: "calendario", label: "Calendario" },
            { id: "rendimiento", label: "Rendimiento" },
            { id: "leads", label: "Leads" },
          ]}
          value={tab}
          onChange={setTab}
        />

        {tab === "calendario" ? (
          <>
            <Widget
              title={calTitle}
              action={
                <View className="flex-row items-center gap-1">
                  <Pressable
                    onPress={() => stepCalendar(-1)}
                    className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary active:opacity-75"
                  >
                    <Ionicons name="chevron-back" size={16} color={fg} />
                  </Pressable>
                  <Pressable
                    onPress={() => setAnchor(todayIso())}
                    className="rounded-full px-2.5 py-1 active:bg-surface-secondary"
                  >
                    <Text className="text-[12px] font-semibold text-foreground">Hoy</Text>
                  </Pressable>
                  <Pressable
                    onPress={() => stepCalendar(1)}
                    className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary active:opacity-75"
                  >
                    <Ionicons name="chevron-forward" size={16} color={fg} />
                  </Pressable>
                </View>
              }
            >
              <View className="gap-3">
                <View className="flex-row items-center justify-between gap-2">
                  <View className="w-[210px]">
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
                    {monthItems.length} {monthItems.length === 1 ? "pieza" : "piezas"}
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
                              if (list.length === 1) {
                                openOverlay({ type: "pieza", id: list[0].id });
                              } else {
                                setCalView("dia");
                              }
                            }}
                            style={{ width: "14.285%" }}
                            className="p-0.5"
                          >
                            <View
                              className={`min-h-[48px] items-center gap-1 rounded-xl py-1.5 ${
                                isSelected
                                  ? "border border-accent bg-surface-secondary"
                                  : out
                                    ? "opacity-35"
                                    : "bg-surface-secondary"
                              }`}
                            >
                              <View
                                className={`h-6 w-6 items-center justify-center rounded-full ${
                                  isToday ? "bg-accent" : ""
                                }`}
                              >
                                <Text
                                  className={`text-[11.5px] font-semibold ${
                                    isToday ? "text-accent-foreground" : "text-foreground"
                                  }`}
                                >
                                  {Number(day.slice(8, 10))}
                                </Text>
                              </View>
                              <View className="flex-row flex-wrap justify-center gap-0.5 px-1">
                                {list.slice(0, 4).map((c) => (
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
                            </View>
                          </Pressable>
                        );
                      })}
                    </View>

                    {monthItems.length > 0 ? (
                      <View className="mt-2 gap-2">
                        <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                          Piezas de {formatMonthFull(ym)}
                        </Text>
                        {monthItems.map((c) => (
                          <PieceRow key={c.id} item={c} />
                        ))}
                      </View>
                    ) : null}
                  </View>
                ) : null}

                {calView === "semana" ? (
                  <View className="gap-2">
                    {Array.from({ length: 7 }, (_, i) => addDaysIso(monday, i)).map((day) => {
                      const list = byDay(day);
                      const isToday = day === todayIso();
                      return (
                        <View
                          key={day}
                          className={`gap-2 rounded-2xl p-2.5 ${
                            isToday ? "border border-accent/40 bg-surface-secondary" : "bg-surface-secondary"
                          }`}
                        >
                          <Pressable
                            onPress={() => {
                              setAnchor(day);
                              setCalView("dia");
                            }}
                          >
                            <Text className="text-[12px] font-semibold text-foreground">
                              {formatWeekDay(day)}
                            </Text>
                          </Pressable>
                          {list.length ? (
                            <View className="gap-1.5">
                              {list.map((c) => (
                                <PieceRow key={c.id} item={c} />
                              ))}
                            </View>
                          ) : (
                            <Text className="text-[12px] text-muted">Nada programado</Text>
                          )}
                        </View>
                      );
                    })}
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
                        <PillButton
                          label="Añadir publicación"
                          icon="add"
                          size="sm"
                          onPress={() =>
                            openOverlay({ type: "crear", kind: "content", date: anchor })
                          }
                        />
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
          </>
        ) : null}

        {tab === "rendimiento" ? (
          !nowM ? (
            <Widget>
              <EmptyCard
                icon="bar-chart-outline"
                title="Todavía no hay resultados"
                description="El estudio carga las cifras del mes al cerrarlo."
              />
            </Widget>
          ) : (
            <>
              <Widget
                title={formatMonthFull(nowM.month)}
                action={prevM ? <Text className="text-[11.5px] text-muted">vs. mes anterior</Text> : undefined}
              >
                <KpiGrid
                  items={[
                    {
                      label: "Alcance",
                      value: formatCompact(nowM.reach),
                      delta: delta(nowM.reach, prevM?.reach),
                      tone: "accent",
                    },
                    {
                      label: "Seguidores",
                      value: formatCompact(nowM.followers),
                      delta: delta(nowM.followers, prevM?.followers),
                    },
                    {
                      label: "Leads",
                      value: nowM.leads ?? 0,
                      delta: delta(nowM.leads, prevM?.leads),
                      tone: "success",
                    },
                    {
                      label: "Ventas",
                      value: formatMoney(nowM.sales),
                      delta: delta(nowM.sales, prevM?.sales),
                    },
                  ]}
                />
              </Widget>

              <Widget title="Alcance e interacciones" description="Últimos 6 meses">
                <MiniBarChart
                  data={sixM.map((m) => ({
                    label: formatMonthShort(m.month),
                    value: m.reach || 0,
                    secondary: m.engagement || 0,
                  }))}
                  color="#0097b2"
                  secondaryColor="#7c7c81"
                />
              </Widget>

              <Widget title="Leads por mes" description="Últimos 6 meses">
                <MiniBarChart
                  data={sixM.map((m) => ({
                    label: formatMonthShort(m.month),
                    value: m.leads || 0,
                  }))}
                  color="#34c759"
                />
              </Widget>

              <Widget title="Este mes, en detalle">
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
                    { label: "Publicaciones", value: nowM.posts ?? 0 },
                    {
                      label: "Coste por lead",
                      value: nowM.leads ? formatMoney((nowM.spend || 0) / nowM.leads) : "—",
                      sub: `Inversión: ${formatMoney(nowM.spend)}`,
                    },
                  ]}
                />
              </Widget>
            </>
          )
        ) : null}

        {tab === "leads" ? (
          <>
            <Widget
              title="Resumen de leads"
              action={
                <PillButton
                  label="Nuevo lead"
                  icon="add"
                  size="sm"
                  variant="secondary"
                  onPress={() => openOverlay({ type: "crear", kind: "lead", lead: null })}
                />
              }
            >
              <KpiGrid
                items={[
                  { label: "Leads", value: leads.length, sub: "Registrados" },
                  {
                    label: "Ganados",
                    value: won.length,
                    sub: wonValue ? formatMoney(wonValue) : "Cerrados con éxito",
                    tone: won.length ? "success" : "default",
                  },
                  {
                    label: "Conversión",
                    value: closed.length ? `${Math.round((won.length / closed.length) * 100)}%` : "—",
                    sub: closed.length ? `De ${closed.length} cerrados` : "Sin cerrados aún",
                  },
                  {
                    label: "En curso",
                    value: leads.length - closed.length,
                    sub: "Activos en embudo",
                    tone: "accent",
                  },
                ]}
              />
            </Widget>

            {leads.length === 0 ? (
              <Widget>
                <EmptyCard
                  icon="people-outline"
                  title="Todavía no hay leads"
                  description="Las personas interesadas que lleguen por tus redes aparecerán aquí."
                />
              </Widget>
            ) : (
              <Widget
                title="Listado"
                description={`${leads.length} ${leads.length === 1 ? "contacto" : "contactos"} · toca para editar`}
                flush
              >
                <View className="gap-1">
                  {leads.map((l) => {
                    const st = LEAD_STAGE_META[l.stage] || {
                      label: l.stage,
                      tone: "default" as const,
                    };
                    return (
                      <Pressable
                        key={l.id}
                        onPress={() => openOverlay({ type: "crear", kind: "lead", lead: l })}
                        className="flex-row items-center justify-between gap-3 rounded-2xl px-2.5 py-2.5 active:bg-surface-secondary"
                      >
                        <View className="min-w-0 flex-1">
                          <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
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
                        </View>
                        <Tone label={st.label} tone={st.tone} />
                      </Pressable>
                    );
                  })}
                </View>
              </Widget>
            )}
          </>
        ) : null}
      </ScrollView>
    </View>
  );
}
