//! Catálogo interactivo de componentes HeroUI v3 + Pro (accesible desde `Mi negocio` y menú `Cuenta`,
//! nunca como pestaña de navegación principal). Espejo completo en Rust + GPUI de `/admin/ui/`.

use crate::SchwarckApp;
use gpui::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use schwarck_ui::{
    BtnSize, BtnVariant, CardVariant, ChartSeries, CheckState, ChipVariant, DonutPart, IconName,
    KpiSpec, LoaderVariant, Palette, SeriesKind, SwitchIcons, SwitchSize, TabsVariant,
    TimelineEvent, Tone, accordion_item, avatar_group, badge_anchor, breadcrumbs, button,
    button_group, close_button, color_swatch, composed_chart, donut_chart, dropdown_item,
    dropdown_section_header, empty_state, group_segment_button, hero_alert, hero_button,
    hero_button_ex, hero_button_icon, hero_card, hero_checkbox, hero_chip, hero_loader, hero_radio,
    hero_slider, hero_stepper_horizontal, hero_switch, hero_tag, hero_timeline, icon, icon_button,
    kanban_card, kanban_column, kbd, kpi_group_widget, number_stepper, page_header,
    pagination_bar, person_avatar, popover_surface, progress_circle, progress_meter, separator_h,
    skeleton_box, sliding_tabs, soft_chip, split_button_shell, status_chip, stepper_btn,
    switch_field, tab_item, toggle_button, toggle_button_group, toggle_group_item, trend_chip,
    widget,
};

const CAT_TABS: [(&str, IconName); 4] = [
    ("Botones y Menús", IconName::Sliders),
    ("Controles HeroUI", IconName::Check),
    ("Gráficos y Pro", IconName::ChartLine),
    ("Datos y Capas", IconName::LayoutHeaderCellsLarge),
];

pub fn render_ui_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let tab_idx = app.catalog_tab.min(CAT_TABS.len() - 1);

    let tabs_bar = sliding_tabs(
        &app.tabs_reg,
        "catalog-underline-tabs",
        tab_idx,
        TabsVariant::Underline,
        CAT_TABS
            .iter()
            .enumerate()
            .map(|(i, (lbl, ico))| {
                tab_item(
                    ElementId::Name(format!("cat-tab-{i}").into()),
                    Some(*ico),
                    *lbl,
                    i == tab_idx,
                    TabsVariant::Underline,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.catalog_tab = i;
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
        .child(
            hero_button_icon(
                "cat-back-settings",
                IconName::ArrowLeft,
                "Volver a Mi negocio",
                BtnVariant::Secondary,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.show_ui_catalog = false;
                cx.notify();
            })),
        )
        .child(
            hero_button_icon(
                "cat-test-toast",
                IconName::Sparkles,
                "Probar Toast",
                BtnVariant::Primary,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.push_toast("Toast HeroUI v3 verificado a 120 FPS", Tone::Success, cx);
            })),
        )
        .into_any_element();

    let body = match tab_idx {
        0 => render_tab_buttons(app, p, cx).into_any_element(),
        1 => render_tab_controls(app, p, cx).into_any_element(),
        2 => render_tab_charts_pro(app, p, cx).into_any_element(),
        _ => render_tab_data_layers(app, p, cx).into_any_element(),
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(breadcrumbs(&["Negocio", "Mi negocio", "Catálogo de componentes"], p))
        .child(page_header(
            "CONFIGURACIÓN · SISTEMA DE DISEÑO SCHWARCK HEROUI V3",
            "Catálogo de componentes (Rust + GPUI)",
            "Paridad visual e interactiva con HeroUI v3 + @gravity-ui/icons (88 SVGs, cero emojis) y gráficos vectoriales GPU.",
            Some(header_actions),
            p,
        ))
        .child(tabs_bar)
        .child(body)
}

