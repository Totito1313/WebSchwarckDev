//! Mi negocio › Conexiones: cómo está todo con lo que habla la app, medido de verdad.
//!
//! - El servidor de Supabase (`/auth/v1/health`) y, con tu sesión, la base (`crm_settings`).
//! - La web (`schwarckdev.com`).
//! - Las funciones de Supabase de las que depende la app (MCP de Negocio y de los portales, la
//!   página pública de documentos y el portal), con un `OPTIONS` que no cambia nada.
//! - El MCP de Negocio: si tiene dirección y cuándo la usó Claude. Y las llaves de la API.
//!
//! Cada prueba lleva su tiempo de respuesta y un límite de 8 s para no dejar la pantalla esperando.

use crate::DEFAULT_SUPABASE_URL;
use crate::db::LocalDb;
use crate::sync::SupabaseClient;
use reqwest::{Client, Method};
use serde_json::Value;
use std::time::{Duration, Instant};

/// La web del estudio.
pub const WEB_URL: &str = "https://schwarckdev.com";

/// Las funciones de Supabase que se comprueban: (nombre, para qué sirve).
pub const FUNCTIONS: [(&str, &str); 5] = [
    ("negocio-mcp", "Claude y el calendario de tus marcas"),
    ("negocio-api", "Las aplicaciones que conectas con una llave"),
    ("portal-mcp", "Claude y el calendario de cada portal"),
    ("public-doc", "La página pública de cada documento"),
    ("portal", "La app de tus clientes"),
];

/// Cuánto se espera a cada prueba.
pub const TIMEOUT: Duration = Duration::from_secs(8);

/// Lo que salió de una prueba.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub ok: bool,
    /// El código HTTP (0 si no hubo respuesta).
    pub status: u16,
    pub ms: u64,
    /// Por qué falló, en palabras (vacío si fue bien).
    pub detail: String,
}

impl Probe {
    fn failed(ms: u64, detail: impl Into<String>) -> Self {
        Self { ok: false, status: 0, ms, detail: detail.into() }
    }

    /// «Responde en 140 ms», «Lenta: 2,3 s» o el fallo.
    pub fn text(&self) -> String {
        if !self.ok {
            return if self.detail.is_empty() { format!("No responde (código {})", self.status) } else { self.detail.clone() };
        }
        if self.ms >= 1500 { format!("Lenta: {:.1} s", self.ms as f64 / 1000.0).replace('.', ",") } else { format!("Responde en {} ms", self.ms) }
    }

