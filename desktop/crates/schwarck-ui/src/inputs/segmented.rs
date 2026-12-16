//! `Segmented` y `Tabs` cerrados (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Regla fija y punto #41 de `PLAN_UX_COMPONENTES.md`: TODAS las pestañas y selectores usan el
//! estilo de píldora deslizante (`TabsVariant::Track`), con onda al pulsar y scroll horizontal
//! con sombra cuando no caben. Nunca hay pestañas subrayadas.

use crate::icons::IconName;
use crate::layout::ScrollArea;
use crate::tabs::{TabsRegistry, TabsVariant, sliding_tabs, tab_item};
use crate::tokens::{ControlSize, Palette, Space, UiTokenExt};
use gpui::{
    AnyElement, App, ElementId, Hsla, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

type PickKeyFn = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

/// Opción de [`Segmented`].
#[derive(Clone)]
pub struct SegmentedItem {
    pub key: &'static str,
    pub icon: Option<IconName>,
    pub label: SharedString,
}

impl SegmentedItem {
    pub fn new(key: &'static str, label: impl Into<SharedString>) -> Self {
        Self { key, icon: None, label: label.into() }
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }
}

/// Selector en píldora (`Segment`) con indicador deslizante 120 FPS.
#[derive(IntoElement)]
pub struct Segmented {
    registry: TabsRegistry,
    key: &'static str,
    items: Vec<SegmentedItem>,
    active: &'static str,
    size: ControlSize,
    full_width: bool,
    on_pick: Option<PickKeyFn>,
    p: Palette,
}

impl Segmented {
    pub fn new(
        registry: &TabsRegistry,
        key: &'static str,
        items: Vec<SegmentedItem>,
        active: &'static str,
        p: Palette,
    ) -> Self {
        Self {
            registry: registry.clone(),
            key,
            items,
            active,
            size: ControlSize::Sm,
            full_width: false,
            on_pick: None,
            p,
        }
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Reparte los segmentos a partes iguales en todo el ancho disponible (p. ej. panel lateral).
    pub fn full_width(mut self, yes: bool) -> Self {
        self.full_width = yes;
        self
    }

    pub fn on_pick(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let _ = self.size; // La píldora estándar de `sliding_tabs` usa `ControlSize::Sm` (32 px).
        let active_idx = self.items.iter().position(|it| it.key == self.active).unwrap_or(0);
        let on_pick = self.on_pick;
        let group_key = self.key;

        let full_w = self.full_width;
        let els: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, it)| {
                let id = ElementId::Name(format!("seg-{group_key}-{}", it.key).into());
                let mut item = tab_item(id, it.icon, it.label, i == active_idx, TabsVariant::Track, p);
                if full_w {
                    item = item.flex_1().justify_center();
                }
                if let Some(cb) = on_pick.clone() {
                    let k = it.key;
                    item = item.on_click(move |_ev, window, cx| cb(k, window, cx));
                }
                item.into_any_element()
            })
            .collect();

        let track = sliding_tabs(&self.registry, self.key, active_idx, TabsVariant::Track, els, p);
        if full_w {
            div().w_full().flex().child(track.w_full())
        } else {
            div()
                .flex()
                .items_center()
                .self_start()
                .flex_none()
                .child(track)
        }
    }
}

/// Opción de [`Tabs`] (pestañas de página, siempre en píldora deslizante).
#[derive(Clone)]
pub struct TabSpec {
    pub key: &'static str,
    pub icon: Option<IconName>,
    pub label: SharedString,
    pub badge: Option<SharedString>,
}

impl TabSpec {
    pub fn new(key: &'static str, label: impl Into<SharedString>) -> Self {
        Self { key, icon: None, label: label.into(), badge: None }
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }

    pub fn badge(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.badge = Some(s);
        }
        self
    }
}

/// Pestañas de página (`Tabs`), siempre en píldora deslizante (`TabsVariant::Track`), nunca
/// subrayadas. Admite `trailing` a la derecha y `scrollable` con sombra en anchos estrechos.
#[derive(IntoElement)]
pub struct Tabs {
    registry: TabsRegistry,
    key: &'static str,
    items: Vec<TabSpec>,
    active: &'static str,
    trailing: Option<AnyElement>,
    scroll_fade: Option<(ElementId, Hsla)>,
    on_pick: Option<PickKeyFn>,
    p: Palette,
}

impl Tabs {
    pub fn new(
        registry: &TabsRegistry,
        key: &'static str,
        items: Vec<TabSpec>,
        active: &'static str,
        p: Palette,
    ) -> Self {
        Self {
            registry: registry.clone(),
            key,
            items,
            active,
            trailing: None,
            scroll_fade: None,
            on_pick: None,
            p,
        }
    }

    /// Acciones a la derecha de la barra de pestañas en la misma fila.
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    /// Envuelve la tira en [`ScrollArea::horizontal`] para que nunca se corte en ventanas estrechas.
    pub fn scrollable(mut self, scroll_id: impl Into<ElementId>, fade: Hsla) -> Self {
        self.scroll_fade = Some((scroll_id.into(), fade));
        self
    }

    pub fn on_pick(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let active_idx = self.items.iter().position(|it| it.key == self.active).unwrap_or(0);
        let on_pick = self.on_pick;
        let group_key = self.key;

        let els: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, it)| {
                let id = ElementId::Name(format!("tab-{group_key}-{}", it.key).into());
                let mut item = tab_item(id, it.icon, it.label, i == active_idx, TabsVariant::Track, p);
                if let Some(badge) = it.badge {
                    item = item.child(div().ml(px(-2.0)).text_xs().text_color(p.muted).child(badge));
                }
                if let Some(cb) = on_pick.clone() {
                    let k = it.key;
                    item = item.on_click(move |_ev, window, cx| cb(k, window, cx));
                }
                item.into_any_element()
            })
            .collect();

        let strip = sliding_tabs(&self.registry, self.key, active_idx, TabsVariant::Track, els, p);
        let strip_el: AnyElement = match self.scroll_fade {
            Some((sid, fade)) => ScrollArea::horizontal(sid, fade)
                .wheel_to_horizontal(true)
                .child(div().flex().items_center().flex_none().child(strip))
                .into_any_element(),
            None => div().flex().items_center().self_start().min_w(px(0.0)).max_w_full().child(strip).into_any_element(),
        };

        match self.trailing {
            Some(tr) => div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_token(Space::M)
                .child(strip_el)
                .child(div().flex().flex_wrap().items_center().gap_token(Space::S).child(tr))
                .into_any_element(),
            None => strip_el,
        }
    }
}
