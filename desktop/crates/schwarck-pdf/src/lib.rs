//! `schwarck-pdf` — Motor vectorial PDF nativo para Schwarck Desktop (0 % Chromium).
//! Construido sobre `pdf-writer` (el núcleo PDF de Typst): genera Facturas, Cotizaciones,
//! Propuestas y Recibos vectoriales en < 5 ms con soporte WinAnsi para acentos en español.

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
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

/// Genera el PDF vectorial completo (A4: 595 x 842 pt) en memoria para un documento comercial.
pub fn render_doc_pdf_bytes(doc: &DocRecord, customer: Option<&Customer>) -> Vec<u8> {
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

    // Paleta RGB normalizada (0..1)
    let dark = (0.06, 0.08, 0.11);
    let accent = (0.22, 0.74, 0.97);
    let text_dark = (0.10, 0.13, 0.18);
    let muted = (0.40, 0.46, 0.54);
    let soft_bg = (0.95, 0.97, 0.99);
    let line = (0.85, 0.89, 0.93);
    let white = (1.0, 1.0, 1.0);

    // 1. Encabezado oscuro corporativo
    fill_rect(&mut c, 0.0, 738.0, 595.0, 104.0, dark);
    fill_rect(&mut c, 0.0, 734.0, 595.0, 4.0, accent);

    draw_text(&mut c, f_bold, 19.0, 44.0, 800.0, white, "SCHWARCK DEVELOPER");
    draw_text(
        &mut c,
        f_reg,
        9.5,
        44.0,
        782.0,
        (0.68, 0.76, 0.86),
        "Ingeniería de Software · Diseño Digital · Automatización",
    );
    draw_text(
        &mut c,
        f_reg,
        8.5,
        44.0,
        766.0,
        (0.55, 0.64, 0.75),
        "schwarckdev.com · Valencia, Venezuela",
    );

    draw_text(
        &mut c,
        f_bold,
        16.0,
        390.0,
        800.0,
        accent,
        &doc.type_label().to_uppercase(),
    );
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

    // 2. Bloque Cliente y Metadatos
    fill_rect(&mut c, 44.0, 646.0, 507.0, 72.0, soft_bg);
    draw_text(&mut c, f_bold, 8.5, 56.0, 702.0, muted, "CLIENTE / FACTURAR A");
    if let Some(cust) = customer {
        draw_text(&mut c, f_bold, 11.5, 56.0, 686.0, text_dark, &truncate(&cust.name, 42));
        draw_text(
            &mut c,
            f_reg,
            9.5,
            56.0,
            671.0,
            muted,
            &truncate(&format!("{} · RIF: {}", cust.company, cust.tax_id), 52),
        );
        draw_text(
            &mut c,
            f_reg,
            9.0,
            56.0,
            657.0,
            muted,
            &truncate(&format!("{} · {}", cust.email, cust.phone), 52),
        );
    } else {
        draw_text(&mut c, f_bold, 11.0, 56.0, 686.0, text_dark, "Cliente general");
        draw_text(&mut c, f_reg, 9.0, 56.0, 670.0, muted, &format!("ID: {}", doc.customer_id));
    }

    draw_text(&mut c, f_bold, 8.5, 390.0, 702.0, muted, "CONDICIONES");
    draw_text(&mut c, f_reg, 9.5, 390.0, 686.0, text_dark, &format!("Moneda: {currency}"));
    if let Some(due) = doc.due_date.as_deref().filter(|s| !s.is_empty()) {
        draw_text(&mut c, f_reg, 9.5, 390.0, 671.0, text_dark, &format!("Vencimiento: {due}"));
    } else if let Some(val) = doc.valid_until.as_deref().filter(|s| !s.is_empty()) {
        draw_text(&mut c, f_reg, 9.5, 390.0, 671.0, text_dark, &format!("Válida hasta: {val}"));
    }

    // 3. Tabla de ítems
    let mut y = 618.0_f32;
    fill_rect(&mut c, 44.0, y - 6.0, 507.0, 22.0, dark);
    draw_text(&mut c, f_bold, 9.0, 52.0, y + 1.0, white, "DESCRIPCIÓN");
    draw_text(&mut c, f_bold, 9.0, 345.0, y + 1.0, white, "CANT.");
    draw_text(&mut c, f_bold, 9.0, 405.0, y + 1.0, white, "PRECIO");
    draw_text(&mut c, f_bold, 9.0, 480.0, y + 1.0, white, "IMPORTE");
    y -= 24.0;

    for (idx, item) in doc.items.iter().take(16).enumerate() {
        if idx % 2 == 1 {
            fill_rect(&mut c, 44.0, y - 5.0, 507.0, 20.0, soft_bg);
        }
        let line_total = item.qty * item.price;
        draw_text(&mut c, f_reg, 9.5, 52.0, y + 1.0, text_dark, &truncate(item.label(), 52));
        draw_text(&mut c, f_reg, 9.5, 345.0, y + 1.0, text_dark, &format!("{:.2}", item.qty));
        draw_text(&mut c, f_reg, 9.5, 405.0, y + 1.0, text_dark, &format!("{:.2}", item.price));
        draw_text(&mut c, f_bold, 9.5, 480.0, y + 1.0, text_dark, &format!("{:.2}", line_total));
        stroke_line(&mut c, 44.0, y - 5.0, 551.0, y - 5.0, 0.4, line);
        y -= 20.0;
    }

    // 4. Bloque de totales financieros (paridad 0.00 con schwarck-core)
    let mut ty = (y - 16.0).max(210.0);
    let rows: Vec<(&str, String, bool)> = vec![
        ("Subtotal", format!("{currency} {:.2}", totals.subtotal), false),
        ("Descuento", format!("-{currency} {:.2}", totals.discount), false),
        ("Base imponible", format!("{currency} {:.2}", totals.base), false),
        ("Impuesto (IVA)", format!("{currency} {:.2}", totals.tax), false),
        ("Retención", format!("-{currency} {:.2}", totals.withholding), false),
        ("TOTAL", format!("{currency} {:.2}", totals.total), true),
        ("Pagado", format!("{currency} {:.2}", totals.paid), false),
        ("SALDO PENDIENTE", format!("{currency} {:.2}", totals.due), true),
    ];

    for (label, val, bold) in rows {
        if label == "TOTAL" {
            fill_rect(&mut c, 340.0, ty - 5.0, 211.0, 20.0, dark);
            draw_text(&mut c, f_bold, 10.0, 350.0, ty + 1.0, white, label);
            draw_text(&mut c, f_bold, 10.0, 458.0, ty + 1.0, accent, &val);
        } else {
            let font = if bold { f_bold } else { f_reg };
            let col = if bold { text_dark } else { muted };
            draw_text(&mut c, font, 9.5, 350.0, ty + 1.0, col, label);
            draw_text(&mut c, font, 9.5, 458.0, ty + 1.0, text_dark, &val);
        }
        ty -= 18.0;
    }

    // 5. Notas y pagos registrados (columna izquierda)
    let mut ny = (y - 16.0).max(210.0);
    if !doc.payments.is_empty() {
        draw_text(&mut c, f_bold, 9.0, 44.0, ny + 1.0, text_dark, "PAGOS REGISTRADOS");
        ny -= 15.0;
        for p in doc.payments.iter().take(5) {
            draw_text(
                &mut c,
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
    if !doc.notes.is_empty() {
        ny -= 8.0;
        draw_text(&mut c, f_bold, 9.0, 44.0, ny + 1.0, text_dark, "NOTAS");
        ny -= 14.0;
        draw_text(&mut c, f_reg, 8.5, 44.0, ny + 1.0, muted, &truncate(&doc.notes, 56));
    }

    // 6. Pie de página
    stroke_line(&mut c, 44.0, 56.0, 551.0, 56.0, 0.6, line);
    let share_note = match doc.share_token.as_deref().filter(|s| !s.is_empty()) {
        Some(tok) => format!("Enlace público: https://schwarckdev.com/documento/#{tok}"),
        None => "Documento generado de forma nativa por Schwarck Desktop (Rust PDF Vectorial)".to_string(),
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
    let bytes = render_doc_pdf_bytes(doc, customer);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Genera un Estado de Cuenta vectorial A4 en USD y VES (tasa BCV) para un cliente (Fase 4 — F4).
pub fn render_statement_pdf_bytes(st: &CustomerStatement) -> Vec<u8> {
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
    draw_text(&mut c, f_reg, 9.5, 44.0, 782.0, (0.68, 0.76, 0.86), "Schwarck Developer · Resumen Financiero USD / VES");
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
        &truncate(&format!("{} · RIF: {}", st.customer.company, st.customer.tax_id), 52),
    );
    draw_text(
        &mut c,
        f_reg,
        9.0,
        56.0,
        668.0,
        muted,
        &truncate(&format!("{} · {}", st.customer.email, st.customer.phone), 52),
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
        "Estado de cuenta generado nativamente por Schwarck Desktop · Referencia BCV.",
    );

    pdf.stream(content_id, &c.finish());
    pdf.finish()
}

pub fn export_statement_pdf_to_dir(dir: impl AsRef<Path>, st: &CustomerStatement) -> Result<PathBuf> {
    std::fs::create_dir_all(dir.as_ref())?;
    let safe_id: String = st
        .customer
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    let path = dir.as_ref().join(format!("estado-cuenta-{safe_id}.pdf"));
    std::fs::write(&path, render_statement_pdf_bytes(st))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::finance::{DocDiscount, DocTax, DocWithholding};
    use schwarck_core::models::{DocLineItem, DocPaymentRecord};
    use std::time::Instant;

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

        let start = Instant::now();
        let bytes = render_doc_pdf_bytes(&doc, Some(&customer));
        let elapsed = start.elapsed();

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
}
