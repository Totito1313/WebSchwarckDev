//! Todas las pantallas de `/admin/negocio/` transcritas a Rust + GPUI usando `schwarck-ui`.
//! Incluye: Inicio (periodo + Cifras + Flujo 12m), Alertas F3 (SwitchField), Ventas (Leads Kanban/Lista,
//! Clientes con ficha detalle, Propuestas/Cotizaciones/Facturas con editor multi-ítem, Catálogo),
//! Trabajo (Proyectos con ProgressMeter, Tareas Kanban/Lista, Horas con cronómetro 1s vivo, Páginas),
//! Dinero (Cobros con ComposedChart + Aging + Tabs, Gastos con desglose), Crecer (Marketing, Chat v3, Revisión F7)
//! y Negocio (Mi negocio, Formas de cobro, Copia de seguridad).

use crate::{ModalKind, SchwarckApp, Section};
use gpui::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use schwarck_core::notifications::Urgency;
use schwarck_ui::{
    BtnSize, BtnVariant, ChartBarPoint, KpiSpec, Palette, Tone, animate_live_dot, button_group,
    composed_bar_chart, empty_state, hero_button, hero_button_ex, kanban_card, kanban_column,
    kpi_group_widget, page_header, person_avatar, progress_meter, segment_pill, segment_tray,
    soft_chip, status_chip, surface_card, switch_field, widget,
};

