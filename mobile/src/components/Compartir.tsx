// Compartir una publicación o los resultados del mes como una imagen cuidada.
//
// La tarjeta se dibuja con los componentes de la app y se captura a 1080 px de ancho:
// lo que se ve en la vista previa es lo que llega. Una pieza con varias imágenes también
// se puede mandar como carrusel: la tarjeta y detrás cada imagen a su tamaño.

import type { ComponentRef, JSX, ReactNode } from "react";
import { useMemo, useRef, useState } from "react";
import { Image, Text, View } from "react-native";
import Svg, { Defs, RadialGradient, Rect, Stop } from "react-native-svg";
import { captureRef } from "react-native-view-shot";

import { HojaPresence } from "@/components/HojaPresence";
import { useToast } from "@/components/PortalToast";
import { Hoja, PillButton, Segment, SwitchRow, hexWithAlpha } from "@/components/PortalUI";
import { downloadImages, piezaText, shareImages } from "@/lib/compartir";
import type { MesCompartido, PiezaCompartida } from "@/lib/compartir";
import { formatCompact, formatMoney, formatMonthFull, formatMonthShort } from "@/lib/format";
import { hapticSuccess } from "@/lib/portal-store";

const BRAND = require("../../assets/images/icon.png");

interface Tones {
  bg: string;
  panel: string;
  text: string;
  sub: string;
  line: string;
}
const DARK: Tones = { bg: "#0b0d10", panel: "#171a1f", text: "#f7fafc", sub: "#9aa5b0", line: "rgba(255,255,255,0.09)" };
const LIGHT: Tones = { bg: "#f4f6f8", panel: "#ffffff", text: "#12161b", sub: "#66707a", line: "rgba(18,22,27,0.08)" };

const safeHex = (c: string): string => (/^#[0-9a-f]{6}$/i.test(c) ? c : "#00b8d4");

/** El marco de las dos tarjetas: fondo con un toque del color de la marca, cabecera y pie. */
function Marco({ brand, color, logoUrl, eyebrow, tones, children }: { brand: string; color: string; logoUrl?: string | null; eyebrow: string; tones: Tones; children: ReactNode }): JSX.Element {
  const c = safeHex(color);
  return (
    <View style={{ backgroundColor: tones.bg, overflow: "hidden" }}>
      <Svg style={{ position: "absolute", top: 0, left: 0, right: 0 }} width="100%" height={312}>
        <Defs>
          {/* Redondo y más corto que el hueco: se apaga antes del borde y no se ve dónde termina. */}
          <RadialGradient id="toque" gradientUnits="userSpaceOnUse" cx={0} cy={0} rx={380} ry={310}>
            <Stop offset="0" stopColor={c} stopOpacity={0.42} />
            <Stop offset="1" stopColor={c} stopOpacity={0} />
          </RadialGradient>
        </Defs>
        <Rect width="100%" height={312} fill="url(#toque)" />
      </Svg>
      <View style={{ padding: 18, gap: 16 }}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
          <View style={{ width: 38, height: 38, borderRadius: 12, backgroundColor: c, alignItems: "center", justifyContent: "center", overflow: "hidden" }}>
            {logoUrl ? <Image source={{ uri: logoUrl }} style={{ width: 38, height: 38 }} resizeMode="cover" /> : <Text style={{ color: "#fff", fontSize: 17, fontWeight: "700" }}>{brand.trim().slice(0, 1).toUpperCase()}</Text>}
          </View>
          <View style={{ flex: 1 }}>
            <Text numberOfLines={1} style={{ color: tones.text, fontSize: 15.5, fontWeight: "700" }}>{brand}</Text>
            <Text numberOfLines={1} style={{ color: tones.sub, fontSize: 12 }}>{eyebrow}</Text>
          </View>
        </View>
        {children}
        <View style={{ flexDirection: "row", alignItems: "center", gap: 7, borderTopWidth: 1, borderTopColor: tones.line, paddingTop: 13 }}>
          <Image source={BRAND} style={{ width: 20, height: 20, borderRadius: 6 }} />
          <Text style={{ color: tones.sub, fontSize: 11.5, fontWeight: "600" }}>Schwarck Studio</Text>
          <View style={{ flex: 1 }} />
          <Text style={{ color: tones.sub, fontSize: 11.5 }}>schwarckdev.com</Text>
        </View>
      </View>
    </View>
  );
}

const Ficha = ({ label, color, tones }: { label: string; color?: string; tones: Tones }): JSX.Element => (
  <View style={{ flexDirection: "row", alignItems: "center", gap: 6, borderRadius: 99, paddingHorizontal: 10, paddingVertical: 5, backgroundColor: color ? hexWithAlpha(safeHex(color), 0.18) : tones.panel }}>
    {color ? <View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: safeHex(color) }} /> : null}
    <Text style={{ color: tones.text, fontSize: 11.5, fontWeight: "600" }}>{label}</Text>
  </View>
);

