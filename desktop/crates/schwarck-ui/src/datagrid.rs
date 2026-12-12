//! `DataGrid` y `ActionBar` flotante HeroUI Pro (`src/ui/pro/DataGrid.jsx` + `ActionBar.jsx`).
//! - Cabecera con título, `Chip` de cuenta, filtros y cabeceras ordenables (`ArrowUp`/`ArrowDown`).
//! - Filas con selección múltiple (`Checkbox`) y resalte suave.
//! - `floating_action_bar`: píldora flotante inferior centrada con entrada animada `220 ms`.

use crate::feedback::{Pressable, ripple_color};
use crate::icons::{IconName, icon};
use crate::motion::animate_action_bar_enter;
use crate::overlays::separator_v;
use crate::tokens::{ControlSize, Palette, Radius, Space, Tone, UiTokenExt};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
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
        .h_control(ControlSize::Md)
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
        .h_control(ControlSize::Sm)
        .px_token(Space::M)
        .rounded_token(Radius::Pill)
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
        .ripple(ripple_color(p), f32::MAX)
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
    let mut wrap = div().w_full().flex().flex_col().gap_token(Space::M);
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
        .rounded_token(Radius::Card)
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
        Palette::transparent()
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

/// Radio interior del cuerpo de la tabla (`rounded-[16px]` menos su borde de 1 px).
const BODY_INNER_RADIUS: f32 = 15.0;

/// Una fila con su sitio en la tabla: la primera y la última llevan las esquinas del cuerpo
/// (`table.css`: `tr:first-child td:first-child`…), así su fondo al pasar o marcada sigue la curva
/// de la tarjeta en vez de salir en cuadrado.
pub fn data_grid_row_at(index: usize, count: usize, id: impl Into<ElementId>, selected: bool, cells: Vec<AnyElement>, p: Palette) -> Stateful<Div> {
    let r = px(BODY_INNER_RADIUS);
    let id: ElementId = id.into();
    // Las celdas entran escalonadas al abrir la tabla; el fondo de la fila no se mueve.
    let content = crate::motion::animate_row_enter(
        ElementId::Name(format!("{id}-enter").into()),
        index,
        div().w_full().min_w(px(0.0)).flex().items_center().children(cells),
    );
    let mut row = data_grid_row(id, selected, vec![content.into_any_element()], p);
    if index == 0 {
        row = row.rounded_tl(r).rounded_tr(r);
    }
    if index + 1 == count {
        row = row.rounded_bl(r).rounded_br(r);
    }
    row
}

/// `ActionBar` flotante inferior centrada (`src/ui/pro/ActionBar.jsx`), con contador, acciones y botón `Xmark`.
pub fn floating_action_bar(
    seq: u64,
    count: usize,
    actions: Vec<AnyElement>,
    clear_btn: AnyElement,
    p: Palette,
) -> impl IntoElement {
    // `ActionBar.jsx`: `rounded-full bg-overlay p-1.5 gap-1` con la sombra de superposición (sin
    // borde), la cifra en `h-8 min-w-8 rounded-full bg-default px-2 text-sm font-semibold`
    // («seleccionados» solo para lectores de pantalla), un `Separator` vertical `mx-1 h-5`, las
    // acciones con `gap-0.5` y la X `ghost` para soltar la selección.
    let bar = div()
        .max_w_full()
        .rounded_full()
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(6.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .flex_none()
                .h(px(32.0))
                .min_w(px(32.0))
                .px(px(8.0))
                .rounded_full()
                .bg(p.surface_tertiary)
                .text_color(p.fg)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(format!("{count}")),
        )
        .child(div().flex_none().mx(px(4.0)).child(separator_v(20.0, p)))
        .child(div().min_w(px(0.0)).flex().items_center().gap(px(2.0)).children(actions))
        .child(clear_btn);

    animate_action_bar_enter(ElementId::Name(format!("act-bar-{seq}").into()), bar)
}

/// Una acción de la `ActionBar`: `Button size="sm" variant="ghost"` con su icono de 16 px; la
/// peligrosa, en `text-danger`.
pub fn action_bar_button(id: impl Into<ElementId>, ico: IconName, label: impl Into<SharedString>, danger: bool, p: Palette) -> Stateful<Div> {
    let fg = if danger { p.danger } else { p.fg };
    let hover = p.surface_tertiary;
    div()
        .id(id)
        .flex_none()
        .h_control(ControlSize::Sm)
        .px_token(Space::M)
        .rounded_token(Radius::Pill)
        .flex()
        .items_center()
        .gap_token(Space::S)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(hover).opacity(0.88))
        .child(icon(ico, 16.0, fg))
        .child(label.into())
        .ripple(if danger { p.danger.opacity(0.16) } else { ripple_color(p) }, f32::MAX)
}

/// La X de la `ActionBar` («Soltar la selección»): `isIconOnly size="sm" variant="ghost"`.
pub fn action_bar_clear(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    div()
        .id(id)
        .flex_none()
        .size(px(32.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(hover).opacity(0.88))
        .child(icon(IconName::Xmark, 16.0, p.fg))
        .ripple(ripple_color(p), f32::MAX)
}
