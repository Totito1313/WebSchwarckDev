//! Facturas, cotizaciones y propuestas (`src/ui/negocio/screens/Documentos.jsx`): la lista con sus
//! gráficos, las pestañas por estado y el `DataGrid`, y la ficha de cada documento (`Documento`, la
//! ruta `#/documentos/:id`) con sus cifras, líneas, cliente, pagos e historial. Cobrar, convertir en
//! factura y anular se hacen aquí; la hoja (líneas, diseño, enlace e imprimir) se edita en el editor.

use crate::customers::hover_underline;
use crate::shared::stat;
use crate::{ModalKind, SchwarckApp, Section, forms};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use schwarck_core::finance::{DocTotals, round2};
use schwarck_core::models::{
    BASE_CURRENCY, DocEvent, DocLineItem, DocRecord, csv_text, date_text_es, doc_issued, js_number, locale_cmp_es, money,
    short_date_es, sum_base,
};
use schwarck_ui::*;
use std::collections::BTreeMap;

/// Una fila: el documento, su estado calculado (`docStatus`), sus cuentas y el nombre del cliente
/// (`{ id, d, s, t }` de `Documentos.jsx:157`).
#[derive(Clone)]
pub struct DocRow {
    pub d: DocRecord,
    pub s: String,
    pub t: DocTotals,
    pub name: String,
}

/// `ConfirmDialog` de «Anular»: los documentos, el título ya resuelto y si al confirmar se suelta la
/// selección del `DataGrid` (`{ rows, clear }`).
#[derive(Clone, Debug)]
pub struct VoidRequest {
    pub ids: Vec<String>,
    pub title: String,
    pub clear_selection: bool,
}

/// `PLURAL` (con «Documentos» para lo demás, como el enlace de vuelta de la ficha).
pub fn plural(doc_type: &str) -> &'static str {
    match doc_type {
        "invoice" => "Facturas",
        "quote" => "Cotizaciones",
        "proposal" => "Propuestas",
        _ => "Documentos",
    }
}

/// `NEW_WORD`.
fn new_word(doc_type: &str) -> &'static str {
    match doc_type {
        "quote" => "Nueva cotización",
        "proposal" => "Nueva propuesta",
        _ => "Nueva factura",
    }
}

/// `LIST_HASH`: la lista de cada tipo (los recibos viven en Facturas).
pub fn list_section(doc_type: &str) -> Section {
    match doc_type {
        "quote" => Section::Cotizaciones,
        "proposal" => Section::Propuestas,
        _ => Section::Facturas,
    }
}

/// El tipo de documento de cada lista.
pub fn section_doc_type(sec: Section) -> &'static str {
    match sec {
        Section::Propuestas => "proposal",
        Section::Cotizaciones => "quote",
        _ => "invoice",
    }
}

/// `fmt` de `domain.js:31`: el importe en la moneda principal.
fn fmt(v: f64) -> String {
    money(v, BASE_CURRENCY)
}

/// Orden de partida del `DataGrid` (`defaultSort={{ column: 'date', direction: 'descending' }}`).
pub const DEFAULT_SORT: (&str, SortDir) = ("date", SortDir::Desc);

/// `FILTERS[type]`: las pestañas, en su orden.
fn filters(doc_type: &str) -> [(&'static str, &'static str); 5] {
    if doc_type == "invoice" {
        [("all", "Todas"), ("open", "Por cobrar"), ("overdue", "Vencidas"), ("paid", "Pagadas"), ("draft", "Borradores")]
    } else {
        [("all", "Todas"), ("waiting", "Esperando"), ("accepted", "Aceptadas"), ("closed", "Cerradas"), ("draft", "Borradores")]
    }
}

/// La prueba de cada pestaña sobre el estado calculado (`FILTERS` de `Documentos.jsx:24-40`).
pub fn filter_match(key: &str, s: &str) -> bool {
    match key {
        "open" => matches!(s, "pending" | "partial" | "overdue"),
        "overdue" => s == "overdue",
        "paid" => s == "paid",
        "draft" => s == "draft",
        "waiting" => matches!(s, "sent" | "viewed"),
        "accepted" => s == "accepted",
        "closed" => matches!(s, "declined" | "expired" | "void"),
        _ => true,
    }
}

/// `d.dueDate || d.validUntil || ''`.
pub fn due_of(d: &DocRecord) -> &str {
    d.due_date
        .as_deref()
        .filter(|x| !x.is_empty())
        .or_else(|| d.valid_until.as_deref().filter(|x| !x.is_empty()))
        .unwrap_or("")
}

/// Todos los documentos de un tipo, en el orden guardado.
pub fn doc_rows_of(app: &SchwarckApp, doc_type: &str) -> Vec<DocRow> {
    app.snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == doc_type)
        .map(|d| DocRow { s: d.computed_status(), t: d.totals(), name: d.customer_name(&app.snapshot.customers), d: d.clone() })
        .collect()
}

/// Monedas de los documentos en el orden en que aparecen (`new Set(docs.map(({ d }) => d.currency).filter(Boolean))`).
pub fn doc_currencies(rows: &[DocRow]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        if !r.d.currency.is_empty() && !out.contains(&r.d.currency) {
            out.push(r.d.currency.clone());
        }
    }
    out
}

/// `sortValue` de cada columna: los textos con `localeCompare('es', { numeric: true })` y el total
/// por su valor. El orden es estable, así que los empates quedan como estaban.
pub fn sort_rows(rows: &mut [DocRow], (col, dir): (&str, SortDir)) {
    rows.sort_by(|a, b| {
        let ord = match col {
            "number" => locale_cmp_es(&a.d.number, &b.d.number),
            "client" => locale_cmp_es(&forms::plain(&a.name), &forms::plain(&b.name)),
            "due" => locale_cmp_es(due_of(&a.d), due_of(&b.d)),
            "total" => a.t.total.total_cmp(&b.t.total),
            "status" => locale_cmp_es(&a.s, &b.s),
            _ => locale_cmp_es(&a.d.issue_date, &b.d.issue_date),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });
}

/// `shown` del `DataGrid`: la pestaña, la búsqueda (`número cliente título`), la moneda y el orden.
pub fn shown_rows(app: &SchwarckApp, doc_type: &str, q: &str) -> Vec<DocRow> {
    let all = doc_rows_of(app, doc_type);
    let by_currency = doc_currencies(&all).len() > 1 && !app.docs_currency_picked.is_empty();
    let needle = forms::plain(q.trim());
    let mut rows: Vec<DocRow> = all
        .into_iter()
        .filter(|r| filter_match(app.docs_filter, &r.s))
        .filter(|r| needle.is_empty() || forms::plain(&format!("{} {} {}", r.d.number, r.name, r.d.title)).contains(&needle))
        .filter(|r| !by_currency || app.docs_currency_picked.contains(&r.d.currency))
        .collect();
    sort_rows(&mut rows, app.docs_sort);
    rows
}

/// `when` de `Documentos.jsx:319`: «6 dic» para una fecha y «6 dic, 14:05» (hora local) para un instante.
pub fn when_es(iso: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    if iso.len() == 10 {
        return short_date_es(iso);
    }
    let local = chrono::DateTime::parse_from_rfc3339(iso)
        .map(|dt| dt.with_timezone(&chrono::Local).naive_local())
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S%.f"))
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M"))
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(iso, "%Y-%m-%d %H:%M:%S"));
    match local {
        Ok(dt) => format!("{}, {}", short_date_es(&dt.format("%Y-%m-%d").to_string()), dt.format("%H:%M")),
        Err(_) => String::new(),
    }
}

/// Lo que le pasó al documento (`DocHistory`), incluyendo aperturas, firma y rechazo del enlace público.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistKind {
    Created,
    Sent,
    Viewed,
    Accepted,
    Declined,
    Payment,
    Linked,
    Void,
}

fn hist_rank(k: HistKind) -> u8 {
    match k {
        HistKind::Created => 0,
        HistKind::Sent => 1,
        HistKind::Viewed => 2,
        HistKind::Accepted | HistKind::Declined => 3,
        HistKind::Payment => 4,
        HistKind::Linked => 5,
        HistKind::Void => 6,
    }
}

