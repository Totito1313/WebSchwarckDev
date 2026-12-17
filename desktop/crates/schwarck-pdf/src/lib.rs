//! `schwarck-pdf` — Motor vectorial PDF nativo para Schwarck Desktop (0 % Chromium).
//! Construido sobre `pdf-writer` (el núcleo PDF de Typst): genera Facturas, Cotizaciones,
//! Propuestas y Recibos vectoriales multipágina (A4) en milisegundos, con soporte WinAnsi,
//! logo del estudio, bloques ricos, firma del cliente y numeración de páginas.

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use schwarck_core::editor::{accent_color, doc_body_order, doc_footer_order, initials, strongest, unit_name};
use schwarck_core::finance::{DocInput, DocTotals, doc_totals, round2};
use schwarck_core::models::{
    Customer, CustomerStatement, DocLineItem, DocRecord, js_number, money, signature_storage_uri, stamp_text_es, today_iso,
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use thiserror::Error;

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN_X: f32 = 44.0;
const RIGHT_X: f32 = PAGE_W - MARGIN_X; // 551.0
const CONTENT_W: f32 = RIGHT_X - MARGIN_X; // 507.0
const TOP_Y: f32 = 792.0;
const BOTTOM_Y: f32 = 66.0;
const FOOTER_LINE_Y: f32 = 50.0;
const FOOTER_TEXT_Y: f32 = 36.0;

const F_REG: Name = Name(b"F1");
const F_BOLD: Name = Name(b"F2");
const F_OBL: Name = Name(b"F3");

const THUMB_PT: f32 = 18.0;
const THUMB_PX: u32 = 160;
const LOGO_PX: u32 = 320;
const MEDIA_PX: u32 = 640;

type Rgb = (f32, f32, f32);

#[derive(Debug, Error)]
pub enum PdfError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, PdfError>;

/// Resumen previo de totales canónicos.
#[derive(Debug, Clone)]
pub struct PdfDocumentSummary {
    pub totals: DocTotals,
}

pub fn summarize_for_pdf(doc: &DocInput) -> PdfDocumentSummary {
    PdfDocumentSummary {
        totals: doc_totals(doc),
    }
}

/// Lo que sale en la cabecera y el pie: los datos de «Mi negocio» (nombre, frase, contacto y logo).
#[derive(Debug, Clone)]
pub struct PdfBrand {
    pub name: String,
    pub tagline: String,
    /// Una línea con web, correo, teléfono o dirección, ya unidos.
    pub contact: String,
    /// URI del logo del estudio (`storage://negocio/...`, `data:image/...` o vacío).
    pub logo_uri: String,
}

impl Default for PdfBrand {
    fn default() -> Self {
        Self {
            name: "Schwarck Developer".into(),
            tagline: "Ingeniería de Software · Diseño Digital · Automatización".into(),
            contact: "schwarckdev.com · Valencia, Venezuela".into(),
            logo_uri: String::new(),
        }
    }
}

/* ── Codificación, métricas y primitivas vectoriales ───────────────────── */

/// Convierte UTF-8 (español: áéíóúñÁÉÍÓÚÑüÜ¡¿°$) y puntuación tipográfica a WinAnsi (Windows-1252).
fn encode_winansi(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let b = match c {
            '\u{0020}'..='\u{007E}' => c as u8,
            '\u{00A0}'..='\u{00FF}' => c as u8,
            '€' => 0x80,
            '‚' => 0x82,
            '„' => 0x84,
            '…' => 0x85,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '™' => 0x99,
            '→' => b'-',
            '←' => b'-',
            '\u{2713}' | '\u{2714}' => b'+',
            '\t' | '\r' => b' ',
            '\n' => continue,
            _ => b'?',
        };
        out.push(b);
    }
    out
}

/// Ancho estimado en puntos de `text` en Helvetica o Courier (WinAnsi).
fn char_width_em(c: char, bold: bool) -> f32 {
    let base = match c {
        ' ' | 'i' | 'l' | 'í' | 'ì' | 'î' | 'ï' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '‘' | '’' | '¡' => 0.25,
        'j' | 'f' | 't' | 'r' | 'I' | 'Í' | '(' | ')' | '[' | ']' | '-' | '/' | '"' | '“' | '”' => 0.31,
        's' | 'c' | 'z' | 'v' | 'x' | 'y' | 'k' | 'J' | '?' | '¿' | '1' | '•' | '·' => 0.49,
        'G' | 'O' | 'Ó' | 'Q' | 'm' | 'w' => 0.78,
        'M' | 'W' | '%' | '@' => 0.90,
        'a'..='z' | 'á' | 'é' | 'ó' | 'ú' | 'ñ' | 'ü' | '0'..='9' | '€' | '$' | '–' | '+' | '=' | '#' | 'L' | 'F' | 'E' | 'T' | 'Z' | 'S' | 'B' | 'P' | 'R' => 0.56,
        'A' | 'C' | 'D' | 'H' | 'K' | 'N' | 'Ñ' | 'U' | 'V' | 'X' | 'Y' | 'Á' | 'É' | 'Ú' | '&' | '«' | '»' => 0.67,
        '—' | '…' | '™' => 0.95,
        _ => 0.56,
    };
    if bold { base * 1.05 } else { base }
}

fn text_width(text: &str, size: f32, bold: bool, mono: bool) -> f32 {
    if mono {
        text.chars().count() as f32 * size * 0.60
    } else {
        text.chars().map(|c| char_width_em(c, bold)).sum::<f32>() * size
    }
}

fn draw_text(content: &mut Content, font: Name, size: f32, x: f32, y: f32, rgb: Rgb, text: &str) {
    if text.is_empty() {
        return;
    }
    let bytes = encode_winansi(text);
    content.save_state();
    content.set_fill_rgb(rgb.0, rgb.1, rgb.2);
    content.begin_text();
    content.set_font(font, size);
    content.next_line(x, y);
    content.show(Str(&bytes));
    content.end_text();
    content.restore_state();
}

