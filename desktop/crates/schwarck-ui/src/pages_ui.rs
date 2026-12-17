//! Piezas visuales HeroUI v3 para los bloques estructurados de Páginas de trabajo
//! (`numbers`, `gallery`, `goals`, `scope`, `timeline`, `team`, `testimonials`, `work`)
//! y las tarjetas de vista previa adaptable del widget `Páginas fijadas` en Inicio.

use crate::{
    IconName, Palette, Pressable, Radius, Space, TextStyle, UiTokenExt, icon, person_avatar_sized,
    separator_h,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Background, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Stateful, Styled, div, px,
};

/// Contenedor exterior de un bloque visual estructurado dentro de una página.
pub fn rich_block_shell(
    ico: IconName,
    kind_label: impl Into<SharedString>,
    title_el: AnyElement,
    add_btn: AnyElement,
    body: AnyElement,
    p: Palette,
) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex_1()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary.opacity(0.62))
        .border_1()
        .border_color(p.border.opacity(0.85))
        .p_token(Space::M)
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .child(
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
                        .gap_token(Space::S)
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .size(px(26.0))
                                .flex_none()
                                .rounded_token(Radius::Sm)
                                .bg(p.accent_soft)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(ico, 14.0, p.accent)),
                        )
                        .child(div().min_w_0().flex_1().child(title_el))
                        .child(
                            div()
                                .flex_none()
                                .rounded_full()
                                .bg(p.surface_tertiary)
                                .px(px(8.0))
                                .py(px(2.0))
                                .text_token(TextStyle::Micro)
                                .text_color(p.muted)
                                .child(kind_label.into()),
                        ),
                )
                .child(add_btn),
        )
        .child(body)
}

/// Cuadrícula uniforme para elementos de un bloque estructurado.
pub fn rich_grid(cols: u16, items: Vec<AnyElement>) -> Div {
    div().w_full().grid().grid_cols(cols.max(1)).gap_token(Space::S).children(items)
}

/// Columna vertical para elementos (objetivos, alcance, línea temporal).
pub fn rich_stack(items: Vec<AnyElement>) -> Div {
    div().w_full().flex().flex_col().gap_token(Space::S).children(items)
}

/// Tarjeta interna de un elemento editable dentro de un bloque estructurado.
pub fn rich_item_card(
    lead: Option<AnyElement>,
    remove_btn: Option<AnyElement>,
    fields: Vec<AnyElement>,
    p: Palette,
) -> Div {
    let mut top = div().w_full().flex().items_start().justify_between().gap_token(Space::Xs);
    let inner = div().min_w_0().flex_1().flex().flex_col().gap(px(3.0)).children(fields);
    if let Some(l) = lead {
        top = top.child(div().min_w_0().flex_1().flex().items_start().gap_token(Space::S).child(l).child(inner));
    } else {
        top = top.child(inner);
    }
    if let Some(rm) = remove_btn {
        top = top.child(rm);
    }
    div()
        .w_full()
        .min_w_0()
        .rounded_token(Radius::Control)
        .bg(p.surface)
        .border_1()
        .border_color(p.border.opacity(0.75))
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap_token(Space::Xs)
        .child(top)
}

/// Tarjeta de un elemento con imagen superior (`gallery` o `work`).
pub fn rich_media_item_card(
    upload_id: impl Into<ElementId>,
    image_el: Option<AnyElement>,
    remove_btn: Option<AnyElement>,
    fields: Vec<AnyElement>,
    on_pick_area: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    p: Palette,
) -> Div {
    let hover = p.surface_tertiary;
    let media_box = if let Some(img) = image_el {
        div()
            .id(upload_id)
            .w_full()
            .h(px(126.0))
            .rounded_token(Radius::Sm)
            .overflow_hidden()
            .cursor_pointer()
            .child(img)
    } else {
        div()
            .id(upload_id)
            .w_full()
            .h(px(110.0))
            .rounded_token(Radius::Sm)
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .bg(p.surface_secondary.opacity(0.6))
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .text_xs()
            .text_color(p.muted)
            .child(icon(IconName::Picture, 18.0, p.muted))
            .child("Subir imagen")
    };
    div()
        .w_full()
        .min_w_0()
        .rounded_token(Radius::Control)
        .bg(p.surface)
        .border_1()
        .border_color(p.border.opacity(0.75))
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .child(on_pick_area(media_box))
        .child(
            div()
                .w_full()
                .flex()
                .items_start()
                .justify_between()
                .gap_token(Space::Xs)
                .child(div().min_w_0().flex_1().flex().flex_col().gap(px(2.0)).children(fields))
                .children(remove_btn),
        )
}

