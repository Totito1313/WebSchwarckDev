//! Componentes compuestos HeroUI Kit + Pro (`src/ui/kit/parts.jsx`, `src/ui/pro/Widget.jsx`,
//! `src/ui/pro/Kanban.jsx`): cero emojis — todos los iconos provienen de `@gravity-ui/icons` (`IconName`),
//! y `KpiGroup` usa `sparkline` vectorial de línea + degradado + punto final.

use crate::feedback::{Pressable, ripple_color};
use crate::charts::sparkline;
use crate::controls::{ChipVariant, hero_chip};
use crate::icons::{IconName, icon};
use crate::motion::animate_fill;
use crate::{icon_tile, progress_circle};
use crate::tokens::{FIGURE_FONT, Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::{AnimationExt, StatefulInteractiveElement, 
    AnyElement, BorderStyle, Bounds, Corners, Div, Edges, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, SharedString, Stateful, Styled, StyledImage, canvas,
    div, linear_color_stop, linear_gradient, point, px, quad, relative, size,
};
use gpui::prelude::FluentBuilder;

/// Cifra `.sw-figure` (`theme.css`): letra de display, peso 400, `line-height: 1`, al tamaño del
/// `text-xl`/`2xl`/`3xl`/`4xl`/`5xl` de cada sitio (20/24/30/36/48 px).
pub fn sw_figure(value: impl Into<SharedString>, size_px: f32, color: Hsla) -> Div {
    div()
        .font_family(FIGURE_FONT)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(size_px))
        .line_height(px(size_px))
        .text_color(color)
        .whitespace_nowrap()
        .child(value.into())
}

/// `Chip variant="soft"`.
pub fn soft_chip(label: impl Into<SharedString>, tone: Tone, p: Palette) -> Div {
    hero_chip(label, tone, ChipVariant::Soft, None, false, p)
}

