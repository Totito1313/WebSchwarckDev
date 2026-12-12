//! Crecer › Marketing › Resumen: el hub de Marketing, con widgets como los de Inicio. Este mes,
//! las campañas, los resultados, el visor del feed (por marca, con las piezas de una campaña
//! resaltadas), las marcas y lo próximo. Las cuentas son las de `schwarck_core::marketing`
//! (`hub`, `brand_pulse`, `feed`, `results` y `campaign_stats`).

use crate::SchwarckApp;
use crate::board::{BoardDef, Shown, board_view};
use crate::marketing_view::{brand_mark, brand_of, campaign_chip, feed_brand, hexc, meter_row, post_status_chip, weekday_date};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, StyledImage, div, linear_color_stop, linear_gradient, px};
use schwarck_core::marketing::{self as mk};
use schwarck_core::models::{BASE_CURRENCY, Brand, Campaign, Post, add_days_iso, money, short_date_es};
use schwarck_ui::*;


/// Los widgets del Resumen de Marketing: todos admiten los 5 tamaños (`XS`–`XL`, Regla 4).
pub const HUB_WIDGETS: &[WidgetSpec] = &[
    WidgetSpec { id: "month", title: "Este mes", desc: "Publicaciones, alcance, por aprobar y campañas en marcha.", icon: IconName::ChartColumn, sizes: ALL_WIDGET_SIZES, default_size: "xl" },
    WidgetSpec { id: "feed", title: "Visor del feed", desc: "Cómo se ve el perfil, con una campaña resaltada.", icon: IconName::LayoutCellsLarge, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "campaigns", title: "Campañas", desc: "Las que están en marcha y las que vienen, con su avance.", icon: IconName::Flag, sizes: ALL_WIDGET_SIZES, default_size: "l" },
    WidgetSpec { id: "stages", title: "Por etapa", desc: "Cuántas hay en idea, guion, diseño, aprobado, programado y publicado.", icon: IconName::LayoutColumns, sizes: ALL_WIDGET_SIZES, default_size: "m" },
    WidgetSpec { id: "results", title: "Resultados", desc: "Alcance, interacción y leads del periodo.", icon: IconName::ChartLine, sizes: ALL_WIDGET_SIZES, default_size: "m" },
    WidgetSpec { id: "week", title: "Esta semana", desc: "Los próximos siete días, con lo que sale cada uno.", icon: IconName::Calendar, sizes: ALL_WIDGET_SIZES, default_size: "xl" },
    WidgetSpec { id: "brands", title: "Marcas", desc: "Su semana frente a la cadencia.", icon: IconName::Palette, sizes: ALL_WIDGET_SIZES, default_size: "l" },
    WidgetSpec { id: "next", title: "Lo próximo", desc: "Lo que sale en los próximos días y lo atrasado.", icon: IconName::Clock, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "todo", title: "Por preparar", desc: "Lo de las próximas dos semanas a lo que le falta copy, pieza o pasar de idea.", icon: IconName::ListCheck, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "best", title: "Lo que mejor funcionó", desc: "Las publicaciones del periodo con más interacción.", icon: IconName::Star, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "mix", title: "Formatos y embudo", desc: "El reparto del mes por formato y por papel en el embudo.", icon: IconName::ChartPie, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "pillars", title: "Pilares", desc: "De qué habla el contenido del mes, por pilar.", icon: IconName::Bookmark, sizes: ALL_WIDGET_SIZES, default_size: "s" },
    WidgetSpec { id: "cadence", title: "Ritmo", desc: "Publicadas por semana (las últimas ocho) frente a la cadencia de las marcas.", icon: IconName::ChartColumn, sizes: ALL_WIDGET_SIZES, default_size: "m" },
    WidgetSpec { id: "claude", title: "Claude", desc: "Si Claude está conectado y lo que cargó este mes.", icon: IconName::Sparkles, sizes: ALL_WIDGET_SIZES, default_size: "s" },
];

/// El tablero, con la disposición de siempre: el visor del feed ocupa dos filas, con las campañas y
/// los resultados a su lado.
pub static HUB: BoardDef = BoardDef {
    key: "marketing",
    catalog: HUB_WIDGETS,
    default: &[("month", "xl"), ("feed", "s2"), ("campaigns", "l"), ("results", "l"), ("stages", "m"), ("todo", "m"), ("week", "xl"), ("brands", "l"), ("next", "s"), ("best", "m"), ("mix", "m")],
};

pub fn render_hub(app: &SchwarckApp, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let h = mk::hub(&app.snapshot.posts, &app.snapshot.campaigns, brand, today);
    let wide = app.view_w >= 1100.0;
    // `debug_selector` solo existe en las pruebas: ahí se miden las cajas de cada widget.
    board_view(app, &HUB, p, cx, |shown, cx| {
        let id = shown.slot.id.as_str();
        let w = match id {
            "month" => month_widget(&h, shown.size.as_str(), p, cx),
            "campaigns" => campaigns_widget(app, shown, &h, today, p, cx),
            "results" => results_widget(app, shown, brand, today, p, cx),
            "feed" => feed_widget(app, shown, brand, today, p, cx),
            "brands" => brands_widget(app, shown, brand, today, wide && shown.density().is_expanded(), p, cx),
            "next" => next_widget(app, shown, &h, today, p, cx),
            "stages" => stages_widget(app, shown, brand, today, p, cx),
            "week" => week_widget(app, shown, brand, today, p, cx),
            "todo" => todo_widget(app, shown, brand, today, p, cx),
            "best" => best_widget(app, shown, brand, today, p, cx),
            "mix" => mix_widget(app, shown, brand, today, p),
            "pillars" => pillars_widget(app, shown, brand, today, p),
            "cadence" => cadence_widget(app, &h, p),
            _ => claude_widget(app, shown, today, p, cx),
        };
        let sel: &'static str = match id {
            "month" => "mk-hub-month",
            "campaigns" => "mk-hub-campaigns",
            "results" => "mk-hub-results",
            "feed" => "mk-hub-feed",
            "brands" => "mk-hub-brands",
            "next" => "mk-hub-next",
            "stages" => "mk-hub-stages",
            "week" => "mk-hub-week",
            "todo" => "mk-hub-todo",
            "best" => "mk-hub-best",
            "mix" => "mk-hub-mix",
            "pillars" => "mk-hub-pillars",
            "cadence" => "mk-hub-cadence",
            _ => "mk-hub-claude",
        };
        w.h_full().flex_1().debug_selector(move || sel.into()).into_any_element()
    })
}

/// Las publicaciones de la marca elegida (o de todas).
fn of_brand<'a>(app: &'a SchwarckApp, brand: &str) -> Vec<&'a Post> {
    app.snapshot.posts.iter().filter(|x| brand == "all" || x.brand_id == brand).collect()
}

/* ── Por etapa ─────────────────────────────────────────────────────────── */

