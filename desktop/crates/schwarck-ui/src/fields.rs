//! Campos de formulario HeroUI v3 exactos para `FormModal` (`src/ui/negocio/fields.jsx`):
//! - `TextField` (`textfield.css` + `input.css` + `label.css` + `description.css`): columna `gap-1`,
//!   etiqueta `text-sm font-medium`, grupo `h-9 rounded-field bg-field px-3 text-sm`, hover
//!   `bg-field-hover`, foco `ring-2 ring-focus` (anillo `--accent` sin desplazar el layout) y
//!   descripción `text-xs text-muted`.
//! - `TextArea` (`textarea.css`): igual pero `min-h-[38px]` y alto libre.
//! - `Select` (`select.css` + `list-box-item.css`): disparador `min-h-9 pe-7` con `ChevronDown`
//!   `size-4` en `--field-placeholder`, popover `bg-overlay rounded-[22px]` con `ListBox p-1.5`.
//! - `DateField` (`date-input-group.css`): grupo `h-9` con el icono de calendario como sufijo.
//!
//! Los controles de texto los aporta `gpui-component` (`Input::appearance(false)`); aquí solo se
//! dibuja el marco, así `schwarck-ui` no depende de `gpui-component`.

use crate::feedback::{Pressable, ScrollAxis, ripple_color, ripple_on, scroll_shadow};
use crate::icons::{IconName, icon};
use crate::motion::animate_popover_enter;
use crate::pickers::{days_in_month, month_name_es, step_month, weekday_monday_zero};
use crate::tokens::{ControlSize, Palette, Radius, Space, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, Anchored, AnchoredPositionMode, AnyElement, App, Bounds, BoxShadow, CursorStyle,
    Deferred, DispatchPhase, Div, Element, ElementId, FontWeight, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, SharedString, Stateful,
    StatefulInteractiveElement, Style, Styled, Window, anchored, deferred, div, fill, hsla, point,
    px, rgb, size,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Alto de `Input`/`Select.Trigger`/`DateField.Group` (`ControlSize::Md` = 36 px).
pub const FIELD_HEIGHT: f32 = ControlSize::Md.height();
/// `--field-radius` del tema Schwarck (`0.875rem`).
pub const FIELD_RADIUS: f32 = 14.0;

/// Etiqueta `Label` (`label.css`: `text-sm font-medium text-foreground`), con el asterisco
/// `after:ms-0.5 after:text-danger` cuando el campo es obligatorio.
pub fn hero_label(text: impl Into<SharedString>, required: bool, p: Palette) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .child(text.into());
    if required {
        row = row.child(div().ml(px(2.0)).text_color(p.danger).child("*"));
    }
    row
}

/// `Description` (`description.css`: `text-xs text-muted`).
pub fn hero_description(text: impl Into<SharedString>, p: Palette) -> Div {
    div().text_xs().text_color(p.muted).child(text.into())
}

/// Un campo con varias opciones a la vez (las redes de una publicación): su `Label`, las
/// opciones (`toggle_button` de cada una) en una fila que baja de línea y su `Description`.
pub fn multi_toggle_field(label: impl Into<SharedString>, required: bool, options: Vec<AnyElement>, description: Option<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::Xs)
        .child(hero_label(label, required, p))
        .child(div().flex().flex_wrap().gap_token(Space::S).children(options))
        .when_some(description, |d, text| d.child(hero_description(text, p)))
}

/// Marco del control (`input.css` / `date-input-group.css`): `h-9 rounded-field bg-field`,
/// hover `bg-field-hover`, foco `ring-2 ring-focus`, inválido `outline-1 outline-danger`.
pub fn hero_field_group(control: AnyElement, focused: bool, invalid: bool, p: Palette) -> Div {
    hero_field_frame(control, focused, invalid, Some(FIELD_HEIGHT), p)
}

/// Marco genérico: `height = None` para `TextArea` (`min-h-[38px]`, crece con el contenido).
pub fn hero_field_frame(
    control: AnyElement,
    focused: bool,
    invalid: bool,
    height: Option<f32>,
    p: Palette,
) -> Div {
    field_frame(control, focused, invalid, height, (p.field_bg, p.field_hover), p)
}

