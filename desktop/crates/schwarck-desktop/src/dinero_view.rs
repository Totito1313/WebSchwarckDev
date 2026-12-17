//! Dinero 1:1 con `src/ui/negocio/screens/Cobros.jsx` y `Gastos.jsx`.
//!
//! - Cobros: «Cobrado y facturado» (12 meses) con lo cobrado este mes y este año, «Por cobrar»
//!   según el atraso, y las pestañas «Por cobrar» (con «Registrar» en cada factura) e «Historial»
//!   (cada pago con su tasa del día).
//! - Gastos: «Gastado por mes» con la variación frente al tramo anterior, «Por categoría», la
//!   búsqueda, los gastos por mes con su casilla, la barra de acciones (cambiar categoría, CSV y
//!   borrar), el formulario `ExpenseForm` y la pestaña «Categorías».
//!
//! Las cuentas son las de `schwarck_core::dinero`; aquí solo se pinta y se guarda.

use std::collections::BTreeMap;

use crate::documents::legend_rows_max;
use crate::{ConfirmDelete, ModalKind, SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use gpui_component::input::{InputEvent, InputState};
use schwarck_core::dinero::{self, Paid};
use schwarck_core::models::{BASE_CURRENCY, Category, DocRecord, Expense, csv_text, js_number, money, short_date_es, today_iso};
use schwarck_ui::*;
use serde_json::Value;

/// `fmt`: en la moneda principal.
fn fmt(v: f64) -> String {
    money(v, BASE_CURRENCY)
}

/// `Widget` con su `footer` (`px-3 pt-2 pb-1 text-xs text-muted`).
fn with_footer(w: Div, footer: String, p: Palette) -> Div {
    w.child(div().px_token(Space::M).pt_token(Space::S).pb_token(Space::Xs).text_xs().text_color(p.muted).child(footer))
}

/// `grid gap-4 lg:grid-cols-3` con el primero en `lg:col-span-2`.
fn charts_row(app: &SchwarckApp, chart: Div, donut: Div) -> Div {
    if app.view_w >= 1024.0 {
        div().w_full().grid().grid_cols(3).gap_token(Space::L).child(chart.col_span(2)).child(donut)
    } else {
        div().w_full().flex().flex_col().gap_token(Space::L).child(chart).child(donut)
    }
}

/// Las columnas invisibles que siguen al ratón en el gráfico (como en Ventas).
fn chart_hover(prefix: &'static str, n: usize, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    (0..n)
        .map(|i| {
            div()
                .id(ElementId::Name(format!("{prefix}-hv-{i}").into()))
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
        .collect()
}

fn chart_wrap(id: &'static str, chart: Div, cx: &mut Context<SchwarckApp>) -> AnyElement {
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
        .into_any_element()
}

fn donut_wrap(id: &'static str, donut: Div, cx: &mut Context<SchwarckApp>) -> AnyElement {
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
        .into_any_element()
}

/// «Ver como tabla» / «Ver el gráfico» (`Button size="sm" variant="ghost"`).
fn table_toggle(app: &SchwarckApp, id: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    hero_button(id, if app.dinero_chart_table { "Ver el gráfico" } else { "Ver como tabla" }, BtnVariant::Ghost, p)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.dinero_chart_table = !this.dinero_chart_table;
            cx.notify();
        }))
        .into_any_element()
}

/* ── Cobros ─────────────────────────────────────────────────────────────── */

pub fn render_cobros(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let today = today_iso();
    let docs = &app.snapshot.docs;
    let customers = &app.snapshot.customers;
    let rec = dinero::receivable(docs);
    let month = dinero::collected(docs, &dinero::period_range("month", &today).range);
    let year = dinero::collected(docs, &dinero::period_range("year", &today).range);
    let open = dinero::open_by_due(&rec.open);
    let history = dinero::payment_history(docs);
    let months = dinero::billed_and_collected(docs, 12, &today);
    let aging = dinero::aging(&rec.open, &today);

    let all = app.space_filter.is_all();
    let per = if all { "por espacio" } else { "de este espacio" };
    let close_btn = crate::shared::copy_menu_button(
        app,
        "cobros-close",
        "Copiar cierre",
        vec![
            crate::shared::MenuChoice::new("now", "Cierre de este mes", format!("Horas, facturado, cobrado, gastado y lo que queda, {per}, {}", crate::hours::month_range(0))),
            crate::shared::MenuChoice::new("prev", "Cierre del mes pasado", format!("Horas, facturado, cobrado y gastado, {per}, {}", crate::hours::month_range(-1))),
        ],
        |this, k, cx| this.copy_month_close(if k == "prev" { -1 } else { 0 }, cx),
        p,
        cx,
    );
    let brief_btn = hero_button_md("cobros-brief", Some(IconName::Sparkles), "Estado de negocio", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.open_business_brief(cx)));
    let header = PageHeader::new("Cobros", p)
        .eyebrow("DINERO")
        .description("Lo que te deben, lo que viene en camino desde Ventas y lo que ya entró. Cada pago cuenta con su tasa del día.")
        .action(close_btn)
        .action(brief_btn);

    // «Cobrado y facturado»: `ComposedChart` de barras con «Este mes» y «Este año» arriba.
    let labels: Vec<String> = months.iter().map(|m| m.label.clone()).collect();
    let chart = composed_chart_full(
        Some((&app.chart_hover_reg, "cobros-chart")),
        labels,
        vec![
            ChartSeries { name: "Facturado".into(), kind: SeriesKind::Bar, color: p.cat_other, values: months.iter().map(|m| m.billed).collect() },
            ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Bar, color: p.chart_in, values: months.iter().map(|m| m.collected).collect() },
        ],
        220.0,
        app.dinero_chart_table,
        app.docs_chart_focus,
        chart_hover("cb-ch", months.len(), cx),
        vec![],
        "$",
        "",
        true,
        "Mes",
        None,
        p,
    );
    let figure = |label: &str, v: f64| div().flex().gap_token(Space::Xs).child(label.to_string()).child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(fmt(v)));
    let action = div()
        .flex()
        .items_center()
        .gap_token(Space::L)
        .text_xs()
        .text_color(p.muted)
        .child(figure("Este mes", month.sum))
        .child(figure("Este año", year.sum))
        .child(table_toggle(app, "cb-ch-table", p, cx))
        .into_any_element();
    let chart_card = widget_pro("Cobrado y facturado", Some(format!("Últimos 12 meses, en {BASE_CURRENCY}").into()), Some(action), false, chart_wrap("cb-ch-outer", chart, cx), p);

    // «Por cobrar» según el atraso (`aging`): al día, 1–30, 31–60 y más de 60 días.
    let n_open = rec.open.len();
    let desc = if rec.skipped > 0 {
        format!("{} en otra moneda sin equivalencia", rec.skipped)
    } else {
        format!("{n_open} {}", if n_open == 1 { "factura abierta" } else { "facturas abiertas" })
    };
    let donut_body: AnyElement = if n_open > 0 {
        let colors = [p.success, p.warning, p.chart_out, p.danger];
        let parts: Vec<DonutPart> = aging.iter().zip(colors).map(|(b, c)| DonutPart { label: b.label.into(), value: b.value, color: Some(c) }).collect();
        let money_fmt = |v: f64| fmt(v);
        let legend = legend_rows_max("cb-dn", &parts, 4, app.docs_donut_focus, &money_fmt, p, cx);
        let donut = donut_chart_fmt_max(&parts, 4, "Por cobrar", None, 150.0, DonutLayout::Stack, app.docs_donut_focus, legend, &money_fmt, p);
        donut_wrap("cb-dn-outer", donut, cx)
    } else {
        empty_state(IconName::CircleDollar, "Nada por cobrar", "Todo lo facturado está cobrado.", None, p).into_any_element()
    };
    let donut_card = widget_pro("Por cobrar", Some(desc.into()), None, false, donut_body, p);

    let tabs = crate::shared::count_tabs(
        app,
        "cobros-tabs",
        [("open", None, "Por cobrar", Some(open.len())), ("hist", None, "Historial", Some(history.len()))],
        if app.cobros_history { "hist" } else { "open" },
        |this, k, _cx| this.cobros_history = k == "hist",
        p,
        cx,
    );

    let body: AnyElement = if !app.cobros_history {
        if open.is_empty() {
            empty_state(IconName::CircleDollar, "Nada por cobrar", "Las facturas con saldo pendiente salen aquí, la más urgente primero.", None, p).into_any_element()
        } else {
            open_table(&open, customers, &today, p, cx)
        }
    } else if history.is_empty() {
        empty_state(IconName::Receipt, "Todavía no hay cobros", "Cada pago que registres en una factura sale aquí.", None, p).into_any_element()
    } else {
        history_table(&history, customers, p, cx)
    };

    let month_spent = dinero::spent(&app.snapshot.expenses, &dinero::period_range("month", &today).range).sum;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::Xl)
        .child(header)
        .child(sales_linkage_section(app, &today, month.sum, month_spent, p, cx))
        .child(charts_row(app, chart_card, donut_card))
        .when_some(by_space(app, &today, p, cx), |d, panel| d.child(panel))
        .child(div().flex().flex_col().gap_token(Space::L).child(tabs).child(body))
        .into_any_element()
}

