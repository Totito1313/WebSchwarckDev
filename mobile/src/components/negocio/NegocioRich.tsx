// Texto de Negocio con sus enlaces vivos (tareas, documentos, páginas y webs) y
// los bloques de una página en modo lectura.

import * as WebBrowser from "expo-web-browser";
import { Separator, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useState } from "react";
import { Image, ScrollView, Text, View } from "react-native";

import { PortalIcon, ScalePressable, hexWithAlpha } from "@/components/PortalUI";
import { hostOf } from "@/lib/format";
import { openSafeHttpUrl } from "@/lib/safe-url";
import { DOC_WORD, NG_TASK_STATUS, taskKey } from "@/lib/negocio-calc";
import { NEGOCIO_ORIGIN } from "@/lib/negocio-config";
import { linkTarget, pageHeadings, pageTitle, tokenize, videoProvider } from "@/lib/negocio-pages";
import type { PageBlock } from "@/lib/negocio-pages";
import { usePanelImage } from "@/lib/negocio-media";
import { formatFileSize } from "@/lib/portal-media";
import type { NgData } from "@/lib/negocio-types";
import { hapticTap } from "@/lib/portal-store";

export interface RichHandlers {
  onTask: (id: string) => void;
  onDoc: (id: string) => void;
  onPage: (id: string) => void;
  onCreatePage?: (title: string) => void;
}

