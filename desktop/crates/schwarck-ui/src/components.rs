//! Componentes compuestos HeroUI Kit + Pro (`src/ui/kit/parts.jsx`, `src/ui/pro/Widget.jsx`,
//! `src/ui/pro/Kanban.jsx`): cero emojis — todos los iconos provienen de `@gravity-ui/icons` (`IconName`),
//! y `KpiGroup` usa `sparkline` vectorial de línea + degradado + punto final.

use crate::charts::sparkline;
use crate::controls::{ChipVariant, hero_chip};
use crate::icons::{IconName, icon};
use crate::motion::animate_toast_enter;
use crate::tokens::{Palette, Tone};
use gpui::{
    AnyElement, BorderStyle, Bounds, Corners, Div, Edges, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, SharedString, Stateful, Styled, canvas,
    div, hsla, point, px, quad, size,
};

/// `Chip variant="soft"`.
pub fn soft_chip(label: impl Into<SharedString>, tone: Tone, p: Palette) -> Div {
    hero_chip(label, tone, ChipVariant::Soft, None, false, p)
}

/// `StatusChip` con punto semántico y textos oficiales de `/admin/negocio/`.
pub fn status_chip(status: &str, p: Palette) -> Div {
    let (label, tone) = status_label_tone(status);
    hero_chip(label, tone, ChipVariant::Soft, None, true, p)
}

pub fn status_label_tone(status: &str) -> (&'static str, Tone) {
    match status {
        "paid" | "won" | "done" | "published" | "accepted" => (
            match status {
                "won" => "Ganado",
                "done" => "Hecha",
                "published" => "Publicada",
                "accepted" => "Firmada",
                _ => "Cobrada",
            },
            Tone::Success,
        ),
        "partial" | "negotiation" | "review" | "scheduled" | "contacted" => (
            match status {
                "partial" => "Parcial",
                "negotiation" => "Negociación",
                "review" => "Revisión",
                "scheduled" => "Programada",
                _ => "Contactado",
            },
            Tone::Warning,
        ),
        "overdue" | "lost" | "declined" | "void" | "urgent" | "high" => (
            match status {
                "lost" => "Perdido",
                "declined" => "Rechazada",
                "void" => "Anulada",
                "urgent" => "Urgente",
                "high" => "Alta",
                _ => "Vencida",
            },
            Tone::Danger,
        ),
        "active" | "doing" | "qualified" | "proposal" | "sent" | "viewed" | "pending" => (
            match status {
                "active" => "Activo",
                "doing" => "En curso",
                "qualified" => "Calificado",
                "proposal" => "Propuesta",
                "sent" => "Enviada",
                "viewed" => "Vista",
                _ => "Pendiente",
            },
            Tone::Accent,
        ),
        "new" | "todo" | "draft" | "idea" | "paused" | "medium" => (
            match status {
                "new" => "Nuevo",
                "todo" => "Por hacer",
                "idea" => "Idea",
                "paused" => "En pausa",
                "medium" => "Media",
                _ => "Borrador",
            },
            Tone::Default,
        ),
        _ => ("Activo", Tone::Default),
    }
}

/// `TrendChip` exacto de `src/ui/pro/Widget.jsx` con SVG `ArrowUp` / `ArrowDown` / `Minus`.
pub fn format_trend(value: f64, up_is_good: bool) -> (String, Tone, IconName) {
    let flat = value.abs() < 0.0005;
    let up = value > 0.0;
    let tone = if flat {
        Tone::Default
    } else if up == up_is_good {
        Tone::Success
    } else {
        Tone::Danger
    };
    let ico = if flat {
        IconName::Minus
    } else if up {
        IconName::ArrowUp
    } else {
        IconName::ArrowDown
    };
    let sign = if flat { "" } else if up { "+" } else { "−" };
    (format!("{sign}{:.1} %", value.abs() * 100.0), tone, ico)
}

