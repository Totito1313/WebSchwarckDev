//! Selectores avanzados y capas modales HeroUI v3 (Fase P3):
//! - Aritmética del calendario gregoriano (sin dependencias extra) que usan `Calendar`/`DatePicker`
//!   de `fields.rs`.
//! - `Drawer`: panel lateral derecho deslizante a altura completa (`animate_drawer_enter`, `220 ms`).
//! - `AlertDialog`: diálogo de confirmación destructiva con icono rojo suave, mensaje y botones `Cancelar` / `Eliminar`.

use crate::feedback::{Pressable, ScrollAxis, keep_in_window, ripple_color, scroll_shadow};
use crate::icons::{IconName, icon};
use crate::motion::{animate_drawer_enter, animate_modal_enter, animate_popover_enter};
use crate::overlays::separator_h;
use crate::tokens::{ControlSize, Palette, Radius, Space, Tone, UiTokenExt};
use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, Bounds, Deferred, Div, ElementId, FontWeight,
    InteractiveElement, MouseButton, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, anchored, deferred, div, point, px, size,
};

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

/* ── Drawer lateral derecho HeroUI v3 (`Drawer.Content placement="right"`) ─ */

/// `Drawer.Dialog placement="right"` (`drawer.css`): `bg-overlay shadow-overlay p-6` sin borde, cabecera
/// `text-base font-medium`, `CloseTrigger` en `top-4 end-4`, cuerpo `mt-2` con `-mx-[3px] p-[3px]` y
/// pie `mt-5 gap-2` a la derecha, sin separadores.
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
        .relative()
        .w(px(470.0))
        .h_full()
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p_token(Space::Xl)
        .flex()
        .flex_col()
        .child(
            div()
                .pr(Space::Xxl.px())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(eyebrow.into()))
                .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(heading.into())),
        )
        .child(
            scroll_shadow("ss", div()
                .id(ElementId::Name(format!("drawer-scroll-body-{seq}").into()))
                .flex_1()
                .min_h(px(0.0))
                .mt(px(8.0))
                .mx(px(-3.0))
                .p(px(3.0))
                .overflow_y_scroll()
                .child(body), ScrollAxis::Vertical, p.overlay),
        );

    if let Some(ft) = footer {
        panel = panel.child(div().mt(px(20.0)).flex().flex_wrap().items_center().justify_end().gap(px(8.0)).child(ft));
    }
    panel = panel.child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_btn));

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
    trigger.ripple(ripple_color(p), f32::MAX)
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
    let hover_bg = p.surface_tertiary;
    div()
        .id(id)
        .relative()
        .w_full()
        .min_h(ControlSize::Md.height_px())
        .pl(px(28.0))
        .pr(px(10.0))
        .py(px(6.0))
        .rounded_token(Radius::Card)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap_token(Space::M)
        .child(
            div()
                .absolute()
                .left(px(8.0))
                .top_0()
                .bottom_0()
                .w(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .children(checked.then(|| icon(IconName::Check, 12.0, p.muted))),
        )
        .child(div().flex_1().min_w(px(0.0)).text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.into()))
        .children(trailing.map(|t| div().flex_none().text_xs().text_color(p.muted).child(t)))
        .ripple(ripple_color(p), 16.0)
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
                .truncate()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(title.into()),
        );
    if let Some(sub) = subtitle {
        mid = mid.child(div().text_xs().text_color(p.muted).child(sub));
    }

    // `list-box-item`: `min-h-9 rounded-2xl px-2 py-1.5 gap-3`, fondo `default` al pasar por encima.
    div()
        .id(id)
        .w_full()
        .min_h(ControlSize::Md.height_px())
        .px_token(Space::S)
        .py(px(6.0))
        .rounded_token(Radius::Card)
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .gap_token(Space::M)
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
        .children(trailing.map(|t| div().flex_none().text_xs().text_color(p.muted).child(t)))
        .ripple(ripple_color(p), 16.0)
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
    let panel = div()
        .w(px(width_px))
        .rounded(px(22.0))
        .bg(p.overlay)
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
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.muted)
                        .child(heading.into()),
                )
                .child(div().flex().items_center().gap(px(4.0)).children(header_actions)),
        )
        .child(separator_h(p))
        .child(
            scroll_shadow("ss", div()
                .id(ElementId::Name(format!("cbx-scroll-{seq}").into()))
                .max_h(px(240.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(items), ScrollAxis::Vertical, p.overlay),
        );

    deferred(keep_in_window(animate_popover_enter(
        ElementId::Name(format!("cbx-pop-{seq}").into()),
        panel,
    )))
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
    deferred(keep_in_window(animate_popover_enter(
        ElementId::Name(format!("ctx-menu-{seq}").into()),
        context_menu_panel(seq, heading, items, width_px, p),
    )))
    .with_priority(22)
}

/// Igual que [`context_menu_popover`], pero con el `shouldFlip` de React Aria: si por debajo no cabe
/// en la ventana, el menú se abre hacia arriba. Se coloca donde hoy va la esquina superior derecha del
/// menú (`placement="bottom end"`); `flip_span` es cuánto hay que subir desde ese punto para que el
/// borde inferior del menú quede encima del disparador (alto del disparador más los dos huecos).
pub fn context_menu_popover_flip(
    seq: u64,
    heading: Option<SharedString>,
    items: Vec<AnyElement>,
    width_px: f32,
    flip_span: f32,
    p: Palette,
) -> Deferred {
    let target = Bounds::new(point(px(0.0), px(-flip_span)), size(px(0.0), px(flip_span)));
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .anchor(Anchor::TopRight)
            .attach(target, Anchor::BottomRight)
            .child(animate_popover_enter(
                ElementId::Name(format!("ctx-menu-{seq}").into()),
                context_menu_panel(seq, heading, items, width_px, p),
            )),
    )
    .with_priority(22)
}

