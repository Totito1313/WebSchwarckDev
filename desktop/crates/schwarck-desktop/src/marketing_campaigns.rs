//! Marketing › Campañas: la lista y la ficha. De cada campaña se ve qué busca, a qué página lleva,
//! de qué día a qué día va y si va al día, las publicaciones y los anuncios que tiene dentro, los que
//! se quedaron fuera, los leads que trajo, lo gastado y lo que le falta. Las cuentas están en
//! `schwarck_core::campaigns` y `schwarck_core::marketing`.

use crate::marketing_hub::campaign_when;
use crate::marketing_view::{brand_of, hexc, meter_row, post_status_chip, weekday_date};
use crate::shared::{MenuChoice, cb0, copy_menu_button, count_tabs, count_text, fill_grid, more_menu, photo_fill, split_menu, stat, status_menu};
use crate::{ConfirmDelete, ModalKind, SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Corners, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::campaigns::{self, Gap, GapKind, Pace};
use schwarck_core::marketing::{self as mk};
use schwarck_core::models::{BASE_CURRENCY, Campaign, CampaignAd, CampaignPlan, Lead, Post, date_text_es, money, now_iso, short_date_es, today_iso};
use schwarck_core::pages_io::host_of;
use schwarck_ui::*;
use std::collections::BTreeMap;

/// Los estados de una campaña para su menú.
const CAMPAIGN_STATES: [(&str, &str, Tone); 4] = [
    ("planned", "Planificada", Tone::Default),
    ("active", "En marcha", Tone::Accent),
    ("paused", "En pausa", Tone::Warning),
    ("done", "Terminada", Tone::Success),
];

/// Los de un anuncio (`campaigns::AD_STATUS`, con su color).
const AD_STATES: [(&str, &str, Tone); 4] = [("draft", "Preparado", Tone::Default), ("active", "En circulación", Tone::Accent), ("paused", "En pausa", Tone::Warning), ("done", "Terminado", Tone::Success)];

/// Cuántas publicaciones de fuera se enseñan antes de «Ver todas».
const OUTSIDE: usize = 6;

/* ── Piezas de una campaña ──────────────────────────────────────────────── */

pub(crate) fn campaign_name(c: &Campaign) -> String {
    if c.name.is_empty() { "Sin nombre".into() } else { c.name.clone() }
}

pub(crate) fn campaign_color(c: &Campaign) -> Hsla {
    hexc(if c.color.is_empty() { mk::CAMPAIGN_COLORS[0] } else { &c.color })
}

/// Su icono o su imagen sobre su color.
pub(crate) fn campaign_mark(c: &Campaign, side: f32) -> AnyElement {
    crate::marks::mark_view(if c.icon.is_empty() { "i:flag" } else { &c.icon }, &crate::marks::letters("", &c.name), campaign_color(c), side).into_any_element()
}

fn currency(c: &Campaign) -> &str {
    if c.currency.is_empty() { BASE_CURRENCY } else { &c.currency }
}

fn status_key(c: &Campaign) -> &str {
    if c.status.is_empty() { "planned" } else { &c.status }
}

/// Distintivo de plataforma (`Meta Ads`, `Google Ads`, `TikTok Ads`, `Orgánica`, …).
pub(crate) fn platform_badge(c: &Campaign, p: Palette) -> Option<Div> {
    let key = campaigns::inferred_platform(c);
    let label = campaigns::platform_label(key);
    if label.is_empty() {
        return None;
    }
    let (tone, ico) = match key {
        "meta" => (Tone::Accent, IconName::Megaphone),
        "google" => (Tone::Success, IconName::Globe),
        "tiktok" => (Tone::Purple, IconName::CirclePlay),
        "linkedin" => (Tone::Accent, IconName::Briefcase),
        "organic" => (Tone::Success, IconName::Sparkles),
        _ => (Tone::Default, IconName::Flag),
    };
    Some(hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, Some(ico), false, p))
}

/// Distintivo del tipo de campaña (`De pago`, `Orgánica`, `Lanzamiento`, `Testing`, …).
pub(crate) fn kind_badge(c: &Campaign, p: Palette) -> Option<Div> {
    let label = campaigns::campaign_kind_label(&c.campaign_type);
    if label.is_empty() {
        return None;
    }
    let tone = match c.campaign_type.as_str() {
        "paid" => Tone::Warning,
        "launch" => Tone::Purple,
        "evergreen" => Tone::Success,
        "testing" => Tone::Accent,
        _ => Tone::Default,
    };
    Some(hero_chip_sized(label, tone, ChipVariant::Secondary, ChipSize::Sm, None, false, p))
}

fn budget_text(c: &Campaign) -> String {
    if c.budget <= 0.0 {
        return "Sin poner".into();
    }
    let base = money(c.budget, currency(c));
    match c.budget_type.as_str() {
        "daily" => format!("{base} / día"),
        "lifetime" => format!("{base} total"),
        _ => base,
    }
}

fn opt_money(v: Option<f64>, cur: &str) -> String {
    v.filter(|x| *x > 0.0).map(|x| money(x, cur)).unwrap_or_else(|| "—".into())
}

fn opt_num(v: f64) -> String {
    if v > 0.0 { mk::big_num(v) } else { "—".into() }
}

/// El estado de la campaña, que se cambia en su sitio.
fn campaign_status(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let id = c.id.clone();
    status_menu(app, format!("cmp-{}", c.id), status_key(c), &CAMPAIGN_STATES, move |this, k, cx| this.mk_set_campaign_status(&id, k, cx), p, cx)
}

/// Las piezas que lleva: las de su plan o, si ya hay más, las que existen.
fn pieces(c: &Campaign, s: &mk::CampaignStats) -> usize {
    c.plan.formats.values().map(|n| *n as usize).sum::<usize>().max(s.posts.len())
}

/// Lo avanzado: publicaciones, leads/resultados y, si se sabe, lo gastado. Lo mismo en la tarjeta,
/// en la ficha y en el widget del Resumen.
pub(crate) fn campaign_meters(c: &Campaign, s: &mk::CampaignStats, p: Palette) -> Vec<Div> {
    let share = |n: f64, of: f64| if of > 0.0 { (n / of).min(1.0) as f32 } else if n > 0.0 { 1.0 } else { 0.0 };
    let eff = campaigns::effective_metrics(c);
    let mut out = Vec::new();
    let goal = pieces(c, s);
    if goal > 0 || !eff.has_paid_data {
        out.push(meter_row("Publicaciones", format!("{}/{goal}", s.published.len()), share(s.published.len() as f64, goal as f64), p.accent, p));
    }
    if eff.results > 0.0 && s.leads.is_empty() {
        let lbl = campaigns::result_indicator_label(&eff.result_indicator);
        let value = if s.target > 0.0 { format!("{}/{}", mk::big_num(eff.results), s.target as i64) } else { mk::big_num(eff.results) };
        out.push(meter_row(&lbl, value, share(eff.results, s.target), p.success, p));
    } else {
        out.push(meter_row("Leads", if s.target > 0.0 { format!("{}/{}", s.leads.len(), s.target as i64) } else { s.leads.len().to_string() }, share(s.leads.len() as f64, s.target), p.success, p));
    }
    if c.budget > 0.0 || eff.spent > 0.0 {
        let is_daily = c.budget_type == "daily";
        let over = !is_daily && c.budget > 0.0 && eff.spent > c.budget;
        let value = if c.budget > 0.0 {
            if is_daily {
                format!("{} ({}/día)", money(eff.spent, currency(c)), money(c.budget, currency(c)))
            } else {
                format!("{} de {}", money(eff.spent, currency(c)), money(c.budget, currency(c)))
            }
        } else {
            money(eff.spent, currency(c))
        };
        let pct = if is_daily { if eff.spent > 0.0 { 1.0 } else { 0.0 } } else { share(eff.spent, c.budget) };
        out.push(meter_row("Gastado", value, pct, if over { p.danger } else { p.warning }, p));
    }
    out
}

/// «Al día», «2 por detrás»… con su color.
fn pace_text(pace: Pace) -> (String, Tone) {
    match pace {
        Pace::NoDates => ("Sin fechas".into(), Tone::Default),
        Pace::Upcoming(1) => ("Empieza mañana".into(), Tone::Default),
        Pace::Upcoming(n) => (format!("Empieza en {n} días"), Tone::Default),
        Pace::OnTrack => ("Al día".into(), Tone::Success),
        Pace::Behind(n) => (format!("{} por detrás", count_text(n, "pieza", "piezas")), Tone::Warning),
        Pace::Ended(0) => ("Terminó".into(), Tone::Default),
        Pace::Ended(n) => (format!("Terminó con {n} sin publicar"), Tone::Danger),
        Pace::Complete => ("Todo publicado".into(), Tone::Success),
    }
}

fn pace_chip(pace: Pace, p: Palette) -> Div {
    let (text, tone) = pace_text(pace);
    hero_chip_sized(text, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p)
}

/// De su inicio a su final, con hoy y cada publicación en su día.
fn campaign_span(c: &Campaign, pr: &campaigns::Progress, posts: &[Post], p: Palette) -> Option<SpanBar> {
    let now = pr.time?;
    let caption = match pr.pace {
        Pace::Upcoming(_) => count_text(pr.days as usize, "día", "días"),
        _ if now >= 1.0 => format!("Duró {}", count_text(pr.days as usize, "día", "días")),
        _ => format!("Día {} de {}", pr.day, pr.days),
    };
    Some(SpanBar::new(short_date_es(&c.start), short_date_es(&c.end), now, campaign_color(c), p).caption(caption).marks(campaigns::marks(c, posts)))
}

fn money_facts(c: &Campaign, s: &mk::CampaignStats) -> Vec<(SharedString, SharedString, Option<Tone>)> {
    let eff = campaigns::effective_metrics(c);
    let cur = currency(c);
    if eff.has_paid_data && (eff.spent > 0.0 || eff.impressions > 0.0 || eff.results > 0.0) {
        let res_label: SharedString = campaigns::result_indicator_label(&eff.result_indicator).into();
        return vec![
            (res_label, opt_num(eff.results).into(), None),
            ("Coste/res.".into(), opt_money(eff.cost_per_result, cur).into(), None),
            ("Impresiones".into(), opt_num(eff.impressions).into(), None),
            ("CPC enlace".into(), opt_money(eff.cpc, cur).into(), None),
        ];
    }
    vec![
        ("Coste por lead".into(), s.cpl.map(|v| money(v, cur)).unwrap_or_else(|| "—".into()).into(), None),
        ("Ventas".into(), money(s.won_value, cur).into(), None),
        ("Retorno".into(), mk::roi_text(s.roi).into(), s.roi.map(|r| if r < 0.0 { Tone::Danger } else { Tone::Success })),
    ]
}

