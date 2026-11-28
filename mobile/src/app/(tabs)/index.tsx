import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import { Button, Separator, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import {
  EmptyCard,
  KpiGrid,
  PortalAvatar,
  PortalHeader,
  StatusChip,
  Widget,
} from "@/components/PortalUI";
import {
  CHANNEL_LABEL,
  DOC_STATUS,
  DOC_TYPE,
  POST_KIND,
  formatDateTime,
  formatMinutes,
  formatMoney,
  formatShortDate,
  todayIso,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";

export default function InicioScreen(): JSX.Element {
  const router = useRouter();
  const {
    data,
    loadingData,
    refreshing,
    refresh,
    studio,
    portals,
    selectPortal,
    openResourceUrl,
    markSubmissionSeen,
  } = usePortal();

  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const today = todayIso();
  const workToday = (data?.work ?? []).filter((w) => w.day === today);
  const toReview = (data?.content ?? []).filter(
    (c) => c.status === "review" && !c.client_verdict,
  );
  const pendingTasks = (data?.tasks ?? []).filter((t) => t.status === "pending");
  const submittedTasks = (data?.tasks ?? []).filter((t) => t.status === "submitted");
  const unseenSubs = (data?.submissions ?? []).filter((s) => !s.seen_at);
  const openDocs = (data?.documents ?? []).filter((d) =>
    ["open", "sent", "viewed", "partial", "overdue"].includes(d.status || ""),
  );
  const nextMeeting = (data?.meetings ?? []).find((m) => m.status === "confirmed");
  const latestPosts = (data?.posts ?? []).slice(0, 3);
  const totalMinsToday = workToday.reduce((acc, w) => acc + (w.minutes || 0), 0);

  return (
    <View className="flex-1 bg-background">
      <PortalHeader
        title="Inicio"
        subtitle={studio ? "Vista de estudio" : data?.client.industry || "Resumen del proyecto"}
      />

      {loadingData && !data ? (
        <View className="flex-1 items-center justify-center gap-3">
          <Spinner size="lg" />
          <Text className="text-xs text-muted">Sincronizando tu portal…</Text>
        </View>
      ) : !data ? (
        <View className="flex-1 justify-center px-5">
          <Widget>
            <EmptyCard
              icon="folder-open-outline"
              title="Sin portal asignado"
              description="Tu cuenta todavía no tiene un portal activo vinculado."
            />
          </Widget>
        </View>
      ) : (
        <ScrollView
          contentContainerStyle={{ padding: 16, paddingBottom: 32, gap: 16 }}
          showsVerticalScrollIndicator={false}
          refreshControl={
            <RefreshControl
              refreshing={refreshing}
              onRefresh={() => void refresh()}
              tintColor={accent}
            />
          }
        >
          {studio ? (
            <Widget
              title="Resumen del estudio"
              subtitle={`${portals.length} portales · ${data.client.name}`}
            >
              <KpiGrid
                items={[
                  {
                    label: "Entregas nuevas",
                    value: unseenSubs.length,
                    detail: "Sin revisar",
                    tone: unseenSubs.length > 0 ? "warning" : "default",
                  },
                  {
                    label: "Tareas enviadas",
                    value: submittedTasks.length,
                    detail: "Por validar",
                    tone: submittedTasks.length > 0 ? "accent" : "default",
                  },
                  {
                    label: "Por aprobar",
                    value: toReview.length,
                    detail: "Contenido",
                  },
                  {
                    label: "Hoy registrado",
                    value: formatMinutes(totalMinsToday),
                    detail: `${workToday.length} tareas`,
                    tone: "success",
                  },
                ]}
              />
            </Widget>
          ) : (
            <Widget
              title="Tu resumen"
              subtitle={data.client.welcome ? undefined : "Estado al día de tu proyecto"}
            >
              {data.client.welcome ? (
                <Text className="mb-3 text-xs leading-5 text-muted">{data.client.welcome}</Text>
              ) : null}
              <KpiGrid
                items={[
                  {
                    label: "Por aprobar",
                    value: toReview.length,
                    detail: toReview.length ? "Requiere tu visto bueno" : "Todo al día",
                    tone: toReview.length > 0 ? "warning" : "success",
                  },
                  {
                    label: "Te pedimos",
                    value: pendingTasks.length,
                    detail: pendingTasks.length ? "Pendientes tuyas" : "Sin pendientes",
                    tone: pendingTasks.length > 0 ? "accent" : "default",
                  },
                  {
                    label: "Avances hoy",
                    value: workToday.length,
                    detail: totalMinsToday ? formatMinutes(totalMinsToday) : "En marcha",
                  },
                  {
                    label: "Documentos",
                    value: openDocs.length,
                    detail: openDocs.length ? "Por revisar / pagar" : "Al día",
                  },
                ]}
              />
            </Widget>
          )}

          {studio && unseenSubs.length > 0 ? (
            <Widget title="Para revisar" subtitle="Enviado por el cliente">
              <View className="gap-3">
                {unseenSubs.slice(0, 4).map((sub, idx) => (
                  <View key={sub.id} className="gap-2">
                    {idx > 0 ? <Separator /> : null}
                    <View className="flex-row items-start justify-between gap-3">
                      <View className="min-w-0 flex-1">
                        <Text className="text-xs font-semibold text-foreground">
                          {sub.author || "Cliente"} · {sub.kind === "link" ? "Enlace" : "Mensaje"}
                        </Text>
                        <Text className="mt-0.5 text-xs leading-5 text-muted">
                          {sub.body || sub.url || sub.file_name || "Entrega recibida"}
                        </Text>
                      </View>
                      <Button
                        size="sm"
                        variant="secondary"
                        onPress={() => void markSubmissionSeen(sub.id)}
                      >
                        <Button.Label>Visto</Button.Label>
                      </Button>
                    </View>
                  </View>
                ))}
              </View>
            </Widget>
          ) : null}

          <Widget
            title="Hoy en tu proyecto"
            subtitle={workToday.length ? `${workToday.length} actividades` : "Sin registros hoy"}
            action={
              <Button size="sm" variant="ghost" onPress={() => router.push("/(tabs)/cronologia")}>
                <Button.Label>Ver todo</Button.Label>
              </Button>
            }
          >
            {workToday.length === 0 ? (
              <EmptyCard
                icon="sparkles-outline"
                title="Aún sin avances registrados hoy"
                description="Cuando el equipo cargue avances del día, aparecerán aquí al instante."
              />
            ) : (
              <View className="gap-2.5">
                {workToday.map((item, idx) => (
                  <View key={item.id}>
                    {idx > 0 ? <Separator className="mb-2.5" /> : null}
                    <View className="flex-row items-center gap-3">
                      <Ionicons
                        name={
                          item.status === "done"
                            ? "checkmark-circle"
                            : item.status === "doing"
                              ? "play-circle"
                              : "ellipse-outline"
                        }
                        size={19}
                        color={item.status === "done" ? "#34c759" : accent}
                      />
                      <View className="min-w-0 flex-1">
                        <Text className="text-sm font-medium text-foreground" numberOfLines={2}>
                          {item.title}
                        </Text>
                        <Text className="text-[11px] text-muted">
                          {[item.category, item.minutes ? formatMinutes(item.minutes) : null]
                            .filter(Boolean)
                            .join(" · ") || "En progreso"}
                        </Text>
                      </View>
                      <StatusChip
                        label={
                          item.status === "done"
                            ? "Hecho"
                            : item.status === "doing"
                              ? "Ahora"
                              : "Plan"
                        }
                        color={
                          item.status === "done"
                            ? "success"
                            : item.status === "doing"
                              ? "accent"
                              : "default"
                        }
                      />
                    </View>
                  </View>
                ))}
              </View>
            )}
          </Widget>

          {toReview.length > 0 ? (
            <Widget
              title="Para aprobar"
              subtitle="Publicaciones listas para tu visto bueno"
              action={
                <Button size="sm" variant="ghost" onPress={() => router.push("/(tabs)/marketing")}>
                  <Button.Label>Revisar</Button.Label>
                </Button>
              }
            >
              <View className="gap-2.5">
                {toReview.slice(0, 3).map((item, idx) => (
                  <View key={item.id}>
                    {idx > 0 ? <Separator className="mb-2.5" /> : null}
                    <Pressable
                      onPress={() => router.push("/(tabs)/marketing")}
                      className="flex-row items-center justify-between gap-3 active:opacity-75"
                    >
                      <View className="min-w-0 flex-1">
                        <Text className="text-sm font-semibold text-foreground" numberOfLines={2}>
                          {item.title}
                        </Text>
                        <Text className="mt-0.5 text-xs text-muted">
                          {[
                            item.format,
                            CHANNEL_LABEL[item.channel || ""] || item.channel,
                            formatShortDate(item.date),
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                        </Text>
                      </View>
                      <StatusChip label="Por aprobar" color="warning" />
                    </Pressable>
                  </View>
                ))}
              </View>
            </Widget>
          ) : null}

          {pendingTasks.length > 0 ? (
            <Widget
              title="Te pedimos"
              subtitle="Materiales o datos pendientes"
              action={
                <Button size="sm" variant="ghost" onPress={() => router.push("/(tabs)/peticiones")}>
                  <Button.Label>Abrir</Button.Label>
                </Button>
              }
            >
              <View className="gap-2.5">
                {pendingTasks.slice(0, 3).map((task, idx) => (
                  <View key={task.id}>
                    {idx > 0 ? <Separator className="mb-2.5" /> : null}
                    <Pressable
                      onPress={() => router.push("/(tabs)/peticiones")}
                      className="flex-row items-center justify-between gap-3 active:opacity-75"
                    >
                      <View className="min-w-0 flex-1">
                        <Text className="text-sm font-semibold text-foreground" numberOfLines={2}>
                          {task.title}
                        </Text>
                        {task.due_date ? (
                          <Text className="mt-0.5 text-xs text-muted">
                            Para el {formatShortDate(task.due_date)}
                          </Text>
                        ) : null}
                      </View>
                      <StatusChip
                        label={task.priority === "high" ? "Prioridad" : "Pendiente"}
                        color={task.priority === "high" ? "danger" : "warning"}
                      />
                    </Pressable>
                  </View>
                ))}
              </View>
            </Widget>
          ) : null}

          {openDocs.length > 0 ? (
            <Widget
              title="Facturas y documentos"
              subtitle="Pendientes de pago o revisión"
              action={
                <Button size="sm" variant="ghost" onPress={() => router.push("/(tabs)/recursos")}>
                  <Button.Label>Ver todos</Button.Label>
                </Button>
              }
            >
              <View className="gap-2.5">
                {openDocs.slice(0, 3).map((doc, idx) => {
                  const st = DOC_STATUS[doc.status || "open"] ?? {
                    label: "Pendiente",
                    color: "warning" as const,
                  };
                  return (
                    <View key={doc.id}>
                      {idx > 0 ? <Separator className="mb-2.5" /> : null}
                      <Pressable
                        onPress={() => void openResourceUrl(doc.url)}
                        className="flex-row items-center justify-between gap-3 active:opacity-75"
                      >
                        <View className="min-w-0 flex-1">
                          <Text className="text-sm font-semibold text-foreground" numberOfLines={1}>
                            {doc.title || doc.number || DOC_TYPE[doc.type] || "Documento"}
                          </Text>
                          <Text className="mt-0.5 text-xs text-muted">
                            {[DOC_TYPE[doc.type], doc.number, formatShortDate(doc.due_date)]
                              .filter(Boolean)
                              .join(" · ")}
                          </Text>
                        </View>
                        <View className="items-end gap-1">
                          <Text className="text-sm font-bold text-foreground">
                            {formatMoney(doc.total, doc.currency || "USD")}
                          </Text>
                          <StatusChip label={st.label} color={st.color} />
                        </View>
                      </Pressable>
                    </View>
                  );
                })}
              </View>
            </Widget>
          ) : null}

          {nextMeeting ? (
            <Widget title="Próxima reunión" subtitle={formatDateTime(nextMeeting.starts_at)}>
              <View className="gap-3">
                <View>
                  <Text className="text-sm font-semibold text-foreground">{nextMeeting.topic}</Text>
                  {nextMeeting.notes ? (
                    <Text className="mt-1 text-xs leading-5 text-muted">{nextMeeting.notes}</Text>
                  ) : null}
                </View>
                {nextMeeting.link ? (
                  <Button
                    size="sm"
                    variant="secondary"
                    onPress={() => void openResourceUrl(nextMeeting.link)}
                  >
                    <Ionicons name="videocam-outline" size={16} color={accent} />
                    <Button.Label>Abrir enlace de reunión</Button.Label>
                  </Button>
                ) : null}
              </View>
            </Widget>
          ) : null}

          {studio && portals.length > 1 ? (
            <Widget title="Tus portales" subtitle="Toca para cambiar de cliente">
              <View className="gap-2.5">
                {portals.map((entry, idx) => (
                  <View key={entry.client.id}>
                    {idx > 0 ? <Separator className="mb-2.5" /> : null}
                    <Pressable
                      onPress={() => void selectPortal(entry.client.id)}
                      className="flex-row items-center justify-between gap-3 active:opacity-75"
                    >
                      <View className="min-w-0 flex-1 flex-row items-center gap-3">
                        <PortalAvatar client={entry.client} size={34} />
                        <View className="min-w-0 flex-1">
                          <Text className="text-sm font-semibold text-foreground" numberOfLines={1}>
                            {entry.client.name}
                          </Text>
                          <Text className="text-xs text-muted" numberOfLines={1}>
                            {entry.client.industry || "Cliente activo"}
                          </Text>
                        </View>
                      </View>
                      {entry.alerts ? (
                        <StatusChip label={`${entry.alerts} pend.`} color="warning" />
                      ) : (
                        <Ionicons name="chevron-forward" size={16} color={muted} />
                      )}
                    </Pressable>
                  </View>
                ))}
              </View>
            </Widget>
          ) : null}

          {latestPosts.length > 0 ? (
            <Widget title="Lo último" subtitle="Avisos y entregas recientes">
              <View className="gap-3">
                {latestPosts.map((post, idx) => {
                  const kindMeta = POST_KIND[post.kind || "announcement"] ?? {
                    label: "Aviso",
                    color: "accent" as const,
                  };
                  return (
                    <View key={post.id} className="gap-1.5">
                      {idx > 0 ? <Separator className="mb-1.5" /> : null}
                      <View className="flex-row items-center justify-between gap-2">
                        <StatusChip label={kindMeta.label} color={kindMeta.color} />
                        <Text className="text-[11px] text-muted">
                          {formatShortDate(post.occurred_at)}
                        </Text>
                      </View>
                      <Text className="text-sm font-semibold text-foreground">{post.title}</Text>
                      {post.body ? (
                        <Text className="text-xs leading-5 text-muted">{post.body}</Text>
                      ) : null}
                    </View>
                  );
                })}
              </View>
            </Widget>
          ) : null}
        </ScrollView>
      )}
    </View>
  );
}
