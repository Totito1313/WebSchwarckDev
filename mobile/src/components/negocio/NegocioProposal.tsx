// Propuestas por bloques: vista previa en la hoja del documento, editor con
// plantillas y biblioteca, y selector de plantilla al crear una propuesta.

import { Separator, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useState } from "react";

import { Text, View } from "react-native";

import {
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  PillButton,
  PortalIcon,
  ScalePressable,
  confirmAction,
} from "@/components/PortalUI";
import { HojaPresence } from "@/components/HojaPresence";
import { docTotals, ngMoney, ngUid } from "@/lib/negocio-calc";
import {
  ITEM_FIELDS,
  PROPOSAL_BLOCKS,
  PROPOSAL_TEMPLATES,
  applyProposalTemplate,
  blockHasContent,
  blockLibrary,
  newItem,
  proposalBlock,
  proposalBlocks,
} from "@/lib/negocio-proposals";
import type { ProposalBlock, ProposalItem } from "@/lib/negocio-proposals";
import { chooseSource, fileUrlOf, pickPhoto } from "@/lib/negocio-media";
import { useNegocio } from "@/lib/negocio-store";
import type { NgDoc } from "@/lib/negocio-types";
import { hapticSuccess } from "@/lib/portal-store";

import { NgList, NgRow, useNgUi } from "./NegocioKit";
import { NgPanelImage } from "./NegocioRich";
import { useToast } from "@/components/PortalToast";

const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

function itemSummary(kind: string, it: ProposalItem): { title: string; sub: string } {
  if (kind === "team")
    return { title: it.name || "Sin nombre", sub: [it.role, it.text].filter(Boolean).join(" · ") };
  if (kind === "testimonials")
    return {
      title: it.quote ? `«${it.quote}»` : "Sin testimonio",
      sub: [it.name, it.role].filter(Boolean).join(" · "),
    };
  if (kind === "timeline")
    return {
      title: [it.when, it.title].filter(Boolean).join(" · ") || "Sin fase",
      sub: it.text || "",
    };
  return { title: it.title || "Sin título", sub: it.text || "" };
}

