//! Todas las pantallas de `/admin/negocio/` transcritas a Rust + GPUI sobre `schwarck-ui` (HeroUI v3).
//! Cero emojis: 100 % iconos vectoriales `@gravity-ui/icons`, switches animados 1.375:1,
//! pestañas deslizantes 120 FPS y gráficos vectoriales GPU (`Sparkline`, `ComposedChart`, `Area/Line`, `DonutChart`).

use crate::{ModalKind, SchwarckApp, Section};
use gpui::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use schwarck_core::models::DocRecord;
use schwarck_ui::{
    BtnSize, BtnVariant, ChartSeries, DonutPart, IconName, KpiSpec, Palette, SeriesKind,
    SwitchIcons, SwitchSize, TabsVariant, TimelineEvent, Tone, animate_live_dot, button,
    composed_chart, donut_chart, empty_state, hero_alert, hero_button, hero_button_icon,
    hero_timeline, icon, kanban_card, kanban_column, kpi_group_widget, page_header, person_avatar,
    progress_circle, progress_meter, sliding_tabs, soft_chip, status_chip, switch_field, tab_item,
    widget,
};
use std::collections::HashMap;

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
        .map(|(label, value)| DonutPart {
            label,
            value,
            color: None,
        })
        .collect();
    (parts, total)
}

