//! Portal de clientes: lo que Negocio lleva a la app de cada cliente y lo que trae de ella, con
//! las reglas de `src/negocio-puente.js` y lo que cuenta `Portal.jsx` (el resumen, lo que piden,
//! el trabajo de hoy) y `src/portal/brand.js` (los permisos).
//!
//! Aquí sólo están las cuentas, sin red: las filas que se suben a `portal_*`, qué cambió, qué hay
//! que pedir y cómo se ve cada cosa. `portal_io.rs` hace las llamadas a Supabase.

use crate::models::{Customer, DocRecord, Project, Task, TimeEntry, short_date_es};
use crate::share::{SHARE_ORIGIN, share_url};
use crate::work::Work;
use chrono::{DateTime, TimeZone};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/* ── Direcciones ───────────────────────────────────────────────────────── */

/// La página para descargar la app de los clientes, «Schwarck · Mi proyecto». Es lo que se le
/// manda a cada uno: el portal web está en pausa y todo pasa por la app.
pub fn app_page_url() -> String {
    format!("{SHARE_ORIGIN}/portal/")
}

/// Lo del menú de «Copiar enlace de la app»: (dirección, nombre, para qué).
pub fn app_links() -> [(String, &'static str, &'static str); 2] {
    [
        (app_page_url(), "Abrir la página de la app", "Lo que ve tu cliente al abrir el enlace"),
        (format!("{SHARE_ORIGIN}/apps/#studio/play"), "Versiones y Google Play", "En el panel de la web, en Apps"),
    ]
}

/* ── Textos ────────────────────────────────────────────────────────────── */

/// `plural(n, one, many)`.
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `minutesText`: «45 min», «2 h», «1 h 30 min».
pub fn minutes_text(m: f64) -> String {
    let m = m.round() as i64;
    if m <= 0 {
        return String::new();
    }
    if m < 60 {
        return format!("{m} min");
    }
    let rest = m % 60;
    if rest == 0 { format!("{} h", m / 60) } else { format!("{} h {rest} min", m / 60) }
}

/// `ago`: «hace 5 min», «hace 3 h», «ayer», «hace 4 días» o la fecha corta.
pub fn ago(iso: &str, now_ms: i64) -> String {
    let Some(t) = parse_ms(iso) else { return "nunca".into() };
    let s = (now_ms - t) as f64 / 1000.0;
    if s < 3600.0 {
        return format!("hace {} min", ((s / 60.0).floor() as i64).max(1));
    }
    if s < 86_400.0 {
        return format!("hace {} h", (s / 3600.0).floor() as i64);
    }
    if s < 2_592_000.0 {
        let d = (s / 86_400.0).floor() as i64;
        return if d == 1 { "ayer".into() } else { format!("hace {d} días") };
    }
    short_date_es(iso.get(..10).unwrap_or(iso))
}

/// `friendly`: los errores de Supabase dichos para personas.
pub fn friendly(message: &str) -> String {
    let m = message.to_lowercase();
    if m.contains("invalid login credentials") {
        return "Correo o contraseña incorrectos.".into();
    }
    if m.contains("failed to fetch") || m.contains("network") || m.contains("error sending request") || m.contains("dns") {
        return "Sin conexión con Supabase.".into();
    }
    if m.contains("row-level security") || m.contains("permission denied") {
        return "Esta cuenta no tiene permiso: ¿es del estudio?".into();
    }
    if (m.contains("relation") && m.contains("does not exist")) || m.contains("could not find the table") || m.contains("schema cache") {
        return "Falta aplicar la migración v5 del portal en Supabase.".into();
    }
    if message.trim().is_empty() { "Algo salió mal.".into() } else { message.to_string() }
}

/// Milisegundos de una fecha ISO (con hora o sólo el día, que cuenta como medianoche UTC).
pub fn parse_ms(iso: &str) -> Option<i64> {
    if iso.is_empty() {
        return None;
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(iso) {
        return Some(d.timestamp_millis());
    }
    // Postgres a veces devuelve «2026-12-11 10:00:00+00» o «…T10:00:00.123+00».
    let fixed = iso.replacen(' ', "T", 1);
    let fixed = if fixed.len() > 3 && (fixed.ends_with("+00") || fixed.ends_with("-00")) { format!("{fixed}:00") } else { fixed };
    if let Ok(d) = DateTime::parse_from_rfc3339(&fixed) {
        return Some(d.timestamp_millis());
    }
    chrono::NaiveDate::parse_from_str(iso.get(..10)?, "%Y-%m-%d").ok().map(|d| d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc().timestamp_millis())
}

/// `new Date(iso).toLocaleDateString('en-CA')` en la zona `tz`: el día local de una hora.
pub fn local_day_tz<Tz: TimeZone>(iso: &str, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    match DateTime::parse_from_rfc3339(iso) {
        Ok(d) => d.with_timezone(tz).format("%Y-%m-%d").to_string(),
        Err(_) => iso.get(..10).unwrap_or("").to_string(),
    }
}

pub fn local_day(iso: &str) -> String {
    local_day_tz(iso, &chrono::Local)
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Un número como lo guarda Postgres: entero si no tiene decimales (así `30` y `30.0` son iguales).
fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9.0e15 { json!(n as i64) } else { json!(n) }
}

fn opt(s: &str) -> Value {
    if s.is_empty() { Value::Null } else { Value::String(s.to_string()) }
}

pub fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/* ── Portales ──────────────────────────────────────────────────────────── */

/// Una fila de `portal_clients` (lo que usa el escritorio; el resto queda en `row`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortalClient {
    pub id: String,
    pub name: String,
    pub crm_customer_id: String,
    pub archived: bool,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub website: String,
    pub accent: String,
    pub industry: String,
    pub logo_url: String,
    /// La marca de Marketing para la que se creó (un portal por marca), o nada.
    pub crm_brand_id: String,
    pub row: Value,
}

impl PortalClient {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: str_of(row, "id").into(),
            name: str_of(row, "name").into(),
            crm_customer_id: str_of(row, "crm_customer_id").into(),
            archived: row.get("archived").and_then(Value::as_bool).unwrap_or(false),
            email: str_of(row, "email").into(),
            phone: str_of(row, "phone").into(),
            address: str_of(row, "address").into(),
            website: str_of(row, "website").into(),
            accent: str_of(row, "accent").into(),
            industry: str_of(row, "industry").into(),
            logo_url: str_of(row, "logo_url").into(),
            crm_brand_id: str_of(row, "crm_brand_id").into(),
            row: row.clone(),
        }
    }

    pub fn field(&self, k: &str) -> &str {
        match k {
            "email" => &self.email,
            "phone" => &self.phone,
            "address" => &self.address,
            "website" => &self.website,
            _ => "",
        }
    }

    pub fn set_field(&mut self, k: &str, v: &str) {
        match k {
            "email" => self.email = v.into(),
            "phone" => self.phone = v.into(),
            "address" => self.address = v.into(),
            "website" => self.website = v.into(),
            _ => {}
        }
    }
}

/// `portalOfCustomer`.
pub fn portal_of_customer<'a>(portals: &'a [PortalClient], customer_id: &str) -> Option<&'a PortalClient> {
    if customer_id.is_empty() {
        return None;
    }
    portals.iter().find(|p| p.crm_customer_id == customer_id)
}

/// `initials`: dos iniciales para el logo de un portal sin imagen.
pub fn initials(name: &str) -> String {
    let s: String = name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect();
    if s.is_empty() { "?".into() } else { s }
}

/* ── Permisos (`src/portal/brand.js`) ──────────────────────────────────── */

pub type Perm = (&'static str, &'static str, &'static str);

/// `PERMS`: grupos de (clave, nombre, para qué).
pub const PERMS: [(&str, &[Perm]); 4] = [
    (
        "Ve",
        &[
            ("timeline.view", "Cronología", "La pestaña con todo lo que pasa, día a día"),
            ("report.view", "Reporte diario", "Lo que el estudio hace cada día"),
            ("content.view", "Calendario de contenido", "Las publicaciones y su estado"),
            ("metrics.view", "Rendimiento", "Alcance, seguidores, ventas…"),
            ("leads.view", "Leads", "Clientes potenciales y su embudo"),
            ("resources.view", "Recursos", "Guías, archivos y enlaces"),
            ("tasks.view", "Peticiones", "Lo que el estudio le pide"),
            ("project.view", "Proyecto", "Etapas, avance y próximas entregas"),
            ("docs.view", "Facturas y documentos", "Lo que tiene por pagar o por firmar"),
        ],
    ),
    (
        "Decide sobre el contenido",
        &[
            ("content.approve", "Aprobar o pedir cambios", "En lo que está para revisar"),
            ("content.reject", "Rechazar publicaciones", "Hasta que se programan"),
            ("content.propose", "Proponer publicaciones", "Entran como «Idea del cliente»"),
        ],
    ),
    (
        "Crea y envía",
        &[
            ("posts.create", "Publicar anuncios", "En el tablón, para su equipo y para ti"),
            ("tasks.submit", "Entregar peticiones", "Marcarlas como enviadas y adjuntar"),
            ("resources.upload", "Subir recursos", "Archivos y enlaces a Recursos"),
            ("leads.add", "Añadir leads", "Registrar clientes potenciales"),
            ("leads.edit", "Mover leads", "Cambiar su etapa y sus datos"),
            ("send", "Enviar mensajes y archivos", "El botón «Enviar»"),
            ("comment", "Comentar", "En publicaciones, peticiones y anuncios"),
            ("meetings.request", "Pedir reuniones", "Proponer día y hora"),
            ("rating.send", "Valorar el mes", "Una nota del 1 al 5 cada mes"),
        ],
    ),
    ("Su negocio", &[("business.edit", "Editar los datos del negocio", "Sector, web, redes, horario…")]),
];

/// `SECTION_PERM`: las secciones ocultas de antes y el permiso que las sustituye.
pub const SECTION_PERM: [(&str, &str); 8] = [
    ("cronologia", "timeline.view"),
    ("reporte", "report.view"),
    ("calendario", "content.view"),
    ("rendimiento", "metrics.view"),
    ("leads", "leads.view"),
    ("recursos", "resources.view"),
    ("peticiones", "tasks.view"),
    ("enviar", "send"),
];

/// `ROLES`: clave, nombre y qué trae.
pub const ROLES: [(&str, &str, &str); 3] = [
    ("owner", "Dueño", "Ve y hace todo, y edita los datos de su negocio"),
    ("member", "Equipo", "Ve, aprueba, comenta y envía"),
    ("viewer", "Solo lectura", "Solo mira: no aprueba, no comenta ni envía"),
];

pub fn role_label(k: &str) -> &'static str {
    ROLES.iter().find(|r| r.0 == k).map_or("Equipo", |r| r.1)
}

pub fn all_perm_keys() -> Vec<&'static str> {
    PERMS.iter().flat_map(|(_, list)| list.iter().map(|p| p.0)).collect()
}

pub fn perm_label(k: &str) -> &'static str {
    PERMS.iter().flat_map(|(_, list)| list.iter()).find(|p| p.0 == k).map_or("", |p| p.1)
}

/// `permDefault`: ver, decidir y entregar, sí; crear, no.
pub fn perm_default(k: &str) -> bool {
    k.ends_with(".view") || ["content.approve", "content.reject", "comment", "tasks.submit", "send", "business.edit", "meetings.request", "rating.send"].contains(&k)
}

/// `roleAllows`.
pub fn role_allows(role: &str, k: &str) -> bool {
    match role {
        "owner" => true,
        "member" => k != "business.edit",
        _ => k.ends_with(".view"),
    }
}

