//! Vistas HeroUI de Schwarck Desktop — espejo visual y operativo de `/admin/negocio/`.
//! Todas arrancan limpias (0 registros falsos) usando `Widget`, `KpiGroup`, `PageHeader` y `Empty`.

use crate::theme::{
    BtnVariant, KpiSpec, Palette, Tone, empty_state, hero_button, kpi_group_widget, page_header,
    person_avatar, soft_chip, status_chip, surface_card, widget,
};
use crate::{ModalKind, SchwarckApp, Section};
use gpui::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use schwarck_core::notifications::Urgency;

pub fn render_inicio(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let snap = &app.snapshot;
    let active_leads = snap
        .leads
        .iter()
        .filter(|l| !matches!(l.stage.as_str(), "won" | "lost"))
        .count();
    let open_tasks: Vec<_> = snap
        .tasks
        .iter()
        .filter(|t| t.status != "done")
        .take(6)
        .cloned()
        .collect();
    let att_count = app.notifications.len();

    let shortcuts: &[(&str, &str, &str, ModalKind)] = &[
        ("📄", "Nueva factura", "Ventas", ModalKind::NewDoc("invoice")),
        ("💬", "Nueva cotización", "Ventas", ModalKind::NewDoc("quote")),
        ("👤", "Nuevo cliente", "Ventas", ModalKind::NewCustomer),
        ("🎯", "Nuevo lead", "Ventas", ModalKind::NewLead),
        ("📁", "Nuevo proyecto", "Trabajo", ModalKind::NewProject),
        ("✅", "Nueva tarea", "Trabajo", ModalKind::NewTask),
        ("💸", "Nuevo gasto", "Dinero", ModalKind::NewExpense),
        ("📝", "Nueva página", "Trabajo", ModalKind::NewPage),
    ];

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(page_header(
            "INICIO · SCHWARCK NEGOCIO",
            "Resumen del estudio",
            if let Some(email) = app.session_email.as_deref() {
                format!("Sesión activa: {email} · SQLite WAL sincronizado con Supabase")
            } else {
                "Modo local listo para el 11 de diciembre · Inicia sesión arriba para sincronizar con Supabase".to_string()
            },
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button("home-btn-bcv", format!("Tasa BCV: Bs. {:.2}", app.bcv_rate), BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| {
                                this.open_modal(ModalKind::SetBcvRate, w, cx);
                            })),
                    )
                    .child(
                        hero_button("home-btn-new-doc", "+ Nueva factura", BtnVariant::Primary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| {
                                this.open_modal(ModalKind::NewDoc("invoice"), w, cx);
                            })),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        // Dos tarjetas de atención rápida estilo `Estudio.jsx`
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(14.0))
                .child(
                    surface_card(p)
                        .id("card-attention")
                        .flex_1()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.go_section(Section::Alertas, cx);
                        }))
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .w(px(42.0))
                                .h(px(42.0))
                                .rounded(px(14.0))
                                .bg(p.tone_soft_bg(if att_count > 0 { Tone::Warning } else { Tone::Success }))
                                .text_color(p.tone_fg(if att_count > 0 { Tone::Warning } else { Tone::Success }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_base()
                                .child(if att_count > 0 { "🔔" } else { "✓" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.fg)
                                        .child(if att_count > 0 {
                                            format!("{att_count} avisos pendientes")
                                        } else {
                                            "Todo al día".to_string()
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(app.dnd_status.summary.clone()),
                                ),
                        )
                        .child(soft_chip(
                            if att_count > 0 { format!("{att_count}") } else { "OK".into() },
                            if att_count > 0 { Tone::Warning } else { Tone::Success },
                            p,
                        )),
                )
                .child(
                    surface_card(p)
                        .id("card-cloud")
                        .flex_1()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            if this.session_email.is_some() {
                                this.trigger_sync(cx);
                            } else {
                                this.open_modal(ModalKind::Login, w, cx);
                            }
                        }))
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .w(px(42.0))
                                .h(px(42.0))
                                .rounded(px(14.0))
                                .bg(p.tone_soft_bg(Tone::Accent))
                                .text_color(p.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_base()
                                .child("☁"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.fg)
                                        .child(if app.session_email.is_some() {
                                            "Sincronizar con Supabase"
                                        } else {
                                            "Conectar cuenta Supabase"
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!(
                                            "SQLite WAL · {} filas locales · {} en cola",
                                            app.stats.crm_active_rows, app.stats.pending_outbox
                                        )),
                                ),
                        )
                        .child(soft_chip(
                            if app.session_email.is_some() { "Conectado" } else { "Entrar" },
                            if app.session_email.is_some() { Tone::Success } else { Tone::Accent },
                            p,
                        )),
                ),
        )
        // KpiGroup estilo HeroUI Pro
        .child(kpi_group_widget(
            "Panorama financiero y operativo",
            Some("Cifras calculadas en vivo desde SQLite WAL (paridad 0.00 con Android)".into()),
            vec![
                KpiSpec {
                    label: "Por cobrar",
                    value: format!("${:.2}", snap.receivable_total),
                    sub: format!("Facturado: ${:.2} · {} venc.", snap.invoiced_total, snap.overdue_count),
                    tone: if snap.overdue_count > 0 { Some(Tone::Danger) } else { Some(Tone::Success) },
                },
                KpiSpec {
                    label: "Pipeline abierto",
                    value: format!("${:.2}", snap.pipeline_value),
                    sub: format!("{active_leads} leads activos"),
                    tone: Some(Tone::Accent),
                },
                KpiSpec {
                    label: "Horas sin facturar",
                    value: format!("{:.1} h", snap.unbilled_hours),
                    sub: format!("${:.2} listos para billWork", snap.unbilled_amount),
                    tone: if snap.unbilled_hours > 0.0 { Some(Tone::Warning) } else { None },
                },
                KpiSpec {
                    label: "Gastos",
                    value: format!("${:.2}", snap.total_expenses),
                    sub: format!("{} registros · BCV {:.2}", snap.expenses.len(), app.bcv_rate),
                    tone: if snap.total_expenses > 0.0 { Some(Tone::Danger) } else { None },
                },
            ],
            p,
        ))
        // Accesos rápidos estilo `Crear en el portal` (`Estudio.jsx`)
        .child(widget(
            "Crear en Negocio",
            Some("Abre un formulario limpio y guarda al instante en SQLite + Supabase".into()),
            None,
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(px(10.0))
                .children(shortcuts.iter().enumerate().map(|(i, &(icon, label, zone, kind))| {
                    div()
                        .id(ElementId::Name(format!("shortcut-{i}").into()))
                        .w(px(142.0))
                        .rounded(px(18.0))
                        .bg(p.surface_secondary)
                        .p(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_tertiary))
                        .on_click(cx.listener(move |this, _ev, w, cx| {
                            this.open_modal(kind, w, cx);
                        }))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_lg().child(icon))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.fg)
                                .child(label),
                        )
                        .child(div().text_xs().text_color(p.muted).child(zone))
                })),
            p,
        ))
        // Tareas pendientes
        .child(widget(
            "Tareas pendientes",
            Some("Clic en una tarea para avanzar su estado (Por hacer → En curso → Hecha)".into()),
            Some(
                hero_button("home-add-task", "+ Nueva tarea", BtnVariant::Secondary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewTask, w, cx);
                    }))
                    .into_any_element(),
            ),
            if open_tasks.is_empty() {
                div()
                    .py(px(14.0))
                    .text_sm()
                    .text_color(p.muted)
                    .child("Sin tareas pendientes. Cuando empieces a cargar proyectos aparecerán aquí.")
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(open_tasks.into_iter().map(|t| {
                        let tid = t.id.clone();
                        div()
                            .id(ElementId::Name(format!("home-tsk-{tid}").into()))
                            .px(px(14.0))
                            .py(px(10.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_tertiary))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.cycle_task(&tid, cx);
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.title))
                                    .child(div().text_xs().text_color(p.muted).child(format!("Entrega: {}", t.due_date))),
                            )
                            .child(status_chip(&t.status, p))
                    }))
                    .into_any_element()
            },
            p,
        ))
}