/** Párrafo con sus enlaces; cada enlace se toca para abrir lo que nombra. */
export function NgRichText({
  text,
  data,
  handlers,
  className = "",
  style,
}: {
  text: string;
  data: NgData | null;
  handlers: RichHandlers;
  className?: string;
  style?: object;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const segments = tokenize(text, data);

  return (
    <Text className={className} style={style}>
      {segments.map((seg, i) => {
        switch (seg.type) {
          case "text":
            return seg.value;
          case "bold":
            return (
              <Text key={i} className="font-bold">
                {seg.value}
              </Text>
            );
          case "em":
            return (
              <Text key={i} className="italic">
                {seg.value}
              </Text>
            );
          case "strike":
            return (
              <Text key={i} style={{ textDecorationLine: "line-through" }}>
                {seg.value}
              </Text>
            );
          case "code":
            return (
              <Text key={i} style={{ fontFamily: "monospace", backgroundColor: hexWithAlpha(muted, 0.14) }}>
                {` ${seg.value} `}
              </Text>
            );
          case "url":
            return (
              <Text
                key={i}
                accessibilityRole="link"
                style={{ color: accent, textDecorationLine: "underline" }}
                onPress={() => void openSafeHttpUrl(seg.href)}
              >
                {seg.value}
              </Text>
            );
          case "task": {
            const st = NG_TASK_STATUS[seg.task.status] || NG_TASK_STATUS.todo;
            const done = seg.task.status === "done";
            return (
              <Text
                key={i}
                accessibilityRole="link"
                accessibilityLabel={`Tarea ${seg.value}: ${seg.task.title || ""}`}
                onPress={() => {
                  void hapticTap();
                  handlers.onTask(seg.task.id);
                }}
                style={{ color: st.color, fontWeight: "700", textDecorationLine: done ? "line-through" : "none" }}
              >
                {`● ${seg.value}`}
                <Text style={{ fontWeight: "600" }}>{seg.task.title ? ` ${seg.task.title}` : ""}</Text>
              </Text>
            );
          }
          case "doc":
            return (
              <Text
                key={i}
                accessibilityRole="link"
                accessibilityLabel={`${DOC_WORD[seg.doc.type] || "Documento"} ${seg.value}`}
                onPress={() => {
                  void hapticTap();
                  handlers.onDoc(seg.doc.id);
                }}
                style={{ color: accent, fontWeight: "700" }}
              >
                {seg.value}
              </Text>
            );
          case "page":
            return seg.page ? (
              <Text
                key={i}
                accessibilityRole="link"
                accessibilityLabel={`Página ${pageTitle(seg.page)}`}
                onPress={() => {
                  void hapticTap();
                  if (seg.page) handlers.onPage(seg.page.id);
                }}
                style={{ color: accent, fontWeight: "600", textDecorationLine: "underline" }}
              >
                {pageTitle(seg.page)}
              </Text>
            ) : (
              <Text
                key={i}
                accessibilityRole="link"
                accessibilityLabel={`Crear la página ${seg.value}`}
                onPress={() => handlers.onCreatePage?.(seg.value)}
                style={{ color: muted, fontWeight: "600", textDecorationLine: "underline", textDecorationStyle: "dashed" }}
              >
                {`+ ${seg.value}`}
              </Text>
            );
          default:
            return null;
        }
      })}
    </Text>
  );
}

/** Una imagen guardada en el panel (o recién tomada en el teléfono), con su carga y su error. */
export function NgPanelImage({
  url,
  caption,
  aspectRatio = 16 / 10,
  label = "Imagen",
}: {
  url?: string | null;
  caption?: string;
  aspectRatio?: number;
  label?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  const { uri, failed, loading } = usePanelImage(url);
  const [broken, setBroken] = useState(false);
  return (
    <View className="gap-1.5">
      {uri && !broken ? (
        <Image
          source={{ uri }}
          onError={() => setBroken(true)}
          resizeMode="cover"
          accessibilityLabel={caption || label}
          style={{ width: "100%", aspectRatio, borderRadius: 16 }}
        />
      ) : (
        <View style={{ aspectRatio }} className="w-full items-center justify-center gap-1.5 rounded-2xl bg-surface-secondary">
          {loading ? <Spinner size="sm" color={muted} /> : <PortalIcon name="picture" size={20} color={muted} />}
          <Text className="text-[11.5px] text-muted">
            {loading ? "Cargando imagen…" : failed || broken ? "No se pudo cargar: ábrela en el panel web" : "Sin imagen"}
          </Text>
        </View>
      )}
      {caption ? <Text className="text-center text-[11.5px] text-muted">{caption}</Text> : null}
    </View>
  );
}

function BlockImage({ url, caption }: { url: string; caption?: string }): JSX.Element {
  return <NgPanelImage url={url} caption={caption} label="Imagen de la página" />;
}

function BlockToggle({
  block,
  data,
  handlers,
}: {
  block: PageBlock;
  data: NgData;
  handlers: RichHandlers;
}): JSX.Element {
  const [open, setOpen] = useState(Boolean(block.open));
  const muted = useThemeColor("muted");
  const title = (block.text || "").trim() || "Desplegable";
  const body = String(block.body || "");
  return (
    <View className="overflow-hidden rounded-2xl border border-border bg-surface-secondary">
      <ScalePressable
        onPress={() => {
          void hapticTap();
          setOpen((v) => !v);
        }}
        scaleTo={0.985}
        className="flex-row items-center gap-2 px-3 py-2.5"
      >
        <PortalIcon name={open ? "chevron-down" : "chevron-right"} size={14} color={muted} />
        <View className="min-w-0 flex-1">
          <NgRichText text={title} data={data} handlers={handlers} className="text-[14.5px] font-semibold leading-[21px] text-foreground" />
        </View>
      </ScalePressable>
      {open ? (
        <View className="border-t border-border/70 px-3.5 py-2.5">
          {body.trim() ? (
            <NgRichText text={body} data={data} handlers={handlers} className="text-[14px] leading-[21px] text-foreground" />
          ) : (
            <Text className="text-[12.5px] text-muted">Sin contenido.</Text>
          )}
        </View>
      ) : null}
    </View>
  );
}

/** Un bloque de página en modo lectura. */
export function PageBlockView({
  block,
  index,
  numberIndex,
  data,
  handlers,
  onToggle,
  allBlocks,
}: {
  block: PageBlock;
  index: number;
  numberIndex: number;
  data: NgData;
  handlers: RichHandlers;
  onToggle: (id: string) => void;
  allBlocks?: PageBlock[];
}): JSX.Element | null {
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const fg = useThemeColor("foreground");
  const text = block.text || "";
  const rich = (cls: string) => <NgRichText text={text} data={data} handlers={handlers} className={cls} />;

  switch (block.kind) {
    case "h1":
      return text ? rich(`${index > 0 ? "pt-3" : ""} text-[24px] font-bold leading-[30px] tracking-tight text-foreground`) : null;
    case "h2":
      return text ? rich(`${index > 0 ? "pt-2.5" : ""} text-[19px] font-bold leading-[25px] tracking-tight text-foreground`) : null;
    case "h3":
      return text ? rich(`${index > 0 ? "pt-1.5" : ""} text-[16px] font-semibold leading-[22px] text-foreground`) : null;
    case "bullet":
      return (
        <View className="flex-row gap-2.5 pl-1">
          <Text className="text-[15px] leading-[22px] text-muted">•</Text>
          <View className="min-w-0 flex-1">{text ? rich("text-[15px] leading-[22px] text-foreground") : <Text className="text-[15px] text-muted"> </Text>}</View>
        </View>
      );
    case "number":
      return (
        <View className="flex-row gap-2 pl-1">
          <Text style={{ fontVariant: ["tabular-nums"] }} className="min-w-[20px] text-[15px] font-semibold leading-[22px] text-muted">
            {numberIndex}.
          </Text>
          <View className="min-w-0 flex-1">{rich("text-[15px] leading-[22px] text-foreground")}</View>
        </View>
      );
    case "todo":
      return (
        <View className="flex-row items-start gap-2.5">
          <ScalePressable
            onPress={() => {
              void hapticTap();
              onToggle(block.id);
            }}
            scaleTo={0.88}
            hitSlop={8}
            accessibilityLabel={block.checked ? "Marcar pendiente" : "Marcar hecho"}
            style={block.checked ? { backgroundColor: accent, borderColor: accent } : undefined}
            className="mt-0.5 h-[21px] w-[21px] items-center justify-center rounded-md border-2 border-border"
          >
            {block.checked ? <PortalIcon name="check" size={12} color="#fff" /> : null}
          </ScalePressable>
          <View className="min-w-0 flex-1">
            {rich(`text-[15px] leading-[22px] ${block.checked ? "text-muted line-through" : "text-foreground"}`)}
          </View>
        </View>
      );
    case "quote":
      return text ? (
        <View style={{ borderLeftColor: hexWithAlpha(fg, 0.35) }} className="border-l-[3px] py-0.5 pl-3">
          {rich("text-[15px] italic leading-[22px] text-foreground")}
        </View>
      ) : null;
    case "callout":
      return text ? (
        <View
          style={{ backgroundColor: hexWithAlpha(accent, 0.08), borderColor: hexWithAlpha(accent, 0.22) }}
          className="flex-row gap-2.5 rounded-2xl border p-3"
        >
          <PortalIcon name="bulb" size={17} color={accent} />
          <View className="min-w-0 flex-1">{rich("text-[14.5px] leading-[21px] text-foreground")}</View>
        </View>
      ) : null;
    case "code":
      return text ? (
        <View className="rounded-2xl bg-surface-secondary px-3.5 py-3">
          <Text selectable style={{ fontFamily: "monospace" }} className="text-[13px] leading-[19px] text-foreground">
            {text}
          </Text>
        </View>
      ) : null;
    case "divider":
      return <Separator className="my-1.5" />;
    case "image":
      return block.url ? <BlockImage url={String(block.url)} caption={text} /> : null;
    case "toggle":
      return <BlockToggle block={block} data={data} handlers={handlers} />;
    case "table": {
      const rows = Array.isArray(block.rows) ? block.rows : [];
      if (!rows.length) return null;
      const headerOn = block.header !== false;
      return (
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          className="rounded-2xl border border-border bg-surface-secondary"
        >
          <View>
            {rows.map((row, ri) => (
              <View
                key={ri}
                className={`flex-row ${ri > 0 ? "border-t border-border/80" : ""} ${headerOn && ri === 0 ? "bg-surface" : ""}`}
              >
                {row.map((cell, ci) => (
                  <View
                    key={ci}
                    className={`min-w-[110px] max-w-[220px] px-3 py-2 ${ci > 0 ? "border-l border-border/70" : ""}`}
                  >
                    {cell ? (
                      <NgRichText
                        text={cell}
                        data={data}
                        handlers={handlers}
                        className={`text-[13px] leading-[18px] ${headerOn && ri === 0 ? "font-semibold text-foreground" : "text-foreground"}`}
                      />
                    ) : (
                      <Text className="text-[13px] text-muted">—</Text>
                    )}
                  </View>
                ))}
              </View>
            ))}
          </View>
        </ScrollView>
      );
    }
    case "bookmark": {
      const url = String(block.url || "").trim();
      if (!url) return null;
      return (
        <ScalePressable
          onPress={() => {
            void hapticTap();
            void openSafeHttpUrl(url);
          }}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5"
        >
          <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="h-9 w-9 items-center justify-center rounded-xl">
            <PortalIcon name="globe" size={16} color={accent} />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
              {text || hostOf(url)}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {url}
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={13} color={muted} />
        </ScalePressable>
      );
    }
    case "video": {
      const url = String(block.url || "").trim();
      if (!url) return null;
      const provider = videoProvider(url);
      return (
        <ScalePressable
          onPress={() => {
            void hapticTap();
            void openSafeHttpUrl(url);
          }}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-3"
        >
          <View style={{ backgroundColor: hexWithAlpha("#ff3b30", 0.14) }} className="h-10 w-10 items-center justify-center rounded-xl">
            <PortalIcon name="play" size={16} color="#ff3b30" />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
              {text || `Ver vídeo en ${provider}`}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {provider} · {hostOf(url)}
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={13} color={muted} />
        </ScalePressable>
      );
    }
    case "file": {
      const url = String(block.url || "").trim();
      if (!url) return null;
      const openDoc = () => {
        void hapticTap();
        if (/^https?:\/\//i.test(url)) {
          void openSafeHttpUrl(url);
        } else if (url.startsWith("/")) {
          void WebBrowser.openBrowserAsync(`${NEGOCIO_ORIGIN}${url}`);
        }
      };
      return (
        <ScalePressable
          onPress={openDoc}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5"
        >
          <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="h-9 w-9 items-center justify-center rounded-xl">
            <PortalIcon name="paperclip" size={16} color={accent} />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
              {text || "Documento adjunto"}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {[formatFileSize(block.size), /^https?:\/\//i.test(url) ? hostOf(url) : "PDF del panel"]
                .filter(Boolean)
                .join(" · ")}
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={13} color={muted} />
        </ScalePressable>
      );
    }
    case "toc": {
      const headings = pageHeadings(allBlocks || []);
      return (
        <View className="gap-1.5 rounded-2xl border border-border bg-surface-secondary px-3.5 py-3">
          <Text className="text-[10.5px] font-bold uppercase tracking-[0.8px] text-muted">Índice</Text>
          {headings.length ? (
            headings.map((h) => (
              <Text
                key={h.id}
                style={{ paddingLeft: (h.level - 1) * 12 }}
                className={`text-[13px] ${h.level === 1 ? "font-semibold text-foreground" : "text-muted"}`}
                numberOfLines={1}
              >
                {h.text}
              </Text>
            ))
          ) : (
            <Text className="text-[12px] text-muted">Añade títulos en la página para ver el índice aquí.</Text>
          )}
        </View>
      );
    }
    case "subpage": {
      const sub = block.ref ? data.pages.find((x) => x.id === block.ref) : null;
      if (!sub) {
        return (
          <View className="flex-row items-center gap-2 rounded-2xl border border-dashed border-border px-3 py-2.5">
            <PortalIcon name="file-text" size={14} color={muted} />
            <Text className="text-[12.5px] text-muted">Subpágina eliminada</Text>
          </View>
        );
      }
      return (
        <ScalePressable
          onPress={() => {
            void hapticTap();
            handlers.onPage(sub.id);
          }}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5"
        >
          <View style={{ backgroundColor: hexWithAlpha(accent, 0.14) }} className="h-8 w-8 items-center justify-center rounded-xl">
            <PortalIcon name="file-text" size={15} color={accent} />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
              {pageTitle(sub)}
            </Text>
            <Text className="text-[11.5px] text-muted">Subpágina</Text>
          </View>
          <PortalIcon name="chevron-right" size={13} color={muted} />
        </ScalePressable>
      );
    }
    case "link": {
      const target = linkTarget(data, block);
      if (!target) {
        return (
          <View className="flex-row items-center gap-2 rounded-2xl border border-dashed border-border px-3 py-2.5">
            <PortalIcon name="link" size={14} color={muted} />
            <Text className="text-[12.5px] text-muted">Enlace a algo que ya no existe</Text>
          </View>
        );
      }
      const task = target.kind === "task" ? data.tasks.find((t) => t.id === target.id) : null;
      const color = task ? (NG_TASK_STATUS[task.status] || NG_TASK_STATUS.todo).color : accent;
      return (
        <ScalePressable
          onPress={() => {
            void hapticTap();
            if (target.kind === "task") handlers.onTask(target.id);
            else if (target.kind === "doc") handlers.onDoc(target.id);
            else handlers.onPage(target.id);
          }}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary px-3 py-2.5"
        >
          <View style={{ backgroundColor: hexWithAlpha(color, 0.14) }} className="h-8 w-8 items-center justify-center rounded-xl">
            <PortalIcon
              name={target.kind === "task" ? "square-check" : target.kind === "doc" ? "file-dollar" : "square-article"}
              size={15}
              color={color}
            />
          </View>
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
              {target.kind === "page"
                ? target.label.slice(2, -2)
                : task
                  ? `${taskKey(task, data)} · ${task.title || "Sin título"}`
                  : target.label}
            </Text>
            <Text className="text-[11.5px] text-muted" numberOfLines={1}>
              {target.sub}
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={13} color={muted} />
        </ScalePressable>
      );
    }
    default:
      return text ? rich("text-[15px] leading-[23px] text-foreground") : <View className="h-2" />;
  }
}
