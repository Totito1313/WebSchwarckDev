// Negocio › Calendario: todo lo de la empresa que tiene fecha, junto. Cobros que vencen,
// tareas, seguimientos, entregas, publicaciones y campañas. Tocar algo abre su ficha;
// una tarea se arrastra a otro día.

import type { JSX } from "react";
import { useMemo, useState } from "react";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { Agenda } from "@/components/agenda/Agenda";
import { useNgUi } from "@/components/negocio/NegocioKit";
import { useUndoToast } from "@/components/PortalFlow";
import { HorizontalScrollShadow, TagPill } from "@/components/PortalUI";
import { dayKey } from "@/lib/agenda";
import type { AgendaEvent, AgendaView } from "@/lib/agenda";
import { BUSINESS_KINDS, businessEvents } from "@/lib/agenda-negocio";
import type { BusinessKind } from "@/lib/agenda-negocio";
import { formatShortDate } from "@/lib/format";
import { useNegocio } from "@/lib/negocio-store";
import type { NgData } from "@/lib/negocio-types";

const SHEET = { cobro: "doc", tarea: "task", lead: "lead", proyecto: "project", publicacion: "post", campana: "campaign" } as const;

export function CalendarioSection({ data }: { data: NgData }): JSX.Element {
  const ui = useNgUi();
  const { put } = useNegocio();
  const undo = useUndoToast();
  const insets = useSafeAreaInsets();
  const [view, setView] = useState<AgendaView>("month");
  const [date, setDate] = useState(() => new Date());
  const [hidden, setHidden] = useState<Set<BusinessKind>>(() => new Set());

  const all = useMemo(() => businessEvents(data), [data]);
  const events = useMemo(() => all.filter((e) => !hidden.has(e.kind as BusinessKind)), [all, hidden]);
  const kinds = BUSINESS_KINDS.map((k) => ({ ...k, count: all.filter((e) => e.kind === k.id).length })).filter((k) => k.count > 0);

  const toggle = (id: BusinessKind): void =>
    setHidden((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const move = (e: AgendaEvent, start: Date): void => {
    const task = data.tasks.find((t) => t.id === e.refId);
    const day = dayKey(start);
    if (!task || e.kind !== "tarea" || task.dueDate === day) return;
    put("tasks", { ...task, dueDate: day });
    undo({ label: `«${task.title}» pasa al ${formatShortDate(day)}`, undoneLabel: "Volvió a su día.", onUndo: () => put("tasks", task) });
  };

  return (
    <View className="flex-1 pt-2">
      <Agenda
        events={events}
        view={view}
        onViewChange={setView}
        date={date}
        onDateChange={setDate}
        onEventPress={(e) => ui.open({ kind: SHEET[e.kind as BusinessKind], id: e.refId })}
        onEventMove={move}
        bottomInset={insets.bottom + 24}
        accessory={
          kinds.length > 1 ? (
            <HorizontalScrollShadow surface="background" size={22} className="mb-1.5">
              <View className="flex-row gap-1.5 px-4">
                {kinds.map((k) => (
                  <TagPill key={k.id} label={`${k.label} · ${k.count}`} active={!hidden.has(k.id)} onPress={() => toggle(k.id)} />
                ))}
              </View>
            </HorizontalScrollShadow>
          ) : undefined
        }
      />
    </View>
  );
}