fn stages_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let more = widget_more_link("mk-hub-more-stages", "Tablero", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("tablero", cx))).into_any_element();
    // Lo vivo: lo de este mes en adelante (lo publicado, solo del mes).
    let month = &today[..7];
    let posts: Vec<&Post> = of_brand(app, brand).into_iter().filter(|x| if x.status == "publicado" { x.date.starts_with(month) } else { x.date.as_str() >= &today[..8] || x.date.is_empty() || x.date.as_str() >= today }).collect();
    let total = posts.len().max(1) as f32;
    let counts: Vec<(&str, &str, usize)> = mk::POST_STATUS.iter().map(|(k, l)| (*k, *l, posts.iter().filter(|x| x.status == *k).count())).collect();
    let body: AnyElement = if posts.is_empty() {
        hub_empty(IconName::LayoutColumns, "Nada en marcha", "Las publicaciones del mes, de la idea a publicada, se ven aquí por etapa.", None, p).into_any_element()
    } else {
        let mut bar = SegmentBar::new(total, p.surface_tertiary).height(12.0);
        for (k, _, n) in &counts {
            bar = bar.part(*n as f32, crate::marketing_view::status_color(k, p));
        }
        let cols = match shown.size {
            WidgetSize::Xl => 6,
            WidgetSize::L => 3,
            WidgetSize::M => 2,
            _ => 1,
        };
        let mut rows = widget_columns(cols, Space::Xs).flex_1();
        for (k, label, n) in counts {
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(if cols > 1 { 12.0 } else { 6.0 }))
                    .py(px(5.0))
                    .rounded(px(12.0))
                    .when(cols > 1, |d| d.bg(p.surface_secondary))
                    .child(div().size(px(8.0)).flex_none().rounded_full().bg(crate::marketing_view::status_color(k, p)))
                    .child(div().flex_1().text_sm().text_color(p.fg).child(label))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(if n == 0 { p.muted } else { p.fg }).child(n.to_string())),
            );
        }
        div().flex_1().flex().flex_col().gap(px(12.0)).px(px(6.0)).child(bar).child(rows).into_any_element()
    };
    widget_pro("Por etapa", Some("De la idea a publicada, lo de este mes".into()), Some(more), true, body, p)
}

/* ── Esta semana ───────────────────────────────────────────────────────── */

fn week_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    const WD: [&str; 7] = ["LUN", "MAR", "MIÉ", "JUE", "VIE", "SÁB", "DOM"];
    let more = widget_more_link("mk-hub-more-week", "Calendario", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("calendario", cx))).into_any_element();
    let posts = of_brand(app, brand);
    let compact = shown.density().is_compact();
    let mut cols = widget_columns(if compact { 1 } else if shown.density().is_expanded() { 7 } else { 4 }, Space::S).flex_1();
    for i in 0..7 {
        let day = add_days_iso(today, i);
        // En la agenda estrecha, un día sin nada no ocupa una fila (hoy sí, para poder añadir).
        if compact && i > 0 && !posts.iter().any(|x| x.date == day) {
            continue;
        }
        let wd = chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d").map(|d| {
            use chrono::Datelike;
            WD[d.weekday().num_days_from_monday() as usize]
        });
        let mut list: Vec<&Post> = posts.iter().copied().filter(|x| x.date == day).collect();
        list.sort_by(|a, b| a.time.cmp(&b.time));
        let is_today = i == 0;
        let d2 = day.clone();
        let mut col = div()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .rounded(px(16.0))
            .p(px(8.0))
            .bg(if is_today { p.accent.opacity(0.08) } else { p.surface_secondary })
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if is_today { p.accent } else { p.muted }).child(wd.unwrap_or("")))
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(day.get(8..10).unwrap_or("").trim_start_matches('0').to_string())),
            );
        for x in list.iter().take(4) {
            let b = brand_of(app, &x.brand_id);
            let id = x.id.clone();
            col = col.child(
                div()
                    .id(ElementId::Name(format!("mk-hub-wk-{}", x.id).into()))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .px(px(6.0))
                    .py(px(5.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_tertiary))
                    .child(div().flex().items_center().gap(px(4.0)).child(brand_mark(b, 14.0, 4.0)).child(div().text_xs().text_color(p.muted).child(if x.time.is_empty() { mk::format_label(&x.format) } else { format!("{} · {}", x.time, mk::format_label(&x.format)) })))
                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).line_clamp(2).child(title_or(x)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))),
            );
        }
        if list.len() > 4 {
            col = col.child(div().text_xs().text_color(p.muted).child(format!("y {} más", list.len() - 4)));
        }
        col = col.child(
            div()
                .id(ElementId::Name(format!("mk-hub-wk-add-{i}").into()))
                .mt_auto()
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_tertiary))
                .child(icon(IconName::Plus, 12.0, p.muted))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_new_post(Some(&d2), None, None, None, cx))),
        );
        cols = cols.child(col);
    }
    widget_pro("Esta semana", Some("Los próximos siete días".into()), Some(more), false, cols, p)
}

/* ── Por preparar ──────────────────────────────────────────────────────── */

fn todo_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let horizon = add_days_iso(today, 14);
    let mut items: Vec<(&Post, Vec<&'static str>)> = of_brand(app, brand)
        .into_iter()
        .filter(|x| x.status != "publicado" && x.date.as_str() >= today && x.date <= horizon)
        .map(|x| {
            let mut miss: Vec<&'static str> = Vec::new();
            if matches!(x.status.as_str(), "idea" | "guion") {
                miss.push(if x.status == "idea" { "Sigue en idea" } else { "Falta el diseño" });
            }
            if x.copy_ig.trim().is_empty() {
                miss.push("Sin copy");
            }
            if x.asset_url.is_empty() && x.format != "historia" {
                miss.push("Sin pieza");
            }
            (x, miss)
        })
        .filter(|(_, m)| !m.is_empty())
        .collect();
    items.sort_by(|a, b| a.0.date.cmp(&b.0.date));
    let body: AnyElement = if items.is_empty() {
        hub_empty(IconName::CircleCheck, "Todo listo", "Lo de las próximas dos semanas tiene copy, pieza y está en marcha.", None, p).into_any_element()
    } else {
        let rows: Vec<AnyElement> = items
            .iter()
            .take(FILL_MAX)
            .map(|(x, miss)| {
                let id = x.id.clone();
                hub_row(format!("mk-hub-todo-{}", x.id), p)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().flex().items_center().gap(px(8.0)).child(brand_mark(brand_of(app, &x.brand_id), 18.0, 5.0)).child(div().flex_1().min_w(px(0.0)).truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title_or(x))).child(div().flex_none().text_xs().text_color(p.muted).child(when_text(today, &x.date))))
                    .child(div().flex().flex_wrap().gap(px(4.0)).pl(px(26.0)).children(miss.iter().map(|m| hero_chip_sized(*m, Tone::Warning, ChipVariant::Soft, ChipSize::Sm, None, false, p))))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx)))
                    .into_any_element()
            })
            .collect();
        list_body("mk-hub-todo-rows", shown.lines() - 1, shown.columns(), rows, foot(format!("{} por preparar en 14 días", items.len()), div().into_any_element(), p)).into_any_element()
    };
    widget_pro("Por preparar", Some("Las próximas dos semanas".into()), None, true, body, p)
}