pub fn render_alertas(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let notifs = app.notifications.clone();
    let dnd = &app.dnd_prefs;
    let dnd_status = &app.dnd_status;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "INICIO · CENTRO DE ALERTAS (F3)",
            "Alertas y Modo Turno",
            dnd_status.summary.clone(),
            Some(
                hero_button("btn-restore-notifs", "Restaurar descartadas", BtnVariant::Secondary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.restore_notifications(cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(widget(
            "Modo «No molestar / Turno»",
            Some(
                format!(
                    "Horario {}–{} · Fines de semana: {} · Urgentes: {}",
                    dnd.start,
                    dnd.end,
                    if dnd.weekends { "Silencio" } else { "Normal" },
                    if dnd.allow_urgent { "Permitidos" } else { "Silenciados" }
                )
                .into(),
            ),
            Some(
                soft_chip(
                    if dnd_status.active { "Silenciado" } else { "Avisos activos" },
                    if dnd_status.active { Tone::Warning } else { Tone::Success },
                    p,
                )
                .into_any_element(),
            ),
            div()
                .flex()
                .gap(px(8.0))
                .child(
                    hero_button(
                        "btn-dnd-turno",
                        if dnd.enabled { "Desactivar turno 19:00–09:00" } else { "Activar turno 19:00–09:00" },
                        if dnd.enabled { BtnVariant::Primary } else { BtnVariant::Secondary },
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.toggle_dnd_schedule(cx);
                    })),
                )
                .child(
                    hero_button("btn-dnd-pause", "Pausar 1 hora", BtnVariant::Soft(Tone::Warning), p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.pause_dnd_1h(cx);
                        })),
                )
                .child(
                    hero_button("btn-dnd-resume", "Reanudar avisos", BtnVariant::Ghost, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.resume_dnd(cx);
                        })),
                ),
            p,
        ))
        .child(if notifs.is_empty() {
            empty_state(
                "✓",
                "Sin alertas pendientes",
                "Facturas, firmas, leads y tareas están completamente al día.",
                None,
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(notifs.into_iter().map(|n| {
                    let nid = n.id.clone();
                    let target = n.target_section.clone();
                    let tone = match n.urgency {
                        Urgency::Urgent => Tone::Danger,
                        Urgency::Today => Tone::Warning,
                        Urgency::Recent => Tone::Accent,
                    };
                    surface_card(p)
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
                                        .child(soft_chip(n.urgency.label(), tone, p))
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(n.title)),
                                )
                                .child(div().text_xs().text_color(p.muted).child(n.body)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    hero_button(ElementId::Name(format!("go-{nid}").into()), format!("Ir a {target}"), BtnVariant::Secondary, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.jump_to_section(&target, cx);
                                        })),
                                )
                                .child(
                                    hero_button(ElementId::Name(format!("dis-{nid}").into()), "Descartar", BtnVariant::Ghost, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.dismiss_notification(&nid, cx);
                                        })),
                                ),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_leads(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let leads = app.snapshot.leads.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · PIPELINE (F1)",
            "Leads",
            format!("Valor abierto: ${:.2} USD · Convierte un lead ganado a cliente en 1 clic.", app.snapshot.pipeline_value),
            Some(
                hero_button("btn-new-lead", "+ Nuevo lead", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewLead, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if leads.is_empty() {
            empty_state(
                "🎯",
                "Aún no tienes leads",
                "Registra tu primer prospecto con valor estimado y fuente para hacerle seguimiento.",
                Some(
                    hero_button("empty-lead", "+ Registrar primer lead", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewLead, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(leads.into_iter().map(|l| {
                    let lid = l.id.clone();
                    let won = l.stage == "won";
                    let mut right = div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(format!("${:.2}", l.value)))
                        .child(status_chip(&l.stage, p));
                    if !won {
                        right = right.child(
                            hero_button(ElementId::Name(format!("conv-{lid}").into()), "Convertir a cliente →", BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.convert_lead(&lid, cx);
                                })),
                        );
                    }
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(person_avatar(&l.name, p))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(l.name))
                                                .child(div().text_xs().text_color(p.muted).child(l.company)),
                                        )
                                        .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", l.source, l.notes))),
                                ),
                        )
                        .child(right)
                }))
                .into_any_element()
        })
}

