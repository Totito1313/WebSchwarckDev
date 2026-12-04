import { Popover, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useCallback, useMemo, useState } from "react";
import { Pressable, Text, View } from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import Animated, { FadeIn, runOnJS } from "react-native-reanimated";

import { useHojaBackGuard, useHojaPortalHost } from "@/components/HojaPresence";
import { PortalIcon } from "@/components/PortalIcon";
import {
  HorizontalScrollShadow,
  ScalePressable,
  TagPill,
  hexWithAlpha,
} from "@/components/PortalUI";
import {
  addDaysIso,
  formatFullDay,
  formatMonthFull,
  formatShortDate,
  mondayOfIso,
  shiftMonthYm,
  todayIso,
} from "@/lib/format";
import { hapticTap } from "@/lib/portal-store";

const WEEK_LETTERS = ["L", "M", "X", "J", "V", "S", "D"];
const MONTHS_SHORT = [
  "ene",
  "feb",
  "mar",
  "abr",
  "may",
  "jun",
  "jul",
  "ago",
  "sep",
  "oct",
  "nov",
  "dic",
];
const POPOVER_WIDTH = 316;

function isIso(v: string | null | undefined): v is string {
  return Boolean(v && /^\d{4}-\d{2}-\d{2}/.test(v));
}

function daysBetween(a: string, b: string): number {
  const ms =
    new Date(`${b.slice(0, 10)}T12:00:00`).getTime() -
    new Date(`${a.slice(0, 10)}T12:00:00`).getTime();
  return Math.round(ms / 86400000);
}

/** Fin de mes de un "YYYY-MM". */
function monthEnd(ym: string): string {
  return addDaysIso(`${shiftMonthYm(ym, 1)}-01`, -1);
}

// ── Calendario mensual ──

/**
 * Mes estilo HeroUI Calendar: título a la izquierda, flechas a la derecha,
 * desliza a los lados para cambiar de mes y toca el título para saltar de mes
 * o de año. Sirve para una fecha (`value`) o para un rango (`range`).
 */
