import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { RefreshControl, ScrollView, Text, View } from "react-native";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  Bubble,
  CollapsibleSection,
  EmptyCard,
  KpiGrid,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalIcon,
  PrioritySlider,
  ScalePressable,
  SearchBar,
  Segment,
  TagPill,
  Tone,
  Widget,
  confirmAction,
} from "@/components/PortalUI";
import { addDaysIso, dueInfo, foldText, formatAgo, hostOf, todayIso } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import { formatFileSize } from "@/lib/portal-media";
import type { PortalTask } from "@/lib/types";
import { useToast } from "@/components/PortalToast";

const PRIO_LEVEL: Record<string, number> = { low: 0, normal: 1, high: 2 };
const PRIO_LABELS = ["Todas", "Normal o más", "Solo urgentes"];

const EXPECTS_LIST: [string, string][] = [
  ["file", "Archivo"],
  ["text", "Texto"],
  ["link", "Enlace"],
  ["none", "Sin archivo"],
];

function phaseOf(t: PortalTask): {
  label: string;
  tone: "success" | "accent" | "danger" | "warning" | "default";
} {
  if (t.status === "done") return { label: "Revisada", tone: "success" };
  if (t.status === "submitted") return { label: "En revisión", tone: "accent" };
  if (!t.due_date) return { label: "Por hacer", tone: "default" };
  const d = dueInfo(t.due_date);
  if (d.tone === "late") return { label: "Atrasada", tone: "danger" };
  if (d.tone === "soon") return { label: "Vence pronto", tone: "warning" };
  return { label: "A tiempo", tone: "default" };
}

