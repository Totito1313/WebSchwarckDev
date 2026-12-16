//! Biblioteca completa de botones HeroUI v3 (`button.css`, `button-group.css`, `toggle-button.css`).
//! - Variantes: `Primary`, `Secondary` (texto accent-soft como HeroUI v3), `Tertiary`, `Soft(Tone)`,
//!   `Outline`, `Ghost`, `Danger`, `DangerSoft`.
//! - Tamaños exactos escritorio HeroUI v3: `Sm` (32px), `Md` (36px), `Lg` (40px).
//! - Iconos vectoriales `@gravity-ui/icons` nativos (leading/trailing), `Spinner` GPU en `pending`.
//! - Compuestos: `icon_button`, `close_button`, `toggle_button`, `button_group`, `toggle_button_group`,
//!   `split_button` (botón multifunción + flecha desplegable con `ButtonGroup.Separator`).

use crate::feedback::{Pressable, ripple_color, ripple_on};
use crate::tooltip::Tip;
use crate::icons::{IconName, icon, spinner_icon};
use crate::tokens::{ControlSize, Palette, Radius, Space, Tone, UiTokenExt};
use gpui::{
    AnyElement, Corners, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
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
    Xs,
    Sm,
    Md,
    Lg,
}

impl BtnSize {
    /// Medidas exactas HeroUI v3 (`button.css`: `md:h-8`, `md:h-9`, `md:h-10`) + `Xs` compacto.
    pub fn height(self) -> f32 {
        match self {
            BtnSize::Xs => 24.0,
            BtnSize::Sm => ControlSize::Sm.height(),
            BtnSize::Md => ControlSize::Md.height(),
            BtnSize::Lg => 40.0,
        }
    }

    pub fn pad_x(self) -> f32 {
        match self {
            BtnSize::Xs => Space::S.f32(),
            BtnSize::Sm => ControlSize::Sm.pad_x(),
            BtnSize::Md => ControlSize::Md.pad_x(),
            BtnSize::Lg => ControlSize::Lg.pad_x(),
        }
    }

    pub fn icon_px(self) -> f32 {
        match self {
            BtnSize::Xs => 13.0,
            BtnSize::Sm => ControlSize::Sm.icon_px(),
            BtnSize::Md => ControlSize::Md.icon_px(),
            BtnSize::Lg => ControlSize::Lg.icon_px(),
        }
    }
}

pub fn resolve_button_colors(variant: BtnVariant, p: Palette) -> (Hsla, Hsla, Hsla, Option<Hsla>) {
    match variant {
        BtnVariant::Primary => (p.accent, p.accent_hover, p.accent_fg, None),
        // HeroUI v3 `.button--secondary`: --default bg, --accent-soft-foreground text
        BtnVariant::Secondary => (p.surface_tertiary, p.surface_hover, p.accent_soft_fg, None),
        // HeroUI v3 `.button--tertiary`: --default bg, --default-foreground text
        BtnVariant::Tertiary => (p.surface_tertiary, p.surface_hover, p.fg, None),
        BtnVariant::Soft(tone) => (
            p.tone_soft_bg(tone),
            p.tone_solid(tone).opacity(if p.dark { 0.25 } else { 0.20 }),
            p.tone_fg(tone),
            None,
        ),
        BtnVariant::Outline => (
            Palette::transparent(),
            p.surface_tertiary.opacity(0.60),
            p.fg,
            Some(p.border),
        ),
        BtnVariant::Ghost => (Palette::transparent(), p.surface_tertiary, p.fg, None),
        BtnVariant::Danger => (p.danger, p.danger.opacity(0.88), p.danger_fg, None),
        BtnVariant::DangerSoft => (
            p.tone_soft_bg(Tone::Danger),
            p.danger.opacity(if p.dark { 0.26 } else { 0.20 }),
            p.danger_soft_fg,
            None,
        ),
    }
}

