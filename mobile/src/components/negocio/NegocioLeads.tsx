// Leads de Negocio en el teléfono (como negocio-leads.js de la web): quién te
// escribió, de dónde vino y en qué punto está. El embudo por etapas, la lista,
// el análisis y la ficha de cada lead, que al ganarlo lo pasa a cliente y le
// prepara la propuesta o la cotización.

import * as Clipboard from "expo-clipboard";
import { useRouter } from "expo-router";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Image, Linking, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import { safeMailtoUrl } from "@/lib/safe-url";

import {
  ChipGroup,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  KpiGrid,
  MiniBarChart,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  Segment,
  StatusStepper,
  SwitchRow,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { KpiItem } from "@/components/PortalUI";
import type { PortalIconName } from "@/components/PortalIcon";
import { DateField } from "@/components/PortalPickers";
import { useToast } from "@/components/PortalToast";
import { addDaysIso, formatMonthShort, formatShortDate, todayIso } from "@/lib/format";
import {
  DOC_TYPE_COLOR,
  DOC_WORD,
  NG_CURRENCY_CODES,
  NG_DOC_STATUS,
  NG_PERIODS,
  PREV_TEXT,
  amountText,
  docStatus,
  docTotals,
  fold,
  initials,
  localDay,
  ngMoney,
  ngMoneyShort,
  parseAmount,
  round2,
  timeOfDay,
} from "@/lib/negocio-calc";
import type { NgPeriod } from "@/lib/negocio-calc";
import {
  LEAD_ACTIVITIES,
  LEAD_SOURCES,
  LEAD_STAGES,
  LOST_REASONS,
  OPEN_STAGES,
  STAGE_ORDER,
  applyStage,
  brandColor,
  brandInitials,
  completeNextStep,
  createdDay,
  daysInStage,
  dueLeads,
  filterLeads,
  followText,
  followTone,
  isBlankLead,
  isOpenLead,
  leadAnalysis,
  leadDocs,
  leadKpis,
  leadName,
  leadToCustomer,
  newLead,
  probOf,
  registerContact,
  sourceOf,
  stageOf,
  sumLeadValues,
} from "@/lib/negocio-leads";
import type { LeadBar, LeadFilter } from "@/lib/negocio-leads";
import {
  ONBOARDING_ACCENTS,
  ONBOARDING_PRESETS,
  runLeadOnboarding,
} from "@/lib/negocio-onboarding";
import type { OnboardingPresetId, OnboardingResult } from "@/lib/negocio-onboarding";
import { PROPOSAL_TEMPLATES } from "@/lib/negocio-proposals";
import { firstNameOf, openWhatsApp, waDigits } from "@/lib/negocio-send";
import { isSvgFile, useStorageUrl } from "@/lib/negocio-media";
import { useNegocio } from "@/lib/negocio-store";
import type { NgBrand, NgData, NgLead, NgLeadStage } from "@/lib/negocio-types";
import { hapticSuccess, hapticTap, usePortal } from "@/lib/portal-store";

import { NgAmount, NgBlockTitle, NgList, NgPills, NgRow, useNgUi } from "./NegocioKit";

const LATE = "#ff3b30";
const TODAY = "#ff9800";

// ── Piezas ──

function LeadAvatar({ lead, size = 40 }: { lead: NgLead; size?: number }): JSX.Element {
  const color = stageOf(lead).color;
  return (
    <View
      style={{ width: size, height: size, backgroundColor: hexWithAlpha(color, 0.16) }}
      className="items-center justify-center rounded-full"
    >
      <Text style={{ color, fontSize: size * 0.36 }} className="font-bold">
        {initials(leadName(lead))}
      </Text>
    </View>
  );
}

export function BrandMark({ brand, size = 18 }: { brand: NgBrand; size?: number }): JSX.Element {
  const c = brandColor(brand);
  // El logo que subió el escritorio o el conector (`storage://…`); los SVG se quedan en iniciales.
  const logo = typeof brand.logo === "string" && brand.logo && !isSvgFile(brand.logo) ? brand.logo : null;
  const uri = useStorageUrl(logo);
  const [broken, setBroken] = useState(false);
  if (uri && !broken) {
    return (
      <Image
        source={{ uri }}
        onError={() => setBroken(true)}
        accessibilityLabel={brand.name}
        resizeMode="contain"
        style={{ width: size, height: size, borderRadius: Math.max(4, size * 0.22) }}
      />
    );
  }
  return (
    <View
      accessibilityLabel={brand.name}
      style={{ width: size, height: size, backgroundColor: c }}
      className="items-center justify-center rounded-md"
    >
      <Text style={{ fontSize: size * 0.46 }} className="font-bold text-white">
        {brandInitials(brand)}
      </Text>
    </View>
  );
}

function SourceChip({ lead }: { lead: NgLead }): JSX.Element {
  const s = sourceOf(lead);
  return (
    <View
      style={{ backgroundColor: hexWithAlpha(s.color, 0.12) }}
      className="flex-row items-center gap-1 rounded-full px-2 py-0.5"
    >
      <PortalIcon name={s.icon} size={11} color={s.color} />
      <Text style={{ color: s.color }} className="text-[11px] font-semibold">
        {s.label}
      </Text>
    </View>
  );
}

function FollowChip({ lead, today }: { lead: NgLead; today: string }): JSX.Element | null {
  const muted = useThemeColor("muted");
  const tone = followTone(lead, today);
  if (tone === "none") return null;
  const color = tone === "late" ? LATE : tone === "today" ? TODAY : muted;
  return (
    <View className="flex-row items-center gap-1">
      <PortalIcon name="clock" size={11} color={color} />
      <Text style={{ color }} className="text-[11px] font-semibold">
        {followText(lead.nextAt, today)}
      </Text>
    </View>
  );
}

/** Barras horizontales con su cifra y una nota (embudo, fuentes, marcas, motivos). */
function LeadBars({ rows, money }: { rows: LeadBar[]; money?: string }): JSX.Element {
  const top = Math.max(1, ...rows.map((r) => r.value));
  return (
    <View className="gap-2.5">
      {rows.map((r) => (
        <View key={r.key} className="gap-1">
          <View className="flex-row items-center gap-2">
            {r.icon ? (
              <PortalIcon name={r.icon} size={13} color={r.color} />
            ) : (
              <View style={{ backgroundColor: r.color }} className="h-2.5 w-2.5 rounded-full" />
            )}
            <Text className="min-w-0 flex-1 text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
              {r.label}
            </Text>
            <Text className="text-[12.5px] font-bold text-foreground" style={{ fontVariant: ["tabular-nums"] }}>
              {money ? ngMoneyShort(r.value, money) : r.value}
            </Text>
            {r.note ? <Text className="w-[78px] text-right text-[11px] text-muted">{r.note}</Text> : null}
          </View>
          <View className="h-2 overflow-hidden rounded-full bg-default">
            <View
              style={{
                width: `${r.value ? Math.max(3, (r.value / top) * 100) : 0}%`,
                backgroundColor: r.color,
              }}
              className="h-2 rounded-full"
            />
          </View>
        </View>
      ))}
    </View>
  );
}

/** La siguiente etapa abierta (o «Ganado» desde Negociación). */
function nextStage(l: NgLead): NgLeadStage | null {
  if (!isOpenLead(l)) return null;
  const i = OPEN_STAGES.indexOf(l.stage as NgLeadStage);
  return i >= 0 && i < OPEN_STAGES.length - 1 ? OPEN_STAGES[i + 1] : "won";
}

function LeadCard({ lead, data, today }: { lead: NgLead; data: NgData; today: string }): JSX.Element {
  const ui = useNgUi();
  const { put } = useNegocio();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const brand = lead.brandId ? data.brands.find((b) => b.id === lead.brandId) : undefined;
  const value = Number(lead.value) || 0;
  const days = isOpenLead(lead) ? daysInStage(lead, today) : 0;
  const advance = nextStage(lead);
  const late = followTone(lead, today) === "late";
  return (
    <Animated.View>
      <ScalePressable
        onPress={() => {
          void hapticTap();
          ui.open({ kind: "lead", id: lead.id });
        }}
        scaleTo={0.985}
        accessibilityLabel={`${leadName(lead)}, ${stageOf(lead).label}`}
        style={late ? { borderColor: hexWithAlpha(LATE, 0.45) } : undefined}
        className="gap-2.5 rounded-[22px] border border-border bg-surface-secondary p-3.5"
      >
        <View className="flex-row items-center gap-3">
          <LeadAvatar lead={lead} />
          <View className="min-w-0 flex-1">
            <Text className="text-[14px] font-bold text-foreground" numberOfLines={1}>
              {leadName(lead)}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {lead.interest || lead.company || "Sin detalle"}
            </Text>
          </View>
          {value > 0 ? <NgAmount value={value} currency={lead.currency || data.settings.currency || "USD"} /> : null}
        </View>
        <View className="flex-row flex-wrap items-center gap-2">
          <SourceChip lead={lead} />
          {brand ? <BrandMark brand={brand} size={16} /> : null}
          <FollowChip lead={lead} today={today} />
          {days > 0 ? (
            <Text className="text-[11px] text-muted">
              {days} {days === 1 ? "día" : "días"} aquí
            </Text>
          ) : null}
          <View className="flex-1" />
          {advance ? (
            <ScalePressable
              onPress={() => {
                void hapticTap();
                put("leads", applyStage(lead, advance));
                toast.show({ label: `${leadName(lead)} pasó a ${LEAD_STAGES[advance].label}.`, variant: "success" });
              }}
              scaleTo={0.94}
              hitSlop={6}
              accessibilityLabel={`Pasar a ${LEAD_STAGES[advance].label}`}
              style={{ backgroundColor: hexWithAlpha(LEAD_STAGES[advance].color, 0.14) }}
              className="flex-row items-center gap-1 rounded-full px-2.5 py-1"
            >
              <Text style={{ color: LEAD_STAGES[advance].color }} className="text-[11px] font-bold">
                {LEAD_STAGES[advance].label}
              </Text>
              <PortalIcon name="arrow-right" size={11} color={LEAD_STAGES[advance].color} />
            </ScalePressable>
          ) : lead.stage === "won" && !lead.customerId ? (
            <Text className="text-[11px] font-semibold text-warning">Pásalo a cliente</Text>
          ) : lead.stage === "lost" ? (
            <Text className="text-[11px] text-muted" numberOfLines={1}>
              {lead.lostReason || "Sin motivo"}
            </Text>
          ) : (
            <PortalIcon name="chevron-right" size={13} color={muted} />
          )}
        </View>
      </ScalePressable>
    </Animated.View>
  );
}

function DueRow({ lead, today }: { lead: NgLead; today: string }): JSX.Element {
  const ui = useNgUi();
  const late = followTone(lead, today) === "late";
  return (
    <NgRow
      prefix={<LeadAvatar lead={lead} size={36} />}
      title={leadName(lead)}
      description={lead.nextNote || "Seguimiento"}
      onPress={() => ui.open({ kind: "lead", id: lead.id })}
      right={
        <Text style={{ color: late ? LATE : TODAY }} className="text-[12px] font-bold">
          {followText(lead.nextAt, today)}
        </Text>
      }
      rightSub={stageOf(lead).label}
    />
  );
}

/** Para Resumen: los seguimientos de hoy y lo que vale el embudo. */
export function LeadsDueCard({ data }: { data: NgData }): JSX.Element | null {
  const ui = useNgUi();
  const today = todayIso();
  const base = data.settings.currency || "USD";
  const all = data.leads || [];
  if (!all.length) return null;
  const due = dueLeads(data, today);
  const open = all.filter(isOpenLead);
  const pipeline = sumLeadValues(open, base, true).sum;
  return (
    <View className="gap-2">
      <NgBlockTitle
        title="Leads para hoy"
        hint={`${open.length} abierto${open.length === 1 ? "" : "s"} · ${ngMoney(pipeline, base)} en el embudo`}
        action={<PillButton label="Embudo" size="sm" variant="ghost" onPress={() => ui.goSection("leads")} />}
      />
      {due.length ? (
        <NgList>
          {due.slice(0, 4).map((l) => (
            <DueRow key={l.id} lead={l} today={today} />
          ))}
        </NgList>
      ) : (
        <Widget>
          <EmptyCard icon="circle-check" title="Ningún seguimiento para hoy" description="Cuando a un lead le toque un mensaje o una llamada, aparecerá aquí." />
        </Widget>
      )}
    </View>
  );
}

// ── La sección ──

type LeadView = "embudo" | "lista" | "analisis";
type ListStage = "all" | "open" | "won" | "lost";
type ListSort = "next" | "new" | "value";

export function LeadsSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = data.settings.currency || "USD";
  const today = todayIso();
  const [period, setPeriod] = useState<NgPeriod>("month");
  const [view, setView] = useState<LeadView>("embudo");
  const [filter, setFilter] = useState<LeadFilter>({ source: "all", brand: "all" });
  const [showLost, setShowLost] = useState(false);
  const [q, setQ] = useState("");
  const [listStage, setListStage] = useState<ListStage>("open");
  const [sort, setSort] = useState<ListSort>("next");

  const list = useMemo(() => filterLeads(data, filter), [data, filter]);
  const k = useMemo(() => leadKpis(list, period, base, today), [list, period, base, today]);
  const due = useMemo(() => list.filter((l) => followTone(l, today) === "late" || followTone(l, today) === "today"), [list, today]);
  const usedSources = useMemo(() => [...new Set((data.leads || []).map((l) => l.source || "other"))], [data.leads]);

  const startWith = (): { source?: string; brandId?: string } => ({
    ...(filter.source !== "all" ? { source: filter.source } : null),
    ...(filter.brand !== "all" ? { brandId: filter.brand } : null),
  });

  const kpis: KpiItem[] = [
    {
      label: "Leads nuevos",
      value: k.born,
      delta: k.bornDelta,
      sub: PREV_TEXT[period] || "Desde el principio",
    },
    {
      label: "Ganados",
      value: k.won,
      delta: k.wonDelta,
      sub: `${ngMoneyShort(k.wonValue, base)} en ventas`,
      tone: "success",
    },
    {
      label: "Conversión",
      value: k.conversion != null ? `${Math.round(k.conversion * 100)} %` : "—",
      sub: k.closed ? `${k.won} de ${k.closed} cerrados` : "Ninguno cerrado todavía",
      tone: "accent",
    },
    {
      label: "Valor del embudo",
      value: ngMoneyShort(k.pipeline, base),
      sub: `${k.open} abierto${k.open === 1 ? "" : "s"} · ${ngMoneyShort(k.pipelineRaw, base)} sin ponderar${
        k.otherCurrency ? ` · ${k.otherCurrency} en otra moneda` : ""
      }`,
    },
  ];

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <PillButton label="Nuevo lead" icon="plus" onPress={() => ui.open({ kind: "lead", ...startWith() })} />
      <NgPills items={NG_PERIODS} value={period} onChange={setPeriod} />
      <KpiGrid items={kpis} />

      {due.length ? (
        <View className="gap-2">
          <NgBlockTitle
            title="Para hoy"
            hint={
              k.late
                ? `${due.length} seguimiento${due.length === 1 ? "" : "s"}; ${k.late} con retraso`
                : `${due.length} seguimiento${due.length === 1 ? "" : "s"} para hoy`
            }
          />
          <NgList>
            {due.slice(0, 8).map((l) => (
              <DueRow key={l.id} lead={l} today={today} />
            ))}
          </NgList>
        </View>
      ) : null}

      <Segment
        items={[
          { id: "embudo", label: "Embudo" },
          { id: "lista", label: "Lista" },
          { id: "analisis", label: "Análisis" },
        ]}
        value={view}
        onChange={(v) => setView(v as LeadView)}
      />

      {/* Filtros compactos: marca y fuente, uno al lado del otro. */}
      {data.brands.length || usedSources.length > 1 ? (
        <View className="flex-row gap-2">
          {data.brands.length ? (
            <View className="min-w-0 flex-1">
              <DropdownSelect
                label="Marca"
                options={data.brands.map((b) => ({ id: b.id, label: b.name, color: brandColor(b) }))}
                value={filter.brand === "all" ? "" : filter.brand}
                allowEmpty
                emptyLabel="Todas"
                placeholder="Todas"
                onChange={(v) => setFilter((f) => ({ ...f, brand: v || "all" }))}
              />
            </View>
          ) : null}
          {usedSources.length > 1 ? (
            <View className="min-w-0 flex-1">
              <DropdownSelect
                label="Fuente"
                options={Object.entries(LEAD_SOURCES)
                  .filter(([key]) => usedSources.includes(key) || key === filter.source)
                  .map(([key, src]) => ({ id: key, label: src.label, icon: src.icon, color: src.color }))}
                value={filter.source === "all" ? "" : filter.source}
                allowEmpty
                emptyLabel="Todas"
                placeholder="Todas"
                onChange={(v) => setFilter((f) => ({ ...f, source: v || "all" }))}
              />
            </View>
          ) : null}
        </View>
      ) : null}

      {view === "embudo" ? (
        <Funnel data={data} list={list} today={today} showLost={showLost} onToggleLost={() => setShowLost((v) => !v)} />
      ) : view === "lista" ? (
        <LeadList
          data={data}
          list={list}
          today={today}
          q={q}
          onQ={setQ}
          stage={listStage}
          onStage={setListStage}
          sort={sort}
          onSort={setSort}
          onNew={() => ui.open({ kind: "lead", ...startWith() })}
        />
      ) : (
        <Analysis data={data} list={list} period={period} />
      )}
    </Animated.View>
  );
}

