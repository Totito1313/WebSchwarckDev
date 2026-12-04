// Secciones de la pantalla Negocio: Resumen, Documentos, Gastos, Trabajo, Horas y Actividad.

import { useRouter } from "expo-router";
import { Chip, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import {
  DonutChartSvg,
  EmptyCard,
  KpiGrid,
  MiniBarChart,
  PillButton,
  PortalIcon,
  ProgressRing,
  ScalePressable,
  SearchBar,
  Segment,
  Tone,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName, KpiItem } from "@/components/PortalUI";
import {
  addDaysIso,
  dueInfo,
  formatDayHeading,
  formatMonthFull,
  formatMonthShort,
  formatShortDate,
  mondayOfIso,
  todayIso,
} from "@/lib/format";
import {
  DOC_TYPE_COLOR,
  DOC_WORD,
  DOC_WORD_PLURAL,
  NG_DOC_STATUS,
  NG_PERIODS,
  NG_PRIORITY,
  NG_PROJECT_STATUS,
  NG_TASK_ORDER,
  NG_TASK_STATUS,
  PREV_TEXT,
  buildActivity,
  businessSummary,
  categoryColor,
  change,
  docCounts,
  docCustomerName,
  docStatus,
  docTotals,
  durationText,
  entryMinutes,
  entryValue,
  expenseBase,
  fold,
  inBase,
  isSignable,
  isUnbilled,
  localDay,
  monthlyFlow,
  ngMoney,
  ngMoneyShort,
  periodRange,
  projectCode,
  projectName,
  projectStats,
  round2,
  setTaskStatus,
  sumExpenses,
  taskKey,
  timeOfDay,
  within,
} from "@/lib/negocio-calc";
import type { NgEvent, NgPeriod } from "@/lib/negocio-calc";
import { useNegocio } from "@/lib/negocio-store";
import type { NgData, NgDoc, NgTask } from "@/lib/negocio-types";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";

import {
  NgAmount,
  NgBlockTitle,
  NgList,
  NgPills,
  NgRow,
  NgTimerCard,
  NgTimerStarter,
  useNgUi,
} from "./NegocioKit";
import { LeadsDueCard } from "./NegocioLeads";
import { MarketingWeekCard } from "./NegocioMarketing";

const EXPENSE_RED = "#ff3b30";
const INCOME_GREEN = "#34c759";

function useBase(data: NgData): string {
  return data.settings.currency || "USD";
}

function QuickActions(): JSX.Element {
  const ui = useNgUi();
  const fg = useThemeColor("foreground");
  const items: { label: string; icon: IoniconName; color: string; onPress: () => void }[] = [
    { label: "Factura", icon: "file-dollar", color: DOC_TYPE_COLOR.invoice, onPress: () => ui.open({ kind: "newdoc", type: "invoice" }) },
    { label: "Gasto", icon: "receipt", color: EXPENSE_RED, onPress: () => ui.open({ kind: "expense" }) },
    { label: "Tarea", icon: "square-check", color: "#8e5bd6", onPress: () => ui.open({ kind: "task" }) },
    { label: "Horas", icon: "stopwatch", color: "#387aff", onPress: () => ui.open({ kind: "time" }) },
    { label: "Lead", icon: "funnel", color: "#00b8d4", onPress: () => ui.open({ kind: "lead" }) },
  ];
  return (
    <View className="flex-row gap-2">
      {items.map((it) => (
        <ScalePressable
          key={it.label}
          onPress={() => {
            void hapticTap();
            it.onPress();
          }}
          scaleTo={0.95}
          accessibilityLabel={`Nuevo: ${it.label}`}
          className="flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-3"
        >
          <View style={{ backgroundColor: hexWithAlpha(it.color, 0.14) }} className="h-8 w-8 items-center justify-center rounded-xl">
            <PortalIcon name={it.icon} size={15} color={it.color} />
          </View>
          <Text style={{ color: fg }} className="text-[11.5px] font-semibold">
            {it.label}
          </Text>
        </ScalePressable>
      ))}
    </View>
  );
}

function DocRow({ doc, data }: { doc: NgDoc; data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = useBase(data);
  const pub = data.pub?.[doc.id];
  const st = docStatus(doc, undefined, pub);
  const meta = NG_DOC_STATUS[st] || { label: st, tone: "default" as const };
  const t = docTotals(doc);
  const cur = doc.currency || base;
  const due = doc.type === "invoice" && (st === "pending" || st === "partial" || st === "overdue") ? dueInfo(doc.dueDate) : null;
  const pubHint = pub?.acceptedAt
    ? `Firmada${pub.name ? ` por ${pub.name}` : ""}`
    : pub?.declinedAt
      ? "Rechazada en enlace"
      : pub?.viewedAt
        ? `${(pub.views || 1) === 1 ? "Vista 1 vez" : `Vista ${pub.views} veces`}`
        : "";
  return (
    <NgRow
      icon={doc.type === "receipt" ? "receipt" : doc.type === "invoice" ? "file-dollar" : "file-text"}
      color={DOC_TYPE_COLOR[doc.type]}
      title={`${doc.number || "Borrador"} · ${docCustomerName(doc, data)}`}
      description={[
        doc.title || DOC_WORD[doc.type],
        pubHint || (due ? due.text : doc.issueDate ? formatShortDate(doc.issueDate) : ""),
      ]
        .filter(Boolean)
        .join(" · ")}
      onPress={() => ui.open({ kind: "doc", id: doc.id })}
      right={
        <View className="items-end gap-1">
          <NgAmount value={st === "partial" || st === "overdue" ? t.due : t.total} currency={cur} />
          <Tone label={meta.label} tone={meta.tone} />
        </View>
      }
    />
  );
}

function TaskRow({ task, data, showProject = true }: { task: NgTask; data: NgData; showProject?: boolean }): JSX.Element {
  const ui = useNgUi();
  const { put } = useNegocio();
  const st = NG_TASK_STATUS[task.status] || NG_TASK_STATUS.todo;
  const done = task.status === "done";
  const due = !done && task.dueDate ? dueInfo(task.dueDate) : null;
  const checks = task.checklist || [];
  const pr = task.priority ? NG_PRIORITY[task.priority] : null;
  const muted = useThemeColor("muted");
  return (
    <NgRow
      prefix={
        <ScalePressable
          onPress={() => {
            void (done ? hapticTap() : hapticSuccess());
            put("tasks", setTaskStatus(task, done ? "todo" : "done", data));
          }}
          scaleTo={0.88}
          hitSlop={8}
          accessibilityLabel={done ? "Reabrir tarea" : "Completar tarea"}
          style={done ? { backgroundColor: INCOME_GREEN, borderColor: INCOME_GREEN } : { borderColor: st.color }}
          className="h-6 w-6 items-center justify-center rounded-full border-2"
        >
          {done ? <PortalIcon name="check" size={12} color="#fff" /> : null}
        </ScalePressable>
      }
      title={task.title || "Sin título"}
      description={[
        taskKey(task, data),
        showProject ? projectName(data, task.projectId) : "",
        due ? due.text : "",
      ]
        .filter(Boolean)
        .join(" · ")}
      onPress={() => ui.open({ kind: "task", id: task.id })}
      right={
        <View className="flex-row items-center gap-1.5">
          {checks.length ? (
            <Text className="text-[11px] font-semibold text-muted">
              {checks.filter((c) => c.done).length}/{checks.length}
            </Text>
          ) : null}
          {pr ? <View style={{ backgroundColor: pr.color }} className="h-2 w-2 rounded-full" /> : null}
          {due?.tone === "late" ? <PortalIcon name="triangle-exclamation" size={13} color={EXPENSE_RED} /> : null}
          <PortalIcon name="chevron-right" size={12} color={muted} />
        </View>
      }
    />
  );
}

// ── Resumen ──

export function ResumenSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = useBase(data);
  const [period, setPeriod] = useState<NgPeriod>("month");
  const s = useMemo(() => businessSummary(data, period), [data, period]);
  const flow = useMemo(() => monthlyFlow(data, 6), [data]);
  const today = todayIso();

  const kpis: KpiItem[] = [
    {
      label: "Cobrado",
      value: ngMoneyShort(s.collected, base),
      delta: s.prevCollected != null ? change(s.collected, s.prevCollected) : null,
      sub: PREV_TEXT[period] || "Desde el principio",
      tone: "success",
      trend: flow.map((f) => f.collected),
    },
    {
      label: "Facturado",
      value: ngMoneyShort(s.invoiced, base),
      delta: s.prevInvoiced != null ? change(s.invoiced, s.prevInvoiced) : null,
      sub: "Facturas emitidas",
      onPress: () => ui.goSection("documentos"),
    },
    {
      label: "Por cobrar",
      value: ngMoneyShort(s.receivable, base),
      sub: s.overdueCount ? `${s.overdueCount} vencida${s.overdueCount === 1 ? "" : "s"} · ${ngMoneyShort(s.overdue, base)}` : "Nada vencido",
      tone: s.overdueCount ? "danger" : "default",
      onPress: () => ui.goSection("documentos"),
    },
    {
      label: "Gastos",
      value: ngMoneyShort(s.expenses, base),
      delta: s.prevExpenses != null ? change(s.expenses, s.prevExpenses) : null,
      upIsGood: false,
      sub: s.expensesMissing ? `${s.expensesMissing} sin tasa` : "Pagados en el periodo",
      trend: flow.map((f) => f.expenses),
      tone: "danger",
      onPress: () => ui.goSection("gastos"),
    },
    {
      label: "Margen",
      value: ngMoneyShort(s.margin, base),
      sub: "Cobrado menos gastos",
      tone: s.margin >= 0 ? "success" : "danger",
    },
    {
      label: "Sin facturar",
      value: ngMoneyShort(s.unbilledValue, base),
      sub: s.unbilledMinutes ? durationText(s.unbilledMinutes) : "Todo facturado",
      tone: s.unbilledValue ? "warning" : "default",
      onPress: () => ui.goSection("horas"),
    },
  ];

  const receivables = data.docs
    .filter((d) => d.type === "invoice" && docCounts(d) && ["pending", "partial", "overdue"].includes(docStatus(d, today)))
    .sort((a, b) => (a.dueDate || "9999").localeCompare(b.dueDate || "9999"))
    .slice(0, 5);

  const soonTasks = data.tasks
    .filter((t) => t.status !== "done" && t.dueDate && t.dueDate <= addDaysIso(today, 7))
    .sort((a, b) => (a.dueDate || "").localeCompare(b.dueDate || ""))
    .slice(0, 6);

  const openQuotes = data.docs
    .filter((d) => isSignable(d) && ["sent", "viewed"].includes(docStatus(d, today, data.pub?.[d.id])))
    .sort((a, b) => (b.issueDate || "").localeCompare(a.issueDate || ""))
    .slice(0, 4);

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-4">
      <NgTimerCard />
      <QuickActions />

      <NgPills items={NG_PERIODS} value={period} onChange={setPeriod} />
      <KpiGrid items={kpis} />

      <Widget title="Cobros y gastos" description="Últimos seis meses, en tu moneda principal">
        <MiniBarChart
          data={flow.map((f) => ({
            label: formatMonthShort(f.ym),
            value: Math.round(f.collected),
            secondary: Math.round(f.expenses),
          }))}
          color={INCOME_GREEN}
          secondaryColor={EXPENSE_RED}
          primaryLabel="Cobrado"
          secondaryLabel="Gastos"
        />
      </Widget>

      <View className="gap-2">
        <NgBlockTitle
          title="Por cobrar"
          hint={s.receivable ? `${ngMoney(s.receivable, base)} en facturas abiertas` : "Todas las facturas están cobradas"}
          action={<PillButton label="Ver todo" size="sm" variant="ghost" onPress={() => ui.goSection("documentos")} />}
        />
        {receivables.length ? (
          <NgList>
            {receivables.map((d) => (
              <DocRow key={d.id} doc={d} data={data} />
            ))}
          </NgList>
        ) : (
          <Widget>
            <EmptyCard icon="circle-check" title="Nada pendiente de cobro" description="Cuando emitas una factura aparecerá aquí hasta que se pague." />
          </Widget>
        )}
      </View>

      {soonTasks.length ? (
        <View className="gap-2">
          <NgBlockTitle
            title="Vence esta semana"
            hint={`${soonTasks.length} tarea${soonTasks.length === 1 ? "" : "s"} con fecha en los próximos 7 días`}
            action={<PillButton label="Trabajo" size="sm" variant="ghost" onPress={() => ui.goSection("trabajo")} />}
          />
          <NgList>
            {soonTasks.map((t) => (
              <TaskRow key={t.id} task={t} data={data} />
            ))}
          </NgList>
        </View>
      ) : null}

      <LeadsDueCard data={data} />

      <MarketingWeekCard data={data} />

      {openQuotes.length ? (
        <View className="gap-2">
          <NgBlockTitle title="Propuestas abiertas" hint={`${s.openQuotes} esperando respuesta · ${ngMoney(s.openQuotesValue, base)}`} />
          <NgList>
            {openQuotes.map((d) => (
              <DocRow key={d.id} doc={d} data={data} />
            ))}
          </NgList>
        </View>
      ) : null}
    </Animated.View>
  );
}

