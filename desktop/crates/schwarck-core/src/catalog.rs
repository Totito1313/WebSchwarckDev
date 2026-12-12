//! El catálogo: lo que vendes, con su foto, su categoría, cómo se cobra y si lleva impuesto. Aquí
//! están las cuentas (en cuántos documentos sale cada servicio, cuánto se facturó con él) y lo que
//! pasa al ponerlo en un documento. Los campos viajan en el JSON de `crm_catalog`: la web y el
//! teléfono, que guardan el objeto entero, los conservan aunque no los enseñen.

use crate::editor::{number_of, text_of, uid};
use crate::models::{CatalogItem, DocRecord, locale_cmp_es, money};
use crate::work::plain;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

/// Cómo se cobra un servicio: (clave guardada, nombre, plural).
pub const UNITS: [(&str, &str, &str); 8] = [
    ("", "Precio fijo", ""),
    ("hora", "Por hora", "horas"),
    ("dia", "Por día", "días"),
    ("mes", "Por mes", "meses"),
    ("año", "Por año", "años"),
    ("pieza", "Por pieza", "piezas"),
    ("pagina", "Por página", "páginas"),
    ("sesion", "Por sesión", "sesiones"),
];

/// `UNITS` para un desplegable: clave y nombre.
pub const UNIT_OPTIONS: &[(&str, &str)] =
    &[("", "Precio fijo"), ("hora", "Por hora"), ("dia", "Por día"), ("mes", "Por mes"), ("año", "Por año"), ("pieza", "Por pieza"), ("pagina", "Por página"), ("sesion", "Por sesión")];

/// La unidad escrita: «1 hora», «3 horas». Una clave que no está en la lista sale tal cual.
pub fn unit_text(unit: &str, qty: f64) -> String {
    let one = (qty - 1.0).abs() < 1e-9;
    match UNITS.iter().find(|u| u.0 == unit) {
        Some((_, _, "")) => String::new(),
        Some((k, _, many)) => match (one, *k) {
            (false, _) => (*many).to_string(),
            (_, "dia") => "día".into(),
            (_, "pagina") => "página".into(),
            (_, "sesion") => "sesión".into(),
            (_, k) => k.to_string(),
        },
        None => unit.to_string(),
    }
}

/// «$25,00 / hora», o el precio solo si es fijo.
pub fn price_text(it: &CatalogItem) -> String {
    let price = money(it.price, if it.currency.is_empty() { "USD" } else { &it.currency });
    match unit_text(&it.unit, 1.0) {
        u if u.is_empty() => price,
        u => format!("{price} / {u}"),
    }
}

/// Lo que dicen los documentos de un servicio.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogUse {
    /// En cuántos documentos emitidos sale.
    pub docs: usize,
    /// En cuántas facturas.
    pub invoices: usize,
    /// Lo facturado con él este año, en la moneda de cada documento.
    pub billed_year: f64,
    pub last: String,
    pub last_price: Option<f64>,
}

/// El uso de cada servicio, por su `id`. Una línea es de un servicio si guarda su `catalogId` o, en
/// los documentos de antes, si se llama igual (sin mirar mayúsculas ni tildes). Los borradores, los
/// anulados y los recibos no cuentan.
pub fn usage(catalog: &[CatalogItem], docs: &[DocRecord], today: &str) -> HashMap<String, CatalogUse> {
    let year = today.get(..4).unwrap_or("");
    let by_name: HashMap<String, &str> = catalog.iter().filter(|it| !it.name.trim().is_empty()).map(|it| (plain(it.name.trim()), it.id.as_str())).collect();
    let mut out: HashMap<String, CatalogUse> = catalog.iter().map(|it| (it.id.clone(), CatalogUse::default())).collect();
    for d in docs.iter().filter(|d| d.doc_type != "receipt" && !matches!(d.status.as_str(), "draft" | "void")) {
        let mut seen: Vec<&str> = Vec::new();
        for line in &d.items {
            let id = match line.catalog_id() {
                id if out.contains_key(id) => id,
                _ => match by_name.get(&plain(line.name.trim())) {
                    Some(id) => id,
                    None => continue,
                },
            };
            let Some(u) = out.get_mut(id) else { continue };
            if !seen.contains(&id) {
                u.docs += 1;
                u.invoices += usize::from(d.doc_type == "invoice");
                seen.push(id);
            }
            if d.issue_date >= u.last {
                u.last = d.issue_date.clone();
                u.last_price = Some(line.price);
            }
            if d.doc_type == "invoice" && !year.is_empty() && d.issue_date.starts_with(year) {
                u.billed_year += line.qty.max(0.0) * line.price;
            }
        }
    }
    out
}