/// El enlace: su sitio, que se abre al tocarlo.
fn link_button(id: impl Into<SharedString>, url: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (id, open): (SharedString, String) = (id.into(), url.to_string());
    button(ElementId::Name(id), host_of(url), BtnVariant::Tertiary, BtnSize::Sm, Some(IconName::Link), Some(IconName::ArrowUpRightFromSquare), false, false, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |_this, _ev, _w, cx| {
            cx.stop_propagation();
            cx.open_url(&open);
        }))
        .into_any_element()
}

/// La portada de una publicación en pequeño: su imagen o su color.
fn post_tile(app: &SchwarckApp, x: &Post, side: f32) -> Div {
    let color = if x.color.is_empty() { mk::brand_color(brand_of(app, &x.brand_id)) } else { x.color.clone() };
    let r = Radius::Control.f32();
    let cover = x.cover_uri().unwrap_or_default();
    div()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(r))
        .bg(hexc(&color))
        .child(photo_fill(app, &cover, Corners::all(px(r))).unwrap_or_else(|| icon(if x.format == "video" || x.format == "reel" { IconName::CirclePlay } else { IconName::Picture }, 16.0, gpui::white()).into_any_element()))
}

fn post_name(x: &Post) -> String {
    if x.title.is_empty() { "Sin título".into() } else { x.title.clone() }
}

/* ── La lista ───────────────────────────────────────────────────────────── */

fn of_brand<'a>(app: &'a SchwarckApp, brand: &str) -> Vec<&'a Campaign> {
    mk::sorted_campaigns(&app.snapshot.campaigns).into_iter().filter(|c| brand == "all" || c.brand_id == brand).collect()
}

/// A la derecha de las vistas de Marketing: en qué estado están las que se ven, importar CSV de Meta y «Nueva campaña».
pub(crate) fn list_actions(app: &SchwarckApp, brand: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let all = of_brand(app, brand);
    let n = |k: &str| Some(all.iter().filter(|c| status_key(c) == k).count());
    let tabs = count_tabs(
        app,
        "mk-cmp-tabs",
        [
            ("all", None, "Todas", Some(all.len())),
            ("active", None, "En marcha", n("active")),
            ("paused", None, "En pausa", n("paused")),
            ("planned", None, "Planificadas", n("planned")),
            ("done", None, "Terminadas", n("done")),
        ],
        app.mk.camp_tab,
        |this, k, _cx| this.mk.camp_tab = k,
        p,
        cx,
    );
    let import = hero_button_md("mk-cmp-csv", Some(IconName::ArrowUpFromLine), "Importar Meta CSV", BtnVariant::Tertiary, p)
        .on_click(cx.listener(|this, _ev, window, cx| this.mk_import_meta_csv(None, window, cx)));
    let new = hero_button_md("mk-cmp-new", Some(IconName::Plus), "Nueva campaña", BtnVariant::Secondary, p)
        .on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx)));
    vec![tabs.into_any_element(), import.into_any_element(), new.into_any_element()]
}

pub(crate) fn render_list(app: &SchwarckApp, brand: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all = of_brand(app, brand);
    if all.is_empty() {
        let action = hero_button_md("mk-cmp-empty", None, "Nueva campaña", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx))).into_any_element();
        return empty_state(IconName::Flag, "Todavía no hay campañas", "Crea una para un lanzamiento, una promoción o un mes de contenido, con su enlace, su presupuesto y los leads que esperas.", Some(action), p)
            .into_any_element();
    }
    let today = today_iso();
    // Moneda con mayor gasto real (si todas están en 0, la más frecuente o la moneda base).
    let mut by_cur: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
    for c in &all {
        let e = by_cur.entry(currency(c)).or_insert((0.0, 0));
        e.0 += campaigns::effective_metrics(c).spent;
        e.1 += 1;
    }
    let display_cur = by_cur
        .into_iter()
        .max_by(|a, b| a.1.0.total_cmp(&b.1.0).then_with(|| a.1.1.cmp(&b.1.1)))
        .map(|(cur, _)| cur)
        .unwrap_or(BASE_CURRENCY);
    let (mut spent, mut impr, mut results, mut won, mut leads, mut other) = (0.0, 0.0, 0.0, 0.0, 0usize, 0usize);
    for c in &all {
        let s = mk::campaign_stats(c, &app.snapshot.posts, &app.snapshot.leads);
        let eff = campaigns::effective_metrics(c);
        leads += s.leads.len();
        results += eff.results;
        impr += eff.impressions;
        if currency(c) == display_cur {
            spent += eff.spent;
            won += s.won_value;
        } else {
            other += 1;
        }
    }
    let mini = |label: String, value: String, ico: IconName| Stat::new(label, value, p).size(StatSize::Sm).icon(ico).into_any_element();
    let note = if other == 0 { String::new() } else { format!(" · +{other} en otra moneda") };
    let running = all.iter().filter(|c| status_key(c) == "active").count();
    let total_results = results + leads as f64;
    let strip = fill_grid(
        app,
        240.0,
        vec![
            mini(format!("En marcha, de {}", count_text(all.len(), "campaña", "campañas")), running.to_string(), IconName::Flag),
            mini(format!("Importe gastado{note}"), money(spent, display_cur), IconName::Wallet),
            mini(if results > 0.0 { "Resultados (Meta + leads)".into() } else { "Leads de campañas".into() }, mk::big_num(total_results), IconName::Funnel),
            mini(if impr > 0.0 { "Impresiones totales".into() } else { format!("Ventas que salieron de ellas{note}") }, if impr > 0.0 { mk::big_num(impr) } else { money(won, display_cur) }, IconName::ChartColumn),
        ],
    );
    let rank = |c: &Campaign| match status_key(c) {
        "active" => 0,
        "planned" => 1,
        "paused" => 2,
        _ => 3,
    };
    let mut shown: Vec<&Campaign> = all.into_iter().filter(|c| app.mk.camp_tab == "all" || status_key(c) == app.mk.camp_tab).collect();
    shown.sort_by_key(|c| rank(c));
    let body = if shown.is_empty() {
        empty_state(IconName::Flag, "Ninguna en este estado", "El estado se cambia en la etiqueta de cada campaña.", None, p).into_any_element()
    } else {
        let cards = shown.into_iter().enumerate().map(|(i, c)| campaign_card(app, c, i, &today, p, cx)).collect();
        fill_grid(app, 480.0, cards).into_any_element()
    };
    crate::shared::screen().child(strip).child(body).into_any_element()
}

/// Las opciones del «⋮» de una campaña: las mismas en su tarjeta y en su ficha.
fn campaign_menu(app: &SchwarckApp, c: &Campaign, variant: BtnVariant, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let items = vec![
        MenuItem::new("edit", "Editar").icon(IconName::Pencil),
        MenuItem::new("post", "Nueva publicación").icon(IconName::Calendar),
        MenuItem::new("ad", "Nuevo anuncio").icon(IconName::Megaphone),
        MenuItem::new("lead", "Nuevo lead").icon(IconName::Funnel),
        MenuItem::new("copy", "Duplicar").icon(IconName::Copy),
        MenuItem::new("delete", "Eliminar").icon(IconName::TrashBin).danger(true),
    ];
    let id = c.id.clone();
    more_menu(app, format!("mk-cmp-more-{}", c.id), variant, items, 220.0, move |this, k, window, cx| this.mk_campaign_action(&id, k, window, cx), p, cx)
}

fn campaign_card(app: &SchwarckApp, c: &Campaign, ix: usize, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (posts, leads) = (&app.snapshot.posts, &app.snapshot.leads);
    let s = mk::campaign_stats(c, posts, leads);
    let b = brand_of(app, &c.brand_id);
    let pr = campaigns::progress(c, posts, today);
    let gaps = campaigns::gaps(c, b, posts, today);
    let link = campaigns::link_of(c, b);
    let sub: Vec<String> = [b.map(|b| b.name.clone()).unwrap_or_default(), campaigns::objective_label(&c.objective).into()].into_iter().filter(|t: &String| !t.is_empty()).collect();
    let id = c.id.clone();
    let head = div()
        .flex()
        .items_center()
        .gap_token(Space::M)
        .child(campaign_mark(c, 44.0))
        .child(row_text(campaign_name(c), sub.join(" · "), p))
        .child(campaign_status(app, c, p, cx))
        .child(campaign_menu(app, c, BtnVariant::Ghost, p, cx));
    let badges: Vec<AnyElement> = [platform_badge(c, p), kind_badge(c, p)]
        .into_iter()
        .flatten()
        .map(IntoElement::into_any_element)
        .collect();
    let eff = campaigns::effective_metrics(c);
    let mut numbers: Vec<(SharedString, SharedString, Option<Tone>)> = if eff.has_paid_data && (eff.spent > 0.0 || eff.impressions > 0.0) {
        money_facts(c, &s)
    } else {
        let mut n = vec![("Anuncios".into(), if c.ads.is_empty() { "Ninguno".into() } else { format!("{} de {} activos", campaigns::ad_totals(&c.ads).active, c.ads.len()).into() }, None)];
        n.extend(money_facts(c, &s));
        n
    };
    if numbers.len() > 4 {
        numbers.truncate(4);
    }
    // Lo primero que le falta, en su color si corre prisa.
    let todo = match gaps.iter().find(|g| g.warn).or(gaps.first()) {
        Some(g) => {
            let more = gaps.len() - 1;
            let text = if more == 0 { g.text.clone() } else { format!("{} y {more} más", g.text) };
            div().min_w(px(0.0)).truncate().text_xs().text_color(if g.warn { p.tone_fg(Tone::Warning) } else { p.muted }).child(text)
        }
        None => div().text_xs().text_color(p.tone_fg(Tone::Success)).child("No le falta nada"),
    };
    let foot = div()
        .mt_auto()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::M)
        .child(if link.is_empty() { pace_chip(pr.pace, p).into_any_element() } else { link_button(format!("mk-cmp-link-{}", c.id), link, p, cx) })
        .child(todo);
    let card = hero_card(CardVariant::Default, p)
        .id(ElementId::Name(format!("mk-cmp-{}", c.id).into()))
        .relative()
        .h_full()
        .p_token(Space::L)
        .gap_token(Space::L)
        .cursor_pointer()
        .child(head)
        .when(!badges.is_empty(), |d| d.child(div().flex().flex_wrap().items_center().gap_token(Space::S).children(badges)))
        .when(!c.goal.is_empty(), |d| d.child(div().line_clamp(2).text_sm().text_color(p.fg).child(c.goal.clone())))
        .children(campaign_span(c, &pr, posts, p))
        .child(widget_columns(3, Space::L).children(campaign_meters(c, &s, p)))
        .child(fact_grid(numbers, 4, p))
        .child(foot)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_campaign(&id, cx)))
        .pressable(None, Radius::Panel.ripple(), p);
    animate_row_enter(ElementId::Name(format!("mk-cmp-in-{}", c.id).into()), ix, card).into_any_element()
}

