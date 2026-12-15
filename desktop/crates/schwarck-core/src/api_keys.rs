//! Las conexiones de Negocio: una llave `nk_…` por cada IA o aplicación, con sus permisos. La misma
//! llave vale para el conector de IA (`supabase/functions/negocio-mcp`, en su dirección) y para la API
//! (`supabase/functions/negocio-api`). La base solo guarda su huella, así que la llave entera se ve
//! una vez, al crearla. Las guías para quien conecta están en `docs/guia-ia-negocio.md` y
//! `docs/api-negocio.md`.

use crate::portal_io::{PortalConn, human};
use crate::{CoreError, DEFAULT_SUPABASE_URL, Result};
use serde::Deserialize;
use serde_json::json;

/// Los permisos que se pueden dar hoy: (clave, nombre, qué deja hacer). Son los que ya usa el
/// conector; la base admite además los de Ventas, Trabajo, Dinero, Negocio y el Portal, que se irán
/// sumando aquí cuando el conector los use.
pub const SCOPES: [(&str, &str, &str); 33] = [
    ("publicaciones:leer", "Leer publicaciones", "El calendario, los copys, sus imágenes y sus resultados"),
    ("publicaciones:escribir", "Escribir publicaciones", "Crearlas, cambiarlas mientras se preparan y subir sus imágenes y vídeos"),
    ("publicaciones:publicar", "Aprobar, programar y publicar", "Pasarlas a «Aprobado», «Programado» o «Publicado» cuando se lo pidas"),
    ("resultados:escribir", "Apuntar resultados", "Alcance, interacción y clics de lo publicado"),
    ("campanas:leer", "Leer campañas", "Fechas, objetivo, enlace y presupuesto"),
    ("campanas:escribir", "Escribir campañas", "Crearlas y cambiarlas"),
    ("marcas:leer", "Leer marcas", "Tono, público, pilares, colores, logo e imágenes"),
    ("marcas:escribir", "Escribir marcas", "Crearlas, cambiarlas y subir su logo y sus imágenes"),
    ("archivos:escribir", "Subir a la biblioteca", "Archivos sueltos en Mi negocio › Archivos"),
    ("clientes:leer", "Ver clientes", "Sus datos y, con los documentos, lo facturado y lo pendiente"),
    ("clientes:escribir", "Escribir clientes", "Crearlos y completarlos"),
    ("leads:leer", "Ver leads", "Su etapa, su fuente y lo hablado"),
    ("leads:escribir", "Escribir leads", "Crearlos, moverlos de etapa, apuntar lo hablado y pasarlos a cliente"),
    ("catalogo:leer", "Ver el catálogo", "Los servicios y sus precios"),
    ("catalogo:escribir", "Escribir el catálogo", "Añadir servicios, cambiarlos y ponerles foto"),
    ("documentos:leer", "Ver documentos", "Propuestas, cotizaciones, facturas y recibos"),
    ("documentos:escribir", "Preparar documentos", "Crearlos y cambiarlos en borrador, con tus cálculos"),
    ("documentos:emitir", "Emitir documentos", "Ponerles número cuando se lo pidas; desde ahí no se cambian"),
    ("cobros:escribir", "Apuntar cobros", "En las facturas emitidas, con su recibo si lo pides"),
    ("trabajo:leer", "Ver el trabajo", "Proyectos, tareas y horas, con sus tarifas"),
    ("trabajo:escribir", "Escribir el trabajo", "Crear proyectos y tareas, apuntar horas y usar el temporizador"),
    ("paginas:leer", "Ver páginas", "Notas, guías, briefs y actas"),
    ("paginas:escribir", "Escribir páginas", "Crearlas, cambiarlas y subirles imágenes y PDF"),
    ("gastos:leer", "Ver gastos", "Los gastos con su recibo, los proveedores y las categorías"),
    ("gastos:escribir", "Escribir gastos", "Apuntarlos, corregirlos y subir sus recibos"),
    ("ajustes:leer", "Ver los datos del negocio", "Quién eres, cómo facturas y tus formas de cobro"),
    ("ajustes:escribir", "Cambiar los datos del negocio", "Y añadir formas de cobro; las que ya tienes solo las cambias tú"),
    ("espacios:leer", "Ver los espacios", "Su cliente, su tarifa y sus datos fiscales"),
    ("espacios:escribir", "Cambiar los espacios", "Crearlos, cambiarlos y archivarlos"),
    ("archivos:leer", "Ver los archivos", "Los de Mi negocio › Archivos y los de cada ficha"),
    ("portal:leer", "Ver los portales", "Lo de cada cliente y lo que te ha escrito"),
    ("portal:escribir", "Escribir en los portales", "Lo ve tu cliente. Solo le avisa cuando se lo pidas"),
    ("borrar", "Borrar cuando se lo pidas", "Quitar lo que le pidas y confirmes; se puede recuperar"),
];