pub fn trend_chip(value: f64, up_is_good: bool, label: Option<&str>, p: Palette) -> Div {
    let (txt, tone, ico) = format_trend(value, up_is_good);
    let fg = p.tone_fg(tone);
    let mut row = div().flex().items_center().gap(px(6.0)).child(
        div()
            .px(px(7.0))
            .py(px(2.0))
            .rounded_full()
            .bg(p.tone_soft_bg(tone))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(icon(ico, 11.0, fg))
            .child(txt),
    );
    if let Some(l) = label {
        row = row.child(div().text_xs().text_color(p.muted).child(l.to_string()));
    }
    row
}

/// `Kbd` HeroUI.
pub fn kbd(label: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(p.surface_tertiary)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .child(label.into())
}

/// `Person` avatar de iniciales (`src/ui/kit/parts.jsx`).
pub fn person_avatar(name: &str, p: Palette) -> Div {
    let tones = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Blue, Tone::Purple];
    let hash: usize = name.bytes().map(|b| b as usize).sum();
    let tone = tones[hash % tones.len()];
    let ini: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase();
    let text = if ini.is_empty() { "·".into() } else { ini };
    div()
        .w(px(32.0))
        .h(px(32.0))
        .flex_none()
        .rounded_full()
        .bg(p.tone_soft_bg(tone))
        .text_color(p.tone_fg(tone))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(text)
}

/// Fondo de matriz de puntos GPU (`dot-grid`) para el lienzo personalizable y espacios vacíos
/// del tablero Bento de Inicio.
pub fn dot_grid_backdrop(spacing_px: f32, dot_radius: f32, color: Hsla) -> Div {
    let step = spacing_px.max(10.0);
    let r = dot_radius.max(0.8);
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _cx| {
                let x0: f32 = bounds.origin.x.into();
                let y0: f32 = bounds.origin.y.into();
                let w: f32 = bounds.size.width.into();
                let h: f32 = bounds.size.height.into();
                if w < step || h < step {
                    return;
                }
                let cols = ((w / step).floor() as usize).min(120);
                let rows = ((h / step).floor() as usize).min(120);
                let d = r * 2.0;
                for row in 0..=rows {
                    let cy = y0 + step * 0.5 + row as f32 * step;
                    if cy > y0 + h - r {
                        break;
                    }
                    for col in 0..=cols {
                        let cx = x0 + step * 0.5 + col as f32 * step;
                        if cx > x0 + w - r {
                            break;
                        }
                        window.paint_quad(quad(
                            Bounds::new(point(px(cx - r), px(cy - r)), size(px(d), px(d))),
                            Corners::all(px(r)),
                            color,
                            Edges::default(),
                            hsla(0.0, 0.0, 0.0, 0.0),
                            BorderStyle::Solid,
                        ));
                    }
                }
            },
        )
        .size_full(),
    )
}

/// Enlace compacto de esquina de Widget (`Gastos →`, `Cobros →`, `Tareas →`) exacto de `widgets.jsx:More`.
pub fn widget_more_link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(8.0))
        .py(px(4.0))
        .rounded_full()
        .cursor_pointer()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .hover(move |s| s.bg(p.surface_tertiary).text_color(p.fg))
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(label.into())
        .child(icon(IconName::ArrowRight, 11.0, p.muted))
}

