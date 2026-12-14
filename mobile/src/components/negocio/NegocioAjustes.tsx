// Negocio › Mi negocio, como `negocio_view.rs`, `formas_view.rs` y `biblioteca_view.rs` del
// escritorio: la ficha del negocio con lo que le falta al perfil, y sus apartados (Perfil, Identidad
// de marca, Facturación, Formas de cobro, Biblioteca, Espacios, Archivos, Conexiones y Copia de
// seguridad). Todo se guarda en los mismos campos de Supabase que usa el escritorio, así lo que se
// cambia aquí se ve allí y al revés.

import * as Clipboard from "expo-clipboard";
import * as DocumentPicker from "expo-document-picker";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Image, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import {
  ChipGroup,
  EmptyCard,
  FieldBox,
  FormSection,
  Hoja,
  NumberStepper,
  PillButton,
  PortalIcon,
  ProgressRing,
  ScalePressable,
  SearchBar,
  SwitchRow,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { useToast } from "@/components/PortalToast";
import {

  COLOR_ROLES,
  LIB_CATEGORIES,
  MAX_COLORS,
  PAY_METHODS,
  SOCIALS,
  billingExample,
  LOGO_SLOTS,
  brandColors,
  brandFileEntry,
  brandFileMeta,
  brandFiles,
  brandHues,
  brandLogo,
  brandText,
  eyebrowOf,
  inkOn,
  libDuplicate,
  libExcerpt,
  libFoot,
  libMove,
  libRemove,
  libSaveSection,
  libUses,
  library,
  nextNumber,
  payFields,
  payMethod,
  payName,
  profileOf,
  sNum,
  sText,
  siteText,
  spaceTree,
  toMarketing,
  withBrand,
  withBrandFile,
  withBrandLogo,
  withoutBrandFile,
  withoutLogo,
} from "@/lib/negocio-ajustes";
import type { BrandColor, BrandFile, LibItem } from "@/lib/negocio-ajustes";
import { NG_CURRENCY_CODES, ngUid } from "@/lib/negocio-calc";
import { formatShortDate } from "@/lib/format";
import { fileUrl, pickImageRaw, pickLogo } from "@/lib/negocio-media";
import { NEGOCIO_ORIGIN } from "@/lib/negocio-config";
import { genCrmId, signStorage, storageUri } from "@/lib/negocio-storage";
import { openSafeHttpUrl, safeWebsiteUrl } from "@/lib/safe-url";
import { useNegocio } from "@/lib/negocio-store";
import type { NgBrand, NgData, NgPayTemplate, NgSettings } from "@/lib/negocio-types";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";

import { NgList, NgRow, useNgUi } from "./NegocioKit";
import type { NgAjustesTab } from "./NegocioKit";
import { ColorField } from "./NegocioMarketing";
import { NgPanelImage } from "./NegocioRich";
import { ArchivosHoja, ConexionesHoja, CopiaHoja, EspaciosHoja } from "./NegocioSistema";

/** Las tipografías que entienden la web y el escritorio (`portal::FONTS`). */
const FONTS: [string, string][] = [
  ["inter", "Inter"],
  ["dm-sans", "DM Sans"],
  ["poppins", "Poppins"],
  ["montserrat", "Montserrat"],
  ["outfit", "Outfit"],
  ["space-grotesk", "Space Grotesk"],
  ["nunito", "Nunito"],
  ["playfair", "Playfair Display"],
  ["fraunces", "Fraunces"],
];

const DOC_KINDS: [string, string][] = [
  ["invoice", "Factura"],
  ["quote", "Cotización"],
  ["proposal", "Propuesta"],
  ["receipt", "Recibo"],
];

function MissingNegocio({ onClose }: { onClose: () => void }): JSX.Element {
  return (
    <Hoja open onClose={onClose} title="Negocio">
      <EmptyCard icon="cloud-slash" title="Sin datos del Negocio" description="Conecta tu Negocio para ver y cambiar sus ajustes." />
    </Hoja>
  );
}

/* ── La ficha ── */

function LogoMark({ s, size = 56 }: { s: NgSettings; size?: number }): JSX.Element {
  const logo = sText(s, "logo");
  const [hue] = brandHues(s);
  if (/^data:image\//.test(logo) || /^https:\/\//.test(logo)) {
    return (
      <View style={{ width: size, height: size }} className="items-center justify-center overflow-hidden rounded-2xl bg-white">
        <Image source={{ uri: logo }} style={{ width: size - 8, height: size - 8 }} resizeMode="contain" accessibilityLabel="Logo" />
      </View>
    );
  }
  const initial = (sText(s, "name").trim()[0] || "?").toUpperCase();
  return (
    <View style={{ width: size, height: size, backgroundColor: hue }} className="items-center justify-center rounded-2xl">
      <Text style={{ color: inkOn(hue), fontSize: size * 0.42 }} className="font-bold">
        {initial}
      </Text>
    </View>
  );
}

export function MiNegocioSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const s = data.settings;
  const [h1, h2] = brandHues(s);
  const profile = profileOf(s, data.paytemplates.length);
  const lib = library(s);
  const def = data.paytemplates.find((t) => t.isDefault);
  const spaces = spaceTree(data.spaces, false);
  const site = sText(s, "website");

  const goCheck = (key: string, tab: string) => ui.open({ kind: "ajustes", tab: (tab || "formas") as NgAjustesTab });

  const rows: { tab: NgAjustesTab; icon: IoniconName; color: string; title: string; description: string }[] = [
    { tab: "perfil", icon: "person", color: "#0097b2", title: "Perfil", description: "Nombre, contacto, logo y redes" },
    {
      tab: "marca",
      icon: "palette",
      color: "#8e5bd6",
      title: "Identidad de marca",
      description: brandColors(s).length ? `${brandColors(s).length} colores · ${FONTS.find((f) => f[0] === brandText(s, "headingFont"))?.[1] || "Inter"}` : "Colores, letra, tono y reglas",
    },
    {
      tab: "facturacion",
      icon: "file-dollar",
      color: "#1f9d46",
      title: "Facturación",
      description: `${sText(s, "currency") || "USD"} · ${sNum(s, "dueDays") || 0} días para pagar · ${sText(s, "taxLabel") || "IVA"} ${"taxRate" in s ? sNum(s, "taxRate") : 16} %`,
    },
    {
      tab: "formas",
      icon: "credit-card",
      color: "#6d1ed4",
      title: "Formas de cobro",
      description: data.paytemplates.length ? `${data.paytemplates.length} · por defecto ${def ? payName(def) : "ninguna"}` : "Cómo te pagan tus clientes",
    },
    {
      tab: "biblioteca",
      icon: "book",
      color: "#d9a406",
      title: "Biblioteca",
      description: `${lib.filter((x) => x.section).length} secciones · ${lib.filter((x) => !x.section).length} bloques`,
    },
    {
      tab: "espacios",
      icon: "folder",
      color: "#00a3a3",
      title: "Espacios",
      description: spaces.length ? spaces.map((x) => x.space.key || x.space.name).slice(0, 6).join(" · ") : "Tus frentes de trabajo",
    },
    { tab: "archivos", icon: "files", color: "#475569", title: "Archivos", description: "Recibos, logos, fotos y copias en Supabase" },
    { tab: "conexiones", icon: "globe", color: "#0071bc", title: "Conexiones", description: "Supabase, la web, el conector MCP y las llaves de la API" },
    { tab: "copia", icon: "arrow-down-to-line", color: "#f97316", title: "Copia de seguridad", description: "Todo tu Negocio en un archivo" },
  ];

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <ScalePressable onPress={() => ui.open({ kind: "ajustes", tab: "perfil" })} scaleTo={0.985} className="overflow-hidden rounded-[26px] border border-border bg-surface">
        <View style={{ backgroundColor: h1 }} className="h-20">
          <View style={{ backgroundColor: hexWithAlpha(h2, 0.55) }} className="absolute bottom-0 right-0 top-0 w-1/2" />
        </View>
        <View className="-mt-8 gap-1 px-4 pb-4">
          <LogoMark s={s} size={64} />
          <Text className="mt-1.5 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{eyebrowOf(s)}</Text>
          <Text className="text-[20px] font-bold tracking-tight text-foreground" numberOfLines={2}>
            {sText(s, "name") || "Tu negocio"}
          </Text>
          {sText(s, "tagline") ? <Text className="text-[13px] text-muted">{sText(s, "tagline")}</Text> : null}
          {site ? <Text className="text-[12px] font-semibold text-accent">{siteText(site)}</Text> : null}
        </View>
      </ScalePressable>

      <Widget>
        <View className="flex-row items-center gap-3.5">
          <ProgressRing percent={profile.pct} size={54} />
          <View className="min-w-0 flex-1">
            <Text className="text-[15px] font-bold text-foreground">{profile.title}</Text>
            <Text className="text-[12px] text-muted">{profile.missingText}</Text>
          </View>
        </View>
        {profile.missing.length ? (
          <View className="mt-3 flex-row flex-wrap gap-1.5">
            {profile.missing.slice(0, 4).map((c) => (
              <PillButton key={c.key} label={c.cta} size="sm" variant="secondary" onPress={() => goCheck(c.key, c.tab)} />
            ))}
          </View>
        ) : null}
      </Widget>

      <NgList>
        {rows.map((r) => (
          <NgRow key={r.tab} icon={r.icon} color={r.color} title={r.title} description={r.description} onPress={() => ui.open({ kind: "ajustes", tab: r.tab })} />
        ))}
      </NgList>
    </Animated.View>
  );
}

