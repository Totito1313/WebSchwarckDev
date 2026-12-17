import {
  Accordion,
  Alert as HeroAlert,
  Avatar,
  Button,
  Card,
  Chip,
  CloseButton,
  ControlField,
  Description,
  FieldError,
  Input,
  Label,
  ScrollShadow,
  SearchField,
  Separator,
  SkeletonGroup,
  Slider,
  Spinner,
  Surface,
  Switch,
  Tabs,
  TextArea,
  TextField,
  useThemeColor,
} from "heroui-native";
import { PortalHost } from "heroui-native/portal";
import type { ComponentRef, JSX, ReactNode } from "react";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import {
  Alert,
  Image,
  KeyboardAvoidingView,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  Share,
  Text,
  useWindowDimensions,
  View,
} from "react-native";
import type { StyleProp, TextInputProps, ViewStyle } from "react-native";
import { Gesture, GestureDetector, GestureHandlerRootView } from "react-native-gesture-handler";
import Animated, {
  Easing,
  FadeIn,
  FadeInDown,
  LinearTransition,
  runOnJS,
  useAnimatedStyle,
  useSharedValue,
  withRepeat,
  withTiming,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import Svg, { Circle, G, Polyline, Rect, Text as SvgText } from "react-native-svg";
import { useUniwind } from "uniwind";

import {
  HojaBackProvider,
  HojaPortalProvider,
  HojaPresenceReset,
  useHojaPresence,
} from "@/components/HojaPresence";
import type { HojaBackRegistry } from "@/components/HojaPresence";
import { useScreenEmbedded } from "@/components/ScreenEmbed";
import { SheetToastHost } from "@/components/PortalToast";
import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import { contrastText, formatCompact } from "@/lib/format";
import type { SemanticTone } from "@/lib/format";
import { isSafeStoragePath, useStorageUrl } from "@/lib/portal-media";
import { hapticTap, usePortal } from "@/lib/portal-store";
import type { PortalClient } from "@/lib/types";

export { PortalIcon };
export type { PortalIconName };
export type IoniconName = PortalIconName;

/** ScrollShadow horizontal con color acoplado automáticamente a la superficie contenedora. */
export function HorizontalScrollShadow({
  children,
  surface = "background",
  size = 26,
  contentContainerClassName,
  className,
}: {
  children: ReactNode;
  surface?: "background" | "surface" | "surface-secondary";
  size?: number;
  contentContainerClassName?: string;
  className?: string;
}): JSX.Element {
  const shadowColor = useThemeColor(surface);
  return (
    <ScrollShadow orientation="horizontal" size={size} color={shadowColor} className={className}>
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        contentContainerClassName={contentContainerClassName}
      >
        {children}
      </ScrollView>
    </ScrollShadow>
  );
}

export const TIMING_FAST = { duration: 140, easing: Easing.out(Easing.cubic) };
export const TIMING_SMOOTH = { duration: 210, easing: Easing.out(Easing.cubic) };
export const TIMING_SHEET = { duration: 240, easing: Easing.out(Easing.cubic) };

export function hexWithAlpha(hex: string, alpha: number): string {
  const clean = hex.replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  if (full.length !== 6) return `rgba(0,184,212,${alpha})`;
  const r = parseInt(full.slice(0, 2), 16);
  const g = parseInt(full.slice(2, 4), 16);
  const b = parseInt(full.slice(4, 6), 16);
  if ([r, g, b].some((x) => Number.isNaN(x))) return `rgba(0,184,212,${alpha})`;
  return `rgba(${r},${g},${b},${alpha})`;
}

function extractOuterLayoutStyle(cls: string): { outer?: ViewStyle; overrideFlex: boolean } {
  if (!cls) return { overrideFlex: false };
  const tokens = cls.split(/\s+/);
  const hasFlex1 = tokens.includes("flex-1");
  const hasMinW0 = tokens.includes("min-w-0");
  const hasWFull = tokens.includes("w-full");
  const hasShrink0 = tokens.includes("shrink-0");
  const hasSelfStretch = tokens.includes("self-stretch");
  const hasSelfStart = tokens.includes("self-start");
  const hasZ10 = tokens.includes("z-10");

  if (
    !hasFlex1 &&
    !hasMinW0 &&
    !hasWFull &&
    !hasShrink0 &&
    !hasSelfStretch &&
    !hasSelfStart &&
    !hasZ10
  ) {
    return { overrideFlex: false };
  }

  return {
    overrideFlex: hasFlex1,
    outer: {
      ...(hasFlex1 ? { flex: 1 } : null),
      ...(hasMinW0 ? { minWidth: 0 } : null),
      ...(hasWFull ? { width: "100%" as const } : null),
      ...(hasShrink0 ? { flexShrink: 0 } : null),
      ...(hasSelfStretch ? { alignSelf: "stretch" as const } : null),
      ...(hasSelfStart ? { alignSelf: "flex-start" as const } : null),
      ...(hasZ10 ? { zIndex: 10 } : null),
    },
  };
}

/** Pressable con micro-animación suave sin rebote (Reanimated en hilo UI). */
export function ScalePressable({
  children,
  onPress,
  disabled = false,
  scaleTo = 0.97,
  className = "",
  style,
  accessibilityLabel,
  hitSlop,
}: {
  children: ReactNode;
  onPress?: () => void;
  disabled?: boolean;
  scaleTo?: number;
  className?: string;
  style?: StyleProp<ViewStyle>;
  accessibilityLabel?: string;
  hitSlop?: number;
}): JSX.Element {
  const scale = useSharedValue(1);
  const animStyle = useAnimatedStyle(() => ({
    transform: [{ scale: scale.value }],
  }));
  const { outer, overrideFlex } = extractOuterLayoutStyle(className);

  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      accessibilityRole={onPress ? "button" : undefined}
      accessibilityLabel={accessibilityLabel}
      hitSlop={hitSlop}
      style={outer}
      onPressIn={() => {
        if (!disabled)
          scale.set(withTiming(scaleTo, { duration: 95, easing: Easing.out(Easing.quad) }));
      }}
      onPressOut={() => {
        scale.set(withTiming(1, TIMING_FAST));
      }}
    >
      <Animated.View
        style={[animStyle, overrideFlex ? { flex: 0, width: "100%" } : undefined, style]}
        className={className}
      >
        {children}
      </Animated.View>
    </Pressable>
  );
}

/** Cabecera de pantalla idéntica a PageHeader de /cliente-nuevo/. */
export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
  leading,
}: {
  eyebrow?: string;
  title: string;
  description?: string;
  actions?: ReactNode;
  /** Algo a la izquierda del título (p. ej. el logo del proyecto). */
  leading?: ReactNode;
}): JSX.Element {
  const embedded = useScreenEmbedded();
  if (embedded) {
    if (!description && !actions) return <View />;
    return (
      <View className="flex-row items-center justify-between gap-3">
        {description ? (
          <Text className="min-w-0 flex-1 text-[12.5px] leading-[17px] text-muted" numberOfLines={2}>
            {description}
          </Text>
        ) : (
          <View className="flex-1" />
        )}
        {actions ? <View className="flex-row items-center gap-1.5">{actions}</View> : null}
      </View>
    );
  }
  // Con logo o botones, van en una primera línea (con el antetítulo) y el título y la
  // descripción ocupan todo el ancho debajo: así no queda una columna estrecha con hueco al lado.
  const topRow = Boolean(leading || actions);
  return (
    <View>
      {topRow ? (
        <View className="flex-row items-center gap-3">
          {leading}
          <View className="min-w-0 flex-1">
            {eyebrow ? (
              <Text
                numberOfLines={2}
                className="text-[11px] font-semibold uppercase tracking-[0.8px] text-muted"
              >
                {eyebrow}
              </Text>
            ) : null}
          </View>
          {actions ? <View className="flex-row items-center gap-1.5">{actions}</View> : null}
        </View>
      ) : eyebrow ? (
        <Text className="mb-1 text-[11px] font-semibold uppercase tracking-[0.8px] text-muted">
          {eyebrow}
        </Text>
      ) : null}
      <Text
        className={`${topRow ? "mt-3" : ""} text-[26px] font-bold leading-[30px] tracking-tight text-foreground`}
      >
        {title}
      </Text>
      {description ? (
        <Text className="mt-1 text-[13px] leading-[19px] text-muted">{description}</Text>
      ) : null}
    </View>
  );
}

/** Tarjeta enmarcada estilo HeroUI Pro / Schwarck con transición de layout suave. */
export function Widget({
  title,
  description,
  action,
  children,
  flush = false,
  className = "",
  bodyClassName = "",
}: {
  title?: string;
  description?: string;
  action?: ReactNode;
  children: ReactNode;
  flush?: boolean;
  className?: string;
  bodyClassName?: string;
}): JSX.Element {
  return (
    <View
      className={`rounded-[26px] border border-border bg-surface-secondary p-1.5 ${className}`}
    >
      {title || action ? (
        <View className="flex-row items-center justify-between gap-2 px-3 pb-2 pt-2">
          <View className="min-w-0 flex-1">
            {title ? (
              <Text className="text-[14px] font-semibold tracking-tight text-foreground">
                {title}
              </Text>
            ) : null}
            {description ? (
              <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={2}>
                {description}
              </Text>
            ) : null}
          </View>
          {action}
        </View>
      ) : null}
      <View
        className={`rounded-[20px] border border-border bg-surface ${flush ? "p-2" : "p-3.5"} ${bodyClassName}`}
      >
        {children}
      </View>
    </View>
  );
}

