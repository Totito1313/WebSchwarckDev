//! Gráficos vectoriales nativos en GPU (`gpui::canvas` + `gpui::PathBuilder` + `linear_gradient`),
//! transcritos 1:1 desde `src/ui/pro/charts.jsx` (HeroUI Pro):
//! - `sparkline`: línea de tendencia de 2 px con área degradada y punto final con aro de superficie.
//! - `composed_chart`: gráfico compuesto de un solo eje con series combinables (`Bar`, `Line`, `Area`),
//!   escala `nice_scale`, rejilla fina, leyenda con muestras exactas y modo tabla opcional.
//! - `donut_chart`: gráfico circular / anillo vectorial con separación de 2 px entre tramos,
//!   cifra total centrada y desglose lateral ordenado (pliega en «Otras» a partir de 5).
//! - `progress_circle`: anillo de progreso vectorial HeroUI v3 (`ProgressCircle`).

use crate::tokens::{Palette, Tone};
use gpui::{
    BorderStyle, Bounds, Corners, Div, Edges, FontWeight, Hsla, ParentElement, PathBuilder,
    Pixels, SharedString, Styled, canvas, div, hsla, linear_color_stop, linear_gradient, point, px,
    quad, size,
};

/* ── Utilidades matemáticas compartidas (`niceScale` & `foldParts`) ──────── */

#[derive(Debug, Clone)]
pub struct NiceScale {
    pub lo: f64,
    pub hi: f64,
    pub ticks: Vec<f64>,
}

fn nice_step(range: f64, count: usize) -> f64 {
    let raw = (range / count.max(1) as f64).max(1e-9);
    let p = 10_f64.powf(raw.log10().floor());
    let n = raw / p;
    let mult = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 2.5 {
        2.5
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    mult * p
}

/// Dominio redondo que siempre incluye el cero, con sus marcas (`charts.jsx:niceScale`).
pub fn nice_scale(values: &[f64], count: usize) -> NiceScale {
    let mut min = 0.0_f64;
    let mut max = 0.0_f64;
    for &v in values {
        if v.is_finite() {
            if v < min {
                min = v;
            }
            if v > max {
                max = v;
            }
        }
    }
    if (max - min).abs() < 1e-9 {
        max = min + 1.0;
    }
    let step = nice_step(max - min, count);
    let lo = (min / step).floor() * step;
    let hi = (max / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut t = lo;
    while t <= hi + step * 0.5 && ticks.len() < 12 {
        ticks.push((t * 1e6).round() / 1e6);
        t += step;
    }
    NiceScale { lo, hi, ticks }
}

pub fn format_compact(v: f64) -> String {
    let a = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if a >= 1_000_000.0 {
        format!("{sign}{:.1} M", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}{:.1} k", a / 1_000.0)
    } else {
        format!("{sign}{:.0}", a)
    }
}

/* ── Sparkline vectorial (línea 2px + área degradada + punto terminal) ───── */

/// Línea de tendencia vectorial exacta de HeroUI Pro (`src/ui/pro/charts.jsx:Sparkline`).
pub fn sparkline(
    values: Vec<f64>,
    color: Hsla,
    width_px: f32,
    height_px: f32,
    p: Palette,
) -> Div {
    let pts = if values.len() > 1 {
        values
    } else {
        let v = values.first().copied().unwrap_or(0.0);
        vec![v, v]
    };

    let surface = p.surface;
    let c = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let x0: f32 = bounds.origin.x.into();
            let y0: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if w < 6.0 || h < 6.0 {
                return;
            }

            let min = pts.iter().copied().fold(f64::INFINITY, f64::min);
            let max = pts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let span = (max - min).max(1e-6);
            let n = pts.len();

            let coords: Vec<(f32, f32)> = pts
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let tx = i as f32 / (n - 1).max(1) as f32;
                    let ty = ((v - min) / span) as f32;
                    let px_x = x0 + 3.0 + tx * (w - 8.0);
                    let px_y = y0 + 4.0 + (1.0 - ty) * (h - 9.0);
                    (px_x, px_y)
                })
                .collect();

            // 1. Velo degradado bajo la curva
            let mut area = PathBuilder::fill();
            area.move_to(point(px(coords[0].0), px(coords[0].1)));
            add_smooth_curve(&mut area, &coords);
            area.line_to(point(px(coords[n - 1].0), px(y0 + h)));
            area.line_to(point(px(coords[0].0), px(y0 + h)));
            area.close();
            if let Ok(path) = area.build() {
                let grad = linear_gradient(
                    180.0,
                    linear_color_stop(color.opacity(0.24), 0.0),
                    linear_color_stop(color.opacity(0.01), 1.0),
                );
                window.paint_path(path, grad);
            }

            // 2. Línea suave de 2 px
            let mut stroke = PathBuilder::stroke(px(2.0));
            stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
            add_smooth_curve(&mut stroke, &coords);
            if let Ok(path) = stroke.build() {
                window.paint_path(path, color);
            }

            // 3. Punto terminal con aro de superficie
            let last = coords[n - 1];
            let r = 4.0;
            window.paint_quad(quad(
                Bounds::new(point(px(last.0 - r), px(last.1 - r)), size(px(r * 2.0), px(r * 2.0))),
                Corners::all(px(r)),
                color,
                Edges::all(px(1.8)),
                surface,
                BorderStyle::Solid,
            ));
        },
    )
    .w(px(width_px))
    .h(px(height_px));

    div().flex_none().w(px(width_px)).h(px(height_px)).child(c)
}