/// `Input variant="secondary"`: el campo sobre `--default`, para ponerlo encima de otra superficie.
pub fn hero_field_secondary(control: AnyElement, focused: bool, p: Palette) -> Div {
    field_frame(control, focused, false, Some(FIELD_HEIGHT), (p.surface_tertiary, p.default_hover), p)
}

fn field_frame(control: AnyElement, focused: bool, invalid: bool, height: Option<f32>, (bg, hover_bg): (gpui::Hsla, gpui::Hsla), p: Palette) -> Div {
    let mut frame = div()
        .w_full()
        .min_w(px(0.0))
        .rounded(px(FIELD_RADIUS))
        .bg(bg)
        .text_sm()
        .text_color(p.fg)
        .flex()
        .items_center()
        .overflow_hidden()
        .child(div().flex_1().min_w(px(0.0)).h_full().flex().items_center().child(control));
    frame = match height {
        Some(h) => frame.h(px(h)),
        None => frame.min_h(px(38.0)).items_start(),
    };
    if invalid {
        frame = frame.shadow(p.field_invalid_ring(focused));
    } else if focused {
        frame = frame.shadow(p.field_focus_ring());
    } else {
        frame = frame.hover(move |s| s.bg(hover_bg));
    }
    frame
}

/// `TextField` completo: etiqueta, control, descripción y error (`textfield.css`: `flex-col gap-1`).
/// Con error, la descripción se oculta (`[data-invalid] [data-slot=description] { hidden }`).
pub fn hero_text_field(
    label: Option<SharedString>,
    required: bool,
    description: Option<SharedString>,
    error: Option<SharedString>,
    control: impl IntoElement,
    p: Palette,
) -> Div {
    let mut col = div().w_full().min_w(px(0.0)).flex().flex_col().gap_token(Space::Xs);
    if let Some(l) = label {
        col = col.child(hero_label(l, required, p));
    }
    col = col.child(control);
    match (error, description) {
        (Some(e), _) => col.child(div().px(px(4.0)).text_xs().text_color(p.danger).child(e)),
        (None, Some(d)) => col.child(hero_description(d, p)),
        (None, None) => col,
    }
}

/// Disparador `Select.Trigger` (`select.css`): `min-h-9 rounded-field bg-field px-3 py-2 pe-7 text-sm`,
/// valor `text-current` o `text-field-placeholder`, indicador `ChevronDown size-4` a `end-2`
/// (rota 180° al abrir) y hover `bg-field-hover`.
pub fn hero_select_trigger(
    id: impl Into<ElementId>,
    value_text: impl Into<SharedString>,
    is_placeholder: bool,
    open: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover_bg = p.field_hover;
    let mut trigger = div()
        .id(id)
        .relative()
        .w_full()
        .min_w(px(0.0))
        .h(px(FIELD_HEIGHT))
        .pl(px(12.0))
        .pr(px(28.0))
        .rounded(px(FIELD_RADIUS))
        .bg(p.field_bg)
        .text_sm()
        .cursor_pointer()
        .flex()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color(if is_placeholder { p.field_placeholder } else { p.fg })
                .child(value_text.into()),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(8.0))
                .flex()
                .items_center()
                .child(icon(
                    if open { IconName::ChevronUp } else { IconName::ChevronDown },
                    16.0,
                    p.field_placeholder,
                )),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    if open {
        trigger = trigger.shadow(p.field_focus_ring());
    } else {
        trigger = trigger.hover(move |s| s.bg(hover_bg));
    }
    trigger
}

/// Disparador de `DatePicker` (`date-input-group.css`): `h-9 rounded-field bg-field px-3 text-sm`
/// con el indicador de calendario (`size-4`, `--field-placeholder`) como sufijo `me-3`.
pub fn hero_date_trigger(
    id: impl Into<ElementId>,
    display_text: impl Into<SharedString>,
    is_placeholder: bool,
    open: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover_bg = p.field_hover;
    let mut trigger = div()
        .id(id)
        .w_full()
        .min_w(px(0.0))
        .h(px(FIELD_HEIGHT))
        .pl(px(12.0))
        .pr(px(12.0))
        .rounded(px(FIELD_RADIUS))
        .bg(p.field_bg)
        .text_sm()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_color(if is_placeholder { p.field_placeholder } else { p.fg })
                .child(display_text.into()),
        )
        .child(icon(IconName::Calendar, 16.0, p.field_placeholder))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    if open {
        trigger = trigger.shadow(p.field_focus_ring());
    } else {
        trigger = trigger.hover(move |s| s.bg(hover_bg));
    }
    trigger
}

