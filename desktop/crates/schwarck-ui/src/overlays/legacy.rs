//! Capas, menús, avisos, navegación y bloques HeroUI v3 + Pro:
//! - `Dropdown` / `Popover`: superficie flotante `bg-overlay`, `rounded-[22px]`, `overlay_shadow`,
//!   secciones, iconos SVG, descripciones, atajos `Kbd` y acciones peligrosas.
//! - `Alert`, `Card` (4 variantes), `BadgeAnchor`, `AccordionItem`, `Breadcrumbs`, `Pagination`,
//!   `AvatarGroup`, `Skeleton`, `Loader` (Classic/Dots/Pulse), `Stepper`, `Timeline`, `Separator`.

use crate::feedback::{Pressable, keep_in_window, ripple_color};
use crate::icons::{IconName, icon, icon_rotated, spinner_icon};
use crate::motion::{animate_live_dot, animate_loader_dot, animate_popover_enter};
use crate::controls::{ChipVariant, hero_chip};
use crate::tokens::{ControlSize, Palette, Radius, Space, Tone, UiTokenExt};
use gpui::{StatefulInteractiveElement, 
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Stateful, Styled, deferred, div, px,
};

/* ── Separator ───────────────────────────────────────────────────────────── */

pub fn separator_h(p: Palette) -> Div {
    div().w_full().h(px(1.0)).bg(p.separator)
}

pub fn separator_v(height_px: f32, p: Palette) -> Div {
    div().w(px(1.0)).h(px(height_px)).bg(p.separator)
}

/* ── Card (HeroUI v3: Default / Secondary / Tertiary / Transparent) ──────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardVariant {
    Default,
    Secondary,
    Tertiary,
    Transparent,
}

/// `Card` de HeroUI v3 (`card.css`): `flex flex-col gap-3 p-4 shadow-surface`, radio
/// `min(32px, --radius-3xl)` = 24 px y sin borde; la variante cambia solo el fondo
/// (`transparent` quita fondo y sombra).
pub fn hero_card(variant: CardVariant, p: Palette) -> Div {
    let c = div()
        .rounded_token(Radius::Panel)
        .p_token(Space::L)
        .flex()
        .flex_col()
        .gap_token(Space::M);
    match variant {
        CardVariant::Default => c.bg(p.surface).shadow(p.surface_shadow()),
        CardVariant::Secondary => c.bg(p.surface_secondary).shadow(p.surface_shadow()),
        CardVariant::Tertiary => c.bg(p.surface_tertiary).shadow(p.surface_shadow()),
        CardVariant::Transparent => c,
    }
}

/* ── Dropdown & Popover (dropdown.css / popover.css) ─────────────────────── */

/// `Dropdown.Popover` HeroUI v3 (`dropdown.css`): `bg-overlay`, radio `min(32px, 2xl + 6px)` = 22 px,
/// `--overlay-shadow` sin borde y el `Dropdown.Menu` dentro con `p-1.5 gap-0.5`. Entrada animada,
/// `occlude()` y pintado diferido por encima de todo (`deferred`).
pub fn popover_surface(id: impl Into<ElementId>, min_w: f32, content: AnyElement, p: Palette) -> impl IntoElement {
    let panel = div()
        .min_w(px(min_w))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(content);
    deferred(keep_in_window(animate_popover_enter(id, panel))).with_priority(30)
}

