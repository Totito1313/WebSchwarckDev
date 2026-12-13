import { useThemeColor } from "heroui-native";
import type { ComponentRef, JSX, ReactNode } from "react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Pressable, Text, View } from "react-native";
import { Gesture, GestureDetector, ScrollView } from "react-native-gesture-handler";
import Animated, {
  FadeIn,
  runOnJS,
  useAnimatedStyle,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import type { SharedValue } from "react-native-reanimated";

import { PortalIcon } from "@/components/PortalIcon";
import { ScalePressable, TIMING_FAST, TIMING_SMOOTH, hexWithAlpha } from "@/components/PortalUI";
import {
  WEEK_LETTERS,
  WEEK_SHORT,
  addDays,
  addMinutes,
  barsFor,
  busyDays,
  dayKey,
  heading,
  hhmm,
  layoutDay,
  minutesOfDay,
  monthWeeks,
  pageDays,
  sameDay,
  shiftDate,
  startOfDay,
  timedOn,
} from "@/lib/agenda";
import type { AgendaEvent, AgendaView } from "@/lib/agenda";
import { useTicker } from "@/lib/negocio-store";
import { hapticTap } from "@/lib/portal-store";

/**
 * Agenda (réplica de la de HeroUI Pro): un calendario mensual que se pliega a
 * la semana sobre un cuerpo que se desliza por días, semanas o meses. Rejilla
 * horaria con sección de todo el día y la hora actual; mes con barras que
 * cruzan días; eventos que se mueven (mantener y arrastrar) y se estiran (asa
 * inferior) en pasos de 15 minutos. Nunca toca los datos: avisa con
 * onEventMove / onEventResize y quien la usa guarda.
 */
export interface AgendaProps {
  events: AgendaEvent[];
  view: AgendaView;
  onViewChange: (view: AgendaView) => void;
  date: Date;
  onDateChange: (date: Date) => void;
  startHour?: number;
  endHour?: number;
  hourHeight?: number;
  onEventPress?: (event: AgendaEvent) => void;
  onEventMove?: (event: AgendaEvent, start: Date, end: Date) => void;
  onEventResize?: (event: AgendaEvent, start: Date, end: Date) => void;
  /** Algo bajo la barra del título (filtros). */
  accessory?: ReactNode;
  /** Espacio libre abajo (la barra de la app). */
  bottomInset?: number;
}

const GUTTER = 44;
const CAL_ROW = 42;
const VIEW_LABEL: Record<AgendaView, string> = { day: "Día", week: "Semana", month: "Mes" };

// ── Paginación horizontal compartida ──

/**
 * Tres páginas (anterior, actual, siguiente) colocadas en x = (índice + k)·ancho.
 * Al soltar más allá de un cuarto se desliza a la vecina y el índice avanza:
 * no se reinicia la posición, así que no hay salto al cambiar el contenido.
 */
function usePager(width: number, enabled: boolean, onShift: (dir: number) => void) {
  const [index, setIndex] = useState(0);
  const tx = useSharedValue(0);
  const base = useSharedValue(0);

  useEffect(() => {
    tx.set(-index * width);
    base.set(-index * width);
  }, [index, width, tx, base]);

  const commit = useCallback(
    (dir: number) => {
      setIndex((i) => i + dir);
      onShift(dir);
    },
    [onShift],
  );
  const gesture = useMemo(
    () =>
      Gesture.Pan()
        .enabled(enabled && width > 0)
        .activeOffsetX([-16, 16])
        .failOffsetY([-12, 12])
        .onUpdate((e) => {
          tx.set(base.value + Math.max(-width, Math.min(width, e.translationX)));
        })
        .onEnd((e) => {
          const dx = e.translationX;
          const dir =
            dx < -width * 0.22 || e.velocityX < -650
              ? 1
              : dx > width * 0.22 || e.velocityX > 650
                ? -1
                : 0;
          const target = base.value - dir * width;
          tx.set(
            withTiming(target, TIMING_SMOOTH, (finished) => {
              if (finished && dir !== 0) runOnJS(commit)(dir);
            }),
          );
          if (dir !== 0) runOnJS(hapticTap)();
        }),
    [enabled, width, tx, base, commit],
  );
  const style = useAnimatedStyle(() => ({ transform: [{ translateX: tx.value }] }));
  return { index, gesture, style };
}

// ── Tarjeta de evento: tocar, mantener y arrastrar, estirar ──

function EventCard({
  event,
  top,
  height,
  left,
  width,
  hourHeight,
  colWidth,
  canChangeDay,
  dragging,
  onPress,
  onMove,
  onResize,
  onDragState,
}: {
  event: AgendaEvent;
  top: number;
  height: number;
  left: number;
  width: number;
  hourHeight: number;
  colWidth: number;
  canChangeDay: boolean;
  dragging: SharedValue<number>;
  onPress?: (e: AgendaEvent) => void;
  onMove?: (e: AgendaEvent, start: Date, end: Date) => void;
  onResize?: (e: AgendaEvent, start: Date, end: Date) => void;
  onDragState: (on: boolean) => void;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const dx = useSharedValue(0);
  const dy = useSharedValue(0);
  const dh = useSharedValue(0);
  const lifted = useSharedValue(0);
  const lastSnap = useSharedValue(0);
  const [preview, setPreview] = useState<{ min: number; day: number; resize: number } | null>(null);
  const editable = !event.readOnly && Boolean(onMove);
  const pxPerMin = hourHeight / 60;

  // Cuando llega la hora nueva (o no cambió), la tarjeta vuelve a su sitio sin salto.
  const startMs = event.start.getTime();
  const endMs = event.end.getTime();
  useEffect(() => {
    dx.set(0);
    dy.set(0);
    dh.set(0);
    lifted.set(withTiming(0, TIMING_FAST));
  }, [startMs, endMs, dx, dy, dh, lifted]);

  const begin = useCallback(() => {
    void hapticTap();
    onDragState(true);
  }, [onDragState]);
  const finish = useCallback(() => {
    onDragState(false);
    setPreview(null);
  }, [onDragState]);
  const showPreview = useCallback(
    (min: number, day: number, resizeDelta: number) =>
      setPreview({ min, day, resize: resizeDelta }),
    [],
  );
  const commitMove = useCallback(
    (day: number, min: number) => {
      if (!day && !min) {
        dx.set(withTiming(0, TIMING_FAST));
        dy.set(withTiming(0, TIMING_FAST));
        lifted.set(withTiming(0, TIMING_FAST));
        return;
      }
      onMove?.(
        event,
        addMinutes(addDays(event.start, day), min),
        addMinutes(addDays(event.end, day), min),
      );
      // Si no llega el cambio (error), vuelve sola.
      setTimeout(() => {
        dx.set(withTiming(0, TIMING_FAST));
        dy.set(withTiming(0, TIMING_FAST));
        lifted.set(withTiming(0, TIMING_FAST));
      }, 2500);
    },
    [dx, dy, lifted, event, onMove],
  );
  const commitResize = useCallback(
    (min: number) => {
      const end = addMinutes(event.end, min);
      if (!min || end.getTime() - event.start.getTime() < 15 * 60_000) {
        dh.set(withTiming(0, TIMING_FAST));
        return;
      }
      onResize?.(event, event.start, end);
      setTimeout(() => dh.set(withTiming(0, TIMING_FAST)), 2500);
    },
    [dh, event, onResize],
  );

  const press = useCallback(() => onPress?.(event), [event, onPress]);

  const canResize = !event.readOnly && !event.noResize && Boolean(onResize);
  const gesture = useMemo(() => {
    const move = Gesture.Pan()
      .enabled(editable)
      .activateAfterLongPress(260)
      .onStart(() => {
        dragging.set(1);
        lifted.set(withTiming(1, TIMING_FAST));
        lastSnap.set(0);
        runOnJS(begin)();
      })
      .onUpdate((e) => {
        const min = Math.round(e.translationY / pxPerMin / 15) * 15;
        const day = canChangeDay ? Math.round(e.translationX / colWidth) : 0;
        dy.set(min * pxPerMin);
        dx.set(day * colWidth);
        const key = min * 10 + day;
        if (key !== lastSnap.value) {
          lastSnap.set(key);
          runOnJS(showPreview)(min, day, 0);
          runOnJS(hapticTap)();
        }
      })
      .onEnd((e) => {
        const min = Math.round(e.translationY / pxPerMin / 15) * 15;
        const day = canChangeDay ? Math.round(e.translationX / colWidth) : 0;
        runOnJS(commitMove)(day, min);
      })
      .onFinalize(() => {
        dragging.set(0);
        runOnJS(finish)();
      });

    const tap = Gesture.Tap()
      .maxDuration(320)
      .onEnd(() => {
        runOnJS(press)();
      });
    return Gesture.Exclusive(move, tap);
  }, [
    editable,
    pxPerMin,
    canChangeDay,
    colWidth,
    dragging,
    lifted,
    lastSnap,
    dy,
    dx,
    begin,
    showPreview,
    commitMove,
    finish,
    press,
  ]);

  const resize = useMemo(
    () =>
      Gesture.Pan()
        .enabled(canResize)
        .activeOffsetY([-3, 3])
        .onStart(() => {
          dragging.set(1);
          lifted.set(withTiming(1, TIMING_FAST));
          lastSnap.set(0);
          runOnJS(begin)();
        })
        .onUpdate((e) => {
          const min = Math.round(e.translationY / pxPerMin / 15) * 15;
          const minH = 15 * pxPerMin - height;
          dh.set(Math.max(minH, min * pxPerMin));
          if (min !== lastSnap.value) {
            lastSnap.set(min);
            runOnJS(showPreview)(0, 0, min);
            runOnJS(hapticTap)();
          }
        })
        .onEnd((e) => {
          runOnJS(commitResize)(Math.round(e.translationY / pxPerMin / 15) * 15);
        })
        .onFinalize(() => {
          dragging.set(0);
          runOnJS(finish)();
        }),
    [canResize, pxPerMin, height, dragging, lifted, lastSnap, dh, begin, showPreview, commitResize, finish],
  );

  const cardStyle = useAnimatedStyle(() => ({
    height: Math.max(18, height + dh.value),
    transform: [
      { translateX: dx.value },
      { translateY: dy.value },
      { scale: 1 + lifted.value * 0.02 },
    ],
    zIndex: lifted.value > 0 ? 50 : 1,
    shadowOpacity: lifted.value * 0.3,
    elevation: lifted.value * 8,
  }));

  const time = preview
    ? preview.resize
      ? `${hhmm(event.start)} – ${hhmm(addMinutes(event.end, preview.resize))}`
      : `${preview.day ? `${WEEK_SHORT[(addDays(event.start, preview.day).getDay() + 6) % 7]} · ` : ""}${hhmm(addMinutes(event.start, preview.min))} – ${hhmm(addMinutes(event.end, preview.min))}`
    : `${hhmm(event.start)} – ${hhmm(event.end)}`;
  const compact = height < 36;
  // En la semana las columnas son estrechas: letra menor, la hora solo si cabe
  // (si no, el asa de estirar la tapaba) y tantas líneas de título como quepan.
  const narrow = width < 64;
  const resizable = !event.readOnly && !event.noResize && Boolean(onResize) && height >= 24;
  const showTime = Boolean(preview) || (!compact && (!narrow || height >= 58));
  const titleLines = compact
    ? 1
    : Math.max(
        1,
        Math.floor(
          (height - 6 - (showTime ? 14 : 0) - (resizable ? 6 : 0)) / (narrow ? 12 : 14)
        )
      );

  return (
    <GestureDetector gesture={gesture}>
      <Animated.View
        accessible
        accessibilityRole="button"
        accessibilityLabel={`${event.title}, ${time}`}
        accessibilityHint={editable ? "Mantén pulsado y arrastra para cambiar la hora" : undefined}
        style={[
          cardStyle,
          {
            position: "absolute",
            top,
            left,
            width,
            borderRadius: 8,
            overflow: "hidden",
            backgroundColor: hexWithAlpha(event.color, preview ? 0.32 : 0.2),
            borderWidth: event.status === "unconfirmed" ? 1 : 0,
            borderStyle: "dashed",
            borderColor: event.color,
            shadowColor: "#000",
            shadowRadius: 10,
            shadowOffset: { width: 0, height: 4 },
          },
        ]}
      >
        <View
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: 3,
            backgroundColor: event.color,
          }}
        />
        <View
          className={compact ? "flex-row items-center gap-1 pl-2 pr-1" : "gap-0.5 pl-2 pr-1 pt-1"}
        >
          <Text
            numberOfLines={titleLines}
            style={{ color: fg }}
            className={`font-semibold ${
              compact
                ? "flex-1 text-[10.5px]"
                : narrow
                  ? "text-[10px] leading-[12px]"
                  : "text-[11.5px] leading-[14px]"
            }`}
          >
            {event.title}
          </Text>
          {showTime ? (
            <Text
              numberOfLines={1}
              style={{ color: preview ? event.color : muted }}
              className={`text-[10px] ${preview ? "font-bold" : ""}`}
            >
              {time}
            </Text>
          ) : null}
        </View>
        {resizable ? (
          <GestureDetector gesture={resize}>
            <View
              accessibilityLabel="Estirar para cambiar cuánto dura"
              style={{ position: "absolute", left: 0, right: 0, bottom: 0, height: 12 }}
              className="items-center justify-end pb-[3px]"
            >
              <View
                style={{ backgroundColor: hexWithAlpha(event.color, 0.8) }}
                className="h-[3px] w-5 rounded-full"
              />
            </View>
          </GestureDetector>
        ) : null}
      </Animated.View>
    </GestureDetector>
  );
}