/* ── La ficha ───────────────────────────────────────────────────────────── */

pub fn render_campaign(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(c) = app.snapshot.campaigns.iter().find(|c| c.id == id) else {
        let action = hero_button_md("mk-cmp-back", None, "Ver campañas", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("campanas", cx))).into_any_element();
        return empty_state(IconName::Flag, "Esa campaña ya no existe", "", Some(action), p).into_any_element();
    };
    let today = today_iso();
    let posts = &app.snapshot.posts;
    let s = mk::campaign_stats(c, posts, &app.snapshot.leads);
    let pr = campaigns::progress(c, posts, &today);
    let wide = app.content_w() >= 1024.0;
    // Dos tercios y un tercio, o uno debajo de otro.
    let split = |main: AnyElement, side: AnyElement| {
        let grid = div().w_full().min_w_0().gap_token(Space::L);
        if wide {
            grid.grid().grid_cols(3).child(div().col_span(2).min_w_0().flex().flex_col().child(main)).child(div().min_w_0().flex().flex_col().child(side))
        } else {
            grid.flex().flex_col().child(main).child(side)
        }
    };

    let (views, body) = {
        let ads = c.ads.len();
        let tabs = count_tabs(
            app,
            "mk-cmp-views",
            [
                ("piezas", Some(IconName::Calendar), "Publicaciones", Some(s.posts.len())),
                ("anuncios", Some(IconName::Megaphone), "Anuncios", Some(ads)),
                ("leads", Some(IconName::Funnel), "Leads", Some(s.leads.len())),
                ("plan", Some(IconName::ListCheck), "Plan", None),
            ],
            app.mk.camp_view,
            |this, k, _cx| this.mk.camp_view = k,
            p,
            cx,
        );
        let body = match app.mk.camp_view {
            "anuncios" => ads_tab_view(app, c, p, cx),
            "leads" => split(leads_panel(app, c, &s.leads, p, cx), stages_panel(&s.leads, p)).into_any_element(),
            "plan" => plan_panel(app, c, p, cx),
            _ => split(posts_panel(app, c, &s.posts, p, cx), outside_panel(app, c, p, cx)).into_any_element(),
        };
        (tabs, body)
    };
    crate::shared::screen()
        .child(campaign_head(app, c, p, cx))
        .child(stats_row(app, c, &s, p))
        .child(split(progress_panel(app, c, &s, &pr, &today, p, cx), details_panel(app, c, &today, p, cx)))
        .child(Toolbar::new("mk-cmp-toolbar").left(views))
        .child(div().w_full().min_w_0().debug_selector(|| "mk-cmp-body".into()).child(body))
        .into_any_element()
}

fn campaign_head(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> PageHeader {
    let b = brand_of(app, &c.brand_id);
    let link = campaigns::link_of(c, b).to_string();
    let (edit, pick, make) = (c.id.clone(), c.id.clone(), c.id.clone());
    let mut below = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_token(Space::S)
        .child(campaign_status(app, c, p, cx))
        .children(platform_badge(c, p))
        .children(kind_badge(c, p));
    if !link.is_empty() {
        below = below.child(link_button("mk-cmp-link", &link, p, cx)).child(link_copy_menu(app, &c.id, p, cx));
    }
    let add = split_menu(
        app,
        "mk-cmp-post",
        IconName::Plus,
        "Nueva publicación",
        BtnVariant::Primary,
        ControlSize::Md,
        vec![MenuItem::new("ad", "Nuevo anuncio").description("De pago, con su enlace y su gasto").icon(IconName::Megaphone), MenuItem::new("lead", "Nuevo lead").description("Alguien que llegó por ella").icon(IconName::Funnel)],
        280.0,
        move |this, _w, cx| this.mk_campaign_post(&make, cx),
        move |this, k, window, cx| this.mk_campaign_action(&pick, k, window, cx),
        p,
        cx,
    );
    PageHeader::new(campaign_name(c), p)
        .back("mk-cmp-x", "Campañas", cb0(cx, |this, _w, cx| this.mk_go_view("campanas", cx)))
        .leading(campaign_mark(c, 56.0))
        .eyebrow(match b {
            Some(b) => format!("Campaña · {}", b.name),
            None => "Campaña".into(),
        })
        .description(c.goal.clone())
        .below(below)
        .action(hero_button_md("mk-cmp-edit", Some(IconName::Pencil), "Editar", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_open_campaign_form(Some(&edit), window, cx))))
        .action(add)
        .action(campaign_menu(app, c, BtnVariant::Secondary, p, cx))
}

/// «Copiar enlace»: tal cual o marcado con la red de la que viene la visita.
fn link_copy_menu(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut choices = vec![MenuChoice::new("plain", "El enlace", "Tal como está guardado")];
    choices.extend(mk::CHANNELS.map(|(k, l)| MenuChoice::new(k, format!("Para {l}"), "Con la marca de la campaña, para Analytics")));
    let id = id.to_string();
    copy_menu_button(app, "mk-cmp-link-copy", "Copiar enlace", choices, move |this, k, cx| this.mk_copy_campaign_link(&id, k, cx), p, cx)
}

fn stats_row(app: &SchwarckApp, c: &Campaign, s: &mk::CampaignStats, p: Palette) -> Div {
    let cur = currency(c);
    let eff = campaigns::effective_metrics(c);
    if eff.has_paid_data && (eff.spent > 0.0 || eff.impressions > 0.0 || eff.results > 0.0) {
        let is_daily = c.budget_type == "daily";
        let spent_hint = if c.budget <= 0.0 {
            if !c.report_start.is_empty() && !c.report_end.is_empty() {
                format!("Informe {} – {}", short_date_es(&c.report_start), short_date_es(&c.report_end))
            } else {
                "Sin presupuesto".into()
            }
        } else if is_daily {
            format!("Presupuesto: {}/día", money(c.budget, cur))
        } else if eff.spent > c.budget {
            format!("{} por encima de {}", money(eff.spent - c.budget, cur), money(c.budget, cur))
        } else {
            format!("Quedan {} de {}", money(c.budget - eff.spent, cur), money(c.budget, cur))
        };
        let res_label = campaigns::result_indicator_label(&eff.result_indicator);
        let res_sub = match eff.cost_per_result {
            Some(cpr) => format!("Coste/res.: {}", money(cpr, cur)),
            None => count_text(s.leads.len(), "lead en CRM", "leads en CRM"),
        };
        let reach_sub = {
            let mut parts = Vec::new();
            if eff.reach > 0.0 {
                parts.push(format!("Alcance {}", mk::big_num(eff.reach)));
            }
            if let Some(freq) = eff.frequency {
                parts.push(format!("Frec. {:.2}", freq).replace('.', ","));
            }
            if let Some(cpm) = eff.cpm {
                parts.push(format!("CPM {}", money(cpm, cur)));
            }
            if parts.is_empty() { "Sin impresiones".into() } else { parts.join(" · ") }
        };
        let clicks_val = if eff.link_clicks > 0.0 { mk::big_num(eff.link_clicks) } else { opt_num(eff.clicks) };
        let clicks_sub = {
            let mut parts = Vec::new();
            if eff.clicks > 0.0 && eff.link_clicks > 0.0 {
                parts.push(format!("{} totales", mk::big_num(eff.clicks)));
            }
            if let Some(cpc) = eff.cpc {
                parts.push(format!("CPC {}", money(cpc, cur)));
            }
            if let Some(ctr) = eff.ctr_link.or(eff.ctr_all) {
                parts.push(format!("CTR {}", mk::pct_text(Some(ctr))));
            }
            if parts.is_empty() { "Clics en el enlace".into() } else { parts.join(" · ") }
        };
        let fifth = if eff.cost_per_lpv.is_some() || eff.landing_page_views > 0.0 {
            stat(
                "Coste visita destino",
                opt_money(eff.cost_per_lpv, cur),
                if eff.landing_page_views > 0.0 { format!("{} visitas a destino", mk::big_num(eff.landing_page_views)) } else { "Página de destino".into() },
                None,
                p,
            )
            .icon(IconName::Link)
            .into_any_element()
        } else if eff.purchases > 0.0 {
            stat("Compras atribuidas", mk::big_num(eff.purchases), if s.won_value > 0.0 { format!("Ventas {}", money(s.won_value, cur)) } else { "Según Meta Ads".into() }, Some(Tone::Success), p)
                .icon(IconName::ChartColumn)
                .into_any_element()
        } else {
            stat("Ventas", money(s.won_value, cur), if s.roi.is_some() { format!("Retorno {}", mk::roi_text(s.roi)) } else { "De los leads ganados".into() }, s.roi.filter(|r| *r < 0.0).map(|_| Tone::Danger), p)
                .icon(IconName::ChartColumn)
                .into_any_element()
        };
        return fill_grid(
            app,
            240.0,
            vec![
                stat("Importe gastado", money(eff.spent, cur), spent_hint, (!is_daily && c.budget > 0.0 && eff.spent > c.budget).then_some(Tone::Danger), p).icon(IconName::Wallet).into_any_element(),
                stat(res_label, opt_num(eff.results), res_sub, None, p).icon(IconName::Funnel).into_any_element(),
                stat("Impresiones", opt_num(eff.impressions), reach_sub, None, p).icon(IconName::Eye).into_any_element(),
                stat(if eff.link_clicks > 0.0 { "Clics en el enlace" } else { "Clics (todos)" }, clicks_val, clicks_sub, None, p).icon(IconName::Megaphone).into_any_element(),
                fifth,
            ],
        );
    }
    let reach: f64 = s.reach + campaigns::ad_totals(&c.ads).reach;
    let spent_hint = if c.budget <= 0.0 {
        "Sin presupuesto".to_string()
    } else if s.spent > c.budget {
        format!("{} por encima", money(s.spent - c.budget, cur))
    } else {
        format!("Quedan {} de {}", money(c.budget - s.spent, cur), money(c.budget, cur))
    };
    fill_grid(
        app,
        250.0,
        vec![
            stat("Publicadas", format!("{} / {}", s.published.len(), pieces(c, s)), if reach > 0.0 { format!("{} de alcance", mk::big_num(reach)) } else { count_text(s.posts.len(), "pieza creada", "piezas creadas") }, None, p)
                .icon(IconName::Calendar)
                .into_any_element(),
            stat("Leads", if s.target > 0.0 { format!("{} / {}", s.leads.len(), s.target as i64) } else { s.leads.len().to_string() }, count_text(s.won.len(), "ganado", "ganados"), None, p)
                .icon(IconName::Funnel)
                .into_any_element(),
            stat("Gastado", money(s.spent, cur), spent_hint, (c.budget > 0.0 && s.spent > c.budget).then_some(Tone::Danger), p).icon(IconName::Wallet).into_any_element(),
            stat("Coste por lead", s.cpl.map(|v| money(v, cur)).unwrap_or_else(|| "—".into()), if s.spent > 0.0 { "Con lo gastado" } else { "Con el presupuesto" }, None, p).icon(IconName::CircleDollar).into_any_element(),
            stat(
                "Ventas",
                money(s.won_value, cur),
                if s.roi.is_some() { format!("Retorno {}", mk::roi_text(s.roi)) } else { "De los leads ganados".into() },
                s.roi.filter(|r| *r < 0.0).map(|_| Tone::Danger),
                p,
            )
            .icon(IconName::ChartColumn)
            .into_any_element(),
        ],
    )
}

