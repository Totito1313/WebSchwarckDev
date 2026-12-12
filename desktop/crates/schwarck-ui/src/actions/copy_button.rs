//! `CopyButton` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Subido al kit desde `shared::copy_menu_button`: botón «Copiar ▾» cuyas opciones describen qué
//! copian y de qué fechas, con menú flotante unificado (`Menu`).

use crate::actions::MenuButton;
use crate::buttons::BtnVariant;
use crate::icons::IconName;
use crate::overlays::{MenuItem, MenuPlacement};
use crate::tokens::{ControlSize, Palette};
use gpui::{App, IntoElement, RenderOnce, SharedString, Window};
use std::rc::Rc;

/// Opción de [`CopyButton`]: clave, título, qué copia / periodo e icono opcional.
#[derive(Clone)]
pub struct CopyOption {
    pub key: &'static str,
    pub icon: Option<IconName>,
    pub label: SharedString,
    pub description: SharedString,
}

impl CopyOption {
    pub fn new(
        key: &'static str,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        Self {
            key,
            icon: Some(IconName::Copy),
            label: label.into(),
            description: description.into(),
        }
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }
}

type ToggleFn = Rc<dyn Fn(&mut Window, &mut App)>;
type CopyFn = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct CopyButton {
    id: SharedString,
    label: SharedString,
    options: Vec<CopyOption>,
    open: bool,
    menu_seq: u64,
    size: ControlSize,
    placement: MenuPlacement,
    on_toggle: Option<ToggleFn>,
    on_copy: Option<CopyFn>,
    p: Palette,
}

impl CopyButton {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: Vec<CopyOption>,
        p: Palette,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options,
            open: false,
            menu_seq: 0,
            size: ControlSize::Md,
            placement: MenuPlacement::BelowEnd,
            on_toggle: None,
            on_copy: None,
            p,
        }
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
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

    pub fn on_copy(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let options = self.options;
        let items: Vec<MenuItem> = options
            .iter()
            .map(|o| {
                let mut mi = MenuItem::new(o.key, o.label.clone()).description(o.description.clone());
                if let Some(ico) = o.icon {
                    mi = mi.icon(ico);
                }
                mi
            })
            .collect();

        let mut btn = MenuButton::new(format!("copy-{}", self.id), self.label, self.p)
            .icon(IconName::Copy)
            .variant(BtnVariant::Secondary)
            .size(self.size)
            .open(self.open, self.menu_seq)
            .menu_width(320.0)
            .placement(self.placement)
            .items(items);

        if let Some(cb) = self.on_toggle {
            btn = btn.on_toggle(move |w, cx| cb(w, cx));
        }
        if let Some(cb) = self.on_copy {
            btn = btn.on_pick(move |picked, w, cx| {
                if let Some(opt) = options.iter().find(|o| o.key == picked) {
                    cb(opt.key, w, cx);
                }
            });
        }
        btn
    }
}
