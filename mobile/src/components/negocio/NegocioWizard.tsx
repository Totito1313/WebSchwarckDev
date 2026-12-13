// Asistente para crear (o terminar un borrador de) factura, cotización o propuesta.
//
// Cinco pasos, como un onboarding: cliente y plantilla sugerida → conceptos y
// bloques → condiciones → vista previa (la hoja real, la misma del PDF) y firma →
// guardar y enviar (en su app con aviso, por WhatsApp con el enlace, o el PDF).
// Si se cierra a medias con algo escrito, queda como borrador (con «Deshacer»).

import { SearchField, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useState } from "react";
import { Share, Text, View, useWindowDimensions } from "react-native";
import Animated, { FadeIn, FadeInDown } from "react-native-reanimated";

import { SlideButton } from "@/components/PortalActions";
import { StepHoja, useUndoToast } from "@/components/PortalFlow";
import type { FlowStep } from "@/components/PortalFlow";
import { DateField } from "@/components/PortalPickers";
import {
  FieldBox,
  FormCard,
  PillButton,
  PortalIcon,
  PortalSwitch,
  ScalePressable,
  Segment,
  SwitchRow,
  TagPill,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { addDaysIso, formatShortDate, todayIso } from "@/lib/format";
import {
  DOC_WORD,
  NG_CURRENCY_CODES,
  amountText,
  docTotals,
  fold,
  initials,
  isSignable,
  newDocFor,
  ngMoney,
  ngUid,
  parseAmount,
} from "@/lib/negocio-calc";
import {
  PROPOSAL_TEMPLATES,
  applyProposalTemplate,
  blockHasContent,
  proposalBlocks,
} from "@/lib/negocio-proposals";
import {
  docPublicUrl,
  firstNameOf,
  makeDocPdf,
  openWhatsApp,
  portalOfCustomer,
  publishDocToPortal,
  shareDocPdf,
  whatsappMessage,
} from "@/lib/negocio-send";
import { SHEET_ACCENTS } from "@/lib/negocio-sheet";
import { useNegocio } from "@/lib/negocio-store";
import type { NgCatalogItem, NgCustomer, NgData, NgDoc, NgDocItem } from "@/lib/negocio-types";
import { catalogArchived, catalogPrice, catalogTaxed, catalogUnit } from "@/lib/negocio-ajustes";
import { hapticSuccess, hapticTap, usePortal } from "@/lib/portal-store";

import { useNgUi } from "./NegocioKit";
import { ProposalBlocksEditor } from "./NegocioProposal";
import { SheetPreview, SheetPreviewModal } from "./SheetPreview";
import { useToast } from "@/components/PortalToast";

type DocKind = "invoice" | "quote" | "proposal";

const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v)) as T;
const TITLE: Record<DocKind, string> = {
  invoice: "Factura",
  quote: "Cotización",
  proposal: "Propuesta",
};
const ACCENT_LABEL: Record<string, string> = {
  ink: "Tinta",
  cyan: "Cian",
  blue: "Azul",
  green: "Verde",
  violet: "Violeta",
  orange: "Naranja",
};

// ── Plantillas sugeridas ──

interface Suggestion {
  id: string;
  label: string;
  note: string;
  icon: IoniconName;
  /** Lo que la plantilla pone en el documento (conceptos, bloques, condiciones). */
  apply: (base: NgDoc) => NgDoc;
}

const docDate = (d: NgDoc): string => String(d.issueDate || d.createdAt || "");

/** Copia el contenido de otro documento (conceptos, condiciones, bloques), no su identidad. */
function copyContent(from: NgDoc, onto: NgDoc, keepBlocks: boolean): NgDoc {
  const src = clone(from);
  return {
    ...onto,
    items: (src.items || []).map((it) => ({ ...it, id: ngUid() })),
    discount: src.discount ?? null,
    tax: src.tax ?? null,
    withholding: src.withholding ?? null,
    shipping: src.shipping ?? null,
    payment: (src.payment as NgDoc["payment"]) ?? onto.payment,
    notes: src.notes ?? onto.notes,
    sections: ((src.sections as { title?: string; body?: string }[] | undefined) || []).map(
      (s) => ({ ...s, id: ngUid() })
    ),
    signature: src.signature,
    style: src.style ?? onto.style,
    ...(keepBlocks
      ? {
          title: src.title || onto.title,
          blocks: proposalBlocks(src).map((b) => ({
            ...b,
            id: ngUid(),
            items: (b.items || []).map((x) => ({ ...x, id: ngUid() })),
          })),
        }
      : null),
  };
}

/** La plantilla que pide lo que el lead dijo que le interesa («una web», «una app»…). */
function templateFor(hint: string): string {
  const t = fold(hint);
  if (!t) return "";
  if (/\b(web|pagina|landing|sitio|tienda en linea|ecommerce|e-commerce|catalogo)\b/.test(t)) return "web";
  if (/\b(app|apps|aplicacion|android|ios|movil)\b/.test(t)) return "app";
  if (/\b(marca|logo|logotipo|identidad|branding)\b/.test(t)) return "brand";
  return "";
}

function suggestionsFor(
  data: NgData,
  type: DocKind,
  customerId: string,
  /** Lo que le interesa al lead del que sale: pone primero la plantilla que encaja. */
  hint = ""
): { list: Suggestion[]; suggested: string } {
  const list: Suggestion[] = [];
  const mine = data.docs
    .filter((d) => d.customerId && d.customerId === customerId && d.status !== "void")
    .sort((a, b) => docDate(b).localeCompare(docDate(a)));
  const name = firstNameOf(data.customers.find((c) => c.id === customerId)?.name);

  if (type === "invoice") {
    for (const q of mine
      .filter((d) => isSignable(d) && d.status === "accepted" && !d.invoiceId)
      .slice(0, 3)) {
      list.push({
        id: `from-${q.id}`,
        label: `Desde ${DOC_WORD[String(q.type)]?.toLowerCase() || "cotización"} ${q.number || "aceptada"}`,
        note: `Aceptada · ${ngMoney(docTotals(q).total, q.currency || "USD")} · mismas líneas`,
        icon: "file-check",
        apply: (base) => ({
          ...copyContent(q, base, false),
          fromQuoteId: q.id,
          fromQuote: q.number || "",
        }),
      });
    }
  }
  const last = mine.find((d) => d.type === type);
  if (last) {
    list.push({
      id: `last-${last.id}`,
      label: `Como la última${name ? ` de ${name}` : ""}`,
      note: `${last.number || "Borrador"} · ${ngMoney(docTotals(last).total, last.currency || "USD")}${type === "proposal" && last.title ? ` · ${last.title}` : ""}`,
      icon: "clock-arrow-rotate-left",
      apply: (base) => copyContent(last, base, type === "proposal"),
    });
  }
  if (type === "proposal") {
    const fit = templateFor(hint);
    const entries = Object.entries(PROPOSAL_TEMPLATES).sort(([a], [b]) => Number(b === fit) - Number(a === fit));
    for (const [k, t] of entries) {
      list.push({
        id: `tpl-${k}`,
        label: t.label,
        note: t.note,
        icon: t.icon,
        apply: (base) => applyProposalTemplate(base, k, true),
      });
    }
  } else {
    list.push({
      id: "blank",
      label: "En blanco",
      note: "Conceptos y condiciones desde cero",
      icon: "file-plus",
      apply: (base) => base,
    });
  }
  return { list, suggested: list[0]?.id || "" };
}

