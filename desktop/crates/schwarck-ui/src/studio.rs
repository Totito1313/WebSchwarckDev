//! Piezas HeroUI v3 compuestas del estudio:
//! - Pop-up del temporizador de la barra superior (`timer_*`).
//! - Modal en dos columnas «Nuevo cliente» (`customer_split_*`, `circular_upload_tile`, `contact_card_shell`).
//! - Tarjetas visuales de paneles laterales del editor: «Bloques» (`block_preview_card`),
//!   «Plantillas» (`template_preview_card`), «Orden de secciones» (`section_order_item`),
//!   barra flotante de inserción rápida (`floating_insert_dock`) e insignias de método de cobro (`payment_method_badge`).

use crate::{
    BtnVariant, ChipSize, ChipVariant, IconName, Palette, Pressable, Radius, ScrollArea, Space, TextStyle, Tone,
    UiTokenExt, color_from_hex, hero_chip_sized, icon, separator_h,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Bounds, BoxShadow, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled, canvas, div, point, px, relative,
};
use std::cell::Cell;
use std::rc::Rc;

/* ── Pop-up del temporizador (barra superior) ──────────────────────────── */

/// Botón circular central Play / Detener del pop-up del temporizador (56×56 px).
pub fn timer_play_circle(id: impl Into<ElementId>, running: bool, paused: bool, p: Palette) -> Stateful<Div> {
    let (bg, hover_bg, fg, ico) = if running {
        (p.danger, p.danger.opacity(0.88), gpui::white(), IconName::Square)
    } else if paused {
        (p.accent, p.accent_hover, p.accent_fg, IconName::Play)
    } else {
        (p.fg, p.fg.opacity(0.88), p.bg, IconName::Play)
    };
    div()
        .id(id)
        .size(px(56.0))
        .rounded_full()
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .shadow(p.surface_shadow())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(ico, 22.0, fg))
        .pressable(None, 999.0, p)
}

/// Caja de métrica compacta del temporizador (`Hoy` / `Esta semana` / `Este mes`).
pub fn timer_stat_tile(label: impl Into<SharedString>, value: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .px_token(Space::S)
        .py_token(Space::M)
        .flex()
        .flex_col()
        .items_center()
        .gap_token(Space::Xs)
        .child(div().text_xs().text_color(p.muted).child(label.into()))
        .child(div().text_base().font_weight(FontWeight::BOLD).text_color(p.fg).child(value.into()))
}

/// Caja compuesta con dos filas separadas por un divisor (nombre de tarea + selector de proyecto).
pub fn timer_compound_box(top: AnyElement, bottom: AnyElement, p: Palette) -> Div {
    div()
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .child(div().px_token(Space::M).py(px(6.0)).child(top))
        .child(separator_h(p))
        .child(bottom)
}

/// Botón de cabecera `+ Crear nueva tarea` / seleccionar tarea dentro del pop-up del temporizador.
pub fn timer_action_trigger(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    open: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(if open { p.accent } else { p.border })
        .hover(move |s| s.bg(hover))
        .px_token(Space::M)
        .py(px(10.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .min_w_0()
                .child(
                    div()
                        .size(px(24.0))
                        .rounded_full()
                        .bg(p.surface_tertiary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 13.0, p.fg)),
                )
                .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.into())),
        )
        .child(icon(if open { IconName::ChevronUp } else { IconName::ChevronDown }, 14.0, p.muted))
        .pressable(None, 16.0, p)
}

/// Fila de tarea interactiva dentro de la lista del pop-up del temporizador.
pub fn timer_task_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    project: Option<SharedString>,
    logged: impl Into<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    div()
        .id(id)
        .w_full()
        .flex_none()
        .rounded_token(Radius::Control)
        .bg(if active { p.accent_soft } else { p.surface_secondary.opacity(0.65) })
        .border_1()
        .border_color(if active { p.accent.opacity(0.45) } else { p.border.opacity(0.6) })
        .hover(move |s| s.bg(hover))
        .px_token(Space::M)
        .py_token(Space::S)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .size(px(24.0))
                        .flex_none()
                        .rounded_full()
                        .bg(if active { p.accent } else { p.surface_tertiary })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(if active { IconName::Pause } else { IconName::Play }, 11.0, if active { p.accent_fg } else { p.fg })),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title.into()))
                        .children(project.map(|pr| div().truncate().text_token(TextStyle::Micro).text_color(p.muted).child(pr))),
                ),
        )
        .child(div().flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(if active { p.accent } else { p.muted }).child(logged.into()))
        .pressable(None, 12.0, p)
}

/* ── Modal en 2 columnas «Nuevo cliente» ───────────────────────────────── */

/// Encabezado de columna del modal en dos columnas (icono redondo + título + subtítulo + extra opcional).
pub fn modal_section_header(
    ico: IconName,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    p: Palette,
) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::M)
                .child(
                    div()
                        .size(px(34.0))
                        .flex_none()
                        .rounded_full()
                        .bg(p.surface_secondary)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 16.0, p.fg)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
                        .child(div().text_xs().text_color(p.muted).child(subtitle.into())),
                ),
        )
        .children(trailing)
}

