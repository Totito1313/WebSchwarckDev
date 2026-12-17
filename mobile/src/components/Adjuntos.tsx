// Imágenes y vídeos de una publicación: se eligen varias a la vez, se ven en pequeño y
// se quitan. Lo que ya estaba subido y lo nuevo van juntos, en el orden en que saldrán.
// También se puede hacer la foto en el momento.

import type { JSX } from "react";
import { useState } from "react";
import { Image, Text, View } from "react-native";
import { useThemeColor } from "heroui-native";

import { PortalIcon } from "@/components/PortalIcon";
import { useToast } from "@/components/PortalToast";
import { ScalePressable } from "@/components/PortalUI";
import { pickPortalMany, pickPortalMedia, useStorageUrl } from "@/lib/portal-media";
import type { PickedPortalFile } from "@/lib/portal-media";
import type { PortalContentAsset } from "@/lib/types";

/** Lo que se adjunta: un archivo del teléfono o uno que ya está en el portal. */
export type Adjunto = { file: PickedPortalFile } | { asset: PortalContentAsset };
export const MAX_ADJUNTOS = 10;

const PER_ROW = 4;
const GAP = 8;

function Miniatura({ item, index, size, onRemove }: { item: Adjunto; index: number; size: number; onRemove: () => void }): JSX.Element {
  const muted = useThemeColor("muted");
  const signed = useStorageUrl("asset" in item ? item.asset.path || item.asset.url : null);
  const uri = "file" in item ? item.file.uri : signed;
  const video = ("file" in item ? item.file.kind : item.asset.kind) === "video";
  return (
    <View style={{ width: size, height: size }}>
      <View className="h-full w-full items-center justify-center overflow-hidden rounded-2xl border border-border bg-surface-secondary">
        {uri && !video ? <Image source={{ uri }} style={{ width: size, height: size }} resizeMode="cover" /> : <PortalIcon name={video ? "video" : "picture"} size={22} color={muted} />}
        <View className="absolute bottom-1.5 left-1.5 rounded-full bg-black/65 px-2 py-0.5">
          <Text className="text-[10px] font-semibold text-white">{index + 1}</Text>
        </View>
      </View>
      <View style={{ position: "absolute", top: 5, right: 5 }}>
        <ScalePressable onPress={onRemove} hitSlop={10} accessibilityLabel={`Quitar el archivo ${index + 1}`} className="h-6 w-6 items-center justify-center rounded-full bg-black/65">
          <PortalIcon name="xmark" size={11} color="#ffffff" />
        </ScalePressable>
      </View>
    </View>
  );
}

function Boton({ icon, label, hint, size, onPress }: { icon: "picture" | "camera"; label: string; hint: string; size: number; onPress: () => void }): JSX.Element {
  const accent = useThemeColor("accent");
  return (
    <ScalePressable onPress={onPress} accessibilityLabel={hint} style={{ width: size, height: size }} className="items-center justify-center gap-1 rounded-2xl border border-dashed border-border bg-surface-secondary">
      <PortalIcon name={icon} size={18} color={accent} />
      <Text className="text-[11px] font-semibold text-accent">{label}</Text>
    </ScalePressable>
  );
}

export function AdjuntosField({ label, hint, value, onChange }: { label: string; hint?: string; value: Adjunto[]; onChange: (next: Adjunto[]) => void }): JSX.Element {
  const { toast } = useToast();
  const [busy, setBusy] = useState(false);
  const [size, setSize] = useState(82);
  const room = MAX_ADJUNTOS - value.length;

  const add = async (from: "gallery" | "camera"): Promise<void> => {
    if (busy) return;
    setBusy(true);
    try {
      const shot = from === "camera" ? await pickPortalMedia("camera") : null;
      const files = from === "camera" ? (shot ? [shot] : []) : await pickPortalMany(room);
      if (files.length) onChange([...value, ...files.map((file) => ({ file }))]);
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : from === "camera" ? "No se pudo abrir la cámara" : "No se pudieron abrir las fotos", variant: "warning" });
    } finally {
      setBusy(false);
    }
  };
  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="text-[12.5px] font-semibold text-foreground">{label}</Text>
        <Text className="text-[11.5px] text-muted">{value.length ? `${value.length} de ${MAX_ADJUNTOS}` : "Opcional"}</Text>
      </View>
      <View className="flex-row flex-wrap" style={{ gap: GAP }} onLayout={(e) => setSize(Math.floor((e.nativeEvent.layout.width - GAP * (PER_ROW - 1)) / PER_ROW))}>
        {value.map((item, i) => (
          <Miniatura key={"file" in item ? item.file.uri : item.asset.path || item.asset.url || String(i)} item={item} index={i} size={size} onRemove={() => onChange(value.filter((_, at) => at !== i))} />
        ))}
        {room > 0 ? (
          <>
            <Boton icon="picture" label="Galería" hint="Añadir imágenes o vídeos de la galería" size={size} onPress={() => void add("gallery")} />
            <Boton icon="camera" label="Cámara" hint="Hacer una foto o un vídeo ahora" size={size} onPress={() => void add("camera")} />
          </>
        ) : null}
      </View>
      {hint ? <Text className="text-[11.5px] text-muted">{hint}</Text> : null}
    </View>
  );
}