/// Color de la onda de pulsación según la variante: sobre fondo sólido usa su texto.
pub fn variant_ripple(variant: BtnVariant, p: Palette) -> Hsla {
    match variant {
        BtnVariant::Primary => ripple_on(p.accent_fg),
        BtnVariant::Danger => ripple_on(p.danger_fg),
        BtnVariant::Soft(_) | BtnVariant::DangerSoft => {
            let (_, _, fg, _) = resolve_button_colors(variant, p);
            fg.opacity(0.18)
        }
        _ => ripple_color(p),
    }
}

/// Botón completo HeroUI v3 con icono opcional a la izquierda y/o derecha, tamaños y estados.
#[allow(clippy::too_many_arguments)]
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    leading: Option<IconName>,
    trailing: Option<IconName>,
    disabled: bool,
    pending: bool,
    p: Palette,
) -> Stateful<Div> {
    let (bg, hover_bg, fg, border) = resolve_button_colors(variant, p);
    let h = size.height();
    let px_pad = size.pad_x();
    let ic = size.icon_px();

    let mut el = div()
        .id(id)
        .h(px(h))
        .px(px(px_pad))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0));

    // En HeroUI v3 (`button.css:5, 69`), `.button` y `.button--sm` comparten `text-sm font-medium` (14 px / 500).
    el = match size {
        BtnSize::Xs => el.text_xs(),
        BtnSize::Sm | BtnSize::Md => el.text_sm(),
        BtnSize::Lg => el.text_base(),
    };

    if let Some(bc) = border {
        el = el.border_1().border_color(bc);
    }

    if disabled || pending {
        el = el.opacity(if pending { 0.78 } else { 0.45 });
    } else {
        el = el
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .active(move |s| s.bg(hover_bg).opacity(0.88))
            .ripple(variant_ripple(variant, p), f32::MAX);
    }

    if pending {
        el = el.child(spinner_icon(ic, fg));
    } else if let Some(ico) = leading {
        el = el.child(icon(ico, ic, fg));
    }

    el = el.child(label.into());

    if let Some(ico) = trailing {
        el = el.child(icon(ico, (ic - 2.0).max(12.0), fg));
    }

    el
}

/// Atajo frecuente: botón tamaño `Sm` sin iconos.
pub fn hero_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    p: Palette,
) -> Stateful<Div> {
    button(id, label, variant, BtnSize::Sm, None, None, false, false, p)
}

/// Botón primario/estándar `Md` (`h-9` 36 px, `px-4`, `text-sm font-medium`) para cabeceras `PageHeader`.
pub fn hero_button_md(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    p: Palette,
) -> Stateful<Div> {
    button(id, label, variant, BtnSize::Md, ico, None, false, false, p)
}

/// Atajo con icono `@gravity-ui/icons` a la izquierda.
pub fn hero_button_icon(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    p: Palette,
) -> Stateful<Div> {
    button(
        id,
        label,
        variant,
        BtnSize::Sm,
        Some(ico),
        None,
        false,
        false,
        p,
    )
}

/// Botón con tamaño y estados explícitos (compatible con llamadas anteriores).
pub fn hero_button_ex(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    disabled: bool,
    pending: bool,
    p: Palette,
) -> Stateful<Div> {
    button(id, label, variant, size, None, None, disabled, pending, p)
}

/// Botón `isIconOnly` cuadrado/circular exacto de HeroUI v3 con SVG vectorial.
pub fn icon_button(
    id: impl Into<ElementId>,
    ico: IconName,
    variant: BtnVariant,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    let (bg, hover_bg, fg, border) = resolve_button_colors(variant, p);
    let side = size.height();
    let ic = size.icon_px();
    let mut el = div()
        .id(id)
        .w(px(side))
        .h(px(side))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(hover_bg).opacity(0.88))
        .child(icon(ico, ic, fg))
        .ripple(variant_ripple(variant, p), f32::MAX);

    if let Some(bc) = border {
        el = el.border_1().border_color(bc);
    }
    el
}

