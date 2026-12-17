//! El documento tal como lo edita la web: el `doc` mutable de `src/ui/negocio/editor/Editor.jsx`
//! y `Hoja.jsx`, con `newDoc`, `snapshot*`, `taxOf`, `METHODS` y `safeLink` de `negocio-core.js`,
//! `ACCENTS` de `negocio-sheet.js` y los bloques y plantillas de `negocio-propuesta.js`.
//!
//! El editor trabaja sobre el JSON entero del documento (no sobre `DocRecord`) para no perder nada
//! de lo que la hoja web guarda: `from`, `style`, `payment`, `sections`, `blocks`, `signature`…
//! `DocRecord` lo conserva todo en `extra`, así que ir y volver es exacto.

use crate::Result;
use crate::db::LocalDb;
use crate::models::{Customer, DocRecord, PayTemplate, add_days_iso, gen_crm_id, now_iso, today_iso};
use serde_json::{Map, Value, json};

/// Los ajustes del negocio (`state.settings`).
pub type Settings = Map<String, Value>;

/// `uid()`: un id nuevo para líneas, secciones, bloques y documentos.
pub fn uid() -> String {
    gen_crm_id("ng")
}

fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// `x || ''` de JS sobre un valor suelto: texto tal cual, número como texto, lo demás vacío.
pub fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(true)) => "true".into(),
        _ => String::new(),
    }
}

/// `Number(x)` de JS (texto numérico incluido); `None` si no es un número.
pub fn number_of(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(Value::Null) => Some(0.0),
        _ => None,
    }
    .filter(|n| n.is_finite())
}

/// `Number(x) || fallback`.
fn number_or(v: Option<&Value>, fallback: f64) -> f64 {
    number_of(v).filter(|n| *n != 0.0).unwrap_or(fallback)
}

/// `DEFAULT_STYLE`: «clean» es el diseño limpio por defecto (cabecera contenida + logo compacto);
/// «bold» (titular grande) y «classic» siguen disponibles en Personalizar.
pub fn default_style() -> Map<String, Value> {
    obj(json!({ "layout": "clean", "font": "inter", "accent": "ink", "cover": "none", "logoSize": 44 }))
}

/// `DEFAULT_SETTINGS` de `negocio-core.js:32`: lo que la web da por hecho si el negocio no lo cambió.
pub fn default_settings() -> Settings {
    obj(json!({
        "name": "Schwarck Developer",
        "taxId": "",
        "email": "",
        "phone": "",
        "address": "",
        "website": "schwarckdev.com",
        "logo": "/favicon.svg",
        "signature": "",
        "currency": "USD",
        "dueDays": 15,
        "quoteDays": 15,
        "notes": "Gracias por tu confianza.",
        "terms": "",
        "hourlyRate": 0,
    }))
}

/// `state.settings = { ...DEFAULT_SETTINGS, ...data.settings, style: { ...DEFAULT_STYLE, ...data.settings?.style } }`.
pub fn effective_settings(stored: &Settings) -> Settings {
    let mut s = default_settings();
    for (k, v) in stored {
        s.insert(k.clone(), v.clone());
    }
    let mut style = default_style();
    if let Some(Value::Object(st)) = stored.get("style") {
        for (k, v) in st {
            style.insert(k.clone(), v.clone());
        }
    }
    s.insert("style".into(), Value::Object(style));
    s
}

/// `ACCENTS` de `negocio-sheet.js:10` con sus nombres de `Paneles.jsx:15`.
pub const ACCENTS: &[(&str, &str, u32)] = &[
    ("ink", "Tinta", 0x16181b),
    ("cyan", "Cian", 0x0096b0),
    ("blue", "Azul", 0x0071bc),
    ("green", "Verde", 0x1f9d46),
    ("violet", "Violeta", 0x7c4dc9),
    ("orange", "Naranja", 0xe0620c),
];

/// `#rrggbb` → color; `None` si no tiene esa forma exacta.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) { u32::from_str_radix(h, 16).ok() } else { None }
}

/// `accentColor(key)`: uno de los de siempre, uno de la marca (`#rrggbb`) o tinta.
pub fn accent_color(key: &str) -> u32 {
    ACCENTS.iter().find(|a| a.0 == key).map(|a| a.2).or_else(|| parse_hex(key)).unwrap_or(0x16181b)
}

/// `METHODS` de `negocio-core.js:500` ampliado con los métodos globales del selector de pago.
pub const METHODS: &[(&str, &str, &[&str])] = &[
    ("transfer", "Transferencia bancaria", &["Banco", "Titular", "RIF / NIF", "Cuenta / IBAN"]),
    ("pagomovil", "Pago Móvil", &["Banco", "Cédula o RIF", "Teléfono"]),
    ("stripe", "Stripe", &["Enlace o cuenta"]),
    ("card", "Tarjeta de crédito", &["Pasarela", "Instrucciones"]),
    ("paypal", "PayPal", &["Correo"]),
    ("zelle", "Zelle", &["Titular", "Correo o teléfono"]),
    ("binance", "Binance Pay", &["Pay ID", "Usuario o correo"]),
    ("usdt", "USDT en red", &["Red", "Dirección"]),
    ("crypto", "Criptomonedas", &["Moneda / Red", "Dirección"]),
    ("wise", "Wise", &["Titular", "Correo", "IBAN o cuenta"]),
    ("revolut", "Revolut", &["Titular", "Revtag o IBAN"]),
    ("cash", "Efectivo", &[]),
    ("check", "Cheque", &["A nombre de", "Instrucciones"]),
    ("other", "Otro", &["Detalle"]),
];

/// Color de insignia de marca para cada método de cobro en el menú desplegable.
pub fn method_accent_hex(m: &str) -> u32 {
    match m {
        "transfer" => 0xf59e0b,
        "stripe" => 0x635bff,
        "card" => 0x8b5cf6,
        "paypal" => 0x0070ba,
        "cash" => 0x10b981,
        "check" => 0x64748b,
        "crypto" | "binance" => 0xf7931a,
        "usdt" => 0x26a17b,
        "wise" => 0x9fe870,
        "revolut" => 0x191c1f,
        "zelle" => 0x6d1ed4,
        "pagomovil" => 0x06b6d4,
        _ => 0x52525b,
    }
}

/// Crea un objeto `payment` listo para la hoja a partir de una clave de `METHODS`.
pub fn payment_from_method(method: &str) -> Value {
    let (key, label, fields) = METHODS
        .iter()
        .copied()
        .find(|x| x.0 == method)
        .unwrap_or(("other", "Otro", &["Detalle"][..]));
    let list: Vec<Value> = fields.iter().map(|f| json!({ "label": f, "value": "" })).collect();
    json!({
        "templateId": "",
        "method": key,
        "name": label,
        "fields": list,
        "link": "",
    })
}

/// `methodLabel(m)`.
pub fn method_label(m: &str) -> &'static str {
    METHODS.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or("Otro")
}

/// `SECTION_TITLES` de `Hoja.jsx:46`.
pub const SECTION_TITLES: &[&str] = &["Términos y condiciones", "Garantía", "Información legal", "Política de devoluciones", "Confidencialidad"];
/// `RATE_SOURCES` de `Hoja.jsx:47`.
pub const RATE_SOURCES: &[&str] = &["BCV", "Paralelo", "Binance P2P", "Acordada"];
/// `CURRENCY_CODES` en el orden de `CURRENCIES`.
pub const CURRENCY_CODES: &[&str] = &["USD", "EUR", "USDT", "VES"];

/// `STRENGTH` / `strongest(a, b)`: las tasas se escriben desde la moneda más fuerte.
pub fn strongest<'a>(a: &'a str, b: &'a str) -> &'a str {
    let s = |c: &str| match c {
        "EUR" => 4,
        "USD" => 3,
        "USDT" => 2,
        "VES" => 1,
        _ => 0,
    };
    if s(a) >= s(b) { a } else { b }
}

/// `unitName(code)`: «Bs» para los bolívares.
pub fn unit_name(code: &str) -> &str {
    if code == "VES" { "Bs" } else { code }
}

/// `safeLink(text)`: solo enlaces `http(s)://` (nunca `javascript:`); vacío si no vale.
pub fn safe_link(text: &str) -> String {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return String::new();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || t.contains(char::is_whitespace) { String::new() } else { t.to_string() }
}

/// `initials(name)` de `Hoja.jsx:56`: dos iniciales en mayúscula (o «?»).
pub fn initials(name: &str) -> String {
    let src = if name.is_empty() { "?" } else { name };
    let s: String = src.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    s.to_uppercase()
}

fn grouped(int: &str) -> String {
    let mut out = String::with_capacity(int.len() + int.len() / 3);
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

fn es_number(v: f64, decimals: usize, trim: bool) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = if trim { frac.trim_end_matches('0') } else { frac };
    let neg = v < 0.0 && (int.bytes().any(|b| b != b'0') || frac.bytes().any(|b| b != b'0'));
    let mut out = if neg { format!("-{}", grouped(int)) } else { grouped(int) };
    if !frac.is_empty() {
        out.push(',');
        out.push_str(frac);
    }
    out
}

/// `amountText(v)` (`nf2`, `es-VE`): dos decimales y siempre con miles, «1.450,00».
pub fn amount_text(v: f64) -> String {
    es_number(v, 2, false)
}

