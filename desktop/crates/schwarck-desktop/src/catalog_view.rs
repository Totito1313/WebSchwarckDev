//! Catálogo interactivo de componentes HeroUI v3 + Pro (Fases P1–P3 completas).
//! Accesible únicamente desde `Negocio › Mi negocio` y el menú `Cuenta` (nunca como pestaña principal).
//! Incluye: Botones, SplitButton+Dropdown, Select+ListBox, DatePicker+Calendar, Switch 1.375:1,
//! Checkbox, Radio, NumberStepper, Slider, Tags, ColorSwatch, Sparklines, ComposedChart interactivo
//! con globo, DonutChart enfocable, DataGrid + ActionBar, Drawer lateral y AlertDialog destructivo.

use crate::shared::{cb0, cb1, cb_str, search_field};
use crate::{ConfirmDelete, DrawerTarget, SchwarckApp};
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use schwarck_ui::{
    BtnSize, BtnVariant, Card, CardSurface, CardVariant, ChartSeries, CheckState, ChipVariant,
    ControlSize, CopyButton, CopyOption, Density, DonutPart, IconName, Kanban, KanbanCard, KanbanColumn, KpiSpec,
    ListView, LoaderVariant, MenuButton,
    MenuItem, MenuPlacement, PageHeader, Palette, Radius, ScrollArea, SearchWidth, Segmented,
    SegmentedItem, SeriesKind, Space, SplitButton, Stat, StatSize, StatusOption, StatusPill,
    Stepper, SwitchIcons, SwitchSize, TabSpec, Tabs, TextStyle, TimelineEvent, Toast, Tone, UiTokenExt,
    WidgetFrame, WidgetSize,
    accordion_item, avatar_group, badge_anchor, breadcrumbs, button, button_group,
    calendar_month_days, close_button, color_from_hex, color_swatch, composed_chart_interactive,
    data_grid_row_at, data_grid_shell, days_in_month, donut_chart_interactive, empty_state,
    fold_parts, format_date_es, grid_col_header, group_segment_button, group_segment_left,
    group_segment_right, hero_alert, hero_button, hero_button_ex, hero_button_icon,
    hero_calendar, hero_calendar_cell, hero_calendar_nav, hero_card, hero_checkbox, hero_chip,
    hero_date_popover, hero_date_trigger, hero_listbox_item, hero_loader, hero_radio,
    hero_select_popover, hero_select_trigger, hero_slider, hero_stepper_horizontal, hero_switch,
    hero_tag, hero_text_field, hero_timeline, icon, icon_button, kanban_card, kanban_column,
    kpi_group_widget, list_plain_header, pagination_bar, person_avatar, progress_circle, progress_meter,
    skeleton_box, soft_chip, status_chip, step_month, switch_field, toggle_button,
    toggle_button_group, toggle_group_item, trend_chip, widget, Toolbar,
};

const CAT_TABS: [(&str, &str, IconName); 5] = [
    ("kit", "Kit base (Fases 2–5)", IconName::Sparkles),
    ("buttons", "Botones y Selectores", IconName::Sliders),
    ("controls", "Controles HeroUI", IconName::Check),
    ("charts", "Gráficos y DataGrid", IconName::ChartLine),
    ("layers", "Datos y Capas", IconName::LayoutHeaderCellsLarge),
];

pub fn render_ui_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let tab_idx = app.catalog_tab.min(CAT_TABS.len() - 1);
    let active_key = CAT_TABS[tab_idx].0;

    let tabs_bar = Tabs::new(
        &app.tabs_reg,
        "catalog-pill-tabs",
        CAT_TABS
            .iter()
            .map(|(k, lbl, ico)| TabSpec::new(*k, *lbl).icon(*ico))
            .collect(),
        active_key,
        p,
    )
    .scrollable("catalog-tabs-scroll", p.bg)
    .on_pick(cb1(cx, |this, key, _w, cx| {
        if let Some(i) = CAT_TABS.iter().position(|(k, _, _)| *k == key) {
            this.catalog_tab = i;
            cx.notify();
        }
    }));

    let header = PageHeader::new("Catálogo de componentes (Rust + GPUI)", p)
        .eyebrow("CONFIGURACIÓN · SISTEMA DE DISEÑO SCHWARCK HEROUI V3")
        .description("Componentes cerrados de schwarck-ui con tokens Space/Radius/TextStyle/ControlSize, menús unificados, pestañas en píldora y animaciones 120 FPS.")
        .action(
            hero_button_icon("cat-back-settings", IconName::ArrowLeft, "Volver a Mi negocio", BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.show_ui_catalog = false;
                    cx.notify();
                })),
        )
        .action(
            hero_button_icon("cat-test-toast", IconName::Sparkles, "Probar Toast", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.push_toast("Toast HeroUI v3 verificado a 120 FPS", Tone::Success, cx);
                })),
        );

    let body = match tab_idx {
        0 => render_tab_kit_base(app, p, cx).into_any_element(),
        1 => render_tab_buttons(app, p, cx).into_any_element(),
        2 => render_tab_controls(app, p, cx).into_any_element(),
        3 => render_tab_charts_pro(app, p, cx).into_any_element(),
        _ => render_tab_data_layers(app, p, cx).into_any_element(),
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::L)
        .child(breadcrumbs(&["Negocio", "Mi negocio", "Catálogo de componentes"], p))
        .child(header)
        .child(tabs_bar)
        .child(body)
}

