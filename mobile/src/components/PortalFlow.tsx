import { Popover, ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX, ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { Keyboard, ScrollView, Text, View, useWindowDimensions } from "react-native";
import Animated, {
  Easing,
  FadeIn,
  SlideInLeft,
  SlideInRight,
} from "react-native-reanimated";

import { useHojaBackGuard, useHojaPortalHost } from "@/components/HojaPresence";
import { useToast } from "@/components/PortalToast";
import { ProgressButton, SlideButton } from "@/components/PortalActions";
import type { ActionVariant } from "@/components/PortalActions";
import { PortalIcon } from "@/components/PortalIcon";
import type { PortalIconName } from "@/components/PortalIcon";
import { Hoja, PillButton, ScalePressable, hexWithAlpha } from "@/components/PortalUI";
import { hapticTap } from "@/lib/portal-store";

// ── Hoja por pasos (onboarding de creación) ──

export type FlowStep = {
  id: string;
  /** Título corto del paso («Contacto y origen»). */
  title: string;
  icon?: PortalIconName;
  /** Si es false, «Continuar» queda deshabilitado y se muestra `hint`. */
  canContinue?: boolean;
  hint?: string;
  content: ReactNode;
};

const STEP_IN = 210;
const easeOut = Easing.out(Easing.cubic);

/**
 * Cajón por pasos: cabecera con progreso segmentado y el nombre del paso,
 * contenido que entra deslizándose en la dirección del avance (sin rebote) y
 * pie fijo con Atrás / Continuar. En el último paso el pie lo pone quien lo
 * usa (`finalAction`, p. ej. un SlideButton). Cada paso está pensado para
 * caber sin desplazarse; si el teclado o una pantalla pequeña lo aprietan,
 * su contenido se desplaza dentro del paso, con sombra de scroll.
 */
export function StepHoja({
  open = true,
  onClose,
  eyebrow,
  title,
  steps,
  index,
  onIndexChange,
  finalAction,
  locked = false,
  freeNav = false,
  dirty = false,
}: {
  open?: boolean;
  onClose: () => void;
  eyebrow?: string;
  title: string;
  steps: FlowStep[];
  index: number;
  onIndexChange: (next: number) => void;
  finalAction: ReactNode;
  /** Ya no se puede volver atrás (p. ej. después de enviar). */
  locked?: boolean;
  /**
   * Al editar algo que ya existe: los segmentos del progreso saltan a cualquier
   * paso (no solo a los anteriores), sin pasar de uno que aún no deja seguir.
   */
  freeNav?: boolean;
  /** Ya hay algo que se perdería al salir y que no se ha escrito con el teclado (fotos, por ejemplo). */
  dirty?: boolean;
}): JSX.Element {
  const { toast } = useToast();
  const typed = useRef(false);
  const warnedAt = useRef(0);
  const surface = useThemeColor("surface");
  const accent = useThemeColor("accent");
  const border = useThemeColor("border");
  const [dir, setDir] = useState<1 | -1>(1);
  // La hoja no encoge al pasar a un paso más corto: así el pie y el progreso
  // no saltan de sitio (tope: media pantalla, para no empujar el pie fuera).
  const { height: winH } = useWindowDimensions();
  const [minH, setMinH] = useState(0);
  // Con el teclado abierto no hay alto mínimo: el paso encoge y se desplaza
  // dentro (si no, su contenido quedaría debajo del pie).
  const [keyboardOpen, setKeyboardOpen] = useState(false);
  useEffect(() => {
    const show = Keyboard.addListener("keyboardDidShow", () => {
      typed.current = true;
      setKeyboardOpen(true);
    });
    const hide = Keyboard.addListener("keyboardDidHide", () => setKeyboardOpen(false));
    return () => {
      show.remove();
      hide.remove();
    };
  }, []);
  const i = Math.max(0, Math.min(steps.length - 1, index));
  const step = steps[i];
  const last = i === steps.length - 1;
  const blocked = step.canContinue === false;
  const firstBlocked = steps.findIndex((s) => s.canContinue === false);
  const reachable = (k: number): boolean =>
    k < i || (freeNav && (firstBlocked < 0 || k <= firstBlocked));

  const go = (next: number) => {
    void hapticTap();
    setDir(next > i ? 1 : -1);
    onIndexChange(next);
  };

  // Un toque fuera sin querer no debe tirar lo escrito: atrás vuelve al paso anterior y, si
  // hay algo a medias, hay que repetir el gesto para salir. La ✕ cierra siempre.
  const onAway = (from: "fondo" | "atras"): boolean => {
    if (locked) return false;
    if (from === "atras" && i > 0) {
      go(i - 1);
      return true;
    }
    if (!typed.current && !dirty && (freeNav || i === 0)) return false;
    if (Date.now() - warnedAt.current < 3500) return false;
    warnedAt.current = Date.now();
    toast.show({ label: from === "atras" ? "Pulsa atrás otra vez para salir sin guardar" : "Toca fuera otra vez para salir sin guardar", variant: "warning" });
    return true;
  };

  const entering = (dir === 1 ? SlideInRight : SlideInLeft).duration(STEP_IN).easing(easeOut);

  return (
    <Hoja
      open={open}
      onClose={onClose}
      onAway={onAway}
      eyebrow={eyebrow}
      title={title}
      scroll={false}
      footer={
        <View className="w-full gap-2.5">
          {last ? (
            <View className="w-full">{finalAction}</View>
          ) : (
            <View className="w-full flex-row items-center gap-2">
              {i > 0 ? (
                <PillButton
                  label="Atrás"
                  icon="chevron-left"
                  variant="ghost"
                  size="sm"
                  onPress={() => go(i - 1)}
                />
              ) : (
                <PillButton label="Cancelar" variant="ghost" size="sm" onPress={onClose} />
              )}
              <View className="min-w-0 flex-1 items-end">
                {blocked && step.hint ? (
                  <Text numberOfLines={1} className="text-[11.5px] text-muted">
                    {step.hint}
                  </Text>
                ) : null}
              </View>
              <PillButton
                label="Continuar"
                icon="chevron-right"
                size="sm"
                disabled={blocked}
                onPress={() => go(i + 1)}
              />
            </View>
          )}
          {last && i > 0 && !locked ? (
            <ScalePressable
              onPress={() => go(i - 1)}
              scaleTo={0.97}
              className="flex-row items-center justify-center gap-1 py-0.5"
            >
              <PortalIcon name="chevron-left" size={12} color={accent} />
              <Text className="text-[12px] font-semibold text-accent">
                Volver a {steps[i - 1].title.toLowerCase()}
              </Text>
            </ScalePressable>
          ) : null}
        </View>
      }
    >
      {/* Progreso: un segmento por paso; se tocan para volver a uno anterior. */}
      <View className="gap-2">
        <View className="flex-row gap-1.5">
          {steps.map((s, k) => (
            <ScalePressable
              key={s.id}
              disabled={locked || k === i || !reachable(k)}
              onPress={() => go(k)}
              scaleTo={0.98}
              accessibilityLabel={`Paso ${k + 1}: ${s.title}`}
              className="flex-1 py-1"
            >
              <View
                style={{
                  backgroundColor: k <= i ? accent : border,
                  opacity: k > i && freeNav && reachable(k) ? 0.55 : 1,
                }}
                className="h-[3.5px] rounded-full"
              />
            </ScalePressable>
          ))}
        </View>
        <Animated.View
          key={`h-${step.id}`}
          entering={FadeIn.duration(160)}
          className="flex-row items-center gap-2"
        >
          {step.icon ? (
            <View
              style={{ backgroundColor: hexWithAlpha(accent, 0.14) }}
              className="h-7 w-7 items-center justify-center rounded-lg"
            >
              <PortalIcon name={step.icon} size={14} color={accent} />
            </View>
          ) : null}
          <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
            Paso {i + 1} de {steps.length}
          </Text>
          <Text
            numberOfLines={1}
            className="min-w-0 flex-1 text-[14px] font-semibold text-foreground"
          >
            {step.title}
          </Text>
        </Animated.View>
      </View>

      <View
        style={{ minHeight: keyboardOpen ? 0 : Math.min(minH, winH * 0.5) }}
        className="shrink"
      >
        <ScrollShadow size={28} color={surface} className="shrink">
          <ScrollView
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
            contentContainerStyle={{ gap: 13, paddingBottom: 2 }}
            onContentSizeChange={(_w, h) => setMinH((m) => (h > m ? h : m))}
          >
            {/* Sin `exiting`: una animación de salida dentro de un Modal que se
                desmonta deja vistas «desapareciendo» y Android puede caerse al
                dibujar (NPE en dispatchDraw). El paso nuevo entra deslizándose. */}
            <Animated.View key={step.id} entering={entering} className="gap-3.5">
              {step.content}
            </Animated.View>
          </ScrollView>
        </ScrollShadow>
      </View>
    </Hoja>
  );
}

// ── Toast con «Deshacer» ──

/**
 * Toast de HeroUI con acción «Deshacer». La acción se aplica al momento; si la
 * persona pulsa Deshacer se revierte, y si el toast se va sin deshacer se
 * llama `onCommit` (p. ej. para borrar de verdad el archivo de un recibo).
 */
export function useUndoToast(): (opts: {
  label: string;
  description?: string;
  onUndo: () => void;
  onCommit?: () => void;
  undoneLabel?: string;
  duration?: number;
}) => void {
  const { toast } = useToast();
  return (opts) => {
    let undone = false;
    toast.show({
      variant: "default",
      label: opts.label,
      description: opts.description,
      actionLabel: "Deshacer",
      duration: opts.duration ?? 5000,
      onActionPress: ({ hide }) => {
        if (undone) return;
        undone = true;
        void hapticTap();
        opts.onUndo();
        hide();
        toast.show({
          variant: "success",
          label: opts.undoneLabel || "Se deshizo.",
          duration: 1800,
        });
      },
      onHide: () => {
        if (!undone) opts.onCommit?.();
      },
    });
  };
}

// ── Popover de elección (confirmaciones con opciones) ──

export type Choice = {
  id: string;
  label: string;
  description?: string;
  icon: PortalIconName;
  color?: string;
};

/**
 * Popover anclado al borde superior de `children` (p. ej. el SlideButton recién
 * completado) que ofrece opciones para terminar una acción. Controlado.
 */
export function ChoicePopover({
  isOpen,
  onOpenChange,
  title,
  description,
  choices,
  onChoose,
  children,
}: {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  choices: Choice[];
  onChoose: (id: string) => void;
  children: ReactNode;
}): JSX.Element {
  const host = useHojaPortalHost();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  useHojaBackGuard(isOpen, () => onOpenChange(false));
  return (
    <Popover isOpen={isOpen} onOpenChange={onOpenChange}>
      {/* Ancho completo: el popover toma el ancho de esto (aunque esté dentro de una fila). */}
      <View className="w-full">
        {children}
        <Popover.Trigger
          isDisabled
          pointerEvents="none"
          accessibilityElementsHidden
          importantForAccessibility="no-hide-descendants"
          style={{ position: "absolute", left: 0, right: 0, top: 0, height: 1 }}
        />
      </View>
      <Popover.Portal hostName={host}>
        <Popover.Overlay className="bg-black/25" />
        <Popover.Content
          presentation="popover"
          placement="top"
          align="center"
          width="trigger"
          className="gap-2 border border-border px-2.5 py-3"
        >
          <View className="gap-0.5 px-1.5 pb-1">
            <Popover.Title className="text-[15px] font-bold">{title}</Popover.Title>
            {description ? (
              <Popover.Description className="text-[12px]">{description}</Popover.Description>
            ) : null}
          </View>
          {choices.map((c) => (
            <ScalePressable
              key={c.id}
              onPress={() => {
                void hapticTap();
                onChoose(c.id);
              }}
              scaleTo={0.98}
              accessibilityLabel={c.label}
              className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
            >
              <View
                style={{ backgroundColor: hexWithAlpha(c.color || accent, 0.16) }}
                className="h-9 w-9 items-center justify-center rounded-xl"
              >
                <PortalIcon name={c.icon} size={16} color={c.color || accent} />
              </View>
              <View className="min-w-0 flex-1">
                <Text className="text-[13.5px] font-semibold text-foreground">{c.label}</Text>
                {c.description ? (
                  <Text className="text-[11.5px] leading-[15px] text-muted">{c.description}</Text>
                ) : null}
              </View>
              <PortalIcon name="chevron-right" size={13} color={muted} />
            </ScalePressable>
          ))}
        </Popover.Content>
      </Popover.Portal>
    </Popover>
  );
}

// ── Avisos al cliente (las opciones del popover) ──

export type NotifyOption = { label: string; description: string };

/**
 * Las opciones de «¿Cómo le avisamos?» en el orden de siempre: ahora, al
 * empezar su turno (el recordatorio de las 9:00 que manda la base) y sin aviso.
 * Solo se ofrecen las que esa cosa puede cumplir de verdad.
 */
export function notifyChoices(opts: {
  now: NotifyOption;
  later?: NotifyOption;
  silent?: NotifyOption;
}): Choice[] {
  const out: Choice[] = [{ id: "now", icon: "bell", ...opts.now }];
  if (opts.later) out.push({ id: "later", icon: "clock", color: "#ff9800", ...opts.later });
  if (opts.silent) out.push({ id: "silent", icon: "bell-slash", color: "#8e8e93", ...opts.silent });
  return out;
}

// ── Acción final de un asistente: mantener o deslizar, y luego elegir el aviso ──

/**
 * El pie del último paso al crear algo. Mantener pulsado (ProgressButton) para
 * lo que se publica; deslizar (SlideButton) para lo que se compromete o se
 * envía. Si hay `ask`, al completarse abre el popover de aviso anclado encima;
 * cerrarlo sin elegir, o que el guardado falle, devuelve el botón al inicio.
 * `onFinish` recibe la opción elegida (o null sin popover) y dice si terminó.
 */
export function FinishAction({
  kind,
  label,
  completedLabel,
  icon,
  variant = "accent",
  busy = false,
  disabled = false,
  ask,
  onFinish,
}: {
  kind: "hold" | "slide";
  label: string;
  completedLabel?: string;
  icon?: PortalIconName;
  variant?: ActionVariant;
  busy?: boolean;
  disabled?: boolean;
  ask?: { title: string; description?: string; choices: Choice[] } | null;
  onFinish: (choice: string | null) => Promise<boolean> | boolean;
}): JSX.Element {
  const [askOpen, setAskOpen] = useState(false);
  const [resetKey, setResetKey] = useState(0);

  const run = async (choice: string | null) => {
    const ok = await onFinish(choice);
    if (!ok) setResetKey((n) => n + 1);
  };
  const complete = () => {
    if (ask) setAskOpen(true);
    else void run(null);
  };
  // Con elección pendiente el botón lo dice; «Publicando…» solo mientras guarda.
  const doneLabel = ask && !busy ? "Elige cómo avisar" : completedLabel;

  const button =
    kind === "hold" ? (
      <ProgressButton
        label={label}
        completedLabel={doneLabel}
        icon={icon}
        variant={variant}
        isDisabled={disabled}
        isLoading={busy}
        resetKey={resetKey}
        onComplete={complete}
      />
    ) : (
      <SlideButton
        label={label}
        completedLabel={doneLabel}
        icon={icon}
        variant={variant}
        isDisabled={disabled}
        isLoading={busy}
        resetKey={resetKey}
        onComplete={complete}
      />
    );

  if (!ask) return button;
  return (
    <ChoicePopover
      isOpen={askOpen}
      onOpenChange={(open) => {
        setAskOpen(open);
        // Cerró sin elegir (fondo o atrás): el botón vuelve al inicio.
        if (!open) setResetKey((n) => n + 1);
      }}
      title={ask.title}
      description={ask.description}
      choices={ask.choices}
      onChoose={(id) => {
        setAskOpen(false);
        void run(id);
      }}
    >
      {button}
    </ChoicePopover>
  );
}

// ── Resumen del último paso ──

export type SummaryChip = { icon: PortalIconName; label: string; color?: string };

/** Tarjeta de «así queda»: título, texto y etiquetas de lo elegido en los pasos. */
export function FlowSummary({
  eyebrow,
  title,
  body,
  chips,
  icon,
  color,
}: {
  eyebrow?: string;
  title: string;
  body?: string;
  chips: SummaryChip[];
  icon?: PortalIconName;
  color?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  return (
    <View className="gap-2.5 rounded-2xl border border-border bg-surface-secondary p-3.5">
      {eyebrow ? (
        <View className="flex-row items-center gap-1.5">
          {icon ? <PortalIcon name={icon} size={12} color={color || muted} /> : null}
          <Text
            style={color ? { color } : undefined}
            className="text-[10.5px] font-bold uppercase tracking-[0.7px] text-muted"
          >
            {eyebrow}
          </Text>
        </View>
      ) : null}
      <Text className="text-[15px] font-bold text-foreground" numberOfLines={3}>
        {title}
      </Text>
      {body ? (
        <Text className="text-[12.5px] leading-[18px] text-muted" numberOfLines={4}>
          {body}
        </Text>
      ) : null}
      {chips.length ? (
        <View className="flex-row flex-wrap gap-1.5">
          {chips.map((c) => (
            <View
              key={`${c.icon}-${c.label}`}
              style={c.color ? { backgroundColor: hexWithAlpha(c.color, 0.14) } : undefined}
              className={`flex-row items-center gap-1 rounded-full px-2.5 py-1 ${c.color ? "" : "bg-surface"}`}
            >
              <PortalIcon name={c.icon} size={12} color={c.color || muted} />
              <Text
                numberOfLines={1}
                style={c.color ? { color: c.color } : undefined}
                className="text-[11.5px] font-semibold text-foreground"
              >
                {c.label}
              </Text>
            </View>
          ))}
        </View>
      ) : null}
    </View>
  );
}

/** Una línea de ayuda bajo el resumen («Le llega al momento…»). */
export function FlowNote({
  icon = "circle-info",
  children,
}: {
  icon?: PortalIconName;
  children: ReactNode;
}): JSX.Element {
  const muted = useThemeColor("muted");
  return (
    <View className="flex-row items-start gap-2 px-1">
      <View className="pt-[2px]">
        <PortalIcon name={icon} size={13} color={muted} />
      </View>
      <Text className="min-w-0 flex-1 text-[12px] leading-[17px] text-muted">{children}</Text>
    </View>
  );
}
