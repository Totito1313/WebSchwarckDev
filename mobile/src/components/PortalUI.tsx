import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { ComponentProps, JSX, ReactNode } from "react";
import { useEffect, useState } from "react";
import {
  Animated,
  KeyboardAvoidingView,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  Text,
  TextInput,
  View,
} from "react-native";
import type { TextInputProps } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import Svg, { Circle, G, Rect, Text as SvgText } from "react-native-svg";

import { contrastText } from "@/lib/format";
import type { SemanticTone } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalClient } from "@/lib/types";

export type IoniconName = ComponentProps<typeof Ionicons>["name"];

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

/** Cabecera de pantalla idéntica a PageHeader de /cliente-nuevo/. */
export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
}: {
  eyebrow?: string;
  title: string;
  description?: string;
  actions?: ReactNode;
}): JSX.Element {
  return (
    <View className="flex-row items-start justify-between gap-3">
      <View className="min-w-0 flex-1">
        {eyebrow ? (
          <Text className="mb-1 text-[11px] font-semibold uppercase tracking-[0.8px] text-muted">
            {eyebrow}
          </Text>
        ) : null}
        <Text className="text-[26px] font-bold leading-[30px] tracking-tight text-foreground">
          {title}
        </Text>
        {description ? (
          <Text className="mt-1 text-[13px] leading-[19px] text-muted">{description}</Text>
        ) : null}
      </View>
      {actions ? <View className="flex-row items-center gap-1.5 pt-1">{actions}</View> : null}
    </View>
  );
}

/** Tarjeta enmarcada estilo HeroUI Pro / Schwarck (/cliente-nuevo/ y /admin/negocio/). */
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

export interface KpiItem {
  label: string;
  value: string | number;
  sub?: string;
  delta?: number | null;
  tone?: "default" | "accent" | "success" | "warning" | "danger";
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
        const content = (
          <View className="rounded-[18px] bg-surface-secondary p-3">
            <View className="flex-row items-center justify-between gap-1">
              <Text className="text-[11px] font-medium text-muted" numberOfLines={1}>
                {item.label}
              </Text>
              {typeof item.delta === "number" ? (
                <Text
                  className={`text-[10.5px] font-semibold ${
                    item.delta >= 0 ? "text-success" : "text-danger"
                  }`}
                >
                  {item.delta >= 0 ? "+" : ""}
                  {Math.round(item.delta * 100)}%
                </Text>
              ) : null}
            </View>
            <Text className={`mt-1 text-[22px] font-bold tracking-tight ${valueColor}`}>
              {item.value}
            </Text>
            {item.sub ? (
              <Text className="mt-0.5 text-[11px] text-muted" numberOfLines={1}>
                {item.sub}
              </Text>
            ) : null}
          </View>
        );

        return item.onPress ? (
          <Pressable
            key={item.label}
            onPress={item.onPress}
            className="min-w-[47%] flex-1 active:opacity-80"
          >
            {content}
          </Pressable>
        ) : (
          <View key={item.label} className="min-w-[47%] flex-1">
            {content}
          </View>
        );
      })}
    </View>
  );
}

/** Selector de píldoras horizontal idéntico a Segment en /cliente-nuevo/. */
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
  const inner = (
    <View className="flex-row items-center gap-1 rounded-full border border-border bg-surface-secondary p-1">
      {items.map((it) => {
        const active = it.id === value;
        return (
          <Pressable
            key={it.id}
            onPress={() => onChange(it.id)}
            className={`${scrollable ? "px-3.5" : "flex-1 px-2.5"} items-center justify-center rounded-full py-2 ${
              active ? "bg-segment" : ""
            }`}
            style={
              active
                ? {
                    shadowColor: "#000",
                    shadowOpacity: 0.14,
                    shadowRadius: 4,
                    shadowOffset: { width: 0, height: 1 },
                    elevation: 2,
                  }
                : undefined
            }
          >
            <Text
              numberOfLines={1}
              className={`text-[12px] font-semibold ${active ? "text-foreground" : "text-muted"}`}
            >
              {it.label}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );

  if (scrollable) {
    return (
      <ScrollView horizontal showsHorizontalScrollIndicator={false}>
        {inner}
      </ScrollView>
    );
  }
  return inner;
}

/** Píldora de categoría/filtro idéntica a TagGroup en /cliente-nuevo/ (ej. «Todas · 4»). */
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
    <Pressable
      onPress={onPress}
      style={
        active
          ? {
              backgroundColor: hexWithAlpha(accent, 0.16),
              borderColor: hexWithAlpha(accent, 0.35),
            }
          : undefined
      }
      className={`rounded-full border px-3 py-1.5 active:opacity-80 ${
        active ? "" : "border-border bg-surface"
      }`}
    >
      <Text
        className={`text-[12px] font-semibold ${active ? "text-accent" : "text-foreground"}`}
      >
        {label}
      </Text>
    </Pressable>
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
        borderRadius: Math.round(size * 0.44),
        backgroundColor: hexWithAlpha(color, 0.16),
      }}
      className="shrink-0 items-center justify-center"
    >
      <Ionicons name={icon} size={Math.round(size * 0.46)} color={color} />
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

/** Etiqueta de estado suave con punto de color idéntica a Tone en /cliente-nuevo/. */
export function Tone({
  label,
  tone = "default",
}: {
  label: string;
  tone?: SemanticTone;
}): JSX.Element {
  const hex = TONE_HEX[tone] || TONE_HEX.default;
  return (
    <View
      style={{ backgroundColor: hexWithAlpha(hex, 0.16) }}
      className="flex-row items-center gap-1.5 self-start rounded-full px-2.5 py-1"
    >
      <View style={{ backgroundColor: hex }} className="h-1.5 w-1.5 rounded-full" />
      <Text style={{ color: hex }} className="text-[11px] font-semibold leading-[14px]">
        {label}
      </Text>
    </View>
  );
}

/** Logo redondo de cliente idéntico a PortalLogo en /cliente-nuevo/. */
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
  return (
    <View
      style={{
        width: size,
        height: size,
        borderRadius: size / 2,
        backgroundColor: bg,
      }}
      className="shrink-0 items-center justify-center"
    >
      <Text style={{ color: fg, fontSize: Math.round(size * 0.42) }} className="font-bold">
        {letter}
      </Text>
    </View>
  );
}