function Funnel({
  data,
  list,
  today,
  showLost,
  onToggleLost,
}: {
  data: NgData;
  list: NgLead[];
  today: string;
  showLost: boolean;
  onToggleLost: () => void;
}): JSX.Element {
  const ui = useNgUi();
  const base = data.settings.currency || "USD";
  const stages: NgLeadStage[] = showLost ? STAGE_ORDER : [...OPEN_STAGES, "won"];
  const lostCount = list.filter((l) => l.stage === "lost").length;
  const open = list.filter(isOpenLead);

  if (!list.length) {
    const filtered = (data.leads || []).length > 0;
    return (
      <Widget>
        <EmptyCard
          icon="funnel"
          title={filtered ? "Ningún lead con este filtro" : "Todavía no hay leads"}
          description={
            filtered
              ? "Prueba con otra marca o con otra fuente."
              : "Apunta aquí a cada persona que te escriba por Instagram, WhatsApp o la web, y no se te escapará ninguna."
          }
          action={filtered ? undefined : <PillButton label="Nuevo lead" icon="plus" size="sm" onPress={() => ui.open({ kind: "lead" })} />}
        />
      </Widget>
    );
  }

  return (
    <View className="gap-3.5">
      {/* La forma del embudo: cuántos abiertos hay en cada etapa. */}
      {open.length ? (
        <View className="gap-2 rounded-[22px] border border-border bg-surface-secondary p-3.5">
          <View className="h-3 flex-row gap-[3px] overflow-hidden rounded-full">
            {OPEN_STAGES.map((s) => {
              const n = open.filter((l) => l.stage === s).length;
              return n ? <View key={s} style={{ flex: n, backgroundColor: LEAD_STAGES[s].color }} /> : null;
            })}
          </View>
          <View className="flex-row flex-wrap gap-x-3 gap-y-1">
            {OPEN_STAGES.map((s) => {
              const n = open.filter((l) => l.stage === s).length;
              return (
                <View key={s} className="flex-row items-center gap-1">
                  <View style={{ backgroundColor: LEAD_STAGES[s].color }} className="h-2 w-2 rounded-full" />
                  <Text className="text-[11px] text-muted">
                    {LEAD_STAGES[s].label} {n}
                  </Text>
                </View>
              );
            })}
          </View>
        </View>
      ) : null}

      {stages.map((stage) => {
        const meta = LEAD_STAGES[stage];
        const items = list
          .filter((l) => l.stage === stage)
          .sort(
            (a, b) =>
              String(a.nextAt || "9999").localeCompare(String(b.nextAt || "9999")) ||
              String(b.stageAt || "").localeCompare(String(a.stageAt || "")),
          );
        const closed = stage === "won" || stage === "lost";
        const shown = closed ? items.slice(0, 5) : items;
        const { sum } = sumLeadValues(items, base);
        return (
          <Animated.View key={stage} className="gap-2">
            <View className="flex-row items-center gap-2 px-1">
              <View style={{ backgroundColor: meta.color }} className="h-2 w-2 rounded-full" />
              <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
                {meta.label} · {items.length}
              </Text>
              <View className="flex-1" />
              {sum ? <Text className="text-[12px] font-bold text-foreground">{ngMoney(sum, base)}</Text> : null}
              {!closed ? <Text className="text-[11px] text-muted">{meta.prob} %</Text> : null}
              {!closed ? (
                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    ui.open({ kind: "lead", stage });
                  }}
                  scaleTo={0.9}
                  hitSlop={8}
                  accessibilityLabel={`Nuevo lead en ${meta.label}`}
                  className="h-6 w-6 items-center justify-center rounded-full bg-default"
                >
                  <PortalIcon name="plus" size={11} color={meta.color} />
                </ScalePressable>
              ) : null}
            </View>
            {shown.length ? (
              shown.map((l) => <LeadCard key={l.id} lead={l} data={data} today={today} />)
            ) : (
              <Text className="px-1 text-[12px] text-muted">Nadie en esta etapa.</Text>
            )}
            {items.length > shown.length ? (
              <Text className="px-1 text-[11.5px] text-muted">
                Y {items.length - shown.length} más en «Lista».
              </Text>
            ) : null}
          </Animated.View>
        );
      })}

      {lostCount || showLost ? (
        <PillButton
          label={showLost ? "Ocultar perdidos" : `Ver perdidos (${lostCount})`}
          icon={showLost ? "eye-slash" : "eye"}
          variant="ghost"
          size="sm"
          onPress={onToggleLost}
        />
      ) : null}
    </View>
  );
}

