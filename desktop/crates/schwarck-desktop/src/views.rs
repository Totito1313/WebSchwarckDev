//! Todas las pantallas de `/admin/negocio/` con paridad HeroUI v3 + Pro:
//! - `Inicio`: tablero Bento personalizable de 12 columnas con los **15 widgets oficiales** de
//!   `src/ui/negocio/home/widgets.jsx`, Drag-and-Drop nativo GPUI (`on_drag` / `drag_over` / `on_drop`),
//!   lienzo de matriz de puntos (`dot-grid`) y huecos punteados en modo «Personalizar», barra de edición
//!   flotante compacta que nunca se desborda, interacciones `hover` reales en gráficos y tarjetas, y
//!   `Accesos directos` con `ShortcutPicker` configurable en SQLite.
//! - `Clientes`, `Documentos`, `Gastos`: `DataGrid` ordenable + selección múltiple con `ActionBar` flotante.
//! - `Clientes` y `Leads`: fichas en `Drawer` lateral derecho deslizante.
//! - Eliminaciones protegidas por `AlertDialog` destructivo HeroUI v3.

use crate::{
    ConfirmDelete, HomeBulkKind, HomeContextMenu, ModalKind, SchwarckApp, Section,
};
use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, Timelike};
use gpui::{
    AnyElement, AppContext, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
    div, hsla, px,
};
use gpui::prelude::FluentBuilder;
use gpui_component::input::{Input, Textarea};
use schwarck_core::models::{DocRecord, HomeWidgetSlot, money, today_iso};
use schwarck_core::work::duration_text;
use schwarck_ui::{Pressable, Tip, ScrollAxis, scroll_shadow, 
    CardVariant, hero_card,
    BtnSize, BtnVariant, ChartSeries, CheckState, ChipVariant, DonutLayout, DonutPart, IconName, KpiSpec,
    Palette, SeriesKind, SortDir, SwitchIcons, SwitchSize, TabsVariant, TimelineEvent, Tone,
    animate_live_dot, animate_widget_expand_contract, button_group,
    button_group_separator, combobox_item, combobox_popover, combobox_trigger,
    composed_chart_smooth, context_menu_popover, context_menu_popover_flip, data_grid_filter_button, data_grid_row_at, data_grid_shell,
    donut_chart_pro, dot_grid_backdrop, dropdown_check_item, dropdown_item, dropdown_section_header, empty_state, fold_parts, funnel_stage_row, hero_meter_sm,
    grid_col_header, group_segment_left, group_segment_right, hero_alert, hero_button,
    hero_button_icon, hero_button_md, hero_checkbox, hero_chip, hero_timeline_row, icon, icon_button,
    kanban_column_pro, kpi_cell, kpi_cell_sized, kpi_group_cols, kpi_group_interactive,
    milestone_progress_bar, mini_proportion_bar, page_header, person_avatar,
    hero_search_field, search_clear_button, separator_h, sw_figure, sliding_tabs, soft_chip, switch_field, tab_item,
    toggle_button_group, toggle_group_item_compact, widget_more_link, widget_pro,
};
use std::cell::Cell;
use std::collections::BTreeMap;

pub struct WidgetMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub icon: IconName,
    pub sizes: &'static [&'static str],
    pub default_size: &'static str,
}

/// Catálogo completo de los **15 widgets oficiales** de `src/ui/negocio/home/widgets.jsx`.
pub const HOME_WIDGETS_CATALOG: &[WidgetMeta] = &[
    WidgetMeta { id: "kpis", title: "Cifras", desc: "Cobrado, gastado, beneficio y por cobrar, con su tendencia.", icon: IconName::ChartColumn, sizes: &["s", "m", "l", "xl"], default_size: "xl" },
    WidgetMeta { id: "cashflow", title: "Entradas y salidas", desc: "Los últimos 12 meses, con el beneficio encima.", icon: IconName::ChartColumn, sizes: &["s", "m", "l", "xl"], default_size: "l" },
    WidgetMeta { id: "categories", title: "En qué se fue", desc: "Los gastos del periodo por categoría.", icon: IconName::Wallet, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "shortcuts", title: "Accesos directos", desc: "Crear o ir a lo que más usas, con un toque.", icon: IconName::Thunderbolt, sizes: &["s", "m", "l", "xl"], default_size: "s" },
    WidgetMeta { id: "tasks", title: "Mis tareas", desc: "Las que están en curso y las que vencen esta semana.", icon: IconName::ListCheck, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "timer", title: "Temporizador", desc: "Las horas de hoy y arrancar con una tarea en curso.", icon: IconName::Clock, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "week", title: "Horas de la semana", desc: "Cada día, facturables y no facturables.", icon: IconName::Clock, sizes: &["s", "m", "l", "xl"], default_size: "m" },
    WidgetMeta { id: "followups", title: "Para hoy", desc: "Los seguimientos de leads que tocan.", icon: IconName::Bell, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "monthend", title: "Cómo cierra el mes", desc: "Lo que te queda hoy y lo que quedaría si cobras lo que vence y pagas los gastos fijos.", icon: IconName::Calendar, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "receivable", title: "Por cobrar", desc: "Las facturas con saldo, de la que vence antes.", icon: IconName::CircleDollar, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "pipeline", title: "Embudo", desc: "Cuántos leads hay en cada paso y cuánto hay en juego.", icon: IconName::Funnel, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "projects", title: "Proyectos en curso", desc: "Su avance, sus horas y lo que falta por cobrar.", icon: IconName::Folder, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "upcoming", title: "Próximos días", desc: "Vencimientos, tareas, seguimientos y publicaciones de las próximas dos semanas.", icon: IconName::Calendar, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "docs", title: "Documentos recientes", desc: "Lo último que tocaste en facturas, cotizaciones y propuestas.", icon: IconName::SquareArticle, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "notes", title: "Notas", desc: "Una libreta rápida que se guarda sola.", icon: IconName::BookOpen, sizes: &["xs", "s", "m", "l"], default_size: "s" },
    WidgetMeta { id: "activity", title: "Lo último que pasó", desc: "Cobros, firmas, documentos, gastos y clientes nuevos.", icon: IconName::LayoutHeaderCellsLarge, sizes: &["s", "m", "l"], default_size: "s" },
    WidgetMeta { id: "chat", title: "Conversaciones", desc: "Los hilos de tus clientes en el portal y lo que falta por leer.", icon: IconName::Comment, sizes: &["xs", "s", "m"], default_size: "s" },
    WidgetMeta { id: "mk_week", title: "Marketing esta semana", desc: "Lo que sale en los próximos siete días y lo que espera aprobación.", icon: IconName::Megaphone, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "campaigns", title: "Campañas en marcha", desc: "Su avance en publicaciones y en leads.", icon: IconName::Flag, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "portal", title: "Portal de clientes", desc: "Portales activos, lo que te enviaron y las peticiones.", icon: IconName::Smartphone, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "claude", title: "Claude", desc: "Si Claude está conectado y lo que cargó este mes.", icon: IconName::Sparkles, sizes: &["xs", "s"], default_size: "s" },
    WidgetMeta { id: "spaces", title: "Espacios", desc: "Cada espacio con sus tareas abiertas y sus horas del mes.", icon: IconName::Folder, sizes: &["m", "l"], default_size: "m" },
    WidgetMeta { id: "backup", title: "Copia de seguridad", desc: "Cuándo fue la última y hacer otra con un toque.", icon: IconName::ShieldCheck, sizes: &["xs", "s"], default_size: "s" },
    WidgetMeta { id: "health", title: "Conexiones", desc: "Supabase, la web y Claude: si responden y cuánto tardan.", icon: IconName::CloudCheck, sizes: &["xs", "s", "m"], default_size: "s" },
];

pub struct ShortcutMeta {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: IconName,
    pub is_link: bool,
}

/// Los **20 accesos directos** exactos de `src/ui/negocio/home/widgets.jsx:SHORTCUTS`.
pub const HOME_SHORTCUTS_CATALOG: &[ShortcutMeta] = &[
    ShortcutMeta { id: "factura", label: "Nueva factura", icon: IconName::Receipt, is_link: false },
    ShortcutMeta { id: "cotizacion", label: "Nueva cotización", icon: IconName::FileText, is_link: false },
    ShortcutMeta { id: "propuesta", label: "Nueva propuesta", icon: IconName::PaperPlane, is_link: false },
    ShortcutMeta { id: "lead", label: "Nuevo lead", icon: IconName::Funnel, is_link: false },
    ShortcutMeta { id: "cliente", label: "Nuevo cliente", icon: IconName::Persons, is_link: false },
    ShortcutMeta { id: "servicio", label: "Nuevo servicio", icon: IconName::Box, is_link: false },
    ShortcutMeta { id: "proyecto", label: "Nuevo proyecto", icon: IconName::Folder, is_link: false },
    ShortcutMeta { id: "tarea", label: "Nueva tarea", icon: IconName::ListCheck, is_link: false },
    ShortcutMeta { id: "horas", label: "Registrar horas", icon: IconName::Clock, is_link: false },
    ShortcutMeta { id: "pagina", label: "Nueva página", icon: IconName::SquareArticle, is_link: false },
    ShortcutMeta { id: "gasto", label: "Nuevo gasto", icon: IconName::Wallet, is_link: false },
    ShortcutMeta { id: "publicacion", label: "Nueva campaña", icon: IconName::Megaphone, is_link: false },
    ShortcutMeta { id: "go:cobros", label: "Cobros", icon: IconName::CircleDollar, is_link: true },
    ShortcutMeta { id: "go:facturas", label: "Facturas", icon: IconName::Receipt, is_link: true },
    ShortcutMeta { id: "go:tareas", label: "Tareas", icon: IconName::ListCheck, is_link: true },
    ShortcutMeta { id: "go:horas", label: "Horas", icon: IconName::Clock, is_link: true },
    ShortcutMeta { id: "go:leads", label: "Leads", icon: IconName::Funnel, is_link: true },
    ShortcutMeta { id: "go:marketing", label: "Marketing", icon: IconName::Megaphone, is_link: true },
    ShortcutMeta { id: "go:paginas", label: "Páginas", icon: IconName::SquareArticle, is_link: true },
    ShortcutMeta { id: "go:portal", label: "Portal", icon: IconName::Globe, is_link: true },
];

#[derive(Clone)]
struct DraggedHomeWidget {
    id: String,
    title: SharedString,
    icon: IconName,
}

struct WidgetDragPreview {
    title: SharedString,
    icon: IconName,
    p: Palette,
}

impl Render for WidgetDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        crate::widget_grid::drag_preview(self.title.clone(), self.icon, self.p)
    }
}

fn doc_total_num(d: &DocRecord) -> (f64, f64, f64) {
    let t = d.totals();
    (t.total, t.paid, t.due)
}

/// `StatusChip` de `parts.jsx` (`Chip size="sm" variant="soft"`) con la etiqueta y el color del mapa
/// web de cada entidad (`forms::doc_status`, `lead_stage`, `project_status`, `task_status`…).
pub fn tag_chip(tag: crate::forms::StatusTag, p: Palette) -> gpui::Div {
    soft_chip(tag.0, tag.1, p)
}

fn spanish_today_eyebrow() -> String {
    let now = Local::now();
    let wd = match now.weekday() {
        chrono::Weekday::Mon => "LUNES",
        chrono::Weekday::Tue => "MARTES",
        chrono::Weekday::Wed => "MIÉRCOLES",
        chrono::Weekday::Thu => "JUEVES",
        chrono::Weekday::Fri => "VIERNES",
        chrono::Weekday::Sat => "SÁBADO",
        chrono::Weekday::Sun => "DOMINGO",
    };
    let mon = match now.month() {
        1 => "ENERO",
        2 => "FEBRERO",
        3 => "MARZO",
        4 => "ABRIL",
        5 => "MAYO",
        6 => "JUNIO",
        7 => "JULIO",
        8 => "AGOSTO",
        9 => "SEPTIEMBRE",
        10 => "OCTUBRE",
        11 => "NOVIEMBRE",
        _ => "DICIEMBRE",
    };
    format!("{wd}, {} DE {mon}", now.day())
}

fn time_greeting() -> &'static str {
    let h = Local::now().hour();
    if h < 12 {
        "Buenos días"
    } else if h < 19 {
        "Buenas tardes"
    } else {
        "Buenas noches"
    }
}




fn slot_units(size: &str) -> u16 {
    crate::widget_grid::span(size)
}

fn short_day_es(iso: &str, today: &str) -> String {
    if iso == today {
        return "Hoy".into();
    }
    if let (Ok(d), Ok(t)) = (
        NaiveDate::parse_from_str(iso, "%Y-%m-%d"),
        NaiveDate::parse_from_str(today, "%Y-%m-%d"),
    ) {
        if d == t + ChronoDuration::days(1) {
            return "Mañana".into();
        }
        let wd = match d.weekday() {
            chrono::Weekday::Mon => "lun",
            chrono::Weekday::Tue => "mar",
            chrono::Weekday::Wed => "mié",
            chrono::Weekday::Thu => "jue",
            chrono::Weekday::Fri => "vie",
            chrono::Weekday::Sat => "sáb",
            chrono::Weekday::Sun => "dom",
        };
        return format!("{wd} {}", d.day());
    }
    iso.to_string()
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
    let period_label = periods[period_idx].1;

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
                    this.save_period();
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
        // Personalizando, «Listo» vive en la barra de ayuda: aquí no se repite.
        .when(!app.home_editing, |d| {
            d.child(hero_button_icon("home-edit-toggle", IconName::Sliders, "Personalizar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                this.home_editing = true;
                cx.notify();
            })))
        })
        .into_any_element();

    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            spanish_today_eyebrow(),
            time_greeting(),
            "Lo que entró, lo que salió, lo que falta por cobrar y lo que tienes entre manos.",
            Some(header_actions),
            p,
        ));

    if app.home_editing {
        page = page.child(crate::widget_grid::edit_banner(
            "home",
            |this, _w, cx| this.reset_home_layout(cx),
            |this, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx),
            |this, _w, cx| {
                this.home_editing = false;
                cx.notify();
            },
            p,
            cx,
        ));
    }

    // Rejilla Bento nativa de 12 columnas (`S=4`, `M=6`, `L=8`, `XL=12`) con Drag-and-Drop real
    // y huecos punteados (`dot-grid`) donde quede espacio libre en la fila.
    let mut bento = div()
        .w_full()
        .grid()
        .grid_cols(12)
        .gap(px(16.0));

    let mut col_used: u16 = 0;
    let mut gap_seq: usize = 0;

    // Fuera de «Personalizar» no quedan huecos: el último widget de una fila incompleta crece.
    let filled = crate::widget_grid::fill_spans(&app.home_layout.iter().map(|s| slot_units(&s.size)).collect::<Vec<_>>());
    for (idx, slot) in app.home_layout.iter().enumerate() {
        let span = if app.home_editing { slot_units(&slot.size) } else { filled[idx] };

        // Si este widget salta a la siguiente fila dejando espacio vacío en la anterior,
        // mostramos un bloque de matriz de puntos (`dot-slot`) en el hueco restante.
        if col_used > 0 && col_used + span > 12 {
            let rem = 12 - col_used;
            let insert_before_id = slot.id.clone();
            bento = bento.child(render_bento_dot_gap(
                gap_seq,
                rem,
                app.home_editing,
                Some(insert_before_id),
                p,
                cx,
            ));
            gap_seq += 1;
            col_used = 0;
        }

        let meta = HOME_WIDGETS_CATALOG.iter().find(|m| m.id == slot.id);
        let meta_title = meta.map(|m| m.title).unwrap_or("Widget");
        let meta_icon = meta.map(|m| m.icon).unwrap_or(IconName::LayoutHeaderCellsLarge);

        let card_raw = render_home_widget_slot(app, idx, slot, period_label, p, cx);
        let card: AnyElement = if let Some((ref anim_wid, seq, from_w, to_w, expanding)) = app.home_resize_anim
            && anim_wid == &slot.id
        {
            animate_widget_expand_contract(
                ElementId::Name(format!("hw-rz-anim-{}-{seq}", slot.id).into()),
                from_w,
                to_w,
                expanding,
                div().w_full().h_full().child(card_raw),
            )
            .into_any_element()
        } else {
            card_raw
        };

        let min_h_px = match (slot.id.as_str(), slot.size.as_str()) {
            ("kpis", "xl") => 122.0,
            ("kpis", "s") => 400.0,
            ("kpis", _) => 240.0,
            ("cashflow", _) => 310.0,
            _ => 260.0,
        };

        let wid_drag = slot.id.clone();
        let wid_over = slot.id.clone();
        let wid_drop = slot.id.clone();
        let wid_measure = slot.id.clone();
        let widths_reg = app.widget_widths.clone();

        let mut cell = div()
            .on_children_prepainted(move |bounds, _w, _cx| {
                if let Some(first) = bounds.first() {
                    let w: f32 = first.size.width.into();
                    widths_reg.record_width(&wid_measure, w);
                }
            })
            .id(ElementId::Name(format!("home-slot-{}", slot.id).into()))
            .debug_selector({
                let sel = format!("home-slot-{}", slot.id);
                move || sel
            })
            .relative()
            .col_span(span)
            .min_w(px(0.0))
            .min_h(px(min_h_px))
            .rounded(px(28.0));

        if app.home_editing {
            let allowed_sizes = meta.map(|m| m.sizes).unwrap_or(&["s", "m", "l", "xl"]);
            let cur_size_idx = allowed_sizes.iter().position(|&s| s == slot.size).unwrap_or(0);
            let wid_rz = slot.id.clone();

            cell = crate::widget_grid::edit_frame(cell, p)
                .cursor_grab()
                .on_drag(
                    DraggedHomeWidget {
                        id: wid_drag,
                        title: meta_title.into(),
                        icon: meta_icon,
                    },
                    move |drag, _pos, _w, cx| {
                        cx.new(|_| WidgetDragPreview {
                            title: drag.title.clone(),
                            icon: drag.icon,
                            p,
                        })
                    },
                )
                .drag_over::<DraggedHomeWidget>(move |style, dragged, _w, _cx| {
                    if dragged.id != wid_over {
                        style
                            .border_2()
                            .border_dashed()
                            .border_color(p.accent)
                            .bg(p.accent.opacity(0.08))
                    } else {
                        style
                    }
                })
                .on_drop(cx.listener(move |this, dragged: &DraggedHomeWidget, _w, cx| {
                    this.reorder_home_widget_by_id(&dragged.id, &wid_drop, cx);
                }))
                .child(card)
                // Barra flotante de edición en esquina superior derecha (`Inicio.jsx:293-333`)
                .child(render_floating_edit_pill(app, idx, slot, p, cx))
                // Tirador lateral derecho para redimensionar arrastrando el borde con el cursor
                .children((allowed_sizes.len() > 1).then(|| {
                    crate::widget_grid::resize_handle(
                        format!("hw-rz-{}", slot.id),
                        crate::widget_grid::ResizingWidget {
                            target: crate::widget_grid::ResizeTarget::Home,
                            id: wid_rz,
                            start_x: Cell::new(None),
                            start_size_idx: cur_size_idx,
                            sizes: allowed_sizes,
                        },
                        meta_title.into(),
                        p,
                    )
                }));
        } else {
            let wid_ctx = slot.id.clone();
            let widget_menu_open = matches!(
                app.home_context_menu,
                Some(HomeContextMenu::Widget(ref id)) if id == &slot.id
            );
            cell = cell
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                    cx.stop_propagation();
                    this.toggle_home_context_menu(HomeContextMenu::Widget(wid_ctx.clone()), cx);
                }))
                .child(card);

            if widget_menu_open {
                let allowed_sizes = meta.map(|m| m.sizes).unwrap_or(&["s", "m", "l", "xl"]);
                let wid_rm = slot.id.clone();
                let mut menu_items: Vec<AnyElement> = Vec::new();
                if allowed_sizes.len() > 1 {
                    let wid_sz = slot.id.clone();
                    menu_items.push(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(div().text_xs().text_color(p.muted).child("Tamaño"))
                            .child(toggle_button_group(
                                allowed_sizes
                                    .iter()
                                    .map(|&sz| {
                                        let id_c = wid_sz.clone();
                                        let active = slot.size == sz;
                                        toggle_group_item_compact(
                                            ElementId::Name(format!("wctx-sz-{}-{sz}", slot.id).into()),
                                            sz.to_uppercase(),
                                            active,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.home_context_menu = None;
                                            this.resize_home_widget(&id_c, sz, cx);
                                        }))
                                        .into_any_element()
                                    })
                                    .collect(),
                                p,
                            ))
                            .into_any_element(),
                    );
                    menu_items.push(separator_h(p).into_any_element());
                }
                menu_items.push(
                    dropdown_item(
                        ElementId::Name(format!("wctx-edit-{}", slot.id).into()),
                        Some(IconName::Sliders),
                        "Personalizar tablero",
                        None,
                        None,
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.home_context_menu = None;
                        this.home_editing = true;
                        cx.notify();
                    }))
                    .into_any_element(),
                );
                menu_items.push(
                    dropdown_item(
                        ElementId::Name(format!("wctx-rm-{}", slot.id).into()),
                        Some(IconName::TrashBin),
                        "Ocultar de Inicio",
                        None,
                        None,
                        true,
                        p,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.home_context_menu = None;
                        this.remove_home_widget(&wid_rm, cx);
                    }))
                    .into_any_element(),
                );

                cell = cell.child(
                    div()
                        .absolute()
                        .top(px(40.0))
                        .right(px(12.0))
                        .child(context_menu_popover_flip(
                            app.context_menu_seq,
                            Some(SharedString::from(meta_title)),
                            menu_items,
                            228.0,
                            42.0,
                            p,
                        )),
                );
            }
        }

        bento = bento.child(cell);
        col_used = (col_used + span) % 12;
    }

    // Hueco final de la última fila: en modo «Personalizar» se convierte en la tarjeta
    // punteada «+ Añadir widget» + zona de soltar al final (`Inicio.jsx:337-346`);
    // en modo normal, si queda espacio libre (`col_used > 0`), muestra un discreto lienzo de puntos.
    if app.home_editing {
        let add_span = if col_used > 0 && (12 - col_used) >= 4 {
            12 - col_used
        } else {
            if col_used > 0 {
                let rem = 12 - col_used;
                bento = bento.child(render_bento_dot_gap(gap_seq, rem, true, None, p, cx));
            }
            4
        };
        bento = bento.child(
            div()
                .id("home-add-slot")
                .relative()
                .overflow_hidden()
                .col_span(add_span)
                .min_h(px(220.0))
                .rounded(px(28.0))
                .border_2()
                .border_dashed()
                .border_color(p.border)
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_secondary).border_color(p.accent.opacity(0.65)))
                .drag_over::<DraggedHomeWidget>(move |style, _d, _w, _cx| {
                    style.border_color(p.accent).bg(p.accent.opacity(0.09))
                })
                .on_drop(cx.listener(|this, dragged: &DraggedHomeWidget, _w, cx| {
                    this.move_home_widget_to_end(&dragged.id, cx);
                }))
                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx)))
                .child(dot_grid_backdrop(18.0, 1.15, p.muted.opacity(if p.dark { 0.24 } else { 0.22 })))
                .child(
                    div()
                        .relative()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(40.0))
                                .h(px(40.0))
                                .rounded_full()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(IconName::Plus, 18.0, p.accent_soft_fg)),
                        )
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.muted).child("Añadir widget"))
                        .child(div().text_xs().text_color(p.muted.opacity(0.75)).child("o suelta un widget aquí")),
                ),
        );
    } else if col_used > 0 {
        let rem = 12 - col_used;
        bento = bento.child(render_bento_dot_gap(gap_seq, rem, false, None, p, cx));
    }

    // Lienzo de tablero: en modo «Personalizar» se envuelve sobre un fondo sutil de matriz de puntos.
    if app.home_editing {
        page = page.child(crate::widget_grid::edit_canvas(bento, p));
    } else {
        page = page.child(bento);
    }

    if app.home_layout.is_empty() && !app.home_editing {
        // `Inicio.jsx`: un botón con borde de rayas que entra en «Personalizar».
        let hover_fg = p.fg;
        page = page.child(
            div()
                .id("home-empty")
                .w_full()
                .rounded(px(24.0))
                .border_1()
                .border_dashed()
                .border_color(p.border)
                .p(px(40.0))
                .flex()
                .justify_center()
                .text_sm()
                .text_color(p.muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(hover_fg))
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.home_editing = true;
                    cx.notify();
                }))
                .child("Inicio está vacío. Toca para añadir widgets."),
        );
    }

    page
}

