// El corazón de la sincronización del Negocio: la cola, la subida y la bajada, sin depender de
// Expo ni de Supabase (se los pasan), para poder probarlo con SQLite real y un servidor de mentira
// (`mobile/scripts/prueba-sync.mjs`). Las mismas reglas que el escritorio
// (`desktop/crates/schwarck-core/src/{db,sync}.rs`):
//
// 1. Baja lo nuevo del servidor sin pisar lo que está en la cola.
// 2. Sube la cola en lotes de 100. Si el servidor rechaza un lote, sube los cambios de uno en uno:
//    lo que no acepta se aparta con su motivo y no frena al resto.
// 3. Un cambio solo sale de la cola si nadie lo volvió a tocar mientras subía.
// 4. Los ajustes del negocio van todos en una fila y se juntan clave a clave, comparando con los
//    últimos que bajaron.

/** Lo que se usa de la base SQLite del teléfono (`expo-sqlite`). */
export interface SqlDb {
  runSync(sql: string, params?: unknown[]): { changes: number };
  getAllSync<T>(sql: string, params?: unknown[]): T[];
  getFirstSync<T>(sql: string, params?: unknown[]): T | null;
  withTransactionSync(fn: () => void): void;
}

/** Una llamada a una función de la base (`supabase.rpc`). */
export type Rpc = (
  name: string,
  args: Record<string, unknown>,
) => Promise<{ data: unknown; error: { code?: string | null; message?: string } | null }>;

export interface CrmOutboxRow {
  id: string;
  tbl: string;
  row_id: string;
  op: "upsert" | "delete";
  payload: Record<string, unknown>;
  created_at: string;
  retries: number;
}

export const CURSORS_KEY = "crm:sync:cursors:v1";
/** Los ajustes del negocio tal como bajaron la última vez (con qué comparar al juntarlos). */
export const SETTINGS_BASE_KEY = "crm:settings:base:v1";
/** Como el escritorio y el máximo de `crm_sync_push`. */
export const PUSH_BATCH = 100;

export function getMeta(db: SqlDb, key: string): string | null {
  return db.getFirstSync<{ value: string }>("SELECT value FROM sync_meta WHERE key = ?", [key])?.value ?? null;
}

export function setMeta(db: SqlDb, key: string, value: string): void {
  db.runSync(
    "INSERT INTO sync_meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    [key, value],
  );
}

/* ── Ajustes del negocio: se juntan clave a clave (como `merge3` en schwarck-core/db.rs) ── */

function deepEqual(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== typeof b || a === null || b === null || typeof a !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a)) {
    const bb = b as unknown[];
    return a.length === bb.length && a.every((x, i) => deepEqual(x, bb[i]));
  }
  const ao = a as Record<string, unknown>;
  const bo = b as Record<string, unknown>;
  const ak = Object.keys(ao);
  return ak.length === Object.keys(bo).length && ak.every((k) => k in bo && deepEqual(ao[k], bo[k]));
}

const isPlain = (v: unknown): v is Record<string, unknown> => Boolean(v) && typeof v === "object" && !Array.isArray(v);

/**
 * Junta dos versiones que salieron de `base`: lo que solo cambió un lado se queda como lo dejó ese
 * lado y, si los dos cambiaron lo mismo, manda lo de este teléfono.
 */
export function merge3(base: unknown, mine: unknown, theirs: unknown): unknown {
  if (deepEqual(mine, theirs) || deepEqual(mine, base)) return theirs;
  if (deepEqual(theirs, base)) return mine;
  if (!isPlain(mine) || !isPlain(theirs)) return mine;
  const b = isPlain(base) ? base : {};
  const out: Record<string, unknown> = {};
  const keys = [...Object.keys(mine), ...Object.keys(theirs).filter((k) => !(k in mine))];
  for (const k of keys) {
    if (k in mine && k in theirs) {
      out[k] = merge3(b[k] ?? null, mine[k], theirs[k]);
    } else {
      // Falta en un lado: lo quitó ese lado (si estaba igual en la base) o lo añadió el otro.
      const x = k in mine ? mine[k] : theirs[k];
      if (!deepEqual(b[k], x)) out[k] = x;
    }
  }
  return out;
}

/** La primera vez no hay con qué comparar: manda lo del servidor y se añade lo que solo está aquí. */
export function fillMissing(theirs: unknown, mine: unknown): unknown {
  if (!isPlain(theirs) || !isPlain(mine)) return theirs;
  const out: Record<string, unknown> = { ...theirs };
  for (const [k, v] of Object.entries(mine)) {
    out[k] = k in out ? fillMissing(out[k], v) : v;
  }
  return out;
}

/** Un fallo de red (sin respuesta del servidor), no un rechazo: los de PostgREST traen su código. */
export function isNetworkError(e: { code?: string | null; message?: string } | null | undefined): boolean {
  return Boolean(e) && !e?.code;
}

