//! Negocio › Mi negocio 1:1 con `src/ui/negocio/screens/MiNegocio.jsx`: lo que le falta al perfil
//! (`CHECKS`), los colores de la ficha (`brandHues`, `inkOn`), el próximo número de cada tipo
//! (`nextNumber`), la paleta de la marca y su paso a Marketing (`toMarketing`), y el logo que viaja
//! dentro de los ajustes como `data:` URL (`readLogo`).

use crate::editor::{Settings, accent_color};
use crate::models::Brand;
use serde_json::{Map, Value, json};

/* ── Leer los ajustes ─────────────────────────────────────────────────── */

/// `s[k]` como texto (los números se escriben tal cual; lo demás, vacío).
pub fn text(s: &Settings, k: &str) -> String {
    match s.get(k) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// `Number(s[k]) || 0` (también si viene escrito).
pub fn num(s: &Settings, k: &str) -> f64 {
    match s.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(t)) => t.trim().replace(',', ".").parse().unwrap_or(0.0),
        Some(Value::Bool(true)) => 1.0,
        _ => 0.0,
    }
}

/// `brandOf(s)`: `s.brand || {}`.
pub fn brand_of(s: &Settings) -> Map<String, Value> {
    match s.get("brand") {
        Some(Value::Object(b)) => b.clone(),
        _ => Map::new(),
    }
}

/// `setBrand(patch)`: fusiona en `settings.brand`.
pub fn set_brand(s: &mut Settings, patch: Map<String, Value>) {
    let mut b = brand_of(s);
    for (k, v) in patch {
        b.insert(k, v);
    }
    s.insert("brand".into(), Value::Object(b));
}

/// Un color de la paleta de la marca (`brand.colors[]`).
#[derive(Debug, Clone, PartialEq)]
pub struct BrandColor {
    pub id: String,
    pub name: String,
    pub hex: String,
}