    /// Verde, ámbar (lenta) o rojo.
    pub fn level(&self) -> Level {
        if !self.ok {
            Level::Down
        } else if self.ms >= 1500 {
            Level::Slow
        } else {
            Level::Ok
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Slow,
    Down,
}

/// Todo lo que se comprobó.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub server: Option<Probe>,
    /// La base con tu sesión (sin sesión, nada).
    pub database: Option<Probe>,
    pub web: Option<Probe>,
    pub functions: Vec<(&'static str, Probe)>,
    /// `{ active, created_at, last_used_at }` del MCP de Negocio, o nada si no tiene dirección.
    pub negocio_mcp: Option<Value>,
    /// Las llaves de la API de Negocio; nada si no se pudieron leer.
    pub api_keys: Option<Vec<crate::api_keys::ApiKey>>,
    /// El correo de la sesión, si hay.
    pub email: Option<String>,
    /// Por qué no se pudo mirar lo que pide sesión.
    pub session_error: String,
    pub checked_at: i64,
}

impl Report {
    /// Cuántas cosas van bien de las que se miraron.
    pub fn score(&self) -> (usize, usize) {
        let probes: Vec<&Probe> = self.server.iter().chain(self.database.iter()).chain(self.web.iter()).chain(self.functions.iter().map(|(_, p)| p)).collect();
        (probes.iter().filter(|p| p.ok).count(), probes.len())
    }
}

/// Una petición y su tiempo. Cuenta como bien cualquier respuesta por debajo de 500 (un 401 o un
/// 404 también dicen que el servidor está vivo) salvo que se pida `strict`.
pub async fn probe(http: &Client, method: Method, url: &str, headers: &[(&str, &str)], strict: bool) -> Probe {
    let start = Instant::now();
    let mut req = http.request(method, url).timeout(TIMEOUT);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    match req.send().await {
        Ok(res) => {
            let ms = start.elapsed().as_millis() as u64;
            let status = res.status().as_u16();
            let ok = if strict { res.status().is_success() } else { status < 500 };
            let detail = if ok {
                String::new()
            } else {
                match status {
                    401 | 403 => "Sin permiso: vuelve a iniciar sesión".to_string(),
                    _ => format!("Responde con error {status}"),
                }
            };
            Probe { ok, status, ms, detail }
        }
        Err(e) => {
            let ms = start.elapsed().as_millis() as u64;
            let detail = if e.is_timeout() {
                "No contesta (más de 8 s)".to_string()
            } else if e.is_connect() {
                "Sin conexión: revisa tu internet".to_string()
            } else {
                "No se pudo llegar".to_string()
            };
            Probe::failed(ms, detail)
        }
    }
}

/// Todas las pruebas, a la vez donde se puede.
pub async fn check_all(db: &LocalDb, anon_key: &str) -> Report {
    let http = Client::new();
    let base = DEFAULT_SUPABASE_URL;
    let health = format!("{base}/auth/v1/health");
    let fn_urls: Vec<String> = FUNCTIONS.iter().map(|(name, _)| format!("{base}/functions/v1/{name}")).collect();
    let key_headers = [("apikey", anon_key)];
    let (server, web, fns) = tokio::join!(
        probe(&http, Method::GET, &health, &key_headers, true),
        probe(&http, Method::GET, WEB_URL, &[], false),
        futures_join_all(&http, &fn_urls),
    );
    let mut report = Report {
        server: Some(server),
        web: Some(web),
        functions: FUNCTIONS.iter().map(|(n, _)| *n).zip(fns).collect(),
        checked_at: chrono::Utc::now().timestamp_millis(),
        ..Default::default()
    };

    // Lo que pide tu sesión: la base y el MCP de Negocio.
    match crate::portal_io::connect(db, anon_key).await {
        Ok(conn) => {
            report.email = Some(conn.email.clone());
            report.database = Some(database_probe(&conn.client).await);
            report.negocio_mcp = crate::portal_io::negocio_mcp_status(&conn).await.ok().flatten();
            report.api_keys = crate::api_keys::list(&conn).await.ok();
        }
        Err(e) => report.session_error = e.to_string(),
    }
    report
}

/// Las funciones, una detrás de otra pero sin esperar de más (un `OPTIONS` no hace nada).
async fn futures_join_all(http: &Client, urls: &[String]) -> Vec<Probe> {
    let mut out = Vec::with_capacity(urls.len());
    let pending: Vec<_> = urls.iter().map(|u| probe(http, Method::OPTIONS, u, &[("origin", WEB_URL)], false)).collect();
    for f in pending {
        let mut p = f.await;
        // Un 404 aquí es del servidor, no de la función: no está publicada.
        if p.status == 404 {
            (p.ok, p.detail) = (false, "No está publicada".into());
        }
        out.push(p);
    }
    out
}

/// Una lectura mínima de la base con tu sesión.
async fn database_probe(client: &SupabaseClient) -> Probe {
    let url = format!("{}/rest/v1/crm_settings?select=id&limit=1", client.base_url);
    let headers = [("apikey", client.anon_key.as_str()), ("authorization", &format!("Bearer {}", client.bearer()))];
    let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_ref())).collect();
    probe(&client.http, Method::GET, &url, &headers, true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_read_as_words() {
        let fast = Probe { ok: true, status: 200, ms: 140, detail: String::new() };
        assert_eq!(fast.text(), "Responde en 140 ms");
        assert_eq!(fast.level(), Level::Ok);
        let slow = Probe { ok: true, status: 200, ms: 2300, detail: String::new() };
        assert_eq!(slow.text(), "Lenta: 2,3 s");
        assert_eq!(slow.level(), Level::Slow);
        let down = Probe::failed(8000, "No contesta (más de 8 s)");
        assert_eq!(down.text(), "No contesta (más de 8 s)");
        assert_eq!(down.level(), Level::Down);
        let coded = Probe { ok: false, status: 503, ms: 90, detail: String::new() };
        assert_eq!(coded.text(), "No responde (código 503)");
    }

    #[test]
    fn the_score_counts_what_was_checked() {
        let ok = Probe { ok: true, status: 200, ms: 50, detail: String::new() };
        let bad = Probe::failed(10, "x");
        let r = Report { server: Some(ok.clone()), web: Some(bad), functions: vec![("public-doc", ok)], ..Default::default() };
        assert_eq!(r.score(), (2, 3));
        assert_eq!(Report::default().score(), (0, 0));
    }

    #[tokio::test]
    async fn an_unreachable_host_fails_quickly_and_says_why() {
        let http = Client::new();
        let p = probe(&http, Method::GET, "http://127.0.0.1:9/", &[], false).await;
        assert!(!p.ok);
        assert_eq!(p.status, 0);
        assert!(!p.detail.is_empty());
    }
}