/** Entre el vertical de Instagram (4:5) y el horizontal: una historia o una panorámica se recortan. */
const limitRatio = (w?: number, h?: number): number => (w && h ? Math.min(1.91, Math.max(0.8, w / h)) : 0.8);

/** La portada sola o, si hay varias, la primera grande y las demás debajo, con su proporción de verdad. */
function Imagenes({ images, videos, tones, onReady }: { images: string[]; videos: number; tones: Tones; onReady: () => void }): JSX.Element | null {
  const [ratio, setRatio] = useState(limitRatio());
  if (!images.length) return null;
  const rest = images.slice(1, 5);
  const more = images.length - 1 - rest.length;
  const pic = (uri: string, style: object, extra?: ReactNode, first = false): JSX.Element => (
    <View key={uri} style={[{ borderRadius: 18, overflow: "hidden", backgroundColor: tones.panel }, style]}>
      <Image source={{ uri }} style={{ width: "100%", height: "100%" }} resizeMode="cover" onError={onReady} onLoad={(e) => {
        const size = e.nativeEvent.source;
        if (first) setRatio(limitRatio(size?.width, size?.height));
        onReady();
      }} />
      {extra}
    </View>
  );
  return (
    <View style={{ gap: 8 }}>
      {pic(images[0], { aspectRatio: ratio, width: "100%" }, videos ? (
        <View style={{ position: "absolute", right: 10, top: 10, borderRadius: 99, backgroundColor: "rgba(0,0,0,0.65)", paddingHorizontal: 10, paddingVertical: 4 }}>
          <Text style={{ color: "#fff", fontSize: 11, fontWeight: "600" }}>{videos === 1 ? "Con vídeo" : `${videos} vídeos`}</Text>
        </View>
      ) : null, true)}
      {rest.length ? (
        <View style={{ flexDirection: "row", gap: 8 }}>
          {rest.map((uri, i) => pic(uri, { flex: 1, aspectRatio: ratio, borderRadius: 14, maxWidth: rest.length < 3 ? "49%" : undefined }, i === rest.length - 1 && more > 0 ? (
            <View style={{ position: "absolute", top: 0, right: 0, bottom: 0, left: 0, alignItems: "center", justifyContent: "center", backgroundColor: "rgba(0,0,0,0.55)" }}>
              <Text style={{ color: "#fff", fontSize: 17, fontWeight: "700" }}>+{more}</Text>
            </View>
          ) : null))}
        </View>
      ) : null}
    </View>
  );
}

function TarjetaPieza({ p, full, tones, onReady }: { p: PiezaCompartida; full: boolean; tones: Tones; onReady: () => void }): JSX.Element {
  return (
    <Marco brand={p.brand} color={p.color} logoUrl={p.logoUrl} eyebrow={[p.format, p.channels.join(" y ")].filter(Boolean).join(" · ")} tones={tones}>
      <Imagenes images={p.images} videos={p.videos} tones={tones} onReady={onReady} />
      <View style={{ gap: 10 }}>
        <Text style={{ color: tones.text, fontSize: 21, lineHeight: 26, fontWeight: "700", letterSpacing: -0.4 }}>{p.title}</Text>
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
          {p.when ? <Ficha label={p.when} tones={tones} /> : null}
          <Ficha label={p.status.label} color={p.status.color} tones={tones} />
          {p.campaign ? <Ficha label={p.campaign} tones={tones} /> : null}
        </View>
      </View>
      {p.brief && full ? (
        <View style={{ borderRadius: 16, backgroundColor: tones.panel, padding: 14, gap: 4 }}>
          <Text style={{ color: tones.sub, fontSize: 11, fontWeight: "600" }}>Objetivo</Text>
          <Text style={{ color: tones.text, fontSize: 13.5, lineHeight: 19 }}>{p.brief}</Text>
        </View>
      ) : null}
      {p.caption ? (
        <View style={{ borderRadius: 16, backgroundColor: tones.panel, padding: 14, gap: 8 }}>
          <Text numberOfLines={full ? undefined : 4} style={{ color: tones.text, fontSize: 13.5, lineHeight: 19.5 }}>{p.caption}</Text>
          {p.hashtags && full ? <Text style={{ color: safeHex(p.color), fontSize: 12.5, lineHeight: 18 }}>{p.hashtags}</Text> : null}
        </View>
      ) : null}
    </Marco>
  );
}