/// `brandOf(s).colors || []`.
pub fn brand_colors(s: &Settings) -> Vec<BrandColor> {
    brand_of(s)
        .get("colors")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|c| BrandColor {
                    id: c.get("id").and_then(Value::as_str).unwrap_or_default().to_string(),
                    name: c.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                    hex: c.get("hex").and_then(Value::as_str).unwrap_or_default().to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Guarda la paleta entera en `brand.colors`.
pub fn set_brand_colors(s: &mut Settings, colors: &[BrandColor]) {
    let list: Vec<Value> = colors.iter().map(|c| json!({ "id": c.id, "name": c.name, "hex": c.hex })).collect();
    let mut patch = Map::new();
    patch.insert("colors".into(), Value::Array(list));
    set_brand(s, patch);
}

/// `brand[k]` como texto.
pub fn brand_text(s: &Settings, k: &str) -> String {
    brand_of(s).get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

/* ── Colores ──────────────────────────────────────────────────────────── */

/// `isHex`: `#rrggbb`.
pub fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `#rrggbb` como número (o `None`).
pub fn hex_u32(v: &str) -> Option<u32> {
    is_hex(v).then(|| u32::from_str_radix(&v[1..], 16).ok()).flatten()
}

/// Lo que se escribe en un campo de color: con o sin `#`, de 3 o 6 cifras, a `#rrggbb` en minúsculas.
pub fn normalize_hex(v: &str) -> Option<String> {
    let t = v.trim().trim_start_matches('#');
    let full = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => t.to_string(),
        _ => return None,
    };
    full.chars().all(|c| c.is_ascii_hexdigit()).then(|| format!("#{}", full.to_ascii_lowercase()))
}

/// `inkOn(hex)`: el texto que más contraste da encima (WCAG): la tinta de la hoja o blanco.
pub fn ink_on(hex: &str) -> &'static str {
    let Some(n) = hex_u32(hex) else { return "#fff" };
    let lin = |c: u32| {
        let c = c as f64 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin((n >> 16) & 0xff), lin((n >> 8) & 0xff), lin(n & 0xff));
    let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if (l + 0.05) / 0.0594 >= 1.05 / (l + 0.05) { "#16181b" } else { "#fff" }
}

/// La luminancia relativa de un color (`WCAG 2`), de 0 (negro) a 1 (blanco).
fn luminance(hex: &str) -> Option<f64> {
    let n = hex_u32(hex)?;
    let lin = |c: u32| {
        let c = c as f64 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Some(0.2126 * lin((n >> 16) & 0xff) + 0.7152 * lin((n >> 8) & 0xff) + 0.0722 * lin(n & 0xff))
}

/// El contraste entre dos colores, de 1 (iguales) a 21 (negro sobre blanco).
pub fn contrast(a: &str, b: &str) -> f64 {
    match (luminance(a), luminance(b)) {
        (Some(x), Some(y)) => (x.max(y) + 0.05) / (x.min(y) + 0.05),
        _ => 1.0,
    }
}

/// Para qué sirve un color: un texto normal se lee con un contraste de 4,5 o más.
pub fn color_use(hex: &str) -> &'static str {
    match (contrast(hex, "#ffffff") >= 4.5, contrast(hex, "#16181b") >= 4.5) {
        (true, false) => "Texto sobre claro",
        (false, true) => "Texto sobre oscuro",
        (true, true) => "Texto sobre claro y oscuro",
        _ => "Mejor de fondo",
    }
}

/// La identidad del negocio en texto, para pegarla en Claude o pasarla a quien diseña.
pub fn identity_brief(s: &Settings) -> String {
    let name = text(s, "name");
    let mut out = format!("Negocio: {}", if name.is_empty() { "Sin nombre" } else { &name });
    let font = |k: &str| {
        let key = brand_text(s, k);
        crate::portal::FONTS.iter().find(|f| f.0 == key).map(|f| f.1.to_string()).unwrap_or_default()
    };
    let colors = brand_colors(s).iter().filter(|c| is_hex(&c.hex)).map(|c| if c.name.is_empty() { c.hex.clone() } else { format!("{} {}", c.name, c.hex) }).collect::<Vec<_>>().join(", ");
    for (label, v) in [
        ("Frase", text(s, "tagline")),
        ("A qué se dedica", text(s, "industry")),
        ("Web", text(s, "website")),
        ("Colores", colors),
        ("Letra de los títulos", font("headingFont")),
        ("Letra de los textos", font("bodyFont")),
        ("Cómo habla", brand_text(s, "voice")),
        ("Pautas", brand_text(s, "guidelines")),
    ] {
        if !v.trim().is_empty() {
            out.push_str(&format!("\n{label}: {}", v.trim()));
        }
    }
    out
}

/// Lo que hacen los ajustes de Facturación con un trabajo de `hours` horas hecho hoy.
#[derive(Debug, Clone, PartialEq)]
pub struct BillingExample {
    pub due: String,
    pub valid_until: String,
    pub subtotal: f64,
    /// El impuesto, si se añade solo (0 si no).
    pub tax: f64,
    pub total: f64,
}

pub fn billing_example(s: &Settings, hours: f64, today: &str) -> BillingExample {
    let days = |k: &str| crate::models::add_days_iso(today, num(s, k).round() as i64);
    let subtotal = num(s, "hourlyRate") * hours;
    let rate = if s.contains_key("taxRate") { num(s, "taxRate") } else { 16.0 };
    let auto = s.get("autoTax").and_then(Value::as_bool).unwrap_or(false);
    let tax = if auto { (subtotal * rate).round() / 100.0 } else { 0.0 };
    BillingExample { due: days("dueDays"), valid_until: days("quoteDays"), subtotal, tax, total: subtotal + tax }
}

/// `COLOR_ROLES`: el nombre que se propone para cada color según su sitio.
pub const COLOR_ROLES: [&str; 6] = ["Principal", "Secundario", "Acento", "Fondo", "Texto", "Apoyo"];

/// `brandHues(s)`: los tres colores de la portada (los de la marca o, si no hay, el de los documentos).
pub fn brand_hues(s: &Settings) -> [String; 3] {
    let colors: Vec<String> = brand_colors(s).into_iter().map(|c| c.hex).filter(|h| is_hex(h)).collect();
    let style_accent = s.get("style").and_then(|v| v.get("accent")).and_then(Value::as_str).unwrap_or("ink");
    let doc = format!("#{:06x}", accent_color(style_accent));
    let main = colors.first().cloned().unwrap_or_else(|| if doc == "#16181b" { "#00b8d4".into() } else { doc });
    [main, colors.get(1).cloned().unwrap_or_else(|| "#387aff".into()), colors.get(2).cloned().unwrap_or_else(|| "#f5b800".into())]
}

/// `add()` de `Colores`: el primer color de `COLORS` que aún no está, con el nombre de su sitio.
pub fn next_brand_color(colors: &[BrandColor], id: String) -> BrandColor {
    let used: Vec<String> = colors.iter().map(|c| c.hex.to_lowercase()).collect();
    let hex = crate::portal::COLORS.iter().find(|p| !used.contains(&p.to_lowercase())).copied().unwrap_or("#00b8d4");
    BrandColor { id, name: COLOR_ROLES.get(colors.len()).copied().unwrap_or("Color").to_string(), hex: hex.to_string() }
}

/// Hasta ocho colores en la paleta.
pub const MAX_COLORS: usize = 8;

/* ── Lo que le falta al perfil ───────────────────────────────────────── */

/// Una comprobación de `CHECKS`: clave del campo, cómo se nombra, el botón y su pestaña
/// (vacía: lleva a Formas de cobro).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    pub key: &'static str,
    pub label: &'static str,
    pub cta: &'static str,
    pub tab: &'static str,
}

pub const CHECKS: [Check; 10] = [
    Check { key: "logo", label: "logo", cta: "Sube tu logo", tab: "perfil" },
    Check { key: "name", label: "nombre", cta: "Escribe tu nombre", tab: "perfil" },
    Check { key: "tagline", label: "frase", cta: "Añade tu frase", tab: "perfil" },
    Check { key: "taxId", label: "RIF o NIF", cta: "Añade tu RIF o NIF", tab: "perfil" },
    Check { key: "email", label: "correo", cta: "Añade tu correo", tab: "perfil" },
    Check { key: "phone", label: "teléfono", cta: "Añade tu teléfono", tab: "perfil" },
    Check { key: "address", label: "dirección", cta: "Añade tu dirección", tab: "perfil" },
    Check { key: "colors", label: "colores", cta: "Elige tus colores", tab: "marca" },
    Check { key: "fonts", label: "tipografía", cta: "Elige tu letra", tab: "marca" },
    Check { key: "pay", label: "forma de cobro", cta: "Añade cómo te pagan", tab: "" },
];