export default function PeticionesScreen(): JSX.Element {
  const { topPadding, scrollRef } = useHideOnScroll("peticiones");
  const {
    data,
    refreshing,
    offline,
    refresh,
    studio,
    can,
    openOverlay,
    markTaskSubmitted,
    markSubmissionSeen,
    removeSubmission,
    openResourceUrl,
    pendingOutbox,
  } = usePortal();
  const canSubmitTask = can("tasks.submit");
  const canSend = can("send");
  const canComment = can("comment");
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const [tab, setTab] = useState<"pending" | "submitted" | "done">("pending");
  const [query, setQuery] = useState("");
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [expectFilter, setExpectFilter] = useState<string[]>([]);
  const [dueFilter, setDueFilter] = useState<"todas" | "tarde" | "semana" | "sinfecha">("todas");
  const [prioFilter, setPrioFilter] = useState<number>(0);

  const all = useMemo(() => data?.tasks ?? [], [data?.tasks]);
  const today = todayIso();
  const weekEnd = addDaysIso(today, 7);

  const count = (st: string) => all.filter((t) => t.status === st).length;
  const lateCount = all.filter(
    (t) => t.status === "pending" && t.due_date && t.due_date < today
  ).length;
  const urgentCount = all.filter((t) => t.status === "pending" && t.priority === "high").length;

  const list = useMemo(() => {
    const q = foldText(query.trim());
    return all
      .filter((t) => t.status === tab)
      .filter((t) => expectFilter.length === 0 || expectFilter.includes(t.expects || "none"))
      .filter((t) => (PRIO_LEVEL[t.priority || "normal"] ?? 1) >= prioFilter)
      .filter((t) => {
        if (dueFilter === "tarde") return Boolean(t.due_date && t.due_date < today);
        if (dueFilter === "semana") {
          return Boolean(t.due_date && t.due_date >= today && t.due_date <= weekEnd);
        }
        if (dueFilter === "sinfecha") return !t.due_date;
        return true;
      })
      .filter((t) => {
        if (!q) return true;
        return foldText(`${t.title} ${t.description || ""} ${t.client_note || ""}`).includes(q);
      })
      .sort(
        (a, b) =>
          (PRIO_LEVEL[b.priority || "normal"] ?? 1) - (PRIO_LEVEL[a.priority || "normal"] ?? 1) ||
          (a.due_date || "9999").localeCompare(b.due_date || "9999")
      );
  }, [all, tab, query, expectFilter, prioFilter, dueFilter, today, weekEnd]);

  const hasFilters =
    Boolean(query.trim()) || expectFilter.length > 0 || dueFilter !== "todas" || prioFilter > 0;
  const subs = useMemo(() => data?.submissions ?? [], [data?.submissions]);
  const looseSubs = subs.filter((s) => !s.task_id);

  function toggleExpect(k: string): void {
    setExpectFilter((prev) => (prev.includes(k) ? prev.filter((x) => x !== k) : [...prev, k]));
  }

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

          <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

          <Widget
            title="En resumen"
            description={
              all.length > 0
                ? `${count("done")} de ${all.length} completadas (${Math.round((count("done") / all.length) * 100)}%)`
                : undefined
            }
          >
            <View className="gap-3">
              {all.length > 0 ? (
                <View className="h-2 overflow-hidden rounded-full bg-default">
                  <View
                    style={{
                      width: `${Math.round(((count("done") + count("submitted") * 0.5) / all.length) * 100)}%`,
                    }}
                    className="h-full rounded-full bg-success"
                  />
                </View>
              ) : null}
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
            </View>
          </Widget>

          <SearchBar
            value={query}
            onChangeText={setQuery}
            placeholder="Buscar petición por título o detalle…"
          />

          <Segment
            items={[
              { id: "pending", label: `Por hacer · ${count("pending")}` },
              { id: "submitted", label: `En revisión · ${count("submitted")}` },
              { id: "done", label: `Revisadas · ${count("done")}` },
            ]}
            value={tab}
            onChange={(v) => setTab(v as "pending" | "submitted" | "done")}
          />

          <CollapsibleSection
            open={filtersOpen}
            onToggle={() => setFiltersOpen((v) => !v)}
            title="Filtros"
            icon="options-outline"
            badge={hasFilters ? <Tone label="Activos" tone="accent" /> : undefined}
          >
            <View className="gap-4">
              <View className="gap-1.5">
                <Text className="text-[11.5px] font-semibold text-muted">Qué piden</Text>
                <View className="flex-row flex-wrap gap-1.5">
                  {EXPECTS_LIST.map(([k, lbl]) => {
                    const n = all.filter((t) => (t.expects || "none") === k).length;
                    return (
                      <TagPill
                        key={k}
                        label={`${lbl} · ${n}`}
                        active={expectFilter.includes(k)}
                        onPress={() => toggleExpect(k)}
                      />
                    );
                  })}
                </View>
              </View>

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

              <PrioritySlider
                label="Prioridad"
                options={PRIO_LABELS}
                value={prioFilter}
                onChange={setPrioFilter}
              />

              {hasFilters ? (
                <PillButton
                  label="Limpiar filtros"
                  size="sm"
                  variant="secondary"
                  onPress={() => {
                    setQuery("");
                    setExpectFilter([]);
                    setDueFilter("todas");
                    setPrioFilter(0);
                  }}
                />
              ) : null}
            </View>
          </CollapsibleSection>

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
                        setQuery("");
                        setExpectFilter([]);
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
                  (c) => c.target === "task" && c.target_id === t.id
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
                            <View
                              key={s.id}
                              className="flex-row items-center justify-between gap-2"
                            >
                              <ScalePressable
                                disabled={!s.url && !s.storage_path}
                                onPress={() => {
                                  if (s.url || s.storage_path) {
                                    void openResourceUrl(s.url, s.storage_path);
                                  }
                                }}
                                scaleTo={0.98}
                                className="min-w-0 flex-1 flex-row items-center gap-1.5"
                              >
                                {s.url || s.storage_path ? (
                                  <PortalIcon
                                    name={
                                      s.storage_path
                                        ? s.kind === "video"
                                          ? "play-circle-outline"
                                          : "arrow-down-to-line"
                                        : "open-outline"
                                    }
                                    size={12.5}
                                    color={accent}
                                  />
                                ) : null}
                                <Text
                                  className={`flex-1 text-[12.5px] ${
                                    s.url || s.storage_path
                                      ? "font-medium text-accent"
                                      : "text-foreground"
                                  }`}
                                  numberOfLines={1}
                                >
                                  {s.file_name || (s.url ? hostOf(s.url) : "") || s.body}
                                </Text>
                              </ScalePressable>
                              {s.seen_at ? (
                                <Tone label="Visto" tone="success" />
                              ) : studio ? (
                                <PillButton
                                  label="Visto"
                                  size="sm"
                                  variant="secondary"
                                  onPress={async () => {
                                    await markSubmissionSeen(s.id);
                                    toast.show({
                                      label: "Entrega marcada como vista",
                                      variant: "success",
                                    });
                                  }}
                                />
                              ) : null}
                            </View>
                          ))}
                        </View>
                      ) : null}

                      <View className="flex-row flex-wrap items-center justify-between gap-2 pt-1">
                        {canComment || commentCount > 0 ? (
                          <ScalePressable
                            onPress={() =>
                              openOverlay({ type: "hilo", target: "task", id: t.id, title: t.title })
                            }
                            scaleTo={0.96}
                            className="flex-row items-center gap-1 py-1"
                          >
                            <PortalIcon name="comment" size={13.5} color={accent} />
                            <Text className="text-[12.5px] font-semibold text-accent">
                              {commentCount ? `${commentCount} comentarios` : "Comentar"}
                            </Text>
                          </ScalePressable>
                        ) : (
                          <View />
                        )}

                        <View className="flex-row items-center gap-2">
                          {t.status === "pending" && !studio ? (
                            <>
                              {canSubmitTask ? (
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
                              ) : null}
                              {canSubmitTask || canSend ? (
                                <PillButton
                                  label="Entregar"
                                  icon="paper-plane-outline"
                                  size="sm"
                                  onPress={() => openOverlay({ type: "enviar", taskId: t.id })}
                                />
                              ) : null}
                            </>
                          ) : null}

                          {studio ? (
                            <PillButton
                              label="Editar"
                              icon="create-outline"
                              size="sm"
                              variant="secondary"
                              onPress={() => openOverlay({ type: "crear", kind: "task", task: t })}
                            />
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
            <Widget title="Lo que nos has enviado" description="Mensajes y enlaces sueltos" flush>
              <View className="gap-1">
                {looseSubs.map((s) => (
                  <View key={s.id} className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5">
                    <Bubble
                      icon={
                        s.kind === "video"
                          ? "play-circle-outline"
                          : s.kind === "file"
                            ? "attach-outline"
                            : s.kind === "link"
                              ? "link-outline"
                              : "paper-plane-outline"
                      }
                      color="#00b8d4"
                      size={36}
                    />
                    <View className="min-w-0 flex-1">
                      <Text
                        className="text-[13.5px] font-semibold text-foreground"
                        numberOfLines={2}
                      >
                        {s.file_name || (s.url ? hostOf(s.url) : "") || s.body || "Envío"}
                      </Text>
                      <Text className="text-[11.5px] text-muted">
                        {[formatAgo(s.created_at), formatFileSize(s.size)]
                          .filter(Boolean)
                          .join(" · ")}
                      </Text>
                    </View>
                    {s.url || s.storage_path ? (
                      <ScalePressable
                        onPress={() => void openResourceUrl(s.url, s.storage_path)}
                        scaleTo={0.95}
                        className="p-2"
                      >
                        <PortalIcon
                          name={s.storage_path ? "arrow-down-to-line" : "open-outline"}
                          size={16}
                          color={accent}
                        />
                      </ScalePressable>
                    ) : null}
                    {s.seen_at ? (
                      <Tone label="Visto" tone="success" />
                    ) : studio ? (
                      <PillButton
                        label="Visto"
                        size="sm"
                        variant="secondary"
                        onPress={async () => {
                          await markSubmissionSeen(s.id);
                          toast.show({ label: "Envío marcado como visto", variant: "success" });
                        }}
                      />
                    ) : canSend ? (
                      <ScalePressable
                        onPress={() =>
                          confirmAction({
                            title: "¿Borrar este envío?",
                            message: "El estudio ya no podrá verlo.",
                            confirmLabel: "Borrar",
                            onConfirm: async () => {
                              await removeSubmission(s.id);
                              toast.show({ label: "Envío borrado", variant: "default" });
                            },
                          })
                        }
                        scaleTo={0.95}
                        className="p-2"
                      >
                        <PortalIcon name="trash-bin" size={15} color={muted} />
                      </ScalePressable>
                    ) : null}
                  </View>
                ))}
              </View>
            </Widget>
          ) : null}
        </ScrollView>
      </ScrollShadow>
    </View>
  );
}