/// Fecha ISO `2026-12-06` → `6/12/2026`, como pinta los segmentos el `DateField` de React Aria en `es-VE`.
pub fn format_date_es(iso: &str) -> Option<String> {
    let mut it = iso.trim().splitn(3, '-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.get(..2).and_then(|s| s.parse().ok())?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(format!("{d}/{m}/{y}"))
}

/// `ListBox.Item` (`list-box-item.css`): `min-h-9 rounded-2xl px-2.5 py-1.5 gap-3 text-sm`, hover
/// `bg-default`, indicador `Check` (`size-2.5`) a `end-2` dentro de `pe-7`, descripción `text-xs text-muted`.
pub fn hero_listbox_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    selected: bool,
    danger: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if danger { p.danger } else { p.fg };
    let hover_bg = p.surface_tertiary;
    let mut text = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_sm().text_color(fg).child(label.into()));
    if let Some(d) = description {
        text = text.child(div().text_xs().line_height(px(16.0)).text_color(p.muted).child(d));
    }
    div()
        .id(id)
        .relative()
        .w_full()
        .flex_shrink_0()
        .min_h(ControlSize::Md.height_px())
        .pl(px(10.0))
        .pr(px(28.0))
        .py(px(6.0))
        .rounded_token(Radius::Card)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap_token(Space::M)
        .child(text)
        .children(selected.then(|| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(8.0))
                .w(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::Check, 12.0, if danger { p.danger } else { p.fg }))
        }))
        .ripple(if danger { p.danger.opacity(0.16) } else { ripple_color(p) }, 16.0)
}

/// Separación del popover respecto a su disparador (`offset` por defecto de React Aria: 8 px).
pub const POPOVER_OFFSET: f32 = 8.0;

/// Coloca un popover bajo su disparador (`placement="bottom start"`, `offset` 8) y, como
/// `useOverlayPosition` de React Aria, lo pasa encima si abajo no cabe en la ventana. Se pinta
/// en el padre `relative` del disparador, con el disparador arriba a la izquierda.
fn anchored_below(trigger_w: f32, trigger_h: f32, panel: impl IntoElement) -> Anchored {
    anchored()
        .position_mode(AnchoredPositionMode::Local)
        .attach(
            Bounds::new(point(px(0.0), px(0.0)), size(px(trigger_w), px(trigger_h))),
            Anchor::BottomLeft,
        )
        .anchor(Anchor::TopLeft)
        .offset(point(px(0.0), px(POPOVER_OFFSET)))
        .child(panel)
}

