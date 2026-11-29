// Hasta dónde leyó esta persona cada hilo del chat (en este teléfono). Con eso se
// cuentan los mensajes sin leer por hilo y en el dock. Vive en AsyncStorage, por portal.

import AsyncStorage from "@react-native-async-storage/async-storage";
import { useSyncExternalStore } from "react";

import type { PortalComment } from "./types";

const KEY_PREFIX = "schwarck:mobile:chat-read:";

type ReadMap = Record<string, string>;

const maps = new Map<string, ReadMap>();
const loaded = new Set<string>();
const listeners = new Set<() => void>();
const EMPTY: ReadMap = {};

function emit(): void {
  listeners.forEach((fn) => fn());
}

function ensureLoaded(clientId: string): void {
  if (!clientId || loaded.has(clientId)) return;
  loaded.add(clientId);
  void AsyncStorage.getItem(KEY_PREFIX + clientId)
    .then((raw) => {
      if (!raw) return;
      const parsed = JSON.parse(raw) as ReadMap;
      if (parsed && typeof parsed === "object") {
        maps.set(clientId, { ...parsed, ...(maps.get(clientId) || {}) });
        emit();
      }
    })
    .catch(() => {});
}

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

/** Marca el hilo como leído hasta `iso` (solo avanza, nunca retrocede). */
export function markThreadRead(clientId: string, threadKey: string, iso: string): void {
  if (!clientId || !threadKey || !iso) return;
  const current = maps.get(clientId) || {};
  if ((current[threadKey] || "") >= iso) return;
  const next = { ...current, [threadKey]: iso };
  maps.set(clientId, next);
  emit();
  void AsyncStorage.setItem(KEY_PREFIX + clientId, JSON.stringify(next)).catch(() => {});
}

export function useChatRead(clientId: string | undefined): ReadMap {
  const id = clientId || "";
  ensureLoaded(id);
  return useSyncExternalStore(
    subscribe,
    () => maps.get(id) || EMPTY,
    () => EMPTY,
  );
}

export const threadKeyOf = (c: Pick<PortalComment, "target" | "target_id">): string =>
  `${c.target}:${c.target_id}`;

/** Mensajes del otro lado posteriores a lo leído, por hilo. */
export function unreadByThread(
  comments: PortalComment[],
  read: ReadMap,
  studio: boolean,
): Map<string, number> {
  const out = new Map<string, number>();
  for (const c of comments) {
    const fromOther = studio ? !c.from_studio : Boolean(c.from_studio);
    if (!fromOther) continue;
    const key = threadKeyOf(c);
    if ((read[key] || "") >= c.created_at) continue;
    out.set(key, (out.get(key) || 0) + 1);
  }
  return out;
}

export function totalUnread(comments: PortalComment[], read: ReadMap, studio: boolean): number {
  let n = 0;
  for (const v of unreadByThread(comments, read, studio).values()) n += v;
  return n;
}
