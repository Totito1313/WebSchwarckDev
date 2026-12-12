//! `Segment` y `Tabs` HeroUI v3 con indicador activo deslizante real a 120 FPS (`theme.css` + `tabs.css`).
//! Mide los `Bounds<Pixels>` reales de cada pestaña mediante `Div::on_children_prepainted` y desliza
//! suavemente posición `x` y ancho `w` en `250 ms` con `cubic-bezier(0.32, 0.72, 0, 1)`.
//! Soporta las tres variantes oficiales:
//! - `TabsVariant::Track`: bandeja en píldora (`--default`) + indicador `--segment` con sombra.
//! - `TabsVariant::Bare`: sin bandeja (isla superior) + indicador `--foreground` con tinta `--background`.
//! - `TabsVariant::Underline`: `Tabs variant="secondary"` con línea inferior `--accent` deslizante.

use crate::feedback::{Pressable, ripple_color};
use crate::icons::{IconName, icon};
use crate::motion::animate_tab_indicator;
use crate::tokens::{ControlSize, Palette, Radius, Space, UiTokenExt};
use gpui::{
    AnyElement, Bounds, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, SharedString, Stateful, Styled, div, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabsVariant {
    Track,
    Bare,
    Underline,
}

/// Estado persistente de geometría para un grupo de pestañas deslizantes.
#[derive(Debug, Default, Clone)]
pub struct TabBarMetrics {
    /// Posición `(x_rel, width)` de cada pestaña respecto al contenedor de la tira.
    pub rects: Vec<(f32, f32)>,
    pub last_idx: Option<usize>,
    pub from_rect: (f32, f32),
    pub to_rect: (f32, f32),
    pub anim_seq: u64,
    pub item_count: usize,
}

/// Registro compartido de geometrías de todas las barras `Segment`/`Tabs` de una vista.
#[derive(Debug, Default, Clone)]
pub struct TabsRegistry {
    inner: Rc<RefCell<HashMap<String, TabBarMetrics>>>,
}

impl TabsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra la selección actual y prepara el rango `(from_x, to_x, from_w, to_w, seq)` si cambió.
    fn resolve(&self, key: &str, active_idx: usize, count: usize) -> Option<(f32, f32, f32, f32, u64)> {
        let mut map = self.inner.borrow_mut();
        let entry = map.entry(key.to_string()).or_default();
        if entry.item_count != count {
            // Al cambiar de zona con distinto conjunto de pestañas, aparece en su sitio sin deslizar desde la zona anterior.
            entry.rects.clear();
            entry.last_idx = Some(active_idx);
            entry.item_count = count;
            return None;
        }
        let target = *entry.rects.get(active_idx)?;
        match entry.last_idx {
            None => {
                entry.last_idx = Some(active_idx);
                entry.from_rect = target;
                entry.to_rect = target;
                Some((target.0, target.0, target.1, target.1, 0))
            }
            Some(prev) if prev == active_idx => {
                entry.to_rect = target;
                if entry.anim_seq == 0 {
                    entry.from_rect = target;
                    Some((target.0, target.0, target.1, target.1, 0))
                } else {
                    Some((entry.from_rect.0, target.0, entry.from_rect.1, target.1, entry.anim_seq))
                }
            }
            Some(prev) => {
                let from = entry.rects.get(prev).copied().unwrap_or(target);
                entry.last_idx = Some(active_idx);
                entry.from_rect = from;
                entry.to_rect = target;
                entry.anim_seq += 1;
                Some((from.0, target.0, from.1, target.1, entry.anim_seq))
            }
        }
    }

    fn update_bounds(&self, key: &str, child_bounds: &[Bounds<Pixels>], has_indicator_child: bool) {
        let start = if has_indicator_child { 1 } else { 0 };
        if child_bounds.len() <= start {
            return;
        }
        let items = &child_bounds[start..];
        let base_left: f32 = items[0].origin.x.into();
        // `Track` tiene padding 4px; el primer item empieza en x=4 dentro del contenedor.
        let mut map = self.inner.borrow_mut();
        let entry = map.entry(key.to_string()).or_default();
        let next: Vec<(f32, f32)> = items
            .iter()
            .map(|b| {
                let x: f32 = b.origin.x.into();
                let w: f32 = b.size.width.into();
                (x - base_left, w)
            })
            .collect();
        if entry.rects != next {
            entry.rects = next;
        }
    }
}

