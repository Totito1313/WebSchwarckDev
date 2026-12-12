//! Cliente de sincronización Supabase (Auth + RPCs `crm_sync_pull` / `crm_sync_push`).
//! Comparte contrato con `shared/sync-contract.json` y `mobile/src/lib/sync/crm-sync.ts`.

use crate::db::LocalDb;
use crate::{CoreError, DEFAULT_SUPABASE_URL, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub const CURSORS_META_KEY: &str = "crm:sync:cursors:v1";
const AUTH_SESSION_META_KEY: &str = "auth:session:v1";

impl LocalDb {
    pub fn load_auth_session(&self) -> Result<Option<AuthSession>> {
        let raw = self.get_meta(AUTH_SESSION_META_KEY)?;
        Ok(raw.and_then(|s| serde_json::from_str::<AuthSession>(&s).ok()))
    }

    pub fn save_auth_session(&self, session: &AuthSession) -> Result<()> {
        self.set_meta(AUTH_SESSION_META_KEY, &serde_json::to_string(session)?)
    }

    pub fn clear_auth_session(&self) -> Result<()> {
        self.set_meta(AUTH_SESSION_META_KEY, "")
    }
}

#[derive(Debug, Clone)]
pub struct SupabaseClient {
    pub(crate) http: Client,
    pub(crate) base_url: String,
    pub(crate) anon_key: String,
    access_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub user_email: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub pushed: usize,
    pub pulled: usize,
    pub remaining_outbox: usize,
    /// Archivos subidos o borrados en Storage en esta vuelta.
    pub files_sent: usize,
    /// Archivos que siguen en cola (sin conexión o con error).
    pub files_waiting: usize,
}

impl SupabaseClient {
    pub fn new(base_url: impl Into<String>, anon_key: impl Into<String>) -> Self {
        Self {
            http: Client::new(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            anon_key: anon_key.into(),
            access_token: None,
        }
    }

    pub fn for_schwarck(anon_key: impl Into<String>) -> Self {
        Self::new(DEFAULT_SUPABASE_URL, anon_key)
    }

    pub fn set_access_token(&mut self, token: Option<String>) {
        self.access_token = token;
    }

    pub(crate) fn bearer(&self) -> &str {
        self.access_token.as_deref().unwrap_or(&self.anon_key)
    }

    /// Inicia sesión contra Supabase Auth (`/auth/v1/token?grant_type=password`).
    pub async fn sign_in_password(&mut self, email: &str, password: &str) -> Result<AuthSession> {
        let url = format!("{}/auth/v1/token?grant_type=password", self.base_url);
        let res = self
            .http
            .post(&url)
            .header("apikey", &self.anon_key)
            .json(&json!({ "email": email, "password": password }))
            .send()
            .await?;

        let status = res.status().as_u16();
        let body: Value = res.json().await?;
        if status >= 400 {
            let msg = body["error_description"]
                .as_str()
                .or_else(|| body["msg"].as_str())
                .unwrap_or("Error de autenticación")
                .to_string();
            return Err(CoreError::Api { status, message: msg });
        }

        let session = AuthSession {
            access_token: body["access_token"].as_str().unwrap_or_default().to_string(),
            refresh_token: body["refresh_token"].as_str().unwrap_or_default().to_string(),
            expires_in: body["expires_in"].as_i64().unwrap_or(3600),
            user_email: body["user"]["email"].as_str().map(str::to_string),
        };
        self.access_token = Some(session.access_token.clone());
        Ok(session)
    }

    /// Renueva la sesión usando `refresh_token` cuando el JWT caduca.
    pub async fn refresh_session(&mut self, refresh_token: &str) -> Result<AuthSession> {
        let url = format!("{}/auth/v1/token?grant_type=refresh_token", self.base_url);
        let res = self
            .http
            .post(&url)
            .header("apikey", &self.anon_key)
            .json(&json!({ "refresh_token": refresh_token }))
            .send()
            .await?;

        let status = res.status().as_u16();
        let body: Value = res.json().await?;
        if status >= 400 {
            let msg = body["error_description"]
                .as_str()
                .or_else(|| body["msg"].as_str())
                .unwrap_or("Sesión expirada")
                .to_string();
            return Err(CoreError::Api { status, message: msg });
        }
        let session = AuthSession {
            access_token: body["access_token"].as_str().unwrap_or_default().to_string(),
            refresh_token: body["refresh_token"].as_str().unwrap_or_default().to_string(),
            expires_in: body["expires_in"].as_i64().unwrap_or(3600),
            user_email: body["user"]["email"].as_str().map(str::to_string),
        };
        self.access_token = Some(session.access_token.clone());
        Ok(session)
    }

    /// Envía las mutaciones en `outbox`. Las tablas que acepta la RPC `crm_sync_push` van por ella,
    /// en lotes de 100 (su máximo); las que tienen su propia tabla con RLS del estudio (anotaciones y
    /// recordatorios) se escriben directo con PostgREST. Una tabla que no se puede subir se queda en
    /// la cola con su error y no frena al resto (antes una anotación tumbaba el lote entero).
    pub async fn push_crm_outbox(&self, db: &LocalDb) -> Result<usize> {
        let pending = pushable_outbox(db)?;
        if pending.is_empty() {
            return Ok(0);
        }
        let (rpc, direct, unknown) = split_outbox(pending);
        for item in &unknown {
            let _ = db.fail_outbox(&item.id, &format!("La tabla {} no se sube a Supabase.", item.tbl));
        }
        let mut sent = 0;
        let url = format!("{}/rest/v1/rpc/crm_sync_push", self.base_url);
        for chunk in rpc.chunks(PUSH_BATCH) {
            let ops: Vec<Value> = chunk.iter().map(|item| json!({ "table": item.tbl, "op": item.op, "id": item.row_id, "row": item.payload })).collect();
            let res = self.http.post(&url).header("apikey", &self.anon_key).bearer_auth(self.bearer()).json(&json!({ "p_ops": ops })).send().await?;
            let status = res.status().as_u16();
            if status >= 400 {
                let text = res.text().await.unwrap_or_default();
                for item in chunk {
                    let _ = db.fail_outbox(&item.id, &text);
                }
                return Err(CoreError::Api { status, message: text });
            }
            for item in chunk {
                db.ack_outbox(&item.id)?;
            }
            sent += chunk.len();
        }
        // Después de lo del CRM (los recordatorios apuntan a clientes y documentos que ya subieron).
        for item in &direct {
            let done = if item.op == "delete" {
                self.rest_update(&item.tbl, &format!("id=eq.{}", rest_value(&item.row_id)), &json!({ "deleted_at": chrono::Utc::now().to_rfc3339() })).await
            } else {
                self.rest_insert(&item.tbl, &direct_row(&item.tbl, &item.payload), Some("id")).await.map(|_| ())
            };
            match done {
                Ok(()) => {
                    db.ack_outbox(&item.id)?;
                    sent += 1;
                }
                Err(e) => {
                    let _ = db.fail_outbox(&item.id, &e.to_string());
                }
            }
        }
        Ok(sent)
    }

    /// Descarga deltas incrementales (`WHERE server_updated_at > cursor`) mediante `crm_sync_pull`.
    pub async fn pull_crm_delta(&self, db: &LocalDb) -> Result<usize> {
        let mut cursors: HashMap<String, String> = db
            .get_meta(CURSORS_META_KEY)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let url = format!("{}/rest/v1/rpc/crm_sync_pull", self.base_url);
        let mut changed = 0usize;
        // Como el móvil (`crm-sync.ts`): páginas de 500 mientras alguna tabla diga `has_more`.
        for _page in 0..200 {
            let res = self
                .http
                .post(&url)
                .header("apikey", &self.anon_key)
                .bearer_auth(self.bearer())
                .json(&json!({ "p_cursors": cursors, "p_limit": 500 }))
                .send()
                .await?;

            let status = res.status().as_u16();
            let body: Value = res.json().await?;
            if status >= 400 {
                return Err(CoreError::Api {
                    status,
                    message: body.to_string(),
                });
            }

            if let Some(tables) = body.get("tables").and_then(Value::as_object) {
                // El servidor ya conoce los espacios: desde ahora se envían los cambios de `crm_spaces`.
                if tables.contains_key(crate::spaces::SPACES_TABLE) {
                    db.set_meta(crate::spaces::SPACES_READY_META_KEY, "1")?;
                }
                for (tbl, rows_val) in tables {
                    if let Some(rows) = rows_val.as_array() {
                        for row in rows {
                            let id = row
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or("default");
                            let srv = row
                                .get("server_updated_at")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            let deleted = row.get("deleted_at").and_then(Value::as_str);
                            db.apply_remote_crm_row(tbl, id, row, srv, deleted)?;
                            // El servidor no devuelve cursores: el de cada tabla es la marca más nueva.
                            if !srv.is_empty() && cursors.get(tbl.as_str()).is_none_or(|c| srv > c.as_str()) {
                                cursors.insert(tbl.clone(), srv.to_string());
                            }
                            changed += 1;
                        }
                    }
                }
            }

            if let Some(next_cursors) = body.get("cursors").and_then(Value::as_object) {
                for (k, v) in next_cursors {
                    if let Some(ts) = v.as_str() {
                        cursors.insert(k.clone(), ts.to_string());
                    }
                }
            }
            let raw = serde_json::to_string(&cursors)?;
            db.set_meta(CURSORS_META_KEY, &raw)?;
            let more = body.get("has_more").and_then(Value::as_object).is_some_and(|m| m.values().any(|v| v.as_bool() == Some(true)));
            if !more {
                break;
            }
        }
        db.set_meta(crate::db::PULLED_ONCE_META_KEY, &chrono::Utc::now().to_rfc3339())?;

        Ok(changed)
    }

    /// Ciclo completo Offline-First: Push `_outbox` -> Pull delta.
    pub async fn sync_crm(&self, db: &LocalDb) -> Result<SyncReport> {
        let pushed = self.push_crm_outbox(db).await?;
        let pulled = self.pull_crm_delta(db).await?;
        let remaining_outbox = pushable_outbox(db)?.len();
        // Los archivos no frenan los datos: lo que no sube se queda en cola para la próxima vuelta.
        let files_sent = self.flush_media(db).await.unwrap_or(0);
        let _ = self.pull_files(db).await;
        let files_waiting = db.pending_media().map(|v| v.len()).unwrap_or(0);
        Ok(SyncReport {
            pushed,
            pulled,
            remaining_outbox,
            files_sent,
            files_waiting,
        })
    }

    /// Solicita correlativo atómico en Postgres (`crm_issue_doc_number`).
    pub async fn issue_doc_number(&self, doc_id: &str) -> Result<String> {
        let url = format!("{}/rest/v1/rpc/crm_issue_doc_number", self.base_url);
        let mut body = Map::new();
        body.insert("p_doc_id".into(), Value::String(doc_id.into()));
        let res = self
            .http
            .post(&url)
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .json(&Value::Object(body))
            .send()
            .await?;
        let status = res.status().as_u16();
        let val: Value = res.json().await?;
        if status >= 400 {
            return Err(CoreError::Api {
                status,
                message: val.to_string(),
            });
        }
        Ok(val.as_str().unwrap_or_default().to_string())
    }

    /* ── PostgREST (`supabase.from(tabla)`) ─────────────────────────────── */

    fn rest_url(&self, table: &str, query: &str) -> String {
        if query.is_empty() { format!("{}/rest/v1/{table}", self.base_url) } else { format!("{}/rest/v1/{table}?{query}", self.base_url) }
    }

    pub(crate) async fn rest_result(res: reqwest::Response) -> Result<Value> {
        let status = res.status().as_u16();
        let text = res.text().await?;
        let val: Value = if text.trim().is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap_or(Value::String(text)) };
        if status >= 400 {
            let message = val
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| val.get("msg").and_then(Value::as_str))
                .or_else(|| val.get("error_description").and_then(Value::as_str))
                .or_else(|| val.get("error").and_then(Value::as_str))
                .map_or_else(|| val.to_string(), str::to_string);
            return Err(CoreError::Api { status, message });
        }
        Ok(val)
    }

    /// `select` con los filtros de PostgREST en `query` (`select=id,name&archived=eq.false&order=name`).
    pub async fn rest_select(&self, table: &str, query: &str) -> Result<Vec<Value>> {
        let res = self.http.get(self.rest_url(table, query)).header("apikey", &self.anon_key).bearer_auth(self.bearer()).send().await?;
        Ok(match Self::rest_result(res).await? {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        })
    }

    /// `select('id', { count: 'exact', head: true })`: cuántas filas cumplen `query`.
    pub async fn rest_count(&self, table: &str, query: &str) -> Result<usize> {
        let q = if query.is_empty() { "select=id".to_string() } else { format!("select=id&{query}") };
        let res = self
            .http
            .head(self.rest_url(table, &q))
            .header("apikey", &self.anon_key)
            .header("Prefer", "count=exact")
            .bearer_auth(self.bearer())
            .send()
            .await?;
        let status = res.status().as_u16();
        if status >= 400 {
            return Err(CoreError::Api { status, message: format!("No se pudo contar {table}") });
        }
        // «0-9/42» o «*/0».
        let total = res
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        Ok(total)
    }

    /// `insert` (o `upsert` con `on_conflict`): devuelve las filas como quedaron.
    pub async fn rest_insert(&self, table: &str, rows: &Value, on_conflict: Option<&str>) -> Result<Vec<Value>> {
        let (query, prefer) = match on_conflict {
            Some(cols) => (format!("on_conflict={cols}"), "return=representation,resolution=merge-duplicates"),
            None => (String::new(), "return=representation"),
        };
        let res = self
            .http
            .post(self.rest_url(table, &query))
            .header("apikey", &self.anon_key)
            .header("Prefer", prefer)
            .bearer_auth(self.bearer())
            .json(rows)
            .send()
            .await?;
        Ok(match Self::rest_result(res).await? {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        })
    }

    /// `update(patch)` de las filas que cumplen `query` (que nunca va vacía: sin filtro no toca nada).
    pub async fn rest_update(&self, table: &str, query: &str, patch: &Value) -> Result<()> {
        if query.is_empty() {
            return Err(CoreError::Other("Falta el filtro de la actualización.".into()));
        }
        let res = self
            .http
            .patch(self.rest_url(table, query))
            .header("apikey", &self.anon_key)
            .header("Prefer", "return=minimal")
            .bearer_auth(self.bearer())
            .json(patch)
            .send()
            .await?;
        Self::rest_result(res).await.map(|_| ())
    }

    /// `delete()` de las filas que cumplen `query` (nunca vacía).
    pub async fn rest_delete(&self, table: &str, query: &str) -> Result<()> {
        if query.is_empty() {
            return Err(CoreError::Other("Falta el filtro del borrado.".into()));
        }
        let res = self.http.delete(self.rest_url(table, query)).header("apikey", &self.anon_key).bearer_auth(self.bearer()).send().await?;
        Self::rest_result(res).await.map(|_| ())
    }

    /// Llama a una función de la base (`/rest/v1/rpc/<name>`) con la sesión puesta.
    pub async fn rest_rpc(&self, name: &str, args: &Value) -> Result<Value> {
        let res = self.http.post(format!("{}/rest/v1/rpc/{name}", self.base_url)).header("apikey", &self.anon_key).bearer_auth(self.bearer()).json(args).send().await?;
        Self::rest_result(res).await
    }

    /// Llama a una Edge Function (`/functions/v1/<name>`) con la sesión puesta; su error viene en `error`.
    pub async fn function_call(&self, name: &str, body: &Value) -> Result<Value> {
        let res = self
            .http
            .post(format!("{}/functions/v1/{name}", self.base_url))
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .json(body)
            .send()
            .await?;
        Self::rest_result(res).await
    }

    /// `auth.getUser()`: la cuenta de la sesión (con `app_metadata.role`).
    pub async fn auth_user(&self) -> Result<Value> {
        let res = self.http.get(format!("{}/auth/v1/user", self.base_url)).header("apikey", &self.anon_key).bearer_auth(self.bearer()).send().await?;
        Self::rest_result(res).await
    }
}

