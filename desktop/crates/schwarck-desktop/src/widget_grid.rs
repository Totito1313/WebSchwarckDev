//! Las piezas de un tablero de widgets que comparten Inicio, el Resumen de Marketing (Crecer) y
//! el del Portal. Antes cada tablero dibujaba las suyas y se veían distintas; ahora todos usan
//! estas: la barra de «Personalizar», la píldora de la esquina (mover, tamaño, quitar), el tirador
//! del borde para cambiar el ancho arrastrando, los huecos punteados de una fila incompleta y el
//! lienzo punteado de detrás mientras se personaliza.

use crate::SchwarckApp;
use crate::board::BoardWidget;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_ui::*;
use std::cell::Cell;

/// Tamaños de la rejilla de 12 columnas: XS = 3, S = 4, M = 6, L = 8 y XL = 12.
pub fn span(size: &str) -> u16 {
    match size {
        "xs" => 3,
        "s" => 4,
        "m" => 6,
        "l" => 8,
        _ => 12,
    }
}

/// Los anchos que se pintan fuera de «Personalizar»: el último widget de una fila que no se llena
/// crece hasta el final, para que no quede un hueco vacío a su derecha. Personalizando se usan los
/// anchos guardados y el hueco se ve (punteado) para poder soltar ahí.
pub fn fill_spans(spans: &[u16]) -> Vec<u16> {
    let mut out: Vec<u16> = spans.iter().map(|s| (*s).clamp(1, 12)).collect();
    let mut used = 0u16;
    let mut last: Option<usize> = None;
    for i in 0..out.len() {
        if used > 0 && used + out[i] > 12 {
            if let Some(j) = last {
                out[j] += 12 - used;
            }
            used = 0;
        }
        used += out[i];
        last = Some(i);
        if used == 12 {
            used = 0;
            last = None;
        }
    }
    if used > 0
        && let Some(j) = last
    {
        out[j] += 12 - used;
    }
    out
}

/// A qué tablero va un cambio de ancho arrastrando el borde: Inicio o uno de `board.rs`.
#[derive(Clone, Copy)]
pub(crate) enum ResizeTarget {
    Home,
    Board { board: &'static str, catalog: &'static [BoardWidget], default: &'static [(&'static str, &'static str)] },
}

/// El arrastre del tirador del borde derecho de un widget.
#[derive(Clone)]
pub(crate) struct ResizingWidget {
    pub target: ResizeTarget,
    pub id: String,
    pub start_x: Cell<Option<f32>>,
    pub start_size_idx: usize,
    pub sizes: &'static [&'static str],
}

/// Lo que sigue al cursor mientras se cambia el ancho.
pub(crate) struct WidgetResizePreview {
    pub title: SharedString,
    pub p: Palette,
}

impl Render for WidgetResizePreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div()
            .px(px(12.0))
            .py(px(7.0))
            .rounded_full()
            .bg(p.overlay)
            .border_2()
            .border_color(p.accent)
            .shadow(p.overlay_shadow())
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(icon(IconName::ArrowRightFromSquare, 13.0, p.accent_soft_fg))
            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("Redimensionando {}", self.title)))
    }
}

/// Lo que sigue al cursor mientras se arrastra un widget para ordenarlo (el mismo en todos los
/// tableros): su icono y su nombre en una píldora con borde de acento.
pub(crate) fn drag_preview(title: SharedString, ico: IconName, p: Palette) -> Div {
    div()
        .px(px(14.0))
        .py(px(9.0))
        .rounded_full()
        .bg(p.overlay)
        .border_2()
        .border_color(p.accent)
        .shadow(p.overlay_shadow())
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(IconName::Grip, 14.0, p.muted))
        .child(icon(ico, 15.0, p.accent_soft_fg))
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title))
}

