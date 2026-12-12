//! `SplitButton` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra el punto #57 de `PLAN_UX_COMPONENTES.md`: acción principal a la izquierda + separador +
//! flecha desplegable a la derecha con su [`Menu`] flotante anclado.

use crate::buttons::{BtnSize, BtnVariant, group_segment_left, group_segment_right, split_button_shell};
use crate::icons::IconName;
use crate::overlays::{Menu, MenuItem, MenuPlacement};
use crate::tokens::{ControlSize, Palette};
use crate::tooltip::Tip;
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

type ActionFn = Rc<dyn Fn(&mut Window, &mut App)>;
type PickFn = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SplitButton {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    variant: BtnVariant,
    size: ControlSize,
    chevron_tip: Option<SharedString>,
    open: bool,
    menu_seq: u64,
    menu_width: f32,
    menu_heading: Option<SharedString>,
    placement: MenuPlacement,
    items: Vec<MenuItem>,
    on_primary: Option<ActionFn>,
    on_toggle: Option<ActionFn>,
    on_pick: Option<PickFn>,
    p: Palette,
}

impl SplitButton {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            variant: BtnVariant::Primary,
            size: ControlSize::Sm,
            chevron_tip: None,
            open: false,
            menu_seq: 0,
            menu_width: 240.0,
            menu_heading: None,
            placement: MenuPlacement::BelowEnd,
            items: Vec::new(),
            on_primary: None,
            on_toggle: None,
            on_pick: None,
            p,
        }
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }

    pub fn variant(mut self, variant: BtnVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn chevron_tip(mut self, text: impl Into<SharedString>) -> Self {
        self.chevron_tip = Some(text.into());
        self
    }

    pub fn open(mut self, open: bool, seq: u64) -> Self {
        self.open = open;
        self.menu_seq = seq;
        self
    }

    pub fn menu_width(mut self, w: f32) -> Self {
        self.menu_width = w;
        self
    }

    pub fn menu_heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.menu_heading = Some(heading.into());
        self
    }

    pub fn placement(mut self, placement: MenuPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn menu_items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }

    pub fn on_primary(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_primary = Some(Rc::new(f));
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn on_pick(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let btn_size = match self.size {
            ControlSize::Sm => BtnSize::Sm,
            ControlSize::Md => BtnSize::Md,
            ControlSize::Lg => BtnSize::Lg,
        };
        let on_primary_tone = matches!(self.variant, BtnVariant::Primary | BtnVariant::Danger);

        let mut left = group_segment_left(
            ElementId::Name(format!("{}-main", self.id).into()),
            self.icon,
            Some(self.label),
            self.variant,
            btn_size,
            p,
        )
        .debug_selector({
            let sel = format!("{}-main", self.id);
            move || sel
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if let Some(cb) = self.on_primary {
            left = left.on_click(move |_ev, window, cx| {
                cx.stop_propagation();
                cb(window, cx);
            });
        }

        let mut right = group_segment_right(
            ElementId::Name(format!("{}-more", self.id).into()),
            Some(IconName::ChevronDown),
            None,
            self.variant,
            btn_size,
            p,
        )
        .debug_selector({
            let sel = format!("{}-more", self.id);
            move || sel
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if let Some(tip) = self.chevron_tip {
            right = right.tip(tip, p);
        }
        if let Some(cb) = self.on_toggle {
            right = right.on_click(move |_ev, window, cx| {
                cx.stop_propagation();
                cb(window, cx);
            });
        }

        let shell = split_button_shell(
            left.into_any_element(),
            right.into_any_element(),
            on_primary_tone,
            self.variant,
            p,
        );

        let mut wrap = div().relative().flex_none().child(shell);
        if self.open && !self.items.is_empty() {
            let h = self.size.height();
            let mut menu = Menu::new(self.id, self.menu_seq, p)
                .width(self.menu_width)
                .flip_span(h + 8.0)
                .placement(self.placement)
                .items(self.items);
            if let Some(heading) = self.menu_heading {
                menu = menu.heading(heading);
            }
            if let Some(cb) = self.on_pick {
                menu = menu.on_pick(move |k, w, cx| cb(k, w, cx));
            }
            let anchor = match self.placement {
                MenuPlacement::BelowStart => div().absolute().top(px(h + 4.0)).left_0().child(menu),
                _ => div().absolute().top(px(h + 4.0)).right_0().child(menu),
            };
            wrap = wrap.child(anchor);
        }
        wrap
    }
}
