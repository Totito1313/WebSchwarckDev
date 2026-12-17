import { type Href, usePathname, useRouter } from "expo-router";
import { Chip, ListGroup, ScrollShadow, Separator, useThemeColor } from "heroui-native";
import type { ComponentRef, JSX, RefObject } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { BackHandler, Pressable, ScrollView, Text, View, useWindowDimensions } from "react-native";
import type { NativeScrollEvent, NativeSyntheticEvent } from "react-native";
import Animated, {
  interpolate,
  runOnJS,
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import type { SharedValue } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useUniwind } from "uniwind";

import { BlurSurface } from "@/components/BlurSurface";
import { PortalIcon } from "@/components/PortalIcon";
import { projectKey, useCustomerName } from "@/components/ProjectHeader";
import { useScreenEmbedded } from "@/components/ScreenEmbed";
import type { PortalIconName } from "@/components/PortalIcon";
import {
  PortalLogo,
  PortalSwitch,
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
import { dueLeads } from "@/lib/negocio-leads";
import { todayIso } from "@/lib/format";
import { totalUnread, useChatRead } from "@/lib/chat-read";
import { useNegocio, useNegocioSync, useTicker } from "@/lib/negocio-store";
import { groupOf, groupPortals } from "@/lib/portal-groups";
import { hapticTap, usePortal } from "@/lib/portal-store";
import type { ActiveOverlay } from "@/lib/types";

const TAB_ITEMS: {
  name: string;
  label: string;
  icon: PortalIconName;
  iconActive: PortalIconName;
}[] = [
  { name: "index", label: "Inicio", icon: "house", iconActive: "house-fill" },
  { name: "agenda", label: "Agenda", icon: "calendar", iconActive: "calendar" },
  { name: "empresa", label: "Empresa", icon: "briefcase", iconActive: "briefcase" },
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
  const embedded = useScreenEmbedded();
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
    topPadding: embedded ? 10 : insets.top + 14,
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
function DockPanelContent({ dismiss }: { dismiss: (after?: () => void) => void }): JSX.Element {
  const router = useRouter();
  const { theme } = useUniwind();
  const {
    activeEntry,
    data,
    studio,
    mode,
    totalPortalAlerts,
    dnd,
    dndStatus,
    userName,
    can,
    openOverlay,
    setThemePref,
    updateDnd,
    enterDemo,
    refresh,
    signOut,
  } = usePortal();

  const surfaceColor = useThemeColor("surface");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const danger = useThemeColor("danger");
  const warning = useThemeColor("warning");
  const ng = useNegocio();
  const ngSync = useNegocioSync();
  const ngRunning = runningEntry(ng.data);
  const ngSummary = useMemo(
    () => (ng.data ? businessSummary(ng.data, "month") : null),
    [ng.data]
  );
  const ngAlertCount = useMemo(() => {
    if (!studio || !ng.data) return 0;
    const today = todayIso();
    const overdueInv = ngSummary?.overdueCount ?? 0;
    const leads = dueLeads(ng.data, today).length;
    const overdueTasks = ng.data.tasks.filter(
      (t) => t.status !== "done" && Boolean(t.dueDate) && t.dueDate! <= today,
    ).length;
    return overdueInv + leads + overdueTasks;
  }, [studio, ng.data, ngSummary?.overdueCount]);
  const unifiedAlerts = totalPortalAlerts + ngAlertCount;
  const ngBase = ng.data?.settings.currency || "USD";
  const ngDescription = ngRunning
    ? "Cronometrando · " + clockText(elapsedMs(ngRunning))
    : ng.source === "none"
      ? "Conecta el panel de schwarckdev.com"
      : ngSummary && ngSummary.receivable > 0
        ? "Por cobrar " +
          ngMoneyShort(ngSummary.receivable, ngBase) +
          (ngSummary.overdueCount
            ? " · " +
              ngSummary.overdueCount +
              (ngSummary.overdueCount === 1 ? " vencida" : " vencidas")
            : "")
        : "Facturas, gastos, tareas y horas";

  const openAfterClose = (overlay: ActiveOverlay) => {
    void hapticTap();
    // Abre el destino al instante mientras el panel se pliega en paralelo (sin doble espera de 240ms).
    dismiss();
    openOverlay(overlay);
  };

  const chatRead = useChatRead(data?.client.id);
  const chatCount = useMemo(
    () => totalUnread(data?.comments ?? [], chatRead, studio),
    [data?.comments, chatRead, studio]
  );

  const meetingsCount = useMemo(() => {
    return (data?.meetings ?? []).filter(
      (m) => m.status === "confirmed" || m.status === "requested"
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

  return (
    <View className="flex-1">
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
          <ScalePressable
            onPress={() => {
              void hapticTap();
              dismiss();
            }}
            scaleTo={0.92}
            accessibilityLabel="Plegar el panel"
            className="h-8 w-8 items-center justify-center rounded-full border border-border bg-surface-secondary"
          >
            <PortalIcon name="chevron-down" size={14} color={fg} />
          </ScalePressable>
        </View>
      </View>

      <Separator />

      {/* Contenido con ScrollShadow nativo de HeroUI */}
      <ScrollShadow size={28} color={surfaceColor} className="shrink">
        <ScrollView
          showsVerticalScrollIndicator={false}
          contentContainerStyle={{ padding: 12, gap: 12 }}
        >
          <ProjectSwitcher dismiss={dismiss} />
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
              onPress={() => openAfterClose({ type: "notificaciones" })}
              scaleTo={0.96}
              className="relative flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
            >
              <PortalIcon
                name={dndStatus.active ? "bell-slash" : "bell"}
                size={18}
                color={dndStatus.active ? warning : unifiedAlerts > 0 ? danger : fg}
              />
              <Text className="text-[11px] font-semibold text-foreground" numberOfLines={1}>
                {studio ? "Bandeja" : "Avisos"}
              </Text>
              {unifiedAlerts > 0 ? (
                <View
                  style={dndStatus.active ? { backgroundColor: warning } : undefined}
                  className={`absolute right-2 top-2 min-w-[16px] items-center justify-center rounded-full px-1 py-0.5 ${
                    dndStatus.active ? "" : "bg-danger"
                  }`}
                >
                  <Text className="text-[9px] font-bold leading-[11px] text-white">
                    {unifiedAlerts > 99 ? "99+" : unifiedAlerts}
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
                      ) : ngSync.pending ? (
                        <Chip size="sm" variant="soft" color="warning" className="px-2 py-0.5">
                          <Chip.Label className="text-[10px] font-bold">{ngSync.pending}</Chip.Label>
                        </Chip>
                      ) : (
                        <PortalIcon name="chevron-right" size={14} color={muted} />
                      )}
                    </ListGroup.ItemSuffix>
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />

                  <ListGroup.Item
                    onPress={() => {
                      void hapticTap();
                      dismiss(() => router.push({ pathname: "/negocio", params: { s: "portales" } }));
                    }}
                  >
                    <ListGroup.ItemPrefix>
                      <PortalIcon name="globe" size={17} color="#00b8d4" />
                    </ListGroup.ItemPrefix>
                    <ListGroup.ItemContent>
                      <ListGroup.ItemTitle className="text-[13.5px]">Portales y accesos</ListGroup.ItemTitle>
                      <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
                        Crear portales, permisos, usuarios, MCP y QR
                      </ListGroup.ItemDescription>
                    </ListGroup.ItemContent>
                    <ListGroup.ItemSuffix iconProps={{ size: 15, color: muted }} />
                  </ListGroup.Item>

                  <Separator className="mx-3.5" />
                </>
              ) : null}

              {can("project.view") ? (
                <>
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
                </>
              ) : null}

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
                      <Chip.Label className="text-[10.5px] font-bold">{meetingsCount}</Chip.Label>
                    </Chip>
                  ) : (
                    <PortalIcon name="chevron-right" size={14} color={muted} />
                  )}
                </ListGroup.ItemSuffix>
              </ListGroup.Item>

              {can("metrics.view") ? (
                <>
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
                </>
              ) : null}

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

              {studio || can("send") ? (
                <>
                  <Separator className="mx-3.5" />

                  <ListGroup.Item
                    onPress={() =>
                      openAfterClose(studio ? { type: "crear-menu" } : { type: "enviar", taskId: null })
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
                </>
              ) : null}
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
                  <ListGroup.ItemTitle className="text-[13.5px]">Tema oscuro</ListGroup.ItemTitle>
                </ListGroup.ItemContent>
                <ListGroup.ItemSuffix>
                  <PortalSwitch
                    isSelected={theme === "dark"}
                    onSelectedChange={(next) => void setThemePref(next ? "dark" : "light")}
                    icons={{ on: "moon", off: "sun", offColor: "#f59e0b" }}
                    accessibilityLabel="Tema oscuro"
                  />
                </ListGroup.ItemSuffix>
              </ListGroup.Item>

              <Separator className="mx-3.5" />

              <ListGroup.Item
                onPress={() => openAfterClose({ type: "notificaciones", openDnd: true })}
              >
                <ListGroup.ItemPrefix>
                  <PortalIcon
                    name={dndStatus.active ? "bell-slash" : "bell"}
                    size={17}
                    color={dndStatus.active ? warning : fg}
                  />
                </ListGroup.ItemPrefix>
                <ListGroup.ItemContent>
                  <ListGroup.ItemTitle className="text-[13.5px]">
                    No molestar / Turno
                  </ListGroup.ItemTitle>
                  <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
                    {dndStatus.summary}
                  </ListGroup.ItemDescription>
                </ListGroup.ItemContent>
                <ListGroup.ItemSuffix>
                  <PortalSwitch
                    isSelected={dndStatus.active || dnd.enabled}
                    onSelectedChange={(next) =>
                      void updateDnd(
                        next
                          ? { enabled: true }
                          : { enabled: false, pausedUntil: null },
                      )
                    }
                    icons={{ on: "bell-slash", off: "bell", onColor: warning }}
                    accessibilityLabel="Modo No molestar"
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
    </View>
  );
}

/**
 * Proyectos del estudio agrupados por cliente, como los equipos de Linear: los
 * de un mismo cliente van juntos y anidados (Nutrición Boreal → Boreal
 * Fisioterapia). Tocar uno cambia de proyecto sin cambiar de cuenta.
 */
function ProjectSwitcher({
  dismiss,
}: {
  dismiss: (after?: () => void) => void;
}): JSX.Element | null {
  const { portals, activeEntry, selectPortal, studio, openOverlay } = usePortal();
  const customerName = useCustomerName();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const border = useThemeColor("border");
  if (portals.length <= 1) return null;
  const groups = groupPortals(portals, customerName);

  return (
    <View className="gap-1.5">
      <View className="flex-row items-center justify-between px-1.5">
        <Text className="text-[10.5px] font-semibold uppercase tracking-[0.8px] text-muted">
          Proyectos · {portals.length}
        </Text>
        {studio ? (
          <ScalePressable
            onPress={() => {
              void hapticTap();
              dismiss(() => openOverlay({ type: "todos" }));
            }}
            scaleTo={0.95}
            accessibilityLabel="Hoy en todos los proyectos"
            className="flex-row items-center gap-1 rounded-full px-2 py-0.5"
          >
            <PortalIcon name="sun" size={12} color={accent} />
            <Text style={{ color: accent }} className="text-[11.5px] font-semibold">
              Hoy en todos
            </Text>
          </ScalePressable>
        ) : null}
      </View>
      <View className="gap-0.5 rounded-[20px] border border-border bg-surface-secondary/60 p-1.5">
        {groups.map((g) => (
          <View key={g.key}>
            {g.title ? (
              <Text
                numberOfLines={1}
                className="px-2 pb-0.5 pt-1.5 text-[11px] font-semibold text-muted"
              >
                {g.title}
              </Text>
            ) : null}
            {g.items.map((p, i) => {
              const active = p.client.id === activeEntry?.client.id;
              const nested = Boolean(g.title) && i > 0;
              return (
                <View key={p.client.id} className="flex-row items-stretch">
                  {nested ? (
                    // Conector del proyecto anidado con el principal del cliente.
                    <View pointerEvents="none" style={{ width: 22, alignSelf: "stretch" }}>
                      <View
                        style={{
                          position: "absolute",
                          left: 10,
                          top: 0,
                          bottom: i === g.items.length - 1 ? "50%" : 0,
                          width: 1.5,
                          backgroundColor: border,
                        }}
                      />
                      <View
                        style={{
                          position: "absolute",
                          left: 10,
                          top: "50%",
                          width: 11,
                          height: 1.5,
                          backgroundColor: border,
                        }}
                      />
                    </View>
                  ) : null}
                  <ScalePressable
                    onPress={() => {
                      void hapticTap();
                      if (active) dismiss();
                      else dismiss(() => void selectPortal(p.client.id));
                    }}
                    scaleTo={0.98}
                    accessibilityLabel={`${active ? "Proyecto actual" : "Cambiar a"} ${p.client.name}`}
                    className={`min-w-0 flex-1 flex-row items-center gap-3 rounded-2xl px-2 py-2 ${active ? "bg-surface" : ""}`}
                  >
                    <View
                      style={active ? { borderColor: accent } : { borderColor: "transparent" }}
                      className="rounded-full border-2 p-[1.5px]"
                    >
                      <PortalLogo client={p.client} size={nested ? 28 : 32} />
                    </View>
                    <View className="min-w-0 flex-1">
                      <Text
                        numberOfLines={1}
                        className={`text-[13.5px] ${active ? "font-bold" : "font-semibold"} text-foreground`}
                      >
                        {p.client.name}
                      </Text>
                      <Text numberOfLines={1} className="text-[11.5px] text-muted">
                        {projectKey(p.client.name)}
                        {p.client.industry ? ` · ${p.client.industry}` : ""}
                      </Text>
                    </View>
                    {p.alerts ? (
                      <View className="min-w-[18px] items-center justify-center rounded-full bg-danger px-1">
                        <Text className="text-[10px] font-bold leading-[16px] text-white">
                          {p.alerts > 9 ? "9+" : p.alerts}
                        </Text>
                      </View>
                    ) : null}
                    {active ? (
                      <PortalIcon name="check" size={15} color={accent} />
                    ) : (
                      <PortalIcon name="chevron-right" size={13} color={muted} />
                    )}
                  </ScalePressable>
                </View>
              );
            })}
          </View>
        ))}
      </View>
    </View>
  );
}

/**
 * Pestañas de la barra inferior con píldora deslizante 100% en GPU (`translateX`),
 * sin animar `flexGrow` ni `maxWidth` (cero relayout de Yoga por fotograma).
 */
function DockTabStrip({
  activeIdx,
  activeSV,
  badges,
  onSelect,
}: {
  activeIdx: number;
  activeSV: SharedValue<number>;
  badges: Record<string, number>;
  onSelect: (name: string) => void;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const bg = useThemeColor("background");
  const muted = useThemeColor("muted");
  const slotW = useSharedValue(0);

  const pillStyle = useAnimatedStyle(() => {
    const w = slotW.value;
    if (w <= 0) return { opacity: 0 };
    return {
      opacity: 1,
      width: w,
      transform: [{ translateX: activeSV.value * w }],
    };
  });

  return (
    <View
      onLayout={(e) => {
        const w = e.nativeEvent.layout.width;
        if (w > 0) slotW.value = w / TAB_ITEMS.length;
      }}
      className="min-w-0 flex-1 flex-row items-center"
    >
      <Animated.View
        pointerEvents="none"
        style={[
          {
            position: "absolute",
            top: 0,
            bottom: 0,
            left: 0,
            borderRadius: 999,
            backgroundColor: fg,
          },
          pillStyle,
        ]}
      />
      {TAB_ITEMS.map((item, i) => {
        const on = i === activeIdx;
        const badge = badges[item.name] || 0;
        return (
          <Pressable
            key={item.name}
            onPress={() => onSelect(item.name)}
            accessibilityRole="tab"
            accessibilityState={{ selected: on }}
            accessibilityLabel={item.label}
            style={({ pressed }) => (pressed ? { opacity: 0.72 } : undefined)}
            className="h-[46px] flex-1 items-center justify-center rounded-full"
          >
            <PortalIcon
              name={on ? item.iconActive : item.icon}
              size={17}
              color={on ? bg : muted}
            />
            <Text
              numberOfLines={1}
              style={{ color: on ? bg : muted }}
              className="mt-0.5 text-[9.5px] font-semibold leading-[11px]"
            >
              {item.label}
            </Text>
            {badge > 0 ? (
              <View
                pointerEvents="none"
                className="absolute right-1.5 top-0.5 min-w-[15px] items-center justify-center rounded-full border border-background bg-danger px-1"
              >
                <Text className="text-[8.5px] font-bold leading-[12px] text-white">
                  {badge > 9 ? "9+" : badge}
                </Text>
              </View>
            ) : null}
          </Pressable>
        );
      })}
    </View>
  );
}

/** Pastilla aislada para el cronómetro activo: solo este componente hoja se actualiza a 1 Hz. */
function DockTimerPill({
  sideStyle,
  bottom,
  shadow,
}: {
  sideStyle: ReturnType<typeof useAnimatedStyle>;
  bottom: number;
  shadow: {
    shadowColor: string;
    shadowOpacity: number;
    shadowRadius: number;
    shadowOffset: { width: number; height: number };
    elevation: number;
  };
}): JSX.Element | null {
  const router = useRouter();
  const ng = useNegocio();
  const accent = useThemeColor("accent");
  const warningColor = useThemeColor("warning");
  const running = runningEntry(ng.data);
  const timerLive = Boolean(running?.resumedAt);
  const now = useTicker(timerLive);

  if (!running) return null;

  const runningTask = running.taskId ? ng.data?.tasks.find((t) => t.id === running.taskId) : null;
  const runningProject = running.projectId
    ? ng.data?.projects.find((x) => x.id === running.projectId)
    : null;
  const runningLabel =
    runningTask && ng.data
      ? taskKey(runningTask, ng.data) + " · " + runningTask.title
      : runningProject?.name || running.note || (timerLive ? "Cronometrando" : "En pausa");

  return (
    <Animated.View
      pointerEvents="box-none"
      style={[
        sideStyle,
        { position: "absolute", left: 0, right: 0, bottom: bottom + BAR_H + 10 },
      ]}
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
          borderColor: hexWithAlpha(timerLive ? accent : warningColor, 0.45),
          ...shadow,
        }}
        className="max-w-[78%] flex-row items-center gap-2 overflow-hidden rounded-full border px-3 py-1.5"
      >
        <BlurSurface radius={999} />
        <View
          style={{ backgroundColor: timerLive ? accent : warningColor }}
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
    </Animated.View>
  );
}

const BAR_H = 58;
const SIDE = 46;
const EDGE = 8;
const GAP = 6;

/**
 * Barra inferior estilo Linear: a la izquierda, comandos; en medio, una isla con
 * el proyecto activo (su logo) y las pestañas deslizables (Inicio, Agenda, Empresa);
 * a la derecha, crear/chat. Al tocar el proyecto, el panel emerge con transformaciones
 * puramente en GPU (translateY + scale + opacity, sin relayout de Yoga por frame).
 */
export function ProjectDock(): JSX.Element {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const pathname = usePathname();
  const { height: winH } = useWindowDimensions();
  const { theme } = useUniwind();
  const { activeEntry, portals, data, studio, totalPortalAlerts, dndStatus, can, openOverlay } = usePortal();
  const accentFg = useThemeColor("accent-foreground");
  const muted = useThemeColor("muted");
  const fg = useThemeColor("foreground");
  const warning = useThemeColor("warning");
  const customerName = useCustomerName();

  const dockChatRead = useChatRead(data?.client.id);
  const dockUnread = useMemo(
    () => (studio ? 0 : totalUnread(data?.comments ?? [], dockChatRead, false)),
    [studio, data?.comments, dockChatRead],
  );

  const activeName = pathname.startsWith("/empresa")
    ? "empresa"
    : pathname.startsWith("/agenda")
      ? "agenda"
      : "index";
  const activeIdx = Math.max(
    0,
    TAB_ITEMS.findIndex((t) => t.name === activeName),
  );
  const activeSV = useSharedValue(activeIdx);
  useEffect(() => {
    activeSV.set(withTiming(activeIdx, TIMING_SMOOTH));
  }, [activeIdx, activeSV]);

  const badges = useMemo(() => {
    const marketingBadge = studio
      ? (data?.content ?? []).filter(
          (c) => c.client_verdict === "changes" || c.client_verdict === "rejected",
        ).length
      : can("content.view") && can("content.approve")
        ? (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict).length
        : 0;
    const tasksBadge = studio
      ? (data?.tasks ?? []).filter((t) => t.status === "submitted").length +
        (data?.submissions ?? []).filter((s) => !s.seen_at && !s.task_id).length
      : can("tasks.view")
        ? (data?.tasks ?? []).filter((t) => t.status === "pending").length
        : 0;
    return { empresa: marketingBadge + tasksBadge } as Record<string, number>;
  }, [studio, can, data?.content, data?.tasks, data?.submissions]);

  // ── Despliegue del panel (GPU-only: translateY + scale + opacity, dimensiones fijas) ──
  const [expanded, setExpanded] = useState(false);
  const progress = useSharedValue(0);
  const bottom = Math.max(14, insets.bottom + 8);
  const panelH = Math.max(360, Math.min(winH - insets.top - bottom - 18, 700));

  const expand = () => {
    void hapticTap();
    setExpanded(true);
    progress.set(withTiming(1, TIMING_SHEET));
  };
  const dismiss = (after?: () => void) => {
    progress.set(
      withTiming(0, TIMING_SHEET, (finished) => {
        if (!finished) return;
        runOnJS(setExpanded)(false);
        if (after) runOnJS(after)();
      }),
    );
  };

  useEffect(() => {
    if (!expanded) return;
    const sub = BackHandler.addEventListener("hardwareBackPress", () => {
      dismiss();
      return true;
    });
    return () => sub.remove();
    // dismiss solo usa valores animados estables.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [expanded]);

  const inset = EDGE + SIDE + GAP;
  const barStyle = useAnimatedStyle(() => ({
    opacity: interpolate(progress.value, [0, 0.45], [1, 0], "clamp"),
    transform: [
      { scale: interpolate(progress.value, [0, 1], [1, 0.94]) },
      { translateY: interpolate(progress.value, [0, 1], [0, 10]) },
    ],
  }));
  const panelStyle = useAnimatedStyle(() => ({
    opacity: interpolate(progress.value, [0, 0.8], [0, 1], "clamp"),
    transform: [
      { translateY: interpolate(progress.value, [0, 1], [36, 0]) },
      { scale: interpolate(progress.value, [0, 1], [0.95, 1]) },
    ],
  }));
  const sideStyle = useAnimatedStyle(() => ({
    opacity: interpolate(progress.value, [0, 0.5], [1, 0], "clamp"),
    transform: [{ scale: interpolate(progress.value, [0, 1], [1, 0.82]) }],
  }));
  const backdropStyle = useAnimatedStyle(() => ({ opacity: progress.value }));

  const go = (name: string) => {
    void hapticTap();
    if (name === activeName) {
      emitTabReselect(name);
      return;
    }
    router.navigate(name === "index" ? "/" : (`/${name}` as Href));
  };

  const group = useMemo(
    () => groupOf(groupPortals(portals, customerName), activeEntry?.client.id),
    [portals, customerName, activeEntry?.client.id],
  );
  const others = useMemo(
    () => portals.filter((p) => p.client.id !== activeEntry?.client.id && !p.client.archived),
    [portals, activeEntry?.client.id],
  );
  const shadow = useMemo(
    () => ({
      shadowColor: "#000",
      shadowOpacity: theme === "dark" ? 0.5 : 0.16,
      shadowRadius: 20,
      shadowOffset: { width: 0, height: 8 },
      elevation: 12,
    }),
    [theme],
  );

  return (
    <>
      {expanded ? (
        <Animated.View
          style={[backdropStyle, { position: "absolute", top: 0, left: 0, right: 0, bottom: 0 }]}
          className="bg-black/45"
        >
          <Pressable
            style={{ flex: 1 }}
            onPress={() => dismiss()}
            accessibilityLabel="Cerrar el panel"
          />
        </Animated.View>
      ) : null}

      <DockTimerPill sideStyle={sideStyle} bottom={bottom} shadow={shadow} />

      {/* Comandos */}
      <Animated.View
        pointerEvents={expanded ? "none" : "auto"}
        style={[
          sideStyle,
          shadow,
          { position: "absolute", left: EDGE, bottom: bottom + (BAR_H - SIDE) / 2 },
        ]}
      >
        <ScalePressable
          onPress={() => {
            void hapticTap();
            openOverlay({ type: "comando" });
          }}
          scaleTo={0.92}
          accessibilityLabel="Buscar y comandos"
          style={{ width: SIDE, height: SIDE }}
          className="items-center justify-center overflow-hidden rounded-full border border-border"
        >
          <BlurSurface radius={SIDE / 2} />
          <PortalIcon name="magnifier" size={19} color={fg} />
        </ScalePressable>
      </Animated.View>

      {/* Crear (estudio) o chat (cliente) */}
      <Animated.View
        pointerEvents={expanded ? "none" : "auto"}
        style={[
          sideStyle,
          shadow,
          { position: "absolute", right: EDGE, bottom: bottom + (BAR_H - SIDE) / 2 },
        ]}
      >
        <ScalePressable
          onPress={() => {
            void hapticTap();
            openOverlay(studio ? { type: "crear-menu" } : { type: "chat" });
          }}
          scaleTo={0.92}
          accessibilityLabel={studio ? "Crear en el proyecto" : "Abrir chat con Schwarck"}
          style={{ width: SIDE, height: SIDE }}
          className="items-center justify-center rounded-full bg-accent"
        >
          <PortalIcon name={studio ? "plus" : "comments"} size={20} color={accentFg} />
          {dockUnread > 0 ? (
            <View className="absolute -right-0.5 -top-0.5 min-w-[17px] items-center justify-center rounded-full border-2 border-background bg-danger px-1">
              <Text className="text-[9px] font-bold leading-[12px] text-white">
                {dockUnread > 9 ? "9+" : dockUnread}
              </Text>
            </View>
          ) : null}
        </ScalePressable>
      </Animated.View>

      {/* La barra compacta (dimensiones fijas, GPU-only fade/scale al desplegar el panel) */}
      <Animated.View
        pointerEvents={expanded ? "none" : "auto"}
        style={[
          barStyle,
          shadow,
          {
            position: "absolute",
            left: inset,
            right: inset,
            bottom,
            height: BAR_H,
            borderRadius: BAR_H / 2,
          },
        ]}
        className="flex-row items-center gap-1 overflow-hidden border border-border px-[5px]"
      >
        <BlurSurface radius={BAR_H / 2} />
        <ScalePressable
          onPress={expand}
          scaleTo={0.94}
          accessibilityLabel={`Proyecto ${activeEntry?.client.name || ""}: abrir proyectos y ajustes`}
          className="flex-row items-center gap-0.5 rounded-full py-1 pl-0.5 pr-1"
        >
          <View className="flex-row-reverse items-center">
            {others
              .slice(0, 2)
              .reverse()
              .map((p, i, arr) => (
                <View
                  key={p.client.id}
                  style={{ marginLeft: -12, opacity: i === arr.length - 1 ? 0.9 : 0.6 }}
                  className="rounded-full border-2 border-background"
                >
                  <PortalLogo client={p.client} size={24} />
                </View>
              ))}
            <View>
              <PortalLogo client={activeEntry?.client} size={36} />
              {totalPortalAlerts > 0 ? (
                <View
                  style={dndStatus.active ? { backgroundColor: warning } : undefined}
                  className={`absolute -right-0.5 -top-0.5 min-w-[15px] items-center justify-center rounded-full border border-background px-1 ${
                    dndStatus.active ? "" : "bg-danger"
                  }`}
                >
                  <Text className="text-[8.5px] font-bold leading-[12px] text-white">
                    {totalPortalAlerts > 9 ? "9+" : totalPortalAlerts}
                  </Text>
                </View>
              ) : dndStatus.active ? (
                <View
                  style={{ backgroundColor: warning }}
                  className="absolute -right-0.5 -top-0.5 h-3.5 w-3.5 items-center justify-center rounded-full border border-background"
                >
                  <PortalIcon name="moon" size={8} color="#fff" />
                </View>
              ) : null}
            </View>
          </View>
          <PortalIcon name="chevron-up" size={11} color={muted} />
          {group?.title && group.items.length > 1 ? (
            <View className="absolute -bottom-0.5 left-0 rounded-full bg-surface px-1">
              <Text className="text-[7.5px] font-bold text-muted">
                {projectKey(activeEntry?.client.name)}
              </Text>
            </View>
          ) : null}
        </ScalePressable>
        <View className="h-6 w-px bg-border" />
        <DockTabStrip activeIdx={activeIdx} activeSV={activeSV} badges={badges} onSelect={go} />
      </Animated.View>

      {/* Panel expandido estilo Linear (dimensiones fijas, GPU-only translateY + scale + opacity) */}
      {expanded ? (
        <Animated.View
          style={[
            panelStyle,
            shadow,
            {
              position: "absolute",
              left: EDGE,
              right: EDGE,
              bottom,
              height: panelH,
              borderRadius: 28,
            },
          ]}
          className="overflow-hidden border border-border"
        >
          <BlurSurface radius={28} />
          <DockPanelContent dismiss={dismiss} />
        </Animated.View>
      ) : null}
    </>
  );
}