/// `numText(v)` (`nfFree`, `es-VE`): hasta cuatro decimales y siempre con miles, «1.234,5».
pub fn num_text(v: f64) -> String {
    es_number(v, 4, true)
}

/// `parseNum(text)` de `negocio-core.js:298`: «1.234,56», «1234,56», «1234.56», «26.500» → número
/// (0 si no lo es).
pub fn parse_num(text: &str) -> f64 {
    let mut s: String = text.trim().chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-')).collect();
    if s.is_empty() || s == "-" {
        return 0.0;
    }
    let comma = s.rfind(',').map_or(-1, |i| i as i64);
    let dot = s.rfind('.').map_or(-1, |i| i as i64);
    let thousands = |s: &str| {
        let body = s.strip_prefix('-').unwrap_or(s);
        body.split_once('.').is_some_and(|(a, b)| (1..=3).contains(&a.len()) && b.len() == 3 && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()))
    };
    if comma > dot {
        s = s.replace('.', "").replacen(',', ".", 1);
    } else if comma >= 0 {
        s = s.replace(',', "");
    } else if s.matches('.').count() > 1 || thousands(&s) {
        s = s.replace('.', "");
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.0)
}

/// `snapshotCustomer(c)`.
pub fn snapshot_customer(c: Option<&Customer>) -> Value {
    match c {
        None => json!({ "name": "", "company": "", "email": "", "phone": "", "address": "", "taxId": "", "website": "" }),
        Some(c) => {
            let mut address = c.address.clone();
            if !c.country.trim().is_empty() && !address.to_lowercase().contains(&c.country.trim().to_lowercase()) {
                if !address.trim().is_empty() {
                    address.push_str(", ");
                }
                address.push_str(c.country.trim());
            }
            json!({
                "name": c.name, "company": c.company, "email": c.email, "phone": c.phone,
                "address": address, "taxId": c.tax_id, "website": c.website,
            })
        }
    }
}

/// `snapshotBusiness(s)`.
pub fn snapshot_business(s: &Settings) -> Value {
    let f = |k: &str| text_of(s.get(k));
    json!({
        "name": f("name"), "taxId": f("taxId"), "email": f("email"), "phone": f("phone"),
        "address": f("address"), "website": f("website"), "signature": f("signature"),
    })
}

/// `snapshotPayment(t)`: la forma de cobro copiada en la hoja (`null` sin plantilla).
pub fn snapshot_payment(t: Option<&PayTemplate>) -> Value {
    let Some(t) = t else { return Value::Null };
    let name = if t.name.is_empty() { method_label(&t.method).to_string() } else { t.name.clone() };
    json!({ "templateId": t.id, "method": t.method, "name": name, "fields": t.fields.clone(), "link": t.link })
}

/// `taxOf(s)`: el impuesto de Mi negocio › Facturación («IVA» 16 % si no se cambió).
pub fn tax_of(s: &Settings) -> Value {
    let label = text_of(s.get("taxLabel"));
    let label = if label.trim().is_empty() { "IVA".to_string() } else { label.trim().to_string() };
    let rate = match s.get("taxRate") {
        None | Some(Value::Null) => 16.0,
        v => number_of(v).unwrap_or(16.0),
    };
    json!({ "label": label, "rate": rate })
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
        _ => false,
    }
}

/// `isSignable(doc)`: cotizaciones y propuestas.
pub fn is_signable(doc: &Value) -> bool {
    matches!(doc.get("type").and_then(Value::as_str), Some("quote" | "proposal"))
}

fn line(name: &str, description: &str) -> Value {
    json!({ "id": uid(), "name": name, "description": description, "qty": 1, "price": 0 })
}

/// `newDoc(type, customer)` de `negocio-core.js:467`.
pub fn new_doc(kind: &str, customer: Option<&Customer>, s: &Settings, templates: &[PayTemplate]) -> Value {
    let today = today_iso();
    let template = templates.iter().find(|t| t.is_default).or_else(|| templates.first());
    let currency = customer
        .map(|c| c.currency.clone())
        .filter(|c| !c.is_empty())
        .or_else(|| Some(text_of(s.get("currency"))).filter(|c| !c.is_empty()))
        .unwrap_or_else(|| "USD".into());
    let tax = if truthy(s.get("autoTax")) && (kind == "invoice" || kind == "quote") { tax_of(s) } else { Value::Null };
    let terms = text_of(s.get("terms"));
    let sections = if terms.is_empty() {
        json!([])
    } else {
        json!([{ "id": uid(), "title": "Términos y condiciones", "body": terms }])
    };
    let mut style = default_style();
    if let Some(Value::Object(st)) = s.get("style") {
        for (k, v) in st {
            style.insert(k.clone(), v.clone());
        }
    }
    let is_clean = style.get("layout").and_then(Value::as_str).is_none_or(|l| l.is_empty() || l == "clean");
    if kind == "proposal" && !is_clean && style.get("cover").and_then(Value::as_str).unwrap_or("none") == "none" {
        style.insert("cover".into(), json!("sky"));
    }
    json!({
        "id": uid(),
        "type": kind,
        "status": "draft",
        "number": "",
        "issueDate": today,
        "dueDate": if kind == "invoice" { add_days_iso(&today, number_or(s.get("dueDays"), 15.0) as i64) } else { String::new() },
        "validUntil": if kind == "quote" || kind == "proposal" { add_days_iso(&today, number_or(s.get("quoteDays"), 15.0) as i64) } else { String::new() },
        "currency": currency,
        "equiv": null,
        "customerId": customer.map(|c| c.id.clone()).unwrap_or_default(),
        "customer": snapshot_customer(customer),
        "from": snapshot_business(s),
        "items": [line("", "")],
        "discount": null,
        "tax": tax,
        "withholding": null,
        "shipping": null,
        "payment": snapshot_payment(template),
        "notes": text_of(s.get("notes")),
        "sections": sections,
        "payments": [],
        "signature": true,
        "style": style,
    })
}

fn ensure<'a>(doc: &'a mut Map<String, Value>, key: &str, make: impl FnOnce() -> Value) -> &'a mut Value {
    let missing = !truthy(doc.get(key));
    if missing {
        doc.insert(key.into(), make());
    }
    doc.get_mut(key).expect("insertado arriba")
}

/// `normalize(doc)` de `Editor.jsx:71`: un documento incompleto (importado o viejo) se abre igual.
pub fn normalize(doc: &mut Value, s: &Settings) {
    let Some(d) = doc.as_object_mut() else { return };
    let mut style = default_style();
    if let Some(Value::Object(st)) = d.get("style") {
        for (k, v) in st {
            style.insert(k.clone(), v.clone());
        }
    }
    d.insert("style".into(), Value::Object(style));
    ensure(d, "from", || snapshot_business(s));
    ensure(d, "customer", || snapshot_customer(None));
    for key in ["items", "payments", "sections"] {
        if !d.get(key).is_some_and(Value::is_array) {
            d.insert(key.into(), json!([]));
        }
    }
    if d.get("type").and_then(Value::as_str) == Some("proposal") && !d.get("blocks").is_some_and(Value::is_array) {
        d.insert("blocks".into(), json!([]));
    }
}

/// `changeCurrency(doc, code)`: la equivalencia a esa misma moneda deja de tener sentido.
pub fn change_currency(doc: &mut Value, code: &str) {
    doc["currency"] = json!(code);
    if doc.get("equiv").and_then(|e| e.get("currency")).and_then(Value::as_str) == Some(code) {
        doc["equiv"] = Value::Null;
    }
}

/// Reemplaza el marcador `[nombre]` en `blocks[*].body` y `notes` por el primer nombre del cliente.
pub fn substitute_customer_name(doc: &mut Value) {
    let full = doc.pointer("/customer/name").and_then(Value::as_str).unwrap_or_default().trim();
    let Some(first) = full.split_whitespace().next().filter(|s| !s.is_empty()) else { return };
    let first = first.to_string();
    let replace = |s: &str| -> Option<String> {
        if s.contains("[nombre]") {
            Some(s.replace("[nombre]", &first))
        } else {
            None
        }
    };
    if let Some(blocks) = doc.get_mut("blocks").and_then(Value::as_array_mut) {
        for b in blocks {
            if let Some(body) = b.get("body").and_then(Value::as_str).and_then(replace) {
                b["body"] = Value::String(body);
            }
        }
    }
    if let Some(notes) = doc.get("notes").and_then(Value::as_str).and_then(replace) {
        doc["notes"] = Value::String(notes);
    }
}

/// `setCustomer(doc, c)`: copia sus datos, moneda (si aún no hay precios) e impuesto por defecto.
pub fn set_customer(doc: &mut Value, c: &Customer) {
    doc["customerId"] = json!(c.id);
    doc["customer"] = snapshot_customer(Some(c));
    substitute_customer_name(doc);
    let untouched = doc
        .get("items")
        .and_then(Value::as_array)
        .is_none_or(|items| items.iter().all(|i| !truthy(i.get("price")) || number_of(i.get("price")) == Some(0.0)));
    let cur = doc.get("currency").and_then(Value::as_str).unwrap_or_default().to_string();
    if untouched && !c.currency.is_empty() && c.currency != cur {
        change_currency(doc, &c.currency);
    }
    if doc.get("tax").is_none_or(Value::is_null)
        && let Some(rate) = c.default_tax_rate.filter(|r| *r > 0.0 && r.is_finite())
    {
        doc["tax"] = json!({ "label": "IVA", "rate": rate });
    }
}

