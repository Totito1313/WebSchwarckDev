// Motor de sincronización Offline-First para Negocio (SQLite WAL <-> Supabase crm_*).
// Mismo contrato que shared/sync-contract.json y que el futuro cliente Rust (schwarck-core).

import type { NgCol, NgData, NgDoc, NgDocPub, NgItem, NgSettings } from "../negocio-types";
import { supabase } from "../supabase";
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
};

const ALL_CRM_TABLES = [
  "crm_settings",
  ...Object.values(CRM_TABLE_BY_COL),
  "crm_doc_payments",
  "crm_doc_shares",
  "crm_doc_events",
];

const CURSORS_KEY = "crm:sync:cursors:v1";

export interface CrmOutboxRow {
  id: string;
  tbl: string;
  row_id: string;
  op: "upsert" | "delete";
  payload: Record<string, unknown>;
  created_at: string;
  retries: number;
}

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

/** Escribe una mutación local de Negocio en SQLite + encola en `outbox` en la misma transacción. */
export function applyLocalCrmMutation(
  col: NgCol | "settings",
  op: "upsert" | "delete",
  id: string,
  item?: Record<string, unknown>,
): void {
  const db = getLocalDb();
  if (!db) return;
  const tbl = col === "settings" ? "crm_settings" : CRM_TABLE_BY_COL[col];
  const rowId = col === "settings" ? "default" : id;
  const now = new Date().toISOString();
  const outboxId = `crm:${tbl}:${rowId}`;

  db.withTransactionSync(() => {
    if (op === "delete") {
      db.runSync("UPDATE crm_rows SET deleted_at = ? WHERE tbl = ? AND id = ?", [now, tbl, rowId]);
    } else if (item) {
      db.runSync(
        "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, NULL) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, deleted_at = NULL",
        [tbl, rowId, JSON.stringify(item), now],
      );
    }
    // Deduplicación por (tbl, row_id) en outbox: mantiene siempre el estado más reciente.
    db.runSync(
      "INSERT INTO outbox (id, scope, tbl, row_id, op, payload, created_at, retries, last_error) VALUES (?, 'crm', ?, ?, ?, ?, ?, 0, NULL) ON CONFLICT(id) DO UPDATE SET op = excluded.op, payload = excluded.payload, created_at = excluded.created_at, retries = 0, last_error = NULL",
      [outboxId, tbl, rowId, op, JSON.stringify(item || {}), now],
    );
  });
}

export function listCrmOutbox(limit = 50): CrmOutboxRow[] {
  const db = getLocalDb();
  if (!db) return [];
  const rows = db.getAllSync<{
    id: string;
    tbl: string;
    row_id: string;
    op: string;
    payload: string;
    created_at: string;
    retries: number;
  }>("SELECT id, tbl, row_id, op, payload, created_at, retries FROM outbox WHERE scope = 'crm' ORDER BY created_at ASC LIMIT ?", [
    limit,
  ]);
  return rows.map((r) => ({
    id: r.id,
    tbl: r.tbl,
    row_id: r.row_id,
    op: r.op === "delete" ? "delete" : "upsert",
    payload: JSON.parse(r.payload || "{}") as Record<string, unknown>,
    created_at: r.created_at,
    retries: r.retries,
  }));
}

export function countCrmOutbox(): number {
  const db = getLocalDb();
  if (!db) return 0;
  const r = db.getFirstSync<{ n: number }>("SELECT COUNT(*) as n FROM outbox WHERE scope = 'crm'");
  return r?.n ?? 0;
}

/** Envía el outbox local a Supabase vía RPC crm_sync_push (atómico e idempotente). */
export async function pushCrmOutboxToSupabase(): Promise<{
  pushed: number;
  assignedNumbers: Record<string, string>;
}> {
  const db = getLocalDb();
  const batch = listCrmOutbox(80);
  if (!db || batch.length === 0) return { pushed: 0, assignedNumbers: {} };

  const ops = batch.map((row) => ({
    table: row.tbl,
    op: row.op,
    id: row.row_id,
    row: row.payload,
  }));

  const { data, error } = await supabase.rpc("crm_sync_push", { p_ops: ops });
  if (error) {
    db.withTransactionSync(() => {
      for (const row of batch) {
        db.runSync("UPDATE outbox SET retries = retries + 1, last_error = ? WHERE id = ?", [
          error.message,
          row.id,
        ]);
      }
    });
    throw new Error(error.message);
  }

  const assignedNumbers: Record<string, string> = {};
  const results = (data as { results?: { table?: string; id?: string; number?: string }[] } | null)
    ?.results;
  if (Array.isArray(results)) {
    for (const r of results) {
      if (r.table === "crm_docs" && r.id && r.number) {
        assignedNumbers[r.id] = r.number;
      }
    }
  }

  db.withTransactionSync(() => {
    for (const row of batch) {
      db.runSync("DELETE FROM outbox WHERE id = ?", [row.id]);
    }
  });
  return { pushed: batch.length, assignedNumbers };
}

/** Descarga solo los cambios posteriores a los cursores guardados en SQLite (`crm_sync_pull`). */
export async function pullCrmDeltaFromSupabase(): Promise<{
  changed: number;
  data: NgData | null;
}> {
  const db = getLocalDb();
  if (!db) return { changed: 0, data: null };

  let cursors: Record<string, string> = {};
  const rawCursors = getSyncMeta(CURSORS_KEY);
  if (rawCursors) {
    try {
      cursors = JSON.parse(rawCursors) as Record<string, string>;
    } catch {
      cursors = {};
    }
  }

  let totalChanged = 0;
  let guard = 0;
  while (guard < 12) {
    guard += 1;
    const { data, error } = await supabase.rpc("crm_sync_pull", {
      p_cursors: cursors,
      p_limit: 500,
    });
    if (error) throw new Error(error.message);
    const payload = data as {
      tables?: Record<string, Record<string, unknown>[]>;
      has_more?: Record<string, boolean>;
    } | null;
    if (!payload?.tables) break;

    let anyMore = false;
    db.withTransactionSync(() => {
      for (const tbl of ALL_CRM_TABLES) {
        const rows = payload.tables?.[tbl] || [];
        if (payload.has_more?.[tbl]) anyMore = true;
        for (const r of rows) {
          const id = String(r.id || "");
          if (!id) continue;
          const stamp = String(r.server_updated_at || "");
          const deleted = r.deleted_at ? String(r.deleted_at) : null;
          // Para tablas crm_* con columna `data`, guardamos `data` enriquecido con id/status/number canónicos
          const body =
            tbl === "crm_doc_events" || tbl === "crm_doc_shares" || tbl === "crm_doc_payments"
              ? r
              : {
                  ...((r.data && typeof r.data === "object" ? r.data : {}) as Record<string, unknown>),
                  ...(tbl !== "crm_settings" ? { id } : {}),
                  ...(tbl === "crm_docs" && r.number ? { number: r.number } : {}),
                  ...(tbl === "crm_docs" && r.status ? { status: r.status } : {}),
                };
          db.runSync(
            "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, ?) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, server_updated_at = excluded.server_updated_at, deleted_at = excluded.deleted_at",
            [tbl, id, JSON.stringify(body), stamp, deleted],
          );
          if (stamp && (!cursors[tbl] || stamp > cursors[tbl])) {
            cursors[tbl] = stamp;
          }
          totalChanged += 1;
        }
      }
      setSyncMeta(CURSORS_KEY, JSON.stringify(cursors));
    });

    if (!anyMore) break;
  }

  return { changed: totalChanged, data: readCrmSnapshotFromSqlite() };
}
