import { Ionicons } from "@expo/vector-icons";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import { FloatingTopBar } from "@/components/PortalChrome";
import {
  Bubble,
  EmptyCard,
  KpiGrid,
  PageHeader,
  PillButton,
  Segment,
  TagPill,
  Tone,
  Widget,
} from "@/components/PortalUI";
import {
  addDaysIso,
  dueInfo,
  formatAgo,
  hostOf,
  todayIso,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalTask } from "@/lib/types";

const PRIO_LEVEL: Record<string, number> = { low: 0, normal: 1, high: 2 };

function phaseOf(t: PortalTask): { label: string; tone: "success" | "accent" | "danger" | "warning" | "default" } {
  if (t.status === "done") return { label: "Revisada", tone: "success" };
  if (t.status === "submitted") return { label: "En revisión", tone: "accent" };
  if (!t.due_date) return { label: "Por hacer", tone: "default" };
  const d = dueInfo(t.due_date);
  if (d.tone === "late") return { label: "Atrasada", tone: "danger" };
  if (d.tone === "soon") return { label: "Vence pronto", tone: "warning" };
  return { label: "A tiempo", tone: "default" };
}

export default function PeticionesScreen(): JSX.Element {
  const {
    data,
    refreshing,
    refresh,
    studio,
    openOverlay,
    markTaskSubmitted,
    removeSubmission,
    openResourceUrl,
  } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const [tab, setTab] = useState<"pending" | "submitted" | "done">("pending");
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [dueFilter, setDueFilter] = useState<"todas" | "tarde" | "semana" | "sinfecha">("todas");
  const [prioFilter, setPrioFilter] = useState<number>(0);

  const all = useMemo(() => data?.tasks ?? [], [data?.tasks]);
  const today = todayIso();
  const weekEnd = addDaysIso(today, 7);

  const count = (st: string) => all.filter((t) => t.status === st).length;
  const lateCount = all.filter((t) => t.status === "pending" && t.due_date && t.due_date < today).length;
  const urgentCount = all.filter((t) => t.status === "pending" && t.priority === "high").length;

  const list = useMemo(() => {
    return all
      .filter((t) => t.status === tab)
      .filter((t) => (PRIO_LEVEL[t.priority || "normal"] ?? 1) >= prioFilter)
      .filter((t) => {
        if (dueFilter === "tarde") return Boolean(t.due_date && t.due_date < today);
        if (dueFilter === "semana") return Boolean(t.due_date && t.due_date >= today && t.due_date <= weekEnd);
        if (dueFilter === "sinfecha") return !t.due_date;
        return true;
      })
      .sort(
        (a, b) =>
          (PRIO_LEVEL[b.priority || "normal"] ?? 1) - (PRIO_LEVEL[a.priority || "normal"] ?? 1) ||
          (a.due_date || "9999").localeCompare(b.due_date || "9999"),
      );
  }, [all, tab, prioFilter, dueFilter, today, weekEnd]);

  const hasFilters = dueFilter !== "todas" || prioFilter > 0;
  const subs = useMemo(() => data?.submissions ?? [], [data?.submissions]);
  const looseSubs = subs.filter((s) => !s.task_id);

  return (
    <View className="flex-1 bg-background">
      <FloatingTopBar section="Peticiones" />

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
          title="Peticiones"
          description={
            studio
              ? "Lo que le pides al cliente para avanzar."
              : "Lo que el estudio necesita de ti para avanzar."
          }
          actions={
            studio ? (
              <PillButton
                label="Pedir algo"
                icon="add"
                size="sm"
                onPress={() => openOverlay({ type: "crear", kind: "task" })}
              />
            ) : undefined
          }
        />

        <Widget title="En resumen">
          <KpiGrid
            items={[
              {
                label: "Por hacer",
                value: count("pending"),
                sub: lateCount ? `${lateCount} atrasadas` : "Nada atrasado",
                tone: lateCount ? "danger" : "default",
                onPress: () => setTab("pending"),
              },
              {
                label: "En revisión",
                value: count("submitted"),
                sub: "El estudio las mira",
                tone: count("submitted") ? "accent" : "default",
                onPress: () => setTab("submitted"),
              },
              {
                label: "Revisadas",
                value: count("done"),
                sub: "Listas",
                tone: "success",
                onPress: () => setTab("done"),
              },
              {
                label: "Urgentes",
                value: urgentCount,
                sub: "Con prisa",
                tone: urgentCount ? "warning" : "default",
              },
            ]}
          />
        </Widget>

        <Segment
          items={[
            { id: "pending", label: `Por hacer · ${count("pending")}` },
            { id: "submitted", label: `En revisión · ${count("submitted")}` },
            { id: "done", label: `Revisadas · ${count("done")}` },
          ]}
          value={tab}
          onChange={(v) => setTab(v as "pending" | "submitted" | "done")}
        />

        <View className="rounded-[22px] border border-border bg-surface p-3.5">
          <Pressable
            onPress={() => setFiltersOpen((v) => !v)}
            className="flex-row items-center justify-between gap-2"
          >
            <View className="flex-row items-center gap-2">
              <Ionicons name="options-outline" size={17} color={muted} />
              <Text className="text-[13.5px] font-semibold text-foreground">Filtros</Text>
              {hasFilters ? <Tone label="Activos" tone="accent" /> : null}
            </View>
            <Ionicons
              name={filtersOpen ? "chevron-up" : "chevron-down"}
              size={16}
              color={muted}
            />
          </Pressable>

          {filtersOpen ? (
            <View className="mt-3 gap-3 border-t border-border pt-3">
              <View className="gap-1.5">
                <Text className="text-[11.5px] font-semibold text-muted">Plazo</Text>
                <View className="flex-row flex-wrap gap-1.5">
                  {[
                    ["todas", "Cualquier fecha"],
                    ["tarde", "Atrasadas"],
                    ["semana", "Esta semana"],
                    ["sinfecha", "Sin fecha"],
                  ].map(([k, lbl]) => (
                    <TagPill
                      key={k}
                      label={lbl}
                      active={dueFilter === k}
                      onPress={() => setDueFilter(k as "todas" | "tarde" | "semana" | "sinfecha")}
                    />
                  ))}
                </View>
              </View>

              <View className="gap-1.5">
                <Text className="text-[11.5px] font-semibold text-muted">Prioridad</Text>
                <View className="flex-row flex-wrap gap-1.5">
                  {[
                    [0, "Todas"],
                    [1, "Normal o más"],
                    [2, "Solo urgentes"],
                  ].map(([lvl, lbl]) => (
                    <TagPill
                      key={String(lvl)}
                      label={String(lbl)}
                      active={prioFilter === lvl}
                      onPress={() => setPrioFilter(Number(lvl))}
                    />
                  ))}
                </View>
              </View>
            </View>
          ) : null}
        </View>

        {list.length === 0 ? (
          <Widget>
            <EmptyCard
              icon="checkmark-done-outline"
              title="Nada en esta bandeja"
              description={
                hasFilters
                  ? "Quita los filtros para ver el resto de tus peticiones."
                  : "Usa el botón cian de abajo para enviar un mensaje o enlace cuando quieras."
              }
              action={
                hasFilters ? (
                  <PillButton
                    label="Limpiar filtros"
                    size="sm"
                    variant="secondary"
                    onPress={() => {
                      setDueFilter("todas");
                      setPrioFilter(0);
                    }}
                  />
                ) : undefined
              }
            />
          </Widget>
        ) : (
          <View className="gap-3">
            {list.map((t) => {
              const phase = phaseOf(t);
              const d = dueInfo(t.due_date);
              const taskSubs = subs.filter((s) => s.task_id === t.id);
              const commentCount = (data?.comments ?? []).filter(
                (c) => c.target === "task" && c.target_id === t.id,
              ).length;

              return (
                <Widget key={t.id}>
                  <View className="gap-3">
                    <View className="flex-row items-start gap-3">
                      <Bubble
                        icon="file-tray-outline"
                        color={t.priority === "high" ? "#ff3b30" : "#ff9800"}
                        size={38}
                      />
                      <View className="min-w-0 flex-1">
                        <Text className="text-[14.5px] font-semibold text-foreground">
                          {t.title}
                        </Text>
                        <Text
                          className={`mt-0.5 text-[12px] ${
                            d.tone === "late" && t.status === "pending"
                              ? "font-medium text-danger"
                              : "text-muted"
                          }`}
                        >
                          {d.text}
                        </Text>
                      </View>
                      <Tone label={phase.label} tone={phase.tone} />
                    </View>

                    {t.description ? (
                      <Text className="text-[13px] leading-[18px] text-muted">
                        {t.description}
                      </Text>
                    ) : null}

                    {t.client_note ? (
                      <View className="rounded-xl bg-surface-secondary px-3 py-2">
                        <Text className="text-[12px] text-foreground">«{t.client_note}»</Text>
                      </View>
                    ) : null}

                    {taskSubs.length > 0 ? (
                      <View className="gap-1.5 rounded-2xl bg-surface-secondary p-2.5">
                        <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                          Entregas enviadas ({taskSubs.length})
                        </Text>
                        {taskSubs.map((s) => (
                          <View key={s.id} className="flex-row items-center justify-between gap-2">
                            <Text className="flex-1 text-[12.5px] text-foreground" numberOfLines={1}>
                              {s.file_name || s.url || s.body}
                            </Text>
                            {s.seen_at ? <Tone label="Visto" tone="success" /> : null}
                          </View>
                        ))}
                      </View>
                    ) : null}

                    <View className="flex-row flex-wrap items-center justify-between gap-2 pt-1">
                      <Pressable
                        onPress={() =>
                          openOverlay({ type: "hilo", target: "task", id: t.id, title: t.title })
                        }
                        className="flex-row items-center gap-1 py-1 active:opacity-75"
                      >
                        <Ionicons name="chatbubble-outline" size={14} color={accent} />
                        <Text className="text-[12.5px] font-semibold text-accent">
                          {commentCount ? `${commentCount} comentarios` : "Comentar"}
                        </Text>
                      </Pressable>

                      <View className="flex-row items-center gap-2">
                        {t.status === "pending" && !studio ? (
                          <>
                            <PillButton
                              label="Ya lo envié"
                              size="sm"
                              variant="secondary"
                              onPress={async () => {
                                await markTaskSubmitted(t.id);
                                toast.show({
                                  label: "Marcada como enviada",
                                  variant: "success",
                                });
                              }}
                            />
                            <PillButton
                              label="Entregar"
                              icon="paper-plane-outline"
                              size="sm"
                              onPress={() => openOverlay({ type: "enviar", taskId: t.id })}
                            />
                          </>
                        ) : null}

                        {studio && t.status !== "done" ? (
                          <PillButton
                            label="Dar por buena"
                            icon="checkmark-outline"
                            size="sm"
                            onPress={async () => {
                              await markTaskSubmitted(t.id);
                              toast.show({ label: "Petición revisada", variant: "success" });
                            }}
                          />
                        ) : null}
                      </View>
                    </View>
                  </View>
                </Widget>
              );
            })}
          </View>
        )}

        {looseSubs.length > 0 ? (
          <Widget
            title="Lo que nos has enviado"
            description="Mensajes y enlaces sueltos"
            flush
          >
            <View className="gap-1">
              {looseSubs.map((s) => (
                <View
                  key={s.id}
                  className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                >
                  <Bubble
                    icon={s.kind === "link" ? "link-outline" : "paper-plane-outline"}
                    color="#00b8d4"
                    size={36}
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={2}>
                      {s.file_name || (s.url ? hostOf(s.url) : "") || s.body || "Envío"}
                    </Text>
                    <Text className="text-[11.5px] text-muted">{formatAgo(s.created_at)}</Text>
                  </View>
                  {s.url ? (
                    <Pressable
                      onPress={() => void openResourceUrl(s.url)}
                      className="p-2 active:opacity-70"
                    >
                      <Ionicons name="open-outline" size={17} color={accent} />
                    </Pressable>
                  ) : null}
                  {s.seen_at ? (
                    <Tone label="Visto" tone="success" />
                  ) : (
                    <Pressable
                      onPress={async () => {
                        await removeSubmission(s.id);
                        toast.show({ label: "Envío borrado", variant: "default" });
                      }}
                      className="p-2 active:opacity-70"
                    >
                      <Ionicons name="trash-outline" size={16} color={muted} />
                    </Pressable>
                  )}
                </View>
              ))}
            </View>
          </Widget>
        ) : null}
      </ScrollView>
    </View>
  );
}