/// Zona circular punteada para subir logotipo de empresa o avatar de contacto (`76×76 px`).
pub fn circular_upload_tile(
    id: impl Into<ElementId>,
    preview: Option<AnyElement>,
    fallback_initials: Option<SharedString>,
    caption: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    let hover_bg = p.surface_secondary;
    let circle_content: AnyElement = if let Some(el) = preview {
        div().size_full().rounded_full().overflow_hidden().child(el).into_any_element()
    } else if let Some(init) = fallback_initials {
        div()
            .text_lg()
            .font_weight(FontWeight::BOLD)
            .text_color(p.fg)
            .child(init)
            .into_any_element()
    } else {
        icon(IconName::ArrowUpFromLine, 20.0, p.muted).into_any_element()
    };
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .size(px(76.0))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(p.muted.opacity(0.32))
                .bg(p.surface_secondary.opacity(0.45))
                .hover(move |s| s.bg(hover_bg).border_color(p.accent))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(circle_content),
        )
        .child(div().text_token(TextStyle::Micro).text_color(p.muted).child(caption.into()))
        .pressable(None, 16.0, p)
}

/// Tarjeta plegable de un contacto dentro de la columna derecha de «Nuevo cliente».
pub fn contact_card_shell(
    header_id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    is_primary: bool,
    expanded: bool,
    header_actions: Option<AnyElement>,
    body: Option<AnyElement>,
    p: Palette,
) -> (Stateful<Div>, Div) {
    let header_hover = p.surface_tertiary.opacity(0.6);
    let header = div()
        .id(header_id)
        .w_full()
        .px_token(Space::M)
        .py(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(header_hover))
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .min_w_0()
                .child(
                    div()
                        .size(px(26.0))
                        .flex_none()
                        .rounded_full()
                        .bg(if is_primary { p.accent_soft } else { p.surface_tertiary })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(if is_primary { IconName::StarFill } else { IconName::Person }, 13.0, if is_primary { p.accent } else { p.muted })),
                )
                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
                .when(is_primary, |d| {
                    d.child(hero_chip_sized("Principal", Tone::Default, ChipVariant::Soft, ChipSize::Sm, None, false, p))
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::Xs)
                .children(header_actions)
                .child(icon(if expanded { IconName::ChevronUp } else { IconName::ChevronDown }, 14.0, p.muted)),
        );
    let frame = div()
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary.opacity(0.55))
        .border_1()
        .border_color(if is_primary { p.muted.opacity(0.32) } else { p.border })
        .overflow_hidden()
        .flex()
        .flex_col();
    let _ = body;
    (header, frame)
}

/// Contenedor del modal en dos columnas (encabezado + divisor vertical + pie fijo).
pub fn customer_split_shell(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    close_btn: AnyElement,
    left_col: AnyElement,
    right_col: AnyElement,
    footer: AnyElement,
    max_h: f32,
    p: Palette,
) -> Div {
    let body_max_h = (max_h - 148.0).clamp(280.0, 660.0);
    div()
        .w(px(900.0))
        .max_w(px(960.0))
        .rounded_token(Radius::Panel)
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .px_token(Space::Xl)
                .pt_token(Space::L)
                .pb_token(Space::M)
                .flex()
                .items_start()
                .justify_between()
                .gap_token(Space::M)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(title.into()))
                        .child(div().text_xs().text_color(p.muted).child(subtitle.into())),
                )
                .child(close_btn),
        )
        .child(separator_h(p))
        .child(
            div()
                .id("cust-modal-scroll")
                .w_full()
                .max_h(px(body_max_h))
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .child(div().flex_1().min_w_0().p_token(Space::Xl).child(left_col))
                        .child(div().w(px(1.0)).bg(p.border).flex_none())
                        .child(div().flex_1().min_w_0().p_token(Space::Xl).child(right_col)),
                ),
        )
        .child(separator_h(p))
        .child(div().px_token(Space::Xl).py_token(Space::M).flex().items_center().justify_end().gap_token(Space::S).child(footer))
}

/* ── Paneles laterales del editor: Bloques, Plantillas y Orden ─────────── */