/// «Progreso»: el tiempo frente a lo que ha salido, lo próximo y lo que le falta.
#[allow(clippy::too_many_arguments)]
fn progress_panel(app: &SchwarckApp, c: &Campaign, s: &mk::CampaignStats, pr: &campaigns::Progress, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let posts = &app.snapshot.posts;
    let gaps = campaigns::gaps(c, brand_of(app, &c.brand_id), posts, today);
    let mut body = div().w_full().flex().flex_col().gap_token(Space::L);
    body = match campaign_span(c, pr, posts, p) {
        Some(span) => body.child(span),
        None => body.child(muted_text("Con un inicio y un final verás aquí por dónde va.", p)),
    };
    body = body.child(widget_columns(if app.content_w() >= 760.0 { 3 } else { 1 }, Space::L).children(campaign_meters(c, s, p)));
    let mut list = div().w_full().flex().flex_col();
    if let Some(x) = campaigns::next_post(c, posts, today) {
        let id = x.id.clone();
        list = list.child(
            ListRow::new("mk-cmp-next", format!("Lo próximo: {}", post_name(x)), p)
                .lead(post_tile(app, x, 40.0))
                .detail(post_detail(x))
                .trailing(post_status_chip(&x.status, p))
                .on_click(cb0(cx, move |this, _w, cx| this.mk_open_post(&id, cx))),
        );
    }
    for g in &gaps {
        list = list.child(gap_row(&c.id, g, p, cx));
    }
    if gaps.is_empty() {
        list = list.child(ListRow::new("mk-cmp-full", "No le falta nada", p).lead(icon_tile(IconName::CircleCheck, 40.0, Some(Tone::Success), p)).detail("Tiene objetivo, fechas, enlace y todas sus piezas"));
    }
    body = body.child(list);
    if let Some(weeks) = weeks_strip(c, posts, p) {
        body = body.child(weeks);
    }
    panel("Progreso", Some(campaign_when(c, today)), Some(pace_chip(pr.pace, p).into_any_element()), body.flex_1(), p).flex_1().into_any_element()
}

/// «Semana a semana»: cuántas caen en cada una, en verde las que llegan al ritmo. Llena el alto que
/// le quede al panel.
fn weeks_strip(c: &Campaign, posts: &[Post], p: Palette) -> Option<Div> {
    let weeks = mk::plan_weeks(c, posts);
    if weeks.is_empty() {
        return None;
    }
    let per = c.plan.per_week;
    let top = weeks.iter().map(|(_, n)| *n as f64).fold(per.max(1.0), f64::max) as f32;
    let mut strip = div().w_full().flex_1().min_h(px(96.0)).flex().gap_token(Space::S);
    for (from, n) in &weeks {
        let bar = if per > 0.0 && *n as f64 >= per { p.success } else if *n > 0 { campaign_color(c) } else { p.surface_tertiary };
        let fill = div().w_full().h(gpui::relative((*n as f32 / top).max(0.06))).rounded_token(Radius::Sm).bg(bar);
        strip = strip.child(
            div()
                .flex_1()
                .min_w(px(18.0))
                .flex()
                .flex_col()
                .items_center()
                .gap_token(Space::Xs)
                .text_xs()
                .text_color(p.muted)
                .child(n.to_string())
                .child(div().w_full().flex_1().flex().flex_col().justify_end().child(fill))
                .child(short_date_es(from)),
        );
    }
    let title = if per > 0.0 { format!("Por semana, a un ritmo de {}", forms::amount_text_es(per)) } else { "Por semana".into() };
    Some(div().flex_1().flex().flex_col().gap_token(Space::S).child(muted_text(title, p).text_xs()).child(strip))
}

/// Algo que falta, con el botón que lo arregla.
fn gap_row(campaign: &str, g: &Gap, p: Palette, cx: &mut Context<SchwarckApp>) -> ListRow {
    let (ico, label, go) = match g.kind {
        GapKind::Objective => (IconName::Flag, "Elegir", "edit"),
        GapKind::Dates => (IconName::Calendar, "Poner fechas", "edit"),
        GapKind::Link => (IconName::Link, "Añadir", "edit"),
        GapKind::Budget => (IconName::Wallet, "Revisar", "edit"),
        GapKind::Pieces => (IconName::ListCheck, "Ver el plan", "plan"),
        GapKind::AdLink => (IconName::Megaphone, "Ver anuncios", "anuncios"),
        GapKind::Late | GapKind::Undated | GapKind::Outside => (IconName::Clock, "Ver", "piezas"),
        GapKind::Metrics => (IconName::ChartColumn, "Ver", "piezas"),
    };
    let id = campaign.to_string();
    let key = format!("mk-cmp-gap-{:?}", g.kind);
    let btn = hero_button(ElementId::Name(format!("{key}-go").into()), label, BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_campaign_action(&id, go, window, cx)));
    ListRow::new(key, g.text.clone(), p).lead(icon_tile(ico, 40.0, g.warn.then_some(Tone::Warning), p)).trailing(btn)
}

/// «Detalles»: lo que se decidió al crearla.
fn details_panel(app: &SchwarckApp, c: &Campaign, _today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let text = |t: String| div().truncate().child(t).into_any_element();
    let day = |d: &str| if d.is_empty() { "Sin poner".to_string() } else { date_text_es(d) };
    let b = brand_of(app, &c.brand_id);
    let brand = match b {
        Some(b) => {
            let id = b.id.clone();
            button("mk-cmp-brand", b.name.clone(), BtnVariant::Tertiary, BtnSize::Sm, None, Some(IconName::ChevronRight), false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_brand(&id, cx))).into_any_element()
        }
        None => text("Ninguna".into()),
    };
    let link = campaigns::link_of(c, b);
    let link_row = if link.is_empty() {
        let id = c.id.clone();
        hero_button_icon("mk-cmp-link-add", IconName::Plus, "Añadir", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_open_campaign_form(Some(&id), window, cx))).into_any_element()
    } else {
        link_button("mk-cmp-link-row", link, p, cx)
    };
    let channels: Vec<&str> = mk::CHANNELS.iter().filter(|(k, _)| c.plan.channels.iter().any(|x| x == k)).map(|(_, l)| *l).collect();
    let weeks = mk::campaign_weeks(c);
    let objective = campaigns::OBJECTIVES.iter().find(|(k, ..)| *k == c.objective);
    let plat_lbl = campaigns::platform_label(campaigns::inferred_platform(c));
    let kind_lbl = campaigns::campaign_kind_label(&c.campaign_type);
    let eff = campaigns::effective_metrics(c);
    let mut rows = div()
        .w_full()
        .flex()
        .flex_col()
        .child(detail_row("Plataforma", text(if plat_lbl.is_empty() { "Sin elegir".into() } else { plat_lbl.into() }), p))
        .when(!kind_lbl.is_empty(), |d| d.child(detail_row("Tipo", text(kind_lbl.into()), p)))
        .child(detail_row("Objetivo", text(objective.map(|(_, l, _)| l.to_string()).unwrap_or_else(|| "Sin elegir".into())), p))
        .child(detail_row(if c.url.is_empty() && !link.is_empty() { "Enlace (el de la marca)" } else { "Enlace" }, link_row, p))
        .child(detail_row("Marca", brand, p))
        .child(detail_row("Inicio", text(day(&c.start)), p))
        .child(detail_row("Final", text(day(&c.end)), p))
        .child(detail_row("Duración", text(if weeks == 0 { "—".into() } else { count_text(weeks, "semana", "semanas") }), p))
        .child(detail_row("Presupuesto", text(budget_text(c)), p))
        .when(!c.report_start.is_empty() || !c.report_end.is_empty(), |d| {
            d.child(detail_row("Informe Meta", text(format!("{} – {}", short_date_es(&c.report_start), short_date_es(&c.report_end))), p))
        })
        .when(!c.attribution.is_empty(), |d| d.child(detail_row("Atribución", text(c.attribution.clone()), p)))
        .when(eff.purchases > 0.0, |d| d.child(detail_row("Compras atribuidas", text(mk::big_num(eff.purchases)), p)))
        .child(detail_row("Ritmo", text(if c.plan.per_week > 0.0 { format!("{} por semana", forms::amount_text_es(c.plan.per_week)) } else { "Sin poner".into() }), p))
        .child(detail_row("Redes", text(if channels.is_empty() { "Sin elegir".into() } else { channels.join(", ") }), p));
    for (label, value) in [("Mensaje clave", &c.plan.message), ("Notas", &c.notes)] {
        if !value.is_empty() {
            rows = rows.child(div().pt_token(Space::S).child(muted_text(label, p)).child(div().text_sm().text_color(p.fg).child(value.clone())));
        }
    }
    panel("Detalles", None, None, rows, p).flex_1().into_any_element()
}

/* ── Publicaciones ──────────────────────────────────────────────────────── */

