// Una página de Negocio a pantalla completa: se lee con sus enlaces vivos y se
// edita por bloques (texto, títulos, listas, pendientes, citas, destacados,
// código, separadores y enlaces). Se guarda sola mientras escribes.

import * as WebBrowser from "expo-web-browser";
import { useLocalSearchParams, useRouter } from "expo-router";
import { ScrollShadow, Separator, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { KeyboardAvoidingView, Platform, ScrollView, Share, Text, TextInput, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { HojaPresence } from "@/components/HojaPresence";
import { NgList, NgRow, NgSyncChip, NgUiProvider } from "@/components/negocio/NegocioKit";
import type { NgSheet } from "@/components/negocio/NegocioKit";
import { LinkPickerHoja, PageTemplateHoja } from "@/components/negocio/NegocioPages";
import { NgPanelImage, PageBlockView } from "@/components/negocio/NegocioRich";
import type { RichHandlers } from "@/components/negocio/NegocioRich";
import { NegocioSheetHost } from "@/components/negocio/NegocioSheets";
import {
  ChipGroup,
  DropdownSelect,
  EmptyCard,
  Hoja,
  PillButton,
  PortalIcon,
  ScalePressable,
  Segment,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import { formatAgo } from "@/lib/format";
import { nowIso, projectCode, taskKey } from "@/lib/negocio-calc";
import {
  EDITABLE_KINDS,
  PAGE_KINDS,
  TEXTUAL_KINDS,
  ancestors,
  applyShortcut,
  backlinks,
  childrenOf,
  linkTarget,
  pageBlock,
  pageBlocks,
  pageFamily,
  pageTitle,
  renamePageRefs,
  toMarkdown,
  todoProgress,
} from "@/lib/negocio-pages";
import type { PageBlock, PageBlockKind } from "@/lib/negocio-pages";
import { chooseSource, fileUrl, pickPhoto } from "@/lib/negocio-media";
import { NEGOCIO_ORIGIN, useNegocio } from "@/lib/negocio-store";
import type { NgPage } from "@/lib/negocio-types";
import { hapticSuccess, hapticTap } from "@/lib/portal-store";
import { useToast } from "@/components/PortalToast";

const PAGE_BYTES = 140_000;

const INPUT_STYLE: Record<string, { size: number; line: number; weight: "400" | "600" | "700"; italic?: boolean; mono?: boolean }> = {
  h1: { size: 23, line: 30, weight: "700" },
  h2: { size: 19, line: 25, weight: "700" },
  h3: { size: 16, line: 22, weight: "600" },
  quote: { size: 15, line: 22, weight: "400", italic: true },
  code: { size: 13, line: 19, weight: "400", mono: true },
};

const QUICK_ADD: { kind: PageBlockKind; label: string }[] = [
  { kind: "p", label: "Texto" },
  { kind: "h2", label: "Subtítulo" },
  { kind: "bullet", label: "Lista" },
  { kind: "todo", label: "Pendiente" },
  { kind: "quote", label: "Cita" },
  { kind: "callout", label: "Destacado" },
  { kind: "divider", label: "Separador" },
  { kind: "link", label: "Enlace" },
  { kind: "image", label: "Imagen" },
];

export default function PaginaScreen(): JSX.Element {
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const params = useLocalSearchParams<{ id?: string }>();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const background = useThemeColor("background");
  const { data, put, remove, available, uploadFile } = useNegocio();
  const [uploading, setUploading] = useState(false);

  const stored = data?.pages.find((p) => p.id === params.id) || null;

  // Copia local que se edita; se adopta lo del servidor mientras no haya cambios sin guardar.
  const [draft, setDraft] = useState<NgPage | null>(stored);
  const [lastStored, setLastStored] = useState<NgPage | null>(stored);
  const [savedTitle, setSavedTitle] = useState(stored?.title || "");
  const [dirty, setDirty] = useState(false);
  if (stored && stored !== lastStored && !dirty) {
    setLastStored(stored);
    setDraft(stored);
    setSavedTitle(stored.title || "");
  }

  const [mode, setMode] = useState<"read" | "edit">(() =>
    stored && pageBlocks(stored).some((b) => (b.text || "").trim() || b.kind === "link" || b.kind === "image") ? "read" : "edit",
  );
  const [sheet, setSheet] = useState<NgSheet | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [blockMenu, setBlockMenu] = useState<string | null>(null);
  const [linkPicker, setLinkPicker] = useState(false);
  const [newChild, setNewChild] = useState<{ title?: string } | null>(null);
  const [focusId, setFocusId] = useState<string | null>(null);

  // ── Guardado ──

  const draftRef = useRef<NgPage | null>(draft);
  const dirtyRef = useRef(false);
  const savedTitleRef = useRef(savedTitle);
  useLayoutEffect(() => {
    draftRef.current = draft;
    dirtyRef.current = dirty;
    savedTitleRef.current = savedTitle;
  }, [draft, dirty, savedTitle]);

  const dataRef = useRef(data);
  useLayoutEffect(() => {
    dataRef.current = data;
  }, [data]);

  const persistRef = useRef<() => void>(() => {});
  useLayoutEffect(() => {
    persistRef.current = () => {
      const page = draftRef.current;
      const current = dataRef.current;
      if (!page || !dirtyRef.current || !current) return;
      const next = { ...page, updatedAt: nowIso() };
      if (JSON.stringify(next).length > PAGE_BYTES) {
        toast.show({ label: "La página es demasiado larga para guardarla: pártela en subpáginas.", variant: "danger" });
        return;
      }
      // Renombrarla mantiene los [[enlaces]] que la nombran en otras páginas.
      const before = savedTitleRef.current;
      if ((page.title || "").trim() && before.trim() && before.trim() !== (page.title || "").trim()) {
        for (const other of renamePageRefs(current, before, page.title || "")) {
          if (other.id !== page.id) put("pages", other);
        }
      }
      put("pages", next);
      dirtyRef.current = false;
      setDirty(false);
      setSavedTitle(page.title || "");
    };
  }, [put, toast]);

  useEffect(() => {
    if (!dirty) return;
    const t = setTimeout(() => persistRef.current(), 800);
    return () => clearTimeout(t);
  }, [draft, dirty]);

  // Al salir (botón, gesto o Atrás) se guarda lo pendiente.
  useEffect(() => () => persistRef.current(), []);

  const change = (next: NgPage) => {
    setDraft(next);
    setDirty(true);
  };

  const blocks = draft ? pageBlocks(draft) : [];
  const setBlocks = (next: PageBlock[]) => {
    if (draft) change({ ...draft, blocks: next });
  };
  const patchBlock = (id: string, patch: Partial<PageBlock>) =>
    setBlocks(blocks.map((b) => (b.id === id ? { ...b, ...patch } : b)));

  const onBlockText = (b: PageBlock, text: string) => {
    const sc = applyShortcut(text);
    // Si se escribió muy rápido tras el atajo, el prefijo puede seguir ahí: se quita.
    if (sc && sc.kind === b.kind && sc.kind !== "divider") {
      patchBlock(b.id, { text: sc.text });
      return;
    }
    if (b.kind === "p" || b.kind === "bullet" || b.kind === "number") {
      if (sc && sc.kind !== b.kind) {
        if (sc.kind === "divider") {
          setBlocks(blocks.map((x) => (x.id === b.id ? { ...x, kind: "divider", text: "" } : x)));
          return;
        }
        patchBlock(b.id, { kind: sc.kind, text: sc.text });
        return;
      }
    }
    patchBlock(b.id, { text });
  };

  const addBlock = (kind: PageBlockKind, afterId?: string, extra: Partial<PageBlock> = {}) => {
    const nb = pageBlock(kind, "", extra);
    const at = afterId ? blocks.findIndex((b) => b.id === afterId) : -1;
    const next = at >= 0 ? [...blocks.slice(0, at + 1), nb, ...blocks.slice(at + 1)] : [...blocks, nb];
    setBlocks(next);
    if (TEXTUAL_KINDS.has(kind)) setFocusId(nb.id);
    void hapticTap();
  };

  // Tras subir una foto la página puede haber cambiado: se aplica sobre la versión más nueva.
  const applyBlocks = (fn: (list: PageBlock[]) => PageBlock[]) => {
    setDraft((prev) => (prev ? { ...prev, blocks: fn(pageBlocks(prev)) } : prev));
    setDirty(true);
  };

  async function addImage(replaceId?: string): Promise<void> {
    const src = await chooseSource(replaceId ? "Cambiar la imagen" : "Añadir una imagen");
    if (!src) return;
    try {
      const photo = await pickPhoto(src);
      if (!photo) return;
      setUploading(true);
      const up = await uploadFile(photo);
      const url = up.localUri || fileUrl(up.id);
      if (replaceId) applyBlocks((list) => list.map((b) => (b.id === replaceId ? { ...b, url } : b)));
      else applyBlocks((list) => [...list, pageBlock("image", "", { url })]);
      void hapticSuccess();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo subir la imagen.", variant: "danger" });
    } finally {
      setUploading(false);
    }
  }

  const moveBlock = (id: string, dir: -1 | 1) => {
    const i = blocks.findIndex((b) => b.id === id);
    const j = i + dir;
    if (i < 0 || j < 0 || j >= blocks.length) return;
    const next = blocks.slice();
    [next[i], next[j]] = [next[j], next[i]];
    setBlocks(next);
  };

  const toggleTodo = (id: string) => {
    const b = blocks.find((x) => x.id === id);
    if (b) patchBlock(id, { checked: !b.checked });
  };

  const handlers: RichHandlers = {
    onTask: (id) => setSheet({ kind: "task", id }),
    onDoc: (id) => setSheet({ kind: "doc", id }),
    onPage: (id) => {
      persistRef.current();
      router.push({ pathname: "/pagina", params: { id } });
    },
    onCreatePage: (title) => setNewChild({ title }),
  };

  const ui = useMemo(
    () => ({
      open: (next: NgSheet) => setSheet(next),
      close: () => setSheet(null),
      goSection: (s: string) => router.push({ pathname: "/negocio", params: { s } }),
    }),
    [router],
  );

  const goBack = () => {
    void hapticTap();
    persistRef.current();
    if (router.canGoBack()) router.back();
    else router.replace("/negocio");
  };

  // ── Sin datos, sin permiso o sin página ──

  if (!available || !data || !draft) {
    return (
      <View style={{ paddingTop: insets.top + 12 }} className="flex-1 gap-4 bg-background px-3.5">
        <ScalePressable
          onPress={goBack}
          scaleTo={0.92}
          accessibilityLabel="Volver"
          className="h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary"
        >
          <PortalIcon name="chevron-left" size={17} color={fg} />
        </ScalePressable>
        <Widget>
          <EmptyCard
            icon="square-article"
            title={!available ? "Las páginas son del estudio" : "Esa página ya no existe"}
            description={!available ? "Entra con una cuenta del equipo para verlas." : "Puede que se haya borrado desde el panel web o desde otro dispositivo."}
          />
        </Widget>
      </View>
    );
  }

  const crumbs = ancestors(data, draft);
  const kids = childrenOf(data, draft.id);
  const mentions = backlinks(data, "page", draft.id);
  const todo = todoProgress(draft);
  const project = draft.projectId ? data.projects.find((p) => p.id === draft.projectId) : null;
  const menuBlock = blockMenu ? blocks.find((b) => b.id === blockMenu) || null : null;
  // Número de cada elemento de lista numerada (se reinicia al cortarse la lista).
  const numberIndexes: number[] = [];
  let run = 0;
  for (const b of blocks) {
    run = b.kind === "number" ? run + 1 : 0;
    numberIndexes.push(run);
  }

  return (
    <NgUiProvider value={ui}>
      <KeyboardAvoidingView behavior={Platform.OS === "ios" ? "padding" : "height"} className="flex-1 bg-background">
        <ScrollShadow size={30} color={background} className="flex-1">
          <ScrollView
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
            contentContainerStyle={{ paddingTop: insets.top + 10, paddingBottom: insets.bottom + 60, paddingHorizontal: 16, gap: 14 }}
          >
            {/* Cabecera */}
            <View className="flex-row items-center gap-2.5">
              <ScalePressable
                onPress={goBack}
                scaleTo={0.92}
                accessibilityLabel="Volver"
                className="h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary"
              >
                <PortalIcon name="chevron-left" size={17} color={fg} />
              </ScalePressable>
              <View className="min-w-0 flex-1 flex-row flex-wrap items-center">
                <Text className="text-[12px] font-semibold text-muted" onPress={() => router.push({ pathname: "/negocio", params: { s: "paginas" } })}>
                  Páginas
                </Text>
                {crumbs.map((c) => (
                  <Text
                    key={c.id}
                    className="text-[12px] font-semibold text-muted"
                    numberOfLines={1}
                    onPress={() => handlers.onPage(c.id)}
                  >
                    {"  /  "}
                    {pageTitle(c)}
                  </Text>
                ))}
              </View>
              <ScalePressable
                onPress={() => {
                  void hapticTap();
                  setMenuOpen(true);
                }}
                scaleTo={0.92}
                accessibilityLabel="Opciones de la página"
                className="h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary"
              >
                <PortalIcon name="ellipsis" size={17} color={fg} />
              </ScalePressable>
            </View>

            {/* Título y datos */}
            {mode === "edit" ? (
              <TextInput
                value={draft.title || ""}
                onChangeText={(v) => change({ ...draft, title: v })}
                placeholder="Sin título"
                placeholderTextColor={hexWithAlpha(muted, 0.7)}
                multiline
                maxLength={200}
                accessibilityLabel="Título de la página"
                style={{ color: fg, fontSize: 28, lineHeight: 34, fontWeight: "700", padding: 0 }}
              />
            ) : (
              <Text className="text-[28px] font-bold leading-[34px] tracking-tight text-foreground">{pageTitle(draft)}</Text>
            )}

            <View className="flex-row flex-wrap items-center gap-2">
              <NgSyncChip />
              {project ? (
                <View className="rounded-full border border-border bg-surface-secondary px-2.5 py-1">
                  <Text className="text-[11px] font-semibold text-foreground">{`${projectCode(project)} · ${project.name}`}</Text>
                </View>
              ) : null}
              {todo.total ? (
                <Text className="text-[11.5px] font-semibold text-muted">{`${todo.done}/${todo.total} pendientes hechos`}</Text>
              ) : null}
              <Text className="text-[11.5px] text-muted">
                {dirty ? "Guardando…" : draft.updatedAt ? `Editada ${formatAgo(draft.updatedAt)}` : "Nueva"}
              </Text>
            </View>

            <Segment
              items={[
                { id: "read", label: "Leer" },
                { id: "edit", label: "Editar" },
              ]}
              value={mode}
              onChange={(v) => {
                if (v === "read") persistRef.current();
                setMode(v as "read" | "edit");
              }}
            />

            {/* Bloques */}
            {mode === "read" ? (
              <Animated.View entering={FadeIn.duration(160)} className="gap-2.5">
                {blocks.map((b, i) => (
                  <PageBlockView
                    key={b.id}
                    block={b}
                    index={i}
                    numberIndex={numberIndexes[i]}
                    data={data}
                    handlers={handlers}
                    onToggle={toggleTodo}
                  />
                ))}
                {!blocks.some((b) => (b.text || "").trim() || b.kind === "link" || b.kind === "image" || b.kind === "divider") ? (
                  <EmptyCard
                    icon="pencil"
                    title="Página en blanco"
                    description="Pasa a Editar para escribir. Una clave como WEB-3 o un número como FAC-2026-0001 se convierten en enlaces."
                    action={<PillButton label="Empezar a escribir" icon="pencil" size="sm" onPress={() => setMode("edit")} />}
                  />
                ) : null}
              </Animated.View>
            ) : (
              <Animated.View entering={FadeIn.duration(160)} className="gap-1.5">
                {blocks.map((b, bi) => {
                  const meta = PAGE_KINDS[b.kind] || PAGE_KINDS.p;
                  const st = INPUT_STYLE[b.kind] || { size: 15, line: 22, weight: "400" as const };
                  const menuButton = (
                    <ScalePressable
                      onPress={() => {
                        void hapticTap();
                        setBlockMenu(b.id);
                      }}
                      scaleTo={0.9}
                      hitSlop={6}
                      accessibilityLabel={`Bloque ${meta.label}: opciones`}
                      className="mt-1 h-7 w-7 items-center justify-center rounded-lg bg-surface-secondary"
                    >
                      <PortalIcon name={meta.icon} size={13} color={muted} />
                    </ScalePressable>
                  );
                  if (b.kind === "divider") {
                    return (
                      <View key={b.id} className="flex-row items-center gap-2 py-1">
                        {menuButton}
                        <Separator className="flex-1" />
                      </View>
                    );
                  }
                  if (b.kind === "image") {
                    return (
                      <View key={b.id} className="flex-row items-start gap-2">
                        {menuButton}
                        <View className="min-w-0 flex-1 gap-1.5">
                          <NgPanelImage url={b.url ? String(b.url) : null} label="Imagen de la página" />
                          <TextInput
                            value={b.text || ""}
                            onChangeText={(v) => patchBlock(b.id, { text: v })}
                            placeholder="Pie de foto (opcional)"
                            placeholderTextColor={hexWithAlpha(muted, 0.65)}
                            accessibilityLabel="Pie de foto"
                            style={{ color: fg, fontSize: 12.5, textAlign: "center", paddingVertical: 2 }}
                          />
                        </View>
                      </View>
                    );
                  }
                  if (b.kind === "link") {
                    const target = linkTarget(data, b);
                    return (
                      <View key={b.id} className="flex-row items-start gap-2">
                        {menuButton}
                        <View className="min-w-0 flex-1 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5">
                          <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
                            {target
                              ? target.kind === "page"
                                ? target.label.slice(2, -2)
                                : target.label
                              : "Enlace a algo que ya no existe"}
                          </Text>
                          <Text className="text-[11px] text-muted">{target?.sub || ""}</Text>
                        </View>
                      </View>
                    );
                  }
                  return (
                    <View key={b.id} className="flex-row items-start gap-2">
                      {menuButton}
                      {b.kind === "todo" ? (
                        <ScalePressable
                          onPress={() => toggleTodo(b.id)}
                          scaleTo={0.88}
                          hitSlop={6}
                          accessibilityLabel={b.checked ? "Marcar pendiente" : "Marcar hecho"}
                          style={b.checked ? { backgroundColor: accent, borderColor: accent } : undefined}
                          className="mt-[7px] h-[20px] w-[20px] items-center justify-center rounded-md border-2 border-border"
                        >
                          {b.checked ? <PortalIcon name="check" size={11} color="#fff" /> : null}
                        </ScalePressable>
                      ) : b.kind === "bullet" ? (
                        <Text className="mt-[5px] text-[15px] text-muted">•</Text>
                      ) : b.kind === "number" ? (
                        <Text className="mt-[5px] text-[14px] font-semibold text-muted">{`${numberIndexes[bi]}.`}</Text>
                      ) : null}
                      <TextInput
                        value={b.text || ""}
                        onChangeText={(v) => onBlockText(b, v)}
                        placeholder={meta.placeholder}
                        placeholderTextColor={hexWithAlpha(muted, 0.65)}
                        multiline
                        autoFocus={focusId === b.id}
                        onFocus={() => {
                          if (focusId === b.id) setFocusId(null);
                        }}
                        accessibilityLabel={`${meta.label}`}
                        style={{
                          flex: 1,
                          color: b.kind === "todo" && b.checked ? muted : fg,
                          fontSize: st.size,
                          lineHeight: st.line,
                          fontWeight: st.weight,
                          fontStyle: st.italic ? "italic" : "normal",
                          fontFamily: st.mono ? "monospace" : undefined,
                          textDecorationLine: b.kind === "todo" && b.checked ? "line-through" : "none",
                          paddingVertical: 4,
                          paddingHorizontal: b.kind === "callout" || b.kind === "code" ? 10 : 0,
                          borderRadius: 12,
                          backgroundColor:
                            b.kind === "callout"
                              ? hexWithAlpha(accent, 0.08)
                              : b.kind === "code"
                                ? hexWithAlpha(muted, 0.12)
                                : "transparent",
                          borderLeftWidth: b.kind === "quote" ? 3 : 0,
                          borderLeftColor: hexWithAlpha(fg, 0.35),
                          paddingLeft: b.kind === "quote" ? 10 : b.kind === "callout" || b.kind === "code" ? 10 : 0,
                        }}
                      />
                    </View>
                  );
                })}

                <View className="mt-2 gap-2 rounded-[20px] border border-dashed border-border p-3">
                  <Text className="text-[10.5px] font-semibold uppercase tracking-[0.7px] text-muted">Añadir bloque</Text>
                  <View className="flex-row flex-wrap gap-1.5">
                    {QUICK_ADD.map((q) => (
                      <ScalePressable
                        key={q.kind}
                        disabled={q.kind === "image" && uploading}
                        onPress={() =>
                          q.kind === "link"
                            ? setLinkPicker(true)
                            : q.kind === "image"
                              ? void addImage()
                              : addBlock(q.kind as PageBlockKind)
                        }
                        scaleTo={0.95}
                        className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface-secondary px-3 py-1.5"
                      >
                        <PortalIcon name={(PAGE_KINDS[q.kind] || PAGE_KINDS.p).icon} size={12} color={muted} />
                        <Text className="text-[12px] font-semibold text-foreground">{q.label}</Text>
                      </ScalePressable>
                    ))}
                  </View>
                  {uploading ? (
                    <View className="flex-row items-center gap-2">
                      <Spinner size="sm" color={accent} />
                      <Text className="text-[12px] text-muted">Subiendo imagen…</Text>
                    </View>
                  ) : null}
                  <Text className="text-[11px] leading-[16px] text-muted">
                    Atajos: empieza con #, ##, -, 1., [], {">"} o ``` y el bloque cambia solo. Escribe WEB-3, FAC-2026-0001 o [[otra página]] para enlazar.
                  </Text>
                </View>
              </Animated.View>
            )}

            {/* Subpáginas */}
            <View className="gap-2 pt-2">
              <View className="flex-row items-center justify-between px-1">
                <Text className="text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{`Subpáginas · ${kids.length}`}</Text>
                <PillButton label="Nueva" icon="plus" size="sm" variant="ghost" onPress={() => setNewChild({})} />
              </View>
              {kids.length ? (
                <NgList>
                  {kids.map((k) => (
                    <NgRow key={k.id} icon="square-article" title={pageTitle(k)} description={k.updatedAt ? `Editada ${formatAgo(k.updatedAt)}` : undefined} onPress={() => handlers.onPage(k.id)} />
                  ))}
                </NgList>
              ) : null}
            </View>

            {/* Menciones */}
            {mentions.length ? (
              <View className="gap-2">
                <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">{`Mencionada en · ${mentions.length}`}</Text>
                <NgList>
                  {mentions.slice(0, 20).map((m) =>
                    m.kind === "page" ? (
                      <NgRow key={`p-${m.item.id}`} icon="square-article" title={pageTitle(m.item as NgPage)} description="Página" onPress={() => handlers.onPage(m.item.id)} />
                    ) : (
                      <NgRow
                        key={`t-${m.item.id}`}
                        icon="square-check"
                        title={(m.item as { title?: string }).title || "Tarea"}
                        description={taskKey(m.item as never, data) || "Tarea"}
                        onPress={() => handlers.onTask(m.item.id)}
                      />
                    ),
                  )}
                </NgList>
              </View>
            ) : null}
          </ScrollView>
        </ScrollShadow>

        <NegocioSheetHost sheet={sheet} />

        {/* Opciones de un bloque */}
        <HojaPresence presenceKey={menuBlock ? `block-${menuBlock.id}` : null}>
        {menuBlock ? (
          <Hoja open onClose={() => setBlockMenu(null)} eyebrow="Bloque" title={(PAGE_KINDS[menuBlock.kind] || PAGE_KINDS.p).label}>
            {TEXTUAL_KINDS.has(String(menuBlock.kind)) ? (
              <ChipGroup
                label="Convertir en"
                options={EDITABLE_KINDS.filter((k) => k !== "divider").map((k) => ({ id: k, label: PAGE_KINDS[k].label, icon: PAGE_KINDS[k].icon }))}
                value={String(menuBlock.kind)}
                onChange={(v) => {
                  patchBlock(menuBlock.id, { kind: String(v) });
                  setBlockMenu(null);
                }}
              />
            ) : null}
            <NgList>
              {[
                ...(menuBlock.kind === "image"
                  ? [
                      <NgRow
                        key="photo"
                        icon="camera"
                        title="Cambiar la imagen"
                        onPress={() => {
                          const target = menuBlock.id;
                          setBlockMenu(null);
                          void addImage(target);
                        }}
                      />,
                    ]
                  : []),
                <NgRow key="up" icon="arrow-up" title="Subir" onPress={() => moveBlock(menuBlock.id, -1)} />,
                <NgRow key="down" icon="arrow-down" title="Bajar" onPress={() => moveBlock(menuBlock.id, 1)} />,
                <NgRow
                  key="below"
                  icon="plus"
                  title="Añadir texto debajo"
                  onPress={() => {
                    addBlock("p", menuBlock.id);
                    setBlockMenu(null);
                  }}
                />,
                <NgRow
                  key="dup"
                  icon="copy"
                  title="Duplicar"
                  onPress={() => {
                    const i = blocks.findIndex((b) => b.id === menuBlock.id);
                    const copy = { ...menuBlock, id: pageBlock("p").id };
                    setBlocks([...blocks.slice(0, i + 1), copy, ...blocks.slice(i + 1)]);
                    setBlockMenu(null);
                  }}
                />,
                <NgRow
                  key="del"
                  icon="trash-bin"
                  color="#ff3b30"
                  title="Eliminar bloque"
                  onPress={() => {
                    const rest = blocks.filter((b) => b.id !== menuBlock.id);
                    setBlocks(rest.length ? rest : [pageBlock("p")]);
                    setBlockMenu(null);
                  }}
                />,
              ]}
            </NgList>
          </Hoja>
        ) : null}
        </HojaPresence>

        {/* Opciones de la página */}
        <HojaPresence presenceKey={menuOpen ? "menu" : null}>
        {menuOpen ? (
          <Hoja open onClose={() => setMenuOpen(false)} eyebrow="Página" title={pageTitle(draft)}>
            <DropdownSelect
              label="Proyecto"
              placeholder="Sin proyecto"
              options={data.projects.map((p) => ({ id: p.id, label: p.name, description: projectCode(p) }))}
              value={draft.projectId || ""}
              allowEmpty
              emptyLabel="Sin proyecto"
              onChange={(pid) => {
                const p = data.projects.find((x) => x.id === pid);
                change({ ...draft, projectId: pid, customerId: (draft.customerId as string) || p?.customerId || "" });
              }}
            />
            <NgList>
              {[
                <NgRow
                  key="share"
                  icon="arrow-shape-turn-up-right"
                  title="Compartir como texto"
                  description="Markdown con títulos, listas y pendientes"
                  onPress={() => void Share.share({ message: toMarkdown(draft, data, NEGOCIO_ORIGIN) })}
                />,
                <NgRow
                  key="child"
                  icon="plus"
                  title="Nueva subpágina"
                  onPress={() => {
                    setMenuOpen(false);
                    setNewChild({});
                  }}
                />,
                <NgRow
                  key="web"
                  icon="arrow-up-right-from-square"
                  title="Abrir en el panel web"
                  description="Portadas, iconos e imágenes"
                  onPress={() => void WebBrowser.openBrowserAsync(`${NEGOCIO_ORIGIN}/admin/negocio/#/paginas/${draft.id}`)}
                />,
                <NgRow
                  key="delete"
                  icon="trash-bin"
                  color="#ff3b30"
                  title="Eliminar página"
                  description={kids.length ? `También sus ${pageFamily(data, draft).length - 1} subpáginas` : undefined}
                  onPress={() =>
                    confirmAction({
                      title: "Eliminar página",
                      message: kids.length
                        ? `Se borran «${pageTitle(draft)}» y todo lo que cuelga de ella. No se puede deshacer.`
                        : `Se borra «${pageTitle(draft)}». No se puede deshacer.`,
                      onConfirm: () => {
                        for (const p of pageFamily(data, draft)) remove("pages", p.id);
                        dirtyRef.current = false;
                        setMenuOpen(false);
                        void hapticSuccess();
                        if (router.canGoBack()) router.back();
                        else router.replace("/negocio");
                      },
                    })
                  }
                />,
              ]}
            </NgList>
          </Hoja>
        ) : null}
        </HojaPresence>

        {linkPicker ? (
          <LinkPickerHoja
            excludePageId={draft.id}
            onClose={() => setLinkPicker(false)}
            onPick={(pick) => {
              setLinkPicker(false);
              setBlocks([...blocks, pageBlock("link" as PageBlockKind, "", { target: pick.target, ref: pick.id })]);
            }}
          />
        ) : null}

        {newChild ? (
          <PageTemplateHoja
            parentId={newChild.title ? "" : draft.id}
            projectId={draft.projectId || ""}
            title={newChild.title || ""}
            onClose={() => setNewChild(null)}
            onCreated={(page) => {
              setNewChild(null);
              persistRef.current();
              router.push({ pathname: "/pagina", params: { id: page.id } });
            }}
          />
        ) : null}
      </KeyboardAvoidingView>
    </NgUiProvider>
  );
}