/// El valor de un filtro sencillo de PostgREST (`id=eq.<v>`, `server_updated_at=gt.<v>`), con lo
/// que rompería la dirección escapado. Va **sin comillas**: ahí PostgREST las toma como parte del
/// valor, así que no encuentra nada y un cambio o un borrado «sale bien» sin tocar ninguna fila.
pub fn rest_value(v: &str) -> String {
    url_escape(v)
}

/// Un valor dentro de una lista (`in.(…)`), donde las comillas sí lo envuelven.
fn rest_quoted(v: &str) -> String {
    let quoted = format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    url_escape(&quoted)
}

/// `in.(a,b,c)` ya escapado.
pub fn rest_in(values: &[&str]) -> String {
    format!("in.({})", values.iter().map(|v| rest_quoted(v)).collect::<Vec<_>>().join(","))
}

fn url_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Lo que se puede enviar ya. Los cambios de espacios esperan a que el servidor tenga la
/// tabla `crm_spaces` (la migración de espacios): si no, el servidor rechazaría el lote entero
/// y no se sincronizaría nada más.
/// Lo más que acepta `crm_sync_push` en una llamada.
const PUSH_BATCH: usize = 100;

/// Las tablas que acepta la RPC `crm_sync_push` (`private.crm_sync_push_tables` y `crm_spaces`).
pub const RPC_PUSH_TABLES: [&str; 20] = [
    "crm_settings",
    "crm_spaces",
    "crm_customers",
    "crm_catalog",
    "crm_paytemplates",
    "crm_docs",
    "crm_doc_payments",
    "crm_doc_shares",
    "crm_doc_events",
    "crm_projects",
    "crm_tasks",
    "crm_time_entries",
    "crm_expenses",
    "crm_vendors",
    "crm_categories",
    "crm_pages",
    "crm_leads",
    "crm_brands",
    "crm_campaigns",
    "crm_posts",
];

