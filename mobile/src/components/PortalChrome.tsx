import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { ComponentRef, JSX, RefObject } from "react";
import { useEffect, useRef, useState } from "react";
import { Text, View } from "react-native";
import type { NativeScrollEvent, NativeSyntheticEvent, ScrollView } from "react-native";
import Animated, {
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import type { SharedValue } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useUniwind } from "uniwind";

import { PortalLogo, ScalePressable, TIMING_SMOOTH, hexWithAlpha } from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { hapticTap, usePortal } from "@/lib/portal-store";

const TAB_ITEMS: {
  name: string;
  label: string;
  icon: IoniconName;
  iconActive: IoniconName;
}[] = [
  { name: "index", label: "Inicio", icon: "home-outline", iconActive: "home" },
  { name: "cronologia", label: "Cronología", icon: "list-outline", iconActive: "list" },
  { name: "marketing", label: "Marketing", icon: "bar-chart-outline", iconActive: "bar-chart" },
  { name: "recursos", label: "Recursos", icon: "folder-outline", iconActive: "folder" },
  { name: "peticiones", label: "Peticiones", icon: "file-tray-outline", iconActive: "file-tray" },
];

const tabReselectListeners = new Set<(tab: string) => void>();

function emitTabReselect(tab: string): void {
  tabReselectListeners.forEach((fn) => fn(tab));
}

/** Hook de visibilidad al hacer scroll + scroll-to-top al volver a tocar la pestaña activa. */
export function useHideOnScroll(tabName?: string): {
  headerHidden: SharedValue<number>;
  onScroll: (e: NativeSyntheticEvent<NativeScrollEvent>) => void;
  topPadding: number;
  scrollRef: RefObject<ComponentRef<typeof ScrollView> | null>;
} {
  const insets = useSafeAreaInsets();
  const headerHidden = useSharedValue(0);
  const lastY = useRef(0);
  const scrollRef = useRef<ComponentRef<typeof ScrollView> | null>(null);

  useEffect(() => {
    if (!tabName) return;
    const listener = (target: string) => {
      if (target !== tabName) return;
      scrollRef.current?.scrollTo({ y: 0, animated: true });
      headerHidden.set(0);
      lastY.current = 0;
    };
    tabReselectListeners.add(listener);
    return () => {
      tabReselectListeners.delete(listener);
    };
  }, [tabName, headerHidden]);

  const onScroll = (e: NativeSyntheticEvent<NativeScrollEvent>) => {
    const y = e.nativeEvent.contentOffset.y;
    const dy = y - lastY.current;
    if (y < 44) {
      if (headerHidden.get() !== 0) headerHidden.set(0);
    } else if (dy > 7) {
      if (headerHidden.get() !== 1) headerHidden.set(1);
    } else if (dy < -7) {
      if (headerHidden.get() !== 0) headerHidden.set(0);
    }
    lastY.current = y;
  };

  return {
    headerHidden,
    onScroll,
    topPadding: insets.top + 68,
    scrollRef,
  };
}