/* ── Lo que mejor funcionó ─────────────────────────────────────────────── */

fn best_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let d = mk::results(&app.snapshot.posts, &app.snapshot.leads, brand, app.mk.period, today);
    let more = widget_more_link("mk-hub-more-best", "Resultados", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("resultados", cx))).into_any_element();
    let ranked: Vec<&(&Post, Option<f64>, usize)> = d.ranked.iter().filter(|(_, e, l)| e.is_some() || *l > 0).take(FILL_MAX).collect();
    let body: AnyElement = if ranked.is_empty() {
        hub_empty(IconName::Star, "Sin resultados aún", "Apunta el alcance y las interacciones de lo publicado para ver qué funciona mejor.", None, p).into_any_element()
    } else {
        let rows: Vec<AnyElement> = ranked
            .iter()
            .enumerate()
            .map(|(i, (x, eng, leads))| {
                let id = x.id.clone();
                let (fill, local) = tile_fill(app, x, "#00b8d4");
                let thumb = match local {
                    Some(path) => div().size(px(36.0)).flex_none().rounded(px(10.0)).overflow_hidden().child(gpui::img(path).size(px(36.0)).rounded(px(10.0)).object_fit(gpui::ObjectFit::Cover)).into_any_element(),
                    None => div().size(px(36.0)).flex_none().rounded(px(10.0)).bg(fill).flex().items_center().justify_center().text_xs().font_weight(FontWeight::BOLD).text_color(gpui::white()).child((i + 1).to_string()).into_any_element(),
                };
                let line = match (eng, leads) {
                    (Some(e), l) if *l > 0 => format!("{} de interacción · {l} leads", mk::pct_text(Some(*e))),
                    (Some(e), _) => format!("{} de interacción", mk::pct_text(Some(*e))),
                    (None, l) => format!("{l} leads"),
                };
                hub_row(format!("mk-hub-best-{}", x.id), p)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(thumb)
                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title_or(x))).child(div().truncate().text_xs().text_color(p.muted).child(line)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx)))
                    .into_any_element()
            })
            .collect();
        FillRows::new("mk-hub-best-rows", shown.lines()).columns(shown.cards()).children(rows).into_any_element()
    };
    let period = mk::PERIODS.iter().find(|(k, _)| *k == app.mk.period).map(|(_, l)| *l).unwrap_or("Este mes");
    widget_pro("Lo que mejor funcionó", Some(period.into()), Some(more), true, body, p)
}

/* ── Formatos y embudo, pilares y ritmo ────────────────────────────────── */

fn bars(rows: Vec<(String, usize)>, color: Hsla, p: Palette) -> Div {
    let top = rows.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1) as f32;
    div().flex().flex_col().gap(px(10.0)).children(rows.into_iter().map(|(label, n)| meter_row(&label, n.to_string(), n as f32 / top, color, p)))
}

fn mix_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette) -> Div {
    let month = &today[..7];
    let posts: Vec<&Post> = of_brand(app, brand).into_iter().filter(|x| x.date.starts_with(month)).collect();
    let body: AnyElement = if posts.is_empty() {
        hub_empty(IconName::ChartPie, "Sin publicaciones este mes", "Cuando planifiques el mes verás aquí su reparto.", None, p).into_any_element()
    } else {
        let formats: Vec<(String, usize)> = mk::FORMATS.iter().map(|(k, l)| (l.to_string(), posts.iter().filter(|x| x.format == *k).count())).filter(|(_, n)| *n > 0).collect();
        let roles: Vec<(String, usize)> = mk::ROLES.iter().map(|(k, l, ..)| (l.to_string(), posts.iter().filter(|x| x.role == *k).count())).collect();
        let half = |title: &'static str, rows: Div| div().min_w(px(0.0)).flex().flex_col().gap_token(Space::M).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(title)).child(rows);
        widget_columns(if shown.density().is_compact() { 1 } else { 2 }, Space::Xl)
            .flex_1()
            .px_2()
            .child(half("POR FORMATO", bars(formats, p.accent, p)))
            .child(half("POR PAPEL EN EL EMBUDO", bars(roles, p.success, p)))
            .into_any_element()
    };
    widget_pro("Formatos y embudo", Some("Lo de este mes".into()), None, true, body, p)
}