/// `StatusChip` de `src/ui/kit/parts.jsx:85-91`: `<Chip size="sm" variant="soft" color>` sin punto.
pub fn status_chip(status: &str, p: Palette) -> Div {
    let (label, tone) = status_label_tone(status);
    hero_chip(label, tone, ChipVariant::Soft, None, false, p)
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
        "partial" | "negotiation" | "review" | "scheduled" | "contacted" | "medium" | "normal" => (
            match status {
                "partial" => "Parcial",
                "negotiation" => "Negociación",
                "review" => "Revisión",
                "scheduled" => "Programada",
                // `PRIO_COLOR` de `Tareas.jsx`: media en `warning` (`normal` es la clave antigua).
                "medium" | "normal" => "Media",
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
        "new" | "todo" | "draft" | "idea" | "paused" | "low" | "planned" => (
            match status {
                "new" => "Nuevo",
                "todo" => "Por hacer",
                "idea" => "Idea",
                "paused" => "En pausa",
                "low" => "Baja",
                // `CAMPAIGN_STATUS.planned` de `negocio-contenido.js`.
                "planned" => "Planificada",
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
    // `Intl.NumberFormat('es-VE', { min/maxFractionDigits: 1 })`: coma decimal.
    let num = format!("{:.1}", value.abs() * 100.0).replace('.', ",");
    (format!("{sign}{num} %"), tone, ico)
}

/// `TrendChip` de `src/ui/pro/Widget.jsx:13-38`: `rounded-full px-1.5 py-0.5 text-xs font-medium
/// tabular-nums gap-0.5`, bueno `bg-success/12 text-success`, malo `bg-danger/12 text-danger`,
/// neutro `bg-default text-muted`; la etiqueta va a `gap-1.5` en `text-xs text-muted`.
pub fn trend_chip(value: f64, up_is_good: bool, label: Option<&str>, p: Palette) -> Div {
    let (txt, tone, ico) = format_trend(value, up_is_good);
    let (bg, fg) = match tone {
        Tone::Success => (p.success.opacity(0.12), p.success),
        Tone::Danger => (p.danger.opacity(0.12), p.danger),
        _ => (p.surface_tertiary, p.muted),
    };
    let mut row = div().min_w(px(0.0)).flex().items_center().gap(px(6.0)).child(
        div()
            .flex_none()
            .px(px(6.0))
            .py(px(2.0))
            .rounded_full()
            .bg(bg)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(icon(ico, 12.0, fg))
            .child(txt),
    );
    if let Some(l) = label {
        row = row.child(div().min_w(px(0.0)).truncate().text_xs().text_color(p.muted).child(l.to_string()));
    }
    row
}

/// Color determinista de `Person` (`parts.jsx:93-94`): suma de `charCodeAt(0)` de cada punto de
/// código (unidades UTF-16 altas para los astrales) módulo 5 sobre `accent, success, warning, danger, default`.
pub fn person_tone(name: &str) -> Tone {
    const COLORS: [Tone; 5] = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger, Tone::Default];
    let sum: u64 = name
        .chars()
        .map(|c| {
            let mut buf = [0u16; 2];
            c.encode_utf16(&mut buf)[0] as u64
        })
        .sum();
    COLORS[(sum % COLORS.len() as u64) as usize]
}

/// Iniciales de `Person` (`parts.jsx:97-104`): dos primeras palabras, primera letra, en mayúsculas.
pub fn person_initials(name: &str) -> String {
    let ini: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase();
    if ini.is_empty() { "·".into() } else { ini }
}

/// `Person` = `<Avatar size="sm" variant="soft" color>` (`avatar.css`): `size-8` (32 px),
/// `--avatar-radius: rounded-2xl` (16 px), respaldo `text-xs font-medium` sobre `--*-soft`.
pub fn person_avatar(name: &str, p: Palette) -> Div {
    person_avatar_sized(name, 32.0, p)
}

/// `Avatar` HeroUI v3 en otros tamaños: `md` 40 px (`rounded-3xl`, `text-sm`), `lg` 48 px (`text-base`).
pub fn person_avatar_sized(name: &str, size_px: f32, p: Palette) -> Div {
    let tone = person_tone(name);
    let (radius, font) = if size_px <= 32.0 {
        (16.0, 12.0)
    } else if size_px <= 40.0 {
        (24.0, 14.0)
    } else {
        (24.0, 16.0)
    };
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(p.chip_soft_bg(tone))
        .text_color(p.chip_soft_fg(tone))
        .text_size(px(font))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .child(person_initials(name))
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
                            Palette::transparent(),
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
        .ripple(ripple_color(p), f32::MAX)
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
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(title.into()),
                )
                .children(description.map(|d| div().truncate().text_xs().text_color(p.muted).child(d))),
        );
    if let Some(act) = action {
        header = header.child(div().flex_none().child(act));
    }

    div()
        .w_full()
        .h_full()
        .min_w(px(0.0))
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
            // Columna flexible: lo de dentro que quiera crecer (`flex_1`) llena el alto que le da la
            // fila del tablero, y lo demás se queda como estaba.
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_col()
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
        .rounded_token(Radius::Panel)
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .p_token(Space::L)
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
        .gap(px(6.0))
        .child(div().text_sm().text_color(p.muted).truncate().child(item.label))
        // `Kpi` de `Widget.jsx`: `sw-figure text-2xl @[13rem]:text-3xl`.
        .child(sw_figure(item.value, 30.0, val_color));
    if let Some((delta, up_good)) = item.delta {
        left = left.child(trend_chip(delta, up_good, Some(&item.sub), p));
    } else {
        left = left.child(div().text_xs().text_color(p.muted).child(item.sub));
    }

    // Centrada en su casilla: junto a un vecino alto, la casilla crece y la cifra no se queda abajo.
    let mut row = div().w_full().flex().items_end().justify_between().gap(px(10.0)).child(left);
    if item.spark.len() > 1 {
        row = row.child(sparkline(item.spark, spark_c, spark_w, spark_h, p));
    }
    let mut col = div()
        .id(id)
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .rounded_token(Radius::Card)
        .border_1()
        .border_color(Palette::transparent())
        .p(px(10.0))
        .flex()
        .items_center()
        .child(row);

    if clickable {
        col = col
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_secondary).border_color(p.border))
            .active(move |s| s.bg(p.surface_secondary).opacity(0.9))
            .ripple(ripple_color(p), 16.0);
    } else {
        col = col.hover(move |s| s.bg(p.surface_secondary.opacity(0.65)));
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
    let n = cells.len();
    kpi_group_cols(title, action, cells, n, p)
}

/// `KpiGroup` en `cols` columnas: todas en fila (4), en cuadro de 2×2 (2) o una debajo de otra
/// (1). Las celdas se reparten el alto que tenga el widget, así junto a un vecino más alto no
/// queda hueco vacío debajo.
pub fn kpi_group_cols(
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
    cells: Vec<AnyElement>,
    cols: usize,
    p: Palette,
) -> Div {
    let cols = cols.max(1);
    let mut grid = div().w_full().flex_1().flex().flex_col();
    let mut cells = cells.into_iter().peekable();
    let mut first_row = true;
    while cells.peek().is_some() {
        if !first_row {
            grid = grid.child(div().h(px(1.0)).mx(px(4.0)).my(px(8.0)).bg(p.separator));
        }
        first_row = false;
        let mut row = div().w_full().flex_1().flex().items_stretch();
        for idx in 0..cols {
            let Some(cell) = cells.next() else { break };
            if idx > 0 {
                row = row.child(div().w(px(1.0)).mx(px(10.0)).my(px(4.0)).bg(p.separator));
            }
            row = row.child(cell);
        }
        grid = grid.child(row);
    }
    widget_pro(title, None, action, false, grid, p)
}