fn hidden_list(row: &Value) -> Vec<String> {
    row.get("hidden").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// `changedPerms`: cuántos permisos de un portal no están como vienen.
pub fn changed_perms(row: &Value) -> usize {
    let mut all: Vec<(String, bool)> = Vec::new();
    let hidden = hidden_list(row);
    for (s, k) in SECTION_PERM {
        if hidden.iter().any(|h| h == s) {
            all.push((k.into(), false));
        }
    }
    if let Some(perms) = row.get("perms").and_then(Value::as_object) {
        for (k, v) in perms {
            let on = v.as_bool().unwrap_or(false);
            match all.iter_mut().find(|(x, _)| x == k) {
                Some(slot) => slot.1 = on,
                None => all.push((k.clone(), on)),
            }
        }
    }
    all.iter().filter(|(k, v)| *v != perm_default(k)).count()
}

/// `portalAllows`: si el portal lo permite, sin mirar a nadie en concreto.
pub fn portal_allows(row: &Value, k: &str) -> bool {
    let hidden = hidden_list(row);
    if SECTION_PERM.iter().any(|(s, p)| *p == k && hidden.iter().any(|h| h == s)) {
        return false;
    }
    row.get("perms").and_then(|p| p.get(k)).and_then(Value::as_bool).unwrap_or_else(|| perm_default(k))
}

/* ── Permisos (PermsDialog) ───────────────────────────────────────────── */

/// Lo que se va cambiando en «Permisos»: clave y si queda permitida.
pub type PermDraft = std::collections::BTreeMap<String, bool>;

/// `PRESETS`: los atajos del portal (clave, nombre y qué deja).
pub const PERM_PRESETS: [(&str, &str, &str); 4] = [
    ("ver", "Solo ver", "Ve todo; no aprueba, no comenta, no envía"),
    ("base", "Como viene", "Ve, decide sobre el contenido y entrega"),
    ("colabora", "Colaborar", "Además propone, publica, sube y lleva sus leads"),
    ("todo", "Todo", "Cada permiso, encendido"),
];

/// El borrador que deja cada atajo.
pub fn preset_draft(id: &str) -> PermDraft {
    let extra = ["content.propose", "posts.create", "resources.upload", "leads.add", "leads.edit"];
    let keys = all_perm_keys();
    match id {
        "ver" => keys.iter().map(|k| (k.to_string(), k.ends_with(".view"))).collect(),
        "colabora" => keys.iter().map(|k| (k.to_string(), perm_default(k) || extra.contains(k))).collect(),
        "todo" => keys.iter().map(|k| (k.to_string(), true)).collect(),
        _ => PermDraft::new(),
    }
}

/// `sameDraft`: si dos borradores dejan lo mismo.
pub fn same_draft(a: &PermDraft, b: &PermDraft) -> bool {
    all_perm_keys().iter().all(|k| a.get(*k).copied().unwrap_or_else(|| perm_default(k)) == b.get(*k).copied().unwrap_or_else(|| perm_default(k)))
}

/// `{ ...hiddenAsPerms(row.hidden), ...row.perms }`: de donde parte el borrador (un portal o un miembro).
pub fn perms_draft(row: &Value) -> PermDraft {
    let hidden = hidden_list(row);
    let mut d: PermDraft = SECTION_PERM.iter().filter(|(s, _)| hidden.iter().any(|h| h == s)).map(|(_, k)| (k.to_string(), false)).collect();
    if let Some(perms) = row.get("perms").and_then(Value::as_object) {
        for (k, v) in perms {
            if let Some(on) = v.as_bool() {
                d.insert(k.clone(), on);
            }
        }
    }
    d
}

/// Lo que se guarda en `perms`.
pub fn draft_json(d: &PermDraft) -> Value {
    Value::Object(d.iter().map(|(k, v)| (k.clone(), Value::Bool(*v))).collect())
}

/// `value(k)` del diálogo: con miembro, `memberCan({role, perms: draft}, portal, k)`;
/// sin él, `portalAllows({perms: draft}, k)`.
pub fn draft_allows(d: &PermDraft, member_role: Option<&str>, portal: &Value, k: &str) -> bool {
    match member_role {
        None => d.get(k).copied().unwrap_or_else(|| perm_default(k)),
        Some(role) => {
            let hidden = hidden_list(portal);
            if SECTION_PERM.iter().any(|(s, p)| *p == k && hidden.iter().any(|h| h == s)) {
                return false;
            }
            if let Some(on) = d.get(k) {
                return *on;
            }
            role_allows(role, k) && portal.get("perms").and_then(|p| p.get(k)).and_then(Value::as_bool).unwrap_or_else(|| perm_default(k))
        }
    }
}

/// Lo que se lee bajo cada permiso de una persona: su excepción, por qué no lo tiene o qué es.
pub fn member_perm_note(d: &PermDraft, role: &str, portal: &Value, k: &str, sub: &'static str) -> String {
    if d.contains_key(k) {
        "Excepción para esta persona".into()
    } else if !role_allows(role, k) {
        format!("{}: no lo incluye", role_label(role))
    } else if !portal_allows(portal, k) {
        "Su portal no lo permite".into()
    } else {
        sub.into()
    }
}

/* ── Nuevo portal y cuentas (NewPortalDialog, NewUserDialog, CredentialsDialog) ── */

/// `SECTORS`: a qué se dedica, en un toque.
pub const SECTORS: [&str; 8] = ["Restaurante", "Tienda", "Salud", "Belleza", "Servicios", "Educación", "Inmobiliaria", "Tecnología"];

/// `NEW_STEPS`: los pasos de «Nuevo portal».
pub const NEW_STEPS: [&str; 5] = ["Cliente", "Su marca", "Qué podrá hacer", "Su gente", "Bienvenida"];

/// `WELCOMES`: los atajos de la bienvenida.
pub const WELCOMES: [&str; 3] = ["Proyecto", "Contenido", "Cercano"];

/// El texto de cada atajo de `WELCOMES` con el nombre del portal.
pub fn welcome_text(kind: &str, n: &str) -> String {
    match kind {
        "Contenido" => format!("Bienvenidos, equipo de {n}. Aquí está el calendario de contenido: revisa, aprueba o pide cambios con un toque."),
        "Cercano" => format!("¡Qué bueno tenerte aquí, {n}! Escríbenos por «Enviar» cuando quieras; te respondemos el mismo día."),
        _ => format!("Hola, {n}: aquí verás cada avance de tu proyecto, lo que necesitamos de ti y lo que viene."),
    }
}

/// `/^[^\s@]+@[^\s@]+\.[^\s@]+$/`.
pub fn valid_email(s: &str) -> bool {
    let s = s.trim();
    if s.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((user, host)) = s.split_once('@') else { return false };
    if user.is_empty() || host.contains('@') {
        return false;
    }
    // Hace falta un punto con algo a cada lado en lo que va tras la arroba.
    host.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < host.len())
}

/// Lo que se manda a `portal_clients` al crear un portal.
pub fn new_portal_row(name: &str, crm: &str, accent: &str, welcome: &str, industry: &str, preset: &str) -> Value {
    let opt = |v: &str| if v.trim().is_empty() { Value::Null } else { Value::String(v.trim().to_string()) };
    json!({
        "name": name.trim(),
        "crm_customer_id": opt(crm),
        "accent": accent,
        "welcome": opt(welcome),
        "industry": opt(industry),
        "perms": draft_json(&preset_draft(preset)),
    })
}

/// Las filas de `portal_clients` de las marcas que aún no tienen portal (un portal por marca): con
/// su nombre, su color y su sector. Se saltan las que ya tienen uno, aunque esté archivado, y las
/// que siguen llamándose «Marca nueva».
pub fn rows_for_brands(brands: &[&crate::models::Brand], existing: &[PortalClient]) -> Vec<Value> {
    brands
        .iter()
        .filter(|b| !b.id.is_empty() && !b.name.trim().is_empty() && b.name.trim() != crate::marketing::NEW_BRAND_NAME)
        .filter(|b| !existing.iter().any(|p| p.crm_brand_id == b.id))
        .map(|b| {
            let color = crate::marketing::brand_color(Some(b));
            let accent = if crate::negocio::is_hex(&color) { color.as_str() } else { COLORS[0] };
            let cut = |t: &str, n: usize| t.trim().chars().take(n).collect::<String>();
            // Los largos que admite la base: 120 el nombre y 80 el sector.
            let mut row = new_portal_row(&cut(&b.name, 120), "", accent, "", &cut(&b.industry, 80), "base");
            row["crm_brand_id"] = json!(b.id);
            row
        })
        .collect()
}

/// El mensaje de `CredentialsDialog`, listo para mandar.
pub fn credentials_text(name: &str, email: &str, password: &str, portal_name: Option<&str>) -> String {
    let first = name.split_whitespace().next().map(|n| format!(" {n}")).unwrap_or_default();
    let portal = portal_name.filter(|n| !n.is_empty()).map(|n| format!(" al proyecto {n}")).unwrap_or_default();
    format!(
        "Hola{first}: ya tienes tu acceso{portal} con Schwarck.\n\nDescarga la app «Schwarck · Mi proyecto»:\n{}\n\nCorreo: {email}\nContraseña: {password}\n\nÁbrela, entra con estos datos y activa las notificaciones.",
        app_page_url()
    )
}

/* ── Claude y el calendario (ClaudeDialog) ────────────────────────────── */

/// `claudeInstructions` de `portal/importers.js`: lo que se le pega a Claude para que entregue
/// el calendario en el formato de la app.
pub fn claude_instructions(name: &str) -> String {
    format!(
        r#"Cuando terminemos de idear el calendario de {name}, entrégamelo como UN solo bloque JSON (una lista), sin texto antes ni después, para pegarlo en la app del portal. Cada publicación:

{{
  "titulo": "Reel: …",              // obligatorio, máx. 200
  "fecha": "AAAA-MM-DD",            // obligatorio
  "hora": "HH:MM",
  "redes": ["instagram", "tiktok"], // obligatorio: instagram, facebook, tiktok, youtube, linkedin, web, email, otro
  "formato": "reel",                // obligatorio: post (estático), carrusel, reel, historia, video, articulo, otro
  "estado": "idea",                 // idea o production
  "embudo": "atraccion",            // atraccion, autoridad, conversion, comunidad
  "pilar": "", "objetivo": "", "cta": "", "campana": "",
  "copy": "", "hashtags": "",
  "texto_en_pieza": "", "indicaciones_diseno": "",   // post, carrusel, historia
  "diapositivas": ["…", "…"],                        // carrusel
  "historias": ["…", "…"],                           // historia
  "guion": "0–3 s: …", "duracion": "30 s", "notas": "", // reel, video
  "esquema": "", "palabra_clave": "",                // articulo
  "referencias": ["https://…"]
}}

Usa solo los campos que apliquen a cada formato."#
    )
}

/// La dirección del MCP de Negocio (`negocio-mcp`): el calendario de las marcas del estudio.
pub fn negocio_mcp_url(token: &str) -> String {
    format!("{}/functions/v1/negocio-mcp/{token}", crate::DEFAULT_SUPABASE_URL)
}

/// La línea de «Conectado desde…» con lo que devuelve `mcp_status`.
pub fn mcp_status_text(status: &Value, now_ms: i64) -> String {
    let used = str_of(status, "last_used_at");
    let tail = if used.is_empty() { " · aún sin usar".to_string() } else { format!(" · Claude la usó {}", ago(used, now_ms)) };
    format!("Conectado desde {}{tail}", ago(str_of(status, "created_at"), now_ms))
}

/* ── Documentos ────────────────────────────────────────────────────────── */

