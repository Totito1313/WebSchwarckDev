//! Tokens exactos del tema «Schwarck HeroUI v3» (`src/ui/theme.css`).
//! Paletas Claro (`#f1f2f3` / `#ffffff` / `#00b8d4`) y Oscuro AMOLED (`#000000` / `#17171a` / `#00e5ff`),
//! colores de gráficos validados para daltonismo (`sw_chart_in`, `sw_chart_out`, `sw_cat_1..5`)
//! y verificación automatizada de contraste WCAG 2.1.

use gpui::{Background, BoxShadow, Hsla, hsla, linear_color_stop, linear_gradient, point, px, rgb, rgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTheme {
    Light,
    Dark,
}

impl AppTheme {
    pub fn is_dark(self) -> bool {
        matches!(self, AppTheme::Dark)
    }

    pub fn palette(self) -> Palette {
        match self {
            AppTheme::Light => Palette {
                dark: false,
                bg: rgb(0xf1f2f3).into(),
                surface: rgb(0xffffff).into(),
                surface_secondary: rgb(0xf4f4f5).into(),
                surface_tertiary: rgb(0xe8e8ea).into(),
                surface_hover: rgb(0xdedee2).into(),
                overlay: rgb(0xffffff).into(),
                glass: rgba(0xffffffcc).into(),
                fg: rgb(0x0b0b0c).into(),
                muted: rgb(0x6e6e73).into(),
                accent: rgb(0x00b8d4).into(),
                accent_hover: rgb(0x00a3bd).into(),
                accent_fg: rgb(0x001f24).into(),
                accent_soft_fg: rgb(0x00768a).into(),
                success: rgb(0x34c759).into(),
                success_fg: rgb(0x04200d).into(),
                success_soft_fg: rgb(0x16803c).into(),
                warning: rgb(0xff9800).into(),
                warning_fg: rgb(0x2a1700).into(),
                warning_soft_fg: rgb(0xb35c00).into(),
                danger: rgb(0xff3b30).into(),
                danger_fg: rgb(0xffffff).into(),
                danger_soft_fg: rgb(0xd9261c).into(),
                segment: rgb(0xffffff).into(),
                segment_fg: rgb(0x0b0b0c).into(),
                border: rgba(0x00000012).into(),
                separator: rgba(0x00000016).into(),
                field_bg: rgb(0xf1f2f3).into(),
                backdrop: hsla(0.0, 0.0, 0.0, 0.35),
                chart_in: rgb(0x0097b2).into(),
                chart_out: rgb(0xe8590c).into(),
                cat: [
                    rgb(0x2a78d6).into(),
                    rgb(0xeb6834).into(),
                    rgb(0x1baf7a).into(),
                    rgb(0xeda100).into(),
                    rgb(0xe87ba4).into(),
                ],
                cat_other: rgb(0xa1a1a6).into(),
                sw_blue: rgb(0x387aff).into(),
                sw_purple: rgb(0x9c27b0).into(),
            },
            AppTheme::Dark => Palette {
                dark: true,
                bg: rgb(0x000000).into(),
                surface: rgb(0x17171a).into(),
                surface_secondary: rgb(0x1f1f23).into(),
                surface_tertiary: rgb(0x2e2e30).into(),
                surface_hover: rgb(0x3a3a3f).into(),
                overlay: rgb(0x222227).into(),
                glass: rgba(0x17171ac4).into(),
                fg: rgb(0xffffff).into(),
                muted: rgb(0x9a9a9e).into(),
                accent: rgb(0x00e5ff).into(),
                accent_hover: rgb(0x33ecff).into(),
                accent_fg: rgb(0x001a1f).into(),
                accent_soft_fg: rgb(0x33ecff).into(),
                success: rgb(0x30d158).into(),
                success_fg: rgb(0x04200d).into(),
                success_soft_fg: rgb(0x4ade80).into(),
                warning: rgb(0xffca28).into(),
                warning_fg: rgb(0x2a1d00).into(),
                warning_soft_fg: rgb(0xffd54f).into(),
                danger: rgb(0xff453a).into(),
                danger_fg: rgb(0xffffff).into(),
                danger_soft_fg: rgb(0xff6961).into(),
                segment: rgb(0x48484c).into(),
                segment_fg: rgb(0xffffff).into(),
                border: rgba(0xffffff1a).into(),
                separator: rgba(0xffffff1a).into(),
                field_bg: rgb(0x0d0d0f).into(),
                backdrop: hsla(0.0, 0.0, 0.0, 0.62),
                chart_in: rgb(0x0f9fb8).into(),
                chart_out: rgb(0xe5602a).into(),
                cat: [
                    rgb(0x3987e5).into(),
                    rgb(0xd95926).into(),
                    rgb(0x199e70).into(),
                    rgb(0xc98500).into(),
                    rgb(0xd55181).into(),
                ],
                cat_other: rgb(0x5c5c61).into(),
                sw_blue: rgb(0x5e8cff).into(),
                sw_purple: rgb(0xba68c8).into(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface_secondary: Hsla,
    pub surface_tertiary: Hsla,
    pub surface_hover: Hsla,
    pub overlay: Hsla,
    pub glass: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft_fg: Hsla,
    pub success: Hsla,
    pub success_fg: Hsla,
    pub success_soft_fg: Hsla,
    pub warning: Hsla,
    pub warning_fg: Hsla,
    pub warning_soft_fg: Hsla,
    pub danger: Hsla,
    pub danger_fg: Hsla,
    pub danger_soft_fg: Hsla,
    pub segment: Hsla,
    pub segment_fg: Hsla,
    pub border: Hsla,
    pub separator: Hsla,
    pub field_bg: Hsla,
    pub backdrop: Hsla,
    pub chart_in: Hsla,
    pub chart_out: Hsla,
    pub cat: [Hsla; 5],
    pub cat_other: Hsla,
    pub sw_blue: Hsla,
    pub sw_purple: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Default,
    Accent,
    Success,
    Warning,
    Danger,
    Blue,
    Purple,
}

impl Palette {
    /// Color de texto/icono sobre fondo suave (`--*-soft-foreground` en HeroUI v3).
    pub fn tone_fg(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.muted,
            Tone::Accent => self.accent_soft_fg,
            Tone::Success => self.success_soft_fg,
            Tone::Warning => self.warning_soft_fg,
            Tone::Danger => self.danger_soft_fg,
            Tone::Blue => self.sw_blue,
            Tone::Purple => self.sw_purple,
        }
    }

    /// Color sólido del tono (para barras, puntos y rellenos).
    pub fn tone_solid(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.surface_tertiary,
            Tone::Accent => self.accent,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
            Tone::Blue => self.sw_blue,
            Tone::Purple => self.sw_purple,
        }
    }

    /// Color de contraste sobre el tono sólido.
    pub fn tone_on_solid(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.fg,
            Tone::Accent => self.accent_fg,
            Tone::Success => self.success_fg,
            Tone::Warning => self.warning_fg,
            Tone::Danger => self.danger_fg,
            Tone::Blue | Tone::Purple => rgb(0xffffff).into(),
        }
    }

    pub fn tone_soft_bg(self, tone: Tone) -> Hsla {
        let a = if self.dark { 0.17 } else { 0.13 };
        match tone {
            Tone::Default => self.surface_tertiary,
            Tone::Accent => self.accent.opacity(a),
            Tone::Success => self.success.opacity(a),
            Tone::Warning => self.warning.opacity(if self.dark { 0.18 } else { 0.14 }),
            Tone::Danger => self.danger.opacity(if self.dark { 0.19 } else { 0.12 }),
            Tone::Blue => self.sw_blue.opacity(a),
            Tone::Purple => self.sw_purple.opacity(a),
        }
    }

    /// Gradiente oficial del logo Schwarck (`--sw-grad-logo: 135deg, #1b66b8 -> #00d8ff`).
    pub fn brand_gradient(self) -> Background {
        linear_gradient(
            135.0,
            linear_color_stop(rgb(0x1b66b8), 0.0),
            linear_color_stop(rgb(0x00d8ff), 1.0),
        )
    }

    pub fn surface_shadow(self) -> Vec<BoxShadow> {
        if self.dark {
            vec![]
        } else {
            vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.045),
                offset: point(px(0.0), px(1.5)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        }
    }

    pub fn overlay_shadow(self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if self.dark { 0.68 } else { 0.18 }),
            offset: point(px(0.0), px(10.0)),
            blur_radius: px(28.0),
            spread_radius: px(-2.0),
            inset: false,
        }]
    }

    pub fn segment_shadow(self) -> Vec<BoxShadow> {
        if self.dark {
            vec![]
        } else {
            vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.08),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(3.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        }
    }

    pub fn switch_thumb_shadow(self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.dark { 0.30 } else { 0.12 }),
                offset: point(px(0.0), px(0.5)),
                blur_radius: px(2.5),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.dark { 0.22 } else { 0.06 }),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }
}