/// Las categorías que se usan, en orden alfabético, con cuántos servicios activos hay en cada una.
pub fn categories(catalog: &[CatalogItem]) -> Vec<(String, usize)> {
    let mut by: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for it in catalog.iter().filter(|it| !it.archived && !it.category.trim().is_empty()) {
        let name = it.category.trim();
        by.entry(plain(name)).or_insert_with(|| (name.to_string(), 0)).1 += 1;
    }
    let mut out: Vec<(String, usize)> = by.into_values().collect();
    out.sort_by(|a, b| locale_cmp_es(&a.0, &b.0));
    out
}

/// Qué se ve de la lista.
#[derive(Debug, Clone, Default)]
pub struct CatalogQuery<'a> {
    /// `all` (los activos), `used`, `unused` o `archived`.
    pub tab: &'a str,
    /// La categoría elegida (vacía: todas).
    pub category: &'a str,
    pub search: &'a str,
    /// `name`, `price_asc`, `price_desc`, `used`, `recent` o `category`.
    pub sort: &'a str,
}

/// Los servicios que casan, ya ordenados.
pub fn shown<'a>(catalog: &'a [CatalogItem], uses: &HashMap<String, CatalogUse>, q: &CatalogQuery) -> Vec<&'a CatalogItem> {
    let (text, cat) = (plain(q.search.trim()), plain(q.category.trim()));
    let docs = |it: &CatalogItem| uses.get(&it.id).map_or(0, |u| u.docs);
    let last = |it: &CatalogItem| uses.get(&it.id).map(|u| u.last.clone()).unwrap_or_default();
    let mut out: Vec<&CatalogItem> = catalog
        .iter()
        .filter(|it| match q.tab {
            "archived" => it.archived,
            "used" => !it.archived && docs(it) > 0,
            "unused" => !it.archived && docs(it) == 0,
            _ => !it.archived,
        })
        .filter(|it| cat.is_empty() || plain(it.category.trim()) == cat)
        .filter(|it| text.is_empty() || plain(&format!("{} {} {}", it.name, it.description, it.category)).contains(&text))
        .collect();
    out.sort_by(|a, b| {
        let by_name = locale_cmp_es(&a.name, &b.name);
        match q.sort {
            "price_asc" => a.price.partial_cmp(&b.price).unwrap_or(Ordering::Equal).then(by_name),
            "price_desc" => b.price.partial_cmp(&a.price).unwrap_or(Ordering::Equal).then(by_name),
            "used" => docs(b).cmp(&docs(a)).then(by_name),
            "recent" => last(b).cmp(&last(a)).then(by_name),
            // Los que no tienen categoría, al final.
            "category" => (a.category.trim().is_empty(), plain(&a.category)).cmp(&(b.category.trim().is_empty(), plain(&b.category))).then(by_name),
            _ => by_name,
        }
    });
    out
}

/// La línea de un documento con este servicio: guarda de qué servicio sale (`catalogId`), su foto y
/// su unidad.
pub fn line_from(it: &CatalogItem) -> Value {
    let mut line = json!({ "id": uid(), "name": it.name, "description": it.description, "qty": 1, "price": it.price, "image": it.image, "catalogId": it.id });
    if !it.unit.is_empty() {
        line["unit"] = json!(it.unit);
    }
    line
}

/// Lo que conviene decir después de poner un servicio en un documento.
#[derive(Debug, Clone, PartialEq)]
pub enum AddNote {
    /// Su precio está en otra moneda.
    Currency { item: String, doc: String },
    /// El documento no llevaba impuesto y el servicio sí: se le puso.
    TaxAdded { label: String, rate: f64 },
}