/// `docState`: el estado de la hoja en los de `portal_documents`.
pub fn doc_state(status: &str) -> &'static str {
    match status {
        "partial" => "partial",
        "paid" | "issued" => "paid",
        "void" => "void",
        "viewed" => "viewed",
        "accepted" => "accepted",
        "declined" => "declined",
        "expired" => "expired",
        _ => "open",
    }
}

/// `doc.share?.token` y `doc.share?.hasPassword`.
pub fn doc_share(doc: &DocRecord) -> (Option<String>, bool) {
    let share = doc.extra.get("share").filter(|v| v.is_object());
    let token = share
        .and_then(|s| s.get("token"))
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| doc.share_token.clone().filter(|t| !t.is_empty()));
    let locked = share.and_then(|s| s.get("hasPassword")).and_then(Value::as_bool).unwrap_or(false);
    (token, locked)
}

/// `docRow`: la fila de `portal_documents` de un documento.
pub fn doc_row(doc: &DocRecord, client_id: &str) -> Value {
    let t = doc.totals();
    let title = if doc.title.is_empty() { doc.items.iter().map(|i| i.name.as_str()).find(|n| !n.is_empty()).unwrap_or("") } else { doc.title.as_str() };
    let due = if doc.doc_type == "invoice" {
        doc.due_date.clone().unwrap_or_default()
    } else if doc.signable() {
        doc.valid_until.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let (token, locked) = doc_share(doc);
    json!({
        "client_id": client_id,
        "crm_doc_id": doc.id,
        "type": doc.doc_type,
        "number": opt(&doc.number),
        "title": opt(&cut(title, 200)),
        "issue_date": opt(&doc.issue_date),
        "due_date": opt(&due),
        "currency": if doc.currency.is_empty() { "USD" } else { doc.currency.as_str() },
        "total": num(t.total),
        "paid": num(if doc.doc_type == "receipt" { t.total } else { t.paid }),
        "status": doc_state(&doc.computed_status()),
        "url": token.map_or(Value::Null, |t| Value::String(share_url(&t))),
        "locked": locked,
    })
}

/// `SAME_DOC`: lo que se pone al día de un documento ya publicado.
pub const SAME_DOC: [&str; 10] = ["number", "title", "issue_date", "due_date", "currency", "total", "paid", "status", "url", "locked"];

fn loose_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// Lo que hay que cambiar en la fila publicada (`None` si está al día), como `syncDocs`.
pub fn doc_patch(next: &Value, row: &Value) -> Option<Value> {
    let same = |k: &str| {
        if k == "total" || k == "paid" {
            let a = next.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let b = row.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0);
            (a - b).abs() < 1e-9
        } else {
            loose_text(next.get(k)) == loose_text(row.get(k))
        }
    };
    if SAME_DOC.iter().all(|k| same(k)) {
        return None;
    }
    Some(Value::Object(SAME_DOC.iter().map(|k| ((*k).to_string(), next.get(*k).cloned().unwrap_or(Value::Null))).collect()))
}

/* ── Proyectos ─────────────────────────────────────────────────────────── */

fn minutes_of<'a>(entries: impl Iterator<Item = &'a TimeEntry>) -> f64 {
    entries.map(|e| e.minutes).sum()
}

/// `projectRow`: la fila de `portal_projects` de un proyecto (con `today` en ISO local).
pub fn project_row(p: &Project, tasks: &[Task], time: &[TimeEntry], client_id: &str, today: &str) -> Value {
    let mine: Vec<&Task> = tasks.iter().filter(|t| t.project_id == p.id).collect();
    let hours: Vec<&TimeEntry> = time.iter().filter(|e| e.project_id == p.id && !e.running).collect();
    let month = today.get(..7).unwrap_or("");
    let mut upcoming: Vec<&Task> = mine.iter().copied().filter(|t| t.status != "done" && !t.due_date.is_empty()).collect();
    upcoming.sort_by(|a, b| a.due_date.cmp(&b.due_date));
    let upcoming: Vec<Value> = upcoming.iter().take(5).map(|t| json!({ "title": cut(&t.title, 200), "due": t.due_date, "status": t.status })).collect();
    let status = if ["pending", "active", "paused", "completed"].contains(&p.status.as_str()) { p.status.as_str() } else { "active" };
    let name = if p.name.is_empty() { "Proyecto".to_string() } else { cut(&p.name, 200) };
    json!({
        "client_id": client_id,
        "crm_project_id": p.id,
        "name": name,
        "code": opt(&p.code),
        "status": status,
        "stages": p.stages.iter().map(|s| json!({ "name": s.name, "done": s.done, "done_at": opt(&s.done_at) })).collect::<Vec<_>>(),
        "tasks_done": mine.iter().filter(|t| t.status == "done").count(),
        "tasks_total": mine.len(),
        "minutes_month": num(minutes_of(hours.iter().copied().filter(|e| e.date.get(..7) == Some(month)))),
        "minutes_total": num(minutes_of(hours.iter().copied())),
        "start_date": opt(&p.start_date),
        "due_date": opt(&p.due_date),
        "upcoming": upcoming,
        "description": opt(&cut(&p.description, 2000)),
    })
}

/// `PROJECT_KEYS`: lo que se compara para saber si un proyecto cambió.
pub const PROJECT_KEYS: [&str; 12] = ["name", "code", "status", "stages", "tasks_done", "tasks_total", "minutes_month", "minutes_total", "start_date", "due_date", "upcoming", "description"];

/// Iguala números (`30` y `30.0`) y deja el resto como está, para comparar con lo que devuelve Postgres.
fn normalized(v: &Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().map_or_else(|| v.clone(), num),
        Value::Array(a) => Value::Array(a.iter().map(normalized).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), normalized(x))).collect()),
        other => other.clone(),
    }
}

/// Si el proyecto publicado ya está como `next` (`PROJECT_KEYS.every(sameJson)`).
pub fn same_project(next: &Value, before: &Value) -> bool {
    PROJECT_KEYS.iter().all(|k| normalized(next.get(*k).unwrap_or(&Value::Null)) == normalized(before.get(*k).unwrap_or(&Value::Null)))
}

/// Las publicaciones de `portal_posts` de las etapas completadas que aún no llegaron (`seen`
/// guarda `cliente|negocio:stage:<id>`). Sólo avisa al teléfono la más reciente, y si es de los
/// últimos dos días: completar la última completa también las anteriores (un aviso, no cuatro).
pub fn stage_posts(p: &Project, client_id: &str, seen: &HashSet<String>, now_iso: &str, now_ms: i64) -> Vec<Value> {
    let fresh: Vec<&crate::models::ProjectStage> =
        p.stages.iter().filter(|s| s.done && !s.id.is_empty() && !seen.contains(&format!("{client_id}|negocio:stage:{}", s.id))).collect();
    let newest = fresh.iter().copied().fold(None::<&crate::models::ProjectStage>, |top, x| match top {
        Some(t) if x.done_at < t.done_at => Some(t),
        _ => Some(x),
    });
    let two_days = now_ms - 2 * 86_400_000;
    let last_id = p.stages.last().map(|s| s.id.as_str());
    fresh
        .iter()
        .map(|s| {
            let at = if s.done_at.is_empty() { now_iso.to_string() } else { s.done_at.clone() };
            let last = Some(s.id.as_str()) == last_id;
            let is_newest = newest.is_some_and(|n| std::ptr::eq(n, *s));
            json!({
                "client_id": client_id,
                "kind": if last { "delivery" } else { "milestone" },
                "title": cut(&if last { format!("Proyecto entregado: {}", p.name) } else { format!("Etapa completada: {}", s.name) }, 200),
                "body": if last { Value::Null } else { Value::String(p.name.clone()) },
                "occurred_at": at,
                "source": format!("negocio:stage:{}", s.id),
                "notify": is_newest && parse_ms(&at).is_some_and(|t| t > two_days),
            })
        })
        .collect()
}

/* ── Datos del cliente ─────────────────────────────────────────────────── */

/// `FIELDS`: (campo, nombre, largo máximo en el portal).
pub const FIELDS: [(&str, &str, usize); 4] = [("email", "Correo", 200), ("phone", "Teléfono", 40), ("address", "Dirección", 300), ("website", "Web", 300)];

pub fn field_label(k: &str) -> &'static str {
    FIELDS.iter().find(|f| f.0 == k).map_or("", |f| f.1)
}

pub fn customer_field<'a>(c: &'a Customer, k: &str) -> &'a str {
    match k {
        "email" => &c.email,
        "phone" => &c.phone,
        "address" => &c.address,
        "website" => &c.website,
        _ => "",
    }
}

pub fn set_customer_field(c: &mut Customer, k: &str, v: &str) {
    match k {
        "email" => c.email = v.into(),
        "phone" => c.phone = v.into(),
        "address" => c.address = v.into(),
        "website" => c.website = v.into(),
        _ => {}
    }
}

/// Un dato que está en los dos lados y no coincide: lo decide la persona.
#[derive(Debug, Clone, PartialEq)]
pub struct Differ {
    pub portal_id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub field: &'static str,
    pub negocio: String,
    pub app: String,
}

/// Lo que hay que hacer con los datos de un cliente y su portal (`syncCustomers`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomerSync {
    /// Lo que se sube al portal (lo que le falta).
    pub to_portal: Map<String, Value>,
    /// Lo que entra en la ficha de Negocio (lo que le falta).
    pub to_negocio: Vec<(&'static str, String)>,
    pub differ: Vec<Differ>,
}

pub fn customer_sync(c: &Customer, portal: &PortalClient) -> CustomerSync {
    let mut out = CustomerSync::default();
    for (k, _, max) in FIELDS {
        let a = customer_field(c, k).trim();
        let b = portal.field(k).trim();
        if !a.is_empty() && b.is_empty() {
            out.to_portal.insert(k.into(), Value::String(cut(a, max)));
        } else if !b.is_empty() && a.is_empty() {
            out.to_negocio.push((k, b.to_string()));
        } else if !a.is_empty() && a != b {
            out.differ.push(Differ {
                portal_id: portal.id.clone(),
                customer_id: c.id.clone(),
                customer_name: c.name.clone(),
                field: k,
                negocio: a.to_string(),
                app: b.to_string(),
            });
        }
    }
    out
}

/* ── El trabajo de hoy ─────────────────────────────────────────────────── */

#[derive(Debug, Clone, PartialEq)]
pub struct WorkItem {
    pub title: String,
    pub minutes: Option<f64>,
    /// `negocio:task:<id>` o `negocio:time:<id>`: lo que evita repetirlo en el reporte.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkGroup {
    pub customer_id: String,
    pub customer_name: String,
    pub items: Vec<WorkItem>,
}