/// Las que no pasan por la RPC: se escriben directo (su RLS deja al estudio) y solo con sus columnas.
const DIRECT_PUSH: [(&str, &[&str]); 2] = [
    ("portal_content_annotations", &["id", "content_id", "client_id", "asset_idx", "x", "y", "timestamp_ms", "author", "note", "resolved", "created_at"]),
    ("crm_payment_reminders", &["id", "doc_id", "customer_id", "channel", "amount_usd", "bcv_rate", "amount_ves", "message", "sent_at"]),
];

/// Reparte la cola: lo de la RPC, lo directo y lo que no se sabe subir.
pub(crate) fn split_outbox(items: Vec<crate::db::OutboxItem>) -> (Vec<crate::db::OutboxItem>, Vec<crate::db::OutboxItem>, Vec<crate::db::OutboxItem>) {
    let (mut rpc, mut direct, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
    for it in items {
        if RPC_PUSH_TABLES.contains(&it.tbl.as_str()) {
            rpc.push(it);
        } else if DIRECT_PUSH.iter().any(|(t, _)| *t == it.tbl) {
            direct.push(it);
        } else {
            unknown.push(it);
        }
    }
    (rpc, direct, unknown)
}

/// La fila de una tabla directa con solo sus columnas (lo demás, como el título de la pieza en una
/// anotación, se queda en este equipo).
pub(crate) fn direct_row(table: &str, payload: &Value) -> Value {
    let cols = DIRECT_PUSH.iter().find(|(t, _)| *t == table).map_or(&[][..], |(_, c)| *c);
    let mut out = Map::new();
    if let Some(obj) = payload.as_object() {
        for c in cols {
            if let Some(v) = obj.get(*c).filter(|v| !v.is_null()) {
                out.insert((*c).to_string(), v.clone());
            }
        }
    }
    Value::Object(out)
}

pub(crate) fn pushable_outbox(db: &LocalDb) -> Result<Vec<crate::db::OutboxItem>> {
    let ready = db.get_meta(crate::spaces::SPACES_READY_META_KEY)?.is_some();
    Ok(db.list_outbox("crm")?.into_iter().filter(|i| ready || i.tbl != crate::spaces::SPACES_TABLE).collect())
}

#[cfg(test)]
mod rest_tests {
    use super::*;

    fn item(tbl: &str, id: &str) -> crate::db::OutboxItem {
        crate::db::OutboxItem {
            id: format!("crm:{tbl}:{id}"),
            scope: "crm".into(),
            tbl: tbl.into(),
            row_id: id.into(),
            op: "upsert".into(),
            payload: json!({ "id": id }),
            created_at: String::new(),
            retries: 0,
            last_error: None,
        }
    }

    #[test]
    fn the_outbox_is_split_so_one_table_never_blocks_the_rest() {
        let items = vec![item("crm_customers", "c1"), item("portal_content_annotations", "a1"), item("crm_payment_reminders", "r1"), item("crm_spaces", "s1"), item("tabla_rara", "x1")];
        let (rpc, direct, unknown) = split_outbox(items);
        assert_eq!(rpc.iter().map(|i| i.tbl.as_str()).collect::<Vec<_>>(), vec!["crm_customers", "crm_spaces"]);
        assert_eq!(direct.iter().map(|i| i.tbl.as_str()).collect::<Vec<_>>(), vec!["portal_content_annotations", "crm_payment_reminders"]);
        assert_eq!(unknown.iter().map(|i| i.tbl.as_str()).collect::<Vec<_>>(), vec!["tabla_rara"]);
        // Solo las columnas de la tabla: el título de la pieza no viaja, los nulos tampoco.
        let ann = json!({ "id": "a1", "content_id": "p1", "content_title": "Reel", "x": 0.5, "y": 0.25, "timestamp_ms": null, "note": "Más grande", "resolved": false });
        assert_eq!(direct_row("portal_content_annotations", &ann), json!({ "id": "a1", "content_id": "p1", "x": 0.5, "y": 0.25, "note": "Más grande", "resolved": false }));
        assert_eq!(direct_row("otra", &ann), json!({}));
        assert_eq!(PUSH_BATCH, 100);
    }

    #[test]
    fn filter_values_are_escaped_and_only_lists_are_quoted() {
        assert_eq!(rest_value("abc-1"), "abc-1");
        assert_eq!(rest_value("a,b&c"), "a%2Cb%26c");
        assert_eq!(rest_value("2026-12-11T10:00:00+00:00"), "2026-12-11T10%3A00%3A00%2B00%3A00");
        assert_eq!(rest_quoted("a\"b"), "%22a%5C%22b%22");
        assert_eq!(rest_in(&["x", "y"]), "in.(%22x%22,%22y%22)");
    }
}