/// «Por espacio» (solo con «Todos»): horas, cobrado y gasto del mes, y lo que falta por cobrar, de
/// cada frente. Tocar una fila elige ese espacio.
fn by_space(app: &SchwarckApp, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    use schwarck_core::spaces;
    if !app.space_filter.is_all() || app.spaces.len() < 2 {
        return None;
    }
    let rows = spaces::figures_by_space(&app.snapshot_all, &app.spaces, &app.biz, today);
    if rows.is_empty() {
        return None;
    }
    let wide = app.view_w >= 760.0;
    let col = |w: f32, text: String, color: gpui::Hsla| div().w(px(w)).flex_none().flex().justify_end().text_color(color).child(text);
    let head = div()
        .flex()
        .items_center()
        .gap_token(Space::M)
        .px_token(Space::M)
        .pb(px(6.0))
        .text_xs()
        .text_color(p.muted)
        .child(div().flex_1().child("Espacio"))
        .child(col(80.0, "Horas".into(), p.muted))
        .child(col(110.0, "Cobrado".into(), p.muted))
        .child(col(130.0, "Por cobrar".into(), p.muted))
        .when(wide, |d| d.child(col(150.0, "Gasto del mes".into(), p.muted)));
    let mut list = div().mx(px(-8.0)).flex().flex_col().child(head);
    for f in &rows {
        let Some(sp) = app.spaces.iter().find(|s| s.id == f.space_id) else { continue };
        let name = if sp.key.is_empty() { sp.name.clone() } else { format!("{} · {}", sp.key, sp.name) };
        let money_or = |v: f64| if sp.invoicing { fmt(v) } else { "—".to_string() };
        let due = if !sp.invoicing {
            "—".to_string()
        } else if f.late > 0 {
            format!("{} · {} tarde", fmt(f.receivable), f.late)
        } else {
            fmt(f.receivable)
        };
        let spent = if f.budget > 0.0 { format!("{} de {}", fmt(f.spent_month), fmt(f.budget)) } else { fmt(f.spent_month) };
        let over = f.budget > 0.0 && f.spent_month > f.budget;
        let id = sp.id.clone();
        let hover = p.surface_secondary;
        list = list.child(
            div()
                .id(ElementId::Name(format!("cb-sp-{}", sp.id).into()))
                .flex()
                .items_center()
                .gap_token(Space::M)
                .rounded(px(17.6))
                .px_token(Space::M)
                .py(px(10.0))
                .text_sm()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.set_space_filter(spaces::SpaceFilter::One(id.clone()), cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_token(Space::S)
                        .child(crate::marks::space_mark(sp, 20.0))
                        .child(div().truncate().text_color(p.fg).child(name)),
                )
                .child(col(80.0, schwarck_core::work::duration_text(f.minutes_month), p.fg))
                .child(col(110.0, money_or(f.collected_month), p.fg))
                .child(col(130.0, due, if f.late > 0 && sp.invoicing { p.tone_fg(Tone::Danger) } else { p.fg }))
                .when(wide, |d| d.child(col(150.0, spent, if over { p.tone_fg(Tone::Warning) } else { p.fg }))),
        );
    }
    Some(panel("Por espacio", Some(format!("Este mes, en {BASE_CURRENCY}. Toca un espacio para ver solo lo suyo.")), None, list, p).into_any_element())
}

/// «Facturas por cobrar»: Factura, Cliente, Vence, Falta, Estado y «Registrar».
fn open_table(open: &[&DocRecord], customers: &[schwarck_core::models::Customer], today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (w_num, w_due, w_left, w_state, w_pay) = (150.0, 110.0, 140.0, 140.0, 150.0);
    let headers = vec![
        list_plain_header("Factura", Some(w_num), false, p),
        list_plain_header("Cliente", None, false, p),
        list_plain_header("Vence", Some(w_due), false, p),
        list_plain_header("Falta", Some(w_left), true, p),
        list_plain_header("Estado", Some(w_state), false, p),
        list_plain_header("Cobrar", Some(w_pay), true, p),
    ];
    let n = open.len();
    let rows: Vec<AnyElement> = open
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (label, tone) = forms::doc_status(&dinero::status_of(d, today));
            let due = d.due_date.as_deref().unwrap_or("");
            let late = !due.is_empty() && due < today;
            let id_open = d.id.clone();
            let id_pay = d.id.clone();
            let cus_wa = d.customer_id.clone();
            let cells = vec![
                list_cell(Some(w_num), false).font_weight(FontWeight::MEDIUM).child(if d.number.is_empty() { "Borrador".to_string() } else { d.number.clone() }).into_any_element(),
                list_cell(None, false).child(div().truncate().child(d.customer_name(customers))).into_any_element(),
                list_cell(Some(w_due), false).text_color(if late { p.danger } else { p.muted }).child(if due.is_empty() { "—".to_string() } else { short_date_es(due) }).into_any_element(),
                list_cell(Some(w_left), true).child(money(d.totals().due, &d.currency)).into_any_element(),
                list_cell(Some(w_state), false).child(hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p)).into_any_element(),
                list_cell(Some(w_pay), true)
                    .gap(px(6.0))
                    .when(!cus_wa.is_empty(), |c| {
                        c.child(
                            icon_button(ElementId::Name(format!("cb-wa-{}", d.id).into()), IconName::Comment, BtnVariant::Ghost, BtnSize::Sm, p)
                                .tip("Recordar el pago por WhatsApp", p)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    cx.stop_propagation();
                                    this.send_whatsapp_reminder(&cus_wa, cx);
                                })),
                        )
                    })
                    .child(
                        hero_button(ElementId::Name(format!("cb-pay-{}", d.id).into()), "Registrar", BtnVariant::Secondary, p)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                cx.stop_propagation();
                                this.open_payment(&id_pay, window, cx);
                            })),
                    )
                    .into_any_element(),
            ];
            data_grid_row_at(i, n, ElementId::Name(format!("cb-row-{}", d.id).into()), false, cells, p)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&id_open, cx)))
                .into_any_element()
        })
        .collect();
    ListView::new("cb-open-scroll", p).min_width(720.0).headers(headers).rows(rows).into_any_element()
}

/// «Historial de cobros»: Fecha, Cliente, Factura, Forma, Importe y «En USD».
fn history_table(history: &[Paid<'_>], customers: &[schwarck_core::models::Customer], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (w_date, w_num, w_method, w_amount, w_base) = (110.0, 150.0, 170.0, 140.0, 150.0);
    let headers = vec![
        list_plain_header("Fecha", Some(w_date), false, p),
        list_plain_header("Cliente", None, false, p),
        list_plain_header("Factura", Some(w_num), false, p),
        list_plain_header("Forma", Some(w_method), false, p),
        list_plain_header("Importe", Some(w_amount), true, p),
        list_plain_header(format!("En {BASE_CURRENCY}"), Some(w_base), true, p),
    ];
    let n = history.len();
    let rows: Vec<AnyElement> = history
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let id_open = h.d.id.clone();
            let mut method = list_cell(Some(w_method), false).gap_token(Space::S).child(if h.p.method.is_empty() { "—".to_string() } else { h.p.method.clone() });
            if !h.p.receipt_id.is_empty() {
                method = method.child(hero_chip_sized("Recibo", Tone::Default, ChipVariant::Tertiary, ChipSize::Sm, None, false, p));
            }
            let mut in_base = div().flex().flex_col().items_end().text_color(p.muted).child(match h.base {
                Some(b) => fmt(b),
                None => "Sin tasa".to_string(),
            });
            if h.p.rate != 0.0 {
                in_base = in_base.child(div().text_xs().child(format!("a {} ({})", js_number(h.p.rate), h.p.rate_source)));
            }
            let cells = vec![
                list_cell(Some(w_date), false).child(short_date_es(&h.p.date)).into_any_element(),
                list_cell(None, false).child(div().truncate().child(h.d.customer_name(customers))).into_any_element(),
                list_cell(Some(w_num), false).text_color(p.muted).child(h.d.number.clone()).into_any_element(),
                method.into_any_element(),
                list_cell(Some(w_amount), true).child(money(h.p.amount, &h.d.currency)).into_any_element(),
                list_cell(Some(w_base), true).child(in_base).into_any_element(),
            ];
            data_grid_row_at(i, n, ElementId::Name(format!("cb-h-{}-{}", h.d.id, h.p.id).into()), false, cells, p)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&id_open, cx)))
                .into_any_element()
        })
        .collect();
    ListView::new("cb-hist-scroll", p).min_width(760.0).headers(headers).rows(rows).into_any_element()
}