function TarjetaMes({ m, brand, color, logoUrl, tones }: { m: MesCompartido; brand: string; color: string; logoUrl?: string | null; tones: Tones }): JSX.Element {
  const c = safeHex(color);
  const change = (a?: number | null, b?: number | null): number | null => (b && b > 0 ? ((a || 0) - b) / b : null);
  const cells = [
    { label: "Alcance", value: formatCompact(m.now.reach), delta: change(m.now.reach, m.prev?.reach) },
    { label: "Interacciones", value: formatCompact(m.now.engagement), delta: change(m.now.engagement, m.prev?.engagement) },
    { label: "Seguidores", value: formatCompact(m.now.followers), delta: change(m.now.followers, m.prev?.followers) },
    m.now.sales
      ? { label: "Ventas", value: formatMoney(m.now.sales), delta: change(m.now.sales, m.prev?.sales) }
      : { label: "Leads", value: String(m.now.leads ?? 0), delta: change(m.now.leads, m.prev?.leads) },
  ];
  const top = Math.max(1, ...m.months.map((x) => x.reach || 0));
  const total = m.channels.reduce((s, x) => s + x.value, 0) || 1;
  return (
    <Marco brand={brand} color={color} logoUrl={logoUrl} eyebrow="Resultados en redes" tones={tones}>
      <Text style={{ color: tones.text, fontSize: 27, lineHeight: 32, fontWeight: "700", letterSpacing: -0.6 }}>{formatMonthFull(m.now.month)}</Text>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
        {cells.map((x) => (
          <View key={x.label} style={{ width: "48.6%", borderRadius: 18, backgroundColor: tones.panel, padding: 14, gap: 3 }}>
            <Text style={{ color: tones.sub, fontSize: 12 }}>{x.label}</Text>
            <Text numberOfLines={1} adjustsFontSizeToFit style={{ color: tones.text, fontSize: 25, fontWeight: "700", letterSpacing: -0.6 }}>{x.value}</Text>
            <Text style={{ color: x.delta == null ? tones.sub : x.delta >= 0 ? "#34c759" : "#ff6b61", fontSize: 12, fontWeight: "600" }}>
              {x.delta == null ? "Primer mes con datos" : `${x.delta >= 0 ? "+" : "−"}${Math.abs(Math.round(x.delta * 100))} % que el mes anterior`}
            </Text>
          </View>
        ))}
      </View>
      {m.months.length > 1 ? (
        <View style={{ borderRadius: 18, backgroundColor: tones.panel, padding: 14, gap: 12 }}>
          <Text style={{ color: tones.sub, fontSize: 12 }}>Alcance de los últimos meses</Text>
          <View style={{ flexDirection: "row", alignItems: "flex-end", gap: 9, height: 108 }}>
            {m.months.map((x) => {
              const on = x.month === m.now.month;
              return (
                <View key={x.month} style={{ flex: 1, alignItems: "center", gap: 5 }}>
                  <Text style={{ color: on ? tones.text : tones.sub, fontSize: 10.5, fontWeight: on ? "700" : "400" }}>{formatCompact(x.reach)}</Text>
                  <View style={{ width: "100%", height: Math.max(4, ((x.reach || 0) / top) * 66), borderRadius: 7, backgroundColor: on ? c : hexWithAlpha(c, 0.32) }} />
                  <Text style={{ color: on ? tones.text : tones.sub, fontSize: 10.5 }}>{formatMonthShort(x.month)}</Text>
                </View>
              );
            })}
          </View>
        </View>
      ) : null}
      {m.channels.length > 1 ? (
        <View style={{ gap: 9 }}>
          <View style={{ flexDirection: "row", height: 9, gap: 3 }}>
            {m.channels.map((x) => <View key={x.label} style={{ flex: x.value / total, borderRadius: 5, backgroundColor: x.color }} />)}
          </View>
          <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 14, rowGap: 5 }}>
            {m.channels.map((x) => (
              <View key={x.label} style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
                <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: x.color }} />
                <Text style={{ color: tones.sub, fontSize: 12 }}>{x.label} <Text style={{ color: tones.text, fontWeight: "600" }}>{Math.round((x.value / total) * 100)} %</Text></Text>
              </View>
            ))}
          </View>
        </View>
      ) : null}
    </Marco>
  );
}

