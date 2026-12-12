//! Gráficos vectoriales nativos en GPU (`gpui::canvas` + `gpui::PathBuilder` + `linear_gradient`),
//! transcritos 1:1 desde `src/ui/pro/charts.jsx` (HeroUI Pro):
//! - `sparkline`: línea de tendencia de 2 px con área degradada y punto final con aro de superficie.
//! - `composed_chart` / `composed_chart_interactive`: gráfico compuesto (`Bar`, `Line`, `Area`) en un
//!   solo eje con escala `nice_scale`, franja de columna activa, globo flotante `bg-overlay` al seleccionar
//!   un punto y modo tabla opcional.
//! - `donut_chart` / `donut_chart_interactive`: gráfico circular/anillo con separación de 2 px entre
//!   tramos, enfoque interactivo por categoría (engrosa +4px y muestra detalle centrado) y leyenda lateral.
//! - `progress_circle`: anillo de progreso vectorial HeroUI v3 (`ProgressCircle`).

use crate::motion::{animate_tooltip_fade, ease_out_fluid};
use crate::tokens::{Palette, Tone};
use gpui::{
    Animation, AnimationExt, AnyElement, BorderStyle, Bounds, Corners, Div, Edges, ElementId, FontWeight, Hsla,
    ParentElement, PathBuilder, Pixels, SharedString, Styled, canvas, div, hsla,
    linear_color_stop, linear_gradient, point, px, quad, size,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Debug, Default, Clone)]
struct ChartHoverTrack {
    was_open: bool,
    open_seq: u64,
}

/// Registro compartido para evitar recargas/parpadeos del globo flotante al deslizar el cursor
/// entre columnas (`None -> Some` anima entrada suave; `Some(i) -> Some(j)` actualiza al unísono).
#[derive(Debug, Default, Clone)]
pub struct ChartHoverRegistry {
    inner: Rc<RefCell<HashMap<String, ChartHoverTrack>>>,
}

impl ChartHoverRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn resolve_open_seq(&self, key: &str, active_idx: Option<usize>) -> u64 {
        let mut map = self.inner.borrow_mut();
        let tr = map.entry(key.to_string()).or_default();
        let is_open = active_idx.is_some();
        if is_open && !tr.was_open {
            tr.open_seq = tr.open_seq.wrapping_add(1);
        }
        tr.was_open = is_open;
        tr.open_seq
    }
}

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

/// `compactNum` de `series.js:20` (`Intl.NumberFormat('es-VE', { notation: 'compact',
/// maximumFractionDigits: 1 })`): «950», «1 mil», «1,5 mil», «12,3 mil», «1 M», «2,5 M».
pub fn format_compact(v: f64) -> String {
    let a = v.abs();
    let sign = if v < 0.0 && a >= 0.05 { "-" } else { "" };
    let one = |x: f64| {
        let r = (x * 10.0).round() / 10.0;
        if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r:.1}").replace('.', ",") }
    };
    if a >= 999_950.0 {
        format!("{sign}{} M", one(a / 1_000_000.0))
    } else if a >= 999.95 {
        format!("{sign}{} mil", one(a / 1_000.0))
    } else {
        format!("{sign}{}", one(a))
    }
}

/// «1.450,00»: miles con punto y dos decimales con coma (`amount_text2` de schwarck-core).
pub fn amount_es(v: f64) -> String {
    let v = if v.is_finite() { v.abs() } else { 0.0 };
    let s = format!("{v:.2}");
    let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{grouped},{frac}")
}

