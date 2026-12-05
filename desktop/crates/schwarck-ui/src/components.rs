//! Componentes HeroUI Kit + Pro transcritos de `src/ui/kit/` y `src/ui/pro/`:
//! `Widget`, `SurfaceCard`, `PageHeader`, `KpiGroup`, `TrendChip`, `ComposedChart` (animado),
//! `ProgressMeter` (animado), `KanbanColumn`, `SwitchField`, `Avatar`, `Chip`, `Kbd`, `Empty`, `ToastBanner`.

use crate::motion::{animate_bar_height, animate_meter_width, animate_toast_enter};
use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, Styled, div, hsla, px,
};

/// `Chip variant="soft"`.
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

/// `StatusChip` con traducción canónica de estados de Negocio.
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

pub fn status_es(s: &str) -> &'static str {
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

/// `TrendChip` de HeroUI Pro (`src/ui/pro/Widget.jsx`): flecha + porcentaje + tono según `up_is_good`.
pub fn trend_chip(value: f64, up_is_good: bool, label: Option<&str>, p: Palette) -> Div {
    let (tone, arrow, text) = format_trend(value, up_is_good);
    let mut row = div().flex().items_center().gap(px(6.0)).child(
        div()
            .px(px(7.0))
            .py(px(2.0))
            .rounded_full()
            .bg(p.tone_soft_bg(tone))
            .text_color(p.tone_fg(tone))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .child(format!("{arrow} {text}")),
    );
    if let Some(lbl) = label {
        row = row.child(div().text_xs().text_color(p.muted).child(lbl.to_string()));
    }
    row
}

pub fn format_trend(value: f64, up_is_good: bool) -> (Tone, &'static str, String) {
    if !value.is_finite() || value.abs() < 0.0005 {
        return (Tone::Default, "—", "0,0 %".into());
    }
    let up = value > 0.0;
    let tone = if up == up_is_good {
        Tone::Success
    } else {
        Tone::Danger
    };
    let arrow = if up { "↑" } else { "↓" };
    let sign = if up { "+" } else { "−" };
    let pct = format!("{sign}{:.1} %", (value.abs() * 100.0)).replace('.', ",");
    (tone, arrow, pct)
}

/// `Kbd` HeroUI (`Ctrl K`, `ESC`, etc.).
pub fn kbd(keys: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(7.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.separator)
        .text_color(p.muted)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(keys.into())
}

/// `Avatar` circular HeroUI `variant="soft"` (`Person` en `parts.jsx`).
pub fn person_avatar(name: &str, p: Palette) -> Div {
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase();
    let ini = if initials.is_empty() {
        "·".to_string()
    } else {
        initials
    };
    let sum: usize = name.bytes().map(|b| b as usize).sum();
    let tone = match sum % 5 {
        0 => Tone::Accent,
        1 => Tone::Success,
        2 => Tone::Warning,
        3 => Tone::Blue,
        _ => Tone::Purple,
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

/// `SwitchField` HeroUI (`src/ui/kit/SwitchField.jsx`): etiqueta + descripción + píldora deslizante.
pub fn switch_field(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    checked: bool,
    p: Palette,
) -> Stateful<Div> {
    let track_bg = if checked { p.accent } else { p.surface_tertiary };
    let thumb_offset = if checked { 18.0 } else { 2.0 };
    div()
        .id(id)
        .w_full()
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(16.0))
        .bg(p.surface_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                )
                .child(div().text_xs().text_color(p.muted).child(description.into())),
        )
        .child(
            div()
                .relative()
                .w(px(40.0))
                .h(px(24.0))
                .rounded_full()
                .bg(track_bg)
                .child(
                    div()
                        .absolute()
                        .top(px(2.0))
                        .left(px(thumb_offset))
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded_full()
                        .bg(if checked { p.accent_fg } else { p.surface })
                        .shadow(p.segment_shadow()),
                ),
        )
}

/// `Widget` de doble marco HeroUI Pro (`28px` exterior + `22px` interior).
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
        .child({
            let mut left = div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                );
            if let Some(desc) = description {
                left = left.child(div().text_xs().text_color(p.muted).child(desc));
            }
            left
        });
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

/// `Card` HeroUI simple `rounded-[22px]`.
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

/// `PageHeader` idéntico a `src/ui/kit/parts.jsx`.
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

/// Especificación de KPI con delta opcional (`TrendChip`) y mini sparkline de barras.
pub struct KpiSpec {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Option<Tone>,
    pub delta: Option<(f64, bool)>,
    pub spark: Vec<f64>,
}