/// Bloque de relleno con matriz de puntos (`dot-grid`) cuando una fila del tablero Bento
/// queda con columnas libres (en edición admite soltar widgets y abrir la galería).
fn render_bento_dot_gap(
    seq: usize,
    span: u16,
    editing: bool,
    target_before: Option<String>,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let mut slot = crate::widget_grid::dot_gap(format!("bento-gap-{seq}-{span}"), span, editing, p);
    if editing {
        slot = slot
            .drag_over::<DraggedHomeWidget>(move |style, _d, _w, _cx| style.border_2().border_color(p.accent).bg(p.accent.opacity(0.09)))
            .on_drop(cx.listener(move |this, dragged: &DraggedHomeWidget, _w, cx| {
                if let Some(ref before) = target_before {
                    this.reorder_home_widget_by_id(&dragged.id, before, cx);
                } else {
                    this.move_home_widget_to_end(&dragged.id, cx);
                }
            }))
            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx)));
    }
    slot.into_any_element()
}

/// Barra flotante de edición en la esquina superior derecha del widget (`Inicio.jsx:293-333`).
/// Compacta (`BtnSize::Xs` = 24px + `toggle_group_item_compact` = 22px) y con `stop_propagation`
/// para no disparar el arrastre al pulsar botones ni desbordarse jamás del ancho de `S`.
fn render_floating_edit_pill(
    app: &SchwarckApp,
    idx: usize,
    slot: &HomeWidgetSlot,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let meta = HOME_WIDGETS_CATALOG.iter().find(|m| m.id == slot.id);
    let sizes = meta.map(|m| m.sizes).unwrap_or(&["s", "m", "l", "xl"]);
    let (wid, wid_rm) = (slot.id.clone(), slot.id.clone());
    crate::widget_grid::edit_pill(
        format!("hw-sz-{idx}"),
        idx,
        app.home_layout.len(),
        sizes,
        &slot.size,
        "Quitar de Inicio",
        move |this, d, cx| this.move_home_widget(idx, (idx as isize + d).max(0) as usize, cx),
        move |this, sz, cx| this.resize_home_widget(&wid, sz, cx),
        move |this, cx| this.remove_home_widget(&wid_rm, cx),
        p,
        cx,
    )
}

/// Combina la acción principal de cabecera de un widget con el disparador `⋯` del menú contextual
/// visual (cambio rápido de tamaño `S/M/L/XL`, personalizar tablero u ocultar widget).
fn widget_header_with_ctx(
    slot_id: &str,
    editing: bool,
    extra: Option<AnyElement>,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Option<AnyElement> {
    if editing {
        return None;
    }
    let wid = slot_id.to_string();
    let ctx_btn = icon_button(
        ElementId::Name(format!("hw-ctx-btn-{slot_id}").into()),
        IconName::Ellipsis,
        BtnVariant::Ghost,
        BtnSize::Xs,
        p,
    ).tip("Más acciones", p)
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(cx.listener(move |this, _ev, _w, cx| {
        this.toggle_home_context_menu(HomeContextMenu::Widget(wid.clone()), cx);
    }));

    let mut row = div().flex().items_center().gap(px(4.0));
    if let Some(el) = extra {
        row = row.child(el);
    }
    Some(row.child(ctx_btn).into_any_element())
}

/// Una fila pulsable dentro de un widget de Inicio (no responde mientras se personaliza).
fn feature_row(id: String, p: Palette) -> gpui::Stateful<gpui::Div> {
    div().id(ElementId::Name(id.into())).w_full().flex().items_center().gap(px(10.0)).rounded(px(14.0)).px(px(8.0)).py(px(7.0)).cursor_pointer().hover(move |s| s.bg(p.surface_secondary))
}

/// Vacío dentro de un widget de Inicio: el texto y una acción.
fn feature_empty(text: &str, action: AnyElement, p: Palette) -> gpui::Div {
    div().w_full().h_full().flex().flex_col().items_center().justify_center().gap(px(10.0)).px(px(12.0)).py(px(16.0)).text_center().child(div().text_sm().text_color(p.muted).child(text.to_string())).child(action)
}

/// Los widgets de Inicio de las funciones de Crecer y Negocio.
fn feature_widget(app: &SchwarckApp, id: &str, editing: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let today = today_iso();
    let month = today[..7].to_string();
    let go = |sec: Section, label: &'static str, key: &'static str, cx: &mut Context<SchwarckApp>| -> AnyElement {
        widget_more_link(ElementId::Name(format!("hw-more-{key}").into()), label, p).on_click(cx.listener(move |this, _ev, _w, cx| {
            if !this.home_editing {
                this.go_section(sec, cx);
            }
        })).into_any_element()
    };
    match id {
        "chat" => {
            let open_chat = |id: &'static str, label: &'static str, cx: &mut Context<SchwarckApp>| {
                hero_button_icon(id, IconName::Comment, label, BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if !this.home_editing {
                        this.go_section(Section::Portal, cx);
                        this.portal_go_tab("chat", cx);
                    }
                })).into_any_element()
            };
            let act = widget_header_with_ctx("chat", editing, None, p, cx);
            let body: AnyElement = match app.portal.chat.as_ref() {
                None => feature_empty("Las conversaciones se cargan al abrirlas.", open_chat("hw-chat-open", "Abrir conversaciones", cx), p).into_any_element(),
                Some(data) => {
                    let threads = data.threads();
                    let unread: usize = threads.iter().map(|t| t.unread).sum();
                    if threads.is_empty() {
                        feature_empty("Todavía nadie te ha escrito.", open_chat("hw-chat-open", "Escribir a un portal", cx), p).into_any_element()
                    } else {
                        let mut list = div().flex().flex_col();
                        for t in threads.iter().take(4) {
                            list = list.child(
                                feature_row(format!("hw-chat-{}", t.key), p)
                                    .child(div().size(px(8.0)).flex_none().rounded_full().bg(if t.unread > 0 { p.accent } else { p.surface_tertiary }))
                                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(if t.unread > 0 { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).text_color(p.fg).child(t.title.clone())).child(div().truncate().text_xs().text_color(p.muted).child(t.last.text())))
                                    .when(t.unread > 0, |d| d.child(schwarck_ui::hero_chip_sized(t.unread.to_string(), Tone::Accent, ChipVariant::Soft, schwarck_ui::ChipSize::Sm, None, false, p)))
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        if !this.home_editing {
                                            this.go_section(Section::Portal, cx);
                                            this.portal_go_tab("chat", cx);
                                        }
                                    })),
                            );
                        }
                        div().flex().flex_col().gap(px(6.0)).child(div().px(px(8.0)).text_xs().text_color(p.muted).child(if unread == 0 { "Todo leído".to_string() } else if unread == 1 { "1 mensaje sin leer".to_string() } else { format!("{unread} mensajes sin leer") })).child(list).into_any_element()
                    }
                }
            };
            widget_pro("Conversaciones", None, act, false, body, p).into_any_element()
        }
        "mk_week" => {
            let act = widget_header_with_ctx("mk_week", editing, Some(go(Section::Marketing, "Marketing", "mkw", cx)), p, cx);
            let horizon = schwarck_core::models::add_days_iso(&today, 6);
            let mut week: Vec<&schwarck_core::models::Post> = app.snapshot.posts.iter().filter(|x| x.status != "publicado" && x.date.as_str() >= today.as_str() && x.date <= horizon).collect();
            week.sort_by(|a, b| format!("{}{}", a.date, a.time).cmp(&format!("{}{}", b.date, b.time)));
            let to_approve = app.snapshot.posts.iter().filter(|x| matches!(x.status.as_str(), "guion" | "diseno")).count();
            let body: AnyElement = if week.is_empty() {
                feature_empty("Nada en los próximos siete días.", hero_button_icon("hw-mk-new", IconName::Plus, "Nueva publicación", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if !this.home_editing {
                        this.go_section(Section::Marketing, cx);
                        this.mk_new_post(None, None, None, None, cx);
                    }
                })).into_any_element(), p).into_any_element()
            } else {
                let mut list = div().flex().flex_col();
                for x in week.iter().take(5) {
                    let pid = x.id.clone();
                    let b = app.snapshot.brands.iter().find(|b| b.id == x.brand_id);
                    list = list.child(
                        feature_row(format!("hw-mk-{}", x.id), p)
                            .child(crate::marketing_view::brand_mark(b, 22.0, 6.0))
                            .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })).child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", if x.date == today { "Hoy".to_string() } else { crate::marketing_view::weekday_date(&x.date) }, schwarck_core::marketing::format_label(&x.format)))))
                            .child(crate::marketing_view::post_status_chip(&x.status, p))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.go_section(Section::Marketing, cx);
                                    this.mk_open_post(&pid, cx);
                                }
                            })),
                    );
                }
                div().flex().flex_col().gap(px(6.0)).child(div().px(px(8.0)).text_xs().text_color(p.muted).child(format!("{} en 7 días · {} por aprobar", week.len(), to_approve))).child(list).into_any_element()
            };
            widget_pro("Marketing esta semana", None, act, false, body, p).into_any_element()
        }
        "campaigns" => {
            let act = widget_header_with_ctx("campaigns", editing, Some(go(Section::Marketing, "Campañas", "cmp", cx)), p, cx);
            let active: Vec<&schwarck_core::models::Campaign> = app.snapshot.campaigns.iter().filter(|c| c.status == "active").collect();
            let body: AnyElement = if active.is_empty() {
                div().p(px(12.0)).text_sm().text_color(p.muted).child("Ninguna campaña en marcha.").into_any_element()
            } else {
                let mut list = div().flex().flex_col().gap(px(10.0)).px(px(8.0));
                for c in active.iter().take(3) {
                    let s = schwarck_core::marketing::campaign_stats(c, &app.snapshot.posts, &app.snapshot.leads);
                    let share = if s.posts.is_empty() { 0.0 } else { s.published.len() as f32 / s.posts.len() as f32 };
                    let color = crate::marketing_view::hexc(if c.color.is_empty() { schwarck_core::marketing::CAMPAIGN_COLORS[0] } else { &c.color });
                    list = list.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().flex().items_center().gap(px(8.0)).child(crate::marks::mark_view(if c.icon.is_empty() { "i:flag" } else { &c.icon }, &crate::marks::letters("", &c.name), color, 22.0)).child(div().flex_1().min_w(px(0.0)).truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(c.name.clone())).child(div().text_xs().text_color(p.muted).child(format!("{} leads", s.leads.len()))))
                            .child(crate::marketing_view::meter_row("Publicadas", format!("{}/{}", s.published.len(), s.posts.len()), share, color, p)),
                    );
                }
                list.into_any_element()
            };
            widget_pro("Campañas en marcha", None, act, false, body, p).into_any_element()
        }
        "portal" => {
            let act = widget_header_with_ctx("portal", editing, Some(go(Section::Portal, "Portal", "ptl", cx)), p, cx);
            let body: AnyElement = match app.portal.summary.as_ref() {
                None => feature_empty("El portal se carga al abrirlo con tu cuenta.", go(Section::Portal, "Abrir el portal", "ptl2", cx), p).into_any_element(),
                Some(s) => {
                    let asks = app.portal.asks.as_ref().map(Vec::len).unwrap_or(0);
                    let figure = |label: &str, value: usize| div().flex_1().flex().flex_col().rounded(px(14.0)).bg(p.surface_secondary).p(px(10.0)).child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value.to_string())).child(div().text_xs().text_color(p.muted).child(label.to_string()));
                    div().flex().flex_col().gap(px(8.0)).px(px(8.0)).child(div().flex().gap(px(8.0)).child(figure("Portales activos", s.active())).child(figure("Peticiones", asks))).child(div().flex().gap(px(8.0)).child(figure("Sin ver", s.unseen)).child(figure("Te enviaron", s.sent))).into_any_element()
                }
            };
            widget_pro("Portal de clientes", None, act, false, body, p).into_any_element()
        }
        "claude" => {
            let act = widget_header_with_ctx("claude", editing, None, p, cx);
            let by_claude = app.snapshot.posts.iter().filter(|x| x.extra.get("origin").and_then(serde_json::Value::as_str) == Some("claude") && x.date.starts_with(&month)).count();
            let connected = app.neg.health.as_ref().and_then(|r| r.negocio_mcp.as_ref()).is_some();
            let body = div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(8.0))
                .child(hero_chip(if connected { "Conectado" } else { "Sin comprobar" }, if connected { Tone::Success } else { Tone::Default }, ChipVariant::Soft, None, false, p))
                .child(div().flex().items_baseline().gap(px(6.0)).child(sw_figure(by_claude.to_string(), 26.0, p.fg)).child(div().text_xs().text_color(p.muted).child("cargadas este mes")))
                .child(hero_button_icon("hw-claude", IconName::Sparkles, "Conectar Claude", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if !this.home_editing {
                        this.mk_open_claude(cx);
                    }
                })));
            widget_pro("Claude", None, act, false, body, p).into_any_element()
        }
        "spaces" => {
            let act = widget_header_with_ctx("spaces", editing, Some(go(Section::Espacios, "Espacios", "sps", cx)), p, cx);
            let sn = &app.snapshot_all;
            let mut list = div().flex().flex_col();
            for (s, depth) in schwarck_core::spaces::tree(&app.spaces, false).into_iter().filter(|(_, d)| *d == 0).take(6) {
                let _ = depth;
                let ids = schwarck_core::spaces::with_descendants(&app.spaces, &s.id);
                let open = sn.tasks.iter().filter(|t| t.status != "done" && ids.contains(&schwarck_core::spaces::task_space(t, &sn.projects))).count();
                let hours: f64 = sn.time_entries.iter().filter(|e| e.date.starts_with(&month) && ids.contains(&schwarck_core::spaces::entry_space(e, &sn.tasks, &sn.projects))).map(|e| e.minutes).sum::<f64>() / 60.0;
                let sid = s.id.clone();
                list = list.child(
                    feature_row(format!("hw-sp-{}", s.id), p)
                        .child(crate::marks::space_mark(s, 26.0))
                        .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(s.name.clone())).child(div().text_xs().text_color(p.muted).child(s.key.clone())))
                        .child(div().flex_none().flex().flex_col().items_end().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("{:.0} h", hours))).child(div().text_xs().text_color(p.muted).child(format!("{open} abiertas"))))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.set_space_filter(schwarck_core::spaces::SpaceFilter::One(sid.clone()), cx);
                                this.go_section(Section::Proyectos, cx);
                            }
                        })),
                );
            }
            widget_pro("Espacios", Some("Tareas abiertas y horas de este mes".into()), act, false, list, p).into_any_element()
        }
        "backup" => {
            let act = widget_header_with_ctx("backup", editing, Some(go(Section::Copia, "Copias", "bk", cx)), p, cx);
            let now = schwarck_core::work::now_ms();
            let latest = app.copia.list.as_ref().and_then(|l| l.first());
            let safe = latest.and_then(|b| schwarck_core::portal::parse_ms(&b.at)).is_some_and(|t| now - t < 3 * 86_400_000);
            let body = div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(8.0))
                .child(div().flex().items_center().gap(px(10.0)).child(crate::copia_view::round_icon(if safe { IconName::ShieldCheck } else { IconName::TriangleExclamation }, 40.0, 14.0, if safe { p.tone_soft_bg(Tone::Success) } else { p.tone_soft_bg(Tone::Warning) }, if safe { p.tone_fg(Tone::Success) } else { p.tone_fg(Tone::Warning) })).child(div().flex().flex_col().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if safe { "A salvo" } else { "Hace días sin copia" })).child(div().text_xs().text_color(p.muted).child(latest.map(|b| format!("Última {}", schwarck_core::backup::ago(&b.at, now))).unwrap_or_else(|| "Todavía ninguna".into())))))
                .child(hero_button_icon("hw-bk-make", IconName::FloppyDisk, "Hacer copia ahora", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if !this.home_editing {
                        this.bk_make_now(cx);
                    }
                })));
            widget_pro("Copia de seguridad", None, act, false, body, p).into_any_element()
        }
        _ => {
            let act = widget_header_with_ctx("health", editing, None, p, cx);
            let body: AnyElement = match app.neg.health.as_ref() {
                None => feature_empty("Mide Supabase, la web y Claude.", hero_button_icon("hw-health-check", IconName::ArrowsRotateRight, if app.neg.health_busy { "Comprobando…" } else { "Comprobar" }, BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if !this.home_editing {
                        this.neg_check_health(cx);
                    }
                })).into_any_element(), p).into_any_element(),
                Some(r) => {
                    let (good, total) = r.score();
                    let dot = |probe: Option<&schwarck_core::health::Probe>| {
                        let c = match probe.map(|x| x.level()) {
                            Some(schwarck_core::health::Level::Ok) => p.success,
                            Some(schwarck_core::health::Level::Slow) => p.warning,
                            Some(schwarck_core::health::Level::Down) => p.danger,
                            None => p.muted,
                        };
                        div().size(px(8.0)).flex_none().rounded_full().bg(c)
                    };
                    let line = |label: &str, probe: Option<&schwarck_core::health::Probe>| div().flex().items_center().gap(px(8.0)).py(px(3.0)).child(dot(probe)).child(div().flex_1().text_sm().text_color(p.fg).child(label.to_string())).child(div().text_xs().text_color(p.muted).child(probe.map(|x| x.text()).unwrap_or_else(|| "Sin sesión".into())));
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .px(px(8.0))
                        .child(div().text_xs().text_color(p.muted).child(format!("{good} de {total} bien")))
                        .child(line("Servidor de Supabase", r.server.as_ref()))
                        .child(line("Tu base de datos", r.database.as_ref()))
                        .child(line("La web", r.web.as_ref()))
                        .into_any_element()
                }
            };
            let more = widget_more_link("hw-more-health", "Conexiones", p).on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::MiNegocio, cx);
                    this.neg_go_tab("conexiones", cx);
                }
            })).into_any_element();
            let act = act.or(Some(more));
            widget_pro("Conexiones", None, act, false, body, p).into_any_element()
        }
    }
}