/// «Reel · Atracción · vie, 18 dic · Interacción 4,2 %».
fn post_detail(x: &Post) -> String {
    let role = mk::role(&x.role).map(|r| r.1.to_string()).unwrap_or_default();
    let e = mk::engagement(x);
    let date = if x.date.is_empty() { "Sin fecha".to_string() } else { weekday_date(&x.date) };
    [mk::format_label(&x.format), role, date, if e.is_some() { format!("Interacción {}", mk::pct_text(e)) } else { String::new() }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn posts_panel(app: &SchwarckApp, c: &Campaign, posts: &[&Post], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let cid = c.id.clone();
    let add = hero_button_icon("mk-cmp-add-post", IconName::Plus, "Publicación", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_campaign_post(&cid, cx))).into_any_element();
    let mut list: Vec<&Post> = posts.to_vec();
    list.sort_by(|a, b| mk::by_date(a, b));
    let mut body = div().w_full().flex().flex_col();
    for x in list {
        let has_ad = c.ads.iter().any(|a| a.post_id == x.id);
        let (open, pick, cid) = (x.id.clone(), x.id.clone(), c.id.clone());
        let mut items = vec![MenuItem::new("open", "Abrir").icon(IconName::Eye)];
        if !has_ad {
            items.push(MenuItem::new("ad", "Promocionar").icon(IconName::Megaphone));
        }
        items.push(MenuItem::new("out", "Sacar de la campaña").icon(IconName::Xmark));
        let more = more_menu(
            app,
            format!("mk-cmp-p-more-{}", x.id),
            BtnVariant::Ghost,
            items,
            220.0,
            move |this, k, window, cx| match k {
                "ad" => this.mk_open_ad_form(&cid, None, Some(&pick), window, cx),
                "out" => this.mk_post_campaign(&pick, "", cx),
                _ => this.mk_open_post(&pick, cx),
            },
            p,
            cx,
        );
        let mut row = ListRow::new(format!("mk-cmp-p-{}", x.id), post_name(x), p).lead(post_tile(app, x, 40.0)).detail(post_detail(x));
        if has_ad {
            row = row.trailing(hero_chip_sized("Con anuncio", Tone::Purple, ChipVariant::Soft, ChipSize::Sm, None, false, p));
        }
        body = body.child(row.trailing(post_status_chip(&x.status, p)).trailing(more).on_click(cb0(cx, move |this, _w, cx| this.mk_open_post(&open, cx))));
    }
    if posts.is_empty() {
        body = body.child(muted_text("Crea una publicación o añade una de las que están fuera.", p));
    }
    panel("En la campaña", Some(if posts.is_empty() { "Ninguna todavía".into() } else { format!("{}, por fecha", count_text(posts.len(), "publicación", "publicaciones")) }), Some(add), body, p).flex_1().into_any_element()
}

/// Las que no tiene: las de su marca que no están en ninguna campaña, para meterlas con un toque.
fn outside_panel(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let out = campaigns::posts_outside(c, &app.snapshot.posts);
    let shown = if app.mk.camp_all { out.len() } else { OUTSIDE };
    let mut body = div().w_full().flex().flex_col();
    for x in out.iter().take(shown) {
        let (pid, cid, open) = (x.id.clone(), c.id.clone(), x.id.clone());
        let add = icon_button(ElementId::Name(format!("mk-cmp-in-post-{}", x.id).into()), IconName::Plus, BtnVariant::Secondary, BtnSize::Sm, p).tip("Añadir a la campaña", p).on_click(cx.listener(move |this, _ev, _w, cx| {
            cx.stop_propagation();
            this.mk_post_campaign(&pid, &cid, cx);
        }));
        body = body.child(ListRow::new(format!("mk-cmp-o-{}", x.id), post_name(x), p).lead(post_tile(app, x, 40.0)).detail(post_detail(x)).trailing(add).on_click(cb0(cx, move |this, _w, cx| this.mk_open_post(&open, cx))));
    }
    if out.len() > OUTSIDE {
        let label = if app.mk.camp_all { "Ver menos".to_string() } else { format!("Ver las {}", out.len()) };
        body = body.child(div().flex().justify_center().pt_token(Space::S).child(hero_button("mk-cmp-out-all", label, BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| {
            this.mk.camp_all = !this.mk.camp_all;
            cx.notify();
        }))));
    }
    if out.is_empty() {
        body = body.child(muted_text("Todas las publicaciones de su marca están ya en una campaña.", p));
    }
    panel("Fuera de la campaña", Some(if out.is_empty() { "Ninguna".into() } else { format!("{} sin campaña", count_text(out.len(), "publicación", "publicaciones")) }), None, body, p).flex_1().into_any_element()
}

/* ── Anuncios ───────────────────────────────────────────────────────────── */

fn channel_label(k: &str) -> &'static str {
    mk::CHANNELS.iter().find(|(key, _)| *key == k).map(|(_, l)| *l).unwrap_or("Otra red")
}

fn ads_tab_view(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut stack = div().w_full().min_w_0().flex().flex_col().gap_token(Space::L).child(ads_panel(app, c, p, cx));
    if !c.monthly.is_empty() {
        stack = stack.child(monthly_panel(c, p));
    }
    if !campaigns::posts_without_ad(c, &app.snapshot.posts).is_empty() {
        stack = stack.child(no_ad_panel(app, c, p, cx));
    }
    stack.into_any_element()
}

fn ads_panel(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let cur = currency(c);
    let t = campaigns::ad_totals(&c.ads);
    let eff = campaigns::effective_metrics(c);
    let cid_add = c.id.clone();
    let cid_csv = c.id.clone();
    let actions = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_token(Space::S)
        .child(
            hero_button_icon("mk-cmp-ad-csv", IconName::ArrowUpFromLine, "Importar CSV", BtnVariant::Tertiary, p)
                .on_click(cx.listener(move |this, _ev, window, cx| this.mk_import_meta_csv(Some(cid_csv.clone()), window, cx))),
        )
        .child(
            hero_button_icon("mk-cmp-add-ad", IconName::Plus, "Anuncio", BtnVariant::Secondary, p)
                .on_click(cx.listener(move |this, _ev, window, cx| this.mk_open_ad_form(&cid_add, None, None, window, cx))),
        )
        .into_any_element();

    let mut body = div().w_full().flex().flex_col().gap_token(Space::L);
    if eff.has_paid_data && (eff.spent > 0.0 || eff.impressions > 0.0 || eff.results > 0.0) {
        let res_lbl: SharedString = format!("Resultados ({})", campaigns::result_indicator_label(&eff.result_indicator)).into();
        let mut metrics_items: Vec<(SharedString, SharedString, Option<Tone>)> = vec![
            ("Importe gastado".into(), money(eff.spent, cur).into(), None),
            ("Impresiones".into(), opt_num(eff.impressions).into(), None),
            ("Alcance".into(), opt_num(eff.reach).into(), None),
            (res_lbl, opt_num(eff.results).into(), Some(Tone::Success)),
            ("Coste por resultado".into(), opt_money(eff.cost_per_result, cur).into(), None),
            ("Clics en el enlace".into(), opt_num(eff.link_clicks).into(), None),
            ("Clics (todos)".into(), opt_num(eff.clicks).into(), None),
            ("CPC (clic en enlace)".into(), opt_money(eff.cpc, cur).into(), None),
            ("Coste visita destino".into(), opt_money(eff.cost_per_lpv, cur).into(), None),
        ];
        if eff.purchases > 0.0 {
            metrics_items.push(("Compras atribuidas".into(), mk::big_num(eff.purchases).into(), Some(Tone::Accent)));
        }
        let cols = if app.content_w() >= 1040.0 { 5 } else if app.content_w() >= 700.0 { 3 } else { 2 };
        body = body.child(fact_grid(metrics_items, cols, p));
    }

    if c.ads.is_empty() {
        body = body.child(muted_text(
            if eff.has_paid_data {
                "Sin desglose individual de anuncios todavía. Añade uno manualmente, impórtalo con «Importar CSV» o cárgalo por MCP."
            } else {
                "Aquí se apuntan los anuncios de pago: en qué red van, a qué página llevan, lo que cuestan y todas sus métricas de Meta Ads."
            },
            p,
        ));
    } else {
        let cols = vec![
            MetaTableCol::left("Anuncio", 210.0),
            MetaTableCol::left("Estado", 128.0),
            MetaTableCol::right("Gastado", 96.0),
            MetaTableCol::right("Resultados", 92.0),
            MetaTableCol::right("Coste/res.", 92.0),
            MetaTableCol::right("Impresiones", 96.0),
            MetaTableCol::right("Alcance", 88.0),
            MetaTableCol::right("Clics enlace", 92.0),
            MetaTableCol::right("Clics todos", 88.0),
            MetaTableCol::right("CPC enlace", 88.0),
            MetaTableCol::right("Coste visita", 96.0),
            MetaTableCol::right("", 36.0),
        ];
        let rows: Vec<MetaTableRow> = c.ads.iter().map(|a| ad_table_row(app, c, a, p, cx)).collect();
        body = body.child(meta_table(format!("mk-ads-tbl-{}", c.id), cols, rows, p));
    }

    let mut desc_parts = Vec::new();
    if !c.ads.is_empty() {
        desc_parts.push(format!("{} · {} en circulación", count_text(c.ads.len(), "anuncio", "anuncios"), t.active));
    }
    if !c.report_start.is_empty() && !c.report_end.is_empty() {
        desc_parts.push(format!("Informe {} – {}", short_date_es(&c.report_start), short_date_es(&c.report_end)));
    }
    if !c.attribution.is_empty() {
        desc_parts.push(c.attribution.clone());
    }
    let desc = if desc_parts.is_empty() { "Rendimiento y anuncios de la campaña".into() } else { desc_parts.join(" · ") };
    panel("Anuncios y rendimiento Meta", Some(desc), Some(actions), body, p).into_any_element()
}

fn ad_table_row(app: &SchwarckApp, c: &Campaign, a: &CampaignAd, p: Palette, cx: &mut Context<SchwarckApp>) -> MetaTableRow {
    let cur = currency(c);
    let post = app.snapshot.posts.iter().find(|x| !a.post_id.is_empty() && x.id == a.post_id);
    let (cid, aid) = (c.id.clone(), a.id.clone());
    let state = status_menu(app, format!("ad-{}", a.id), if a.status.is_empty() { "draft" } else { &a.status }, &AD_STATES, move |this, k, cx| this.mk_set_ad_status(&cid, &aid, k, cx), p, cx);
    let (cid_m, aid_m, pid) = (c.id.clone(), a.id.clone(), a.post_id.clone());
    let mut items = vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil)];
    if post.is_some() {
        items.push(MenuItem::new("post", "Ver la publicación").icon(IconName::Eye));
    }
    items.push(MenuItem::new("delete", "Quitar").icon(IconName::TrashBin).danger(true));
    let more = more_menu(
        app,
        format!("mk-ad-more-{}", a.id),
        BtnVariant::Ghost,
        items,
        220.0,
        move |this, k, window, cx| match k {
            "post" => this.mk_open_post(&pid, cx),
            "delete" => this.mk_ask_remove_ad(&cid_m, &aid_m, cx),
            _ => this.mk_open_ad_form(&cid_m, Some(&aid_m), None, window, cx),
        },
        p,
        cx,
    );
    let res = a.results.max(a.leads);
    let cpr = if a.cost_per_result > 0.0 { Some(a.cost_per_result) } else if res > 0.0 && a.spent > 0.0 { Some(a.spent / res) } else { None };
    let cpc = if a.cpc > 0.0 {
        Some(a.cpc)
    } else if a.link_clicks > 0.0 && a.spent > 0.0 {
        Some(a.spent / a.link_clicks)
    } else if a.clicks > 0.0 && a.spent > 0.0 {
        Some(a.spent / a.clicks)
    } else {
        None
    };
    let clpv = if a.cost_per_lpv > 0.0 {
        Some(a.cost_per_lpv)
    } else if a.landing_page_views > 0.0 && a.spent > 0.0 {
        Some(a.spent / a.landing_page_views)
    } else {
        None
    };
    let sub = if !a.notes.is_empty() {
        a.notes.clone()
    } else if a.purchases > 0.0 {
        format!("{} · {} compras", channel_label(&a.channel), mk::big_num(a.purchases))
    } else {
        channel_label(&a.channel).into()
    };
    let (cid_click, aid_click) = (c.id.clone(), a.id.clone());
    MetaTableRow {
        id: ElementId::Name(format!("mk-ad-{}", a.id).into()),
        cells: vec![
            row_text(a.name.clone(), sub, p).into_any_element(),
            state,
            money(a.spent, cur).into_any_element(),
            opt_num(res).into_any_element(),
            opt_money(cpr, cur).into_any_element(),
            opt_num(a.impressions).into_any_element(),
            opt_num(a.reach).into_any_element(),
            opt_num(a.link_clicks).into_any_element(),
            opt_num(a.clicks).into_any_element(),
            opt_money(cpc, cur).into_any_element(),
            opt_money(clpv, cur).into_any_element(),
            more,
        ],
        on_click: Some(std::rc::Rc::new(cb0(cx, move |this, window, cx| this.mk_open_ad_form(&cid_click, Some(&aid_click), None, window, cx)))),
    }
}

