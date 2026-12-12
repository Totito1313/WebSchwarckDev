//! Tokens de espaciado (`Space`) de `schwarck-ui` (`PLAN_UX_COMPONENTES.md`).
//! Sustituyen las separaciones `.gap(px(..))` y los rellenos escritos a mano.

use gpui::{Pixels, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Space {
    /// 4 px — separación mínima entre elementos pegados (p. ej. icono y punto, label y campo).
    Xs,
    /// 8 px — separación compacta entre controles de una fila o botones de acción.
    S,
    /// 12 px — separación estándar entre elementos de tarjeta, filas de barra o rejilla.
    M,
    /// 16 px — relleno estándar de tarjeta/widget y separación entre bloques hermanos.
    L,
    /// 24 px — separación entre secciones de una pantalla y relleno de paneles/modales.
    Xl,
    /// 32 px — aire mayor en encabezados o márgenes amplios.
    Xxl,
}

impl Space {
    pub const fn f32(self) -> f32 {
        match self {
            Space::Xs => 4.0,
            Space::S => 8.0,
            Space::M => 12.0,
            Space::L => 16.0,
            Space::Xl => 24.0,
            Space::Xxl => 32.0,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.f32())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_scale_matches_design_tokens() {
        assert_eq!(Space::Xs.f32(), 4.0);
        assert_eq!(Space::S.f32(), 8.0);
        assert_eq!(Space::M.f32(), 12.0);
        assert_eq!(Space::L.f32(), 16.0);
        assert_eq!(Space::Xl.f32(), 24.0);
        assert_eq!(Space::Xxl.f32(), 32.0);
    }
}