/** Lo que verá el cliente, en corto, dentro de la hoja del documento. */
export function ProposalPreview({
  doc,
  onEdit,
  locked,
}: {
  doc: NgDoc;
  onEdit: () => void;
  locked: boolean;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const blocks = proposalBlocks(doc).filter(blockHasContent);
  const cur = doc.currency || "USD";
  return (
    <FormCard
      title={`Contenido · ${blocks.length} bloque${blocks.length === 1 ? "" : "s"}`}
      icon="square-article"
      badge={locked ? <Text className="text-[11px] text-muted">Firmada</Text> : undefined}
    >
      {blocks.length === 0 ? (
        <Text className="text-[12.5px] text-muted">
          Aún no tiene bloques: ponle una plantilla o escríbelos.
        </Text>
      ) : (
        blocks.slice(0, 8).map((b, i) => {
          const meta = PROPOSAL_BLOCKS[b.kind] || PROPOSAL_BLOCKS.text;
          return (
            <View key={b.id} className="gap-1">
              {i > 0 ? <Separator className="mb-1.5" /> : null}
              <View className="flex-row items-center gap-2">
                <PortalIcon name={meta.icon} size={13} color={accent} />
                <Text className="text-[13px] font-bold text-foreground" numberOfLines={1}>
                  {b.title || meta.label}
                </Text>
              </View>
              {b.kind === "pricing" ? (
                <Text className="text-[12px] text-muted">
                  {`${(doc.items || []).length} concepto${(doc.items || []).length === 1 ? "" : "s"} · total ${ngMoney(docTotals(doc).total, cur)}`}
                </Text>
              ) : b.body ? (
                <Text className="text-[12px] leading-[17px] text-muted" numberOfLines={3}>
                  {b.body}
                </Text>
              ) : (b.items || []).length ? (
                <Text className="text-[12px] leading-[17px] text-muted" numberOfLines={2}>
                  {(b.items || [])
                    .map((it) => itemSummary(String(b.kind), it).title)
                    .filter(Boolean)
                    .join(" · ")}
                </Text>
              ) : b.caption ? (
                <Text className="text-[12px] text-muted">{b.caption}</Text>
              ) : null}
            </View>
          );
        })
      )}
      {!locked ? (
        <PillButton
          label={blocks.length ? "Editar bloques" : "Escribir la propuesta"}
          icon="pencil"
          size="sm"
          variant="secondary"
          onPress={onEdit}
        />
      ) : null}
    </FormCard>
  );
}

function BlockTools({
  index,
  count,
  onMove,
  onRemove,
  onSave,
}: {
  index: number;
  count: number;
  onMove: (dir: -1 | 1) => void;
  onRemove: () => void;
  /** Guardar el bloque en la biblioteca (no existe para el bloque de precio). */
  onSave?: () => void;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const danger = useThemeColor("danger");
  const btn = "h-7 w-7 items-center justify-center rounded-full bg-surface";
  return (
    <View className="flex-row items-center gap-1">
      {onSave ? (
        <ScalePressable
          onPress={onSave}
          scaleTo={0.9}
          hitSlop={4}
          accessibilityLabel="Guardar en la biblioteca"
          className={btn}
        >
          <PortalIcon name="bookmark" size={12} color={muted} />
        </ScalePressable>
      ) : null}
      <ScalePressable
        onPress={() => onMove(-1)}
        disabled={index === 0}
        scaleTo={0.9}
        hitSlop={4}
        accessibilityLabel="Subir bloque"
        className={`${btn} ${index === 0 ? "opacity-35" : ""}`}
      >
        <PortalIcon name="arrow-up" size={12} color={muted} />
      </ScalePressable>
      <ScalePressable
        onPress={() => onMove(1)}
        disabled={index === count - 1}
        scaleTo={0.9}
        hitSlop={4}
        accessibilityLabel="Bajar bloque"
        className={`${btn} ${index === count - 1 ? "opacity-35" : ""}`}
      >
        <PortalIcon name="arrow-down" size={12} color={muted} />
      </ScalePressable>
      <ScalePressable
        onPress={onRemove}
        scaleTo={0.9}
        hitSlop={4}
        accessibilityLabel="Quitar bloque"
        className={btn}
      >
        <PortalIcon name="trash-bin" size={12} color={danger} />
      </ScalePressable>
    </View>
  );
}

/**
 * Editor de los bloques de una propuesta: textos e ítems de cada bloque, subir y
 * bajar, quitar, añadir (de los tipos o de tu biblioteca) y guardar un bloque en
 * la biblioteca para reutilizarlo, igual que en el panel web.
 */
export function ProposalBlocksEditor({
  blocks,
  setBlocks,
  locked = false,
  pricingNote,
}: {
  blocks: ProposalBlock[];
  /** Como setState: recibe el cambio sobre la versión más reciente. */
  setBlocks: (update: (prev: ProposalBlock[]) => ProposalBlock[]) => void;
  locked?: boolean;
  /** Qué ve el cliente en el bloque de precio. */
  pricingNote?: string;
}): JSX.Element {
  const { data, uploadFile, putSettings } = useNegocio();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const [addOpen, setAddOpen] = useState(false);
  const [uploadingFor, setUploadingFor] = useState<string | null>(null);

  const patch = (bid: string, p: Partial<ProposalBlock>) =>
    setBlocks((prev) => prev.map((b) => (b.id === bid ? { ...b, ...p } : b)));
  const patchItem = (bid: string, iid: string, p: Partial<ProposalItem>) =>
    setBlocks((prev) =>
      prev.map((b) =>
        b.id === bid
          ? { ...b, items: (b.items || []).map((it) => (it.id === iid ? { ...it, ...p } : it)) }
          : b
      )
    );
  const move = (i: number, dir: -1 | 1) =>
    setBlocks((prev) => {
      const j = i + dir;
      if (j < 0 || j >= prev.length) return prev;
      const next = prev.slice();
      [next[i], next[j]] = [next[j], next[i]];
      return next;
    });
  /** Lo nuevo va antes del precio, que suele cerrar la propuesta. */
  const insert = (nb: ProposalBlock) =>
    setBlocks((prev) => {
      const at = prev.findIndex((x) => x.kind === "pricing");
      return at >= 0 && nb.kind !== "pricing"
        ? [...prev.slice(0, at), nb, ...prev.slice(at)]
        : [...prev, nb];
    });

  /** Sube una foto y la pone en el bloque (o en un trabajo del bloque). */
  async function putImage(bid: string, iid?: string): Promise<void> {
    const src = await chooseSource("Imagen de la propuesta");
    if (!src) return;
    try {
      const photo = await pickPhoto(src);
      if (!photo) return;
      setUploadingFor(iid || bid);
      const up = await uploadFile(photo, { kind: "photo" });
      const url = fileUrlOf(up);
      setBlocks((prev) =>
        prev.map((b) =>
          b.id !== bid
            ? b
            : iid
              ? {
                  ...b,
                  items: (b.items || []).map((it) => (it.id === iid ? { ...it, image: url } : it)),
                }
              : { ...b, image: url }
        )
      );
      void hapticSuccess();
    } catch (e) {
      toast.show({
        label: e instanceof Error ? e.message : "No se pudo subir la imagen.",
        variant: "danger",
      });
    } finally {
      setUploadingFor(null);
    }
  }

  /** A la biblioteca: los de texto como sección; el resto, enteros (como saveBlock del panel). */
  function saveToLibrary(b: ProposalBlock): void {
    if (!data) return;
    const s = data.settings;
    if (b.kind === "intro" || b.kind === "text") {
      const library = Array.isArray(s.sections)
        ? [...(s.sections as { id: string; title?: string; body?: string }[])]
        : [];
      const title = (b.title || "").trim() || "Sin título";
      const at = library.findIndex((x) => x.title && x.title === title);
      const entry = { id: at >= 0 ? library[at].id : ngUid(), title, body: b.body || "" };
      if (at >= 0) library[at] = entry;
      else library.push(entry);
      putSettings({ ...s, sections: library });
      toast.show({
        label: at >= 0 ? "Actualizado en la biblioteca." : "Guardado en la biblioteca.",
        variant: "success",
      });
      return;
    }
    const { id: _drop, ...rest } = clone(b);
    void _drop;
    const saved = Array.isArray(s.savedBlocks) ? (s.savedBlocks as unknown[]) : [];
    const label = b.title || PROPOSAL_BLOCKS[b.kind]?.label || "Bloque";
    putSettings({ ...s, savedBlocks: [...saved, { id: ngUid(), label, block: rest }] });
    toast.show({ label: `«${label}» guardado: lo verás en «Añadir bloque».`, variant: "success" });
  }

  const library = data ? blockLibrary(data.settings) : [];
  const hasPricing = blocks.some((b) => b.kind === "pricing");

  return (
    <View className="gap-3.5">
      {blocks.map((b, i) => {
        const meta = PROPOSAL_BLOCKS[b.kind] || PROPOSAL_BLOCKS.text;
        const fields = ITEM_FIELDS[b.kind];
        return (
          <FormCard
            key={b.id}
            title={meta.label}
            icon={meta.icon}
            badge={
              locked ? undefined : (
                <BlockTools
                  index={i}
                  count={blocks.length}
                  onMove={(d) => move(i, d)}
                  onRemove={() => setBlocks((prev) => prev.filter((x) => x.id !== b.id))}
                  onSave={
                    b.kind === "pricing" || !blockHasContent(b) ? undefined : () => saveToLibrary(b)
                  }
                />
              )
            }
          >
            <FieldBox
              label="Título del bloque"
              value={b.title || ""}
              onChangeText={(v) => patch(b.id, { title: v })}
              editable={!locked}
              placeholder={meta.label}
            />
            {b.kind === "intro" || b.kind === "text" ? (
              <FieldBox
                label="Texto"
                value={b.body || ""}
                onChangeText={(v) => patch(b.id, { body: v })}
                editable={!locked}
                multiline
                placeholder="Escribe aquí. Los [corchetes] son para reescribir."
              />
            ) : null}
            {b.kind === "pricing" ? (
              <Text className="text-[12px] leading-[17px] text-muted">
                {pricingNote || "Aquí el cliente ve los conceptos y el total."}
              </Text>
            ) : null}
            {b.kind === "image" ? (
              <>
                {b.image ? <NgPanelImage url={b.image} label="Imagen de la propuesta" /> : null}
                {!locked ? (
                  <PillButton
                    label={b.image ? "Cambiar imagen" : "Poner imagen"}
                    icon="camera"
                    size="sm"
                    variant="secondary"
                    isLoading={uploadingFor === b.id}
                    onPress={() => void putImage(b.id)}
                  />
                ) : null}
                <FieldBox
                  label="Pie de foto"
                  value={b.caption || ""}
                  onChangeText={(v) => patch(b.id, { caption: v })}
                  editable={!locked}
                />
              </>
            ) : null}
            {fields
              ? (b.items || []).map((it, n) => (
                  <View
                    key={it.id}
                    className="gap-2 rounded-2xl border border-border bg-surface p-3"
                  >
                    <View className="flex-row items-center justify-between">
                      <Text className="text-[11px] font-bold uppercase tracking-[0.6px] text-muted">
                        {`${n + 1}. ${itemSummary(String(b.kind), it).title}`.slice(0, 48)}
                      </Text>
                      {!locked ? (
                        <ScalePressable
                          onPress={() =>
                            patch(b.id, { items: (b.items || []).filter((x) => x.id !== it.id) })
                          }
                          scaleTo={0.9}
                          hitSlop={6}
                          accessibilityLabel="Quitar elemento"
                          className="h-7 w-7 items-center justify-center rounded-full"
                        >
                          <PortalIcon name="xmark" size={12} color={muted} />
                        </ScalePressable>
                      ) : null}
                    </View>
                    {fields.map((f) => (
                      <FieldBox
                        key={String(f.key)}
                        label={f.label}
                        value={String(it[f.key] ?? "")}
                        onChangeText={(v) => patchItem(b.id, it.id, { [f.key]: v })}
                        editable={!locked}
                        multiline={f.multiline}
                      />
                    ))}
                    {b.kind === "work" ? (
                      <>
                        {it.image ? (
                          <NgPanelImage url={it.image} label={it.title || "Trabajo anterior"} />
                        ) : null}
                        {!locked ? (
                          <PillButton
                            label={it.image ? "Cambiar imagen" : "Poner imagen"}
                            icon="camera"
                            size="sm"
                            variant="secondary"
                            isLoading={uploadingFor === it.id}
                            onPress={() => void putImage(b.id, it.id)}
                          />
                        ) : null}
                      </>
                    ) : null}
                  </View>
                ))
              : null}
            {fields && !locked ? (
              <PillButton
                label="Añadir"
                icon="plus"
                size="sm"
                variant="secondary"
                onPress={() => patch(b.id, { items: [...(b.items || []), newItem(b)] })}
              />
            ) : null}
          </FormCard>
        );
      })}

      {!locked ? (
        addOpen ? (
          <FormCard title="Añadir bloque" icon="plus">
            <View className="flex-row flex-wrap gap-1.5">
              {Object.entries(PROPOSAL_BLOCKS)
                .filter(([k]) => k !== "pricing" || !hasPricing)
                .map(([k, meta]) => (
                  <ScalePressable
                    key={k}
                    onPress={() => {
                      insert(proposalBlock(k));
                      setAddOpen(false);
                    }}
                    scaleTo={0.95}
                    className="flex-row items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5"
                  >
                    <PortalIcon name={meta.icon} size={12} color={muted} />
                    <Text className="text-[12px] font-semibold text-foreground">{meta.label}</Text>
                  </ScalePressable>
                ))}
            </View>
            {library.length ? (
              <View className="gap-1.5">
                <Text className="text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
                  De tu biblioteca
                </Text>
                <NgList>
                  {library.slice(0, 16).map((x) => (
                    <NgRow
                      key={x.id}
                      icon="bookmark"
                      title={x.label}
                      description={x.note}
                      onPress={() => {
                        insert(x.make());
                        setAddOpen(false);
                      }}
                    />
                  ))}
                </NgList>
              </View>
            ) : (
              <Text className="text-[11.5px] leading-[16px] text-muted">
                Toca el marcador de un bloque para guardarlo en tu biblioteca y reutilizarlo en
                otras propuestas.
              </Text>
            )}
            <PillButton
              label="Cancelar"
              size="sm"
              variant="ghost"
              onPress={() => setAddOpen(false)}
            />
          </FormCard>
        ) : (
          <PillButton
            label="Añadir bloque"
            icon="plus"
            variant="secondary"
            onPress={() => setAddOpen(true)}
          />
        )
      ) : null}
    </View>
  );
}

/** Editor de los bloques de una propuesta. */
export function ProposalHoja({ id }: { id: string }): JSX.Element {
  const { data, put } = useNegocio();
  const ui = useNgUi();
  const { toast } = useToast();
  const doc = data?.docs.find((d) => d.id === id) || null;
  const [blocks, setBlocks] = useState<ProposalBlock[]>(() =>
    doc ? clone(proposalBlocks(doc)) : []
  );
  const [title, setTitle] = useState(doc?.title || "");
  const [dirty, setDirty] = useState(false);
  const [templatesOpen, setTemplatesOpen] = useState(false);

  if (!data || !doc) {
    return (
      <Hoja open onClose={ui.close} title="Propuesta no encontrada">
        <EmptyCard
          icon="circle-info"
          title="Ya no existe"
          description="Puede que se haya borrado desde el panel web."
        />
      </Hoja>
    );
  }

  // Lo que el cliente ya firmó no cambia (el servidor tampoco lo acepta).
  const locked = doc.status === "accepted";

  function save(close: boolean): void {
    if (!doc) return;
    put("docs", { ...doc, title: title.trim() || doc.title || "", blocks });
    setDirty(false);
    void hapticSuccess();
    toast.show({ label: "Propuesta guardada.", variant: "success" });
    if (close) ui.open({ kind: "doc", id: doc.id });
  }

  function close(): void {
    if (dirty && !locked) save(true);
    else ui.open({ kind: "doc", id: doc?.id || id });
  }

  function pickTemplate(kind: string): void {
    if (!doc) return;
    const run = () => {
      const hasItems = (doc.items || []).some(
        (it) => (it.name || "").trim() || Number(it.price) > 0
      );
      const next = applyProposalTemplate({ ...doc, title }, kind, !hasItems);
      setBlocks(clone(proposalBlocks(next)));
      setTitle(next.title || title);
      setDirty(true);
      setTemplatesOpen(false);
      if (!hasItems && next.items) put("docs", { ...doc, items: next.items });
    };
    if (blocks.some(blockHasContent) && blocks.some((b) => b.kind !== "pricing")) {
      confirmAction({
        title: "Cambiar de plantilla",
        message: "Los bloques actuales se reemplazan. Los conceptos y precios no se tocan.",
        confirmLabel: "Cambiar",
        destructive: false,
        onConfirm: run,
      });
    } else run();
  }

  return (
    <>
      <Hoja
        open
        onClose={close}
        eyebrow={`Propuesta ${doc.number || "en borrador"}`}
        title={title.trim() || "Contenido de la propuesta"}
        subtitle={
          locked
            ? "Firmada por el cliente: ya no se puede cambiar"
            : `${blocks.length} bloque${blocks.length === 1 ? "" : "s"} · se guarda al cerrar`
        }
        footer={
          locked ? undefined : (
            <View className="w-full flex-row items-center gap-2">
              <PillButton
                label="Plantilla"
                icon="layers-3-diagonal"
                size="sm"
                variant="secondary"
                onPress={() => setTemplatesOpen(true)}
              />
              <View className="flex-1" />
              <PillButton
                label="Guardar"
                icon="check"
                size="sm"
                disabled={!dirty}
                onPress={() => save(true)}
              />
            </View>
          )
        }
      >
        {!locked ? (
          <FieldBox
            label="Título de la propuesta"
            value={title}
            onChangeText={(v) => {
              setTitle(v);
              setDirty(true);
            }}
            placeholder="Rediseño del sitio web"
          />
        ) : null}

        {blocks.length === 0 ? (
          <View className="gap-2">
            <Text className="px-1 text-[12.5px] text-muted">
              Empieza con una plantilla y luego ajusta los textos entre corchetes.
            </Text>
            <NgList>
              {Object.entries(PROPOSAL_TEMPLATES).map(([k, t]) => (
                <NgRow
                  key={k}
                  icon={t.icon}
                  title={t.label}
                  description={t.note}
                  onPress={() => pickTemplate(k)}
                />
              ))}
            </NgList>
          </View>
        ) : null}

        {blocks.length ? (
          <ProposalBlocksEditor
            blocks={blocks}
            setBlocks={(update) => {
              setBlocks(update);
              setDirty(true);
            }}
            locked={locked}
            pricingNote={`Aquí el cliente ve los conceptos y el total (${ngMoney(docTotals(doc).total, doc.currency || "USD")}). Se editan en la hoja del documento o en el panel web.`}
          />
        ) : null}
      </Hoja>

      <HojaPresence presenceKey={templatesOpen ? "templates" : null}>
        {templatesOpen ? (
          <Hoja
            open
            onClose={() => setTemplatesOpen(false)}
            eyebrow="Plantillas"
            title="Empezar desde una plantilla"
            subtitle="Las mismas que en el panel web"
          >
            <NgList>
              {Object.entries(PROPOSAL_TEMPLATES).map(([k, t]) => (
                <NgRow
                  key={k}
                  icon={t.icon}
                  title={t.label}
                  description={t.note}
                  onPress={() => pickTemplate(k)}
                />
              ))}
            </NgList>
          </Hoja>
        ) : null}
      </HojaPresence>
    </>
  );
}