/// `Widget` de doble marco exacto de `src/ui/pro/Widget.jsx`:
/// marco exterior `rounded-[28px]` (`surface-secondary`, `p-[6px]`) + superficie interior `rounded-[22px]`.
/// Soporta `flush` (padding compacto para listas) y `h_full()` para alinear filas de rejilla Bento.
pub fn widget_pro(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    flush: bool,
    body: impl IntoElement,
    p: Palette,
) -> Div {
    let hover_border = p.fg.opacity(if p.dark { 0.16 } else { 0.12 });
    let mut header = div()
        .min_h(px(36.0))
        .px(px(12.0))
        .pt(px(5.0))
        .pb(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                )
                .children(description.map(|d| div().text_xs().text_color(p.muted).child(d))),
        );
    if let Some(act) = action {
        header = header.child(div().flex_none().child(act));
    }

    div()
        .w_full()
        .h_full()
        .rounded(px(28.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.border_color(hover_border))
        .p(px(6.0))
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .w_full()
                .flex_1()
                .rounded(px(22.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow(p.surface_shadow())
                .p(px(if flush { 8.0 } else { 16.0 }))
                .child(body),
        )
}

/// `Widget` estándar retrocompatible.
pub fn widget(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    body: impl IntoElement,
    p: Palette,
) -> Div {
    widget_pro(title, description, action, false, body, p)
}

/// `Card` superficie blanca (`#ffffff` / `#17171a`) `rounded-[24px]`.
pub fn surface_card(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(24.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .p(px(18.0))
}

/// `PageHeader` exacto de `src/ui/kit/parts.jsx` (`sw-eyebrow` 11px + `h1` 28px `font-semibold` + `text-sm`).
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
        .flex_wrap()
        .items_end()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(eyebrow.into()),
                )
                .child(
                    div()
                        .text_size(px(28.0))
                        .line_height(px(34.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                )
                .child(div().text_sm().text_color(p.muted).child(description.into())),
        );
    if let Some(a) = actions {
        row = row.child(div().flex().flex_wrap().items_center().gap(px(8.0)).child(a));
    }
    row
}

/// `Kpi` con `TrendChip` y **línea de tendencia `Sparkline` vectorial** (`src/ui/pro/Widget.jsx`).
pub struct KpiSpec {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Option<Tone>,
    pub delta: Option<(f64, bool)>,
    pub spark: Vec<f64>,
    pub spark_color: Option<Hsla>,
}

/// Celda KPI individual reutilizable con tamaño configurable de sparkline y hover táctil.
pub fn kpi_cell_sized(
    id: impl Into<ElementId>,
    item: KpiSpec,
    clickable: bool,
    spark_w: f32,
    spark_h: f32,
    p: Palette,
) -> Stateful<Div> {
    let val_color = item.tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);
    let spark_c = item.spark_color.unwrap_or_else(|| {
        if let Some((d, up_good)) = item.delta {
            if d.abs() < 0.0005 {
                p.muted
            } else if (d > 0.0) == up_good {
                p.success
            } else {
                p.danger
            }
        } else {
            p.accent
        }
    });

    let mut left = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(div().text_xs().text_color(p.muted).child(item.label))
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(val_color)
                .child(item.value),
        );
    if let Some((delta, up_good)) = item.delta {
        left = left.child(trend_chip(delta, up_good, Some(&item.sub), p));
    } else {
        left = left.child(div().text_xs().text_color(p.muted).child(item.sub));
    }

    let mut col = div()
        .id(id)
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(hsla(0.0, 0.0, 0.0, 0.0))
        .p(px(10.0))
        .flex()
        .items_end()
        .justify_between()
        .gap(px(10.0))
        .child(left);

    if clickable {
        col = col
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_secondary).border_color(p.border));
    } else {
        col = col.hover(move |s| s.bg(p.surface_secondary.opacity(0.65)));
    }

    if item.spark.len() > 1 {
        col = col.child(sparkline(item.spark, spark_c, spark_w, spark_h, p));
    }
    col
}

/// Celda KPI individual reutilizable (permite adjuntar `on_click` + hover `bg-surface-secondary`
/// exacto de `src/ui/pro/Widget.jsx:88-91`).
pub fn kpi_cell(id: impl Into<ElementId>, item: KpiSpec, clickable: bool, p: Palette) -> Stateful<Div> {
    kpi_cell_sized(id, item, clickable, 92.0, 34.0, p)
}

pub fn kpi_group_widget(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    items: Vec<KpiSpec>,
    p: Palette,
) -> Div {
    let mut row = div().w_full().flex().items_stretch();
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 {
            row = row.child(div().w(px(1.0)).mx(px(10.0)).my(px(4.0)).bg(p.separator));
        }
        row = row.child(kpi_cell(ElementId::Name(format!("kpi-c-{idx}").into()), item, false, p));
    }
    widget(title, description, action, row, p)
}

/// Versión interactiva de `KpiGroup` donde el llamador construye cada `kpi_cell` con su `on_click`.
pub fn kpi_group_interactive(
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
    cells: Vec<AnyElement>,
    p: Palette,
) -> Div {
    let mut row = div().w_full().flex().items_stretch();
    for (idx, cell) in cells.into_iter().enumerate() {
        if idx > 0 {
            row = row.child(div().w(px(1.0)).mx(px(10.0)).my(px(4.0)).bg(p.separator));
        }
        row = row.child(cell);
    }
    widget_pro(title, None, action, false, row, p)
}

