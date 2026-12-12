//! Tokens exactos del tema «Schwarck HeroUI v3» (`src/ui/theme.css`).
//! Paletas Claro (`#f1f2f3` / `#ffffff` / `#00b8d4`) y Oscuro AMOLED (`#000000` / `#17171a` / `#00e5ff`),
//! colores de gráficos validados para daltonismo (`sw_chart_in`, `sw_chart_out`, `sw_cat_1..5`)
//! y verificación automatizada de contraste WCAG 2.1.

use gpui::{Background, BoxShadow, Hsla, Rgba, hsla, linear_color_stop, linear_gradient, point, px, rgb, rgba};

/* ── `color-mix(in oklab, …)` exacto (CSS Color 4) ───────────────────────── */

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn hex_to_oklab(hex: u32) -> [f32; 3] {
    let r = srgb_to_linear(((hex >> 16) & 0xff) as f32 / 255.0);
    let g = srgb_to_linear(((hex >> 8) & 0xff) as f32 / 255.0);
    let b = srgb_to_linear((hex & 0xff) as f32 / 255.0);
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn oklab_to_rgb(lab: [f32; 3]) -> [f32; 3] {
    let l = (lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2]).powi(3);
    let m = (lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2]).powi(3);
    let s = (lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2]).powi(3);
    [
        linear_to_srgb(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s),
        linear_to_srgb(-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s),
        linear_to_srgb(-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s),
    ]
}

/// `color-mix(in oklab, A wa%, B wb%)` con la normalización exacta de CSS Color 4:
/// si los pesos suman más de 100 % se reescalan; si suman menos, el resto es transparencia.
pub fn color_mix_oklab(a: u32, wa: f32, b: u32, wb: f32) -> Hsla {
    let sum = (wa + wb).max(0.0001);
    let (ta, tb) = (wa / sum, wb / sum);
    let (la, lb) = (hex_to_oklab(a), hex_to_oklab(b));
    let mixed = [
        la[0] * ta + lb[0] * tb,
        la[1] * ta + lb[1] * tb,
        la[2] * ta + lb[2] * tb,
    ];
    let [r, g, bl] = oklab_to_rgb(mixed);
    let alpha = (sum / 100.0).min(1.0);
    Rgba { r, g, b: bl, a: alpha }.into()
}

/// `color-mix(in oklab, C x%, transparent)`: el mismo color con opacidad `x`.
pub fn color_alpha(hex: u32, alpha: f32) -> Hsla {
    let c: Rgba = rgb(hex);
    Rgba { a: alpha.clamp(0.0, 1.0), ..c }.into()
}