pub fn render_inicio(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let snap = &app.snapshot;
    let profit = snap.collected_total - snap.total_expenses;
    let open_tasks: Vec<_> = snap.tasks.iter().filter(|t| t.status != "done").take(6).cloned().collect();
    let att_count = app.notifications.len();

    let spark_in: Vec<f64> = snap.monthly_12m.iter().map(|m| m.collected).collect();
    let spark_out: Vec<f64> = snap.monthly_12m.iter().map(|m| m.spent).collect();
    let spark_net: Vec<f64> = snap.monthly_12m.iter().map(|m| (m.collected - m.spent).max(0.0)).collect();
    let chart_pts: Vec<ChartBarPoint> = snap
        .monthly_12m
        .iter()
        .map(|m| ChartBarPoint {
            label: m.label.clone(),
            primary: m.collected,
            secondary: m.spent,
        })
        .collect();

    let periods = [
        ("30d", "30 días"),
        ("month", "Este mes"),
        ("year", "Este año"),
        ("all", "Todo"),
    ];

    let shortcuts: &[(&str, &str, &str, ModalKind)] = &[
        ("📄", "Nueva factura", "Ventas", ModalKind::NewDoc("invoice")),
        ("💬", "Nueva cotización", "Ventas", ModalKind::NewDoc("quote")),
        ("👤", "Nuevo cliente", "Ventas", ModalKind::NewCustomer),
        ("🎯", "Nuevo lead", "Ventas", ModalKind::NewLead),
        ("📦", "Nuevo servicio", "Catálogo", ModalKind::NewCatalogItem),
        ("📁", "Nuevo proyecto", "Trabajo", ModalKind::NewProject),
        ("✅", "Nueva tarea", "Trabajo", ModalKind::NewTask),
        ("💸", "Nuevo gasto", "Dinero", ModalKind::NewExpense),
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
                "Base de datos limpia lista para el 11 de diciembre · Conecta tu cuenta arriba para sincronizar".into()
            },
            Some(
                segment_tray(
                    periods
                        .iter()
                        .map(|&(k, lbl)| {
                            let active = app.home_period == k;
                            segment_pill(
                                ElementId::Name(format!("per-{k}").into()),
                                lbl,
                                active,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.home_period = k;
                                cx.notify();
                            }))
                            .into_any_element()
                        })
                        .collect(),
                    p,
                )
                .into_any_element(),
            ),
            p,
        ))
        // 2 tarjetas de acción rápida (`Estudio.jsx`)
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(14.0))
                .child(
                    surface_card(p)
                        .id("home-card-att")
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
                                            "Todo revisado".into()
                                        }),
                                )
                                .child(div().text_xs().text_color(p.muted).child(app.dnd_status.summary.clone())),
                        )
                        .child(soft_chip(
                            if att_count > 0 { format!("{att_count}") } else { "Al día".into() },
                            if att_count > 0 { Tone::Warning } else { Tone::Success },
                            p,
                        )),
                )
                .child(
                    surface_card(p)
                        .id("home-card-sync")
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
                                .child(div().text_xs().text_color(p.muted).child(format!(
                                    "SQLite WAL · {} filas · {} en cola · BCV Bs. {:.2}",
                                    app.stats.crm_active_rows, app.stats.pending_outbox, app.bcv_rate
                                ))),
                        )
                        .child(soft_chip(
                            if app.session_email.is_some() { "Conectado" } else { "Entrar" },
                            if app.session_email.is_some() { Tone::Success } else { Tone::Accent },
                            p,
                        )),
                ),
        )
        // Widget 1: Cifras (`KpiGroup` espejo de `home/widgets.jsx`)
        .child(kpi_group_widget(
            "Cifras",
            Some(format!("Periodo activo: {} · Tasa BCV ref. Bs. {:.2}", app.home_period, app.bcv_rate).into()),
            Some(
                hero_button("home-bcv", format!("BCV {:.2}", app.bcv_rate), BtnVariant::Tertiary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.open_modal(ModalKind::SetBcvRate, w, cx);
                    }))
                    .into_any_element(),
            ),
            vec![
                KpiSpec {
                    label: "Cobrado",
                    value: format!("${:.2}", snap.collected_total),
                    sub: format!("Facturado ${:.2}", snap.invoiced_total),
                    tone: Some(Tone::Success),
                    delta: None,
                    spark: spark_in,
                },
                KpiSpec {
                    label: "Gastado",
                    value: format!("${:.2}", snap.total_expenses),
                    sub: format!("{} gastos", snap.expenses.len()),
                    tone: Some(Tone::Danger),
                    delta: None,
                    spark: spark_out,
                },
                KpiSpec {
                    label: "Beneficio",
                    value: format!("${:.2}", profit),
                    sub: "Cobrado menos gastado".into(),
                    tone: if profit < 0.0 { Some(Tone::Danger) } else { None },
                    delta: None,
                    spark: spark_net,
                },
                KpiSpec {
                    label: "Por cobrar",
                    value: format!("${:.2}", snap.receivable_total),
                    sub: if snap.overdue_count > 0 {
                        format!("{} vencidas", snap.overdue_count)
                    } else {
                        format!("{} docs · {:.1} h billWork", snap.docs_count, snap.unbilled_hours)
                    },
                    tone: if snap.overdue_count > 0 { Some(Tone::Danger) } else { Some(Tone::Accent) },
                    delta: None,
                    spark: vec![],
                },
            ],
            p,
        ))
        // Widget 2: Flujo de 12 meses (`ComposedChart` animado GPU)
        .child(widget(
            "Entradas y salidas",
            Some("Últimos 12 meses en USD · Animado a 120 FPS".into()),
            Some(
                hero_button("home-go-cobros", "Ver Cobros →", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.go_section(Section::Cobros, cx);
                    }))
                    .into_any_element(),
            ),
            composed_bar_chart(
                "home-flow",
                "Cobrado (Entradas)",
                "Gastado (Salidas)",
                p.chart_in,
                p.chart_out,
                &chart_pts,
                p,
            ),
            p,
        ))
        // Widget 3: Accesos rápidos + Tareas pendientes lado a lado
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(16.0))
                .child(div().flex_1().child(widget(
                    "Crear en Negocio",
                    Some("Accesos directos a todos los formularios reales".into()),
                    None,
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.0))
                        .children(shortcuts.iter().enumerate().map(|(i, &(icon, label, zone, kind))| {
                            div()
                                .id(ElementId::Name(format!("home-sc-{i}").into()))
                                .w(px(136.0))
                                .rounded(px(18.0))
                                .bg(p.surface_secondary)
                                .p(px(12.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_tertiary))
                                .active(|s| s.opacity(0.86))
                                .on_click(cx.listener(move |this, _ev, w, cx| {
                                    this.open_modal(kind, w, cx);
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(div().text_lg().child(icon))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(label))
                                .child(div().text_xs().text_color(p.muted).child(zone))
                        })),
                    p,
                )))
                .child(div().w(px(420.0)).child(widget(
                    "Tareas pendientes",
                    Some("Clic para avanzar de estado".into()),
                    Some(
                        hero_button("home-add-t", "+ Tarea", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| {
                                this.open_modal(ModalKind::NewTask, w, cx);
                            }))
                            .into_any_element(),
                    ),
                    if open_tasks.is_empty() {
                        div()
                            .py(px(16.0))
                            .text_sm()
                            .text_color(p.muted)
                            .child("Sin tareas pendientes por ahora.")
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .children(open_tasks.into_iter().map(|t| {
                                let tid = t.id.clone();
                                div()
                                    .id(ElementId::Name(format!("ht-{tid}").into()))
                                    .px(px(12.0))
                                    .py(px(9.0))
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
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.title))
                                    .child(status_chip(&t.status, p))
                            }))
                            .into_any_element()
                    },
                    p,
                ))),
        )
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
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button("btn-dnd-p1", "Pausar 1 h", BtnVariant::Soft(Tone::Warning), p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.pause_dnd_1h(cx))),
                    )
                    .child(
                        hero_button("btn-dnd-res", "Reanudar", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.resume_dnd(cx))),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(widget(
            "Configuración de Modo Turno / No molestar",
            Some("Sincronizado con Android y Supabase (crm_settings.quiet_hours)".into()),
            Some(
                soft_chip(
                    if dnd_status.active { "Silenciado" } else { "Activo" },
                    if dnd_status.active { Tone::Warning } else { Tone::Success },
                    p,
                )
                .into_any_element(),
            ),
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    switch_field(
                        "sw-dnd-en",
                        "Horario silencioso automático (19:00–09:00)",
                        "Silencia avisos fuera del turno laboral del estudio",
                        dnd.enabled,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_dnd_schedule(cx))),
                )
                .child(
                    switch_field(
                        "sw-dnd-wk",
                        "Silenciar fines de semana completos",
                        "Pausa alertas durante sábados y domingos",
                        dnd.weekends,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_dnd_weekends(cx))),
                )
                .child(
                    switch_field(
                        "sw-dnd-urg",
                        "Permitir avisos urgentes (firmas y facturas vencidas)",
                        "Deja pasar alertas críticas incluso dentro del turno silencioso",
                        dnd.allow_urgent,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_dnd_urgent(cx))),
                ),
            p,
        ))
        .child(if notifs.is_empty() {
            empty_state(
                "✓",
                "Sin alertas pendientes",
                "Facturas, firmas, leads y tareas están al día.",
                Some(
                    hero_button("al-rest", "Restaurar descartadas", BtnVariant::Outline, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.restore_notifications(cx)))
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
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.jump_to_section(&target, cx))),
                                )
                                .child(
                                    hero_button(ElementId::Name(format!("dis-{nid}").into()), "Descartar", BtnVariant::Ghost, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.dismiss_notification(&nid, cx))),
                                ),
                        )
                }))
                .into_any_element()
        })
}

