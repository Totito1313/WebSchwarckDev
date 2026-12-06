//! Todas las pantallas de `/admin/negocio/` con paridad HeroUI v3 + Pro:
//! - `Inicio`: tablero Bento personalizable de 12 columnas con los **15 widgets oficiales** de
//!   `src/ui/negocio/home/widgets.jsx`, Drag-and-Drop nativo GPUI (`on_drag` / `drag_over` / `on_drop`),
//!   lienzo de matriz de puntos (`dot-grid`) y huecos punteados en modo «Personalizar», barra de edición
//!   flotante compacta que nunca se desborda, interacciones `hover` reales en gráficos y tarjetas, y
//!   `Accesos directos` con `ShortcutPicker` configurable en SQLite.
//! - `Clientes`, `Documentos`, `Gastos`: `DataGrid` ordenable + selección múltiple con `ActionBar` flotante.
//! - `Clientes` y `Leads`: fichas en `Drawer` lateral derecho deslizante.
//! - Eliminaciones protegidas por `AlertDialog` destructivo HeroUI v3.

use crate::{ConfirmDelete, DrawerTarget, ModalKind, SchwarckApp, Section};
use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, Timelike};
use gpui::{
    AnyElement, AppContext, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
    div, hsla, px,
};
use gpui_component::input::Input;
use schwarck_core::models::{DocRecord, HomeWidgetSlot, today_iso};
use schwarck_ui::{
    BtnSize, BtnVariant, ChartSeries, CheckState, DonutLayout, DonutPart, IconName, KpiSpec,
    Palette, SeriesKind, SortDir, SwitchIcons, SwitchSize, TabsVariant, TimelineEvent, Tone,
    animate_live_dot, button, button_group, button_group_separator, composed_chart_hoverable,
    composed_chart_interactive, data_grid_row, data_grid_shell, donut_chart_interactive,
    donut_chart_pro, dot_grid_backdrop, empty_state, fold_parts, grid_col_header,
    group_segment_left, group_segment_right, hero_alert, hero_button, hero_button_icon,
    hero_checkbox, hero_timeline_row, icon, icon_button, kanban_card, kanban_column,
    kanban_column_pro, kpi_cell, kpi_group_interactive, page_header, person_avatar,
    progress_circle, progress_meter, sliding_tabs, soft_chip, status_chip, switch_field, tab_item,
    toggle_button_group, toggle_group_item_compact, widget, widget_more_link, widget_pro,
};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};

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
    WidgetMeta { id: "kpis", title: "Cifras", desc: "Cobrado, gastado, beneficio y por cobrar, con su tendencia.", icon: IconName::ChartColumn, sizes: &["l", "xl"], default_size: "xl" },
    WidgetMeta { id: "cashflow", title: "Entradas y salidas", desc: "Los últimos 12 meses, con el beneficio encima.", icon: IconName::ChartLine, sizes: &["m", "l", "xl"], default_size: "l" },
    WidgetMeta { id: "categories", title: "En qué se fue", desc: "Los gastos del periodo por categoría.", icon: IconName::Wallet, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "shortcuts", title: "Accesos directos", desc: "Crear o ir a lo que más usas, con un toque.", icon: IconName::Thunderbolt, sizes: &["s", "m", "l", "xl"], default_size: "s" },
    WidgetMeta { id: "tasks", title: "Mis tareas", desc: "Las que están en curso y las que vencen esta semana.", icon: IconName::ListCheck, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "timer", title: "Temporizador", desc: "Las horas de hoy y arrancar con una tarea en curso.", icon: IconName::Clock, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "week", title: "Horas de la semana", desc: "Cada día, facturables y no facturables.", icon: IconName::Clock, sizes: &["m", "l"], default_size: "m" },
    WidgetMeta { id: "followups", title: "Para hoy", desc: "Los seguimientos de leads que tocan.", icon: IconName::Bell, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "receivable", title: "Por cobrar", desc: "Las facturas con saldo, de la que vence antes.", icon: IconName::CircleDollar, sizes: &["s", "m"], default_size: "s" },
    WidgetMeta { id: "pipeline", title: "Embudo", desc: "Cuántos leads hay en cada paso y cuánto hay en juego.", icon: IconName::Funnel, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "projects", title: "Proyectos en curso", desc: "Su avance, sus horas y lo que falta por cobrar.", icon: IconName::Folder, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "upcoming", title: "Próximos días", desc: "Vencimientos, tareas, seguimientos y publicaciones de las próximas dos semanas.", icon: IconName::Calendar, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "docs", title: "Documentos recientes", desc: "Lo último que tocaste en facturas, cotizaciones y propuestas.", icon: IconName::SquareArticle, sizes: &["s", "m", "l"], default_size: "m" },
    WidgetMeta { id: "notes", title: "Notas", desc: "Una libreta rápida que se guarda sola.", icon: IconName::BookOpen, sizes: &["s", "m", "l"], default_size: "s" },
    WidgetMeta { id: "activity", title: "Lo último que pasó", desc: "Cobros, firmas, documentos, gastos y clientes nuevos.", icon: IconName::LayoutHeaderCellsLarge, sizes: &["s", "m", "l"], default_size: "s" },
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
pub(crate) struct ResizingHomeWidget {
    pub id: String,
    pub start_x: Cell<Option<f32>>,
    pub start_size_idx: usize,
    pub sizes: &'static [&'static str],
}

struct WidgetResizePreview {
    title: SharedString,
    p: Palette,
}

impl Render for WidgetResizePreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(12.0))
            .py(px(7.0))
            .rounded_full()
            .bg(self.p.overlay)
            .border_2()
            .border_color(self.p.accent)
            .shadow(self.p.overlay_shadow())
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(icon(IconName::ArrowRightFromSquare, 13.0, self.p.accent_soft_fg))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.p.fg)
                    .child(format!("Redimensionando {}", self.title)),
            )
    }
}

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
        div()
            .px(px(14.0))
            .py(px(9.0))
            .rounded_full()
            .bg(self.p.overlay)
            .border_2()
            .border_color(self.p.accent)
            .shadow(self.p.overlay_shadow())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(icon(IconName::Grip, 14.0, self.p.muted))
            .child(icon(self.icon, 15.0, self.p.accent_soft_fg))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.p.fg)
                    .child(self.title.clone()),
            )
    }
}

