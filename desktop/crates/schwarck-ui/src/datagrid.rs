//! `DataGrid` y `ActionBar` flotante HeroUI Pro (`src/ui/pro/DataGrid.jsx` + `ActionBar.jsx`).
//! - Cabecera con título, `Chip` de cuenta, filtros y cabeceras ordenables (`ArrowUp`/`ArrowDown`).
//! - Filas con selección múltiple (`Checkbox`) y resalte suave.
//! - `floating_action_bar`: píldora flotante inferior centrada con entrada animada `220 ms`.

use crate::icons::{IconName, icon};
use crate::motion::animate_action_bar_enter;
use crate::overlays::separator_v;
use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, Styled, div, hsla, px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub fn flip(self) -> Self {
        match self {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        }
    }
}

/// Cabecera de columna ordenable dentro de `DataGrid`.
pub fn grid_col_header(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    width_px: Option<f32>,
    align_right: bool,
    sort: Option<SortDir>,
    p: Palette,
) -> Stateful<Div> {
    let active = sort.is_some();
    let mut cell = div()
        .id(id)
        .h(px(34.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if active { p.fg } else { p.muted })
        .hover(move |s| s.bg(p.surface_tertiary).text_color(p.fg));

    if let Some(w) = width_px {
        cell = cell.w(px(w)).flex_none();
    } else {
        cell = cell.flex_1().min_w(px(0.0));
    }
    if align_right {
        cell = cell.justify_end();
    }

    cell = cell.child(label.into());
    if let Some(dir) = sort {
        let ico = match dir {
            SortDir::Asc => IconName::ArrowUp,
            SortDir::Desc => IconName::ArrowDown,
        };
        cell = cell.child(icon(ico, 11.0, p.accent_soft_fg));
    }
    cell
}

/// Campo de búsqueda HeroUI v3 (`SearchField.Group`) alineado en píldora con lupa y botón limpiar opcional.
pub fn search_field_pill(
    input_el: AnyElement,
    clear_btn: Option<AnyElement>,
    width_px: f32,
    p: Palette,
) -> Div {
    div()
        .w(px(width_px))
        .h(px(36.0))
        .px(px(12.0))
        .rounded_full()
        .bg(p.field_bg)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(IconName::Magnifier, 14.0, p.muted))
        .child(div().flex_1().min_w(px(0.0)).child(input_el))
        .children(clear_btn)
}

/// Contenedor `DataGrid` HeroUI Pro (`table.css`): tarjeta `rounded-[24px]` con padding interior
/// de `8px` para que la cabecera `rounded-[14px]` jamás sobresalga con esquinas grises cuadradas.
pub fn data_grid_shell(
    toolbar: Option<AnyElement>,
    header_cells: Vec<AnyElement>,
    rows: Vec<AnyElement>,
    p: Palette,
) -> Div {
    let mut wrap = div().w_full().flex().flex_col().gap(px(12.0));
    if let Some(tb) = toolbar {
        wrap = wrap.child(tb);
    }

    wrap.child(
        div()
            .w_full()
            .rounded(px(24.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow(p.surface_shadow())
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(14.0))
                    .bg(p.surface_secondary)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(header_cells),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .children(rows),
            ),
    )
}

/// Fila individual dentro de `DataGrid`.
pub fn data_grid_row(
    id: impl Into<ElementId>,
    selected: bool,
    cells: Vec<AnyElement>,
    p: Palette,
) -> Stateful<Div> {
    let bg = if selected {
        p.tone_soft_bg(Tone::Accent)
    } else {
        hsla(0.0, 0.0, 0.0, 0.0)
    };
    let hover_bg = if selected {
        p.tone_soft_bg(Tone::Accent)
    } else {
        p.surface_secondary
    };

    div()
        .id(id)
        .w_full()
        .px(px(6.0))
        .py(px(8.0))
        .rounded(px(14.0))
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap(px(6.0))
        .children(cells)
}

/// `ActionBar` flotante inferior centrada (`src/ui/pro/ActionBar.jsx`), con contador, acciones y botón `Xmark`.
pub fn floating_action_bar(
    seq: u64,
    count: usize,
    actions: Vec<AnyElement>,
    clear_btn: AnyElement,
    p: Palette,
) -> impl IntoElement {
    let bar = div()
        .rounded_full()
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .p(px(6.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .h(px(30.0))
                .min_w(px(30.0))
                .px(px(9.0))
                .rounded_full()
                .bg(p.accent)
                .text_color(p.accent_fg)
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(format!("{count}")),
        )
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).px(px(2.0)).child(
            if count == 1 { "seleccionado" } else { "seleccionados" },
        ))
        .child(separator_v(18.0, p))
        .children(actions)
        .child(separator_v(18.0, p))
        .child(clear_btn);

    animate_action_bar_enter(ElementId::Name(format!("act-bar-{seq}").into()), bar)
}