/// `c.ok(s)`.
pub fn check_done(c: &Check, s: &Settings, pay_templates: usize) -> bool {
    match c.key {
        "logo" => !text(s, "logo").is_empty(),
        "colors" => !brand_colors(s).is_empty(),
        "fonts" => !brand_text(s, "headingFont").is_empty(),
        "pay" => pay_templates > 0,
        k => !text(s, k).trim().is_empty(),
    }
}

/// Cuánto le falta al perfil: el porcentaje y lo que falta, en orden.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub pct: u32,
    pub missing: Vec<Check>,
}

pub fn profile(s: &Settings, pay_templates: usize) -> Profile {
    let missing: Vec<Check> = CHECKS.iter().filter(|c| !check_done(c, s, pay_templates)).copied().collect();
    let pct = (((CHECKS.len() - missing.len()) as f64 / CHECKS.len() as f64) * 100.0).round() as u32;
    Profile { pct, missing }
}

impl Profile {
    /// «Tu perfil está completo» o «Completa tu perfil».
    pub fn title(&self) -> &'static str {
        if self.pct == 100 { "Tu perfil está completo" } else { "Completa tu perfil" }
    }

    /// «Falta: logo, nombre, frase y 2 más.» o «Tus documentos salen con todo lo tuyo.»
    pub fn missing_text(&self) -> String {
        if self.missing.is_empty() {
            return "Tus documentos salen con todo lo tuyo.".into();
        }
        let first: Vec<&str> = self.missing.iter().take(3).map(|c| c.label).collect();
        let more = if self.missing.len() > 3 { format!(" y {} más", self.missing.len() - 3) } else { String::new() };
        format!("Falta: {}{more}.", first.join(", "))
    }
}

/* ── La ficha ─────────────────────────────────────────────────────────── */

/// `[s.industry || 'Tu negocio', s.founded && 'desde …'].join(' · ')`.
pub fn eyebrow(s: &Settings) -> String {
    let industry = text(s, "industry");
    let mut parts = vec![if industry.is_empty() { "Tu negocio".to_string() } else { industry }];
    let founded = text(s, "founded");
    if !founded.is_empty() {
        parts.push(format!("desde {founded}"));
    }
    parts.join(" · ")
}

/// La web sin `https://` ni la barra del final.
pub fn site_text(website: &str) -> String {
    let w = website.strip_prefix("https://").or_else(|| website.strip_prefix("http://")).unwrap_or(website);
    w.strip_suffix('/').unwrap_or(w).to_string()
}

/// La inicial del logo cuando no hay logo.
pub fn initial(name: &str) -> String {
    name.trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into())
}

/// `PREFIX` de cada tipo.
pub fn prefix(doc_type: &str) -> &'static str {
    match doc_type {
        "invoice" => "FAC",
        "quote" => "COT",
        "proposal" => "PRO",
        _ => "REC",
    }
}

/// `nextNumber(type)`: el número que llevará el próximo documento de ese tipo este año.
pub fn next_number<'a>(doc_type: &str, year: &str, numbers: impl IntoIterator<Item = &'a str>) -> String {
    let series = format!("{}-{year}-", prefix(doc_type));
    let top = numbers.into_iter().filter_map(|n| n.strip_prefix(&series)).map(|rest| rest.parse::<u64>().unwrap_or(0)).max().unwrap_or(0);
    format!("{series}{:04}", top + 1)
}

/// `lines(s.address, s.email, s.phone, s.website)` de la vista previa.
pub fn preview_lines(s: &Settings) -> Vec<String> {
    ["address", "email", "phone", "website"].iter().map(|k| text(s, k)).filter(|v| !v.is_empty()).flat_map(|v| v.split('\n').map(str::to_string).collect::<Vec<_>>()).collect()
}

/// `SOCIALS`: clave, nombre y lo que se propone.
pub const SOCIALS: [(&str, &str, &str); 6] = [
    ("instagram", "Instagram", "@tuestudio"),
    ("linkedin", "LinkedIn", "linkedin.com/in/…"),
    ("whatsapp", "WhatsApp", "+58 412…"),
    ("github", "GitHub", "github.com/…"),
    ("facebook", "Facebook", "facebook.com/…"),
    ("telegram", "Telegram", "@usuario"),
];

/// `LOGO_SLOTS`: clave, nombre y la nota.
pub const LOGO_SLOTS: [(&str, &str, &str); 4] = [
    ("main", "Principal", "Sale en tus documentos."),
    ("light", "Para fondos oscuros", "La versión clara."),
    ("icon", "Icono", "El símbolo solo."),
    ("mono", "Un solo color", "Para sellos y grabados."),
];

/// `sizeText(n)`: «1,2 MB» o «340 KB».
pub fn size_text(n: f64) -> String {
    if n > 1_000_000.0 {
        format!("{:.1} MB", n / 1_000_000.0).replace('.', ",")
    } else {
        format!("{} KB", ((n / 1000.0).round() as i64).max(1))
    }
}

/// `dateShort` (`day: numeric, month: short`): «3 dic».
pub fn date_short(iso: &str) -> String {
    const M: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];
    let d = iso.get(..10).unwrap_or(iso);
    let mut it = d.split('-');
    let (_, m, day) = (it.next(), it.next().and_then(|x| x.parse::<usize>().ok()), it.next().and_then(|x| x.parse::<u32>().ok()));
    match (m, day) {
        (Some(m), Some(day)) if (1..=12).contains(&m) => format!("{day} {}", M[m - 1]),
        _ => String::new(),
    }
}