/* ── 1. INICIO (`src/ui/negocio/screens/Inicio.jsx` + `home/widgets.jsx`) ── */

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
    let period_idx = periods
        .iter()
        .position(|(k, _)| *k == app.home_period)
        .unwrap_or(2);

    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|b| b.label.clone()).collect();
    let inc_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected).collect();
    let out_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.spent).collect();
    let net_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected - b.spent).collect();

    let collected = app.snapshot.collected_total;
    let spent = app.snapshot.total_expenses;
    let profit = collected - spent;
    let open_invoices: Vec<&DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == "invoice" && d.status != "paid" && d.status != "void")
        .collect();
    let receivable: f64 = open_invoices.iter().map(|d| doc_total_num(d).2).sum();
    let overdue_n = open_invoices.iter().filter(|d| d.status == "overdue").count();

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

    let (cat_parts, cat_total) = expense_donut_parts(app);

    let shortcuts: [(&str, IconName, ModalKind); 6] = [
        ("Nueva factura", IconName::Receipt, ModalKind::NewDoc("invoice")),
        ("Nuevo cliente", IconName::Persons, ModalKind::NewCustomer),
        ("Nuevo lead", IconName::Funnel, ModalKind::NewLead),
        ("Nueva tarea", IconName::ListCheck, ModalKind::NewTask),
        ("Nuevo gasto", IconName::Wallet, ModalKind::NewExpense),
        ("Nueva página", IconName::SquareArticle, ModalKind::NewPage),
    ];

    // Feed de actividad real en formato Timeline HeroUI Pro
    let mut events: Vec<TimelineEvent> = Vec::new();
    for d in app.snapshot.docs.iter().take(4) {
        let (tot, _, _) = doc_total_num(d);
        events.push(TimelineEvent {
            icon: IconName::Receipt,
            tone: if d.status == "paid" { Tone::Success } else { Tone::Accent },
            title: format!(
                "{} {}",
                if d.number.is_empty() { "Borrador" } else { &d.number },
                if d.doc_type == "invoice" { "Factura" } else { "Documento" }
            ),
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

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "INICIO · TABLERO SCHWARCK NEGOCIO",
            "Buenos días",
            "Lo que entró, lo que salió, lo que falta por cobrar y lo que tienes entre manos.",
            Some(period_tabs.into_any_element()),
            p,
        ))
        .child(kpi_group_widget(
            "Cifras",
            Some(format!("Tasa BCV: Bs. {:.2} / USD · SQLite WAL Offline-First", app.bcv_rate).into()),
            None,
            vec![
                KpiSpec {
                    label: "Cobrado",
                    value: format!("${collected:.2}"),
                    sub: format!("Bs. {:.0}", collected * app.bcv_rate),
                    tone: None,
                    delta: None,
                    spark: inc_series.clone(),
                    spark_color: Some(p.chart_in),
                },
                KpiSpec {
                    label: "Gastado",
                    value: format!("${spent:.2}"),
                    sub: format!("{} gastos", app.snapshot.expenses.len()),
                    tone: None,
                    delta: None,
                    spark: out_series.clone(),
                    spark_color: Some(p.chart_out),
                },
                KpiSpec {
                    label: "Beneficio",
                    value: format!("${profit:.2}"),
                    sub: "Cobrado menos gastado".into(),
                    tone: if profit < 0.0 { Some(Tone::Danger) } else { None },
                    delta: None,
                    spark: net_series.clone(),
                    spark_color: Some(if profit < 0.0 { p.danger } else { p.success }),
                },
                KpiSpec {
                    label: "Por cobrar",
                    value: format!("${receivable:.2}"),
                    sub: if overdue_n > 0 {
                        format!("{overdue_n} vencidas de {}", open_invoices.len())
                    } else {
                        format!("{} facturas abiertas", open_invoices.len())
                    },
                    tone: if overdue_n > 0 { Some(Tone::Danger) } else { Some(Tone::Accent) },
                    delta: None,
                    spark: vec![],
                    spark_color: None,
                },
            ],
            p,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().min_w(px(0.0)).child(widget(
                        "Entradas y salidas",
                        Some("Últimos 12 meses con línea de beneficio sobre el mismo eje".into()),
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
                        ),
                        composed_chart(
                            labels,
                            vec![
                                ChartSeries { name: "Entradas".into(), kind: SeriesKind::Bar, color: p.chart_in, values: inc_series },
                                ChartSeries { name: "Salidas".into(), kind: SeriesKind::Bar, color: p.chart_out, values: out_series },
                                ChartSeries { name: "Beneficio".into(), kind: SeriesKind::Area, color: p.fg, values: net_series },
                            ],
                            200.0,
                            app.home_chart_table,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(390.0)).child(widget(
                        "En qué se fue",
                        Some("Gastos por categoría (anillo vectorial)".into()),
                        Some(
                            hero_button("home-go-exp", "Gastos", BtnVariant::Ghost, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Gastos, cx)))
                                .into_any_element(),
                        ),
                        if cat_parts.is_empty() {
                            empty_state(
                                IconName::Wallet,
                                "Sin gastos",
                                "Cuando anotes gastos, aquí verás el reparto en anillo.",
                                None,
                                p,
                            )
                            .into_any_element()
                        } else {
                            donut_chart(&cat_parts, "Gastado", format!("${cat_total:.0}"), 138.0, p)
                                .into_any_element()
                        },
                        p,
                    )),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Accesos directos",
                        Some("Crear con un toque".into()),
                        None,
                        div().flex().flex_wrap().gap(px(8.0)).children(shortcuts.into_iter().enumerate().map(
                            |(i, (lbl, ico, modal))| {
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
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.fg)
                                            .child(lbl),
                                    )
                            },
                        )),
                        p,
                    )),
                )
                .child(
                    div().flex_1().child(widget(
                        "Por cobrar",
                        Some("Facturas con saldo pendiente".into()),
                        Some(
                            hero_button("home-go-cob", "Cobros", BtnVariant::Ghost, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Cobros, cx)))
                                .into_any_element(),
                        ),
                        if open_invoices.is_empty() {
                            empty_state(
                                IconName::CircleDollar,
                                "Nada por cobrar",
                                "Las facturas con saldo pendiente salen aquí.",
                                None,
                                p,
                            )
                            .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .children(open_invoices.iter().take(5).map(|d| {
                                    let (_, _, due) = doc_total_num(d);
                                    div()
                                        .px(px(10.0))
                                        .py(px(8.0))
                                        .rounded(px(14.0))
                                        .bg(p.surface_secondary)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() }))
                                                .child(div().text_xs().text_color(p.muted).child(d.issue_date.clone())),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("${due:.2}")))
                                                .child(status_chip(&d.status, p)),
                                        )
                                }))
                                .into_any_element()
                        },
                        p,
                    )),
                )
                .child(
                    div().flex_1().child(widget(
                        "Lo último que pasó",
                        Some("Actividad reciente en el estudio".into()),
                        None,
                        if events.is_empty() {
                            empty_state(
                                IconName::FileText,
                                "Todavía no hay movimiento",
                                "Cobros, facturas, gastos y clientes nuevos salen aquí.",
                                None,
                                p,
                            )
                            .into_any_element()
                        } else {
                            hero_timeline(&events, p).into_any_element()
                        },
                        p,
                    )),
                ),
        )
}

