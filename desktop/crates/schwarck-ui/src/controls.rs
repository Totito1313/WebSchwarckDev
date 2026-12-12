//! Controles de formulario HeroUI v3 exactos (`switch.css`, `checkbox.css`, `radio-group.css`,
//! `slider.css`, `tag-group.css`, `pro/NumberStepper.jsx`).
//! - `Switch`: riel `rounded-xl` (`40×20` Md, `32×16` Sm, `48×24` Lg) con perilla tipo píldora
//!   rectangular (`1.375:1`), animación deslizante 120 FPS (`ease_out_fluid`) e iconos interactivos
//!   tanto dentro de la perilla (`thumb_on`/`thumb_off`) como en el riel (`track_start`/`track_end`).
//! - `Checkbox`: caja `16×16` `rounded-md` con estados marcado, indeterminado, inválido y desactivado.
//! - `RadioItem`, `Slider`, `NumberStepper`, `Tag` y `ColorSwatch`.

use crate::feedback::{Pressable, ripple_color, ripple_on};
use crate::icons::{IconName, icon};
use crate::motion::animate_switch_thumb;
use crate::tokens::{Palette, Radius, Space, Tone, UiTokenExt};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, Styled, div, px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchSize {
    Sm,
    Md,
    Lg,
}

impl SwitchSize {
    /// Medidas exactas HeroUI v3 (`switch.css`: `16×32`, `20×40`, `24×48`, ratio perilla `1.375:1`).
    pub fn geometry(self) -> (f32, f32, f32, f32, f32, f32, f32) {
        // (track_w, track_h, track_radius, thumb_w, thumb_h, thumb_radius, icon_px)
        match self {
            SwitchSize::Sm => (32.0, 16.0, 8.0, 16.5, 12.0, 6.0, 9.0),
            SwitchSize::Md => (40.0, 20.0, 10.0, 22.0, 16.0, 8.0, 10.5),
            SwitchSize::Lg => (48.0, 24.0, 12.0, 27.5, 20.0, 10.0, 12.0),
        }
    }
}

/// Iconos interactivos opcionales de `Switch` dentro de la píldora activa/inactiva (`thumb_on`/`thumb_off`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SwitchIcons {
    pub thumb_on: Option<IconName>,
    pub thumb_off: Option<IconName>,
    pub track_start: Option<IconName>,
    pub track_end: Option<IconName>,
}

impl SwitchIcons {
    /// Preset clásico HeroUI: check encendido / equis apagada únicamente dentro de la píldora.
    pub fn check_xmark() -> Self {
        Self {
            thumb_on: Some(IconName::Check),
            thumb_off: Some(IconName::Xmark),
            track_start: None,
            track_end: None,
        }
    }

    /// Preset con iconos únicamente dentro de la píldora activa/inactiva (p. ej. Luna/Sol o Campana/Silencio).
    pub fn pair(on_icon: IconName, off_icon: IconName) -> Self {
        Self {
            thumb_on: Some(on_icon),
            thumb_off: Some(off_icon),
            track_start: None,
            track_end: None,
        }
    }
}