/// Barra proporcional GPU 100 % responsiva al ancho disponible (`w_full()`).
pub fn mini_proportion_bar(ratio: f32, height_px: f32, color: Hsla, p: Palette) -> Div {
    let pct = ratio.clamp(0.0, 1.0);
    let track = p.surface_tertiary;
    let h = height_px.max(4.0);
    // El relleno crece al aparecer (y al cambiar el valor).
    let grow = std::rc::Rc::new(std::cell::Cell::new(1.0_f32));
    let grow_paint = grow.clone();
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
                    Palette::transparent(),
                    BorderStyle::Solid,
                ));
                if pct > 0.001 {
                    let fw = (w * pct * grow_paint.get()).clamp(bh.max(7.0).min(w), w);
                    window.paint_quad(quad(
                        Bounds::new(point(px(x0), px(y0)), size(px(fw), px(bh))),
                        Corners::all(px(r)),
                        color,
                        Edges::default(),
                        Palette::transparent(),
                        BorderStyle::Solid,
                    ));
                }
            },
        )
        .size_full()
        .with_animation(
            ElementId::Name(format!("mini-bar-{}", (pct * 1000.0) as u32).into()),
            gpui::Animation::new(std::time::Duration::from_millis(560)).with_easing(crate::motion::ease_out_fluid),
            move |c, delta| {
                grow.set(delta);
                c
            },
        ),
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

/// `Meter size="sm"` de HeroUI v3 (`meter.css`): `grid gap-1`, etiqueta y salida `text-sm
/// font-medium`, riel `h-1 rounded-xs bg-default` y relleno del color pedido.
pub fn hero_meter_sm(label: impl Into<SharedString>, output: impl Into<SharedString>, ratio: f32, color: Hsla, p: Palette) -> Div {
    let label: SharedString = label.into();
    let fill_id: SharedString = format!("meter-{label}").into();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(label)
                .child(output.into()),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(p.surface_tertiary)
                .child(animate_fill(fill_id, ratio, div().h_full().rounded(px(2.0)).bg(color))),
        )
}