fn render_home_widget_slot(
    app: &SchwarckApp,
    _idx: usize,
    slot: &HomeWidgetSlot,
    period_label: &'static str,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let editing = app.home_editing;
    let today = today_iso();

    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|b| b.label.clone()).collect();
    let inc_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected).collect();
    let out_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.spent).collect();
    let net_series: Vec<f64> = app.snapshot.monthly_12m.iter().map(|b| b.collected - b.spent).collect();

    let mut open_invoices: Vec<&DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == "invoice" && d.status != "paid" && d.status != "void" && doc_total_num(d).2 > 0.004)
        .collect();
    open_invoices.sort_by(|a, b| a.due_date.as_deref().unwrap_or("9999").cmp(b.due_date.as_deref().unwrap_or("9999")));

    match slot.id.as_str() {
        /* ── 1. Cifras (`KpiGroup` responsivo: fila 4-col en XL / Bento 2×2 + pie en L) ── */
        "kpis" => {
            // `Cifras` con los datos de `Inicio.jsx`: todo en la moneda principal, con la variación frente
            // al periodo anterior (`periodRange`) y la línea de los últimos 12 meses.
            let base_cur = schwarck_core::models::BASE_CURRENCY;
            let fmt = |v: f64| money(v, base_cur);
            let docs = &app.snapshot.docs;
            let expenses = &app.snapshot.expenses;
            let r = schwarck_core::dinero::period_range(app.home_period, &today);
            let in_now = schwarck_core::dinero::collected(docs, &r.range);
            let out_now = schwarck_core::dinero::spent(expenses, &r.range);
            let in_prev = r.prev.as_ref().map(|pr| schwarck_core::dinero::collected(docs, pr));
            let out_prev = r.prev.as_ref().map(|pr| schwarck_core::dinero::spent(expenses, pr));
            let profit = in_now.sum - out_now.sum;
            let profit_prev = match (in_prev, out_prev) {
                (Some(i), Some(o)) => Some(i.sum - o.sum),
                _ => None,
            };
            let d_in = in_prev.and_then(|i| schwarck_core::dinero::change(in_now.sum, i.sum));
            let d_out = out_prev.and_then(|o| schwarck_core::dinero::change(out_now.sum, o.sum));
            let profit_delta = profit_prev.filter(|pp| *pp > 0.0).and_then(|pp| schwarck_core::dinero::change(profit, pp));
            let rec = schwarck_core::dinero::receivable(docs);
            let overdue_n = rec.open.iter().filter(|d| schwarck_core::dinero::status_of(d, &today) == "overdue").count();
            let months: Vec<(f64, f64)> = schwarck_core::dinero::month_keys(12, &today)
                .iter()
                .map(|k| {
                    let mr = schwarck_core::dinero::month_range(k);
                    (schwarck_core::dinero::collected(docs, &mr).sum, schwarck_core::dinero::spent(expenses, &mr).sum)
                })
                .collect();
            let inc_series: Vec<f64> = months.iter().map(|m| m.0).collect();
            let out_series: Vec<f64> = months.iter().map(|m| m.1).collect();
            let net_series: Vec<f64> = months.iter().map(|m| m.0 - m.1).collect();
            let (sp_w, sp_h) = (92.0, 34.0);
            let prev_text = match app.home_period {
                "30d" => Some("vs. 30 días antes"),
                "month" => Some("vs. el mes pasado"),
                "year" => Some("vs. el año pasado"),
                _ => None,
            };

            let action = widget_header_with_ctx(
                "kpis",
                editing,
                Some(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(match prev_text {
                            Some(t) => format!("{period_label} · {t}"),
                            None => period_label.to_string(),
                        })
                        .into_any_element(),
                ),
                p,
                cx,
            );

            let c_in = kpi_cell_sized(
                "kpi-cobrado",
                KpiSpec {
                    label: "Cobrado",
                    value: fmt(in_now.sum),
                    sub: format!("{} {}", in_now.count, if in_now.count == 1 { "cobro" } else { "cobros" }),
                    tone: None,
                    delta: d_in.map(|d| (d, true)),
                    spark: inc_series,
                    spark_color: Some(p.chart_in),
                },
                !editing,
                sp_w,
                sp_h,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Cobros, cx);
                }
            }))
            .into_any_element();

            let c_out = kpi_cell_sized(
                "kpi-gastado",
                KpiSpec {
                    label: "Gastado",
                    value: fmt(out_now.sum),
                    sub: if out_now.skipped > 0 { format!("{} sin tasa", out_now.skipped) } else { "En gastos".into() },
                    tone: None,
                    delta: d_out.map(|d| (d, false)),
                    spark: out_series,
                    spark_color: Some(p.chart_out),
                },
                !editing,
                sp_w,
                sp_h,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Gastos, cx);
                }
            }))
            .into_any_element();

            let c_net = kpi_cell_sized(
                "kpi-beneficio",
                KpiSpec {
                    label: "Beneficio",
                    value: fmt(profit),
                    sub: "Cobrado menos gastado".into(),
                    tone: if profit < 0.0 { Some(Tone::Danger) } else { None },
                    delta: profit_delta.map(|d| (d, true)),
                    spark: net_series,
                    spark_color: None,
                },
                !editing,
                sp_w,
                sp_h,
                p,
            )
            .into_any_element();

            let n_open = rec.open.len();
            let c_rec = kpi_cell_sized(
                "kpi-por-cobrar",
                KpiSpec {
                    label: "Por cobrar",
                    value: fmt(rec.sum),
                    sub: if overdue_n > 0 {
                        format!("{overdue_n} vencidas de {n_open}")
                    } else {
                        format!("{n_open} {}", if n_open == 1 { "factura abierta" } else { "facturas abiertas" })
                    },
                    tone: if overdue_n > 0 { Some(Tone::Danger) } else { None },
                    delta: None,
                    spark: vec![],
                    spark_color: None,
                },
                !editing,
                sp_w,
                sp_h,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Facturas, cx);
                }
            }))
            .into_any_element();

            // Cifras se adapta a su ancho: en fila (XL), en cuadro de 2×2 (L y M) o una debajo de otra (S).
            let cols = match slot.size.as_str() {
                "xl" => 4,
                "s" | "xs" => 1,
                _ => 2,
            };
            kpi_group_cols("Cifras", action, vec![c_in, c_out, c_net, c_rec], cols, p).debug_selector(|| "hw-kpis".into()).into_any_element()
        }

        /* ── 2. Entradas y salidas (`ComposedChart` 100 % al unísono sin parpadeo) ── */
        "cashflow" => {
            let hover_cols: Vec<AnyElement> = (0..labels.len())
                .map(|i| {
                    div()
                        .id(ElementId::Name(format!("hc-hv-{i}").into()))
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if this.home_editing {
                                return;
                            }
                            if *hovered && this.home_chart_focus != Some(i) {
                                this.home_chart_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.go_section(Section::Cobros, cx);
                            }
                        }))
                        .into_any_element()
                })
                .collect();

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
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if this.home_editing {
                                return;
                            }
                            if *hovered && this.home_chart_focus != Some(i) {
                                this.home_chart_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .text_center()
                        .text_size(px(10.0))
                        .text_color(if act { p.fg } else { p.muted })
                        .child(lbl.clone())
                        .into_any_element()
                })
                .collect();

            let act = widget_header_with_ctx(
                "cashflow",
                editing,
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
                p,
                cx,
            );

            // El foco solo se limpia al salir del contenedor completo del gráfico, nunca entre columnas
            // contiguas: así el globo, la banda de fondo, el punto y el mes inferior se mueven al unísono.
            let chart_area = div()
                .id("hc-chart-outer")
                .w_full()
                .flex_1()
                .flex()
                .flex_col()
                .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
                    if !*hovered && this.home_chart_focus.is_some() {
                        this.home_chart_focus = None;
                        cx.notify();
                    }
                }))
                .child(composed_chart_smooth(
                    Some((&app.chart_hover_reg, "home-cashflow")),
                    labels,
                    vec![
                        ChartSeries { name: "Entradas".into(), kind: SeriesKind::Bar, color: p.chart_in, values: inc_series },
                        ChartSeries { name: "Salidas".into(), kind: SeriesKind::Bar, color: p.chart_out, values: out_series },
                        ChartSeries { name: "Beneficio".into(), kind: SeriesKind::Line, color: p.fg, values: net_series },
                    ],
                    215.0,
                    app.home_chart_table,
                    app.home_chart_focus,
                    hover_cols,
                    x_btns,
                    "$",
                    "",
                    p,
                ));

            widget_pro("Entradas y salidas", None, act, false, chart_area, p).into_any_element()
        }

        /* ── 3. En qué se fue (`DonutChart` con grosor fijo, texto truncado sin desborde y métricas) ── */
        "categories" => {
            // `Categorias` de `home/widgets.jsx`: los gastos del periodo por categoría en un `DonutChart`
            // (plegado a 5, «Gastado» en el centro) con su leyenda de importe y parte del total.
            let base_cur = schwarck_core::models::BASE_CURRENCY;
            let range = schwarck_core::dinero::period_range(app.home_period, &today).range;
            let mut sums: BTreeMap<String, f64> = BTreeMap::new();
            for e in &app.snapshot.expenses {
                if !schwarck_core::dinero::within(&e.date, &range) {
                    continue;
                }
                let Some(v) = schwarck_core::dinero::expense_base(e).filter(|v| *v > 0.0) else { continue };
                let key = app
                    .snapshot
                    .categories
                    .iter()
                    .find(|c| !e.category_id.is_empty() && c.id == e.category_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Sin categoría".to_string());
                *sums.entry(key).or_insert(0.0) += v;
            }
            let cat_parts: Vec<DonutPart> = sums.into_iter().map(|(label, value)| DonutPart { label, value, color: None }).collect();
            let folded = fold_parts(&cat_parts, 5, p);
            let cat_total: f64 = folded.iter().map(|(_, v, _)| *v).sum();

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
                        .rounded(px(8.0))
                        .bg(if focused { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if this.home_editing {
                                return;
                            }
                            if *hovered && this.home_donut_focus != Some(i) {
                                this.home_donut_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_sm()
                        .child(div().w(px(10.0)).h(px(10.0)).flex_none().rounded(px(3.0)).bg(*col))
                        .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.fg).child(lbl.clone()))
                        .child(div().flex_none().text_color(p.fg).child(money(*val, base_cur)))
                        .child(div().flex_none().w(px(40.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct} %")))
                        .into_any_element()
                })
                .collect();

            let layout = if slot.size == "s" { DonutLayout::Stack } else { DonutLayout::Side };
            let act = widget_header_with_ctx(
                "categories",
                editing,
                Some(
                    widget_more_link("hw-more-gastos", "Gastos", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Gastos, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            let body = if cat_parts.is_empty() {
                empty_state(IconName::Wallet, "Sin gastos", "Cuando anotes gastos, aquí verás en qué se va el dinero.", None, p).into_any_element()
            } else {
                div()
                    .id("hd-cat-wrap")
                    .w_full()
                    .h_full()
                    .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
                        if !*hovered && this.home_donut_focus.is_some() {
                            this.home_donut_focus = None;
                            cx.notify();
                        }
                    }))
                    .child(donut_chart_pro(&cat_parts, "Gastado", money(cat_total, base_cur), 150.0, layout, app.home_donut_focus, legend_rows, p))
                    .into_any_element()
            };

            widget_pro("En qué se fue", None, act, false, body, p).into_any_element()
        }

        /* ── 4. Accesos directos (CSS Grid 2/3/6 + ShortcutPicker 1:1) ────── */
        "shortcuts" => {
            let cols: u16 = match slot.size.as_str() {
                "s" => 2,
                "m" => 3,
                _ => 6,
            };
            let active_items: Vec<&ShortcutMeta> = app
                .home_shortcuts
                .iter()
                .filter_map(|id| HOME_SHORTCUTS_CATALOG.iter().find(|s| s.id == id))
                .collect();

            let tiles_grid = div()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(8.0))
                .children(active_items.into_iter().map(|s| {
                    let sid = s.id;
                    let is_link = s.is_link;
                    let icon_bg = if is_link { p.surface } else { p.accent };
                    let icon_fg = if is_link { p.fg } else { p.accent_fg };
                    let mut tile = div()
                        .id(ElementId::Name(format!("sc-tile-{sid}").into()))
                        .w_full()
                        .h_full()
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(hsla(0.0, 0.0, 0.0, 0.0))
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(9.0))
                        .child(
                            div()
                                .w(px(32.0))
                                .h(px(32.0))
                                .rounded(px(12.0))
                                .bg(icon_bg)
                                .border_1()
                                .border_color(if is_link { p.border } else { hsla(0.0, 0.0, 0.0, 0.0) })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(s.icon, 16.0, icon_fg)),
                        )
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(s.label));

                    if !editing {
                        tile = tile
                            .cursor_pointer()
                            .hover(move |st| st.bg(p.surface_tertiary).border_color(p.border))
                            .on_click(cx.listener(move |this, _ev, w, cx| this.run_home_shortcut(sid, w, cx)));
                    }
                    tile
                }));

            let mut body = div().w_full().flex().flex_col().gap(px(12.0)).child(tiles_grid);

            // `ShortcutPicker` exacto de `Inicio.jsx:93-116` visible al personalizar
            if editing {
                body = body.child(
                    div()
                        .w_full()
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(p.border)
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.muted)
                                .child("Accesos que se ven (toca para quitar o poner)"),
                        )
                        .child(div().flex().flex_wrap().gap(px(6.0)).children(HOME_SHORTCUTS_CATALOG.iter().map(|s| {
                            let sid = s.id;
                            let on = app.home_shortcuts.iter().any(|x| x == sid);
                            div()
                                .id(ElementId::Name(format!("scp-{sid}").into()))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded_full()
                                .bg(if on { p.fg } else { p.surface })
                                .text_color(if on { p.bg } else { p.muted })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(move |st| {
                                    if on {
                                        st.opacity(0.86)
                                    } else {
                                        st.bg(p.surface_tertiary).text_color(p.fg)
                                    }
                                })
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_home_shortcut(sid, cx)))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(icon(s.icon, 13.0, if on { p.bg } else { p.muted }))
                                .child(s.label)
                        }))),
                );
            }

            let act = widget_header_with_ctx("shortcuts", editing, None, p, cx);
            widget_pro("Accesos directos", None, act, false, body, p).into_any_element()
        }

        /* ── 5. Mis tareas (microasignaciones, Play timer, ComboBox → ActionBar) ── */
        "tasks" => {
            // `MisTareas` de `widgets.jsx`: sin subtareas, abiertas, en curso o que vencen en 7 días.
            let soon = schwarck_core::models::add_days_iso(&today, 7);
            let mut open: Vec<_> = app
                .snapshot
                .tasks
                .iter()
                .filter(|t| {
                    t.parent_id.is_empty()
                        && t.status != "done"
                        && (t.status == "doing" || (!t.due_date.is_empty() && t.due_date.as_str() <= soon.as_str()))
                })
                .collect();
            open.sort_by(|a, b| {
                let da = if a.due_date.is_empty() { "9999" } else { a.due_date.as_str() };
                let db = if b.due_date.is_empty() { "9999" } else { b.due_date.as_str() };
                da.cmp(db)
            });
            let total_open = open.len();
            let doing_n = open.iter().filter(|t| t.status == "doing").count();
            let filtered_tasks: Vec<_> = open
                .iter()
                .copied()
                .filter(|t| match app.home_tasks_filter {
                    "doing" => t.status == "doing",
                    "today" => !t.due_date.is_empty() && t.due_date <= today,
                    _ => true,
                })
                .collect();
            let all_task_ids: Vec<String> = open.iter().map(|t| t.id.clone()).collect();
            let tasks_sel_count = if app.home_bulk_kind == Some(HomeBulkKind::Tasks) {
                app.selected_ids.len()
            } else {
                0
            };
            let cbx_open = app.active_combobox == Some("home-tasks");

            let act = widget_header_with_ctx(
                "tasks",
                editing,
                Some(
                    widget_more_link("hw-more-tasks", "Tareas", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Tareas, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            let toolbar = (!editing && total_open > 0).then(|| {
                let filters: [(&'static str, &'static str); 3] = [
                    ("all", "Todas"),
                    ("doing", "En curso"),
                    ("today", "Hoy"),
                ];
                let mut bar = div()
                    .relative()
                    .px(px(6.0))
                    .pb(px(8.0))
                    .mb(px(4.0))
                    .border_b_1()
                    .border_color(p.separator)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .children(filters.into_iter().map(|(fk, fl)| {
                                let on = app.home_tasks_filter == fk;
                                div()
                                    .id(ElementId::Name(format!("ht-flt-{fk}").into()))
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .bg(if on { p.fg } else { p.surface_secondary })
                                    .text_color(if on { p.bg } else { p.muted })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .cursor_pointer()
                                    .hover(move |s| if on { s.opacity(0.9) } else { s.bg(p.surface_tertiary).text_color(p.fg) })
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.home_tasks_filter = fk;
                                        cx.notify();
                                    }))
                                    .child(fl)
                            })),
                    )
                    .child(
                        combobox_trigger("ht-cbx-trig", "Selección", tasks_sel_count, cbx_open, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("home-tasks", cx))),
                    );

                if cbx_open {
                    let ids_all = all_task_ids.clone();
                    let items: Vec<AnyElement> = open
                        .iter()
                        .take(10)
                        .map(|t| {
                            let tid = t.id.clone();
                            let checked = app.home_bulk_kind == Some(HomeBulkKind::Tasks)
                                && app.selected_ids.contains(&t.id);
                            let due_sub = if t.due_date.is_empty() {
                                None
                            } else {
                                Some(SharedString::from(short_day_es(&t.due_date, &today)))
                            };
                            combobox_item(
                                ElementId::Name(format!("ht-cbx-it-{}", t.id).into()),
                                t.title.clone(),
                                due_sub,
                                crate::forms::task_priority_label(&t.priority).map(SharedString::from),
                                checked,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.toggle_home_bulk_id(HomeBulkKind::Tasks, &tid, cx);
                            }))
                            .into_any_element()
                        })
                        .collect();

                    bar = bar.child(
                        div()
                            .absolute()
                            .top(px(36.0))
                            .right(px(4.0))
                            .child(combobox_popover(
                                app.combobox_seq,
                                "Seleccionar tareas (abre ActionBar)",
                                vec![
                                    hero_button("ht-cbx-all", "Todas", BtnVariant::Ghost, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.toggle_select_all_home_bulk(HomeBulkKind::Tasks, &ids_all, cx);
                                        }))
                                        .into_any_element(),
                                ],
                                items,
                                285.0,
                                p,
                            )),
                    );
                }
                bar
            });

            let rows_body: AnyElement = if total_open == 0 {
                empty_state(
                    IconName::ListCheck,
                    "Nada urgente",
                    "Las tareas en curso y las que vencen esta semana salen aquí.",
                    None,
                    p,
                )
                .into_any_element()
            } else {
                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .children(toolbar)
                            .child(if filtered_tasks.is_empty() {
                                div()
                                    .py(px(18.0))
                                    .text_center()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child("Sin tareas en este filtro.")
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .children(filtered_tasks.into_iter().take(7).map(|t| {
                                        let tid_chk = t.id.clone();
                                        let tid_done = t.id.clone();
                                        let tid_play = t.id.clone();
                                        let tid_cyc = t.id.clone();
                                        let tid_ctx = t.id.clone();
                                        let tid_rclick = t.id.clone();
                                        let prj_opt = (!t.project_id.is_empty()).then(|| t.project_id.clone());
                                        let is_checked = app.home_bulk_kind == Some(HomeBulkKind::Tasks)
                                            && app.selected_ids.contains(&t.id);
                                        let is_timing = app.timer_is_running()
                                            && app.running_entry().is_some_and(|e| e.task_id == t.id);
                                        let ctx_open = matches!(
                                            app.home_context_menu,
                                            Some(HomeContextMenu::Task(ref id)) if id == &t.id
                                        );
                                        let proj = app
                                            .snapshot
                                            .projects
                                            .iter()
                                            .find(|pr| pr.id == t.project_id)
                                            .map(|pr| pr.name.as_str())
                                            .unwrap_or("Sin proyecto");
                                        // `PRIO_DOT` de `Tareas.jsx`: alta `--danger`, media `--warning`, baja `--accent`.
                                        let prio_col = match crate::forms::task_priority_key(&t.priority) {
                                            "high" | "urgent" => p.danger,
                                            "medium" => p.warning,
                                            "low" => p.accent,
                                            _ => p.muted,
                                        };

                                        let mut row = div()
                                            .relative()
                                            .id(ElementId::Name(format!("ht-row-{}", t.id).into()))
                                            .px(px(6.0))
                                            .py(px(6.0))
                                            .rounded(px(14.0))
                                            .bg(if is_checked {
                                                p.tone_soft_bg(Tone::Accent)
                                            } else {
                                                hsla(0.0, 0.0, 0.0, 0.0)
                                            })
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(p.surface_secondary))
                                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                                                if !this.home_editing {
                                                    cx.stop_propagation();
                                                    this.toggle_home_context_menu(HomeContextMenu::Task(tid_rclick.clone()), cx);
                                                }
                                            }))
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .child(
                                                hero_checkbox(
                                                    ElementId::Name(format!("ht-sel-{}", t.id).into()),
                                                    "",
                                                    None,
                                                    if is_checked { CheckState::Checked } else { CheckState::Unchecked },
                                                    false,
                                                    false,
                                                    p,
                                                )
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    if !this.home_editing {
                                                        this.toggle_home_bulk_id(HomeBulkKind::Tasks, &tid_chk, cx);
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .id(ElementId::Name(format!("ht-done-{}", t.id).into()))
                                                    .w(px(20.0))
                                                    .h(px(20.0))
                                                    .flex_none()
                                                    .rounded_full()
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.border_color(p.success).bg(p.tone_soft_bg(Tone::Success)))
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        if !this.home_editing {
                                                            this.move_task_status(&tid_done, "done", cx);
                                                        }
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(icon(IconName::CircleCheck, 13.0, p.muted.opacity(0.55))),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .child(div().w(px(6.0)).h(px(6.0)).flex_none().rounded_full().bg(prio_col))
                                                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.title.clone())),
                                                    )
                                                    .child(div().text_xs().text_color(p.muted).child(if !t.due_date.is_empty() {
                                                        format!("{proj} · {}", short_day_es(&t.due_date, &today))
                                                    } else {
                                                        proj.to_string()
                                                    })),
                                            )
                                            // Play rápido para lanzar el temporizador sobre esta tarea
                                            .child(
                                                div()
                                                    .id(ElementId::Name(format!("ht-play-{}", t.id).into()))
                                                    .w(px(24.0))
                                                    .h(px(24.0))
                                                    .flex_none()
                                                    .rounded_full()
                                                    .bg(if is_timing { p.tone_soft_bg(Tone::Success) } else { hsla(0.0, 0.0, 0.0, 0.0) })
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(p.tone_soft_bg(Tone::Accent)))
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        if !this.home_editing {
                                                            if is_timing {
                                                                this.pause_or_resume_timer(cx);
                                                            } else {
                                                                this.start_timer_for(Some(tid_play.clone()), prj_opt.clone(), cx);
                                                            }
                                                        }
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(if is_timing {
                                                        animate_live_dot(
                                                            ElementId::Name(format!("ht-dot-{}", t.id).into()),
                                                            div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.success),
                                                        )
                                                        .into_any_element()
                                                    } else {
                                                        icon(IconName::Play, 11.0, p.accent_soft_fg).into_any_element()
                                                    }),
                                            )
                                            // Chip de estado clicable (cicla Por hacer -> En curso -> Revisión -> Hecha)
                                            .child(
                                                div()
                                                    .id(ElementId::Name(format!("ht-st-{}", t.id).into()))
                                                    .cursor_pointer()
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        if !this.home_editing {
                                                            this.cycle_task(&tid_cyc, cx);
                                                        }
                                                    }))
                                                    .child(tag_chip(crate::forms::task_status(&t.status), p)),
                                            )
                                            // Botón `⋯` de microasignaciones (prioridad, fecha, estado, timer)
                                            .child(
                                                icon_button(
                                                    ElementId::Name(format!("ht-more-{}", t.id).into()),
                                                    IconName::Ellipsis,
                                                    BtnVariant::Ghost,
                                                    BtnSize::Xs,
                                                    p,
                                                ).tip("Más acciones", p)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    if !this.home_editing {
                                                        this.toggle_home_context_menu(HomeContextMenu::Task(tid_ctx.clone()), cx);
                                                    }
                                                })),
                                            );

                                        if ctx_open {
                                            let tid_m = t.id.clone();
                                            let prj_m = (!t.project_id.is_empty()).then(|| t.project_id.clone());
                                            let ttitle = t.title.clone();
                                            // `PRIORITY` + `PRIO_COLOR` de `Tareas.jsx`.
                                            let prios: [(&'static str, &'static str, Tone); 3] = [
                                                ("high", "Alta", Tone::Danger),
                                                ("medium", "Media", Tone::Warning),
                                                ("low", "Baja", Tone::Default),
                                            ];
                                            let dates: [(i64, &'static str); 3] = [
                                                (0, "Hoy"),
                                                (1, "Mañana"),
                                                (7, "+7 días"),
                                            ];
                                            let items: Vec<AnyElement> = vec![
                                                dropdown_item(
                                                    ElementId::Name(format!("tm-play-{}", t.id).into()),
                                                    Some(IconName::Play),
                                                    "Iniciar temporizador",
                                                    None,
                                                    None,
                                                    false,
                                                    p,
                                                )
                                                .on_click(cx.listener({
                                                    let id = tid_m.clone();
                                                    let prj = prj_m.clone();
                                                    move |this, _ev, _w, cx| this.start_timer_for(Some(id.clone()), prj.clone(), cx)
                                                }))
                                                .into_any_element(),
                                                separator_h(p).into_any_element(),
                                                div()
                                                    .px(px(8.0))
                                                    .py(px(5.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(5.0))
                                                    .child(div().text_xs().text_color(p.muted).child("Prioridad"))
                                                    .child(div().flex().gap(px(4.0)).children(prios.into_iter().map(|(pk, pl, pt)| {
                                                        let id = tid_m.clone();
                                                        let active = crate::forms::task_priority_key(&t.priority) == pk;
                                                        div()
                                                            .id(ElementId::Name(format!("tm-pr-{}-{pk}", t.id).into()))
                                                            .flex_1()
                                                            .py(px(4.0))
                                                            .rounded(px(8.0))
                                                            .bg(if active { p.tone_soft_bg(pt) } else { p.surface_secondary })
                                                            .text_center()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(if active { p.tone_fg(pt) } else { p.muted })
                                                            .cursor_pointer()
                                                            .hover(move |s| s.bg(p.surface_tertiary))
                                                            .on_click(cx.listener(move |this, _ev, _w, cx| this.set_task_priority(&id, pk, cx)))
                                                            .child(pl)
                                                    })))
                                                    .into_any_element(),
                                                div()
                                                    .px(px(8.0))
                                                    .py(px(5.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(5.0))
                                                    .child(div().text_xs().text_color(p.muted).child("Programar fecha"))
                                                    .child(div().flex().gap(px(4.0)).children(dates.into_iter().map(|(d, dl)| {
                                                        let id = tid_m.clone();
                                                        div()
                                                            .id(ElementId::Name(format!("tm-dt-{}-{d}", t.id).into()))
                                                            .flex_1()
                                                            .py(px(4.0))
                                                            .rounded(px(8.0))
                                                            .bg(p.surface_secondary)
                                                            .text_center()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.fg)
                                                            .cursor_pointer()
                                                            .hover(move |s| s.bg(p.surface_tertiary))
                                                            .on_click(cx.listener(move |this, _ev, _w, cx| this.set_task_due_offset(&id, d, cx)))
                                                            .child(dl)
                                                    })))
                                                    .into_any_element(),
                                                separator_h(p).into_any_element(),
                                                dropdown_item(
                                                    ElementId::Name(format!("tm-del-{}", t.id).into()),
                                                    Some(IconName::TrashBin),
                                                    "Eliminar tarea",
                                                    None,
                                                    None,
                                                    true,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    this.home_context_menu = None;
                                                    this.request_delete(
                                                        ConfirmDelete {
                                                            table: "crm_tasks",
                                                            ids: vec![tid_m.clone()],
                                                            heading: format!("¿Eliminar «{ttitle}»?"),
                                                            message: "Se quitará de Mis tareas y del tablero Kanban.".into(),
                                                            close_editor: false,
                                                        },
                                                        cx,
                                                    );
                                                }))
                                                .into_any_element(),
                                            ];
                                            row = row.child(
                                                div()
                                                    .absolute()
                                                    .top(px(34.0))
                                                    .right(px(4.0))
                                                    .child(context_menu_popover_flip(
                                                        app.context_menu_seq,
                                                        Some("Microasignación".into()),
                                                        items,
                                                        232.0,
                                                        36.0,
                                                        p,
                                                    )),
                                            );
                                        }
                                        row
                                    }))
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(p.separator)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(div().text_xs().text_color(p.muted).child(format!("{total_open} pendientes · {doing_n} en curso")))
                            .child(
                                hero_button_icon("ht-foot-add", IconName::Plus, "Tarea", BtnVariant::Tertiary, p)
                                    .on_click(cx.listener(|this, _ev, w, cx| {
                                        if !this.home_editing {
                                            this.open_modal(ModalKind::NewTask, w, cx);
                                        }
                                    })),
                            ),
                    )
                    .into_any_element()
            };

            widget_pro("Mis tareas", None, act, true, rows_body, p).into_any_element()
        }

        /* ── 6. Temporizador Pro (Cronómetro / Pomodoro 25m + valor $ en vivo + sesiones hoy + selector deferred) ── */
        "timer" => {
            let active = app.timer_is_active();
            let running = app.timer_is_running();
            let pomo = app.timer_pomodoro_mode;
            let rate = app.timer_current_rate();
            let live_val = app.timer_live_value();

            let today_entries: Vec<_> = app
                .snapshot
                .time_entries
                .iter()
                .filter(|x| x.date == today)
                .collect();
            let work = app.work();
            let today_min: f64 = today_entries.iter().map(|x| work.entry_minutes(x)).sum();
            let today_bill_val: f64 = today_entries.iter().map(|x| work.entry_value(x)).sum();
            let today_txt = duration_text(today_min);
            let progress_ratio = if active && pomo {
                app.timer_pomodoro_progress()
            } else {
                (today_min as f32 / 480.0).clamp(0.0, 1.0)
            };
            let goal_pct = (progress_ratio * 100.0).round() as u32;
            let quick_tasks: Vec<_> = app
                .snapshot
                .tasks
                .iter()
                .filter(|t| t.status == "doing" && t.parent_id.is_empty())
                .take(3)
                .collect();
            let picker_open = app.timer_picker_open;

            let target_ico = if app.timer_task_id.is_some() {
                IconName::ListCheck
            } else if app.timer_project_id.is_some() {
                IconName::Folder
            } else {
                IconName::Clock
            };

            let act = widget_header_with_ctx(
                "timer",
                editing,
                Some(
                    widget_more_link("hw-more-horas", "Horas", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            // Selector interactivo de tarea / proyecto con menú `deferred` opaco (siempre encima de botones)
            let mut target_selector = div()
                .relative()
                .w_full()
                .child(
                    div()
                        .id("hw-tm-pick")
                        .w_full()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(if picker_open { p.accent } else { p.border })
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_tertiary))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.active_combobox = None;
                                this.home_context_menu = None;
                                this.timer_picker_open = !this.timer_picker_open;
                                cx.notify();
                            }
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .flex_none()
                                        .rounded(px(8.0))
                                        .bg(p.tone_soft_bg(Tone::Accent))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon(target_ico, 13.0, p.accent_soft_fg)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(app.timer_target_label()))
                                        .child(div().text_xs().text_color(p.muted).child(if app.timer_billable {
                                            format!("Tarifa activa · ${rate:.0}/h")
                                        } else {
                                            "Tiempo interno · no facturable".into()
                                        })),
                                ),
                        )
                        .child(icon(if picker_open { IconName::ChevronUp } else { IconName::ChevronDown }, 13.0, p.muted)),
                );

            if picker_open {
                let mut opts: Vec<AnyElement> = Vec::new();
                let is_free = app.timer_task_id.is_none() && app.timer_project_id.is_none();
                opts.push(dropdown_section_header("Sesión libre", p).into_any_element());
                opts.push(
                    dropdown_item(
                        "tm-opt-gen",
                        Some(IconName::Clock),
                        "Trabajo general del estudio",
                        Some("Sin tarea ni proyecto fijo".into()),
                        is_free.then(|| "Activa".into()),
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.assign_timer_target(None, None, cx)))
                    .into_any_element(),
                );
                let open_tasks: Vec<_> = app.snapshot.tasks.iter().filter(|t| t.status != "done").take(6).collect();
                if !open_tasks.is_empty() {
                    opts.push(div().my(px(3.0)).child(separator_h(p)).into_any_element());
                    opts.push(dropdown_section_header("Tareas abiertas", p).into_any_element());
                    for t in open_tasks {
                        let tid = t.id.clone();
                        let pid = (!t.project_id.is_empty()).then(|| t.project_id.clone());
                        let prj_nm = app
                            .snapshot
                            .projects
                            .iter()
                            .find(|pr| pr.id == t.project_id)
                            .map(|pr| pr.name.as_str())
                            .unwrap_or("Sin proyecto");
                        let desc = if t.due_date.is_empty() {
                            prj_nm.to_string()
                        } else {
                            format!("{prj_nm} · {}", short_day_es(&t.due_date, &today))
                        };
                        let selected = app.timer_task_id.as_deref() == Some(t.id.as_str());
                        opts.push(
                            dropdown_item(
                                ElementId::Name(format!("tm-opt-t-{}", t.id).into()),
                                Some(IconName::ListCheck),
                                t.title.clone(),
                                Some(desc.into()),
                                selected.then(|| "Activa".into()),
                                false,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.assign_timer_target(Some(tid.clone()), pid.clone(), cx);
                            }))
                            .into_any_element(),
                        );
                    }
                }
                let active_projects: Vec<_> = app.snapshot.projects.iter().filter(|pr| pr.status == "active").take(5).collect();
                if !active_projects.is_empty() {
                    opts.push(div().my(px(3.0)).child(separator_h(p)).into_any_element());
                    opts.push(dropdown_section_header("Proyectos activos", p).into_any_element());
                    for pr in active_projects {
                        let pid = pr.id.clone();
                        let cust_nm = app
                            .snapshot
                            .customers
                            .iter()
                            .find(|c| c.id == pr.customer_id)
                            .map(|c| c.name.as_str())
                            .unwrap_or("Proyecto interno");
                        let selected = app.timer_task_id.is_none()
                            && app.timer_project_id.as_deref() == Some(pr.id.as_str());
                        opts.push(
                            dropdown_item(
                                ElementId::Name(format!("tm-opt-p-{}", pr.id).into()),
                                Some(IconName::Folder),
                                pr.name.clone(),
                                Some(cust_nm.to_string().into()),
                                Some(if selected { "Activo".into() } else { format!("${:.0}/h", pr.rate).into() }),
                                false,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.assign_timer_target(None, Some(pid.clone()), cx);
                            }))
                            .into_any_element(),
                        );
                    }
                }
                target_selector = target_selector.child(
                    div()
                        .absolute()
                        .top(px(46.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .child(context_menu_popover(
                            app.context_menu_seq.wrapping_add(7),
                            Some("¿En qué estás trabajando?".into()),
                            opts,
                            296.0,
                            p,
                        )),
                );
            }

            let status_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children(running.then(|| {
                            animate_live_dot("hw-tm-dot", div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.success))
                        }))
                        .children((active && !running).then(|| {
                            div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.warning)
                        }))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if running {
                                    p.success
                                } else if active {
                                    p.warning
                                } else {
                                    p.muted
                                })
                                .child(if running && pomo {
                                    "POMODORO 25M"
                                } else if running {
                                    "EN MARCHA"
                                } else if active {
                                    "EN PAUSA"
                                } else {
                                    "HOY"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(toggle_button_group(
                            vec![
                                toggle_group_item_compact("hw-tm-m-st", "Crono", !pomo, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        if !this.home_editing && this.timer_pomodoro_mode {
                                            this.timer_pomodoro_mode = false;
                                            cx.notify();
                                        }
                                    }))
                                    .into_any_element(),
                                toggle_group_item_compact("hw-tm-m-pm", "25m", pomo, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        if !this.home_editing && !this.timer_pomodoro_mode {
                                            this.timer_pomodoro_mode = true;
                                            cx.notify();
                                        }
                                    }))
                                    .into_any_element(),
                            ],
                            p,
                        ))
                        .child(
                            div()
                                .id("hw-tm-bill")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(if app.timer_billable { p.tone_soft_bg(Tone::Success) } else { p.surface_secondary })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if app.timer_billable { p.tone_fg(Tone::Success) } else { p.muted })
                                .cursor_pointer()
                                .hover(move |s| s.opacity(0.86))
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.timer_billable = !this.timer_billable;
                                        cx.notify();
                                    }
                                }))
                                .child(if app.timer_billable { "Facturable" } else { "Interno" }),
                        ),
                );

            let controls_el: AnyElement = if active {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(button_group(
                        vec![
                            group_segment_left(
                                "hw-tm-pause",
                                Some(if running { IconName::Pause } else { IconName::Play }),
                                Some(if running { "Pausar".into() } else { "Seguir".into() }),
                                BtnVariant::Secondary,
                                BtnSize::Sm,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.pause_or_resume_timer(cx);
                                }
                            }))
                            .into_any_element(),
                            button_group_separator(false, p).into_any_element(),
                            group_segment_right(
                                "hw-tm-stop",
                                Some(IconName::Square),
                                Some("Guardar".into()),
                                BtnVariant::Primary,
                                BtnSize::Sm,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.stop_and_save_timer(cx);
                                }
                            }))
                            .into_any_element(),
                        ],
                        BtnVariant::Secondary,
                        p,
                    ))
                    .child(
                        icon_button("hw-tm-disc", IconName::Xmark, BtnVariant::DangerSoft, BtnSize::Sm, p).tip("Descartar", p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.discard_timer(cx);
                                }
                            })),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        hero_button_icon(
                            "hw-tm-start",
                            IconName::Play,
                            if pomo { "Iniciar 25m" } else { "Empezar" },
                            BtnVariant::Primary,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.start_timer_for(this.timer_task_id.clone(), this.timer_project_id.clone(), cx);
                            }
                        })),
                    )
                    .children(quick_tasks.iter().map(|t| {
                        let tid = t.id.clone();
                        let pid = (!t.project_id.is_empty()).then(|| t.project_id.clone());
                        hero_button_icon(
                            ElementId::Name(format!("hw-tm-qt-{}", t.id).into()),
                            IconName::Play,
                            t.title.clone(),
                            BtnVariant::Secondary,
                            p,
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.start_timer_for(Some(tid.clone()), pid.clone(), cx);
                            }
                        }))
                    }))
                    .into_any_element()
            };

            // Mini-historial de bloques registrados hoy (con reanudación en 1 clic)
            let recent_sessions = (!today_entries.is_empty()).then(|| {
                let latest: Vec<_> = today_entries.iter().rev().take(3).copied().collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(p.muted)
                            .child(format!("Sesiones de hoy ({})", today_entries.len()))
                            .child(format!("${today_bill_val:.0} facturable")),
                    )
                    .children(latest.into_iter().enumerate().map(|(si, entry)| {
                        let pid_opt = (!entry.project_id.is_empty()).then(|| entry.project_id.clone());
                        let match_tid = (!entry.task_id.is_empty()).then(|| entry.task_id.clone());
                        let entry_lbl = app.work().entry_title(entry);
                        let dur_lbl = duration_text(entry.minutes);
                        div()
                            .id(ElementId::Name(format!("hw-tm-ses-{si}").into()))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(10.0))
                            .bg(p.surface_secondary)
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(div().w(px(6.0)).h(px(6.0)).flex_none().rounded_full().bg(if entry.billable { p.success } else { p.muted }))
                            .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(p.fg).child(entry_lbl))
                            .child(div().flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(dur_lbl))
                            .child(
                                icon_button(
                                    ElementId::Name(format!("hw-tm-res-{si}").into()),
                                    IconName::Play,
                                    BtnVariant::Ghost,
                                    BtnSize::Xs,
                                    p,
                                ).tip("Reanudar", p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.start_timer_for(match_tid.clone(), pid_opt.clone(), cx);
                                    }
                                })),
                            )
                    }))
            });

            let quick_pills: [(u64, &str); 3] = if pomo {
                [(15, "+15m"), (25, "+25m"), (60, "+1h")]
            } else {
                [(15, "+15m"), (30, "+30m"), (60, "+1h")]
            };

            let body = div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(status_row)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .justify_between()
                                        .gap(px(8.0))
                                        // `sw-figure text-4xl tabular-nums`, en `text-muted` si está en pausa.
                                        .child(sw_figure(
                                            if active {
                                                app.timer_clock_text()
                                            } else if pomo {
                                                "25:00".into()
                                            } else {
                                                today_txt
                                            },
                                            36.0,
                                            if active && !running { p.muted } else { p.fg },
                                        ))
                                        .child(if active && app.timer_billable {
                                            soft_chip(format!("+${live_val:.2}"), Tone::Success, p)
                                        } else if today_bill_val > 0.01 {
                                            soft_chip(format!("Hoy ${today_bill_val:.0}"), Tone::Accent, p)
                                        } else {
                                            soft_chip(format!("{goal_pct}% de 8 h"), Tone::Default, p)
                                        }),
                                )
                                .child(mini_proportion_bar(progress_ratio, 5.0, if pomo { p.cat[3] } else { p.accent }, p)),
                        )
                        .child(target_selector)
                        .child(controls_el)
                        .children(recent_sessions),
                )
                .child(
                    div()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(p.separator)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(div().text_xs().text_color(p.muted).child("Registro rápido"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .children(quick_pills.into_iter().map(|(m, lbl)| {
                                    div()
                                        .id(ElementId::Name(format!("hw-tm-q-{m}").into()))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded_full()
                                        .bg(p.surface_secondary)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.fg)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(p.surface_tertiary))
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            if !this.home_editing {
                                                this.quick_add_time_for(m, cx);
                                            }
                                        }))
                                        .child(lbl)
                                })),
                        ),
                );

            widget_pro("Temporizador", None, act, false, body, p).into_any_element()
        }

        /* ── 7. Horas de la semana (3 modos: Gráfico / Mixto con Sidebar diario / Diario detallado, 100 % al unísono) ── */
        "week" => {
            let today_d = Local::now().date_naive();
            let today_idx = today_d.weekday().num_days_from_monday() as usize;
            let monday = today_d - ChronoDuration::days(today_idx as i64);
            let day_shorts = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
            let day_fulls = ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"];

            struct WeekDayData<'a> {
                iso: String,
                short: &'static str,
                full: &'static str,
                date_badge: String,
                bill_h: f64,
                other_h: f64,
                bill_usd: f64,
                entries: Vec<&'a schwarck_core::models::TimeEntry>,
            }

            let mut days: Vec<WeekDayData> = Vec::with_capacity(7);
            let mut billable_vals = Vec::with_capacity(7);
            let mut other_vals = Vec::with_capacity(7);
            let mut week_total_h = 0.0;
            let mut week_bill_h = 0.0;
            let mut week_bill_usd = 0.0;

            for i in 0..7usize {
                let d = monday + ChronoDuration::days(i as i64);
                let iso = d.format("%Y-%m-%d").to_string();
                let date_badge = format!("{:02} {}", d.day(), match d.month() {
                    1 => "ene", 2 => "feb", 3 => "mar", 4 => "abr", 5 => "may", 6 => "jun",
                    7 => "jul", 8 => "ago", 9 => "sep", 10 => "oct", 11 => "nov", _ => "dic",
                });
                let mut b_min = 0.0;
                let mut o_min = 0.0;
                let mut b_usd = 0.0;
                let mut entries = Vec::new();
                let work = app.work();
                for e in &app.snapshot.time_entries {
                    if e.date == iso {
                        entries.push(e);
                        if e.billable {
                            b_min += work.entry_minutes(e);
                            b_usd += work.entry_value(e);
                        } else {
                            o_min += work.entry_minutes(e);
                        }
                    }
                }
                let bh = (b_min as f64 / 60.0 * 10.0).round() / 10.0;
                let oh = (o_min as f64 / 60.0 * 10.0).round() / 10.0;
                week_total_h += bh + oh;
                week_bill_h += bh;
                week_bill_usd += b_usd;
                billable_vals.push(bh);
                other_vals.push(oh);
                days.push(WeekDayData {
                    iso,
                    short: day_shorts[i],
                    full: day_fulls[i],
                    date_badge,
                    bill_h: bh,
                    other_h: oh,
                    bill_usd: b_usd,
                    entries,
                });
            }

            let mode = app.home_week_mode.min(2);
            let active_day_idx = app
                .home_week_focus
                .or(app.home_week_selected_day)
                .unwrap_or(today_idx)
                .min(6);

            let hover_cols: Vec<AnyElement> = (0..7)
                .map(|i| {
                    div()
                        .id(ElementId::Name(format!("hw-wk-hv-{i}").into()))
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if this.home_editing {
                                return;
                            }
                            if *hovered && this.home_week_focus != Some(i) {
                                this.home_week_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.home_week_selected_day = Some(i);
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                })
                .collect();

            let x_btns: Vec<AnyElement> = days
                .iter()
                .enumerate()
                .map(|(i, dd)| {
                    let act = app.home_week_focus == Some(i)
                        || (app.home_week_focus.is_none() && app.home_week_selected_day == Some(i));
                    div()
                        .id(ElementId::Name(format!("hw-wk-x-{i}").into()))
                        .flex_1()
                        .py(px(3.0))
                        .rounded(px(8.0))
                        .bg(if act { p.surface_tertiary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if !this.home_editing && *hovered && this.home_week_focus != Some(i) {
                                this.home_week_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.home_week_selected_day = Some(i);
                                cx.notify();
                            }
                        }))
                        .text_center()
                        .text_size(px(10.0))
                        .text_color(if act { p.fg } else { p.muted })
                        .child(dd.short).pressable(None, 8.0, p)
                        .into_any_element()
                })
                .collect();

            let mode_switch = toggle_button_group(
                vec![
                    toggle_group_item_compact("hw-wk-m0", "Gráfico", mode == 0, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| { this.home_week_mode = 0; cx.notify(); }))
                        .into_any_element(),
                    toggle_group_item_compact("hw-wk-m1", "Sidebar", mode == 1, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| { this.home_week_mode = 1; cx.notify(); }))
                        .into_any_element(),
                    toggle_group_item_compact("hw-wk-m2", "Diario", mode == 2, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| { this.home_week_mode = 2; cx.notify(); }))
                        .into_any_element(),
                ],
                p,
            );

            let act = widget_header_with_ctx(
                "week",
                editing,
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(mode_switch)
                        .child(
                            widget_more_link("hw-more-wk", "Horas", p)
                                .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx))),
                        )
                        .into_any_element(),
                ),
                p,
                cx,
            );

            // Panel lateral/diario de detalle con horas, facturable vs interno y tareas ejecutadas ese día
            let sel_day = &days[active_day_idx];
            let sel_tot = sel_day.bill_h + sel_day.other_h;
            let sel_bill_ratio = if sel_tot > 0.01 { (sel_day.bill_h / sel_tot) as f32 } else { 0.0 };
            let sel_iso_log = sel_day.iso.clone();
            let max_rows = if mode == 2 { 6 } else { 4 };

            let day_sidebar = div()
                .rounded(px(18.0))
                .bg(p.surface_secondary)
                .border_1()
                .border_color(p.border)
                .p(px(12.0))
                .flex()
                .flex_col()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(6.0))
                                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(sel_day.full))
                                        .child(div().text_xs().text_color(p.muted).child(sel_day.date_badge.clone())),
                                )
                                .child(soft_chip(format!("{sel_tot:.1} h"), if sel_tot > 0.0 { Tone::Accent } else { Tone::Default }, p)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(mini_proportion_bar(sel_bill_ratio, 5.0, p.chart_in, p))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .child(div().text_color(p.chart_in).font_weight(FontWeight::MEDIUM).child(format!(
                                            "Fact. {:.1} h{}",
                                            sel_day.bill_h,
                                            if sel_day.bill_usd > 0.5 { format!(" · ${:.0}", sel_day.bill_usd) } else { String::new() }
                                        )))
                                        .child(div().text_color(p.muted).child(format!("Int. {:.1} h", sel_day.other_h))),
                                ),
                        )
                        .child(separator_h(p))
                        .child(if sel_day.entries.is_empty() {
                            div()
                                .py(px(10.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().text_xs().text_color(p.muted).child(format!("Sin tareas registradas el {}", sel_day.full.to_lowercase())))
                                .child(
                                    hero_button_icon(
                                        ElementId::Name(format!("hw-wk-add-{active_day_idx}").into()),
                                        IconName::Plus,
                                        "+30 min a este día",
                                        BtnVariant::Secondary,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        if !this.home_editing {
                                            this.quick_add_time_on_date(sel_iso_log.clone(), 30, cx);
                                        }
                                    })),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .children(sel_day.entries.iter().take(max_rows).map(|e| {
                                    let prj = app
                                        .snapshot
                                        .projects
                                        .iter()
                                        .find(|pr| pr.id == e.project_id)
                                        .map(|pr| pr.name.as_str())
                                        .unwrap_or("Estudio");
                                    let dur = duration_text(e.minutes);
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .rounded(px(10.0))
                                        .bg(p.surface)
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .child(div().w(px(6.0)).h(px(6.0)).flex_none().rounded_full().bg(if e.billable { p.chart_in } else { p.cat[2] }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .flex_col()
                                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(app.work().entry_title(e)))
                                                .child(div().text_xs().text_color(p.muted).child(prj.to_string())),
                                        )
                                        .child(div().flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(dur))
                                }))
                                .into_any_element()
                        }),
                );

            let chart_block = div()
                .id("hw-wk-chart-outer")
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
                    if !*hovered && this.home_week_focus.is_some() {
                        this.home_week_focus = None;
                        cx.notify();
                    }
                }))
                .child(composed_chart_smooth(
                    Some((&app.chart_hover_reg, "home-week")),
                    day_shorts.iter().map(|s| s.to_string()).collect(),
                    vec![
                        ChartSeries { name: "Facturables".into(), kind: SeriesKind::Bar, color: p.chart_in, values: billable_vals },
                        ChartSeries { name: "No facturables".into(), kind: SeriesKind::Bar, color: p.cat[2], values: other_vals },
                    ],
                    170.0,
                    false,
                    app.home_week_focus.or(app.home_week_selected_day),
                    hover_cols,
                    x_btns,
                    "",
                    " h",
                    p,
                ));

            let body: AnyElement = match mode {
                0 => div()
                    .w_full()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(6.0))
                                    .child(sw_figure(format!("{week_total_h:.1} h"), 24.0, p.fg))
                                    .child(div().text_xs().text_color(p.muted).child("esta semana")),
                            )
                            .child(soft_chip(format!("Facturable: {week_bill_h:.1} h · ${week_bill_usd:.0}"), Tone::Accent, p)),
                    )
                    .child(chart_block)
                    .into_any_element(),
                2 => {
                    let day_pills = div()
                        .w_full()
                        .grid()
                        .grid_cols(7)
                        .gap(px(5.0))
                        .children(days.iter().enumerate().map(|(i, dd)| {
                            let h = dd.bill_h + dd.other_h;
                            let selected = active_day_idx == i;
                            div()
                                .id(ElementId::Name(format!("hw-wk-dp-{i}").into()))
                                .py(px(7.0))
                                .px(px(4.0))
                                .rounded(px(12.0))
                                .bg(if selected { p.fg } else { p.surface_secondary })
                                .cursor_pointer()
                                .hover(move |s| if selected { s } else { s.bg(p.surface_tertiary) })
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.home_week_selected_day = Some(i);
                                        cx.notify();
                                    }
                                }))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(2.0))
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(if selected { p.bg } else { p.muted }).child(dd.short))
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(if selected { p.bg } else { p.fg }).child(format!("{h:.1}h")))
                        }));

                    div()
                        .w_full()
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(day_pills)
                                .child(day_sidebar),
                        )
                        .child(
                            div()
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(p.separator)
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!("Semana: {week_total_h:.1} h · prom. {:.1} h/día", week_total_h / 7.0))
                                .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("Valor estimado: ${week_bill_usd:.0}"))),
                        )
                        .into_any_element()
                }
                _ => {
                    let is_wide = slot.size == "l" || slot.size == "xl";
                    let content_row = if is_wide {
                        div()
                            .w_full()
                            .flex_1()
                            .flex()
                            .items_stretch()
                            .gap(px(14.0))
                            .child(chart_block)
                            .child(div().w(px(236.0)).flex_none().child(day_sidebar))
                    } else {
                        div()
                            .w_full()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(chart_block)
                            .child(day_sidebar)
                    };
                    div()
                        .w_full()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(6.0))
                                        .child(sw_figure(format!("{week_total_h:.1} h"), 24.0, p.fg))
                                        .child(div().text_xs().text_color(p.muted).child("esta semana")),
                                )
                                .child(soft_chip(format!("Facturable: {week_bill_h:.1} h · ${week_bill_usd:.0}"), Tone::Accent, p)),
                        )
                        .child(content_row)
                        .into_any_element()
                }
            };

            widget_pro("Horas de la semana", None, act, false, body, p).into_any_element()
        }

        /* ── 8. Para hoy (`widgets.jsx:169-190`) ──────────────────────────── */
        "followups" => {
            // `dueLeads()`: los abiertos con seguimiento hasta hoy, del más antiguo al de hoy.
            let mut due_leads: Vec<_> = app.snapshot.leads.iter().filter(|l| l.is_due(&today)).collect();
            due_leads.sort_by(|a, b| a.next_at.cmp(&b.next_at));
            due_leads.truncate(6);

            let act = widget_header_with_ctx(
                "followups",
                editing,
                Some(
                    widget_more_link("hw-more-follow", "Leads", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Leads, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            widget_pro(
                "Para hoy",
                None,
                act,
                true,
                if due_leads.is_empty() {
                    empty_state(IconName::Bell, "Todo al día", "Los seguimientos de leads que toquen hoy salen aquí.", None, p).into_any_element()
                } else {
                    div().w_full().h_full().flex().flex_col().justify_between().gap(px(8.0)).child(
                        div().flex().flex_col().gap(px(2.0)).children(due_leads.into_iter().map(|l| {
                            let lid = l.id.clone();
                            let next_iso = l.next_at.as_deref().unwrap_or(today.as_str());
                            let late = next_iso < today.as_str();
                            div()
                                .id(ElementId::Name(format!("hf-lead-{}", l.id).into()))
                                .px(px(8.0))
                                .py(px(7.0))
                                .rounded(px(14.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_secondary))
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    if !this.home_editing {
                                        this.open_lead(&lid, window, cx);
                                    }
                                }))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(person_avatar(&l.display_name(), p))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(l.display_name()))
                                        .child(div().text_xs().text_color(p.muted).child(if l.next_note.is_empty() { "Seguimiento".into() } else { l.next_note.clone() })),
                                )
                                .child(soft_chip(schwarck_core::models::follow_text(next_iso, &today), if late { Tone::Danger } else { Tone::Warning }, p))
                        })),
                    )
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 9. Por cobrar (resumen + ComboBox multiselección → ActionBar + menú contextual) ── */
        /* ── Cómo cierra el mes: hoy y la previsión hasta fin de mes ───────── */
        "monthend" => {
            let base_cur = schwarck_core::models::BASE_CURRENCY;
            let o = schwarck_core::dinero::month_outlook(&app.snapshot.docs, &app.snapshot.expenses, &today);
            let act = widget_header_with_ctx(
                "monthend",
                editing,
                Some(
                    widget_more_link("hw-more-me", "Cobros", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Cobros, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );
            let projected = o.projected();
            let tone_col = if projected < 0.0 { p.danger } else { p.fg };
            let line = |id: &'static str, label: String, value: String, color: gpui::Hsla, target: Option<Section>| {
                let mut row = div()
                    .id(id)
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .text_sm()
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.muted).child(label))
                    .child(div().flex_none().text_color(color).child(value));
                if let Some(sec) = target {
                    row = row
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.go_section(sec, cx);
                            }
                        }));
                }
                row.into_any_element()
            };
            let mut rows: Vec<AnyElement> = vec![
                line("hw-me-in", "Cobrado este mes".into(), format!("+{}", money(o.collected, base_cur)), p.success, None),
                line("hw-me-out", "Gastado este mes".into(), format!("−{}", money(o.spent, base_cur)), p.fg, Some(Section::Gastos)),
            ];
            if o.to_collect_n > 0 {
                let label = if o.to_collect_n == 1 { "1 factura que vence".to_string() } else { format!("{} facturas que vencen", o.to_collect_n) };
                rows.push(line("hw-me-due", label, format!("+{}", money(o.to_collect, base_cur)), p.success, Some(Section::Cobros)));
            }
            if o.fixed_missing_n > 0 {
                let label = if o.fixed_missing_n == 1 { "1 gasto fijo sin apuntar".to_string() } else { format!("{} gastos fijos sin apuntar", o.fixed_missing_n) };
                rows.push(line("hw-me-fix", label, format!("−{}", money(o.fixed_missing, base_cur)), p.fg, Some(Section::Gastos)));
            }
            let note = if o.skipped > 0 {
                format!("{} movimientos en otra moneda sin tasa no entran en la cuenta.", o.skipped)
            } else if o.to_collect_n == 0 && o.fixed_missing_n == 0 {
                "No vence nada más este mes ni falta ningún gasto fijo.".to_string()
            } else {
                format!("Hoy te quedan {}.", money(o.net_now(), base_cur))
            };
            let body = div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .px(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_xs().text_color(p.muted).child(format!("Al cierre de {}", schwarck_core::dinero::month_text(&o.key))))
                        .child(sw_figure(money(projected, base_cur), 26.0, tone_col)),
                )
                .child(div().flex().flex_col().gap(px(1.0)).children(rows))
                .child(div().px(px(8.0)).text_xs().text_color(p.muted).child(note));
            widget_pro("Cómo cierra el mes", None, act, false, body, p).into_any_element()
        }

        "receivable" => {
            let rec_total: f64 = open_invoices.iter().map(|d| doc_total_num(d).2).sum();
            let rec_billed: f64 = open_invoices.iter().map(|d| doc_total_num(d).0).sum();
            let rec_paid_ratio = if rec_billed > 0.01 {
                ((rec_billed - rec_total) / rec_billed).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let overdue_n = open_invoices.iter().filter(|d| d.computed_status() == "overdue").count();
            let open_ids: Vec<String> = open_invoices.iter().map(|d| d.id.clone()).collect();
            let rec_sel_count = if app.home_bulk_kind == Some(HomeBulkKind::Receivable) {
                app.selected_ids.len()
            } else {
                0
            };
            let cbx_open = app.active_combobox == Some("home-receivable");

            let act = widget_header_with_ctx(
                "receivable",
                editing,
                Some(
                    widget_more_link("hw-more-cobros", "Cobros", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Cobros, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            let body: AnyElement = if open_invoices.is_empty() {
                empty_state(
                    IconName::CircleDollar,
                    "Nada por cobrar",
                    "Las facturas con saldo pendiente salen aquí.",
                    None,
                    p,
                )
                .into_any_element()
            } else {
                // Cabecera resumen de cartera + ComboBox seleccionable (expande ActionBar inferior)
                let mut summary = div()
                    .relative()
                    .px(px(8.0))
                    .pb(px(10.0))
                    .mb(px(4.0))
                    .border_b_1()
                    .border_color(p.separator)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(7.0))
                                    .child(sw_figure(format!("${rec_total:.2}"), 24.0, p.fg))
                                    .child(soft_chip(format!("Bs. {:.0}", rec_total * app.bcv_rate), Tone::Default, p)),
                            )
                            .children((!editing).then(|| {
                                combobox_trigger("hr-cbx-trig", "Seleccionar", rec_sel_count, cbx_open, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("home-receivable", cx)))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(mini_proportion_bar(rec_paid_ratio, 5.0, if overdue_n > 0 { p.danger } else { p.accent }, p))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .child(format!("{} facturas abiertas", open_invoices.len()))
                                    .child(if overdue_n > 0 {
                                        format!("{overdue_n} vencidas")
                                    } else {
                                        format!("{}% cobrado", (rec_paid_ratio * 100.0).round() as u32)
                                    }),
                            ),
                    );

                if cbx_open {
                    let ids_all = open_ids.clone();
                    let items: Vec<AnyElement> = open_invoices
                        .iter()
                        .take(10)
                        .map(|d| {
                            let did = d.id.clone();
                            let (_, _, due) = doc_total_num(d);
                            let checked = app.home_bulk_kind == Some(HomeBulkKind::Receivable)
                                && app.selected_ids.contains(&d.id);
                            let cust = app
                                .snapshot
                                .customers
                                .iter()
                                .find(|c| c.id == d.customer_id)
                                .map(|c| c.name.as_str())
                                .unwrap_or("Sin cliente");
                            let num = if d.number.is_empty() { "Borrador" } else { d.number.as_str() };
                            combobox_item(
                                ElementId::Name(format!("hr-cbx-it-{}", d.id).into()),
                                cust.to_string(),
                                Some(SharedString::from(format!("{num} · vence {}", d.due_date.as_deref().unwrap_or("—")))),
                                Some(SharedString::from(format!("${due:.2}"))),
                                checked,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.toggle_home_bulk_id(HomeBulkKind::Receivable, &did, cx);
                            }))
                            .into_any_element()
                        })
                        .collect();

                    summary = summary.child(
                        div()
                            .absolute()
                            .top(px(36.0))
                            .right(px(4.0))
                            .child(combobox_popover(
                                app.combobox_seq,
                                "Seleccionar facturas (abre ActionBar)",
                                vec![
                                    hero_button("hr-cbx-all", "Todas", BtnVariant::Ghost, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.toggle_select_all_home_bulk(HomeBulkKind::Receivable, &ids_all, cx);
                                        }))
                                        .into_any_element(),
                                ],
                                items,
                                295.0,
                                p,
                            )),
                    );
                }

                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(summary)
                            .child(div().flex().flex_col().gap(px(2.0)).children(open_invoices.iter().take(6).map(|d| {
                                let (_, _, due) = doc_total_num(d);
                                let did_open = d.id.clone();
                                let did_chk = d.id.clone();
                                let did_ctx = d.id.clone();
                                let did_rclick = d.id.clone();
                                let is_checked = app.home_bulk_kind == Some(HomeBulkKind::Receivable)
                                    && app.selected_ids.contains(&d.id);
                                let ctx_open = matches!(
                                    app.home_context_menu,
                                    Some(HomeContextMenu::Invoice(ref id)) if id == &d.id
                                );
                                let cust = app
                                    .snapshot
                                    .customers
                                    .iter()
                                    .find(|c| c.id == d.customer_id)
                                    .map(|c| c.name.as_str())
                                    .unwrap_or("Sin cliente");
                                let num = if d.number.is_empty() { "Borrador" } else { d.number.as_str() };
                                let due_lbl = d.due_date.as_deref().unwrap_or("—");

                                let mut row = div()
                                    .relative()
                                    .id(ElementId::Name(format!("hr-op-{}", d.id).into()))
                                    .px(px(6.0))
                                    .py(px(7.0))
                                    .rounded(px(14.0))
                                    .bg(if is_checked {
                                        p.tone_soft_bg(Tone::Accent)
                                    } else {
                                        hsla(0.0, 0.0, 0.0, 0.0)
                                    })
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.surface_secondary))
                                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                                        if !this.home_editing {
                                            cx.stop_propagation();
                                            this.toggle_home_context_menu(HomeContextMenu::Invoice(did_rclick.clone()), cx);
                                        }
                                    }))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        if !this.home_editing {
                                            this.open_doc(&did_open, cx);
                                        }
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        hero_checkbox(
                                            ElementId::Name(format!("hr-chk-{}", d.id).into()),
                                            "",
                                            None,
                                            if is_checked { CheckState::Checked } else { CheckState::Unchecked },
                                            false,
                                            false,
                                            p,
                                        )
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            if !this.home_editing {
                                                this.toggle_home_bulk_id(HomeBulkKind::Receivable, &did_chk, cx);
                                            }
                                        })),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(cust.to_string()))
                                            .child(div().text_xs().text_color(p.muted).child(format!("{num} · vence {due_lbl}"))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .items_end()
                                                    .gap(px(2.0))
                                                    .child(div().text_sm().text_color(p.fg).child(format!("${due:.2}")))
                                                    .child(tag_chip(crate::forms::doc_status(&d.computed_status()), p)),
                                            )
                                            .child(
                                                icon_button(
                                                    ElementId::Name(format!("hr-ctx-{}", d.id).into()),
                                                    IconName::Ellipsis,
                                                    BtnVariant::Ghost,
                                                    BtnSize::Xs,
                                                    p,
                                                ).tip("Más acciones", p)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    if !this.home_editing {
                                                        this.toggle_home_context_menu(HomeContextMenu::Invoice(did_ctx.clone()), cx);
                                                    }
                                                })),
                                            ),
                                    );

                                if ctx_open {
                                    let did_m = d.id.clone();
                                    let items: Vec<AnyElement> = vec![
                                        dropdown_item(
                                            ElementId::Name(format!("hrm-pay-{}", d.id).into()),
                                            Some(IconName::CircleDollar),
                                            format!("Registrar cobro (${due:.2})"),
                                            Some("Liquida el saldo pendiente".into()),
                                            None,
                                            false,
                                            p,
                                        )
                                        .on_click(cx.listener({
                                            let id = did_m.clone();
                                            move |this, _ev, _w, cx| {
                                                this.home_context_menu = None;
                                                this.record_payment(&id, due, cx);
                                            }
                                        }))
                                        .into_any_element(),
                                        dropdown_item(
                                            ElementId::Name(format!("hrm-open-{}", d.id).into()),
                                            Some(IconName::Pencil),
                                            "Abrir en DocEditor",
                                            Some("Editar líneas, IVA o generar PDF".into()),
                                            None,
                                            false,
                                            p,
                                        )
                                        .on_click(cx.listener({
                                            let id = did_m.clone();
                                            move |this, _ev, _w, cx| {
                                                this.home_context_menu = None;
                                                this.open_doc_editor(&id, cx);
                                            }
                                        }))
                                        .into_any_element(),
                                        dropdown_item(
                                            ElementId::Name(format!("hrm-wa-{}", d.id).into()),
                                            Some(IconName::Comment),
                                            "Recordatorio WhatsApp",
                                            Some("Copia texto con conversión BCV".into()),
                                            None,
                                            false,
                                            p,
                                        )
                                        .on_click(cx.listener({
                                            let id = did_m.clone();
                                            move |this, _ev, _w, cx| {
                                                this.bulk_copy_whatsapp_reminders(vec![id.clone()], cx);
                                            }
                                        }))
                                        .into_any_element(),
                                        dropdown_item(
                                            ElementId::Name(format!("hrm-cob-{}", d.id).into()),
                                            Some(IconName::ArrowUpRightFromSquare),
                                            "Ver en Cobros",
                                            None,
                                            None,
                                            false,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _ev, _w, cx| {
                                            this.home_context_menu = None;
                                            this.go_section(Section::Cobros, cx);
                                        }))
                                        .into_any_element(),
                                        div().my(px(2.0)).child(separator_h(p)).into_any_element(),
                                        dropdown_item(
                                            ElementId::Name(format!("hrm-void-{}", d.id).into()),
                                            Some(IconName::Ban),
                                            "Anular factura",
                                            None,
                                            None,
                                            true,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.home_context_menu = None;
                                            this.set_doc_status(&did_m, "void", cx);
                                        }))
                                        .into_any_element(),
                                    ];
                                    row = row.child(
                                        div()
                                            .absolute()
                                            .top(px(36.0))
                                            .right(px(4.0))
                                            .child(context_menu_popover_flip(
                                                app.context_menu_seq,
                                                Some(SharedString::from(format!("{num} · {cust}"))),
                                                items,
                                                254.0,
                                                38.0,
                                                p,
                                            )),
                                    );
                                }
                                row
                            }))),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(p.separator)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(div().text_xs().text_color(p.muted).child("Clic derecho o ⋯ para cobrar"))
                            .child(
                                hero_button_icon("hr-foot-new", IconName::Plus, "Factura", BtnVariant::Tertiary, p)
                                    .on_click(cx.listener(|this, _ev, w, cx| {
                                        if !this.home_editing {
                                            this.open_modal(ModalKind::NewDoc("invoice"), w, cx);
                                        }
                                    })),
                            ),
                    )
                    .into_any_element()
            };

            widget_pro("Por cobrar", None, act, true, body, p).into_any_element()
        }

        /* ── 10. Embudo (`Embudo` de `home/widgets.jsx:421-462`): las etapas abiertas ── */
        "pipeline" => {
            let open_leads: Vec<_> = app.snapshot.leads.iter().filter(|l| l.is_open()).collect();
            let won = app.snapshot.leads.iter().filter(|l| l.stage == "won").count();
            let lost = app.snapshot.leads.iter().filter(|l| l.stage == "lost").count();
            // `leadValue`: solo lo que está en la moneda base.
            let val: f64 = open_leads.iter().filter(|l| l.currency.is_empty() || l.currency == "USD").map(|l| l.value).sum();
            let stage_counts: Vec<(&'static str, &'static str, usize)> = schwarck_core::models::OPEN_STAGES
                .iter()
                .map(|&st| (st, schwarck_core::models::lead_stage_label(st), open_leads.iter().filter(|l| l.stage == st).count()))
                .collect();
            let max_stage = stage_counts.iter().map(|s| s.2).max().unwrap_or(1).max(1);

            let act = widget_header_with_ctx(
                "pipeline",
                editing,
                Some(
                    widget_more_link("hw-more-pipe", "Leads", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Leads, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            widget_pro(
                "Embudo",
                None,
                act,
                false,
                if app.snapshot.leads.is_empty() {
                    empty_state(
                        IconName::Funnel,
                        "Sin leads",
                        "Cuando entren leads, aquí verás cuántos hay en cada paso.",
                        Some(
                            hero_button("hw-pipe-new", "Nuevo lead", BtnVariant::Primary, p)
                                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx)))
                                .into_any_element(),
                        ),
                        p,
                    )
                    .into_any_element()
                } else {
                    // `flex flex-col gap-3`: cifras (`gap-x-6 gap-y-1 text-sm text-muted`, `sw-figure text-2xl`)
                    // y la lista de etapas (`gap-1.5`).
                    let figure = |value: String, label: &'static str| {
                        div().flex().items_baseline().gap(px(4.0)).child(sw_figure(value, 24.0, p.fg)).child(div().text_sm().text_color(p.muted).child(label))
                    };
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .gap_x(px(24.0))
                                .gap_y(px(4.0))
                                .child(figure(open_leads.len().to_string(), "abiertos"))
                                .child(figure(schwarck_core::models::money(val, "USD"), "en juego"))
                                .children((won + lost > 0).then(|| figure(format!("{}%", ((won as f64 / (won + lost) as f64) * 100.0).round() as u32), "ganados"))),
                        )
                        .child(div().flex().flex_col().gap(px(6.0)).children(stage_counts.into_iter().map(|(st, lbl, n)| {
                            funnel_stage_row(ElementId::Name(format!("hp-st-row-{st}").into()), lbl, n, n as f32 / max_stage as f32, p.accent, p).on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.go_section(Section::Leads, cx);
                                }
                            }))
                        })))
                        .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 11. Proyectos en curso (tarjetas de estudio: cliente + hitos + siguiente tarea + Play + Facturar) ── */
        "projects" => {
            let active_prj: Vec<_> = app
                .snapshot
                .projects
                .iter()
                .filter(|pr| pr.status == "active" || pr.status == "pending")
                .take(4)
                .collect();

            let act = widget_header_with_ctx(
                "projects",
                editing,
                Some(
                    widget_more_link("hw-more-prj", "Proyectos", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Proyectos, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            widget_pro(
                "Proyectos en curso",
                None,
                act,
                false,
                if active_prj.is_empty() {
                    empty_state(
                        IconName::Folder,
                        "Sin proyectos en curso",
                        "Los proyectos activos, con su avance y lo que falta por cobrar, salen aquí.",
                        None,
                        p,
                    )
                    .into_any_element()
                } else {
                    div()
                        .w_full()
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .gap(px(10.0))
                        .child(div().flex().flex_col().gap(px(10.0)).children(active_prj.into_iter().map(|pr| {
                            let prj_tasks: Vec<_> = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id).collect();
                            let tot = prj_tasks.len();
                            let dn = prj_tasks.iter().filter(|t| t.status == "done").count();
                            let next_task = prj_tasks.iter().find(|t| t.status != "done").copied();
                            let cust_nm = app
                                .snapshot
                                .customers
                                .iter()
                                .find(|c| c.id == pr.customer_id)
                                .map(|c| c.name.as_str())
                                .unwrap_or("Proyecto interno");

                            let prj_entries: Vec<_> = app.snapshot.time_entries.iter().filter(|e| e.project_id == pr.id).collect();
                            let work = app.work();
                            let mins: f64 = prj_entries.iter().map(|e| work.entry_minutes(e)).sum();
                            let unbilled_usd: f64 =
                                prj_entries.iter().filter(|e| work.is_unbilled(e)).map(|e| work.entry_value(e)).sum();
                            let prj_due: f64 = app
                                .snapshot
                                .docs
                                .iter()
                                .filter(|d| d.project_id == pr.id && d.doc_type == "invoice" && d.status != "void")
                                .map(|d| doc_total_num(d).2)
                                .sum();
                            let pct = if tot > 0 { (dn as f32 / tot as f32) * 100.0 } else { 0.0 };
                            let segs = tot.clamp(4, 7);
                            let done_segs = if tot > 0 { ((dn * segs) / tot).min(segs) } else { 0 };
                            let tone = if pct >= 99.5 { Tone::Success } else { Tone::Accent };
                            let is_timing_prj = app.timer_is_running()
                                && app.running_entry().is_some_and(|e| e.project_id == pr.id);
                            let pid_play = pr.id.clone();
                            let pid_bill = pr.id.clone();
                            let hover_b = p.fg.opacity(if p.dark { 0.18 } else { 0.14 });

                            div()
                                .id(ElementId::Name(format!("hw-prj-{}", pr.id).into()))
                                .p(px(12.0))
                                .rounded(px(18.0))
                                .bg(p.surface_secondary)
                                .border_1()
                                .border_color(p.border)
                                .cursor_pointer()
                                .hover(move |s| s.border_color(hover_b).bg(p.surface_tertiary.opacity(0.65)))
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.go_section(Section::Proyectos, cx);
                                    }
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(9.0))
                                // Fila 1: icono + nombre + cliente + estado + %
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .items_center()
                                                .gap(px(9.0))
                                                .child(
                                                    div()
                                                        .w(px(32.0))
                                                        .h(px(32.0))
                                                        .flex_none()
                                                        .rounded(px(10.0))
                                                        .bg(p.tone_soft_bg(tone))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(icon(IconName::Folder, 15.0, p.tone_fg(tone))),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .child(div().min_w_0().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(pr.name.clone()))
                                                                .child(tag_chip(crate::forms::project_status(&pr.status), p)),
                                                        )
                                                        .child(div().text_xs().text_color(p.muted).child(if !pr.due_date.is_empty() {
                                                            format!("{cust_nm} · entrega {}", short_day_es(&pr.due_date, &today))
                                                        } else {
                                                            cust_nm.to_string()
                                                        })),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .child(soft_chip(format!("{:.0}%", pct), tone, p))
                                                .child(
                                                    icon_button(
                                                        ElementId::Name(format!("hw-prj-pl-{}", pr.id).into()),
                                                        if is_timing_prj { IconName::Pause } else { IconName::Play },
                                                        if is_timing_prj { BtnVariant::Primary } else { BtnVariant::Ghost },
                                                        BtnSize::Xs,
                                                        p,
                                                    )
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        if !this.home_editing {
                                                            if is_timing_prj {
                                                                this.pause_or_resume_timer(cx);
                                                            } else {
                                                                this.start_timer_for(None, Some(pid_play.clone()), cx);
                                                            }
                                                        }
                                                    })),
                                                ),
                                        ),
                                )
                                // Fila 2: barra segmentada por hitos
                                .child(milestone_progress_bar(segs, done_segs, pct, tone, p))
                                // Fila 3: siguiente tarea / hito activo
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(6.0))
                                        .rounded(px(11.0))
                                        .bg(p.surface)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(icon(
                                                    if next_task.is_some() { IconName::ListCheck } else { IconName::CircleCheck },
                                                    12.0,
                                                    if next_task.is_some() { p.accent_soft_fg } else { p.success },
                                                ))
                                                .child(div().text_xs().text_color(p.fg).child(match next_task {
                                                    Some(t) => format!("Siguiente: {}", t.title),
                                                    None if tot > 0 => "Todos los hitos completados".into(),
                                                    None => "Sin tareas creadas todavía".into(),
                                                })),
                                        )
                                        .children(next_task.filter(|t| !t.due_date.is_empty()).map(|t| {
                                            div().text_xs().text_color(p.muted).child(short_day_es(&t.due_date, &today))
                                        })),
                                )
                                // Fila 4: tira de 3 métricas + botón Facturar si hay horas sin facturar
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(10.0))
                                                .text_xs()
                                                .text_color(p.muted)
                                                .child(format!("Hitos {dn}/{tot}"))
                                                .child(format!("{:.1} h", (mins as f64 / 60.0 * 10.0).round() / 10.0))
                                                .child(if prj_due > 0.01 {
                                                    format!("${prj_due:.0} por cobrar")
                                                } else if pr.budget > 0.01 {
                                                    format!("Presup. ${:.0}", pr.budget)
                                                } else {
                                                    format!("${:.0}/h", pr.rate)
                                                }),
                                        )
                                        .children((unbilled_usd > 0.5
                                            // Sin «Facturar» en un espacio sin facturación (GTC).
                                            && schwarck_core::spaces::invoicing_allowed(&app.spaces, &schwarck_core::spaces::Spaced::space_id(pr))).then(|| {
                                            hero_button_icon(
                                                ElementId::Name(format!("hw-prj-bl-{}", pr.id).into()),
                                                IconName::Receipt,
                                                format!("Facturar ${unbilled_usd:.0}"),
                                                BtnVariant::Secondary,
                                                p,
                                            )
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                if !this.home_editing {
                                                    this.bill_project_hours(&pid_bill, cx);
                                                }
                                            }))
                                        })),
                                )
                        })))
                        .child(
                            div()
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(p.separator)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().text_color(p.muted).child(format!("{} proyectos en el estudio", app.snapshot.projects.len())))
                                .child(
                                    hero_button_icon("hw-prj-foot", IconName::Plus, "Proyecto", BtnVariant::Tertiary, p)
                                        .on_click(cx.listener(|this, _ev, w, cx| {
                                            if !this.home_editing {
                                                this.open_modal(ModalKind::NewProject, w, cx);
                                            }
                                        })),
                                ),
                        )
                        .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 12. Próximos días (paridad 1:1 con `widgets.jsx:520-556` + navegación exacta) ── */
        "upcoming" => {
            // `Proximo` de `widgets.jsx`: facturas con saldo que vencen, tareas abiertas, seguimientos
            // de oportunidades abiertas y publicaciones sin publicar de los próximos 14 días.
            #[derive(Clone)]
            enum UpTarget {
                Doc(String),
                Task(String),
                Lead(String),
                Post(String),
            }
            let end_iso = schwarck_core::models::add_days_iso(&today, 14);
            let in_14 = |d: &str| !d.is_empty() && d >= today.as_str() && d <= end_iso.as_str();
            let customers = &app.snapshot.customers;

            let mut items: Vec<(String, IconName, Tone, String, UpTarget)> = Vec::new();
            for d in app.snapshot.docs.iter().filter(|d| d.doc_type == "invoice") {
                if let Some(ref due) = d.due_date
                    && in_14(due)
                    && d.totals().due > 0.004
                {
                    items.push((
                        due.clone(),
                        IconName::CircleDollar,
                        Tone::Warning,
                        format!("Vence {} de {}", d.number, d.customer_name(customers)),
                        UpTarget::Doc(d.id.clone()),
                    ));
                }
            }
            for t in &app.snapshot.tasks {
                if t.status != "done" && in_14(&t.due_date) {
                    let title = if t.title.trim().is_empty() { "Tarea sin título".to_string() } else { t.title.clone() };
                    items.push((t.due_date.clone(), IconName::ListCheck, Tone::Accent, title, UpTarget::Task(t.id.clone())));
                }
            }
            for l in &app.snapshot.leads {
                if schwarck_core::models::is_open_stage(&l.stage)
                    && let Some(ref na) = l.next_at
                    && in_14(na)
                {
                    items.push((
                        na.clone(),
                        IconName::Funnel,
                        Tone::Success,
                        format!("Seguimiento: {}", l.display_name()),
                        UpTarget::Lead(l.id.clone()),
                    ));
                }
            }
            for po in &app.snapshot.posts {
                if in_14(&po.date) && po.status != "published" {
                    let title = if po.title.is_empty() { "Publicación".to_string() } else { po.title.clone() };
                    items.push((po.date.clone(), IconName::Megaphone, Tone::Purple, title, UpTarget::Post(po.id.clone())));
                }
            }
            // `sort((a, b) => a.date.localeCompare(b.date))` es estable: dentro del día queda el orden de arriba.
            items.sort_by(|a, b| a.0.cmp(&b.0));
            let mut days: Vec<String> = Vec::new();
            for it in &items {
                if days.last() != Some(&it.0) && !days.contains(&it.0) {
                    days.push(it.0.clone());
                }
            }
            days.truncate(6);

            let act = widget_header_with_ctx("upcoming", editing, None, p, cx);

            widget_pro(
                "Próximos días",
                None,
                act,
                false,
                if items.is_empty() {
                    empty_state(
                        IconName::Calendar,
                        "Dos semanas tranquilas",
                        "Vencimientos, tareas, seguimientos y publicaciones de los próximos 14 días salen aquí.",
                        None,
                        p,
                    )
                    .into_any_element()
                } else {
                    // `<ol className="flex flex-col gap-3">` con la columna del día `w-16 text-xs font-medium text-muted`.
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .children(days.into_iter().enumerate().map(|(di, day)| {
                            let lbl = short_day_es(&day, &today);
                            let day_items: Vec<_> = items.iter().filter(|i| i.0 == day).cloned().collect();
                            div()
                                .flex()
                                .gap(px(12.0))
                                .child(div().w(px(64.0)).flex_none().pt(px(2.0)).text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(lbl))
                                .child(div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(4.0)).children(day_items.into_iter().enumerate().map(
                                    |(ii, (_, ico, tone, txt, target))| {
                                        div()
                                            .id(ElementId::Name(format!("hu-{di}-{ii}").into()))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .text_sm()
                                            .text_color(p.fg)
                                            .hover(|s| s.underline())
                                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                                if this.home_editing {
                                                    return;
                                                }
                                                match &target {
                                                    UpTarget::Doc(id) => this.open_doc(id, cx),
                                                    UpTarget::Task(id) => this.open_task_page(id, cx),
                                                    UpTarget::Lead(id) => this.open_lead(id, window, cx),
                                                    UpTarget::Post(id) => this.mk_open_post(id, cx),
                                                }
                                            }))
                                            .child(icon(ico, 14.0, p.tone_fg(tone)))
                                            .child(div().flex_1().min_w(px(0.0)).truncate().child(txt))
                                    },
                                )))
                        }))
                        .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 13. Documentos recientes (`widgets.jsx:558-583`) ─────────────── */
        "docs" => {
            let mut recent: Vec<&DocRecord> = app.snapshot.docs.iter().collect();
            recent.sort_by(|a, b| {
                let ka = if a.updated_at.is_empty() { a.issue_date.as_str() } else { a.updated_at.as_str() };
                let kb = if b.updated_at.is_empty() { b.issue_date.as_str() } else { b.updated_at.as_str() };
                kb.cmp(ka)
            });

            let act = widget_header_with_ctx(
                "docs",
                editing,
                Some(
                    widget_more_link("hw-more-docs", "Facturas", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Facturas, cx)))
                        .into_any_element(),
                ),
                p,
                cx,
            );

            widget_pro(
                "Documentos recientes",
                None,
                act,
                true,
                if recent.is_empty() {
                    empty_state(
                        IconName::FileText,
                        "Sin documentos",
                        "Facturas, cotizaciones y propuestas recientes salen aquí.",
                        Some(
                            hero_button("hw-docs-new", "Nueva factura", BtnVariant::Primary, p)
                                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewDoc("invoice"), w, cx)))
                                .into_any_element(),
                        ),
                        p,
                    )
                    .into_any_element()
                } else {
                    div().w_full().h_full().flex().flex_col().justify_between().gap(px(8.0)).child(
                        div().flex().flex_col().gap(px(2.0)).children(recent.into_iter().take(6).map(|d| {
                            let tot = d.totals().total;
                            let did = d.id.clone();
                            let cust = d.customer_name(&app.snapshot.customers);
                            let num = if d.number.is_empty() { "Borrador" } else { d.number.as_str() };
                            div()
                                .id(ElementId::Name(format!("hd-rec-{}", d.id).into()))
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(14.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_secondary))
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.open_doc_editor(&did, cx);
                                    }
                                }))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon(IconName::FileText, 15.0, p.muted))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(cust))
                                        .child(div().truncate().text_xs().text_color(p.muted).child(format!("{num} · {}", schwarck_core::models::short_date_es(&d.issue_date)))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_end()
                                        .gap(px(3.0))
                                        .child(div().text_sm().text_color(p.fg).child(schwarck_core::models::money(tot, &d.currency)))
                                        .child(tag_chip(crate::forms::doc_status(&d.computed_status()), p)),
                                )
                        })),
                    )
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 14. Notas rápidas (`widgets.jsx:500-518`) ────────────────────── */
        "notes" => {
            let act = widget_header_with_ctx("notes", editing, None, p, cx);
            // `TextArea rows={7}` con `min-h-40 resize-none border-0 bg-transparent shadow-none`: solo
            // queda el anillo de foco (`status-focused-field`).
            let focused = app.focused_input == Some(app.in_home_notes.entity_id());
            let area = div()
                .w_full()
                .min_h(px(160.0))
                .rounded(px(schwarck_ui::FIELD_RADIUS))
                .px(px(2.0))
                .text_sm()
                .text_color(p.fg)
                .when(focused, |el| el.shadow(p.field_focus_ring()))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(Textarea::new(&app.in_home_notes).appearance(false));
            widget_pro("Notas", None, act, false, div().w_full().h_full().child(area), p).into_any_element()
        }

        /* ── Las funciones nuevas: conversaciones, marketing, portal, Claude, espacios, copia y conexiones ── */
        "chat" | "mk_week" | "campaigns" | "portal" | "claude" | "spaces" | "backup" | "health" => feature_widget(app, slot.id.as_str(), editing, p, cx),

        /* ── 15. Lo último que pasó (`Actividad`: `activity(8)` en un `Timeline`) ── */
        _ => {
            use schwarck_core::inicio::{FeedLink, activity, rel_day};
            let s = &app.snapshot;
            let feed = activity(&s.docs, &s.expenses, &s.vendors, &s.customers, &s.leads, 8);
            let last_idx = feed.len().saturating_sub(1);
            let act = widget_header_with_ctx("activity", editing, None, p, cx);

            widget_pro(
                "Lo último que pasó",
                None,
                act,
                false,
                if feed.is_empty() {
                    empty_state(IconName::FileText, "Todavía no hay movimiento", "Cobros, facturas, firmas, gastos y clientes nuevos salen aquí.", None, p).into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .children(feed.into_iter().enumerate().map(|(i, item)| {
                            // `KIND_ICON` y `KIND_COLOR` de `home/widgets.jsx`.
                            let (ico, tone) = match item.kind {
                                "in" => (IconName::CircleDollar, Tone::Success),
                                "ok" => (IconName::CircleCheck, Tone::Success),
                                "out" => (IconName::Wallet, Tone::Warning),
                                "person" => (IconName::Person, Tone::Default),
                                "lead" => (IconName::Funnel, Tone::Accent),
                                _ => (IconName::FileText, Tone::Default),
                            };
                            let ev = TimelineEvent { icon: ico, tone, title: item.text.clone(), description: None, trailing: rel_day(&item.date, &today) };
                            let link = item.link.clone();
                            hero_timeline_row(ElementId::Name(format!("ha-ev-{i}").into()), &ev, i == last_idx, p).on_click(cx.listener(
                                move |this, _ev, window, cx| {
                                    if this.home_editing {
                                        return;
                                    }
                                    match &link {
                                        FeedLink::Doc(id) => this.open_doc(id, cx),
                                        FeedLink::Customer(id) => this.open_customer(id, cx),
                                        FeedLink::Lead(id) => this.open_lead(id, window, cx),
                                        FeedLink::Expenses => this.go_section(Section::Gastos, cx),
                                    }
                                },
                            ))
                        }))
                        .into_any_element()
                },
                p,
            )
            .into_any_element()
        }
    }
}