#[allow(clippy::too_many_arguments)]
fn draw_text_right(content: &mut Content, font: Name, size: f32, right_x: f32, y: f32, rgb: Rgb, text: &str, bold: bool, mono: bool) {
    let w = text_width(text, size, bold, mono);
    draw_text(content, font, size, right_x - w, y, rgb, text);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_center(content: &mut Content, font: Name, size: f32, center_x: f32, y: f32, rgb: Rgb, text: &str, bold: bool, mono: bool) {
    let w = text_width(text, size, bold, mono);
    draw_text(content, font, size, center_x - w * 0.5, y, rgb, text);
}

fn fill_rect(content: &mut Content, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
    content.save_state();
    content.set_fill_rgb(rgb.0, rgb.1, rgb.2);
    content.rect(x, y, w, h);
    content.fill_nonzero();
    content.restore_state();
}

fn rounded_rect_path(content: &mut Content, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.max(0.0).min(w * 0.5).min(h * 0.5);
    if r <= 0.1 {
        content.rect(x, y, w, h);
        return;
    }
    let k = r * 0.5522848;
    content.move_to(x + r, y);
    content.line_to(x + w - r, y);
    content.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    content.line_to(x + w, y + h - r);
    content.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    content.line_to(x + r, y + h);
    content.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    content.line_to(x, y + r);
    content.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    content.close_path();
}

fn fill_rounded_rect(content: &mut Content, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: Rgb) {
    content.save_state();
    content.set_fill_rgb(rgb.0, rgb.1, rgb.2);
    rounded_rect_path(content, x, y, w, h, r);
    content.fill_nonzero();
    content.restore_state();
}

#[allow(clippy::too_many_arguments)]
fn fill_stroke_rounded_rect(content: &mut Content, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Rgb, stroke: Rgb, lw: f32) {
    content.save_state();
    content.set_fill_rgb(fill.0, fill.1, fill.2);
    content.set_stroke_rgb(stroke.0, stroke.1, stroke.2);
    content.set_line_width(lw);
    rounded_rect_path(content, x, y, w, h, r);
    content.fill_nonzero_and_stroke();
    content.restore_state();
}

fn fill_circle(content: &mut Content, cx: f32, cy: f32, r: f32, rgb: Rgb) {
    fill_rounded_rect(content, cx - r, cy - r, r * 2.0, r * 2.0, r, rgb);
}

fn stroke_line(content: &mut Content, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, rgb: Rgb) {
    content.save_state();
    content.set_stroke_rgb(rgb.0, rgb.1, rgb.2);
    content.set_line_width(width);
    content.move_to(x1, y1);
    content.line_to(x2, y2);
    content.stroke();
    content.restore_state();
}

fn mix_rgb(a: Rgb, pct: f32, b: Rgb) -> Rgb {
    let t = pct.clamp(0.0, 1.0);
    (a.0 * t + b.0 * (1.0 - t), a.1 * t + b.1 * (1.0 - t), a.2 * t + b.2 * (1.0 - t))
}

fn truncate(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

fn truncate_pt(s: &str, max_pt: f32, size: f32, bold: bool, mono: bool) -> String {
    if text_width(s, size, bold, mono) <= max_pt {
        return s.to_string();
    }
    let ell_w = text_width("…", size, bold, mono);
    let mut out = String::new();
    let mut w = 0.0;
    for ch in s.chars() {
        let cw = if mono { size * 0.60 } else { char_width_em(ch, bold) * size };
        if w + cw + ell_w > max_pt {
            break;
        }
        out.push(ch);
        w += cw;
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out.push('…');
    out
}

/// Parte un texto en líneas de hasta `width` caracteres (usado en pruebas).
#[cfg(test)]
fn wrap_lines(text: &str, width: usize, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for para in text.lines() {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(&truncate(word, width));
        }
        lines.push(cur);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let short: String = last.chars().take(width.saturating_sub(1)).collect();
            *last = format!("{short}…");
        }
    }
    lines
}

/// Parte un texto en líneas que caben dentro de `max_pt` puntos (respeta saltos de párrafo y
/// trocea palabras extralargas como URLs sin desbordar la columna).
fn wrap_lines_pt(text: &str, max_pt: f32, size: f32, bold: bool, mono: bool, max_lines: Option<usize>) -> Vec<String> {
    let max_pt = max_pt.max(24.0);
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let trimmed = para.trim();
        if trimmed.is_empty() {
            if !lines.is_empty() && !lines.last().is_some_and(String::is_empty) {
                lines.push(String::new());
            }
            continue;
        }
        let mut cur = String::new();
        for word in trimmed.split_whitespace() {
            let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if text_width(&candidate, size, bold, mono) <= max_pt {
                cur = candidate;
            } else {
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                if text_width(word, size, bold, mono) <= max_pt {
                    cur = word.to_string();
                } else {
                    // Palabra más ancha que la columna (p. ej. enlace o correo largo).
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        let next = format!("{chunk}{ch}");
                        if !chunk.is_empty() && text_width(&next, size, bold, mono) > max_pt {
                            lines.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    cur = chunk;
                }
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if let Some(limit) = max_lines
        && lines.len() > limit
    {
        lines.truncate(limit);
        if let Some(last) = lines.last_mut() {
            *last = truncate_pt(last, max_pt, size, bold, mono);
        }
    }
    lines
}

fn fmt_date(iso: &str) -> String {
    let trimmed = iso.trim();
    if let Some(d) = trimmed.get(..10) {
        let parts: Vec<&str> = d.split('-').collect();
        if parts.len() == 3 && parts[0].len() == 4 && parts[1].len() == 2 && parts[2].len() == 2 {
            return format!("{}/{}/{}", parts[2], parts[1], parts[0]);
        }
    }
    trimmed.to_string()
}

fn status_es(status: &str) -> &'static str {
    match status {
        "draft" => "BORRADOR",
        "sent" => "ENVIADA",
        "viewed" => "VISTA",
        "accepted" => "ACEPTADA",
        "declined" => "RECHAZADA",
        "expired" => "VENCIDA",
        "overdue" => "VENCIDA",
        "partial" => "PAGO PARCIAL",
        "paid" => "PAGADA",
        "void" => "ANULADA",
        "issued" => "EMITIDO",
        _ => "ENVIADA",
    }
}

fn jstr<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).map(str::trim).unwrap_or("")
}

fn fill_first_name(text: &str, first_name: &str) -> String {
    if first_name.is_empty() || !text.contains("[nombre]") {
        text.to_string()
    } else {
        text.replace("[nombre]", first_name)
    }
}

/// La cantidad de una línea: «2», «1 hora» o «2,5 horas» (igual que en web y escritorio).
fn qty_text(item: &DocLineItem) -> String {
    let n = js_number(item.qty).replace('.', ",");
    match item.unit_text() {
        u if u.is_empty() => n,
        u => truncate(&format!("{n} {u}"), 14),
    }
}

/// El hueco que ocupa una imagen dentro de un cuadrado de `side` sin deformarla.
#[cfg(test)]
fn fit_box(w: u32, h: u32, side: f32) -> (f32, f32) {
    fit_rect(w, h, side, side)
}

/// El hueco que ocupa una imagen dentro de `max_w × max_h` conservando su relación de aspecto.
fn fit_rect(w: u32, h: u32, max_w: f32, max_h: f32) -> (f32, f32) {
    if w == 0 || h == 0 || max_w <= 0.0 || max_h <= 0.0 {
        return (0.0, 0.0);
    }
    let (wf, hf) = (w as f32, h as f32);
    let scale = (max_w / wf).min(max_h / hf);
    (wf * scale, hf * scale)
}

/* ── Imágenes incrustadas ─────────────────────────────────────────────── */

struct PdfImage {
    w: u32,
    h: u32,
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

fn decode_image(bytes: &[u8], max_px: u32) -> Option<PdfImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max_px || img.height() > max_px {
        img.thumbnail(max_px, max_px)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    let mut alpha = Vec::with_capacity((w * h) as usize);
    for px in rgba.pixels() {
        rgb.extend_from_slice(&px.0[..3]);
        alpha.push(px.0[3]);
    }
    let opaque = alpha.iter().all(|a| *a == 255);
    Some(PdfImage { w, h, rgb, alpha: (!opaque).then_some(alpha) })
}

struct ImageBank {
    items: Vec<(String, PdfImage)>,
    names: Vec<Vec<u8>>,
}

impl ImageBank {
    fn from_requests(reqs: &[(String, u32)], loader: &dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        let mut dedup: Vec<(String, u32)> = Vec::new();
        for (uri, max_px) in reqs {
            let u = uri.trim();
            if u.is_empty() {
                continue;
            }
            if let Some((_, existing)) = dedup.iter_mut().find(|(k, _)| k == u) {
                *existing = (*existing).max(*max_px);
            } else {
                dedup.push((u.to_string(), *max_px));
            }
        }
        let mut items = Vec::new();
        for (uri, max_px) in dedup {
            if let Some(img) = loader(&uri).and_then(|b| decode_image(&b, max_px)) {
                items.push((uri, img));
            }
        }
        let names = (1..=items.len()).map(|n| format!("Im{n}").into_bytes()).collect();
        Self { items, names }
    }

    fn find(&self, uri: &str) -> Option<usize> {
        let u = uri.trim();
        if u.is_empty() {
            return None;
        }
        self.items.iter().position(|(k, _)| k == u)
    }

    fn draw_fit(&self, c: &mut Content, idx: usize, x: f32, y: f32, max_w: f32, max_h: f32, align_left: bool) -> (f32, f32) {
        let img = &self.items[idx].1;
        let (bw, bh) = fit_rect(img.w, img.h, max_w, max_h);
        if bw <= 0.0 || bh <= 0.0 {
            return (0.0, 0.0);
        }
        let bx = if align_left { x } else { x + (max_w - bw) * 0.5 };
        let by = y + (max_h - bh) * 0.5;
        c.save_state();
        c.transform([bw, 0.0, 0.0, bh, bx, by]);
        c.x_object(Name(&self.names[idx]));
        c.restore_state();
        (bw, bh)
    }
}

/* ── Paginador y paleta ───────────────────────────────────────────────── */

struct Palette {
    dark: Rgb,
    accent: Rgb,
    accent_soft: Rgb,
    ink: Rgb,
    muted: Rgb,
    faint: Rgb,
    soft_bg: Rgb,
    line: Rgb,
    white: Rgb,
    ok_fg: Rgb,
    ok_bg: Rgb,
    ok_border: Rgb,
    no_fg: Rgb,
    no_bg: Rgb,
    no_border: Rgb,
    bold_layout: bool,
    classic_layout: bool,
    mono: bool,
}

struct Pages {
    bufs: Vec<Content>,
    y: f32,
}

impl Pages {
    fn new(start_y: f32) -> Self {
        Self { bufs: vec![Content::new()], y: start_y }
    }

    fn cur(&mut self) -> &mut Content {
        self.bufs.last_mut().expect("al menos una página")
    }

    /// Si no caben `need` puntos encima del pie, abre una página nueva y devuelve `true`.
    fn ensure(&mut self, need: f32) -> bool {
        if self.y - need < BOTTOM_Y && self.y < TOP_Y - 12.0 {
            self.bufs.push(Content::new());
            self.y = TOP_Y;
            true
        } else {
            false
        }
    }
}

struct PartyInfo {
    name: String,
    company: String,
    tax_id: String,
    email: String,
    phone: String,
    website: String,
    address: String,
    extras: Vec<(String, String)>,
}

fn read_extras(arr: Option<&Vec<Value>>) -> Vec<(String, String)> {
    arr.into_iter()
        .flatten()
        .filter_map(|ex| {
            let k = jstr(ex, "label");
            let v = jstr(ex, "value");
            if k.is_empty() && v.is_empty() { None } else { Some((k.to_string(), v.to_string())) }
        })
        .collect()
}

fn from_party(doc: &DocRecord, brand: &PdfBrand) -> PartyInfo {
    let f = doc.extra.get("from").filter(|v| v.is_object());
    let name = f.map(|v| jstr(v, "name")).filter(|s| !s.is_empty()).unwrap_or(brand.name.as_str()).to_string();
    let tax_id = f.map(|v| jstr(v, "taxId")).unwrap_or("").to_string();
    let email = f.map(|v| jstr(v, "email")).unwrap_or("").to_string();
    let phone = f.map(|v| jstr(v, "phone")).unwrap_or("").to_string();
    let mut website = f.map(|v| jstr(v, "website")).unwrap_or("").to_string();
    let address = f.map(|v| jstr(v, "address")).unwrap_or("").to_string();
    let extras = read_extras(f.and_then(|v| v.get("extraFields")).and_then(Value::as_array));
    if tax_id.is_empty() && email.is_empty() && phone.is_empty() && website.is_empty() && address.is_empty() && !brand.contact.is_empty() {
        website = brand.contact.clone();
    }
    PartyInfo { name, company: String::new(), tax_id, email, phone, website, address, extras }
}

fn to_party(doc: &DocRecord, customer: Option<&Customer>) -> Option<PartyInfo> {
    if let Some(dc) = doc.customer.as_ref().filter(|dc| {
        !dc.name.trim().is_empty() || !dc.company.trim().is_empty() || !dc.email.trim().is_empty()
    }) {
        let extras = read_extras(
            dc.extra
                .get("extraFields")
                .or_else(|| doc.extra.get("customer").and_then(|v| v.get("extraFields")))
                .and_then(Value::as_array),
        );
        return Some(PartyInfo {
            name: dc.name.trim().to_string(),
            company: dc.company.trim().to_string(),
            tax_id: dc.tax_id.trim().to_string(),
            email: dc.email.trim().to_string(),
            phone: dc.phone.trim().to_string(),
            website: dc.website.trim().to_string(),
            address: dc.address.trim().to_string(),
            extras,
        });
    }
    customer.map(|cu| PartyInfo {
        name: cu.name.trim().to_string(),
        company: cu.company.trim().to_string(),
        tax_id: cu.tax_id.trim().to_string(),
        email: cu.email.trim().to_string(),
        phone: cu.phone.trim().to_string(),
        website: String::new(),
        address: cu.address.trim().to_string(),
        extras: Vec::new(),
    })
}

fn draw_party_col(c: &mut Content, x: f32, max_w: f32, start_y: f32, heading: &str, info: Option<&PartyInfo>, pal: &Palette) -> f32 {
    draw_text(c, F_BOLD, 7.5, x, start_y, pal.faint, heading);
    let mut y = start_y - 14.0;
    let Some(p) = info else {
        draw_text(c, F_REG, 9.0, x, y, pal.muted, "Sin cliente");
        return y - 12.0;
    };
    if !p.name.is_empty() {
        for l in wrap_lines_pt(&p.name, max_w, 10.0, true, pal.mono, Some(2)) {
            draw_text(c, F_BOLD, 10.0, x, y, pal.ink, &l);
            y -= 13.0;
        }
        y -= 1.0;
    }
    let mut rows: Vec<(String, Rgb)> = Vec::new();
    if !p.company.is_empty() {
        rows.push((p.company.clone(), pal.ink));
    }
    for s in [&p.tax_id, &p.email, &p.phone, &p.website] {
        if !s.is_empty() {
            rows.push((s.clone(), pal.muted));
        }
    }
    if !p.address.is_empty() {
        rows.push((p.address.clone(), pal.muted));
    }
    for (k, v) in &p.extras {
        let line_txt = if k.is_empty() {
            v.clone()
        } else if v.is_empty() {
            k.clone()
        } else {
            format!("{k}: {v}")
        };
        rows.push((line_txt, pal.muted));
    }
    for (txt, col) in rows {
        for l in wrap_lines_pt(&txt, max_w, 8.4, false, pal.mono, Some(5)) {
            draw_text(c, F_REG, 8.4, x, y, col, &l);
            y -= 11.4;
        }
    }
    y
}

fn draw_table_header(pages: &mut Pages, is_receipt: bool, pal: &Palette) {
    let y = pages.y;
    let c = pages.cur();
    let (bg, fg) = if pal.bold_layout { (pal.dark, pal.white) } else { (mix_rgb(pal.accent, 0.06, pal.soft_bg), pal.muted) };
    fill_rounded_rect(c, MARGIN_X, y - 6.0, CONTENT_W, 22.0, 6.0, bg);
    draw_text(c, F_BOLD, 7.6, MARGIN_X + 8.0, y + 1.5, fg, if is_receipt { "CONCEPTO" } else { "DESCRIPCIÓN" });
    if !is_receipt {
        draw_text_right(c, F_BOLD, 7.6, 376.0, y + 1.5, fg, "CANT.", true, pal.mono);
        draw_text_right(c, F_BOLD, 7.6, 456.0, y + 1.5, fg, "PRECIO", true, pal.mono);
    }
    draw_text_right(c, F_BOLD, 7.6, RIGHT_X - 8.0, y + 1.5, fg, "IMPORTE", true, pal.mono);
    pages.y -= 14.0;
}

fn draw_items_table(pages: &mut Pages, doc: &DocRecord, currency: &str, bank: &ImageBank, pal: &Palette) {
    let is_receipt = doc.doc_type == "receipt";
    let visible: Vec<&DocLineItem> = doc
        .items
        .iter()
        .filter(|it| !it.name.trim().is_empty() || !it.description.trim().is_empty() || it.price.abs() > 0.0001)
        .collect();
    if visible.is_empty() {
        return;
    }
    let has_item_thumbs = visible.iter().any(|it| bank.find(it.image()).is_some());
    let label_x = if has_item_thumbs { MARGIN_X + 8.0 + THUMB_PT + 8.0 } else { MARGIN_X + 8.0 };
    let desc_max_w = (if is_receipt { 430.0 } else { 318.0 }) - (label_x - MARGIN_X);

    pages.ensure(52.0);
    draw_table_header(pages, is_receipt, pal);

    for (idx, item) in visible.iter().enumerate() {
        let name_lines = wrap_lines_pt(item.label(), desc_max_w, 9.2, true, pal.mono, None);
        let desc_lines = if item.description.trim().is_empty() {
            Vec::new()
        } else {
            wrap_lines_pt(item.description.trim(), desc_max_w, 7.9, false, pal.mono, None)
        };
        let thumb_idx = bank.find(item.image());
        let text_h = name_lines.len().max(1) as f32 * 12.0 + desc_lines.len() as f32 * 10.6 + if desc_lines.is_empty() { 0.0 } else { 2.0 };
        let row_h = (text_h + 13.0).max(if thumb_idx.is_some() { THUMB_PT + 10.0 } else { 24.0 });

        if pages.ensure(row_h) {
            draw_table_header(pages, is_receipt, pal);
        }

        let top = pages.y + 8.0;
        let bottom = top - row_h;
        let c = pages.cur();
        if idx % 2 == 1 {
            fill_rect(c, MARGIN_X, bottom, CONTENT_W, row_h, (0.98, 0.985, 0.99));
        }
        if let Some(k) = thumb_idx {
            let ty = top - 6.0 - THUMB_PT;
            bank.draw_fit(c, k, MARGIN_X + 8.0, ty, THUMB_PT, THUMB_PT, false);
        }

        let mut ly = top - 15.0;
        if name_lines.is_empty() {
            draw_text(c, F_BOLD, 9.2, label_x, ly, pal.ink, "Concepto");
            ly -= 12.0;
        } else {
            for l in &name_lines {
                draw_text(c, F_BOLD, 9.2, label_x, ly, pal.ink, l);
                ly -= 12.0;
            }
        }
        if !desc_lines.is_empty() {
            ly -= 1.0;
            for l in &desc_lines {
                draw_text(c, F_REG, 7.9, label_x, ly, pal.muted, l);
                ly -= 10.6;
            }
        }

        let num_y = top - 15.0;
        if !is_receipt {
            draw_text_right(c, F_REG, 8.9, 376.0, num_y, pal.ink, &qty_text(item), false, pal.mono);
            draw_text_right(c, F_REG, 8.9, 456.0, num_y, pal.ink, &money(item.price, currency), false, pal.mono);
        }
        let line_total = item.qty * item.price;
        draw_text_right(c, F_BOLD, 9.0, RIGHT_X - 8.0, num_y, pal.ink, &money(line_total, currency), true, pal.mono);
        stroke_line(c, MARGIN_X, bottom, RIGHT_X, bottom, 0.45, pal.line);
        pages.y -= row_h;
    }
    pages.y -= 8.0;
}

fn draw_payment_and_totals(pages: &mut Pages, doc: &DocRecord, totals: &DocTotals, currency: &str, from: &PartyInfo, pal: &Palette) {
    let is_receipt = doc.doc_type == "receipt";
    let is_invoice = doc.doc_type == "invoice";

    // Construye filas de totales.
    let mut rows: Vec<(String, String, bool, bool)> = Vec::new(); // (label, val, bold, is_total)
    if !is_receipt {
        rows.push(("Subtotal".into(), money(totals.subtotal, currency), false, false));
    }
    if let Some(disc) = &doc.discount
        && totals.discount.abs() >= 0.005
    {
        let lbl = if disc.kind == "amount" {
            "Descuento".into()
        } else {
            format!("Descuento {}%", js_number(disc.value).replace('.', ","))
        };
        rows.push((lbl, money(-totals.discount, currency), false, false));
        rows.push(("Base imponible".into(), money(totals.base, currency), false, false));
    }
    if let Some(tax) = &doc.tax
        && totals.tax.abs() >= 0.005
    {
        rows.push((format!("{} {}%", tax.label(), js_number(tax.rate).replace('.', ",")), money(totals.tax, currency), false, false));
    }
    if let Some(wh) = &doc.withholding
        && totals.withholding.abs() >= 0.005
    {
        rows.push((format!("Retención {}%", js_number(wh.rate).replace('.', ",")), money(-totals.withholding, currency), false, false));
    }
    if let Some(sh) = &doc.shipping
        && totals.shipping.abs() >= 0.005
    {
        let lbl = sh.extra.get("label").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Otros cargos");
        rows.push((lbl.to_string(), money(totals.shipping, currency), false, false));
    }
    rows.push((if is_receipt { "TOTAL RECIBIDO".into() } else { "TOTAL".into() }, money(totals.total, currency), true, true));

    let equiv_box = doc.equiv.as_ref().filter(|e| e.rate > 0.0 && !e.currency.trim().is_empty()).map(|e| {
        let strong = strongest(currency, &e.currency);
        let weak = if strong == currency { e.currency.as_str() } else { currency };
        let val = if strong == currency { totals.total * e.rate } else { totals.total / e.rate };
        let source = e.extra.get("source").and_then(Value::as_str).map(str::trim).unwrap_or("");
        let date = e.extra.get("date").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&doc.issue_date);
        let mut caption = format!("1 {} = {} {}", unit_name(strong), js_number(e.rate).replace('.', ","), unit_name(weak));
        if !source.is_empty() {
            caption.push_str(&format!(" · {source}"));
        }
        if !date.is_empty() {
            caption.push_str(&format!(", {}", fmt_date(date)));
        }
        (money(round2(val), &e.currency), caption)
    });

    let show_due = !is_receipt && (is_invoice || totals.paid.abs() >= 0.005);
    let show_studio_sig = doc.extra.get("signature").and_then(Value::as_bool) != Some(false);
    let sig_display = doc
        .extra
        .get("from")
        .and_then(|f| f.get("signature"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(from.name.as_str());
    let has_studio_sig = show_studio_sig && !sig_display.is_empty();

    let est_right_h = rows.len() as f32 * 18.0
        + 12.0
        + if equiv_box.is_some() { 40.0 } else { 0.0 }
        + if show_due { 38.0 } else { 0.0 }
        + if has_studio_sig { 48.0 } else { 0.0 };
    let est_left_h = 80.0 + doc.payments.len() as f32 * 13.0;
    pages.ensure(est_right_h.max(est_left_h).min(260.0));

    let top_y = pages.y - 6.0;
    let c = pages.cur();

    // Columna izquierda: datos de pago / recibo / pagos registrados.
    let mut ly = top_y;
    let left_w = 264.0;
    if is_receipt {
        draw_text(c, F_BOLD, 7.6, MARGIN_X, ly, pal.faint, "FORMA DE PAGO");
        ly -= 13.0;
        let method = if doc.method.trim().is_empty() { "Sin indicar" } else { doc.method.trim() };
        draw_text(c, F_BOLD, 9.2, MARGIN_X, ly, pal.ink, &truncate_pt(method, left_w, 9.2, true, pal.mono));
        ly -= 18.0;
        if let Some(bal) = doc.balance_after {
            draw_text(c, F_BOLD, 7.6, MARGIN_X, ly, pal.faint, "SALDO PENDIENTE DE LA FACTURA");
            ly -= 13.0;
            draw_text(c, F_REG, 9.2, MARGIN_X, ly, pal.ink, &money(bal, currency));
            ly -= 14.0;
        }
    } else if let Some(pay) = doc.extra.get("payment").filter(|v| v.is_object()) {
        let pname = jstr(pay, "name");
        let fields = pay.get("fields").and_then(Value::as_array);
        let has_fields = fields.is_some_and(|a| a.iter().any(|x| !jstr(x, "value").is_empty()));
        let link = jstr(pay, "link");
        if !pname.is_empty() || has_fields || !link.is_empty() {
            draw_text(c, F_BOLD, 7.6, MARGIN_X, ly, pal.faint, "DATOS DE PAGO");
            ly -= 13.0;
            if !pname.is_empty() {
                for l in wrap_lines_pt(pname, left_w, 9.2, true, pal.mono, Some(2)) {
                    draw_text(c, F_BOLD, 9.2, MARGIN_X, ly, pal.ink, &l);
                    ly -= 12.5;
                }
            }
            for f in fields.into_iter().flatten() {
                let k = jstr(f, "label");
                let v = jstr(f, "value");
                if v.is_empty() {
                    continue;
                }
                let s = if k.is_empty() { v.to_string() } else { format!("{k}: {v}") };
                for l in wrap_lines_pt(&s, left_w, 8.4, false, pal.mono, Some(3)) {
                    draw_text(c, F_REG, 8.4, MARGIN_X, ly, pal.muted, &l);
                    ly -= 11.4;
                }
            }
            if !link.is_empty() {
                ly -= 2.0;
                for l in wrap_lines_pt(link, left_w, 8.0, false, pal.mono, Some(2)) {
                    draw_text(c, F_REG, 8.0, MARGIN_X, ly, pal.accent, &l);
                    ly -= 10.8;
                }
            }
            ly -= 8.0;
        }
    }
    if !doc.payments.is_empty() {
        draw_text(c, F_BOLD, 7.6, MARGIN_X, ly, pal.faint, "PAGOS REGISTRADOS");
        ly -= 13.0;
        for p in &doc.payments {
            let line_txt = if p.method.trim().is_empty() {
                format!("• {} — {}", fmt_date(&p.date), money(p.amount, currency))
            } else {
                format!("• {} — {} ({})", fmt_date(&p.date), money(p.amount, currency), p.method.trim())
            };
            for l in wrap_lines_pt(&line_txt, left_w, 8.3, false, pal.mono, Some(2)) {
                draw_text(c, F_REG, 8.3, MARGIN_X, ly, pal.muted, &l);
                ly -= 11.5;
            }
        }
    }

    // Columna derecha: totales + equivalencia + firma del estudio.
    let box_x = 330.0;
    let box_w = RIGHT_X - box_x; // 221.0
    let mut ty = top_y;
    for (label, val, bold, is_total) in rows {
        if is_total {
            ty -= 6.0;
            fill_rounded_rect(c, box_x, ty - 7.0, box_w, 24.0, 6.0, pal.dark);
            draw_text(c, F_BOLD, 9.6, box_x + 11.0, ty + 1.5, pal.white, &label);
            let val_col = if pal.bold_layout { pal.accent } else { pal.white };
            draw_text_right(c, F_BOLD, 10.4, RIGHT_X - 10.0, ty + 1.2, val_col, &val, true, pal.mono);
            ty -= 24.0;
        } else {
            let font = if bold { F_BOLD } else { F_REG };
            let col = if bold { pal.ink } else { pal.muted };
            draw_text(c, font, 9.0, box_x + 8.0, ty, col, &label);
            draw_text_right(c, font, 9.0, RIGHT_X - 8.0, ty, pal.ink, &val, bold, pal.mono);
            ty -= 16.5;
        }
    }
    if let Some((eq_val, eq_cap)) = equiv_box {
        let cap_lines = wrap_lines_pt(&eq_cap, box_w - 18.0, 7.2, false, pal.mono, Some(2));
        let eh = 24.0 + cap_lines.len() as f32 * 9.5;
        fill_rounded_rect(c, box_x, ty - eh + 10.0, box_w, eh, 6.0, pal.soft_bg);
        draw_text(c, F_REG, 8.2, box_x + 9.0, ty - 3.0, pal.muted, "Equivale a");
        draw_text_right(c, F_BOLD, 8.8, RIGHT_X - 9.0, ty - 3.0, pal.ink, &eq_val, true, pal.mono);
        let mut cy = ty - 14.5;
        for l in cap_lines {
            draw_text(c, F_REG, 7.1, box_x + 9.0, cy, pal.faint, &l);
            cy -= 9.2;
        }
        ty -= eh + 6.0;
    }
    if show_due {
        ty -= 2.0;
        draw_text(c, F_REG, 8.8, box_x + 8.0, ty, pal.muted, "Pagado");
        draw_text_right(c, F_REG, 8.8, RIGHT_X - 8.0, ty, pal.ink, &money(-totals.paid, currency), false, pal.mono);
        ty -= 15.5;
        draw_text(c, F_BOLD, 9.0, box_x + 8.0, ty, pal.ink, "Saldo pendiente");
        draw_text_right(c, F_BOLD, 9.4, RIGHT_X - 8.0, ty, pal.accent, &money(totals.due, currency), true, pal.mono);
        ty -= 18.0;
    }
    if has_studio_sig {
        ty -= 16.0;
        draw_text_right(c, F_OBL, 14.5, RIGHT_X - 4.0, ty, pal.ink, &truncate_pt(sig_display, box_w, 14.5, false, pal.mono), false, pal.mono);
        stroke_line(c, box_x + 28.0, ty - 5.0, RIGHT_X, ty - 5.0, 0.5, pal.line);
        if !from.name.is_empty() {
            draw_text_right(c, F_REG, 7.6, RIGHT_X - 2.0, ty - 15.0, pal.faint, &truncate_pt(&from.name, box_w, 7.6, false, pal.mono), false, pal.mono);
        }
        ty -= 24.0;
    }

    pages.y = ly.min(ty) - 12.0;
}

fn non_empty_items<'a>(b: &'a Value, keys: &[&str]) -> Vec<&'a Value> {
    b.get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|it| keys.iter().any(|k| !jstr(it, k).is_empty()))
        .collect()
}