/* ── Gastos ─────────────────────────────────────────────────────────────── */

/// `VendorMark`: `Avatar size="sm" variant="soft"` con la inicial (el logo de su web se ve en el
/// panel web; el escritorio no descarga imágenes de fuera).
fn vendor_mark(name: &str, p: Palette) -> Div {
    let first: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    div()
        .size(px(32.0))
        .flex_none()
        .rounded_token(Radius::Card)
        .bg(p.chip_soft_bg(Tone::Default))
        .text_color(p.chip_soft_fg(Tone::Default))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .child(first)
}

fn cat_color(c: &Category) -> gpui::Hsla {
    color_from_hex(dinero::cat_hex(&c.color))
}

pub fn render_gastos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let new_btn = hero_button_md("gs-new", Some(IconName::Plus), "Nuevo gasto", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, window, cx| this.open_expense(None, window, cx)))
        .into_any_element();
    let header = PageHeader::new("Gastos", p)
        .eyebrow("DINERO")
        .description("Lo que sale, con su recibo. En otra moneda, con la tasa del día.")
        .action(new_btn);

    // «Gastos» y «Categorías» (`#/gastos` y `#/gastos/categorias`) + selector de periodo en `Toolbar`.
    let cats_view = app.gastos_categories;
    let view_tabs = Tabs::new(
        &app.tabs_reg,
        "gastos-view-tabs",
        vec![TabSpec::new("list", "Gastos"), TabSpec::new("cats", "Categorías")],
        if cats_view { "cats" } else { "list" },
        p,
    )
    .on_pick(crate::shared::cb1(cx, |this, k: &'static str, window, cx| {
        this.gastos_view(k == "cats", window, cx);
    }));
    let mut bar = Toolbar::new("gs-toolbar").left(view_tabs);
    if !cats_view {
        let per_items: Vec<SegmentedItem> = dinero::PERIODS
            .iter()
            .map(|&(key, label)| SegmentedItem::new(key, label))
            .collect();
        bar = bar.search(crate::shared::search_field(app, "gs-search-x", SearchWidth::Sm, p, cx)).action(
            Segmented::new(&app.tabs_reg, "gastos-period-tabs", per_items, app.home_period, p)
                .on_pick(crate::shared::cb1(cx, |this, key: &'static str, _w, cx| {
                    this.home_period = key;
                    this.save_period();
                    cx.notify();
                })),
        );
    }
    let page = div().w_full().flex().flex_col().gap_token(Space::Xl).child(header).child(bar);
    if cats_view {
        return page.child(categories_panel(app, p, cx)).into_any_element();
    }

    let today = today_iso();
    let q = app.in_ventas_search.read(cx).value().to_string();
    let expenses = &app.snapshot.expenses;
    let cats = &app.snapshot.categories;
    let data = dinero::expenses_view(expenses, app.home_period, &q, &today);
    let per_month = dinero::spent_by_month(expenses, 12, &today);

    // «Gastado por mes» con lo del periodo, su variación (subir es malo) y el pie.
    let chart = composed_chart_full(
        Some((&app.chart_hover_reg, "gastos-chart")),
        per_month.iter().map(|m| m.1.clone()).collect(),
        vec![ChartSeries { name: "Gastado".into(), kind: SeriesKind::Bar, color: p.chart_out, values: per_month.iter().map(|m| m.2).collect() }],
        220.0,
        app.dinero_chart_table,
        app.docs_chart_focus,
        chart_hover("gs-ch", per_month.len(), cx),
        vec![],
        "$",
        "",
        false,
        "Mes",
        None,
        p,
    );
    let mut action = div().flex().items_center().gap_token(Space::S).text_xs().text_color(p.muted).child("En el periodo").child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(fmt(data.now.sum)));
    if let Some(delta) = data.delta {
        action = action.child(trend_chip(delta, false, None, p));
    }
    action = action.child(table_toggle(app, "gs-ch-table", p, cx));
    let vendors_n = app.snapshot.vendors.len();
    let mut footer = format!(
        "{} {} en el periodo · {} con recibo · {vendors_n} proveedores",
        data.count,
        if data.count == 1 { "gasto" } else { "gastos" },
        data.with_receipt
    );
    if data.now.skipped > 0 {
        footer.push_str(&format!(" · {} sin tasa", data.now.skipped));
    }
    let chart_card = with_footer(
        widget_pro("Gastado por mes", Some(format!("Últimos 12 meses, en {BASE_CURRENCY}").into()), Some(action.into_any_element()), false, chart_wrap("gs-ch-outer", chart, cx), p),
        footer,
        p,
    );

    // «Por categoría»: la mayor arriba; sin color propio (o en gris), el de la paleta.
    let cat_of = |id: &str| cats.iter().find(|c| !id.is_empty() && c.id == id);
    let top = data.by_cat.first().map(|(id, _)| cat_of(id).map(|c| c.name.clone()).unwrap_or_else(|| "Sin categoría".into()));
    let donut_body: AnyElement = if data.by_cat.is_empty() {
        empty_state(IconName::Wallet, "Sin gastos", "En este periodo no hay gastos.", None, p).into_any_element()
    } else {
        let parts: Vec<DonutPart> = data
            .by_cat
            .iter()
            .map(|(id, sum)| {
                let c = cat_of(id);
                DonutPart {
                    label: c.map(|c| c.name.clone()).unwrap_or_else(|| "Sin categoría".into()),
                    value: *sum,
                    color: c.and_then(|c| dinero::donut_hex(&c.color)).map(color_from_hex),
                }
            })
            .collect();
        let money_fmt = |v: f64| fmt(v);
        let legend = legend_rows_max("gs-dn", &parts, 6, app.docs_donut_focus, &money_fmt, p, cx);
        let donut = donut_chart_fmt_max(&parts, 6, "Gastado", None, 150.0, DonutLayout::Stack, app.docs_donut_focus, legend, &money_fmt, p);
        donut_wrap("gs-dn-outer", donut, cx)
    };
    let donut_card = widget_pro("Por categoría", Some(top.map(|t| format!("La mayor: {t}")).unwrap_or_else(|| "En el periodo".into()).into()), None, false, donut_body, p);

    let page = page
        .child(charts_row(app, chart_card, donut_card))
        .when_some(budget_card(app, &today, p), |d, card| d.child(card))
        .when_some(explicit_recurring_card(app, p, cx), |d, card| d.child(card))
        .when_some(recurring_card(app, &today, &q, p, cx), |d, card| d.child(card));

    if data.months.is_empty() {
        let action = hero_button_md("gs-empty-new", Some(IconName::Plus), "Nuevo gasto", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, window, cx| this.open_expense(None, window, cx)))
            .into_any_element();
        let title = if expenses.is_empty() { "Todavía no hay gastos" } else { "Nada en este periodo" };
        return page
            .child(empty_state(IconName::Wallet, title, "Apunta lo que pagas con su recibo y sabrás cuánto te queda de verdad.", Some(action), p))
            .into_any_element();
    }
    page.child(expenses_grid(app, &data.months, p, cx)).into_any_element()
}

const GS_W_CAT: f32 = 150.0;
const GS_W_DATE: f32 = 104.0;
const GS_W_AMOUNT: f32 = 148.0;
const GS_W_END: f32 = 48.0;

/// La lista de gastos con la misma tabla que Ventas › Facturas (`data_grid_shell`): cabecera con
/// «marcar todos», casilla en cada fila y el importe a la derecha. Los meses van dentro de la misma
/// tabla como filas de grupo, con su total, en vez de una tarjeta por mes.
fn expenses_grid(app: &SchwarckApp, months: &[(String, Vec<&Expense>)], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all_ids: Vec<String> = months.iter().flat_map(|(_, l)| l.iter().map(|e| e.id.clone())).collect();
    let sel_n = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
    let all_state = if sel_n > 0 && sel_n == all_ids.len() {
        CheckState::Checked
    } else if sel_n > 0 {
        CheckState::Indeterminate
    } else {
        CheckState::Unchecked
    };
    let headers: Vec<AnyElement> = vec![
        list_select_header(
            "gs-sel-all",
            all_state,
            crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_all(&all_ids, cx)),
            p,
        ),
        list_plain_header("Gasto", None, false, p),
        list_plain_header("Categoría", Some(GS_W_CAT), false, p),
        list_plain_header("Fecha", Some(GS_W_DATE), false, p),
        list_plain_header("Importe", Some(GS_W_AMOUNT), true, p),
        list_actions_header(),
    ];
    let n_rows: usize = months.iter().map(|(_, l)| l.len() + 1).sum();
    let mut list_view = ListView::new("gs-list-x", p).min_width(680.0).headers(headers);
    let mut ri = 0usize;
    for (key, list) in months {
        let total: f64 = list.iter().map(|e| dinero::expense_base(e).unwrap_or(0.0)).sum();
        let n = list.len();
        ri += 1;
        let mut group_rows: Vec<AnyElement> = Vec::with_capacity(n);
        for e in list {
            group_rows.push(expense_row(app, e, ri, n_rows, p, cx));
            ri += 1;
        }
        list_view = list_view.group(
            dinero::month_text(key),
            Some(if n == 1 { "1 gasto".into() } else { format!("{n} gastos").into() }),
            Some(money(-total, BASE_CURRENCY).into()),
            GS_W_END - 4.0,
            group_rows,
        );
    }
    list_view.into_any_element()
}

