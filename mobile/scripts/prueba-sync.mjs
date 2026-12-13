// Prueba de la sincronización del Negocio en el teléfono, sin red y sin tocar datos: SQLite real
// (el de Node) y un servidor de mentira que hace lo mismo que `crm_sync_push` y `crm_sync_pull`.
//
//   node --experimental-strip-types mobile/scripts/prueba-sync.mjs
//
// Comprueba los fallos que tenía el teléfono y ya arregló el escritorio: un cambio hecho mientras
// subía se daba por subido; al bajar se pisaba lo pendiente; un cambio malo frenaba su lote; y los
// ajustes del negocio se subían enteros.

import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";

import {
  applyLocalMutation,
  countOutbox,
  listRejected,
  merge3,
  fillMissing,
  pullDelta,
  pushOutbox,
} from "../src/lib/sync/crm-sync-core.ts";

const TABLES = ["crm_settings", "crm_customers", "crm_docs"];

function makeDb() {
  const d = new DatabaseSync(":memory:");
  d.exec(`
    CREATE TABLE sync_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
    CREATE TABLE crm_rows (tbl TEXT NOT NULL, id TEXT NOT NULL, json TEXT NOT NULL, server_updated_at TEXT NOT NULL DEFAULT '', deleted_at TEXT, PRIMARY KEY (tbl, id));
    CREATE TABLE outbox (id TEXT PRIMARY KEY NOT NULL, scope TEXT NOT NULL, tbl TEXT NOT NULL, row_id TEXT NOT NULL, op TEXT NOT NULL, payload TEXT NOT NULL, created_at TEXT NOT NULL, retries INTEGER NOT NULL DEFAULT 0, last_error TEXT);
  `);
  return {
    raw: d,
    runSync: (sql, params = []) => ({ changes: Number(d.prepare(sql).run(...params).changes) }),
    getAllSync: (sql, params = []) => d.prepare(sql).all(...params),
    getFirstSync: (sql, params = []) => d.prepare(sql).get(...params) ?? null,
    withTransactionSync: (fn) => {
      d.exec("BEGIN");
      try {
        fn();
        d.exec("COMMIT");
      } catch (e) {
        d.exec("ROLLBACK");
        throw e;
      }
    },
  };
}

/** Un Supabase de mentira: filas con su `data` y su sello de tiempo, como las tablas `crm_*`. */
function makeServer() {
  let clock = 0;
  const stamp = () => `2026-12-13T00:00:${String(++clock).padStart(2, "0")}.000Z`;
  const tables = new Map();
  const put = (tbl, id, data) => {
    if (!tables.has(tbl)) tables.set(tbl, new Map());
    tables.get(tbl).set(id, { id, data, server_updated_at: stamp(), deleted_at: null });
  };
  const server = {
    tables,
    put,
    offline: false,
    /** Se llama justo antes de responder a una subida (para editar «mientras sube»). */
    beforePushReply: null,
    get: (tbl, id) => tables.get(tbl)?.get(id)?.data,
    rpc: async (name, args) => {
      if (server.offline) return { data: null, error: { code: "", message: "TypeError: Network request failed" } };
      if (name === "crm_sync_push") {
        // Como la función de verdad: todo el lote o nada.
        if (args.p_ops.some((o) => o.row && o.row.malo)) return { data: null, error: { code: "P0001", message: "Fila no válida" } };
        for (const o of args.p_ops) {
          if (o.op === "delete") {
            const row = tables.get(o.table)?.get(o.id);
            if (row) Object.assign(row, { deleted_at: stamp(), server_updated_at: stamp() });
          } else put(o.table, o.id, o.row);
        }
        if (server.beforePushReply) {
          const f = server.beforePushReply;
          server.beforePushReply = null;
          f();
        }
        return { data: { results: [] }, error: null };
      }
      if (name === "crm_sync_pull") {
        const out = {};
        for (const tbl of TABLES) {
          const after = args.p_cursors[tbl] || "";
          out[tbl] = [...(tables.get(tbl)?.values() || [])].filter((r) => r.server_updated_at > after);
        }
        return { data: { tables: out, has_more: {} }, error: null };
      }
      return { data: null, error: { code: "42883", message: `No existe ${name}` } };
    },
  };
  return server;
}

const local = (db, tbl, id) => JSON.parse(db.getFirstSync("SELECT json FROM crm_rows WHERE tbl = ? AND id = ?", [tbl, id])?.json || "null");
let n = 0;
const now = () => `2026-12-13T10:00:${String(++n).padStart(2, "0")}.000Z`;
let groups = 0;
const group = async (name, fn) => {
  await fn();
  groups += 1;
  console.log(`ok · ${name}`);
};

await group("los ajustes se juntan clave a clave", () => {
  const base = { name: "Antes", phone: "1", tax: 16 };
  const mine = { name: "Antes", phone: "2", tax: 16 };
  const theirs = { name: "Schwarck", phone: "1" };
  assert.deepEqual(merge3(base, mine, theirs), { name: "Schwarck", phone: "2" });
  assert.deepEqual(merge3(base, { ...base, name: "Mío" }, { ...base, name: "Suyo" }), { ...base, name: "Mío" });
  assert.deepEqual(fillMissing({ name: "Servidor" }, { name: "Aquí", extra: 1 }), { name: "Servidor", extra: 1 });
});

