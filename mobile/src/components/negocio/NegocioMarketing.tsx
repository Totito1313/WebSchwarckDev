// Marketing de Negocio en el teléfono (como negocio-marketing.js de la web): qué
// vas a publicar, cuándo y con qué marca; qué campañas tienes en marcha y qué
// resultados y leads traen. Calendario, tablero editorial, campañas, resultados,
// copias listas para pegar, el feed de cada marca y la identidad de las marcas.

import * as Clipboard from "expo-clipboard";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Image, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import { openSafeHttpUrl } from "@/lib/safe-url";

import {
  ChipGroup,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  KpiGrid,
  PillButton,
  PortalIcon,
  ScalePressable,
  Segment,
  StatusStepper,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { KpiItem } from "@/components/PortalUI";
import type { PortalIconName } from "@/components/PortalIcon";
import { CalendarMonth, DateField } from "@/components/PortalPickers";
import { useToast } from "@/components/PortalToast";
import { addDaysIso, formatFullDay, formatShortDate, todayIso } from "@/lib/format";
import {
  NG_CURRENCY_CODES,
  NG_PERIODS,
  PREV_TEXT,
  amountText,
  change,
  ngMoney,
  ngMoneyShort,
  parseAmount,
  round2,
} from "@/lib/negocio-calc";
import type { NgPeriod } from "@/lib/negocio-calc";
import { brandColor, leadName, stageOf } from "@/lib/negocio-leads";
import { AD_STATUS, OBJECTIVES, adTotals, adsOf, cleanLink, withAd, withoutAd } from "@/lib/negocio-ajustes";
import type { NgAd } from "@/lib/negocio-ajustes";
import { isSvgFile, isVideoFile, useStorageUrl } from "@/lib/negocio-media";
import { genCrmId, storageUri } from "@/lib/negocio-storage";
import {
  CAMPAIGN_COLORS,
  CAMPAIGN_ORDER,
  CAMPAIGN_STATUS,
  COPY_TEMPLATES,
  COVER_COLORS,
  FORMATS,
  FORMAT_ORDER,
  METRICS,
  POST_CATEGORIES,
  POST_STATUS,
  ROLES,
  ROLE_ORDER,
  STATUS_ORDER,
  addTags,
  bigNum,
  brandById,
  brandStats,
  byDate,
  campaignById,
  campaignOn,
  campaignStats,
  campaignStatusOf,
  copyPosts,
  copyTemplate,
  countTags,
  dayExtras,
  detachBrand,
  detachCampaign,
  duplicatePost,
  engagement,
  feedPosts,
  formatOf,
  hasMetrics,
  hashtagSets,
  igText,
  leadsOfPost,
  markPublished,
  marketingResults,
  newBrand,
  newCampaign,
  newPost,
  nextPostStatus,
  pctText,
  pillarsOf,
  postStatusOf,
  postTitle,
  postsOf,
  roleMix,
  roleOf,
  sortedBrands,
  sortedCampaigns,
  toFacebook,
} from "@/lib/negocio-marketing";
import type { CopyScope, DayExtra, DayExtraKind, PostFilter } from "@/lib/negocio-marketing";
import { useNegocio } from "@/lib/negocio-store";
import type {
  NgBrand,
  NgCampaign,
  NgCampaignStatus,
  NgData,
  NgPost,
  NgPostFormat,
  NgPostMetrics,
  NgPostRole,
  NgPostStatus,
} from "@/lib/negocio-types";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";
import { CompartirHoja } from "@/components/Compartir";
import type { PiezaCompartida } from "@/lib/compartir";
import { piezaDeNegocio } from "@/lib/compartir-piezas";

import { BrandMark } from "./NegocioLeads";
import { NgBlockTitle, NgList, NgMediaStrip, NgPills, NgRow, useNgUi } from "./NegocioKit";
import type { NgMediaItem } from "./NegocioKit";

const HEX_RE = /^#[0-9a-f]{6}$/i;

// ── Piezas ──

/** Las imágenes y los vídeos de una publicación, con su portada marcada. */
function postMedia(p: NgPost): NgMediaItem[] {
  const items: NgMediaItem[] = (p.media || []).map((m) => ({ id: m.id, url: storageUri(m), type: m.type, name: m.name, main: storageUri(m) === p.assetUrl }));
  if (p.assetUrl && !items.some((x) => x.main)) items.unshift({ id: "portada", url: p.assetUrl, label: "Portada", main: true });
  return items;
}

/** El logo y las imágenes de una marca. */
function brandMedia(b: NgBrand): NgMediaItem[] {
  const items: NgMediaItem[] = (b.assets || []).filter((a) => a.url).map((a) => ({ id: a.id, url: a.url, label: a.title || "Imagen" }));
  if (typeof b.logo === "string" && b.logo) items.unshift({ id: "logo", url: b.logo, label: "Logo", main: true });
  return items;
}

/** Portada de una publicación: su imagen si la tiene; si no, su color (o el de la marca) con el icono del formato. */
function Cover({
  post,
  brand,
  size = 38,
  radius = 12,
}: {
  post: NgPost;
  brand?: NgBrand;
  size?: number;
  radius?: number;
}): JSX.Element {
  const c = post.color || brandColor(brand);
  const cover = typeof post.assetUrl === "string" ? post.assetUrl : "";
  const ref = (post.media || []).find((m) => storageUri(m) === cover);
  const video = !!cover && isVideoFile(ref?.type, cover);
  const uri = useStorageUrl(cover && !video && !isSvgFile(cover) ? cover : null);
  const [broken, setBroken] = useState(false);
  if (uri && !broken) {
    return <Image source={{ uri }} onError={() => setBroken(true)} resizeMode="cover" accessibilityLabel={post.title || "Portada"} style={{ width: size, height: size, borderRadius: radius, backgroundColor: c }} />;
  }
  return (
    <View
      style={{ width: size, height: size, borderRadius: radius, backgroundColor: c }}
      className="items-center justify-center"
    >
      <PortalIcon name={video ? "play" : formatOf(post).icon} size={size * 0.42} color="#ffffff" />
    </View>
  );
}

/** Pastilla de color con texto (estado, papel en el embudo, formato). */
function SoftChip({ label, color, icon }: { label: string; color: string; icon?: PortalIconName }): JSX.Element {
  return (
    <View style={{ backgroundColor: hexWithAlpha(color, 0.13) }} className="flex-row items-center gap-1 rounded-full px-2 py-0.5">
      {icon ? <PortalIcon name={icon} size={11} color={color} /> : <View style={{ backgroundColor: color }} className="h-1.5 w-1.5 rounded-full" />}
      <Text style={{ color }} className="text-[11px] font-semibold">
        {label}
      </Text>
    </View>
  );
}

function Swatches({
  colors,
  value,
  onChange,
  label,
}: {
  colors: string[];
  value?: string;
  onChange: (c: string) => void;
  label: string;
}): JSX.Element {
  const fg = useThemeColor("foreground");
  return (
    <View className="gap-1.5">
      <Text className="text-[12px] font-semibold text-foreground">{label}</Text>
      <View className="flex-row flex-wrap gap-2">
        {colors.map((c) => {
          const on = value === c;
          return (
            <ScalePressable
              key={c}
              onPress={() => {
                void hapticTap();
                onChange(c);
              }}
              scaleTo={0.9}
              accessibilityLabel={`Color ${c}${on ? ", elegido" : ""}`}
              style={{ borderColor: on ? fg : "transparent" }}
              className="h-9 w-9 items-center justify-center rounded-full border-2"
            >
              <View
                style={{ backgroundColor: c, borderColor: hexWithAlpha(fg, 0.16) }}
                className="h-7 w-7 items-center justify-center rounded-full border"
              >
                {on ? <PortalIcon name="check" size={12} color="#ffffff" /> : null}
              </View>
            </ScalePressable>
          );
        })}
      </View>
    </View>
  );
}

/** Barras horizontales: cada fila con su proporción, su cifra y una nota. */
function RatioBars({
  rows,
}: {
  rows: { key: string; label: string; color: string; icon?: PortalIconName; ratio: number; value: string; note?: string }[];
}): JSX.Element {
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
              {r.value}
            </Text>
            {r.note ? <Text className="w-[78px] text-right text-[11px] text-muted">{r.note}</Text> : null}
          </View>
          <View className="h-2 overflow-hidden rounded-full bg-default">
            <View
              style={{ width: `${r.ratio > 0 ? Math.max(3, Math.min(100, r.ratio * 100)) : 0}%`, backgroundColor: r.color }}
              className="h-2 rounded-full"
            />
          </View>
        </View>
      ))}
    </View>
  );
}

function ProgressRow({ label, value, ratio, color }: { label: string; value: string; ratio: number; color: string }): JSX.Element {
  return (
    <View className="gap-1">
      <View className="flex-row items-center justify-between">
        <Text className="text-[11.5px] text-muted">{label}</Text>
        <Text className="text-[12px] font-bold text-foreground" style={{ fontVariant: ["tabular-nums"] }}>
          {value}
        </Text>
      </View>
      <View className="h-1.5 overflow-hidden rounded-full bg-default">
        <View style={{ width: `${Math.max(0, Math.min(100, ratio * 100))}%`, backgroundColor: color }} className="h-1.5 rounded-full" />
      </View>
    </View>
  );
}

const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

async function copyOut(text: string, what: string, show: (label: string, ok: boolean) => void): Promise<void> {
  if (!text.trim()) {
    show(`No hay ${what.toLowerCase()} que copiar.`, false);
    return;
  }
  try {
    await Clipboard.setStringAsync(text);
    void hapticSuccess();
    show(`${what} copiado.`, true);
  } catch {
    show("No se pudo copiar.", false);
  }
}

function PostRow({ post, data, showDate = false }: { post: NgPost; data: NgData; showDate?: boolean }): JSX.Element {
  const ui = useNgUi();
  const brand = brandById(data, post.brandId);
  const st = postStatusOf(post);
  const leads = leadsOfPost(data, post).length;
  return (
    <NgRow
      prefix={<Cover post={post} brand={brand} />}
      title={postTitle(post)}
      description={[showDate && post.date ? formatShortDate(post.date) : "", post.time, brand?.name, formatOf(post).label]
        .filter(Boolean)
        .join(" · ")}
      onPress={() => ui.open({ kind: "post", id: post.id })}
      right={
        <Text style={{ color: st.color }} className="text-[12px] font-bold">
          {st.label}
        </Text>
      }
      rightSub={leads ? plural(leads, "lead", "leads") : roleOf(post)?.label}
    />
  );
}

const EXTRA_META: Record<DayExtraKind, { icon: PortalIconName; color: string; sub: string }> = {
  task: { icon: "list-check", color: "#8e5bd6", sub: "Tarea que vence" },
  invoice: { icon: "file-dollar", color: "#ff9800", sub: "Cobro pendiente" },
  lead: { icon: "funnel", color: "#00b8d4", sub: "Seguimiento de lead" },
};

function ExtraRow({ extra }: { extra: DayExtra }): JSX.Element {
  const ui = useNgUi();
  const meta = EXTRA_META[extra.kind];
  return (
    <NgRow
      icon={meta.icon}
      color={meta.color}
      title={extra.label}
      description={meta.sub}
      onPress={() =>
        ui.open(
          extra.kind === "task"
            ? { kind: "task", id: extra.id }
            : extra.kind === "invoice"
              ? { kind: "doc", id: extra.id }
              : { kind: "lead", id: extra.id },
        )
      }
    />
  );
}

// ── La sección ──

type MkView = "calendario" | "tablero" | "campanas" | "resultados" | "copias" | "feed" | "marcas";