/// `changeType(type)` de `Editor.jsx:299`: factura ↔ cotización.
pub fn change_type(doc: &mut Value, kind: &str, s: &Settings) {
    doc["type"] = json!(kind);
    let base = Some(text_of(doc.get("issueDate"))).filter(|d| !d.is_empty()).unwrap_or_else(today_iso);
    if kind == "invoice" && !truthy(doc.get("dueDate")) {
        doc["dueDate"] = json!(add_days_iso(&base, number_or(s.get("dueDays"), 15.0) as i64));
    }
    if kind == "quote" && !truthy(doc.get("validUntil")) {
        doc["validUntil"] = json!(add_days_iso(&base, number_or(s.get("quoteDays"), 15.0) as i64));
    }
    let status = text_of(doc.get("status"));
    if !matches!(status.as_str(), "draft" | "void" | "sent") {
        doc["status"] = json!("sent");
    }
}

/// `duplicate(doc)` de `Editor.jsx:96`: borrador nuevo con fechas de hoy, sin pagos ni enlace.
pub fn duplicate(doc: &Value, s: &Settings) -> Value {
    let mut copy = doc.clone();
    let today = today_iso();
    if let Some(e) = copy.get_mut("equiv").filter(|e| e.is_object()) {
        let date = Some(text_of(doc["equiv"].get("date"))).filter(|d| !d.is_empty()).unwrap_or_else(|| text_of(doc.get("issueDate")));
        e["date"] = json!(date);
    }
    for (k, v) in [
        ("id", json!(uid())),
        ("number", json!("")),
        ("status", json!("draft")),
        ("issueDate", json!(today)),
        ("payments", json!([])),
        ("invoiceId", json!("")),
        ("fromQuoteId", json!("")),
        ("fromQuote", json!("")),
        ("share", Value::Null),
    ] {
        copy[k] = v;
    }
    if let Some(m) = copy.as_object_mut() {
        m.remove("createdAt");
        m.remove("updatedAt");
        // El enlace que el escritorio guardaba aparte tampoco pasa a la copia.
        m.remove("shareToken");
        m.remove("sentAt");
    }
    let kind = text_of(copy.get("type"));
    if kind == "invoice" {
        copy["dueDate"] = json!(add_days_iso(&today, number_or(s.get("dueDays"), 15.0) as i64));
    }
    if is_signable(&copy) {
        copy["validUntil"] = json!(add_days_iso(&today, number_or(s.get("quoteDays"), 15.0) as i64));
    }
    if let Some(items) = copy.get_mut("items").and_then(Value::as_array_mut) {
        for it in items {
            it["id"] = json!(uid());
        }
    }
    copy
}

/// Suma meses a una fecha `AAAA-MM-DD`; el día se queda en el último del mes si no existe (31 → 30).
pub fn add_months_iso(iso: &str, months: i32) -> String {
    use chrono::{Datelike, NaiveDate};
    let Ok(d) = NaiveDate::parse_from_str(iso.get(..10).unwrap_or(iso), "%Y-%m-%d") else {
        return iso.to_string();
    };
    let total = d.year() * 12 + d.month0() as i32 + months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    (1..=d.day())
        .rev()
        .find_map(|day| NaiveDate::from_ymd_opt(y, m, day))
        .map(|n| n.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| iso.to_string())
}

const MONTH_NAMES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

/// Cambia cada mes escrito con todas sus letras por el siguiente («Mantenimiento de noviembre» →
/// «… de diciembre»), con la mayúscula que tenía. «diciembre 2026» pasa a «enero 2027».
pub fn next_month_words(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphabetic() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_alphanumeric() {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        let Some(k) = MONTH_NAMES.iter().position(|m| *m == word.to_lowercase()) else {
            out.push_str(&word);
            continue;
        };
        let next = MONTH_NAMES[(k + 1) % 12];
        if word.chars().all(|c| c.is_uppercase()) {
            out.push_str(&next.to_uppercase());
        } else if word.chars().next().is_some_and(char::is_uppercase) {
            out.extend(next.chars().next().map(|c| c.to_ascii_uppercase()));
            out.push_str(&next[1..]);
        } else {
            out.push_str(next);
        }
        // «diciembre 2026» / «diciembre de 2026» → el año siguiente.
        if k == 11 {
            let rest: String = chars[i..].iter().collect();
            let gap = if rest.starts_with(" de ") { 4 } else if rest.starts_with(' ') { 1 } else { 0 };
            let year: String = rest.chars().skip(gap).take_while(char::is_ascii_digit).collect();
            if gap > 0 && year.len() == 4 {
                if let Ok(y) = year.parse::<i32>() {
                    out.push_str(&rest[..gap]);
                    out.push_str(&(y + 1).to_string());
                    i += gap + 4;
                }
            }
        }
    }
    out
}

/// «Repetir el mes que viene»: la misma factura como borrador nuevo, con fecha y vencimiento un mes
/// después de la original y los meses escritos en las líneas y las notas pasados al siguiente.
pub fn repeat_next_month(doc: &Value, s: &Settings) -> Value {
    let mut copy = duplicate(doc, s);
    let issue = Some(text_of(doc.get("issueDate"))).filter(|d| !d.is_empty()).unwrap_or_else(today_iso);
    let new_issue = add_months_iso(&issue, 1);
    copy["issueDate"] = json!(new_issue);
    if text_of(copy.get("type")) == "invoice" {
        let due = text_of(doc.get("dueDate"));
        copy["dueDate"] = json!(if due.is_empty() {
            add_days_iso(&new_issue, number_or(s.get("dueDays"), 15.0) as i64)
        } else {
            add_months_iso(&due, 1)
        });
    }
    for key in ["notes", "title", "subject"] {
        if let Some(t) = copy.get(key).and_then(Value::as_str).map(next_month_words) {
            copy[key] = json!(t);
        }
    }
    if let Some(items) = copy.get_mut("items").and_then(Value::as_array_mut) {
        for it in items {
            for key in ["name", "description"] {
                if let Some(t) = it.get(key).and_then(Value::as_str).map(next_month_words) {
                    it[key] = json!(t);
                }
            }
        }
    }
    copy
}

/* ── Propuestas: bloques y plantillas (`negocio-propuesta.js`) ─────────── */

/// `BLOCKS`: tipo y nombre, en el orden del panel «Bloques» y el menú «Añadir bloque».
pub const BLOCK_KINDS: &[(&str, &str)] = &[
    ("numbers", "Cifras clave"),
    ("team", "Equipo"),
    ("testimonials", "Testimonios"),
    ("gallery", "Galería"),
    ("goals", "Objetivos"),
    ("timeline", "Calendario"),
    ("scope", "Alcance"),
    ("intro", "Introducción"),
    ("text", "Contenido"),
    ("work", "Trabajos"),
    ("image", "Imagen"),
    ("pricing", "Precio"),
];

/// El nombre de un tipo de bloque (`BLOCKS[kind].label`).
pub fn block_label(kind: &str) -> &'static str {
    BLOCK_KINDS.iter().find(|b| b.0 == kind).map(|b| b.1).unwrap_or("Bloque")
}

/// `ITEM_FIELDS[kind]`: los campos vacíos de un elemento nuevo de cada bloque con lista.
pub fn item_fields(kind: &str) -> Value {
    match kind {
        "numbers" => json!({ "value": "", "label": "", "note": "" }),
        "gallery" => json!({ "image": "", "caption": "" }),
        "goals" | "scope" => json!({ "title": "", "text": "" }),
        "timeline" => json!({ "when": "", "title": "", "text": "" }),
        "team" => json!({ "name": "", "role": "", "text": "" }),
        "testimonials" => json!({ "quote": "", "name": "", "role": "" }),
        "work" => json!({ "title": "", "text": "", "image": "" }),
        _ => json!({}),
    }
}

fn item(mut fields: Value) -> Value {
    if let Some(m) = fields.as_object_mut() {
        let mut out = Map::new();
        out.insert("id".into(), json!(uid()));
        out.append(m);
        return Value::Object(out);
    }
    json!({ "id": uid() })
}

/// `block(kind, over)`: un bloque nuevo con lo de `BLOCKS[kind].make()` y lo que se le pase.
pub fn block(kind: &str, over: Value) -> Value {
    let made = match kind {
        "numbers" => json!({
            "title": "Cifras clave",
            "items": [
                item(json!({ "value": "99 %", "label": "Disponibilidad", "note": "" })),
                item(json!({ "value": "4 sem", "label": "Entrega estimada", "note": "" })),
                item(json!({ "value": "30 días", "label": "Soporte incluido", "note": "" })),
            ]
        }),
        "gallery" => json!({
            "title": "Galería",
            "items": [
                item(json!({ "image": "", "caption": "" })),
                item(json!({ "image": "", "caption": "" })),
                item(json!({ "image": "", "caption": "" })),
            ]
        }),
        "intro" => json!({ "title": "Introducción", "body": "" }),
        "goals" => json!({ "title": "Objetivos", "items": [item(json!({ "title": "", "text": "" }))] }),
        "scope" => json!({ "title": "Qué incluye", "items": [item(json!({ "title": "", "text": "" }))] }),
        "timeline" => json!({ "title": "Calendario", "items": [item(json!({ "when": "Semana 1", "title": "", "text": "" }))] }),
        "team" => json!({ "title": "Quién lo hace", "items": [item(json!({ "name": "", "role": "", "text": "" }))] }),
        "testimonials" => json!({ "title": "Lo que dicen", "items": [item(json!({ "quote": "", "name": "", "role": "" }))] }),
        "work" => json!({ "title": "Trabajos anteriores", "items": [item(json!({ "title": "", "text": "", "image": "" }))] }),
        "image" => json!({ "title": "", "image": "", "caption": "" }),
        "pricing" => json!({ "title": "Inversión" }),
        _ => json!({ "title": "Contenido", "body": "" }),
    };
    let mut out = Map::new();
    out.insert("id".into(), json!(uid()));
    out.insert("kind".into(), json!(kind));
    for (k, v) in obj(made) {
        out.insert(k, v);
    }
    for (k, v) in obj(over) {
        out.insert(k, v);
    }
    Value::Object(out)
}

