//! Controles de formulario HeroUI v3 exactos (`switch.css`, `checkbox.css`, `radio-group.css`,
//! `slider.css`, `tag-group.css`, `pro/NumberStepper.jsx`).
//! - `Switch`: riel `rounded-xl` (`40×20` Md, `32×16` Sm, `48×24` Lg) con perilla tipo píldora
//!   rectangular (`1.375:1`), animación deslizante 120 FPS (`ease_out_fluid`) e iconos interactivos
//!   tanto dentro de la perilla (`thumb_on`/`thumb_off`) como en el riel (`track_start`/`track_end`).
//! - `Checkbox`: caja `16×16` `rounded-md` con estados marcado, indeterminado, inválido y desactivado.
//! - `RadioItem`, `Slider`, `NumberStepper`, `Tag` y `ColorSwatch`.

use crate::icons::{IconName, icon};
use crate::motion::animate_switch_thumb;
use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, Styled, div, hsla, px, rgb,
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
            SwitchSize::Md => (40.0, 20.0, 10.0, 22.0, 16.0, 8.0, 11.0),
            SwitchSize::Lg => (48.0, 24.0, 12.0, 27.5, 20.0, 10.0, 13.0),
        }
    }
}

/// Iconos interactivos opcionales de `Switch` (en la perilla y/o en los extremos del riel).
#[derive(Debug, Clone, Copy, Default)]
pub struct SwitchIcons {
    pub thumb_on: Option<IconName>,
    pub thumb_off: Option<IconName>,
    pub track_start: Option<IconName>,
    pub track_end: Option<IconName>,
}

impl SwitchIcons {
    /// Preset clásico HeroUI: check encendido / equis apagada dentro de la perilla.
    pub fn check_xmark() -> Self {
        Self {
            thumb_on: Some(IconName::Check),
            thumb_off: Some(IconName::Xmark),
            track_start: None,
            track_end: None,
        }
    }

    /// Preset con iconos en el riel y en la perilla (p. ej. Luna/Sol o Campana/Silencio).
    pub fn pair(on_icon: IconName, off_icon: IconName) -> Self {
        Self {
            thumb_on: Some(on_icon),
            thumb_off: Some(off_icon),
            track_start: Some(on_icon),
            track_end: Some(off_icon),
        }
    }
}

/// Control visual `Switch` exacto de HeroUI v3 (`Switch.Control` + `Switch.Thumb` animado).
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
    let pad = 2.0;
    let off_x = pad;
    let on_x = tw - kw - pad;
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
    // HeroUI v3 `switch.css`: off = bg-white text-black, on = bg-accent-foreground text-accent
    let thumb_bg: Hsla = if checked {
        p.accent_fg
    } else {
        rgb(0xffffff).into()
    };
    let thumb_fg: Hsla = if checked {
        p.accent
    } else {
        rgb(0x0b0b0c).into()
    };

    let mut thumb = div()
        .absolute()
        .top(px(pad))
        .w(px(kw))
        .h(px(kh))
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
        .overflow_hidden()
        .flex()
        .items_center();

    if disabled {
        track = track.opacity(0.45);
    } else {
        track = track.cursor_pointer().hover(move |s| s.bg(track_hover));
    }

    // Iconos sutiles en los extremos del riel (visibles en el lado descubierto por la perilla)
    if let Some(start_ico) = icons.track_start {
        track = track.child(
            div()
                .absolute()
                .left(px(5.0))
                .flex()
                .items_center()
                .justify_center()
                .opacity(if checked { 0.85 } else { 0.0 })
                .child(icon(start_ico, ic, p.accent_fg)),
        );
    }
    if let Some(end_ico) = icons.track_end {
        track = track.child(
            div()
                .absolute()
                .right(px(5.0))
                .flex()
                .items_center()
                .justify_center()
                .opacity(if checked { 0.0 } else { 0.65 })
                .child(icon(end_ico, ic, p.muted)),
        );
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
        hsla(0.0, 0.0, 0.0, 0.0)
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
                        .bg(rgb(0xffffff))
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
            div()
                .p(px(4.0))
                .rounded_full()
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
    el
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
        el = el.child(icon(IconName::Check, (size_px * 0.48).max(10.0), rgb(0xffffff).into()));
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

pub fn hero_chip(
    label: impl Into<SharedString>,
    tone: Tone,
    variant: ChipVariant,
    leading: Option<IconName>,
    dot: bool,
    p: Palette,
) -> Div {
    let (bg, fg) = match variant {
        ChipVariant::Primary => (p.tone_solid(tone), p.tone_on_solid(tone)),
        ChipVariant::Secondary => (p.surface_tertiary, p.tone_fg(tone)),
        ChipVariant::Tertiary => (hsla(0.0, 0.0, 0.0, 0.0), p.tone_fg(tone)),
        ChipVariant::Soft => (p.tone_soft_bg(tone), p.tone_fg(tone)),
    };

    let mut el = div()
        .px(px(9.0))
        .py(px(2.5))
        .rounded_full()
        .bg(bg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .flex()
        .items_center()
        .gap(px(5.0));

    if dot {
        el = el.child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(fg));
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
