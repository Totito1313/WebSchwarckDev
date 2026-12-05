//! Vistas operativas del MVP Fase 3B:
//! Resumen, Clientes, Leads (+ conversión F1), Proyectos/Tareas (+ billWork), Horas (cronómetro) y Gastos.

use crate::SchwarckApp;
use crate::theme::{
    ACCENT, ACCENT_BG, BORDER, DANGER, DANGER_BG, DIM, ELEVATED, MUTED, SUCCESS, SUCCESS_BG,
    SURFACE, TEXT, WARNING, WARNING_BG, badge, card, kpi_card, pill_button, section_header,
    status_badge,
};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px, rgb,
};
use schwarck_core::notifications::Urgency;

pub fn render_resumen(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let snap = &app.snapshot;
    let open_tasks: Vec<_> = snap.tasks.iter().filter(|t| t.status != "done").take(6).cloned().collect();

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(section_header(
            "Resumen Operativo",
            format!(
                "SQLite WAL ({}) · {} clientes · {} proyectos · {} documentos",
                app.stats.journal_mode.to_uppercase(),
                snap.customers.len(),
                snap.projects.len(),
                snap.docs_count
            ),
            None,
        ))
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(kpi_card(
                    "Por cobrar (USD)",
                    format!("${:.2}", snap.receivable_total),
                    format!("Facturado: ${:.2} · {} vencidas", snap.invoiced_total, snap.overdue_count),
                    if snap.overdue_count > 0 { WARNING } else { SUCCESS },
                ))
                .child(kpi_card(
                    "Pipeline Leads",
                    format!("${:.2}", snap.pipeline_value),
                    format!("{} leads activos", snap.leads.iter().filter(|l| l.stage != "won" && l.stage != "lost").count()),
                    ACCENT,
                ))
                .child(kpi_card(
                    "Horas sin facturar",
                    format!("{:.1} h", snap.unbilled_hours),
                    format!("Estimado: ${:.2} listos para billWork", snap.unbilled_amount),
                    WARNING,
                ))
                .child(kpi_card(
                    "Gastos registrados",
                    format!("${:.2}", snap.total_expenses),
                    format!("{} registros en SQLite", snap.expenses.len()),
                    DANGER,
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(14.0))
                // Columna izquierda: tareas pendientes con clic directo para ciclar estado
                .child(
                    card()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(div().text_sm().text_color(rgb(TEXT)).child("Tareas pendientes (clic para avanzar estado)"))
                                .child(badge(format!("{}", open_tasks.len()), ACCENT, ACCENT_BG)),
                        )
                        .children(open_tasks.into_iter().map(|t| {
                            let tid = t.id.clone();
                            div()
                                .id(gpui::ElementId::Name(format!("home-task-{tid}").into()))
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(rgb(ELEVATED))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x233046)))
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.cycle_task(&tid, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(div().text_sm().text_color(rgb(TEXT)).child(t.title))
                                        .child(div().text_xs().text_color(rgb(DIM)).child(format!("Vence: {}", t.due_date))),
                                )
                                .child(status_badge(&t.status))
                        })),
                )
                // Columna derecha: proyectos activos
                .child(
                    card()
                        .w(px(340.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(div().text_sm().text_color(rgb(TEXT)).child("Proyectos activos"))
                        .children(snap.projects.iter().take(5).map(|p| {
                            div()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(rgb(ELEVATED))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(div().text_sm().text_color(rgb(TEXT)).child(p.name.clone()))
                                        .child(div().text_xs().text_color(rgb(MUTED)).child(format!("${:.0} · ${:.0}/h", p.budget, p.hourly_rate))),
                                )
                                .child(status_badge(&p.status))
                        })),
                ),
        )
}