fn hist_sort_key(at: &str) -> String {
    if at.len() == 10 {
        format!("{at}T00:00:00Z")
    } else {
        chrono::DateTime::parse_from_rfc3339(at)
            .map(|dt| dt.with_timezone(&chrono::Utc).to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            .unwrap_or_else(|_| at.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct HistEntry {
    pub at: String,
    pub kind: HistKind,
    pub title: String,
    pub badge: Option<String>,
    pub description: Option<String>,
}

/// `DocHistory` sin lista explícita de eventos (usa `d.extra["pub"]` si está hidratado).
#[cfg(test)]
pub fn doc_history(d: &DocRecord, linked: Option<&DocRecord>) -> Vec<HistEntry> {
    doc_history_with_events(d, linked, &[])
}

/// `DocHistory` de `Documentos.jsx:328`: creado, emitido, eventos públicos (vistas, firma, rechazo),
/// pagos, convertida en factura y anulado, ordenados cronológicamente.
pub fn doc_history_with_events(d: &DocRecord, linked: Option<&DocRecord>, events: &[DocEvent]) -> Vec<HistEntry> {
    fn or<'a>(a: &'a str, b: &'a str) -> &'a str {
        if a.is_empty() { b } else { a }
    }
    let mut items: Vec<HistEntry> = Vec::new();
    let mut add = |at: &str, kind: HistKind, title: String, badge: Option<String>, description: Option<String>| {
        if !at.is_empty() {
            items.push(HistEntry { at: at.to_string(), kind, title, badge, description });
        }
    };
    add(
        or(&d.created_at, &d.issue_date),
        HistKind::Created,
        if d.from_quote.is_empty() { "Creado".into() } else { "Creada desde una cotización".into() },
        None,
        None,
    );
    if !d.number.is_empty() && d.status != "draft" {
        let sent_at = if !d.sent_at.is_empty() {
            d.sent_at.as_str()
        } else if !d.created_at.is_empty() && d.created_at.get(..10) == Some(d.issue_date.as_str()) {
            d.created_at.as_str()
        } else {
            d.issue_date.as_str()
        };
        add(sent_at, HistKind::Sent, format!("Emitido como {}", d.number), None, None);
    }
    if !events.is_empty() {
        for ev in events {
            let at = ev.at();
            match ev.event_type.as_str() {
                "viewed" => add(at, HistKind::Viewed, "Abierta por el cliente".into(), None, None),
                "accepted" => {
                    let who = if ev.actor_name.trim().is_empty() { "Cliente" } else { ev.actor_name.trim() };
                    let how = if ev.mode == "drawn" { "firma dibujada" } else { "firma escrita" };
                    add(at, HistKind::Accepted, "Aceptada y firmada".into(), Some("Firmada".into()), Some(format!("{who} · {how}")));
                }
                "declined" => {
                    let why = ev.reason.trim();
                    add(at, HistKind::Declined, "Rechazada por el cliente".into(), Some("Rechazada".into()), (!why.is_empty()).then(|| why.to_string()));
                }
                _ => {}
            }
        }
    } else if let Some(pub_v) = d.extra.get("pub") {
        let pstr = |k: &str| pub_v.get(k).and_then(serde_json::Value::as_str).unwrap_or_default().trim();
        let viewed = pstr("viewedAt");
        if !viewed.is_empty() {
            let views = pub_v.get("views").and_then(serde_json::Value::as_u64).unwrap_or(1);
            let desc = (views > 1).then(|| format!("Vista {views} veces"));
            add(viewed, HistKind::Viewed, "Abierta por el cliente".into(), None, desc);
        }
        let accepted = pstr("acceptedAt");
        if !accepted.is_empty() {
            let who = pstr("name");
            let who = if who.is_empty() { "Cliente" } else { who };
            let how = if pstr("mode") == "drawn" { "firma dibujada" } else { "firma escrita" };
            add(accepted, HistKind::Accepted, "Aceptada y firmada".into(), Some("Firmada".into()), Some(format!("{who} · {how}")));
        }
        let declined = pstr("declinedAt");
        if !declined.is_empty() {
            let why = pstr("reason");
            add(declined, HistKind::Declined, "Rechazada por el cliente".into(), Some("Rechazada".into()), (!why.is_empty()).then(|| why.to_string()));
        }
    }
    for p in &d.payments {
        let parts: Vec<String> = [p.method.clone(), if p.rate != 0.0 { format!("tasa {}", js_number(p.rate)) } else { String::new() }]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
        add(
            &p.date,
            HistKind::Payment,
            "Pago recibido".into(),
            Some(money(p.amount, &d.currency)),
            (!parts.is_empty()).then(|| parts.join(" · ")),
        );
    }
    if let Some(l) = linked {
        let n = if l.number.is_empty() { "factura" } else { l.number.as_str() };
        add(or(&l.created_at, &l.issue_date), HistKind::Linked, format!("Convertida en {n}"), None, None);
    }
    if d.status == "void" {
        add(or(&d.updated_at, &d.issue_date), HistKind::Void, "Anulado".into(), None, None);
    }
    items.sort_by(|a, b| hist_sort_key(&a.at).cmp(&hist_sort_key(&b.at)).then_with(|| hist_rank(a.kind).cmp(&hist_rank(b.kind))));
    items
}

/// Filas de la leyenda del `DonutChart` con su foco al pasar (en unísono con el anillo).
fn legend_rows(
    prefix: &'static str,
    parts: &[DonutPart],
    active: Option<usize>,
    fmt_val: &dyn Fn(f64) -> String,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Vec<AnyElement> {
    legend_rows_max(prefix, parts, 5, active, fmt_val, p, cx)
}

/// La leyenda del anillo con su `max` (como `foldParts(parts, max)`).
pub(crate) fn legend_rows_max(
    prefix: &'static str,
    parts: &[DonutPart],
    max: usize,
    active: Option<usize>,
    fmt_val: &dyn Fn(f64) -> String,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Vec<AnyElement> {
    let folded = fold_parts(parts, max, p);
    let total: f64 = folded.iter().map(|x| x.1).sum();
    folded
        .into_iter()
        .enumerate()
        .map(|(i, (label, val, col))| {
            let pct = if total > 0.0 { (val / total * 100.0).round() as u32 } else { 0 };
            div()
                .id(ElementId::Name(format!("{prefix}-row-{i}").into()))
                .flex()
                .items_center()
                .gap_token(Space::S)
                .px(px(6.0))
                .py_token(Space::Xs)
                .rounded_token(Radius::Sm)
                .text_sm()
                .when(active == Some(i), |d| d.bg(p.surface_secondary))
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    if *h && this.docs_donut_focus != Some(i) {
                        this.docs_donut_focus = Some(i);
                        cx.notify();
                    }
                }))
                .child(div().flex_none().size(px(10.0)).rounded(px(3.0)).bg(col))
                .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.fg).child(label))
                .child(div().flex_none().text_color(p.fg).child(fmt_val(val)))
                .child(div().flex_none().w(px(40.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct} %")))
                .into_any_element()
        })
        .collect()
}

/* ── La lista (`Documentos`) ───────────────────────────────────────────── */

pub fn render_documents(app: &SchwarckApp, doc_type: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    if let Some(id) = app.doc_page.clone() {
        return render_doc_page(app, &id, p, cx);
    }
    let invoice = doc_type == "invoice";
    let all = doc_rows_of(app, doc_type);

    let q = app.in_ventas_search.read(cx).value().to_string();
    let rows = shown_rows(app, doc_type, &q);
    let currencies = doc_currencies(&all);
    let cur_n = if currencies.len() > 1 { app.docs_currency_picked.len() } else { 0 };
    let due_label = if invoice { "Vence" } else { "Válida hasta" };
    let filtering = app.docs_filter != "all" || cur_n > 0 || !q.trim().is_empty();

    // `${counted} emitidas · ${fmt(total)}` (+ «otras monedas» si alguna no se puede pasar) y, en
    // facturas, lo que falta por cobrar; al filtrar, el contador va aquí en el subtítulo.
    let counted: Vec<&DocRow> = all.iter().filter(|r| r.d.status != "draft" && r.d.status != "void").collect();
    let (sum, skipped) = sum_base(counted.iter().map(|r| (&r.d, r.t.total)));
    let mut description = format!("{} emitidas · {}{}", counted.len(), fmt(sum), if skipped > 0 { " + otras monedas" } else { "" });
    if invoice {
        let (due, _) = sum_base(counted.iter().filter(|r| r.t.due > 0.004).map(|r| (&r.d, r.t.due)));
        description.push_str(&format!(" · {} por cobrar", fmt(due)));
    }
    if filtering && !all.is_empty() {
        description.push_str(&format!(" · se ven {} de {}", rows.len(), all.len()));
    }

    let new_btn = |id: &'static str, ico: Option<IconName>, cx: &mut Context<SchwarckApp>| -> AnyElement {
        hero_button_md(id, ico, new_word(doc_type), BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.create_and_edit_doc(doc_type, cx)))
            .into_any_element()
    };
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::Xl)
        .child(
            PageHeader::new(plural(doc_type), p)
                .eyebrow("VENTAS")
                .description(description)
                .action(new_btn("dc-new", Some(IconName::Plus), cx)),
        );

    if all.is_empty() {
        return page
            .child(empty_state(
                IconName::FileText,
                format!("Todavía no hay {}", plural(doc_type).to_lowercase()),
                "Se numeran solas por tipo y año, y se comparten con un enlace para ver, pagar o firmar.",
                Some(new_btn("dc-emp", Some(IconName::Plus), cx)),
                p,
            ))
            .into_any_element();
    }

    let mut page = page;
    if all.iter().any(|r| doc_issued(&r.d)) {
        page = page.child(sales_charts(app, doc_type, &all, p, cx));
    }

    // `Tabs` en píldora con la cuenta de cada pestaña.
    let defs = filters(doc_type);
    let tab_specs: Vec<TabSpec> = defs
        .iter()
        .map(|&(k, label)| {
            let n = all.iter().filter(|r| filter_match(k, &r.s)).count();
            TabSpec::new(k, label).badge(n.to_string())
        })
        .collect();
    let tabs = Tabs::new(&app.tabs_reg, "docs-filter-tabs", tab_specs, app.docs_filter, p)
        .on_pick(crate::shared::cb1(cx, |this, k: &'static str, _w, cx| {
            this.docs_filter = k;
            cx.notify();
        }));

    // Las pestañas de estado, «Moneda», «Orden», «Columnas» y el buscador en `Toolbar`.
    let mut filter_btns: Vec<AnyElement> = Vec::new();

    if currencies.len() > 1 {
        let cur_items: Vec<MenuItem> = currencies
            .iter()
            .map(|code| MenuItem::new(code.clone(), code.clone()).selected(app.docs_currency_picked.contains(code)))
            .collect();
        filter_btns.push(crate::shared::filter_menu(
            app,
            "docs-moneda",
            IconName::Funnel,
            "Moneda",
            cur_n > 0,
            cur_n,
            None,
            MenuPlacement::BelowEnd,
            208.0,
            false,
            cur_items,
            |this, code, _w, cx| this.toggle_docs_currency(code, cx),
            p,
            cx,
        ));
    }

    let sortable: [(&'static str, &'static str); 6] =
        [("number", "Número"), ("client", "Cliente"), ("date", "Fecha"), ("due", due_label), ("total", "Total"), ("status", "Estado")];
    let mut ord_items: Vec<MenuItem> = Vec::new();
    for (col, label) in sortable {
        for (dir, arrow, tag) in [(SortDir::Asc, "↑", "asc"), (SortDir::Desc, "↓", "desc")] {
            ord_items.push(
                MenuItem::new(format!("{col}:{tag}"), label)
                    .trailing(arrow)
                    .selected(app.docs_sort == (col, dir)),
            );
        }
    }
    filter_btns.push(crate::shared::filter_menu(
        app,
        "docs-orden",
        IconName::ArrowUpArrowDown,
        "Orden",
        true,
        0,
        None,
        MenuPlacement::BelowEnd,
        224.0,
        true,
        ord_items,
        |this, key, _w, cx| {
            if let Some((col, tag)) = key.split_once(':') {
                let c = match col {
                    "number" => "number",
                    "client" => "client",
                    "due" => "due",
                    "total" => "total",
                    "status" => "status",
                    _ => "date",
                };
                let d = if tag == "asc" { SortDir::Asc } else { SortDir::Desc };
                this.docs_sort = (c, d);
                cx.notify();
            }
        },
        p,
        cx,
    ));

    let col_items = vec![
        MenuItem::new("date", "Fecha").selected(app.docs_show_date),
        MenuItem::new("due", due_label).selected(app.docs_show_due),
    ];
    filter_btns.push(crate::shared::filter_menu(
        app,
        "docs-columnas",
        IconName::LayoutColumns,
        "Columnas",
        false,
        0,
        Some("Mostrar".into()),
        MenuPlacement::BelowEnd,
        208.0,
        false,
        col_items,
        |this, k, _w, cx| {
            match k {
                "date" => this.docs_show_date = !this.docs_show_date,
                "due" => this.docs_show_due = !this.docs_show_due,
                _ => {}
            }
            cx.notify();
        },
        p,
        cx,
    ));
    if cur_n > 0 || !q.is_empty() {
        filter_btns.push(
            hero_button("dc-clr-all", "Quitar filtros", BtnVariant::Ghost, p)
                .on_click(cx.listener(|this, _ev, w, cx| {
                    this.docs_currency_picked.clear();
                    this.in_ventas_search.update(cx, |s, cx| s.set_value("", w, cx));
                    cx.notify();
                }))
                .into_any_element(),
        );
    }
    let toolbar = Toolbar::new("dc-toolbar")
        .left(tabs)
        .filters(filter_btns)
        .search(crate::shared::search_field(app, "dc-q-clr", SearchWidth::Sm, p, cx));

    page.child(render_grid(app, doc_type, rows, toolbar, p, cx)).into_any_element()
}

