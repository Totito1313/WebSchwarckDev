//! `StatusPill` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra los puntos #9, #31 y #51 de `PLAN_UX_COMPONENTES.md`: siempre píldora con punto de color,
//! etiqueta, flecha, onda al pulsar y menú flotante unificado (`Menu`) — nunca un clic ciego que
//! da vueltas por los estados.

use crate::feedback::{Pressable, ripple_color};
use crate::icons::{IconName, icon};
use crate::overlays::{Menu, MenuItem, MenuPlacement};
use crate::tokens::{Palette, Radius, TextStyle, Tone, UiTokenExt};
use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

/// Opción de estado para [`StatusPill`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusOption {
    pub key: &'static str,
    pub label: &'static str,
    pub tone: Tone,
}

impl StatusOption {
    pub const fn new(key: &'static str, label: &'static str, tone: Tone) -> Self {
        Self { key, label, tone }
    }
}

type ToggleFn = Rc<dyn Fn(&mut Window, &mut App)>;
type PickStatusFn = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct StatusPill {
    id: SharedString,
    current: SharedString,
    current_override: Option<(&'static str, Tone)>,
    options: Vec<StatusOption>,
    open: bool,
    menu_seq: u64,
    placement: MenuPlacement,
    on_toggle: Option<ToggleFn>,
    on_pick: Option<PickStatusFn>,
    p: Palette,
}

impl StatusPill {
    pub fn new(
        id: impl Into<SharedString>,
        current: impl Into<SharedString>,
        options: &[StatusOption],
        p: Palette,
    ) -> Self {
        Self {
            id: id.into(),
            current: current.into(),
            current_override: None,
            options: options.to_vec(),
            open: false,
            menu_seq: 0,
            placement: MenuPlacement::BelowEnd,
            on_toggle: None,
            on_pick: None,
            p,
        }
    }

    /// Constructor cómodo desde tuplas `(&'static str, &'static str, Tone)`.
    pub fn from_tuples(
        id: impl Into<SharedString>,
        current: impl Into<SharedString>,
        choices: &[(&'static str, &'static str, Tone)],
        p: Palette,
    ) -> Self {
        let opts: Vec<StatusOption> = choices
            .iter()
            .map(|&(key, label, tone)| StatusOption { key, label, tone })
            .collect();
        Self {
            id: id.into(),
            current: current.into(),
            current_override: None,
            options: opts,
            open: false,
            menu_seq: 0,
            placement: MenuPlacement::BelowEnd,
            on_toggle: None,
            on_pick: None,
            p,
        }
    }

    /// Muestra una etiqueta y tono concretos cuando el estado actual es derivado (p. ej. «Caducada»)
    /// y no forma parte de las opciones elegibles en el menú.
    pub fn current_override(mut self, label: &'static str, tone: Tone) -> Self {
        self.current_override = Some((label, tone));
        self
    }

    /// Píldora de estado de solo lectura (sin menú), con el mismo aspecto que la interactiva.
    pub fn read_only(
        id: impl Into<SharedString>,
        label: &'static str,
        tone: Tone,
        p: Palette,
    ) -> Self {
        Self::new(id, "", &[], p).current_override(label, tone)
    }

    pub fn open(mut self, open: bool, seq: u64) -> Self {
        self.open = open;
        self.menu_seq = seq;
        self
    }

    pub fn placement(mut self, placement: MenuPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn on_pick(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for StatusPill {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let current = self.current;
        let (label, tone) = self.current_override.unwrap_or_else(|| {
            self.options
                .iter()
                .find(|o| o.key == current.as_ref())
                .or_else(|| self.options.first())
                .map(|o| (o.label, o.tone))
                .unwrap_or(("", Tone::Default))
        });

        let dot_color = if tone == Tone::Default { p.muted } else { p.tone_solid(tone) };
        let bg = if tone == Tone::Default { p.surface_tertiary } else { p.tone_soft_bg(tone) };
        let fg = if tone == Tone::Default { p.fg } else { p.tone_fg(tone) };
        let chev_c = if tone == Tone::Default { p.muted } else { fg };
        let interactive = self.on_toggle.is_some();

        let sel_id = format!("stm-{}", self.id);
        let sel_dbg = sel_id.clone();
        let mut pill = div()
            .id(ElementId::Name(sel_id.into()))
            .debug_selector(move || sel_dbg.clone())
            .flex_none()
            .h(px(28.0))
            .pl(px(10.0))
            .pr(px(if interactive { 6.0 } else { 10.0 }))
            .rounded_token(Radius::Pill)
            .flex()
            .items_center()
            .gap(px(6.0))
            .bg(bg)
            .text_token(TextStyle::Caption)
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(div().size(px(8.0)).flex_none().rounded_token(Radius::Pill).bg(dot_color))
            .child(label);

        if interactive {
            pill = pill
                .child(icon(IconName::ChevronDown, 12.0, chev_c))
                .cursor_pointer()
                .hover(|s| s.opacity(0.86))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .ripple(ripple_color(p), Radius::Pill.ripple());
            if let Some(cb) = self.on_toggle {
                pill = pill.on_click(move |_ev, window, cx| {
                    cx.stop_propagation();
                    cb(window, cx);
                });
            }
        }

        let mut wrap = div().relative().flex().items_center().self_start().flex_none().child(pill);
        if self.open {
            let options = self.options;
            let items: Vec<MenuItem> = options
                .iter()
                .map(|o| {
                    MenuItem::new(o.key, o.label)
                        .dot_tone(o.tone)
                        .selected(o.key == current.as_ref())
                })
                .collect();
            let mut menu = Menu::new(format!("stm-{}", self.id), self.menu_seq, p)
                .width(204.0)
                .flip_span(32.0)
                .placement(self.placement)
                .items(items);
            if let Some(pick_cb) = self.on_pick {
                menu = menu.on_pick(move |picked, window, cx| {
                    if let Some(opt) = options.iter().find(|o| o.key == picked) {
                        pick_cb(opt.key, window, cx);
                    }
                });
            }
            let anchor_box = match self.placement {
                MenuPlacement::BelowStart => div().absolute().top(px(28.0)).left_0().child(menu),
                _ => div().absolute().top(px(28.0)).right_0().child(menu),
            };
            wrap = wrap.child(anchor_box);
        }

        wrap
    }
}