pub fn render_leads(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let leads = app.snapshot.leads.clone();
    let is_kanban = app.leads_kanban;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · EMBUDO Y PIPELINE (F1)",
            "Leads",
            format!("Pipeline abierto: ${:.2} USD · Alterna entre Embudo Kanban y Lista.", app.snapshot.pipeline_value),
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(segment_tray(
                        vec![
                            segment_pill("leads-v-kan", "Embudo", is_kanban, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.leads_kanban = true;
                                    cx.notify();
                                }))
                                .into_any_element(),
                            segment_pill("leads-v-lst", "Lista", !is_kanban, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.leads_kanban = false;
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ],
                        p,
                    ))
                    .child(
                        hero_button("btn-new-lead", "+ Nuevo lead", BtnVariant::Primary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| {
                                this.open_modal(ModalKind::NewLead, w, cx);
                            })),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(if leads.is_empty() {
            empty_state(
                "🎯",
                "Embudo de ventas limpio",
                "Registra prospectos para moverlos por el Kanban (Nuevo → Contactado → Propuesta → Ganado) y pasarlos a cliente en 1 clic.",
                Some(
                    hero_button("empty-lead", "+ Nuevo lead", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else if is_kanban {
            let stages: &[(&str, &str, Tone, Option<&str>)] = &[
                ("new", "Nuevo", Tone::Default, Some("contacted")),
                ("contacted", "Contactado", Tone::Warning, Some("proposal")),
                ("proposal", "Propuesta", Tone::Accent, Some("won")),
                ("won", "Ganado", Tone::Success, None),
            ];
            div()
                .w_full()
                .flex()
                .gap(px(12.0))
                .children(stages.iter().map(|&(st_key, title, tone, next_st)| {
                    let col_leads: Vec<_> = leads.iter().filter(|l| l.stage == st_key).cloned().collect();
                    let count = col_leads.len();
                    let cards = col_leads
                        .into_iter()
                        .map(|l| {
                            let lid = l.id.clone();
                            let lid2 = l.id.clone();
                            let mut foot = div().flex().items_center().justify_between().gap(px(6.0));
                            if let Some(nxt) = next_st {
                                foot = foot.child(
                                    hero_button(ElementId::Name(format!("adv-{lid}").into()), "Avanzar →", BtnVariant::Tertiary, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.move_lead_stage(&lid, nxt, cx);
                                        })),
                                );
                            }
                            if st_key != "won" {
                                foot = foot.child(
                                    hero_button(ElementId::Name(format!("kconv-{lid2}").into()), "A cliente", BtnVariant::Soft(Tone::Success), p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.convert_lead(&lid2, cx);
                                        })),
                                );
                            }
                            kanban_card(p)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(l.name))
                                        .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(p.success).child(format!("${:.0}", l.value))),
                                )
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", l.company, l.source)))
                                .child(foot)
                                .into_any_element()
                        })
                        .collect();
                    kanban_column(title, count, tone, cards, p)
                }))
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
                            hero_button(ElementId::Name(format!("lconv-{lid}").into()), "Pasar a cliente →", BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid, cx))),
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
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("{} · {}", l.name, l.company)))
                                        .child(div().text_xs().text_color(p.muted).child(format!("Fuente: {}", l.source))),
                                ),
                        )
                        .child(right)
                }))
                .into_any_element()
        })
}