/// Control visual `Switch` exacto de HeroUI v3 (`Switch.Control` + `Switch.Thumb` centrado al píxel).
/// `anim_seq` > 0 dispara el deslizamiento 120 FPS desde el extremo opuesto; `0` lo dibuja en reposo.
#[allow(clippy::too_many_arguments)]
pub fn hero_switch(
    id: impl Into<ElementId>,
    checked: bool,
    size: SwitchSize,
    icons: SwitchIcons,
    disabled: bool,
    anim_seq: u64,
    p: Palette,
) -> Stateful<Div> {
    let id_val: ElementId = id.into();
    let (tw, th, tr, kw, kh, kr, ic) = size.geometry();
    let pad_y = ((th - kh) * 0.5).round();
    let pad_x = pad_y;
    let off_x = pad_x;
    let on_x = tw - kw - pad_x;
    let (from_x, to_x) = if anim_seq == 0 {
        let x = if checked { on_x } else { off_x };
        (x, x)
    } else if checked {
        (off_x, on_x)
    } else {
        (on_x, off_x)
    };

    let track_bg = if checked { p.accent } else { p.surface_tertiary };
    let track_hover = if checked {
        p.accent_hover
    } else {
        p.surface_hover
    };
    let thumb_bg: Hsla = if checked {
        p.accent_fg
    } else {
        Palette::white()
    };
    let thumb_fg: Hsla = if checked {
        p.accent
    } else {
        Palette::ink_dark()
    };

    let mut thumb = div()
        .absolute()
        .top(px(pad_y))
        .bottom(px(pad_y))
        .w(px(kw))
        .rounded(px(kr))
        .bg(thumb_bg)
        .shadow(p.switch_thumb_shadow())
        .flex()
        .items_center()
        .justify_center();

    if let Some(ico) = if checked { icons.thumb_on } else { icons.thumb_off } {
        thumb = thumb.child(icon(ico, ic, thumb_fg));
    }

    let thumb_el = if anim_seq > 0 {
        let anim_id = ElementId::Name(format!("sw-thumb-{id_val}-{anim_seq}").into());
        animate_switch_thumb(anim_id, from_x, to_x, thumb).into_any_element()
    } else {
        thumb.left(px(to_x)).into_any_element()
    };

    let mut track = div()
        .id(id_val)
        .relative()
        .flex_none()
        .w(px(tw))
        .h(px(th))
        .rounded(px(tr))
        .bg(track_bg)
        .flex()
        .items_center();

    if disabled {
        track = track.opacity(0.45);
    } else {
        track = track.cursor_pointer().hover(move |s| s.bg(track_hover));
    }

    track.child(thumb_el)
}

/// `SwitchField` exacto de `src/ui/kit/SwitchField.jsx` + `switch.css`:
/// riel + etiqueta en línea arriba y descripción indentada debajo alineada con el texto.
#[allow(clippy::too_many_arguments)]
pub fn switch_field(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    checked: bool,
    size: SwitchSize,
    icons: SwitchIcons,
    anim_seq: u64,
    p: Palette,
) -> Stateful<Div> {
    let id_val: ElementId = id.into();
    let (tw, _, _, _, _, _, _) = size.geometry();
    let track_id = ElementId::Name(format!("swf-ctl-{id_val}").into());

    let mut root = div()
        .id(id_val)
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(hero_switch(track_id, checked, size, icons, false, anim_seq, p))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                ),
        );

    if let Some(desc) = description {
        root = root.child(
            div()
                .pl(px(tw + 12.0))
                .text_xs()
                .text_color(p.muted)
                .child(desc),
        );
    }

    root
}

/// Estado de `Checkbox` HeroUI v3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

/// `Checkbox` exacto de HeroUI v3 (`checkbox.css`: `16×16`, `rounded-md`, `Check`/`Minus` SVG).
#[allow(clippy::too_many_arguments)]
pub fn hero_checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    state: CheckState,
    invalid: bool,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let selected = state != CheckState::Unchecked;
    let box_bg = if selected {
        if invalid { p.danger } else { p.accent }
    } else {
        p.field_bg
    };
    let box_fg = if invalid { p.danger_fg } else { p.accent_fg };
    let border_c = if invalid {
        p.danger
    } else if selected {
        Palette::transparent()
    } else {
        p.border
    };

    let mut box_el = div()
        .w(px(16.0))
        .h(px(16.0))
        .flex_none()
        .rounded(px(6.0))
        .bg(box_bg)
        .border_1()
        .border_color(border_c)
        .flex()
        .items_center()
        .justify_center();

    match state {
        CheckState::Checked => box_el = box_el.child(icon(IconName::Check, 11.0, box_fg)),
        CheckState::Indeterminate => box_el = box_el.child(icon(IconName::Minus, 11.0, box_fg)),
        CheckState::Unchecked => {}
    }

    let mut root = div()
        .id(id)
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(box_el)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                ),
        );

    if disabled {
        root = root.opacity(0.45);
    } else {
        root = root.cursor_pointer();
    }

    if let Some(desc) = description {
        root = root.child(div().pl(px(26.0)).text_xs().text_color(p.muted).child(desc));
    }

    root
}