/// El «Cuándo» de un elemento nuevo del calendario (`Hoja.jsx:914`): «Semana N+1» tras «Semana N».
pub fn next_timeline_when(items: &[Value]) -> String {
    if let Some(last) = items.last() {
        let when = text_of(last.get("when"));
        let mut parts = when.split_whitespace();
        if let (Some(w), Some(n), None) = (parts.next(), parts.next(), parts.next())
            && w.eq_ignore_ascii_case("semana")
            && let Ok(k) = n.parse::<u64>()
        {
            return format!("Semana {}", k + 1);
        }
    }
    format!("Semana {}", items.len() + 1)
}

fn pairs(list: &[(&str, &str)]) -> Value {
    Value::Array(list.iter().map(|(t, x)| item(json!({ "title": t, "text": x }))).collect())
}

fn steps(list: &[(&str, &str, &str)]) -> Value {
    Value::Array(list.iter().map(|(w, t, x)| item(json!({ "when": w, "title": t, "text": x }))).collect())
}

/// Una plantilla de `PROPOSAL_TEMPLATES`: clave, etiqueta, título de la hoja y las líneas de precio.
pub type ProposalTemplate = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

/// Una plantilla visual de la biblioteca de documentos (propuestas, cotizaciones y facturas).
#[derive(Debug, Clone, Copy)]
pub struct DocTemplateMeta {
    pub key: &'static str,
    /// `proposal`, `quote`, `invoice`.
    pub doc_type: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub title: &'static str,
    pub notes: &'static str,
    pub lines: &'static [(&'static str, &'static str)],
}

pub const DOC_TEMPLATES: &[DocTemplateMeta] = &[
    DocTemplateMeta {
        key: "quick",
        doc_type: "proposal",
        category: "General",
        label: "Propuesta rápida",
        description: "Una propuesta concisa y flexible para trabajos directos y aprobación ágil.",
        title: "Propuesta de trabajo",
        notes: "Válida por 15 días. Responde desde el enlace para aprobar y arrancar.",
        lines: &[
            ("Servicio principal", "Alcance acordado y entrega lista para producción"),
            ("Revisión y ajustes", "Ronda final de cambios antes de la entrega"),
        ],
    },
    DocTemplateMeta {
        key: "project",
        doc_type: "proposal",
        category: "General",
        label: "Propuesta de proyecto",
        description: "Un marco completo de alcance cerrado para casi cualquier proyecto profesional.",
        title: "Propuesta de proyecto",
        notes: "50 % al aprobar la propuesta y 50 % a la entrega final.",
        lines: &[
            ("Fase 1 · Descubrimiento y arquitectura", "Objetivos, alcance técnico y plan de trabajo"),
            ("Fase 2 · Diseño e implementación", "Desarrollo iterativo con revisiones semanales"),
            ("Fase 3 · Pruebas y lanzamiento", "Puesta en marcha, documentación y soporte inicial"),
        ],
    },
    DocTemplateMeta {
        key: "app",
        doc_type: "proposal",
        category: "Producto",
        label: "App para Android",
        description: "Diseño, desarrollo nativo en Kotlin y publicación en Google Play.",
        title: "Tu app para Android, de la idea a Google Play",
        notes: "",
        lines: &[
            ("Diseño de la app", "Flujos y pantallas en claro y en oscuro"),
            ("Desarrollo para Android", "Kotlin y Jetpack Compose"),
            ("Publicación en Google Play", "Ficha, capturas y primera versión"),
        ],
    },
    DocTemplateMeta {
        key: "web",
        doc_type: "proposal",
        category: "Web",
        label: "Sitio web",
        description: "Estrategia, diseño visual, desarrollo rápido y publicación completa.",
        title: "Diseño y desarrollo de tu sitio web",
        notes: "",
        lines: &[
            ("Estrategia y estructura", "Mapa del sitio y contenidos"),
            ("Diseño", "Páginas principales en claro y en oscuro"),
            ("Desarrollo y publicación", "Sitio rápido, accesible y en línea"),
        ],
    },
    DocTemplateMeta {
        key: "brand",
        doc_type: "proposal",
        category: "Branding",
        label: "Identidad de marca",
        description: "Logotipo, paleta, tipografía y manual de uso en PDF.",
        title: "Identidad de marca",
        notes: "",
        lines: &[
            ("Logotipo e isotipo", "Versiones y archivos finales"),
            ("Sistema visual", "Colores, tipografía y aplicaciones"),
            ("Manual de marca", "Guía de uso en PDF"),
        ],
    },
    DocTemplateMeta {
        key: "retainer",
        doc_type: "proposal",
        category: "Recurrente",
        label: "Acompañamiento mensual",
        description: "Servicio continuo con entregables mensuales, métricas y soporte prioritario.",
        title: "Plan mensual de crecimiento y soporte",
        notes: "Facturación mensual anticipada. Cancelable con 15 días de aviso.",
        lines: &[
            ("Gestión y ejecución mensual", "Entregables acordados y mejoras continuas"),
            ("Seguimiento y reportes", "Resumen de resultados y optimizaciones cada mes"),
        ],
    },
    DocTemplateMeta {
        key: "q_quick",
        doc_type: "quote",
        category: "General",
        label: "Cotización rápida",
        description: "Conceptos directos, validez clara y aceptación en un clic.",
        title: "",
        notes: "Esta cotización tiene una validez de 15 días desde su emisión.",
        lines: &[
            ("Servicio principal", "Descripción breve del entregable"),
            ("Soporte / ajustes", "Acompañamiento tras la entrega"),
        ],
    },
    DocTemplateMeta {
        key: "q_phases",
        doc_type: "quote",
        category: "Proyecto",
        label: "Cotización por fases",
        description: "Desglose por etapas con tiempos estimados y términos de pago.",
        title: "",
        notes: "Forma de pago sugerida: 50 % inicio, 50 % entrega final.",
        lines: &[
            ("Etapa 1 · Planificación y diseño", "Definición de requerimientos y prototipo"),
            ("Etapa 2 · Desarrollo e integración", "Construcción completa y pruebas"),
            ("Etapa 3 · Lanzamiento", "Despliegue y capacitación breve"),
        ],
    },
    DocTemplateMeta {
        key: "q_retainer",
        doc_type: "quote",
        category: "Recurrente",
        label: "Plan mensual",
        description: "Tarifa mensual fija con bolsa de horas o entregables recurrentes.",
        title: "",
        notes: "Renovación mensual automática previo acuerdo.",
        lines: &[
            ("Fee mensual de servicios", "Mantenimiento, mejoras y atención prioritaria"),
        ],
    },
    DocTemplateMeta {
        key: "i_service",
        doc_type: "invoice",
        category: "General",
        label: "Factura de servicios",
        description: "Formato limpio para cobro directo de servicios profesionales.",
        title: "",
        notes: "Gracias por tu confianza. Por favor incluye el número de factura en tu comprobante.",
        lines: &[
            ("Servicios profesionales", "Trabajo realizado según acuerdo"),
        ],
    },
    DocTemplateMeta {
        key: "i_milestone",
        doc_type: "invoice",
        category: "Proyecto",
        label: "Factura por hito",
        description: "Ideal para anticipos del 50 % o cobros por entrega parcial.",
        title: "",
        notes: "Correspondiente al hito acordado del proyecto.",
        lines: &[
            ("Anticipo de proyecto (50 %)", "Inicio de fase y reserva de calendario"),
        ],
    },
    DocTemplateMeta {
        key: "i_monthly",
        doc_type: "invoice",
        category: "Recurrente",
        label: "Factura mensual",
        description: "Para retainers, mantenimiento o gestión continua mes a mes.",
        title: "",
        notes: "Servicios correspondientes al periodo mensual en curso.",
        lines: &[
            ("Acompañamiento mensual", "Gestión, soporte y entregables del mes"),
        ],
    },
];

pub fn templates_for_doc(doc_type: &str) -> Vec<&'static DocTemplateMeta> {
    DOC_TEMPLATES.iter().filter(|t| t.doc_type == doc_type).collect()
}