// ── Documentos ──

type DocType = "all" | "invoice" | "quote" | "proposal" | "receipt";
type DocFilter = "all" | "open" | "overdue" | "paid" | "draft";

export function DocumentosSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = useBase(data);
  const [type, setType] = useState<DocType>("all");
  const [filter, setFilter] = useState<DocFilter>("all");
  const [q, setQ] = useState("");
  const today = todayIso();

  const docs = useMemo(() => {
    const needle = fold(q);
    return data.docs
      .filter((d) => type === "all" || d.type === type)
      .filter((d) => {
        const st = docStatus(d, today, data.pub?.[d.id]);
        if (filter === "open") return ["pending", "partial", "overdue", "sent", "viewed"].includes(st);
        if (filter === "overdue") return st === "overdue" || st === "expired";
        if (filter === "paid") return st === "paid" || st === "accepted" || st === "issued";
        if (filter === "draft") return st === "draft";
        return true;
      })
      .filter((d) => {
        if (!needle) return true;
        return fold([d.number, d.title, docCustomerName(d, data), ...(d.items || []).map((i) => i.name)].join(" ")).includes(needle);
      })
      .sort((a, b) => (b.issueDate || b.createdAt || "").localeCompare(a.issueDate || a.createdAt || ""));
  }, [data, type, filter, q, today]);

  const groups = useMemo(() => {
    const map = new Map<string, NgDoc[]>();
    for (const d of docs) {
      const ym = (d.issueDate || d.createdAt || today).slice(0, 7);
      if (!map.has(ym)) map.set(ym, []);
      map.get(ym)?.push(d);
    }
    return [...map.entries()];
  }, [docs, today]);

  const openTotal = round2(
    data.docs
      .filter((d) => d.type === "invoice" && docCounts(d) && docStatus(d, today) !== "paid")
      .reduce((s, d) => s + (inBase(d, docTotals(d).due, base) ?? 0), 0),
  );

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <View className="flex-row gap-2">
        <PillButton label="Factura" icon="plus" size="sm" className="flex-1" onPress={() => ui.open({ kind: "newdoc", type: "invoice" })} />
        <PillButton label="Cotización" icon="plus" size="sm" variant="secondary" className="flex-1" onPress={() => ui.open({ kind: "newdoc", type: "quote" })} />
        <PillButton label="Propuesta" icon="plus" size="sm" variant="secondary" className="flex-1" onPress={() => ui.open({ kind: "newdoc", type: "proposal" })} />
      </View>

      <Segment
        scrollable
        items={[
          { id: "all", label: "Todos" },
          ...(["invoice", "quote", "proposal", "receipt"] as const).map((t) => ({
            id: t,
            label: `${DOC_WORD_PLURAL[t]} · ${data.docs.filter((d) => d.type === t).length}`,
          })),
        ]}
        value={type}
        onChange={(v) => setType(v as DocType)}
      />
      <NgPills<DocFilter>
        items={[
          { id: "all", label: "Todos" },
          { id: "open", label: "Abiertos" },
          { id: "overdue", label: "Vencidos" },
          { id: "paid", label: "Cerrados" },
          { id: "draft", label: "Borradores" },
        ]}
        value={filter}
        onChange={setFilter}
      />
      <SearchBar value={q} onChangeText={setQ} placeholder="Número, cliente o concepto…" />

      {openTotal > 0 && type !== "quote" && type !== "proposal" ? (
        <Text className="px-1 text-[12px] text-muted">
          Pendiente de cobro: <Text className="font-bold text-foreground">{ngMoney(openTotal, base)}</Text>
        </Text>
      ) : null}

      {groups.length ? (
        groups.map(([ym, list]) => (
          <Animated.View key={ym} className="gap-2">
            <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
              {formatMonthFull(ym)} · {list.length}
            </Text>
            <NgList>
              {list.map((d) => (
                <DocRow key={d.id} doc={d} data={data} />
              ))}
            </NgList>
          </Animated.View>
        ))
      ) : (
        <Widget>
          <EmptyCard
            icon="file-text"
            title={q ? "Sin resultados" : "No hay documentos aquí"}
            description={q ? "Prueba con otro número o cliente." : "Crea una factura, cotización o propuesta con los botones de arriba."}
          />
        </Widget>
      )}
    </Animated.View>
  );
}

