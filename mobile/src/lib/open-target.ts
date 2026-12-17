// Abre lo que señala un aviso: la pieza, el hilo, el documento… en su portal o en Negocio.
// Lo usan la bandeja de avisos y los toques en las notificaciones del teléfono.

import { useRouter } from "expo-router";
import type { Href } from "expo-router";

import type { NotificationTarget } from "./notifications";
import { hapticTap, usePortal } from "./portal-store";
import type { ActiveOverlay } from "./types";

export function useOpenTarget(): (t: NotificationTarget) => Promise<void> {
  const router = useRouter();
  const { studio, data, activeEntry, selectPortal, openOverlay, closeOverlay } = usePortal();
  return async (t) => {
    void hapticTap();
    if (t.kind === "negocio") {
      closeOverlay();
      router.push({
        pathname: "/negocio",
        params: { s: t.section, id: t.id },
      } as unknown as Href);
      return;
    }

    let nextOverlay: ActiveOverlay = null;
    if (t.kind === "portal-pieza") nextOverlay = { type: "pieza", id: t.id };
    else if (t.kind === "portal-chat") {
      nextOverlay = { type: "chat", target: t.target, targetId: t.targetId };
    } else if (t.kind === "portal-enviar") {
      nextOverlay = { type: "enviar", taskId: t.taskId ?? null };
    } else if (t.kind === "portal-meeting") {
      nextOverlay =
        t.confirm && t.id ? { type: "confirmar-reunion", id: t.id } : { type: "reuniones" };
    } else if (t.kind === "portal-doc") {
      nextOverlay = { type: "documento", id: t.id };
    } else if (t.kind === "portal-hilo") {
      nextOverlay = { type: "hilo", target: t.target, id: t.id, title: t.title };
    } else if (t.kind === "portal-task") {
      const found =
        t.clientId === data?.client.id ? data?.tasks.find((x) => x.id === t.id) ?? null : null;
      nextOverlay = found
        ? { type: "crear", kind: "task", task: found }
        : studio
          ? { type: "revisar" }
          : { type: "enviar", taskId: t.id };
    } else if (t.kind === "portal-open") {
      nextOverlay = studio ? { type: "revisar" } : null;
    }

    if (t.clientId !== activeEntry?.client.id) {
      await selectPortal(t.clientId, nextOverlay);
      return;
    }
    if (nextOverlay) openOverlay(nextOverlay);
    else closeOverlay();
  };
}