/// Fila de `Embudo` en Inicio (`home/widgets.jsx:446-458`): `grid grid-cols-[6.5rem_1fr_2rem]
/// items-center gap-2 rounded-xl px-1 py-0.5 text-sm hover:bg-surface-secondary`, nombre `truncate
/// text-muted`, barra `h-2.5 rounded-full bg-default` con el relleno (`minWidth: 8` si hay alguno) y
/// el número `text-end font-medium`.
pub fn funnel_stage_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: usize,
    ratio: f32,
    color: Hsla,
    p: Palette,
) -> Stateful<Div> {
    let ratio = if count == 0 { 0.0 } else { ratio.clamp(0.0, 1.0) };
    let label: SharedString = label.into();
    div()
        .id(id)
        .w_full()
        .px(px(4.0))
        .py(px(2.0))
        .rounded(px(12.0))
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_secondary))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_sm()
        .child(div().w(px(104.0)).flex_none().truncate().text_color(p.muted).child(label.clone()))
        .child(
            div().flex_1().min_w(px(0.0)).h(px(10.0)).rounded_full().bg(p.surface_tertiary).child(animate_fill(
                format!("funnel-{label}"),
                ratio,
                div().h_full().rounded_full().bg(color).when(count > 0, |d| d.min_w(px(8.0))),
            )),
        )
        .child(div().w(px(32.0)).flex_none().text_right().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(count.to_string()))
        .ripple(ripple_color(p), 12.0)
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
    // Los tramos se rellenan de izquierda a derecha al aparecer.
    let grow = std::rc::Rc::new(std::cell::Cell::new(1.0_f32));
    let grow_paint = grow.clone();
    let anim_key = format!("milestone-{segs}-{done}-{}", (clamped_pct * 10.0) as u32);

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
                let target = ((clamped_pct / 100.0) * segs as f32).max(done as f32);
                let frac_progress = target * grow_paint.get();
                for i in 0..segs {
                    let sx = x0 + pad_x + i as f32 * step + gap * 0.5;
                    let sw = (step - gap).max(4.0);
                    window.paint_quad(quad(
                        Bounds::new(point(px(sx), px(bar_y)), size(px(sw), px(bar_h))),
                        Corners::all(px(bar_h * 0.5)),
                        track,
                        Edges::default(),
                        Palette::transparent(),
                        BorderStyle::Solid,
                    ));

                    let seg_fill_ratio = (frac_progress - i as f32).clamp(0.0, 1.0);
                    if seg_fill_ratio > 0.02 {
                        let fw = (sw * seg_fill_ratio).clamp(bar_h.min(sw), sw);
                        window.paint_quad(quad(
                            Bounds::new(point(px(sx), px(bar_y)), size(px(fw), px(bar_h))),
                            Corners::all(px(bar_h * 0.5)),
                            fill,
                            Edges::default(),
                            Palette::transparent(),
                            BorderStyle::Solid,
                        ));
                    }
                }

                // 2. Puntos de hito (`segs + 1` nodos: inicio + cada hito)
                for i in 0..=segs {
                    let dx = x0 + pad_x + i as f32 * step;
                    let reached = (i as f32) <= frac_progress + 0.05;
                    let is_current = !reached && i == done + 1 && clamped_pct < 99.5;
                    if is_current {
                        let hr = dot_r + 3.0;
                        window.paint_quad(quad(
                            Bounds::new(point(px(dx - hr), px(cy - hr)), size(px(hr * 2.0), px(hr * 2.0))),
                            Corners::all(px(hr)),
                            halo,
                            Edges::default(),
                            Palette::transparent(),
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
        .size_full()
        .with_animation(
            ElementId::Name(anim_key.into()),
            gpui::Animation::new(std::time::Duration::from_millis(700)).with_easing(crate::motion::ease_out_fluid),
            move |c, delta| {
                grow.set(delta);
                c
            },
        ),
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
        // `Stat` de `parts.jsx`: `sw-figure text-3xl sm:text-4xl`.
        .child(sw_figure(value, 36.0, val_c))
        .child(div().text_xs().text_color(p.muted).child(sub.into()))
}

/// Color del icono de columna: `colorVar(c)` de `Kanban.jsx` (tono sólido, o `--muted` si es «default»).
fn kanban_icon_color(tone: Tone, p: Palette) -> Hsla {
    if tone == Tone::Default { p.muted } else { p.tone_solid(tone) }
}

/// Cabecera de columna de `Kanban.jsx:244-249`: `flex items-center gap-2 px-2 pt-1 pb-2.5`,
/// icono `size-4` del color de la etapa, título `text-sm font-semibold`, recuento `text-xs text-muted`
/// y la meta (importe) a la derecha en `text-xs text-muted`.
pub fn kanban_column_header(
    title: SharedString,
    count: usize,
    meta: Option<SharedString>,
    ico: IconName,
    tone: Tone,
    p: Palette,
) -> Div {
    div()
        .flex_none()
        .px(px(8.0))
        .pt(px(4.0))
        .pb(px(10.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_none().child(icon(ico, 16.0, kanban_icon_color(tone, p))))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(title),
        )
        .child(div().flex_none().text_xs().text_color(p.muted).child(count.to_string()))
        .children(meta.filter(|m| !m.is_empty()).map(|m| {
            div().ml_auto().min_w_0().truncate().text_xs().text_color(p.muted).child(m)
        }))
}

/// Columna vacía de `Kanban.jsx:316`: `rounded-[1.25rem] border border-dashed px-3 py-6 text-center
/// text-xs text-muted` con «Suelta aquí».
pub fn kanban_drop_hint(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(20.0))
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .px(px(12.0))
        .py(px(24.0))
        .flex()
        .justify_center()
        .text_xs()
        .text_color(p.muted)
        .child("Suelta aquí")
}

/// Columna `Kanban` HeroUI Pro sin arrastre (`src/ui/pro/Kanban.jsx`).
pub fn kanban_column(
    title: impl Into<SharedString>,
    count: usize,
    ico: IconName,
    tone: Tone,
    cards: Vec<AnyElement>,
    p: Palette,
) -> Div {
    div()
        .flex_1()
        .min_w(px(210.0))
        .rounded(px(28.0))
        .bg(p.surface_secondary)
        .p(px(8.0))
        .flex()
        .flex_col()
        .child(kanban_column_header(title.into(), count, None, ico, tone, p))
        .child(div().flex_1().min_h(px(64.0)).flex().flex_col().gap(px(8.0)).children(cards))
}

/// Tarjeta del tablero (`Kanban.jsx:279` + `KanbanCard`): `rounded-[1.25rem] bg-surface`
/// con `--surface-shadow`, sin borde, y el contenido en `p-3 flex-col gap-2.5`.
pub fn kanban_card(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(20.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
}

/// `Empty` de `src/ui/kit/parts.jsx:75-84` sobre `EmptyState` de HeroUI (`.empty-state`: `text-sm text-muted`):
/// `rounded-3xl border border-dashed border-border px-6 py-10 gap-2`, sin fondo; icono `size-7 text-muted`,
/// título `font-medium` (hereda `text-sm` y `text-muted`), texto `max-w-sm text-sm text-muted` y la acción en `mt-2`.
pub fn empty_state(
    ico: IconName,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    action: Option<AnyElement>,
    p: Palette,
) -> Div {
    let text: SharedString = text.into();
    let mut box_el = div()
        .w_full()
        .rounded_token(Radius::Panel)
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .py(px(40.0))
        .px_token(Space::Xl)
        // Dentro de un widget junto a uno más alto, llena el hueco y se centra.
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_token(Space::S)
        .text_sm()
        .text_color(p.muted)
        .child(icon(ico, 28.0, p.muted))
        .child(div().text_center().font_weight(FontWeight::MEDIUM).child(title.into()));
    if !text.is_empty() {
        box_el = box_el.child(div().max_w(px(384.0)).text_center().child(text));
    }
    if let Some(act) = action {
        box_el = box_el.child(div().mt(px(8.0)).child(act));
    }
    box_el
}

/// Fila informativa con icono fijo a la izquierda y texto que envuelve limpiamente sin desbordarse.
pub fn info_row(ico: IconName, icon_color: Hsla, text_color: Hsla, text: impl Into<SharedString>) -> Div {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap_token(Space::S)
        .text_sm()
        .text_color(text_color)
        .child(div().pt(px(2.0)).flex_none().child(icon(ico, 14.0, icon_color)))
        .child(div().flex_1().min_w(px(0.0)).child(text.into()))
}

/// Caja monoespaciada para URLs o llaves largas: trunca con elipsis sin desbordar su tarjeta.
pub fn code_pill(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .rounded_token(Radius::Sm)
        .bg(p.surface)
        .px_token(Space::S)
        .py(px(6.0))
        .truncate()
        .text_xs()
        .font_family("Consolas")
        .text_color(p.fg)
        .child(text.into())
}

/// Marco de teléfono (Instagram / vista previa móvil) con bisel oscuro, pantalla blanca y pie
/// redondeado con barra de inicio de al menos `inner_radius` px para que el contenido rectangular
/// nunca sobresalga por las esquinas inferiores en GPUI.
pub fn phone_frame(screen: Div, outer_radius: f32, inner_radius: f32, pad: f32, p: Palette) -> Div {
    let line = gpui::black().opacity(0.14);
    let foot_h = (inner_radius + 4.0).max(28.0);
    div()
        .rounded(px(outer_radius))
        .bg(Palette::ink_dark())
        .p(px(pad))
        .shadow(p.overlay_shadow())
        .child(
            screen
                .overflow_hidden()
                .rounded(px(inner_radius))
                .bg(gpui::white())
                .text_color(Palette::ink_dark())
                .child(
                    div()
                        .mt_auto()
                        .flex_none()
                        .h(px(foot_h))
                        .rounded_b(px(inner_radius))
                        .bg(gpui::white())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().w_24().h_1().rounded_full().bg(line)),
                ),
        )
}

/// Cifras compactas en cuadrícula (tarjetas secundarias con valor destacado y etiqueta).
pub fn fact_grid(items: Vec<(SharedString, SharedString, Option<Tone>)>, cols: u16, p: Palette) -> Div {
    div()
        .w_full()
        .grid()
        .grid_cols(cols.min(items.len() as u16).max(1))
        .gap_token(Space::S)
        .children(items.into_iter().map(|(label, value, tone)| {
            div()
                .min_w(px(0.0))
                .rounded_token(Radius::Control)
                .bg(p.surface_secondary)
                .px_token(Space::M)
                .py_token(Space::S)
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg))
                        .child(value),
                )
                .child(div().truncate().text_xs().text_color(p.muted).child(label))
        }))
}

