//! Biblioteca completa de botones HeroUI (`src/ui/catalog/acciones.jsx`):
//! - Variantes: `Primary`, `Secondary`, `Tertiary`, `Soft(Tone)`, `Outline`, `Ghost`, `Danger`, `DangerSoft`.
//! - Tamaños: `Sm`, `Md`, `Lg`.
//! - Estados: `disabled`, `pending` (con indicador visual).
//! - Compuestos: `icon_button`, `close_button`, `toggle_button`, `button_group`, `icon_pill`.

use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, hsla, px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnVariant {
    Primary,
    Secondary,
    Tertiary,
    Soft(Tone),
    Outline,
    Ghost,
    Danger,
    DangerSoft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnSize {
    Sm,
    Md,
    Lg,
}

impl BtnSize {
    fn padding(self) -> (f32, f32) {
        match self {
            BtnSize::Sm => (12.0, 6.0),
            BtnSize::Md => (16.0, 8.0),
            BtnSize::Lg => (22.0, 11.0),
        }
    }

    fn icon_box(self) -> f32 {
        match self {
            BtnSize::Sm => 32.0,
            BtnSize::Md => 38.0,
            BtnSize::Lg => 44.0,
        }
    }
}

fn resolve_colors(variant: BtnVariant, p: Palette) -> (Hsla, Hsla, Hsla, Option<Hsla>) {
    match variant {
        BtnVariant::Primary => (p.accent, p.accent_hover, p.accent_fg, None),
        BtnVariant::Secondary => (p.surface_tertiary, p.surface_hover, p.fg, None),
        BtnVariant::Tertiary => (p.surface_secondary, p.surface_tertiary, p.fg, Some(p.border)),
        BtnVariant::Soft(tone) => (
            p.tone_soft_bg(tone),
            p.tone_fg(tone).opacity(if p.dark { 0.25 } else { 0.20 }),
            p.tone_fg(tone),
            None,
        ),
        BtnVariant::Outline => (
            hsla(0.0, 0.0, 0.0, 0.0),
            p.surface_secondary,
            p.fg,
            Some(p.separator),
        ),
        BtnVariant::Ghost => (hsla(0.0, 0.0, 0.0, 0.0), p.surface_tertiary, p.fg, None),
        BtnVariant::Danger => (
            p.danger,
            p.danger.opacity(0.88),
            p.danger_fg,
            None,
        ),
        BtnVariant::DangerSoft => (
            p.tone_soft_bg(Tone::Danger),
            p.danger.opacity(if p.dark { 0.25 } else { 0.20 }),
            p.danger,
            None,
        ),
    }
}

/// Botón HeroUI completo con tamaño, estado `disabled` y `pending`, y feedback táctil `.active(...)`.
pub fn hero_button_ex(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    disabled: bool,
    pending: bool,
    p: Palette,
) -> Stateful<Div> {
    let (bg, hover_bg, fg, border) = resolve_colors(variant, p);
    let (px_val, py_val) = size.padding();

    let mut btn = div()
        .id(id)
        .px(px(px_val))
        .py(px(py_val))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0));

    btn = match size {
        BtnSize::Sm => btn.text_xs(),
        BtnSize::Md => btn.text_sm(),
        BtnSize::Lg => btn.text_base(),
    };

    if let Some(b) = border {
        btn = btn.border_1().border_color(b);
    }

    if disabled || pending {
        btn = btn.opacity(0.55);
    } else {
        btn = btn
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .active(|s| s.opacity(0.84));
    }

    if pending {
        btn = btn.child("◌");
    }

    btn.child(label.into())
}

/// Atajo ergonómico para botón tamaño `Sm` activo (el más usado en barras y tarjetas).
pub fn hero_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    p: Palette,
) -> Stateful<Div> {
    hero_button_ex(id, label, variant, BtnSize::Sm, false, false, p)
}

/// Botón circular de solo icono (`Button isIconOnly`).
pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    let (bg, hover_bg, fg, border) = resolve_colors(variant, p);
    let dim = size.icon_box();
    let mut btn = div()
        .id(id)
        .w(px(dim))
        .h(px(dim))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(hover_bg))
        .active(|s| s.opacity(0.82));
    if let Some(b) = border {
        btn = btn.border_1().border_color(b);
    }
    btn.child(glyph.into())
}

/// `CloseButton` HeroUI (`×` circular sutil para modales y popovers).
pub fn close_button(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    icon_button(id, "✕", BtnVariant::Ghost, BtnSize::Sm, p)
}

/// `ToggleButton` HeroUI (se invierte al estar seleccionado).
pub fn toggle_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let (bg, fg) = if selected {
        (p.fg, p.bg)
    } else {
        (p.surface_secondary, p.muted)
    };
    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0))
        .hover(move |s| if selected { s } else { s.bg(p.surface_tertiary).text_color(p.fg) })
        .active(|s| s.opacity(0.86))
        .child(label.into())
}

/// `ButtonGroup` HeroUI: píldora unida con separadores verticales finos entre botones.
pub fn button_group(items: Vec<AnyElement>, p: Palette) -> Div {
    let mut row = div()
        .rounded_full()
        .bg(p.surface_tertiary)
        .p(px(2.0))
        .flex()
        .items_center();
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            row = row.child(div().w(px(1.0)).h(px(16.0)).bg(p.separator));
        }
        row = row.child(item);
    }
    row
}

/// Píldora ligera para herramientas de la isla flotante (Buscar, Alertas, Tema, Sync).
pub fn icon_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.0))
        .px(px(11.0))
        .rounded_full()
        .bg(if active {
            p.tone_soft_bg(Tone::Warning)
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .text_color(if active { p.warning } else { p.fg })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .hover(move |s| s.bg(p.surface_tertiary))
        .active(|s| s.opacity(0.84))
        .child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::AppTheme;

    #[test]
    fn all_hero_button_variants_and_sizes_resolve_valid_colors() {
        let variants = [
            BtnVariant::Primary,
            BtnVariant::Secondary,
            BtnVariant::Tertiary,
            BtnVariant::Soft(Tone::Accent),
            BtnVariant::Soft(Tone::Success),
            BtnVariant::Soft(Tone::Warning),
            BtnVariant::Soft(Tone::Danger),
            BtnVariant::Outline,
            BtnVariant::Ghost,
            BtnVariant::Danger,
            BtnVariant::DangerSoft,
        ];
        for theme in [AppTheme::Light, AppTheme::Dark] {
            let p = theme.palette();
            for v in variants {
                let (_bg, _hover, fg, _border) = resolve_colors(v, p);
                assert!(fg.a > 0.5, "Texto de botón siempre debe ser visible");
            }
        }
        assert!(BtnSize::Lg.icon_box() > BtnSize::Md.icon_box());
        assert!(BtnSize::Md.icon_box() > BtnSize::Sm.icon_box());
    }
}
