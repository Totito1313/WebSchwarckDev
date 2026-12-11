//! Lo que calcula `Inicio` de la web y no vive en otra pantalla: «Lo último que pasó»
//! (`activity()` de `src/ui/negocio/domain.js`) y `relDay`.

use crate::models::{BASE_CURRENCY, Customer, DocRecord, Expense, Lead, Vendor, add_days_iso, date_text_es, doc_counts, money};
use crate::portal::local_day;

/// Adónde lleva una fila del feed (`href` en la web).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedLink {
    Doc(String),
    Expenses,
    Customer(String),
    Lead(String),
}

/// Una fila de `activity()`: fecha (día), tipo (`in`, `doc`, `out`, `person`, `lead`, `ok`), texto y destino.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedItem {
    pub date: String,
    pub kind: &'static str,
    pub text: String,
    pub link: FeedLink,
}

fn cur(c: &str) -> &str {
    if c.is_empty() { BASE_CURRENCY } else { c }
}

/// `activity(limit)`: cobros, facturas, gastos, clientes y leads nuevos y leads ganados, del más
/// reciente al más antiguo. Las vistas y firmas de documentos públicos no se guardan en el
/// escritorio, así que no salen.
pub fn activity(docs: &[DocRecord], expenses: &[Expense], vendors: &[Vendor], customers: &[Customer], leads: &[Lead], limit: usize) -> Vec<FeedItem> {
    let mut items: Vec<FeedItem> = Vec::new();
    for d in docs {
        if d.doc_type != "invoice" {
            continue;
        }
        let who = d.customer_name(customers);
        for p in &d.payments {
            items.push(FeedItem {
                date: p.date.clone(),
                kind: "in",
                text: format!("Cobraste {} de {who}", money(p.amount, cur(&d.currency))),
                link: FeedLink::Doc(d.id.clone()),
            });
        }
        if doc_counts(d) {
            items.push(FeedItem { date: d.issue_date.clone(), kind: "doc", text: format!("Factura {} para {who}", d.number), link: FeedLink::Doc(d.id.clone()) });
        }
    }
    for e in expenses {
        let vendor = vendors.iter().find(|v| !e.vendor_id.is_empty() && v.id == e.vendor_id).map(|v| v.name.clone()).filter(|n| !n.is_empty());
        let who = vendor.or_else(|| Some(e.vendor.clone()).filter(|n| !n.is_empty())).or_else(|| Some(e.title.clone()).filter(|n| !n.is_empty()));
        let amount = money(e.amount, cur(&e.currency));
        let text = match who {
            Some(w) => format!("Gasto en {w}: {amount}"),
            None => format!("Gasto de {amount}"),
        };
        items.push(FeedItem { date: e.date.clone(), kind: "out", text, link: FeedLink::Expenses });
    }
    for c in customers {
        if !c.created_at.is_empty() {
            items.push(FeedItem { date: local_day(&c.created_at), kind: "person", text: format!("Nuevo cliente: {}", c.name), link: FeedLink::Customer(c.id.clone()) });
        }
    }
    for l in leads {
        let who = l.display_name();
        if !l.created_on.is_empty() {
            items.push(FeedItem { date: l.created_on.clone(), kind: "lead", text: format!("Nuevo lead: {who}"), link: FeedLink::Lead(l.id.clone()) });
        }
        if l.stage == "won" && !l.won_at.is_empty() {
            items.push(FeedItem { date: local_day(&l.won_at), kind: "ok", text: format!("Ganaste a {who}"), link: FeedLink::Lead(l.id.clone()) });
        }
    }
    items.retain(|i| !i.date.is_empty());
    // Como `sort` de JS (estable): a igual fecha se queda el orden en que se añadieron.
    items.sort_by(|a, b| b.date.cmp(&a.date));
    items.truncate(limit);
    items
}

/// `relDay(iso)`: «Hoy», «Ayer», «Mañana» o la fecha («3 dic 2026»).
pub fn rel_day(iso: &str, today: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    if iso == today {
        return "Hoy".into();
    }
    if iso == add_days_iso(today, -1) {
        return "Ayer".into();
    }
    if iso == add_days_iso(today, 1) {
        return "Mañana".into();
    }
    date_text_es(iso)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DocPaymentRecord;

    #[test]
    fn lo_ultimo_que_paso_como_la_web() {
        let customers = vec![Customer { id: "c1".into(), name: "Ana".into(), created_at: "2026-12-01T10:00:00Z".into(), ..Default::default() }];
        let docs = vec![
            DocRecord {
                id: "d1".into(),
                doc_type: "invoice".into(),
                status: "pending".into(),
                number: "F-7".into(),
                customer_id: "c1".into(),
                currency: "USD".into(),
                issue_date: "2026-12-02".into(),
                payments: vec![DocPaymentRecord { id: "p1".into(), amount: 50.0, date: "2026-12-05".into(), ..Default::default() }],
                ..Default::default()
            },
            DocRecord { id: "d2".into(), doc_type: "invoice".into(), status: "draft".into(), issue_date: "2026-12-09".into(), ..Default::default() },
        ];
        let expenses = vec![Expense { id: "e1".into(), title: "Hosting".into(), amount: 12.0, currency: "USD".into(), date: "2026-12-04".into(), ..Default::default() }];
        let leads = vec![Lead { id: "l1".into(), name: "".into(), company: "Acme".into(), created_on: "2026-12-03".into(), ..Default::default() }];
        let feed = activity(&docs, &expenses, &[], &customers, &leads, 8);
        let texts: Vec<&str> = feed.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts[0], "Cobraste $50,00 de Ana");
        assert!(texts.contains(&"Gasto en Hosting: $12,00"));
        assert!(texts.contains(&"Nuevo lead: Acme"));
        assert!(texts.contains(&"Factura F-7 para Ana"));
        // El borrador no cuenta.
        assert_eq!(feed.iter().filter(|i| i.kind == "doc").count(), 1);
        assert_eq!(feed.last().unwrap().kind, "person");
        assert_eq!(rel_day("2026-12-11", "2026-12-11"), "Hoy");
        assert_eq!(rel_day("2026-12-10", "2026-12-11"), "Ayer");
        assert_eq!(rel_day("2026-12-12", "2026-12-11"), "Mañana");
    }
}