/// Un archivo de «Documentos de marca» (`brand.files[]`) o de un logo extra (`brand.logos[slot]`).
#[derive(Debug, Clone, PartialEq)]
pub struct BrandFile {
    pub id: String,
    pub file_id: String,
    pub name: String,
    pub mime: String,
    pub size: f64,
    pub added_at: String,
    /// Dónde vive en Supabase Storage (los del panel viejo no lo traen: viven en la web).
    pub storage: Option<crate::storage::FileRef>,
}

impl BrandFile {
    fn of(v: &Value) -> Self {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let size = v.get("size").and_then(Value::as_f64).unwrap_or(0.0);
        let storage = (!s("bucket").is_empty() && !s("path").is_empty()).then(|| crate::storage::FileRef {
            id: s("fileId"),
            bucket: s("bucket"),
            path: s("path"),
            mime: s("type"),
            name: s("name"),
            size: size as u64,
        });
        BrandFile { id: s("id"), file_id: s("fileId"), name: s("name"), mime: s("type"), size, added_at: s("addedAt"), storage }
    }

    /// La entrada de `brand.files[]` o `brand.logos[slot]` de un archivo de Supabase Storage.
    pub fn entry(file: &crate::storage::FileRef, added_at: &str) -> Value {
        serde_json::json!({
            "id": crate::models::gen_crm_id("bf"),
            "fileId": file.id,
            "bucket": file.bucket,
            "path": file.path,
            "name": file.name,
            "type": file.mime,
            "size": file.size,
            "addedAt": added_at,
        })
    }

    pub fn is_pdf(&self) -> bool {
        self.mime == "application/pdf"
    }

    /// «PDF · 1,2 MB · 3 dic».
    pub fn meta(&self) -> String {
        let mut out = format!("{} · {}", if self.is_pdf() { "PDF" } else { "Imagen" }, size_text(self.size));
        let d = date_short(&self.added_at);
        if !d.is_empty() {
            out.push_str(&format!(" · {d}"));
        }
        out
    }
}

/// `brandOf(s).files || []`.
pub fn brand_files(s: &Settings) -> Vec<BrandFile> {
    brand_of(s).get("files").and_then(Value::as_array).map(|l| l.iter().map(BrandFile::of).collect()).unwrap_or_default()
}

/// Añade un archivo a «Documentos de marca» (`brand.files`, el más nuevo primero).
pub fn add_brand_file(s: &mut Settings, entry: Value) {
    let mut list: Vec<Value> = brand_of(s).get("files").and_then(Value::as_array).cloned().unwrap_or_default();
    list.insert(0, entry);
    let mut patch = Map::new();
    patch.insert("files".into(), Value::Array(list));
    set_brand(s, patch);
}

/// Pone un logo extra (`brand.logos[slot]`).
pub fn set_brand_logo(s: &mut Settings, slot: &str, entry: Value) {
    let mut logos = brand_of(s).get("logos").and_then(Value::as_object).cloned().unwrap_or_default();
    logos.insert(slot.into(), entry);
    let mut patch = Map::new();
    patch.insert("logos".into(), Value::Object(logos));
    set_brand(s, patch);
}

/// Quita un archivo de `brand.files` (el archivo en sí lo borra la web).
pub fn remove_brand_file(s: &mut Settings, id: &str) {
    let list: Vec<Value> = brand_of(s).get("files").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter(|f| f.get("id").and_then(Value::as_str) != Some(id)).collect();
    let mut patch = Map::new();
    patch.insert("files".into(), Value::Array(list));
    set_brand(s, patch);
}

/// `brandOf(s).logos[slot]`.
pub fn brand_logo(s: &Settings, slot: &str) -> Option<BrandFile> {
    brand_of(s).get("logos").and_then(|l| l.get(slot)).filter(|v| v.is_object()).map(BrandFile::of)
}

/// Quita un logo extra (`clear(slot)`); el principal es `settings.logo`.
pub fn clear_logo(s: &mut Settings, slot: &str) {
    if slot == "main" {
        s.insert("logo".into(), Value::String(String::new()));
        return;
    }
    let mut logos = brand_of(s).get("logos").and_then(Value::as_object).cloned().unwrap_or_default();
    logos.remove(slot);
    let mut patch = Map::new();
    patch.insert("logos".into(), Value::Object(logos));
    set_brand(s, patch);
}

/* ── Llevar a Marketing ───────────────────────────────────────────────── */

/// `toMarketing()`: tu identidad como una marca más en Marketing (la que ya estaba se pone al día).
pub fn to_marketing(s: &Settings, existing: Option<&Brand>, id: String, order: usize) -> Brand {
    let hexes: Vec<String> = brand_colors(s).into_iter().map(|c| c.hex).filter(|h| is_hex(h)).collect();
    let family = |k: String| crate::portal::FONTS.iter().find(|f| f.0 == k).map(|f| f.1.to_string());
    let mut fonts: Vec<String> = Vec::new();
    for k in [brand_text(s, "headingFont"), brand_text(s, "bodyFont")] {
        if let Some(f) = family(k)
            && !fonts.contains(&f)
        {
            fonts.push(f);
        }
    }
    let mut b = existing.cloned().unwrap_or_else(|| Brand { id, order: order as f64, cadence: 3.0, ..Brand::default() });
    let name = text(s, "name");
    b.name = if name.is_empty() { "Mi negocio".into() } else { name };
    let industry = text(s, "industry");
    if !industry.is_empty() {
        b.industry = industry;
    }
    let voice = brand_text(s, "voice");
    if !voice.is_empty() {
        b.tone = voice;
    }
    b.fonts = fonts.join(", ");
    b.colors.primary = hexes.first().cloned().unwrap_or_else(|| "#1d2126".into());
    b.colors.secondary = hexes.get(1).cloned().unwrap_or_else(|| "#00b8d4".into());
    b.colors.accent = hexes.get(2).cloned().unwrap_or_else(|| "#1f9d46".into());
    let guidelines = brand_text(s, "guidelines");
    if !guidelines.is_empty() {
        b.guidelines = guidelines;
    }
    let site = text(s, "website");
    if !site.is_empty() {
        b.link = if site.starts_with("http://") || site.starts_with("https://") { site } else { format!("https://{site}") };
    }
    b.extra.insert("own".into(), Value::Bool(true));
    b
}