/// Tarjeta con vista previa esquemática para el panel lateral «Bloques» (inspirado en Section Blocks).
pub fn block_preview_card(id: impl Into<ElementId>, kind: &str, title: impl Into<SharedString>, p: Palette) -> Stateful<Div> {
    let bar = |w: f32, h: f32, alpha: f32| div().w(px(w)).h(px(h)).rounded_full().bg(p.fg.opacity(alpha));
    let chip_box = p.surface_tertiary;
    let preview: AnyElement = match kind {
        "numbers" => div()
            .w_full()
            .py_token(Space::S)
            .flex()
            .items_center()
            .justify_around()
            .children((0..3).map(|_| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .child(div().w(px(30.0)).h(px(10.0)).rounded(px(4.0)).bg(p.fg.opacity(0.18)))
                    .child(bar(44.0, 4.0, 0.10))
            }))
            .into_any_element(),
        "team" => div()
            .w_full()
            .py(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .gap_token(Space::L)
            .children((0..3).map(|_| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .child(div().size(px(28.0)).rounded_full().bg(p.fg.opacity(0.16)))
                    .child(bar(34.0, 4.0, 0.12))
            }))
            .into_any_element(),
        "testimonials" => div()
            .w_full()
            .grid()
            .grid_cols(2)
            .gap_token(Space::S)
            .children((0..2).map(|_| {
                div()
                    .rounded_token(Radius::Control)
                    .bg(chip_box)
                    .p_token(Space::S)
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div().flex().gap(px(3.0)).children((0..3).map(|_| div().size(px(5.0)).rounded_full().bg(p.warning))),
                    )
                    .child(bar(78.0, 4.0, 0.16))
                    .child(bar(56.0, 4.0, 0.10))
            }))
            .into_any_element(),
        "gallery" => div()
            .w_full()
            .grid()
            .grid_cols(3)
            .gap(px(6.0))
            .children((0..3).map(|_| {
                div()
                    .h(px(52.0))
                    .rounded_token(Radius::Control)
                    .bg(chip_box)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(IconName::Picture, 14.0, p.muted.opacity(0.55)))
            }))
            .into_any_element(),
        "goals" | "timeline" => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .children((1..=3).map(|n| {
                div()
                    .flex()
                    .items_center()
                    .gap_token(Space::S)
                    .child(
                        div()
                            .size(px(16.0))
                            .rounded_full()
                            .bg(chip_box)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(9.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.muted)
                            .child(n.to_string()),
                    )
                    .child(bar(if n == 2 { 112.0 } else { 88.0 }, 5.0, 0.14))
            }))
            .into_any_element(),
        "scope" => div()
            .w_full()
            .grid()
            .grid_cols(3)
            .gap(px(6.0))
            .children((0..3).map(|_| {
                div()
                    .rounded(px(8.0))
                    .bg(chip_box)
                    .p(px(7.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(bar(36.0, 5.0, 0.20))
                    .child(bar(48.0, 3.5, 0.10))
            }))
            .into_any_element(),
        "work" | "image" => div()
            .w_full()
            .h(px(52.0))
            .rounded_token(Radius::Control)
            .bg(chip_box)
            .flex()
            .items_center()
            .justify_center()
            .gap_token(Space::S)
            .child(icon(IconName::Picture, 16.0, p.muted.opacity(0.65)))
            .child(bar(64.0, 4.0, 0.14))
            .into_any_element(),
        "pricing" => div()
            .w_full()
            .rounded_token(Radius::Control)
            .bg(chip_box)
            .p_token(Space::S)
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(div().flex().justify_between().child(bar(70.0, 4.0, 0.18)).child(bar(28.0, 4.0, 0.24)))
            .child(div().flex().justify_between().child(bar(92.0, 4.0, 0.12)).child(bar(24.0, 4.0, 0.18)))
            .into_any_element(),
        _ => div()
            .w_full()
            .grid()
            .grid_cols(2)
            .gap_token(Space::M)
            .children((0..2).map(|_| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(bar(50.0, 5.0, 0.20))
                    .child(bar(96.0, 4.0, 0.12))
                    .child(bar(78.0, 4.0, 0.09))
            }))
            .into_any_element(),
    };
    let hover_bg = p.surface_tertiary.opacity(0.55);
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(hover_bg).border_color(p.muted.opacity(0.32)))
        .p_token(Space::M)
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
                .child(icon(IconName::ChevronRight, 13.0, p.muted)),
        )
        .child(preview)
        .pressable(None, 16.0, p)
}