fn monthly_panel(c: &Campaign, p: Palette) -> AnyElement {
    let cur = currency(c);
    let cols = vec![
        MetaTableCol::left("Mes", 140.0),
        MetaTableCol::right("Gastado", 104.0),
        MetaTableCol::right("Resultados", 96.0),
        MetaTableCol::right("Coste/res.", 96.0),
        MetaTableCol::right("Impresiones", 104.0),
        MetaTableCol::right("Alcance", 96.0),
        MetaTableCol::right("Clics", 92.0),
    ];
    let rows: Vec<MetaTableRow> = c
        .monthly
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let cpr = if m.cost_per_result > 0.0 { Some(m.cost_per_result) } else if m.results > 0.0 && m.spent > 0.0 { Some(m.spent / m.results) } else { None };
            MetaTableRow {
                id: ElementId::Name(format!("mk-cmp-mo-{}-{i}", c.id).into()),
                cells: vec![
                    m.month.clone().into_any_element(),
                    money(m.spent, cur).into_any_element(),
                    opt_num(m.results).into_any_element(),
                    opt_money(cpr, cur).into_any_element(),
                    opt_num(m.impressions).into_any_element(),
                    opt_num(m.reach).into_any_element(),
                    opt_num(m.clicks.max(m.link_clicks)).into_any_element(),
                ],
                on_click: None,
            }
        })
        .collect();
    panel("Evolución mensual", Some("Resumen mes a mes de la campaña".into()), None, meta_table(format!("mk-mo-tbl-{}", c.id), cols, rows, p), p).into_any_element()
}

/// Las publicaciones de la campaña que nadie promociona.
fn no_ad_panel(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let list = campaigns::posts_without_ad(c, &app.snapshot.posts);
    let mut body = div().w_full().flex().flex_col();
    for x in &list {
        let (pid, cid, open) = (x.id.clone(), c.id.clone(), x.id.clone());
        let promote = hero_button(ElementId::Name(format!("mk-cmp-promote-{}", x.id).into()), "Promocionar", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| {
            cx.stop_propagation();
            this.mk_open_ad_form(&cid, None, Some(&pid), window, cx);
        }));
        body = body.child(ListRow::new(format!("mk-cmp-n-{}", x.id), post_name(x), p).lead(post_tile(app, x, 40.0)).detail(post_detail(x)).trailing(promote).on_click(cb0(cx, move |this, _w, cx| this.mk_open_post(&open, cx))));
    }
    if list.is_empty() {
        body = body.child(muted_text(if app.snapshot.posts.iter().any(|x| x.campaign_id == c.id) { "Todas sus publicaciones tienen un anuncio." } else { "La campaña no tiene publicaciones todavía." }, p));
    }
    panel("Publicaciones sin anuncio", Some(if list.is_empty() { "Ninguna".into() } else { count_text(list.len(), "publicación", "publicaciones") }), None, body, p).flex_1().into_any_element()
}

/* ── Leads ──────────────────────────────────────────────────────────────── */

fn leads_panel(_app: &SchwarckApp, c: &Campaign, leads: &[&Lead], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let cid = c.id.clone();
    let add = hero_button_icon("mk-cmp-add-lead", IconName::Plus, "Lead", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_campaign_lead(&cid, window, cx))).into_any_element();
    let mut body = div().w_full().flex().flex_col();
    for l in leads {
        let (label, tone) = forms::lead_stage(&l.stage);
        let name = [&l.name, &l.company].into_iter().find(|t| !t.is_empty()).cloned().unwrap_or_else(|| "Sin nombre".into());
        let detail: Vec<String> = [l.interest.clone(), if l.value != 0.0 { money(l.value, if l.currency.is_empty() { BASE_CURRENCY } else { &l.currency }) } else { String::new() }].into_iter().filter(|t| !t.is_empty()).collect();
        let id = l.id.clone();
        body = body.child(
            ListRow::new(format!("mk-cmp-l-{}", l.id), name, p)
                .lead(icon_tile(forms::lead_stage_icon(&l.stage), 40.0, Some(tone), p))
                .detail(if detail.is_empty() { "Sin detalle".into() } else { detail.join(" · ") })
                .trailing(hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p))
                .on_click(cb0(cx, move |this, window, cx| {
                    this.go_section(crate::Section::Leads, cx);
                    this.open_lead(&id, window, cx);
                })),
        );
    }
    if leads.is_empty() {
        body = body.child(muted_text("Al apuntar un lead, elige esta campaña en «De dónde vino».", p));
    }
    panel("Leads", Some(if leads.is_empty() { "Ninguno todavía".into() } else { format!("{} por esta campaña", count_text(leads.len(), "llegó", "llegaron")) }), Some(add), body, p).flex_1().into_any_element()
}

/// En qué etapa está cada uno.
fn stages_panel(leads: &[&Lead], p: Palette) -> AnyElement {
    let mut body = div().w_full().flex().flex_col().gap_token(Space::M);
    for (k, label, _) in schwarck_core::models::LEAD_STAGES {
        let n = leads.iter().filter(|l| if l.stage.is_empty() { k == "new" } else { l.stage == k }).count();
        if n > 0 {
            // «Nuevo» no tiene color propio: en gris claro, que sobre el riel se ve.
            let color = match forms::lead_stage(k).1 {
                Tone::Default => p.muted,
                t => p.tone_solid(t),
            };
            body = body.child(meter_row(label, n.to_string(), n as f32 / leads.len() as f32, color, p));
        }
    }
    if leads.is_empty() {
        body = body.child(muted_text("Aquí verás en qué etapa está cada uno.", p));
    }
    panel("Por etapa", None, None, body, p).flex_1().into_any_element()
}

/* ── El plan ────────────────────────────────────────────────────────────── */

/// Sube o baja una pieza del reparto por formato (`f`) o por papel (`r`).
fn plan_step(plan: &mut CampaignPlan, group: &str, key: &str, up: bool) {
    let map = if group == "f" { &mut plan.formats } else { &mut plan.roles };
    let now = map.get(key).copied().unwrap_or(0);
    let next = if up { (now + 1).min(200) } else { now.saturating_sub(1) };
    if next == 0 {
        map.remove(key);
    } else {
        map.insert(key.to_string(), next);
    }
}

fn plan_label(text: &'static str, p: Palette) -> Div {
    div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(text)
}

/// El reparto: nombre, barra, «hay / se quieren» y − / +.
fn plan_rows(c: &Campaign, group: &'static str, title: &'static str, rows: &[mk::PlanRow], color: impl Fn(&str) -> Hsla, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut col = div().min_w_0().flex().flex_col().gap_token(Space::S).child(plan_label(title, p));
    for r in rows {
        let pct = if r.planned == 0 { if r.actual > 0 { 1.0 } else { 0.0 } } else { (r.actual as f32 / r.planned as f32).min(1.0) };
        let done = r.planned > 0 && r.actual >= r.planned as usize;
        let mut row = div().flex().items_center().gap_token(Space::M).child(div().flex_1().min_w_0().child(meter_row(
            r.label,
            if r.planned == 0 { r.actual.to_string() } else { format!("{} / {}", r.actual, r.planned) },
            pct,
            if done { p.success } else { color(r.key) },
            p,
        )));
        for (up, ico, dir) in [(false, IconName::Minus, "dec"), (true, IconName::Plus, "inc")] {
            let (key, cid) = (r.key, c.id.clone());
            let sel = format!("mk-plan-{group}-{key}-{dir}");
            row = row.child(
                icon_button(ElementId::Name(sel.clone().into()), ico, BtnVariant::Secondary, BtnSize::Sm, p)
                    .debug_selector(move || sel)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_plan(&cid, cx, |plan| plan_step(plan, group, key, up)))),
            );
        }
        col = col.child(row);
    }
    col
}

/// «Plan y reparto»: las redes, cuántas de cada formato y de cada papel, frente a lo que ya hay.
/// «Crear las que faltan» pone como ideas lo que pide y todavía no existe.
fn plan_panel(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (formats, roles) = mk::plan_rows(c, &app.snapshot.posts);
    let color = campaign_color(c);
    let planned: u32 = formats.iter().map(|r| r.planned).sum();
    let missing: usize = formats.iter().map(|r| (r.planned as usize).saturating_sub(r.actual)).sum();
    let per = c.plan.per_week;
    let n_weeks = mk::campaign_weeks(c);
    let desc = match (planned, per > 0.0 && n_weeks > 0) {
        (0, _) => "Elige cuántas quieres de cada formato y de cada papel".to_string(),
        (n, true) => format!("{n} piezas en el plan · {} por semana son unas {} en {}", forms::amount_text_es(per), (per * n_weeks as f64).round() as i64, count_text(n_weeks, "semana", "semanas")),
        (n, false) => format!("{n} piezas en el plan"),
    };
    let cid = c.id.clone();
    let fill = button(
        "mk-plan-fill",
        match missing {
            0 => "Nada que crear".to_string(),
            1 => "Crear la que falta como idea".into(),
            n => format!("Crear las {n} que faltan como idea"),
        },
        BtnVariant::Secondary,
        BtnSize::Sm,
        Some(IconName::Sparkles),
        None,
        missing == 0,
        false,
        p,
    )
    .when(missing > 0, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.mk_plan_fill(&cid, cx))));

    let mut chans = div().flex().flex_wrap().gap_token(Space::S);
    for (k, label) in mk::CHANNELS {
        let on = c.plan.channels.iter().any(|x| x == k);
        let cid = c.id.clone();
        chans = chans.child(
            button(ElementId::Name(format!("mk-plan-ch-{k}").into()), label, if on { BtnVariant::Primary } else { BtnVariant::Secondary }, BtnSize::Sm, on.then_some(IconName::Check), None, false, false, p).on_click(cx.listener(
                move |this, _ev, _w, cx| {
                    this.mk_plan(&cid, cx, |plan| match plan.channels.iter().position(|x| x == k) {
                        Some(i) => {
                            plan.channels.remove(i);
                        }
                        None => plan.channels.push(k.to_string()),
                    })
                },
            )),
        );
    }
    let two = div().w_full().gap_token(Space::Xl);
    let two = if app.content_w() >= 900.0 { two.grid().grid_cols(2) } else { two.flex().flex_col() };
    let plat_lbl = campaigns::platform_label(campaigns::inferred_platform(c));
    let kind_lbl = campaigns::campaign_kind_label(&c.campaign_type);
    let obj_lbl = campaigns::objective_label(&c.objective);
    let dates_lbl = if !c.start.is_empty() || !c.end.is_empty() {
        format!("{} – {}", if c.start.is_empty() { "…" } else { &c.start }, if c.end.is_empty() { "En curso" } else { &c.end })
    } else {
        "Sin fechas".into()
    };
    let overview = fact_grid(
        vec![
            ("Plataforma".into(), if plat_lbl.is_empty() { "Sin definir".into() } else { plat_lbl.into() }, None),
            ("Tipo".into(), if kind_lbl.is_empty() { "Sin definir".into() } else { kind_lbl.into() }, None),
            ("Objetivo".into(), if obj_lbl.is_empty() { "Sin elegir".into() } else { obj_lbl.into() }, None),
            ("Presupuesto".into(), budget_text(c).into(), None),
            ("Calendario".into(), dates_lbl.into(), None),
        ],
        if app.content_w() >= 960.0 { 5 } else { 2 },
        p,
    );
    let body = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::Xl)
        .child(overview)
        .when(!c.plan.message.is_empty(), |d| d.child(muted_text(format!("Mensaje clave: {}", c.plan.message), p)))
        .child(div().flex().flex_col().gap_token(Space::S).child(plan_label("REDES", p)).child(chans))
        .child(two.child(plan_rows(c, "f", "POR FORMATO", &formats, |_| color, p, cx)).child(plan_rows(c, "r", "POR PAPEL EN EL EMBUDO", &roles, |k| hexc(&format!("#{:06x}", mk::role_hex(k))), p, cx)));
    panel("Plan y reparto", Some(desc), Some(fill.into_any_element()), body, p).into_any_element()
}