/** La hoja de cada apartado de Mi negocio. */
export function AjustesHoja({ tab }: { tab: NgAjustesTab }): JSX.Element {
  switch (tab) {
    case "perfil":
      return <PerfilHoja />;
    case "marca":
      return <MarcaHoja />;
    case "facturacion":
      return <FacturacionHoja />;
    case "formas":
      return <FormasHoja />;
    case "biblioteca":
      return <BibliotecaHoja />;
    case "espacios":
      return <EspaciosHoja />;
    case "archivos":
      return <ArchivosHoja />;
    case "conexiones":
      return <ConexionesHoja />;
    default:
      return <CopiaHoja />;
  }
}

/** Una hoja que edita una copia de los ajustes y los guarda de una vez. */
function useSettingsDraft(): {
  data: NgData | null;
  s: NgSettings;
  set: (next: NgSettings) => void;
  patch: (k: string, v: unknown) => void;
  save: (label: string) => void;
  dirty: boolean;
} {
  const { data, putSettings } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  // Lo que había al abrir la hoja: al guardar solo se escribe lo que cambió desde entonces.
  const [initial] = useState<NgSettings>(() => ({ ...(data?.settings || {}) }));
  const [s, setS] = useState<NgSettings>(() => ({ ...(data?.settings || {}) }));
  const [dirty, setDirty] = useState(false);
  return {
    data,
    s,
    dirty,
    set: (next) => {
      setS(next);
      setDirty(true);
    },
    patch: (k, v) => {
      setS((prev) => ({ ...prev, [k]: v }));
      setDirty(true);
    },
    save: (label) => {
      if (!data) return;
      // Se parte de lo último que hay (quizá llegó algo del escritorio con la hoja abierta) y solo
      // se escribe lo que se cambió aquí; dentro de la marca, clave a clave.
      const next: NgSettings = { ...data.settings };
      const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
      for (const [k, v] of Object.entries(s)) {
        if (same(v, initial[k])) continue;
        if (k === "brand" && v && typeof v === "object") {
          const was = (initial.brand && typeof initial.brand === "object" ? initial.brand : {}) as Record<string, unknown>;
          const now = (data.settings.brand && typeof data.settings.brand === "object" ? data.settings.brand : {}) as Record<string, unknown>;
          const merged: Record<string, unknown> = { ...now };
          for (const [bk, bv] of Object.entries(v as Record<string, unknown>)) if (!same(bv, was[bk])) merged[bk] = bv;
          next.brand = merged;
        } else {
          next[k] = v;
        }
      }
      putSettings(next);
      void hapticSuccess();
      toast.show({ label, variant: "success" });
      ui.close();
    },
  };
}