/// Construye un ítem de pestaña listo para adjuntar `.on_click(...)`.
pub fn tab_item(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    active: bool,
    variant: TabsVariant,
    p: Palette,
) -> Stateful<Div> {
    let fg = match variant {
        TabsVariant::Track => {
            if active {
                p.segment_fg
            } else {
                p.muted
            }
        }
        TabsVariant::Bare => {
            if active {
                p.bg
            } else {
                p.fg
            }
        }
        TabsVariant::Underline => {
            if active {
                p.fg
            } else {
                p.muted
            }
        }
    };

    let mut el = div()
        .id(id)
        .h_control(ControlSize::Sm)
        .px(px(if variant == TabsVariant::Bare { Space::M.f32() } else { 14.0 }))
        .rounded_token(Radius::Pill)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0));

    if !active {
        el = match variant {
            TabsVariant::Track => el.hover(move |s| s.text_color(p.fg)),
            TabsVariant::Bare => el.hover(move |s| s.bg(p.surface_tertiary)),
            TabsVariant::Underline => el.hover(move |s| s.text_color(p.fg)),
        };
    }

    if let Some(i) = ico {
        el = el.child(icon(i, 15.0, fg));
    }
    // Sin texto queda el icono solo, centrado.
    let label: SharedString = label.into();
    el.children((!label.is_empty()).then_some(label))
        .ripple(ripple_color(p), f32::MAX)
}

/// Contenedor `Segment` / `Tabs` con indicador deslizante 120 FPS medido por GPU.
pub fn sliding_tabs(
    registry: &TabsRegistry,
    key: &'static str,
    active_idx: usize,
    variant: TabsVariant,
    items: Vec<AnyElement>,
    p: Palette,
) -> Div {
    let count = items.len();
    let pad = match variant {
        TabsVariant::Track => Space::Xs.f32(),
        TabsVariant::Bare | TabsVariant::Underline => 0.0,
    };
    let resolved = registry.resolve(key, active_idx, count);
    let has_indicator = resolved.is_some();

    let mut track = div()
        .relative()
        .flex()
        .items_center();

    track = match variant {
        TabsVariant::Track => track.self_start().p(px(pad)).rounded_full().bg(p.surface_tertiary),
        TabsVariant::Bare => track.self_start().gap(px(2.0)),
        TabsVariant::Underline => track.gap(px(4.0)).border_b_1().border_color(p.border),
    };

    // Capa 0: indicador activo deslizante (posicionado absoluto detrás de los botones)
    if let Some((from_x, to_x, from_w, to_w, seq)) = resolved {
        let ind_base = match variant {
            TabsVariant::Track => div()
                .absolute()
                .top(px(pad))
                .h_control(ControlSize::Sm)
                .rounded_token(Radius::Pill)
                .bg(p.segment)
                .shadow(p.segment_shadow()),
            TabsVariant::Bare => div()
                .absolute()
                .top(px(0.0))
                .h_control(ControlSize::Sm)
                .rounded_token(Radius::Pill)
                .bg(p.fg),
            TabsVariant::Underline => div()
                .absolute()
                .bottom(px(0.0))
                .h(px(2.0))
                .rounded_token(Radius::Pill)
                .bg(p.accent),
        };

        let ind_el = if seq > 0 && ((from_x - to_x).abs() > 0.5 || (from_w - to_w).abs() > 0.5) {
            let anim_id = ElementId::Name(format!("tab-slide-{key}-{seq}").into());
            animate_tab_indicator(
                anim_id,
                pad + from_x,
                pad + to_x,
                from_w,
                to_w,
                ind_base,
            )
            .into_any_element()
        } else {
            ind_base
                .left(px(pad + to_x))
                .w(px(to_w.max(12.0)))
                .into_any_element()
        };
        track = track.child(ind_el);
    } else if active_idx < count {
        // Fallback de primer fotograma antes del primer prepaint: fondo transparente reservado
        // (en el siguiente frame ya tendrá medidas exactas sin saltar).
        let _ = Palette::transparent();
    }

    let reg_cb = registry.clone();
    track
        .children(items)
        .on_children_prepainted(move |bounds, window, _cx| {
            let prev_empty = reg_cb
                .inner
                .borrow()
                .get(key)
                .map(|m| m.rects.is_empty())
                .unwrap_or(true);
            reg_cb.update_bounds(key, &bounds, has_indicator);
            if prev_empty {
                window.refresh();
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_registry_tracks_transitions_cleanly() {
        let reg = TabsRegistry::new();
        // Sin medidas aún -> None
        assert!(reg.resolve("zones", 0, 3).is_none());
        // Simulamos 3 pestañas medidas
        {
            let mut m = reg.inner.borrow_mut();
            let e = m.entry("zones".into()).or_default();
            e.rects = vec![(0.0, 80.0), (80.0, 92.0), (172.0, 88.0)];
            e.item_count = 3;
        }
        let first = reg.resolve("zones", 0, 3).unwrap();
        assert_eq!(first, (0.0, 0.0, 80.0, 80.0, 0));

        // Cambio a índice 2 -> anima de (0, 80) a (172, 88) con seq = 1
        let moved = reg.resolve("zones", 2, 3).unwrap();
        assert_eq!(moved, (0.0, 172.0, 80.0, 88.0, 1));
    }
}