const VIEWS: { id: MkView; label: string }[] = [
  { id: "calendario", label: "Calendario" },
  { id: "tablero", label: "Tablero" },
  { id: "campanas", label: "Campañas" },
  { id: "resultados", label: "Resultados" },
  { id: "copias", label: "Copias" },
  { id: "feed", label: "Feed" },
  { id: "marcas", label: "Marcas" },
];

export function MarketingSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const today = todayIso();
  const brands = useMemo(() => sortedBrands(data), [data]);
  const [view, setView] = useState<MkView>("calendario");
  const [brand, setBrand] = useState("all");
  const [role, setRole] = useState("all");
  const [period, setPeriod] = useState<NgPeriod>("30d");
  const [scope, setScope] = useState<CopyScope>("upcoming");
  const [drafts, setDrafts] = useState(true);
  const [ym, setYm] = useState(today.slice(0, 7));
  const [day, setDay] = useState(today);
  const [extras, setExtras] = useState<string[]>(["task", "invoice", "lead"]);

  // Una marca que ya no existe deja de filtrar.
  const brandOk = brand === "all" || brands.some((b) => b.id === brand) ? brand : "all";
  const filter: PostFilter = { brand: brandOk, role, status: "all" };
  const start = brandOk !== "all" ? { brandId: brandOk } : {};

  const action =
    view === "campanas"
      ? { label: "Nueva campaña", icon: "rocket" as PortalIconName, run: () => ui.open({ kind: "campaign", ...start }) }
      : view === "marcas"
        ? { label: "Nueva marca", icon: "palette" as PortalIconName, run: () => ui.open({ kind: "brand" }) }
        : {
            label: "Nueva publicación",
            icon: "plus" as PortalIconName,
            run: () => ui.open({ kind: "post", ...start, ...(view === "calendario" ? { date: day } : null) }),
          };

  if (!brands.length) {
    return (
      <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
        <Widget>
          <EmptyCard
            icon="megaphone"
            title="Empieza por una marca"
            description="Cada publicación y cada campaña pertenecen a una marca: su tono, sus colores, sus pilares y sus hashtags."
            action={<PillButton label="Nueva marca" icon="plus" size="sm" onPress={() => ui.open({ kind: "brand" })} />}
          />
        </Widget>
      </Animated.View>
    );
  }

  const feedBrand = brandOk !== "all" ? brandOk : brands[0].id;
  const showRole = view === "calendario" || view === "tablero" || view === "copias";

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <PillButton label={action.label} icon={action.icon} onPress={action.run} />
      <Segment items={VIEWS} value={view} onChange={(v) => setView(v as MkView)} scrollable />

      {view !== "marcas" ? (
        <View className="flex-row gap-2">
          <View className="min-w-0 flex-1">
            <DropdownSelect
              label="Marca"
              options={brands.map((b) => ({ id: b.id, label: b.name, color: brandColor(b) }))}
              value={view === "feed" ? feedBrand : brandOk === "all" ? "" : brandOk}
              allowEmpty={view !== "feed"}
              emptyLabel="Todas"
              placeholder="Todas"
              onChange={(v) => setBrand(v || "all")}
            />
          </View>
          {showRole ? (
            <View className="min-w-0 flex-1">
              <DropdownSelect
                label="Embudo"
                options={ROLE_ORDER.map((k) => ({ id: k, label: `${ROLES[k].label} (${ROLES[k].code})`, color: ROLES[k].color }))}
                value={role === "all" ? "" : role}
                allowEmpty
                emptyLabel="Todo el embudo"
                placeholder="Todo el embudo"
                onChange={(v) => setRole(v || "all")}
              />
            </View>
          ) : null}
        </View>
      ) : null}

      {view === "calendario" ? (
        <CalendarView
          data={data}
          filter={filter}
          ym={ym}
          onYm={setYm}
          day={day}
          onDay={(d) => {
            setDay(d);
            if (d.slice(0, 7) !== ym) setYm(d.slice(0, 7));
          }}
          extras={extras}
          onExtras={setExtras}
        />
      ) : view === "tablero" ? (
        <BoardView data={data} filter={filter} />
      ) : view === "campanas" ? (
        <CampaignsView data={data} brand={brandOk} />
      ) : view === "resultados" ? (
        <ResultsView data={data} brand={brandOk} period={period} onPeriod={setPeriod} />
      ) : view === "copias" ? (
        <CopiesView data={data} filter={filter} scope={scope} onScope={setScope} />
      ) : view === "feed" ? (
        <FeedView data={data} brandId={feedBrand} drafts={drafts} onDrafts={setDrafts} />
      ) : (
        <BrandsView data={data} />
      )}
    </Animated.View>
  );
}

// ── Calendario ──

function CalendarView({
  data,
  filter,
  ym,
  onYm,
  day,
  onDay,
  extras,
  onExtras,
}: {
  data: NgData;
  filter: PostFilter;
  ym: string;
  onYm: (ym: string) => void;
  day: string;
  onDay: (d: string) => void;
  extras: string[];
  onExtras: (v: string[]) => void;
}): JSX.Element {
  const ui = useNgUi();
  const today = todayIso();
  const posts = postsOf(data, filter).sort(byDate);
  // Un punto por publicación, con el color de su marca (como las fichas de la web).
  const dots = new Map<string, string[]>();
  for (const p of posts) {
    if (!p.date) continue;
    dots.set(p.date, [...(dots.get(p.date) || []), brandColor(brandById(data, p.brandId))]);
  }
  const dayPosts = posts.filter((p) => p.date === day);
  const dayEx = dayExtras(data, day, {
    task: extras.includes("task"),
    invoice: extras.includes("invoice"),
    lead: extras.includes("lead"),
  });
  const camps = (data.campaigns || []).filter((c) => campaignOn(c, day) && (filter.brand === "all" || c.brandId === filter.brand));
  const upcoming = posts.filter((p) => (p.date || "") > day && (p.date || "") <= addDaysIso(day, 7) && p.status !== "publicado");
  const start = filter.brand !== "all" ? { brandId: filter.brand } : {};

  return (
    <View className="gap-3.5">
      <Widget bodyClassName="p-2">
        <View className="p-1.5">
          <CalendarMonth viewYm={ym} onViewYmChange={onYm} value={day} onPickDay={onDay} dots={dots} />
        </View>
      </Widget>
      <ChipGroup
        options={[
          { id: "task", label: "Tareas", icon: "list-check" },
          { id: "invoice", label: "Cobros", icon: "file-dollar" },
          { id: "lead", label: "Seguimientos", icon: "funnel" },
        ]}
        value={extras}
        onChange={(v) => onExtras(Array.isArray(v) ? v : [v])}
        multiple
        allowEmpty
      />

      <View className="gap-2">
        <NgBlockTitle
          title={day === today ? "Hoy" : formatFullDay(day)}
          hint={
            dayPosts.length || dayEx.length
              ? [dayPosts.length ? plural(dayPosts.length, "publicación", "publicaciones") : "", dayEx.length ? plural(dayEx.length, "pendiente", "pendientes") : ""]
                  .filter(Boolean)
                  .join(" · ")
              : "Nada programado"
          }
          action={
            <View className="flex-row gap-1.5">
              {day !== today ? <PillButton label="Hoy" size="sm" variant="ghost" onPress={() => onDay(today)} /> : null}
              <PillButton label="Publicación" icon="plus" size="sm" variant="secondary" onPress={() => ui.open({ kind: "post", date: day, ...start })} />
            </View>
          }
        />
        {camps.length ? (
          <View className="flex-row flex-wrap gap-1.5 px-1">
            {camps.map((c) => (
              <ScalePressable
                key={c.id}
                onPress={() => {
                  void hapticTap();
                  ui.open({ kind: "campaign", id: c.id });
                }}
                scaleTo={0.95}
                accessibilityLabel={`Campaña ${c.name}`}
              >
                <SoftChip label={c.name} color={c.color || "#387aff"} icon="rocket" />
              </ScalePressable>
            ))}
          </View>
        ) : null}
        {dayPosts.length || dayEx.length ? (
          <NgList>
            {[
              ...dayPosts.map((p) => <PostRow key={p.id} post={p} data={data} />),
              ...dayEx.map((x) => <ExtraRow key={`${x.kind}-${x.id}`} extra={x} />),
            ]}
          </NgList>
        ) : (
          <Widget>
            <EmptyCard icon="calendar" title="Día libre" description="Toca «Publicación» para programar una aquí." />
          </Widget>
        )}
      </View>

      {upcoming.length ? (
        <View className="gap-2">
          <NgBlockTitle title="Los siete días siguientes" hint={plural(upcoming.length, "publicación por salir", "publicaciones por salir")} />
          <NgList>
            {upcoming.slice(0, 8).map((p) => (
              <PostRow key={p.id} post={p} data={data} showDate />
            ))}
          </NgList>
        </View>
      ) : null}
    </View>
  );
}

// ── Tablero editorial ──

function PostCard({ post, data }: { post: NgPost; data: NgData }): JSX.Element {
  const ui = useNgUi();
  const { put } = useNegocio();
  const { toast } = useToast();
  const brand = brandById(data, post.brandId);
  const next = nextPostStatus(post);
  const role = roleOf(post);
  const e = engagement(post);
  const leads = leadsOfPost(data, post).length;
  const late = post.status !== "publicado" && Boolean(post.date) && String(post.date) < todayIso();
  return (
    <Animated.View>
      <ScalePressable
        onPress={() => {
          void hapticTap();
          ui.open({ kind: "post", id: post.id });
        }}
        scaleTo={0.985}
        accessibilityLabel={`${postTitle(post)}, ${postStatusOf(post).label}`}
        style={late ? { borderColor: hexWithAlpha("#ff3b30", 0.45) } : undefined}
        className="gap-2.5 rounded-[22px] border border-border bg-surface-secondary p-3.5"
      >
        <View className="flex-row items-center gap-3">
          <Cover post={post} brand={brand} size={44} radius={14} />
          <View className="min-w-0 flex-1">
            <Text className="text-[14px] font-bold text-foreground" numberOfLines={2}>
              {postTitle(post)}
            </Text>
            <View className="mt-0.5 flex-row items-center gap-1.5">
              {brand ? <BrandMark brand={brand} size={14} /> : null}
              <Text style={late ? { color: "#ff3b30" } : undefined} className={`text-[11.5px] ${late ? "font-semibold" : "text-muted"}`} numberOfLines={1}>
                {[brand?.name || "Sin marca", post.date ? formatShortDate(post.date) : "Sin fecha", post.time].filter(Boolean).join(" · ")}
                {late ? " · atrasada" : ""}
              </Text>
            </View>
          </View>
        </View>
        <View className="flex-row flex-wrap items-center gap-1.5">
          {role ? <SoftChip label={role.label} color={role.color} /> : null}
          <SoftChip label={formatOf(post).label} color="#8a9096" icon={formatOf(post).icon} />
          {e != null ? <SoftChip label={pctText(e)} color="#e1306c" icon="heart" /> : null}
          {leads ? <SoftChip label={String(leads)} color="#00b8d4" icon="funnel" /> : null}
          <View className="flex-1" />
          {next ? (
            <ScalePressable
              onPress={() => {
                void hapticTap();
                put("posts", next === "publicado" ? markPublished(post) : { ...post, status: next });
                toast.show({ label: `«${postTitle(post)}» pasó a ${POST_STATUS[next].label}.`, variant: "success" });
              }}
              scaleTo={0.94}
              hitSlop={6}
              accessibilityLabel={`Pasar a ${POST_STATUS[next].label}`}
              style={{ backgroundColor: hexWithAlpha(POST_STATUS[next].color, 0.14) }}
              className="flex-row items-center gap-1 rounded-full px-2.5 py-1"
            >
              <Text style={{ color: POST_STATUS[next].color }} className="text-[11px] font-bold">
                {POST_STATUS[next].label}
              </Text>
              <PortalIcon name="arrow-right" size={11} color={POST_STATUS[next].color} />
            </ScalePressable>
          ) : null}
        </View>
      </ScalePressable>
    </Animated.View>
  );
}