/// `SalesCharts` de `Documentos.jsx:47`: en facturas, lo facturado y lo cobrado de cada mes y cómo
/// están; en cotizaciones y propuestas, cuántas se mandaron y aceptaron, y en qué quedaron.
fn sales_charts(app: &SchwarckApp, doc_type: &str, rows: &[DocRow], p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let wide = app.view_w >= 1024.0;
    let months = &app.snapshot.monthly_12m;
    let labels: Vec<String> = months.iter().map(|m| m.label.clone()).collect();
    let hover_cols: Vec<AnyElement> = (0..labels.len())
        .map(|i| {
            div()
                .id(ElementId::Name(format!("dc-ch-hv-{i}").into()))
                .flex_1()
                .h_full()
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    if *h && this.docs_chart_focus != Some(i) {
                        this.docs_chart_focus = Some(i);
                        cx.notify();
                    }
                }))
                .into_any_element()
        })
        .collect();
    let chart_wrap = |id: &'static str, chart: Div, cx: &mut Context<SchwarckApp>| {
        div()
            .id(id)
            .w_full()
            .on_hover(cx.listener(|this, h: &bool, _w, cx| {
                if !*h && this.docs_chart_focus.is_some() {
                    this.docs_chart_focus = None;
                    cx.notify();
                }
            }))
            .child(chart)
    };
    let donut_wrap = |id: &'static str, donut: Div, cx: &mut Context<SchwarckApp>| {
        div()
            .id(id)
            .w_full()
            .on_hover(cx.listener(|this, h: &bool, _w, cx| {
                if !*h && this.docs_donut_focus.is_some() {
                    this.docs_donut_focus = None;
                    cx.notify();
                }
            }))
            .child(donut)
    };

    let (chart_card, donut_card) = if doc_type == "invoice" {
        // `billedAndCollected` y las partes del anillo: pagadas (todo), vencidas (lo que falta) y,
        // en las demás con saldo, lo cobrado y lo que falta.
        let (mut paid, mut open, mut overdue) = (0.0, 0.0, 0.0);
        for r in rows.iter().filter(|r| doc_issued(&r.d)) {
            if r.s == "paid" {
                if r.t.total != 0.0 {
                    paid += sum_base([(&r.d, r.t.total)]).0;
                }
            } else if r.s == "overdue" {
                overdue += sum_base([(&r.d, r.t.due)]).0;
            } else if r.t.due > 0.004 {
                open += sum_base([(&r.d, r.t.due)]).0;
                paid += sum_base([(&r.d, r.t.paid)]).0;
            }
        }
        let parts = vec![
            DonutPart { label: "Cobrado".into(), value: paid, color: Some(p.success) },
            DonutPart { label: "Por cobrar".into(), value: open, color: Some(p.warning) },
            DonutPart { label: "Vencido".into(), value: overdue, color: Some(p.danger) },
        ];
        let chart = composed_chart_smooth(
            Some((&app.chart_hover_reg, "docs-inv-chart")),
            labels,
            vec![
                ChartSeries { name: "Facturado".into(), kind: SeriesKind::Bar, color: p.cat_other, values: months.iter().map(|m| m.billed).collect() },
                ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Bar, color: p.chart_in, values: months.iter().map(|m| m.collected).collect() },
            ],
            200.0,
            false,
            app.docs_chart_focus,
            hover_cols,
            vec![],
            "$",
            "",
            p,
        );
        let money_fmt = |v: f64| money(v, BASE_CURRENCY);
        let legend = legend_rows("dc-dn", &parts, app.docs_donut_focus, &money_fmt, p, cx);
        let donut = donut_chart_fmt(&parts, "Emitido", None, 140.0, DonutLayout::Stack, app.docs_donut_focus, legend, &money_fmt, p);
        (
            widget_pro(
                "Facturado y cobrado",
                Some(format!("Últimos 12 meses, en {BASE_CURRENCY}").into()),
                None,
                false,
                chart_wrap("dc-inv-ch-outer", chart, cx),
                p,
            ),
            widget_pro("Cómo están", Some("Lo emitido, por estado".into()), None, false, donut_wrap("dc-inv-dn-outer", donut, cx), p),
        )
    } else {
        let month_of = |d: &DocRecord| d.issue_date.get(..7).unwrap_or("").to_string();
        let sent: Vec<f64> = months.iter().map(|m| rows.iter().filter(|r| doc_issued(&r.d) && month_of(&r.d) == m.key).count() as f64).collect();
        let accepted_m: Vec<f64> = months.iter().map(|m| rows.iter().filter(|r| r.s == "accepted" && month_of(&r.d) == m.key).count() as f64).collect();
        let count = |f: &dyn Fn(&str) -> bool| rows.iter().filter(|r| doc_issued(&r.d) && f(&r.s)).count();
        let accepted = count(&|s| s == "accepted");
        let lost = count(&|s| matches!(s, "declined" | "expired"));
        let waiting = count(&|s| matches!(s, "sent" | "viewed" | "issued" | "pending"));
        let rate_desc = if accepted + lost > 0 {
            format!("{} % aceptadas de las cerradas", (accepted as f64 / (accepted + lost) as f64 * 100.0).round() as i64)
        } else {
            "Aún ninguna cerrada".to_string()
        };
        let parts = vec![
            DonutPart { label: "Aceptadas".into(), value: accepted as f64, color: Some(p.success) },
            DonutPart { label: "Esperando".into(), value: waiting as f64, color: Some(p.accent) },
            DonutPart { label: "Rechazadas o caducadas".into(), value: lost as f64, color: Some(p.danger) },
        ];
        let chart = composed_chart_smooth(
            Some((&app.chart_hover_reg, "docs-quote-chart")),
            labels,
            vec![
                ChartSeries { name: "Enviadas".into(), kind: SeriesKind::Bar, color: p.cat_other, values: sent },
                ChartSeries { name: "Aceptadas".into(), kind: SeriesKind::Bar, color: p.success, values: accepted_m },
            ],
            200.0,
            false,
            app.docs_chart_focus,
            hover_cols,
            vec![],
            "",
            "",
            p,
        );
        let count_fmt = |v: f64| js_number(v);
        let legend = legend_rows("dc-dn", &parts, app.docs_donut_focus, &count_fmt, p, cx);
        let donut = donut_chart_fmt(&parts, "Enviadas", None, 140.0, DonutLayout::Stack, app.docs_donut_focus, legend, &count_fmt, p);
        (
            widget_pro(
                "Enviadas y aceptadas",
                Some("Por mes de emisión, en los últimos 12 meses".into()),
                None,
                false,
                chart_wrap("dc-qt-ch-outer", chart, cx),
                p,
            ),
            widget_pro("En qué quedaron", Some(rate_desc.into()), None, false, donut_wrap("dc-qt-dn-outer", donut, cx), p),
        )
    };

    // `grid gap-4 lg:grid-cols-3` con el gráfico en `lg:col-span-2`.
    if wide {
        div().w_full().grid().grid_cols(3).gap_token(Space::L).child(chart_card.col_span(2)).child(donut_card)
    } else {
        div().w_full().flex().flex_col().gap_token(Space::L).child(chart_card).child(donut_card)
    }
}

