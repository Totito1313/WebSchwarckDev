// Negocio › Cobros, como `dinero_view.rs` del escritorio (y `Cobros.jsx` de la web): lo cobrado y
// lo facturado de los últimos 12 meses, lo que falta por cobrar según el atraso, y las pestañas
// «Por cobrar» (cada factura abre su hoja, donde se registra el pago) e «Historial» (cada pago con
// lo que vale en la moneda principal).

import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import { EmptyCard, KpiGrid, MiniBarChart, Segment, Tone, Widget, hexWithAlpha } from "@/components/PortalUI";
import { dueInfo, formatMonthShort, formatShortDate, todayIso } from "@/lib/format";
import { aging, billedAndCollected, collectedBetween, paymentHistory, receivable } from "@/lib/negocio-ajustes";
import { docCustomerName, docTotals, inBase, ngMoney, ngMoneyShort } from "@/lib/negocio-calc";
import type { NgData } from "@/lib/negocio-types";

import { NgAmount, NgList, NgRow, useNgUi } from "./NegocioKit";

const AGING_COLOR: Record<string, string> = { ok: "#34c759", "30": "#ff9f0a", "60": "#ff6b00", old: "#ff3b30" };
const COLLECTED = "#34c759";
const BILLED = "#0097b2";

export function CobrosSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const base = data.settings.currency || "USD";
  const today = todayIso();
  const [tab, setTab] = useState<"open" | "history">("open");

  const rec = useMemo(() => receivable(data.docs, base), [data.docs, base]);
  const months = useMemo(() => billedAndCollected(data.docs, base, 12, today), [data.docs, base, today]);
  const buckets = useMemo(() => aging(rec.open, base, today), [rec.open, base, today]);
  const history = useMemo(() => paymentHistory(data.docs, base), [data.docs, base]);
  const month = collectedBetween(data.docs, base, `${today.slice(0, 7)}-01`, `${today.slice(0, 7)}-31`);
  const year = collectedBetween(data.docs, base, `${today.slice(0, 4)}-01-01`, `${today.slice(0, 4)}-12-31`);
  const late = buckets.slice(1).reduce((s, b) => s + b.value, 0);
  const maxBucket = Math.max(1, ...buckets.map((b) => b.value));

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <KpiGrid
        items={[
          {
            label: "Por cobrar",
            value: ngMoneyShort(rec.sum, base),
            sub: rec.open.length
              ? `${rec.open.length === 1 ? "1 factura" : `${rec.open.length} facturas`}${rec.skipped ? ` · ${rec.skipped} sin tasa` : ""}`
              : "Todo cobrado",
            tone: late > 0 ? "warning" : "default",
          },
          { label: "Cobrado este mes", value: ngMoneyShort(month, base), sub: `${ngMoneyShort(year, base)} este año`, tone: "success" },
        ]}
      />

      <Widget title="Cobrado y facturado" description="Los últimos 12 meses, en tu moneda principal">
        <MiniBarChart
          data={months.map((m) => ({ label: formatMonthShort(m.key), value: m.collected, secondary: m.billed }))}
          color={COLLECTED}
          secondaryColor={BILLED}
          primaryLabel="Cobrado"
          secondaryLabel="Facturado"
        />
      </Widget>

      {rec.open.length ? (
        <Widget title="Por cobrar según el atraso" description={late > 0 ? `${ngMoney(late, base)} van tarde` : "Todo al día"}>
          <View className="gap-2.5">
            {buckets.map((b) => (
              <View key={b.key} className="gap-1">
                <View className="flex-row items-center justify-between">
                  <Text className="text-[12.5px] font-semibold text-foreground">{b.label}</Text>
                  <Text className="text-[12px] text-muted">
                    {b.n ? `${ngMoney(b.value, base)} · ${b.n === 1 ? "1 factura" : `${b.n} facturas`}` : "Nada"}
                  </Text>
                </View>
                <View className="h-2 overflow-hidden rounded-full" style={{ backgroundColor: hexWithAlpha(AGING_COLOR[b.key], 0.14) }}>
                  <View
                    className="h-2 rounded-full"
                    style={{ width: `${Math.round((b.value / maxBucket) * 100)}%`, backgroundColor: AGING_COLOR[b.key] }}
                  />
                </View>
              </View>
            ))}
          </View>
        </Widget>
      ) : null}

      <Segment
        items={[
          { id: "open", label: `Por cobrar · ${rec.open.length}` },
          { id: "history", label: `Historial · ${history.length}` },
        ]}
        value={tab}
        onChange={(v) => setTab(v as "open" | "history")}
      />

      {tab === "open" ? (
        rec.open.length ? (
          <NgList>
            {rec.open.map((d) => {
              const t = docTotals(d);
              const cur = d.currency || base;
              const due = dueInfo(d.dueDate);
              const conv = cur !== base ? inBase(d, t.due, base) : null;
              return (
                <NgRow
                  key={d.id}
                  icon="file-dollar"
                  color={due.tone === "late" ? "#ff3b30" : due.tone === "soon" ? "#ff9f0a" : BILLED}
                  title={`${d.number || "Factura"} · ${docCustomerName(d, data)}`}
                  description={[due.text, t.paid > 0 ? `abonado ${ngMoney(t.paid, cur)}` : ""].filter(Boolean).join(" · ")}
                  onPress={() => ui.open({ kind: "doc", id: d.id })}
                  right={
                    <View className="items-end gap-1">
                      <NgAmount value={t.due} currency={cur} />
                      {due.tone === "late" ? <Tone label="Atrasada" tone="danger" /> : null}
                    </View>
                  }
                  rightSub={cur !== base ? (conv != null ? `≈ ${ngMoney(conv, base)}` : "Sin tasa") : undefined}
                />
              );
            })}
          </NgList>
        ) : (
          <Widget>
            <EmptyCard icon="circle-check" title="Nada por cobrar" description="Cuando emitas una factura, aquí verás lo que falta y desde cuándo." />
          </Widget>
        )
      ) : history.length ? (
        <NgList>
          {history.slice(0, 200).map(({ doc, payment, inBase: v }) => {
            const cur = doc.currency || base;
            const rate = Number(payment.rate) > 0 && payment.rateBase ? `a ${payment.rate} ${payment.rateSource || ""}`.trim() : "";
            return (
              <NgRow
                key={`${doc.id}:${payment.id}`}
                icon="circle-dollar"
                color={COLLECTED}
                title={`${docCustomerName(doc, data)} · ${doc.number || "Factura"}`}
                description={[formatShortDate(payment.date), payment.method, rate, payment.note].filter(Boolean).join(" · ")}
                onPress={() => ui.open({ kind: "doc", id: doc.id })}
                right={<NgAmount value={Number(payment.amount) || 0} currency={cur} />}
                rightSub={cur !== base ? (v != null ? `≈ ${ngMoney(v, base)}` : "Sin tasa") : undefined}
              />
            );
          })}
        </NgList>
      ) : (
        <Widget>
          <EmptyCard icon="circle-dollar" title="Aún sin pagos" description="Los pagos que registres en tus facturas salen aquí, con su tasa del día." />
        </Widget>
      )}
    </Animated.View>
  );
}