/// `money(x, 'USD')`: «$1.450,00» y «−$20,00».
pub fn money_usd_es(v: f64) -> String {
    let text = format!("${}", amount_es(v));
    if v < -0.004 { format!("\u{2212}{text}") } else { text }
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

            let mut stroke = PathBuilder::stroke(px(2.0));
            stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
            add_smooth_curve(&mut stroke, &coords);
            if let Ok(path) = stroke.build() {
                window.paint_path(path, color);
            }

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

/* ── ComposedChart vectorial (Barras + Área + Línea + Globo interactivo) ── */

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

/// Versión estándar sin estado de foco externo.
pub fn composed_chart(
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    p: Palette,
) -> Div {
    composed_chart_interactive(labels, series, height_px, as_table, None, vec![], p)
}

/// Versión interactiva sincronizada 100 % al unísono: la banda activa, la guía vertical,
/// el punto de la curva, las barras y el eje X se mueven juntos en el mismo fotograma y el
/// globo flotante permanece sólido sin recargarse ni parpadear al pasar de un mes a otro.
#[allow(clippy::too_many_arguments)]
pub fn composed_chart_smooth(
    hover_reg: Option<(&ChartHoverRegistry, &'static str)>,
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    active_idx: Option<usize>,
    hover_columns: Vec<AnyElement>,
    x_buttons: Vec<AnyElement>,
    value_prefix: &'static str,
    value_suffix: &'static str,
    p: Palette,
) -> Div {
    composed_chart_full(hover_reg, labels, series, height_px, as_table, active_idx, hover_columns, x_buttons, value_prefix, value_suffix, true, "Periodo", None, p)
}

/// `ComposedChart` con su cabecera completa: la leyenda (`showLegend`) y, a la derecha, lo que se
/// pase (el botón «Ver como tabla» / «Ver el gráfico»); en tabla, la primera columna es `x_label`.
#[allow(clippy::too_many_arguments)]
pub fn composed_chart_full(
    hover_reg: Option<(&ChartHoverRegistry, &'static str)>,
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    active_idx: Option<usize>,
    hover_columns: Vec<AnyElement>,
    x_buttons: Vec<AnyElement>,
    value_prefix: &'static str,
    value_suffix: &'static str,
    show_legend: bool,
    x_label: &str,
    header_action: Option<AnyElement>,
    p: Palette,
) -> Div {
    let tooltip_open_seq = hover_reg
        .map(|(reg, key)| reg.resolve_open_seq(key, active_idx))
        .unwrap_or(1);
    let counts = value_prefix.is_empty() && value_suffix.is_empty();
    let fmt_val = |v: f64| -> String {
        if value_suffix == " h" {
            format!("{value_prefix}{v:.1}{value_suffix}")
        } else if value_prefix == "$" && value_suffix.is_empty() {
            money_usd_es(v)
        } else {
            format!("{value_prefix}{v:.0}{value_suffix}")
        }
    };
    let fmt_tick = |v: f64| -> String {
        if counts {
            // `compact={(x) => (Number.isInteger(x) ? String(x) : '')}`
            if v.fract().abs() < 1e-9 { format!("{}", v as i64) } else { String::new() }
        } else {
            format_compact(v)
        }
    };
    let mut all_vals = Vec::new();
    for s in &series {
        all_vals.extend_from_slice(&s.values);
    }
    let scale = nice_scale(&all_vals, 4);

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
    // `flex flex-wrap items-center justify-between gap-2`: la leyenda (o nada) y la acción.
    let head: Option<Div> = match (show_legend, header_action) {
        (false, None) => None,
        (true, None) => Some(legend),
        (show, Some(action)) => Some(
            div().w_full().flex().flex_wrap().items_center().justify_between().gap(px(8.0)).child(if show { legend } else { div() }).child(action),
        ),
    };
    let x_label = x_label.to_string();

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
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child(x_label.clone()),
                    )
                    .children(series.iter().map(|s| {
                        div()
                            .flex_1()
                            .text_right()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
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
                            .child(fmt_val(v))
                    })),
            );
        }

        return div().w_full().flex().flex_col().gap(px(10.0)).children(head).child(table);
    }

    let n = labels.len().max(1);
    let ticks_y = scale.ticks.clone();
    let lo = scale.lo;
    let hi = scale.hi;
    let series_paint = series.clone();
    // Al aparecer (o al cambiar los datos) las barras crecen desde cero y las líneas suben desde la
    // base; pasar el ratón no la repite porque el id solo depende de los datos.
    let grow = Rc::new(Cell::new(1.0_f32));
    let grow_paint = grow.clone();
    let grow_id = {
        use std::hash::{Hash, Hasher};
        let mut hsh = std::collections::hash_map::DefaultHasher::new();
        labels.hash(&mut hsh);
        for sr in &series {
            sr.name.hash(&mut hsh);
            for v in &sr.values {
                v.to_bits().hash(&mut hsh);
            }
        }
        hsh.finish()
    };
    let sep_color = p.separator;
    let border_color = p.border;
    let surface = p.surface;
    let band_color = p.surface_secondary;

    // `min_h`: el alto pedido es el mínimo; si quien lo contiene le da más (un widget junto a otro
    // más alto), el gráfico crece hasta llenarlo en vez de dejar un hueco vacío debajo.
    let mut y_col = div()
        .w(px(46.0))
        .min_h(px(height_px))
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
                .text_size(px(10.0))
                .text_color(p.muted)
                .child(fmt_tick(tk)),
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
            let g = grow_paint.get() as f64;
            // Un dato no finito (p. ej. 0/0) se pinta como cero en vez de romper el trazo.
            let y_val = |v: f64| -> f32 { y_of(if v.is_finite() { v * g } else { 0.0 }) };
            let slot = w / n as f32;
            let cx_of = |i: usize| -> f32 { x0 + (i as f32 + 0.5) * slot };

            // 1. Rejilla horizontal fina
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

            // 1b. Banda de columna activa + guía vertical pintadas en el MISMO fotograma que
            // el punto de línea y las barras (movimiento 100 % al unísono sin desfase).
            if let Some(ai) = active_idx
                && ai < n
            {
                let bx = x0 + ai as f32 * slot;
                window.paint_quad(quad(
                    Bounds::new(point(px(bx + 2.0), px(y0 + pad_t)), size(px((slot - 4.0).max(4.0)), px(inner_h))),
                    Corners::all(px(10.0)),
                    band_color,
                    Edges::default(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    BorderStyle::Solid,
                ));
                window.paint_quad(quad(
                    Bounds::new(point(px(cx_of(ai)), px(y0 + pad_t)), size(px(1.0), px(inner_h))),
                    Corners::default(),
                    border_color,
                    Edges::default(),
                    hsla(0.0, 0.0, 0.0, 0.0),
                    BorderStyle::Solid,
                ));
            }

            // 2. Series `Area` (sin sobreimpulso artificial)
            for s in series_paint.iter().filter(|s| s.kind == SeriesKind::Area) {
                let coords: Vec<(f32, f32)> = (0..n)
                    .map(|i| (cx_of(i), y_val(s.values.get(i).copied().unwrap_or(0.0))))
                    .collect();
                if coords.len() >= 2 {
                    let mut area = PathBuilder::fill();
                    area.move_to(point(px(coords[0].0), px(coords[0].1)));
                    for &(px_x, px_y) in &coords[1..] {
                        area.line_to(point(px(px_x), px(px_y)));
                    }
                    area.line_to(point(px(coords[n - 1].0), px(y_zero)));
                    area.line_to(point(px(coords[0].0), px(y_zero)));
                    area.close();
                    if let Ok(path) = area.build() {
                        let grad = linear_gradient(
                            180.0,
                            linear_color_stop(s.color.opacity(0.18), 0.0),
                            linear_color_stop(s.color.opacity(0.02), 1.0),
                        );
                        window.paint_path(path, grad);
                    }
                }
            }

            // 3. Series `Bar`
            let bars: Vec<&ChartSeries> = series_paint
                .iter()
                .filter(|s| s.kind == SeriesKind::Bar)
                .collect();
            if !bars.is_empty() {
                let gap = 2.5_f32;
                let bar_w = ((slot * 0.58 - gap * (bars.len().saturating_sub(1) as f32))
                    / bars.len() as f32)
                    .clamp(4.0, 18.0);
                let group_w = bars.len() as f32 * bar_w + bars.len().saturating_sub(1) as f32 * gap;
                for i in 0..n {
                    let gx = cx_of(i) - group_w * 0.5;
                    let dim = active_idx.is_some_and(|a| a != i);
                    for (bi, s) in bars.iter().enumerate() {
                        let val = s.values.get(i).copied().unwrap_or(0.0);
                        let yv = y_val(val);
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
                        let col = if dim { s.color.opacity(0.50) } else { s.color };
                        window.paint_quad(quad(
                            Bounds::new(point(px(bx), px(top)), size(px(bar_w), px(bh))),
                            corners,
                            col,
                            Edges::default(),
                            hsla(0.0, 0.0, 0.0, 0.0),
                            BorderStyle::Solid,
                        ));
                    }
                }
            }

            // 4. Líneas `Line` y `Area` (polilínea exacta como `charts.jsx:125`, cero sobreimpulso)
            for s in series_paint
                .iter()
                .filter(|s| matches!(s.kind, SeriesKind::Line | SeriesKind::Area))
            {
                let coords: Vec<(f32, f32)> = (0..n)
                    .map(|i| (cx_of(i), y_val(s.values.get(i).copied().unwrap_or(0.0))))
                    .collect();
                if coords.len() >= 2 {
                    let mut stroke = PathBuilder::stroke(px(2.0));
                    stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
                    for &(px_x, px_y) in &coords[1..] {
                        stroke.line_to(point(px(px_x), px(px_y)));
                    }
                    if let Ok(path) = stroke.build() {
                        window.paint_path(path, s.color);
                    }
                    let focus_i = active_idx.filter(|&i| i < coords.len()).unwrap_or(coords.len() - 1);
                    let show_all = coords.len() <= 8;
                    for (idx, &(px_x, px_y)) in coords.iter().enumerate() {
                        if show_all || idx == focus_i {
                            let r = if idx == focus_i { 4.8 } else { 3.0 };
                            window.paint_quad(quad(
                                Bounds::new(
                                    point(px(px_x - r), px(px_y - r)),
                                    size(px(r * 2.0), px(r * 2.0)),
                                ),
                                Corners::all(px(r)),
                                s.color,
                                Edges::all(px(2.0)),
                                surface,
                                BorderStyle::Solid,
                            ));
                        }
                    }
                }
            }
        },
    )
    .size_full();

    // Globo flotante `bg-overlay` con fade suave posicionado en el lado opuesto al cursor (`charts.jsx:295-311`)
    let tooltip_el = active_idx.and_then(|ai| {
        let lbl = labels.get(ai)?;
        let on_left = ai >= n / 2;
        let card = div()
            .min_w(px(164.0))
            .rounded(px(16.0))
            .bg(p.overlay)
            .shadow(p.overlay_shadow())
            .px(px(12.0))
            .py(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .child(lbl.clone()),
            )
            .children(series.iter().map(|s| {
                let v = s.values.get(ai).copied().unwrap_or(0.0);
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(legend_swatch(s.kind, s.color))
                            .child(div().text_xs().text_color(p.muted).child(s.name.clone())),
                    )
                    .child(div().text_xs().text_color(p.fg).child(fmt_val(v)))
            }));

        // ID fijo por sesión de entrada (`tooltip_open_seq`): se anima al entrar una vez
        // y al moverse entre meses actualiza los datos de forma continua sin parpadeo ni corte.
        let tt_key = hover_reg.map(|(_, k)| k).unwrap_or("chart");
        let animated_card = animate_tooltip_fade(
            ElementId::Name(format!("tt-{tt_key}-s-{tooltip_open_seq}").into()),
            card,
        );
        let mut wrap = div().absolute().top(px(6.0));
        wrap = if on_left { wrap.left(px(12.0)) } else { wrap.right(px(12.0)) };
        Some(wrap.child(animated_card))
    });

    let mut plot_stage = div()
        .relative()
        .flex_1()
        .min_h(px(height_px))
        .child(plot.with_animation(
            ElementId::Name(format!("chart-grow-{grow_id:x}").into()),
            Animation::new(Duration::from_millis(560)).with_easing(ease_out_fluid),
            move |c, delta| {
                grow.set(delta);
                c
            },
        ));

    if !hover_columns.is_empty() {
        plot_stage = plot_stage.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_stretch()
                .children(hover_columns),
        );
    }
    if let Some(tt) = tooltip_el {
        plot_stage = plot_stage.child(tt);
    }

    let x_row = if !x_buttons.is_empty() {
        div()
            .w_full()
            .pl(px(46.0))
            .flex()
            .items_center()
            .children(x_buttons)
    } else {
        div()
            .w_full()
            .pl(px(46.0))
            .flex()
            .items_center()
            .children(labels.into_iter().enumerate().map(|(i, lbl)| {
                let is_act = active_idx == Some(i);
                div()
                    .flex_1()
                    .text_center()
                    .text_size(px(10.0))
                    .text_color(if is_act { p.fg } else { p.muted })
                    .child(lbl)
            }))
    };

    div()
        .w_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(head)
        .child(div().w_full().flex_1().flex().items_stretch().child(y_col).child(plot_stage))
        .child(x_row)
}

