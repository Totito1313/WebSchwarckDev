import { BlurView } from "expo-blur";
import type { ComponentRef, JSX, ReactNode, RefObject } from "react";
import { createContext } from "react";
import { Platform, StyleSheet, View } from "react-native";
import type { StyleProp, ViewStyle } from "react-native";
import { useUniwind } from "uniwind";

/**
 * Desenfoque de fondo para la barra flotante. En iOS el BlurView desenfoca lo
 * que hay detrás tal cual; en Android necesita saber qué vista desenfocar
 * (BlurTargetView), que el layout de pestañas publica en este contexto. El
 * GlassView de HeroUI solo desenfoca en iOS (en Android pinta un color opaco),
 * por eso aquí se usa expo-blur directamente.
 */
const BlurTargetContext = createContext<RefObject<ComponentRef<typeof View> | null> | null>(null);

export function BlurTargetProvider({
  target,
  children,
}: {
  target: RefObject<ComponentRef<typeof View> | null>;
  children: ReactNode;
}): JSX.Element {
  return <BlurTargetContext.Provider value={target}>{children}</BlurTargetContext.Provider>;
}

export function BlurSurface({
  radius,
  intensity = 70,
  style,
}: {
  radius: number;
  intensity?: number;
  style?: StyleProp<ViewStyle>;
}): JSX.Element {
  const { theme } = useUniwind();
  const dark = theme === "dark";
  // En iOS UIVisualEffectView corre gratis en el compositor de hardware.
  // En Android, dimezisBlurView captura el árbol completo en cada frame (OnPreDrawListener),
  // provocando tirones al desplazar y animar; usamos una superficie traslúcida nítida con borde especular.
  const veil = dark ? "rgba(24, 24, 28, 0.62)" : "rgba(255, 255, 255, 0.66)";
  const androidGlass = dark ? "rgba(22, 22, 26, 0.94)" : "rgba(252, 252, 254, 0.96)";
  const canBlur = Platform.OS === "ios";

  return (
    <View
      pointerEvents="none"
      style={[StyleSheet.absoluteFill, { borderRadius: radius, overflow: "hidden" }, style]}
    >
      {canBlur ? (
        <BlurView
          intensity={intensity}
          tint={dark ? "dark" : "light"}
          style={StyleSheet.absoluteFill}
        />
      ) : null}
      <View
        style={[
          StyleSheet.absoluteFill,
          { backgroundColor: canBlur ? veil : androidGlass },
        ]}
      />
    </View>
  );
}
