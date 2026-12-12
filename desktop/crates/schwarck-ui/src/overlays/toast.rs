//! `Toast` HeroUI v3 cerrado (`#[derive(IntoElement)]` + `RenderOnce`) para toda la aplicación.
//! - Superficie flotante `p.overlay`, borde fino, `overlay_shadow`, radio `Radius::Panel` (20 px).
//! - Insignia circular de estado (`28×28`) con icono `@gravity-ui/icons` (cero emojis).
//! - Título `BodyStrong`, cuerpo opcional `Caption`, acción opcional en píldora y pista de tiempo
//!   estrictamente DENTRO del relleno de la tarjeta (nunca recortada por el radio exterior).

use crate::buttons::{BtnSize, BtnVariant, button};
use crate::components::TOAST_MS;
use crate::icons::{IconName, icon};
use crate::motion::{animate_toast_enter, ease_out_fluid};
use crate::tokens::{Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::{
    Animation, AnimationExt, App, Div, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    relative,
};
use std::rc::Rc;
use std::time::Duration;

type ToastActionFn = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Toast {
    seq: u64,
    tone: Tone,
    title: SharedString,
    body: Option<SharedString>,
    action: Option<(SharedString, ToastActionFn)>,
    duration_ms: u64,
    leaving: bool,
    p: Palette,
}

impl Toast {
    pub fn new(seq: u64, title: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            seq,
            tone: Tone::Default,
            title: title.into(),
            body: None,
            action: None,
            duration_ms: TOAST_MS,
            leaving: false,
            p,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        let s: SharedString = body.into();
        if !s.is_empty() {
            self.body = Some(s);
        }
        self
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(on_click)));
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = ms.max(800);
        self
    }

    pub fn leaving(mut self, leaving: bool) -> Self {
        self.leaving = leaving;
        self
    }

    fn build_card(self) -> Div {
        let p = self.p;
        let ico = match self.tone {
            Tone::Success => IconName::CircleCheck,
            Tone::Warning => IconName::TriangleExclamation,
            Tone::Danger => IconName::CircleExclamation,
            _ => IconName::CircleInfo,
        };
        let fg = match self.tone {
            Tone::Default => p.fg,
            t => p.tone_fg(t),
        };
        let badge_bg = p.tone_soft_bg(self.tone);
        let fill_color = match self.tone {
            Tone::Default => p.muted.opacity(0.65),
            t => p.tone_solid(t).opacity(0.75),
        };

        let mut text_col = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().text_token(TextStyle::BodyStrong).text_color(p.fg).child(self.title));
        if let Some(body) = self.body {
            text_col = text_col.child(div().text_token(TextStyle::Caption).text_color(p.muted).child(body));
        }

        let mut top_row = div()
            .flex()
            .items_center()
            .gap_token(Space::M)
            .child(
                div()
                    .flex_none()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_token(Radius::Pill)
                    .bg(badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(ico, 15.0, fg)),
            )
            .child(text_col);

        if let Some((act_label, cb)) = self.action {
            let btn = button(
                ElementId::Name(format!("toast-act-{}", self.seq).into()),
                act_label,
                BtnVariant::Secondary,
                BtnSize::Xs,
                None,
                None,
                false,
                false,
                p,
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_ev, window, cx| {
                cx.stop_propagation();
                cb(window, cx);
            });
            top_row = top_row.child(div().flex_none().child(btn));
        }

        let fill = div()
            .h_full()
            .rounded_token(Radius::Pill)
            .bg(fill_color)
            .with_animation(
                ElementId::Name(format!("toast-timer-{}", self.seq).into()),
                Animation::new(Duration::from_millis(self.duration_ms)),
                |this, delta| this.w(relative(1.0 - delta)),
            );
        let track = div()
            .w_full()
            .h(px(3.0))
            .rounded_token(Radius::Pill)
            .bg(p.surface_tertiary)
            .overflow_hidden()
            .child(fill);

        div()
            .min_w(px(280.0))
            .max_w(px(420.0))
            .rounded(px(20.0))
            .bg(p.overlay)
            .border_1()
            .border_color(p.border.opacity(0.6))
            .shadow(p.overlay_shadow())
            .px_token(Space::L)
            .pt_token(Space::M)
            .pb(px(10.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(top_row)
            .child(track)
    }
}

impl RenderOnce for Toast {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let seq = self.seq;
        let leaving = self.leaving;
        let card = self.build_card();
        if leaving {
            card.with_animation(
                ElementId::Name(format!("toast-out-{seq}").into()),
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_fluid),
                |this, delta| this.opacity(1.0 - delta).mb(px(-10.0 * delta)),
            )
            .into_any_element()
        } else {
            animate_toast_enter(ElementId::Name(format!("toast-{seq}").into()), card).into_any_element()
        }
    }
}
