//! Menú desplegable unificado (`Menu` + `MenuState`) de `schwarck-ui` (`PLAN_UX_COMPONENTES.md`).
//! Sustituye las 10 máquinas de estado `*_toggle_menu` y las funciones sueltas `panel_box` /
//! `below_end` / `below_start` / `menu_row` repartidas por `schwarck-desktop`.
//!
//! Siempre se pinta en capa diferida (`deferred`) con `occlude()`, volteo automático si no cabe
//! por debajo (`anchored`) y ajuste a los bordes de la ventana (`keep_in_window`).

use crate::feedback::{Pressable, ScrollAxis, keep_in_window, ripple_color, scroll_shadow};
use crate::icons::{IconName, icon};
use crate::motion::animate_popover_enter;
use crate::overlays::separator_h;
use crate::tokens::{ControlSize, Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, App, Bounds, ElementId, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, point, px, size,
};
use std::rc::Rc;

/// Estado único de «qué menú está abierto» para toda la aplicación.
/// Al abrir cualquier clave se cierra automáticamente la anterior, evitando menús superpuestos.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MenuState {
    open: Option<SharedString>,
    seq: u64,
}

impl MenuState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.open.as_deref() == Some(key)
    }

    pub fn is_any_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn current(&self) -> Option<&str> {
        self.open.as_deref()
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Abre `key` si no estaba abierto (cerrando cualquier otro) o lo cierra si ya era el activo.
    /// Devuelve `true` si quedó abierto.
    pub fn toggle(&mut self, key: impl Into<SharedString>) -> bool {
        let key: SharedString = key.into();
        if self.open.as_deref() == Some(key.as_ref()) {
            self.open = None;
            false
        } else {
            self.open = Some(key);
            self.seq = self.seq.wrapping_add(1);
            true
        }
    }

    /// Abre explícitamente `key`, incrementando la secuencia de animación.
    pub fn open(&mut self, key: impl Into<SharedString>) {
        self.open = Some(key.into());
        self.seq = self.seq.wrapping_add(1);
    }

    /// Cierra el menú activo si había alguno. Devuelve `true` si cambió.
    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }
}

/// Dónde se ancla el panel del menú respecto a su disparador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuPlacement {
    /// Debajo del disparador alineado a su borde izquierdo (`bottom start`, voltea si no cabe).
    BelowStart,
    /// Debajo del disparador alineado a su borde derecho (`bottom end`, voltea si no cabe).
    BelowEnd,
    /// En una coordenada exacta de ventana (menús contextuales al cursor).
    AtPoint(Point<Pixels>),
}

/// Una fila de [`Menu`]: etiqueta, descripción opcional, icono o punto de estado, marca activa y
/// estado peligroso/deshabilitado. Sin atajos de teclado (Regla 6).
#[derive(Clone)]
pub struct MenuItem {
    pub key: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub trailing: Option<SharedString>,
    pub icon: Option<IconName>,
    pub dot_tone: Option<Tone>,
    pub selected: bool,
    pub danger: bool,
    pub disabled: bool,
    pub divider_before: bool,
}

impl MenuItem {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            description: None,
            trailing: None,
            icon: None,
            dot_tone: None,
            selected: false,
            danger: false,
            disabled: false,
            divider_before: false,
        }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.description = Some(s);
        }
        self
    }

    pub fn trailing(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.trailing = Some(s);
        }
        self
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }

    pub fn dot_tone(mut self, tone: Tone) -> Self {
        self.dot_tone = Some(tone);
        self
    }

    pub fn selected(mut self, yes: bool) -> Self {
        self.selected = yes;
        self
    }

    pub fn danger(mut self, yes: bool) -> Self {
        self.danger = yes;
        self
    }

    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }

    pub fn divider_before(mut self, yes: bool) -> Self {
        self.divider_before = yes;
        self
    }
}

/// Callback al elegir una opción del menú.
pub type MenuPickFn = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Menú flotante cerrado (`#[derive(IntoElement)]` + `RenderOnce`) con atributos tipados.
#[derive(IntoElement)]
pub struct Menu {
    id_prefix: SharedString,
    seq: u64,
    width: f32,
    flip_span: f32,
    priority: usize,
    placement: MenuPlacement,
    heading: Option<SharedString>,
    items: Vec<MenuItem>,
    on_pick: Option<MenuPickFn>,
    p: Palette,
}

impl Menu {
    pub fn new(id_prefix: impl Into<SharedString>, seq: u64, p: Palette) -> Self {
        Self {
            id_prefix: id_prefix.into(),
            seq,
            width: 224.0,
            flip_span: 40.0,
            priority: 26,
            placement: MenuPlacement::BelowEnd,
            heading: None,
            items: Vec::new(),
            on_pick: None,
            p,
        }
    }

    pub fn width(mut self, px_w: f32) -> Self {
        self.width = px_w.max(160.0);
        self
    }

    /// Distancia vertical (alto del disparador + márgenes) para voltear por encima si abajo no cabe.
    pub fn flip_span(mut self, px_span: f32) -> Self {
        self.flip_span = px_span.max(24.0);
        self
    }

    pub fn priority(mut self, priority: usize) -> Self {
        self.priority = priority;
        self
    }