/* ── El logo dentro de los ajustes (`readLogo`) ─────────────────────── */

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 estándar con relleno.
pub fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Base64 estándar o «url-safe», con o sin relleno.
pub fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= val(*c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// `data:<mime>;base64,<…>` → (mime, bytes). Acepta también `data:image/svg+xml,<texto>`.
pub fn parse_data_url(url: &str) -> Option<(String, Vec<u8>)> {
    let rest = url.strip_prefix("data:")?;
    let (head, body) = rest.split_once(',')?;
    let mime = head.split(';').next().unwrap_or_default().to_string();
    if head.ends_with(";base64") {
        Some((mime, b64_decode(body)?))
    } else {
        Some((mime, percent_decode(body)))
    }
}

fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// `data:<mime>;base64,<…>`.
pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", b64_encode(bytes))
}

/// El tipo de un archivo por su extensión (lo que acepta el logo).
pub fn image_mime(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// Lo que cabe del logo dentro de los ajustes: un SVG de menos de 120 KB va tal cual.
pub const SVG_INLINE_MAX: usize = 120_000;
/// El lado mayor al que se reduce una foto de logo.
pub const LOGO_SIDE: u32 = 360;
/// A partir de aquí el PNG reducido se guarda como WebP.
pub const PNG_INLINE_MAX: usize = 250_000;

/* ── Biblioteca (`Ajustes.jsx` › Biblioteca) ─────────────────────────── */

/// `CATEGORIES`: los tipos de sección, en el orden de sus botones.
pub const LIB_CATEGORIES: [&str; 6] = ["Términos", "Pagos", "Entrega", "Garantía", "Legal", "Otros"];

/// `ROW_KEYS`: los campos de un elemento que van en una línea (los demás, en un párrafo).
pub const ROW_KEYS: [&str; 8] = ["when", "name", "role", "title", "value", "label", "note", "caption"];

/// `FIELD_LABEL[k] || k`.
pub fn field_label(k: &str) -> &str {
    match k {
        "title" => "Título",
        "text" => "Texto",
        "when" => "Cuándo",
        "name" => "Nombre",
        "role" => "Cargo",
        "quote" => "Cita",
        "image" => "Imagen (enlace https://)",
        "value" => "Cifra",
        "label" => "Qué mide",
        "note" => "Nota",
        "caption" => "Pie de foto",
        _ => k,
    }
}

/// Los campos de un elemento de cada bloque con lista, en el orden de `BLOCKS[kind].make()`.
pub fn item_keys(kind: &str) -> &'static [&'static str] {
    match kind {
        "goals" | "scope" => &["title", "text"],
        "timeline" => &["when", "title", "text"],
        "team" => &["name", "role", "text"],
        "testimonials" => &["quote", "name", "role"],
        "work" => &["title", "text", "image"],
        "numbers" => &["value", "label", "note"],
        "gallery" => &["image", "caption"],
        _ => &["title", "text"],
    }
}

/// `emptyLike(template)`: un elemento nuevo con sus campos vacíos.
pub fn empty_item(kind: &str, id: String) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), Value::String(id));
    for k in item_keys(kind) {
        m.insert((*k).into(), Value::String(String::new()));
    }
    Value::Object(m)
}

/// Una entrada de la biblioteca: una sección (título, tipo y texto) o un bloque de propuesta guardado.
#[derive(Debug, Clone, PartialEq)]
pub struct LibItem {
    pub section: bool,
    pub id: String,
    /// Su sitio en su lista (`sections` o `savedBlocks`).
    pub i: usize,
    /// El título de la sección o el nombre del bloque en la biblioteca.
    pub title: String,
    pub category: String,
    pub body: String,
    /// El bloque guardado (sin id); `Null` en una sección.
    pub block: Value,
}

impl LibItem {
    /// `excerpt(x)`: el texto de la tarjeta.
    pub fn excerpt(&self) -> String {
        if self.section {
            return self.body.clone();
        }
        let b = &self.block;
        let body = b.get("body").and_then(Value::as_str).unwrap_or_default();
        if !body.is_empty() {
            return body.to_string();
        }
        if let Some(items) = b.get("items").and_then(Value::as_array) {
            let s = |it: &Value, k: &str| it.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            return items
                .iter()
                .map(|it| {
                    let first = |keys: &[&str]| keys.iter().map(|k| s(it, k)).find(|x| !x.is_empty()).unwrap_or_default();
                    let name = first(&["title", "name", "label", "caption"]);
                    let text = first(&["text", "quote", "note"]);
                    [first(&["when", "value"]), name, text].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
                })
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join("  ·  ");
        }
        let caption = b.get("caption").and_then(Value::as_str).unwrap_or_default();
        if caption.is_empty() { b.get("image").and_then(Value::as_str).unwrap_or_default().to_string() } else { caption.to_string() }
    }