type Que = { kind: "pieza"; pieza: PiezaCompartida } | { kind: "mes"; mes: MesCompartido; brand: string; color: string; logoUrl?: string | null };

function Ventana({ que, onClose }: { que: Que; onClose: () => void }): JSX.Element {
  const { toast } = useToast();
  const card = useRef<ComponentRef<typeof View>>(null);
  const [tone, setTone] = useState("dark");
  const [full, setFull] = useState(true);
  const [mode, setMode] = useState("tarjeta");
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(0);
  const pieza = que.kind === "pieza" ? que.pieza : null;
  const many = (pieza?.images.length ?? 0) > 1;
  const needed = pieza ? Math.min(5, pieza.images.length) : 0;
  const ready = loaded >= needed;
  const tones = tone === "dark" ? DARK : LIGHT;
  const onReady = useMemo(() => () => setLoaded((n) => n + 1), []);

  const share = async (): Promise<void> => {
    setBusy(true);
    try {
      const shot = mode !== "imagenes" ? await captureRef(card, { format: "png", quality: 1, width: 1080, result: "tmpfile" }) : null;
      const pics = pieza && mode !== "tarjeta" ? await downloadImages(pieza.images, pieza.title) : [];
      const files = [...(shot ? [shot.startsWith("file:") ? shot : `file://${shot}`] : []), ...pics];
      if (!files.length) throw new Error("No se pudieron preparar las imágenes. Revisa tu conexión.");
      const text = pieza ? piezaText(pieza, full) : que.kind === "mes" ? `*${que.brand}* · Resultados de ${formatMonthFull(que.mes.now.month)}` : "";
      await shareImages(files, text, pieza?.title ?? "Resultados del mes");
      void hapticSuccess();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo compartir", variant: "danger" });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow="Compartir"
      title={pieza ? pieza.title : "Resultados del mes"}
      subtitle="Así llega por WhatsApp, correo o donde elijas"
      footer={<PillButton label={ready ? "Compartir" : "Cargando imágenes…"} icon="arrow-shape-turn-up-right" isLoading={busy} disabled={!ready} onPress={() => void share()} />}
    >
      <View className="gap-3">
        {pieza && pieza.images.length ? (
          <Segment
            value={mode}
            onChange={setMode}
            items={[
              { id: "tarjeta", label: "Tarjeta" },
              { id: "todo", label: many ? "Con el carrusel" : "Con la imagen" },
              { id: "imagenes", label: many ? `Solo las ${pieza.images.length}` : "Solo la imagen" },
            ]}
          />
        ) : null}
        {mode !== "imagenes" ? (
          <>
            <Segment value={tone} onChange={setTone} items={[{ id: "dark", label: "Oscura" }, { id: "light", label: "Clara" }]} />
            {pieza && (pieza.caption || pieza.brief) ? <SwitchRow label="Con todo el texto" description="El copy completo, los hashtags y el objetivo" value={full} onChange={setFull} /> : null}
          </>
        ) : null}
        <View className="overflow-hidden rounded-3xl border border-border" style={mode === "imagenes" ? { opacity: 0.35 } : undefined}>
          <View ref={card} collapsable={false}>
            {que.kind === "pieza" ? <TarjetaPieza p={que.pieza} full={full} tones={tones} onReady={onReady} /> : <TarjetaMes m={que.mes} brand={que.brand} color={que.color} logoUrl={que.logoUrl} tones={tones} />}
          </View>
        </View>
      </View>
    </Hoja>
  );
}

/** La ventana de compartir, abierta mientras `que` tenga algo. */
export function CompartirHoja({ que, onClose }: { que: Que | null; onClose: () => void }): JSX.Element {
  return <HojaPresence presenceKey={que ? "compartir" : null}>{que ? <Ventana que={que} onClose={onClose} /> : null}</HojaPresence>;
}