/// `todayWork`: lo terminado hoy (tareas hechas y horas apuntadas), por cliente.
pub fn today_work_tz<Tz: TimeZone>(customers: &[Customer], projects: &[Project], tasks: &[Task], time: &[TimeEntry], today: &str, tz: &Tz) -> Vec<WorkGroup>
where
    Tz::Offset: std::fmt::Display,
{
    let mut groups: Vec<WorkGroup> = Vec::new();
    let customer_of = |pid: &str| projects.iter().find(|p| p.id == pid).map(|p| p.customer_id.as_str()).unwrap_or("");
    let mut add = |cid: &str, item: WorkItem| {
        let Some(c) = customers.iter().find(|c| !cid.is_empty() && c.id == cid) else { return };
        match groups.iter_mut().find(|g| g.customer_id == cid) {
            Some(g) => g.items.push(item),
            None => groups.push(WorkGroup { customer_id: c.id.clone(), customer_name: c.name.clone(), items: vec![item] }),
        }
    };
    let done_today = |t: &Task| t.status == "done" && !t.done_at.is_empty() && local_day_tz(&t.done_at, tz) == today;
    let minutes_of_task = |id: &str| time.iter().filter(|e| e.task_id == id && e.date == today).map(|e| e.minutes).sum::<f64>();
    for t in tasks {
        if !done_today(t) || t.title.is_empty() {
            continue;
        }
        let m = minutes_of_task(&t.id);
        add(customer_of(&t.project_id), WorkItem { title: t.title.clone(), minutes: (m > 0.0).then_some(m), source: format!("negocio:task:{}", t.id) });
    }
    for e in time {
        if e.date != today || e.running {
            continue;
        }
        let task = tasks.iter().find(|t| !e.task_id.is_empty() && t.id == e.task_id);
        if task.is_some_and(done_today) {
            continue;
        }
        let title = if e.note.trim().is_empty() { task.map(|t| t.title.trim()).unwrap_or("") } else { e.note.trim() };
        if !title.is_empty() {
            add(customer_of(&e.project_id), WorkItem { title: title.to_string(), minutes: (e.minutes > 0.0).then_some(e.minutes), source: format!("negocio:time:{}", e.id) });
        }
    }
    groups
}

pub fn today_work(customers: &[Customer], projects: &[Project], tasks: &[Task], time: &[TimeEntry], today: &str) -> Vec<WorkGroup> {
    today_work_tz(customers, projects, tasks, time, today, &chrono::Local)
}

/// Las filas de `portal_work` de lo que aún no está en su reporte (`have`: las `source` que ya hay).
pub fn work_rows(client_id: &str, items: &[WorkItem], have: &[String], day: &str, now_iso: &str) -> Vec<Value> {
    items
        .iter()
        .filter(|it| !have.contains(&it.source))
        .map(|it| {
            json!({
                "client_id": client_id,
                "title": cut(&it.title, 200),
                "status": "done",
                "day": day,
                "minutes": it.minutes.map_or(Value::Null, |m| json!((m.round() as i64).min(1440))),
                "category": Value::Null,
                "source": it.source,
                "done_at": now_iso,
            })
        })
        .collect()
}

/* ── Lo que piden los clientes ─────────────────────────────────────────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskKind {
    Submission,
    Task,
    Idea,
    Changes,
    Meeting,
}

impl AskKind {
    /// La pestaña de «Portal de clientes» donde se atiende.
    pub fn tab(self) -> &'static str {
        match self {
            AskKind::Submission | AskKind::Task => "peticiones",
            AskKind::Idea | AskKind::Changes => "marketing",
            AskKind::Meeting => "reuniones",
        }
    }
}

/// Algo que espera al estudio en un portal (`clientAsks`).
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub r#ref: String,
    pub client_id: String,
    pub client: String,
    pub customer_id: String,
    pub at: String,
    pub kind: AskKind,
    pub what: String,
    pub title: String,
    pub detail: String,
    /// La tarea que ya salió de esto (`state.tasks.find(t => t.portal?.ref === ref)`).
    pub task_id: Option<String>,
}

fn first_line(s: &str, n: usize) -> String {
    cut(s.split('\n').next().unwrap_or(""), n)
}

/// La tarea que salió de lo que pidió un cliente.
pub fn task_of_ref<'a>(tasks: &'a [Task], r: &str) -> Option<&'a Task> {
    tasks.iter().find(|t| t.extra.get("portal").and_then(|p| p.get("ref")).and_then(Value::as_str) == Some(r))
}

/// `clientAsks`: une los envíos sin ver, las peticiones entregadas, los cambios e ideas y las
/// reuniones pedidas, del más nuevo al más viejo.
pub fn client_asks(portals: &[PortalClient], subs: &[Value], tasks: &[Value], content: &[Value], meetings: &[Value], negocio_tasks: &[Task]) -> Vec<Ask> {
    let name = |id: &str| portals.iter().find(|p| p.id == id).map_or_else(|| "Cliente".to_string(), |p| p.name.clone());
    let customer = |id: &str| portals.iter().find(|p| p.id == id).map(|p| p.crm_customer_id.clone()).unwrap_or_default();
    let who = |row: &Value, key: &str| {
        let a = str_of(row, key);
        if a.is_empty() { name(str_of(row, "client_id")) } else { a.to_string() }
    };
    let mut out: Vec<Ask> = Vec::new();
    let mut push = |r: String, row: &Value, at: &str, kind: AskKind, what: String, title: String, detail: String| {
        let client_id = str_of(row, "client_id").to_string();
        out.push(Ask { r#ref: r, client: name(&client_id), customer_id: customer(&client_id), client_id, at: at.into(), kind, what, title, detail, task_id: None });
    };
    for s in subs {
        let kind = match str_of(s, "kind") {
            "message" => "un mensaje",
            "link" => "un enlace",
            "file" => "un archivo",
            "video" => "un vídeo",
            _ => "algo",
        };
        let (body, url, file) = (str_of(s, "body"), str_of(s, "url"), str_of(s, "file_name"));
        let lead = [body, file, url].into_iter().find(|x| !x.is_empty()).unwrap_or("Envío");
        let file_line = if file.is_empty() { String::new() } else { format!("Archivo: {file}") };
        let detail = [body, url, file_line.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
        push(format!("submission:{}", str_of(s, "id")), s, str_of(s, "created_at"), AskKind::Submission, format!("{} envió {kind}", who(s, "author")), first_line(lead, 120), detail);
    }
    for t in tasks {
        push(
            format!("task:{}", str_of(t, "id")),
            t,
            str_of(t, "submitted_at"),
            AskKind::Task,
            "Petición entregada".into(),
            format!("Revisar: {}", str_of(t, "title")),
            str_of(t, "client_note").into(),
        );
    }
    for x in content {
        let (verdict, status) = (str_of(x, "client_verdict"), str_of(x, "status"));
        if verdict == "rejected" && (status == "scheduled" || status == "published") {
            continue;
        }
        let idea = str_of(x, "origin") == "client" && status == "idea" && verdict.is_empty();
        let kind = if idea { "idea" } else { verdict };
        let by = who(x, "client_verdict_name");
        let (what, verb, k) = match kind {
            "idea" => ("Propone una publicación".to_string(), "Idea del cliente", AskKind::Idea),
            "rejected" => (format!("{by} la rechazó"), "Rehacer", AskKind::Changes),
            _ => (format!("{by} pide cambios"), "Cambios", AskKind::Changes),
        };
        let at = [str_of(x, "client_verdict_at"), str_of(x, "created_at")].into_iter().find(|s| !s.is_empty()).unwrap_or("");
        push(
            format!("content:{}:{kind}", str_of(x, "id")),
            x,
            at,
            k,
            what,
            format!("{verb}: {}", str_of(x, "title")),
            str_of(x, "client_note").into(),
        );
    }
    for m in meetings {
        push(
            format!("meeting:{}", str_of(m, "id")),
            m,
            str_of(m, "created_at"),
            AskKind::Meeting,
            format!("{} pide una reunión", who(m, "author")),
            format!("Reunión: {}", str_of(m, "topic")),
            str_of(m, "notes").into(),
        );
    }
    for a in out.iter_mut() {
        a.task_id = task_of_ref(negocio_tasks, &a.r#ref).map(|t| t.id.clone());
    }
    out.sort_by_key(|a| std::cmp::Reverse(parse_ms(&a.at).unwrap_or(i64::MIN)));
    out
}

/// `askToTask`: lo que pidió el cliente, como una tarea «Solicitud» de su proyecto activo.
/// Devuelve la tarea y el nombre del proyecto donde entra.
pub fn ask_to_task(item: &Ask, work: &Work, now_iso: &str) -> (Task, Option<String>) {
    let project = work.projects.iter().find(|p| !item.customer_id.is_empty() && p.customer_id == item.customer_id && p.status != "completed");
    let mut task = work.new_task(project.map_or("", |p| p.id.as_str()), "request", "");
    task.title = cut(&item.title, 200);
    let from = format!("Desde el portal de {}.", item.client);
    task.description = [item.detail.as_str(), from.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
    task.priority = "medium".into();
    task.extra.insert(
        "portal".into(),
        json!({ "clientId": item.client_id, "ref": item.r#ref, "kind": item.r#ref.split(':').next().unwrap_or(""), "at": now_iso }),
    );
    (task, project.map(|p| p.name.clone()))
}

/* ── Valoraciones y resumen ────────────────────────────────────────────── */

#[derive(Debug, Clone, PartialEq)]
pub struct Rating {
    pub client_id: String,
    pub month: String,
    pub avg: f64,
    pub count: usize,
}

/// `ratingsByPortal`: la media del último mes valorado de cada portal.
pub fn ratings_by_portal(rows: &[Value]) -> Vec<Rating> {
    let mut by: Vec<(String, Vec<(String, Vec<f64>)>)> = Vec::new();
    for r in rows {
        let (cid, month) = (str_of(r, "client_id").to_string(), str_of(r, "month").to_string());
        let score = r.get("score").and_then(Value::as_f64).unwrap_or(0.0);
        let months = match by.iter_mut().find(|(c, _)| *c == cid) {
            Some((_, m)) => m,
            None => {
                by.push((cid, Vec::new()));
                &mut by.last_mut().expect("recién añadido").1
            }
        };
        match months.iter_mut().find(|(m, _)| *m == month) {
            Some((_, s)) => s.push(score),
            None => months.push((month, vec![score])),
        }
    }
    by.into_iter()
        .filter_map(|(client_id, mut months)| {
            months.sort_by(|a, b| b.0.cmp(&a.0));
            let (month, scores) = months.into_iter().next()?;
            Some(Rating { client_id, month, avg: scores.iter().sum::<f64>() / scores.len() as f64, count: scores.len() })
        })
        .collect()
}

/// Una semana de la gráfica «Actividad».
#[derive(Debug, Clone, PartialEq)]
pub struct Week {
    pub label: String,
    pub subs: usize,
    pub tasks: usize,
}

/// Las 8 semanas de «Actividad»: lo que te mandaron (`subs`) y las peticiones (`tasks`), por
/// `created_at`, terminando ahora.
pub fn activity_weeks(subs: &[Value], tasks: &[Value], now_ms: i64) -> Vec<Week> {
    const WEEK: i64 = 7 * 86_400_000;
    (0..8)
        .map(|i| {
            let from = now_ms - (8 - i) * WEEK;
            let to = from + WEEK;
            let in_week = |row: &&Value| parse_ms(str_of(row, "created_at")).is_some_and(|t| t >= from && t < to);
            let label_day = chrono::DateTime::from_timestamp_millis(to - 86_400_000).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default();
            Week { label: short_date_es(&label_day), subs: subs.iter().filter(in_week).count(), tasks: tasks.iter().filter(in_week).count() }
        })
        .collect()
}

/// «4,3»: la media con coma (sobre 5; el escritorio no usa la estrella de texto, va sin símbolos).
pub fn rating_text(avg: Option<f64>) -> String {
    avg.map_or_else(|| "—".into(), |a| format!("{a:.1}").replace('.', ","))
}

/// Personas distintas con acceso en un portal (`portal_members`).
pub fn people_in(members: &[Value], client_id: &str) -> usize {
    members.iter().filter(|m| str_of(m, "client_id") == client_id).map(|m| str_of(m, "user_id")).collect::<HashSet<_>>().len()
}

/* ── Identidad ────────────────────────────────────────────────────────── */

