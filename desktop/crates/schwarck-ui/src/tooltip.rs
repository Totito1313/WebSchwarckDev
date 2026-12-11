//! `Tooltip` de HeroUI para la app de escritorio: una pastilla pequeña sobre `--overlay` con el
//! texto en `text-xs` y, si hace falta, el atajo de teclado en un `Kbd` a la derecha.
//!
//! Se usa con [`Tip::tip`] / [`Tip::tip_kbd`] sobre cualquier `Stateful<Div>`, sobre todo en los
//! botones de solo icono, que sin él no dicen qué hacen. GPUI lo muestra tras una pausa al dejar el
//! ratón encima y lo quita al salir.

use gpui::{
    AppContext, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::fonts::UI_FONT;
use crate::tokens::Palette;

/// La vista del tooltip (GPUI pinta un `AnyView` en la capa de encima).
pub struct HeroTooltip {
    text: SharedString,
    kbd: Option<SharedString>,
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
                .gap(px(8.0))
                .max_w(px(320.0))
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(10.0))
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .shadow(p.overlay_shadow())
                .font_family(UI_FONT)
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(self.text.clone())
                .when_some(self.kbd.clone(), |d, k| {
                    d.child(
                        div()
                            .flex_none()
                            .px(px(5.0))
                            .rounded(px(6.0))
                            .bg(p.default_soft)
                            .text_size(px(11.0))
                            .text_color(p.muted)
                            .child(k),
                    )
                }),
        ))
    }
}

/// Añade un tooltip del kit. Solo uno por elemento (GPUI no admite dos).
pub trait Tip: Sized {
    fn tip(self, text: impl Into<SharedString>, p: Palette) -> Self;
    /// Con el atajo de teclado al lado (p. ej. `"Ctrl+K"`).
    fn tip_kbd(self, text: impl Into<SharedString>, kbd: impl Into<SharedString>, p: Palette) -> Self;
}

impl Tip for Stateful<Div> {
    fn tip(self, text: impl Into<SharedString>, p: Palette) -> Self {
        with_tip(self, text.into(), None, p)
    }

    fn tip_kbd(self, text: impl Into<SharedString>, kbd: impl Into<SharedString>, p: Palette) -> Self {
        with_tip(self, text.into(), Some(kbd.into()), p)
    }
}

fn with_tip(el: Stateful<Div>, text: SharedString, kbd: Option<SharedString>, p: Palette) -> Stateful<Div> {
    el.tooltip(move |_window, cx| cx.new(|_| HeroTooltip { text: text.clone(), kbd: kbd.clone(), p }).into())
}
