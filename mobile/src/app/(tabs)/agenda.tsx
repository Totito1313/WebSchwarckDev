import type { JSX } from "react";
import { useState } from "react";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { Agenda } from "@/components/agenda/Agenda";
import { useUndoToast } from "@/components/PortalFlow";
import { HorizontalScrollShadow, PillButton, TagPill } from "@/components/PortalUI";
import { ProjectHeader } from "@/components/ProjectHeader";
import { ScreenEmbed } from "@/components/ScreenEmbed";
import { WEEK_SHORT, addMinutes, dayKey, fromDayTime, hhmm } from "@/lib/agenda";
import type { AgendaEvent, AgendaView } from "@/lib/agenda";
import { CHANNEL_META, contentFormatLabel } from "@/lib/format";
import type { PortalPermKey } from "@/lib/portal-perms";
import { usePortal } from "@/lib/portal-store";
import type { PortalDataset } from "@/lib/types";
import CronologiaScreen from "@/screens/CronologiaScreen";
import { useToast } from "@/components/PortalToast";

type Kind = "content" | "meeting" | "post" | "task" | "work";

const KINDS: { id: Kind; label: string }[] = [
  { id: "content", label: "Publicaciones" },
  { id: "meeting", label: "Reuniones" },
  { id: "post", label: "Avisos" },
  { id: "task", label: "Peticiones" },
  { id: "work", label: "Trabajo" },
];

const CONTENT_STATUS_COLOR: Record<string, string> = {
  idea: "#8e8e93",
  production: "#ff9800",
  review: "#00b8d4",
  approved: "#34c759",
  scheduled: "#387aff",
  published: "#9c27b0",
};

/** Lo que tiene fecha en el proyecto, como eventos de la agenda. */
function eventsOf(
  data: PortalDataset | null,
  studio: boolean,
  can: (perm: PortalPermKey) => boolean,
): AgendaEvent[] {
  if (!data) return [];
  const out: AgendaEvent[] = [];
  if (can("content.view")) {
    for (const c of data.content) {
      const start = c.date ? fromDayTime(c.date, c.time) : null;
      if (!start) continue;
      const timed = Boolean(c.time);
      out.push({
        id: `content-${c.id}`,
        kind: "content",
        refId: c.id,
        title: c.title || "Publicación",
        start,
        end: timed ? addMinutes(start, 30) : addMinutes(start, 24 * 60),
        allDay: !timed,
        color:
          (c.channel && CHANNEL_META[c.channel]?.color) ||
          CONTENT_STATUS_COLOR[c.status] ||
          "#387aff",
        status: c.status === "idea" ? "unconfirmed" : "confirmed",
        readOnly: !studio || c.status === "published",
        noResize: true,
        subtitle: contentFormatLabel(c.format) || undefined,
      });
    }
  }
  for (const m of data.meetings) {
    if (!m.starts_at || m.status === "cancelled" || m.status === "declined") continue;
    const start = new Date(m.starts_at);
    if (Number.isNaN(start.getTime())) continue;
    out.push({
      id: `meeting-${m.id}`,
      kind: "meeting",
      refId: m.id,
      title: m.topic || "Reunión",
      start,
      end: addMinutes(start, Number(m.duration) || 45),
      color: "#7c4dff",
      status: m.status === "requested" ? "unconfirmed" : "confirmed",
      readOnly: !studio || m.status === "done",
    });
  }
  if (can("timeline.view")) {
    for (const p of data.posts) {
      if (p.kind === "report" || !p.occurred_at) continue;
      const start = new Date(p.occurred_at);
      if (Number.isNaN(start.getTime())) continue;
      out.push({
        id: `post-${p.id}`,
        kind: "post",
        refId: p.id,
        title: p.title,
        start,
        end: addMinutes(start, 20),
        color: p.kind === "announcement" ? "#e1306c" : p.kind === "milestone" ? "#ff9800" : "#00b8d4",
        readOnly: true,
      });
    }
  }
  if (can("tasks.view")) {
    for (const t of data.tasks) {
      if (!t.due_date || t.status === "done") continue;
      const start = fromDayTime(t.due_date);
      if (!start) continue;
      out.push({
        id: `task-${t.id}`,
        kind: "task",
        refId: t.id,
        title: `Vence: ${t.title}`,
        start,
        end: addMinutes(start, 24 * 60),
        allDay: true,
        color: t.priority === "high" ? "#ff3b30" : "#ff9800",
        readOnly: true,
      });
    }
  }
  if (can("report.view")) {
    for (const w of data.work) {
      const start = w.day ? fromDayTime(w.day) : null;
      if (!start) continue;
      out.push({
        id: `work-${w.id}`,
        kind: "work",
        refId: w.id,
        title: w.title,
        start,
        end: addMinutes(start, 24 * 60),
        allDay: true,
        color: w.status === "done" ? "#34c759" : "#8e8e93",
        readOnly: true,
      });
    }
  }
  return out;
}

/**
 * Agenda del proyecto: publicaciones, reuniones, avisos, vencimientos y
 * trabajo en el calendario (día, semana, mes). El estudio reprograma
 * arrastrando; el cliente la ve. La cronología sigue a un toque.
 */
