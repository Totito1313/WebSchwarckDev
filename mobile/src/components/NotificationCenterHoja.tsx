// Centro de Notificaciones Unificado + modo «No molestar / Turno» (F3).
// Reúne en una sola bandeja agrupada por urgencia las alertas de todos los portales
// y de Negocio (firmas, aprobaciones, mensajes, entregas, reuniones, cobros y leads),
// junto al configurador en línea de horarios silenciosos sincronizado con Web y Supabase.

import AsyncStorage from "@react-native-async-storage/async-storage";
import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useMemo, useState } from "react";
import { ActivityIndicator, Text, View } from "react-native";

import { useToast } from "@/components/PortalToast";
import {
  Bubble,
  EmptyCard,
  Hoja,
  HorizontalScrollShadow,
  PillButton,
  PortalIcon,
  ScalePressable,
  SwitchRow,
  TagPill,
  Tone,
  hexWithAlpha,
} from "@/components/PortalUI";
import { useChatRead } from "@/lib/chat-read";
import { formatAgo } from "@/lib/format";
import { useNegocio } from "@/lib/negocio-store";
import {
  DND_PRESETS,
  NOTIF_DISMISSED_KEY,
  buildUnifiedNotifications,
  fetchCrossPortalSnapshot,
  pauseUntilIso,
  shiftHm,
} from "@/lib/notifications";
import type {
  CrossPortalSnapshot,
  DndPrefs,
  NotificationUrgency,
  UnifiedNotification,
} from "@/lib/notifications";
import { hapticSuccess, hapticTap, usePortal } from "@/lib/portal-store";
import { supabase } from "@/lib/supabase";
import type { ActiveOverlay } from "@/lib/types";

const URGENCY_SECTIONS: {
  key: NotificationUrgency;
  title: string;
  color: string;
}[] = [
  { key: "urgent", title: "Urgente", color: "#ff3b30" },
  { key: "today", title: "Hoy y pendiente", color: "#ff9800" },
  { key: "recent", title: "Actividad reciente", color: "#8e8e93" },
];