/// `Header` de un `Dropdown.Section` (`header.css`): `px-2 pt-1.5 pb-1 text-xs font-medium text-muted`.
pub fn dropdown_section_header(title: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .px(px(8.0))
        .pt(px(6.0))
        .pb(px(4.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .child(title.into())
}

/// `Dropdown.Item` (`menu-item.css` + `dropdown.css`): `min-h-9 rounded-2xl px-2.5 py-1.5 gap-3`, hover
/// `bg-default`; icono `size-4 text-muted`, `Label` `text-sm font-medium` (`text-danger` en la variante
/// `danger`), `Description` `text-xs text-muted` y atajo `Kbd` (`kbd.css`).
#[allow(clippy::too_many_arguments)]
pub fn dropdown_item(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    shortcut: Option<SharedString>,
    danger: bool,
    p: Palette,
) -> Stateful<Div> {
    let ico_c = if danger { p.danger } else { p.muted };
    let lead = ico.map(|i| icon(i, 16.0, ico_c).into_any_element());
    dropdown_item_lead(id, lead, label, description, shortcut, danger, p)
}

/// [`dropdown_item`] con cualquier cosa delante en lugar del icono (la marca de un espacio, un
/// logo, un punto de color…).
pub fn dropdown_item_lead(
    id: impl Into<ElementId>,
    lead: Option<AnyElement>,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    shortcut: Option<SharedString>,
    danger: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if danger { p.danger } else { p.fg };
    let hover_bg = p.surface_tertiary;

    let mut row = div()
        .id(id)
        .w_full()
        .min_h(ControlSize::Md.height_px())
        .px(px(10.0))
        .py(px(6.0))
        .rounded_token(Radius::Card)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_token(Space::M)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(hover_bg).opacity(0.9))
        .ripple(if danger { p.danger.opacity(0.16) } else { ripple_color(p) }, Radius::Card.ripple());

    if let Some(l) = lead {
        row = row.child(div().flex_none().flex().items_center().child(l));
    }

    let mut text_col = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(label.into()),
        );
    if let Some(d) = description {
        text_col = text_col.child(div().text_xs().text_color(p.muted).child(d));
    }
    row = row.child(text_col);

    if let Some(sc) = shortcut {
        row = row.child(
            div()
                .flex_none()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(8.0))
                .bg(p.surface_tertiary)
                .flex()
                .items_center()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .child(sc),
        );
    }

    row
}

/* ── BadgeAnchor (badge.css) ─────────────────────────────────────────────── */

/// `Badge.Anchor` HeroUI v3: coloca un contador o punto de estado en la esquina superior derecha.
pub fn badge_anchor(child: AnyElement, badge_text: Option<SharedString>, tone: Tone, p: Palette) -> Div {
    let mut wrap = div().relative().flex().child(child);
    if let Some(txt) = badge_text {
        let dot_only = txt.is_empty();
        let mut b = div()
            .absolute()
            .top(px(-2.0))
            .right(px(-2.0))
            .rounded_full()
            .bg(p.tone_solid(tone))
            .border_1()
            .border_color(p.surface)
            .flex()
            .items_center()
            .justify_center();
        if dot_only {
            b = b.w(px(9.0)).h(px(9.0));
        } else {
            b = b
                .min_w(px(16.0))
                .h(px(16.0))
                .px(px(4.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.tone_on_solid(tone))
                .child(txt);
        }
        wrap = wrap.child(b);
    }
    wrap
}

/* ── Alert (alert.css) ───────────────────────────────────────────────────── */

pub fn hero_alert(
    tone: Tone,
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    trailing: Option<AnyElement>,
    p: Palette,
) -> Div {
    let ico_name = match tone {
        Tone::Success => IconName::CircleCheck,
        Tone::Warning => IconName::TriangleExclamation,
        Tone::Danger => IconName::CircleExclamation,
        _ => IconName::CircleInfo,
    };
    let title_fg = match tone {
        Tone::Default => p.fg,
        _ => p.tone_fg(tone),
    };

    let mut content = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(title_fg)
                .child(title.into()),
        );
    if let Some(desc) = description {
        content = content.child(div().text_xs().text_color(p.muted).child(desc));
    }

    let mut row = div()
        .w_full()
        .rounded(px(22.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .px(px(16.0))
        .py(px(12.0))
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(div().pt(px(2.0)).child(icon(ico_name, 16.0, title_fg)))
        .child(content);

    if let Some(tr) = trailing {
        row = row.child(tr);
    }
    row
}

/* ── Accordion / Disclosure (accordion.css) ──────────────────────────────── */

pub fn accordion_item(
    id: impl Into<ElementId>,
    leading: Option<IconName>,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    expanded: bool,
    show_separator: bool,
    p: Palette,
) -> Div {
    let mut trigger = div()
        .id(id)
        .w_full()
        .px(px(16.0))
        .py(px(13.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(10.0))
        .hover(move |s| s.bg(p.surface_secondary.opacity(0.65)));

    if let Some(ico) = leading {
        trigger = trigger.child(icon(ico, 15.0, p.muted));
    }
    trigger = trigger
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(title.into()),
        )
        .child(icon_rotated(
            IconName::ChevronDown,
            14.0,
            p.muted,
            if expanded { 180.0 } else { 0.0 },
        ));

    let mut box_el = div().w_full().flex().flex_col().child(trigger);
    if expanded {
        box_el = box_el.child(
            div()
                .px(px(16.0))
                .pb(px(14.0))
                .text_xs()
                .text_color(p.muted)
                .child(body.into()),
        );
    }
    if show_separator {
        box_el = box_el.child(separator_h(p));
    }
    box_el
}

/* ── Breadcrumbs ─────────────────────────────────────────────────────────── */

pub fn breadcrumbs(items: &[&str], p: Palette) -> Div {
    let last = items.len().saturating_sub(1);
    // `breadcrumbs.css`: enlaces `text-sm leading-5 font-medium text-muted`; el actual en `text-link`.
    let mut row = div().flex().items_center().gap(px(6.0));
    for (i, label) in items.iter().enumerate() {
        if i > 0 {
            row = row.child(icon(IconName::ChevronRight, 12.0, p.muted));
        }
        let is_last = i == last;
        row = row.child(
            div()
                .text_sm()
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_last { p.fg } else { p.muted })
                .child((*label).to_string()),
        );
    }
    row
}

/* ── Pagination ──────────────────────────────────────────────────────────── */

pub fn pagination_bar(
    summary: impl Into<SharedString>,
    current: usize,
    total: usize,
    prev_btn: AnyElement,
    page_btns: Vec<AnyElement>,
    next_btn: AnyElement,
    p: Palette,
) -> Div {
    let _ = (current, total);
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().text_xs().text_color(p.muted).child(summary.into()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(prev_btn)
                .children(page_btns)
                .child(next_btn),
        )
}

/* ── AvatarGroup ─────────────────────────────────────────────────────────── */

pub fn avatar_group(names: &[&str], max_show: usize, p: Palette) -> Div {
    let tones = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Blue, Tone::Purple];
    let shown = names.len().min(max_show);
    let overflow = names.len().saturating_sub(max_show);
    let mut row = div().flex().items_center();

    for (i, name) in names.iter().take(shown).enumerate() {
        let ini: String = name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .to_uppercase();
        let tone = tones[i % tones.len()];
        let content: AnyElement = if ini.is_empty() || ini == "?" {
            icon(IconName::Person, 14.0, p.tone_fg(tone)).into_any_element()
        } else {
            ini.into_any_element()
        };
        let mut av = div()
            .w(px(30.0))
            .h(px(30.0))
            .rounded_full()
            .bg(p.tone_soft_bg(tone))
            .border_2()
            .border_color(p.surface)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.tone_fg(tone))
            .flex()
            .items_center()
            .justify_center()
            .child(content);
        if i > 0 {
            av = av.ml(px(-8.0));
        }
        row = row.child(av);
    }

    if overflow > 0 {
        row = row.child(
            div()
                .ml(px(-8.0))
                .w(px(30.0))
                .h(px(30.0))
                .rounded_full()
                .bg(p.surface_tertiary)
                .border_2()
                .border_color(p.surface)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.muted)
                .flex()
                .items_center()
                .justify_center()
                .child(format!("+{overflow}")),
        );
    }

    row
}