/// `Select.Popover` + `ListBox` (`select.css`): `bg-overlay`, radio `min(32px, 16px + 6px)` = 22 px,
/// `--overlay-shadow`, `ListBox p-1.5` con `mt-1` entre opciones, desplazable, del ancho del
/// disparador (`width_px`). GPUI pinta todos los `deferred` por prioridad global: 22 en pantalla,
/// 47 dentro de un `Modal` (45). Va como hijo del contenedor `relative` del disparador.
pub fn hero_select_popover(
    seq: u64,
    width_px: f32,
    items: Vec<AnyElement>,
    priority: usize,
    p: Palette,
) -> Deferred {
    let panel = div()
        .w(px(width_px))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            scroll_shadow("ss", div()
                .id(ElementId::Name(format!("sel-scroll-{seq}").into()))
                .max_h(px(300.0))
                .overflow_y_scroll()
                .p(px(6.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(items), ScrollAxis::Vertical, p.overlay),
        );
    deferred(anchored_below(
        width_px,
        FIELD_HEIGHT,
        animate_popover_enter(ElementId::Name(format!("sel-pop-{seq}").into()), panel),
    ))
    .with_priority(priority)
}

/// Panel de `DatePicker.Popover` (`date-picker.css`: `bg-overlay p-3`, radio
/// `min(32px, --radius × 2.5)` = 20 px con `--radius: 0.5rem`, `--overlay-shadow`) que envuelve el
/// `Calendar` ya construido; `trigger_w` es el ancho del `DateInputGroup` al que se ancla.
pub fn hero_date_popover(seq: u64, trigger_w: f32, calendar: AnyElement, priority: usize, p: Palette) -> Deferred {
    let panel = div()
        .p(px(12.0))
        .rounded(px(20.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(calendar);
    deferred(anchored_below(
        trigger_w,
        FIELD_HEIGHT,
        animate_popover_enter(ElementId::Name(format!("date-pop-{seq}").into()), panel),
    ))
    .with_priority(priority)
}

/// Rejilla del cuerpo de `FormModal` (`fields.jsx:56`: `grid gap-4 sm:grid-cols-2`).
/// Cada celda indica si ocupa las dos columnas (`sm:col-span-2`).
pub fn form_grid(cells: Vec<(AnyElement, bool)>) -> Div {
    let mut grid = div().w_full().flex().flex_col().gap_token(Space::L);
    let mut pending: Option<AnyElement> = None;
    for (cell, full) in cells {
        if full {
            if let Some(left) = pending.take() {
                grid = grid.child(form_row(left, None));
            }
            grid = grid.child(div().w_full().min_w(px(0.0)).child(cell));
        } else if let Some(left) = pending.take() {
            grid = grid.child(form_row(left, Some(cell)));
        } else {
            pending = Some(cell);
        }
    }
    if let Some(left) = pending.take() {
        grid = grid.child(form_row(left, None));
    }
    grid
}

fn form_row(left: AnyElement, right: Option<AnyElement>) -> Div {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap_token(Space::L)
        .child(div().flex_1().min_w(px(0.0)).child(left))
        .child(div().flex_1().min_w(px(0.0)).children(right))
}

/// `SearchField` (`search-field.css`): grupo `h-9 rounded-field bg-field text-sm` con hover
/// `bg-field-hover` y foco `ring-2 ring-focus`, lupa `size-4 ms-3` en `--field-placeholder`, el
/// `Input` (`ps-2 pe-2 py-2`, lo pone quien llama) y el botón de borrar (`me-2 size-5`), que con el
/// campo vacío sigue ocupando su sitio pero no se ve (`[data-empty] … opacity-0`).
pub fn hero_search_field(input_el: AnyElement, clear_btn: Option<AnyElement>, focused: bool, p: Palette) -> Div {
    let hover_bg = p.field_hover;
    let mut group = div()
        .w_full()
        .min_w(px(0.0))
        .h(px(FIELD_HEIGHT))
        .rounded(px(FIELD_RADIUS))
        .bg(p.field_bg)
        .text_sm()
        .text_color(p.fg)
        .flex()
        .items_center()
        .overflow_hidden()
        .child(div().ml(px(12.0)).flex_shrink_0().child(icon(IconName::Magnifier, 16.0, p.field_placeholder)))
        .child(div().flex_1().min_w(px(0.0)).h_full().flex().items_center().child(input_el))
        .child(
            div()
                .mr(px(8.0))
                .w(px(20.0))
                .h(px(20.0))
                .flex_shrink_0()
                .children(clear_btn),
        );
    group = if focused { group.shadow(p.field_focus_ring()) } else { group.hover(move |s| s.bg(hover_bg)) };
    group
}

/// `SearchField.ClearButton`: un `CloseButton` de `size-5` con el icono a `size-3`.
pub fn search_clear_button(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    let hover_bg = p.default_hover;
    div()
        .id(id)
        .size_full()
        .rounded_token(Radius::Control)
        .bg(p.surface_tertiary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(IconName::Xmark, 12.0, p.muted))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .ripple(ripple_color(p), Radius::Control.ripple())
}

/// `ListBox.Item` con el estado `data-focused` (la fila elegida con las flechas del teclado).
pub fn hero_list_item_sel(id: impl Into<ElementId>, label: impl Into<SharedString>, description: Option<SharedString>, selected: bool, p: Palette) -> Stateful<Div> {
    let hover_bg = p.surface_tertiary;
    let mut text = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).truncate().child(label.into()));
    if let Some(d) = description {
        text = text.child(div().text_xs().text_color(p.muted).truncate().child(d));
    }
    div()
        .id(id)
        .w_full()
        .min_h(px(36.0))
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(16.0))
        .cursor_pointer()
        .when(selected, |d| d.bg(hover_bg))
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(text)
        .ripple(ripple_color(p), 16.0)
}