export default function AgendaTab(): JSX.Element {
  const insets = useSafeAreaInsets();
  const { data, studio, can, openOverlay, updateContent, updateMeeting } = usePortal();
  const { toast } = useToast();
  const undo = useUndoToast();
  const [mode, setMode] = useState<"calendar" | "list">("calendar");
  const [view, setView] = useState<AgendaView>("week");
  const [date, setDate] = useState(() => new Date());
  const [shown, setShown] = useState<Set<Kind>>(
    () => new Set<Kind>(["content", "meeting", "post", "task"])
  );

  const canTimeline = can("timeline.view") || can("report.view");
  const visibleKinds = KINDS.filter((k) => {
    if (k.id === "content") return can("content.view");
    if (k.id === "post") return can("timeline.view");
    if (k.id === "task") return can("tasks.view");
    if (k.id === "work") return can("report.view");
    return true;
  });

  const all = eventsOf(data, studio, can);
  const events = all.filter((e) => shown.has(e.kind as Kind));
  const counts = new Map<string, number>();
  for (const e of all) counts.set(e.kind, (counts.get(e.kind) || 0) + 1);

  const open = (e: AgendaEvent) => {
    if (!data) return;
    if (e.kind === "content") openOverlay({ type: "pieza", id: e.refId });
    else if (e.kind === "meeting")
      openOverlay(studio ? { type: "confirmar-reunion", id: e.refId } : { type: "reuniones" });
    else if (e.kind === "task") {
      const task = data.tasks.find((t) => t.id === e.refId) || null;
      if (studio) openOverlay({ type: "crear", kind: "task", task });
      else if (can("tasks.submit") || can("send")) openOverlay({ type: "enviar", taskId: e.refId });
      else openOverlay({ type: "hilo", target: "task", id: e.refId, title: task?.title || e.title });
    } else if (e.kind === "post") {
      const post = data.posts.find((p) => p.id === e.refId) || null;
      if (studio) openOverlay({ type: "crear", kind: "post", post });
      else if (post) openOverlay({ type: "hilo", target: "post", id: post.id, title: post.title });
    } else if (e.kind === "work" && studio) {
      const work = data.work.find((w) => w.id === e.refId) || null;
      openOverlay({ type: "crear", kind: "work", work });
    }
  };

  const when = (d: Date) =>
    `${WEEK_SHORT[(d.getDay() + 6) % 7].toLowerCase()} ${d.getDate()} · ${hhmm(d)}`;

  const reschedule = async (e: AgendaEvent, start: Date, end: Date, resized: boolean) => {
    try {
      if (e.kind === "content") {
        await updateContent(e.refId, { date: dayKey(start), time: hhmm(start) });
        undo({
          label: `«${e.title}» pasa al ${when(start)}`,
          undoneLabel: "Volvió a su hora.",
          onUndo: () => void updateContent(e.refId, { date: dayKey(e.start), time: hhmm(e.start) }),
        });
      } else if (e.kind === "meeting") {
        const minutes = Math.round((end.getTime() - start.getTime()) / 60_000);
        await updateMeeting(e.refId, { starts_at: start.toISOString(), duration: minutes });
        undo({
          label: resized
            ? `«${e.title}» dura ${minutes} min`
            : `«${e.title}» pasa al ${when(start)}`,
          description: "Se avisa al cliente del cambio.",
          undoneLabel: "Volvió a su hora.",
          onUndo: () =>
            void updateMeeting(e.refId, {
              starts_at: e.start.toISOString(),
              duration: Math.round((e.end.getTime() - e.start.getTime()) / 60_000),
            }),
        });
      }
    } catch (err) {
      toast.show({
        label: err instanceof Error ? err.message : "No se pudo cambiar.",
        variant: "danger",
      });
    }
  };

  const toggleKind = (k: Kind) =>
    setShown((prev) => {
      const next = new Set(prev);
      if (next.has(k)) next.delete(k);
      else next.add(k);
      return next;
    });

  const effectiveMode = canTimeline ? mode : "calendar";

  return (
    <View className="flex-1 bg-background">
      <ProjectHeader
        title="Agenda"
        action={
          canTimeline ? (
            <PillButton
              label={effectiveMode === "calendar" ? "Cronología" : "Calendario"}
              icon={effectiveMode === "calendar" ? "list-timeline" : "calendar"}
              size="sm"
              variant="secondary"
              onPress={() => setMode((m) => (m === "calendar" ? "list" : "calendar"))}
            />
          ) : undefined
        }
      />
      {effectiveMode === "calendar" ? (
        <Agenda
          events={events}
          view={view}
          onViewChange={setView}
          date={date}
          onDateChange={setDate}
          startHour={6}
          endHour={24}
          onEventPress={open}
          onEventMove={studio ? (e, s, en) => void reschedule(e, s, en, false) : undefined}
          onEventResize={studio ? (e, s, en) => void reschedule(e, s, en, true) : undefined}
          bottomInset={insets.bottom + 70}
          accessory={
            <HorizontalScrollShadow surface="background" size={22} className="mb-1.5">
              <View className="flex-row gap-1.5 px-4">
                {visibleKinds.map((k) => (
                  <TagPill
                    key={k.id}
                    label={`${k.label}${counts.get(k.id) ? ` · ${counts.get(k.id)}` : ""}`}
                    active={shown.has(k.id)}
                    onPress={() => toggleKind(k.id)}
                  />
                ))}
              </View>
            </HorizontalScrollShadow>
          }
        />
      ) : (
        <ScreenEmbed>
          <CronologiaScreen />
        </ScreenEmbed>
      )}
    </View>
  );
}