fn render_tab_buttons(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let split = div()
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .child(split_button_shell(
            group_segment_button(
                "cat-split-main",
                Some(IconName::PaperPlane),
                Some("Enviar al cliente".into()),
                BtnVariant::Primary,
                BtnSize::Md,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.push_toast("Acción principal: Enviar al cliente", Tone::Accent, cx);
            }))
            .into_any_element(),
            group_segment_button(
                "cat-split-drop",
                Some(IconName::ChevronDown),
                None,
                BtnVariant::Primary,
                BtnSize::Md,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.catalog_dropdown_open = !this.catalog_dropdown_open;
                cx.notify();
            }))
            .into_any_element(),
            true,
            BtnVariant::Primary,
            p,
        ))
        .children(app.catalog_dropdown_open.then(|| {
            div()
                .mt(px(6.0))
                .child(popover_surface(
                    "cat-split-popover",
                    240.0,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(dropdown_section_header("Documento", p))
                        .child(
                            dropdown_item(
                                "cat-di-edit",
                                Some(IconName::Pencil),
                                "Editar documento",
                                None,
                                Some("E".into()),
                                false,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_dropdown_open = false;
                                this.push_toast("Dropdown: Editar", Tone::Accent, cx);
                            })),
                        )
                        .child(
                            dropdown_item(
                                "cat-di-dup",
                                Some(IconName::Copy),
                                "Duplicar",
                                None,
                                Some("Ctrl D".into()),
                                false,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_dropdown_open = false;
                                this.push_toast("Dropdown: Duplicar", Tone::Accent, cx);
                            })),
                        )
                        .child(
                            dropdown_item(
                                "cat-di-link",
                                Some(IconName::ArrowUpRightFromSquare),
                                "Abrir enlace público",
                                Some("Lo que ve el cliente".into()),
                                None,
                                false,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_dropdown_open = false;
                                this.push_toast("Dropdown: Abrir enlace", Tone::Success, cx);
                            })),
                        )
                        .child(div().my(px(4.0)).child(separator_h(p)))
                        .child(
                            dropdown_item(
                                "cat-di-del",
                                Some(IconName::TrashBin),
                                "Anular factura",
                                None,
                                None,
                                true,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_dropdown_open = false;
                                this.push_toast("Acción destructiva demostrativa", Tone::Danger, cx);
                            })),
                        )
                        .into_any_element(),
                    p,
                ))
        }));

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(widget(
            "Botones HeroUI v3 (variantes, tamaños, estados e iconos @gravity-ui/icons)",
            Some("Medidas exactas de escritorio: Sm 32px, Md 36px, Lg 40px".into()),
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
                        .child(button(
                            "cb-pri",
                            "Nueva factura",
                            BtnVariant::Primary,
                            BtnSize::Md,
                            Some(IconName::Plus),
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-sec",
                            "Secundario",
                            BtnVariant::Secondary,
                            BtnSize::Md,
                            None,
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-ter",
                            "Terciario",
                            BtnVariant::Tertiary,
                            BtnSize::Md,
                            None,
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-out",
                            "Contorno",
                            BtnVariant::Outline,
                            BtnSize::Md,
                            None,
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-gho",
                            "Fantasma",
                            BtnVariant::Ghost,
                            BtnSize::Md,
                            None,
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-dan",
                            "Eliminar",
                            BtnVariant::Danger,
                            BtnSize::Md,
                            Some(IconName::TrashBin),
                            None,
                            false,
                            false,
                            p,
                        ))
                        .child(button(
                            "cb-dsoft",
                            "Anular",
                            BtnVariant::DangerSoft,
                            BtnSize::Md,
                            None,
                            None,
                            false,
                            false,
                            p,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(hero_button_ex("cs-sm", "Pequeño (32px)", BtnVariant::Primary, BtnSize::Sm, false, false, p))
                        .child(hero_button_ex("cs-md", "Mediano (36px)", BtnVariant::Primary, BtnSize::Md, false, false, p))
                        .child(hero_button_ex("cs-lg", "Grande (40px)", BtnVariant::Primary, BtnSize::Lg, false, false, p))
                        .child(icon_button("ci-plus", IconName::Plus, BtnVariant::Secondary, BtnSize::Md, p))
                        .child(close_button("ci-close", p))
                        .child(hero_button_ex("cs-pen", "Guardando…", BtnVariant::Primary, BtnSize::Md, false, true, p))
                        .child(hero_button_ex("cs-dis", "Desactivado", BtnVariant::Tertiary, BtnSize::Md, true, false, p))
                        .child(
                            toggle_button(
                                "ci-fav",
                                Some(IconName::Star),
                                Some(if app.catalog_toggle { "En favoritas" } else { "Favorita" }.into()),
                                app.catalog_toggle,
                                BtnSize::Md,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_toggle = !this.catalog_toggle;
                                cx.notify();
                            })),
                        ),
                ),
            p,
        ))
        .child(widget(
            "Botón multifunción (SplitButton + Dropdown) y Grupos",
            Some("Toca la flecha para abrir el Dropdown.Popover con secciones, iconos SVG y atajos".into()),
            None,
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(20.0))
                .child(split)
                .child(button_group(
                    vec![
                        group_segment_button("bg-d", None, Some("Día".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                        schwarck_ui::button_group_separator(false, p).into_any_element(),
                        group_segment_button("bg-s", None, Some("Semana".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                        schwarck_ui::button_group_separator(false, p).into_any_element(),
                        group_segment_button("bg-m", None, Some("Mes".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                    ],
                    BtnVariant::Tertiary,
                    p,
                ))
                .child(toggle_button_group(
                    vec![
                        toggle_group_item("fmt-b", Some(IconName::Bold), None, true, p).into_any_element(),
                        toggle_group_item("fmt-i", Some(IconName::Italic), None, false, p).into_any_element(),
                        toggle_group_item("fmt-u", Some(IconName::Underline), None, false, p).into_any_element(),
                    ],
                    p,
                ))
                .child(kbd("Ctrl K", p)),
            p,
        ))
}

fn render_tab_controls(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let brand_hex = [0x00b8d4_u32, 0x387aff, 0x34c759, 0xff9800, 0xff3b30, 0x8e5bd6];

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(widget(
            "Switch HeroUI v3 (perilla 1.375:1, animación fluida e iconos interactivos)",
            Some("Toca cualquiera para ver el deslizamiento suave 120 FPS y el cambio de icono en la perilla".into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    switch_field(
                        "cat-sw-theme",
                        "Tema Oscuro AMOLED (#000000)",
                        Some("Alterna entre el tema Claro y Oscuro con iconos Luna / Sol en la perilla y el riel.".into()),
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
                    switch_field(
                        "cat-sw-check",
                        "Notificaciones silenciosas con Check / Xmark",
                        Some("Perilla exacta HeroUI v3 (40×20px, perilla 22×16px) con icono dinámico.".into()),
                        app.catalog_switch_a,
                        SwitchSize::Md,
                        SwitchIcons::check_xmark(),
                        app.switch_seq,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.catalog_switch_a = !this.catalog_switch_a;
                        this.switch_seq += 1;
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(18.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    hero_switch(
                                        "cat-sw-sm",
                                        app.catalog_switch_b,
                                        SwitchSize::Sm,
                                        SwitchIcons::default(),
                                        false,
                                        app.switch_seq,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_switch_b = !this.catalog_switch_b;
                                        this.switch_seq += 1;
                                        cx.notify();
                                    })),
                                )
                                .child(div().text_xs().text_color(p.muted).child("Pequeño (Sm)")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(hero_switch(
                                    "cat-sw-dis",
                                    true,
                                    SwitchSize::Md,
                                    SwitchIcons::check_xmark(),
                                    true,
                                    0,
                                    p,
                                ))
                                .child(div().text_xs().text_color(p.muted).child("Desactivado")),
                        ),
                ),
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Checkbox y RadioGroup",
                        Some("Estados marcado, indeterminado, inválido y selección única".into()),
                        None,
                        div()
                            .flex()
                            .gap(px(28.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .child(
                                        hero_checkbox(
                                            "cat-chk-1",
                                            "Facturable",
                                            Some("Incluye estas horas en la próxima factura.".into()),
                                            if app.catalog_check { CheckState::Checked } else { CheckState::Unchecked },
                                            false,
                                            false,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _ev, _w, cx| {
                                            this.catalog_check = !this.catalog_check;
                                            cx.notify();
                                        })),
                                    )
                                    .child(hero_checkbox("cat-chk-2", "Algunas tareas hechas", None, CheckState::Indeterminate, false, false, p))
                                    .child(hero_checkbox("cat-chk-3", "Firmada (bloqueada)", None, CheckState::Checked, false, true, p)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .child(
                                        hero_radio("cat-rad-0", "Pago Móvil", Some("En bolívares a tasa BCV.".into()), app.catalog_radio == 0, p)
                                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                                this.catalog_radio = 0;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        hero_radio("cat-rad-1", "Zelle", Some("En dólares USD.".into()), app.catalog_radio == 1, p)
                                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                                this.catalog_radio = 1;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        hero_radio("cat-rad-2", "Binance Pay", Some("En USDT instantáneo.".into()), app.catalog_radio == 2, p)
                                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                                this.catalog_radio = 2;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                        p,
                    )),
                )
                .child(
                    div().w(px(360.0)).child(widget(
                        "NumberStepper, Slider, Tags y Colores",
                        Some("Controles numéricos y selectores visuales".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(number_stepper(
                                "Precio unitario (USD)",
                                format!("${:.0}", app.catalog_stepper),
                                stepper_btn("cat-st-dec", IconName::Minus, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_stepper = (this.catalog_stepper - 25.0).max(0.0);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                stepper_btn("cat-st-inc", IconName::Plus, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_stepper += 25.0;
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                p,
                            ))
                            .child(hero_slider("Probabilidad de cierre", "65 %", 0.65, 290.0, p))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .child(hero_tag("tg-1", "Android", true, true, p))
                                    .child(hero_tag("tg-2", "Sitio web", false, true, p))
                                    .child(hero_tag("tg-3", "Identidad", false, true, p)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .children(brand_hex.into_iter().enumerate().map(|(i, hx)| {
                                        color_swatch(
                                            ElementId::Name(format!("sw-col-{i}").into()),
                                            rgb(hx).into(),
                                            26.0,
                                            i == app.catalog_color_idx,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.catalog_color_idx = i;
                                            cx.notify();
                                        }))
                                    })),
                            ),
                        p,
                    )),
                ),
        )
}

fn render_tab_charts_pro(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let months = vec!["jul", "ago", "sep", "oct", "nov", "dic"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    let inc = vec![2400.0, 3100.0, 2900.0, 4200.0, 4800.0, 6200.0];
    let out = vec![1500.0, 1800.0, 1700.0, 2100.0, 2350.0, 2700.0];
    let net: Vec<f64> = inc.iter().zip(&out).map(|(a, b)| a - b).collect();

    let donut_parts = vec![
        DonutPart { label: "Publicidad".into(), value: 610.0, color: None },
        DonutPart { label: "Software".into(), value: 420.0, color: None },
        DonutPart { label: "Equipos".into(), value: 280.0, color: None },
        DonutPart { label: "Servicios".into(), value: 190.0, color: None },
        DonutPart { label: "Transporte".into(), value: 90.0, color: None },
        DonutPart { label: "Comida".into(), value: 60.0, color: None },
    ];

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(kpi_group_widget(
            "KpiGroup con TrendChip y Sparklines vectoriales de línea",
            Some("Curvas suaves 2 px con área degradada y punto terminal (src/ui/pro/charts.jsx)".into()),
            None,
            vec![
                KpiSpec {
                    label: "Cobrado",
                    value: "$6,200".into(),
                    sub: "vs. nov".into(),
                    tone: None,
                    delta: Some((0.292, true)),
                    spark: inc.clone(),
                    spark_color: Some(p.chart_in),
                },
                KpiSpec {
                    label: "Gastado",
                    value: "$2,700".into(),
                    sub: "vs. nov".into(),
                    tone: None,
                    delta: Some((0.149, false)),
                    spark: out.clone(),
                    spark_color: Some(p.chart_out),
                },
                KpiSpec {
                    label: "Beneficio",
                    value: "$3,500".into(),
                    sub: "Cobrado − Gastado".into(),
                    tone: Some(Tone::Success),
                    delta: Some((0.428, true)),
                    spark: net.clone(),
                    spark_color: Some(p.success),
                },
                KpiSpec {
                    label: "Por cobrar",
                    value: "$1,450".into(),
                    sub: "2 facturas abiertas".into(),
                    tone: Some(Tone::Accent),
                    delta: None,
                    spark: vec![1900.0, 2200.0, 1800.0, 1650.0, 1500.0, 1450.0],
                    spark_color: Some(p.accent),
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
                        "ComposedChart (Barras + Línea + Área en GPU)",
                        Some("Un solo eje con escala niceScale y cambio a tabla".into()),
                        Some(
                            hero_button(
                                "cat-chart-tbl",
                                if app.catalog_chart_table { "Ver el gráfico" } else { "Ver como tabla" },
                                BtnVariant::Ghost,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.catalog_chart_table = !this.catalog_chart_table;
                                cx.notify();
                            }))
                            .into_any_element(),
                        ),
                        composed_chart(
                            months.clone(),
                            vec![
                                ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Bar, color: p.chart_in, values: inc.clone() },
                                ChartSeries { name: "Gastado".into(), kind: SeriesKind::Bar, color: p.chart_out, values: out },
                                ChartSeries { name: "Beneficio".into(), kind: SeriesKind::Area, color: p.fg, values: net },
                            ],
                            200.0,
                            app.catalog_chart_table,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(410.0)).child(widget(
                        "DonutChart (Anillo vectorial + desglose)",
                        Some("Pliega categorías extra en «Otras» automáticamente".into()),
                        None,
                        donut_chart(&donut_parts, "Gastado", "$1,650", 148.0, p),
                        p,
                    )),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Tendencia pura (Area + Line Chart)",
                        Some("Ideal para evolución de ingresos, gastos o mercado".into()),
                        Some(trend_chip(0.245, true, Some("este semestre"), p).into_any_element()),
                        composed_chart(
                            months,
                            vec![ChartSeries { name: "Ingresos".into(), kind: SeriesKind::Area, color: p.chart_in, values: inc }],
                            165.0,
                            false,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(410.0)).child(widget(
                        "ProgressCircle, ProgressMeter y Loaders",
                        Some("Anillos vectoriales y cargadores animados GPU".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(18.0))
                                    .child(progress_circle(28.0, 48.0, Tone::Warning, true, p))
                                    .child(progress_circle(64.0, 56.0, Tone::Accent, true, p))
                                    .child(progress_circle(100.0, 56.0, Tone::Success, true, p))
                                    .child(hero_loader("cat-ld-c", LoaderVariant::Classic, p))
                                    .child(hero_loader("cat-ld-d", LoaderVariant::Dots, p))
                                    .child(hero_loader("cat-ld-p", LoaderVariant::Pulse, p)),
                            )
                            .child(progress_meter("cat-pm-1", "Avance del sprint", "74 %", 0.74, p.accent, p)),
                        p,
                    )),
                ),
        )
        .child(widget(
            "Stepper, Timeline y Kanban Pro",
            Some("Seguimiento de proyectos, historial de eventos y tablero".into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(hero_stepper_horizontal(
                    &[("Arranque", "Brief"), ("Diseño", "Figma"), ("Desarrollo", "Rust + GPUI"), ("Entrega", "11 dic")],
                    2,
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(16.0))
                        .child(div().flex_1().child(hero_timeline(
                            &[
                                TimelineEvent {
                                    icon: IconName::FileText,
                                    tone: Tone::Default,
                                    title: "FAC-2026-0041 creada".into(),
                                    description: Some("Desde COT-2026-0017".into()),
                                    trailing: "09:12".into(),
                                },
                                TimelineEvent {
                                    icon: IconName::PaperPlane,
                                    tone: Tone::Accent,
                                    title: "Enviada a Café Aroma".into(),
                                    description: Some("Enlace /documento/#token activo".into()),
                                    trailing: "09:34".into(),
                                },
                                TimelineEvent {
                                    icon: IconName::CircleCheck,
                                    tone: Tone::Success,
                                    title: "Pago recibido ($1,250)".into(),
                                    description: Some("Zelle conciliado".into()),
                                    trailing: "16:42".into(),
                                },
                            ],
                            p,
                        )))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .gap(px(10.0))
                                .child(kanban_column(
                                    "Por hacer",
                                    1,
                                    Tone::Warning,
                                    vec![kanban_card(p)
                                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Pasarela Pago Móvil"))
                                        .child(soft_chip("Alta", Tone::Danger, p))
                                        .into_any_element()],
                                    p,
                                ))
                                .child(kanban_column(
                                    "En curso",
                                    1,
                                    Tone::Accent,
                                    vec![kanban_card(p)
                                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Gráficos vectoriales GPU"))
                                        .child(soft_chip("Rust", Tone::Accent, p))
                                        .into_any_element()],
                                    p,
                                )),
                        ),
                ),
            p,
        ))
}

fn render_tab_data_layers(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let faq = [
        (IconName::Receipt, "¿Cómo pago una factura?", "Abre el enlace /documento/#token y elige Pago Móvil, Zelle o Binance Pay."),
        (IconName::FileText, "¿Dónde se firma una propuesta?", "En la misma página pública: el cliente firma con fecha, hora y copia bloqueada."),
        (IconName::CreditCard, "¿Funciona en USD y bolívares?", "Sí, con conversión automática según la tasa BCV guardada en Mi negocio."),
    ];

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(widget(
            "Chips, Badges, Avatares y Cards (4 variantes)",
            Some("Estados semánticos, contadores anclados y niveles de superficie".into()),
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
                        .child(hero_chip("Primario", Tone::Accent, ChipVariant::Primary, None, false, p))
                        .child(hero_chip("Con icono", Tone::Success, ChipVariant::Soft, Some(IconName::ShieldCheck), false, p))
                        .child(badge_anchor(
                            icon_button("cat-bdg-bell", IconName::Bell, BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                            Some("3".into()),
                            Tone::Danger,
                            p,
                        ))
                        .child(avatar_group(&["Schwarck Studio", "Elena Rojas", "Carlos Mendoza", "Laura Díaz", "Luis Pérez"], 3, p))
                        .child(person_avatar("Café Aroma", p)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .child(div().flex_1().child(hero_card(CardVariant::Default, p).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("Default")).child(div().text_xs().text_color(p.muted).child("Superficie principal"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Secondary, p).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("Secondary")).child(div().text_xs().text_color(p.muted).child("Contenedor suave"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Tertiary, p).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("Tertiary")).child(div().text_xs().text_color(p.muted).child("Tarjeta anidada"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Transparent, p).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("Transparent")).child(div().text_xs().text_color(p.muted).child("Solo contorno")))),
                ),
            p,
        ))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(
                    div().flex_1().child(widget(
                        "Alertas HeroUI v3 y Skeleton",
                        Some("Avisos semánticos con icono vectorial + carga esquelética".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(hero_alert(Tone::Accent, "El cliente abrió la cotización", Some("COT-2026-0018 vista hace 5 min.".into()), None, p))
                            .child(hero_alert(Tone::Success, "Pago recibido y conciliado", None, None, p))
                            .child(hero_alert(Tone::Warning, "2 facturas vencen mañana", Some("Puedes enviar recordatorio por WhatsApp.".into()), None, p))
                            .child(hero_alert(Tone::Danger, "Sin conexión a Supabase", Some("Guardado localmente en SQLite WAL + outbox.".into()), None, p))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .pt(px(4.0))
                                    .child(skeleton_box("sk-av", 38.0, 38.0, 19.0, p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.0))
                                            .child(skeleton_box("sk-l1", 130.0, 10.0, 5.0, p))
                                            .child(skeleton_box("sk-l2", 220.0, 10.0, 5.0, p)),
                                    ),
                            ),
                        p,
                    )),
                )
                .child(
                    div().flex_1().child(widget(
                        "Accordion, Pagination y EmptyState",
                        Some("Chevron rotatorio, paginador interactivo y estado vacío sin emojis".into()),
                        None,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .rounded(px(18.0))
                                    .border_1()
                                    .border_color(p.border)
                                    .overflow_hidden()
                                    .children(faq.into_iter().enumerate().map(|(i, (ico, title, body))| {
                                        let open = app.catalog_accordion == Some(i);
                                        accordion_item(
                                            ElementId::Name(format!("cat-acc-{i}").into()),
                                            Some(ico),
                                            title,
                                            body,
                                            open,
                                            i < 2,
                                            p,
                                        )
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |this, _ev, _w, cx| {
                                                this.catalog_accordion = if this.catalog_accordion == Some(i) { None } else { Some(i) };
                                                cx.notify();
                                            }),
                                        )
                                    })),
                            )
                            .child(pagination_bar(
                                format!("Facturas {}–{} de 54", (app.catalog_page - 1) * 10 + 1, (app.catalog_page * 10).min(54)),
                                app.catalog_page,
                                5,
                                hero_button_icon("pg-prev", IconName::ChevronLeft, "Anterior", BtnVariant::Ghost, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_page = this.catalog_page.saturating_sub(1).max(1);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                (1..=5)
                                    .map(|pg| {
                                        let active = pg == app.catalog_page;
                                        hero_button(
                                            ElementId::Name(format!("pg-{pg}").into()),
                                            pg.to_string(),
                                            if active { BtnVariant::Primary } else { BtnVariant::Ghost },
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.catalog_page = pg;
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                    })
                                    .collect(),
                                hero_button("pg-next", "Siguiente", BtnVariant::Ghost, p)
                                    .child(icon(IconName::ChevronRight, 13.0, p.fg))
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_page = (this.catalog_page + 1).min(5);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                p,
                            ))
                            .child(empty_state(
                                IconName::Sparkles,
                                "Sin registros demo",
                                "Icono vectorial limpio con acción directa, igual que /admin/negocio/.",
                                None,
                                p,
                            )),
                        p,
                    )),
                ),
        )
}