function SaveFooter({ onSave, disabled, label = "Guardar" }: { onSave: () => void; disabled?: boolean; label?: string }): JSX.Element {
  return (
    <View className="w-full flex-row items-center">
      <View className="flex-1" />
      <PillButton label={label} icon="check" size="sm" onPress={onSave} disabled={disabled} />
    </View>
  );
}

/* ── Perfil ── */

const PROFILE_FIELDS: [string, string, string, string][] = [
  ["name", "Nombre o razón social", "", ""],
  ["taxId", "RIF, cédula o NIF", "", ""],
  ["tagline", "Tu frase", "Diseño y desarrollo web para marcas que quieren crecer", "Una línea que diga qué haces. Sale en tu ficha y en tus propuestas."],
  ["industry", "A qué te dedicas", "Estudio de diseño y desarrollo", ""],
  ["founded", "Desde", "", "El año en que empezaste."],
  ["signature", "Firma", "", "El nombre que sale firmado al pie (y en el saludo del inicio)."],
  ["email", "Correo", "", ""],
  ["phone", "Teléfono", "", ""],
  ["website", "Web", "", ""],
];

function PerfilHoja(): JSX.Element {
  const ui = useNgUi();
  const { toast } = useToast();
  const d = useSettingsDraft();
  const [busy, setBusy] = useState(false);
  if (!d.data) return <MissingNegocio onClose={ui.close} />;
  const social = (d.s.social && typeof d.s.social === "object" ? d.s.social : {}) as Record<string, string>;
  const web = sText(d.s, "website").trim();
  const webProblem = web && !safeWebsiteUrl(web) ? "Escribe una web válida (por ejemplo schwarckdev.com)." : undefined;

  async function chooseLogo(): Promise<void> {
    setBusy(true);
    try {
      const url = await pickLogo();
      if (url) d.patch("logo", url);
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo leer la imagen.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Perfil"
      subtitle="Sale en tus documentos, tu ficha y tus propuestas"
      footer={<SaveFooter onSave={() => d.save("Perfil guardado.")} disabled={!d.dirty || Boolean(webProblem)} />}
    >
      <View className="flex-row items-center gap-3">
        <LogoMark s={d.s} size={64} />
        <View className="flex-1 gap-1.5">
          <Text className="text-[13px] font-semibold text-foreground">Logo</Text>
          <Text className="text-[11.5px] text-muted">Sale en tus documentos. Se guarda a 360 px.</Text>
        </View>
      </View>
      <View className="flex-row gap-2">
        <PillButton label={sText(d.s, "logo") ? "Cambiar logo" : "Subir logo"} icon="picture" size="sm" variant="secondary" isLoading={busy} onPress={() => void chooseLogo()} />
        {sText(d.s, "logo") ? <PillButton label="Quitar" icon="trash-bin" size="sm" variant="danger-soft" onPress={() => d.patch("logo", "")} /> : null}
      </View>

      <FormSection title="Datos" />
      {PROFILE_FIELDS.map(([k, label, ph, hint]) => (
        <FieldBox
          key={k}
          label={label}
          value={sText(d.s, k)}
          onChangeText={(v) => d.patch(k, v)}
          placeholder={ph}
          hint={hint || undefined}
          keyboardType={k === "email" ? "email-address" : k === "phone" ? "phone-pad" : k === "founded" ? "number-pad" : "default"}
          autoCapitalize={k === "email" || k === "website" ? "none" : "sentences"}
          maxLength={k === "tagline" ? 200 : 160}
          error={k === "website" ? webProblem : undefined}
        />
      ))}
      <FieldBox label="Dirección" value={sText(d.s, "address")} onChangeText={(v) => d.patch("address", v)} multiline maxLength={600} />

      <FormSection title="Redes" />
      <Text className="-mt-1 text-[11.5px] text-muted">Donde te siguen. Vacías, no salen en ningún sitio.</Text>
      {SOCIALS.map(([k, label, ph]) => (
        <FieldBox
          key={k}
          label={label}
          value={social[k] || ""}
          onChangeText={(v) => d.patch("social", { ...social, [k]: v })}
          placeholder={ph}
          autoCapitalize="none"
          maxLength={200}
        />
      ))}
    </Hoja>
  );
}

/* ── Identidad de marca ── */

function MarcaHoja(): JSX.Element {
  const ui = useNgUi();
  const d = useSettingsDraft();
  if (!d.data) return <MissingNegocio onClose={ui.close} />;
  const colors = brandColors(d.s);
  const setColors = (next: BrandColor[]) => d.set(withBrand(d.s, { colors: next.map((c) => ({ id: c.id, name: c.name, hex: c.hex })) }));
  const heading = brandText(d.s, "headingFont") || "inter";
  const body = brandText(d.s, "bodyFont") || "inter";

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Identidad de marca"
      subtitle="Tu paleta, tu letra y cómo hablas"
      footer={<SaveFooter onSave={() => d.save("Marca guardada.")} disabled={!d.dirty} />}
    >
      <FormSection title="Colores" />
      <Text className="-mt-1 text-[11.5px] text-muted">Tu paleta. Cualquiera puede ser el color de tus documentos.</Text>
      {colors.map((c, i) => (
        <View key={c.id} className="gap-2 rounded-2xl border border-border p-3">
          <View className="flex-row items-center gap-2">
            <View className="flex-1">
              <FieldBox
                label="Nombre"
                value={c.name}
                onChangeText={(v) => setColors(colors.map((x) => (x.id === c.id ? { ...x, name: v } : x)))}
                placeholder={COLOR_ROLES[i] || "Color"}
                maxLength={40}
              />
            </View>
            <PillButton icon="trash-bin" size="sm" variant="danger-soft" accessibilityLabel="Quitar color" onPress={() => setColors(colors.filter((x) => x.id !== c.id))} />
          </View>
          <ColorField label="Color" value={c.hex} onChange={(hex) => setColors(colors.map((x) => (x.id === c.id ? { ...x, hex } : x)))} />
        </View>
      ))}
      {colors.length < MAX_COLORS ? (
        <PillButton
          label="Añadir color"
          icon="plus"
          size="sm"
          variant="secondary"
          onPress={() => setColors([...colors, { id: ngUid(), name: COLOR_ROLES[colors.length] || "", hex: colors.length ? "#1d2126" : "#0097b2" }])}
        />
      ) : null}

      <FormSection title="Tipografía" />
      <ChipGroup label="Títulos" options={FONTS.map(([id, label]) => ({ id, label }))} value={heading} onChange={(v) => d.set(withBrand(d.s, { headingFont: String(v) }))} />
      <ChipGroup label="Texto" options={FONTS.map(([id, label]) => ({ id, label }))} value={body} onChange={(v) => d.set(withBrand(d.s, { bodyFont: String(v) }))} />

      <FormSection title="Voz" />
      <FieldBox
        label="Tono"
        value={brandText(d.s, "voice")}
        onChangeText={(v) => d.set(withBrand(d.s, { voice: v }))}
        multiline
        placeholder="Cercano y claro, sin tecnicismos. Tuteamos. Frases cortas."
        maxLength={2000}
      />
      <FieldBox
        label="Reglas de marca"
        value={brandText(d.s, "guidelines")}
        onChangeText={(v) => d.set(withBrand(d.s, { guidelines: v }))}
        multiline
        placeholder="El logo siempre con aire alrededor. Nunca sobre fotos recargadas."
        maxLength={4000}
      />
      <MarcaArchivos />
    </Hoja>
  );
}