fn doc_total_num(d: &DocRecord) -> (f64, f64, f64) {
    let t = d.totals();
    (t.total, t.paid, t.due)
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

fn period_start_iso(period: &str) -> Option<String> {
    let today = Local::now().date_naive();
    match period {
        "30d" => Some((today - ChronoDuration::days(30)).format("%Y-%m-%d").to_string()),
        "month" => NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
            .map(|d| d.format("%Y-%m-%d").to_string()),
        "year" => NaiveDate::from_ymd_opt(today.year(), 1, 1)
            .map(|d| d.format("%Y-%m-%d").to_string()),
        _ => None,
    }
}

fn in_period(date_str: &str, start: Option<&str>) -> bool {
    match start {
        Some(s) => date_str >= s,
        None => true,
    }
}

fn expense_donut_parts_period(app: &SchwarckApp, start: Option<&str>) -> (Vec<DonutPart>, f64) {
    let mut sums: HashMap<String, f64> = HashMap::new();
    let mut total = 0.0;
    for e in &app.snapshot.expenses {
        if e.amount > 0.0 && in_period(&e.date, start) {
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

fn expense_donut_parts(app: &SchwarckApp) -> (Vec<DonutPart>, f64) {
    expense_donut_parts_period(app, None)
}

fn slot_units(size: &str) -> u16 {
    match size {
        "s" => 4,
        "m" => 6,
        "l" => 8,
        _ => 12,
    }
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
        .gap(px(18.0))
        .child(page_header(
            spanish_today_eyebrow(),
            time_greeting(),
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
                        .child(icon(IconName::Grip, 14.0, p.accent_soft_fg))
                        .child(div().text_xs().text_color(p.muted).child("Arrastra los widgets para ordenarlos; cambia su tamaño (S/M/L/XL) o quítalos desde su esquina.")),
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

    // Rejilla Bento nativa de 12 columnas (`S=4`, `M=6`, `L=8`, `XL=12`) con Drag-and-Drop real
    // y huecos punteados (`dot-grid`) donde quede espacio libre en la fila.
    let mut bento = div()
        .w_full()
        .grid()
        .grid_cols(12)
        .gap(px(16.0));

    let mut col_used: u16 = 0;
    let mut gap_seq: usize = 0;

    for (idx, slot) in app.home_layout.iter().enumerate() {
        let span = slot_units(&slot.size);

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

        let card = render_home_widget_slot(app, idx, slot, period_label, p, cx);
        let min_h_px = match slot.id.as_str() {
            "kpis" => 136.0,
            "cashflow" => 310.0,
            _ => 260.0,
        };

        let wid_drag = slot.id.clone();
        let wid_over = slot.id.clone();
        let wid_drop = slot.id.clone();

        let mut cell = div()
            .id(ElementId::Name(format!("home-slot-{}", slot.id).into()))
            .relative()
            .col_span(span)
            .min_w(px(0.0))
            .min_h(px(min_h_px))
            .rounded(px(28.0));

        if app.home_editing {
            let allowed_sizes = meta.map(|m| m.sizes).unwrap_or(&["s", "m", "l", "xl"]);
            let cur_size_idx = allowed_sizes.iter().position(|&s| s == slot.size).unwrap_or(0);
            let wid_rz = slot.id.clone();

            cell = cell
                .p(px(3.0))
                .border_2()
                .border_dashed()
                .border_color(p.border)
                .cursor_grab()
                .hover(move |s| s.border_color(p.fg.opacity(if p.dark { 0.28 } else { 0.22 })))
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
                    div()
                        .id(ElementId::Name(format!("hw-rz-{}", slot.id).into()))
                        .absolute()
                        .top(px(48.0))
                        .bottom(px(18.0))
                        .right(px(0.0))
                        .w(px(14.0))
                        .cursor_col_resize()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_drag(
                            ResizingHomeWidget {
                                id: wid_rz,
                                start_x: Cell::new(None),
                                start_size_idx: cur_size_idx,
                                sizes: allowed_sizes,
                            },
                            move |_drag, _pos, _w, cx| {
                                cx.new(|_| WidgetResizePreview {
                                    title: meta_title.into(),
                                    p,
                                })
                            },
                        )
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(4.0))
                                .h(px(40.0))
                                .rounded_full()
                                .bg(p.muted.opacity(0.45))
                                .hover(move |s| s.bg(p.accent)),
                        )
                }));
        } else {
            cell = cell.child(card);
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
        page = page.child(
            div()
                .relative()
                .w_full()
                .rounded(px(32.0))
                .overflow_hidden()
                .border_1()
                .border_dashed()
                .border_color(p.border)
                .p(px(14.0))
                .child(dot_grid_backdrop(22.0, 1.15, p.muted.opacity(if p.dark { 0.20 } else { 0.18 })))
                .child(div().relative().w_full().child(bento)),
        );
    } else {
        page = page.child(bento);
    }

    if app.home_layout.is_empty() && !app.home_editing {
        page = page.child(empty_state(
            IconName::LayoutHeaderCellsLarge,
            "Tu tablero Inicio está vacío",
            "Añade widgets desde la galería para armar tu vista diaria.",
            Some(
                hero_button_icon("home-emp-add", IconName::Plus, "Personalizar Inicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.home_editing = true;
                        cx.notify();
                    }))
                    .into_any_element(),
            ),
            p,
        ));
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
    let dot_col = p.muted.opacity(if editing {
        if p.dark { 0.28 } else { 0.24 }
    } else if p.dark {
        0.14
    } else {
        0.16
    });

    let mut slot = div()
        .id(ElementId::Name(format!("bento-gap-{seq}-{span}").into()))
        .relative()
        .overflow_hidden()
        .col_span(span)
        .min_h(px(180.0))
        .rounded(px(28.0))
        .border_1()
        .border_dashed()
        .border_color(if editing { p.border } else { p.border.opacity(0.65) })
        .child(dot_grid_backdrop(16.0, 1.15, dot_col));

    if editing {
        slot = slot
            .cursor_pointer()
            .hover(move |s| s.border_color(p.accent.opacity(0.65)).bg(p.surface_secondary.opacity(0.55)))
            .drag_over::<DraggedHomeWidget>(move |style, _d, _w, _cx| {
                style.border_2().border_color(p.accent).bg(p.accent.opacity(0.09))
            })
            .on_drop(cx.listener(move |this, dragged: &DraggedHomeWidget, _w, cx| {
                if let Some(ref before) = target_before {
                    this.reorder_home_widget_by_id(&dragged.id, before, cx);
                } else {
                    this.move_home_widget_to_end(&dragged.id, cx);
                }
            }))
            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::WidgetGallery, w, cx)));

        if span >= 4 {
            slot = slot.child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .child(icon(IconName::Plus, 16.0, p.muted))
                    .child(div().text_xs().text_color(p.muted).child("Espacio libre · Añadir o soltar")),
            );
        }
    } else if span >= 4 {
        slot = slot
            .cursor_pointer()
            .hover(move |s| s.border_color(p.fg.opacity(if p.dark { 0.20 } else { 0.16 })))
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.home_editing = true;
                cx.notify();
            }))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .opacity(0.55)
                    .child(icon(IconName::Plus, 15.0, p.muted))
                    .child(div().text_xs().text_color(p.muted).child("Personalizar espacio")),
            );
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
    let wid = slot.id.clone();
    let wid_rm = slot.id.clone();
    let total = app.home_layout.len();

    let mut pill = div()
        .absolute()
        .top(px(10.0))
        .right(px(10.0))
        .rounded_full()
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .px(px(5.0))
        .py(px(3.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().px(px(3.0)).child(icon(IconName::Grip, 13.0, p.muted)))
        .child(
            icon_button(
                ElementId::Name(format!("hw-prev-{idx}").into()),
                IconName::ArrowLeft,
                BtnVariant::Ghost,
                BtnSize::Xs,
                p,
            )
            .opacity(if idx == 0 { 0.35 } else { 1.0 })
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                if idx > 0 {
                    this.move_home_widget(idx, idx - 1, cx);
                }
            })),
        )
        .child(
            icon_button(
                ElementId::Name(format!("hw-next-{idx}").into()),
                IconName::ArrowRight,
                BtnVariant::Ghost,
                BtnSize::Xs,
                p,
            )
            .opacity(if idx + 1 >= total { 0.35 } else { 1.0 })
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                if idx + 1 < total {
                    this.move_home_widget(idx, idx + 1, cx);
                }
            })),
        );

    if sizes.len() > 1 {
        pill = pill.child(toggle_button_group(
            sizes
                .iter()
                .map(|&sz| {
                    let w_id = wid.clone();
                    let active = slot.size == sz;
                    toggle_group_item_compact(
                        ElementId::Name(format!("hw-sz-{idx}-{sz}").into()),
                        sz.to_uppercase(),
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

    pill.child(
        icon_button(
            ElementId::Name(format!("hw-rm-{idx}").into()),
            IconName::Xmark,
            BtnVariant::DangerSoft,
            BtnSize::Xs,
            p,
        )
        .on_click(cx.listener(move |this, _ev, _w, cx| this.remove_home_widget(&wid_rm, cx))),
    )
    .into_any_element()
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
    let p_start = period_start_iso(app.home_period);
    let p_start_ref = p_start.as_deref();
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
        /* ── 1. Cifras (`KpiGroup`) ───────────────────────────────────────── */
        "kpis" => {
            let mut collected = 0.0;
            let mut pay_count = 0usize;
            for d in &app.snapshot.docs {
                for pay in &d.payments {
                    if in_period(&pay.date, p_start_ref) {
                        collected += pay.amount;
                        pay_count += 1;
                    }
                }
            }
            if pay_count == 0 && p_start_ref.is_none() {
                collected = app.snapshot.collected_total;
            }
            let spent_list: Vec<_> = app.snapshot.expenses.iter().filter(|e| in_period(&e.date, p_start_ref)).collect();
            let spent: f64 = spent_list.iter().map(|e| e.amount).sum();
            let profit = collected - spent;
            let receivable: f64 = open_invoices.iter().map(|d| doc_total_num(d).2).sum();
            let overdue_n = open_invoices.iter().filter(|d| d.computed_status() == "overdue").count();

            let action = (!editing).then(|| {
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child(format!("{period_label} · Bs. {:.2}/USD", app.bcv_rate))
                    .into_any_element()
            });

            let c_in = kpi_cell(
                "kpi-cobrado",
                KpiSpec {
                    label: "Cobrado",
                    value: format!("${collected:.2}"),
                    sub: format!("{pay_count} {} · Bs. {:.0}", if pay_count == 1 { "cobro" } else { "cobros" }, collected * app.bcv_rate),
                    tone: None,
                    delta: None,
                    spark: inc_series,
                    spark_color: Some(p.chart_in),
                },
                !editing,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Cobros, cx);
                }
            }))
            .into_any_element();

            let c_out = kpi_cell(
                "kpi-gastado",
                KpiSpec {
                    label: "Gastado",
                    value: format!("${spent:.2}"),
                    sub: format!("{} gastos", spent_list.len()),
                    tone: None,
                    delta: None,
                    spark: out_series,
                    spark_color: Some(p.chart_out),
                },
                !editing,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Gastos, cx);
                }
            }))
            .into_any_element();

            let c_net = kpi_cell(
                "kpi-beneficio",
                KpiSpec {
                    label: "Beneficio",
                    value: format!("${profit:.2}"),
                    sub: "Cobrado menos gastado".into(),
                    tone: if profit < 0.0 { Some(Tone::Danger) } else { None },
                    delta: None,
                    spark: net_series,
                    spark_color: Some(if profit < 0.0 { p.danger } else { p.success }),
                },
                !editing,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Cobros, cx);
                }
            }))
            .into_any_element();

            let c_rec = kpi_cell(
                "kpi-por-cobrar",
                KpiSpec {
                    label: "Por cobrar",
                    value: format!("${receivable:.2}"),
                    sub: if overdue_n > 0 {
                        format!("{overdue_n} vencidas de {}", open_invoices.len())
                    } else {
                        format!("{} {}", open_invoices.len(), if open_invoices.len() == 1 { "factura abierta" } else { "facturas abiertas" })
                    },
                    tone: if overdue_n > 0 { Some(Tone::Danger) } else { Some(Tone::Accent) },
                    delta: None,
                    spark: vec![],
                    spark_color: None,
                },
                !editing,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if !this.home_editing {
                    this.go_section(Section::Facturas, cx);
                }
            }))
            .into_any_element();

            kpi_group_interactive("Cifras", action, vec![c_in, c_out, c_net, c_rec], p).into_any_element()
        }

        /* ── 2. Entradas y salidas (`ComposedChart` con hover real) ───────── */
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
                            if *hovered {
                                if this.home_chart_focus != Some(i) {
                                    this.home_chart_focus = Some(i);
                                    cx.notify();
                                }
                            } else if this.home_chart_focus == Some(i) {
                                this.home_chart_focus = None;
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
                            if *hovered {
                                this.home_chart_focus = Some(i);
                                cx.notify();
                            } else if this.home_chart_focus == Some(i) {
                                this.home_chart_focus = None;
                                cx.notify();
                            }
                        }))
                        .text_center()
                        .text_xs()
                        .font_weight(if act { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(if act { p.fg } else { p.muted })
                        .child(lbl.clone())
                        .into_any_element()
                })
                .collect();

            let act = (!editing).then(|| {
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
                .into_any_element()
            });

            widget_pro(
                "Entradas y salidas",
                None,
                act,
                false,
                composed_chart_hoverable(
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
                ),
                p,
            )
            .into_any_element()
        }

        /* ── 3. En qué se fue (`DonutChart` Stack/Side + hover real) ──────── */
        "categories" => {
            let (cat_parts, cat_total) = expense_donut_parts_period(app, p_start_ref);
            let folded = fold_parts(&cat_parts, 5, p);
            let legend_rows: Vec<AnyElement> = folded
                .iter()
                .enumerate()
                .map(|(i, (lbl, val, col))| {
                    let pct = if cat_total > 0.0 { (*val / cat_total * 100.0).round() as u32 } else { 0 };
                    let focused = app.home_donut_focus == Some(i);
                    div()
                        .id(ElementId::Name(format!("hd-leg-{i}").into()))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(10.0))
                        .bg(if focused { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_secondary))
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if this.home_editing {
                                return;
                            }
                            if *hovered {
                                if this.home_donut_focus != Some(i) {
                                    this.home_donut_focus = Some(i);
                                    cx.notify();
                                }
                            } else if this.home_donut_focus == Some(i) {
                                this.home_donut_focus = None;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.go_section(Section::Gastos, cx);
                            }
                        }))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                        .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(p.fg).child(lbl.clone()))
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${val:.0}")))
                        .child(div().w(px(36.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                        .into_any_element()
                })
                .collect();

            let layout = if slot.size == "s" { DonutLayout::Stack } else { DonutLayout::Side };
            let act = (!editing).then(|| {
                widget_more_link("hw-more-gastos", "Gastos", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Gastos, cx)))
                    .into_any_element()
            });

            widget_pro(
                "En qué se fue",
                None,
                act,
                false,
                if cat_parts.is_empty() {
                    empty_state(IconName::Wallet, "Sin gastos", "Cuando anotes gastos, aquí verás en qué se va el dinero.", None, p).into_any_element()
                } else {
                    donut_chart_pro(&cat_parts, "Gastado", format!("${cat_total:.0}"), 148.0, layout, app.home_donut_focus, legend_rows, p).into_any_element()
                },
                p,
            )
            .into_any_element()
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

            widget_pro("Accesos directos", None, None, false, body, p).into_any_element()
        }

        /* ── 5. Mis tareas (`widgets.jsx:287-328`) ────────────────────────── */
        "tasks" => {
            let mut open: Vec<_> = app
                .snapshot
                .tasks
                .iter()
                .filter(|t| t.status != "done")
                .collect();
            open.sort_by(|a, b| {
                let da = if a.due_date.is_empty() { "9999" } else { a.due_date.as_str() };
                let db = if b.due_date.is_empty() { "9999" } else { b.due_date.as_str() };
                da.cmp(db)
            });

            let act = (!editing).then(|| {
                widget_more_link("hw-more-tasks", "Tareas", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Tareas, cx)))
                    .into_any_element()
            });

            widget_pro(
                "Mis tareas",
                None,
                act,
                true,
                if open.is_empty() {
                    empty_state(IconName::ListCheck, "Nada urgente", "Las tareas en curso y las que vencen esta semana salen aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(2.0)).children(open.into_iter().take(7).map(|t| {
                        let tid = t.id.clone();
                        let proj = app
                            .snapshot
                            .projects
                            .iter()
                            .find(|pr| pr.id == t.project_id)
                            .map(|pr| pr.name.as_str())
                            .unwrap_or("Sin proyecto");
                        div()
                            .id(ElementId::Name(format!("ht-row-{}", t.id).into()))
                            .px(px(8.0))
                            .py(px(7.0))
                            .rounded(px(14.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_secondary))
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.go_section(Section::Tareas, cx);
                                }
                            }))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id(ElementId::Name(format!("ht-done-{}", t.id).into()))
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .flex_none()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(p.border)
                                    .cursor_pointer()
                                    .hover(move |s| s.border_color(p.success).bg(p.tone_soft_bg(Tone::Success)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        if !this.home_editing {
                                            this.move_task_status(&tid, "done", cx);
                                        }
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(IconName::CircleCheck, 14.0, p.muted.opacity(0.45))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.title.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(proj.to_string())),
                            )
                            .child(if !t.due_date.is_empty() {
                                let tone = if t.due_date < today {
                                    Tone::Danger
                                } else if t.due_date == today {
                                    Tone::Warning
                                } else {
                                    Tone::Default
                                };
                                soft_chip(short_day_es(&t.due_date, &today), tone, p)
                            } else {
                                status_chip(&t.status, p)
                            })
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 6. Temporizador (`widgets.jsx:330-386`) ──────────────────────── */
        "timer" => {
            let running = app.timer_started_at.is_some();
            let today_min: u64 = app
                .snapshot
                .time_entries
                .iter()
                .filter(|x| x.date == today)
                .map(|x| x.minutes)
                .sum();
            let today_txt = if today_min >= 60 {
                format!("{} h {} min", today_min / 60, today_min % 60)
            } else {
                format!("{today_min} min")
            };
            let doing: Vec<_> = app
                .snapshot
                .tasks
                .iter()
                .filter(|t| t.status == "doing")
                .take(3)
                .collect();

            let act = (!editing).then(|| {
                widget_more_link("hw-more-horas", "Horas", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx)))
                    .into_any_element()
            });

            let body = if running {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.success).child("EN MARCHA"))
                            .child(div().text_3xl().font_weight(FontWeight::EXTRA_BOLD).child(app.timer_clock_text())),
                    )
                    .child(
                        hero_button_icon("hw-tm-stop", IconName::Square, "Parar y guardar", BtnVariant::Danger, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.toggle_timer(cx);
                                }
                            })),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("HOY"))
                            .child(div().text_3xl().font_weight(FontWeight::EXTRA_BOLD).child(today_txt)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(doing.iter().map(|t| {
                                hero_button_icon(
                                    ElementId::Name(format!("hw-tm-t-{}", t.id).into()),
                                    IconName::Play,
                                    t.title.clone(),
                                    BtnVariant::Secondary,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.toggle_timer(cx);
                                    }
                                }))
                            }))
                            .child(
                                hero_button_icon(
                                    "hw-tm-start",
                                    IconName::Play,
                                    if doing.is_empty() { "Empezar" } else { "Otra cosa" },
                                    if doing.is_empty() { BtnVariant::Primary } else { BtnVariant::Ghost },
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.toggle_timer(cx);
                                    }
                                })),
                            ),
                    )
                    .into_any_element()
            };

            widget_pro("Temporizador", None, act, false, body, p).into_any_element()
        }

        /* ── 7. Horas de la semana (`widgets.jsx:390-420`) ────────────────── */
        "week" => {
            let today_d = Local::now().date_naive();
            let days_from_mon = today_d.weekday().num_days_from_monday() as i64;
            let monday = today_d - ChronoDuration::days(days_from_mon);
            let day_names = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
            let mut billable_vals = Vec::with_capacity(7);
            let mut other_vals = Vec::with_capacity(7);
            let mut week_total_h = 0.0;

            for i in 0..7i64 {
                let iso = (monday + ChronoDuration::days(i)).format("%Y-%m-%d").to_string();
                let mut b_min = 0u64;
                let mut o_min = 0u64;
                for e in &app.snapshot.time_entries {
                    if e.date == iso {
                        if e.billable {
                            b_min += e.minutes;
                        } else {
                            o_min += e.minutes;
                        }
                    }
                }
                let bh = (b_min as f64 / 60.0 * 10.0).round() / 10.0;
                let oh = (o_min as f64 / 60.0 * 10.0).round() / 10.0;
                week_total_h += bh + oh;
                billable_vals.push(bh);
                other_vals.push(oh);
            }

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
                            if *hovered {
                                this.home_week_focus = Some(i);
                                cx.notify();
                            } else if this.home_week_focus == Some(i) {
                                this.home_week_focus = None;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if !this.home_editing {
                                this.go_section(Section::Horas, cx);
                            }
                        }))
                        .into_any_element()
                })
                .collect();

            let act = (!editing).then(|| {
                widget_more_link("hw-more-wk", "Horas", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx)))
                    .into_any_element()
            });

            widget_pro(
                "Horas de la semana",
                None,
                act,
                false,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.0))
                            .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).child(format!("{week_total_h:.1} h")))
                            .child(div().text_xs().text_color(p.muted).child("esta semana")),
                    )
                    .child(composed_chart_hoverable(
                        day_names.iter().map(|s| s.to_string()).collect(),
                        vec![
                            ChartSeries { name: "Facturables".into(), kind: SeriesKind::Bar, color: p.chart_in, values: billable_vals },
                            ChartSeries { name: "No facturables".into(), kind: SeriesKind::Bar, color: p.cat[2], values: other_vals },
                        ],
                        170.0,
                        false,
                        app.home_week_focus,
                        hover_cols,
                        vec![],
                        "",
                        " h",
                        p,
                    )),
                p,
            )
            .into_any_element()
        }

        /* ── 8. Para hoy (`widgets.jsx:169-190`) ──────────────────────────── */
        "followups" => {
            let due_leads: Vec<_> = app
                .snapshot
                .leads
                .iter()
                .filter(|l| {
                    l.stage != "won"
                        && l.stage != "lost"
                        && l.next_at.as_deref().is_some_and(|d| !d.is_empty() && d <= today.as_str())
                })
                .take(6)
                .collect();

            let act = (!editing).then(|| {
                widget_more_link("hw-more-follow", "Leads", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Leads, cx)))
                    .into_any_element()
            });

            widget_pro(
                "Para hoy",
                None,
                act,
                true,
                if due_leads.is_empty() {
                    empty_state(IconName::Bell, "Todo al día", "Los seguimientos de leads que toquen hoy salen aquí.", None, p).into_any_element()
                } else {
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
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.open_drawer(DrawerTarget::Lead(lid.clone()), cx);
                                }
                            }))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(person_avatar(&l.name, p))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(l.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(if l.next_note.is_empty() { "Seguimiento".into() } else { l.next_note.clone() })),
                            )
                            .child(soft_chip(if late { "Atrasado" } else { "Hoy" }, if late { Tone::Danger } else { Tone::Warning }, p))
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 9. Por cobrar (`widgets.jsx:192-221`) ────────────────────────── */
        "receivable" => {
            let act = (!editing).then(|| {
                widget_more_link("hw-more-cobros", "Cobros", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Cobros, cx)))
                    .into_any_element()
            });

            widget_pro(
                "Por cobrar",
                None,
                act,
                true,
                if open_invoices.is_empty() {
                    empty_state(IconName::CircleDollar, "Nada por cobrar", "Las facturas con saldo pendiente salen aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(2.0)).children(open_invoices.iter().take(6).map(|d| {
                        let (_, _, due) = doc_total_num(d);
                        let did = d.id.clone();
                        let cust = app
                            .snapshot
                            .customers
                            .iter()
                            .find(|c| c.id == d.customer_id)
                            .map(|c| c.name.as_str())
                            .unwrap_or("Sin cliente");
                        let num = if d.number.is_empty() { "Borrador" } else { d.number.as_str() };
                        let due_lbl = d.due_date.as_deref().unwrap_or("—");
                        div()
                            .id(ElementId::Name(format!("hr-op-{}", d.id).into()))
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
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(cust.to_string()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{num} · vence {due_lbl}"))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(px(3.0))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("${due:.2}")))
                                    .child(status_chip(&d.computed_status(), p)),
                            )
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 10. Embudo (`widgets.jsx:422-463`) ───────────────────────────── */
        "pipeline" => {
            let open_leads: Vec<_> = app.snapshot.leads.iter().filter(|l| l.stage != "won" && l.stage != "lost").collect();
            let won = app.snapshot.leads.iter().filter(|l| l.stage == "won").count();
            let lost = app.snapshot.leads.iter().filter(|l| l.stage == "lost").count();
            let val: f64 = open_leads.iter().map(|l| l.value).sum();
            let max_stage = ["new", "contacted", "proposal"]
                .iter()
                .map(|st| open_leads.iter().filter(|l| l.stage == *st).count())
                .max()
                .unwrap_or(1)
                .max(1);

            let act = (!editing).then(|| {
                widget_more_link("hw-more-pipe", "Leads", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Leads, cx)))
                    .into_any_element()
            });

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
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .gap(px(18.0))
                                .child(
                                    div().flex().items_baseline().gap(px(5.0))
                                        .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).child(open_leads.len().to_string()))
                                        .child(div().text_xs().text_color(p.muted).child("abiertos")),
                                )
                                .child(
                                    div().flex().items_baseline().gap(px(5.0))
                                        .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).child(format!("${val:.0}")))
                                        .child(div().text_xs().text_color(p.muted).child("en juego")),
                                )
                                .children((won + lost > 0).then(|| {
                                    let rate = (won * 100) / (won + lost);
                                    div().flex().items_baseline().gap(px(5.0))
                                        .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).child(format!("{rate}%")))
                                        .child(div().text_xs().text_color(p.muted).child("ganados"))
                                })),
                        )
                        .child(div().flex().flex_col().gap(px(8.0)).children([
                            ("new", "Nuevo"),
                            ("contacted", "Contactado"),
                            ("proposal", "Propuesta"),
                        ].into_iter().map(|(st, lbl)| {
                            let n = open_leads.iter().filter(|l| l.stage == st).count();
                            let ratio = (n as f32) / (max_stage as f32);
                            div()
                                .id(ElementId::Name(format!("hp-st-row-{st}").into()))
                                .rounded(px(12.0))
                                .px(px(6.0))
                                .py(px(4.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_secondary))
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if !this.home_editing {
                                        this.go_section(Section::Leads, cx);
                                    }
                                }))
                                .child(progress_meter(ElementId::Name(format!("hp-st-{st}").into()), lbl, format!("{n}"), ratio, p.accent, p))
                        })))
                        .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 11. Proyectos en curso (`widgets.jsx:465-498`) ───────────────── */
        "projects" => {
            let active_prj: Vec<_> = app
                .snapshot
                .projects
                .iter()
                .filter(|pr| pr.status == "active" || pr.status == "pending")
                .take(5)
                .collect();

            let act = (!editing).then(|| {
                widget_more_link("hw-more-prj", "Proyectos", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Proyectos, cx)))
                    .into_any_element()
            });

            widget_pro(
                "Proyectos en curso",
                None,
                act,
                true,
                if active_prj.is_empty() {
                    empty_state(IconName::Folder, "Sin proyectos en curso", "Los proyectos activos, con su avance y lo que falta por cobrar, salen aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(4.0)).children(active_prj.into_iter().map(|pr| {
                        let tot = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id).count();
                        let dn = app.snapshot.tasks.iter().filter(|t| t.project_id == pr.id && t.status == "done").count();
                        let mins: u64 = app.snapshot.time_entries.iter().filter(|e| e.project_id == pr.id).map(|e| e.minutes).sum();
                        let pct = if tot > 0 { (dn as f32 / tot as f32) * 100.0 } else { 0.0 };
                        div()
                            .id(ElementId::Name(format!("hw-prj-{}", pr.id).into()))
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(14.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_secondary))
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if !this.home_editing {
                                    this.go_section(Section::Proyectos, cx);
                                }
                            }))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(progress_circle(pct, 36.0, Tone::Accent, true, p))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(pr.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{dn}/{tot} tareas · {} h", (mins as f64 / 60.0 * 10.0).round() / 10.0))),
                            )
                            .child(status_chip(&pr.status, p))
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 12. Próximos días (`widgets.jsx:520-556`) ────────────────────── */
        "upcoming" => {
            let today_d = Local::now().date_naive();
            let end_iso = (today_d + ChronoDuration::days(14)).format("%Y-%m-%d").to_string();
            let in_14 = |d: &str| !d.is_empty() && d >= today.as_str() && d <= end_iso.as_str();

            let mut by_day: BTreeMap<String, Vec<(IconName, Tone, String, Section)>> = BTreeMap::new();
            for d in &open_invoices {
                if let Some(ref due) = d.due_date
                    && in_14(due)
                {
                    let cust = app.snapshot.customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.as_str()).unwrap_or("Cliente");
                    by_day.entry(due.clone()).or_default().push((
                        IconName::CircleDollar,
                        Tone::Warning,
                        format!("Vence {} de {cust}", if d.number.is_empty() { "factura" } else { &d.number }),
                        Section::Facturas,
                    ));
                }
            }
            for t in &app.snapshot.tasks {
                if t.status != "done" && in_14(&t.due_date) {
                    by_day.entry(t.due_date.clone()).or_default().push((
                        IconName::ListCheck,
                        Tone::Accent,
                        t.title.clone(),
                        Section::Tareas,
                    ));
                }
            }
            for l in &app.snapshot.leads {
                if l.stage != "won"
                    && l.stage != "lost"
                    && let Some(ref na) = l.next_at
                    && in_14(na)
                {
                    by_day.entry(na.clone()).or_default().push((
                        IconName::Funnel,
                        Tone::Success,
                        format!("Seguimiento: {}", l.name),
                        Section::Leads,
                    ));
                }
            }

            widget_pro(
                "Próximos días",
                None,
                None,
                false,
                if by_day.is_empty() {
                    empty_state(IconName::Calendar, "Dos semanas tranquilas", "Vencimientos, tareas, seguimientos y publicaciones de los próximos 14 días salen aquí.", None, p).into_any_element()
                } else {
                    div().flex().flex_col().gap(px(10.0)).children(by_day.into_iter().take(6).enumerate().map(|(di, (day, items))| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.0))
                            .child(div().w(px(58.0)).flex_none().pt(px(2.0)).text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(short_day_es(&day, &today)))
                            .child(
                                div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(4.0)).children(items.into_iter().enumerate().map(|(ii, (ico, tone, txt, sec))| {
                                    div()
                                        .id(ElementId::Name(format!("hu-{di}-{ii}").into()))
                                        .px(px(6.0))
                                        .py(px(3.0))
                                        .rounded(px(8.0))
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(p.surface_secondary))
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            if !this.home_editing {
                                                this.go_section(sec, cx);
                                            }
                                        }))
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .child(icon(ico, 13.0, p.tone_fg(tone)))
                                        .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(p.fg).child(txt))
                                })),
                            )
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

            let act = (!editing).then(|| {
                widget_more_link("hw-more-docs", "Facturas", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Facturas, cx)))
                    .into_any_element()
            });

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
                    div().flex().flex_col().gap(px(2.0)).children(recent.into_iter().take(6).map(|d| {
                        let (tot, _, _) = doc_total_num(d);
                        let did = d.id.clone();
                        let cust = app.snapshot.customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.as_str()).unwrap_or("Sin cliente");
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
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(cust.to_string()))
                                    .child(div().text_xs().text_color(p.muted).child(format!("{num} · {}", d.issue_date))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(px(3.0))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("${tot:.2}")))
                                    .child(status_chip(&d.computed_status(), p)),
                            )
                    }))
                    .into_any_element()
                },
                p,
            )
            .into_any_element()
        }

        /* ── 14. Notas rápidas (`widgets.jsx:500-518`) ────────────────────── */
        "notes" => {
            let act = (!editing).then(|| {
                hero_button_icon("hw-notes-save", IconName::FloppyDisk, "Guardar", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.save_home_notes_now(cx)))
                    .into_any_element()
            });

            widget_pro(
                "Notas",
                None,
                act,
                false,
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(&app.in_home_notes))
                    .child(div().text_xs().text_color(p.muted).child("Libreta rápida guardada en tu base local SQLite.")),
                p,
            )
            .into_any_element()
        }

        /* ── 15. Lo último que pasó (`widgets.jsx:223-241`) ───────────────── */
        _ => {
            #[derive(Clone)]
            enum FeedLink {
                Doc(String),
                Expense,
            }
            let mut events: Vec<(TimelineEvent, FeedLink)> = Vec::new();
            for d in app.snapshot.docs.iter().take(4) {
                let (tot, _, _) = doc_total_num(d);
                events.push((
                    TimelineEvent {
                        icon: IconName::Receipt,
                        tone: if d.status == "paid" { Tone::Success } else { Tone::Accent },
                        title: format!("{} {}", if d.number.is_empty() { "Borrador" } else { &d.number }, d.type_label()),
                        description: Some(format!("${tot:.2}")),
                        trailing: d.issue_date.clone(),
                    },
                    FeedLink::Doc(d.id.clone()),
                ));
            }
            for e in app.snapshot.expenses.iter().take(3) {
                events.push((
                    TimelineEvent {
                        icon: IconName::Wallet,
                        tone: Tone::Warning,
                        title: e.concept.clone(),
                        description: Some(format!("${:.2} · {}", e.amount, e.category)),
                        trailing: e.date.clone(),
                    },
                    FeedLink::Expense,
                ));
            }
            let last_idx = events.len().saturating_sub(1);
            widget_pro(
                "Lo último que pasó",
                None,
                None,
                true,
                if events.is_empty() {
                    empty_state(IconName::FileText, "Todavía no hay movimiento", "Cobros, facturas, firmas, gastos y clientes nuevos salen aquí.", None, p).into_any_element()
                } else {
                    div().w_full().flex().flex_col().children(events.into_iter().enumerate().map(|(i, (ev, link))| {
                        hero_timeline_row(ElementId::Name(format!("ha-ev-{i}").into()), &ev, i == last_idx, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                if this.home_editing {
                                    return;
                                }
                                match &link {
                                    FeedLink::Doc(id) => this.open_doc_editor(id, cx),
                                    FeedLink::Expense => this.go_section(Section::Gastos, cx),
                                }
                            }))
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
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(self.p.fg).child(self.name.clone()))
    }
}

fn lead_default_prob(stage: &str) -> f64 {
    match stage {
        "new" => 0.20,
        "contacted" => 0.40,
        "proposal" => 0.70,
        "won" => 1.0,
        _ => 0.0,
    }
}

pub fn render_leads(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let today = today_iso();
    let q = app.in_ventas_search.read(cx).value().trim().to_lowercase();
    let all = &app.snapshot.leads;
    let filtered: Vec<_> = all
        .iter()
        .filter(|l| {
            q.is_empty()
                || l.name.to_lowercase().contains(&q)
                || l.company.to_lowercase().contains(&q)
                || l.interest.to_lowercase().contains(&q)
                || l.source.to_lowercase().contains(&q)
                || l.email.to_lowercase().contains(&q)
        })
        .collect();

    let open_all: Vec<_> = all.iter().filter(|l| l.stage != "won" && l.stage != "lost").collect();
    let weighted_sum: f64 = open_all
        .iter()
        .map(|l| {
            let pr = l.probability.map(|v| v as f64 / 100.0).unwrap_or_else(|| lead_default_prob(&l.stage));
            l.value * pr
        })
        .sum();
    let due_today = open_all
        .iter()
        .filter(|l| l.next_at.as_deref().is_some_and(|d| !d.is_empty() && d <= today.as_str()))
        .count();

    let subtitle = format!(
        "{} abiertos · ${weighted_sum:.0} en el embudo (ponderado){}",
        open_all.len(),
        if due_today > 0 { format!(" · {due_today} para hoy") } else { String::new() }
    );

    let view_idx = app.leads_view.min(2);
    let view_tabs = sliding_tabs(
        &app.tabs_reg,
        "leads-view-tabs",
        view_idx,
        TabsVariant::Track,
        vec![
            tab_item("ld-tab-k", Some(IconName::LayoutHeaderCellsLarge), "Embudo", view_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_view = 0;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("ld-tab-l", Some(IconName::Bars), "Lista", view_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_view = 1;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("ld-tab-a", Some(IconName::ChartColumn), "Análisis", view_idx == 2, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.leads_view = 2;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS",
            "Leads",
            subtitle,
            Some(
                hero_button_icon("ld-new", IconName::Plus, "Nuevo lead", BtnVariant::Primary, p)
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

    let mut toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(view_tabs);
    if view_idx != 2 {
        toolbar = toolbar.child(
            div()
                .w(px(280.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon(IconName::Magnifier, 15.0, p.muted))
                .child(div().flex_1().child(Input::new(&app.in_ventas_search))),
        );
    }

    let body: AnyElement = match view_idx {
        /* ── Embudo Kanban 5 etapas con Drag & Drop nativo (`Leads.jsx:214-259`) ── */
        0 => {
            let stages: [(&'static str, &'static str, Tone); 5] = [
                ("new", "Nuevo", Tone::Default),
                ("contacted", "Contactado", Tone::Warning),
                ("proposal", "Propuesta", Tone::Accent),
                ("won", "Ganado", Tone::Success),
                ("lost", "Perdido", Tone::Danger),
            ];
            div()
                .w_full()
                .flex()
                .items_stretch()
                .gap(px(12.0))
                .children(stages.into_iter().map(|(st, lbl, tone)| {
                    let stage_leads: Vec<_> = filtered
                        .iter()
                        .copied()
                        .filter(|l| {
                            l.stage == st
                                || (st == "new" && !["contacted", "proposal", "won", "lost"].contains(&l.stage.as_str()))
                        })
                        .collect();
                    let col_sum: f64 = stage_leads.iter().map(|l| l.value).sum();
                    let meta = (col_sum > 0.0).then(|| SharedString::from(format!("${col_sum:.0}")));

                    let cards: Vec<AnyElement> = stage_leads
                        .into_iter()
                        .map(|l| {
                            let lid_open = l.id.clone();
                            let lid_drag = l.id.clone();
                            let lname: SharedString = l.name.clone().into();
                            let follow_chip = l.next_at.as_deref().filter(|d| !d.is_empty() && st != "won" && st != "lost").map(|d| {
                                let ftone = if d < today.as_str() {
                                    Tone::Danger
                                } else if d == today.as_str() {
                                    Tone::Warning
                                } else {
                                    Tone::Default
                                };
                                soft_chip(short_day_es(d, &today), ftone, p)
                            });

                            let card_inner = div()
                                .id(ElementId::Name(format!("ld-card-{}", l.id).into()))
                                .w_full()
                                .rounded(px(16.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .shadow(p.surface_shadow())
                                .p(px(12.0))
                                .cursor_grab()
                                .hover(move |s| s.border_color(p.fg.opacity(if p.dark { 0.22 } else { 0.16 })).bg(p.surface_secondary.opacity(0.45)))
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.open_drawer(DrawerTarget::Lead(lid_open.clone()), cx);
                                }))
                                .on_drag(
                                    DraggedLeadCard { id: lid_drag, name: lname },
                                    move |d, _pos, _w, cx| cx.new(|_| LeadDragPreview { name: d.name.clone(), p }),
                                )
                                .flex()
                                .flex_col()
                                .gap(px(9.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(9.0))
                                        .child(person_avatar(&l.name, p))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .flex_col()
                                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(l.name.clone()))
                                                .child(div().text_xs().text_color(p.muted).child(if !l.interest.is_empty() {
                                                    l.interest.clone()
                                                } else if !l.company.is_empty() {
                                                    l.company.clone()
                                                } else {
                                                    "—".into()
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(5.0))
                                        .children((l.value > 0.0).then(|| div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("${:.0}", l.value))))
                                        .child(soft_chip(if l.source.is_empty() { "Directo" } else { l.source.as_str() }, Tone::Default, p))
                                        .children(follow_chip),
                                );
                            card_inner.into_any_element()
                        })
                        .collect();

                    kanban_column_pro(
                        ElementId::Name(format!("ld-col-{st}").into()),
                        lbl,
                        cards.len(),
                        meta,
                        tone,
                        cards,
                        p,
                    )
                    .drag_over::<DraggedLeadCard>(move |style, _d, _w, _cx| {
                        style.border_2().border_dashed().border_color(p.accent).bg(p.accent.opacity(0.08))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DraggedLeadCard, _w, cx| {
                        this.move_lead_stage(&dragged.id, st, cx);
                    }))
                }))
                .into_any_element()
        }

        /* ── Lista ordenable DataGrid (`Leads.jsx:261-333`) ────────────────── */
        1 => {
            let dir = app.grid_sort_dir;
            let mut sorted: Vec<_> = filtered.into_iter().cloned().collect();
            sorted.sort_by(|a, b| {
                let ord = match app.grid_sort_col {
                    "stage" => a.stage.cmp(&b.stage),
                    "value" => a.value.partial_cmp(&b.value).unwrap_or(std::cmp::Ordering::Equal),
                    "next" => a.next_at.as_deref().unwrap_or("9999").cmp(b.next_at.as_deref().unwrap_or("9999")),
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                };
                if dir == SortDir::Desc { ord.reverse() } else { ord }
            });

            let headers = vec![
                grid_col_header("ld-s-nm", "Lead", None, false, (app.grid_sort_col == "name").then_some(dir), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("name", cx)))
                    .into_any_element(),
                grid_col_header("ld-s-st", "Etapa", Some(120.0), false, (app.grid_sort_col == "stage").then_some(dir), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("stage", cx)))
                    .into_any_element(),
                div().w(px(110.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Fuente").into_any_element(),
                grid_col_header("ld-s-val", "Valor", Some(100.0), true, (app.grid_sort_col == "value").then_some(dir), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("value", cx)))
                    .into_any_element(),
                grid_col_header("ld-s-nxt", "Siguiente paso", Some(170.0), false, (app.grid_sort_col == "next").then_some(dir), p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("next", cx)))
                    .into_any_element(),
                div().w(px(170.0)).text_right().pr(px(8.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Acciones").into_any_element(),
            ];

            let rows: Vec<AnyElement> = sorted
                .into_iter()
                .map(|l| {
                    let lid_open = l.id.clone();
                    let lid_conv = l.id.clone();
                    let lid_del = l.id.clone();
                    let lname = l.name.clone();
                    let next_lbl = l.next_at.as_deref().filter(|d| !d.is_empty()).map(|d| short_day_es(d, &today)).unwrap_or_else(|| "—".into());
                    data_grid_row(
                        ElementId::Name(format!("ld-row-{}", l.id).into()),
                        false,
                        vec![
                            div()
                                .id(ElementId::Name(format!("ld-rn-{}", l.id).into()))
                                .flex_1()
                                .min_w(px(0.0))
                                .cursor_pointer()
                                .on_click(cx.listener({
                                    let lid = lid_open.clone();
                                    move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Lead(lid.clone()), cx)
                                }))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(person_avatar(&l.name, p))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(l.name.clone()))
                                        .child(div().text_xs().text_color(p.muted).child(if !l.interest.is_empty() { l.interest.clone() } else { l.company.clone() })),
                                )
                                .into_any_element(),
                            div().w(px(120.0)).child(status_chip(&l.stage, p)).into_any_element(),
                            div().w(px(110.0)).text_xs().text_color(p.muted).child(if l.source.is_empty() { "Directo".into() } else { l.source.clone() }).into_any_element(),
                            div().w(px(100.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).child(if l.value > 0.0 { format!("${:.0}", l.value) } else { "—".into() }).into_any_element(),
                            div().w(px(170.0)).text_xs().text_color(p.muted).child(format!("{next_lbl}{}", if l.next_note.is_empty() { String::new() } else { format!(" · {}", l.next_note) })).into_any_element(),
                            div()
                                .w(px(170.0))
                                .flex()
                                .justify_end()
                                .gap(px(5.0))
                                .child(
                                    hero_button(ElementId::Name(format!("ld-dr-{}", l.id).into()), "Ficha", BtnVariant::Tertiary, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Lead(lid_open.clone()), cx))),
                                )
                                .child(
                                    icon_button(ElementId::Name(format!("ld-c-{}", l.id).into()), IconName::PersonPlus, BtnVariant::Secondary, BtnSize::Sm, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid_conv, cx))),
                                )
                                .child(
                                    icon_button(ElementId::Name(format!("ld-d-{}", l.id).into()), IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.request_delete(
                                                ConfirmDelete {
                                                    table: "crm_leads",
                                                    ids: vec![lid_del.clone()],
                                                    heading: format!("¿Eliminar a {lname}?"),
                                                    message: "Se borra del embudo local y al sincronizar con Supabase.".into(),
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

            data_grid_shell(
                Some(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(soft_chip(format!("{} leads", rows.len()), Tone::Default, p))
                        .child(div().text_xs().text_color(p.muted).child("Toca cualquier lead para abrir su ficha completa."))
                        .into_any_element(),
                ),
                headers,
                rows,
                p,
            )
            .into_any_element()
        }

        /* ── Análisis 1:1 (`Leads.jsx:335-429`) ────────────────────────────── */
        _ => {
            let won_n = all.iter().filter(|l| l.stage == "won").count();
            let lost_n = all.iter().filter(|l| l.stage == "lost").count();
            let closed_n = won_n + lost_n;
            let conv_txt = if closed_n > 0 { format!("{} %", (won_n * 100) / closed_n) } else { "—".into() };

            let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|m| m.label.clone()).collect();
            let new_by_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| {
                all.iter().filter(|l| {
                    let dt = if !l.created_on.is_empty() { l.created_on.as_str() } else { l.updated_at.as_str() };
                    dt.starts_with(&m.key)
                }).count() as f64
            }).collect();
            let won_by_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| {
                all.iter().filter(|l| l.stage == "won" && l.updated_at.starts_with(&m.key)).count() as f64
            }).collect();

            let hover_cols: Vec<AnyElement> = (0..labels.len())
                .map(|i| {
                    div()
                        .id(ElementId::Name(format!("la-hv-{i}").into()))
                        .flex_1()
                        .h_full()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if *hovered {
                                this.leads_analysis_chart_focus = Some(i);
                                cx.notify();
                            } else if this.leads_analysis_chart_focus == Some(i) {
                                this.leads_analysis_chart_focus = None;
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                })
                .collect();

            let mut by_source: HashMap<String, f64> = HashMap::new();
            for l in all {
                let k = if l.source.trim().is_empty() { "Otro".into() } else { l.source.clone() };
                *by_source.entry(k).or_insert(0.0) += 1.0;
            }
            let src_parts: Vec<DonutPart> = by_source.into_iter().map(|(label, value)| DonutPart { label, value, color: None }).collect();
            let src_folded = fold_parts(&src_parts, 5, p);
            let src_tot: f64 = src_folded.iter().map(|x| x.1).sum();
            let src_rows: Vec<AnyElement> = src_folded.iter().enumerate().map(|(i, (lbl, val, col))| {
                let pct = if src_tot > 0.0 { (*val / src_tot * 100.0).round() as u32 } else { 0 };
                div()
                    .id(ElementId::Name(format!("la-src-{i}").into()))
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(8.0))
                    .bg(if app.leads_source_donut_focus == Some(i) { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                    .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                        if *h { this.leads_source_donut_focus = Some(i); cx.notify(); }
                        else if this.leads_source_donut_focus == Some(i) { this.leads_source_donut_focus = None; cx.notify(); }
                    }))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                    .child(div().flex_1().text_xs().child(lbl.clone()))
                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("{val:.0}")))
                    .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                    .into_any_element()
            }).collect();

            let st_parts = vec![
                DonutPart { label: "Abiertos".into(), value: open_all.len() as f64, color: Some(p.accent) },
                DonutPart { label: "Ganados".into(), value: won_n as f64, color: Some(p.success) },
                DonutPart { label: "Perdidos".into(), value: lost_n as f64, color: Some(p.danger) },
            ];
            let st_folded = fold_parts(&st_parts, 5, p);
            let st_tot: f64 = st_folded.iter().map(|x| x.1).sum();
            let st_rows: Vec<AnyElement> = st_folded.iter().enumerate().map(|(i, (lbl, val, col))| {
                let pct = if st_tot > 0.0 { (*val / st_tot * 100.0).round() as u32 } else { 0 };
                div()
                    .id(ElementId::Name(format!("la-st-{i}").into()))
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(8.0))
                    .bg(if app.leads_stage_donut_focus == Some(i) { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                    .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                        if *h { this.leads_stage_donut_focus = Some(i); cx.notify(); }
                        else if this.leads_stage_donut_focus == Some(i) { this.leads_stage_donut_focus = None; cx.notify(); }
                    }))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                    .child(div().flex_1().text_xs().child(lbl.clone()))
                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("{val:.0}")))
                    .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                    .into_any_element()
            }).collect();

            let funnel_stages = [
                ("Nuevo", all.len(), p.accent),
                ("Contactado", all.iter().filter(|l| matches!(l.stage.as_str(), "contacted" | "proposal" | "won")).count(), p.accent),
                ("Propuesta", all.iter().filter(|l| matches!(l.stage.as_str(), "proposal" | "won")).count(), p.accent),
                ("Ganado", won_n, p.success),
            ];
            let top_f = all.len().max(1) as f32;

            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(kpi_group_interactive(
                    "Resumen comercial",
                    None,
                    vec![
                        kpi_cell("la-k-all", KpiSpec { label: "Total leads", value: all.len().to_string(), sub: format!("{} abiertos", open_all.len()), tone: None, delta: None, spark: new_by_m.clone(), spark_color: Some(p.accent) }, false, p).into_any_element(),
                        kpi_cell("la-k-won", KpiSpec { label: "Ganados", value: won_n.to_string(), sub: format!("{lost_n} perdidos"), tone: Some(Tone::Success), delta: None, spark: won_by_m.clone(), spark_color: Some(p.success) }, false, p).into_any_element(),
                        kpi_cell("la-k-conv", KpiSpec { label: "Conversión", value: conv_txt, sub: format!("{closed_n} cerrados"), tone: None, delta: None, spark: vec![], spark_color: None }, false, p).into_any_element(),
                        kpi_cell("la-k-val", KpiSpec { label: "Valor del embudo", value: format!("${weighted_sum:.0}"), sub: "Ponderado por probabilidad".into(), tone: Some(Tone::Accent), delta: None, spark: vec![], spark_color: None }, false, p).into_any_element(),
                    ],
                    p,
                ))
                .child(widget_pro(
                    "Leads por mes",
                    Some("Los que entraron y los que se ganaron en los últimos 12 meses".into()),
                    None,
                    false,
                    composed_chart_hoverable(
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
                    ),
                    p,
                ))
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap(px(16.0))
                        .child(widget_pro(
                            "Embudo",
                            Some("Cuántos llegaron a cada etapa".into()),
                            None,
                            false,
                            div().flex().flex_col().gap(px(10.0)).children(funnel_stages.into_iter().map(|(lbl, n, col)| {
                                progress_meter(ElementId::Name(format!("la-fn-{lbl}").into()), lbl, n.to_string(), n as f32 / top_f, col, p)
                            })),
                            p,
                        ))
                        .child(widget_pro(
                            "Por fuente",
                            Some("De dónde llegan".into()),
                            None,
                            false,
                            donut_chart_pro(&src_parts, "Leads", all.len().to_string(), 140.0, DonutLayout::Stack, app.leads_source_donut_focus, src_rows, p),
                            p,
                        ))
                        .child(widget_pro(
                            "Resultado",
                            Some("Abiertos, ganados y perdidos".into()),
                            None,
                            false,
                            donut_chart_pro(&st_parts, "Total", all.len().to_string(), 140.0, DonutLayout::Stack, app.leads_stage_donut_focus, st_rows, p),
                            p,
                        )),
                )
                .into_any_element()
        }
    };

    page.child(toolbar).child(body)
}

