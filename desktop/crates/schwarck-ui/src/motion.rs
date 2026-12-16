//! Motor de animaciones y transiciones nativas GPU a 120 FPS sobre `gpui::AnimationExt`.
//! Incluye la curva fluida exacta de HeroUI (`--ease-out-fluid: cubic-bezier(0.32, 0.72, 0, 1)`),
//! cross-fade rápido y suave entre páginas/tabs (fade-out saliente + fade-in entrante),
//! deslizamiento continuo de perillas (`Switch`) e indicadores de pestañas (`Segment`/`Tabs`),
//! apertura de `Popover`/`Dropdown`/`Modal`, toasts y animación de gráficos.

use gpui::{
    Animation, AnimationElement, AnimationExt, Div, ElementId, SharedString, Styled,
    pulsating_between, px, relative,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// Registro ligero de anchos pintados (`px`) de los widgets de `Inicio` para animar
/// expansiones y contracciones suaves al cambiar entre `S`, `M`, `L` y `XL`.
#[derive(Debug, Default, Clone)]
pub struct WidgetBoundsRegistry {
    widths: Rc<RefCell<HashMap<String, f32>>>,
}

impl WidgetBoundsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_width(&self, id: &str, w: f32) {
        if w > 40.0 && w.is_finite() {
            self.widths.borrow_mut().insert(id.to_string(), w);
        }
    }

    pub fn width_of(&self, id: &str) -> Option<f32> {
        self.widths.borrow().get(id).copied()
    }
}

/// Curva exacta `--ease-out-fluid: cubic-bezier(0.32, 0.72, 0, 1)` usada por HeroUI v3
/// en `Tabs.Indicator`, `Switch.Thumb` y `Segment`.
pub fn ease_out_fluid(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    // P1 = (0.32, 0.72), P2 = (0.0, 1.0)
    let (x1, y1, x2, y2) = (0.32_f32, 0.72_f32, 0.0_f32, 1.0_f32);
    let mut u = x;
    for _ in 0..5 {
        let inv = 1.0 - u;
        let bx = 3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u;
        let dbx = 3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2);
        if dbx.abs() < 1e-6 {
            break;
        }
        u = (u - (bx - x) / dbx).clamp(0.0, 1.0);
    }
    let inv = 1.0 - u;
    (3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u).clamp(0.0, 1.0)
}

/// Fade-in rápido y suave de pantalla entrante (`170 ms`, `ease_out_fluid`): opacidad 0→1 + 5→0 px.
pub fn animate_screen_fade_in(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(170)).with_easing(ease_out_fluid),
        |this, delta| {
            let offset = (1.0 - delta) * 5.0;
            this.opacity(delta).mt(px(offset))
        },
    )
}

/// Fade-out rápido de pantalla saliente para cross-fade (`110 ms`, `ease_out_fluid`): opacidad 1→0.
pub fn animate_screen_fade_out(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(110)).with_easing(ease_out_fluid),
        |this, delta| this.opacity((1.0 - delta).max(0.0)),
    )
}

/// Deslizamiento fluido del indicador activo en `Tabs` / `Segment` (`250 ms`, `ease_out_fluid`).
pub fn animate_tab_indicator(
    id: impl Into<ElementId>,
    from_x: f32,
    to_x: f32,
    from_w: f32,
    to_w: f32,
    el: Div,
) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(250)).with_easing(ease_out_fluid),
        move |this, delta| {
            let x = from_x + (to_x - from_x) * delta;
            let w = (from_w + (to_w - from_w) * delta).max(12.0);
            this.left(px(x)).w(px(w))
        },
    )
}

/// Deslizamiento fluido de la perilla `Switch.Thumb` (`260 ms`, `ease_out_fluid`).
pub fn animate_switch_thumb(
    id: impl Into<ElementId>,
    from_x: f32,
    to_x: f32,
    el: Div,
) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(260)).with_easing(ease_out_fluid),
        move |this, delta| {
            let x = from_x + (to_x - from_x) * delta;
            this.left(px(x))
        },
    )
}

/// Entrada HeroUI de `Popover` y `Dropdown.Popover` (`150 ms`, `ease_out_fluid`).
pub fn animate_popover_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(150)).with_easing(ease_out_fluid),
        |this, delta| {
            let y = (1.0 - delta) * -6.0;
            this.opacity(delta).mt(px(y))
        },
    )
}

/// Transición de entrada para tarjetas de modal/hoja (`190 ms`, `ease_out_fluid`).
pub fn animate_modal_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(190)).with_easing(ease_out_fluid),
        |this, delta| {
            let offset = (1.0 - delta) * 14.0;
            this.opacity(delta).mt(px(offset))
        },
    )
}

/// Entrada HeroUI de `Drawer` lateral derecho (`220 ms`, `ease_out_fluid`): desliza desde la derecha.
pub fn animate_drawer_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_fluid),
        |this, delta| {
            let offset = (1.0 - delta) * 44.0;
            this.opacity(delta).mr(px(-offset))
        },
    )
}

/// Entrada HeroUI Pro de `ActionBar` flotante inferior (`220 ms`, `ease_out_fluid`, `.sw-action-bar`).
pub fn animate_action_bar_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_fluid),
        |this, delta| {
            let offset = (1.0 - delta) * 14.0;
            this.opacity(delta).mb(px(-offset))
        },
    )
}

/// Transición suave para notificaciones flotantes Toast (`220 ms`, `ease_out_fluid`).
pub fn animate_toast_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_fluid),
        |this, delta| {
            let offset = (1.0 - delta) * 14.0;
            this.opacity(delta).mb(px(-offset))
        },
    )
}