await group("un cambio hecho mientras sube no se da por subido", async () => {
  const db = makeDb();
  const sv = makeServer();
  applyLocalMutation(db, "crm_customers", "c1", "upsert", { id: "c1", name: "Ana" }, now());
  sv.beforePushReply = () => applyLocalMutation(db, "crm_customers", "c1", "upsert", { id: "c1", name: "Ana María" }, now());
  const r = await pushOutbox(db, sv.rpc);
  assert.equal(r.pushed, 1);
  assert.equal(countOutbox(db), 1, "la edición nueva sigue en la cola");
  await pushOutbox(db, sv.rpc);
  assert.equal(sv.get("crm_customers", "c1").name, "Ana María");
  assert.equal(countOutbox(db), 0);
});

await group("al bajar no se pisa lo que espera subir", async () => {
  const db = makeDb();
  const sv = makeServer();
  sv.put("crm_customers", "c1", { id: "c1", name: "Del escritorio" });
  applyLocalMutation(db, "crm_customers", "c1", "upsert", { id: "c1", name: "Del teléfono" }, now());
  await pullDelta(db, sv.rpc, TABLES);
  assert.equal(local(db, "crm_customers", "c1").name, "Del teléfono");
  // Un borrado pendiente tampoco resucita.
  applyLocalMutation(db, "crm_customers", "c2", "upsert", { id: "c2", name: "Borrar" }, now());
  await pushOutbox(db, sv.rpc);
  applyLocalMutation(db, "crm_customers", "c2", "delete", undefined, now());
  sv.put("crm_customers", "c2", { id: "c2", name: "Otra vez" });
  await pullDelta(db, sv.rpc, TABLES);
  assert.ok(db.getFirstSync("SELECT deleted_at FROM crm_rows WHERE tbl = 'crm_customers' AND id = 'c2'").deleted_at, "sigue borrado aquí");
  // Una vez subido, lo siguiente que baja ya entra.
  await pushOutbox(db, sv.rpc);
  sv.put("crm_customers", "c1", { id: "c1", name: "Nuevo del escritorio" });
  await pullDelta(db, sv.rpc, TABLES);
  assert.equal(local(db, "crm_customers", "c1").name, "Nuevo del escritorio");
});

await group("un cambio malo no frena al resto y se aparta con su motivo", async () => {
  const db = makeDb();
  const sv = makeServer();
  applyLocalMutation(db, "crm_customers", "a", "upsert", { id: "a", name: "Uno" }, now());
  applyLocalMutation(db, "crm_customers", "b", "upsert", { id: "b", malo: true }, now());
  applyLocalMutation(db, "crm_customers", "c", "upsert", { id: "c", name: "Tres" }, now());
  const r = await pushOutbox(db, sv.rpc);
  assert.deepEqual([r.pushed, r.rejected], [2, 1]);
  assert.equal(sv.get("crm_customers", "a").name, "Uno");
  assert.equal(sv.get("crm_customers", "c").name, "Tres");
  assert.equal(countOutbox(db), 0, "lo rechazado no se reintenta solo");
  assert.equal(listRejected(db)[0].last_error, "Fila no válida");
  // Al corregirlo, vuelve a intentarse.
  applyLocalMutation(db, "crm_customers", "b", "upsert", { id: "b", name: "Dos" }, now());
  assert.equal(countOutbox(db), 1);
  await pushOutbox(db, sv.rpc);
  assert.equal(sv.get("crm_customers", "b").name, "Dos");
  assert.equal(listRejected(db).length, 0);
});

await group("los ajustes del negocio no pisan lo que cambió el escritorio", async () => {
  const db = makeDb();
  const sv = makeServer();
  sv.put("crm_settings", "default", { name: "Antes", phone: "1" });
  await pullDelta(db, sv.rpc, TABLES);
  sv.put("crm_settings", "default", { name: "Schwarck", phone: "1" }); // el escritorio cambia el nombre
  applyLocalMutation(db, "crm_settings", "default", "upsert", { name: "Antes", phone: "2" }, now()); // el teléfono, el teléfono
  await pullDelta(db, sv.rpc, TABLES);
  await pushOutbox(db, sv.rpc);
  assert.deepEqual(sv.get("crm_settings", "default"), { name: "Schwarck", phone: "2" });
});

await group("sin red no se pierde nada ni cuenta como rechazo", async () => {
  const db = makeDb();
  const sv = makeServer();
  applyLocalMutation(db, "crm_customers", "x", "upsert", { id: "x", name: "Sin red" }, now());
  sv.offline = true;
  await assert.rejects(() => pushOutbox(db, sv.rpc));
  assert.equal(countOutbox(db), 1);
  assert.equal(listRejected(db).length, 0);
  sv.offline = false;
  await pushOutbox(db, sv.rpc);
  assert.equal(sv.get("crm_customers", "x").name, "Sin red");
});

console.log(`\n${groups} grupos de pruebas en verde.`);
