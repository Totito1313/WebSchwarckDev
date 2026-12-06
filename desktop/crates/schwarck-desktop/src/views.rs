//! Todas las pantallas de `/admin/negocio/` con paridad HeroUI v3 + Pro (Fases P1–P3):
//! - `Inicio`: tablero personalizable con 10 widgets (persistido en SQLite), modo «Personalizar»
//!   (`← / → / S-M-L-XL / Quitar / Añadir`), gráficos interactivos con globo flotante y foco de anillo.
//! - `Clientes`, `Documentos`, `Gastos`: `DataGrid` ordenable + selección múltiple con `ActionBar` flotante.
//! - `Clientes` y `Leads`: fichas en `Drawer` lateral derecho deslizante.
//! - Eliminaciones protegidas por `AlertDialog` destructivo HeroUI v3.

use crate::{ConfirmDelete, DrawerTarget, ModalKind, SchwarckApp, Section};
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, hsla, px,
};
use schwarck_core::models::{DocRecord, HomeWidgetSlot};
use schwarck_ui::{
    BtnSize, BtnVariant, ChartSeries, CheckState, DonutPart, IconName, KpiSpec, Palette,
    SeriesKind, SortDir, SwitchIcons, SwitchSize, TabsVariant, TimelineEvent, Tone,
    animate_live_dot, button, composed_chart_interactive, data_grid_row, data_grid_shell,
    donut_chart_interactive, empty_state, fold_parts, grid_col_header, hero_alert, hero_button,
    hero_button_icon, hero_checkbox, hero_timeline, icon, icon_button, kanban_card, kanban_column,
    kpi_group_widget, page_header, person_avatar, progress_circle, progress_meter, sliding_tabs,
    soft_chip, status_chip, switch_field, tab_item, toggle_button_group, toggle_group_item, widget,
};
use std::collections::HashMap;

pub struct WidgetMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub icon: IconName,
    pub sizes: &'static [&'static str],
    pub default_size: &'static str,
}

pub const HOME_WIDGETS_CATALOG: &[WidgetMeta] = &[
    WidgetMeta { id: "kpis", title: "Cifras", desc: "Cobrado, gastado, beneficio y por cobrar con sparklines.", icon: IconName::ChartColumn, sizes: &["l", "xl"], default_size: "xl" },
    WidgetMeta { id: "cashflow", title: "Entradas y salidas", desc: "Últimos 12 meses con curva de beneficio y modo tabla.", icon: IconName::ChartLine, sizes: &["m", "l", "xl"], default_size: "l" },
    WidgetMeta { id: "categories", title: "En qué se fue", desc: "Gastos del periodo por categoría en anillo interactivo.", icon: IconName::ChartPie, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "shortcuts", title: "Accesos directos", desc: "Crear factura, cliente, lead, tarea o gasto con un toque.", icon: IconName::Thunderbolt, sizes: &["s", "m", "l", "xl"], default_size: "s" },
    WidgetMeta { id: "receivable", title: "Por cobrar", desc: "Facturas abiertas con saldo pendiente y estado.", icon: IconName::CircleDollar, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "activity", title: "Lo último que pasó", desc: "Línea de tiempo con documentos y egresos recientes.", icon: IconName::LayoutHeaderCellsLarge, sizes: &["s", "m", "l"], default_size: "s" },
    WidgetMeta { id: "tasks", title: "Mis tareas", desc: "Tareas activas y próximas entregas con cambio rápido.", icon: IconName::ListCheck, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "pipeline", title: "Embudo", desc: "Leads abiertos por etapa y valor total en juego.", icon: IconName::Funnel, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "projects", title: "Proyectos en curso", desc: "Avance circular y horas facturables por proyecto.", icon: IconName::Folder, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "timer", title: "Temporizador", desc: "Reloj en vivo para arrancar o guardar bloques de trabajo.", icon: IconName::Clock, sizes: &["s", "m"], default_size: "s" },
];

fn doc_total_num(d: &DocRecord) -> (f64, f64, f64) {
    let t = d.totals();
    (t.total, t.paid, t.due)
}

fn expense_donut_parts(app: &SchwarckApp) -> (Vec<DonutPart>, f64) {
    let mut sums: HashMap<String, f64> = HashMap::new();
    let mut total = 0.0;
    for e in &app.snapshot.expenses {
        if e.amount > 0.0 {
            let key = if e.category.trim().is_empty() {
                "Sin categoría".to_string()
            } else {
                e.category.clone()
            };
            *sums.entry(key).or_insert(0.0) += e.amount;
            total += e.amount;
        }
    }
    let parts = sums
        .into_iter()
        .map(|(label, value)| DonutPart { label, value, color: None })
        .collect();
    (parts, total)
}

fn slot_units(size: &str) -> usize {
    match size {
        "s" => 4,
        "m" => 6,
        "l" => 8,
        _ => 12,
    }
}

/* ── 1. INICIO PERSONALIZABLE (`src/ui/negocio/screens/Inicio.jsx`) ──────── */

pub fn render_home(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let periods: [(&'static str, &'static str); 4] = [
        ("30d", "30 días"),
        ("month", "Este mes"),
        ("year", "Este año"),
        ("all", "Todo"),
    ];
    let period_idx = periods.iter().position(|(k, _)| *k == app.home_period).unwrap_or(2);

    let period_tabs = sliding_tabs(
        &app.tabs_reg,
        "home-period-tabs",
        period_idx,
        TabsVariant::Track,
        periods
            .iter()
            .enumerate()
            .map(|(i, &(key, lbl))| {
                tab_item(
                    ElementId::Name(format!("hp-{key}").into()),
                    None,
                    lbl,
                    i == period_idx,
                    TabsVariant::Track,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.home_period = key;
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect(),
        p,
    );

    let header_actions = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(period_tabs)
        .child(
            hero_button_icon(
                "home-edit-toggle",
                if app.home_editing { IconName::Check } else { IconName::Sliders },
                if app.home_editing { "Listo" } else { "Personalizar" },
                if app.home_editing { BtnVariant::Primary } else { BtnVariant::Secondary },
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.home_editing = !this.home_editing;
                cx.notify();
            })),
        )
        .into_any_element();

    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "INICIO · TABLERO SCHWARCK NEGOCIO",
            "Buenos días",
            "Lo que entró, lo que salió, lo que falta por cobrar y lo que tienes entre manos.",
            Some(header_actions),
            p,
        ));

    if app.home_editing {
        page = page.child(
            div()
                .w_full()
                .rounded_full()
                .bg(p.glass)
                .border_1()
                .border_color(p.border)
                .shadow(p.overlay_shadow())
                .px(px(16.0))
                .py(px(7.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon(IconName::Sliders, 14.0, p.accent_soft_fg))
                        .child(div().text_xs().text_color(p.muted).child("Reordena tus widgets, cambia su tamaño (S/M/L/XL) o añade nuevos. Se guarda en SQLite.")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            hero_button_icon("home-reset", IconName::ArrowRotateLeft, "Restablecer", BtnVariant::Ghost, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| this.reset_home_layout(cx))),
                        )
                        .child(
                            hero_button_icon("home-add-w", IconName::Plus, "Añadir widget", BtnVariant::Secondary, p)
                                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx))),
                        )
                        .child(
                            hero_button_icon("home-done-w", IconName::Check, "Listo", BtnVariant::Primary, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.home_editing = false;
                                    cx.notify();
                                })),
                        ),
                ),
        );
    }

    // Agrupar widgets en filas de 12 unidades (`S=4`, `M=6`, `L=8`, `XL=12`)
    let mut rows: Vec<Vec<(usize, &HomeWidgetSlot)>> = Vec::new();
    let mut cur_row: Vec<(usize, &HomeWidgetSlot)> = Vec::new();
    let mut used = 0usize;
    for (idx, slot) in app.home_layout.iter().enumerate() {
        let u = slot_units(&slot.size);
        if used + u > 12 && !cur_row.is_empty() {
            rows.push(cur_row);
            cur_row = Vec::new();
            used = 0;
        }
        cur_row.push((idx, slot));
        used += u;
    }
    if !cur_row.is_empty() {
        rows.push(cur_row);
    }

    for row_slots in rows {
        let mut row_el = div().w_full().flex().items_stretch().gap(px(16.0));
        for (idx, slot) in row_slots {
            let units = slot_units(&slot.size);
            let card = render_home_widget_slot(app, idx, slot, p, cx);
            let mut cell = div().min_w(px(0.0));
            cell = match units {
                4 => cell.flex_1(),
                6 => cell.flex_1(),
                8 => cell.flex_1().flex_grow(2.0),
                _ => cell.w_full(),
            };
            row_el = row_el.child(cell.child(card));
        }
        page = page.child(row_el);
    }

    if app.home_layout.is_empty() {
        page = page.child(empty_state(
            IconName::LayoutHeaderCellsLarge,
            "Tu tablero Inicio está vacío",
            "Añade widgets desde la galería para armar tu vista diaria.",
            Some(
                hero_button_icon("home-emp-add", IconName::Plus, "Añadir widget", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    page
}

fn edit_controls_for(
    app: &SchwarckApp,
    idx: usize,
    slot: &HomeWidgetSlot,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let meta = HOME_WIDGETS_CATALOG.iter().find(|m| m.id == slot.id);
    let sizes = meta.map(|m| m.sizes).unwrap_or(&["s", "m", "l", "xl"]);
    let wid = slot.id.clone();
    let wid_rm = slot.id.clone();
    let total = app.home_layout.len();

    let mut bar = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            icon_button(ElementId::Name(format!("hw-prev-{idx}").into()), IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Sm, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if idx > 0 {
                        this.move_home_widget(idx, idx - 1, cx);
                    }
                })),
        )
        .child(
            icon_button(ElementId::Name(format!("hw-next-{idx}").into()), IconName::ArrowRight, BtnVariant::Ghost, BtnSize::Sm, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if idx + 1 < total {
                        this.move_home_widget(idx, idx + 1, cx);
                    }
                })),
        );

    if sizes.len() > 1 {
        bar = bar.child(toggle_button_group(
            sizes
                .iter()
                .map(|&sz| {
                    let w_id = wid.clone();
                    let active = slot.size == sz;
                    toggle_group_item(
                        ElementId::Name(format!("hw-sz-{idx}-{sz}").into()),
                        None,
                        Some(sz.to_uppercase().into()),
                        active,
                        p,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.resize_home_widget(&w_id, sz, cx);
                    }))
                    .into_any_element()
                })
                .collect(),
            p,
        ));
    }

    bar.child(
        icon_button(ElementId::Name(format!("hw-rm-{idx}").into()), IconName::Xmark, BtnVariant::DangerSoft, BtnSize::Sm, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.remove_home_widget(&wid_rm, cx))),
    )
    .into_any_element()
}

