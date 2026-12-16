//! `ScrollArea` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Regla 5 de `PLAN_UX_COMPONENTES.md`: todo scroll horizontal o vertical pasa por aquí y SIEMPRE
//! aplica [`scroll_shadow`] en los bordes con contenido oculto.

use crate::feedback::{ScrollAxis, scroll_shadow};
use crate::tokens::{Palette, Radius, Space, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, ScrollHandle, StatefulInteractiveElement, Styled, Window, div, px,
};

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    axis: ScrollAxis,
    fade: Hsla,
    handle: Option<ScrollHandle>,
    max_height: Option<Pixels>,
    fill_height: bool,
    depth: Option<f32>,
    radius: Option<Radius>,
    gap: Option<Space>,
    wheel_to_horizontal: bool,
    children: Vec<AnyElement>,
}

impl ScrollArea {
    pub fn vertical(id: impl Into<ElementId>, fade: Hsla) -> Self {
        Self {
            id: id.into(),
            axis: ScrollAxis::Vertical,
            fade,
            handle: None,
            max_height: None,
            fill_height: false,
            depth: None,
            radius: None,
            gap: None,
            wheel_to_horizontal: false,
            children: Vec::new(),
        }
    }

    pub fn horizontal(id: impl Into<ElementId>, fade: Hsla) -> Self {
        Self {
            id: id.into(),
            axis: ScrollAxis::Horizontal,
            fade,
            handle: None,
            max_height: None,
            fill_height: false,
            depth: None,
            radius: None,
            gap: None,
            wheel_to_horizontal: false,
            children: Vec::new(),
        }
    }

    /// Convierte la rueda vertical en scroll horizontal cuando el ratón está encima de la tira.
    pub fn wheel_to_horizontal(mut self, yes: bool) -> Self {
        self.wheel_to_horizontal = yes;
        self
    }

    /// Atajo para scroll horizontal sobre el fondo de página (`p.bg`).
    pub fn horizontal_on_bg(id: impl Into<ElementId>, p: Palette) -> Self {
        Self::horizontal(id, p.bg)
    }

    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    pub fn max_height(mut self, max_h: Pixels) -> Self {
        self.max_height = Some(max_h);
        self
    }

    pub fn fill_height(mut self) -> Self {
        self.fill_height = true;
        self
    }

    pub fn shadow_depth(mut self, depth_px: f32) -> Self {
        self.depth = Some(depth_px);
        self
    }

    pub fn radius(mut self, radius: Radius) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn gap(mut self, space: Space) -> Self {
        self.gap = Some(space);
        self
    }

    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.children.push(el.into_any_element());
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children.extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let shadow_id = ElementId::Name(format!("{}-ss", self.id).into());
        let mut scroller = div().id(self.id).w_full().min_w(px(0.0));

        scroller = match self.axis {
            ScrollAxis::Vertical => scroller.overflow_y_scroll().flex().flex_col(),
            ScrollAxis::Horizontal => scroller.max_w_full().overflow_x_scroll().flex().items_stretch(),
        };

        if let Some(gap) = self.gap {
            scroller = scroller.gap_token(gap);
        }
        if let Some(mh) = self.max_height {
            scroller = scroller.max_h(mh);
        }
        if self.fill_height {
            scroller = scroller.flex_1().h_full().min_h(px(0.0));
        }
        if let Some(r) = self.radius {
            scroller = scroller.rounded_token(r);
        }
        scroller = scroller.when_some(self.handle.as_ref(), |d, h| d.track_scroll(h));
        scroller = scroller.children(self.children);

        let mut wrapped = scroll_shadow(shadow_id, scroller, self.axis, self.fade)
            .wheel_to_horizontal(self.wheel_to_horizontal);
        if let Some(h) = self.handle.as_ref() {
            wrapped = wrapped.handle(h);
        }
        if let Some(d) = self.depth {
            wrapped = wrapped.depth(d);
        }
        if let Some(r) = self.radius {
            wrapped = wrapped.rounded(r.f32());
        }
        wrapped
    }
}