pub fn render_customers(
    app: &SchwarckApp,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let q = app.in_ventas_search.read(cx).value().trim().to_lowercase();
    let dir = app.grid_sort_dir;

    let cust_stats = |cid: &str| -> (f64, f64, bool, usize) {
        let mut billed = 0.0;
        let mut due = 0.0;
        let mut overdue = false;
        for d in app.snapshot.docs.iter().filter(|d| d.customer_id == cid && d.doc_type == "invoice" && d.status != "void") {
            let t = d.totals();
            if d.status != "draft" {
                billed += t.total;
            }
            due += t.due;
            if d.computed_status() == "overdue" {
                overdue = true;
            }
        }
        let prj_n = app.snapshot.projects.iter().filter(|pr| pr.customer_id == cid).count();
        (billed, due, overdue, prj_n)
    };

    let mut rows_filtered: Vec<_> = app
        .snapshot
        .customers
        .iter()
        .filter(|c| {
            let ok_q = q.is_empty()
                || c.name.to_lowercase().contains(&q)
                || c.company.to_lowercase().contains(&q)
                || c.email.to_lowercase().contains(&q)
                || c.phone.to_lowercase().contains(&q);
            if !ok_q {
                return false;
            }
            let (billed, due, overdue, prj_n) = cust_stats(&c.id);
            match app.customers_filter {
                "due" => due > 0.004,
                "overdue" => overdue,
                "projects" => prj_n > 0,
                "none" => billed <= 0.004,
                _ => true,
            }
        })
        .cloned()
        .collect();

    rows_filtered.sort_by(|a, b| {
        let (ba, da, _, pa) = cust_stats(&a.id);
        let (bb, db, _, pb) = cust_stats(&b.id);
        let ord = match app.grid_sort_col {
            "billed" => ba.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal),
            "balance" => da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal),
            "projects" => pa.cmp(&pb),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });

    let all_ids: Vec<String> = rows_filtered.iter().map(|c| c.id.clone()).collect();
    let all_sel = !all_ids.is_empty() && all_ids.iter().all(|id| app.selected_ids.contains(id));

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS",
            "Clientes",
            "Sus datos se copian en cada documento nuevo.",
            Some(
                hero_button_icon("cu-new", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if app.snapshot.customers.is_empty() {
        return page.child(empty_state(
            IconName::Persons,
            "Todavía no hay clientes",
            "Guarda el primero y sus datos se rellenarán solos en cada factura.",
            Some(
                hero_button_icon("cu-emp", IconName::PersonPlus, "Nuevo cliente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    let filters: [(&'static str, &'static str); 5] = [
        ("all", "Todos"),
        ("due", "Con saldo"),
        ("overdue", "Con vencidas"),
        ("projects", "Con proyectos"),
        ("none", "Sin facturas"),
    ];
    let f_idx = filters.iter().position(|(k, _)| *k == app.customers_filter).unwrap_or(0);
    let filter_tabs = sliding_tabs(
        &app.tabs_reg,
        "cust-filter-tabs",
        f_idx,
        TabsVariant::Track,
        filters
            .iter()
            .enumerate()
            .map(|(i, &(k, lbl))| {
                tab_item(ElementId::Name(format!("cf-{k}").into()), None, lbl, i == f_idx, TabsVariant::Track, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.customers_filter = k;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect(),
        p,
    );

    let toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(filter_tabs)
        .child(
            div()
                .w(px(290.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon(IconName::Magnifier, 15.0, p.muted))
                .child(div().flex_1().child(Input::new(&app.in_ventas_search))),
        );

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
                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
            )
            .into_any_element(),
        grid_col_header("cu-s-name", "Cliente", None, false, (app.grid_sort_col == "name").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("name", cx)))
            .into_any_element(),
        grid_col_header("cu-s-bil", "Facturado", Some(115.0), true, (app.grid_sort_col == "billed").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("billed", cx)))
            .into_any_element(),
        grid_col_header("cu-s-bal", "Por cobrar", Some(115.0), true, (app.grid_sort_col == "balance").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("balance", cx)))
            .into_any_element(),
        grid_col_header("cu-s-prj", "Proyectos", Some(90.0), true, (app.grid_sort_col == "projects").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("projects", cx)))
            .into_any_element(),
        div().w(px(230.0)).text_right().pr(px(8.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Acciones").into_any_element(),
    ];

    let rows: Vec<AnyElement> = rows_filtered
        .into_iter()
        .map(|c| {
            let (billed, due_usd, overdue, prj_n) = cust_stats(&c.id);
            let cid_sel = c.id.clone();
            let cid_open = c.id.clone();
            let cid_edit = c.id.clone();
            let cid_pdf = c.id.clone();
            let cid_del = c.id.clone();
            let cname = c.name.clone();
            let is_sel = app.selected_ids.contains(&c.id);
            let sub_info = if !c.company.is_empty() {
                c.company.clone()
            } else if !c.email.is_empty() {
                c.email.clone()
            } else if !c.phone.is_empty() {
                c.phone.clone()
            } else {
                "—".into()
            };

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
                                .child(div().text_xs().text_color(p.muted).child(sub_info)),
                        )
                        .into_any_element(),
                    div().w(px(115.0)).text_right().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${billed:.2}")).into_any_element(),
                    div()
                        .w(px(115.0))
                        .text_right()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if overdue { p.danger } else if due_usd > 0.004 { p.fg } else { p.muted })
                        .child(if due_usd > 0.004 { format!("${due_usd:.2}") } else { "—".into() })
                        .into_any_element(),
                    div().w(px(90.0)).text_right().text_xs().text_color(p.muted).child(if prj_n > 0 { prj_n.to_string() } else { "—".into() }).into_any_element(),
                    div()
                        .w(px(230.0))
                        .flex()
                        .justify_end()
                        .gap(px(5.0))
                        .child(
                            hero_button(ElementId::Name(format!("cu-op-{}", c.id).into()), "Ficha", BtnVariant::Tertiary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_drawer(DrawerTarget::Customer(cid_open.clone()), cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("cu-ed-{}", c.id).into()), IconName::Pencil, BtnVariant::Ghost, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_customer(&cid_edit, w, cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("cu-pdf-{}", c.id).into()), IconName::FileText, BtnVariant::Secondary, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_pdf, cx))),
                        )
                        .child(
                            icon_button(ElementId::Name(format!("cu-del-{}", c.id).into()), IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.request_delete(
                                        ConfirmDelete {
                                            table: "crm_customers",
                                            ids: vec![cid_del.clone()],
                                            heading: format!("¿Eliminar a {cname}?"),
                                            message: "Sus documentos se quedan como están: cada uno guarda su copia de sus datos.".into(),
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

    page.child(toolbar).child(data_grid_shell(
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(soft_chip(format!("{} clientes", rows.len()), Tone::Default, p))
                .child(div().text_xs().text_color(p.muted).child("Toca una fila para abrir su ficha o selecciona varios para CSV / correos."))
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
    let q = app.in_ventas_search.read(cx).value().trim().to_lowercase();
    let total_n = app.snapshot.catalog.len();
    let mut items: Vec<_> = app
        .snapshot
        .catalog
        .iter()
        .filter(|it| q.is_empty() || it.name.to_lowercase().contains(&q) || it.description.to_lowercase().contains(&q))
        .cloned()
        .collect();
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS",
            "Catálogo",
            format!("{total_n} {} · lo que vendes, listo para las facturas", if total_n == 1 { "servicio" } else { "servicios" }),
            Some(
                hero_button_icon("srv-new", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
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
                hero_button_icon("srv-emp", IconName::Plus, "Nuevo servicio", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    let search_bar = div()
        .w(px(340.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(IconName::Magnifier, 15.0, p.muted))
        .child(div().flex_1().child(Input::new(&app.in_ventas_search)));

    let grid = div()
        .w_full()
        .grid()
        .grid_cols(3)
        .gap(px(12.0))
        .children(items.iter().map(|it| {
            let id_ed = it.id.clone();
            let id_del = it.id.clone();
            let nm = it.name.clone();
            let hover_b = p.fg.opacity(if p.dark { 0.18 } else { 0.14 });
            div()
                .id(ElementId::Name(format!("cat-card-{}", it.id).into()))
                .w_full()
                .rounded(px(24.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow(p.surface_shadow())
                .hover(move |s| s.border_color(hover_b))
                .p(px(16.0))
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(56.0))
                        .h(px(56.0))
                        .flex_none()
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Box, 22.0, p.accent_soft_fg)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(it.name.clone()))
                        .child(div().text_xs().text_color(p.muted).child(if it.description.is_empty() { "Sin descripción".into() } else { it.description.clone() }))
                        .child(div().mt(px(4.0)).text_xl().font_weight(FontWeight::EXTRA_BOLD).text_color(p.fg).child(format!("${:.2} {}", it.price, it.currency))),
                )
                .child(button_group(
                    vec![
                        group_segment_left(ElementId::Name(format!("cat-ed-{}", it.id).into()), Some(IconName::Pencil), None, BtnVariant::Ghost, BtnSize::Sm, p)
                            .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_catalog(&id_ed, w, cx)))
                            .into_any_element(),
                        button_group_separator(false, p).into_any_element(),
                        group_segment_right(ElementId::Name(format!("cat-del-{}", it.id).into()), Some(IconName::TrashBin), None, BtnVariant::Ghost, BtnSize::Sm, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.request_delete(
                                    ConfirmDelete {
                                        table: "crm_catalog",
                                        ids: vec![id_del.clone()],
                                        heading: format!("¿Quitar «{nm}» del catálogo?"),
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
                ))
        }));

    let mut out = page.child(search_bar).child(grid);
    if items.is_empty() {
        out = out.child(div().text_sm().text_color(p.muted).child(format!("Nada coincide con «{q}».")));
    }
    out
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
    let is_invoice = doc_type == "invoice";
    let q = app.in_ventas_search.read(cx).value().trim().to_lowercase();
    let all_of_type: Vec<DocRecord> = app
        .snapshot
        .docs
        .iter()
        .filter(|d| d.doc_type == doc_type)
        .cloned()
        .collect();

    let emitted: Vec<&DocRecord> = all_of_type.iter().filter(|d| d.status != "draft" && d.status != "void").collect();
    let total_sum: f64 = emitted.iter().map(|d| doc_total_num(d).0).sum();
    let due_sum: f64 = emitted.iter().map(|d| doc_total_num(d).2).sum();
    let subtitle = if is_invoice {
        format!("{} emitidas · ${total_sum:.2} · ${due_sum:.2} por cobrar", emitted.len())
    } else {
        format!("{} emitidas · ${total_sum:.2}", emitted.len())
    };

    let page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(page_header(
            "VENTAS",
            title,
            subtitle,
            Some(
                hero_button_icon("doc-new", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));

    if all_of_type.is_empty() {
        return page.child(empty_state(
            ico,
            format!("Todavía no hay {}", title.to_lowercase()),
            "Se numeran solas por tipo y año, y se comparten con un enlace para ver, pagar o firmar.",
            Some(
                hero_button_icon("doc-emp", IconName::Plus, create_label, BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(ModalKind::NewDoc(doc_type), w, cx)))
                    .into_any_element(),
            ),
            p,
        ));
    }

    /* ── SalesCharts 8+4 exactos de `Documentos.jsx:47-138` ────────────────── */
    let labels: Vec<String> = app.snapshot.monthly_12m.iter().map(|m| m.label.clone()).collect();
    let hover_cols: Vec<AnyElement> = (0..labels.len())
        .map(|i| {
            div()
                .id(ElementId::Name(format!("dc-ch-hv-{i}").into()))
                .flex_1()
                .h_full()
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    if *h { this.docs_chart_focus = Some(i); cx.notify(); }
                    else if this.docs_chart_focus == Some(i) { this.docs_chart_focus = None; cx.notify(); }
                }))
                .into_any_element()
        })
        .collect();

    let charts_row = if is_invoice {
        let billed_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| {
            emitted.iter().filter(|d| d.issue_date.starts_with(&m.key)).map(|d| doc_total_num(d).0).sum()
        }).collect();
        let coll_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| m.collected).collect();
        let mut paid_v = 0.0;
        let mut open_v = 0.0;
        let mut over_v = 0.0;
        for d in &emitted {
            let (tot, paid, due) = doc_total_num(d);
            let st = d.computed_status();
            if st == "paid" {
                paid_v += tot;
            } else if st == "overdue" {
                over_v += due;
                paid_v += paid;
            } else {
                open_v += due;
                paid_v += paid;
            }
        }
        let d_parts = vec![
            DonutPart { label: "Cobrado".into(), value: paid_v, color: Some(p.success) },
            DonutPart { label: "Por cobrar".into(), value: open_v, color: Some(p.warning) },
            DonutPart { label: "Vencido".into(), value: over_v, color: Some(p.danger) },
        ];
        let d_folded = fold_parts(&d_parts, 5, p);
        let d_tot: f64 = d_folded.iter().map(|x| x.1).sum();
        let d_rows: Vec<AnyElement> = d_folded.iter().enumerate().map(|(i, (lbl, val, col))| {
            let pct = if d_tot > 0.0 { (*val / d_tot * 100.0).round() as u32 } else { 0 };
            div()
                .id(ElementId::Name(format!("dc-dn-{i}").into()))
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .bg(if app.docs_donut_focus == Some(i) { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    if *h { this.docs_donut_focus = Some(i); cx.notify(); }
                    else if this.docs_donut_focus == Some(i) { this.docs_donut_focus = None; cx.notify(); }
                }))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                .child(div().flex_1().text_xs().child(lbl.clone()))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("${val:.0}")))
                .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                .into_any_element()
        }).collect();

        div()
            .w_full()
            .grid()
            .grid_cols(12)
            .gap(px(16.0))
            .child(div().col_span(8).child(widget_pro(
                "Facturado y cobrado",
                Some("Últimos 12 meses, en USD".into()),
                None,
                false,
                composed_chart_hoverable(
                    labels,
                    vec![
                        ChartSeries { name: "Facturado".into(), kind: SeriesKind::Bar, color: p.cat_other, values: billed_m },
                        ChartSeries { name: "Cobrado".into(), kind: SeriesKind::Bar, color: p.chart_in, values: coll_m },
                    ],
                    190.0,
                    false,
                    app.docs_chart_focus,
                    hover_cols,
                    vec![],
                    "$",
                    "",
                    p,
                ),
                p,
            )))
            .child(div().col_span(4).child(widget_pro(
                "Cómo están",
                Some("Lo emitido, por estado".into()),
                None,
                false,
                donut_chart_pro(&d_parts, "Emitido", format!("${d_tot:.0}"), 138.0, DonutLayout::Stack, app.docs_donut_focus, d_rows, p),
                p,
            )))
    } else {
        let sent_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| {
            emitted.iter().filter(|d| d.issue_date.starts_with(&m.key)).count() as f64
        }).collect();
        let acc_m: Vec<f64> = app.snapshot.monthly_12m.iter().map(|m| {
            emitted.iter().filter(|d| d.computed_status() == "accepted" && d.issue_date.starts_with(&m.key)).count() as f64
        }).collect();
        let acc_n = emitted.iter().filter(|d| d.computed_status() == "accepted").count();
        let lost_n = emitted.iter().filter(|d| matches!(d.computed_status().as_str(), "declined" | "expired")).count();
        let wait_n = emitted.len().saturating_sub(acc_n + lost_n);
        let rate_desc = if acc_n + lost_n > 0 {
            format!("{} % aceptadas de las cerradas", (acc_n * 100) / (acc_n + lost_n))
        } else {
            "Aún ninguna cerrada".into()
        };
        let d_parts = vec![
            DonutPart { label: "Aceptadas".into(), value: acc_n as f64, color: Some(p.success) },
            DonutPart { label: "Esperando".into(), value: wait_n as f64, color: Some(p.accent) },
            DonutPart { label: "Rechazadas / caduc.".into(), value: lost_n as f64, color: Some(p.danger) },
        ];
        let d_folded = fold_parts(&d_parts, 5, p);
        let d_tot: f64 = d_folded.iter().map(|x| x.1).sum();
        let d_rows: Vec<AnyElement> = d_folded.iter().enumerate().map(|(i, (lbl, val, col))| {
            let pct = if d_tot > 0.0 { (*val / d_tot * 100.0).round() as u32 } else { 0 };
            div()
                .id(ElementId::Name(format!("dc-dn-{i}").into()))
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .bg(if app.docs_donut_focus == Some(i) { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                .on_hover(cx.listener(move |this, h: &bool, _w, cx| {
                    if *h { this.docs_donut_focus = Some(i); cx.notify(); }
                    else if this.docs_donut_focus == Some(i) { this.docs_donut_focus = None; cx.notify(); }
                }))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(*col))
                .child(div().flex_1().text_xs().child(lbl.clone()))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(format!("{val:.0}")))
                .child(div().w(px(34.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct}%")))
                .into_any_element()
        }).collect();

        div()
            .w_full()
            .grid()
            .grid_cols(12)
            .gap(px(16.0))
            .child(div().col_span(8).child(widget_pro(
                "Enviadas y aceptadas",
                Some("Por mes de emisión, en los últimos 12 meses".into()),
                None,
                false,
                composed_chart_hoverable(
                    labels,
                    vec![
                        ChartSeries { name: "Enviadas".into(), kind: SeriesKind::Bar, color: p.cat_other, values: sent_m },
                        ChartSeries { name: "Aceptadas".into(), kind: SeriesKind::Bar, color: p.success, values: acc_m },
                    ],
                    190.0,
                    false,
                    app.docs_chart_focus,
                    hover_cols,
                    vec![],
                    "",
                    "",
                    p,
                ),
                p,
            )))
            .child(div().col_span(4).child(widget_pro(
                "En qué quedaron",
                Some(rate_desc.into()),
                None,
                false,
                donut_chart_pro(&d_parts, "Enviadas", emitted.len().to_string(), 138.0, DonutLayout::Stack, app.docs_donut_focus, d_rows, p),
                p,
            )))
    };

    /* ── Filtros deslizantes por estado con conteos (`Documentos.jsx:24-40`) ── */
    let filter_defs: Vec<(&'static str, &'static str)> = if is_invoice {
        vec![("all", "Todas"), ("open", "Por cobrar"), ("overdue", "Vencidas"), ("paid", "Pagadas"), ("draft", "Borradores")]
    } else {
        vec![("all", "Todas"), ("waiting", "Esperando"), ("accepted", "Aceptadas"), ("closed", "Cerradas"), ("draft", "Borradores")]
    };
    let matches_filter = |st: &str, f: &str| -> bool {
        match f {
            "open" => matches!(st, "pending" | "partial" | "overdue" | "sent" | "viewed"),
            "overdue" => st == "overdue",
            "paid" => st == "paid",
            "draft" => st == "draft",
            "waiting" => matches!(st, "sent" | "viewed" | "pending"),
            "accepted" => st == "accepted",
            "closed" => matches!(st, "declined" | "expired" | "void"),
            _ => true,
        }
    };

    let f_idx = filter_defs.iter().position(|(k, _)| *k == app.docs_filter).unwrap_or(0);
    let filter_tabs = sliding_tabs(
        &app.tabs_reg,
        "docs-filter-tabs",
        f_idx,
        TabsVariant::Track,
        filter_defs
            .iter()
            .enumerate()
            .map(|(i, &(k, lbl))| {
                let cnt = all_of_type.iter().filter(|d| matches_filter(&d.computed_status(), k)).count();
                tab_item(
                    ElementId::Name(format!("df-{doc_type}-{k}").into()),
                    None,
                    format!("{lbl} ({cnt})"),
                    i == f_idx,
                    TabsVariant::Track,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.docs_filter = k;
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect(),
        p,
    );

    let toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(filter_tabs)
        .child(
            div()
                .w(px(280.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon(IconName::Magnifier, 15.0, p.muted))
                .child(div().flex_1().child(Input::new(&app.in_ventas_search))),
        );

    let mut docs: Vec<DocRecord> = all_of_type
        .into_iter()
        .filter(|d| {
            if !matches_filter(&d.computed_status(), app.docs_filter) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            let cust = app.snapshot.customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.as_str()).unwrap_or("");
            d.number.to_lowercase().contains(&q) || cust.to_lowercase().contains(&q) || d.notes.to_lowercase().contains(&q)
        })
        .collect();

    let dir = app.grid_sort_dir;
    docs.sort_by(|a, b| {
        let ord = match app.grid_sort_col {
            "total" => doc_total_num(a).0.partial_cmp(&doc_total_num(b).0).unwrap_or(std::cmp::Ordering::Equal),
            "status" => a.computed_status().cmp(&b.computed_status()),
            "number" => a.number.cmp(&b.number),
            "due" => a.due_date.as_deref().unwrap_or("").cmp(b.due_date.as_deref().unwrap_or("")),
            _ => a.issue_date.cmp(&b.issue_date),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });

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
        grid_col_header("dc-s-num", "Número", Some(125.0), false, (app.grid_sort_col == "number").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("number", cx)))
            .into_any_element(),
        div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Cliente").into_any_element(),
        grid_col_header("dc-s-dt", "Fecha", Some(100.0), false, (app.grid_sort_col == "date").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("date", cx)))
            .into_any_element(),
        grid_col_header("dc-s-due", if is_invoice { "Vence" } else { "Válida hasta" }, Some(100.0), false, (app.grid_sort_col == "due").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("due", cx)))
            .into_any_element(),
        grid_col_header("dc-s-tot", "Total", Some(115.0), true, (app.grid_sort_col == "total").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("total", cx)))
            .into_any_element(),
        grid_col_header("dc-s-st", "Estado", Some(110.0), false, (app.grid_sort_col == "status").then_some(dir), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_sort("status", cx)))
            .into_any_element(),
        div().w(px(230.0)).text_right().pr(px(8.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Acciones").into_any_element(),
    ];

    let rows: Vec<AnyElement> = docs
        .into_iter()
        .map(|d| {
            let (tot, paid, due) = doc_total_num(&d);
            let st = d.computed_status();
            let did_sel = d.id.clone();
            let did_ed = d.id.clone();
            let did_pdf = d.id.clone();
            let did_lnk = d.id.clone();
            let did_pay = d.id.clone();
            let did_conv = d.id.clone();
            let is_sel = app.selected_ids.contains(&d.id);
            let cust_name = app
                .snapshot
                .customers
                .iter()
                .find(|c| c.id == d.customer_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Sin cliente");
            let due_txt = d.due_date.as_deref().or(d.valid_until.as_deref()).unwrap_or("—").to_string();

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
                        .id(ElementId::Name(format!("dc-num-{}", d.id).into()))
                        .w(px(125.0))
                        .cursor_pointer()
                        .on_click(cx.listener({
                            let did = did_ed.clone();
                            move |this, _ev, _w, cx| this.open_doc_editor(&did, cx)
                        }))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if d.number.is_empty() { p.muted } else { p.fg })
                        .child(if d.number.is_empty() { "Borrador".into() } else { d.number.clone() })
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
                        .gap(px(8.0))
                        .child(person_avatar(cust_name, p))
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(cust_name.to_string()))
                        .into_any_element(),
                    div().w(px(100.0)).text_xs().text_color(p.muted).child(d.issue_date.clone()).into_any_element(),
                    div().w(px(100.0)).text_xs().text_color(p.muted).child(due_txt).into_any_element(),
                    div()
                        .w(px(115.0))
                        .flex()
                        .flex_col()
                        .items_end()
                        .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("${tot:.2}")))
                        .children((is_invoice && paid > 0.004 && due > 0.004).then(|| {
                            div().text_xs().text_color(p.muted).child(format!("faltan ${due:.2}"))
                        }))
                        .into_any_element(),
                    div().w(px(110.0)).child(status_chip(&st, p)).into_any_element(),
                    div()
                        .w(px(230.0))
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
                        .children((is_invoice && due > 0.01 && st != "void").then(|| {
                            hero_button_icon(ElementId::Name(format!("dc-{}", d.id).into()), IconName::CircleDollar, "Cobrar", BtnVariant::Soft(Tone::Success), p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_pay, due, cx)))
                        }))
                        .children((!is_invoice && !matches!(st.as_str(), "void" | "declined" | "expired")).then(|| {
                            icon_button(ElementId::Name(format!("dv-{}", d.id).into()), IconName::Receipt, BtnVariant::Soft(Tone::Accent), BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_doc_to_invoice(&did_conv, cx)))
                        }))
                        .into_any_element(),
                ],
                p,
            )
            .into_any_element()
        })
        .collect();

    page.child(charts_row).child(toolbar).child(data_grid_shell(
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(soft_chip(format!("{} documentos", rows.len()), Tone::Default, p))
                .child(div().text_xs().text_color(p.muted).child("Toca cualquier documento para abrir la hoja o marca filas para CSV / anular."))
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