/* ── Skeleton ────────────────────────────────────────────────────────────── */

pub fn skeleton_box(id: impl Into<ElementId>, w_px: f32, h_px: f32, radius: f32, p: Palette) -> impl IntoElement {
    animate_live_dot(
        id,
        div()
            .w(px(w_px))
            .h(px(h_px))
            .rounded(px(radius))
            .bg(p.surface_tertiary),
    )
}

/* ── Loader (HeroUI Pro: Classic / Dots / Pulse) ─────────────────────────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderVariant {
    Classic,
    Dots,
    Pulse,
}

pub fn hero_loader(id: &str, variant: LoaderVariant, p: Palette) -> AnyElement {
    match variant {
        LoaderVariant::Classic => spinner_icon(20.0, p.accent).into_any_element(),
        LoaderVariant::Dots => div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(animate_loader_dot(
                ElementId::Name(format!("{id}-d0").into()),
                0.0,
                div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.accent),
            ))
            .child(animate_loader_dot(
                ElementId::Name(format!("{id}-d1").into()),
                0.28,
                div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.accent),
            ))
            .child(animate_loader_dot(
                ElementId::Name(format!("{id}-d2").into()),
                0.56,
                div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.accent),
            ))
            .into_any_element(),
        LoaderVariant::Pulse => animate_live_dot(
            ElementId::Name(format!("{id}-pulse").into()),
            div()
                .w(px(20.0))
                .h(px(20.0))
                .rounded_full()
                .border_2()
                .border_color(p.accent),
        )
        .into_any_element(),
    }
}

/* ── Stepper (HeroUI Pro) ────────────────────────────────────────────────── */