/// `FONTS`: clave y familia de los títulos.
pub const FONTS: [(&str, &str); 9] = [
    ("inter", "Inter"),
    ("dm-sans", "DM Sans"),
    ("poppins", "Poppins"),
    ("montserrat", "Montserrat"),
    ("outfit", "Outfit"),
    ("space-grotesk", "Space Grotesk"),
    ("nunito", "Nunito"),
    ("playfair", "Playfair Display"),
    ("fraunces", "Fraunces"),
];
/// `RADII`: clave, nombre y el radio de las tarjetas.
pub const RADII: [(&str, &str, f32); 3] = [("recto", "Rectas", 12.0), ("suave", "Suaves", 24.0), ("redondo", "Redondas", 32.0)];
pub const HEROES: [(&str, &str); 3] = [("degradado", "Degradado"), ("liso", "Color liso"), ("imagen", "Imagen")];
pub const THEMES: [(&str, &str); 3] = [("auto", "Automático"), ("light", "Claro"), ("dark", "Oscuro")];
pub const COLORS: [&str; 12] = ["#00b8d4", "#387aff", "#5b4cff", "#7c4dff", "#e1306c", "#ff5a36", "#c26a3d", "#ff9800", "#f5b800", "#34c759", "#14b8a6", "#111111"];
/// El secundario que se enseña cuando está en «Automático».
pub const ACCENT2_FALLBACK: &str = "#1b66b8";

/// Lo que edita Identidad (`IdentityEditor`): el portal y su `brand` con `BRAND_DEFAULTS`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Identity {
    pub name: String,
    pub accent: String,
    pub welcome: String,
    pub logo_url: String,
    pub app_name: String,
    pub accent2: String,
    pub font: String,
    pub radius: String,
    pub hero: String,
    pub theme: String,
    pub cover: String,
    /// Lo demás de `brand`, para no perderlo al guardar.
    pub extra: Map<String, Value>,
}

impl Identity {
    pub fn from_row(row: &Value) -> Self {
        let brand = row.get("brand").and_then(Value::as_object).cloned().unwrap_or_default();
        let b = |k: &str, def: &str| brand.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(def).to_string();
        let mut extra = brand.clone();
        for k in ["app_name", "accent2", "font", "radius", "hero", "theme", "cover"] {
            extra.remove(k);
        }
        Self {
            name: str_of(row, "name").into(),
            accent: str_of(row, "accent").into(),
            welcome: str_of(row, "welcome").into(),
            logo_url: str_of(row, "logo_url").into(),
            app_name: b("app_name", ""),
            accent2: b("accent2", ""),
            font: b("font", "inter"),
            radius: b("radius", "suave"),
            hero: b("hero", "degradado"),
            theme: b("theme", "auto"),
            cover: b("cover", ""),
            extra,
        }
    }

    /// Lo que se guarda en `portal_clients` (`save`): sin las claves vacías de `brand`.
    pub fn patch(&self) -> Value {
        let mut brand = self.extra.clone();
        for (k, v) in [
            ("app_name", self.app_name.trim()),
            ("accent2", &self.accent2),
            ("font", &self.font),
            ("radius", &self.radius),
            ("hero", &self.hero),
            ("theme", &self.theme),
            ("cover", &self.cover),
        ] {
            if v.is_empty() {
                brand.remove(k);
            } else {
                brand.insert(k.into(), json!(v));
            }
        }
        brand.retain(|_, v| !v.is_null() && v.as_str() != Some(""));
        let opt = |v: &str| if v.trim().is_empty() { Value::Null } else { json!(v.trim()) };
        json!({
            "name": self.name.trim(),
            "accent": self.accent,
            "welcome": opt(&self.welcome),
            "logo_url": opt(&self.logo_url),
            "brand": brand,
        })
    }

    /// El radio de las tarjetas con sus esquinas.
    pub fn card_radius(&self) -> f32 {
        RADII.iter().find(|r| r.0 == self.radius).map_or(24.0, |r| r.2)
    }

    pub fn font_family(&self) -> &'static str {
        FONTS.iter().find(|f| f.0 == self.font).map_or("Inter", |f| f.1)
    }
}

/* ── Accesos ──────────────────────────────────────────────────────────── */

/// Una cuenta de la función `portal` (`fn('users')`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortalUser {
    pub id: String,
    pub email: String,
    pub name: String,
    pub studio: bool,
    pub created_at: String,
    pub last_sign_in_at: String,
}

impl PortalUser {
    pub fn from_row(v: &Value) -> Self {
        Self {
            id: str_of(v, "id").into(),
            email: str_of(v, "email").into(),
            name: str_of(v, "name").into(),
            studio: v.get("studio").and_then(Value::as_bool).unwrap_or(false),
            created_at: str_of(v, "created_at").into(),
            last_sign_in_at: str_of(v, "last_sign_in_at").into(),
        }
    }

    /// El nombre, o el correo si no tiene.
    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() { &self.email } else { &self.name }
    }

    /// `u.email · entró hace 3 h` / `aún no ha entrado`.
    pub fn seen_text(&self, now_ms: i64) -> String {
        if self.last_sign_in_at.is_empty() { "aún no ha entrado".into() } else { format!("entró {}", ago(&self.last_sign_in_at, now_ms)) }
    }
}

/// Las opciones fijas del filtro de Accesos (además de un portal por id).
pub const ACCESS_FILTERS: [(&str, &str); 3] = [("todos", "Todas las cuentas"), ("estudio", "Solo el estudio"), ("sin", "Sin portal")];

/// Las membresías de una cuenta.
pub fn memberships<'a>(members: &'a [Value], user_id: &str) -> Vec<&'a Value> {
    members.iter().filter(|m| str_of(m, "user_id") == user_id).collect()
}

/// Cuántas excepciones propias tiene una membresía (sus permisos y sus secciones ocultas de antes).
pub fn member_exceptions(m: &Value) -> usize {
    let mut keys: HashSet<String> = m.get("perms").and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    if let Some(hidden) = m.get("hidden").and_then(Value::as_array) {
        for h in hidden.iter().filter_map(Value::as_str) {
            if let Some((_, k)) = SECTION_PERM.iter().find(|(s, _)| *s == h) {
                keys.insert((*k).to_string());
            }
        }
    }
    keys.len()
}

/// Lo que se ve en Accesos: el filtro, la búsqueda y primero el estudio, luego por nombre.
pub fn access_shown<'a>(users: &'a [PortalUser], members: &[Value], filter: &str, q: &str) -> Vec<&'a PortalUser> {
    let text = q.trim().to_lowercase();
    let mut out: Vec<&PortalUser> = users
        .iter()
        .filter(|u| {
            let mine = memberships(members, &u.id);
            match filter {
                "todos" | "" => {}
                "estudio" => {
                    if !u.studio {
                        return false;
                    }
                }
                "sin" => {
                    if u.studio || !mine.is_empty() {
                        return false;
                    }
                }
                id => {
                    if !mine.iter().any(|m| str_of(m, "client_id") == id) {
                        return false;
                    }
                }
            }
            text.is_empty() || format!("{} {}", u.name, u.email).to_lowercase().contains(&text)
        })
        .collect();
    out.sort_by(|a, b| b.studio.cmp(&a.studio).then_with(|| a.label().to_lowercase().cmp(&b.label().to_lowercase())));
    out
}

/// Lo que dice «Al día con los portales» al terminar (`Sync`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncReport {
    pub projects: usize,
    pub milestones: usize,
    pub docs: usize,
    pub to_portal: usize,
    pub to_negocio: usize,
    pub posts_synced: usize,
    pub media_synced: usize,
    pub differ: Vec<Differ>,
}

impl SyncReport {
    pub fn text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.projects > 0 {
            parts.push(plural(self.projects, "proyecto al día", "proyectos al día"));
        }
        if self.milestones > 0 {
            parts.push(plural(self.milestones, "hito nuevo", "hitos nuevos"));
        }
        if self.docs > 0 {
            parts.push(plural(self.docs, "documento al día", "documentos al día"));
        }
        if self.posts_synced > 0 {
            parts.push(plural(self.posts_synced, "publicación sincronizada", "publicaciones sincronizadas"));
        }
        if self.media_synced > 0 {
            parts.push(plural(self.media_synced, "imagen copiada", "imágenes copiadas"));
        }
        if self.to_portal > 0 {
            parts.push(format!("datos a {}", plural(self.to_portal, "portal", "portales")));
        }
        if self.to_negocio > 0 {
            parts.push(format!("datos de {} a Negocio", plural(self.to_negocio, "portal", "portales")));
        }
        if parts.is_empty() { "Todo estaba al día.".into() } else { format!("Hecho: {}.", parts.join(" · ")) }
    }
}

/* ── Conversaciones (`portal_comments`, como el chat de la app) ─────────── */

/// Un mensaje de una conversación del portal: el chat directo o los comentarios de una pieza, una
/// petición, un anuncio, un trabajo o una reunión.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatMsg {
    pub id: String,
    pub client_id: String,
    pub target: String,
    pub target_id: String,
    pub author: String,
    pub from_studio: bool,
    pub body: String,
    pub created_at: String,
    /// Cuántas fotos lleva (se ven en la app).
    pub photos: usize,
    /// Las rutas (bucket `portal`) y los nombres de sus fotos.
    pub files: Vec<(String, String)>,
}

impl ChatMsg {
    pub fn from_row(v: &Value) -> Self {
        Self {
            id: str_of(v, "id").into(),
            client_id: str_of(v, "client_id").into(),
            target: str_of(v, "target").into(),
            target_id: str_of(v, "target_id").into(),
            author: str_of(v, "author").into(),
            from_studio: v.get("from_studio").and_then(Value::as_bool).unwrap_or(false),
            body: str_of(v, "body").into(),
            created_at: str_of(v, "created_at").into(),
            photos: v.get("attachments").and_then(Value::as_array).map_or(0, Vec::len),
            files: v
                .get("attachments")
                .and_then(Value::as_array)
                .map(|list| list.iter().map(|a| (str_of(a, "path").to_string(), str_of(a, "name").to_string())).filter(|(path, _)| !path.is_empty()).collect())
                .unwrap_or_default(),
        }
    }

    /// `threadKeyOf` de la app: `objetivo:id`.
    pub fn thread_key(&self) -> String {
        thread_key(&self.target, &self.target_id)
    }

    /// Lo que se lee del mensaje: el texto o, si solo lleva fotos, «Foto adjunta».
    pub fn text(&self) -> String {
        if !self.body.trim().is_empty() {
            self.body.trim().to_string()
        } else if self.photos > 1 {
            format!("{} fotos adjuntas", self.photos)
        } else {
            "Foto adjunta".into()
        }
    }
}

pub fn thread_key(target: &str, target_id: &str) -> String {
    format!("{target}:{target_id}")
}

/// De qué es una conversación.
pub fn target_label(target: &str) -> &'static str {
    match target {
        "content" => "Publicación",
        "task" => "Petición",
        "post" => "Anuncio",
        "work" => "Trabajo",
        "meeting" => "Reunión",
        _ => "Chat directo",
    }
}

/// Una conversación: de qué portal y sobre qué, su último mensaje, cuántos hay y cuántos del
/// cliente quedan sin leer por el estudio.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatThread {
    pub key: String,
    pub client_id: String,
    pub target: String,
    pub target_id: String,
    pub title: String,
    pub last: ChatMsg,
    pub count: usize,
    pub unread: usize,
}

