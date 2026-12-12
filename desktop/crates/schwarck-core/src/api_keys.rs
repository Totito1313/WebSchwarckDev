//! Las llaves de la API de Negocio (`supabase/functions/negocio-api`): una por cada aplicación que
//! se conecta, con permisos concretos. La base solo guarda su huella, así que la llave entera se ve
//! una vez, al crearla. La guía para quien conecta está en `docs/api-negocio.md`.

use crate::portal_io::{PortalConn, human};
use crate::{CoreError, DEFAULT_SUPABASE_URL, Result};
use serde::Deserialize;
use serde_json::json;

/// Los permisos: (clave, nombre, qué deja hacer). Son los que conoce la base.
pub const SCOPES: [(&str, &str, &str); 8] = [
    ("publicaciones:leer", "Leer publicaciones", "El calendario, los copys y sus resultados"),
    ("publicaciones:escribir", "Escribir publicaciones", "Crearlas y cambiarlas mientras se preparan"),
    ("publicaciones:publicar", "Programar y publicar", "Pasarlas a «Aprobado», «Programado» o «Publicado»"),
    ("resultados:escribir", "Apuntar resultados", "Alcance, interacción y clics de lo publicado"),
    ("campanas:leer", "Leer campañas", "Fechas, objetivo, enlace y presupuesto"),
    ("campanas:escribir", "Escribir campañas", "Crearlas y cambiarlas"),
    ("marcas:leer", "Leer marcas", "Tono, público, pilares y colores"),
    ("marcas:escribir", "Escribir marcas", "Crearlas y cambiarlas"),
];

/// Los permisos juntos que se piden casi siempre, para no elegirlos de uno en uno.
pub const PRESETS: [(&str, &str, &str); 4] = [
    ("read", "Solo leer", "Para un panel o un informe: ve todo y no cambia nada"),
    ("plan", "Cargar el calendario", "Ve tus marcas y campañas, y crea y edita publicaciones sin aprobarlas ni programarlas"),
    ("publish", "Publicar y medir", "Para una app que publica por ti: las programa, las da por publicadas y apunta sus resultados"),
    ("custom", "Elegir los permisos", "Uno a uno"),
];

/// Los permisos de un conjunto; nada si es «Elegir los permisos» o no existe.
pub fn preset_scopes(preset: &str) -> Vec<&'static str> {
    let keep: fn(&str) -> bool = match preset {
        "read" => |s| s.ends_with(":leer"),
        "plan" => |s| s.ends_with(":leer") || s == "publicaciones:escribir",
        "publish" => |s| s.ends_with(":leer") || s.starts_with("publicaciones:") || s == "resultados:escribir",
        _ => |_| false,
    };
    SCOPES.iter().map(|(k, ..)| *k).filter(|k| keep(k)).collect()
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    /// El principio de la llave, para reconocerla.
    pub prefix: String,
    pub scopes: Vec<String>,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

/// «Publicaciones: leer y escribir · Marcas: leer».
pub fn scopes_text(scopes: &[String]) -> String {
    let has = |k: &str| scopes.iter().any(|s| s == k);
    let mut out = Vec::new();
    for (res, label) in [("publicaciones", "Publicaciones"), ("campanas", "Campañas"), ("marcas", "Marcas"), ("resultados", "Resultados")] {
        let verbs: Vec<&str> = [("leer", "leer"), ("escribir", if res == "resultados" { "apuntar" } else { "escribir" }), ("publicar", "publicar")].into_iter().filter(|(v, _)| has(&format!("{res}:{v}"))).map(|(_, t)| t).collect();
        if let Some((last, rest)) = verbs.split_last() {
            out.push(format!("{label}: {}", if rest.is_empty() { last.to_string() } else { format!("{} y {last}", rest.join(", ")) }));
        }
    }
    out.join(" · ")
}

/// Dónde empieza la API.
pub fn base_url() -> String {
    format!("{DEFAULT_SUPABASE_URL}/functions/v1/negocio-api/v1")
}

/// La primera petición, lista para pegar en una terminal: dice quién es la llave y qué puede.
pub fn example(token: &str) -> String {
    format!("curl {} -H \"Authorization: Bearer {}\"", base_url(), if token.is_empty() { "TU_LLAVE" } else { token })
}

/// Las llaves que valen, de la más nueva a la más vieja.
pub async fn list(c: &PortalConn) -> Result<Vec<ApiKey>> {
    let v = c.client.rest_rpc("negocio_api_list", &json!({})).await.map_err(human)?;
    serde_json::from_value(v).map_err(|_| CoreError::Other("La base no devolvió las llaves.".into()))
}

/// Crea una llave y la devuelve entera: solo se ve ahora.
pub async fn issue(c: &PortalConn, name: &str, scopes: &[String]) -> Result<String> {
    let v = c.client.rest_rpc("negocio_api_issue", &json!({ "p_name": name, "p_scopes": scopes })).await.map_err(human)?;
    match v["token"].as_str().filter(|t| t.starts_with("nk_")) {
        Some(t) => Ok(t.to_string()),
        None => Err(CoreError::Other("La base no devolvió la llave.".into())),
    }
}

/// Deja de valer al momento.
pub async fn revoke(c: &PortalConn, id: &str) -> Result<()> {
    c.client.rest_rpc("negocio_api_revoke", &json!({ "p_id": id })).await.map_err(human)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_are_the_ones_the_database_and_the_function_know() {
        let sql = include_str!("../../../../supabase/migrations/20261211200000_negocio_api_keys.sql");
        let func = include_str!("../../../../supabase/functions/negocio-api/index.ts");
        let line = func.lines().find(|l| l.starts_with("export const SCOPES")).expect("los permisos de la función");
        assert_eq!(line.matches(':').count(), SCOPES.len());
        for (k, ..) in SCOPES {
            assert!(sql.contains(&format!("'{k}'")) && line.contains(&format!("'{k}'")), "{k}");
        }
    }

    #[test]
    fn presets_and_words() {
        let text = |p: &str| scopes_text(&preset_scopes(p).iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(text("read"), "Publicaciones: leer · Campañas: leer · Marcas: leer");
        assert_eq!(text("plan"), "Publicaciones: leer y escribir · Campañas: leer · Marcas: leer");
        assert_eq!(text("publish"), "Publicaciones: leer, escribir y publicar · Campañas: leer · Marcas: leer · Resultados: apuntar");
        assert!(preset_scopes("custom").is_empty() && preset_scopes("").is_empty());
        assert_eq!(scopes_text(&[]), "");
        assert!(example("").ends_with("/functions/v1/negocio-api/v1 -H \"Authorization: Bearer TU_LLAVE\""));
        let k: Vec<ApiKey> = serde_json::from_value(serde_json::json!([{ "id": "a", "name": "Panel", "prefix": "nk_abcde", "scopes": ["marcas:leer"], "created_at": "2026-12-11T10:00:00Z", "last_used_at": null }])).unwrap();
        assert_eq!((k[0].name.as_str(), k[0].last_used_at.clone()), ("Panel", None));
    }
}