/* ── Calendar (`calendar.css`) con la semana de React Aria en `es-VE` ─────────── */

/// Un día de la rejilla de `Calendar`; `outside` marca los días de los meses vecinos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarDay {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub outside: bool,
}

impl CalendarDay {
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Cabeceras `weekday: 'narrow'` de `es` desde el domingo (`calendar__header-cell`).
pub const CALENDAR_WEEKDAYS_ES: [&str; 7] = ["D", "L", "M", "X", "J", "V", "S"];

/// Días visibles del mes como los pinta React Aria con `locale="es-VE"`: la semana empieza en
/// domingo (Venezuela no está entre las regiones de `weekStartData` que empiezan en lunes) y las
/// semanas se completan con los días de los meses vecinos (4 a 6 filas según el mes).
pub fn calendar_month_days(year: i32, month: u32) -> Vec<CalendarDay> {
    let lead = ((weekday_monday_zero(year, month, 1) + 1) % 7) as u32;
    let dim = days_in_month(year, month);
    let total = (lead + dim).div_ceil(7) * 7;
    let (py, pm) = step_month(year, month, -1);
    let (ny, nm) = step_month(year, month, 1);
    let prev_dim = days_in_month(py, pm);
    let mut out = Vec::with_capacity(total as usize);
    for i in 0..lead {
        out.push(CalendarDay { year: py, month: pm, day: prev_dim - lead + 1 + i, outside: true });
    }
    for d in 1..=dim {
        out.push(CalendarDay { year, month, day: d, outside: false });
    }
    let mut next = 1;
    while out.len() < total as usize {
        out.push(CalendarDay { year: ny, month: nm, day: next, outside: true });
        next += 1;
    }
    out
}

/// `Calendar.Heading` en `es-VE` (`month: 'long', year: 'numeric'`): «diciembre de 2026».
pub fn calendar_heading_es(year: i32, month: u32) -> String {
    format!("{} de {}", month_name_es(month).to_lowercase(), year)
}

/// `Calendar.NavButton` (`calendar__nav-button`): `size-6 rounded-2xl text-accent-soft-foreground`,
/// hover `bg-default`, icono `size-4`.
pub fn hero_calendar_nav(id: impl Into<ElementId>, previous: bool, p: Palette) -> Stateful<Div> {
    let hover_bg = p.surface_tertiary;
    div()
        .id(id)
        .size(px(24.0))
        .rounded(px(16.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(
            if previous { IconName::ChevronLeft } else { IconName::ChevronRight },
            16.0,
            p.accent_soft_fg,
        ))
        .ripple(ripple_color(p), 16.0)
}

/// `Calendar.Cell` (`calendar__cell`): celda cuadrada de la columna (36 px en `w-63`),
/// `rounded-3xl text-sm font-medium`; hoy `bg-accent-soft text-accent-soft-foreground`,
/// elegido `bg-accent text-accent-foreground`, hover `bg-default`, fuera del mes `text-muted opacity-50`.
pub fn hero_calendar_cell(id: impl Into<ElementId>, d: CalendarDay, selected: bool, today: bool, p: Palette) -> Stateful<Div> {
    let mut cell = div()
        .id(id)
        .size(px(36.0))
        .rounded(px(24.0))
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(d.day.to_string());
    let hover_default = p.surface_tertiary;
    if d.outside {
        cell = cell.text_color(p.muted).opacity(0.5);
        cell = if selected { cell.bg(p.surface_tertiary) } else { cell.hover(move |s| s.bg(hover_default)) };
        return cell;
    }
    cell = cell.cursor_pointer().ripple(if selected { ripple_on(p.accent_fg) } else { ripple_color(p) }, f32::MAX);
    if selected {
        cell.bg(p.accent).text_color(p.accent_fg)
    } else if today {
        let soft_hover = p.accent_soft_hover;
        cell.bg(p.accent_soft).text_color(p.accent_soft_fg).hover(move |s| s.bg(soft_hover))
    } else {
        cell.text_color(p.fg).hover(move |s| s.bg(hover_default))
    }
}

/// `Calendar` completo (`calendar.css`): `w-63`, cabecera `px-0.5 pb-4` con el título
/// `text-sm font-medium` a la izquierda y las flechas a la derecha, cabeceras de día
/// `pb-2 text-xs font-medium text-muted` y la rejilla de 7 columnas (`mt-1` en la primera fila).
pub fn hero_calendar(year: i32, month: u32, prev: AnyElement, next: AnyElement, cells: Vec<AnyElement>, p: Palette) -> Div {
    let mut rows = div().mt(px(4.0)).flex().flex_col();
    let mut iter = cells.into_iter();
    loop {
        let week: Vec<AnyElement> = iter.by_ref().take(7).collect();
        if week.is_empty() {
            break;
        }
        rows = rows.child(div().flex().children(week));
    }
    div()
        .w(px(252.0))
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(2.0))
                .pb(px(16.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(calendar_heading_es(year, month)),
                )
                .child(prev)
                .child(next),
        )
        .child(div().flex().children(CALENDAR_WEEKDAYS_ES.iter().map(|wd| {
            div()
                .w(px(36.0))
                .pb(px(8.0))
                .flex()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .child(*wd)
        })))
        .child(rows)
}

/* ── CurrencyPicker (`currency.jsx` + `toggle-button(-group).css`) ──────────── */

/// Monedas de `negocio-core.js` (`CURRENCY_CODES`), en su orden.
pub const CURRENCY_CODES: [&str; 4] = ["USD", "EUR", "USDT", "VES"];

/// `CurrencyCoin` (`currency.jsx:COIN`): el color va con la moneda; `size-5 text-[10px]` en `sm`.
pub fn currency_coin(code: &str, size_px: f32) -> Div {
    let (glyph, bg, fg): (&str, u32, u32) = match code {
        "USD" => ("$", 0x15803d, 0xffffff),
        "EUR" => ("\u{20ac}", 0x2563eb, 0xffffff),
        "USDT" => ("\u{20ae}", 0x14b8a6, 0x042f2e),
        "VES" => ("Bs", 0xf5b301, 0x2b1d00),
        _ => ("?", 0xe8e8ea, 0x0b0b0c),
    };
    let font = if size_px <= 16.0 { 8.0 } else if size_px <= 20.0 { 10.0 } else if size_px <= 24.0 { 11.0 } else { 14.0 };
    div()
        .flex_none()
        .size(px(size_px))
        .rounded_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font))
        .line_height(px(font))
        .font_weight(FontWeight::BOLD)
        .shadow(vec![
            BoxShadow { color: hsla(0.0, 0.0, 0.0, 0.18), offset: point(px(0.0), px(-1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: true },
            BoxShadow { color: hsla(0.0, 0.0, 0.0, 0.04), offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: false },
        ])
        .child(glyph)
}

/// Un `ToggleButton` dentro de `ToggleButtonGroup` adosado (`toggle-button.css` md): `h-9 px-4 gap-2
/// text-sm font-medium`, fondo `--default` (hover `--default-hover`), elegido `--accent-soft`
/// (hover `--accent-soft-hover`) con `--accent-soft-foreground`; esquinas `rounded-s/e-3xl` solo en
/// los extremos y el separador `w-px h-1/2 bg-current/15` delante de cada botón salvo el primero.
pub fn hero_toggle_segment(id: impl Into<ElementId>, index: usize, count: usize, selected: bool, p: Palette) -> Stateful<Div> {
    let (bg, hover_bg, fg) = if selected {
        (p.accent_soft, p.accent_soft_hover, p.accent_soft_fg)
    } else {
        (p.surface_tertiary, p.default_hover, p.fg)
    };
    let mut seg = div()
        .id(id)
        .relative()
        .h(px(36.0))
        .px(px(16.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .bg(bg)
        .text_color(fg)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg));
    if index == 0 {
        seg = seg.rounded_tl(px(24.0)).rounded_bl(px(24.0));
    }
    if index + 1 == count {
        seg = seg.rounded_tr(px(24.0)).rounded_br(px(24.0));
    }
    if index > 0 {
        seg = seg.child(
            div()
                .absolute()
                .left(px(-1.0))
                .top(gpui::relative(0.25))
                .w(px(1.0))
                .h(gpui::relative(0.5))
                .rounded(px(2.0))
                .bg(fg.opacity(0.15)),
        );
    }
    seg.ripple(ripple_color(p), if index == 0 || index + 1 == count { 18.0 } else { 0.0 })
}

/// Contenido de un botón de `CurrencyPicker` (`showName={false}`): moneda `sm` + código
/// `font-semibold tabular-nums`.
pub fn currency_segment_content(code: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(currency_coin(code, 20.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(code.to_string()))
}

/* ── Áreas de texto redimensionables (arrastre + expandir/contraer) ────── */

/// Registro de altos personalizados (px) de cajas de texto multilínea.
#[derive(Debug, Default, Clone)]
pub struct AreaSizeRegistry {
    heights: Rc<RefCell<HashMap<u64, f32>>>,
    drag: Rc<RefCell<Option<(u64, f32, f32)>>>,
}

impl AreaSizeRegistry {
    pub const MIN_H: f32 = 72.0;
    pub const MAX_H: f32 = 560.0;
    pub const EXPANDED_H: f32 = 280.0;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn height_of(&self, key: u64) -> Option<f32> {
        self.heights.borrow().get(&key).copied()
    }

    pub fn set_height(&self, key: u64, h: f32) {
        self.heights.borrow_mut().insert(key, h.clamp(Self::MIN_H, Self::MAX_H));
    }

    pub fn toggle_expand(&self, key: u64) {
        let mut map = self.heights.borrow_mut();
        match map.get(&key).copied() {
            Some(h) if h >= Self::EXPANDED_H - 12.0 => {
                map.remove(&key);
            }
            _ => {
                map.insert(key, Self::EXPANDED_H);
            }
        }
    }

    pub fn is_expanded(&self, key: u64) -> bool {
        self.heights.borrow().get(&key).is_some_and(|&h| h >= Self::EXPANDED_H - 12.0)
    }
}

struct AreaResizeGrip {
    id: ElementId,
    key: u64,
    base_h: f32,
    reg: AreaSizeRegistry,
    color: gpui::Hsla,
}

impl Element for AreaResizeGrip {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = px(44.0).into();
        style.size.height = px(14.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut (),
        window: &mut Window,
        _cx: &mut App,
    ) -> Hitbox {
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        _cx: &mut App,
    ) {
        window.set_cursor_style(CursorStyle::ResizeUpDown, hitbox);
        // Dos líneas horizontales sutiles centradas + manija derecha para indicar arrastre vertical.
        let cx_mid = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
        let cy_mid = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
        let active = self.reg.drag.borrow().is_some_and(|(k, _, _)| k == self.key);
        let col = if active || hitbox.is_hovered(window) {
            self.color.opacity(0.9)
        } else {
            self.color.opacity(0.4)
        };
        for dy in [-2.0_f32, 2.0_f32] {
            let b = Bounds::new(point(px(cx_mid - 14.0), px(cy_mid + dy)), size(px(28.0), px(2.0)));
            window.paint_quad(fill(b, col).corner_radii(px(2.0)));
        }

        let (hb, key, base_h, reg) = (hitbox.clone(), self.key, self.base_h, self.reg.clone());
        let reg_down = reg.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left && hb.is_hovered(window) {
                if ev.click_count >= 2 {
                    reg_down.heights.borrow_mut().remove(&key);
                } else {
                    let cur = reg_down.height_of(key).unwrap_or(base_h);
                    *reg_down.drag.borrow_mut() = Some((key, f32::from(ev.position.y), cur));
                }
                window.refresh();
                cx.stop_propagation();
            }
        });
        let reg_move = reg.clone();
        window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, _cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            if let Some((dk, start_y, start_h)) = *reg_move.drag.borrow()
                && dk == key
            {
                let dy = f32::from(ev.position.y) - start_y;
                reg_move.set_height(key, start_h + dy);
                window.refresh();
            }
        });
        window.on_mouse_event(move |_ev: &MouseUpEvent, phase, window, _cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let mut d = reg.drag.borrow_mut();
            if d.is_some_and(|(dk, _, _)| dk == key) {
                *d = None;
                window.refresh();
            }
        });
    }
}

