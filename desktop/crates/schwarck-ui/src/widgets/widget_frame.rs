//! [`WidgetFrame`]: el marco de un widget según su tamaño. Dibuja con [`widget_pro`], el mismo doble
//! marco de toda la app, así no hay dos estilos de tarjeta; en el más estrecho quita la descripción.

use crate::components::widget_pro;
use crate::tokens::Palette;
use crate::widgets::WidgetSize;
use gpui::{AnyElement, App, IntoElement, RenderOnce, SharedString, Styled, Window};

#[derive(IntoElement)]
pub struct WidgetFrame {
    title: SharedString,
    description: Option<SharedString>,
    size: WidgetSize,
    flush: bool,
    action: Option<AnyElement>,
    body: AnyElement,
    p: Palette,
}

impl WidgetFrame {
    pub fn new(title: impl Into<SharedString>, size: WidgetSize, body: impl IntoElement, p: Palette) -> Self {
        Self { title: title.into(), description: None, size, flush: false, action: None, body: body.into_any_element(), p }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into()).filter(|s| !s.is_empty());
        self
    }

    /// Menos relleno, para listas cuyas filas ya llevan el suyo.
    pub fn flush(mut self, yes: bool) -> Self {
        self.flush = yes;
        self
    }

    pub fn action(mut self, el: Option<AnyElement>) -> Self {
        self.action = el;
        self
    }
}

impl RenderOnce for WidgetFrame {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let description = self.description.filter(|_| self.size != WidgetSize::Xs);
        widget_pro(self.title, description, self.action, self.flush, self.body, self.p).flex_1()
    }
}