/* ── 2. VENTAS: Leads, Clientes, Propuestas/Cotizaciones/Facturas, Catálogo ── */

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
                        let lid_adv = l.id.clone();
                        let lid_conv = l.id.clone();
                        kanban_card(p)
                            .child(
                                div()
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
                                                hero_button(
                                                    ElementId::Name(format!("ld-adv-{}", l.id).into()),
                                                    "Avanzar",
                                                    BtnVariant::Tertiary,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    this.move_lead_stage(&lid_adv, next_st, cx);
                                                }))
                                            }))
                                            .child(
                                                hero_button(
                                                    ElementId::Name(format!("ld-conv-{}", l.id).into()),
                                                    "Cliente",
                                                    BtnVariant::Soft(Tone::Success),
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    this.convert_lead(&lid_conv, cx);
                                                })),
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
                let lid = l.id.clone();
                let lid_del = l.id.clone();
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
                                hero_button_icon(ElementId::Name(format!("ld-c-{}", l.id).into()), IconName::PersonPlus, "Convertir", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("ld-d-{}", l.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_leads", &lid_del, "Lead eliminado", cx))),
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
            "Prospectos, seguimiento comercial y conversión en 1 clic a cliente.",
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
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · CARTERA DE CLIENTES",
            "Clientes",
            "Directorio, estados de cuenta PDF vectoriales y recordatorios WhatsApp USD/VES.",
            Some(
                hero_button_icon("cu-new", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if let Some(sel_id) = &app.selected_customer_id
        && let Some(c) = app.snapshot.customers.iter().find(|x| &x.id == sel_id)
    {
        let cid_pdf = c.id.clone();
        let cid_wa = c.id.clone();
        let cust_docs: Vec<&DocRecord> = app.snapshot.docs.iter().filter(|d| d.customer_id == c.id).collect();
        let due_usd: f64 = cust_docs.iter().map(|d| doc_total_num(d).2).sum();
        page = page.child(widget(
            format!("Ficha · {}", c.name),
            Some(format!("{} · {} · {}", c.company, c.email, c.phone).into()),
            Some(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        hero_button_icon("cd-pdf", IconName::FileText, "Estado PDF", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_pdf, cx))),
                    )
                    .child(
                        hero_button_icon("cd-wa", IconName::PaperPlane, "WhatsApp USD/VES", BtnVariant::Soft(Tone::Success), p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                    )
                    .child(
                        hero_button("cd-close", "Cerrar", BtnVariant::Ghost, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.selected_customer_id = None;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            ),
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().child(format!("{} documentos · Saldo pendiente: ${due_usd:.2}", cust_docs.len())))
                .child(soft_chip(format!("Bs. {:.2}", due_usd * app.bcv_rate), Tone::Warning, p)),
            p,
        ));
    }

    if app.snapshot.customers.is_empty() {
        page.child(empty_state(
            IconName::Persons,
            "Sin clientes registrados",
            "Crea tu primer cliente o convierte un lead ganado para facturar.",
            Some(
                hero_button_icon("cu-emp", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            "Clientes",
            Some(format!("{} clientes activos", app.snapshot.customers.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.customers.iter().map(|c| {
                let cid_open = c.id.clone();
                let cid_pdf = c.id.clone();
                let cid_wa = c.id.clone();
                let cid_del = c.id.clone();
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
                            .child(person_avatar(&c.name, p))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(c.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", c.company, c.email))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                hero_button(ElementId::Name(format!("cu-open-{}", c.id).into()), "Ficha", BtnVariant::Tertiary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.selected_customer_id = Some(cid_open.clone());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                hero_button_icon(ElementId::Name(format!("cu-pdf-{}", c.id).into()), IconName::FileText, "PDF", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_pdf, cx))),
                            )
                            .child(
                                hero_button_icon(ElementId::Name(format!("cu-wa-{}", c.id).into()), IconName::PaperPlane, "WhatsApp", BtnVariant::Soft(Tone::Success), p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("cu-del-{}", c.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_customers", &cid_del, "Cliente eliminado", cx))),
                            ),
                    )
            })),
            p,
        ))
    }
}

pub fn render_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · CATÁLOGO DE SERVICIOS",
            "Catálogo",
            "Servicios y precios reutilizables en 1 clic dentro de propuestas, cotizaciones y facturas.",
            Some(
                hero_button_icon("srv-new", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.catalog.is_empty() {
        page = page.child(empty_state(
            IconName::Box,
            "Catálogo vacío",
            "Añade tus servicios habituales para inyectarlos al instante al emitir facturas o cotizaciones.",
            Some(
                hero_button_icon("srv-emp", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    } else {
        page = page.child(widget(
            "Servicios",
            Some(format!("{} conceptos en catálogo", app.snapshot.catalog.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(app.snapshot.catalog.iter().map(|it| {
                let id_del = it.id.clone();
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
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_catalog", &id_del, "Servicio eliminado", cx))),
                            ),
                    )
            })),
            p,
        ));
    }
    page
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
    let docs: Vec<&DocRecord> = app.snapshot.docs.iter().filter(|d| d.doc_type == doc_type).collect();
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS · DOCUMENTOS COMERCIALES",
            title,
            "Editor de líneas con inyección del catálogo, PDF vectorial instantáneo y enlace /documento/#token.",
            Some(
                hero_button_icon("doc-new", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if let Some(ed_id) = &app.editing_doc_id
        && let Some(ed) = app.snapshot.docs.iter().find(|d| &d.id == ed_id)
    {
        let (tot, paid, due) = doc_total_num(ed);
        let ed_doc_id = ed.id.clone();
        page = page.child(widget(
            format!("Editor · {} ({})", if ed.number.is_empty() { "Borrador" } else { &ed.number }, title),
            Some(format!("Total ${tot:.2} · Cobrado ${paid:.2} · Saldo ${due:.2}").into()),
            Some(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        hero_button_icon("ed-add-line", IconName::Plus, "Línea manual", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::AddDocLine, w, cx))),
                    )
                    .child(
                        hero_button("ed-done", "Listo", BtnVariant::Ghost, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.editing_doc_id = None;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            ),
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(ed.items.iter().enumerate().map(|(i, ln)| {
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(12.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("{}. {}", i + 1, ln.description)))
                        .child(div().text_xs().text_color(p.muted).child(format!("{} × ${:.2} = ${:.2}", ln.qty, ln.price, ln.qty * ln.price)))
                }))
                .child(if app.snapshot.catalog.is_empty() {
                    div().text_xs().text_color(p.muted).child("Tip: añade servicios en Ventas › Catálogo para inyectarlos aquí en 1 clic.").into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .pt(px(4.0))
                        .child(div().text_xs().text_color(p.muted).child("Desde Catálogo:"))
                        .children(app.snapshot.catalog.iter().take(6).map(|cat| {
                            let d_id = ed_doc_id.clone();
                            let c_name = cat.name.clone();
                            let c_price = cat.price;
                            hero_button_icon(
                                ElementId::Name(format!("inj-{}", cat.id).into()),
                                IconName::Plus,
                                format!("{} (${:.0})", cat.name, cat.price),
                                BtnVariant::Soft(Tone::Accent),
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.inject_catalog_line(&d_id, &c_name, c_price, cx);
                            }))
                        }))
                        .into_any_element()
                }),
            p,
        ));
    }

    if docs.is_empty() {
        page.child(empty_state(
            ico,
            format!("Sin {} todavía", title.to_lowercase()),
            "Crea tu primer documento comercial para editar líneas, emitir PDF vectorial o enviar enlace.",
            Some(
                hero_button_icon("doc-emp", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
    } else {
        page.child(widget(
            title,
            Some(format!("{} documentos", docs.len()).into()),
            None,
            div().flex().flex_col().gap(px(8.0)).children(docs.into_iter().map(|d| {
                let (tot, _, due) = doc_total_num(d);
                let did_ed = d.id.clone();
                let did_pdf = d.id.clone();
                let did_link = d.id.clone();
                let did_pay = d.id.clone();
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
                            .child(icon(ico, 16.0, p.accent_soft_fg))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() }))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{} · {} líneas", d.issue_date, d.items.len()))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(status_chip(&d.status, p))
                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(format!("${tot:.2}")))
                            .child(
                                hero_button_icon(ElementId::Name(format!("de-{}", d.id).into()), IconName::Pencil, "Editar", BtnVariant::Tertiary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.editing_doc_id = Some(did_ed.clone());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                hero_button_icon(ElementId::Name(format!("dp-{}", d.id).into()), IconName::FileText, "PDF", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&did_pdf, cx))),
                            )
                            .child(
                                hero_button_icon(ElementId::Name(format!("dl-{}", d.id).into()), IconName::Link, "Enlace", BtnVariant::Ghost, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.share_doc_link(&did_link, cx))),
                            )
                            .children((due > 0.01 && doc_type == "invoice").then(|| {
                                hero_button_icon(ElementId::Name(format!("dc-{}", d.id).into()), IconName::CircleDollar, "Cobrar", BtnVariant::Soft(Tone::Success), p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_pay, due, cx)))
                            })),
                    )
            })),
            p,
        ))
    }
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
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_projects", &pid_del, "Proyecto eliminado", cx))),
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
                                        hero_button(
                                            ElementId::Name(format!("tk-mv-{}", t.id).into()),
                                            if st == "done" { "Reabrir" } else { "Avanzar" },
                                            BtnVariant::Tertiary,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.move_task_status(&tid, next_st, cx);
                                        })),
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
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_tasks", &tid_del, "Tarea eliminada", cx))),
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
            empty_state(
                IconName::Clock,
                "Sin bloques registrados",
                "Inicia el cronómetro o registra +30/+60 min para imputar horas.",
                None,
                p,
            )
            .into_any_element()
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
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_pages", &id_del, "Página eliminada", cx))),
                    )
            })),
            p,
        ))
    }
}