pub fn render_clientes(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let customers = app.snapshot.customers.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Clientes",
            format!("{} registros activos en crm_customers (Offline-First)", customers.len()),
            Some(
                pill_button("btn-add-customer", "+ Nuevo cliente", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_customer(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .children(customers.into_iter().map(|c| {
            let cid = c.id.clone();
            let cid_st = c.id.clone();
            let cid_wa = c.id.clone();
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(c.name))
                                .child(badge(c.company, ACCENT, ACCENT_BG)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(format!("{} · {} · RIF: {}", c.email, c.phone, c.tax_id)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(badge(c.currency, SUCCESS, SUCCESS_BG))
                        .child(
                            pill_button(
                                gpui::ElementId::Name(format!("wa-cus-{cid_wa}").into()),
                                "WhatsApp USD/VES",
                                false,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.send_whatsapp_reminder(&cid_wa, cx);
                            })),
                        )
                        .child(
                            pill_button(
                                gpui::ElementId::Name(format!("pdf-cus-{cid_st}").into()),
                                "Estado PDF",
                                true,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.export_customer_statement_pdf(&cid_st, cx);
                            })),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("del-cus-{cid}").into()))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgb(DANGER_BG))
                                .text_color(rgb(DANGER))
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.delete_row("crm_customers", &cid, "Cliente archivado", cx);
                                }))
                                .child("Archivar"),
                        ),
                )
        }))
}

pub fn render_leads(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let leads = app.snapshot.leads.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Leads & Pipeline (F1)",
            format!(
                "Valor abierto: ${:.2} · Conversión a cliente en 1 clic sin salir de SQLite",
                app.snapshot.pipeline_value
            ),
            Some(
                pill_button("btn-add-lead", "+ Nuevo lead", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_lead(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .children(leads.into_iter().map(|l| {
            let lid = l.id.clone();
            let already_won = l.stage == "won";
            let mut right = div().flex().items_center().gap(px(8.0))
                .child(div().text_sm().text_color(rgb(SUCCESS)).child(format!("${:.0}", l.value)))
                .child(status_badge(&l.stage));

            if !already_won {
                right = right.child(
                    pill_button(
                        gpui::ElementId::Name(format!("conv-lead-{lid}").into()),
                        "Convertir a cliente →",
                        true,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.convert_lead(&lid, cx);
                    })),
                );
            }

            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(l.name))
                                .child(div().text_xs().text_color(rgb(MUTED)).child(l.company)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!("Fuente: {} · {}", l.source, l.notes)),
                        ),
                )
                .child(right)
        }))
}

pub fn render_proyectos(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let projects = app.snapshot.projects.clone();
    let tasks = app.snapshot.tasks.clone();
    let time_entries = app.snapshot.time_entries.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Proyectos, Tareas y billWork",
            format!("{} proyectos · {} tareas · Facturación directa de horas acumuladas", projects.len(), tasks.len()),
            Some(
                pill_button("btn-add-task", "+ Nueva tarea", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_task(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .children(projects.into_iter().map(|p| {
                    let pid = p.id.clone();
                    let unbilled_mins: u64 = time_entries
                        .iter()
                        .filter(|e| e.project_id == p.id && e.billable && e.billed_doc_id.is_none())
                        .map(|e| e.minutes)
                        .sum();
                    let mut footer = div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .mt(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(format!("Sin facturar: {:.1} h", unbilled_mins as f64 / 60.0)),
                        );
                    if unbilled_mins > 0 {
                        footer = footer.child(
                            pill_button(
                                gpui::ElementId::Name(format!("bill-{pid}").into()),
                                "Facturar horas (billWork)",
                                true,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.bill_project_hours(&pid, cx);
                            })),
                        );
                    }
                    card()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(div().text_sm().text_color(rgb(TEXT)).child(p.name))
                                .child(status_badge(&p.status)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!("Presupuesto: ${:.0} · Tarifa: ${:.0}/h", p.budget, p.hourly_rate)),
                        )
                        .child(footer)
                })),
        )
        .child(
            card()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().text_sm().text_color(rgb(TEXT)).child("Todas las tareas (clic para cambiar estado)"))
                .children(tasks.into_iter().map(|t| {
                    let tid = t.id.clone();
                    div()
                        .id(gpui::ElementId::Name(format!("prj-task-{tid}").into()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .bg(rgb(ELEVATED))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x233046)))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.cycle_task(&tid, cx);
                        }))
                        .child(div().text_sm().text_color(rgb(TEXT)).child(t.title))
                        .child(status_badge(&t.status))
                })),
        )
}

