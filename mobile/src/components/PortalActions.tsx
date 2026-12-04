import { Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Pressable, Text, View } from "react-native";
import type { LayoutChangeEvent } from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import Animated, {
  Easing,
  FadeIn,
  interpolate,
  runOnJS,
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";

import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import { TIMING_FAST, TIMING_SMOOTH, hexWithAlpha } from "@/components/PortalUI";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";

/**
 * Réplicas de ProgressButton (mantener para confirmar) y SlideButton (deslizar
 * para confirmar) de HeroUI Pro, con la misma anatomía de capas:
 * etiqueta base → capa que barre con el color de la variante → etiqueta
 * invertida que contra-desplaza para el efecto de "barrido de color".
 * Todas las curvas son cúbicas suaves; el retorno no rebota.
 */
export type ActionVariant = "default" | "accent" | "success" | "danger";

function useVariantColors(variant: ActionVariant): {
  solid: string;
  onSolid: string;
  soft: string;
  text: string;
} {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const success = useThemeColor("success");
  const successFg = useThemeColor("success-foreground");
  const danger = useThemeColor("danger");
  const dangerFg = useThemeColor("danger-foreground");
  const fg = useThemeColor("foreground");
  const bg = useThemeColor("background");
  const def = useThemeColor("default");
  if (variant === "accent")
    return { solid: accent, onSolid: accentFg, soft: hexWithAlpha(accent, 0.16), text: accent };
  if (variant === "success")
    return { solid: success, onSolid: successFg, soft: hexWithAlpha(success, 0.16), text: success };
  if (variant === "danger")
    return { solid: danger, onSolid: dangerFg, soft: hexWithAlpha(danger, 0.14), text: danger };
  return { solid: fg, onSolid: bg, soft: def, text: fg };
}

// ── ProgressButton ──

export function ProgressButton({
  label,
  completedLabel,
  icon,
  variant = "default",
  holdDuration = 1600,
  isDisabled = false,
  autoReset = false,
  autoResetDelay = 1000,
  onComplete,
  accessibilityHint = "Mantén pulsado para confirmar",
  isLoading = false,
  resetKey,
}: {
  label: string;
  completedLabel?: string;
  icon?: PortalIconName;
  variant?: ActionVariant;
  holdDuration?: number;
  isDisabled?: boolean;
  autoReset?: boolean;
  autoResetDelay?: number;
  onComplete?: () => void;
  accessibilityHint?: string;
  /** Spinner en lugar del check mientras se guarda. */
  isLoading?: boolean;
  /** Cambiarlo vacía el botón (p. ej. si se canceló la elección o el guardado falló). */
  resetKey?: number | string;
}): JSX.Element {
  const c = useVariantColors(variant);
  const progress = useSharedValue(0);
  const scale = useSharedValue(1);
  const width = useSharedValue(0);
  const [done, setDone] = useState(false);
  const [seenReset, setSeenReset] = useState(resetKey);
  if (resetKey !== seenReset) {
    setSeenReset(resetKey);
    setDone(false);
  }

  // Al volver a «sin hacer» (reinicio), la capa se recoge con la misma curva.
  useEffect(() => {
    if (!done) progress.set(withTiming(0, TIMING_SMOOTH));
  }, [done, resetKey, progress]);

  const finish = () => {
    setDone(true);
    void hapticSuccess();
    onComplete?.();
  };

  useEffect(() => {
    if (!done || !autoReset) return;
    const t = setTimeout(() => {
      progress.set(withTiming(0, TIMING_SMOOTH));
      setDone(false);
    }, autoResetDelay);
    return () => clearTimeout(t);
  }, [done, autoReset, autoResetDelay, progress]);

  const start = () => {
    if (isDisabled || done) return;
    void hapticTap();
    scale.set(withTiming(0.985, { duration: 150, easing: Easing.out(Easing.cubic) }));
    const remaining = Math.max(120, holdDuration * (1 - progress.get()));
    progress.set(
      withTiming(1, { duration: remaining, easing: Easing.linear }, (finished) => {
        if (finished) runOnJS(finish)();
      })
    );
  };

  const cancel = () => {
    scale.set(withTiming(1, { duration: 150, easing: Easing.out(Easing.cubic) }));
    if (done) return;
    if (progress.get() < 1) progress.set(withTiming(0, TIMING_SMOOTH));
  };

  const rootStyle = useAnimatedStyle(() => ({ transform: [{ scale: scale.value }] }));
  // La capa barre de izquierda a derecha; el contenido invertido contra-desplaza.
  const overlayStyle = useAnimatedStyle(() => ({
    // Oculta hasta medir el ancho (si no, el primer cuadro saldría lleno).
    opacity: width.value > 0 ? 1 : 0,
    transform: [{ translateX: (progress.value - 1) * width.value }],
  }));
  const maskStyle = useAnimatedStyle(() => ({
    transform: [{ translateX: (1 - progress.value) * width.value }],
  }));

  const text = done && completedLabel ? completedLabel : label;
  const content = (color: string) => (
    <View className="flex-row items-center justify-center gap-2 px-5">
      {done && isLoading ? (
        <Spinner size="sm" color={color} />
      ) : done ? (
        <PortalIcon name="check" size={16} color={color} />
      ) : icon ? (
        <PortalIcon name={icon} size={16} color={color} />
      ) : null}
      <Text numberOfLines={1} style={{ color }} className="text-[14.5px] font-semibold">
        {text}
      </Text>
    </View>
  );

  return (
    <Animated.View style={rootStyle}>
      <Pressable
        onPressIn={start}
        onPressOut={cancel}
        disabled={isDisabled}
        accessibilityRole="button"
        accessibilityLabel={label}
        accessibilityHint={accessibilityHint}
        accessibilityState={{ disabled: isDisabled }}
        onLayout={(e: LayoutChangeEvent) => width.set(e.nativeEvent.layout.width)}
        style={{ backgroundColor: c.soft, opacity: isDisabled ? 0.45 : 1 }}
        className="h-12 justify-center overflow-hidden rounded-full"
      >
        {content(c.text)}
        <Animated.View
          pointerEvents="none"
          style={[overlayStyle, { backgroundColor: c.solid }]}
          className="absolute inset-0 justify-center overflow-hidden rounded-full"
        >
          <Animated.View style={maskStyle} className="absolute inset-0 justify-center">
            {content(c.onSolid)}
          </Animated.View>
        </Animated.View>
      </Pressable>
    </Animated.View>
  );
}

// ── SlideButton ──

const PAD = 4;

export function SlideButton({
  label,
  completedLabel,
  icon = "chevron-right",
  variant = "accent",
  completionThreshold = 0.85,
  isDisabled = false,
  isLoading = false,
  autoReset = false,
  autoResetDelay = 1000,
  onComplete,
  resetKey,
}: {
  label: string;
  completedLabel?: string;
  icon?: PortalIconName;
  variant?: ActionVariant;
  completionThreshold?: number;
  isDisabled?: boolean;
  /** Spinner en el pulgar mientras se envía. */
  isLoading?: boolean;
  autoReset?: boolean;
  autoResetDelay?: number;
  onComplete?: () => void;
  /** Cambiarlo devuelve el pulgar al inicio (p. ej. si el envío falló o se canceló). */
  resetKey?: number | string;
}): JSX.Element {
  const c = useVariantColors(variant);
  const x = useSharedValue(0);
  const track = useSharedValue(0);
  const thumb = 48;
  const [done, setDone] = useState(false);
  const [seenReset, setSeenReset] = useState(resetKey);
  if (resetKey !== seenReset) {
    setSeenReset(resetKey);
    setDone(false);
  }

  useEffect(() => {
    if (!done) x.set(withTiming(0, TIMING_SMOOTH));
  }, [done, resetKey, x]);

  useEffect(() => {
    if (!done || !autoReset) return;
    const t = setTimeout(() => setDone(false), autoResetDelay);
    return () => clearTimeout(t);
  }, [done, autoReset, autoResetDelay]);

  const finish = useCallback(() => {
    setDone(true);
    void hapticSuccess();
    onComplete?.();
  }, [onComplete]);
  const tick = useCallback(() => void hapticTap(), []);

  const pan = useMemo(
    () =>
      Gesture.Pan()
        .enabled(!isDisabled && !done && !isLoading)
        .activeOffsetX([-6, 6])
        .onBegin(() => {
          runOnJS(tick)();
        })
        .onUpdate((e) => {
          const max = Math.max(1, track.value - thumb - PAD * 2);
          x.set(Math.max(0, Math.min(max, e.translationX)));
        })
        .onEnd(() => {
          const max = Math.max(1, track.value - thumb - PAD * 2);
          if (x.value / max >= completionThreshold) {
            x.set(
              withTiming(max, TIMING_FAST, (finished) => {
                if (finished) runOnJS(finish)();
              }),
            );
          } else {
            x.set(withTiming(0, TIMING_SMOOTH));
          }
        }),
    [isDisabled, done, isLoading, completionThreshold, thumb, track, x, tick, finish],
  );

  const thumbStyle = useAnimatedStyle(() => ({ transform: [{ translateX: x.value }] }));
  // Relleno 100% en GPU (translateX sobre pista recortada) en vez de animar layout `width`.
  const fillStyle = useAnimatedStyle(() => {
    const innerW = Math.max(thumb, track.value - PAD * 2);
    return {
      transform: [{ translateX: x.value + thumb - innerW }],
    };
  });
  const underlayStyle = useAnimatedStyle(() => {
    const max = Math.max(1, track.value - thumb - PAD * 2);
    return { opacity: interpolate(x.value / max, [0, 0.6], [1, 0], "clamp") };
  });
  const overlayLabelStyle = useAnimatedStyle(() => {
    const max = Math.max(1, track.value - thumb - PAD * 2);
    return { opacity: interpolate(x.value / max, [0.5, 1], [0, 1], "clamp") };
  });

  return (
    <View
      onLayout={(e) => track.set(e.nativeEvent.layout.width)}
      accessible
      accessibilityRole="adjustable"
      accessibilityLabel={label}
      accessibilityHint="Desliza el círculo hasta el final para confirmar"
      accessibilityActions={[{ name: "activate", label }]}
      onAccessibilityAction={() => {
        if (!isDisabled && !done && !isLoading) {
          const max = Math.max(1, track.get() - thumb - PAD * 2);
          x.set(withTiming(max, TIMING_FAST));
          finish();
        }
      }}
      style={{ backgroundColor: c.soft, padding: PAD, opacity: isDisabled ? 0.45 : 1 }}
      className="h-14 justify-center overflow-hidden rounded-full"
    >
      {/* Etiqueta base, se desvanece al avanzar */}
      <Animated.View
        pointerEvents="none"
        style={underlayStyle}
        className="absolute inset-0 items-center justify-center pl-12"
      >
        <Text numberOfLines={1} style={{ color: c.text }} className="text-[14px] font-semibold">
          {label}
        </Text>
      </Animated.View>

      {/* Relleno de progreso desde la izquierda (recortado en pista, sin relayout de width) */}
      <View
        pointerEvents="none"
        style={{ position: "absolute", left: PAD, right: PAD, top: PAD, bottom: PAD }}
        className="overflow-hidden rounded-full"
      >
        <Animated.View
          style={[fillStyle, { backgroundColor: c.solid, width: "100%", height: "100%" }]}
          className="rounded-full"
        />
        <Animated.View
          style={overlayLabelStyle}
          className="absolute inset-0 flex-row items-center justify-center gap-2 pr-12"
        >
          <Text
            numberOfLines={1}
            style={{ color: c.onSolid }}
            className="text-[14px] font-semibold"
          >
            {completedLabel || label}
          </Text>
        </Animated.View>
      </View>

      <GestureDetector gesture={pan}>
        <Animated.View
          style={[thumbStyle, { width: thumb, height: thumb, backgroundColor: c.solid }]}
          className="items-center justify-center rounded-full"
        >
          {isLoading ? (
            <Spinner size="sm" color={c.onSolid} />
          ) : (
            <Animated.View key={done ? "done" : "idle"} entering={FadeIn.duration(140)}>
              <PortalIcon name={done ? "check" : icon} size={18} color={c.onSolid} />
            </Animated.View>
          )}
        </Animated.View>
      </GestureDetector>
    </View>
  );
}
