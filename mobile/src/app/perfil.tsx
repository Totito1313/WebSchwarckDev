import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { Pressable, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import {
  Bubble,
  PageHeader,
  PillButton,
  PortalLogo,
  Segment,
  Tone,
  Widget,
} from "@/components/PortalUI";
import { formatDateTime } from "@/lib/format";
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

  async function toggleBiometric(): Promise<void> {
    const ok = await setBiometricEnabled(!biometricEnabled);
    if (ok) {
      toast.show({
        label: !biometricEnabled ? "Bloqueo biométrico activado" : "Bloqueo desactivado",
        variant: "success",
      });
    } else if (!biometricAvailable) {
      toast.show({ label: "Biometría no configurada en este teléfono", variant: "warning" });
    }
  }

  return (
    <View className="flex-1 bg-background">
      <View
        style={{ paddingTop: insets.top + 8 }}
        className="flex-row items-center justify-between px-4 pb-2"
      >
        <Pressable
          onPress={() => router.back()}
          className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5 active:opacity-80"
        >
          <Ionicons name="chevron-back" size={16} color={fg} />
          <Text className="text-[13px] font-semibold text-foreground">Volver</Text>
        </Pressable>
        <Text className="text-[13px] font-semibold text-muted">Ajustes</Text>
        <View className="w-16" />
      </View>

      <ScrollView
        contentContainerStyle={{
          paddingHorizontal: 14,
          paddingTop: 8,
          paddingBottom: insets.bottom + 36,
          gap: 16,
        }}
        showsVerticalScrollIndicator={false}
      >
        <PageHeader
          title="Tu perfil"
          description="Cuenta, apariencia del portal y seguridad del dispositivo."
        />

        <Widget title="Cuenta activa">
          <View className="flex-row items-center gap-3.5">
            <PortalLogo client={activeEntry?.client} size={46} />
            <View className="min-w-0 flex-1">
              <Text className="text-[15.5px] font-bold text-foreground" numberOfLines={1}>
                {userName}
              </Text>
              <Text className="text-[12px] text-muted" numberOfLines={1}>
                {userEmail || "Sesión activa"}
              </Text>
              <View className="mt-1.5 flex-row flex-wrap gap-1.5">
                <Tone
                  label={studio ? "Estudio Schwarck" : activeEntry?.client.name || "Cliente"}
                  tone="accent"
                />
                {mode !== "live" ? <Tone label="Modo demo" tone="warning" /> : null}
              </View>
            </View>
          </View>
        </Widget>

        <Widget title="Apariencia" description="Claro o negro puro AMOLED">
          <Segment
            items={[
              { id: "system", label: "Sistema" },
              { id: "light", label: "Claro" },
              { id: "dark", label: "Oscuro" },
            ]}
            value={themePref}
            onChange={(v) => void setThemePref(v as ThemePref)}
          />
        </Widget>

        <Widget title="Seguridad y sincronización" description="Sesión cifrada en Keystore">
          <View className="gap-3">
            <Pressable
              onPress={() => void toggleBiometric()}
              className="flex-row items-center justify-between gap-3 rounded-2xl bg-surface-secondary p-3 active:opacity-80"
            >
              <View className="min-w-0 flex-1 flex-row items-center gap-3">
                <Bubble icon="finger-print-outline" color="#00b8d4" size={36} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[13.5px] font-semibold text-foreground">
                    Bloqueo biométrico
                  </Text>
                  <Text className="text-[11.5px] text-muted">
                    {biometricAvailable
                      ? "Pedir huella o rostro al abrir la app"
                      : "No hay biometría configurada en este equipo"}
                  </Text>
                </View>
              </View>
              <View
                className={`h-7 w-12 justify-center rounded-full px-1 ${
                  biometricEnabled ? "items-end bg-accent" : "items-start bg-default"
                }`}
              >
                <View className="h-5 w-5 rounded-full bg-white" />
              </View>
            </Pressable>

            <View className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3">
              <Bubble icon="cloud-done-outline" color="#34c759" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[13.5px] font-semibold text-foreground">
                  Última sincronización
                </Text>
                <Text className="text-[11.5px] text-muted">
                  {data?.syncedAt ? formatDateTime(data.syncedAt) : "Pendiente"}
                </Text>
              </View>
            </View>
          </View>
        </Widget>

        {portals.length > 1 ? (
          <Widget title="Cambiar de portal" description={`${portals.length} clientes disponibles`} flush>
            <View className="gap-1">
              {portals.map((entry) => {
                const active = entry.client.id === activeEntry?.client.id;
                return (
                  <Pressable
                    key={entry.client.id}
                    onPress={() => {
                      void selectPortal(entry.client.id);
                      router.back();
                    }}
                    className="flex-row items-center gap-3 rounded-2xl px-2.5 py-2.5 active:bg-surface-secondary"
                  >
                    <PortalLogo client={entry.client} size={34} />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                        {entry.client.name}
                      </Text>
                      <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                        {entry.client.industry || "Portal activo"}
                      </Text>
                    </View>
                    {active ? (
                      <Ionicons name="checkmark-circle" size={19} color={accent} />
                    ) : (
                      <Ionicons name="chevron-forward" size={16} color={muted} />
                    )}
                  </Pressable>
                );
              })}
            </View>
          </Widget>
        ) : null}

        <PillButton
          label="Cerrar sesión"
          icon="log-out-outline"
          variant="danger-soft"
          size="lg"
          onPress={() => {
            router.back();
            void signOut();
          }}
        />
      </ScrollView>
    </View>
  );
}