fn pillars_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette) -> Div {
    let month = &today[..7];
    let posts: Vec<&Post> = of_brand(app, brand).into_iter().filter(|x| x.date.starts_with(month)).collect();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for x in &posts {
        let k = if x.pillar.trim().is_empty() { "Sin pilar".to_string() } else { x.pillar.trim().to_string() };
        match counts.iter_mut().find(|(l, _)| *l == k) {
            Some((_, n)) => *n += 1,
            None => counts.push((k, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    let body: AnyElement = if counts.is_empty() {
        hub_empty(IconName::Bookmark, "Sin pilares este mes", "Ponle un pilar a cada publicación para ver de qué hablas más.", None, p).into_any_element()
    } else {
        let n = if shown.density().is_expanded() { 2 } else { 1 };
        let mut cols = widget_columns(n, Space::Xl).px_2();
        for part in counts.chunks(shown.limit() + 2).take(n as usize) {
            cols = cols.child(bars(part.to_vec(), p.warning, p));
        }
        cols.into_any_element()
    };
    widget_pro("Pilares", Some("De qué habla el mes".into()), None, true, body, p)
}

fn cadence_widget(app: &SchwarckApp, h: &mk::Hub, p: Palette) -> Div {
    let target: f64 = app.snapshot.brands.iter().filter(|b| app.mk.brand == "all" || b.id == app.mk.brand).map(|b| b.cadence).sum();
    let top = h.week_posts.iter().copied().fold(target.max(1.0), f64::max) as f32;
    let mut chart = div().w_full().flex_1().min_h(px(120.0)).flex().items_end().gap(px(8.0)).relative();
    for (i, n) in h.week_posts.iter().enumerate() {
        let met = target > 0.0 && *n >= target;
        chart = chart.child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .items_center()
                .gap(px(4.0))
                .child(div().text_xs().text_color(p.muted).child(format!("{}", *n as i64)))
                .child(div().w_full().h(gpui::relative((*n as f32 / top).max(0.04))).rounded(px(6.0)).bg(if i + 1 == h.week_posts.len() { p.accent } else if met { p.success } else { p.surface_tertiary })),
        );
    }
    let note = if target > 0.0 { format!("Cadencia: {} por semana entre las marcas", target as i64) } else { "Ponle cadencia a tus marcas para comparar".to_string() };
    widget_pro("Ritmo", Some("Publicadas por semana".into()), None, false, div().flex_1().flex().flex_col().gap(px(10.0)).child(chart).child(div().text_xs().text_color(p.muted).child(note)), p)
}

/* ── Claude ────────────────────────────────────────────────────────────── */

fn claude_widget(app: &SchwarckApp, shown: &Shown, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let month = &today[..7];
    let by_claude: Vec<&Post> = app.snapshot.posts.iter().filter(|x| x.extra.get("origin").and_then(serde_json::Value::as_str) == Some("claude")).collect();
    let this_month = by_claude.iter().filter(|x| x.date.starts_with(month)).count();
    let connected = app.neg.health.as_ref().and_then(|r| r.negocio_mcp.as_ref()).is_some();
    let status = if connected { ("Conectado", Tone::Success) } else { ("Sin comprobar", Tone::Default) };
    let wide = shown.density().is_expanded();
    let body = div()
        .flex_1()
        .flex()
        .when(wide, |d| d.items_center().justify_between())
        .when(!wide, |d| d.flex_col().items_start().justify_between())
        .gap(px(12.0))
        .px(px(6.0))
        .child(div().flex().items_center().gap(px(8.0)).child(hero_chip(status.0, status.1, ChipVariant::Soft, None, false, p)))
        .child(div().flex().items_baseline().gap(px(6.0)).child(div().text_size(px(28.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(this_month.to_string())).child(div().text_sm().text_color(p.muted).child("cargadas por Claude este mes")))
        .child(div().text_xs().text_color(p.muted).child(format!("{} en total. Entran como Idea o Guion y las sigues tú.", by_claude.len())))
        .child(hero_button_icon("mk-hub-claude", IconName::Sparkles, "Conectar Claude", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_open_claude(cx))));
    widget_pro("Claude", Some("Tu calendario con Claude".into()), None, false, body, p)
}

/* ── Piezas comunes ────────────────────────────────────────────────────── */

/// Vacío dentro de un widget: el icono en un círculo, el título, una línea y la acción.
fn hub_empty(ico: IconName, title: &str, text: &str, action: Option<AnyElement>, p: Palette) -> Div {
    div()
        .w_full()
        .py(px(24.0))
        .px(px(16.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .text_center()
        .child(div().size(px(40.0)).rounded_full().bg(p.surface_secondary).flex().items_center().justify_center().child(icon(ico, 18.0, p.muted)))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.to_string()))
        .child(div().max_w(px(300.0)).text_xs().text_color(p.muted).child(text.to_string()))
        .children(action.map(|a| div().pt(px(6.0)).child(a)))
}

/// El pie de un widget de lista: el recuento a la izquierda y «+ Algo» a la derecha. Va al fondo
/// aunque el widget se estire para igualar a su vecino (`list_body`).
fn foot(text: String, action: AnyElement, p: Palette) -> Div {
    div()
        .mt_auto()
        .px(px(6.0))
        .pt(px(8.0))
        .border_t_1()
        .border_color(p.separator)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(div().min_w(px(0.0)).truncate().text_xs().text_color(p.muted).child(text))
        .child(action)
}

/// El cuerpo de un widget de lista: las filas arriba y el pie abajo del todo.
fn list_body(id: &'static str, lines: usize, cols: u16, rows: Vec<AnyElement>, foot: Div) -> Div {
    div().size_full().flex_1().flex().flex_col().gap_token(Space::S).child(FillRows::new(id, lines).columns(cols).children(rows)).child(foot)
}

/// Una fila pulsable de lista dentro de un widget.
fn hub_row(id: String, p: Palette) -> gpui::Stateful<Div> {
    div().id(ElementId::Name(id.into())).relative().w_full().rounded(px(16.0)).px(px(8.0)).py(px(8.0)).pressable(Some(p.surface_secondary), 16.0, p)
}

fn title_or(x: &Post) -> String {
    if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() }
}

/// Los días de `today` a `day` (negativo si ya pasó).
fn days_until(today: &str, day: &str) -> Option<i64> {
    let a = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d").ok()?;
    let b = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    Some((b - a).num_days())
}

/// «Hoy», «Mañana» o «vie, 18 dic».
fn when_text(today: &str, day: &str) -> String {
    match days_until(today, day) {
        Some(0) => "Hoy".into(),
        Some(1) => "Mañana".into(),
        _ => weekday_date(day),
    }
}

/// La casilla de una pieza: su imagen si está guardada en este equipo, o su color.
fn tile_fill(app: &SchwarckApp, x: &Post, fallback: &str) -> (Hsla, Option<std::path::PathBuf>) {
    let color = hexc(if x.color.is_empty() { fallback } else { &x.color });
    let local = (!x.asset_url.is_empty()).then(|| app.local_copy_of(&x.asset_url)).flatten();
    (color, local)
}

/* ── Este mes ──────────────────────────────────────────────────────────── */

fn month_widget(h: &mk::Hub, size: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let spark = |v: &[f64]| if v.iter().any(|x| *x > 0.0) { v.to_vec() } else { Vec::new() };
    let cell = |id: &str, label: &'static str, value: String, sub: String, spark: Vec<f64>, view: &'static str| {
        let spec = KpiSpec { label, value, sub, tone: None, delta: None, spark, spark_color: None };
        kpi_cell(ElementId::Name(format!("mk-hub-kpi-{id}").into()), spec, true, p)
            .tip(format!("Ver {}", mk::VIEWS.iter().find(|(k, _)| *k == view).map(|(_, l)| *l).unwrap_or("")), p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_go_view(view, cx)))
            .into_any_element()
    };
    let cells = vec![
        cell("posts", "Publicaciones", h.posts.to_string(), format!("{} publicadas", h.published), spark(&h.week_posts), "calendario"),
        cell("reach", "Alcance", mk::big_num(h.reach), "De lo publicado este mes".into(), spark(&h.week_reach), "resultados"),
        cell("approve", "Por aprobar", h.to_approve.to_string(), "En guion o diseño".into(), Vec::new(), "tablero"),
        cell("camp", "Campañas en marcha", h.active_campaigns.to_string(), format!("{} gastado", money(h.spent, BASE_CURRENCY)), Vec::new(), "campanas"),
    ];
    kpi_group_cols("Este mes", None, cells, match size { "xl" => 4, "s" | "xs" => 1, _ => 2 }, p)
}

/* ── Campañas ──────────────────────────────────────────────────────────── */

/// «Quedan 12 días», «Empieza mañana»…
pub(crate) fn campaign_when(c: &Campaign, today: &str) -> String {
    let plural = |n: i64, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    if c.status == "active" {
        if c.end.is_empty() {
            return "Sin final".into();
        }
        return match days_until(today, &c.end) {
            Some(d) if d > 1 => format!("Quedan {}", plural(d, "día", "días")),
            Some(1) => "Queda 1 día".into(),
            Some(0) => "Termina hoy".into(),
            Some(_) => format!("Terminó el {}", short_date_es(&c.end)),
            None => String::new(),
        };
    }
    if c.start.is_empty() {
        return "Sin fecha".into();
    }
    match days_until(today, &c.start) {
        Some(d) if d > 1 => format!("Empieza en {}", plural(d, "día", "días")),
        Some(1) => "Empieza mañana".into(),
        Some(0) => "Empieza hoy".into(),
        Some(_) => format!("Debía empezar el {}", short_date_es(&c.start)),
        None => String::new(),
    }
}

fn campaign_row(app: &SchwarckApp, c: &Campaign, today: &str, compact: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let s = mk::campaign_stats(c, &app.snapshot.posts, &app.snapshot.leads);
    let b = brand_of(app, &c.brand_id);
    let color = if c.color.is_empty() { mk::CAMPAIGN_COLORS[0].to_string() } else { c.color.clone() };
    let share = if s.posts.is_empty() { 0.0 } else { s.published.len() as f32 / s.posts.len() as f32 };
    let leads_value = if s.target > 0.0 { format!("{}/{}", s.leads.len(), s.target as i64) } else { s.leads.len().to_string() };
    let leads_pct = if s.target > 0.0 { (s.leads.len() as f32 / s.target as f32).min(1.0) } else if s.leads.is_empty() { 0.0 } else { 1.0 };
    let sub: Vec<String> = [b.map(|b| b.name.clone()), Some(campaign_when(c, today))].into_iter().flatten().filter(|t| !t.is_empty()).collect();
    let figures = [
        ("Coste por lead", s.cpl.map(|v| money(v, &c.currency)).unwrap_or_else(|| "—".into()), false),
        ("Ventas", money(s.won_value, &c.currency), false),
        ("Retorno", mk::roi_text(s.roi), s.roi.is_some_and(|r| r < 0.0)),
    ];
    let id = c.id.clone();
    hub_row(format!("mk-hub-cmp-{}", c.id), p)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(crate::marks::mark_view(if c.icon.is_empty() { "i:flag" } else { &c.icon }, &crate::marks::letters("", &c.name), hexc(&color), 32.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if c.name.is_empty() { "Sin nombre".to_string() } else { c.name.clone() }))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub.join(" · "))),
                )
                .child(campaign_chip(&c.status, p)),
        )
        .child(
            widget_columns(if compact { 1 } else { 2 }, Space::M)
                .child(meter_row("Publicaciones", format!("{}/{}", s.published.len(), s.posts.len()), share, p.accent, p))
                .child(meter_row("Leads", leads_value, leads_pct, p.success, p)),
        )
        .child(div().flex().flex_wrap().gap_token(if compact { Space::S } else { Space::L }).text_xs().children(figures.into_iter().map(|(label, value, bad)| {
            div().flex().items_baseline().gap(px(4.0)).child(div().text_color(p.muted).child(label)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(if bad { p.danger } else { p.fg }).child(value))
        })))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_campaign(&id, cx)))
        .into_any_element()
}