/** Cabecera verdaderamente flotante sobre el contenido, con animación hide-on-scroll. */
export function FloatingTopBar({
  section,
  headerHidden,
}: {
  section: string;
  headerHidden?: SharedValue<number>;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const { theme } = useUniwind();
  const {
    activeEntry,
    portals,
    studio,
    mode,
    unreadCount,
    userName,
    openOverlay,
  } = usePortal();

  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const canSwitch = portals.length > 1;
  const userLetter = (userName || "U").trim().slice(0, 1).toUpperCase();
  const fallbackHidden = useSharedValue(0);
  const hiddenVal = headerHidden ?? fallbackHidden;

  const animatedBarStyle = useAnimatedStyle(() => {
    const isHidden = hiddenVal.value > 0.5;
    return {
      transform: [
        {
          translateY: isHidden
            ? withTiming(-130, TIMING_SMOOTH)
            : withTiming(0, TIMING_SMOOTH),
        },
      ],
      opacity: isHidden ? withTiming(0, { duration: 170 }) : withTiming(1, { duration: 190 }),
    };
  });

  const glassBg = theme === "dark" ? "rgba(23, 23, 26, 0.92)" : "rgba(255, 255, 255, 0.94)";

  return (
    <Animated.View
      pointerEvents="box-none"
      style={[
        animatedBarStyle,
        {
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          paddingTop: insets.top + 8,
          paddingHorizontal: 12,
          zIndex: 30,
        },
      ]}
    >
      <View
        style={{
          backgroundColor: glassBg,
          shadowColor: "#000",
          shadowOpacity: theme === "dark" ? 0.45 : 0.14,
          shadowRadius: 16,
          shadowOffset: { width: 0, height: 6 },
          elevation: 8,
        }}
        className="flex-row items-center gap-1 rounded-full border border-border p-1.5"
      >
        <ScalePressable
          onPress={() => {
            if (canSwitch) openOverlay({ type: "portales" });
          }}
          scaleTo={0.97}
          className="min-w-0 flex-1 flex-row items-center gap-2.5 rounded-full py-0.5 pl-0.5 pr-2"
        >
          <PortalLogo client={activeEntry?.client} size={34} />
          <View className="min-w-0 flex-1">
            <Text
              className="text-[14px] font-semibold leading-[17px] text-foreground"
              numberOfLines={1}
            >
              {activeEntry?.client.name || "Schwarck"}
            </Text>
            <Text className="text-[11px] leading-[14px] text-muted" numberOfLines={1}>
              {studio ? `Estudio · ${section}` : section}
              {mode !== "live" ? " · Demo" : ""}
            </Text>
          </View>
          {canSwitch ? <Ionicons name="chevron-down" size={14} color={muted} /> : null}
        </ScalePressable>

        <ScalePressable
          onPress={() => openOverlay({ type: "buscar" })}
          scaleTo={0.95}
          accessibilityLabel="Buscar"
          className="h-9 w-9 items-center justify-center rounded-full"
        >
          <Ionicons name="search-outline" size={19} color={muted} />
        </ScalePressable>

        {studio && portals.length > 1 ? (
          <ScalePressable
            onPress={() => openOverlay({ type: "todos" })}
            scaleTo={0.95}
            accessibilityLabel="Hoy en todos"
            className="h-9 w-9 items-center justify-center rounded-full"
          >
            <Ionicons name="sunny-outline" size={19} color={muted} />
          </ScalePressable>
        ) : null}

        <ScalePressable
          onPress={() => openOverlay({ type: studio ? "revisar" : "novedades" })}
          scaleTo={0.95}
          accessibilityLabel={studio ? "Para revisar" : "Novedades"}
          className="relative h-9 w-9 items-center justify-center rounded-full"
        >
          <Ionicons name="notifications-outline" size={19} color={muted} />
          {unreadCount > 0 ? (
            <View className="absolute right-0.5 top-0.5 min-w-[16px] items-center justify-center rounded-full bg-danger px-1 py-0.5">
              <Text className="text-[9px] font-bold leading-[11px] text-white">
                {unreadCount > 9 ? "9+" : unreadCount}
              </Text>
            </View>
          ) : null}
        </ScalePressable>

        <ScalePressable
          onPress={() => openOverlay({ type: "cuenta" })}
          scaleTo={0.95}
          accessibilityLabel="Tu cuenta y ajustes"
          style={{ backgroundColor: hexWithAlpha(accent, 0.18) }}
          className="h-8 w-8 items-center justify-center rounded-full"
        >
          <Text style={{ color: accent }} className="text-[13px] font-bold">
            {userLetter}
          </Text>
        </ScalePressable>
      </View>
    </Animated.View>
  );
}

/** Dock inferior flotante con píldora activa deslizante (Reanimated spring) + botón cian. */
export function FloatingBottomDock({
  state,
  navigateToTab,
}: {
  state: { index: number; routes: { key: string; name: string }[] };
  navigateToTab: (routeKey: string) => void;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const { theme } = useUniwind();
  const { data, studio, unreadCount, dockShowLabels, openOverlay } = usePortal();

  const bg = useThemeColor("background");
  const muted = useThemeColor("muted");
  const accentFg = useThemeColor("accent-foreground");

  const [pillWidth, setPillWidth] = useState(0);
  const activeRouteName = state.routes[state.index]?.name ?? "index";
  const activeTabIdx = Math.max(
    0,
    TAB_ITEMS.findIndex((t) => t.name === activeRouteName),
  );

  const indicatorX = useSharedValue(0);
  const tabSlotW = pillWidth > 0 ? (pillWidth - 8) / TAB_ITEMS.length : 0;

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
    index: unreadCount,
    marketing: marketingBadge,
    peticiones: tasksBadge,
  };

  const glassBg = theme === "dark" ? "rgba(23, 23, 26, 0.94)" : "rgba(255, 255, 255, 0.95)";

  return (
    <View
      pointerEvents="box-none"
      style={{
        position: "absolute",
        left: 0,
        right: 0,
        bottom: 0,
        paddingBottom: Math.max(22, insets.bottom + 14),
        paddingHorizontal: 12,
      }}
      className="flex-row items-center justify-center gap-2.5"
    >
      <View
        onLayout={(e) => setPillWidth(e.nativeEvent.layout.width)}
        style={{
          backgroundColor: glassBg,
          shadowColor: "#000",
          shadowOpacity: theme === "dark" ? 0.5 : 0.16,
          shadowRadius: 18,
          shadowOffset: { width: 0, height: 8 },
          elevation: 12,
        }}
        className="relative flex-1 flex-row items-center rounded-full border border-border p-1"
      >
        <Animated.View
          pointerEvents="none"
          style={[
            indicatorStyle,
            {
              position: "absolute",
              top: 4,
              bottom: 4,
              left: 4,
            },
          ]}
          className="rounded-full bg-foreground"
        />

        {TAB_ITEMS.map((item, idx) => {
          const routeIdx = state.routes.findIndex((r) => r.name === item.name);
          const route = routeIdx >= 0 ? state.routes[routeIdx] : null;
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
                dockShowLabels ? "gap-0.5 py-2" : "py-3"
              }`}
            >
              <Ionicons
                name={isFocused ? item.iconActive : item.icon}
                size={dockShowLabels ? (isFocused ? 19 : 18) : isFocused ? 22 : 21}
                color={isFocused ? bg : muted}
              />
              {dockShowLabels ? (
                <Text
                  numberOfLines={1}
                  style={{ color: isFocused ? bg : muted }}
                  className="text-[9.5px] font-semibold tracking-[-0.2px]"
                >
                  {item.label}
                </Text>
              ) : null}
              {badge > 0 && !isFocused ? (
                <View
                  className={`absolute min-w-[15px] items-center justify-center rounded-full bg-danger px-1 ${
                    dockShowLabels ? "right-[10%] top-1" : "right-[16%] top-1.5"
                  }`}
                >
                  <Text className="text-[8.5px] font-bold leading-[13px] text-white">
                    {badge > 9 ? "9+" : badge}
                  </Text>
                </View>
              ) : null}
            </ScalePressable>
          );
        })}
      </View>

      <ScalePressable
        onPress={() =>
          openOverlay(studio ? { type: "crear-menu" } : { type: "enviar", taskId: null })
        }
        scaleTo={0.95}
        accessibilityLabel={studio ? "Crear en el portal" : "Enviar a Schwarck"}
        style={{
          shadowColor: "#000",
          shadowOpacity: 0.35,
          shadowRadius: 14,
          shadowOffset: { width: 0, height: 6 },
          elevation: 12,
        }}
        className="h-12 w-12 shrink-0 items-center justify-center rounded-full bg-accent"
      >
        <Ionicons name={studio ? "add" : "paper-plane-outline"} size={22} color={accentFg} />
      </ScalePressable>
    </View>
  );
}
