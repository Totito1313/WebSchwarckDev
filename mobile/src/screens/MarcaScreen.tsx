import * as Clipboard from "expo-clipboard";
import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { Image, ScrollView, Share, Text, View } from "react-native";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  EmptyCard,
  PageHeader,
  PillButton,
  PortalIcon,
  PortalLogo,
  ScalePressable,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { contrastText } from "@/lib/format";
import { useStorageUrl } from "@/lib/portal-media";
import { hapticTap, usePortal } from "@/lib/portal-store";
import { openSafeContactUrl, openSafeHttpUrl, safeTelUrl, safeWebsiteUrl } from "@/lib/safe-url";
import type { PortalResource } from "@/lib/types";
import { useToast } from "@/components/PortalToast";

// Las mismas opciones que la identidad del portal en el panel (src/portal/brand.js).
const BRAND_DEFAULTS = {
  accent2: "",
  font: "inter",
  radius: "suave",
  hero: "degradado",
  theme: "auto",
  cover: "",
  app_name: "",
};
const FONTS: Record<string, string> = {
  inter: "Inter",
  "dm-sans": "DM Sans",
  poppins: "Poppins",
  montserrat: "Montserrat",
  outfit: "Outfit",
  "space-grotesk": "Space Grotesk",
  nunito: "Nunito",
  playfair: "Playfair Display",
  fraunces: "Fraunces",
};
const RADII: Record<string, [string, number]> = {
  recto: ["Rectas", 10],
  suave: ["Suaves", 18],
  redondo: ["Redondas", 999],
};
const HEROES: Record<string, string> = {
  degradado: "Degradado",
  liso: "Color liso",
  imagen: "Imagen",
};
const THEMES: Record<string, string> = { auto: "Automático", light: "Claro", dark: "Oscuro" };

/** Los archivos que son de la marca: categoría Marca o nombres que lo dicen. */
const isBrandFile = (r: PortalResource): boolean =>
  /^marca$/i.test(String(r.category || "")) ||
  /logo|marca|brand|manual|identidad|tipograf|paleta/i.test(r.title || "");

/**
 * Identidad de marca del proyecto: el sistema de diseño de su app y de sus
 * piezas (logo, colores, tipografía, estilo) y los archivos de marca para
 * descargar, a mano del estudio y del cliente.
 */