/* ── 4. DINERO: Cobros (Area/Line + Donut Aging) y Gastos (Area/Line + Donut) ── */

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
            "Tendencia de cobros (línea/área 12m), antigüedad de cartera en anillo y pagos append-only.",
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
                        Some("Curva de área y línea mensual".into()),
                        None,
                        composed_chart(
                            labels,
                            vec![ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Area, color: p.chart_in, values: inc_series }],
                            185.0,
                            false,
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
                            empty_state(
                                IconName::ChartPie,
                                "Cartera al día",
                                "Cuando tengas facturas abiertas verás aquí el desglose por antigüedad.",
                                None,
                                p,
                            )
                            .into_any_element()
                        } else {
                            donut_chart(&aging_parts, "Por cobrar", format!("${aging_total:.0}"), 138.0, p)
                                .into_any_element()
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

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "DINERO · EGRESOS DEL ESTUDIO",
            "Gastos",
            "Tendencia mensual de gastos en curva de área/línea y reparto circular por categoría.",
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
                        Some("Curva mensual en naranja daltonismo-safe".into()),
                        None,
                        composed_chart(
                            labels,
                            vec![ChartSeries { name: "Gastado".into(), kind: SeriesKind::Area, color: p.chart_out, values: out_series }],
                            185.0,
                            false,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(390.0)).child(widget(
                        "Gastos por categoría",
                        Some("Distribución proporcional".into()),
                        None,
                        if cat_parts.is_empty() {
                            empty_state(
                                IconName::ChartPie,
                                "Sin gastos todavía",
                                "Registra tu primer gasto para ver el gráfico circular.",
                                None,
                                p,
                            )
                            .into_any_element()
                        } else {
                            donut_chart(&cat_parts, "Gastado", format!("${cat_total:.0}"), 138.0, p)
                                .into_any_element()
                        },
                        p,
                    )),
                ),
        )
        .child(if app.snapshot.expenses.is_empty() {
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
            widget(
                "Libro de gastos",
                None,
                None,
                div().flex().flex_col().gap(px(8.0)).children(app.snapshot.expenses.iter().map(|e| {
                    let eid = e.id.clone();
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
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(e.concept.clone()))
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · {} · {}", e.date, e.category, e.vendor))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.danger_soft_fg).child(format!("−${:.2}", e.amount)))
                                .child(
                                    hero_button(ElementId::Name(format!("ex-del-{}", e.id).into()), "Borrar", BtnVariant::DangerSoft, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_expenses", &eid, "Gasto eliminado", cx))),
                                ),
                        )
                })),
                p,
            )
            .into_any_element()
        })
}

/* ── 5. CRECER: Marketing + Portal de clientes (Chat v3 F5 | Revisión F7) ── */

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
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_campaigns", &cid, "Campaña eliminada", cx))),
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
                                    hero_button(
                                        ElementId::Name(format!("pin-t-{}", a.id).into()),
                                        if a.resolved { "Reabrir" } else { "Resolver" },
                                        if a.resolved { BtnVariant::Ghost } else { BtnVariant::Soft(Tone::Success) },
                                        p,
                                    )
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

/* ── 6. NEGOCIO: Mi negocio (incluye Catálogo UI en Configuración), Formas de cobro, Copia ── */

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
                        Some("Usada en Estados de Cuenta PDF y recordatorios WhatsApp".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .child(format!("1 USD = Bs. {:.2}", app.bcv_rate)),
                            )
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
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_paytemplates", &tid, "Forma de cobro eliminada", cx))),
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
    let ratio = if app.stats.crm_active_rows > 0 {
        1.0
    } else {
        0.05
    };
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
