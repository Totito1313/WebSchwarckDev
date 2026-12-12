//! `SpanBar`: algo que va de un día a otro. La línea se llena con el tiempo que ya pasó, hoy lleva
//! su raya y cada cosa que cae dentro es un punto: de color si ya está hecha, gris si falta.

use crate::tokens::{Palette, Space, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{App, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px, relative};

#[derive(IntoElement)]
pub struct SpanBar {
    from: SharedString,
    to: SharedString,
    /// La parte del tiempo que ya pasó y lo que se dice de ella.
    now: f32,
    caption: SharedString,
    marks: Vec<(f32, bool)>,
    color: Hsla,
    p: Palette,
}

impl SpanBar {
    /// `now` va de 0 (no ha empezado) a 1 (terminó).
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, now: f32, color: Hsla, p: Palette) -> Self {
        Self { from: from.into(), to: to.into(), now: if now.is_finite() { now.clamp(0.0, 1.0) } else { 0.0 }, caption: SharedString::default(), marks: Vec::new(), color, p }
    }

    /// Lo que se lee en el centro, entre los dos días: «Día 10 de 28».
    pub fn caption(mut self, text: impl Into<SharedString>) -> Self {
        self.caption = text.into();
        self
    }

    /// Los puntos: dónde cae cada uno (0 a 1) y si ya está hecho.
    pub fn marks(mut self, marks: Vec<(f32, bool)>) -> Self {
        self.marks = marks;
        self
    }
}

impl RenderOnce for SpanBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (p, color) = (self.p, self.color);
        let at = |x: f32| relative(x.clamp(0.0, 1.0));
        let mut line = div()
            .relative()
            .w_full()
            .h_full()
            .child(div().absolute().left_0().right_0().top(px(7.0)).h(px(6.0)).rounded_full().bg(p.surface_tertiary))
            .child(div().absolute().left_0().top(px(7.0)).h(px(6.0)).w(at(self.now)).rounded_full().bg(color.opacity(0.35)));
        for (x, done) in self.marks {
            // El borde del color de la tarjeta separa los puntos que caen casi juntos.
            line = line.child(div().absolute().left(at(x)).top(px(4.0)).ml(px(-6.0)).size(px(12.0)).rounded_full().border_2().border_color(p.surface).bg(if done { color } else { p.muted }));
        }
        let running = self.now > 0.0 && self.now < 1.0;
        line = line.when(running, |d| d.child(div().absolute().left(at(self.now)).top_0().ml(px(-1.0)).w(px(2.0)).h_full().rounded_full().bg(p.fg)));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_token(Space::Xs)
            .child(div().w_full().h(px(20.0)).px(px(6.0)).child(line))
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_between()
                    .gap_token(Space::S)
                    .text_xs()
                    .text_color(p.muted)
                    .child(self.from)
                    .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(self.caption))
                    .child(self.to),
            )
    }
}
