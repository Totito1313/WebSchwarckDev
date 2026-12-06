//! Selectores avanzados y capas modales HeroUI v3 (Fase P3):
//! - `Select`: disparador estilizado HeroUI (`field_bg`, `rounded-[14px]`, `ChevronDown`) + `ListBox` con `Check`.
//! - `Calendar` / `DatePicker`: calendario mensual interactivo gregoriano (sin dependencias extra) con
//!   días de la semana `L M X J V S D`, botón mes anterior/siguiente y píldora activa `--accent`.
//! - `Drawer`: panel lateral derecho deslizante a altura completa (`animate_drawer_enter`, `220 ms`).
//! - `AlertDialog`: diálogo de confirmación destructiva con icono rojo suave, mensaje y botones `Cancelar` / `Eliminar`.

use crate::icons::{IconName, icon};
use crate::motion::{animate_drawer_enter, animate_modal_enter, animate_popover_enter};
use crate::overlays::separator_h;
use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, Deferred, Div, ElementId, FontWeight, InteractiveElement, MouseButton,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, deferred, div, hsla,
    px,
};

/* ── Select + ListBox HeroUI v3 ──────────────────────────────────────────── */

/// Disparador `Select.Trigger` HeroUI v3.
pub fn select_trigger(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    value_text: impl Into<SharedString>,
    is_placeholder: bool,
    open: bool,
    p: Palette,
) -> Div {
    let mut wrap = div().flex().flex_col().gap(px(5.0));
    if let Some(lbl) = label {
        wrap = wrap.child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .child(lbl),
        );
    }
    wrap.child(
        div()
            .id(id)
            .h(px(38.0))
            .min_w(px(190.0))
            .px(px(12.0))
            .rounded(px(14.0))
            .bg(p.field_bg)
            .border_1()
            .border_color(if open { p.accent } else { p.border })
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .hover(move |s| s.bg(p.surface_tertiary))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_placeholder { p.muted } else { p.fg })
                    .child(value_text.into()),
            )
            .child(icon(IconName::ChevronDown, 14.0, p.muted)),
    )
}

/// Opción seleccionable `ListBox.Item` con marca `Check` a la derecha.
pub fn listbox_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let mut text = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .text_xs()
                .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(p.fg)
                .child(label.into()),
        );
    if let Some(d) = description {
        text = text.child(div().text_xs().text_color(p.muted).child(d));
    }

    let mut row = div()
        .id(id)
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .bg(if selected {
            p.tone_soft_bg(Tone::Accent)
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(text);

    if selected {
        row = row.child(icon(IconName::Check, 13.0, p.accent_soft_fg));
    }
    row
}

/* ── Calendar & DatePicker HeroUI v3 (aritmética gregoriana exacta) ──────── */

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap_year(year) { 29 } else { 28 },
        _ => 30,
    }
}

/// Día de la semana (0 = Lunes .. 6 = Domingo) usando algoritmo de Sakamoto.
pub fn weekday_monday_zero(year: i32, month: u32, day: u32) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let m = month.clamp(1, 12) as usize;
    let sun_zero = ((y + y / 4 - y / 100 + y / 400 + T[m - 1] + day as i32) % 7 + 7) % 7;
    ((sun_zero + 6) % 7) as usize
}

pub fn month_name_es(month: u32) -> &'static str {
    match month {
        1 => "Enero",
        2 => "Febrero",
        3 => "Marzo",
        4 => "Abril",
        5 => "Mayo",
        6 => "Junio",
        7 => "Julio",
        8 => "Agosto",
        9 => "Septiembre",
        10 => "Octubre",
        11 => "Noviembre",
        12 => "Diciembre",
        _ => "Mes",
    }
}

pub fn step_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    let ny = total.div_euclid(12);
    let nm = (total.rem_euclid(12) + 1) as u32;
    (ny, nm)
}

/// Rejilla del mes `Calendar` HeroUI v3 (42 celdas o 35 según semanas del mes).
/// Recibe los botones `prev_btn`, `next_btn` y las celdas de día construidas por el llamador.
pub fn calendar_shell(
    year: i32,
    month: u32,
    prev_btn: AnyElement,
    next_btn: AnyElement,
    day_cells: Vec<AnyElement>,
    p: Palette,
) -> Div {
    let weekdays = ["L", "M", "X", "J", "V", "S", "D"];
    let mut rows = div().flex().flex_col().gap(px(4.0));
    let mut iter = day_cells.into_iter();
    loop {
        let week: Vec<AnyElement> = iter.by_ref().take(7).collect();
        if week.is_empty() {
            break;
        }
        rows = rows.child(div().flex().items_center().gap(px(4.0)).children(week));
    }

    div()
        .w(px(272.0))
        .rounded(px(22.0))
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(prev_btn)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(format!("{} {}", month_name_es(month), year)),
                )
                .child(next_btn),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .children(weekdays.into_iter().map(|wd| {
                    div()
                        .w(px(32.0))
                        .h(px(24.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(wd)
                })),
        )
        .child(rows)
}