pub fn render_clientes(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let customers = app.snapshot.customers.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · DIRECTORIO",
            "Clientes",
            format!("{} clientes activos · Estado de Cuenta PDF y recordatorio WhatsApp USD/VES (F4).", customers.len()),
            Some(
                hero_button("btn-new-cus", "+ Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewCustomer, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if customers.is_empty() {
            empty_state(
                "👤",
                "Directorio de clientes limpio",
                "Agrega tu primer cliente para emitir facturas, proyectos y estados de cuenta PDF.",
                Some(
                    hero_button("empty-cus", "+ Nuevo cliente", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewCustomer, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(customers.into_iter().map(|c| {
                    let cid = c.id.clone();
                    let cid_st = c.id.clone();
                    let cid_wa = c.id.clone();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(person_avatar(&c.name, p))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(c.name))
                                                .child(soft_chip(c.company, Tone::Default, p)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.muted)
                                                .child(format!("{} · {} · RIF {}", c.email, c.phone, c.tax_id)),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    hero_button(ElementId::Name(format!("wa-{cid_wa}").into()), "WhatsApp USD/VES", BtnVariant::Soft(Tone::Success), p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.send_whatsapp_reminder(&cid_wa, cx);
                                        })),
                                )
                                .child(
                                    hero_button(ElementId::Name(format!("pdf-{cid_st}").into()), "Estado PDF", BtnVariant::Secondary, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.export_customer_statement_pdf(&cid_st, cx);
                                        })),
                                )
                                .child(
                                    hero_button(ElementId::Name(format!("del-c-{cid}").into()), "Archivar", BtnVariant::DangerSoft, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.delete_row("crm_customers", &cid, "Cliente archivado", cx);
                                        })),
                                ),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_documentos(
    app: &SchwarckApp,
    doc_type: &'static str,
    title: &'static str,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let docs: Vec<_> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| doc_type == "all" || d.doc_type == doc_type)
        .cloned()
        .collect();
    let customers = app.snapshot.customers.clone();
    let create_type = if doc_type == "all" { "invoice" } else { doc_type };
    let create_label = match create_type {
        "quote" => "+ Nueva cotización",
        "proposal" => "+ Nueva propuesta",
        _ => "+ Nueva factura",
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · DOCUMENTOS VECTORIALES PDF",
            title,
            format!("{} documentos · PDF nativo instantáneo (< 1 ms) y enlace público /documento/#token.", docs.len()),
            Some(
                hero_button("btn-new-doc-view", create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewDoc(create_type), w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if docs.is_empty() {
            empty_state(
                "📄",
                format!("Sin {} todavía", title.to_lowercase()),
                "Crea tu primer documento comercial para exportar el PDF vectorial o compartirlo con tu cliente.",
                Some(
                    hero_button("empty-doc", create_label, BtnVariant::Primary, p)
                        .on_click(cx.listener(move |this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewDoc(create_type), w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(docs.into_iter().map(|d| {
                    let did = d.id.clone();
                    let did_pay = d.id.clone();
                    let did_share = d.id.clone();
                    let totals = d.totals();
                    let status = d.computed_status();
                    let number = if d.number.is_empty() { "Borrador".to_string() } else { d.number.clone() };
                    let cust = customers
                        .iter()
                        .find(|c| c.id == d.customer_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Cliente general".into());

                    let mut actions = div().flex().items_center().gap(px(8.0));
                    if totals.due > 0.005 {
                        let due = totals.due;
                        actions = actions.child(
                            hero_button(ElementId::Name(format!("pay-{did_pay}").into()), format!("Cobrar ${:.2}", due), BtnVariant::Soft(Tone::Success), p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.record_payment(&did_pay, due, cx);
                                })),
                        );
                    }
                    actions = actions
                        .child(
                            hero_button(ElementId::Name(format!("shr-{did_share}").into()), "Enlace", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.share_doc_link(&did_share, cx);
                                })),
                        )
                        .child(
                            hero_button(ElementId::Name(format!("pdf-{did}").into()), "Abrir PDF", BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.export_and_open_pdf(&did, cx);
                                })),
                        );

                    surface_card(p)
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
                                        .child(soft_chip(d.type_label(), Tone::Accent, p))
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(number))
                                        .child(status_chip(&status, p)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!(
                                            "{cust} · {} · Total {} {:.2} · Saldo {:.2}",
                                            d.issue_date, d.currency, totals.total, totals.due
                                        )),
                                ),
                        )
                        .child(actions)
                }))
                .into_any_element()
        })
}