/** Configurador reutilizable del modo «No molestar / Turno» (en bandeja y en Perfil). */
export function DndConfigPanel({ compact = false }: { compact?: boolean }): JSX.Element {
  const { dnd, dndStatus, updateDnd } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const warning = useThemeColor("warning");
  const [busy, setBusy] = useState(false);

  const isPaused = dndStatus.reason === "paused";

  async function apply(patch: Partial<DndPrefs>, feedback?: string): Promise<void> {
    setBusy(true);
    try {
      await updateDnd(patch);
      if (feedback) toast.show({ label: feedback, variant: "success" });
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se guardó el horario",
        variant: "danger",
      });
    } finally {
      setBusy(false);
    }
  }

  return (
    <View className={compact ? "gap-3 rounded-2xl border border-border bg-surface-secondary p-3.5" : "gap-3.5"}>
      {/* Estado actual + pausas rápidas */}
      <View className="flex-row items-center gap-3 rounded-2xl bg-surface p-3">
        <View
          style={{
            backgroundColor: hexWithAlpha(dndStatus.active ? warning : accent, 0.14),
          }}
          className="h-9 w-9 items-center justify-center rounded-xl"
        >
          <PortalIcon
            name={dndStatus.active ? "bell-slash" : "bell"}
            size={17}
            color={dndStatus.active ? warning : accent}
          />
        </View>
        <View className="min-w-0 flex-1">
          <Text className="text-[13px] font-bold text-foreground">
            {dndStatus.active ? "Modo silencioso activo" : "Recibiendo avisos"}
          </Text>
          <Text className="text-[11.5px] text-muted" numberOfLines={2}>
            {dndStatus.summary}
          </Text>
        </View>
        {busy ? <ActivityIndicator size="small" color={accent} /> : null}
      </View>

      {/* Pausa rápida */}
      <View className="gap-1.5">
        <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
          Pausa rápida
        </Text>
        <View className="flex-row flex-wrap gap-1.5">
          {isPaused ? (
            <TagPill
              label="Reanudar ahora"
              active
              onPress={() => void apply({ pausedUntil: null }, "Avisos reanudados")}
            />
          ) : null}
          <TagPill
            label="Silenciar 1 h"
            active={false}
            onPress={() =>
              void apply({ pausedUntil: pauseUntilIso("1h", dnd.end) }, "Silenciado por 1 hora")
            }
          />
          <TagPill
            label="Silenciar 2 h"
            active={false}
            onPress={() =>
              void apply({ pausedUntil: pauseUntilIso("2h", dnd.end) }, "Silenciado por 2 horas")
            }
          />
          <TagPill
            label={`Hasta mañana ${dnd.end}`}
            active={false}
            onPress={() =>
              void apply(
                { pausedUntil: pauseUntilIso("tomorrow", dnd.end) },
                `Silenciado hasta mañana ${dnd.end}`,
              )
            }
          />
        </View>
      </View>

      {/* Horario automático por turno */}
      <SwitchRow
        label="Horario silencioso automático"
        description="Pausa avisos push fuera de tu turno laboral o en la noche"
        value={dnd.enabled}
        onChange={(next) =>
          void apply(
            { enabled: next, ...(next ? {} : { pausedUntil: null }) },
            next ? "Horario silencioso activado" : "Horario silencioso desactivado",
          )
        }
      />

      {dnd.enabled ? (
        <View className="gap-3">
          {/* Presets */}
          <View className="gap-1.5">
            <Text className="text-[11px] font-semibold uppercase tracking-[0.7px] text-muted">
              Plantillas de turno
            </Text>
            <View className="flex-row flex-wrap gap-1.5">
              {DND_PRESETS.map((preset) => {
                const active =
                  dnd.start === preset.patch.start &&
                  dnd.end === preset.patch.end &&
                  dnd.weekends === Boolean(preset.patch.weekends);
                return (
                  <TagPill
                    key={preset.id}
                    label={preset.label}
                    active={active}
                    onPress={() => void apply(preset.patch, `Turno: ${preset.label}`)}
                  />
                );
              })}
            </View>
          </View>

          {/* Horas Desde / Hasta con steppers de 30 min */}
          <View className="flex-row gap-2">
            {(
              [
                { key: "start", label: "Silenciar desde", val: dnd.start },
                { key: "end", label: "Volver a avisar", val: dnd.end },
              ] as const
            ).map((slot) => (
              <View
                key={slot.key}
                className="flex-1 gap-1.5 rounded-2xl border border-border bg-surface p-2.5"
              >
                <Text className="text-[10.5px] font-semibold uppercase tracking-[0.6px] text-muted">
                  {slot.label}
                </Text>
                <View className="flex-row items-center justify-between gap-1">
                  <ScalePressable
                    onPress={() => void apply({ [slot.key]: shiftHm(slot.val, -30) })}
                    scaleTo={0.9}
                    accessibilityLabel={`Restar 30 minutos a ${slot.label}`}
                    className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
                  >
                    <PortalIcon name="minus" size={13} color={fg} />
                  </ScalePressable>
                  <Text
                    style={{ fontVariant: ["tabular-nums"] }}
                    className="text-[15px] font-bold text-foreground"
                  >
                    {slot.val}
                  </Text>
                  <ScalePressable
                    onPress={() => void apply({ [slot.key]: shiftHm(slot.val, 30) })}
                    scaleTo={0.9}
                    accessibilityLabel={`Sumar 30 minutos a ${slot.label}`}
                    className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
                  >
                    <PortalIcon name="plus" size={13} color={fg} />
                  </ScalePressable>
                </View>
              </View>
            ))}
          </View>

          <SwitchRow
            label="Silenciar fines de semana"
            description="Sábados y domingos sin avisos hasta el lunes"
            value={dnd.weekends}
            onChange={(next) => void apply({ weekends: next })}
          />

          <SwitchRow
            label="Dejar pasar avisos urgentes"
            description="Firmas, rechazos, peticiones urgentes y facturas vencidas"
            value={dnd.allowUrgent}
            onChange={(next) => void apply({ allowUrgent: next })}
          />

          <Text className="text-[11px] text-muted">
            Zona horaria: {dnd.tz} · Sincronizado con el portal web y las notificaciones push.
          </Text>
        </View>
      ) : (
        <View className="flex-row items-center gap-2 px-1">
          <PortalIcon name="moon" size={13} color={muted} />
          <Text className="flex-1 text-[11.5px] text-muted">
            Activa el horario silencioso para proteger tus noches o fines de semana automáticamente.
          </Text>
        </View>
      )}
    </View>
  );
}