/// Barra proporcional GPU 100 % responsiva al ancho disponible (`w_full()`).
pub fn mini_proportion_bar(ratio: f32, height_px: f32, color: Hsla, p: Palette) -> Div {
    let pct = ratio.clamp(0.0, 1.0);
    let track = p.surface_tertiary;
    let h = height_px.max(4.0);
    div().w_full().h(px(h)).child(
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _cx| {
                let x0: f32 = bounds.origin.x.into();
                let y0: f32 = bounds.origin.y.into();
                let w: f32 = bounds.size.width.into();
                let bh: f32 = bounds.size.height.into();
                if w < 4.0 || bh < 2.0 {
                    return;
                }
                let r = bh * 0.5;
                window.paint_quad(quad(
                    Bounds::new(point(px(x0), px(y0)), size(px(w), px(bh))),
                    Corners::all(px(r)),
                    track,
                    Edges::default(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    BorderStyle::Solid,
                ));
                if pct > 0.001 {
                    let fw = (w * pct).clamp(bh.max(7.0).min(w), w);
                    window.paint_quad(quad(
                        Bounds::new(point(px(x0), px(y0)), size(px(fw), px(bh))),
                        Corners::all(px(r)),
                        color,
                        Edges::default(),
                        hsla(0.0, 0.0, 0.0, 0.0),
                        BorderStyle::Solid,
                    ));
                }
            },
        )
        .size_full(),
    )
}

/// Medidor proporcional 100 % responsivo (`Meter` / `ProgressBar` HeroUI v3).
pub fn progress_meter(
    _id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    right_text: impl Into<SharedString>,
    ratio: f32,
    color: Hsla,
    p: Palette,
) -> Div {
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
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(right_text.into()),
                ),
        )
        .child(mini_proportion_bar(ratio, 7.0, color, p))
}

/// Fila horizontal de 3 columnas del `Embudo` (`[Etapa] | [Barra responsiva full-width] | [Conteo 0/1/2/10]`)
/// con paridad exacta respecto a `src/ui/negocio/home/widgets.jsx:445-460`.
pub fn funnel_stage_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: usize,
    ratio: f32,
    color: Hsla,
    p: Palette,
) -> Stateful<Div> {
    let eff_ratio = if count == 0 { 0.0 } else { ratio.clamp(0.0, 1.0) };
    div()
        .id(id)
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(12.0))
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_secondary))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(90.0))
                .flex_none()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if count > 0 { p.fg } else { p.muted })
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(40.0))
                .child(mini_proportion_bar(eff_ratio, 10.0, color, p)),
        )
        .child(
            div()
                .w(px(30.0))
                .flex_none()
                .text_right()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(if count > 0 { p.fg } else { p.muted })
                .child(count.to_string()),
        )
}