/**
 * Logos, documentos de marca y «Llevar a Marketing», como en el escritorio. Se guardan al momento
 * (el archivo ya está en Supabase), sin esperar a «Guardar».
 */
function MarcaArchivos(): JSX.Element | null {
  const { data, putSettings, put, uploadFile } = useNegocio();
  const { toast } = useToast();
  const [busy, setBusy] = useState<string | null>(null);
  if (!data) return null;
  const s = data.settings;
  const files = brandFiles(s);
  const linkedId = brandText(s, "marketingId");
  const linked = linkedId ? data.brands.find((b) => b.id === linkedId) || null : null;
  const fail = (e: unknown, what: string) => toast.show({ label: e instanceof Error ? e.message : what, variant: "danger" });

  async function setLogo(slot: string): Promise<void> {
    if (!data) return;
    setBusy(slot);
    try {
      if (slot === "main") {
        const url = await pickLogo();
        if (url) putSettings({ ...data.settings, logo: url });
      } else {
        const img = await pickImageRaw();
        if (!img) return;
        const up = await uploadFile(img, { kind: "logo", ownerTable: "crm_settings", ownerId: "default" });
        const ref = { id: up.id, bucket: up.bucket || "", path: up.path || "", name: up.name, type: up.type, size: up.size };
        putSettings(withBrandLogo(data.settings, slot, brandFileEntry(ref, genCrmId("bf"), new Date().toISOString())));
      }
      void hapticSuccess();
    } catch (e) {
      fail(e, "No se pudo subir el logo.");
    } finally {
      setBusy(null);
    }
  }

  async function addDocument(): Promise<void> {
    if (!data) return;
    try {
      const res = await DocumentPicker.getDocumentAsync({ type: ["image/*", "application/pdf"], copyToCacheDirectory: true, multiple: false });
      if (res.canceled || !res.assets?.length) return;
      const a = res.assets[0];
      setBusy("doc");
      const type = a.mimeType || (/\.pdf$/i.test(a.name) ? "application/pdf" : "image/png");
      const up = await uploadFile({ uri: a.uri, type, name: a.name, size: a.size ?? undefined }, { kind: "brand_asset", ownerTable: "crm_settings", ownerId: "default" });
      const ref = { id: up.id, bucket: up.bucket || "", path: up.path || "", name: up.name, type: up.type, size: up.size };
      putSettings(withBrandFile(data.settings, brandFileEntry(ref, genCrmId("bf"), new Date().toISOString())));
      void hapticSuccess();
      toast.show({ label: "Documento añadido a tu marca.", variant: "success" });
    } catch (e) {
      fail(e, "No se pudo subir el documento.");
    } finally {
      setBusy(null);
    }
  }

  async function openFile(f: BrandFile): Promise<void> {
    const url = f.bucket && f.path ? await signStorage(f.bucket, f.path) : `${NEGOCIO_ORIGIN}${fileUrl(f.fileId)}`;
    if (!url || !(await openSafeHttpUrl(url))) toast.show({ label: "No se pudo abrir el archivo.", variant: "danger" });
  }

  function toMk(): void {
    if (!data) return;
    const item = toMarketing(data.settings, linked, ngUid(), data.brands.length);
    put("brands", item as unknown as NgBrand);
    if (!linked) putSettings(withBrand(data.settings, { marketingId: item.id }));
    void hapticSuccess();
    toast.show({ label: linked ? "Tu marca está al día en Marketing." : "Tu marca ya está en Marketing.", variant: "success" });
  }

  return (
    <>
      <FormSection title="Logos" />
      <Text className="-mt-1 text-[11.5px] text-muted">Todas las versiones de tu logo, a mano para descargarlas. Se guardan al momento.</Text>
      {LOGO_SLOTS.map(([slot, label, note]) => {
        const f = slot === "main" ? null : brandLogo(s, slot);
        const has = slot === "main" ? Boolean(sText(s, "logo")) : Boolean(f);
        return (
          <View key={slot} className="flex-row items-center gap-3 rounded-2xl border border-border p-3">
            {slot === "main" ? (
              <LogoMark s={s} size={48} />
            ) : f && f.bucket && f.path ? (
              <View className="h-12 w-12 overflow-hidden rounded-xl bg-surface-secondary">
                <NgPanelImage url={storageUri({ bucket: f.bucket, path: f.path })} aspectRatio={1} label={label} />
              </View>
            ) : (
              <View className="h-12 w-12 items-center justify-center rounded-xl bg-surface-secondary">
                <PortalIcon name="picture" size={18} color="#8e8e93" />
              </View>
            )}
            <View className="min-w-0 flex-1">
              <Text className="text-[13px] font-semibold text-foreground">{label}</Text>
              <Text className="text-[11px] text-muted">{note}</Text>
            </View>
            <PillButton label={has ? "Cambiar" : "Subir"} size="sm" variant="secondary" isLoading={busy === slot} onPress={() => void setLogo(slot)} />
            {has ? (
              <PillButton icon="trash-bin" size="sm" variant="ghost" accessibilityLabel={`Quitar el logo ${label}`} onPress={() => putSettings(withoutLogo(data.settings, slot))} />
            ) : null}
          </View>
        );
      })}

      <FormSection title="Documentos de marca" />
      {files.length ? (
        <NgList>
          {files.map((f) => (
            <NgRow
              key={f.id}
              icon={f.type === "application/pdf" ? "file-text" : "picture"}
              color="#8e5bd6"
              title={f.name || "Archivo"}
              description={brandFileMeta(f, formatShortDate)}
              onPress={() => void openFile(f)}
              right={
                <PillButton
                  icon="trash-bin"
                  size="sm"
                  variant="ghost"
                  accessibilityLabel={`Quitar ${f.name}`}
                  onPress={() =>
                    confirmAction({
                      title: `¿Quitar «${f.name}»?`,
                      message: "Se quita de tus documentos de marca. No se puede deshacer.",
                      confirmLabel: "Quitar",
                      destructive: true,
                      onConfirm: () => putSettings(withoutBrandFile(data.settings, f.id)),
                    })
                  }
                />
              }
            />
          ))}
        </NgList>
      ) : (
        <Text className="text-[12px] text-muted">Tu manual de marca, tipografías en PDF o fotos: lo que quieras tener a mano.</Text>
      )}
      <PillButton label="Subir documento" icon="arrow-up-from-line" size="sm" variant="secondary" isLoading={busy === "doc"} onPress={() => void addDocument()} />

      <FormSection title="Marketing" />
      <Text className="-mt-1 text-[11.5px] text-muted">
        {linked ? "Tu identidad ya es una marca en Marketing. Actualízala si cambiaste colores, letra o tono." : "Tu identidad como una marca más en Marketing, para planear tus propias publicaciones."}
      </Text>
      <PillButton label={linked ? "Actualizar en Marketing" : "Llevar a Marketing"} icon="megaphone" size="sm" variant="secondary" onPress={toMk} />
    </>
  );
}