pub fn render_horas(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let entries = app.snapshot.time_entries.clone();
    let timer_running = app.timer_started_at.is_some();
    let timer_label = if let Some(started) = app.timer_started_at {
        let secs = started.elapsed().as_secs();
        format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        "00:00:00".to_string()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Control de Horas & Cronómetro",
            format!("Sin facturar: {:.1} h (${:.2})", app.snapshot.unbilled_hours, app.snapshot.unbilled_amount),
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        pill_button("btn-add-30m", "+ 30 min rápido", false).on_click(cx.listener(
                            |this, _ev, _w, cx| {
                                this.quick_add_time(30, cx);
                            },
                        )),
                    )
                    .child(
                        pill_button(
                            "btn-toggle-timer",
                            if timer_running {
                                format!("Detener y guardar ({timer_label})")
                            } else {
                                "▶ Iniciar cronómetro".to_string()
                            },
                            true,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.toggle_timer(cx);
                        })),
                    )
                    .into_any_element(),
            ),
        ))
        .children(entries.into_iter().map(|e| {
            let hrs = e.minutes as f64 / 60.0;
            let amt = hrs * e.rate;
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_sm().text_color(rgb(TEXT)).child(e.description))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!("{} · {} min · ${:.0}/h", e.date, e.minutes, e.rate)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_sm().text_color(rgb(ACCENT)).child(format!("${:.2}", amt)))
                        .child(if e.billed_doc_id.is_some() {
                            badge("FACTURADO", SUCCESS, SUCCESS_BG)
                        } else {
                            badge("PENDIENTE", WARNING, 0x33250c)
                        }),
                )
        }))
}

pub fn render_gastos(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let expenses = app.snapshot.expenses.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Gastos Operativos",
            format!("Total acumulado: ${:.2} USD ({} registros)", app.snapshot.total_expenses, expenses.len()),
            Some(
                pill_button("btn-add-expense", "+ Registrar gasto", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_expense(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .children(expenses.into_iter().map(|x| {
            let xid = x.id.clone();
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_sm().text_color(rgb(TEXT)).child(x.concept))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!("{} · {} · {}", x.date, x.category, x.vendor)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_sm().text_color(rgb(DANGER)).child(format!("-${:.2} {}", x.amount, x.currency)))
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("del-exp-{xid}").into()))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgb(SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .text_color(rgb(MUTED))
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.delete_row("crm_expenses", &xid, "Gasto eliminado", cx);
                                }))
                                .child("Borrar"),
                        ),
                )
        }))
}