    /// El tipo de bloque guardado (`block.kind`).
    pub fn block_kind(&self) -> String {
        self.block.get("kind").and_then(Value::as_str).unwrap_or_default().to_string()
    }

    /// `Sección · Términos` o `Bloque · Calendario`.
    pub fn kind_text(&self) -> String {
        if self.section {
            format!("Sección · {}", if self.category.is_empty() { "Sección" } else { &self.category })
        } else {
            let k = self.block_kind();
            let label = crate::editor::BLOCK_KINDS.iter().find(|b| b.0 == k).map_or("Bloque", |b| b.1);
            format!("Bloque · {label}")
        }
    }

    /// El pie de la tarjeta: en cuántos documentos está la sección, o cuántos elementos tiene el bloque.
    pub fn foot(&self, uses: &std::collections::HashMap<String, usize>) -> String {
        if self.section {
            return match uses.get(&self.title).copied().unwrap_or(0) {
                0 => "Aún sin usar".into(),
                1 => "En 1 documento".into(),
                n => format!("En {n} documentos"),
            };
        }
        match self.block.get("items").and_then(Value::as_array).map(Vec::len) {
            Some(1) => "1 elemento".into(),
            Some(n) => format!("{n} elementos"),
            None => "Para propuestas".into(),
        }
    }
}