/// `KpiGroup` dentro de un `Widget` con separadores verticales y mini sparkline.
pub fn kpi_group_widget(
    title: &'static str,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    items: Vec<KpiSpec>,
    p: Palette,
) -> Div {
    let mut row = div().w_full().flex().items_stretch();
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 {
            row = row.child(div().w(px(1.0)).mx(px(18.0)).my(px(4.0)).bg(p.separator));
        }
        let val_color = item.tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);
        let spark_color = item.tone.map(|t| p.tone_fg(t)).unwrap_or(p.chart_in);

        let mut col = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(div().text_xs().text_color(p.muted).child(item.label))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(val_color)
                            .child(item.value),
                    )
                    .child(mini_sparkline(&item.spark, spark_color)),
            );

        if let Some((d, up_is_good)) = item.delta {
            col = col.child(trend_chip(d, up_is_good, Some(&item.sub), p));
        } else {
            col = col.child(div().text_xs().text_color(p.muted).child(item.sub));
        }
        row = row.child(col);
    }
    widget(title, description, action, row, p)
}

fn mini_sparkline(values: &[f64], color: Hsla) -> Div {
    if values.len() < 2 {
        return div();
    }
    let max_v = values
        .iter()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1.0);
    div()
        .h(px(24.0))
        .flex()
        .items_end()
        .gap(px(2.0))
        .children(values.iter().take(12).map(|&v| {
            let h = ((v.max(0.0) / max_v) * 22.0).max(2.0) as f32;
            div().w(px(4.0)).h(px(h)).rounded_full().bg(color.opacity(0.75))
        }))
}

/// Punto mensual para `ComposedChart` (`Entradas` vs `Salidas` o `Facturado` vs `Cobrado`).
#[derive(Debug, Clone)]
pub struct ChartBarPoint {
    pub label: String,
    pub primary: f64,
    pub secondary: f64,
}

/// `ComposedChart` animado en GPU (`360 ms ease_out_quint`): réplica del gráfico de 12 meses de `Inicio` y `Cobros`.
pub fn composed_bar_chart(
    chart_id: &'static str,
    primary_label: &'static str,
    secondary_label: &'static str,
    primary_color: Hsla,
    secondary_color: Hsla,
    points: &[ChartBarPoint],
    p: Palette,
) -> Div {
    let max_val = points
        .iter()
        .map(|pt| pt.primary.max(pt.secondary))
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let max_h = 132.0_f32;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Leyenda superior
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(legend_dot(primary_label, primary_color, p))
                .child(legend_dot(secondary_label, secondary_color, p)),
        )
        // Barras animadas
        .child(
            div()
                .w_full()
                .h(px(max_h + 26.0))
                .pt(px(8.0))
                .border_b_1()
                .border_color(p.separator)
                .flex()
                .items_end()
                .justify_between()
                .gap(px(6.0))
                .children(points.iter().enumerate().map(|(i, pt)| {
                    let h1 = ((pt.primary.max(0.0) / max_val) as f32 * max_h).max(3.0);
                    let h2 = ((pt.secondary.max(0.0) / max_val) as f32 * max_h).max(3.0);
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .h(px(max_h))
                                .flex()
                                .items_end()
                                .gap(px(3.0))
                                .child(animate_bar_height(
                                    ElementId::Name(format!("{chart_id}-p-{i}").into()),
                                    h1,
                                    div().w(px(12.0)).rounded_t(px(5.0)).bg(primary_color),
                                ))
                                .child(animate_bar_height(
                                    ElementId::Name(format!("{chart_id}-s-{i}").into()),
                                    h2,
                                    div().w(px(12.0)).rounded_t(px(5.0)).bg(secondary_color),
                                )),
                        )
                        .child(div().text_xs().text_color(p.muted).child(pt.label.clone()))
                })),
        )
}

fn legend_dot(label: &'static str, color: Hsla, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(div().w(px(9.0)).h(px(9.0)).rounded_full().bg(color))
        .child(div().text_xs().text_color(p.muted).child(label))
}

