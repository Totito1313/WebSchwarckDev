import { Alert as HeroAlert, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useRef, useState } from "react";
import { AppState, Image, Modal, Platform, Pressable, ScrollView, Text, View } from "react-native";

import {
  cancelUpdateDownload,
  dismissUpdate,
  formatBytesMb,
  getUpdateState,
  openApkInBrowser,
  openInstallPermission,
  retryInstallDownloaded,
  startUpdate,
  subscribeUpdate,
} from "@/lib/app-updater";
import type { UpdateState } from "@/lib/app-updater";
import { Bubble, PillButton, PortalIcon, ScalePressable, Tone, hexWithAlpha } from "./PortalUI";

const BRAND_ICON = require("../../assets/images/icon.png");

/**
 * Diálogo nativo de actualización interna (APK directo) o enlace a Google Play (AAB).
 * - Muestra novedades, progreso de descarga en vivo, verificación SHA-256 y guía de
 *   permiso «Instalar apps desconocidas» con reanudación automática al volver a la app.
 */
export function UpdateModal(): JSX.Element | null {
  const [st, setSt] = useState<UpdateState>(() => getUpdateState());
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const prevAppState = useRef(AppState.currentState);

  useEffect(() => subscribeUpdate(setSt), []);

  // Al volver desde los ajustes de Android («Permitir desde esta fuente»), retoma la instalación.
  useEffect(() => {
    if (Platform.OS !== "android") return;
    const sub = AppState.addEventListener("change", (next) => {
      const wasBg = prevAppState.current !== "active";
      prevAppState.current = next;
      if (wasBg && next === "active" && getUpdateState().status === "needs_permission") {
        void retryInstallDownloaded();
      }
    });
    return () => sub.remove();
  }, []);

  if (!st.visible || !st.release || !st.info) return null;

  const { release, info, status, mandatory, progress, error } = st;
  const isDirect = info.selfUpdateEnabled;
  const sizeLabel = formatBytesMb(release.sizeBytes);
  const canDismiss = !mandatory && status !== "downloading";

  const pct =
    progress && progress.stage === "verifying"
      ? 100
      : progress && progress.progress >= 0
        ? Math.round(progress.progress * 100)
        : null;

  const progressText =
    progress?.stage === "verifying"
      ? "Verificando integridad del paquete…"
      : pct !== null
        ? `${pct}% · ${formatBytesMb(progress!.received)}${progress!.total > 0 ? ` de ${formatBytesMb(progress!.total)}` : ""}`
        : progress && progress.received > 0
          ? `Descargando · ${formatBytesMb(progress.received)}`
          : "Conectando con el servidor…";

  return (
    <Modal
      visible
      transparent
      statusBarTranslucent
      animationType="fade"
      onRequestClose={() => {
        if (canDismiss) void dismissUpdate();
      }}
    >
      <View className="flex-1 items-center justify-center bg-black/65 px-5">
        <Pressable
          className="absolute inset-0"
          onPress={() => {
            if (canDismiss) void dismissUpdate();
          }}
        />
        <View className="w-full max-w-[392px] overflow-hidden rounded-[28px] border border-border bg-surface shadow-2xl">
          {/* Cabecera */}
          <View className="flex-row items-start gap-3.5 px-5 pb-3 pt-5">
            <View className="h-13 w-13 overflow-hidden rounded-[16px] border border-border bg-[#050a0e]">
              <Image source={BRAND_ICON} style={{ width: "100%", height: "100%" }} resizeMode="cover" />
            </View>
            <View className="min-w-0 flex-1">
              <View className="flex-row flex-wrap items-center gap-1.5">
                <Tone
                  label={mandatory ? "Actualización requerida" : "Nueva versión"}
                  tone={mandatory ? "warning" : "accent"}
                />
                {sizeLabel && isDirect ? (
                  <Text className="text-[11px] font-medium text-muted">{sizeLabel}</Text>
                ) : null}
              </View>
              <Text className="mt-1 text-[18px] font-bold leading-[22px] text-foreground">
                Versión {release.versionName} disponible
              </Text>
              <Text className="mt-0.5 text-[12px] text-muted">
                Tienes v{info.versionName} · {isDirect ? "Descarga e instalación directa" : "Disponible en Google Play"}
              </Text>
            </View>
            {canDismiss ? (
              <ScalePressable
                onPress={() => void dismissUpdate()}
                accessibilityLabel="Cerrar aviso de actualización"
                className="h-8 w-8 items-center justify-center rounded-full bg-surface-secondary"
              >
                <PortalIcon name="close" size={16} color={muted} />
              </ScalePressable>
            ) : null}
          </View>

          {/* Cuerpo */}
          <ScrollView
            style={{ maxHeight: 300 }}
            contentContainerStyle={{ paddingHorizontal: 20, paddingBottom: 16, gap: 12 }}
            showsVerticalScrollIndicator={false}
          >
            {release.notes.length > 0 && (status === "available" || status === "error") ? (
              <View className="gap-2 rounded-2xl border border-border bg-surface-secondary p-3.5">
                <Text className="text-[11px] font-bold uppercase tracking-[0.7px] text-muted">
                  Qué hay de nuevo
                </Text>
                {release.notes.map((line, i) => (
                  <View key={i} className="flex-row items-start gap-2">
                    <View
                      style={{ backgroundColor: accent, marginTop: 6 }}
                      className="h-1.5 w-1.5 rounded-full"
                    />
                    <Text className="flex-1 text-[13px] leading-[18px] text-foreground">
                      {line}
                    </Text>
                  </View>
                ))}
              </View>
            ) : null}

            {status === "available" && release.notes.length === 0 ? (
              <Text className="text-[13.5px] leading-5 text-muted">
                Recomendamos instalar esta actualización para recibir las últimas mejoras, correcciones y mayor estabilidad.
              </Text>
            ) : null}

            {status === "downloading" ? (
              <View className="gap-3 rounded-2xl border border-border bg-surface-secondary p-4">
                <View className="flex-row items-center gap-2.5">
                  <Spinner size="sm" />
                  <Text className="flex-1 text-[13.5px] font-semibold text-foreground">
                    {progress?.stage === "verifying" ? "Verificando archivo…" : "Descargando actualización…"}
                  </Text>
                  {pct !== null ? (
                    <Text style={{ color: accent }} className="text-[13px] font-bold">
                      {pct}%
                    </Text>
                  ) : null}
                </View>
                <View
                  style={{ backgroundColor: hexWithAlpha(accent, 0.16) }}
                  className="h-2 w-full overflow-hidden rounded-full"
                >
                  <View
                    style={{
                      backgroundColor: accent,
                      width: pct !== null ? `${Math.max(4, pct)}%` : "38%",
                    }}
                    className="h-full rounded-full"
                  />
                </View>
                <Text className="text-[11.5px] text-muted">{progressText}</Text>
              </View>
            ) : null}

            {status === "needs_permission" ? (
              <View className="flex-row items-start gap-3 rounded-2xl border border-border bg-surface-secondary p-3.5">
                <Bubble icon="settings-outline" color="#ff9f0a" size={36} />
                <View className="min-w-0 flex-1 gap-1">
                  <Text className="text-[13.5px] font-semibold text-foreground">
                    Un permiso rápido en Android
                  </Text>
                  <Text className="text-[12.5px] leading-[18px] text-muted">
                    La descarga ya terminó. Activa «Permitir desde esta fuente» para Schwarck · Mi proyecto y vuelve atrás: la instalación se abrirá sola.
                  </Text>
                </View>
              </View>
            ) : null}

            {status === "installing" ? (
              <View className="flex-row items-start gap-3 rounded-2xl border border-border bg-surface-secondary p-3.5">
                <Bubble icon="checkmark-circle-outline" color="#34c759" size={36} />
                <View className="min-w-0 flex-1 gap-1">
                  <Text className="text-[13.5px] font-semibold text-foreground">
                    Lista para instalar
                  </Text>
                  <Text className="text-[12.5px] leading-[18px] text-muted">
                    Confirma en la ventana de Android para completar la actualización. Si la cerraste por accidente, toca el botón de abajo.
                  </Text>
                </View>
              </View>
            ) : null}

            {status === "error" && error ? (
              <HeroAlert status="danger" className="rounded-2xl">
                <HeroAlert.Indicator>
                  <PortalIcon name="close-circle" size={16} color="#ff3b30" />
                </HeroAlert.Indicator>
                <HeroAlert.Content>
                  <HeroAlert.Title>No se pudo completar</HeroAlert.Title>
                  <HeroAlert.Description>{error}</HeroAlert.Description>
                </HeroAlert.Content>
              </HeroAlert>
            ) : null}
          </ScrollView>

          {/* Pie / acciones */}
          <View className="gap-2 border-t border-border bg-surface-secondary/60 px-5 py-4">
            {status === "available" ? (
              <>
                <PillButton
                  label={isDirect ? "Actualizar ahora" : "Abrir en Google Play"}
                  icon={isDirect ? "rocket-outline" : "open-outline"}
                  size="lg"
                  onPress={() => void startUpdate()}
                />
                {!mandatory ? (
                  <PillButton
                    label="Ahora no"
                    variant="tertiary"
                    size="md"
                    onPress={() => void dismissUpdate()}
                  />
                ) : null}
              </>
            ) : null}

            {status === "downloading" ? (
              <PillButton
                label="Cancelar descarga"
                variant="secondary"
                size="md"
                onPress={cancelUpdateDownload}
              />
            ) : null}

            {status === "needs_permission" ? (
              <>
                <PillButton
                  label="Permitir instalación"
                  icon="settings-outline"
                  size="lg"
                  onPress={() => void openInstallPermission()}
                />
                <PillButton
                  label="Ya lo activé, instalar"
                  variant="secondary"
                  size="md"
                  onPress={() => void retryInstallDownloaded()}
                />
              </>
            ) : null}

            {status === "installing" ? (
              <>
                <PillButton
                  label="Instalar actualización"
                  icon="rocket-outline"
                  size="lg"
                  onPress={() => void retryInstallDownloaded()}
                />
                {!mandatory ? (
                  <PillButton
                    label="Más tarde"
                    variant="tertiary"
                    size="md"
                    onPress={() => void dismissUpdate()}
                  />
                ) : null}
              </>
            ) : null}

            {status === "error" ? (
              <>
                <PillButton
                  label="Reintentar"
                  icon="refresh-outline"
                  size="lg"
                  onPress={() => void startUpdate()}
                />
                <PillButton
                  label="Descargar en el navegador"
                  icon="open-outline"
                  variant="secondary"
                  size="md"
                  onPress={() => void openApkInBrowser()}
                />
                {!mandatory ? (
                  <PillButton
                    label="Cerrar"
                    variant="tertiary"
                    size="sm"
                    onPress={() => void dismissUpdate()}
                  />
                ) : null}
              </>
            ) : null}
          </View>
        </View>
      </View>
    </Modal>
  );
}