/// Agrupa los mensajes por conversación (la más reciente primero). `reads`: hasta dónde leyó el
/// estudio cada hilo, por `(portal, hilo)`; `titles`: el título de cada cosa comentada, por su id
/// (el chat directo se llama como su portal, en `portal_names`).
pub fn group_threads(msgs: &[ChatMsg], reads: &HashMap<(String, String), String>, titles: &HashMap<String, String>, portal_names: &HashMap<String, String>) -> Vec<ChatThread> {
    let mut by: Vec<ChatThread> = Vec::new();
    let mut sorted: Vec<&ChatMsg> = msgs.iter().collect();
    sorted.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    for m in sorted {
        let key = m.thread_key();
        let read = reads.get(&(m.client_id.clone(), key.clone())).map(String::as_str).unwrap_or("");
        let unread = usize::from(!m.from_studio && m.created_at.as_str() > read);
        match by.iter_mut().find(|t| t.key == key && t.client_id == m.client_id) {
            Some(t) => {
                t.last = m.clone();
                t.count += 1;
                t.unread += unread;
            }
            None => {
                let title = match m.target.as_str() {
                    "portal" => portal_names.get(&m.client_id).cloned().unwrap_or_else(|| "Chat directo".into()),
                    _ => titles.get(&m.target_id).cloned().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| target_label(&m.target).to_string()),
                };
                by.push(ChatThread { key, client_id: m.client_id.clone(), target: m.target.clone(), target_id: m.target_id.clone(), title, last: m.clone(), count: 1, unread });
            }
        }
    }
    by.sort_by(|a, b| b.last.created_at.cmp(&a.last.created_at));
    by
}

/* ── Imágenes de la marca (logo e imagen del inicio) ───────────────────── */

/// El bucket de Storage de los portales (`BUCKET` de `src/portal/config.js`).
pub const PORTAL_BUCKET: &str = "portal";

/// Lo más que pesa el logo o la imagen del inicio de un portal (`upload` de la web: 8 MB).
pub const BRAND_IMAGE_MAX: u64 = 8 * 1024 * 1024;

/// Qué imagen es, por sus primeros bytes: su tipo (PNG, JPG, WebP, GIF o SVG), o `None` si no es
/// una imagen que se pueda enseñar en la app del cliente.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    let head = head.trim_start_matches('\u{feff}').trim_start();
    if head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg")) {
        return Some("image/svg+xml");
    }
    None
}

/// `safeName`: el nombre del archivo sin acentos ni signos (los últimos 60 caracteres).
pub fn safe_file_name(name: &str) -> String {
    let folded: String = name
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'A',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'É' | 'È' | 'Ë' | 'Ê' => 'E',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
            'ñ' => 'n',
            'Ñ' => 'N',
            'ç' => 'c',
            'Ç' => 'C',
            c => c,
        })
        .collect();
    let mut out = String::new();
    for c in folded.chars() {
        let ok = c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
        let ch = if ok { c } else { '-' };
        if ch == '-' && out.ends_with('-') {
            continue;
        }
        out.push(ch);
    }
    let tail: String = out.chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect();
    if tail.is_empty() { "archivo".into() } else { tail }
}

/// Dónde va una foto que manda el estudio por el chat: `{portal}/chat/estudio/{marca}-{nombre}`
/// (junto a las del teléfono, `{portal}/chat/{usuario}/…`).
pub fn chat_file_path(client_id: &str, file_name: &str, tag: &str) -> String {
    let tag: String = tag.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("{client_id}/chat/estudio/{tag}-{}", safe_file_name(file_name))
}

/// Dónde va un archivo que se comparte como recurso: `{portal}/recursos/{marca}-{nombre}`.
pub fn resource_path(client_id: &str, file_name: &str, tag: &str) -> String {
    let tag: String = tag.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("{client_id}/recursos/{tag}-{}", safe_file_name(file_name))
}

/// El tipo de un archivo por su nombre (para el recurso y la app del cliente).
pub fn file_mime(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "aac" => "audio/aac",
        "txt" => "text/plain",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
}

/// Los tipos que admite el bucket `portal`: la misma lista que
/// `supabase/migrations/20261204180000_portal_security_hardening.sql`. Quedan fuera las páginas
/// web, los SVG y los instaladores, que podrían ejecutar algo al abrirlos.
pub const PORTAL_MIME_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/heic",
    "image/heif",
    "image/avif",
    "application/pdf",
    "video/mp4",
    "video/quicktime",
    "video/webm",
    "audio/mpeg",
    "audio/mp4",
    "audio/ogg",
    "audio/webm",
    "audio/wav",
    "audio/aac",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.ms-powerpoint",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "text/plain",
    "text/csv",
    "application/zip",
];

/// Si el bucket `portal` admite ese tipo.
pub fn portal_accepts(mime: &str) -> bool {
    PORTAL_MIME_TYPES.contains(&mime)
}

/// Por qué no se puede subir ese tipo al portal y qué hacer en su lugar, o `None` si se puede.
pub fn portal_type_problem(mime: &str) -> Option<&'static str> {
    if portal_accepts(mime) {
        None
    } else if mime == "image/svg+xml" {
        Some("El portal no admite SVG, porque puede llevar código dentro. Mándalo en PNG o en PDF.")
    } else {
        Some("El portal no admite ese tipo de archivo. Mándalo en PDF, imagen, vídeo, audio u Office, o comprímelo en un ZIP.")
    }
}

/// El `kind` de `portal_resources` de un archivo: imagen, vídeo, documento o archivo.
pub fn resource_kind(mime: &str) -> &'static str {
    if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("video/") {
        "video"
    } else if mime == "application/pdf" || mime.contains("word") || mime.contains("presentation") || mime.contains("sheet") || mime.starts_with("text/") {
        "doc"
    } else {
        "file"
    }
}

