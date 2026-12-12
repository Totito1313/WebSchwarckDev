//! Las piezas de «Personalizar», las mismas en los tres tableros de widgets (ver [`crate::board`]):
//! la barra de ayuda, la píldora de tamaño de cada widget y los tiradores de sus bordes.

use crate::SchwarckApp;
use crate::board::{BoardDef, Slot};
use gpui::{AnyElement, AppContext, Context, Div, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_ui::*;
use std::cell::Cell;

/// Qué cambia un tirador: el de la derecha, el ancho; el de abajo, las filas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResizeAxis {
    Width,
    Height,
}

/// El arrastre del tirador de un widget.
#[derive(Clone)]
pub(crate) struct ResizingWidget {
    board: &'static BoardDef,
    id: String,
    axis: ResizeAxis,
    /// Dónde empezó el ratón y en qué tamaño (o fila) estaba.
    start: Cell<Option<f32>>,
    from: usize,
}

/// Lo que sigue al cursor mientras se cambia el tamaño.
struct ResizePreview {
    title: SharedString,
    p: Palette,
}

impl Render for ResizePreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        widget_resize_preview(self.title.clone(), self.p)
    }
}

/// La barra que sale arriba mientras se personaliza: la ayuda y «Restablecer», «Añadir widget» y
/// «Listo».
pub(crate) fn edit_banner(b: &'static BoardDef, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let key = b.key;
    let button = |what: &str, ico: IconName, label: &'static str, variant: BtnVariant| {
        let id = format!("board-{key}-{what}");
        let sel = id.clone();
        hero_button_icon(ElementId::Name(id.into()), ico, label, variant, p).debug_selector(move || sel)
    };
    div()
        .w_full()
        .rounded_full()
        .bg(p.glass)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .px_token(Space::L)
        .py_token(Space::S)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .child(icon(IconName::Grip, 14.0, p.accent_soft_fg))
                .child(div().text_xs().text_color(p.muted).child("Arrastra los widgets para ordenarlos; cambia su ancho y su alto desde su esquina o tirando de sus bordes.")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .child(button("reset", IconName::ArrowRotateLeft, "Restablecer", BtnVariant::Ghost).on_click(cx.listener(move |this, _ev, _w, cx| this.wb_reset(b, cx))))
                .child(button("add", IconName::Plus, "Añadir widget", BtnVariant::Secondary).on_click(cx.listener(move |this, _ev, w, cx| this.wb_open_gallery(b, w, cx))))
                .child(button("done", IconName::Check, "Listo", BtnVariant::Primary).on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(b, cx)))),
        )
}

/// La píldora de la esquina de un widget: mover antes y después, su ancho, sus filas y quitar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn edit_pill(b: &'static BoardDef, spec: &'static WidgetSpec, slot: &Slot, idx: usize, total: usize, narrow: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let sel = format!("board-sz-{}-{}", b.key, slot.id);
    let step = |dir: isize, ico: IconName, tip: &'static str, on: bool, cx: &mut Context<SchwarckApp>| {
        let id = slot.id.clone();
        icon_button(ElementId::Name(format!("{sel}-step{dir}").into()), ico, BtnVariant::Ghost, BtnSize::Xs, p)
            .tip(tip, p)
            .opacity(if on { 1.0 } else { 0.35 })
            .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_step(b, &id, dir, cx)))
    };
    let mut pill = div()
        .absolute()
        .top(px(10.0))
        .right(px(10.0))
        .rounded_full()
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .px_token(Space::Xs)
        .py_token(Space::Xs)
        .flex()
        .items_center()
        .gap(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(step(-1, IconName::ArrowLeft, "Mover antes", idx > 0, cx))
        .child(step(1, IconName::ArrowRight, "Mover después", idx + 1 < total, cx));
    if !narrow {
        let widths = spec.sizes.iter().map(|&sz| {
            let (id, s) = (slot.id.clone(), format!("{sel}-{sz}"));
            toggle_group_item_compact(ElementId::Name(s.clone().into()), sz.to_uppercase(), slot.size == sz, p)
                .debug_selector(move || s)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_resize(b, &id, sz, cx)))
                .into_any_element()
        });
        pill = pill.child(toggle_button_group(widths.collect(), p));
        // El alto en un solo botón, que da la vuelta: con los cinco anchos al lado no cabe otro grupo.
        let (rows, id, s) = (slot.rows(), slot.id.clone(), format!("{sel}-rows"));
        pill = pill.child(
            div()
                .id(ElementId::Name(s.clone().into()))
                .debug_selector(move || s)
                .h(px(BtnSize::Xs.height()))
                .px_token(Space::S)
                .rounded_full()
                .flex()
                .items_center()
                .gap(px(3.0))
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if rows > 1 { p.accent_soft_fg } else { p.muted })
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_tertiary))
                .child(icon(IconName::ArrowUpArrowDown, 11.0, if rows > 1 { p.accent_soft_fg } else { p.muted }))
                .child(rows.to_string())
                .tip(format!("Alto: {} de {MAX_WIDGET_ROWS}", if rows == 1 { "1 fila".to_string() } else { format!("{rows} filas") }), p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_set_rows(b, &id, rows % MAX_WIDGET_ROWS + 1, cx))),
        );
    }
    let id = slot.id.clone();
    pill.child(
        icon_button(ElementId::Name(format!("{sel}-rm").into()), IconName::Xmark, BtnVariant::DangerSoft, BtnSize::Xs, p)
            .tip("Quitar del tablero", p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_remove(b, &id, cx))),
    )
    .into_any_element()
}

