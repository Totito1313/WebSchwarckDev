// Motor de sincronización Offline-First para Negocio (SQLite WAL <-> Supabase crm_*).
// Mismo contrato que shared/sync-contract.json y que el futuro cliente Rust (schwarck-core).

import type { NgCol, NgData, NgDoc, NgDocPub, NgItem, NgSettings } from "../negocio-types";
import { supabase } from "../supabase";
import type { CrmOutboxRow, Rpc, SqlDb } from "./crm-sync-core";
import { applyLocalMutation, countOutbox, discardRejected, listOutbox, listRejected, pullDelta, pushOutbox } from "./crm-sync-core";
import { getLocalDb, getSyncMeta, setSyncMeta } from "./db";

export const CRM_TABLE_BY_COL: Record<NgCol, string> = {
  customers: "crm_customers",
  catalog: "crm_catalog",
  paytemplates: "crm_paytemplates",
  docs: "crm_docs",
  projects: "crm_projects",
  tasks: "crm_tasks",
  time: "crm_time_entries",
  expenses: "crm_expenses",
  vendors: "crm_vendors",
  categories: "crm_categories",
  pages: "crm_pages",
  leads: "crm_leads",
  brands: "crm_brands",
  campaigns: "crm_campaigns",
  posts: "crm_posts",
  spaces: "crm_spaces",
};

const ALL_CRM_TABLES = [
  "crm_settings",
  ...Object.values(CRM_TABLE_BY_COL),
  "crm_doc_payments",
  "crm_doc_shares",
  "crm_doc_events",
];

export type { CrmOutboxRow } from "./crm-sync-core";

/** Comprueba si la migración 20261205120000_crm_unified_core.sql ya está aplicada en Supabase. */
export async function probeSupabaseCrm(): Promise<boolean> {
  try {
    const { error } = await supabase.rpc("crm_sync_pull", { p_cursors: {}, p_limit: 1 });
    if (!error) return true;
    const msg = `${error.code || ""} ${error.message || ""}`;
    // 42883 / PGRST202 = función aún no desplegada; 42501 = sin rol admin.
    if (/42883|PGRST202|42501|Could not find the function/i.test(msg)) return false;
    return false;
  } catch {
    return false;
  }
}

/** Guarda un objeto NgData completo en las tablas SQLite crm_rows (para arranque instantáneo). */
export function writeCrmSnapshotToSqlite(data: NgData): void {
  const db = getLocalDb();
  if (!db) return;
  const now = new Date().toISOString();
  db.withTransactionSync(() => {
    db.runSync(
      "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, NULL) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, server_updated_at = excluded.server_updated_at, deleted_at = NULL",
      ["crm_settings", "default", JSON.stringify(data.settings || {}), now],
    );
    for (const [col, tbl] of Object.entries(CRM_TABLE_BY_COL) as [NgCol, string][]) {
      const items = (data[col] as NgItem[] | undefined) || [];
      const activeIds = new Set<string>();
      for (const item of items) {
        if (!item?.id) continue;
        activeIds.add(item.id);
        db.runSync(
          "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, NULL) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, deleted_at = NULL",
          [tbl, item.id, JSON.stringify(item), String(item.updatedAt || now)],
        );
      }
      // Limpia filas que ya no existen en la instantánea canónica
      const existing = db.getAllSync<{ id: string }>(
        "SELECT id FROM crm_rows WHERE tbl = ? AND deleted_at IS NULL",
        [tbl],
      );
      for (const row of existing) {
        if (!activeIds.has(row.id)) {
          db.runSync("DELETE FROM crm_rows WHERE tbl = ? AND id = ?", [tbl, row.id]);
        }
      }
    }
    if (data.pub) {
      setSyncMeta("crm:pub:snapshot", JSON.stringify(data.pub));
    }
  });
}