/// `PROPOSAL_TEMPLATES` de `negocio-propuesta.js:46` (sus bloques, en [`template_blocks`]).
pub const PROPOSAL_TEMPLATES: &[ProposalTemplate] = &[
    (
        "quick",
        "Propuesta rápida",
        "Propuesta de trabajo",
        &[
            ("Servicio principal", "Alcance acordado y entrega lista para producción"),
            ("Revisión y ajustes", "Ronda final de cambios antes de la entrega"),
        ],
    ),
    (
        "project",
        "Propuesta de proyecto",
        "Propuesta de proyecto",
        &[
            ("Fase 1 · Descubrimiento y arquitectura", "Objetivos, alcance técnico y plan de trabajo"),
            ("Fase 2 · Diseño e implementación", "Desarrollo iterativo con revisiones semanales"),
            ("Fase 3 · Pruebas y lanzamiento", "Puesta en marcha, documentación y soporte inicial"),
        ],
    ),
    (
        "app",
        "App para Android",
        "Tu app para Android, de la idea a Google Play",
        &[
            ("Diseño de la app", "Flujos y pantallas en claro y en oscuro"),
            ("Desarrollo para Android", "Kotlin y Jetpack Compose"),
            ("Publicación en Google Play", "Ficha, capturas y primera versión"),
        ],
    ),
    (
        "web",
        "Sitio web",
        "Diseño y desarrollo de tu sitio web",
        &[
            ("Estrategia y estructura", "Mapa del sitio y contenidos"),
            ("Diseño", "Páginas principales en claro y en oscuro"),
            ("Desarrollo y publicación", "Sitio rápido, accesible y en línea"),
        ],
    ),
    (
        "brand",
        "Identidad de marca",
        "Identidad de marca",
        &[
            ("Logotipo e isotipo", "Versiones y archivos finales"),
            ("Sistema visual", "Colores, tipografía y aplicaciones"),
            ("Manual de marca", "Guía de uso en PDF"),
        ],
    ),
    (
        "retainer",
        "Acompañamiento mensual",
        "Plan mensual de crecimiento y soporte",
        &[
            ("Gestión y ejecución mensual", "Entregables acordados y mejoras continuas"),
            ("Seguimiento y reportes", "Resumen de resultados y optimizaciones cada mes"),
        ],
    ),
    ("blank", "En blanco", "", &[]),
];

/// `PROPOSAL_TEMPLATES[kind] || PROPOSAL_TEMPLATES.blank`.
pub fn proposal_template(key: &str) -> ProposalTemplate {
    PROPOSAL_TEMPLATES.iter().copied().find(|t| t.0 == key).unwrap_or(PROPOSAL_TEMPLATES[PROPOSAL_TEMPLATES.len() - 1])
}

/// `PROPOSAL_TEMPLATES[kind].blocks()`: los bloques de la plantilla, con sus textos.
pub fn template_blocks(key: &str) -> Vec<Value> {
    match proposal_template(key).0 {
        "quick" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nAquí tienes un resumen directo de lo que vamos a hacer, tiempos estimados e inversión para arrancar de inmediato." })),
            block("scope", json!({ "items": pairs(&[("Entregable principal", "Lo que recibirás listo para usar."), ("Revisión incluida", "Una ronda completa de ajustes para dejarlo impecable."), ("Entrega clara", "Sin sorpresas ni costos ocultos.")]) })),
            block("pricing", json!({})),
        ],
        "project" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nEsta propuesta define el alcance completo, metas clave, cronograma y presupuesto para ejecutar el proyecto con total claridad de principio a fin." })),
            block("numbers", json!({ "items": [
                item(json!({ "value": "3 fases", "label": "Plan estructurado", "note": "Con hitos claros" })),
                item(json!({ "value": "4–6 sem", "label": "Tiempo estimado", "note": "Entregas semanales" })),
                item(json!({ "value": "30 días", "label": "Garantía incluida", "note": "Soporte post-lanzamiento" })),
            ] })),
            block("goals", json!({ "items": pairs(&[("Resultado medible", "Impacto concreto en el negocio desde la primera versión."), ("Calidad de producción", "Diseño cuidado, rápido y listo para escalar."), ("Comunicación constante", "Avances visibles cada semana.")]) })),
            block("scope", json!({ "items": pairs(&[("Descubrimiento", "Objetivos, arquitectura y requerimientos."), ("Diseño y prototipo", "Experiencia e interfaz validadas antes de construir."), ("Implementación", "Desarrollo completo con pruebas integradas."), ("Lanzamiento", "Puesta en producción y acompañamiento.")]) })),
            block("timeline", json!({ "items": steps(&[("Semana 1", "Arranque", "Definición y arquitectura."), ("Semanas 2–3", "Construcción", "Desarrollo e iteraciones."), ("Semana 4", "Entrega", "Pruebas finales y lanzamiento.")]) })),
            block("pricing", json!({})),
        ],
        "retainer" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nEste plan mensual garantiza evolución continua, mantenimiento proactivo y atención prioritaria para que tu proyecto nunca se detenga." })),
            block("numbers", json!({ "items": [
                item(json!({ "value": "< 24 h", "label": "Tiempo de respuesta", "note": "Canal directo" })),
                item(json!({ "value": "Semanal", "label": "Cadencia de avances", "note": "Sin cuellos de botella" })),
                item(json!({ "value": "100 %", "label": "Transparencia", "note": "Reporte mensual de impacto" })),
            ] })),
            block("scope", json!({ "items": pairs(&[("Ejecución continua", "Nuevas mejoras, piezas o desarrollos cada mes."), ("Optimización", "Revisión periódica de métricas y rendimiento."), ("Soporte prioritario", "Resolución rápida ante cualquier imprevisto.")]) })),
            block("pricing", json!({})),
        ],
        "app" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nGracias por contarnos tu idea. Esta propuesta explica cómo la convertimos en una app nativa para Android: rápida, cuidada y con tus datos donde deben estar." })),
            block("goals", json!({ "items": pairs(&[("Una app que se use a diario", "Pantallas claras, pocas pulsaciones y nada que estorbe."), ("Publicada en Google Play", "Con su ficha, sus capturas y lista para crecer."), ("Fácil de mantener", "Código ordenado para añadir funciones sin empezar de cero.")]) })),
            block("scope", json!({ "items": pairs(&[("Diseño de pantallas", "Flujos y diseño en claro y en oscuro."), ("Desarrollo nativo", "Kotlin y Jetpack Compose."), ("Datos y sincronización", "[Guardado local, copia de seguridad o servidor]."), ("Pruebas", "En teléfonos reales y en Play Console."), ("Publicación", "Ficha de Google Play y primera versión."), ("Acompañamiento", "[30] días de ajustes tras el lanzamiento.")]) })),
            block("timeline", json!({ "items": steps(&[("Semana 1", "Descubrimiento", "Objetivos, funciones y prioridades."), ("Semanas 2–3", "Diseño", "Pantallas y prototipo navegable."), ("Semanas 4–7", "Desarrollo", "La app funcionando, con entregas semanales."), ("Semana 8", "Pruebas y lanzamiento", "Ajustes finales y publicación en Google Play.")]) })),
            block("pricing", json!({})),
        ],
        "web" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nEsta propuesta resume cómo vamos a diseñar y construir tu sitio web para que explique bien lo que haces y convierta visitas en clientes." })),
            block("goals", json!({ "items": pairs(&[("Presencia clara y moderna", "Que se entienda en segundos qué ofreces."), ("Más contactos", "Llamadas a la acción claras en cada página."), ("Rápido en el teléfono", "Pensado primero para pantallas pequeñas.")]) })),
            block("scope", json!({ "items": pairs(&[("Estructura y contenidos", "Mapa del sitio y textos de cada página."), ("Diseño", "Diseño propio en claro y en oscuro."), ("Desarrollo", "Sitio rápido, accesible y fácil de actualizar."), ("SEO básico", "Títulos, descripciones y velocidad."), ("Publicación", "Dominio, alojamiento y certificado."), ("Formación", "Una sesión para que lo actualices tú.")]) })),
            block("timeline", json!({ "items": steps(&[("Semana 1", "Estrategia", "Objetivos, público y estructura."), ("Semanas 2–3", "Diseño", "Propuesta visual de las páginas principales."), ("Semanas 3–4", "Desarrollo", "El sitio funcionando con sus contenidos."), ("Semana 5", "Lanzamiento", "Revisión, ajustes y publicación.")]) })),
            block("pricing", json!({})),
        ],
        "brand" => vec![
            block("intro", json!({ "body": "Hola [nombre]:\n\nUna marca clara hace que te reconozcan y te recuerden. Esta propuesta explica cómo vamos a construir la tuya." })),
            block("scope", json!({ "items": pairs(&[("Logotipo", "Versión principal, secundaria e isotipo."), ("Colores y tipografía", "Paleta y letras para todo lo que publiques."), ("Aplicaciones", "[Redes, tarjetas, papelería]."), ("Manual de marca", "Cómo usarla bien, en un documento.")]) })),
            block("timeline", json!({ "items": steps(&[("Semana 1", "Investigación", "Tu negocio, tu público y tu competencia."), ("Semana 2", "Propuestas", "Dos caminos creativos para elegir."), ("Semana 3", "Desarrollo", "El camino elegido, completo."), ("Semana 4", "Entrega", "Archivos finales y manual de marca.")]) })),
            block("pricing", json!({})),
        ],
        _ => vec![block("intro", json!({})), block("pricing", json!({}))],
    }
}

