//! Tokens del sistema de diseño Schwarck HeroUI v3:
//! - [`color`]: `Palette`, `AppTheme`, `Tone`, mezcla OKLab y helpers de color.
//! - [`space`]: `Space` (`Xs` 4 .. `Xxl` 32 px).
//! - [`radius`]: `Radius` (`Control` 12, `Card` 16, `Panel` 24, `Pill`).
//! - [`typography`]: `TextStyle` (`Caption`, `Body`, `BodyStrong`, `Title`, `Display`, `Figure`).
//! - [`size`]: `ControlSize` (`Sm` 32, `Md` 36, `Lg` 44 px).
//! - [`UiTokenExt`]: métodos ergonómicos sobre cualquier elemento `Styled` para usar tokens sin `px(..)`.

pub mod color;
pub mod radius;
pub mod size;
pub mod space;
pub mod typography;

pub use color::*;
pub use radius::*;
pub use size::*;
pub use space::*;
pub use typography::*;

use gpui::Styled;

/// Métodos de conveniencia para aplicar tokens de espaciado, radio, tipografía y alto de control
/// sobre cualquier elemento GPUI (`Div`, `Stateful<Div>`, etc.) sin escribir `px(..)` a mano.
pub trait UiTokenExt: Styled + Sized {
    fn gap_token(self, s: Space) -> Self {
        self.gap(s.px())
    }

    fn p_token(self, s: Space) -> Self {
        self.p(s.px())
    }

    fn px_token(self, s: Space) -> Self {
        self.px(s.px())
    }

    fn py_token(self, s: Space) -> Self {
        self.py(s.px())
    }

    fn pt_token(self, s: Space) -> Self {
        self.pt(s.px())
    }

    fn pb_token(self, s: Space) -> Self {
        self.pb(s.px())
    }

    fn rounded_token(self, r: Radius) -> Self {
        match r {
            Radius::Pill => self.rounded_full(),
            other => self.rounded(other.px()),
        }
    }

    fn h_control(self, size: ControlSize) -> Self {
        self.h(size.height_px())
    }

    fn text_token(self, style: TextStyle) -> Self {
        style.apply(self)
    }
}

impl<T: Styled> UiTokenExt for T {}