/* ── 2. VENTAS 1:1: Leads (Embudo DnD + Lista + Análisis), Clientes, Documentos (SalesCharts + Filtros), Catálogo ── */

#[derive(Clone)]
struct DraggedLeadCard {
    id: String,
    name: SharedString,
}

struct LeadDragPreview {
    name: SharedString,
    p: Palette,
}

impl Render for LeadDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(14.0))
            .py(px(9.0))
            .rounded(px(16.0))
            .bg(self.p.overlay)
            .border_2()
            .border_color(self.p.accent)
            .shadow(self.p.overlay_shadow())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(icon(IconName::Funnel, 14.0, self.p.accent_soft_fg))
            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(self.p.fg).child(self.name.clone()))
    }
}

/// Leyenda de `DonutChart` con `format={(x) => String(x)}` (`charts.jsx:392-404`): `gap-1.5`, fila
/// `rounded-lg px-1.5 py-1 text-sm`, muestra de color `size-2.5 rounded-[3px]`, cifra y «N %» en `w-10`.
/// Pasar por encima enfoca el tramo (`focus` elige el campo del estado).
fn donut_count_rows(
    prefix: &'static str,
    parts: &[DonutPart],
    active: Option<usize>,
    focus: fn(&mut SchwarckApp) -> &mut Option<usize>,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Vec<AnyElement> {
    let folded = fold_parts(parts, 5, p);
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
                .gap(px(8.0))
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .text_sm()
                .when(active == Some(i), |d| d.bg(p.surface_secondary))
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    let slot = focus(this);
                    if *h && *slot != Some(i) {
                        *slot = Some(i);
                        cx.notify();
                    }
                }))
                .child(div().flex_none().size(px(10.0)).rounded(px(3.0)).bg(col))
                .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.fg).child(label))
                .child(div().flex_none().text_color(p.fg).child(format!("{val:.0}")))
                .child(div().flex_none().w(px(40.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct} %")))
                .into_any_element()
        })
        .collect()
}