function LeadList({
  data,
  list,
  today,
  q,
  onQ,
  stage,
  onStage,
  sort,
  onSort,
  onNew,
}: {
  data: NgData;
  list: NgLead[];
  today: string;
  q: string;
  onQ: (v: string) => void;
  stage: ListStage;
  onStage: (v: ListStage) => void;
  sort: ListSort;
  onSort: (v: ListSort) => void;
  onNew: () => void;
}): JSX.Element {
  const ui = useNgUi();
  const base = data.settings.currency || "USD";
  const shown = useMemo(() => {
    const needle = fold(q);
    return list
      .filter((l) => stage === "all" || (stage === "open" ? isOpenLead(l) : l.stage === stage))
      .filter((l) => !needle || fold([l.name, l.company, l.email, l.phone, l.interest].join(" ")).includes(needle))
      .sort(
        sort === "value"
          ? (a, b) => (Number(b.value) || 0) - (Number(a.value) || 0)
          : sort === "new"
            ? (a, b) => createdDay(b).localeCompare(createdDay(a))
            : (a, b) =>
                Number(isOpenLead(b)) - Number(isOpenLead(a)) ||
                String(a.nextAt || "9999").localeCompare(String(b.nextAt || "9999")),
      );
  }, [list, q, stage, sort]);

  return (
    <View className="gap-3">
      <SearchBar value={q} onChangeText={onQ} placeholder="Buscar por nombre, empresa o contacto…" />
      <NgPills<ListStage>
        items={[
          { id: "open", label: "Abiertos", count: list.filter(isOpenLead).length },
          { id: "won", label: "Ganados", count: list.filter((l) => l.stage === "won").length },
          { id: "lost", label: "Perdidos", count: list.filter((l) => l.stage === "lost").length },
          { id: "all", label: "Todos", count: list.length },
        ]}
        value={stage}
        onChange={onStage}
      />
      <NgPills<ListSort>
        items={[
          { id: "next", label: "Por siguiente paso" },
          { id: "new", label: "Los más nuevos" },
          { id: "value", label: "Por valor" },
        ]}
        value={sort}
        onChange={onSort}
      />
      {shown.length ? (
        <NgList>
          {shown.slice(0, 120).map((l) => {
            const tone = followTone(l, today);
            return (
              <NgRow
                key={l.id}
                prefix={<LeadAvatar lead={l} size={36} />}
                title={leadName(l)}
                description={[l.company && l.name ? l.company : "", stageOf(l).label, l.interest].filter(Boolean).join(" · ")}
                onPress={() => ui.open({ kind: "lead", id: l.id })}
                right={Number(l.value) > 0 ? <NgAmount value={Number(l.value)} currency={l.currency || base} /> : undefined}
                rightSub={
                  isOpenLead(l)
                    ? tone === "none"
                      ? "Sin siguiente paso"
                      : followText(l.nextAt, today)
                    : l.stage === "won"
                      ? "Ganado"
                      : l.lostReason || "Perdido"
                }
              />
            );
          })}
        </NgList>
      ) : (
        <Widget>
          <EmptyCard
            icon="funnel"
            title={list.length ? "Ningún lead coincide" : "Todavía no hay leads"}
            description={list.length ? "Prueba con otra etapa o con otra búsqueda." : "Apunta aquí a cada persona que te escriba."}
            action={list.length ? undefined : <PillButton label="Nuevo lead" icon="plus" size="sm" onPress={onNew} />}
          />
        </Widget>
      )}
    </View>
  );
}