/// La barra que sale arriba mientras se personaliza: la ayuda y «Restablecer», «Añadir widget» y
/// «Listo».
pub(crate) fn edit_banner(
    key: &str,
    on_reset: impl Fn(&mut SchwarckApp, &mut Window, &mut Context<SchwarckApp>) + 'static,
    on_add: impl Fn(&mut SchwarckApp, &mut Window, &mut Context<SchwarckApp>) + 'static,
    on_done: impl Fn(&mut SchwarckApp, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Div {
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
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon(IconName::Grip, 14.0, p.accent_soft_fg))
                .child(div().text_xs().text_color(p.muted).child("Arrastra los widgets para ordenarlos; cambia su tamaño desde su esquina o tirando de su borde derecho.")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(hero_button_icon(ElementId::Name(format!("{key}-reset").into()), IconName::ArrowRotateLeft, "Restablecer", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, w, cx| on_reset(this, w, cx))))
                .child(hero_button_icon(ElementId::Name(format!("{key}-add").into()), IconName::Plus, "Añadir widget", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, w, cx| on_add(this, w, cx))))
                .child(hero_button_icon(ElementId::Name(format!("{key}-done").into()), IconName::Check, "Listo", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, w, cx| on_done(this, w, cx)))),
        )
}

/// La píldora de la esquina de un widget mientras se personaliza: el asa, mover antes y después,
/// los tamaños que admite y quitar. `sel` nombra los botones de tamaño (`{sel}-{tamaño}`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn edit_pill(
    sel: String,
    idx: usize,
    total: usize,
    sizes: &'static [&'static str],
    current: &str,
    remove_tip: &'static str,
    on_step: impl Fn(&mut SchwarckApp, isize, &mut Context<SchwarckApp>) + Clone + 'static,
    on_size: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + Clone + 'static,
    on_remove: impl Fn(&mut SchwarckApp, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let (prev, next) = (on_step.clone(), on_step);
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
            icon_button(ElementId::Name(format!("{sel}-prev").into()), IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Xs, p)
                .tip("Mover antes", p)
                .opacity(if idx == 0 { 0.35 } else { 1.0 })
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if idx > 0 {
                        prev(this, -1, cx);
                    }
                })),
        )
        .child(
            icon_button(ElementId::Name(format!("{sel}-next").into()), IconName::ArrowRight, BtnVariant::Ghost, BtnSize::Xs, p)
                .tip("Mover después", p)
                .opacity(if idx + 1 >= total { 0.35 } else { 1.0 })
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if idx + 1 < total {
                        next(this, 1, cx);
                    }
                })),
        );
    if sizes.len() > 1 {
        pill = pill.child(toggle_button_group(
            sizes
                .iter()
                .map(|&sz| {
                    let f = on_size.clone();
                    let s = format!("{sel}-{sz}");
                    toggle_group_item_compact(ElementId::Name(s.clone().into()), sz.to_uppercase(), current == sz, p)
                        .debug_selector(move || s)
                        .on_click(cx.listener(move |this, _ev, _w, cx| f(this, sz, cx)))
                        .into_any_element()
                })
                .collect(),
            p,
        ));
    }
    pill.child(
        icon_button(ElementId::Name(format!("{sel}-rm").into()), IconName::Xmark, BtnVariant::DangerSoft, BtnSize::Xs, p)
            .tip(remove_tip, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| on_remove(this, cx))),
    )
    .into_any_element()
}

/// El tirador del borde derecho: arrastrarlo cambia el tamaño al siguiente o al anterior.
pub(crate) fn resize_handle(id: String, drag: ResizingWidget, title: SharedString, p: Palette) -> Stateful<Div> {
    div()
        .id(ElementId::Name(id.into()))
        .absolute()
        .top(px(48.0))
        .bottom(px(18.0))
        .right(px(0.0))
        .w(px(14.0))
        .cursor_col_resize()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_drag(drag, move |_d, _pos, _w, cx| cx.new(|_| WidgetResizePreview { title: title.clone(), p }))
        .flex()
        .items_center()
        .justify_center()
        .child(div().w(px(4.0)).h(px(40.0)).rounded_full().bg(p.muted.opacity(0.45)).hover(move |s| s.bg(p.accent)))
}