/// `FollowChip` de `Leads.jsx:93`: reloj y `followText`, rojo si ya pasó y ámbar si es hoy; solo
/// en las etapas abiertas.
pub fn lead_follow_chip(l: &schwarck_core::models::Lead, today: &str, p: Palette) -> Option<gpui::Div> {
    let d = l.next_at.as_deref().filter(|d| !d.is_empty())?;
    if !l.is_open() {
        return None;
    }
    let tone = if d < today {
        Tone::Danger
    } else if d == today {
        Tone::Warning
    } else {
        Tone::Default
    };
    Some(hero_chip(schwarck_core::models::follow_text(d, today), tone, ChipVariant::Soft, Some(IconName::Clock), false, p))
}

/// Atribución de `LeadCard`: la campaña (o la marca) de la que vino.
fn lead_attribution(app: &SchwarckApp, l: &schwarck_core::models::Lead) -> Option<String> {
    (!l.campaign_id.is_empty())
        .then(|| app.snapshot.campaigns.iter().find(|c| c.id == l.campaign_id).map(|c| c.name.clone()))
        .flatten()
        .filter(|n| !n.is_empty())
}

/// Tarjeta del embudo: `LeadCard` (`Leads.jsx:179-207`) dentro de la tarjeta de `Kanban.jsx:262-310`
/// (`rounded-[1.25rem] bg-surface shadow`, `cursor-grab`) con el «⋮» de `top-2 right-2` que aparece
/// al pasar por encima: «Abrir», lo de «Ganado» y «Mover a…» con el icono de cada columna.
fn lead_kanban_card(
    app: &SchwarckApp,
    l: &schwarck_core::models::Lead,
    st: &'static str,
    today: &str,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let lid_open = l.id.clone();
    let lid_drag = l.id.clone();
    let lid_menu = l.id.clone();
    let name = l.display_name();
    let group: SharedString = format!("ld-card-g-{}", l.id).into();
    let menu_open = app.lead_card_menu.as_deref() == Some(l.id.as_str());
    let sub = if !l.interest.trim().is_empty() {
        l.interest.clone()
    } else {
        Some(crate::forms::lead_source_label(&l.source)).filter(|s| !s.is_empty()).unwrap_or_else(|| "—".into())
    };
    let source = Some(crate::forms::lead_source_label(&l.source)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Otro".into());
    let value = (l.value > 0.0 && (l.currency.is_empty() || l.currency == "USD")).then(|| schwarck_core::models::money(l.value, "USD"));

    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(12.0))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .items_center()
                .gap(px(8.0))
                .pr(px(24.0))
                .child(person_avatar(&name, p))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name.clone()))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .children(value.map(|v| div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(v)))
                .child(hero_chip(source, Tone::Default, ChipVariant::Tertiary, None, false, p))
                .children(lead_attribution(app, l).map(|a| hero_chip(a, Tone::Accent, ChipVariant::Soft, None, false, p)))
                .children(lead_follow_chip(l, today, p)),
        );

    // «⋮»: `Button isIconOnly size="sm" variant="tertiary" className="size-7 min-w-7 bg-surface/90"`.
    let mut dots = div()
        .absolute()
        .top(px(8.0))
        .right(px(8.0))
        .opacity(if menu_open { 1.0 } else { 0.0 })
        .group_hover(group.clone(), |s| s.opacity(1.0))
        .child(
            div()
                .id(ElementId::Name(format!("ld-card-dots-{}", l.id).into()))
                .size(px(28.0))
                .rounded_full()
                .bg(p.surface.opacity(0.9))
                .hover(move |s| s.bg(p.default_hover))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    cx.stop_propagation();
                    this.active_combobox = None;
                    this.lead_row_menu = None;
                    this.lead_card_menu = if this.lead_card_menu.as_deref() == Some(lid_menu.as_str()) {
                        None
                    } else {
                        this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                        Some(lid_menu.clone())
                    };
                    cx.notify();
                }))
                .child(icon(IconName::EllipsisVertical, 14.0, p.fg)),
        );

    if menu_open {
        let mut items: Vec<AnyElement> = Vec::new();
        let lid_a = l.id.clone();
        items.push(
            dropdown_item(ElementId::Name(format!("ldc-open-{}", l.id).into()), None, "Abrir", None, None, false, p)
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.lead_card_menu = None;
                    this.open_lead(&lid_a, window, cx);
                }))
                .into_any_element(),
        );
        if l.stage == "won" {
            let lid_onb = l.id.clone();
            items.push(
                dropdown_item(ElementId::Name(format!("ldc-onb-{}", l.id).into()), Some(IconName::Rocket), "Onboarding 1-clic", None, None, false, p)
                    .on_click(cx.listener(move |this, _ev, window, cx| this.open_lead_onboarding(&lid_onb, window, cx)))
                    .into_any_element(),
            );
            if l.converted_customer_id.as_deref().is_none_or(str::is_empty) {
                let lid_cus = l.id.clone();
                items.push(
                    dropdown_item(ElementId::Name(format!("ldc-cus-{}", l.id).into()), Some(IconName::PersonPlus), "Solo pasar a cliente", None, None, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.lead_only_to_customer(&lid_cus, true, cx)))
                        .into_any_element(),
                );
            }
        }
        items.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
        for &(to, to_lbl, _) in schwarck_core::models::LEAD_STAGES.iter().filter(|s| s.0 != st) {
            let lid_mv = l.id.clone();
            items.push(
                dropdown_item(
                    ElementId::Name(format!("ldc-mv-{}-{to}", l.id).into()),
                    Some(crate::forms::lead_stage_icon(to)),
                    format!("Mover a {to_lbl}"),
                    None,
                    None,
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, window, cx| this.request_lead_stage(&lid_mv, to, window, cx)))
                .into_any_element(),
            );
        }
        dots = dots.child(div().absolute().top(px(32.0)).right(px(0.0)).child(context_menu_popover_flip(app.context_menu_seq, None, items, 208.0, 32.0, p)));
    }

    div()
        .id(ElementId::Name(format!("ld-card-{}", l.id).into()))
        .group(group)
        .relative()
        .w_full()
        .rounded(px(20.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .cursor_grab()
        .on_click(cx.listener(move |this, _ev, window, cx| {
            this.lead_card_menu = None;
            this.open_lead(&lid_open, window, cx);
        }))
        .on_drag(DraggedLeadCard { id: lid_drag, name: name.into() }, move |d, _pos, _w, cx| cx.new(|_| LeadDragPreview { name: d.name.clone(), p }))
        .child(body)
        .child(dots).pressable(None, 20.0, p)
        .into_any_element()
}

pub fn render_leads(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let today = today_iso();
    let q = crate::forms::plain(app.in_ventas_search.read(cx).value().trim());
    let all = &app.snapshot.leads;
    let stages_picked = app.leads_filter_stages.len();
    let src_filter = app.leads_filter_source.as_deref();
    let filtered: Vec<_> = all
        .iter()
        .filter(|l| {
            // `plain(`${name} ${company} ${email} ${phone} ${interest}`).includes(q)`.
            let ok_q = q.is_empty() || crate::forms::plain(&format!("{} {} {} {} {}", l.name, l.company, l.email, l.phone, l.interest)).contains(&q);
            if !ok_q {
                return false;
            }
            if stages_picked > 0 && !app.leads_filter_stages.contains(l.stage.as_str()) {
                return false;
            }
            if let Some(sf) = src_filter {
                if crate::forms::lead_source_key(&l.source) != Some(sf) {
                    return false;
                }
            }
            true
        })
        .collect();

    let open_all: Vec<_> = all.iter().filter(|l| l.is_open()).collect();
    // `sumLeads(open, true)`: ponderado por la probabilidad y solo en la moneda base.
    let in_base = |l: &schwarck_core::models::Lead| l.currency.is_empty() || l.currency == "USD";
    let weighted_sum: f64 = open_all.iter().filter(|l| in_base(l)).map(|l| l.value * l.prob() as f64 / 100.0).sum();
    let weighted_other = open_all.iter().filter(|l| !in_base(l)).count();
    let due_today = all.iter().filter(|l| l.is_due(&today)).count();

    // El contador va aquí, sin una línea propia: cuántos hay y, filtrando, cuántos se ven.
    let filtering = stages_picked > 0 || src_filter.is_some() || !q.is_empty();
    let subtitle = format!(
        "{} leads · {} abiertos · {} en el embudo (ponderado){}{}",
        all.len(),
        open_all.len(),
        schwarck_core::models::money(weighted_sum, "USD"),
        if due_today > 0 { format!(" · {due_today} para hoy") } else { String::new() },
        if filtering && app.leads_view != 2 { format!(" · se ven {} de {}", filtered.len(), all.len()) } else { String::new() }
    );

    // `periodRange('month')`: del día 1 a hoy, y el mismo tramo del mes pasado.
    let from = format!("{}-01", &today[..7]);
    let last_prev = schwarck_core::models::add_days_iso(&from, -1);
    let same_day = format!("{}{}", &last_prev[..7], &today[7..]);
    let prev_from = format!("{}-01", &last_prev[..7]);
    let prev_to = if same_day < last_prev { same_day } else { last_prev.clone() };
    let within = |iso: &str, a: &str, b: &str| !iso.is_empty() && iso >= a && iso <= b;
    let day = |iso: &str| iso.get(..10).unwrap_or(iso).to_string();
    let now_new = all.iter().filter(|l| within(&l.created_on, &from, &today)).count();
    let prev_new = all.iter().filter(|l| within(&l.created_on, &prev_from, &prev_to)).count();
    let won_in = |l: &&schwarck_core::models::Lead, a: &str, b: &str| l.stage == "won" && within(&day(&l.won_at), a, b);
    let now_won = all.iter().filter(|l| won_in(l, &from, &today)).count();
    let prev_won = all.iter().filter(|l| won_in(l, &prev_from, &prev_to)).count();
    // `change(now, before)`: null si antes no había nada con qué comparar.
    let change = |now: usize, before: usize| (before > 0).then(|| (now as f64 - before as f64) / before as f64);
    let won_n = all.iter().filter(|l| l.stage == "won").count();
    let closed_n = all.iter().filter(|l| l.stage == "won" || l.stage == "lost").count();
    let conv_txt = if closed_n > 0 { format!("{} %", ((won_n as f64 / closed_n as f64) * 100.0).round() as u32) } else { "—".into() };

    // Los mini widgets de Análisis, debajo del título, para verlos desde Embudo y Lista.
    let delta_txt = |now: usize, before: usize| match change(now, before) {
        Some(d) => format!("{}{} % vs. el mes pasado", if d >= 0.0 { "+" } else { "" }, (d * 100.0).round() as i64),
        None => "Sin datos del mes pasado".to_string(),
    };
    let delta_tone = |now: usize, before: usize| change(now, before).map(|d| if d > 0.0 { Tone::Success } else if d < 0.0 { Tone::Danger } else { Tone::Default });
    let mut new_stat = crate::shared::MiniStat::new("Nuevos este mes", now_new.to_string(), delta_txt(now_new, prev_new));
    if let Some(t) = delta_tone(now_new, prev_new) {
        new_stat = new_stat.tone(t);
    }
    let mini = crate::shared::mini_stats(
        "ld-mini",
        vec![
            new_stat,
            crate::shared::MiniStat::new("Ganados este mes", now_won.to_string(), delta_txt(now_won, prev_won)),
            crate::shared::MiniStat::new("Conversión", conv_txt.clone(), format!("{closed_n} cerrados")),
            crate::shared::MiniStat::new(
                "Valor del embudo",
                schwarck_core::models::money(weighted_sum, "USD"),
                if due_today > 0 { format!("{due_today} con paso para hoy") } else { "Ponderado por la probabilidad".into() },
            ),
        ],
        app.view_w,
        p,
    );

    let view_idx = app.leads_view.min(2);
    let view_tabs = sliding_tabs(
        &app.tabs_reg,
        "leads-view-tabs",
        view_idx,
        TabsVariant::Track,
        vec![
            tab_item("ld-tab-k", None, "Embudo", view_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.set_leads_view(0, cx);
                }))
                .into_any_element(),
            tab_item("ld-tab-l", None, "Lista", view_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.set_leads_view(1, cx);
                }))
                .into_any_element(),
            tab_item("ld-tab-a", None, "Análisis", view_idx == 2, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.set_leads_view(2, cx);
                }))
                .into_any_element(),
        ],
        p,
    );

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(24.0))
        .child(page_header(
            "VENTAS",
            "Leads",
            subtitle,
            Some(
                hero_button_md("ld-new", Some(IconName::Plus), "Nuevo lead", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if all.is_empty() {
        return page.child(empty_state(
            IconName::Funnel,
            "Todavía no hay leads",
            "Apunta a quien te escribe por Instagram, WhatsApp o la web, y lleva cada conversación hasta que sea cliente.",
            Some(
                hero_button_icon("ld-emp", IconName::Plus, "Nuevo lead", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewLead, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    let st_open = app.active_combobox == Some("leads-etapa");
    let src_open = app.active_combobox == Some("leads-fuente");

    let mut st_wrap = div().relative().child(
        data_grid_filter_button("ld-btn-st", IconName::Funnel, "Etapa", stages_picked > 0, stages_picked, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("leads-etapa", cx))),
    );
    if st_open {
        let items: Vec<AnyElement> = schwarck_core::models::LEAD_STAGES
            .iter()
            .map(|&(k, lbl, _)| {
                let on = app.leads_filter_stages.contains(k);
                dropdown_check_item(ElementId::Name(format!("ld-flt-st-{k}").into()), lbl, None, on, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_lead_stage_filter(k, cx)))
                    .into_any_element()
            })
            .collect();
        st_wrap = st_wrap.child(
            div()
                .absolute()
                .top(px(38.0))
                .right(px(0.0))
                .child(combobox_popover(app.combobox_seq, "Etapa", vec![], items, 224.0, p)),
        );
    }

    let src_btn_label = src_filter.map(schwarck_core::models::lead_source_label).unwrap_or_else(|| "Fuente".into());
    let mut src_wrap = div().relative().child(
        data_grid_filter_button("ld-btn-src", IconName::Globe, src_btn_label, src_filter.is_some(), 0, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("leads-fuente", cx))),
    );
    if src_open {
        let mut items: Vec<AnyElement> = vec![
            dropdown_check_item("ld-flt-src-all", "Todas las fuentes", None, src_filter.is_none(), p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_filter_source = None;
                    this.active_combobox = None;
                    this.selected_ids.clear();
                    cx.notify();
                }))
                .into_any_element(),
        ];
        for &(s, label) in crate::forms::LEAD_SOURCES {
            let on = src_filter == Some(s);
            items.push(
                dropdown_check_item(ElementId::Name(format!("ld-flt-src-{s}").into()), label, None, on, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.leads_filter_source = Some(s.to_string());
                        this.active_combobox = None;
                        this.selected_ids.clear();
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        src_wrap = src_wrap.child(
            div()
                .absolute()
                .top(px(38.0))
                .right(px(0.0))
                .child(combobox_popover(app.combobox_seq, "Fuente", vec![], items, 224.0, p)),
        );
    }

    // Embudo y Lista: los filtros, «Quitar filtros» y el buscador van a la derecha de las pestañas,
    // en la misma fila (pedido de Alan). Análisis mira todos los leads y no lleva controles.
    let has_filters = stages_picked > 0 || src_filter.is_some() || !q.is_empty();
    let mut controls: Vec<AnyElement> = Vec::new();
    if view_idx != 2 {
        controls.push(st_wrap.into_any_element());
        controls.push(src_wrap.into_any_element());
        if has_filters {
            controls.push(
                hero_button("ld-clr-all", "Quitar filtros", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, w, cx| {
                        this.leads_filter_stages.clear();
                        this.leads_filter_source = None;
                        this.in_ventas_search.update(cx, |s, cx| s.set_value("", w, cx));
                        this.selected_ids.clear();
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        controls.push(ventas_search_field(app, "ld-q-clr", 240.0, p, cx).into_any_element());
    }
    let toolbar = crate::shared::tabs_row("ld-toolbar", view_tabs, controls);

    let body: AnyElement = match view_idx {
        /* ── Embudo (`Leads.jsx:214-259` + `Kanban.jsx`): una columna de 264 px por etapa ── */
        0 => {
            let cols: Vec<AnyElement> = schwarck_core::models::LEAD_STAGES
                .iter()
                .map(|&(st, lbl, _)| {
                    let (_, tone) = crate::forms::lead_stage(st);
                    // `getColumn`: una etapa desconocida cae en «Nuevo» (`stageOf`).
                    let stage_leads: Vec<_> = filtered
                        .iter()
                        .copied()
                        .filter(|l| {
                            l.stage == st || (st == "new" && !schwarck_core::models::LEAD_STAGES.iter().any(|s| s.0 == l.stage))
                        })
                        .collect();
                    // `sumLeads(...)` sin ponderar: solo lo que está en la moneda base.
                    let col_sum: f64 = stage_leads.iter().filter(|l| l.currency.is_empty() || l.currency == "USD").map(|l| l.value).sum();
                    let meta = (col_sum > 0.0).then(|| SharedString::from(schwarck_core::models::money(col_sum, "USD")));

                    let cards: Vec<AnyElement> = stage_leads
                        .into_iter()
                        .map(|l| lead_kanban_card(app, l, st, &today, p, cx))
                        .collect();

                    kanban_column_pro(
                        ElementId::Name(format!("ld-col-{st}").into()),
                        lbl,
                        cards.len(),
                        meta,
                        crate::forms::lead_stage_icon(st),
                        tone,
                        264.0,
                        cards,
                        p,
                    )
                    .drag_over::<DraggedLeadCard>(move |style, _d, _w, _cx| style.border_2().border_color(p.accent.opacity(0.5)))
                    .on_drop(cx.listener(move |this, dragged: &DraggedLeadCard, window, cx| {
                        this.request_lead_stage(&dragged.id, st, window, cx);
                    }))
                    .into_any_element()
                })
                .collect();
            // `ScrollShadow orientation="horizontal" className="-mx-1 pb-3"` > `flex w-max gap-3 px-1`.
            scroll_shadow("leads-kanban-ss", div()
                .id("leads-kanban-scroll")
                .track_scroll(&app.kanban_scroll)
                .debug_selector(|| "leads-kanban-scroll".into())
                .w_full()
                .min_w(px(0.0))
                .flex()
                .overflow_x_scroll()
                .on_scroll(cx.listener(SchwarckApp::on_kanban_scroll))
                .pb(px(12.0))
                .child(div().debug_selector(|| "leads-kanban-cols".into()).flex().flex_none().items_start().gap(px(12.0)).px(px(4.0)).children(cols)), ScrollAxis::Horizontal, p.bg).handle(&app.kanban_scroll)
                .depth(crate::shared::BOARD_SHADOW)
                .into_any_element()
        }

        /* ── Lista (`List` de `Leads.jsx:261-333`): ordenable, por defecto «Siguiente paso» ↑ ── */
        1 => {
            use schwarck_core::models::{LEAD_STAGES, lead_source_key, lead_source_label, money, short_date_es};
            let (sort_col, dir) = app.leads_sort;
            // `STAGE_ORDER.indexOf(stage)`: una etapa desconocida va primero (−1).
            let stage_ix = |s: &str| LEAD_STAGES.iter().position(|x| x.0 == s).map(|i| i as i64).unwrap_or(-1);
            let next_key = |l: &schwarck_core::models::Lead| l.next_at.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "9999".into());
            let mut sorted: Vec<_> = filtered.into_iter().cloned().collect();
            sorted.sort_by(|a, b| {
                let ord = match sort_col {
                    "stage" => stage_ix(&a.stage).cmp(&stage_ix(&b.stage)),
                    "value" => a.value.partial_cmp(&b.value).unwrap_or(std::cmp::Ordering::Equal),
                    "next" => next_key(a).cmp(&next_key(b)),
                    "created" => a.created_on.cmp(&b.created_on),
                    _ => crate::forms::plain(&a.display_name()).cmp(&crate::forms::plain(&b.display_name())),
                };
                if dir == SortDir::Desc { ord.reverse() } else { ord }
            });

            let all_ids: Vec<String> = sorted.iter().map(|l| l.id.clone()).collect();
            let visible_sel_n = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
            let all_sel = !all_ids.is_empty() && visible_sel_n == all_ids.len();

            let sorted_by = |c: &str| (sort_col == c).then_some(dir);
            let headers = vec![
                div()
                    .w(px(40.0))
                    .flex()
                    .justify_center()
                    .child(
                        hero_checkbox(
                            "ld-sel-all",
                            "",
                            None,
                            if all_sel {
                                CheckState::Checked
                            } else if visible_sel_n > 0 {
                                CheckState::Indeterminate
                            } else {
                                CheckState::Unchecked
                            },
                            false,
                            false,
                            p,
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
                    )
                    .into_any_element(),
                grid_col_header("ld-s-nm", "Lead", None, false, sorted_by("name"), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_leads_sort("name", cx)))
                    .into_any_element(),
                grid_col_header("ld-s-st", "Etapa", Some(128.0), false, sorted_by("stage"), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_leads_sort("stage", cx)))
                    .into_any_element(),
                div()
                    .w(px(150.0))
                    .h(px(36.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child("Fuente")
                    .into_any_element(),
                grid_col_header("ld-s-val", "Valor", Some(128.0), true, sorted_by("value"), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_leads_sort("value", cx)))
                    .into_any_element(),
                grid_col_header("ld-s-nxt", "Siguiente paso", Some(236.0), false, sorted_by("next"), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_leads_sort("next", cx)))
                    .into_any_element(),
                grid_col_header("ld-s-cr", "Llegó", Some(96.0), false, sorted_by("created"), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_leads_sort("created", cx)))
                    .into_any_element(),
                div().w(px(48.0)).into_any_element(),
            ];

            let n_rows = sorted.len();
            let rows: Vec<AnyElement> = sorted
                .into_iter()
                .enumerate()
                .map(|(ri, l)| {
                    let lid_sel = l.id.clone();
                    let lid_open = l.id.clone();
                    let lid_menu = l.id.clone();
                    let lid_rclick = l.id.clone();
                    let is_sel = app.selected_ids.contains(&l.id);
                    let menu_open = app.lead_row_menu.as_deref() == Some(l.id.as_str());
                    let name = l.display_name();

                    let mut menu_cell = div()
                        .relative()
                        .w(px(48.0))
                        .flex()
                        .justify_end()
                        .child(
                            icon_button(ElementId::Name(format!("ld-m-{}", l.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.active_combobox = None;
                                    this.lead_row_menu = if this.lead_row_menu.as_deref() == Some(lid_menu.as_str()) {
                                        None
                                    } else {
                                        this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                                        Some(lid_menu.clone())
                                    };
                                    cx.notify();
                                })),
                        );

                    if menu_open {
                        let lid_f = l.id.clone();
                        let lid_adv = l.id.clone();
                        let lid_onb = l.id.clone();
                        let lid_conv = l.id.clone();
                        let lid_tod = l.id.clone();
                        let lid_del = l.id.clone();
                        let lname = name.clone();
                        let mut m_items: Vec<AnyElement> = vec![
                            dropdown_item(ElementId::Name(format!("ldm-op-{}", l.id).into()), Some(IconName::Funnel), "Abrir", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    this.lead_row_menu = None;
                                    this.open_lead(&lid_f, window, cx);
                                }))
                                .into_any_element(),
                        ];
                        if l.is_open() {
                            m_items.push(
                                dropdown_item(ElementId::Name(format!("ldm-adv-{}", l.id).into()), Some(IconName::ArrowRight), "Avanzar a la siguiente etapa", None, None, false, p)
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.advance_lead_stage(&lid_adv, window, cx);
                                    }))
                                    .into_any_element(),
                            );
                            m_items.push(
                                dropdown_item(ElementId::Name(format!("ldm-tod-{}", l.id).into()), Some(IconName::Calendar), "Siguiente paso: hoy", None, None, false, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.lead_row_menu = None;
                                        this.set_lead_followup(&lid_tod, Some(0), None, cx);
                                    }))
                                    .into_any_element(),
                            );
                        }
                        m_items.push(
                            dropdown_item(ElementId::Name(format!("ldm-onb-{}", l.id).into()), Some(IconName::Rocket), "Onboarding 1-clic", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    this.lead_row_menu = None;
                                    this.open_lead_onboarding(&lid_onb, window, cx);
                                }))
                                .into_any_element(),
                        );
                        if l.converted_customer_id.as_deref().is_none_or(str::is_empty) {
                            m_items.push(
                                dropdown_item(ElementId::Name(format!("ldm-conv-{}", l.id).into()), Some(IconName::PersonPlus), "Solo pasar a cliente", None, None, false, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.lead_row_menu = None;
                                        this.lead_only_to_customer(&lid_conv, false, cx);
                                    }))
                                    .into_any_element(),
                            );
                        }
                        m_items.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
                        m_items.push(
                            dropdown_item(ElementId::Name(format!("ldm-del-{}", l.id).into()), Some(IconName::TrashBin), "Eliminar", None, None, true, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.lead_row_menu = None;
                                    this.request_delete(
                                        ConfirmDelete {
                                            table: "crm_leads",
                                            ids: vec![lid_del.clone()],
                                            heading: format!("¿Eliminar a {lname}?"),
                                            message: "Se borra con todo lo anotado. No se puede deshacer.".into(),
                                            close_editor: false,
                                        },
                                        cx,
                                    );
                                }))
                                .into_any_element(),
                        );

                        menu_cell = menu_cell.child(
                            div()
                                .absolute()
                                .top(px(34.0))
                                .right(px(0.0))
                                .child(context_menu_popover_flip(app.context_menu_seq, Some(SharedString::from(name.clone())), m_items, 248.0, 36.0, p)),
                        );
                    }

                    let source = lead_source_key(&l.source).map(lead_source_label).unwrap_or_else(|| "Otro".into());
                    let sub = [&l.interest, &l.company].into_iter().find(|s| !s.trim().is_empty()).cloned().unwrap_or_else(|| "—".into());
                    let currency = if l.currency.is_empty() { "USD" } else { l.currency.as_str() };
                    data_grid_row_at(
                        ri,
                        n_rows,
                        ElementId::Name(format!("ld-row-{}", l.id).into()),
                        is_sel,
                        vec![
                            div()
                                .w(px(40.0))
                                .flex()
                                .justify_center()
                                .child(
                                    hero_checkbox(
                                        ElementId::Name(format!("ld-chk-{}", l.id).into()),
                                        "",
                                        None,
                                        if is_sel { CheckState::Checked } else { CheckState::Unchecked },
                                        false,
                                        false,
                                        p,
                                    )
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&lid_sel, cx))),
                                )
                                .into_any_element(),
                            // `Person` + nombre `font-medium` y, debajo, el interés o la empresa.
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(person_avatar(&name, p))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name.clone()))
                                        .child(div().truncate().text_xs().text_color(p.muted).child(sub)),
                                )
                                .into_any_element(),
                            div().w(px(128.0)).px(px(14.0)).child(tag_chip(crate::forms::lead_stage(&l.stage), p)).into_any_element(),
                            div()
                                .w(px(150.0))
                                .px(px(14.0))
                                .flex()
                                .flex_col()
                                .min_w(px(0.0))
                                .child(div().truncate().text_color(p.fg).child(source))
                                .children(lead_attribution(app, &l).map(|a| div().truncate().text_xs().text_color(p.muted).child(a)))
                                .into_any_element(),
                            div()
                                .w(px(128.0))
                                .px(px(14.0))
                                .flex()
                                .justify_end()
                                .text_color(p.fg)
                                // `leadValue`: solo lo que está en la moneda base.
                                .child(if l.value > 0.0 && currency == "USD" { money(l.value, currency) } else { "—".into() })
                                .into_any_element(),
                            div()
                                .w(px(236.0))
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .children(lead_follow_chip(&l, &today, p).map(|c| c.flex_none()))
                                .children((l.is_open() && !l.next_note.trim().is_empty()).then(|| {
                                    div().flex_1().min_w(px(0.0)).truncate().text_xs().text_color(p.muted).child(l.next_note.clone())
                                }))
                                .into_any_element(),
                            div().w(px(96.0)).px(px(14.0)).text_color(p.muted).child(short_date_es(&l.created_on)).into_any_element(),
                            menu_cell.into_any_element(),
                        ],
                        p,
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _ev, window, cx| this.open_lead(&lid_open, window, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                        cx.stop_propagation();
                        this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                        this.lead_row_menu = Some(lid_rclick.clone());
                        cx.notify();
                    }))
                    .into_any_element()
                })
                .collect();
            // `renderEmptyState`: la tabla se queda con su cabecera y avisa dentro.
            let rows = if rows.is_empty() {
                vec![div().w_full().p(px(24.0)).text_center().text_sm().text_color(p.muted).child("Ningún lead coincide.").into_any_element()]
            } else {
                rows
            };

            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(scroll_shadow("ld-list-ss", div().id("ld-list-x").w_full().overflow_x_scroll().child(div().min_w(px(720.0)).child(data_grid_shell(None, headers, rows, p))), ScrollAxis::Horizontal, p.surface).rounded(16.0))
                .into_any_element()
        }

        /* ── Análisis (`Analysis` de `Leads.jsx:335-429`) ───────────────────── */
        _ => {
            use schwarck_core::models::{LEAD_STAGES, OPEN_STAGES, lead_source_key, lead_source_label};
            // Mes a mes (`monthKeys(12)`): los que entraron y los que se ganaron.
            let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|m| m.label.clone()).collect();
            let new_by_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| all.iter().filter(|l| l.created_on.starts_with(&m.key)).count() as f64).collect();
            let won_by_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| all.iter().filter(|l| l.stage == "won" && l.won_at.starts_with(&m.key)).count() as f64).collect();

            let hover_cols: Vec<AnyElement> = (0..labels.len())
                .map(|i| {
                    div()
                        .id(ElementId::Name(format!("la-hv-{i}").into()))
                        .flex_1()
                        .h_full()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if *hovered && this.leads_analysis_chart_focus != Some(i) {
                                this.leads_analysis_chart_focus = Some(i);
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                })
                .collect();

            // `reached`: hasta qué etapa llegó cada lead (los perdidos, hasta la que tenían).
            let reached = |l: &schwarck_core::models::Lead| -> usize {
                match l.stage.as_str() {
                    "won" => OPEN_STAGES.len(),
                    "lost" => OPEN_STAGES.iter().position(|s| *s == if l.lost_from.is_empty() { "new" } else { l.lost_from.as_str() }).unwrap_or(0),
                    st => OPEN_STAGES.iter().position(|s| *s == st).unwrap_or(0),
                }
            };
            let funnel: Vec<(&'static str, usize)> = OPEN_STAGES.iter().chain(std::iter::once(&"won")).enumerate().map(|(i, s)| (*s, all.iter().filter(|l| reached(l) >= i).count())).collect();
            let top = funnel.first().map(|f| f.1).unwrap_or(1).max(1) as f32;
            let funnel_rows = funnel.into_iter().map(|(s, n)| {
                let label = LEAD_STAGES.iter().find(|x| x.0 == s).map(|x| x.1).unwrap_or("Nuevo");
                hero_meter_sm(label, n.to_string(), n as f32 / top, if s == "won" { p.success } else { p.accent }, p)
            });

            // Por fuente y motivos de pérdida, de más a menos (empates por orden de llegada).
            let mut by_source: Vec<(String, f64)> = Vec::new();
            for l in all {
                let label = lead_source_key(&l.source).map(lead_source_label).unwrap_or_else(|| "Otro".into());
                match by_source.iter_mut().find(|(k, _)| *k == label) {
                    Some(e) => e.1 += 1.0,
                    None => by_source.push((label, 1.0)),
                }
            }
            by_source.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut reasons: Vec<(String, f64)> = Vec::new();
            for l in all.iter().filter(|l| l.stage == "lost") {
                let why = if l.lost_reason.trim().is_empty() { "Sin motivo".to_string() } else { l.lost_reason.clone() };
                match reasons.iter_mut().find(|(k, _)| *k == why) {
                    Some(e) => e.1 += 1.0,
                    None => reasons.push((why, 1.0)),
                }
            }
            reasons.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let lost_total = reasons.iter().map(|r| r.1).sum::<f64>();
            let src_parts: Vec<DonutPart> = by_source.into_iter().map(|(label, value)| DonutPart { label, value, color: None }).collect();
            let why_parts: Vec<DonutPart> = reasons.into_iter().map(|(label, value)| DonutPart { label, value, color: None }).collect();

            let source_body: AnyElement = if src_parts.is_empty() {
                div().text_sm().text_color(p.muted).child("Sin datos.").into_any_element()
            } else {
                let rows = donut_count_rows("la-src", &src_parts, app.leads_source_donut_focus, |this| &mut this.leads_source_donut_focus, p, cx);
                div()
                    .id("la-src-outer")
                    .w_full()
                    .on_hover(cx.listener(|this, h: &bool, _w, cx| {
                        if !*h && this.leads_source_donut_focus.is_some() {
                            this.leads_source_donut_focus = None;
                            cx.notify();
                        }
                    }))
                    .child(donut_chart_pro(&src_parts, "Leads", all.len().to_string(), 140.0, DonutLayout::Stack, app.leads_source_donut_focus, rows, p))
                    .into_any_element()
            };
            let why_body: AnyElement = if why_parts.is_empty() {
                div().text_sm().text_color(p.muted).child("Ninguno perdido.").into_any_element()
            } else {
                let rows = donut_count_rows("la-why", &why_parts, app.leads_stage_donut_focus, |this| &mut this.leads_stage_donut_focus, p, cx);
                div()
                    .id("la-why-outer")
                    .w_full()
                    .on_hover(cx.listener(|this, h: &bool, _w, cx| {
                        if !*h && this.leads_stage_donut_focus.is_some() {
                            this.leads_stage_donut_focus = None;
                            cx.notify();
                        }
                    }))
                    .child(donut_chart_pro(&why_parts, "Perdidos", format!("{lost_total:.0}"), 140.0, DonutLayout::Stack, app.leads_stage_donut_focus, rows, p))
                    .into_any_element()
            };

            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(kpi_group_interactive(
                    "Este mes",
                    Some(div().text_xs().text_color(p.muted).child("vs. el mismo tramo del mes pasado").into_any_element()),
                    vec![
                        kpi_cell("la-k-new", KpiSpec { label: "Nuevos", value: now_new.to_string(), sub: String::new(), tone: None, delta: change(now_new, prev_new).map(|d| (d, true)), spark: new_by_m.clone(), spark_color: Some(p.accent) }, false, p).into_any_element(),
                        kpi_cell("la-k-won", KpiSpec { label: "Ganados", value: now_won.to_string(), sub: String::new(), tone: None, delta: change(now_won, prev_won).map(|d| (d, true)), spark: won_by_m.clone(), spark_color: Some(p.success) }, false, p).into_any_element(),
                        kpi_cell("la-k-conv", KpiSpec { label: "Conversión", value: conv_txt, sub: format!("{closed_n} cerrados (ganados o perdidos)"), tone: None, delta: None, spark: vec![], spark_color: None }, false, p).into_any_element(),
                        kpi_cell(
                            "la-k-val",
                            KpiSpec {
                                label: "Valor del embudo",
                                value: schwarck_core::models::money(weighted_sum, "USD"),
                                sub: if weighted_other > 0 { format!("{weighted_other} en otra moneda") } else { "Ponderado por la probabilidad".into() },
                                tone: None,
                                delta: None,
                                spark: vec![],
                                spark_color: None,
                            },
                            false,
                            p,
                        )
                        .into_any_element(),
                    ],
                    p,
                ))
                .child(widget_pro(
                    "Leads por mes",
                    Some("Los que entraron y los que se ganaron, en los últimos 12 meses".into()),
                    None,
                    false,
                    div()
                        .id("la-chart-outer")
                        .w_full()
                        .on_hover(cx.listener(|this, h: &bool, _w, cx| {
                            if !*h && this.leads_analysis_chart_focus.is_some() {
                                this.leads_analysis_chart_focus = None;
                                cx.notify();
                            }
                        }))
                        .child(composed_chart_smooth(
                            Some((&app.chart_hover_reg, "leads-analysis-chart")),
                            labels,
                            vec![
                                ChartSeries { name: "Nuevos".into(), kind: SeriesKind::Bar, color: p.accent, values: new_by_m },
                                ChartSeries { name: "Ganados".into(), kind: SeriesKind::Bar, color: p.success, values: won_by_m },
                            ],
                            200.0,
                            false,
                            app.leads_analysis_chart_focus,
                            hover_cols,
                            vec![],
                            "",
                            "",
                            p,
                        )),
                    p,
                ))
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap(px(16.0))
                        .child(widget_pro("Embudo", Some("Cuántos llegaron a cada etapa".into()), None, false, div().w_full().flex().flex_col().gap(px(12.0)).children(funnel_rows), p))
                        .child(widget_pro("Por fuente", Some("De dónde llegan".into()), None, false, source_body, p))
                        .child(widget_pro("Motivos de pérdida", Some("Por qué no salieron".into()), None, false, why_body, p)),
                )
                .into_any_element()
        }
    };

    // `Tabs` > `Tabs.Panel className="pt-4"`: 16 px entre la barra y la vista.
    page.when(view_idx != 2, |pg| pg.child(mini)).child(div().w_full().flex().flex_col().gap(px(16.0)).child(toolbar).child(body))
}