/// Botón `CloseButton` HeroUI con SVG `Xmark`.
/// `CloseButton` (`close-button.css`): `size-6 rounded-xl p-1 bg-default text-muted`, hover
/// `bg-default-hover`, icono `size-4`. Es el `Modal.CloseTrigger` / `Drawer.CloseTrigger`.
pub fn close_button(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    let hover_bg = p.default_hover;
    div()
        .id(id)
        .w(px(24.0))
        .h(px(24.0))
        .flex_shrink_0()
        .rounded_token(Radius::Control)
        .bg(p.surface_tertiary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(hover_bg).opacity(0.88))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(IconName::Xmark, 16.0, p.muted))
        .ripple(ripple_color(p), Radius::Control.ripple())
        .tip("Cerrar", p)
}

/// Botón `ToggleButton` HeroUI: encendido en `--accent` o apagado en `--default`.
pub fn toggle_button(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    selected: bool,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    let bg = if selected { p.accent } else { p.surface_tertiary };
    let hover = if selected {
        p.accent_hover
    } else {
        p.surface_hover
    };
    let fg = if selected { p.accent_fg } else { p.fg };
    let h = size.height();
    let ic = size.icon_px();
    let icon_only = label.is_none();

    let mut el = div()
        .id(id)
        .h(px(h))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(hover).opacity(0.88))
        .ripple(if selected { ripple_on(p.accent_fg) } else { ripple_color(p) }, f32::MAX);

    if icon_only {
        el = el.w(px(h));
    } else {
        el = el.px(px(size.pad_x()));
    }

    if let Some(i) = ico {
        el = el.child(icon(i, ic, fg));
    }
    if let Some(text) = label {
        el = el.child(text);
    }
    el
}

/// Separador fino dentro de `ButtonGroup` / `ToggleButtonGroup`.
pub fn button_group_separator(on_primary: bool, p: Palette) -> Div {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .bg(if on_primary {
            p.accent_fg.opacity(0.22)
        } else {
            p.separator
        })
}

/// `ButtonGroup` HeroUI v3: cápsula unida con separadores finos entre acciones.
/// No aplica `overflow_hidden` para no recortar menús flotantes anclados; cada extremo conserva
/// su propio radio de cápsula en reposo, hover, active y ripple.
pub fn button_group(children: Vec<AnyElement>, variant: BtnVariant, p: Palette) -> Div {
    let (bg, _, _, border) = resolve_button_colors(variant, p);
    let mut wrap = div()
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center();
    if let Some(bc) = border {
        wrap = wrap.border_1().border_color(bc);
    }
    wrap.children(children)
}

/// Parte interna de un `SplitButton` (acción principal + flecha desplegable `ChevronDown`).
/// Devuelve el contenedor unido; los callbacks `on_click` se adjuntan a los botones pasados.
pub fn split_button_shell(
    primary_btn: AnyElement,
    chevron_btn: AnyElement,
    on_primary: bool,
    variant: BtnVariant,
    p: Palette,
) -> Div {
    button_group(
        vec![
            primary_btn,
            button_group_separator(on_primary, p).into_any_element(),
            chevron_btn,
        ],
        variant,
        p,
    )
}

/// Posición de una pieza dentro de un `ButtonGroup` / `SplitButton` para conservar el
/// `border-radius` exterior al pasar el cursor (`hover` y `active`) sin recortes cuadrados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentEdge {
    Left,
    Middle,
    Right,
    Only,
}

/// Pieza interna izquierda/centro/derecha de un `SplitButton` o `ButtonGroup` conservando
/// el radio exacto de cápsula en sus bordes exteriores durante hover/active/ripple.
pub fn group_segment_button_edge(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    edge: SegmentEdge,
    p: Palette,
) -> Stateful<Div> {
    group_segment_button_edge_ex(id, ico, label, variant, size, edge, false, p)
}