/// Tarjeta con miniatura real de hoja blanca para el panel lateral «Plantillas».
pub fn template_preview_card(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    category: impl Into<SharedString>,
    description: impl Into<SharedString>,
    ico: IconName,
    sheet_heading: impl Into<SharedString>,
    accent_bar: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover_border = p.accent;
    let ink = color_from_hex(0x16181b);
    let soft = color_from_hex(0x9aa1a8);
    let band = color_from_hex(0xe2e6eb);
    let mini_sheet = div()
        .w_full()
        .pt_token(Space::M)
        .px_token(Space::M)
        .bg(p.surface_tertiary.opacity(0.55))
        .child(
            div()
                .w_full()
                .rounded_t(px(12.0))
                .bg(gpui::white())
                .px_token(Space::M)
                .pt_token(Space::M)
                .pb(px(14.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .child(div().size(px(18.0)).rounded(px(5.0)).bg(if accent_bar { p.accent.opacity(0.35) } else { band }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(3.0))
                                .child(div().w(px(36.0)).h(px(3.5)).rounded_full().bg(band))
                                .child(div().w(px(28.0)).h(px(3.5)).rounded_full().bg(band)),
                        ),
                )
                .when(accent_bar, |d| d.child(div().w_full().h(px(1.0)).bg(band)))
                .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(ink).child(sheet_heading.into()))
                .child(
                    div()
                        .flex()
                        .gap(px(24.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(div().text_size(px(7.0)).font_weight(FontWeight::SEMIBOLD).text_color(soft).child("DE"))
                                .child(div().w(px(46.0)).h(px(3.5)).rounded_full().bg(band))
                                .child(div().w(px(34.0)).h(px(3.5)).rounded_full().bg(band)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(div().text_size(px(7.0)).font_weight(FontWeight::SEMIBOLD).text_color(soft).child("PARA"))
                                .child(div().w(px(50.0)).h(px(3.5)).rounded_full().bg(band))
                                .child(div().w(px(38.0)).h(px(3.5)).rounded_full().bg(band)),
                        ),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().w_full().h(px(4.0)).rounded_full().bg(band))
                        .child(div().w(px(170.0)).h(px(4.0)).rounded_full().bg(band)),
                ),
        );

    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.border_color(hover_border))
        .overflow_hidden()
        .cursor_pointer()
        .flex()
        .flex_col()
        .child(mini_sheet)
        .child(
            div()
                .p_token(Space::M)
                .flex()
                .items_start()
                .gap_token(Space::M)
                .child(
                    div()
                        .size(px(34.0))
                        .flex_none()
                        .rounded_full()
                        .bg(p.surface_tertiary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 15.0, p.fg)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_token(Space::S)
                                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
                                .child(div().flex_none().text_xs().text_color(p.muted).child(category.into())),
                        )
                        .child(div().text_xs().text_color(p.muted).child(description.into())),
                ),
        )
        .pressable(None, 16.0, p)
}

/// Fila arrastrable para el panel lateral «Orden de secciones» (`Section Order`).
pub fn section_order_item(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    sub: Option<SharedString>,
    dragging: bool,
    controls: AnyElement,
    p: Palette,
) -> Stateful<Div> {
    let hover_bg = p.surface_tertiary.opacity(0.65);
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Card)
        .bg(if dragging { p.accent_soft } else { p.surface_secondary })
        .border_1()
        .border_color(if dragging { p.accent } else { p.border })
        .hover(move |s| s.bg(hover_bg))
        .px_token(Space::M)
        .py(px(10.0))
        .cursor_grab()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .min_w_0()
                .flex_1()
                .child(icon(IconName::Grip, 14.0, p.muted))
                .child(
                    div()
                        .size(px(28.0))
                        .flex_none()
                        .rounded_full()
                        .bg(p.surface_tertiary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 14.0, p.fg)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(label.into()))
                        .children(sub.map(|s| div().truncate().text_token(TextStyle::Micro).text_color(p.muted).child(s))),
                ),
        )
        .child(controls)
}

/// Insignia circular de color para cada método de cobro en el selector de pago de la hoja.
pub fn payment_method_badge(method_key: &str, color_hex: u32, size_px: f32) -> Div {
    let ico = match method_key {
        "transfer" | "check" => IconName::Receipt,
        "stripe" | "card" => IconName::CreditCard,
        "paypal" | "wise" | "revolut" | "zelle" | "pagomovil" => IconName::Wallet,
        "cash" => IconName::CircleDollar,
        "crypto" | "binance" | "usdt" => IconName::Thunderbolt,
        _ => IconName::Wallet,
    };
    let bg: Hsla = color_from_hex(color_hex);
    let fg = if method_key == "wise" { color_from_hex(0x16181b) } else { gpui::white() };
    div()
        .size(px(size_px))
        .flex_none()
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(icon(ico, (size_px * 0.54).max(11.0), fg))
}

/// Píldora flotante oscura de inserción rápida al pie del editor de documentos.
pub fn floating_insert_dock(id: impl Into<ElementId>, items: Vec<AnyElement>, p: Palette) -> Stateful<Div> {
    let bg = if p.dark { p.overlay } else { color_from_hex(0x16181b) };
    let border = if p.dark { p.muted.opacity(0.32) } else { gpui::white().opacity(0.14) };
    div()
        .id(id)
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .px_token(Space::M)
        .py(px(7.0))
        .shadow(vec![
            BoxShadow { color: gpui::black().opacity(0.40), offset: point(px(0.0), px(12.0)), blur_radius: px(28.0), spread_radius: px(-4.0), inset: false },
            BoxShadow { color: gpui::black().opacity(0.20), offset: point(px(0.0), px(2.0)), blur_radius: px(8.0), spread_radius: px(0.0), inset: false },
        ])
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .items_center()
        .gap_token(Space::Xs)
        .children(items)
}

/// Botón de icono para la píldora flotante de inserción rápida.
pub fn dock_icon_btn(id: impl Into<ElementId>, ico: IconName, p: Palette) -> Stateful<Div> {
    let fg = if p.dark { p.fg } else { gpui::white() };
    let hover_bg = gpui::white().opacity(0.12);
    div()
        .id(id)
        .size(px(32.0))
        .rounded_full()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(ico, 15.0, fg))
        .pressable(None, 999.0, p)
}

