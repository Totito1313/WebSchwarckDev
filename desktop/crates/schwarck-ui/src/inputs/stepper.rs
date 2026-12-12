//! `Stepper` numérico cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra el punto #40 de `PLAN_UX_COMPONENTES.md`: un único stepper con atributos cerrados que
//! nunca se estira al ancho de su tarjeta (`self_start().flex_none()`), sin depender de teclas.

use crate::controls::stepper_btn;
use crate::icons::IconName;
use crate::tokens::{ControlSize, Palette, Radius, Space, TextStyle, UiTokenExt};
use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

type StepFn = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Stepper {
    id: SharedString,
    label: Option<SharedString>,
    value: SharedString,
    suffix: Option<SharedString>,
    description: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    can_decrement: bool,
    can_increment: bool,
    on_decrement: Option<StepFn>,
    on_increment: Option<StepFn>,
    p: Palette,
}

impl Stepper {
    pub fn new(id: impl Into<SharedString>, value: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            id: id.into(),
            label: None,
            value: value.into(),
            suffix: None,
            description: None,
            size: ControlSize::Md,
            disabled: false,
            can_decrement: true,
            can_increment: true,
            on_decrement: None,
            on_increment: None,
            p,
        }
    }

    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.label = Some(s);
        }
        self
    }

    pub fn suffix(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.suffix = Some(s);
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

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }

    pub fn can_decrement(mut self, yes: bool) -> Self {
        self.can_decrement = yes;
        self
    }

    pub fn can_increment(mut self, yes: bool) -> Self {
        self.can_increment = yes;
        self
    }

    pub fn on_decrement(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_decrement = Some(Rc::new(f));
        self
    }

    pub fn on_increment(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_increment = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let dec_enabled = !self.disabled && self.can_decrement;
        let inc_enabled = !self.disabled && self.can_increment;

        let mut dec = stepper_btn(ElementId::Name(format!("{}-dec", self.id).into()), IconName::Minus, p);
        if dec_enabled {
            if let Some(cb) = self.on_decrement {
                dec = dec.on_click(move |_ev, window, cx| cb(window, cx));
            }
        } else {
            dec = dec.opacity(0.35).cursor_default();
        }

        let mut inc = stepper_btn(ElementId::Name(format!("{}-inc", self.id).into()), IconName::Plus, p);
        if inc_enabled {
            if let Some(cb) = self.on_increment {
                inc = inc.on_click(move |_ev, window, cx| cb(window, cx));
            }
        } else {
            inc = inc.opacity(0.35).cursor_default();
        }

        let display: SharedString = match self.suffix {
            Some(suf) => format!("{} {}", self.value, suf).into(),
            None => self.value,
        };

        let min_value_w = match self.size {
            ControlSize::Sm => 48.0,
            ControlSize::Md => 64.0,
            ControlSize::Lg => 80.0,
        };

        let pill = div()
            .self_start()
            .flex_none()
            .min_h(self.size.height_px())
            .p_token(Space::Xs)
            .rounded_token(Radius::Pill)
            .bg(p.surface_tertiary)
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(dec)
            .child(
                div()
                    .min_w(px(min_value_w))
                    .px_token(Space::Xs)
                    .text_center()
                    .text_token(TextStyle::BodyStrong)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(p.fg)
                    .child(display),
            )
            .child(inc);

        let mut col = div().flex().flex_col().items_start().gap(px(6.0));
        if self.disabled {
            col = col.opacity(0.5);
        }
        if let Some(lbl) = self.label {
            col = col.child(
                div()
                    .text_token(TextStyle::Caption)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(lbl),
            );
        }
        col = col.child(pill);
        if let Some(desc) = self.description {
            col = col.child(div().text_token(TextStyle::Caption).text_color(p.muted).child(desc));
        }
        col
    }
}