    pub fn placement(mut self, placement: MenuPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn heading(mut self, title: impl Into<SharedString>) -> Self {
        let s: SharedString = title.into();
        if !s.is_empty() {
            self.heading = Some(s);
        }
        self
    }

    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn on_pick(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let on_pick = self.on_pick;
        let prefix = self.id_prefix;

        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.items.len() + 2);
        for (i, item) in self.items.into_iter().enumerate() {
            if item.divider_before && i > 0 {
                rows.push(div().flex_none().my(Space::Xs.px()).child(separator_h(p)).into_any_element());
            }
            let fg = if item.danger { p.danger } else { p.fg };
            let ico_c = if item.danger { p.danger } else { p.muted };
            let has_desc = item.description.is_some();
            let mut text_col = div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_token(TextStyle::BodyStrong).text_color(fg).truncate().child(item.label));
            if let Some(desc) = item.description {
                text_col = text_col.child(
                    div()
                        .text_token(TextStyle::Caption)
                        .line_height(px(16.0))
                        .text_color(p.muted)
                        .child(desc),
                );
            }

            let row_id = ElementId::Name(format!("{prefix}-item-{i}-{}", item.key).into());
            let row_sel = format!("{prefix}-{}", item.key);
            let mut row = div()
                .id(row_id)
                .debug_selector(move || row_sel.clone())
                .w_full()
                .flex_shrink_0()
                .min_h(ControlSize::Md.height_px())
                .px(px(10.0))
                .py(px(if has_desc { 8.0 } else { 6.0 }))
                .rounded_token(Radius::Card)
                .flex()
                .gap_token(Space::M);
            row = if has_desc { row.items_start() } else { row.items_center() };

            if let Some(tone) = item.dot_tone {
                let dot_c = if tone == Tone::Default { p.muted } else { p.tone_solid(tone) };
                let mut dot_wrap = div().flex_none().flex().items_center().child(div().size(px(8.0)).rounded_token(Radius::Pill).bg(dot_c));
                if has_desc {
                    dot_wrap = dot_wrap.pt(px(5.0));
                }
                row = row.child(dot_wrap);
            } else if let Some(ico) = item.icon {
                let mut ico_wrap = div().flex_none().flex().items_center().child(icon(ico, 16.0, ico_c));
                if has_desc {
                    ico_wrap = ico_wrap.pt(px(2.0));
                }
                row = row.child(ico_wrap);
            }

            row = row.child(text_col);

            if let Some(tr) = item.trailing {
                row = row.child(div().flex_none().text_token(TextStyle::Caption).text_color(p.muted).child(tr));
            }
            if item.selected {
                row = row.child(div().flex_none().child(icon(IconName::Check, 14.0, p.accent_soft_fg)));
            }

            if item.disabled {
                row = row.opacity(0.45).cursor_default();
            } else {
                let hover_bg = p.surface_tertiary;
                let ripple_c = if item.danger { p.danger.opacity(0.16) } else { ripple_color(p) };
                row = row
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .active(move |s| s.bg(hover_bg).opacity(0.9))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .ripple(ripple_c, Radius::Card.ripple());

                if let Some(cb) = on_pick.clone() {
                    let key = item.key;
                    row = row.on_click(move |_ev, window, cx| {
                        cx.stop_propagation();
                        cb(key.as_ref(), window, cx);
                    });
                }
            }

            rows.push(row.into_any_element());
        }

        let mut panel = div()
            .w(px(self.width))
            .rounded(px(22.0))
            .bg(p.overlay)
            .shadow(p.overlay_shadow())
            .occlude()
            .p(px(6.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(2.0));

        if let Some(h) = self.heading {
            panel = panel.child(
                div()
                    .px_token(Space::S)
                    .pt(px(6.0))
                    .pb(Space::Xs.px())
                    .text_token(TextStyle::Caption)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(h),
            );
        }

        panel = panel.child(scroll_shadow(
            ElementId::Name(format!("{prefix}-ss-{}", self.seq).into()),
            div()
                .id(ElementId::Name(format!("{prefix}-scroll-{}", self.seq).into()))
                .max_h(px(400.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(rows),
            ScrollAxis::Vertical,
            p.overlay,
        ));

        let anim = animate_popover_enter(ElementId::Name(format!("{prefix}-pop-{}", self.seq).into()), panel);
        let positioned: AnyElement = match self.placement {
            MenuPlacement::BelowEnd => {
                let target = Bounds::new(point(px(0.0), px(-self.flip_span)), size(px(0.0), px(self.flip_span)));
                anchored()
                    .position_mode(AnchoredPositionMode::Local)
                    .anchor(Anchor::TopRight)
                    .attach(target, Anchor::BottomRight)
                    .child(keep_in_window(anim))
                    .into_any_element()
            }
            MenuPlacement::BelowStart => {
                let target = Bounds::new(point(px(0.0), px(-self.flip_span)), size(px(0.0), px(self.flip_span)));
                anchored()
                    .position_mode(AnchoredPositionMode::Local)
                    .anchor(Anchor::TopLeft)
                    .attach(target, Anchor::BottomLeft)
                    .child(keep_in_window(anim))
                    .into_any_element()
            }
            MenuPlacement::AtPoint(pt) => anchored()
                .position(point(pt.x, pt.y + Space::Xs.px()))
                .child(keep_in_window(anim))
                .into_any_element(),
        };

        deferred(positioned).with_priority(self.priority)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_state_toggles_and_closes_mutually_exclusively() {
        let mut st = MenuState::new();
        assert!(!st.is_any_open());
        assert_eq!(st.seq(), 0);

        assert!(st.toggle("cmp-1"));
        assert!(st.is_open("cmp-1"));
        assert_eq!(st.seq(), 1);

        // Abrir otro cierra automáticamente el anterior y sube seq.
        assert!(st.toggle("copy-hours"));
        assert!(!st.is_open("cmp-1"));
        assert!(st.is_open("copy-hours"));
        assert_eq!(st.seq(), 2);

        // Volver a pulsar el mismo lo cierra.
        assert!(!st.toggle("copy-hours"));
        assert!(!st.is_any_open());
        assert!(!st.close());
    }
}
