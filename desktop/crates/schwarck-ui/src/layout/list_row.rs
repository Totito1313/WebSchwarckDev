//! La fila de una lista: lo que va delante (un icono, una foto, unas iniciales), el título con su
//! línea de detalle y, a la derecha, la etiqueta, la cifra o los botones. Es la misma en las fichas
//! de cliente y proyecto, en Archivos, en Páginas, en los widgets y en el Portal.

use crate::feedback::Pressable;
use crate::tokens::{Palette, Radius, Space, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use std::rc::Rc;

type ClickFn = Rc<dyn Fn(&mut Window, &mut App)>;

/// Título y detalle en dos líneas que se cortan con «…». Sin detalle, solo el título.
pub fn row_text(title: impl Into<SharedString>, detail: impl Into<SharedString>, p: Palette) -> Div {
    let detail: SharedString = detail.into();
    div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title.into()))
        .when(!detail.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(detail)))
}

/// Un texto suelto en gris: lo que dice un panel cuando no tiene nada que enseñar.
pub fn muted_text(text: impl Into<SharedString>, p: Palette) -> Div {
    div().text_sm().text_color(p.muted).child(text.into())
}

/// Un dato de una ficha: cómo se llama a la izquierda y lo que vale a la derecha.
pub fn detail_row(label: impl Into<SharedString>, value: impl IntoElement, p: Palette) -> Div {
    div()
        .w_full()
        .min_h(px(36.0))
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::M)
        .text_sm()
        .text_color(p.fg)
        .child(div().flex_none().text_color(p.muted).child(label.into()))
        .child(div().min_w(px(0.0)).flex().justify_end().text_right().child(value))
}

#[derive(IntoElement)]
pub struct ListRow {
    id: SharedString,
    lead: Option<AnyElement>,
    title: SharedString,
    detail: SharedString,
    struck: bool,
    trailing: Vec<AnyElement>,
    on_click: Option<ClickFn>,
    p: Palette,
}

impl ListRow {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, p: Palette) -> Self {
        Self { id: id.into(), lead: None, title: title.into(), detail: SharedString::default(), struck: false, trailing: Vec::new(), on_click: None, p }
    }

    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.detail = text.into();
        self
    }

    pub fn lead(mut self, el: impl IntoElement) -> Self {
        self.lead = Some(el.into_any_element());
        self
    }

    /// Tachada y apagada: una tarea hecha.
    pub fn struck(mut self, yes: bool) -> Self {
        self.struck = yes;
        self
    }

    /// Lo de la derecha, en orden. Nunca se encoge: el título se corta antes.
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing.push(div().flex_none().child(el).into_any_element());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let text = if self.struck {
            div().flex_1().min_w(px(0.0)).truncate().text_sm().text_color(p.muted).line_through().child(self.title)
        } else {
            row_text(self.title, self.detail, p)
        };
        let sel = self.id.clone();
        let row = div()
            .id(ElementId::Name(self.id))
            .debug_selector(move || sel.to_string())
            .w_full()
            .flex()
            .items_center()
            .gap_token(Space::M)
            .rounded_token(Radius::Card)
            .p_token(Space::S)
            .children(self.lead.map(|l| div().flex_none().child(l)))
            .child(text)
            .children(self.trailing);
        match self.on_click {
            Some(cb) => row
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_secondary))
                .on_click(move |_ev, window, cx| cb(window, cx))
                .pressable(None, Radius::Card.ripple(), p)
                .into_any_element(),
            None => row.into_any_element(),
        }
    }
}