function Analysis({ data, list, period }: { data: NgData; list: NgLead[]; period: NgPeriod }): JSX.Element {
  const ui = useNgUi();
  const base = data.settings.currency || "USD";
  const a = useMemo(() => leadAnalysis(data, list, period, base), [data, list, period, base]);
  return (
    <View className="gap-3.5">
      <Widget title="Embudo de conversión" description={`De los ${a.born} que llegaron, cuántos alcanzaron cada etapa.`}>
        {a.born ? <LeadBars rows={a.funnel} /> : <Text className="text-[12.5px] text-muted">Sin leads en este periodo.</Text>}
      </Widget>

      <Widget
        title="Leads por mes"
        description={
          a.avgDaysToWin != null
            ? `Se tarda ${a.avgDaysToWin} ${a.avgDaysToWin === 1 ? "día" : "días"} de media en ganar uno.`
            : "Los que llegaron y los que se ganaron."
        }
      >
        <MiniBarChart
          data={a.perMonth.map((m) => ({ label: formatMonthShort(m.month), value: m.born, secondary: m.won }))}
          color="#8e5bd6"
          secondaryColor={LEAD_STAGES.won.color}
          primaryLabel="Nuevos"
          secondaryLabel="Ganados"
        />
      </Widget>

      <Widget title="Por fuente" description="Por dónde llegan y cuántos se cierran.">
        {a.bySource.length ? <LeadBars rows={a.bySource} /> : <Text className="text-[12.5px] text-muted">Sin datos todavía.</Text>}
      </Widget>

      {data.brands.length ? (
        <Widget title="Por marca" description="Qué marca trae más interesados.">
          {a.byBrand.length ? <LeadBars rows={a.byBrand} /> : <Text className="text-[12.5px] text-muted">Sin datos todavía.</Text>}
        </Widget>
      ) : null}

      <View className="gap-2">
        <NgBlockTitle title="Campañas" hint="Leads, ventas y coste por lead (con lo gastado o, si falta, el presupuesto)" />
        {a.campaigns.length ? (
          <NgList>
            {a.campaigns.map((c) => (
              <NgRow
                key={c.id}
                icon="megaphone"
                color={c.color}
                title={c.name}
                description={`${c.leads} lead${c.leads === 1 ? "" : "s"} · ${c.won} ganado${c.won === 1 ? "" : "s"}`}
                right={c.cpl != null ? ngMoney(c.cpl, c.currency) : "—"}
                rightSub={`por lead · ${ngMoneyShort(c.wonValue, base)} ganado`}
                onPress={() => ui.open({ kind: "campaign", id: c.id })}
              />
            ))}
          </NgList>
        ) : (
          <Widget>
            <EmptyCard
              icon="rocket"
              title="Sin campañas todavía"
              description="Crea una campaña desde aquí y asígnala a tus publicaciones y leads para medir el retorno."
              action={
                <PillButton
                  label="Nueva campaña"
                  icon="plus"
                  size="sm"
                  variant="secondary"
                  onPress={() => ui.open({ kind: "campaign" })}
                />
              }
            />
          </Widget>
        )}
      </View>

      <Widget title="Por qué se pierden" description={`${a.lost} perdido${a.lost === 1 ? "" : "s"} en este periodo.`}>
        {a.reasons.length ? <LeadBars rows={a.reasons} /> : <Text className="text-[12.5px] text-muted">Ninguno perdido. ¡Bien!</Text>}
      </Widget>
    </View>
  );
}

// ── La ficha ──

function nextPresets(today: string): { label: string; iso: string }[] {
  return [
    { label: "Hoy", iso: today },
    { label: "Mañana", iso: addDaysIso(today, 1) },
    { label: "En 3 días", iso: addDaysIso(today, 3) },
    { label: "En una semana", iso: addDaysIso(today, 7) },
  ];
}

function stampText(iso: string): string {
  const day = localDay(iso);
  return `${formatShortDate(day)}${timeOfDay(iso) ? `, ${timeOfDay(iso)}` : ""}`;
}