/// `Radio` exacto de HeroUI v3 (`radio-group.css`).
pub fn hero_radio(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let mut ring = div()
        .w(px(17.0))
        .h(px(17.0))
        .flex_none()
        .rounded_full()
        .bg(if selected { p.accent } else { p.field_bg })
        .border_1()
        .border_color(if selected { p.accent } else { p.border })
        .flex()
        .items_center()
        .justify_center();

    if selected {
        ring = ring.child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.accent_fg));
    }

    let mut root = div()
        .id(id)
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(ring)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                ),
        );

    if let Some(desc) = description {
        root = root.child(div().pl(px(27.0)).text_xs().text_color(p.muted).child(desc));
    }
    root
}

/// `Slider` visual HeroUI v3 (riel, relleno accent, marcas opcionales y perilla elevada).
pub fn hero_slider(
    label: impl Into<SharedString>,
    output: impl Into<SharedString>,
    ratio: f32,
    width_px: f32,
    p: Palette,
) -> Div {
    let r = ratio.clamp(0.0, 1.0);
    let fill_w = (width_px * r).max(6.0);
    let thumb_x = (width_px * r - 9.0).clamp(0.0, (width_px - 18.0).max(0.0));

    div()
        .w(px(width_px))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                )
                .child(div().text_xs().text_color(p.muted).child(output.into())),
        )
        .child(
            div()
                .relative()
                .h(px(20.0))
                .w_full()
                .flex()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(p.surface_tertiary)
                        .overflow_hidden()
                        .child(div().h_full().w(px(fill_w)).rounded_full().bg(p.accent)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(thumb_x))
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded_full()
                        .bg(Palette::white())
                        .border_2()
                        .border_color(p.accent)
                        .shadow(p.switch_thumb_shadow()),
                ),
        )
}

/// `NumberStepper` exacto de HeroUI Pro (`src/ui/pro/NumberStepper.jsx` + `.sw-stepper__btn`).
pub fn number_stepper(
    label: impl Into<SharedString>,
    value_text: impl Into<SharedString>,
    dec_btn: AnyElement,
    inc_btn: AnyElement,
    p: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .child(label.into()),
        )
        .child(
            // `self_start`: el control mide lo que su contenido, nunca el ancho de la tarjeta.
            div()
                .self_start()
                .flex_none()
                .p_token(Space::Xs)
                .rounded_token(Radius::Pill)
                .bg(p.surface_tertiary)
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(dec_btn)
                .child(
                    div()
                        .min_w(px(64.0))
                        .text_center()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(value_text.into()),
                )
                .child(inc_btn),
        )
}

/// Botón circular de `NumberStepper` (`.sw-stepper__btn`: blanco en claro, negro en oscuro).
pub fn stepper_btn(id: impl Into<ElementId>, ico: IconName, p: Palette) -> Stateful<Div> {
    let bg = if p.dark { p.bg } else { p.surface };
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .rounded_full()
        .bg(bg)
        .shadow(p.segment_shadow())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(p.surface_hover))
        .child(icon(ico, 13.0, p.fg))
        .ripple(ripple_color(p), f32::MAX)
}

/// `Tag` HeroUI v3 (seleccionable o removible con `Xmark`).
pub fn hero_tag(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    removable: bool,
    p: Palette,
) -> Stateful<Div> {
    let bg = if selected {
        p.accent
    } else {
        p.surface_secondary
    };
    let fg = if selected { p.accent_fg } else { p.fg };
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(10.0))
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(if selected { p.accent } else { p.border })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0))
        .child(label.into());

    if removable {
        el = el.child(icon(IconName::Xmark, 11.0, if selected { fg } else { p.muted }));
    }
    el.ripple(if selected { ripple_on(p.accent_fg) } else { ripple_color(p) }, f32::MAX)
}

/// `ColorSwatch` HeroUI v3 con indicador `Check` cuando está seleccionado.
pub fn color_swatch(
    id: impl Into<ElementId>,
    color: Hsla,
    size_px: f32,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let mut el = div()
        .id(id)
        .w(px(size_px))
        .h(px(size_px))
        .rounded(px((size_px * 0.32).clamp(6.0, 12.0)))
        .bg(color)
        .border_2()
        .border_color(if selected { p.fg } else { p.border })
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center();

    if selected {
        el = el.child(icon(IconName::Check, (size_px * 0.48).max(10.0), Palette::white()));
    }
    el
}