// ── Página de días (rejilla) ──

function DayColumns({
  days,
  events,
  width,
  startHour,
  hourHeight,
  dragging,
  onEventPress,
  onEventMove,
  onEventResize,
  onDragState,
}: {
  days: Date[];
  events: AgendaEvent[];
  width: number;
  startHour: number;
  hourHeight: number;
  dragging: SharedValue<number>;
  onEventPress?: (e: AgendaEvent) => void;
  onEventMove?: (e: AgendaEvent, start: Date, end: Date) => void;
  onEventResize?: (e: AgendaEvent, start: Date, end: Date) => void;
  onDragState: (on: boolean) => void;
}): JSX.Element {
  const border = useThemeColor("border");
  const accent = useThemeColor("accent");
  const colW = width / days.length;
  const pxPerMin = hourHeight / 60;
  const today = new Date();
  return (
    <View style={{ width, height: "100%" }}>
      {days.map((d, i) => (
        <View
          key={dayKey(d)}
          pointerEvents="none"
          style={{
            position: "absolute",
            left: i * colW,
            top: 0,
            bottom: 0,
            width: colW,
            borderLeftWidth: i ? 0.5 : 0,
            borderColor: border,
            backgroundColor:
              sameDay(d, today) && days.length > 1 ? hexWithAlpha(accent, 0.05) : undefined,
          }}
        />
      ))}
      {days.map((d, i) =>
        layoutDay(events, d).map((p) => {
          const top = Math.max(0, (p.startMin - startHour * 60) * pxPerMin) + 1;
          const bottom = Math.max(top + 18, (p.endMin - startHour * 60) * pxPerMin - 1);
          const w = colW / p.cols;
          return (
            <EventCard
              key={`${p.event.id}-${dayKey(d)}`}
              event={p.event}
              top={top}
              height={bottom - top}
              left={i * colW + p.col * w + 1.5}
              width={w - 3}
              hourHeight={hourHeight}
              colWidth={colW}
              canChangeDay={days.length > 1}
              dragging={dragging}
              onPress={onEventPress}
              onMove={onEventMove}
              onResize={onEventResize}
              onDragState={onDragState}
            />
          );
        })
      )}
    </View>
  );
}

