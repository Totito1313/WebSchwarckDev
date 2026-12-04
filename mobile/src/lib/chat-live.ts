// Chat en vivo: «escribiendo…» y «visto», por Supabase Realtime.
//
// · Escribiendo: un aviso de difusión (broadcast) en el canal del portal, sin tocar la base.
//   Quien escribe lo manda como mucho cada 2,5 s; quien lo recibe lo muestra 5 s.
// · Visto: portal_chat_reads guarda hasta dónde leyó cada persona cada hilo. Al leer se
//   guarda (solo si avanza) y se escucha la tabla para ver lo que leyó el otro lado.
// Solo en vivo: en la demo no hay nadie al otro lado. Si la tabla aún no existe en el
// servidor, el «visto» simplemente no aparece (los errores se ignoran).

import type { RealtimeChannel } from "@supabase/supabase-js";
import { useCallback, useEffect, useRef, useState } from "react";

import { supabase } from "./supabase";

type ReadRow = { thread: string; from_studio: boolean; read_at: string; user_id: string };

const TYPING_EVERY = 2500;
const TYPING_SHOWN = 5000;

export function useChatLive({
  live,
  clientId,
  userId,
  studio,
  name,
  thread,
}: {
  live: boolean;
  clientId: string | null | undefined;
  userId: string | null;
  studio: boolean;
  name: string;
  thread: string;
}): {
  /** Quién del otro lado escribe en este hilo (o null). */
  typing: string | null;
  /** Hasta dónde leyó el otro lado este hilo (ISO), si se sabe. */
  seenAt: string | null;
  notifyTyping: () => void;
  markRead: (threadKey: string, iso: string) => void;
} {
  const enabled = live && Boolean(clientId) && Boolean(userId);
  const [reads, setReads] = useState<ReadRow[]>([]);
  const [typing, setTyping] = useState<{ name: string; thread: string } | null>(null);
  const channelRef = useRef<RealtimeChannel | null>(null);
  const lastTypingSent = useRef(0);
  const lastReadSent = useRef<Record<string, string>>({});
  const typingTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (!enabled || !clientId) return;
    let alive = true;
    let broadcastChannel: RealtimeChannel | null = null;
    const load = async () => {
      const { data } = await supabase
        .from("portal_chat_reads")
        .select("thread,from_studio,read_at,user_id")
        .eq("client_id", clientId);
      if (alive && data) setReads(data as ReadRow[]);
    };
    void load();

    const readsChannel = supabase
      .channel(`portal-reads-${clientId}`)
      .on(
        "postgres_changes",
        { event: "*", schema: "public", table: "portal_chat_reads", filter: `client_id=eq.${clientId}` },
        () => void load()
      )
      .subscribe();

    // Broadcast «escribiendo…» en canal privado autorizado por RLS en realtime.messages.
    void (async () => {
      try {
        await supabase.realtime.setAuth();
      } catch {
        // Si aún no hay JWT listo, el canal privado rechazará de forma segura.
      }
      if (!alive) return;
      const ch = supabase
        .channel(`portal-chat-${clientId}`, { config: { private: true } })
        .on("broadcast", { event: "typing" }, ({ payload }) => {
          const p = payload as { thread?: string; name?: string; studio?: boolean; userId?: string };
          if (!p || p.userId === userId || p.studio === studio || !p.thread) return;
          setTyping({ name: p.name || (p.studio ? "Schwarck" : "El cliente"), thread: p.thread });
          if (typingTimer.current) clearTimeout(typingTimer.current);
          typingTimer.current = setTimeout(() => setTyping(null), TYPING_SHOWN);
        })
        .subscribe();
      broadcastChannel = ch;
      channelRef.current = ch;
    })();

    return () => {
      alive = false;
      channelRef.current = null;
      if (typingTimer.current) clearTimeout(typingTimer.current);
      void supabase.removeChannel(readsChannel);
      if (broadcastChannel) void supabase.removeChannel(broadcastChannel);
    };
  }, [enabled, clientId, userId, studio]);

  const notifyTyping = useCallback(() => {
    const channel = channelRef.current;
    if (!enabled || !channel) return;
    const now = Date.now();
    if (now - lastTypingSent.current < TYPING_EVERY) return;
    lastTypingSent.current = now;
    void channel.send({ type: "broadcast", event: "typing", payload: { thread, name, studio, userId } });
  }, [enabled, thread, name, studio, userId]);

  const markRead = useCallback(
    (threadKey: string, iso: string) => {
      if (!enabled || !clientId || !threadKey || !iso) return;
      if ((lastReadSent.current[threadKey] || "") >= iso) return;
      lastReadSent.current[threadKey] = iso;
      void supabase
        .from("portal_chat_reads")
        .upsert(
          { client_id: clientId, thread: threadKey, from_studio: studio, read_at: iso },
          { onConflict: "user_id,client_id,thread" }
        )
        .then(() => undefined);
    },
    [enabled, clientId, studio]
  );

  // Lo que leyó el otro lado en este hilo: el más reciente de quienes no son de mi lado.
  let seenAt: string | null = null;
  for (const r of reads) {
    if (r.thread !== thread || r.from_studio === studio) continue;
    if (!seenAt || r.read_at > seenAt) seenAt = r.read_at;
  }

  return {
    typing: enabled && typing && typing.thread === thread ? typing.name : null,
    seenAt: enabled ? seenAt : null,
    notifyTyping,
    markRead,
  };
}
