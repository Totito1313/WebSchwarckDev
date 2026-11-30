import { CloseButton, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useState } from "react";
import { Linking, Modal, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { WebView } from "react-native-webview";

import { PortalIcon } from "@/components/PortalIcon";
import { NEGOCIO_ORIGIN } from "@/lib/negocio-config";
import { loadSheetImages, settingsLogo } from "@/lib/negocio-send";
import { sheetHtml, sheetImageUrls } from "@/lib/negocio-sheet";
import type { NgDoc, NgSettings } from "@/lib/negocio-types";

/**
 * La hoja del documento tal cual sale en el PDF y en el enlace del cliente,
 * dentro de la app (WebView con la misma página A4). Se pellizca para acercar.
 * Los enlaces de la hoja (pagar en línea) se abren fuera, nunca dentro.
 */
export function SheetPreview({
  doc,
  settings,
  height,
  rounded = true,
}: {
  doc: NgDoc;
  settings?: NgSettings | null;
  height?: number;
  rounded?: boolean;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const [images, setImages] = useState<Record<string, string>>({});
  const [ready, setReady] = useState(false);
  // Las imágenes del panel se descargan una vez por lista de URLs.
  const urlsKey = sheetImageUrls(doc).join("|");

  useEffect(() => {
    if (!urlsKey) return;
    let alive = true;
    void loadSheetImages(doc).then((map) => {
      if (alive) setImages(map);
    });
    return () => {
      alive = false;
    };
    // Solo cambia cuando cambian las imágenes, no con cada letra.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [urlsKey]);

  const html = sheetHtml(doc, { mode: "preview", logo: settingsLogo(settings), images });

  return (
    <View
      style={height ? { height } : { flex: 1 }}
      className={`overflow-hidden bg-[#e9ecef] ${rounded ? "rounded-2xl border border-border" : ""}`}
    >
      <WebView
        originWhitelist={["*"]}
        source={{ html, baseUrl: NEGOCIO_ORIGIN }}
        onLoadEnd={() => setReady(true)}
        onShouldStartLoadWithRequest={(req) => {
          const u = req.url;
          // La propia hoja (cargada con baseUrl) sí; cualquier enlace que se toque, fuera.
          if (
            u === "about:blank" ||
            u.startsWith("data:") ||
            u === NEGOCIO_ORIGIN ||
            u === `${NEGOCIO_ORIGIN}/`
          )
            return true;
          if (/^https?:\/\//i.test(u)) void Linking.openURL(u);
          return false;
        }}
        setBuiltInZoomControls
        setDisplayZoomControls={false}
        scalesPageToFit
        javaScriptEnabled={false}
        domStorageEnabled={false}
        allowFileAccess={false}
        showsVerticalScrollIndicator={false}
        nestedScrollEnabled
        style={{ backgroundColor: "transparent" }}
        accessibilityLabel="Vista previa del documento"
      />
      {!ready ? (
        <View
          pointerEvents="none"
          className="absolute inset-0 items-center justify-center gap-2 bg-[#e9ecef]"
        >
          <Spinner size="sm" color={muted} />
          <Text className="text-[12px] text-[#686f76]">Preparando la hoja…</Text>
        </View>
      ) : null}
    </View>
  );
}

/** La hoja a pantalla completa, para leerla con calma antes de enviarla. */
export function SheetPreviewModal({
  open,
  onClose,
  doc,
  settings,
  title,
}: {
  open: boolean;
  onClose: () => void;
  doc: NgDoc;
  settings?: NgSettings | null;
  title: string;
}): JSX.Element | null {
  const insets = useSafeAreaInsets();
  const fg = useThemeColor("foreground");
  if (!open) return null;
  return (
    <Modal
      visible
      transparent={false}
      animationType="slide"
      onRequestClose={onClose}
      statusBarTranslucent
    >
      <View style={{ paddingTop: insets.top }} className="flex-1 bg-background">
        <Animated.View
          entering={FadeIn.duration(160)}
          className="flex-row items-center gap-3 px-4 pb-2.5 pt-2"
        >
          <View className="h-9 w-9 items-center justify-center rounded-xl bg-surface-secondary">
            <PortalIcon name="file-text" size={16} color={fg} />
          </View>
          <View className="min-w-0 flex-1">
            <Text numberOfLines={1} className="text-[15px] font-bold text-foreground">
              {title}
            </Text>
            <Text className="text-[11.5px] text-muted">
              Así la verá tu cliente · pellizca para acercar
            </Text>
          </View>
          <CloseButton
            onPress={onClose}
            aria-label="Cerrar vista previa"
            className="rounded-full bg-surface-secondary"
          >
            <PortalIcon name="xmark" size={15} color={fg} />
          </CloseButton>
        </Animated.View>
        <View style={{ paddingBottom: insets.bottom }} className="flex-1">
          <SheetPreview doc={doc} settings={settings} rounded={false} />
        </View>
      </View>
    </Modal>
  );
}