fn campaigns_widget(app: &SchwarckApp, shown: &Shown, h: &mk::Hub, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let more = widget_more_link("mk-hub-more-cmp", "Campañas", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("campanas", cx))).into_any_element();
    let body: AnyElement = if h.campaigns.is_empty() {
        let action = hero_button_icon("mk-hub-cmp-new", IconName::Plus, "Nueva campaña", BtnVariant::Secondary, p)
            .on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx)))
            .into_any_element();
        hub_empty(IconName::Flag, "Sin campañas en marcha", "Una campaña junta las publicaciones y los leads de un objetivo: así sabes cuánto costó cada lead.", Some(action), p).into_any_element()
    } else {
        let planned = h.campaigns.len() - h.active_campaigns;
        let cols = shown.cards().min(h.campaigns.len().max(1) as u16);
        let rows: Vec<AnyElement> = h.campaigns.iter().take(FILL_MAX).map(|c| campaign_row(app, c, today, shown.density().is_compact(), p, cx)).collect();
        let add = hero_button_icon("mk-hub-cmp-add", IconName::Plus, "Campaña", BtnVariant::Tertiary, p)
            .on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx)))
            .into_any_element();
        list_body("mk-hub-cmp-rows", 2, cols, rows, foot(format!("{} en marcha · {} planificadas", h.active_campaigns, planned), add, p)).into_any_element()
    };
    widget_pro("Campañas", Some("En marcha y las que vienen".into()), Some(more), true, body, p)
}

/* ── Resultados ────────────────────────────────────────────────────────── */

fn results_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let period = mk::PERIODS.iter().find(|(k, _)| *k == app.mk.period).map(|(_, l)| *l).unwrap_or("Este mes");
    let d = mk::results(&app.snapshot.posts, &app.snapshot.leads, brand, app.mk.period, today);
    let more = widget_more_link("mk-hub-more-res", "Resultados", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("resultados", cx))).into_any_element();
    let note = |t: String| div().min_w(px(0.0)).truncate().text_xs().text_color(p.muted).child(t).into_any_element();
    let reach_extra = match d.delta_reach() {
        Some(v) => trend_chip(v, true, Some("frente al anterior"), p).into_any_element(),
        None => note(format!("{} publicadas", d.published.len())),
    };
    let eng_extra = note(if d.measured > 0 { format!("De {} con alcance", d.measured) } else { "Apunta el alcance".into() });
    let leads_extra = note(format!("{} {} de {}", d.won, if d.won == 1 { "ganado" } else { "ganados" }, d.leads));
    let figure = |label: &str, value: String, extra: AnyElement| {
        div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(4.0)).child(div().text_xs().text_color(p.muted).child(label.to_string())).child(sw_figure(value, 26.0, p.fg)).child(extra)
    };
    let wide = shown.density().is_expanded();
    let stacked = wide || shown.tight();
    let sep = || if stacked { separator_h(p).into_any_element() } else { div().w(px(1.0)).my(px(2.0)).bg(p.separator).into_any_element() };
    let figures = div()
        .when(!wide, |d| d.w_full())
        .when(wide, |d| d.flex_none().justify_around())
        .flex()
        .when(stacked, |d| d.flex_col())
        .items_stretch()
        .gap(px(12.0))
        .child(figure("Alcance", mk::big_num(d.reach), reach_extra))
        .child(sep())
        .child(figure("Interacción media", mk::pct_text(d.avg_eng), eng_extra))
        .child(sep())
        .child(figure("Leads de redes", d.social.to_string(), leads_extra));
    let best: AnyElement = if d.ranked.is_empty() {
        div().px(px(8.0)).py(px(6.0)).text_sm().text_color(p.muted).child("Ninguna publicada en este periodo.").into_any_element()
    } else {
        let mut list = FillRows::new("mk-hub-res-rows", 3);
        for (x, e, n) in d.ranked.iter().take(FILL_MAX) {
            let b = brand_of(app, &x.brand_id);
            let (color, local) = tile_fill(app, x, &mk::brand_color(b));
            let reach = x.metric("reach");
            let id = x.id.clone();
            let thumb = div().size(px(36.0)).flex_none().rounded(px(10.0)).overflow_hidden().bg(color).children(local.map(|l| gpui::StyledImage::object_fit(gpui::img(l), gpui::ObjectFit::Cover).size_full()));
            let right = if *n > 0 { format!("{} {}", n, if *n == 1 { "lead" } else { "leads" }) } else { mk::pct_text(*e) };
            list = list.child(
                hub_row(format!("mk-hub-best-{}", x.id), p)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(thumb)
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title_or(x)))
                            .child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", b.map(|b| b.name.clone()).unwrap_or_else(|| "Sin marca".into()), short_date_es(&x.date)))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(right))
                            .child(div().text_size(px(10.0)).text_color(p.muted).child(if reach > 0.0 { format!("{} alcance", mk::big_num(reach)) } else { "Sin alcance".into() })),
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))),
            );
        }
        list.into_any_element()
    };
    let mut body = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(14.0));
    body = body.child(div()
        .flex_1()
        .flex()
        .when(!wide, |d| d.flex_col())
        .gap_token(if wide { Space::Xl } else { Space::M })
        .child(figures)
        .child(div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(4.0)).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("LAS QUE MEJOR FUNCIONARON")).child(best)));
    if d.missing > 0 {
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(12.0))
                .bg(p.tone_soft_bg(Tone::Warning))
                .px(px(10.0))
                .py(px(8.0))
                .child(icon(IconName::TriangleExclamation, 14.0, p.tone_fg(Tone::Warning)))
                .child(div().text_xs().text_color(p.fg).child(if d.missing == 1 {
                    "1 publicada sin resultados apuntados: ábrela y apunta su alcance.".to_string()
                } else {
                    format!("{} publicadas sin resultados apuntados: ábrelas y apunta su alcance.", d.missing)
                })),
        );
    }
    widget_pro("Resultados", Some(period.into()), Some(more), false, body, p)
}

