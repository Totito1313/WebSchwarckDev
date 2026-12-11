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
}

impl BrandFile {
    fn of(v: &Value) -> Self {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        BrandFile { id: s("id"), file_id: s("fileId"), name: s("name"), mime: s("type"), size: v.get("size").and_then(Value::as_f64).unwrap_or(0.0), added_at: s("addedAt") }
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
}