/// Columna de [`meta_table`]: título, ancho fijo en px y alineación numérica a la derecha.
pub struct MetaTableCol {
    pub label: SharedString,
    pub width: f32,
    pub right: bool,
}

impl MetaTableCol {
    pub fn left(label: impl Into<SharedString>, width: f32) -> Self {
        Self { label: label.into(), width, right: false }
    }

    pub fn right(label: impl Into<SharedString>, width: f32) -> Self {
        Self { label: label.into(), width, right: true }
    }
}

/// Fila de [`meta_table`].
pub struct MetaTableRow {
    pub id: ElementId,
    pub cells: Vec<AnyElement>,
    pub on_click: Option<std::rc::Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>>,
}

/// Tabla densa desplazable horizontalmente con rueda y sombra (para informes de Meta Ads y
/// desgloses mensuales), sin repetir `div()` en las pantallas.
pub fn meta_table(
    id: impl Into<ElementId>,
    cols: Vec<MetaTableCol>,
    rows: Vec<MetaTableRow>,
    p: Palette,
) -> AnyElement {
    let min_w: f32 = cols.iter().map(|c| c.width).sum::<f32>() + (cols.len().saturating_sub(1) as f32) * 12.0 + 24.0;
    let header = div()
        .w_full()
        .flex()
        .items_center()
        .gap_token(Space::M)
        .px_token(Space::M)
        .py_token(Space::S)
        .border_b_1()
        .border_color(p.border)
        .children(cols.iter().map(|c| {
            let mut cell = div()
                .w(px(c.width))
                .flex_none()
                .truncate()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted);
            if c.right {
                cell = cell.text_right();
            }
            cell.child(c.label.clone())
        }));

    let mut body = div().w_full().min_w(px(min_w)).flex().flex_col().child(header);
    let hover_bg = p.surface_secondary;
    for (idx, row) in rows.into_iter().enumerate() {
        let debug_id = row.id.to_string();
        let mut line = div()
            .id(row.id)
            .debug_selector(move || debug_id.clone())
            .w_full()
            .flex()
            .items_center()
            .gap_token(Space::M)
            .px_token(Space::M)
            .py(px(10.0))
            .rounded_token(Radius::Control)
            .when(idx > 0, |d| d.border_t_1().border_color(p.border.opacity(0.6)))
            .children(cols.iter().zip(row.cells).map(|(c, el)| {
                let mut cell = div().w(px(c.width)).flex_none().min_w(px(0.0)).text_sm().text_color(p.fg);
                if c.right {
                    cell = cell.flex().justify_end().text_right();
                }
                cell.child(el)
            }));
        if let Some(cb) = row.on_click {
            line = line
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(move |_ev, window, cx| cb(window, cx));
        }
        body = body.child(line);
    }

    crate::layout::ScrollArea::horizontal(id, p.surface)
        .wheel_to_horizontal(true)
        .child(body)
        .into_any_element()
}