fn render_grid(app: &SchwarckApp, doc_type: &'static str, rows: Vec<DocRow>, toolbar: Toolbar, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let invoice = doc_type == "invoice";
    let all_ids: Vec<String> = rows.iter().map(|r| r.d.id.clone()).collect();
    let sel_n = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
    let (sort_col, sort_dir) = app.docs_sort;
    let sorted_by = |col: &str| (sort_col == col).then_some(sort_dir);
    const W_NUM: f32 = 132.0;
    const W_DATE: f32 = 104.0;
    const W_DUE: f32 = 124.0;
    const W_TOTAL: f32 = 148.0;
    const W_STATUS: f32 = 148.0;

    let sel_state = if sel_n > 0 && sel_n == all_ids.len() {
        CheckState::Checked
    } else if sel_n > 0 {
        CheckState::Indeterminate
    } else {
        CheckState::Unchecked
    };
    let mut headers: Vec<AnyElement> = vec![
        list_select_header(
            "dc-sel-all",
            sel_state,
            crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_all(&all_ids, cx)),
            p,
        ),
        grid_col_header("dc-s-num", "Número", Some(W_NUM), false, sorted_by("number"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("number", cx)))
            .into_any_element(),
        grid_col_header("dc-s-cli", "Cliente", None, false, sorted_by("client"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("client", cx)))
            .into_any_element(),
    ];
    if app.docs_show_date {
        headers.push(
            grid_col_header("dc-s-date", "Fecha", Some(W_DATE), false, sorted_by("date"), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("date", cx)))
                .into_any_element(),
        );
    }
    if app.docs_show_due {
        headers.push(
            grid_col_header("dc-s-due", if invoice { "Vence" } else { "Válida hasta" }, Some(W_DUE), false, sorted_by("due"), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("due", cx)))
                .into_any_element(),
        );
    }
    headers.push(
        grid_col_header("dc-s-tot", "Total", Some(W_TOTAL), true, sorted_by("total"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("total", cx)))
            .into_any_element(),
    );
    headers.push(
        grid_col_header("dc-s-st", "Estado", Some(W_STATUS), false, sorted_by("status"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_docs_sort("status", cx)))
            .into_any_element(),
    );
    headers.push(list_actions_header());

    let n_rows = rows.len();
    let row_els: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(ri, r)| {
            let d = &r.d;
            let is_sel = app.selected_ids.contains(&d.id);
            let menu_open = app.doc_row_menu.as_deref() == Some(d.id.as_str());
            let (st_label, st_tone) = forms::doc_status(&r.s);
            let did_sel = d.id.clone();
            let mut cells: Vec<AnyElement> = vec![
                list_select_cell(
                    ElementId::Name(format!("dc-chk-{}", d.id).into()),
                    is_sel,
                    crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_id(&did_sel, cx)),
                    p,
                ),
                // `font-medium` con el número, o «Borrador» apagado.
                div()
                    .w(px(W_NUM))
                    .flex_none()
                    .px(px(14.0))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if d.number.is_empty() { p.muted } else { p.fg })
                    .child(if d.number.is_empty() { "Borrador".to_string() } else { d.number.clone() })
                    .into_any_element(),
                // `Person` + el nombre truncado.
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap_token(Space::S)
                    .child(person_avatar(&r.name, p))
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.fg).child(
                        if d.doc_type == "proposal" && !d.title.trim().is_empty() {
                            format!("{} · {}", r.name, d.title.trim())
                        } else {
                            r.name.clone()
                        }
                    ))
                    .into_any_element(),
            ];
            if app.docs_show_date {
                cells.push(div().w(px(W_DATE)).flex_none().px(px(14.0)).truncate().text_color(p.muted).child(short_date_es(&d.issue_date)).into_any_element());
            }
            if app.docs_show_due {
                let due = due_of(d);
                let shown = if due.is_empty() { String::new() } else { short_date_es(due) };
                cells.push(
                    div()
                        .w(px(W_DUE))
                        .flex_none()
                        .px(px(14.0))
                        .truncate()
                        .text_color(p.muted)
                        .child(if shown.is_empty() { "—".to_string() } else { shown })
                        .into_any_element(),
                );
            }
            // El total y, en facturas a medio pagar, «faltan …» debajo (`block text-xs text-muted`).
            let mut total = div()
                .w(px(W_TOTAL))
                .flex_none()
                .px(px(14.0))
                .flex()
                .flex_col()
                .items_end()
                .text_color(p.fg)
                .child(money(r.t.total, &d.currency));
            if invoice && r.t.paid > 0.0 && r.t.due > 0.004 {
                total = total.child(div().text_xs().text_color(p.muted).child(format!("faltan {}", money(r.t.due, &d.currency))));
            }
            cells.push(total.into_any_element());
            let status_el: AnyElement = if invoice {
                StatusPill::read_only(format!("doc-{}", d.id), st_label, st_tone, p).into_any_element()
            } else {
                let did_st = d.id.clone();
                let void_title = format!("¿Anular {}?", if d.number.is_empty() { "el borrador" } else { d.number.as_str() });
                let cur_override = (r.s == "expired").then_some((st_label, st_tone));
                crate::shared::status_menu_w(
                    app,
                    format!("doc-{}", d.id),
                    &r.s,
                    cur_override,
                    forms::PROPOSAL_STATUS_CHOICES,
                    MenuPlacement::BelowEnd,
                    move |this, k, _w, cx| match k {
                        "void" => this.request_void(
                            VoidRequest { ids: vec![did_st.clone()], title: void_title.clone(), clear_selection: false },
                            cx,
                        ),
                        "draft" => this.set_doc_status_toast(&did_st, "draft", "Volvió a borrador.", Tone::Default, cx),
                        "sent" => this.set_doc_status_toast(&did_st, "sent", "Marcada como enviada.", Tone::Accent, cx),
                        "viewed" => this.set_doc_status_toast(&did_st, "viewed", "Marcada como vista.", Tone::Accent, cx),
                        "accepted" => this.set_doc_status_toast(&did_st, "accepted", "Marcada como aceptada.", Tone::Success, cx),
                        "declined" => this.set_doc_status_toast(&did_st, "declined", "Marcada como rechazada.", Tone::Danger, cx),
                        _ => {}
                    },
                    p,
                    cx,
                )
            };
            cells.push(div().w(px(W_STATUS)).flex_none().px(px(14.0)).child(status_el).into_any_element());

            let did_menu = d.id.clone();
            let mut menu_cell = div().relative().w(px(48.0)).flex_none().flex().justify_end().child(
                icon_button(ElementId::Name(format!("dc-m-{}", d.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.active_combobox = None;
                        this.doc_row_menu = if this.doc_row_menu.as_deref() == Some(did_menu.as_str()) {
                            None
                        } else {
                            this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                            Some(did_menu.clone())
                        };
                        cx.notify();
                    })),
            );
            if menu_open {
                menu_cell = menu_cell.child(
                    div()
                        .absolute()
                        .top(px(34.0))
                        .right(px(0.0))
                        .child(context_menu_popover_flip(app.context_menu_seq, None, row_menu_items(&r, invoice, p, cx), 208.0, 36.0, p)),
                );
            }
            cells.push(menu_cell.into_any_element());

            let did_open = d.id.clone();
            let did_rclick = d.id.clone();
            data_grid_row_at(ri, n_rows, ElementId::Name(format!("dc-row-{}", d.id).into()), is_sel, cells, p)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&did_open, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                    cx.stop_propagation();
                    this.active_combobox = None;
                    this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                    this.doc_row_menu = Some(did_rclick.clone());
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();

    ListView::new("dc-list-x", p)
        .toolbar(toolbar)
        .min_width(740.0)
        .headers(headers)
        .rows(row_els)
        .empty_message("No hay nada con esos filtros.")
        .into_any_element()
}

/// `rowMenu` de `Documentos.jsx:173-181`.
fn row_menu_items(r: &DocRow, invoice: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let d = &r.d;
    let id = d.id.clone();
    let item = |key: &str, ico: IconName, label: &'static str, danger: bool| {
        dropdown_item(ElementId::Name(format!("dcm-{key}-{}", d.id).into()), Some(ico), label, None, None, danger, p)
    };
    let mut items: Vec<AnyElement> = Vec::new();
    let i_open = id.clone();
    items.push(
        item("op", IconName::FileText, "Abrir la ficha", false)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.doc_row_menu = None;
                this.open_doc(&i_open, cx);
            }))
            .into_any_element(),
    );
    let i_edit = id.clone();
    items.push(
        item("ed", IconName::ArrowUpRightFromSquare, "Editar", false)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.doc_row_menu = None;
                this.open_doc_editor(&i_edit, cx);
            }))
            .into_any_element(),
    );
    if invoice && r.t.due > 0.004 && d.status != "void" {
        let i_pay = id.clone();
        items.push(
            item("pay", IconName::CircleDollar, "Registrar pago", false)
                .on_click(cx.listener(move |this, _ev, w, cx| {
                    this.doc_row_menu = None;
                    this.open_payment(&i_pay, w, cx);
                }))
                .into_any_element(),
        );
    }
    if !invoice && d.invoice_id.is_empty() && !matches!(r.s.as_str(), "void" | "declined" | "expired") {
        let i_conv = id.clone();
        items.push(
            item("cv", IconName::FileText, "Convertir en factura", false)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.doc_row_menu = None;
                    this.convert_and_open(&i_conv, false, cx);
                }))
                .into_any_element(),
        );
    }
    if invoice && d.status != "void" {
        let i_next = id.clone();
        items.push(
            item("next", IconName::Calendar, "Repetir el mes que viene", false)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.doc_row_menu = None;
                    this.repeat_next_month(&i_next, cx);
                }))
                .into_any_element(),
        );
    }
    let i_dup = id.clone();
    items.push(
        item("dup", IconName::Copy, "Duplicar", false)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.doc_row_menu = None;
                this.duplicate_doc(&i_dup, cx);
            }))
            .into_any_element(),
    );
    let i_pdf = id.clone();
    items.push(
        item("pdf", IconName::Printer, "Ver en PDF", false)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.doc_row_menu = None;
                this.export_and_open_pdf(&i_pdf, cx);
            }))
            .into_any_element(),
    );
    let number = item("num", IconName::Copy, "Copiar el número", false);
    items.push(if d.number.is_empty() {
        // `isDisabled`: opacidad 50 % y sin respuesta al pasar ni al pulsar.
        number.opacity(0.5).cursor_default().hover(|s| s.bg(Palette::transparent())).into_any_element()
    } else {
        let n = d.number.clone();
        number
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.doc_row_menu = None;
                this.copy_with_toast(n.clone(), format!("{n} copiado"), cx);
            }))
            .into_any_element()
    });
    items.push(div().my(px(3.0)).child(separator_h(p)).into_any_element());
    if d.status != "void" {
        let i_void = id.clone();
        let title = format!("¿Anular {}?", if d.number.is_empty() { "el borrador" } else { d.number.as_str() });
        items.push(
            item("void", IconName::Xmark, "Anular", true)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.doc_row_menu = None;
                    this.request_void(VoidRequest { ids: vec![i_void.clone()], title: title.clone(), clear_selection: false }, cx);
                }))
                .into_any_element(),
        );
    } else {
        let i_draft = id.clone();
        items.push(
            item("draft", IconName::ArrowLeft, "Volver a borrador", false)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.doc_row_menu = None;
                    this.set_doc_status_toast(&i_draft, "draft", "Volvió a borrador.", Tone::Default, cx);
                }))
                .into_any_element(),
        );
    }
    items
}

