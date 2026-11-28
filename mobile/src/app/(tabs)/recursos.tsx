import { Ionicons } from "@expo/vector-icons";
import { SearchField, Separator, TagGroup, useThemeColor, useToast } from "heroui-native";
import type { ComponentProps, JSX } from "react";
import { useMemo, useState } from "react";
import { Pressable, RefreshControl, ScrollView, Text, View } from "react-native";

import { EmptyCard, PortalHeader, StatusChip, Widget } from "@/components/PortalUI";
import { DOC_STATUS, DOC_TYPE, formatMoney, formatShortDate } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";

type IoniconName = ComponentProps<typeof Ionicons>["name"];

function resourceIcon(kind?: string): IoniconName {
  if (kind === "video") return "play-circle-outline";
  if (kind === "image") return "image-outline";
  if (kind === "doc") return "document-text-outline";
  return "link-outline";
}

export default function RecursosScreen(): JSX.Element {
  const { data, refreshing, refresh, openResourceUrl } = usePortal();
  const { toast } = useToast();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const [query, setQuery] = useState("");
  const [selectedCategory, setSelectedCategory] = useState<string>("Todas");

  const categories = useMemo(() => {
    const set = new Set<string>(["Todas"]);
    for (const r of data?.resources ?? []) {
      if (r.category) set.add(r.category);
    }
    return Array.from(set);
  }, [data?.resources]);

  const filteredResources = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (data?.resources ?? []).filter((r) => {
      if (selectedCategory !== "Todas" && r.category !== selectedCategory) return false;
      if (!q) return true;
      return `${r.title} ${r.description || ""} ${r.category || ""}`.toLowerCase().includes(q);
    });
  }, [data?.resources, query, selectedCategory]);

  async function handleOpen(url?: string | null, storagePath?: string | null): Promise<void> {
    if (!url && !storagePath) {
      toast.show({ label: "Este elemento no tiene enlace público todavía.", variant: "default" });
      return;
    }
    try {
      await openResourceUrl(url, storagePath);
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo abrir el recurso",
        variant: "danger",
      });
    }
  }

  return (
    <View className="flex-1 bg-background">
      <PortalHeader title="Recursos" subtitle="Documentos, archivos y accesos de marca" />

      <ScrollView
        contentContainerStyle={{ padding: 16, paddingBottom: 32, gap: 14 }}
        showsVerticalScrollIndicator={false}
        refreshControl={
          <RefreshControl
            refreshing={refreshing}
            onRefresh={() => void refresh()}
            tintColor={accent}
          />
        }
      >
        {(data?.documents.length ?? 0) > 0 ? (
          <Widget
            title="Facturas y propuestas"
            subtitle={`${data?.documents.length ?? 0} documentos`}
          >
            <View className="gap-3">
              {(data?.documents ?? []).map((doc, idx) => {
                const st = DOC_STATUS[doc.status || "open"] ?? {
                  label: doc.status || "Abierto",
                  color: "default" as const,
                };
                return (
                  <View key={doc.id}>
                    {idx > 0 ? <Separator className="mb-3" /> : null}
                    <Pressable
                      onPress={() => void handleOpen(doc.url)}
                      className="flex-row items-center justify-between gap-3 active:opacity-75"
                    >
                      <View className="min-w-0 flex-1">
                        <Text className="text-sm font-semibold text-foreground" numberOfLines={2}>
                          {doc.title || doc.number || DOC_TYPE[doc.type] || "Documento"}
                        </Text>
                        <Text className="mt-0.5 text-xs text-muted">
                          {[
                            DOC_TYPE[doc.type],
                            doc.number,
                            doc.issue_date ? formatShortDate(doc.issue_date) : null,
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                        </Text>
                      </View>
                      <View className="items-end gap-1">
                        <Text className="text-sm font-bold text-foreground">
                          {formatMoney(doc.total, doc.currency || "USD")}
                        </Text>
                        <StatusChip label={st.label} color={st.color} />
                      </View>
                    </Pressable>
                  </View>
                );
              })}
            </View>
          </Widget>
        ) : null}

        <SearchField value={query} onChange={setQuery}>
          <SearchField.Group>
            <SearchField.SearchIcon />
            <SearchField.Input placeholder="Buscar archivos, guías o enlaces…" />
            <SearchField.ClearButton />
          </SearchField.Group>
        </SearchField>

        {categories.length > 1 ? (
          <ScrollView horizontal showsHorizontalScrollIndicator={false}>
            <TagGroup
              selectionMode="single"
              selectedKeys={new Set([selectedCategory])}
              onSelectionChange={(keys) => {
                const first = Array.from(keys)[0];
                setSelectedCategory(first ? String(first) : "Todas");
              }}
            >
              <TagGroup.List className="flex-row gap-2">
                {categories.map((cat) => (
                  <TagGroup.Item key={cat} id={cat}>
                    <TagGroup.ItemLabel>{cat}</TagGroup.ItemLabel>
                  </TagGroup.Item>
                ))}
              </TagGroup.List>
            </TagGroup>
          </ScrollView>
        ) : null}

        <Widget
          title="Biblioteca de recursos"
          subtitle={`${filteredResources.length} disponibles`}
        >
          {filteredResources.length === 0 ? (
            <EmptyCard
              icon="folder-open-outline"
              title="No hay recursos que coincidan"
              description="Prueba otro filtro o vuelve cuando el estudio comparta nuevos entregables."
            />
          ) : (
            <View className="gap-3">
              {filteredResources.map((res, idx) => (
                <View key={res.id}>
                  {idx > 0 ? <Separator className="mb-3" /> : null}
                  <Pressable
                    onPress={() => void handleOpen(res.url, res.storage_path)}
                    className="flex-row items-center gap-3 active:opacity-75"
                  >
                    <View className="h-10 w-10 items-center justify-center rounded-2xl bg-surface-secondary">
                      <Ionicons name={resourceIcon(res.kind)} size={20} color={accent} />
                    </View>
                    <View className="min-w-0 flex-1">
                      <Text className="text-sm font-semibold text-foreground" numberOfLines={1}>
                        {res.title}
                      </Text>
                      {res.description ? (
                        <Text className="mt-0.5 text-xs text-muted" numberOfLines={2}>
                          {res.description}
                        </Text>
                      ) : null}
                      {res.category ? (
                        <View className="mt-1.5 flex-row">
                          <StatusChip label={res.category} color="default" />
                        </View>
                      ) : null}
                    </View>
                    <Ionicons name="open-outline" size={16} color={muted} />
                  </Pressable>
                </View>
              ))}
            </View>
          )}
        </Widget>
      </ScrollView>
    </View>
  );
}