/// Interpola una curva cúbica suave (Catmull-Rom amortiguada) entre los puntos dados.
fn add_smooth_curve(pb: &mut PathBuilder, coords: &[(f32, f32)]) {
    if coords.len() < 2 {
        return;
    }
    if coords.len() == 2 {
        pb.line_to(point(px(coords[1].0), px(coords[1].1)));
        return;
    }
    for i in 0..(coords.len() - 1) {
        let p0 = coords[i.saturating_sub(1)];
        let p1 = coords[i];
        let p2 = coords[i + 1];
        let p3 = coords[(i + 2).min(coords.len() - 1)];

        let c1x = p1.0 + (p2.0 - p0.0) / 6.0;
        let c1y = p1.1 + (p2.1 - p0.1) / 6.0;
        let c2x = p2.0 - (p3.0 - p1.0) / 6.0;
        let c2y = p2.1 - (p3.1 - p1.1) / 6.0;
        pb.cubic_bezier_to(
            point(px(p2.0), px(p2.1)),
            point(px(c1x), px(c1y)),
            point(px(c2x), px(c2y)),
        );
    }
}

/* ── ComposedChart vectorial (Barras + Área + Línea en un solo eje) ──────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesKind {
    Bar,
    Line,
    Area,
}

#[derive(Debug, Clone)]
pub struct ChartSeries {
    pub name: SharedString,
    pub kind: SeriesKind,
    pub color: Hsla,
    pub values: Vec<f64>,
}

fn legend_swatch(kind: SeriesKind, color: Hsla) -> Div {
    match kind {
        SeriesKind::Bar => div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(color),
        SeriesKind::Line => div().w(px(14.0)).h(px(2.5)).rounded_full().bg(color),
        SeriesKind::Area => div()
            .relative()
            .w(px(14.0))
            .h(px(10.0))
            .rounded(px(3.0))
            .overflow_hidden()
            .child(div().size_full().bg(color.opacity(0.22)))
            .child(div().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).h(px(2.0)).bg(color)),
    }
}

/// Gráfico compuesto HeroUI Pro (`Bar` + `Area` + `Line` en un solo eje con rejilla y leyenda).
pub fn composed_chart(
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    p: Palette,
) -> Div {
    let mut all_vals = Vec::new();
    for s in &series {
        all_vals.extend_from_slice(&s.values);
    }
    let scale = nice_scale(&all_vals, 4);

    // Leyenda superior con muestras según tipo (barra / línea / área)
    let legend = div().flex().flex_wrap().items_center().gap(px(16.0)).children(
        series.iter().map(|s| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(legend_swatch(s.kind, s.color))
                .child(div().text_xs().text_color(p.muted).child(s.name.clone()))
        }),
    );

    if as_table {
        let mut table = div()
            .w_full()
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(72.0))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted)
                            .child("Periodo"),
                    )
                    .children(series.iter().map(|s| {
                        div()
                            .flex_1()
                            .text_right()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted)
                            .child(s.name.clone())
                    })),
            );

        for (i, lbl) in labels.iter().enumerate() {
            table = table.child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(72.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.fg)
                            .child(lbl.clone()),
                    )
                    .children(series.iter().map(|s| {
                        let v = s.values.get(i).copied().unwrap_or(0.0);
                        div()
                            .flex_1()
                            .text_right()
                            .text_xs()
                            .text_color(p.fg)
                            .child(format!("${:.0}", v))
                    })),
            );
        }

        return div().w_full().flex().flex_col().gap(px(10.0)).child(legend).child(table);
    }

    let n = labels.len().max(1);
    let ticks_y = scale.ticks.clone();
    let lo = scale.lo;
    let hi = scale.hi;
    let series_paint = series.clone();
    let sep_color = p.separator;
    let border_color = p.border;
    let surface = p.surface;

    // Etiquetas Y a la izquierda (ordenadas de arriba hacia abajo)
    let mut y_col = div()
        .w(px(46.0))
        .h(px(height_px))
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .pr(px(6.0))
        .py(px(4.0));
    for &tk in ticks_y.iter().rev() {
        y_col = y_col.child(
            div()
                .text_right()
                .text_xs()
                .text_color(p.muted)
                .child(format_compact(tk)),
        );
    }

    let plot = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let x0: f32 = bounds.origin.x.into();
            let y0: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if w < 16.0 || h < 16.0 {
                return;
            }

            let pad_t = 10.0_f32;
            let pad_b = 10.0_f32;
            let inner_h = (h - pad_t - pad_b).max(1.0);
            let span = (hi - lo).max(1e-6);
            let y_of = |v: f64| -> f32 { y0 + pad_t + inner_h - (((v - lo) / span) as f32) * inner_h };
            let y_zero = y_of(0.0);
            let slot = w / n as f32;
            let cx_of = |i: usize| -> f32 { x0 + (i as f32 + 0.5) * slot };

            // 1. Rejilla horizontal de un pelo
            for &tk in &ticks_y {
                let yy = y_of(tk);
                let c = if tk.abs() < 1e-6 { border_color } else { sep_color };
                window.paint_quad(quad(
                    Bounds::new(point(px(x0), px(yy)), size(px(w), px(1.0))),
                    Corners::default(),
                    c,
                    Edges::default(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    BorderStyle::Solid,
                ));
            }

            // 2. Series de tipo `Area` (relleno degradado suave bajo curva)
            for s in series_paint.iter().filter(|s| s.kind == SeriesKind::Area) {
                let coords: Vec<(f32, f32)> = (0..n)
                    .map(|i| (cx_of(i), y_of(s.values.get(i).copied().unwrap_or(0.0))))
                    .collect();
                if coords.len() >= 2 {
                    let mut area = PathBuilder::fill();
                    area.move_to(point(px(coords[0].0), px(coords[0].1)));
                    add_smooth_curve(&mut area, &coords);
                    area.line_to(point(px(coords[n - 1].0), px(y_zero)));
                    area.line_to(point(px(coords[0].0), px(y_zero)));
                    area.close();
                    if let Ok(path) = area.build() {
                        let grad = linear_gradient(
                            180.0,
                            linear_color_stop(s.color.opacity(0.20), 0.0),
                            linear_color_stop(s.color.opacity(0.02), 1.0),
                        );
                        window.paint_path(path, grad);
                    }
                }
            }

            // 3. Series de tipo `Bar` (ancho máx 16px, puntas redondeadas)
            let bars: Vec<&ChartSeries> = series_paint
                .iter()
                .filter(|s| s.kind == SeriesKind::Bar)
                .collect();
            if !bars.is_empty() {
                let gap = 2.5_f32;
                let bar_w = ((slot * 0.58 - gap * (bars.len().saturating_sub(1) as f32))
                    / bars.len() as f32)
                    .clamp(4.0, 16.0);
                let group_w = bars.len() as f32 * bar_w + bars.len().saturating_sub(1) as f32 * gap;
                for i in 0..n {
                    let gx = cx_of(i) - group_w * 0.5;
                    for (bi, s) in bars.iter().enumerate() {
                        let val = s.values.get(i).copied().unwrap_or(0.0);
                        let yv = y_of(val);
                        let top = yv.min(y_zero);
                        let bh = (y_zero - yv).abs();
                        if bh < 1.0 {
                            continue;
                        }
                        let bx = gx + bi as f32 * (bar_w + gap);
                        let r = bar_w.min(bh).min(4.0);
                        let corners = if val >= 0.0 {
                            Corners {
                                top_left: px(r),
                                top_right: px(r),
                                bottom_left: px(0.0),
                                bottom_right: px(0.0),
                            }
                        } else {
                            Corners {
                                top_left: px(0.0),
                                top_right: px(0.0),
                                bottom_left: px(r),
                                bottom_right: px(r),
                            }
                        };
                        window.paint_quad(quad(
                            Bounds::new(point(px(bx), px(top)), size(px(bar_w), px(bh))),
                            corners,
                            s.color,
                            Edges::default(),
                            hsla(0.0, 0.0, 0.0, 0.0),
                            BorderStyle::Solid,
                        ));
                    }
                }
            }

            // 4. Trazo suave de 2 px para series `Line` y `Area` + puntos de control
            for s in series_paint
                .iter()
                .filter(|s| matches!(s.kind, SeriesKind::Line | SeriesKind::Area))
            {
                let coords: Vec<(f32, f32)> = (0..n)
                    .map(|i| (cx_of(i), y_of(s.values.get(i).copied().unwrap_or(0.0))))
                    .collect();
                if coords.len() >= 2 {
                    let mut stroke = PathBuilder::stroke(px(2.2));
                    stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
                    add_smooth_curve(&mut stroke, &coords);
                    if let Ok(path) = stroke.build() {
                        window.paint_path(path, s.color);
                    }
                    // Puntos suaves en el último dato (y vértices si son <= 8 periodos)
                    let show_all = coords.len() <= 8;
                    for (idx, &(px_x, px_y)) in coords.iter().enumerate() {
                        if show_all || idx == coords.len() - 1 {
                            let r = if idx == coords.len() - 1 { 4.5 } else { 3.0 };
                            window.paint_quad(quad(
                                Bounds::new(
                                    point(px(px_x - r), px(px_y - r)),
                                    size(px(r * 2.0), px(r * 2.0)),
                                ),
                                Corners::all(px(r)),
                                s.color,
                                Edges::all(px(1.8)),
                                surface,
                                BorderStyle::Solid,
                            ));
                        }
                    }
                }
            }
        },
    )
    .flex_1()
    .h(px(height_px));

    // Etiquetas X debajo del lienzo
    let x_row = div()
        .w_full()
        .pl(px(46.0))
        .flex()
        .items_center()
        .children(labels.into_iter().map(|lbl| {
            div()
                .flex_1()
                .text_center()
                .text_xs()
                .text_color(p.muted)
                .child(lbl)
        }));

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(legend)
        .child(div().w_full().flex().items_stretch().child(y_col).child(plot))
        .child(x_row)
}

/* ── DonutChart / PieChart vectorial (`src/ui/pro/charts.jsx:DonutChart`) ── */

