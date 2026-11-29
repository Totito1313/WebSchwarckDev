import { Ionicons } from "@expo/vector-icons";
import { useThemeColor, useToast } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, TextInput, View } from "react-native";

import { FloatingTopBar, useHideOnScroll } from "@/components/PortalChrome";
import {
  Bubble,
  EmptyCard,
  PageHeader,
  PillButton,
  ScalePressable,
  TagPill,
  Tone,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import {
  DOC_STATUS_META,
  DOC_TYPE_META,
  RESOURCE_KIND_META,
  foldText,
  formatAgo,
  formatMoney,
  formatShortDate,
  hostOf,
} from "@/lib/format";
import { usePortal } from "@/lib/portal-store";

function resourceIcon(kind?: string): IoniconName {
  if (kind === "video") return "play-circle-outline";
  if (kind === "image") return "image-outline";
  if (kind === "doc") return "document-text-outline";
  if (kind === "file") return "attach-outline";
  return "link-outline";
}

function docIcon(type?: string): IoniconName {
  if (type === "proposal") return "paper-plane-outline";
  if (type === "receipt") return "checkmark-circle-outline";
  return "document-text-outline";
}

export default function RecursosScreen(): JSX.Element {
  const { headerHidden, onScroll, topPadding } = useHideOnScroll();
  const { data, refreshing, refresh, studio, openOverlay, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");

  const [query, setQuery] = useState("");
  const [selectedCat, setSelectedCat] = useState("todas");

  const allResources = useMemo(() => data?.resources ?? [], [data?.resources]);
  const categories = useMemo(() => {
    const set = new Set<string>();
    for (const r of allResources) {
      if (r.category) set.add(r.category);
    }
    return Array.from(set);
  }, [allResources]);

  const filteredResources = useMemo(() => {
    const q = foldText(query.trim());
    return allResources.filter((r) => {
      if (selectedCat !== "todas" && r.category !== selectedCat) return false;
      if (!q) return true;
      return foldText(`${r.title} ${r.description || ""} ${r.category || ""}`).includes(q);
    });
  }, [allResources, query, selectedCat]);

  const docs = useMemo(
    () =>
      [...(data?.documents ?? [])].sort((a, b) =>
        (b.issue_date || "").localeCompare(a.issue_date || ""),
      ),
    [data?.documents],
  );
  const owed = docs
    .filter((d) => d.type === "invoice" && ["open", "partial", "viewed"].includes(d.status || ""))
    .reduce((s, d) => s + Math.max(0, (d.total || 0) - (d.paid || 0)), 0);

  async function handleOpenResource(url?: string | null, storagePath?: string | null): Promise<void> {
    if (!url && !storagePath) {
      toast.show({ label: "Este recurso no tiene enlace adjunto.", variant: "default" });
      return;
    }
    try {
      await openResourceUrl(url, storagePath);
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo abrir",
        variant: "danger",
      });
    }
  }

  return (
    <View className="flex-1 bg-background">
      <FloatingTopBar section="Recursos" headerHidden={headerHidden} />

      <ScrollView
        onScroll={onScroll}
        scrollEventThrottle={16}
        contentContainerStyle={{
          paddingHorizontal: 14,
          paddingTop: topPadding + 4,
          paddingBottom: 118,
          gap: 16,
        }}
        showsVerticalScrollIndicator={false}
        refreshControl={
          <RefreshControl
            refreshing={refreshing}
            onRefresh={() => void refresh()}
            tintColor={accent}
            progressViewOffset={topPadding}
          />
        }
      >
        <PageHeader
          title="Recursos"
          description="Guías, manuales, fotos, vídeos, enlaces y tus documentos."
          actions={
            <PillButton
              label={studio ? "Añadir" : "Subir"}
              icon="add"
              size="sm"
              variant={studio ? "primary" : "secondary"}
              onPress={() => openOverlay({ type: "crear", kind: "resource" })}
            />
          }
        />

        {docs.length > 0 ? (
          <Widget
            title="Facturas y documentos"
            description={owed ? `Falta por pagar ${formatMoney(owed)}` : "Todo al día"}
            flush
          >
            <View className="gap-1">
              {docs.map((d) => {
                const typeMeta = DOC_TYPE_META[d.type] || DOC_TYPE_META.invoice;
                const stMeta =
                  d.type === "receipt"
                    ? { label: "Recibido", tone: "success" as const }
                    : DOC_STATUS_META[d.status || "open"] || DOC_STATUS_META.open;
                return (
                  <ScalePressable
                    key={d.id}
                    onPress={() => openOverlay({ type: "documento", id: d.id })}
                    scaleTo={0.98}
                    className="flex-row items-center gap-3 rounded-2xl px-2 py-2.5"
                  >
                    <Bubble icon={docIcon(d.type)} color={typeMeta.color} size={40} />
                    <View className="min-w-0 flex-1 gap-1">
                      <Text
                        className="text-[14px] font-semibold leading-[18px] text-foreground"
                        numberOfLines={2}
                      >
                        {d.title || `${typeMeta.label} ${d.number}`}
                      </Text>
                      <Text className="text-[12px] text-muted">
                        {[
                          `${typeMeta.label} ${d.number || ""}`.trim(),
                          formatShortDate(d.issue_date),
                          formatMoney(d.total, d.currency || "USD"),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </Text>
                      <Tone label={stMeta.label} tone={stMeta.tone} />
                    </View>
                  </ScalePressable>
                );
              })}
            </View>
          </Widget>
        ) : null}

        <View className="gap-3">
          <View className="flex-row items-center gap-2 rounded-2xl border border-border bg-surface px-3.5 py-2.5">
            <Ionicons name="search-outline" size={18} color={muted} />
            <TextInput
              value={query}
              onChangeText={setQuery}
              placeholder="Buscar un recurso…"
              placeholderTextColor={muted}
              style={{ color: fg }}
              className="flex-1 text-[14px]"
            />
            {query ? (
              <Pressable onPress={() => setQuery("")}>
                <Ionicons name="close-circle" size={18} color={muted} />
              </Pressable>
            ) : null}
          </View>

          {categories.length > 0 ? (
            <View className="flex-row flex-wrap gap-2">
              <TagPill
                label={`Todas · ${allResources.length}`}
                active={selectedCat === "todas"}
                onPress={() => setSelectedCat("todas")}
              />
              {categories.map((cat) => (
                <TagPill
                  key={cat}
                  label={`${cat} · ${allResources.filter((r) => r.category === cat).length}`}
                  active={selectedCat === cat}
                  onPress={() => setSelectedCat(cat)}
                />
              ))}
            </View>
          ) : null}
        </View>

        {filteredResources.length === 0 ? (
          <Widget>
            <EmptyCard
              icon="folder-open-outline"
              title={allResources.length ? "Nada coincide" : "Todavía no hay recursos"}
              description={
                allResources.length
                  ? "Prueba con otra palabra o categoría."
                  : "Lo que el estudio comparta contigo aparecerá aquí."
              }
            />
          </Widget>
        ) : (
          <View className="gap-3">
            {filteredResources.map((r) => {
              const meta = RESOURCE_KIND_META[r.kind || "link"] || RESOURCE_KIND_META.file;
              const host = hostOf(r.url);
              return (
                <ScalePressable
                  key={r.id}
                  onPress={() => void handleOpenResource(r.url, r.storage_path)}
                  scaleTo={0.98}
                  className="overflow-hidden rounded-[24px] border border-border bg-surface"
                >
                  <View
                    style={{ backgroundColor: hexWithAlpha(meta.color, 0.14) }}
                    className="relative h-24 items-center justify-center"
                  >
                    <Bubble icon={resourceIcon(r.kind)} color={meta.color} size={46} />
                    <View className="absolute left-2.5 top-2.5 rounded-full bg-surface/90 px-2.5 py-0.5">
                      <Text className="text-[11px] font-semibold text-foreground">{meta.label}</Text>
                    </View>
                  </View>

                  <View className="gap-1 p-4">
                    <Text className="text-[15px] font-semibold text-foreground">{r.title}</Text>
                    <Text className="text-[11.5px] text-muted">
                      {[r.category, formatAgo(r.created_at)].filter(Boolean).join(" · ")}
                    </Text>
                    {r.description ? (
                      <Text
                        className="mt-0.5 text-[13px] leading-[18px] text-muted"
                        numberOfLines={2}
                      >
                        {r.description}
                      </Text>
                    ) : null}
                    {r.url || r.storage_path ? (
                      <View className="mt-2 flex-row items-center gap-1">
                        <Text className="text-[13px] font-semibold text-accent">
                          {r.storage_path
                            ? "Descargar archivo"
                            : host
                              ? `Abrir en ${host}`
                              : "Abrir enlace"}
                        </Text>
                        <Ionicons
                          name={r.storage_path ? "download-outline" : "open-outline"}
                          size={14}
                          color={accent}
                        />
                      </View>
                    ) : null}
                  </View>
                </ScalePressable>
              );
            })}
          </View>
        )}
      </ScrollView>
    </View>
  );
}