pub fn render_clientes(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let customers = app.snapshot.customers.clone();
    let selected = app
        .selected_customer_id
        .as_deref()
        .and_then(|id| customers.iter().find(|c| c.id == id))
        .cloned();

    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · DIRECTORIO",
            "Clientes",
            format!("{} clientes · Haz clic en un cliente para abrir su ficha completa USD/VES.", customers.len()),
            Some(
                hero_button("btn-new-cus", "+ Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if let Some(cust) = selected {
        let cid_st = cust.id.clone();
        let cid_wa = cust.id.clone();
        let st_opt = app.db.customer_statement(&cust.id).ok().flatten();
        let (inv_usd, paid_usd, due_usd, due_ves) = st_opt
            .as_ref()
            .map(|s| (s.total_invoiced_usd, s.total_paid_usd, s.total_due_usd, s.total_due_ves))
            .unwrap_or((0.0, 0.0, 0.0, 0.0));
        page = page.child(widget(
            format!("Ficha: {}", cust.name),
            Some(format!("{} · {} · {}", cust.company, cust.email, cust.phone).into()),
            Some(
                hero_button("close-cus-det", "Cerrar ficha", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.selected_customer_id = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            ),
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .gap(px(24.0))
                        .child(mini_stat("Facturado", format!("${inv_usd:.2}"), p))
                        .child(mini_stat("Pagado", format!("${paid_usd:.2}"), p))
                        .child(mini_stat("Saldo USD", format!("${due_usd:.2}"), p))
                        .child(mini_stat("Equiv. VES (BCV)", format!("Bs. {due_ves:.2}"), p)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            hero_button("det-wa", "WhatsApp USD/VES", BtnVariant::Soft(Tone::Success), p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                        )
                        .child(
                            hero_button("det-pdf", "Estado de Cuenta PDF", BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_st, cx))),
                        ),
                ),
            p,
        ));
    }

    page.child(if customers.is_empty() {
        empty_state(
            "👤",
            "Directorio de clientes limpio",
            "Agrega tu primer cliente para emitir documentos PDF, proyectos y estados de cuenta.",
            Some(
                hero_button("empty-cus", "+ Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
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
                let cid_sel = c.id.clone();
                let cid_st = c.id.clone();
                let cid_wa = c.id.clone();
                surface_card(p)
                    .id(ElementId::Name(format!("cus-row-{cid}").into()))
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.selected_customer_id = Some(cid_sel.clone());
                        cx.notify();
                    }))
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
                                    .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", c.email, c.phone))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                hero_button(ElementId::Name(format!("wa-{cid_wa}").into()), "WhatsApp", BtnVariant::Soft(Tone::Success), p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("pdf-{cid_st}").into()), "Estado PDF", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_st, cx))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("del-c-{cid}").into()), "Archivar", BtnVariant::DangerSoft, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_customers", &cid, "Cliente archivado", cx))),
                            ),
                    )
            }))
            .into_any_element()
    })
}

fn mini_stat(label: &'static str, value: String, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_xs().text_color(p.muted).child(label))
        .child(div().text_base().font_weight(FontWeight::BOLD).text_color(p.fg).child(value))
}

