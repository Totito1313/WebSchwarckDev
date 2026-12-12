//! `PageHeader` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Incluye `stats(..)` para la tira responsiva de mini widgets bajo el título (Leads, Catálogo).

use crate::display::Stat;
use crate::tokens::{Palette, Space, TextStyle, UiTokenExt};
use gpui::{AnyElement, App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

#[derive(IntoElement)]
pub struct PageHeader {
    eyebrow: Option<SharedString>,
    title: SharedString,
    description: Option<SharedString>,
    actions: Vec<AnyElement>,
    stats: Vec<Stat>,
    stats_id: Option<SharedString>,
    view_w: f32,
    p: Palette,
}

impl PageHeader {
    pub fn new(title: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            eyebrow: None,
            title: title.into(),
            description: None,
            actions: Vec::new(),
            stats: Vec::new(),
            stats_id: None,
            view_w: 1280.0,
            p,
        }
    }

    pub fn eyebrow(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.eyebrow = Some(s);
        }
        self
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.description = Some(s);
        }
        self
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    pub fn actions(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions.extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Tira de mini widgets (`StatSize::Sm`) bajo el encabezado: una fila a >= 1100 px y dos
    /// columnas en ventanas estrechas, siempre con el mismo alto en cada fila.
    pub fn stats(mut self, id: impl Into<SharedString>, stats: Vec<Stat>, view_w: f32) -> Self {
        self.stats_id = Some(id.into());
        self.stats = stats;
        self.view_w = view_w;
        self
    }
}

impl RenderOnce for PageHeader {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let mut text = div().flex().min_w(px(0.0)).flex_col().gap_token(Space::Xs);
        if let Some(eyebrow) = self.eyebrow {
            text = text.child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(eyebrow),
            );
        }
        text = text.child(div().text_token(TextStyle::Display).text_color(p.fg).child(self.title));
        if let Some(desc) = self.description {
            text = text.child(
                div()
                    .max_w(px(672.0))
                    .text_token(TextStyle::Body)
                    .text_color(p.muted)
                    .child(desc),
            );
        }

        let mut head = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap_token(Space::L)
            .child(text);
        if !self.actions.is_empty() {
            head = head.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_token(Space::S)
                    .children(self.actions),
            );
        }

        if self.stats.is_empty() {
            return head;
        }

        let n = self.stats.len().max(1);
        let cols = if self.view_w >= 1100.0 { n } else { 2.min(n) };
        let mut strip = div()
            .w_full()
            .grid()
            .grid_cols(cols as u16)
            .gap_token(Space::M)
            .children(self.stats);
        if let Some(sid) = self.stats_id {
            strip = strip.debug_selector(move || sid.to_string());
        }

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_token(Space::L)
            .child(head)
            .child(strip)
    }
}