/** Reconstruye NgData completo desde SQLite WAL (0 ms, 100 % offline). */
export function readCrmSnapshotFromSqlite(): NgData | null {
  const db = getLocalDb();
  if (!db) return null;
  const settingsRow = db.getFirstSync<{ json: string }>(
    "SELECT json FROM crm_rows WHERE tbl = 'crm_settings' AND id = 'default' AND deleted_at IS NULL",
  );
  const countRow = db.getFirstSync<{ n: number }>(
    "SELECT COUNT(*) as n FROM crm_rows WHERE deleted_at IS NULL",
  );
  if (!settingsRow && !(countRow && countRow.n > 0)) return null;

  const out: Record<string, unknown> = {
    settings: settingsRow ? (JSON.parse(settingsRow.json) as NgSettings) : {},
  };

  for (const [col, tbl] of Object.entries(CRM_TABLE_BY_COL) as [NgCol, string][]) {
    const rows = db.getAllSync<{ json: string }>(
      "SELECT json FROM crm_rows WHERE tbl = ? AND deleted_at IS NULL",
      [tbl],
    );
    out[col] = rows
      .map((r) => {
        try {
          return JSON.parse(r.json);
        } catch {
          return null;
        }
      })
      .filter(Boolean);
  }

  // Reconstruye `pub` desde crm_doc_events (si existen) o snapshot previo
  const evRows = db.getAllSync<{ json: string }>(
    "SELECT json FROM crm_rows WHERE tbl = 'crm_doc_events' AND deleted_at IS NULL",
  );
  const pub: Record<string, NgDocPub> = {};
  if (evRows.length > 0) {
    for (const r of evRows) {
      try {
        const ev = JSON.parse(r.json) as {
          doc_id?: string;
          event_type?: string;
          actor_name?: string;
          mode?: string;
          reason?: string;
          occurred_at?: string;
        };
        const docId = ev.doc_id;
        if (!docId) continue;
        const cur = pub[docId] || {};
        if (ev.event_type === "viewed") {
          cur.views = (cur.views || 0) + 1;
          if (!cur.viewedAt || (ev.occurred_at && ev.occurred_at < cur.viewedAt)) {
            cur.viewedAt = ev.occurred_at;
          }
        } else if (ev.event_type === "accepted") {
          cur.acceptedAt = ev.occurred_at;
          cur.name = ev.actor_name;
          cur.mode = ev.mode;
        } else if (ev.event_type === "declined") {
          cur.declinedAt = ev.occurred_at;
          cur.reason = ev.reason;
        }
        pub[docId] = cur;
      } catch {
        // ignorar evento corrupto
      }
    }
  } else {
    const rawPub = getSyncMeta("crm:pub:snapshot");
    if (rawPub) {
      try {
        Object.assign(pub, JSON.parse(rawPub));
      } catch {
        // ignorar
      }
    }
  }
  out.pub = pub;

  // Anexa pagos de crm_doc_payments si la tabla normalizada tiene filas
  const payRows = db.getAllSync<{ json: string }>(
    "SELECT json FROM crm_rows WHERE tbl = 'crm_doc_payments' AND deleted_at IS NULL",
  );
  if (payRows.length > 0) {
    const byDoc = new Map<string, Record<string, unknown>[]>();
    for (const r of payRows) {
      try {
        const p = JSON.parse(r.json) as Record<string, unknown>;
        const docId = String(p.doc_id || p.docId || "");
        if (!docId) continue;
        const list = byDoc.get(docId) || [];
        list.push((p.data as Record<string, unknown>) || p);
        byDoc.set(docId, list);
      } catch {
        // ignorar
      }
    }
    const docs = out.docs as NgDoc[];
    for (const d of docs) {
      const normalized = byDoc.get(d.id);
      if (normalized?.length) {
        const seen = new Set((d.payments || []).map((x) => x.id));
        const merged = [...(d.payments || [])];
        for (const p of normalized) {
          const pid = String(p.id || "");
          if (pid && !seen.has(pid)) merged.push(p as never);
        }
        d.payments = merged;
      }
    }
  }

  return out as unknown as NgData;
}

/** La base del teléfono con la forma que usa el núcleo de la sincronización. */
function coreDb(): SqlDb | null {
  return getLocalDb() as unknown as SqlDb | null;
}

const rpc: Rpc = async (name, args) => {
  const { data, error } = await supabase.rpc(name, args);
  return { data, error: error ? { code: error.code, message: error.message } : null };
};

/** Escribe una mutación local de Negocio en SQLite y la pone en la cola, en la misma operación. */
export function applyLocalCrmMutation(
  col: NgCol | "settings",
  op: "upsert" | "delete",
  id: string,
  item?: Record<string, unknown>,
): void {
  const db = coreDb();
  if (!db) return;
  const tbl = col === "settings" ? "crm_settings" : CRM_TABLE_BY_COL[col];
  applyLocalMutation(db, tbl, col === "settings" ? "default" : id, op, item, new Date().toISOString());
}

export function listCrmOutbox(limit = 50): CrmOutboxRow[] {
  const db = coreDb();
  return db ? listOutbox(db, limit) : [];
}

/** Lo que falta por subir (sin contar lo que el servidor rechazó). */
export function countCrmOutbox(): number {
  const db = coreDb();
  return db ? countOutbox(db) : 0;
}

/** Los cambios que el servidor no aceptó, con su motivo. */
export function listRejectedCrm(): { tbl: string; row_id: string; last_error: string }[] {
  const db = coreDb();
  return db ? listRejected(db) : [];
}

/** «Descartar»: deja de intentar subir lo rechazado. La fila sigue en este teléfono. */
export function discardRejectedCrm(): number {
  const db = coreDb();
  return db ? discardRejected(db) : 0;
}

/** Sube la cola a Supabase (`crm_sync_push`): ver `crm-sync-core.ts`. */
export async function pushCrmOutboxToSupabase(): Promise<{
  pushed: number;
  rejected: number;
  assignedNumbers: Record<string, string>;
}> {
  const db = coreDb();
  if (!db) return { pushed: 0, rejected: 0, assignedNumbers: {} };
  return pushOutbox(db, rpc);
}

/** Baja lo cambiado en el servidor sin pisar lo de la cola (`crm_sync_pull`). */
export async function pullCrmDeltaFromSupabase(): Promise<{
  changed: number;
  data: NgData | null;
}> {
  const db = coreDb();
  if (!db) return { changed: 0, data: null };
  const changed = await pullDelta(db, rpc, ALL_CRM_TABLES);
  return { changed, data: readCrmSnapshotFromSqlite() };
}