pub fn render_catalogo(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let items = app.snapshot.catalog.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · SERVICIOS Y PRODUCTOS",
            "Catálogo",
            format!("{} servicios listos para inyectar con 1 clic en facturas, cotizaciones y propuestas.", items.len()),
            Some(
                hero_button("btn-new-cat", "+ Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if items.is_empty() {
            empty_state(
                "📦",
                "Tu catálogo está vacío",
                "Añade tus servicios habituales (Diseño web, Branding, Retainer…) para rellenar facturas al instante.",
                Some(
                    hero_button("empty-cat", "+ Añadir primer servicio", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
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
                .children(items.into_iter().map(|it| {
                    let id = it.id.clone();
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(it.name))
                                .child(div().text_xs().text_color(p.muted).child(it.description)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(format!("{} {:.2}", it.currency, it.price)))
                                .child(
                                    hero_button(ElementId::Name(format!("del-cat-{id}").into()), "Borrar", BtnVariant::DangerSoft, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_catalog", &id, "Servicio eliminado", cx))),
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
    let catalog = app.snapshot.catalog.clone();
    let editing = app
        .editing_doc_id
        .as_deref()
        .and_then(|id| docs.iter().find(|d| d.id == id))
        .cloned();
    let create_type = if doc_type == "all" { "invoice" } else { doc_type };
    let create_label = match create_type {
        "quote" => "+ Nueva cotización",
        "proposal" => "+ Nueva propuesta",
        _ => "+ Nueva factura",
    };

    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "VENTAS · DOCUMENTOS VECTORIALES PDF",
            title,
            format!("{} documentos · Editor multi-ítem con inyección desde Catálogo + PDF nativo (< 1 ms).", docs.len()),
            Some(
                hero_button("btn-new-doc-v", create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(create_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if let Some(ed) = editing {
        let ed_id = ed.id.clone();
        let ed_id_pdf = ed.id.clone();
        let t = ed.totals();
        page = page.child(widget(
            format!("Editor de ítems: {} {}", ed.type_label(), if ed.number.is_empty() { "(Borrador)" } else { &ed.number }),
            Some(format!("Subtotal ${:.2} · IVA ${:.2} · Total ${:.2} · Saldo ${:.2}", t.subtotal, t.tax, t.total, t.due).into()),
            Some(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button("ed-add-line", "+ Añadir línea", BtnVariant::Primary, p)
                            .on_click(cx.listener(move |this, _ev, w, cx| {
                                this.editing_doc_id = Some(ed_id.clone());
                                this.open_modal(ModalKind::AddDocLine, w, cx);
                            })),
                    )
                    .child(
                        hero_button("ed-open-pdf", "Abrir PDF", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&ed_id_pdf, cx))),
                    )
                    .child(
                        hero_button("ed-close", "Cerrar", BtnVariant::Ghost, p)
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
                .children(ed.items.iter().enumerate().map(|(i, it)| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(12.0))
                        .bg(p.surface_secondary)
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("{}. {}", i + 1, it.description)))
                        .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(p.fg).child(format!("{:.2} × ${:.2} = ${:.2}", it.qty, it.price, it.qty * it.price)))
                }))
                .child(if catalog.is_empty() {
                    div().into_any_element()
                } else {
                    let doc_id_cat = ed.id.clone();
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .pt(px(4.0))
                        .child(div().text_xs().text_color(p.muted).child("Inyectar desde Catálogo:"))
                        .children(catalog.into_iter().take(6).map(|cat| {
                            let d_id = doc_id_cat.clone();
                            let c_name = cat.name.clone();
                            let c_price = cat.price;
                            hero_button(
                                ElementId::Name(format!("inj-{}", cat.id).into()),
                                format!("+ {} (${:.0})", cat.name, cat.price),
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

    page.child(if docs.is_empty() {
        empty_state(
            "📄",
            format!("Sin {} todavía", title.to_lowercase()),
            "Crea tu primer documento comercial para editar líneas, emitir PDF vectorial o enviar enlace /documento/#token.",
            Some(
                hero_button("empty-doc", create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(create_type), w, cx)))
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
                let did_ed = d.id.clone();
                let did_pay = d.id.clone();
                let did_share = d.id.clone();
                let totals = d.totals();
                let status = d.computed_status();
                let number = if d.number.is_empty() { "Borrador".into() } else { d.number.clone() };
                let cust = customers
                    .iter()
                    .find(|c| c.id == d.customer_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Cliente general".into());

                let mut actions = div().flex().items_center().gap(px(6.0)).child(
                    hero_button(ElementId::Name(format!("ed-{did_ed}").into()), "Editar ítems", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.editing_doc_id = Some(did_ed.clone());
                            cx.notify();
                        })),
                );
                if totals.due > 0.005 {
                    let due = totals.due;
                    actions = actions.child(
                        hero_button(ElementId::Name(format!("pay-{did_pay}").into()), format!("Cobrar ${:.2}", due), BtnVariant::Soft(Tone::Success), p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_pay, due, cx))),
                    );
                }
                actions = actions
                    .child(
                        hero_button(ElementId::Name(format!("shr-{did_share}").into()), "Enlace", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.share_doc_link(&did_share, cx))),
                    )
                    .child(
                        hero_button(ElementId::Name(format!("pdf-{did}").into()), "Abrir PDF", BtnVariant::Primary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&did, cx))),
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
                            .child(div().text_xs().text_color(p.muted).child(format!(
                                "{cust} · {} · {} ítems · Total {} {:.2} · Saldo {:.2}",
                                d.issue_date, d.items.len(), d.currency, totals.total, totals.due
                            ))),
                    )
                    .child(actions)
            }))
            .into_any_element()
    })
}

pub fn render_cobros(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let snap = &app.snapshot;
    let chart_pts: Vec<ChartBarPoint> = snap
        .monthly_12m
        .iter()
        .map(|m| ChartBarPoint {
            label: m.label.clone(),
            primary: m.billed,
            secondary: m.collected,
        })
        .collect();
    let total_aging = (snap.aging.current + snap.aging.days_1_30 + snap.aging.days_31_60 + snap.aging.days_60_plus).max(1.0);
    let open_invoices: Vec<_> = snap
        .docs
        .iter()
        .filter(|d| d.doc_type == "invoice" && d.status != "void" && d.totals().due > 0.005)
        .cloned()
        .collect();
    let all_payments: Vec<_> = snap
        .docs
        .iter()
        .flat_map(|d| {
            let num = if d.number.is_empty() { d.id.clone() } else { d.number.clone() };
            let cur = d.currency.clone();
            d.payments.iter().map(move |pay| (num.clone(), cur.clone(), pay.clone()))
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "DINERO · COBRANZA Y FLUJO",
            "Cobros",
            "Lo que te deben y lo que ya entró. Espejo directo de Dinero › Cobros en /admin/negocio/.",
            None,
            p,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(16.0))
                .child(div().flex_1().child(widget(
                    "Facturado y cobrado",
                    Some("Últimos 12 meses en USD".into()),
                    None,
                    composed_bar_chart("cob-chart", "Facturado", "Cobrado", p.cat_other, p.chart_in, &chart_pts, p),
                    p,
                )))
                .child(div().w(px(330.0)).child(widget(
                    "Antigüedad por cobrar",
                    Some(format!("{} facturas abiertas · ${:.2} USD", open_invoices.len(), snap.receivable_total).into()),
                    None,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(progress_meter("ag-0", "Al día", format!("${:.2}", snap.aging.current), snap.aging.current / total_aging, p.cat[2], p))
                        .child(progress_meter("ag-1", "1–30 días", format!("${:.2}", snap.aging.days_1_30), snap.aging.days_1_30 / total_aging, p.cat[3], p))
                        .child(progress_meter("ag-2", "Vencido 31+", format!("${:.2}", snap.aging.days_31_60), snap.aging.days_31_60 / total_aging, p.cat[1], p)),
                    p,
                ))),
        )
        .child(segment_tray(
            vec![
                segment_pill("cob-tab-p", format!("Por cobrar ({})", open_invoices.len()), !app.cobros_history, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.cobros_history = false;
                        cx.notify();
                    }))
                    .into_any_element(),
                segment_pill("cob-tab-h", format!("Historial ({})", all_payments.len()), app.cobros_history, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.cobros_history = true;
                        cx.notify();
                    }))
                    .into_any_element(),
            ],
            p,
        ))
        .child(if !app.cobros_history {
            if open_invoices.is_empty() {
                empty_state("💵", "Nada por cobrar", "Todas tus facturas emitidas están cobradas.", None, p).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(open_invoices.into_iter().map(|d| {
                        let did = d.id.clone();
                        let t = d.totals();
                        let num = if d.number.is_empty() { "Borrador".into() } else { d.number.clone() };
                        surface_card(p)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(num))
                                    .child(div().text_xs().text_color(p.muted).child(format!("Total ${:.2} · Pagado ${:.2} · Saldo ${:.2}", t.total, t.paid, t.due))),
                            )
                            .child(
                                hero_button(ElementId::Name(format!("cob-pay-{did}").into()), format!("Registrar ${:.2}", t.due), BtnVariant::Primary, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did, t.due, cx))),
                            )
                    }))
                    .into_any_element()
            }
        } else if all_payments.is_empty() {
            empty_state("🧾", "Sin pagos en historial", "Cada cobro que registres en una factura quedará aquí con fecha y método.", None, p).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(all_payments.into_iter().map(|(num, cur, pay)| {
                    surface_card(p)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("{num} · {}", pay.method)))
                                .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", pay.date, pay.note))),
                        )
                        .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.success).child(format!("+{cur} {:.2}", pay.amount)))
                }))
                .into_any_element()
        })
}