/// Dónde va una imagen de la marca en el bucket: `{portal}/marca/{marca de 8}-{logo|cover}-{nombre}`.
pub fn brand_image_path(client_id: &str, kind: &str, file_name: &str, tag: &str) -> String {
    let tag: String = tag.chars().filter(char::is_ascii_alphanumeric).collect();
    let tag = &tag[tag.len().saturating_sub(8)..];
    format!("{client_id}/marca/{tag}-{kind}-{}", safe_file_name(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ProjectStage;
    use chrono::FixedOffset;

    #[test]
    fn chat_threads_group_like_the_app_and_count_what_the_studio_has_not_read() {
        let msg = |id: &str, target: &str, tid: &str, studio: bool, at: &str, body: &str| ChatMsg {
            id: id.into(),
            client_id: "p1".into(),
            target: target.into(),
            target_id: tid.into(),
            author: if studio { "Estudio".into() } else { "Laura".into() },
            from_studio: studio,
            body: body.into(),
            created_at: at.into(),
            photos: 0,
            files: Vec::new(),
        };
        let msgs = vec![
            msg("1", "content", "c1", false, "2026-12-10T10:00:00Z", "¿Le cambiamos el color?"),
            msg("2", "content", "c1", true, "2026-12-10T11:00:00Z", "Sí, ahora va"),
            msg("3", "content", "c1", false, "2026-12-10T12:00:00Z", "Perfecto"),
            msg("4", "portal", "p1", false, "2026-12-11T09:00:00Z", ""),
            msg("5", "task", "t9", false, "2026-12-09T09:00:00Z", "Listo el logo"),
        ];
        let mut reads = HashMap::new();
        reads.insert(("p1".to_string(), "content:c1".to_string()), "2026-12-10T11:30:00Z".to_string());
        let titles: HashMap<String, String> = [("c1".to_string(), "Reel del lanzamiento".to_string())].into_iter().collect();
        let names: HashMap<String, String> = [("p1".to_string(), "Café Aroma".to_string())].into_iter().collect();
        let t = group_threads(&msgs, &reads, &titles, &names);
        assert_eq!(t.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), vec!["portal:p1", "content:c1", "task:t9"]);
        assert_eq!((t[0].title.as_str(), t[0].unread, t[0].last.text()), ("Café Aroma", 1, "Foto adjunta".to_string()));
        assert_eq!((t[1].title.as_str(), t[1].count, t[1].unread, t[1].last.id.as_str()), ("Reel del lanzamiento", 3, 1, "3"));
        assert_eq!((t[2].title.as_str(), t[2].unread), ("Petición", 1));
        assert_eq!(target_label("meeting"), "Reunión");
        let row = serde_json::json!({ "id": "m", "client_id": "p1", "target": "post", "target_id": "x", "from_studio": true, "body": "", "attachments": ["a", "b"] });
        let m = ChatMsg::from_row(&row);
        assert_eq!((m.thread_key(), m.text(), m.from_studio), ("post:x".to_string(), "2 fotos adjuntas".to_string(), true));
    }

    #[test]
    fn brand_images_are_checked_and_placed_like_the_web() {
        assert_eq!(image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A]), Some("image/png"));
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_mime(b"RIFF\x10\x00\x00\x00WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_mime(b"GIF89a..."), Some("image/gif"));
        assert_eq!(image_mime(b"<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 1 1\"></svg>"), Some("image/svg+xml"));
        assert_eq!(image_mime(b"%PDF-1.7"), None);
        assert_eq!(image_mime(b""), None);
        assert_eq!(safe_file_name("Logo Café Ñandú (final).png"), "Logo-Cafe-Nandu-final-.png");
        assert_eq!(safe_file_name("¿?"), "-");
        assert_eq!(safe_file_name(""), "archivo");
        assert_eq!(safe_file_name(&format!("{}.jpg", "a".repeat(80))).len(), 60);
        assert_eq!(brand_image_path("c-1", "logo", "Mi logo.png", "mimg_19b2f3c4d5e_7"), "c-1/marca/f3c4d5e7-logo-Mi-logo.png");
        assert!(brand_image_path("c-1", "cover", "x.jpg", "ab").starts_with("c-1/marca/ab-cover-"));
    }

    fn task(id: &str, project: &str, status: &str, done_at: &str, title: &str) -> Task {
        Task { id: id.into(), project_id: project.into(), status: status.into(), done_at: done_at.into(), title: title.into(), ..Default::default() }
    }

    fn entry(id: &str, project: &str, task: &str, date: &str, minutes: f64, note: &str) -> TimeEntry {
        let mut e: TimeEntry = serde_json::from_value(json!({ "id": id, "projectId": project, "date": date })).expect("entrada");
        e.task_id = task.into();
        e.minutes = minutes;
        e.note = note.into();
        e
    }

    fn customer(id: &str, name: &str) -> Customer {
        Customer { id: id.into(), name: name.into(), ..Default::default() }
    }

    fn project(id: &str, customer: &str) -> Project {
        Project { id: id.into(), name: "Web".into(), customer_id: customer.into(), status: "active".into(), ..Default::default() }
    }

    #[test]
    fn texts_like_the_web() {
        assert_eq!(minutes_text(0.0), "");
        assert_eq!(minutes_text(45.0), "45 min");
        assert_eq!(minutes_text(120.0), "2 h");
        assert_eq!(minutes_text(95.0), "1 h 35 min");
        let now = parse_ms("2026-12-11T12:00:00Z").unwrap();
        assert_eq!(ago("", now), "nunca");
        assert_eq!(ago("2026-12-11T11:59:50Z", now), "hace 1 min");
        assert_eq!(ago("2026-12-11T09:00:00Z", now), "hace 3 h");
        assert_eq!(ago("2026-12-10T10:00:00Z", now), "ayer");
        assert_eq!(ago("2026-12-06T10:00:00Z", now), "hace 5 días");
        assert_eq!(ago("2026-10-02T10:00:00Z", now), "2 oct");
        assert_eq!(ago("2026-12-11 11:00:00+00", now), "hace 1 h");
        assert_eq!(plural(1, "persona", "personas"), "1 persona");
        assert_eq!(rating_text(Some(4.25)), "4,2");
        assert_eq!(rating_text(None), "—");
        assert_eq!(initials("Café del Mar"), "CD");
        assert_eq!(friendly("new row violates row-level security policy"), "Esta cuenta no tiene permiso: ¿es del estudio?");
    }

    #[test]
    fn perms_count_what_changed() {
        assert!(perm_default("docs.view") && perm_default("send") && !perm_default("posts.create"));
        assert_eq!(changed_perms(&json!({})), 0);
        assert_eq!(changed_perms(&json!({ "perms": { "send": true, "posts.create": true } })), 1);
        // Una sección oculta de antes cuenta como su permiso apagado.
        assert_eq!(changed_perms(&json!({ "hidden": ["leads"], "perms": { "leads.view": false } })), 1);
        assert!(!portal_allows(&json!({ "hidden": ["enviar"] }), "send"));
        assert!(role_allows("member", "send") && !role_allows("member", "business.edit") && !role_allows("viewer", "send"));
        assert_eq!(all_perm_keys().len(), 22);
    }

    #[test]
    fn project_rows_compare_like_postgres() {
        let mut p = project("p1", "c1");
        p.stages = vec![
            ProjectStage { id: "s1".into(), name: "Diseño".into(), done: true, done_at: "2026-12-10T10:00:00Z".into(), ..Default::default() },
            ProjectStage { id: "s2".into(), name: "Entrega".into(), ..Default::default() },
        ];
        let mut t2 = task("t2", "p1", "todo", "", "Logo");
        t2.due_date = "2026-12-20".into();
        let tasks = vec![task("t1", "p1", "done", "2026-12-10T10:00:00Z", "Boceto"), t2, task("t3", "otro", "done", "", "x")];
        let time = vec![entry("e1", "p1", "", "2026-12-02", 30.0, ""), entry("e2", "p1", "", "2026-11-28", 60.0, "")];
        let row = project_row(&p, &tasks, &time, "cl1", "2026-12-11");
        assert_eq!(row["tasks_done"], 1);
        assert_eq!(row["tasks_total"], 2);
        assert_eq!(row["minutes_month"], 30);
        assert_eq!(row["minutes_total"], 90);
        assert_eq!(row["upcoming"][0]["title"], "Logo");
        assert_eq!(row["code"], Value::Null);
        // Lo que vuelve de Postgres: claves en otro orden y números con decimales.
        let mut back = row.clone();
        back["minutes_total"] = json!(90.0);
        back["stages"] = json!([{ "done": true, "done_at": "2026-12-10T10:00:00Z", "name": "Diseño" }, { "done_at": null, "name": "Entrega", "done": false }]);
        assert!(same_project(&row, &back));
        back["name"] = json!("Otra");
        assert!(!same_project(&row, &back));
    }

    #[test]
    fn stage_milestones_notify_only_the_newest_and_fresh() {
        let mut p = project("p1", "c1");
        p.name = "Tienda".into();
        p.stages = vec![
            ProjectStage { id: "s1".into(), name: "Diseño".into(), done: true, done_at: "2026-12-01T10:00:00Z".into(), ..Default::default() },
            ProjectStage { id: "s2".into(), name: "Código".into(), done: true, done_at: "2026-12-10T10:00:00Z".into(), ..Default::default() },
            ProjectStage { id: "s3".into(), name: "Entrega".into(), done: false, ..Default::default() },
        ];
        let now = "2026-12-11T10:00:00Z";
        let ms = parse_ms(now).unwrap();
        let posts = stage_posts(&p, "cl1", &HashSet::new(), now, ms);
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0]["notify"], false);
        assert_eq!(posts[1]["notify"], true);
        assert_eq!(posts[1]["title"], "Etapa completada: Código");
        assert_eq!(posts[1]["source"], "negocio:stage:s2");
        let seen: HashSet<String> = ["cl1|negocio:stage:s1".to_string(), "cl1|negocio:stage:s2".to_string()].into();
        assert!(stage_posts(&p, "cl1", &seen, now, ms).is_empty());
        // La última etapa es la entrega del proyecto.
        p.stages[2].done = true;
        p.stages[2].done_at = "2026-12-11T09:00:00Z".into();
        let last = stage_posts(&p, "cl1", &seen, now, ms);
        assert_eq!(last.len(), 1);
        assert_eq!(last[0]["kind"], "delivery");
        assert_eq!(last[0]["title"], "Proyecto entregado: Tienda");
        assert_eq!(last[0]["body"], Value::Null);
    }

    #[test]
    fn docs_publish_their_link_and_settle_like_sync_docs() {
        let mut doc: DocRecord = serde_json::from_value(json!({
            "id": "d1", "type": "invoice", "status": "sent", "number": "F-0001", "currency": "USD", "issueDate": "2026-12-01", "dueDate": "2099-01-01",
            "items": [{ "name": "Web", "qty": 1, "price": 100 }], "payments": [{ "amount": 40 }],
            "share": { "token": "abc", "hasPassword": true }
        }))
        .expect("documento");
        let row = doc_row(&doc, "cl1");
        assert_eq!(row["title"], "Web");
        assert_eq!(row["total"], 100);
        assert_eq!(row["paid"], 40);
        assert_eq!(row["status"], "partial");
        assert_eq!(row["url"], "https://schwarckdev.com/documento/#abc");
        assert_eq!(row["locked"], true);
        let mut published = row.clone();
        published["total"] = json!("100.00");
        assert_eq!(doc_patch(&row, &published), None);
        doc.payments[0].amount = 100.0;
        let patch = doc_patch(&doc_row(&doc, "cl1"), &published).expect("cambió");
        assert_eq!(patch["status"], "paid");
        assert_eq!(patch.as_object().unwrap().len(), SAME_DOC.len());
        assert_eq!(doc_state("overdue"), "open");
        assert_eq!(doc_state("issued"), "paid");
    }

    #[test]
    fn customer_data_fills_each_side_and_flags_differences() {
        let mut c = customer("c1", "Ana");
        c.email = "ana@a.com".into();
        c.website = "a.com".into();
        let portal = PortalClient::from_row(&json!({ "id": "cl1", "name": "Ana", "phone": "+58 1", "website": "b.com" }));
        let s = customer_sync(&c, &portal);
        assert_eq!(s.to_portal.get("email"), Some(&json!("ana@a.com")));
        assert_eq!(s.to_negocio, vec![("phone", "+58 1".to_string())]);
        assert_eq!(s.differ.len(), 1);
        assert_eq!((s.differ[0].field, s.differ[0].negocio.as_str(), s.differ[0].app.as_str()), ("website", "a.com", "b.com"));
    }

    #[test]
    fn today_work_groups_by_customer_without_repeating_hours() {
        let tz = FixedOffset::west_opt(4 * 3600).unwrap();
        let customers = vec![customer("c1", "Ana"), customer("c2", "Beto")];
        let projects = vec![project("p1", "c1"), project("p2", "c2")];
        // Terminada a las 2:00 UTC del 12 = el 11 en Caracas.
        let tasks = vec![task("t1", "p1", "done", "2026-12-12T02:00:00Z", "Logo"), task("t2", "p2", "todo", "", "Menú")];
        let time = vec![
            entry("e1", "p1", "t1", "2026-12-11", 50.0, ""),
            entry("e2", "p2", "t2", "2026-12-11", 30.0, ""),
            entry("e3", "p2", "", "2026-12-11", 15.0, "Llamada"),
            entry("e4", "p2", "", "2026-12-10", 15.0, "Ayer"),
        ];
        let g = today_work_tz(&customers, &projects, &tasks, &time, "2026-12-11", &tz);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].customer_name, "Ana");
        assert_eq!(g[0].items, vec![WorkItem { title: "Logo".into(), minutes: Some(50.0), source: "negocio:task:t1".into() }]);
        assert_eq!(g[1].items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), vec!["Menú", "Llamada"]);
        let rows = work_rows("cl2", &g[1].items, &["negocio:time:e2".to_string()], "2026-12-11", "2026-12-11T20:00:00Z");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["minutes"], 15);
        assert_eq!(rows[0]["status"], "done");
    }

    #[test]
    fn asks_merge_sort_and_become_request_tasks() {
        let portals = vec![PortalClient::from_row(&json!({ "id": "cl1", "name": "Ana", "crm_customer_id": "c1" }))];
        let subs = vec![json!({ "id": "s1", "client_id": "cl1", "kind": "file", "file_name": "logo.png", "author": "", "created_at": "2026-12-10T10:00:00Z" })];
        let tasks = vec![json!({ "id": "t1", "client_id": "cl1", "title": "Fotos", "client_note": "Van 3", "submitted_at": "2026-12-11T10:00:00Z" })];
        let content = vec![
            json!({ "id": "x1", "client_id": "cl1", "title": "Reel", "client_verdict": "changes", "client_verdict_name": "Ana P", "client_verdict_at": "2026-12-09T10:00:00Z", "status": "review" }),
            json!({ "id": "x2", "client_id": "cl1", "title": "Viejo", "client_verdict": "rejected", "status": "published", "created_at": "2026-12-01T10:00:00Z" }),
            json!({ "id": "x3", "client_id": "cl1", "title": "Promo", "origin": "client", "status": "idea", "created_at": "2026-12-08T10:00:00Z" }),
        ];
        let meetings = vec![json!({ "id": "m1", "client_id": "cl1", "topic": "Plan", "author": "Ana", "created_at": "2026-12-07T10:00:00Z" })];
        let mut existing = task("old", "", "request", "", "Ya");
        existing.extra.insert("portal".into(), json!({ "ref": "meeting:m1" }));
        let asks = client_asks(&portals, &subs, &tasks, &content, &meetings, &[existing]);
        assert_eq!(asks.iter().map(|a| a.r#ref.as_str()).collect::<Vec<_>>(), vec!["task:t1", "submission:s1", "content:x1:changes", "content:x3:idea", "meeting:m1"]);
        assert_eq!(asks[1].what, "Ana envió un archivo");
        assert_eq!(asks[1].title, "logo.png");
        assert_eq!(asks[1].detail, "Archivo: logo.png");
        assert_eq!(asks[2].what, "Ana P pide cambios");
        assert_eq!(asks[2].title, "Cambios: Reel");
        assert_eq!(asks[3].title, "Idea del cliente: Promo");
        assert_eq!(asks[4].task_id.as_deref(), Some("old"));

        let projects = vec![project("p1", "c1")];
        let settings = crate::editor::Settings::default();
        let work = Work::new(&projects, &[], &[], &[], &[], &settings);
        let (t, project_name) = ask_to_task(&asks[0], &work, "2026-12-11T12:00:00Z");
        assert_eq!(t.status, "request");
        assert_eq!(t.priority, "medium");
        assert_eq!(t.project_id, "p1");
        assert_eq!(project_name.as_deref(), Some("Web"));
        assert_eq!(t.description, "Van 3\n\nDesde el portal de Ana.");
        // «Ver» abre la pantalla de Desktop donde se atiende cada cosa.
        assert_eq!(asks.iter().map(|a| a.kind.tab()).collect::<Vec<_>>(), vec!["peticiones", "peticiones", "marketing", "marketing", "reuniones"]);
        assert_eq!(t.extra["portal"]["kind"], "task");
    }

    #[test]
    fn ratings_take_the_last_month_and_weeks_count_eight() {
        let rows = vec![
            json!({ "client_id": "a", "month": "2026-11", "score": 5 }),
            json!({ "client_id": "a", "month": "2026-12", "score": 4 }),
            json!({ "client_id": "a", "month": "2026-12", "score": 3 }),
            json!({ "client_id": "b", "month": "2026-10", "score": 5 }),
        ];
        let r = ratings_by_portal(&rows);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].month.as_str(), r[0].avg, r[0].count), ("2026-12", 3.5, 2));
        let now = parse_ms("2026-12-11T12:00:00Z").unwrap();
        let subs = vec![json!({ "created_at": "2026-12-10T12:00:00Z" }), json!({ "created_at": "2026-10-01T12:00:00Z" })];
        let w = activity_weeks(&subs, &[json!({ "created_at": "2026-12-01T12:00:00Z" })], now);
        assert_eq!(w.len(), 8);
        assert_eq!(w[7].subs, 1);
        assert_eq!(w[6].tasks, 1);
        assert_eq!(w.iter().map(|x| x.subs).sum::<usize>(), 1);
        let members = vec![json!({ "client_id": "a", "user_id": "u1" }), json!({ "client_id": "a", "user_id": "u1" }), json!({ "client_id": "a", "user_id": "u2" })];
        assert_eq!(people_in(&members, "a"), 2);
    }

    #[test]
    fn sync_report_reads_like_the_panel() {
        assert_eq!(SyncReport::default().text(), "Todo estaba al día.");
        let r = SyncReport { projects: 2, milestones: 1, docs: 1, to_portal: 1, ..Default::default() };
        assert_eq!(r.text(), "Hecho: 2 proyectos al día · 1 hito nuevo · 1 documento al día · datos a 1 portal.");
    }

    #[test]
    fn accesos_filtra_busca_y_ordena() {
        let users: Vec<PortalUser> = [
            json!({"id": "u1", "email": "zoe@cliente.com", "name": "Zoe"}),
            json!({"id": "u2", "email": "alan@estudio.com", "name": "Alan", "studio": true}),
            json!({"id": "u3", "email": "ana@otra.com", "name": ""}),
        ]
        .iter()
        .map(PortalUser::from_row)
        .collect();
        let members = vec![json!({"user_id": "u1", "client_id": "c1", "role": "owner", "perms": {"approve": false}, "hidden": ["chat"]})];
        let ids = |f: &str, q: &str| access_shown(&users, &members, f, q).iter().map(|u| u.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("todos", ""), ["u2", "u3", "u1"]);
        assert_eq!(ids("estudio", ""), ["u2"]);
        assert_eq!(ids("sin", ""), ["u3"]);
        assert_eq!(ids("c1", ""), ["u1"]);
        assert_eq!(ids("todos", "OTRA"), ["u3"]);
        assert_eq!(users[2].label(), "ana@otra.com");
        assert_eq!(users[2].seen_text(0), "aún no ha entrado");
        assert!(member_exceptions(&members[0]) >= 1);
    }

    #[test]
    fn identidad_guarda_sin_vacios_y_conserva_lo_demas() {
        let row = json!({"id": "c1", "name": "Café Sol", "accent": "#ff5a36", "welcome": "", "logo_url": null,
            "brand": {"font": "poppins", "cover": "", "extra_key": 3}});
        let mut id = Identity::from_row(&row);
        assert_eq!(id.font, "poppins");
        assert_eq!(id.radius, "suave");
        assert_eq!(id.font_family(), "Poppins");
        assert!((id.card_radius() - 24.0).abs() < f32::EPSILON);
        id.app_name = "  Sol  ".into();
        let p = id.patch();
        assert_eq!(p["welcome"], Value::Null);
        assert_eq!(p["logo_url"], Value::Null);
        assert_eq!(p["brand"]["app_name"], "Sol");
        assert_eq!(p["brand"]["extra_key"], 3);
        assert_eq!(p["brand"]["hero"], "degradado");
        assert!(p["brand"].get("cover").is_none());
        assert!(p["brand"].get("accent2").is_none());
    }
    #[test]
    fn permisos_atajos_y_lo_que_queda() {
        let base = preset_draft("base");
        assert!(base.is_empty());
        let ver = preset_draft("ver");
        assert_eq!(ver.len(), all_perm_keys().len());
        assert!(!same_draft(&ver, &base));
        // Encender lo que ya viene encendido no cambia nada.
        let mut d = PermDraft::new();
        d.insert("send".into(), true);
        assert!(same_draft(&d, &base));
        let portal = json!({"hidden": ["leads"], "perms": {"posts.create": true}});
        let draft = perms_draft(&portal);
        assert_eq!(draft.get("leads.view"), Some(&false));
        assert_eq!(draft.get("posts.create"), Some(&true));
        // Un miembro: su rol dentro de lo que deja el portal.
        let empty = PermDraft::new();
        assert!(draft_allows(&empty, Some("member"), &portal, "posts.create"));
        assert!(!draft_allows(&empty, Some("member"), &portal, "leads.view"));
        assert!(!draft_allows(&empty, Some("viewer"), &portal, "send"));
        assert_eq!(member_perm_note(&empty, "viewer", &portal, "send", "x"), "Solo lectura: no lo incluye");
        assert_eq!(member_perm_note(&empty, "member", &portal, "leads.view", "x"), "Su portal no lo permite");
        let mut own = PermDraft::new();
        own.insert("send".into(), true);
        assert!(draft_allows(&own, Some("viewer"), &portal, "send"));
        assert_eq!(member_perm_note(&own, "viewer", &portal, "send", "x"), "Excepción para esta persona");
        assert_eq!(draft_json(&own), json!({"send": true}));
    }

    #[test]
    fn nuevo_portal_correo_fila_y_mensaje() {
        assert!(valid_email(" laura@cafe.com "));
        assert!(!valid_email("laura@cafe"));
        assert!(!valid_email("laura cafe@x.com"));
        assert!(!valid_email("@x.com"));
        assert!(!valid_email("a@.com"));
        let row = new_portal_row(" Café Aroma ", "", "#3b82f6", "", "Restaurante", "ver");
        assert_eq!(row["name"], "Café Aroma");
        assert!(row["crm_customer_id"].is_null() && row["welcome"].is_null());
        assert_eq!(row["perms"]["send"], false);
        assert_eq!(new_portal_row("x", "c1", "#000", "Hola", "", "base")["perms"], json!({}));
        let t = credentials_text("Laura Méndez", "l@x.com", "abc12345", Some("Café"));
        assert!(t.starts_with("Hola Laura: ya tienes tu acceso al proyecto Café con Schwarck."));
        assert!(t.contains("Contraseña: abc12345"));
        assert!(t.contains("https://schwarckdev.com/portal/") && !t.contains("cliente-nuevo"), "se manda a descargar la app: {t}");
        assert!(credentials_text("", "l@x.com", "p", None).starts_with("Hola: ya tienes tu acceso con Schwarck."));
        assert!(welcome_text("Cercano", "Ana").contains("Ana!"));
    }

    #[test]
    fn claude_instrucciones_y_estado() {
        let t = claude_instructions("Café Aroma");
        assert!(t.starts_with("Cuando terminemos de idear el calendario de Café Aroma, entrégamelo"));
        assert!(t.contains("\"titulo\": \"Reel: …\""));
        assert!(t.ends_with("Usa solo los campos que apliquen a cada formato."));
        assert_eq!(negocio_mcp_url("abc"), "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp/abc");
        let st = json!({"created_at": "2026-12-01T00:00:00Z", "last_used_at": null});
        assert!(mcp_status_text(&st, 0).ends_with(" · aún sin usar"));
    }


    #[test]
    fn chat_files_go_where_the_app_expects_them() {
        assert_eq!(chat_file_path("c1", "Mi foto ñ.JPG", "18f3a"), "c1/chat/estudio/18f3a-Mi-foto-n.JPG");
        assert_eq!(resource_path("c1", "Propuesta 2027.pdf", "ab"), "c1/recursos/ab-Propuesta-2027.pdf");
        assert_eq!((file_mime("x.PDF"), file_mime("y.docx"), file_mime("z.raro")), ("application/pdf", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "application/octet-stream"));
        assert_eq!((resource_kind("application/pdf"), resource_kind("image/png"), resource_kind("video/mp4"), resource_kind("application/zip")), ("doc", "image", "video", "file"));
        assert_eq!((file_mime("a.ppt"), file_mime("b.MP3"), file_mime("c.heic")), ("application/vnd.ms-powerpoint", "audio/mpeg", "image/heic"));
        let m = ChatMsg::from_row(&serde_json::json!({"id": "m", "body": "", "attachments": [{"path": "c1/chat/u/a.jpg", "name": "a.jpg"}, {"path": ""}]}));
        assert_eq!((m.photos, m.files.len(), m.text().as_str()), (2, 1, "2 fotos adjuntas"));
        let pc = PortalClient::from_row(&serde_json::json!({"id": "p", "crm_brand_id": "mbrd_1"}));
        assert_eq!(pc.crm_brand_id, "mbrd_1");
    }

    #[test]
    fn portal_types_match_the_migration_and_say_what_to_do() {
        let sql = include_str!("../../../../supabase/migrations/20261204180000_portal_security_hardening.sql");
        let start = sql.find("allowed_mime_types = array[").expect("lista de tipos en la migración");
        let list = &sql[start..];
        let list = &list[..list.find(']').expect("fin de la lista")];
        let mut in_sql: Vec<&str> = list.split('\'').skip(1).step_by(2).collect();
        let mut ours = PORTAL_MIME_TYPES.to_vec();
        in_sql.sort_unstable();
        ours.sort_unstable();
        assert_eq!(ours, in_sql, "PORTAL_MIME_TYPES tiene que ser la lista de la migración");
        let ts = include_str!("../../../../mobile/src/lib/portal-media.ts");
        let start = ts.find("PORTAL_MIME_TYPES: ReadonlySet<string> = new Set([").expect("lista de tipos del teléfono");
        let list = &ts[start..];
        let list = &list[..list.find("]);").expect("fin de la lista del teléfono")];
        let mut phone: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        phone.sort_unstable();
        assert_eq!(phone, in_sql, "la lista del teléfono (portal-media.ts) tiene que ser la de la migración");

        for name in ["a.pdf", "b.png", "c.JPG", "d.webp", "e.gif", "f.heic", "g.docx", "h.xls", "i.ppt", "j.zip", "k.mov", "l.webm", "m.mp3", "n.wav", "o.txt", "p.csv"] {
            assert!(portal_accepts(file_mime(name)), "{name} tendría que poder subirse");
        }
        assert_eq!(portal_type_problem("application/pdf"), None);
        assert!(portal_type_problem(file_mime("logo.svg")).unwrap().contains("PNG"));
        assert!(portal_type_problem(file_mime("diseno.ai")).unwrap().contains("ZIP"));
        assert!(portal_type_problem("text/html").is_some());
    }


    #[test]
    fn each_brand_gets_one_portal_and_never_two() {
        use crate::models::Brand;
        let brand = |id: &str, name: &str| Brand { id: id.into(), name: name.into(), ..crate::marketing::new_brand(0) };
        let (a, b, c, d) = (brand("b1", "Física"), brand("b2", "Patryk"), brand("b3", "Marca nueva"), brand("b4", "  "));
        let mut long = brand("b5", &"x".repeat(200));
        long.industry = "y".repeat(160);
        long.colors.secondary = "no-es-color".into();
        let existing = vec![PortalClient { crm_brand_id: "b2".into(), archived: true, ..PortalClient::from_row(&json!({})) }];
        let rows = rows_for_brands(&[&a, &b, &c, &d, &long], &existing);
        assert_eq!(rows.iter().map(|r| r["crm_brand_id"].as_str().unwrap()).collect::<Vec<_>>(), ["b1", "b5"]);
        assert_eq!((rows[0]["name"].as_str(), rows[0]["accent"].as_str()), (Some("Física"), Some("#00b8d4")));
        // Dentro de lo que admite la base.
        assert_eq!(rows[1]["name"].as_str().unwrap().len(), 120);
        assert_eq!(rows[1]["industry"].as_str().unwrap().len(), 80);
        assert!(crate::negocio::is_hex(rows[1]["accent"].as_str().unwrap()));
    }
}
