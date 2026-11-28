import { Ionicons } from "@expo/vector-icons";
import { Separator, Tabs, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { RefreshControl, ScrollView, Text, View } from "react-native";

import { EmptyCard, PortalHeader, StatusChip, Widget } from "@/components/PortalUI";
import { POST_KIND, formatDayHeading, formatMinutes } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalPost, PortalReport, PortalWork } from "@/lib/types";

interface DayGroup {
  day: string;
  work: PortalWork[];
  posts: PortalPost[];
  report?: PortalReport;
}

export default function CronologiaScreen(): JSX.Element {
  const { data, refreshing, refresh } = usePortal();
  const [filter, setFilter] = useState("all");
  const accent = useThemeColor("accent");

  const groups = useMemo<DayGroup[]>(() => {
    const map = new Map<string, DayGroup>();
    const ensure = (day: string): DayGroup => {
      let g = map.get(day);
      if (!g) {
        g = { day, work: [], posts: [] };
        map.set(day, g);
      }
      return g;
    };

    if (filter === "all" || filter === "work") {
      for (const w of data?.work ?? []) {
        if (!w.day) continue;
        ensure(w.day.slice(0, 10)).work.push(w);
      }
      for (const r of data?.reports ?? []) {
        if (!r.day) continue;
        ensure(r.day.slice(0, 10)).report = r;
      }
    }

    if (filter === "all" || filter === "posts") {
      for (const p of data?.posts ?? []) {
        const day = (p.occurred_at || "").slice(0, 10);
        if (!day) continue;
        ensure(day).posts.push(p);
      }
    }

    return Array.from(map.values()).sort((a, b) => (a.day < b.day ? 1 : -1));
  }, [data, filter]);

  return (
    <View className="flex-1 bg-background">
      <PortalHeader title="Cronología" subtitle="Bitácora diaria de trabajo y avisos" />

      <ScrollView
        contentContainerStyle={{ padding: 16, paddingBottom: 32, gap: 14 }}
        showsVerticalScrollIndicator={false}
        refreshControl={
          <RefreshControl
            refreshing={refreshing}
            onRefresh={() => void refresh()}
            tintColor={accent}
          />
        }
      >
        <Tabs value={filter} onValueChange={setFilter}>
          <Tabs.List className="w-full">
            <Tabs.Indicator />
            <Tabs.Trigger value="all" className="flex-1">
              <Tabs.Label>Todo</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="work" className="flex-1">
              <Tabs.Label>Trabajo</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="posts" className="flex-1">
              <Tabs.Label>Avisos</Tabs.Label>
            </Tabs.Trigger>
          </Tabs.List>
        </Tabs>

        {groups.length === 0 ? (
          <Widget>
            <EmptyCard
              icon="time-outline"
              title="Sin actividad en esta vista"
              description="Cuando el estudio registre avances o avisos aparecerán ordenados por día."
            />
          </Widget>
        ) : (
          groups.map((group) => {
            const totalMins = group.work.reduce((acc, w) => acc + (w.minutes || 0), 0);
            return (
              <Widget
                key={group.day}
                title={formatDayHeading(group.day)}
                subtitle={totalMins > 0 ? `${formatMinutes(totalMins)} dedicados` : group.day}
              >
                <View className="gap-3">
                  {group.posts.map((post, idx) => {
                    const meta = POST_KIND[post.kind || "announcement"] ?? {
                      label: "Aviso",
                      color: "accent" as const,
                    };
                    return (
                      <View key={post.id} className="gap-1.5">
                        {idx > 0 ? <Separator className="mb-1.5" /> : null}
                        <View className="flex-row items-center gap-2">
                          <StatusChip label={meta.label} color={meta.color} />
                          {post.author ? (
                            <Text className="text-[11px] text-muted">{post.author}</Text>
                          ) : null}
                        </View>
                        <Text className="text-sm font-semibold text-foreground">{post.title}</Text>
                        {post.body ? (
                          <Text className="text-xs leading-5 text-muted">{post.body}</Text>
                        ) : null}
                      </View>
                    );
                  })}

                  {group.posts.length > 0 && group.work.length > 0 ? <Separator /> : null}

                  {group.work.map((w, idx) => (
                    <View key={w.id}>
                      {idx > 0 ? <Separator className="mb-2.5" /> : null}
                      <View className="flex-row items-center gap-3">
                        <Ionicons
                          name={
                            w.status === "done"
                              ? "checkmark-circle"
                              : w.status === "doing"
                                ? "play-circle"
                                : "ellipse-outline"
                          }
                          size={18}
                          color={w.status === "done" ? "#34c759" : accent}
                        />
                        <View className="min-w-0 flex-1">
                          <Text className="text-sm font-medium text-foreground">{w.title}</Text>
                          <Text className="text-[11px] text-muted">
                            {[w.category, w.minutes ? formatMinutes(w.minutes) : null]
                              .filter(Boolean)
                              .join(" · ") || "Tarea"}
                          </Text>
                        </View>
                      </View>
                    </View>
                  ))}

                  {group.report?.notes ? (
                    <View className="rounded-2xl bg-surface-secondary p-3">
                      <Text className="text-[11px] font-semibold text-foreground">
                        Nota del cierre · {group.report.author || "Estudio"}
                      </Text>
                      <Text className="mt-1 text-xs leading-5 text-muted">
                        {group.report.notes}
                      </Text>
                    </View>
                  ) : null}
                </View>
              </Widget>
            );
          })
        )}
      </ScrollView>
    </View>
  );
}
