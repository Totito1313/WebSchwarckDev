//! `Stat` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra el punto #33 de `PLAN_UX_COMPONENTES.md` y sustituye `hours.rs::stat_card` y
//! `shared::mini_stats` por un solo componente tipado con tamaños `Sm`, `Md` y `Lg`.

use crate::components::{sw_figure, trend_chip};
use crate::display::icon_tile;
use crate::feedback::{Pressable, ripple_color};
use crate::icons::{IconName, icon};
use crate::tokens::{Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

/// Tamaños oficiales de [`Stat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatSize {
    /// Tarjeta compacta para la tira de mini widgets bajo `PageHeader` (Leads, Catálogo).
    Sm,
    /// Tarjeta estándar de métrica con cifra `sw_figure` (Horas, Clientes, Proyectos).
    #[default]
    Md,
    /// Métrica destacada con cifra grande y tendencia.
    Lg,
}

type ClickFn = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Stat {
    label: SharedString,
    value: SharedString,
    hint: Option<SharedString>,
    tone: Option<Tone>,
    icon: Option<IconName>,
    trend: Option<(f64, bool)>,
    size: StatSize,
    fill_height: bool,
    on_click: Option<(ElementId, ClickFn)>,
    p: Palette,
}

impl Stat {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            hint: None,
            tone: None,
            icon: None,
            trend: None,
            size: StatSize::Md,
            fill_height: true,
            on_click: None,
            p,
        }
    }

    pub fn hint(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.hint = Some(s);
        }
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn tone_opt(mut self, tone: Option<Tone>) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }

    pub fn trend(mut self, delta: f64, up_is_good: bool) -> Self {
        self.trend = Some((delta, up_is_good));
        self
    }

    pub fn size(mut self, size: StatSize) -> Self {
        self.size = size;
        self
    }

    pub fn fill_height(mut self, yes: bool) -> Self {
        self.fill_height = yes;
        self
    }

    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some((id.into(), Rc::new(f)));
        self
    }
}

impl RenderOnce for Stat {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let val_color = self.tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);

        // Los pequeños llevan su icono en un cuadro a la izquierda y la cifra encima de la etiqueta.
        if self.size == StatSize::Sm
            && let Some(ico) = self.icon
        {
            let mut text = div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .child(div().truncate().text_token(TextStyle::Title).text_color(val_color).child(self.value))
                .child(div().truncate().text_token(TextStyle::Caption).text_color(p.muted).child(self.label));
            if let Some(hint) = self.hint {
                text = text.child(div().truncate().text_token(TextStyle::Caption).text_color(p.muted).child(hint));
            }
            let mut body = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap_token(Space::M)
                .px_token(Space::L)
                .py_token(Space::M)
                .rounded_token(Radius::Card)
                .bg(p.surface)
                .shadow(p.surface_shadow())
                .border_1()
                .border_color(p.border.opacity(0.5))
                .child(icon_tile(ico, 36.0, self.tone, p))
                .child(text);
            if self.fill_height {
                body = body.h_full();
            }
            return clickable(body, self.on_click, Radius::Card, p);
        }

        let mut head = div()
            .w_full()
            .flex()
            .items_start()
            .justify_between()
            .gap_token(Space::S)
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_token(TextStyle::Caption)
                    .font_weight(if self.size == StatSize::Sm { FontWeight::NORMAL } else { FontWeight::SEMIBOLD })
                    .text_color(p.muted)
                    .child(if self.size == StatSize::Sm { self.label } else { self.label.to_uppercase().into() }),
            );
        if let Some(ico) = self.icon {
            head = head.child(div().flex_none().child(icon(ico, 16.0, p.muted)));
        }

        let value_el = match self.size {
            StatSize::Sm => div()
                .truncate()
                .text_token(TextStyle::Title)
                .text_color(val_color)
                .child(self.value),
            StatSize::Md => sw_figure(self.value, 34.0, val_color).truncate(),
            StatSize::Lg => sw_figure(self.value, 40.0, val_color).truncate(),
        };

        let (radius, pad_x, pad_y, gap) = match self.size {
            StatSize::Sm => (Radius::Card, Space::L, Space::M, Space::Xs.px()),
            StatSize::Md => (Radius::Panel, Space::L, Space::L, Space::S.px()),
            StatSize::Lg => (Radius::Panel, Space::Xl, Space::L, Space::S.px()),
        };

        let mut body = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(gap)
            .px_token(pad_x)
            .py_token(pad_y)
            .rounded_token(radius)
            .bg(p.surface)
            .shadow(p.surface_shadow())
            .child(head)
            .child(value_el);

        if self.size == StatSize::Sm {
            body = body.border_1().border_color(p.border.opacity(0.6));
        }
        if self.fill_height {
            body = body.h_full();
        }

        if let Some((delta, up_is_good)) = self.trend {
            let lbl = self.hint.as_deref();
            body = body.child(trend_chip(delta, up_is_good, lbl, p));
        } else if let Some(hint) = self.hint {
            body = body.child(div().truncate().text_token(TextStyle::Caption).text_color(p.muted).child(hint));
        }

        clickable(body, self.on_click, radius, p)
    }
}

/// Deja pulsable una tarjeta de cifra, si tiene a dónde ir.
fn clickable(body: Div, on_click: Option<(ElementId, ClickFn)>, radius: Radius, p: Palette) -> AnyElement {
    let Some((id, cb)) = on_click else { return body.into_any_element() };
    let hover_bg = p.card_hover();
    body.id(id)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(hover_bg).opacity(0.92))
        .ripple(ripple_color(p), radius.ripple())
        .on_click(move |_ev, window, cx| cb(window, cx))
        .into_any_element()
}
