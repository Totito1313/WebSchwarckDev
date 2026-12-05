import { ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { RefreshControl, ScrollView, Share, Text, View } from "react-native";

import { useHideOnScroll } from "@/components/PortalChrome";
import {
  Bubble,
  EmptyCard,
  HorizontalScrollShadow,
  OfflineBanner,
  PageHeader,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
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
import { useToast } from "@/components/PortalToast";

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
  const { topPadding, scrollRef } = useHideOnScroll("recursos");
  const { data, refreshing, offline, pendingOutbox, refresh, studio, can, openOverlay, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const canViewDocs = can("docs.view");
  const canViewResources = can("resources.view");
  const canUploadResource = studio || can("resources.upload");

  const [query, setQuery] = useState("");
  const [selectedCat, setSelectedCat] = useState("todas");
  const [selectedKind, setSelectedKind] = useState("todos");

  const allResources = useMemo(() => data?.resources ?? [], [data?.resources]);
  const categories = useMemo(() => {
    const set = new Set<string>();
    for (const r of allResources) {
      if (r.category) set.add(r.category);
    }
    return Array.from(set);
  }, [allResources]);
  const kinds = useMemo(() => {
    const set = new Set<string>();
    for (const r of allResources) {
      set.add(r.kind || "link");
    }
    return Array.from(set);
  }, [allResources]);

  const filteredResources = useMemo(() => {
    const q = foldText(query.trim());
    return allResources.filter((r) => {
      if (selectedCat !== "todas" && r.category !== selectedCat) return false;
      if (selectedKind !== "todos" && (r.kind || "link") !== selectedKind) return false;
      if (!q) return true;
      return foldText(`${r.title} ${r.description || ""} ${r.category || ""}`).includes(q);
    });
  }, [allResources, query, selectedCat, selectedKind]);
  const hasFilters = Boolean(query.trim()) || selectedCat !== "todas" || selectedKind !== "todos";

  const docs = useMemo(
    () =>
      [...(data?.documents ?? [])].sort((a, b) =>
        (b.issue_date || "").localeCompare(a.issue_date || "")
      ),
    [data?.documents]
  );
  const owed = docs
    .filter((d) => d.type === "invoice" && ["open", "partial", "viewed"].includes(d.status || ""))
    .reduce((s, d) => s + Math.max(0, (d.total || 0) - (d.paid || 0)), 0);

  async function handleOpenResource(
    url?: string | null,
    storagePath?: string | null
  ): Promise<void> {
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
      <ScrollShadow size={42} className="flex-1">
        <ScrollView
          ref={scrollRef}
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
              canUploadResource ? (
                <PillButton
                  label={studio ? "Añadir" : "Subir"}
                  icon="add"
                  size="sm"
                  variant={studio ? "primary" : "secondary"}
                  onPress={() => openOverlay({ type: "crear", kind: "resource" })}
                />
              ) : undefined
            }
          />

          <OfflineBanner offline={offline} pending={pendingOutbox} onRetry={() => void refresh()} />

          {!canViewDocs && !canViewResources ? (
            <Widget>
              <EmptyCard
                icon="folder-open-outline"
                title="Sección no habilitada"
                description="Esta sección no está activa para tu perfil en el portal."
              />
            </Widget>
          ) : null}

          {canViewDocs && docs.length > 0 ? (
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

          {canViewResources ? (
            <>
              <View className="gap-2.5">
                <SearchBar
                  value={query}
                  onChangeText={setQuery}
                  placeholder="Buscar recurso, guía o categoría…"
                />

                {categories.length > 0 ? (
                  <HorizontalScrollShadow surface="background" size={24}>
                    <View className="flex-row gap-1.5">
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
                  </HorizontalScrollShadow>
                ) : null}

                {kinds.length > 1 ? (
                  <HorizontalScrollShadow surface="background" size={24}>
                    <View className="flex-row gap-1.5">
                      <TagPill
                        label="Todos los tipos"
                        active={selectedKind === "todos"}
                        onPress={() => setSelectedKind("todos")}
                      />
                      {kinds.map((k) => (
                        <TagPill
                          key={k}
                          label={RESOURCE_KIND_META[k]?.label || k}
                          active={selectedKind === k}
                          onPress={() => setSelectedKind(k)}
                        />
                      ))}
                    </View>
                  </HorizontalScrollShadow>
                ) : null}
              </View>

              {filteredResources.length === 0 ? (
                <Widget>
                  <EmptyCard
                    icon="folder-open-outline"
                    title={allResources.length ? "Nada coincide" : "Todavía no hay recursos"}
                    description={
                      allResources.length
                        ? "Prueba con otra palabra, tipo o categoría."
                        : "Lo que el estudio comparta contigo aparecerá aquí."
                    }
                    action={
                      hasFilters ? (
                        <PillButton
                          label="Limpiar filtros"
                          size="sm"
                          variant="secondary"
                          onPress={() => {
                            setQuery("");
                            setSelectedCat("todas");
                            setSelectedKind("todos");
                          }}
                        />
                      ) : undefined
                    }
                  />
                </Widget>
              ) : (
                <View className="gap-2.5">
                  {filteredResources.map((r) => {
                    const meta = RESOURCE_KIND_META[r.kind || "link"] || RESOURCE_KIND_META.file;
                    const host = hostOf(r.url);
                    return (
                      <View
                        key={r.id}
                        className="gap-2.5 rounded-[22px] border border-border bg-surface p-3.5"
                      >
                        <ScalePressable
                          onPress={() => void handleOpenResource(r.url, r.storage_path)}
                          scaleTo={0.98}
                          className="flex-row items-start gap-3"
                        >
                          <View
                            style={{ backgroundColor: hexWithAlpha(meta.color, 0.15) }}
                            className="h-12 w-12 shrink-0 items-center justify-center rounded-2xl"
                          >
                            <PortalIcon name={resourceIcon(r.kind)} size={20} color={meta.color} />
                          </View>

                          <View className="min-w-0 flex-1 gap-1">
                            <View className="flex-row items-start justify-between gap-2">
                              <Text
                                className="min-w-0 flex-1 text-[14.5px] font-semibold leading-[19px] text-foreground"
                                numberOfLines={2}
                              >
                                {r.title}
                              </Text>
                              <View className="rounded-full bg-surface-secondary px-2 py-0.5">
                                <Text className="text-[10.5px] font-semibold text-muted">
                                  {meta.label}
                                </Text>
                              </View>
                            </View>

                            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
                              {[r.category, formatAgo(r.created_at)].filter(Boolean).join(" · ")}
                            </Text>

                            {r.description ? (
                              <Text
                                className="mt-0.5 text-[12.5px] leading-[18px] text-muted"
                                numberOfLines={2}
                              >
                                {r.description}
                              </Text>
                            ) : null}
                          </View>
                        </ScalePressable>

                        <View className="flex-row items-center justify-between gap-2 border-t border-border/70 pt-2.5">
                          {r.url || r.storage_path ? (
                            <ScalePressable
                              onPress={() => void handleOpenResource(r.url, r.storage_path)}
                              scaleTo={0.96}
                              className="flex-row items-center gap-1"
                            >
                              <Text className="text-[12.5px] font-semibold text-accent">
                                {r.storage_path
                                  ? "Descargar archivo"
                                  : host
                                    ? `Abrir en ${host}`
                                    : "Abrir enlace"}
                              </Text>
                              <PortalIcon
                                name={r.storage_path ? "arrow-down-to-line" : "open-outline"}
                                size={13}
                                color={accent}
                              />
                            </ScalePressable>
                          ) : (
                            <View />
                          )}

                          <View className="flex-row items-center gap-1.5">
                            {r.url ? (
                              <ScalePressable
                                onPress={() =>
                                  void Share.share({
                                    title: r.title,
                                    message: `${r.title}\n${r.url}`,
                                  }).catch(() => {})
                                }
                                scaleTo={0.95}
                                hitSlop={6}
                                className="flex-row items-center gap-1 rounded-full bg-surface-secondary px-2.5 py-1"
                              >
                                <PortalIcon
                                  name="arrow-shape-turn-up-right"
                                  size={11.5}
                                  color={muted}
                                />
                                <Text className="text-[11px] font-semibold text-muted">Compartir</Text>
                              </ScalePressable>
                            ) : null}
                            {studio ? (
                              <ScalePressable
                                onPress={() =>
                                  openOverlay({ type: "crear", kind: "resource", resource: r })
                                }
                                scaleTo={0.95}
                                hitSlop={6}
                                className="flex-row items-center gap-1 rounded-full bg-surface-secondary px-2.5 py-1"
                              >
                                <PortalIcon name="pencil" size={11.5} color={muted} />
                                <Text className="text-[11px] font-semibold text-muted">Editar</Text>
                              </ScalePressable>
                            ) : null}
                          </View>
                        </View>
                      </View>
                    );
                  })}
                </View>
              )}
            </>
          ) : null}
        </ScrollView>
      </ScrollShadow>
    </View>
  );
}
