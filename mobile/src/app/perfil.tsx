import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useState } from "react";
import { Linking, Platform, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import {
  Bubble,
  FieldBox,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalIcon,
  PortalLogo,
  ScalePressable,
  SwitchRow,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { AvisosPanel } from "@/components/Avisos";
import { NgList, NgRow } from "@/components/negocio/NegocioKit";
import { DndConfigPanel } from "@/components/NotificationCenterHoja";
import { checkForUpdate, getAppBuildInfo } from "@/lib/app-updater";
import type { AppBuildInfo } from "@/lib/app-updater";
import { formatDateTime } from "@/lib/format";
import { NOTIFICATION_CATEGORIES } from "@/lib/notifications";
import { setOpcion, useOpciones } from "@/lib/opciones";
import { usePortal } from "@/lib/portal-store";
import type { ThemePref } from "@/lib/types";
import { useToast } from "@/components/PortalToast";

const THEME_OPTIONS: { id: ThemePref; label: string; sub: string; icon: IoniconName }[] = [
  { id: "system", label: "Sistema", sub: "Automático", icon: "phone-portrait-outline" },
  { id: "light", label: "Claro", sub: "Limpio", icon: "sunny-outline" },
  { id: "dark", label: "Oscuro", sub: "AMOLED", icon: "moon-outline" },
];

export default function PerfilScreen(): JSX.Element {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const { nexus } = useOpciones();
  const toNegocio = (params: Record<string, string>) => router.push({ pathname: "/negocio", params } as unknown as Href);
  const {
    activeEntry,
    data,
    portals,
    userEmail,
    userName,
    studio,
    mode,
    offline,
    refreshing,
    themePref,
    dockShowLabels,
    biometricAvailable,
    biometricEnabled,
    dndStatus,
    mutedCategories,
    setThemePref,
    setDockShowLabels,
    setBiometricEnabled,
    toggleMutedCategory,
    selectPortal,
    enterDemo,
    refresh,
    can,
    updateClientInfo,
    openResourceUrl,
    signOut,
    pendingOutbox,
  } = usePortal();

  const client = data?.client ?? activeEntry?.client;
  const [editingBiz, setEditingBiz] = useState(false);
  const [industry, setIndustry] = useState(client?.industry || "");
  const [website, setWebsite] = useState(client?.website || "");
  const [instagram, setInstagram] = useState(client?.instagram || "");
  const [phone, setPhone] = useState(client?.phone || "");
  const [hours, setHours] = useState(client?.hours || "");
  const [address, setAddress] = useState(client?.address || "");
  const [description, setDescription] = useState(client?.description || "");
  const [savingBiz, setSavingBiz] = useState(false);
  const [appInfo, setAppInfo] = useState<AppBuildInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  useEffect(() => {
    let alive = true;
    void getAppBuildInfo().then((info) => {
      if (alive) setAppInfo(info);
    });
    return () => {
      alive = false;
    };
  }, []);

  async function handleCheckUpdate(): Promise<void> {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    try {
      const res = await checkForUpdate({ force: true, manual: true });
      if (res.kind === "up_to_date") {
        toast.show({
          label: `Tienes la última versión (v${res.info.versionName})`,
          variant: "success",
        });
      } else if (res.kind === "error") {
        toast.show({ label: res.message, variant: "danger" });
      }
    } finally {
      setCheckingUpdate(false);
    }
  }

  function startEditBiz(): void {
    setIndustry(client?.industry || "");
    setWebsite(client?.website || "");
    setInstagram(client?.instagram || "");
    setPhone(client?.phone || "");
    setHours(client?.hours || "");
    setAddress(client?.address || "");
    setDescription(client?.description || "");
    setEditingBiz(true);
  }

  async function saveBiz(): Promise<void> {
    setSavingBiz(true);
    try {
      await updateClientInfo({ industry, website, instagram, phone, hours, address, description });
      toast.show({ label: "Datos del negocio actualizados", variant: "success" });
      setEditingBiz(false);
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardó", variant: "danger" });
    } finally {
      setSavingBiz(false);
    }
  }

  async function toggleBiometric(next: boolean): Promise<void> {
    const ok = await setBiometricEnabled(next);
    if (ok) {
      toast.show({
        label: next ? "Bloqueo biométrico activado" : "Bloqueo desactivado",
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
        <ScalePressable
          onPress={() => router.back()}
          className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5"
        >
          <PortalIcon name="chevron-left" size={15} color={fg} />
          <Text className="text-[13px] font-semibold text-foreground">Volver</Text>
        </ScalePressable>
        <Text className="text-[13px] font-semibold text-muted">Perfil y ajustes</Text>
        <View className="w-16" />
      </View>

      <ScrollShadow size={38} className="flex-1">
        <ScrollView
          contentContainerStyle={{
            paddingHorizontal: 14,
            paddingTop: 8,
            paddingBottom: insets.bottom + 36,
            gap: 16,
          }}
          keyboardShouldPersistTaps="handled"
          showsVerticalScrollIndicator={false}
        >
        <PageHeader
          title="Tu perfil"
          description="Cuenta, datos del negocio, apariencia y seguridad del dispositivo."
        />

        <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

        <Widget title="Cuenta activa">
          <View className="gap-3">
            <View className="flex-row items-center gap-3.5">
              <PortalLogo client={client} size={48} />
              <View className="min-w-0 flex-1">
                <Text className="text-[15.5px] font-bold text-foreground" numberOfLines={1}>
                  {userName}
                </Text>
                <Text className="text-[12px] text-muted" numberOfLines={1}>
                  {userEmail || "Sesión activa"}
                </Text>
                <View className="mt-1.5 flex-row flex-wrap gap-1.5">
                  <Tone
                    label={studio ? "Estudio Schwarck" : client?.name || "Cliente"}
                    tone="accent"
                  />
                  {mode !== "live" ? <Tone label="Modo demo" tone="warning" /> : null}
                </View>
              </View>
            </View>

            {mode !== "live" ? (
              <ScalePressable
                onPress={() => {
                  enterDemo(!studio);
                  toast.show({
                    label: !studio ? "Cambiado a Demo Estudio" : "Cambiado a Demo Cliente",
                    variant: "success",
                  });
                }}
                className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3"
              >
                <Bubble icon="swap-horizontal-outline" color="#9c27b0" size={34} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[13px] font-semibold text-foreground">
                    {studio ? "Cambiar a Demo Cliente" : "Cambiar a Demo Estudio"}
                  </Text>
                  <Text className="text-[11px] text-muted">
                    Alterna de vista al instante sin cerrar sesión
                  </Text>
                </View>
                <PortalIcon name="chevron-right" size={14} color={muted} />
              </ScalePressable>
            ) : null}
          </View>
        </Widget>

        {client ? (
          <Widget
            title="Datos del negocio"
            description={client.industry || "Información compartida con el estudio"}
            action={
              editingBiz || !can("business.edit") ? undefined : (
                <PillButton
                  label="Editar"
                  icon="create-outline"
                  size="sm"
                  variant="secondary"
                  onPress={startEditBiz}
                />
              )
            }
          >
            {editingBiz ? (
              <View className="gap-3">
                <FieldBox
                  label="Rubro / Industria"
                  value={industry}
                  onChangeText={setIndustry}
                  placeholder="Cafetería, Fitness, Tienda…"
                />
                <FieldBox
                  label="Sitio web"
                  value={website}
                  onChangeText={setWebsite}
                  placeholder="https://tunegocio.com"
                  autoCapitalize="none"
                  keyboardType="url"
                />
                <FieldBox
                  label="Instagram"
                  value={instagram}
                  onChangeText={setInstagram}
                  placeholder="@tunegocio"
                  autoCapitalize="none"
                />
                <FieldBox
                  label="Teléfono / WhatsApp"
                  value={phone}
                  onChangeText={setPhone}
                  placeholder="+58 412…"
                  keyboardType="phone-pad"
                />
                <FieldBox
                  label="Horario"
                  value={hours}
                  onChangeText={setHours}
                  placeholder="Lun–Sáb 9:00 a 19:00"
                />
                <FieldBox
                  label="Dirección"
                  value={address}
                  onChangeText={setAddress}
                  placeholder="Ciudad, zona o referencia"
                />
                <FieldBox
                  label="Descripción"
                  value={description}
                  onChangeText={setDescription}
                  multiline
                  placeholder="Breve resumen del negocio y propuesta de valor…"
                />
                <View className="flex-row justify-end gap-2 pt-1">
                  <PillButton
                    label="Cancelar"
                    size="sm"
                    variant="tertiary"
                    disabled={savingBiz}
                    onPress={() => setEditingBiz(false)}
                  />
                  <PillButton
                    label={savingBiz ? "Guardando…" : "Guardar"}
                    icon="checkmark"
                    size="sm"
                    isLoading={savingBiz}
                    onPress={() => void saveBiz()}
                  />
                </View>
              </View>
            ) : (
              <View className="gap-2.5">
                {client.description ? (
                  <Text className="text-[13px] leading-5 text-muted">{client.description}</Text>
                ) : null}

                <View className="gap-2">
                  {client.website ? (
                    <ScalePressable
                      onPress={() => void openResourceUrl(client.website)}
                      className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                    >
                      <PortalIcon name="globe" size={15} color={accent} />
                      <Text className="flex-1 text-[13px] font-medium text-accent" numberOfLines={1}>
                        {client.website}
                      </Text>
                      <PortalIcon name="open-outline" size={13.5} color={muted} />
                    </ScalePressable>
                  ) : null}
                  {client.instagram ? (
                    <ScalePressable
                      onPress={() => {
                        const handle = client.instagram!.replace(/^@/, "").trim();
                        void Linking.openURL(`https://instagram.com/${handle}`).catch(() => {});
                      }}
                      className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                    >
                      <PortalIcon name="logo-instagram" size={15} color="#e1306c" />
                      <Text className="flex-1 text-[13px] font-medium text-foreground">
                        {client.instagram}
                      </Text>
                      <PortalIcon name="open-outline" size={13.5} color={muted} />
                    </ScalePressable>
                  ) : null}
                  {client.phone ? (
                    <ScalePressable
                      onPress={() => {
                        const digits = client.phone!.replace(/\D/g, "");
                        if (digits) void Linking.openURL(`https://wa.me/${digits}`).catch(() => {});
                      }}
                      className="flex-row items-center gap-2.5 rounded-2xl bg-surface-secondary px-3 py-2.5"
                    >
                      <PortalIcon name="handset" size={15} color="#34c759" />
                      <Text className="flex-1 text-[13px] font-medium text-foreground">
                        {client.phone}
                      </Text>
                      <PortalIcon name="open-outline" size={13.5} color={muted} />
                    </ScalePressable>
                  ) : null}
                  {client.hours ? (
                    <View className="flex-row items-center gap-2.5 px-1">
                      <PortalIcon name="clock" size={14} color={muted} />
                      <Text className="flex-1 text-[12.5px] text-muted">{client.hours}</Text>
                    </View>
                  ) : null}
                  {client.address ? (
                    <View className="flex-row items-center gap-2.5 px-1">
                      <PortalIcon name="map-pin" size={14} color={muted} />
                      <Text className="flex-1 text-[12.5px] text-muted">{client.address}</Text>
                    </View>
                  ) : null}
                </View>

                {!client.website && !client.instagram && !client.phone && !client.description ? (
                  <Text className="text-[12.5px] text-muted">
                    {can("business.edit")
                      ? "Toca Editar para completar tu web, Instagram, teléfono u horarios."
                      : "Sin datos del negocio registrados aún."}
                  </Text>
                ) : null}
              </View>
            )}
          </Widget>
        ) : null}

        <Widget title="Apariencia y navegación" description="Personaliza tema y estilo de barra inferior">
          <View className="gap-3.5">
            <View className="flex-row gap-2">
              {THEME_OPTIONS.map((opt) => {
                const active = themePref === opt.id;
                return (
                  <ScalePressable
                    key={opt.id}
                    onPress={() => void setThemePref(opt.id)}
                    style={
                      active
                        ? {
                            backgroundColor: hexWithAlpha(accent, 0.14),
                            borderColor: hexWithAlpha(accent, 0.5),
                          }
                        : undefined
                    }
                    className={`flex-1 items-center gap-1.5 rounded-2xl border py-3 ${
                      active ? "" : "border-border bg-surface-secondary"
                    }`}
                  >
                    <PortalIcon name={opt.icon} size={19} color={active ? accent : muted} />
                    <Text
                      style={active ? { color: accent } : undefined}
                      className={`text-[12.5px] font-semibold ${active ? "" : "text-foreground"}`}
                    >
                      {opt.label}
                    </Text>
                    <Text className="text-[10.5px] text-muted">{opt.sub}</Text>
                  </ScalePressable>
                );
              })}
            </View>

            <View className="gap-1.5 border-t border-border pt-3">
              <Text className="text-[11.5px] font-semibold uppercase tracking-[0.7px] text-muted">
                Barra de navegación inferior
              </Text>
              <View className="flex-row gap-2">
                {[
                  {
                    show: true,
                    title: "Con etiquetas",
                    sub: "Icono + nombre",
                    icon: "albums-outline" as const,
                  },
                  {
                    show: false,
                    title: "Solo iconos",
                    sub: "Minimalista",
                    icon: "apps-outline" as const,
                  },
                ].map((opt) => {
                  const active = dockShowLabels === opt.show;
                  return (
                    <ScalePressable
                      key={opt.title}
                      onPress={() => void setDockShowLabels(opt.show)}
                      style={
                        active
                          ? {
                              backgroundColor: hexWithAlpha(accent, 0.14),
                              borderColor: hexWithAlpha(accent, 0.5),
                            }
                          : undefined
                      }
                      className={`flex-1 flex-row items-center gap-2.5 rounded-2xl border px-3 py-2.5 ${
                        active ? "" : "border-border bg-surface-secondary"
                      }`}
                    >
                      <PortalIcon name={opt.icon} size={17} color={active ? accent : muted} />
                      <View className="min-w-0 flex-1">
                        <Text
                          style={active ? { color: accent } : undefined}
                          className={`text-[12.5px] font-semibold ${active ? "" : "text-foreground"}`}
                        >
                          {opt.title}
                        </Text>
                        <Text className="text-[10.5px] text-muted">{opt.sub}</Text>
                      </View>
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
          </View>
        </Widget>

        <Widget
          title="Notificaciones y modo Turno"
          description={dndStatus.summary}
        >
          <View className="gap-4">
            <AvisosPanel />
            <View className="border-t border-border pt-3">
              <DndConfigPanel />
            </View>

            {!studio ? (
              <View className="gap-2.5 border-t border-border pt-3">
                <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
                  Categorías de avisos
                </Text>
                {NOTIFICATION_CATEGORIES.map((cat) => {
                  const enabled = !mutedCategories.includes(cat.key);
                  return (
                    <SwitchRow
                      key={cat.key}
                      label={cat.label}
                      description={cat.description}
                      value={enabled}
                      onChange={() => {
                        void toggleMutedCategory(cat.key).catch((e) =>
                          toast.show({
                            label: e instanceof Error ? e.message : "No se guardó",
                            variant: "danger",
                          }),
                        );
                      }}
                    />
                  );
                })}
              </View>
            ) : null}
          </View>
        </Widget>

        {studio ? (
          <Widget title="Herramientas del estudio" description="Enciende solo lo que uses">
            <SwitchRow
              label="Pegar de Nexus"
              description="En el menú de crear y en el reporte del día"
              value={nexus}
              onChange={(next) => setOpcion("nexus", next)}
            />
            <View className="mt-2">
              <NgList>
                <NgRow icon="calendar" color="#7c4dff" title="Calendario de la empresa" description="Cobros, tareas, seguimientos, entregas y publicaciones" onPress={() => toNegocio({ s: "calendario" })} />
                <NgRow icon="globe" color="#0071bc" title="Conexiones y servidor" description="Si todo responde y qué está conectado por MCP" onPress={() => toNegocio({ s: "minegocio", id: "conexiones" })} />
              </NgList>
            </View>
          </Widget>
        ) : null}

        <Widget title="Seguridad y sincronización" description="Sesión cifrada en Keystore">
          <View className="gap-3">
            <SwitchRow
              label="Bloqueo biométrico"
              description={
                biometricAvailable
                  ? "Pedir huella o rostro al abrir la app"
                  : "No hay biometría configurada en este equipo"
              }
              value={biometricEnabled}
              onChange={(next) => void toggleBiometric(next)}
            />

            <View className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary p-3">
              <Bubble icon="cloud-done-outline" color="#34c759" size={36} />
              <View className="min-w-0 flex-1">
                <Text className="text-[13px] font-semibold text-foreground">
                  Última sincronización
                </Text>
                <Text className="text-[11.5px] text-muted">
                  {data?.syncedAt ? formatDateTime(data.syncedAt) : "Al día"}
                </Text>
              </View>
              <PillButton
                label={refreshing ? "…" : "Sincronizar"}
                icon="refresh-outline"
                size="sm"
                variant="secondary"
                isLoading={refreshing}
                onPress={async () => {
                  await refresh();
                  toast.show({ label: "Portal actualizado", variant: "success" });
                }}
              />
            </View>

            {Platform.OS === "android" ? (
              <View className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary p-3">
                <Bubble icon="sparkles-outline" color={accent} size={36} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[13px] font-semibold text-foreground">
                    Actualizaciones de la app
                  </Text>
                  <Text className="text-[11.5px] text-muted">
                    {appInfo
                      ? `v${appInfo.versionName} (${appInfo.versionCode}) · ${appInfo.distChannel === "play" ? "Google Play" : "Instalación directa"}`
                      : "Comprobar si hay una versión nueva"}
                  </Text>
                </View>
                <PillButton
                  label={checkingUpdate ? "…" : "Buscar"}
                  icon="refresh-outline"
                  size="sm"
                  variant="secondary"
                  isLoading={checkingUpdate}
                  onPress={() => void handleCheckUpdate()}
                />
              </View>
            ) : null}
          </View>
        </Widget>

        {portals.length > 1 ? (
          <Widget title="Cambiar de portal" description={`${portals.length} clientes disponibles`} flush>
            <View className="gap-1">
              {portals.map((entry) => {
                const active = entry.client.id === activeEntry?.client.id;
                return (
                  <ScalePressable
                    key={entry.client.id}
                    onPress={() => {
                      void selectPortal(entry.client.id);
                      router.back();
                    }}
                    scaleTo={0.98}
                    className="flex-row items-center gap-3 rounded-2xl px-2.5 py-2.5"
                  >
                    <PortalLogo client={entry.client} size={36} />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                        {entry.client.name}
                      </Text>
                      <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                        {entry.client.industry || "Portal activo"}
                      </Text>
                    </View>
                    {entry.alerts ? (
                      <Tone label={`${entry.alerts} pend.`} tone="warning" />
                    ) : active ? (
                      <PortalIcon name="circle-check-fill" size={18} color={accent} />
                    ) : (
                      <PortalIcon name="chevron-right" size={15} color={muted} />
                    )}
                  </ScalePressable>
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
          onPress={() =>
            confirmAction({
              title: "¿Cerrar sesión?",
              message: "Volverás a la pantalla de acceso.",
              confirmLabel: "Cerrar sesión",
              onConfirm: () => {
                router.back();
                return signOut();
              },
            })
          }
        />

        <Text className="text-center text-[11px] text-muted">
          Schwarck Dev · Portal móvil v{appInfo?.versionName ?? "1.1.0"}
          {appInfo ? ` (${appInfo.versionCode})` : ""}
        </Text>
        </ScrollView>
      </ScrollShadow>
    </View>
  );
}
