import { useRouter } from "expo-router";
import {
  Chip,
  ListGroup,
  ScrollShadow,
  Separator,
  Switch as HeroSwitch,
  useThemeColor,
} from "heroui-native";
import type { ComponentRef, JSX, RefObject } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Modal, Pressable, ScrollView, Text, View } from "react-native";
import type { NativeScrollEvent, NativeSyntheticEvent } from "react-native";
import Animated, {
  Easing,
  runOnJS,
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import type { SharedValue } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useUniwind } from "uniwind";

import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import {
  PortalLogo,
  ScalePressable,
  TIMING_SHEET,
  TIMING_SMOOTH,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import {
  businessSummary,
  clockText,
  elapsedMs,
  ngMoneyShort,
  runningEntry,
  taskKey,
} from "@/lib/negocio-calc";
import { totalUnread, useChatRead } from "@/lib/chat-read";
import { useNegocio, useTicker } from "@/lib/negocio-store";
import { hapticTap, usePortal } from "@/lib/portal-store";
import type { ActiveOverlay } from "@/lib/types";

const TAB_ITEMS: {
  name: string;
  label: string;
  icon: PortalIconName;
  iconActive: PortalIconName;
}[] = [
  { name: "index", label: "Inicio", icon: "house", iconActive: "house-fill" },
  { name: "cronologia", label: "Cronología", icon: "list-timeline", iconActive: "list-timeline" },
  { name: "marketing", label: "Marketing", icon: "chart-column", iconActive: "chart-column" },
  { name: "recursos", label: "Recursos", icon: "folder", iconActive: "folder-fill" },
  { name: "peticiones", label: "Peticiones", icon: "tray", iconActive: "tray" },
];

const tabReselectListeners = new Set<(tab: string) => void>();

function emitTabReselect(tab: string): void {
  tabReselectListeners.forEach((fn) => fn(tab));
}

/** Hook de navegación por pestaña: spacing superior limpio + scroll-to-top al tocar la pestaña activa. */
export function useHideOnScroll(tabName?: string): {
  headerHidden: SharedValue<number>;
  onScroll: (e: NativeSyntheticEvent<NativeScrollEvent>) => void;
  topPadding: number;
  scrollRef: RefObject<ComponentRef<typeof ScrollView> | null>;
} {
  const insets = useSafeAreaInsets();
  const headerHidden = useSharedValue(0);
  const scrollRef = useRef<ComponentRef<typeof ScrollView> | null>(null);

  useEffect(() => {
    if (!tabName) return;
    const listener = (target: string) => {
      if (target !== tabName) return;
      scrollRef.current?.scrollTo({ y: 0, animated: true });
    };
    tabReselectListeners.add(listener);
    return () => {
      tabReselectListeners.delete(listener);
    };
  }, [tabName]);

  const onScroll = () => {
    // La barra superior fue integrada en el dock inferior expandible estilo Linear.
  };

  return {
    headerHidden,
    onScroll,
    topPadding: insets.top + 14,
    scrollRef,
  };
}

/** Mantenido por compatibilidad; ahora todas las acciones viven en el dock inferior expandible estilo Linear. */
export function FloatingTopBar(_props: {
  section: string;
  headerHidden?: SharedValue<number>;
}): JSX.Element | null {
  return null;
}

/** Panel expandible estilo Linear que emerge sobre el dock inferior con HeroUI Native ListGroup y ScrollShadow. */
function LinearCommandPanel({
  open,
  onClose,
  activeRouteName,
  onSelectTab,
}: {
  open: boolean;
  onClose: () => void;
  activeRouteName: string;
  onSelectTab: (tabName: string) => void;
}): JSX.Element | null {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { theme } = useUniwind();
  const {
    activeEntry,
    portals,
    data,
    studio,
    mode,
    unreadCount,
    userName,
    dockShowLabels,
    openOverlay,
    setThemePref,
    setDockShowLabels,
    enterDemo,
    refresh,
    signOut,
  } = usePortal();

  const surfaceColor = useThemeColor("surface");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const danger = useThemeColor("danger");
  const ng = useNegocio();
  const ngRunning = runningEntry(ng.data);
  const ngSummary = useMemo(
    () => (ng.data && !ngRunning ? businessSummary(ng.data, "month") : null),
    [ng.data, ngRunning],
  );
  const ngBase = ng.data?.settings.currency || "USD";
  const ngDescription = ngRunning
    ? "Cronometrando · " + clockText(elapsedMs(ngRunning))
    : ng.source === "none"
      ? "Conecta el panel de schwarckdev.com"
      : ngSummary && ngSummary.receivable > 0
        ? "Por cobrar " +
          ngMoneyShort(ngSummary.receivable, ngBase) +
          (ngSummary.overdueCount
            ? " · " + ngSummary.overdueCount + (ngSummary.overdueCount === 1 ? " vencida" : " vencidas")
            : "")
        : "Facturas, gastos, tareas y horas";

  const progress = useSharedValue(0);
  const closingRef = useRef(false);

  useEffect(() => {
    if (open) {
      closingRef.current = false;
      progress.set(0);
      progress.set(withTiming(1, TIMING_SHEET));
    }
  }, [open, progress]);

  const dismiss = (after?: () => void) => {
    if (closingRef.current) return;
    closingRef.current = true;
    progress.set(
      withTiming(0, { duration: 170, easing: Easing.out(Easing.cubic) }, (finished) => {
        if (finished) {
          runOnJS(onClose)();
          if (after) runOnJS(after)();
        }
      }),
    );
  };

  const backdropStyle = useAnimatedStyle(() => ({
    opacity: progress.value,
  }));

  const panelStyle = useAnimatedStyle(() => ({
    opacity: progress.value,
    transform: [
      { translateY: (1 - progress.value) * 26 },
      { scale: 0.96 + progress.value * 0.04 },
    ],
  }));

  const openAfterClose = (overlay: ActiveOverlay) => {
    void hapticTap();
    dismiss(() => openOverlay(overlay));
  };

  const chatRead = useChatRead(data?.client.id);
  const chatCount = useMemo(
    () => totalUnread(data?.comments ?? [], chatRead, studio),
    [data?.comments, chatRead, studio],
  );

  const meetingsCount = useMemo(() => {
    return (data?.meetings ?? []).filter(
      (m) => m.status === "confirmed" || m.status === "requested",
    ).length;
  }, [data?.meetings]);

  const primaryProject = useMemo(() => {
    return (data?.projects ?? []).find((p) => !p.hidden) ?? null;
  }, [data?.projects]);

  const projectPct = useMemo(() => {
    if (!primaryProject) return null;
    const stages = primaryProject.stages ?? [];
    if (stages.length > 0) {
      return Math.round((stages.filter((s) => s.done).length / stages.length) * 100);
    }
    if (primaryProject.tasks_total && primaryProject.tasks_total > 0) {
      return Math.round(((primaryProject.tasks_done ?? 0) / primaryProject.tasks_total) * 100);
    }
    return null;
  }, [primaryProject]);

  if (!open) return null;

  const canSwitch = portals.length > 1;
  const dockBg = theme === "dark" ? "rgba(22, 22, 26, 0.96)" : "rgba(255, 255, 255, 0.98)";
  const bottomInset = Math.max(18, insets.bottom + 10);

  return (
    <Modal
      visible={open}
      transparent
      statusBarTranslucent
      animationType="none"
      onRequestClose={() => dismiss()}
    >
      <View
        style={{
          paddingTop: Math.max(24, insets.top + 12),
          paddingBottom: bottomInset,
          paddingHorizontal: 10,
        }}
        className="flex-1 justify-end"
      >
        <Animated.View style={backdropStyle} className="absolute inset-0 bg-black/55">
          <Pressable className="flex-1" onPress={() => dismiss()} />
        </Animated.View>

        {/* Panel flotante estilo Linear */}
        <Animated.View
          style={[
            panelStyle,
            {
              maxHeight: "78%",
              shadowColor: "#000",
              shadowOpacity: theme === "dark" ? 0.58 : 0.22,
              shadowRadius: 28,
              shadowOffset: { width: 0, height: 12 },
              elevation: 20,
            },
          ]}
          className="overflow-hidden rounded-[28px] border border-border bg-surface"
        >
          {/* Cabecera del espacio de trabajo */}
          <View className="flex-row items-center gap-3 px-4 pb-3 pt-3.5">
            <PortalLogo client={activeEntry?.client} size={38} />
            <View className="min-w-0 flex-1">
              <View className="flex-row items-center gap-1.5">
                <Text
                  className="text-[15.5px] font-bold tracking-tight text-foreground"
                  numberOfLines={1}
                >
                  {activeEntry?.client.name || "Schwarck"}
                </Text>
                <Chip
                  size="sm"
                  variant="soft"
                  color={studio ? "accent" : "default"}
                  className="px-2 py-0.5"
                >
                  <Chip.Label className="text-[10px] font-semibold">
                    {studio ? "Estudio" : "Cliente"}
                    {mode !== "live" ? " · Demo" : ""}
                  </Chip.Label>
                </Chip>
              </View>
              <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={1}>
                {userName || activeEntry?.member.email || "Sesión activa"}
              </Text>
            </View>

            <View className="flex-row items-center gap-1.5">
              {canSwitch ? (
                <ScalePressable
                  onPress={() => openAfterClose({ type: "portales" })}
                  scaleTo={0.94}
                  accessibilityLabel="Cambiar portal"
                  className="flex-row items-center gap-1 rounded-full border border-border bg-surface-secondary px-2.5 py-1.5"
                >
                  <PortalIcon name="arrows-opposite-to-dots" size={13} color={fg} />
                  <Text className="text-[11px] font-semibold text-foreground">Cambiar</Text>
                </ScalePressable>
              ) : null}
              {studio && canSwitch ? (
                <ScalePressable
                  onPress={() => openAfterClose({ type: "todos" })}
                  scaleTo={0.94}
                  accessibilityLabel="Hoy en todos los portales"
                  className="h-8 w-8 items-center justify-center rounded-full border border-border bg-surface-secondary"
                >
                  <PortalIcon name="sun" size={14} color={fg} />
                </ScalePressable>
              ) : null}
            </View>
          </View>

          <Separator />

          {/* Contenido con ScrollShadow nativo de HeroUI */}
          <ScrollShadow size={28} color={surfaceColor} className="shrink">
            <ScrollView
              showsVerticalScrollIndicator={false}
              contentContainerStyle={{ padding: 12, gap: 12 }}
            >
              {/* Paleta de comandos: acciones, pantallas, Negocio y búsqueda */}
              <ScalePressable
                onPress={() => openAfterClose({ type: "comando" })}
                scaleTo={0.985}
                accessibilityLabel="Abrir paleta de comandos"
                className="flex-row items-center gap-2.5 rounded-[18px] border border-border bg-surface-secondary px-3.5 py-3"
              >
                <PortalIcon name="magnifier" size={15} color={muted} />
                <Text className="flex-1 text-[13px] text-muted" numberOfLines={1}>
                  Buscar o ejecutar un comando…
                </Text>
                <View className="flex-row items-center gap-1 rounded-lg border border-border bg-surface px-1.5 py-0.5">
                  <PortalIcon name="keyboard" size={11} color={muted} />
                  <Text className="text-[10px] font-bold text-muted">Comandos</Text>
                </View>
              </ScalePressable>

              {/* Fila de 4 comandos rápidos estilo Linear */}
              <View className="flex-row gap-2">
                <ScalePressable
                  onPress={() => openAfterClose({ type: "chat" })}
                  scaleTo={0.96}
                  className="relative flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
                >
                  <PortalIcon
                    name={chatCount > 0 ? "comments-dot" : "comments"}
                    size={18}
                    color={accent}
                  />
                  <Text className="text-[11px] font-semibold text-foreground">Chat</Text>
                  {chatCount > 0 ? (
                    <View
                      style={{ backgroundColor: hexWithAlpha(accent, 0.16) }}
                      className="absolute right-2 top-2 rounded-full px-1.5 py-0.5"
                    >
                      <Text style={{ color: accent }} className="text-[9px] font-bold">
                        {chatCount > 99 ? "99+" : chatCount}
                      </Text>
                    </View>
                  ) : null}
                </ScalePressable>

                <ScalePressable
                  onPress={() => openAfterClose({ type: "buscar" })}
                  scaleTo={0.96}
                  className="flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
                >
                  <PortalIcon name="magnifier" size={18} color={fg} />
                  <Text className="text-[11px] font-semibold text-foreground">Buscar</Text>
                </ScalePressable>

                <ScalePressable
                  onPress={() => openAfterClose({ type: studio ? "revisar" : "novedades" })}
                  scaleTo={0.96}
                  className="relative flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
                >
                  <PortalIcon name="bell" size={18} color={unreadCount > 0 ? danger : fg} />
                  <Text className="text-[11px] font-semibold text-foreground" numberOfLines={1}>
                    {studio ? "Revisar" : "Avisos"}
                  </Text>
                  {unreadCount > 0 ? (
                    <View className="absolute right-2 top-2 min-w-[16px] items-center justify-center rounded-full bg-danger px-1 py-0.5">
                      <Text className="text-[9px] font-bold leading-[11px] text-white">
                        {unreadCount > 9 ? "9+" : unreadCount}
                      </Text>
                    </View>
                  ) : null}
                </ScalePressable>

                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    dismiss(() => router.push("/perfil"));
                  }}
                  scaleTo={0.96}
                  className="flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
                >
                  <PortalIcon name="person" size={18} color={fg} />
                  <Text className="text-[11px] font-semibold text-foreground">Perfil</Text>
                </ScalePressable>
              </View>

              {/* Módulos y herramientas del portal con HeroUI Native ListGroup */}
              <View className="gap-1.5">
                <Text className="px-1.5 text-[10.5px] font-semibold uppercase tracking-[0.8px] text-muted">
                  Espacio de trabajo
                </Text>
                <ListGroup variant="secondary" className="rounded-[20px] border border-border">
                  {ng.available ? (
                    <>
                      <ListGroup.Item
                        onPress={() => {
                          void hapticTap();
                          dismiss(() => router.push("/negocio"));
                        }}
                      >
                        <ListGroup.ItemPrefix>
                          <PortalIcon
                            name={ngRunning ? "stopwatch" : "briefcase"}
                            size={17}
                            color={accent}
                          />
                        </ListGroup.ItemPrefix>
                        <ListGroup.ItemContent>
                          <ListGroup.ItemTitle className="text-[13.5px]">Negocio</ListGroup.ItemTitle>
                          <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
                            {ngDescription}
                          </ListGroup.ItemDescription>
                        </ListGroup.ItemContent>
                        <ListGroup.ItemSuffix>
                          {ng.source === "demo" ? (
                            <Chip size="sm" variant="soft" color="default" className="px-2 py-0.5">
                              <Chip.Label className="text-[10px] font-bold">Demo</Chip.Label>
                            </Chip>
                          ) : ng.pending ? (
                            <Chip size="sm" variant="soft" color="warning" className="px-2 py-0.5">
                              <Chip.Label className="text-[10px] font-bold">{ng.pending}</Chip.Label>
                            </Chip>
                          ) : (
                            <PortalIcon name="chevron-right" size={14} color={muted} />
                          )}
                        </ListGroup.ItemSuffix>
                      </ListGroup.Item>

                      <Separator className="mx-3.5" />
                    </>
                  ) : null}

                  <ListGroup.Item onPress={() => openAfterClose({ type: "proyecto" })}>
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="sparkles" size={17} color={accent} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">Proyecto</ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]">
                        {primaryProject
                          ? `${primaryProject.name}${projectPct != null ? ` · ${projectPct}%` : ""}`
                          : "Etapas, hitos y horas del mes"}
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item onPress={() => openAfterClose({ type: "reuniones" })}>
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="video" size={17} color={fg} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">Reuniones</ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]">
                        Agenda, salas y solicitudes
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix>
                      {meetingsCount > 0 ? (
                        <Chip size="sm" variant="soft" color="accent" className="px-2 py-0.5">
                          <Chip.Label className="text-[10.5px] font-bold">
                            {meetingsCount}
                          </Chip.Label>
                        </Chip>
                      ) : (
                        <PortalIcon name="chevron-right" size={14} color={muted} />
                      )}
                    </ListGroup.ItemSuffix>
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item onPress={() => openAfterClose({ type: "informe" })}>
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="chart-line" size={17} color={fg} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">
                        Informe del mes
                      </ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]">
                        Resumen ejecutivo y compartir
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item onPress={() => openAfterClose({ type: "personalizar-inicio" })}>
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="sliders-vertical" size={17} color={fg} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">
                        Personalizar Inicio
                      </ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]">
                        Activa y ordena tus bloques
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item
                    onPress={() =>
                      openAfterClose(
                        studio ? { type: "crear-menu" } : { type: "enviar", taskId: null },
                      )
                    }
                  >
                    <ListGroup.ItemPrefix>
                      <PortalIcon
                        name={studio ? "circle-plus" : "paper-plane"}
                        size={17}
                        color={accent}
                      />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">
                        {studio ? "Crear en el portal" : "Enviar a Schwarck"}
                      </ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]">
                        {studio
                          ? "Aviso, trabajo, pieza, petición o reunión"
                          : "Comparte archivos, enlaces o notas"}
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                  </ListGroup.Item>
                </ListGroup>
              </View>

              {/* Controles rápidos de interfaz y sesión */}
              <View className="gap-1.5">
                <Text className="px-1.5 text-[10.5px] font-semibold uppercase tracking-[0.8px] text-muted">
                  Preferencias rápidas
                </Text>
                <ListGroup variant="secondary" className="rounded-[20px] border border-border">
                  <ListGroup.Item
                    onPress={() => {
                      void hapticTap();
                      void setThemePref(theme === "dark" ? "light" : "dark");
                    }}
                  >
                    <ListGroup.ItemPrefix>
                      <PortalIcon name={theme === "dark" ? "moon" : "sun"} size={17} color={fg} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">
                        Tema oscuro
                      </ListGroup.ItemTitle>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix>
                      <HeroSwitch
                        isSelected={theme === "dark"}
                        onSelectedChange={(next) => {
                          void hapticTap();
                          void setThemePref(next ? "dark" : "light");
                        }}
                      />
                    </ListGroup.ItemSuffix>
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item
                    onPress={() => {
                      void hapticTap();
                      void setDockShowLabels(!dockShowLabels);
                    }}
                  >
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="layout-cells-large" size={17} color={fg} />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">
                        Etiquetas en barra
                      </ListGroup.ItemTitle>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix>
                      <HeroSwitch
                        isSelected={dockShowLabels}
                        onSelectedChange={(next) => {
                          void hapticTap();
                          void setDockShowLabels(next);
                        }}
                      />
                    </ListGroup.ItemSuffix>
                  </ListGroup.Item>

                  {mode !== "live" ? (
                    <>
                      <Separator className="mx-3.5" />
                      <ListGroup.Item
                        onPress={() => {
                          void hapticTap();
                          dismiss(() => {
                            void enterDemo(!studio);
                          });
                        }}
                      >
                        <ListGroup.ItemPrefix>
                          <PortalIcon name="arrows-opposite-to-dots" size={17} color={accent} />
                        </ListGroup.ItemPrefix>
                        <ListGroup.ItemContent>
                          <ListGroup.ItemTitle className="text-[13.5px]">
                            Cambiar a vista {studio ? "Cliente" : "Estudio"}
                          </ListGroup.ItemTitle>
                          <ListGroup.ItemDescription className="text-[11.5px]">
                            Modo demostración interactivo
                          </ListGroup.ItemDescription>
                        </ListGroup.ItemContent>
                        <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                      </ListGroup.Item>
                    </>
                  ) : null}
                </ListGroup>
              </View>

              {/* Acciones utilitarias al pie */}
              <View className="flex-row items-center gap-2 pt-0.5">
                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    void refresh();
                    dismiss();
                  }}
                  scaleTo={0.96}
                  className="flex-1 flex-row items-center justify-center gap-1.5 rounded-full border border-border bg-surface-secondary py-2.5"
                >
                  <PortalIcon name="arrows-rotate-right" size={14} color={fg} />
                  <Text className="text-[12px] font-semibold text-foreground">Sincronizar</Text>
                </ScalePressable>

                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    dismiss(() => router.push("/perfil"));
                  }}
                  scaleTo={0.96}
                  className="flex-1 flex-row items-center justify-center gap-1.5 rounded-full border border-border bg-surface-secondary py-2.5"
                >
                  <PortalIcon name="gear" size={14} color={fg} />
                  <Text className="text-[12px] font-semibold text-foreground">Ajustes</Text>
                </ScalePressable>

                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    confirmAction({
                      title: "Cerrar sesión",
                      message: "Tendrás que volver a iniciar sesión para acceder al portal.",
                      confirmLabel: "Salir",
                      destructive: true,
                      onConfirm: () => {
                        dismiss(() => {
                          void signOut();
                        });
                      },
                    });
                  }}
                  scaleTo={0.96}
                  className="flex-row items-center justify-center gap-1.5 rounded-full bg-danger/12 px-3.5 py-2.5"
                >
                  <PortalIcon name="arrow-right-from-square" size={14} color={danger} />
                  <Text className="text-[12px] font-semibold text-danger">Salir</Text>
                </ScalePressable>
              </View>
            </ScrollView>
          </ScrollShadow>
        </Animated.View>

        {/* Barra inferior espejada con botón de cierre × estilo Linear para colapsar o saltar de sección */}
        <View
          style={{
            backgroundColor: dockBg,
            shadowColor: "#000",
            shadowOpacity: theme === "dark" ? 0.52 : 0.18,
            shadowRadius: 18,
            shadowOffset: { width: 0, height: 8 },
            elevation: 14,
          }}
          className="mt-2.5 flex-row items-center gap-1.5 rounded-full border border-border p-1.5"
        >
          <ScalePressable
            onPress={() => {
              void hapticTap();
              dismiss();
            }}
            scaleTo={0.94}
            accessibilityLabel="Cerrar menú"
            className="h-10 flex-row items-center gap-1.5 rounded-full bg-foreground px-3.5"
          >
            <PortalIcon name="xmark" size={14} color={surfaceColor} />
            <Text style={{ color: surfaceColor }} className="text-[12px] font-semibold">
              Cerrar
            </Text>
          </ScalePressable>

          <View className="flex-1 flex-row items-center justify-around">
            {TAB_ITEMS.map((item) => {
              const active = item.name === activeRouteName;
              return (
                <ScalePressable
                  key={item.name}
                  onPress={() => {
                    void hapticTap();
                    dismiss(() => onSelectTab(item.name));
                  }}
                  scaleTo={0.92}
                  accessibilityLabel={item.label}
                  className={`h-9 w-9 items-center justify-center rounded-full ${
                    active ? "bg-surface-secondary" : ""
                  }`}
                >
                  <PortalIcon
                    name={active ? item.iconActive : item.icon}
                    size={17}
                    color={active ? accent : muted}
                  />
                </ScalePressable>
              );
            })}
          </View>
        </View>
      </View>
    </Modal>
  );
}

