// Clientes y catálogo de Negocio (como customersPage, customerPage y catalogPage
// de src/negocio-views.js): saldos por cliente, su ficha con documentos,
// proyectos y páginas, y lo que vendes con su precio.

import { useRouter } from "expo-router";
import { Avatar, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Linking, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import {
  ChipGroup,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  SwitchRow,
  KpiGrid,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  Segment,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import { useUndoToast } from "@/components/PortalFlow";
import type { IoniconName } from "@/components/PortalUI";
import { formatShortDate, todayIso } from "@/lib/format";
import { openSafeHttpUrl, safeMailtoUrl, safeWebsiteUrl } from "@/lib/safe-url";
import {
  DOC_TYPE_COLOR,
  DOC_WORD,
  NG_CURRENCY_CODES,
  NG_DOC_STATUS,
  NG_PROJECT_STATUS,
  allCustomerStats,
  customerStats,
  docCounts,
  docStatus,
  docTotals,
  fold,
  inBase,
  initials,
  ngMoney,
  ngMoneyShort,
  ngUid,
  parseAmount,
  amountText,
  projectCode,
  projectProgress,
  round2,
} from "@/lib/negocio-calc";
import { pageTitle } from "@/lib/negocio-pages";
import {
  UNITS,
  catalogArchived,
  catalogCategories,
  catalogCategory,
  catalogPrice,
  catalogTaxed,
  catalogUnit,
  catalogUsage,
} from "@/lib/negocio-ajustes";
import { chooseSource, fileUrlOf, pickPhoto } from "@/lib/negocio-media";
import { leadName, sourceOf, stageOf } from "@/lib/negocio-leads";
import { useNegocio } from "@/lib/negocio-store";
import type { NgCatalogItem, NgCustomer, NgData } from "@/lib/negocio-types";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";

import { NgList, NgRow, useNgUi } from "./NegocioKit";
import { NgPanelImage } from "./NegocioRich";
import { useToast } from "@/components/PortalToast";

function CustomerAvatar({ name, size = 36 }: { name: string; size?: number }): JSX.Element {
  return (
    <Avatar alt={name} size="sm" variant="soft" color="accent" animation="disable-all" style={{ width: size, height: size }}>
      <Avatar.Fallback>
        <Text style={{ fontSize: Math.round(size * 0.36) }} className="font-bold text-accent">
          {initials(name)}
        </Text>
      </Avatar.Fallback>
    </Avatar>
  );
}

// ── Sección ──

export function ClientesSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const [view, setView] = useState<"clientes" | "catalogo">("clientes");
  const [q, setQ] = useState("");
  const base = data.settings.currency || "USD";
  const year = todayIso().slice(0, 4);

  const stats = useMemo(() => allCustomerStats(data), [data]);
  const owing = data.customers.filter((c) => (stats.get(c.id)?.due || 0) > 0);
  const owed = round2(owing.reduce((s, c) => s + (stats.get(c.id)?.due || 0), 0));
  const yearDocs = data.docs.filter((d) => d.type === "invoice" && docCounts(d) && (d.issueDate || "").startsWith(year));
  const yearBilled = round2(yearDocs.reduce((s, d) => s + (inBase(d, docTotals(d).total, base) ?? 0), 0));

  const customers = useMemo(() => {
    const needle = fold(q.trim());
    return data.customers
      .filter((c) => !needle || fold(`${c.name} ${c.company || ""} ${c.email || ""} ${c.phone || ""}`).includes(needle))
      .sort((a, b) => (stats.get(b.id)?.billed || 0) - (stats.get(a.id)?.billed || 0) || a.name.localeCompare(b.name));
  }, [data.customers, q, stats]);

  const [catTab, setCatTab] = useState<"all" | "used" | "unused" | "archived">("all");
  const [catCategory, setCatCategory] = useState("");
  const uses = useMemo(() => catalogUsage(data.catalog, data.docs), [data.catalog, data.docs]);
  const categories = useMemo(() => catalogCategories(data.catalog), [data.catalog]);
  const catalog = useMemo(() => {
    const needle = fold(q.trim());
    const docsOf = (id: string) => uses.get(id)?.docs || 0;
    return data.catalog
      .filter((it) =>
        catTab === "archived"
          ? catalogArchived(it)
          : !catalogArchived(it) && (catTab === "used" ? docsOf(it.id) > 0 : catTab === "unused" ? docsOf(it.id) === 0 : true),
      )
      .filter((it) => !catCategory || fold(catalogCategory(it).trim()) === fold(catCategory))
      .filter((it) => !needle || fold(`${it.name} ${it.description || ""} ${catalogCategory(it)}`).includes(needle))
      .sort((a, b) => a.name.localeCompare(b.name, "es"));
  }, [data.catalog, q, catTab, catCategory, uses]);
  const activeCount = data.catalog.filter((it) => !catalogArchived(it)).length;
  const archivedCount = data.catalog.length - activeCount;

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <Segment
        items={[
          { id: "clientes", label: `Clientes · ${data.customers.length}` },
          { id: "catalogo", label: `Catálogo · ${activeCount}` },
        ]}
        value={view}
        onChange={(v) => {
          setView(v as "clientes" | "catalogo");
          setQ("");
        }}
      />

      {view === "clientes" ? (
        <>
          <PillButton label="Nuevo cliente" icon="plus" onPress={() => ui.open({ kind: "customerForm" })} />
          <KpiGrid
            items={[
              { label: "Por cobrar", value: ngMoneyShort(owed, base), sub: owing.length ? `${owing.length} cliente${owing.length === 1 ? " te debe" : "s te deben"}` : "Nadie te debe", tone: owed ? "warning" : "success" },
              { label: `Facturado en ${year}`, value: ngMoneyShort(yearBilled, base), sub: `${yearDocs.length} factura${yearDocs.length === 1 ? "" : "s"}` },
            ]}
          />
          <SearchBar value={q} onChangeText={setQ} placeholder="Nombre, empresa, correo o teléfono…" />
          {customers.length ? (
            <Animated.View>
              <NgList>
                {customers.map((c) => {
                  const s = stats.get(c.id);
                  return (
                    <NgRow
                      key={c.id}
                      prefix={<CustomerAvatar name={c.name} />}
                      title={c.company || c.name}
                      description={c.company ? c.name : c.email || c.phone || "Sin datos de contacto"}
                      onPress={() => ui.open({ kind: "customer", id: c.id })}
                      right={<Text className="text-[13px] font-bold text-foreground">{ngMoneyShort(s?.billed || 0, base)}</Text>}
                      rightSub={s?.due ? `debe ${ngMoneyShort(s.due, base)}${s.overdue ? " · vencida" : ""}` : "al día"}
                    />
                  );
                })}
              </NgList>
            </Animated.View>
          ) : (
            <Widget>
              <EmptyCard
                icon="persons"
                title={q ? "Nadie coincide" : "Todavía no hay clientes"}
                description="Guarda sus datos una vez y aparecen solos en cada factura."
                action={!q ? <PillButton label="Nuevo cliente" icon="plus" size="sm" onPress={() => ui.open({ kind: "customerForm" })} /> : undefined}
              />
            </Widget>
          )}
        </>
      ) : (
        <>
          <PillButton label="Nuevo servicio" icon="plus" onPress={() => ui.open({ kind: "catalog" })} />
          <ChipGroup
            options={[
              { id: "all", label: `Activos · ${activeCount}` },
              { id: "used", label: "Usados" },
              { id: "unused", label: "Sin usar" },
              ...(archivedCount ? [{ id: "archived", label: `Archivados · ${archivedCount}` }] : []),
            ]}
            value={catTab}
            onChange={(v) => setCatTab(String(v) as "all" | "used" | "unused" | "archived")}
          />
          {categories.length ? (
            <ChipGroup
              options={[{ id: "", label: "Todas" }, ...categories.map((c) => ({ id: c.name, label: `${c.name} · ${c.n}` }))]}
              value={catCategory}
              onChange={(v) => setCatCategory(String(v))}
            />
          ) : null}
          <SearchBar value={q} onChangeText={setQ} placeholder="Buscar en el catálogo…" />
          {catalog.length ? (
            <NgList>
              {catalog.map((it) => {
                const u = uses.get(it.id);
                return (
                  <NgRow
                    key={it.id}
                    icon="box"
                    title={it.name}
                    description={[
                      catalogCategory(it),
                      u?.docs ? `en ${u.docs} ${u.docs === 1 ? "documento" : "documentos"}` : "aún sin usar",
                      catalogTaxed(it) ? "con impuesto" : "",
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                    right={catalogPrice({ ...it, currency: it.currency || base })}
                    rightSub={u?.billedYear ? `${ngMoneyShort(round2(u.billedYear), it.currency || base)} este año` : undefined}
                    onPress={() => ui.open({ kind: "catalog", id: it.id })}
                  />
                );
              })}
            </NgList>
          ) : (
            <Widget>
              <EmptyCard
                icon="box"
                title={q ? "Nada coincide" : "El catálogo está vacío"}
                description="Guarda lo que vendes con su precio y añádelo a una factura con un toque."
              />
            </Widget>
          )}
        </>
      )}
    </Animated.View>
  );
}

// ── Ficha del cliente ──

function ContactButton({ icon, label, onPress }: { icon: IoniconName; label: string; onPress: () => void }): JSX.Element {
  const accent = useThemeColor("accent");
  return (
    <ScalePressable
      onPress={() => {
        void hapticTap();
        onPress();
      }}
      scaleTo={0.95}
      accessibilityLabel={label}
      className="flex-1 items-center gap-1.5 rounded-[18px] border border-border bg-surface-secondary py-2.5"
    >
      <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="h-8 w-8 items-center justify-center rounded-xl">
        <PortalIcon name={icon} size={15} color={accent} />
      </View>
      <Text className="text-[11px] font-semibold text-foreground">{label}</Text>
    </ScalePressable>
  );
}

export function CustomerHoja({ id }: { id: string }): JSX.Element {
  const { data } = useNegocio();
  const ui = useNgUi();
  const router = useRouter();
  const muted = useThemeColor("muted");
  const c = data?.customers.find((x) => x.id === id) || null;

  if (!data || !c) {
    return (
      <Hoja open onClose={ui.close} title="Cliente no encontrado">
        <EmptyCard icon="persons" title="Ya no existe" description="Puede que se haya borrado desde el panel web." />
      </Hoja>
    );
  }

  const base = data.settings.currency || "USD";
  const s = customerStats(data, c.id);
  const phoneDigits = (c.phone || "").replace(/[^\d+]/g, "");
  const mailto = safeMailtoUrl(c.email);
  const web = safeWebsiteUrl(c.website);
  const projects = data.projects.filter((p) => p.customerId === c.id);
  const pages = data.pages.filter((p) => p.customerId === c.id);
  const docs = [...s.docs].sort((a, b) => (b.issueDate || b.createdAt || "").localeCompare(a.issueDate || a.createdAt || ""));
  const firstName = (c.name || "").split(" ")[0] || "este cliente";
  const fromLeads = (data.leads || []).filter((l) => l.customerId === c.id);

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Cliente"
      title={c.company || c.name}
      subtitle={c.company ? c.name : c.email || undefined}
      footer={
        <View className="w-full flex-row items-center gap-2">
          <PillButton label="Editar" icon="pencil" size="sm" variant="secondary" onPress={() => ui.open({ kind: "customerForm", id: c.id })} />
          <View className="flex-1" />
          <PillButton label="Cotización" size="sm" variant="secondary" onPress={() => ui.open({ kind: "newdoc", type: "quote", customerId: c.id })} />
          <PillButton label="Factura" icon="plus" size="sm" onPress={() => ui.open({ kind: "newdoc", type: "invoice", customerId: c.id })} />
        </View>
      }
    >
      <View className="flex-row items-center gap-3">
        <CustomerAvatar name={c.name} size={52} />
        <View className="min-w-0 flex-1 gap-1">
          {c.taxId ? <Text className="text-[12px] text-muted">{`RIF / NIF ${c.taxId}`}</Text> : null}
          {c.address ? (
            <Text className="text-[12px] leading-[17px] text-muted" numberOfLines={2}>
              {c.address.split("\n").join(", ")}
            </Text>
          ) : null}
          <Text className="text-[12px] text-muted">{`Le facturas en ${c.currency || base}`}</Text>
        </View>
      </View>

      {phoneDigits || mailto || web ? (
        <View className="flex-row gap-2">
          {phoneDigits ? <ContactButton icon="handset" label="Llamar" onPress={() => void Linking.openURL(`tel:${phoneDigits}`)} /> : null}
          {phoneDigits ? (
            <ContactButton icon="logo-whatsapp" label="WhatsApp" onPress={() => void Linking.openURL(`https://wa.me/${phoneDigits.replace(/^\+/, "")}`)} />
          ) : null}
          {mailto ? <ContactButton icon="envelope" label="Correo" onPress={() => void Linking.openURL(mailto)} /> : null}
          {web ? <ContactButton icon="globe" label="Web" onPress={() => void openSafeHttpUrl(web)} /> : null}
        </View>
      ) : null}

      <KpiGrid
        items={[
          { label: "Facturado", value: ngMoneyShort(s.billed, base), sub: s.billed ? `${Math.round((s.settled / s.billed) * 100)} % pagado` : "Aún nada" },
          { label: "Cobrado", value: ngMoneyShort(s.collected, base), sub: "De sus facturas", tone: "success" },
          {
            label: "Por cobrar",
            value: ngMoneyShort(s.due, base),
            sub: s.overdue ? `${s.overdue} vencida${s.overdue === 1 ? "" : "s"}` : s.pending ? `${s.pending} pendiente${s.pending === 1 ? "" : "s"}` : "Al día",
            tone: s.overdue ? "danger" : s.due ? "warning" : "default",
          },
          { label: "Documentos", value: s.docs.length, sub: `${s.quotes} cotizaci${s.quotes === 1 ? "ón" : "ones"}` },
        ]}
      />

      <View className="gap-2">
        <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{`Documentos · ${docs.length}`}</Text>
        {docs.length ? (
          <NgList>
            {docs.slice(0, 25).map((d) => {
              const st = docStatus(d, undefined, data.pub?.[d.id]);
              const meta = NG_DOC_STATUS[st] || { label: st, tone: "default" as const };
              const t = docTotals(d);
              return (
                <NgRow
                  key={d.id}
                  icon={d.type === "invoice" ? "file-dollar" : d.type === "receipt" ? "receipt" : "file-text"}
                  color={DOC_TYPE_COLOR[d.type]}
                  title={d.number || "Borrador"}
                  description={[d.title || DOC_WORD[d.type], d.issueDate ? formatShortDate(d.issueDate) : ""].filter(Boolean).join(" · ")}
                  right={
                    <View className="items-end gap-1">
                      <Text className="text-[13px] font-bold text-foreground">{ngMoney(st === "partial" || st === "overdue" ? t.due : t.total, d.currency || base)}</Text>
                      <Tone label={meta.label} tone={meta.tone} />
                    </View>
                  }
                  onPress={() => ui.open({ kind: "doc", id: d.id })}
                />
              );
            })}
          </NgList>
        ) : (
          <EmptyCard icon="file-text" title={`Nada con ${firstName} todavía`} description="Sus datos ya salen solos en la factura." />
        )}
      </View>

      {fromLeads.length ? (
        <View className="gap-2">
          <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">Llegó como lead</Text>
          <NgList>
            {fromLeads.map((l) => (
              <NgRow
                key={l.id}
                icon={sourceOf(l).icon}
                color={sourceOf(l).color}
                title={l.interest || leadName(l)}
                description={`${sourceOf(l).label} · ${stageOf(l).label}${l.createdOn ? ` · desde el ${formatShortDate(l.createdOn)}` : ""}`}
                onPress={() => ui.open({ kind: "lead", id: l.id })}
                right={<PortalIcon name="chevron-right" size={13} color={muted} />}
              />
            ))}
          </NgList>
        </View>
      ) : null}

      {projects.length ? (
        <View className="gap-2">
          <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{`Proyectos · ${projects.length}`}</Text>
          <NgList>
            {projects.map((p) => (
              <NgRow
                key={p.id}
                icon="briefcase"
                color={NG_PROJECT_STATUS[p.status]?.color}
                title={p.name}
                description={`${projectCode(p)} · ${NG_PROJECT_STATUS[p.status]?.label || p.status} · ${projectProgress(p, data)} %`}
                onPress={() => ui.open({ kind: "project", id: p.id })}
                right={<PortalIcon name="chevron-right" size={13} color={muted} />}
              />
            ))}
          </NgList>
        </View>
      ) : null}

      {pages.length ? (
        <View className="gap-2">
          <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{`Páginas · ${pages.length}`}</Text>
          <NgList>
            {pages.map((p) => (
              <NgRow
                key={p.id}
                icon="square-article"
                title={pageTitle(p)}
                onPress={() => {
                  ui.close();
                  router.push({ pathname: "/pagina", params: { id: p.id } });
                }}
              />
            ))}
          </NgList>
        </View>
      ) : null}

      <PillButton label="Nuevo proyecto para este cliente" icon="briefcase" size="sm" variant="secondary" onPress={() => ui.open({ kind: "project", customerId: c.id })} />

      {c.notes ? (
        <FormCard title="Notas" icon="pencil">
          <Text className="text-[13px] leading-[19px] text-foreground">{c.notes}</Text>
        </FormCard>
      ) : null}
    </Hoja>
  );
}

// ── Alta y edición de cliente ──

export function CustomerFormHoja({ id }: { id?: string | null }): JSX.Element {
  const { data, put, remove } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const existing = id ? data?.customers.find((c) => c.id === id) || null : null;
  const [c, setC] = useState<NgCustomer>(
    () =>
      existing ?? {
        id: ngUid(),
        name: "",
        company: "",
        email: "",
        phone: "",
        website: "",
        taxId: "",
        address: "",
        currency: data?.settings.currency || "USD",
        notes: "",
      },
  );
  const [err, setErr] = useState<string | null>(null);

  if (!data) {
    return (
      <Hoja open onClose={ui.close} title="Negocio">
        {null}
      </Hoja>
    );
  }

  const set = (patch: Partial<NgCustomer>) => {
    setC({ ...c, ...patch });
    setErr(null);
  };

  function save(): void {
    const final: NgCustomer = {
      ...c,
      name: (c.name || "").trim(),
      company: (c.company || "").trim(),
      email: (c.email || "").trim(),
      phone: (c.phone || "").trim(),
      website: (c.website || "").trim(),
      taxId: (c.taxId || "").trim(),
      address: (c.address || "").trim(),
      notes: (c.notes || "").trim(),
    };
    if (!final.name) {
      setErr("Escribe el nombre de la persona de contacto.");
      return;
    }
    if (final.email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(final.email)) {
      setErr("Ese correo no parece válido.");
      return;
    }
    put("customers", final);
    void hapticSuccess();
    toast.show({ label: existing ? "Cliente actualizado." : "Cliente guardado.", variant: "success" });
    ui.open({ kind: "customer", id: final.id });
  }

  return (
    <Hoja
      open
      onClose={() => (existing ? ui.open({ kind: "customer", id: existing.id }) : ui.close())}
      eyebrow={existing ? "Editar cliente" : "Nuevo cliente"}
      title={c.company || c.name || "Cliente"}
      subtitle="Sus datos salen solos en cada factura"
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar cliente"
              onPress={() =>
                confirmAction({
                  title: "Eliminar cliente",
                  message: `¿Eliminar a ${existing.name}? Sus documentos se quedan como están.`,
                  onConfirm: () => {
                    remove("customers", existing.id);
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label="Guardar" icon="check" size="sm" onPress={save} />
        </View>
      }
    >
      <FormCard title="Contacto" icon="person">
        <FieldBox label="Nombre" required value={c.name} onChangeText={(v) => set({ name: v })} placeholder="María Pérez" maxLength={120} error={err || undefined} />
        <FieldBox label="Empresa" value={c.company || ""} onChangeText={(v) => set({ company: v })} placeholder="Empresa C.A." maxLength={120} />
        <FieldBox label="Correo" value={c.email || ""} onChangeText={(v) => set({ email: v })} keyboardType="email-address" autoCapitalize="none" maxLength={160} />
        <FieldBox label="Teléfono" value={c.phone || ""} onChangeText={(v) => set({ phone: v })} keyboardType="phone-pad" placeholder="+58 412 1234567" maxLength={60} />
        <FieldBox label="Web" value={c.website || ""} onChangeText={(v) => set({ website: v })} autoCapitalize="none" placeholder="empresa.com" maxLength={160} />
      </FormCard>
      <FormCard title="Facturación" icon="file-dollar">
        <FieldBox label="RIF, cédula o NIF" value={c.taxId || ""} onChangeText={(v) => set({ taxId: v })} placeholder="J-12345678-9" maxLength={60} />
        <FieldBox label="Dirección" value={c.address || ""} onChangeText={(v) => set({ address: v })} multiline maxLength={400} />
        <ChipGroup
          label="Moneda en la que le facturas"
          options={NG_CURRENCY_CODES.map((k) => ({ id: k, label: k }))}
          value={c.currency || data.settings.currency || "USD"}
          onChange={(v) => set({ currency: String(v) })}
        />
        <FieldBox label="Notas" value={c.notes || ""} onChangeText={(v) => set({ notes: v })} multiline hint="Solo las ves tú." maxLength={4000} />
      </FormCard>
    </Hoja>
  );
}

// ── Catálogo ──

export function CatalogHoja({ id }: { id?: string | null }): JSX.Element {
  const { data, put, remove, uploadFile } = useNegocio();
  const undo = useUndoToast();
  const ui = useNgUi();
  const { toast } = useToast();
  const existing = id ? data?.catalog.find((x) => x.id === id) || null : null;
  const [it, setIt] = useState<NgCatalogItem>(
    () => existing ?? { id: ngUid(), name: "", description: "", price: 0, currency: data?.settings.currency || "USD", image: "" },
  );
  const [price, setPrice] = useState(existing?.price ? amountText(Number(existing.price)) : "");
  const [err, setErr] = useState<string | null>(null);
  const [uploading, setUploading] = useState(false);

  if (!data) {
    return (
      <Hoja open onClose={ui.close} title="Negocio">
        {null}
      </Hoja>
    );
  }

  function save(): void {
    const name = (it.name || "").trim();
    if (!name) {
      setErr("Ponle nombre al servicio.");
      return;
    }
    const next: NgCatalogItem = { ...it, name, description: (it.description || "").trim(), price: round2(parseAmount(price)) };
    // Como el escritorio: lo vacío no se guarda (categoría, unidad) y lo falso tampoco.
    const cat = catalogCategory(next).trim();
    if (cat) next.category = cat;
    else delete next.category;
    if (!catalogUnit(next)) delete next.unit;
    if (!catalogTaxed(next)) delete next.taxed;
    if (!catalogArchived(next)) delete next.archived;
    put("catalog", next);
    void hapticSuccess();
    toast.show({ label: existing ? "Servicio actualizado." : "Servicio guardado en el catálogo.", variant: "success" });
    ui.close();
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow={existing ? "Editar servicio" : "Nuevo servicio"}
      title={it.name.trim() || "Servicio"}
      subtitle="Se añade a una factura con un toque"
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing ? (
            <PillButton
              label={catalogArchived(existing) ? "Recuperar" : "Archivar"}
              icon={catalogArchived(existing) ? "arrow-rotate-right" : "box"}
              size="sm"
              variant="secondary"
              onPress={() => {
                const on = !catalogArchived(existing);
                const next: NgCatalogItem = { ...existing };
                if (on) next.archived = true;
                else delete next.archived;
                put("catalog", next);
                toast.show({ label: on ? "Archivado: ya no se ofrece al facturar, pero conserva su historial." : "Servicio recuperado.", variant: "success" });
                ui.close();
              }}
            />
          ) : null}
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar servicio"
              onPress={() => {
                const snapshot = existing;
                remove("catalog", snapshot.id);
                ui.close();
                undo({
                  label: `«${snapshot.name}» quitado del catálogo`,
                  description: "Las facturas que ya lo usan no cambian.",
                  undoneLabel: "Servicio recuperado.",
                  onUndo: () => put("catalog", snapshot),
                });
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label="Guardar" icon="check" size="sm" onPress={save} />
        </View>
      }
    >
      <FieldBox
        label="Nombre"
        required
        value={it.name}
        onChangeText={(v) => {
          setIt({ ...it, name: v });
          setErr(null);
        }}
        placeholder="Diseño de interfaz"
        maxLength={160}
        error={err || undefined}
      />
      <FieldBox label="Descripción" value={it.description || ""} onChangeText={(v) => setIt({ ...it, description: v })} multiline placeholder="Lo que incluye, en una línea." maxLength={1000} />
      <FieldBox label="Precio" value={price} onChangeText={setPrice} keyboardType="decimal-pad" placeholder="0,00" />
      <ChipGroup label="Moneda" options={NG_CURRENCY_CODES.map((k) => ({ id: k, label: k }))} value={it.currency || data.settings.currency || "USD"} onChange={(v) => setIt({ ...it, currency: String(v) })} />
      <ChipGroup
        label="Cómo se cobra"
        options={UNITS.map(([k, label]) => ({ id: k || "fijo", label }))}
        value={catalogUnit(it) || "fijo"}
        onChange={(v) => setIt({ ...it, unit: String(v) === "fijo" ? "" : String(v) })}
      />
      <FieldBox
        label="Categoría"
        value={catalogCategory(it)}
        onChangeText={(v) => setIt({ ...it, category: v })}
        placeholder="Diseño, Desarrollo…"
        maxLength={60}
      />
      {catalogCategories(data.catalog).length ? (
        <ChipGroup
          options={catalogCategories(data.catalog).map((c) => ({ id: c.name, label: c.name }))}
          value={catalogCategory(it)}
          onChange={(v) => setIt({ ...it, category: String(v) })}
          allowEmpty
        />
      ) : null}
      <SwitchRow
        label="Lleva impuesto"
        description="Al ponerlo en un documento sin impuesto, se le añade el de tu negocio."
        value={catalogTaxed(it)}
        onChange={(v) => setIt({ ...it, taxed: v })}
      />
      <View className="gap-2">
        <Text className="text-[12px] font-semibold text-foreground">Foto</Text>
        {typeof it.image === "string" && it.image ? <NgPanelImage url={it.image} aspectRatio={16 / 10} label="Foto del servicio" /> : null}
        <View className="flex-row gap-2">
          <PillButton
            label={it.image ? "Cambiar foto" : "Añadir foto"}
            icon="camera"
            size="sm"
            variant="secondary"
            isLoading={uploading}
            onPress={() => {
              void (async () => {
                const src = await chooseSource("Foto del servicio");
                if (!src) return;
                try {
                  const photo = await pickPhoto(src);
                  if (!photo) return;
                  setUploading(true);
                  const up = await uploadFile(photo, { kind: "photo", ownerTable: "crm_catalog", ownerId: it.id });
                  setIt((prev) => ({ ...prev, image: fileUrlOf(up) }));
                } catch (e) {
                  toast.show({ label: e instanceof Error ? e.message : "No se pudo subir la foto.", variant: "danger" });
                } finally {
                  setUploading(false);
                }
              })();
            }}
          />
          {it.image ? <PillButton label="Quitar" icon="trash-bin" size="sm" variant="danger-soft" onPress={() => setIt({ ...it, image: "" })} /> : null}
        </View>
        <Text className="text-[11px] text-muted">Sale junto a la línea en tus documentos.</Text>
      </View>
    </Hoja>
  );
}