pub fn render_proyectos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let projects = app.snapshot.projects.clone();
    let entries = app.snapshot.time_entries.clone();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · PROYECTOS Y BILLWORK",
            "Proyectos",
            format!("{} proyectos activos · Factura horas acumuladas en 1 clic con billWork.", projects.len()),
            Some(
                hero_button("btn-new-prj", "+ Nuevo proyecto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewProject, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if projects.is_empty() {
            empty_state(
                "📁",
                "Sin proyectos creados",
                "Crea tu primer proyecto para organizar tareas, cronometrar horas y facturar con billWork.",
                Some(
                    hero_button("empty-prj", "+ Nuevo proyecto", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewProject, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(projects.into_iter().map(|prj| {
                    let pid = prj.id.clone();
                    let mins: u64 = entries
                        .iter()
                        .filter(|e| e.project_id == prj.id && e.billable && e.billed_doc_id.is_none())
                        .map(|e| e.minutes)
                        .sum();
                    let mut right = div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(status_chip(&prj.status, p));
                    if mins > 0 {
                        right = right.child(
                            hero_button(ElementId::Name(format!("bill-{pid}").into()), format!("Facturar {:.1} h", mins as f64 / 60.0), BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.bill_project_hours(&pid, cx);
                                })),
                        );
                    }
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(prj.name))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!("Presupuesto ${:.0} · ${:.0}/h · Entrega {}", prj.budget, prj.hourly_rate, prj.due_date)),
                                ),
                        )
                        .child(right)
                }))
                .into_any_element()
        })
}