fn lib_list(s: &Settings, key: &str) -> Vec<Value> {
    s.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Las secciones y después los bloques guardados.
pub fn library(s: &Settings) -> Vec<LibItem> {
    let st = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut out: Vec<LibItem> = lib_list(s, "sections")
        .iter()
        .enumerate()
        .map(|(i, x)| LibItem { section: true, id: st(x, "id"), i, title: st(x, "title"), category: st(x, "category"), body: st(x, "body"), block: Value::Null })
        .collect();
    out.extend(lib_list(s, "savedBlocks").iter().enumerate().map(|(i, x)| LibItem {
        section: false,
        id: st(x, "id"),
        i,
        title: st(x, "label"),
        category: String::new(),
        body: String::new(),
        block: x.get("block").cloned().unwrap_or_else(|| json!({})),
    }));
    out
}

/// Lo que se ve con «Todo», «Secciones» o «Bloques», el tipo de sección y la búsqueda.
pub fn lib_filter(items: &[LibItem], show: &str, cat: &str, query: &str) -> Vec<LibItem> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .filter(|x| {
            if show == "sections" && !x.section {
                return false;
            }
            if show == "blocks" && x.section {
                return false;
            }
            if !cat.is_empty() && (!x.section || (if x.category.is_empty() { "Otros" } else { &x.category }) != cat) {
                return false;
            }
            q.is_empty() || format!("{} {}", x.title, x.excerpt()).to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

/// Los tipos que tiene alguna sección (para los botones de filtro).
pub fn lib_used_cats(s: &Settings) -> Vec<&'static str> {
    let cats: Vec<String> = library(s).into_iter().filter(|x| x.section).map(|x| if x.category.is_empty() { "Otros".into() } else { x.category }).collect();
    LIB_CATEGORIES.iter().copied().filter(|c| cats.iter().any(|x| x == c)).collect()
}

/// En cuántos documentos aparece cada sección (por su título).
pub fn lib_uses<'a>(docs: impl Iterator<Item = &'a Map<String, Value>>) -> std::collections::HashMap<String, usize> {
    let mut n = std::collections::HashMap::new();
    for d in docs {
        for sec in d.get("sections").and_then(Value::as_array).into_iter().flatten() {
            let t = sec.get("title").and_then(Value::as_str).unwrap_or_default();
            if !t.is_empty() {
                *n.entry(t.to_string()).or_insert(0) += 1;
            }
        }
    }
    n
}

/// `moveIn(key, i, step)`: sube o baja una entrada en su lista.
pub fn lib_move(s: &mut Settings, section: bool, i: usize, step: i64) {
    let key = if section { "sections" } else { "savedBlocks" };
    let mut list = lib_list(s, key);
    let to = i as i64 + step;
    if i >= list.len() || to < 0 || to as usize >= list.len() {
        return;
    }
    let x = list.remove(i);
    list.insert(to as usize, x);
    s.insert(key.into(), Value::Array(list));
}

/// `saveSection(next)`: la actualiza si ya estaba (por id) o la añade al final.
pub fn lib_save_section(s: &mut Settings, id: &str, title: &str, body: &str, category: &str) {
    let mut list = lib_list(s, "sections");
    let entry = json!({ "id": id, "title": title, "body": body, "category": category });
    match list.iter().position(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
        Some(at) => list[at] = entry,
        None => list.push(entry),
    }
    s.insert("sections".into(), Value::Array(list));
}

/// Guarda un bloque de propuesta en la biblioteca (sin su id), o lo actualiza si ya estaba.
pub fn lib_save_block(s: &mut Settings, id: &str, label: &str, block: &Value) {
    let mut rest = block.clone();
    if let Some(m) = rest.as_object_mut() {
        m.remove("id");
    }
    let mut list = lib_list(s, "savedBlocks");
    let entry = json!({ "id": id, "label": label, "block": rest });
    match list.iter().position(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
        Some(at) => list[at] = entry,
        None => list.push(entry),
    }
    s.insert("savedBlocks".into(), Value::Array(list));
}

/// «Duplicar»: una copia al final, con «(copia)» en el nombre.
pub fn lib_duplicate(s: &mut Settings, x: &LibItem, new_id: &str) {
    let title = format!("{} (copia)", x.title);
    if x.section {
        lib_save_section(s, new_id, &title, &x.body, &x.category);
    } else {
        lib_save_block(s, new_id, &title, &x.block);
    }
}

/// «Quitar de la biblioteca».
pub fn lib_remove(s: &mut Settings, section: bool, id: &str) {
    let key = if section { "sections" } else { "savedBlocks" };
    let list: Vec<Value> = lib_list(s, key).into_iter().filter(|y| y.get("id").and_then(Value::as_str) != Some(id)).collect();
    s.insert(key.into(), Value::Array(list));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::effective_settings;

    fn st(v: Value) -> Settings {
        effective_settings(v.as_object().unwrap())
    }

    #[test]
    fn perfil_lo_que_falta_y_el_porcentaje() {
        let s = st(json!({ "logo": "", "name": "Taller Rivas", "email": "hola@rivas.com" }));
        let p = profile(&s, 0);
        assert_eq!(p.pct, 20);
        assert_eq!(p.missing[0].key, "logo");
        assert_eq!(p.missing_text(), "Falta: logo, frase, RIF o NIF y 5 más.");
        assert_eq!(p.title(), "Completa tu perfil");
        let full = st(json!({
            "name": "A", "tagline": "x", "taxId": "J-1", "email": "a@b.c", "phone": "1", "address": "C",
            "brand": { "colors": [{ "id": "1", "name": "Principal", "hex": "#00b8d4" }], "headingFont": "inter" }
        }));
        let p = profile(&full, 1);
        assert_eq!((p.pct, p.title(), p.missing_text().as_str()), (100, "Tu perfil está completo", "Tus documentos salen con todo lo tuyo."));
    }

    #[test]
    fn colores_tinta_y_portada() {
        assert_eq!(ink_on("#ffffff"), "#16181b");
        assert_eq!(ink_on("#111111"), "#fff");
        assert_eq!(ink_on("#f5b800"), "#16181b");
        assert_eq!(ink_on("rojo"), "#fff");
        assert_eq!(normalize_hex(" 0AF "), Some("#00aaff".into()));
        assert_eq!(normalize_hex("#12345g"), None);
        // Sin colores de marca y con la tinta en los documentos: el cian de la casa.
        assert_eq!(brand_hues(&st(json!({}))), ["#00b8d4".to_string(), "#387aff".into(), "#f5b800".into()]);
        let s = st(json!({ "brand": { "colors": [{ "id": "a", "name": "P", "hex": "#ff5a36" }] } }));
        assert_eq!(brand_hues(&s)[0], "#ff5a36");
        let c = next_brand_color(&brand_colors(&s), "b".into());
        assert_eq!((c.name.as_str(), c.hex.as_str()), ("Secundario", "#00b8d4"));
    }

    #[test]
    fn numeros_ficha_y_archivos() {
        let n = next_number("invoice", "2026", ["FAC-2026-0007", "FAC-2025-0100", "COT-2026-0040", ""]);
        assert_eq!(n, "FAC-2026-0008");
        assert_eq!(next_number("receipt", "2026", []), "REC-2026-0001");
        let s = st(json!({ "industry": "", "founded": "2019", "website": "https://rivas.com/", "address": "Calle 1\nCaracas", "email": "" }));
        assert_eq!(eyebrow(&s), "Tu negocio · desde 2019");
        assert_eq!(site_text(&text(&s, "website")), "rivas.com");
        assert_eq!(preview_lines(&s), ["Calle 1", "Caracas", "https://rivas.com/"]);
        assert_eq!(size_text(1_234_567.0), "1,2 MB");
        assert_eq!(size_text(340.0), "1 KB");
        assert_eq!(date_short("2026-12-03T10:00:00Z"), "3 dic");
        let mut s = st(json!({ "brand": { "files": [{ "id": "f1", "fileId": "x", "name": "Manual.pdf", "type": "application/pdf", "size": 2_000_000, "addedAt": "2026-12-03" }], "logos": { "icon": { "fileId": "y", "name": "i.png", "type": "image/png", "size": 1 } } } }));
        assert_eq!(brand_files(&s)[0].meta(), "PDF · 2,0 MB · 3 dic");
        assert!(brand_logo(&s, "icon").is_some());
        remove_brand_file(&mut s, "f1");
        clear_logo(&mut s, "icon");
        assert!(brand_files(&s).is_empty() && brand_logo(&s, "icon").is_none());
    }

    #[test]
    fn logo_en_base64_ida_y_vuelta() {
        for raw in [&b""[..], b"a", b"ab", b"abc", b"<svg viewBox=\"0 0 1 1\"/>"] {
            assert_eq!(b64_decode(&b64_encode(raw)).unwrap(), raw);
        }
        assert_eq!(b64_encode(b"Ma"), "TWE=");
        let url = data_url("image/png", &[137, 80, 78, 71]);
        assert_eq!(parse_data_url(&url), Some(("image/png".into(), vec![137, 80, 78, 71])));
        assert_eq!(parse_data_url("data:image/svg+xml,%3Csvg%2F%3E").map(|x| x.1), Some(b"<svg/>".to_vec()));
        assert_eq!(parse_data_url("/favicon.svg"), None);
        assert_eq!(image_mime("C:\\logo.SVG"), Some("image/svg+xml"));
        assert_eq!(image_mime("logo.gif"), None);
    }

    #[test]
    fn marca_a_marketing() {
        let s = st(json!({ "name": "Taller Rivas", "website": "rivas.com", "brand": { "voice": "Cercano", "headingFont": "poppins", "bodyFont": "poppins", "colors": [{ "id": "a", "name": "P", "hex": "#ff5a36" }] } }));
        let b = to_marketing(&s, None, "m1".into(), 2);
        assert_eq!((b.id.as_str(), b.name.as_str(), b.tone.as_str(), b.fonts.as_str()), ("m1", "Taller Rivas", "Cercano", "Poppins"));
        assert_eq!((b.colors.primary.as_str(), b.colors.secondary.as_str(), b.link.as_str()), ("#ff5a36", "#00b8d4", "https://rivas.com"));
        assert_eq!((b.order, b.cadence, b.extra.get("own")), (2.0, 3.0, Some(&Value::Bool(true))));
    }

    #[test]
    fn biblioteca_filtros_orden_y_copias() {
        let mut s = Settings::new();
        lib_save_section(&mut s, "a", "Garantía", "Seis meses.", "Garantía");
        lib_save_section(&mut s, "b", "Pagos", "50% al empezar.", "");
        let mut b = crate::editor::block("timeline", json!({}));
        b["items"][0]["title"] = json!("Diseño");
        lib_save_block(&mut s, "c", "Calendario corto", &b);
        let all = library(&s);
        assert_eq!(all.len(), 3);
        assert!(all[2].block.get("id").is_none());
        assert_eq!(all[2].excerpt(), "Semana 1 · Diseño");
        assert_eq!(all[2].kind_text(), "Bloque · Calendario");
        assert_eq!(all[1].kind_text(), "Sección · Sección");
        assert_eq!(lib_filter(&all, "sections", "", "").len(), 2);
        assert_eq!(lib_filter(&all, "all", "Otros", "").len(), 1);
        assert_eq!(lib_filter(&all, "all", "", "seis").len(), 1);
        assert_eq!(lib_used_cats(&s), vec!["Garantía", "Otros"]);
        lib_move(&mut s, true, 0, 1);
        assert_eq!(library(&s)[0].id, "b");
        lib_move(&mut s, true, 1, 1);
        assert_eq!(library(&s)[1].id, "a");
        lib_duplicate(&mut s, &all[2], "d");
        assert_eq!(library(&s)[3].title, "Calendario corto (copia)");
        lib_remove(&mut s, false, "c");
        assert_eq!(library(&s).iter().filter(|x| !x.section).count(), 1);
        let doc = json!({ "sections": [{ "title": "Garantía" }, { "title": "" }] });
        let uses = lib_uses([doc.as_object().unwrap()].into_iter());
        assert_eq!(library(&s).iter().find(|x| x.id == "a").unwrap().foot(&uses), "En 1 documento");
        assert_eq!(empty_item("team", "x".into())["role"], json!(""));
        // Los campos de la biblioteca son los mismos que los del editor, en todos los bloques con lista.
        for (kind, _) in crate::editor::BLOCK_KINDS {
            let fields = crate::editor::item_fields(kind);
            let mut want: Vec<&str> = fields.as_object().unwrap().keys().map(String::as_str).collect();
            if want.is_empty() {
                continue;
            }
            let mut keys = item_keys(kind).to_vec();
            want.sort_unstable();
            keys.sort_unstable();
            assert_eq!(keys, want, "{kind}");
        }
    }

    #[test]
    fn colors_say_what_they_are_good_for() {
        assert!((contrast("#000000", "#ffffff") - 21.0).abs() < 0.01);
        assert_eq!(contrast("#123456", "#123456"), 1.0);
        assert_eq!(contrast("roto", "#ffffff"), 1.0);
        assert_eq!(color_use("#1d2126"), "Texto sobre claro");
        assert_eq!(color_use("#ffe45c"), "Texto sobre oscuro");
    }

    #[test]
    fn the_billing_example_follows_the_settings() {
        let mut s = Settings::default();
        for (k, v) in [("dueDays", 30.0), ("quoteDays", 15.0), ("hourlyRate", 40.0), ("taxRate", 16.0)] {
            s.insert(k.into(), serde_json::json!(v));
        }
        let e = billing_example(&s, 10.0, "2026-12-11");
        assert_eq!((e.due.as_str(), e.valid_until.as_str()), ("2027-01-10", "2026-12-26"));
        assert_eq!((e.subtotal, e.tax, e.total), (400.0, 0.0, 400.0));
        s.insert("autoTax".into(), serde_json::json!(true));
        let e = billing_example(&s, 10.0, "2026-12-11");
        assert_eq!((e.tax, e.total), (64.0, 464.0));
        s.insert("name".into(), serde_json::json!("Schwarck"));
        s.insert("tagline".into(), serde_json::json!("Apps bien hechas"));
        let t = identity_brief(&s);
        assert!(t.starts_with("Negocio: Schwarck\nFrase: Apps bien hechas"), "{t}");
        assert!(!t.contains("Colores"));
    }
}
