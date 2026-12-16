//! Tokens de radio de esquina (`Radius`) de `schwarck-ui` (`PLAN_UX_COMPONENTES.md`).
//! Sustituyen los 10 radios distintos escritos a mano en las pantallas.

use gpui::{Pixels, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radius {
    /// 8 px — insignias pequeñas, cuadros de color, miniaturas y chips compactos.
    Sm,
    /// 12 px — campos de entrada, botones compactos y filas de lista dentro de paneles.
    Control,
    /// 16 px — tarjetas compactas, mini stats, chips, filas de menú y celdas internas.
    Card,
    /// 24 px — tarjetas principales, paneles, modales y áreas vacías.
    Panel,
    /// Píldora completa (`rounded_full`) — botones, pestañas, avatares circulares y etiquetas.
    Pill,
}

impl Radius {
    pub const fn f32(self) -> f32 {
        match self {
            Radius::Sm => 8.0,
            Radius::Control => 12.0,
            Radius::Card => 16.0,
            Radius::Panel => 24.0,
            Radius::Pill => 9999.0,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.f32())
    }

    /// Radio para [`crate::feedback::Pressable::ripple`].
    pub const fn ripple(self) -> f32 {
        match self {
            Radius::Pill => f32::MAX,
            other => other.f32(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_scale_matches_design_tokens() {
        assert_eq!(Radius::Sm.f32(), 8.0);
        assert_eq!(Radius::Control.f32(), 12.0);
        assert_eq!(Radius::Card.f32(), 16.0);
        assert_eq!(Radius::Panel.f32(), 24.0);
        assert!(Radius::Pill.f32() >= 9999.0);
        assert_eq!(Radius::Pill.ripple(), f32::MAX);
    }
}