/** Mini sparkline SVG para tendencias en KPIs de Rendimiento. */
export function SparklineSvg({
  values,
  color = "#00b8d4",
  width = 52,
  height = 22,
}: {
  values: number[];
  color?: string;
  width?: number;
  height?: number;
}): JSX.Element | null {
  if (values.length < 2) return null;
  const min = Math.min(...values);
  const max = Math.max(...values);
  const span = Math.max(1, max - min);
  const pts = values
    .map((v, i) => {
      const x = (i / (values.length - 1)) * (width - 4) + 2;
      const y = height - 3 - ((v - min) / span) * (height - 6);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <Svg width={width} height={height}>
      <Polyline
        points={pts}
        fill="none"
        stroke={color}
        strokeWidth={2}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </Svg>
  );
}

/** Ficha de variación porcentual idéntica a TrendChip de HeroUI Pro / Negocios. */
export function TrendChip({
  value,
  upIsGood = true,
  label,
}: {
  value: number | null | undefined;
  upIsGood?: boolean;
  label?: string;
}): JSX.Element | null {
  if (value == null || !Number.isFinite(value)) return null;
  const flat = Math.abs(value) < 0.005;
  const up = value > 0;
  const good = !flat && up === upIsGood;
  const chipColor = flat ? "default" : good ? "success" : "danger";
  const iconColor = flat ? "#8e8e93" : good ? "#34c759" : "#ff3b30";
  const iconName: PortalIconName = flat ? "minus" : up ? "arrow-up" : "arrow-down";
  const pct = Math.round(Math.abs(value) * 100);
  const text = `${flat ? "" : up ? "+" : "−"}${pct}%`;

  return (
    <View className="flex-row items-center gap-1.5">
      <Chip size="sm" variant="soft" color={chipColor} className="px-2 py-0.5">
        <PortalIcon name={iconName} size={10} color={iconColor} />
        <Chip.Label className="text-[10.5px] font-semibold">{text}</Chip.Label>
      </Chip>
      {label ? (
        <Text className="text-[11px] text-muted" numberOfLines={1}>
          {label}
        </Text>
      ) : null}
    </View>
  );
}

export interface KpiItem {
  label: string;
  value: string | number;
  sub?: string;
  delta?: number | null;
  trend?: number[];
  tone?: "default" | "accent" | "success" | "warning" | "danger";
  /** Si subir es bueno (cobros) o malo (gastos), para el color de la variación. */
  upIsGood?: boolean;
  onPress?: () => void;
}

export function KpiGrid({ items }: { items: KpiItem[] }): JSX.Element {
  return (
    <View className="flex-row flex-wrap gap-2">
      {items.map((item) => {
        const valueColor =
          item.tone === "accent"
            ? "text-accent"
            : item.tone === "success"
              ? "text-success"
              : item.tone === "warning"
                ? "text-warning"
                : item.tone === "danger"
                  ? "text-danger"
                  : "text-foreground";
        const sparkColor =
          item.tone === "success"
            ? "#34c759"
            : item.tone === "warning"
              ? "#ff9800"
              : item.tone === "danger"
                ? "#ff3b30"
                : "#00b8d4";

        const content = (
          <Surface variant="secondary" className="rounded-[18px] p-3">
            <View className="flex-row items-center justify-between gap-1">
              <Text className="flex-1 text-[11px] font-medium text-muted" numberOfLines={1}>
                {item.label}
              </Text>
              {typeof item.delta === "number" ? (
                <TrendChip value={item.delta} upIsGood={item.upIsGood ?? true} />
              ) : null}
            </View>
            <View className="mt-1 flex-row items-end justify-between gap-2">
              <Text className={`text-[22px] font-bold tracking-tight ${valueColor}`}>
                {item.value}
              </Text>
              {item.trend && item.trend.length >= 2 ? (
                <SparklineSvg values={item.trend} color={sparkColor} />
              ) : null}
            </View>
            {item.sub ? (
              <Text className="mt-0.5 text-[11px] text-muted" numberOfLines={1}>
                {item.sub}
              </Text>
            ) : null}
          </Surface>
        );

        return item.onPress ? (
          <View key={item.label} className="min-w-[47%] flex-1">
            <ScalePressable onPress={item.onPress} scaleTo={0.97}>
              {content}
            </ScalePressable>
          </View>
        ) : (
          <View key={item.label} className="min-w-[47%] flex-1">
            {content}
          </View>
        );
      })}
    </View>
  );
}

/** Selector de pestañas basado en HeroUI Native Tabs (composicion, accesibilidad y timing cúbico). */
export function Segment({
  items,
  value,
  onChange,
  scrollable = false,
}: {
  items: { id: string; label: string }[];
  value: string;
  onChange: (id: string) => void;
  scrollable?: boolean;
}): JSX.Element {
  const indicatorAnim = {
    width: { type: "timing" as const, config: TIMING_SMOOTH },
    height: { type: "timing" as const, config: TIMING_SMOOTH },
    translateX: { type: "timing" as const, config: TIMING_SMOOTH },
  };

  const triggers = (
    <>
      <Tabs.Indicator animation={indicatorAnim} className="rounded-full bg-segment" />
      {items.map((it) => (
        <Tabs.Trigger
          key={it.id}
          value={it.id}
          className={scrollable ? "rounded-full px-3.5 py-2" : "flex-1 rounded-full px-2.5 py-2"}
        >
          <Tabs.Label numberOfLines={1} className="text-[12px] font-semibold">
            {it.label}
          </Tabs.Label>
        </Tabs.Trigger>
      ))}
    </>
  );

  return (
    <Tabs
      value={value}
      onValueChange={(next) => {
        void hapticTap();
        onChange(next);
      }}
      variant="primary"
      className="w-full"
    >
      <Tabs.List className="w-full rounded-full border border-border bg-surface-secondary p-1">
        {scrollable ? (
          <Tabs.ScrollView scrollAlign="center" showsHorizontalScrollIndicator={false}>
            {triggers}
          </Tabs.ScrollView>
        ) : (
          triggers
        )}
      </Tabs.List>
    </Tabs>
  );
}

/** Slider discreto oficial de HeroUI Native para niveles (prioridad, intensidad…). */
export function PrioritySlider({
  label,
  options,
  value,
  onChange,
  color,
}: {
  label: string;
  options: string[];
  value: number;
  onChange: (idx: number) => void;
  color?: string;
}): JSX.Element {
  const maxIdx = Math.max(1, options.length - 1);
  const clamped = Math.max(0, Math.min(maxIdx, Math.round(value)));
  return (
    <HeroSlider
      label={label}
      value={clamped}
      onChange={(v) => onChange(Math.round(v))}
      min={0}
      max={maxIdx}
      step={1}
      color={color}
      discreteHaptics
      formatValue={(v) => options[Math.round(v)] || ""}
      ticks={options.map((o, i) => ({ value: i, label: o }))}
    />
  );
}

/** Sección desplegable basada en HeroUI Native Accordion con accesibilidad y transición cúbica. */
export function CollapsibleSection({
  open,
  onToggle,
  title,
  icon,
  badge,
  children,
}: {
  open: boolean;
  onToggle: () => void;
  title: string;
  icon?: IoniconName;
  badge?: ReactNode;
  children: ReactNode;
}): JSX.Element {
  const muted = useThemeColor("muted");

  return (
    <Accordion
      selectionMode="single"
      variant="surface"
      hideSeparator
      value={open ? "section" : undefined}
      onValueChange={() => {
        void hapticTap();
        onToggle();
      }}
      animation={{
        layout: {
          value: LinearTransition.duration(200).easing(Easing.out(Easing.cubic)),
        },
      }}
      className="rounded-[22px] border border-border bg-surface"
    >
      <Accordion.Item value="section">
        <Accordion.Trigger className="px-3.5 py-3">
          <View className="flex-1 flex-row items-center gap-2">
            {icon ? <PortalIcon name={icon} size={16} color={muted} /> : null}
            <Text className="text-[13.5px] font-semibold text-foreground">{title}</Text>
            {badge}
          </View>
          <Accordion.Indicator>
            <PortalIcon name="chevron-down" size={14} color={muted} />
          </Accordion.Indicator>
        </Accordion.Trigger>
        <Accordion.Content className="px-3.5 pb-3.5 pt-0">
          <Separator className="mb-3" />
          {children}
        </Accordion.Content>
      </Accordion.Item>
    </Accordion>
  );
}

/** Píldora de categoría/filtro con transición suave sin rebote. */
export function TagPill({
  label,
  active,
  onPress,
}: {
  label: string;
  active: boolean;
  onPress: () => void;
}): JSX.Element {
  const accent = useThemeColor("accent");
  return (
    <ScalePressable
      onPress={onPress}
      scaleTo={0.97}
      style={
        active
          ? {
              backgroundColor: hexWithAlpha(accent, 0.16),
              borderColor: hexWithAlpha(accent, 0.38),
            }
          : undefined
      }
      className={`rounded-full border px-3 py-1.5 ${active ? "" : "border-border bg-surface"}`}
    >
      <Text className={`text-[12px] font-semibold ${active ? "text-accent" : "text-foreground"}`}>
        {label}
      </Text>
    </ScalePressable>
  );
}

/** Burbuja de icono suave idéntica a Bubble en /cliente-nuevo/. */
export function Bubble({
  icon,
  color = "#00b8d4",
  size = 40,
}: {
  icon: IoniconName;
  color?: string;
  size?: number;
}): JSX.Element {
  return (
    <View
      style={{
        width: size,
        height: size,
        borderRadius: Math.round(size * 0.42),
        backgroundColor: hexWithAlpha(color, 0.14),
      }}
      className="shrink-0 items-center justify-center"
    >
      <PortalIcon name={icon} size={Math.round(size * 0.46)} color={color} />
    </View>
  );
}

const TONE_HEX: Record<SemanticTone, string> = {
  default: "#8e8e93",
  accent: "#00b8d4",
  success: "#34c759",
  warning: "#ff9800",
  danger: "#ff3b30",
  purple: "#9c27b0",
  blue: "#387aff",
};

const CHIP_SEMANTIC: Partial<
  Record<SemanticTone, "default" | "accent" | "success" | "warning" | "danger">
> = {
  default: "default",
  accent: "accent",
  success: "success",
  warning: "warning",
  danger: "danger",
};

/** Etiqueta de estado suave con HeroUI Native Chip + punto de color (idéntica a Tone de /cliente-nuevo/). */
export function Tone({
  label,
  tone = "default",
}: {
  label: string;
  tone?: SemanticTone;
}): JSX.Element {
  const hex = TONE_HEX[tone] || TONE_HEX.default;
  const semantic = CHIP_SEMANTIC[tone];
  if (semantic) {
    return (
      <Chip size="sm" variant="soft" color={semantic} className="self-start">
        <View style={{ backgroundColor: hex }} className="h-1.5 w-1.5 rounded-full" />
        <Chip.Label className="text-[11px] font-semibold">{label}</Chip.Label>
      </Chip>
    );
  }
  return (
    <Chip
      size="sm"
      variant="soft"
      color="default"
      style={{ backgroundColor: hexWithAlpha(hex, 0.15) }}
      className="self-start"
    >
      <View style={{ backgroundColor: hex }} className="h-1.5 w-1.5 rounded-full" />
      <Chip.Label style={{ color: hex }} className="text-[11px] font-semibold">
        {label}
      </Chip.Label>
    </Chip>
  );
}

/** Logo redondo de cliente con HeroUI Native Avatar (imagen o inicial con contraste legible). */
export function PortalLogo({
  client,
  size = 34,
}: {
  client?: PortalClient | null;
  size?: number;
}): JSX.Element {
  const bg = client?.accent || "#00b8d4";
  const fg = contrastText(bg);
  const letter = (client?.name || "S").trim().slice(0, 1).toUpperCase();
  // logo_url es una ruta del bucket privado del portal: se firma (o se usa tal cual si ya es URL).
  const logoUri = useStorageUrl(client?.logo_url);

  return (
    <Avatar
      alt={client?.name || "Schwarck"}
      animation="disable-all"
      style={{ width: size, height: size, borderRadius: size / 2 }}
      className="shrink-0 overflow-hidden"
    >
      {logoUri ? <Avatar.Image source={{ uri: logoUri }} /> : null}
      <Avatar.Fallback style={{ backgroundColor: bg }} className="items-center justify-center">
        <Text style={{ color: fg, fontSize: Math.round(size * 0.42) }} className="font-bold">
          {letter}
        </Text>
      </Avatar.Fallback>
    </Avatar>
  );
}

/** Nombre accesible de los botones que solo llevan icono (lectores de pantalla). */
const ICON_A11Y_LABEL: Partial<Record<string, string>> = {
  "trash-bin": "Eliminar",
  "trash-outline": "Eliminar",
  "paper-plane": "Enviar",
  "paper-plane-outline": "Enviar",
  send: "Enviar",
  link: "Hablar de un elemento",
  paperclip: "Adjuntar",
  plus: "Añadir",
  check: "Confirmar",
  xmark: "Cerrar",
  pencil: "Editar",
  "create-outline": "Editar",
  "copy-outline": "Copiar",
  "open-outline": "Abrir",
  "arrow-forward": "Continuar",
  "arrow-right": "Continuar",
  "checkmark-done-outline": "Marcar todo como visto",
};

/** Botón píldora nativo de HeroUI Native con intención semántica (primary/secondary/tertiary/ghost/danger) y Spinner. */
export function PillButton({
  label,
  icon,
  variant = "primary",
  size = "md",
  disabled = false,
  isLoading = false,
  onPress,
  className = "",
  accessibilityLabel,
}: {
  label?: string;
  icon?: IoniconName;
  variant?: "primary" | "secondary" | "tertiary" | "ghost" | "danger" | "danger-soft";
  size?: "sm" | "md" | "lg";
  disabled?: boolean;
  isLoading?: boolean;
  onPress: () => void;
  className?: string;
  /** Obligatorio en la práctica cuando el botón es solo un icono poco obvio. */
  accessibilityLabel?: string;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const accentFg = useThemeColor("accent-foreground");
  const danger = useThemeColor("danger");

  const iconColor =
    variant === "primary"
      ? accentFg
      : variant === "danger"
        ? "#ffffff"
        : variant === "danger-soft"
          ? danger
          : fg;

  const isIconOnly = !label && Boolean(icon);

  return (
    <Button
      variant={variant}
      size={size}
      isIconOnly={isIconOnly}
      isDisabled={disabled || isLoading}
      accessibilityLabel={accessibilityLabel ?? label ?? (icon ? ICON_A11Y_LABEL[icon] : undefined)}
      feedbackVariant="scale"
      animation={{
        scale: {
          value: 0.97,
          timingConfig: { duration: 100 },
        },
      }}
      onPress={onPress}
      className={`rounded-full ${
        variant === "secondary" ? "border border-border" : ""
      } ${className}`}
    >
      {isLoading ? (
        <Spinner size="sm" color={iconColor} />
      ) : icon ? (
        <PortalIcon name={icon} size={size === "sm" ? 13.5 : 15.5} color={iconColor} />
      ) : null}
      {label ? (
        <Button.Label
          className={`font-semibold ${
            size === "sm" ? "text-[12px]" : size === "lg" ? "text-[14.5px]" : "text-[13px]"
          }`}
        >
          {label}
        </Button.Label>
      ) : null}
    </Button>
  );
}

/** Campo de texto compuesto con HeroUI Native TextField + Label + Input/TextArea + Description + FieldError. */
export function FieldBox({
  label,
  hint,
  error,
  required = false,
  multiline = false,
  variant = "secondary",
  ...props
}: TextInputProps & {
  label?: string;
  hint?: string;
  error?: string;
  required?: boolean;
  multiline?: boolean;
  variant?: "primary" | "secondary";
}): JSX.Element {
  return (
    <TextField
      isRequired={required}
      isInvalid={Boolean(error)}
      isDisabled={props.editable === false}
      className="gap-1.5"
    >
      {label ? <Label className="text-[12px] font-semibold text-foreground">{label}</Label> : null}
      {multiline ? (
        <TextArea
          {...props}
          variant={variant}
          className="min-h-[92px] rounded-2xl border border-border px-3.5 py-2.5 text-[14px]"
        />
      ) : (
        <Input
          {...props}
          variant={variant}
          className="min-h-[44px] rounded-2xl border border-border px-3.5 py-2 text-[14px]"
        />
      )}
      {hint && !error ? <Description className="text-[11px]">{hint}</Description> : null}
      {error ? <FieldError className="text-[11.5px]">{error}</FieldError> : null}
    </TextField>
  );
}

/** Cabecera de sección dentro de un formulario/cajón. */
export function FormSection({ title }: { title: string }): JSX.Element {
  return (
    <View className="pt-1">
      <Text className="text-[10.5px] font-bold uppercase tracking-[0.9px] text-accent">
        {title}
      </Text>
    </View>
  );
}

const SWITCH_TIMING = { duration: 175, easing: Easing.out(Easing.cubic) };
/** Resorte sobreamortiguado (sin rebote) para el pulgar del Switch. */
const SWITCH_THUMB_SPRING = { damping: 120, stiffness: 1600, mass: 2, overshootClamping: true };

/**
 * Switch oficial de HeroUI Native (Switch.Thumb + StartContent + EndContent) con
 * colores atados al tema claro/oscuro: la pista apagada usa un gris que se ve
 * sobre superficies blancas y sobre negro, la encendida el acento (o `color`).
 * - icons "check": ✓ a la izquierda al encender, ✕ a la derecha al apagar.
 * - icons {on, off}: el icono va en el pulgar (p. ej. luna/sol para el tema).
 */
export function PortalSwitch({
  isSelected = false,
  onSelectedChange,
  isDisabled,
  color,
  icons = "check",
  accessibilityLabel,
  haptics = true,
}: {
  isSelected?: boolean;
  onSelectedChange?: (next: boolean) => void;
  isDisabled?: boolean;
  color?: string;
  icons?:
    | "check"
    | "none"
    | { on: PortalIconName; off: PortalIconName; onColor?: string; offColor?: string };
  accessibilityLabel?: string;
  /** false cuando la fila que lo contiene ya vibra (ControlField). */
  haptics?: boolean;
}): JSX.Element {
  const { theme } = useUniwind();
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const muted = useThemeColor("muted");
  const dark = theme === "dark";
  const onTrack = color || accent;
  const offTrack = dark ? "#3a3a3e" : "#d1d1d6";
  const onThumb = color ? "#ffffff" : accentFg;
  const onGlyph = color ? "#ffffff" : accentFg;
  const offGlyph = dark ? "#8e8e93" : muted;

  return (
    <Switch
      isSelected={isSelected}
      onSelectedChange={(next) => {
        if (haptics) void hapticTap();
        onSelectedChange?.(next);
      }}
      isDisabled={isDisabled}
      accessibilityLabel={accessibilityLabel}
      animation={{
        scale: { value: [1, 0.95], timingConfig: SWITCH_TIMING },
        backgroundColor: { value: [offTrack, onTrack], timingConfig: SWITCH_TIMING },
      }}
    >
      <Switch.Thumb
        animation={{
          left: { value: 2, springConfig: SWITCH_THUMB_SPRING },
          backgroundColor: { value: ["#ffffff", onThumb], timingConfig: SWITCH_TIMING },
        }}
      >
        {typeof icons === "object" ? (
          <Animated.View key={isSelected ? "on" : "off"} entering={FadeIn.duration(140)}>
            <PortalIcon
              name={isSelected ? icons.on : icons.off}
              size={11.5}
              color={
                isSelected ? icons.onColor || (color ? onTrack : accent) : icons.offColor || muted
              }
            />
          </Animated.View>
        ) : null}
      </Switch.Thumb>
      {icons === "check" ? (
        <>
          <Switch.StartContent className="left-[7px]">
            {isSelected ? (
              <Animated.View key="on" entering={FadeIn.duration(140)}>
                <PortalIcon name="check" size={10.5} color={onGlyph} />
              </Animated.View>
            ) : null}
          </Switch.StartContent>
          <Switch.EndContent className="right-[7px]">
            {!isSelected ? (
              <Animated.View key="off" entering={FadeIn.duration(140)}>
                <PortalIcon name="xmark" size={9.5} color={offGlyph} />
              </Animated.View>
            ) : null}
          </Switch.EndContent>
        </>
      ) : null}
    </Switch>
  );
}

/** Interruptor accesible basado en HeroUI Native ControlField (toda la fila es pulsable). */
export function SwitchRow({
  label,
  description,
  value,
  onChange,
  disabled = false,
  icon,
  color,
}: {
  label: string;
  description?: string;
  value: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  /** Icono de la fila (a la izquierda). */
  icon?: PortalIconName;
  color?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  return (
    <Surface variant="secondary" className="rounded-2xl border border-border px-3.5 py-2.5">
      <ControlField
        isSelected={value}
        isDisabled={disabled}
        onSelectedChange={(next) => {
          void hapticTap();
          onChange(next);
        }}
        className="flex-row items-center justify-between gap-3"
      >
        {icon ? (
          <View
            style={{
              backgroundColor: hexWithAlpha(value ? color || accent : muted, value ? 0.16 : 0.12),
            }}
            className="h-8 w-8 items-center justify-center rounded-xl"
          >
            <PortalIcon name={icon} size={15} color={value ? color || accent : muted} />
          </View>
        ) : null}
        <View className="min-w-0 flex-1">
          <Label className="text-[13px] font-semibold text-foreground">{label}</Label>
          {description ? (
            <Description className="mt-0.5 text-[11.5px]">{description}</Description>
          ) : null}
        </View>
        <ControlField.Indicator>
          <PortalSwitch color={color} accessibilityLabel={label} haptics={false} />
        </ControlField.Indicator>
      </ControlField>
    </Surface>
  );
}

/** Grupo de chips seleccionables (simple o múltiple, con punto de color e icono). */
export function ChipGroup({
  label,
  description,
  options,
  value,
  onChange,
  multiple = false,
  allowEmpty = false,
}: {
  label?: string;
  description?: string;
  options: { id: string; label: string; color?: string; icon?: IoniconName }[];
  value: string | string[];
  onChange: (next: string | string[]) => void;
  multiple?: boolean;
  allowEmpty?: boolean;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const selected = new Set(Array.isArray(value) ? value : value ? [value] : []);

  function toggle(id: string): void {
    if (multiple) {
      const next = new Set(selected);
      if (next.has(id)) {
        if (next.size > 1 || allowEmpty) next.delete(id);
      } else {
        next.add(id);
      }
      onChange([...next]);
    } else {
      if (selected.has(id) && allowEmpty) onChange("");
      else onChange(id);
    }
  }

  return (
    <View className="gap-1.5">
      {label ? <Text className="text-[12px] font-semibold text-foreground">{label}</Text> : null}
      <View className="flex-row flex-wrap gap-1.5">
        {options.map((opt) => {
          const active = selected.has(opt.id);
          const col = opt.color || accent;
          return (
            <ScalePressable
              key={opt.id}
              onPress={() => toggle(opt.id)}
              scaleTo={0.97}
              style={
                active
                  ? {
                      backgroundColor: hexWithAlpha(col, 0.16),
                      borderColor: hexWithAlpha(col, 0.48),
                    }
                  : undefined
              }
              className={`flex-row items-center gap-1.5 rounded-full border px-3 py-1.5 ${
                active ? "" : "border-border bg-surface-secondary"
              }`}
            >
              {opt.color ? (
                <View style={{ backgroundColor: opt.color }} className="h-2 w-2 rounded-full" />
              ) : null}
              {opt.icon ? (
                <PortalIcon name={opt.icon} size={13} color={active ? col : muted} />
              ) : null}
              <Text
                style={active ? { color: col } : undefined}
                className={`text-[12px] font-semibold ${active ? "" : "text-foreground"}`}
              >
                {opt.label}
              </Text>
            </ScalePressable>
          );
        })}
      </View>
      {description ? <Text className="text-[11px] text-muted">{description}</Text> : null}
    </View>
  );
}

/** Tarjeta visual para agrupar bloques dentro de un cajón sin saturar la vista. */
export function FormCard({
  title,
  icon,
  badge,
  children,
}: {
  title?: string;
  icon?: IoniconName;
  badge?: ReactNode;
  children: ReactNode;
}): JSX.Element {
  const accent = useThemeColor("accent");
  return (
    <View className="gap-3 rounded-[22px] border border-border/80 bg-surface-secondary/70 p-3.5">
      {title ? (
        <View className="flex-row items-center justify-between gap-2">
          <View className="flex-row items-center gap-2">
            {icon ? <PortalIcon name={icon} size={14} color={accent} /> : null}
            <Text className="text-[11px] font-bold uppercase tracking-[0.85px] text-accent">
              {title}
            </Text>
          </View>
          {badge}
        </View>
      ) : null}
      {children}
    </View>
  );
}

/** Selector desplegable estilo HeroUI Select con iconos, colores y descripciones. */
export function DropdownSelect({
  label,
  placeholder = "Seleccionar…",
  options,
  value,
  onChange,
  allowEmpty = false,
  emptyLabel = "Sin elegir",
}: {
  label?: string;
  placeholder?: string;
  options: {
    id: string;
    label: string;
    description?: string;
    color?: string;
    icon?: IoniconName;
  }[];
  value: string;
  onChange: (id: string) => void;
  allowEmpty?: boolean;
  emptyLabel?: string;
}): JSX.Element {
  const [open, setOpen] = useState(false);
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const selected = options.find((o) => o.id === value) ?? null;

  return (
    <View className="gap-1.5">
      {label ? <Text className="text-[12px] font-semibold text-foreground">{label}</Text> : null}
      <ScalePressable
        onPress={() => {
          void hapticTap();
          setOpen((v) => !v);
        }}
        scaleTo={0.985}
        style={open ? { borderColor: hexWithAlpha(accent, 0.55) } : undefined}
        className="flex-row items-center gap-2.5 rounded-2xl border border-border bg-field px-3.5 py-2.5"
      >
        {selected?.color ? (
          <View
            style={{ backgroundColor: selected.color }}
            className="h-2.5 w-2.5 shrink-0 rounded-full"
          />
        ) : null}
        {selected?.icon ? (
          <PortalIcon name={selected.icon} size={15} color={selected.color || accent} />
        ) : null}
        <View className="min-w-0 flex-1">
          <Text
            className={`text-[13.5px] font-semibold ${selected ? "text-foreground" : "text-muted"}`}
            numberOfLines={1}
          >
            {selected ? selected.label : placeholder}
          </Text>
          {selected?.description ? (
            <Text className="text-[11px] text-muted" numberOfLines={1}>
              {selected.description}
            </Text>
          ) : null}
        </View>
        <View className="h-7 w-7 items-center justify-center rounded-full bg-surface-secondary">
          <PortalIcon
            name={open ? "chevron-up" : "chevron-down"}
            size={14}
            color={open ? accent : muted}
          />
        </View>
      </ScalePressable>

      {open ? (
        <Animated.View
          entering={FadeInDown.duration(170)}
          layout={LinearTransition.duration(180)}
          className="gap-1 rounded-2xl border border-border bg-surface p-1.5"
        >
          {allowEmpty ? (
            <ScalePressable
              onPress={() => {
                void hapticTap();
                onChange("");
                setOpen(false);
              }}
              scaleTo={0.98}
              className={`flex-row items-center gap-2.5 rounded-xl px-3 py-2.5 ${
                !value ? "bg-surface-secondary" : ""
              }`}
            >
              <Text className="flex-1 text-[13px] font-medium text-muted">{emptyLabel}</Text>
              {!value ? <PortalIcon name="check" size={15} color={accent} /> : null}
            </ScalePressable>
          ) : null}
          {options.map((opt) => {
            const active = opt.id === value;
            const col = opt.color || accent;
            return (
              <ScalePressable
                key={opt.id}
                onPress={() => {
                  void hapticTap();
                  onChange(opt.id);
                  setOpen(false);
                }}
                scaleTo={0.98}
                style={active ? { backgroundColor: hexWithAlpha(col, 0.14) } : undefined}
                className="flex-row items-center gap-2.5 rounded-xl px-3 py-2.5"
              >
                {opt.icon ? (
                  <View
                    style={{ backgroundColor: hexWithAlpha(col, 0.16) }}
                    className="h-7 w-7 shrink-0 items-center justify-center rounded-full"
                  >
                    <PortalIcon name={opt.icon} size={13.5} color={col} />
                  </View>
                ) : opt.color ? (
                  <View
                    style={{ backgroundColor: opt.color }}
                    className="h-2.5 w-2.5 shrink-0 rounded-full"
                  />
                ) : null}
                <View className="min-w-0 flex-1">
                  <Text
                    style={active ? { color: col } : undefined}
                    className={`text-[13px] font-semibold ${active ? "" : "text-foreground"}`}
                    numberOfLines={1}
                  >
                    {opt.label}
                  </Text>
                  {opt.description ? (
                    <Text className="text-[11px] text-muted" numberOfLines={1}>
                      {opt.description}
                    </Text>
                  ) : null}
                </View>
                {active ? <PortalIcon name="circle-check-fill" size={17} color={col} /> : null}
              </ScalePressable>
            );
          })}
        </Animated.View>
      ) : null}
    </View>
  );
}

/** Stepper visual interactivo estilo HeroUI Pro / Negocios (nodos conectados con avance). */
export function StatusStepper({
  label,
  steps,
  value,
  onChange,
  scrollable = false,
  compact = false,
}: {
  label?: string;
  steps: { id: string; label: string; color?: string; icon?: IoniconName }[];
  value: string;
  onChange: (id: string) => void;
  scrollable?: boolean;
  compact?: boolean;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const border = useThemeColor("border");
  const activeIdx = Math.max(
    0,
    steps.findIndex((s) => s.id === value)
  );
  const activeColor = steps[activeIdx]?.color || accent;

  const content = (
    <View className={`flex-row items-start ${scrollable ? "gap-1 px-0.5" : "w-full"}`}>
      {steps.map((s, idx) => {
        const done = idx < activeIdx;
        const active = idx === activeIdx;
        const isLast = idx === steps.length - 1;
        const col = s.color || activeColor;

        return (
          <View
            key={s.id}
            style={scrollable ? { width: compact ? 64 : 78 } : { flex: 1 }}
            className="items-center"
          >
            <View className="w-full flex-row items-center">
              <View
                style={{
                  backgroundColor:
                    idx === 0 ? "transparent" : idx <= activeIdx ? activeColor : border,
                }}
                className="h-[2.5px] flex-1 rounded-full"
              />
              <ScalePressable
                onPress={() => {
                  void hapticTap();
                  onChange(s.id);
                }}
                scaleTo={0.92}
                hitSlop={6}
                style={
                  done
                    ? { backgroundColor: col, borderColor: col }
                    : active
                      ? { backgroundColor: hexWithAlpha(col, 0.18), borderColor: col }
                      : { borderColor: border }
                }
                className={`items-center justify-center rounded-full border-2 ${
                  compact ? "h-6 w-6" : "h-8 w-8"
                } ${done || active ? "" : "bg-surface"}`}
              >
                {done ? (
                  <PortalIcon name="check" size={compact ? 11.5 : 13.5} color="#ffffff" />
                ) : active ? (
                  s.icon ? (
                    <PortalIcon name={s.icon} size={compact ? 11 : 13.5} color={col} />
                  ) : (
                    <View
                      style={{ backgroundColor: col }}
                      className={compact ? "h-2 w-2 rounded-full" : "h-2.5 w-2.5 rounded-full"}
                    />
                  )
                ) : s.icon ? (
                  <PortalIcon name={s.icon} size={compact ? 10 : 12.5} color={muted} />
                ) : (
                  <View style={{ backgroundColor: border }} className="h-1.5 w-1.5 rounded-full" />
                )}
              </ScalePressable>
              <View
                style={{
                  backgroundColor: isLast ? "transparent" : idx < activeIdx ? activeColor : border,
                }}
                className="h-[2.5px] flex-1 rounded-full"
              />
            </View>
            <ScalePressable
              onPress={() => {
                void hapticTap();
                onChange(s.id);
              }}
              scaleTo={0.96}
              className="mt-1 px-0.5"
            >
              <Text
                numberOfLines={1}
                style={active ? { color: col } : undefined}
                className={`text-center ${
                  compact ? "text-[10px]" : "text-[11px]"
                } ${active ? "font-bold" : done ? "font-semibold text-foreground" : "font-medium text-muted"}`}
              >
                {s.label}
              </Text>
            </ScalePressable>
          </View>
        );
      })}
    </View>
  );

  return (
    <View className={compact ? "gap-1" : "gap-2"}>
      {label ? (
        <View className="flex-row items-center justify-between">
          <Text className="text-[12px] font-semibold text-foreground">{label}</Text>
          <Text style={{ color: activeColor }} className="text-[11.5px] font-bold">
            {steps[activeIdx]?.label}
          </Text>
        </View>
      ) : null}
      {scrollable ? (
        <HorizontalScrollShadow surface="surface" size={24}>
          {content}
        </HorizontalScrollShadow>
      ) : (
        content
      )}
    </View>
  );
}

/** Pulgar del Slider sin rebote: resorte críticamente amortiguado y sin sobrepaso. */
const SLIDER_THUMB_ANIMATION = {
  scale: {
    value: [1, 0.86] as [number, number],
    springConfig: { damping: 40, stiffness: 400, mass: 1, overshootClamping: true },
  },
};

/**
 * Slider oficial de HeroUI Native (Slider.Output + Track + Fill + Thumb) con la
 * pista, el relleno y el pulgar de su propio tema. Solo cambia de color si se
 * pide (p. ej. prioridad). Debajo, marcas que se tocan para saltar a ese valor,
 * colocadas en su posición real sobre la pista.
 */
export function HeroSlider({
  label,
  value,
  onChange,
  min,
  max,
  step = 1,
  formatValue,
  ticks,
  color,
  discreteHaptics = false,
}: {
  label: string;
  value: number;
  onChange: (next: number) => void;
  min: number;
  max: number;
  step?: number;
  formatValue?: (v: number) => string;
  ticks?: { value: number; label: string }[];
  color?: string;
  /** Vibra suave en cada paso (útil para pocos niveles). */
  discreteHaptics?: boolean;
}): JSX.Element {
  const clamped = Math.max(min, Math.min(max, Number.isFinite(value) ? value : min));
  const formatted = formatValue ? formatValue(clamped) : String(clamped);
  const [trackW, setTrackW] = useState(0);
  const thumbW = 28;
  const span = Math.max(1e-6, max - min);

  return (
    <Slider
      value={clamped}
      minValue={min}
      maxValue={max}
      step={step}
      onChange={(v) => {
        const next = Array.isArray(v) ? v[0] : v;
        if (typeof next !== "number" || Number.isNaN(next) || next === clamped) return;
        if (discreteHaptics) void hapticTap();
        onChange(next);
      }}
      onChangeEnd={() => {
        if (!discreteHaptics) void hapticTap();
      }}
      accessibilityLabel={label}
    >
      <View className="flex-row items-center justify-between gap-2">
        <Label className="text-[12px] font-semibold text-foreground">{label}</Label>
        <Slider.Output>
          {() => (
            <Text
              style={color ? { color } : undefined}
              className={`text-[12.5px] font-bold ${color ? "" : "text-foreground"}`}
            >
              {formatted}
            </Text>
          )}
        </Slider.Output>
      </View>

      <View onLayout={(e) => setTrackW(e.nativeEvent.layout.width)}>
        <Slider.Track>
          <Slider.Fill style={color ? { backgroundColor: color } : undefined} />
          <Slider.Thumb
            animation={SLIDER_THUMB_ANIMATION}
            styles={
              color
                ? {
                    thumbContainer: { backgroundColor: color },
                    thumbKnob: { backgroundColor: "#ffffff" },
                  }
                : undefined
            }
          />
        </Slider.Track>
      </View>

      {ticks?.length && trackW > 0 ? (
        <View style={{ height: 22 }}>
          {ticks.map((t, i) => {
            const active = clamped === t.value;
            const pct = (Math.max(min, Math.min(max, t.value)) - min) / span;
            const center = thumbW / 2 + pct * (trackW - thumbW);
            const first = i === 0 && pct <= 0.02;
            const last = i === ticks.length - 1 && pct >= 0.98;
            const W = 64;
            const left = first ? 0 : last ? trackW - W : center - W / 2;
            return (
              <ScalePressable
                key={t.value}
                onPress={() => {
                  void hapticTap();
                  onChange(t.value);
                }}
                scaleTo={0.94}
                hitSlop={4}
                style={{ position: "absolute", left, width: W, top: 0 }}
                className={`py-0.5 ${first ? "items-start" : last ? "items-end" : "items-center"}`}
              >
                <Text
                  numberOfLines={1}
                  style={active && color ? { color } : undefined}
                  className={`text-[11px] ${
                    active
                      ? `font-bold ${color ? "" : "text-foreground"}`
                      : "font-medium text-muted"
                  }`}
                >
                  {t.label}
                </Text>
              </ScalePressable>
            );
          })}
        </View>
      ) : null}
    </Slider>
  );
}

/** NumberStepper estilo HeroUI Pro / Negocios (píldora con botones − y +). */
export function NumberStepper({
  label,
  value,
  onChange,
  min = 0,
  max = 999999,
  step = 1,
  formatValue,
  size = "md",
}: {
  label?: string;
  value: number;
  onChange: (n: number) => void;
  min?: number;
  max?: number;
  step?: number;
  formatValue?: (n: number) => string;
  size?: "sm" | "md";
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const safe = Number.isFinite(value) ? value : min;
  const canDec = safe > min;
  const canInc = safe < max;
  const isSm = size === "sm";

  return (
    <View className="gap-1.5">
      {label ? <Text className="text-[12px] font-semibold text-foreground">{label}</Text> : null}
      <View
        className={`flex-row items-center self-start rounded-full bg-default p-0.5 ${
          isSm ? "h-8" : "h-10"
        }`}
      >
        <ScalePressable
          disabled={!canDec}
          onPress={() => {
            void hapticTap();
            onChange(Math.max(min, safe - step));
          }}
          scaleTo={0.9}
          className={`items-center justify-center rounded-full bg-surface ${
            isSm ? "h-7 w-7" : "h-8 w-8"
          } ${canDec ? "" : "opacity-35"}`}
        >
          <PortalIcon name="minus" size={isSm ? 13 : 15} color={fg} />
        </ScalePressable>
        <Text
          className={`px-3 text-center font-bold text-foreground ${
            isSm ? "min-w-[54px] text-[12px]" : "min-w-[74px] text-[13.5px]"
          }`}
        >
          {formatValue ? formatValue(safe) : String(safe)}
        </Text>
        <ScalePressable
          disabled={!canInc}
          onPress={() => {
            void hapticTap();
            onChange(Math.min(max, safe + step));
          }}
          scaleTo={0.9}
          className={`items-center justify-center rounded-full bg-surface ${
            isSm ? "h-7 w-7" : "h-8 w-8"
          } ${canInc ? "" : "opacity-35"}`}
        >
          <PortalIcon name="plus" size={isSm ? 13 : 15} color={fg} />
        </ScalePressable>
      </View>
    </View>
  );
}

/** Selector visual de hora con ajuste rápido −15/+15 min y parrilla de horarios. */
export function TimeQuickPicker({
  label,
  value,
  onChange,
  presets = ["09:00", "10:00", "11:00", "12:00", "14:00", "16:00", "18:00", "20:00"],
}: {
  label: string;
  value: string;
  onChange: (hhmm: string) => void;
  presets?: string[];
}): JSX.Element {
  const accent = useThemeColor("accent");
  const fg = useThemeColor("foreground");

  function nudge(deltaMins: number): void {
    const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
    const base = match ? Number(match[1]) * 60 + Number(match[2]) : 10 * 60;
    const next = (base + deltaMins + 24 * 60) % (24 * 60);
    const hh = String(Math.floor(next / 60)).padStart(2, "0");
    const mm = String(next % 60).padStart(2, "0");
    void hapticTap();
    onChange(`${hh}:${mm}`);
  }

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="text-[12px] font-semibold text-foreground">{label}</Text>
        <View className="flex-row items-center rounded-full bg-default p-0.5">
          <ScalePressable
            onPress={() => nudge(-15)}
            scaleTo={0.9}
            hitSlop={6}
            className="h-7 w-7 items-center justify-center rounded-full bg-surface"
          >
            <PortalIcon name="minus" size={13} color={fg} />
          </ScalePressable>
          <View className="flex-row items-center gap-1 px-2.5">
            <PortalIcon name="clock" size={12.5} color={accent} />
            <Text className="min-w-[44px] text-center text-[13px] font-bold text-foreground">
              {value || "10:00"}
            </Text>
          </View>
          <ScalePressable
            onPress={() => nudge(15)}
            scaleTo={0.9}
            hitSlop={6}
            className="h-7 w-7 items-center justify-center rounded-full bg-surface"
          >
            <PortalIcon name="plus" size={13} color={fg} />
          </ScalePressable>
        </View>
      </View>

      <HorizontalScrollShadow surface="surface" size={24}>
        <View className="flex-row gap-1.5">
          {presets.map((t) => (
            <TagPill
              key={t}
              label={t}
              active={value === t}
              onPress={() => {
                void hapticTap();
                onChange(t);
              }}
            />
          ))}
        </View>
      </HorizontalScrollShadow>
    </View>
  );
}

/** Anillo SVG de progreso (idéntico al ProgressCircle de «Hoy en tu proyecto»). */
export function ProgressRing({
  percent,
  size = 56,
  stroke = 5.5,
  color = "#34c759",
}: {
  percent: number;
  size?: number;
  stroke?: number;
  color?: string;
}): JSX.Element {
  const track = useThemeColor("default");
  const clamped = Math.max(0, Math.min(100, percent));
  const r = (size - stroke) / 2;
  const circ = 2 * Math.PI * r;
  const offset = circ - (clamped / 100) * circ;
  return (
    <View style={{ width: size, height: size }} className="items-center justify-center">
      <Svg width={size} height={size}>
        <Circle cx={size / 2} cy={size / 2} r={r} stroke={track} strokeWidth={stroke} fill="none" />
        <Circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          stroke={color}
          strokeWidth={stroke}
          strokeDasharray={`${circ} ${circ}`}
          strokeDashoffset={offset}
          strokeLinecap="round"
          fill="none"
          rotation="-90"
          origin={`${size / 2}, ${size / 2}`}
        />
      </Svg>
      <Text className="absolute text-[11px] font-bold text-foreground">{clamped}%</Text>
    </View>
  );
}

/** Gráfico de barras SVG interactivo con leyenda y selección táctil por mes. */
export function MiniBarChart({
  data,
  color = "#0097b2",
  secondaryColor,
  primaryLabel,
  secondaryLabel,
}: {
  data: { label: string; value: number; secondary?: number }[];
  color?: string;
  secondaryColor?: string;
  primaryLabel?: string;
  secondaryLabel?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const [selectedIdx, setSelectedIdx] = useState<number>(Math.max(0, data.length - 1));
  const safeIdx = Math.min(selectedIdx, Math.max(0, data.length - 1));
  const active = data[safeIdx];

  const maxVal = Math.max(1, ...data.map((d) => Math.max(d.value || 0, d.secondary || 0)));
  const w = 310;
  const h = 140;
  const chartH = 104;
  const colW = w / Math.max(1, data.length);

  return (
    <View className="gap-2">
      {active ? (
        <View className="flex-row flex-wrap items-center justify-between gap-2 rounded-2xl bg-surface-secondary px-3 py-2">
          <Text className="text-[12px] font-semibold capitalize text-foreground">
            {active.label}
          </Text>
          <View className="flex-row items-center gap-3">
            <View className="flex-row items-center gap-1.5">
              <View style={{ backgroundColor: color }} className="h-2 w-2 rounded-full" />
              <Text className="text-[12px] font-semibold text-foreground">
                {primaryLabel ? `${primaryLabel}: ` : ""}
                {formatCompact(active.value)}
              </Text>
            </View>
            {secondaryColor && typeof active.secondary === "number" ? (
              <View className="flex-row items-center gap-1.5">
                <View
                  style={{ backgroundColor: secondaryColor }}
                  className="h-2 w-2 rounded-full"
                />
                <Text className="text-[12px] text-muted">
                  {secondaryLabel ? `${secondaryLabel}: ` : ""}
                  {formatCompact(active.secondary)}
                </Text>
              </View>
            ) : null}
          </View>
        </View>
      ) : null}

      <View className="items-center pt-1">
        <Svg width="100%" height={h} viewBox={`0 0 ${w} ${h}`}>
          {data.map((d, i) => {
            const cx = i * colW + colW / 2;
            const h1 = Math.max(5, (d.value / maxVal) * chartH);
            const hasSecond = Boolean(secondaryColor && typeof d.secondary === "number");
            const h2 = hasSecond ? Math.max(5, ((d.secondary || 0) / maxVal) * chartH) : 0;
            const barW = hasSecond ? Math.min(14, colW * 0.3) : Math.min(24, colW * 0.5);
            const isSel = i === safeIdx;

            return (
              <G key={`${d.label}-${i}`} onPress={() => setSelectedIdx(i)}>
                <Rect
                  x={hasSecond ? cx - barW - 2 : cx - barW / 2}
                  y={chartH - h1 + 8}
                  width={barW}
                  height={h1}
                  rx={5}
                  fill={color}
                  opacity={isSel ? 1 : 0.45}
                />
                {hasSecond ? (
                  <Rect
                    x={cx + 2}
                    y={chartH - h2 + 8}
                    width={barW}
                    height={h2}
                    rx={5}
                    fill={secondaryColor}
                    opacity={isSel ? 1 : 0.45}
                  />
                ) : null}
                <SvgText
                  x={cx}
                  y={h - 6}
                  fontSize={10.5}
                  fontWeight={isSel ? "700" : "500"}
                  fill={isSel ? color : muted}
                  textAnchor="middle"
                >
                  {d.label}
                </SvgText>
              </G>
            );
          })}
        </Svg>
      </View>

      <View className="flex-row justify-between px-1">
        {data.map((d, i) => (
          <Pressable
            key={`btn-${d.label}-${i}`}
            onPress={() => setSelectedIdx(i)}
            className="flex-1 items-center py-0.5"
          >
            <View
              style={{ backgroundColor: i === safeIdx ? color : "transparent" }}
              className="h-1 w-4 rounded-full"
            />
          </Pressable>
        ))}
      </View>
    </View>
  );
}

/** Gráfico Donut SVG para «Alcance por red» en Rendimiento. */
export function DonutChartSvg({
  parts,
  totalLabel = "Total",
}: {
  parts: { key: string; label: string; value: number; color: string }[];
  totalLabel?: string;
}): JSX.Element {
  const total = Math.max(
    1,
    parts.reduce((s, p) => s + (p.value || 0), 0)
  );
  const size = 132;
  const stroke = 16;
  const r = (size - stroke) / 2;
  const circ = 2 * Math.PI * r;

  const segments = useMemo(() => {
    const out: {
      key: string;
      label: string;
      value: number;
      color: string;
      dash: number;
      rot: number;
      pct: number;
    }[] = [];
    let running = 0;
    for (const p of parts) {
      const ratio = p.value / total;
      const dash = ratio * circ;
      const rot = (running / total) * 360 - 90;
      running += p.value;
      out.push({ ...p, dash, rot, pct: Math.round(ratio * 100) });
    }
    return out;
  }, [parts, total, circ]);

  return (
    <View className="flex-row items-center gap-4">
      <View style={{ width: size, height: size }} className="items-center justify-center">
        <Svg width={size} height={size}>
          {segments.map((s) => (
            <Circle
              key={s.key}
              cx={size / 2}
              cy={size / 2}
              r={r}
              stroke={s.color}
              strokeWidth={stroke}
              strokeDasharray={`${Math.max(2, s.dash - 2)} ${circ}`}
              fill="none"
              rotation={s.rot}
              origin={`${size / 2}, ${size / 2}`}
            />
          ))}
        </Svg>
        <View className="absolute items-center">
          <Text className="text-[16px] font-bold text-foreground">{formatCompact(total)}</Text>
          <Text className="text-[10px] text-muted">{totalLabel}</Text>
        </View>
      </View>

      <View className="min-w-0 flex-1 gap-2">
        {segments.map((s) => (
          <View key={s.key} className="flex-row items-center justify-between gap-2">
            <View className="min-w-0 flex-1 flex-row items-center gap-2">
              <View style={{ backgroundColor: s.color }} className="h-2.5 w-2.5 rounded-full" />
              <Text className="text-[12.5px] font-medium text-foreground" numberOfLines={1}>
                {s.label}
              </Text>
            </View>
            <Text className="text-[12px] font-semibold text-muted">{s.pct}%</Text>
          </View>
        ))}
      </View>
    </View>
  );
}

/**
 * Hoja flotante estilo iPhone (4 esquinas redondeadas + margen perimetral + swipe-down).
 * Entra y sale con la misma curva cúbica (TIMING_SHEET). Al cerrarse baja hasta salir
 * de la pantalla y solo entonces se desmonta: si la cierra la persona (gesto, atrás, ✕,
 * fondo) avisa con onClose al terminar; si la cierra el código, el anfitrión la envuelve
 * en <HojaPresence> y la hoja hace la misma salida antes de irse.
 */
export function Hoja({
  open,
  onClose,
  eyebrow,
  title,
  subtitle,
  children,
  footer,
  scroll = true,
  stickToEnd = false,
  onAway,
}: {
  open: boolean;
  onClose: () => void;
  /** Tocar fuera o pulsar atrás: si devuelve true, la hoja no se cierra (hay algo a medias). */
  onAway?: (from: "fondo" | "atras") => boolean;
  eyebrow?: string;
  title?: string;
  subtitle?: string;
  children: ReactNode;
  footer?: ReactNode;
  /** false: el contenido no se desplaza (asistentes por pasos que caben en pantalla). */
  scroll?: boolean;
  /** Conversaciones: se abre en lo último y baja sola cuando llega algo nuevo. */
  stickToEnd?: boolean;
}): JSX.Element | null {
  const insets = useSafeAreaInsets();
  const { theme } = useUniwind();
  const { height: winH } = useWindowDimensions();
  const fg = useThemeColor("foreground");
  const surfaceColor = useThemeColor("surface");
  const presence = useHojaPresence();
  const wantOpen = open && presence.present;
  const portalHost = `hoja-${useId()}`;
  const scrollRef = useRef<ComponentRef<typeof ScrollView> | null>(null);
  const scrolledOnce = useRef(false);

  // Lo abierto encima dentro de la hoja (popovers): atrás lo cierra a ello primero.
  const backGuards = useRef<(() => void)[]>([]);
  const [backRegistry] = useState<HojaBackRegistry>(() => ({
    push: (onBack) => {
      backGuards.current = [...backGuards.current, onBack];
      return () => {
        backGuards.current = backGuards.current.filter((g) => g !== onBack);
      };
    },
  }));

  // exited: la hoja terminó de salir y ya no se pinta.
  const [exited, setExited] = useState(!wantOpen);
  if (wantOpen && exited) setExited(false);

  // Distancia de salida: toda la pantalla, para que nunca se desmonte a la vista.
  const offY = Math.max(480, winH);
  const translateY = useSharedValue(offY);
  const backdrop = useSharedValue(0);
  const scale = useSharedValue(0.96);
  const isClosing = useSharedValue(0);

  const finishDismiss = useCallback(() => {
    setExited(true);
    onClose();
  }, [onClose]);
  const finishExit = useCallback(() => setExited(true), []);

  const dismissAnimated = useCallback(() => {
    if (isClosing.get() === 1) return;
    isClosing.set(1);
    backdrop.set(withTiming(0, TIMING_SHEET));
    scale.set(withTiming(0.96, TIMING_SHEET));
    translateY.set(
      withTiming(offY, TIMING_SHEET, (finished) => {
        if (finished) runOnJS(finishDismiss)();
      }),
    );
  }, [isClosing, backdrop, scale, translateY, offY, finishDismiss]);

  useEffect(() => {
    if (exited) return;
    if (wantOpen) {
      // Entra (o vuelve si se estaba yendo) desde donde esté.
      isClosing.set(0);
      backdrop.set(withTiming(1, TIMING_SHEET));
      scale.set(withTiming(1, TIMING_SHEET));
      translateY.set(withTiming(0, TIMING_SHEET));
    } else if (isClosing.get() === 0) {
      // La cerró el código: misma salida que con el gesto.
      isClosing.set(1);
      backdrop.set(withTiming(0, TIMING_SHEET));
      scale.set(withTiming(0.96, TIMING_SHEET));
      translateY.set(
        withTiming(offY, TIMING_SHEET, (finished) => {
          if (finished) runOnJS(finishExit)();
        })
      );
    }
  }, [wantOpen, exited, offY, translateY, backdrop, scale, isClosing, finishExit]);

  // Ya fuera de la pantalla: el anfitrión puede desmontarla.
  useEffect(() => {
    if (exited && !wantOpen) presence.onExited();
  }, [exited, wantOpen, presence]);

  const panGesture = useMemo(
    () =>
      Gesture.Pan()
        .activeOffsetY(10)
        .failOffsetX([-18, 18])
        .onUpdate((e) => {
          if (isClosing.get() === 1) return;
          if (e.translationY > 0) {
            translateY.set(e.translationY);
            backdrop.set(Math.max(0.2, 1 - e.translationY / 340));
          }
        })
        .onEnd((e) => {
          if (isClosing.get() === 1) return;
          if (e.translationY > 85 || e.velocityY > 600) {
            isClosing.set(1);
            backdrop.set(withTiming(0, TIMING_SHEET));
            scale.set(withTiming(0.96, TIMING_SHEET));
            translateY.set(
              withTiming(offY, TIMING_SHEET, (finished) => {
                if (finished) runOnJS(finishDismiss)();
              }),
            );
          } else {
            translateY.set(withTiming(0, TIMING_SMOOTH));
            backdrop.set(withTiming(1, TIMING_SMOOTH));
          }
        }),
    [isClosing, translateY, backdrop, scale, offY, finishDismiss],
  );

  const backdropStyle = useAnimatedStyle(() => ({
    opacity: backdrop.value,
  }));

  const sheetStyle = useAnimatedStyle(() => ({
    transform: [{ translateY: translateY.value }, { scale: scale.value }],
  }));

  if (exited) return null;

  const body = (
    <Animated.View
      entering={FadeIn.duration(170)}
      className={scroll ? "gap-3.5" : "shrink gap-3.5"}
    >
      {children}
    </Animated.View>
  );

  return (
    <Modal
      visible
      transparent
      statusBarTranslucent
      animationType="none"
      onRequestClose={() => {
        const top = backGuards.current[backGuards.current.length - 1];
        if (top) top();
        else if (!onAway?.("atras")) dismissAnimated();
      }}
    >
      <GestureHandlerRootView className="flex-1">
        <HojaPresenceReset>
          <HojaPortalProvider name={portalHost}>
            <HojaBackProvider registry={backRegistry}>
            <SheetToastHost open={wantOpen}>
            <KeyboardAvoidingView
              behavior={Platform.OS === "ios" ? "padding" : "height"}
              style={{
                paddingHorizontal: 10,
                paddingTop: Math.max(24, insets.top + 10),
                paddingBottom: Math.max(12, insets.bottom + 8),
              }}
              className="flex-1 justify-end"
            >
              <Animated.View style={backdropStyle} className="absolute inset-0 bg-black/60">
                <Pressable className="flex-1" onPress={() => !onAway?.("fondo") && dismissAnimated()} />
              </Animated.View>

              <Animated.View
                style={[
                  sheetStyle,
                  {
                    maxHeight: "90%",
                    shadowColor: "#000",
                    shadowOpacity: theme === "dark" ? 0.6 : 0.24,
                    shadowRadius: 26,
                    shadowOffset: { width: 0, height: 12 },
                    elevation: 18,
                  },
                ]}
                className="overflow-hidden rounded-[30px] border border-border bg-surface"
              >
                <GestureDetector gesture={panGesture}>
                  <View>
                    <View className="items-center pb-1.5 pt-3">
                      <View className="h-1.5 w-11 rounded-full bg-default" />
                    </View>

                    {title || eyebrow ? (
                      <View className="flex-row items-start justify-between gap-3 border-b border-border/80 px-4 pb-3 pt-1">
                        <View className="min-w-0 flex-1">
                          {eyebrow ? (
                            <Text className="text-[10.5px] font-bold uppercase tracking-[0.85px] text-accent">
                              {eyebrow}
                            </Text>
                          ) : null}
                          {title ? (
                            <Text
                              className="text-[18.5px] font-bold tracking-tight text-foreground"
                              numberOfLines={2}
                            >
                              {title}
                            </Text>
                          ) : null}
                          {subtitle ? (
                            <Text
                              className="mt-0.5 text-[12px] leading-[17px] text-muted"
                              numberOfLines={2}
                            >
                              {subtitle}
                            </Text>
                          ) : null}
                        </View>
                        <CloseButton
                          onPress={dismissAnimated}
                          aria-label="Cerrar"
                          className="rounded-full bg-surface-secondary"
                        >
                          <PortalIcon name="xmark" size={15} color={fg} />
                        </CloseButton>
                      </View>
                    ) : null}
                  </View>
                </GestureDetector>

                {scroll ? (
                  <ScrollShadow size={36} color={surfaceColor} className="shrink">
                    <ScrollView
                      ref={scrollRef}
                      keyboardShouldPersistTaps="handled"
                      showsVerticalScrollIndicator={false}
                      contentContainerStyle={{ padding: 15, gap: 13 }}
                      onContentSizeChange={
                        stickToEnd
                          ? () => {
                              scrollRef.current?.scrollToEnd({ animated: scrolledOnce.current });
                              scrolledOnce.current = true;
                            }
                          : undefined
                      }
                    >
                      {body}
                    </ScrollView>
                  </ScrollShadow>
                ) : (
                  <View style={{ padding: 15 }} className="shrink">
                    {body}
                  </View>
                )}

                {footer ? (
                  <>
                    <Separator />
                    <View className="flex-row items-center justify-end gap-2 bg-surface-secondary/50 px-4 py-3">
                      {footer}
                    </View>
                  </>
                ) : null}
              </Animated.View>
            </KeyboardAvoidingView>
            </SheetToastHost>
            </HojaBackProvider>
          </HojaPortalProvider>
        </HojaPresenceReset>
        <PortalHost name={portalHost} />
      </GestureHandlerRootView>
    </Modal>
  );
}

export function EmptyCard({
  icon,
  title,
  description,
  action,
}: {
  icon: IoniconName;
  title: string;
  description?: string;
  action?: ReactNode;
}): JSX.Element {
  const muted = useThemeColor("muted");
  return (
    <View className="items-center justify-center gap-2 py-6">
      <View className="h-11 w-11 items-center justify-center rounded-2xl bg-surface-secondary">
        <PortalIcon name={icon} size={20} color={muted} />
      </View>
      <Text className="text-center text-[14px] font-semibold text-foreground">{title}</Text>
      {description ? (
        <Text className="max-w-[260px] text-center text-[12px] leading-[18px] text-muted">
          {description}
        </Text>
      ) : null}
      {action ? <View className="pt-2">{action}</View> : null}
    </View>
  );
}

export function BiometricLockScreen(): JSX.Element {
  const { unlockWithBiometrics, signOut, activeEntry } = usePortal();
  const accent = useThemeColor("accent");

  return (
    <View className="flex-1 items-center justify-center bg-background px-6">
      <Widget className="w-full max-w-[360px]" bodyClassName="items-center gap-5 py-7">
        <View className="h-16 w-16 items-center justify-center rounded-3xl bg-surface-secondary">
          <PortalIcon name="fingerprint" size={32} color={accent} />
        </View>
        <View className="items-center gap-1">
          <Text className="text-xl font-bold text-foreground">Portal bloqueado</Text>
          <Text className="text-center text-xs leading-5 text-muted">
            Usa tu huella o Face ID para acceder a{" "}
            {activeEntry?.client.name || "tu portal Schwarck"}.
          </Text>
        </View>
        <PillButton
          label="Desbloquear ahora"
          size="lg"
          className="w-full"
          onPress={() => void unlockWithBiometrics()}
        />
        <PillButton
          label="Cambiar cuenta"
          variant="ghost"
          size="sm"
          onPress={() => void signOut()}
        />
      </Widget>
    </View>
  );
}

/** Diálogo nativo de confirmación para evitar borrados o cancelaciones accidentales. */
export function confirmAction({
  title,
  message,
  confirmLabel = "Eliminar",
  destructive = true,
  onConfirm,
}: {
  title: string;
  message?: string;
  confirmLabel?: string;
  destructive?: boolean;
  onConfirm: () => void | Promise<void>;
}): void {
  Alert.alert(title, message, [
    { text: "Cancelar", style: "cancel" },
    {
      text: confirmLabel,
      style: destructive ? "destructive" : "default",
      onPress: () => {
        void onConfirm();
      },
    },
  ]);
}

/** Barra de búsqueda nativa basada en HeroUI Native SearchField con iconos Gravity UI. */
export function SearchBar({
  value,
  onChangeText,
  placeholder = "Buscar…",
}: {
  value: string;
  onChangeText: (text: string) => void;
  placeholder?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");

  return (
    <SearchField value={value} onChange={onChangeText}>
      <SearchField.Group>
        <SearchField.SearchIcon>
          <PortalIcon name="magnifier" size={15} color={muted} />
        </SearchField.SearchIcon>
        <SearchField.Input
          placeholder={placeholder}
          className="rounded-2xl border border-border text-[14px]"
        />
        <SearchField.ClearButton aria-label="Limpiar búsqueda">
          <PortalIcon name="circle-xmark-fill" size={15} color={muted} />
        </SearchField.ClearButton>
      </SearchField.Group>
    </SearchField>
  );
}

/** Banner compacto de modo sin conexión con HeroUI Native Alert. */
export function OfflineBanner({
  offline,
  pending = 0,
  onRetry,
}: {
  offline: boolean;
  pending?: number;
  onRetry: () => void;
}): JSX.Element | null {
  if (!offline && pending <= 0) return null;
  const title = offline
    ? "Sin conexión"
    : `${pending} ${pending === 1 ? "envío pendiente" : "envíos pendientes"}`;
  const desc =
    pending > 0
      ? offline
        ? `${pending} ${pending === 1 ? "cambio guardado" : "cambios guardados"} en cola; se enviarán al volver la señal.`
        : "Listos para sincronizar con el servidor."
      : "Mostrando la última copia guardada";
  return (
    <HeroAlert status="warning" className="rounded-2xl border border-warning/35 bg-warning/10">
      <HeroAlert.Indicator>
        <PortalIcon name="cloud-slash" size={16} color="#ff9800" />
      </HeroAlert.Indicator>
      <HeroAlert.Content>
        <HeroAlert.Title className="text-[12.5px]">{title}</HeroAlert.Title>
        <HeroAlert.Description className="text-[11.5px]">{desc}</HeroAlert.Description>
      </HeroAlert.Content>
      <PillButton
        label={pending > 0 && !offline ? "Sincronizar" : "Reintentar"}
        size="sm"
        variant="secondary"
        onPress={onRetry}
      />
    </HeroAlert>
  );
}

/** Mensaje de conversación inspirado en ChatMessage de HeroUI Pro / Negocios. */
/** Foto de un mensaje del chat: la del teléfono (uri) o la del bucket del portal (path). */
export type ChatImageItem = {
  key: string;
  uri?: string | null;
  path?: string | null;
  width?: number;
  height?: number;
};

/** Algo del proyecto mencionado en un mensaje, como chip que se toca. */
export type ChatRefItem = {
  key: string;
  label: string;
  icon: PortalIconName;
  color: string;
  onPress?: () => void;
};

function ChatImage({
  item,
  single,
  onPress,
}: {
  item: ChatImageItem;
  single: boolean;
  onPress?: (uri: string) => void;
}): JSX.Element {
  const safePath = item.path && isSafeStoragePath(item.path) ? item.path : null;
  const signed = useStorageUrl(safePath);
  const localPreview =
    !safePath && item.uri && /^(file|content):\/\//i.test(item.uri) ? item.uri : null;
  const uri = signed || localPreview;
  const ratio = item.width && item.height ? item.width / item.height : 4 / 3;
  return (
    <ScalePressable
      onPress={() => (uri ? onPress?.(uri) : undefined)}
      scaleTo={0.98}
      accessibilityLabel="Ver la foto"
      style={
        single
          ? { width: ratio < 1 ? 180 : 220, aspectRatio: Math.max(0.8, Math.min(1.8, ratio)) }
          : { width: 108, height: 108 }
      }
      className="overflow-hidden rounded-[14px] bg-default"
    >
      {uri ? (
        <Image source={{ uri }} resizeMode="cover" style={{ width: "100%", height: "100%" }} />
      ) : (
        <View className="flex-1 items-center justify-center">
          <Spinner size="sm" />
        </View>
      )}
    </ScalePressable>
  );
}

function ChatAttachments({
  images,
  refs,
  onImagePress,
}: {
  images?: ChatImageItem[];
  refs?: ChatRefItem[];
  onImagePress?: (uri: string) => void;
}): JSX.Element | null {
  if (!images?.length && !refs?.length) return null;
  return (
    <View className="gap-1.5">
      {images?.length ? (
        <View className="flex-row flex-wrap gap-1.5">
          {images.map((img) => (
            <ChatImage key={img.key} item={img} single={images.length === 1} onPress={onImagePress} />
          ))}
        </View>
      ) : null}
      {refs?.length ? (
        <View className="flex-row flex-wrap gap-1.5">
          {refs.map((r) => (
            <ScalePressable
              key={r.key}
              onPress={r.onPress}
              disabled={!r.onPress}
              scaleTo={0.96}
              accessibilityLabel={`Abrir ${r.label}`}
              style={{ backgroundColor: hexWithAlpha(r.color, 0.14) }}
              className="max-w-[240px] flex-row items-center gap-1.5 rounded-full px-2.5 py-1"
            >
              <PortalIcon name={r.icon} size={12} color={r.color} />
              <Text numberOfLines={1} style={{ color: r.color }} className="shrink text-[12px] font-semibold">
                {r.label}
              </Text>
            </ScalePressable>
          ))}
        </View>
      ) : null}
    </View>
  );
}

export function ChatMessage({
  mine = false,
  author,
  time,
  text,
  accentColor,
  onCopy,
  showAuthor = true,
  status,
  onRetry,
  images,
  refs,
  onImagePress,
}: {
  mine?: boolean;
  author?: string | null;
  time?: string;
  text: string;
  accentColor?: string;
  onCopy?: () => void;
  /** Falso cuando el mensaje sigue a otro del mismo autor: se agrupan sin repetir cabecera. */
  showAuthor?: boolean;
  /** Estado de un mensaje propio: enviándose, enviado, visto por el otro lado o fallido. */
  status?: "sending" | "sent" | "seen" | "failed";
  onRetry?: () => void;
  /** Fotos del mensaje. */
  images?: ChatImageItem[];
  /** Cosas del proyecto mencionadas. */
  refs?: ChatRefItem[];
  onImagePress?: (uri: string) => void;
}): JSX.Element {
  const danger = useThemeColor("danger");
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const initials = (author || "S")
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((p) => p[0])
    .join("")
    .toUpperCase();

  const handleCopyOrShare = () => {
    void hapticTap();
    if (onCopy) {
      onCopy();
      return;
    }
    void Share.share({ message: text });
  };

  if (mine) {
    return (
      <View className={`items-end ${showAuthor ? "gap-1" : "-mt-2 gap-1"}`}>
        {time && showAuthor ? <Text className="px-1 text-[10.5px] text-muted">{time}</Text> : null}
        <View
          style={{
            backgroundColor: hexWithAlpha(
              accentColor || accent,
              status === "sending" ? 0.08 : 0.14
            ),
            borderColor:
              status === "failed"
                ? hexWithAlpha(danger, 0.55)
                : hexWithAlpha(accentColor || accent, 0.28),
          }}
          className={`max-w-[84%] gap-2 rounded-[20px] border px-3.5 py-2.5 ${showAuthor ? "rounded-br-[6px]" : ""}`}
        >
          <ChatAttachments images={images} refs={refs} onImagePress={onImagePress} />
          {text ? (
            <Text
              className={`text-[13.5px] leading-[19.5px] ${status === "sending" ? "text-muted" : "text-foreground"}`}
            >
              {text}
            </Text>
          ) : null}
        </View>
        <View className="flex-row items-center gap-1 pr-1">
          {status === "sending" ? (
            <Text className="text-[10px] text-muted">Enviando…</Text>
          ) : status === "failed" ? (
            <ScalePressable
              onPress={onRetry}
              scaleTo={0.92}
              hitSlop={6}
              accessibilityLabel="Reintentar envío"
              className="flex-row items-center gap-1 rounded-full px-1.5 py-0.5"
            >
              <PortalIcon name="circle-exclamation" size={11} color={danger} />
              <Text style={{ color: danger }} className="text-[10px] font-semibold">
                No se envió · Reintentar
              </Text>
            </ScalePressable>
          ) : (
            <>
              {status === "sent" ? (
                <View className="flex-row items-center gap-0.5 pr-1">
                  <PortalIcon name="check" size={10} color={muted} />
                  <Text className="text-[10px] text-muted">Enviado</Text>
                </View>
              ) : status === "seen" ? (
                <View className="flex-row items-center gap-0.5 pr-1">
                  <PortalIcon name="check-double" size={11} color={accentColor || accent} />
                  <Text style={{ color: accentColor || accent }} className="text-[10px] font-semibold">
                    Visto
                  </Text>
                </View>
              ) : null}
              <ScalePressable
                onPress={handleCopyOrShare}
                scaleTo={0.92}
                hitSlop={6}
                accessibilityLabel="Compartir mensaje"
                className="flex-row items-center gap-1 rounded-full px-1.5 py-0.5"
              >
                <PortalIcon name="copy" size={11} color={muted} />
                <Text className="text-[10px] text-muted">Compartir</Text>
              </ScalePressable>
            </>
          )}
        </View>
      </View>
    );
  }

  return (
    <View className={`flex-row items-start gap-2.5 ${showAuthor ? "" : "-mt-2"}`}>
      {showAuthor ? (
        <Avatar
          alt={author || "Equipo"}
          size="sm"
          variant="soft"
          color="default"
          animation="disable-all"
          className="mt-0.5 h-8 w-8 shrink-0"
        >
          <Avatar.Fallback>
            <Text className="text-[11px] font-bold text-foreground">{initials || "S"}</Text>
          </Avatar.Fallback>
        </Avatar>
      ) : (
        <View className="w-8 shrink-0" />
      )}
      <View className="min-w-0 flex-1 items-start gap-1">
        {showAuthor ? (
          <View className="flex-row items-baseline gap-2">
            <Text className="text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
              {author || "Equipo"}
            </Text>
            {time ? <Text className="text-[10.5px] text-muted">{time}</Text> : null}
          </View>
        ) : null}
        <View
          className={`max-w-[92%] gap-2 rounded-[20px] border border-border bg-surface-secondary px-3.5 py-2.5 ${showAuthor ? "rounded-tl-[6px]" : ""}`}
        >
          <ChatAttachments images={images} refs={refs} onImagePress={onImagePress} />
          {text ? (
            <Text className="text-[13.5px] leading-[19.5px] text-foreground">{text}</Text>
          ) : null}
        </View>
        <ScalePressable
          onPress={handleCopyOrShare}
          scaleTo={0.92}
          hitSlop={6}
          accessibilityLabel="Compartir mensaje"
          className="flex-row items-center gap-1 rounded-full px-1.5 py-0.5"
        >
          <PortalIcon name="copy" size={11} color={muted} />
          <Text className="text-[10px] text-muted">Compartir</Text>
        </ScalePressable>
      </View>
    </View>
  );
}

/** «Schwarck está escribiendo…»: tres puntos que laten (opacidad, sin rebote). */
export function ChatTyping({ name }: { name: string }): JSX.Element {
  const muted = useThemeColor("muted");
  const t = useSharedValue(0);
  useEffect(() => {
    t.set(withRepeat(withTiming(1, { duration: 900, easing: Easing.inOut(Easing.cubic) }), -1, true));
  }, [t]);
  const d1 = useAnimatedStyle(() => ({ opacity: 0.3 + 0.7 * t.value }));
  const d2 = useAnimatedStyle(() => ({ opacity: 0.3 + 0.7 * (1 - Math.abs(t.value - 0.5) * 2) }));
  const d3 = useAnimatedStyle(() => ({ opacity: 1 - 0.7 * t.value }));
  return (
    <Animated.View
      entering={FadeIn.duration(160)}
      accessibilityLiveRegion="polite"
      accessibilityLabel={`${name} está escribiendo`}
      className="flex-row items-center gap-2 pl-1"
    >
      <View className="flex-row items-center gap-1 rounded-full border border-border bg-surface-secondary px-3 py-2">
        {[d1, d2, d3].map((st, i) => (
          <Animated.View key={i} style={[st, { backgroundColor: muted }]} className="h-1.5 w-1.5 rounded-full" />
        ))}
      </View>
      <Text className="text-[11.5px] text-muted">{name} está escribiendo…</Text>
    </Animated.View>
  );
}

/** Contenedor de conversación con espaciado uniforme (HeroUI Pro ChatThread). */
export function ChatThread({ children }: { children: ReactNode }): JSX.Element {
  return <View className="gap-3.5">{children}</View>;
}

/** Tarjeta de decisión / aprobación inspirada en ApprovalCard de HeroUI Pro / Negocios. */
export function ApprovalCard({
  media,
  title,
  subtitle,
  details = [],
  lines = [],
  total,
  note,
  children,
  approveLabel = "Aprobar",
  rejectLabel = "Rechazar",
  onApprove,
  onReject,
  middle,
  status,
  isBusy = false,
}: {
  media?: ReactNode;
  title: string;
  subtitle?: string;
  details?: [string, string][];
  lines?: [string, string][];
  total?: [string, string];
  note?: { label: string; tone?: "success" | "warning" | "danger" | "accent" | "default" };
  children?: ReactNode;
  approveLabel?: string;
  rejectLabel?: string;
  onApprove?: () => void;
  onReject?: () => void;
  middle?: { label: string; onPress: () => void };
  status?: "approved" | "rejected" | "changes" | null;
  isBusy?: boolean;
}): JSX.Element {
  const decided = status === "approved" || status === "rejected";
  return (
    <Card variant="default" className="gap-3.5 rounded-[24px] border border-border p-4">
      <Card.Header className="flex-row items-start gap-3">
        {media ? <View className="shrink-0">{media}</View> : null}
        <View className="min-w-0 flex-1 gap-0.5">
          <Card.Title className="text-[15.5px] font-bold leading-[20px] text-foreground">
            {title}
          </Card.Title>
          {subtitle ? (
            <Card.Description className="text-[12.5px] text-muted">{subtitle}</Card.Description>
          ) : null}
        </View>
        {status === "approved" ? (
          <Chip size="sm" variant="soft" color="success">
            <Chip.Label className="text-[11px] font-semibold">Aprobada</Chip.Label>
          </Chip>
        ) : status === "rejected" ? (
          <Chip size="sm" variant="soft" color="danger">
            <Chip.Label className="text-[11px] font-semibold">Rechazada</Chip.Label>
          </Chip>
        ) : status === "changes" ? (
          <Chip size="sm" variant="soft" color="warning">
            <Chip.Label className="text-[11px] font-semibold">Cambios</Chip.Label>
          </Chip>
        ) : null}
      </Card.Header>

      {details.length > 0 ? (
        <View className="flex-row flex-wrap gap-x-4 gap-y-2.5">
          {details.map(([k, v]) => (
            <View key={k} className="min-w-[44%] flex-1">
              <Text className="text-[10.5px] font-medium uppercase tracking-[0.5px] text-muted">
                {k}
              </Text>
              <Text className="mt-0.5 text-[13px] font-semibold text-foreground" numberOfLines={1}>
                {v}
              </Text>
            </View>
          ))}
        </View>
      ) : null}

      {lines.length > 0 || total ? (
        <>
          <Separator />
          <View className="gap-1.5">
            {lines.map(([k, v]) => (
              <View key={k} className="flex-row items-center justify-between gap-2">
                <Text className="text-[12.5px] text-muted">{k}</Text>
                <Text className="text-[12.5px] font-medium text-foreground">{v}</Text>
              </View>
            ))}
            {total ? (
              <View className="mt-0.5 flex-row items-center justify-between gap-2">
                <Text className="text-[13.5px] font-bold text-foreground">{total[0]}</Text>
                <Text className="text-[14px] font-bold text-foreground">{total[1]}</Text>
              </View>
            ) : null}
          </View>
        </>
      ) : null}

      {children}

      {note ? (
        <Chip size="sm" variant="soft" color={note.tone || "accent"} className="self-start">
          <Chip.Label className="text-[11.5px] font-semibold">{note.label}</Chip.Label>
        </Chip>
      ) : null}

      {!decided && (onApprove || onReject || middle) ? (
        <>
          <Separator />
          <Card.Footer className="flex-row flex-wrap items-center justify-end gap-2">
            {onReject ? (
              <PillButton
                label={rejectLabel}
                icon="xmark"
                size="sm"
                variant="danger-soft"
                disabled={isBusy}
                onPress={onReject}
              />
            ) : null}
            {middle ? (
              <PillButton
                label={middle.label}
                icon="pencil"
                size="sm"
                variant="secondary"
                disabled={isBusy}
                onPress={middle.onPress}
              />
            ) : null}
            {onApprove ? (
              <PillButton
                label={approveLabel}
                icon="check"
                size="sm"
                variant="primary"
                disabled={isBusy}
                onPress={onApprove}
              />
            ) : null}
          </Card.Footer>
        </>
      ) : null}
    </Card>
  );
}

/** Esqueleto nativo de HeroUI Native SkeletonGroup (shimmer coordinado + reduce motion automático). */
export function PortalSkeleton({ topPadding = 84 }: { topPadding?: number }): JSX.Element {
  return (
    <ScrollShadow size={36} className="flex-1">
      <ScrollView
        showsVerticalScrollIndicator={false}
        contentContainerStyle={{
          paddingHorizontal: 14,
          paddingTop: topPadding + 8,
          paddingBottom: 110,
          gap: 16,
        }}
      >
        <SkeletonGroup isLoading isSkeletonOnly variant="shimmer" className="gap-4">
          <View className="gap-2">
            <SkeletonGroup.Item className="h-3 w-28 rounded-full" />
            <SkeletonGroup.Item className="h-7 w-52 rounded-xl" />
            <SkeletonGroup.Item className="h-4 w-64 rounded-full" />
          </View>

          <Card variant="secondary" className="gap-3 rounded-[26px] border border-border p-3.5">
            <SkeletonGroup.Item className="h-4 w-32 rounded-full" />
            <View className="flex-row flex-wrap gap-2">
              {[1, 2, 3, 4].map((k) => (
                <View key={k} className="min-w-[46%] flex-1 gap-2 rounded-[18px] bg-surface p-3">
                  <SkeletonGroup.Item className="h-3 w-16 rounded-full" />
                  <SkeletonGroup.Item className="h-6 w-12 rounded-lg" />
                  <SkeletonGroup.Item className="h-2.5 w-24 rounded-full" />
                </View>
              ))}
            </View>
          </Card>

          <Card variant="secondary" className="gap-3 rounded-[26px] border border-border p-3.5">
            <SkeletonGroup.Item className="h-4 w-40 rounded-full" />
            {[1, 2, 3].map((k) => (
              <View key={k} className="flex-row items-center gap-3 rounded-2xl bg-surface p-3">
                <SkeletonGroup.Item className="h-10 w-10 rounded-2xl" />
                <View className="flex-1 gap-1.5">
                  <SkeletonGroup.Item className="h-3.5 w-3/4 rounded-full" />
                  <SkeletonGroup.Item className="h-2.5 w-1/2 rounded-full" />
                </View>
              </View>
            ))}
          </Card>
        </SkeletonGroup>
      </ScrollView>
    </ScrollShadow>
  );
}