/// «Se repiten cada mes»: los gastos de los dos meses anteriores que aún no están en este, con
/// «Apuntar hoy» en cada uno (una copia con la fecha de hoy, sin el recibo) y «Apuntar todos».
fn recurring_card(app: &SchwarckApp, today: &str, query: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    if !query.trim().is_empty() {
        return None;
    }
    let list = dinero::missing_recurring(&app.snapshot.expenses, today);
    if list.is_empty() {
        return None;
    }
    let ids: Vec<String> = list.iter().map(|e| e.id.clone()).collect();
    let all = (list.len() > 1).then(|| {
        hero_button("gs-rec-all", "Apuntar todos", BtnVariant::Secondary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.expenses_log_again(&ids, cx)))
            .into_any_element()
    });
    let mut rows = div().mx(px(-8.0)).flex().flex_col();
    for e in list.iter().take(8) {
        let cur = if e.currency.is_empty() { BASE_CURRENCY } else { e.currency.as_str() };
        let day = e.date.get(8..10).map(|d| d.trim_start_matches('0').to_string()).unwrap_or_default();
        let desc = format!("El mes pasado, el {day} · {}", money(e.amount, cur));
        let name = if e.vendor.trim().is_empty() || e.title.to_lowercase().contains(&e.vendor.to_lowercase()) { e.title.clone() } else { format!("{} · {}", e.title, e.vendor) };
        let one = vec![e.id.clone()];
        rows = rows.child(
            ListRow::new(format!("gs-rec-row-{}", e.id), name, p)
                .lead(vendor_mark(if e.vendor.is_empty() { &e.title } else { &e.vendor }, p))
                .detail(desc)
                .trailing(
                    hero_button(ElementId::Name(format!("gs-rec-{}", e.id).into()), "Apuntar hoy", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.expenses_log_again(&one, cx))),
                ),
        );
    }
    let n = list.len();
    let desc = if n == 1 { "Estuvo los dos meses anteriores y aún no está en este".to_string() } else { format!("{n} gastos de los dos meses anteriores aún no están en este") };
    Some(panel("Se repiten cada mes", Some(desc), all, rows, p).into_any_element())
}

/// El presupuesto de gasto del mes del espacio elegido (el que se pone en Negocio › Espacios), con
/// lo gastado este mes y cuánto queda. Sin espacio elegido o sin presupuesto, nada.
fn budget_card(app: &SchwarckApp, today: &str, p: Palette) -> Option<AnyElement> {
    let sp = app.current_space().filter(|s| s.monthly_budget > 0.0)?;
    let month = dinero::period_range("month", today).range;
    let spent = dinero::spent(&app.snapshot.expenses, &month).sum;
    let (text, tone) = budget_text(spent, sp.monthly_budget);
    let ratio = (spent / sp.monthly_budget).clamp(0.0, 1.0) as f32;
    let name = if sp.key.is_empty() { sp.name.clone() } else { sp.key.clone() };
    let label = format!("Presupuesto de {name} en {}", dinero::month_text(today.get(..7).unwrap_or(today)).to_lowercase());
    Some(hero_card(CardVariant::Default, p).child(progress_meter("gs-budget", label, text, ratio, p.tone_fg(tone), p)).into_any_element())
}

/// «$120 de $300 · quedan $180» y su tono: verde hasta el 80 %, ámbar hasta el 100 % y rojo pasado.
pub fn budget_text(spent: f64, budget: f64) -> (String, Tone) {
    let left = budget - spent;
    if left < 0.0 {
        (format!("{} de {} · te pasaste {}", fmt(spent), fmt(budget), fmt(-left)), Tone::Danger)
    } else {
        let tone = if spent > budget * 0.8 { Tone::Warning } else { Tone::Success };
        (format!("{} de {} · quedan {}", fmt(spent), fmt(budget), fmt(left)), tone)
    }
}

/// Una fila de la tabla de gastos: la casilla, el proveedor con el concepto y lo de debajo, la
/// categoría, la fecha, el importe (con lo que vale en la principal) y el clip del recibo.
fn expense_row(app: &SchwarckApp, e: &Expense, ri: usize, n_rows: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let sel = app.selected_ids.contains(&e.id);
    let vendor = app.snapshot.vendors.iter().find(|v| !e.vendor_id.is_empty() && v.id == e.vendor_id);
    let vendor_name = vendor.map(|v| v.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| e.vendor.clone());
    let desc: Vec<String> = [vendor_name.clone(), e.method.clone()].into_iter().filter(|s| !s.is_empty()).collect();
    let mark_name = if !vendor_name.is_empty() { vendor_name.clone() } else { e.title.clone() };
    let id_sel = e.id.clone();
    let check = list_select_cell(
        ElementId::Name(format!("gs-chk-{}", e.id).into()),
        sel,
        crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_id(&id_sel, cx)),
        p,
    );
    let name = list_cell(None, false)
        .gap(px(10.0))
        .child(vendor_mark(&mark_name, p))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(e.title.clone()))
                .when(!desc.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(desc.join(" · ")))),
        );
    let cat_cell = match app.snapshot.categories.iter().find(|c| !e.category_id.is_empty() && c.id == e.category_id) {
        Some(c) => list_cell(Some(GS_W_CAT), false).child(
            div()
                .flex()
                .min_w(px(0.0))
                .items_center()
                .gap_token(Space::Xs)
                .rounded_full()
                .bg(p.surface_tertiary)
                .px(px(6.0))
                .h(px(22.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(div().flex_none().size(px(6.0)).rounded_full().bg(cat_color(c)))
                .child(div().truncate().child(c.name.clone())),
        ),
        None => list_cell(Some(GS_W_CAT), false).text_sm().text_color(p.muted).child("—"),
    };
    let date_cell = list_cell(Some(GS_W_DATE), false).text_sm().text_color(p.muted).child(short_date_es(&e.date));
    let cur = if e.currency.is_empty() { BASE_CURRENCY } else { e.currency.as_str() };
    let mut amount = div().flex().flex_col().items_end().text_sm().child(div().text_color(p.fg).child(money(-e.amount, cur)));
    if cur != BASE_CURRENCY {
        amount = amount.child(div().text_xs().text_color(p.muted).child(match dinero::expense_base(e) {
            Some(b) => format!("≈ {}", money(-b, BASE_CURRENCY)),
            None => "Sin tasa".to_string(),
        }));
    }
    let amount_cell = list_cell(Some(GS_W_AMOUNT), true).child(amount);
    let mut menu_items = vec![
        MenuItem::new("edit", "Editar").icon(IconName::Pencil),
        MenuItem::new("repeat", "Repetir hoy").icon(IconName::Copy),
    ];
    let receipt_opt = e.receipt_id().map(|rid| {
        let stored = schwarck_core::storage::FileRef::from_value(&e.receipt);
        let url = format!("{}/api/admin/crm/files/{rid}", schwarck_core::pages::WEB_ORIGIN);
        (stored, url)
    });
    if receipt_opt.is_some() {
        menu_items.push(MenuItem::new("receipt", "Ver el recibo").icon(IconName::Paperclip));
    }
    menu_items.push(MenuItem::new("delete", "Borrar").icon(IconName::TrashBin).danger(true).divider_before(true));
    let (id_m, title_m, has_rc) = (e.id.clone(), e.title.clone(), receipt_opt.is_some());
    let end = div().w(px(GS_W_END)).flex_none().flex().items_center().justify_end().child(crate::shared::more_menu(
        app,
        format!("gs-more-{}", e.id),
        BtnVariant::Ghost,
        menu_items,
        200.0,
        move |this, k, window, cx| match k {
            "edit" => this.open_expense(Some(&id_m), window, cx),
            "repeat" => this.expenses_log_again(&[id_m.clone()], cx),
            "receipt" => {
                if let Some((ref stored, ref url)) = receipt_opt {
                    match stored {
                        Some(f) => this.open_stored(f.clone(), cx),
                        None => cx.open_url(url),
                    }
                }
            }
            "delete" => this.request_delete(
                ConfirmDelete {
                    table: "crm_expenses",
                    ids: vec![id_m.clone()],
                    heading: format!("¿Borrar «{title_m}»?"),
                    message: if has_rc { "No se puede deshacer. Su recibo se queda guardado en Supabase.".into() } else { "No se puede deshacer.".into() },
                    close_editor: false,
                },
                cx,
            ),
            _ => {}
        },
        p,
        cx,
    ));
    let cells = vec![
        check.into_any_element(),
        name.into_any_element(),
        cat_cell.into_any_element(),
        date_cell.into_any_element(),
        amount_cell.into_any_element(),
        end.into_any_element(),
    ];
    let id_open = e.id.clone();
    data_grid_row_at(ri, n_rows, ElementId::Name(format!("gs-row-{}", e.id).into()), sel, cells, p)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _ev, window, cx| this.open_expense(Some(&id_open), window, cx)))
        .into_any_element()
}

