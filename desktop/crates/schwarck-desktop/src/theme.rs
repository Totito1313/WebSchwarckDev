//! Paleta visual y componentes base de Schwarck Desktop (estilo Linear oscuro en GPU).

use gpui::{AnyElement, Div, InteractiveElement, ParentElement, SharedString, Styled, div, px, rgb};

pub const BG: u32 = 0x090c10;
pub const SIDEBAR: u32 = 0x0f141c;
pub const SURFACE: u32 = 0x131924;
pub const ELEVATED: u32 = 0x1a2232;
pub const BORDER: u32 = 0x243044;
pub const TEXT: u32 = 0xe6edf3;
pub const MUTED: u32 = 0x8b9bb4;
pub const DIM: u32 = 0x5c6b82;
pub const ACCENT: u32 = 0x38bdf8;
pub const ACCENT_BG: u32 = 0x0f2940;
pub const SUCCESS: u32 = 0x34d399;
pub const SUCCESS_BG: u32 = 0x0d2e24;
pub const WARNING: u32 = 0xfbbf24;
pub const WARNING_BG: u32 = 0x33250c;
pub const DANGER: u32 = 0xf87171;
pub const DANGER_BG: u32 = 0x351418;

pub fn card() -> Div {
    div()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(12.0))
        .p(px(16.0))
}

pub fn kpi_card(title: &'static str, value: impl Into<SharedString>, subtitle: impl Into<SharedString>, accent_hex: u32) -> Div {
    card()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(div().text_xs().text_color(rgb(MUTED)).child(title))
        .child(div().text_xl().text_color(rgb(accent_hex)).child(value.into()))
        .child(div().text_xs().text_color(rgb(DIM)).child(subtitle.into()))
}

pub fn badge(label: impl Into<SharedString>, fg: u32, bg_hex: u32) -> Div {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(rgb(bg_hex))
        .text_color(rgb(fg))
        .text_xs()
        .child(label.into())
}

pub fn status_badge(status: &str) -> Div {
    match status {
        "done" | "won" | "paid" | "accepted" => badge(status.to_uppercase(), SUCCESS, SUCCESS_BG),
        "doing" | "proposal" | "active" | "partial" => badge(status.to_uppercase(), ACCENT, ACCENT_BG),
        "contacted" | "pending" | "todo" => badge(status.to_uppercase(), WARNING, WARNING_BG),
        "overdue" | "lost" | "declined" => badge(status.to_uppercase(), DANGER, DANGER_BG),
        other => badge(other.to_uppercase(), MUTED, ELEVATED),
    }
}

pub fn pill_button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, primary: bool) -> gpui::Stateful<Div> {
    let bg_hex = if primary { ACCENT_BG } else { ELEVATED };
    let fg_hex = if primary { ACCENT } else { TEXT };
    let border_hex = if primary { ACCENT } else { BORDER };

    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(rgb(bg_hex))
        .border_1()
        .border_color(rgb(border_hex))
        .text_color(rgb(fg_hex))
        .text_xs()
        .cursor_pointer()
        .hover(|s| s.bg(rgb(if primary { 0x163b5c } else { 0x233046 })))
        .child(label.into())
}

pub fn section_header(title: &'static str, subtitle: impl Into<SharedString>, trailing: Option<AnyElement>) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .mb(px(6.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_xl().text_color(rgb(TEXT)).child(title))
                .child(div().text_xs().text_color(rgb(MUTED)).child(subtitle.into())),
        );
    if let Some(el) = trailing {
        row = row.child(el);
    }
    row
}