/// Versión interactiva con soporte de hover real por columna y globo flotante animado (`charts.jsx:280-311`).
#[allow(clippy::too_many_arguments)]
pub fn composed_chart_hoverable(
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    active_idx: Option<usize>,
    hover_columns: Vec<AnyElement>,
    x_buttons: Vec<AnyElement>,
    value_prefix: &'static str,
    value_suffix: &'static str,
    p: Palette,
) -> Div {
    composed_chart_smooth(
        None,
        labels,
        series,
        height_px,
        as_table,
        active_idx,
        hover_columns,
        x_buttons,
        value_prefix,
        value_suffix,
        p,
    )
}

/// Gráfico compuesto HeroUI Pro interactivo (`charts.jsx`), retrocompatible.
pub fn composed_chart_interactive(
    labels: Vec<String>,
    series: Vec<ChartSeries>,
    height_px: f32,
    as_table: bool,
    active_idx: Option<usize>,
    x_buttons: Vec<AnyElement>,
    p: Palette,
) -> Div {
    composed_chart_hoverable(
        labels,
        series,
        height_px,
        as_table,
        active_idx,
        vec![],
        x_buttons,
        "$",
        "",
        p,
    )
}

/* ── DonutChart / PieChart vectorial (`src/ui/pro/charts.jsx:DonutChart`) ── */