/* ── Facturación ── */

function FacturacionHoja(): JSX.Element {
  const ui = useNgUi();
  const d = useSettingsDraft();
  const docs = d.data?.docs;
  const numbers = useMemo(() => DOC_KINDS.map(([k, label]) => [label, nextNumber(k, docs || [])] as const), [docs]);
  if (!d.data) return <MissingNegocio onClose={ui.close} />;
  const currency = sText(d.s, "currency") || "USD";
  const taxRate = "taxRate" in d.s ? sNum(d.s, "taxRate") : 16;
  const example = billingExample(d.s);

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Facturación"
      subtitle="Lo que llevan tus facturas y cotizaciones nuevas"
      footer={<SaveFooter onSave={() => d.save("Facturación guardada.")} disabled={!d.dirty} />}
    >
      <ChipGroup label="Moneda principal" options={NG_CURRENCY_CODES.map((k) => ({ id: k, label: k }))} value={currency} onChange={(v) => d.patch("currency", String(v))} />
      <NumberStepper label="Días para pagar" value={sNum(d.s, "dueDays")} onChange={(n) => d.patch("dueDays", n)} min={0} max={365} formatValue={(n) => `${n} ${n === 1 ? "día" : "días"}`} />
      <NumberStepper label="Validez de una cotización" value={sNum(d.s, "quoteDays")} onChange={(n) => d.patch("quoteDays", n)} min={0} max={365} formatValue={(n) => `${n} ${n === 1 ? "día" : "días"}`} />
      <NumberStepper label="Tarifa por hora" value={sNum(d.s, "hourlyRate")} onChange={(n) => d.patch("hourlyRate", n)} min={0} max={1_000_000} step={5} formatValue={(n) => `${n} ${currency}`} />

      <FormSection title="Impuesto" />
      <FieldBox label="Nombre" value={sText(d.s, "taxLabel")} onChangeText={(v) => d.patch("taxLabel", v)} placeholder="IVA" maxLength={20} />
      <NumberStepper label="Porcentaje" value={taxRate} onChange={(n) => d.patch("taxRate", n)} min={0} max={100} formatValue={(n) => `${n} %`} />
      <SwitchRow
        label="Añadirlo a cada documento nuevo"
        description="Si no, se añade a mano en cada factura."
        value={d.s.autoTax === true}
        onChange={(v) => d.patch("autoTax", v)}
      />

      <FormSection title="Textos" />
      <FieldBox label="Nota al pie" value={sText(d.s, "notes")} onChangeText={(v) => d.patch("notes", v)} multiline maxLength={2000} />
      <FieldBox
        label="Términos y condiciones"
        value={sText(d.s, "terms")}
        onChangeText={(v) => d.patch("terms", v)}
        multiline
        hint="Se añaden a cada documento nuevo. Vacío: no se añaden."
        maxLength={6000}
      />

      <FormSection title="Numeración" />
      <View className="gap-1.5 rounded-2xl border border-border p-3">
        {numbers.map(([label, n]) => (
          <View key={label} className="flex-row items-center justify-between">
            <Text className="text-[12.5px] text-muted">{label}</Text>
            <Text className="text-[12.5px] font-bold text-foreground">{n}</Text>
          </View>
        ))}
        <Text className="mt-1 text-[11px] text-muted">El próximo número de cada tipo este año. Lo pone el servidor al emitir.</Text>
      </View>

      <FormSection title="Así sale" />
      <View className="gap-1.5 rounded-2xl border border-border p-3">
        {example.lines.map(([l, v]) => (
          <View key={l} className="flex-row items-center justify-between">
            <Text className="text-[12.5px] text-muted">{l}</Text>
            <Text className="text-[12.5px] font-semibold text-foreground">{v}</Text>
          </View>
        ))}
        <View className="flex-row items-center justify-between">
          <Text className="text-[13px] font-bold text-foreground">Total</Text>
          <Text className="text-[13px] font-bold text-foreground">{example.total}</Text>
        </View>
      </View>
    </Hoja>
  );
}