/// Relleno de una barra de progreso que crece de 0 a `ratio` (fracción del riel, `560 ms`,
/// `ease_out_fluid`). El `id` lleva el valor, así un cambio vuelve a crecer desde el anterior cero.
pub fn animate_fill(id: impl Into<SharedString>, ratio: f32, el: Div) -> AnimationElement<Div> {
    let r = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
    let key: SharedString = id.into();
    el.with_animation(
        ElementId::Name(format!("{key}-fill-{}", (r * 1000.0) as u32).into()),
        Animation::new(Duration::from_millis(560)).with_easing(ease_out_fluid),
        move |this, delta| this.w(relative(r * delta)),
    )
}

/// Pulso continuo para puntos de estado en vivo y `Skeleton`.
pub fn animate_live_dot(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(1100))
            .repeat()
            .with_easing(pulsating_between(0.35, 1.0)),
        |this, delta| this.opacity(delta),
    )
}

/// Pulso de opacidad para cargador `Loader` de 3 puntos escalonados.
pub fn animate_loader_dot(id: impl Into<ElementId>, phase: f32, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(1050)).repeat(),
        move |this, delta| {
            let shifted = (delta + phase).fract();
            let wave = (shifted * std::f32::consts::TAU).sin().mul_add(0.5, 0.5);
            this.opacity(0.28 + 0.72 * wave)
        },
    )
}

/// Expansión o contracción fluida a 120 FPS al redimensionar widgets de `Inicio` (`260 ms`, `ease_out_fluid`).
pub fn animate_widget_expand_contract(
    id: impl Into<ElementId>,
    from_w: f32,
    to_w: f32,
    expanding: bool,
    el: Div,
) -> AnimationElement<Div> {
    let start_w = from_w.max(180.0);
    let end_w = to_w.max(180.0);
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(260)).with_easing(ease_out_fluid),
        move |this, delta| {
            let cur_w = start_w + (end_w - start_w) * delta;
            let breathe = if expanding {
                (1.0 - delta) * 4.0
            } else {
                (1.0 - delta) * -3.0
            };
            this.w(px(cur_w))
                .max_w_full()
                .mt(px(breathe))
                .opacity(0.88 + 0.12 * delta)
        },
    )
}

/// Aparición suave del globo flotante de gráficos (`135 ms`, `ease_out_fluid`).
pub fn animate_tooltip_fade(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(135)).with_easing(ease_out_fluid),
        |this, delta| {
            let y = (1.0 - delta) * 4.0;
            this.opacity(delta).mt(px(y))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::ease_out_quint;

    #[test]
    fn easing_functions_stay_within_normalized_bounds() {
        assert!((ease_out_fluid(0.0) - 0.0).abs() < 1e-4);
        assert!((ease_out_fluid(1.0) - 1.0).abs() < 1e-4);
        assert!(
            ease_out_fluid(0.5) > 0.80 && ease_out_fluid(0.5) < 0.99,
            "ease_out_fluid debe responder rápido y aterrizar suave: {}",
            ease_out_fluid(0.5)
        );
        let ease = ease_out_quint();
        assert!((ease(0.0) - 0.0).abs() < 1e-5);
        assert!((ease(1.0) - 1.0).abs() < 1e-5);
        let pulse = pulsating_between(0.35, 1.0);
        assert!(pulse(0.0) >= 0.34 && pulse(0.5) <= 1.01);
    }
}

/// Entrada escalonada de filas de lista o tabla: cada fila aparece con un fundido y sube 6 px,
/// un poco después de la anterior (28 ms por fila, hasta la fila 14). Usa `top` relativo, así no
/// mueve el resto de la tabla mientras entra.
pub fn animate_row_enter<E: gpui::IntoElement + Styled + 'static>(id: impl Into<ElementId>, index: usize, el: E) -> AnimationElement<E> {
    const BASE_MS: f32 = 260.0;
    const STEP_MS: f32 = 28.0;
    let lag = index.min(14) as f32 * STEP_MS;
    let total = BASE_MS + lag;
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(total as u64)),
        move |this, delta| {
            let local = ((delta * total - lag) / BASE_MS).clamp(0.0, 1.0);
            let e = ease_out_fluid(local);
            this.relative().top(px((1.0 - e) * 6.0)).opacity(e)
        },
    )
}

/// Apertura o cierre animado del panel lateral del editor de documentos (`250 ms`, `ease_out_fluid`):
/// interpola su ancho (`0 -> 380` o `380 -> 0`) y opacidad para que la hoja se desplace con suavidad.
pub fn animate_aside_width(
    id: impl Into<ElementId>,
    from_w: f32,
    to_w: f32,
    opening: bool,
    el: Div,
) -> AnimationElement<Div> {
    let ms = if opening { 250 } else { 200 };
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(ms)).with_easing(ease_out_fluid),
        move |this, delta| {
            let cur_w = (from_w + (to_w - from_w) * delta).max(0.0);
            let alpha = if opening { delta } else { (1.0 - delta).max(0.0) };
            this.w(px(cur_w)).opacity(alpha).overflow_hidden()
        },
    )
}

/// Cambio suave entre pestañas o vistas internas del panel lateral del editor (`160 ms`, `ease_out_fluid`).
pub fn animate_panel_swap(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(160)).with_easing(ease_out_fluid),
        |this, delta| {
            let shift = (1.0 - delta) * 8.0;
            this.opacity(delta).mt(px(shift))
        },
    )
}

/// Entrada suave de la hoja de documento al abrir o aplicar plantilla (`210 ms`, `ease_out_fluid`).
pub fn animate_sheet_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(210)).with_easing(ease_out_fluid),
        |this, delta| {
            let shift = (1.0 - delta) * 10.0;
            this.opacity(0.25 + 0.75 * delta).mt(px(shift))
        },
    )
}