/* ── La cola ── */

/** Escribe un cambio en el teléfono y lo pone en la cola, en la misma operación. */
export function applyLocalMutation(db: SqlDb, tbl: string, rowId: string, op: "upsert" | "delete", item: Record<string, unknown> | undefined, now: string): void {
  db.withTransactionSync(() => {
    if (op === "delete") {
      db.runSync("UPDATE crm_rows SET deleted_at = ? WHERE tbl = ? AND id = ?", [now, tbl, rowId]);
    } else if (item) {
      db.runSync(
        "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, NULL) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, deleted_at = NULL",
        [tbl, rowId, JSON.stringify(item), now],
      );
    }
    // Una entrada por fila: guarda siempre lo último y vuelve a intentarlo (borra el error).
    db.runSync(
      "INSERT INTO outbox (id, scope, tbl, row_id, op, payload, created_at, retries, last_error) VALUES (?, 'crm', ?, ?, ?, ?, ?, 0, NULL) ON CONFLICT(id) DO UPDATE SET op = excluded.op, payload = excluded.payload, created_at = excluded.created_at, retries = 0, last_error = NULL",
      [`crm:${tbl}:${rowId}`, tbl, rowId, op, JSON.stringify(item || {}), now],
    );
  });
}

/** Lo que espera subir. Lo que el servidor rechazó no se reintenta hasta que se vuelva a cambiar. */
export function listOutbox(db: SqlDb, limit = 50): CrmOutboxRow[] {
  return db
    .getAllSync<{ id: string; tbl: string; row_id: string; op: string; payload: string; created_at: string; retries: number }>(
      "SELECT id, tbl, row_id, op, payload, created_at, retries FROM outbox WHERE scope = 'crm' AND last_error IS NULL ORDER BY created_at ASC LIMIT ?",
      [limit],
    )
    .map((r) => ({
      id: r.id,
      tbl: r.tbl,
      row_id: r.row_id,
      op: r.op === "delete" ? "delete" : "upsert",
      payload: JSON.parse(r.payload || "{}") as Record<string, unknown>,
      created_at: r.created_at,
      retries: r.retries,
    }));
}

/** Lo que falta por subir (sin contar lo que el servidor rechazó). */
export function countOutbox(db: SqlDb): number {
  return db.getFirstSync<{ n: number }>("SELECT COUNT(*) as n FROM outbox WHERE scope = 'crm' AND last_error IS NULL")?.n ?? 0;
}

/** Los cambios que el servidor no aceptó, con su motivo. */
export function listRejected(db: SqlDb): { tbl: string; row_id: string; last_error: string }[] {
  return db.getAllSync<{ tbl: string; row_id: string; last_error: string }>(
    "SELECT tbl, row_id, last_error FROM outbox WHERE scope = 'crm' AND last_error IS NOT NULL ORDER BY created_at ASC",
  );
}

/** «Descartar»: deja de intentar subir lo rechazado. La fila sigue en este teléfono. */
export function discardRejected(db: SqlDb): number {
  return db.runSync("DELETE FROM outbox WHERE scope = 'crm' AND last_error IS NOT NULL").changes;
}

/* ── Subir ── */

/** Sube la cola (`crm_sync_push`). Sin red, lanza el error y la cola se queda como estaba. */
export async function pushOutbox(db: SqlDb, rpc: Rpc): Promise<{ pushed: number; rejected: number; assignedNumbers: Record<string, string> }> {
  const batch = listOutbox(db, PUSH_BATCH);
  const assignedNumbers: Record<string, string> = {};
  if (batch.length === 0) return { pushed: 0, rejected: 0, assignedNumbers };

  const toOp = (row: CrmOutboxRow) => ({ table: row.tbl, op: row.op, id: row.row_id, row: row.payload });
  const noteNumbers = (data: unknown) => {
    const results = (data as { results?: { table?: string; id?: string; number?: string }[] } | null)?.results;
    if (!Array.isArray(results)) return;
    for (const r of results) {
      if (r.table === "crm_docs" && r.id && r.number) assignedNumbers[r.id] = r.number;
    }
  };
  // Solo sale de la cola si sigue igual que cuando se leyó (si se volvió a editar, sube después).
  const settle = (rows: CrmOutboxRow[]) => {
    db.withTransactionSync(() => {
      for (const row of rows) {
        const gone = db.runSync("DELETE FROM outbox WHERE id = ? AND created_at = ?", [row.id, row.created_at]).changes;
        if (gone && row.tbl === "crm_settings" && row.op === "upsert") {
          setMeta(db, SETTINGS_BASE_KEY, JSON.stringify(row.payload));
        }
      }
    });
  };

  const all = await rpc("crm_sync_push", { p_ops: batch.map(toOp) });
  if (!all.error) {
    noteNumbers(all.data);
    settle(batch);
    return { pushed: batch.length, rejected: 0, assignedNumbers };
  }
  if (isNetworkError(all.error)) throw new Error(all.error.message || "Sin conexión.");

  // El servidor rechazó el lote: de uno en uno, para apartar solo lo que no acepta.
  let pushed = 0;
  let rejected = 0;
  for (const row of batch) {
    const one = await rpc("crm_sync_push", { p_ops: [toOp(row)] });
    if (!one.error) {
      noteNumbers(one.data);
      settle([row]);
      pushed += 1;
      continue;
    }
    if (isNetworkError(one.error)) throw new Error(one.error.message || "Sin conexión.");
    db.runSync("UPDATE outbox SET retries = retries + 1, last_error = ? WHERE id = ? AND created_at = ?", [
      one.error.message || "El servidor no aceptó el cambio.",
      row.id,
      row.created_at,
    ]);
    rejected += 1;
  }
  return { pushed, rejected, assignedNumbers };
}

