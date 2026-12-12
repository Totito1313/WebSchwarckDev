//! Tamaños (`XS`–`XL`), densidad (`Compact` / `Regular` / `Expanded`) y ajuste de filas para el
//! motor único de widgets (`PLAN_UX_COMPONENTES.md`, Fase 5: cierra #21, #24, #25, #26).

/// Los cinco tamaños oficiales que admite todo widget en Inicio, Marketing y Portal.
pub const ALL_WIDGET_SIZES: &[&str] = &["xs", "s", "m", "l", "xl"];

/// Tamaño de un widget en la rejilla de 12 columnas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidgetSize {
    Xs,
    S,
    M,
    L,
    Xl,
}

impl WidgetSize {
    pub fn parse(size: &str) -> Self {
        match size {
            "xs" => Self::Xs,
            "s" => Self::S,
            "m" => Self::M,
            "l" => Self::L,
            _ => Self::Xl,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Xs => "xs",
            Self::S => "s",
            Self::M => "m",
            Self::L => "l",
            Self::Xl => "xl",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Xs => "XS",
            Self::S => "S",
            Self::M => "M",
            Self::L => "L",
            Self::Xl => "XL",
        }
    }

    /// Columnas en la rejilla de 12: `XS=3`, `S=4`, `M=6`, `L=8`, `XL=12`.
    pub const fn span(self) -> u16 {
        match self {
            Self::Xs => 3,
            Self::S => 4,
            Self::M => 6,
            Self::L => 8,
            Self::Xl => 12,
        }
    }

    /// Regla común de densidad: `XS`/`S` -> `Compact`, `M` -> `Regular`, `L`/`XL` -> `Expanded`.
    pub const fn density(self) -> Density {
        match self {
            Self::Xs | Self::S => Density::Compact,
            Self::M => Density::Regular,
            Self::L | Self::Xl => Density::Expanded,
        }
    }

    /// El tamaño más grande que cabe dentro de un hueco libre de `rem` columnas (para soltar en huecos).
    pub const fn fit_columns(rem: u16) -> Option<Self> {
        if rem >= 12 {
            Some(Self::Xl)
        } else if rem >= 8 {
            Some(Self::L)
        } else if rem >= 6 {
            Some(Self::M)
        } else if rem >= 4 {
            Some(Self::S)
        } else if rem >= 3 {
            Some(Self::Xs)
        } else {
            None
        }
    }
}

/// Densidad visual común de un widget según su ancho actual (Regla 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    /// `XS` y `S`: resumen conciso sin perder lo importante.
    Compact,
    /// `M`: vista equilibrada estándar.
    Regular,
    /// `L` y `XL`: más detalle, más filas o rejilla multicolor/multicolumnas.
    Expanded,
}

impl Density {
    pub fn from_size(size: &str) -> Self {
        WidgetSize::parse(size).density()
    }

    pub const fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }

    pub const fn is_expanded(self) -> bool {
        matches!(self, Self::Expanded)
    }

    /// Número orientativo de filas para widgets de lista según la densidad.
    pub const fn list_limit(self) -> usize {
        match self {
            Self::Compact => 4,
            Self::Regular => 6,
            Self::Expanded => 9,
        }
    }

    /// Columnas internas recomendadas para tarjetas en rejilla dentro de un widget.
    pub const fn inner_cols(self) -> u16 {
        match self {
            Self::Compact => 1,
            Self::Regular => 2,
            Self::Expanded => 3,
        }
    }
}

/// Columnas en la rejilla de 12 para una cadena de tamaño (`"xs"`..`"xl"`).
pub fn widget_span(size: &str) -> u16 {
    WidgetSize::parse(size).span()
}

/// Fuera de «Personalizar», el último widget de una fila incompleta crece hasta llenar las 12
/// columnas para no dejar zonas negras a su derecha.
pub fn fill_spans(spans: &[u16]) -> Vec<u16> {
    let mut out: Vec<u16> = spans.iter().map(|s| (*s).clamp(1, 12)).collect();
    let mut used = 0u16;
    let mut last: Option<usize> = None;
    for i in 0..out.len() {
        if used > 0 && used + out[i] > 12 {
            if let Some(j) = last {
                out[j] += 12 - used;
            }
            used = 0;
        }
        used += out[i];
        last = Some(i);
        if used == 12 {
            used = 0;
            last = None;
        }
    }
    if used > 0
        && let Some(j) = last
    {
        out[j] += 12 - used;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_sizes_map_to_spans_densities_and_gap_fit() {
        assert_eq!(ALL_WIDGET_SIZES, &["xs", "s", "m", "l", "xl"]);
        assert_eq!(
            [WidgetSize::Xs, WidgetSize::S, WidgetSize::M, WidgetSize::L, WidgetSize::Xl].map(WidgetSize::span),
            [3, 4, 6, 8, 12]
        );
        assert_eq!(Density::from_size("xs"), Density::Compact);
        assert_eq!(Density::from_size("s"), Density::Compact);
        assert_eq!(Density::from_size("m"), Density::Regular);
        assert_eq!(Density::from_size("l"), Density::Expanded);
        assert_eq!(Density::from_size("xl"), Density::Expanded);
        assert_eq!(WidgetSize::fit_columns(2), None);
        assert_eq!(WidgetSize::fit_columns(3), Some(WidgetSize::Xs));
        assert_eq!(WidgetSize::fit_columns(5), Some(WidgetSize::S));
        assert_eq!(WidgetSize::fit_columns(7), Some(WidgetSize::M));
        assert_eq!(WidgetSize::fit_columns(9), Some(WidgetSize::L));
        assert_eq!(WidgetSize::fit_columns(12), Some(WidgetSize::Xl));
    }

    #[test]
    fn fill_spans_eliminates_trailing_row_gaps() {
        assert_eq!(fill_spans(&[4, 6, 8]), vec![4, 8, 12]);
        assert_eq!(fill_spans(&[3, 3, 3, 3, 12]), vec![3, 3, 3, 3, 12]);
        assert_eq!(fill_spans(&[6, 4]), vec![6, 6]);
        assert_eq!(fill_spans(&[]), Vec::<u16>::new());
    }
}