function BoardView({ data, filter }: { data: NgData; filter: PostFilter }): JSX.Element {
  const ui = useNgUi();
  const posts = postsOf(data, filter).sort(byDate);
  const start = filter.brand !== "all" ? { brandId: filter.brand } : {};
  if (!posts.length) {
    return (
      <Widget>
        <EmptyCard
          icon="layout-columns-3"
          title={(data.posts || []).length ? "Nada con este filtro" : "Todavía no hay publicaciones"}
          description="Cada idea pasa por guion, diseño y aprobación hasta publicarse. Crea la primera y muévela de estado aquí."
          action={<PillButton label="Nueva publicación" icon="plus" size="sm" onPress={() => ui.open({ kind: "post", ...start })} />}
        />
      </Widget>
    );
  }
  const open = posts.filter((p) => p.status !== "publicado");
  return (
    <View className="gap-3.5">
      {open.length ? (
        <View className="gap-2 rounded-[22px] border border-border bg-surface-secondary p-3.5">
          <View className="h-3 flex-row gap-[3px] overflow-hidden rounded-full">
            {STATUS_ORDER.slice(0, -1).map((s) => {
              const n = open.filter((p) => (p.status || "idea") === s).length;
              return n ? <View key={s} style={{ flex: n, backgroundColor: POST_STATUS[s].color }} /> : null;
            })}
          </View>
          <View className="flex-row flex-wrap gap-x-3 gap-y-1">
            {STATUS_ORDER.slice(0, -1).map((s) => (
              <View key={s} className="flex-row items-center gap-1">
                <View style={{ backgroundColor: POST_STATUS[s].color }} className="h-2 w-2 rounded-full" />
                <Text className="text-[11px] text-muted">
                  {POST_STATUS[s].label} {open.filter((p) => (p.status || "idea") === s).length}
                </Text>
              </View>
            ))}
          </View>
        </View>
      ) : null}

      {STATUS_ORDER.map((status) => {
        const meta = POST_STATUS[status];
        const items = posts.filter((p) => (STATUS_ORDER.includes(p.status as NgPostStatus) ? p.status : "idea") === status);
        const done = status === "publicado";
        const shown = done ? [...items].sort((a, b) => byDate(b, a)).slice(0, 4) : items;
        return (
          <Animated.View key={status} className="gap-2">
            <View className="flex-row items-center gap-2 px-1">
              <View style={{ backgroundColor: meta.color }} className="h-2 w-2 rounded-full" />
              <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
                {meta.label} · {items.length}
              </Text>
              <View className="flex-1" />
              {!done ? (
                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    ui.open({ kind: "post", status, ...start });
                  }}
                  scaleTo={0.9}
                  hitSlop={8}
                  accessibilityLabel={`Nueva publicación en ${meta.label}`}
                  className="h-6 w-6 items-center justify-center rounded-full bg-default"
                >
                  <PortalIcon name="plus" size={11} color={meta.color} />
                </ScalePressable>
              ) : null}
            </View>
            {shown.length ? (
              shown.map((p) => <PostCard key={p.id} post={p} data={data} />)
            ) : (
              <Text className="px-1 text-[12px] text-muted">Ninguna en este estado.</Text>
            )}
            {items.length > shown.length ? (
              <Text className="px-1 text-[11.5px] text-muted">Y {items.length - shown.length} más en «Calendario» o «Resultados».</Text>
            ) : null}
          </Animated.View>
        );
      })}
    </View>
  );
}

// ── Campañas ──

function CampaignCard({ campaign, data }: { campaign: NgCampaign; data: NgData }): JSX.Element {
  const ui = useNgUi();
  const s = campaignStats(data, campaign);
  const brand = brandById(data, campaign.brandId);
  const st = campaignStatusOf(campaign);
  const color = campaign.color || "#387aff";
  const cur = campaign.currency || data.settings.currency || "USD";
  return (
    <Animated.View>
      <ScalePressable
        onPress={() => {
          void hapticTap();
          ui.open({ kind: "campaign", id: campaign.id });
        }}
        scaleTo={0.985}
        accessibilityLabel={`Campaña ${campaign.name}`}
        className="gap-3 rounded-[22px] border border-border bg-surface-secondary p-3.5"
      >
        <View className="flex-row items-center gap-3">
          <View style={{ backgroundColor: hexWithAlpha(color, 0.16) }} className="h-11 w-11 items-center justify-center rounded-2xl">
            <PortalIcon name="rocket" size={18} color={color} />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[14px] font-bold text-foreground" numberOfLines={1}>
              {campaign.name || "Sin nombre"}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {[
                campaign.start ? `${formatShortDate(campaign.start)} → ${campaign.end ? formatShortDate(campaign.end) : "sin final"}` : "",
                brand?.name,
              ]
                .filter(Boolean)
                .join(" · ")}
            </Text>
          </View>
          <SoftChip label={st.label} color={st.color} />
        </View>
        <View className="flex-row gap-3">
          <View className="flex-1">
            <ProgressRow
              label="Publicadas"
              value={`${s.published.length}/${s.posts.length}`}
              ratio={s.posts.length ? s.published.length / s.posts.length : 0}
              color={color}
            />
          </View>
          <View className="flex-1">
            <ProgressRow
              label="Leads"
              value={s.target ? `${s.leads.length}/${s.target}` : String(s.leads.length)}
              ratio={s.target ? s.leads.length / s.target : s.leads.length ? 1 : 0}
              color="#34c759"
            />
          </View>
        </View>
        <View className="flex-row">
          {[
            { label: "Coste por lead", value: s.cpl != null ? ngMoneyShort(s.cpl, cur) : "—", bad: false },
            { label: "Ventas", value: ngMoneyShort(s.wonValue, cur), bad: false },
            { label: "Retorno", value: s.roi != null ? `${s.roi >= 0 ? "+" : ""}${Math.round(s.roi * 100)} %` : "—", bad: s.roi != null && s.roi < 0 },
          ].map((x) => (
            <View key={x.label} className="flex-1 gap-0.5">
              <Text className="text-[10.5px] text-muted">{x.label}</Text>
              <Text style={x.bad ? { color: "#ff3b30" } : undefined} className="text-[13px] font-bold text-foreground">
                {x.value}
              </Text>
            </View>
          ))}
        </View>
      </ScalePressable>
    </Animated.View>
  );
}

function CampaignsView({ data, brand }: { data: NgData; brand: string }): JSX.Element {
  const ui = useNgUi();
  const all = sortedCampaigns(data).filter((c) => brand === "all" || c.brandId === brand);
  if (!all.length) {
    return (
      <Widget>
        <EmptyCard
          icon="rocket"
          title="Todavía no hay campañas"
          description="Crea una para un lanzamiento, una promoción o un mes de contenido, con su presupuesto y los leads que esperas."
          action={
            <PillButton
              label="Nueva campaña"
              icon="plus"
              size="sm"
              onPress={() => ui.open({ kind: "campaign", ...(brand !== "all" ? { brandId: brand } : null) })}
            />
          }
        />
      </Widget>
    );
  }
  return (
    <View className="gap-3.5">
      <Text className="px-1 text-[12px] leading-[17px] text-muted">
        Una campaña junta las publicaciones y los leads de un objetivo: así sabes cuánto costó cada lead y cuánto vendiste.
      </Text>
      {CAMPAIGN_ORDER.map((status) => {
        const items = all.filter((c) => (c.status || "planned") === status);
        if (!items.length) return null;
        return (
          <View key={status} className="gap-2">
            <View className="flex-row items-center gap-2 px-1">
              <View style={{ backgroundColor: CAMPAIGN_STATUS[status].color }} className="h-2 w-2 rounded-full" />
              <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
                {status === "active" ? "En marcha" : status === "planned" ? "Planificadas" : "Terminadas"} · {items.length}
              </Text>
            </View>
            {items.map((c) => (
              <CampaignCard key={c.id} campaign={c} data={data} />
            ))}
          </View>
        );
      })}
    </View>
  );
}

// ── Resultados ──

function ResultsView({
  data,
  brand,
  period,
  onPeriod,
}: {
  data: NgData;
  brand: string;
  period: NgPeriod;
  onPeriod: (p: NgPeriod) => void;
}): JSX.Element {
  const ui = useNgUi();
  const r = useMemo(() => marketingResults(data, period, brand), [data, period, brand]);
  const withPrev = period !== "all";
  const kpis: KpiItem[] = [
    {
      label: "Publicadas",
      value: r.published,
      delta: withPrev ? change(r.published, r.publishedBefore) : null,
      sub: r.missing ? `${r.missing} sin resultados apuntados` : PREV_TEXT[period] || "Con sus resultados",
    },
    {
      label: "Alcance",
      value: bigNum(r.reach),
      delta: withPrev ? change(r.reach, r.reachBefore) : null,
      sub: r.follows ? `${bigNum(r.follows)} seguidores nuevos` : "Personas a las que llegaste",
    },
    {
      label: "Interacción media",
      value: pctText(r.avgEng),
      sub: r.measured ? `De ${plural(r.measured, "publicación", "publicaciones")} con alcance` : "Apunta el alcance y los me gusta",
      tone: "accent",
    },
    {
      label: "Leads de redes",
      value: r.social,
      sub: `${plural(r.won, "ganado", "ganados")} de ${r.leads} en total`,
      tone: "success",
    },
  ];
  const topEng = Math.max(0.0001, ...r.roles.map((x) => x.eng || 0), ...r.formats.map((x) => x.eng || 0));
  return (
    <View className="gap-3.5">
      <NgPills items={NG_PERIODS} value={period} onChange={onPeriod} />
      <KpiGrid items={kpis} />

      <View className="gap-2">
        <NgBlockTitle title="Las que mejor funcionaron" hint="Primero las que trajeron leads; luego, por interacción." />
        {r.ranked.length ? (
          <NgList>
            {r.ranked.slice(0, 8).map(({ post, eng, leads }) => {
              const b = brandById(data, post.brandId);
              return (
                <NgRow
                  key={post.id}
                  prefix={<Cover post={post} brand={b} />}
                  title={postTitle(post)}
                  description={[b?.name, post.date ? formatShortDate(post.date) : "", formatOf(post).label].filter(Boolean).join(" · ")}
                  onPress={() => ui.open({ kind: "post", id: post.id })}
                  right={
                    <Text className="text-[12.5px] font-bold text-foreground">{leads ? plural(leads, "lead", "leads") : pctText(eng)}</Text>
                  }
                  rightSub={post.metrics?.reach ? `${bigNum(post.metrics.reach)} alcance` : "Sin alcance"}
                />
              );
            })}
          </NgList>
        ) : (
          <Widget>
            <EmptyCard icon="chart-line" title="Nada publicado en este periodo" description="Al marcar una publicación como publicada, apunta su alcance y sus me gusta para verla aquí." />
          </Widget>
        )}
      </View>

      {r.published ? (
        <Widget title="Por papel en el embudo" description="Interacción media y leads de cada tipo de publicación.">
          <View className="px-2 pb-2">
            <RatioBars
              rows={r.roles.map((x) => ({
                key: x.key,
                label: `${ROLES[x.key].label} (${x.posts})`,
                color: ROLES[x.key].color,
                ratio: x.eng ? x.eng / topEng : 0,
                value: pctText(x.eng),
                note: plural(x.leads, "lead", "leads"),
              }))}
            />
          </View>
        </Widget>
      ) : null}
      {r.formats.length ? (
        <Widget title="Por formato" description="Qué formato engancha más.">
          <View className="px-2 pb-2">
            <RatioBars
              rows={r.formats.map((x) => ({
                key: x.key,
                label: `${FORMATS[x.key].label} (${x.posts})`,
                color: "#387aff",
                icon: FORMATS[x.key].icon,
                ratio: x.eng ? x.eng / topEng : 0,
                value: pctText(x.eng),
                note: x.reach ? `${bigNum(x.reach)} alc.` : undefined,
              }))}
            />
          </View>
        </Widget>
      ) : null}
      <Text className="px-1 text-[11.5px] leading-[16px] text-muted">
        Los resultados se apuntan en cada publicación (alcance, me gusta, comentarios…). Instagram y Facebook los enseñan en sus estadísticas.
      </Text>
    </View>
  );
}