/// `applyTemplate(doc, kind)`: aplica cualquier plantilla de propuesta, cotización o factura.
pub fn apply_template(doc: &mut Value, key: &str) {
    if let Some(meta) = DOC_TEMPLATES.iter().find(|t| t.key == key) {
        if meta.doc_type == "proposal" {
            doc["title"] = json!(meta.title);
            doc["blocks"] = Value::Array(template_blocks(key));
        }
        if !meta.notes.is_empty() {
            doc["notes"] = json!(meta.notes);
        }
        let items: Vec<Value> = if meta.lines.is_empty() {
            vec![line("", "")]
        } else {
            meta.lines.iter().map(|(n, d)| line(n, d)).collect()
        };
        doc["items"] = Value::Array(items);
        substitute_customer_name(doc);
        return;
    }
    let (_, _, title, lines) = proposal_template(key);
    doc["title"] = json!(title);
    doc["blocks"] = Value::Array(template_blocks(key));
    let items: Vec<Value> = if lines.is_empty() { vec![line("", "")] } else { lines.iter().map(|(n, d)| line(n, d)).collect() };
    doc["items"] = Value::Array(items);
    substitute_customer_name(doc);
}

/* ── Orden de secciones (`sectionOrder`) y plantillas personales ───────── */

/// Orden por defecto de las secciones del cuerpo para facturas/cotizaciones.
pub fn doc_body_order(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc
        .pointer("/sectionOrder/body")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    let mut expected: Vec<String> = vec!["items".into(), "payment_totals".into()];
    if let Some(blocks) = doc.get("blocks").and_then(Value::as_array) {
        for b in blocks {
            let id = text_of(b.get("id"));
            if !id.is_empty() {
                expected.push(format!("block:{id}"));
            }
        }
    }
    out.retain(|k| expected.contains(k));
    for k in expected {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Orden por defecto de las secciones del pie (`notes`, `sections`, `signature`).
pub fn doc_footer_order(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc
        .pointer("/sectionOrder/footer")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    let expected: Vec<String> = vec!["notes".into(), "sections".into()];
    out.retain(|k| expected.contains(k));
    for k in expected {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

pub fn set_body_order(doc: &mut Value, order: Vec<String>) {
    if !doc.get("sectionOrder").is_some_and(Value::is_object) {
        doc["sectionOrder"] = json!({});
    }
    doc["sectionOrder"]["body"] = Value::Array(order.into_iter().map(Value::String).collect());
}

pub fn set_footer_order(doc: &mut Value, order: Vec<String>) {
    if !doc.get("sectionOrder").is_some_and(Value::is_object) {
        doc["sectionOrder"] = json!({});
    }
    doc["sectionOrder"]["footer"] = Value::Array(order.into_iter().map(Value::String).collect());
}

/// Plantilla propia guardada en `settings["savedTemplates"]`.
#[derive(Debug, Clone)]
pub struct UserDocTemplate {
    pub id: String,
    pub doc_type: String,
    pub label: String,
    pub description: String,
    pub payload: Value,
}

pub fn user_templates(settings: &Settings, doc_type: &str) -> Vec<UserDocTemplate> {
    settings
        .get("savedTemplates")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|x| {
            let dt = text_of(x.get("docType"));
            dt.is_empty() || dt == doc_type
        })
        .map(|x| UserDocTemplate {
            id: text_of(x.get("id")),
            doc_type: text_of(x.get("docType")),
            label: text_of(x.get("label")),
            description: text_of(x.get("description")),
            payload: x.get("payload").cloned().unwrap_or(Value::Null),
        })
        .collect()
}

pub fn save_user_template(settings: &mut Settings, doc: &Value, label: &str) {
    let doc_type = text_of(doc.get("type"));
    let clean = if label.trim().is_empty() { "Plantilla guardada".to_string() } else { label.trim().to_string() };
    let payload = json!({
        "title": doc.get("title").cloned().unwrap_or(json!("")),
        "items": doc.get("items").cloned().unwrap_or(json!([])),
        "blocks": doc.get("blocks").cloned().unwrap_or(json!([])),
        "notes": doc.get("notes").cloned().unwrap_or(json!("")),
        "sections": doc.get("sections").cloned().unwrap_or(json!([])),
        "style": doc.get("style").cloned().unwrap_or_else(|| Value::Object(default_style())),
        "sectionOrder": doc.get("sectionOrder").cloned().unwrap_or(Value::Null),
    });
    let mut list: Vec<Value> = settings.get("savedTemplates").and_then(Value::as_array).cloned().unwrap_or_default();
    list.push(json!({
        "id": uid(),
        "docType": doc_type,
        "label": clean,
        "description": format!("Guardada el {}", today_iso()),
        "payload": payload,
    }));
    settings.insert("savedTemplates".into(), Value::Array(list));
}

pub fn delete_user_template(settings: &mut Settings, id: &str) {
    if let Some(list) = settings.get_mut("savedTemplates").and_then(Value::as_array_mut) {
        list.retain(|x| text_of(x.get("id")) != id);
    }
}

pub fn apply_user_template(doc: &mut Value, payload: &Value) {
    if let Some(t) = payload.get("title").and_then(Value::as_str)
        && !t.is_empty()
    {
        doc["title"] = json!(t);
    }
    if let Some(items) = payload.get("items").and_then(Value::as_array) {
        let fresh: Vec<Value> = items
            .iter()
            .cloned()
            .map(|mut it| {
                it["id"] = json!(uid());
                it
            })
            .collect();
        doc["items"] = Value::Array(if fresh.is_empty() { vec![line("", "")] } else { fresh });
    }
    if let Some(blocks) = payload.get("blocks").and_then(Value::as_array) {
        let fresh: Vec<Value> = blocks
            .iter()
            .cloned()
            .map(|mut b| {
                b["id"] = json!(uid());
                if let Some(arr) = b.get_mut("items").and_then(Value::as_array_mut) {
                    for it in arr {
                        it["id"] = json!(uid());
                    }
                }
                b
            })
            .collect();
        doc["blocks"] = Value::Array(fresh);
    }
    if let Some(notes) = payload.get("notes").and_then(Value::as_str) {
        doc["notes"] = json!(notes);
    }
    substitute_customer_name(doc);
    if let Some(sections) = payload.get("sections").and_then(Value::as_array) {
        let fresh: Vec<Value> = sections
            .iter()
            .cloned()
            .map(|mut s| {
                s["id"] = json!(uid());
                s
            })
            .collect();
        doc["sections"] = Value::Array(fresh);
    }
    if let Some(st) = payload.get("style").filter(|v| v.is_object()) {
        doc["style"] = st.clone();
    }
    if let Some(ord) = payload.get("sectionOrder").filter(|v| v.is_object()) {
        doc["sectionOrder"] = ord.clone();
    }
}

/* ── Biblioteca (Ajustes › Biblioteca) ─────────────────────────────────── */

/// `saveSection(s)` de `Hoja.jsx:61`: guarda la sección en la biblioteca o la actualiza si ya
/// estaba (por `libId` o por título). Deja `libId` en la sección y devuelve si ya existía.
pub fn save_section(settings: &mut Settings, section: &mut Value) -> bool {
    let mut library: Vec<Value> = settings.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
    let lib_id = text_of(section.get("libId"));
    let title = text_of(section.get("title"));
    let at = library.iter().position(|x| {
        (!lib_id.is_empty() && text_of(x.get("id")) == lib_id) || (!text_of(x.get("title")).is_empty() && text_of(x.get("title")) == title)
    });
    let id = at.map(|i| text_of(library[i].get("id"))).unwrap_or_else(uid);
    let clean = if title.trim().is_empty() { "Sin título".to_string() } else { title.trim().to_string() };
    let entry = json!({ "id": id, "title": clean, "body": text_of(section.get("body")) });
    match at {
        Some(i) => library[i] = entry,
        None => library.push(entry),
    }
    section["libId"] = json!(id);
    settings.insert("sections".into(), Value::Array(library));
    at.is_some()
}

/// `saveBlock(b)` de `Hoja.jsx:73` para los bloques que no son de texto: se guardan enteros (sin id).
pub fn save_block(settings: &mut Settings, b: &Value) {
    let mut rest = b.clone();
    if let Some(m) = rest.as_object_mut() {
        m.remove("id");
    }
    let title = text_of(b.get("title"));
    let label = if title.is_empty() { block_label(&text_of(b.get("kind"))).to_string() } else { title };
    let mut saved: Vec<Value> = settings.get("savedBlocks").and_then(Value::as_array).cloned().unwrap_or_default();
    saved.push(json!({ "id": uid(), "label": label, "block": rest }));
    settings.insert("savedBlocks".into(), Value::Array(saved));
}

/// Una entrada de `blockLibrary()`: id del menú, nombre y el bloque que crea.
#[derive(Debug, Clone)]
pub struct LibraryBlock {
    pub id: String,
    pub label: String,
    pub block: Value,
}

/// `blockLibrary()` de `Hoja.jsx:85`: los bloques guardados y las secciones de la biblioteca.
pub fn block_library(settings: &Settings) -> Vec<LibraryBlock> {
    let mut out = Vec::new();
    for x in settings.get("savedBlocks").and_then(Value::as_array).into_iter().flatten() {
        let mut b = x.get("block").cloned().unwrap_or_else(|| json!({}));
        b["id"] = json!(uid());
        if let Some(items) = b.get_mut("items").and_then(Value::as_array_mut) {
            for it in items {
                it["id"] = json!(uid());
            }
        }
        out.push(LibraryBlock { id: format!("saved:{}", text_of(x.get("id"))), label: text_of(x.get("label")), block: b });
    }
    for x in settings.get("sections").and_then(Value::as_array).into_iter().flatten() {
        let title = text_of(x.get("title"));
        out.push(LibraryBlock {
            id: format!("section:{}", text_of(x.get("id"))),
            label: if title.is_empty() { "Sin título".into() } else { title.clone() },
            block: block("text", json!({ "title": title, "body": text_of(x.get("body")) })),
        });
    }
    out
}

/* ── Guardado (la `put`/`remove` de la web sobre SQLite) ───────────────── */

impl LocalDb {
    /// `state.settings`: lo guardado sobre `DEFAULT_SETTINGS` (y el estilo sobre `DEFAULT_STYLE`).
    pub fn load_settings(&self) -> Result<Settings> {
        Ok(effective_settings(&self.stored_settings()?))
    }

    /// `put('settings', next)`: la web guarda el objeto de ajustes completo.
    pub fn save_settings(&self, mut next: Settings) -> Result<()> {
        next.insert("updatedAt".into(), json!(now_iso()));
        self.upsert_crm_local("crm_settings", "default", &Value::Object(next))?;
        Ok(())
    }

    /// El documento como JSON completo (lo que edita la hoja).
    pub fn doc_value(&self, id: &str) -> Result<Option<Value>> {
        let Some(d) = self.list_docs()?.into_iter().find(|d| d.id == id) else { return Ok(None) };
        Ok(Some(serde_json::to_value(d)?))
    }

    /// `put('docs', doc)`: guarda el JSON de la hoja (numerándolo si hace falta, como el servidor).
    pub fn save_doc_value(&self, doc: &Value) -> Result<DocRecord> {
        let d: DocRecord = serde_json::from_value(doc.clone())?;
        self.save_doc(d)
    }

    /// `destroy(doc)` de `Editor.jsx:112`: borra el documento, sus recibos y los enlaces que otros
    /// tengan con él (el pago que apuntaba a este recibo, la cotización convertida en esta factura).
    pub fn destroy_doc(&self, id: &str) -> Result<Option<DocRecord>> {
        let docs = self.list_docs()?;
        let Some(doc) = docs.iter().find(|d| d.id == id).cloned() else { return Ok(None) };
        let exists = |rid: &str| !rid.is_empty() && docs.iter().any(|d| d.id == rid);
        if doc.doc_type == "invoice" {
            for p in &doc.payments {
                if exists(&p.receipt_id) {
                    self.delete_crm_local("crm_docs", &p.receipt_id)?;
                }
            }
        }
        if doc.doc_type == "receipt"
            && let Some(mut inv) = docs.iter().find(|d| !doc.invoice_id.is_empty() && d.id == doc.invoice_id).cloned()
            && let Some(p) = inv.payments.iter_mut().find(|p| !doc.payment_id.is_empty() && p.id == doc.payment_id)
        {
            p.receipt_id = String::new();
            self.save_doc(inv)?;
        }
        if !doc.from_quote_id.is_empty()
            && let Some(mut q) = docs.iter().find(|d| d.id == doc.from_quote_id).cloned()
            && q.invoice_id == doc.id
        {
            q.invoice_id = String::new();
            self.save_doc(q)?;
        }
        self.delete_crm_local("crm_docs", id)?;
        Ok(Some(doc))
    }

    /// Borrar un pago (`Pagos` de `Paneles.jsx:412`): su recibo también se borra.
    pub fn delete_payment(&self, doc_id: &str, payment_id: &str) -> Result<Option<DocRecord>> {
        let docs = self.list_docs()?;
        let Some(mut doc) = docs.iter().find(|d| d.id == doc_id).cloned() else { return Ok(None) };
        if let Some(p) = doc.payments.iter().find(|p| p.id == payment_id)
            && !p.receipt_id.is_empty()
            && docs.iter().any(|d| d.id == p.receipt_id)
        {
            self.delete_crm_local("crm_docs", &p.receipt_id)?;
        }
        doc.payments.retain(|p| p.id != payment_id);
        Ok(Some(self.save_doc(doc)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_next_month_moves_dates_and_month_names() {
        assert_eq!(add_months_iso("2026-01-31", 1), "2026-02-28");
        assert_eq!(add_months_iso("2026-12-15", 1), "2027-01-15");
        assert_eq!(next_month_words("Mantenimiento de Noviembre"), "Mantenimiento de Diciembre");
        assert_eq!(next_month_words("Soporte diciembre 2026"), "Soporte enero 2027");
        assert_eq!(next_month_words("Cuota de diciembre de 2026."), "Cuota de enero de 2027.");
        assert_eq!(next_month_words("MAYO, maya y mayonesa"), "JUNIO, maya y mayonesa");
        let doc = json!({
            "id": "a", "type": "invoice", "number": "F-0007", "status": "paid",
            "issueDate": "2026-11-05", "dueDate": "2026-11-20",
            "payments": [{ "amount": 100 }], "notes": "Servicio de noviembre",
            "items": [{ "id": "i1", "name": "Hosting noviembre", "description": "", "qty": 1, "price": 100 }]
        });
        let c = repeat_next_month(&doc, &settings());
        assert_ne!(c["id"], "a");
        assert_eq!(c["number"], "");
        assert_eq!(c["status"], "draft");
        assert_eq!(c["issueDate"], "2026-12-05");
        assert_eq!(c["dueDate"], "2026-12-20");
        assert_eq!(c["payments"], json!([]));
        assert_eq!(c["notes"], "Servicio de diciembre");
        assert_eq!(c["items"][0]["name"], "Hosting diciembre");
        assert_eq!(c["items"][0]["price"], 100);
    }

    fn settings() -> Settings {
        effective_settings(&obj(json!({ "name": "Taller Rivas", "taxId": "J-1", "terms": "Pago a 15 días", "style": { "accent": "cyan" }, "dueDays": "20" })))
    }

    #[test]
    fn new_doc_follows_negocio_core() {
        let s = settings();
        let tpl = PayTemplate {
            id: "t1".into(),
            method: "zelle".into(),
            fields: vec![json!({ "label": "Titular", "value": "Ana" })],
            ..Default::default()
        };
        let c = Customer { id: "c1".into(), name: "Ana".into(), currency: "VES".into(), ..Default::default() };
        let d = new_doc("invoice", Some(&c), &s, std::slice::from_ref(&tpl));
        assert_eq!(d["status"], "draft");
        assert_eq!(d["currency"], "VES");
        assert_eq!(d["dueDate"], add_days_iso(&today_iso(), 20));
        assert_eq!(d["validUntil"], "");
        assert_eq!(d["from"]["name"], "Taller Rivas");
        assert_eq!(d["customer"]["name"], "Ana");
        assert_eq!(d["items"].as_array().unwrap().len(), 1);
        assert_eq!(d["payment"]["name"], "Zelle");
        assert_eq!(d["payment"]["fields"][0]["value"], "Ana");
        assert_eq!(d["notes"], "Gracias por tu confianza.");
        assert_eq!(d["sections"][0]["title"], "Términos y condiciones");
        assert_eq!(d["sections"][0]["body"], "Pago a 15 días");
        assert_eq!(d["signature"], true);
        assert_eq!(d["style"]["accent"], "cyan");
        assert_eq!(d["style"]["layout"], "clean");
        assert!(d["tax"].is_null());
        let p = new_doc("proposal", None, &s, &[]);
        assert_eq!(p["style"]["cover"], "none", "en diseño limpio las propuestas nacen igual de limpias");
        let mut bold_s = s.clone();
        bold_s.insert("style".into(), json!({ "layout": "bold" }));
        assert_eq!(new_doc("proposal", None, &bold_s, &[])["style"]["cover"], "sky");
        assert_eq!(p["validUntil"], add_days_iso(&today_iso(), 15));
        assert!(p["payment"].is_null());
        let mut auto = s.clone();
        auto.insert("autoTax".into(), json!(true));
        assert_eq!(new_doc("quote", None, &auto, &[])["tax"], json!({ "label": "IVA", "rate": 16.0 }));
        let mut with_tpl = new_doc("proposal", None, &s, &[]);
        apply_template(&mut with_tpl, "web");
        set_customer(&mut with_tpl, &c);
        assert!(with_tpl["blocks"][0]["body"].as_str().unwrap().starts_with("Hola Ana:"));
    }

    #[test]
    fn editor_rules_match_editor_jsx() {
        let s = settings();
        let mut d = new_doc("quote", None, &s, &[]);
        d["equiv"] = json!({ "currency": "VES", "rate": 50 });
        change_currency(&mut d, "VES");
        assert!(d["equiv"].is_null(), "la equivalencia a la misma moneda se quita");

        let c = Customer { id: "c9".into(), name: "Bea".into(), currency: "EUR".into(), ..Default::default() };
        set_customer(&mut d, &c);
        assert_eq!(d["currency"], "EUR", "sin precios, toma la moneda del cliente");
        d["items"][0]["price"] = json!(10);
        let c2 = Customer { id: "c2".into(), currency: "USD".into(), ..Default::default() };
        set_customer(&mut d, &c2);
        assert_eq!(d["currency"], "EUR", "con precios, la moneda no cambia");

        d["status"] = json!("accepted");
        d["dueDate"] = json!("");
        change_type(&mut d, "invoice", &s);
        assert_eq!(d["status"], "sent");
        assert_eq!(d["dueDate"], add_days_iso(&text_of(d.get("issueDate")), 20));

        d["number"] = json!("FAC-2026-0003");
        d["payments"] = json!([{ "id": "p1", "amount": 5 }]);
        d["createdAt"] = json!("x");
        d["shareToken"] = json!("tok");
        let copy = duplicate(&d, &s);
        assert_ne!(copy["id"], d["id"]);
        assert_eq!(copy["number"], "");
        assert_eq!(copy["status"], "draft");
        assert_eq!(copy["payments"], json!([]));
        assert!(copy.get("createdAt").is_none() && copy.get("shareToken").is_none());
        assert_ne!(copy["items"][0]["id"], d["items"][0]["id"]);

        let mut odd = json!({ "type": "proposal" });
        normalize(&mut odd, &s);
        assert_eq!(odd["style"]["logoSize"], 44);
        assert_eq!(odd["from"]["name"], "Taller Rivas");
        assert_eq!(odd["blocks"], json!([]));
    }

    #[test]
    fn proposal_templates_and_library_match_negocio_propuesta() {
        let mut d = json!({ "type": "proposal" });
        apply_template(&mut d, "app");
        assert_eq!(d["title"], "Tu app para Android, de la idea a Google Play");
        let kinds: Vec<&str> = d["blocks"].as_array().unwrap().iter().map(|b| b["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["intro", "goals", "scope", "timeline", "pricing"]);
        assert_eq!(d["blocks"][3]["items"][1]["when"], "Semanas 2–3");
        assert_eq!(d["items"].as_array().unwrap().len(), 3);
        apply_template(&mut d, "nada");
        assert_eq!(d["title"], "");
        assert_eq!(d["blocks"][0]["title"], "Introducción");
        assert_eq!(d["items"][0]["name"], "");

        assert_eq!(next_timeline_when(&[json!({ "when": "Semana 4" })]), "Semana 5");
        assert_eq!(next_timeline_when(&[json!({ "when": "Semanas 2–3" })]), "Semana 2");

        let mut s = Settings::new();
        let mut sec = json!({ "title": "Garantía", "body": "Un año" });
        assert!(!save_section(&mut s, &mut sec));
        let lib_id = sec["libId"].as_str().unwrap().to_string();
        sec["body"] = json!("Dos años");
        assert!(save_section(&mut s, &mut sec), "la segunda vez la actualiza");
        assert_eq!(s["sections"].as_array().unwrap().len(), 1);
        assert_eq!(s["sections"][0]["id"], lib_id.as_str());
        save_block(&mut s, &block("goals", json!({})));
        let lib = block_library(&s);
        assert_eq!(lib.len(), 2);
        assert!(lib[0].id.starts_with("saved:") && lib[0].label == "Objetivos");
        assert_eq!(lib[1].block["kind"], "text");
        assert_eq!(lib[1].block["body"], "Dos años");
    }

    #[test]
    fn destroy_and_delete_payment_take_receipts_and_links_along() {
        use crate::models::PaymentInput;
        let db = LocalDb::open_in_memory().unwrap();
        let s = db.load_settings().unwrap();
        assert_eq!(s["name"], "Schwarck Developer", "sin ajustes guardados, los de siempre");
        let mut q = new_doc("quote", None, &s, &[]);
        q["items"][0]["price"] = json!(100);
        let q = db.save_doc_value(&q).unwrap();
        assert!(q.number.starts_with("COT-"));
        let inv = db.doc_to_invoice(&q.id, false).unwrap().unwrap();
        let input = |amount: f64| PaymentInput { amount, date: today_iso(), method: "Zelle".into(), receipt: true, ..Default::default() };
        db.record_payment(&inv.id, input(40.0)).unwrap();
        let inv = db.record_payment(&inv.id, input(10.0)).unwrap().unwrap();
        let receipts: Vec<String> = inv.payments.iter().map(|p| p.receipt_id.clone()).collect();
        assert!(receipts.iter().all(|r| !r.is_empty()));

        // Borrar un pago borra su recibo.
        let after = db.delete_payment(&inv.id, &inv.payments[1].id).unwrap().unwrap();
        assert_eq!(after.payments.len(), 1);
        assert!(!db.list_docs().unwrap().iter().any(|d| d.id == receipts[1]));

        // Borrar la factura borra el recibo que queda y desenlaza la cotización.
        db.destroy_doc(&inv.id).unwrap();
        let docs = db.list_docs().unwrap();
        assert!(!docs.iter().any(|d| d.id == inv.id || d.id == receipts[0]));
        assert_eq!(docs.iter().find(|d| d.id == q.id).unwrap().invoice_id, "");

        // Duplicar desde la base: borrador nuevo, sin número ni pagos.
        let dup = db.duplicate_doc(&q.id).unwrap().unwrap();
        assert_ne!(dup.id, q.id);
        assert_eq!(dup.status, "draft");
        assert_eq!(dup.valid_until.as_deref(), Some(add_days_iso(&today_iso(), 15).as_str()));
    }

    #[test]
    fn small_helpers_match_web() {
        assert_eq!(accent_color("violet"), 0x7c4dc9);
        assert_eq!(accent_color("#AbCdEf"), 0xabcdef);
        assert_eq!(accent_color("nope"), 0x16181b);
        assert_eq!(method_label("pagomovil"), "Pago Móvil");
        assert_eq!(method_label("x"), "Otro");
        assert_eq!(strongest("VES", "USD"), "USD");
        assert_eq!(strongest("EUR", "USD"), "EUR");
        assert_eq!(unit_name("VES"), "Bs");
        assert_eq!(safe_link(" https://pay.me/x "), "https://pay.me/x");
        assert_eq!(safe_link("javascript:alert(1)"), "");
        assert_eq!(safe_link("pay.me"), "");
        assert_eq!(initials("ana maría pérez"), "AM");
        assert_eq!(initials(""), "?");
        assert_eq!(tax_of(&obj(json!({ "taxLabel": " IGTF ", "taxRate": "3" }))), json!({ "label": "IGTF", "rate": 3.0 }));
        assert_eq!(tax_of(&obj(json!({ "taxRate": 0 })))["rate"], 0.0);
    }

    #[test]
    fn numbers_read_and_write_like_negocio_core() {
        assert_eq!(amount_text(1450.0), "1.450,00");
        assert_eq!(amount_text(0.0), "0,00");
        assert_eq!(amount_text(-5.0), "-5,00");
        assert_eq!(amount_text(1234567.891), "1.234.567,89");
        assert_eq!(num_text(1234.5), "1.234,5");
        assert_eq!(num_text(16.0), "16");
        assert_eq!(num_text(0.125), "0,125");
        for (text, n) in [
            ("1.234,56", 1234.56),
            ("1234,56", 1234.56),
            ("1234.56", 1234.56),
            ("26.500", 26500.0),
            ("1.000.000", 1000000.0),
            ("52.40", 52.4),
            ("1,234.5", 1234.5),
            ("$ 12", 12.0),
            ("", 0.0),
            ("-", 0.0),
            ("abc", 0.0),
            ("1,2,3", 0.0),
            ("-3,5", -3.5),
            ("1.", 1.0),
        ] {
                assert_eq!(parse_num(text), n, "{text}");
        }
    }

    #[test]
    fn section_order_templates_blocks_and_multi_contacts_work() {
        use crate::models::CustomerContact;
        let mut c = Customer {
            id: "c_multi".into(),
            company: "Acme Inc.".into(),
            country: "España".into(),
            address: "Gran Vía 1".into(),
            default_tax_rate: Some(21.0),
            contacts: vec![
                CustomerContact { id: "k1".into(), name: "Jane Doe".into(), role: "Finance".into(), email: "jane@acme.com".into(), phone: "+34 600".into(), avatar: String::new(), primary: true },
                CustomerContact { id: "k2".into(), name: "John Smith".into(), role: "CTO".into(), email: "john@acme.com".into(), phone: String::new(), avatar: String::new(), primary: false },
            ],
            ..Default::default()
        };
        c.sync_primary_contact();
        assert_eq!(c.name, "Jane Doe");
        assert_eq!(c.email, "jane@acme.com");
        assert_eq!(c.resolved_contacts().len(), 2);

        let mut d = new_doc("invoice", None, &settings(), &[]);
        set_customer(&mut d, &c);
        assert_eq!(d["tax"]["rate"], 21.0);
        assert!(d["customer"]["address"].as_str().unwrap().contains("España"));

        let b_num = block("numbers", json!({}));
        let b_gal = block("gallery", json!({}));
        assert_eq!(b_num["items"].as_array().unwrap().len(), 3);
        assert_eq!(b_gal["items"].as_array().unwrap().len(), 3);
        d["blocks"] = json!([b_num.clone()]);
        let order = doc_body_order(&d);
        assert_eq!(order.len(), 3);
        assert_eq!(order[0], "items");
        assert_eq!(order[1], "payment_totals");
        set_body_order(&mut d, vec![order[2].clone(), "items".into(), "payment_totals".into()]);
        assert_eq!(doc_body_order(&d)[0], order[2]);

        let mut p = new_doc("proposal", None, &settings(), &[]);
        apply_template(&mut p, "project");
        assert!(p["blocks"].as_array().unwrap().iter().any(|b| b["kind"] == "numbers"));

        let mut s = settings();
        save_user_template(&mut s, &p, "Mi plantilla pro");
        let saved = user_templates(&s, "proposal");
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].label, "Mi plantilla pro");
        delete_user_template(&mut s, &saved[0].id);
        assert!(user_templates(&s, "proposal").is_empty());
    }
}