/* ── La ficha (`Documento`, `Documentos.jsx:418-559`) ──────────────────── */

pub fn render_doc_page(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(d) = app.snapshot.docs.iter().find(|x| x.id == id).cloned() else {
        return div()
            .w_full()
            .child(empty_state(
                IconName::FileText,
                "Ese documento ya no existe",
                "",
                Some(
                    hero_button_md("dc-gone", None, "Ver facturas", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Facturas, cx)))
                        .into_any_element(),
                ),
                p,
            ))
            .into_any_element();
    };
    let s = d.computed_status();
    let (st_label, st_tone) = forms::doc_status(&s);
    let t = d.totals();
    let cur = d.currency.clone();
    let name = d.customer_name(&app.snapshot.customers);
    let linked: Option<DocRecord> =
        (!d.invoice_id.is_empty()).then(|| app.snapshot.docs.iter().find(|x| x.id == d.invoice_id).cloned()).flatten();
    let wide = app.view_w >= 1024.0;

    // `PageHeader`: la palabra del tipo, el título (o el número) con su `StatusChip size="md"`, el
    // cliente con la fecha y las acciones.
    let title = if d.doc_type == "proposal" && !d.title.is_empty() {
        d.title.clone()
    } else if d.number.is_empty() {
        "Borrador".to_string()
    } else {
        d.number.clone()
    };
    let eyebrow_txt = if d.doc_type == "proposal" && !d.title.is_empty() && !d.number.is_empty() {
        format!("{} · {}", d.type_label(), d.number)
    } else {
        d.type_label().to_string()
    };
    let header = PageHeader::new(title, p)
        .back("dc-back", plural(&d.doc_type), crate::shared::cb0(cx, |this, w, cx| this.close_doc_page(w, cx)))
        .eyebrow(eyebrow_txt)
        .badge(hero_chip_sized(st_label, st_tone, ChipVariant::Soft, ChipSize::Md, None, false, p))
        .description(format!("{name} · {}", date_text_es(&d.issue_date)))
        .action(doc_actions(app, &d, &s, &t, linked.as_ref(), p, cx));

    // Las cifras (`grid-cols-2 lg:grid-cols-4` en facturas, `3` en propuestas/cotizaciones sin huecos).
    let total_sub = match &d.equiv {
        Some(e) if e.rate != 0.0 => {
            let strong = schwarck_core::editor::strongest(&cur, &e.currency);
            let weak = if strong == cur { e.currency.as_str() } else { cur.as_str() };
            format!("1 {strong} = {} {weak}", js_number(e.rate))
        }
        _ => cur.clone(),
    };
    let is_invoice = d.doc_type == "invoice";
    let mut stats = div().w_full().grid().grid_cols(if wide { if is_invoice { 4 } else { 3 } } else { 2 }).gap_token(Space::M).child(stat("Total", money(t.total, &cur), total_sub, None, p));
    if is_invoice {
        let due_date = d.due_date.clone().unwrap_or_default();
        stats = stats
            .child(stat("Cobrado", money(t.paid, &cur), crate::shared::count_text(d.payments.len(), "pago", "pagos"), None, p))
            .child(stat(
                "Falta",
                money(t.due, &cur),
                if due_date.is_empty() { "Sin vencimiento".into() } else { format!("Vence el {}", short_date_es(&due_date)) },
                (s == "overdue").then_some(Tone::Danger),
                p,
            ));
    } else {
        let valid = d.valid_until.clone().unwrap_or_default();
        stats = stats.child(stat(
            "Válida hasta",
            if valid.is_empty() { "—".to_string() } else { short_date_es(&valid) },
            if s == "expired" { "Ya caducó" } else { "Hasta la medianoche de Venezuela" },
            None,
            p,
        ));
    }
    let pub_v = d.extra.get("pub");
    let pstr = |k: &str| pub_v.and_then(|v| v.get(k)).and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string();
    let accepted_at = pstr("acceptedAt");
    let declined_at = pstr("declinedAt");
    let signer_name = pstr("name");
    let decline_reason = pstr("reason");
    let views = pub_v.and_then(|v| v.get("views")).and_then(serde_json::Value::as_u64).unwrap_or(0) as usize;
    let last_view = {
        let lv = pstr("lastViewAt");
        if lv.is_empty() { pstr("viewedAt") } else { lv }
    };
    let (cli_val, cli_sub, cli_tone, cli_ico) = if !accepted_at.is_empty() {
        let who = if signer_name.is_empty() { "Firmada".to_string() } else { signer_name.clone() };
        ("Aceptada", format!("{who} · {}", when_es(&accepted_at)), Some(Tone::Success), IconName::CircleCheck)
    } else if !declined_at.is_empty() {
        ("Rechazada", format!("El {}", when_es(&declined_at)), Some(Tone::Danger), IconName::Xmark)
    } else if views > 0 {
        let sub = format!("{} · {}", crate::shared::count_text(views, "vez", "veces"), when_es(&last_view));
        ("Abierta", sub, Some(Tone::Accent), IconName::Eye)
    } else {
        ("Sin abrir", if d.has_share() { "Tiene enlace".to_string() } else { "Sin enlace compartido".to_string() }, None, IconName::Eye)
    };
    stats = stats.child(stat("El cliente", cli_val, cli_sub, cli_tone, p).icon(cli_ico));

    let lines: Vec<&DocLineItem> = d.items.iter().filter(|it| !it.name.is_empty() || it.price != 0.0).collect();
    let lines_panel = panel("Líneas", None, None, lines_body(app, &d, &lines, &t, p), p);

    // Panel «Cliente»: nombre, empresa, contacto, dirección y «Ver ficha».
    let snap = d.customer.clone().unwrap_or_default();
    let contact: Vec<String> = [snap.email, snap.phone, snap.tax_id].into_iter().filter(|x| !x.is_empty()).collect();
    let see_client = (!d.customer_id.is_empty()).then(|| {
        let cid = d.customer_id.clone();
        hero_button_ex("dc-see-client", "Ver ficha", BtnVariant::Ghost, BtnSize::Sm, false, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.open_customer(&cid, cx)))
            .into_any_element()
    });
    let client_body = client_info_body(name.clone(), snap.company, contact.join(" · "), snap.address, see_client, p);
    let mut side = div().flex().flex_col().gap_token(Space::L).min_w(px(0.0)).child(panel("Cliente", None, None, client_body, p));

    if !accepted_at.is_empty() {
        let drawn = d.pub_signature_uri().and_then(|u| crate::shared::photo_contain(app, &u, 260.0, 88.0));
        let sub = if signer_name.is_empty() { crate::doc_sheet::stamp_text(&accepted_at) } else { format!("{signer_name} · {}", crate::doc_sheet::stamp_text(&accepted_at)) };
        side = side.child(panel("Firma del cliente", None, None, doc_response_card(true, "Aceptada y firmada", drawn, Some(signer_name), None, sub, p), p));
    } else if !declined_at.is_empty() {
        let card = doc_response_card(false, "Rechazada", None, None, (!decline_reason.is_empty()).then_some(decline_reason), format!("El {}", crate::doc_sheet::stamp_text(&declined_at)), p);
        side = side.child(panel("Respuesta del cliente", None, None, card, p));
    }

    if d.doc_type == "invoice" {
        let body: AnyElement = if d.payments.is_empty() {
            div().text_sm().text_color(p.muted).child("Sin pagos todavía: regístralos con «Registrar pago».").into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_token(Space::S)
                .text_sm()
                .children(d.payments.iter().map(|pay| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_token(Space::S)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_token(Space::S)
                                .text_color(p.fg)
                                .child(icon(IconName::CircleCheck, 16.0, p.success))
                                .child(short_date_es(&pay.date))
                                .when(pay.rate != 0.0, |el| el.child(div().text_xs().text_color(p.muted).child(format!("a {}", js_number(pay.rate))))),
                        )
                        .child(div().text_color(p.fg).child(money(pay.amount, &cur)))
                }))
                .into_any_element()
        };
        side = side.child(panel("Pagos", None, None, body, p));
    }

    let events = app.db.doc_events_for(&d.id).unwrap_or_default();
    let hist = doc_history_with_events(&d, linked.as_ref(), &events);
    let hist_body: AnyElement = if hist.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin movimientos todavía.").into_any_element()
    } else {
        let linked_id = linked.as_ref().map(|l| l.id.clone());
        let items: Vec<TimelineItem> = hist
            .into_iter()
            .map(|h| {
                let marker = match h.kind {
                    HistKind::Created => TimelineMarker::Icon(IconName::FileText, None),
                    HistKind::Sent => TimelineMarker::Icon(IconName::ArrowUpRightFromSquare, Some(p.accent)),
                    HistKind::Viewed => TimelineMarker::Icon(IconName::Eye, Some(p.accent)),
                    HistKind::Accepted => TimelineMarker::Icon(IconName::CircleCheck, Some(p.success)),
                    HistKind::Declined => TimelineMarker::Icon(IconName::Xmark, Some(p.danger)),
                    HistKind::Payment => TimelineMarker::Icon(IconName::CircleDollar, Some(p.success)),
                    HistKind::Linked => TimelineMarker::Icon(IconName::FileText, Some(p.accent)),
                    HistKind::Void => TimelineMarker::Icon(IconName::Xmark, Some(p.danger)),
                };
                let badge_tone = if h.kind == HistKind::Declined { Tone::Danger } else { Tone::Success };
                let title: AnyElement = match (h.kind, linked_id.clone()) {
                    (HistKind::Linked, Some(lid)) => div()
                        .id("dc-hist-linked")
                        .cursor_pointer()
                        .hover(hover_underline(p))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&lid, cx)))
                        .child(h.title.clone())
                        .into_any_element(),
                    _ => div().child(h.title.clone()).into_any_element(),
                };
                TimelineItem { marker, title, badge: h.badge.map(|b| (b, badge_tone)), trailing: when_es(&h.at), description: h.description }
            })
            .collect();
        pro_timeline(items, p).into_any_element()
    };
    let hist_action = d.has_share().then(|| {
        hero_button_icon("dc-hist-sync", IconName::ArrowRotateRight, "Actualizar", BtnVariant::Ghost, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.trigger_sync(cx)))
            .into_any_element()
    });
    side = side.child(panel("Historial", None, hist_action, hist_body, p));
    if let Some(files) = crate::archivos_view::owner_files_panel(app, "crm_docs", &d.id, p, cx) {
        side = side.child(files);
    }

    let grid = if wide {
        div().w_full().grid().grid_cols(3).gap_token(Space::L).child(lines_panel.col_span(2)).child(side)
    } else {
        div().w_full().flex().flex_col().gap_token(Space::L).child(lines_panel).child(side)
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::Xl)
        
        .child(header)
        .child(stats)
        .child(grid)
        .child(separator_h(p))
        .child(div().text_xs().text_color(p.muted).child(format!("Moneda principal del negocio: {BASE_CURRENCY}.")))
        .into_any_element()
}