/// Contenedor vertical reutilizable de panel lateral (`gap = Space::M`) con etiqueta superior opcional.
pub fn panel_stack(children: Vec<AnyElement>) -> Div {
    div().w_full().flex().flex_col().gap_token(Space::M).children(children)
}

/// Bloque etiquetado en versalitas dentro de un panel lateral (`CUERPO`, `PIE`, etc.).
pub fn panel_group(title: impl Into<SharedString>, children: Vec<AnyElement>, empty_text: Option<&'static str>, p: Palette) -> Div {
    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .child(div().text_token(TextStyle::Micro).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(title.into()));
    if children.is_empty() {
        if let Some(txt) = empty_text {
            col = col.child(div().py_token(Space::M).text_center().text_xs().text_color(p.muted).child(txt));
        }
    } else {
        col = col.children(children);
    }
    col
}

/// Nota centrada sutil al pie de un panel lateral (ej. «Arrastra :: para reordenar»).
pub fn panel_hint_row(ico: Option<IconName>, before: impl Into<SharedString>, after: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .pt_token(Space::S)
        .flex()
        .items_center()
        .justify_center()
        .gap_token(Space::Xs)
        .text_xs()
        .text_color(p.muted)
        .child(before.into())
        .children(ico.map(|i| icon(i, 12.0, p.muted)))
        .child(after.into())
}

/// Cuerpo completo del pop-up del temporizador de la barra superior (paridad visual con la referencia).
#[allow(clippy::too_many_arguments)]
pub fn timer_popover_body(
    clock_text: impl Into<SharedString>,
    active_target: Option<SharedString>,
    play_controls: AnyElement,
    create_trigger: AnyElement,
    compound_box: AnyElement,
    project_dropdown: Option<AnyElement>,
    today_text: impl Into<SharedString>,
    week_text: impl Into<SharedString>,
    month_text: impl Into<SharedString>,
    tabs: AnyElement,
    task_rows: Vec<AnyElement>,
    empty_label: impl Into<SharedString>,
    p: Palette,
) -> Div {
    let list_block: AnyElement = if task_rows.is_empty() {
        div()
            .w_full()
            .py_token(Space::Xl)
            .text_center()
            .text_xs()
            .text_color(p.muted)
            .child(empty_label.into())
            .into_any_element()
    } else {
        div()
            .w_full()
            .child(
                ScrollArea::vertical("tm-pop-list", p.overlay)
                    .max_height(px(210.0))
                    .gap(Space::Xs)
                    .shadow_depth(22.0)
                    .radius(Radius::Control)
                    .children(task_rows),
            )
            .into_any_element()
    };
    div()
        .w(px(336.0))
        .p_token(Space::M)
        .flex()
        .flex_col()
        .items_center()
        .gap_token(Space::M)
        .child(
            div()
                .pt_token(Space::S)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                .child(div().text_size(px(38.0)).line_height(px(42.0)).font_weight(FontWeight::BOLD).text_color(p.fg).child(clock_text.into()))
                .children(active_target.map(|t| div().text_xs().text_color(p.accent).font_weight(FontWeight::MEDIUM).child(t))),
        )
        .child(play_controls)
        .child(create_trigger)
        .child(div().relative().w_full().child(compound_box).children(project_dropdown))
        .child(
            div()
                .w_full()
                .flex()
                .gap_token(Space::S)
                .child(timer_stat_tile("Hoy", today_text, p))
                .child(timer_stat_tile("Esta semana", week_text, p))
                .child(timer_stat_tile("Este mes", month_text, p)),
        )
        .child(div().w_full().child(tabs))
        .child(list_block)
}

/// Fila con dos campos lado a lado dentro del modal de cliente.
pub fn field_pair_row(left: AnyElement, right: AnyElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap_token(Space::M)
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
}

/// Campo etiquetado con icono sutil a la izquierda del título (estilo del wireframe de Nuevo Cliente).
pub fn labeled_icon_field(
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    required: bool,
    error: Option<SharedString>,
    control: AnyElement,
    p: Palette,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .children(ico.map(|i| icon(i, 12.0, p.muted)))
                .child(label.into())
                .when(required, |d| d.child(div().text_color(p.danger).child("*"))),
        )
        .child(control)
        .children(error.map(|e| div().text_xs().text_color(p.danger).child(e)))
}

/// Fila de cabecera de Negocio dentro del modal: círculo de logo a la izquierda + campo nombre a la derecha.
pub fn business_hero_row(upload: AnyElement, name_field: AnyElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_token(Space::L)
        .child(upload)
        .child(div().flex_1().min_w_0().child(name_field))
}

/// Botón de trazo punteado a ancho completo (`+ Añadir contacto`, `+ Guardar como plantilla`, etc.).
pub fn dashed_full_button(id: impl Into<ElementId>, ico: IconName, label: impl Into<SharedString>, p: Palette) -> Stateful<Div> {
    let hover = p.surface_secondary;
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Card)
        .border_1()
        .border_dashed()
        .border_color(p.muted.opacity(0.35))
        .hover(move |s| s.bg(hover).border_color(p.accent))
        .py(px(10.0))
        .px_token(Space::M)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap_token(Space::S)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .child(icon(ico, 14.0, p.fg))
        .child(label.into())
        .pressable(None, 16.0, p)
}