pub fn render_tareas(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let tasks = app.snapshot.tasks.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · TABLERO",
            "Tareas",
            format!("{} tareas registradas · Haz clic en una fila para ciclar su estado.", tasks.len()),
            Some(
                hero_button("btn-new-tsk", "+ Nueva tarea", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewTask, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if tasks.is_empty() {
            empty_state(
                "✅",
                "Lista de tareas vacía",
                "Añade tu primera tarea operativa para llevar el control diario del estudio.",
                Some(
                    hero_button("empty-tsk", "+ Nueva tarea", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewTask, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(tasks.into_iter().map(|t| {
                    let tid = t.id.clone();
                    surface_card(p)
                        .id(ElementId::Name(format!("tsk-{tid}").into()))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.cycle_task(&tid, cx);
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.title))
                                .child(div().text_xs().text_color(p.muted).child(format!("Prioridad: {} · Entrega: {}", t.priority, t.due_date))),
                        )
                        .child(status_chip(&t.status, p))
                }))
                .into_any_element()
        })
}

pub fn render_horas(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let entries = app.snapshot.time_entries.clone();
    let running = app.timer_started_at.is_some();
    let clock = if let Some(st) = app.timer_started_at {
        let s = st.elapsed().as_secs();
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        "00:00:00".to_string()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · CRONÓMETRO",
            "Horas",
            format!("Sin facturar: {:.1} h (${:.2} USD).", app.snapshot.unbilled_hours, app.snapshot.unbilled_amount),
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button("btn-add-30", "+ 30 min", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.quick_add_time(30, cx);
                            })),
                    )
                    .child(
                        hero_button(
                            "btn-timer",
                            if running { format!("Detener ({clock})") } else { "▶ Iniciar cronómetro".into() },
                            BtnVariant::Primary,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.toggle_timer(cx);
                        })),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(if entries.is_empty() {
            empty_state(
                "⏱",
                "Sin horas registradas",
                "Inicia el cronómetro en vivo o registra un bloque de 30 min para acumular horas facturables.",
                None,
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(entries.into_iter().map(|e| {
                    let amt = (e.minutes as f64 / 60.0) * e.rate;
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(e.description))
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · {} min · ${:.0}/h", e.date, e.minutes, e.rate))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(format!("${:.2}", amt)))
                                .child(soft_chip(
                                    if e.billed_doc_id.is_some() { "Facturado" } else { "Pendiente" },
                                    if e.billed_doc_id.is_some() { Tone::Success } else { Tone::Warning },
                                    p,
                                )),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_gastos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let expenses = app.snapshot.expenses.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "DINERO · SALIDAS",
            "Gastos",
            format!("Total acumulado: ${:.2} USD ({} registros).", app.snapshot.total_expenses, expenses.len()),
            Some(
                hero_button("btn-new-exp", "+ Nuevo gasto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewExpense, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if expenses.is_empty() {
            empty_state(
                "💸",
                "Sin gastos registrados",
                "Lleva el control de servidores, software, proveedores y gastos operativos desde aquí.",
                Some(
                    hero_button("empty-exp", "+ Nuevo gasto", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewExpense, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(expenses.into_iter().map(|x| {
                    let xid = x.id.clone();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(x.concept))
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · {} · {}", x.date, x.category, x.vendor))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.danger).child(format!("-${:.2}", x.amount)))
                                .child(
                                    hero_button(ElementId::Name(format!("del-x-{xid}").into()), "Borrar", BtnVariant::DangerSoft, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.delete_row("crm_expenses", &xid, "Gasto eliminado", cx);
                                        })),
                                ),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_marketing(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let campaigns = app.snapshot.campaigns.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "CRECER · CAMPAÑAS",
            "Marketing",
            format!("{} campañas registradas en SQLite WAL.", campaigns.len()),
            Some(
                hero_button("btn-new-cmp", "+ Nueva campaña", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewCampaign, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if campaigns.is_empty() {
            empty_state(
                "📣",
                "Sin campañas de marketing",
                "Planifica lanzamientos, pauta digital y contenido conectado a tus leads.",
                Some(
                    hero_button("empty-cmp", "+ Nueva campaña", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewCampaign, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(campaigns.into_iter().map(|c| {
                    let cid = c.id.clone();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(c.name))
                                        .child(status_chip(&c.status, p)),
                                )
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · Presupuesto ${:.2}", c.channel, c.budget))),
                        )
                        .child(
                            hero_button(ElementId::Name(format!("del-cmp-{cid}").into()), "Archivar", BtnVariant::DangerSoft, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.delete_row("crm_campaigns", &cid, "Campaña archivada", cx);
                                })),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_paginas(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let pages = app.snapshot.pages.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · CONOCIMIENTO",
            "Páginas",
            format!("{} notas y SOPs locales Offline-First.", pages.len()),
            Some(
                hero_button("btn-new-pag", "+ Nueva página", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewPage, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if pages.is_empty() {
            empty_state(
                "📝",
                "Sin páginas ni SOPs",
                "Documenta procesos, briefings y plantillas internas del estudio.",
                Some(
                    hero_button("empty-pag", "+ Nueva página", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewPage, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(pages.into_iter().map(|pg| {
                    let pid = pg.id.clone();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("{} {}", pg.icon, pg.title)))
                                .child(div().text_xs().text_color(p.muted).child(pg.summary)),
                        )
                        .child(
                            hero_button(ElementId::Name(format!("del-pg-{pid}").into()), "Archivar", BtnVariant::DangerSoft, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.delete_row("crm_pages", &pid, "Página archivada", cx);
                                })),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_chat(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let msgs = app.chat_messages.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "CRECER · CHAT V3 (F5)",
            "Chat y Mensajes FTS5",
            format!("{} mensajes indexados · Convierte cualquier mensaje en tarea con 1 clic.", msgs.len()),
            Some(
                hero_button("btn-new-chat", "+ Nuevo mensaje", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::NewChat, w, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if msgs.is_empty() {
            empty_state(
                "💬",
                "Bandeja de chat limpia",
                "Los mensajes con clientes se indexan automáticamente en SQLite FTS5 para buscar sin conexión.",
                Some(
                    hero_button("empty-chat", "+ Escribir nota", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| {
                            this.open_modal(ModalKind::NewChat, w, cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(msgs.into_iter().map(|m| {
                    let mid = m.id.clone();
                    let linked = m.converted_task_id.is_some();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(person_avatar(&m.author, p))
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
                                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(m.author))
                                                .child(if linked {
                                                    soft_chip("Enlazado a tarea", Tone::Success, p)
                                                } else {
                                                    soft_chip("FTS5", Tone::Default, p)
                                                }),
                                        )
                                        .child(div().text_xs().text_color(p.muted).child(m.body)),
                                ),
                        )
                        .child(if linked {
                            soft_chip("✓ Tarea creada", Tone::Success, p).into_any_element()
                        } else {
                            hero_button(ElementId::Name(format!("m2t-{mid}").into()), "Mensaje → Tarea", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.convert_chat_to_task(&mid, cx);
                                }))
                                .into_any_element()
                        })
                }))
                .into_any_element()
        })
}

pub fn render_revision(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let anns = app.annotations.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "CRECER · MARKUP VISUAL (F7)",
            "Revisión Visual",
            format!("{} pines registrados sobre piezas de imagen y video.", anns.len()),
            Some(
                hero_button("btn-add-pin", "+ Nuevo pin", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.quick_add_annotation(cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if anns.is_empty() {
            empty_state(
                "📌",
                "Sin anotaciones visuales",
                "Agrega pines con coordenadas normalizadas (x, y) y timecode sobre tus entregables.",
                Some(
                    hero_button("empty-pin", "+ Crear primer pin", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.quick_add_annotation(cx);
                        }))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            widget(
                "Lienzo y observaciones",
                Some("Haz clic en un pin para resolverlo o reabrirlo".into()),
                None,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .relative()
                            .w(px(560.0))
                            .h(px(190.0))
                            .rounded(px(16.0))
                            .bg(p.surface_secondary)
                            .border_1()
                            .border_color(p.border)
                            .children(anns.iter().enumerate().map(|(i, a)| {
                                let aid = a.id.clone();
                                let left = (a.x as f32) * 524.0;
                                let top = (a.y as f32) * 158.0;
                                div()
                                    .id(ElementId::Name(format!("pin-{aid}").into()))
                                    .absolute()
                                    .left(px(left))
                                    .top(px(top))
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded_full()
                                    .bg(if a.resolved { p.success } else { p.accent })
                                    .text_color(p.accent_fg)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.toggle_annotation(&aid, cx);
                                    }))
                                    .child(format!("{}", i + 1))
                            })),
                    )
                    .children(anns.into_iter().enumerate().map(|(i, a)| {
                        let aid = a.id.clone();
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(soft_chip(format!("#{}", i + 1), Tone::Accent, p))
                                    .child(div().text_sm().text_color(p.fg).child(a.note)),
                            )
                            .child(
                                hero_button(
                                    ElementId::Name(format!("res-{aid}").into()),
                                    if a.resolved { "Reabrir" } else { "Resolver" },
                                    BtnVariant::Secondary,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.toggle_annotation(&aid, cx);
                                })),
                            )
                    })),
                p,
            )
            .into_any_element()
        })
}

pub fn render_negocio_ajustes(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "NEGOCIO · CONFIGURACIÓN Y RESPALDO",
            "Mi negocio",
            "Cuenta Supabase, tema HeroUI, tasa BCV y respaldo local SQLite WAL.",
            None,
            p,
        ))
        .child(widget(
            "Cuenta y sincronización Supabase",
            Some("Proyecto unificado SchwarckDevWeb (zblcnysojrogwbflived)".into()),
            Some(
                soft_chip(
                    if app.session_email.is_some() { "Autenticado" } else { "Sin sesión" },
                    if app.session_email.is_some() { Tone::Success } else { Tone::Warning },
                    p,
                )
                .into_any_element(),
            ),
            div()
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
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.fg)
                                .child(app.session_email.clone().unwrap_or_else(|| "Modo local sin conectar".into())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!("SQLite: {} · {} filas · {} en outbox", app.db_path, app.stats.crm_active_rows, app.stats.pending_outbox)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            hero_button("btn-cfg-login", if app.session_email.is_some() { "Cambiar cuenta" } else { "Iniciar sesión" }, BtnVariant::Primary, p)
                                .on_click(cx.listener(|this, _ev, w, cx| {
                                    this.open_modal(ModalKind::Login, w, cx);
                                })),
                        )
                        .child(
                            hero_button("btn-cfg-bcv", format!("Tasa BCV ({:.2})", app.bcv_rate), BtnVariant::Secondary, p)
                                .on_click(cx.listener(|this, _ev, w, cx| {
                                    this.open_modal(ModalKind::SetBcvRate, w, cx);
                                })),
                        ),
                ),
            p,
        ))
        .child(widget(
            "Copia de seguridad y mantenimiento",
            Some("Exporta tu base local en JSON o limpia la base local para empezar desde cero".into()),
            None,
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    hero_button("btn-exp-json", "Exportar Backup JSON", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.export_backup_json(cx);
                        })),
                )
                .child(
                    hero_button("btn-open-folder", "Abrir carpeta de datos", BtnVariant::Secondary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.open_data_dir(cx);
                        })),
                )
                .child(
                    hero_button("btn-wipe-local", "Vaciar SQLite local", BtnVariant::DangerSoft, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.wipe_local_database(cx);
                        })),
                ),
            p,
        ))
}