pub fn render_documentos(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let docs = app.snapshot.docs.clone();
    let customers = app.snapshot.customers.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Documentos Comerciales & PDF Vectorial",
            format!(
                "{} documentos en crm_docs · Emisión PDF nativa (< 5 ms) + enlaces /documento/#token",
                docs.len()
            ),
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        pill_button("btn-new-quote", "+ Cotización", false).on_click(cx.listener(
                            |this, _ev, _w, cx| {
                                this.quick_add_doc("quote", cx);
                            },
                        )),
                    )
                    .child(
                        pill_button("btn-new-invoice", "+ Factura", true).on_click(cx.listener(
                            |this, _ev, _w, cx| {
                                this.quick_add_doc("invoice", cx);
                            },
                        )),
                    )
                    .into_any_element(),
            ),
        ))
        .children(docs.into_iter().map(|d| {
            let did = d.id.clone();
            let did_pay = d.id.clone();
            let did_share = d.id.clone();
            let totals = d.totals();
            let status = d.computed_status();
            let number = if d.number.is_empty() {
                "BORRADOR".to_string()
            } else {
                d.number.clone()
            };
            let cust_name = customers
                .iter()
                .find(|c| c.id == d.customer_id)
                .map(|c| format!("{} ({})", c.name, c.company))
                .unwrap_or_else(|| "Cliente general".to_string());

            let mut actions = div().flex().items_center().gap(px(8.0));
            if totals.due > 0.005 {
                let pay_amt = totals.due;
                actions = actions.child(
                    pill_button(
                        gpui::ElementId::Name(format!("pay-doc-{did_pay}").into()),
                        format!("Cobrar ${:.2}", pay_amt),
                        false,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.record_payment(&did_pay, pay_amt, cx);
                    })),
                );
            }
            actions = actions
                .child(
                    pill_button(
                        gpui::ElementId::Name(format!("share-doc-{did_share}").into()),
                        "Copiar enlace",
                        false,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.share_doc_link(&did_share, cx);
                    })),
                )
                .child(
                    pill_button(
                        gpui::ElementId::Name(format!("pdf-doc-{did}").into()),
                        "Exportar PDF",
                        true,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.export_and_open_pdf(&did, cx);
                    })),
                );

            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(badge(d.type_label().to_uppercase(), ACCENT, ACCENT_BG))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(number))
                                .child(status_badge(&status)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(format!("{cust_name} · Emisión: {}", d.issue_date)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!(
                                    "Total: {} {:.2}  ·  Pagado: {:.2}  ·  Saldo: {:.2}",
                                    d.currency, totals.total, totals.paid, totals.due
                                )),
                        ),
                )
                .child(actions)
        }))
}

pub fn render_marketing(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let campaigns = app.snapshot.campaigns.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Marketing & Campañas",
            format!("{} campañas registradas en crm_campaigns", campaigns.len()),
            Some(
                pill_button("btn-add-cmp", "+ Nueva campaña", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_campaign(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .children(campaigns.into_iter().map(|c| {
            let cid = c.id.clone();
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(c.name))
                                .child(status_badge(&c.status)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(format!("Canal: {} · Presupuesto: {} {:.2}", c.channel, c.currency, c.budget)),
                        ),
                )
                .child(
                    div()
                        .id(gpui::ElementId::Name(format!("del-cmp-{cid}").into()))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(rgb(SURFACE))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_color(rgb(MUTED))
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.delete_row("crm_campaigns", &cid, "Campaña archivada", cx);
                        }))
                        .child("Archivar"),
                )
        }))
}

pub fn render_paginas(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let pages = app.snapshot.pages.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Páginas & Base de Conocimiento",
            format!("{} páginas locales en crm_pages (Offline-First)", pages.len()),
            Some(
                pill_button("btn-add-page", "+ Nueva página", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_page(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        .children(pages.into_iter().map(|p| {
            let pid = p.id.clone();
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(format!("{} {}", p.icon, p.title))),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child(p.summary)),
                )
                .child(
                    div()
                        .id(gpui::ElementId::Name(format!("del-pag-{pid}").into()))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(rgb(SURFACE))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_color(rgb(MUTED))
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.delete_row("crm_pages", &pid, "Página archivada", cx);
                        }))
                        .child("Archivar"),
                )
        }))
}

pub fn render_ajustes(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Ajustes, SQLite WAL y Backups",
            "Diagnóstico local, respaldo JSON portátil y estado de sincronización con Supabase",
            None,
        ))
        .child(
            card()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().text_sm().text_color(rgb(TEXT)).child("Base de datos local"))
                .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Ruta SQLite: {}", app.db_path)))
                .child(div().text_xs().text_color(rgb(DIM)).child(format!(
                    "Modo: {} · Filas activas: {} · Cola outbox: {} · Media outbox: {}",
                    app.stats.journal_mode.to_uppercase(),
                    app.stats.crm_active_rows,
                    app.stats.pending_outbox,
                    app.stats.pending_media
                )))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .mt(px(8.0))
                        .child(
                            pill_button("btn-export-backup", "Exportar Backup JSON", true)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.export_backup_json(cx);
                                })),
                        )
                        .child(
                            pill_button("btn-open-data-dir", "Abrir carpeta de datos", false)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.open_data_dir(cx);
                                })),
                        ),
                ),
        )
}