/// Barra de progreso segmentada con **hitos (dots)** para `Proyectos en curso` y pantalla `Proyectos`.
/// Elimina el recorte del `%` en círculos pequeños y muestra visualmente los segmentos/hitos completados,
/// el hito activo con halo sutil y los pendientes.
pub fn milestone_progress_bar(
    segments: usize,
    done_segments: usize,
    pct: f32,
    tone: Tone,
    p: Palette,
) -> Div {
    let segs = segments.clamp(3, 8);
    let done = done_segments.min(segs);
    let clamped_pct = pct.clamp(0.0, 100.0);
    let fill = p.tone_solid(tone);
    let halo = fill.opacity(0.24);
    let track = p.surface_tertiary;
    let border = p.border;
    let surface = p.surface;

    div().w_full().h(px(16.0)).child(
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _cx| {
                let x0: f32 = bounds.origin.x.into();
                let y0: f32 = bounds.origin.y.into();
                let w: f32 = bounds.size.width.into();
                let h: f32 = bounds.size.height.into();
                if w < 36.0 || h < 8.0 {
                    return;
                }
                let cy = y0 + h * 0.5;
                let bar_h = 5.0_f32;
                let bar_y = cy - bar_h * 0.5;
                let dot_r = 3.5_f32;
                let pad_x = dot_r + 2.0;
                let inner_w = (w - pad_x * 2.0).max(16.0);
                let step = inner_w / segs as f32;
                let gap = 5.0_f32;

                // 1. Segmentos entre hitos
                let frac_progress = (clamped_pct / 100.0) * segs as f32;
                for i in 0..segs {
                    let sx = x0 + pad_x + i as f32 * step + gap * 0.5;
                    let sw = (step - gap).max(4.0);
                    window.paint_quad(quad(
                        Bounds::new(point(px(sx), px(bar_y)), size(px(sw), px(bar_h))),
                        Corners::all(px(bar_h * 0.5)),
                        track,
                        Edges::default(),
                        hsla(0.0, 0.0, 0.0, 0.0),
                        BorderStyle::Solid,
                    ));

                    let seg_fill_ratio = if i < done {
                        1.0
                    } else {
                        (frac_progress - i as f32).clamp(0.0, 1.0)
                    };
                    if seg_fill_ratio > 0.02 {
                        let fw = (sw * seg_fill_ratio).clamp(bar_h.min(sw), sw);
                        window.paint_quad(quad(
                            Bounds::new(point(px(sx), px(bar_y)), size(px(fw), px(bar_h))),
                            Corners::all(px(bar_h * 0.5)),
                            fill,
                            Edges::default(),
                            hsla(0.0, 0.0, 0.0, 0.0),
                            BorderStyle::Solid,
                        ));
                    }
                }

                // 2. Puntos de hito (`segs + 1` nodos: inicio + cada hito)
                for i in 0..=segs {
                    let dx = x0 + pad_x + i as f32 * step;
                    let reached = i <= done || (i as f32) <= frac_progress + 0.05;
                    let is_current = !reached && i == done + 1 && clamped_pct < 99.5;
                    if is_current {
                        let hr = dot_r + 3.0;
                        window.paint_quad(quad(
                            Bounds::new(point(px(dx - hr), px(cy - hr)), size(px(hr * 2.0), px(hr * 2.0))),
                            Corners::all(px(hr)),
                            halo,
                            Edges::default(),
                            hsla(0.0, 0.0, 0.0, 0.0),
                            BorderStyle::Solid,
                        ));
                    }
                    let dot_bg = if reached {
                        fill
                    } else if is_current {
                        surface
                    } else {
                        track
                    };
                    let dot_border = if reached {
                        surface
                    } else if is_current {
                        fill
                    } else {
                        border
                    };
                    window.paint_quad(quad(
                        Bounds::new(
                            point(px(dx - dot_r), px(cy - dot_r)),
                            size(px(dot_r * 2.0), px(dot_r * 2.0)),
                        ),
                        Corners::all(px(dot_r)),
                        dot_bg,
                        Edges::all(px(1.5)),
                        dot_border,
                        BorderStyle::Solid,
                    ));
                }
            },
        )
        .size_full(),
    )
}

/// Tarjeta `Stat` compacta de 4 columnas (`src/ui/kit/parts.jsx:Stat`) para fichas de Clientes/Documentos.
pub fn stat_card(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    tone: Option<Tone>,
    p: Palette,
) -> Div {
    let val_c = tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);
    div()
        .w_full()
        .rounded(px(20.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().text_xs().text_color(p.muted).child(label.into()))
        .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).text_color(val_c).child(value.into()))
        .child(div().text_xs().text_color(p.muted).child(sub.into()))
}

/// Columna `Kanban` HeroUI Pro interactiva con meta de importe (`$X`) y soporte de Drag & Drop.
pub fn kanban_column_pro(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    count: usize,
    meta: Option<SharedString>,
    tone: Tone,
    cards: Vec<AnyElement>,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_w(px(220.0))
        .min_h(px(320.0))
        .rounded(px(22.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .px(px(6.0))
                .py(px(3.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded_full()
                                .bg(p.tone_solid(tone)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.fg)
                                .child(title.into()),
                        )
                        .child(soft_chip(count.to_string(), Tone::Default, p)),
                )
                .children(meta.map(|m| div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(m))),
        )
        .children(cards)
}

/// Columna `Kanban` HeroUI Pro (`src/ui/pro/Kanban.jsx`).
pub fn kanban_column(
    title: impl Into<SharedString>,
    count: usize,
    tone: Tone,
    cards: Vec<AnyElement>,
    p: Palette,
) -> Div {
    div()
        .flex_1()
        .min_w(px(210.0))
        .rounded(px(22.0))
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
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
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded_full()
                                .bg(p.tone_solid(tone)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.fg)
                                .child(title.into()),
                        ),
                )
                .child(soft_chip(count.to_string(), Tone::Default, p)),
        )
        .children(cards)
}