fn render_home_widget_slot(
    app: &SchwarckApp,
    idx: usize,
    slot: &HomeWidgetSlot,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let edit_action = app
        .home_editing
        .then(|| edit_controls_for(app, idx, slot, p, cx));

    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|b| b.label.clone()).collect();
    let inc_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected).collect();
    let out_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.spent).collect();
    let net_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected - b.spent).collect();

    let open_invoices: Vec<&DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == "invoice" && d.status != "paid" && d.status != "void")
        .collect();

    match slot.id.as_str() {
        "kpis" => {
            let collected = app.snapshot.collected_total;
            let spent = app.snapshot.total_expenses;
            let profit = collected - spent;
            let receivable: f64 = open_invoices.iter().map(|d| doc_total_num(d).2).sum();
            let overdue_n = open_invoices.iter().filter(|d| d.status == "overdue").count();
            kpi_group_widget(
                "Cifras",
                Some(format!("Tasa BCV: Bs. {:.2} / USD · SQLite WAL Offline-First", app.bcv_rate).into()),
                edit_action,
                vec![
                    KpiSpec { label: "Cobrado", value: format!("${collected:.2}"), sub: format!("Bs. {:.0}", collected * app.bcv_rate), tone: None, delta: None, spark: inc_series, spark_color: Some(p.chart_in) },
                    KpiSpec { label: "Gastado", value: format!("${spent:.2}"), sub: format!("{} gastos", app.snapshot.expenses.len()), tone: None, delta: None, spark: out_series, spark_color: Some(p.chart_out) },
                    KpiSpec { label: "Beneficio", value: format!("${profit:.2}"), sub: "Cobrado menos gastado".into(), tone: if profit < 0.0 { Some(Tone::Danger) } else { None }, delta: None, spark: net_series, spark_color: Some(if profit < 0.0 { p.danger } else { p.success }) },
                    KpiSpec { label: "Por cobrar", value: format!("${receivable:.2}"), sub: if overdue_n > 0 { format!("{overdue_n} vencidas") } else { format!("{} facturas abiertas", open_invoices.len()) }, tone: if overdue_n > 0 { Some(Tone::Danger) } else { Some(Tone::Accent) }, delta: None, spark: vec![], spark_color: None },
                ],
                p,
            )
            .into_any_element()
        }
        "cashflow" => {
            let x_btns = labels
                .iter()
                .enumerate()
                .map(|(i, lbl)| {
                    let act = app.home_chart_focus == Some(i);
                    div()
                        .id(ElementId::Name(format!("hc-x-{i}").into()))
                        .flex_1()
                        .py(px(3.0))
                        .rounded(px(8.0))
                        .bg(if act { p.surface_tertiary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.home_chart_focus = if this.home_chart_focus == Some(i) { None } else { Some(i) };
                            cx.notify();
                        }))
                        .text_center()
                        .text_xs()
                        .font_weight(if act { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(if act { p.fg } else { p.muted })
                        .child(lbl.clone())
                        .into_any_element()
                })
                .collect();

            let act = edit_action.or_else(|| {
                Some(
                    hero_button(
                        "home-chart-tbl",
                        if app.home_chart_table { "Ver el gráfico" } else { "Ver como tabla" },
                        BtnVariant::Ghost,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.home_chart_table = !this.home_chart_table;
                        cx.notify();
                    }))
                    .into_any_element(),
                )
            });

            widget(
                "Entradas y salidas",
                Some("Toca un mes para ver el globo detallado".into()),
                act,
                composed_chart_interactive(
                    labels,
                    vec![
                        ChartSeries { name: "Entradas".into(), kind: SeriesKind::Bar, color: p.chart_in, values: inc_series },
                        ChartSeries { name: "Salidas".into(), kind: SeriesKind::Bar, color: p.chart_out, values: out_series },
                        ChartSeries { name: "Beneficio".into(), kind: SeriesKind::Area, color: p.fg, values: net_series },
                    ],
                    200.0,
                    app.home_chart_table,
                    app.home_chart_focus,
                    x_btns,
                    p,
                ),
                p,
            )
            .into_any_element()
        }
        "categories" => {
            let (cat_parts, cat_total) = expense_donut_parts(app);
            let folded = fold_parts(&cat_parts, 5, p);
            let legend_rows: Vec<AnyElement> = folded
                .iter()
                .enumerate()
                .map(|(i, (lbl, val, col))| {
                    let pct = if cat_total > 0.0 { (*val / cat_total * 100.0).round() as u32 } else { 0 };
                    let focused = app.home_donut_focus == Some(i);
                    div()
                        .id(ElementId::Name(format!("hd-leg-{i}").into()))
                        .px(px(6.0))
                        .py(px(4.0))
                        .rounded(px(9.0))
                        .bg(if focused { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.home_donut_focus = if this.home_donut_focus == Some(i) { None } else { Some(i) };
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                        .child(div().flex_1().text_xs().text_color(p.fg).child(lbl.clone()))
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${val:.0}")))
                        .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                        .into_any_element()
                })
                .collect();

            widget(
                "En qué se fue",
                Some("Toca una categoría para enfocar el anillo".into()),
                edit_action,
                if cat_parts.is_empty() {
                    empty_state(IconName::Wallet, "Sin gastos", "Cuando anotes gastos verás el reparto en anillo.", None, p).into_any_element()
                } else {
                    donut_chart_interactive(&cat_parts, "Gastado", format!("${cat_total:.0}"), 136.0, app.home_donut_focus, legend_rows, p).into_any_element()
                },
                p,
            )
            .into_any_element()
        }
        "shortcuts" => {
            let shortcuts: [(&str, IconName, ModalKind); 6] = [
                ("Nueva factura", IconName::Receipt, ModalKind::NewDoc("invoice")),
                ("Nuevo cliente", IconName::Persons, ModalKind::NewCustomer),
                ("Nuevo lead", IconName::Funnel, ModalKind::NewLead),
                ("Nueva tarea", IconName::ListCheck, ModalKind::NewTask),
                ("Nuevo gasto", IconName::Wallet, ModalKind::NewExpense),
                ("Nueva página", IconName::SquareArticle, ModalKind::NewPage),
            ];
            widget(
                "Accesos directos",
                Some("Crear con un toque".into()),
                edit_action,
                div().flex().flex_wrap().gap(px(8.0)).children(shortcuts.into_iter().enumerate().map(|(i, (lbl, ico, modal))| {
                    div()
                        .id(ElementId::Name(format!("sc-tile-{i}").into()))
                        .w(px(110.0))
                        .rounded(px(18.0))
                        .bg(p.surface_secondary)
                        .p(px(11.0))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .hover(move |s| s.bg(p.surface_tertiary))
                        .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(modal, w, cx)))
                        .child(
                            div()
                                .w(px(30.0))
                                .h(px(30.0))
                                .rounded(px(10.0))
                                .bg(p.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(ico, 15.0, p.accent_fg)),
                        )
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(lbl))
                })),
                p,
            )
            .into_any_element()
        }
        "receivable" => widget(
            "Por cobrar",
            Some("Facturas con saldo pendiente".into()),
            edit_action,
            if open_invoices.is_empty() {
                empty_state(IconName::CircleDollar, "Nada por cobrar", "Las facturas abiertas salen aquí.", None, p).into_any_element()
            } else {
                div().flex().flex_col().gap(px(6.0)).children(open_invoices.iter().take(5).map(|d| {
                    let (_, _, due) = doc_total_num(d);
                    let did = d.id.clone();
                    div()
                        .id(ElementId::Name(format!("hr-op-{}", d.id).into()))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_tertiary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.open_doc_editor(&did, cx);
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("${due:.2}")))
                                .child(status_chip(&d.status, p)),
                        )
                }))
                .into_any_element()
            },
            p,
        )
        .into_any_element(),
        "tasks" => {
            let open: Vec<_> = app.snapshot.tasks.iter().filter(|t| t.status != "done").take(6).collect();
            widget(
                "Mis tareas",
                Some("En curso y pendientes".into()),
                edit_action,
                if open.is_empty() {
                    empty_state(IconName::ListCheck, "Nada urgente", "Tus tareas activas salen aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(6.0)).children(open.into_iter().map(|t| {
                        let tid = t.id.clone();
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(t.title.clone()))
                            .child(
                                hero_button(ElementId::Name(format!("ht-done-{}", t.id).into()), "Hecha", BtnVariant::Soft(Tone::Success), p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.move_task_status(&tid, "done", cx))),
                            )
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }
        "pipeline" => {
            let open_leads: Vec<_> = app.snapshot.leads.iter().filter(|l| l.stage != "won" && l.stage != "lost").collect();
            let val: f64 = open_leads.iter().map(|l| l.value).sum();
            widget(
                "Embudo",
                Some(format!("{} abiertos · ${val:.0} en juego", open_leads.len()).into()),
                edit_action,
                if app.snapshot.leads.is_empty() {
                    empty_state(IconName::Funnel, "Sin leads", "Cuando registres leads verás su avance aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(8.0)).children(["new", "contacted", "proposal"].into_iter().map(|st| {
                        let n = open_leads.iter().filter(|l| l.stage == st).count();
                        let ratio = (n as f32) / (open_leads.len().max(1) as f32);
                        progress_meter(ElementId::Name(format!("hp-st-{st}").into()), st, format!("{n}"), ratio, p.accent, p)
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }
        "projects" => widget(
            "Proyectos en curso",
            Some("Avance por tareas completadas".into()),
            edit_action,
            if app.snapshot.projects.is_empty() {
                empty_state(IconName::Folder, "Sin proyectos", "Tus proyectos activos aparecerán aquí.", None, p).into_any_element()
            } else {
                div().flex().flex_col().gap(px(8.0)).children(app.snapshot.projects.iter().take(4).map(|pr| {
                    let tot = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id).count();
                    let dn = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id && t.status == "done").count();
                    let pct = if tot > 0 { (dn as f32 / tot as f32) * 100.0 } else { 0.0 };
                    div()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(progress_circle(pct, 36.0, Tone::Accent, true, p))
                        .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).child(pr.name.clone()))
                        .child(status_chip(&pr.status, p))
                }))
                .into_any_element()
            },
            p,
        )
        .into_any_element(),
        "timer" => {
            let running = app.timer_started_at.is_some();
            widget(
                "Temporizador",
                Some(if running { "En marcha" } else { "Listo para registrar" }.into()),
                edit_action,
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_2xl().font_weight(FontWeight::EXTRA_BOLD).child(app.timer_clock_text()))
                    .child(
                        hero_button_icon(
                            "hw-tm-btn",
                            if running { IconName::Square } else { IconName::Play },
                            if running { "Parar" } else { "Empezar" },
                            if running { BtnVariant::Danger } else { BtnVariant::Primary },
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx))),
                    ),
                p,
            )
            .into_any_element()
        }
        _ => {
            let mut events: Vec<TimelineEvent> = Vec::new();
            for d in app.snapshot.docs.iter().take(4) {
                let (tot, _, _) = doc_total_num(d);
                events.push(TimelineEvent {
                    icon: IconName::Receipt,
                    tone: if d.status == "paid" { Tone::Success } else { Tone::Accent },
                    title: format!("{} {}", if d.number.is_empty() { "Borrador" } else { &d.number }, d.type_label()),
                    description: Some(format!("${tot:.2}")),
                    trailing: d.issue_date.clone(),
                });
            }
            for e in app.snapshot.expenses.iter().take(3) {
                events.push(TimelineEvent {
                    icon: IconName::Wallet,
                    tone: Tone::Warning,
                    title: e.concept.clone(),
                    description: Some(format!("${:.2} · {}", e.amount, e.category)),
                    trailing: e.date.clone(),
                });
            }
            widget(
                "Lo último que pasó",
                Some("Actividad reciente en el estudio".into()),
                edit_action,
                if events.is_empty() {
                    empty_state(IconName::FileText, "Todavía no hay movimiento", "Cobros, facturas, gastos y clientes nuevos salen aquí.", None, p).into_any_element()
                } else {
                    hero_timeline(&events, p).into_any_element()
                },
                p,
            )
            .into_any_element()
        }
    }
}

