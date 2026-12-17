// Portales agrupados por cliente: los proyectos de un mismo cliente de Negocio
// (portal_clients.crm_customer_id) van juntos, como los equipos de Linear. Así un
// cliente con varias marcas o proyectos (Nutrición Boreal → Boreal Fisioterapia) se
// ve anidado y se cambia de uno a otro sin cambiar de cuenta.

import type { PortalEntry } from "./types";

export interface PortalGroup {
  key: string;
  /** Nombre del cliente que agrupa; null si el portal va solo. */
  title: string | null;
  items: PortalEntry[];
  alerts: number;
}

const fold = (s?: string | null): string =>
  String(s || "")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .trim();

/**
 * Agrupa los portales activos. `customerName` da el nombre del cliente de Negocio
 * (si se conoce); si no, el grupo toma el nombre de su primer portal.
 */
export function groupPortals(
  portals: PortalEntry[],
  customerName?: (crmId: string) => string | null | undefined
): PortalGroup[] {
  const active = portals.filter((p) => !p.client.archived);
  const byKey = new Map<string, PortalEntry[]>();
  for (const p of active) {
    const key = p.client.crm_customer_id ? `crm:${p.client.crm_customer_id}` : `id:${p.client.id}`;
    byKey.set(key, [...(byKey.get(key) || []), p]);
  }
  const groups: PortalGroup[] = [];
  for (const [key, items] of byKey) {
    // El portal que se llama como el cliente va primero (es el «principal»).
    const crm = key.startsWith("crm:") ? key.slice(4) : "";
    const named = crm ? customerName?.(crm) || null : null;
    const sorted = [...items].sort((a, b) => {
      const lead = named ? fold(named) : "";
      const la = lead && fold(a.client.name) === lead ? -1 : 0;
      const lb = lead && fold(b.client.name) === lead ? -1 : 0;
      return la - lb || a.client.name.localeCompare(b.client.name, "es");
    });
    groups.push({
      key,
      title: items.length > 1 ? named || sorted[0].client.name : null,
      items: sorted,
      alerts: items.reduce((s, p) => s + (p.alerts || 0), 0),
    });
  }
  return groups.sort((a, b) =>
    (a.title || a.items[0].client.name).localeCompare(b.title || b.items[0].client.name, "es")
  );
}

/** El grupo (cliente) al que pertenece un portal. */
export function groupOf(groups: PortalGroup[], clientId?: string | null): PortalGroup | null {
  return groups.find((g) => g.items.some((p) => p.client.id === clientId)) || null;
}
