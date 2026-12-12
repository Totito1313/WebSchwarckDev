//! `Card` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Sustituye `hero_card` con estilos encadenados desde fuera y las tarjetas propias de cada vista
//! (como `card()` en `negocio_view.rs`).

use crate::icons::{IconName, icon};
use crate::tokens::{Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::{AnyElement, App, Div, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

/// Icono dentro de su cuadro redondeado: el de las tarjetas, las filas y los mini widgets. Sin tono,
/// va en gris; con tono, en su color suave.
pub fn icon_tile(ico: IconName, side: f32, tone: Option<Tone>, p: Palette) -> Div {
    let (bg, fg) = match tone {
        Some(t) => (p.tone_soft_bg(t), p.tone_fg(t)),
        None => (p.surface_secondary, p.muted),
    };
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((side * 0.35).min(Radius::Card.f32())))
        .bg(bg)
        .child(icon(ico, (side * 0.45).max(14.0), fg))
}

/// Cabecera de una tarjeta: lo mismo en [`Card`], en [`panel`] y en los paneles con icono.
pub fn panel_head(lead: Option<AnyElement>, title: impl Into<SharedString>, desc: Option<SharedString>, action: Option<AnyElement>, p: Palette) -> Div {
    let mut text = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_token(TextStyle::BodyStrong).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()));
    if let Some(d) = desc.filter(|d| !d.is_empty()) {
        text = text.child(div().text_token(TextStyle::Caption).text_color(p.muted).child(d));
    }
    let mut head = div().w_full().flex().justify_between().gap_token(Space::M);
    head = if lead.is_some() { head.items_center() } else { head.items_start() };
    head.children(lead).child(text).children(action.map(|a| div().flex_none().child(a)))
}

/// `Panel`: la tarjeta con cabecera de las fichas y los formularios. Su contenido crece con ella.
pub fn panel(title: impl Into<SharedString>, desc: Option<String>, action: Option<AnyElement>, content: impl IntoElement, p: Palette) -> Div {
    panel_with(panel_head(None, title, desc.map(Into::into), action, p), content, p)
}

/// [`panel`] con un icono delante del título.
pub fn icon_panel(ico: IconName, tone: Option<Tone>, title: impl Into<SharedString>, desc: impl Into<SharedString>, action: Option<AnyElement>, content: impl IntoElement, p: Palette) -> Div {
    let lead = icon_tile(ico, 40.0, tone, p).into_any_element();
    panel_with(panel_head(Some(lead), title, Some(desc.into()), action, p), content, p)
}

fn panel_with(head: Div, content: impl IntoElement, p: Palette) -> Div {
    div()
        .min_w(px(0.0))
        .rounded_token(Radius::Panel)
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .p_token(Space::L)
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .child(head)
        .child(div().flex().flex_1().flex_col().gap_token(Space::Xs).min_w(px(0.0)).child(content))
}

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
            box_el = box_el.child(panel_head(None, title, desc, action, p));
        }

        box_el.children(self.children)
    }
}