pub fn hero_stepper_horizontal(steps: &[(&str, &str)], current: usize, p: Palette) -> Div {
    // `Stepper.jsx` horizontal: cada paso es `flex-1` centrado, el punto `size-7` y el texto debajo
    // (`gap-2`). La línea entre pasos va de `50% + 1.25rem` a `-50% + 1.25rem`: aquí se parte en dos
    // mitades por celda (derecha del paso i e izquierda del i+1), con 6 px de aire junto a cada punto.
    let last = steps.len().saturating_sub(1);
    let clear = Palette::transparent();
    let line = |on: bool| if on { p.accent } else { p.surface_tertiary };
    let mut row = div().w_full().flex().items_start();
    for (i, (title, desc)) in steps.iter().enumerate() {
        let done = i < current;
        let active = i == current;
        let dot = div()
            .flex_none()
            .w(px(28.0))
            .h(px(28.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD);
        let dot = if done {
            dot.bg(p.accent).child(icon(IconName::Check, 14.0, p.accent_fg))
        } else if active {
            dot.bg(p.surface).border_2().border_color(p.accent).text_color(p.accent).child(format!("{}", i + 1))
        } else {
            dot.bg(p.surface)
                .border_2()
                .border_color(p.surface_tertiary)
                .text_color(p.muted)
                .child(format!("{}", i + 1))
        };
        let left = if i > 0 { line(i - 1 < current) } else { clear };
        let right = if i < last { line(done) } else { clear };
        let mut text = div()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active {
                        p.accent
                    } else if done {
                        p.fg
                    } else {
                        p.muted
                    })
                    .child((*title).to_string()),
            );
        if !desc.is_empty() {
            text = text.child(div().text_xs().text_color(p.muted).child((*desc).to_string()));
        }
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .p(px(4.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w_full()
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .child(div().flex_1().h(px(2.0)).mr(px(6.0)).rounded_r(px(1.0)).bg(left))
                        .child(dot)
                        .child(div().flex_1().h(px(2.0)).ml(px(6.0)).rounded_l(px(1.0)).bg(right)),
                )
                .child(text),
        );
    }
    row
}

/* ── Timeline (HeroUI Pro: src/ui/pro/Timeline.jsx) ──────────────────────── */

/// La marca de cada paso del `Timeline` (`Marker` de `Timeline.jsx:10`).
#[derive(Clone, Copy)]
pub enum TimelineMarker {
    /// `kind: 'icon'`: icono de 14 px en una pastilla de 28 px (`rounded-[0.6rem]`,
    /// `bg-surface-secondary`, sombra de superficie) con su color o el del texto.
    Icon(IconName, Option<Hsla>),
    /// `kind: 'check'`: círculo de 24 px del color dado con el visto de 14 px.
    Check(Hsla),
    /// `kind: 'dot'`: punto de 10 px con un aro del color de la superficie.
    Dot(Option<Hsla>),
}

/// Un paso: marca, título (texto o enlace), ficha opcional, hora a la derecha y texto debajo.
pub struct TimelineItem {
    pub marker: TimelineMarker,
    pub title: AnyElement,
    pub badge: Option<(String, Tone)>,
    pub trailing: String,
    pub description: Option<String>,
}

/// `Timeline` sin `split`: `grid-cols-[1.75rem_minmax(0,1fr)] gap-x-3`, cada paso con `pb-5` salvo
/// el último y la línea de 1 px (`bg-separator`) de `top-8` a `bottom-[-0.25rem]` bajo la marca.
pub fn pro_timeline(items: Vec<TimelineItem>, p: Palette) -> Div {
    let n = items.len();
    div().flex().flex_col().children(items.into_iter().enumerate().map(move |(i, it)| {
        let last = i + 1 == n;
        let marker: AnyElement = match it.marker {
            TimelineMarker::Icon(ico, color) => div()
                .size(px(28.0))
                .rounded(px(9.6))
                .bg(p.surface_secondary)
                .shadow(p.surface_shadow())
                .flex()
                .items_center()
                .justify_center()
                .child(icon(ico, 14.0, color.unwrap_or(p.fg)))
                .into_any_element(),
            TimelineMarker::Check(color) => div()
                .size(px(24.0))
                .rounded_full()
                .bg(color)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::Check, 14.0, p.accent_fg))
                .into_any_element(),
            TimelineMarker::Dot(color) => div()
                .size(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(18.0)).rounded_full().bg(p.surface).flex().items_center().justify_center().child(
                    div().size(px(10.0)).rounded_full().bg(color.unwrap_or(p.muted)),
                ))
                .into_any_element(),
        };
        let mut rail = div()
            .relative()
            .w(px(28.0))
            .flex_none()
            .flex()
            .justify_center()
            .child(div().h(px(28.0)).flex().items_center().child(marker));
        if !last {
            rail = rail.child(div().absolute().top(px(32.0)).bottom(px(-4.0)).left(px(13.5)).w(px(1.0)).bg(p.separator));
        }
        let mut head_left = div().flex().min_w(px(0.0)).flex_wrap().items_center().gap_x(px(8.0)).gap_y(px(4.0)).child(
            div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(it.title),
        );
        if let Some((label, tone)) = it.badge {
            head_left = head_left.child(hero_chip(label, tone, ChipVariant::Soft, None, false, p));
        }
        let mut head = div().flex().min_w(px(0.0)).items_start().justify_between().gap(px(12.0)).child(head_left);
        if !it.trailing.is_empty() {
            head = head.child(div().flex_none().text_xs().text_color(p.muted).child(it.trailing));
        }
        let mut body = div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(6.0)).pt(px(2.0)).child(head);
        if let Some(d) = it.description {
            body = body.child(div().text_sm().text_color(p.muted).child(d));
        }
        div().w_full().flex().gap_x(px(12.0)).pb(px(if last { 0.0 } else { 20.0 })).child(rail).child(body)
    }))
}