/// `Chip` completo HeroUI v3 (`Primary` / `Secondary` / `Tertiary` / `Soft`, `Sm`/`Md`/`Lg`, punto o icono SVG).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipVariant {
    Primary,
    Secondary,
    Tertiary,
    Soft,
}

/// Tamaños de `Chip` (`chip.css`): `sm` (`px-1 py-0`, 20 px), `md` (`px-2 py-0.5`, 24 px)
/// y `lg` (`px-3 py-1 text-sm`, 28 px). Todos con `leading-5` y `font-medium`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipSize {
    Sm,
    Md,
    Lg,
}

impl ChipSize {
    /// `(padding-x del chip + px-0.5 de la etiqueta, padding-y, tamaño de letra)`.
    pub fn metrics(self) -> (f32, f32, f32) {
        match self {
            ChipSize::Sm => (4.0 + 2.0, 0.0, 12.0),
            ChipSize::Md => (8.0 + 2.0, 2.0, 12.0),
            ChipSize::Lg => (12.0 + 2.0, 4.0, 14.0),
        }
    }

    pub fn height(self) -> f32 {
        let (_, py, _) = self.metrics();
        20.0 + py * 2.0
    }
}

/// Colores exactos de `chip.css` por variante (`primary` sólido, `secondary`/`tertiary` solo
/// tiñen el texto, `soft` usa `--*-soft` + `--*-soft-foreground`).
pub fn chip_colors(tone: Tone, variant: ChipVariant, p: Palette) -> (Hsla, Hsla) {
    match variant {
        ChipVariant::Primary => (p.tone_solid(tone), p.tone_on_solid(tone)),
        ChipVariant::Secondary => (p.surface_tertiary, p.chip_soft_fg(tone)),
        ChipVariant::Tertiary => (Palette::transparent(), p.chip_soft_fg(tone)),
        ChipVariant::Soft => (p.chip_soft_bg(tone), p.chip_soft_fg(tone)),
    }
}

/// `Chip` HeroUI v3 en su tamaño por defecto de `/admin/negocio/` (`size="sm"`, como `StatusChip`).
pub fn hero_chip(
    label: impl Into<SharedString>,
    tone: Tone,
    variant: ChipVariant,
    leading: Option<IconName>,
    dot: bool,
    p: Palette,
) -> Div {
    hero_chip_sized(label, tone, variant, ChipSize::Sm, leading, dot, p)
}

/// `Chip` HeroUI v3 exacto (`chip.css`): `inline-flex items-center gap-0.5 rounded-2xl text-xs
/// leading-5 font-medium`; icono `size-3` (12 px) delante de la etiqueta.
pub fn hero_chip_sized(
    label: impl Into<SharedString>,
    tone: Tone,
    variant: ChipVariant,
    size: ChipSize,
    leading: Option<IconName>,
    dot: bool,
    p: Palette,
) -> Div {
    let (bg, fg) = chip_colors(tone, variant, p);
    let (pad_x, pad_y, font) = size.metrics();
    let mut el = div()
        .flex_none()
        .h(px(size.height()))
        .px(px(pad_x))
        .py(px(pad_y))
        .rounded_token(Radius::Card)
        .bg(bg)
        .text_size(px(font))
        .line_height(px(20.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .flex()
        .items_center()
        .gap(px(2.0));

    if dot {
        el = el.child(div().w(px(6.0)).h(px(6.0)).mr(px(2.0)).rounded_full().bg(fg));
    } else if let Some(ico) = leading {
        el = el.child(icon(ico, 12.0, fg));
    }

    el.child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_switch_preserves_exact_1375_thumb_ratio() {
        for sz in [SwitchSize::Sm, SwitchSize::Md, SwitchSize::Lg] {
            let (tw, th, _, kw, kh, _, _) = sz.geometry();
            assert!((tw / th - 2.0).abs() < 0.01, "Riel HeroUI es 2:1");
            assert!((kw / kh - 1.375).abs() < 0.01, "Perilla HeroUI es 1.375:1");
            assert!(tw > kw + 4.0);
        }
    }
}