/// `Categorias`: cada una con su color (tocarlo pasa al siguiente), su nombre, cuántos gastos la
/// usan, subir, bajar, archivar o activar y, si no la usa nadie, borrar.
fn categories_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let cats = dinero::sorted_categories(&app.snapshot.categories, true);
    // `<Button size="sm"><Plus />Nueva</Button>`.
    let add = hero_button_icon("gs-cat-new", IconName::Plus, "Nueva", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.category_new(window, cx)));
    let mut list = div().flex().flex_col().gap_token(Space::S);
    let last = cats.len().saturating_sub(1);
    for (i, c) in cats.iter().enumerate() {
        let uses = app.snapshot.expenses.iter().filter(|e| e.category_id == c.id).count();
        let cid = c.id.clone();
        let swatch = div()
            .id(ElementId::Name(format!("gs-cat-col-{}", c.id).into()))
            .size(px(24.0))
            .flex_none()
            .rounded_full()
            .border_2()
            .border_color(p.surface)
            .bg(cat_color(c))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _w, cx| this.category_next_color(&cid, cx))).pressable(None, 999.0, p);
        let name: AnyElement = match app.cat_inputs.get(&c.id) {
            Some(st) => crate::shared::input_on_card(app, st, p).into_any_element(),
            None => {
                let cid = c.id.clone();
                let text = c.name.clone();
                hero_field_secondary(div().px_token(Space::M).text_sm().text_color(p.fg).child(text).into_any_element(), false, p)
                    .id(ElementId::Name(format!("gs-cat-name-{}", c.id).into()))
                    .cursor_text()
                    .on_click(cx.listener(move |this, _ev, window, cx| this.category_input(&cid, true, window, cx)))
                    .into_any_element()
            }
        };
        let seg = |key: &str, ico: Option<IconName>, label: Option<&str>, edge: SegmentEdge, enabled: bool| {
            group_segment_button_edge_ex(
                ElementId::Name(format!("gs-cat-{key}-{}", c.id).into()),
                ico,
                label.map(|l| SharedString::from(l.to_string())),
                BtnVariant::Ghost,
                BtnSize::Sm,
                edge,
                !enabled,
                p,
            )
        };
        let (up_id, down_id, arch_id, del_id) = (c.id.clone(), c.id.clone(), c.id.clone(), c.id.clone());
        let mut group: Vec<AnyElement> = vec![
            seg("up", Some(IconName::ArrowUp), None, SegmentEdge::Left, i > 0)
                .when(i > 0, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.category_move(&up_id, true, cx))))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            seg("down", Some(IconName::ArrowDown), None, SegmentEdge::Middle, i < last)
                .when(i < last, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.category_move(&down_id, false, cx))))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            seg("arch", None, Some(if c.archived { "Activar" } else { "Archivar" }), if uses == 0 { SegmentEdge::Middle } else { SegmentEdge::Right }, true)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.category_toggle_archived(&arch_id, cx)))
                .into_any_element(),
        ];
        if uses == 0 {
            group.push(button_group_separator(false, p).into_any_element());
            group.push(
                seg("del", Some(IconName::TrashBin), None, SegmentEdge::Right, true)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.category_delete(&del_id, cx)))
                    .into_any_element(),
            );
        }
        list = list.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_token(Space::S)
                .rounded_token(Radius::Card)
                .bg(p.surface_secondary)
                .p_token(Space::S)
                .when(c.archived, |d| d.opacity(0.6))
                .child(swatch)
                .child(div().flex_1().min_w(px(160.0)).child(name))
                .child(div().text_xs().text_color(p.muted).child(if uses == 0 {
                    "Sin gastos".to_string()
                } else {
                    format!("{uses} {}", if uses == 1 { "gasto" } else { "gastos" })
                }))
                .child(button_group(group, BtnVariant::Ghost, p)),
        );
    }
    panel("Categorías", Some("Archivar una la quita del formulario sin tocar los gastos que ya la usan.".into()), Some(add.into_any_element()), list, p).into_any_element()
}

/// La `ActionBar` de Gastos: «Repetir hoy», «Cambiar categoría», «Exportar CSV» y «Borrar».
pub fn action_bar(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    let n = app.snapshot.expenses.iter().filter(|e| app.selected_ids.contains(&e.id)).count();
    if n == 0 {
        return None;
    }
    let actions: [(&'static str, IconName, &str, bool); 4] = [
        ("repeat", IconName::Copy, "Repetir hoy", false),
        ("category", IconName::Tag, "Cambiar categoría", false), ("csv", IconName::ArrowDownToLine, "Exportar CSV", false), ("delete", IconName::TrashBin, "Borrar", true),
    ];
    let els: Vec<AnyElement> = actions
        .into_iter()
        .map(|(id, ico, label, danger)| {
            action_bar_button(ElementId::Name(format!("gsb-{id}").into()), ico, label, danger, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, window, cx| this.expenses_bulk(id, window, cx)))
                .into_any_element()
        })
        .collect();
    let clear = action_bar_clear("gsb-clear", p)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.selected_ids.clear();
            cx.notify();
        }))
        .into_any_element();
    Some(floating_action_bar(app.action_bar_seq, n, els, clear, p).into_any_element())
}

/* ── Lo que hace la pantalla ───────────────────────────────────────────── */

/// Enlace de Dinero con Ventas: ingresos en camino (facturas, vencidas, cotizaciones y propuestas)
/// y proyección neta descontando gastos recurrentes mensuales.
fn sales_linkage_section(app: &SchwarckApp, today: &str, collected_month: f64, spent_month: f64, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let link = dinero::sales_linkage(&app.snapshot.docs, &app.snapshot.expenses, today);
    let proj = link.projected_net(collected_month, spent_month);
    let kpis = rich_grid(
        if app.view_w >= 1024.0 { 4 } else { 2 },
        vec![
            Stat::new("En camino (facturas)", fmt(link.incoming_sum), p)
                .icon(IconName::Receipt)
                .tone(Tone::Accent)
                .hint(format!("{} al día por cobrar", link.incoming_invoices.len()))
                .into_any_element(),
            Stat::new("Vencidas / reposición", fmt(link.overdue_sum), p)
                .icon(IconName::TriangleExclamation)
                .tone(if link.overdue_sum > 0.0 { Tone::Danger } else { Tone::Success })
                .hint(format!("{} por reclamar", link.overdue_invoices.len()))
                .into_any_element(),
            Stat::new("Aceptadas por facturar", fmt(link.accepted_sum), p)
                .icon(IconName::CircleCheck)
                .tone(Tone::Success)
                .hint(format!("{} cotiz./propuestas firmadas", link.accepted_docs.len()))
                .into_any_element(),
            Stat::new("Propuestas en camino", fmt(link.pending_sum), p)
                .icon(IconName::PaperPlane)
                .hint(format!("{} enviadas sin respuesta", link.pending_docs.len()))
                .into_any_element(),
        ],
    );
    let mut pipeline_rows: Vec<AnyElement> = Vec::new();
    for (i, d) in link.accepted_docs.iter().chain(link.pending_docs.iter()).take(5).enumerate() {
        let did = d.id.clone();
        let accepted = matches!(d.status.as_str(), "accepted" | "signed");
        let who = d
            .customer
            .as_ref()
            .map(|c| c.name.trim())
            .filter(|s| !s.is_empty())
            .or_else(|| app.snapshot.customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.trim()).filter(|s| !s.is_empty()))
            .unwrap_or("Sin cliente");
        let kind_lbl = if d.doc_type == "proposal" { "Propuesta" } else { "Cotización" };
        let title = if d.number.is_empty() { kind_lbl.to_string() } else { format!("{} · {kind_lbl}", d.number) };
        let badge = hero_chip_sized(
            if accepted { "Aceptada" } else { "Enviada" },
            if accepted { Tone::Success } else { Tone::Accent },
            ChipVariant::Soft,
            ChipSize::Sm,
            None,
            false,
            p,
        )
        .into_any_element();
        pipeline_rows.push(
            linked_doc_row(
                ElementId::Name(format!("cb-pipe-{i}").into()),
                if d.doc_type == "proposal" { IconName::PaperPlane } else { IconName::FileText },
                if accepted { p.success } else { p.accent },
                title,
                who.to_string(),
                money(d.totals().total, if d.currency.is_empty() { BASE_CURRENCY } else { &d.currency }),
                badge,
                p,
            )
            .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&did, cx)))
            .into_any_element(),
        );
    }
    let pipe_body: AnyElement = if pipeline_rows.is_empty() {
        muted_text("No hay cotizaciones ni propuestas enviadas o aceptadas pendientes.", p).into_any_element()
    } else {
        vstack(Space::Xs, pipeline_rows).into_any_element()
    };
    let pipe_panel = panel("Pipeline desde Ventas", Some("Propuestas y cotizaciones con ingreso potencial".into()), None, pipe_body, p);

    let proj_rows = wizard_review_card(
        vec![
            ("Cobrado este mes".into(), fmt(collected_month)),
            ("Facturas en camino + vencidas".into(), format!("+ {}", fmt(link.incoming_sum + link.overdue_sum))),
            ("Gastado este mes".into(), format!("− {}", fmt(spent_month))),
            (format!("Recurrentes mensuales ({})", link.recurring_count), format!("− {}", fmt(link.recurring_monthly))),
            ("Flujo neto proyectado".into(), fmt(proj)),
        ],
        p,
    );
    let rec_btn = hero_button_icon("cb-go-gastos", IconName::ArrowsRotateRight, "Ver recurrentes", BtnVariant::Secondary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(crate::Section::Gastos, cx)))
        .into_any_element();
    let proj_panel = panel(
        "Flujo neto proyectado",
        Some(if proj >= 0.0 { "Balance positivo estimado".into() } else { "Déficit estimado — revisa vencidas".into() }),
        Some(rec_btn),
        vstack(Space::M, vec![proj_rows.into_any_element()]),
        p,
    );
    let pair = rich_grid(if app.view_w >= 960.0 { 2 } else { 1 }, vec![pipe_panel.into_any_element(), proj_panel.into_any_element()]);
    vstack(Space::M, vec![kpis.into_any_element(), pair.into_any_element()]).into_any_element()
}