/// El tirador de un borde: el derecho cambia el ancho; el de abajo, las filas.
pub(crate) fn resize_handle(b: &'static BoardDef, spec: &'static WidgetSpec, slot: &Slot, axis: ResizeAxis, p: Palette) -> Stateful<Div> {
    let title = SharedString::from(spec.title);
    let from = match axis {
        ResizeAxis::Width => spec.sizes.iter().position(|s| *s == slot.size).unwrap_or(0),
        ResizeAxis::Height => slot.rows() as usize - 1,
    };
    let sel = format!("board-rz-{}-{}-{axis:?}", b.key, slot.id);
    let bar = div()
        .id(ElementId::Name(sel.clone().into()))
        .debug_selector(move || sel)
        .absolute()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_drag(ResizingWidget { board: b, id: slot.id.clone(), axis, start: Cell::new(None), from }, move |_d, _pos, _w, cx| cx.new(|_| ResizePreview { title: title.clone(), p }))
        .flex()
        .items_center()
        .justify_center();
    let grip = div().rounded_full().bg(p.muted.opacity(0.45)).hover(move |s| s.bg(p.accent));
    let (thin, long, zone) = (px(4.0), px(40.0), px(14.0));
    match axis {
        ResizeAxis::Width => bar.top_12().bottom_4().right_0().w(zone).cursor_col_resize().child(grip.w(thin).h(long)),
        ResizeAxis::Height => bar.left_4().right_4().bottom_0().h(zone).cursor_row_resize().child(grip.w(long).h(thin)),
    }
}

/// A qué tamaño (o fila) lleva el ratón: un paso cada `step` píxeles, sin salirse de `len`.
fn step_to(from: usize, moved: f32, step: f32, len: usize) -> usize {
    (from as isize + (moved / step).round() as isize).clamp(0, len as isize - 1) as usize
}

impl SchwarckApp {
    /// Cambio de tamaño en vivo tirando del borde de un widget, en cualquier tablero.
    pub(crate) fn on_widget_resize_move(&mut self, ev: &gpui::DragMoveEvent<ResizingWidget>, _window: &mut Window, cx: &mut Context<Self>) {
        let drag = ev.drag(cx);
        let at: f32 = if drag.axis == ResizeAxis::Width { ev.event.position.x.into() } else { ev.event.position.y.into() };
        let moved = at - drag.start.get().unwrap_or(at);
        drag.start.set(drag.start.get().or(Some(at)));
        let (b, id, axis, from) = (drag.board, drag.id.clone(), drag.axis, drag.from);
        match axis {
            ResizeAxis::Width => {
                if let Some(size) = b.spec(&id).and_then(|w| w.sizes.get(step_to(from, moved, 105.0, w.sizes.len()))) {
                    self.wb_resize(b, &id, size, cx);
                }
            }
            ResizeAxis::Height => self.wb_set_rows(b, &id, step_to(from, moved, 150.0, MAX_WIDGET_ROWS as usize) as u16 + 1, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_a_border_moves_one_size_at_a_time() {
        assert_eq!([0.0, 60.0, 110.0, 400.0, 2000.0, -300.0].map(|d| step_to(1, d, 105.0, 5)), [1, 2, 2, 4, 4, 0]);
        assert_eq!([0.0, 160.0, 900.0, -10.0].map(|d| step_to(0, d, 150.0, 3)), [0, 1, 2, 0]);
    }
}
