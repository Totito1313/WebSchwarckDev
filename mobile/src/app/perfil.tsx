import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import {
  Button,
  ListGroup,
  Separator,
  Switch,
  Tabs,
  useThemeColor,
  useToast,
} from "heroui-native";
import type { JSX } from "react";
import { Pressable, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { PortalAvatar, StatusChip, Widget } from "@/components/PortalUI";
import { formatDateTime, formatMinutes } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { ThemePref } from "@/lib/types";

export default function PerfilScreen(): JSX.Element {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const {
    activeEntry,
    data,
    portals,
    userEmail,
    userName,
    studio,
    mode,
    themePref,
    biometricAvailable,
    biometricEnabled,
    setThemePref,
    setBiometricEnabled,
    selectPortal,
    signOut,
  } = usePortal();

  const project = data?.projects[0];
  const stagesDone = (project?.stages ?? []).filter((s) => s.done).length;
  const stagesTotal = (project?.stages ?? []).length;

  async function handleBiometricToggle(next: boolean): Promise<void> {
    const ok = await setBiometricEnabled(next);
    if (ok) {
      toast.show({
        label: next ? "Bloqueo biométrico activado" : "Bloqueo biométrico desactivado",
        variant: "success",
      });
    } else if (!biometricAvailable) {
      toast.show({
        label: "Biometría no configurada en este dispositivo",
        variant: "warning",
      });
    }
  }

  return (
    <View className="flex-1 bg-background">
      <View
        style={{ paddingTop: insets.top + 10 }}
        className="flex-row items-center justify-between border-b border-border bg-background px-4 pb-3"
      >
        <Text className="text-lg font-bold tracking-tight text-foreground">Perfil y ajustes</Text>
        <Pressable
          onPress={() => router.back()}
          className="h-9 w-9 items-center justify-center rounded-full border border-border bg-surface active:opacity-75"
        >
          <Ionicons name="close" size={18} color={fg} />
        </Pressable>
      </View>

      <ScrollView
        contentContainerStyle={{
          padding: 16,
          paddingBottom: insets.bottom + 36,
          gap: 16,
        }}
        showsVerticalScrollIndicator={false}
      >
        <Widget title="Cuenta activa">
          <View className="flex-row items-center gap-3.5">
            <PortalAvatar client={activeEntry?.client} size={48} />
            <View className="min-w-0 flex-1">
              <Text className="text-base font-bold text-foreground" numberOfLines={1}>
                {userName}
              </Text>
              <Text className="text-xs text-muted" numberOfLines={1}>
                {userEmail || "Sesión activa"}
              </Text>
              <View className="mt-1.5 flex-row flex-wrap gap-1.5">
                <StatusChip
                  label={studio ? "Estudio Schwarck" : activeEntry?.client.name || "Cliente"}
                  color="accent"
                />
                {mode !== "live" ? <StatusChip label="Modo demo" color="warning" /> : null}
              </View>
            </View>
          </View>
        </Widget>

        {project ? (
          <Widget title="Tu proyecto" subtitle={project.code || "Estado general"}>
            <View className="gap-3">
              <View>
                <Text className="text-sm font-semibold text-foreground">{project.name}</Text>
                {project.description ? (
                  <Text className="mt-0.5 text-xs leading-5 text-muted">{project.description}</Text>
                ) : null}
              </View>
              <View className="flex-row gap-2">
                <View className="flex-1 rounded-2xl bg-surface-secondary p-3">
                  <Text className="text-[11px] text-muted">Etapas</Text>
                  <Text className="mt-0.5 text-base font-bold text-foreground">
                    {stagesDone}/{stagesTotal || 1}
                  </Text>
                </View>
                <View className="flex-1 rounded-2xl bg-surface-secondary p-3">
                  <Text className="text-[11px] text-muted">Tareas</Text>
                  <Text className="mt-0.5 text-base font-bold text-foreground">
                    {project.tasks_done ?? 0}/{project.tasks_total ?? 0}
                  </Text>
                </View>
                <View className="flex-1 rounded-2xl bg-surface-secondary p-3">
                  <Text className="text-[11px] text-muted">Este mes</Text>
                  <Text className="mt-0.5 text-base font-bold text-accent">
                    {formatMinutes(project.minutes_month)}
                  </Text>
                </View>
              </View>
              {project.stages?.length ? (
                <View className="gap-2 pt-1">
                  {project.stages.map((s) => (
                    <View key={s.name} className="flex-row items-center gap-2.5">
                      <Ionicons
                        name={s.done ? "checkmark-circle" : "ellipse-outline"}
                        size={17}
                        color={s.done ? accent : muted}
                      />
                      <Text
                        className={`text-xs ${s.done ? "font-medium text-foreground" : "text-muted"}`}
                      >
                        {s.name}
                      </Text>
                    </View>
                  ))}
                </View>
              ) : null}
            </View>
          </Widget>
        ) : null}

        {portals.length > 1 ? (
          <Widget title="Portales disponibles" subtitle={`${portals.length} clientes`}>
            <ListGroup variant="transparent">
              {portals.map((entry, idx) => {
                const active = entry.client.id === activeEntry?.client.id;
                return (
                  <View key={entry.client.id}>
                    {idx > 0 ? <Separator /> : null}
                    <ListGroup.Item
                      onPress={() => {
                        void selectPortal(entry.client.id);
                        router.back();
                      }}
                    >
                      <ListGroup.ItemPrefix>
                        <PortalAvatar client={entry.client} size={32} />
                      </ListGroup.ItemPrefix>
                      <ListGroup.ItemContent>
                        <ListGroup.ItemTitle>{entry.client.name}</ListGroup.ItemTitle>
                        <ListGroup.ItemDescription>
                          {entry.client.industry || "Portal activo"}
                        </ListGroup.ItemDescription>
                      </ListGroup.ItemContent>
                      <ListGroup.ItemSuffix>
                        {active ? <StatusChip label="Activo" color="accent" /> : null}
                      </ListGroup.ItemSuffix>
                    </ListGroup.Item>
                  </View>
                );
              })}
            </ListGroup>
          </Widget>
        ) : null}

        <Widget title="Apariencia" subtitle="Tema nativo claro u oscuro AMOLED">
          <Tabs value={themePref} onValueChange={(v) => void setThemePref(v as ThemePref)}>
            <Tabs.List className="w-full">
              <Tabs.Indicator />
              <Tabs.Trigger value="system" className="flex-1">
                <Tabs.Label>Sistema</Tabs.Label>
              </Tabs.Trigger>
              <Tabs.Trigger value="light" className="flex-1">
                <Tabs.Label>Claro</Tabs.Label>
              </Tabs.Trigger>
              <Tabs.Trigger value="dark" className="flex-1">
                <Tabs.Label>Oscuro</Tabs.Label>
              </Tabs.Trigger>
            </Tabs.List>
          </Tabs>
        </Widget>

        <Widget title="Seguridad y datos" subtitle="Sesión cifrada en Keystore / Keychain">
          <ListGroup variant="transparent">
            <ListGroup.Item disabled={!biometricAvailable}>
              <ListGroup.ItemPrefix>
                <Ionicons name="finger-print-outline" size={20} color={accent} />
              </ListGroup.ItemPrefix>
              <ListGroup.ItemContent>
                <ListGroup.ItemTitle>Bloqueo biométrico</ListGroup.ItemTitle>
                <ListGroup.ItemDescription>
                  {biometricAvailable
                    ? "Pedir huella o Face ID al abrir la app"
                    : "No hay biometría configurada en este equipo"}
                </ListGroup.ItemDescription>
              </ListGroup.ItemContent>
              <ListGroup.ItemSuffix>
                <Switch
                  isDisabled={!biometricAvailable}
                  isSelected={biometricEnabled}
                  onSelectedChange={(v) => void handleBiometricToggle(v)}
                />
              </ListGroup.ItemSuffix>
            </ListGroup.Item>

            <Separator />

            <ListGroup.Item disabled>
              <ListGroup.ItemPrefix>
                <Ionicons name="cloud-done-outline" size={20} color={muted} />
              </ListGroup.ItemPrefix>
              <ListGroup.ItemContent>
                <ListGroup.ItemTitle>Última sincronización</ListGroup.ItemTitle>
                <ListGroup.ItemDescription>
                  {data?.syncedAt ? formatDateTime(data.syncedAt) : "Pendiente"}
                </ListGroup.ItemDescription>
              </ListGroup.ItemContent>
            </ListGroup.Item>
          </ListGroup>
        </Widget>

        <Button
          variant="danger-soft"
          size="lg"
          onPress={() => {
            router.back();
            void signOut();
          }}
        >
          <Button.Label>Cerrar sesión</Button.Label>
        </Button>
      </ScrollView>
    </View>
  );
}
