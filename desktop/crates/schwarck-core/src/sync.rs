//! Cliente de sincronización Supabase (Auth + RPCs `crm_sync_pull` / `crm_sync_push`).
//! Comparte contrato con `shared/sync-contract.json` y `mobile/src/lib/sync/crm-sync.ts`.

use crate::db::LocalDb;
use crate::{CoreError, DEFAULT_SUPABASE_URL, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::Duration;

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

/// La sesión se renueva de una en una: la llave de renovar vale una sola vez, y si dos partes de la
/// app la usaran a la vez, la segunda cerraría la sesión.
static RENEW: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Si el error es de una sesión caducada (vale la pena renovarla y repetir).
pub fn session_expired(e: &CoreError) -> bool {
    match e {
        CoreError::Api { status, message } => {
            let m = message.to_ascii_lowercase();
            *status == 401 || m.contains("jwt") || m.contains("expired") || m.contains("invalid token")
        }
        _ => false,
    }
}

/// Cómo salió una sincronización completa.
#[derive(Debug, Clone)]
pub enum SyncOutcome {
    Done(SyncReport),
    /// No se llegó al servidor: se vuelve a intentar solo.
    Offline,
    /// No hay sesión o ya no se puede renovar: hay que entrar otra vez.
    SignedOut,
    Failed(String),
}

impl SyncOutcome {
    fn of(e: CoreError) -> Self {
        match e {
            CoreError::Http(h) if !h.is_decode() && !h.is_builder() => Self::Offline,
            CoreError::Api { status: 502..=504, .. } => Self::Offline,
            e => Self::Failed(e.to_string()),
        }
    }
}

/// Sincroniza con la sesión guardada; si caducó, la renueva una vez y repite.
pub async fn sync_saved(db: &LocalDb, mut client: SupabaseClient) -> SyncOutcome {
    let Ok(Some(sess)) = db.load_auth_session() else { return SyncOutcome::SignedOut };
    client.set_access_token(Some(sess.access_token));
    match client.sync_crm(db).await {
        Ok(r) => return SyncOutcome::Done(r),
        Err(e) if session_expired(&e) => {}
        Err(e) => return SyncOutcome::of(e),
    }
    match client.renew_saved_session(db).await {
        Ok(()) => match client.sync_crm(db).await {
            Ok(r) => SyncOutcome::Done(r),
            Err(e) => SyncOutcome::of(e),
        },
        Err(e) => match SyncOutcome::of(e) {
            SyncOutcome::Offline => SyncOutcome::Offline,
            _ => SyncOutcome::SignedOut,
        },
    }
}

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub pushed: usize,
    /// Filas que cambiaron en este equipo (las que bajaron iguales no cuentan).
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
            // Con límite: una conexión que se queda colgada no puede dejar la sincronización parada.
            http: Client::builder().connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(60)).build().unwrap_or_default(),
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

    /// Renueva la sesión guardada y la deja puesta. Si otra parte de la app ya la renovó mientras
    /// tanto, usa esa; si se cerró la sesión, no la revive.
    pub async fn renew_saved_session(&mut self, db: &LocalDb) -> Result<()> {
        let _turn = RENEW.lock().await;
        let gone = || CoreError::Other("Inicia sesión con tu cuenta del estudio.".into());
        let sess = db.load_auth_session()?.filter(|s| !s.refresh_token.is_empty()).ok_or_else(gone)?;
        if self.access_token.as_deref() != Some(sess.access_token.as_str()) {
            self.access_token = Some(sess.access_token);
            return Ok(());
        }
        let mut renewed = self.refresh_session(&sess.refresh_token).await?;
        renewed.user_email = renewed.user_email.or(sess.user_email);
        if db.load_auth_session()?.is_none_or(|s| s.access_token != sess.access_token) {
            return Err(gone());
        }
        db.save_auth_session(&renewed)
    }

    /// Manda un grupo de cambios. Entran todos o ninguno.
    async fn push_ops(&self, items: &[crate::db::OutboxItem]) -> Result<()> {
        let ops: Vec<Value> = items.iter().map(|i| json!({ "table": i.tbl, "op": i.op, "id": i.row_id, "row": i.payload })).collect();
        self.rest_rpc("crm_sync_push", &json!({ "p_ops": ops })).await.map(|_| ())
    }

    /// Envía las mutaciones en `outbox`. Las tablas que acepta la RPC `crm_sync_push` van por ella,
    /// en lotes de 100 (su máximo); las que tienen su propia tabla con RLS del estudio (anotaciones y
    /// recordatorios) se escriben directo con PostgREST. Una tabla que no se puede subir se queda en
    /// la cola con su error y no frena al resto (antes una anotación tumbaba el lote entero), y si el
    /// servidor rechaza un lote por un solo cambio, suben los demás de uno en uno.
    pub async fn push_crm_outbox(&self, db: &LocalDb) -> Result<usize> {
        let pending = pushable_outbox(db)?;
        if pending.is_empty() {
            return Ok(0);
        }
        let (rpc, direct, unknown) = split_outbox(pending);
        for item in &unknown {
            let _ = db.fail_outbox(item, &format!("La tabla {} no se sube a Supabase.", item.tbl));
        }
        let mut sent = 0;
        // Lo que falla por el contenido de una fila, y no por la sesión, los permisos o el servidor.
        let rejected = |e: &CoreError| matches!(e, CoreError::Api { status, .. } if matches!(status, 400 | 404 | 409 | 422)) && !session_expired(e);
        for chunk in rpc.chunks(PUSH_BATCH) {
            match self.push_ops(chunk).await {
                Ok(()) => {
                    for item in chunk {
                        db.ack_outbox(item)?;
                    }
                    sent += chunk.len();
                }
                Err(e) if rejected(&e) => {
                    for item in chunk {
                        match self.push_ops(std::slice::from_ref(item)).await {
                            Ok(()) => {
                                db.ack_outbox(item)?;
                                sent += 1;
                            }
                            Err(e) if rejected(&e) => db.fail_outbox(item, &e.to_string())?,
                            Err(e) => return Err(e),
                        }
                    }
                }
                Err(e) => return Err(e),
            }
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
                    db.ack_outbox(item)?;
                    sent += 1;
                }
                Err(e) if session_expired(&e) || matches!(e, CoreError::Http(_)) => return Err(e),
                Err(e) => db.fail_outbox(item, &e.to_string())?,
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
                            changed += usize::from(db.apply_pulled_row(tbl, id, row, srv, deleted)?);
                            // El servidor no devuelve cursores: el de cada tabla es la marca más nueva.
                            if !srv.is_empty() && cursors.get(tbl.as_str()).is_none_or(|c| srv > c.as_str()) {
                                cursors.insert(tbl.clone(), srv.to_string());
                            }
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

    /// Ciclo completo: baja lo nuevo (sin pisar lo pendiente de aquí), sube lo de este equipo y, si
    /// subió algo, vuelve a bajar para quedarse con lo que el servidor añadió (los números).
    pub async fn sync_crm(&self, db: &LocalDb) -> Result<SyncReport> {
        let mut pulled = self.pull_crm_delta(db).await?;
        let mut pushed = 0;
        if !pushable_outbox(db)?.is_empty() {
            pushed = self.push_crm_outbox(db).await?;
            pulled += self.pull_crm_delta(db).await?;
        }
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

/// La sincronización entera contra un servidor de mentira que guarda filas y sella la hora.
#[cfg(test)]
mod round_trip_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    type Handler = Box<dyn FnMut(&str, &Value) -> (u16, Value) + Send>;

    /// Atiende en un puerto libre; `handler` recibe la ruta y el cuerpo.
    fn serve(mut handler: Handler) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("puerto");
        let url = format!("http://{}", server.local_addr().expect("dirección"));
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let Ok(mut s) = stream else { continue };
                let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                let (head, size) = loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&raw[..i]).to_string();
                        let size = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0usize);
                        break (head, i + 4 + size);
                    }
                    if n == 0 {
                        break (String::new(), 0);
                    }
                };
                while raw.len() < size {
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                let path = head.split_whitespace().nth(1).unwrap_or_default().to_string();
                let start = head.len() + 4;
                let body = raw.get(start..).and_then(|b| serde_json::from_slice(b).ok()).unwrap_or(Value::Null);
                let (status, out) = handler(&path, &body);
                let text = out.to_string();
                let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}", text.len());
            }
        });
        url
    }

    #[derive(Default)]
    struct Remote {
        rows: Vec<(String, String, Value, String)>,
        clock: u32,
        pushes: Vec<usize>,
        renewals: usize,
    }

    impl Remote {
        fn put(&mut self, tbl: &str, id: &str, data: Value) {
            self.clock += 1;
            let at = format!("2026-12-12T10:00:{:02}+00:00", self.clock);
            self.rows.retain(|r| !(r.0 == tbl && r.1 == id));
            self.rows.push((tbl.into(), id.into(), data, at));
        }
        fn get(&self, id: &str) -> Option<&Value> {
            self.rows.iter().find(|r| r.1 == id).map(|r| &r.2)
        }
        fn pull(&self, body: &Value) -> Value {
            let mut tables = Map::new();
            for (tbl, id, data, at) in &self.rows {
                if body["p_cursors"][tbl].as_str().is_none_or(|c| at.as_str() > c) {
                    tables.entry(tbl.clone()).or_insert_with(|| json!([])).as_array_mut().expect("lista").push(json!({ "id": id, "data": data, "server_updated_at": at, "deleted_at": null }));
                }
            }
            json!({ "tables": tables, "has_more": {} })
        }
    }

    fn run(db: &LocalDb, url: &str) -> SyncOutcome {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
        rt.block_on(sync_saved(db, SupabaseClient::new(url, "anon")))
    }

    fn signed_in(db: &LocalDb, token: &str) {
        db.save_auth_session(&AuthSession { access_token: token.into(), refresh_token: "r1".into(), expires_in: 3600, user_email: Some("a@b.c".into()) }).expect("sesión");
    }

    /// `during` corre dentro de cada subida, como quien sigue escribiendo mientras tanto.
    fn studio(remote: Arc<Mutex<Remote>>, mut during: impl FnMut(&Value) + Send + 'static) -> String {
        serve(Box::new(move |path, body| {
            let mut r = remote.lock().expect("remoto");
            if path.ends_with("crm_sync_pull") {
                return (200, r.pull(body));
            }
            if path.ends_with("crm_sync_push") {
                let ops = body["p_ops"].as_array().cloned().unwrap_or_default();
                r.pushes.push(ops.len());
                if ops.iter().any(|o| o["row"]["price"] == "mal") {
                    return (400, json!({ "code": "22P02", "message": "invalid input syntax for type numeric" }));
                }
                for o in &ops {
                    r.put(o["table"].as_str().unwrap_or_default(), o["id"].as_str().unwrap_or_default(), o["row"].clone());
                }
                during(body);
                return (200, json!({ "results": [] }));
            }
            (200, json!([]))
        }))
    }

    #[test]
    fn what_is_written_during_the_upload_is_not_lost() {
        let db = LocalDb::open_in_memory().expect("db");
        signed_in(&db, "t1");
        let remote = Arc::new(Mutex::new(Remote::default()));
        let (live, mut once) = (db.clone(), true);
        let url = studio(remote.clone(), move |_| {
            if std::mem::take(&mut once) {
                live.upsert_crm_local("crm_tasks", "t", &json!({ "id": "t", "title": "Segunda" })).expect("edit");
            }
        });
        db.upsert_crm_local("crm_tasks", "t", &json!({ "id": "t", "title": "Primera" })).expect("edit");
        assert!(matches!(run(&db, &url), SyncOutcome::Done(ref r) if r.pushed == 1 && r.remaining_outbox == 1));
        assert_eq!(remote.lock().unwrap().get("t").unwrap()["title"], "Primera");
        assert_eq!(db.get_crm_row("crm_tasks", "t").unwrap().unwrap()["title"], "Segunda", "al bajar no se pisa lo recién escrito");
        assert!(matches!(run(&db, &url), SyncOutcome::Done(ref r) if r.pushed == 1 && r.remaining_outbox == 0));
        assert_eq!(remote.lock().unwrap().get("t").unwrap()["title"], "Segunda");
        assert!(matches!(run(&db, &url), SyncOutcome::Done(ref r) if r.pushed == 0 && r.pulled == 0), "ya están iguales");
    }

    #[test]
    fn one_bad_row_does_not_hold_the_rest_and_the_phone_settings_stay() {
        let db = LocalDb::open_in_memory().expect("db");
        signed_in(&db, "t1");
        let remote = Arc::new(Mutex::new(Remote::default()));
        remote.lock().unwrap().put("crm_settings", "default", json!({ "name": "Antes", "phone": "1" }));
        let url = studio(remote.clone(), |_| {});
        assert!(matches!(run(&db, &url), SyncOutcome::Done(ref r) if r.pulled == 1));
        // El teléfono cambia el nombre; aquí, el número. Y una fila que el servidor no entiende.
        remote.lock().unwrap().put("crm_settings", "default", json!({ "name": "Schwarck", "phone": "1" }));
        db.upsert_crm_local("crm_settings", "default", &json!({ "name": "Antes", "phone": "2" })).unwrap();
        db.upsert_crm_local("crm_catalog", "malo", &json!({ "id": "malo", "price": "mal" })).unwrap();
        db.upsert_crm_local("crm_tasks", "buena", &json!({ "id": "buena", "title": "Sube" })).unwrap();
        assert!(matches!(run(&db, &url), SyncOutcome::Done(ref r) if r.pushed == 2 && r.remaining_outbox == 1));
        let r = remote.lock().unwrap();
        assert_eq!(r.get("default"), Some(&json!({ "name": "Schwarck", "phone": "2" })));
        assert!(r.get("buena").is_some() && r.get("malo").is_none());
        assert_eq!(r.pushes, [3, 1, 1, 1]);
        let bad = db.rejected_outbox().unwrap();
        assert_eq!((bad.len(), bad[0].row_id.as_str()), (1, "malo"));
        assert!(bad[0].last_error.as_deref().is_some_and(|e| e.contains("numeric")));
        assert_eq!(db.fresh_outbox().unwrap().0, 0);
    }

    #[test]
    fn a_stale_session_is_renewed_once_and_a_dead_one_asks_to_sign_in() {
        let remote = Arc::new(Mutex::new(Remote::default()));
        let url = {
            let remote = remote.clone();
            serve(Box::new(move |path, body| {
                let mut r = remote.lock().unwrap();
                if path.contains("grant_type=refresh_token") {
                    r.renewals += 1;
                    // Cada llave de renovar vale una vez.
                    return if r.renewals == 1 && body["refresh_token"] == "r1" { (200, json!({ "access_token": "t2", "refresh_token": "r2", "expires_in": 3600, "user": {} })) } else { (400, json!({ "msg": "Invalid Refresh Token: Already Used" })) };
                }
                if path.ends_with("crm_sync_pull") && r.renewals == 0 {
                    return (401, json!({ "code": "PGRST303", "message": "JWT expired" }));
                }
                if path.ends_with("crm_sync_pull") { (200, r.pull(body)) } else { (200, json!([])) }
            }))
        };
        let db = LocalDb::open_in_memory().expect("db");
        signed_in(&db, "t1");
        assert!(matches!(run(&db, &url), SyncOutcome::Done(_)));
        let s = db.load_auth_session().unwrap().unwrap();
        assert_eq!((s.access_token.as_str(), s.refresh_token.as_str(), s.user_email.as_deref()), ("t2", "r2", Some("a@b.c")));
        // Otra parte de la app que aún tenía la llave vieja usa la nueva, sin gastar otra.
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut other = SupabaseClient::new(url.clone(), "anon");
        other.set_access_token(Some("t1".into()));
        rt.block_on(other.renew_saved_session(&db)).expect("la ya renovada");
        assert_eq!((other.bearer(), remote.lock().unwrap().renewals), ("t2", 1));
        // Con la llave gastada no se borra nada: se pide entrar otra vez.
        remote.lock().unwrap().renewals = 1;
        assert!(rt.block_on(other.renew_saved_session(&db)).is_err());
        assert!(db.load_auth_session().unwrap().is_some());
        // Sin sesión, y sin nadie al otro lado.
        assert!(matches!(run(&LocalDb::open_in_memory().unwrap(), &url), SyncOutcome::SignedOut));
        assert!(matches!(run(&db, "http://127.0.0.1:9"), SyncOutcome::Offline));
    }
}
