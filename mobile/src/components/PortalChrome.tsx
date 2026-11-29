import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { Pressable, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { PortalLogo, hexWithAlpha } from "@/components/PortalUI";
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

/** Cabecera flotante en cápsula idéntica a /cliente-nuevo/. */
export function FloatingTopBar({ section }: { section: string }): JSX.Element {
  const insets = useSafeAreaInsets();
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

  return (
    <View
      style={{ paddingTop: insets.top + 8 }}
      className="z-20 bg-background px-3 pb-2"
    >
      <View
        style={{
          shadowColor: "#000",
          shadowOpacity: 0.22,
          shadowRadius: 12,
          shadowOffset: { width: 0, height: 4 },
          elevation: 6,
        }}
        className="flex-row items-center gap-1 rounded-full border border-border bg-surface p-1.5"
      >
        <Pressable
          onPress={() => {
            if (canSwitch) openOverlay({ type: "portales" });
          }}
          className="min-w-0 flex-1 flex-row items-center gap-2.5 rounded-full py-0.5 pl-0.5 pr-2 active:opacity-80"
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
        </Pressable>

        <Pressable
          onPress={() => openOverlay({ type: "buscar" })}
          accessibilityLabel="Buscar"
          className="h-9 w-9 items-center justify-center rounded-full active:bg-surface-secondary"
        >
          <Ionicons name="search-outline" size={19} color={muted} />
        </Pressable>

        {studio && portals.length > 1 ? (
          <Pressable
            onPress={() => openOverlay({ type: "todos" })}
            accessibilityLabel="Hoy en todos"
            className="h-9 w-9 items-center justify-center rounded-full active:bg-surface-secondary"
          >
            <Ionicons name="sunny-outline" size={19} color={muted} />
          </Pressable>
        ) : null}

        <Pressable
          onPress={() => openOverlay({ type: studio ? "revisar" : "novedades" })}
          accessibilityLabel={studio ? "Para revisar" : "Novedades"}
          className="relative h-9 w-9 items-center justify-center rounded-full active:bg-surface-secondary"
        >
          <Ionicons name="notifications-outline" size={19} color={muted} />
          {unreadCount > 0 ? (
            <View className="absolute right-0.5 top-0.5 min-w-[16px] items-center justify-center rounded-full bg-danger px-1 py-0.5">
              <Text className="text-[9px] font-bold leading-[11px] text-white">
                {unreadCount > 9 ? "9+" : unreadCount}
              </Text>
            </View>
          ) : null}
        </Pressable>

        <Pressable
          onPress={() => openOverlay({ type: "cuenta" })}
          accessibilityLabel="Tu cuenta y ajustes"
          style={{ backgroundColor: hexWithAlpha(accent, 0.18) }}
          className="h-8 w-8 items-center justify-center rounded-full active:opacity-80"
        >
          <Text style={{ color: accent }} className="text-[13px] font-bold">
            {userLetter}
          </Text>
        </Pressable>
      </View>
    </View>
  );
}

/** Dock inferior flotante idéntico al de /cliente-nuevo/:
 *  cápsula con pestaña activa en píldora sólida (blanca en oscuro / negra en claro)
 *  + botón circular cian de Enviar (cliente) o + Crear (estudio). */
export function FloatingBottomDock({
  state,
  navigateToTab,
}: {
  state: { index: number; routes: { key: string; name: string }[] };
  navigateToTab: (routeKey: string) => void;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const { data, studio, unreadCount, openOverlay } = usePortal();

  const bg = useThemeColor("background");
  const muted = useThemeColor("muted");
  const accentFg = useThemeColor("accent-foreground");

  const pendingReview = (data?.content ?? []).filter(
    (c) => c.status === "review" && !c.client_verdict,
  ).length;
  const pendingTasks = (data?.tasks ?? []).filter((t) => t.status === "pending").length;

  const badges: Record<string, number> = {
    index: unreadCount,
    marketing: pendingReview,
    peticiones: pendingTasks,
  };

  return (
    <View
      pointerEvents="box-none"
      style={{
        position: "absolute",
        left: 0,
        right: 0,
        bottom: 0,
        paddingBottom: Math.max(10, insets.bottom + 6),
        paddingHorizontal: 10,
      }}
      className="flex-row items-center justify-center gap-2"
    >
      <View
        style={{
          shadowColor: "#000",
          shadowOpacity: 0.3,
          shadowRadius: 14,
          shadowOffset: { width: 0, height: 6 },
          elevation: 10,
        }}
        className="flex-1 flex-row items-center rounded-full border border-border bg-surface p-1"
      >
        {TAB_ITEMS.map((item) => {
          const routeIdx = state.routes.findIndex((r) => r.name === item.name);
          const route = routeIdx >= 0 ? state.routes[routeIdx] : null;
          const isFocused = routeIdx === state.index;
          const badge = badges[item.name] || 0;

          return (
            <Pressable
              key={item.name}
              onPress={() => {
                if (route && !isFocused) {
                  navigateToTab(route.key);
                }
              }}
              className={`relative flex-1 items-center justify-center gap-0.5 rounded-full py-1.5 ${
                isFocused ? "bg-foreground" : ""
              }`}
            >
              <Ionicons
                name={isFocused ? item.iconActive : item.icon}
                size={18}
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
                <View className="absolute right-[10%] top-0.5 min-w-[15px] items-center justify-center rounded-full bg-danger px-1">
                  <Text className="text-[8.5px] font-bold leading-[13px] text-white">
                    {badge > 9 ? "9+" : badge}
                  </Text>
                </View>
              ) : null}
            </Pressable>
          );
        })}
      </View>

      <Pressable
        onPress={() =>
          openOverlay(studio ? { type: "crear-menu" } : { type: "enviar", taskId: null })
        }
        accessibilityLabel={studio ? "Crear en el portal" : "Enviar a Schwarck"}
        style={{
          shadowColor: "#000",
          shadowOpacity: 0.3,
          shadowRadius: 12,
          shadowOffset: { width: 0, height: 5 },
          elevation: 10,
        }}
        className="h-12 w-12 shrink-0 items-center justify-center rounded-full bg-accent active:scale-95"
      >
        <Ionicons name={studio ? "add" : "paper-plane-outline"} size={22} color={accentFg} />
      </Pressable>
    </View>
  );
}