/* ── Lo que hace cada botón ─────────────────────────────────────────────── */

impl SchwarckApp {
    pub(crate) fn mk_campaign_by_id(&self, id: &str) -> Option<Campaign> {
        self.snapshot.campaigns.iter().find(|c| c.id == id).cloned()
    }

    /// Guarda la campaña y refresca. Si la base no puede, lo dice.
    fn mk_save_campaign(&mut self, c: Campaign, cx: &mut Context<Self>) -> bool {
        let saved = self.db.save_campaign(c);
        if let Err(e) = &saved {
            self.push_toast(format!("No se pudo guardar la campaña: {e}"), Tone::Danger, cx);
        }
        self.refresh_data();
        cx.notify();
        saved.is_ok()
    }

    /// Las opciones de los menús de una campaña y los botones de lo que le falta.
    pub fn mk_campaign_action(&mut self, id: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "edit" => self.mk_open_campaign_form(Some(id), window, cx),
            "post" => self.mk_campaign_post(id, cx),
            "ad" => self.mk_open_ad_form(id, None, None, window, cx),
            "lead" => self.mk_campaign_lead(id, window, cx),
            "copy" => self.mk_duplicate_campaign(id, cx),
            "delete" => {
                self.editing_campaign = self.mk_campaign_by_id(id);
                self.mk_ask_delete_campaign(cx);
            }
            "piezas" => self.mk.camp_view = "piezas",
            "anuncios" => self.mk.camp_view = "anuncios",
            "plan" => self.mk.camp_view = "plan",
            _ => {}
        }
        cx.notify();
    }

    /// Elegir el estado de la campaña en su menú.
    pub fn mk_set_campaign_status(&mut self, id: &str, status: &str, cx: &mut Context<Self>) {
        let Some(mut c) = self.mk_campaign_by_id(id).filter(|c| c.status != status) else { return };
        c.status = status.into();
        self.mk_save_campaign(c, cx);
    }

    /// «Duplicar»: la misma desde hoy, planificada y sin gasto, y se abre.
    pub fn mk_duplicate_campaign(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(id) else { return };
        let copy = campaigns::duplicate(&c, &today_iso());
        let new_id = copy.id.clone();
        if self.mk_save_campaign(copy, cx) {
            self.mk_open_campaign(&new_id, cx);
            self.push_toast("Campaña duplicada, desde hoy y sin gasto", Tone::Success, cx);
        }
    }

    /// «Copiar enlace»: tal cual (`plain`) o con la marca de esa red.
    pub fn mk_copy_campaign_link(&mut self, id: &str, kind: &str, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(id) else { return };
        let link = campaigns::link_of(&c, brand_of(self, &c.brand_id)).to_string();
        if link.is_empty() {
            return self.push_toast("La campaña no tiene enlace todavía", Tone::Warning, cx);
        }
        if kind == "plain" {
            self.copy_text_toast(link, "Enlace copiado", cx);
        } else {
            let text = campaigns::tracked_link(&link, kind, false, &c.name);
            self.copy_text_toast(text, format!("Enlace para {} copiado", channel_label(kind)), cx);
        }
    }

    /// Mete una publicación en la campaña o, sin campaña, la saca de la que tenga.
    pub fn mk_post_campaign(&mut self, post: &str, campaign: &str, cx: &mut Context<Self>) {
        let Some(mut x) = self.snapshot.posts.iter().find(|x| x.id == post).cloned() else { return };
        let name = post_name(&x);
        x.campaign_id = campaign.to_string();
        if let Err(e) = self.db.save_post(x) {
            return self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx);
        }
        self.refresh_data();
        self.push_toast(if campaign.is_empty() { format!("{name} ya no está en la campaña") } else { format!("{name} entra en la campaña") }, Tone::Default, cx);
    }

    /// «Nuevo lead» de la campaña: se crea con la campaña y su marca, y se abre.
    pub fn mk_campaign_lead(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(id) else { return };
        let today = today_iso();
        let l = Lead {
            source: "instagram".into(),
            brand_id: c.brand_id.clone(),
            campaign_id: c.id.clone(),
            currency: BASE_CURRENCY.into(),
            stage: "new".into(),
            next_at: Some(today.clone()),
            next_note: "Primer contacto".into(),
            created_on: today,
            stage_at: now_iso(),
            ..Default::default()
        };
        if let Ok(saved) = self.db.save_lead(l) {
            self.refresh_data();
            self.go_section(crate::Section::Leads, cx);
            self.open_lead(&saved.id, window, cx);
        }
    }

    /// «Nueva publicación» de la campaña: de su marca, en ella y desde su inicio (si es futuro).
    pub fn mk_campaign_post(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(id) else { return };
        let today = today_iso();
        let date = if !c.start.is_empty() && c.start > today { c.start.clone() } else { today };
        let brand = if c.brand_id.is_empty() { mk::sorted_brands(&self.snapshot.brands).first().map(|b| b.id.clone()).unwrap_or_default() } else { c.brand_id.clone() };
        self.mk_new_post(Some(&date), None, Some(&brand), Some(&c.id), cx);
    }

    /* ── El formulario de la campaña ── */

    pub fn mk_open_campaign_form(&mut self, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let found = id.and_then(|id| self.mk_campaign_by_id(id));
        let c = found.clone().unwrap_or_else(|| {
            let mut c = mk::new_campaign(&self.snapshot.brands, self.snapshot.campaigns.len(), &today_iso());
            if self.mk.brand != "all" {
                c.brand_id = self.mk.brand.clone();
            }
            c
        });
        let v = BTreeMap::from([
            ("name", c.name.clone()),
            ("brand", c.brand_id.clone()),
            ("status", status_key(&c).to_string()),
            ("platform", campaigns::inferred_platform(&c).to_string()),
            ("campaign_type", c.campaign_type.clone()),
            ("objective", c.objective.clone()),
            ("url", c.url.clone()),
            ("color", if c.color.is_empty() { mk::CAMPAIGN_COLORS[0].into() } else { c.color.clone() }),
            ("icon", c.icon.clone()),
            ("start", c.start.clone()),
            ("end", c.end.clone()),
            ("goal", c.goal.clone()),
            ("budget", forms::amount_text_es(c.budget)),
            ("budget_type", c.budget_type.clone()),
            ("spent", forms::amount_text_es(c.spent)),
            ("currency", currency(&c).to_string()),
            ("target", forms::amount_text_es(c.leads_target)),
            ("per_week", forms::amount_text_es(c.plan.per_week)),
            ("message", c.plan.message.clone()),
            ("notes", c.notes.clone()),
        ]);
        self.editing_campaign = Some(c);
        self.prefill_form(if found.is_some() { ModalKind::EditCampaign } else { ModalKind::NewCampaign }, v, window, cx);
    }

    /// Guarda la campaña (y, nueva, abre su ficha).
    pub fn submit_campaign(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let num = |k: &str| forms::parse_amount_es(v.get(k).map(String::as_str).unwrap_or("")).unwrap_or(0.0).max(0.0);
        let Some(url) = campaigns::clean_link(&text("url")) else { return self.mk_form_error("url", "Escribe una dirección web, como schwarck.com/app", cx) };
        let (start, end) = (text("start"), text("end"));
        if !start.is_empty() && !end.is_empty() && end < start {
            return self.mk_form_error("end", "Termina antes de empezar", cx);
        }
        let Some(mut c) = self.editing_campaign.take() else { return };
        let is_new = !self.snapshot.campaigns.iter().any(|x| x.id == c.id);
        c.name = text("name").chars().take(120).collect();
        c.brand_id = text("brand");
        c.status = Some(text("status")).filter(|s| !s.is_empty()).unwrap_or_else(|| "planned".into());
        c.platform = text("platform");
        c.campaign_type = text("campaign_type");
        c.objective = text("objective");
        c.url = url;
        c.color = Some(text("color")).filter(|s| !s.is_empty()).unwrap_or_else(|| mk::CAMPAIGN_COLORS[0].into());
        c.icon = v.get("icon").cloned().unwrap_or_default();
        (c.start, c.end) = (start, end);
        c.goal = text("goal").chars().take(1000).collect();
        c.budget = num("budget");
        c.budget_type = text("budget_type");
        c.spent = num("spent");
        campaigns::settle_spent(&mut c);
        c.currency = Some(text("currency")).filter(|s| !s.is_empty()).unwrap_or_else(|| BASE_CURRENCY.into());
        c.leads_target = num("target");
        c.plan.per_week = num("per_week").min(50.0);
        c.plan.message = text("message").chars().take(500).collect();
        c.notes = text("notes").chars().take(4000).collect();
        let id = c.id.clone();
        let saved = self.mk_save_campaign(c, cx);
        self.close_modal(cx);
        if is_new && saved {
            self.mk_open_campaign(&id, cx);
        }
    }

    /// «Importar Meta CSV»: lee un exportable de Meta Ads Manager (campañas o anuncios) y actualiza
    /// las métricas, gastos y estados directamente en local (sincronizando después con Supabase).
    pub fn mk_import_meta_csv(&mut self, campaign_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let raw = cx.background_executor().spawn(async move { std::fs::read_to_string(&path).map_err(|e| format!("No se pudo leer el archivo: {e}")) }).await;
            let _ = weak.update_in(cx, move |this, _w, cx| {
                let raw = match raw {
                    Ok(s) => s,
                    Err(e) => return this.push_toast(e, Tone::Danger, cx),
                };
                let rows = match campaigns::parse_meta_csv(&raw) {
                    Ok(r) => r,
                    Err(e) => return this.push_toast(e, Tone::Warning, cx),
                };
                let default_brand = if this.mk.brand != "all" {
                    this.mk.brand.clone()
                } else {
                    mk::sorted_brands(&this.snapshot.brands).first().map(|b| b.id.clone()).unwrap_or_default()
                };
                let (touched, sum) = campaigns::apply_meta_report(&this.snapshot.campaigns, &rows, &default_brand, campaign_id.as_deref());
                for c in touched {
                    let _ = this.db.save_campaign(c);
                }
                this.refresh_data();
                let mut parts = Vec::new();
                if sum.updated_campaigns > 0 {
                    parts.push(count_text(sum.updated_campaigns, "campaña actualizada", "campañas actualizadas"));
                }
                if sum.created_campaigns > 0 {
                    parts.push(count_text(sum.created_campaigns, "campaña creada", "campañas creadas"));
                }
                if sum.updated_ads > 0 {
                    parts.push(count_text(sum.updated_ads, "anuncio actualizado", "anuncios actualizados"));
                }
                let msg = if parts.is_empty() { "No hubo cambios en el CSV de Meta.".into() } else { format!("Meta Ads importado: {}", parts.join(" · ")) };
                this.push_toast(msg, Tone::Success, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Deja el formulario abierto con el aviso en su campo.
    fn mk_form_error(&mut self, key: &'static str, text: &'static str, cx: &mut Context<Self>) {
        self.form_errors.insert(key, text.into());
        cx.notify();
    }

    /// Cambia el plan de una campaña y lo guarda (viaja con ella a Supabase).
    pub fn mk_plan(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut CampaignPlan)) {
        let Some(mut c) = self.mk_campaign_by_id(id) else { return };
        f(&mut c.plan);
        self.mk_save_campaign(c, cx);
    }

    /// «Crear las que faltan»: las ideas que pide el reparto y todavía no existen.
    pub fn mk_plan_fill(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(id) else { return };
        let made = mk::missing_posts(&c, &self.snapshot.brands, &self.snapshot.posts, &today_iso());
        let n = made.len();
        for x in made {
            let _ = self.db.save_post(x);
        }
        self.refresh_data();
        self.push_toast(count_text(n, "idea creada en la campaña", "ideas creadas en la campaña"), Tone::Success, cx);
        cx.notify();
    }

    /* ── Los anuncios ── */

    /// El formulario de un anuncio: el que ya existe, uno que promociona esa publicación o uno suelto.
    pub fn mk_open_ad_form(&mut self, campaign: &str, ad: Option<&str>, post: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.mk_campaign_by_id(campaign) else { return };
        let found = ad.and_then(|id| c.ads.iter().find(|a| a.id == id)).cloned();
        let editing = found.is_some();
        let a = found.unwrap_or_else(|| campaigns::new_ad(&c, post.and_then(|id| self.snapshot.posts.iter().find(|x| x.id == id))));
        let v = BTreeMap::from([
            ("name", if !editing && a.post_id.is_empty() { String::new() } else { a.name.clone() }),
            ("post", a.post_id.clone()),
            ("channel", a.channel.clone()),
            ("status", if a.status.is_empty() { "draft".into() } else { a.status.clone() }),
            ("url", a.url.clone()),
            ("budget", forms::amount_text_es(a.budget)),
            ("spent", forms::amount_text_es(a.spent)),
            ("impressions", forms::amount_text_es(a.impressions)),
            ("reach", forms::amount_text_es(a.reach)),
            ("results", forms::amount_text_es(a.results.max(a.leads))),
            ("cost_per_result", forms::amount_text_es(a.cost_per_result)),
            ("link_clicks", forms::amount_text_es(a.link_clicks)),
            ("clicks", forms::amount_text_es(a.clicks)),
            ("cpc", forms::amount_text_es(a.cpc)),
            ("cost_per_lpv", forms::amount_text_es(a.cost_per_lpv)),
            ("purchases", forms::amount_text_es(a.purchases)),
            ("notes", a.notes.clone()),
            ("__campaign", c.id.clone()),
        ]);
        self.mk.editing_ad = Some((c.id.clone(), a));
        self.prefill_form(if editing { ModalKind::EditAd } else { ModalKind::NewAd }, v, window, cx);
    }

    pub fn submit_ad(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let num = |k: &str| forms::parse_amount_es(v.get(k).map(String::as_str).unwrap_or("")).unwrap_or(0.0).max(0.0);
        let Some(url) = campaigns::clean_link(&text("url")) else { return self.mk_form_error("url", "Escribe una dirección web, como schwarck.com/app", cx) };
        let Some((cid, mut a)) = self.mk.editing_ad.take() else { return };
        let Some(mut c) = self.mk_campaign_by_id(&cid) else {
            self.close_modal(cx);
            return self.push_toast("Esa campaña ya no existe", Tone::Danger, cx);
        };
        a.name = text("name").chars().take(120).collect();
        a.post_id = text("post");
        a.channel = text("channel");
        a.status = text("status");
        a.url = url;
        a.budget = num("budget");
        a.spent = num("spent");
        a.impressions = num("impressions").round();
        a.reach = num("reach").round();
        let res = num("results").round();
        a.results = res;
        a.leads = res;
        a.cost_per_result = num("cost_per_result");
        a.link_clicks = num("link_clicks").round();
        a.clicks = num("clicks").round();
        a.cpc = num("cpc");
        a.cost_per_lpv = num("cost_per_lpv");
        a.purchases = num("purchases").round();
        a.notes = text("notes").chars().take(500).collect();
        campaigns::put_ad(&mut c, a);
        self.mk_save_campaign(c, cx);
        self.close_modal(cx);
        if self.mk.campaign.as_deref() == Some(&cid) {
            self.mk.camp_view = "anuncios";
        }
        cx.notify();
    }

    pub fn mk_set_ad_status(&mut self, campaign: &str, ad: &str, status: &str, cx: &mut Context<Self>) {
        let Some(mut c) = self.mk_campaign_by_id(campaign) else { return };
        if let Some(a) = c.ads.iter_mut().find(|a| a.id == ad) {
            a.status = status.into();
            self.mk_save_campaign(c, cx);
        }
    }

    pub fn mk_ask_remove_ad(&mut self, campaign: &str, ad: &str, cx: &mut Context<Self>) {
        let Some(name) = self.mk_campaign_by_id(campaign).and_then(|c| c.ads.into_iter().find(|a| a.id == ad)).map(|a| a.name) else { return };
        self.request_delete(
            ConfirmDelete { table: "__campaign_ad__", ids: vec![campaign.into(), ad.into()], heading: format!("¿Quitar «{name}»?"), message: "Se va con sus resultados, y lo que gastó deja de contar en la campaña. La publicación se queda.".into(), close_editor: false },
            cx,
        );
    }

    pub fn mk_remove_ad(&mut self, campaign: &str, ad: &str, cx: &mut Context<Self>) {
        let Some(mut c) = self.mk_campaign_by_id(campaign) else { return };
        campaigns::remove_ad(&mut c, ad);
        if self.mk_save_campaign(c, cx) {
            self.push_toast("Anuncio quitado", Tone::Default, cx);
        }
    }

    /// Las publicaciones que puede promocionar el anuncio abierto: las de su campaña.
    pub(crate) fn mk_ad_post_options(&self) -> Vec<(String, String)> {
        let campaign = self.form_values.get("__campaign").cloned().unwrap_or_default();
        let mut posts: Vec<&Post> = self.snapshot.posts.iter().filter(|x| !campaign.is_empty() && x.campaign_id == campaign).collect();
        posts.sort_by(|a, b| mk::by_date(a, b));
        std::iter::once((String::new(), "Ninguna: va por su cuenta".to_string())).chain(posts.into_iter().map(|x| (x.id.clone(), post_name(x)))).collect()
    }

    /* ── Quitar una campaña ── */

    /// La papelera del formulario de campaña y «Eliminar» de su menú.
    pub fn mk_ask_delete_campaign(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.editing_campaign.clone() else { return };
        let message = if c.ads.is_empty() { "Sus publicaciones y leads se quedan, sin campaña." } else { "Sus publicaciones y leads se quedan, sin campaña. Sus anuncios se van con ella." };
        self.request_delete(ConfirmDelete { table: "crm_campaigns", ids: vec![c.id.clone()], heading: format!("¿Eliminar «{}»?", campaign_name(&c)), message: message.into(), close_editor: true }, cx);
    }

    /// Borrarla: sus publicaciones y leads se quedan, sin campaña.
    pub fn mk_delete_campaign_now(&mut self, id: &str, cx: &mut Context<Self>) {
        for mut x in self.snapshot.posts.iter().filter(|x| x.campaign_id == id).cloned().collect::<Vec<_>>() {
            x.campaign_id.clear();
            let _ = self.db.save_post(x);
        }
        for mut l in self.snapshot.leads.iter().filter(|l| l.campaign_id == id).cloned().collect::<Vec<_>>() {
            l.campaign_id.clear();
            let _ = self.db.save_lead(l);
        }
        let _ = self.db.delete_campaign(id);
        self.editing_campaign = None;
        self.close_modal(cx);
        self.refresh_data();
        self.push_toast("Campaña eliminada", Tone::Default, cx);
        self.mk_go_view("campanas", cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_and_steps_match_the_core() {
        assert_eq!(AD_STATES.map(|(k, l, _)| (k, l)), campaigns::AD_STATUS);
        assert_eq!(CAMPAIGN_STATES.map(|(k, l, _)| (k, l)), mk::CAMPAIGN_STATUS);
        let mut plan = CampaignPlan::default();
        plan_step(&mut plan, "f", "reel", true);
        plan_step(&mut plan, "r", "tof", true);
        plan_step(&mut plan, "r", "tof", false);
        assert_eq!(plan.formats.get("reel"), Some(&1));
        assert!(plan.roles.is_empty(), "a cero, se quita");
        plan_step(&mut plan, "f", "carrusel", false);
        assert_eq!(plan.formats.len(), 1);
        assert_eq!(pace_text(Pace::Ended(0)).0, "Terminó");
    }
}