// ── Gastos ──

export function GastosSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = useBase(data);
  const [period, setPeriod] = useState<NgPeriod>("month");
  const [q, setQ] = useState("");
  const [cat, setCat] = useState("all");

  const r = useMemo(() => periodRange(period), [period]);
  const inPeriod = useMemo(() => data.expenses.filter((e) => within(e.date, r)), [data.expenses, r]);
  const now = sumExpenses(inPeriod, base);
  const prev = r.prev ? sumExpenses(data.expenses.filter((e) => within(e.date, r.prev as { from: string; to: string })), base) : null;

  const byCat = useMemo(() => {
    const map = new Map<string, number>();
    for (const e of inPeriod) {
      const v = expenseBase(e, base);
      if (v == null) continue;
      map.set(e.categoryId || "", (map.get(e.categoryId || "") || 0) + v);
    }
    return [...map.entries()]
      .map(([id, value]) => {
        const c = data.categories.find((x) => x.id === id);
        return { key: id || "none", label: c?.name || "Sin categoría", value: round2(value), color: categoryColor(c?.color) };
      })
      .sort((a, b) => b.value - a.value);
  }, [inPeriod, data.categories, base]);

  const list = useMemo(() => {
    const needle = fold(q);
    return inPeriod
      .filter((e) => cat === "all" || (e.categoryId || "none") === cat || (cat === "none" && !e.categoryId))
      .filter((e) => !needle || fold([e.title, e.vendor, e.notes, e.method].join(" ")).includes(needle))
      .sort((a, b) => b.date.localeCompare(a.date) || (b.createdAt || "").localeCompare(a.createdAt || ""));
  }, [inPeriod, q, cat]);

  const groups = useMemo(() => {
    const map = new Map<string, typeof list>();
    for (const e of list) {
      const ym = e.date.slice(0, 7);
      if (!map.has(ym)) map.set(ym, []);
      map.get(ym)?.push(e);
    }
    return [...map.entries()];
  }, [list]);

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <View className="flex-row gap-2">
        <PillButton label="Nuevo gasto" icon="plus" className="flex-1" onPress={() => ui.open({ kind: "expense" })} />
        <PillButton
          label="Foto de recibo"
          icon="camera"
          variant="secondary"
          className="flex-1"
          onPress={() => ui.open({ kind: "expense", capture: true })}
        />
      </View>
      <NgPills items={NG_PERIODS} value={period} onChange={setPeriod} />
      <KpiGrid
        items={[
          {
            label: "Gastado",
            value: ngMoneyShort(now.sum, base),
            delta: prev ? change(now.sum, prev.sum) : null,
            upIsGood: false,
            sub: PREV_TEXT[period] || "Desde el principio",
            tone: "danger",
          },
          {
            label: "Movimientos",
            value: inPeriod.length,
            sub: now.missing ? `${now.missing} sin tasa: no suman` : byCat[0] ? `Más en ${byCat[0].label}` : "Sin gastos",
            tone: now.missing ? "warning" : "default",
          },
        ]}
      />

      {byCat.length ? (
        <Widget title="Por categoría" description="Toca una para filtrar la lista">
          <DonutChartSvg
            parts={byCat.slice(0, 6).map((c) => ({ ...c, value: Math.round(c.value) }))}
            totalLabel={base}
          />
          <View className="mt-3 flex-row flex-wrap gap-1.5">
            {[{ key: "all", label: "Todas", color: "#8e8e93" }, ...byCat].map((c) => (
              <ScalePressable
                key={c.key}
                onPress={() => {
                  void hapticTap();
                  setCat(c.key);
                }}
                scaleTo={0.96}
                style={cat === c.key ? { backgroundColor: hexWithAlpha(c.color, 0.16), borderColor: hexWithAlpha(c.color, 0.45) } : undefined}
                className={`flex-row items-center gap-1.5 rounded-full border px-2.5 py-1 ${cat === c.key ? "" : "border-border bg-surface-secondary"}`}
              >
                <View style={{ backgroundColor: c.color }} className="h-2 w-2 rounded-full" />
                <Text className="text-[11.5px] font-semibold text-foreground">{c.label}</Text>
              </ScalePressable>
            ))}
          </View>
        </Widget>
      ) : null}

      <SearchBar value={q} onChangeText={setQ} placeholder="Buscar gasto o proveedor…" />

      {groups.length ? (
        groups.map(([ym, items]) => {
          const total = sumExpenses(items, base).sum;
          return (
            <Animated.View key={ym} className="gap-2">
              <View className="flex-row items-center justify-between px-1">
                <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{formatMonthFull(ym)}</Text>
                <Text className="text-[12px] font-bold text-foreground">{ngMoney(total, base)}</Text>
              </View>
              <NgList>
                {items.map((e) => {
                  const c = data.categories.find((x) => x.id === e.categoryId);
                  const conv = e.currency !== base ? expenseBase(e, base) : null;
                  return (
                    <NgRow
                      key={e.id}
                      icon="receipt"
                      color={categoryColor(c?.color)}
                      title={e.title || "Gasto"}
                      description={[e.vendor, formatShortDate(e.date), e.method, e.receipt ? "con recibo" : ""]
                        .filter(Boolean)
                        .join(" · ")}
                      onPress={() => ui.open({ kind: "expense", id: e.id })}
                      right={<NgAmount value={Number(e.amount) || 0} currency={e.currency || base} />}
                      rightSub={e.currency !== base ? (conv != null ? `≈ ${ngMoney(conv, base)}` : "Sin tasa") : c?.name}
                    />
                  );
                })}
              </NgList>
            </Animated.View>
          );
        })
      ) : (
        <Widget>
          <EmptyCard
            icon="receipt"
            title={q || cat !== "all" ? "Sin resultados" : "Sin gastos en este periodo"}
            description="Anota suscripciones, servidores, publicidad o equipos para ver tu margen real."
          />
        </Widget>
      )}
    </Animated.View>
  );
}

