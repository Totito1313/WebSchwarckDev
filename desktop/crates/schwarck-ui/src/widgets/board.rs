//! `WidgetSpec`, `WidgetBoard` y piezas visuales compartidas del motor único de widgets
//! (`PLAN_UX_COMPONENTES.md`, Fase 5: cierra #21, #24, #25, #26, #27).
//!
//! Un solo catálogo (`WidgetSpec`) y una sola rejilla Bento de 12 columnas (`WidgetBoard`) para
//! Inicio, Crecer › Marketing y Crecer › Portal.

use crate::components::dot_grid_backdrop;
use crate::icons::{IconName, icon};
use crate::tokens::{Palette, Radius, Space, TextStyle, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Stateful, Styled, Window, div, px,
};

/// Definición única de un widget para cualquier tablero (Inicio, Marketing, Portal).
#[derive(Clone, Copy)]
pub struct WidgetSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub icon: IconName,
    pub sizes: &'static [&'static str],
    pub default_size: &'static str,
}

/// Rejilla Bento cerrada de 12 columnas con lienzo punteado automático en modo «Personalizar».
#[derive(IntoElement)]
pub struct WidgetBoard {
    editing: bool,
    banner: Option<AnyElement>,
    add_strip: Option<AnyElement>,
    cells: Vec<AnyElement>,
    p: Palette,
}

impl WidgetBoard {
    pub fn new(editing: bool, p: Palette) -> Self {
        Self {
            editing,
            banner: None,
            add_strip: None,
            cells: Vec::new(),
            p,
        }
    }

    pub fn banner(mut self, el: impl IntoElement) -> Self {
        self.banner = Some(el.into_any_element());
        self
    }

    pub fn add_strip(mut self, el: impl IntoElement) -> Self {
        self.add_strip = Some(el.into_any_element());
        self
    }

    pub fn cells(mut self, cells: Vec<AnyElement>) -> Self {
        self.cells = cells;
        self
    }
}

impl RenderOnce for WidgetBoard {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let grid = div()
            .w_full()
            .grid()
            .grid_cols(12)
            .gap_token(Space::L)
            .children(self.cells);

        let mut page = div().w_full().flex().flex_col().gap_token(Space::L);
        if let Some(banner) = self.banner {
            page = page.child(banner);
        }
        if let Some(strip) = self.add_strip {
            page = page.child(strip);
        }
        if self.editing {
            page.child(widget_edit_canvas(grid, p))
        } else {
            page.child(grid)
        }
    }
}

/// Columnas dentro de un widget: lo que en pequeño va en una lista, en ancho se reparte.
pub fn widget_columns(cols: u16, gap: Space) -> Div {
    div().w_full().min_w(px(0.0)).grid().grid_cols(cols.max(1)).gap_token(gap)
}

/// Lienzo punteado detrás de la rejilla mientras se personaliza.
pub fn widget_edit_canvas(grid: impl IntoElement, p: Palette) -> Div {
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
        .child(div().relative().w_full().child(grid))
}

/// Marco punteado que envuelve a cada widget durante «Personalizar».
pub fn widget_edit_frame(cell: Stateful<Div>, p: Palette) -> Stateful<Div> {
    cell.p(px(3.0))
        .rounded(px(28.0))
        .border_2()
        .border_dashed()
        .border_color(p.border)
        .hover(move |s| s.border_color(p.fg.opacity(if p.dark { 0.28 } else { 0.22 })))
}

/// Píldora flotante que sigue al cursor al arrastrar un widget.
pub fn widget_drag_preview(title: SharedString, ico: IconName, p: Palette) -> Div {
    div()
        .px(px(14.0))
        .py(px(9.0))
        .rounded_token(Radius::Pill)
        .bg(p.overlay)
        .border_2()
        .border_color(p.accent)
        .shadow(p.overlay_shadow())
        .flex()
        .items_center()
        .gap_token(Space::S)
        .child(icon(IconName::Grip, 14.0, p.muted))
        .child(icon(ico, 15.0, p.accent_soft_fg))
        .child(div().text_token(TextStyle::Caption).font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title))
}

/// Píldora flotante que sigue al cursor al redimensionar desde el borde derecho.
pub fn widget_resize_preview(title: SharedString, p: Palette) -> Div {
    div()
        .px_token(Space::M)
        .py(px(7.0))
        .rounded_token(Radius::Pill)
        .bg(p.overlay)
        .border_2()
        .border_color(p.accent)
        .shadow(p.overlay_shadow())
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(icon(IconName::ArrowRightFromSquare, 13.0, p.accent_soft_fg))
        .child(div().text_token(TextStyle::Caption).font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("Redimensionando {title}")))
}

/// Hueco punteado de `span` columnas al final de una fila incompleta durante «Personalizar».
/// Muestra el tamaño máximo que cabe al soltar (p. ej. «Soltar o añadir · hasta S»).
pub fn widget_dot_gap(id: impl Into<ElementId>, span: u16, editing: bool, hint: Option<SharedString>, p: Palette) -> Stateful<Div> {
    let dot_col = p.muted.opacity(if editing {
        if p.dark { 0.28 } else { 0.24 }
    } else if p.dark {
        0.14
    } else {
        0.16
    });
    div()
        .id(id)
        .relative()
        .overflow_hidden()
        .col_span(span)
        .h_full()
        .min_h(px(160.0))
        .rounded(px(28.0))
        .border_1()
        .border_dashed()
        .border_color(if editing { p.border } else { p.border.opacity(0.65) })
        .child(dot_grid_backdrop(16.0, 1.15, dot_col))
        .when(editing, |d| {
            d.cursor_pointer().hover(move |s| s.border_color(p.accent.opacity(0.65)).bg(p.surface_secondary.opacity(0.55)))
        })
        .when(editing && span >= 3, |d| {
            d.child(
                div()
                    .relative()
                    .size_full()
                    .px_token(Space::S)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .size(px(32.0))
                            .rounded_token(Radius::Pill)
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::Plus, 15.0, p.accent_soft_fg)),
                    )
                    .child(div().text_token(TextStyle::Caption).font_weight(FontWeight::MEDIUM).text_color(p.muted).child("Añadir o soltar"))
                    .children(hint.map(|h| div().text_size(px(10.0)).text_color(p.muted.opacity(0.8)).child(h))),
            )
        })
}
