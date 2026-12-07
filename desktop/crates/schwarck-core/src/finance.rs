//! Dominio financiero canónico de Schwarck Negocio.
//! Espejo exacto de `mobile/src/lib/negocio-calc.ts` y `scripts/verify-domain-fixtures.mjs`.
//! Validado automáticamente contra `shared/domain-fixtures/finance.json` con tolerancia `0.00`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocItem {
    #[serde(default)]
    pub qty: f64,
    #[serde(default)]
    pub price: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocDiscount {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub value: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocTax {
    #[serde(default)]
    pub rate: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl DocTax {
    /// `taxOf(settings)` con la tasa dada: «IVA».
    pub fn iva(rate: f64) -> Self {
        let mut extra = serde_json::Map::new();
        extra.insert("label".into(), serde_json::Value::String("IVA".into()));
        Self { rate, extra }
    }

    /// El nombre del impuesto (`tax.label`), «IVA» si no lo tiene.
    pub fn label(&self) -> &str {
        self.extra.get("label").and_then(|v| v.as_str()).map(str::trim).filter(|x| !x.is_empty()).unwrap_or("IVA")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocWithholding {
    #[serde(default)]
    pub on: String,
    #[serde(default)]
    pub rate: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocShipping {
    #[serde(default)]
    pub amount: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocPayment {
    #[serde(default)]
    pub amount: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocInput {
    #[serde(rename = "type", default)]
    pub doc_type: String,
    #[serde(default)]
    pub status: String,
    #[serde(rename = "dueDate", default)]
    pub due_date: Option<String>,
    #[serde(rename = "validUntil", default)]
    pub valid_until: Option<String>,
    #[serde(default)]
    pub items: Vec<DocItem>,
    #[serde(default)]
    pub discount: Option<DocDiscount>,
    #[serde(default)]
    pub tax: Option<DocTax>,
    #[serde(default)]
    pub withholding: Option<DocWithholding>,
    #[serde(default)]
    pub shipping: Option<DocShipping>,
    #[serde(default)]
    pub payments: Vec<DocPayment>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocPub {
    #[serde(rename = "acceptedAt", default)]
    pub accepted_at: Option<String>,
    #[serde(rename = "declinedAt", default)]
    pub declined_at: Option<String>,
    #[serde(rename = "viewedAt", default)]
    pub viewed_at: Option<String>,
    #[serde(default)]
    pub views: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocTotals {
    pub subtotal: f64,
    pub discount: f64,
    pub base: f64,
    pub tax: f64,
    pub withholding: f64,
    pub shipping: f64,
    pub total: f64,
    pub paid: f64,
    pub due: f64,
}

/// Redondeo a 2 decimales idéntico a `Math.round(n * 100) / 100` en JS/TS.
pub fn round2(n: f64) -> f64 {
    if !n.is_finite() {
        return 0.0;
    }
    let v = (n * 100.0).round() / 100.0;
    if v == 0.0 { 0.0 } else { v }
}

fn currency_strength(code: &str) -> u8 {
    match code {
        "EUR" => 4,
        "USD" => 3,
        "USDT" => 2,
        "VES" => 1,
        _ => 0,
    }
}

/// Convierte un monto entre monedas usando la tasa de la moneda más fuerte hacia la más débil.
pub fn convert(amount: f64, from: &str, to: &str, rate: f64) -> Option<f64> {
    if from == to {
        return Some(amount);
    }
    if !(rate > 0.0 && rate.is_finite()) {
        return None;
    }
    if currency_strength(from) >= currency_strength(to) {
        Some(amount * rate)
    } else {
        Some(amount / rate)
    }
}

/// Calcula subtotal, descuento, base imponible, IVA, retención, envío, total, pagado y pendiente.
pub fn doc_totals(doc: &DocInput) -> DocTotals {
    let raw_subtotal: f64 = doc.items.iter().map(|it| it.qty * it.price).sum();
    let subtotal = round2(raw_subtotal);

    let discount = match &doc.discount {
        Some(d) if d.kind == "amount" => round2(d.value),
        Some(d) => round2((subtotal * d.value) / 100.0),
        None => 0.0,
    };

    let base = round2(subtotal - discount);

    let tax = match &doc.tax {
        Some(t) => round2((base * t.rate) / 100.0),
        None => 0.0,
    };

    let withholding = match &doc.withholding {
        Some(w) => {
            let subject = if w.on == "tax" { tax } else { base };
            round2((subject * w.rate) / 100.0)
        }
        None => 0.0,
    };

    let shipping = match &doc.shipping {
        Some(s) => round2(s.amount),
        None => 0.0,
    };

    let total = round2(base + tax - withholding + shipping);
    let paid = round2(doc.payments.iter().map(|p| p.amount).sum());
    let due = round2((total - paid).max(0.0));

    DocTotals {
        subtotal,
        discount,
        base,
        tax,
        withholding,
        shipping,
        total,
        paid,
        due,
    }
}

/// Calcula el estado derivado de un documento comercial en la fecha `today` (`YYYY-MM-DD`).
pub fn doc_status(doc: &DocInput, today: &str, pub_info: Option<&DocPub>) -> String {
    if doc.doc_type == "receipt" {
        return "issued".to_string();
    }
    if doc.doc_type == "quote" || doc.doc_type == "proposal" {
        if let Some(p) = pub_info {
            if p.accepted_at.as_deref().is_some_and(|s| !s.is_empty()) {
                return "accepted".to_string();
            }
            if p.declined_at.as_deref().is_some_and(|s| !s.is_empty()) {
                return "declined".to_string();
            }
        }
        if matches!(doc.status.as_str(), "draft" | "void" | "accepted" | "declined") {
            return doc.status.clone();
        }
        if let Some(valid_until) = doc.valid_until.as_deref()
            && !valid_until.is_empty()
            && valid_until < today
        {
            return "expired".to_string();
        }
        let viewed = pub_info
            .and_then(|p| p.viewed_at.as_deref())
            .is_some_and(|s| !s.is_empty())
            || doc.status == "viewed";
        return if viewed {
            "viewed".to_string()
        } else {
            "sent".to_string()
        };
    }

    if doc.status == "draft" || doc.status == "void" {
        return doc.status.clone();
    }
    let t = doc_totals(doc);
    if t.total > 0.0 && t.paid >= t.total - 0.005 {
        return "paid".to_string();
    }
    if let Some(due_date) = doc.due_date.as_deref()
        && !due_date.is_empty()
        && due_date < today
    {
        return "overdue".to_string();
    }
    if t.paid > 0.0 {
        "partial".to_string()
    } else {
        "pending".to_string()
    }
}

/// Parsea montos en formato venezolano (`1.234,56`), US (`1,234.56`) o con símbolos (`$ 2.500,00`).
pub fn parse_amount(text: &str) -> f64 {
    let raw: String = text
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        .collect();
    if raw.is_empty() {
        return 0.0;
    }
    let last_comma = raw.rfind(',');
    let last_dot = raw.rfind('.');

    let normalized = match (last_comma, last_dot) {
        (Some(c), Some(d)) if c > d => raw.replace('.', "").replace(',', "."),
        (Some(_), None) => raw.replace(',', "."),
        (None, Some(d)) => {
            let decimals = raw.len() - d - 1;
            let dot_count = raw.matches('.').count();
            if decimals == 3 && dot_count == 1 {
                raw.replace('.', "")
            } else {
                raw
            }
        }
        (Some(_), Some(_)) => raw.replace(',', ""),
        (None, None) => raw,
    };

    match normalized.parse::<f64>() {
        Ok(n) if n.is_finite() => n,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct FinanceFixtures {
        #[serde(rename = "docTotals")]
        doc_totals: Vec<DocTotalsCase>,
        convert: Vec<ConvertCase>,
        #[serde(rename = "docStatus")]
        doc_status: Vec<DocStatusCase>,
        #[serde(rename = "parseAmount")]
        parse_amount: Vec<ParseAmountCase>,
    }

    #[derive(Deserialize)]
    struct DocTotalsCase {
        name: String,
        doc: DocInput,
        expected: DocTotals,
    }

    #[derive(Deserialize)]
    struct ConvertCase {
        name: String,
        amount: f64,
        from: String,
        to: String,
        rate: f64,
        expected: Option<f64>,
    }

    #[derive(Deserialize)]
    struct DocStatusCase {
        name: String,
        today: String,
        doc: DocInput,
        #[serde(rename = "pub")]
        pub_info: Option<DocPub>,
        expected: String,
    }

    #[derive(Deserialize)]
    struct ParseAmountCase {
        input: String,
        expected: f64,
    }

    #[derive(Deserialize)]
    struct SyncContract {
        #[serde(rename = "cursorColumn")]
        cursor_column: String,
        #[serde(rename = "tombstoneColumn")]
        tombstone_column: String,
        tables: SyncTables,
    }

    #[derive(Deserialize)]
    struct SyncTables {
        crm: Vec<serde_json::Value>,
        portal: Vec<serde_json::Value>,
    }

    #[test]
    fn shared_domain_fixtures_and_sync_contract_match_ts_exactly() {
        let contract_raw = include_str!("../../../../shared/sync-contract.json");
        let contract: SyncContract =
            serde_json::from_str(contract_raw).expect("sync-contract.json válido");
        assert_eq!(contract.cursor_column, "server_updated_at");
        assert_eq!(contract.tombstone_column, "deleted_at");
        assert!(contract.tables.crm.len() >= 19);
        assert!(contract.tables.portal.len() >= 17);

        let fixtures_raw = include_str!("../../../../shared/domain-fixtures/finance.json");
        let fixtures: FinanceFixtures =
            serde_json::from_str(fixtures_raw).expect("finance.json válido");

        let mut passed = 1usize;

        for c in &fixtures.doc_totals {
            let got = doc_totals(&c.doc);
            assert_eq!(got, c.expected, "docTotals falló en: {}", c.name);
            passed += 1;
        }

        for c in &fixtures.convert {
            let got = convert(c.amount, &c.from, &c.to, c.rate);
            match (got, c.expected) {
                (None, None) => {}
                (Some(g), Some(e)) => assert_eq!(
                    round2(g),
                    round2(e),
                    "convert falló en: {}",
                    c.name
                ),
                _ => panic!("convert mismatch en {}: got={got:?}, exp={:?}", c.name, c.expected),
            }
            passed += 1;
        }

        for c in &fixtures.doc_status {
            let got = doc_status(&c.doc, &c.today, c.pub_info.as_ref());
            assert_eq!(got, c.expected, "docStatus falló en: {}", c.name);
            passed += 1;
        }

        for c in &fixtures.parse_amount {
            let got = parse_amount(&c.input);
            assert_eq!(got, c.expected, "parseAmount falló en: {:?}", c.input);
            passed += 1;
        }

        assert_eq!(passed, 28, "Se esperaban 28 checks canónicos");
    }
}
