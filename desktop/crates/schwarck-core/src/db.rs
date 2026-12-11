//! Motor SQLite WAL local (`schwarck_v2.db`).
//! Esquema 100 % simétrico con `mobile/src/lib/sync/db.ts`.

use crate::Result;
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex};

const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA temp_store = MEMORY;

CREATE TABLE IF NOT EXISTS sync_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS crm_rows (
  tbl TEXT NOT NULL,
  id TEXT NOT NULL,
  json TEXT NOT NULL,
  server_updated_at TEXT NOT NULL DEFAULT '',
  deleted_at TEXT,
  PRIMARY KEY (tbl, id)
);

CREATE INDEX IF NOT EXISTS idx_crm_rows_tbl_active
  ON crm_rows(tbl) WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS portal_cache (
  client_id TEXT PRIMARY KEY,
  json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS outbox (
  id TEXT PRIMARY KEY,
  scope TEXT NOT NULL,
  tbl TEXT NOT NULL,
  row_id TEXT NOT NULL,
  op TEXT NOT NULL,
  payload TEXT NOT NULL,
  created_at TEXT NOT NULL,
  retries INTEGER NOT NULL DEFAULT 0,
  last_error TEXT
);

CREATE INDEX IF NOT EXISTS idx_outbox_scope_created
  ON outbox(scope, created_at);

CREATE TABLE IF NOT EXISTS media_outbox (
  id TEXT PRIMARY KEY,
  bucket TEXT NOT NULL,
  local_uri TEXT NOT NULL,
  storage_path TEXT NOT NULL,
  mime TEXT NOT NULL,
  outbox_id TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_messages (
  id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  author TEXT NOT NULL,
  body TEXT NOT NULL DEFAULT '',
  reply_to_id TEXT,
  audio_path TEXT,
  duration_ms INTEGER,
  converted_task_id TEXT,
  created_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS chat_messages_fts
  USING fts5(id UNINDEXED, author, body);
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: String,
    pub scope: String,
    pub tbl: String,
    pub row_id: String,
    pub op: String,
    pub payload: Value,
    pub created_at: String,
    pub retries: i64,
    pub last_error: Option<String>,
}

/// Marca de la primera descarga completa de la cuenta (`pull_crm_delta` sin errores).
pub const PULLED_ONCE_META_KEY: &str = "crm:pulled_once";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalDbStats {
    pub crm_active_rows: u64,
    pub portal_cached_clients: u64,
    pub pending_outbox: u64,
    pub pending_media: u64,
    pub journal_mode: String,
}

/// Handle thread-safe a la base SQLite WAL local.
#[derive(Clone)]
pub struct LocalDb {
    conn: Arc<Mutex<Connection>>,
}

impl LocalDb {
    /// Abre (o crea) la base SQLite en disco en modo WAL.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Abre una base SQLite en memoria (ideal para pruebas unitarias).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let val = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![key],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(val)
    }

    /// Ya se descargó la cuenta del servidor al menos una vez (lo que crea la web ya está aquí).
    pub fn crm_pulled_once(&self) -> bool {
        // Las versiones de antes solo guardaban los cursores de cada descarga.
        [PULLED_ONCE_META_KEY, crate::sync::CURSORS_META_KEY].iter().any(|k| self.get_meta(k).ok().flatten().is_some())
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        conn.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Inserta o actualiza una fila CRM y registra la mutación en `outbox` en una sola transacción.
    pub fn upsert_crm_local(&self, tbl: &str, row_id: &str, payload: &Value) -> Result<String> {
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(payload)?;
        let outbox_id = format!("crm:{tbl}:{row_id}");

        let mut conn = self.conn.lock().expect("sqlite lock poisoned");
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, NULL)
             ON CONFLICT(tbl, id) DO UPDATE SET json = excluded.json, deleted_at = NULL",
            params![tbl, row_id, json, now],
        )?;
        tx.execute(
            "INSERT INTO outbox (id, scope, tbl, row_id, op, payload, created_at, retries, last_error)
             VALUES (?1, 'crm', ?2, ?3, 'upsert', ?4, ?5, 0, NULL)
             ON CONFLICT(id) DO UPDATE SET op = 'upsert', payload = excluded.payload, created_at = excluded.created_at, last_error = NULL",
            params![outbox_id, tbl, row_id, json, now],
        )?;
        tx.commit()?;
        Ok(outbox_id)
    }

    /// Marca soft-delete en SQLite y encola la baja en `outbox` en la misma transacción.
    pub fn delete_crm_local(&self, tbl: &str, row_id: &str) -> Result<String> {
        let now = Utc::now().to_rfc3339();
        let outbox_id = format!("crm:{tbl}:{row_id}");

        let mut conn = self.conn.lock().expect("sqlite lock poisoned");
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE crm_rows SET deleted_at = ?1 WHERE tbl = ?2 AND id = ?3",
            params![now, tbl, row_id],
        )?;
        tx.execute(
            "INSERT INTO outbox (id, scope, tbl, row_id, op, payload, created_at, retries, last_error)
             VALUES (?1, 'crm', ?2, ?3, 'delete', '{}', ?4, 0, NULL)
             ON CONFLICT(id) DO UPDATE SET op = 'delete', payload = '{}', created_at = excluded.created_at, last_error = NULL",
            params![outbox_id, tbl, row_id, now],
        )?;
        tx.commit()?;
        Ok(outbox_id)
    }

    /// Aplica una fila recibida desde `crm_sync_pull` (sin tocar `outbox`). Se guarda como el móvil
    /// (`crm-sync.ts`): el `data` de la fila, suelto, con su `id` (y en los documentos el número y el
    /// estado que da el servidor); los eventos, enlaces y pagos de documentos van tal cual.
    pub fn apply_remote_crm_row(
        &self,
        tbl: &str,
        row_id: &str,
        payload: &Value,
        server_updated_at: &str,
        deleted_at: Option<&str>,
    ) -> Result<()> {
        let json = serde_json::to_string(&pulled_body(tbl, row_id, payload))?;
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        conn.execute(
            "INSERT INTO crm_rows (tbl, id, json, server_updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(tbl, id) DO UPDATE SET
               json = excluded.json,
               server_updated_at = excluded.server_updated_at,
               deleted_at = excluded.deleted_at",
            params![tbl, row_id, json, server_updated_at, deleted_at],
        )?;
        Ok(())
    }

    /// Si la tabla tiene alguna fila, también borrada (para no volver a crear lo que se quitó).
    pub fn has_any_crm_row(&self, tbl: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM crm_rows WHERE tbl = ?1", params![tbl], |r| r.get(0))?;
        Ok(n > 0)
    }

    /// Lee una fila CRM activa por id (`None` si no existe o está borrada).
    pub fn get_crm_row(&self, tbl: &str, row_id: &str) -> Result<Option<Value>> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT json FROM crm_rows WHERE tbl = ?1 AND id = ?2 AND deleted_at IS NULL",
                params![tbl, row_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()).map(|v| unwrap_pulled(tbl, row_id, v)))
    }

    /// Los ajustes guardados del negocio (`crm_settings/default`), sueltos: si la fila viene cruda
    /// del pull (`{ id, data: {..}, server_updated_at }`) se desenvuelve `data`.
    pub fn stored_settings(&self) -> Result<serde_json::Map<String, Value>> {
        Ok(match self.get_crm_row("crm_settings", "default")? {
            Some(Value::Object(mut row)) => match row.remove("data") {
                Some(Value::Object(data)) => data,
                Some(other) => {
                    row.insert("data".into(), other);
                    row
                }
                None => row,
            },
            _ => serde_json::Map::new(),
        })
    }

    /// Fusiona claves en los ajustes del negocio (`crm_settings/default`) sin pisar el resto.
    ///
    /// `crm_sync_push` reemplaza `data` entero, igual que la web y el móvil guardan
    /// `state.settings` completo: mandar solo la clave que cambió borraría en el servidor el
    /// nombre, el RIF, el estilo y los términos del negocio. Acepta la fila suelta (forma de la
    /// web y el móvil) o tal como la deja el pull (`{ id, data: {..}, server_updated_at }`), y
    /// siempre escribe los ajustes sueltos con su `updatedAt` nuevo.
    pub fn merge_crm_settings(&self, patch: serde_json::Map<String, Value>) -> Result<Value> {
        let mut base = self.stored_settings()?;
        for (k, v) in patch {
            base.insert(k, v);
        }
        base.insert("updatedAt".into(), Value::String(Utc::now().to_rfc3339()));
        let merged = Value::Object(base);
        self.upsert_crm_local("crm_settings", "default", &merged)?;
        Ok(merged)
    }

    /// Lista todas las filas activas (`deleted_at IS NULL`) de una tabla CRM.
    pub fn list_crm_rows(&self, tbl: &str) -> Result<Vec<Value>> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, json FROM crm_rows WHERE tbl = ?1 AND deleted_at IS NULL ORDER BY server_updated_at DESC",
        )?;
        let rows = stmt.query_map(params![tbl], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for item in rows {
            let (id, raw) = item?;
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                out.push(unwrap_pulled(tbl, &id, v));
            }
        }
        Ok(out)
    }

    pub fn list_outbox(&self, scope: &str) -> Result<Vec<OutboxItem>> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, scope, tbl, row_id, op, payload, created_at, retries, last_error
             FROM outbox WHERE scope = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![scope], |r| {
            let raw_payload: String = r.get(5)?;
            Ok(OutboxItem {
                id: r.get(0)?,
                scope: r.get(1)?,
                tbl: r.get(2)?,
                row_id: r.get(3)?,
                op: r.get(4)?,
                payload: serde_json::from_str(&raw_payload).unwrap_or(Value::Null),
                created_at: r.get(6)?,
                retries: r.get(7)?,
                last_error: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn ack_outbox(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        conn.execute("DELETE FROM outbox WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn fail_outbox(&self, id: &str, err: &str) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        conn.execute(
            "UPDATE outbox SET retries = retries + 1, last_error = ?1 WHERE id = ?2",
            params![err, id],
        )?;
        Ok(())
    }

    pub fn stats(&self) -> Result<LocalDbStats> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        let crm_active_rows = conn.query_row(
            "SELECT COUNT(*) FROM crm_rows WHERE deleted_at IS NULL",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64;
        let portal_cached_clients = conn.query_row(
            "SELECT COUNT(*) FROM portal_cache",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64;
        let pending_outbox = conn.query_row(
            "SELECT COUNT(*) FROM outbox",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64;
        let pending_media = conn.query_row(
            "SELECT COUNT(*) FROM media_outbox WHERE status != 'done'",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64;
        let journal_mode: String =
            conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;

        Ok(LocalDbStats {
            crm_active_rows,
            portal_cached_clients,
            pending_outbox,
            pending_media,
            journal_mode,
        })
    }

    pub fn wipe_all(&self) -> Result<()> {
        let conn = self.conn.lock().expect("sqlite lock poisoned");
        conn.execute_batch(
            "DELETE FROM sync_meta; DELETE FROM crm_rows; DELETE FROM portal_cache; DELETE FROM outbox; DELETE FROM media_outbox; DELETE FROM chat_messages; DELETE FROM chat_messages_fts;",
        )?;
        Ok(())
    }

    pub(crate) fn conn(&self) -> &Arc<Mutex<Connection>> {
        &self.conn
    }
}

/// Una fila tal como la manda `crm_sync_pull` (`{ id, data: {..}, server_updated_at, … }`).
fn is_server_row(v: &Value) -> bool {
    v.get("data").is_some_and(Value::is_object) && v.get("server_updated_at").is_some()
}

/// Una fila que un pull anterior guardó cruda se lee suelta.
fn unwrap_pulled(tbl: &str, row_id: &str, v: Value) -> Value {
    if tbl != "crm_settings" && is_server_row(&v) { pulled_body(tbl, row_id, &v) } else { v }
}

/// Lo que se guarda de una fila del pull (`crm-sync.ts:369`). Lo que ya viene suelto (lo que se
/// aplica desde el propio escritorio) se guarda tal cual.
pub fn pulled_body(tbl: &str, row_id: &str, row: &Value) -> Value {
    if matches!(tbl, "crm_doc_events" | "crm_doc_shares" | "crm_doc_payments") || !is_server_row(row) {
        return row.clone();
    }
    let mut body = match row.get("data") {
        Some(Value::Object(m)) => m.clone(),
        _ => serde_json::Map::new(),
    };
    if tbl != "crm_settings" {
        body.insert("id".into(), Value::String(row_id.to_string()));
    }
    if tbl == "crm_docs" {
        for key in ["number", "status"] {
            if let Some(Value::String(v)) = row.get(key)
                && !v.is_empty()
            {
                body.insert(key.into(), Value::String(v.clone()));
            }
        }
    }
    Value::Object(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sqlite_local_upsert_delete_and_outbox_cycle() {
        let db = LocalDb::open_in_memory().expect("open_in_memory");
        let id = db
            .upsert_crm_local(
                "crm_customers",
                "m_test_cust1",
                &json!({ "id": "m_test_cust1", "name": "Acme C.A." }),
            )
            .expect("upsert");
        assert_eq!(id, "crm:crm_customers:m_test_cust1");

        let rows = db.list_crm_rows("crm_customers").expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["name"], "Acme C.A.");

        let outbox = db.list_outbox("crm").expect("outbox");
        assert_eq!(outbox.len(), 1);
        assert_eq!(outbox[0].op, "upsert");

        db.delete_crm_local("crm_customers", "m_test_cust1")
            .expect("delete");
        assert!(db.list_crm_rows("crm_customers").expect("list").is_empty());

        let outbox = db.list_outbox("crm").expect("outbox after delete");
        assert_eq!(outbox.len(), 1);
        assert_eq!(outbox[0].op, "delete");

        db.ack_outbox(&id).expect("ack");
        assert_eq!(db.stats().expect("stats").pending_outbox, 0);
    }

    #[test]
    fn settings_writers_merge_instead_of_wiping_the_business() {
        let db = LocalDb::open_in_memory().expect("open_in_memory");
        // Forma de la web y el móvil: los ajustes sueltos.
        db.upsert_crm_local(
            "crm_settings",
            "default",
            &json!({ "name": "Taller Rivas", "taxId": "J-1", "style": { "accent": "cyan" } }),
        )
        .unwrap();
        db.save_bcv_rate(61.237).unwrap();
        db.save_dnd_prefs(&crate::notifications::DndPrefs::default()).unwrap();
        let row = db.get_crm_row("crm_settings", "default").unwrap().unwrap();
        assert_eq!(row["name"], "Taller Rivas");
        assert_eq!(row["taxId"], "J-1");
        assert_eq!(row["style"]["accent"], "cyan");
        assert_eq!(row["bcv_rate"], 61.24);
        assert!(row.get("quiet_hours").is_some());
        assert!(row["updatedAt"].as_str().is_some_and(|s| !s.is_empty()));

        // Forma del pull (fila cruda del servidor): se desenvuelve `data` y se escribe suelta.
        db.apply_remote_crm_row(
            "crm_settings",
            "default",
            &json!({ "id": "default", "data": { "name": "Otro", "currency": "VES" }, "server_updated_at": "x" }),
            "x",
            None,
        )
        .unwrap();
        db.save_bcv_rate(70.0).unwrap();
        let row = db.get_crm_row("crm_settings", "default").unwrap().unwrap();
        assert_eq!(row["name"], "Otro");
        assert_eq!(row["currency"], "VES");
        assert_eq!(row["bcv_rate"], 70.0);
        assert!(row.get("data").is_none() && row.get("server_updated_at").is_none());
        // Lo que se encola para el servidor es el objeto completo, no solo la tasa.
        let out = db.list_outbox("crm").unwrap();
        let item = out.iter().find(|o| o.tbl == "crm_settings").unwrap();
        assert_eq!(item.payload["name"], "Otro");
    }

    #[test]
    fn pulled_rows_are_stored_flat_like_crm_sync() {
        let db = LocalDb::open_in_memory().expect("db");
        let at = "2026-12-07T10:00:00Z";
        let raw = json!({ "id": "p1", "data": { "name": "Sitio", "rate": 40 }, "server_updated_at": at, "tenant_id": "t" });
        db.apply_remote_crm_row("crm_projects", "p1", &raw, at, None).expect("project");
        assert_eq!(db.list_crm_rows("crm_projects").expect("rows")[0], json!({ "id": "p1", "name": "Sitio", "rate": 40 }));

        let doc = json!({ "id": "d1", "data": { "type": "invoice", "number": "" }, "number": "FAC-2026-0001", "status": "sent", "server_updated_at": at });
        db.apply_remote_crm_row("crm_docs", "d1", &doc, at, None).expect("doc");
        assert_eq!(
            db.get_crm_row("crm_docs", "d1").expect("get"),
            Some(json!({ "id": "d1", "type": "invoice", "number": "FAC-2026-0001", "status": "sent" }))
        );

        // Los pagos de documentos van tal cual; lo que ya viene suelto, también.
        let pay = json!({ "id": "x1", "doc_id": "d1", "data": { "amount": 5 }, "server_updated_at": at });
        db.apply_remote_crm_row("crm_doc_payments", "x1", &pay, at, None).expect("pay");
        assert_eq!(db.get_crm_row("crm_doc_payments", "x1").expect("get"), Some(pay));
        let flat = json!({ "id": "t1", "title": "Hola" });
        db.apply_remote_crm_row("crm_tasks", "t1", &flat, at, None).expect("task");
        assert_eq!(db.get_crm_row("crm_tasks", "t1").expect("get"), Some(flat));

        // Una fila que un pull anterior dejó cruda se lee suelta.
        db.upsert_crm_local("crm_pages", "g1", &json!({ "id": "g1", "data": { "title": "Brief" }, "server_updated_at": at }))
            .expect("old raw");
        assert_eq!(db.list_crm_rows("crm_pages").expect("pages")[0], json!({ "id": "g1", "title": "Brief" }));
    }
}
