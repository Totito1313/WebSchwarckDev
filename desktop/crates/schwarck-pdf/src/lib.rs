//! `schwarck-pdf` — Motor de generación vectorial PDF / PNG (Typst) para documentos de Negocio.
//! Se implementará en Fase 3C (Facturas, Cotizaciones, Propuestas y Recibos < 50 ms).

use schwarck_core::finance::{DocInput, DocTotals, doc_totals};

/// Resumen previo listo para alimentar plantillas Typst en Fase 3C.
#[derive(Debug, Clone)]
pub struct PdfDocumentSummary {
    pub totals: DocTotals,
}

pub fn summarize_for_pdf(doc: &DocInput) -> PdfDocumentSummary {
    PdfDocumentSummary {
        totals: doc_totals(doc),
    }
}
