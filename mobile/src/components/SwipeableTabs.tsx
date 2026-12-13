import { ScrollShadow, useThemeColor } from "heroui-native";
import type { ComponentRef, JSX, ReactNode } from "react";
import { memo, useEffect, useRef, useState } from "react";
import { Pressable, ScrollView, Text, View } from "react-native";
import PagerView from "react-native-pager-view";
import type { PagerViewOnPageSelectedEvent } from "react-native-pager-view";
import Animated, {
  interpolate,
  useAnimatedStyle,
  useEvent,
  useHandler,
  useSharedValue,
} from "react-native-reanimated";

import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import { hapticTap } from "@/lib/portal-store";

const AnimatedPagerView = Animated.createAnimatedComponent(PagerView);

/**
 * Pestañas deslizables con indicador 100% en hilo UI (Reanimated useEvent + GPU transforms)
 * y congelación de páginas fuera de pantalla para que el cambio sea instantáneo sin tirones.
 * Siempre la píldora con su bandeja (regla de diseño: nunca subrayadas). Si caben, se
 * reparten el ancho; si no, la fila se desliza con sombra en los bordes.
 */
export interface SwipeTab {
  value: string;
  label: string;
  icon?: PortalIconName;
  badge?: number;
  content?: ReactNode;
  /** Preferido sobre `content`: evita instanciar subárboles de pestañas aún no montadas. */
  render?: () => ReactNode;
}

type Layout = { x: number; w: number };

const FrozenTabPage = memo(
  function FrozenTabPage({
    active,
    render,
    content,
  }: {
    active: boolean;
    render?: () => ReactNode;
    content?: ReactNode;
  }): JSX.Element {
    void active;
    return <>{render ? render() : content}</>;
  },
  (prev, next) => !prev.active && !next.active,
);

function usePagerScrollHandler(
  handlers: {
    onPageScroll?: (e: { position: number; offset: number }) => void;
  },
  dependencies?: unknown[],
) {
  const { doDependenciesDiffer } = useHandler(handlers, dependencies);
  return useEvent(
    (event) => {
      "worklet";
      const { onPageScroll } = handlers;
      if (onPageScroll && event.eventName.endsWith("onPageScroll")) {
        onPageScroll(event as unknown as { position: number; offset: number });
      }
    },
    ["onPageScroll"],
    doDependenciesDiffer,
  );
}

const BASE_UNDERLINE_W = 100;