/// Fila horizontal centrada compacta (`gap = Space::Xs`), útil para acciones en línea.
pub fn inline_row(gap: Space, children: Vec<AnyElement>) -> Div {
    div().flex().items_center().gap_token(gap).children(children)
}

/// Botón circular pequeño de acción secundaria (`26×26 px`, sin bordes).
pub fn compact_icon_btn(
    id: impl Into<ElementId>,
    ico: IconName,
    danger: bool,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if disabled {
        p.muted.opacity(0.35)
    } else if danger {
        p.danger
    } else {
        p.muted
    };
    let hover = if danger { p.danger_soft } else { p.surface_tertiary };
    let d = div()
        .id(id)
        .size(px(26.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(ico, 13.0, fg));
    if disabled {
        d
    } else {
        d.cursor_pointer().hover(move |s| s.bg(hover)).pressable(None, 999.0, p)
    }
}

/// Fila clicable de selector dentro de `timer_compound_box` o un campo desplegable.
pub fn select_trigger_row(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    placeholder: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.6);
    div()
        .id(id)
        .w_full()
        .px_token(Space::M)
        .py(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .min_w_0()
                .child(icon(ico, 14.0, p.muted))
                .child(div().truncate().text_sm().text_color(if placeholder { p.muted } else { p.fg }).child(label.into())),
        )
        .child(icon(IconName::ChevronDown, 14.0, p.muted))
        .pressable(None, 12.0, p)
}

/// Cuerpo acolchado de una tarjeta de contacto dentro del modal de cliente.
pub fn contact_card_body(children: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .w_full()
        .border_t_1()
        .border_color(p.border)
        .p_token(Space::M)
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .children(children)
}

/* ── Piezas de papel de la hoja de documento (`doc_sheet`) ─────────────── */

/// Cabecera limpia por defecto de factura/cotización: título + `# número` a la izquierda,
/// insignia cuadrada redondeada del logo a la derecha.
pub fn paper_clean_header(
    title: impl Into<SharedString>,
    number: impl Into<SharedString>,
    accent_hex: u32,
    logo_el: Option<AnyElement>,
    fallback_initial: impl Into<SharedString>,
    logo_size: f32,
) -> Div {
    let title_el = div()
        .text_color(color_from_hex(accent_hex))
        .text_size(px(26.0))
        .line_height(px(30.0))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(title.into())
        .into_any_element();
    paper_clean_header_with(None, title_el, number, logo_el, fallback_initial, logo_size)
}

/// Variante de [`paper_clean_header`] que acepta un epígrafe opcional y un elemento de título
/// personalizado (p. ej. el campo editable del título de una propuesta).
pub fn paper_clean_header_with(
    eyebrow: Option<&'static str>,
    title_el: AnyElement,
    number: impl Into<SharedString>,
    logo_el: Option<AnyElement>,
    fallback_initial: impl Into<SharedString>,
    logo_size: f32,
) -> Div {
    let ink = color_from_hex(0x16181b);
    let faint = color_from_hex(0x9aa1a8);
    let sz = logo_size.clamp(36.0, 68.0);
    let badge: AnyElement = if let Some(el) = logo_el {
        div()
            .size(px(sz))
            .flex_none()
            .rounded(px(14.0))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(el)
            .into_any_element()
    } else {
        div()
            .size(px(sz))
            .flex_none()
            .rounded(px(14.0))
            .bg(ink)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px((sz * 0.42).max(16.0)))
            .font_weight(FontWeight::BOLD)
            .text_color(gpui::white())
            .child(fallback_initial.into())
            .into_any_element()
    };
    let mut left = div().flex_1().min_w_0().flex().flex_col().gap(px(5.0));
    if let Some(tag) = eyebrow {
        left = left.child(
            div()
                .text_color(faint)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .child(tag.to_uppercase()),
        );
    }
    left = left.child(title_el).child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(div().text_color(faint).child("#"))
            .child(number.into()),
    );
    div()
        .w_full()
        .mb(px(28.0))
        .flex()
        .items_start()
        .justify_between()
        .gap(px(20.0))
        .child(left)
        .child(badge)
}

