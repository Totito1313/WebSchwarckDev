// Hojas de Negocio: ver y cobrar documentos, crear facturas y cotizaciones,
// registrar gastos, editar tareas y proyectos y anotar horas.

import { Separator, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Text, View } from "react-native";

import {
  ChipGroup,
  CollapsibleSection,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  PillButton,
  PortalIcon,
  ProgressRing,
  ScalePressable,
  StatusStepper,
  SwitchRow,
  Tone,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import { ProgressButton } from "@/components/PortalActions";
import { useUndoToast } from "@/components/PortalFlow";
import { DateField } from "@/components/PortalPickers";
import { HojaPresence } from "@/components/HojaPresence";
import { addDaysIso, dueInfo, formatAgo, formatShortDate, todayIso } from "@/lib/format";
import {
  BILL_PERIODS,
  DOC_TYPE_COLOR,
  DOC_WORD,
  NG_CURRENCY_CODES,
  NG_DOC_STATUS,
  NG_PRIORITY,
  NG_PROJECT_STATUS,
  NG_TASK_ORDER,
  NG_TASK_STATUS,
  PAY_METHODS,
  RATE_SOURCES,
  DEFAULT_CATEGORIES,
  DEFAULT_STAGES,
  amountText,
  billWorkPlan,
  categoryColor,
  cleanCode,
  codeFrom,
  convert,
  convertDocToInvoice,
  docCustomerName,
  docStatus,
  docTotals,
  durationText,
  entryMinutes,
  entryValue,
  isDocLocked,
  isSignable,
  moveTaskPlan,
  ngMoney,
  ngUid,
  nextNum,
  nextOrder,
  nowIso,
  parseAmount,
  parseDuration,
  projectCode,
  projectStats,
  pubOf,
  rateOf,
  receiptForDoc,
  removeProjectPlan,
  removeTaskPlan,
  round2,
  setProjectStatus,
  setTaskStatus,
  strongest,
  taskKey,
  takenCodes,
  toggleStage,
  unbilledWork,
  unitName,
} from "@/lib/negocio-calc";
import type { BillGroup, BillPeriod } from "@/lib/negocio-calc";
import {
  collectTodayWorkForCustomer,
  docInPortal,
  sendWorkToPortal,
  unpublishDocFromPortal,
} from "@/lib/negocio-bridge";
import type { BridgeDocRecord } from "@/lib/negocio-bridge";
import { chooseSource, fileUrlOf, pickPhoto } from "@/lib/negocio-media";
import type { PickedPhoto } from "@/lib/negocio-media";
import { portalOfCustomer, publishDocToPortal } from "@/lib/negocio-send";
import { useNegocio } from "@/lib/negocio-store";
import type {
  NgDoc,
  NgExpense,
  NgPayment,
  NgProject,
  NgTask,
  NgTimeEntry,
} from "@/lib/negocio-types";
import { hapticSuccess, hapticTap, usePortal } from "@/lib/portal-store";

import { NgAmount, NgList, NgRow, useNgUi } from "./NegocioKit";
import { CatalogHoja, CustomerFormHoja, CustomerHoja } from "./NegocioClients";
import { ProposalHoja, ProposalPreview } from "./NegocioProposal";
import { LeadHoja } from "./NegocioLeads";
import { BrandHoja, CampaignHoja, PostHoja } from "./NegocioMarketing";
import { DocWizardHoja } from "./NegocioWizard";
import { SheetPreviewModal } from "./SheetPreview";
import { NgPanelImage } from "./NegocioRich";
import type { NgSheet } from "./NegocioKit";
import { AjustesHoja, LibSectionHoja, PayTemplateHoja } from "./NegocioAjustes";
import { SpaceHoja, SpacePicker } from "./NegocioSistema";
import { useToast } from "@/components/PortalToast";

function datePresets(today = todayIso()): { label: string; iso: string }[] {
  return [
    { label: "Hoy", iso: today },
    { label: "Ayer", iso: addDaysIso(today, -1) },
    { label: "En 7 días", iso: addDaysIso(today, 7) },
    { label: "En 15 días", iso: addDaysIso(today, 15) },
    { label: "En 30 días", iso: addDaysIso(today, 30) },
  ];
}

function MissingHoja({ onClose, what }: { onClose: () => void; what: string }): JSX.Element {
  return (
    <Hoja open onClose={onClose} title={`${what} no encontrado`}>
      <EmptyCard
        icon="circle-info"
        title="Ya no existe"
        description="Puede que se haya borrado desde el panel web o desde otro dispositivo."
      />
    </Hoja>
  );
}

function Line({
  label,
  value,
  strong = false,
  tone,
}: {
  label: string;
  value: string;
  strong?: boolean;
  tone?: "success" | "danger";
}): JSX.Element {
  return (
    <View className="flex-row items-center justify-between gap-2">
      <Text className={`text-[12.5px] ${strong ? "font-bold text-foreground" : "text-muted"}`}>
        {label}
      </Text>
      <Text
        style={{ fontVariant: ["tabular-nums"] }}
        className={`text-[13px] ${strong ? "font-bold" : "font-medium"} ${
          tone === "success"
            ? "text-success"
            : tone === "danger"
              ? "text-danger"
              : "text-foreground"
        }`}
      >
        {value}
      </Text>
    </View>
  );
}

// ── Documento ──

export function DocHoja({ id }: { id: string }): JSX.Element {
  const { data, source, put, remove, shareDoc, refreshPub } = useNegocio();
  const { portals } = usePortal();
  const ui = useNgUi();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const doc = data?.docs.find((d) => d.id === id) || null;

  const [payOpen, setPayOpen] = useState(false);
  const [payAmount, setPayAmount] = useState("");
  const [payDate, setPayDate] = useState(todayIso());
  const [payMethod, setPayMethod] = useState("Zelle");
  const [payNote, setPayNote] = useState("");
  const [payRate, setPayRate] = useState(() =>
    doc?.equiv?.rate && doc.equiv.rate > 0 ? amountText(doc.equiv.rate) : "",
  );
  const [payRateSource, setPayRateSource] = useState<string>("BCV");
  const [payReceipt, setPayReceipt] = useState(true);
  const [payErr, setPayErr] = useState<string | null>(null);
  const [moreOpen, setMoreOpen] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [portalState, setPortalState] = useState<{
    docId: string;
    record: BridgeDocRecord | null;
    loaded: boolean;
  }>({ docId: "", record: null, loaded: false });
  const [portalBusy, setPortalBusy] = useState(false);
  const [checkingPub, setCheckingPub] = useState(false);

  const linkedPortal = useMemo(
    () => (doc ? portalOfCustomer(portals, doc, source !== "live") : null),
    [doc, portals, source]
  );

  useEffect(() => {
    if (!doc || source !== "live" || !linkedPortal) return;
    let alive = true;
    void docInPortal(doc.id)
      .then((rec) => {
        if (alive) setPortalState({ docId: doc.id, record: rec, loaded: true });
      })
      .catch(() => {
        if (alive) setPortalState({ docId: doc.id, record: null, loaded: true });
      });
    return () => {
      alive = false;
    };
  }, [doc, source, linkedPortal]);

  if (!data || !doc) return <MissingHoja onClose={ui.close} what="Documento" />;

  const base = data.settings.currency || "USD";
  const cur = doc.currency || base;
  const t = docTotals(doc);
  const pub = pubOf(doc, data);
  const st = docStatus(doc, undefined, pub);
  const locked = isDocLocked(doc, data);
  const meta = NG_DOC_STATUS[st] || { label: st, tone: "default" as const };
  const inPortal = portalState.docId === doc.id ? portalState.record : null;
  const portalLoaded = portalState.docId === doc.id && portalState.loaded;
  const isInvoice = doc.type === "invoice";
  const color = DOC_TYPE_COLOR[doc.type] || "#387aff";
  const project = doc.projectId ? data.projects.find((p) => p.id === doc.projectId) : null;
  const due =
    isInvoice && st !== "paid" && st !== "void" && st !== "draft" && doc.dueDate
      ? dueInfo(doc.dueDate)
      : null;
  const methods = [
    ...new Set([...data.paytemplates.map((p) => p.name || "").filter(Boolean), ...PAY_METHODS]),
  ];
  const needsRate = cur !== base;
  const convertedInvoice = doc.invoiceId ? data.docs.find((d) => d.id === doc.invoiceId) || null : null;
  const fromQuoteDoc =
    typeof doc.fromQuoteId === "string" && doc.fromQuoteId
      ? data.docs.find((d) => d.id === doc.fromQuoteId) || null
      : null;

  function update(next: NgDoc, message?: string): void {
    put("docs", next);
    void hapticSuccess();
    if (message) toast.show({ label: message, variant: "success" });
  }

  function convertToInvoice(withProject: boolean): void {
    if (!doc || !data) return;
    const { invoice, updatedSource, createdProject } = convertDocToInvoice(doc, data, {
      project: withProject,
    });
    if (createdProject) put("projects", createdProject);
    put("docs", updatedSource);
    put("docs", invoice);
    void hapticSuccess();
    toast.show({
      label: withProject
        ? "Factura y proyecto creados."
        : "Aceptada. Factura en borrador creada.",
      variant: "success",
    });
    ui.open({ kind: "doc", id: invoice.id });
  }

  function registerPayment(): void {
    if (!doc) return;
    const value = round2(parseAmount(payAmount || String(t.due)));
    if (!(value > 0)) {
      setPayErr("Escribe un importe mayor que cero.");
      return;
    }
    const fallbackRate =
      doc.equiv?.currency === base && Number(doc.equiv.rate) > 0 ? Number(doc.equiv.rate) : 0;
    const r = payRate.trim() ? parseAmount(payRate) : fallbackRate;
    if (cur !== base && !(r > 0)) {
      setPayErr(`Falta la tasa del día para pasarlo a ${base}.`);
      return;
    }
    const doIt = () => {
      const payment: NgPayment = {
        id: ngUid(),
        date: payDate || todayIso(),
        amount: value,
        method: payMethod,
        note: payNote.trim(),
        receiptId: "",
        ...(cur !== base && r > 0 ? { rate: r, rateBase: base, rateSource: payRateSource } : null),
      };
      if (payReceipt) {
        const rec = receiptForDoc(doc, payment, round2(Math.max(0, t.due - value)));
        payment.receiptId = rec.id;
        put("docs", rec);
      }
      update(
        {
          ...doc,
          payments: [...(doc.payments || []), payment],
          status: doc.status === "draft" || doc.status === "void" ? "sent" : doc.status,
        },
        payReceipt ? "Pago registrado y recibo creado." : "Pago registrado.",
      );
      setPayOpen(false);
      setPayAmount("");
      setPayNote("");
      setPayErr(null);
    };
    // Un cero de más no debe dejar la factura «pagada» sin avisar.
    if (value > t.due + 0.005) {
      confirmAction({
        title: "El pago supera el saldo",
        message: `Es de ${ngMoney(value, cur)} y el saldo es de ${ngMoney(t.due, cur)}: sobran ${ngMoney(round2(value - t.due), cur)}.`,
        confirmLabel: "Registrar igual",
        destructive: false,
        onConfirm: doIt,
      });
      return;
    }
    doIt();
  }

  const payments = [...(doc.payments || [])].sort((a, b) =>
    (b.date || "").localeCompare(a.date || "")
  );
  const canPay = isInvoice && st !== "paid" && st !== "void" && doc.status !== "draft";
  const wizardType = doc.type as "invoice" | "quote" | "proposal";
  const canSend = doc.type !== "receipt" && doc.status !== "void";

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow={DOC_WORD[doc.type] || "Documento"}
      title={doc.number || (doc.title ? doc.title : "Borrador sin número")}
      subtitle={docCustomerName(doc, data)}
      footer={
        <View className="w-full flex-row flex-wrap items-center justify-end gap-2">
          <PillButton
            label="Ver hoja"
            icon="eye"
            size="sm"
            variant="secondary"
            onPress={() => setPreviewOpen(true)}
          />
          {doc.status === "draft" && doc.type !== "receipt" ? (
            <PillButton
              label="Editar"
              icon="pencil"
              size="sm"
              variant="secondary"
              onPress={() => ui.open({ kind: "newdoc", type: wizardType, editId: doc.id, step: 1 })}
            />
          ) : null}
          {doc.status === "draft" && canSend ? (
            <PillButton
              label={isInvoice ? "Emitir y enviar" : "Enviar"}
              icon="paper-plane"
              size="sm"
              onPress={() => ui.open({ kind: "newdoc", type: wizardType, editId: doc.id, step: 4 })}
            />
          ) : canSend && !canPay ? (
            <PillButton
              label="Enviar"
              icon="paper-plane"
              size="sm"
              onPress={() =>
                ui.open({ kind: "newdoc", type: wizardType, editId: doc.id, sendOnly: true })
              }
            />
          ) : null}
          {canPay && doc.status !== "draft" ? (
            <PillButton
              label="Enviar"
              icon="paper-plane"
              size="sm"
              variant="secondary"
              onPress={() =>
                ui.open({ kind: "newdoc", type: wizardType, editId: doc.id, sendOnly: true })
              }
            />
          ) : null}
          {canPay ? (
            <PillButton
              label="Registrar pago"
              icon="circle-dollar"
              size="sm"
              onPress={() => setPayOpen((v) => !v)}
            />
          ) : null}
        </View>
      }
    >
      <SheetPreviewModal
        open={previewOpen}
        onClose={() => setPreviewOpen(false)}
        doc={doc}
        settings={data.settings}
        title={`${DOC_WORD[doc.type] || "Documento"} ${doc.number || "(borrador)"}`}
      />
      {/* Cifra principal */}
      <View
        style={{
          backgroundColor: hexWithAlpha(color, 0.08),
          borderColor: hexWithAlpha(color, 0.28),
        }}
        className="gap-2 rounded-[22px] border p-4"
      >
        <View className="flex-row items-center justify-between gap-2">
          <Tone label={meta.label} tone={meta.tone} />
          <Text className="text-[11.5px] text-muted">
            {doc.issueDate ? `Emitida ${formatShortDate(doc.issueDate)}` : ""}
          </Text>
        </View>
        <NgAmount value={t.total} currency={cur} size={30} />
        {isInvoice && t.paid > 0 && st !== "paid" ? (
          <Text className="text-[12px] text-muted">
            Cobrado {ngMoney(t.paid, cur)} · falta {ngMoney(t.due, cur)}
          </Text>
        ) : null}
        {due ? (
          <Text
            className={`text-[12px] font-semibold ${due.tone === "late" ? "text-danger" : due.tone === "soon" ? "text-warning" : "text-muted"}`}
          >
            {due.tone === "late" ? `Vencida · ${due.text}` : `Vence ${due.text.toLowerCase()}`}
          </Text>
        ) : null}
        {isSignable(doc) && doc.validUntil ? (
          <Text className="text-[12px] text-muted">
            Válida hasta el {formatShortDate(doc.validUntil)}
          </Text>
        ) : null}
        {doc.equiv?.currency && doc.equiv.rate ? (
          <Text className="text-[11.5px] text-muted">
            ≈{" "}
            {ngMoney(
              convert(t.total, cur, doc.equiv.currency, doc.equiv.rate) ?? 0,
              doc.equiv.currency
            )}{" "}
            · 1 {unitName(strongest(cur, doc.equiv.currency))} = {amountText(doc.equiv.rate)}{" "}
            {unitName(strongest(cur, doc.equiv.currency) === cur ? doc.equiv.currency : cur)}
          </Text>
        ) : null}
      </View>

      {/* Actividad del enlace público (/documento/#token) */}
      {pub && (pub.acceptedAt || pub.declinedAt || pub.viewedAt) ? (
        <FormCard
          title="Respuesta en el enlace"
          icon={pub.acceptedAt ? "circle-check-fill" : pub.declinedAt ? "circle-xmark" : "eye"}
        >
          {pub.acceptedAt ? (
            <View className="gap-1">
              <Text className="text-[13px] font-semibold text-foreground">
                {`Aceptada y firmada${pub.name ? ` por ${pub.name}` : ""}`}
              </Text>
              <Text className="text-[11.5px] text-muted">
                {[
                  formatAgo(pub.acceptedAt),
                  pub.mode === "drawn" ? "Firma dibujada" : "Firma escrita",
                  pub.views ? `${pub.views} ${pub.views === 1 ? "apertura" : "aperturas"}` : "",
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </Text>
            </View>
          ) : pub.declinedAt ? (
            <View className="gap-1">
              <Text className="text-[13px] font-semibold text-danger">
                Rechazada desde el enlace
              </Text>
              <Text className="text-[11.5px] text-muted">
                {[formatAgo(pub.declinedAt), pub.reason].filter(Boolean).join(" · ")}
              </Text>
            </View>
          ) : pub.viewedAt ? (
            <View className="flex-row items-center justify-between gap-2">
              <View className="min-w-0 flex-1 gap-0.5">
                <Text className="text-[13px] font-semibold text-foreground">
                  {`Vista ${(pub.views || 1) === 1 ? "1 vez" : `${pub.views} veces`}`}
                </Text>
                <Text className="text-[11.5px] text-muted">
                  {`Primera apertura ${formatAgo(pub.viewedAt)}`}
                </Text>
              </View>
              {source === "live" ? (
                <PillButton
                  label="Revisar"
                  icon="arrows-rotate-right"
                  size="sm"
                  variant="ghost"
                  isLoading={checkingPub}
                  onPress={() => {
                    setCheckingPub(true);
                    void refreshPub()
                      .then((changed) => {
                        toast.show({
                          label: changed ? "Estado actualizado." : "Sin novedades en el enlace.",
                          variant: changed ? "success" : "default",
                        });
                      })
                      .finally(() => setCheckingPub(false));
                  }}
                />
              ) : null}
            </View>
          ) : null}
        </FormCard>
      ) : null}

      {/* Portal del cliente: publicar, actualizar o quitar */}
      {source === "live" && linkedPortal && doc.number && doc.status !== "draft" ? (
        <FormCard title="Portal del cliente" icon="globe">
          <View className="gap-2">
            <Text className="text-[12.5px] text-muted">
              {inPortal
                ? `Publicada en el portal de ${linkedPortal.client.name}. Los pagos y firmas se reflejan al instante.`
                : portalLoaded
                  ? `Aún no está en el portal de ${linkedPortal.client.name}.`
                  : `Comprobando portal de ${linkedPortal.client.name}…`}
            </Text>
            <View className="flex-row flex-wrap gap-2">
              <PillButton
                label={inPortal ? "Actualizar en portal" : "Publicar en portal"}
                icon={inPortal ? "arrows-rotate-right" : "paper-plane"}
                size="sm"
                variant={inPortal ? "secondary" : "primary"}
                isLoading={portalBusy}
                onPress={async () => {
                  setPortalBusy(true);
                  try {
                    const ready = doc.share?.token ? doc : await shareDoc(doc.id);
                    await publishDocToPortal(ready, linkedPortal.client.id, pub);
                    const rec = await docInPortal(ready.id).catch(() => null);
                    setPortalState({
                      docId: ready.id,
                      record: rec || {
                        id: ready.id,
                        client_id: linkedPortal.client.id,
                        status: st,
                        updated_at: nowIso(),
                      },
                      loaded: true,
                    });
                    void hapticSuccess();
                    toast.show({
                      label: inPortal
                        ? `Actualizada en ${linkedPortal.client.name}.`
                        : `Publicada en el portal de ${linkedPortal.client.name}.`,
                      variant: "success",
                    });
                  } catch (e) {
                    toast.show({
                      label: e instanceof Error ? e.message : "No se pudo publicar en el portal.",
                      variant: "danger",
                    });
                  } finally {
                    setPortalBusy(false);
                  }
                }}
              />
              {inPortal ? (
                <PillButton
                  label="Quitar"
                  icon="xmark"
                  size="sm"
                  variant="ghost"
                  disabled={portalBusy}
                  onPress={async () => {
                    setPortalBusy(true);
                    try {
                      await unpublishDocFromPortal(doc.id);
                      setPortalState({ docId: doc.id, record: null, loaded: true });
                      toast.show({ label: "Quitada del portal del cliente.", variant: "success" });
                    } catch (e) {
                      toast.show({
                        label: e instanceof Error ? e.message : "No se pudo quitar del portal.",
                        variant: "danger",
                      });
                    } finally {
                      setPortalBusy(false);
                    }
                  }}
                />
              ) : null}
            </View>
          </View>
        </FormCard>
      ) : null}

      {/* Registrar pago */}
      {payOpen ? (
        <FormCard title="Registrar pago" icon="circle-dollar">
          <FieldBox
            label={`Importe (${cur})`}
            value={payAmount}
            onChangeText={(v) => {
              setPayAmount(v);
              setPayErr(null);
            }}
            placeholder={amountText(t.due)}
            keyboardType="decimal-pad"
            hint={`Saldo pendiente: ${ngMoney(t.due, cur)}`}
            error={payErr || undefined}
          />
          <DateField
            label="Fecha del pago"
            value={payDate}
            onChange={setPayDate}
            presets={datePresets().slice(0, 2)}
          />
          <ChipGroup
            label="Forma de pago"
            options={methods.map((m) => ({ id: m, label: m }))}
            value={payMethod}
            onChange={(v) => setPayMethod(String(v))}
          />
          {needsRate ? (
            <>
              <FieldBox
                label={`Tasa del día (1 ${unitName(strongest(cur, base))} = ? ${unitName(strongest(cur, base) === cur ? base : cur)})`}
                value={payRate}
                onChangeText={(v) => {
                  setPayRate(v);
                  setPayErr(null);
                }}
                placeholder={
                  doc.equiv?.currency === base && doc.equiv.rate
                    ? amountText(doc.equiv.rate)
                    : "Ej. 36,50"
                }
                keyboardType="decimal-pad"
              />
              <ChipGroup
                label="Fuente de la tasa"
                options={RATE_SOURCES.map((s) => ({ id: s, label: s }))}
                value={payRateSource}
                onChange={(v) => setPayRateSource(String(v))}
              />
            </>
          ) : null}
          <FieldBox
            label="Nota"
            value={payNote}
            onChangeText={setPayNote}
            placeholder="Referencia o comentario"
          />
          <SwitchRow
            label="Generar recibo"
            description="Queda en Recibos, enlazado a este pago."
            value={payReceipt}
            onChange={setPayReceipt}
          />
          <View className="flex-row justify-end gap-2">
            <PillButton
              label="Cancelar"
              size="sm"
              variant="ghost"
              onPress={() => setPayOpen(false)}
            />
            <PillButton label="Guardar pago" icon="check" size="sm" onPress={registerPayment} />
          </View>
        </FormCard>
      ) : null}

      {/* Pasar cotización o propuesta a factura */}
      {isSignable(doc) && doc.status !== "void" && !convertedInvoice ? (
        <FormCard title="Pasar a factura" icon="file-dollar">
          <Text className="text-[12.5px] text-muted">
            Crea una factura borrador con los mismos conceptos y marca esta{" "}
            {DOC_WORD[doc.type]?.toLowerCase() || "oferta"} como aceptada.
          </Text>
          <View className="flex-row flex-wrap gap-2">
            <PillButton
              label="Crear factura"
              icon="file-dollar"
              size="sm"
              variant={st === "accepted" ? "primary" : "secondary"}
              onPress={() => convertToInvoice(false)}
            />
            <PillButton
              label="Factura + proyecto"
              icon="briefcase"
              size="sm"
              variant="secondary"
              onPress={() => convertToInvoice(true)}
            />
          </View>
        </FormCard>
      ) : null}

      {doc.type === "proposal" ? (
        <ProposalPreview
          doc={doc}
          locked={locked}
          onEdit={() => ui.open({ kind: "proposal", id: doc.id })}
        />
      ) : null}

      {/* Conceptos y totales */}
      <FormCard title="Conceptos" icon="list-ul">
        {(doc.items || []).length === 0 ? (
          <Text className="text-[12.5px] text-muted">Sin conceptos.</Text>
        ) : (
          (doc.items || []).map((it, i) => (
            <View key={it.id || i} className="gap-0.5">
              <View className="flex-row items-start justify-between gap-3">
                <Text className="min-w-0 flex-1 text-[13px] font-semibold text-foreground">
                  {it.name || "Concepto"}
                </Text>
                <Text
                  style={{ fontVariant: ["tabular-nums"] }}
                  className="text-[13px] font-semibold text-foreground"
                >
                  {ngMoney((Number(it.qty) || 0) * (Number(it.price) || 0), cur)}
                </Text>
              </View>
              <Text className="text-[11.5px] text-muted">
                {Number(it.qty) || 0} × {ngMoney(Number(it.price) || 0, cur)}
                {it.description ? ` · ${it.description}` : ""}
              </Text>
            </View>
          ))
        )}
        <Separator />
        <View className="gap-1.5">
          <Line label="Subtotal" value={ngMoney(t.subtotal, cur)} />
          {t.discount ? <Line label="Descuento" value={`−${ngMoney(t.discount, cur)}`} /> : null}
          {t.tax ? (
            <Line
              label={`${String(doc.tax?.label || "IVA")} ${Number(doc.tax?.rate) || 0} %`}
              value={ngMoney(t.tax, cur)}
            />
          ) : null}
          {t.withholding ? (
            <Line label="Retención" value={`−${ngMoney(t.withholding, cur)}`} />
          ) : null}
          {t.shipping ? <Line label="Envío" value={ngMoney(t.shipping, cur)} /> : null}
          <Line label="Total" value={ngMoney(t.total, cur)} strong />
          {isInvoice ? (
            <Line
              label="Cobrado"
              value={ngMoney(t.paid, cur)}
              tone={t.paid > 0 ? "success" : undefined}
            />
          ) : null}
          {isInvoice && t.due > 0 ? (
            <Line label="Saldo" value={ngMoney(t.due, cur)} strong tone="danger" />
          ) : null}
        </View>
      </FormCard>

      {/* Pagos */}
      {isInvoice ? (
        <FormCard title={`Pagos (${payments.length})`} icon="circle-dollar">
          {payments.length === 0 ? (
            <Text className="text-[12.5px] text-muted">Aún no hay pagos registrados.</Text>
          ) : (
            payments.map((p) => (
              <View key={p.id} className="flex-row items-center gap-3">
                <View className="h-8 w-8 items-center justify-center rounded-xl bg-success/15">
                  <PortalIcon name="check" size={14} color="#34c759" />
                </View>
                <View className="min-w-0 flex-1">
                  <Text className="text-[13px] font-semibold text-foreground">
                    {ngMoney(Number(p.amount) || 0, cur)}
                  </Text>
                  <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                    {[formatShortDate(p.date), p.method, p.note].filter(Boolean).join(" · ")}
                  </Text>
                </View>
                {p.receiptId && data.docs.some((d) => d.id === p.receiptId) ? (
                  <PillButton
                    label="Recibo"
                    icon="receipt"
                    size="sm"
                    variant="secondary"
                    onPress={() => ui.open({ kind: "doc", id: p.receiptId! })}
                  />
                ) : null}
                <ScalePressable
                  onPress={() =>
                    confirmAction({
                      title: "Borrar pago",
                      message: `¿Borrar el pago de ${ngMoney(Number(p.amount) || 0, cur)}?${p.receiptId ? " Su recibo también se borra." : ""}`,
                      onConfirm: () => {
                        if (p.receiptId) remove("docs", p.receiptId);
                        update(
                          { ...doc, payments: (doc.payments || []).filter((x) => x.id !== p.id) },
                          "Pago borrado."
                        );
                      },
                    })
                  }
                  scaleTo={0.9}
                  hitSlop={8}
                  accessibilityLabel="Borrar pago"
                  className="h-8 w-8 items-center justify-center rounded-full"
                >
                  <PortalIcon name="trash-bin" size={14} color={muted} />
                </ScalePressable>
              </View>
            ))
          )}
        </FormCard>
      ) : null}

      {/* Vínculos: proyecto, factura generada, factura cobrada o cotización de origen */}
      {project || convertedInvoice || fromQuoteDoc ? (
        <NgList>
          {[
            project ? (
              <NgRow
                key="p"
                icon="briefcase"
                title={project.name}
                description="Proyecto vinculado"
                onPress={() => ui.open({ kind: "project", id: project.id })}
                right={<PortalIcon name="chevron-right" size={14} color={muted} />}
              />
            ) : null,
            convertedInvoice ? (
              <NgRow
                key="inv"
                icon="file-dollar"
                title={convertedInvoice.number || "Factura borrador"}
                description={doc.type === "receipt" ? "Factura cobrada" : "Factura generada"}
                onPress={() => ui.open({ kind: "doc", id: convertedInvoice.id })}
                right={<PortalIcon name="chevron-right" size={14} color={muted} />}
              />
            ) : null,
            fromQuoteDoc ? (
              <NgRow
                key="src"
                icon="file-text"
                title={fromQuoteDoc.number || fromQuoteDoc.title || "Origen"}
                description={`${DOC_WORD[fromQuoteDoc.type] || "Documento"} de origen`}
                onPress={() => ui.open({ kind: "doc", id: fromQuoteDoc.id })}
                right={<PortalIcon name="chevron-right" size={14} color={muted} />}
              />
            ) : null,
          ].filter(Boolean)}
        </NgList>
      ) : null}

      <CollapsibleSection
        open={moreOpen}
        onToggle={() => setMoreOpen((v) => !v)}
        title="Más acciones"
        icon="ellipsis"
      >
        <View className="gap-2">
          {isSignable(doc) &&
          st !== "accepted" &&
          st !== "declined" &&
          doc.status !== "draft" ? (
            <View className="flex-row gap-2">
              <PillButton
                label="Aceptada"
                icon="check"
                size="sm"
                variant="secondary"
                className="flex-1"
                onPress={() => update({ ...doc, status: "accepted" }, "Marcada como aceptada.")}
              />
              <PillButton
                label="Rechazada"
                icon="xmark"
                size="sm"
                variant="danger-soft"
                className="flex-1"
                onPress={() => update({ ...doc, status: "declined" }, "Marcada como rechazada.")}
              />
            </View>
          ) : null}
          {doc.status === "void" ? (
            <PillButton
              label="Recuperar documento"
              icon="arrow-rotate-right"
              size="sm"
              variant="secondary"
              onPress={() => update({ ...doc, status: "sent" }, "Documento recuperado.")}
            />
          ) : doc.status !== "draft" && doc.type !== "receipt" ? (
            <View className="gap-1">
              <ProgressButton
                label={`Mantén para anular ${DOC_WORD[doc.type]?.toLowerCase() || "documento"}`}
                completedLabel="Anulado"
                icon="circle-xmark"
                variant="danger"
                holdDuration={1400}
                onComplete={() => update({ ...doc, status: "void" }, "Documento anulado.")}
              />
              <Text className="px-1 text-[11px] text-muted">
                Deja de contar en tus informes. Puedes recuperarlo después.
              </Text>
            </View>
          ) : null}
          {doc.status === "draft" ? (
            <PillButton
              label="Eliminar borrador"
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              onPress={() =>
                confirmAction({
                  title: "Eliminar borrador",
                  message: "Se borra del panel. No se puede deshacer.",
                  onConfirm: () => {
                    remove("docs", doc.id);
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          <Text className="text-[11px] leading-[16px] text-muted">
            La edición completa (diseño, bloques de propuesta, firma y enlaces) sigue en el panel
            web.
            {doc.updatedAt ? ` Último cambio ${formatAgo(doc.updatedAt)}.` : ""}
          </Text>
        </View>
      </CollapsibleSection>
    </Hoja>
  );
}

// ── Gasto ──

export function ExpenseHoja({
  id,
  capture = false,
  pending = false,
}: {
  id?: string | null;
  capture?: boolean;
  pending?: boolean;
}): JSX.Element {
  const { data, put, remove, deleteFile, uploadFile, pendingPhoto, takePendingPhoto } =
    useNegocio();
  const undo = useUndoToast();
  const ui = useNgUi();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const base = data?.settings.currency || "USD";
  const existing = id ? data?.expenses.find((e) => e.id === id) || null : null;
  const lastCategory = useMemo(() => {
    const sorted = [...(data?.expenses || [])].sort((a, b) =>
      (b.createdAt || b.date).localeCompare(a.createdAt || a.date)
    );
    return sorted[0]?.categoryId || "";
  }, [data?.expenses]);

  const [x, setX] = useState<NgExpense>(
    () =>
      existing ?? {
        id: ngUid(),
        title: "",
        amount: 0,
        currency: base,
        rate: 0,
        rateSource: "BCV",
        vendorId: "",
        vendor: "",
        categoryId: lastCategory || data?.categories.find((c) => !c.archived)?.id || "",
        date: todayIso(),
        method: "",
        notes: "",
        receipt: null,
      }
  );
  const [amountText_, setAmountText] = useState(
    existing ? amountText(Number(existing.amount) || 0) : ""
  );
  const [rateText, setRateText] = useState(
    existing?.rate ? String(existing.rate).replace(".", ",") : ""
  );
  const [err, setErr] = useState<string | null>(null);
  // Recibo: la foto nueva se sube al guardar; quitarlo borra el archivo al guardar.
  const [photo, setPhoto] = useState<PickedPhoto | null>(() => (pending ? pendingPhoto : null));
  // La foto recuperada ya está en esta hoja: se quita del aviso.
  useEffect(() => {
    if (pending) takePendingPhoto();
  }, [pending, takePendingPhoto]);
  const [dropReceipt, setDropReceipt] = useState(false);
  const [busy, setBusy] = useState(false);

  async function addPhoto(source?: "camera" | "library"): Promise<void> {
    const src = source ?? (await chooseSource("Foto del recibo"));
    if (!src) return;
    try {
      const picked = await pickPhoto(src);
      if (picked) {
        setPhoto(picked);
        setDropReceipt(false);
        void hapticTap();
      }
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo abrir la cámara.",
        variant: "danger",
      });
    }
  }

  // «Foto de un recibo»: la hoja se abre directo en la cámara.
  const capturedRef = useRef(false);
  useEffect(() => {
    if (!capture || capturedRef.current || existing) return;
    capturedRef.current = true;
    void addPhoto("camera");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [capture, existing]);

  if (!data) return <MissingHoja onClose={ui.close} what="Negocio" />;
  if (id && !existing) return <MissingHoja onClose={ui.close} what="Gasto" />;

  const currentReceipt = !dropReceipt ? x.receipt || null : null;
  const receiptUrl = photo
    ? photo.uri
    : currentReceipt
      ? fileUrlOf(currentReceipt)
      : null;
  const receiptIsPdf = !photo && currentReceipt?.type === "application/pdf";

  const categories = data.categories
    .filter((c) => !c.archived || c.id === x.categoryId)
    .sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
  const strong = strongest(x.currency, base);
  const vendorQuery = (x.vendor || "").trim().toLowerCase();
  const vendorSuggestions = vendorQuery
    ? data.vendors
        .filter(
          (v) => v.name.toLowerCase().includes(vendorQuery) && v.name.toLowerCase() !== vendorQuery
        )
        .slice(0, 5)
    : [];
  const amount = parseAmount(amountText_);
  const rate = parseAmount(rateText);
  const inBase = x.currency === base ? amount : convert(amount, x.currency, base, rate);

  async function save(): Promise<void> {
    if (!data || busy) return;
    if (!x.title.trim()) {
      setErr("Escribe en qué se gastó.");
      return;
    }
    if (!(amount > 0)) {
      setErr("Escribe un importe mayor que cero.");
      return;
    }
    if (x.currency !== base && !(rate > 0)) {
      setErr(`Falta la tasa del día para pasarlo a ${base}.`);
      return;
    }
    // La primera vez se proponen las categorías de siempre.
    let categoryId = x.categoryId || "";
    if (!data.categories.length) {
      DEFAULT_CATEGORIES.forEach(([name, color], order) => {
        const cid = ngUid();
        if (order === 0) categoryId = cid;
        put("categories", { id: cid, name, color, order, archived: false });
      });
    }
    // Proveedor: se reutiliza si ya existe con ese nombre; si no, se crea.
    const vendorName = (x.vendor || "").trim();
    let vendorId = "";
    if (vendorName) {
      const found = data.vendors.find(
        (v) => v.name.trim().toLowerCase() === vendorName.toLowerCase()
      );
      if (found) vendorId = found.id;
      else {
        vendorId = ngUid();
        put("vendors", { id: vendorId, name: vendorName, domain: "", categoryId });
      }
    }
    const final: NgExpense = {
      ...x,
      title: x.title.trim(),
      amount: round2(amount),
      rate: x.currency === base ? 0 : rate,
      rateBase: x.currency === base ? undefined : base,
      categoryId,
      vendorId,
      vendor: vendorName,
      notes: (x.notes || "").trim(),
    };
    if (final.rateBase === undefined) delete final.rateBase;
    // El recibo nuevo se sube antes de guardar el gasto; el viejo se borra después.
    const oldReceipt = existing?.receipt || null;
    if (photo) {
      setBusy(true);
      try {
        const up = await uploadFile(photo, { kind: "receipt", ownerTable: "crm_expenses", ownerId: final.id });
        final.receipt = {
          id: up.id,
          name: up.name,
          type: up.type,
          size: up.size,
          ...(up.bucket && up.path ? { bucket: up.bucket, path: up.path } : null),
          ...(up.localUri ? { localUri: up.localUri } : null),
        };
      } catch (e) {
        setBusy(false);
        setErr(e instanceof Error ? e.message : "No se pudo subir el recibo.");
        return;
      }
      if (oldReceipt?.id && oldReceipt.id !== final.receipt?.id) deleteFile(oldReceipt);
    } else if (dropReceipt) {
      final.receipt = null;
      if (oldReceipt?.id) deleteFile(oldReceipt);
    }
    put("expenses", final);
    setBusy(false);
    void hapticSuccess();
    toast.show({ label: existing ? "Gasto actualizado." : "Gasto guardado.", variant: "success" });
    ui.close();
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow={existing ? "Editar gasto" : "Nuevo gasto"}
      title={x.title.trim() || "Gasto"}
      subtitle={
        amount > 0
          ? `${ngMoney(amount, x.currency)}${x.currency !== base && inBase != null ? ` · ≈ ${ngMoney(inBase, base)}` : ""}`
          : "Lo que pagaste, cuándo y a quién"
      }
      footer={
        <View className="w-full flex-row items-center justify-end gap-2">
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar gasto"
              onPress={() => {
                const snapshot = existing;
                remove("expenses", snapshot.id);
                ui.close();
                undo({
                  label: `Gasto «${snapshot.title}» eliminado`,
                  description: snapshot.receipt
                    ? "Su recibo se borra al cerrarse este aviso."
                    : undefined,
                  undoneLabel: "Gasto recuperado.",
                  onUndo: () => put("expenses", snapshot),
                  onCommit: () => {
                    if (snapshot.receipt?.id) deleteFile(snapshot.receipt);
                  },
                });
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label="Cancelar" size="sm" variant="ghost" onPress={ui.close} />
          <PillButton
            label="Guardar"
            icon="check"
            size="sm"
            isLoading={busy}
            onPress={() => void save()}
          />
        </View>
      }
    >
      <FormCard
        title="Recibo"
        icon="paperclip"
        badge={
          photo ? <Text className="text-[11px] text-muted">Se sube al guardar</Text> : undefined
        }
      >
        {receiptUrl && !receiptIsPdf ? (
          <NgPanelImage url={receiptUrl} aspectRatio={16 / 10} label="Foto del recibo" />
        ) : receiptIsPdf ? (
          <View className="flex-row items-center gap-2.5 rounded-2xl bg-surface px-3 py-2.5">
            <PortalIcon name="file-text" size={16} color={muted} />
            <Text className="min-w-0 flex-1 text-[12.5px] text-foreground" numberOfLines={1}>
              {currentReceipt?.name || "Recibo en PDF"}
            </Text>
            <Text className="text-[11px] text-muted">PDF</Text>
          </View>
        ) : (
          <Text className="text-[12px] leading-[17px] text-muted">
            Saca una foto del recibo o la factura: se reduce y se guarda con el gasto, igual que en
            el panel.
          </Text>
        )}
        <View className="flex-row flex-wrap gap-2">
          <PillButton
            label={receiptUrl ? "Otra foto" : "Tomar foto"}
            icon="camera"
            size="sm"
            variant={receiptUrl ? "secondary" : "primary"}
            onPress={() => void addPhoto("camera")}
          />
          <PillButton
            label="Galería"
            icon="picture"
            size="sm"
            variant="secondary"
            onPress={() => void addPhoto("library")}
          />
          {receiptUrl || receiptIsPdf ? (
            <PillButton
              label="Quitar"
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              onPress={() => {
                if (photo) setPhoto(null);
                else setDropReceipt(true);
              }}
            />
          ) : null}
        </View>
      </FormCard>

      <FormCard title="Gasto" icon="receipt">
        <FieldBox
          label="Concepto"
          required
          value={x.title}
          onChangeText={(v) => {
            setX({ ...x, title: v });
            setErr(null);
          }}
          placeholder="Suscripción de Figma"
          maxLength={120}
        />
        <View className="flex-row gap-2">
          <View className="flex-1">
            <FieldBox
              label="Importe"
              required
              value={amountText_}
              onChangeText={(v) => {
                setAmountText(v);
                setErr(null);
              }}
              keyboardType="decimal-pad"
              placeholder="0,00"
            />
          </View>
        </View>
        <ChipGroup
          label="Moneda"
          options={NG_CURRENCY_CODES.map((c) => ({ id: c, label: c }))}
          value={x.currency}
          onChange={(v) => setX({ ...x, currency: String(v) })}
        />
        {x.currency !== base ? (
          <View className="gap-2">
            <FieldBox
              label={`Tasa del día del pago: 1 ${unitName(strong)} = ? ${unitName(strong === x.currency ? base : x.currency)}`}
              value={rateText}
              onChangeText={setRateText}
              keyboardType="decimal-pad"
              placeholder="36,50"
              hint="Con ella se pasa a tu moneda principal; no cambia aunque cambie la tasa."
            />
            <ChipGroup
              options={RATE_SOURCES.map((s) => ({ id: s, label: s }))}
              value={x.rateSource || "BCV"}
              onChange={(v) => setX({ ...x, rateSource: String(v) })}
            />
          </View>
        ) : null}
        <DateField
          label="Fecha"
          value={x.date}
          onChange={(iso) => setX({ ...x, date: iso })}
          presets={datePresets().slice(0, 2)}
        />
      </FormCard>

      <FormCard title="Clasificación" icon="tag">
        {categories.length ? (
          <DropdownSelect
            label="Categoría"
            options={categories.map((c) => ({
              id: c.id,
              label: c.archived ? `${c.name} (archivada)` : c.name,
              color: categoryColor(c.color),
            }))}
            value={x.categoryId || ""}
            onChange={(cid) => setX({ ...x, categoryId: cid })}
          />
        ) : (
          <Text className="text-[12px] text-muted">
            Al guardar se crean las categorías de siempre (software, nube, publicidad…).
          </Text>
        )}
        <FieldBox
          label="Proveedor"
          value={x.vendor || ""}
          onChangeText={(v) => setX({ ...x, vendor: v })}
          placeholder="Figma"
        />
        {vendorSuggestions.length ? (
          <View className="flex-row flex-wrap gap-1.5">
            {vendorSuggestions.map((v) => (
              <ScalePressable
                key={v.id}
                onPress={() =>
                  setX({ ...x, vendor: v.name, categoryId: v.categoryId || x.categoryId })
                }
                scaleTo={0.96}
                className="rounded-full border border-border bg-surface px-3 py-1.5"
              >
                <Text className="text-[12px] font-medium text-foreground">{v.name}</Text>
              </ScalePressable>
            ))}
          </View>
        ) : null}
        <ChipGroup
          label="Forma de pago"
          options={PAY_METHODS.map((m) => ({ id: m, label: m }))}
          value={x.method || ""}
          allowEmpty
          onChange={(v) => setX({ ...x, method: String(v) })}
        />
        <FieldBox
          label="Notas"
          value={x.notes || ""}
          onChangeText={(v) => setX({ ...x, notes: v })}
          multiline
          placeholder="Detalles para recordar"
        />
      </FormCard>
      {err ? <Text className="px-1 text-[12px] font-semibold text-danger">{err}</Text> : null}
    </Hoja>
  );
}

// ── Tarea ──

export function TaskHoja({
  id,
  projectId = "",
  status = "todo",
}: {
  id?: string | null;
  projectId?: string;
  status?: string;
}): JSX.Element {
  const { data, put, remove, startTimer } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const existing = id ? data?.tasks.find((t) => t.id === id) || null : null;

  const [t, setT] = useState<NgTask | null>(() => {
    if (existing)
      return {
        ...existing,
        checklist: [...(existing.checklist || [])],
        comments: [...(existing.comments || [])],
      };
    if (!data) return null;
    return {
      id: ngUid(),
      num: nextNum(data, projectId),
      projectId,
      parentId: "",
      title: "",
      status,
      priority: "",
      startDate: "",
      dueDate: "",
      value: 0,
      rate: null,
      description: "",
      checklist: [],
      comments: [],
      links: [],
      refs: [],
      order: nextOrder(data, status),
      doneAt: status === "done" ? nowIso() : "",
      invoiceId: "",
    };
  });
  const [dirty, setDirty] = useState(false);
  const [newCheck, setNewCheck] = useState("");
  const [newComment, setNewComment] = useState("");
  const [err, setErr] = useState<string | null>(null);

  if (!data || !t) return <MissingHoja onClose={ui.close} what="Tarea" />;
  if (id && !existing) return <MissingHoja onClose={ui.close} what="Tarea" />;

  const change = (next: NgTask) => {
    setT(next);
    setDirty(true);
    setErr(null);
  };

  function save(close: boolean): boolean {
    if (!data || !t) return false;
    if (!t.title.trim()) {
      setErr("Ponle un título a la tarea.");
      return false;
    }
    let final: NgTask = { ...t, title: t.title.trim() };
    // Cambiar de proyecto le da número nuevo; la clave vieja sigue llevando a la tarea.
    if (existing && (existing.projectId || "") !== (final.projectId || "")) {
      const plan = moveTaskPlan(
        data,
        { ...existing, ...final, projectId: existing.projectId },
        final.projectId || ""
      );
      for (const moved of plan.tasks) {
        if (moved.id === final.id) final = { ...final, num: moved.num, oldKeys: moved.oldKeys };
        else put("tasks", moved);
      }
      for (const e of plan.time) put("time", e);
    }
    put("tasks", final);
    void hapticSuccess();
    setDirty(false);
    if (!existing)
      toast.show({ label: `Tarea ${taskKey(final, data)} creada.`, variant: "success" });
    if (close) ui.close();
    return true;
  }

  function close(): void {
    if (dirty && existing && t?.title.trim()) save(true);
    else ui.close();
  }

  const entries = data.time.filter((e) => e.taskId === t.id);
  const minutes = Math.round(entries.reduce((s, e) => s + entryMinutes(e), 0));
  const checks = t.checklist || [];
  const checksDone = checks.filter((c) => c.done).length;
  const key = existing ? taskKey(existing, data) : taskKey(t, data);
  const projectOptions = data.projects
    .filter((p) => p.status !== "completed" || p.id === t.projectId)
    .map((p) => ({ id: p.id, label: p.name, description: projectCode(p) }));

  return (
    <Hoja
      open
      onClose={close}
      eyebrow={existing ? key : "Nueva tarea"}
      title={t.title.trim() || "Sin título"}
      subtitle={[
        t.projectId ? data.projects.find((p) => p.id === t.projectId)?.name : "Sin proyecto",
        minutes ? durationText(minutes) : "",
      ]
        .filter(Boolean)
        .join(" · ")}
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              onPress={() =>
                confirmAction({
                  title: "Eliminar tarea",
                  message:
                    "Se borra con sus subtareas. Sus horas se quedan en el proyecto, sin tarea.",
                  onConfirm: () => {
                    const plan = removeTaskPlan(data, existing);
                    if (plan.putProject) put("projects", plan.putProject);
                    for (const e of plan.putTime) put("time", e);
                    for (const x of plan.putTasks) put("tasks", x);
                    for (const tid of plan.removeTasks) remove("tasks", tid);
                    ui.close();
                  },
                })
              }
            />
          ) : null}
          {existing ? (
            <PillButton
              label="Cronometrar"
              icon="stopwatch"
              size="sm"
              variant="secondary"
              onPress={() => {
                if (dirty) save(false);
                startTimer({ projectId: t.projectId, taskId: t.id });
                toast.show({ label: "Temporizador en marcha.", variant: "success" });
                ui.close();
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton
            label={existing ? "Guardar" : "Crear tarea"}
            icon="check"
            size="sm"
            disabled={existing ? !dirty : false}
            onPress={() => save(true)}
          />
        </View>
      }
    >
      <FieldBox
        label="Título"
        required
        value={t.title}
        onChangeText={(v) => change({ ...t, title: v })}
        placeholder="Qué hay que hacer"
        error={err || undefined}
        autoFocus={!existing}
      />

      <StatusStepper
        label="Estado"
        steps={NG_TASK_ORDER.map((s) => ({
          id: s,
          label: NG_TASK_STATUS[s].label,
          color: NG_TASK_STATUS[s].color,
        }))}
        value={t.status}
        onChange={(s) => change(setTaskStatus(t, s, data))}
        scrollable
        compact
      />

      <ChipGroup
        label="Prioridad"
        options={[
          { id: "", label: "Ninguna" },
          ...Object.entries(NG_PRIORITY).map(([k, v]) => ({
            id: k,
            label: v.label,
            color: v.color,
          })),
        ]}
        value={t.priority || ""}
        onChange={(v) => change({ ...t, priority: String(v) })}
      />

      {projectOptions.length ? (
        <DropdownSelect
          label="Proyecto"
          placeholder="Sin proyecto"
          options={projectOptions}
          value={t.projectId || ""}
          allowEmpty
          emptyLabel="Sin proyecto"
          onChange={(pid) => change({ ...t, projectId: pid })}
        />
      ) : null}

      <DateField
        label="Fecha límite"
        value={t.dueDate || ""}
        onChange={(iso) => change({ ...t, dueDate: iso })}
        presets={datePresets().slice(2)}
        allowEmpty
      />

      <FieldBox
        label="Descripción"
        value={t.description || ""}
        onChangeText={(v) => change({ ...t, description: v })}
        multiline
        placeholder="Detalles, enlaces o criterios de entrega"
      />

      <FormCard
        title={`Lista de pasos${checks.length ? ` · ${checksDone}/${checks.length}` : ""}`}
        icon="list-check"
      >
        {checks.map((c) => (
          <View key={c.id} className="flex-row items-center gap-2.5">
            <ScalePressable
              onPress={() => {
                void hapticTap();
                change({
                  ...t,
                  checklist: checks.map((x) => (x.id === c.id ? { ...x, done: !x.done } : x)),
                });
              }}
              scaleTo={0.9}
              hitSlop={6}
              accessibilityLabel={c.done ? "Marcar pendiente" : "Marcar hecho"}
              style={c.done ? { backgroundColor: accent, borderColor: accent } : undefined}
              className="h-6 w-6 items-center justify-center rounded-lg border-2 border-border"
            >
              {c.done ? <PortalIcon name="check" size={12} color="#fff" /> : null}
            </ScalePressable>
            <Text
              className={`min-w-0 flex-1 text-[13px] ${c.done ? "text-muted line-through" : "text-foreground"}`}
            >
              {c.text}
            </Text>
            <ScalePressable
              onPress={() => change({ ...t, checklist: checks.filter((x) => x.id !== c.id) })}
              scaleTo={0.9}
              hitSlop={6}
              accessibilityLabel="Quitar paso"
              className="h-7 w-7 items-center justify-center rounded-full"
            >
              <PortalIcon name="xmark" size={12} color={muted} />
            </ScalePressable>
          </View>
        ))}
        <View className="flex-row items-center gap-2">
          <View className="flex-1">
            <FieldBox
              value={newCheck}
              onChangeText={setNewCheck}
              placeholder="Añadir un paso"
              returnKeyType="done"
              onSubmitEditing={() => {
                if (!newCheck.trim()) return;
                change({
                  ...t,
                  checklist: [...checks, { id: ngUid(), text: newCheck.trim(), done: false }],
                });
                setNewCheck("");
              }}
            />
          </View>
          <PillButton
            icon="plus"
            size="sm"
            variant="secondary"
            disabled={!newCheck.trim()}
            onPress={() => {
              change({
                ...t,
                checklist: [...checks, { id: ngUid(), text: newCheck.trim(), done: false }],
              });
              setNewCheck("");
            }}
          />
        </View>
      </FormCard>

      {existing ? (
        <FormCard title={`Comentarios (${(t.comments || []).length})`} icon="comment">
          {(t.comments || []).map((c) => (
            <View key={c.id} className="gap-0.5 rounded-2xl bg-surface px-3 py-2">
              <Text className="text-[13px] leading-[18px] text-foreground">{c.text}</Text>
              <Text className="text-[10.5px] text-muted">{formatAgo(c.at)}</Text>
            </View>
          ))}
          <View className="flex-row items-center gap-2">
            <View className="flex-1">
              <FieldBox
                value={newComment}
                onChangeText={setNewComment}
                placeholder="Escribe un comentario"
              />
            </View>
            <PillButton
              icon="paper-plane"
              size="sm"
              disabled={!newComment.trim()}
              onPress={() => {
                change({
                  ...t,
                  comments: [
                    ...(t.comments || []),
                    { id: ngUid(), text: newComment.trim(), at: nowIso() },
                  ],
                });
                setNewComment("");
              }}
            />
          </View>
        </FormCard>
      ) : null}

      {entries.length ? (
        <FormCard title={`Horas · ${durationText(minutes)}`} icon="stopwatch">
          {entries
            .slice()
            .sort((a, b) => b.date.localeCompare(a.date))
            .slice(0, 5)
            .map((e) => (
              <ScalePressable
                key={e.id}
                onPress={() => ui.open({ kind: "time", id: e.id })}
                scaleTo={0.98}
                className="flex-row items-center justify-between gap-2"
              >
                <Text className="min-w-0 flex-1 text-[12.5px] text-foreground" numberOfLines={1}>
                  {formatShortDate(e.date)}
                  {e.note ? ` · ${e.note}` : ""}
                </Text>
                <Text className="text-[12.5px] font-semibold text-foreground">
                  {e.running ? "En marcha" : durationText(Number(e.minutes) || 0)}
                </Text>
              </ScalePressable>
            ))}
        </FormCard>
      ) : null}
    </Hoja>
  );
}

// ── Proyecto ──

export function ProjectHoja({
  id,
  customerId = "",
}: {
  id?: string | null;
  customerId?: string;
}): JSX.Element {
  const { data, source, put, remove, startTimer } = useNegocio();
  const { portals } = usePortal();
  const ui = useNgUi();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const existing = id ? data?.projects.find((p) => p.id === id) || null : null;
  const [editOpen, setEditOpen] = useState(!existing);
  const [sendingReport, setSendingReport] = useState(false);
  const [billOpen, setBillOpen] = useState(false);
  const [billPeriod, setBillPeriod] = useState<BillPeriod>("all");
  const [billGroup, setBillGroup] = useState<BillGroup>("task");
  const [form, setForm] = useState(() => ({
    name: existing?.name || "",
    code: existing?.code || "",
    customerId: existing?.customerId || customerId,
    spaceId: typeof existing?.spaceId === "string" ? existing.spaceId : "",
    currency:
      existing?.currency ||
      data?.customers.find((c) => c.id === customerId)?.currency ||
      data?.settings.currency ||
      "USD",
    budget: existing?.budget ? amountText(Number(existing.budget)) : "",
    rate: existing?.rate
      ? amountText(Number(existing.rate))
      : data?.settings.hourlyRate
        ? amountText(Number(data.settings.hourlyRate))
        : "",
    startDate: existing?.startDate || todayIso(),
    dueDate: existing?.dueDate || "",
    description: existing?.description || "",
  }));
  const [err, setErr] = useState<string | null>(null);

  if (!data) return <MissingHoja onClose={ui.close} what="Negocio" />;
  if (id && !existing) return <MissingHoja onClose={ui.close} what="Proyecto" />;

  const taken = takenCodes(data, existing?.id || "");
  const autoCode = codeFrom(form.name, taken);

  function saveDetails(): void {
    if (!data) return;
    if (!form.name.trim()) {
      setErr("Ponle nombre al proyecto.");
      return;
    }
    const code = cleanCode(form.code) || autoCode;
    if (taken.has(code)) {
      setErr(`La clave ${code} ya la usa otro proyecto.`);
      return;
    }
    const base: NgProject = existing ?? {
      id: ngUid(),
      name: "",
      status: "pending",
      stages: DEFAULT_STAGES.map((name) => ({ id: ngUid(), name, done: false })),
    };
    const oldCodes = Array.isArray(base.oldCodes) ? (base.oldCodes as string[]) : [];
    const final: NgProject = {
      ...base,
      name: form.name.trim(),
      code,
      customerId: form.customerId,
      spaceId: form.spaceId,
      currency: form.currency,
      budget: parseAmount(form.budget),
      rate: parseAmount(form.rate),
      startDate: form.startDate,
      dueDate: form.dueDate,
      description: form.description.trim(),
      ...(existing?.code && existing.code !== code
        ? { oldCodes: [...new Set([...oldCodes, existing.code])].slice(-10) }
        : null),
    };
    // Sin espacio no se guarda la clave (como el escritorio).
    if (!form.spaceId) delete final.spaceId;
    put("projects", final);
    void hapticSuccess();
    toast.show({
      label: existing ? "Proyecto actualizado." : `Proyecto ${code} creado.`,
      variant: "success",
    });
    if (!existing) ui.open({ kind: "project", id: final.id });
    else setEditOpen(false);
  }

  const details = (
    <View className="gap-3">
      <FieldBox
        label="Nombre"
        required
        value={form.name}
        onChangeText={(v) => {
          setForm({ ...form, name: v });
          setErr(null);
        }}
        placeholder="Sitio web de la clínica"
        error={err || undefined}
      />
      <FieldBox
        label="Clave"
        value={form.code}
        onChangeText={(v) => setForm({ ...form, code: cleanCode(v) })}
        autoCapitalize="characters"
        placeholder={autoCode}
        hint={`Las tareas se numeran ${cleanCode(form.code) || autoCode}-1, ${cleanCode(form.code) || autoCode}-2…`}
      />
      {data.customers.length ? (
        <DropdownSelect
          label="Cliente"
          placeholder="Sin cliente"
          options={data.customers.map((c) => ({
            id: c.id,
            label: c.company || c.name,
            description: c.company ? c.name : undefined,
          }))}
          value={form.customerId}
          allowEmpty
          emptyLabel="Sin cliente"
          onChange={(cid) => {
            const c = data.customers.find((x) => x.id === cid);
            setForm({ ...form, customerId: cid, currency: c?.currency || form.currency });
          }}
        />
      ) : null}
      <SpacePicker
        data={data}
        value={form.spaceId}
        onChange={(sid) => {
          const sp = data.spaces.find((x) => x.id === sid);
          // El espacio trae su cliente y su moneda si el proyecto aún no los tiene.
          setForm({
            ...form,
            spaceId: sid,
            customerId: form.customerId || sp?.customerId || "",
            currency: !existing && sp?.currency ? sp.currency : form.currency,
          });
        }}
      />
      <ChipGroup
        label="Moneda"
        options={NG_CURRENCY_CODES.map((c) => ({ id: c, label: c }))}
        value={form.currency}
        onChange={(v) => setForm({ ...form, currency: String(v) })}
      />
      <View className="flex-row gap-2">
        <View className="flex-1">
          <FieldBox
            label="Presupuesto"
            value={form.budget}
            onChangeText={(v) => setForm({ ...form, budget: v })}
            keyboardType="decimal-pad"
            placeholder="0,00"
          />
        </View>
        <View className="flex-1">
          <FieldBox
            label="Tarifa por hora"
            value={form.rate}
            onChangeText={(v) => setForm({ ...form, rate: v })}
            keyboardType="decimal-pad"
            placeholder="0,00"
          />
        </View>
      </View>
      <DateField
        label="Empieza"
        value={form.startDate}
        onChange={(iso) => setForm({ ...form, startDate: iso })}
        presets={datePresets().slice(0, 1)}
      />
      <DateField
        label="Entrega"
        value={form.dueDate}
        onChange={(iso) => setForm({ ...form, dueDate: iso })}
        presets={datePresets().slice(2)}
        allowEmpty
      />
      <FieldBox
        label="Descripción"
        value={form.description}
        onChangeText={(v) => setForm({ ...form, description: v })}
        multiline
        placeholder="Alcance, objetivos y entregables"
      />
      <PillButton
        label={existing ? "Guardar cambios" : "Crear proyecto"}
        icon="check"
        onPress={saveDetails}
      />
    </View>
  );

  if (!existing) {
    return (
      <Hoja
        open
        onClose={ui.close}
        eyebrow="Nuevo proyecto"
        title={form.name.trim() || "Proyecto"}
        subtitle="Las etapas de siempre: Arranque, En curso, Revisión y Entregado"
      >
        {details}
      </Hoja>
    );
  }

  const stats = projectStats(existing, data);
  const meta = NG_PROJECT_STATUS[existing.status] || NG_PROJECT_STATUS.pending;
  const cur = existing.currency || data.settings.currency || "USD";
  const customer = existing.customerId
    ? data.customers.find((c) => c.id === existing.customerId)
    : null;
  const tasks = data.tasks
    .filter((t) => t.projectId === existing.id && !t.parentId)
    .sort(
      (a, b) =>
        NG_TASK_ORDER.indexOf(a.status as never) - NG_TASK_ORDER.indexOf(b.status as never) ||
        (a.order || 0) - (b.order || 0)
    );
  const budget = Number(existing.budget) || 0;

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow={`Proyecto · ${projectCode(existing)}`}
      title={existing.name}
      subtitle={customer ? customer.company || customer.name : "Sin cliente"}
      footer={
        <View className="w-full flex-row items-center gap-2">
          <PillButton
            icon="trash-bin"
            size="sm"
            variant="danger-soft"
            onPress={() =>
              confirmAction({
                title: "Eliminar proyecto",
                message:
                  "Se borra con sus tareas y sus horas. Los documentos y páginas se quedan, sin proyecto.",
                onConfirm: () => {
                  const plan = removeProjectPlan(data, existing);
                  for (const d of plan.putDocs) put("docs", d);
                  for (const pg of plan.putPages) put("pages", pg);
                  for (const tid of plan.removeTasks) remove("tasks", tid);
                  for (const eid of plan.removeTime) remove("time", eid);
                  remove("projects", existing.id);
                  ui.close();
                },
              })
            }
          />
          <View className="flex-1" />
          <PillButton
            label="Cronometrar"
            icon="stopwatch"
            size="sm"
            variant="secondary"
            onPress={() => {
              startTimer({ projectId: existing.id });
              toast.show({ label: "Temporizador en marcha.", variant: "success" });
              ui.close();
            }}
          />
          <PillButton
            label="Tarea"
            icon="plus"
            size="sm"
            onPress={() => ui.open({ kind: "task", projectId: existing.id })}
          />
        </View>
      }
    >
      <View className="flex-row items-center gap-4 rounded-[22px] border border-border bg-surface-secondary p-3.5">
        <ProgressRing percent={stats.progress} size={64} color={meta.color} />
        <View className="min-w-0 flex-1 gap-1">
          <Tone label={meta.label} tone={meta.tone} />
          <Text className="text-[12.5px] text-muted">
            {stats.tasksDone}/{stats.tasksTotal} tareas · {durationText(stats.minutes)}
          </Text>
          <Text className="text-[12.5px] text-muted">
            Valor {ngMoney(stats.value, cur)}
            {budget ? ` de ${ngMoney(budget, cur)}` : ""} · facturado {ngMoney(stats.invoiced, cur)}
          </Text>
          {existing.dueDate ? (
            <Text className="text-[12px] font-semibold text-foreground">
              Entrega {formatShortDate(existing.dueDate)}
            </Text>
          ) : null}
        </View>
      </View>

      <ChipGroup
        label="Estado"
        options={Object.entries(NG_PROJECT_STATUS).map(([k, v]) => ({
          id: k,
          label: v.label,
          color: v.color,
        }))}
        value={existing.status}
        onChange={(v) => put("projects", setProjectStatus(existing, String(v)))}
      />

      <FormCard title="Etapas" icon="flag">
        {(existing.stages || []).map((s, i) => (
          <ScalePressable
            key={s.id || i}
            onPress={() => {
              void hapticTap();
              put("projects", toggleStage(existing, i));
            }}
            scaleTo={0.98}
            className="flex-row items-center gap-3"
          >
            <View
              style={s.done ? { backgroundColor: meta.color, borderColor: meta.color } : undefined}
              className="h-6 w-6 items-center justify-center rounded-full border-2 border-border"
            >
              {s.done ? (
                <PortalIcon name="check" size={12} color="#fff" />
              ) : (
                <Text className="text-[10px] font-bold text-muted">{i + 1}</Text>
              )}
            </View>
            <Text
              className={`min-w-0 flex-1 text-[13.5px] font-semibold ${s.done ? "text-foreground" : "text-muted"}`}
            >
              {s.name}
            </Text>
            {s.done && s.doneAt ? (
              <Text className="text-[11px] text-muted">{formatShortDate(s.doneAt)}</Text>
            ) : null}
          </ScalePressable>
        ))}
        {!(existing.stages || []).length ? (
          <Text className="text-[12px] text-muted">Este proyecto no tiene etapas.</Text>
        ) : null}
      </FormCard>

      {/* Facturar horas y tareas a precio cerrado */}
      {stats.unbilledMinutes > 0 || stats.unbilledTasksCount > 0 ? (() => {
        const preview = unbilledWork(existing, data, billPeriod);
        const nothing = preview.entries.length === 0 && preview.tasks.length === 0;
        return (
          <FormCard title="Trabajo sin facturar" icon="file-dollar">
            <View className="flex-row items-center justify-between gap-2">
              <View className="min-w-0 flex-1 gap-0.5">
                <Text className="text-[14px] font-bold text-foreground">
                  {ngMoney(stats.unbilledValue, cur)}
                </Text>
                <Text className="text-[12px] text-muted">
                  {[
                    stats.unbilledMinutes > 0 ? durationText(stats.unbilledMinutes) : "",
                    stats.unbilledTasksCount > 0
                      ? `${stats.unbilledTasksCount} ${stats.unbilledTasksCount === 1 ? "tarea cerrada" : "tareas cerradas"}`
                      : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </Text>
              </View>
              <PillButton
                label={billOpen ? "Cerrar" : "Facturar horas"}
                icon={billOpen ? "xmark" : "file-dollar"}
                size="sm"
                variant={billOpen ? "ghost" : "primary"}
                onPress={() => setBillOpen((v) => !v)}
              />
            </View>
            {billOpen ? (
              <View className="gap-3 pt-1">
                <ChipGroup
                  label="Qué horas"
                  options={BILL_PERIODS.map((bp) => ({ id: bp.id, label: bp.label }))}
                  value={billPeriod}
                  onChange={(v) => setBillPeriod(v as BillPeriod)}
                />
                <ChipGroup
                  label="Una línea por"
                  options={[
                    { id: "task", label: "Tarea" },
                    { id: "day", label: "Día" },
                    { id: "entry", label: "Entrada" },
                  ]}
                  value={billGroup}
                  onChange={(v) => setBillGroup(v as BillGroup)}
                />
                <View className="rounded-2xl bg-surface-secondary px-3 py-2.5">
                  <Text className="text-[12.5px] text-foreground">
                    {nothing
                      ? "No hay nada pendiente de facturar en ese tramo."
                      : `${preview.entries.length} ${preview.entries.length === 1 ? "registro" : "registros"} (${durationText(preview.minutes)}) y ${preview.tasks.length} ${preview.tasks.length === 1 ? "tarea cerrada" : "tareas cerradas"} · ${ngMoney(preview.total, cur)}`}
                  </Text>
                </View>
                <PillButton
                  label="Crear factura con lo pendiente"
                  icon="check"
                  size="sm"
                  disabled={nothing}
                  onPress={() => {
                    if (nothing) return;
                    const plan = billWorkPlan(existing, data, {
                      entries: preview.entries,
                      tasks: preview.tasks,
                      group: billGroup,
                    });
                    put("docs", plan.invoice);
                    for (const entry of plan.updatedEntries) put("time", entry);
                    for (const task of plan.updatedTasks) put("tasks", task);
                    void hapticSuccess();
                    toast.show({
                      label: "Factura creada con las horas pendientes.",
                      variant: "success",
                    });
                    setBillOpen(false);
                    ui.open({ kind: "doc", id: plan.invoice.id });
                  }}
                />
              </View>
            ) : null}
          </FormCard>
        );
      })() : null}

      {(() => {
        if (source !== "live" || !existing.customerId) return null;
        const linkedPortal = portals.find(
          (p) => p.client.crm_customer_id === existing.customerId && !p.client.archived
        );
        if (!linkedPortal) return null;
        const todayWork = collectTodayWorkForCustomer(data, existing.customerId, existing.id);
        return (
          <FormCard title="Portal del cliente" icon="globe">
            <View className="gap-2">
              <Text className="text-[12.5px] text-muted">
                {`Enlazado a ${linkedPortal.client.name}. Las etapas completadas se sincronizan solas como hitos.`}
              </Text>
              <View className="flex-row items-center justify-between gap-2">
                <Text className="min-w-0 flex-1 text-[12px] text-muted">
                  {todayWork.length
                    ? `${todayWork.length} ${todayWork.length === 1 ? "avance de hoy listo" : "avances de hoy listos"} para su reporte.`
                    : "Sin tareas completadas ni horas registradas hoy."}
                </Text>
                <PillButton
                  label="Enviar reporte"
                  icon="paper-plane"
                  size="sm"
                  variant={todayWork.length ? "primary" : "secondary"}
                  disabled={!todayWork.length}
                  isLoading={sendingReport}
                  onPress={async () => {
                    if (!existing.customerId || !todayWork.length) return;
                    setSendingReport(true);
                    try {
                      const res = await sendWorkToPortal(existing.customerId, todayWork);
                      void hapticSuccess();
                      toast.show({
                        label: res.sent
                          ? `${res.sent} ${res.sent === 1 ? "avance enviado" : "avances enviados"} al reporte de ${res.portal.name}.`
                          : `El reporte de hoy de ${res.portal.name} ya estaba al día.`,
                        variant: "success",
                      });
                    } catch (e) {
                      toast.show({
                        label: e instanceof Error ? e.message : "No se pudo enviar el reporte.",
                        variant: "danger",
                      });
                    } finally {
                      setSendingReport(false);
                    }
                  }}
                />
              </View>
            </View>
          </FormCard>
        );
      })()}

      <View className="gap-2">
        <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
          Tareas ({tasks.length})
        </Text>
        {tasks.length ? (
          <NgList>
            {tasks.slice(0, 30).map((t) => {
              const st = NG_TASK_STATUS[t.status] || NG_TASK_STATUS.todo;
              return (
                <NgRow
                  key={t.id}
                  prefix={
                    <View
                      style={{ backgroundColor: st.color }}
                      className="h-2.5 w-2.5 rounded-full"
                    />
                  }
                  title={t.title || "Sin título"}
                  description={`${taskKey(t, data)} · ${st.label}${t.dueDate ? ` · ${formatShortDate(t.dueDate)}` : ""}`}
                  onPress={() => ui.open({ kind: "task", id: t.id })}
                  right={<PortalIcon name="chevron-right" size={13} color={muted} />}
                />
              );
            })}
          </NgList>
        ) : (
          <EmptyCard
            icon="list-check"
            title="Sin tareas todavía"
            description="Crea la primera con el botón Tarea."
          />
        )}
      </View>

      <CollapsibleSection
        open={editOpen}
        onToggle={() => setEditOpen((v) => !v)}
        title="Datos del proyecto"
        icon="pencil"
      >
        {details}
      </CollapsibleSection>
    </Hoja>
  );
}

// ── Horas ──

export function TimeEntryHoja({
  id,
  projectId = "",
  taskId = "",
}: {
  id?: string | null;
  projectId?: string;
  taskId?: string;
}): JSX.Element {
  const { data, put, remove } = useNegocio();
  const undo = useUndoToast();
  const ui = useNgUi();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const existing = id ? data?.time.find((e) => e.id === id) || null : null;
  const [e, setE] = useState<NgTimeEntry>(
    () =>
      existing ?? {
        id: ngUid(),
        projectId,
        taskId,
        note: "",
        date: todayIso(),
        start: "",
        end: "",
        minutes: 0,
        running: false,
        accMs: 0,
        resumedAt: "",
        rate: null,
        billable: true,
        invoiceId: "",
      }
  );
  const [duration, setDuration] = useState(() => {
    const m = Number(existing?.minutes) || 0;
    return m ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}` : "";
  });
  const [err, setErr] = useState<string | null>(null);

  if (!data) return <MissingHoja onClose={ui.close} what="Negocio" />;
  if (id && !existing) return <MissingHoja onClose={ui.close} what="Registro" />;

  const minutes = e.running ? Math.round(entryMinutes(e)) : parseDuration(duration);
  const preview: NgTimeEntry = { ...e, minutes };
  const value = entryValue(preview, data);
  const rate = rateOf(preview, data);
  const project = e.projectId ? data.projects.find((p) => p.id === e.projectId) : null;
  const cur = project?.currency || data.settings.currency || "USD";
  const billed = existing?.invoiceId
    ? data.docs.find((d) => d.id === existing.invoiceId && d.status !== "void")
    : null;

  function save(): void {
    if (!e.running && !(minutes > 0)) {
      setErr("Escribe cuánto duró: 1:30, 90 min o 1,5.");
      return;
    }
    put("time", e.running ? e : { ...e, minutes, note: (e.note || "").trim() });
    void hapticSuccess();
    toast.show({
      label: existing ? "Horas actualizadas." : `${durationText(minutes)} registradas.`,
      variant: "success",
    });
    ui.close();
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow={existing ? "Registro de horas" : "Registrar horas"}
      title={minutes ? durationText(minutes) : "Tiempo trabajado"}
      subtitle={
        value
          ? `Vale ${ngMoney(value, cur)} · ${ngMoney(rate, cur)}/h`
          : e.billable === false
            ? "No se factura"
            : rate
              ? `${ngMoney(rate, cur)}/h`
              : "Sin tarifa"
      }
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing && !existing.running ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar registro"
              onPress={() => {
                const snapshot = existing;
                remove("time", snapshot.id);
                ui.close();
                undo({
                  label: `${durationText(Number(snapshot.minutes) || 0)} del ${formatShortDate(snapshot.date)} eliminadas`,
                  undoneLabel: "Registro recuperado.",
                  onUndo: () => put("time", snapshot),
                });
              }}
            />
          ) : null}
          <View className="flex-1" />
          <PillButton label="Guardar" icon="check" size="sm" onPress={save} />
        </View>
      }
    >
      {billed ? (
        <View className="flex-row items-center gap-2 rounded-2xl bg-success/10 px-3 py-2">
          <PortalIcon name="file-check" size={14} color="#34c759" />
          <Text className="flex-1 text-[12px] text-foreground">
            Ya está en la factura {billed.number || "en borrador"}.
          </Text>
        </View>
      ) : null}
      <DropdownSelect
        label="Proyecto"
        placeholder="Sin proyecto"
        options={data.projects.map((p) => ({
          id: p.id,
          label: p.name,
          description: projectCode(p),
        }))}
        value={e.projectId || ""}
        allowEmpty
        emptyLabel="Sin proyecto"
        onChange={(pid) => setE({ ...e, projectId: pid, taskId: "" })}
      />
      <DropdownSelect
        label="Tarea"
        placeholder="Sin tarea"
        options={data.tasks
          .filter(
            (t) =>
              (t.projectId || "") === (e.projectId || "") &&
              (t.status !== "done" || t.id === e.taskId)
          )
          .map((t) => ({
            id: t.id,
            label: t.title || "Sin título",
            description: taskKey(t, data),
          }))}
        value={e.taskId || ""}
        allowEmpty
        emptyLabel="Sin tarea"
        onChange={(tid) => setE({ ...e, taskId: tid })}
      />
      {e.running ? (
        <View className="flex-row items-center gap-2 rounded-2xl bg-accent/10 px-3 py-2">
          <PortalIcon name="stopwatch" size={14} color={accent} />
          <Text className="flex-1 text-[12px] text-foreground">
            Este registro está en marcha: la duración se guarda al detenerlo.
          </Text>
        </View>
      ) : (
        <View className="gap-2">
          <FieldBox
            label="Duración"
            value={duration}
            onChangeText={(v) => {
              setDuration(v);
              setErr(null);
            }}
            placeholder="1:30"
            hint="Escribe 1:30, 90 min, 2 h o 1,5"
            error={err || undefined}
          />
          <View className="flex-row flex-wrap gap-1.5">
            {[15, 30, 45, 60, 90, 120, 240].map((m) => (
              <ScalePressable
                key={m}
                onPress={() => {
                  void hapticTap();
                  setDuration(`${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}`);
                  setErr(null);
                }}
                scaleTo={0.95}
                className={`rounded-full border px-3 py-1.5 ${minutes === m ? "border-accent bg-accent/15" : "border-border bg-surface-secondary"}`}
              >
                <Text
                  className={`text-[12px] font-semibold ${minutes === m ? "text-accent" : "text-foreground"}`}
                >
                  {durationText(m)}
                </Text>
              </ScalePressable>
            ))}
          </View>
          <DateField
            label="Fecha"
            value={e.date}
            onChange={(iso) => setE({ ...e, date: iso })}
            presets={datePresets().slice(0, 2)}
          />
        </View>
      )}
      <FieldBox
        label="Nota"
        value={e.note || ""}
        onChangeText={(v) => setE({ ...e, note: v })}
        placeholder="Qué hiciste"
        multiline
      />
      <SwitchRow
        label="Se factura"
        description="Si lo apagas, cuenta como horas internas y no suma dinero."
        value={e.billable !== false}
        onChange={(v) => setE({ ...e, billable: v })}
      />
    </Hoja>
  );
}

// ── Enrutador de hojas ──

export function NegocioSheetHost({ sheet }: { sheet: NgSheet | null }): JSX.Element | null {
  return (
    <HojaPresence presenceKey={sheet ? JSON.stringify(sheet) : null}>
      {sheet ? <SheetRouter sheet={sheet} /> : null}
    </HojaPresence>
  );
}

function SheetRouter({ sheet }: { sheet: NgSheet }): JSX.Element | null {
  switch (sheet.kind) {
    case "ajustes":
      return <AjustesHoja key={`aj-${sheet.tab}`} tab={sheet.tab} />;
    case "pay":
      return <PayTemplateHoja key={`pay-${sheet.id || "new"}`} id={sheet.id} />;
    case "libsection":
      return <LibSectionHoja key={`lib-${sheet.id || "new"}`} id={sheet.id} />;
    case "space":
      return <SpaceHoja key={`sp-${sheet.id || `new-${sheet.parentId || ""}`}`} id={sheet.id} parentId={sheet.parentId} />;
    case "doc":
      return <DocHoja key={`doc-${sheet.id}`} id={sheet.id} />;
    case "proposal":
      return <ProposalHoja key={`prop-${sheet.id}`} id={sheet.id} />;
    case "customer":
      return <CustomerHoja key={`cus-${sheet.id}`} id={sheet.id} />;
    case "customerForm":
      return <CustomerFormHoja key={`cusf-${sheet.id || "new"}`} id={sheet.id} />;
    case "catalog":
      return <CatalogHoja key={`cat-${sheet.id || "new"}`} id={sheet.id} />;
    case "newdoc":
      return (
        <DocWizardHoja
          key={`new-${sheet.type}-${sheet.customerId || ""}-${sheet.editId || ""}-${sheet.sendOnly ? "send" : (sheet.step ?? "")}`}
          type={sheet.type}
          customerId={sheet.customerId}
          projectId={sheet.projectId}
          editId={sheet.editId}
          startStep={sheet.step}
          sendOnly={sheet.sendOnly}
          leadId={sheet.leadId}
        />
      );
    case "expense":
      return (
        <ExpenseHoja
          key={`exp-${sheet.id || "new"}`}
          id={sheet.id}
          capture={sheet.capture}
          pending={sheet.pending}
        />
      );
    case "task":
      return (
        <TaskHoja
          key={`task-${sheet.id || `new-${sheet.projectId || ""}-${sheet.status || ""}`}`}
          id={sheet.id}
          projectId={sheet.projectId}
          status={sheet.status}
        />
      );
    case "project":
      return (
        <ProjectHoja
          key={`prj-${sheet.id || `new-${sheet.customerId || ""}`}`}
          id={sheet.id}
          customerId={sheet.customerId}
        />
      );
    case "time":
      return (
        <TimeEntryHoja
          key={`time-${sheet.id || "new"}`}
          id={sheet.id}
          projectId={sheet.projectId}
          taskId={sheet.taskId}
        />
      );
    case "lead":
      return (
        <LeadHoja
          key={`lead-${sheet.id || `new-${sheet.stage || ""}-${sheet.source || ""}-${sheet.brandId || ""}-${sheet.campaignId || ""}-${sheet.postId || ""}`}`}
          id={sheet.id}
          stage={sheet.stage}
          source={sheet.source}
          brandId={sheet.brandId}
          campaignId={sheet.campaignId}
          postId={sheet.postId}
        />
      );
    case "post":
      return (
        <PostHoja
          key={`post-${sheet.id || `new-${sheet.date || ""}-${sheet.brandId || ""}-${sheet.campaignId || ""}-${sheet.status || ""}`}`}
          id={sheet.id}
          date={sheet.date}
          brandId={sheet.brandId}
          campaignId={sheet.campaignId}
          status={sheet.status}
        />
      );
    case "campaign":
      return <CampaignHoja key={`cmp-${sheet.id || `new-${sheet.brandId || ""}`}`} id={sheet.id} brandId={sheet.brandId} />;
    case "brand":
      return <BrandHoja key={`brd-${sheet.id || "new"}`} id={sheet.id} />;
    default:
      return null;
  }
}