export function LeadHoja({
  id,
  stage,
  source,
  brandId,
  campaignId,
  postId,
}: {
  id?: string | null;
  stage?: string;
  source?: string;
  brandId?: string;
  campaignId?: string;
  postId?: string;
}): JSX.Element {
  const { data, source: ngSource, put, remove } = useNegocio();
  const { mode: portalMode, studio, portals, userName, refresh: refreshPortal, selectPortal } = usePortal();
  const router = useRouter();
  const ui = useNgUi();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const today = todayIso();
  const existing = id ? data?.leads.find((l) => l.id === id) || null : null;

  const [l, setL] = useState<NgLead | null>(() => {
    if (existing) return { ...existing, activities: [...(existing.activities || [])] };
    if (!data) return null;
    const st = (STAGE_ORDER as string[]).includes(stage || "") ? (stage as NgLeadStage) : "new";
    return newLead(data, {
      stage: st,
      ...(source ? { source } : null),
      ...(brandId ? { brandId } : null),
      ...(campaignId ? { campaignId } : null),
      ...(postId ? { postId } : null),
    });
  });
  const [dirty, setDirty] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [valueText, setValueText] = useState(() => (Number(existing?.value) > 0 ? amountText(Number(existing?.value)) : ""));
  const [probText, setProbText] = useState(() =>
    existing?.probability != null && String(existing.probability) !== "" ? String(existing.probability) : "",
  );
  const [losing, setLosing] = useState(false);
  const [reason, setReason] = useState(LOST_REASONS[0]);
  const [otherReason, setOtherReason] = useState("");
  const [contactType, setContactType] = useState("message");
  const [contactText, setContactText] = useState("");
  // Al borrarlo, la ficha sigue igual mientras sale (no «Lead no encontrado»).
  const [deleted, setDeleted] = useState(false);
  // Flujo F1: Onboarding 1-clic (Cliente + Portal + Proyecto + Propuesta + Invitación).
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const [obCreatePortal, setObCreatePortal] = useState(true);
  const [obPortalName, setObPortalName] = useState("");
  const [obPortalAccent, setObPortalAccent] = useState<string>(ONBOARDING_ACCENTS[0]);
  const [obPortalPreset, setObPortalPreset] = useState<OnboardingPresetId>("base");
  const [obWelcome, setObWelcome] = useState("");
  const [obCreateProject, setObCreateProject] = useState(true);
  const [obProjectName, setObProjectName] = useState("");
  const [obCreateProposal, setObCreateProposal] = useState(true);
  const [obProposalTpl, setObProposalTpl] = useState("blank");
  const [obInvite, setObInvite] = useState(true);
  const [obEmail, setObEmail] = useState("");
  const [obContactName, setObContactName] = useState("");
  const [obWelcomeChat, setObWelcomeChat] = useState(true);
  const [obBusy, setObBusy] = useState(false);
  const [obStep, setObStep] = useState("");
  const [obResult, setObResult] = useState<OnboardingResult | null>(null);

  if (!data || !l) {
    return (
      <Hoja open onClose={ui.close} title="Lead no encontrado">
        <EmptyCard icon="funnel" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }
  if (id && !existing && !deleted) {
    return (
      <Hoja open onClose={ui.close} title="Lead no encontrado">
        <EmptyCard icon="funnel" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }

  const stored = deleted || data.leads.some((x) => x.id === l.id);
  const base = data.settings.currency || "USD";
  const meta = stageOf(l);
  const open = isOpenLead(l);
  const customer = l.customerId ? data.customers.find((c) => c.id === l.customerId) : undefined;
  const linkedPortal = customer
    ? portals.find((p) => p.client.crm_customer_id === customer.id && !p.client.archived) || null
    : null;
  const docs = leadDocs(data, l);
  const digits = waDigits(l.phone);

  function openOnboarding(targetLead: NgLead = l!): void {
    if (!data) return;
    if (isBlankLead(targetLead)) {
      setErr("Escribe al menos su nombre o empresa antes de activarlo.");
      return;
    }
    const pName = targetLead.company?.trim() || targetLead.name?.trim() || "Cliente";
    const linkedBrand = targetLead.brandId
      ? data.brands.find((b) => b.id === targetLead.brandId)
      : null;
    const brandHex =
      typeof linkedBrand?.colors?.primary === "string" && /^#[0-9a-f]{6}$/i.test(linkedBrand.colors.primary)
        ? linkedBrand.colors.primary
        : ONBOARDING_ACCENTS[0];
    setObResult(null);
    setObStep("");
    setObCreatePortal(studio);
    setObPortalName(linkedPortal?.client.name || pName);
    setObPortalAccent(brandHex);
    setObPortalPreset("base");
    setObWelcome(
      `Hola, ${pName}: aquí verás cada avance de tu proyecto, los entregables y lo que necesites de nosotros.`,
    );
    setObCreateProject(true);
    setObProjectName(targetLead.interest?.trim() || `${pName} · Proyecto`);
    setObCreateProposal(leadDocs(data, targetLead).length === 0);
    setObProposalTpl("blank");
    setObEmail(targetLead.email?.trim() || customer?.email?.trim() || "");
    setObContactName(targetLead.name?.trim() || pName);
    setObInvite(Boolean(targetLead.email?.trim() || customer?.email?.trim()));
    setObWelcomeChat(true);
    setOnboardingOpen(true);
  }

  async function executeOnboarding(): Promise<void> {
    if (!data || !l) return;
    setObBusy(true);
    setObStep("Preparando onboarding…");
    try {
      const res = await runLeadOnboarding({
        lead: l,
        data,
        source: ngSource,
        portalLive: portalMode === "live",
        studioName: data.settings.name || userName || "Schwarck",
        createPortal: obCreatePortal,
        portalName: obPortalName,
        portalAccent: obPortalAccent,
        portalPreset: obPortalPreset,
        welcomeText: obWelcome,
        createProject: obCreateProject,
        projectName: obProjectName,
        createProposal: obCreateProposal,
        proposalTemplate: obProposalTpl,
        inviteClient: obInvite,
        contactEmail: obEmail,
        contactName: obContactName,
        sendWelcomeChat: obWelcomeChat,
        put,
        onStep: setObStep,
      });
      setL(res.lead);
      setDirty(false);
      setObResult(res);
      void hapticSuccess();
      if (res.portal?.created && portalMode === "live") {
        void refreshPortal().catch(() => {});
      }
      toast.show({
        label: res.warnings.length
          ? "Onboarding completado con avisos."
          : "¡Cliente activado y listo!",
        variant: res.warnings.length ? "warning" : "success",
      });
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo completar el onboarding.",
        variant: "danger",
      });
    } finally {
      setObBusy(false);
      setObStep("");
    }
  }

  /** Cambios de texto: se guardan al cerrar o con «Guardar». */
  const edit = (next: NgLead) => {
    setL(next);
    setDirty(true);
    setErr(null);
  };

  /** Acciones (etapa, contacto, «Hecho»…): si el lead ya existe, se guardan al momento. */
  const act = (next: NgLead) => {
    // Al cambiar de etapa vuelve a la probabilidad de la etapa nueva.
    if (next.stage !== l.stage) setProbText("");
    setL(next);
    setErr(null);
    if (stored) {
      // Lo que se guarda lleva también lo escrito hasta ahora.
      put("leads", next);
      setDirty(false);
      void hapticSuccess();
    } else setDirty(true);
  };

  function save(close: boolean): boolean {
    if (!l) return false;
    if (isBlankLead(l)) {
      setErr("Escribe al menos su nombre, su empresa o cómo contactarlo.");
      return false;
    }
    put("leads", { ...l, name: l.name.trim() });
    void hapticSuccess();
    setDirty(false);
    if (!stored) toast.show({ label: `${leadName(l)} está en tus leads.`, variant: "success" });
    if (close) ui.close();
    return true;
  }

  function close(): void {
    if (dirty && !deleted && !isBlankLead(l as NgLead)) save(true);
    else ui.close();
  }

  const setStage = (s: string) => {
    if (s === l.stage) return;
    if (s === "lost") {
      setLosing(true);
      return;
    }
    setLosing(false);
    const next = applyStage(l, s as NgLeadStage);
    act(next);
    if (s === "won") {
      if (!next.customerId || !linkedPortal) {
        openOnboarding(next);
      } else {
        toast.show({ label: "¡Ganado! Ya tiene cliente y portal enlazados.", variant: "success" });
      }
    }
  };

  const confirmLost = () => {
    const why = reason === "Otro" && otherReason.trim() ? otherReason.trim() : reason;
    setLosing(false);
    act(applyStage(l, "lost", why));
  };

  const toCustomer = (): string | null => {
    if (isBlankLead(l)) {
      setErr("Escribe al menos su nombre para pasarlo a cliente.");
      return null;
    }
    const plan = leadToCustomer(data, l);
    if (plan.created) put("customers", plan.customer);
    setL(plan.lead);
    put("leads", plan.lead);
    setDirty(false);
    void hapticSuccess();
    if (plan.message) toast.show({ label: plan.message, variant: "success" });
    return plan.customer.id;
  };

  const prepare = (type: "proposal" | "quote") => {
    if (isBlankLead(l)) {
      setErr("Escribe al menos su nombre para prepararle el documento.");
      return;
    }
    const plan = leadToCustomer(data, l);
    if (plan.created) put("customers", plan.customer);
    let next = plan.lead;
    if (isOpenLead(next) && OPEN_STAGES.indexOf(next.stage as NgLeadStage) < OPEN_STAGES.indexOf("proposal")) {
      next = applyStage(next, "proposal");
    }
    put("leads", next);
    setDirty(false);
    if (plan.created && plan.message) toast.show({ label: plan.message, variant: "success" });
    ui.open({ kind: "newdoc", type, customerId: plan.customer.id, leadId: next.id });
  };

  /** Abre WhatsApp, el teléfono o el correo y lo deja anotado en el historial. */
  const contact = async (via: "whatsapp" | "call" | "email") => {
    void hapticTap();
    try {
      if (via === "whatsapp") {
        const name = firstNameOf(l.name);
        await openWhatsApp(l.phone, `Hola${name ? ` ${name}` : ""}, te escribo de ${data.settings.name || "Schwarck Developer"}.`);
      } else if (via === "call") {
        await Linking.openURL(`tel:${String(l.phone || "").replace(/[^\d+]/g, "")}`);
      } else {
        const mailto = safeMailtoUrl(l.email);
        if (!mailto) throw new Error("Correo no válido");
        await Linking.openURL(mailto);
      }
    } catch {
      toast.show({ label: "No se pudo abrir la app en este teléfono.", variant: "danger" });
      return;
    }
    const text = via === "whatsapp" ? "Le escribí por WhatsApp." : via === "call" ? "Lo llamé por teléfono." : "Le escribí un correo.";
    act(registerContact(l, via === "whatsapp" ? "message" : via, text));
  };

  const brandOptions = data.brands.map((b) => ({ id: b.id, label: b.name, color: brandColor(b) }));
  const campaignOptions = (data.campaigns || [])
    .filter((c) => !l.brandId || !c.brandId || c.brandId === l.brandId)
    .map((c) => ({ id: c.id, label: c.name, color: c.color }));
  const postOptions = (data.posts || [])
    .filter((p) => (!l.brandId || p.brandId === l.brandId) && (p.status === "publicado" || p.id === l.postId))
    .sort((a, b) => String(b.date || "").localeCompare(String(a.date || "")))
    .slice(0, 80)
    .map((p) => ({ id: p.id, label: p.title || "Sin título", description: p.date ? formatShortDate(p.date) : undefined }));

  // El paso a paso solo marca lo que de verdad alcanzó: un perdido, hasta donde se perdió.
  const stepIds: NgLeadStage[] = (() => {
    if (losing || l.stage === "lost") {
      const from = losing ? l.stage : l.lostFrom || "new";
      const i = from === "won" ? OPEN_STAGES.length - 1 : Math.max(0, OPEN_STAGES.indexOf(from as NgLeadStage));
      return [...OPEN_STAGES.slice(0, i + 1), "lost"];
    }
    if (l.stage === "won") return [...OPEN_STAGES, "won"];
    return STAGE_ORDER;
  })();
  const history = l.activities || [];
  const value = Number(l.value) || 0;

  if (onboardingOpen) {
    return (
      <Hoja
        open
        onClose={() => {
          if (obBusy) return;
          setOnboardingOpen(false);
        }}
        eyebrow="Onboarding 1-clic"
        title={obResult ? "¡Cliente activado!" : `Activar a ${leadName(l)}`}
        subtitle={
          obResult
            ? "Todo quedó enlazado entre Negocio y el Portal"
            : "Cliente, portal, proyecto, propuesta e invitación en un paso"
        }
        footer={
          obResult ? (
            <View className="w-full flex-row items-center justify-end gap-2">
              <PillButton
                label="Volver al lead"
                size="sm"
                variant="secondary"
                onPress={() => setOnboardingOpen(false)}
              />
              <PillButton label="Listo" icon="check" size="sm" onPress={ui.close} />
            </View>
          ) : (
            <View className="w-full flex-row items-center justify-between gap-2">
              <PillButton
                label="Volver"
                size="sm"
                variant="ghost"
                disabled={obBusy}
                onPress={() => setOnboardingOpen(false)}
              />
              <PillButton
                label={obBusy ? obStep || "Activando…" : "Activar todo"}
                icon="rocket"
                size="sm"
                isLoading={obBusy}
                onPress={() => void executeOnboarding()}
              />
            </View>
          )
        }
      >
        {obResult ? (
          <>
            <View
              style={{
                backgroundColor: hexWithAlpha("#34c759", 0.1),
                borderColor: hexWithAlpha("#34c759", 0.3),
              }}
              className="gap-2.5 rounded-[22px] border p-4"
            >
              <View className="flex-row items-center gap-2.5">
                <View className="h-9 w-9 items-center justify-center rounded-2xl bg-success/20">
                  <PortalIcon name="circle-check-fill" size={18} color="#34c759" />
                </View>
                <View className="min-w-0 flex-1">
                  <Text className="text-[15px] font-bold text-foreground">
                    {obResult.customer.company || obResult.customer.name}
                  </Text>
                  <Text className="text-[12px] text-muted">Onboarding completado</Text>
                </View>
              </View>
              <View className="flex-row flex-wrap gap-1.5">
                <Tone label={obResult.customerCreated ? "Cliente creado" : "Cliente enlazado"} tone="success" />
                {obResult.portal ? (
                  <Tone label={obResult.portal.created ? "Portal creado" : "Portal enlazado"} tone="success" />
                ) : null}
                {obResult.project ? <Tone label="Proyecto activo" tone="accent" /> : null}
                {obResult.proposal ? <Tone label="Propuesta lista" tone="accent" /> : null}
                {obResult.invite ? <Tone label="Acceso creado" tone="success" /> : null}
              </View>
              {obResult.warnings.length > 0 ? (
                <View className="gap-1 rounded-xl bg-warning/15 p-2.5">
                  {obResult.warnings.map((w, idx) => (
                    <Text key={idx} className="text-[12px] text-foreground">
                      • {w}
                    </Text>
                  ))}
                </View>
              ) : null}
            </View>

            {obResult.portal ? (
              <FormCard title="Mensaje de bienvenida y accesos" icon="paper-plane">
                {obResult.invite ? (
                  <View className="gap-1 rounded-2xl bg-surface-secondary p-3">
                    <Text className="text-[12px] text-muted">
                      Correo: <Text className="font-semibold text-foreground">{obResult.invite.email}</Text>
                    </Text>
                    {obResult.invite.password ? (
                      <Text className="text-[12px] text-muted">
                        Contraseña temporal:{" "}
                        <Text className="font-semibold text-foreground">{obResult.invite.password}</Text>
                      </Text>
                    ) : null}
                    {obResult.invite.magicLink ? (
                      <Text className="text-[11.5px] text-success">
                        Incluye enlace de entrada directa sin contraseña (válido 1 hora).
                      </Text>
                    ) : null}
                  </View>
                ) : null}
                <View className="flex-row flex-wrap gap-2">
                  <PillButton
                    label="Copiar mensaje"
                    icon="copy"
                    size="sm"
                    variant="primary"
                    onPress={async () => {
                      await Clipboard.setStringAsync(obResult.welcomeMessage);
                      void hapticSuccess();
                      toast.show({ label: "Mensaje y accesos copiados.", variant: "success" });
                    }}
                  />
                  {digits ? (
                    <PillButton
                      label="Enviar por WhatsApp"
                      icon="logo-whatsapp"
                      size="sm"
                      variant="secondary"
                      onPress={() => void openWhatsApp(l.phone, obResult.welcomeMessage)}
                    />
                  ) : null}
                  {obResult.invite?.magicLink ? (
                    <PillButton
                      label="Copiar enlace"
                      icon="link"
                      size="sm"
                      variant="secondary"
                      onPress={async () => {
                        if (!obResult.invite?.magicLink) return;
                        await Clipboard.setStringAsync(obResult.invite.magicLink);
                        toast.show({ label: "Enlace mágico copiado.", variant: "success" });
                      }}
                    />
                  ) : null}
                </View>
              </FormCard>
            ) : null}

            <NgList>
              {[
                obResult.portal && portalMode === "live" ? (
                  <NgRow
                    key="portal"
                    icon="globe"
                    color="#00b8d4"
                    title={`Abrir portal de ${obResult.portal.name}`}
                    description="Ir directo al espacio del cliente"
                    onPress={async () => {
                      await selectPortal(obResult.portal!.id);
                      ui.close();
                      router.push("/");
                    }}
                    right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                  />
                ) : null,
                obResult.proposal ? (
                  <NgRow
                    key="prop"
                    icon="file-text"
                    color="#8e5bd6"
                    title={obResult.proposal.title || "Propuesta borrador"}
                    description="Revisar y enviar al cliente"
                    onPress={() => ui.open({ kind: "doc", id: obResult.proposal!.id })}
                    right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                  />
                ) : null,
                obResult.project ? (
                  <NgRow
                    key="proj"
                    icon="briefcase"
                    color="#34c759"
                    title={obResult.project.name}
                    description="Proyecto inicial activo"
                    onPress={() => ui.open({ kind: "project", id: obResult.project!.id })}
                    right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                  />
                ) : null,
                <NgRow
                  key="cust"
                  icon="persons"
                  title={obResult.customer.company || obResult.customer.name}
                  description="Ver ficha del cliente"
                  onPress={() => ui.open({ kind: "customer", id: obResult.customer.id })}
                  right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                />,
              ].filter(Boolean)}
            </NgList>
          </>
        ) : (
          <>
            <FormCard title="Portal del cliente" icon="globe">
              <SwitchRow
                label={linkedPortal ? `Usar portal «${linkedPortal.client.name}»` : "Crear portal en Supabase"}
                description={
                  linkedPortal
                    ? "Ya existe un portal vinculado a este cliente."
                    : "Espacio privado con avances, calendario, entregas y chat."
                }
                value={obCreatePortal}
                onChange={setObCreatePortal}
              />
              {obCreatePortal && !linkedPortal ? (
                <>
                  <FieldBox
                    label="Nombre en el portal"
                    value={obPortalName}
                    onChangeText={setObPortalName}
                    placeholder="Nombre de la empresa o proyecto"
                    maxLength={120}
                  />
                  <View className="gap-1.5">
                    <Text className="text-[12px] font-semibold text-muted">Color del portal</Text>
                    <View className="flex-row flex-wrap gap-2">
                      {ONBOARDING_ACCENTS.map((hex) => {
                        const on = obPortalAccent.toLowerCase() === hex.toLowerCase();
                        return (
                          <ScalePressable
                            key={hex}
                            onPress={() => setObPortalAccent(hex)}
                            scaleTo={0.9}
                            accessibilityLabel={`Color ${hex}`}
                            style={{
                              backgroundColor: hex,
                              borderWidth: on ? 3 : 0,
                              borderColor: "#ffffff",
                            }}
                            className="h-8 w-8 items-center justify-center rounded-full"
                          >
                            {on ? <PortalIcon name="check" size={13} color="#ffffff" /> : null}
                          </ScalePressable>
                        );
                      })}
                    </View>
                  </View>
                  <ChipGroup
                    label="Permisos iniciales"
                    options={ONBOARDING_PRESETS.map((p) => ({ id: p.id, label: p.label }))}
                    value={obPortalPreset}
                    onChange={(v) => setObPortalPreset(v as OnboardingPresetId)}
                  />
                  <FieldBox
                    label="Texto de bienvenida"
                    value={obWelcome}
                    onChangeText={setObWelcome}
                    multiline
                    maxLength={500}
                  />
                </>
              ) : null}
            </FormCard>

            <FormCard title="Proyecto y propuesta" icon="briefcase">
              <SwitchRow
                label="Crear proyecto inicial"
                description="Con etapas estándar y sincronizado al portal."
                value={obCreateProject}
                onChange={setObCreateProject}
              />
              {obCreateProject ? (
                <FieldBox
                  label="Nombre del proyecto"
                  value={obProjectName}
                  onChangeText={setObProjectName}
                  placeholder="Sitio web, gestión de redes…"
                  maxLength={140}
                />
              ) : null}
              <SwitchRow
                label="Preparar propuesta borrador"
                description={
                  value
                    ? `Precargada por ${ngMoney(value, l.currency || base)}.`
                    : "Lista para completar precios y enviar."
                }
                value={obCreateProposal}
                onChange={setObCreateProposal}
              />
              {obCreateProposal ? (
                <ChipGroup
                  label="Plantilla de propuesta"
                  options={Object.entries(PROPOSAL_TEMPLATES).map(([k, t]) => ({
                    id: k,
                    label: t.label,
                  }))}
                  value={obProposalTpl}
                  onChange={(v) => setObProposalTpl(String(v))}
                />
              ) : null}
            </FormCard>

            {obCreatePortal ? (
              <FormCard title="Acceso e invitación" icon="key">
                <SwitchRow
                  label="Invitar cliente al portal"
                  description="Crea cuenta de dueño (owner), contraseña y enlace directo."
                  value={obInvite}
                  onChange={setObInvite}
                />
                {obInvite ? (
                  <>
                    <FieldBox
                      label="Correo del cliente"
                      value={obEmail}
                      onChangeText={setObEmail}
                      placeholder="cliente@empresa.com"
                      keyboardType="email-address"
                      autoCapitalize="none"
                      maxLength={160}
                    />
                    <FieldBox
                      label="Nombre del contacto"
                      value={obContactName}
                      onChangeText={setObContactName}
                      placeholder="Nombre y apellido"
                      maxLength={120}
                    />
                  </>
                ) : null}
                <SwitchRow
                  label="Mensaje de bienvenida en el chat"
                  description="Publica el primer saludo en el canal directo del portal."
                  value={obWelcomeChat}
                  onChange={setObWelcomeChat}
                />
              </FormCard>
            ) : null}
          </>
        )}
      </Hoja>
    );
  }

  return (
    <Hoja
      open
      onClose={close}
      eyebrow={stored ? `Lead · ${meta.label}` : "Nuevo lead"}
      title={l.name.trim() || l.company?.trim() || "Nuevo lead"}
      subtitle={[
        l.name.trim() && l.company ? l.company : "",
        open ? `${probOf(l)} % de cerrarlo` : meta.label,
        value ? ngMoney(value, l.currency || base) : "",
      ]
        .filter(Boolean)
        .join(" · ")}
      footer={
        <View className="w-full flex-row items-center gap-2">
          {stored ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar lead"
              onPress={() =>
                confirmAction({
                  title: "Eliminar lead",
                  message: `¿Eliminar a ${leadName(l)} de tus leads?${customer ? " El cliente se queda." : ""}`,
                  onConfirm: () => {
                    setDeleted(true);
                    remove("leads", l.id);
                    toast.show({ label: "Lead eliminado.", variant: "default" });
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          {customer ? (
            <PillButton
              label="Ver cliente"
              icon="persons"
              size="sm"
              variant="secondary"
              onPress={() => {
                if (dirty) save(false);
                ui.open({ kind: "customer", id: customer.id });
              }}
            />
          ) : stored || !isBlankLead(l) ? (
            <PillButton label="Pasar a cliente" icon="persons" size="sm" variant="secondary" onPress={() => void toCustomer()} />
          ) : null}
          <View className="flex-1" />
          <PillButton
            label={stored ? "Guardar" : "Crear lead"}
            icon="check"
            size="sm"
            disabled={stored ? !dirty : false}
            onPress={() => save(true)}
          />
        </View>
      }
    >
      {/* Etapa y lo que toca hacer. */}
      <StatusStepper
        // Con otros pasos vuelve a empezar (y a centrar la etapa), sin quedarse desplazado.
        key={stepIds.join(",")}
        label="Etapa"
        steps={stepIds.map((s) => ({ id: s, label: LEAD_STAGES[s].label, color: LEAD_STAGES[s].color }))}
        value={losing ? "lost" : l.stage}
        onChange={setStage}
        scrollable
        compact
      />

      {losing ? (
        <FormCard title={`¿Por qué se perdió ${leadName(l)}?`} icon="circle-xmark">
          <ChipGroup
            options={LOST_REASONS.map((r) => ({ id: r, label: r }))}
            value={reason}
            onChange={(v) => setReason(String(v))}
          />
          {reason === "Otro" ? (
            <FieldBox value={otherReason} onChangeText={setOtherReason} placeholder="Cuéntalo en pocas palabras" maxLength={120} />
          ) : null}
          <View className="flex-row gap-2">
            <PillButton label="Cancelar" size="sm" variant="ghost" className="flex-1" onPress={() => setLosing(false)} />
            <PillButton label="Marcar como perdido" icon="circle-xmark" size="sm" variant="danger" className="flex-1" onPress={confirmLost} />
          </View>
        </FormCard>
      ) : null}

      {open ? (
        <FormCard
          title="Siguiente paso"
          icon="clock"
          badge={
            l.nextAt ? (
              <Tone
                label={followTone(l, today) === "late" ? `Con retraso · ${followText(l.nextAt, today)}` : followText(l.nextAt, today)}
                tone={followTone(l, today) === "late" ? "danger" : followTone(l, today) === "today" ? "warning" : "default"}
              />
            ) : (
              <Tone label="Sin fecha" tone="default" />
            )
          }
        >
          <FieldBox
            value={l.nextNote || ""}
            onChangeText={(v) => edit({ ...l, nextNote: v })}
            placeholder="Escribirle, llamar, mandar la propuesta…"
            maxLength={160}
          />
          <DateField
            label="Cuándo"
            value={l.nextAt || ""}
            onChange={(iso) => act({ ...l, nextAt: iso })}
            presets={nextPresets(today)}
            allowEmpty
          />
          {l.nextAt ? (
            <PillButton
              label="Hecho"
              icon="check"
              size="sm"
              variant="secondary"
              onPress={() => {
                act(completeNextStep(l, today));
                toast.show({ label: "Anotado. El próximo seguimiento queda en 3 días.", variant: "success" });
              }}
            />
          ) : null}
        </FormCard>
      ) : (
        <View
          style={{ backgroundColor: hexWithAlpha(meta.color, 0.1), borderColor: hexWithAlpha(meta.color, 0.3) }}
          className="flex-row items-center gap-3 rounded-[20px] border p-3.5"
        >
          <View style={{ backgroundColor: hexWithAlpha(meta.color, 0.18) }} className="h-10 w-10 items-center justify-center rounded-2xl">
            <PortalIcon name={l.stage === "won" ? "cup" : "circle-xmark"} size={18} color={meta.color} />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[14px] font-bold text-foreground">
              {l.stage === "won"
                ? `Ganado${l.wonAt ? ` el ${formatShortDate(localDay(l.wonAt))}` : ""}`
                : `Perdido${l.lostAt ? ` el ${formatShortDate(localDay(l.lostAt))}` : ""}`}
            </Text>
            <Text className="text-[12px] text-muted">
              {l.stage === "won"
                ? linkedPortal
                  ? `Cliente y portal «${linkedPortal.client.name}» activos.`
                  : customer
                    ? "Ya es cliente. Activa su portal e invitación en 1 toque."
                    : "Activa cliente, portal, proyecto y propuesta en 1 toque."
                : l.lostReason || "Sin motivo"}
            </Text>
          </View>
          {l.stage === "won" ? (
            <PillButton
              label={linkedPortal ? "Onboarding" : "Activar todo"}
              icon="rocket"
              size="sm"
              variant={linkedPortal ? "secondary" : "primary"}
              onPress={() => openOnboarding(l)}
            />
          ) : l.stage === "lost" ? (
            <PillButton
              label="Reabrir"
              icon="arrow-rotate-right"
              size="sm"
              variant="secondary"
              onPress={() => {
                act(applyStage(l, (l.lostFrom as NgLeadStage) || "new"));
                toast.show({ label: `${leadName(l)} vuelve al embudo. Toca escribirle hoy.`, variant: "success" });
              }}
            />
          ) : null}
        </View>
      )}

      {/* Quién es. */}
      <FieldBox
        label="Nombre"
        value={l.name}
        onChangeText={(v) => edit({ ...l, name: v.replace(/\n/g, " ") })}
        placeholder="Nombre del lead"
        maxLength={120}
        error={err || undefined}
        autoFocus={!existing}
      />
      <FieldBox
        label="Empresa"
        value={l.company || ""}
        onChangeText={(v) => edit({ ...l, company: v })}
        placeholder="Opcional"
        maxLength={120}
      />
      <View className="flex-row gap-2">
        <View className="flex-1">
          <FieldBox
            label="Teléfono o WhatsApp"
            value={l.phone || ""}
            onChangeText={(v) => edit({ ...l, phone: v })}
            keyboardType="phone-pad"
            maxLength={60}
          />
        </View>
        <View className="flex-1">
          <FieldBox
            label="Correo"
            value={l.email || ""}
            onChangeText={(v) => edit({ ...l, email: v })}
            keyboardType="email-address"
            autoCapitalize="none"
            maxLength={160}
          />
        </View>
      </View>
      {digits || l.email?.trim() ? (
        <View className="flex-row gap-2">
          {digits ? (
            <PillButton label="WhatsApp" icon="logo-whatsapp" size="sm" variant="secondary" className="flex-1" onPress={() => void contact("whatsapp")} />
          ) : null}
          {digits ? (
            <PillButton label="Llamar" icon="handset" size="sm" variant="secondary" className="flex-1" onPress={() => void contact("call")} />
          ) : null}
          {l.email?.trim() ? (
            <PillButton label="Correo" icon="envelope" size="sm" variant="secondary" className="flex-1" onPress={() => void contact("email")} />
          ) : null}
        </View>
      ) : null}
      <FieldBox
        label="Qué le interesa"
        value={l.interest || ""}
        onChangeText={(v) => edit({ ...l, interest: v })}
        placeholder="Una app para su negocio, una web…"
        maxLength={200}
      />

      {/* Registrar un contacto a mano. */}
      <FormCard title="Registrar contacto" icon="comment">
        <ChipGroup
          options={Object.entries(LEAD_ACTIVITIES).map(([key, a]) => ({ id: key, label: a.label, icon: a.icon }))}
          value={contactType}
          onChange={(v) => setContactType(String(v))}
        />
        <FieldBox
          value={contactText}
          onChangeText={setContactText}
          placeholder="Qué hablaron, qué quedó pendiente…"
          multiline
          maxLength={2000}
        />
        <PillButton
          label="Registrar"
          icon="check"
          size="sm"
          onPress={() => {
            act(registerContact(l, contactType, contactText));
            setContactText("");
            toast.show({ label: "Anotado en el historial.", variant: "success" });
          }}
        />
      </FormCard>

      {/* De dónde vino. */}
      <FormCard title="De dónde vino" icon="funnel">
        <DropdownSelect
          label="Fuente"
          options={Object.entries(LEAD_SOURCES).map(([key, s]) => ({ id: key, label: s.label, icon: s.icon, color: s.color }))}
          value={l.source || "other"}
          onChange={(v) => edit({ ...l, source: v })}
        />
        {brandOptions.length ? (
          <DropdownSelect
            label="Marca"
            placeholder="Sin marca"
            options={brandOptions}
            value={l.brandId || ""}
            allowEmpty
            emptyLabel="Sin marca"
            onChange={(v) => {
              const keepCampaign = (data.campaigns || []).some((c) => c.id === l.campaignId && (!c.brandId || !v || c.brandId === v));
              const keepPost = (data.posts || []).some((p) => p.id === l.postId && (!v || p.brandId === v));
              edit({ ...l, brandId: v, campaignId: keepCampaign ? l.campaignId : "", postId: keepPost ? l.postId : "" });
            }}
          />
        ) : null}
        {campaignOptions.length ? (
          <DropdownSelect
            label="Campaña"
            placeholder="Sin campaña"
            options={campaignOptions}
            value={l.campaignId || ""}
            allowEmpty
            emptyLabel="Sin campaña"
            onChange={(v) => edit({ ...l, campaignId: v })}
          />
        ) : null}
        {postOptions.length ? (
          <DropdownSelect
            label="Publicación"
            placeholder="Ninguna en concreto"
            options={postOptions}
            value={l.postId || ""}
            allowEmpty
            emptyLabel="Ninguna en concreto"
            onChange={(v) => {
              const post = (data.posts || []).find((p) => p.id === v);
              edit({ ...l, postId: v, campaignId: post?.campaignId && !l.campaignId ? post.campaignId : l.campaignId });
            }}
          />
        ) : null}
      </FormCard>

      {/* Lo que vale. */}
      <FormCard title="Valor" icon="circle-dollar">
        <View className="flex-row gap-2">
          <View className="flex-[1.4]">
            <FieldBox
              label="Valor estimado"
              value={valueText}
              onChangeText={(v) => {
                setValueText(v);
                edit({ ...l, value: round2(parseAmount(v)) });
              }}
              keyboardType="decimal-pad"
              placeholder="0,00"
            />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Probabilidad (%)"
              value={probText}
              onChangeText={(v) => {
                const clean = v.replace(/[^\d]/g, "").slice(0, 3);
                setProbText(clean);
                edit({ ...l, probability: clean ? Math.max(0, Math.min(100, Number(clean))) : null });
              }}
              keyboardType="number-pad"
              placeholder={String(meta.prob)}
              hint="Vacía, la de su etapa."
            />
          </View>
        </View>
        <ChipGroup
          label="Moneda"
          options={NG_CURRENCY_CODES.map((c) => ({ id: c, label: c }))}
          value={l.currency || base}
          onChange={(v) => edit({ ...l, currency: String(v) })}
        />
        <FieldBox
          label="Notas"
          value={l.notes || ""}
          onChangeText={(v) => edit({ ...l, notes: v })}
          placeholder="Lo que necesita, presupuesto, cómo prefiere que le escriban…"
          multiline
          maxLength={6000}
        />
      </FormCard>

      {/* Propuestas y documentos. */}
      <FormCard title={`Propuestas y documentos${docs.length ? ` · ${docs.length}` : ""}`} icon="file-text">
        {docs.length ? (
          <NgList>
            {docs.slice(0, 8).map((d) => {
              const st = docStatus(d, undefined, data.pub?.[d.id]);
              const dm = NG_DOC_STATUS[st] || { label: st, tone: "default" as const };
              return (
                <NgRow
                  key={d.id}
                  icon={d.type === "invoice" ? "file-dollar" : "file-text"}
                  color={DOC_TYPE_COLOR[d.type]}
                  title={`${DOC_WORD[d.type] || "Documento"} ${d.number || "borrador"}`}
                  description={[d.type === "proposal" ? d.title : "", d.issueDate ? formatShortDate(d.issueDate) : ""].filter(Boolean).join(" · ")}
                  onPress={() => {
                    if (dirty) save(false);
                    ui.open({ kind: "doc", id: d.id });
                  }}
                  right={<NgAmount value={docTotals(d).total} currency={d.currency || base} />}
                  rightSub={dm.label}
                />
              );
            })}
          </NgList>
        ) : (
          <Text className="text-[12px] leading-[17px] text-muted">
            Prepárale una propuesta o una cotización: se crea a su nombre, pasa a tus clientes y el lead queda en «Propuesta».
          </Text>
        )}
        <View className="flex-row gap-2">
          <PillButton label="Propuesta" icon="paper-plane" size="sm" variant="secondary" className="flex-1" onPress={() => prepare("proposal")} />
          <PillButton label="Cotización" icon="file-text" size="sm" variant="secondary" className="flex-1" onPress={() => prepare("quote")} />
        </View>
      </FormCard>

      {/* Historial. */}
      <FormCard title="Historial" icon="list-timeline" badge={<Text className="text-[11px] text-muted">Desde el {formatShortDate(createdDay(l))}</Text>}>
        {history.length ? (
          history.slice(0, 40).map((a) => {
            const info: { label: string; icon: PortalIconName } =
              a.type === "stage" ? { label: "Etapa", icon: "funnel" } : LEAD_ACTIVITIES[a.type] || LEAD_ACTIVITIES.note;
            return (
              <Animated.View key={a.id} className="flex-row items-start gap-2.5">
                <View
                  style={{ backgroundColor: hexWithAlpha(a.type === "stage" ? accent : muted, 0.14) }}
                  className="mt-0.5 h-7 w-7 items-center justify-center rounded-full"
                >
                  <PortalIcon name={info.icon} size={12} color={a.type === "stage" ? accent : muted} />
                </View>
                <View className="min-w-0 flex-1">
                  <Text className="text-[13px] leading-[18px] text-foreground">{a.text}</Text>
                  <Text className="text-[10.5px] text-muted">
                    {info.label} · {stampText(a.at)}
                  </Text>
                </View>
                {a.type !== "stage" ? (
                  <ScalePressable
                    onPress={() => act({ ...l, activities: history.filter((x) => x.id !== a.id) })}
                    scaleTo={0.9}
                    hitSlop={6}
                    accessibilityLabel="Borrar del historial"
                    className="h-7 w-7 items-center justify-center rounded-full"
                  >
                    <PortalIcon name="xmark" size={11} color={muted} />
                  </ScalePressable>
                ) : null}
              </Animated.View>
            );
          })
        ) : (
          <Text className="text-[12px] text-muted">Aquí quedan los mensajes, llamadas y cambios de etapa.</Text>
        )}
      </FormCard>
    </Hoja>
  );
}
