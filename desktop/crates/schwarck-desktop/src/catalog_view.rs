//! Catálogo interactivo de componentes HeroUI Schwarck (`Negocio › Catálogo UI`).
//! Espejo en vivo de `/admin/ui/` (`src/ui/catalog/`) para verificar todos los tipos de botones,
//! chips, switches, gráficos animados, Kanban y toasts tanto en modo Claro como en Oscuro AMOLED.

use crate::SchwarckApp;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_ui::{
    BtnSize, BtnVariant, ChartBarPoint, KpiSpec, Palette, Tone, animate_live_dot, button_group,
    close_button, composed_bar_chart, empty_state, hero_button, hero_button_ex, icon_button,
    kanban_card, kanban_column, kbd, kpi_group_widget, page_header, person_avatar, progress_meter,
    segment_pill, segment_tray, soft_chip, status_chip, switch_field, toggle_button, trend_chip,
    widget,
};

pub fn render_ui_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let demo_points = vec![
        ChartBarPoint { label: "jul".into(), primary: 2400.0, secondary: 1400.0 },
        ChartBarPoint { label: "ago".into(), primary: 3100.0, secondary: 1750.0 },
        ChartBarPoint { label: "sep".into(), primary: 2900.0, secondary: 1600.0 },
        ChartBarPoint { label: "oct".into(), primary: 4200.0, secondary: 2100.0 },
        ChartBarPoint { label: "nov".into(), primary: 4800.0, secondary: 2300.0 },
        ChartBarPoint { label: "dic".into(), primary: 5600.0, secondary: 2500.0 },
    ];

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(page_header(
            "NEGOCIO · SISTEMA DE DISEÑO SCHWARCK HEROUI",
            "Catálogo de componentes (Rust + GPUI)",
            "Verificación visual en vivo de todos los tipos de botones, chips, animaciones 120 FPS y widgets Pro.",
            Some(
                hero_button("cat-toast-test", "Probar Toast animado", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.push_toast("Toast animado HeroUI verificado a 120 FPS", Tone::Success, cx);
                    }))
                    .into_any_element(),
            ),
            p,
        ))
        // 1. Todos los tipos de botones + tamaños + estados + ButtonGroup + Toggle
        .child(widget(
            "Botones, variantes, tamaños y grupos",
            Some("Transcripción completa de src/ui/catalog/acciones.jsx".into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(hero_button("cat-b-pri", "Primary (Nueva factura)", BtnVariant::Primary, p))
                        .child(hero_button("cat-b-sec", "Secondary", BtnVariant::Secondary, p))
                        .child(hero_button("cat-b-ter", "Tertiary", BtnVariant::Tertiary, p))
                        .child(hero_button("cat-b-out", "Outline", BtnVariant::Outline, p))
                        .child(hero_button("cat-b-gho", "Ghost", BtnVariant::Ghost, p))
                        .child(hero_button("cat-b-soft", "Soft Accent", BtnVariant::Soft(Tone::Accent), p))
                        .child(hero_button("cat-b-ok", "Soft Success", BtnVariant::Soft(Tone::Success), p))
                        .child(hero_button("cat-b-dan", "Danger", BtnVariant::Danger, p))
                        .child(hero_button("cat-b-dsoft", "Danger Soft", BtnVariant::DangerSoft, p)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(hero_button_ex("cat-s-sm", "Pequeño (Sm)", BtnVariant::Primary, BtnSize::Sm, false, false, p))
                        .child(hero_button_ex("cat-s-md", "Mediano (Md)", BtnVariant::Primary, BtnSize::Md, false, false, p))
                        .child(hero_button_ex("cat-s-lg", "Grande (Lg)", BtnVariant::Primary, BtnSize::Lg, false, false, p))
                        .child(icon_button("cat-ic-1", "+", BtnVariant::Secondary, BtnSize::Md, p))
                        .child(close_button("cat-ic-x", p))
                        .child(hero_button_ex("cat-s-pen", "Guardando…", BtnVariant::Primary, BtnSize::Sm, false, true, p))
                        .child(hero_button_ex("cat-s-dis", "Desactivado", BtnVariant::Secondary, BtnSize::Sm, true, false, p))
                        .child(
                            toggle_button("cat-tog", "★ Favorita", app.catalog_toggle, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.catalog_toggle = !this.catalog_toggle;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(button_group(
                            vec![
                                hero_button("bg-1", "Día", BtnVariant::Ghost, p).into_any_element(),
                                hero_button("bg-2", "Semana", BtnVariant::Ghost, p).into_any_element(),
                                hero_button("bg-3", "Mes", BtnVariant::Ghost, p).into_any_element(),
                            ],
                            p,
                        ))
                        .child(segment_tray(
                            vec![
                                segment_pill("seg-demo-1", "Embudo", true, p).into_any_element(),
                                segment_pill("seg-demo-2", "Lista", false, p).into_any_element(),
                            ],
                            p,
                        ))
                        .child(kbd("Ctrl K", p))
                        .child(kbd("ESC", p)),
                ),
            p,
        ))
        // 2. Chips, TrendChips, Avatares, SwitchField y pulso en vivo
        .child(widget(
            "Chips, TrendChip, Avatares y SwitchField",
            Some("Estados semánticos, variaciones con flecha y controles binarios HeroUI".into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(status_chip("paid", p))
                        .child(status_chip("partial", p))
                        .child(status_chip("pending", p))
                        .child(status_chip("overdue", p))
                        .child(status_chip("proposal", p))
                        .child(soft_chip("Offline-First", Tone::Accent, p))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(animate_live_dot(
                                    "cat-pulse",
                                    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(p.success),
                                ))
                                .child(div().text_xs().text_color(p.muted).child("Pulso 120 FPS")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(14.0))
                        .child(trend_chip(0.214, true, Some("vs. mes pasado"), p))
                        .child(trend_chip(0.124, false, Some("en gastos"), p))
                        .child(trend_chip(0.0, true, Some("estable"), p))
                        .child(person_avatar("Schwarck Studio", p))
                        .child(person_avatar("Elena Rojas", p))
                        .child(person_avatar("Carlos Mendoza", p)),
                )
                .child(
                    switch_field(
                        "cat-switch",
                        "Tema Oscuro AMOLED (#000000)",
                        "Alterna entre el tema Claro (#f1f2f3) y Oscuro AMOLED en tiempo real",
                        app.theme.is_dark(),
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.toggle_theme(w, cx);
                    })),
                ),
            p,
        ))
        // 3. KpiGroup + ComposedChart animado + ProgressMeter
        .child(kpi_group_widget(
            "KpiGroup con TrendChip y mini sparklines",
            Some("Ejemplo de cifras clave con tendencia".into()),
            None,
            vec![
                KpiSpec {
                    label: "Cobrado",
                    value: "$5,600".into(),
                    sub: "vs. nov".into(),
                    tone: Some(Tone::Success),
                    delta: Some((0.166, true)),
                    spark: vec![2400.0, 3100.0, 2900.0, 4200.0, 4800.0, 5600.0],
                },
                KpiSpec {
                    label: "Gastado",
                    value: "$2,500".into(),
                    sub: "vs. nov".into(),
                    tone: Some(Tone::Danger),
                    delta: Some((0.086, false)),
                    spark: vec![1400.0, 1750.0, 1600.0, 2100.0, 2300.0, 2500.0],
                },
                KpiSpec {
                    label: "Beneficio",
                    value: "$3,100".into(),
                    sub: "Cobrado − Gastado".into(),
                    tone: None,
                    delta: Some((0.24, true)),
                    spark: vec![1000.0, 1350.0, 1300.0, 2100.0, 2500.0, 3100.0],
                },
                KpiSpec {
                    label: "Por cobrar",
                    value: "$1,450".into(),
                    sub: "2 facturas abiertas".into(),
                    tone: Some(Tone::Accent),
                    delta: None,
                    spark: vec![],
                },
            ],
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "ComposedChart (barras animadas GPU)",
                        Some("Colores daltonismo-safe: #0097b2 y #e8590c".into()),
                        None,
                        composed_bar_chart(
                            "cat-chart",
                            "Entradas",
                            "Salidas",
                            p.chart_in,
                            p.chart_out,
                            &demo_points,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(330.0)).child(widget(
                        "ProgressMeter animado",
                        Some("Desglose proporcional".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(progress_meter("cat-m-1", "Al día", "68 %", 0.68, p.cat[2], p))
                            .child(progress_meter("cat-m-2", "1–30 días", "22 %", 0.22, p.cat[3], p))
                            .child(progress_meter("cat-m-3", "31+ días", "10 %", 0.10, p.cat[1], p)),
                        p,
                    )),
                ),
        )
        // 4. Mini Kanban + EmptyState
        .child(widget(
            "Kanban Pro y Estado Vacío",
            Some("Columnas usadas en Leads y Tareas".into()),
            None,
            div()
                .flex()
                .gap(px(12.0))
                .child(kanban_column(
                    "Por hacer",
                    1,
                    Tone::Warning,
                    vec![
                        kanban_card(p)
                            .child(div().text_xs().text_color(p.fg).child("Revisar arquitectura HeroUI"))
                            .child(soft_chip("Alta", Tone::Danger, p))
                            .into_any_element(),
                    ],
                    p,
                ))
                .child(kanban_column(
                    "En curso",
                    1,
                    Tone::Accent,
                    vec![
                        kanban_card(p)
                            .child(div().text_xs().text_color(p.fg).child("Animaciones 120 FPS en GPUI"))
                            .child(soft_chip("Desktop", Tone::Accent, p))
                            .into_any_element(),
                    ],
                    p,
                ))
                .child(div().flex_1().child(empty_state(
                    "✨",
                    "Estado vacío limpio",
                    "Así se muestran tus vistas cuando la BD arranca desde cero.",
                    None,
                    p,
                ))),
            p,
        ))
}