/* ── Formas de cobro ── */

function MethodBadge({ method, size = 40 }: { method?: string; size?: number }): JSX.Element {
  const m = payMethod(method);
  const icon: IoniconName =
    m.id === "pagomovil" ? "smartphone" : m.id === "zelle" ? "envelope" : m.id === "wise" ? "globe" : m.id === "paypal" ? "credit-card" : m.id === "binance" || m.id === "usdt" ? "circle-dollar" : "wallet";
  return (
    <View style={{ width: size, height: size, backgroundColor: m.color }} className="items-center justify-center rounded-[13px]">
      <PortalIcon name={icon} size={size * 0.45} color={m.ink} />
    </View>
  );
}

function FormasHoja(): JSX.Element {
  const ui = useNgUi();
  const { data, put } = useNegocio();
  const { toast } = useToast();
  if (!data) return <MissingNegocio onClose={ui.close} />;
  const list = [...data.paytemplates].sort((a, b) => Number(Boolean(b.isDefault)) - Number(Boolean(a.isDefault)));

  function makeDefault(t: NgPayTemplate): void {
    if (!data) return;
    for (const o of data.paytemplates) if (o.isDefault && o.id !== t.id) put("paytemplates", { ...o, isDefault: false });
    put("paytemplates", { ...t, isDefault: true });
    void hapticSuccess();
    toast.show({ label: `${payName(t)} sale ahora en tus facturas nuevas.`, variant: "success" });
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Formas de cobro"
      subtitle="Los datos que verá tu cliente para pagarte"
      footer={
        <View className="w-full flex-row">
          <View className="flex-1" />
          <PillButton label="Nueva forma" icon="plus" size="sm" onPress={() => ui.open({ kind: "pay" })} />
        </View>
      }
    >
      {list.length ? (
        list.map((t) => {
          const fields = payFields(t);
          return (
            <View key={t.id} className="gap-2.5 rounded-[22px] border border-border bg-surface p-3.5">
              <View className="flex-row items-center gap-3">
                <MethodBadge method={t.method} />
                <View className="min-w-0 flex-1">
                  <Text className="text-[14px] font-bold text-foreground" numberOfLines={1}>
                    {payName(t)}
                  </Text>
                  <Text className="text-[11.5px] text-muted">{payMethod(t.method).label}</Text>
                </View>
                {t.isDefault ? <Tone label="Por defecto" tone="accent" /> : null}
              </View>
              {fields.map((f) => (
                <ScalePressable
                  key={`${f.label}:${f.value}`}
                  onPress={() => {
                    void Clipboard.setStringAsync(f.value);
                    void hapticTap();
                    toast.show({ label: `${f.label || "Dato"} copiado.`, variant: "success" });
                  }}
                  scaleTo={0.98}
                  className="flex-row items-center justify-between gap-2 rounded-xl bg-surface-secondary px-3 py-2"
                >
                  <Text className="text-[11.5px] text-muted">{f.label}</Text>
                  <Text className="flex-1 text-right text-[12.5px] font-semibold text-foreground" numberOfLines={2}>
                    {f.value}
                  </Text>
                  <PortalIcon name="copy" size={13} color="#8e8e93" />
                </ScalePressable>
              ))}
              {t.link ? <Text className="text-[11.5px] text-accent" numberOfLines={1}>{t.link}</Text> : null}
              <View className="flex-row flex-wrap gap-1.5">
                <PillButton label="Editar" icon="pencil" size="sm" variant="secondary" onPress={() => ui.open({ kind: "pay", id: t.id })} />
                {!t.isDefault ? <PillButton label="Usar por defecto" icon="star" size="sm" variant="secondary" onPress={() => makeDefault(t)} /> : null}
                {fields.length ? (
                  <PillButton
                    label="Copiar los datos"
                    icon="copy"
                    size="sm"
                    variant="ghost"
                    onPress={() => {
                      void Clipboard.setStringAsync(fields.map((f) => `${f.label}: ${f.value}`).join("\n"));
                      toast.show({ label: "Datos copiados.", variant: "success" });
                    }}
                  />
                ) : null}
              </View>
            </View>
          );
        })
      ) : (
        <EmptyCard icon="credit-card" title="Aún sin formas de cobro" description="Añade Pago Móvil, Zelle, Binance o la que uses: sale en tus facturas para que te paguen." />
      )}
    </Hoja>
  );
}