pub fn render_bandeja(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let notifs = app.notifications.clone();
    let dnd = &app.dnd_prefs;
    let dnd_status = &app.dnd_status;

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Centro de Notificaciones & Turno (F3)",
            format!(
                "{} alertas activas · {}",
                notifs.len(),
                dnd_status.summary
            ),
            Some(
                pill_button("btn-restore-notifs", "Restaurar descartadas", false)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.restore_notifications(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        // Panel Modo Turno / No Molestar
        .child(
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().text_color(rgb(TEXT)).child("Modo «No molestar / Turno»"))
                                .child(if dnd_status.active {
                                    badge("SILENCIADO", WARNING, WARNING_BG)
                                } else {
                                    badge("ACTIVO", SUCCESS, SUCCESS_BG)
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(format!(
                                    "Horario: {}–{} · Fines de semana: {} · Urgentes: {}",
                                    dnd.start,
                                    dnd.end,
                                    if dnd.weekends { "Silencio" } else { "Normal" },
                                    if dnd.allow_urgent { "Permitidos" } else { "Silenciados" }
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            pill_button("btn-dnd-turno", "Turno 19:00–09:00", dnd.enabled)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.toggle_dnd_schedule(cx);
                                })),
                        )
                        .child(
                            pill_button("btn-dnd-pause", "Pausar 1 h", dnd_status.reason == Some("paused"))
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.pause_dnd_1h(cx);
                                })),
                        )
                        .child(
                            pill_button("btn-dnd-resume", "Reanudar", false)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.resume_dnd(cx);
                                })),
                        ),
                ),
        )
        // Alertas agrupadas por urgencia
        .children(notifs.into_iter().map(|n| {
            let nid = n.id.clone();
            let target = n.target_section.clone();
            let (fg, bg) = match n.urgency {
                Urgency::Urgent => (DANGER, DANGER_BG),
                Urgency::Today => (WARNING, WARNING_BG),
                Urgency::Recent => (ACCENT, ACCENT_BG),
            };
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(badge(n.urgency.label(), fg, bg))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(n.title)),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child(n.body)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            pill_button(
                                gpui::ElementId::Name(format!("go-notif-{nid}").into()),
                                format!("Ir a {target} →"),
                                true,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.jump_to_section(&target, cx);
                            })),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("dis-notif-{nid}").into()))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(rgb(SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .text_color(rgb(MUTED))
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.dismiss_notification(&nid, cx);
                                }))
                                .child("Descartar"),
                        ),
                )
        }))
}

pub fn render_chat(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let msgs = app.chat_messages.clone();
    let active_filter = app.chat_fts_filter.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Chat v3 — Voz, Reply, FTS5 y Mensaje → Tarea (F5)",
            format!(
                "{} mensajes indexados en SQLite FTS5 · Filtro: {}",
                msgs.len(),
                if active_filter.is_empty() {
                    "Todos"
                } else {
                    active_filter.as_str()
                }
            ),
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        pill_button("fts-all", "Todos", active_filter.is_empty()).on_click(
                            cx.listener(|this, _ev, _w, cx| {
                                this.set_chat_fts_filter("", cx);
                            }),
                        ),
                    )
                    .child(
                        pill_button("fts-bs", "FTS5: bolívares", active_filter == "bolívares")
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.set_chat_fts_filter("bolívares", cx);
                            })),
                    )
                    .child(
                        pill_button("fts-voz", "FTS5: voz", active_filter == "voz").on_click(
                            cx.listener(|this, _ev, _w, cx| {
                                this.set_chat_fts_filter("voz", cx);
                            }),
                        ),
                    )
                    .child(
                        pill_button("btn-new-msg", "+ Respuesta rápida", true).on_click(
                            cx.listener(|this, _ev, _w, cx| {
                                this.quick_send_chat(cx);
                            }),
                        ),
                    )
                    .into_any_element(),
            ),
        ))
        .children(msgs.into_iter().map(|m| {
            let mid = m.id.clone();
            let has_task = m.converted_task_id.is_some();
            let mut meta_row = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().text_sm().text_color(rgb(TEXT)).child(m.author));
            if m.reply_to_id.is_some() {
                meta_row = meta_row.child(badge("↳ REPLY", ACCENT, ACCENT_BG));
            }
            if let Some(ms) = m.duration_ms {
                let secs = ms / 1000;
                meta_row = meta_row.child(badge(
                    format!("🎙️ 0:{secs:02}"),
                    WARNING,
                    WARNING_BG,
                ));
            }
            if has_task {
                meta_row = meta_row.child(badge("TAREA CREADA", SUCCESS, SUCCESS_BG));
            }

            let right = if has_task {
                badge("Enlazado", SUCCESS, SUCCESS_BG).into_any_element()
            } else {
                pill_button(
                    gpui::ElementId::Name(format!("msg-task-{mid}").into()),
                    "Mensaje → Tarea",
                    true,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.convert_chat_to_task(&mid, cx);
                }))
                .into_any_element()
            };

            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(meta_row)
                        .child(div().text_xs().text_color(rgb(MUTED)).child(m.body)),
                )
                .child(right)
        }))
}