/// Celda individual de día para `calendar_shell`.
pub fn calendar_day_cell(
    id: impl Into<ElementId>,
    day: Option<u32>,
    selected: bool,
    is_today: bool,
    p: Palette,
) -> Stateful<Div> {
    let mut cell = div()
        .id(id)
        .w(px(32.0))
        .h(px(32.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(if selected || is_today { FontWeight::SEMIBOLD } else { FontWeight::NORMAL });

    if let Some(d) = day {
        cell = cell.cursor_pointer().child(d.to_string());
        if selected {
            cell = cell.bg(p.accent).text_color(p.accent_fg);
        } else if is_today {
            cell = cell
                .border_1()
                .border_color(p.accent)
                .text_color(p.accent_soft_fg)
                .hover(move |s| s.bg(p.surface_tertiary));
        } else {
            cell = cell
                .text_color(p.fg)
                .hover(move |s| s.bg(p.surface_tertiary));
        }
    }
    cell
}

/// Disparador `DatePicker` con icono `Calendar` y fecha formateada `YYYY-MM-DD`.
pub fn date_picker_trigger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    date_iso: impl Into<SharedString>,
    open: bool,
    p: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(label.into()))
        .child(
            div()
                .id(id)
                .h(px(38.0))
                .w(px(210.0))
                .px(px(12.0))
                .rounded(px(14.0))
                .bg(p.field_bg)
                .border_1()
                .border_color(if open { p.accent } else { p.border })
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_tertiary))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(date_iso.into()))
                .child(icon(IconName::Calendar, 15.0, p.muted)),
        )
}

/* ── Drawer lateral derecho HeroUI v3 (`Drawer.Content placement="right"`) ─ */

#[allow(clippy::too_many_arguments)]
pub fn drawer_right_shell(
    seq: u64,
    eyebrow: impl Into<SharedString>,
    heading: impl Into<SharedString>,
    close_btn: AnyElement,
    body: AnyElement,
    footer: Option<AnyElement>,
    p: Palette,
) -> Div {
    let mut panel = div()
        .w(px(470.0))
        .h_full()
        .bg(p.overlay)
        .border_l_1()
        .border_color(p.fg.opacity(if p.dark { 0.14 } else { 0.10 }))
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(22.0))
                .py(px(18.0))
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(eyebrow.into()))
                        .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(heading.into())),
                )
                .child(close_btn),
        )
        .child(separator_h(p))
        .child(
            div()
                .id("drawer-scroll-body")
                .flex_1()
                .overflow_y_scroll()
                .p(px(22.0))
                .child(body),
        );

    if let Some(ft) = footer {
        panel = panel.child(separator_h(p)).child(
            div()
                .px(px(22.0))
                .py(px(14.0))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(ft),
        );
    }

    div()
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .flex()
        .justify_end()
        .child(animate_drawer_enter(
            ElementId::Name(format!("drawer-r-{seq}").into()),
            panel,
        ))
}

/* ── ComboBox multiselección + Menú contextual HeroUI v3 ─────────────────── */

/// Disparador compacto de `ComboBox` multiselección HeroUI v3 que muestra el contador
/// de ítems seleccionados y sincroniza con la `ActionBar` flotante inferior.
pub fn combobox_trigger(
    id: impl Into<ElementId>,
    placeholder: impl Into<SharedString>,
    selected_count: usize,
    open: bool,
    p: Palette,
) -> Stateful<Div> {
    let has_sel = selected_count > 0;
    let mut trigger = div()
        .id(id)
        .h(px(30.0))
        .px(px(10.0))
        .rounded_full()
        .bg(if has_sel {
            p.tone_soft_bg(Tone::Accent)
        } else {
            p.surface_secondary
        })
        .border_1()
        .border_color(if open || has_sel { p.accent } else { p.border })
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(icon(
            IconName::ListCheck,
            13.0,
            if has_sel { p.accent_soft_fg } else { p.muted },
        ))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if has_sel { p.accent_soft_fg } else { p.muted })
                .child(if has_sel {
                    SharedString::from(format!(
                        "{selected_count} {}",
                        if selected_count == 1 { "seleccionado" } else { "seleccionados" }
                    ))
                } else {
                    placeholder.into()
                }),
        )
        .child(icon(
            if open { IconName::ChevronUp } else { IconName::ChevronDown },
            12.0,
            if has_sel { p.accent_soft_fg } else { p.muted },
        ));
    trigger = trigger.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    trigger
}

/// Opción de menú desplegable seleccionable HeroUI v3 (`DataGrid.jsx:156-226`:
/// `<Dropdown.Item><Dropdown.ItemIndicator /><Label>…</Label></Dropdown.Item>`):
/// indicador `Check` limpio a la izquierda (sin caja cuadrada), texto `text-sm` (`14 px`) y sufijo opcional (`↑`/`↓`).
pub fn dropdown_check_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    trailing: Option<SharedString>,
    checked: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .children(checked.then(|| icon(IconName::Check, 13.0, p.fg))),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_sm()
                .font_weight(if checked { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(p.fg)
                .child(label.into()),
        )
        .children(trailing.map(|t| div().text_xs().text_color(p.muted).child(t)))
}

