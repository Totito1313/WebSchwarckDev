import { Ionicons } from "@expo/vector-icons";
import {
  BottomSheet,
  Button,
  Input,
  Separator,
  Tabs,
  useThemeColor,
  useToast,
} from "heroui-native";
import type { BottomSheetRef } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useRef, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import { EmptyCard, KpiGrid, PortalHeader, StatusChip, Widget } from "@/components/PortalUI";
import {
  CHANNEL_LABEL,
  CONTENT_STATUS,
  LEAD_STAGE,
  VERDICT_META,
  formatCompact,
  formatMonth,
  formatMoney,
  formatShortDate,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalContent } from "@/lib/types";

export default function MarketingScreen(): JSX.Element {
  const { data, refreshing, refresh, verdictContent, addComment } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const [section, setSection] = useState("calendario");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [noteInput, setNoteInput] = useState("");
  const [commentInput, setCommentInput] = useState("");
  const [busy, setBusy] = useState(false);

  const sheetRef = useRef<BottomSheetRef>(null);

  const selectedItem = useMemo<PortalContent | null>(
    () => (data?.content ?? []).find((c) => c.id === selectedId) ?? null,
    [data?.content, selectedId],
  );

  const itemComments = useMemo(
    () =>
      (data?.comments ?? []).filter(
        (c) => c.target === "content" && c.target_id === selectedItem?.id,
      ),
    [data?.comments, selectedItem?.id],
  );

  const latestMetric = data?.metrics[0];
  const prevMetric = data?.metrics[1];

  const leads = data?.leads ?? [];
  const wonLeads = leads.filter((l) => l.stage === "ganado");
  const pipelineValue = leads
    .filter((l) => l.stage !== "perdido")
    .reduce((acc, l) => acc + (l.value || 0), 0);

  function openPiece(item: PortalContent): void {
    setSelectedId(item.id);
    setNoteInput("");
    setCommentInput("");
    sheetRef.current?.present();
  }

  async function handleVerdict(verdict: "approved" | "changes"): Promise<void> {
    if (!selectedItem) return;
    setBusy(true);
    try {
      await verdictContent(selectedItem.id, verdict, noteInput);
      toast.show({
        label: verdict === "approved" ? "Pieza aprobada" : "Solicitud de cambios enviada",
        variant: verdict === "approved" ? "success" : "warning",
      });
      setNoteInput("");
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo guardar",
        variant: "danger",
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleSendComment(): Promise<void> {
    if (!selectedItem || !commentInput.trim()) return;
    setBusy(true);
    try {
      await addComment("content", selectedItem.id, commentInput);
      setCommentInput("");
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
    <View className="flex-1 bg-background">
      <PortalHeader title="Marketing" subtitle="Calendario, resultados y prospectos" />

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
        <Tabs value={section} onValueChange={setSection}>
          <Tabs.List className="w-full">
            <Tabs.Indicator />
            <Tabs.Trigger value="calendario" className="flex-1">
              <Tabs.Label>Calendario</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="rendimiento" className="flex-1">
              <Tabs.Label>Métricas</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="leads" className="flex-1">
              <Tabs.Label>Leads</Tabs.Label>
            </Tabs.Trigger>
          </Tabs.List>
        </Tabs>

        {section === "calendario" ? (
          (data?.content.length ?? 0) === 0 ? (
            <Widget>
              <EmptyCard
                icon="calendar-outline"
                title="Calendario vacío"
                description="Las próximas publicaciones programadas aparecerán aquí."
              />
            </Widget>
          ) : (
            <Widget
              title="Piezas del mes"
              subtitle={`${data?.content.length ?? 0} publicaciones · toca para aprobar o comentar`}
            >
              <View className="gap-3">
                {(data?.content ?? []).map((item, idx) => {
                  const st = CONTENT_STATUS[item.status] ?? {
                    label: item.status,
                    color: "default" as const,
                  };
                  const verdict = item.client_verdict ? VERDICT_META[item.client_verdict] : null;
                  return (
                    <View key={item.id}>
                      {idx > 0 ? <Separator className="mb-3" /> : null}
                      <Pressable
                        onPress={() => openPiece(item)}
                        className="gap-2 active:opacity-75"
                      >
                        <View className="flex-row items-start justify-between gap-3">
                          <View className="min-w-0 flex-1">
                            <Text
                              className="text-sm font-semibold text-foreground"
                              numberOfLines={2}
                            >
                              {item.title}
                            </Text>
                            <Text className="mt-0.5 text-xs text-muted">
                              {[
                                item.format,
                                CHANNEL_LABEL[item.channel || ""] || item.channel,
                                formatShortDate(item.date),
                                item.time,
                              ]
                                .filter(Boolean)
                                .join(" · ")}
                            </Text>
                          </View>
                          <Ionicons name="chevron-forward" size={16} color={muted} />
                        </View>
                        <View className="flex-row flex-wrap gap-1.5">
                          <StatusChip label={st.label} color={st.color} />
                          {verdict ? (
                            <StatusChip label={verdict.label} color={verdict.color} />
                          ) : null}
                          {item.pillar ? <StatusChip label={item.pillar} color="default" /> : null}
                        </View>
                      </Pressable>
                    </View>
                  );
                })}
              </View>
            </Widget>
          )
        ) : null}

        {section === "rendimiento" ? (
          !latestMetric ? (
            <Widget>
              <EmptyCard
                icon="bar-chart-outline"
                title="Sin métricas cargadas"
                description="Cuando se cierre el mes verás aquí el alcance, interacción y ventas."
              />
            </Widget>
          ) : (
            <>
              <Widget title="Mes más reciente" subtitle={formatMonth(latestMetric.month)}>
                <KpiGrid
                  items={[
                    {
                      label: "Alcance",
                      value: formatCompact(latestMetric.reach),
                      detail: prevMetric?.reach
                        ? `Antes ${formatCompact(prevMetric.reach)}`
                        : "Total mes",
                      tone: "accent",
                    },
                    {
                      label: "Interacciones",
                      value: formatCompact(latestMetric.engagement),
                      detail: `${latestMetric.posts ?? 0} publicaciones`,
                    },
                    {
                      label: "Seguidores",
                      value: formatCompact(latestMetric.followers),
                      detail: latestMetric.new_followers
                        ? `+${latestMetric.new_followers} nuevos`
                        : undefined,
                      tone: "success",
                    },
                    {
                      label: "Leads / Ventas",
                      value: `${latestMetric.leads ?? 0}`,
                      detail: latestMetric.sales ? formatMoney(latestMetric.sales) : undefined,
                    },
                  ]}
                />
              </Widget>

              <Widget title="Histórico mensual" subtitle="Evolución de alcance y leads">
                <View className="gap-2.5">
                  {(data?.metrics ?? []).map((m, idx) => (
                    <View key={m.id}>
                      {idx > 0 ? <Separator className="mb-2.5" /> : null}
                      <View className="flex-row items-center justify-between gap-2">
                        <Text className="text-sm font-semibold text-foreground">
                          {formatMonth(m.month)}
                        </Text>
                        <View className="flex-row items-center gap-3">
                          <Text className="text-xs text-muted">
                            {formatCompact(m.reach)} alc.
                          </Text>
                          <Text className="text-xs font-semibold text-accent">
                            {m.leads ?? 0} leads
                          </Text>
                        </View>
                      </View>
                    </View>
                  ))}
                </View>
              </Widget>
            </>
          )
        ) : null}

        {section === "leads" ? (
          leads.length === 0 ? (
            <Widget>
              <EmptyCard
                icon="people-outline"
                title="Sin leads registrados"
                description="Los clientes potenciales que llegan por tus campañas aparecerán aquí."
              />
            </Widget>
          ) : (
            <>
              <Widget title="Resumen de prospectos">
                <KpiGrid
                  items={[
                    { label: "Total leads", value: leads.length, tone: "accent" },
                    { label: "Ganados", value: wonLeads.length, tone: "success" },
                    {
                      label: "Valor estimado",
                      value: formatMoney(pipelineValue),
                      detail: "Pipeline activo",
                    },
                  ]}
                />
              </Widget>

              <Widget title="Listado de leads" subtitle={`${leads.length} registros`}>
                <View className="gap-3">
                  {leads.map((lead, idx) => {
                    const st = LEAD_STAGE[lead.stage] ?? {
                      label: lead.stage,
                      color: "default" as const,
                    };
                    return (
                      <View key={lead.id}>
                        {idx > 0 ? <Separator className="mb-3" /> : null}
                        <View className="flex-row items-start justify-between gap-3">
                          <View className="min-w-0 flex-1">
                            <Text className="text-sm font-semibold text-foreground">
                              {lead.name}
                            </Text>
                            <Text className="mt-0.5 text-xs text-muted">
                              {[
                                CHANNEL_LABEL[lead.source || ""] || lead.source,
                                lead.contact,
                                formatShortDate(lead.date),
                              ]
                                .filter(Boolean)
                                .join(" · ")}
                            </Text>
                            {lead.notes ? (
                              <Text className="mt-1 text-xs text-muted">{lead.notes}</Text>
                            ) : null}
                          </View>
                          <View className="items-end gap-1">
                            <StatusChip label={st.label} color={st.color} />
                            {lead.value ? (
                              <Text className="text-xs font-bold text-foreground">
                                {formatMoney(lead.value)}
                              </Text>
                            ) : null}
                          </View>
                        </View>
                      </View>
                    );
                  })}
                </View>
              </Widget>
            </>
          )
        ) : null}
      </ScrollView>

      <BottomSheet ref={sheetRef} detents={[0.72, 0.94]}>
        <BottomSheet.Content className="flex-1">
          {selectedItem ? (
            <>
              <BottomSheet.Header isSticky>
                <View className="flex-row items-start justify-between gap-2">
                  <View className="min-w-0 flex-1">
                    <BottomSheet.Title>{selectedItem.title}</BottomSheet.Title>
                    <BottomSheet.Description>
                      {[
                        selectedItem.format,
                        CHANNEL_LABEL[selectedItem.channel || ""] || selectedItem.channel,
                        formatShortDate(selectedItem.date),
                        selectedItem.time,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </BottomSheet.Description>
                  </View>
                  <BottomSheet.Close />
                </View>
              </BottomSheet.Header>

              <ScrollView
                showsVerticalScrollIndicator={false}
                contentContainerStyle={{ gap: 14, paddingBottom: 24 }}
              >
                <View className="flex-row flex-wrap gap-1.5">
                  <StatusChip
                    label={CONTENT_STATUS[selectedItem.status]?.label || selectedItem.status}
                    color={CONTENT_STATUS[selectedItem.status]?.color || "default"}
                  />
                  {selectedItem.client_verdict && VERDICT_META[selectedItem.client_verdict] ? (
                    <StatusChip
                      label={VERDICT_META[selectedItem.client_verdict].label}
                      color={VERDICT_META[selectedItem.client_verdict].color}
                    />
                  ) : null}
                </View>

                {selectedItem.caption ? (
                  <View className="rounded-2xl bg-surface-secondary p-3.5">
                    <Text className="text-[11px] font-semibold uppercase tracking-wide text-muted">
                      Texto / Copy
                    </Text>
                    <Text className="mt-1.5 text-sm leading-5 text-foreground">
                      {selectedItem.caption}
                    </Text>
                    {selectedItem.hashtags ? (
                      <Text className="mt-2 text-xs text-accent">{selectedItem.hashtags}</Text>
                    ) : null}
                  </View>
                ) : null}

                {selectedItem.script ? (
                  <View className="rounded-2xl bg-surface-secondary p-3.5">
                    <Text className="text-[11px] font-semibold uppercase tracking-wide text-muted">
                      Guion {selectedItem.duration ? `· ${selectedItem.duration}` : ""}
                    </Text>
                    <Text className="mt-1.5 text-xs leading-5 text-foreground">
                      {selectedItem.script}
                    </Text>
                  </View>
                ) : null}

                <View className="gap-2.5">
                  <Text className="text-xs font-semibold text-foreground">Tu decisión</Text>
                  <Input
                    value={noteInput}
                    onChangeText={setNoteInput}
                    placeholder="Nota opcional si pides algún cambio…"
                  />
                  <View className="flex-row gap-2.5">
                    <Button
                      variant="primary"
                      size="md"
                      className="flex-1"
                      isDisabled={busy}
                      onPress={() => void handleVerdict("approved")}
                    >
                      <Button.Label>Aprobar pieza</Button.Label>
                    </Button>
                    <Button
                      variant="secondary"
                      size="md"
                      className="flex-1"
                      isDisabled={busy}
                      onPress={() => void handleVerdict("changes")}
                    >
                      <Button.Label>Pedir cambios</Button.Label>
                    </Button>
                  </View>
                </View>

                <Separator />

                <View className="gap-2.5">
                  <Text className="text-xs font-semibold text-foreground">
                    Comentarios ({itemComments.length})
                  </Text>
                  {itemComments.map((c) => (
                    <View
                      key={c.id}
                      className={`rounded-2xl p-3 ${
                        c.from_studio ? "bg-surface-secondary" : "border border-border bg-surface"
                      }`}
                    >
                      <Text className="text-[11px] font-semibold text-foreground">
                        {c.author || (c.from_studio ? "Schwarck" : "Cliente")}
                      </Text>
                      <Text className="mt-0.5 text-xs leading-5 text-muted">{c.body}</Text>
                    </View>
                  ))}
                  <View className="flex-row items-center gap-2">
                    <View className="flex-1">
                      <Input
                        value={commentInput}
                        onChangeText={setCommentInput}
                        placeholder="Escribe un comentario…"
                      />
                    </View>
                    <Button
                      size="md"
                      variant="secondary"
                      isDisabled={busy || !commentInput.trim()}
                      onPress={() => void handleSendComment()}
                    >
                      <Button.Label>Enviar</Button.Label>
                    </Button>
                  </View>
                </View>
              </ScrollView>
            </>
          ) : null}
        </BottomSheet.Content>
      </BottomSheet>
    </View>
  );
}