/// Tarjeta de gastos explícitamente marcados como recurrentes (suscripciones, mantenimiento, hosting…).
fn explicit_recurring_card(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    let list = dinero::recurring_expenses(&app.snapshot.expenses);
    if list.is_empty() {
        return None;
    }
    let monthly = dinero::monthly_recurring_total(&app.snapshot.expenses);
    let rows: Vec<AnyElement> = list
        .iter()
        .take(10)
        .map(|e| {
            let cur = if e.currency.is_empty() { BASE_CURRENCY } else { e.currency.as_str() };
            let one = vec![e.id.clone()];
            let sub = format!("{} · último el {}", dinero::recurrence_label(&e.recurrence), short_date_es(&e.date));
            let btn = hero_button(ElementId::Name(format!("gs-exrec-{}", e.id).into()), "Apuntar hoy", BtnVariant::Ghost, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| this.expenses_log_again(&one, cx)))
                .into_any_element();
            linked_doc_row(
                ElementId::Name(format!("gs-exrec-row-{}", e.id).into()),
                IconName::ArrowsRotateRight,
                p.accent,
                e.title.clone(),
                sub,
                money(e.amount, cur),
                btn,
                p,
            )
            .into_any_element()
        })
        .collect();
    let desc = format!("{} activos · compromiso estimado {}/mes", list.len(), fmt(monthly));
    Some(panel("Pagos y gastos recurrentes", Some(desc), None, vstack(Space::Xs, rows), p).into_any_element())
}

/// Modal flotante «Estado de negocio»: brief ejecutivo con copiar, WhatsApp, correo y PDF.
pub fn render_business_brief_modal(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let today = today_iso();
    let raw_name = schwarck_core::negocio::text(&app.biz, "name");
    let studio = if raw_name.trim().is_empty() { "Schwarck".to_string() } else { raw_name.trim().to_string() };
    let brief = dinero::business_brief_text(&app.snapshot.docs, &app.snapshot.expenses, &app.snapshot.customers, &today, app.bcv_rate, &studio);
    let month_r = dinero::period_range("month", &today).range;
    let col = dinero::collected(&app.snapshot.docs, &month_r).sum;
    let sp = dinero::spent(&app.snapshot.expenses, &month_r).sum;
    let link = dinero::sales_linkage(&app.snapshot.docs, &app.snapshot.expenses, &today);
    let kpis = rich_grid(
        3,
        vec![
            Stat::new("Neto del mes", fmt(col - sp), p).tone(if col >= sp { Tone::Success } else { Tone::Danger }).into_any_element(),
            Stat::new("En camino", fmt(link.incoming_sum + link.overdue_sum), p).tone(Tone::Accent).into_any_element(),
            Stat::new("Recurrentes / mes", fmt(link.recurring_monthly), p).into_any_element(),
        ],
    );
    let b_copy = brief.clone();
    let b_wa = brief.clone();
    let b_mail = brief.clone();
    let subj = format!("Estado de negocio — {studio} ({today})");
    let footer = modal_footer_row(
        vec![
            hero_button_md("bb-pdf", Some(IconName::Printer), "Exportar PDF", BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.export_business_brief_pdf(cx)))
                .into_any_element(),
        ],
        vec![
            hero_button_md("bb-mail", Some(IconName::Envelope), "Correo", BtnVariant::Secondary, p)
                .on_click(move |_ev, _w, cx| {
                    cx.open_url(&format!("mailto:?subject={}&body={}", schwarck_core::work::urlencode(&subj), schwarck_core::work::urlencode(&b_mail)));
                })
                .into_any_element(),
            hero_button_md("bb-wa", Some(IconName::Comment), "WhatsApp", BtnVariant::Secondary, p)
                .on_click(move |_ev, _w, cx| {
                    cx.open_url(&format!("https://wa.me/?text={}", schwarck_core::work::urlencode(&b_wa)));
                })
                .into_any_element(),
            hero_button_md("bb-copy", Some(IconName::Copy), "Copiar", BtnVariant::Primary, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.copy_text_toast(b_copy.clone(), "Estado de negocio copiado", cx);
                }))
                .into_any_element(),
        ],
    );
    floating_sheet_modal(
        "business-brief-modal",
        app.brief_seq.wrapping_add(900),
        660.0,
        (vh - 210.0).clamp(320.0, 560.0),
        Some("DINERO · INFORME EJECUTIVO".into()),
        "Estado de negocio",
        Some(format!("Corte al {today} · Tasa BCV: {:.2} Bs/USD", app.bcv_rate).into()),
        None,
        vstack(Space::M, vec![kpis.into_any_element(), summary_preview_box("bb-prev", brief, 320.0, p).into_any_element()]).into_any_element(),
        Some(footer.into_any_element()),
        crate::shared::cb0(cx, |this, _w, cx| this.close_modal(cx)),
        p,
    )
}

impl SchwarckApp {
    pub fn open_business_brief(&mut self, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        self.brief_seq += 1;
        self.active_modal = Some(ModalKind::BusinessBrief);
        cx.notify();
    }