/* ── 2. VENTAS: Leads (Drawer), Clientes (DataGrid + Drawer), Documentos (DataGrid + DocEditor), Catálogo ── */

pub fn render_leads(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let view_idx = if app.leads_kanban { 0 } else { 1 };
    let view_tabs = sliding_tabs(
        &app.tabs_reg,
        "leads-view-tabs",
        view_idx,
        TabsVariant::Track,
        vec![
            tab_item("ld-tab-k", Some(IconName::LayoutHeaderCellsLarge), "Embudo", view_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_kanban = true;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("ld-tab-l", Some(IconName::Bars), "Lista", view_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_kanban = false;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let header_actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(view_tabs)
        .child(
            hero_button_icon("ld-new", IconName::Plus, "Nuevo lead", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx))),
        )
        .into_any_element();

    let body = if app.snapshot.leads.is_empty() {
        empty_state(
            IconName::Funnel,
            "Sin leads todavía",
            "Registra tus prospectos y muévelos por el embudo hasta convertirlos en clientes.",
            Some(
                hero_button_icon("ld-emp", IconName::Plus, "Nuevo lead", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx)))
                    .into_any_element(),
            ),
            p,
        )
        .into_any_element()
    } else if app.leads_kanban {
        let stages = [
            ("new", "Nuevo", Tone::Default, "contacted"),
            ("contacted", "Contactado", Tone::Warning, "proposal"),
            ("proposal", "Propuesta", Tone::Accent, "won"),
            ("won", "Ganado", Tone::Success, "won"),
        ];
        div()
            .w_full()
            .flex()
            .gap(px(12.0))
            .children(stages.into_iter().map(|(st, lbl, tone, next_st)| {
                let cards: Vec<_> = app
                    .snapshot
                    .leads
                    .iter()
                    .filter(|l| l.stage == st || (st == "new" && !["contacted", "proposal", "won"].contains(&l.stage.as_str())))
                    .map(|l| {
                        let lid_open = l.id.clone();
                        let lid_adv = l.id.clone();
                        let lid_conv = l.id.clone();
                        kanban_card(p)
                            .child(
                                div()
                                    .id(ElementId::Name(format!("ld-card-{}", l.id).into()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.open_drawer(DrawerTarget::Lead(lid_open.clone()), cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(person_avatar(&l.name, p))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(l.name.clone()))
                                            .child(div().text_xs().text_color(p.muted).child(if l.company.is_empty() { l.source.clone() } else { l.company.clone() })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(soft_chip(format!("${:.0}", l.value), Tone::Accent, p))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.0))
                                            .children((st != "won").then(|| {
                                                hero_button(ElementId::Name(format!("ld-adv-{}", l.id).into()), "Avanzar", BtnVariant::Tertiary, p)
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.move_lead_stage(&lid_adv, next_st, cx)))
                                            }))
                                            .child(
                                                hero_button(ElementId::Name(format!("ld-conv-{}", l.id).into()), "Cliente", BtnVariant::Soft(Tone::Success), p)
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid_conv, cx))),
                                            ),
                                    ),
                            )
                            .into_any_element()
                    })
                    .collect();
                kanban_column(lbl, cards.len(), tone, cards, p)
            }))
            .into_any_element()
    } else {
        widget(
            "Listado de leads",
            Some(format!("{} oportunidades registradas", app.snapshot.leads.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.leads.iter().map(|l| {
                let lid_open = l.id.clone();
                let lid_conv = l.id.clone();
                let lid_del = l.id.clone();
                let lname = l.name.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(person_avatar(&l.name, p))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(l.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", l.company, l.source))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(status_chip(&l.stage, p))
                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(format!("${:.0}", l.value)))
                            .child(
                                hero_button(ElementId::Name(format!("ld-dr-{}", l.id).into()), "Ficha", BtnVariant::Tertiary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Lead(lid_open.clone()), cx))),
                            )
                            .child(
                                hero_button_icon(ElementId::Name(format!("ld-c-{}", l.id).into()), IconName::PersonPlus, "Convertir", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid_conv, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("ld-d-{}", l.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_leads",
                                                ids: vec![lid_del.clone()],
                                                heading: format!("¿Borrar lead «{lname}»?"),
                                                message: "Se eliminará del embudo local y al sincronizar con Supabase.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })),
            p,
        )
        .into_any_element()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · EMBUDO COMERCIAL",
            "Leads",
            "Prospectos, Drawer lateral de detalle y conversión en 1 clic a cliente.",
            Some(header_actions),
            p,
        ))
        .child(body)
}

pub fn render_customers(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let mut rows_sorted = app.snapshot.customers.clone();
    let dir = app.grid_sort_dir;
    rows_sorted.sort_by(|a, b| {
        let ord = match app.grid_sort_col {
            "company" => a.company.to_lowercase().cmp(&b.company.to_lowercase()),
            "balance" => {
                let da: f64 = app.snapshot.docs.iter().filter(|d| d.customer_id == a.id).map(|d| doc_total_num(d).2).sum();
                let db_: f64 = app.snapshot.docs.iter().filter(|d| d.customer_id == b.id).map(|d| doc_total_num(d).2).sum();
                da.partial_cmp(&db_).unwrap_or(std::cmp::Ordering::Equal)
            }
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });

    let all_ids: Vec<String> = rows_sorted.iter().map(|c| c.id.clone()).collect();
    let all_sel = !all_ids.is_empty() && all_ids.iter().all(|id| app.selected_ids.contains(id));

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · CARTERA DE CLIENTES",
            "Clientes",
            "DataGrid ordenable con selección múltiple, Drawer lateral de ficha y PDF/WhatsApp USD-VES.",
            Some(
                hero_button_icon("cu-new", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if rows_sorted.is_empty() {
        return page.child(empty_state(
            IconName::Persons,
            "Sin clientes registrados",
            "Crea tu primer cliente o convierte un lead ganado para facturar.",
            Some(
                hero_button_icon("cu-emp", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    let headers = vec![
        div()
            .w(px(32.0))
            .flex()
            .justify_center()
            .child(
                hero_checkbox(
                    "cu-sel-all",
                    "",
                    None,
                    if all_sel { CheckState::Checked } else if !app.selected_ids.is_empty() { CheckState::Indeterminate } else { CheckState::Unchecked },
                    false,
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.toggle_select_all(&all_ids, cx);
                })),
            )
            .into_any_element(),
        grid_col_header("cu-s-name", "Cliente", None, false, (app.grid_sort_col == "name").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("name", cx)))
            .into_any_element(),
        grid_col_header("cu-s-comp", "Empresa", Some(180.0), false, (app.grid_sort_col == "company").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("company", cx)))
            .into_any_element(),
        grid_col_header("cu-s-bal", "Por cobrar", Some(120.0), true, (app.grid_sort_col == "balance").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("balance", cx)))
            .into_any_element(),
        div().w(px(230.0)).text_right().pr(px(8.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Acciones").into_any_element(),
    ];

    let rows = rows_sorted
        .into_iter()
        .map(|c| {
            let cid_sel = c.id.clone();
            let cid_open = c.id.clone();
            let cid_pdf = c.id.clone();
            let cid_del = c.id.clone();
            let cname = c.name.clone();
            let is_sel = app.selected_ids.contains(&c.id);
            let due_usd: f64 = app.snapshot.docs.iter().filter(|d| d.customer_id == c.id).map(|d| doc_total_num(d).2).sum();

            data_grid_row(
                ElementId::Name(format!("cu-row-{}", c.id).into()),
                is_sel,
                vec![
                    div()
                        .w(px(32.0))
                        .flex()
                        .justify_center()
                        .child(
                            hero_checkbox(ElementId::Name(format!("cu-chk-{}", c.id).into()), "", None, if is_sel { CheckState::Checked } else { CheckState::Unchecked }, false, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&cid_sel, cx))),
                        )
                        .into_any_element(),
                    div()
                        .id(ElementId::Name(format!("cu-nm-{}", c.id).into()))
                        .flex_1()
                        .min_w(px(0.0))
                        .cursor_pointer()
                        .on_click(cx.listener({
                            let cid = cid_open.clone();
                            move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Customer(cid.clone()), cx)
                        }))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(person_avatar(&c.name, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(c.name.clone()))
                                .child(div().text_xs().text_color(p.muted).child(c.email.clone())),
                        )
                        .into_any_element(),
                    div().w(px(180.0)).text_xs().text_color(p.muted).child(if c.company.is_empty() { "—".into() } else { c.company.clone() }).into_any_element(),
                    div()
                        .w(px(120.0))
                        .text_right()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if due_usd > 0.01 { p.accent_soft_fg } else { p.muted })
                        .child(format!("${due_usd:.2}"))
                        .into_any_element(),
                    div()
                        .w(px(230.0))
                        .flex()
                        .justify_end()
                        .gap(px(6.0))
                        .child(
                            hero_button(ElementId::Name(format!("cu-op-{}", c.id).into()), "Ficha", BtnVariant::Tertiary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Customer(cid_open.clone()), cx))),
                        )
                        .child(
                            hero_button_icon(ElementId::Name(format!("cu-pdf-{}", c.id).into()), IconName::FileText, "PDF", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_pdf, cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("cu-del-{}", c.id).into()), IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.request_delete(
                                        ConfirmDelete {
                                            table: "crm_customers",
                                            ids: vec![cid_del.clone()],
                                            heading: format!("¿Borrar a {cname}?"),
                                            message: "Se borrarán los datos del cliente. Los documentos ya emitidos conservan su copia.".into(),
                                            close_editor: false,
                                        },
                                        cx,
                                    );
                                })),
                        )
                        .into_any_element(),
                ],
                p,
            )
            .into_any_element()
        })
        .collect();

    page.child(data_grid_shell(
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Directorio"))
                        .child(soft_chip(format!("{} clientes", app.snapshot.customers.len()), Tone::Default, p)),
                )
                .child(div().text_xs().text_color(p.muted).child("Toca una fila para abrir el Drawer lateral o marca casillas para acciones masivas."))
                .into_any_element(),
        ),
        headers,
        rows,
        p,
    ))
}