/// Tarjeta de métrica del bloque «Cifras clave» (`numbers`) sobre la hoja de papel.
pub fn paper_metric_card(
    value_el: AnyElement,
    label_el: AnyElement,
    note_el: AnyElement,
    del_el: AnyElement,
) -> Div {
    div()
        .group("pb-item")
        .relative()
        .min_w_0()
        .rounded(px(16.0))
        .bg(color_from_hex(0xf2f5f8))
        .px(px(18.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(value_el)
        .child(label_el)
        .child(note_el)
        .child(div().absolute().top(px(6.0)).right(px(6.0)).child(del_el))
}

/// Celda visual del bloque «Galería» (`gallery`) sobre la hoja de papel.
pub fn paper_gallery_tile(
    media_el: AnyElement,
    pick_btn: AnyElement,
    caption_el: AnyElement,
    del_el: AnyElement,
) -> Div {
    div()
        .group("pb-item")
        .relative()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .relative()
                .w_full()
                .aspect_ratio(4.0 / 3.0)
                .rounded(px(14.0))
                .bg(color_from_hex(0xf2f5f8))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(media_el)
                .child(div().absolute().bottom(px(8.0)).left(px(8.0)).child(pick_btn)),
        )
        .child(caption_el)
        .child(div().absolute().top(px(6.0)).right(px(6.0)).child(del_el))
}

/// Fila para los campos de «De» y «Facturar a»: espaciado limpio sin líneas horizontales ruidosas
/// (el campo se resalta suavemente al pasar el cursor o al enfocarlo, como en la web).
pub fn paper_underlined_field(el: AnyElement, underlined: bool) -> Div {
    let mut d = div().w_full().min_w_0().child(el);
    if underlined {
        d = d.pb(px(1.0));
    }
    d
}

/// Contenedor de «De» / «Preparada para» / «Fechas» con separación equilibrada y divisor inferior.
pub fn paper_parties_row(from_col: Div, to_col: Div, dates_col: Div) -> Div {
    div()
        .w_full()
        .flex()
        .items_stretch()
        .gap(px(36.0))
        .pb(px(22.0))
        .mb(px(28.0))
        .border_b_1()
        .border_color(color_from_hex(0xe6eaee))
        .child(from_col)
        .child(to_col)
        .child(dates_col)
}

/// Tarjeta de firma o rechazo del cliente dentro de la hoja de papel blanca.
pub fn paper_accept_card(
    ok: bool,
    heading: impl Into<SharedString>,
    body_el: Option<AnyElement>,
    subtitle: impl Into<SharedString>,
) -> Div {
    let (tone_hex, bg_hex, border_a) = if ok { (0x1f9d46, 0xf4fbf6, 0.40) } else { (0xe0352b, 0xfdf5f4, 0.35) };
    let mut card = div()
        .w_full()
        .border_1()
        .border_color(color_from_hex(tone_hex).opacity(border_a))
        .bg(color_from_hex(bg_hex))
        .mt(px(32.0))
        .px(px(20.0))
        .py(px(18.0))
        .rounded(px(16.0))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(
            div()
                .text_color(color_from_hex(tone_hex))
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .child(heading.into()),
        );
    if let Some(el) = body_el {
        card = card.child(el);
    }
    card.child(div().text_color(color_from_hex(0x686f76)).text_size(px(13.0)).child(subtitle.into()))
}

/// Tarjeta de respuesta del cliente (firma dibujada o escrita / motivo de rechazo) para paneles
/// laterales (ficha del documento y cajón «Compartir»). La firma dibujada va sobre fondo blanco
/// para que la tinta oscura se lea siempre con nitidez en tema claro y oscuro.
pub fn doc_response_card(
    ok: bool,
    chip_label: impl Into<SharedString>,
    drawn_img: Option<AnyElement>,
    typed_name: Option<String>,
    reason: Option<String>,
    subtitle: impl Into<SharedString>,
    p: Palette,
) -> Div {
    let (bg, tone, ico) = if ok {
        (p.success.opacity(0.10), Tone::Success, IconName::CircleCheck)
    } else {
        (p.danger.opacity(0.10), Tone::Danger, IconName::Xmark)
    };
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .rounded_token(Radius::Card)
        .bg(bg)
        .p_token(Space::M)
        .child(div().flex().child(hero_chip_sized(chip_label, tone, ChipVariant::Soft, ChipSize::Sm, Some(ico), false, p)));
    if let Some(img_el) = drawn_img {
        card = card.child(
            div()
                .w_full()
                .rounded(px(12.0))
                .bg(gpui::white())
                .border_1()
                .border_color(p.border)
                .px(px(14.0))
                .py(px(10.0))
                .flex()
                .items_center()
                .justify_start()
                .child(img_el),
        );
    } else if let Some(name) = typed_name.filter(|n| !n.trim().is_empty()) {
        card = card.child(div().font_family("Segoe Script").text_size(px(30.0)).line_height(relative(1.1)).text_color(p.fg).child(name));
    }
    if let Some(r) = reason.filter(|x| !x.trim().is_empty()) {
        card = card.child(div().text_sm().text_color(p.fg).child(format!("Motivo: {r}")));
    }
    card.child(div().text_xs().text_color(p.muted).child(subtitle.into()))
}

/// Cuerpo compacto del panel «Cliente» en la ficha de documento (nombre, empresa, contacto y dirección).
pub fn client_info_body(
    name: String,
    company: String,
    contact_line: String,
    address: String,
    link_el: Option<AnyElement>,
    p: Palette,
) -> Div {
    let mut body = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_token(Space::Xs)
        .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name));
    if !company.is_empty() {
        body = body.child(div().text_sm().text_color(p.fg).child(company));
    }
    body = body.child(div().text_sm().text_color(p.muted).child(if contact_line.is_empty() { "Sin datos de contacto".to_string() } else { contact_line }));
    if !address.is_empty() {
        body = body.child(div().text_xs().text_color(p.muted).line_height(relative(1.4)).child(address));
    }
    if let Some(el) = link_el {
        body = body.child(div().mt(px(6.0)).flex().child(el));
    }
    body
}