export function PayTemplateHoja({ id }: { id?: string | null }): JSX.Element {
  const ui = useNgUi();
  const { data, put, remove } = useNegocio();
  const { toast } = useToast();
  const existing = id ? data?.paytemplates.find((t) => t.id === id) || null : null;
  const [method, setMethod] = useState(existing?.method || "pagomovil");
  const [name, setName] = useState(existing?.name || "");
  const [link, setLink] = useState(existing?.link || "");
  const [fields, setFields] = useState<{ label: string; value: string }[]>(() => {
    if (existing) {
      const list = (existing.fields || []).map((f) => ({ label: String(f.label || ""), value: String(f.value || "") }));
      if (!list.length && typeof existing.details === "string" && existing.details.trim()) return [{ label: "Detalle", value: existing.details.trim() }];
      return list;
    }
    return payMethod("pagomovil").fields.map((label) => ({ label, value: "" }));
  });
  const [isDefault, setIsDefault] = useState(existing ? Boolean(existing.isDefault) : !data?.paytemplates.length);
  const [err, setErr] = useState<string | null>(null);
  if (!data) return <MissingNegocio onClose={ui.close} />;
  if (id && !existing) return <MissingNegocio onClose={ui.close} />;

  function pickMethod(m: string): void {
    setMethod(m);
    // Al cambiar de método se proponen sus datos, sin perder lo que ya se escribió.
    const typed = fields.filter((f) => f.value.trim());
    if (!typed.length) setFields(payMethod(m).fields.map((label) => ({ label, value: "" })));
  }

  function save(): void {
    if (!data) return;
    const url = link.trim();
    if (url && !/^https:\/\/[^\s]+$/i.test(url)) {
      setErr("El enlace tiene que empezar por https://");
      return;
    }
    const next: NgPayTemplate = {
      ...(existing || { id: ngUid() }),
      method,
      name: name.trim(),
      link: url,
      fields: fields.map((f) => ({ label: f.label.trim(), value: f.value.trim() })).filter((f) => f.label || f.value),
      details: "",
      isDefault,
    };
    if (isDefault) for (const o of data.paytemplates) if (o.isDefault && o.id !== next.id) put("paytemplates", { ...o, isDefault: false });
    put("paytemplates", next);
    void hapticSuccess();
    toast.show({ label: "Forma de cobro guardada.", variant: "success" });
    ui.open({ kind: "ajustes", tab: "formas" });
  }

  return (
    <Hoja
      open
      onClose={() => ui.open({ kind: "ajustes", tab: "formas" })}
      eyebrow={existing ? "Editar forma de cobro" : "Nueva forma de cobro"}
      title={name.trim() || payMethod(method).label}
      subtitle="Lo que verá tu cliente en la factura"
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Eliminar forma de cobro"
              onPress={() =>
                confirmAction({
                  title: `¿Eliminar ${payName(existing)}?`,
                  message: "Las facturas que ya la llevan no cambian.",
                  confirmLabel: "Eliminar",
                  destructive: true,
                  onConfirm: () => {
                    remove("paytemplates", existing.id);
                    toast.show({ label: "Forma de cobro eliminada.", variant: "success" });
                    ui.open({ kind: "ajustes", tab: "formas" });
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
      <ChipGroup label="Método" options={PAY_METHODS.map((m) => ({ id: m.id, label: m.label, color: m.color }))} value={method} onChange={(v) => pickMethod(String(v))} />
      <FieldBox label="Nombre" value={name} onChangeText={setName} placeholder={payMethod(method).label} hint="Vacío: se llama como el método." maxLength={80} />
      <FormSection title="Datos" />
      {fields.map((f, i) => (
        <View key={`f${i}`} className="flex-row items-end gap-2">
          <View className="w-[38%]">
            <FieldBox label={i === 0 ? "Dato" : undefined} value={f.label} onChangeText={(v) => setFields(fields.map((x, j) => (j === i ? { ...x, label: v } : x)))} placeholder="Banco" maxLength={60} />
          </View>
          <View className="flex-1">
            <FieldBox label={i === 0 ? "Valor" : undefined} value={f.value} onChangeText={(v) => setFields(fields.map((x, j) => (j === i ? { ...x, value: v } : x)))} maxLength={200} />
          </View>
          <PillButton icon="minus" size="sm" variant="ghost" accessibilityLabel="Quitar dato" onPress={() => setFields(fields.filter((_, j) => j !== i))} />
        </View>
      ))}
      <PillButton label="Añadir dato" icon="plus" size="sm" variant="secondary" onPress={() => setFields([...fields, { label: "", value: "" }])} />
      <FieldBox
        label="Enlace de pago"
        value={link}
        onChangeText={(v) => {
          setLink(v);
          setErr(null);
        }}
        placeholder="https://…"
        autoCapitalize="none"
        keyboardType="url"
        maxLength={500}
        error={err || undefined}
      />
      <SwitchRow label="Usar por defecto en las facturas nuevas" value={isDefault} onChange={setIsDefault} />
    </Hoja>
  );
}

/* ── Biblioteca ── */

function BibliotecaHoja(): JSX.Element {
  const ui = useNgUi();
  const { data, putSettings } = useNegocio();
  const { toast } = useToast();
  const [show, setShow] = useState<"all" | "sections" | "blocks">("all");
  const [q, setQ] = useState("");
  const muted = useThemeColor("muted");
  const docs = data?.docs;
  const uses = useMemo(() => libUses(docs || []), [docs]);
  if (!data) return <MissingNegocio onClose={ui.close} />;
  const items = library(data.settings);
  const needle = q.trim().toLowerCase();
  const shown = items.filter(
    (x) => (show === "all" || (show === "sections") === x.section) && (!needle || `${x.title} ${libExcerpt(x)}`.toLowerCase().includes(needle)),
  );

  const apply = (next: NgSettings, label?: string) => {
    putSettings(next);
    if (label) toast.show({ label, variant: "success" });
  };

  const actions = (x: LibItem) => (
    <View className="flex-row flex-wrap gap-1.5">
      {x.section ? <PillButton label="Editar" icon="pencil" size="sm" variant="secondary" onPress={() => ui.open({ kind: "libsection", id: x.id })} /> : null}
      <PillButton icon="arrow-up" size="sm" variant="ghost" accessibilityLabel="Subir" onPress={() => apply(libMove(data.settings, x, -1))} />
      <PillButton icon="arrow-down" size="sm" variant="ghost" accessibilityLabel="Bajar" onPress={() => apply(libMove(data.settings, x, 1))} />
      <PillButton label="Duplicar" icon="copy" size="sm" variant="ghost" onPress={() => apply(libDuplicate(data.settings, x, ngUid()), "Duplicado en la biblioteca.")} />
      <PillButton
        icon="trash-bin"
        size="sm"
        variant="danger-soft"
        accessibilityLabel="Quitar de la biblioteca"
        onPress={() =>
          confirmAction({
            title: `¿Quitar «${x.title || "sin título"}» de la biblioteca?`,
            message: "Los documentos que ya lo llevan no cambian.",
            confirmLabel: "Quitar",
            destructive: true,
            onConfirm: () => apply(libRemove(data.settings, x), "Quitado de la biblioteca."),
          })
        }
      />
    </View>
  );

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Biblioteca"
      subtitle="Textos y bloques que reutilizas en tus documentos"
      footer={
        <View className="w-full flex-row">
          <View className="flex-1" />
          <PillButton label="Nueva sección" icon="plus" size="sm" onPress={() => ui.open({ kind: "libsection" })} />
        </View>
      }
    >
      <ChipGroup
        options={[
          { id: "all", label: `Todo · ${items.length}` },
          { id: "sections", label: `Secciones · ${items.filter((x) => x.section).length}` },
          { id: "blocks", label: `Bloques · ${items.filter((x) => !x.section).length}` },
        ]}
        value={show}
        onChange={(v) => setShow(String(v) as "all" | "sections" | "blocks")}
      />
      <SearchBar value={q} onChangeText={setQ} placeholder="Buscar en la biblioteca…" />
      {shown.length ? (
        shown.map((x) => (
          <View key={`${x.section ? "s" : "b"}:${x.id}`} className="gap-2 rounded-[20px] border border-border bg-surface p-3.5">
            <Text className="text-[10.5px] font-bold uppercase tracking-[0.8px]" style={{ color: muted }}>
              {x.section ? `Sección · ${x.category || "Otros"}` : `Bloque · ${String(x.block?.kind || "propuesta")}`}
            </Text>
            <Text className="text-[14px] font-bold text-foreground">{x.title || "Sin título"}</Text>
            {libExcerpt(x) ? (
              <Text className="text-[12px] text-muted" numberOfLines={3}>
                {libExcerpt(x)}
              </Text>
            ) : null}
            <Text className="text-[11px] text-muted">{libFoot(x, uses)}</Text>
            {actions(x)}
          </View>
        ))
      ) : (
        <EmptyCard
          icon="book"
          title={q ? "Sin resultados" : "La biblioteca está vacía"}
          description="Guarda aquí tus términos, garantías o formas de entrega para añadirlos a cada documento con un toque."
        />
      )}
    </Hoja>
  );
}

export function LibSectionHoja({ id }: { id?: string | null }): JSX.Element {
  const ui = useNgUi();
  const { data, putSettings } = useNegocio();
  const { toast } = useToast();
  const existing = id && data ? library(data.settings).find((x) => x.section && x.id === id) || null : null;
  const [title, setTitle] = useState(existing?.title || "");
  const [body, setBody] = useState(existing?.body || "");
  const [category, setCategory] = useState(existing?.category || "Términos");
  const [err, setErr] = useState<string | null>(null);
  if (!data) return <MissingNegocio onClose={ui.close} />;
  const back = () => ui.open({ kind: "ajustes", tab: "biblioteca" });

  function save(): void {
    if (!data) return;
    if (!title.trim()) {
      setErr("Ponle un título.");
      return;
    }
    putSettings(libSaveSection(data.settings, existing?.id || ngUid(), title.trim(), body.trim(), category));
    void hapticSuccess();
    toast.show({ label: "Sección guardada en la biblioteca.", variant: "success" });
    back();
  }

  return (
    <Hoja
      open
      onClose={back}
      eyebrow={existing ? "Editar sección" : "Nueva sección"}
      title={title.trim() || "Sección"}
      subtitle="Se añade a cualquier documento desde su editor"
      footer={<SaveFooter onSave={save} />}
    >
      <FieldBox
        label="Título"
        required
        value={title}
        onChangeText={(v) => {
          setTitle(v);
          setErr(null);
        }}
        placeholder="Términos y condiciones"
        maxLength={120}
        error={err || undefined}
      />
      <ChipGroup label="Tipo" options={LIB_CATEGORIES.map((c) => ({ id: c, label: c }))} value={category} onChange={(v) => setCategory(String(v))} />
      <FieldBox label="Texto" value={body} onChangeText={setBody} multiline maxLength={8000} />
    </Hoja>
  );
}