export function SwipeableTabs({
  tabs,
  value,
  onValueChange,
  variant = "primary",
  lazy = true,
  header,
}: {
  tabs: SwipeTab[];
  value: string;
  onValueChange: (value: string) => void;
  variant?: "primary" | "secondary";
  /** Una página se monta la primera vez que se ve (y sus vecinas tras terminar interacciones). */
  lazy?: boolean;
  /** Algo encima de la lista (p. ej. la cabecera del proyecto). */
  header?: ReactNode;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const background = useThemeColor("background");
  const segment = useThemeColor("segment");
  const segmentFg = useThemeColor("segment-foreground");
  const pager = useRef<PagerView>(null);
  const listRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const index = Math.max(
    0,
    tabs.findIndex((t) => t.value === value),
  );
  const n = tabs.length;

  // Posición continua del pager (0..n-1, en hilo UI sin pasar por JS al deslizar).
  const pos = useSharedValue(index);
  const xsSV = useSharedValue<number[]>([]);
  const wsSV = useSharedValue<number[]>([]);
  const readySV = useSharedValue(false);

  const layoutsRef = useRef<Record<number, Layout>>({});
  const [layoutsVersion, setLayoutsVersion] = useState(0);
  const [listW, setListW] = useState(0);
  const [dragging, setDragging] = useState(false);
  const [mounted, setMounted] = useState<Set<number>>(() => new Set([index]));

  // Pre-monta la pestaña actual y sus vecinas inmediatas tras asentarse (nunca en medio del arrastre).
  useEffect(() => {
    if (!lazy) return;
    const t = setTimeout(() => {
      setMounted((prev) => {
        const left = index > 0 ? index - 1 : index;
        const right = index < n - 1 ? index + 1 : index;
        if (prev.has(index) && prev.has(left) && prev.has(right)) return prev;
        const next = new Set(prev);
        next.add(index);
        next.add(left);
        next.add(right);
        return next;
      });
    }, 120);
    return () => clearTimeout(t);
  }, [index, n, lazy]);

  // Valor cambiado desde fuera (o al tocar una pestaña): el pager va a esa página.
  useEffect(() => {
    pager.current?.setPage(index);
  }, [index]);

  // La pestaña activa a la vista en la lista desplazable (centrada).
  useEffect(() => {
    const l = layoutsRef.current[index];
    if (!l || !listW) return;
    listRef.current?.scrollTo({ x: Math.max(0, l.x + l.w / 2 - listW / 2), animated: true });
  }, [index, layoutsVersion, listW]);

  const primary = variant === "primary";

  const indicatorStyle = useAnimatedStyle(() => {
    const xs = xsSV.value;
    const ws = wsSV.value;
    const len = xs.length;
    if (!readySV.value || len === 0) return { opacity: 0 };
    const p = Math.max(0, Math.min(len - 1, pos.value));
    const idxList: number[] = [];
    for (let i = 0; i < len; i++) idxList.push(i);
    const x = len > 1 ? interpolate(p, idxList, xs) : xs[0];
    const w = len > 1 ? interpolate(p, idxList, ws) : ws[0];
    if (!primary) {
      return {
        opacity: 1,
        transform: [
          { translateX: x + w / 2 - BASE_UNDERLINE_W / 2 },
          { scaleX: Math.max(0.01, w / BASE_UNDERLINE_W) },
        ],
      };
    }
    return {
      opacity: 1,
      width: w,
      transform: [{ translateX: x }],
    };
  }, [primary]);

  const onPageScroll = usePagerScrollHandler(
    {
      onPageScroll: (e) => {
        "worklet";
        pos.set(e.position + e.offset);
      },
    },
    [],
  );

  const onSelected = (e: PagerViewOnPageSelectedEvent) => {
    const i = e.nativeEvent.position;
    const t = tabs[i];
    if (t && t.value !== value) {
      void hapticTap();
      onValueChange(t.value);
    }
  };

  const press = (i: number) => {
    const t = tabs[i];
    if (!t) return;
    void hapticTap();
    if (t.value !== value) onValueChange(t.value);
    pager.current?.setPage(i);
  };

  const handleTabLayout = (i: number, x: number, width: number) => {
    const prev = layoutsRef.current[i];
    if (prev && prev.x === x && prev.w === width) return;
    layoutsRef.current[i] = { x, w: width };
    const allReady = tabs.every((_, idx) => Boolean(layoutsRef.current[idx]));
    if (allReady) {
      const nextXs: number[] = [];
      const nextWs: number[] = [];
      for (let idx = 0; idx < tabs.length; idx++) {
        nextXs.push(layoutsRef.current[idx].x);
        nextWs.push(layoutsRef.current[idx].w);
      }
      xsSV.set(nextXs);
      wsSV.set(nextWs);
      readySV.set(true);
      setLayoutsVersion((v) => v + 1);
    }
  };

  return (
    <View className="flex-1">
      {header}
      <View className={primary ? "px-3.5 pb-2" : "border-b border-border"}>
        <ScrollShadow orientation="horizontal" size={22} color={background}>
        <ScrollView
          ref={listRef}
          horizontal
          showsHorizontalScrollIndicator={false}
          onLayout={(e) => setListW(e.nativeEvent.layout.width)}
          contentContainerStyle={primary ? { padding: 3, flexGrow: 1 } : { paddingHorizontal: 8 }}
          className={primary ? "rounded-full bg-default" : ""}
          accessibilityRole="tablist"
        >
          <Animated.View
            pointerEvents="none"
            style={[
              primary
                ? {
                    position: "absolute",
                    top: 3,
                    bottom: 3,
                    left: 0,
                    borderRadius: 999,
                    backgroundColor: segment,
                  }
                : {
                    position: "absolute",
                    bottom: 0,
                    left: 0,
                    width: BASE_UNDERLINE_W,
                    height: 2,
                    borderRadius: 2,
                    backgroundColor: accent,
                  },
              indicatorStyle,
            ]}
          />
          {tabs.map((t, i) => {
            const on = i === index;
            return (
              <View
                key={t.value}
                style={primary ? { flexGrow: 1 } : undefined}
                onLayout={(e) => handleTabLayout(i, e.nativeEvent.layout.x, e.nativeEvent.layout.width)}
              >
                <Pressable
                  onPress={() => press(i)}
                  accessibilityRole="tab"
                  accessibilityState={{ selected: on }}
                  accessibilityLabel={t.label}
                  style={({ pressed }) => (pressed ? { opacity: 0.7 } : undefined)}
                  className={`z-10 flex-row items-center justify-center gap-1.5 ${primary ? "rounded-full px-3.5 py-1.5" : "px-3 pb-2.5 pt-2"}`}
                >
                  {t.icon ? (
                    <PortalIcon
                      name={t.icon}
                      size={14}
                      color={on ? (primary ? segmentFg : accent) : muted}
                    />
                  ) : null}
                  <Text
                    numberOfLines={1}
                    style={on ? (primary ? { color: segmentFg } : undefined) : { color: muted }}
                    className={`text-[14px] ${on ? "font-semibold text-foreground" : "font-medium"}`}
                  >
                    {t.label}
                  </Text>
                  {t.badge ? (
                    <View className="min-w-[17px] items-center justify-center rounded-full bg-danger px-1">
                      <Text className="text-[9.5px] font-bold leading-[15px] text-white">
                        {t.badge > 9 ? "9+" : t.badge}
                      </Text>
                    </View>
                  ) : null}
                </Pressable>
              </View>
            );
          })}
        </ScrollView>
        </ScrollShadow>
      </View>
      <AnimatedPagerView
        ref={pager}
        style={{ flex: 1 }}
        initialPage={index}
        onPageScroll={onPageScroll}
        onPageSelected={onSelected}
        onPageScrollStateChanged={(e) => {
          const state = e.nativeEvent.pageScrollState;
          setDragging(state !== "idle");
        }}
        offscreenPageLimit={1}
      >
        {tabs.map((t, i) => {
          const isMounted = !lazy || mounted.has(i) || i === index;
          const isActive = i === index || (dragging && Math.abs(i - index) <= 1);
          return (
            <View key={t.value} style={{ flex: 1 }} collapsable={false}>
              {isMounted ? (
                <FrozenTabPage active={isActive} render={t.render} content={t.content} />
              ) : null}
            </View>
          );
        })}
      </AnimatedPagerView>
    </View>
  );
}
