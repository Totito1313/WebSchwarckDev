import { Ionicons } from "@expo/vector-icons";
import {
  BottomSheet,
  Button,
  Input,
  Label,
  Separator,
  Tabs,
  TextArea,
  TextField,
  useThemeColor,
  useToast,
} from "heroui-native";
import type { BottomSheetRef } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useRef, useState } from "react";
import { RefreshControl, ScrollView, Text, View } from "react-native";

import { EmptyCard, KpiGrid, PortalHeader, StatusChip, Widget } from "@/components/PortalUI";
import { formatShortDate } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalTask } from "@/lib/types";

export default function PeticionesScreen(): JSX.Element {
  const { data, refreshing, refresh, studio, submitDelivery, markTaskSubmitted } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");

  const [tab, setTab] = useState("pending");
  const [composeKind, setComposeKind] = useState<"message" | "link">("message");
  const [targetTask, setTargetTask] = useState<PortalTask | null>(null);
  const [body, setBody] = useState("");
  const [url, setUrl] = useState("");
  const [sending, setSending] = useState(false);

  const sheetRef = useRef<BottomSheetRef>(null);

  const tasks = useMemo(() => data?.tasks ?? [], [data?.tasks]);
  const pendingCount = tasks.filter((t) => t.status === "pending").length;
  const submittedCount = tasks.filter((t) => t.status === "submitted").length;
  const doneCount = tasks.filter((t) => t.status === "done").length;

  const visibleTasks = useMemo(
    () => tasks.filter((t) => t.status === tab),
    [tasks, tab],
  );

  function openComposer(task: PortalTask | null = null): void {
    setTargetTask(task);
    setComposeKind(task?.expects === "link" ? "link" : "message");
    setBody("");
    setUrl("");
    sheetRef.current?.present();
  }

  async function handleSend(): Promise<void> {
    if (composeKind === "message" && !body.trim()) {
      toast.show({ label: "Escribe tu mensaje antes de enviar.", variant: "warning" });
      return;
    }
    if (composeKind === "link" && !url.trim()) {
      toast.show({ label: "Pega un enlace válido antes de enviar.", variant: "warning" });
      return;
    }
    setSending(true);
    try {
      await submitDelivery({
        taskId: targetTask?.id ?? null,
        kind: composeKind,
        body: body.trim() || undefined,
        url: composeKind === "link" ? url.trim() : undefined,
      });
      sheetRef.current?.dismiss();
      toast.show({
        label: targetTask ? "Entrega enviada al estudio" : "Mensaje enviado al estudio",
        variant: "success",
      });
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo enviar",
        variant: "danger",
      });
    } finally {
      setSending(false);
    }
  }

  async function handleQuickComplete(task: PortalTask): Promise<void> {
    try {
      await markTaskSubmitted(task.id);
      toast.show({
        label: studio ? "Petición marcada como lista" : "Marcada como enviada",
        variant: "success",
      });
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo actualizar",
        variant: "danger",
      });
    }
  }

  return (
    <View className="flex-1 bg-background">
      <PortalHeader
        title="Peticiones"
        subtitle="Entregas pendientes y envíos rápidos"
        rightSlot={
          <Button size="sm" variant="primary" onPress={() => openComposer(null)}>
            <Button.Label>Enviar</Button.Label>
          </Button>
        }
      />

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
        <Widget title="Estado de peticiones">
          <KpiGrid
            items={[
              {
                label: "Por hacer",
                value: pendingCount,
                tone: pendingCount > 0 ? "warning" : "success",
              },
              {
                label: "En revisión",
                value: submittedCount,
                tone: submittedCount > 0 ? "accent" : "default",
              },
              { label: "Completadas", value: doneCount, tone: "success" },
            ]}
          />
        </Widget>

        <Tabs value={tab} onValueChange={setTab}>
          <Tabs.List className="w-full">
            <Tabs.Indicator />
            <Tabs.Trigger value="pending" className="flex-1">
              <Tabs.Label>Por hacer</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="submitted" className="flex-1">
              <Tabs.Label>Enviadas</Tabs.Label>
            </Tabs.Trigger>
            <Tabs.Trigger value="done" className="flex-1">
              <Tabs.Label>Listas</Tabs.Label>
            </Tabs.Trigger>
          </Tabs.List>
        </Tabs>

        <Widget
          title={
            tab === "pending"
              ? "Pendientes de entrega"
              : tab === "submitted"
                ? "En revisión del estudio"
                : "Completadas"
          }
          subtitle={`${visibleTasks.length} elementos`}
        >
          {visibleTasks.length === 0 ? (
            <EmptyCard
              icon="checkmark-done-outline"
              title="Nada en esta bandeja"
              description="Usa el botón Enviar arriba si quieres compartir un mensaje o enlace libre con el equipo."
            />
          ) : (
            <View className="gap-3.5">
              {visibleTasks.map((task, idx) => (
                <View key={task.id} className="gap-2.5">
                  {idx > 0 ? <Separator /> : null}
                  <View className="flex-row items-start justify-between gap-2">
                    <View className="min-w-0 flex-1">
                      <Text className="text-sm font-semibold text-foreground">{task.title}</Text>
                      {task.description ? (
                        <Text className="mt-0.5 text-xs leading-5 text-muted">
                          {task.description}
                        </Text>
                      ) : null}
                      {task.client_note ? (
                        <Text className="mt-1 text-xs text-accent">
                          Nota: {task.client_note}
                        </Text>
                      ) : null}
                    </View>
                    <StatusChip
                      label={
                        task.status === "done"
                          ? "Lista"
                          : task.status === "submitted"
                            ? "Enviada"
                            : task.priority === "high"
                              ? "Prioridad"
                              : "Pendiente"
                      }
                      color={
                        task.status === "done"
                          ? "success"
                          : task.status === "submitted"
                            ? "accent"
                            : task.priority === "high"
                              ? "danger"
                              : "warning"
                      }
                    />
                  </View>

                  <View className="flex-row items-center justify-between gap-2">
                    <Text className="text-[11px] text-muted">
                      {task.due_date ? `Para el ${formatShortDate(task.due_date)}` : "Sin fecha"}
                    </Text>

                    {task.status === "pending" ? (
                      <View className="flex-row gap-2">
                        <Button
                          size="sm"
                          variant="secondary"
                          onPress={() => void handleQuickComplete(task)}
                        >
                          <Button.Label>{studio ? "Completar" : "Ya lo envié"}</Button.Label>
                        </Button>
                        <Button
                          size="sm"
                          variant="primary"
                          onPress={() => openComposer(task)}
                        >
                          <Button.Label>Entregar</Button.Label>
                        </Button>
                      </View>
                    ) : null}

                    {task.status === "submitted" && studio ? (
                      <Button
                        size="sm"
                        variant="primary"
                        onPress={() => void handleQuickComplete(task)}
                      >
                        <Button.Label>Marcar lista</Button.Label>
                      </Button>
                    ) : null}
                  </View>
                </View>
              ))}
            </View>
          )}
        </Widget>

        {(data?.submissions.length ?? 0) > 0 ? (
          <Widget title="Envíos recientes" subtitle="Historial enviado al estudio">
            <View className="gap-2.5">
              {(data?.submissions ?? []).slice(0, 5).map((sub, idx) => (
                <View key={sub.id}>
                  {idx > 0 ? <Separator className="mb-2.5" /> : null}
                  <View className="flex-row items-start gap-2.5">
                    <Ionicons
                      name={sub.kind === "link" ? "link-outline" : "chatbubble-ellipses-outline"}
                      size={16}
                      color={accent}
                    />
                    <View className="min-w-0 flex-1">
                      <Text className="text-xs font-semibold text-foreground">
                        {sub.author || "Enviado"} · {formatShortDate(sub.created_at)}
                      </Text>
                      <Text className="mt-0.5 text-xs leading-5 text-muted">
                        {sub.body || sub.url || sub.file_name}
                      </Text>
                    </View>
                  </View>
                </View>
              ))}
            </View>
          </Widget>
        ) : null}
      </ScrollView>

      <BottomSheet ref={sheetRef} detents={["auto"]}>
        <BottomSheet.Content>
          <BottomSheet.Header>
            <View className="flex-row items-start justify-between gap-2">
              <View className="min-w-0 flex-1">
                <BottomSheet.Title>
                  {targetTask ? targetTask.title : "Enviar al estudio"}
                </BottomSheet.Title>
                <BottomSheet.Description>
                  Comparte un mensaje rápido o pega un enlace (Drive, WeTransfer, Canva…).
                </BottomSheet.Description>
              </View>
              <BottomSheet.Close />
            </View>
          </BottomSheet.Header>

          <BottomSheet.Body className="gap-4 pb-2">
            <Tabs
              value={composeKind}
              onValueChange={(v) => setComposeKind(v as "message" | "link")}
            >
              <Tabs.List className="w-full">
                <Tabs.Indicator />
                <Tabs.Trigger value="message" className="flex-1">
                  <Tabs.Label>Mensaje</Tabs.Label>
                </Tabs.Trigger>
                <Tabs.Trigger value="link" className="flex-1">
                  <Tabs.Label>Enlace</Tabs.Label>
                </Tabs.Trigger>
              </Tabs.List>
            </Tabs>

            {composeKind === "link" ? (
              <TextField isRequired>
                <Label>Enlace (Drive, Canva, WeTransfer…)</Label>
                <Input
                  value={url}
                  onChangeText={setUrl}
                  placeholder="https://drive.google.com/…"
                  autoCapitalize="none"
                  keyboardType="url"
                />
              </TextField>
            ) : null}

            <TextField isRequired={composeKind === "message"}>
              <Label>{composeKind === "link" ? "Nota opcional" : "Mensaje"}</Label>
              <TextArea
                value={body}
                onChangeText={setBody}
                placeholder="Escribe los detalles o instrucciones para el equipo…"
              />
            </TextField>

            <Button
              variant="primary"
              size="lg"
              isDisabled={sending}
              onPress={() => void handleSend()}
            >
              <Button.Label>{sending ? "Enviando…" : "Enviar ahora"}</Button.Label>
            </Button>
          </BottomSheet.Body>
        </BottomSheet.Content>
      </BottomSheet>
    </View>
  );
}