/// Tarjeta dentro de una columna `Kanban`.
pub fn kanban_card(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(16.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
}

/// `EmptyState` exacto de `src/ui/kit/parts.jsx` usando icono SVG `@gravity-ui/icons` (CERO emojis!).
pub fn empty_state(
    ico: IconName,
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
        .border_color(p.border)
        .py(px(36.0))
        .px(px(24.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(44.0))
                .h(px(44.0))
                .rounded_full()
                .bg(p.surface_secondary)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(ico, 20.0, p.muted)),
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
                .max_w(px(440.0))
                .text_center()
                .text_sm()
                .text_color(p.muted)
                .child(text.into()),
        );
    if let Some(act) = action {
        box_el = box_el.child(div().pt(px(6.0)).child(act));
    }
    box_el
}

/// `Toast` flotante animado HeroUI con icono SVG vectorial semántico (CERO emojis!).
pub fn toast_banner(
    seq: u64,
    msg: impl Into<SharedString>,
    tone: Tone,
    p: Palette,
) -> impl IntoElement {
    let ico = match tone {
        Tone::Success => IconName::CircleCheck,
        Tone::Warning => IconName::TriangleExclamation,
        Tone::Danger => IconName::CircleExclamation,
        _ => IconName::CircleInfo,
    };
    let fg = p.tone_fg(tone);
    let badge_bg = p.tone_soft_bg(tone);
    let card = div()
        .rounded(px(18.0))
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .px(px(14.0))
        .py(px(10.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(24.0))
                .h(px(24.0))
                .rounded_full()
                .bg(badge_bg)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(ico, 14.0, fg)),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(msg.into()),
        );
    animate_toast_enter(ElementId::Name(format!("toast-{seq}").into()), card)
}

/// Compatibilidad simple de píldora sin registro (para usos estáticos puntuales).
pub fn segment_pill_static(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let fg = if active { p.segment_fg } else { p.muted };
    let mut el = div()
        .id(id)
        .h(px(32.0))
        .px(px(14.0))
        .rounded_full()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_color(fg);
    if active {
        el = el.bg(p.segment).shadow(p.segment_shadow());
    } else {
        el = el
            .bg(hsla(0.0, 0.0, 0.0, 0.0))
            .hover(move |s| s.text_color(p.fg));
    }
    if let Some(i) = ico {
        el = el.child(icon(i, 15.0, fg));
    }
    el.child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trend_chip_formatting_and_tones_match_heroui_pro() {
        let (t1, tone1, ico1) = format_trend(0.184, true);
        assert_eq!(t1, "+18.4 %");
        assert_eq!(tone1, Tone::Success);
        assert_eq!(ico1, IconName::ArrowUp);

        let (t2, tone2, ico2) = format_trend(0.12, false);
        assert_eq!(t2, "+12.0 %");
        assert_eq!(tone2, Tone::Danger);
        assert_eq!(ico2, IconName::ArrowUp);

        let (t3, tone3, ico3) = format_trend(0.0, true);
        assert_eq!(t3, "0.0 %");
        assert_eq!(tone3, Tone::Default);
        assert_eq!(ico3, IconName::Minus);
    }

    #[test]
    fn status_labels_cover_all_negocio_states() {
        assert_eq!(status_label_tone("paid"), ("Cobrada", Tone::Success));
        assert_eq!(status_label_tone("overdue"), ("Vencida", Tone::Danger));
        assert_eq!(status_label_tone("partial"), ("Parcial", Tone::Warning));
        assert_eq!(status_label_tone("proposal"), ("Propuesta", Tone::Accent));
    }
}