export default function MarcaScreen(): JSX.Element {
  const { topPadding, scrollRef } = useHideOnScroll("marca");
  const { data, activeEntry, studio, openOverlay, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const fg = useThemeColor("foreground");
  const client = data?.client ?? activeEntry?.client ?? null;
  const brand = {
    ...BRAND_DEFAULTS,
    ...((client?.brand as Partial<typeof BRAND_DEFAULTS> | null) || {}),
  };
  const cover = useStorageUrl(brand.hero === "imagen" ? brand.cover : "");
  const logoUrl = useStorageUrl(client?.logo_url);
  const accent = client?.accent || "#00b8d4";
  const accent2 = /^#[0-9a-f]{6}$/i.test(brand.accent2 || "") ? brand.accent2 : "";
  const files = (data?.resources ?? []).filter(isBrandFile);
  const appName = brand.app_name || client?.name || "Proyecto";
  const font = FONTS[brand.font] || "Inter";
  const radius = RADII[brand.radius] || RADII.suave;

  const copy = async (text: string, what: string) => {
    void hapticTap();
    await Clipboard.setStringAsync(text);
    toast.show({ label: `${what} copiado`, description: text, variant: "success", duration: 1800 });
  };

  const colors: { label: string; hex: string; note: string }[] = [
    { label: "Principal", hex: accent, note: "Botones, enlaces y acentos" },
    ...(accent2 ? [{ label: "Secundario", hex: accent2, note: "Degradados y detalles" }] : []),
    {
      label: "Texto sobre principal",
      hex: contrastText(accent),
      note: "Para leer sobre el color principal",
    },
  ];

  const contact: { icon: IoniconName; label: string; value: string; open?: string }[] = [
    client?.website
      ? {
          icon: "globe",
          label: "Web",
          value: client.website,
          open: safeWebsiteUrl(client.website) || undefined,
        }
      : null,
    client?.instagram
      ? {
          icon: "logo-instagram",
          label: "Instagram",
          value: client.instagram,
          open: `https://instagram.com/${client.instagram.replace(/^@/, "").replace(/[^a-zA-Z0-9._]/g, "")}`,
        }
      : null,
    client?.phone
      ? {
          icon: "handset",
          label: "Teléfono",
          value: client.phone,
          open: safeTelUrl(client.phone) || undefined,
        }
      : null,
    client?.address ? { icon: "map-pin", label: "Dirección", value: client.address } : null,
    client?.hours ? { icon: "clock", label: "Horario", value: client.hours } : null,
  ].filter(Boolean) as { icon: IoniconName; label: string; value: string; open?: string }[];

  return (
    <View className="flex-1 bg-background">
      <ScrollShadow size={42} className="flex-1">
        <ScrollView
          ref={scrollRef}
          contentContainerStyle={{
            paddingHorizontal: 14,
            paddingTop: topPadding + 4,
            paddingBottom: 118,
            gap: 14,
          }}
          showsVerticalScrollIndicator={false}
        >
          <PageHeader
            title="Identidad de marca"
            description={`El sistema de diseño de ${appName}: logo, colores, tipografía y archivos.`}
          />

          {/* Portada con el logo */}
          <View
            style={{ backgroundColor: brand.hero === "liso" || !accent2 ? accent : undefined }}
            className="overflow-hidden rounded-[26px] border border-border"
          >
            {cover ? (
              <Image
                source={{ uri: cover }}
                resizeMode="cover"
                style={{ position: "absolute", top: 0, left: 0, right: 0, bottom: 0 }}
              />
            ) : brand.hero === "degradado" && accent2 ? (
              <View
                style={{
                  position: "absolute",
                  top: 0,
                  left: 0,
                  right: 0,
                  bottom: 0,
                  backgroundColor: accent,
                }}
              >
                <View
                  style={{
                    position: "absolute",
                    right: -40,
                    top: -30,
                    width: 220,
                    height: 220,
                    borderRadius: 110,
                    backgroundColor: hexWithAlpha(accent2, 0.85),
                  }}
                />
              </View>
            ) : null}
            <View className="items-center gap-2.5 px-5 py-7">
              <View className="rounded-full bg-white/90 p-1.5">
                <PortalLogo client={client} size={76} />
              </View>
              <Text
                style={{ color: contrastText(accent) }}
                className="text-center text-[20px] font-bold tracking-tight"
              >
                {appName}
              </Text>
              {client?.industry ? (
                <Text
                  style={{ color: hexWithAlpha(contrastText(accent), 0.75) }}
                  className="text-center text-[12.5px]"
                >
                  {client.industry}
                </Text>
              ) : null}
            </View>
          </View>
          {logoUrl ? (
            <View className="flex-row gap-2">
              <View className="flex-1">
                <PillButton
                  label="Compartir logo"
                  icon="arrow-up-from-line"
                  size="sm"
                  variant="secondary"
                  onPress={() => void Share.share({ message: logoUrl, url: logoUrl })}
                />
              </View>
              <View className="flex-1">
                <PillButton
                  label="Abrir logo"
                  icon="arrow-up-right-from-square"
                  size="sm"
                  variant="secondary"
                  onPress={() => void openSafeHttpUrl(logoUrl, { inApp: false })}
                />
              </View>
            </View>
          ) : null}

          {/* Colores */}
          <Widget title="Colores" description="Toca un color para copiar su código">
            <View className="gap-2">
              {colors.map((c) => (
                <ScalePressable
                  key={c.label}
                  onPress={() => void copy(c.hex.toUpperCase(), c.label)}
                  scaleTo={0.98}
                  accessibilityLabel={`Copiar color ${c.label} ${c.hex}`}
                  className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-2.5"
                >
                  <View
                    style={{ backgroundColor: c.hex }}
                    className="h-11 w-11 rounded-xl border border-border"
                  />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[13.5px] font-semibold text-foreground">{c.label}</Text>
                    <Text className="text-[11.5px] text-muted">{c.note}</Text>
                  </View>
                  <View className="flex-row items-center gap-1.5 rounded-full bg-surface px-2.5 py-1">
                    <Text className="text-[12px] font-bold tracking-[0.4px] text-foreground">
                      {c.hex.toUpperCase()}
                    </Text>
                    <PortalIcon name="copy" size={12} color={muted} />
                  </View>
                </ScalePressable>
              ))}
            </View>
          </Widget>

          {/* Tipografía y estilo */}
          <Widget title="Tipografía y estilo" description="Cómo se ve su app y sus piezas">
            <View className="gap-3">
              <View className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary p-3">
                <View className="h-14 w-14 items-center justify-center rounded-xl bg-surface">
                  <Text className="text-[26px] font-bold text-foreground">Aa</Text>
                </View>
                <View className="min-w-0 flex-1">
                  <Text className="text-[15px] font-bold text-foreground">{font}</Text>
                  <Text className="text-[11.5px] text-muted">Títulos y botones de su app</Text>
                </View>
                <PillButton
                  label="Ver"
                  size="sm"
                  variant="ghost"
                  onPress={() =>
                    void openSafeHttpUrl(
                      `https://fonts.google.com/specimen/${encodeURIComponent(font).replace(/%20/g, "+")}`,
                      { inApp: false }
                    )
                  }
                />
              </View>
              <View className="flex-row gap-2">
                <View className="flex-1 items-center gap-1.5 rounded-2xl bg-surface-secondary p-3">
                  <View
                    style={{ borderRadius: Math.min(radius[1], 14), backgroundColor: accent }}
                    className="h-7 w-12"
                  />
                  <Text className="text-[11px] text-muted">Esquinas</Text>
                  <Text className="text-[12.5px] font-semibold text-foreground">{radius[0]}</Text>
                </View>
                <View className="flex-1 items-center gap-1.5 rounded-2xl bg-surface-secondary p-3">
                  <PortalIcon name="picture" size={22} color={fg} />
                  <Text className="text-[11px] text-muted">Portada</Text>
                  <Text className="text-[12.5px] font-semibold text-foreground">
                    {HEROES[brand.hero] || "Degradado"}
                  </Text>
                </View>
                <View className="flex-1 items-center gap-1.5 rounded-2xl bg-surface-secondary p-3">
                  <PortalIcon name={brand.theme === "dark" ? "moon" : "sun"} size={22} color={fg} />
                  <Text className="text-[11px] text-muted">Tema</Text>
                  <Text className="text-[12.5px] font-semibold text-foreground">
                    {THEMES[brand.theme] || "Automático"}
                  </Text>
                </View>
              </View>
            </View>
          </Widget>

          {/* Archivos de marca */}
          <Widget
            title="Archivos de marca"
            description={
              files.length
                ? `${files.length} archivo${files.length === 1 ? "" : "s"} para descargar`
                : "Logos, manual y plantillas"
            }
            action={
              studio ? (
                <PillButton
                  label="Añadir"
                  icon="plus"
                  size="sm"
                  variant="secondary"
                  onPress={() => openOverlay({ type: "crear", kind: "resource" })}
                />
              ) : undefined
            }
          >
            {files.length ? (
              <View className="gap-1.5">
                {files.map((r) => (
                  <ScalePressable
                    key={r.id}
                    onPress={() => void openResourceUrl(r.url, r.storage_path)}
                    scaleTo={0.98}
                    accessibilityLabel={`Abrir ${r.title}`}
                    className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <View
                      style={{ backgroundColor: hexWithAlpha(accent, 0.16) }}
                      className="h-9 w-9 items-center justify-center rounded-xl"
                    >
                      <PortalIcon
                        name={
                          r.kind === "image" ? "picture" : r.kind === "link" ? "link" : "file-text"
                        }
                        size={16}
                        color={accent}
                      />
                    </View>
                    <View className="min-w-0 flex-1">
                      <Text
                        numberOfLines={1}
                        className="text-[13.5px] font-semibold text-foreground"
                      >
                        {r.title}
                      </Text>
                      <Text numberOfLines={1} className="text-[11.5px] text-muted">
                        {r.description || r.category || "Archivo"}
                      </Text>
                    </View>
                    <PortalIcon name="arrow-down-to-line" size={15} color={muted} />
                  </ScalePressable>
                ))}
              </View>
            ) : (
              <EmptyCard
                icon="palette"
                title="Aún no hay archivos de marca"
                description="Los recursos de la categoría Marca aparecen aquí para descargarlos."
              />
            )}
          </Widget>

          {/* Datos del negocio */}
          {contact.length ? (
            <Widget title="Datos del negocio" description="Para sus piezas, firmas y perfiles">
              <View className="gap-1.5">
                {contact.map((c) => (
                  <ScalePressable
                    key={c.label}
                    onPress={() =>
                      c.open ? void openSafeContactUrl(c.open) : void copy(c.value, c.label)
                    }
                    scaleTo={0.98}
                    accessibilityLabel={`${c.label}: ${c.value}`}
                    className="flex-row items-center gap-3 rounded-2xl bg-surface-secondary px-3 py-2.5"
                  >
                    <PortalIcon name={c.icon} size={16} color={fg} />
                    <View className="min-w-0 flex-1">
                      <Text className="text-[11px] text-muted">{c.label}</Text>
                      <Text numberOfLines={2} className="text-[13px] font-medium text-foreground">
                        {c.value}
                      </Text>
                    </View>
                    <ScalePressable
                      onPress={() => void copy(c.value, c.label)}
                      hitSlop={8}
                      accessibilityLabel={`Copiar ${c.label}`}
                      className="h-8 w-8 items-center justify-center rounded-full bg-surface"
                    >
                      <PortalIcon name="copy" size={13} color={muted} />
                    </ScalePressable>
                  </ScalePressable>
                ))}
              </View>
            </Widget>
          ) : null}
        </ScrollView>
      </ScrollShadow>
    </View>
  );
}