/* ── El visor del feed ─────────────────────────────────────────────────── */

/// Una píldora de elección (marca o campaña): negra la elegida, como los segmentos.
fn pick_pill(id: String, mark: Option<AnyElement>, label: String, active: bool, p: Palette) -> gpui::Stateful<Div> {
    let hover = p.surface_tertiary;
    div()
        .id(ElementId::Name(id.into()))
        .relative()
        .h(px(28.0))
        .max_w(px(180.0))
        .flex_none()
        .px(px(10.0))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .when(active, |d| d.bg(p.fg).text_color(p.bg))
        .when(!active, |d| d.bg(p.surface_secondary).text_color(p.fg).hover(move |s| s.bg(hover)))
        .children(mark)
        .child(div().min_w(px(0.0)).truncate().child(label))
        .pressable(None, 999.0, p)
}

fn feed_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let more = widget_more_link("mk-hub-more-feed", "Feed", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("feed", cx))).into_any_element();
    let Some(b) = feed_brand(app, brand) else {
        let action = hero_button_icon("mk-hub-feed-brand", IconName::Plus, "Nueva marca", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_new_brand(cx))).into_any_element();
        return widget_pro("Feed", None, Some(more), false, hub_empty(IconName::Picture, "Crea una marca primero", "El visor enseña cómo queda el perfil de cada marca con lo aprobado, lo programado y lo publicado.", Some(action), p), p);
    };
    let f = mk::feed(&app.snapshot.posts, &b.id, false, today);
    let camps = mk::feed_campaigns(&app.snapshot.campaigns, &f.grid, &b.id);
    let focus = app.mk.feed_campaign.clone().filter(|id| camps.iter().any(|c| c.id == *id));
    // De tres en tres, como en el perfil: dos filas en un widget bajo y tres o cinco en uno alto.
    let tiles = [6, 9, 15][(shown.rows as usize - 1).min(2)];
    let wide = !shown.density().is_compact();
    let color = mk::brand_color(Some(b));
    let handle = if b.handle.is_empty() { b.name.clone() } else { b.handle.clone() };
    let handle = handle.trim_start_matches('@').to_string();
    let mut body = div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(12.0));

    // Las marcas (solo con «Todas las marcas» arriba: si no, manda la elegida).
    let brands = mk::sorted_brands(&app.snapshot.brands);
    if brand == "all" && brands.len() > 1 {
        let pills: Vec<AnyElement> = brands
            .iter()
            .map(|x| {
                let pick = x.id.clone();
                pick_pill(format!("mk-hub-fb-{}", x.id), Some(brand_mark(Some(x), 16.0, 5.0).into_any_element()), x.name.clone(), x.id == b.id, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.mk.feed_brand = pick.clone();
                        this.mk.feed_campaign = None;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        body = body.child(div().flex().flex_wrap().gap(px(6.0)).children(pills));
    }

    // El perfil, como en el teléfono.
    let ink = color_from_hex(0x111111);
    let soft = color_from_hex(0x737373);
    let line = color_from_hex(0xdbdbdb);
    let ring_mark = div().flex_none().rounded_full().p(px(2.0)).bg(linear_gradient(45.0, linear_color_stop(color_from_hex(0xf9ce34), 0.0), linear_color_stop(color_from_hex(0x6228d7), 1.0))).child(
        div().rounded_full().bg(gpui::white()).p(px(2.0)).child(brand_mark(Some(b), 44.0, 22.0)),
    );
    let stats = div().grid().grid_cols(3).flex_1().min_w(px(0.0)).text_size(px(10.0)).line_height(px(12.0)).text_color(ink).children(
        [(f.grid.len().to_string(), "publicaciones"), (if b.followers > 0.0 { mk::big_num(b.followers) } else { "—".into() }, "seguidores"), (f.this_month.len().to_string(), "este mes")]
            .into_iter()
            .map(|(n, l)| div().flex().flex_col().items_center().child(div().text_sm().font_weight(FontWeight::BOLD).child(n)).child(l)),
    );
    let grid: AnyElement = if f.grid.is_empty() {
        div().flex_1().flex().items_center().justify_center().px(px(20.0)).py(px(36.0)).text_center().text_xs().text_color(soft).child("Aquí salen las aprobadas, programadas y publicadas.").into_any_element()
    } else {
        let mut g = div().grid().grid_cols(3).gap(px(2.0));
        for x in f.grid.iter().take(tiles) {
            let (tile_color, local) = tile_fill(app, x, &color);
            let dim = focus.as_ref().is_some_and(|cid| x.campaign_id != *cid);
            let id = x.id.clone();
            let mut tile = div()
                .id(ElementId::Name(format!("mk-hub-tile-{}", x.id).into()))
                .relative()
                .w_full()
                .aspect_ratio(4.0 / 5.0)
                .overflow_hidden()
                .bg(tile_color)
                .cursor_pointer()
                .when(dim, |d| d.opacity(0.22));
            let has_image = local.is_some();
            if let Some(l) = local {
                tile = tile.child(div().absolute().inset_0().child(gpui::StyledImage::object_fit(gpui::img(l), gpui::ObjectFit::Cover).size_full()));
            }
            let caption = div().absolute().left_0().right_0().bottom_0().px(px(6.0)).pt(px(14.0)).pb(px(6.0)).child(
                div().line_clamp(2).text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).line_height(px(12.0)).text_color(gpui::white()).child(x.title.clone()),
            );
            tile = tile.child(if has_image { caption.bg(linear_gradient(180.0, linear_color_stop(gpui::black().opacity(0.0), 0.0), linear_color_stop(gpui::black().opacity(0.55), 1.0))) } else { caption });
            if x.status != "publicado" {
                tile = tile.child(
                    div().absolute().top(px(5.0)).left(px(5.0)).rounded(px(4.0)).bg(gpui::black().opacity(0.55)).px(px(4.0)).text_size(px(9.0)).text_color(gpui::white()).child(short_date_es(&x.date)),
                );
            }
            if !x.format.is_empty() && x.format != "imagen" {
                tile = tile.child(
                    div()
                        .absolute()
                        .top(px(5.0))
                        .right(px(5.0))
                        .rounded(px(4.0))
                        .bg(gpui::black().opacity(0.5))
                        .px(px(4.0))
                        .text_size(px(8.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::white())
                        .child(mk::format_label(&x.format).to_uppercase()),
                );
            }
            let tip = format!("{} · {}", title_or(x), mk::status_label(&x.status));
            g = g.child(tile.tip(tip, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))).pressable(None, 0.0, p));
        }
        g.into_any_element()
    };
    let phone = div().flex_1().min_w(px(0.0)).max_w(px(420.0)).flex().flex_col().rounded(px(30.0)).bg(Palette::ink_dark()).p_token(Space::S).shadow(p.surface_shadow()).child(
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .overflow_hidden()
            .rounded(px(24.0))
            .bg(gpui::white())
            .text_color(ink)
            .child(div().pt(px(12.0)).flex().justify_center().text_size(px(12.0)).font_weight(FontWeight::BOLD).child(handle.clone()))
            .child(div().flex().items_center().gap(px(14.0)).px(px(12.0)).child(ring_mark).child(stats))
            .child(
                div()
                    .px(px(12.0))
                    .flex()
                    .flex_col()
                    .text_size(px(11.0))
                    .child(div().font_weight(FontWeight::BOLD).child(b.name.clone()))
                    .when(!b.industry.is_empty(), |d| d.child(div().truncate().text_color(soft).child(b.industry.clone()))),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .border_t_1()
                    .border_color(line)
                    .text_size(px(10.0))
                    .text_color(soft)
                    .child(div().border_t_2().border_color(ink).py(px(6.0)).flex().justify_center().font_weight(FontWeight::SEMIBOLD).text_color(ink).child("Publicaciones"))
                    .child(div().py(px(6.0)).flex().justify_center().child("Reels")),
            )
            .child(grid)
            // La barra de abajo del teléfono: deja sitio a las esquinas, que GPUI no recorta.
            .child(div().flex_none().h_5().flex().items_center().justify_center().child(div().w_24().h_1().rounded_full().bg(line))),
    );
    let mut phone = Some(phone);
    if !wide {
        body = body.children(phone.take());
    }

    // Resaltar las piezas de una campaña.
    if !camps.is_empty() {
        let mut pills: Vec<AnyElement> = vec![pick_pill("mk-hub-fc-all".into(), None, "Todo el feed".into(), focus.is_none(), p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.mk.feed_campaign = None;
                cx.notify();
            }))
            .into_any_element()];
        for c in camps.iter().take(4) {
            let pick = c.id.clone();
            let dot = div().size(px(8.0)).flex_none().rounded_full().bg(hexc(if c.color.is_empty() { mk::CAMPAIGN_COLORS[0] } else { &c.color })).into_any_element();
            let active = focus.as_deref() == Some(c.id.as_str());
            pills.push(
                pick_pill(format!("mk-hub-fc-{}", c.id), Some(dot), if c.name.is_empty() { "Sin nombre".into() } else { c.name.clone() }, active, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.mk.feed_campaign = if this.mk.feed_campaign.as_deref() == Some(pick.as_str()) { None } else { Some(pick.clone()) };
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let hint = match &focus {
            Some(cid) if !f.grid.iter().take(tiles).any(|x| x.campaign_id == *cid) => "Ninguna pieza de esta campaña entre las que se ven.",
            _ => "Resalta las piezas de una campaña",
        };
        body = body.child(div().flex().flex_col().gap(px(6.0)).child(div().text_xs().text_color(p.muted).child(hint)).child(div().flex().flex_wrap().gap(px(6.0)).children(pills)));
    }

    // La próxima que sale; con sitio, las siguientes.
    if wide && !f.next.is_empty() {
        let rows: Vec<AnyElement> = f.next.iter().take(shown.limit()).map(|x| next_row(app, x, today, false, false, p, cx)).collect();
        body = body.child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("LO PRÓXIMO DE ESTA MARCA")).child(div().flex().flex_col().children(rows));
    } else {
        let next = match f.next.first() {
            Some(x) => format!("La próxima: {} · {}", title_or(x), when_text(today, &x.date)),
            None => "Nada programado para esta marca.".into(),
        };
        body = body.child(div().px(px(4.0)).truncate().text_xs().text_color(p.muted).child(next));
    }
    let body = match phone {
        Some(phone) => div().flex_1().flex().gap_token(Space::Xl).child(phone).child(body),
        None => body,
    };
    let desc = if b.handle.trim().is_empty() { "Cómo se ve el perfil".to_string() } else { format!("@{} · cómo se ve el perfil", b.handle.trim().trim_start_matches('@')) };
    widget_pro("Feed", Some(desc.into()), Some(more), false, body, p)
}

