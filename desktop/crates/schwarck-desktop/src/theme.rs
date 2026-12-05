//! Sistema de diseño «Schwarck HeroUI» — réplica exacta de `src/ui/theme.css`,
//! `src/ui/pro/Widget.jsx` y `src/ui/kit/parts.jsx` en GPUI nativo (0 % Chromium).
//!
//! Soporta ambos temas de la plataforma de negocio:
//! - Claro (default): fondo `#f1f2f3`, tarjetas `#ffffff`, bandeja `#f4f4f5`, cian `#00b8d4` + tinta `#001f24`.
//! - Oscuro AMOLED: fondo `#000000`, tarjetas `#17171a`, bandeja `#1f1f23`, cian `#00e5ff` + tinta `#001a1f`.

use gpui::{
    AnyElement, BoxShadow, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, SharedString, Stateful, Styled, div, hsla, point, px, rgb, rgba,
};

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
                surface_hover: rgb(0xeaeaec).into(),
                glass: rgba(0xffffffeb).into(),
                fg: rgb(0x0b0b0c).into(),
                muted: rgb(0x6e6e73).into(),
                accent: rgb(0x00b8d4).into(),
                accent_hover: rgb(0x00a3bd).into(),
                accent_fg: rgb(0x001f24).into(),
                success: rgb(0x34c759).into(),
                warning: rgb(0xff9800).into(),
                danger: rgb(0xff3b30).into(),
                danger_fg: rgb(0xffffff).into(),
                segment: rgb(0xffffff).into(),
                segment_fg: rgb(0x0b0b0c).into(),
                border: rgba(0x00000010).into(),
                separator: rgba(0x00000014).into(),
                field_bg: rgb(0xf1f2f3).into(),
                backdrop: hsla(0.0, 0.0, 0.0, 0.35),
            },
            AppTheme::Dark => Palette {
                dark: true,
                bg: rgb(0x000000).into(),
                surface: rgb(0x17171a).into(),
                surface_secondary: rgb(0x1f1f23).into(),
                surface_tertiary: rgb(0x2e2e30).into(),
                surface_hover: rgb(0x28282c).into(),
                glass: rgba(0x17171ae8).into(),
                fg: rgb(0xffffff).into(),
                muted: rgb(0x9a9a9e).into(),
                accent: rgb(0x00e5ff).into(),
                accent_hover: rgb(0x33ecff).into(),
                accent_fg: rgb(0x001a1f).into(),
                success: rgb(0x30d158).into(),
                warning: rgb(0xffca28).into(),
                danger: rgb(0xff453a).into(),
                danger_fg: rgb(0xffffff).into(),
                segment: rgb(0x48484c).into(),
                segment_fg: rgb(0xffffff).into(),
                border: rgba(0xffffff1a).into(),
                separator: rgba(0xffffff1a).into(),
                field_bg: rgb(0x0d0d0f).into(),
                backdrop: hsla(0.0, 0.0, 0.0, 0.62),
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
    pub glass: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_fg: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub danger_fg: Hsla,
    pub segment: Hsla,
    pub segment_fg: Hsla,
    pub border: Hsla,
    pub separator: Hsla,
    pub field_bg: Hsla,
    pub backdrop: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Default,
    Accent,
    Success,
    Warning,
    Danger,
}

impl Palette {
    pub fn tone_fg(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.muted,
            Tone::Accent => self.accent,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
        }
    }

    /// Fondo suave translúcido (~14 %) estilo HeroUI `variant="soft"`.
    pub fn tone_soft_bg(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Default => self.surface_tertiary,
            Tone::Accent => self.accent.opacity(if self.dark { 0.16 } else { 0.13 }),
            Tone::Success => self.success.opacity(if self.dark { 0.16 } else { 0.13 }),
            Tone::Warning => self.warning.opacity(if self.dark { 0.18 } else { 0.14 }),
            Tone::Danger => self.danger.opacity(if self.dark { 0.18 } else { 0.12 }),
        }
    }

    pub fn surface_shadow(self) -> Vec<BoxShadow> {
        if self.dark {
            vec![]
        } else {
            vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.045),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(8.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        }
    }

    pub fn overlay_shadow(self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if self.dark { 0.45 } else { 0.10 }),
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(24.0),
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
                blur_radius: px(4.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum BtnVariant {
    Primary,
    Secondary,
    Soft(Tone),
    Ghost,
    DangerSoft,
}

/// Botón píldora estilo HeroUI (`rounded-full`, texto oscuro sobre cian `#00b8d4` / `#00e5ff`).
pub fn hero_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    p: Palette,
) -> Stateful<Div> {
    let (bg, hover_bg, fg) = match variant {
        BtnVariant::Primary => (p.accent, p.accent_hover, p.accent_fg),
        BtnVariant::Secondary => (p.surface_tertiary, p.surface_hover, p.fg),
        BtnVariant::Soft(tone) => (p.tone_soft_bg(tone), p.tone_soft_bg(tone), p.tone_fg(tone)),
        BtnVariant::Ghost => (hsla(0.0, 0.0, 0.0, 0.0), p.surface_tertiary, p.fg),
        BtnVariant::DangerSoft => (p.tone_soft_bg(Tone::Danger), p.tone_soft_bg(Tone::Danger), p.danger),
    };

    div()
        .id(id)
        .px(px(14.0))
        .py(px(7.0))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .hover(move |s| s.bg(hover_bg))
        .child(label.into())
}

/// Botón circular pequeño para iconos en la isla flotante (Buscar, Alertas, Tema, Sync).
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
        .bg(if active { p.tone_soft_bg(Tone::Warning) } else { hsla(0.0, 0.0, 0.0, 0.0) })
        .text_color(if active { p.warning } else { p.fg })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .hover(move |s| s.bg(p.surface_tertiary))
        .child(label.into())
}