    pub fn export_business_brief_pdf(&mut self, cx: &mut Context<Self>) {
        let today = today_iso();
        let raw_name = schwarck_core::negocio::text(&self.biz, "name");
        let studio = if raw_name.trim().is_empty() { "Schwarck".to_string() } else { raw_name.trim().to_string() };
        let brief = dinero::business_brief_text(&self.snapshot.docs, &self.snapshot.expenses, &self.snapshot.customers, &today, self.bcv_rate, &studio);
        let link = dinero::sales_linkage(&self.snapshot.docs, &self.snapshot.expenses, &today);
        let month_r = dinero::period_range("month", &today).range;
        let col = dinero::collected(&self.snapshot.docs, &month_r).sum;
        let sp = dinero::spent(&self.snapshot.expenses, &month_r).sum;
        let mut doc = DocRecord {
            id: format!("brief-{today}"),
            doc_type: "proposal".into(),
            number: format!("EST-{today}"),
            title: format!("Estado de negocio — {studio}"),
            status: "draft".into(),
            currency: BASE_CURRENCY.into(),
            issue_date: today.clone(),
            ..Default::default()
        };
        doc.extra.insert(
            "blocks".into(),
            serde_json::json!([
                {
                    "id": "b-kpi",
                    "kind": "numbers",
                    "title": "Resumen ejecutivo",
                    "items": [
                        { "id": "k1", "value": fmt(col), "label": "Cobrado este mes", "note": "" },
                        { "id": "k2", "value": fmt(sp), "label": "Gastado este mes", "note": "" },
                        { "id": "k3", "value": fmt(link.incoming_sum + link.overdue_sum), "label": "Por cobrar", "note": "" }
                    ]
                },
                {
                    "id": "b-body",
                    "kind": "intro",
                    "title": "Detalle del periodo",
                    "body": brief
                }
            ]),
        );
        let brand = self.pdf_brand();
        let dir = self.pdf_dir();
        match schwarck_pdf::export_doc_pdf_to_dir_branded(&dir, &doc, None, &brand) {
            Ok(path) => {
                let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("estado-de-negocio.pdf").to_string();
                self.push_toast(format!("PDF guardado: {fname}"), Tone::Success, cx);
                cx.open_url(&crate::pages_view::file_url(&path));
            }
            Err(e) => self.push_toast(format!("No se pudo exportar el PDF: {e}"), Tone::Danger, cx),
        }
    }

/// «Cierre del mes» (Cobros y el buscador): horas, facturado, cobrado, gastado y lo que queda
    /// del mes (`offset` 0 = este, -1 = el pasado) en texto para pegar; con «Todos», por espacio.
    pub fn copy_month_close(&mut self, offset: i32, cx: &mut Context<Self>) {
        let today = today_iso();
        let keys = dinero::month_keys(2, &today);
        let key = if offset < 0 { keys.first() } else { keys.last() }.cloned().unwrap_or_default();
        let scope = self.current_space().map(|s| s.name.clone()).unwrap_or_default();
        let by_space: &[schwarck_core::spaces::Space] = if self.space_filter.is_all() { &self.spaces } else { &[] };
        let text = schwarck_core::spaces::month_close_text(&self.snapshot, by_space, &self.biz, &key, &today, &scope);
        self.copy_text_toast(text, format!("Copiaste el cierre {}", crate::hours::month_range(offset)), cx);
    }

    /// `useEffect(() => ensureCategories(), [])`: la primera vez se proponen las categorías de
    /// siempre. Solo con la cuenta ya descargada (si no, se duplicarían las que creó la web).
    pub fn gastos_ensure_categories(&mut self) {
        if !self.snapshot.categories.is_empty() || !self.db.crm_pulled_once() {
            return;
        }
        if self.db.ensure_categories().unwrap_or(0) > 0 {
            self.refresh_data();
        }
    }

    /// «Gastos» o «Categorías».
    pub fn gastos_view(&mut self, categories: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Es la misma pantalla con otra ruta: lo marcado sigue marcado.
        self.gastos_categories = categories;
        if categories {
            let ids: Vec<String> = self.snapshot.categories.iter().map(|c| c.id.clone()).collect();
            for id in ids {
                self.category_input(&id, false, window, cx);
            }
        }
        cx.notify();
    }