export function CalendarMonth({
  viewYm,
  onViewYmChange,
  value,
  range,
  onPickDay,
  marks,
  dots,
  minIso,
}: {
  viewYm: string;
  onViewYmChange: (ym: string) => void;
  value?: string;
  range?: { start: string; end: string };
  onPickDay: (iso: string) => void;
  /** Días con algo agendado: se marcan con un punto. */
  marks?: ReadonlySet<string>;
  /** Puntos de color por día (hasta tres), en lugar del punto único. */
  dots?: ReadonlyMap<string, string[]>;
  minIso?: string;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const today = todayIso();
  const [pickMonth, setPickMonth] = useState(false);
  const [yearView, setYearView] = useState(Number(viewYm.slice(0, 4)));

  const start = mondayOfIso(`${viewYm}-01`);
  const cells = Array.from({ length: 42 }, (_, i) => addDaysIso(start, i));
  const lastRowNeeded = cells.slice(35).some((d) => d.slice(0, 7) === viewYm);
  const days = lastRowNeeded ? cells : cells.slice(0, 35);

  const go = useCallback(
    (delta: number) => {
      void hapticTap();
      onViewYmChange(shiftMonthYm(viewYm, delta));
    },
    [onViewYmChange, viewYm],
  );

  const swipe = useMemo(
    () =>
      Gesture.Pan()
        .activeOffsetX([-16, 16])
        .failOffsetY([-14, 14])
        .onEnd((e) => {
          if (e.translationX < -36) runOnJS(go)(1);
          else if (e.translationX > 36) runOnJS(go)(-1);
        }),
    [go],
  );

  const rs = range && isIso(range.start) ? range.start : "";
  const re = range && isIso(range.end) ? range.end : "";

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between">
        <ScalePressable
          onPress={() => {
            void hapticTap();
            setYearView(Number(viewYm.slice(0, 4)));
            setPickMonth((v) => !v);
          }}
          scaleTo={0.97}
          className="flex-row items-center gap-1 rounded-full px-1.5 py-1"
          accessibilityLabel="Elegir mes y año"
        >
          <Text className="text-[14.5px] font-bold text-foreground">{formatMonthFull(viewYm)}</Text>
          <PortalIcon name={pickMonth ? "chevron-up" : "chevron-down"} size={12} color={muted} />
        </ScalePressable>
        <View className="flex-row items-center gap-1">
          <ScalePressable
            onPress={() => (pickMonth ? setYearView((y) => y - 1) : go(-1))}
            scaleTo={0.9}
            className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
            accessibilityLabel={pickMonth ? "Año anterior" : "Mes anterior"}
          >
            <PortalIcon name="chevron-left" size={14} color={fg} />
          </ScalePressable>
          <ScalePressable
            onPress={() => (pickMonth ? setYearView((y) => y + 1) : go(1))}
            scaleTo={0.9}
            className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
            accessibilityLabel={pickMonth ? "Año siguiente" : "Mes siguiente"}
          >
            <PortalIcon name="chevron-right" size={14} color={fg} />
          </ScalePressable>
        </View>
      </View>

      {pickMonth ? (
        <Animated.View key={`y-${yearView}`} entering={FadeIn.duration(140)} className="gap-2 pt-1">
          <Text className="px-1.5 text-[12px] font-semibold text-muted">{yearView}</Text>
          <View className="flex-row flex-wrap">
            {MONTHS_SHORT.map((m, i) => {
              const ym = `${yearView}-${String(i + 1).padStart(2, "0")}`;
              const active = ym === viewYm;
              const current = ym === today.slice(0, 7);
              return (
                <View key={m} style={{ width: "33.333%" }} className="p-1">
                  <ScalePressable
                    onPress={() => {
                      void hapticTap();
                      onViewYmChange(ym);
                      setPickMonth(false);
                    }}
                    scaleTo={0.95}
                    style={active ? { backgroundColor: accent } : undefined}
                    className={`h-10 items-center justify-center rounded-2xl ${active ? "" : "bg-surface-secondary"}`}
                  >
                    <Text
                      style={active ? { color: accentFg } : current ? { color: accent } : undefined}
                      className={`text-[13px] font-semibold capitalize ${active || current ? "" : "text-foreground"}`}
                    >
                      {m}
                    </Text>
                  </ScalePressable>
                </View>
              );
            })}
          </View>
        </Animated.View>
      ) : (
        <GestureDetector gesture={swipe}>
          <Animated.View key={viewYm} entering={FadeIn.duration(140)} className="gap-1">
            <View className="flex-row">
              {WEEK_LETTERS.map((l) => (
                <Text
                  key={l}
                  className="flex-1 py-1 text-center text-[10.5px] font-bold uppercase text-muted"
                >
                  {l}
                </Text>
              ))}
            </View>
            <View className="flex-row flex-wrap">
              {days.map((d, idx) => {
                const inMonth = d.slice(0, 7) === viewYm;
                const disabled = Boolean(minIso && d < minIso);
                const isStart = Boolean(rs) && d === rs;
                const isEnd = Boolean(re) && d === re;
                const inRange = Boolean(rs && re) && d > rs && d < re;
                const selected = value === d || isStart || isEnd;
                const isToday = d === today;
                const col = idx % 7;
                // Banda continua del rango (redondeada en sus extremos y al cortar la fila).
                const band = Boolean(rs && re && rs !== re) && (inRange || isStart || isEnd);
                const bandLeft = band && !isStart && col !== 0;
                const bandRight = band && !isEnd && col !== 6;
                return (
                  <View
                    key={d}
                    style={{ width: "14.2857%" }}
                    className="h-10 items-center justify-center"
                  >
                    {band ? (
                      <View
                        pointerEvents="none"
                        style={{
                          position: "absolute",
                          top: 3,
                          bottom: 3,
                          left: bandLeft ? 0 : "50%",
                          right: bandRight ? 0 : "50%",
                          backgroundColor: hexWithAlpha(accent, 0.16),
                        }}
                      />
                    ) : null}
                    <Pressable
                      disabled={disabled}
                      onPress={() => {
                        void hapticTap();
                        onPickDay(d);
                      }}
                      accessibilityRole="button"
                      style={({ pressed }) => ({
                        backgroundColor: selected ? accent : undefined,
                        opacity: pressed && !disabled ? 0.65 : 1,
                      })}
                      className="h-[34px] w-[34px] items-center justify-center rounded-full"
                      accessibilityLabel={formatFullDay(d)}
                    >
                      <Text
                        style={
                          selected ? { color: accentFg } : isToday ? { color: accent } : undefined
                        }
                        className={`text-[13px] ${selected || isToday ? "font-bold" : "font-medium"} ${
                          selected || isToday ? "" : inMonth ? "text-foreground" : "text-muted"
                        } ${disabled || !inMonth ? "opacity-40" : ""}`}
                      >
                        {Number(d.slice(8, 10))}
                      </Text>
                      {dots?.get(d)?.length ? (
                        <View className="absolute bottom-[2px] flex-row gap-[2px]">
                          {(dots.get(d) || []).slice(0, 3).map((c, i) => (
                            <View
                              key={`${c}-${i}`}
                              style={{ backgroundColor: selected ? accentFg : c }}
                              className="h-[4px] w-[4px] rounded-full"
                            />
                          ))}
                        </View>
                      ) : marks?.has(d) || (isToday && !selected) ? (
                        <View
                          style={{ backgroundColor: selected ? accentFg : accent }}
                          className="absolute bottom-[3px] h-[3.5px] w-[3.5px] rounded-full"
                        />
                      ) : null}
                    </Pressable>
                  </View>
                );
              })}
            </View>
          </Animated.View>
        </GestureDetector>
      )}
    </View>
  );
}