/* ── Marcas ────────────────────────────────────────────────────────────── */

fn brand_row(app: &SchwarckApp, b: &Brand, today: &str, wide: bool, tight: bool, selected: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let pulse = mk::brand_pulse(b, &app.snapshot.posts, &app.snapshot.leads, today);
    let color = hexc(&mk::brand_color(Some(b)));
    let mut sub: Vec<String> = Vec::new();
    if !b.handle.is_empty() {
        sub.push(b.handle.clone());
    }
    if b.followers > 0.0 {
        sub.push(format!("{} seguidores", mk::big_num(b.followers)));
    }
    if let Some(d) = &pulse.last_published {
        sub.push(format!("última el {}", short_date_es(d)));
    }
    let week_value = if b.cadence > 0.0 { format!("{} de {}", pulse.week, schwarck_core::models::js_number(b.cadence)) } else { pulse.week.to_string() };
    let ratio = pulse.week_ratio(b.cadence).unwrap_or(if pulse.week > 0 { 1.0 } else { 0.0 });
    let week = div()
        .w(px(if wide { 168.0 } else if tight { 64.0 } else { 120.0 }))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().flex().justify_between().text_xs().children((!tight).then(|| div().text_color(p.muted).child("Esta semana"))).child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(week_value)))
        .child(div().w_full().h(px(6.0)).rounded_full().bg(p.surface_tertiary).child(animate_fill(format!("mk-hub-wk-{}", b.id), ratio, div().h_full().rounded_full().bg(color))));
    let stat = |value: String, label: &str| div().w(px(68.0)).flex_none().flex().flex_col().items_end().child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(value)).child(div().text_size(px(10.0)).text_color(p.muted).child(label.to_string()));
    let id = b.id.clone();
    hub_row(format!("mk-hub-brand-{}", b.id), p)
        .flex()
        .items_center()
        .gap(px(12.0))
        .when(selected, |d| d.bg(p.surface_secondary))
        .child(brand_mark(Some(b), 36.0, 10.0))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(b.name.clone()))
                .child(div().truncate().text_xs().text_color(p.muted).child(if sub.is_empty() { "Completa sus datos".to_string() } else { sub.join(" · ") })),
        )
        .child(week)
        .when(wide, |d| d.child(stat(pulse.upcoming.to_string(), "por publicar")).child(stat(pulse.leads_month.to_string(), "leads del mes")))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_brand(&id, cx)))
        .into_any_element()
}