/// Los permisos juntos que se piden casi siempre, para no elegirlos de uno en uno.
pub const PRESETS: [(&str, &str, &str); 9] = [
    ("marketing", "Todo Marketing", "Para el conector MCP: marcas, campañas y calendario con sus imágenes y vídeos, aprobar y publicar cuando se lo pidas y apuntar resultados. No borra"),
    ("ventas", "Todo Ventas", "Clientes, leads, catálogo, documentos y cobros: prepara borradores, y los emite y apunta los cobros cuando se lo pidas. No borra"),
    ("trabajo", "Trabajo y Dinero", "Proyectos, tareas, horas, páginas y gastos con su recibo. Para facturar horas hace falta también Ventas. No borra"),
    ("negocio", "Mi negocio y portal", "Tus datos, tus espacios, tus archivos y el portal de tus clientes: solo les avisa cuando se lo pidas. No borra"),
    ("todo", "Todo", "Todas las partes de la app, también el portal de tus clientes, para una sola conexión. No borra"),
    ("read", "Solo leer", "Para un panel o un informe: ve todo y no cambia nada"),
    ("plan", "Cargar el calendario", "Ve tus marcas y campañas, y crea y edita publicaciones sin aprobarlas ni programarlas"),
    ("publish", "Publicar y medir", "Para una app que publica por ti: las programa, las da por publicadas y apunta sus resultados"),
    ("custom", "Elegir los permisos", "Uno a uno"),
];

/// Los permisos de un conjunto; nada si es «Elegir los permisos» o no existe.
pub fn preset_scopes(preset: &str) -> Vec<&'static str> {
    // Las partes de la app.
    fn marketing(s: &str) -> bool {
        ["publicaciones:", "resultados:", "campanas:", "marcas:"].iter().any(|p| s.starts_with(p)) || s == "archivos:escribir"
    }
    fn ventas(s: &str) -> bool {
        ["clientes:", "leads:", "catalogo:", "documentos:", "cobros:"].iter().any(|p| s.starts_with(p))
    }
    fn trabajo(s: &str) -> bool {
        ["trabajo:", "paginas:", "gastos:"].iter().any(|p| s.starts_with(p))
    }
    fn negocio(s: &str) -> bool {
        ["ajustes:", "espacios:", "archivos:", "portal:"].iter().any(|p| s.starts_with(p))
    }
    let keep: fn(&str) -> bool = match preset {
        "marketing" => marketing,
        "ventas" => ventas,
        "trabajo" => trabajo,
        "negocio" => negocio,
        "todo" => |s| s != "borrar",
        "read" => |s| s.ends_with(":leer"),
        "plan" => |s| (marketing(s) && s.ends_with(":leer")) || s == "publicaciones:escribir",
        "publish" => |s| (marketing(s) && s.ends_with(":leer")) || s.starts_with("publicaciones:") || s == "resultados:escribir",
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
    for (res, label) in [
        ("publicaciones", "Publicaciones"),
        ("campanas", "Campañas"),
        ("marcas", "Marcas"),
        ("resultados", "Resultados"),
        ("clientes", "Clientes"),
        ("leads", "Leads"),
        ("catalogo", "Catálogo"),
        ("documentos", "Documentos"),
        ("cobros", "Cobros"),
        ("trabajo", "Trabajo"),
        ("paginas", "Páginas"),
        ("gastos", "Gastos"),
        ("ajustes", "Mi negocio"),
        ("espacios", "Espacios"),
        ("archivos", "Archivos"),
        ("portal", "Portal"),
    ] {
        let write = match res {
            "resultados" | "cobros" => "apuntar",
            "archivos" => "subir",
            _ => "escribir",
        };
        let verbs: Vec<&str> = [("leer", "leer"), ("escribir", write), ("publicar", "publicar"), ("emitir", "emitir")]
            .into_iter()
            .filter(|(v, _)| has(&format!("{res}:{v}")))
            .map(|(_, t)| t)
            .collect();
        if let Some((last, rest)) = verbs.split_last() {
            out.push(format!("{label}: {}", if rest.is_empty() { last.to_string() } else { format!("{} y {last}", rest.join(", ")) }));
        }
    }
    if has("borrar") {
        out.push("Borrar si se lo pides".into());
    }
    out.join(" · ")
}