    /// El campo del nombre de una categoría (se guarda al escribir, como `onChange` → `put`).
    pub fn category_input(&mut self, id: &str, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.cat_inputs.contains_key(id) {
            let Some(name) = self.snapshot.categories.iter().find(|c| c.id == id).map(|c| c.name.clone()) else { return };
            let st = cx.new(|cx| InputState::new(window, cx).default_value(name));
            let cid = id.to_string();
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Change => {
                    let text: String = st.read(cx).value().chars().take(60).collect();
                    if let Some(mut c) = this.snapshot.categories.iter().find(|c| c.id == cid).cloned()
                        && c.name != text
                    {
                        c.name = text;
                        let _ = this.db.save_category(c);
                        this.refresh_data();
                        cx.notify();
                    }
                }
                _ => cx.notify(),
            })
            .detach();
            self.cat_inputs.insert(id.to_string(), st);
        }
        if focus && let Some(st) = self.cat_inputs.get(id).cloned() {
            st.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    /// «Nueva»: «Nueva categoría» con el color que toca, al final.
    pub fn category_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = dinero::new_category(&self.snapshot.categories);
        if let Ok(saved) = self.db.save_category(c) {
            self.refresh_data();
            self.category_input(&saved.id, false, window, cx);
        }
        cx.notify();
    }

    pub fn category_next_color(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(mut c) = self.snapshot.categories.iter().find(|c| c.id == id).cloned() {
            c.color = dinero::next_color(&c.color).into();
            let _ = self.db.save_category(c);
            self.refresh_data();
        }
        cx.notify();
    }

    pub fn category_move(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let sorted = dinero::sorted_categories(&self.snapshot.categories, true);
        let Some(i) = sorted.iter().position(|c| c.id == id) else { return };
        for c in dinero::move_category(&self.snapshot.categories, i, up) {
            let _ = self.db.save_category(c);
        }
        self.refresh_data();
        cx.notify();
    }

    pub fn category_toggle_archived(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(mut c) = self.snapshot.categories.iter().find(|c| c.id == id).cloned() {
            c.archived = !c.archived;
            let _ = self.db.save_category(c);
            self.refresh_data();
        }
        cx.notify();
    }

    /// La papelera solo sale si ningún gasto la usa (y en la web se borra sin preguntar).
    pub fn category_delete(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.snapshot.expenses.iter().any(|e| e.category_id == id) {
            return;
        }
        let _ = self.db.delete_category(id);
        self.cat_inputs.remove(id);
        self.refresh_data();
        cx.notify();
    }

    /// Abre `ExpenseForm`: nuevo (la moneda principal, hoy, BCV y la primera categoría) o el gasto.
    pub fn open_expense(&mut self, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let first_cat = dinero::sorted_categories(&self.snapshot.categories, false).first().map(|c| c.id.clone()).unwrap_or_default();
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        let found = id.and_then(|id| self.snapshot.expenses.iter().find(|e| e.id == id)).cloned();
        match &found {
            Some(e) => {
                let vendor = self.snapshot.vendors.iter().find(|x| !e.vendor_id.is_empty() && x.id == e.vendor_id);
                v.insert("title", e.title.clone());
                v.insert("amount", forms::amount_text_es(e.amount));
                v.insert("currency", if e.currency.is_empty() { BASE_CURRENCY.into() } else { e.currency.clone() });
                v.insert("rate", forms::amount_text_es(e.rate));
                v.insert("source", if e.rate_source.is_empty() { "BCV".into() } else { e.rate_source.clone() });
                v.insert("date", if e.date.is_empty() { forms::local_today() } else { e.date.clone() });
                v.insert("category", e.category_id.clone());
                v.insert("vendor", vendor.map(|x| x.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| e.vendor.clone()));
                v.insert("domain", vendor.map(|x| x.domain.clone()).unwrap_or_default());
                v.insert("method", e.method.clone());
                v.insert("recurrence", e.recurrence.clone());
                v.insert("notes", e.notes.clone());
                v.insert("receipt", if e.receipt.is_object() { e.receipt.to_string() } else { String::new() });
            }
            None => {
                v.insert("amount", "0".into());
                v.insert("currency", BASE_CURRENCY.into());
                v.insert("rate", "0".into());
                v.insert("source", "BCV".into());
                v.insert("date", forms::local_today());
                v.insert("category", first_cat);
            }
        }
        self.editing_expense_id = found.map(|e| e.id);
        let kind = if self.editing_expense_id.is_some() { ModalKind::EditExpense } else { ModalKind::NewExpense };
        self.prefill_form(kind, v, window, cx);
    }

    /// `onSubmit` de `ExpenseForm`: valida, pone al día el proveedor y guarda.
    pub fn submit_expense(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) -> bool {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let num = |k: &str| forms::parse_amount_es(v.get(k).map(String::as_str).unwrap_or("")).unwrap_or(0.0);
        let currency = Some(text("currency")).filter(|c| !c.is_empty()).unwrap_or_else(|| BASE_CURRENCY.into());
        let needs_rate = currency != BASE_CURRENCY;
        let (title, amount, rate) = (text("title"), num("amount"), num("rate"));
        if let Some(err) = dinero::expense_error(&title, amount, needs_rate, rate) {
            self.form_error = Some(err.into());
            cx.notify();
            return false;
        }
        let editing = self.editing_expense_id.clone();
        let mut x = editing.as_ref().and_then(|id| self.snapshot.expenses.iter().find(|e| &e.id == id)).cloned().unwrap_or_default();
        let cat = text("category");
        let clean_cat = if self.snapshot.categories.iter().any(|c| c.id == cat) { cat } else { String::new() };
        let vendor_name = text("vendor");
        let (vendor_id, vendor_save) = dinero::upsert_vendor(&vendor_name, &dinero::clean_domain(&text("domain")), &clean_cat, &self.snapshot.vendors);
        if let Some(vd) = vendor_save {
            let _ = self.db.save_vendor(vd);
        }
        x.title = title.chars().take(120).collect();
        x.amount = schwarck_core::finance::round2(amount);
        x.currency = currency;
        x.rate = if needs_rate { rate } else { 0.0 };
        x.rate_base = if needs_rate { BASE_CURRENCY.into() } else { String::new() };
        x.rate_source = if needs_rate { text("source") } else { String::new() };
        x.date = Some(text("date")).filter(|d| !d.is_empty()).unwrap_or_else(forms::local_today);
        x.category_id = clean_cat;
        x.method = text("method").chars().take(60).collect();
        x.recurrence = dinero::recurrence_from_label(&text("recurrence")).into();
        x.notes = text("notes").chars().take(2000).collect();
        x.vendor = vendor_name;
        x.vendor_id = vendor_id;
        x.receipt = serde_json::from_str::<Value>(&text("receipt")).ok().filter(Value::is_object).unwrap_or(Value::Null);
        x.extra.remove("concept");
        if editing.is_none() {
            self.stamp_space(&mut x);
        }
        let _ = self.db.save_expense(x);
        self.editing_expense_id = None;
        self.close_modal(cx);
        self.reload(if editing.is_some() { "Gasto guardado" } else { "Gasto añadido" }, Tone::Success, cx);
        true
    }

    /// La papelera del formulario: «¿Eliminar «t»?» (con el aviso de que su recibo se queda en Supabase).
    pub fn expense_ask_delete(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.editing_expense_id.as_ref().and_then(|id| self.snapshot.expenses.iter().find(|e| &e.id == id)).cloned() else { return };
        self.request_delete(
            ConfirmDelete {
                table: "crm_expenses",
                ids: vec![e.id.clone()],
                heading: format!("¿Eliminar «{}»?", e.title),
                message: if e.receipt_id().is_some() { "Su recibo se queda guardado en Supabase.".into() } else { String::new() },
                close_editor: true,
            },
            cx,
        );
    }

    /// Lo que pasa al confirmar: desde el formulario se cierra sin aviso; desde la barra, «Gasto
    /// borrado.» o «N gastos borrados.» y se suelta lo marcado.
    pub fn expenses_delete_now(&mut self, ids: &[String], from_form: bool, cx: &mut Context<Self>) {
        for id in ids {
            let _ = self.db.delete_expense(id);
            self.selected_ids.remove(id);
        }
        if from_form {
            self.editing_expense_id = None;
            self.close_modal(cx);
            self.refresh_data();
            cx.notify();
        } else {
            self.selected_ids.clear();
            self.refresh_data();
            let n = ids.len();
            self.push_toast(if n == 1 { "Gasto borrado.".to_string() } else { format!("{n} gastos borrados.") }, Tone::Default, cx);
        }
    }

    /// Las acciones de la barra sobre lo marcado.
    /// «Apuntar hoy» de «Se repiten cada mes»: una copia de cada uno con la fecha de hoy y sin
    /// el recibo (el importe y la tasa, los del mes pasado).
    pub fn expenses_log_again(&mut self, ids: &[String], cx: &mut Context<Self>) {
        let chosen: Vec<Expense> = self.snapshot.expenses.iter().filter(|e| ids.contains(&e.id)).cloned().collect();
        let n = chosen.len();
        let mut failed = None;
        for e in chosen {
            let mut copy = e;
            copy.id.clear();
            copy.date = today_iso();
            copy.receipt = Value::Null;
            if let Err(err) = self.db.save_expense(copy) {
                failed = Some(err.to_string());
            }
        }
        match failed {
            Some(err) => self.reload(format!("No se pudo apuntar: {err}"), Tone::Danger, cx),
            None => {
                let what = if n == 1 { "Apuntado con fecha de hoy".to_string() } else { format!("{n} apuntados con fecha de hoy") };
                self.reload(format!("{what}. Si el importe cambió, ábrelo y corrígelo"), Tone::Default, cx);
            }
        }
    }

    pub fn expenses_bulk(&mut self, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        let chosen: Vec<Expense> = self.snapshot.expenses.iter().filter(|e| self.selected_ids.contains(&e.id)).cloned().collect();
        if chosen.is_empty() {
            return;
        }
        match action {
            // Los gastos que se repiten (alquiler, suscripciones): una copia con la fecha de hoy y sin
            // el recibo, que es del gasto original.
            "repeat" => {
                let n = chosen.len();
                let mut foreign = false;
                let mut failed = None;
                for e in chosen {
                    let mut copy = e.clone();
                    copy.id.clear();
                    copy.date = today_iso();
                    copy.receipt = serde_json::Value::Null;
                    foreign |= !copy.currency.is_empty() && copy.currency != BASE_CURRENCY;
                    if let Err(err) = self.db.save_expense(copy) {
                        failed = Some(err.to_string());
                    }
                }
                self.selected_ids.clear();
                match failed {
                    Some(err) => self.reload(format!("No se pudo repetir: {err}"), Tone::Danger, cx),
                    None => {
                        let what = if n == 1 { "Repetido con fecha de hoy".to_string() } else { format!("{n} repetidos con fecha de hoy") };
                        let tail = if foreign { ". Revisa la tasa, es la del original" } else { "" };
                        self.reload(format!("{what}{tail}"), Tone::Default, cx);
                    }
                }
            }
            "category" => {
                let first = dinero::sorted_categories(&self.snapshot.categories, false).first().map(|c| c.id.clone()).unwrap_or_default();
                let v = BTreeMap::from([("category", first), ("__n", chosen.len().to_string())]);
                self.prefill_form(ModalKind::RecatExpenses, v, window, cx);
            }
            "csv" => {
                let refs: Vec<&Expense> = chosen.iter().collect();
                let rows = dinero::expenses_csv(&refs, &self.snapshot.vendors, &self.snapshot.categories);
                let dir = schwarck_core::downloads_dir();
                let stem = format!("gastos-{}", today_iso());
                let mut path = dir.join(format!("{stem}.csv"));
                let mut n = 1;
                while path.exists() {
                    path = dir.join(format!("{stem} ({n}).csv"));
                    n += 1;
                }
                match std::fs::write(&path, csv_text(&rows)) {
                    Ok(()) => {
                        self.keep_export("export", &path, None, cx);
                        self.push_toast(format!("{} en el archivo", chosen.len()), Tone::Default, cx);
                    }
                    Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
                }
            }
            "delete" => {
                let n = chosen.len();
                self.request_delete(
                    ConfirmDelete {
                        table: "crm_expenses",
                        ids: chosen.iter().map(|e| e.id.clone()).collect(),
                        heading: if n == 1 { format!("¿Borrar «{}»?", chosen[0].title) } else { format!("¿Borrar {n} gastos?") },
                        message: "No se puede deshacer. Sus recibos se quedan guardados en Supabase.".into(),
                        close_editor: false,
                    },
                    cx,
                );
            }
            _ => {}
        }
    }

    /// «Cambiar»: la categoría elegida a todos los marcados.
    pub fn submit_recat(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let cat = v.get("category").cloned().unwrap_or_default();
        let chosen: Vec<Expense> = self.snapshot.expenses.iter().filter(|e| self.selected_ids.contains(&e.id)).cloned().collect();
        let n = chosen.len();
        for mut e in chosen {
            e.category_id = cat.clone();
            let _ = self.db.save_expense(e);
        }
        let name = self.snapshot.categories.iter().find(|c| c.id == cat).map(|c| c.name.clone()).unwrap_or_else(|| "Sin categoría".into());
        self.selected_ids.clear();
        self.close_modal(cx);
        self.reload(format!("{} a «{name}»", if n == 1 { "Cambiada".to_string() } else { format!("{n} cambiadas") }), Tone::Default, cx);
    }

    /// Elegir un proveedor del `ComboBox`: su nombre, su web y (en uno nuevo) su categoría.
    pub fn expense_vendor_picked(&mut self, vendor_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vd) = self.snapshot.vendors.iter().find(|x| x.id == vendor_id).cloned() else { return };
        self.form_set_text("vendor", &vd.name, window, cx);
        if !vd.domain.is_empty() {
            self.form_set_text("domain", &vd.domain, window, cx);
        }
        if self.editing_expense_id.is_none() && !vd.category_id.is_empty() && self.snapshot.categories.iter().any(|c| c.id == vd.category_id) {
            self.form_values.insert("category", vd.category_id.clone());
        }
        self.form_open_select = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_text_says_what_is_left_and_warns_near_the_limit() {
        let (t, tone) = budget_text(120.0, 300.0);
        assert!(t.contains("quedan"), "{t}");
        assert_eq!(tone, Tone::Success);
        assert_eq!(budget_text(250.0, 300.0).1, Tone::Warning);
        let (t, tone) = budget_text(350.0, 300.0);
        assert!(t.contains("te pasaste"), "{t}");
        assert_eq!(tone, Tone::Danger);
    }
}