/* ── Bajar ── */

/** Lo que se guarda de una fila del pull: el `data` con su id (y número y estado en los documentos). */
export function pulledBody(tbl: string, id: string, r: Record<string, unknown>): Record<string, unknown> {
  if (tbl === "crm_doc_events" || tbl === "crm_doc_shares" || tbl === "crm_doc_payments") return r;
  return {
    ...((r.data && typeof r.data === "object" ? r.data : {}) as Record<string, unknown>),
    ...(tbl !== "crm_settings" ? { id } : {}),
    ...(tbl === "crm_docs" && r.number ? { number: r.number } : {}),
    ...(tbl === "crm_docs" && r.status ? { status: r.status } : {}),
  };
}

/** Baja lo cambiado desde los cursores guardados (`crm_sync_pull`) sin pisar lo que está en la cola. */
export async function pullDelta(db: SqlDb, rpc: Rpc, tables: string[]): Promise<number> {
  let cursors: Record<string, string> = {};
  try {
    cursors = JSON.parse(getMeta(db, CURSORS_KEY) || "{}") as Record<string, string>;
  } catch {
    cursors = {};
  }
  let changed = 0;
  for (let guard = 0; guard < 12; guard += 1) {
    const { data, error } = await rpc("crm_sync_pull", { p_cursors: cursors, p_limit: 500 });
    if (error) throw new Error(error.message || "No se pudo bajar.");
    const payload = data as { tables?: Record<string, Record<string, unknown>[]>; has_more?: Record<string, boolean> } | null;
    if (!payload?.tables) break;
    // Lo que espera subir en la cola no se pisa (sube después y vuelve a bajar).
    const pending = new Map<string, { id: string; op: string; payload: string }>();
    for (const r of db.getAllSync<{ id: string; tbl: string; row_id: string; op: string; payload: string }>(
      "SELECT id, tbl, row_id, op, payload FROM outbox WHERE scope = 'crm'",
    )) {
      pending.set(`${r.tbl}:${r.row_id}`, r);
    }
    let anyMore = false;
    db.withTransactionSync(() => {
      for (const tbl of tables) {
        if (payload.has_more?.[tbl]) anyMore = true;
        for (const r of payload.tables?.[tbl] || []) {
          const id = String(r.id || "");
          if (!id) continue;
          const stamp = String(r.server_updated_at || "");
          if (stamp && (!cursors[tbl] || stamp > cursors[tbl])) cursors[tbl] = stamp;
          const body = pulledBody(tbl, id, r);
          const mine = pending.get(`${tbl}:${id}`);
          let next: unknown = body;
          if (tbl === "crm_settings") {
            // Los ajustes van todos en una fila: si hay cambios de aquí, se juntan clave a clave con
            // lo nuevo del servidor y lo que sube ya va junto.
            if (mine && mine.op === "upsert") {
              let local: unknown = {};
              try {
                local = JSON.parse(mine.payload || "{}");
              } catch {
                local = {};
              }
              let base: unknown = null;
              try {
                base = JSON.parse(getMeta(db, SETTINGS_BASE_KEY) || "null");
              } catch {
                base = null;
              }
              next = base ? merge3(base, local, body) : fillMissing(body, local);
              db.runSync("UPDATE outbox SET payload = ? WHERE id = ?", [JSON.stringify(next), mine.id]);
            }
            setMeta(db, SETTINGS_BASE_KEY, JSON.stringify(body));
          } else if (mine) {
            // Cambiado aquí y aún sin subir: se queda lo de aquí.
            continue;
          }
          db.runSync(
            "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at) VALUES (?, ?, ?, ?, ?) ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, server_updated_at = excluded.server_updated_at, deleted_at = excluded.deleted_at",
            [tbl, id, JSON.stringify(next), stamp, r.deleted_at ? String(r.deleted_at) : null],
          );
          changed += 1;
        }
      }
      setMeta(db, CURSORS_KEY, JSON.stringify(cursors));
    });
    if (!anyMore) break;
  }
  return changed;
}