pub fn render_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · CATÁLOGO DE SERVICIOS",
            "Catálogo",
            "Servicios y precios reutilizables en 1 clic desde el inspector del DocEditor.",
            Some(
                hero_button_icon("srv-new", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.catalog.is_empty() {
        page.child(empty_state(
            IconName::Box,
            "Catálogo vacío",
            "Añade tus servicios habituales para inyectarlos al instante al armar facturas o propuestas.",
            Some(
                hero_button_icon("srv-emp", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Servicios",
            Some(format!("{} conceptos", app.snapshot.catalog.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.catalog.iter().map(|it| {
                let id_del = it.id.clone();
                let nm = it.name.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::Box, 16.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(it.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(it.description.clone())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(format!("${:.2} {}", it.price, it.currency)))
                            .child(
                                hero_button(ElementId::Name(format!("cat-del-{}", it.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_catalog",
                                                ids: vec![id_del.clone()],
                                                heading: format!("¿Borrar «{nm}»?"),
                                                message: "Se quitará del catálogo. Los documentos anteriores no cambian.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })),
            p,
        ))
    }
}

pub fn render_documents(
    app: &SchwarckApp,
    doc_type: &'static str,
    title: &'static str,
    create_label: &'static str,
    ico: IconName,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let mut docs: Vec<DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == doc_type)
        .cloned()
        .collect();
    let dir = app.grid_sort_dir;
    docs.sort_by(|a, b| {
        let ord = match app.grid_sort_col {
            "total" => doc_total_num(a).0.partial_cmp(&doc_total_num(b).0).unwrap_or(std::cmp::Ordering::Equal),
            "status" => a.computed_status().cmp(&b.computed_status()),
            "number" => a.number.cmp(&b.number),
            _ => a.issue_date.cmp(&b.issue_date),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · DOCUMENTOS COMERCIALES",
            title,
            "DataGrid ordenable + Editor visual tipo Hoja (`DocEditor`) + PDF vectorial y enlace público.",
            Some(
                hero_button_icon("doc-new", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if docs.is_empty() {
        return page.child(empty_state(
            ico,
            format!("Sin {} todavía", title.to_lowercase()),
            "Crea tu primer documento para abrir el Editor visual tipo hoja, emitir PDF o compartir enlace.",
            Some(
                hero_button_icon("doc-emp", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    let all_ids: Vec<String> = docs.iter().map(|d| d.id.clone()).collect();
    let all_sel = !all_ids.is_empty() && all_ids.iter().all(|id| app.selected_ids.contains(id));

    let headers = vec![
        div()
            .w(px(32.0))
            .flex()
            .justify_center()
            .child(
                hero_checkbox("dc-sel-all", "", None, if all_sel { CheckState::Checked } else if !app.selected_ids.is_empty() { CheckState::Indeterminate } else { CheckState::Unchecked }, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
            )
            .into_any_element(),
        grid_col_header("dc-s-num", "Documento", None, false, (app.grid_sort_col == "number").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("number", cx)))
            .into_any_element(),
        grid_col_header("dc-s-dt", "Fecha", Some(115.0), false, (app.grid_sort_col == "date").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("date", cx)))
            .into_any_element(),
        grid_col_header("dc-s-st", "Estado", Some(120.0), false, (app.grid_sort_col == "status").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("status", cx)))
            .into_any_element(),
        grid_col_header("dc-s-tot", "Total", Some(110.0), true, (app.grid_sort_col == "total").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("total", cx)))
            .into_any_element(),
        div().w(px(270.0)).text_right().pr(px(8.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Acciones").into_any_element(),
    ];

    let rows: Vec<AnyElement> = docs
        .into_iter()
        .map(|d| {
            let (tot, _, due) = doc_total_num(&d);
            let st = d.computed_status();
            let did_sel = d.id.clone();
            let did_ed = d.id.clone();
            let did_pdf = d.id.clone();
            let did_lnk = d.id.clone();
            let did_pay = d.id.clone();
            let is_sel = app.selected_ids.contains(&d.id);
            let cust_name = app
                .snapshot
                .customers
                .iter()
                .find(|c| c.id == d.customer_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Sin cliente");

            data_grid_row(
                ElementId::Name(format!("dc-row-{}", d.id).into()),
                is_sel,
                vec![
                    div()
                        .w(px(32.0))
                        .flex()
                        .justify_center()
                        .child(
                            hero_checkbox(ElementId::Name(format!("dc-chk-{}", d.id).into()), "", None, if is_sel { CheckState::Checked } else { CheckState::Unchecked }, false, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&did_sel, cx))),
                        )
                        .into_any_element(),
                    div()
                        .id(ElementId::Name(format!("dc-open-{}", d.id).into()))
                        .flex_1()
                        .min_w(px(0.0))
                        .cursor_pointer()
                        .on_click(cx.listener({
                            let did = did_ed.clone();
                            move |this, _ev, _w, cx| this.open_doc_editor(&did, cx)
                        }))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(icon(ico, 16.0, p.accent_soft_fg))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() }))
                                .child(div().text_xs().text_color(p.muted).child(format!("{cust_name} · {} líneas", d.items.len()))),
                        )
                        .into_any_element(),
                    div().w(px(115.0)).text_xs().text_color(p.muted).child(d.issue_date.clone()).into_any_element(),
                    div().w(px(120.0)).child(status_chip(&st, p)).into_any_element(),
                    div().w(px(110.0)).text_right().text_sm().font_weight(FontWeight::BOLD).child(format!("${tot:.2}")).into_any_element(),
                    div()
                        .w(px(270.0))
                        .flex()
                        .justify_end()
                        .gap(px(5.0))
                        .child(
                            hero_button_icon(ElementId::Name(format!("de-{}", d.id).into()), IconName::Pencil, "Hoja", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc_editor(&did_ed, cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("dp-{}", d.id).into()), IconName::Printer, BtnVariant::Tertiary, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&did_pdf, cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("dl-{}", d.id).into()), IconName::Link, BtnVariant::Ghost, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.share_doc_link(&did_lnk, cx))),
                        )
                        .children((due > 0.01 && doc_type == "invoice").then(|| {
                            hero_button_icon(ElementId::Name(format!("dc-{}", d.id).into()), IconName::CircleDollar, "Cobrar", BtnVariant::Soft(Tone::Success), p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_pay, due, cx)))
                        }))
                        .into_any_element(),
                ],
                p,
            )
            .into_any_element()
        })
        .collect();

    page.child(data_grid_shell(
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(soft_chip(format!("{} documentos", rows.len()), Tone::Default, p))
                .child(div().text_xs().text_color(p.muted).child("Toca «Hoja» o cualquier documento para abrir el DocEditor visual."))
                .into_any_element(),
        ),
        headers,
        rows,
        p,
    ))
}

/* ── 3. TRABAJO: Proyectos, Tareas, Horas, Páginas ───────────────────────── */

pub fn render_projects(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "TRABAJO · PORTAFOLIO DE PROYECTOS",
            "Proyectos",
            "Avance circular por tareas, presupuesto, horas y facturación directa billWork.",
            Some(
                hero_button_icon("pr-new", IconName::Plus, "Nuevo proyecto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewProject, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.projects.is_empty() {
        page.child(empty_state(
            IconName::Folder,
            "Sin proyectos activos",
            "Crea un proyecto para agrupar tareas, registrar horas y emitir facturas con billWork.",
            Some(
                hero_button_icon("pr-emp", IconName::Plus, "Nuevo proyecto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewProject, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Proyectos",
            Some(format!("{} proyectos", app.snapshot.projects.len()).into()),
            None,
            div().flex().flex_col().gap(px(10.0)).children(app.snapshot.projects.iter().map(|pr| {
                let pr_tasks = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id).count();
                let pr_done = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id && t.status == "done").count();
                let pct = if pr_tasks > 0 { (pr_done as f32 / pr_tasks as f32) * 100.0 } else { 0.0 };
                let pid_bill = pr.id.clone();
                let pid_del = pr.id.clone();
                let pname = pr.name.clone();
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .rounded(px(18.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(progress_circle(pct, 46.0, Tone::Accent, true, p))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(pr.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{pr_done}/{pr_tasks} tareas · Presupuesto ${:.0} · ${:.0}/h", pr.budget, pr.hourly_rate))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_chip(&pr.status, p))
                            .child(
                                hero_button_icon(ElementId::Name(format!("pr-bill-{}", pr.id).into()), IconName::Receipt, "Facturar horas", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.bill_project_hours(&pid_bill, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("pr-del-{}", pr.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_projects",
                                                ids: vec![pid_del.clone()],
                                                heading: format!("¿Borrar proyecto «{pname}»?"),
                                                message: "El proyecto se eliminará del espacio local y de Supabase.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })),
            p,
        ))
    }
}

pub fn render_tasks(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let view_idx = if app.tasks_kanban { 0 } else { 1 };
    let view_tabs = sliding_tabs(
        &app.tabs_reg,
        "tasks-view-tabs",
        view_idx,
        TabsVariant::Track,
        vec![
            tab_item("tk-tab-k", Some(IconName::LayoutHeaderCellsLarge), "Tablero", view_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.tasks_kanban = true;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("tk-tab-l", Some(IconName::Bars), "Lista", view_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.tasks_kanban = false;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let header_actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(view_tabs)
        .child(
            hero_button_icon("tk-new", IconName::Plus, "Nueva tarea", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewTask, w, cx))),
        )
        .into_any_element();

    let body = if app.snapshot.tasks.is_empty() {
        empty_state(
            IconName::ListCheck,
            "Sin tareas pendientes",
            "Organiza el trabajo diario por tablero Kanban o lista.",
            Some(
                hero_button_icon("tk-emp", IconName::Plus, "Nueva tarea", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewTask, w, cx)))
                    .into_any_element(),
            ),
            p,
        )
        .into_any_element()
    } else if app.tasks_kanban {
        let cols = [
            ("todo", "Por hacer", Tone::Default, "doing"),
            ("doing", "En curso", Tone::Accent, "review"),
            ("review", "Revisión", Tone::Warning, "done"),
            ("done", "Hechas", Tone::Success, "todo"),
        ];
        div()
            .w_full()
            .flex()
            .gap(px(12.0))
            .children(cols.into_iter().map(|(st, lbl, tone, next_st)| {
                let cards: Vec<_> = app
                    .snapshot
                    .tasks
                    .iter()
                    .filter(|t| t.status == st)
                    .map(|t| {
                        let tid = t.id.clone();
                        kanban_card(p)
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(t.title.clone()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(status_chip(&t.priority, p))
                                    .child(
                                        hero_button(ElementId::Name(format!("tk-mv-{}", t.id).into()), if st == "done" { "Reabrir" } else { "Avanzar" }, BtnVariant::Tertiary, p)
                                            .on_click(cx.listener(move |this, _ev, _w, cx| this.move_task_status(&tid, next_st, cx))),
                                    ),
                            )
                            .into_any_element()
                    })
                    .collect();
                kanban_column(lbl, cards.len(), tone, cards, p)
            }))
            .into_any_element()
    } else {
        widget(
            "Tareas",
            Some(format!("{} tareas", app.snapshot.tasks.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.tasks.iter().map(|t| {
                let tid = t.id.clone();
                let tid_del = t.id.clone();
                let tname = t.title.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::ListCheck, 15.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t.title.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("Vence: {}", t.due_date))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_chip(&t.status, p))
                            .child(
                                hero_button(ElementId::Name(format!("tk-cy-{}", t.id).into()), "Cambiar estado", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.cycle_task(&tid, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("tk-dl-{}", t.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_tasks",
                                                ids: vec![tid_del.clone()],
                                                heading: format!("¿Borrar tarea «{tname}»?"),
                                                message: "Se quitará del tablero Kanban y de la lista.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })),
            p,
        )
        .into_any_element()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "TRABAJO · EJECUCIÓN DIARIA",
            "Tareas",
            "Tablero Kanban y listado de entregas con cambio de estado inmediato.",
            Some(header_actions),
            p,
        ))
        .child(body)
}

pub fn render_hours(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let running = app.timer_started_at.is_some();
    let total_min: u64 = app.snapshot.time_entries.iter().map(|t| t.minutes).sum();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "TRABAJO · CONTROL DE TIEMPO",
            "Horas",
            "Cronómetro nativo en vivo y bloques facturables listos para billWork.",
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button_icon("hr-30", IconName::Plus, "+30 min", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_time(30, cx))),
                    )
                    .child(
                        hero_button_icon("hr-60", IconName::Plus, "+60 min", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_time(60, cx))),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(widget(
            "Temporizador en vivo",
            Some(format!("Total acumulado: {:.1} h ({total_min} min)", total_min as f64 / 60.0).into()),
            None,
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(if running {
                            animate_live_dot("hr-dot", div().w(px(10.0)).h(px(10.0)).rounded_full().bg(p.success)).into_any_element()
                        } else {
                            icon(IconName::Clock, 22.0, p.muted).into_any_element()
                        })
                        .child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(if running { p.success_soft_fg } else { p.fg })
                                .child(app.timer_clock_text()),
                        ),
                )
                .child(
                    button(
                        "hr-toggle",
                        if running { "Parar y guardar" } else { "Iniciar cronómetro" },
                        if running { BtnVariant::Danger } else { BtnVariant::Primary },
                        BtnSize::Md,
                        Some(if running { IconName::Square } else { IconName::Play }),
                        None,
                        false,
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx))),
                ),
            p,
        ))
        .child(if app.snapshot.time_entries.is_empty() {
            empty_state(IconName::Clock, "Sin bloques registrados", "Inicia el cronómetro o registra +30/+60 min para imputar horas.", None, p).into_any_element()
        } else {
            widget(
                "Historial de horas",
                None,
                None,
                div().flex().flex_col().gap(px(8.0)).children(app.snapshot.time_entries.iter().map(|e| {
                    div()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("{} · {}", e.date, e.description)))
                        .child(soft_chip(format!("{} min · ${:.0}/h", e.minutes, e.rate), Tone::Accent, p))
                })),
                p,
            )
            .into_any_element()
        })
}

pub fn render_pages(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "TRABAJO · BASE DE CONOCIMIENTO",
            "Páginas",
            "Notas internas, briefs de proyectos y documentación sincronizada en SQLite.",
            Some(
                hero_button_icon("pg-new", IconName::Plus, "Nueva página", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPage, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.pages.is_empty() {
        page.child(empty_state(
            IconName::SquareArticle,
            "Sin páginas todavía",
            "Guarda briefs, acuerdos y notas del estudio vinculables con [[página]].",
            Some(
                hero_button_icon("pg-emp", IconName::Plus, "Nueva página", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPage, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Páginas",
            None,
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.pages.iter().map(|pg| {
                let id_del = pg.id.clone();
                let title = pg.title.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::SquareArticle, 16.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(pg.title.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(pg.summary.clone())),
                            ),
                    )
                    .child(
                        hero_button(ElementId::Name(format!("pg-d-{}", pg.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.request_delete(
                                    ConfirmDelete {
                                        table: "crm_pages",
                                        ids: vec![id_del.clone()],
                                        heading: format!("¿Borrar página «{title}»?"),
                                        message: "Se eliminará permanentemente de tu base de conocimiento.".into(),
                                        close_editor: false,
                                    },
                                    cx,
                                );
                            })),
                    )
            })),
            p,
        ))
    }
}

/* ── 4. DINERO: Cobros y Gastos (Gráficos interactivos + DataGrid) ───────── */

pub fn render_cobros(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|b| b.label.clone()).collect();
    let inc_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected).collect();
    let aging = &app.snapshot.aging;
    let aging_total = aging.current + aging.days_1_30 + aging.days_31_60 + aging.days_60_plus;
    let aging_parts = vec![
        DonutPart { label: "Al día".into(), value: aging.current, color: Some(p.cat[2]) },
        DonutPart { label: "1–30 días".into(), value: aging.days_1_30, color: Some(p.cat[3]) },
        DonutPart { label: "31–60 días".into(), value: aging.days_31_60, color: Some(p.cat[1]) },
        DonutPart { label: "60+ días".into(), value: aging.days_60_plus, color: Some(p.danger) },
    ];

    let x_btns = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let act = app.home_chart_focus == Some(i);
            div()
                .id(ElementId::Name(format!("cob-x-{i}").into()))
                .flex_1()
                .py(px(3.0))
                .rounded(px(8.0))
                .bg(if act { p.surface_tertiary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.home_chart_focus = if this.home_chart_focus == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
                .text_center()
                .text_xs()
                .text_color(if act { p.fg } else { p.muted })
                .child(lbl.clone())
                .into_any_element()
        })
        .collect();

    let tab_idx = if app.cobros_history { 1 } else { 0 };
    let tabs = sliding_tabs(
        &app.tabs_reg,
        "cobros-sub-tabs",
        tab_idx,
        TabsVariant::Track,
        vec![
            tab_item("cb-tab-open", Some(IconName::CircleDollar), "Por cobrar", tab_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.cobros_history = false;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("cb-tab-hist", Some(IconName::CircleCheck), "Historial", tab_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.cobros_history = true;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let invoices: Vec<&DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == "invoice")
        .filter(|d| if app.cobros_history { d.status == "paid" } else { d.status != "paid" && d.status != "void" })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "DINERO · TESORERÍA Y CARTERA",
            "Cobros",
            "Curva de cobros interactiva (12 meses), antigüedad en anillo y pagos append-only.",
            Some(tabs.into_any_element()),
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Tendencia de cobros (12 meses)",
                        Some("Toca un mes para inspeccionar el monto".into()),
                        None,
                        composed_chart_interactive(
                            labels,
                            vec![ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Area, color: p.chart_in, values: inc_series }],
                            185.0,
                            false,
                            app.home_chart_focus,
                            x_btns,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(390.0)).child(widget(
                        "Antigüedad de cartera",
                        Some("Distribución por vencimiento".into()),
                        None,
                        if aging_total <= 0.01 {
                            empty_state(IconName::ChartPie, "Cartera al día", "Cuando tengas facturas abiertas verás el anillo aquí.", None, p).into_any_element()
                        } else {
                            donut_chart_interactive(&aging_parts, "Por cobrar", format!("${aging_total:.0}"), 138.0, None, vec![], p).into_any_element()
                        },
                        p,
                    )),
                ),
        )
        .child(if invoices.is_empty() {
            empty_state(
                IconName::CircleDollar,
                if app.cobros_history { "Sin cobros registrados" } else { "Nada pendiente por cobrar" },
                "Emite facturas en Ventas › Facturas y registra abonos o cobros completos.",
                None,
                p,
            )
            .into_any_element()
        } else {
            widget(
                if app.cobros_history { "Facturas cobradas" } else { "Facturas con saldo pendiente" },
                None,
                None,
                div().flex().flex_col().gap(px(8.0)).children(invoices.into_iter().map(|d| {
                    let (tot, paid, due) = doc_total_num(d);
                    let did = d.id.clone();
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() }))
                                .child(div().text_xs().text_color(p.muted).child(format!("Total ${tot:.2} · Pagado ${paid:.2}"))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(status_chip(&d.status, p))
                                .children((due > 0.01).then(|| {
                                    hero_button_icon(ElementId::Name(format!("cb-pay-{}", d.id).into()), IconName::Check, format!("Cobrar ${due:.2}"), BtnVariant::Primary, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did, due, cx)))
                                })),
                        )
                })),
                p,
            )
            .into_any_element()
        })
}

pub fn render_gastos(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|b| b.label.clone()).collect();
    let out_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.spent).collect();
    let (cat_parts, cat_total) = expense_donut_parts(app);
    let folded = fold_parts(&cat_parts, 5, p);

    let x_btns = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let act = app.gastos_chart_focus == Some(i);
            div()
                .id(ElementId::Name(format!("gx-x-{i}").into()))
                .flex_1()
                .py(px(3.0))
                .rounded(px(8.0))
                .bg(if act { p.surface_tertiary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.gastos_chart_focus = if this.gastos_chart_focus == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
                .text_center()
                .text_xs()
                .text_color(if act { p.fg } else { p.muted })
                .child(lbl.clone())
                .into_any_element()
        })
        .collect();

    let legend_rows: Vec<AnyElement> = folded
        .iter()
        .enumerate()
        .map(|(i, (lbl, val, col))| {
            let pct = if cat_total > 0.0 { (*val / cat_total * 100.0).round() as u32 } else { 0 };
            let focused = app.gastos_donut_focus == Some(i);
            div()
                .id(ElementId::Name(format!("gd-leg-{i}").into()))
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(9.0))
                .bg(if focused { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.gastos_donut_focus = if this.gastos_donut_focus == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                .child(div().flex_1().text_xs().text_color(p.fg).child(lbl.clone()))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${val:.0}")))
                .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                .into_any_element()
        })
        .collect();

    let mut sorted = app.snapshot.expenses.clone();
    let dir = app.grid_sort_dir;
    sorted.sort_by(|a, b| {
        let ord = match app.grid_sort_col {
            "amount" => a.amount.partial_cmp(&b.amount).unwrap_or(std::cmp::Ordering::Equal),
            "category" => a.category.to_lowercase().cmp(&b.category.to_lowercase()),
            "concept" => a.concept.to_lowercase().cmp(&b.concept.to_lowercase()),
            _ => a.date.cmp(&b.date),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });

    let all_ids: Vec<String> = sorted.iter().map(|e| e.id.clone()).collect();
    let all_sel = !all_ids.is_empty() && all_ids.iter().all(|id| app.selected_ids.contains(id));

    let grid_el = if sorted.is_empty() {
        empty_state(
            IconName::Wallet,
            "Sin gastos registrados",
            "Lleva el control de suscripciones, equipos, publicidad y proveedores.",
            Some(
                hero_button_icon("ex-emp", IconName::Plus, "Nuevo gasto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewExpense, w, cx)))
                    .into_any_element(),
            ),
            p,
        )
        .into_any_element()
    } else {
        let headers = vec![
            div()
                .w(px(32.0))
                .flex()
                .justify_center()
                .child(
                    hero_checkbox("ex-sel-all", "", None, if all_sel { CheckState::Checked } else if !app.selected_ids.is_empty() { CheckState::Indeterminate } else { CheckState::Unchecked }, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
                )
                .into_any_element(),
            grid_col_header("ex-s-c", "Concepto", None, false, (app.grid_sort_col == "concept").then_some(dir), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("concept", cx)))
                .into_any_element(),
            grid_col_header("ex-s-cat", "Categoría", Some(150.0), false, (app.grid_sort_col == "category").then_some(dir), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("category", cx)))
                .into_any_element(),
            grid_col_header("ex-s-d", "Fecha", Some(110.0), false, (app.grid_sort_col == "date").then_some(dir), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("date", cx)))
                .into_any_element(),
            grid_col_header("ex-s-a", "Monto", Some(110.0), true, (app.grid_sort_col == "amount").then_some(dir), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("amount", cx)))
                .into_any_element(),
            div().w(px(44.0)).into_any_element(),
        ];

        let rows = sorted
            .into_iter()
            .map(|e| {
                let eid_sel = e.id.clone();
                let eid_del = e.id.clone();
                let cname = e.concept.clone();
                let is_sel = app.selected_ids.contains(&e.id);
                data_grid_row(
                    ElementId::Name(format!("ex-row-{}", e.id).into()),
                    is_sel,
                    vec![
                        div()
                            .w(px(32.0))
                            .flex()
                            .justify_center()
                            .child(
                                hero_checkbox(ElementId::Name(format!("ex-chk-{}", e.id).into()), "", None, if is_sel { CheckState::Checked } else { CheckState::Unchecked }, false, false, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&eid_sel, cx))),
                            )
                            .into_any_element(),
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(e.concept.clone()))
                            .child(div().text_xs().text_color(p.muted).child(e.vendor.clone()))
                            .into_any_element(),
                        div().w(px(150.0)).child(soft_chip(e.category.clone(), Tone::Default, p)).into_any_element(),
                        div().w(px(110.0)).text_xs().text_color(p.muted).child(e.date.clone()).into_any_element(),
                        div().w(px(110.0)).text_right().text_sm().font_weight(FontWeight::BOLD).text_color(p.danger_soft_fg).child(format!("−${:.2}", e.amount)).into_any_element(),
                        div()
                            .w(px(44.0))
                            .flex()
                            .justify_end()
                            .child(
                                icon_button(ElementId::Name(format!("ex-del-{}", e.id).into()), IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_expenses",
                                                ids: vec![eid_del.clone()],
                                                heading: format!("¿Borrar gasto «{cname}»?"),
                                                message: "Se descontará del total de egresos y del anillo de categorías.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            )
                            .into_any_element(),
                    ],
                    p,
                )
                .into_any_element()
            })
            .collect();

        data_grid_shell(None, headers, rows, p).into_any_element()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "DINERO · EGRESOS DEL ESTUDIO",
            "Gastos",
            "Tendencia mensual interactiva, anillo enfocable por categoría y DataGrid con ActionBar.",
            Some(
                hero_button_icon("ex-new", IconName::Plus, "Nuevo gasto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewExpense, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Tendencia de gastos (12 meses)",
                        Some("Toca un mes para ver el globo detallado".into()),
                        None,
                        composed_chart_interactive(
                            labels,
                            vec![ChartSeries { name: "Gastado".into(), kind: SeriesKind::Area, color: p.chart_out, values: out_series }],
                            185.0,
                            false,
                            app.gastos_chart_focus,
                            x_btns,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(390.0)).child(widget(
                        "Gastos por categoría",
                        Some("Toca una fila para enfocar el tramo".into()),
                        None,
                        if cat_parts.is_empty() {
                            empty_state(IconName::ChartPie, "Sin gastos todavía", "Registra tu primer gasto para ver el gráfico circular.", None, p).into_any_element()
                        } else {
                            donut_chart_interactive(&cat_parts, "Gastado", format!("${cat_total:.0}"), 138.0, app.gastos_donut_focus, legend_rows, p).into_any_element()
                        },
                        p,
                    )),
                ),
        )
        .child(grid_el)
}

/* ── 5. CRECER: Marketing + Portal de clientes ───────────────────────────── */

pub fn render_marketing(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "CRECER · CONTENIDO Y CAMPAÑAS",
            "Marketing",
            "Planificación de campañas, canales y presupuestos de crecimiento.",
            Some(
                hero_button_icon("mk-new", IconName::Plus, "Nueva campaña", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCampaign, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.campaigns.is_empty() {
        page.child(empty_state(
            IconName::Megaphone,
            "Sin campañas activas",
            "Crea tu primera campaña de contenido o pauta digital.",
            Some(
                hero_button_icon("mk-emp", IconName::Plus, "Nueva campaña", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCampaign, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Campañas",
            None,
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.campaigns.iter().map(|c| {
                let cid = c.id.clone();
                let nm = c.name.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::Megaphone, 16.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(c.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(c.channel.clone())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(status_chip(&c.status, p))
                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(format!("${:.0}", c.budget)))
                            .child(
                                hero_button(ElementId::Name(format!("mk-d-{}", c.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_campaigns",
                                                ids: vec![cid.clone()],
                                                heading: format!("¿Borrar campaña «{nm}»?"),
                                                message: "Se quitará del registro de Marketing.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })),
            p,
        ))
    }
}

pub fn render_portal(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let tab_idx = if app.portal_tab_markup { 1 } else { 0 };
    let tabs = sliding_tabs(
        &app.tabs_reg,
        "portal-inner-tabs",
        tab_idx,
        TabsVariant::Track,
        vec![
            tab_item("pt-chat", Some(IconName::Comment), "Chat v3 (F5)", tab_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.portal_tab_markup = false;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("pt-mkp", Some(IconName::Eye), "Revisión visual (F7)", tab_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.portal_tab_markup = true;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let action = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(tabs)
        .child(if app.portal_tab_markup {
            hero_button_icon("pt-add-pin", IconName::Plus, "Colocar pin", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_annotation(cx)))
        } else {
            hero_button_icon("pt-add-msg", IconName::Plus, "Nuevo mensaje", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewChat, w, cx)))
        })
        .into_any_element();

    let body = if !app.portal_tab_markup {
        if app.chat_messages.is_empty() {
            empty_state(
                IconName::Comment,
                "Sin mensajes en Chat v3",
                "Los mensajes se indexan en SQLite FTS5 y pueden convertirse en tarea con un clic.",
                Some(
                    hero_button_icon("ch-emp", IconName::Plus, "Nuevo mensaje", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewChat, w, cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            widget(
                "Hilo de clientes (FTS5)",
                Some(format!("{} mensajes indexados", app.chat_messages.len()).into()),
                None,
                div().flex().flex_col().gap(px(8.0)).children(app.chat_messages.iter().map(|m| {
                    let mid = m.id.clone();
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(person_avatar(&m.author, p))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(m.author.clone()))
                                        .child(div().text_sm().child(m.body.clone())),
                                ),
                        )
                        .child(if m.converted_task_id.is_some() {
                            soft_chip("Convertido a tarea", Tone::Success, p).into_any_element()
                        } else {
                            hero_button_icon(ElementId::Name(format!("ch-tk-{}", m.id).into()), IconName::ListCheck, "Crear tarea", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_chat_to_task(&mid, cx)))
                                .into_any_element()
                        })
                })),
                p,
            )
            .into_any_element()
        }
    } else if app.annotations.is_empty() {
        empty_state(
            IconName::Eye,
            "Sin observaciones visuales",
            "Coloca pines con coordenadas normalizadas (x, y) y marcas de tiempo sobre piezas creativas.",
            Some(
                hero_button_icon("mkp-emp", IconName::Plus, "Colocar pin", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_annotation(cx)))
                    .into_any_element(),
            ),
            p,
        )
        .into_any_element()
    } else {
        widget(
            "Lienzo de Revisión Anotada (F7)",
            Some(format!("{} pines registrados", app.annotations.len()).into()),
            None,
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div()
                        .relative()
                        .w(px(420.0))
                        .h(px(240.0))
                        .rounded(px(18.0))
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(p.border)
                        .children(app.annotations.iter().enumerate().map(|(i, a)| {
                            let aid = a.id.clone();
                            div()
                                .id(ElementId::Name(format!("pin-{}", a.id).into()))
                                .absolute()
                                .left(px((a.x as f32) * 392.0))
                                .top(px((a.y as f32) * 212.0))
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded_full()
                                .bg(if a.resolved { p.success } else { p.accent })
                                .text_color(if a.resolved { p.success_fg } else { p.accent_fg })
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_annotation(&aid, cx)))
                                .child(format!("{}", i + 1))
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(app.annotations.iter().enumerate().map(|(i, a)| {
                            let aid = a.id.clone();
                            div()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(14.0))
                                .bg(p.surface_secondary)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child(format!("#{} · {}", i + 1, a.note)))
                                .child(
                                    hero_button(ElementId::Name(format!("pin-t-{}", a.id).into()), if a.resolved { "Reabrir" } else { "Resolver" }, if a.resolved { BtnVariant::Ghost } else { BtnVariant::Soft(Tone::Success) }, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_annotation(&aid, cx))),
                                )
                        })),
                ),
            p,
        )
        .into_any_element()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "CRECER · PORTAL DE CLIENTES",
            "Portal de clientes",
            "Comunicación en tiempo real (Chat v3 FTS5) y revisión visual anotada con pines.",
            Some(action),
            p,
        ))
        .child(body)
}

/* ── 6. NEGOCIO: Mi negocio, Formas de cobro, Copia de seguridad ─────────── */

pub fn render_settings(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "NEGOCIO · CONFIGURACIÓN GENERAL",
            "Mi negocio",
            "Conexión Supabase, tasa de cambio USD/VES, Modo Turno (F3) y sistema de diseño.",
            None,
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Cuenta Supabase y Sincronización",
                        Some("Base de datos limpia en producción (zblcnysojrogwbflived)".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(hero_alert(
                                if app.session_email.is_some() { Tone::Success } else { Tone::Accent },
                                if let Some(mail) = &app.session_email {
                                    format!("Conectado como {mail}")
                                } else {
                                    "Trabajando en modo local Offline-First".into()
                                },
                                Some(format!("SQLite WAL · {} pendientes en outbox", app.stats.pending_outbox).into()),
                                None,
                                p,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        hero_button_icon(
                                            "set-login",
                                            IconName::CloudCheck,
                                            if app.session_email.is_some() { "Sincronizar ahora" } else { "Iniciar sesión Supabase" },
                                            BtnVariant::Primary,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _ev, w, cx| {
                                            if this.session_email.is_some() {
                                                this.trigger_sync(cx);
                                            } else {
                                                this.open_modal(ModalKind::Login, w, cx);
                                            }
                                        })),
                                    )
                                    .children(app.session_email.is_some().then(|| {
                                        hero_button_icon("set-out", IconName::ArrowRightFromSquare, "Cerrar sesión", BtnVariant::DangerSoft, p)
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.logout(cx)))
                                    })),
                            ),
                        p,
                    )),
                )
                .child(
                    div().w(px(370.0)).child(widget(
                        "Moneda y tasa del día",
                        Some("Usada en Estados de Cuenta PDF, DocEditor y WhatsApp".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(div().text_2xl().font_weight(FontWeight::EXTRA_BOLD).child(format!("1 USD = Bs. {:.2}", app.bcv_rate)))
                            .child(
                                hero_button_icon("set-bcv", IconName::Sliders, "Cambiar tasa BCV", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::SetBcvRate, w, cx))),
                            ),
                        p,
                    )),
                ),
        )
        .child(widget(
            "Modo Turno y No Molestar (F3)",
            Some("Interruptores HeroUI v3 con deslizamiento 120 FPS e iconos interactivos".into()),
            Some(
                hero_button_icon(
                    "dnd-1h",
                    if app.dnd_status.active { IconName::Bell } else { IconName::BellSlash },
                    if app.dnd_status.active { "Reanudar avisos" } else { "Pausar 1 hora" },
                    BtnVariant::Secondary,
                    p,
                )
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    if this.dnd_status.active {
                        this.resume_dnd(cx);
                    } else {
                        this.pause_dnd_1h(cx);
                    }
                }))
                .into_any_element(),
            ),
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    switch_field(
                        "sw-dnd-sched",
                        "Horario silencioso nocturno (19:00 – 09:00)",
                        Some("Silencia notificaciones no críticas fuera del turno laboral.".into()),
                        app.dnd_prefs.enabled,
                        SwitchSize::Md,
                        SwitchIcons::pair(IconName::BellSlash, IconName::Bell),
                        app.switch_seq,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.switch_seq += 1;
                        this.toggle_dnd_schedule(cx);
                    })),
                )
                .child(
                    switch_field(
                        "sw-dnd-wk",
                        "Silenciar fines de semana",
                        Some("Evita avisos automáticos sábados y domingos.".into()),
                        app.dnd_prefs.weekends,
                        SwitchSize::Md,
                        SwitchIcons::check_xmark(),
                        app.switch_seq,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.switch_seq += 1;
                        this.toggle_dnd_weekends(cx);
                    })),
                )
                .child(
                    switch_field(
                        "sw-dnd-urg",
                        "Dejar pasar alertas urgentes",
                        Some("Facturas vencidas y firmas de clientes siempre se muestran.".into()),
                        app.dnd_prefs.allow_urgent,
                        SwitchSize::Md,
                        SwitchIcons::check_xmark(),
                        app.switch_seq,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.switch_seq += 1;
                        this.toggle_dnd_urgent(cx);
                    })),
                ),
            p,
        ))
        .child(widget(
            "Apariencia y Sistema de Diseño (Desarrollador)",
            Some("El Catálogo de componentes vive aquí dentro de Configuración, sin ocupar pestañas de Negocio".into()),
            None,
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(14.0))
                .child(
                    switch_field(
                        "set-theme-sw",
                        "Tema Oscuro AMOLED (#000000)",
                        Some("Cambia al instante entre Claro (#f1f2f3) y Oscuro AMOLED con iconos Luna / Sol.".into()),
                        app.theme.is_dark(),
                        SwitchSize::Lg,
                        SwitchIcons::pair(IconName::Moon, IconName::Sun),
                        app.switch_seq,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.switch_seq += 1;
                        this.toggle_theme(w, cx);
                    })),
                )
                .child(
                    hero_button_icon(
                        "set-open-catalog",
                        IconName::Palette,
                        "Abrir Catálogo de componentes HeroUI",
                        BtnVariant::Secondary,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.show_ui_catalog = true;
                        cx.notify();
                    })),
                ),
            p,
        ))
}