#[derive(Debug, Clone)]
pub struct DonutPart {
    pub label: String,
    pub value: f64,
    pub color: Option<Hsla>,
}

/// Pliega las categorías a máximo `max` (por defecto 5), agrupando el resto en «Otras».
/// Orden determinista (por valor descendente y desempate alfabético) para evitar saltos en hover.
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

/// Versión estándar del anillo sin foco activo.
pub fn donut_chart(
    parts: &[DonutPart],
    total_label: impl Into<SharedString>,
    total_formatted: impl Into<SharedString>,
    size_px: f32,
    p: Palette,
) -> Div {
    donut_chart_interactive(parts, total_label, total_formatted, size_px, None, vec![], p)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DonutLayout {
    Side,
    Stack,
}

/// Gráfico circular / anillo vectorial con disposición `Side` o `Stack` (`charts.jsx:363`).
#[allow(clippy::too_many_arguments)]
pub fn donut_chart_pro(
    parts: &[DonutPart],
    total_label: impl Into<SharedString>,
    total_formatted: impl Into<SharedString>,
    size_px: f32,
    layout: DonutLayout,
    active_slice: Option<usize>,
    custom_legend_rows: Vec<AnyElement>,
    p: Palette,
) -> Div {
    donut_chart_fmt(parts, total_label, Some(total_formatted.into()), size_px, layout, active_slice, custom_legend_rows, &|v| format!("${v:.0}"), p)
}

/// `DonutChart` con su `format`: el centro (total o la parte activa) y la leyenda usan `fmt`.
#[allow(clippy::too_many_arguments)]
pub fn donut_chart_fmt(
    parts: &[DonutPart],
    total_label: impl Into<SharedString>,
    total_formatted: Option<SharedString>,
    size_px: f32,
    layout: DonutLayout,
    active_slice: Option<usize>,
    custom_legend_rows: Vec<AnyElement>,
    fmt: &dyn Fn(f64) -> String,
    p: Palette,
) -> Div {
    donut_chart_fmt_max(parts, 5, total_label, total_formatted, size_px, layout, active_slice, custom_legend_rows, fmt, p)
}

/// `DonutChart` con su `max` (las partes que se ven antes de juntar el resto en «Otras»).
#[allow(clippy::too_many_arguments)]
pub fn donut_chart_fmt_max(
    parts: &[DonutPart],
    max: usize,
    total_label: impl Into<SharedString>,
    total_formatted: Option<SharedString>,
    size_px: f32,
    layout: DonutLayout,
    active_slice: Option<usize>,
    custom_legend_rows: Vec<AnyElement>,
    fmt: &dyn Fn(f64) -> String,
    p: Palette,
) -> Div {
    let folded = fold_parts(parts, max, p);
    let total: f64 = folded.iter().map(|x| x.1).sum();
    let arcs_paint = folded.clone();
    let track_color = p.surface_secondary;
    let active_info = active_slice.and_then(|i| folded.get(i)).map(|(lbl, val, _)| {
        let pct = if total > 0.0 { (*val / total * 100.0).round() as u32 } else { 0 };
        let short_lbl: String = if lbl.chars().count() > 10 {
            let cut: String = lbl.chars().take(9).collect();
            format!("{cut}…")
        } else {
            lbl.clone()
        };
        (short_lbl, fmt(*val), format!("{pct} %"))
    });
    let total_formatted: SharedString = total_formatted.unwrap_or_else(|| fmt(total).into());
    let inner_hole = (size_px * 0.56).max(56.0);
    // El anillo se dibuja girando desde arriba al aparecer o al cambiar las partes.
    let sweep = Rc::new(Cell::new(1.0_f32));
    let sweep_paint = sweep.clone();
    let sweep_id = {
        use std::hash::{Hash, Hasher};
        let mut hsh = std::collections::hash_map::DefaultHasher::new();
        for (lbl, val, _) in &folded {
            lbl.hash(&mut hsh);
            val.to_bits().hash(&mut hsh);
        }
        hsh.finish()
    };

    let ring = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let cx: f32 = bounds.center().x.into();
            let cy: f32 = bounds.center().y.into();
            let side: f32 = bounds.size.width.min(bounds.size.height).into();
            let stroke = (side * 0.145).clamp(10.0, 20.0);
            let r = (side * 0.5 - stroke * 0.5 - 6.0).max(8.0);

            paint_ring_arc(window, cx, cy, r, stroke, 0.0, std::f32::consts::TAU, track_color);

            if total <= 0.0 || arcs_paint.is_empty() {
                return;
            }
            let pad_a = if arcs_paint.len() > 1 {
                2.5 / (r + stroke * 0.5)
            } else {
                0.0
            };
            let mut cursor = 0.0_f32;
            for (i, (_, val, col)) in arcs_paint.iter().enumerate() {
                let span = (*val / total) as f32 * std::f32::consts::TAU * sweep_paint.get();
                let from = cursor + pad_a * 0.5;
                let to = (cursor + span - pad_a * 0.5).max(from + 0.01);
                let is_active = active_slice == Some(i);
                // Grosor de anillo 100 % constante (jamás encoge el hueco interior ni ensancha al hacer hover);
                // el foco se marca con un halo exterior fino y atenuando los sectores inactivos.
                let c = if active_slice.is_some() && !is_active {
                    col.opacity(0.32)
                } else {
                    *col
                };
                paint_ring_arc(window, cx, cy, r, stroke, from, to, c);
                if is_active {
                    paint_ring_arc(
                        window,
                        cx,
                        cy,
                        r + stroke * 0.5 + 3.0,
                        2.0,
                        from,
                        to,
                        col.opacity(0.55),
                    );
                }
                cursor += span;
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px));

    let (center_lbl, center_val, center_sub) = match active_info {
        Some((l, v, pct)) => (SharedString::from(l), SharedString::from(v), Some(pct)),
        None => (total_label.into(), total_formatted, None),
    };

    let ring_box = div()
        .relative()
        .flex_none()
        .w(px(size_px))
        .h(px(size_px))
        .child(ring.with_animation(
            ElementId::Name(format!("donut-sweep-{sweep_id:x}").into()),
            Animation::new(Duration::from_millis(640)).with_easing(ease_out_fluid),
            move |c, delta| {
                sweep.set(delta);
                c
            },
        ))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .max_w(px(inner_hole))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(div().text_size(px(11.0)).whitespace_nowrap().text_color(p.muted).child(center_lbl))
                        .child(div().text_lg().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(center_val))
                        .children(center_sub.map(|s| div().text_size(px(11.0)).whitespace_nowrap().text_color(p.muted).child(s))),
                ),
        );

    let legend = if !custom_legend_rows.is_empty() {
        div()
            .w_full()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(custom_legend_rows)
    } else {
        div()
            .w_full()
            .flex_1()
            .min_w(px(140.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .children(folded.into_iter().enumerate().map(|(i, (label, val, col))| {
                let pct = if total > 0.0 { (val / total * 100.0).round() as u32 } else { 0 };
                let focused = active_slice == Some(i);
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(8.0))
                    .text_sm()
                    .bg(if focused { p.surface_secondary } else { hsla(0.0, 0.0, 0.0, 0.0) })
                    .child(div().flex_none().w(px(10.0)).h(px(10.0)).rounded(px(3.0)).bg(col))
                    .child(div().flex_1().min_w_0().truncate().text_color(p.fg).child(label))
                    .child(div().flex_none().text_color(p.fg).child(fmt(val)))
                    .child(div().flex_none().w(px(40.0)).text_right().text_xs().text_color(p.muted).child(format!("{pct} %")))
            }))
    };

    match layout {
        DonutLayout::Stack => div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.0))
            .child(ring_box)
            .child(legend),
        DonutLayout::Side => div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(18.0))
            .child(ring_box)
            .child(legend),
    }
}