/// HeroUI `Chip variant="soft"`.
pub fn soft_chip(label: impl Into<SharedString>, tone: Tone, p: Palette) -> Div {
    div()
        .px(px(10.0))
        .py(px(3.0))
        .rounded_full()
        .bg(p.tone_soft_bg(tone))
        .text_color(p.tone_fg(tone))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}

pub fn status_chip(status: &str, p: Palette) -> Div {
    let (label, tone) = match status {
        "done" | "won" | "paid" | "accepted" => (status_es(status), Tone::Success),
        "doing" | "proposal" | "active" | "partial" | "viewed" => (status_es(status), Tone::Accent),
        "contacted" | "pending" | "todo" | "sent" => (status_es(status), Tone::Warning),
        "overdue" | "lost" | "declined" | "void" => (status_es(status), Tone::Danger),
        _ => (status_es(status), Tone::Default),
    };
    soft_chip(label, tone, p)
}

fn status_es(s: &str) -> &'static str {
    match s {
        "draft" => "Borrador",
        "sent" => "Enviada",
        "viewed" => "Vista",
        "accepted" => "Aceptada",
        "declined" => "Rechazada",
        "pending" => "Pendiente",
        "partial" => "Parcial",
        "paid" => "Pagada",
        "overdue" => "Vencida",
        "issued" => "Emitido",
        "void" => "Anulada",
        "todo" => "Por hacer",
        "doing" => "En curso",
        "done" => "Hecha",
        "new" => "Nuevo",
        "contacted" => "Contactado",
        "proposal" => "Propuesta",
        "won" => "Ganado",
        "lost" => "Perdido",
        "active" => "Activo",
        "paused" => "Pausado",
        _ => "Abierto",
    }
}

/// Avatar circular HeroUI `variant="soft"` con iniciales determinadas por el nombre.
pub fn person_avatar(name: &str, p: Palette) -> Div {
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase();
    let ini = if initials.is_empty() { "·".to_string() } else { initials };
    let sum: usize = name.bytes().map(|b| b as usize).sum();
    let tone = match sum % 4 {
        0 => Tone::Accent,
        1 => Tone::Success,
        2 => Tone::Warning,
        _ => Tone::Default,
    };

    div()
        .w(px(38.0))
        .h(px(38.0))
        .rounded_full()
        .bg(p.tone_soft_bg(tone))
        .text_color(p.tone_fg(tone))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(ini)
}

/// HeroUI Pro `Widget`: marco exterior `28px` (`surface-secondary`) + tarjeta interior `22px` (`surface`).
pub fn widget(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    body: impl IntoElement,
    p: Palette,
) -> Div {
    let mut header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .pt(px(8.0))
        .pb(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                )
                .when_some(description, |el, desc| {
                    el.child(div().text_xs().text_color(p.muted).child(desc))
                }),
        );
    if let Some(act) = action {
        header = header.child(act);
    }

    div()
        .w_full()
        .rounded(px(28.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .p(px(6.0))
        .shadow(p.surface_shadow())
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .w_full()
                .rounded(px(22.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .p(px(18.0))
                .shadow(p.surface_shadow())
                .child(body),
        )
}

/// Tarjeta HeroUI simple `rounded-[22px]` (`Card`).
pub fn surface_card(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(22.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .p(px(16.0))
        .shadow(p.surface_shadow())
}

/// Cabecera de página idéntica a `PageHeader` en `src/ui/kit/parts.jsx`.
pub fn page_header(
    eyebrow: impl Into<SharedString>,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    actions: Option<AnyElement>,
    p: Palette,
) -> Div {
    let mut row = div()
        .w_full()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(16.0))
        .mb(px(6.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(eyebrow.into()),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                )
                .child(div().text_sm().text_color(p.muted).child(description.into())),
        );
    if let Some(act) = actions {
        row = row.child(act);
    }
    row
}

/// Grupo de 4 KPIs dentro de un solo `Widget` separados por líneas finas verticales (`KpiGroup`).
pub struct KpiSpec {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Option<Tone>,
}

pub fn kpi_group_widget(
    title: &'static str,
    description: Option<SharedString>,
    items: Vec<KpiSpec>,
    p: Palette,
) -> Div {
    let mut row = div().w_full().flex().items_stretch();
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 {
            row = row.child(
                div()
                    .w(px(1.0))
                    .mx(px(18.0))
                    .my(px(4.0))
                    .bg(p.separator),
            );
        }
        let val_color = item.tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);
        row = row.child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(div().text_xs().text_color(p.muted).child(item.label))
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(val_color)
                        .child(item.value),
                )
                .child(div().text_xs().text_color(p.muted).child(item.sub)),
        );
    }
    widget(title, description, None, row, p)
}

/// Estado vacío HeroUI (`Empty` de `parts.jsx`) para la BD limpia desde cero.
pub fn empty_state(
    icon: &'static str,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    action: Option<AnyElement>,
    p: Palette,
) -> Div {
    let mut box_el = div()
        .w_full()
        .rounded(px(24.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.separator)
        .px(px(28.0))
        .py(px(44.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(48.0))
                .h(px(48.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .flex()
                .items_center()
                .justify_center()
                .text_xl()
                .child(icon),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(p.muted)
                .child(text.into()),
        );
    if let Some(act) = action {
        box_el = box_el.child(div().mt(px(8.0)).child(act));
    }
    box_el
}

trait WhenSomeExt: Sized {
    fn when_some<T>(self, opt: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        match opt {
            Some(v) => f(self, v),
            None => self,
        }
    }
}
impl<E> WhenSomeExt for E {}
