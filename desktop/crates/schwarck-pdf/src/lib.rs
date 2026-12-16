//! `schwarck-pdf` — Motor vectorial PDF nativo para Schwarck Desktop (0 % Chromium).
//! Construido sobre `pdf-writer` (el núcleo PDF de Typst): genera Facturas, Cotizaciones,
//! Propuestas y Recibos vectoriales en < 5 ms con soporte WinAnsi para acentos en español.

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use schwarck_core::finance::{DocInput, DocTotals, doc_totals};
use schwarck_core::models::{Customer, CustomerStatement, DocRecord, today_iso};
use std::path::{Path, PathBuf};
use thiserror::Error;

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

/// Convierte UTF-8 (español: áéíóúñÁÉÍÓÚÑüÜ¡¿°$) a bytes WinAnsiEncoding (Windows-1252).
fn encode_winansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            '\u{0020}'..='\u{007E}' => c as u8,
            '\u{00A0}'..='\u{00FF}' => c as u8,
            '€' => 0x80,
            '–' => 0x96,
            '—' => 0x97,
            '•' => 0x95,
            '“' => 0x93,
            '”' => 0x94,
            '’' => 0x92,
            _ => b'?',
        })
        .collect()
}

fn draw_text(
    content: &mut Content,
    font: Name,
    size: f32,
    x: f32,
    y: f32,
    rgb: (f32, f32, f32),
    text: &str,
) {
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

fn fill_rect(content: &mut Content, x: f32, y: f32, w: f32, h: f32, rgb: (f32, f32, f32)) {
    content.save_state();
    content.set_fill_rgb(rgb.0, rgb.1, rgb.2);
    content.rect(x, y, w, h);
    content.fill_nonzero();
    content.restore_state();
}

fn stroke_line(
    content: &mut Content,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    rgb: (f32, f32, f32),
) {
    content.save_state();
    content.set_stroke_rgb(rgb.0, rgb.1, rgb.2);
    content.set_line_width(width);
    content.move_to(x1, y1);
    content.line_to(x2, y2);
    content.stroke();
    content.restore_state();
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

/// Lo que sale en la cabecera y el pie: los datos de «Mi negocio» (nombre, frase y contacto).
#[derive(Debug, Clone)]
pub struct PdfBrand {
    pub name: String,
    pub tagline: String,
    /// Una línea con web, correo, teléfono o dirección, ya unidos.
    pub contact: String,
}

impl Default for PdfBrand {
    fn default() -> Self {
        Self {
            name: "Schwarck Developer".into(),
            tagline: "Ingeniería de Software · Diseño Digital · Automatización".into(),
            contact: "schwarckdev.com · Valencia, Venezuela".into(),
        }
    }
}

/// Parte un texto en líneas de hasta `width` caracteres (por palabras, respetando los saltos)
/// y se queda con `max_lines`; la última lleva «…» si sobraba texto.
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

/* ── Imágenes de las líneas ───────────────────────────────────────────── */

/// Lado de la miniatura en la tabla (en puntos) y el tamaño máximo con que se guarda (en píxeles:
/// nítida al imprimir y ligera).
const THUMB_PT: f32 = 16.0;
const THUMB_PX: u32 = 160;

/// Una imagen lista para el PDF: píxeles RGB y, si tiene transparencia, su canal alfa.
struct PdfImage {
    w: u32,
    h: u32,
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

/// Lee un PNG, JPG, WebP o GIF y lo reduce a la miniatura; `None` si no se puede leer.
fn decode_thumb(bytes: &[u8]) -> Option<PdfImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > THUMB_PX || img.height() > THUMB_PX { img.thumbnail(THUMB_PX, THUMB_PX) } else { img };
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

/// La cantidad de una línea: «2.00», o «2 horas» si se cobra por unidad.
fn qty_text(item: &schwarck_core::models::DocLineItem) -> String {
    match item.unit_text() {
        u if u.is_empty() => format!("{:.2}", item.qty),
        u => truncate(&format!("{} {u}", schwarck_core::models::js_number(item.qty).replace('.', ",")), 11),
    }
}

/// El hueco que ocupa una imagen dentro de un cuadrado de `side` sin deformarla.
fn fit_box(w: u32, h: u32, side: f32) -> (f32, f32) {
    let (w, h) = (w as f32, h as f32);
    if w >= h { (side, side * h / w) } else { (side * w / h, side) }
}

/// Datos del cliente tal y como salen en la hoja.
struct BillTo {
    name: String,
    company: String,
    tax_id: String,
    email: String,
    phone: String,
}

/// Genera el PDF vectorial completo (A4: 595 x 842 pt) en memoria para un documento comercial.
pub fn render_doc_pdf_bytes(doc: &DocRecord, customer: Option<&Customer>) -> Vec<u8> {
    render_doc_pdf_bytes_branded(doc, customer, &PdfBrand::default())
}

/// Igual que [`render_doc_pdf_bytes`], con la cabecera de `brand`. El cliente sale de la copia
/// guardada en el documento (`doc.customer`) y, si no la tiene, de la ficha actual.
pub fn render_doc_pdf_bytes_branded(doc: &DocRecord, customer: Option<&Customer>, brand: &PdfBrand) -> Vec<u8> {
    render_doc_pdf_bytes_with_images(doc, customer, brand, &|_| None)
}

/// Igual que [`render_doc_pdf_bytes_branded`], con la imagen de cada línea en miniatura junto a su
/// concepto: `image_bytes` da los bytes del archivo de cada `image` (la copia en el equipo de su
/// `storage://…`). Lo que no da o no se puede leer sale sin imagen, como antes.
pub fn render_doc_pdf_bytes_with_images(doc: &DocRecord, customer: Option<&Customer>, brand: &PdfBrand, image_bytes: &dyn Fn(&str) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut pdf = Pdf::new();

    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let page_id = Ref::new(3);
    let font_reg_id = Ref::new(4);
    let font_bold_id = Ref::new(5);
    let content_id = Ref::new(6);

    let f_reg = Name(b"F1");
    let f_bold = Name(b"F2");

    // Recolecta miniaturas de líneas y de bloques `gallery`/`work`/`image` (una vez cada URI distinta).
    let mut thumbs: Vec<(String, PdfImage)> = Vec::new();
    let mut collect_img = |uri: &str| {
        if uri.is_empty() || thumbs.iter().any(|(u, _)| u == uri) {
            return;
        }
        if let Some(img) = image_bytes(uri).and_then(|b| decode_thumb(&b)) {
            thumbs.push((uri.to_string(), img));
        }
    };
    for item in doc.items.iter().take(16) {
        collect_img(item.image());
    }
    if let Some(blocks) = doc.extra.get("blocks").and_then(serde_json::Value::as_array) {
        for b in blocks {
            if let Some(u) = b.get("image").and_then(serde_json::Value::as_str) {
                collect_img(u);
            }
            if let Some(arr) = b.get("items").and_then(serde_json::Value::as_array) {
                for it in arr.iter().take(6) {
                    if let Some(u) = it.get("image").and_then(serde_json::Value::as_str) {
                        collect_img(u);
                    }
                }
            }
        }
    }
    let mut next_ref = 7;
    let mut image_refs: Vec<(Ref, Option<Ref>)> = Vec::new();
    for (_, img) in &thumbs {
        let id = Ref::new(next_ref);
        next_ref += 1;
        let mask = img.alpha.is_some().then(|| {
            let m = Ref::new(next_ref);
            next_ref += 1;
            m
        });
        image_refs.push((id, mask));
    }
    let image_names: Vec<Vec<u8>> = (1..=thumbs.len()).map(|n| format!("Im{n}").into_bytes()).collect();

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids([page_id]).count(1);

    let mut page = pdf.page(page_id);
    page.media_box(Rect::new(0.0, 0.0, 595.0, 842.0));
    page.parent(page_tree_id);
    page.contents(content_id);
    let mut resources = page.resources();
    let mut fonts = resources.fonts();
    fonts.pair(f_reg, font_reg_id);
    fonts.pair(f_bold, font_bold_id);
    fonts.finish();
    if !thumbs.is_empty() {
        let mut xo = resources.x_objects();
        for (name, (id, _)) in image_names.iter().zip(&image_refs) {
            xo.pair(Name(name), *id);
        }
        xo.finish();
    }
    resources.finish();
    page.finish();

    for ((_, img), (id, mask)) in thumbs.iter().zip(&image_refs) {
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

    pdf.type1_font(font_reg_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold_id)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    let mut c = Content::new();
    let totals = doc.totals();
    let currency = if doc.currency.is_empty() {
        "USD"
    } else {
        doc.currency.as_str()
    };
    let doc_number = if doc.number.is_empty() {
        "BORRADOR"
    } else {
        doc.number.as_str()
    };

    // Estilo del documento: `clean` (nuevo por defecto) o `bold` (encabezado oscuro).
    let style_obj = doc.extra.get("style");
    let layout = style_obj
        .and_then(|s| s.get("layout"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("clean");
    let accent_key = style_obj
        .and_then(|s| s.get("accent"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("ink");
    let accent_hex = schwarck_core::editor::accent_color(accent_key);
    let accent_rgb = (
        ((accent_hex >> 16) & 0xff) as f32 / 255.0,
        ((accent_hex >> 8) & 0xff) as f32 / 255.0,
        (accent_hex & 0xff) as f32 / 255.0,
    );

    // Paleta RGB normalizada (0..1)
    let dark = (0.06, 0.08, 0.11);
    let accent = if layout == "bold" && accent_key == "ink" { (0.22, 0.74, 0.97) } else { accent_rgb };
    let text_dark = (0.10, 0.13, 0.18);
    let muted = (0.40, 0.46, 0.54);
    let soft_bg = (0.95, 0.97, 0.99);
    let line = (0.85, 0.89, 0.93);
    let white = (1.0, 1.0, 1.0);

    let bill = match (doc.customer.as_ref().filter(|dc| !dc.name.trim().is_empty()), customer) {
        (Some(dc), _) => Some(BillTo { name: dc.name.clone(), company: dc.company.clone(), tax_id: dc.tax_id.clone(), email: dc.email.clone(), phone: dc.phone.clone() }),
        (None, Some(cu)) => Some(BillTo { name: cu.name.clone(), company: cu.company.clone(), tax_id: cu.tax_id.clone(), email: cu.email.clone(), phone: cu.phone.clone() }),
        (None, None) => None,
    };
    let supply_date = doc.extra.get("supplyDate").and_then(serde_json::Value::as_str).unwrap_or("").trim();

    // 1. Encabezado + Metadatos según layout (`clean` por defecto, `bold` clásico oscuro).
    let mut y: f32;
    if layout == "bold" {
        fill_rect(&mut c, 0.0, 738.0, 595.0, 104.0, dark);
        fill_rect(&mut c, 0.0, 734.0, 595.0, 4.0, accent);

        draw_text(&mut c, f_bold, 19.0, 44.0, 800.0, white, &truncate(&brand.name.to_uppercase(), 30));
        draw_text(&mut c, f_reg, 9.5, 44.0, 782.0, (0.68, 0.76, 0.86), &truncate(&brand.tagline, 62));
        draw_text(&mut c, f_reg, 8.5, 44.0, 766.0, (0.55, 0.64, 0.75), &truncate(&brand.contact, 66));

        draw_text(&mut c, f_bold, 16.0, 390.0, 800.0, accent, &doc.type_label().to_uppercase());
        draw_text(&mut c, f_bold, 12.0, 390.0, 780.0, white, doc_number);
        draw_text(
            &mut c,
            f_reg,
            9.0,
            390.0,
            762.0,
            (0.75, 0.82, 0.90),
            &format!("Emisión: {}  ·  Estado: {}", doc.issue_date, doc.computed_status().to_uppercase()),
        );

        fill_rect(&mut c, 44.0, 646.0, 507.0, 72.0, soft_bg);
        draw_text(&mut c, f_bold, 8.5, 56.0, 702.0, muted, "CLIENTE / FACTURAR A");
        if let Some(cust) = &bill {
            draw_text(&mut c, f_bold, 11.5, 56.0, 686.0, text_dark, &truncate(&cust.name, 42));
            let mut ids: Vec<String> = Vec::new();
            if !cust.company.trim().is_empty() { ids.push(cust.company.trim().to_string()); }
            if !cust.tax_id.trim().is_empty() { ids.push(cust.tax_id.trim().to_string()); }
            let contact: Vec<&str> = [cust.email.trim(), cust.phone.trim()].into_iter().filter(|x| !x.is_empty()).collect();
            let mut ly = 671.0;
            if !ids.is_empty() {
                draw_text(&mut c, f_reg, 9.5, 56.0, ly, muted, &truncate(&ids.join(" · "), 52));
                ly -= 14.0;
            }
            if !contact.is_empty() {
                draw_text(&mut c, f_reg, 9.0, 56.0, ly, muted, &truncate(&contact.join(" · "), 52));
            }
        } else {
            draw_text(&mut c, f_bold, 11.0, 56.0, 686.0, text_dark, "Sin cliente");
        }
        draw_text(&mut c, f_bold, 8.5, 390.0, 702.0, muted, "CONDICIONES");
        draw_text(&mut c, f_reg, 9.5, 390.0, 686.0, text_dark, &format!("Moneda: {currency}"));
        if let Some(due) = doc.due_date.as_deref().filter(|s| !s.is_empty()) {
            draw_text(&mut c, f_reg, 9.5, 390.0, 671.0, text_dark, &format!("Vencimiento: {due}"));
        } else if let Some(val) = doc.valid_until.as_deref().filter(|s| !s.is_empty()) {
            draw_text(&mut c, f_reg, 9.5, 390.0, 671.0, text_dark, &format!("Válida hasta: {val}"));
        }
        y = 618.0;
    } else {
        // Diseño limpio por defecto: título contenido + # número a la izquierda, insignia compacta
        // arriba a la derecha y rejilla equilibrada de 3 columnas (`DE` | `FACTURAR A` | `FECHAS`).
        let title_str = if doc.doc_type == "proposal" {
            doc.extra
                .get("title")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| doc.type_label().to_uppercase())
        } else {
            doc.type_label().to_uppercase()
        };
        draw_text(&mut c, f_bold, 21.0, 44.0, 788.0, accent, &truncate(&title_str, 34));
        draw_text(&mut c, f_bold, 10.5, 44.0, 768.0, muted, &format!("# {doc_number}"));

        // Insignia compacta de marca arriba a la derecha.
        fill_rect(&mut c, 513.0, 762.0, 38.0, 38.0, dark);
        let init = schwarck_core::editor::initials(&brand.name);
        draw_text(&mut c, f_bold, 14.0, 524.0, 776.0, white, &init);
        stroke_line(&mut c, 44.0, 748.0, 551.0, 748.0, 0.6, line);

        // 3 columnas: DE | FACTURAR A | FECHAS.
        draw_text(&mut c, f_bold, 8.0, 44.0, 730.0, muted, "DE");
        draw_text(&mut c, f_bold, 10.5, 44.0, 715.0, text_dark, &truncate(&brand.name, 30));
        let mut fy = 701.0;
        if !brand.contact.is_empty() {
            for l in wrap_lines(&brand.contact, 32, 2) {
                draw_text(&mut c, f_reg, 8.5, 44.0, fy, muted, &l);
                fy -= 12.0;
            }
        }
        if let Some(extras) = doc.extra.get("from").and_then(|v| v.get("extraFields")).and_then(serde_json::Value::as_array) {
            for ex in extras.iter().take(2) {
                let k = ex.get("label").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                let v = ex.get("value").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                if !v.is_empty() {
                    let line_txt = if k.is_empty() { v.to_string() } else { format!("{k}: {v}") };
                    draw_text(&mut c, f_reg, 8.0, 44.0, fy, muted, &truncate(&line_txt, 32));
                    fy -= 11.0;
                }
            }
        }

        let to_hdr = if doc.doc_type == "invoice" { "FACTURAR A" } else { "PREPARADA PARA" };
        draw_text(&mut c, f_bold, 8.0, 232.0, 730.0, muted, to_hdr);
        let mut cy = 715.0;
        if let Some(cust) = &bill {
            draw_text(&mut c, f_bold, 10.5, 232.0, cy, text_dark, &truncate(&cust.name, 30));
            cy -= 14.0;
            if !cust.company.trim().is_empty() {
                draw_text(&mut c, f_reg, 8.5, 232.0, cy, muted, &truncate(cust.company.trim(), 32));
                cy -= 12.0;
            }
            let meta: Vec<&str> = [cust.tax_id.trim(), cust.email.trim(), cust.phone.trim()].into_iter().filter(|x| !x.is_empty()).collect();
            for piece in meta.into_iter().take(2) {
                draw_text(&mut c, f_reg, 8.5, 232.0, cy, muted, &truncate(piece, 32));
                cy -= 12.0;
            }
        } else {
            draw_text(&mut c, f_reg, 9.5, 232.0, cy, muted, "Sin cliente");
            cy -= 14.0;
        }
        if let Some(extras) = doc.extra.get("customer").and_then(|v| v.get("extraFields")).and_then(serde_json::Value::as_array) {
            for ex in extras.iter().take(2) {
                let k = ex.get("label").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                let v = ex.get("value").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                if !v.is_empty() {
                    let line_txt = if k.is_empty() { v.to_string() } else { format!("{k}: {v}") };
                    draw_text(&mut c, f_reg, 8.0, 232.0, cy, muted, &truncate(&line_txt, 32));
                    cy -= 11.0;
                }
            }
        }

        draw_text(&mut c, f_bold, 8.0, 424.0, 730.0, muted, "EMISIÓN");
        draw_text(&mut c, f_reg, 9.5, 424.0, 716.0, text_dark, &doc.issue_date);
        let mut dy = 698.0;
        if let Some(due) = doc.due_date.as_deref().filter(|s| !s.is_empty()) {
            draw_text(&mut c, f_bold, 8.0, 424.0, dy, muted, "VENCE");
            draw_text(&mut c, f_reg, 9.5, 424.0, dy - 13.0, text_dark, due);
            dy -= 30.0;
        } else if let Some(val) = doc.valid_until.as_deref().filter(|s| !s.is_empty()) {
            draw_text(&mut c, f_bold, 8.0, 424.0, dy, muted, "VÁLIDA HASTA");
            draw_text(&mut c, f_reg, 9.5, 424.0, dy - 13.0, text_dark, val);
            dy -= 30.0;
        }
        if !supply_date.is_empty() {
            draw_text(&mut c, f_bold, 8.0, 424.0, dy, muted, "ENTREGA");
            draw_text(&mut c, f_reg, 9.5, 424.0, dy - 13.0, text_dark, supply_date);
            dy -= 26.0;
        }
        y = fy.min(cy).min(dy).min(654.0) - 14.0;
    }

    // Auxiliar para pintar bloques ricos (`numbers`, `gallery`, `intro`, `goals`, `scope`, `timeline`, `team`, `testimonials`, `work`, `text`).
    let doc_json = serde_json::to_value(doc).unwrap_or(serde_json::Value::Null);
    let blocks = doc.extra.get("blocks").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
    let draw_rich_block = |c: &mut Content, y: &mut f32, b: &serde_json::Value| {
        if *y < 140.0 {
            return;
        }
        let kind = b.get("kind").and_then(serde_json::Value::as_str).unwrap_or("");
        if kind == "pricing" {
            return;
        }
        let title = b.get("title").and_then(serde_json::Value::as_str).unwrap_or("").trim();
        if !title.is_empty() {
            draw_text(c, f_bold, 11.0, 44.0, *y, text_dark, &truncate(title, 56));
            *y -= 16.0;
        }
        let items = b.get("items").and_then(serde_json::Value::as_array);
        match kind {
            "numbers" => {
                if let Some(arr) = items {
                    let count = arr.len().min(3).max(1);
                    let card_w = (507.0 - (count as f32 - 1.0) * 10.0) / count as f32;
                    for (j, it) in arr.iter().take(3).enumerate() {
                        let cx = 44.0 + j as f32 * (card_w + 10.0);
                        fill_rect(c, cx, *y - 42.0, card_w, 48.0, soft_bg);
                        let val = it.get("value").and_then(serde_json::Value::as_str).unwrap_or("");
                        let lbl = it.get("label").and_then(serde_json::Value::as_str).unwrap_or("");
                        draw_text(c, f_bold, 15.0, cx + 10.0, *y - 14.0, accent, &truncate(val, 16));
                        draw_text(c, f_reg, 8.5, cx + 10.0, *y - 30.0, text_dark, &truncate(lbl, 22));
                    }
                    *y -= 58.0;
                }
            }
            "gallery" => {
                if let Some(arr) = items {
                    let count = arr.len().min(3).max(1);
                    let tile_w = (507.0 - (count as f32 - 1.0) * 10.0) / count as f32;
                    let tile_h = 64.0;
                    for (j, it) in arr.iter().take(3).enumerate() {
                        let gx = 44.0 + j as f32 * (tile_w + 10.0);
                        fill_rect(c, gx, *y - tile_h, tile_w, tile_h, soft_bg);
                        let uri = it.get("image").and_then(serde_json::Value::as_str).unwrap_or("");
                        if let Some(k) = thumbs.iter().position(|(u, _)| u == uri) {
                            let img = &thumbs[k].1;
                            let (bw, bh) = fit_box(img.w, img.h, tile_h.min(tile_w) - 4.0);
                            let (bx, by) = (gx + (tile_w - bw) / 2.0, *y - tile_h + (tile_h - bh) / 2.0);
                            c.save_state();
                            c.transform([bw, 0.0, 0.0, bh, bx, by]);
                            c.x_object(Name(&image_names[k]));
                            c.restore_state();
                        }
                        let cap = it.get("caption").and_then(serde_json::Value::as_str).unwrap_or("");
                        if !cap.is_empty() {
                            draw_text(c, f_reg, 8.0, gx, *y - tile_h - 11.0, muted, &truncate(cap, 24));
                        }
                    }
                    *y -= tile_h + 24.0;
                }
            }
            "intro" | "text" => {
                let body_txt = b.get("body").and_then(serde_json::Value::as_str).unwrap_or("");
                for l in wrap_lines(body_txt, 82, 5) {
                    draw_text(c, f_reg, 9.0, 44.0, *y, muted, &l);
                    *y -= 13.0;
                }
                *y -= 8.0;
            }
            _ => {
                if let Some(arr) = items {
                    for it in arr.iter().take(4) {
                        let head = it
                            .get("title")
                            .or_else(|| it.get("name"))
                            .or_else(|| it.get("quote"))
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("");
                        let sub = it
                            .get("text")
                            .or_else(|| it.get("role"))
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("");
                        let row = if sub.is_empty() { head.to_string() } else { format!("{head} — {sub}") };
                        if !row.trim().is_empty() {
                            draw_text(c, f_reg, 8.5, 50.0, *y, text_dark, &format!("• {}", truncate(&row, 76)));
                            *y -= 13.0;
                        }
                    }
                    *y -= 6.0;
                }
            }
        }
    };

    // 3. Cuerpo ordenado según `sectionOrder.body` (o orden de bloques en propuestas).
    let draw_items_table = |c: &mut Content, y: &mut f32| {
        fill_rect(c, 44.0, *y - 6.0, 507.0, 22.0, if layout == "bold" { dark } else { soft_bg });
        let hdr_col = if layout == "bold" { white } else { muted };
        draw_text(c, f_bold, 8.5, 52.0, *y + 1.0, hdr_col, "DESCRIPCIÓN");
        draw_text(c, f_bold, 8.5, 345.0, *y + 1.0, hdr_col, "CANT.");
        draw_text(c, f_bold, 8.5, 405.0, *y + 1.0, hdr_col, "PRECIO");
        draw_text(c, f_bold, 8.5, 480.0, *y + 1.0, hdr_col, "IMPORTE");
        *y -= 24.0;

        let (label_x, label_chars) = if thumbs.is_empty() { (52.0, 52) } else { (52.0 + THUMB_PT + 6.0, 48) };
        for (idx, item) in doc.items.iter().take(16).enumerate() {
            if idx % 2 == 1 {
                fill_rect(c, 44.0, *y - 5.0, 507.0, 20.0, soft_bg);
            }
            if let Some(k) = thumbs.iter().position(|(u, _)| u == item.image()) {
                let img = &thumbs[k].1;
                let (bw, bh) = fit_box(img.w, img.h, THUMB_PT);
                let (bx, by) = (52.0 + (THUMB_PT - bw) / 2.0, *y - 3.0 + (THUMB_PT - bh) / 2.0);
                c.save_state();
                c.transform([bw, 0.0, 0.0, bh, bx, by]);
                c.x_object(Name(&image_names[k]));
                c.restore_state();
            }
            let line_total = item.qty * item.price;
            draw_text(c, f_reg, 9.5, label_x, *y + 1.0, text_dark, &truncate(item.label(), label_chars));
            draw_text(c, f_reg, 9.5, 345.0, *y + 1.0, text_dark, &qty_text(item));
            draw_text(c, f_reg, 9.5, 405.0, *y + 1.0, text_dark, &format!("{:.2}", item.price));
            draw_text(c, f_bold, 9.5, 480.0, *y + 1.0, text_dark, &format!("{:.2}", line_total));
            stroke_line(c, 44.0, *y - 5.0, 551.0, *y - 5.0, 0.4, line);
            *y -= 20.0;
        }
        if doc.items.len() > 16 {
            let rest = doc.items.len() - 16;
            draw_text(c, f_reg, 8.5, 52.0, *y + 1.0, muted, &format!("… y {rest} línea{} más (el total las incluye)", if rest == 1 { "" } else { "s" }));
            *y -= 18.0;
        }
    };

    let draw_payment_and_totals = |c: &mut Content, y: &mut f32| {
        let top_y = (*y - 16.0).max(210.0);
        let mut ty = top_y;
        let tax_label = doc.tax.as_ref().map(|t| t.label().to_string()).unwrap_or_else(|| "IVA".into());
        let is_invoice = doc.doc_type == "invoice";
        let mut rows: Vec<(String, String, bool)> = vec![("Subtotal".into(), format!("{currency} {:.2}", totals.subtotal), false)];
        if totals.discount.abs() >= 0.005 {
            rows.push(("Descuento".into(), format!("-{currency} {:.2}", totals.discount), false));
            rows.push(("Base imponible".into(), format!("{currency} {:.2}", totals.base), false));
        }
        if totals.tax.abs() >= 0.005 {
            rows.push((tax_label, format!("{currency} {:.2}", totals.tax), false));
        }
        if totals.withholding.abs() >= 0.005 {
            rows.push(("Retención".into(), format!("-{currency} {:.2}", totals.withholding), false));
        }
        if totals.shipping.abs() >= 0.005 {
            rows.push(("Otros cargos".into(), format!("{currency} {:.2}", totals.shipping), false));
        }
        rows.push(("TOTAL".into(), format!("{currency} {:.2}", totals.total), true));
        if is_invoice || totals.paid.abs() >= 0.005 {
            rows.push(("Pagado".into(), format!("{currency} {:.2}", totals.paid), false));
            rows.push(("SALDO PENDIENTE".into(), format!("{currency} {:.2}", totals.due), true));
        }
        for (label, val, bold) in rows {
            let label = label.as_str();
            if label == "TOTAL" {
                fill_rect(c, 340.0, ty - 5.0, 211.0, 20.0, dark);
                draw_text(c, f_bold, 10.0, 350.0, ty + 1.0, white, label);
                draw_text(c, f_bold, 10.0, 458.0, ty + 1.0, if layout == "bold" { accent } else { white }, &val);
            } else {
                let font = if bold { f_bold } else { f_reg };
                let col = if bold { text_dark } else { muted };
                draw_text(c, font, 9.5, 350.0, ty + 1.0, col, label);
                draw_text(c, font, 9.5, 458.0, ty + 1.0, text_dark, &val);
            }
            ty -= 18.0;
        }

        // Columna izquierda: datos de pago del documento + pagos registrados.
        let mut ny = top_y;
        if let Some(pay) = doc.extra.get("payment").filter(|v| v.is_object()) {
            let pname = pay.get("name").and_then(serde_json::Value::as_str).unwrap_or("").trim();
            if !pname.is_empty() {
                draw_text(c, f_bold, 8.5, 44.0, ny + 1.0, text_dark, "DATOS DE PAGO");
                ny -= 14.0;
                draw_text(c, f_bold, 9.0, 44.0, ny + 1.0, text_dark, &truncate(pname, 40));
                ny -= 13.0;
                if let Some(fields) = pay.get("fields").and_then(serde_json::Value::as_array) {
                    for f in fields.iter().take(4) {
                        let k = f.get("label").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                        let v = f.get("value").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                        if !v.is_empty() {
                            let s = if k.is_empty() { v.to_string() } else { format!("{k}: {v}") };
                            draw_text(c, f_reg, 8.5, 44.0, ny + 1.0, muted, &truncate(&s, 46));
                            ny -= 12.0;
                        }
                    }
                }
                if let Some(link) = pay.get("link").and_then(serde_json::Value::as_str).filter(|s| !s.trim().is_empty()) {
                    draw_text(c, f_reg, 8.0, 44.0, ny + 1.0, accent, &truncate(link.trim(), 48));
                    ny -= 12.0;
                }
                ny -= 6.0;
            }
        }
        if !doc.payments.is_empty() {
            draw_text(c, f_bold, 9.0, 44.0, ny + 1.0, text_dark, "PAGOS REGISTRADOS");
            ny -= 15.0;
            for p in doc.payments.iter().take(5) {
                draw_text(
                    c,
                    f_reg,
                    8.5,
                    44.0,
                    ny + 1.0,
                    muted,
                    &format!("• {} — {currency} {:.2} ({})", p.date, p.amount, p.method),
                );
                ny -= 13.0;
            }
        }
        *y = ty.min(ny) - 10.0;
    };

    if doc.doc_type == "proposal" {
        let mut drew_pricing = false;
        for b in &blocks {
            if b.get("kind").and_then(serde_json::Value::as_str) == Some("pricing") {
                draw_items_table(&mut c, &mut y);
                draw_payment_and_totals(&mut c, &mut y);
                drew_pricing = true;
            } else {
                draw_rich_block(&mut c, &mut y, b);
            }
        }
        if !drew_pricing {
            draw_items_table(&mut c, &mut y);
            draw_payment_and_totals(&mut c, &mut y);
        }
    } else {
        for key in schwarck_core::editor::doc_body_order(&doc_json) {
            match key.as_str() {
                "items" => draw_items_table(&mut c, &mut y),
                "payment_totals" => draw_payment_and_totals(&mut c, &mut y),
                other => {
                    if let Some(bid) = other.strip_prefix("block:")
                        && let Some(blk) = blocks.iter().find(|b| b.get("id").and_then(serde_json::Value::as_str) == Some(bid))
                    {
                        draw_rich_block(&mut c, &mut y, blk);
                    }
                }
            }
        }
    }

    // 5. Pie ordenado según `sectionOrder.footer`: Notas y Secciones adicionales.
    for key in schwarck_core::editor::doc_footer_order(&doc_json) {
        if y < 90.0 {
            break;
        }
        if key == "notes" && !doc.notes.is_empty() {
            draw_text(&mut c, f_bold, 9.0, 44.0, y, text_dark, "NOTAS");
            y -= 13.0;
            for l in wrap_lines(&doc.notes, 80, 6) {
                draw_text(&mut c, f_reg, 8.5, 44.0, y, muted, &l);
                y -= 12.0;
            }
            y -= 6.0;
        } else if key == "sections"
            && let Some(secs) = doc.extra.get("sections").and_then(serde_json::Value::as_array)
        {
            for s in secs.iter().take(4) {
                if y < 86.0 {
                    break;
                }
                let t = s.get("title").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                let b = s.get("body").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                if !t.is_empty() {
                    draw_text(&mut c, f_bold, 8.5, 44.0, y, text_dark, &truncate(&t.to_uppercase(), 64));
                    y -= 12.0;
                }
                for l in wrap_lines(b, 82, 4) {
                    draw_text(&mut c, f_reg, 8.0, 44.0, y, muted, &l);
                    y -= 11.0;
                }
                y -= 6.0;
            }
        }
    }

    // 6. Pie de página
    stroke_line(&mut c, 44.0, 56.0, 551.0, 56.0, 0.6, line);
    let share_note = match doc.share_token.as_deref().filter(|s| !s.is_empty()) {
        Some(tok) => format!("Enlace público: https://schwarckdev.com/documento/#{tok}"),
        None => format!("{} · {}", brand.name, doc.type_label()),
    };
    draw_text(&mut c, f_reg, 8.0, 44.0, 40.0, muted, &share_note);

    pdf.stream(content_id, &c.finish());
    pdf.finish()
}

/// Exporta el PDF vectorial a disco y devuelve la ruta generada.
pub fn export_doc_pdf_to_dir(
    dir: impl AsRef<Path>,
    doc: &DocRecord,
    customer: Option<&Customer>,
) -> Result<PathBuf> {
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

/// Igual que [`export_doc_pdf_to_dir_branded`], con las imágenes de las líneas
/// (ver [`render_doc_pdf_bytes_with_images`]).
pub fn export_doc_pdf_to_dir_with_images(
    dir: impl AsRef<Path>,
    doc: &DocRecord,
    customer: Option<&Customer>,
    brand: &PdfBrand,
    image_bytes: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir.as_ref())?;
    let safe_name: String = if !doc.number.is_empty() {
        doc.number.clone()
    } else {
        doc.id.clone()
    }
    .chars()
    .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
    .collect();

    let path = dir.as_ref().join(format!("{safe_name}.pdf"));
    let bytes = render_doc_pdf_bytes_with_images(doc, customer, brand, image_bytes);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Genera un Estado de Cuenta vectorial A4 en USD y VES (tasa BCV) para un cliente (Fase 4 — F4).
pub fn render_statement_pdf_bytes(st: &CustomerStatement) -> Vec<u8> {
    render_statement_pdf_bytes_branded(st, &PdfBrand::default())
}

/// Igual que [`render_statement_pdf_bytes`], con el nombre de `brand`.
pub fn render_statement_pdf_bytes_branded(st: &CustomerStatement, brand: &PdfBrand) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let page_id = Ref::new(3);
    let font_reg_id = Ref::new(4);
    let font_bold_id = Ref::new(5);
    let content_id = Ref::new(6);
    let f_reg = Name(b"F1");
    let f_bold = Name(b"F2");

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids([page_id]).count(1);
    let mut page = pdf.page(page_id);
    page.media_box(Rect::new(0.0, 0.0, 595.0, 842.0));
    page.parent(page_tree_id);
    page.contents(content_id);
    let mut resources = page.resources();
    let mut fonts = resources.fonts();
    fonts.pair(f_reg, font_reg_id);
    fonts.pair(f_bold, font_bold_id);
    fonts.finish();
    resources.finish();
    page.finish();

    pdf.type1_font(font_reg_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold_id)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    let mut c = Content::new();
    let dark = (0.06, 0.08, 0.11);
    let accent = (0.22, 0.74, 0.97);
    let text_dark = (0.10, 0.13, 0.18);
    let muted = (0.40, 0.46, 0.54);
    let soft_bg = (0.95, 0.97, 0.99);
    let line = (0.85, 0.89, 0.93);
    let white = (1.0, 1.0, 1.0);

    fill_rect(&mut c, 0.0, 742.0, 595.0, 100.0, dark);
    fill_rect(&mut c, 0.0, 738.0, 595.0, 4.0, accent);
    draw_text(&mut c, f_bold, 18.0, 44.0, 800.0, white, "ESTADO DE CUENTA");
    draw_text(&mut c, f_reg, 9.5, 44.0, 782.0, (0.68, 0.76, 0.86), &truncate(&format!("{} · Resumen en USD y Bs.", brand.name), 60));
    draw_text(
        &mut c,
        f_bold,
        10.0,
        380.0,
        800.0,
        accent,
        &format!("Fecha: {}", today_iso()),
    );
    draw_text(
        &mut c,
        f_reg,
        9.5,
        380.0,
        782.0,
        white,
        &format!("Tasa BCV ref.: Bs. {:.2} / USD", st.bcv_rate),
    );

    fill_rect(&mut c, 44.0, 656.0, 507.0, 64.0, soft_bg);
    draw_text(&mut c, f_bold, 11.5, 56.0, 698.0, text_dark, &truncate(&st.customer.name, 42));
    draw_text(
        &mut c,
        f_reg,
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
        &mut c,
        f_reg,
        9.0,
        56.0,
        668.0,
        muted,
        &truncate(
            &[st.customer.email.trim(), st.customer.phone.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
            52,
        ),
    );

    draw_text(&mut c, f_bold, 11.0, 380.0, 698.0, text_dark, &format!("Saldo USD: ${:.2}", st.total_due_usd));
    draw_text(&mut c, f_bold, 10.0, 380.0, 680.0, accent, &format!("Equiv. VES: Bs. {:.2}", st.total_due_ves));
    draw_text(
        &mut c,
        f_reg,
        8.5,
        380.0,
        666.0,
        muted,
        &format!("Facturado: ${:.2} · Pagado: ${:.2}", st.total_invoiced_usd, st.total_paid_usd),
    );

    let mut y = 626.0_f32;
    fill_rect(&mut c, 44.0, y - 6.0, 507.0, 22.0, dark);
    draw_text(&mut c, f_bold, 9.0, 52.0, y + 1.0, white, "DOCUMENTO");
    draw_text(&mut c, f_bold, 9.0, 170.0, y + 1.0, white, "EMISIÓN");
    draw_text(&mut c, f_bold, 9.0, 250.0, y + 1.0, white, "ESTADO");
    draw_text(&mut c, f_bold, 9.0, 345.0, y + 1.0, white, "TOTAL");
    draw_text(&mut c, f_bold, 9.0, 420.0, y + 1.0, white, "PAGADO");
    draw_text(&mut c, f_bold, 9.0, 490.0, y + 1.0, white, "SALDO");
    y -= 24.0;

    for (idx, inv) in st.invoices.iter().take(20).enumerate() {
        if idx % 2 == 1 {
            fill_rect(&mut c, 44.0, y - 5.0, 507.0, 20.0, soft_bg);
        }
        let t = inv.totals();
        let num = if inv.number.is_empty() { "BORRADOR" } else { inv.number.as_str() };
        draw_text(&mut c, f_bold, 9.0, 52.0, y + 1.0, text_dark, num);
        draw_text(&mut c, f_reg, 9.0, 170.0, y + 1.0, muted, &inv.issue_date);
        draw_text(&mut c, f_reg, 9.0, 250.0, y + 1.0, muted, &inv.computed_status().to_uppercase());
        draw_text(&mut c, f_reg, 9.0, 345.0, y + 1.0, text_dark, &format!("${:.2}", t.total));
        draw_text(&mut c, f_reg, 9.0, 420.0, y + 1.0, text_dark, &format!("${:.2}", t.paid));
        draw_text(&mut c, f_bold, 9.0, 490.0, y + 1.0, text_dark, &format!("${:.2}", t.due));
        stroke_line(&mut c, 44.0, y - 5.0, 551.0, y - 5.0, 0.4, line);
        y -= 20.0;
    }

    stroke_line(&mut c, 44.0, 56.0, 551.0, 56.0, 0.6, line);
    draw_text(
        &mut c,
        f_reg,
        8.0,
        44.0,
        40.0,
        muted,
        &truncate(&format!("{} · Estado de cuenta · Montos en Bs. a la tasa BCV del día", brand.name), 90),
    );

    pdf.stream(content_id, &c.finish());
    pdf.finish()
}

pub fn export_statement_pdf_to_dir(dir: impl AsRef<Path>, st: &CustomerStatement) -> Result<PathBuf> {
    export_statement_pdf_to_dir_branded(dir, st, &PdfBrand::default())
}

/// Igual que [`export_statement_pdf_to_dir`], con el nombre de `brand`.
pub fn export_statement_pdf_to_dir_branded(dir: impl AsRef<Path>, st: &CustomerStatement, brand: &PdfBrand) -> Result<PathBuf> {
    std::fs::create_dir_all(dir.as_ref())?;
    let safe_id: String = st
        .customer
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    let path = dir.as_ref().join(format!("estado-cuenta-{safe_id}.pdf"));
    std::fs::write(&path, render_statement_pdf_bytes_branded(st, brand))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::finance::{DocDiscount, DocTax, DocWithholding};
    use schwarck_core::models::{DocLineItem, DocPaymentRecord};
    use std::time::Instant;

    /// Cuántas veces sale `needle` en el PDF.
    fn count(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).filter(|w| *w == needle).count()
    }

    #[test]
    fn the_quantity_carries_its_unit() {
        let line = |qty: f64, unit: &str| {
            let mut it = schwarck_core::models::DocLineItem { qty, ..Default::default() };
            it.extra.insert("unit".into(), serde_json::json!(unit));
            qty_text(&it)
        };
        assert_eq!(line(2.0, ""), "2.00");
        assert_eq!(line(1.0, "hora"), "1 hora");
        assert_eq!(line(2.5, "hora"), "2,5 horas");
    }

    #[test]
    fn line_images_go_into_the_pdf_as_thumbnails() {
        // Un PNG con transparencia (300 × 150) y un JPG (40 × 80).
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
        // Dos imágenes distintas (la repetida se reutiliza) y la máscara del PNG transparente.
        assert_eq!(count(&bytes, b"/Subtype /Image"), 3);
        assert_eq!(count(&bytes, b"/SMask"), 1);
        assert!(count(&bytes, b"/Im1 Do") == 2 && count(&bytes, b"/Im2 Do") == 1);
        assert!(count(&bytes, b"/FlateDecode") >= 3);
        // La grande se reduce a 160 px de lado (imagen y máscara: 160 × 80); la pequeña se queda igual.
        assert_eq!((count(&bytes, b"/Width 160"), count(&bytes, b"/Width 40"), count(&bytes, b"/Height 80")), (2, 1, 3));
        // Sin imágenes que leer, el PDF es el de siempre.
        let plain = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &|_| None);
        assert_eq!(plain, render_doc_pdf_bytes_branded(&doc, None, &PdfBrand::default()));
        assert_eq!(count(&plain, b"/XObject"), 0);
        // Algo que no es una imagen tampoco rompe nada.
        let junk = render_doc_pdf_bytes_with_images(&doc, None, &PdfBrand::default(), &|_| Some(b"no soy una imagen".to_vec()));
        assert_eq!(count(&junk, b"/Subtype /Image"), 0);
        assert_eq!((fit_box(300, 150, 16.0), fit_box(40, 80, 16.0)), ((16.0, 8.0), (8.0, 16.0)));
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
            items: vec![
                DocLineItem {
                    name: "Desarrollo App Nativa Rust + SQLite WAL".into(),
                    qty: 1.0,
                    price: 1000.0,
                    ..Default::default()
                },
            ],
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

        // La mejor de cinco: la primera pasada de un ejecutable recién compilado carga las páginas del
        // disco y con el equipo ocupado pasaba de 50 ms sin que el generador fuera más lento.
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
        assert!(
            elapsed.as_millis() < 50,
            "Generación PDF debe ser < 50 ms, tomó {:?}",
            elapsed
        );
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