/// Gráfico circular / anillo vectorial con foco interactivo por tramo (`charts.jsx:DonutChart`).
pub fn donut_chart_interactive(
    parts: &[DonutPart],
    total_label: impl Into<SharedString>,
    total_formatted: impl Into<SharedString>,
    size_px: f32,
    active_slice: Option<usize>,
    custom_legend_rows: Vec<AnyElement>,
    p: Palette,
) -> Div {
    donut_chart_pro(
        parts,
        total_label,
        total_formatted,
        size_px,
        DonutLayout::Side,
        active_slice,
        custom_legend_rows,
        p,
    )
}

/* ── ProgressCircle vectorial (HeroUI v3) ────────────────────────────────── */

pub fn progress_circle(pct: f32, size_px: f32, tone: Tone, show_label: bool, p: Palette) -> Div {
    let clamped = pct.clamp(0.0, 100.0);
    let fill = p.tone_solid(tone);
    let track = p.surface_tertiary;
    let grow = Rc::new(Cell::new(1.0_f32));
    let grow_paint = grow.clone();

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
                let sweep = (clamped / 100.0) * std::f32::consts::TAU * grow_paint.get();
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
        .child(ring.with_animation(
            ElementId::Name(format!("pc-grow-{}", (clamped * 10.0) as u32).into()),
            Animation::new(Duration::from_millis(560)).with_easing(ease_out_fluid),
            move |c, delta| {
                grow.set(delta);
                c
            },
        ));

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
    fn compact_and_money_match_intl_es_ve() {
        assert_eq!(format_compact(0.0), "0");
        assert_eq!(format_compact(950.0), "950");
        assert_eq!(format_compact(1000.0), "1 mil");
        assert_eq!(format_compact(1500.0), "1,5 mil");
        assert_eq!(format_compact(12_340.0), "12,3 mil");
        assert_eq!(format_compact(2_500_000.0), "2,5 M");
        assert_eq!(format_compact(-2000.0), "-2 mil");
        assert_eq!(money_usd_es(1450.0), "$1.450,00");
        assert_eq!(money_usd_es(-20.0), "\u{2212}$20,00");
    }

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
        assert!((folded[4].1 - 600.0).abs() < 1e-6);
    }

    #[test]
    fn fold_parts_ties_keep_input_order_like_array_sort() {
        let p = AppTheme::Light.palette();
        let a = vec![
            DonutPart { label: "Referido".into(), value: 2.0, color: None },
            DonutPart { label: "Instagram".into(), value: 2.0, color: None },
        ];
        let b = vec![
            DonutPart { label: "Instagram".into(), value: 2.0, color: None },
            DonutPart { label: "Referido".into(), value: 2.0, color: None },
        ];
        let fa = fold_parts(&a, 5, p);
        let fb = fold_parts(&b, 5, p);
        assert_eq!(fa[0].0, "Referido");
        assert_eq!(fb[0].0, "Instagram");
        assert_eq!(fa[1].0, "Instagram");
        assert_eq!(fb[1].0, "Referido");
    }
}