/// Miniatura cuadrada de portada para listas y calendario (`ObjectFit::Cover`).
pub fn cover_thumb(path: std::path::PathBuf, side: f32, p: Palette) -> Div {
    use gpui::StyledImage;
    div()
        .size(px(side))
        .flex_none()
        .rounded_token(Radius::Control)
        .overflow_hidden()
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .child(gpui::img(path).size_full().object_fit(gpui::ObjectFit::Cover))
}

/// Aviso suave del veredicto del cliente (aprobada, pide cambios o rechazada) con su nota.
pub fn verdict_banner(verdict: &str, note: Option<&str>, p: Palette) -> Div {
    let (tone, ico, title) = match verdict {
        "approved" => (Tone::Success, IconName::CircleCheck, "Aprobada por el cliente"),
        "rejected" => (Tone::Danger, IconName::CircleExclamation, "Rechazada por el cliente"),
        _ => (Tone::Warning, IconName::TriangleExclamation, "El cliente pide cambios"),
    };
    let fg = p.tone_fg(tone);
    let mut body = div()
        .flex()
        .min_w(px(0.0))
        .flex_1()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(fg).child(title));
    if let Some(text) = note.filter(|t| !t.trim().is_empty()) {
        body = body.child(div().text_sm().text_color(p.fg).child(text.trim().to_string()));
    }
    div()
        .w_full()
        .flex()
        .items_start()
        .gap_token(Space::M)
        .rounded_token(Radius::Card)
        .bg(p.tone_soft_bg(tone))
        .px_token(Space::L)
        .py_token(Space::M)
        .child(div().pt(px(2.0)).flex_none().child(icon(ico, 16.0, fg)))
        .child(body)
}