fn draw_block_heading(pages: &mut Pages, title: &str, min_follow_h: f32, pal: &Palette) {
    pages.ensure(22.0 + min_follow_h);
    if !title.is_empty() {
        let y = pages.y;
        let c = pages.cur();
        draw_text(c, F_BOLD, 12.0, MARGIN_X, y, pal.ink, &truncate_pt(title, CONTENT_W, 12.0, true, pal.mono));
        pages.y -= 18.0;
    }
}

fn draw_rich_block(pages: &mut Pages, b: &Value, first_name: &str, bank: &ImageBank, pal: &Palette) {
    let kind = jstr(b, "kind");
    let title = jstr(b, "title");
    match kind {
        "pricing" => return,
        "intro" | "text" => {
            let raw = jstr(b, "body");
            if raw.is_empty() {
                return;
            }
            let filled = fill_first_name(raw, first_name);
            let lines = wrap_lines_pt(&filled, CONTENT_W, 9.4, false, pal.mono, None);
            if lines.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 28.0, pal);
            for l in lines {
                if l.is_empty() {
                    pages.y -= 7.0;
                    continue;
                }
                pages.ensure(14.0);
                let y = pages.y;
                let c = pages.cur();
                draw_text(c, F_REG, 9.4, MARGIN_X, y, pal.ink, &l);
                pages.y -= 13.6;
            }
            pages.y -= 12.0;
        }
        "numbers" => {
            let list = non_empty_items(b, &["value", "label", "note"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 58.0, pal);
            let gap = 10.0;
            for chunk in list.chunks(3) {
                let cols = chunk.len() as f32;
                let card_w = (CONTENT_W - (cols - 1.0) * gap) / cols;
                let prepared: Vec<(String, Vec<String>, Vec<String>)> = chunk
                    .iter()
                    .map(|it| {
                        let val = jstr(it, "value").to_string();
                        let lbl = wrap_lines_pt(jstr(it, "label"), card_w - 22.0, 8.6, true, pal.mono, Some(2));
                        let note = wrap_lines_pt(jstr(it, "note"), card_w - 22.0, 7.6, false, pal.mono, Some(3));
                        (val, lbl, note)
                    })
                    .collect();
                let max_h = prepared
                    .iter()
                    .map(|(_, lbl, note)| 34.0 + lbl.len() as f32 * 11.2 + note.len() as f32 * 10.0 + if note.is_empty() { 8.0 } else { 11.0 })
                    .fold(52.0_f32, f32::max);
                pages.ensure(max_h + 6.0);
                let top = pages.y + 8.0;
                let c = pages.cur();
                for (j, (val, lbl, note)) in prepared.iter().enumerate() {
                    let cx = MARGIN_X + j as f32 * (card_w + gap);
                    fill_rounded_rect(c, cx, top - max_h, card_w, max_h, 9.0, pal.soft_bg);
                    draw_text(c, F_BOLD, 15.5, cx + 12.0, top - 22.0, pal.accent, &truncate_pt(val, card_w - 22.0, 15.5, true, pal.mono));
                    let mut ly = top - 36.0;
                    for l in lbl {
                        draw_text(c, F_BOLD, 8.5, cx + 12.0, ly, pal.ink, l);
                        ly -= 11.2;
                    }
                    if !note.is_empty() {
                        ly -= 1.0;
                        for l in note {
                            draw_text(c, F_REG, 7.6, cx + 12.0, ly, pal.muted, l);
                            ly -= 10.0;
                        }
                    }
                }
                pages.y -= max_h + 10.0;
            }
            pages.y -= 6.0;
        }
        "scope" => {
            let list = non_empty_items(b, &["title", "text"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 52.0, pal);
            let per_row = if list.len() >= 3 { 3 } else { list.len().max(1) };
            let gap = 10.0;
            for chunk in list.chunks(per_row) {
                let cols = chunk.len() as f32;
                let card_w = (CONTENT_W - (cols - 1.0) * gap) / cols;
                let prepared: Vec<(Vec<String>, Vec<String>)> = chunk
                    .iter()
                    .map(|it| {
                        let t = wrap_lines_pt(jstr(it, "title"), card_w - 20.0, 8.8, true, pal.mono, None);
                        let x = wrap_lines_pt(jstr(it, "text"), card_w - 20.0, 8.1, false, pal.mono, None);
                        (t, x)
                    })
                    .collect();
                let max_h = prepared
                    .iter()
                    .map(|(t, x)| 18.0 + t.len() as f32 * 11.5 + x.len() as f32 * 10.8 + if !t.is_empty() && !x.is_empty() { 3.0 } else { 0.0 })
                    .fold(38.0_f32, f32::max);
                pages.ensure(max_h + 6.0);
                let top = pages.y + 8.0;
                let c = pages.cur();
                for (j, (t, x)) in prepared.iter().enumerate() {
                    let cx = MARGIN_X + j as f32 * (card_w + gap);
                    fill_rounded_rect(c, cx, top - max_h, card_w, max_h, 8.0, pal.soft_bg);
                    let mut ly = top - 16.0;
                    for l in t {
                        draw_text(c, F_BOLD, 8.8, cx + 10.0, ly, pal.ink, l);
                        ly -= 11.5;
                    }
                    if !t.is_empty() && !x.is_empty() {
                        ly -= 2.0;
                    }
                    for l in x {
                        draw_text(c, F_REG, 8.1, cx + 10.0, ly, pal.muted, l);
                        ly -= 10.8;
                    }
                }
                pages.y -= max_h + 10.0;
            }
            pages.y -= 6.0;
        }
        "goals" => {
            let list = non_empty_items(b, &["title", "text"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 34.0, pal);
            for (i, it) in list.iter().enumerate() {
                let t = wrap_lines_pt(jstr(it, "title"), CONTENT_W - 30.0, 9.2, true, pal.mono, None);
                let x = wrap_lines_pt(jstr(it, "text"), CONTENT_W - 30.0, 8.4, false, pal.mono, None);
                let h = (t.len() as f32 * 12.0 + x.len() as f32 * 11.2 + 8.0).max(24.0);
                pages.ensure(h);
                let y = pages.y;
                let c = pages.cur();
                fill_circle(c, MARGIN_X + 9.0, y + 1.0, 9.0, pal.accent_soft);
                draw_text_center(c, F_BOLD, 8.2, MARGIN_X + 9.0, y - 2.0, pal.accent, &(i + 1).to_string(), true, pal.mono);
                let mut ly = y;
                for l in &t {
                    draw_text(c, F_BOLD, 9.2, MARGIN_X + 26.0, ly, pal.ink, l);
                    ly -= 12.0;
                }
                for l in &x {
                    draw_text(c, F_REG, 8.4, MARGIN_X + 26.0, ly, pal.muted, l);
                    ly -= 11.2;
                }
                pages.y -= h;
            }
            pages.y -= 8.0;
        }
        "timeline" => {
            let list = non_empty_items(b, &["when", "title", "text"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 38.0, pal);
            for (i, it) in list.iter().enumerate() {
                let when = jstr(it, "when").to_uppercase();
                let t = wrap_lines_pt(jstr(it, "title"), CONTENT_W - 24.0, 9.2, true, pal.mono, None);
                let x = wrap_lines_pt(jstr(it, "text"), CONTENT_W - 24.0, 8.4, false, pal.mono, None);
                let h = (if when.is_empty() { 0.0 } else { 10.5 } + t.len() as f32 * 12.0 + x.len() as f32 * 11.2 + 10.0).max(24.0);
                pages.ensure(h);
                let is_last = i + 1 == list.len();
                let y = pages.y;
                let c = pages.cur();
                if !is_last {
                    stroke_line(c, MARGIN_X + 6.0, y - 2.0, MARGIN_X + 6.0, y - h + 4.0, 1.1, pal.line);
                }
                fill_circle(c, MARGIN_X + 6.0, y + 1.5, 4.0, pal.accent);
                let mut ly = y;
                if !when.is_empty() {
                    draw_text(c, F_BOLD, 7.3, MARGIN_X + 20.0, ly, pal.faint, &truncate_pt(&when, CONTENT_W - 24.0, 7.3, true, pal.mono));
                    ly -= 10.8;
                }
                for l in &t {
                    draw_text(c, F_BOLD, 9.2, MARGIN_X + 20.0, ly, pal.ink, l);
                    ly -= 12.0;
                }
                for l in &x {
                    draw_text(c, F_REG, 8.4, MARGIN_X + 20.0, ly, pal.muted, l);
                    ly -= 11.2;
                }
                pages.y -= h;
            }
            pages.y -= 8.0;
        }
        "team" => {
            let list = non_empty_items(b, &["name", "role", "text"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 72.0, pal);
            let gap = 12.0;
            for chunk in list.chunks(3) {
                let cols = chunk.len() as f32;
                let card_w = (CONTENT_W - (cols - 1.0) * gap) / cols;
                let prepared: Vec<(String, String, Vec<String>, Vec<String>)> = chunk
                    .iter()
                    .map(|it| {
                        let name = jstr(it, "name").to_string();
                        let init = initials(if name.is_empty() { "?" } else { &name });
                        let role = wrap_lines_pt(jstr(it, "role"), card_w - 18.0, 8.0, false, pal.mono, Some(2));
                        let bio = wrap_lines_pt(jstr(it, "text"), card_w - 18.0, 7.9, false, pal.mono, Some(4));
                        (name, init, role, bio)
                    })
                    .collect();
                let max_h = prepared
                    .iter()
                    .map(|(_, _, role, bio)| 58.0 + role.len() as f32 * 10.5 + bio.len() as f32 * 10.4 + 10.0)
                    .fold(74.0_f32, f32::max);
                pages.ensure(max_h + 6.0);
                let top = pages.y + 8.0;
                let c = pages.cur();
                for (j, (name, init, role, bio)) in prepared.iter().enumerate() {
                    let cx = MARGIN_X + j as f32 * (card_w + gap);
                    let mid = cx + card_w * 0.5;
                    fill_rounded_rect(c, cx, top - max_h, card_w, max_h, 9.0, pal.soft_bg);
                    fill_circle(c, mid, top - 24.0, 14.0, pal.accent_soft);
                    draw_text_center(c, F_BOLD, 9.8, mid, top - 27.5, pal.accent, init, true, pal.mono);
                    draw_text_center(c, F_BOLD, 9.0, mid, top - 49.0, pal.ink, &truncate_pt(name, card_w - 16.0, 9.0, true, pal.mono), true, pal.mono);
                    let mut ly = top - 60.5;
                    for l in role {
                        draw_text_center(c, F_REG, 8.0, mid, ly, pal.faint, l, false, pal.mono);
                        ly -= 10.5;
                    }
                    for l in bio {
                        draw_text_center(c, F_REG, 7.9, mid, ly, pal.muted, l, false, pal.mono);
                        ly -= 10.4;
                    }
                }
                pages.y -= max_h + 10.0;
            }
            pages.y -= 6.0;
        }
        "testimonials" => {
            let list = non_empty_items(b, &["quote", "name", "role"]);
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 56.0, pal);
            let gap = 12.0;
            for chunk in list.chunks(2) {
                let cols = chunk.len() as f32;
                let card_w = (CONTENT_W - (cols - 1.0) * gap) / cols;
                let prepared: Vec<(Vec<String>, String, String)> = chunk
                    .iter()
                    .map(|it| {
                        let q = wrap_lines_pt(jstr(it, "quote"), card_w - 26.0, 8.7, false, pal.mono, None);
                        (q, jstr(it, "name").to_string(), jstr(it, "role").to_string())
                    })
                    .collect();
                let max_h = prepared
                    .iter()
                    .map(|(q, _, _)| 22.0 + q.len() as f32 * 11.8 + 20.0)
                    .fold(48.0_f32, f32::max);
                pages.ensure(max_h + 6.0);
                let top = pages.y + 8.0;
                let c = pages.cur();
                for (j, (q, name, role)) in prepared.iter().enumerate() {
                    let cx = MARGIN_X + j as f32 * (card_w + gap);
                    fill_rounded_rect(c, cx, top - max_h, card_w, max_h, 9.0, pal.soft_bg);
                    fill_rect(c, cx + 6.0, top - max_h + 10.0, 2.5, max_h - 20.0, pal.accent);
                    let mut ly = top - 18.0;
                    for l in q {
                        draw_text(c, F_OBL, 8.7, cx + 16.0, ly, pal.ink, l);
                        ly -= 11.8;
                    }
                    let author = if role.is_empty() { name.clone() } else { format!("{name} · {role}") };
                    if !author.is_empty() {
                        draw_text(c, F_BOLD, 7.9, cx + 16.0, top - max_h + 11.0, pal.muted, &truncate_pt(&author, card_w - 24.0, 7.9, true, pal.mono));
                    }
                }
                pages.y -= max_h + 10.0;
            }
            pages.y -= 6.0;
        }
        "gallery" | "work" => {
            let list = if kind == "gallery" {
                non_empty_items(b, &["image", "caption"])
            } else {
                non_empty_items(b, &["image", "title", "text"])
            };
            if list.is_empty() {
                return;
            }
            pages.y -= 4.0;
            draw_block_heading(pages, title, 96.0, pal);
            let per_row = if kind == "gallery" { 3 } else { 2 };
            let gap = 12.0;
            for chunk in list.chunks(per_row) {
                let cols = chunk.len() as f32;
                let tile_w = (CONTENT_W - (cols - 1.0) * gap) / cols;
                let img_h = (tile_w * 0.68).clamp(80.0, 148.0);
                let prepared: Vec<(Option<usize>, Vec<String>, Vec<String>)> = chunk
                    .iter()
                    .map(|it| {
                        let k = bank.find(jstr(it, "image"));
                        let t = if kind == "work" { wrap_lines_pt(jstr(it, "title"), tile_w, 8.8, true, pal.mono, Some(2)) } else { Vec::new() };
                        let sub_key = if kind == "gallery" { "caption" } else { "text" };
                        let sub = wrap_lines_pt(jstr(it, sub_key), tile_w, 7.9, false, pal.mono, Some(3));
                        (k, t, sub)
                    })
                    .collect();
                let any_img = prepared.iter().any(|(k, _, _)| k.is_some());
                let media_h = if any_img { img_h + 8.0 } else { 0.0 };
                let text_h = prepared.iter().map(|(_, t, s)| t.len() as f32 * 11.5 + s.len() as f32 * 10.5).fold(0.0_f32, f32::max);
                let row_h = media_h + text_h + 10.0;
                pages.ensure(row_h);
                let top = pages.y + 8.0;
                let c = pages.cur();
                for (j, (k, t, sub)) in prepared.iter().enumerate() {
                    let gx = MARGIN_X + j as f32 * (tile_w + gap);
                    if any_img {
                        fill_rounded_rect(c, gx, top - img_h, tile_w, img_h, 8.0, pal.soft_bg);
                        if let Some(idx) = k {
                            bank.draw_fit(c, *idx, gx + 2.0, top - img_h + 2.0, tile_w - 4.0, img_h - 4.0, false);
                        }
                    }
                    let mut ly = top - media_h - 10.0;
                    for l in t {
                        draw_text(c, F_BOLD, 8.8, gx, ly, pal.ink, l);
                        ly -= 11.5;
                    }
                    for l in sub {
                        draw_text(c, F_REG, 7.9, gx, ly, pal.muted, l);
                        ly -= 10.5;
                    }
                }
                pages.y -= row_h + 6.0;
            }
            pages.y -= 6.0;
        }
        "image" => {
            let uri = jstr(b, "image");
            let cap = jstr(b, "caption");
            let img_idx = bank.find(uri);
            if img_idx.is_none() && cap.is_empty() {
                return;
            }
            pages.y -= 4.0;
            let box_h = if let Some(k) = img_idx {
                let img = &bank.items[k].1;
                fit_rect(img.w, img.h, CONTENT_W, 240.0).1.max(60.0)
            } else {
                0.0
            };
            let cap_lines = wrap_lines_pt(cap, CONTENT_W, 8.0, false, pal.mono, Some(2));
            draw_block_heading(pages, title, box_h + cap_lines.len() as f32 * 10.5 + 10.0, pal);
            let top = pages.y + 8.0;
            let c = pages.cur();
            if let Some(k) = img_idx {
                bank.draw_fit(c, k, MARGIN_X, top - box_h, CONTENT_W, box_h, false);
            }
            let mut ly = top - box_h - 12.0;
            for l in &cap_lines {
                draw_text_center(c, F_REG, 8.0, MARGIN_X + CONTENT_W * 0.5, ly, pal.muted, l, false, pal.mono);
                ly -= 10.5;
            }
            pages.y -= box_h + cap_lines.len() as f32 * 10.5 + 16.0;
        }
        _ => {}
    }
}

fn draw_client_acceptance(pages: &mut Pages, doc: &DocRecord, bank: &ImageBank, pal: &Palette) {
    if !doc.signable() {
        return;
    }
    let Some(pub_v) = doc.extra.get("pub").filter(|v| v.is_object()) else { return };
    let accepted = jstr(pub_v, "acceptedAt");
    let declined = jstr(pub_v, "declinedAt");
    let name = jstr(pub_v, "name");
    if !accepted.is_empty() {
        let sig_uri = signature_storage_uri(jstr(pub_v, "signaturePath"));
        let sig_idx = sig_uri.as_deref().and_then(|u| bank.find(u));
        let card_h = if sig_idx.is_some() { 96.0 } else { 68.0 };
        pages.ensure(card_h + 12.0);
        let top = pages.y;
        let c = pages.cur();
        fill_stroke_rounded_rect(c, MARGIN_X, top - card_h, CONTENT_W, card_h, 10.0, pal.ok_bg, pal.ok_border, 0.9);
        draw_text(c, F_BOLD, 7.6, MARGIN_X + 16.0, top - 16.0, pal.ok_fg, "ACEPTADO Y FIRMADO");
        if let Some(k) = sig_idx {
            bank.draw_fit(c, k, MARGIN_X + 16.0, top - 71.0, 220.0, 46.0, true);
        } else if !name.is_empty() {
            draw_text(c, F_OBL, 19.0, MARGIN_X + 16.0, top - 42.0, pal.ink, &truncate_pt(name, CONTENT_W - 32.0, 19.0, false, pal.mono));
        }
        let stamp = stamp_text_es(accepted);
        let sub = if name.is_empty() { stamp } else { format!("{name} · {stamp}") };
        draw_text(c, F_REG, 8.0, MARGIN_X + 16.0, top - card_h + 11.0, pal.muted, &sub);
        pages.y -= card_h + 16.0;
    } else if !declined.is_empty() {
        let reason = jstr(pub_v, "reason");
        let reason_lines = wrap_lines_pt(reason, CONTENT_W - 32.0, 8.6, false, pal.mono, Some(4));
        let card_h = 46.0 + reason_lines.len() as f32 * 11.8 + if reason_lines.is_empty() { 0.0 } else { 4.0 };
        pages.ensure(card_h + 12.0);
        let top = pages.y;
        let c = pages.cur();
        fill_stroke_rounded_rect(c, MARGIN_X, top - card_h, CONTENT_W, card_h, 10.0, pal.no_bg, pal.no_border, 0.9);
        draw_text(c, F_BOLD, 7.6, MARGIN_X + 16.0, top - 16.0, pal.no_fg, "RECHAZADO");
        let mut ly = top - 30.0;
        for l in &reason_lines {
            draw_text(c, F_REG, 8.6, MARGIN_X + 16.0, ly, pal.ink, l);
            ly -= 11.8;
        }
        let sub = format!("El {}", stamp_text_es(declined));
        draw_text(c, F_REG, 8.0, MARGIN_X + 16.0, top - card_h + 11.0, pal.muted, &sub);
        pages.y -= card_h + 16.0;
    }
}

/* ── Punto de entrada público (documentos) ────────────────────────────── */

/// Genera el PDF vectorial completo (A4: 595 x 842 pt) en memoria para un documento comercial.
pub fn render_doc_pdf_bytes(doc: &DocRecord, customer: Option<&Customer>) -> Vec<u8> {
    render_doc_pdf_bytes_branded(doc, customer, &PdfBrand::default())
}

/// Igual que [`render_doc_pdf_bytes`], con la cabecera de `brand`. El cliente sale de la copia
/// guardada en el documento (`doc.customer`) y, si no la tiene, de la ficha actual.
pub fn render_doc_pdf_bytes_branded(doc: &DocRecord, customer: Option<&Customer>, brand: &PdfBrand) -> Vec<u8> {
    render_doc_pdf_bytes_with_images(doc, customer, brand, &|_| None)
}

/// Igual que [`render_doc_pdf_bytes_branded`], incrustando las imágenes de líneas, bloques ricos,
/// logo del estudio y firma dibujada del cliente a través de `image_bytes`.
pub fn render_doc_pdf_bytes_with_images(
    doc: &DocRecord,
    customer: Option<&Customer>,
    brand: &PdfBrand,
    image_bytes: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Vec<u8> {
    // 1. Recolecta y decodifica todas las imágenes (líneas primero para mantener Im1..ImN deterministas).
    let mut reqs: Vec<(String, u32)> = Vec::new();
    for item in &doc.items {
        let u = item.image();
        if !u.is_empty() {
            reqs.push((u.to_string(), THUMB_PX));
        }
    }
    if let Some(blocks) = doc.extra.get("blocks").and_then(Value::as_array) {
        for b in blocks {
            let u = jstr(b, "image");
            if !u.is_empty() {
                reqs.push((u.to_string(), MEDIA_PX));
            }
            for it in b.get("items").and_then(Value::as_array).into_iter().flatten() {
                let iu = jstr(it, "image");
                if !iu.is_empty() {
                    reqs.push((iu.to_string(), MEDIA_PX));
                }
            }
        }
    }
    if !brand.logo_uri.trim().is_empty() && !brand.logo_uri.trim().ends_with("/favicon.svg") {
        reqs.push((brand.logo_uri.trim().to_string(), LOGO_PX));
    }
    if let Some(sig_uri) = doc.pub_signature_uri() {
        reqs.push((sig_uri, MEDIA_PX));
    }
    let bank = ImageBank::from_requests(&reqs, image_bytes);

    // 2. Estilo y paleta.
    let style_obj = doc.extra.get("style");
    let layout = style_obj.and_then(|s| s.get("layout")).and_then(Value::as_str).unwrap_or("clean");
    let font_key = style_obj.and_then(|s| s.get("font")).and_then(Value::as_str).unwrap_or("inter");
    let cover = style_obj.and_then(|s| s.get("cover")).and_then(Value::as_str).unwrap_or("none");
    let accent_key = style_obj.and_then(|s| s.get("accent")).and_then(Value::as_str).unwrap_or("ink");
    let accent_hex = accent_color(accent_key);
    let accent_rgb = (
        ((accent_hex >> 16) & 0xff) as f32 / 255.0,
        ((accent_hex >> 8) & 0xff) as f32 / 255.0,
        (accent_hex & 0xff) as f32 / 255.0,
    );
    let bold_layout = layout == "bold";
    let accent = if bold_layout && accent_key == "ink" { (0.22, 0.74, 0.97) } else { accent_rgb };
    let white = (1.0, 1.0, 1.0);
    let pal = Palette {
        dark: (0.086, 0.094, 0.106),
        accent,
        accent_soft: mix_rgb(accent, 0.13, white),
        ink: (0.086, 0.094, 0.106),
        muted: (0.408, 0.435, 0.463),
        faint: (0.604, 0.631, 0.659),
        soft_bg: (0.949, 0.961, 0.973),
        line: (0.902, 0.918, 0.933),
        white,
        ok_fg: (0.122, 0.616, 0.275),
        ok_bg: (0.953, 0.984, 0.961),
        ok_border: (0.62, 0.85, 0.69),
        no_fg: (0.878, 0.208, 0.169),
        no_bg: (0.992, 0.957, 0.953),
        no_border: (0.93, 0.69, 0.67),
        bold_layout,
        classic_layout: layout == "classic",
        mono: font_key == "mono",
    };

    let totals = doc.totals();
    let currency = if doc.currency.trim().is_empty() { "USD" } else { doc.currency.trim() };
    let doc_number = if doc.number.trim().is_empty() { "BORRADOR" } else { doc.number.trim() };
    let is_proposal = doc.doc_type == "proposal";
    let is_receipt = doc.doc_type == "receipt";
    let proposal_title = if !doc.title.trim().is_empty() {
        doc.title.trim()
    } else {
        doc.extra.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Propuesta")
    };
    let display_title = if is_proposal { proposal_title.to_string() } else { doc.type_label().to_uppercase() };

    let from = from_party(doc, brand);
    let bill = to_party(doc, customer);
    let first_name = bill
        .as_ref()
        .map(|b| b.name.split_whitespace().next().unwrap_or(""))
        .unwrap_or("")
        .to_string();
    let logo_idx = bank.find(&brand.logo_uri);
    let supply_date = doc.extra.get("supplyDate").and_then(Value::as_str).map(str::trim).unwrap_or("");

    let mut pages = Pages::new(TOP_Y);

    // 3. Portada opcional (franja superior sutil en diseño limpio/clásico).
    if !pal.bold_layout && (cover == "sky" || cover == "deep") {
        let ch = 48.0;
        let c = pages.cur();
        if cover == "deep" {
            fill_rect(c, 0.0, PAGE_H - ch, PAGE_W, ch, (0.082, 0.094, 0.11));
            fill_rect(c, 0.0, PAGE_H - ch, PAGE_W, 3.0, pal.accent);
        } else {
            fill_rect(c, 0.0, PAGE_H - ch, PAGE_W, ch, (0.812, 0.914, 0.973));
            fill_rect(c, 0.0, PAGE_H - ch, PAGE_W * 0.45, ch, (0.76, 0.90, 0.96));
            fill_rect(c, 0.0, PAGE_H - ch, PAGE_W, 2.5, (0.65, 0.85, 0.95));
        }
        pages.y -= ch + 6.0;
    }

    // 4. Encabezado + bloque de partes/fechas.
    if pal.bold_layout {
        let banner_h = 102.0;
        let top = PAGE_H;
        let c = pages.cur();
        fill_rect(c, 0.0, top - banner_h, PAGE_W, banner_h, pal.dark);
        fill_rect(c, 0.0, top - banner_h - 3.5, PAGE_W, 3.5, pal.accent);

        let mut lx = MARGIN_X;
        if let Some(k) = logo_idx {
            fill_rounded_rect(c, lx, top - 70.0, 38.0, 38.0, 8.0, pal.white);
            bank.draw_fit(c, k, lx + 3.0, top - 67.0, 32.0, 32.0, false);
            lx += 48.0;
        }
        let brand_w = 318.0 - lx;
        draw_text(c, F_BOLD, 16.5, lx, top - 44.0, pal.white, &truncate_pt(&brand.name.to_uppercase(), brand_w, 16.5, true, pal.mono));
        if !brand.tagline.is_empty() {
            draw_text(c, F_REG, 8.8, lx, top - 60.0, (0.70, 0.77, 0.85), &truncate_pt(&brand.tagline, brand_w, 8.8, false, pal.mono));
        }
        if !brand.contact.is_empty() {
            draw_text(c, F_REG, 8.0, lx, top - 74.0, (0.56, 0.64, 0.74), &truncate_pt(&brand.contact, brand_w, 8.0, false, pal.mono));
        }

        draw_text_right(c, F_BOLD, 15.0, RIGHT_X, top - 44.0, pal.accent, &doc.type_label().to_uppercase(), true, pal.mono);
        draw_text_right(c, F_BOLD, 11.0, RIGHT_X, top - 61.0, pal.white, &format!("# {doc_number}"), true, pal.mono);
        let meta_line = format!("Emisión: {}  ·  {}", fmt_date(&doc.issue_date), status_es(&doc.computed_status()));
        draw_text_right(c, F_REG, 8.4, RIGHT_X, top - 77.0, (0.76, 0.82, 0.89), &meta_line, false, pal.mono);

        pages.y = top - banner_h - 26.0;
        if is_proposal && !proposal_title.eq_ignore_ascii_case("Propuesta") {
            let tlines = wrap_lines_pt(proposal_title, CONTENT_W, 18.0, true, pal.mono, Some(3));
            let mut y = pages.y;
            let c = pages.cur();
            for l in &tlines {
                draw_text(c, F_BOLD, 18.0, MARGIN_X, y, pal.accent, l);
                y -= 22.0;
            }
            pages.y = y - 6.0;
        }
    } else {
        let header_top = pages.y + 8.0;
        let badge_sz = 44.0;
        let title_max_w = CONTENT_W - badge_sz - 20.0;
        let c = pages.cur();
        let mut hy = header_top - 12.0;
        if is_proposal {
            draw_text(c, F_BOLD, 7.8, MARGIN_X, hy, pal.faint, "PROPUESTA");
            hy -= 18.0;
            let tsize = if pal.classic_layout { 17.5 } else { 19.5 };
            let tlines = wrap_lines_pt(proposal_title, title_max_w, tsize, true, pal.mono, Some(3));
            for l in &tlines {
                draw_text(c, F_BOLD, tsize, MARGIN_X, hy, pal.accent, l);
                hy -= tsize + 3.5;
            }
            hy -= 1.0;
        } else {
            let tsize = if pal.classic_layout { 18.0 } else { 21.0 };
            draw_text(c, F_BOLD, tsize, MARGIN_X, hy - 8.0, pal.accent, &truncate_pt(&display_title, title_max_w, tsize, true, pal.mono));
            hy -= tsize + 10.0;
        }
        draw_text(c, F_BOLD, 9.8, MARGIN_X, hy, pal.faint, "#");
        draw_text(c, F_BOLD, 9.8, MARGIN_X + 9.0, hy, pal.muted, doc_number);
        let left_bottom = hy - 10.0;

        let badge_x = RIGHT_X - badge_sz;
        let badge_y = header_top - badge_sz - 2.0;
        if let Some(k) = logo_idx {
            bank.draw_fit(c, k, badge_x, badge_y, badge_sz, badge_sz, false);
        } else {
            fill_rounded_rect(c, badge_x, badge_y, badge_sz, badge_sz, 10.0, pal.dark);
            let init = initials(if from.name.is_empty() { "S" } else { &from.name });
            draw_text_center(c, F_BOLD, 14.5, badge_x + badge_sz * 0.5, badge_y + badge_sz * 0.5 - 5.0, pal.white, &init, true, pal.mono);
        }

        let rule_y = left_bottom.min(badge_y - 10.0);
        stroke_line(c, MARGIN_X, rule_y, RIGHT_X, rule_y, 0.6, pal.line);
        pages.y = rule_y - 18.0;
    }

    // 3 columnas: DE | PREPARADA PARA / FACTURAR A | FECHAS.
    let parties_y = pages.y;
    let c = pages.cur();
    let fy = draw_party_col(c, MARGIN_X, 176.0, parties_y, "DE", Some(&from), &pal);
    let to_hdr = if doc.doc_type == "invoice" {
        "FACTURAR A"
    } else if is_receipt {
        "RECIBIDO DE"
    } else {
        "PREPARADA PARA"
    };
    let cy = draw_party_col(c, MARGIN_X + 190.0, 186.0, parties_y, to_hdr, bill.as_ref(), &pal);

    let mut dy = parties_y;
    let draw_date_pair = |c: &mut Content, dy: &mut f32, lbl: &str, val: &str| {
        draw_text_right(c, F_BOLD, 7.5, RIGHT_X, *dy, pal.faint, lbl, true, pal.mono);
        draw_text_right(c, F_REG, 9.0, RIGHT_X, *dy - 12.5, pal.ink, val, false, pal.mono);
        *dy -= 29.0;
    };
    draw_date_pair(c, &mut dy, if is_receipt { "FECHA DEL PAGO" } else { "EMISIÓN" }, &fmt_date(&doc.issue_date));
    if doc.doc_type == "invoice" {
        if let Some(due) = doc.due_date.as_deref().filter(|s| !s.trim().is_empty()) {
            draw_date_pair(c, &mut dy, "VENCE", &fmt_date(due));
        }
        if !supply_date.is_empty() {
            draw_date_pair(c, &mut dy, "ENTREGA", &fmt_date(supply_date));
        }
    } else if doc.signable()
        && let Some(val) = doc.valid_until.as_deref().filter(|s| !s.trim().is_empty())
    {
        draw_date_pair(c, &mut dy, "VÁLIDA HASTA", &fmt_date(val));
    } else if is_receipt && !doc.invoice_number.trim().is_empty() {
        draw_date_pair(c, &mut dy, "FACTURA", doc.invoice_number.trim());
    }

    let p_bottom = fy.min(cy).min(dy) - 6.0;
    stroke_line(c, MARGIN_X, p_bottom, RIGHT_X, p_bottom, 0.55, pal.line);
    pages.y = p_bottom - 20.0;

    // 5. Cuerpo ordenado según bloques (propuestas) o `sectionOrder.body`.
    let doc_json = serde_json::to_value(doc).unwrap_or(Value::Null);
    let blocks = doc.extra.get("blocks").and_then(Value::as_array).cloned().unwrap_or_default();
    if is_proposal {
        let mut drew_pricing = false;
        for b in &blocks {
            if jstr(b, "kind") == "pricing" {
                let pt = jstr(b, "title");
                pages.y -= 6.0;
                if !pt.is_empty() {
                    draw_block_heading(&mut pages, pt, 58.0, &pal);
                }
                draw_items_table(&mut pages, doc, currency, &bank, &pal);
                draw_payment_and_totals(&mut pages, doc, &totals, currency, &from, &pal);
                drew_pricing = true;
            } else {
                draw_rich_block(&mut pages, b, &first_name, &bank, &pal);
            }
        }
        if !drew_pricing {
            pages.y -= 6.0;
            draw_items_table(&mut pages, doc, currency, &bank, &pal);
            draw_payment_and_totals(&mut pages, doc, &totals, currency, &from, &pal);
        }
    } else {
        for key in doc_body_order(&doc_json) {
            match key.as_str() {
                "items" => draw_items_table(&mut pages, doc, currency, &bank, &pal),
                "payment_totals" => draw_payment_and_totals(&mut pages, doc, &totals, currency, &from, &pal),
                other => {
                    if let Some(bid) = other.strip_prefix("block:")
                        && let Some(blk) = blocks.iter().find(|b| jstr(b, "id") == bid)
                    {
                        draw_rich_block(&mut pages, blk, &first_name, &bank, &pal);
                    }
                }
            }
        }
    }

    // 6. Pie del documento (`sectionOrder.footer`): notas y secciones adicionales.
    for key in doc_footer_order(&doc_json) {
        if key == "notes" && !doc.notes.trim().is_empty() {
            let filled = fill_first_name(doc.notes.trim(), &first_name);
            let lines = wrap_lines_pt(&filled, CONTENT_W, 8.7, false, pal.mono, None);
            if !lines.is_empty() {
                pages.y -= 4.0;
                pages.ensure(28.0);
                let y = pages.y;
                draw_text(pages.cur(), F_BOLD, 8.0, MARGIN_X, y, pal.faint, "NOTAS");
                pages.y -= 13.0;
                for l in lines {
                    if l.is_empty() {
                        pages.y -= 6.0;
                        continue;
                    }
                    pages.ensure(12.5);
                    let y = pages.y;
                    draw_text(pages.cur(), F_REG, 8.7, MARGIN_X, y, pal.muted, &l);
                    pages.y -= 12.0;
                }
                pages.y -= 10.0;
            }
        } else if key == "sections"
            && let Some(secs) = doc.extra.get("sections").and_then(Value::as_array)
        {
            for s in secs {
                let t = jstr(s, "title");
                let b = jstr(s, "body");
                if t.is_empty() && b.is_empty() {
                    continue;
                }
                let lines = wrap_lines_pt(b, CONTENT_W, 8.3, false, pal.mono, None);
                pages.ensure(26.0);
                if !t.is_empty() {
                    let y = pages.y;
                    draw_text(pages.cur(), F_BOLD, 7.9, MARGIN_X, y, pal.faint, &truncate_pt(&t.to_uppercase(), CONTENT_W, 7.9, true, pal.mono));
                    pages.y -= 12.5;
                }
                for l in lines {
                    if l.is_empty() {
                        pages.y -= 5.0;
                        continue;
                    }
                    pages.ensure(12.0);
                    let y = pages.y;
                    draw_text(pages.cur(), F_REG, 8.3, MARGIN_X, y, pal.muted, &l);
                    pages.y -= 11.4;
                }
                pages.y -= 10.0;
            }
        }
    }

    // 7. Aceptación / firma o rechazo del cliente.
    draw_client_acceptance(&mut pages, doc, &bank, &pal);

    // 8. Cabeceras de continuación (páginas 2..N) y pies de página con numeración.
    let total_pages = pages.bufs.len();
    let share_note = match doc.share_token_resolved() {
        Some(tok) => format!("Enlace público: https://schwarckdev.com/documento/#{tok}"),
        None => format!("{} · {}", from.name, doc.type_label()),
    };
    let cont_left = truncate_pt(&format!("{} · {display_title}", from.name), 380.0, 8.0, false, pal.mono);
    for (idx, c) in pages.bufs.iter_mut().enumerate() {
        if idx > 0 {
            draw_text(c, F_REG, 8.0, MARGIN_X, 816.0, pal.faint, &cont_left);
            draw_text_right(c, F_BOLD, 8.0, RIGHT_X, 816.0, pal.muted, &format!("# {doc_number}"), true, pal.mono);
            stroke_line(c, MARGIN_X, 809.0, RIGHT_X, 809.0, 0.5, pal.line);
        }
        stroke_line(c, MARGIN_X, FOOTER_LINE_Y, RIGHT_X, FOOTER_LINE_Y, 0.55, pal.line);
        let max_note_w = if total_pages > 1 { CONTENT_W - 88.0 } else { CONTENT_W };
        draw_text(c, F_REG, 7.8, MARGIN_X, FOOTER_TEXT_Y, pal.muted, &truncate_pt(&share_note, max_note_w, 7.8, false, pal.mono));
        if total_pages > 1 {
            draw_text_right(c, F_REG, 7.8, RIGHT_X, FOOTER_TEXT_Y, pal.faint, &format!("Página {} de {total_pages}", idx + 1), false, pal.mono);
        }
    }

    // 9. Ensamblado del documento PDF final.
    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let font_reg_id = Ref::new(3);
    let font_bold_id = Ref::new(4);
    let font_obl_id = Ref::new(5);
    let mut next_ref = 6;

    let mut image_refs: Vec<(Ref, Option<Ref>)> = Vec::new();
    for (_, img) in &bank.items {
        let id = Ref::new(next_ref);
        next_ref += 1;
        let mask = img.alpha.is_some().then(|| {
            let m = Ref::new(next_ref);
            next_ref += 1;
            m
        });
        image_refs.push((id, mask));
    }

    let mut page_ids = Vec::with_capacity(total_pages);
    let mut content_ids = Vec::with_capacity(total_pages);
    for _ in 0..total_pages {
        page_ids.push(Ref::new(next_ref));
        next_ref += 1;
        content_ids.push(Ref::new(next_ref));
        next_ref += 1;
    }

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids(page_ids.iter().copied()).count(total_pages as i32);

    for (pid, cid) in page_ids.iter().zip(&content_ids) {
        let mut page = pdf.page(*pid);
        page.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
        page.parent(page_tree_id);
        page.contents(*cid);
        let mut resources = page.resources();
        let mut fonts = resources.fonts();
        fonts.pair(F_REG, font_reg_id);
        fonts.pair(F_BOLD, font_bold_id);
        fonts.pair(F_OBL, font_obl_id);
        fonts.finish();
        if !bank.items.is_empty() {
            let mut xo = resources.x_objects();
            for (name, (id, _)) in bank.names.iter().zip(&image_refs) {
                xo.pair(Name(name), *id);
            }
            xo.finish();
        }
        resources.finish();
        page.finish();
    }

    for ((_, img), (id, mask)) in bank.items.iter().zip(&image_refs) {
        let data = miniz_oxide::deflate::compress_to_vec_zlib(&img.rgb, 6);
        let mut x = pdf.image_xobject(*id, &data);
        x.filter(Filter::FlateDecode);
        x.width(img.w as i32);
        x.height(img.h as i32);
        x.color_space().device_rgb();
        x.bits_per_component(8);
        if let Some(m) = mask {
            x.s_mask(*m);
        }
        x.finish();
        if let (Some(m), Some(alpha)) = (mask, &img.alpha) {
            let data = miniz_oxide::deflate::compress_to_vec_zlib(alpha, 6);
            let mut a = pdf.image_xobject(*m, &data);
            a.filter(Filter::FlateDecode);
            a.width(img.w as i32);
            a.height(img.h as i32);
            a.color_space().device_gray();
            a.bits_per_component(8);
            a.finish();
        }
    }

    let (base_reg, base_bold, base_obl) = if pal.mono {
        (Name(b"Courier"), Name(b"Courier-Bold"), Name(b"Courier-Oblique"))
    } else {
        (Name(b"Helvetica"), Name(b"Helvetica-Bold"), Name(b"Helvetica-Oblique"))
    };
    pdf.type1_font(font_reg_id).base_font(base_reg).encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold_id).base_font(base_bold).encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_obl_id).base_font(base_obl).encoding_predefined(Name(b"WinAnsiEncoding"));

    for (cid, content) in content_ids.into_iter().zip(pages.bufs) {
        pdf.stream(cid, &content.finish());
    }
    pdf.finish()
}

/// Escribe un PDF en `dir/{stem}.pdf`. Si el archivo está bloqueado (p. ej. abierto en un visor de
/// Windows), intenta `{stem}-2.pdf` … `{stem}-20.pdf` para que exportar nunca falle.
fn write_pdf_resilient(dir: &Path, stem: &str, bytes: &[u8]) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let primary = dir.join(format!("{stem}.pdf"));
    match std::fs::write(&primary, bytes) {
        Ok(()) => Ok(primary),
        Err(first_err) => {
            for n in 2..=20 {
                let alt = dir.join(format!("{stem}-{n}.pdf"));
                if std::fs::write(&alt, bytes).is_ok() {
                    return Ok(alt);
                }
            }
            Err(PdfError::Io(first_err))
        }
    }
}

/// Exporta el PDF vectorial a disco y devuelve la ruta generada.
pub fn export_doc_pdf_to_dir(dir: impl AsRef<Path>, doc: &DocRecord, customer: Option<&Customer>) -> Result<PathBuf> {
    export_doc_pdf_to_dir_branded(dir, doc, customer, &PdfBrand::default())
}

/// Igual que [`export_doc_pdf_to_dir`], con la cabecera de `brand`.
pub fn export_doc_pdf_to_dir_branded(
    dir: impl AsRef<Path>,
    doc: &DocRecord,
    customer: Option<&Customer>,
    brand: &PdfBrand,
) -> Result<PathBuf> {
    export_doc_pdf_to_dir_with_images(dir, doc, customer, brand, &|_| None)
}

/// Igual que [`export_doc_pdf_to_dir_branded`], con las imágenes (ver [`render_doc_pdf_bytes_with_images`]).
pub fn export_doc_pdf_to_dir_with_images(
    dir: impl AsRef<Path>,
    doc: &DocRecord,
    customer: Option<&Customer>,
    brand: &PdfBrand,
    image_bytes: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<PathBuf> {
    let raw_name = if !doc.number.is_empty() { doc.number.as_str() } else { doc.id.as_str() };
    let safe_name: String = raw_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    let stem = if safe_name.is_empty() { "documento" } else { safe_name.as_str() };
    let bytes = render_doc_pdf_bytes_with_images(doc, customer, brand, image_bytes);
    write_pdf_resilient(dir.as_ref(), stem, &bytes)
}

/* ── Estado de cuenta ─────────────────────────────────────────────────── */

/// Genera un Estado de Cuenta vectorial A4 en USD y VES (tasa BCV) para un cliente (Fase 4 — F4).
pub fn render_statement_pdf_bytes(st: &CustomerStatement) -> Vec<u8> {
    render_statement_pdf_bytes_branded(st, &PdfBrand::default())
}

/// Igual que [`render_statement_pdf_bytes`], con el nombre de `brand`.
pub fn render_statement_pdf_bytes_branded(st: &CustomerStatement, brand: &PdfBrand) -> Vec<u8> {
    let dark = (0.06, 0.08, 0.11);
    let accent = (0.22, 0.74, 0.97);
    let text_dark = (0.10, 0.13, 0.18);
    let muted = (0.40, 0.46, 0.54);
    let soft_bg = (0.95, 0.97, 0.99);
    let line = (0.85, 0.89, 0.93);
    let white = (1.0, 1.0, 1.0);

    let mut pages = Pages::new(TOP_Y);
    let c = pages.cur();
    fill_rect(c, 0.0, 742.0, PAGE_W, 100.0, dark);
    fill_rect(c, 0.0, 738.0, PAGE_W, 4.0, accent);
    draw_text(c, F_BOLD, 18.0, MARGIN_X, 800.0, white, "ESTADO DE CUENTA");
    draw_text(c, F_REG, 9.5, MARGIN_X, 782.0, (0.68, 0.76, 0.86), &truncate(&format!("{} · Resumen en USD y Bs.", brand.name), 60));
    draw_text_right(c, F_BOLD, 10.0, RIGHT_X, 800.0, accent, &format!("Fecha: {}", fmt_date(&today_iso())), true, false);
    draw_text_right(c, F_REG, 9.5, RIGHT_X, 782.0, white, &format!("Tasa BCV ref.: Bs. {:.2} / USD", st.bcv_rate), false, false);

    fill_rounded_rect(c, MARGIN_X, 656.0, CONTENT_W, 64.0, 8.0, soft_bg);
    draw_text(c, F_BOLD, 11.5, 56.0, 698.0, text_dark, &truncate(&st.customer.name, 42));
    draw_text(
        c,
        F_REG,
        9.0,
        56.0,
        682.0,
        muted,
        &truncate(
            &[st.customer.company.trim(), st.customer.tax_id.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
            52,
        ),
    );
    draw_text(
        c,
        F_REG,
        9.0,
        56.0,
        668.0,
        muted,
        &truncate(
            &[st.customer.email.trim(), st.customer.phone.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
            52,
        ),
    );

    draw_text_right(c, F_BOLD, 11.0, RIGHT_X - 12.0, 698.0, text_dark, &format!("Saldo USD: {}", money(st.total_due_usd, "USD")), true, false);
    draw_text_right(c, F_BOLD, 10.0, RIGHT_X - 12.0, 680.0, accent, &format!("Equiv. VES: {}", money(st.total_due_ves, "VES")), true, false);
    draw_text_right(
        c,
        F_REG,
        8.3,
        RIGHT_X - 12.0,
        666.0,
        muted,
        &format!("Facturado: {} · Pagado: {}", money(st.total_invoiced_usd, "USD"), money(st.total_paid_usd, "USD")),
        false,
        false,
    );

    let draw_st_hdr = |pages: &mut Pages| {
        let y = pages.y;
        let c = pages.cur();
        fill_rounded_rect(c, MARGIN_X, y - 6.0, CONTENT_W, 22.0, 5.0, dark);
        draw_text(c, F_BOLD, 8.5, 52.0, y + 1.0, white, "DOCUMENTO");
        draw_text(c, F_BOLD, 8.5, 166.0, y + 1.0, white, "EMISIÓN");
        draw_text(c, F_BOLD, 8.5, 244.0, y + 1.0, white, "ESTADO");
        draw_text_right(c, F_BOLD, 8.5, 392.0, y + 1.0, white, "TOTAL", true, false);
        draw_text_right(c, F_BOLD, 8.5, 468.0, y + 1.0, white, "PAGADO", true, false);
        draw_text_right(c, F_BOLD, 8.5, RIGHT_X - 8.0, y + 1.0, white, "SALDO", true, false);
        pages.y -= 24.0;
    };

    pages.y = 626.0;
    draw_st_hdr(&mut pages);

    for (idx, inv) in st.invoices.iter().enumerate() {
        if pages.ensure(22.0) {
            draw_st_hdr(&mut pages);
        }
        let y = pages.y;
        let c = pages.cur();
        if idx % 2 == 1 {
            fill_rect(c, MARGIN_X, y - 5.0, CONTENT_W, 20.0, soft_bg);
        }
        let t = inv.totals();
        let num = if inv.number.is_empty() { "BORRADOR" } else { inv.number.as_str() };
        let cur = if inv.currency.is_empty() { "USD" } else { inv.currency.as_str() };
        draw_text(c, F_BOLD, 8.8, 52.0, y + 1.0, text_dark, num);
        draw_text(c, F_REG, 8.8, 166.0, y + 1.0, muted, &fmt_date(&inv.issue_date));
        draw_text(c, F_REG, 8.5, 244.0, y + 1.0, muted, status_es(&inv.computed_status()));
        draw_text_right(c, F_REG, 8.8, 392.0, y + 1.0, text_dark, &money(t.total, cur), false, false);
        draw_text_right(c, F_REG, 8.8, 468.0, y + 1.0, text_dark, &money(t.paid, cur), false, false);
        draw_text_right(c, F_BOLD, 8.8, RIGHT_X - 8.0, y + 1.0, text_dark, &money(t.due, cur), true, false);
        stroke_line(c, MARGIN_X, y - 5.0, RIGHT_X, y - 5.0, 0.4, line);
        pages.y -= 20.0;
    }

    let total_pages = pages.bufs.len();
    for (idx, c) in pages.bufs.iter_mut().enumerate() {
        stroke_line(c, MARGIN_X, FOOTER_LINE_Y, RIGHT_X, FOOTER_LINE_Y, 0.6, line);
        draw_text(
            c,
            F_REG,
            7.8,
            MARGIN_X,
            FOOTER_TEXT_Y,
            muted,
            &truncate(&format!("{} · Estado de cuenta · Montos en Bs. a la tasa BCV del día", brand.name), 84),
        );
        if total_pages > 1 {
            draw_text_right(c, F_REG, 7.8, RIGHT_X, FOOTER_TEXT_Y, muted, &format!("Página {} de {total_pages}", idx + 1), false, false);
        }
    }

    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let font_reg_id = Ref::new(3);
    let font_bold_id = Ref::new(4);
    let mut next_ref = 5;
    let mut page_ids = Vec::with_capacity(total_pages);
    let mut content_ids = Vec::with_capacity(total_pages);
    for _ in 0..total_pages {
        page_ids.push(Ref::new(next_ref));
        next_ref += 1;
        content_ids.push(Ref::new(next_ref));
        next_ref += 1;
    }
    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids(page_ids.iter().copied()).count(total_pages as i32);
    for (pid, cid) in page_ids.iter().zip(&content_ids) {
        let mut page = pdf.page(*pid);
        page.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
        page.parent(page_tree_id);
        page.contents(*cid);
        let mut resources = page.resources();
        let mut fonts = resources.fonts();
        fonts.pair(F_REG, font_reg_id);
        fonts.pair(F_BOLD, font_bold_id);
        fonts.finish();
        resources.finish();
        page.finish();
    }
    pdf.type1_font(font_reg_id).base_font(Name(b"Helvetica")).encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold_id).base_font(Name(b"Helvetica-Bold")).encoding_predefined(Name(b"WinAnsiEncoding"));
    for (cid, content) in content_ids.into_iter().zip(pages.bufs) {
        pdf.stream(cid, &content.finish());
    }
    pdf.finish()
}

pub fn export_statement_pdf_to_dir(dir: impl AsRef<Path>, st: &CustomerStatement) -> Result<PathBuf> {
    export_statement_pdf_to_dir_branded(dir, st, &PdfBrand::default())
}

/// Igual que [`export_statement_pdf_to_dir`], con el nombre de `brand`.
pub fn export_statement_pdf_to_dir_branded(dir: impl AsRef<Path>, st: &CustomerStatement, brand: &PdfBrand) -> Result<PathBuf> {
    let safe_id: String = st
        .customer
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    let stem = format!("estado-cuenta-{}", if safe_id.is_empty() { "cliente" } else { safe_id.as_str() });
    write_pdf_resilient(dir.as_ref(), &stem, &render_statement_pdf_bytes_branded(st, brand))
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::finance::{DocDiscount, DocTax, DocWithholding};
    use schwarck_core::models::{DocCustomer, DocEquiv, DocPaymentRecord};
    use std::time::Instant;

    fn count(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).filter(|w| *w == needle).count()
    }

    fn contains_winansi(hay: &[u8], text: &str) -> bool {
        let needle = encode_winansi(text);
        if needle.is_empty() {
            return false;
        }
        if hay.windows(needle.len()).any(|w| w == needle.as_slice()) {
            return true;
        }
        let hex: String = needle.iter().map(|b| format!("{b:02X}")).collect();
        let hb = hex.as_bytes();
        hay.windows(hb.len()).any(|w| w == hb)
    }

    #[test]
    fn winansi_encodes_ellipsis_and_quotes() {
        assert_eq!(encode_winansi("Hola… ‘ok’ ™"), vec![b'H', b'o', b'l', b'a', 0x85, b' ', 0x91, b'o', b'k', 0x92, b' ', 0x99]);
        assert_eq!(fmt_date("2026-12-17"), "17/12/2026");
        assert_eq!(status_es("accepted"), "ACEPTADA");
    }

    #[test]
    fn the_quantity_carries_its_unit() {
        let line = |qty: f64, unit: &str| {
            let mut it = DocLineItem { qty, ..Default::default() };
            it.extra.insert("unit".into(), serde_json::json!(unit));
            qty_text(&it)
        };
        assert_eq!(line(2.0, ""), "2");
        assert_eq!(line(1.5, ""), "1,5");
        assert_eq!(line(1.0, "hora"), "1 hora");
        assert_eq!(line(2.5, "hora"), "2,5 horas");
    }

    #[test]
    fn line_images_go_into_the_pdf_as_thumbnails() {
        let mut png = Vec::new();
        let rgba = image::RgbaImage::from_fn(300, 150, |x, _| image::Rgba([200, 30, 30, if x < 150 { 255 } else { 0 }]));
        image::DynamicImage::ImageRgba8(rgba).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).expect("png");
        let mut jpg = Vec::new();
        let rgb = image::RgbImage::from_pixel(40, 80, image::Rgb([20, 120, 220]));
        image::DynamicImage::ImageRgb8(rgb).write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).expect("jpg");
        let line = |name: &str, image: &str| {
            let mut it = DocLineItem { name: name.into(), qty: 1.0, price: 10.0, ..Default::default() };
            if !image.is_empty() {
                it.extra.insert("image".into(), serde_json::json!(image));
            }
            it
        };
        let doc = DocRecord {
            id: "m_pdf_img".into(),
            doc_type: "quote".into(),
            number: "COT-2026-0001".into(),
            currency: "USD".into(),
            items: vec![
                line("Taza", "storage://negocio/photos/2026/12/a.png"),
                line("Bolsa", "storage://negocio/photos/2026/12/b.jpg"),
                line("Otra taza", "storage://negocio/photos/2026/12/a.png"),
                line("Sin foto", ""),
                line("No está en el equipo", "storage://negocio/photos/2026/12/lejos.png"),
            ],
            ..Default::default()
        };
        let loader = |uri: &str| match uri {
            "storage://negocio/photos/2026/12/a.png" => Some(png.clone()),
            "storage://negocio/photos/2026/12/b.jpg" => Some(jpg.clone()),
            _ => None,
        };
        let bytes = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &loader);
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(count(&bytes, b"/Subtype /Image"), 3);
        assert_eq!(count(&bytes, b"/SMask"), 1);
        assert!(count(&bytes, b"/Im1 Do") == 2 && count(&bytes, b"/Im2 Do") == 1);
        assert!(count(&bytes, b"/FlateDecode") >= 3);
        assert_eq!((count(&bytes, b"/Width 160"), count(&bytes, b"/Width 40"), count(&bytes, b"/Height 80")), (2, 1, 3));
        let plain = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &|_| None);
        assert_eq!(plain, render_doc_pdf_bytes_branded(&doc, None, &PdfBrand::default()));
        assert_eq!(count(&plain, b"/XObject"), 0);
        let junk = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &|_| Some(b"no soy una imagen".to_vec()));
        assert_eq!(count(&junk, b"/Subtype /Image"), 0);
        assert_eq!((fit_box(300, 150, 16.0), fit_box(40, 80, 16.0)), ((16.0, 8.0), (8.0, 16.0)));
    }

    #[test]
    fn proposal_pdf_renders_title_address_replaces_placeholder_skips_empty_and_embeds_signature() {
        let mut sig_png = Vec::new();
        let rgba = image::RgbaImage::from_fn(240, 80, |x, y| {
            if (x as i32 - y as i32 * 3).abs() < 6 { image::Rgba([22, 24, 27, 255]) } else { image::Rgba([0, 0, 0, 0]) }
        });
        image::DynamicImage::ImageRgba8(rgba).write_to(&mut std::io::Cursor::new(&mut sig_png), image::ImageFormat::Png).expect("sig");

        let mut doc = DocRecord {
            id: "m_pdf_prop".into(),
            doc_type: "proposal".into(),
            status: "accepted".into(),
            number: "PRO-2026-0091".into(),
            title: "Plan mensual de crecimiento y soporte".into(),
            currency: "EUR".into(),
            issue_date: "2026-12-17".into(),
            valid_until: Some("2027-01-01".into()),
            customer: Some(DocCustomer {
                name: "Lucía Navarro".into(),
                company: "Estudio Norte S.L.".into(),
                tax_id: "B99001122".into(),
                email: "lucia@estudionorte.example".into(),
                phone: "+34 600 000 123".into(),
                address: "Calle de la Brisa 48, Piso 4\n28001 Madrid".into(),
                ..Default::default()
            }),
            items: vec![
                DocLineItem {
                    name: "Gestión mensual".into(),
                    description: "Entregables semanales y seguimiento".into(),
                    qty: 1.0,
                    price: 1200.0,
                    ..Default::default()
                },
            ],
            equiv: Some(DocEquiv { currency: "USD".into(), rate: 1.08, ..Default::default() }),
            notes: "Facturación mensual anticipada.".into(),
            ..Default::default()
        };
        doc.extra.insert("style".into(), serde_json::json!({ "layout": "clean", "accent": "ink" }));
        doc.extra.insert("from".into(), serde_json::json!({ "name": "Schwarck Studio", "website": "schwarckdev.com", "email": "hola@schwarckdev.com" }));
        doc.extra.insert("blocks".into(), serde_json::json!([
            { "id": "b1", "kind": "intro", "title": "Introducción", "body": "Hola [nombre]:\n\nEste plan impulsa tu crecimiento." },
            { "id": "b2", "kind": "scope", "title": "Bloque vacío que no debe salir", "items": [{ "title": "", "text": "" }, { "title": "   ", "text": "" }] },
            { "id": "b3", "kind": "pricing", "title": "Inversión" }
        ]));
        doc.extra.insert("pub".into(), serde_json::json!({
            "acceptedAt": "2026-12-17T10:15:00Z",
            "name": "Lucía Navarro",
            "mode": "drawn",
            "signaturePath": "signatures/m_pdf_prop.png"
        }));
        let loader = |uri: &str| (uri == "storage://negocio/signatures/m_pdf_prop.png").then(|| sig_png.clone());
        let bytes = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &loader);
        if let Ok(out_path) = std::env::var("SCHWARCK_SAMPLE_PDF") {
            let _ = std::fs::write(out_path, &bytes);
        }
        assert!(contains_winansi(&bytes, "Plan mensual de crecimiento y soporte"));
        assert!(contains_winansi(&bytes, "Hola Lucía:"));
        assert!(!contains_winansi(&bytes, "[nombre]"));
        assert!(!contains_winansi(&bytes, "Bloque vacío"));
        assert!(contains_winansi(&bytes, "+34 600 000 123"));
        assert!(contains_winansi(&bytes, "Calle de la Brisa 48"));
        assert!(contains_winansi(&bytes, "17/12/2026"));
        assert!(contains_winansi(&bytes, "Entregables semanales"));
        assert!(contains_winansi(&bytes, "Equivale a"));
        assert!(contains_winansi(&bytes, "ACEPTADO Y FIRMADO"));
        assert_eq!(count(&bytes, b"/Im1 Do"), 1);
    }

    #[test]
    fn long_invoice_paginates_across_multiple_pages() {
        let items: Vec<DocLineItem> = (1..=32)
            .map(|i| DocLineItem {
                name: format!("Servicio número {i}"),
                description: "Descripción detallada del entregable para comprobar el salto de página.".into(),
                qty: 1.0,
                price: 50.0,
                ..Default::default()
            })
            .collect();
        let doc = DocRecord {
            id: "m_pdf_long".into(),
            doc_type: "invoice".into(),
            number: "FAC-2026-0500".into(),
            currency: "USD".into(),
            issue_date: "2026-12-17".into(),
            items,
            ..Default::default()
        };
        let bytes = render_doc_pdf_bytes(&doc, None);
        if let Ok(out_path) = std::env::var("SCHWARCK_SAMPLE_LONG_PDF") {
            let _ = std::fs::write(out_path, &bytes);
        }
        assert!(count(&bytes, b"/Count 2") == 1 || count(&bytes, b"/Count 3") == 1, "debe paginar en varias páginas");
        assert!(contains_winansi(&bytes, "Servicio número 32"), "la última línea no se trunca");
        assert!(contains_winansi(&bytes, "Página 1 de"));
        assert!(contains_winansi(&bytes, "Página 2 de"));
    }

    #[test]
    fn wrap_lines_splits_words_and_marks_the_cut() {
        let l = wrap_lines("uno dos tres cuatro cinco", 9, 5);
        assert_eq!(l, vec!["uno dos", "tres", "cuatro", "cinco"]);
        let l = wrap_lines("a\n\nb\nc\nd", 10, 3);
        assert_eq!(l.len(), 3);
        assert!(l[2].ends_with('…'));
        assert!(wrap_lines("", 10, 3).is_empty());
    }

    #[test]
    fn generates_valid_vectorial_pdf_under_50ms() {
        let doc = DocRecord {
            id: "m_pdf_test_1".into(),
            doc_type: "invoice".into(),
            status: "sent".into(),
            number: "FAC-2026-0099".into(),
            customer_id: "m_cus_1".into(),
            currency: "USD".into(),
            issue_date: "2026-12-05".into(),
            due_date: Some("2026-12-20".into()),
            notes: "Pago vía transferencia bancaria o Zelle.".into(),
            items: vec![DocLineItem {
                name: "Desarrollo App Nativa Rust + SQLite WAL".into(),
                qty: 1.0,
                price: 1000.0,
                ..Default::default()
            }],
            discount: Some(DocDiscount { kind: "percent".into(), value: 10.0, ..Default::default() }),
            tax: Some(DocTax::iva(16.0)),
            withholding: Some(DocWithholding { on: "tax".into(), rate: 75.0, ..Default::default() }),
            payments: vec![DocPaymentRecord {
                id: "pay_1".into(),
                amount: 500.0,
                date: "2026-12-05".into(),
                method: "Zelle".into(),
                note: String::new(),
                ..Default::default()
            }],
            share_token: Some("tok_demo123".into()),
            ..Default::default()
        };
        let customer = Customer {
            id: "m_cus_1".into(),
            name: "Elena Rojas".into(),
            company: "Café Ávila Roasters".into(),
            email: "elena@cafeavila.ve".into(),
            phone: "+58 412 555 0142".into(),
            tax_id: "J-40918273-1".into(),
            ..Default::default()
        };
        let mut bytes = Vec::new();
        let elapsed = (0..5)
            .map(|_| {
                let start = Instant::now();
                bytes = render_doc_pdf_bytes(&doc, Some(&customer));
                start.elapsed()
            })
            .min()
            .expect("cinco pasadas");

        assert!(bytes.starts_with(b"%PDF-1.7"), "Cabecera PDF válida");
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"), "Cierre %%EOF presente");
        assert!(bytes.len() > 1500, "Contenido vectorial real");
        assert!(elapsed.as_millis() < 50, "Generación PDF debe ser < 50 ms, tomó {:?}", elapsed);
    }

    #[test]
    fn generates_customer_statement_pdf_usd_ves() {
        let st = CustomerStatement {
            customer: Customer {
                id: "m_cus_1".into(),
                name: "Elena Rojas".into(),
                company: "Café Ávila Roasters".into(),
                email: "elena@cafeavila.ve".into(),
                phone: "+58 412 555 0142".into(),
                tax_id: "J-40918273-1".into(),
                ..Default::default()
            },
            invoices: vec![],
            total_invoiced_usd: 1044.0,
            total_paid_usd: 500.0,
            total_due_usd: 544.0,
            bcv_rate: 52.40,
            total_due_ves: 28505.60,
        };
        let bytes = render_statement_pdf_bytes(&st);
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.len() > 1000);
    }

    #[test]
    fn clean_layout_section_order_and_rich_blocks_render_valid_pdf() {
        let mut doc = DocRecord {
            id: "m_pdf_rich".into(),
            doc_type: "proposal".into(),
            status: "sent".into(),
            number: "PRO-2026-0008".into(),
            currency: "EUR".into(),
            issue_date: "2026-12-16".into(),
            valid_until: Some("2027-01-15".into()),
            notes: "Propuesta válida por 30 días.".into(),
            items: vec![DocLineItem { name: "Fase 1".into(), qty: 1.0, price: 2400.0, ..Default::default() }],
            ..Default::default()
        };
        doc.extra.insert("style".into(), serde_json::json!({ "layout": "clean", "accent": "cyan" }));
        doc.extra.insert("title".into(), serde_json::json!("Propuesta de proyecto"));
        doc.extra.insert("blocks".into(), serde_json::json!([
            schwarck_core::editor::block("numbers", serde_json::json!({})),
            schwarck_core::editor::block("gallery", serde_json::json!({})),
            schwarck_core::editor::block("pricing", serde_json::json!({})),
        ]));
        doc.extra.insert("sectionOrder".into(), serde_json::json!({ "footer": ["sections", "notes"] }));
        doc.extra.insert("sections".into(), serde_json::json!([{ "title": "Garantía", "body": "30 días de soporte." }]));
        let bytes = render_doc_pdf_bytes(&doc, None);
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"));
        assert!(bytes.len() > 1800);
    }
}