// ── Trabajo ──

type TaskFilter = "open" | "request" | "todo" | "doing" | "review" | "done";

export function TrabajoSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const [view, setView] = useState<"tareas" | "proyectos">("tareas");
  const [filter, setFilter] = useState<TaskFilter>("open");
  const [project, setProject] = useState("all");
  const [projFilter, setProjFilter] = useState<"active" | "completed" | "all">("active");
  const [q, setQ] = useState("");
  const muted = useThemeColor("muted");

  const tasks = useMemo(() => {
    const needle = fold(q);
    return data.tasks
      .filter((t) => !t.parentId)
      .filter((t) => (filter === "open" ? t.status !== "done" : t.status === filter))
      .filter((t) => project === "all" || (project === "none" ? !t.projectId : t.projectId === project))
      .filter((t) => !needle || fold([t.title, taskKey(t, data), t.description].join(" ")).includes(needle));
  }, [data, filter, project, q]);

  const grouped = useMemo(() => {
    const order = filter === "open" ? NG_TASK_ORDER.filter((s) => s !== "done") : [filter];
    return order
      .map((s) => ({
        status: s,
        items: tasks
          .filter((t) => t.status === s)
          .sort((a, b) => {
            if (s === "done") return (b.doneAt || "").localeCompare(a.doneAt || "");
            const da = a.dueDate || "9999";
            const db = b.dueDate || "9999";
            return da.localeCompare(db) || (a.order || 0) - (b.order || 0);
          }),
      }))
      .filter((g) => g.items.length);
  }, [tasks, filter]);

  const counts = useMemo(() => {
    const c: Record<string, number> = { open: 0 };
    for (const t of data.tasks) {
      if (t.parentId) continue;
      c[t.status] = (c[t.status] || 0) + 1;
      if (t.status !== "done") c.open += 1;
    }
    return c;
  }, [data.tasks]);

  const projects = useMemo(
    () =>
      data.projects
        .filter((p) => (projFilter === "all" ? true : projFilter === "completed" ? p.status === "completed" : p.status !== "completed"))
        .sort((a, b) => {
          const rank: Record<string, number> = { active: 0, pending: 1, paused: 2, completed: 3 };
          return (rank[a.status] ?? 9) - (rank[b.status] ?? 9) || (a.dueDate || "9999").localeCompare(b.dueDate || "9999");
        }),
    [data.projects, projFilter],
  );

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <Segment
        items={[
          { id: "tareas", label: `Tareas · ${counts.open}` },
          { id: "proyectos", label: `Proyectos · ${data.projects.filter((p) => p.status !== "completed").length}` },
        ]}
        value={view}
        onChange={(v) => setView(v as "tareas" | "proyectos")}
      />

      {view === "tareas" ? (
        <>
          <PillButton label="Nueva tarea" icon="plus" onPress={() => ui.open({ kind: "task", projectId: project !== "all" && project !== "none" ? project : "" })} />
          <NgPills<TaskFilter>
            items={[
              { id: "open", label: "Abiertas", count: counts.open },
              ...NG_TASK_ORDER.map((s) => ({ id: s as TaskFilter, label: NG_TASK_STATUS[s].label, count: counts[s] || 0 })),
            ]}
            value={filter}
            onChange={setFilter}
          />
          {data.projects.length ? (
            <NgPills
              items={[
                { id: "all", label: "Todos los proyectos" },
                ...data.projects.filter((p) => p.status !== "completed").map((p) => ({ id: p.id, label: projectCode(p) })),
                { id: "none", label: "Sin proyecto" },
              ]}
              value={project}
              onChange={setProject}
            />
          ) : null}
          <SearchBar value={q} onChangeText={setQ} placeholder="Buscar por título o clave (WEB-3)…" />

          {grouped.length ? (
            grouped.map((g) => {
              const st = NG_TASK_STATUS[g.status];
              return (
                <Animated.View key={g.status} className="gap-2">
                  <View className="flex-row items-center gap-2 px-1">
                    <View style={{ backgroundColor: st.color }} className="h-2 w-2 rounded-full" />
                    <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
                      {st.label} · {g.items.length}
                    </Text>
                  </View>
                  <NgList>
                    {g.items.slice(0, 60).map((t) => (
                      <TaskRow key={t.id} task={t} data={data} showProject={project === "all"} />
                    ))}
                  </NgList>
                </Animated.View>
              );
            })
          ) : (
            <Widget>
              <EmptyCard icon="square-check" title={q ? "Sin resultados" : "Nada por aquí"} description="Las tareas nuevas, del panel o de las peticiones de clientes, aparecen en esta lista." />
            </Widget>
          )}
        </>
      ) : (
        <>
          <PillButton label="Nuevo proyecto" icon="plus" onPress={() => ui.open({ kind: "project" })} />
          <NgPills
            items={[
              { id: "active" as const, label: "En marcha" },
              { id: "completed" as const, label: "Completados" },
              { id: "all" as const, label: "Todos" },
            ]}
            value={projFilter}
            onChange={setProjFilter}
          />
          {projects.length ? (
            projects.map((p) => {
              const stats = projectStats(p, data);
              const meta = NG_PROJECT_STATUS[p.status] || NG_PROJECT_STATUS.pending;
              const customer = p.customerId ? data.customers.find((c) => c.id === p.customerId) : null;
              const due = p.status !== "completed" && p.dueDate ? dueInfo(p.dueDate) : null;
              const cur = p.currency || data.settings.currency || "USD";
              return (
                <Animated.View key={p.id}>
                  <ScalePressable
                    onPress={() => {
                      void hapticTap();
                      ui.open({ kind: "project", id: p.id });
                    }}
                    scaleTo={0.985}
                    className="flex-row items-center gap-3.5 rounded-[24px] border border-border bg-surface-secondary p-3.5"
                  >
                    <ProgressRing percent={stats.progress} size={54} color={meta.color} />
                    <View className="min-w-0 flex-1 gap-1">
                      <View className="flex-row items-center gap-1.5">
                        <Chip size="sm" variant="soft" color="default" className="px-1.5 py-0">
                          <Chip.Label className="text-[10px] font-bold">{projectCode(p)}</Chip.Label>
                        </Chip>
                        <Text className="min-w-0 flex-1 text-[14px] font-bold text-foreground" numberOfLines={1}>
                          {p.name}
                        </Text>
                      </View>
                      <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                        {[customer?.company || customer?.name, `${stats.tasksDone}/${stats.tasksTotal} tareas`, stats.minutes ? durationText(stats.minutes) : ""]
                          .filter(Boolean)
                          .join(" · ")}
                      </Text>
                      <View className="flex-row items-center gap-2">
                        <Tone label={meta.label} tone={meta.tone} />
                        {due ? (
                          <Text className={`text-[11px] font-semibold ${due.tone === "late" ? "text-danger" : due.tone === "soon" ? "text-warning" : "text-muted"}`}>
                            {due.text}
                          </Text>
                        ) : stats.value ? (
                          <Text className="text-[11px] text-muted">{ngMoney(stats.value, cur)}</Text>
                        ) : null}
                      </View>
                    </View>
                    <PortalIcon name="chevron-right" size={14} color={muted} />
                  </ScalePressable>
                </Animated.View>
              );
            })
          ) : (
            <Widget>
              <EmptyCard icon="briefcase" title="Sin proyectos aquí" description="Agrupa tareas, horas y facturas por cliente creando un proyecto." />
            </Widget>
          )}
        </>
      )}
    </Animated.View>
  );
}

