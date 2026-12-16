//! Tokens tipográficos (`TextStyle`) de `schwarck-ui` (`PLAN_UX_COMPONENTES.md`).
//! Sustituyen los `text_size(px(..))` dispersos en las pantallas.

use crate::tokens::FIGURE_FONT;
use gpui::{FontWeight, Pixels, Styled, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextStyle {
    /// 11 px / 15 px · Regular — encabezados en mayúsculas (eyebrow), insignias y horas de lista.
    Micro,
    /// 12 px / 16 px · Regular — metadatos, notas, descripciones secundarias y subtítulos breves.
    Caption,
    /// 14 px / 20 px · Regular — cuerpo principal, celdas de lista y texto de lectura.
    Body,
    /// 14 px / 20 px · Medium — etiquetas de campo, botones, pestañas y filas destacadas.
    BodyStrong,
    /// 18 px / 24 px · SemiBold — títulos de tarjeta, bloque o diálogo.
    Title,
    /// 30 px / 36 px · SemiBold — título principal de pantalla (`PageHeader`).
    Display,
    /// 30 px / 30 px · Regular (`Anton`) — cifras grandes de KPI y estadísticas.
    Figure,
}

impl TextStyle {
    pub const fn size_f32(self) -> f32 {
        match self {
            TextStyle::Micro => 11.0,
            TextStyle::Caption => 12.0,
            TextStyle::Body | TextStyle::BodyStrong => 14.0,
            TextStyle::Title => 18.0,
            TextStyle::Display | TextStyle::Figure => 30.0,
        }
    }

    pub const fn line_height_f32(self) -> f32 {
        match self {
            TextStyle::Micro => 15.0,
            TextStyle::Caption => 16.0,
            TextStyle::Body | TextStyle::BodyStrong => 20.0,
            TextStyle::Title => 24.0,
            TextStyle::Display => 36.0,
            TextStyle::Figure => 30.0,
        }
    }

    pub fn size_px(self) -> Pixels {
        px(self.size_f32())
    }

    pub fn line_height_px(self) -> Pixels {
        px(self.line_height_f32())
    }

    pub const fn weight(self) -> FontWeight {
        match self {
            TextStyle::Micro | TextStyle::Caption | TextStyle::Body | TextStyle::Figure => FontWeight::NORMAL,
            TextStyle::BodyStrong => FontWeight::MEDIUM,
            TextStyle::Title | TextStyle::Display => FontWeight::SEMIBOLD,
        }
    }

    /// Aplica tamaño, interlineado, peso (y `FIGURE_FONT` en `Figure`) al elemento GPUI.
    pub fn apply<E: Styled>(self, el: E) -> E {
        let el = el
            .text_size(self.size_px())
            .line_height(self.line_height_px())
            .font_weight(self.weight());
        if matches!(self, TextStyle::Figure) {
            el.font_family(FIGURE_FONT)
        } else {
            el
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_styles_have_ordered_sizes() {
        assert!(TextStyle::Micro.size_f32() < TextStyle::Caption.size_f32());
        assert!(TextStyle::Caption.size_f32() < TextStyle::Body.size_f32());
        assert_eq!(TextStyle::Body.size_f32(), TextStyle::BodyStrong.size_f32());
        assert!(TextStyle::Body.size_f32() < TextStyle::Title.size_f32());
        assert!(TextStyle::Title.size_f32() < TextStyle::Display.size_f32());
        assert_eq!(TextStyle::Figure.size_f32(), TextStyle::Figure.line_height_f32());
    }
}