pub fn render_revision(app: &SchwarckApp, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let anns = app.annotations.clone();
    let open_count = anns.iter().filter(|a| !a.resolved).count();

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(section_header(
            "Revisión Visual Anotada — Markup (F7)",
            format!(
                "{} pines totales · {} abiertos · Coordenadas normalizadas (x, y) + timecode",
                anns.len(),
                open_count
            ),
            Some(
                pill_button("btn-add-pin", "+ Nuevo pin en lienzo", true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_annotation(cx);
                    }))
                    .into_any_element(),
            ),
        ))
        // Lienzo visual GPU (480 x 210 px) con pines posicionados en (x, y)
        .child(
            card()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(div().text_sm().text_color(rgb(TEXT)).child("Lienzo activo: Reel Lanzamiento — Café Ávila"))
                        .child(badge("16:9 · Asset #0", ACCENT, ACCENT_BG)),
                )
                .child(
                    div()
                        .relative()
                        .w(px(560.0))
                        .h(px(200.0))
                        .rounded(px(10.0))
                        .bg(rgb(0x0d131d))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .children(anns.iter().enumerate().map(|(i, a)| {
                            let left = (a.x as f32) * 524.0;
                            let top = (a.y as f32) * 168.0;
                            let aid = a.id.clone();
                            let pin_bg = if a.resolved { SUCCESS } else { WARNING };
                            div()
                                .id(gpui::ElementId::Name(format!("pin-{aid}").into()))
                                .absolute()
                                .left(px(left))
                                .top(px(top))
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(999.0))
                                .bg(rgb(pin_bg))
                                .text_color(rgb(0x090c10))
                                .text_xs()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.toggle_annotation(&aid, cx);
                                }))
                                .child(format!("{}", i + 1))
                        })),
                ),
        )
        // Lista de anotaciones con resolución en 1 clic
        .children(anns.into_iter().enumerate().map(|(i, a)| {
            let aid = a.id.clone();
            let tc = a
                .timecode_label()
                .map(|t| format!(" · ⏱ {t}"))
                .unwrap_or_default();
            card()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(badge(format!("#{}", i + 1), ACCENT, ACCENT_BG))
                                .child(div().text_sm().text_color(rgb(TEXT)).child(a.author))
                                .child(if a.resolved {
                                    badge("RESUELTO", SUCCESS, SUCCESS_BG)
                                } else {
                                    badge("ABIERTO", WARNING, WARNING_BG)
                                }),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child(a.note))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(format!("Pos: ({:.0}%, {:.0}%){tc}", a.x * 100.0, a.y * 100.0)),
                        ),
                )
                .child(
                    pill_button(
                        gpui::ElementId::Name(format!("res-ann-{aid}").into()),
                        if a.resolved { "Reabrir" } else { "Resolver ✓" },
                        !a.resolved,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.toggle_annotation(&aid, cx);
                    })),
                )
        }))
}