/// La dirección para el conector de IA (Claude: Ajustes › Conectores › Añadir conector personalizado).
pub fn mcp_url(token: &str) -> String {
    format!("{DEFAULT_SUPABASE_URL}/functions/v1/negocio-mcp/{token}")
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
    fn scopes_are_the_ones_the_database_and_the_connector_know() {
        let sql = include_str!("../../../../supabase/migrations/20261214120000_negocio_conexiones_permisos.sql");
        let func = include_str!("../../../../supabase/functions/negocio-mcp/index.ts");
        let start = func.find("export const SCOPES = [").expect("los permisos del conector");
        let list = &func[start..start + func[start..].find("];").expect("fin de la lista")];
        for (k, ..) in SCOPES {
            assert!(sql.contains(&format!("'{k}'")) && list.contains(&format!("'{k}'")), "{k}");
        }
        // Los de Marketing siguen siendo los de la API.
        let api = include_str!("../../../../supabase/functions/negocio-api/index.ts");
        let line = api.lines().find(|l| l.starts_with("export const SCOPES")).expect("los permisos de la API");
        assert_eq!(SCOPES.iter().filter(|(k, ..)| line.contains(&format!("'{k}'"))).count(), 8);
    }

    #[test]
    fn presets_and_texts_cover_the_new_permissions() {
        assert!(!preset_scopes("marketing").contains(&"borrar"));
        assert!(preset_scopes("marketing").contains(&"archivos:escribir") && preset_scopes("marketing").contains(&"publicaciones:publicar"));
        let all: Vec<String> = SCOPES.iter().map(|(k, ..)| k.to_string()).collect();
        assert_eq!(
            scopes_text(&all),
            "Publicaciones: leer, escribir y publicar · Campañas: leer y escribir · Marcas: leer y escribir · Resultados: apuntar · Clientes: leer y escribir · Leads: leer y escribir · Catálogo: leer y escribir · Documentos: leer, escribir y emitir · Cobros: apuntar · Trabajo: leer y escribir · Páginas: leer y escribir · Gastos: leer y escribir · Mi negocio: leer y escribir · Espacios: leer y escribir · Archivos: leer y subir · Portal: leer y escribir · Borrar si se lo pides"
        );
        // «Cargar el calendario» y «Publicar y medir» no ven clientes ni facturas.
        for p in ["plan", "publish"] {
            assert!(!preset_scopes(p).iter().any(|s| ["clientes", "documentos", "cobros", "trabajo", "paginas", "gastos", "ajustes", "espacios", "portal"].iter().any(|r| s.starts_with(r))), "{p}");
        }
        assert_eq!(preset_scopes("ventas").len(), 10);
        assert_eq!(preset_scopes("trabajo").len(), 6);
        assert_eq!(preset_scopes("negocio").len(), 8);
        assert!(!preset_scopes("marketing").iter().any(|s| *s == "archivos:leer" || s.starts_with("portal")));
        assert_eq!(preset_scopes("todo").len(), SCOPES.len() - 1);
        assert!(preset_scopes("read").contains(&"documentos:leer") && !preset_scopes("read").iter().any(|s| s.ends_with(":escribir")));
        assert_eq!(mcp_url("nk_x"), format!("{DEFAULT_SUPABASE_URL}/functions/v1/negocio-mcp/nk_x"));
    }

    #[test]
    fn presets_and_words() {
        let text = |p: &str| scopes_text(&preset_scopes(p).iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(text("read"), "Publicaciones: leer · Campañas: leer · Marcas: leer · Clientes: leer · Leads: leer · Catálogo: leer · Documentos: leer · Trabajo: leer · Páginas: leer · Gastos: leer · Mi negocio: leer · Espacios: leer · Archivos: leer · Portal: leer");
        assert_eq!(text("plan"), "Publicaciones: leer y escribir · Campañas: leer · Marcas: leer");
        assert_eq!(text("publish"), "Publicaciones: leer, escribir y publicar · Campañas: leer · Marcas: leer · Resultados: apuntar");
        assert!(preset_scopes("custom").is_empty() && preset_scopes("").is_empty());
        assert_eq!(scopes_text(&[]), "");
        assert!(example("").ends_with("/functions/v1/negocio-api/v1 -H \"Authorization: Bearer TU_LLAVE\""));
        let k: Vec<ApiKey> = serde_json::from_value(serde_json::json!([{ "id": "a", "name": "Panel", "prefix": "nk_abcde", "scopes": ["marcas:leer"], "created_at": "2026-12-11T10:00:00Z", "last_used_at": null }])).unwrap();
        assert_eq!((k[0].name.as_str(), k[0].last_used_at.clone()), ("Panel", None));
    }
}
