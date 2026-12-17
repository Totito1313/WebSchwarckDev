// Lo que trae un aviso al instante y a dónde lleva al tocarlo. Sin nada del teléfono: se prueba
// con `npm run test:avisos`. Lo escribe la función `portal` (supabase/functions/portal/fcm.ts).

import type { NotificationTarget } from "./notifications";

export interface PushAviso {
  title: string;
  body: string;
  url: string;
  /** «task-<id>», «content-<id>»… El siguiente con la misma marca lo sustituye. */
  tag: string;
  urgent: boolean;
  /** Para quién es: si en el teléfono hay otra sesión, no se enseña. */
  user: string;
}

const text = (v: unknown, max: number): string => (typeof v === "string" ? v.slice(0, max) : "");

/** El aviso que hay dentro de un mensaje de Firebase, o null si no es de los nuestros. */
export function parsePush(payload: unknown): PushAviso | null {
  const raw = (payload as { data?: { aviso?: unknown } } | null)?.data?.aviso;
  if (typeof raw !== "string") return null;
  try {
    const a = JSON.parse(raw) as Record<string, unknown>;
    const title = text(a.title, 160).trim();
    const user = text(a.user, 64);
    if (!title || !user) return null;
    return { title, body: text(a.body, 400), url: text(a.url, 500), tag: text(a.tag, 160), urgent: a.urgent === true, user };
  } catch {
    return null;
  }
}

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/;

/** De quién habla el aviso: el id que lleva su marca. */
export const pushRef = (tag: string): string | null => UUID.exec(tag)?.[0] ?? null;

/** La pantalla a la que lleva, a partir de la dirección que ya usaba el portal web. */
export function pushTarget({ url, tag }: Pick<PushAviso, "url" | "tag">): NotificationTarget | undefined {
  const clientId = UUID.exec(/[?&]p=([^&#]*)/.exec(url)?.[1] ?? "")?.[0];
  if (!clientId) return undefined;
  const [section, kind, id] = (url.split("#/")[1] ?? "").split("/");
  const ref = pushRef(tag);
  if (section === "hilo" && kind && id) return { kind: "portal-chat", clientId, target: kind, targetId: id };
  if (section === "marketing" && kind === "pieza" && id) return { kind: "portal-pieza", clientId, id };
  if (ref && tag.startsWith("task-")) return { kind: "portal-task", clientId, id: ref };
  if (ref && tag.startsWith("doc-")) return { kind: "portal-doc", clientId, id: ref };
  if (section === "reuniones") return { kind: "portal-meeting", clientId, ...(ref && tag.startsWith("meet-") && ref !== clientId ? { id: ref } : {}) };
  return { kind: "portal-open", clientId };
}

/**
 * Si ese aviso de la revisión propia es el mismo que acaba de llegar al instante. El portal entero
 * no cuenta como coincidencia, salvo en su chat general, que se identifica con él.
 */
export function samePush(ref: string, item: { id: string; target: NotificationTarget }): boolean {
  const t = item.target as { id?: string; targetId?: string; taskId?: string | null };
  return item.id.includes(ref) || t.id === ref || t.targetId === ref || t.taskId === ref;
}