pub fn render_proyectos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let projects = app.snapshot.projects.clone();
    let tasks = app.snapshot.tasks.clone();
    let entries = app.snapshot.time_entries.clone();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · PROYECTOS Y BILLWORK",
            "Proyectos",
            format!("{} proyectos · Avance de tareas y facturación directa de horas.", projects.len()),
            Some(
                hero_button("btn-new-prj", "+ Nuevo proyecto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewProject, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if projects.is_empty() {
            empty_state(
                "📁",
                "Sin proyectos activos",
                "Crea un proyecto para medir progreso, agrupar tareas y facturar horas con billWork.",
                Some(
                    hero_button("empty-prj", "+ Nuevo proyecto", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewProject, w, cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .children(projects.into_iter().map(|prj| {
                    let pid = prj.id.clone();
                    let prj_tasks: Vec<_> = tasks.iter().filter(|t| t.project_id == prj.id).collect();
                    let done_t = prj_tasks.iter().filter(|t| t.status == "done").count();
                    let frac = if prj_tasks.is_empty() { 0.0 } else { done_t as f64 / prj_tasks.len() as f64 };
                    let mins: u64 = entries
                        .iter()
                        .filter(|e| e.project_id == prj.id && e.billable && e.billed_doc_id.is_none())
                        .map(|e| e.minutes)
                        .sum();
                    let mut right = div().flex().items_center().gap(px(8.0)).child(status_chip(&prj.status, p));
                    if mins > 0 {
                        right = right.child(
                            hero_button(ElementId::Name(format!("bill-{pid}").into()), format!("Facturar {:.1} h", mins as f64 / 60.0), BtnVariant::Primary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.bill_project_hours(&pid, cx))),
                        );
                    }
                    surface_card(p)
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(prj.name))
                                        .child(div().text_xs().text_color(p.muted).child(format!("Presupuesto ${:.0} · ${:.0}/h · Entrega {}", prj.budget, prj.hourly_rate, prj.due_date))),
                                )
                                .child(right),
                        )
                        .child(progress_meter(
                            ElementId::Name(format!("pm-{}", prj.id).into()),
                            "Avance de tareas",
                            format!("{done_t}/{}", prj_tasks.len()),
                            frac,
                            p.accent,
                            p,
                        ))
                }))
                .into_any_element()
        })
}