fn render_tab_buttons(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let split = SplitButton::new("cat-split", "Enviar al cliente", p)
        .icon(IconName::PaperPlane)
        .variant(BtnVariant::Primary)
        .size(ControlSize::Md)
        .placement(MenuPlacement::BelowStart)
        .open(app.menu.is_open("cat:split-legacy"), app.menu.seq())
        .menu_heading("Documento")
        .menu_items(vec![
            MenuItem::new("edit", "Editar documento").icon(IconName::Pencil),
            MenuItem::new("dup", "Duplicar").icon(IconName::Copy),
            MenuItem::new("link", "Abrir enlace público").icon(IconName::ArrowUpRightFromSquare).description("Lo que ve el cliente"),
            MenuItem::new("void", "Anular factura").icon(IconName::TrashBin).danger(true).divider_before(true),
        ])
        .on_primary(cb0(cx, |this, _w, cx| this.push_toast("Acción principal: Enviar al cliente", Tone::Accent, cx)))
        .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:split-legacy", cx)))
        .on_pick(cb_str(cx, |this, k, _w, cx| {
            this.menu.close();
            let (msg, tone) = match k {
                "edit" => ("Dropdown: Editar", Tone::Accent),
                "dup" => ("Dropdown: Duplicar", Tone::Accent),
                "link" => ("Dropdown: Abrir enlace", Tone::Success),
                _ => ("Acción destructiva demostrativa", Tone::Danger),
            };
            this.push_toast(msg, tone, cx);
        }));

    // Select + ListBox interactivo (Fase P3)
    let currencies = [
        ("USD", "Dólar estadounidense ($)"),
        ("VES", "Bolívar venezolano (Bs.)"),
        ("USDT", "Tether USDT (Binance Pay)"),
        ("EUR", "Euro (€)"),
    ];
    let cur_label = currencies
        .iter()
        .find(|(c, _)| *c == app.catalog_currency)
        .map(|(_, l)| *l)
        .unwrap_or("USD");

    // `Select` HeroUI v3: `select__trigger` de campo y `ListBox` en su `select__popover`.
    let mut select_field = div().relative().w(px(236.0)).child(
        hero_select_trigger("cat-sel-trig", cur_label, false, app.catalog_select_open, p).on_click(cx.listener(|this, _ev, _w, cx| {
            this.catalog_select_open = !this.catalog_select_open;
            cx.notify();
        })),
    );
    if app.catalog_select_open {
        let items: Vec<AnyElement> = currencies
            .into_iter()
            .map(|(code, desc)| {
                hero_listbox_item(ElementId::Name(format!("cat-opt-{code}").into()), code, Some(desc.into()), app.catalog_currency == code, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.catalog_currency = code;
                        this.catalog_select_open = false;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        select_field = select_field.child(hero_select_popover(0, 236.0, items, 30, p));
    }
    let select_demo = hero_text_field(Some("Moneda principal".into()), false, None, None, select_field, p);

    // `DatePicker` HeroUI v3: disparador de campo + `Calendar` (`calendar.css`) en su popover.
    let (cy, cm, cd) = (app.catalog_cal_year, app.catalog_cal_month, app.catalog_cal_day);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let selected = format!("{cy:04}-{cm:02}-{cd:02}");
    let cells: Vec<AnyElement> = calendar_month_days(cy, cm)
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            let iso = format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
            let mut cell = hero_calendar_cell(ElementId::Name(format!("cal-d-{i}").into()), d, !d.outside && iso == selected, iso == today, p);
            if !d.outside {
                let day = d.day;
                cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.catalog_cal_day = day;
                    this.catalog_date_open = false;
                    cx.notify();
                }));
            }
            cell.into_any_element()
        })
        .collect();
    let mut date_field = div().relative().w(px(210.0)).child(
        hero_date_trigger("cat-dt-trig", format_date_es(&selected).unwrap_or_default(), false, app.catalog_date_open, p).on_click(cx.listener(|this, _ev, _w, cx| {
            this.catalog_date_open = !this.catalog_date_open;
            cx.notify();
        })),
    );
    if app.catalog_date_open {
        let step = |delta: i32| {
            move |this: &mut SchwarckApp, _ev: &gpui::ClickEvent, _w: &mut gpui::Window, cx: &mut gpui::Context<SchwarckApp>| {
                let (ny, nm) = step_month(this.catalog_cal_year, this.catalog_cal_month, delta);
                this.catalog_cal_year = ny;
                this.catalog_cal_month = nm;
                this.catalog_cal_day = this.catalog_cal_day.min(days_in_month(ny, nm));
                cx.notify();
            }
        };
        let prev = hero_calendar_nav("cal-prev", true, p).on_click(cx.listener(step(-1))).into_any_element();
        let next = hero_calendar_nav("cal-next", false, p).on_click(cx.listener(step(1))).into_any_element();
        let calendar = hero_calendar(cy, cm, prev, next, cells, p).into_any_element();
        date_field = date_field.child(hero_date_popover(0, 210.0, calendar, 30, p));
    }
    let date_demo = hero_text_field(Some("Fecha de vencimiento".into()), false, None, None, date_field, p);

    div()
        .flex()
        .flex_col()
        .gap_token(Space::L)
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
                        .gap_token(Space::S)
                        .child(button("cb-pri", "Nueva factura", BtnVariant::Primary, BtnSize::Md, Some(IconName::Plus), None, false, false, p))
                        .child(button("cb-sec", "Secundario", BtnVariant::Secondary, BtnSize::Md, None, None, false, false, p))
                        .child(button("cb-ter", "Terciario", BtnVariant::Tertiary, BtnSize::Md, None, None, false, false, p))
                        .child(button("cb-out", "Contorno", BtnVariant::Outline, BtnSize::Md, None, None, false, false, p))
                        .child(button("cb-gho", "Fantasma", BtnVariant::Ghost, BtnSize::Md, None, None, false, false, p))
                        .child(button("cb-dan", "Eliminar", BtnVariant::Danger, BtnSize::Md, Some(IconName::TrashBin), None, false, false, p))
                        .child(button("cb-dsoft", "Anular", BtnVariant::DangerSoft, BtnSize::Md, None, None, false, false, p)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_token(Space::S)
                        .child(hero_button_ex("cs-sm", "Pequeño (32px)", BtnVariant::Primary, BtnSize::Sm, false, false, p))
                        .child(hero_button_ex("cs-md", "Mediano (36px)", BtnVariant::Primary, BtnSize::Md, false, false, p))
                        .child(hero_button_ex("cs-lg", "Grande (40px)", BtnVariant::Primary, BtnSize::Lg, false, false, p))
                        .child(icon_button("ci-plus", IconName::Plus, BtnVariant::Secondary, BtnSize::Md, p))
                        .child(close_button("ci-close", p))
                        .child(hero_button_ex("cs-pen", "Guardando…", BtnVariant::Primary, BtnSize::Md, false, true, p))
                        .child(hero_button_ex("cs-dis", "Desactivado", BtnVariant::Tertiary, BtnSize::Md, true, false, p))
                        .child(
                            toggle_button("ci-fav", Some(IconName::Star), Some(if app.catalog_toggle { "En favoritas" } else { "Favorita" }.into()), app.catalog_toggle, BtnSize::Md, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.catalog_toggle = !this.catalog_toggle;
                                    cx.notify();
                                })),
                        ),
                ),
            p,
        ))
        .child(widget(
            "SplitButton + Dropdown, Select + ListBox y DatePicker + Calendar (Fase P3)",
            Some("Todos los selectores interactivos nativos con despliegue animado".into()),
            None,
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_token(Space::Xl)
                .child(split)
                .child(select_demo)
                .child(date_demo)
                .child(button_group(
                    vec![
                        group_segment_left("bg-d", None, Some("Día".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                        schwarck_ui::button_group_separator(false, p).into_any_element(),
                        group_segment_button("bg-s", None, Some("Semana".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
                        schwarck_ui::button_group_separator(false, p).into_any_element(),
                        group_segment_right("bg-m", None, Some("Mes".into()), BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(),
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
                )),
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
        .gap_token(Space::L)
        .child(widget(
            "Switch HeroUI v3 (perilla 1.375:1, animación fluida e iconos interactivos)",
            Some("Toca cualquiera para ver el deslizamiento suave 120 FPS y el cambio de icono".into()),
            None,
            div()
                .flex()
                .flex_col()
                .gap_token(Space::L)
                .child(
                    switch_field(
                        "cat-sw-theme",
                        "Tema Oscuro AMOLED (#000000)",
                        Some("Alterna entre el tema Claro y Oscuro con iconos Luna / Sol en perilla y riel.".into()),
                        app.theme.is_dark(),
                        SwitchSize::Lg,
                        SwitchIcons::pair(IconName::Moon, IconName::Sun),
                        if app.last_toggled_switch == Some("cat-sw-theme") { app.switch_seq } else { 0 },
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.last_toggled_switch = Some("cat-sw-theme");
                        this.switch_seq += 1;
                        this.toggle_theme(w, cx);
                    })),
                )
                .child(
                    switch_field(
                        "cat-sw-check",
                        "Notificaciones silenciosas con Check / Xmark",
                        Some("Perilla exacta HeroUI v3 (40×20px, perilla 22×16px).".into()),
                        app.catalog_switch_a,
                        SwitchSize::Md,
                        SwitchIcons::check_xmark(),
                        if app.last_toggled_switch == Some("cat-sw-a") { app.switch_seq } else { 0 },
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.catalog_switch_a = !this.catalog_switch_a;
                        this.last_toggled_switch = Some("cat-sw-a");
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
                                .gap_token(Space::S)
                                .child(
                                    hero_switch(
                                        "cat-sw-sm",
                                        app.catalog_switch_b,
                                        SwitchSize::Sm,
                                        SwitchIcons::default(),
                                        false,
                                        if app.last_toggled_switch == Some("cat-sw-b") { app.switch_seq } else { 0 },
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.catalog_switch_b = !this.catalog_switch_b;
                                        this.last_toggled_switch = Some("cat-sw-b");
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
                                .gap_token(Space::S)
                                .child(hero_switch("cat-sw-dis", true, SwitchSize::Md, SwitchIcons::check_xmark(), true, 0, p))
                                .child(div().text_xs().text_color(p.muted).child("Desactivado")),
                        ),
                ),
            p,
        ))
        .child(
            div()
                .flex()
                .gap_token(Space::L)
                .child(
                    div().flex_1().child(widget(
                        "Checkbox y RadioGroup",
                        Some("Estados marcado, indeterminado, bloqueado y selección única".into()),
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
                                        hero_checkbox("cat-chk-1", "Facturable", Some("Incluye estas horas en la próxima factura.".into()), if app.catalog_check { CheckState::Checked } else { CheckState::Unchecked }, false, false, p)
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
                                    .child(hero_radio("cat-rad-0", "Pago Móvil", Some("En bolívares a tasa BCV.".into()), app.catalog_radio == 0, p).on_click(cx.listener(|this, _ev, _w, cx| { this.catalog_radio = 0; cx.notify(); })))
                                    .child(hero_radio("cat-rad-1", "Zelle", Some("En dólares USD.".into()), app.catalog_radio == 1, p).on_click(cx.listener(|this, _ev, _w, cx| { this.catalog_radio = 1; cx.notify(); })))
                                    .child(hero_radio("cat-rad-2", "Binance Pay", Some("En USDT instantáneo.".into()), app.catalog_radio == 2, p).on_click(cx.listener(|this, _ev, _w, cx| { this.catalog_radio = 2; cx.notify(); }))),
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
                            .child(
                                Stepper::new("cat-st", format!("${:.0}", app.catalog_stepper), p)
                                    .label("Precio unitario (USD)")
                                    .can_decrement(app.catalog_stepper > 0.0)
                                    .on_decrement(cb0(cx, |this, _w, cx| {
                                        this.catalog_stepper = (this.catalog_stepper - 25.0).max(0.0);
                                        cx.notify();
                                    }))
                                    .on_increment(cb0(cx, |this, _w, cx| {
                                        this.catalog_stepper += 25.0;
                                        cx.notify();
                                    })),
                            )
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
                                div().flex().items_center().gap_token(Space::S).children(brand_hex.into_iter().enumerate().map(|(i, hx)| {
                                    color_swatch(ElementId::Name(format!("sw-col-{i}").into()), color_from_hex(hx), 26.0, i == app.catalog_color_idx, p)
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

    let x_btns: Vec<AnyElement> = months
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let act = app.catalog_chart_focus == Some(i);
            div()
                .id(ElementId::Name(format!("cc-x-{i}").into()))
                .flex_1()
                .py(px(3.0))
                .rounded_token(Radius::Sm)
                .bg(if act { p.surface_tertiary } else { Palette::transparent() })
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_secondary))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.catalog_chart_focus = if this.catalog_chart_focus == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
                .text_center()
                .text_token(TextStyle::Micro)
                .text_color(if act { p.fg } else { p.muted })
                .child(lbl.clone())
                .into_any_element()
        })
        .collect();

    let donut_parts = vec![
        DonutPart { label: "Publicidad".into(), value: 610.0, color: None },
        DonutPart { label: "Software".into(), value: 420.0, color: None },
        DonutPart { label: "Equipos".into(), value: 280.0, color: None },
        DonutPart { label: "Servicios".into(), value: 190.0, color: None },
        DonutPart { label: "Transporte".into(), value: 90.0, color: None },
        DonutPart { label: "Comida".into(), value: 60.0, color: None },
    ];
    let folded = fold_parts(&donut_parts, 5, p);
    let d_total = 1650.0;
    let d_rows: Vec<AnyElement> = folded
        .iter()
        .enumerate()
        .map(|(i, (lbl, val, col))| {
            let pct = (*val / d_total * 100.0).round() as u32;
            let foc = app.catalog_donut_focus == Some(i);
            div()
                .id(ElementId::Name(format!("cd-leg-{i}").into()))
                .px(px(6.0))
                .py_token(Space::Xs)
                .rounded_token(Radius::Sm)
                .bg(if foc { p.surface_secondary } else { Palette::transparent() })
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_secondary))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.catalog_donut_focus = if this.catalog_donut_focus == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
                .flex()
                .items_center()
                .gap_token(Space::S)
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                .child(div().flex_1().text_xs().text_color(p.fg).child(lbl.clone()))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${val:.0}")))
                .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                .into_any_element()
        })
        .collect();

    // Demo DataGrid Pro interactivo
    let sample_rows = [
        ("d1", "FAC-2026-0041", "Café Aroma", "paid", "$4,200"),
        ("d2", "FAC-2026-0042", "Lion Fitness", "pending", "$2,400"),
        ("d3", "FAC-2026-0043", "PatrykBioHacker", "overdue", "$780"),
    ];
    let demo_n = sample_rows.len();
    let grid_demo = data_grid_shell(
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_token(Space::S)
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("DataGrid Pro interactivo"))
                        .child(soft_chip(format!("{} marcadas", app.catalog_grid_selected.len()), Tone::Accent, p)),
                )
                .child(div().text_xs().text_color(p.muted).child("Marca filas para ver selección múltiple."))
                .into_any_element(),
        ),
        vec![
            div().w(px(32.0)).into_any_element(),
            grid_col_header("cg-h1", "Factura", Some(140.0), false, None, p).into_any_element(),
            grid_col_header("cg-h2", "Cliente", None, false, None, p).into_any_element(),
            grid_col_header("cg-h3", "Estado", Some(110.0), false, None, p).into_any_element(),
            grid_col_header("cg-h4", "Total", Some(90.0), true, None, p).into_any_element(),
        ],
        sample_rows
            .into_iter()
            .enumerate()
            .map(|(ri, (id, num, client, st, amt))| {
                let sel = app.catalog_grid_selected.contains(id);
                let sid = id.to_string();
                data_grid_row_at(
                    ri,
                    demo_n,
                    ElementId::Name(format!("cg-r-{id}").into()),
                    sel,
                    vec![
                        div()
                            .w(px(32.0))
                            .flex()
                            .justify_center()
                            .child(
                                hero_checkbox(ElementId::Name(format!("cg-c-{id}").into()), "", None, if sel { CheckState::Checked } else { CheckState::Unchecked }, false, false, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        if !this.catalog_grid_selected.remove(&sid) {
                                            this.catalog_grid_selected.insert(sid.clone());
                                        }
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                        div().w(px(140.0)).text_xs().font_weight(FontWeight::MEDIUM).child(num).into_any_element(),
                        div().flex_1().text_xs().child(client).into_any_element(),
                        div().w(px(110.0)).child(status_chip(st, p)).into_any_element(),
                        div().w(px(90.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).child(amt).into_any_element(),
                    ],
                    p,
                )
                .into_any_element()
            })
            .collect(),
        p,
    );

    div()
        .flex()
        .flex_col()
        .gap_token(Space::L)
        .child(kpi_group_widget(
            "KpiGroup con TrendChip y Sparklines vectoriales de línea",
            Some("Curvas suaves 2 px con área degradada y punto terminal".into()),
            None,
            vec![
                KpiSpec { label: "Cobrado", value: "$6,200".into(), sub: "vs. nov".into(), tone: None, delta: Some((0.292, true)), spark: inc.clone(), spark_color: Some(p.chart_in) },
                KpiSpec { label: "Gastado", value: "$2,700".into(), sub: "vs. nov".into(), tone: None, delta: Some((0.149, false)), spark: out.clone(), spark_color: Some(p.chart_out) },
                KpiSpec { label: "Beneficio", value: "$3,500".into(), sub: "Cobrado − Gastado".into(), tone: Some(Tone::Success), delta: Some((0.428, true)), spark: net.clone(), spark_color: Some(p.success) },
                KpiSpec { label: "Por cobrar", value: "$1,450".into(), sub: "2 facturas abiertas".into(), tone: Some(Tone::Accent), delta: None, spark: vec![1900.0, 2200.0, 1800.0, 1650.0, 1500.0, 1450.0], spark_color: Some(p.accent) },
            ],
            p,
        ))
        .child(
            div()
                .flex()
                .gap_token(Space::L)
                .child(
                    div().flex_1().child(widget(
                        "ComposedChart interactivo (toca un mes para ver el globo)",
                        Some("Barras + Área + Línea en un solo eje y modo tabla".into()),
                        Some(
                            hero_button("cat-chart-tbl", if app.catalog_chart_table { "Ver el gráfico" } else { "Ver como tabla" }, BtnVariant::Ghost, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.catalog_chart_table = !this.catalog_chart_table;
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ),
                        composed_chart_interactive(
                            months.clone(),
                            vec![
                                ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Bar, color: p.chart_in, values: inc.clone() },
                                ChartSeries { name: "Gastado".into(), kind: SeriesKind::Bar, color: p.chart_out, values: out },
                                ChartSeries { name: "Beneficio".into(), kind: SeriesKind::Area, color: p.fg, values: net },
                            ],
                            200.0,
                            app.catalog_chart_table,
                            app.catalog_chart_focus,
                            x_btns,
                            p,
                        ),
                        p,
                    )),
                )
                .child(
                    div().w(px(410.0)).child(widget(
                        "DonutChart interactivo (toca una categoría)",
                        Some("Engrosa el arco activo y muestra detalle en el centro".into()),
                        None,
                        donut_chart_interactive(&donut_parts, "Gastado", "$1,650", 148.0, app.catalog_donut_focus, d_rows, p),
                        p,
                    )),
                ),
        )
        .child(grid_demo)
        .child(
            div()
                .flex()
                .gap_token(Space::L)
                .child(
                    div().flex_1().child(widget(
                        "Tendencia pura (Area + Line Chart)",
                        Some("Evolución de ingresos, gastos o mercado".into()),
                        Some(trend_chip(0.245, true, Some("este semestre"), p).into_any_element()),
                        composed_chart_interactive(
                            months,
                            vec![ChartSeries { name: "Ingresos".into(), kind: SeriesKind::Area, color: p.chart_in, values: inc }],
                            160.0,
                            false,
                            app.catalog_chart_focus,
                            vec![],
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
                        .gap_token(Space::L)
                        .child(div().flex_1().child(hero_timeline(
                            &[
                                TimelineEvent { icon: IconName::FileText, tone: Tone::Default, title: "FAC-2026-0041 creada".into(), description: Some("Desde COT-2026-0017".into()), trailing: "09:12".into() },
                                TimelineEvent { icon: IconName::PaperPlane, tone: Tone::Accent, title: "Enviada a Café Aroma".into(), description: Some("Enlace /documento/#token activo".into()), trailing: "09:34".into() },
                                TimelineEvent { icon: IconName::CircleCheck, tone: Tone::Success, title: "Pago recibido ($1,250)".into(), description: Some("Zelle conciliado".into()), trailing: "16:42".into() },
                            ],
                            p,
                        )))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .gap(px(10.0))
                                .child(kanban_column("Por hacer", 1, IconName::CircleDashed, Tone::Default, vec![kanban_card(p).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Pasarela Pago Móvil")).child(soft_chip("Alta", Tone::Danger, p)).into_any_element()], p))
                                .child(kanban_column("En curso", 1, IconName::CirclePlay, Tone::Accent, vec![kanban_card(p).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Gráficos vectoriales GPU")).child(soft_chip("Rust", Tone::Accent, p)).into_any_element()], p)),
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
        .gap_token(Space::L)
        .child(widget(
            "Capas HeroUI v3: Drawer lateral y AlertDialog destructivo (Fase P3)",
            Some("Prueba en vivo el panel deslizable derecho y la confirmación de borrado".into()),
            None,
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.0))
                .child(
                    hero_button_icon("cat-open-drawer", IconName::LayoutColumns, "Abrir Drawer lateral (ficha)", BtnVariant::Secondary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.open_drawer(DrawerTarget::CatalogDemo, cx))),
                )
                .child(
                    hero_button_icon("cat-open-alertdlg", IconName::TrashBin, "Abrir AlertDialog destructivo", BtnVariant::Danger, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.request_delete(
                                ConfirmDelete {
                                    table: "__demo__",
                                    ids: vec![],
                                    heading: "¿Borrar a Café Aroma?".into(),
                                    message: "Esta es una demostración del AlertDialog HeroUI v3: no se borrará ningún dato real.".into(),
                                    close_editor: false,
                                },
                                cx,
                            );
                        })),
                ),
            p,
        ))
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
                        .gap_token(Space::S)
                        .child(status_chip("paid", p))
                        .child(status_chip("partial", p))
                        .child(status_chip("pending", p))
                        .child(status_chip("overdue", p))
                        .child(status_chip("proposal", p))
                        .child(hero_chip("Primario", Tone::Accent, ChipVariant::Primary, None, false, p))
                        .child(hero_chip("Con icono", Tone::Success, ChipVariant::Soft, Some(IconName::ShieldCheck), false, p))
                        .child(badge_anchor(icon_button("cat-bdg-bell", IconName::Bell, BtnVariant::Tertiary, BtnSize::Md, p).into_any_element(), Some("3".into()), Tone::Danger, p))
                        .child(avatar_group(&["Schwarck Studio", "Elena Rojas", "Carlos Mendoza", "Laura Díaz", "Luis Pérez"], 3, p))
                        .child(person_avatar("Café Aroma", p)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .child(div().flex_1().child(hero_card(CardVariant::Default, p).child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Default")).child(div().text_xs().text_color(p.muted).child("Superficie principal"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Secondary, p).child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Secondary")).child(div().text_xs().text_color(p.muted).child("Contenedor suave"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Tertiary, p).child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Tertiary")).child(div().text_xs().text_color(p.muted).child("Tarjeta anidada"))))
                        .child(div().flex_1().child(hero_card(CardVariant::Transparent, p).child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Transparent")).child(div().text_xs().text_color(p.muted).child("Solo contorno")))),
                ),
            p,
        ))
        .child(
            div()
                .flex()
                .gap_token(Space::L)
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
                                    .gap_token(Space::M)
                                    .pt_token(Space::Xs)
                                    .child(skeleton_box("sk-av", 38.0, 38.0, 19.0, p))
                                    .child(div().flex().flex_col().gap(px(6.0)).child(skeleton_box("sk-l1", 130.0, 10.0, 5.0, p)).child(skeleton_box("sk-l2", 220.0, 10.0, 5.0, p))),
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
                                    .rounded_token(Radius::Card)
                                    .border_1()
                                    .border_color(p.border)
                                    .overflow_hidden()
                                    .children(faq.into_iter().enumerate().map(|(i, (ico, title, body))| {
                                        let open = app.catalog_accordion == Some(i);
                                        accordion_item(ElementId::Name(format!("cat-acc-{i}").into()), Some(ico), title, body, open, i < 2, p)
                                            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                                                this.catalog_accordion = if this.catalog_accordion == Some(i) { None } else { Some(i) };
                                                cx.notify();
                                            }))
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
                                        hero_button(ElementId::Name(format!("pg-{pg}").into()), pg.to_string(), if active { BtnVariant::Primary } else { BtnVariant::Ghost }, p)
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
                            .child(empty_state(IconName::Sparkles, "Sin registros demo", "Icono vectorial limpio con acción directa, igual que /admin/negocio/.", None, p)),
                        p,
                    )),
                ),
        )
}

/// Ficha interactiva de todos los componentes cerrados creados en Fase 2 (`PLAN_UX_COMPONENTES.md`):
/// `Toolbar`, `SearchField`, `Card`, `Stat`, `Segmented`, `Tabs`, `Stepper`, `StatusPill`,
/// `SplitButton`, `MenuButton`, `CopyButton`, `Menu` + `MenuState`, `Toast` y `ScrollArea`.
fn render_tab_kit_base(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    const DEMO_STATUSES: [StatusOption; 4] = [
        StatusOption::new("draft", "Borrador", Tone::Default),
        StatusOption::new("active", "En curso", Tone::Accent),
        StatusOption::new("review", "Revisión", Tone::Warning),
        StatusOption::new("done", "Completada", Tone::Success),
    ];
    let cur_status = match app.catalog_radio {
        0 => "draft",
        1 => "active",
        2 => "review",
        _ => "done",
    };

    let demo_seg = Segmented::new(
        &app.tabs_reg,
        "cat-kit-seg",
        vec![
            SegmentedItem::new("all", "Todos"),
            SegmentedItem::new("open", "Activos").icon(IconName::CircleCheck),
            SegmentedItem::new("done", "Cerrados"),
        ],
        match app.catalog_currency {
            "EUR" => "open",
            "USDT" => "done",
            _ => "all",
        },
        p,
    )
    .on_pick(cb1(cx, |this, k, _w, cx| {
        this.catalog_currency = match k {
            "open" => "EUR",
            "done" => "USDT",
            _ => "USD",
        };
        cx.notify();
    }));

    let demo_filter = MenuButton::filter("cat-kit-flt", IconName::Funnel, "Estado", true, 2, p)
        .open(app.menu.is_open("cat:flt"), app.menu.seq())
        .heading("Filtrar por estado")
        .items(vec![
            MenuItem::new("active", "En curso").dot_tone(Tone::Accent).selected(true),
            MenuItem::new("review", "En revisión").dot_tone(Tone::Warning).selected(true),
            MenuItem::new("done", "Hechas").dot_tone(Tone::Success),
        ])
        .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:flt", cx)))
        .on_pick(cb_str(cx, |this, k, _w, cx| {
            this.menu.close();
            this.push_toast(format!("Filtro elegido: {k}"), Tone::Accent, cx);
        }));

    let demo_edge_menu = MenuButton::new("cat-kit-edge", "Menú borde", p)
        .icon(IconName::EllipsisVertical)
        .variant(BtnVariant::Secondary)
        .size(ControlSize::Sm)
        .open(app.menu.is_open("cat:edge"), app.menu.seq())
        .heading("Prueba de bordes")
        .placement(MenuPlacement::BelowEnd)
        .items(vec![
            MenuItem::new("dup", "Duplicar elemento").icon(IconName::Copy).description("Conserva el tamaño y las etiquetas"),
            MenuItem::new("open", "Abrir en nueva vista").icon(IconName::ArrowUpRightFromSquare),
            MenuItem::new("rm", "Eliminar").icon(IconName::TrashBin).danger(true).divider_before(true),
        ])
        .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:edge", cx)))
        .on_pick(cb_str(cx, |this, k, _w, cx| {
            this.menu.close();
            this.push_toast(format!("Menú borde: {k}"), Tone::Default, cx);
        }));

    let toolbar_card = Card::new(p)
        .header(
            "Toolbar + Segmented + MenuButton + SearchField (Sm 240 px / Md 320 px)",
            Some("Una sola fila a 1280 px que baja a dos al estrechar la ventana; los menús del borde derecho se ajustan sin cortarse.".into()),
            None,
        )
        .child(
            Toolbar::new("cat-demo-toolbar")
                .left(demo_seg)
                .filter(demo_filter)
                .search(search_field(app, "cat-kit-q-sm", SearchWidth::Sm, p, cx))
                .action(demo_edge_menu),
        )
        .child(search_field(app, "cat-kit-q-md", SearchWidth::Md, p, cx));

    let status_pill = StatusPill::new("cat-kit-st", cur_status, &DEMO_STATUSES, p)
        .placement(MenuPlacement::BelowStart)
        .open(app.menu.is_open("cat:status"), app.menu.seq())
        .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:status", cx)))
        .on_pick(cb1(cx, |this, k, _w, cx| {
            this.menu.close();
            this.catalog_radio = match k {
                "draft" => 0,
                "active" => 1,
                "review" => 2,
                _ => 3,
            };
            this.push_toast(format!("Estado cambiado a {k}"), Tone::Success, cx);
        }));

    let split_btn = SplitButton::new("cat-kit-split", "Crear factura", p)
        .icon(IconName::Plus)
        .variant(BtnVariant::Primary)
        .size(ControlSize::Md)
        .placement(MenuPlacement::BelowStart)
        .open(app.menu.is_open("cat:split"), app.menu.seq())
        .menu_heading("Otros documentos")
        .menu_items(vec![
            MenuItem::new("quote", "Nueva cotización").icon(IconName::FileText).description("Con validez configurable"),
            MenuItem::new("proposal", "Nueva propuesta").icon(IconName::Sparkles).description("Plantillas del estudio"),
            MenuItem::new("void", "Anular borrador").icon(IconName::TrashBin).danger(true).divider_before(true),
        ])
        .on_primary(cb0(cx, |this, _w, cx| this.push_toast("SplitButton: acción principal", Tone::Accent, cx)))
        .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:split", cx)))
        .on_pick(cb_str(cx, |this, k, _w, cx| {
            this.menu.close();
            this.push_toast(format!("SplitButton opción: {k}"), Tone::Accent, cx);
        }));

    let copy_btn = CopyButton::new(
        "cat-kit-copy",
        "Copiar",
        vec![
            CopyOption::new("week", "Resumen de esta semana", "Horas facturables del lunes a hoy"),
            CopyOption::new("month", "Cierre del mes", "Facturado, cobrado y pendiente"),
        ],
        p,
    )
    .open(app.menu.is_open("cat:copy"), app.menu.seq())
    .on_toggle(cb0(cx, |this, _w, cx| this.toggle_menu("cat:copy", cx)))
    .on_copy(cb1(cx, |this, k, _w, cx| {
        this.menu.close();
        this.push_toast(format!("Copiado ({k}) al portapapeles"), Tone::Success, cx);
    }));

    let actions_card = Card::new(p)
        .header(
            "StatusPill, SplitButton, CopyButton y Stepper (MenuState único)",
            Some("Abrir cualquiera cierra el anterior automáticamente; Stepper nunca se estira.".into()),
            None,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_token(Space::M)
                .child(status_pill)
                .child(split_btn)
                .child(copy_btn),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_end()
                .gap_token(Space::L)
                .child(
                    Stepper::new("cat-kit-step-md", format!("{:.0}", app.catalog_stepper), p)
                        .label("Días de validez (Md)")
                        .suffix("días")
                        .can_decrement(app.catalog_stepper > 0.0)
                        .on_decrement(cb0(cx, |this, _w, cx| {
                            this.catalog_stepper = (this.catalog_stepper - 5.0).max(0.0);
                            cx.notify();
                        }))
                        .on_increment(cb0(cx, |this, _w, cx| {
                            this.catalog_stepper += 5.0;
                            cx.notify();
                        })),
                )
                .child(
                    Stepper::new("cat-kit-step-dis", "15", p)
                        .label("Deshabilitado")
                        .size(ControlSize::Sm)
                        .disabled(true),
                ),
        );

    let stats_card = Card::new(p)
        .header(
            "Stat (Sm, Md, Lg) y Card (Default, Secondary, Outline)",
            Some("Todas las tarjetas de una fila igualan su alto sin dejar huecos negros.".into()),
            None,
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(3)
                .gap_token(Space::M)
                .child(
                    Stat::new("Mini (Sm)", "$4.820", p)
                        .size(StatSize::Sm)
                        .hint("Ponderado en embudo")
                        .tone(Tone::Accent),
                )
                .child(
                    Stat::new("Estándar (Md)", "38 h 20 m", p)
                        .size(StatSize::Md)
                        .icon(IconName::Clock)
                        .trend(0.142, true)
                        .hint("vs. semana anterior"),
                )
                .child(
                    Stat::new("Interactivo (clic)", "$12.400", p)
                        .size(StatSize::Md)
                        .tone(Tone::Success)
                        .hint("Toca para probar la onda")
                        .on_click("cat-kit-stat-click", cb0(cx, |this, _w, cx| {
                            this.push_toast("Stat pulsado con onda HeroUI", Tone::Success, cx);
                        })),
                ),
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(3)
                .gap_token(Space::M)
                .child(Card::new(p).variant(CardSurface::Default).padding(Space::M).fill_height().header("Card Default", Some("Superficie principal".into()), None))
                .child(Card::new(p).variant(CardSurface::Secondary).padding(Space::M).fill_height().header("Card Secondary", Some("Superficie anidada".into()), None))
                .child(Card::new(p).variant(CardSurface::Outline).padding(Space::M).fill_height().header("Card Outline", Some("Borde sutil sin sombra".into()), None)),
        );

    let scroll_v = ScrollArea::vertical("cat-kit-scroll-v", p.surface_secondary)
        .max_height(px(124.0))
        .radius(Radius::Card)
        .gap(Space::Xs)
        .children((1..=8).map(|i| {
            div()
                .w_full()
                .px_token(Space::M)
                .py_token(Space::S)
                .rounded_token(Radius::Control)
                .bg(p.surface)
                .text_xs()
                .text_color(p.fg)
                .child(format!("Elemento desplazable #{i} — mueve la rueda para ver la sombra arriba y abajo"))
        }));

    let scroll_h = ScrollArea::horizontal("cat-kit-scroll-h", p.surface_secondary)
        .shadow_depth(48.0)
        .gap(Space::S)
        .children((1..=10).map(|i| {
            div()
                .flex_none()
                .w(px(140.0))
                .p_token(Space::M)
                .rounded_token(Radius::Card)
                .bg(p.surface)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(format!("Columna #{i}"))
        }));

    let toast_and_scroll = Card::new(p)
        .header(
            "Toast HeroUI v3 y ScrollArea (con sombra siempre)",
            Some("La pista de progreso queda dentro de la tarjeta y todo contenedor con scroll pinta sombra.".into()),
            None,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_token(Space::M)
                .child(
                    Toast::new(9001, "Factura FAC-2026-0041 copiada", p)
                        .tone(Tone::Success)
                        .body("Enlace público listo para enviar por WhatsApp"),
                )
                .child(
                    hero_button("cat-kit-t-ok", "Lanzar Éxito", BtnVariant::Soft(Tone::Success), p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.push_toast("Guardado sin errores", Tone::Success, cx))),
                )
                .child(
                    hero_button("cat-kit-t-warn", "Lanzar Aviso", BtnVariant::Soft(Tone::Warning), p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.push_toast("Hay 2 facturas próximas a vencer", Tone::Warning, cx))),
                )
                .child(
                    hero_button("cat-kit-t-err", "Lanzar Error", BtnVariant::DangerSoft, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.push_toast("No se pudo conectar con el servidor", Tone::Danger, cx))),
                ),
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(2)
                .gap_token(Space::M)
                .child(Card::new(p).variant(CardSurface::Secondary).padding(Space::M).child(scroll_v))
                .child(Card::new(p).variant(CardSurface::Secondary).padding(Space::M).child(scroll_h)),
        );

    let list_demo_card = Card::new(p)
        .header(
            "ListView (tabla cerrada con grupos, sombra lateral y StatusPill)",
            Some("Usado en Leads, Propuestas, Cotizaciones, Facturas, Clientes, Gastos, Cobros y Tareas.".into()),
            None,
        )
        .child(
            ListView::new("cat-kit-lv", p)
                .min_width(540.0)
                .headers(vec![
                    list_plain_header("Concepto", None, false, p),
                    list_plain_header("Estado", Some(148.0), false, p),
                    list_plain_header("Importe", Some(120.0), true, p),
                ])
                .group(
                    "Diciembre 2026",
                    Some("2 elementos".into()),
                    Some("$1.850".into()),
                    12.0,
                    vec![
                        data_grid_row_at(
                            0,
                            2,
                            "cat-kit-lv-r0",
                            false,
                            vec![
                                div().flex_1().min_w(px(0.0)).px(px(14.0)).truncate().text_color(p.fg).child("Propuesta rediseño web").into_any_element(),
                                div().w(px(148.0)).flex_none().px(px(14.0)).child(StatusPill::read_only("cat-lv-s0", "Enviada", Tone::Accent, p)).into_any_element(),
                                div().w(px(120.0)).flex_none().px(px(14.0)).flex().justify_end().text_color(p.fg).child("$1.200").into_any_element(),
                            ],
                            p,
                        )
                        .into_any_element(),
                        data_grid_row_at(
                            1,
                            2,
                            "cat-kit-lv-r1",
                            false,
                            vec![
                                div().flex_1().min_w(px(0.0)).px(px(14.0)).truncate().text_color(p.fg).child("Mantenimiento mensual").into_any_element(),
                                div().w(px(148.0)).flex_none().px(px(14.0)).child(StatusPill::read_only("cat-lv-s1", "Aceptada", Tone::Success, p)).into_any_element(),
                                div().w(px(120.0)).flex_none().px(px(14.0)).flex().justify_end().text_color(p.fg).child("$650").into_any_element(),
                            ],
                            p,
                        )
                        .into_any_element(),
                    ],
                ),
        );

    let kanban_demo_card = Card::new(p)
        .header(
            "Kanban + KanbanColumn + KanbanCard (tablero único con sombra y StatusPill)",
            Some("Mismo motor visual en Tareas, Leads (Embudo) y Marketing (Tablero).".into()),
            None,
        )
        .child(
            Kanban::new("cat-kit-kb", p).columns(vec![
                KanbanColumn::new("cat-kb-c0", "Por hacer", 1, IconName::CircleDashed, Tone::Default, p)
                    .width(240.0)
                    .cards(vec![
                        KanbanCard::new("cat-kb-1", "Revisar propuesta", p)
                            .subtitle("WEB-04 · Rediseño")
                            .status(StatusPill::read_only("cat-kb-s1", "Por hacer", Tone::Default, p))
                            .into_any_element(),
                    ])
                    .into_any_element(),
                KanbanColumn::new("cat-kb-c1", "En curso", 1, IconName::CirclePlay, Tone::Accent, p)
                    .width(240.0)
                    .cards(vec![
                        KanbanCard::new("cat-kb-2", "Publicar landing", p)
                            .subtitle("WEB-07 · 60 % checklist")
                            .progress(Some(0.6))
                            .status(StatusPill::read_only("cat-kb-s2", "En curso", Tone::Accent, p))
                            .into_any_element(),
                    ])
                    .into_any_element(),
                KanbanColumn::new("cat-kb-c2", "Hecho", 0, IconName::CircleCheck, Tone::Success, p)
                    .width(240.0)
                    .into_any_element(),
            ]),
        );

    let widgets_demo_card = Card::new(p)
        .header(
            "WidgetFrame + Density (motor único de widgets para Inicio, Marketing y Portal)",
            Some("Admite los 5 tamaños (XS..XL), tres densidades (Compact, Regular, Expanded) y siempre iguala el alto de su vecino.".into()),
            None,
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(3)
                .gap_token(Space::M)
                .child(
                    WidgetFrame::new(
                        "Resumen (XS)",
                        WidgetSize::Xs,
                        Stat::new("Beneficio", "$2.480", p).size(StatSize::Sm).hint(format!("{:?}", Density::from_size("xs"))),
                        p,
                    )
                    .description("Densidad Compact"),
                )
                .child(
                    WidgetFrame::new(
                        "Entradas (M)",
                        WidgetSize::M,
                        Stat::new("Entradas", "$4.120", p).size(StatSize::Sm).hint("6 meses · tendencia +14%"),
                        p,
                    )
                    .description("Densidad Regular"),
                )
                .child(
                    WidgetFrame::new(
                        "Actividad (XL)",
                        WidgetSize::Xl,
                        Stat::new("Cobros y entregas", "12 eventos", p).size(StatSize::Sm).hint("Detalle ampliado · iguala alto con vecinos"),
                        p,
                    )
                    .description("Densidad Expanded"),
                ),
        );

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::L)
        .child(toolbar_card)
        .child(actions_card)
        .child(stats_card)
        .child(list_demo_card)
        .child(kanban_demo_card)
        .child(widgets_demo_card)
        .child(toast_and_scroll)
}