#[derive(Clone)]
pub struct TimelineEvent {
    pub icon: IconName,
    pub tone: Tone,
    pub title: String,
    pub description: Option<String>,
    pub trailing: String,
}

/// Fila individual interactiva de `Timeline` (hover + clic para abrir el registro enlazado).
pub fn hero_timeline_row(
    id: impl Into<ElementId>,
    ev: &TimelineEvent,
    is_last: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = match ev.tone {
        Tone::Default => p.muted,
        _ => p.tone_fg(ev.tone),
    };
    let bg = match ev.tone {
        Tone::Default => p.surface_secondary,
        _ => p.tone_soft_bg(ev.tone),
    };
    let mut rail = div()
        .w(px(28.0))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .w(px(26.0))
                .h(px(26.0))
                .rounded_full()
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(ev.icon, 13.0, fg)),
        );
    if !is_last {
        rail = rail.child(div().w(px(1.5)).flex_1().min_h(px(12.0)).my(px(2.0)).bg(p.separator));
    }

    let mut body = div()
        .flex_1()
        .min_w(px(0.0))
        .pb(px(if !is_last { 6.0 } else { 0.0 }))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(ev.title.clone()),
                )
                .child(div().flex_none().text_xs().text_color(p.muted).child(ev.trailing.clone())),
        );
    if let Some(d) = &ev.description {
        body = body.child(div().text_xs().text_color(p.muted).child(d.clone()));
    }

    div()
        .id(id)
        .px(px(6.0))
        .py(px(4.0))
        .rounded(px(12.0))
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_secondary))
        .flex()
        .items_stretch()
        .gap(px(10.0))
        .child(rail)
        .child(body)
        .ripple(ripple_color(p), 12.0)
}

pub fn hero_timeline(events: &[TimelineEvent], p: Palette) -> Div {
    let mut col = div().w_full().flex().flex_col();
    let last = events.len().saturating_sub(1);
    for (i, ev) in events.iter().enumerate() {
        let fg = match ev.tone {
            Tone::Default => p.muted,
            _ => p.tone_fg(ev.tone),
        };
        let bg = match ev.tone {
            Tone::Default => p.surface_secondary,
            _ => p.tone_soft_bg(ev.tone),
        };
        let mut rail = div()
            .w(px(28.0))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w(px(26.0))
                    .h(px(26.0))
                    .rounded_full()
                    .bg(bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(ev.icon, 13.0, fg)),
            );
        if i < last {
            rail = rail.child(div().w(px(1.5)).flex_1().min_h(px(14.0)).my(px(3.0)).bg(p.separator));
        }

        let mut body = div()
            .flex_1()
            .min_w(px(0.0))
            .pb(px(if i < last { 12.0 } else { 0.0 }))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.fg)
                            .child(ev.title.clone()),
                    )
                    .child(div().text_xs().text_color(p.muted).child(ev.trailing.clone())),
            );
        if let Some(d) = &ev.description {
            body = body.child(div().text_xs().text_color(p.muted).child(d.clone()));
        }

        col = col.child(div().flex().items_stretch().gap(px(10.0)).child(rail).child(body));
    }
    col
}
