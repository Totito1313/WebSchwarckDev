//! `MenuButton` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra el punto #57 de `PLAN_UX_COMPONENTES.md`: disparador + flecha (o botón de filtro con
//! contador) + [`Menu`] flotante unificado.

use crate::buttons::{BtnSize, BtnVariant, button};
use crate::datagrid::data_grid_filter_button;
use crate::icons::IconName;
use crate::overlays::{Menu, MenuItem, MenuPlacement};
use crate::tokens::{ControlSize, Palette};
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

type ToggleFn = Rc<dyn Fn(&mut Window, &mut App)>;
type PickFn = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct MenuButton {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    variant: BtnVariant,
    size: ControlSize,
    filter_style: bool,
    active: bool,
    badge: usize,
    open: bool,
    menu_seq: u64,
    menu_width: f32,
    heading: Option<SharedString>,
    placement: MenuPlacement,
    items: Vec<MenuItem>,
    on_toggle: Option<ToggleFn>,
    on_pick: Option<PickFn>,
    p: Palette,
}

impl MenuButton {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            variant: BtnVariant::Secondary,
            size: ControlSize::Sm,
            filter_style: false,
            active: false,
            badge: 0,
            open: false,
            menu_seq: 0,
            menu_width: 224.0,
            heading: None,
            placement: MenuPlacement::BelowEnd,
            items: Vec::new(),
            on_toggle: None,
            on_pick: None,
            p,
        }
    }

    /// Estilo compacto de filtro de barra (`DataGrid`: icono, etiqueta y contador opcional).
    pub fn filter(
        id: impl Into<SharedString>,
        ico: IconName,
        label: impl Into<SharedString>,
        active: bool,
        badge: usize,
        p: Palette,
    ) -> Self {
        Self::new(id, label, p)
            .icon(ico)
            .filter_style(true)
            .active(active)
            .badge(badge)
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

    pub fn filter_style(mut self, yes: bool) -> Self {
        self.filter_style = yes;
        self
    }

    pub fn active(mut self, yes: bool) -> Self {
        self.active = yes;
        self
    }

    pub fn badge(mut self, count: usize) -> Self {
        self.badge = count;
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

    pub fn heading(mut self, text: impl Into<SharedString>) -> Self {
        self.heading = Some(text.into());
        self
    }

    pub fn placement(mut self, placement: MenuPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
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

impl RenderOnce for MenuButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let trigger_h = if self.filter_style { ControlSize::Sm.height() } else { self.size.height() };

        let trig_id = format!("mb-{}", self.id);
        let trig_dbg = trig_id.clone();
        let mut trigger = if self.filter_style {
            data_grid_filter_button(
                ElementId::Name(trig_id.into()),
                self.icon.unwrap_or(IconName::Funnel),
                self.label,
                self.active,
                self.badge,
                p,
            )
        } else {
            let btn_size = match self.size {
                ControlSize::Sm => BtnSize::Sm,
                ControlSize::Md => BtnSize::Md,
                ControlSize::Lg => BtnSize::Lg,
            };
            button(
                ElementId::Name(trig_id.into()),
                self.label,
                self.variant,
                btn_size,
                self.icon,
                Some(IconName::ChevronDown),
                false,
                false,
                p,
            )
        }
        .debug_selector(move || trig_dbg.clone())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_click(move |_ev, window, cx| {
                cx.stop_propagation();
                cb(window, cx);
            });
        }

        let mut wrap = div().relative().flex_none().child(trigger);
        if self.open && !self.items.is_empty() {
            let mut menu = Menu::new(format!("mb-{}", self.id), self.menu_seq, p)
                .width(self.menu_width)
                .flip_span(trigger_h + 8.0)
                .placement(self.placement)
                .items(self.items);
            if let Some(h) = self.heading {
                menu = menu.heading(h);
            }
            if let Some(cb) = self.on_pick {
                menu = menu.on_pick(move |k, w, cx| cb(k, w, cx));
            }
            let anchor = match self.placement {
                MenuPlacement::BelowStart => div().absolute().top(px(trigger_h + 4.0)).left_0().child(menu),
                _ => div().absolute().top(px(trigger_h + 4.0)).right_0().child(menu),
            };
            wrap = wrap.child(anchor);
        }
        wrap
    }
}