/// El marco de un widget mientras se personaliza (borde de rayas que se ilumina al pasar).
pub(crate) fn edit_frame(cell: Stateful<Div>, p: Palette) -> Stateful<Div> {
    cell.p(px(3.0)).rounded(px(28.0)).border_2().border_dashed().border_color(p.border).hover(move |s| s.border_color(p.fg.opacity(if p.dark { 0.28 } else { 0.22 })))
}

/// Un hueco punteado de `span` columnas: lo que sobra de una fila. Personalizando, con «Añadir
/// widget» si cabe; los que llaman le ponen dónde soltar y qué hace al pulsarlo.
pub(crate) fn dot_gap(id: String, span: u16, editing: bool, p: Palette) -> Stateful<Div> {
    let dot_col = p.muted.opacity(if editing {
        if p.dark { 0.28 } else { 0.24 }
    } else if p.dark {
        0.14
    } else {
        0.16
    });
    div()
        .id(ElementId::Name(id.into()))
        .relative()
        .overflow_hidden()
        .col_span(span)
        .min_h(px(180.0))
        .rounded(px(28.0))
        .border_1()
        .border_dashed()
        .border_color(if editing { p.border } else { p.border.opacity(0.65) })
        .child(dot_grid_backdrop(16.0, 1.15, dot_col))
        .when(editing, |d| d.cursor_pointer().hover(move |s| s.border_color(p.accent.opacity(0.65)).bg(p.surface_secondary.opacity(0.55))))
        .when(editing && span >= 4, |d| {
            d.child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .child(div().size(px(32.0)).rounded_full().bg(p.surface).border_1().border_color(p.border).flex().items_center().justify_center().child(icon(IconName::Plus, 15.0, p.accent_soft_fg)))
                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child("Añadir widget")),
            )
        })
}

/// El lienzo punteado detrás de toda la rejilla mientras se personaliza.
pub(crate) fn edit_canvas(grid: impl IntoElement, p: Palette) -> Div {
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

impl SchwarckApp {
    /// Cambio de ancho en vivo arrastrando el borde derecho de un widget, en cualquier tablero.
    pub(crate) fn on_widget_resize_move(&mut self, ev: &gpui::DragMoveEvent<ResizingWidget>, _window: &mut Window, cx: &mut Context<Self>) {
        let drag = ev.drag(cx);
        if drag.sizes.len() <= 1 {
            return;
        }
        let cur_x: f32 = ev.event.position.x.into();
        let start_x = match drag.start_x.get() {
            Some(x) => x,
            None => {
                drag.start_x.set(Some(cur_x));
                cur_x
            }
        };
        let step = ((cur_x - start_x) / 105.0).round() as isize;
        let target_idx = (drag.start_size_idx as isize + step).clamp(0, (drag.sizes.len() - 1) as isize) as usize;
        let next_sz = drag.sizes[target_idx];
        let id = drag.id.clone();
        match drag.target {
            ResizeTarget::Home => {
                if self.home_layout.iter().any(|w| w.id == id && w.size != next_sz) {
                    self.resize_home_widget(&id, next_sz, cx);
                }
            }
            ResizeTarget::Board { board, catalog, default } => {
                if self.wb_layout(board, catalog, default).iter().any(|w| w.id == id && w.size != next_sz) {
                    self.wb_resize(board, catalog, default, &id, next_sz, cx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_incomplete_row_stretches_its_last_widget() {
        // S + M dejan 2 columnas: la M crece a 8. L sola, a 12. XS + XS + XS + XS llenan la fila.
        assert_eq!(fill_spans(&[4, 6, 8]), vec![4, 8, 12]);
        assert_eq!(fill_spans(&[3, 3, 3, 3, 12]), vec![3, 3, 3, 3, 12]);
        assert_eq!(fill_spans(&[6, 4]), vec![6, 6]);
        assert_eq!(fill_spans(&[]), Vec::<u16>::new());
        assert_eq!((span("xs"), span("s"), span("m"), span("l"), span("xl")), (3, 4, 6, 8, 12));
    }
}