pub fn render_tareas(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let tasks = app.snapshot.tasks.clone();
    let is_kanban = app.tasks_kanban;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · TABLERO KANBAN Y LISTA",
            "Tareas",
            format!("{} tareas · Organiza tu operación en columnas Kanban o lista.", tasks.len()),
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(segment_tray(
                        vec![
                            segment_pill("tsk-v-kan", "Tablero", is_kanban, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.tasks_kanban = true;
                                    cx.notify();
                                }))
                                .into_any_element(),
                            segment_pill("tsk-v-lst", "Lista", !is_kanban, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.tasks_kanban = false;
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ],
                        p,
                    ))
                    .child(
                        hero_button("btn-new-tsk", "+ Nueva tarea", BtnVariant::Primary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewTask, w, cx))),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(if tasks.is_empty() {
            empty_state(
                "✅",
                "Tablero de tareas limpio",
                "Crea tu primera tarea y muévela entre Por hacer, En curso y Hecha.",
                Some(
                    hero_button("empty-tsk", "+ Nueva tarea", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewTask, w, cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else if is_kanban {
            let cols: &[(&str, &str, Tone, &str, &str)] = &[
                ("todo", "Por hacer", Tone::Warning, "doing", "Empezar →"),
                ("doing", "En curso", Tone::Accent, "done", "Completar ✓"),
                ("done", "Hecha", Tone::Success, "todo", "Reabrir"),
            ];
            div()
                .w_full()
                .flex()
                .gap(px(12.0))
                .children(cols.iter().map(|&(st, title, tone, nxt, btn_lbl)| {
                    let list: Vec<_> = tasks.iter().filter(|t| t.status == st).cloned().collect();
                    let cnt = list.len();
                    let cards = list
                        .into_iter()
                        .map(|t| {
                            let tid = t.id.clone();
                            kanban_card(p)
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(t.title))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().text_color(p.muted).child(t.due_date))
                                        .child(
                                            hero_button(ElementId::Name(format!("mv-{tid}").into()), btn_lbl, BtnVariant::Tertiary, p)
                                                .on_click(cx.listener(move |this, _ev, _w, cx| this.move_task_status(&tid, nxt, cx))),
                                        ),
                                )
                                .into_any_element()
                        })
                        .collect();
                    kanban_column(title, cnt, tone, cards, p)
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(tasks.into_iter().map(|t| {
                    let tid = t.id.clone();
                    surface_card(p)
                        .id(ElementId::Name(format!("tl-{tid}").into()))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.cycle_task(&tid, cx)))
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
    let clock = app.timer_clock_text();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "TRABAJO · CRONÓMETRO EN VIVO",
            "Horas",
            format!("Sin facturar: {:.1} h (${:.2} USD).", app.snapshot.unbilled_hours, app.snapshot.unbilled_amount),
            Some(
                button_group(
                    vec![
                        hero_button("h-add-30", "+ 30 min", BtnVariant::Ghost, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_time(30, cx)))
                            .into_any_element(),
                        hero_button("h-add-60", "+ 1 hora", BtnVariant::Ghost, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_time(60, cx)))
                            .into_any_element(),
                    ],
                    p,
                )
                .into_any_element(),
            ),
            p,
        ))
        // Widget de cronómetro vivo con pulso GPU cada segundo
        .child(widget(
            "Cronómetro activo",
            Some("Tick nativo en tiempo real — pulsa Detener para registrar automáticamente en crm_time_entries".into()),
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
                            animate_live_dot("hrs-dot", div().w(px(10.0)).h(px(10.0)).rounded_full().bg(p.success)).into_any_element()
                        } else {
                            div().w(px(10.0)).h(px(10.0)).rounded_full().bg(p.muted).into_any_element()
                        })
                        .child(div().text_2xl().font_weight(FontWeight::BOLD).text_color(p.fg).child(clock)),
                )
                .child(
                    hero_button_ex(
                        "hrs-toggle",
                        if running { "■ Detener y guardar" } else { "▶ Iniciar cronómetro" },
                        if running { BtnVariant::Danger } else { BtnVariant::Primary },
                        BtnSize::Md,
                        false,
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx))),
                ),
            p,
        ))
        .child(if entries.is_empty() {
            empty_state("⏱", "Sin horas registradas", "Inicia el cronómetro o añade un bloque rápido arriba.", None, p).into_any_element()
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
            format!("Total registrado: ${:.2} USD ({} movimientos).", app.snapshot.total_expenses, expenses.len()),
            Some(
                hero_button("btn-new-exp", "+ Nuevo gasto", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewExpense, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if expenses.is_empty() {
            empty_state(
                "💸",
                "Sin gastos registrados",
                "Registra infraestructura, licencias, proveedores y gastos operativos.",
                Some(
                    hero_button("empty-exp", "+ Nuevo gasto", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewExpense, w, cx)))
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
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_expenses", &xid, "Gasto eliminado", cx))),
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
            format!("{} campañas activas.", campaigns.len()),
            Some(
                hero_button("btn-new-cmp", "+ Nueva campaña", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCampaign, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if campaigns.is_empty() {
            empty_state(
                "📣",
                "Sin campañas de marketing",
                "Planifica lanzamientos y pauta digital.",
                Some(
                    hero_button("empty-cmp", "+ Nueva campaña", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCampaign, w, cx)))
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
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_campaigns", &cid, "Campaña archivada", cx))),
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
            format!("{} notas y SOPs locales.", pages.len()),
            Some(
                hero_button("btn-new-pag", "+ Nueva página", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPage, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if pages.is_empty() {
            empty_state(
                "📝",
                "Sin páginas ni SOPs",
                "Documenta procesos, briefings y plantillas del estudio.",
                Some(
                    hero_button("empty-pag", "+ Nueva página", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPage, w, cx)))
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
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_pages", &pid, "Página archivada", cx))),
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
            format!("{} mensajes indexados offline · Mensaje → Tarea en 1 clic.", msgs.len()),
            Some(
                hero_button("btn-new-chat", "+ Nuevo mensaje", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewChat, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if msgs.is_empty() {
            empty_state(
                "💬",
                "Bandeja de chat limpia",
                "Cada mensaje queda indexado en SQLite FTS5 para búsqueda instantánea offline.",
                Some(
                    hero_button("empty-chat", "+ Nuevo mensaje", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewChat, w, cx)))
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
                                        .gap(px(2.0))
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(m.author))
                                        .child(div().text_xs().text_color(p.muted).child(m.body)),
                                ),
                        )
                        .child(if linked {
                            soft_chip("✓ Tarea creada", Tone::Success, p).into_any_element()
                        } else {
                            hero_button(ElementId::Name(format!("m2t-{mid}").into()), "Mensaje → Tarea", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_chat_to_task(&mid, cx)))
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
                    .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_annotation(cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if anns.is_empty() {
            empty_state(
                "📌",
                "Sin anotaciones visuales",
                "Coloca pines normalizados (x, y) con timecode sobre tus entregables.",
                Some(
                    hero_button("empty-pin", "+ Crear primer pin", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.quick_add_annotation(cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else {
            widget(
                "Lienzo y observaciones",
                Some("Clic en un pin para marcarlo como resuelto o reabrirlo".into()),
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
                                div()
                                    .id(ElementId::Name(format!("pin-{aid}").into()))
                                    .absolute()
                                    .left(px((a.x as f32) * 524.0))
                                    .top(px((a.y as f32) * 158.0))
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
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_annotation(&aid, cx)))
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
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_annotation(&aid, cx))),
                            )
                    })),
                p,
            )
            .into_any_element()
        })
}

pub fn render_formas_cobro(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> impl IntoElement {
    let tpls = app.snapshot.pay_templates.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(page_header(
            "NEGOCIO · PLANTILLAS DE PAGO",
            "Formas de cobro",
            "Datos de Zelle, Pago Móvil, Binance USDT o transferencia que aparecen al pie de tus facturas.",
            Some(
                hero_button("btn-new-payt", "+ Nueva forma de cobro", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPayTemplate, w, cx)))
                    .into_any_element(),
            ),
            p,
        ))
        .child(if tpls.is_empty() {
            empty_state(
                "💳",
                "Sin formas de cobro configuradas",
                "Guarda tus cuentas de Zelle, Pago Móvil o Binance para adjuntarlas en 1 clic.",
                Some(
                    hero_button("empty-payt", "+ Añadir forma de cobro", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewPayTemplate, w, cx)))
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
                .children(tpls.into_iter().map(|t| {
                    let id = t.id.clone();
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
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(t.name))
                                        .child(soft_chip(t.method, Tone::Accent, p)),
                                )
                                .child(div().text_xs().text_color(p.muted).child(t.details)),
                        )
                        .child(
                            hero_button(ElementId::Name(format!("del-pt-{id}").into()), "Borrar", BtnVariant::DangerSoft, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.delete_row("crm_paytemplates", &id, "Forma de cobro eliminada", cx))),
                        )
                }))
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
            "NEGOCIO · AJUSTES Y APARIENCIA",
            "Mi negocio",
            "Cuenta Supabase, tema Claro/Oscuro AMOLED, tasa BCV y respaldos.",
            None,
            p,
        ))
        .child(widget(
            "Apariencia y cuenta Supabase",
            Some("Proyecto SchwarckDevWeb (zblcnysojrogwbflived)".into()),
            Some(
                soft_chip(
                    if app.session_email.is_some() { "Conectado" } else { "Sin sesión" },
                    if app.session_email.is_some() { Tone::Success } else { Tone::Warning },
                    p,
                )
                .into_any_element(),
            ),
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    switch_field(
                        "cfg-theme-sw",
                        "Modo Oscuro AMOLED (#000000)",
                        "Mismos tokens exactos de src/ui/theme.css",
                        app.theme.is_dark(),
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, w, cx| this.toggle_theme(w, cx))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(app.session_email.clone().unwrap_or_else(|| "Modo local Offline-First".into())))
                                .child(div().text_xs().text_color(p.muted).child(format!("SQLite: {}", app.db_path))),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    hero_button("cfg-login", if app.session_email.is_some() { "Cambiar cuenta" } else { "Iniciar sesión" }, BtnVariant::Primary, p)
                                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::Login, w, cx))),
                                )
                                .child(
                                    hero_button("cfg-bcv", format!("Tasa BCV ({:.2})", app.bcv_rate), BtnVariant::Secondary, p)
                                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::SetBcvRate, w, cx))),
                                ),
                        ),
                ),
            p,
        ))
        .child(widget(
            "Copia de seguridad y mantenimiento",
            Some("Exporta respaldo JSON completo o limpia la SQLite local".into()),
            None,
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    hero_button("btn-exp-json", "Exportar Backup JSON", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.export_backup_json(cx))),
                )
                .child(
                    hero_button("btn-open-folder", "Abrir carpeta de datos", BtnVariant::Secondary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.open_data_dir(cx))),
                )
                .child(
                    hero_button("btn-wipe-local", "Vaciar SQLite local", BtnVariant::DangerSoft, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.wipe_local_database(cx))),
                ),
            p,
        ))
}