/** Botón píldora HeroUI Schwarck (100% consistente, nunca aspecto nativo plano). */
export function PillButton({
  label,
  icon,
  variant = "primary",
  size = "md",
  disabled = false,
  onPress,
  className = "",
}: {
  label?: string;
  icon?: IoniconName;
  variant?: "primary" | "secondary" | "ghost" | "danger" | "danger-soft";
  size?: "sm" | "md" | "lg";
  disabled?: boolean;
  onPress: () => void;
  className?: string;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const accentFg = useThemeColor("accent-foreground");
  const danger = useThemeColor("danger");

  const pad =
    size === "sm"
      ? "px-3 py-1.5"
      : size === "lg"
        ? "px-5 py-3.5"
        : "px-4 py-2.5";
  const textSize = size === "sm" ? "text-[12px]" : size === "lg" ? "text-[14.5px]" : "text-[13px]";

  const bgClass =
    variant === "primary"
      ? "bg-accent"
      : variant === "secondary"
        ? "bg-surface-secondary border border-border"
        : variant === "danger"
          ? "bg-danger"
          : variant === "danger-soft"
            ? "bg-danger/15"
            : "bg-transparent";

  const txtClass =
    variant === "primary"
      ? "text-accent-foreground"
      : variant === "danger"
        ? "text-white"
        : variant === "danger-soft"
          ? "text-danger"
          : "text-foreground";

  const iconColor =
    variant === "primary"
      ? accentFg
      : variant === "danger"
        ? "#ffffff"
        : variant === "danger-soft"
          ? danger
          : fg;

  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      className={`flex-row items-center justify-center gap-1.5 rounded-full ${pad} ${bgClass} ${
        disabled ? "opacity-45" : "active:opacity-80"
      } ${className}`}
    >
      {icon ? <Ionicons name={icon} size={size === "sm" ? 14 : 16} color={iconColor} /> : null}
      {label ? <Text className={`font-semibold ${textSize} ${txtClass}`}>{label}</Text> : null}
    </Pressable>
  );
}