// ── Conceptos ──

type Drafts = Record<string, { qty: string; price: string }>;

function ItemsEditor({
  doc,
  drafts,
  setDrafts,
  setDoc,
  data,
}: {
  doc: NgDoc;
  drafts: Drafts;
  setDrafts: (update: (prev: Drafts) => Drafts) => void;
  setDoc: (update: (prev: NgDoc) => NgDoc) => void;
  data: NgData;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const cur = doc.currency || "USD";
  const [catalogAll, setCatalogAll] = useState(false);
  const items = doc.items || [];

  const patchItem = (id: string, p: Partial<NgDocItem>) =>
    setDoc((prev) => ({
      ...prev,
      items: (prev.items || []).map((it) => (it.id === id ? { ...it, ...p } : it)),
    }));
  const add = (from?: NgCatalogItem) => {
    const it: NgDocItem = {
      id: ngUid(),
      name: from?.name || "",
      description: from?.description || "",
      qty: 1,
      price: Number(from?.price) || 0,
    };
    // Como `line_from` del escritorio: la línea recuerda su servicio, su unidad y su foto.
    if (from) {
      it.catalogId = from.id;
      if (catalogUnit(from)) it.unit = catalogUnit(from);
      if (typeof from.image === "string" && from.image) it.image = from.image;
    }
    setDoc((prev) => {
      const list = prev.items || [];
      // Un servicio con impuesto lo añade al documento si aún no lo lleva (el del negocio).
      const s = data.settings;
      const tax =
        from && catalogTaxed(from) && !prev.tax && prev.type !== "receipt"
          ? { label: String(s.taxLabel || "").trim() || "IVA", rate: Number.isFinite(Number(s.taxRate)) ? Number(s.taxRate) : 16 }
          : prev.tax;
      // Si el único concepto está vacío, el del catálogo ocupa su lugar.
      if (from && list.length === 1 && !list[0].name && !(Number(list[0].price) > 0))
        return { ...prev, tax, items: [it] };
      return { ...prev, tax, items: [...list, it] };
    });
    void hapticTap();
  };
  const offered = data.catalog.filter((c) => !catalogArchived(c));
  const catalog = catalogAll ? offered : offered.slice(0, 8);

  return (
    <View className="gap-3">
      {items.map((it, i) => {
        const d = drafts[it.id] || {
          qty: String(it.qty ?? 1),
          price: it.price ? amountText(Number(it.price)) : "",
        };
        const qty = parseAmount(d.qty);
        const price = parseAmount(d.price);
        return (
          <Animated.View
            key={it.id}
            entering={FadeInDown.duration(170)}
            className="gap-2 rounded-2xl border border-border bg-surface-secondary p-3"
          >
            <View className="flex-row items-center justify-between">
              <Text className="text-[11px] font-bold uppercase tracking-[0.6px] text-muted">
                Concepto {i + 1}
              </Text>
              <View className="flex-row items-center gap-2">
                <Text className="text-[12.5px] font-semibold text-foreground">
                  {ngMoney(qty * price, cur)}
                </Text>
                {items.length > 1 ? (
                  <ScalePressable
                    onPress={() =>
                      setDoc((prev) => ({
                        ...prev,
                        items: (prev.items || []).filter((x) => x.id !== it.id),
                      }))
                    }
                    scaleTo={0.9}
                    hitSlop={6}
                    accessibilityLabel={`Quitar concepto ${i + 1}`}
                    className="h-7 w-7 items-center justify-center rounded-full bg-surface"
                  >
                    <PortalIcon name="xmark" size={12} color={muted} />
                  </ScalePressable>
                ) : null}
              </View>
            </View>
            <FieldBox
              value={it.name}
              onChangeText={(v) => patchItem(it.id, { name: v })}
              placeholder="Qué haces o vendes"
            />
            <FieldBox
              value={it.description || ""}
              onChangeText={(v) => patchItem(it.id, { description: v })}
              placeholder="Detalle (opcional)"
            />
            <View className="flex-row gap-2">
              <View className="w-[30%]">
                <FieldBox
                  label="Cant."
                  value={d.qty}
                  onChangeText={(v) =>
                    setDrafts((prev) => ({ ...prev, [it.id]: { ...d, qty: v } }))
                  }
                  keyboardType="decimal-pad"
                />
              </View>
              <View className="flex-1">
                <FieldBox
                  label={`Precio (${cur})`}
                  value={d.price}
                  onChangeText={(v) =>
                    setDrafts((prev) => ({ ...prev, [it.id]: { ...d, price: v } }))
                  }
                  keyboardType="decimal-pad"
                  placeholder="0,00"
                />
              </View>
            </View>
          </Animated.View>
        );
      })}
      <PillButton
        label="Añadir concepto"
        icon="plus"
        size="sm"
        variant="secondary"
        onPress={() => add()}
      />
      {offered.length ? (
        <View className="gap-1.5">
          <Text className="text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
            Del catálogo
          </Text>
          <View className="flex-row flex-wrap gap-1.5">
            {catalog.map((c) => (
              <ScalePressable
                key={c.id}
                onPress={() => add(c)}
                scaleTo={0.96}
                accessibilityLabel={`Añadir ${c.name}`}
                className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5"
              >
                <PortalIcon name="plus" size={11} color={muted} />
                <Text className="text-[12px] font-medium text-foreground" numberOfLines={1}>
                  {c.name} · {catalogPrice({ ...c, currency: c.currency || cur })}
                </Text>
              </ScalePressable>
            ))}
            {offered.length > 8 ? (
              <TagPill
                label={catalogAll ? "Ver menos" : `Ver los ${offered.length}`}
                active={false}
                onPress={() => setCatalogAll((v) => !v)}
              />
            ) : null}
          </View>
        </View>
      ) : null}
    </View>
  );
}

function TotalsCard({ doc }: { doc: NgDoc }): JSX.Element {
  const t = docTotals(doc);
  const cur = doc.currency || "USD";
  const row = (label: string, value: string, strong = false) => (
    <View className="flex-row items-center justify-between">
      <Text className={`text-[12.5px] ${strong ? "font-bold text-foreground" : "text-muted"}`}>
        {label}
      </Text>
      <Text
        className={`${strong ? "text-[16px] font-bold" : "text-[12.5px] font-semibold"} text-foreground`}
      >
        {value}
      </Text>
    </View>
  );
  return (
    <View className="gap-1.5 rounded-[20px] border border-border bg-surface-secondary p-3.5">
      {row("Subtotal", ngMoney(t.subtotal, cur))}
      {t.discount ? row("Descuento", ngMoney(-t.discount, cur)) : null}
      {t.tax
        ? row(
            `${String(doc.tax?.label || "Impuesto")} ${Number(doc.tax?.rate) || 0} %`,
            ngMoney(t.tax, cur)
          )
        : null}
      {t.withholding ? row("Retención", ngMoney(-t.withholding, cur)) : null}
      {t.shipping
        ? row(String(doc.shipping?.label || "Otro cargo"), ngMoney(t.shipping, cur))
        : null}
      {row("Total", ngMoney(t.total, cur), true)}
    </View>
  );
}

// ── Canales de envío ──

type Channel = "portal" | "whatsapp" | "pdf";
type PhaseId = "save" | "link" | "portal" | "pdf";
type PhaseState = "wait" | "run" | "done" | "error";

function ChannelRow({
  icon,
  color,
  title,
  description,
  value,
  onChange,
  disabled = false,
}: {
  icon: IoniconName;
  color: string;
  title: string;
  description: string;
  value: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
}): JSX.Element {
  return (
    <ScalePressable
      onPress={() => {
        if (!disabled) onChange(!value);
      }}
      disabled={disabled}
      scaleTo={0.98}
      accessibilityLabel={`${title}: ${value ? "sí" : "no"}`}
      className={`flex-row items-center gap-3 rounded-2xl border px-3.5 py-3 ${value && !disabled ? "border-accent bg-surface" : "border-border bg-surface-secondary"} ${disabled ? "opacity-55" : ""}`}
    >
      <View
        style={{ backgroundColor: hexWithAlpha(color, 0.15) }}
        className="h-10 w-10 items-center justify-center rounded-xl"
      >
        <PortalIcon name={icon} size={18} color={color} />
      </View>
      <View className="min-w-0 flex-1">
        <Text className="text-[14px] font-semibold text-foreground">{title}</Text>
        <Text className="text-[11.5px] leading-[16px] text-muted">{description}</Text>
      </View>
      <PortalSwitch
        isSelected={value && !disabled}
        isDisabled={disabled}
        onSelectedChange={onChange}
        accessibilityLabel={title}
      />
    </ScalePressable>
  );
}

// ── El asistente ──

export function DocWizardHoja({
  type,
  customerId = "",
  projectId = "",
  editId = "",
  startStep,
  sendOnly = false,
  leadId = "",
}: {
  type: DocKind;
  customerId?: string;
  projectId?: string;
  /** Un borrador que se termina con el asistente (o un documento que se reenvía). */
  editId?: string;
  startStep?: number;
  /** Solo el paso de enviar, sin tocar el contenido ni el estado (reenviar). */
  sendOnly?: boolean;
  /** El lead del que sale: el documento queda en su ficha. */
  leadId?: string;
}): JSX.Element {
  const negocio = useNegocio();
  const { data, put, remove, source, syncNow, shareDoc, peekDoc } = negocio;
  const { portals } = usePortal();
  const ui = useNgUi();
  const { toast } = useToast();
  const undo = useUndoToast();
  const accent = useThemeColor("accent");
  const success = useThemeColor("success");
  const danger = useThemeColor("danger");
  const muted = useThemeColor("muted");
  const { height: winH } = useWindowDimensions();

  const editing = editId ? data?.docs.find((d) => d.id === editId) || null : null;
  const [doc, setDocState] = useState<NgDoc | null>(() => {
    if (!data) return null;
    if (editing) return clone(editing);
    const d = newDocFor(data, type, customerId);
    return { ...d, ...(projectId ? { projectId } : null), ...(leadId ? { leadId } : null) };
  });
  const [step, setStep] = useState(
    sendOnly ? 0 : Math.max(0, Math.min(4, startStep ?? (editing ? 1 : 0)))
  );
  const [tpl, setTpl] = useState("");
  const [drafts, setDraftsState] = useState<Drafts>({});
  const [query, setQuery] = useState("");
  const [newCustomer, setNewCustomer] = useState<{
    name: string;
    email: string;
    phone: string;
  } | null>(null);
  const [savedOnce, setSavedOnce] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [channels, setChannels] = useState<Record<Channel, boolean>>({
    portal: true,
    whatsapp: false,
    pdf: false,
  });
  const [phases, setPhases] = useState<Partial<Record<PhaseId, PhaseState>> | null>(null);
  const [sendError, setSendError] = useState<string | null>(null);
  const [result, setResult] = useState<{ doc: NgDoc; pdf?: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [slideReset, setSlideReset] = useState(0);

  const setDoc = (update: (prev: NgDoc) => NgDoc) =>
    setDocState((prev) => (prev ? update(prev) : prev));
  const setDrafts = (update: (prev: Drafts) => Drafts) => setDraftsState(update);

  // La hoja que se ve (y se guarda): importes leídos de lo escrito, líneas vacías fuera.
  const finalDoc: NgDoc | null = doc
    ? {
        ...doc,
        items: (doc.items || []).map((it) => {
          const d = drafts[it.id];
          return {
            ...it,
            qty: d ? parseAmount(d.qty) : Number(it.qty) || 0,
            price: d ? parseAmount(d.price) : Number(it.price) || 0,
          };
        }),
      }
    : null;

  // La vista previa solo se serializa en el paso de vista previa (paso 3), no en cada letra de todos los pasos.
  const previewKey = step === 3 && finalDoc ? JSON.stringify(finalDoc) : "";
  const [previewDoc, setPreviewDoc] = useState<NgDoc | null>(finalDoc);
  useEffect(() => {
    if (!previewKey) return;
    const t = setTimeout(() => setPreviewDoc(JSON.parse(previewKey) as NgDoc), 350);
    return () => clearTimeout(t);
  }, [previewKey]);

  if (!data || !doc || !finalDoc) {
    return (
      <StepHoja
        onClose={ui.close}
        title="Negocio"
        steps={[
          {
            id: "x",
            title: "Sin datos",
            content: (
              <Text className="text-[13px] text-muted">
                Conecta tu Negocio para crear documentos.
              </Text>
            ),
          },
        ]}
        index={0}
        onIndexChange={() => undefined}
        finalAction={<PillButton label="Cerrar" onPress={ui.close} />}
      />
    );
  }

  const word = TITLE[type];
  const cur = doc.currency || data.settings.currency || "USD";
  const totals = docTotals(finalDoc);
  const customer = doc.customerId
    ? data.customers.find((c) => c.id === doc.customerId) || null
    : null;
  const portal = portalOfCustomer(portals, finalDoc, source !== "live");
  const phone = String(customer?.phone || doc.customer?.phone || "");
  const leadHint = leadId ? String(data.leads.find((x) => x.id === leadId)?.interest || "") : "";
  const { list: suggestions } = suggestionsFor(data, type, doc.customerId || "", leadHint);
  const suggestedId = suggestions[0]?.id || "";
  const blocks = proposalBlocks(doc);
  const taxLabel = String(data.settings.taxLabel || "IVA");
  const taxRate = Number.isFinite(Number(data.settings.taxRate))
    ? Number(data.settings.taxRate)
    : 16;
  const named = (finalDoc.items || []).filter(
    (it) => String(it.name).trim() || Number(it.price) > 0
  );

  /** Lo que se guarda: sin líneas vacías y con el cliente al día. */
  const toSave = (status: string): NgDoc => ({
    ...finalDoc,
    items: named.length
      ? named.map((it) => ({ ...it, name: String(it.name).trim() || "Concepto" }))
      : finalDoc.items || [],
    status,
  });
  const hasContent =
    Boolean(doc.customer?.name) &&
    (named.length > 0 || (type === "proposal" && blocks.some(blockHasContent)));

  /** Cotización o propuesta que se factura: queda aceptada y apuntando a esta factura. */
  const linkQuote = (inv: NgDoc) => {
    const qid = String(inv.fromQuoteId || "");
    const q = qid ? data.docs.find((d) => d.id === qid) : null;
    if (q && q.invoiceId !== inv.id) put("docs", { ...q, status: "accepted", invoiceId: inv.id });
  };

  function saveDraft(silent = false): NgDoc {
    const status = editing && editing.status !== "draft" ? editing.status : "draft";
    const out = toSave(status);
    put("docs", out);
    if (type === "invoice") linkQuote(out);
    setSavedOnce(true);
    if (!silent) {
      void hapticSuccess();
      toast.show({
        label: editing ? "Cambios guardados." : `${word} guardada como borrador.`,
        variant: "success",
      });
    }
    return out;
  }

  /** Se cerró a medias: lo escrito no se pierde (queda en borrador), y se puede deshacer. */
  function closeWizard(): void {
    if (!savedOnce && hasContent && !sendOnly) {
      const before = editing ? clone(editing) : null;
      const out = saveDraft(true);
      undo({
        label: editing ? "Cambios guardados" : `${word} guardada como borrador`,
        description: editing ? undefined : "Puedes terminarla luego desde Documentos.",
        undoneLabel: editing ? "Cambios descartados." : "Borrador descartado.",
        onUndo: () => {
          if (before) put("docs", before);
          else remove("docs", out.id);
        },
      });
    }
    ui.close();
  }

  function applySuggestion(s: Suggestion): void {
    const prevDoc = clone(doc as NgDoc);
    const fresh = newDocFor(data as NgData, type, doc?.customerId || "");
    const base: NgDoc = {
      ...fresh,
      id: (doc as NgDoc).id,
      currency: doc?.currency || fresh.currency,
      projectId: doc?.projectId || fresh.projectId,
      issueDate: doc?.issueDate || fresh.issueDate,
    };
    const hadWork = named.length > 0 || blocks.some(blockHasContent);
    setDocState(s.apply(base));
    setDraftsState({});
    setTpl(s.id);
    void hapticTap();
    if (hadWork && tpl && tpl !== s.id) {
      undo({
        label: `Plantilla: ${s.label}`,
        description: "Los conceptos y bloques anteriores se reemplazaron.",
        undoneLabel: "Volviste a lo que tenías.",
        onUndo: () => {
          setDocState(prevDoc);
          setTpl(tpl);
        },
      });
    }
  }

  function pickCustomer(c: NgCustomer): void {
    setDoc((prev) => ({
      ...prev,
      customerId: c.id,
      currency: c.currency || prev.currency,
      customer: {
        name: c.name || "",
        company: c.company || "",
        email: c.email || "",
        phone: c.phone || "",
        address: String(c.address || ""),
        taxId: String(c.taxId || ""),
        website: String(c.website || ""),
      },
    }));
    // Lo sugerido depende del cliente.
    if (tpl.startsWith("last-") || tpl.startsWith("from-")) setTpl("");
    setQuery("");
    void hapticTap();
  }

  function createCustomer(): void {
    if (!newCustomer?.name.trim()) return;
    const c: NgCustomer = {
      id: ngUid(),
      name: newCustomer.name.trim(),
      email: newCustomer.email.trim(),
      phone: newCustomer.phone.trim(),
      currency: cur,
      createdAt: new Date().toISOString(),
    };
    put("customers", c);
    pickCustomer(c);
    setNewCustomer(null);
    toast.show({ label: `${c.name} añadido a tus clientes.`, variant: "success" });
  }

  // ── Envío ──

  async function send(): Promise<void> {
    if (busy) return;
    setBusy(true);
    setSendError(null);
    const wantLink = channels.whatsapp || (channels.portal && Boolean(portal));
    const order: PhaseId[] = [
      "save",
      ...(wantLink ? (["link"] as PhaseId[]) : []),
      ...(channels.portal && portal ? (["portal"] as PhaseId[]) : []),
      ...(channels.pdf ? (["pdf"] as PhaseId[]) : []),
    ];
    const state: Partial<Record<PhaseId, PhaseState>> = Object.fromEntries(
      order.map((p) => [p, "wait"])
    );
    const mark = (p: PhaseId, s: PhaseState) => {
      state[p] = s;
      setPhases({ ...state });
    };
    let current: NgDoc | null = null;
    let pdf: string | undefined;
    let at: PhaseId = "save";
    try {
      mark("save", "run");
      // Reenviar no cambia su estado (una aceptada sigue aceptada).
      const out =
        sendOnly && editing && editing.status !== "draft"
          ? { ...toSave(editing.status), items: editing.items }
          : toSave("sent");
      put("docs", out);
      if (type === "invoice") linkQuote(out);
      setSavedOnce(true);
      if (!(await syncNow())) {
        throw new Error(
          "Quedó emitida en el teléfono, pero no llegó al panel: se enviará sola al volver la conexión."
        );
      }
      current = peekDoc(out.id) || out;
      mark("save", "done");
      if (wantLink) {
        at = "link";
        mark("link", "run");
        current = await shareDoc(out.id);
        mark("link", "done");
      }
      if (channels.portal && portal) {
        at = "portal";
        mark("portal", "run");
        if (source === "live") await publishDocToPortal(current, portal.client.id, data?.pub?.[current.id]);
        else await new Promise((r) => setTimeout(r, 650));
        mark("portal", "done");
      }
      if (channels.pdf) {
        at = "pdf";
        mark("pdf", "run");
        pdf = await makeDocPdf(current, data?.settings);
        mark("pdf", "done");
      }
      void hapticSuccess();
      setResult({ doc: current, pdf });
      // El primer canal externo se abre solo; el otro queda a un toque.
      if (channels.whatsapp)
        void openWhatsApp(phone, whatsappMessage(current, docPublicUrl(current))).catch(
          () => undefined
        );
      else if (pdf) void shareDocPdf(pdf, current).catch(() => undefined);
    } catch (e) {
      mark(at, "error");
      setSendError(e instanceof Error ? e.message : "No se pudo completar el envío.");
      setSlideReset((n) => n + 1);
    } finally {
      setBusy(false);
    }
  }

  // ── Pasos ──

  const customers = (() => {
    const q = fold(query);
    if (q) {
      return data.customers
        .filter((c) => fold(`${c.name} ${c.company || ""} ${c.email || ""}`).includes(q))
        .slice(0, 6);
    }
    const lastDocDate = new Map<string, string>();
    for (const d of data.docs) {
      if (!d.customerId) continue;
      const dt = docDate(d);
      const prev = lastDocDate.get(d.customerId) || "";
      if (dt > prev) lastDocDate.set(d.customerId, dt);
    }
    return [...data.customers]
      .sort((a, b) => (lastDocDate.get(b.id) || "").localeCompare(lastDocDate.get(a.id) || ""))
      .slice(0, 6);
  })();

  const projects = data.projects.filter(
    (p) =>
      (p.status !== "completed" || p.id === doc.projectId) &&
      (!doc.customerId || !p.customerId || p.customerId === doc.customerId)
  );

  const stepCustomer: FlowStep = {
    id: "cliente",
    title: "Cliente y plantilla",
    icon: "person",
    canContinue: Boolean(doc.customer?.name) && (type !== "proposal" || blocks.length > 0),
    hint: !doc.customer?.name ? "Elige a quién va dirigida" : "Elige una plantilla",
    content: (
      <>
        {doc.customer?.name ? (
          <View className="flex-row items-center gap-3 rounded-2xl border border-accent bg-surface p-3">
            <View
              style={{ backgroundColor: hexWithAlpha(accent, 0.16) }}
              className="h-10 w-10 items-center justify-center rounded-full"
            >
              <Text style={{ color: accent }} className="text-[14px] font-bold">
                {initials(doc.customer.company || doc.customer.name)}
              </Text>
            </View>
            <View className="min-w-0 flex-1">
              <Text numberOfLines={1} className="text-[14.5px] font-semibold text-foreground">
                {doc.customer.company || doc.customer.name}
              </Text>
              <Text numberOfLines={1} className="text-[11.5px] text-muted">
                {[
                  doc.customer.company ? doc.customer.name : "",
                  doc.customer.email,
                  doc.customer.phone,
                ]
                  .filter(Boolean)
                  .join(" · ") || "Sin contacto"}
              </Text>
            </View>
            {!editing ? (
              <PillButton
                label="Cambiar"
                size="sm"
                variant="ghost"
                onPress={() =>
                  setDoc((prev) => ({ ...prev, customerId: "", customer: { name: "" } }))
                }
              />
            ) : null}
          </View>
        ) : newCustomer ? (
          <FormCard title="Cliente nuevo" icon="person">
            <FieldBox
              label="Nombre"
              value={newCustomer.name}
              onChangeText={(v) => setNewCustomer({ ...newCustomer, name: v })}
              placeholder="Nombre y apellido o empresa"
              autoFocus
            />
            <View className="flex-row gap-2">
              <View className="flex-1">
                <FieldBox
                  label="Teléfono"
                  value={newCustomer.phone}
                  onChangeText={(v) => setNewCustomer({ ...newCustomer, phone: v })}
                  keyboardType="phone-pad"
                  placeholder="0414…"
                />
              </View>
              <View className="flex-1">
                <FieldBox
                  label="Correo"
                  value={newCustomer.email}
                  onChangeText={(v) => setNewCustomer({ ...newCustomer, email: v })}
                  keyboardType="email-address"
                  autoCapitalize="none"
                />
              </View>
            </View>
            <View className="flex-row justify-end gap-2">
              <PillButton
                label="Cancelar"
                size="sm"
                variant="ghost"
                onPress={() => setNewCustomer(null)}
              />
              <PillButton
                label="Añadir"
                icon="check"
                size="sm"
                disabled={!newCustomer.name.trim()}
                onPress={createCustomer}
              />
            </View>
          </FormCard>
        ) : (
          <View className="gap-2">
            <SearchField value={query} onChange={setQuery}>
              <SearchField.Group>
                <SearchField.SearchIcon>
                  <PortalIcon name="magnifier" size={15} color={muted} />
                </SearchField.SearchIcon>
                <SearchField.Input
                  placeholder="Buscar cliente…"
                  className="rounded-2xl border border-border text-[14px]"
                />
                <SearchField.ClearButton aria-label="Limpiar">
                  <PortalIcon name="circle-xmark-fill" size={15} color={muted} />
                </SearchField.ClearButton>
              </SearchField.Group>
            </SearchField>
            {customers.map((c) => (
              <ScalePressable
                key={c.id}
                onPress={() => pickCustomer(c)}
                scaleTo={0.98}
                accessibilityLabel={`Elegir ${c.company || c.name}`}
                className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
              >
                <View className="h-9 w-9 items-center justify-center rounded-full bg-surface">
                  <Text className="text-[12.5px] font-bold text-foreground">
                    {initials(c.company || c.name)}
                  </Text>
                </View>
                <View className="min-w-0 flex-1">
                  <Text numberOfLines={1} className="text-[13.5px] font-semibold text-foreground">
                    {c.company || c.name}
                  </Text>
                  <Text numberOfLines={1} className="text-[11.5px] text-muted">
                    {[c.company ? c.name : "", c.email, c.phone].filter(Boolean).join(" · ") ||
                      "Sin contacto"}
                  </Text>
                </View>
                <PortalIcon name="chevron-right" size={13} color={muted} />
              </ScalePressable>
            ))}
            <PillButton
              label={query.trim() ? `Nuevo cliente: ${query.trim()}` : "Nuevo cliente"}
              icon="plus"
              size="sm"
              variant="secondary"
              onPress={() => setNewCustomer({ name: query.trim(), email: "", phone: "" })}
            />
          </View>
        )}

        {doc.customer?.name && !editing ? (
          <View className="gap-2">
            <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
              Plantilla
            </Text>
            {suggestions.map((s) => {
              const on = tpl === s.id;
              return (
                <ScalePressable
                  key={s.id}
                  onPress={() => applySuggestion(s)}
                  scaleTo={0.98}
                  accessibilityLabel={`Plantilla ${s.label}`}
                  style={
                    on
                      ? { borderColor: accent, backgroundColor: hexWithAlpha(accent, 0.08) }
                      : undefined
                  }
                  className={`flex-row items-center gap-3 rounded-2xl border px-3 py-2.5 ${on ? "" : "border-border bg-surface-secondary"}`}
                >
                  <View
                    style={{ backgroundColor: hexWithAlpha(accent, on ? 0.2 : 0.1) }}
                    className="h-9 w-9 items-center justify-center rounded-xl"
                  >
                    <PortalIcon name={s.icon} size={16} color={accent} />
                  </View>
                  <View className="min-w-0 flex-1">
                    <View className="flex-row items-center gap-1.5">
                      <Text
                        numberOfLines={1}
                        className="shrink text-[13.5px] font-semibold text-foreground"
                      >
                        {s.label}
                      </Text>
                      {s.id === suggestedId ? (
                        <View
                          style={{ backgroundColor: hexWithAlpha(accent, 0.16) }}
                          className="rounded-full px-1.5 py-0.5"
                        >
                          <Text
                            style={{ color: accent }}
                            className="text-[9.5px] font-bold uppercase tracking-[0.5px]"
                          >
                            Sugerida
                          </Text>
                        </View>
                      ) : null}
                    </View>
                    <Text numberOfLines={1} className="text-[11.5px] text-muted">
                      {s.note}
                    </Text>
                  </View>
                  {on ? <PortalIcon name="circle-check-fill" size={17} color={accent} /> : null}
                </ScalePressable>
              );
            })}
          </View>
        ) : null}

        {doc.customer?.name ? (
          <View className="gap-1.5">
            <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
              Moneda
            </Text>
            <Segment
              items={NG_CURRENCY_CODES.map((c) => ({ id: c, label: c }))}
              value={cur}
              onChange={(v) => setDoc((prev) => ({ ...prev, currency: v }))}
            />
          </View>
        ) : null}

        {doc.customer?.name && projects.length ? (
          <View className="gap-1.5">
            <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
              Proyecto (opcional)
            </Text>
            <View className="flex-row flex-wrap gap-1.5">
              <TagPill
                label="Sin proyecto"
                active={!doc.projectId}
                onPress={() => setDoc((prev) => ({ ...prev, projectId: "" }))}
              />
              {projects.slice(0, 6).map((p) => (
                <TagPill
                  key={p.id}
                  label={p.name}
                  active={doc.projectId === p.id}
                  onPress={() => setDoc((prev) => ({ ...prev, projectId: p.id }))}
                />
              ))}
            </View>
          </View>
        ) : null}
      </>
    ),
  };

  const stepItems: FlowStep = {
    id: "conceptos",
    title: type === "proposal" ? "Bloques y conceptos" : "Conceptos",
    icon: type === "proposal" ? "layout-cells-large" : "list-ul",
    canContinue:
      type === "proposal"
        ? Boolean(String(doc.title || "").trim()) || blocks.some(blockHasContent)
        : named.length > 0,
    hint: type === "proposal" ? "Ponle título o contenido" : "Añade al menos un concepto",
    content: (
      <>
        {type === "proposal" ? (
          <>
            <FieldBox
              label="Título de la propuesta"
              value={doc.title || ""}
              onChangeText={(v) => setDoc((prev) => ({ ...prev, title: v }))}
              placeholder="Rediseño del sitio web"
            />
            <ProposalBlocksEditor
              blocks={blocks}
              setBlocks={(update) =>
                setDoc((prev) => ({ ...prev, blocks: update(proposalBlocks(prev)) }))
              }
              pricingNote="Aquí van los conceptos de abajo, con el total."
            />
            <Text className="px-1 pt-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
              Conceptos y precio
            </Text>
          </>
        ) : null}
        <ItemsEditor doc={doc} drafts={drafts} setDrafts={setDrafts} setDoc={setDoc} data={data} />
        <TotalsCard doc={finalDoc} />
      </>
    ),
  };

  const paytemplates = data.paytemplates;
  const payment = doc.payment as
    | {
        templateId?: string;
        name?: string;
        link?: string;
        fields?: { label?: string; value?: string }[];
      }
    | null
    | undefined;
  const sections =
    (doc.sections as { id?: string; title?: string; body?: string }[] | undefined) || [];
  const library = Array.isArray(data.settings.sections)
    ? (data.settings.sections as { id: string; title?: string; body?: string }[])
    : [];
  const dueKey = type === "invoice" ? "dueDate" : "validUntil";
  const dueVal = String(doc[dueKey] || "");
  const base = doc.issueDate || todayIso();

  const stepTerms: FlowStep = {
    id: "condiciones",
    title: "Condiciones",
    icon: "sliders",
    content: (
      <>
        <View className="gap-3">
          <DateField
            label="Fecha de emisión"
            value={doc.issueDate || ""}
            onChange={(iso) => setDoc((prev) => ({ ...prev, issueDate: iso || todayIso() }))}
            presets={[{ label: "Hoy", iso: todayIso() }]}
          />
          <DateField
            label={type === "invoice" ? "Vence" : "Válida hasta"}
            value={dueVal}
            onChange={(iso) => setDoc((prev) => ({ ...prev, [dueKey]: iso }))}
            minIso={base}
            allowEmpty={type !== "invoice"}
            presets={[
              { label: "7 días", iso: addDaysIso(base, 7) },
              { label: "15 días", iso: addDaysIso(base, 15) },
              { label: "30 días", iso: addDaysIso(base, 30) },
            ]}
          />
        </View>

        <FormCard title="Cómo te pagan" icon="wallet">
          <View className="flex-row flex-wrap gap-1.5">
            <TagPill
              label="Sin datos de pago"
              active={!payment}
              onPress={() => setDoc((prev) => ({ ...prev, payment: null }))}
            />
            {paytemplates.map((t) => (
              <TagPill
                key={t.id}
                label={t.name || t.method || "Forma de cobro"}
                active={payment?.templateId === t.id}
                onPress={() =>
                  setDoc((prev) => ({
                    ...prev,
                    payment: {
                      templateId: t.id,
                      method: t.method,
                      name: t.name || t.method || "Otro",
                      fields: (t.fields || []).map((f) => ({ ...f })),
                      link: t.link || "",
                    },
                  }))
                }
              />
            ))}
          </View>
          {payment?.fields?.filter((f) => f.value).length ? (
            <Text className="text-[11.5px] leading-[16px] text-muted">
              {(payment.fields || [])
                .filter((f) => f.value)
                .map((f) => `${f.label}: ${f.value}`)
                .join(" · ")}
            </Text>
          ) : null}
          {payment ? (
            <FieldBox
              label="Enlace de pago (opcional)"
              value={payment.link || ""}
              onChangeText={(v) =>
                setDoc((prev) => ({
                  ...prev,
                  payment: { ...((prev.payment as object) || {}), link: v },
                }))
              }
              placeholder="https://…"
              autoCapitalize="none"
              keyboardType="url"
              hint="En la hoja sale con su QR para pagar."
            />
          ) : null}
        </FormCard>

        <FormCard title="Impuestos y descuento" icon="percent">
          <SwitchRow
            label={`${String(doc.tax?.label || taxLabel)} ${doc.tax?.rate != null ? Number(doc.tax.rate) : taxRate} %`}
            description="Se suma sobre la base, después del descuento."
            value={Boolean(doc.tax)}
            onChange={(on) =>
              setDoc((prev) => ({ ...prev, tax: on ? { label: taxLabel, rate: taxRate } : null }))
            }
          />
          <Segment
            items={[
              { id: "none", label: "Sin descuento" },
              { id: "percent", label: "Porcentaje" },
              { id: "amount", label: "Monto" },
            ]}
            value={doc.discount ? String(doc.discount.type || "percent") : "none"}
            onChange={(v) =>
              setDoc((prev) => ({
                ...prev,
                discount:
                  v === "none"
                    ? null
                    : {
                        type: v,
                        value: Number(prev.discount?.value) || (v === "percent" ? 10 : 0),
                      },
              }))
            }
          />
          {doc.discount ? (
            <FieldBox
              label={doc.discount.type === "amount" ? `Descuento (${cur})` : "Descuento (%)"}
              value={doc.discount.value ? String(doc.discount.value).replace(".", ",") : ""}
              onChangeText={(v) =>
                setDoc((prev) => ({
                  ...prev,
                  discount: { ...(prev.discount || {}), value: parseAmount(v) },
                }))
              }
              keyboardType="decimal-pad"
            />
          ) : null}
        </FormCard>

        <FormCard title="Notas y términos" icon="file-text">
          <FieldBox
            label="Nota para el cliente"
            value={doc.notes || ""}
            onChangeText={(v) => setDoc((prev) => ({ ...prev, notes: v }))}
            multiline
            placeholder="Gracias por tu confianza."
          />
          {sections.map((s, i) => (
            <View key={s.id || i} className="gap-2 rounded-2xl border border-border bg-surface p-3">
              <View className="flex-row items-center justify-between">
                <Text className="text-[11px] font-bold uppercase tracking-[0.6px] text-muted">
                  Sección {i + 1}
                </Text>
                <ScalePressable
                  onPress={() =>
                    setDoc((prev) => ({
                      ...prev,
                      sections: ((prev.sections as typeof sections) || []).filter(
                        (_, k) => k !== i
                      ),
                    }))
                  }
                  scaleTo={0.9}
                  hitSlop={6}
                  accessibilityLabel={`Quitar sección ${i + 1}`}
                  className="h-7 w-7 items-center justify-center rounded-full"
                >
                  <PortalIcon name="xmark" size={12} color={muted} />
                </ScalePressable>
              </View>
              <FieldBox
                value={s.title || ""}
                onChangeText={(v) =>
                  setDoc((prev) => ({
                    ...prev,
                    sections: ((prev.sections as typeof sections) || []).map((x, k) =>
                      k === i ? { ...x, title: v } : x
                    ),
                  }))
                }
                placeholder="Título (p. ej. Términos y condiciones)"
              />
              <FieldBox
                value={s.body || ""}
                onChangeText={(v) =>
                  setDoc((prev) => ({
                    ...prev,
                    sections: ((prev.sections as typeof sections) || []).map((x, k) =>
                      k === i ? { ...x, body: v } : x
                    ),
                  }))
                }
                multiline
                placeholder="Texto de la sección"
              />
            </View>
          ))}
          <View className="flex-row flex-wrap gap-1.5">
            <TagPill
              label="+ Sección"
              active={false}
              onPress={() =>
                setDoc((prev) => ({
                  ...prev,
                  sections: [
                    ...((prev.sections as typeof sections) || []),
                    { id: ngUid(), title: "", body: "" },
                  ],
                }))
              }
            />
            {library
              .filter((l) => !sections.some((s) => s.title && s.title === l.title))
              .slice(0, 8)
              .map((l) => (
                <TagPill
                  key={l.id}
                  label={`+ ${l.title || "Sección"}`}
                  active={false}
                  onPress={() =>
                    setDoc((prev) => ({
                      ...prev,
                      sections: [
                        ...((prev.sections as typeof sections) || []),
                        { id: ngUid(), title: l.title, body: l.body },
                      ],
                    }))
                  }
                />
              ))}
          </View>
        </FormCard>
        <TotalsCard doc={finalDoc} />
      </>
    ),
  };

  const style = (doc.style as { accent?: string; cover?: string } | undefined) || {};
  const from = (doc.from as { name?: string; signature?: string } | undefined) || {};
  const previewH = Math.max(300, Math.round(winH * 0.42));

  const stepPreview: FlowStep = {
    id: "vista",
    title: "Vista previa y firma",
    icon: "eye",
    content: (
      <>
        <View>
          <SheetPreview doc={previewDoc || finalDoc} settings={data.settings} height={previewH} />
          <View className="absolute right-2.5 top-2.5">
            <PillButton
              label="Ampliar"
              icon="arrow-up-right-from-square"
              size="sm"
              variant="secondary"
              onPress={() => setPreviewOpen(true)}
            />
          </View>
        </View>
        <SwitchRow
          label="Firma al pie"
          description="Tu nombre con letra manuscrita, sobre la línea del total."
          icon="pencil"
          value={doc.signature !== false}
          onChange={(on) => setDoc((prev) => ({ ...prev, signature: on }))}
        />
        {doc.signature !== false ? (
          <FieldBox
            label="Firma"
            value={from.signature || ""}
            onChangeText={(v) =>
              setDoc((prev) => ({
                ...prev,
                from: { ...((prev.from as object) || {}), signature: v },
              }))
            }
            placeholder={from.name || "Tu nombre"}
            hint="Si la dejas vacía, firma con el nombre del negocio."
          />
        ) : null}
        <View className="gap-1.5">
          <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
            Color de la hoja
          </Text>
          <View className="flex-row flex-wrap gap-2">
            {Object.entries(SHEET_ACCENTS).map(([k, hex]) => {
              const on = (style.accent || "ink") === k;
              return (
                <ScalePressable
                  key={k}
                  onPress={() =>
                    setDoc((prev) => ({
                      ...prev,
                      style: { ...((prev.style as object) || {}), accent: k },
                    }))
                  }
                  scaleTo={0.92}
                  accessibilityLabel={`Color ${ACCENT_LABEL[k]}`}
                  style={{ borderColor: on ? hex : "transparent" }}
                  className="h-10 w-10 items-center justify-center rounded-full border-2"
                >
                  <View
                    style={{ backgroundColor: hex }}
                    className="h-7 w-7 items-center justify-center rounded-full"
                  >
                    {on ? <PortalIcon name="check" size={13} color="#ffffff" /> : null}
                  </View>
                </ScalePressable>
              );
            })}
          </View>
        </View>
        {type === "proposal" ? (
          <View className="gap-1.5">
            <Text className="px-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
              Portada
            </Text>
            <Segment
              items={[
                { id: "none", label: "Sin portada" },
                { id: "sky", label: "Cielo" },
                { id: "deep", label: "Noche" },
              ]}
              value={style.cover || "none"}
              onChange={(v) =>
                setDoc((prev) => ({
                  ...prev,
                  style: { ...((prev.style as object) || {}), cover: v },
                }))
              }
            />
          </View>
        ) : null}
      </>
    ),
  };

  const PHASE_LABEL: Record<PhaseId, string> = {
    save: source === "live" ? "Guardando y numerando en el panel" : "Guardando y numerando",
    link: "Creando el enlace para el cliente",
    portal: `Publicando en la app de ${portal?.client.name || "su portal"}`,
    pdf: "Preparando el PDF",
  };
  const signable = isSignable(finalDoc);
  const cname = doc.customer?.company || doc.customer?.name || "tu cliente";

  const stepSend: FlowStep = {
    id: "enviar",
    title: result ? "Enviada" : "Guardar y enviar",
    icon: "paper-plane",
    content: result ? (
      <Animated.View entering={FadeIn.duration(180)} className="gap-3">
        <View className="items-center gap-2 rounded-[22px] border border-border bg-surface-secondary px-4 py-5">
          <View
            style={{ backgroundColor: hexWithAlpha(success, 0.16) }}
            className="h-12 w-12 items-center justify-center rounded-full"
          >
            <PortalIcon name="check" size={22} color={success} />
          </View>
          <Text className="text-center text-[17px] font-bold text-foreground">
            {`${word} ${result.doc.number || ""}`.trim()}{" "}
            {type === "invoice" ? "emitida" : "enviada"}
          </Text>
          <Text className="text-center text-[12.5px] text-muted">
            {ngMoney(docTotals(result.doc).total, result.doc.currency || "USD")} · {cname}
          </Text>
        </View>
        {(Object.keys(phases || {}) as PhaseId[]).map((p) => (
          <View key={p} className="flex-row items-center gap-2.5 px-1">
            <PortalIcon name="circle-check-fill" size={16} color={success} />
            <Text className="text-[13px] text-foreground">
              {PHASE_LABEL[p]
                .replace("Guardando y numerando", "Guardada y numerada")
                .replace("Creando", "Creado")
                .replace("Publicando", "Publicada")
                .replace("Preparando el PDF", "PDF listo")}
            </Text>
          </View>
        ))}
        <View className="flex-row flex-wrap gap-2">
          {channels.whatsapp ? (
            <PillButton
              label="WhatsApp"
              icon="logo-whatsapp"
              size="sm"
              variant="secondary"
              onPress={() =>
                void openWhatsApp(phone, whatsappMessage(result.doc, docPublicUrl(result.doc)))
              }
            />
          ) : null}
          {result.pdf ? (
            <PillButton
              label="Compartir PDF"
              icon="arrow-up-from-line"
              size="sm"
              variant="secondary"
              onPress={() => void shareDocPdf(result.pdf as string, result.doc)}
            />
          ) : null}
          {docPublicUrl(result.doc) ? (
            <PillButton
              label="Enlace"
              icon="link"
              size="sm"
              variant="secondary"
              onPress={() => void Share.share({ message: docPublicUrl(result.doc) as string })}
            />
          ) : null}
        </View>
      </Animated.View>
    ) : (
      <>
        <View className="gap-1 rounded-[22px] border border-border bg-surface-secondary p-4">
          <Text className="text-[11px] font-bold uppercase tracking-[0.7px] text-muted">
            {word} {doc.number || "· se numera al emitir"}
          </Text>
          <Text className="text-[26px] font-bold tracking-tight text-foreground">
            {ngMoney(totals.total, cur)}
          </Text>
          <Text className="text-[12.5px] text-muted">
            {cname}
            {dueVal
              ? ` · ${type === "invoice" ? "vence" : "válida hasta"} ${formatShortDate(dueVal)}`
              : ""}
            {` · ${named.length} concepto${named.length === 1 ? "" : "s"}`}
          </Text>
        </View>

        <Text className="px-1 pt-1 text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
          Cómo la envías
        </Text>
        <ChannelRow
          icon="smartphone"
          color={accent}
          title="En su app, con aviso"
          description={
            portal
              ? `A ${portal.client.name} le llega la notificación y la ${signable ? "firma" : "paga"} desde su portal.`
              : `${cname} aún no tiene portal enlazado a Negocio.`
          }
          value={channels.portal}
          onChange={(v) => setChannels((c) => ({ ...c, portal: v }))}
          disabled={!portal}
        />
        <ChannelRow
          icon="logo-whatsapp"
          color="#25d366"
          title="WhatsApp"
          description={
            phone
              ? `Un mensaje a ${phone} con el enlace para ${signable ? "verla y firmarla" : "verla y pagarla"}.`
              : "Con el enlace; eliges el contacto al abrir WhatsApp."
          }
          value={channels.whatsapp}
          onChange={(v) => setChannels((c) => ({ ...c, whatsapp: v }))}
        />
        <ChannelRow
          icon="file-text"
          color="#ff6b3d"
          title="PDF"
          description="El archivo de la hoja, para mandarlo por correo, Drive o donde quieras."
          value={channels.pdf}
          onChange={(v) => setChannels((c) => ({ ...c, pdf: v }))}
        />

        {phases ? (
          <View className="gap-2 px-1 pt-1">
            {(Object.keys(phases) as PhaseId[]).map((p) => {
              const s = phases[p];
              return (
                <View key={p} className="flex-row items-center gap-2.5">
                  {s === "run" ? (
                    <Spinner size="sm" color={accent} />
                  ) : (
                    <PortalIcon
                      name={
                        s === "done"
                          ? "circle-check-fill"
                          : s === "error"
                            ? "circle-xmark-fill"
                            : "circle-dashed"
                      }
                      size={16}
                      color={s === "done" ? success : s === "error" ? danger : muted}
                    />
                  )}
                  <Text
                    className={`text-[13px] ${s === "wait" ? "text-muted" : "text-foreground"}`}
                  >
                    {PHASE_LABEL[p]}
                  </Text>
                </View>
              );
            })}
          </View>
        ) : null}
        {sendError ? (
          <Text className="px-1 text-[12.5px] font-semibold leading-[18px] text-danger">
            {sendError}
          </Text>
        ) : null}
        {totals.total <= 0 ? (
          <Text className="px-1 text-[12px] leading-[17px] text-muted">
            Para emitirla, pon precio a algún concepto. Mientras tanto puedes guardarla como
            borrador.
          </Text>
        ) : null}
      </>
    ),
  };

  const anyChannel = (channels.portal && Boolean(portal)) || channels.whatsapp || channels.pdf;
  const finalAction = result ? (
    <View className="w-full flex-row gap-2">
      <View className="flex-1">
        <PillButton
          label="Ver documento"
          variant="secondary"
          onPress={() => ui.open({ kind: "doc", id: result.doc.id })}
        />
      </View>
      <View className="flex-1">
        <PillButton label="Listo" icon="check" onPress={ui.close} />
      </View>
    </View>
  ) : (
    <View className="w-full gap-2">
      <SlideButton
        label={
          totals.total > 0
            ? `Desliza para ${type === "invoice" ? "emitir" : "enviar"}${anyChannel ? " y compartir" : ""}`
            : "Falta el precio"
        }
        completedLabel={type === "invoice" ? "Emitiendo…" : "Enviando…"}
        icon="paper-plane"
        variant="accent"
        isDisabled={totals.total <= 0}
        isLoading={busy}
        resetKey={slideReset}
        onComplete={() => void send()}
      />
      <PillButton
        label={editing ? "Guardar cambios sin enviar" : "Guardar como borrador"}
        variant="ghost"
        size="sm"
        disabled={busy || !hasContent}
        onPress={() => {
          saveDraft();
          ui.open({ kind: "doc", id: doc.id });
        }}
      />
    </View>
  );

  const steps = sendOnly ? [stepSend] : [stepCustomer, stepItems, stepTerms, stepPreview, stepSend];

  return (
    <>
      <StepHoja
        onClose={closeWizard}
        eyebrow={
          editing ? `Borrador ${editing.number || ""}`.trim() : `Nueva ${word.toLowerCase()}`
        }
        title={
          doc.customer?.name ? `${word} para ${doc.customer.company || doc.customer.name}` : word
        }
        steps={steps}
        index={step}
        onIndexChange={(i) => {
          if (!result && !busy) setStep(i);
        }}
        finalAction={finalAction}
        locked={Boolean(result) || busy}
      />
      <SheetPreviewModal
        open={previewOpen}
        onClose={() => setPreviewOpen(false)}
        doc={previewDoc || finalDoc}
        settings={data.settings}
        title={`${word} ${doc.number || "(vista previa)"}`}
      />
    </>
  );
}
