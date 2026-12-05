//! Motor de animaciones y transiciones nativas GPU a 120 FPS sobre `gpui::AnimationExt`.
//! Provee:
//! - Transiciones suaves de entrada entre pantallas (fade + deslizamiento `ease_out_quint`).
//! - Entrada elástica de modales y popovers.
//! - Crecimiento animado de barras en gráficos (`ComposedChart`) y medidores de progreso.
//! - Pulso suave para indicadores en vivo (cronómetro activo, sincronización).

use gpui::{
    Animation, AnimationElement, AnimationExt, Div, ElementId, Styled, ease_in_out, ease_out_quint,
    pulsating_between, px,
};
use std::time::Duration;

/// Transición de entrada entre pantallas (`220 ms`, `ease_out_quint`): opacidad 0→1 + desplazamiento 12→0 px.
pub fn animate_screen_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
        |this, delta| {
            let offset = (1.0 - delta) * 12.0;
            this.opacity(delta).mt(px(offset))
        },
    )
}

/// Transición de entrada para tarjetas de modal/hoja (`190 ms`, `ease_out_quint`).
pub fn animate_modal_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint()),
        |this, delta| {
            let offset = (1.0 - delta) * 16.0;
            this.opacity(delta).mt(px(offset))
        },
    )
}

/// Transición suave para notificaciones flotantes Toast (`220 ms`, `ease_out_quint`).
pub fn animate_toast_enter(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
        |this, delta| {
            let offset = (1.0 - delta) * 14.0;
            this.opacity(delta).mb(px(-offset))
        },
    )
}

/// Animación de crecimiento vertical para barras de gráficos (`360 ms`, `ease_out_quint`).
pub fn animate_bar_height(
    id: impl Into<ElementId>,
    target_px: f32,
    el: Div,
) -> AnimationElement<Div> {
    let clamped = target_px.max(2.0);
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(360)).with_easing(ease_out_quint()),
        move |this, delta| this.h(px((clamped * delta).max(2.0))),
    )
}

/// Animación de crecimiento horizontal para barras de progreso y medidores (`340 ms`, `ease_in_out`).
pub fn animate_meter_width(
    id: impl Into<ElementId>,
    target_px: f32,
    el: Div,
) -> AnimationElement<Div> {
    let clamped = target_px.max(0.0);
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(340)).with_easing(ease_in_out),
        move |this, delta| this.w(px(clamped * delta)),
    )
}

/// Pulso continuo para puntos de estado en vivo (cronómetro en marcha / sync).
pub fn animate_live_dot(id: impl Into<ElementId>, el: Div) -> AnimationElement<Div> {
    el.with_animation(
        id,
        Animation::new(Duration::from_millis(1100))
            .repeat()
            .with_easing(pulsating_between(0.35, 1.0)),
        |this, delta| this.opacity(delta),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_functions_stay_within_normalized_bounds() {
        let ease = ease_out_quint();
        assert!((ease(0.0) - 0.0).abs() < 1e-5);
        assert!((ease(1.0) - 1.0).abs() < 1e-5);
        assert!(ease(0.5) > 0.85, "ease_out_quint debe acelerar rápido y frenar suave");

        let pulse = pulsating_between(0.35, 1.0);
        assert!(pulse(0.0) >= 0.34 && pulse(0.5) <= 1.01);
    }
}
