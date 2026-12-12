//! `PageHeader` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`: la cabecera de
//! todas las pantallas y fichas. Enlace para volver, avatar, antetítulo, título con su etiqueta,
//! descripción, estado, acciones a la derecha y la tira de mini widgets (`stats`).

use crate::buttons::{BtnSize, BtnVariant, button};
use crate::display::Stat;
use crate::icons::IconName;
use crate::tokens::{Palette, Space, TextStyle, UiTokenExt};
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

type BackFn = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct PageHeader {
    back: Option<(SharedString, SharedString, BackFn)>,
    leading: Option<AnyElement>,
    eyebrow: Option<SharedString>,
    title: SharedString,
    badge: Option<AnyElement>,
    description: Option<SharedString>,
    below: Option<AnyElement>,
    actions: Vec<AnyElement>,
    stats: Vec<Stat>,
    stats_id: Option<SharedString>,
    view_w: f32,
    p: Palette,
}

impl PageHeader {
    pub fn new(title: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            back: None,
            leading: None,
            eyebrow: None,
            title: title.into(),
            badge: None,
            description: None,
            below: None,
            actions: Vec::new(),
            stats: Vec::new(),
            stats_id: None,
            view_w: 1280.0,
            p,
        }
    }

    /// Antetítulo pequeño. Siempre sale en mayúsculas, se escriba como se escriba.
    pub fn eyebrow(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.eyebrow = Some(s.to_uppercase().into());
        }
        self
    }

    /// Enlace para volver a la lista, encima del título (fichas).
    pub fn back(mut self, id: impl Into<SharedString>, label: impl Into<SharedString>, on_click: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.back = Some((id.into(), label.into(), Rc::new(on_click)));
        self
    }

    /// Avatar, logo o icono a la izquierda del título.
    pub fn leading(mut self, el: impl IntoElement) -> Self {
        self.leading = Some(el.into_any_element());
        self
    }

    /// Etiqueta al lado del título (el estado de una factura).
    pub fn badge(mut self, el: impl IntoElement) -> Self {
        self.badge = Some(el.into_any_element());
        self
    }

    /// Fila bajo la descripción (el selector de estado, unos chips).
    pub fn below(mut self, el: impl IntoElement) -> Self {
        self.below = Some(el.into_any_element());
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
        text = text.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_token(Space::M)
                .child(div().min_w(px(0.0)).text_token(TextStyle::Display).text_color(p.fg).child(self.title))
                .children(self.badge),
        );
        if let Some(desc) = self.description {
            text = text.child(
                div()
                    .max_w(px(672.0))
                    .text_token(TextStyle::Body)
                    .text_color(p.muted)
                    .child(desc),
            );
        }
        if let Some(below) = self.below {
            text = text.child(div().pt_token(Space::Xs).child(below));
        }
        let text = match self.leading {
            Some(lead) => div()
                .flex()
                .min_w(px(0.0))
                .items_center()
                .gap_token(Space::M)
                .child(div().flex_none().child(lead))
                .child(text)
                .into_any_element(),
            None => text.into_any_element(),
        };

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

        let back = self.back.map(|(id, label, cb)| {
            let sel = id.clone();
            button(id, label, BtnVariant::Ghost, BtnSize::Sm, Some(IconName::ArrowLeft), None, false, false, p)
                .debug_selector(move || sel.to_string())
                .ml(px(-Space::M.f32()))
                .self_start()
                .text_color(p.muted)
                .on_click(move |_ev, window, cx| cb(window, cx))
        });
        if self.stats.is_empty() {
            return match back {
                Some(b) => div().w_full().flex().flex_col().gap_token(Space::S).child(b).child(head),
                None => head,
            };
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
            .children(back)
            .child(head)
            .child(strip)
    }
}