/// Igual que [`group_segment_button_edge`], con soporte de estado deshabilitado (sin hover ni onda).
#[allow(clippy::too_many_arguments)]
pub fn group_segment_button_edge_ex(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    edge: SegmentEdge,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let (_, hover_bg, fg, _) = resolve_button_colors(variant, p);
    let h = size.height();
    let r_f32 = h * 0.5;
    let r = px(r_f32);
    let ic = size.icon_px();
    let icon_only = label.is_none();

    let mut el = div()
        .id(id)
        .h(px(h))
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0));

    // Mismo texto que `hero_button` del tamaño (`button.css`: `text-sm` en sm y md).
    el = match size {
        BtnSize::Xs => el.text_xs(),
        BtnSize::Sm | BtnSize::Md => el.text_sm(),
        BtnSize::Lg => el.text_base(),
    };

    el = match edge {
        SegmentEdge::Left => el.rounded_tl(r).rounded_bl(r),
        SegmentEdge::Right => el.rounded_tr(r).rounded_br(r),
        SegmentEdge::Only => el.rounded_full(),
        SegmentEdge::Middle => el,
    };

    if disabled {
        el = el.opacity(0.45).cursor_default();
    } else {
        el = el.cursor_pointer();
        el = match edge {
            SegmentEdge::Left => el
                .hover(move |s| s.bg(hover_bg).rounded_tl(r).rounded_bl(r))
                .active(move |s| s.bg(hover_bg).opacity(0.88).rounded_tl(r).rounded_bl(r)),
            SegmentEdge::Right => el
                .hover(move |s| s.bg(hover_bg).rounded_tr(r).rounded_br(r))
                .active(move |s| s.bg(hover_bg).opacity(0.88).rounded_tr(r).rounded_br(r)),
            SegmentEdge::Only => el
                .hover(move |s| s.bg(hover_bg).rounded_full())
                .active(move |s| s.bg(hover_bg).opacity(0.88).rounded_full()),
            SegmentEdge::Middle => el
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(hover_bg).opacity(0.88)),
        };
    }

    if icon_only {
        el = el.w(px(h));
    } else {
        el = el.px(px(size.pad_x()));
    }
    if let Some(i) = ico {
        el = el.child(icon(i, ic, fg));
    }
    if let Some(t) = label {
        el = el.child(t);
    }
    if disabled {
        el
    } else {
        let radii = match edge {
            SegmentEdge::Left => Corners { top_left: r_f32, top_right: 0.0, bottom_right: 0.0, bottom_left: r_f32 },
            SegmentEdge::Right => Corners { top_left: 0.0, top_right: r_f32, bottom_right: r_f32, bottom_left: 0.0 },
            SegmentEdge::Middle => Corners::all(0.0),
            SegmentEdge::Only => Corners::all(r_f32),
        };
        el.ripple_corners(variant_ripple(variant, p), radii)
    }
}

/// Pieza izquierda de un `SplitButton` / `ButtonGroup` (esquinas izquierdas en cápsula).
pub fn group_segment_left(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    group_segment_button_edge(id, ico, label, variant, size, SegmentEdge::Left, p)
}

/// Pieza derecha de un `SplitButton` / `ButtonGroup` (esquinas derechas en cápsula).
pub fn group_segment_right(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    group_segment_button_edge(id, ico, label, variant, size, SegmentEdge::Right, p)
}

/// Pieza interna central de un `SplitButton` o `ButtonGroup` (sin borde propio).
pub fn group_segment_button(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    variant: BtnVariant,
    size: BtnSize,
    p: Palette,
) -> Stateful<Div> {
    group_segment_button_edge(id, ico, label, variant, size, SegmentEdge::Middle, p)
}

/// `ToggleButtonGroup` HeroUI v3 (usado en `ThemeSwitch` [Claro | Oscuro] y formatos).
pub fn toggle_button_group(items: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .p(px(2.0))
        .rounded_full()
        .bg(p.surface_tertiary)
        .flex()
        .items_center()
        .gap(px(2.0))
        .children(items)
}

