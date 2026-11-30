import { useThemeColor } from "heroui-native";
import type { ComponentRef, JSX, ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { ScrollView, Text, View } from "react-native";
import PagerView from "react-native-pager-view";
import type {
  PagerViewOnPageScrollEvent,
  PagerViewOnPageSelectedEvent,
} from "react-native-pager-view";
import Animated, {
  interpolate,
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";

import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import { ScalePressable, TIMING_SMOOTH } from "@/components/PortalUI";
import { hapticTap } from "@/lib/portal-store";

/**
 * Réplica de SwipeableTabs de HeroUI Pro: las pestañas de HeroUI (List +
 * Trigger + Label, variantes primary/secondary) sobre un pager nativo, y un
 * indicador que interpola entre las pestañas medidas siguiendo el dedo
 * (posición + desplazamiento del pager), no solo al soltar.
 */
export interface SwipeTab {
  value: string;
  label: string;
  icon?: PortalIconName;
  badge?: number;
  content: ReactNode;
}

type Layout = { x: number; w: number };

export function SwipeableTabs({
  tabs,
  value,
  onValueChange,
  variant = "secondary",
  lazy = true,
  header,
}: {
  tabs: SwipeTab[];
  value: string;
  onValueChange: (value: string) => void;
  variant?: "primary" | "secondary";
  /** Una página se monta la primera vez que se ve (y sus vecinas al arrastrar). */
  lazy?: boolean;
  /** Algo encima de la lista (p. ej. la cabecera del proyecto). */
  header?: ReactNode;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const segment = useThemeColor("segment");
  const segmentFg = useThemeColor("segment-foreground");
  const pager = useRef<PagerView>(null);
  const listRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const index = Math.max(
    0,
    tabs.findIndex((t) => t.value === value)
  );

  // Posición continua del pager (0..n-1, con decimales al arrastrar).
  const pos = useSharedValue(index);
  const [layouts, setLayouts] = useState<Record<number, Layout>>({});
  const [listW, setListW] = useState(0);
  const [mounted, setMounted] = useState<Set<number>>(() => new Set([index]));
  if (!mounted.has(index)) setMounted(new Set([...mounted, index]));

  // Valor cambiado desde fuera (o al tocar una pestaña): el pager va a esa página.
  useEffect(() => {
    pager.current?.setPage(index);
  }, [index]);

  // La pestaña activa a la vista en la lista desplazable (centrada).
  useEffect(() => {
    const l = layouts[index];
    if (!l || !listW) return;
    listRef.current?.scrollTo({ x: Math.max(0, l.x + l.w / 2 - listW / 2), animated: true });
  }, [index, layouts, listW]);

  const n = tabs.length;
  const xs = tabs.map((_, i) => layouts[i]?.x ?? 0);
  const ws = tabs.map((_, i) => layouts[i]?.w ?? 0);
  const ready = tabs.every((_, i) => layouts[i]);
  const inputs = tabs.map((_, i) => i);

  const indicatorStyle = useAnimatedStyle(() => {
    if (!ready || n === 0) return { opacity: 0 };
    const p = Math.max(0, Math.min(n - 1, pos.value));
    return {
      opacity: 1,
      width: n > 1 ? interpolate(p, inputs, ws) : ws[0],
      transform: [{ translateX: n > 1 ? interpolate(p, inputs, xs) : xs[0] }],
    };
  });

  const onScroll = (e: PagerViewOnPageScrollEvent) => {
    pos.set(e.nativeEvent.position + e.nativeEvent.offset);
  };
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
    pos.set(withTiming(i, TIMING_SMOOTH));
    pager.current?.setPage(i);
  };
  const onDragStart = () => {
    // Al empezar a arrastrar, las vecinas se montan para que no aparezcan vacías.
    const next = new Set(mounted);
    if (index > 0) next.add(index - 1);
    if (index < n - 1) next.add(index + 1);
    if (next.size !== mounted.size) setMounted(next);
  };

  const primary = variant === "primary";

  const triggers = tabs.map((t, i) => {
    const on = i === index;
    return (
      <ScalePressable
        key={t.value}
        onPress={() => press(i)}
        scaleTo={0.97}
        accessibilityLabel={t.label}
        className={`z-10 flex-row items-center justify-center gap-1.5 ${primary ? "rounded-full px-3.5 py-1.5" : "px-3 pb-2.5 pt-2"}`}
      >
        <View className="flex-row items-center gap-1.5">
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
        </View>
      </ScalePressable>
    );
  });

  return (
    <View className="flex-1">
      {header}
      <View className={primary ? "px-3.5 pb-2" : "border-b border-border"}>
        <ScrollView
          ref={listRef}
          horizontal
          showsHorizontalScrollIndicator={false}
          onLayout={(e) => setListW(e.nativeEvent.layout.width)}
          contentContainerStyle={primary ? { padding: 3 } : { paddingHorizontal: 8 }}
          className={primary ? "rounded-full bg-default" : ""}
          accessibilityRole="tablist"
        >
          <Animated.View
            pointerEvents="none"
            style={[
              indicatorStyle,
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
                    height: 2,
                    borderRadius: 2,
                    backgroundColor: accent,
                  },
            ]}
          />
          {triggers.map((node, i) => (
            <View
              key={tabs[i].value}
              onLayout={(e) => {
                const { x, width } = e.nativeEvent.layout;
                const prev = layouts[i];
                if (!prev || prev.x !== x || prev.w !== width)
                  setLayouts((m) => ({ ...m, [i]: { x, w: width } }));
              }}
            >
              {node}
            </View>
          ))}
        </ScrollView>
      </View>
      <PagerView
        ref={pager}
        style={{ flex: 1 }}
        initialPage={index}
        onPageScroll={onScroll}
        onPageSelected={onSelected}
        onPageScrollStateChanged={(e) => {
          if (e.nativeEvent.pageScrollState === "dragging") onDragStart();
        }}
        offscreenPageLimit={1}
      >
        {tabs.map((t, i) => (
          <View key={t.value} style={{ flex: 1 }} collapsable={false}>
            {!lazy || mounted.has(i) ? t.content : null}
          </View>
        ))}
      </PagerView>
    </View>
  );
}