// ── Cabeceras de la página: días de la semana y todo el día ──

function PageHeader({
  days,
  events,
  width,
  selected,
  onPickDay,
  onEventPress,
}: {
  days: Date[];
  events: AgendaEvent[];
  width: number;
  selected: Date;
  onPickDay: (d: Date) => void;
  onEventPress?: (e: AgendaEvent) => void;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const colW = width / days.length;
  const today = new Date();
  const bars = barsFor(events, days, true);
  const lanes = Math.min(
    3,
    bars.reduce((m, b) => Math.max(m, b.lane + 1), 0)
  );
  const hidden = bars.filter((b) => b.lane >= 3).length;
  return (
    <View style={{ width }}>
      {days.length > 1 ? (
        <View className="flex-row">
          {days.map((d) => {
            const isToday = sameDay(d, today);
            const isSel = sameDay(d, selected);
            return (
              <ScalePressable
                key={dayKey(d)}
                onPress={() => onPickDay(d)}
                scaleTo={0.94}
                accessibilityLabel={`${WEEK_SHORT[(d.getDay() + 6) % 7]} ${d.getDate()}: ver el día`}
                className="items-center gap-0.5 py-1"
              >
                <View style={{ width: colW }} className="items-center">
                  <Text
                    style={{ color: isToday ? accent : muted }}
                    className="text-[10.5px] font-semibold uppercase"
                  >
                    {WEEK_LETTERS[(d.getDay() + 6) % 7]}
                  </Text>
                  <View
                    style={{
                      backgroundColor: isToday ? accent : isSel ? hexWithAlpha(fg, 0.1) : undefined,
                    }}
                    className="mt-0.5 h-7 w-7 items-center justify-center rounded-full"
                  >
                    <Text
                      style={{ color: isToday ? accentFg : fg }}
                      className="text-[13px] font-bold"
                    >
                      {d.getDate()}
                    </Text>
                  </View>
                </View>
              </ScalePressable>
            );
          })}
        </View>
      ) : null}
      {lanes ? (
        <View style={{ height: lanes * 21 + 4 }} className="mt-1">
          {bars
            .filter((b) => b.lane < 3)
            .map((b) => (
              <BarButton
                key={`${b.event.id}-${b.from}`}
                event={b.event}
                label={`${b.event.title}, todo el día`}
                top={b.lane * 21}
                left={b.from * colW + 1.5}
                width={b.span * colW - 3}
                height={19}
                radius={6}
                alpha={0.22}
                onPress={onEventPress}
                textClass="px-1.5 text-[10.5px] font-semibold"
              />
            ))}
          {hidden ? (
            <Text className="absolute -bottom-0.5 right-1 text-[9.5px] font-semibold text-muted">
              +{hidden} más
            </Text>
          ) : null}
        </View>
      ) : null}
    </View>
  );
}

/**
 * Barra de un evento de todo el día (o de varios). La posición va en una vista
 * propia: ScalePressable aplica `style` a su vista interior, y su Pressable
 * quedaría en el flujo (en una fila, detrás del séptimo día; en columna, sin alto).
 */
function BarButton({
  event,
  label,
  top,
  left,
  width,
  height,
  radius,
  alpha,
  onPress,
  textClass,
}: {
  event: AgendaEvent;
  label: string;
  top: number;
  left: number;
  width: number;
  height: number;
  radius: number;
  alpha: number;
  onPress?: (e: AgendaEvent) => void;
  textClass: string;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  return (
    <View style={{ position: "absolute", top, left, width, height }}>
      <ScalePressable
        onPress={() => onPress?.(event)}
        scaleTo={0.98}
        accessibilityLabel={label}
        className="flex-1"
        style={{
          height,
          borderRadius: radius,
          backgroundColor: hexWithAlpha(event.color, alpha),
          justifyContent: "center",
        }}
      >
        <Text numberOfLines={1} style={{ color: fg }} className={textClass}>
          {event.title}
        </Text>
      </ScalePressable>
    </View>
  );
}

// ── Vista de mes ──

function MonthPage({
  anchor,
  selected,
  events,
  width,
  height,
  onPickDay,
  onEventPress,
}: {
  anchor: Date;
  selected: Date;
  events: AgendaEvent[];
  width: number;
  height: number;
  onPickDay: (d: Date) => void;
  onEventPress?: (e: AgendaEvent) => void;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const fg = useThemeColor("foreground");
  const border = useThemeColor("border");
  const weeks = monthWeeks(anchor, true);
  const colW = width / 7;
  const rowH = Math.max(64, (height - 22) / 6);
  const today = new Date();
  const maxRows = Math.max(1, Math.floor((rowH - 24) / 16));
  return (
    <View style={{ width }}>
      <View className="flex-row pb-1">
        {WEEK_LETTERS.map((l) => (
          <Text
            key={l}
            style={{ width: colW }}
            className="text-center text-[10.5px] font-bold uppercase text-muted"
          >
            {l}
          </Text>
        ))}
      </View>
      {weeks.map((week) => {
        const bars = barsFor(events, week, false);
        const laneCount = Math.min(
          maxRows,
          bars.reduce((m, b) => Math.max(m, b.lane + 1), 0)
        );
        return (
          <View
            key={dayKey(week[0])}
            style={{ height: rowH, borderTopWidth: 0.5, borderColor: border }}
            className="flex-row"
          >
            {week.map((d) => {
              const inMonth = d.getMonth() === anchor.getMonth();
              const isToday = sameDay(d, today);
              const isSel = sameDay(d, selected);
              const chips = timedOn(events, d).filter(
                (e) => e.end.getTime() - e.start.getTime() < 86_400_000
              );
              const room = Math.max(0, maxRows - laneCount);
              return (
                <Pressable
                  key={dayKey(d)}
                  onPress={() => onPickDay(d)}
                  accessibilityRole="button"
                  accessibilityLabel={`${d.getDate()}: ${chips.length} con hora`}
                  style={({ pressed }) => ({
                    width: colW,
                    height: rowH,
                    backgroundColor: isSel ? hexWithAlpha(accent, 0.08) : undefined,
                    opacity: pressed ? 0.65 : 1,
                  })}
                  className="items-center pt-1"
                >
                  <View
                    style={{ backgroundColor: isToday ? accent : undefined }}
                    className="h-[19px] min-w-[19px] items-center justify-center rounded-full px-1"
                  >
                    <Text
                      style={{ color: isToday ? accentFg : fg, opacity: inMonth ? 1 : 0.35 }}
                      className="text-[11.5px] font-bold"
                    >
                      {d.getDate()}
                    </Text>
                  </View>
                  <View
                    style={{ marginTop: laneCount * 16 + 2, width: colW - 4 }}
                    className="gap-[2px]"
                  >
                    {chips.slice(0, room).map((e) => (
                      <View key={e.id} className="flex-row items-center gap-[3px]">
                        <View
                          style={{ backgroundColor: e.color }}
                          className="h-[5px] w-[5px] rounded-full"
                        />
                        <Text
                          numberOfLines={1}
                          style={{ color: fg, opacity: inMonth ? 1 : 0.4 }}
                          className="flex-1 text-[9px] font-medium"
                        >
                          {e.title}
                        </Text>
                      </View>
                    ))}
                    {chips.length > room ? (
                      <Text className="text-[8.5px] font-semibold text-muted">
                        +{chips.length - room}
                      </Text>
                    ) : null}
                  </View>
                </Pressable>
              );
            })}
            {/* Barras de varios días (o de todo el día) por encima de las celdas */}
            {bars
              .filter((b) => b.lane < laneCount)
              .map((b) => (
                <BarButton
                  key={`${b.event.id}-${dayKey(week[0])}`}
                  event={b.event}
                  label={b.event.title}
                  top={24 + b.lane * 16}
                  left={b.from * colW + 2}
                  width={b.span * colW - 4}
                  height={14}
                  radius={4}
                  alpha={0.28}
                  onPress={onEventPress}
                  textClass="px-1 text-[9px] font-semibold"
                />
              ))}
          </View>
        );
      })}
    </View>
  );
}

// ── Calendario mensual plegable ──

/** Alto de la fila de iniciales de los días (L M X J V S D). */
const LETTERS_H = 22;

/**
 * El mes plegable. Plegado enseña la semana del día elegido; con `hideCollapsed`
 * (vista de semana, cuya rejilla ya enseña esos días) plegado no se ve y solo
 * aparece al desplegarlo.
 */
function MonthCalendar({
  date,
  onPick,
  busy,
  progress,
  onShift,
  hideCollapsed = false,
}: {
  date: Date;
  onPick: (d: Date) => void;
  busy: Map<string, string[]>;
  progress: SharedValue<number>;
  onShift: (dir: number, expanded: boolean) => void;
  hideCollapsed?: boolean;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const accentFg = useThemeColor("accent-foreground");
  const fg = useThemeColor("foreground");
  const bg = useThemeColor("background");
  const weeks = monthWeeks(date);
  const selRow = Math.max(
    0,
    weeks.findIndex((w) => w.some((d) => sameDay(d, date)))
  );
  const today = new Date();

  const clipStyle = useAnimatedStyle(() => ({
    height: CAL_ROW + progress.value * (weeks.length - 1) * CAL_ROW,
  }));
  const gridStyle = useAnimatedStyle(() => ({
    transform: [{ translateY: -selRow * CAL_ROW * (1 - progress.value) }],
  }));
  // Siempre valores explícitos: Reanimated conserva el último estilo aplicado, y al
  // pasar de semana (oculto) a día tiene que volver a su alto.
  const rows = weeks.length;
  const wrapStyle = useAnimatedStyle(
    () =>
      hideCollapsed
        ? { height: progress.value * (LETTERS_H + rows * CAL_ROW), opacity: progress.value }
        : { height: LETTERS_H + CAL_ROW + progress.value * (rows - 1) * CAL_ROW, opacity: 1 },
    [hideCollapsed, rows],
  );

  const swipe = useMemo(
    () =>
      Gesture.Pan()
        .activeOffsetX([-18, 18])
        .failOffsetY([-12, 12])
        .onEnd((e) => {
          const dir =
            e.translationX < -40 || e.velocityX < -600
              ? 1
              : e.translationX > 40 || e.velocityX > 600
                ? -1
                : 0;
          if (dir) runOnJS(onShift)(dir, progress.value > 0.5);
        }),
    [progress, onShift],
  );

  return (
    <Animated.View style={[wrapStyle, { overflow: "hidden" }]} className="px-2">
      <View style={{ height: LETTERS_H }} className="flex-row items-center">
        {WEEK_LETTERS.map((l) => (
          <Text
            key={l}
            className="flex-1 text-center text-[10.5px] font-bold uppercase text-muted"
          >
            {l}
          </Text>
        ))}
      </View>
      <GestureDetector gesture={swipe}>
        <Animated.View style={[clipStyle, { overflow: "hidden" }]}>
          <Animated.View
            key={`${date.getFullYear()}-${date.getMonth()}`}
            entering={FadeIn.duration(160)}
            style={gridStyle}
          >
            {weeks.map((week) => (
              <View key={dayKey(week[0])} style={{ height: CAL_ROW }} className="flex-row">
                {week.map((d) => {
                  const isSel = sameDay(d, date);
                  const isToday = sameDay(d, today);
                  const inMonth = d.getMonth() === date.getMonth();
                  const dots = busy.get(dayKey(d)) || [];
                  return (
                    <Pressable
                      key={dayKey(d)}
                      onPress={() => onPick(d)}
                      accessibilityRole="button"
                      accessibilityLabel={`${d.getDate()}${dots.length ? ", con eventos" : ""}`}
                      style={({ pressed }) => (pressed ? { opacity: 0.6 } : undefined)}
                      className="flex-1 items-center justify-center"
                    >
                      <View
                        style={{
                          backgroundColor: isSel ? (isToday ? accent : fg) : undefined,
                          borderColor: !isSel && isToday ? accent : "transparent",
                        }}
                        className="h-[32px] w-[32px] items-center justify-center rounded-full border"
                      >
                        <Text
                          style={{
                            color: isSel ? (isToday ? accentFg : bg) : isToday ? accent : fg,
                            opacity: inMonth ? 1 : 0.35,
                          }}
                          className="text-[13.5px] font-semibold"
                        >
                          {d.getDate()}
                        </Text>
                        <View className="absolute bottom-[3px] flex-row gap-[2px]">
                          {dots.map((c) => (
                            <View
                              key={c}
                              style={{ backgroundColor: isSel ? "#ffffff" : c }}
                              className="h-[4px] w-[4px] rounded-full"
                            />
                          ))}
                        </View>
                      </View>
                    </Pressable>
                  );
                })}
              </View>
            ))}
          </Animated.View>
        </Animated.View>
      </GestureDetector>
    </Animated.View>
  );
}

// ── Selector de vista flotante ──

function ViewSelector({
  view,
  onChange,
}: {
  view: AgendaView;
  onChange: (v: AgendaView) => void;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  const bg = useThemeColor("background");
  const muted = useThemeColor("muted");
  const views: AgendaView[] = ["day", "week", "month"];
  const idx = views.indexOf(view);
  const x = useSharedValue(idx);
  useEffect(() => {
    x.set(withTiming(idx, TIMING_SMOOTH));
  }, [idx, x]);
  const ITEM = 74;
  const indicator = useAnimatedStyle(() => ({ transform: [{ translateX: x.value * ITEM }] }));
  return (
    <View
      style={{
        shadowColor: "#000",
        shadowOpacity: 0.22,
        shadowRadius: 14,
        shadowOffset: { width: 0, height: 6 },
        elevation: 10,
      }}
      className="flex-row rounded-full border border-border bg-surface p-1"
      accessibilityRole="tablist"
    >
      <Animated.View
        style={[
          indicator,
          {
            position: "absolute",
            top: 4,
            left: 4,
            width: ITEM,
            bottom: 4,
            borderRadius: 999,
            backgroundColor: fg,
          },
        ]}
      />
      {views.map((v, i) => (
        <ScalePressable
          key={v}
          onPress={() => {
            void hapticTap();
            onChange(v);
          }}
          scaleTo={0.95}
          accessibilityLabel={`Vista ${VIEW_LABEL[v]}`}
          style={{ width: ITEM }}
          className="h-9 items-center justify-center"
        >
          <Text style={{ color: i === idx ? bg : muted }} className="text-[13px] font-semibold">
            {VIEW_LABEL[v]}
          </Text>
        </ScalePressable>
      ))}
    </View>
  );
}

// ── La agenda ──

export function Agenda({
  events,
  view,
  onViewChange,
  date,
  onDateChange,
  startHour = 6,
  endHour = 24,
  hourHeight = 58,
  onEventPress,
  onEventMove,
  onEventResize,
  accessory,
  bottomInset = 0,
}: AgendaProps): JSX.Element {
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const border = useThemeColor("border");
  const danger = useThemeColor("danger");
  const [bodyW, setBodyW] = useState(0);
  const [bodyH, setBodyH] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const [dragOn, setDragOn] = useState(false);
  const dragging = useSharedValue(0);
  const progress = useSharedValue(0);
  const scrollRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const now = useTicker(true, 30_000);
  const busy = busyDays(events);
  const gridW = Math.max(0, bodyW - GUTTER);
  const totalH = (endHour - startHour) * hourHeight;

  const setDate = (d: Date) => onDateChange(startOfDay(d));
  const collapse = () => {
    progress.set(withTiming(0, TIMING_SMOOTH));
    setExpanded(false);
  };
  const toggle = () => {
    void hapticTap();
    const next = !expanded;
    progress.set(withTiming(next ? 1 : 0, TIMING_SMOOTH));
    setExpanded(next);
  };

  const timePager = usePager(gridW, !dragOn && view !== "month", (dir) =>
    onDateChange(shiftDate(view, date, dir))
  );
  const monthPager = usePager(bodyW, view === "month", (dir) =>
    onDateChange(shiftDate("month", date, dir))
  );

  // Al abrir, la rejilla baja hasta un poco antes de ahora. El mes la desmonta:
  // al volver de él se vuelve a bajar.
  const scrolledFor = useRef("");
  useLayoutEffect(() => {
    if (view === "month") {
      scrolledFor.current = "";
      return;
    }
    if (!scrollRef.current || scrolledFor.current === view) return;
    const minutes = Math.max(0, minutesOfDay(new Date()) - startHour * 60 - 60);
    scrollRef.current.scrollTo({ y: (minutes / 60) * hourHeight, animated: false });
    scrolledFor.current = view;
  }, [view, startHour, hourHeight]);

  const drag = useMemo(
    () =>
      Gesture.Pan()
        .activeOffsetY([-6, 6])
        .onUpdate((e) => {
          const from = expanded ? 1 : 0;
          const range = 4 * CAL_ROW;
          progress.set(Math.max(0, Math.min(1, from + e.translationY / range)));
        })
        .onEnd((e) => {
          const target = e.velocityY > 500 ? 1 : e.velocityY < -500 ? 0 : progress.value > 0.5 ? 1 : 0;
          progress.set(withTiming(target, TIMING_SMOOTH));
          runOnJS(setExpanded)(target === 1);
        }),
    [expanded, progress],
  );

  const pagesFor = (pager: { index: number }) =>
    [-1, 0, 1].map((k) => ({ k, left: pager.index + k }));
  const centerDays = pageDays(view, date);
  const todayInPage = view !== "month" && centerDays.some((d) => sameDay(d, new Date(now)));
  const nowMin = minutesOfDay(new Date(now));
  const nowY = (nowMin - startHour * 60) * (hourHeight / 60);

  return (
    <View className="flex-1">
      {/* Título, hoy y flechas */}
      <View className="flex-row items-center gap-1 px-4 pb-1.5">
        <ScalePressable
          onPress={view === "month" ? undefined : toggle}
          scaleTo={0.97}
          accessibilityLabel={
            view === "month"
              ? heading(view, date)
              : `${heading(view, date)}: ${expanded ? "plegar" : "desplegar"} el calendario`
          }
          className="min-w-0 flex-1 flex-row items-center gap-1"
        >
          <Text
            numberOfLines={1}
            className="shrink text-[18px] font-bold tracking-tight text-foreground"
          >
            {heading(view, date)}
          </Text>
          {view !== "month" ? (
            <PortalIcon name={expanded ? "chevron-up" : "chevron-down"} size={13} color={muted} />
          ) : null}
        </ScalePressable>
        <ScalePressable
          onPress={() => {
            void hapticTap();
            setDate(shiftDate(view, date, -1));
            collapse();
          }}
          scaleTo={0.9}
          accessibilityLabel="Anterior"
          className="h-9 w-9 items-center justify-center rounded-full"
        >
          <PortalIcon name="chevron-left" size={16} color={fg} />
        </ScalePressable>
        <ScalePressable
          onPress={() => {
            void hapticTap();
            setDate(new Date());
            collapse();
          }}
          scaleTo={0.95}
          accessibilityLabel="Ir a hoy"
          className="h-8 items-center justify-center rounded-full border border-border px-3"
        >
          <Text className="text-[12.5px] font-semibold text-foreground">Hoy</Text>
        </ScalePressable>
        <ScalePressable
          onPress={() => {
            void hapticTap();
            setDate(shiftDate(view, date, 1));
            collapse();
          }}
          scaleTo={0.9}
          accessibilityLabel="Siguiente"
          className="h-9 w-9 items-center justify-center rounded-full"
        >
          <PortalIcon name="chevron-right" size={16} color={fg} />
        </ScalePressable>
      </View>

      {accessory}

      {view !== "month" ? (
        <>
          <MonthCalendar
            date={date}
            busy={busy}
            progress={progress}
            hideCollapsed={view === "week"}
            onPick={(d) => {
              void hapticTap();
              setDate(d);
            }}
            onShift={(dir, isExpanded) => {
              void hapticTap();
              setDate(isExpanded ? shiftDate("month", date, dir) : shiftDate("week", date, dir));
            }}
          />
          {/* Asa: arrastrar para desplegar o plegar el mes */}
          <GestureDetector gesture={drag}>
            <View collapsable={false}>
              <ScalePressable
                onPress={toggle}
                scaleTo={1}
                accessibilityLabel={expanded ? "Plegar el mes" : "Desplegar el mes"}
                className="items-center py-1.5"
              >
                <View className="h-[5px] w-10 rounded-full bg-default" />
              </ScalePressable>
            </View>
          </GestureDetector>
        </>
      ) : null}

      {/* Cuerpo */}
      <View
        className="flex-1"
        style={{ borderTopWidth: 0.5, borderColor: border }}
        onLayout={(e) => {
          setBodyW(e.nativeEvent.layout.width);
          setBodyH(e.nativeEvent.layout.height);
        }}
      >
        {view === "month" ? (
          <GestureDetector gesture={monthPager.gesture}>
            <View style={{ flex: 1, overflow: "hidden" }}>
              <Animated.View
                style={[
                  monthPager.style,
                  { flexDirection: "row", position: "absolute", top: 4, left: 0 },
                ]}
              >
                {pagesFor(monthPager).map(({ k, left }) => {
                  const anchor = shiftDate("month", date, k);
                  return (
                    <View
                      key={`m-${anchor.getFullYear()}-${anchor.getMonth()}`}
                      style={{ position: "absolute", left: left * bodyW, width: bodyW }}
                    >
                      <MonthPage
                        anchor={anchor}
                        selected={date}
                        events={events}
                        width={bodyW}
                        height={bodyH - bottomInset - 56}
                        onPickDay={(d) => {
                          void hapticTap();
                          setDate(d);
                          onViewChange("day");
                        }}
                        onEventPress={onEventPress}
                      />
                    </View>
                  );
                })}
              </Animated.View>
            </View>
          </GestureDetector>
        ) : (
          <GestureDetector gesture={timePager.gesture}>
            <View style={{ flex: 1 }}>
              {/* Días y todo el día (se deslizan con la rejilla) */}
              <View style={{ flexDirection: "row" }}>
                <View style={{ width: GUTTER }} />
                <View style={{ flex: 1, overflow: "hidden" }}>
                  <Animated.View style={[timePager.style, { flexDirection: "row" }]}>
                    {pagesFor(timePager).map(({ k, left }) => {
                      const days = pageDays(view, shiftDate(view, date, k));
                      return (
                        <View
                          key={`h-${dayKey(days[0])}`}
                          style={{
                            position: k === 0 ? "relative" : "absolute",
                            left: left * gridW,
                            width: gridW,
                          }}
                        >
                          <PageHeader
                            days={days}
                            events={events}
                            width={gridW}
                            selected={date}
                            onPickDay={(d) => {
                              void hapticTap();
                              setDate(d);
                              onViewChange("day");
                            }}
                            onEventPress={onEventPress}
                          />
                        </View>
                      );
                    })}
                  </Animated.View>
                </View>
              </View>

              <ScrollView
                ref={scrollRef}
                scrollEnabled={!dragOn}
                showsVerticalScrollIndicator={false}
                contentContainerStyle={{ paddingBottom: bottomInset + 64 }}
              >
                <View style={{ height: totalH + 16, flexDirection: "row", marginTop: 8 }}>
                  {/* Horas */}
                  <View style={{ width: GUTTER }}>
                    {Array.from({ length: endHour - startHour + 1 }, (_, h) => (
                      <Text
                        key={h}
                        style={{ position: "absolute", top: h * hourHeight - 7, right: 6 }}
                        className="text-[10px] font-medium text-muted"
                      >
                        {h + startHour === 24 ? "" : `${String(h + startHour).padStart(2, "0")}:00`}
                      </Text>
                    ))}
                    {todayInPage && nowY >= 0 && nowY <= totalH ? (
                      <View
                        style={{
                          position: "absolute",
                          top: nowY - 8,
                          right: 2,
                          backgroundColor: danger,
                        }}
                        className="rounded-full px-1"
                      >
                        <Text className="text-[9.5px] font-bold text-white">
                          {hhmm(new Date(now))}
                        </Text>
                      </View>
                    ) : null}
                  </View>
                  <View style={{ flex: 1, overflow: "hidden" }}>
                    {/* Líneas de las horas y medias horas */}
                    {Array.from({ length: endHour - startHour + 1 }, (_, h) => (
                      <View
                        key={h}
                        pointerEvents="none"
                        style={{
                          position: "absolute",
                          left: 0,
                          right: 0,
                          top: h * hourHeight,
                          height: 0.5,
                          backgroundColor: border,
                        }}
                      />
                    ))}
                    {Array.from({ length: endHour - startHour }, (_, h) => (
                      <View
                        key={`m${h}`}
                        pointerEvents="none"
                        style={{
                          position: "absolute",
                          left: 0,
                          right: 0,
                          top: h * hourHeight + hourHeight / 2,
                          height: 0.5,
                          backgroundColor: hexWithAlpha(muted, 0.12),
                        }}
                      />
                    ))}
                    <Animated.View
                      style={[
                        timePager.style,
                        { position: "absolute", top: 0, bottom: 0, left: 0, width: gridW },
                      ]}
                    >
                      {pagesFor(timePager).map(({ k, left }) => {
                        const days = pageDays(view, shiftDate(view, date, k));
                        return (
                          <View
                            key={`g-${dayKey(days[0])}`}
                            style={{
                              position: "absolute",
                              top: 0,
                              bottom: 0,
                              left: left * gridW,
                              width: gridW,
                            }}
                          >
                            <DayColumns
                              days={days}
                              events={events}
                              width={gridW}
                              startHour={startHour}
                              hourHeight={hourHeight}
                              dragging={dragging}
                              onEventPress={onEventPress}
                              onEventMove={onEventMove}
                              onEventResize={onEventResize}
                              onDragState={setDragOn}
                            />
                          </View>
                        );
                      })}
                    </Animated.View>
                    {/* La hora de ahora: línea y muesca en la columna de hoy */}
                    {todayInPage && nowY >= 0 && nowY <= totalH ? (
                      <View
                        pointerEvents="none"
                        style={{ position: "absolute", left: 0, right: 0, top: nowY }}
                      >
                        <View style={{ height: 1, backgroundColor: hexWithAlpha(danger, 0.35) }} />
                        {(() => {
                          const i = centerDays.findIndex((d) => sameDay(d, new Date(now)));
                          const colW = gridW / centerDays.length;
                          return (
                            <View
                              style={{ position: "absolute", left: i * colW, width: colW, top: -1 }}
                            >
                              <View style={{ height: 2, backgroundColor: danger }} />
                              <View
                                style={{
                                  position: "absolute",
                                  left: -4,
                                  top: -3,
                                  width: 8,
                                  height: 8,
                                  borderRadius: 4,
                                  backgroundColor: danger,
                                }}
                              />
                            </View>
                          );
                        })()}
                      </View>
                    ) : null}
                  </View>
                </View>
              </ScrollView>
            </View>
          </GestureDetector>
        )}

        {/* Vista: día, semana, mes */}
        <View
          pointerEvents="box-none"
          style={{ position: "absolute", left: 0, right: 0, bottom: bottomInset + 8 }}
          className="items-center"
        >
          <ViewSelector
            view={view}
            onChange={(v) => {
              onViewChange(v);
              collapse();
            }}
          />
        </View>
      </View>
    </View>
  );
}