export function NotificationCenterHoja({
  initialFilter,
  initialOpenDnd = false,
}: {
  initialFilter?: string;
  initialOpenDnd?: boolean;
}): JSX.Element {
  const router = useRouter();
  const {
    data,
    activeEntry,
    portals,
    studio,
    mode,
    can,
    dnd,
    dndStatus,
    closeOverlay,
    openOverlay,
    selectPortal,
    updateDnd,
    markSubmissionSeen,
    markAllSubmissionsSeen,
    markTaskSubmitted,
    markPortalSeen,
    openResourceUrl,
    refresh,
  } = usePortal();
  const ng = useNegocio();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const warning = useThemeColor("warning");

  const [filter, setFilter] = useState(initialFilter || "todo");
  const [showDnd, setShowDnd] = useState(initialOpenDnd);
  const [crossPortal, setCrossPortal] = useState<CrossPortalSnapshot | null>(null);
  const [loadingCross, setLoadingCross] = useState(false);
  const [reloadNonce, setReloadNonce] = useState(0);
  const [dismissedIds, setDismissedIds] = useState<Set<string>>(() => new Set());
  const [nowMs] = useState(() => Date.now());
  const [actionBusyId, setActionBusyId] = useState<string | null>(null);

  const chatRead = useChatRead(data?.client.id);

  // Cargar elementos descartados locales
  useEffect(() => {
    let alive = true;
    void AsyncStorage.getItem(NOTIF_DISMISSED_KEY).then((raw) => {
      if (!alive || !raw) return;
      try {
        const arr = JSON.parse(raw);
        if (Array.isArray(arr)) setDismissedIds(new Set(arr.filter((x) => typeof x === "string")));
      } catch {
        // ignore
      }
    });
    return () => {
      alive = false;
    };
  }, []);

  // Para el estudio en modo vivo: cargar alertas de TODOS los portales no archivados en 1 pasada.
  const activePortalIds = useMemo(
    () => portals.filter((p) => !p.client.archived).map((p) => p.client.id),
    [portals],
  );
  const portalIdsKey = activePortalIds.join(",");

  useEffect(() => {
    if (!studio || mode !== "live" || !portalIdsKey) return;
    let alive = true;
    const ids = portalIdsKey.split(",").filter(Boolean);
    Promise.resolve()
      .then(() => {
        if (alive) setLoadingCross(true);
        return fetchCrossPortalSnapshot(ids);
      })
      .then((snap) => {
        if (alive) setCrossPortal(snap);
      })
      .catch(() => {
        // Si falla la red, cae automáticamente al portal activo.
      })
      .finally(() => {
        if (alive) setLoadingCross(false);
      });
    return () => {
      alive = false;
    };
  }, [studio, mode, portalIdsKey, reloadNonce]);

  const allItems = useMemo(
    () =>
      buildUnifiedNotifications({
        studio,
        data,
        activeEntry,
        portals,
        crossPortal: studio && mode === "live" ? crossPortal : null,
        ngData: studio ? ng.data : null,
        can,
        chatRead,
        dismissedIds,
        nowMs,
      }),
    [studio, mode, data, activeEntry, portals, crossPortal, ng.data, can, chatRead, dismissedIds, nowMs],
  );

  const filters = useMemo(() => {
    if (studio) {
      const list = [
        { id: "todo", label: "Todo", count: allItems.length },
        {
          id: "urgente",
          label: "Urgente",
          count: allItems.filter((x) => x.urgency === "urgent").length,
        },
        {
          id: "portales",
          label: "Portales",
          count: allItems.filter((x) => x.source === "portal").length,
        },
      ];
      if (ng.available) {
        list.push({
          id: "negocio",
          label: "Negocio",
          count: allItems.filter((x) => x.source === "negocio").length,
        });
      }
      list.push(
        {
          id: "mensajes",
          label: "Mensajes",
          count: allItems.filter((x) => x.category === "message").length,
        },
        {
          id: "finanzas",
          label: "Firmas y cobros",
          count: allItems.filter((x) => x.category === "signature" || x.category === "overdue")
            .length,
        },
      );
      return list;
    }
    return [
      { id: "todo", label: "Todo", count: allItems.length },
      {
        id: "urgente",
        label: "Urgente",
        count: allItems.filter((x) => x.urgency === "urgent").length,
      },
      {
        id: "aprobar",
        label: "Por aprobar",
        count: allItems.filter((x) => x.category === "approval" || x.category === "task").length,
      },
      {
        id: "mensajes",
        label: "Mensajes",
        count: allItems.filter((x) => x.category === "message").length,
      },
      {
        id: "documentos",
        label: "Documentos",
        count: allItems.filter((x) => x.category === "signature" || x.category === "overdue")
          .length,
      },
    ];
  }, [studio, ng.available, allItems]);

  const visibleItems = useMemo(() => {
    if (filter === "todo") return allItems;
    if (filter === "urgente") return allItems.filter((x) => x.urgency === "urgent");
    if (filter === "portales") return allItems.filter((x) => x.source === "portal");
    if (filter === "negocio") return allItems.filter((x) => x.source === "negocio");
    if (filter === "mensajes") return allItems.filter((x) => x.category === "message");
    if (filter === "finanzas" || filter === "documentos") {
      return allItems.filter((x) => x.category === "signature" || x.category === "overdue");
    }
    if (filter === "aprobar") {
      return allItems.filter((x) => x.category === "approval" || x.category === "task");
    }
    return allItems;
  }, [allItems, filter]);

  const grouped = useMemo(() => {
    return URGENCY_SECTIONS.map((sec) => ({
      ...sec,
      items: visibleItems.filter((it) => it.urgency === sec.key),
    })).filter((g) => g.items.length > 0);
  }, [visibleItems]);

  const urgentCount = useMemo(
    () => allItems.filter((x) => x.urgency === "urgent").length,
    [allItems],
  );
  const unseenSubCount = useMemo(
    () => allItems.filter((x) => x.category === "submission").length,
    [allItems],
  );

  function rememberDismissed(ids: string[]): void {
    setDismissedIds((prev) => {
      const next = new Set(prev);
      for (const id of ids) next.add(id);
      const capped = [...next].slice(-200);
      void AsyncStorage.setItem(NOTIF_DISMISSED_KEY, JSON.stringify(capped)).catch(() => {});
      return new Set(capped);
    });
  }

  async function openTarget(item: UnifiedNotification): Promise<void> {
    void hapticTap();
    const t = item.target;
    if (t.kind === "negocio") {
      closeOverlay();
      router.push({
        pathname: "/negocio",
        params: { s: t.section, id: t.id },
      } as unknown as Href);
      return;
    }

    let nextOverlay: ActiveOverlay = null;
    if (t.kind === "portal-pieza") nextOverlay = { type: "pieza", id: t.id };
    else if (t.kind === "portal-chat") {
      nextOverlay = { type: "chat", target: t.target, targetId: t.targetId };
    } else if (t.kind === "portal-enviar") {
      nextOverlay = { type: "enviar", taskId: t.taskId ?? null };
    } else if (t.kind === "portal-meeting") {
      nextOverlay =
        t.confirm && t.id ? { type: "confirmar-reunion", id: t.id } : { type: "reuniones" };
    } else if (t.kind === "portal-doc") {
      nextOverlay = { type: "documento", id: t.id };
    } else if (t.kind === "portal-hilo") {
      nextOverlay = { type: "hilo", target: t.target, id: t.id, title: t.title };
    } else if (t.kind === "portal-task") {
      const found =
        t.clientId === data?.client.id ? data?.tasks.find((x) => x.id === t.id) ?? null : null;
      nextOverlay = found
        ? { type: "crear", kind: "task", task: found }
        : studio
          ? { type: "revisar" }
          : { type: "enviar", taskId: t.id };
    } else if (t.kind === "portal-open") {
      nextOverlay = studio ? { type: "revisar" } : null;
    }

    if (t.clientId !== activeEntry?.client.id) {
      await selectPortal(t.clientId, nextOverlay);
      return;
    }
    if (nextOverlay) openOverlay(nextOverlay);
    else closeOverlay();
  }

  async function runQuickAction(item: UnifiedNotification): Promise<void> {
    const qa = item.quickAction;
    if (!qa) return;
    setActionBusyId(item.id);
    try {
      const samePortal = qa.clientId === data?.client.id;
      if (qa.kind === "mark-submission-seen") {
        if (samePortal) {
          await markSubmissionSeen(qa.entityId);
        } else if (mode === "live") {
          const { error: err } = await supabase
            .from("portal_submissions")
            .update({ seen_at: new Date().toISOString() })
            .eq("id", qa.entityId);
          if (err) throw new Error(err.message);
        }
        setCrossPortal((prev) =>
          prev
            ? { ...prev, submissions: prev.submissions.filter((s) => s.id !== qa.entityId) }
            : prev,
        );
        void hapticSuccess();
        toast.show({ label: "Entrega marcada como vista", variant: "success" });
      } else if (qa.kind === "approve-task") {
        if (samePortal) {
          await markTaskSubmitted(qa.entityId);
        } else if (mode === "live") {
          const { error: err } = await supabase
            .from("portal_tasks")
            .update({ status: "done", done_at: new Date().toISOString() })
            .eq("id", qa.entityId);
          if (err) throw new Error(err.message);
        }
        setCrossPortal((prev) =>
          prev ? { ...prev, tasks: prev.tasks.filter((t) => t.id !== qa.entityId) } : prev,
        );
        void hapticSuccess();
        toast.show({ label: "Petición aprobada", variant: "success" });
      }
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo completar",
        variant: "danger",
      });
    } finally {
      setActionBusyId(null);
    }
  }

  async function markAllSeen(): Promise<void> {
    try {
      if (studio) {
        const subIds = (crossPortal?.submissions ?? []).map((s) => s.id);
        if (subIds.length && mode === "live") {
          await supabase
            .from("portal_submissions")
            .update({ seen_at: new Date().toISOString() })
            .in("id", subIds);
        }
        await markAllSubmissionsSeen();
        setCrossPortal((prev) => (prev ? { ...prev, submissions: [] } : prev));
        // También descarta avisos informativos recientes («Vista en línea»)
        const viewIds = allItems.filter((x) => x.id.startsWith("ng-view-")).map((x) => x.id);
        if (viewIds.length) rememberDismissed(viewIds);
        void hapticSuccess();
        toast.show({ label: "Envíos marcados como vistos", variant: "success" });
      } else {
        await markPortalSeen();
        void hapticSuccess();
        toast.show({ label: "Todo marcado como visto", variant: "success" });
        closeOverlay();
      }
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo actualizar",
        variant: "danger",
      });
    }
  }

  return (
    <Hoja
      open
      onClose={closeOverlay}
      eyebrow={studio ? "Bandeja unificada" : "Centro de avisos"}
      title="Notificaciones"
      subtitle={
        allItems.length
          ? `${allItems.length} ${allItems.length === 1 ? "pendiente" : "pendientes"}${
              urgentCount ? ` · ${urgentCount} ${urgentCount === 1 ? "urgente" : "urgentes"}` : ""
            }`
          : "Todo al día"
      }
      footer={
        <View className="w-full flex-row items-center justify-between gap-2">
          <PillButton
            label={dndStatus.active ? "Reanudar" : "Pausar 1 h"}
            icon={dndStatus.active ? "bell" : "bell-slash"}
            size="sm"
            variant="secondary"
            onPress={async () => {
              try {
                if (dndStatus.active) {
                  await updateDnd({
                    pausedUntil: null,
                    ...(dndStatus.reason !== "paused" ? { enabled: false } : {}),
                  });
                  toast.show({ label: "Avisos reanudados", variant: "success" });
                } else {
                  await updateDnd({ pausedUntil: pauseUntilIso("1h", dnd.end) });
                  toast.show({ label: "Silenciado por 1 hora", variant: "success" });
                }
              } catch (e) {
                toast.show({
                  label: e instanceof Error ? e.message : "Error",
                  variant: "danger",
                });
              }
            }}
          />

          {studio ? (
            unseenSubCount > 0 ? (
              <PillButton
                label={`Marcar vistos (${unseenSubCount})`}
                icon="check-double"
                size="sm"
                onPress={() => void markAllSeen()}
              />
            ) : (
              <PillButton
                label="Actualizar"
                icon="arrows-rotate-right"
                size="sm"
                variant="secondary"
                isLoading={loadingCross}
                onPress={() => {
                  setReloadNonce((n) => n + 1);
                  void refresh();
                }}
              />
            )
          ) : (
            <PillButton
              label="Marcar todo visto"
              icon="check-double"
              size="sm"
              onPress={() => void markAllSeen()}
            />
          )}
        </View>
      }
    >
      {/* Pastilla de estado «No molestar / Turno» desplegable */}
      <ScalePressable
        onPress={() => {
          void hapticTap();
          setShowDnd((v) => !v);
        }}
        scaleTo={0.985}
        style={
          dndStatus.active
            ? {
                backgroundColor: hexWithAlpha(warning, 0.1),
                borderColor: hexWithAlpha(warning, 0.35),
              }
            : undefined
        }
        className={`flex-row items-center gap-3 rounded-2xl border px-3.5 py-2.5 ${
          dndStatus.active ? "" : "border-border bg-surface-secondary"
        }`}
      >
        <View
          style={{
            backgroundColor: hexWithAlpha(dndStatus.active ? warning : accent, 0.16),
          }}
          className="h-8 w-8 items-center justify-center rounded-xl"
        >
          <PortalIcon
            name={dndStatus.active ? "bell-slash" : "moon"}
            size={15}
            color={dndStatus.active ? warning : accent}
          />
        </View>
        <View className="min-w-0 flex-1">
          <Text className="text-[12.5px] font-bold text-foreground">
            {dndStatus.active ? "No molestar activo" : "Modo Turno / No molestar"}
          </Text>
          <Text className="text-[11px] text-muted" numberOfLines={1}>
            {dndStatus.summary}
          </Text>
        </View>
        <Text style={{ color: dndStatus.active ? warning : accent }} className="text-[11.5px] font-semibold">
          {showDnd ? "Ocultar" : "Ajustar"}
        </Text>
        <PortalIcon
          name={showDnd ? "chevron-up" : "chevron-down"}
          size={13}
          color={dndStatus.active ? warning : muted}
        />
      </ScalePressable>

      {showDnd ? <DndConfigPanel compact /> : null}

      {/* Filtros por categoría / origen */}
      <HorizontalScrollShadow surface="surface" size={22}>
        <View className="flex-row gap-1.5">
          {filters.map((f) => (
            <TagPill
              key={f.id}
              label={f.count > 0 ? `${f.label} · ${f.count}` : f.label}
              active={filter === f.id}
              onPress={() => setFilter(f.id)}
            />
          ))}
        </View>
      </HorizontalScrollShadow>

      {loadingCross && !crossPortal ? (
        <View className="flex-row items-center justify-center gap-2 py-3">
          <ActivityIndicator size="small" color={accent} />
          <Text className="text-[12px] text-muted">Consultando todos los portales…</Text>
        </View>
      ) : null}

      {/* Lista agrupada por urgencia */}
      {grouped.length === 0 ? (
        <EmptyCard
          icon={dndStatus.active ? "bell-slash" : "checkmark-circle-outline"}
          title={filter === "todo" ? "Bandeja limpia" : "Sin avisos aquí"}
          description={
            filter === "todo"
              ? studio
                ? "No hay firmas, aprobaciones, cobros vencidos ni mensajes pendientes."
                : "No tienes piezas por aprobar, peticiones ni documentos pendientes."
              : "Prueba otro filtro para ver el resto de notificaciones."
          }
        />
      ) : (
        <View className="gap-4">
          {grouped.map((group) => (
            <View key={group.key} className="gap-2">
              <View className="flex-row items-center gap-2 px-1">
                <View
                  style={{ backgroundColor: group.color }}
                  className="h-2 w-2 rounded-full"
                />
                <Text className="text-[11px] font-bold uppercase tracking-[0.7px] text-muted">
                  {group.title} · {group.items.length}
                </Text>
              </View>

              <View className="gap-2">
                {group.items.map((item) => {
                  const busyRow = actionBusyId === item.id;
                  return (
                    <ScalePressable
                      key={item.id}
                      onPress={() => void openTarget(item)}
                      scaleTo={0.985}
                      className="gap-2 rounded-2xl border border-border bg-surface-secondary p-3"
                    >
                      <View className="flex-row items-start gap-3">
                        <Bubble icon={item.icon} color={item.color} size={36} />
                        <View className="min-w-0 flex-1">
                          <View className="flex-row flex-wrap items-center gap-1.5">
                            {studio ? (
                              <View className="flex-row items-center gap-1 rounded-full bg-surface px-2 py-0.5">
                                <View
                                  style={{
                                    backgroundColor:
                                      item.source === "negocio"
                                        ? "#387aff"
                                        : item.portalColor || accent,
                                  }}
                                  className="h-1.5 w-1.5 rounded-full"
                                />
                                <Text
                                  className="text-[10px] font-semibold text-foreground"
                                  numberOfLines={1}
                                >
                                  {item.source === "negocio" ? "Negocio" : item.portalName}
                                </Text>
                              </View>
                            ) : null}
                            <Text className="text-[11px] font-semibold text-muted" numberOfLines={1}>
                              {item.eyebrow}
                            </Text>
                          </View>

                          <Text
                            className="mt-0.5 text-[13.5px] font-semibold text-foreground"
                            numberOfLines={2}
                          >
                            {item.title}
                          </Text>

                          {item.body ? (
                            <Text className="mt-0.5 text-[12px] text-muted" numberOfLines={2}>
                              {item.body}
                            </Text>
                          ) : null}

                          <View className="mt-1.5 flex-row flex-wrap items-center gap-2">
                            <Text className="text-[10.5px] text-muted">
                              {formatAgo(item.at)}
                            </Text>
                            {item.attachment ? (
                              <ScalePressable
                                onPress={() =>
                                  void openResourceUrl(
                                    item.attachment?.url,
                                    item.attachment?.storagePath,
                                  )
                                }
                                scaleTo={0.95}
                                className="flex-row items-center gap-1 rounded-full bg-surface px-2 py-0.5"
                              >
                                <PortalIcon
                                  name={
                                    item.attachment.storagePath
                                      ? "arrow-down-to-line"
                                      : "arrow-up-right-from-square"
                                  }
                                  size={11}
                                  color={accent}
                                />
                                <Text
                                  className="text-[11px] font-semibold text-accent"
                                  numberOfLines={1}
                                >
                                  {item.attachment.label}
                                </Text>
                              </ScalePressable>
                            ) : null}
                          </View>
                        </View>

                        {item.quickAction ? (
                          <PillButton
                            label={item.quickAction.label}
                            size="sm"
                            variant={
                              item.quickAction.kind === "approve-task" ? "primary" : "secondary"
                            }
                            isLoading={busyRow}
                            onPress={() => void runQuickAction(item)}
                          />
                        ) : item.badgeLabel ? (
                          <Tone
                            label={item.badgeLabel}
                            tone={item.badgeTone || "default"}
                          />
                        ) : (
                          <PortalIcon name="chevron-right" size={14} color={muted} />
                        )}
                      </View>
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
          ))}
        </View>
      )}
    </Hoja>
  );
}