/// Lo que el catálogo sabe de cada servicio mirando los documentos emitidos: en cuántos sale, lo
/// facturado con él este año (en su moneda), la última vez y el último precio cobrado.
#[derive(Default, Clone)]
struct CatalogUse {
    docs: usize,
    billed_year: f64,
    last: String,
    last_price: Option<f64>,
}

fn catalog_usage(app: &SchwarckApp) -> std::collections::HashMap<String, CatalogUse> {
    let year = &today_iso()[..4];
    let key = |s: &str| crate::forms::plain(s.trim());
    let mut by_name: std::collections::HashMap<String, CatalogUse> = std::collections::HashMap::new();
    for d in app.snapshot.docs.iter().filter(|d| d.doc_type != "receipt" && !matches!(d.status.as_str(), "draft" | "void")) {
        let mut seen: Vec<String> = Vec::new();
        for line in &d.items {
            let k = key(&line.name);
            if k.is_empty() {
                continue;
            }
            let u = by_name.entry(k.clone()).or_default();
            if !seen.contains(&k) {
                u.docs += 1;
                seen.push(k.clone());
            }
            if d.issue_date >= u.last {
                u.last = d.issue_date.clone();
                u.last_price = Some(line.price);
            }
            if d.doc_type == "invoice" && d.issue_date.starts_with(year) {
                u.billed_year += line.qty.max(0.0) * line.price;
            }
        }
    }
    app.snapshot.catalog.iter().map(|it| (it.id.clone(), by_name.get(&key(&it.name)).cloned().unwrap_or_default())).collect()
}