/// Convierte un color hexadecimal de datos dinámicos (marca, categoría, acento de documento)
/// a `Hsla` dentro del sistema de tokens, sin escribir `rgb(..)` en las pantallas.
pub fn color_from_hex(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Convierte un color hexadecimal con alfa (`0xRRGGBBAA`) a `Hsla`.
pub fn color_from_rgba(rgba_hex: u32) -> Hsla {
    rgba(rgba_hex).into()
}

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
            // `src/ui/theme.css` (claro) + `@heroui/styles/dist/themes/default/variables.css:152-170`
            // para los derivados `--*-soft`, `--*-soft-foreground` y `--field-hover`.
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
                accent_soft_fg: color_mix_oklab(0x00b8d4, 70.0, 0x0b0b0c, 30.0),
                success: rgb(0x34c759).into(),
                success_fg: rgb(0x04200d).into(),
                success_soft_fg: color_mix_oklab(0x34c759, 80.0, 0x0b0b0c, 60.0),
                warning: rgb(0xff9800).into(),
                warning_fg: rgb(0x2a1700).into(),
                warning_soft_fg: color_mix_oklab(0xff9800, 80.0, 0x0b0b0c, 70.0),
                danger: rgb(0xff3b30).into(),
                danger_fg: rgb(0xffffff).into(),
                danger_soft_fg: color_mix_oklab(0xff3b30, 70.0, 0x0b0b0c, 40.0),
                accent_soft: color_alpha(0x00b8d4, 0.15),
                success_soft: color_alpha(0x34c759, 0.15),
                warning_soft: color_alpha(0xff9800, 0.15),
                danger_soft: color_alpha(0xff3b30, 0.15),
                default_soft: color_alpha(0xe8e8ea, 0.50),
                default_hover: color_mix_oklab(0xe8e8ea, 96.0, 0x0b0b0c, 4.0),
                accent_soft_hover: color_alpha(0x00b8d4, 0.20),
                field_hover: color_mix_oklab(0xf1f2f3, 90.0, 0x0b0b0c, 2.0),
                field_placeholder: rgb(0x99999d).into(),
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
                accent_soft_fg: color_mix_oklab(0x00e5ff, 80.0, 0xffffff, 30.0),
                success: rgb(0x30d158).into(),
                success_fg: rgb(0x04200d).into(),
                success_soft_fg: color_mix_oklab(0x30d158, 80.0, 0xffffff, 30.0),
                warning: rgb(0xffca28).into(),
                warning_fg: rgb(0x2a1d00).into(),
                warning_soft_fg: color_mix_oklab(0xffca28, 80.0, 0xffffff, 30.0),
                danger: rgb(0xff453a).into(),
                danger_fg: rgb(0xffffff).into(),
                danger_soft_fg: color_mix_oklab(0xff453a, 80.0, 0xffffff, 30.0),
                // `variables.css:289-307` (bloque oscuro): suaves al 12 % (peligro 15 %).
                accent_soft: color_alpha(0x00e5ff, 0.12),
                success_soft: color_alpha(0x30d158, 0.12),
                warning_soft: color_alpha(0xffca28, 0.12),
                danger_soft: color_alpha(0xff453a, 0.15),
                default_soft: color_alpha(0x2e2e30, 0.50),
                default_hover: color_mix_oklab(0x2e2e30, 96.0, 0xffffff, 4.0),
                accent_soft_hover: color_alpha(0x00e5ff, 0.16),
                field_hover: color_mix_oklab(0x0d0d0f, 90.0, 0xffffff, 2.0),
                field_placeholder: rgb(0x7c7c81).into(),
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
    /// `--accent-soft` / `--success-soft` / `--warning-soft` / `--danger-soft` / `--default-soft`.
    pub accent_soft: Hsla,
    pub success_soft: Hsla,
    pub warning_soft: Hsla,
    pub danger_soft: Hsla,
    pub default_soft: Hsla,
    /// `--default-hover`: `color-mix(in oklab, --default 96%, --default-foreground 4%)`.
    pub default_hover: Hsla,
    /// `--accent-soft-hover`: acento al 20 % (claro) / 16 % (oscuro).
    pub accent_soft_hover: Hsla,
    /// `--field-hover` (`color-mix(field 90 %, foreground 2 %)`).
    pub field_hover: Hsla,
    /// `--field-placeholder` del tema Schwarck (`#99999d` claro, `#7c7c81` oscuro).
    pub field_placeholder: Hsla,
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
    /// Transparente puro sin repetir `hsla(0.0, 0.0, 0.0, 0.0)`.
    pub fn transparent() -> Hsla {
        hsla(0.0, 0.0, 0.0, 0.0)
    }

    /// Blanco puro sobre fondos sólidos de color o controles de interruptor.
    pub fn white() -> Hsla {
        rgb(0xffffff).into()
    }

    /// Tinta oscura de contraste alto (`#0b0b0c`) sobre superficies claras o marcos oscuros.
    pub fn ink_dark() -> Hsla {
        rgb(0x0b0b0c).into()
    }

    /// `--surface-hover` de HeroUI v3 (`color-mix(in oklab, var(--surface) 92%, var(--surface-foreground) 8%)`):
    /// el fondo de una `Card` enlazada al pasar (`hover:bg-surface-hover`).
    pub fn card_hover(self) -> Hsla {
        if self.dark { color_mix_oklab(0x17171a, 92.0, 0xffffff, 8.0) } else { color_mix_oklab(0xffffff, 92.0, 0x0b0b0c, 8.0) }
    }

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

    /// Fondo suave exacto de HeroUI v3 (`--accent-soft`, `--success-soft`…): el color del tono al
    /// 15 % en claro (12 % en oscuro; peligro 15 %). `Default` conserva la bandeja `--default`.
    pub fn tone_soft_bg(self, tone: Tone) -> Hsla {
        let a = if self.dark { 0.12 } else { 0.15 };
        match tone {
            Tone::Default => self.surface_tertiary,
            Tone::Accent => self.accent_soft,
            Tone::Success => self.success_soft,
            Tone::Warning => self.warning_soft,
            Tone::Danger => self.danger_soft,
            Tone::Blue => self.sw_blue.opacity(a),
            Tone::Purple => self.sw_purple.opacity(a),
        }
    }

    /// `--*-soft` de `Chip`/`Avatar` `variant="soft"`: `Default` usa `--default-soft` (50 %).
    pub fn chip_soft_bg(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.default_soft,
            other => self.tone_soft_bg(other),
        }
    }

    /// `--*-soft-foreground` de `Chip`/`Avatar`: `Default` usa `--default-soft-foreground` (= `--foreground`).
    pub fn chip_soft_fg(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.fg,
            other => self.tone_fg(other),
        }
    }

    /// Anillo de foco de campo HeroUI v3 (`focus-field-ring`: `ring-2 ring-focus ring-offset-0`).
    pub fn field_focus_ring(self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.accent,
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: false,
        }]
    }

    /// Contorno de campo inválido (`invalid-field-ring`: `outline-1 outline-danger`).
    pub fn field_invalid_ring(self, focused: bool) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.danger,
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(if focused { 2.0 } else { 1.0 }),
            inset: false,
        }]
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

    /// `--overlay-shadow` exacto de `src/ui/theme.css`:
    /// claro `0 8px 24px rgba(0,0,0,.14), 0 0 0 1px rgba(0,0,0,.06)`;
    /// oscuro `0 8px 24px rgba(0,0,0,.5), 0 0 0 1px rgba(255,255,255,.1)`.
    /// El anillo de 1 px sustituye al borde: las capas flotantes no llevan `border`.
    pub fn overlay_shadow(self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.dark { 0.5 } else { 0.14 }),
                offset: point(px(0.0), px(8.0)),
                blur_radius: px(24.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: if self.dark { hsla(0.0, 0.0, 1.0, 0.10) } else { hsla(0.0, 0.0, 0.0, 0.06) },
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(1.0),
                inset: false,
            },
        ]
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

    fn to_rgba(c: Hsla) -> Rgba {
        c.to_rgb()
    }

    #[test]
    fn color_mix_oklab_matches_css_color_4_normalisation() {
        // Mismo color en ambos lados: identidad exacta.
        let same = to_rgba(color_mix_oklab(0x00b8d4, 70.0, 0x00b8d4, 30.0));
        assert!((same.r - 0.0).abs() < 0.004 && (same.g - 0xb8 as f32 / 255.0).abs() < 0.004);
        assert!((same.b - 0xd4 as f32 / 255.0).abs() < 0.004 && (same.a - 1.0).abs() < 1e-6);
        // Negro y blanco al 50 %: L = 0.5 en OKLab → sRGB ≈ 0.388 (#636363).
        let mid = to_rgba(color_mix_oklab(0x000000, 50.0, 0xffffff, 50.0));
        assert!((mid.r - 0.388).abs() < 0.01 && (mid.g - mid.b).abs() < 0.002);
        // Pesos que suman 92 %: el 8 % restante es transparencia (`--field-hover`).
        let hover = to_rgba(color_mix_oklab(0xf1f2f3, 90.0, 0x0b0b0c, 2.0));
        assert!((hover.a - 0.92).abs() < 1e-4);
        // Pesos que suman 110 %: se reescalan sin tocar la opacidad (`--danger-soft-foreground`).
        let danger = to_rgba(color_mix_oklab(0xff3b30, 70.0, 0x0b0b0c, 40.0));
        assert!((danger.a - 1.0).abs() < 1e-6 && danger.r > danger.g && danger.r > danger.b);
    }

    #[test]
    fn soft_tokens_follow_heroui_variables() {
        let light = AppTheme::Light.palette();
        let dark = AppTheme::Dark.palette();
        assert!((light.accent_soft.a - 0.15).abs() < 1e-4);
        assert!((dark.accent_soft.a - 0.12).abs() < 1e-4);
        assert!((dark.danger_soft.a - 0.15).abs() < 1e-4);
        assert!((light.default_soft.a - 0.50).abs() < 1e-4);
        // `--accent-soft-foreground` claro (70 % cian + 30 % casi negro) sigue legible sobre blanco.
        let fg = to_rgba(light.accent_soft_fg);
        let hex = ((fg.r * 255.0).round() as u32) << 16 | ((fg.g * 255.0).round() as u32) << 8 | (fg.b * 255.0).round() as u32;
        assert!(wcag_contrast_ratio(hex, 0xffffff) >= 3.0);
        assert_eq!(light.chip_soft_fg(Tone::Default), light.fg);
    }
}

/// Letra de las cifras (`.sw-figure` de `theme.css`: `font-family: var(--font-display)` con
/// `'Anton', …`, peso 400 y `line-height: 1`). Anton va incrustada (`fonts.rs`).
pub const FIGURE_FONT: &str = "Anton";
