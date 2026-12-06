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
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, hsla, px,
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

/// Cabecera de columna ordenable dentro de `DataGrid` (`table.css:121-179`: `px-4 py-2.5 text-xs font-medium text-muted`).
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
        .h(px(36.0))
        .px(px(14.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { p.fg } else { p.muted })
        .hover(move |s| s.text_color(p.fg));

    if let Some(w) = width_px {
        cell = cell.w(px(w)).flex_none();
    } else {
        cell = cell.flex_1().min_w(px(0.0));
    }
    if align_right {
        cell = cell.justify_end();
    } else {
        cell = cell.justify_between();
    }

    cell = cell.child(label.into());
    if let Some(dir) = sort {
        let ico = match dir {
            SortDir::Asc => IconName::ChevronUp,
            SortDir::Desc => IconName::ChevronDown,
        };
        cell = cell.child(icon(ico, 12.0, p.fg));
    }
    cell
}

/// Botón de barra `DataGrid` exacto de `src/ui/pro/DataGrid.jsx:140,169,204` + `button.css:69-114`:
/// `<Button size="sm" variant={active ? 'secondary' : 'tertiary'} className="rounded-full">`
/// - Altura `32 px`, relleno horizontal `12 px`, tipografía `text-sm` (`14 px`) `font-medium` (`500`).
/// - Material sólido `var(--default)` (`surface_tertiary`) **sin borde**, hover `surface_hover`.
/// - Inactivo (`tertiary`): texto e icono `var(--default-foreground)`; Activo (`secondary`): `var(--accent-soft-foreground)` + contador opcional `bg-accent`.
#[allow(clippy::too_many_arguments)]
pub fn data_grid_filter_button(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    active: bool,
    badge_count: usize,
    p: Palette,
) -> Stateful<Div> {
    let fg = if active { p.accent_soft_fg } else { p.fg };
    div()
        .id(id)
        .h(px(32.0))
        .px(px(12.0))
        .rounded_full()
        .bg(p.surface_tertiary)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_hover))
        .active(move |s| s.bg(p.surface_hover).opacity(0.90))
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(icon(ico, 14.0, fg))
        .child(label.into())
        .children((badge_count > 0).then(|| {
            div()
                .px(px(6.0))
                .py(px(1.0))
                .rounded_full()
                .bg(p.accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_fg)
                .child(badge_count.to_string())
        }))
}

/// Campo de búsqueda HeroUI v3 exacto (`search-field.css:23-138` + `theme.css:24,54,126`):
/// `h-9` (`36 px`), `rounded-field` (`14 px`), `bg-field` (`#ffffff` claro / `#0d0d0f` oscuro),
/// lupa de `16 px` (`size-4`) a la izquierda y `Input::appearance(false)` transparente sin doble marco.
pub fn search_field_pill(
    input_el: AnyElement,
    clear_btn: Option<AnyElement>,
    width_px: f32,
    p: Palette,
) -> Div {
    let field_fill = if p.dark { p.field_bg } else { p.surface };
    let hover_border = p.fg.opacity(if p.dark { 0.16 } else { 0.14 });
    div()
        .w(px(width_px))
        .h(px(36.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .rounded(px(14.0))
        .bg(field_fill)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.border_color(hover_border))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(IconName::Magnifier, 15.0, p.muted))
        .child(div().flex_1().min_w(px(0.0)).text_sm().text_color(p.fg).child(input_el))
        .children(clear_btn)
}

/// Contenedor `DataGrid` HeroUI v3 exacto (`table.css:25-274` — `.table-root--primary`):
/// - Bandeja exterior `bg-surface-secondary` (`rounded-[20px]`, `px-1 pb-1`) donde viven las cabeceras
///   de columna separadas por divisores verticales de `16 px`.
/// - Cuerpo interior `bg-surface` (`rounded-[16px]`, `overflow-hidden`, `surface_shadow`) con filas
///   limpias separadas por líneas horizontales sutiles (`border-b border-separator/50`).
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

    let hdr_len = header_cells.len();
    let mut hdr_row = div()
        .w_full()
        .px(px(4.0))
        .py(px(2.0))
        .flex()
        .items_center();
    for (idx, cell) in header_cells.into_iter().enumerate() {
        hdr_row = hdr_row.child(cell);
        // Divisor vertical corto de 16 px entre columnas (`table.css:125-132`), omitido tras checkbox y última columna
        if idx + 1 < hdr_len && idx > 0 {
            hdr_row = hdr_row.child(div().w(px(1.0)).h(px(16.0)).flex_none().bg(p.separator));
        }
    }

    let row_count = rows.len();
    let mut body_card = div()
        .w_full()
        .rounded(px(16.0))
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .flex()
        .flex_col();

    for (ri, row_el) in rows.into_iter().enumerate() {
        let mut slot = div().w_full().child(row_el);
        if ri + 1 < row_count {
            slot = slot.border_b_1().border_color(p.separator.opacity(0.65));
        }
        body_card = body_card.child(slot);
    }

    wrap.child(
        div()
            .w_full()
            .rounded(px(20.0))
            .bg(p.surface_secondary)
            .border_1()
            .border_color(p.border)
            .px(px(4.0))
            .pb(px(4.0))
            .flex()
            .flex_col()
            .child(hdr_row)
            .child(body_card),
    )
}

/// Fila individual dentro de `DataGrid` (`table.css:213-274`: celdas `px-4 py-3 text-sm` sobre `bg-surface`).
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
    } else if p.dark {
        p.surface_tertiary.opacity(0.32)
    } else {
        p.surface_secondary.opacity(0.75)
    };

    div()
        .id(id)
        .w_full()
        .px(px(4.0))
        .py(px(11.0))
        .bg(bg)
        .text_sm()
        .text_color(p.fg)
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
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