/// Fila de línea temporal (`timeline`) con punto de acento y línea conectora vertical.
pub fn rich_timeline_row(
    index: usize,
    total: usize,
    when_el: AnyElement,
    title_el: AnyElement,
    text_el: AnyElement,
    remove_btn: Option<AnyElement>,
    p: Palette,
) -> Div {
    let last = index + 1 >= total;
    div()
        .w_full()
        .flex()
        .items_stretch()
        .gap_token(Space::M)
        .child(
            div()
                .w(px(18.0))
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .child(div().mt(px(14.0)).size(px(10.0)).rounded_full().bg(p.accent).border_2().border_color(p.accent_soft))
                .when(!last, |d| d.child(div().flex_1().w(px(2.0)).mt(px(4.0)).bg(p.border))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(rich_item_card(None, remove_btn, vec![when_el, title_el, text_el], p)),
        )
}

/// Slot de texto editable inline dentro de un bloque estructurado.
#[allow(clippy::too_many_arguments)]
pub fn rich_text_slot(
    id: impl Into<ElementId>,
    value: &str,
    placeholder: &str,
    editor: Option<AnyElement>,
    size_px: f32,
    bold: bool,
    accent: bool,
    muted_style: bool,
    italic: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_secondary.opacity(0.8);
    let empty = value.trim().is_empty();
    let fg = if empty {
        p.muted.opacity(0.6)
    } else if accent {
        p.accent
    } else if muted_style {
        p.muted
    } else {
        p.fg
    };
    let shown = if empty { placeholder.to_string() } else { value.to_string() };
    let mut el = div()
        .id(id)
        .w_full()
        .min_w_0()
        .rounded(px(6.0))
        .px(px(4.0))
        .py(px(2.0))
        .text_size(px(size_px))
        .line_height(px(size_px * 1.38))
        .text_color(fg)
        .when(bold, |d| d.font_weight(FontWeight::BOLD))
        .when(!bold && !muted_style, |d| d.font_weight(FontWeight::MEDIUM))
        .when(italic, |d| d.italic())
        .cursor_text();
    if let Some(ed) = editor {
        el = el.bg(p.accent.opacity(0.08)).child(ed);
    } else {
        el = el.hover(move |s| s.bg(hover)).child(shown);
    }
    el
}

/// Avatar circular compacto para el bloque `Equipo`.
pub fn rich_team_avatar(name: &str, p: Palette) -> AnyElement {
    let label = if name.trim().is_empty() { "?" } else { name.trim() };
    person_avatar_sized(label, 32.0, p).into_any_element()
}

/// Tarjeta adaptable de vista previa de una página fijada en la pantalla de Inicio.
#[allow(clippy::too_many_arguments)]
pub fn pinned_page_card(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    ico: IconName,
    cover_bg: Option<Background>,
    preview_lines: Vec<String>,
    pinned: bool,
    show_cover: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.75);
    let mut card = div()
        .id(id)
        .w_full()
        .min_w_0()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary.opacity(0.65))
        .border_1()
        .border_color(p.border.opacity(0.75))
        .hover(move |s| s.bg(hover).border_color(p.accent.opacity(0.45)))
        .overflow_hidden()
        .cursor_pointer()
        .flex()
        .flex_col();
    if show_cover && let Some(bg) = cover_bg {
        card = card.child(div().w_full().h(px(36.0)).bg(bg));
    }
    let mut body = div().w_full().p(px(10.0)).flex().flex_col().gap(px(6.0)).child(
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_token(Space::S)
            .child(
                div()
                    .size(px(28.0))
                    .flex_none()
                    .rounded_token(Radius::Sm)
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border.opacity(0.6))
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
                    .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
                    .child(div().truncate().text_token(TextStyle::Micro).text_color(p.muted).child(meta.into())),
            )
            .when(pinned, |d| d.child(icon(IconName::MapPin, 12.0, p.accent))),
    );
    if !preview_lines.is_empty() {
        body = body.child(separator_h(p)).child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(preview_lines.into_iter().map(|line| {
                    div().truncate().text_xs().text_color(p.muted).child(line)
                })),
        );
    }
    card.child(body).pressable(None, 16.0, p)
}