#[derive(Debug, Clone)]
pub struct DonutPart {
    pub label: String,
    pub value: f64,
    pub color: Option<Hsla>,
}

/// Pliega las categorías a máximo `max` (por defecto 5), agrupando el resto en «Otras».
pub fn fold_parts(parts: &[DonutPart], max: usize, p: Palette) -> Vec<(String, f64, Hsla)> {
    let mut sorted: Vec<&DonutPart> = parts.iter().filter(|x| x.value > 0.0).collect();
    sorted.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    if sorted.len() <= max {
        return sorted
            .into_iter()
            .enumerate()
            .map(|(i, x)| (x.label.clone(), x.value, x.color.unwrap_or(p.cat[i % p.cat.len()])))
            .collect();
    }
    let keep = max.saturating_sub(1);
    let mut out: Vec<(String, f64, Hsla)> = sorted
        .iter()
        .take(keep)
        .enumerate()
        .map(|(i, x)| (x.label.clone(), x.value, x.color.unwrap_or(p.cat[i % p.cat.len()])))
        .collect();
    let rest: f64 = sorted.iter().skip(keep).map(|x| x.value).sum();
    if rest > 0.0 {
        out.push(("Otras".to_string(), rest, p.cat_other));
    }
    out
}

/// Pinta un arco circular suave con `PathBuilder::stroke` entre ángulos `a0..a1` (0 rad = arriba).
fn paint_ring_arc(
    window: &mut gpui::Window,
    cx: f32,
    cy: f32,
    radius: f32,
    stroke_w: f32,
    a0: f32,
    a1: f32,
    color: Hsla,
) {
    let span = (a1 - a0).max(0.0);
    if span < 0.004 {
        return;
    }
    let steps = ((span / std::f32::consts::TAU) * 84.0).ceil().max(6.0) as usize;
    let mut pb = PathBuilder::stroke(px(stroke_w));
    for i in 0..=steps {
        let a = a0 + span * (i as f32 / steps as f32);
        let pt = point(px(cx + radius * a.sin()), px(cy - radius * a.cos()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Gráfico circular / anillo vectorial exacto de HeroUI Pro con total centrado y leyenda lateral.
pub fn donut_chart(
    parts: &[DonutPart],
    total_label: impl Into<SharedString>,
    total_formatted: impl Into<SharedString>,
    size_px: f32,
    p: Palette,
) -> Div {
    let folded = fold_parts(parts, 5, p);
    let total: f64 = folded.iter().map(|x| x.1).sum();
    let arcs_paint = folded.clone();
    let track_color = p.surface_secondary;

    let ring = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let cx: f32 = bounds.center().x.into();
            let cy: f32 = bounds.center().y.into();
            let side: f32 = bounds.size.width.min(bounds.size.height).into();
            let stroke = (side * 0.145).clamp(10.0, 24.0);
            let r = (side * 0.5 - stroke * 0.5 - 2.0).max(8.0);

            // Anillo base
            paint_ring_arc(
                window,
                cx,
                cy,
                r,
                stroke,
                0.0,
                std::f32::consts::TAU,
                track_color,
            );

            if total <= 0.0 || arcs_paint.is_empty() {
                return;
            }
            let pad_a = if arcs_paint.len() > 1 {
                2.5 / (r + stroke * 0.5)
            } else {
                0.0
            };
            let mut cursor = 0.0_f32;
            for (_, val, col) in &arcs_paint {
                let span = (*val / total) as f32 * std::f32::consts::TAU;
                let from = cursor + pad_a * 0.5;
                let to = (cursor + span - pad_a * 0.5).max(from + 0.01);
                paint_ring_arc(window, cx, cy, r, stroke, from, to, *col);
                cursor += span;
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px));

    let ring_box = div()
        .relative()
        .flex_none()
        .w(px(size_px))
        .h(px(size_px))
        .child(ring)
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(div().text_xs().text_color(p.muted).child(total_label.into()))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.fg)
                        .child(total_formatted.into()),
                ),
        );

    let legend = div()
        .flex_1()
        .min_w(px(160.0))
        .flex()
        .flex_col()
        .gap(px(7.0))
        .children(folded.into_iter().map(|(label, val, col)| {
            let pct = if total > 0.0 {
                (val / total * 100.0).round() as u32
            } else {
                0
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(6.0))
                .py(px(3.0))
                .rounded(px(8.0))
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(col))
                .child(div().flex_1().text_xs().text_color(p.fg).child(label))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .child(format!("${:.0}", val)),
                )
                .child(
                    div()
                        .w(px(34.0))
                        .text_right()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("{pct}%")),
                )
        }));

    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(20.0))
        .child(ring_box)
        .child(legend)
}