/// Panel «Líneas»: la `Table variant="secondary"` (`min-w-[480px]`) y el resumen de importes.
fn lines_body(app: &SchwarckApp, d: &DocRecord, lines: &[&DocLineItem], t: &DocTotals, p: Palette) -> Div {
    let cur = d.currency.as_str();
    // Hijos directos de `Card.Content` (`flex-col gap-1`): la tabla y el resumen (`mt-4`).
    let mut body = div().flex().flex_col().gap_token(Space::Xs).min_w(px(0.0));
    if lines.is_empty() {
        body = body.child(muted_text("Sin líneas todavía.", p));
    } else {
        const W_QTY: f32 = 80.0;
        const W_AMT: f32 = 132.0;
        // Cabecera suelta en `bg-surface-secondary` con los extremos redondeados (`radius-2xl`) y el
        // divisor corto entre columnas (`table.css:40-65`, `table__column`).
        let col = |label: &'static str, w: Option<f32>, end: bool, first: bool, last: bool| {
            let mut c = div()
                .relative()
                .h_control(ControlSize::Md)
                .px_token(Space::L)
                .flex()
                .items_center()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .bg(p.surface_secondary)
                .child(label);
            c = match w {
                Some(w) => c.w(px(w)).flex_none(),
                None => c.flex_1().min_w(px(0.0)),
            };
            if end {
                c = c.justify_end();
            }
            if first {
                c = c.rounded_l(px(16.0));
            }
            if last {
                c = c.rounded_r(px(16.0));
            } else {
                c = c.child(div().absolute().right_0().top(px(10.0)).h(px(16.0)).w(px(1.0)).bg(p.separator));
            }
            c
        };
        let header = div()
            .w_full()
            .flex()
            .child(col("Concepto", None, false, true, false))
            .child(col("Cant.", Some(W_QTY), true, false, false))
            .child(col("Precio", Some(W_AMT), true, false, false))
            .child(col("Importe", Some(W_AMT), true, false, true));
        let hover = p.surface_tertiary.opacity(0.5);
        // Con alguna foto, todas las líneas dejan su hueco y los conceptos quedan alineados.
        let photos = lines.iter().any(|it| !it.image().is_empty());
        let rows = lines.iter().enumerate().map(|(i, it)| {
            let cell = |w: Option<f32>, end: bool| {
                let c = div().px_token(Space::L).py_token(Space::M).text_sm().text_color(p.fg).flex().items_center();
                let c = match w {
                    Some(w) => c.w(px(w)).flex_none(),
                    None => c.flex_1().min_w(px(0.0)),
                };
                if end { c.justify_end() } else { c }
            };
            let mut concept = div().flex().flex_col().min_w(px(0.0)).child(div().font_weight(FontWeight::MEDIUM).child(it.name.clone()));
            if !it.description.is_empty() {
                concept = concept.child(div().text_xs().text_color(p.muted).child(it.description.clone()));
            }
            let concept = if photos { div().flex().items_center().gap_token(Space::M).min_w(px(0.0)).child(crate::shared::photo_tile(app, it.image(), 44.0, p)).child(concept) } else { concept };
            let unit = it.unit_text();
            let qty = div().flex().flex_col().items_end().child(js_number(it.qty)).when(!unit.is_empty(), |d| d.child(div().text_xs().text_color(p.muted).child(unit)));
            div()
                .id(ElementId::Name(format!("dc-line-{i}").into()))
                .w_full()
                .flex()
                .items_stretch()
                .border_b_1()
                .border_color(p.separator.opacity(0.5))
                .hover(move |s| s.bg(hover))
                .child(cell(None, false).child(concept))
                .child(cell(Some(W_QTY), true).child(qty))
                .child(cell(Some(W_AMT), true).child(money(it.price, cur)))
                .child(cell(Some(W_AMT), true).child(money(it.qty * it.price, cur)))
        });
        body = body.child(
            scroll_shadow("dc-lines-ss", div()
                .id("dc-lines-x")
                .w_full()
                .overflow_x_scroll()
                .child(div().min_w(px(480.0)).flex().flex_col().child(header).children(rows)), ScrollAxis::Horizontal, p.surface),
        );
    }

    // `dl ms-auto mt-4 max-w-xs grid-cols-2 gap-y-1 text-sm`: lo que no es cero (y el subtotal siempre).
    let entries = [
        ("Subtotal", t.subtotal),
        ("Descuento", -t.discount),
        ("Impuesto", t.tax),
        ("Retención", -t.withholding),
        ("Otros cargos", t.shipping),
    ];
    let line = |label: &str, value: String, strong: bool| {
        let weight = if strong { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
        div()
            .w_full()
            .flex()
            .child(div().flex_1().font_weight(weight).text_color(if strong { p.fg } else { p.muted }).child(label.to_string()))
            .child(div().flex_1().flex().justify_end().font_weight(weight).text_color(p.fg).child(value))
    };
    let mut dl = div().self_end().mt(px(16.0)).w_full().max_w(px(320.0)).flex().flex_col().gap_token(Space::Xs).text_sm();
    for (label, x) in entries {
        if label == "Subtotal" || x.abs() > 0.004 {
            dl = dl.child(line(label, money(x, cur), false));
        }
    }
    dl = dl.child(line("Total", money(t.total, cur), true));
    body.child(dl)
}

/// `DocActions` de `Documentos.jsx:347`: la acción que le toca y el resto en la flecha (`min-w-64`).
#[allow(clippy::too_many_arguments)]
fn doc_actions(app: &SchwarckApp, d: &DocRecord, s: &str, t: &DocTotals, linked: Option<&DocRecord>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let invoice = d.doc_type == "invoice";
    let signable = d.signable();
    let (key, label, ico): (&'static str, &'static str, IconName) = if invoice && t.due > 0.004 && d.status != "void" {
        ("pay", "Registrar pago", IconName::CircleDollar)
    } else if signable && linked.is_some() {
        ("invoice", "Ver la factura", IconName::FileText)
    } else if signable && !matches!(s, "void" | "declined" | "expired") {
        ("convert", "Convertir en factura", IconName::FileText)
    } else {
        ("edit", "Editar", IconName::ArrowUpRightFromSquare)
    };
    let mut more: Vec<(&'static str, &'static str, &'static str)> = Vec::new();
    if key != "edit" {
        more.push(("edit", "Editar", "Líneas, diseño, enlace para el cliente e imprimir"));
    }
    more.push(("pdf", "Ver en PDF", "Genera y abre el PDF del documento"));
    if d.share_token_resolved().is_some() {
        more.push(("copy-link", "Copiar enlace", "Copia el enlace público para el cliente"));
    }
    if signable && linked.is_none() && key == "convert" {
        more.push(("convert-project", "Factura y proyecto", "Crea también el proyecto con su presupuesto"));
    }
    if signable && d.status != "declined" && d.status != "void" && linked.is_none() {
        more.push(("declined", "Marcar como rechazada", ""));
    }
    if invoice && d.status != "void" {
        more.push(("next-month", "Repetir el mes que viene", "Borrador igual, un mes después y con el mes cambiado"));
    }
    if d.status != "void" && d.doc_type != "receipt" {
        more.push(("void", "Anular", "Deja de contar en las cifras"));
    }
    if d.status == "void" {
        more.push(("draft", "Volver a borrador", ""));
    }

    let id = d.id.clone();
    if more.is_empty() {
        return hero_button_md("da-main", Some(ico), label, BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, w, cx| this.run_doc_action(&id, key, w, cx)))
            .into_any_element();
    }
    let (id_main, id_pick) = (id.clone(), id);
    let keys: Vec<&'static str> = more.iter().map(|(k, _, _)| *k).collect();
    let items: Vec<MenuItem> = more
        .into_iter()
        .map(|(k, label, desc)| {
            let ico = match k {
                "convert-project" => IconName::Folder,
                "edit" => IconName::ArrowUpRightFromSquare,
                "pdf" => IconName::Printer,
                "copy-link" => IconName::Copy,
                "next-month" => IconName::Calendar,
                "void" | "declined" => IconName::Xmark,
                _ => IconName::FileText,
            };
            MenuItem::new(k, label).icon(ico).description(desc).danger(k == "void")
        })
        .collect();
    crate::shared::split_menu(
        app,
        "da",
        ico,
        label,
        BtnVariant::Primary,
        ControlSize::Md,
        items,
        256.0,
        move |this, w, cx| this.run_doc_action(&id_main, key, w, cx),
        move |this, k, w, cx| {
            if let Some(k) = keys.iter().copied().find(|x| *x == k) {
                this.run_doc_action(&id_pick, k, w, cx);
            }
        },
        p,
        cx,
    )
}