/// Pone el servicio en el documento: ocupa la única línea si está vacía o va al final. Si el
/// servicio lleva impuesto y el documento (factura o cotización) no tiene ninguno, se le pone `tax`
/// (el de Mi negocio › Facturación).
pub fn add_to_doc(doc: &mut Value, it: &CatalogItem, tax: &Value) -> Vec<AddNote> {
    let mut notes = Vec::new();
    let cur = text_of(doc.get("currency"));
    if !it.currency.is_empty() && !cur.is_empty() && it.currency != cur {
        notes.push(AddNote::Currency { item: it.currency.clone(), doc: cur });
    }
    if !doc.get("items").is_some_and(Value::is_array) {
        doc["items"] = json!([]);
    }
    if let Some(items) = doc["items"].as_array_mut() {
        let blank = items.len() == 1 && text_of(items[0].get("name")).is_empty() && number_of(items[0].get("price")).unwrap_or(0.0) == 0.0;
        if blank {
            *items = vec![line_from(it)];
        } else {
            items.push(line_from(it));
        }
    }
    let taxable = matches!(doc.get("type").and_then(Value::as_str), Some("invoice" | "quote" | "proposal"));
    if it.taxed && taxable && doc.get("tax").is_none_or(Value::is_null) && tax.is_object() {
        doc["tax"] = tax.clone();
        notes.push(AddNote::TaxAdded { label: text_of(tax.get("label")), rate: number_of(tax.get("rate")).unwrap_or(0.0) });
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DocLineItem;

    fn item(id: &str, name: &str, price: f64) -> CatalogItem {
        CatalogItem { id: id.into(), name: name.into(), price, currency: "USD".into(), ..Default::default() }
    }

    #[test]
    fn units_read_like_spanish() {
        assert_eq!(unit_text("hora", 1.0), "hora");
        assert_eq!(unit_text("hora", 2.5), "horas");
        assert_eq!(unit_text("dia", 1.0), "día");
        assert_eq!(unit_text("sesion", 3.0), "sesiones");
        assert_eq!(unit_text("", 3.0), "");
        assert_eq!(unit_text("kilo", 3.0), "kilo", "una unidad que no conoce se deja como está");
        assert_eq!(price_text(&CatalogItem { unit: "hora".into(), ..item("a", "Soporte", 25.0) }), "$25,00 / hora");
        assert_eq!(price_text(&item("a", "Logo", 120.0)), "$120,00");
        assert!(UNITS.iter().map(|u| (u.0, u.1)).eq(UNIT_OPTIONS.iter().copied()), "las dos listas dicen lo mismo");
    }

    #[test]
    fn usage_follows_the_service_even_if_it_is_renamed() {
        let catalog = vec![item("c1", "Página web", 600.0), item("c2", "Logo", 120.0), item("c3", "Nada", 1.0)];
        let line = |name: &str, qty: f64, price: f64, from: &str| {
            let mut l = DocLineItem { name: name.into(), qty, price, ..Default::default() };
            if !from.is_empty() {
                l.extra.insert("catalogId".into(), json!(from));
            }
            l
        };
        let doc = |kind: &str, status: &str, date: &str, items: Vec<DocLineItem>| DocRecord { doc_type: kind.into(), status: status.into(), issue_date: date.into(), items, ..Default::default() };
        let docs = vec![
            // Por el nombre, sin tildes ni mayúsculas, y una sola vez aunque salga en dos líneas.
            doc("invoice", "sent", "2026-03-01", vec![line("PAGINA WEB", 1.0, 500.0, ""), line("Página web", 2.0, 100.0, "")]),
            // Por su id, aunque la línea se llame de otra forma.
            doc("invoice", "paid", "2026-05-01", vec![line("Sitio para la panadería", 1.0, 700.0, "c1")]),
            doc("quote", "sent", "2026-06-01", vec![line("Logo", 1.0, 120.0, "c2")]),
            // Ni el del año pasado suma a lo facturado, ni cuentan borradores, anulados y recibos.
            doc("invoice", "paid", "2025-05-01", vec![line("Logo", 1.0, 90.0, "")]),
            doc("invoice", "draft", "2026-07-01", vec![line("Logo", 1.0, 999.0, "")]),
            doc("invoice", "void", "2026-07-01", vec![line("Logo", 1.0, 999.0, "")]),
            doc("receipt", "sent", "2026-07-01", vec![line("Logo", 1.0, 999.0, "")]),
        ];
        let u = usage(&catalog, &docs, "2026-12-12");
        assert_eq!(u["c1"], CatalogUse { docs: 2, invoices: 2, billed_year: 1400.0, last: "2026-05-01".into(), last_price: Some(700.0) });
        assert_eq!(u["c2"], CatalogUse { docs: 2, invoices: 1, billed_year: 0.0, last: "2026-06-01".into(), last_price: Some(120.0) });
        assert_eq!(u["c3"], CatalogUse::default());
    }

    #[test]
    fn the_list_filters_by_tab_category_and_text() {
        let mut catalog = vec![item("a", "Página web", 600.0), item("b", "Logo", 120.0), item("c", "Soporte", 25.0), item("d", "Viejo", 10.0)];
        catalog[0].category = "Desarrollo".into();
        catalog[1].category = "Diseño".into();
        catalog[2].category = "desarrollo".into();
        catalog[3].archived = true;
        let mut uses = HashMap::new();
        uses.insert("b".to_string(), CatalogUse { docs: 3, last: "2026-01-01".into(), ..Default::default() });
        let ids = |q: CatalogQuery| shown(&catalog, &uses, &q).into_iter().map(|i| i.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(CatalogQuery { tab: "all", ..Default::default() }), ["b", "a", "c"]);
        assert_eq!(ids(CatalogQuery { tab: "archived", ..Default::default() }), ["d"]);
        assert_eq!(ids(CatalogQuery { tab: "used", ..Default::default() }), ["b"]);
        assert_eq!(ids(CatalogQuery { tab: "unused", ..Default::default() }), ["a", "c"]);
        assert_eq!(ids(CatalogQuery { category: "Desarrollo", ..Default::default() }), ["a", "c"]);
        assert_eq!(ids(CatalogQuery { search: "diseno", ..Default::default() }), ["b"], "busca también por la categoría");
        assert_eq!(ids(CatalogQuery { sort: "price_desc", ..Default::default() }), ["a", "b", "c"]);
        assert_eq!(categories(&catalog), vec![("Desarrollo".to_string(), 2), ("Diseño".to_string(), 1)]);
    }

    #[test]
    fn adding_a_service_fills_the_blank_line_and_brings_its_tax() {
        let tax = json!({ "label": "IVA", "rate": 16.0 });
        let mut it = CatalogItem { unit: "hora".into(), taxed: true, image: "storage://negocio/photos/a.png".into(), ..item("c1", "Soporte", 25.0) };
        let mut doc = json!({ "type": "invoice", "currency": "USD", "tax": null, "items": [{ "id": "l", "name": "", "price": 0 }] });
        assert_eq!(add_to_doc(&mut doc, &it, &tax), vec![AddNote::TaxAdded { label: "IVA".into(), rate: 16.0 }]);
        assert_eq!(doc["items"].as_array().map(Vec::len), Some(1));
        assert_eq!((doc["items"][0]["catalogId"].as_str(), doc["items"][0]["unit"].as_str()), (Some("c1"), Some("hora")));
        assert_eq!(doc["items"][0]["image"], "storage://negocio/photos/a.png");
        assert_eq!(doc["tax"], tax);
        // Ya tiene impuesto y otra línea: se añade al final y no se toca lo demás.
        it.currency = "EUR".into();
        doc["tax"] = json!({ "label": "IVA", "rate": 8.0 });
        assert_eq!(add_to_doc(&mut doc, &it, &tax), vec![AddNote::Currency { item: "EUR".into(), doc: "USD".into() }]);
        assert_eq!((doc["items"].as_array().map(Vec::len), doc["tax"]["rate"].as_f64()), (Some(2), Some(8.0)));
    }
}