pub fn render_catalog(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    use crate::shared::MiniStat;
    use schwarck_core::models::{money, short_date_es};
    // `Catalogo.jsx`: filtra por nombre y descripción sin acentos ni mayúsculas (`plain`).
    let query = app.in_ventas_search.read(cx).value().to_string();
    let q = crate::forms::plain(query.trim());
    let total_n = app.snapshot.catalog.len();
    let usage = catalog_usage(app);
    let used = |id: &str| usage.get(id).is_some_and(|u| u.docs > 0);
    let used_n = app.snapshot.catalog.iter().filter(|it| used(&it.id)).count();

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(24.0))
        .child(page_header(
            "VENTAS",
            "Catálogo",
            format!("{total_n} {} · lo que vendes, listo para las facturas", if total_n == 1 { "servicio" } else { "servicios" }),
            Some(
                hero_button_md("srv-new", Some(IconName::Plus), "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.catalog.is_empty() {
        return page.child(empty_state(
            IconName::Box,
            "El catálogo está vacío",
            "Guarda lo que vendes con su precio y añádelo a una factura con un clic.",
            Some(
                hero_button_md("srv-emp", None, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    // Mini widgets: cuántos hay y cuántos se usan, el más pedido, lo facturado este año con el
    // catálogo (en USD) y lo que lleva tiempo sin salir.
    let top = app.snapshot.catalog.iter().filter(|it| used(&it.id)).max_by_key(|it| usage.get(&it.id).map_or(0, |u| u.docs));
    let billed_usd: f64 = app.snapshot.catalog.iter().filter(|it| it.currency.is_empty() || it.currency == "USD").map(|it| usage.get(&it.id).map_or(0.0, |u| u.billed_year)).sum();
    let cutoff = schwarck_core::models::add_days_iso(&today_iso(), -90);
    let stale = app.snapshot.catalog.iter().filter(|it| usage.get(&it.id).is_none_or(|u| u.last.is_empty() || u.last < cutoff)).count();
    let mini = crate::shared::mini_stats(
        "cat-mini",
        vec![
            MiniStat::new("Servicios", total_n.to_string(), format!("{used_n} ya salieron en documentos")),
            match top {
                Some(it) => MiniStat::new("El más pedido", it.name.clone(), format!("En {} documentos", usage.get(&it.id).map_or(0, |u| u.docs))),
                None => MiniStat::new("El más pedido", "—", "Ninguno usado todavía"),
            },
            MiniStat::new("Facturado este año", money(billed_usd, "USD"), "Con servicios del catálogo"),
            if stale > 0 { MiniStat::new("Sin salir en 90 días", stale.to_string(), "Revisa si siguen vigentes").tone(Tone::Warning) } else { MiniStat::new("Sin salir en 90 días", "0", "Todo se está usando") },
        ],
        app.view_w,
        p,
    );

    // Pestañas (todos, en uso, sin usar) y a la derecha el orden y el buscador.
    let defs: [(&'static str, &'static str, usize); 3] = [("all", "Todos", total_n), ("used", "En uso", used_n), ("unused", "Sin usar", total_n - used_n)];
    let f_idx = defs.iter().position(|d| d.0 == app.catalog_filter).unwrap_or(0);
    let tabs = sliding_tabs(
        &app.tabs_reg,
        "cat-filter-tabs",
        f_idx,
        TabsVariant::Track,
        defs.iter()
            .enumerate()
            .map(|(i, &(k, label, n))| {
                tab_item(ElementId::Name(format!("cat-f-{k}").into()), None, label, i == f_idx, TabsVariant::Track, p)
                    .child(div().ml(px(-2.0)).text_xs().text_color(p.muted).child(n.to_string()))
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.catalog_filter = k;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect(),
        p,
    );
    const SORTS: [(&str, &str); 5] = [("name", "Nombre"), ("price_asc", "Precio, de menor a mayor"), ("price_desc", "Precio, de mayor a menor"), ("used", "Los más usados"), ("recent", "Usados hace poco")];
    let sort_label = SORTS.iter().find(|s| s.0 == app.catalog_sort).map_or("Nombre", |s| s.1);
    let mut sort_wrap = div().relative().child(
        data_grid_filter_button("cat-btn-ord", IconName::ArrowUpArrowDown, "Orden", app.catalog_sort != "name", 0, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("cat-orden", cx))),
    );
    if app.active_combobox == Some("cat-orden") {
        let items: Vec<AnyElement> = SORTS
            .iter()
            .map(|&(k, label)| {
                dropdown_check_item(ElementId::Name(format!("cat-ord-{k}").into()), label, None, app.catalog_sort == k, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.catalog_sort = k;
                        this.active_combobox = None;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        sort_wrap = sort_wrap.child(div().absolute().top(px(38.0)).right(px(0.0)).child(context_menu_popover(app.combobox_seq, Some(format!("Orden: {sort_label}").into()), items, 240.0, p)));
    }
    let toolbar = crate::shared::tabs_row("cat-toolbar", tabs, vec![sort_wrap.into_any_element(), ventas_search_field(app, "cat-q-clr", 240.0, p, cx).into_any_element()]);

    let mut items: Vec<_> = app
        .snapshot
        .catalog
        .iter()
        .filter(|it| match app.catalog_filter {
            "used" => used(&it.id),
            "unused" => !used(&it.id),
            _ => true,
        })
        .filter(|it| q.is_empty() || crate::forms::plain(&format!("{} {}", it.name, it.description)).contains(&q))
        .cloned()
        .collect();
    let u_of = |id: &str| usage.get(id).cloned().unwrap_or_default();
    items.sort_by(|a, b| {
        let by_name = schwarck_core::models::locale_cmp_es(&a.name, &b.name);
        match app.catalog_sort {
            "price_asc" => a.price.partial_cmp(&b.price).unwrap_or(std::cmp::Ordering::Equal).then(by_name),
            "price_desc" => b.price.partial_cmp(&a.price).unwrap_or(std::cmp::Ordering::Equal).then(by_name),
            "used" => u_of(&b.id).docs.cmp(&u_of(&a.id).docs).then(by_name),
            "recent" => u_of(&b.id).last.cmp(&u_of(&a.id).last).then(by_name),
            _ => by_name,
        }
    });

    let cols = if app.view_w >= 1280.0 {
        3
    } else if app.view_w >= 640.0 {
        2
    } else {
        1
    };
    let grid = div()
        .w_full()
        .grid()
        .grid_cols(cols)
        .gap(px(12.0))
        .children(items.iter().map(|it| {
            let (id_ed, id_del, id_dup, id_inv, id_quo) = (it.id.clone(), it.id.clone(), it.id.clone(), it.id.clone(), it.id.clone());
            let nm = it.name.clone();
            let u = u_of(&it.id);
            let cur = if it.currency.is_empty() { "USD" } else { it.currency.as_str() };
            // Lo que dicen los documentos: en cuántos sale, la última vez y, si se cobró distinto
            // a lo que pone el catálogo, el último precio.
            let use_line = if u.docs == 0 {
                "Todavía no sale en ningún documento".to_string()
            } else {
                format!("En {} {} · última vez el {}", u.docs, if u.docs == 1 { "documento" } else { "documentos" }, short_date_es(&u.last))
            };
            let price_note = u.last_price.filter(|lp| (lp - it.price).abs() > 0.004).map(|lp| format!("La última vez se cobró {}", money(lp, cur)));
            hero_card(CardVariant::Default, p)
                .min_w(px(0.0))
                .h_full()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(12.0))
                        .child(
                            div()
                                .size(px(48.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(14.0))
                                .bg(p.surface_secondary)
                                .child(icon(IconName::Box, 20.0, p.muted)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().truncate().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(it.name.clone()))
                                .child(
                                    div()
                                        .line_clamp(2)
                                        .text_xs()
                                        .line_height(px(16.0))
                                        .text_color(p.muted)
                                        .child(if it.description.is_empty() { "Sin descripción".to_string() } else { it.description.clone() }),
                                ),
                        )
                        .child(button_group(
                            vec![
                                group_segment_left(ElementId::Name(format!("cat-ed-{}", it.id).into()), Some(IconName::Pencil), None, BtnVariant::Ghost, BtnSize::Sm, p)
                                    .tip("Editar", p)
                                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_catalog(&id_ed, w, cx)))
                                    .into_any_element(),
                                button_group_separator(false, p).into_any_element(),
                                schwarck_ui::group_segment_button(ElementId::Name(format!("cat-dup-{}", it.id).into()), Some(IconName::Copy), None, BtnVariant::Ghost, BtnSize::Sm, p)
                                    .tip("Duplicar", p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.catalog_duplicate(&id_dup, cx)))
                                    .into_any_element(),
                                button_group_separator(false, p).into_any_element(),
                                group_segment_right(ElementId::Name(format!("cat-del-{}", it.id).into()), Some(IconName::TrashBin), None, BtnVariant::Ghost, BtnSize::Sm, p)
                                    .tip("Quitar del catálogo", p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.request_delete(
                                            ConfirmDelete {
                                                table: "crm_catalog",
                                                ids: vec![id_del.clone()],
                                                heading: format!("¿Quitar {nm} del catálogo?"),
                                                message: "Las facturas que ya lo llevan no cambian.".into(),
                                                close_editor: false,
                                            },
                                            cx,
                                        );
                                    }))
                                    .into_any_element(),
                            ],
                            BtnVariant::Ghost,
                            p,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(px(12.0))
                        .child(sw_figure(money(it.price, cur), 22.0, p.fg))
                        .children((u.billed_year > 0.0).then(|| div().text_xs().text_color(p.muted).child(format!("{} facturado este año", money(u.billed_year, cur))))),
                )
                // Empuja el uso y los botones al pie, para que las tarjetas de una fila acaben igual.
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().truncate().text_xs().text_color(if u.docs == 0 { p.muted } else { p.fg }).child(use_line))
                        .children(price_note.map(|n| div().truncate().text_xs().text_color(p.tone_fg(Tone::Warning)).child(n))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            hero_button_icon(ElementId::Name(format!("cat-inv-{}", it.id).into()), IconName::Receipt, "Facturar", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.catalog_use(&id_inv, "invoice", cx))),
                        )
                        .child(
                            hero_button_icon(ElementId::Name(format!("cat-quo-{}", it.id).into()), IconName::FileText, "Cotizar", BtnVariant::Ghost, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.catalog_use(&id_quo, "quote", cx))),
                        ),
                )
        }));

    let mut out = page.child(mini).child(div().w_full().flex().flex_col().gap(px(16.0)).child(toolbar).child(grid));
    if items.is_empty() {
        out = out.child(div().text_sm().text_color(p.muted).child(if q.is_empty() { "No hay servicios en esta pestaña.".to_string() } else { format!("Nada coincide con «{query}».") }));
    }
    out
}

/* ── 3. TRABAJO: Proyectos, Tareas, Horas, Páginas ───────────────────────── */

/* ── 4. DINERO: Cobros y Gastos están en `dinero_view.rs` ───────────────── */

/* ── 5. CRECER: Marketing + Portal de clientes ───────────────────────────── */

/* ── 6. NEGOCIO: Mi negocio, Formas de cobro, Copia de seguridad ─────────── */

/// La pestaña «Escritorio» de Mi negocio: lo que solo tiene la app de Windows (la cuenta de
/// Supabase y la sincronización, la tasa del día, el Modo Turno y el tema).
pub fn render_desktop_settings(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let seq = |k: &'static str| if app.last_toggled_switch == Some(k) { app.switch_seq } else { 0 };
    let section = |ico: IconName, title: &str, desc: &str, action: Option<AnyElement>, body: gpui::Div| {
        hero_card(CardVariant::Default, p)
            .flex_1()
            .min_w(px(380.0))
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .child(crate::copia_view::round_icon(ico, 40.0, 14.0, p.surface_secondary, p.fg))
                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.to_string())).child(div().text_xs().text_color(p.muted).child(desc.to_string())))
                    .children(action),
            )
            .child(body)
    };

    // Cuenta y sincronización.
    let account = section(
        IconName::CloudCheck,
        "Cuenta y sincronización",
        "Tu sesión del estudio en Supabase: lo que haces aquí llega al teléfono y al revés.",
        Some(
            hero_button("set-conn", "Ver conexiones", BtnVariant::Ghost, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.neg_go_tab("conexiones", cx)))
                .into_any_element(),
        ),
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(hero_alert(
                if app.session_email.is_some() { Tone::Success } else { Tone::Default },
                match &app.session_email {
                    Some(mail) => format!("Conectado como {mail}"),
                    None => "Sin sesión: trabajas solo en este equipo".into(),
                },
                Some(
                    match (app.stats.pending_outbox, app.stats.pending_media) {
                        (0, 0) => "Todo subido.".to_string(),
                        (c, 0) => format!("{c} cambios esperan para subir."),
                        (0, f) => format!("{f} archivos esperan para subir."),
                        (c, f) => format!("{c} cambios y {f} archivos esperan para subir."),
                    }
                    .into(),
                ),
                None,
                p,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(
                        hero_button_icon("set-login", if app.session_email.is_some() { IconName::ArrowsRotateRight } else { IconName::PersonPlus }, if app.session_email.is_some() { "Sincronizar ahora" } else { "Iniciar sesión" }, BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| {
                            if this.session_email.is_some() {
                                this.trigger_sync(cx);
                            } else {
                                this.open_modal(ModalKind::Login, w, cx);
                            }
                        })),
                    )
                    .children(app.session_email.is_some().then(|| hero_button_icon("set-out", IconName::ArrowRightFromSquare, "Cerrar sesión", BtnVariant::DangerSoft, p).on_click(cx.listener(|this, _ev, _w, cx| this.logout(cx))))),
            ),
    );

    // Moneda y tasa del día.
    let money = section(
        IconName::CircleDollar,
        "Tasa del día",
        "La que usan los estados de cuenta, los documentos y los recordatorios por WhatsApp.",
        None,
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(div().flex().flex_col().child(sw_figure(format!("1 USD = Bs. {:.2}", app.bcv_rate).replace('.', ","), 24.0, p.fg)).child(div().text_xs().text_color(p.muted).child("Tasa BCV")))
            .child(hero_button_icon("set-bcv", IconName::Sliders, "Cambiar la tasa", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::SetBcvRate, w, cx)))),
    );
    // Debajo, las cuentas rápidas con la tasa de hoy (lo que más se pregunta al cobrar).
    let bs = |usd: f64| {
        let v = usd * app.bcv_rate;
        let whole = format!("{:.2}", v);
        let (int, dec) = whole.split_once('.').unwrap_or((&whole, "00"));
        let mut grouped = String::new();
        for (i, ch) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                grouped.push('.');
            }
            grouped.push(ch);
        }
        format!("Bs. {grouped},{dec}")
    };
    let quick = div().w_full().grid().grid_cols(2).gap(px(8.0)).children([10.0, 50.0, 100.0, 500.0].into_iter().map(|usd| {
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .rounded(px(14.0))
            .bg(p.surface_secondary)
            .px(px(12.0))
            .py(px(8.0))
            .child(div().text_xs().text_color(p.muted).child(format!("{usd:.0} USD")))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if app.bcv_rate > 0.0 { bs(usd) } else { "—".into() }))
    }));
    let money = money.child(quick);

    // Avisos y no molestar.
    let quiet = section(
        if app.dnd_status.active { IconName::BellSlash } else { IconName::Bell },
        "Avisos y no molestar",
        "Cuándo te avisa la app y cuándo se calla.",
        Some(
            hero_button(
                "dnd-1h",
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
                switch_field("sw-dnd-sched", "Silencio por la noche (19:00 a 09:00)", Some("Fuera de tu horario solo llega lo importante.".into()), app.dnd_prefs.enabled, SwitchSize::Md, SwitchIcons::pair(IconName::BellSlash, IconName::Bell), seq("sw-dnd-sched"), p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.last_toggled_switch = Some("sw-dnd-sched");
                    this.switch_seq += 1;
                    this.toggle_dnd_schedule(cx);
                })),
            )
            .child(
                switch_field("sw-dnd-wk", "Silencio los fines de semana", Some("Sin avisos automáticos el sábado ni el domingo.".into()), app.dnd_prefs.weekends, SwitchSize::Md, SwitchIcons::check_xmark(), seq("sw-dnd-wk"), p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.last_toggled_switch = Some("sw-dnd-wk");
                    this.switch_seq += 1;
                    this.toggle_dnd_weekends(cx);
                })),
            )
            .child(
                switch_field("sw-dnd-urg", "Dejar pasar lo urgente", Some("Facturas vencidas y firmas de clientes llegan siempre.".into()), app.dnd_prefs.allow_urgent, SwitchSize::Md, SwitchIcons::check_xmark(), seq("sw-dnd-urg"), p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.last_toggled_switch = Some("sw-dnd-urg");
                    this.switch_seq += 1;
                    this.toggle_dnd_urgent(cx);
                })),
            ),
    );

    // Apariencia.
    let look = section(
        IconName::Palette,
        "Apariencia",
        "Cómo se ve la app en este equipo.",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                switch_field("set-theme-sw", "Tema oscuro", Some("Negro puro en las pantallas OLED; el claro es el de siempre.".into()), app.theme.is_dark(), SwitchSize::Md, SwitchIcons::pair(IconName::Moon, IconName::Sun), seq("set-theme-sw"), p).on_click(cx.listener(|this, _ev, w, cx| {
                    this.last_toggled_switch = Some("set-theme-sw");
                    this.switch_seq += 1;
                    this.toggle_theme(w, cx);
                })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().flex().flex_col().child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Catálogo de componentes")).child(div().text_xs().text_color(p.muted).child("Botones, campos y piezas de la app, para revisar el diseño.")))
                    .child(hero_button("set-open-catalog", "Abrir", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| {
                        this.show_ui_catalog = true;
                        cx.notify();
                    }))),
            ),
    );

    // Este equipo: dónde están tus datos, la versión y los atajos.
    let db_path = schwarck_core::default_db_path().ok();
    let db_size = db_path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| schwarck_core::backup::size_text(m.len())).unwrap_or_else(|| "—".into());
    let media = schwarck_core::storage::media_dir();
    let backups = schwarck_core::backup::backups_dir();
    let folder_row = |id: &'static str, label: &str, path: Option<std::path::PathBuf>, extra: String| {
        let shown = path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "—".into());
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .py(px(6.0))
            .child(icon(IconName::Folder, 16.0, p.muted))
            .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("{label}{extra}"))).child(div().truncate().text_xs().text_color(p.muted).child(shown)))
            .children(path.map(|dir| {
                icon_button(id, IconName::ArrowUpRightFromSquare, BtnVariant::Ghost, BtnSize::Sm, p).tip("Mostrar en la carpeta", p).on_click(cx.listener(move |_this, _ev, _w, cx| cx.reveal_path(&dir)))
            }))
    };
    let device = section(
        IconName::Display,
        "Este equipo",
        "Dónde guarda la app tus datos aquí, su versión y sus atajos.",
        None,
        div()
            .flex()
            .flex_col()
            .child(folder_row("set-dir-db", "Tus datos", db_path.clone(), format!(" · {db_size}")))
            .child(folder_row("set-dir-media", "Archivos de este equipo", Some(media), String::new()))
            .child(folder_row("set-dir-bk", "Copias de seguridad", Some(backups), String::new()))
            .child(
                div()
                    .pt(px(8.0))
                    .text_xs()
                    .text_color(p.muted)
                    .child(format!("Schwarck Desktop {}", env!("CARGO_PKG_VERSION"))),
            ),
    );

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Cada pareja mide lo mismo: la tarjeta más corta se estira, sin hueco negro debajo.
        .child(div().w_full().flex().flex_wrap().items_stretch().gap(px(16.0)).child(account).child(money.debug_selector(|| "set-money".into())))
        .child(div().w_full().flex().flex_wrap().items_stretch().gap(px(16.0)).child(quiet).child(look))
        .child(device)
}

/// `SearchField` de Ventas sobre `in_ventas_search` (`search-field.css`): ancho de su pantalla
/// (`sm:w-64` en los `DataGrid`, `sm:w-72` en Leads, `sm:max-w-sm` en Catálogo).
pub(crate) fn ventas_search_field(app: &SchwarckApp, clear_id: &'static str, width: f32, p: Palette, cx: &mut Context<SchwarckApp>) -> gpui::Div {
    let empty = app.in_ventas_search.read(cx).value().is_empty();
    let clear = (!empty).then(|| {
        search_clear_button(clear_id, p)
            .on_click(cx.listener(|this, _ev, w, cx| {
                this.in_ventas_search.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx);
                });
                cx.notify();
            }))
            .into_any_element()
    });
    let focused = app.focused_input == Some(app.in_ventas_search.entity_id());
    let input = Input::new(&app.in_ventas_search).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element();
    div().w(px(width)).flex_none().child(hero_search_field(input, clear, focused, p))
}