/// Fila de campo extra personalizado (`label` + `value` + quitar) en «De» / «Facturar a».
pub fn paper_extra_kv_row(label_el: AnyElement, value_el: AnyElement, del_el: AnyElement) -> Div {
    div()
        .group("sh-xkv")
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pb(px(2.0))
        .mb(px(4.0))
        .border_b_1()
        .border_color(color_from_hex(0xe6eaee))
        .child(div().w(px(92.0)).flex_none().child(label_el))
        .child(div().flex_1().min_w_0().child(value_el))
        .child(del_el)
}

/// Botón compacto para alternar paneles laterales desde la barra del editor (con icono + estado activo).
pub fn editor_panel_chip(
    id: impl Into<ElementId>,
    ico: IconName,
    label: Option<&'static str>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let (bg, fg, hover) = if active {
        (p.accent_soft, p.accent_soft_fg, p.accent_soft)
    } else {
        (p.surface_secondary, p.fg, p.surface_tertiary)
    };
    let _ = BtnVariant::Tertiary;
    div()
        .id(id)
        .h(px(32.0))
        .map(|d| if label.is_some() { d.px(px(11.0)) } else { d.w(px(32.0)) })
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(if active { p.accent.opacity(0.45) } else { p.border.opacity(0.7) })
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(icon(ico, 14.0, fg))
        .children(label.map(|l| div().whitespace_nowrap().child(l)))
        .pressable(None, 999.0, p)
}

/* ── Helpers seguros de layout, anclaje y acordeón ─────────────────────── */

/// Cabecera de botones de borrar columna en tablas de Páginas.
/// Mantiene `display: flex` en todo momento (nunca `.hidden()` -> `.flex()` en `group_hover`)
/// porque en GPUI 0.3.15 saltar `prepaint` y luego pintar dispara `panic!("must call prepaint before paint")`.
pub fn table_col_head_row(group: SharedString) -> Div {
    div()
        .flex()
        .h(px(16.0))
        .opacity(0.0)
        .group_hover(group, |s| s.opacity(1.0))
}

/// Envuelve un botón/píldora y registra sus `Bounds<Pixels>` en pantalla sin alterar su tamaño ni eventos.
pub fn bounds_anchor(slot: Rc<Cell<Option<Bounds<Pixels>>>>, child: AnyElement) -> Div {
    div()
        .relative()
        .child(child)
        .child(
            canvas(
                move |bounds, _window, _cx| {
                    slot.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
}

/// Calcula la coordenada `left` (px) para centrar un popover de ancho `pop_w` exactamente debajo
/// de `anchor`, acotado dentro de `[12, view_w - pop_w - 12]`. Si aún no hay `anchor`, usa `fallback_right`.
pub fn centered_popover_left(anchor: Option<Bounds<Pixels>>, pop_w: f32, view_w: f32, fallback_right: f32) -> f32 {
    let raw = match anchor {
        Some(b) => f32::from(b.origin.x) + f32::from(b.size.width) * 0.5 - pop_w * 0.5,
        None => view_w - fallback_right - pop_w,
    };
    let max_left = (view_w - pop_w - 12.0).max(12.0);
    raw.clamp(12.0, max_left)
}

/// Contenedor absoluto para el popover de la barra superior (anclado por `left` centrado o `right`).
pub fn island_popover_frame(top_px: f32, left_px: Option<f32>, right_px: f32, content: AnyElement) -> Div {
    let base = div().absolute().top(px(top_px)).child(content);
    match left_px {
        Some(l) => base.left(px(l)),
        None => base.right(px(right_px)),
    }
}

/// Tarjeta acordeón unificada (cabecera + cuerpo desplegable con el mismo ancho, borde y radios).
/// Evita el desajuste visual donde el cuerpo salía más estrecho y despegado de la fila superior.
pub fn accordion_item_shell(
    open: bool,
    seq: u64,
    key: impl Into<SharedString>,
    header: AnyElement,
    body: Option<AnyElement>,
    p: Palette,
) -> Div {
    let k: SharedString = key.into();
    let mut wrap = div()
        .w_full()
        .rounded_token(Radius::Card)
        .overflow_hidden()
        .flex()
        .flex_col()
        .when(open, |d| {
            d.my(px(4.0))
                .bg(p.surface_secondary)
                .border_1()
                .border_color(p.border)
        })
        .child(header);
    if open
        && let Some(content) = body
    {
        wrap = wrap
            .child(separator_h(p))
            .child(crate::motion::animate_panel_swap(
                ElementId::Name(format!("acc-body-{k}-{seq}").into()),
                div().w_full().p_token(Space::L).child(content),
            ));
    }
    wrap
}