/// Panel del menú contextual (`dropdown.css` + `menu.css`): `rounded-[22px] bg-overlay p-1.5`,
/// sin borde, con la sombra de superposición y la lista desplazable si pasa de 300 px.
fn context_menu_panel(
    seq: u64,
    heading: Option<SharedString>,
    items: Vec<AnyElement>,
    width_px: f32,
    p: Palette,
) -> Div {
    let mut panel = div()
        .w(px(width_px))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(6.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(2.0));

    if let Some(h) = heading {
        // `Dropdown.Section` con su `Header` (`header.css`), sin separador debajo.
        panel = panel.child(div().px(px(8.0)).pt(px(6.0)).pb(px(4.0)).text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(h));
    }
    panel.child(
        scroll_shadow("ss", div()
            .id(ElementId::Name(format!("ctx-scroll-{seq}").into()))
            .max_h(px(300.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(items), ScrollAxis::Vertical, p.overlay),
    )
}

/* ── AlertDialog destructivo HeroUI v3 ───────────────────────────────────── */

/// `ConfirmButton`/`ConfirmDialog` de `fields.jsx`: `AlertDialog.Dialog sm:max-w-[420px]` (`alert-dialog.css`):
/// radio 24, `p-6`, sin borde; cabecera `flex-col gap-3` con `AlertDialog.Icon status="danger"`
/// (`size-10 rounded-3xl bg-danger-soft`, icono `size-5`) y título `text-base font-medium`; cuerpo `mt-2`
/// `text-sm leading-[1.43] text-muted`; pie `mt-5 gap-2`. Sin botón de cerrar: se decide con los botones.
pub fn alert_dialog_shell(
    seq: u64,
    heading: impl Into<SharedString>,
    body: impl Into<SharedString>,
    cancel_btn: AnyElement,
    confirm_btn: AnyElement,
    p: Palette,
) -> Div {
    alert_dialog_status(seq, Tone::Danger, heading, body, cancel_btn, confirm_btn, p)
}

/// El mismo `AlertDialog` con su `AlertDialog.Icon status` (`alert-dialog.js:280`): `accent` y
/// `default` llevan `InfoIcon` (aquí `CircleInfo`) sobre `bg-accent-soft` / `bg-default`; `success`,
/// `warning` y `danger`, su icono sobre el fondo suave del tono. Es el `ConfirmDialog status` de `fields.jsx`.
pub fn alert_dialog_status(
    seq: u64,
    status: Tone,
    heading: impl Into<SharedString>,
    body: impl Into<SharedString>,
    cancel_btn: AnyElement,
    confirm_btn: AnyElement,
    p: Palette,
) -> Div {
    let (ico, ico_bg, ico_fg) = match status {
        Tone::Danger => (IconName::CircleExclamation, p.tone_soft_bg(Tone::Danger), p.danger_soft_fg),
        Tone::Warning => (IconName::TriangleExclamation, p.tone_soft_bg(Tone::Warning), p.warning_soft_fg),
        Tone::Success => (IconName::CircleCheck, p.tone_soft_bg(Tone::Success), p.success_soft_fg),
        Tone::Default => (IconName::CircleInfo, p.default_soft, p.fg),
        _ => (IconName::CircleInfo, p.accent_soft, p.accent_soft_fg),
    };
    let body: SharedString = body.into();
    let card = div()
        .w(px(420.0))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(24.0))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .size(px(40.0))
                        .flex_none()
                        .rounded_full()
                        .bg(ico_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 20.0, ico_fg)),
                )
                .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(heading.into())),
        )
        .children((!body.is_empty()).then(|| div().mt(px(8.0)).text_sm().line_height(px(20.0)).text_color(p.muted).child(body)))
        .child(div().mt(px(20.0)).flex().flex_wrap().items_center().justify_end().gap(px(8.0)).child(cancel_btn).child(confirm_btn));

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