/// Tarjeta visual a sangre completa con imagen redondeada en las cuatro esquinas y pie flotante
/// estilo HeroUI (`Card isFooterBlurred`): usa un recorte desenfocado real de la imagen + tinte
/// translúcido oscuro y borde vítreo para garantizar lectura clara sobre cualquier fondo.
#[allow(clippy::too_many_arguments)]
pub fn media_poster_card(
    id: impl Into<ElementId>,
    aspect: f32,
    fallback_bg: Hsla,
    cover_path: Option<std::path::PathBuf>,
    footer_blur: Option<std::sync::Arc<gpui::Image>>,
    rank_label: impl Into<SharedString>,
    top_badge: AnyElement,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    metrics: [(&str, String); 3],
    p: Palette,
) -> Stateful<Div> {
    let inner_r = Radius::Card.px() - px(1.0);
    let bg_layer: AnyElement = match cover_path {
        Some(path) => gpui::img(path)
            .size_full()
            .rounded(inner_r)
            .object_fit(gpui::ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .size_full()
            .rounded(inner_r)
            .bg(linear_gradient(
                160.0,
                linear_color_stop(fallback_bg, 0.0),
                linear_color_stop(fallback_bg.opacity(0.68), 1.0),
            ))
            .pb(px(96.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(32.0))
            .font_weight(FontWeight::BOLD)
            .text_color(gpui::white().opacity(0.85))
            .child(rank_label.into())
            .into_any_element(),
    };

    let mut stat_row = div().w_full().flex().items_end().justify_between().gap_token(Space::S);
    for (label, value) in metrics {
        stat_row = stat_row.child(
            div()
                .min_w(px(0.0))
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(div().truncate().text_xs().font_weight(FontWeight::BOLD).text_color(gpui::white()).child(value))
                .child(div().truncate().text_token(TextStyle::Micro).text_color(gpui::white().opacity(0.74)).child(label.to_string())),
        );
    }

    let glass_r = 12.0; // Radio concéntrico: Radius::Card (20) - margen (8) = 12.
    let mut footer = div()
        .absolute()
        .left(px(8.0))
        .right(px(8.0))
        .bottom(px(8.0))
        .rounded(px(glass_r))
        .overflow_hidden()
        .border_1()
        .border_color(gpui::white().opacity(0.22))
        .shadow(p.surface_shadow());
    if let Some(blur_img) = footer_blur {
        footer = footer.child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(glass_r - 1.0))
                .overflow_hidden()
                .child(
                    gpui::img(blur_img)
                        .size_full()
                        .rounded(px(glass_r - 1.0))
                        .object_fit(gpui::ObjectFit::Cover),
                ),
        );
    }
    footer = footer
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(glass_r - 1.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(Palette::ink_dark().opacity(0.68), 0.0),
                    linear_color_stop(Palette::ink_dark().opacity(0.86), 1.0),
                )),
        )
        .child(
            div()
                .relative()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .px(px(10.0))
                .py(px(9.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(gpui::white()).child(title.into()))
                        .child(div().truncate().text_token(TextStyle::Micro).text_color(gpui::white().opacity(0.76)).child(subtitle.into())),
                )
                .child(div().w_full().h(px(1.0)).bg(gpui::white().opacity(0.14)))
                .child(stat_row),
        );

    div()
        .id(id)
        .relative()
        .w_full()
        .min_h(px(260.0))
        .aspect_ratio(aspect)
        .rounded_token(Radius::Card)
        .overflow_hidden()
        .border_1()
        .border_color(p.border)
        .bg(fallback_bg)
        .cursor_pointer()
        .hover(move |s| s.border_color(p.fg.opacity(0.28)).shadow(p.overlay_shadow()))
        .child(div().absolute().inset_0().rounded(inner_r).overflow_hidden().child(bg_layer))
        .child(div().absolute().top(px(10.0)).left(px(10.0)).shadow(p.surface_shadow()).child(top_badge))
        .child(footer)
}

/// Portada ambiental de marca para la cabecera de identidad (Mi negocio): funde suavemente los tres
/// tonos de marca hacia la superficie sin corte brusco en el borde inferior.
pub fn identity_banner_cover(h1: Hsla, h2: Hsla, h3: Hsla, p: Palette) -> Div {
    let alpha = if p.dark { 0.62 } else { 0.44 };
    let r = Radius::Panel.px();
    div()
        .relative()
        .w_full()
        .h(px(104.0))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(relative(0.5))
                .rounded_tl(r)
                .bg(linear_gradient(90.0, linear_color_stop(h1.opacity(alpha), 0.0), linear_color_stop(h2.opacity(alpha), 1.0))),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(relative(0.5))
                .rounded_tr(r)
                .bg(linear_gradient(90.0, linear_color_stop(h2.opacity(alpha), 0.0), linear_color_stop(h3.opacity(alpha), 1.0))),
        )
        // Fundido vertical completo hasta `p.surface` para que ningún elemento corte sobre un borde duro.
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(linear_gradient(
                    0.0,
                    linear_color_stop(p.surface, 0.0),
                    linear_color_stop(p.surface.opacity(0.0), 1.0),
                )),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(40.0))
                .bg(linear_gradient(
                    0.0,
                    linear_color_stop(p.surface, 0.0),
                    linear_color_stop(p.surface.opacity(0.0), 1.0),
                )),
        )
}

