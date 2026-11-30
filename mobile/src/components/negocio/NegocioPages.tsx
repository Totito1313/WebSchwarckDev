// Páginas de Negocio: la lista (con plantillas para crear) y el selector de
// enlaces a tareas, documentos y páginas que usa el editor.

import { useRouter } from "expo-router";
import { SearchField, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useMemo, useState } from "react";
import { Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";

import {
  EmptyCard,
  Hoja,
  PillButton,
  PortalIcon,
  SearchBar,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import { formatAgo } from "@/lib/format";
import { DOC_WORD, NG_TASK_STATUS, fold, nowIso, projectCode, taskKey } from "@/lib/negocio-calc";
import {
  PAGE_TEMPLATES,
  childrenOf,
  isRootPage,
  newPage,
  pageSummary,
  pageText,
  pageTitle,
  todoProgress,
} from "@/lib/negocio-pages";
import { useNegocio } from "@/lib/negocio-store";
import type { NgData, NgPage } from "@/lib/negocio-types";
import { hapticSuccess } from "@/lib/portal-store";

import { LAYOUT, NgList, NgPills, NgRow } from "./NegocioKit";

/** Elige plantilla y crea la página; devuelve la nueva por `onCreated`. */
export function PageTemplateHoja({
  onClose,
  onCreated,
  parentId = "",
  projectId = "",
  title = "",
}: {
  onClose: () => void;
  onCreated: (page: NgPage) => void;
  parentId?: string;
  projectId?: string;
  title?: string;
}): JSX.Element {
  const { data, put } = useNegocio();
  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow={parentId ? "Nueva subpágina" : "Nueva página"}
      title="¿Cómo empiezas?"
      subtitle="Las mismas plantillas que en el panel web"
    >
      <NgList>
        {Object.entries(PAGE_TEMPLATES).map(([key, t]) => (
          <NgRow
            key={key}
            icon={t.icon}
            title={t.label}
            description={t.note}
            onPress={() => {
              if (!data) return;
              const page = newPage(data, { template: key, parentId, projectId, title });
              put("pages", { ...page, updatedAt: nowIso() });
              void hapticSuccess();
              onCreated(page);
            }}
          />
        ))}
      </NgList>
    </Hoja>
  );
}

export type LinkPick = { target: "task" | "doc" | "page"; id: string };

/** Buscar una tarea, un documento o una página para enlazarla. */
export function LinkPickerHoja({
  onClose,
  onPick,
  excludePageId,
}: {
  onClose: () => void;
  onPick: (pick: LinkPick) => void;
  excludePageId?: string;
}): JSX.Element {
  const { data } = useNegocio();
  const muted = useThemeColor("muted");
  const [q, setQ] = useState("");

  const results = useMemo(() => {
    if (!data) return [];
    const needle = fold(q.trim());
    const hit = (s: string) => !needle || fold(s).includes(needle);
    const out: { key: string; pick: LinkPick; title: string; sub: string; color: string; icon: "square-check" | "file-dollar" | "square-article" }[] = [];
    for (const t of data.tasks) {
      if (t.status === "done" && !needle) continue;
      if (!hit(`${taskKey(t, data)} ${t.title}`)) continue;
      out.push({
        key: `t-${t.id}`,
        pick: { target: "task", id: t.id },
        title: `${taskKey(t, data)} · ${t.title || "Sin título"}`,
        sub: NG_TASK_STATUS[t.status]?.label || "Tarea",
        color: NG_TASK_STATUS[t.status]?.color || "#8e8e93",
        icon: "square-check",
      });
      if (out.length > 14) break;
    }
    for (const d of data.docs) {
      if (!d.number) continue;
      if (!hit(`${d.number} ${d.title || ""} ${d.customer?.company || d.customer?.name || ""}`)) continue;
      out.push({
        key: `d-${d.id}`,
        pick: { target: "doc", id: d.id },
        title: d.number,
        sub: `${DOC_WORD[d.type] || "Documento"} · ${d.title || d.customer?.company || d.customer?.name || ""}`,
        color: "#387aff",
        icon: "file-dollar",
      });
      if (out.length > 24) break;
    }
    for (const p of data.pages) {
      if (p.id === excludePageId) continue;
      if (!hit(pageTitle(p))) continue;
      out.push({
        key: `p-${p.id}`,
        pick: { target: "page", id: p.id },
        title: pageTitle(p),
        sub: "Página",
        color: "#8e5bd6",
        icon: "square-article",
      });
      if (out.length > 34) break;
    }
    return out;
  }, [data, q, excludePageId]);

  return (
    <Hoja open onClose={onClose} eyebrow="Enlazar" title="Tarea, documento o página" subtitle="Queda como un bloque que se toca para abrirlo">
      <SearchField value={q} onChange={setQ}>
        <SearchField.Group>
          <SearchField.SearchIcon>
            <PortalIcon name="magnifier" size={15} color={muted} />
          </SearchField.SearchIcon>
          <SearchField.Input autoFocus placeholder="Clave (WEB-3), número o título…" className="rounded-2xl border border-border text-[14px]" />
          <SearchField.ClearButton aria-label="Limpiar">
            <PortalIcon name="circle-xmark-fill" size={15} color={muted} />
          </SearchField.ClearButton>
        </SearchField.Group>
      </SearchField>
      {results.length ? (
        <NgList>
          {results.map((r) => (
            <NgRow key={r.key} icon={r.icon} color={r.color} title={r.title} description={r.sub} onPress={() => onPick(r.pick)} />
          ))}
        </NgList>
      ) : (
        <EmptyCard icon="link" title="Nada coincide" description="Prueba con la clave de una tarea, el número de un documento o el título de una página." />
      )}
    </Hoja>
  );
}

function PageRow({ page, data, onOpen }: { page: NgPage; data: NgData; onOpen: (id: string) => void }): JSX.Element {
  const kids = childrenOf(data, page.id).length;
  const todo = todoProgress(page);
  const project = page.projectId ? data.projects.find((p) => p.id === page.projectId) : null;
  const accent = useThemeColor("accent");
  const meta = [
    project ? projectCode(project) : "",
    kids ? `${kids} subpágina${kids === 1 ? "" : "s"}` : "",
    todo.total ? `${todo.done}/${todo.total} hechos` : "",
    page.updatedAt ? formatAgo(page.updatedAt) : "",
  ].filter(Boolean);
  return (
    <NgRow
      prefix={
        <View style={{ backgroundColor: hexWithAlpha(accent, 0.12) }} className="h-9 w-9 items-center justify-center rounded-[13px]">
          <PortalIcon name={kids ? "folder" : "square-article"} size={16} color={accent} />
        </View>
      }
      title={pageTitle(page)}
      description={pageSummary(page) || meta.join(" · ") || "Página vacía"}
      rightSub={pageSummary(page) ? meta.slice(0, 2).join(" · ") : undefined}
      onPress={() => onOpen(page.id)}
    />
  );
}

export function PaginasSection({ data }: { data: NgData }): JSX.Element {
  const router = useRouter();
  const [q, setQ] = useState("");
  const [project, setProject] = useState("all");
  const [creating, setCreating] = useState(false);

  const open = (id: string) => router.push({ pathname: "/pagina", params: { id } });

  const filtered = useMemo(() => {
    const needle = fold(q.trim());
    return data.pages
      .filter((p) => project === "all" || (project === "none" ? !p.projectId : p.projectId === project))
      .filter((p) => !needle || fold(pageText(p)).includes(needle))
      .sort((a, b) => (b.updatedAt || "").localeCompare(a.updatedAt || ""));
  }, [data.pages, q, project]);

  const roots = q.trim() || project !== "all" ? filtered : filtered.filter((p) => isRootPage(data, p));
  const projectsWithPages = data.projects.filter((p) => data.pages.some((pg) => pg.projectId === p.id));

  return (
    <Animated.View entering={FadeIn.duration(180)} className="gap-3.5">
      <PillButton label="Nueva página" icon="plus" onPress={() => setCreating(true)} />
      {projectsWithPages.length ? (
        <NgPills
          items={[
            { id: "all", label: "Todas" },
            ...projectsWithPages.map((p) => ({ id: p.id, label: projectCode(p) })),
            { id: "none", label: "Sin proyecto" },
          ]}
          value={project}
          onChange={setProject}
        />
      ) : null}
      <SearchBar value={q} onChangeText={setQ} placeholder="Buscar en títulos y contenido…" />

      {roots.length ? (
        <Animated.View layout={LAYOUT} className="gap-2">
          <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
            {q.trim() ? `Resultados · ${roots.length}` : `Páginas · ${roots.length}`}
          </Text>
          <NgList>
            {roots.slice(0, 80).map((p) => (
              <PageRow key={p.id} page={p} data={data} onOpen={open} />
            ))}
          </NgList>
        </Animated.View>
      ) : (
        <Widget>
          <EmptyCard
            icon="square-article"
            title={q ? "Sin resultados" : "Aún no hay páginas"}
            description="Notas de reunión, briefs, guías o checklists. Nombra tareas (WEB-3) o documentos (FAC-2026-0001) y quedan enlazados."
            action={<PillButton label="Crear la primera" icon="plus" size="sm" onPress={() => setCreating(true)} />}
          />
        </Widget>
      )}

      {creating ? (
        <PageTemplateHoja
          onClose={() => setCreating(false)}
          projectId={project !== "all" && project !== "none" ? project : ""}
          onCreated={(page) => {
            setCreating(false);
            open(page.id);
          }}
        />
      ) : null}
    </Animated.View>
  );
}