// ── Copias ──

function CopyBlock({
  icon,
  label,
  text,
  empty,
  count,
  onCopy,
}: {
  icon: PortalIconName;
  label: string;
  text: string;
  empty: string;
  count?: string;
  onCopy: () => void;
}): JSX.Element {
  const muted = useThemeColor("muted");
  return (
    <View className="gap-1.5 rounded-2xl bg-default/60 p-3">
      <View className="flex-row items-center gap-1.5">
        <PortalIcon name={icon} size={13} color={muted} />
        <Text className="text-[12px] font-semibold text-foreground">{label}</Text>
        {count ? <Text className="text-[11px] text-muted">{count}</Text> : null}
        <View className="flex-1" />
        <PillButton label="Copiar" icon="copy" size="sm" variant="secondary" disabled={!text} onPress={onCopy} />
      </View>
      <Text className={`text-[12.5px] leading-[18px] ${text ? "text-foreground" : "text-muted"}`} numberOfLines={8}>
        {text || empty}
      </Text>
    </View>
  );
}

function CopiesView({
  data,
  filter,
  scope,
  onScope,
}: {
  data: NgData;
  filter: PostFilter;
  scope: CopyScope;
  onScope: (s: CopyScope) => void;
}): JSX.Element {
  const ui = useNgUi();
  const { put } = useNegocio();
  const { toast } = useToast();
  const today = todayIso();
  const posts = copyPosts(data, filter, scope, today);
  const show = (label: string, ok: boolean) => toast.show({ label, variant: ok ? "success" : "danger" });
  return (
    <View className="gap-3.5">
      <NgPills
        items={[
          { id: "upcoming" as CopyScope, label: "Próximas", count: copyPosts(data, filter, "upcoming", today).length },
          { id: "missing" as CopyScope, label: "Sin copy", count: copyPosts(data, filter, "missing", today).length },
          { id: "all" as CopyScope, label: "Todas" },
        ]}
        value={scope}
        onChange={onScope}
      />
      <Text className="px-1 text-[12px] leading-[17px] text-muted">
        Copia el texto, pégalo en Instagram o Facebook y márcala como publicada. El de Instagram ya lleva los hashtags.
      </Text>
      {posts.length ? (
        posts.slice(0, 30).map((p) => {
          const b = brandById(data, p.brandId);
          const ig = igText(p);
          const st = postStatusOf(p);
          return (
            <Animated.View key={p.id} className="gap-2.5 rounded-[22px] border border-border bg-surface-secondary p-3.5">
              <View className="flex-row items-center gap-3">
                <Cover post={p} brand={b} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[14px] font-bold text-foreground" numberOfLines={1}>
                    {postTitle(p)}
                  </Text>
                  <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                    {[b?.name, p.date ? formatShortDate(p.date) : "", p.time, formatOf(p).label].filter(Boolean).join(" · ")}
                  </Text>
                </View>
                <SoftChip label={st.label} color={st.color} />
              </View>
              <CopyBlock
                icon="logo-instagram"
                label="Instagram"
                text={ig}
                count={ig ? `${ig.length} / 2200` : undefined}
                empty="Sin copy todavía."
                onCopy={() => void copyOut(ig, "Copy de Instagram", show)}
              />
              <CopyBlock
                icon="logo-facebook"
                label="Facebook"
                text={(p.copyFb || "").trim()}
                empty="Sin copy. En la publicación se adapta desde el de Instagram con un toque."
                onCopy={() => void copyOut(p.copyFb || "", "Copy de Facebook", show)}
              />
              <View className="flex-row gap-2">
                {p.status !== "publicado" ? (
                  <PillButton
                    label="Publicada"
                    icon="check"
                    size="sm"
                    variant="secondary"
                    className="flex-1"
                    onPress={() => {
                      put("posts", markPublished(p, today));
                      void hapticSuccess();
                      toast.show({ label: "Marcada como publicada. Apunta sus resultados en unos días.", variant: "success" });
                    }}
                  />
                ) : null}
                <PillButton label="Editar" icon="pencil" size="sm" variant="ghost" className="flex-1" onPress={() => ui.open({ kind: "post", id: p.id })} />
              </View>
            </Animated.View>
          );
        })
      ) : (
        <Widget>
          <EmptyCard
            icon="logo-instagram"
            title={scope === "missing" ? "Todas tienen copy" : "Nada por aquí"}
            description={scope === "upcoming" ? "No hay publicaciones próximas sin publicar." : "Cambia el filtro o crea una publicación."}
          />
        </Widget>
      )}
    </View>
  );
}

// ── Feed ──