/* ── Acciones ──────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// `go('#/documentos/<id>')`: la ficha ocupa la lista de su tipo (los recibos, Facturas).
    pub fn open_doc(&mut self, id: &str, cx: &mut Context<Self>) {
        let (doc_type, has_share) = self
            .snapshot
            .docs
            .iter()
            .find(|d| d.id == id)
            .map(|d| (d.doc_type.clone(), d.has_share()))
            .unwrap_or_default();
        self.go_section(list_section(&doc_type), cx);
        self.doc_page = Some(id.to_string());
        // «App del cliente» se vuelve a mirar al abrir (pudo crearse su portal mientras tanto).
        self.doc_edit.portal = None;
        self.fetch_line_photos(id, cx);
        if has_share {
            self.sync_quiet_if_stale(8_000, cx);
        }
        cx.notify();
    }

    /// Vuelve a la lista recién montada (pestaña «Todas», sin búsqueda ni filtros).
    pub fn close_doc_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let doc_type = self
            .doc_page
            .as_ref()
            .and_then(|id| self.snapshot.docs.iter().find(|d| &d.id == id))
            .map(|d| d.doc_type.clone())
            .unwrap_or_default();
        self.go_section(list_section(&doc_type), cx);
        self.in_ventas_search.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub fn toggle_docs_sort(&mut self, col: &'static str, cx: &mut Context<Self>) {
        self.docs_sort = if self.docs_sort.0 == col { (col, self.docs_sort.1.flip()) } else { (col, SortDir::Asc) };
        cx.notify();
    }

    pub fn toggle_docs_currency(&mut self, code: &str, cx: &mut Context<Self>) {
        if !self.docs_currency_picked.remove(code) {
            self.docs_currency_picked.insert(code.to_string());
        }
        cx.notify();
    }

    /// `run` de `DocActions`.
    pub fn run_doc_action(&mut self, id: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "pay" => self.open_payment(id, window, cx),
            "edit" => self.open_doc_editor(id, cx),
            "pdf" => self.export_and_open_pdf(id, cx),
            "copy-link" => {
                if let Some(tok) = self.snapshot.docs.iter().find(|d| d.id == id).and_then(DocRecord::share_token_resolved).map(str::to_string) {
                    self.copy_with_toast(schwarck_core::share::share_url(&tok), "Enlace copiado".to_string(), cx);
                }
            }
            "invoice" => {
                let inv = self.snapshot.docs.iter().find(|d| d.id == id).map(|d| d.invoice_id.clone()).unwrap_or_default();
                if !inv.is_empty() {
                    self.open_doc(&inv, cx);
                }
            }
            "convert" => self.convert_and_open(id, false, cx),
            "convert-project" => self.convert_and_open(id, true, cx),
            "next-month" => self.repeat_next_month(id, cx),
            "void" => self.set_doc_status_toast(id, "void", "Anulada: ya no cuenta ni se puede pagar o firmar.", Tone::Default, cx),
            "draft" => self.set_doc_status_toast(id, "draft", "Volvió a borrador.", Tone::Default, cx),
            "declined" => self.set_doc_status_toast(id, "declined", "Marcada como rechazada.", Tone::Default, cx),
            _ => cx.notify(),
        }
    }

    /// «Repetir el mes que viene»: abre el borrador nuevo en el editor para revisarlo y emitirlo.
    pub fn repeat_next_month(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.db.repeat_doc_next_month(id) {
            Ok(Some(dup)) => {
                let when = schwarck_core::models::date_text_es(&dup.issue_date);
                self.editing_doc_id = Some(dup.id);
                self.reload(format!("Borrador listo con fecha {when}. Revísalo y emítelo cuando toque."), Tone::Success, cx);
            }
            Ok(None) => self.push_toast("Esa factura ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo crear la copia: {e}"), Tone::Danger, cx),
        }
    }

    /// `setDocStatus` con su aviso.
    pub fn set_doc_status_toast(&mut self, id: &str, status: &str, msg: &str, tone: Tone, cx: &mut Context<Self>) {
        match self.db.set_doc_status(id, status) {
            Ok(Some(_)) => self.reload(msg.to_string(), tone, cx),
            Ok(None) => cx.notify(),
            Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
        }
    }

    /// `go('#/documentos/' + toInvoice(d, { project }).id)`: la factura nueva, en su ficha.
    pub fn convert_and_open(&mut self, id: &str, project: bool, cx: &mut Context<Self>) {
        match self.db.doc_to_invoice(id, project) {
            Ok(Some(inv)) => {
                self.refresh_data();
                self.open_doc(&inv.id, cx);
                self.push_toast(
                    if project { "Listo: ya tienes la factura y el proyecto" } else { "Aceptada. Ya tienes la factura." },
                    Tone::Success,
                    cx,
                );
            }
            Ok(None) => cx.notify(),
            Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
        }
    }

    /// Abre el `ConfirmDialog` de «Anular».
    pub fn request_void(&mut self, req: VoidRequest, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        self.alert_seq += 1;
        self.confirm_void = Some(req);
        cx.notify();
    }

    /// `onConfirm`: anula cada documento, suelta la selección si venía de la barra y avisa.
    pub fn confirm_void_now(&mut self, cx: &mut Context<Self>) {
        let Some(req) = self.confirm_void.take() else {
            return;
        };
        let n = req.ids.len();
        for id in &req.ids {
            let _ = self.db.set_doc_status(id, "void");
        }
        if req.clear_selection {
            self.selected_ids.clear();
        }
        self.reload(if n == 1 { "Anulada.".to_string() } else { format!("{n} anuladas.") }, Tone::Default, cx);
    }

    /// Las filas seleccionadas que se ven, en el orden de la tabla (`selectedRows`).
    fn selected_doc_rows(&self, doc_type: &str, cx: &Context<Self>) -> Vec<DocRow> {
        let q = self.in_ventas_search.read(cx).value().to_string();
        shown_rows(self, doc_type, &q).into_iter().filter(|r| self.selected_ids.contains(&r.d.id)).collect()
    }

    /// Acción en bloque «Anular»: solo las que no lo están ya.
    pub fn request_bulk_void(&mut self, doc_type: &str, cx: &mut Context<Self>) {
        let list: Vec<DocRow> = self.selected_doc_rows(doc_type, cx).into_iter().filter(|r| r.d.status != "void").collect();
        let title = if list.len() == 1 {
            format!("¿Anular {}?", if list[0].d.number.is_empty() { "el borrador" } else { list[0].d.number.as_str() })
        } else {
            format!("¿Anular {} {}?", list.len(), plural(doc_type).to_lowercase())
        };
        let ids = list.into_iter().map(|r| r.d.id).collect();
        self.request_void(VoidRequest { ids, title, clear_selection: true }, cx);
    }

    /// Acción en bloque «Copiar números».
    pub fn copy_doc_numbers(&mut self, doc_type: &str, cx: &mut Context<Self>) {
        let nums: Vec<String> = self.selected_doc_rows(doc_type, cx).into_iter().map(|r| r.d.number).filter(|n| !n.is_empty()).collect();
        let n = nums.len();
        self.copy_with_toast(nums.join(", "), format!("{n} números copiados"), cx);
    }

    /// Acción en bloque «Exportar CSV» (`exportCsv` de `Documentos.jsx:167`): `facturas-AAAA-MM-DD.csv`
    /// en Descargas.
    pub fn export_docs_csv(&mut self, doc_type: &str, cx: &mut Context<Self>) {
        let list = self.selected_doc_rows(doc_type, cx);
        let mut rows: Vec<Vec<String>> = vec![
            ["Número", "Cliente", "Fecha", if doc_type == "invoice" { "Vence" } else { "Válida hasta" }, "Moneda", "Total", "Pagado", "Por cobrar", "Estado"]
                .into_iter()
                .map(String::from)
                .collect(),
        ];
        for r in &list {
            rows.push(vec![
                if r.d.number.is_empty() { "Borrador".into() } else { r.d.number.clone() },
                r.name.clone(),
                r.d.issue_date.clone(),
                due_of(&r.d).to_string(),
                r.d.currency.clone(),
                js_number(r.t.total),
                js_number(r.t.paid),
                js_number(r.t.due),
                forms::doc_status(&r.s).0.to_string(),
            ]);
        }
        let dir = schwarck_core::downloads_dir();
        let stem = format!("{}-{}", plural(doc_type).to_lowercase(), forms::local_today());
        let mut path = dir.join(format!("{stem}.csv"));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{stem} ({n}).csv"));
            n += 1;
        }
        match std::fs::write(&path, csv_text(&rows)) {
            Ok(()) => {
                self.keep_export("export", &path, None, cx);
                self.push_toast(format!("{} en el archivo", list.len()), Tone::Default, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
        }
    }

    /// Las formas de pago del `PaymentForm`: las plantillas (`tpl:<id>`) y después los métodos.
    pub fn pay_method_options(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .snapshot
            .pay_templates
            .iter()
            .map(|tp| (format!("tpl:{}", tp.id), if tp.name.is_empty() { forms::pay_method_label(&tp.method) } else { tp.name.clone() }))
            .collect();
        out.extend(forms::PAY_METHODS.iter().map(|(k, l)| (k.to_string(), l.to_string())));
        out
    }

    /// Abre «Registrar pago» (`PaymentForm`) con lo que trae la web: el saldo, hoy, la tasa conocida
    /// de la factura y su fuente (o BCV), la forma de cobro de la hoja y el recibo marcado.
    pub fn open_payment(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        let t = doc.totals();
        let home = BASE_CURRENCY;
        let cur = if doc.currency.is_empty() { home.to_string() } else { doc.currency.clone() };
        let known = doc.equiv.as_ref().filter(|e| e.currency == home && e.rate > 0.0);
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        v.insert("__number", doc.number.clone());
        v.insert("__cur", cur.clone());
        v.insert("__due", js_number(t.due));
        v.insert("__draft", if doc.status == "draft" { "1".into() } else { String::new() });
        v.insert("amount", forms::amount_text_es(round2(t.due)));
        v.insert("date", forms::local_today());
        if cur != home {
            v.insert("rate", forms::amount_text_es(known.map(|e| e.rate).unwrap_or(0.0)));
            let source = known
                .and_then(|e| e.extra.get("source").and_then(|x| x.as_str()))
                .filter(|s| forms::RATE_SOURCES.iter().any(|(k, _)| k == s))
                .unwrap_or("BCV");
            v.insert("source", source.to_string());
        }
        let methods = self.pay_method_options();
        let method = doc
            .payment_template_id()
            .filter(|tid| self.snapshot.pay_templates.iter().any(|x| x.id == *tid))
            .map(|tid| format!("tpl:{tid}"))
            .or_else(|| methods.first().map(|m| m.0.clone()))
            .unwrap_or_default();
        v.insert("method", method);
        v.insert("receipt", "1".into());
        self.paying_doc = Some(id.to_string());
        self.pay_confirm_over = false;
        self.doc_row_menu = None;
        self.prefill_form(ModalKind::RecordPayment, v, window, cx);
    }

    /// Cambiar el importe quita el aviso de saldo y la confirmación; cambiar la tasa, el aviso.
    pub fn payment_field_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        let mut changed = false;
        if key == "amount" && self.pay_confirm_over {
            self.pay_confirm_over = false;
            changed = true;
        }
        if (key == "amount" || key == "rate") && self.form_error.is_some() {
            self.form_error = None;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// `onSubmit` de `PaymentForm` (`payments.jsx:81`).
    pub fn submit_payment(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).cloned().unwrap_or_default();
        let Some(doc) = self.paying_doc.as_ref().and_then(|id| self.snapshot.docs.iter().find(|d| &d.id == id)).cloned() else {
            self.close_modal(cx);
            return;
        };
        let t = doc.totals();
        let home = BASE_CURRENCY;
        let cur = if doc.currency.is_empty() { home.to_string() } else { doc.currency.clone() };
        let needs_rate = cur != home;
        let amount = forms::parse_amount_es(&text("amount")).unwrap_or(0.0);
        let rate = forms::parse_amount_es(&text("rate")).unwrap_or(0.0);
        if !(amount > 0.0) {
            self.form_error = Some("Escribe un importe mayor que cero.".into());
            cx.notify();
            return;
        }
        if needs_rate && !(rate > 0.0) {
            self.form_error = Some(format!("Falta la tasa para pasarlo a {home}.").into());
            cx.notify();
            return;
        }
        // Un cero de más (5.000 en vez de 500) no deja la factura «pagada» sin avisar.
        if amount > t.due + 0.005 && !self.pay_confirm_over {
            self.pay_confirm_over = true;
            self.form_error = Some(
                format!(
                    "El saldo es de {}: sobran {}. Pulsa otra vez para registrarlo así.",
                    money(t.due, &cur),
                    money(round2(amount - t.due), &cur)
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let method_key = text("method");
        let method = match method_key.strip_prefix("tpl:").and_then(|tid| self.snapshot.pay_templates.iter().find(|x| x.id == tid)) {
            Some(tp) if !tp.name.is_empty() => tp.name.clone(),
            Some(tp) => forms::pay_method_label(&tp.method),
            None => forms::pay_method_label(&method_key),
        };
        let receipt = !text("receipt").is_empty();
        let date = Some(text("date")).filter(|x| !x.is_empty()).unwrap_or_else(forms::local_today);
        let source = Some(text("source")).filter(|x| !x.is_empty()).unwrap_or_else(|| "BCV".into());
        let input = schwarck_core::models::PaymentInput {
            amount: round2(amount),
            date,
            method,
            note: text("note").chars().take(120).collect(),
            rate: needs_rate.then(|| (rate, home.to_string(), source)),
            receipt,
        };
        match self.db.record_payment(&doc.id, input) {
            Ok(_) => {
                self.paying_doc = None;
                self.pay_confirm_over = false;
                self.close_modal(cx);
                self.reload(if receipt { "Pago registrado y recibo creado" } else { "Pago registrado" }, Tone::Success, cx);
            }
            Err(e) => {
                self.form_error = Some(format!("No se pudo guardar: {e}").into());
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::models::DocPaymentRecord;

    #[test]
    fn tabs_test_the_computed_status_like_the_web() {
        assert!(filter_match("open", "partial") && filter_match("open", "overdue") && !filter_match("open", "sent"));
        assert!(filter_match("waiting", "viewed") && !filter_match("waiting", "pending"));
        assert!(filter_match("closed", "void") && filter_match("closed", "expired") && !filter_match("closed", "accepted"));
        assert!(filter_match("all", "draft") && filter_match("draft", "draft") && !filter_match("paid", "partial"));
    }

    #[test]
    fn when_shows_day_or_day_and_hour() {
        assert_eq!(when_es(""), "");
        assert_eq!(when_es("2026-12-06"), "6 dic");
        assert_eq!(when_es("2026-12-06T14:05:00"), "6 dic, 14:05");
        assert_eq!(when_es("no es fecha"), "");
    }

    #[test]
    fn history_is_ordered_and_skips_what_did_not_happen() {
        let d = DocRecord {
            doc_type: "invoice".into(),
            number: "FAC-2026-0003".into(),
            status: "sent".into(),
            currency: "VES".into(),
            issue_date: "2026-12-01".into(),
            created_at: "2026-11-30T10:00:00.000Z".into(),
            payments: vec![DocPaymentRecord { id: "p1".into(), amount: 500.0, date: "2026-12-03".into(), method: "Pago Móvil".into(), rate: 36.5, ..Default::default() }],
            ..Default::default()
        };
        let h = doc_history(&d, None);
        let kinds: Vec<HistKind> = h.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, vec![HistKind::Created, HistKind::Sent, HistKind::Payment]);
        assert_eq!(h[1].title, "Emitido como FAC-2026-0003");
        assert_eq!(h[2].description.as_deref(), Some("Pago Móvil · tasa 36.5"));
        assert_eq!(h[2].badge.as_deref(), Some("Bs 500,00"));

        // Un borrador sin número no se ha emitido; uno anulado lo dice al final.
        let draft = DocRecord { status: "void".into(), issue_date: "2026-12-01".into(), updated_at: "2026-12-05".into(), ..Default::default() };
        let kinds: Vec<HistKind> = doc_history(&draft, None).iter().map(|x| x.kind).collect();
        assert_eq!(kinds, vec![HistKind::Created, HistKind::Void]);

        // Propuesta con eventos públicos en el mismo día: Creado -> Emitido -> Abierta -> Aceptada.
        let prop = DocRecord {
            id: "m_p1".into(),
            doc_type: "proposal".into(),
            number: "PRO-2026-0009".into(),
            status: "sent".into(),
            issue_date: "2026-12-17".into(),
            created_at: "2026-12-17T05:43:00Z".into(),
            ..Default::default()
        };
        let events = vec![
            DocEvent {
                id: "ev1".into(),
                doc_id: "m_p1".into(),
                event_type: "viewed".into(),
                occurred_at: "2026-12-17T05:45:00Z".into(),
                ..Default::default()
            },
            DocEvent {
                id: "ev2".into(),
                doc_id: "m_p1".into(),
                event_type: "accepted".into(),
                actor_name: "Lucía Navarro".into(),
                mode: "drawn".into(),
                signature_path: "signatures/m_p1.png".into(),
                occurred_at: "2026-12-17T05:47:00Z".into(),
                ..Default::default()
            },
        ];
        let hp = doc_history_with_events(&prop, None, &events);
        let pk: Vec<HistKind> = hp.iter().map(|x| x.kind).collect();
        assert_eq!(pk, vec![HistKind::Created, HistKind::Sent, HistKind::Viewed, HistKind::Accepted]);
        assert_eq!(hp[3].badge.as_deref(), Some("Firmada"));
        assert_eq!(hp[3].description.as_deref(), Some("Lucía Navarro · firma dibujada"));
    }

    #[test]
    fn rows_sort_like_the_data_grid() {
        let row = |n: &str, date: &str, total: f64| DocRow {
            d: DocRecord { number: n.into(), issue_date: date.into(), ..Default::default() },
            s: "draft".into(),
            t: DocTotals { subtotal: total, discount: 0.0, base: total, tax: 0.0, withholding: 0.0, shipping: 0.0, total, paid: 0.0, due: total },
            name: String::new(),
        };
        let mut rows = vec![row("FAC-2026-0010", "2026-12-02", 5.0), row("FAC-2026-0009", "2026-12-05", 50.0), row("", "2026-12-02", 1.0)];
        sort_rows(&mut rows, DEFAULT_SORT);
        let order: Vec<&str> = rows.iter().map(|r| r.d.number.as_str()).collect();
        // Fecha descendente; los empates conservan su orden.
        assert_eq!(order, vec!["FAC-2026-0009", "FAC-2026-0010", ""]);
        sort_rows(&mut rows, ("number", SortDir::Asc));
        let order: Vec<&str> = rows.iter().map(|r| r.d.number.as_str()).collect();
        assert_eq!(order, vec!["", "FAC-2026-0009", "FAC-2026-0010"]);
        sort_rows(&mut rows, ("total", SortDir::Desc));
        assert_eq!(rows[0].t.total, 50.0);
    }
}