// ── Botón disparador compartido ──

function FieldTrigger({
  open,
  icon,
  text,
  placeholder,
}: {
  open: boolean;
  icon: "calendar" | "clock";
  text: string;
  placeholder: string;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  return (
    <View
      style={
        open
          ? { backgroundColor: hexWithAlpha(accent, 0.14), borderColor: hexWithAlpha(accent, 0.5) }
          : undefined
      }
      className={`flex-row items-center gap-1.5 rounded-full border px-3 py-1.5 ${open ? "" : "border-border bg-field"}`}
    >
      <PortalIcon name={icon} size={13} color={accent} />
      <Text
        numberOfLines={1}
        className={`text-[12.5px] font-semibold ${text ? "text-foreground" : "text-muted"}`}
      >
        {text || placeholder}
      </Text>
      <PortalIcon
        name={open ? "chevron-up" : "chevron-down"}
        size={12}
        color={open ? accent : muted}
      />
    </View>
  );
}

function PopoverFooterButton({
  label,
  onPress,
  primary = false,
}: {
  label: string;
  onPress: () => void;
  primary?: boolean;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  return (
    <ScalePressable
      onPress={() => {
        void hapticTap();
        onPress();
      }}
      scaleTo={0.95}
      style={primary ? { backgroundColor: accent } : undefined}
      className={`h-9 items-center justify-center rounded-full px-4 ${primary ? "" : "bg-surface-secondary"}`}
    >
      <Text
        style={primary ? { color: accentFg } : undefined}
        className={`text-[12.5px] font-semibold ${primary ? "" : "text-foreground"}`}
      >
        {label}
      </Text>
    </ScalePressable>
  );
}

// ── Fecha única ──

/**
 * Campo de fecha: atajos rápidos en línea y el calendario en un Popover
 * (se abre y cierra con su animación, sin empujar el contenido de la hoja).
 */
export function DateField({
  label,
  value,
  onChange,
  presets,
  allowEmpty = false,
  marks,
  minIso,
}: {
  label: string;
  value: string;
  onChange: (iso: string) => void;
  presets?: { label: string; iso: string }[];
  allowEmpty?: boolean;
  marks?: ReadonlySet<string>;
  minIso?: string;
  /** @deprecated el calendario ya no se despliega dentro de la hoja. */
  defaultOpen?: boolean;
}): JSX.Element {
  const host = useHojaPortalHost();
  const today = todayIso();
  const [open, setOpen] = useState(false);
  const [viewYm, setViewYm] = useState((isIso(value) ? value : today).slice(0, 7));

  const quick = presets ?? [
    { label: "Hoy", iso: today },
    { label: "Mañana", iso: addDaysIso(today, 1) },
    { label: "+3 días", iso: addDaysIso(today, 3) },
    { label: "1 sem", iso: addDaysIso(today, 7) },
  ];

  const pick = (iso: string) => {
    onChange(iso);
    if (isIso(iso)) setViewYm(iso.slice(0, 7));
  };

  const changeOpen = (next: boolean) => {
    if (next) {
      void hapticTap();
      setViewYm((isIso(value) ? value : today).slice(0, 7));
    }
    setOpen(next);
  };
  useHojaBackGuard(open, () => changeOpen(false));

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="shrink text-[12px] font-semibold text-foreground">{label}</Text>
        <Popover isOpen={open} onOpenChange={changeOpen}>
          <Popover.Trigger
            accessibilityLabel={`${label}: ${value ? formatFullDay(value) : "sin fecha"}`}
          >
            <FieldTrigger
              open={open}
              icon="calendar"
              text={isIso(value) ? formatFullDay(value) : ""}
              placeholder="Sin fecha"
            />
          </Popover.Trigger>
          <Popover.Portal hostName={host}>
            <Popover.Overlay />
            <Popover.Content
              presentation="popover"
              placement="bottom"
              align="end"
              width={POPOVER_WIDTH}
              className="gap-3 border border-border px-3 py-3"
            >
              <CalendarMonth
                viewYm={viewYm}
                onViewYmChange={setViewYm}
                value={value}
                marks={marks}
                minIso={minIso}
                onPickDay={(d) => {
                  pick(d);
                  setOpen(false);
                }}
              />
              <View className="flex-row items-center justify-between gap-2 border-t border-border pt-2.5">
                <PopoverFooterButton
                  label="Hoy"
                  onPress={() => {
                    pick(today);
                    setOpen(false);
                  }}
                />
                <View className="flex-row gap-2">
                  {allowEmpty && value ? (
                    <PopoverFooterButton
                      label="Quitar fecha"
                      onPress={() => {
                        pick("");
                        setOpen(false);
                      }}
                    />
                  ) : null}
                  <PopoverFooterButton label="Listo" primary onPress={() => setOpen(false)} />
                </View>
              </View>
            </Popover.Content>
          </Popover.Portal>
        </Popover>
      </View>

      {quick.length || allowEmpty ? (
        <HorizontalScrollShadow surface="surface" size={24}>
          <View className="flex-row gap-1.5">
            {quick.map((p) => (
              <TagPill
                key={`${p.label}-${p.iso}`}
                label={p.label}
                active={value === p.iso}
                onPress={() => pick(p.iso)}
              />
            ))}
            {allowEmpty ? (
              <TagPill label="Sin fecha" active={!value} onPress={() => pick("")} />
            ) : null}
          </View>
        </HorizontalScrollShadow>
      ) : null}
    </View>
  );
}

// ── Rango de fechas ──

export type DateRange = { start: string; end: string };

/** Atajos de rango habituales (semana, mes, próximos días). */
export function rangePresets(): { label: string; range: DateRange }[] {
  const t = todayIso();
  const mon = mondayOfIso(t);
  const ym = t.slice(0, 7);
  return [
    { label: "Esta semana", range: { start: mon, end: addDaysIso(mon, 6) } },
    { label: "Próx. 7 días", range: { start: t, end: addDaysIso(t, 6) } },
    { label: "Este mes", range: { start: `${ym}-01`, end: monthEnd(ym) } },
    { label: "Próx. 30 días", range: { start: t, end: addDaysIso(t, 29) } },
  ];
}

/** Texto corto de un rango: «3 dic → 10 dic · 8 días». */
export function rangeText(r: DateRange): string {
  if (!isIso(r.start)) return "";
  if (!isIso(r.end) || r.end === r.start) return formatShortDate(r.start);
  const n = daysBetween(r.start, r.end) + 1;
  return `${formatShortDate(r.start)} → ${formatShortDate(r.end)} · ${n} días`;
}

/**
 * Selector de rango en Popover: primer toque = inicio, segundo = fin (si va
 * antes, se intercambian). Al completar el rango se cierra solo.
 */
export function DateRangeField({
  label,
  value,
  onChange,
  presets,
  allowEmpty = false,
  marks,
}: {
  label: string;
  value: DateRange;
  onChange: (next: DateRange) => void;
  presets?: { label: string; range: DateRange }[];
  allowEmpty?: boolean;
  marks?: ReadonlySet<string>;
}): JSX.Element {
  const host = useHojaPortalHost();
  const today = todayIso();
  const muted = useThemeColor("muted");
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<DateRange>(value);
  const [viewYm, setViewYm] = useState((isIso(value.start) ? value.start : today).slice(0, 7));
  const quick = presets ?? rangePresets();
  const shown = open ? draft : value;

  const onPickDay = (d: string) => {
    const s = draft.start;
    if (!isIso(s) || isIso(draft.end)) {
      setDraft({ start: d, end: "" });
      return;
    }
    const next = d < s ? { start: d, end: s } : { start: s, end: d };
    setDraft(next);
    onChange(next);
    setTimeout(() => setOpen(false), 160);
  };

  const changeOpen = (next: boolean) => {
    if (next) {
      void hapticTap();
      setDraft(value);
      setViewYm((isIso(value.start) ? value.start : today).slice(0, 7));
    } else if (isIso(draft.start) && !isIso(draft.end)) {
      // Si solo se eligió el inicio, el rango es de un día.
      onChange({ start: draft.start, end: draft.start });
    }
    setOpen(next);
  };
  useHojaBackGuard(open, () => changeOpen(false));

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="shrink text-[12px] font-semibold text-foreground">{label}</Text>
        <Popover isOpen={open} onOpenChange={changeOpen}>
          <Popover.Trigger accessibilityLabel={`${label}: ${rangeText(value) || "sin rango"}`}>
            <FieldTrigger
              open={open}
              icon="calendar"
              text={rangeText(value)}
              placeholder="Elegir fechas"
            />
          </Popover.Trigger>
          <Popover.Portal hostName={host}>
            <Popover.Overlay />
            <Popover.Content
              presentation="popover"
              placement="bottom"
              align="end"
              width={POPOVER_WIDTH}
              className="gap-3 border border-border px-3 py-3"
            >
              <View className="flex-row gap-2">
                {(["start", "end"] as const).map((k) => {
                  const v = shown[k];
                  const active =
                    k === "start"
                      ? !isIso(draft.start) || isIso(draft.end)
                      : isIso(draft.start) && !isIso(draft.end);
                  return (
                    <View
                      key={k}
                      className={`flex-1 rounded-2xl border px-3 py-2 ${active ? "border-accent" : "border-border"}`}
                    >
                      <Text className="text-[10px] font-bold uppercase tracking-[0.6px] text-muted">
                        {k === "start" ? "Desde" : "Hasta"}
                      </Text>
                      <Text
                        numberOfLines={1}
                        className={`text-[13px] font-semibold ${isIso(v) ? "text-foreground" : "text-muted"}`}
                      >
                        {isIso(v) ? formatShortDate(v) : "—"}
                      </Text>
                    </View>
                  );
                })}
              </View>
              <CalendarMonth
                viewYm={viewYm}
                onViewYmChange={setViewYm}
                range={draft}
                marks={marks}
                onPickDay={onPickDay}
              />
              <View className="flex-row items-center justify-between gap-2 border-t border-border pt-2.5">
                <Text style={{ color: muted }} className="shrink text-[11.5px]">
                  {isIso(draft.start) && !isIso(draft.end)
                    ? "Toca el día final"
                    : "Toca el día inicial"}
                </Text>
                <View className="flex-row gap-2">
                  {allowEmpty && isIso(value.start) ? (
                    <PopoverFooterButton
                      label="Limpiar"
                      onPress={() => {
                        setDraft({ start: "", end: "" });
                        onChange({ start: "", end: "" });
                        setOpen(false);
                      }}
                    />
                  ) : null}
                  <PopoverFooterButton label="Listo" primary onPress={() => setOpen(false)} />
                </View>
              </View>
            </Popover.Content>
          </Popover.Portal>
        </Popover>
      </View>

      {quick.length ? (
        <HorizontalScrollShadow surface="surface" size={24}>
          <View className="flex-row gap-1.5">
            {quick.map((p) => (
              <TagPill
                key={p.label}
                label={p.label}
                active={value.start === p.range.start && value.end === p.range.end}
                onPress={() => onChange(p.range)}
              />
            ))}
          </View>
        </HorizontalScrollShadow>
      ) : null}
    </View>
  );
}
