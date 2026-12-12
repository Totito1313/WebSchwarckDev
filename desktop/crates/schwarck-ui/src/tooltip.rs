//! `Tooltip` de HeroUI para la app de escritorio: una pastilla pequeña sobre `--overlay` con el
//! texto en `TextStyle::Caption`.
//!
//! Se usa con [`Tip::tip`] sobre cualquier `Stateful<Div>`, sobre todo en los botones de solo
//! icono, que sin él no dicen qué hacen. GPUI lo muestra tras una pausa al dejar el ratón encima
//! y lo quita al salir.

use gpui::{
    AppContext, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::fonts::UI_FONT;
use crate::tokens::{Palette, Radius, Space, TextStyle, UiTokenExt};

/// La vista del tooltip (GPUI pinta un `AnyView` en la capa de encima).
pub struct HeroTooltip {
    text: SharedString,
    p: Palette,
}

impl Render for HeroTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        // Margen para que no quede pegado al cursor. Aparece con un fundido corto y sube 4 px.
        div().pl(px(6.0)).pt(px(10.0)).child(crate::motion::animate_tooltip_fade(
            "hero-tip",
            div()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .max_w(px(320.0))
                .px(px(10.0))
                .py(px(5.0))
                .rounded_token(Radius::Control)
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .shadow(p.overlay_shadow())
                .font_family(UI_FONT)
                .text_token(TextStyle::Caption)
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(self.text.clone()),
        ))
    }
}

/// Añade un tooltip del kit. Solo uno por elemento (GPUI no admite dos).
pub trait Tip: Sized {
    fn tip(self, text: impl Into<SharedString>, p: Palette) -> Self;
}

impl Tip for Stateful<Div> {
    fn tip(self, text: impl Into<SharedString>, p: Palette) -> Self {
        let text: SharedString = text.into();
        self.tooltip(move |_window, cx| cx.new(|_| HeroTooltip { text: text.clone(), p }).into())
    }
}