/// Tarjeta compacta de progreso del perfil en la cabecera de Mi negocio.
pub fn identity_progress_card(
    pct: usize,
    title: impl Into<SharedString>,
    missing: impl Into<SharedString>,
    action: Option<AnyElement>,
    p: Palette,
) -> Div {
    let tone = if pct == 100 { Tone::Success } else { Tone::Accent };
    let ring = div()
        .relative()
        .flex_none()
        .size(px(56.0))
        .child(progress_circle(pct as f32, 56.0, tone, false, p))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(if pct == 100 {
                    icon(IconName::CircleCheck, 18.0, p.success).into_any_element()
                } else {
                    format!("{pct}%").into_any_element()
                }),
        );
    let mut text = div()
        .flex()
        .min_w(px(0.0))
        .flex_1()
        .flex_col()
        .items_start()
        .gap(px(3.0))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
        .child(div().text_xs().line_height(px(16.0)).text_color(p.muted).child(missing.into()));
    if let Some(btn) = action {
        text = text.child(div().pt(px(4.0)).child(btn));
    }
    div()
        .w(px(344.0))
        .flex_none()
        .flex()
        .items_center()
        .gap_token(Space::M)
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .px_token(Space::L)
        .py_token(Space::M)
        .child(ring)
        .child(text)
}

/// Celda de métrica clicable para la franja inferior de la cabecera de Mi negocio.
pub fn identity_stat_tile(
    id: impl Into<ElementId>,
    ico: IconName,
    value: impl Into<SharedString>,
    label: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    let hover_bg = p.surface_secondary;
    let hover_border = p.border;
    div()
        .id(id)
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .gap_token(Space::M)
        .rounded_token(Radius::Control)
        .bg(p.surface_secondary.opacity(0.55))
        .border_1()
        .border_color(p.border.opacity(0.55))
        .px_token(Space::M)
        .py(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border))
        .child(icon_tile(ico, 36.0, None, p))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(1.0))
                .child(div().text_lg().line_height(px(22.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value.into()))
                .child(div().truncate().text_xs().text_color(p.muted).child(label.into())),
        )
}

/// Cuánto dura un aviso en pantalla; la línea fina del pie se vacía en ese tiempo.
pub const TOAST_MS: u64 = 4000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trend_chip_formatting_and_tones_match_heroui_pro() {
        // `Intl.NumberFormat('es-VE', { min/maxFractionDigits: 1 })` usa coma decimal.
        let (t1, tone1, ico1) = format_trend(0.184, true);
        assert_eq!(t1, "+18,4 %");
        assert_eq!(tone1, Tone::Success);
        assert_eq!(ico1, IconName::ArrowUp);

        let (t2, tone2, ico2) = format_trend(0.12, false);
        assert_eq!(t2, "+12,0 %");
        assert_eq!(tone2, Tone::Danger);
        assert_eq!(ico2, IconName::ArrowUp);

        let (t3, tone3, ico3) = format_trend(0.0, true);
        assert_eq!(t3, "0,0 %");
        assert_eq!(tone3, Tone::Default);
        assert_eq!(ico3, IconName::Minus);

        let (t4, _, ico4) = format_trend(-0.033, true);
        assert_eq!(t4, "−3,3 %");
        assert_eq!(ico4, IconName::ArrowDown);
    }

    #[test]
    fn person_avatar_color_and_initials_match_parts_jsx() {
        // `[...name].reduce((s, c) => s + c.charCodeAt(0), 0) % 5` sobre accent/success/warning/danger/default.
        // "Ana" = 65 + 110 + 97 = 272 → 272 % 5 = 2 → warning.
        assert_eq!(person_tone("Ana"), Tone::Warning);
        // "" = 0 → accent; "B" = 66 → 1 → success.
        assert_eq!(person_tone(""), Tone::Accent);
        assert_eq!(person_tone("B"), Tone::Success);
        // Astral: charCodeAt(0) devuelve la unidad alta (0xD83D = 55357 → 55357 % 5 = 2 → warning).
        assert_eq!(person_tone("\u{1F600}"), Tone::Warning);
        assert_eq!(person_initials("  maría  josé pérez "), "MJ");
        assert_eq!(person_initials("   "), "·");
    }

    #[test]
    fn chip_sizes_follow_chip_css() {
        use crate::controls::ChipSize;
        assert_eq!(ChipSize::Sm.height(), 20.0);
        assert_eq!(ChipSize::Md.height(), 24.0);
        assert_eq!(ChipSize::Lg.height(), 28.0);
        assert_eq!(ChipSize::Md.metrics().0, 10.0);
    }

    #[test]
    fn status_labels_cover_all_negocio_states() {
        assert_eq!(status_label_tone("paid"), ("Cobrada", Tone::Success));
        assert_eq!(status_label_tone("overdue"), ("Vencida", Tone::Danger));
        assert_eq!(status_label_tone("partial"), ("Parcial", Tone::Warning));
        assert_eq!(status_label_tone("proposal"), ("Propuesta", Tone::Accent));
    }
}