/// Barra proporcional animada (`ProgressMeter`) para Aging de Cobros, categorías de Gastos y avance de Proyectos.
pub fn progress_meter(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value_label: impl Into<SharedString>,
    fraction: f64,
    color: Hsla,
    p: Palette,
) -> Div {
    let pct = fraction.clamp(0.0, 1.0) as f32;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.into()))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(value_label.into())),
        )
        .child(
            div()
                .w(px(260.0))
                .h(px(8.0))
                .rounded_full()
                .bg(p.surface_tertiary)
                .overflow_hidden()
                .child(animate_meter_width(
                    id,
                    260.0 * pct,
                    div().h_full().rounded_full().bg(color),
                )),
        )
}

/// Columna Kanban estilo `src/ui/pro/Kanban.jsx` (bandeja `surface-secondary` `22px` + tarjetas `surface` `16px`).
pub fn kanban_column(
    title: &'static str,
    count: usize,
    tone: Tone,
    cards: Vec<AnyElement>,
    p: Palette,
) -> Div {
    div()
        .flex_1()
        .min_w(px(230.0))
        .rounded(px(22.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(p.tone_fg(tone)))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title)),
                )
                .child(soft_chip(count.to_string(), tone, p)),
        )
        .children(if cards.is_empty() {
            vec![
                div()
                    .py(px(20.0))
                    .flex()
                    .justify_center()
                    .text_xs()
                    .text_color(p.muted)
                    .child("Sin elementos")
                    .into_any_element(),
            ]
        } else {
            cards
        })
}

/// Tarjeta dentro de una columna Kanban.
pub fn kanban_card(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(16.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .p(px(12.0))
        .shadow(p.surface_shadow())
        .flex()
        .flex_col()
        .gap(px(8.0))
}

/// Barra de pestañas segmentada (`Segment`) reutilizable para filtros (`Embudo | Lista`, `Por cobrar | Historial`, periodos).
pub fn segment_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(13.0))
        .py(px(6.0))
        .rounded_full()
        .cursor_pointer()
        .bg(if active {
            p.segment
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .text_color(if active { p.segment_fg } else { p.muted })
        .text_xs()
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .shadow(if active { p.segment_shadow() } else { vec![] })
        .hover(move |s| if active { s } else { s.text_color(p.fg) })
        .child(label.into())
}

pub fn segment_tray(children: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .rounded_full()
        .bg(p.surface_tertiary)
        .p(px(4.0))
        .flex()
        .items_center()
        .gap(px(3.0))
        .children(children)
}

/// Estado vacío HeroUI (`Empty` de `parts.jsx`).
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
        .py(px(42.0))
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
        .child(div().text_sm().text_color(p.muted).child(text.into()));
    if let Some(act) = action {
        box_el = box_el.child(div().mt(px(8.0)).child(act));
    }
    box_el
}

/// Notificación flotante Toast HeroUI (esquina inferior derecha con animación `ease_out_quint`).
pub fn toast_banner(
    seq: u64,
    message: impl Into<SharedString>,
    tone: Tone,
    p: Palette,
) -> impl IntoElement {
    let card = div()
        .px(px(16.0))
        .py(px(11.0))
        .rounded_full()
        .bg(p.surface)
        .border_1()
        .border_color(p.tone_fg(tone).opacity(0.45))
        .shadow(p.overlay_shadow())
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(p.tone_fg(tone)))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(message.into()),
        );
    animate_toast_enter(ElementId::Name(format!("toast-{seq}").into()), card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trend_chip_formatting_and_tones_match_heroui_pro() {
        let (tone, arrow, text) = format_trend(0.214, true);
        assert_eq!(tone, Tone::Success);
        assert_eq!(arrow, "↑");
        assert_eq!(text, "+21,4 %");

        // En gastos, subir es malo (`up_is_good = false`)
        let (tone_exp, arrow_exp, text_exp) = format_trend(0.124, false);
        assert_eq!(tone_exp, Tone::Danger);
        assert_eq!(arrow_exp, "↑");
        assert_eq!(text_exp, "+12,4 %");

        // Sin cambio -> neutro
        let (tone_flat, arrow_flat, text_flat) = format_trend(0.0, true);
        assert_eq!(tone_flat, Tone::Default);
        assert_eq!(arrow_flat, "—");
        assert_eq!(text_flat, "0,0 %");
    }

    #[test]
    fn status_labels_cover_all_negocio_states() {
        for st in [
            "draft", "sent", "viewed", "accepted", "declined", "pending", "partial", "paid",
            "overdue", "todo", "doing", "done", "new", "contacted", "proposal", "won", "lost",
        ] {
            assert_ne!(status_es(st), "Abierto", "Falta etiqueta en español para '{st}'");
        }
    }
}