pub fn render_pay_templates(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "NEGOCIO · MÉTODOS DE COBRO",
            "Formas de cobro",
            "Plantillas de Pago Móvil, Zelle, Binance Pay y transferencias que se muestran al cliente.",
            Some(
                hero_button_icon("pt-new", IconName::Plus, "Nueva forma de cobro", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPayTemplate, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.pay_templates.is_empty() {
        page.child(empty_state(
            IconName::CreditCard,
            "Sin formas de cobro configuradas",
            "Añade Pago Móvil, Zelle o Binance Pay para incluirlas en facturas y recordatorios.",
            Some(
                hero_button_icon("pt-emp", IconName::Plus, "Nueva forma de cobro", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPayTemplate, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Plantillas guardadas",
            None,
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.pay_templates.iter().map(|t| {
                let tid = t.id.clone();
                let nm = t.name.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon(IconName::CreditCard, 16.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!("{} ({})", t.name, t.method)))
                                    .child(div().text_xs().text_color(p.muted).child(t.details.clone())),
                            ),
                    )
                    .child(
                        hero_button(ElementId::Name(format!("pt-d-{}", t.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.request_delete(
                                    ConfirmDelete {
                                        table: "crm_paytemplates",
                                        ids: vec![tid.clone()],
                                        heading: format!("¿Borrar «{nm}»?"),
                                        message: "Se quitará de tus formas de cobro disponibles.".into(),
                                        close_editor: false,
                                    },
                                    cx,
                                );
                            })),
                    )
            })),
            p,
        ))
    }
}

pub fn render_backup(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let ratio = if app.stats.crm_active_rows > 0 { 1.0 } else { 0.05 };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "NEGOCIO · RESPALDO Y DATOS LOCALES",
            "Copia de seguridad",
            "Motor SQLite en modo WAL con exportación JSON completa en un clic.",
            Some(
                hero_button_icon("bk-exp", IconName::ArrowDownToLine, "Exportar respaldo JSON", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.export_backup(cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(widget(
            "Estado del almacén local",
            Some(app.db_path.clone().into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(progress_meter(
                    "bk-meter",
                    "Registros CRM en SQLite WAL",
                    format!("{} filas · {} outbox", app.stats.crm_active_rows, app.stats.pending_outbox),
                    ratio,
                    p.accent,
                    p,
                ))
                .child(div().text_xs().text_color(p.muted).child("Todos tus datos se guardan primero en disco y se sincronizan con Supabase al conectarte.")),
            p,
        ))
}

#[allow(dead_code)]
fn _keep_section_ref(_: Section) {}