fn brands_widget(app: &SchwarckApp, shown: &Shown, brand: &str, today: &str, wide: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let more = widget_more_link("mk-hub-more-brands", "Marcas", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("marcas", cx))).into_any_element();
    let list = mk::sorted_brands(&app.snapshot.brands);
    let add = |id: &str, label: &str, variant: BtnVariant, cx: &mut Context<SchwarckApp>| {
        hero_button_icon(ElementId::Name(id.to_string().into()), IconName::Plus, label.to_string(), variant, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_new_brand(cx))).into_any_element()
    };
    let body: AnyElement = if list.is_empty() {
        let action = add("mk-hub-brand-new", "Nueva marca", BtnVariant::Secondary, cx);
        hub_empty(IconName::Palette, "Todavía no hay marcas", "Cada marca guarda su tono, sus colores, su público y su cadencia de publicación.", Some(action), p).into_any_element()
    } else {
        let rows: Vec<AnyElement> = list.iter().map(|b| brand_row(app, b, today, wide && shown.columns() == 1, shown.tight(), brand == b.id, p, cx)).collect();
        let paced = list.iter().filter(|b| b.cadence > 0.0).count();
        let behind = list
            .iter()
            .filter(|b| b.cadence > 0.0 && (mk::brand_pulse(b, &app.snapshot.posts, &app.snapshot.leads, today).week as f64) < b.cadence)
            .count();
        let count = if list.len() == 1 { "1 marca".to_string() } else { format!("{} marcas", list.len()) };
        let text = if paced == 0 {
            format!("{count} · ninguna con cadencia apuntada")
        } else if behind == 0 {
            format!("{count} · al día con su cadencia")
        } else {
            format!("{} por debajo de su cadencia esta semana", if behind == 1 { "1 marca".to_string() } else { format!("{behind} marcas") })
        };
        let action = add("mk-hub-brand-add", "Marca", BtnVariant::Tertiary, cx);
        list_body("mk-hub-brand-rows", shown.lines(), shown.columns(), rows, foot(text, action, p).debug_selector(|| "mk-hub-brands-foot".into())).into_any_element()
    };
    widget_pro("Marcas", Some("Su semana frente a la cadencia".into()), Some(more), true, body, p)
}

/* ── Lo próximo ────────────────────────────────────────────────────────── */

fn next_row(app: &SchwarckApp, x: &Post, today: &str, late: bool, tight: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    const WD: [&str; 7] = ["LUN", "MAR", "MIÉ", "JUE", "VIE", "SÁB", "DOM"];
    let (wd, day) = match chrono::NaiveDate::parse_from_str(&x.date, "%Y-%m-%d") {
        Ok(d) => {
            use chrono::Datelike;
            (WD[d.weekday().num_days_from_monday() as usize], d.day().to_string())
        }
        Err(_) => ("", String::new()),
    };
    let is_today = x.date == today;
    let tint = if late {
        p.danger
    } else if is_today {
        p.accent
    } else {
        p.fg
    };
    let date_box = div()
        .w(px(42.0))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .rounded(px(12.0))
        .py(px(4.0))
        .bg(if late { p.tone_soft_bg(Tone::Danger) } else { p.surface_secondary })
        .child(div().text_size(px(9.0)).font_weight(FontWeight::SEMIBOLD).text_color(if late { p.danger } else { p.muted }).child(wd))
        .child(div().text_size(px(16.0)).line_height(px(18.0)).font_weight(FontWeight::BOLD).text_color(tint).child(day));
    let b = brand_of(app, &x.brand_id);
    let mut sub: Vec<String> = Vec::new();
    if late {
        sub.push("Atrasada: márcala como publicada o cambia la fecha".into());
    } else {
        sub.push(when_text(today, &x.date));
        if !x.time.is_empty() {
            sub.push(x.time.clone());
        }
        if !x.format.is_empty() {
            sub.push(mk::format_label(&x.format));
        }
    }
    let id = x.id.clone();
    hub_row(format!("mk-hub-next-{}", x.id), p)
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(date_box)
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().size(px(8.0)).flex_none().rounded_full().bg(hexc(&mk::brand_color(b))))
                        .child(div().min_w(px(0.0)).truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title_or(x))),
                )
                .child(div().truncate().text_xs().text_color(if late { p.danger } else { p.muted }).child(sub.join(" · "))),
        )
        .children((!tight).then(|| post_status_chip(&x.status, p)))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx)))
        .into_any_element()
}

fn next_widget(app: &SchwarckApp, shown: &Shown, h: &mk::Hub, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let more = widget_more_link("mk-hub-more-cal", "Calendario", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("calendario", cx))).into_any_element();
    let new_post = |id: &str, label: &str, variant: BtnVariant, cx: &mut Context<SchwarckApp>| {
        hero_button_icon(ElementId::Name(id.to_string().into()), IconName::Plus, label.to_string(), variant, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_new_post(None, None, None, None, cx))).into_any_element()
    };
    let body: AnyElement = if h.next.is_empty() && h.late.is_empty() {
        let action = new_post("mk-hub-next-new", "Nueva publicación", BtnVariant::Secondary, cx);
        hub_empty(IconName::Calendar, "Nada programado", "Planifica la próxima publicación y aquí verás lo que sale en los próximos días.", Some(action), p).into_any_element()
    } else {
        let late: Vec<&Post> = h.late.iter().copied().take(2).collect();
        let room = FILL_MAX - late.len();
        let mut rows: Vec<AnyElement> = late.iter().map(|x| next_row(app, x, today, true, shown.tight(), p, cx)).collect();
        rows.extend(h.next.iter().take(room).map(|x| next_row(app, x, today, false, shown.tight(), p, cx)));
        let week_end = add_days_iso(today, 6);
        let this_week = h.next.iter().filter(|x| x.date <= week_end).count();
        let text = match (h.late.len(), this_week) {
            (0, 0) => "Nada en los próximos 7 días".to_string(),
            (0, n) => format!("{n} en los próximos 7 días"),
            (l, n) => format!("{} · {n} en los próximos 7 días", if l == 1 { "1 atrasada".to_string() } else { format!("{l} atrasadas") }),
        };
        let action = new_post("mk-hub-next-add", "Publicación", BtnVariant::Tertiary, cx);
        list_body("mk-hub-next-rows", shown.lines(), shown.columns(), rows, foot(text, action, p).debug_selector(|| "mk-hub-next-foot".into())).into_any_element()
    };
    widget_pro("Lo próximo", Some("Lo que sale en los próximos días".into()), Some(more), true, body, p)
}