/// Opción seleccionable dentro de `combobox_popover` con `hero_checkbox` + subtítulo/importe.
pub fn combobox_item(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    trailing: Option<SharedString>,
    checked: bool,
    p: Palette,
) -> Stateful<Div> {
    let mut mid = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .text_xs()
                .font_weight(if checked { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(p.fg)
                .child(title.into()),
        );
    if let Some(sub) = subtitle {
        mid = mid.child(div().text_xs().text_color(p.muted).child(sub));
    }

    div()
        .id(id)
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .bg(if checked {
            p.tone_soft_bg(Tone::Accent)
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .flex_none()
                .rounded(px(5.0))
                .bg(if checked { p.accent } else { p.surface })
                .border_1()
                .border_color(if checked { p.accent } else { p.border })
                .flex()
                .items_center()
                .justify_center()
                .children(checked.then(|| icon(IconName::Check, 11.0, p.accent_fg))),
        )
        .child(mid)
        .children(trailing.map(|t| {
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(t)
        }))
}

/// Panel desplegable animado de `ComboBox` multiselección HeroUI v3 (`deferred` + `occlude()`
/// para pintarse siempre encima de botones, filas y widgets hermanos sin transparencia).
pub fn combobox_popover(
    seq: u64,
    heading: impl Into<SharedString>,
    header_actions: Vec<AnyElement>,
    items: Vec<AnyElement>,
    width_px: f32,
    p: Palette,
) -> Deferred {
    let border_c = p.fg.opacity(if p.dark { 0.16 } else { 0.11 });
    let panel = div()
        .w(px(width_px))
        .rounded(px(22.0))
        .bg(p.overlay)
        .border_1()
        .border_color(border_c)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(8.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .px(px(6.0))
                .py(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(heading.into()),
                )
                .child(div().flex().items_center().gap(px(4.0)).children(header_actions)),
        )
        .child(separator_h(p))
        .child(
            div()
                .id(ElementId::Name(format!("cbx-scroll-{seq}").into()))
                .max_h(px(240.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(items),
        );

    deferred(animate_popover_enter(
        ElementId::Name(format!("cbx-pop-{seq}").into()),
        panel,
    ))
    .with_priority(22)
}

/// Menú contextual flotante HeroUI v3 (`deferred` + `occlude()`) para acciones rápidas sobre
/// filas, selectores o widgets — garantizado siempre por encima de todo el contenido.
pub fn context_menu_popover(
    seq: u64,
    heading: Option<SharedString>,
    items: Vec<AnyElement>,
    width_px: f32,
    p: Palette,
) -> Deferred {
    let border_c = p.fg.opacity(if p.dark { 0.16 } else { 0.11 });
    let mut panel = div()
        .w(px(width_px))
        .rounded(px(22.0))
        .bg(p.overlay)
        .border_1()
        .border_color(border_c)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(6.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(2.0));

    if let Some(h) = heading {
        panel = panel
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(4.0))
                    .pb(px(5.0))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(h),
            )
            .child(separator_h(p));
    }
    panel = panel.child(
        div()
            .id(ElementId::Name(format!("ctx-scroll-{seq}").into()))
            .max_h(px(300.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(items),
    );

    deferred(animate_popover_enter(
        ElementId::Name(format!("ctx-menu-{seq}").into()),
        panel,
    ))
    .with_priority(22)
}

/* ── AlertDialog destructivo HeroUI v3 ───────────────────────────────────── */

#[allow(clippy::too_many_arguments)]
pub fn alert_dialog_shell(
    seq: u64,
    heading: impl Into<SharedString>,
    body: impl Into<SharedString>,
    cancel_btn: AnyElement,
    confirm_btn: AnyElement,
    close_btn: AnyElement,
    p: Palette,
) -> Div {
    let card = div()
        .w(px(410.0))
        .rounded(px(26.0))
        .bg(p.overlay)
        .border_1()
        .border_color(p.fg.opacity(if p.dark { 0.16 } else { 0.11 }))
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(22.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .w(px(38.0))
                                .h(px(38.0))
                                .rounded_full()
                                .bg(p.tone_soft_bg(Tone::Danger))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(IconName::CircleExclamation, 19.0, p.danger_soft_fg)),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.fg)
                                .child(heading.into()),
                        ),
                )
                .child(close_btn),
        )
        .child(div().text_sm().text_color(p.muted).child(body.into()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .pt(px(4.0))
                .child(cancel_btn)
                .child(confirm_btn),
        );

    div()
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .flex()
        .items_center()
        .justify_center()
        .child(animate_modal_enter(
            ElementId::Name(format!("alert-dlg-{seq}").into()),
            card,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gregorian_calendar_math_handles_leap_years_and_weekdays() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2026));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        // 2026-12-06 es Domingo -> índice 6 (Lunes = 0)
        assert_eq!(weekday_monday_zero(2026, 12, 6), 6);
        assert_eq!(step_month(2026, 12, 1), (2027, 1));
        assert_eq!(step_month(2026, 1, -1), (2025, 12));
    }
}
