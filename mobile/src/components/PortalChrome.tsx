import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useRef, useState } from "react";
import { Text, View } from "react-native";
import type { NativeScrollEvent, NativeSyntheticEvent } from "react-native";
import Animated, {
  Easing,
  useAnimatedStyle,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import type { SharedValue } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useUniwind } from "uniwind";

import { PortalLogo, SPRING_SNAPPY, ScalePressable, hexWithAlpha } from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { usePortal } from "@/lib/portal-store";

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

/** Hook de visibilidad al hacer scroll: oculta la barra flotante al bajar y la devuelve al subir. */
export function useHideOnScroll(): {
  headerHidden: SharedValue<number>;
  onScroll: (e: NativeSyntheticEvent<NativeScrollEvent>) => void;
  topPadding: number;
} {
  const insets = useSafeAreaInsets();
  const headerHidden = useSharedValue(0);
  const lastY = useRef(0);

  const onScroll = (e: NativeSyntheticEvent<NativeScrollEvent>) => {
    const y = e.nativeEvent.contentOffset.y;
    const dy = y - lastY.current;
    if (y < 44) {
      if (headerHidden.value !== 0) headerHidden.value = 0;
    } else if (dy > 7) {
      if (headerHidden.value !== 1) headerHidden.value = 1;
    } else if (dy < -7) {
      if (headerHidden.value !== 0) headerHidden.value = 0;
    }
    lastY.current = y;
  };

  return {
    headerHidden,
    onScroll,
    topPadding: insets.top + 68,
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
            ? withTiming(-130, { duration: 240, easing: Easing.out(Easing.cubic) })
            : withSpring(0, { damping: 22, stiffness: 280 }),
        },
      ],
      opacity: isHidden ? withTiming(0, { duration: 180 }) : withTiming(1, { duration: 180 }),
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
          scaleTo={0.88}
          accessibilityLabel="Buscar"
          className="h-9 w-9 items-center justify-center rounded-full"
        >
          <Ionicons name="search-outline" size={19} color={muted} />
        </ScalePressable>

        {studio && portals.length > 1 ? (
          <ScalePressable
            onPress={() => openOverlay({ type: "todos" })}
            scaleTo={0.88}
            accessibilityLabel="Hoy en todos"
            className="h-9 w-9 items-center justify-center rounded-full"
          >
            <Ionicons name="sunny-outline" size={19} color={muted} />
          </ScalePressable>
        ) : null}

        <ScalePressable
          onPress={() => openOverlay({ type: studio ? "revisar" : "novedades" })}
          scaleTo={0.88}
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
          scaleTo={0.88}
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
  const { data, studio, unreadCount, openOverlay } = usePortal();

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
    indicatorX.value = withSpring(activeTabIdx * tabSlotW, SPRING_SNAPPY);
  }, [activeTabIdx, tabSlotW, indicatorX]);

  const indicatorStyle = useAnimatedStyle(() => ({
    width: tabSlotW,
    transform: [{ translateX: indicatorX.value }],
    opacity: tabSlotW > 0 ? 1 : 0,
  }));

  const pendingReview = (data?.content ?? []).filter(
    (c) => c.status === "review" && !c.client_verdict,
  ).length;
  const pendingTasks = (data?.tasks ?? []).filter((t) => t.status === "pending").length;

  const badges: Record<string, number> = {
    index: unreadCount,
    marketing: pendingReview,
    peticiones: pendingTasks,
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
              scaleTo={0.9}
              onPress={() => {
                if (route && !isFocused) {
                  navigateToTab(route.key);
                }
              }}
              className="relative z-10 flex-1 items-center justify-center gap-0.5 rounded-full py-2"
            >
              <Ionicons
                name={isFocused ? item.iconActive : item.icon}
                size={isFocused ? 19 : 18}
                color={isFocused ? bg : muted}
              />
              <Text
                numberOfLines={1}
                style={{ color: isFocused ? bg : muted }}
                className="text-[9.5px] font-semibold tracking-[-0.2px]"
              >
                {item.label}
              </Text>
              {badge > 0 && !isFocused ? (
                <View className="absolute right-[10%] top-1 min-w-[15px] items-center justify-center rounded-full bg-danger px-1">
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
        scaleTo={0.9}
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