/* ── ProgressCircle vectorial (HeroUI v3) ────────────────────────────────── */

/// Anillo de progreso circular vectorial (`ProgressCircle` HeroUI v3).
pub fn progress_circle(pct: f32, size_px: f32, tone: Tone, show_label: bool, p: Palette) -> Div {
    let clamped = pct.clamp(0.0, 100.0);
    let fill = p.tone_solid(tone);
    let track = p.surface_tertiary;

    let ring = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let cx: f32 = bounds.center().x.into();
            let cy: f32 = bounds.center().y.into();
            let side: f32 = bounds.size.width.min(bounds.size.height).into();
            let stroke = (side * 0.12).clamp(3.0, 6.0);
            let r = (side * 0.5 - stroke * 0.5 - 1.0).max(4.0);
            paint_ring_arc(window, cx, cy, r, stroke, 0.0, std::f32::consts::TAU, track);
            if clamped > 0.5 {
                let sweep = (clamped / 100.0) * std::f32::consts::TAU;
                paint_ring_arc(window, cx, cy, r, stroke, 0.0, sweep, fill);
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px));

    let mut box_el = div()
        .relative()
        .flex_none()
        .w(px(size_px))
        .h(px(size_px))
        .child(ring);

    if show_label {
        box_el = box_el.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(format!("{:.0}%", clamped)),
        );
    }
    box_el
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::AppTheme;

    #[test]
    fn nice_scale_always_includes_zero_and_covers_extrema() {
        let s = nice_scale(&[1200.0, 4800.0, 6350.0], 4);
        assert!(s.lo <= 0.0);
        assert!(s.hi >= 6350.0);
        assert!(s.ticks.len() >= 3);
    }

    #[test]
    fn fold_parts_groups_excess_slices_into_otras() {
        let p = AppTheme::Light.palette();
        let parts: Vec<DonutPart> = (1..=7)
            .map(|i| DonutPart {
                label: format!("Cat {i}"),
                value: (i * 100) as f64,
                color: None,
            })
            .collect();
        let folded = fold_parts(&parts, 5, p);
        assert_eq!(folded.len(), 5);
        assert_eq!(folded[4].0, "Otras");
        assert!((folded[4].1 - 600.0).abs() < 1e-6); // 100 + 200 + 300
    }
}
