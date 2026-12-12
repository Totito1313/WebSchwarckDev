//! Tokens de tamaño de control (`ControlSize`) de `schwarck-ui` (`PLAN_UX_COMPONENTES.md`).
//! Unifica altos de botones, buscadores, selectores y steppers (`Sm` 32, `Md` 36, `Lg` 44 px).

use crate::tokens::Space;
use gpui::{Pixels, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlSize {
    /// 32 px — controles compactos de barra de herramientas, filtros y pestañas.
    Sm,
    /// 36 px — tamaño estándar de campos, selectores, steppers y acciones de cabecera.
    #[default]
    Md,
    /// 44 px — acciones principales grandes y objetivos amplios.
    Lg,
}

impl ControlSize {
    pub const fn height(self) -> f32 {
        match self {
            ControlSize::Sm => 32.0,
            ControlSize::Md => 36.0,
            ControlSize::Lg => 44.0,
        }
    }

    pub fn height_px(self) -> Pixels {
        px(self.height())
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            ControlSize::Sm => Space::M.f32(),
            ControlSize::Md => Space::L.f32(),
            ControlSize::Lg => 20.0,
        }
    }

    pub fn pad_x_px(self) -> Pixels {
        px(self.pad_x())
    }

    pub const fn icon_px(self) -> f32 {
        match self {
            ControlSize::Sm => 14.0,
            ControlSize::Md => 16.0,
            ControlSize::Lg => 18.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_sizes_match_design_tokens() {
        assert_eq!(ControlSize::Sm.height(), 32.0);
        assert_eq!(ControlSize::Md.height(), 36.0);
        assert_eq!(ControlSize::Lg.height(), 44.0);
    }
}