/** Campo de texto estilo HeroUI Schwarck (rounded-2xl, fondo field-background). */
export function FieldBox({
  label,
  multiline = false,
  ...props
}: TextInputProps & { label?: string; multiline?: boolean }): JSX.Element {
  const placeholder = useThemeColor("muted");
  const fg = useThemeColor("foreground");
  return (
    <View className="gap-1.5">
      {label ? <Text className="text-[12px] font-semibold text-foreground">{label}</Text> : null}
      <TextInput
        {...props}
        multiline={multiline}
        placeholderTextColor={placeholder}
        style={[
          { color: fg, textAlignVertical: multiline ? "top" : "center" },
          multiline ? { minHeight: 92 } : undefined,
          props.style,
        ]}
        className="rounded-2xl border border-border bg-field px-3.5 py-2.5 text-[14px]"
      />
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
        <Circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          stroke={track}
          strokeWidth={stroke}
          fill="none"
        />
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

/** Gráfico de barras SVG para Marketing › Rendimiento (últimos 6 meses). */
export function MiniBarChart({
  data,
  color = "#0097b2",
  secondaryColor,
}: {
  data: { label: string; value: number; secondary?: number }[];
  color?: string;
  secondaryColor?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const maxVal = Math.max(
    1,
    ...data.map((d) => Math.max(d.value || 0, d.secondary || 0)),
  );
  const w = 310;
  const h = 136;
  const chartH = 104;
  const colW = w / Math.max(1, data.length);

  return (
    <View className="items-center pt-1">
      <Svg width="100%" height={h} viewBox={`0 0 ${w} ${h}`}>
        {data.map((d, i) => {
          const cx = i * colW + colW / 2;
          const h1 = Math.max(4, (d.value / maxVal) * chartH);
          const hasSecond = secondaryColor && typeof d.secondary === "number";
          const h2 = hasSecond ? Math.max(4, ((d.secondary || 0) / maxVal) * chartH) : 0;
          const barW = hasSecond ? Math.min(14, colW * 0.3) : Math.min(24, colW * 0.5);

          return (
            <G key={d.label}>
              <Rect
                x={hasSecond ? cx - barW - 2 : cx - barW / 2}
                y={chartH - h1 + 6}
                width={barW}
                height={h1}
                rx={5}
                fill={color}
              />
              {hasSecond ? (
                <Rect
                  x={cx + 2}
                  y={chartH - h2 + 6}
                  width={barW}
                  height={h2}
                  rx={5}
                  fill={secondaryColor}
                />
              ) : null}
              <SvgText
                x={cx}
                y={h - 6}
                fontSize={10}
                fill={muted}
                textAnchor="middle"
              >
                {d.label}
              </SvgText>
            </G>
          );
        })}
      </Svg>
    </View>
  );
}

/** Hoja inferior animada 100% fiable (reemplaza TrueSheet nativo). */
export function Hoja({
  open,
  onClose,
  eyebrow,
  title,
  subtitle,
  children,
  footer,
}: {
  open: boolean;
  onClose: () => void;
  eyebrow?: string;
  title?: string;
  subtitle?: string;
  children: ReactNode;
  footer?: ReactNode;
}): JSX.Element | null {
  const insets = useSafeAreaInsets();
  const fg = useThemeColor("foreground");
  const [slide] = useState(() => new Animated.Value(40));
  const [fade] = useState(() => new Animated.Value(0));

  useEffect(() => {
    if (open) {
      slide.setValue(40);
      fade.setValue(0);
      Animated.parallel([
        Animated.timing(fade, { toValue: 1, duration: 180, useNativeDriver: true }),
        Animated.spring(slide, { toValue: 0, damping: 24, stiffness: 280, useNativeDriver: true }),
      ]).start();
    }
  }, [open, fade, slide]);

  if (!open) return null;

  return (
    <Modal
      visible={open}
      transparent
      statusBarTranslucent
      animationType="none"
      onRequestClose={onClose}
    >
      <KeyboardAvoidingView
        behavior={Platform.OS === "ios" ? "padding" : "height"}
        className="flex-1 justify-end"
      >
        <Animated.View
          style={{ opacity: fade }}
          className="absolute inset-0 bg-black/65"
        >
          <Pressable className="flex-1" onPress={onClose} />
        </Animated.View>

        <Animated.View
          style={{
            transform: [{ translateY: slide }],
            maxHeight: "92%",
            paddingBottom: footer ? 0 : Math.max(16, insets.bottom + 8),
          }}
          className="overflow-hidden rounded-t-[28px] border-t border-border bg-surface"
        >
          <View className="items-center pb-1 pt-2.5">
            <View className="h-1 w-10 rounded-full bg-default" />
          </View>

          {title || eyebrow ? (
            <View className="flex-row items-start justify-between gap-3 border-b border-border px-4 pb-3 pt-1">
              <View className="min-w-0 flex-1">
                {eyebrow ? (
                  <Text className="text-[10.5px] font-semibold uppercase tracking-[0.8px] text-accent">
                    {eyebrow}
                  </Text>
                ) : null}
                {title ? (
                  <Text
                    className="text-[18px] font-bold tracking-tight text-foreground"
                    numberOfLines={2}
                  >
                    {title}
                  </Text>
                ) : null}
                {subtitle ? (
                  <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                    {subtitle}
                  </Text>
                ) : null}
              </View>
              <Pressable
                onPress={onClose}
                accessibilityLabel="Cerrar"
                className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary active:opacity-75"
              >
                <Ionicons name="close" size={18} color={fg} />
              </Pressable>
            </View>
          ) : null}

          <ScrollView
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
            contentContainerStyle={{ padding: 16, gap: 14 }}
          >
            {children}
          </ScrollView>

          {footer ? (
            <View
              style={{ paddingBottom: Math.max(14, insets.bottom + 8) }}
              className="flex-row items-center justify-end gap-2 border-t border-border bg-surface px-4 pt-3"
            >
              {footer}
            </View>
          ) : null}
        </Animated.View>
      </KeyboardAvoidingView>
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
        <Ionicons name={icon} size={22} color={muted} />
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
          <Ionicons name="finger-print-outline" size={34} color={accent} />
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
        <PillButton label="Cambiar cuenta" variant="ghost" size="sm" onPress={() => void signOut()} />
      </Widget>
    </View>
  );
}