// ── Horas ──

type HourPeriod = "week" | "month" | "30d" | "all";

export function HorasSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = useBase(data);
  const [period, setPeriod] = useState<HourPeriod>("week");
  const today = todayIso();
  const range = useMemo(
    () =>
      period === "week"
        ? { from: mondayOfIso(today), to: today }
        : period === "month"
          ? { from: `${today.slice(0, 7)}-01`, to: today }
          : period === "30d"
            ? { from: addDaysIso(today, -29), to: today }
            : { from: "0000-01-01", to: "9999-12-31" },
    [period, today],
  );

  const entries = useMemo(
    () =>
      data.time
        .filter((e) => !e.running && within(e.date, range))
        .sort((a, b) => b.date.localeCompare(a.date) || (b.end || "").localeCompare(a.end || "")),
    [data.time, range],
  );
  const minutes = Math.round(entries.reduce((s, e) => s + entryMinutes(e), 0));
  const value = round2(entries.reduce((s, e) => s + entryValue(e, data), 0));
  const unbilled = entries.filter((e) => isUnbilled(e, data));
  const unbilledValue = round2(unbilled.reduce((s, e) => s + entryValue(e, data), 0));
  const billableMin = entries.filter((e) => e.billable !== false).reduce((s, e) => s + entryMinutes(e), 0);

  const byProject = useMemo(() => {
    const map = new Map<string, number>();
    for (const e of entries) map.set(e.projectId || "", (map.get(e.projectId || "") || 0) + entryMinutes(e));
    return [...map.entries()].map(([id, m]) => ({ id, name: projectName(data, id) || "Sin proyecto", minutes: Math.round(m) })).sort((a, b) => b.minutes - a.minutes);
  }, [entries, data]);

  const days = useMemo(() => {
    const map = new Map<string, typeof entries>();
    for (const e of entries.slice(0, 200)) {
      if (!map.has(e.date)) map.set(e.date, []);
      map.get(e.date)?.push(e);
    }
    return [...map.entries()];
  }, [entries]);

  const maxProject = Math.max(1, ...byProject.map((p) => p.minutes));
  const accent = useThemeColor("accent");

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <NgTimerCard />
      <NgTimerStarter />

      <NgPills<HourPeriod>
        items={[
          { id: "week", label: "Esta semana" },
          { id: "month", label: "Este mes" },
          { id: "30d", label: "30 días" },
          { id: "all", label: "Todo" },
        ]}
        value={period}
        onChange={setPeriod}
      />
      <KpiGrid
        items={[
          { label: "Horas", value: durationText(minutes), sub: `${entries.length} registro${entries.length === 1 ? "" : "s"}`, tone: "accent" },
          { label: "Valor", value: ngMoneyShort(value, base), sub: minutes ? `${Math.round((billableMin / Math.max(1, minutes)) * 100)} % facturable` : "Sin horas", tone: "success" },
          {
            label: "Sin facturar",
            value: ngMoneyShort(unbilledValue, base),
            sub: unbilled.length ? `${unbilled.length} registro${unbilled.length === 1 ? "" : "s"} pendiente${unbilled.length === 1 ? "" : "s"}` : "Todo facturado",
            tone: unbilledValue ? "warning" : "default",
          },
        ]}
      />

      {byProject.length > 1 ? (
        <Widget title="Por proyecto">
          <View className="gap-2.5">
            {byProject.slice(0, 6).map((p) => (
              <View key={p.id || "none"} className="gap-1">
                <View className="flex-row items-center justify-between gap-2">
                  <Text className="min-w-0 flex-1 text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
                    {p.name}
                  </Text>
                  <Text className="text-[12px] font-semibold text-muted">{durationText(p.minutes)}</Text>
                </View>
                <View className="h-1.5 overflow-hidden rounded-full bg-default">
                  <View style={{ width: `${Math.max(4, (p.minutes / maxProject) * 100)}%`, backgroundColor: accent }} className="h-full rounded-full" />
                </View>
              </View>
            ))}
          </View>
        </Widget>
      ) : null}

      <View className="flex-row items-center justify-between px-1">
        <Text className="text-[15px] font-bold tracking-tight text-foreground">Registros</Text>
        <PillButton label="Registrar" icon="plus" size="sm" variant="secondary" onPress={() => ui.open({ kind: "time" })} />
      </View>

      {days.length ? (
        days.map(([day, items]) => {
          const total = Math.round(items.reduce((s, e) => s + entryMinutes(e), 0));
          return (
            <Animated.View key={day} className="gap-2">
              <View className="flex-row items-center justify-between px-1">
                <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{formatDayHeading(day)}</Text>
                <Text className="text-[12px] font-bold text-foreground">{durationText(total)}</Text>
              </View>
              <NgList>
                {items.map((e) => {
                  const task = e.taskId ? data.tasks.find((t) => t.id === e.taskId) : null;
                  const v = entryValue(e, data);
                  const cur = (e.projectId && data.projects.find((p) => p.id === e.projectId)?.currency) || base;
                  return (
                    <NgRow
                      key={e.id}
                      icon="stopwatch"
                      color={e.billable === false ? "#8e8e93" : "#387aff"}
                      title={e.note || task?.title || "Sin nota"}
                      description={[projectName(data, e.projectId) || "Sin proyecto", task ? taskKey(task, data) : "", e.billable === false ? "Interna" : ""].filter(Boolean).join(" · ")}
                      onPress={() => ui.open({ kind: "time", id: e.id })}
                      right={durationText(Number(e.minutes) || 0)}
                      rightSub={v ? ngMoney(v, cur) : undefined}
                    />
                  );
                })}
              </NgList>
            </Animated.View>
          );
        })
      ) : (
        <Widget>
          <EmptyCard icon="stopwatch" title="Sin horas en este periodo" description="Usa el temporizador o registra horas a mano para saber cuánto vale tu tiempo." />
        </Widget>
      )}
    </Animated.View>
  );
}