/// Elemento individual dentro de `ToggleButtonGroup`.
pub fn toggle_group_item(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: Option<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let h = 28.0;
    let fg = if selected { p.segment_fg } else { p.muted };
    let mut el = div()
        .id(id)
        .h(px(h))
        .rounded_full()
        .bg(if selected {
            p.segment
        } else {
            Palette::transparent()
        })
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0));

    if selected {
        el = el.shadow(p.segment_shadow());
    } else {
        el = el.hover(move |s| s.text_color(p.fg));
    }

    if label.is_none() {
        el = el.w(px(30.0));
    } else {
        el = el.px(px(11.0));
    }
    if let Some(i) = ico {
        el = el.child(icon(i, 14.0, fg));
    }
    if let Some(t) = label {
        el = el.child(t);
    }
    el.active(|s| s.opacity(0.9)).ripple(ripple_color(p), f32::MAX)
}

/// Elemento individual compacto dentro de `ToggleButtonGroup` (ideal para la barra de edición
/// flotante `S / M / L / XL` de los widgets de Inicio sin desbordarse jamás).
pub fn toggle_group_item_compact(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if selected { p.segment_fg } else { p.muted };
    let mut el = div()
        .id(id)
        .h(px(22.0))
        .min_w(px(24.0))
        .px(px(7.0))
        .rounded_full()
        .bg(if selected {
            p.segment
        } else {
            Palette::transparent()
        })
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());

    if selected {
        el = el.shadow(p.segment_shadow());
    } else {
        el = el.hover(move |s| s.text_color(p.fg).bg(p.surface_hover.opacity(0.45)));
    }
    el.active(|s| s.opacity(0.9)).ripple(ripple_color(p), f32::MAX)
}

/// Píldora compacta con icono SVG para la barra de herramientas de la isla superior.
pub fn icon_pill(
    id: impl Into<ElementId>,
    ico: IconName,
    label: Option<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if active { p.accent_soft_fg } else { p.fg };
    icon_pill_lead(id, icon(ico, 15.0, fg).into_any_element(), label, active, p)
}

/// [`icon_pill`] con cualquier cosa delante (la marca del espacio que se ve).
pub fn icon_pill_lead(
    id: impl Into<ElementId>,
    lead: gpui::AnyElement,
    label: Option<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if active { p.accent_soft_fg } else { p.fg };
    let mut el = div()
        .id(id)
        .h_control(ControlSize::Sm)
        .rounded_full()
        .bg(if active {
            p.tone_soft_bg(Tone::Accent)
        } else {
            Palette::transparent()
        })
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .hover(move |s| s.bg(p.surface_tertiary))
        .child(lead);

    if let Some(t) = label {
        // Un nombre largo no ensancha la isla: se corta con «…».
        el = el.px(px(10.0)).child(div().min_w(px(0.0)).max_w(px(180.0)).truncate().child(t));
    } else {
        el = el.w(px(32.0));
    }
    el.active(move |s| s.bg(p.surface_tertiary).opacity(0.9)).ripple(ripple_color(p), f32::MAX)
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
            BtnVariant::Outline,
            BtnVariant::Ghost,
            BtnVariant::Danger,
            BtnVariant::DangerSoft,
        ];
        for theme in [AppTheme::Light, AppTheme::Dark] {
            let p = theme.palette();
            for v in variants {
                let (_bg, _hv, fg, _bd) = resolve_button_colors(v, p);
                assert!(fg.a > 0.5, "Texto de botón {:?} debe ser visible", v);
            }
        }
        assert_eq!(BtnSize::Sm.height(), 32.0);
        assert_eq!(BtnSize::Md.height(), 36.0);
        assert_eq!(BtnSize::Lg.height(), 40.0);
    }
}
