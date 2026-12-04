// Bloque de Negocio en el Inicio del estudio: cifras del mes, temporizador y atajos.

import { useRouter } from "expo-router";
import { Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo } from "react";
import { Text, View } from "react-native";

import { PillButton, PortalIcon, ScalePressable, Widget, hexWithAlpha } from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { addDaysIso, todayIso } from "@/lib/format";
import {
  businessSummary,
  clockText,
  elapsedMs,
  ngMoneyShort,
  projectName,
  runningEntry,
} from "@/lib/negocio-calc";
import { useNegocio, useTicker } from "@/lib/negocio-store";
import { hapticTap } from "@/lib/portal-store";

import { NgPendingPhotoBanner } from "./NegocioKit";

function HomeClockText({
  entry,
  live,
}: {
  entry: NonNullable<ReturnType<typeof runningEntry>>;
  live: boolean;
}): JSX.Element {
  const now = useTicker(live);
  return (
    <Text style={{ fontVariant: ["tabular-nums"] }} className="text-[14px] font-bold text-foreground">
      {clockText(elapsedMs(entry, now))}
    </Text>
  );
}

export function NegocioHomeWidget(): JSX.Element | null {
  const router = useRouter();
  const ng = useNegocio();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const running = runningEntry(ng.data);
  const live = Boolean(running?.resumedAt);
  const summary = useMemo(() => (ng.data ? businessSummary(ng.data, "month") : null), [ng.data]);

  if (!ng.available) return null;

  const open = (params?: Record<string, string>) => {
    void hapticTap();
    router.push(params ? { pathname: "/negocio", params } : "/negocio");
  };

  if (ng.source === "none") {
    return (
      <Widget title="Negocio" description="Facturas, gastos, proyectos, tareas y horas del estudio">
        <View className="flex-row items-center gap-3">
          <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="h-10 w-10 items-center justify-center rounded-2xl">
            <PortalIcon name="briefcase" size={18} color={accent} />
          </View>
          <Text className="min-w-0 flex-1 text-[12.5px] leading-[18px] text-muted">
            Conecta el panel de schwarckdev.com para cobrar, anotar gastos y cronometrar desde aquí.
          </Text>
        </View>
        <View className="mt-3">
          <PillButton label="Conectar Negocio" icon="arrow-right" size="sm" onPress={() => open()} />
        </View>
      </Widget>
    );
  }

  if (!ng.data || !summary) {
    return (
      <Widget title="Negocio">
        <View className="flex-row items-center gap-2 py-2">
          <Spinner size="sm" />
          <Text className="text-[12.5px] text-muted">Cargando tu Negocio…</Text>
        </View>
      </Widget>
    );
  }

  const base = ng.data.settings.currency || "USD";
  const today = todayIso();
  const due = ng.data.tasks.filter((t) => t.status !== "done" && t.dueDate && t.dueDate <= addDaysIso(today, 0)).length;

  const stats: { label: string; value: string; tone?: string }[] = [
    { label: "Cobrado este mes", value: ngMoneyShort(summary.collected, base), tone: "#34c759" },
    { label: "Por cobrar", value: ngMoneyShort(summary.receivable, base), tone: summary.overdueCount ? "#ff3b30" : undefined },
    { label: "Gastos del mes", value: ngMoneyShort(summary.expenses, base) },
  ];
  const quick: { label: string; icon: IoniconName; params: Record<string, string> }[] = [
    { label: "Factura", icon: "file-dollar", params: { nuevo: "factura", s: "documentos" } },
    { label: "Gasto", icon: "receipt", params: { nuevo: "gasto", s: "gastos" } },
    { label: "Horas", icon: "stopwatch", params: { nuevo: "horas", s: "horas" } },
  ];

  return (
    <Widget
      title="Negocio"
      description={
        summary.overdueCount
          ? `${summary.overdueCount} factura${summary.overdueCount === 1 ? "" : "s"} vencida${summary.overdueCount === 1 ? "" : "s"}${due ? ` · ${due} tarea${due === 1 ? "" : "s"} para hoy` : ""}`
          : due
            ? `${due} tarea${due === 1 ? "" : "s"} para hoy o atrasada${due === 1 ? "" : "s"}`
            : ng.source === "demo"
              ? "Datos de ejemplo"
              : "Todo al día"
      }
      action={<PillButton label="Abrir" size="sm" variant="ghost" onPress={() => open()} />}
    >
      <View className="gap-3">
        <NgPendingPhotoBanner onUse={() => open({ nuevo: "gasto-foto", s: "gastos" })} />
        {running ? (
          <ScalePressable
            onPress={() => open({ s: "horas" })}
            scaleTo={0.98}
            style={{ backgroundColor: hexWithAlpha(accent, 0.08), borderColor: hexWithAlpha(accent, 0.3) }}
            className="flex-row items-center gap-2.5 rounded-2xl border px-3 py-2"
          >
            <PortalIcon name={live ? "stopwatch" : "pause"} size={15} color={accent} />
            <Text className="min-w-0 flex-1 text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
              {projectName(ng.data, running.projectId) || running.note || "Cronometrando"}
            </Text>
            <HomeClockText entry={running} live={live} />
          </ScalePressable>
        ) : null}

        <ScalePressable onPress={() => open()} scaleTo={0.99} className="flex-row gap-2">
          {stats.map((s) => (
            <View key={s.label} className="min-w-0 flex-1 rounded-2xl bg-surface-secondary px-2.5 py-2">
              <Text className="text-[10.5px] font-medium text-muted" numberOfLines={1}>
                {s.label}
              </Text>
              <Text style={s.tone ? { color: s.tone } : undefined} className="mt-0.5 text-[16px] font-bold tracking-tight text-foreground" numberOfLines={1}>
                {s.value}
              </Text>
            </View>
          ))}
        </ScalePressable>

        <View className="flex-row gap-2">
          {quick.map((q) => (
            <ScalePressable
              key={q.label}
              onPress={() => open(q.params)}
              scaleTo={0.96}
              accessibilityLabel={`Nuevo: ${q.label}`}
              className="flex-1 flex-row items-center justify-center gap-1.5 rounded-full border border-border bg-surface-secondary py-2"
            >
              <PortalIcon name={q.icon} size={13} color={muted} />
              <Text className="text-[12px] font-semibold text-foreground">{q.label}</Text>
            </ScalePressable>
          ))}
        </View>
      </View>
    </Widget>
  );
}