function FeedView({
  data,
  brandId,
  drafts,
  onDrafts,
}: {
  data: NgData;
  brandId: string;
  drafts: boolean;
  onDrafts: (v: boolean) => void;
}): JSX.Element {
  const ui = useNgUi();
  const today = todayIso();
  const brand = brandById(data, brandId);
  const posts = feedPosts(data, brandId, drafts);
  const mix = roleMix(data, brandId, today);
  const top = Math.max(1, ...mix.map((x) => x.count));
  const next = (data.posts || [])
    .filter((p) => p.brandId === brandId && (p.date || "") >= today && p.status !== "publicado")
    .sort(byDate)
    .slice(0, 4);
  return (
    <View className="gap-3.5">
      {brand ? (
        <ScalePressable
          onPress={() => {
            void hapticTap();
            ui.open({ kind: "brand", id: brand.id });
          }}
          scaleTo={0.985}
          accessibilityLabel={`Perfil de ${brand.name}`}
          className="gap-2.5 rounded-[22px] border border-border bg-surface-secondary p-3.5"
        >
          <View className="flex-row items-center gap-3">
            <BrandMark brand={brand} size={52} />
            <View className="flex-1 flex-row">
              {[
                { n: String(posts.length), label: "publicaciones" },
                { n: brand.followers ? bigNum(brand.followers) : "—", label: "seguidores" },
                { n: brand.cadence ? `${brand.cadence}/sem` : "—", label: "ritmo" },
              ].map((x) => (
                <View key={x.label} className="flex-1 items-center">
                  <Text className="text-[16px] font-bold text-foreground">{x.n}</Text>
                  <Text className="text-[10.5px] text-muted">{x.label}</Text>
                </View>
              ))}
            </View>
          </View>
          <View>
            <Text className="text-[13px] font-bold text-foreground" numberOfLines={1}>
              {brand.handle || brand.name}
            </Text>
            {brand.industry ? (
              <Text className="text-[12px] text-muted" numberOfLines={2}>
                {brand.industry}
              </Text>
            ) : null}
            {brand.link ? (
              <Text className="text-[12px] font-semibold text-accent" numberOfLines={1}>
                {brand.link.replace(/^https?:\/\//, "").replace(/\/$/, "")}
              </Text>
            ) : null}
          </View>
        </ScalePressable>
      ) : null}
      <NgPills
        items={[
          { id: "drafts", label: "Con borradores" },
          { id: "ready", label: "Listas y publicadas" },
        ]}
        value={drafts ? "drafts" : "ready"}
        onChange={(v) => onDrafts(v === "drafts")}
      />
      {posts.length ? (
        <View className="flex-row flex-wrap overflow-hidden rounded-[18px]">
          {posts.slice(0, 18).map((p) => {
            const done = p.status === "publicado";
            return (
              <View key={p.id} style={{ width: "33.333%", aspectRatio: 1 }} className="p-[1.5px]">
                <View style={{ flex: 1, backgroundColor: p.color || brandColor(brand), opacity: done ? 1 : 0.82 }}>
                  <ScalePressable
                    onPress={() => {
                      void hapticTap();
                      ui.open({ kind: "post", id: p.id });
                    }}
                    scaleTo={0.96}
                    accessibilityLabel={`${postTitle(p)}, ${postStatusOf(p).label}`}
                    style={{ flex: 1, width: "100%", height: "100%" }}
                    className="flex-1 justify-end p-2"
                  >
                    {p.format !== "imagen" ? (
                      <View className="absolute right-1.5 top-1.5">
                        <PortalIcon name={formatOf(p).icon} size={13} color="#ffffff" />
                      </View>
                    ) : null}
                    <Text className="text-[10.5px] font-bold leading-[13px] text-white" numberOfLines={3}>
                      {postTitle(p)}
                    </Text>
                    {!done ? (
                      <View className="mt-1 self-start rounded-full bg-black/35 px-1.5 py-[1px]">
                        <Text className="text-[9.5px] font-semibold text-white">{p.date ? formatShortDate(p.date) : "Sin fecha"}</Text>
                      </View>
                    ) : null}
                  </ScalePressable>
                </View>
              </View>
            );
          })}
        </View>
      ) : (
        <Widget>
          <EmptyCard icon="layout-cells-large" title="El feed está vacío" description="Aquí verás cómo queda la cuadrícula de la marca con lo publicado y lo que viene." />
        </Widget>
      )}
      <Text className="px-1 text-[11.5px] leading-[16px] text-muted">
        Lo más nuevo arriba, como en el perfil. Las historias no salen en la cuadrícula; lo que aún no se publica va un poco más claro y con su fecha.
      </Text>

      <Widget title="El embudo de este mes" description="Cuántas de cada papel lleva la marca en el mes.">
        <View className="px-2 pb-2">
          <RatioBars
            rows={mix.map((x) => ({
              key: x.key,
              label: `${ROLES[x.key].label} (${ROLES[x.key].code})`,
              color: ROLES[x.key].color,
              ratio: x.count / top,
              value: String(x.count),
            }))}
          />
        </View>
      </Widget>

      {next.length ? (
        <View className="gap-2">
          <NgBlockTitle title="Lo próximo" hint="Las siguientes en salir." />
          <NgList>
            {next.map((p) => (
              <PostRow key={p.id} post={p} data={data} showDate />
            ))}
          </NgList>
        </View>
      ) : null}
    </View>
  );
}

// ── Marcas ──

function BrandsView({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const today = todayIso();
  return (
    <View className="gap-3">
      {sortedBrands(data).map((b) => {
        const s = brandStats(data, b, today);
        return (
          <Animated.View key={b.id}>
            <ScalePressable
              onPress={() => {
                void hapticTap();
                ui.open({ kind: "brand", id: b.id });
              }}
              scaleTo={0.985}
              accessibilityLabel={`Marca ${b.name}`}
              className="gap-3 rounded-[22px] border border-border bg-surface-secondary p-3.5"
            >
              <View className="flex-row items-center gap-3">
                <BrandMark brand={b} size={44} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[15px] font-bold text-foreground" numberOfLines={1}>
                    {b.name}
                  </Text>
                  <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                    {[b.handle, b.industry].filter(Boolean).join(" · ") || "Sin descripción"}
                  </Text>
                </View>
                <View className="flex-row gap-1">
                  {(["primary", "secondary", "accent"] as const).map((k) =>
                    typeof b.colors?.[k] === "string" ? (
                      <View key={k} style={{ backgroundColor: b.colors[k] as string }} className="h-4 w-4 rounded-full border border-border" />
                    ) : null,
                  )}
                </View>
              </View>
              <View className="flex-row">
                {[
                  { n: s.month, label: b.cadence ? `este mes · ${b.cadence}/sem` : "este mes" },
                  { n: s.upcoming, label: "por publicar" },
                  { n: s.leadsMonth, label: "leads este mes" },
                ].map((x) => (
                  <View key={x.label} className="flex-1">
                    <Text className="text-[16px] font-bold text-foreground">{x.n}</Text>
                    <Text className="text-[10.5px] text-muted">{x.label}</Text>
                  </View>
                ))}
              </View>
            </ScalePressable>
          </Animated.View>
        );
      })}
    </View>
  );
}

// ── Hoja de publicación ──

const TIME_OPTIONS = Array.from({ length: 36 }, (_, i) => {
  const h = 6 + Math.floor(i / 2);
  return `${String(h).padStart(2, "0")}:${i % 2 ? "30" : "00"}`;
});

function datePresets(today: string): { label: string; iso: string }[] {
  return [
    { label: "Hoy", iso: today },
    { label: "Mañana", iso: addDaysIso(today, 1) },
    { label: "En una semana", iso: addDaysIso(today, 7) },
  ];
}

export function PostHoja({
  id,
  date,
  brandId,
  campaignId,
  status,
}: {
  id?: string | null;
  date?: string;
  brandId?: string;
  campaignId?: string;
  status?: string;
}): JSX.Element {
  const { data, put, remove } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const today = todayIso();
  const existing = id ? data?.posts.find((p) => p.id === id) || null : null;

  const [p, setP] = useState<NgPost | null>(() => {
    if (existing) return { ...existing, metrics: { ...(existing.metrics || {}) } };
    if (!data) return null;
    const camp = campaignId ? campaignById(data, campaignId) : undefined;
    return newPost(data, {
      ...(date ? { date } : null),
      ...(brandId || camp?.brandId ? { brandId: brandId || camp?.brandId } : null),
      ...(campaignId ? { campaignId } : null),
      ...((STATUS_ORDER as string[]).includes(status || "") ? { status } : null),
    });
  });
  const [dirty, setDirty] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [deleted, setDeleted] = useState(false);
  const [share, setShare] = useState<PiezaCompartida | null>(null);
  const [metricText, setMetricText] = useState<Record<string, string>>(() =>
    Object.fromEntries(
      METRICS.map((m) => {
        const v = existing?.metrics?.[m.key];
        return [m.key, v ? String(v) : ""];
      }),
    ),
  );

  if (!data || !p || (id && !existing && !deleted)) {
    return (
      <Hoja open onClose={ui.close} title="Publicación no encontrada">
        <EmptyCard icon="megaphone" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }

  const stored = deleted || data.posts.some((x) => x.id === p.id);
  const brand = brandById(data, p.brandId);
  const st = postStatusOf(p);
  const leads = stored ? leadsOfPost(data, p) : [];
  const e = engagement(p);
  const show = (label: string, ok: boolean) => toast.show({ label, variant: ok ? "success" : "danger" });
  // Los resultados se apuntan al publicarla; antes solo estorban.
  const showResults = p.status === "publicado" || p.status === "programado" || hasMetrics(p) || Boolean(p.url) || leads.length > 0;

  /** Cambios de texto: se guardan al cerrar o con «Guardar». */
  const edit = (next: NgPost) => {
    setP(next);
    setDirty(true);
    setErr(null);
  };
  /** El estado: si ya existe, se guarda al momento. */
  const act = (next: NgPost) => {
    setP(next);
    setErr(null);
    if (stored) {
      put("posts", next);
      setDirty(false);
      void hapticSuccess();
    } else setDirty(true);
  };

  function save(close: boolean): boolean {
    if (!p) return false;
    if (!p.title?.trim()) {
      setErr("Ponle un título para reconocerla en el calendario.");
      return false;
    }
    put("posts", { ...p, title: p.title.trim() });
    void hapticSuccess();
    setDirty(false);
    if (!stored) toast.show({ label: "Publicación creada.", variant: "success" });
    if (close) ui.close();
    return true;
  }

  function close(): void {
    if (dirty && !deleted && p?.title?.trim()) save(true);
    else ui.close();
  }

  const setBrand = (v: string) => {
    const nb = brandById(data, v);
    const keepCampaign = !p.campaignId || (data.campaigns || []).some((c) => c.id === p.campaignId && (!c.brandId || c.brandId === v));
    edit({
      ...p,
      brandId: v,
      hashtags: p.hashtags?.trim() ? p.hashtags : nb?.hashtags || "",
      campaignId: keepCampaign ? p.campaignId : "",
      pillar: pillarsOf(nb).includes(p.pillar || "") ? p.pillar : "",
    });
  };

  const pillars = pillarsOf(brand);
  if (p.pillar && !pillars.includes(p.pillar)) pillars.push(p.pillar);
  const campaignOptions = sortedCampaigns(data)
    .filter((c) => !c.brandId || c.brandId === p.brandId || c.id === p.campaignId)
    .map((c) => ({ id: c.id, label: c.name || "Sin nombre", color: c.color }));
  const timeOptions = (p.time && !TIME_OPTIONS.includes(p.time) ? [p.time, ...TIME_OPTIONS] : TIME_OPTIONS).map((t) => ({ id: t, label: t }));
  const tags = countTags(p.hashtags);
  const sets = hashtagSets(brand);
  const igLen = (p.copyIg || "").length;
  const role = roleOf(p);

  const applyTemplate = (kind: "aida" | "pas" | "launch") => {
    const apply = () => edit({ ...p, copyIg: copyTemplate(kind, p, brand) });
    if ((p.copyIg || "").trim()) {
      confirmAction({
        title: "Usar la plantilla",
        message: "¿Cambiar el copy de Instagram por la plantilla?",
        confirmLabel: "Cambiar",
        destructive: false,
        onConfirm: apply,
      });
    } else apply();
  };
  const adapt = () => {
    if (!(p.copyIg || "").trim()) {
      show("Escribe primero el copy de Instagram.", false);
      return;
    }
    const apply = () => edit({ ...p, copyFb: toFacebook(igText(p), brand) });
    if ((p.copyFb || "").trim()) {
      confirmAction({
        title: "Adaptar desde Instagram",
        message: "¿Cambiar el copy de Facebook por la versión adaptada?",
        confirmLabel: "Cambiar",
        destructive: false,
        onConfirm: apply,
      });
    } else apply();
  };

  return (
    <Hoja
      open
      onClose={close}
      eyebrow={stored ? `Publicación · ${st.label}` : "Nueva publicación"}
      title={p.title?.trim() || "Nueva publicación"}
      subtitle={[brand?.name, p.date ? formatFullDay(p.date) : "", p.time].filter(Boolean).join(" · ")}
      footer={
        <View className="w-full flex-row items-center gap-2">
          {stored ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar publicación"
              onPress={() =>
                confirmAction({
                  title: "Eliminar publicación",
                  message: `¿Eliminar «${postTitle(p)}»?${leads.length ? " Sus leads se quedan." : ""}`,
                  onConfirm: () => {
                    setDeleted(true);
                    remove("posts", p.id);
                    toast.show({ label: "Publicación eliminada.", variant: "default" });
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          {stored ? (
            <PillButton
              icon="arrow-shape-turn-up-right"
              size="sm"
              variant="secondary"
              accessibilityLabel="Compartir publicación"
              onPress={() => void piezaDeNegocio(p, data).then(setShare)}
            />
          ) : null}
          {stored ? (
            <PillButton
              label="Duplicar"
              icon="copy"
              size="sm"
              variant="secondary"
              onPress={() => {
                if (dirty && !save(false)) return;
                const copy = duplicatePost(p, today);
                put("posts", copy);
                toast.show({ label: "Duplicada una semana después, como idea.", variant: "success" });
                ui.open({ kind: "post", id: copy.id });
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label={stored ? "Guardar" : "Crear publicación"} icon="check" size="sm" disabled={stored ? !dirty : false} onPress={() => save(true)} />
        </View>
      }
    >
      <CompartirHoja que={share ? { kind: "pieza", pieza: share } : null} onClose={() => setShare(null)} />
      <StatusStepper
        label="Estado"
        steps={STATUS_ORDER.map((s) => ({ id: s, label: POST_STATUS[s].label, color: POST_STATUS[s].color }))}
        value={STATUS_ORDER.includes(p.status as NgPostStatus) ? String(p.status) : "idea"}
        onChange={(s) => {
          if (s === p.status) return;
          act(s === "publicado" ? markPublished(p, today) : { ...p, status: s });
          if (s === "publicado" && stored) toast.show({ label: "Publicada. Apunta sus resultados en unos días.", variant: "success" });
        }}
        scrollable
        compact
      />

      {/* Vista previa al estilo del perfil: la marca, la portada y el copy. */}
      <View className="overflow-hidden rounded-[20px] border border-border bg-surface-secondary">
        <View className="flex-row items-center gap-2 px-3 py-2.5">
          {brand ? <BrandMark brand={brand} size={24} /> : null}
          <Text className="flex-1 text-[12.5px] font-bold text-foreground" numberOfLines={1}>
            {brand?.handle || brand?.name || "Sin marca"}
          </Text>
          <PortalIcon name={formatOf(p).icon} size={14} color="#8a9096" />
        </View>
        <View style={{ backgroundColor: p.color || brandColor(brand), height: 170 }} className="items-center justify-center px-6">
          <Text className="text-center text-[18px] font-bold leading-[23px] text-white" numberOfLines={4}>
            {p.title?.trim() || "Tu publicación"}
          </Text>
        </View>
        {(p.copyIg || "").trim() ? (
          <Text className="px-3 py-2.5 text-[12px] leading-[17px] text-foreground" numberOfLines={3}>
            {p.copyIg}
          </Text>
        ) : null}
      </View>

      <FieldBox
        label="Título"
        value={p.title || ""}
        onChangeText={(v) => edit({ ...p, title: v.replace(/\n/g, " ") })}
        placeholder="Usa el escáner en el supermercado"
        maxLength={160}
        error={err || undefined}
        autoFocus={!existing}
      />

      <FormCard title="Cuándo y dónde" icon="calendar">
        <DropdownSelect
          label="Marca"
          options={sortedBrands(data).map((b) => ({ id: b.id, label: b.name, color: brandColor(b) }))}
          value={p.brandId || ""}
          placeholder="Sin marca"
          onChange={setBrand}
        />
        <DateField label="Fecha" value={p.date || ""} onChange={(iso) => edit({ ...p, date: iso })} presets={datePresets(today)} />
        <DropdownSelect label="Hora" options={timeOptions} value={p.time || ""} placeholder="Sin hora" onChange={(v) => edit({ ...p, time: v })} />
        {campaignOptions.length ? (
          <DropdownSelect
            label="Campaña"
            options={campaignOptions}
            value={p.campaignId || ""}
            allowEmpty
            emptyLabel="Sin campaña"
            placeholder="Sin campaña"
            onChange={(v) => edit({ ...p, campaignId: v })}
          />
        ) : null}
        <FieldBox label="Responsable" value={p.assignee || ""} onChangeText={(v) => edit({ ...p, assignee: v })} placeholder="Quién la prepara" maxLength={60} />
      </FormCard>

      <FormCard title="Qué es" icon="layers-3-diagonal">
        <ChipGroup
          label="Formato"
          options={FORMAT_ORDER.map((k) => ({ id: k, label: FORMATS[k].label, icon: FORMATS[k].icon }))}
          value={String(p.format || "reel")}
          onChange={(v) => edit({ ...p, format: String(v) as NgPostFormat })}
        />
        <ChipGroup
          label="Papel en el embudo"
          description={role?.hint}
          options={ROLE_ORDER.map((k) => ({ id: k, label: ROLES[k].label, color: ROLES[k].color }))}
          value={String(p.role || "tof")}
          onChange={(v) => edit({ ...p, role: String(v) as NgPostRole })}
        />
        <View className="flex-row gap-2">
          <View className="min-w-0 flex-1">
            <DropdownSelect
              label="Categoría"
              options={(POST_CATEGORIES.includes(p.category || "") || !p.category ? POST_CATEGORIES : [p.category, ...POST_CATEGORIES]).map((c) => ({ id: c, label: c }))}
              value={p.category || ""}
              placeholder="Sin categoría"
              onChange={(v) => edit({ ...p, category: v })}
            />
          </View>
          {pillars.length ? (
            <View className="min-w-0 flex-1">
              <DropdownSelect
                label="Pilar"
                options={pillars.map((x) => ({ id: x, label: x }))}
                value={p.pillar || ""}
                allowEmpty
                emptyLabel="Sin pilar"
                placeholder="Sin pilar"
                onChange={(v) => edit({ ...p, pillar: v })}
              />
            </View>
          ) : null}
        </View>
        <Swatches label="Color de portada" colors={COVER_COLORS} value={p.color} onChange={(c) => edit({ ...p, color: c })} />
        <FieldBox
          label="Guion visual"
          value={p.visualScript || ""}
          onChangeText={(v) => edit({ ...p, visualScript: v })}
          placeholder="Plano 1: … · Plano 2: … · Texto en pantalla: …"
          multiline
          maxLength={6000}
        />
      </FormCard>

      {existing ? (
        <FormCard title="Imágenes y vídeos" icon="picture">
          <NgMediaStrip items={postMedia(p)} empty="Todavía no tiene imágenes ni vídeos." />
        </FormCard>
      ) : null}

      <FormCard title="Copy para Instagram" icon="logo-instagram" badge={<Text className="text-[11px] text-muted">{igLen} / 2200</Text>}>
        <View className="flex-row flex-wrap gap-1.5">
          {COPY_TEMPLATES.map((t) => (
            <PillButton key={t.id} label={t.label} icon="sparkles" size="sm" variant="ghost" onPress={() => applyTemplate(t.id)} />
          ))}
        </View>
        <FieldBox
          value={p.copyIg || ""}
          onChangeText={(v) => edit({ ...p, copyIg: v })}
          placeholder="Lo que va en la publicación. Usa una plantilla para empezar."
          multiline
          maxLength={2200}
        />
        <FieldBox
          label="Hashtags"
          value={p.hashtags || ""}
          onChangeText={(v) => edit({ ...p, hashtags: v })}
          placeholder="#marca #tema"
          multiline
          maxLength={1500}
          autoCapitalize="none"
          hint={`${plural(tags, "hashtag", "hashtags")}${tags > 30 ? " · Instagram admite 30" : ""}`}
        />
        {sets.length ? (
          <View className="flex-row flex-wrap gap-1.5">
            {sets.map((x) => (
              <ScalePressable
                key={x.name}
                onPress={() => {
                  void hapticTap();
                  const r = addTags(p.hashtags || "", x.tags);
                  if (!r.added) toast.show({ label: "Ya los tiene todos.", variant: "default" });
                  else edit({ ...p, hashtags: r.text });
                }}
                scaleTo={0.95}
                accessibilityLabel={`Añadir los hashtags de ${x.name}`}
              >
                <SoftChip label={x.name} color="#387aff" icon="hashtag" />
              </ScalePressable>
            ))}
          </View>
        ) : null}
        <PillButton label="Copiar para Instagram" icon="copy" size="sm" variant="secondary" onPress={() => void copyOut(igText(p), "Copy de Instagram", show)} />
      </FormCard>

      <FormCard title="Copy para Facebook" icon="logo-facebook">
        <PillButton label="Adaptar desde Instagram" icon="arrows-rotate-right" size="sm" variant="ghost" onPress={adapt} />
        <FieldBox
          value={p.copyFb || ""}
          onChangeText={(v) => edit({ ...p, copyFb: v })}
          placeholder="Sin hashtags en bloque y con el enlace en vez de «link en la bio»."
          multiline
          maxLength={6000}
        />
        <PillButton label="Copiar para Facebook" icon="copy" size="sm" variant="secondary" onPress={() => void copyOut(p.copyFb || "", "Copy de Facebook", show)} />
      </FormCard>

      <FieldBox label="Notas" value={p.notes || ""} onChangeText={(v) => edit({ ...p, notes: v })} multiline maxLength={4000} />

      {showResults ? (
        <FormCard
          title="Resultados"
          icon="chart-line"
          badge={<Text className="text-[11px] font-semibold text-muted">{e == null ? "Pon el alcance" : `Interacción ${pctText(e)}`}</Text>}
        >
          <View className="flex-row flex-wrap" style={{ marginHorizontal: -4 }}>
            {METRICS.map((m) => (
              <View key={m.key} style={{ width: "50%", paddingHorizontal: 4, paddingBottom: 8 }}>
                <FieldBox
                  label={m.label}
                  value={metricText[m.key] || ""}
                  onChangeText={(v) => {
                    const clean = v.replace(/[^\d]/g, "").slice(0, 9);
                    setMetricText((t) => ({ ...t, [m.key]: clean }));
                    const metrics: NgPostMetrics = { ...(p.metrics || {}) };
                    if (Number(clean)) metrics[m.key] = Number(clean);
                    else delete metrics[m.key];
                    edit({ ...p, metrics });
                  }}
                  keyboardType="number-pad"
                  placeholder="0"
                />
              </View>
            ))}
          </View>
          <FieldBox
            label="Enlace a la publicación"
            value={p.url || ""}
            onChangeText={(v) => edit({ ...p, url: v.trim() })}
            placeholder="https://instagram.com/p/…"
            keyboardType="url"
            autoCapitalize="none"
            maxLength={500}
          />
          {/^https?:\/\//.test(p.url || "") ? (
            <PillButton
              label="Abrir la publicación"
              icon="arrow-up-right-from-square"
              size="sm"
              variant="ghost"
              onPress={() =>
                void openSafeHttpUrl(String(p.url), { inApp: false }).then((ok) => {
                  if (!ok) show("No se pudo abrir el enlace.", false);
                })
              }
            />
          ) : null}
          {stored ? (
            <View className="gap-2">
              <Text className="text-[12px] text-muted">
                {leads.length
                  ? `Trajo ${plural(leads.length, "lead", "leads")}${leads.filter((l) => l.stage === "won").length ? `, ${leads.filter((l) => l.stage === "won").length} ganados` : ""}.`
                  : "Todavía no hay leads de esta publicación."}
              </Text>
              {leads.length ? (
                <NgList>
                  {leads.slice(0, 6).map((l) => (
                    <NgRow
                      key={l.id}
                      icon="funnel"
                      color={stageOf(l).color}
                      title={leadName(l)}
                      description={l.interest || l.company || "Sin detalle"}
                      right={<Text style={{ color: stageOf(l).color }} className="text-[12px] font-bold">{stageOf(l).label}</Text>}
                      onPress={() => {
                        if (dirty) save(false);
                        ui.open({ kind: "lead", id: l.id });
                      }}
                    />
                  ))}
                </NgList>
              ) : null}
              <PillButton
                label="Añadir un lead"
                icon="plus"
                size="sm"
                variant="secondary"
                onPress={() => {
                  if (dirty && !save(false)) return;
                  ui.open({ kind: "lead", brandId: p.brandId, postId: p.id, campaignId: p.campaignId, source: p.format === "video" ? "other" : "instagram" });
                }}
              />
            </View>
          ) : (
            <Text className="text-[12px] text-muted">Guárdala para apuntar los leads que traiga.</Text>
          )}
        </FormCard>
      ) : null}
    </Hoja>
  );
}

// ── Hoja de campaña ──

export function CampaignHoja({ id, brandId }: { id?: string | null; brandId?: string }): JSX.Element {
  const { data, put, remove } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const today = todayIso();
  const existing = id ? data?.campaigns.find((c) => c.id === id) || null : null;

  const [c, setC] = useState<NgCampaign | null>(() => {
    if (existing) return { ...existing };
    if (!data) return null;
    return newCampaign(data, brandId ? { brandId } : {});
  });
  const [dirty, setDirty] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [deleted, setDeleted] = useState(false);
  const [budgetText, setBudgetText] = useState(() => (Number(existing?.budget) > 0 ? amountText(Number(existing?.budget)) : ""));
  const [spentText, setSpentText] = useState(() => (Number(existing?.spent) > 0 ? amountText(Number(existing?.spent)) : ""));
  const [targetText, setTargetText] = useState(() => (Number(existing?.leadsTarget) > 0 ? String(existing?.leadsTarget) : ""));
  const [urlText, setUrlText] = useState(() => (typeof existing?.url === "string" ? existing.url : ""));

  if (!data || !c || (id && !existing && !deleted)) {
    return (
      <Hoja open onClose={ui.close} title="Campaña no encontrada">
        <EmptyCard icon="rocket" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }

  const stored = deleted || data.campaigns.some((x) => x.id === c.id);
  const brand = brandById(data, c.brandId);
  const cur = c.currency || data.settings.currency || "USD";
  const s = campaignStats(data, c);
  const st = campaignStatusOf(c);

  const edit = (next: NgCampaign) => {
    setC(next);
    setDirty(true);
    setErr(null);
  };
  const act = (next: NgCampaign) => {
    setC(next);
    if (stored) {
      put("campaigns", next);
      setDirty(false);
      void hapticSuccess();
    } else setDirty(true);
  };

  function save(close: boolean): boolean {
    if (!c) return false;
    if (!c.name?.trim()) {
      setErr("Ponle un nombre a la campaña.");
      return false;
    }
    if (c.start && c.end && c.end < c.start) {
      toast.show({ label: "La campaña termina antes de empezar: revisa las fechas.", variant: "danger" });
      return false;
    }
    put("campaigns", { ...c, name: c.name.trim() });
    void hapticSuccess();
    setDirty(false);
    if (!stored) toast.show({ label: "Campaña creada.", variant: "success" });
    if (close) ui.close();
    return true;
  }

  function close(): void {
    if (dirty && !deleted && c?.name?.trim()) save(true);
    else ui.close();
  }

  const kpis: KpiItem[] = [
    {
      label: "Publicaciones",
      value: `${s.published.length} / ${s.posts.length}`,
      sub: s.reach ? `${bigNum(s.reach)} de alcance` : "Publicadas del total",
    },
    {
      label: "Leads",
      value: s.target ? `${s.leads.length} / ${s.target}` : s.leads.length,
      sub: plural(s.won.length, "ganado", "ganados"),
      tone: "success",
    },
    {
      label: "Coste por lead",
      value: s.cpl != null ? ngMoney(s.cpl, cur) : "—",
      sub: s.spent ? `${ngMoney(s.spent, cur)} gastados` : c.budget ? `Con el presupuesto de ${ngMoney(Number(c.budget), cur)}` : "Sin presupuesto",
    },
    {
      label: "Ventas",
      value: ngMoneyShort(s.wonValue, cur),
      sub: s.roi != null ? `Retorno del ${Math.round(s.roi * 100)} %` : "De los leads ganados",
      tone: s.roi != null && s.roi < 0 ? "danger" : "accent",
    },
  ];

  return (
    <Hoja
      open
      onClose={close}
      eyebrow={stored ? `Campaña · ${st.label}` : "Nueva campaña"}
      title={c.name?.trim() || "Nueva campaña"}
      subtitle={[
        brand?.name,
        c.start ? `${formatShortDate(c.start)} → ${c.end ? formatShortDate(c.end) : "sin final"}` : "",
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
              accessibilityLabel="Eliminar campaña"
              onPress={() =>
                confirmAction({
                  title: "Eliminar campaña",
                  message: `¿Eliminar la campaña «${c.name}»? Sus publicaciones y leads se quedan, sin campaña.`,
                  onConfirm: () => {
                    const free = detachCampaign(data, c.id);
                    free.posts.forEach((x) => put("posts", x));
                    free.leads.forEach((x) => put("leads", x));
                    setDeleted(true);
                    remove("campaigns", c.id);
                    toast.show({ label: "Campaña eliminada.", variant: "default" });
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label={stored ? "Guardar" : "Crear campaña"} icon="check" size="sm" disabled={stored ? !dirty : false} onPress={() => save(true)} />
        </View>
      }
    >
      {stored ? <KpiGrid items={kpis} /> : null}

      <ChipGroup
        label="Estado"
        options={(["planned", "active", "done"] as NgCampaignStatus[]).map((k) => ({ id: k, label: CAMPAIGN_STATUS[k].label, color: CAMPAIGN_STATUS[k].color }))}
        value={String(c.status || "planned")}
        onChange={(v) => act({ ...c, status: String(v) })}
      />

      <FieldBox
        label="Nombre"
        value={c.name || ""}
        onChangeText={(v) => edit({ ...c, name: v.replace(/\n/g, " ") })}
        placeholder="Lanzamiento de la versión 2"
        maxLength={120}
        error={err || undefined}
        autoFocus={!existing}
      />
      <DropdownSelect
        label="Marca"
        options={sortedBrands(data).map((b) => ({ id: b.id, label: b.name, color: brandColor(b) }))}
        value={c.brandId || ""}
        allowEmpty
        emptyLabel="Sin marca"
        placeholder="Sin marca"
        onChange={(v) => edit({ ...c, brandId: v })}
      />
      <DateField label="Empieza" value={c.start || ""} onChange={(iso) => edit({ ...c, start: iso })} presets={datePresets(today)} />
      <DateField label="Termina" value={c.end || ""} onChange={(iso) => edit({ ...c, end: iso })} allowEmpty />
      {c.start && c.end && c.end < c.start ? (
        <Text className="-mt-1 text-[12px] font-medium text-danger">Termina antes de empezar: revisa las fechas.</Text>
      ) : null}
      <FieldBox
        label="Objetivo"
        value={c.goal || ""}
        onChangeText={(v) => edit({ ...c, goal: v })}
        placeholder="Qué quieres conseguir: 50 descargas, 10 clientes nuevos…"
        multiline
        maxLength={1000}
      />
      <ChipGroup
        label="Qué resultado busca"
        options={OBJECTIVES.map(([k, label]) => ({ id: k, label }))}
        value={typeof c.objective === "string" ? c.objective : ""}
        onChange={(v) => edit({ ...c, objective: String(v) })}
        allowEmpty
      />
      <FieldBox
        label="Enlace"
        value={urlText}
        onChangeText={(v) => {
          setUrlText(v);
          const clean = cleanLink(v);
          if (clean != null) edit({ ...c, url: clean });
        }}
        placeholder={brand && typeof brand.link === "string" && brand.link ? brand.link : "tuweb.com/lanzamiento"}
        hint="A dónde lleva la campaña. Vacío: el de su marca."
        error={cleanLink(urlText) == null ? "Escribe una dirección web (por ejemplo tuweb.com/oferta)." : undefined}
        autoCapitalize="none"
        keyboardType="url"
        maxLength={500}
      />
      <Swatches label="Color" colors={CAMPAIGN_COLORS} value={c.color} onChange={(x) => edit({ ...c, color: x })} />

      <FormCard title="Presupuesto" icon="wallet">
        <View className="flex-row gap-2">
          <View className="flex-1">
            <FieldBox
              label="Presupuesto"
              value={budgetText}
              onChangeText={(v) => {
                setBudgetText(v);
                edit({ ...c, budget: round2(parseAmount(v)) });
              }}
              keyboardType="decimal-pad"
              placeholder="0,00"
            />
          </View>
          <View className="flex-1">
            <FieldBox
              label="Gastado hasta hoy"
              value={spentText}
              onChangeText={(v) => {
                setSpentText(v);
                edit({ ...c, spent: round2(parseAmount(v)) });
              }}
              keyboardType="decimal-pad"
              placeholder="0,00"
              hint="En anuncios, diseño…"
            />
          </View>
        </View>
        <ChipGroup
          label="Moneda"
          options={NG_CURRENCY_CODES.map((x) => ({ id: x, label: x }))}
          value={cur}
          onChange={(v) => edit({ ...c, currency: String(v) })}
        />
        <FieldBox
          label="Leads que esperas"
          value={targetText}
          onChangeText={(v) => {
            const clean = v.replace(/[^\d]/g, "").slice(0, 6);
            setTargetText(clean);
            edit({ ...c, leadsTarget: Number(clean) || 0 });
          }}
          keyboardType="number-pad"
          placeholder="0"
          hint="Para ver el avance y el coste por lead."
        />
      </FormCard>

      <AdsCard
        c={c}
        cur={cur}
        onChange={(next) => {
          edit(next);
          setSpentText(Number(next.spent) > 0 ? amountText(Number(next.spent)) : "");
        }}
      />

      {stored ? (
        <FormCard title={`Publicaciones · ${s.posts.length}`} icon="megaphone">
          {s.posts.length ? (
            <NgList>
              {[...s.posts].sort(byDate).slice(0, 12).map((x) => (
                <PostRow key={x.id} post={x} data={data} showDate />
              ))}
            </NgList>
          ) : (
            <Text className="text-[12px] text-muted">Crea una publicación en esta campaña o elígela en una que ya tengas.</Text>
          )}
          <PillButton
            label="Nueva publicación"
            icon="plus"
            size="sm"
            variant="secondary"
            onPress={() => {
              if (dirty && !save(false)) return;
              ui.open({
                kind: "post",
                campaignId: c.id,
                ...(c.brandId ? { brandId: c.brandId } : null),
                date: c.start && c.start > today ? c.start : today,
              });
            }}
          />
        </FormCard>
      ) : null}

      {stored ? (
        <FormCard title={`Leads · ${s.leads.length}`} icon="funnel">
          {s.leads.length ? (
            <NgList>
              {s.leads.slice(0, 12).map((l) => (
                <NgRow
                  key={l.id}
                  icon="funnel"
                  color={stageOf(l).color}
                  title={leadName(l)}
                  description={[l.interest, Number(l.value) ? ngMoney(Number(l.value), l.currency || cur) : ""].filter(Boolean).join(" · ") || "Sin detalle"}
                  right={<Text style={{ color: stageOf(l).color }} className="text-[12px] font-bold">{stageOf(l).label}</Text>}
                  onPress={() => {
                    if (dirty) save(false);
                    ui.open({ kind: "lead", id: l.id });
                  }}
                />
              ))}
            </NgList>
          ) : (
            <Text className="text-[12px] text-muted">Al apuntar un lead, elige esta campaña en «De dónde vino».</Text>
          )}
          <PillButton
            label="Nuevo lead"
            icon="plus"
            size="sm"
            variant="secondary"
            onPress={() => {
              if (dirty && !save(false)) return;
              ui.open({ kind: "lead", campaignId: c.id, ...(c.brandId ? { brandId: c.brandId } : null) });
            }}
          />
        </FormCard>
      ) : null}

      <FieldBox label="Notas" value={c.notes || ""} onChangeText={(v) => edit({ ...c, notes: v })} multiline maxLength={4000} />
    </Hoja>
  );
}

/** Los anuncios de la campaña, cada uno con su estado y sus cifras (como en el escritorio). */
function AdsCard({ c, cur, onChange }: { c: NgCampaign; cur: string; onChange: (next: NgCampaign) => void }): JSX.Element {
  const ads = adsOf(c);
  const t = adTotals(ads);
  const [texts, setTexts] = useState<Record<string, string>>({});
  const plan = c.plan && typeof c.plan === "object" ? (c.plan as { channels?: unknown }) : null;
  const channel = Array.isArray(plan?.channels) && typeof plan.channels[0] === "string" ? plan.channels[0] : "instagram";
  const num = (ad: NgAd, k: "budget" | "spent" | "reach" | "clicks" | "leads") => texts[`${ad.id}:${k}`] ?? (Number(ad[k]) ? amountText(Number(ad[k])) : "");
  const setNum = (ad: NgAd, k: "budget" | "spent" | "reach" | "clicks" | "leads", v: string) => {
    setTexts((prev) => ({ ...prev, [`${ad.id}:${k}`]: v }));
    onChange(withAd(c, { ...ad, [k]: round2(parseAmount(v)) }));
  };
  return (
    <FormCard title={`Anuncios · ${ads.length}`} icon="rocket">
      {ads.length ? (
        <Text className="text-[12px] text-muted">
          {[
            t.active ? `${t.active} en circulación` : "",
            t.spent ? `${ngMoney(t.spent, cur)} gastados` : "",
            t.reach ? `${Math.round(t.reach)} de alcance` : "",
            t.clicks ? `${Math.round(t.clicks)} clics` : "",
            t.cpc != null ? `${ngMoney(t.cpc, cur)} por clic` : "",
          ]
            .filter(Boolean)
            .join(" · ") || "Aún sin cifras"}
        </Text>
      ) : (
        <Text className="text-[12px] text-muted">Apunta aquí cada anuncio pagado para saber cuánto costó cada clic y cada lead.</Text>
      )}
      {ads.map((ad) => (
        <View key={ad.id} className="gap-2 rounded-2xl border border-border p-3">
          <View className="flex-row items-end gap-2">
            <View className="flex-1">
              <FieldBox label="Anuncio" value={ad.name} onChangeText={(v) => onChange(withAd(c, { ...ad, name: v }))} maxLength={120} />
            </View>
            <PillButton icon="trash-bin" size="sm" variant="danger-soft" accessibilityLabel="Quitar anuncio" onPress={() => onChange(withoutAd(c, ad.id))} />
          </View>
          <ChipGroup options={AD_STATUS.map(([k, label]) => ({ id: k, label }))} value={ad.status || "draft"} onChange={(v) => onChange(withAd(c, { ...ad, status: String(v) }))} />
          <View className="flex-row gap-2">
            <View className="flex-1">
              <FieldBox label="Presupuesto" value={num(ad, "budget")} onChangeText={(v) => setNum(ad, "budget", v)} keyboardType="decimal-pad" placeholder="0" />
            </View>
            <View className="flex-1">
              <FieldBox label="Gastado" value={num(ad, "spent")} onChangeText={(v) => setNum(ad, "spent", v)} keyboardType="decimal-pad" placeholder="0" />
            </View>
          </View>
          <View className="flex-row gap-2">
            <View className="flex-1">
              <FieldBox label="Alcance" value={num(ad, "reach")} onChangeText={(v) => setNum(ad, "reach", v)} keyboardType="number-pad" placeholder="0" />
            </View>
            <View className="flex-1">
              <FieldBox label="Clics" value={num(ad, "clicks")} onChangeText={(v) => setNum(ad, "clicks", v)} keyboardType="number-pad" placeholder="0" />
            </View>
            <View className="flex-1">
              <FieldBox label="Leads" value={num(ad, "leads")} onChangeText={(v) => setNum(ad, "leads", v)} keyboardType="number-pad" placeholder="0" />
            </View>
          </View>
        </View>
      ))}
      <PillButton
        label="Añadir anuncio"
        icon="plus"
        size="sm"
        variant="secondary"
        onPress={() =>
          onChange(
            withAd(c, {
              id: genCrmId("ad"),
              name: `Anuncio ${ads.length + 1}`,
              channel,
              status: "draft",
              budget: 0,
              spent: 0,
              reach: 0,
              clicks: 0,
              leads: 0,
            }),
          )
        }
      />
    </FormCard>
  );
}

// ── Hoja de marca ──

export function ColorField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (hex: string) => void;
}): JSX.Element {
  const [prevValue, setPrevValue] = useState(value);
  const [text, setText] = useState(value);
  if (prevValue !== value) {
    setPrevValue(value);
    setText(value);
  }
  const ok = HEX_RE.test(text);
  return (
    <View className="flex-row items-end gap-2.5">
      <View style={{ backgroundColor: HEX_RE.test(value) ? value : "#cccccc" }} className="mb-1 h-10 w-10 rounded-2xl border border-border" />
      <View className="flex-1">
        <FieldBox
          label={label}
          value={text}
          onChangeText={(v) => {
            const next = v.trim().startsWith("#") ? v.trim() : `#${v.trim()}`;
            setText(next.slice(0, 7));
            if (HEX_RE.test(next)) onChange(next.toLowerCase());
          }}
          autoCapitalize="none"
          maxLength={7}
          error={text && !ok ? "Usa el formato #1d2126" : undefined}
        />
      </View>
    </View>
  );
}

export function BrandHoja({ id }: { id?: string | null }): JSX.Element {
  const { data, put, remove } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const existing = id ? data?.brands.find((b) => b.id === id) || null : null;

  const [b, setB] = useState<NgBrand | null>(() => {
    if (existing) return { ...existing, colors: { ...(existing.colors || {}) } };
    if (!data) return null;
    return { ...newBrand(data), name: "" };
  });
  const [dirty, setDirty] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [deleted, setDeleted] = useState(false);
  const [cadenceText, setCadenceText] = useState(() => (existing?.cadence ? String(existing.cadence) : existing ? "" : "3"));
  const [followersText, setFollowersText] = useState(() => (existing?.followers ? String(existing.followers) : ""));

  if (!data || !b || (id && !existing && !deleted)) {
    return (
      <Hoja open onClose={ui.close} title="Marca no encontrada">
        <EmptyCard icon="palette" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }

  const stored = deleted || data.brands.some((x) => x.id === b.id);
  const s = brandStats(data, b);
  const posts = (data.posts || []).filter((x) => x.brandId === b.id);

  const edit = (next: NgBrand) => {
    setB(next);
    setDirty(true);
    setErr(null);
  };

  function save(close: boolean): boolean {
    if (!b) return false;
    if (!b.name.trim()) {
      setErr("Ponle un nombre a la marca.");
      return false;
    }
    put("brands", { ...b, name: b.name.trim() });
    void hapticSuccess();
    setDirty(false);
    if (!stored) toast.show({ label: `${b.name.trim()} está en tus marcas.`, variant: "success" });
    if (close) ui.close();
    return true;
  }

  function close(): void {
    if (dirty && !deleted && b?.name.trim()) save(true);
    else ui.close();
  }

  const color = (k: "primary" | "secondary" | "accent"): string => (typeof b.colors?.[k] === "string" ? (b.colors[k] as string) : "");
  const setColor = (k: "primary" | "secondary" | "accent", hex: string) => edit({ ...b, colors: { ...(b.colors || {}), [k]: hex } });

  return (
    <Hoja
      open
      onClose={close}
      eyebrow={stored ? "Marca" : "Nueva marca"}
      title={b.name.trim() || "Nueva marca"}
      subtitle={[b.handle, b.industry].filter(Boolean).join(" · ")}
      footer={
        <View className="w-full flex-row items-center gap-2">
          {stored ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar marca"
              onPress={() =>
                confirmAction({
                  title: "Eliminar marca",
                  message: `¿Eliminar la marca ${b.name}?${posts.length ? ` Sus ${posts.length} publicaciones se quedan sin marca.` : ""}`,
                  onConfirm: () => {
                    setDeleted(true);
                    const detached = detachBrand(data, b.id);
                    for (const p of detached.posts) put("posts", p);
                    for (const c of detached.campaigns) put("campaigns", c);
                    for (const l of detached.leads) put("leads", l);
                    remove("brands", b.id);
                    toast.show({ label: "Marca eliminada.", variant: "default" });
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          {stored ? (
            <PillButton
              label="Publicación"
              icon="plus"
              size="sm"
              variant="secondary"
              onPress={() => {
                if (dirty && !save(false)) return;
                ui.open({ kind: "post", brandId: b.id });
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label={stored ? "Guardar" : "Crear marca"} icon="check" size="sm" disabled={stored ? !dirty : false} onPress={() => save(true)} />
        </View>
      }
    >
      <View className="flex-row items-center gap-3 rounded-[20px] border border-border bg-surface-secondary p-3.5">
        <BrandMark brand={b} size={48} />
        {stored ? (
          <View className="flex-1 flex-row">
            {[
              { n: s.month, label: "este mes" },
              { n: s.upcoming, label: "por publicar" },
              { n: s.leadsMonth, label: "leads del mes" },
            ].map((x) => (
              <View key={x.label} className="flex-1 items-center">
                <Text className="text-[17px] font-bold text-foreground">{x.n}</Text>
                <Text className="text-[10.5px] text-muted">{x.label}</Text>
              </View>
            ))}
          </View>
        ) : (
          <Text className="flex-1 text-[12px] leading-[17px] text-muted">
            Su tono, sus colores, sus pilares y sus hashtags: así cada publicación nueva empieza bien encaminada.
          </Text>
        )}
      </View>

      <FieldBox
        label="Nombre"
        value={b.name}
        onChangeText={(v) => edit({ ...b, name: v.replace(/\n/g, " ") })}
        placeholder="Nombre de la marca"
        maxLength={80}
        error={err || undefined}
        autoFocus={!existing}
      />
      <View className="flex-row gap-2">
        <View className="flex-1">
          <FieldBox label="Usuario" value={b.handle || ""} onChangeText={(v) => edit({ ...b, handle: v.trim() })} placeholder="@marca" autoCapitalize="none" maxLength={60} />
        </View>
        <View className="flex-[1.3]">
          <FieldBox label="A qué se dedica" value={b.industry || ""} onChangeText={(v) => edit({ ...b, industry: v })} placeholder="App de finanzas…" maxLength={120} />
        </View>
      </View>

      {existing ? (
        <FormCard title="Logo e imágenes" icon="picture">
          <NgMediaStrip items={brandMedia(b)} empty="Todavía no tiene logo ni imágenes." />
        </FormCard>
      ) : null}

      <FormCard title="Colores" icon="palette">
        <ColorField label="Principal" value={color("primary")} onChange={(x) => setColor("primary", x)} />
        <ColorField label="Secundario (el de la marca en el calendario)" value={color("secondary")} onChange={(x) => setColor("secondary", x)} />
        <ColorField label="Acento" value={color("accent")} onChange={(x) => setColor("accent", x)} />
      </FormCard>

      <FormCard title="Voz y público" icon="comment">
        <FieldBox label="Tono" value={b.tone || ""} onChangeText={(v) => edit({ ...b, tone: v })} placeholder="Claro, práctico y cercano…" multiline maxLength={1000} />
        <FieldBox label="Público" value={b.audience || ""} onChangeText={(v) => edit({ ...b, audience: v })} placeholder="A quién le habla" multiline maxLength={1500} />
        <FieldBox label="Cómo se ve" value={b.guidelines || ""} onChangeText={(v) => edit({ ...b, guidelines: v })} placeholder="Fotos, fondos, lo que nunca se hace…" multiline maxLength={2000} />
        <FieldBox label="Tipografías" value={b.fonts || ""} onChangeText={(v) => edit({ ...b, fonts: v })} placeholder="Inter (titulares 600, texto 400)" maxLength={200} />
      </FormCard>

      <FormCard title="Contenido" icon="megaphone">
        <FieldBox
          label="Pilares de contenido"
          value={b.pillars || ""}
          onChangeText={(v) => edit({ ...b, pillars: v })}
          placeholder={"Detrás de cámaras\nConsejos\nTestimonios"}
          hint="Uno por línea. Se eligen en cada publicación."
          multiline
          maxLength={2000}
        />
        <FieldBox
          label="Publicaciones por semana"
          value={cadenceText}
          onChangeText={(v) => {
            const clean = v.replace(/[^\d]/g, "").slice(0, 2);
            setCadenceText(clean);
            edit({ ...b, cadence: Number(clean) || 0 });
          }}
          keyboardType="number-pad"
          placeholder="3"
        />
        <FieldBox
          label="Seguidores"
          value={followersText}
          onChangeText={(v) => {
            const clean = v.replace(/[^\d]/g, "").slice(0, 9);
            setFollowersText(clean);
            edit({ ...b, followers: Number(clean) || 0 });
          }}
          keyboardType="number-pad"
          placeholder="0"
          hint="Para la vista del feed."
        />
        <FieldBox
          label="Hashtags de siempre"
          value={b.hashtags || ""}
          onChangeText={(v) => edit({ ...b, hashtags: v })}
          placeholder="#marca #sector"
          hint="Se ponen solos en cada publicación nueva."
          autoCapitalize="none"
          multiline
          maxLength={1500}
        />
        <FieldBox
          label="Grupos de hashtags"
          value={b.hashtagSets || ""}
          onChangeText={(v) => edit({ ...b, hashtagSets: v })}
          placeholder={"Ahorro: #ahorro #metas\nCiudad: #caracas #venezuela"}
          hint="«Nombre: #uno #dos», uno por línea. Se añaden con un toque."
          autoCapitalize="none"
          multiline
          maxLength={3000}
        />
        <FieldBox label="Llamada a la acción" value={b.cta || ""} onChangeText={(v) => edit({ ...b, cta: v })} placeholder="Descárgala gratis desde el enlace del perfil" maxLength={200} />
        <FieldBox
          label="Enlace"
          value={b.link || ""}
          onChangeText={(v) => edit({ ...b, link: v.trim() })}
          placeholder="https://…"
          hint="Va en el copy de Facebook en lugar de «link en la bio»."
          keyboardType="url"
          autoCapitalize="none"
          maxLength={300}
        />
      </FormCard>
      {stored && posts.length ? (
        <Tone label={`${plural(posts.length, "publicación", "publicaciones")} con esta marca`} tone="default" />
      ) : null}
    </Hoja>
  );
}

// ── Para Resumen ──

/** Lo que sale en redes en los próximos siete días (y lo que se quedó sin publicar). */
export function MarketingWeekCard({ data }: { data: NgData }): JSX.Element | null {
  const ui = useNgUi();
  const today = todayIso();
  const end = addDaysIso(today, 7);
  const posts = (data.posts || []).filter((p) => p.status !== "publicado" && Boolean(p.date) && String(p.date) <= end);
  if (!(data.posts || []).length) return null;
  const late = posts.filter((p) => String(p.date) < today).length;
  const noCopy = posts.filter((p) => !(p.copyIg || "").trim()).length;
  const shown = [...posts].sort(byDate).slice(0, 4);
  return (
    <View className="gap-2">
      <NgBlockTitle
        title="Esta semana en redes"
        hint={
          posts.length
            ? [plural(posts.length, "por publicar", "por publicar"), late ? `${late} atrasada${late === 1 ? "" : "s"}` : "", noCopy ? `${noCopy} sin copy` : ""]
                .filter(Boolean)
                .join(" · ")
            : "Nada programado para los próximos siete días"
        }
        action={<PillButton label="Calendario" size="sm" variant="ghost" onPress={() => ui.goSection("marketing")} />}
      />
      {shown.length ? (
        <NgList>
          {shown.map((p) => (
            <PostRow key={p.id} post={p} data={data} showDate />
          ))}
        </NgList>
      ) : (
        <Widget>
          <EmptyCard icon="megaphone" title="La semana está libre" description="Programa una publicación para que tus marcas no se queden calladas." />
        </Widget>
      )}
    </View>
  );
}