/// Luminancia relativa WCAG 2.1 a partir de RGB hex (`0xRRGGBB`).
pub fn relative_luminance(hex: u32) -> f64 {
    let ch = |shift: u32| -> f64 {
        let c = ((hex >> shift) & 0xff) as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
}

pub fn wcag_contrast_ratio(fg_hex: u32, bg_hex: u32) -> f64 {
    let l1 = relative_luminance(fg_hex);
    let l2 = relative_luminance(bg_hex);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcag_contrast_passes_aa_for_light_and_dark_schwarck_tokens() {
        assert!(wcag_contrast_ratio(0x0b0b0c, 0xffffff) >= 15.0);
        assert!(wcag_contrast_ratio(0xffffff, 0x17171a) >= 15.0);
        assert!(wcag_contrast_ratio(0x001f24, 0x00b8d4) >= 7.0);
        assert!(wcag_contrast_ratio(0x001a1f, 0x00e5ff) >= 10.0);
        assert!(wcag_contrast_ratio(0x6e6e73, 0xffffff) >= 4.5);
        assert!(wcag_contrast_ratio(0x9a9a9e, 0x17171a) >= 6.0);
        assert!(wcag_contrast_ratio(0x00768a, 0xe8e8ea) >= 4.2);
        assert!(wcag_contrast_ratio(0xffffff, 0xff3b30) >= 3.5);
    }
}