/// Marco de `TextArea` redimensionable con borde HeroUI, barra inferior sutil de arrastre vertical
/// (doble clic vuelve al tamaño natural) y botón compacto `Expandir` / `Contraer`.
pub fn resizable_field_frame(
    key: u64,
    control: AnyElement,
    focused: bool,
    reg: &AreaSizeRegistry,
    p: Palette,
) -> Div {
    let expanded = reg.is_expanded(key);
    let reg_btn = reg.clone();
    let hover_bg = p.surface_tertiary.opacity(0.75);
    let toggle = div()
        .id(ElementId::Name(format!("ta-exp-{key}").into()))
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap(px(3.0))
        .text_size(px(10.5))
        .text_color(p.muted)
        .child(icon(if expanded { IconName::ChevronUp } else { IconName::ChevronDown }, 10.0, p.muted))
        .child(if expanded { "Contraer" } else { "Expandir" })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_ev, window, cx| {
            reg_btn.toggle_expand(key);
            window.refresh();
            cx.stop_propagation();
        });
    let grip = AreaResizeGrip {
        id: ElementId::Name(format!("ta-grip-{key}").into()),
        key,
        base_h: 112.0,
        reg: reg.clone(),
        color: p.muted,
    };
    let footer = div()
        .w_full()
        .h(px(20.0))
        .px(px(6.0))
        .border_t_1()
        .border_color(p.border.opacity(0.45))
        .flex()
        .items_center()
        .justify_between()
        .child(div().w(px(58.0)))
        .child(grip)
        .child(toggle);
    let mut frame = div()
        .w_full()
        .min_w(px(0.0))
        .min_h(px(72.0))
        .rounded(px(FIELD_RADIUS))
        .bg(p.field_bg)
        .text_sm()
        .text_color(p.fg)
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(div().w_full().min_w(px(0.0)).flex_1().child(control))
        .child(footer);
    if focused {
        frame = frame.shadow(p.field_focus_ring());
    } else {
        let fh = p.field_hover;
        frame = frame.hover(move |s| s.bg(fh));
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_format_matches_react_aria_es_segments() {
        assert_eq!(format_date_es("2026-12-06").as_deref(), Some("6/12/2026"));
        assert_eq!(format_date_es("2026-01-31T10:00").as_deref(), Some("31/1/2026"));
        assert_eq!(format_date_es("2026-13-01"), None);
        assert_eq!(format_date_es(""), None);
    }

    #[test]
    fn calendar_weeks_start_on_sunday_like_react_aria_es_ve() {
        // 1 de diciembre de 2026 es martes: domingo 29 y lunes 30 de noviembre abren la rejilla.
        let dec = calendar_month_days(2026, 12);
        assert_eq!(dec.len(), 35);
        assert_eq!(dec[0], CalendarDay { year: 2026, month: 11, day: 29, outside: true });
        assert_eq!(dec[2], CalendarDay { year: 2026, month: 12, day: 1, outside: false });
        assert_eq!(dec[34], CalendarDay { year: 2027, month: 1, day: 2, outside: true });
        // Febrero de 2026 empieza en domingo y cabe justo en 4 semanas.
        let feb = calendar_month_days(2026, 2);
        assert_eq!(feb.len(), 28);
        assert!(feb.iter().all(|d| !d.outside));
        assert_eq!(calendar_heading_es(2026, 12), "diciembre de 2026");
        assert_eq!(dec[2].iso(), "2026-12-01");
    }
}