// ── Actividad ──

type ActFilter = "all" | "payment" | "doc" | "task" | "project" | "lead" | "marketing" | "expense" | "time";

const ACT_MATCH: Record<ActFilter, (e: NgEvent) => boolean> = {
  all: () => true,
  payment: (e) => e.kind === "payment",
  doc: (e) => e.kind === "doc",
  task: (e) => e.kind === "task-done" || e.kind === "task-new",
  project: (e) => e.kind === "stage" || e.kind === "project",
  lead: (e) => e.kind === "lead",
  marketing: (e) => e.kind === "post" || e.kind === "campaign",
  expense: (e) => e.kind === "expense",
  time: (e) => e.kind === "time",
};

const WEEK_LETTERS = ["D", "L", "M", "X", "J", "V", "S"];

export function ActividadSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const router = useRouter();
  const accent = useThemeColor("accent");
  const [filter, setFilter] = useState<ActFilter>("all");
  const [limit, setLimit] = useState(60);
  const all = useMemo(() => buildActivity(data, 400), [data]);
  const events = all.filter(ACT_MATCH[filter]);

  const strip = useMemo(() => {
    const today = todayIso();
    const out: { day: string; count: number }[] = [];
    for (let i = 13; i >= 0; i -= 1) out.push({ day: addDaysIso(today, -i), count: 0 });
    const idx = new Map(out.map((o, i) => [o.day, i]));
    for (const e of events) {
      const i = idx.get(localDay(e.at));
      if (i != null) out[i].count += 1;
    }
    return out;
  }, [events]);
  const maxCount = Math.max(1, ...strip.map((s) => s.count));

  const groups = useMemo(() => {
    const map = new Map<string, NgEvent[]>();
    for (const e of events.slice(0, limit)) {
      const d = localDay(e.at);
      if (!map.has(d)) map.set(d, []);
      map.get(d)?.push(e);
    }
    return [...map.entries()];
  }, [events, limit]);

  function openRef(e: NgEvent): void {
    const ref = e.ref;
    if (!ref) return;
    if (ref.col === "docs") ui.open({ kind: "doc", id: ref.id });
    else if (ref.col === "tasks") ui.open({ kind: "task", id: ref.id });
    else if (ref.col === "projects") ui.open({ kind: "project", id: ref.id });
    else if (ref.col === "expenses") ui.open({ kind: "expense", id: ref.id });
    else if (ref.col === "time") ui.open({ kind: "time", id: ref.id });
    else if (ref.col === "leads") ui.open({ kind: "lead", id: ref.id });
    else if (ref.col === "posts") ui.open({ kind: "post", id: ref.id });
    else if (ref.col === "campaigns") ui.open({ kind: "campaign", id: ref.id });
    else if (ref.col === "pages") router.push({ pathname: "/pagina", params: { id: ref.id } });
  }

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <NgPills<ActFilter>
        items={[
          { id: "all", label: "Todo" },
          { id: "payment", label: "Cobros" },
          { id: "doc", label: "Documentos" },
          { id: "task", label: "Tareas" },
          { id: "project", label: "Proyectos" },
          { id: "lead", label: "Leads" },
          { id: "marketing", label: "Marketing" },
          { id: "expense", label: "Gastos" },
          { id: "time", label: "Horas" },
        ]}
        value={filter}
        onChange={(v) => {
          setFilter(v);
          setLimit(60);
        }}
      />

      <Widget title="Últimas dos semanas" description={`${strip.reduce((s, d) => s + d.count, 0)} movimientos`}>
        <View className="h-[76px] flex-row items-end justify-between gap-1">
          {strip.map((d) => {
            const dow = new Date(`${d.day}T12:00:00`).getDay();
            const isToday = d.day === todayIso();
            return (
              <View key={d.day} className="flex-1 items-center gap-1">
                <View
                  style={{
                    height: Math.max(4, (d.count / maxCount) * 54),
                    backgroundColor: d.count ? accent : undefined,
                    opacity: d.count ? (isToday ? 1 : 0.55) : 1,
                  }}
                  className={`w-full max-w-[16px] rounded-md ${d.count ? "" : "bg-default"}`}
                />
                <Text className={`text-[9.5px] ${isToday ? "font-bold text-accent" : "text-muted"}`}>{WEEK_LETTERS[dow]}</Text>
              </View>
            );
          })}
        </View>
      </Widget>

      {groups.length ? (
        groups.map(([day, items]) => (
          <Animated.View key={day} className="gap-2">
            <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{formatDayHeading(day)}</Text>
            <NgList>
              {items.map((e) => (
                <NgRow
                  key={e.id}
                  icon={e.icon}
                  color={e.color}
                  title={e.title}
                  description={e.detail}
                  right={<Text className="text-[11px] text-muted">{timeOfDay(e.at)}</Text>}
                  onPress={e.ref ? () => openRef(e) : undefined}
                />
              ))}
            </NgList>
          </Animated.View>
        ))
      ) : (
        <Widget>
          <EmptyCard icon="clock-arrow-rotate-left" title="Sin movimientos" description="Cobros, documentos, tareas, etapas, gastos y horas aparecen aquí en orden." />
        </Widget>
      )}

      {events.length > limit ? (
        <PillButton label={`Ver más (${events.length - limit})`} variant="secondary" onPress={() => setLimit((l) => l + 60)} />
      ) : null}
    </Animated.View>
  );
}