/** Dock flotante inferior estilo Linear con despliegue ascendente del centro de mando + iconos Gravity UI. */
export function FloatingBottomDock({
  state,
  navigateToTab,
}: {
  state: { index: number; routes: { key: string; name: string }[] };
  navigateToTab: (routeKey: string) => void;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { theme } = useUniwind();
  const { activeEntry, data, studio, unreadCount, dockShowLabels, openOverlay } = usePortal();
  const ng = useNegocio();
  const dockChatRead = useChatRead(data?.client.id);
  const dockUnread = useMemo(
    () => (studio ? 0 : totalUnread(data?.comments ?? [], dockChatRead, false)),
    [studio, data?.comments, dockChatRead],
  );
  const running = runningEntry(ng.data);
  const timerLive = Boolean(running?.resumedAt);
  const now = useTicker(timerLive);
  const accentColor = useThemeColor("accent");
  const warningColor = useThemeColor("warning");
  const runningTask = running?.taskId ? ng.data?.tasks.find((t) => t.id === running.taskId) : null;
  const runningProject = running?.projectId
    ? ng.data?.projects.find((x) => x.id === running.projectId)
    : null;
  const runningLabel = runningTask && ng.data
    ? taskKey(runningTask, ng.data) + " · " + runningTask.title
    : runningProject?.name || running?.note || (timerLive ? "Cronometrando" : "En pausa");

  const bg = useThemeColor("background");
  const muted = useThemeColor("muted");
  const accentFg = useThemeColor("accent-foreground");

  const [menuOpen, setMenuOpen] = useState(false);
  const [tabsTrackW, setTabsTrackW] = useState(0);
  const activeRouteName = state.routes[state.index]?.name ?? "index";
  const activeTabIdx = Math.max(
    0,
    TAB_ITEMS.findIndex((t) => t.name === activeRouteName),
  );

  const indicatorX = useSharedValue(0);
  const tabSlotW = tabsTrackW > 0 ? tabsTrackW / TAB_ITEMS.length : 0;

  useEffect(() => {
    if (tabSlotW <= 0) return;
    indicatorX.set(withTiming(activeTabIdx * tabSlotW, TIMING_SMOOTH));
  }, [activeTabIdx, tabSlotW, indicatorX]);

  const indicatorStyle = useAnimatedStyle(() => ({
    width: tabSlotW,
    transform: [{ translateX: indicatorX.value }],
    opacity: tabSlotW > 0 ? 1 : 0,
  }));

  const marketingBadge = studio
    ? (data?.content ?? []).filter(
        (c) => c.client_verdict === "changes" || c.client_verdict === "rejected",
      ).length
    : (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict).length;
  const tasksBadge = studio
    ? (data?.tasks ?? []).filter((t) => t.status === "submitted").length +
      (data?.submissions ?? []).filter((s) => !s.seen_at && !s.task_id).length
    : (data?.tasks ?? []).filter((t) => t.status === "pending").length;

  const badges: Record<string, number> = {
    marketing: marketingBadge,
    peticiones: tasksBadge,
  };

  const glassBg = theme === "dark" ? "rgba(22, 22, 26, 0.94)" : "rgba(255, 255, 255, 0.96)";

  function handleSelectTabByName(tabName: string): void {
    const route = state.routes.find((r) => r.name === tabName);
    if (!route) return;
    if (tabName === activeRouteName) {
      emitTabReselect(tabName);
    } else {
      navigateToTab(route.key);
    }
  }

  return (
    <>
      <View
        pointerEvents="box-none"
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          paddingBottom: Math.max(18, insets.bottom + 10),
          paddingHorizontal: 10,
        }}
        className="flex-row items-center justify-center gap-2"
      >
        <View
          style={{
            backgroundColor: glassBg,
            shadowColor: "#000",
            shadowOpacity: theme === "dark" ? 0.52 : 0.16,
            shadowRadius: 20,
            shadowOffset: { width: 0, height: 8 },
            elevation: 12,
          }}
          className="flex-1 flex-row items-center rounded-full border border-border p-1"
        >
          {/* Disparador del menú expandible Linear (avatar del espacio + indicador) */}
          <ScalePressable
            onPress={() => {
              void hapticTap();
              setMenuOpen(true);
            }}
            scaleTo={0.94}
            accessibilityLabel="Abrir menú del portal y ajustes"
            className="relative flex-row items-center gap-1 rounded-full py-0.5 pl-0.5 pr-1.5"
          >
            <PortalLogo client={activeEntry?.client} size={34} />
            <PortalIcon name="chevron-up" size={11} color={muted} />
            {unreadCount > 0 ? (
              <View className="absolute -top-0.5 left-6 min-w-[15px] items-center justify-center rounded-full bg-danger px-1">
                <Text className="text-[8.5px] font-bold leading-[13px] text-white">
                  {unreadCount > 9 ? "9+" : unreadCount}
                </Text>
              </View>
            ) : null}
          </ScalePressable>

          <Separator orientation="vertical" className="mx-0.5 h-5" />

          {/* Pista de las 5 secciones principales con píldora deslizante */}
          <View
            onLayout={(e) => setTabsTrackW(e.nativeEvent.layout.width)}
            className="relative flex-1 flex-row items-center"
          >
            <Animated.View
              pointerEvents="none"
              style={[
                indicatorStyle,
                {
                  position: "absolute",
                  top: 0,
                  bottom: 0,
                  left: 0,
                },
              ]}
              className="rounded-full bg-foreground"
            />

            {TAB_ITEMS.map((item, idx) => {
              const route = state.routes.find((r) => r.name === item.name);
              const isFocused = idx === activeTabIdx;
              const badge = badges[item.name] || 0;

              return (
                <ScalePressable
                  key={item.name}
                  scaleTo={0.95}
                  accessibilityLabel={item.label}
                  onPress={() => {
                    if (!route) return;
                    void hapticTap();
                    if (isFocused) {
                      emitTabReselect(item.name);
                    } else {
                      navigateToTab(route.key);
                    }
                  }}
                  className={`relative z-10 flex-1 items-center justify-center rounded-full ${
                    dockShowLabels ? "gap-0.5 py-2" : "py-2.5"
                  }`}
                >
                  <PortalIcon
                    name={isFocused ? item.iconActive : item.icon}
                    size={dockShowLabels ? 17 : 19}
                    color={isFocused ? bg : muted}
                  />
                  {dockShowLabels ? (
                    <Text
                      numberOfLines={1}
                      style={{ color: isFocused ? bg : muted }}
                      className="text-[9px] font-semibold tracking-[-0.2px]"
                    >
                      {item.label}
                    </Text>
                  ) : null}
                  {badge > 0 && !isFocused ? (
                    <View
                      className={`absolute min-w-[14px] items-center justify-center rounded-full bg-danger px-1 ${
                        dockShowLabels ? "right-[8%] top-0.5" : "right-[14%] top-1"
                      }`}
                    >
                      <Text className="text-[8px] font-bold leading-[12px] text-white">
                        {badge > 9 ? "9+" : badge}
                      </Text>
                    </View>
                  ) : null}
                </ScalePressable>
              );
            })}
          </View>
        </View>

        {/* Botón rápido circular: Crear (Estudio) o Chat/Enviar (Cliente) */}
        <ScalePressable
          onPress={() => {
            void hapticTap();
            openOverlay(studio ? { type: "crear-menu" } : { type: "chat" });
          }}
          scaleTo={0.94}
          accessibilityLabel={studio ? "Crear en el portal" : "Abrir chat con Schwarck"}
          style={{
            shadowColor: "#000",
            shadowOpacity: 0.34,
            shadowRadius: 14,
            shadowOffset: { width: 0, height: 6 },
            elevation: 12,
          }}
          className="h-12 w-12 shrink-0 items-center justify-center rounded-full bg-accent"
        >
          <PortalIcon name={studio ? "plus" : "comments"} size={19} color={accentFg} />
          {dockUnread > 0 ? (
            <View className="absolute -right-0.5 -top-0.5 min-w-[17px] items-center justify-center rounded-full border-2 border-background bg-danger px-1">
              <Text className="text-[9px] font-bold leading-[12px] text-white">
                {dockUnread > 9 ? "9+" : dockUnread}
              </Text>
            </View>
          ) : null}
        </ScalePressable>
      </View>

      {running ? (
        <View
          pointerEvents="box-none"
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            bottom: Math.max(18, insets.bottom + 10) + (dockShowLabels ? 66 : 62),
          }}
          className="items-center"
        >
          <ScalePressable
            onPress={() => {
              void hapticTap();
              router.push({ pathname: "/negocio", params: { s: "horas" } });
            }}
            scaleTo={0.96}
            accessibilityLabel="Temporizador en marcha: abrir horas"
            style={{
              backgroundColor: glassBg,
              borderColor: hexWithAlpha(timerLive ? accentColor : warningColor, 0.45),
              shadowColor: "#000",
              shadowOpacity: theme === "dark" ? 0.45 : 0.14,
              shadowRadius: 12,
              shadowOffset: { width: 0, height: 4 },
              elevation: 9,
            }}
            className="max-w-[78%] flex-row items-center gap-2 rounded-full border px-3 py-1.5"
          >
            <View
              style={{ backgroundColor: timerLive ? accentColor : warningColor }}
              className="h-2 w-2 rounded-full"
            />
            <Text
              style={{ fontVariant: ["tabular-nums"] }}
              className="text-[12.5px] font-bold text-foreground"
            >
              {clockText(elapsedMs(running, now))}
            </Text>
            <Text className="shrink text-[11.5px] text-muted" numberOfLines={1}>
              {runningLabel}
            </Text>
          </ScalePressable>
        </View>
      ) : null}

      <LinearCommandPanel
        open={menuOpen}
        onClose={() => setMenuOpen(false)}
        activeRouteName={activeRouteName}
        onSelectTab={handleSelectTabByName}
      />
    </>
  );
}
