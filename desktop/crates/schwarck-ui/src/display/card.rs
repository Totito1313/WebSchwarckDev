//! `Card` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Sustituye `hero_card` con estilos encadenados desde fuera y las tarjetas propias de cada vista
//! (como `card()` en `negocio_view.rs`).

use crate::tokens::{Palette, Radius, Space, TextStyle, UiTokenExt};
use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

/// Variantes de superficie admitidas por [`Card`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardSurface {
    /// Superficie principal (`p.surface`) con sombra suave.
    #[default]
    Default,
    /// Superficie secundaria (`p.surface_secondary`) para bloques anidados.
    Secondary,
    /// Transparente con borde hairline (`p.border`) sin sombra.
    Outline,
}

#[derive(IntoElement)]
pub struct Card {
    variant: CardSurface,
    padding: Space,
    gap: Space,
    radius: Radius,
    fill_height: bool,
    header: Option<(SharedString, Option<SharedString>, Option<AnyElement>)>,
    children: Vec<AnyElement>,
    p: Palette,
}

impl Card {
    pub fn new(p: Palette) -> Self {
        Self {
            variant: CardSurface::Default,
            padding: Space::L,
            gap: Space::M,
            radius: Radius::Panel,
            fill_height: false,
            header: None,
            children: Vec::new(),
            p,
        }
    }

    pub fn variant(mut self, variant: CardSurface) -> Self {
        self.variant = variant;
        self
    }

    pub fn padding(mut self, pad: Space) -> Self {
        self.padding = pad;
        self
    }

    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = gap;
        self
    }

    pub fn radius(mut self, radius: Radius) -> Self {
        self.radius = radius;
        self
    }

    /// Rellena todo el alto que le dé su fila o contenedor padre (evita huecos negros debajo).
    pub fn fill_height(mut self) -> Self {
        self.fill_height = true;
        self
    }

    /// Cabecera estándar de tarjeta: título, descripción opcional y acción opcional a la derecha.
    pub fn header(
        mut self,
        title: impl Into<SharedString>,
        description: Option<SharedString>,
        action: Option<AnyElement>,
    ) -> Self {
        self.header = Some((title.into(), description, action));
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

impl RenderOnce for Card {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let mut box_el = div()
            .w_full()
            .min_w(px(0.0))
            .rounded_token(self.radius)
            .p_token(self.padding)
            .flex()
            .flex_col()
            .gap_token(self.gap);

        if self.fill_height {
            box_el = box_el.h_full();
        }

        box_el = match self.variant {
            CardSurface::Default => box_el.bg(p.surface).shadow(p.surface_shadow()),
            CardSurface::Secondary => box_el.bg(p.surface_secondary).shadow(p.surface_shadow()),
            CardSurface::Outline => box_el.bg(Palette::transparent()).border_1().border_color(p.border),
        };

        if let Some((title, desc, action)) = self.header {
            let mut left = div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_token(TextStyle::BodyStrong).font_weight(gpui::FontWeight::SEMIBOLD).text_color(p.fg).child(title));
            if let Some(d) = desc {
                if !d.is_empty() {
                    left = left.child(div().text_token(TextStyle::Caption).text_color(p.muted).child(d));
                }
            }
            let mut hdr = div()
                .w_full()
                .flex()
                .items_start()
                .justify_between()
                .gap_token(Space::M)
                .child(left);
            if let Some(act) = action {
                hdr = hdr.child(div().flex_none().child(act));
            }
            box_el = box_el.child(hdr);
        }

        box_el.children(self.children)
    }
}
