//! Crecer › Marketing: la cabecera, las vistas (el Resumen con los widgets, en
//! `marketing_hub.rs`, y Calendario, Tablero, Campañas, Resultados, Copias, Feed y Marcas) y el
//! selector de marca. Nació 1:1 con `Marketing.jsx` y `MarketingMas.jsx` de la web; desde que la
//! web dejó de mantenerse, el escritorio y el teléfono comparten los datos por Supabase y el
//! diseño ya no tiene que seguirla. La pieza, la campaña y la marca abiertas están en
//! `marketing_pages.rs`. Las reglas son las de `schwarck_core::marketing`.

use crate::customers::panel;
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::tasks::ring;
use crate::{SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{linear_color_stop, linear_gradient};
use gpui::{
    StyledImage, AnyElement, AppContext, ClickEvent, Context, Div, DragMoveEvent, ElementId, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use schwarck_core::marketing::{self as mk};
use schwarck_core::models::{BASE_CURRENCY, Brand, Campaign, Post, date_text_es, money, short_date_es, today_iso};
use schwarck_ui::*;

/// `MARCA_KEY`, `negocio-marketing-vista` y `negocio-marketing-periodo`.
pub const BRAND_META: &str = "ui:negocio-marketing-marca";
/// La vista que se recuerda. Clave nueva desde que existe el Resumen: con la de antes se abría en
/// Calendario y el hub no se llegaba a ver.
pub const VIEW_META: &str = "ui:crecer-marketing-vista";
pub const PERIOD_META: &str = "ui:negocio-marketing-periodo";
/// Crear el portal de cada marca nueva sin pedirlo (`"1"`); apagado de fábrica.
pub const AUTO_PORTAL_META: &str = "ui:marca-portal-auto";

/// El menú abierto en Marketing.
#[derive(Clone, PartialEq, Debug)]
pub enum MkMenu {
    /// El selector de marca.
    Brands,
    /// El «⋮» (o el clic derecho) de una tarjeta del tablero.
    Card(String, Option<Point<Pixels>>),
    /// «Plantilla» del copy de Instagram.
    Template,
}

/// Lo que recuerda la pantalla de Marketing y los campos de la pieza y de la marca abiertas.
pub struct MkUi {
    pub view: &'static str,
    pub brand: String,
    pub ym: String,
    pub post: Option<String>,
    pub campaign: Option<String>,
    pub brand_page: Option<String>,
    pub copy_scope: &'static str,
    /// La marca recién creada que espera su portal: se crea al salir de su ficha, ya con nombre.
    pub portal_pending: Option<String>,
    /// El calendario o sus copys (`cal` o `copys`).
    pub cal_mode: &'static str,
    pub copy_fb: bool,
    pub period: &'static str,
    pub drafts: bool,
    pub dark: bool,
    /// «… más» del copy en la vista previa.
    pub preview_open: bool,
    pub menu: Option<MkMenu>,
    pub seq: u64,
    /// El tablero: la tarjeta que se arrastra (y su alto) y la columna donde caería.
    pub drag: Option<(String, f32)>,
    pub drop: Option<&'static str>,
    /// El feed: la casilla sobre la que se suelta.
    pub feed_over: Option<String>,
    /// La marca del feed (el del Resumen y la vista Feed) cuando arriba están «Todas las marcas».
    pub feed_brand: String,
    /// La campaña cuyas piezas se resaltan en el visor del feed del Resumen.
    pub feed_campaign: Option<String>,
    // La pieza.
    pub title: Entity<InputState>,
    pub time: Entity<InputState>,
    pub hashtags: Entity<InputState>,
    pub url: Entity<InputState>,
    pub script: Entity<TextareaState>,
    pub copy_ig: Entity<TextareaState>,
    pub copy_fb_in: Entity<TextareaState>,
    pub notes: Entity<TextareaState>,
    pub loaded: Option<String>,
    // La marca.
    pub b_inputs: Vec<(&'static str, Entity<InputState>)>,
    pub b_areas: Vec<(&'static str, Entity<TextareaState>)>,
    pub b_loaded: Option<String>,
}

/// Los de varias líneas (y sus filas).
pub const BRAND_AREAS: [(&str, usize); 6] = [("tone", 2), ("audience", 2), ("pillars", 3), ("hashtags", 2), ("hashtagSets", 3), ("guidelines", 3)];

impl MkUi {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>, view: &'static str, brand: String, period: &'static str) -> Self {
        let input = |cx: &mut Context<SchwarckApp>, window: &mut Window, ph: &str| {
            let ph = ph.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let area = |cx: &mut Context<SchwarckApp>, window: &mut Window, rows: usize, ph: &str| {
            let ph = ph.to_string();
            cx.new(|cx| TextareaState::new(window, cx).rows(rows).placeholder(ph))
        };
        let title = input(cx, window, "De qué va la publicación");
        let time = input(cx, window, "--:--");
        let hashtags = input(cx, window, "#marca #tema");
        let url = input(cx, window, "https://instagram.com/p/…");
        let script = area(cx, window, 4, "0–3 s: gancho…");
        let copy_ig = area(cx, window, 8, "El texto de la publicación…");
        let copy_fb_in = area(cx, window, 8, "El texto para Facebook…");
        let notes = area(cx, window, 3, "");
        for (key, st) in [("title", &title), ("time", &time), ("hashtags", &hashtags), ("url", &url)] {
            cx.subscribe_in(st, window, move |this, st, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    this.mk_post_field(key, text, cx);
                }
                _ => cx.notify(),
            })
            .detach();
        }
        for (key, st) in [("visualScript", &script), ("copyIg", &copy_ig), ("copyFb", &copy_fb_in), ("notes", &notes)] {
            cx.subscribe_in(st, window, move |this, st, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    this.mk_post_field(key, text, cx);
                }
                _ => cx.notify(),
            })
            .detach();
        }
        let placeholders: [(&str, &str); 11] = [
            ("name", ""),
            ("handle", "@marca"),
            ("industry", ""),
            ("fonts", ""),
            ("cadence", "0"),
            ("followers", "0"),
            ("cta", ""),
            ("link", "https://…"),
            ("primary", ""),
            ("secondary", ""),
            ("accent", ""),
        ];
        let mut b_inputs = Vec::new();
        for (key, ph) in placeholders {
            let st = input(cx, window, ph);
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    this.mk_brand_field(key, text, cx);
                }
                _ => cx.notify(),
            })
            .detach();
            b_inputs.push((key, st));
        }
        let area_ph = |k: &str| if k == "hashtagSets" { "Finanzas: #ahorro #presupuesto\nVenezuela: #venezuela #caracas" } else { "" };
        let mut b_areas = Vec::new();
        for (key, rows) in BRAND_AREAS {
            let st = area(cx, window, rows, area_ph(key));
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    this.mk_brand_field(key, text, cx);
                }
                _ => cx.notify(),
            })
            .detach();
            b_areas.push((key, st));
        }
        Self {
            view,
            brand,
            ym: today_iso().get(..7).unwrap_or("2026-12").to_string(),
            post: None,
            campaign: None,
            brand_page: None,
            copy_scope: "upcoming",
            portal_pending: None,
            cal_mode: "cal",
            copy_fb: false,
            period,
            drafts: false,
            dark: false,
            preview_open: false,
            menu: None,
            seq: 0,
            drag: None,
            drop: None,
            feed_over: None,
            feed_brand: String::new(),
            feed_campaign: None,
            title,
            time,
            hashtags,
            url,
            script,
            copy_ig,
            copy_fb_in,
            notes,
            loaded: None,
            b_inputs,
            b_areas,
            b_loaded: None,
        }
    }

    /// Todos los campos de texto (para el anillo de foco).
    pub fn inputs(&self) -> Vec<&Entity<InputState>> {
        let mut v = vec![&self.title, &self.time, &self.hashtags, &self.url];
        v.extend(self.b_inputs.iter().map(|(_, e)| e));
        v
    }

    pub fn b_input(&self, key: &str) -> &Entity<InputState> {
        &self.b_inputs.iter().find(|(k, _)| *k == key).expect("campo de marca").1
    }

    pub fn b_area(&self, key: &str) -> &Entity<TextareaState> {
        &self.b_areas.iter().find(|(k, _)| *k == key).expect("campo de marca").1
    }
}

/* ── Piezas comunes ────────────────────────────────────────────────────── */

pub(crate) fn hexc(c: &str) -> Hsla {
    color_from_hex(mk::hex(c))
}

pub(crate) fn brand_of<'a>(app: &'a SchwarckApp, id: &str) -> Option<&'a Brand> {
    app.snapshot.brands.iter().find(|b| !id.is_empty() && b.id == id)
}

/// La marca del feed: la elegida arriba; con «Todas las marcas», la última vista en el feed o la
/// primera.
pub(crate) fn feed_brand<'a>(app: &'a SchwarckApp, chosen: &str) -> Option<&'a Brand> {
    brand_of(app, chosen).or_else(|| brand_of(app, &app.mk.feed_brand)).or_else(|| mk::sorted_brands(&app.snapshot.brands).first().copied())
}

/// `STATUS_COLOR` de una etapa.
pub(crate) fn status_tone(s: &str) -> Tone {
    match s {
        "guion" | "diseno" => Tone::Accent,
        "aprobado" | "publicado" => Tone::Success,
        "programado" => Tone::Warning,
        _ => Tone::Default,
    }
}

/// `POST_ICON`.
pub(crate) fn status_icon(s: &str) -> IconName {
    match s {
        "idea" => IconName::Bulb,
        "guion" => IconName::PencilToSquare,
        "diseno" => IconName::Palette,
        "aprobado" => IconName::CircleCheck,
        "programado" => IconName::Clock,
        "publicado" => IconName::PaperPlane,
        _ => IconName::Flag,
    }
}

/// `PostStatus`: `Chip size="sm" variant="soft"` con su color.
pub(crate) fn post_status_chip(s: &str, p: Palette) -> Div {
    hero_chip_sized(mk::status_label(s), status_tone(s), ChipVariant::Soft, ChipSize::Sm, None, false, p)
}

/// `BrandMark`: el logo (se ve en la web) o la inicial blanca sobre el color de la marca.
pub(crate) fn brand_mark(b: Option<&Brand>, size: f32, radius: f32) -> Div {
    let first: String = b.and_then(|b| b.name.chars().next()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    // Su icono o su imagen (como los espacios); si no tiene, un logo guardado como imagen; si no, la inicial.
    if let Some(b) = b {
        let mark = if !b.icon.is_empty() {
            b.icon.clone()
        } else if b.logo.starts_with("data:image/") && !b.logo.starts_with("data:image/svg") {
            format!("img:{}", b.logo)
        } else {
            String::new()
        };
        if crate::marks::parse(&mark) != crate::marks::Mark::Letters {
            return div().flex_none().child(crate::marks::mark_view(&mark, &first, hexc(&mk::brand_color(Some(b))), size));
        }
    }
    let _ = radius;
    div()
        .size(px(size))
        .flex_none()
        .rounded(px((size * 0.28).round()))
        .bg(hexc(&mk::brand_color(b)))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(if size >= 40.0 { 14.0 } else { 10.0 }))
        .font_weight(FontWeight::BOLD)
        .text_color(gpui::white())
        .child(first)
}

/// `BrandDot`.
fn brand_dot(app: &SchwarckApp, post: &Post) -> Div {
    div().size(px(8.0)).flex_none().rounded_full().bg(hexc(&mk::brand_color(brand_of(app, &post.brand_id))))
}

/// «lun, 7 dic»: `toLocaleDateString('es', { weekday: 'short', day: 'numeric', month: 'short' })`.
pub(crate) fn weekday_date(iso: &str) -> String {
    const WD: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    match chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d") {
        Ok(d) => {
            use chrono::Datelike;
            format!("{}, {}", WD[d.weekday().num_days_from_monday() as usize], short_date_es(iso))
        }
        Err(_) => String::new(),
    }
}

/* ── La pantalla ───────────────────────────────────────────────────────── */

pub fn render_marketing(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    if let Some(id) = app.mk.post.clone() {
        return crate::marketing_pages::render_post(app, &id, p, cx);
    }
    if let Some(id) = app.mk.campaign.clone() {
        return crate::marketing_pages::render_campaign(app, &id, p, cx);
    }
    if let Some(id) = app.mk.brand_page.clone() {
        return crate::marketing_pages::render_brand(app, &id, p, cx);
    }
    let today = today_iso();
    let new_btn = hero_button_md("mk-new", Some(IconName::Plus), "Nueva publicación", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.mk_new_post(None, None, None, None, cx)));
    // F11: Claude ve tus marcas y carga el calendario del mes (`negocio-mcp`).
    let claude_btn = hero_button_md("mk-claude", Some(IconName::Sparkles), "Conectar Claude", BtnVariant::Secondary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.mk_open_claude(cx)));
    // Arriba a la derecha: la marca (un desplegable con el icono de cada una), Claude y «Nueva».
    let mut actions = div().flex().flex_wrap().items_center().gap(px(8.0));
    if app.mk.view != "marcas" {
        actions = actions.child(brand_switcher(app, p, cx));
    }
    let actions = actions.child(claude_btn).child(new_btn).into_any_element();
    let header = page_header("CRECER", "Marketing", "El contenido de tus marcas: planificarlo, escribirlo, publicarlo y medirlo.", Some(actions), p);

    // Las vistas (`Segment`) y, a su derecha y a su altura, el periodo.
    let icon_of = |v: &str| match v {
        "resumen" => IconName::LayoutHeaderCellsLarge,
        "calendario" => IconName::Calendar,
        "tablero" => IconName::LayoutColumns,
        "campanas" => IconName::Flag,
        "resultados" => IconName::ChartColumn,
        "feed" => IconName::LayoutCellsLarge,
        _ => IconName::Palette,
    };
    let vidx = mk::VIEWS.iter().position(|(k, _)| *k == app.mk.view).unwrap_or(0);
    let items: Vec<AnyElement> = mk::VIEWS
        .iter()
        .enumerate()
        .map(|(i, &(key, label))| {
            tab_item(ElementId::Name(format!("mk-v-{key}").into()), Some(icon_of(key)), label, i == vidx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_go_view(key, cx)))
                .into_any_element()
        })
        .collect();
    let segment = div().id("mk-seg-scroll").max_w_full().overflow_x_scroll().child(sliding_tabs(&app.tabs_reg, "mk-views", vidx, TabsVariant::Track, items, p));
    let mut bar = div().w_full().flex().flex_wrap().items_center().justify_between().gap(px(12.0)).child(segment);
    // Solo donde cambia lo que se ve: las campañas tienen sus fechas y el feed enseña todo el perfil.
    if matches!(app.mk.view, "resumen" | "resultados") {
        let mut right = div().flex().flex_wrap().items_center().gap(px(8.0)).child(period_tabs(app, p, cx));
        if app.mk.view == "resumen" && app.boards.editing != Some("marketing") {
            right = right.child(crate::board::edit_button(app, "marketing", p, cx));
        }
        bar = bar.child(right);
    }

    let chosen = app.mk.brand.clone();
    let posts: Vec<&Post> = app.snapshot.posts.iter().filter(|x| chosen == "all" || x.brand_id == chosen).collect();
    let body: AnyElement = match app.mk.view {
        "calendario" => calendario(app, &posts, &today, p, cx),
        "tablero" => tablero(app, &posts, p, cx),
        "campanas" => campanas(app, &chosen, p, cx),
        "resultados" => resultados(app, &chosen, &today, p, cx),
        "feed" => feed(app, &chosen, &today, p, cx),
        "marcas" => marcas(app, &today, p, cx),
        _ => crate::marketing_hub::render_hub(app, &chosen, &today, p, cx),
    };
    div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(24.0)).child(header).child(bar).child(div().w_full().min_w(px(0.0)).child(body)).into_any_element()
}

/// El periodo de Marketing (Resumen y Resultados), a la derecha de las vistas y con su misma altura: pestañas con el indicador que se desliza.
fn period_tabs(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let idx = mk::PERIODS.iter().position(|(k, _)| *k == app.mk.period).unwrap_or(2);
    let items: Vec<AnyElement> = mk::PERIODS
        .iter()
        .enumerate()
        .map(|(i, &(k, l))| {
            tab_item(ElementId::Name(format!("mk-per-{k}").into()), None, l, i == idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk.period = k;
                    let _ = this.db.set_meta(PERIOD_META, k);
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    div().flex_none().child(sliding_tabs(&app.tabs_reg, "mk-period", idx, TabsVariant::Track, items, p)).into_any_element()
}

/// La marca que se ve: un botón con su icono y su nombre que abre la lista de marcas (con «Todas»
/// salvo en el feed), cada una con su icono, su usuario y una marca en la elegida.
fn brand_switcher(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let brands = mk::sorted_brands(&app.snapshot.brands);
    let allow_all = app.mk.view != "feed";
    let mut opts: Vec<(String, String, String)> = Vec::new();
    if allow_all {
        opts.push(("all".into(), "Todas las marcas".into(), format!("{} {}", brands.len(), if brands.len() == 1 { "marca" } else { "marcas" })));
    }
    opts.extend(brands.iter().map(|b| (b.id.clone(), b.name.clone(), b.handle.clone())));
    if opts.is_empty() {
        return div().into_any_element();
    }
    let value = if !allow_all && app.mk.brand == "all" { feed_brand(app, "all").map(|b| b.id.clone()).unwrap_or_default() } else { app.mk.brand.clone() };
    let i = opts.iter().position(|(id, _, _)| *id == value).unwrap_or(0);
    let mark = |id: &str, side: f32| -> AnyElement {
        if id == "all" {
            div()
                .size(px(side))
                .flex_none()
                .rounded(px((side * 0.28).round()))
                .bg(p.surface_tertiary)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::LayoutCellsLarge, (side * 0.55).round(), p.fg))
                .into_any_element()
        } else {
            brand_mark(brand_of(app, id), side, 6.0).into_any_element()
        }
    };
    let open = app.mk.menu == Some(MkMenu::Brands);
    let cur = opts[i].clone();
    let sec = resolve_button_colors(BtnVariant::Secondary, p);
    let trigger = div()
        .id("mk-br-pick")
        .debug_selector(|| "mk-br-pick".into())
        .h(px(36.0))
        .pl(px(6.0))
        .pr(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .rounded_full()
        .bg(if open { sec.1 } else { sec.0 })
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |s| s.bg(sec.1))
        .child(mark(&cur.0, 24.0))
        .child(div().max_w(px(180.0)).truncate().child(cur.1.clone()))
        .child(icon(if open { IconName::ChevronUp } else { IconName::ChevronDown }, 14.0, p.muted))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.mk_toggle_menu(MkMenu::Brands, cx)))
        .pressable(None, 999.0, p);
    let mut wrap = div().relative().flex_none().child(trigger);
    if open {
        let mut rows: Vec<AnyElement> = Vec::new();
        for (k, (id, name, sub)) in opts.iter().enumerate() {
            if k == 1 && allow_all {
                rows.push(div().my(px(3.0)).child(separator_h(p)).into_any_element());
            }
            let pick = id.clone();
            let lead = mark(id, 28.0);
            let row = dropdown_item_lead(
                ElementId::Name(format!("mk-br-o-{k}").into()),
                Some(lead),
                name.clone(),
                (!sub.is_empty()).then(|| sub.clone().into()),
                None,
                false,
                p,
            )
            .debug_selector(move || format!("mk-br-o-{k}"))
            .children((*id == cur.0).then(|| div().flex_none().child(icon(IconName::Check, 16.0, p.accent))))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_set_brand(&pick, cx)));
            rows.push(row.into_any_element());
        }
        rows.push(div().my(px(3.0)).child(separator_h(p)).into_any_element());
        rows.push(
            dropdown_item("mk-br-manage", Some(IconName::Palette), "Gestionar marcas", None, None, false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.menu = None;
                    this.mk_go_view("marcas", cx);
                }))
                .into_any_element(),
        );
        wrap = wrap.child(div().absolute().top(px(42.0)).right_0().child(below_end(app.mk.seq, 40.0, panel_box(280.0, rows, p))));
    }
    wrap.into_any_element()
}

/* ── Calendario ────────────────────────────────────────────────────────── */

fn calendario(app: &SchwarckApp, posts: &[&Post], today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ym = app.mk.ym.clone();
    let (days, weeks) = mk::month_grid(&ym);
    let month_posts: Vec<&&Post> = posts.iter().filter(|x| x.date.get(..7) == Some(ym.as_str())).collect();
    let nav = button_group(
        vec![
            group_segment_button_edge("mk-cal-prev", Some(IconName::ChevronLeft), None, BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Left, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.ym = mk::shift_month(&this.mk.ym, -1);
                    cx.notify();
                }))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-cal-today", None, Some("Hoy".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Middle, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.ym = today_iso().get(..7).unwrap_or("").to_string();
                    cx.notify();
                }))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-cal-next", Some(IconName::ChevronRight), None, BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Right, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.ym = mk::shift_month(&this.mk.ym, 1);
                    cx.notify();
                }))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    );
    // El calendario o los copys del mismo calendario (antes era una vista aparte).
    const MODES: [(&str, &str, IconName); 2] = [("cal", "Calendario", IconName::Calendar), ("copys", "Copys", IconName::Copy)];
    let mode_idx = MODES.iter().position(|(k, _, _)| *k == app.mk.cal_mode).unwrap_or(0);
    let mode_items: Vec<AnyElement> = MODES
        .iter()
        .enumerate()
        .map(|(i, &(k, l, ico))| {
            tab_item(ElementId::Name(format!("mk-cal-mode-{k}").into()), Some(ico), l, i == mode_idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk.cal_mode = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().flex().items_center().gap(px(16.0)).child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(schwarck_core::dinero::month_text(&ym))).child(sliding_tabs(&app.tabs_reg, "mk-cal-mode", mode_idx, TabsVariant::Track, mode_items, p)))
        .child(nav);
    let out = div().w_full().flex().flex_col().gap(px(16.0)).child(head);
    if app.mk.cal_mode == "copys" {
        return out.child(copias(app, posts, today, p, cx)).into_any_element();
    }

    // El mes, en un recuadro: siete columnas que se reparten su ancho.
    let mut grid = div().w_full().flex().flex_col().gap(px(4.0));
    let mut week_head = div().flex().gap(px(4.0));
    for d in ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"] {
        week_head = week_head.child(div().flex_1().px(px(4.0)).pb(px(4.0)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(d.to_uppercase()));
    }
    grid = grid.child(week_head);
    for w in 0..weeks {
        let mut row = div().flex().gap(px(4.0));
        for iso in &days[w * 7..w * 7 + 7] {
            let mut list: Vec<&&Post> = posts.iter().filter(|x| x.date == *iso).collect();
            list.sort_by(|a, b| a.time.cmp(&b.time));
            let out_month = iso.get(..7) != Some(ym.as_str());
            let is_today = iso == today;
            let day: u32 = iso.get(8..).and_then(|d| d.parse().ok()).unwrap_or(0);
            let mut top = div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().when(is_today, |d| d.font_weight(FontWeight::SEMIBOLD).text_color(p.accent)).when(!is_today, |d| d.text_color(p.muted)).child(day.to_string()));
            let day_group: SharedString = format!("mk-day-{iso}").into();
            if !out_month {
                let d = iso.clone();
                let hover = p.surface_tertiary;
                top = top.child(
                    div()
                        .id(ElementId::Name(format!("mk-cal-add-{iso}").into()))
                        .size(px(20.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .when(!is_today, |d| d.opacity(0.0).group_hover(day_group.clone(), |s| s.opacity(1.0)))
                        .child(icon(IconName::Plus, 12.0, p.fg))
                        .tip(format!("Nueva publicación el {}", short_date_es(iso)), p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_new_post(Some(&d), None, None, None, cx))),
                );
            }
            let mut cell = div()
                .group(day_group)
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(84.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .rounded(px(14.0))
                .p(px(5.0))
                .when(out_month, |d| d.opacity(0.4))
                .when(!out_month, |d| d.bg(p.surface_secondary))
                .when(is_today, |d| d.border_2().border_color(p.accent))
                .child(top);
            for x in list.iter().take(2) {
                cell = cell.child(post_chip(app, x, p, cx));
            }
            if list.len() > 2 {
                cell = cell.child(div().px(px(4.0)).text_size(px(10.0)).text_color(p.muted).child(format!("+{} más", list.len() - 2)));
            }
            row = row.child(cell);
        }
        grid = grid.child(row);
    }
    let calendar = surface_card(p).debug_selector(|| "mk-cal".into()).flex_none().w_full().p(px(12.0)).child(div().id("mk-cal-scroll").w_full().min_w(px(0.0)).overflow_x_scroll().child(div().min_w(px(520.0)).child(grid)));

    let wide = app.view_w >= 1180.0;
    let brief = month_brief(app, &month_posts, &ym, today, wide, p, cx);
    let top = if wide {
        // El resumen se pone a la altura del calendario y su lista se desliza dentro.
        div()
            .w_full()
            .flex()
            .items_stretch()
            .gap(px(16.0))
            .child(div().flex_none().w(gpui::relative(0.58)).min_w(px(560.0)).child(calendar))
            .child(div().flex_1().min_w(px(320.0)).min_h(px(520.0)).relative().child(div().absolute().inset_0().debug_selector(|| "mk-brief".into()).child(brief)))
    } else {
        div().w_full().flex().flex_col().gap(px(16.0)).child(calendar).child(brief)
    };
    out.child(top).child(month_review(app, &month_posts, &ym, today, p, cx)).into_any_element()
}

/// Dónde se publica una pieza: la red por su formato y la cuenta de su marca.
fn where_text(app: &SchwarckApp, x: &Post) -> String {
    let net = match x.format.as_str() {
        "video" => "YouTube",
        "historia" => "Historias",
        _ => "Instagram",
    };
    match brand_of(app, &x.brand_id).map(|b| b.handle.trim().to_string()).filter(|h| !h.is_empty()) {
        Some(h) => format!("{net} · {h}"),
        None => net.to_string(),
    }
}

/// Al lado del calendario: cómo va el mes (cifras y embudo) y la línea de tiempo de lo que sale.
fn month_brief(app: &SchwarckApp, month_posts: &[&&Post], ym: &str, today: &str, fill: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let total = month_posts.len();
    let count = |f: &dyn Fn(&Post) -> bool| month_posts.iter().filter(|x| f(x)).count();
    let published = count(&|x| x.status == "publicado");
    let ready = count(&|x| matches!(x.status.as_str(), "aprobado" | "programado"));
    let prep = count(&|x| matches!(x.status.as_str(), "idea" | "guion" | "diseno"));
    let stat = |value: usize, label: &str, tone: Tone| {
        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(10.0))
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(if tone == Tone::Default { p.fg } else { p.tone_fg(tone) }).child(value.to_string()))
            .child(div().truncate().text_xs().text_color(p.muted).child(label.to_string()))
    };
    let stats = div().flex().gap(px(8.0)).child(stat(total, "En el mes", Tone::Default)).child(stat(published, "Publicadas", Tone::Success)).child(stat(ready, "Listas", Tone::Accent)).child(stat(prep, "Por preparar", Tone::Warning));
    let denom = total.max(1) as f32;
    let mut meters = div().grid().grid_cols(2).gap(px(10.0));
    for (key, label, ..) in mk::ROLES {
        let n = month_posts.iter().filter(|x| x.role == key).count();
        meters = meters.child(hero_meter_sm(label, n.to_string(), n as f32 / denom, hexc(&format!("#{:06x}", mk::role_hex(key))), p));
    }

    // La línea de tiempo: de hoy (o del día 1 si el mes ya pasó) al final del mes.
    let from = if today.starts_with(ym) { today.to_string() } else { format!("{ym}-01") };
    let mut coming: Vec<&Post> = month_posts.iter().map(|x| **x).filter(|x| x.date >= from || !today.starts_with(ym)).collect();
    coming.sort_by(|a, b| format!("{}{}", a.date, a.time).cmp(&format!("{}{}", b.date, b.time)));
    // Una sola línea que baja por la izquierda y une los puntos: cada fila estira su carril a
    // todo su alto, así que dos publicaciones del mismo día (y el cambio de día) quedan unidas.
    enum Row<'a> {
        Day(&'a str),
        Item(&'a Post),
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut last_day = "";
    for x in &coming {
        if x.date != last_day {
            last_day = x.date.as_str();
            rows.push(Row::Day(x.date.as_str()));
        }
        rows.push(Row::Item(x));
    }
    let last_item = rows.iter().rposition(|r| matches!(r, Row::Item(_)));
    const DOT_Y: f32 = 12.0;
    let line = |top: Option<f32>, bottom_at_dot: bool| {
        let l = div().absolute().left(px(5.0)).w(px(2.0)).bg(p.border);
        let l = match top {
            Some(t) => l.top(px(t)),
            None => l.top(px(0.0)),
        };
        if bottom_at_dot { l.h(px(DOT_Y)) } else { l.bottom(px(0.0)) }
    };
    let mut timeline = div().w_full().flex().flex_col().pr(px(6.0));
    for (i, r) in rows.iter().enumerate() {
        match r {
            Row::Day(day) => {
                let label = if *day == today { "Hoy".to_string() } else { weekday_date(day) };
                timeline = timeline.child(
                    div()
                        .flex()
                        .items_stretch()
                        .gap(px(10.0))
                        .child(div().relative().w(px(12.0)).flex_none().when(i > 0, |d| d.child(line(None, false))))
                        .child(div().flex_1().min_w(px(0.0)).pt(px(if i == 0 { 0.0 } else { 10.0 })).pb(px(4.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if *day == today { p.accent } else { p.muted }).child(label.to_uppercase())),
                );
            }
            Row::Item(x) => {
                let id = x.id.clone();
                let first = matches!(rows.get(i.wrapping_sub(1)), Some(Row::Day(_))) && i == 1;
                let last = Some(i) == last_item;
                let dot = hexc(&mk::brand_color(brand_of(app, &x.brand_id)));
                let mut rail = div().relative().w(px(12.0)).flex_none();
                if !(first && last) {
                    rail = rail.child(if first { line(Some(DOT_Y), false) } else { line(None, last) });
                }
                rail = rail.child(div().absolute().left(px(1.0)).top(px(DOT_Y - 5.0)).size(px(10.0)).rounded_full().border_2().border_color(p.surface).bg(dot));
                timeline = timeline.child(
                    div()
                        .flex()
                        .items_stretch()
                        .gap(px(10.0))
                        .child(rail)
                        .child(
                            div()
                                .id(ElementId::Name(format!("mk-tl-{}", x.id).into()))
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_start()
                                .gap(px(8.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .my(px(1.0))
                                .rounded(px(12.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(p.surface_secondary))
                                .child(
                                    div()
                                        .flex()
                                        .min_w(px(0.0))
                                        .flex_1()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(div().flex().items_center().gap(px(6.0)).child(div().flex_none().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if x.time.is_empty() { "—".to_string() } else { x.time.clone() })).child(div().min_w(px(0.0)).truncate().text_sm().text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })))
                                        .child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", where_text(app, x), mk::format_label(&x.format)))),
                                )
                                .child(div().flex_none().pt(px(2.0)).child(post_status_chip(&x.status, p)))
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))),
                        ),
                );
            }
        }
    }
    if coming.is_empty() {
        timeline = timeline.child(div().py(px(12.0)).text_sm().text_color(p.muted).child(if today.starts_with(ym) { "Nada más este mes. Pulsa un día para planificar." } else { "Sin publicaciones este mes." }));
    }
    // Todo el mes, deslizándose dentro de la tarjeta (con su sombra arriba y abajo).
    let scroller = div().id("mk-tl-scroll").debug_selector(|| "mk-tl-scroll".into()).w_full().h_full().min_h(px(0.0)).overflow_y_scroll().child(timeline);
    let timeline_box = div()
        .w_full()
        .min_h(px(0.0))
        .when(fill, |d| d.flex_1())
        .when(!fill, |d| d.h(px(320.0)))
        .child(scroll_shadow("mk-tl-ss", scroller, ScrollAxis::Vertical, p.surface).rounded(12.0));
    surface_card(p)
        .w_full()
        .when(fill, |d| d.h_full())
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(16.0))
        .child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("El mes de un vistazo")).child(div().text_xs().text_color(p.muted).child("Cuántas hay, en qué punto y su papel en el embudo")))
        .child(stats)
        .child(meters)
        .child(separator_h(p))
        .child(div().flex().items_baseline().justify_between().gap(px(8.0)).child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Lo que sale")).child(div().text_xs().text_color(p.muted).child("Cuándo y dónde se publica cada una"))).child(div().flex_none().text_xs().text_color(p.muted).child(match coming.len() { 0 => String::new(), 1 => "1 pieza".into(), n => format!("{n} piezas") })))
        .child(timeline_box)
}

/// Debajo del calendario: el mes semana a semana frente al ritmo de las marcas, con lo que falta
/// planificar en cada una, y lo más destacado de lo publicado.
fn month_review(app: &SchwarckApp, month_posts: &[&&Post], ym: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut list: Vec<&Post> = month_posts.iter().map(|x| **x).collect();
    list.sort_by(|a, b| format!("{}{}", a.date, a.time).cmp(&format!("{}{}", b.date, b.time)));
    // El ritmo: publicaciones por semana de las marcas que se ven (la elegida o todas).
    let cadence: f64 = app.snapshot.brands.iter().filter(|b| app.mk.brand == "all" || b.id == app.mk.brand).map(|b| b.cadence).sum();
    let (days, weeks) = mk::month_grid(ym);
    let mut cards = div().w_full().flex().flex_wrap().gap(px(10.0));
    let mut behind = 0usize;
    for w in 0..weeks {
        let in_month: Vec<&String> = days[w * 7..w * 7 + 7].iter().filter(|d| d.get(..7) == Some(ym)).collect();
        let (Some(first), Some(last)) = (in_month.first(), in_month.last()) else { continue };
        let of_week: Vec<&Post> = list.iter().copied().filter(|x| in_month.iter().any(|d| **d == x.date)).collect();
        let n = of_week.len();
        let published = of_week.iter().filter(|x| x.status == "publicado").count();
        let ready = of_week.iter().filter(|x| matches!(x.status.as_str(), "aprobado" | "programado")).count();
        let prep = n - published - ready;
        // Una semana partida por el cambio de mes pide su parte del ritmo.
        let target = (cadence * in_month.len() as f64 / 7.0).round() as usize;
        let past = last.as_str() < today;
        let current = first.as_str() <= today && today <= last.as_str();
        let missing = target.saturating_sub(n);
        if missing > 0 && !past {
            behind += missing;
        }
        // El primer día libre (de hoy en adelante) para planificar ahí lo que falta.
        let free_day = in_month.iter().find(|d| d.as_str() >= today && !of_week.iter().any(|x| x.date == ***d)).map(|d| (*d).clone());
        let (note, tone) = if target == 0 {
            (if n == 0 { "Nada planificado".to_string() } else { "Sin ritmo definido".to_string() }, Tone::Default)
        } else if n >= target {
            ("Al día con tu ritmo".to_string(), Tone::Success)
        } else if past {
            (format!("Quedó {} por debajo", missing), Tone::Default)
        } else {
            (if missing == 1 { "Falta 1 para tu ritmo".to_string() } else { format!("Faltan {missing} para tu ritmo") }, Tone::Warning)
        };
        let denom = n.max(target).max(1) as f32;
        let seg = |count: usize, color: Hsla| div().h_full().w(gpui::relative(count as f32 / denom)).bg(color);
        let bar = div()
            .w_full()
            .h(px(8.0))
            .flex()
            .rounded_full()
            .overflow_hidden()
            .bg(p.surface_tertiary)
            .child(seg(published, p.tone_solid(Tone::Success)))
            .child(seg(ready, p.tone_solid(Tone::Accent)))
            .child(seg(prep, p.tone_solid(Tone::Warning)));
        let range = if first == last { short_date_es(first) } else { format!("{} – {}", short_date_es(first), short_date_es(last)) };
        let mut card = div()
            .id(ElementId::Name(format!("mk-wk-{w}").into()))
            .debug_selector({
                let sel = format!("mk-wk-{w}");
                move || sel
            })
            .flex_1()
            .min_w(px(180.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(12.0))
            .when(current, |d| d.border_2().border_color(p.accent))
            .when(past, |d| d.opacity(0.75))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(6.0))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if current { p.accent } else { p.muted }).child(if current { "ESTA SEMANA".to_string() } else { format!("SEMANA {}", w + 1) }))
                    .child(div().truncate().text_xs().text_color(p.muted).child(range)),
            )
            .child(div().flex().items_baseline().gap(px(4.0)).child(div().text_size(px(22.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(n.to_string())).when(target > 0, |d| d.child(div().text_sm().text_color(p.muted).child(format!("de {target}")))))
            .child(bar)
            .child(div().text_xs().text_color(if tone == Tone::Default { p.muted } else { p.tone_fg(tone) }).child(note));
        if missing > 0 && !past
            && let Some(day) = free_day
        {
            let label = format!("Planificar el {}", short_date_es(&day));
            card = card.child(
                hero_button(ElementId::Name(format!("mk-wk-plan-{w}").into()), label, BtnVariant::Secondary, p).self_start()
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_new_post(Some(&day), None, None, None, cx))),
            );
        }
        cards = cards.child(card);
    }
    // Lo destacado: más interacción, más alcance y más leads de lo publicado en el mes.
    let published: Vec<&Post> = list.iter().copied().filter(|x| x.status == "publicado").collect();
    let best_eng = published.iter().copied().filter_map(|x| mk::engagement(x).map(|e| (x, e))).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let best_reach = published.iter().copied().max_by(|a, b| a.metric("reach").partial_cmp(&b.metric("reach")).unwrap_or(std::cmp::Ordering::Equal)).filter(|x| x.metric("reach") > 0.0);
    let leads_of = |x: &Post| app.snapshot.leads.iter().filter(|l| l.post_id == x.id).count();
    let best_leads = published.iter().copied().max_by_key(|x| leads_of(x)).filter(|x| leads_of(x) > 0);
    let highlight = |id: &str, label: &str, x: Option<&Post>, value: String| {
        let pid = x.map(|x| x.id.clone());
        div()
            .id(ElementId::Name(format!("mk-hl-{id}").into()))
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(12.0))
            .when(pid.is_some(), |d| d.cursor_pointer().hover(|s| s.bg(p.surface_tertiary)))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(label.to_uppercase()))
            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(x.map(|x| if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() }).unwrap_or_else(|| "Aún sin datos".into())))
            .child(div().text_xs().text_color(p.muted).child(value))
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                if let Some(id) = &pid {
                    this.mk_open_post(id, cx);
                }
            }))
    };
    let highlights = div()
        .flex()
        .flex_wrap()
        .gap(px(10.0))
        .child(highlight("eng", "Más interacción", best_eng.map(|(x, _)| x), best_eng.map(|(_, e)| format!("{} de interacción", mk::pct_text(Some(e)))).unwrap_or_else(|| "Apunta sus resultados".into())))
        .child(highlight("reach", "Más alcance", best_reach, best_reach.map(|x| format!("{} personas", mk::big_num(x.metric("reach")))).unwrap_or_else(|| "Apunta su alcance".into())))
        .child(highlight("leads", "Más leads", best_leads, best_leads.map(|x| format!("{} leads", leads_of(x))).unwrap_or_else(|| "Ningún lead aún".into())));
    surface_card(p)
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(16.0))
        .child(div().flex().items_baseline().justify_between().gap(px(8.0)).child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("El mes por semanas")).child(div().text_xs().text_color(p.muted).child(if cadence > 0.0 { format!("Cada semana de {} frente a tu ritmo de {} por semana", schwarck_core::dinero::month_text(ym), schwarck_core::models::js_number(cadence)) } else { format!("Cada semana de {}. Pon el ritmo de tus marcas en Marcas para ver lo que falta", schwarck_core::dinero::month_text(ym)) }))).child(div().flex_none().text_xs().text_color(if behind > 0 { p.tone_fg(Tone::Warning) } else { p.muted }).child(if behind > 0 { format!("Faltan {behind} por planificar") } else { format!("{} publicadas de {}", published.len(), list.len()) })))
        .child(cards)
        .child(highlights)
}

/// `PostChip`.
fn post_chip(app: &SchwarckApp, x: &Post, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let id = x.id.clone();
    let hover = p.surface_hover;
    div()
        .id(ElementId::Name(format!("mk-chip-{}", x.id).into()))
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded(px(8.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .px(px(6.0))
        .py(px(4.0))
        .text_xs()
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(brand_dot(app, x))
        .child(div().min_w(px(0.0)).truncate().child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() }))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx)))
        .into_any_element()
}

/* ── Tablero ───────────────────────────────────────────────────────────── */

/// Lo que viaja al arrastrar una pieza del tablero.
#[derive(Clone)]
pub struct DraggedPost {
    pub id: String,
    pub title: String,
}

struct PostDragPreview {
    title: String,
    p: Palette,
}

impl Render for PostDragPreview {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div().w(px(240.0)).rounded(px(20.0)).bg(p.surface).shadow(p.overlay_shadow()).opacity(0.95).p(px(12.0)).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(self.title.clone())
    }
}

fn tablero(app: &SchwarckApp, posts: &[&Post], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut sorted: Vec<&Post> = posts.to_vec();
    sorted.sort_by(|a, b| format!("{}{}", a.date, a.time).cmp(&format!("{}{}", b.date, b.time)));
    let dragging = cx.has_active_drag() && app.mk.drag.is_some();
    let drag_id = if dragging { app.mk.drag.as_ref().map(|d| d.0.clone()) } else { None };
    let slot_h = app.mk.drag.as_ref().map_or(72.0, |d| d.1);
    let mut cols: Vec<AnyElement> = Vec::new();
    for (st, label) in mk::POST_STATUS {
        let col: Vec<&Post> = sorted.iter().copied().filter(|x| x.status == st).collect();
        let mut cards: Vec<AnyElement> = col.iter().filter(|x| drag_id.as_deref() != Some(x.id.as_str())).enumerate().map(|(ix, x)| board_card(app, x, ix, p, cx)).collect();
        let over = dragging && app.mk.drop == Some(st);
        if over {
            cards.push(div().w_full().h(px(slot_h)).flex_none().rounded(px(20.0)).border_2().border_dashed().border_color(p.accent.opacity(0.6)).bg(p.accent.opacity(0.08)).into_any_element());
        }
        if cards.is_empty() && !dragging {
            cards.push(kanban_drop_hint(p).into_any_element());
        }
        let list = div()
            .id(ElementId::Name(format!("mk-list-{st}").into()))
            .flex_1()
            .min_h(px(64.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(cards);
        let mut column = div()
            .id(ElementId::Name(format!("mk-col-{st}").into()))
            .w(px(256.0))
            .flex_none()
            .rounded(px(28.0))
            .bg(p.surface_secondary)
            .p(px(8.0))
            .flex()
            .flex_col()
            .child(kanban_column_header(label.to_string().into(), col.len(), None, status_icon(st), status_tone(st), p))
            .child(list)
            .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedPost>, _w, cx| {
                if ev.bounds.contains(&ev.event.position) {
                    if this.mk.drop != Some(st) {
                        this.mk.drop = Some(st);
                        cx.notify();
                    }
                } else if this.mk.drop == Some(st) {
                    this.mk.drop = None;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |this, d: &DraggedPost, _w, cx| {
                this.mk.drag = None;
                this.mk.drop = None;
                this.mk_set_status(&d.id, st, cx);
            }));
        if over {
            column = column.shadow(vec![ring(p.accent.opacity(0.5))]);
        }
        cols.push(column.into_any_element());
    }
    // `min_w(0)`: sin él, el contenedor crecía hasta el ancho de las seis columnas y no había ni
    // scroll ni sombra; así se queda del ancho de la página y lo que no cabe se desliza.
    // `flex()` + `flex_none()` en la fila: sin ellos la fila tomaba el ancho de la caja, las
    // columnas se salían por encima y el scroll medía cero (ni deslizaba ni pintaba sombra).
    scroll_shadow("mk-board-ss", div()
        .id("mk-board-scroll")
        .debug_selector(|| "mk-board-scroll".into())
        .w_full()
        .min_w(px(0.0))
        .flex()
        .overflow_x_scroll()
        .pb(px(12.0))
        .child(div().debug_selector(|| "mk-board-cols".into()).flex().flex_none().items_start().gap(px(12.0)).px(px(4.0)).children(cols)), ScrollAxis::Horizontal, p.bg)
        .depth(crate::shared::BOARD_SHADOW)
        .into_any_element()
}

fn board_card(app: &SchwarckApp, x: &Post, ix: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let group: SharedString = format!("mkc-{}", x.id).into();
    let open_menu = matches!(&app.mk.menu, Some(MkMenu::Card(id, None)) if *id == x.id);
    let id_dots = x.id.clone();
    let dots_btn = div()
        .id(ElementId::Name(format!("mkc-dots-{}", x.id).into()))
        .size(px(28.0))
        .rounded_full()
        .bg(p.surface.opacity(0.9))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icon(IconName::EllipsisVertical, 14.0, p.fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .tip("Más", p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_toggle_menu(MkMenu::Card(id_dots.clone(), None), cx))).pressable(None, 999.0, p);
    let mut dots = div().absolute().top(px(8.0)).right(px(8.0)).child(dots_btn);
    if open_menu {
        dots = dots.child(div().absolute().top(px(32.0)).right_0().child(below_end(app.mk.seq, 36.0, panel_box(208.0, card_menu_rows(x, p, cx), p))));
    } else {
        dots = dots.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0));
    }
    let point_menu = match &app.mk.menu {
        Some(MkMenu::Card(id, Some(at))) if *id == x.id => Some(crate::pages_view::at_point(app.mk.seq, *at, panel_box(208.0, card_menu_rows(x, p, cx), p), 22)),
        _ => None,
    };
    let when = if x.date.is_empty() { "Sin fecha".to_string() } else { weekday_date(&x.date) };
    let when = if x.time.is_empty() { when } else { format!("{when} · {}", x.time) };
    let mut chips = div().flex().flex_wrap().gap(px(4.0)).child(hero_chip_sized(
        if x.format.is_empty() { "Formato".to_string() } else { mk::format_label(&x.format) },
        Tone::Default,
        ChipVariant::Tertiary,
        ChipSize::Sm,
        None,
        false,
        p,
    ));
    if let Some(r) = mk::role(&x.role) {
        chips = chips.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded_full()
                .bg(p.chip_soft_bg(Tone::Default))
                .px(px(4.0))
                .h(px(20.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.chip_soft_fg(Tone::Default))
                .child(div().size(px(6.0)).rounded_full().bg(hexc(&format!("#{:06x}", mk::role_hex(r.0)))))
                .child(div().px(px(2.0)).child(r.1)),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .pr(px(24.0))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(brand_dot(app, x))
                .child(div().min_w(px(0.0)).truncate().child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })),
        )
        .child(div().text_xs().text_color(p.muted).child(when))
        .child(chips);
    let id_open = x.id.clone();
    let id_menu = x.id.clone();
    let id_move = x.id.clone();
    let card = div()
        .id(ElementId::Name(format!("mkc-{}", x.id).into()))
        .group(group)
        .relative()
        .w_full()
        .rounded(px(20.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                cx.stop_propagation();
                this.mk_toggle_menu(MkMenu::Card(id_menu.clone(), Some(ev.position)), cx);
            }),
        )
        .on_click(cx.listener(move |this, _ev: &ClickEvent, _w, cx| this.mk_open_post(&id_open, cx)))
        .on_drag(DraggedPost { id: x.id.clone(), title: if x.title.is_empty() { "Sin título".into() } else { x.title.clone() } }, move |d, _o, _w, cx| {
            cx.new(|_| PostDragPreview { title: d.title.clone(), p })
        })
        .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedPost>, _w, cx| {
            if ev.drag(cx).id == id_move && this.mk.drag.as_ref().map(|d| d.0.as_str()) != Some(id_move.as_str()) {
                this.mk.drag = Some((id_move.clone(), f32::from(ev.bounds.size.height)));
                cx.notify();
            }
        }))
        .child(body)
        .child(dots)
        .children(point_menu)
        .pressable(None, 20.0, p);
    animate_row_enter(ElementId::Name(format!("mkc-in-{}", x.id).into()), ix, card).into_any_element()
}

/// El menú de una tarjeta: Abrir, «Duplicar a la semana siguiente» y «Mover a …».
fn card_menu_rows(x: &Post, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = Vec::new();
    let id = x.id.clone();
    rows.push(menu_row(format!("mkm-open-{}", x.id), None, "Abrir", None, false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))).into_any_element());
    let id = x.id.clone();
    rows.push(
        menu_row(format!("mkm-dup-{}", x.id), Some(IconName::Copy), "Duplicar a la semana siguiente", None, false, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_duplicate(&id, false, cx)))
            .into_any_element(),
    );
    rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
    for (st, label) in mk::POST_STATUS.iter().filter(|(s, _)| *s != x.status) {
        let id = x.id.clone();
        let st = *st;
        rows.push(
            menu_row(format!("mkm-mv-{}-{st}", x.id), Some(status_icon(st)), &format!("Mover a {label}"), None, false, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_set_status(&id, st, cx)))
                .into_any_element(),
        );
    }
    rows
}

/* ── Copias ────────────────────────────────────────────────────────────── */

fn copias(app: &SchwarckApp, posts: &[&Post], today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    const SCOPES: [(&str, &str); 3] = [("upcoming", "Próximas"), ("missing", "Sin copy"), ("all", "Todas")];
    let idx = SCOPES.iter().position(|(k, _)| *k == app.mk.copy_scope).unwrap_or(0);
    let items: Vec<AnyElement> = SCOPES
        .iter()
        .enumerate()
        .map(|(i, &(k, l))| {
            tab_item(ElementId::Name(format!("mk-cp-{k}").into()), None, l, i == idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk.copy_scope = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let mut out = div().w_full().flex().flex_col().gap(px(16.0)).child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .child(sliding_tabs(&app.tabs_reg, "mk-copy-scope", idx, TabsVariant::Track, items, p))
            .child(div().text_sm().text_color(p.muted).child("El de Instagram ya lleva los hashtags.")),
    );
    let list = mk::copies(posts, app.mk.copy_scope, today);
    if list.is_empty() {
        let (title, text) = match app.mk.copy_scope {
            "missing" => ("Todas tienen copy", "Cambia el filtro o crea una publicación."),
            "upcoming" => ("Nada por aquí", "No hay publicaciones próximas sin publicar."),
            _ => ("Nada por aquí", "Cambia el filtro o crea una publicación."),
        };
        return out.child(empty_state(IconName::Copy, title, text, None, p)).into_any_element();
    }
    let wide = app.view_w >= 768.0;
    for (ix, x) in list.into_iter().enumerate() {
        let ig = mk::ig_text(x);
        let b = brand_of(app, &x.brand_id);
        let sub: Vec<String> = [b.map(|b| b.name.clone()), Some(x.date.clone()), Some(x.time.clone()), Some(mk::format_label(&x.format)).filter(|f| !x.format.is_empty() && !f.is_empty())]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect();
        let id_open = x.id.clone();
        let mut buttons: Vec<AnyElement> = Vec::new();
        let published = x.status == "publicado";
        if !published {
            let id = x.id.clone();
            buttons.push(
                group_segment_button_edge(ElementId::Name(format!("mk-cp-pub-{}", x.id).into()), Some(IconName::CircleCheck), Some("Publicada".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Left, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_mark_published(&id, cx)))
                    .into_any_element(),
            );
            buttons.push(button_group_separator(false, p).into_any_element());
        }
        let id_edit = x.id.clone();
        buttons.push(
            group_segment_button_edge(
                ElementId::Name(format!("mk-cp-ed-{}", x.id).into()),
                Some(IconName::PencilToSquare),
                Some("Editar".into()),
                BtnVariant::Secondary,
                BtnSize::Sm,
                if published { SegmentEdge::Only } else { SegmentEdge::Right },
                p,
            )
            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id_edit, cx)))
            .into_any_element(),
        );
        let link_hover = p.fg;
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(brand_dot(app, x))
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .child(
                        div()
                            .id(ElementId::Name(format!("mk-cp-t-{}", x.id).into()))
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.fg)
                            .cursor_pointer()
                            .hover(move |s| s.underline().text_color(link_hover))
                            .child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id_open, cx))),
                    )
                    .child(div().truncate().text_xs().text_color(p.muted).child(sub.join(" · "))),
            )
            .child(post_status_chip(&x.status, p))
            .child(button_group(buttons, BtnVariant::Secondary, p));
        let boxes: [(&str, String, String, &str); 2] = [
            ("Instagram", ig.clone(), if ig.is_empty() { String::new() } else { format!("{} / 2200", ig.chars().count()) }, "Sin copy todavía."),
            ("Facebook", x.copy_fb.clone(), String::new(), "Sin copy. En la publicación se adapta desde el de Instagram con un clic."),
        ];
        let mut grid = div().w_full().gap(px(12.0));
        grid = if wide { grid.grid().grid_cols(2) } else { grid.flex().flex_col() };
        for (net, text, count, none) in boxes {
            let over = ig.chars().count() > 2200;
            let what = format!("Copy de {net}");
            let copy_text = text.clone();
            let has = !text.is_empty();
            let mut copy_btn = hero_button_icon(ElementId::Name(format!("mk-cp-c-{}-{net}", x.id).into()), IconName::Copy, "Copiar", BtnVariant::Tertiary, p);
            copy_btn = if has { copy_btn.on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&copy_text, &what, cx))) } else { copy_btn.opacity(0.5).cursor_default() };
            grid = grid.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .p(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(net))
                            .when(!count.is_empty(), |d| d.child(div().text_xs().text_color(if over { p.danger } else { p.muted }).child(count.clone())))
                            .child(div().flex_1())
                            .child(copy_btn),
                    )
                    .child(div().line_clamp(6).text_sm().text_color(if has { p.fg } else { p.muted }).child(if has { text.clone() } else { none.to_string() })),
            );
        }
        out = out.child(animate_row_enter(ElementId::Name(format!("mk-cp-in-{}", x.id).into()), ix, hero_card(CardVariant::Default, p).p(px(16.0)).gap(px(12.0)).child(head).child(grid)));
    }
    out.into_any_element()
}

/* ── Campañas ──────────────────────────────────────────────────────────── */

fn campanas(app: &SchwarckApp, brand: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all: Vec<&Campaign> = mk::sorted_campaigns(&app.snapshot.campaigns).into_iter().filter(|c| brand == "all" || c.brand_id == brand).collect();
    let new_btn = hero_button_icon("mk-cmp-new", IconName::Plus, "Nueva campaña", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx)));
    let mut out = div().w_full().flex().flex_col().gap(px(20.0)).child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(div().max_w(px(672.0)).text_sm().text_color(p.muted).child("Una campaña junta las publicaciones y los leads de un objetivo: así sabes cuánto costó cada lead y cuánto vendiste."))
            .child(new_btn),
    );
    if all.is_empty() {
        let action = hero_button_md("mk-cmp-empty", None, "Nueva campaña", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, window, cx| this.mk_open_campaign_form(None, window, cx)))
            .into_any_element();
        return out
            .child(empty_state(
                IconName::Flag,
                "Todavía no hay campañas",
                "Crea una para un lanzamiento, una promoción o un mes de contenido, con su presupuesto y los leads que esperas.",
                Some(action),
                p,
            ))
            .into_any_element();
    }
    let wide = app.view_w >= 1024.0;
    let today = today_iso();
    let mut ix = 0;
    for (key, label) in [("active", "En marcha"), ("planned", "Planificadas"), ("done", "Terminadas")] {
        let items: Vec<&&Campaign> = all.iter().filter(|c| (if c.status.is_empty() { "planned" } else { c.status.as_str() }) == key).collect();
        if items.is_empty() {
            continue;
        }
        let n = items.len();
        let mut grid = div().w_full().gap(px(12.0));
        grid = if wide { grid.grid().grid_cols(2) } else { grid.flex().flex_col() };
        for (i, c) in items.into_iter().enumerate() {
            let card = campaign_card(app, c, ix, &today, p, cx);
            // Sin huecos: si una campaña queda sola en su fila, ocupa la fila entera.
            let alone = wide && i + 1 == n && n % 2 == 1;
            grid = grid.child(div().min_w(px(0.0)).when(alone, |d| d.col_span(2)).child(card));
            ix += 1;
        }
        out = out.child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(div().flex().items_center().gap(px(8.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(label)).child(hero_chip_sized(n.to_string(), Tone::Default, ChipVariant::Tertiary, ChipSize::Sm, None, false, p)))
                .child(grid),
        );
    }
    out.into_any_element()
}

/// `CAMPAIGN_CHIP`: el estado de una campaña.
/// Los estados de una campaña para su menú (`shared::status_menu`).
pub(crate) const CAMPAIGN_STATES: [(&str, &str, Tone); 3] = [("planned", "Planificada", Tone::Default), ("active", "En marcha", Tone::Accent), ("done", "Terminada", Tone::Success)];

/// El estado de la campaña, que se cambia en su sitio.
pub(crate) fn campaign_status_menu(app: &SchwarckApp, c: &Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let id = c.id.clone();
    let current = if c.status.is_empty() { "planned" } else { c.status.as_str() };
    crate::shared::status_menu(app, format!("cmp-{}", c.id), current, &CAMPAIGN_STATES, move |this, k, cx| this.mk_set_campaign_status(&id, k, cx), p, cx)
}

pub(crate) fn campaign_chip(status: &str, p: Palette) -> Div {
    let (label, tone) = forms::campaign_status(status);
    hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p)
}

fn campaign_card(app: &SchwarckApp, c: &Campaign, ix: usize, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let s = mk::campaign_stats(c, &app.snapshot.posts, &app.snapshot.leads);
    let b = brand_of(app, &c.brand_id);
    let share = if s.posts.is_empty() { 0.0 } else { s.published.len() as f32 / s.posts.len() as f32 };
    let when = (!c.start.is_empty()).then(|| format!("{} → {}", short_date_es(&c.start), if c.end.is_empty() { "sin final".to_string() } else { date_text_es(&c.end) }));
    let left = (c.status != "done").then(|| crate::marketing_hub::campaign_when(c, today)).filter(|t| !t.is_empty());
    let sub: Vec<String> = [when, left, b.map(|b| b.name.clone())].into_iter().flatten().collect();
    let leads_value = if s.target > 0.0 { format!("{}/{}", s.leads.len(), s.target as i64) } else { s.leads.len().to_string() };
    let leads_pct = if s.target > 0.0 { (s.leads.len() as f32 / s.target as f32).min(1.0) } else if s.leads.is_empty() { 0.0 } else { 1.0 };
    let color = if c.color.is_empty() { mk::CAMPAIGN_COLORS[0].to_string() } else { c.color.clone() };
    let boxes = [
        ("Coste por lead", s.cpl.map(|v| money(v, &c.currency)).unwrap_or_else(|| "—".into()), false),
        ("Ventas", money(s.won_value, &c.currency), false),
        ("Retorno", mk::roi_text(s.roi), s.roi.is_some_and(|r| r < 0.0)),
    ];
    let id = c.id.clone();
    let card = hero_card(CardVariant::Default, p)
        .id(ElementId::Name(format!("mk-cmp-{}", c.id).into()))
        .relative()
        .h_full()
        .p(px(16.0))
        .gap(px(12.0))
        .cursor_pointer()
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(8.0))
                .child(crate::marks::mark_view(if c.icon.is_empty() { "i:flag" } else { &c.icon }, &crate::marks::letters("", &c.name), hexc(&color), 36.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if c.name.is_empty() { "Sin nombre".to_string() } else { c.name.clone() }))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub.join(" · "))),
                )
                .child(campaign_status_menu(app, c, p, cx)),
        )
        .child(meter_row("Publicaciones", format!("{}/{}", s.published.len(), s.posts.len()), share, p.accent, p))
        .child(meter_row("Leads", leads_value, leads_pct, p.success, p))
        .child(div().grid().grid_cols(3).gap(px(8.0)).children(boxes.into_iter().map(|(label, value, bad)| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .p(px(8.0))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(if bad { p.danger } else { p.fg }).child(value))
                .child(div().text_size(px(10.0)).text_color(p.muted).child(label))
        })))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_campaign(&id, cx)))
        .pressable(None, 24.0, p);
    animate_row_enter(ElementId::Name(format!("mk-cmp-in-{}", c.id).into()), ix, card).into_any_element()
}

/// `Meter size="sm"` con la etiqueta a la izquierda y la cifra en negrita a la derecha.
pub(crate) fn meter_row(label: &str, value: String, pct: f32, color: Hsla, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().flex().justify_between().text_xs().child(div().text_color(p.muted).child(label.to_string())).child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(value)))
        .child(div().w_full().h(px(6.0)).rounded_full().bg(p.surface_tertiary).child(schwarck_ui::animate_fill(format!("mk-meter-{label}"), pct, div().h_full().rounded_full().bg(color))))
}

/* ── Resultados ────────────────────────────────────────────────────────── */

fn resultados(app: &SchwarckApp, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let d = mk::results(&app.snapshot.posts, &app.snapshot.leads, brand, app.mk.period, today);
    let series = mk::results_series(&app.snapshot.posts, brand, app.mk.period, today);
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let spark = |f: &dyn Fn(&mk::Bucket) -> f64| {
        let v: Vec<f64> = series.iter().map(f).collect();
        if v.iter().any(|x| *x > 0.0) { v } else { Vec::new() }
    };
    let spec = |label: &'static str, value: String, delta: Option<f64>, sub: String, sp: Vec<f64>| KpiSpec { label, value, sub, tone: None, delta: delta.map(|v| (v, true)), spark: sp, spark_color: None };
    let kpis = kpi_group_widget(
        "En el periodo",
        None,
        None,
        vec![
            spec(
                "Publicadas",
                d.published.len().to_string(),
                d.delta_posts(),
                if d.missing > 0 { format!("{} sin resultados apuntados", d.missing) } else { "Con sus resultados".into() },
                spark(&|b| b.posts as f64),
            ),
            spec("Alcance", mk::big_num(d.reach), d.delta_reach(), "Personas a las que llegaste".into(), spark(&|b| b.reach)),
            spec("Interacción media", mk::pct_text(d.avg_eng), None, if d.measured > 0 { format!("De {} con alcance", d.measured) } else { "Apunta el alcance y los me gusta".into() }, spark(&|b| b.eng.unwrap_or(0.0))),
            spec("Seguidores nuevos", mk::big_num(d.follows), None, "Los que llegaron por lo publicado".into(), Vec::new()),
            spec("Leads de redes", d.social.to_string(), None, format!("{} de {} en total", plural(d.won, "ganado", "ganados"), d.leads), Vec::new()),
        ],
        p,
    );

    // Cómo fue: el alcance de cada tramo y lo publicado.
    let evolution: AnyElement = if series.iter().all(|b| b.posts == 0) {
        div().h(px(220.0)).flex().items_center().justify_center().text_sm().text_color(p.muted).child("Nada publicado en este periodo.").into_any_element()
    } else {
        composed_chart(
            series.iter().map(|b| b.label.clone()).collect(),
            vec![
                ChartSeries { name: "Alcance".into(), kind: SeriesKind::Area, color: p.accent, values: series.iter().map(|b| b.reach).collect() },
            ],
            220.0,
            false,
            p,
        )
        .into_any_element()
    };
    let posts_line = div().flex().flex_wrap().gap(px(6.0)).children(series.iter().filter(|b| b.posts > 0).take(8).map(|b| hero_chip_sized(format!("{}: {}", b.label, plural(b.posts, "publicada", "publicadas")), Tone::Default, ChipVariant::Secondary, ChipSize::Sm, None, false, p)));

    // El mejor día para publicar.
    let days = mk::by_weekday(&d.published);
    let best_day = days.iter().filter(|(_, n, e)| *n > 0 && e.is_some()).max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal)).map(|(l, ..)| *l);
    let top_eng = days.iter().filter_map(|(_, _, e)| *e).fold(0.0001_f64, f64::max);
    let mut day_rows = div().flex().flex_col().gap(px(8.0));
    for (label, n, e) in &days {
        let best = Some(*label) == best_day;
        day_rows = day_rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_sm()
                .child(div().w(px(84.0)).flex_none().text_color(if best { p.fg } else { p.muted }).when(best, |d| d.font_weight(FontWeight::SEMIBOLD)).child(*label))
                .child(div().flex_1().h(px(8.0)).rounded_full().bg(p.surface_tertiary).child(div().h_full().w(gpui::relative(e.map(|v| (v / top_eng) as f32).unwrap_or(0.0))).rounded_full().bg(if best { p.success } else { p.accent.opacity(0.6) })))
                .child(div().w(px(84.0)).flex_none().text_right().text_xs().text_color(p.muted).child(if *n == 0 { "—".to_string() } else { format!("{} · {}", mk::pct_text(*e), n) })),
        );
    }
    let day_note = match best_day {
        Some(day) => format!("Lo del {} engancha más: prueba a reservarle tus mejores piezas.", day.to_lowercase()),
        None => "Apunta el alcance de lo publicado para saber qué día funciona mejor.".to_string(),
    };

    // Las que mejor funcionaron: tarjetas con su portada.
    let best: AnyElement = if d.ranked.is_empty() {
        div().text_sm().text_color(p.muted).child("Ninguna publicada en este periodo.").into_any_element()
    } else {
        let mut grid = div().w_full().flex().flex_wrap().gap(px(12.0));
        for (ix, (x, e, n)) in d.ranked.iter().take(6).enumerate() {
            let b = brand_of(app, &x.brand_id);
            let reach = x.metric("reach");
            let id = x.id.clone();
            let color = if x.color.is_empty() { hexc(&mk::brand_color(b)) } else { hexc(&x.color) };
            let local = (!x.asset_url.is_empty()).then(|| app.local_copy_of(&x.asset_url)).flatten();
            let cover: AnyElement = match local {
                Some(path) => gpui::img(path).size_full().object_fit(gpui::ObjectFit::Cover).into_any_element(),
                None => div().size_full().flex().items_center().justify_center().text_size(px(28.0)).font_weight(FontWeight::BOLD).text_color(gpui::white().opacity(0.9)).child(format!("{}", ix + 1)).into_any_element(),
            };
            let figure = |label: &str, value: String| div().flex().flex_col().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string()));
            grid = grid.child(animate_row_enter(
                ElementId::Name(format!("mk-best-in-{}", x.id).into()),
                ix,
                div()
                    .id(ElementId::Name(format!("mk-best-{}", x.id).into()))
                    .flex_1()
                    .min_w(px(220.0))
                    .max_w(px(360.0))
                    .flex()
                    .flex_col()
                    .rounded(px(20.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .bg(p.surface)
                    .cursor_pointer()
                    .hover(|s| s.shadow(p.overlay_shadow()))
                    .child(div().relative().w_full().h(px(140.0)).bg(color).overflow_hidden().child(cover).child(div().absolute().top(px(8.0)).left(px(8.0)).child(brand_mark(b, 24.0, 6.0))))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .p(px(12.0))
                            .child(div().flex().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })).child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", date_text_es(&x.date), mk::format_label(&x.format)))))
                            .child(div().flex().justify_between().gap(px(8.0)).child(figure("Alcance", if reach > 0.0 { mk::big_num(reach) } else { "—".into() })).child(figure("Interacción", mk::pct_text(*e))).child(figure("Leads", n.to_string()))),
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))),
            ));
        }
        grid.into_any_element()
    };

    let bars = |rows: Vec<(String, Hsla, f32, String, String)>| {
        let mut ul = div().flex().flex_col().gap(px(10.0));
        for (label, color, pct, value, note) in rows {
            ul = ul.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .text_sm()
                    .child(div().w(px(144.0)).flex_none().flex().items_center().gap(px(8.0)).child(div().size(px(10.0)).flex_none().rounded_full().bg(color)).child(div().truncate().text_color(p.fg).child(label)))
                    .child(div().flex_1().h(px(8.0)).rounded_full().bg(p.surface_tertiary).child(schwarck_ui::animate_fill("mk-bar", pct / 100.0, div().h_full().rounded_full().bg(color))))
                    .child(div().flex_none().flex().items_baseline().gap(px(8.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).when(!note.is_empty(), |d| d.child(div().text_xs().text_color(p.muted).child(note)))),
            );
        }
        ul
    };
    let pct = |eng: Option<f64>| eng.map(|e| ((e / d.top) * 100.0).max(3.0) as f32).unwrap_or(0.0);
    let roles = bars(
        d.roles
            .iter()
            .map(|x| {
                let r = mk::role(x.key).expect("rol");
                (format!("{} ({})", r.1, x.posts), hexc(&format!("#{:06x}", mk::role_hex(x.key))), pct(x.eng), mk::pct_text(x.eng), plural(x.leads, "lead", "leads"))
            })
            .collect(),
    );
    let formats: AnyElement = if d.formats.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin publicaciones en este periodo.").into_any_element()
    } else {
        bars(d.formats.iter().map(|x| (format!("{} ({})", mk::format_label(x.key), x.posts), p.fg, pct(x.eng), mk::pct_text(x.eng), if x.reach > 0.0 { format!("{} alcance", mk::big_num(x.reach)) } else { String::new() })).collect()).into_any_element()
    };
    let lg = app.view_w >= 1024.0;
    let two = |a: AnyElement, b: AnyElement| {
        let row = div().w_full().gap(px(16.0));
        let row = if lg { row.grid().grid_cols(2) } else { row.flex().flex_col() };
        row.child(a).child(b)
    };
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(kpis)
        .child(two(
            panel("Cómo fue", Some("El alcance de lo publicado en el periodo.".into()), None, div().flex().flex_col().gap(px(10.0)).child(evolution).child(posts_line), p).into_any_element(),
            panel("El mejor día para publicar", Some(day_note.into()), None, day_rows, p).into_any_element(),
        ))
        .child(panel("Las que mejor funcionaron", Some("Primero las que trajeron leads; luego, por interacción.".into()), None, best, p))
        .child(two(
            panel("Por papel en el embudo", Some("Interacción media y leads de cada tipo de publicación.".into()), None, roles, p).into_any_element(),
            panel("Por formato", Some("Qué formato engancha más.".into()), None, formats, p).into_any_element(),
        ));
    // Con todas las marcas: cuál llega más lejos.
    if brand == "all" {
        let per_brand = mk::by_brand(&d.published);
        if per_brand.len() > 1 {
            let top_reach = per_brand.iter().map(|b| b.2).fold(1.0_f64, f64::max);
            let rows: Vec<(String, Hsla, f32, String, String)> = per_brand
                .iter()
                .map(|(id, n, reach, e)| {
                    let b = brand_of(app, id);
                    (format!("{} ({n})", b.map(|b| b.name.clone()).unwrap_or_else(|| "Sin marca".into())), hexc(&mk::brand_color(b)), ((reach / top_reach) * 100.0).max(3.0) as f32, mk::big_num(*reach), mk::pct_text(*e))
                })
                .collect();
            page = page.child(panel("Por marca", Some("El alcance de cada una y su interacción media.".into()), None, bars(rows), p));
        }
    }
    // Lo que falta por apuntar.
    let pending: Vec<&Post> = d.published.iter().copied().filter(|x| !mk::has_metrics(x)).collect();
    if !pending.is_empty() {
        let mut list = div().flex().flex_col();
        for x in pending.iter().take(8) {
            let id = x.id.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .py(px(6.0))
                    .child(brand_mark(brand_of(app, &x.brand_id), 24.0, 6.0))
                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() })).child(div().text_xs().text_color(p.muted).child(date_text_es(&x.date))))
                    .child(hero_button(ElementId::Name(format!("mk-res-note-{}", x.id).into()), "Apuntar resultados", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx)))),
            );
        }
        page = page.child(panel(&format!("Por apuntar ({})", pending.len()), Some("Publicadas sin alcance ni interacciones: apúntalos para que cuenten.".into()), None, list, p));
    }
    page.child(div().text_xs().text_color(p.muted).child("Los resultados se apuntan en cada publicación (alcance, me gusta, comentarios…). Cuando la app de Meta esté conectada llegarán solos."))
        .into_any_element()
}

/* ── Feed ──────────────────────────────────────────────────────────────── */

/// Lo que viaja al arrastrar una casilla del feed.
#[derive(Clone)]
pub struct DraggedTile {
    pub id: String,
    pub color: Hsla,
}

struct TilePreview {
    color: Hsla,
}

impl Render for TilePreview {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(80.0)).h(px(100.0)).bg(self.color).opacity(0.85)
    }
}

fn feed(app: &SchwarckApp, brand: &str, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(b) = feed_brand(app, brand) else {
        let action = hero_button_md("mk-feed-brands", None, "Ir a Marcas", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("marcas", cx))).into_any_element();
        return empty_state(IconName::Picture, "Crea una marca primero", "", Some(action), p).into_any_element();
    };
    let f = mk::feed(&app.snapshot.posts, &b.id, app.mk.drafts, today);
    let color = mk::brand_color(Some(b));
    let cadence = b.cadence;
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let handle = if b.handle.is_empty() { b.name.clone() } else { b.handle.clone() };
    let handle = handle.trim_start_matches('@').to_string();
    let ink = color_from_hex(0x111111);
    let soft = color_from_hex(0x737373);
    let line = color_from_hex(0xdbdbdb);

    // El teléfono con el perfil.
    let stats = div().grid().grid_cols(3).flex_1().min_w(px(0.0)).text_size(px(10.0)).line_height(px(12.0)).text_color(ink).children(
        [(f.grid.len().to_string(), "publicaciones"), (if b.followers > 0.0 { mk::big_num(b.followers) } else { "—".into() }, "seguidores"), ("—".to_string(), "seguidos")]
            .into_iter()
            .map(|(n, l)| div().flex().flex_col().items_center().child(div().text_sm().font_weight(FontWeight::BOLD).child(n)).child(l)),
    );
    let ring_mark = div().rounded_full().p(px(3.0)).bg(linear_gradient(45.0, linear_color_stop(color_from_hex(0xf9ce34), 0.0), linear_color_stop(color_from_hex(0x6228d7), 1.0))).child(
        div().rounded_full().bg(gpui::white()).p(px(2.0)).child(brand_mark(Some(b), 64.0, 32.0)),
    );
    let link = b.link.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
    let mut bio = div().flex().flex_col().px(px(16.0)).text_xs().text_color(ink).child(div().font_weight(FontWeight::BOLD).child(b.name.clone()));
    if !b.industry.is_empty() {
        bio = bio.child(b.industry.clone());
    }
    if !b.link.is_empty() {
        bio = bio.child(div().text_color(color_from_hex(0x00376b)).child(link));
    }
    let tabs = div()
        .grid()
        .grid_cols(2)
        .border_t_1()
        .border_color(line)
        .text_size(px(11.0))
        .text_color(soft)
        .child(div().border_t_2().border_color(ink).py(px(8.0)).flex().justify_center().font_weight(FontWeight::SEMIBOLD).text_color(ink).child("Publicaciones"))
        .child(div().py(px(8.0)).flex().justify_center().child("Reels"));
    let grid: AnyElement = if f.grid.is_empty() {
        div()
            .px(px(24.0))
            .py(px(40.0))
            .text_center()
            .text_xs()
            .text_color(soft)
            .child(if app.mk.drafts { "Esta marca todavía no tiene publicaciones." } else { "Aquí salen las aprobadas, programadas y publicadas." })
            .into_any_element()
    } else {
        let mut g = div().grid().grid_cols(3).gap(px(2.0));
        for x in f.grid.iter().take(18) {
            let tile_color = hexc(if x.color.is_empty() { &color } else { &x.color });
            // La imagen de la pieza si está guardada en este equipo; si no, su color.
            let local = (!x.asset_url.is_empty()).then(|| app.local_copy_of(&x.asset_url)).flatten();
            let has_image = local.is_some();
            let movable = x.status != "publicado";
            let over = app.mk.feed_over.as_deref() == Some(x.id.as_str());
            let id_open = x.id.clone();
            let id_drop = x.id.clone();
            let id_over = x.id.clone();
            let mut tile = div()
                .id(ElementId::Name(format!("mk-tile-{}", x.id).into()))
                .relative()
                .w_full()
                .aspect_ratio(4.0 / 5.0)
                .overflow_hidden()
                .bg(tile_color)
                .cursor_pointer()
                .children(local.map(|l| div().absolute().inset_0().child(gpui::StyledImage::object_fit(gpui::img(l), gpui::ObjectFit::Cover).size_full())))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .px(px(8.0))
                        .pt(px(18.0))
                        .pb(px(8.0))
                        .when(has_image, |d| d.bg(linear_gradient(180.0, linear_color_stop(gpui::black().opacity(0.0), 0.0), linear_color_stop(gpui::black().opacity(0.55), 1.0))))
                        .child(div().line_clamp(3).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).line_height(px(13.0)).text_color(gpui::white()).child(x.title.clone())),
                )
                .when(over, |d| d.border_4().border_color(p.accent))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id_open, cx))).pressable(None, 0.0, p);
            if x.format != "imagen" {
                tile = tile.child(
                    div().absolute().top(px(6.0)).right(px(6.0)).rounded(px(4.0)).bg(gpui::black().opacity(0.5)).px(px(4.0)).text_size(px(9.0)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::white()).child(mk::format_label(&x.format).to_uppercase()),
                );
            }
            if movable {
                tile = tile
                    .child(div().absolute().top(px(6.0)).left(px(6.0)).rounded(px(4.0)).bg(gpui::black().opacity(0.55)).px(px(4.0)).text_size(px(9.0)).text_color(gpui::white()).child(short_date_es(&x.date)))
                    .on_drag(DraggedTile { id: x.id.clone(), color: tile_color }, |d, _o, _w, cx| cx.new(|_| TilePreview { color: d.color }))
                    .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedTile>, _w, cx| {
                        let inside = ev.bounds.contains(&ev.event.position) && ev.drag(cx).id != id_over;
                        if inside && this.mk.feed_over.as_deref() != Some(id_over.as_str()) {
                            this.mk.feed_over = Some(id_over.clone());
                            cx.notify();
                        } else if !inside && this.mk.feed_over.as_deref() == Some(id_over.as_str()) {
                            this.mk.feed_over = None;
                            cx.notify();
                        }
                    }))
                    .on_drop(cx.listener(move |this, d: &DraggedTile, _w, cx| this.mk_swap(&d.id, &id_drop, cx)));
            }
            g = g.child(tile);
        }
        g.into_any_element()
    };
    let phone = div().w_full().rounded(px(40.0)).bg(Palette::ink_dark()).p(px(10.0)).shadow(p.overlay_shadow()).child(
        div()
            .min_h(px(640.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .overflow_hidden()
            .rounded(px(32.0))
            .bg(gpui::white())
            .pb(px(12.0))
            .text_color(ink)
            .child(div().px(px(16.0)).pt(px(16.0)).flex().justify_center().text_sm().font_weight(FontWeight::BOLD).child(handle))
            .child(div().flex().items_center().gap(px(20.0)).px(px(16.0)).child(ring_mark).child(stats))
            .child(bio)
            .child(tabs)
            .child(grid),
    );
    // La barra de arriba, a todo el ancho: así el interruptor no queda debajo de los widgets.
    let drafts_switch = switch_field("mk-feed-drafts", "Ver ideas y borradores", None, app.mk.drafts, SwitchSize::Sm, SwitchIcons::default(), if app.last_toggled_switch == Some("mk-feed-drafts") { app.switch_seq } else { 0 }, p).on_click(cx.listener(|this, _ev, _w, cx| {
        this.last_toggled_switch = Some("mk-feed-drafts");
        this.switch_seq += 1;
        this.mk.drafts = !this.mk.drafts;
        cx.notify();
    }));
    let toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .rounded(px(20.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .px(px(14.0))
        .py(px(10.0))
        .child(div().flex().min_w(px(0.0)).flex_1().items_center().gap(px(10.0)).child(brand_mark(Some(b), 28.0, 8.0)).child(div().flex().min_w(px(0.0)).flex_col().child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("El perfil de {}", b.name))).child(div().flex().items_center().gap(px(6.0)).text_xs().text_color(p.muted).child(icon(IconName::Grip, 12.0, p.muted)).child(div().min_w(px(0.0)).truncate().child("Arrastra una casilla sobre otra para intercambiar sus fechas")))))
        .child(div().flex_none().child(drafts_switch));
    let left = div().w_full().max_w(px(380.0)).flex().flex_col().gap(px(12.0)).child(phone);

    // A la derecha: cifras, ritmo, embudo y lo próximo.
    let spec = |label: &'static str, value: String, sub: String| KpiSpec { label, value, sub, tone: None, delta: None, spark: Vec::new(), spark_color: None };
    let kpis = kpi_group_widget(
        b.name.clone(),
        Some("Lo más nuevo arriba a la izquierda, como en Instagram. Las historias no entran en la cuadrícula.".into()),
        None,
        vec![
            spec("En el perfil", f.grid.len().to_string(), if app.mk.drafts { "Con ideas y borradores".into() } else { "Aprobadas, programadas y publicadas".into() }),
            spec("Este mes", f.this_month.len().to_string(), if cadence > 0.0 { format!("Cadencia: {} por semana", cadence) } else { "Sin cadencia en la marca".into() }),
            spec(
                "Alcance medio",
                if f.measured > 0 { mk::big_num(f.reach_avg) } else { "—".into() },
                if f.measured > 0 { format!("De {} medidas", plural(f.measured, "publicación", "publicaciones")) } else { "Apunta los resultados".into() },
            ),
            spec("Interacción media", mk::pct_text(f.eng_avg), "Me gusta, comentarios y guardados sobre el alcance".into()),
        ],
        p,
    );
    let mut series = vec![
        ChartSeries { name: "Publicadas".into(), kind: SeriesKind::Bar, color: p.chart_in, values: f.weeks.iter().map(|w| w.done as f64).collect() },
        ChartSeries { name: "Programadas".into(), kind: SeriesKind::Bar, color: p.cat_other, values: f.weeks.iter().map(|w| w.planned as f64).collect() },
    ];
    if cadence > 0.0 {
        series.push(ChartSeries { name: "Cadencia".into(), kind: SeriesKind::Line, color: p.fg, values: vec![cadence; f.weeks.len()] });
    }
    let chart = composed_chart_full(None, f.weeks.iter().map(|w| short_date_es(&w.from)).collect(), series, 190.0, false, None, vec![], vec![], "", "", true, "Semana", None, p);
    let ritmo = widget_pro("Ritmo", Some(if cadence > 0.0 { format!("Por semana, frente a tu cadencia de {cadence}") } else { "Publicaciones por semana".into() }.into()), None, false, chart, p);
    let mix: Vec<DonutPart> = mk::ROLES
        .iter()
        .map(|(k, label, short, _)| DonutPart { label: format!("{label} ({short})"), value: f.this_month.iter().filter(|x| x.role == *k).count() as f64, color: Some(hexc(&format!("#{:06x}", mk::role_hex(k)))) })
        .collect();
    let funnel: AnyElement = if f.this_month.is_empty() {
        div().text_sm().text_color(p.muted).child("Nada planeado este mes.").into_any_element()
    } else {
        let count_fmt = |v: f64| schwarck_core::models::js_number(v);
        donut_chart_fmt(&mix, "Este mes", None, 140.0, DonutLayout::Stack, None, Vec::new(), &count_fmt, p).into_any_element()
    };
    let balance = widget_pro("Equilibrio del embudo", Some("Este mes, por su papel".into()), None, false, funnel, p);
    let next: AnyElement = if f.next.is_empty() {
        div().p(px(8.0)).text_sm().text_color(p.muted).child("Nada programado.").into_any_element()
    } else {
        let mut ul = div().flex().flex_col();
        for x in &f.next {
            let id = x.id.clone();
            let hover = p.surface_secondary;
            let when = format!("{}{} · {}", date_text_es(&x.date), if x.time.is_empty() { String::new() } else { format!(" · {}", x.time) }, mk::format_label(&x.format));
            ul = ul.child(
                div()
                    .id(ElementId::Name(format!("mk-next-{}", x.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(16.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() }))
                            .child(div().text_xs().text_color(p.muted).child(when)),
                    )
                    .child(post_status_chip(&x.status, p))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&id, cx))),
            );
        }
        ul.into_any_element()
    };
    let upcoming = widget_pro("Lo próximo", None, None, true, div().p(px(8.0)).child(next), p);

    // La armonía de lo primero que se ve: sus colores en orden y lo que conviene cambiar.
    let notes = mk::grid_notes(&f.grid);
    let mut palette = div().flex().gap(px(4.0));
    for x in f.grid.iter().take(9) {
        palette = palette.child(div().flex_1().h(px(28.0)).rounded(px(6.0)).bg(hexc(if x.color.is_empty() { &color } else { &x.color })));
    }
    let mut note_list = div().flex().flex_col().gap(px(6.0));
    if notes.is_empty() {
        note_list = note_list.child(div().flex().items_center().gap(px(8.0)).text_sm().text_color(p.success).child(icon(IconName::CircleCheck, 16.0, p.success)).child(if f.grid.is_empty() { "Aún no hay casillas que revisar" } else { "Las primeras nueve se ven variadas" }));
    }
    for n in &notes {
        note_list = note_list.child(div().flex().items_start().gap(px(8.0)).text_sm().text_color(p.fg).child(div().pt(px(2.0)).child(icon(IconName::CircleInfo, 14.0, p.warning))).child(n.clone()));
    }
    let harmony = widget_pro("Armonía del perfil", Some("Las nueve casillas que se ven al entrar".into()), None, false, div().flex().flex_col().gap(px(12.0)).child(palette).child(note_list), p);

    // Los huecos: los próximos 14 días sin nada de la marca, para rellenarlos con un toque.
    let gaps = mk::feed_gaps(&app.snapshot.posts, &b.id, today, 14);
    let need = if cadence > 0.0 { (cadence * 2.0).round() as usize } else { 0 };
    let planned_14 = 14 - gaps.len();
    let mut gap_row = div().flex().flex_wrap().gap(px(6.0));
    for d in gaps.iter().take(14) {
        let (d2, bid) = (d.clone(), b.id.clone());
        gap_row = gap_row.child(
            div()
                .id(ElementId::Name(format!("mk-gap-{d}").into()))
                .h(px(30.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(p.border)
                .text_xs()
                .text_color(p.fg)
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_secondary))
                .child(icon(IconName::Plus, 12.0, p.muted))
                .child(weekday_date(d))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_new_post(Some(&d2), None, Some(&bid), None, cx)))
                .pressable(None, 999.0, p),
        );
    }
    let gap_text = if need > 0 {
        if planned_14 >= need { format!("{planned_14} días con algo de {need} que pide tu cadencia: vas bien") } else { format!("{planned_14} días con algo; tu cadencia pide {need}: rellena {}", need - planned_14) }
    } else {
        format!("{planned_14} de los próximos 14 días tienen algo")
    };
    let holes = widget_pro("Huecos de las próximas dos semanas", Some(gap_text.into()), None, false, if gaps.is_empty() { div().text_sm().text_color(p.muted).child("Ningún hueco: todos los días tienen algo.") } else { gap_row }, p);

    let xl = app.view_w >= 1280.0;
    let right = if xl {
        div().w_full().min_w(px(0.0)).grid().grid_cols(2).gap(px(16.0)).child(kpis.col_span(2)).child(harmony).child(holes).child(ritmo.col_span(2)).child(balance).child(upcoming)
    } else {
        div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(16.0)).child(kpis).child(harmony).child(holes).child(ritmo).child(balance).child(upcoming)
    };
    let body = if app.view_w >= 1024.0 {
        div().w_full().flex().items_start().gap(px(20.0)).child(div().w(px(380.0)).flex_none().child(left)).child(div().flex_1().min_w(px(0.0)).child(right))
    } else {
        div().w_full().flex().flex_col().items_center().gap(px(20.0)).child(left).child(right)
    };
    div().w_full().flex().flex_col().gap(px(16.0)).child(toolbar).child(body).into_any_element()
}

/* ── Marcas ────────────────────────────────────────────────────────────── */

fn marcas(app: &SchwarckApp, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let cols = if app.view_w >= 1280.0 {
        3
    } else if app.view_w >= 640.0 {
        2
    } else {
        1
    };
    let mut grid = div().w_full().grid().grid_cols(cols).gap(px(12.0));
    for (ix, b) in mk::sorted_brands(&app.snapshot.brands).into_iter().enumerate() {
        // Las mismas cuentas que el widget de Marcas del Resumen.
        let pulse = mk::brand_pulse(b, &app.snapshot.posts, &app.snapshot.leads, today);
        let color = hexc(&mk::brand_color(Some(b)));
        let week_value = if b.cadence > 0.0 { format!("{} de {}", pulse.week, schwarck_core::models::js_number(b.cadence)) } else { pulse.week.to_string() };
        let ratio = pulse.week_ratio(b.cadence).unwrap_or(if pulse.week > 0 { 1.0 } else { 0.0 });
        let rhythm = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_xs()
                    .child(div().text_color(p.muted).child(if b.cadence > 0.0 { "Esta semana, frente a su cadencia" } else { "Esta semana (sin cadencia)" }))
                    .child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(week_value)),
            )
            .child(div().w_full().h(px(6.0)).rounded_full().bg(p.surface_tertiary).child(animate_fill(format!("mk-brand-wk-{}", b.id), ratio, div().h_full().rounded_full().bg(color))));
        let sub: Vec<String> = [b.handle.clone(), b.industry.clone()].into_iter().filter(|s| !s.is_empty()).collect();
        let dots = div().flex().children([&b.colors.primary, &b.colors.secondary, &b.colors.accent].into_iter().enumerate().map(|(i, c)| {
            div().size(px(20.0)).rounded_full().border_2().border_color(p.surface).when(i > 0, |d| d.ml(px(-6.0))).bg(if c.is_empty() { color_from_hex(0xcccccc) } else { hexc(c) })
        }));
        let id = b.id.clone();
        let card = hero_card(CardVariant::Default, p)
            .id(ElementId::Name(format!("mk-brand-{}", b.id).into()))
            .relative()
            .h_full()
            .p(px(20.0))
            .gap(px(12.0))
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(crate::marketing_pages::brand_logo_tile(app, b, 48.0, p))
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(b.name.clone()))
                            .child(div().truncate().text_xs().text_color(p.muted).child(if sub.is_empty() { "Completa sus datos".to_string() } else { sub.join(" · ") })),
                    )
                    .child(dots),
            )
            .child(rhythm)
            .child(div().grid().grid_cols(3).gap(px(8.0)).children(
                [
                    (pulse.month, "este mes".to_string()),
                    (pulse.upcoming, "por publicar".to_string()),
                    (pulse.leads_month, "leads este mes".to_string()),
                ]
                .into_iter()
                .map(|(n, label)| {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .rounded(px(16.0))
                        .bg(p.surface_secondary)
                        .p(px(8.0))
                        .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(n.to_string()))
                        .child(div().text_size(px(10.0)).text_color(p.muted).child(label))
                }),
            ))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_brand(&id, cx)))
            .pressable(None, 24.0, p);
        grid = grid.child(animate_row_enter(ElementId::Name(format!("mk-brand-in-{}", b.id).into()), ix, card));
    }
    let hover = p.surface_secondary;
    grid = grid.child(
        div()
            .id("mk-brand-new")
            .min_h(px(160.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .rounded(px(24.0))
            .border_2()
            .border_dashed()
            .border_color(p.border)
            .text_color(p.muted)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(icon(IconName::Plus, 20.0, p.muted))
            .child(div().text_sm().font_weight(FontWeight::BOLD).child("Nueva marca"))
            .on_click(cx.listener(|this, _ev, _w, cx| this.mk_new_brand(cx))),
    );
    let auto = switch_field(
        "mk-auto-portal",
        "Crear el portal de cada marca nueva",
        Some("Al salir de su ficha, cuando ya tiene nombre. Nadie entra hasta que des acceso.".into()),
        app.mk_auto_portal(),
        SwitchSize::Md,
        SwitchIcons::default(),
        if app.last_toggled_switch == Some("mk-auto-portal") { app.switch_seq } else { 0 },
        p,
    )
    .on_click(cx.listener(|this, _ev, _w, cx| {
        this.last_toggled_switch = Some("mk-auto-portal");
        this.switch_seq += 1;
        let on = this.mk_auto_portal();
        let _ = this.db.set_meta(AUTO_PORTAL_META, if on { "" } else { "1" });
        cx.notify();
    }));
    div().w_full().flex().flex_col().gap(px(16.0)).child(grid).child(surface_card(p).w_full().p(px(16.0)).child(auto)).into_any_element()
}

/* ── Lo que hace la pantalla ───────────────────────────────────────────── */

impl SchwarckApp {
    /// La vista que se recuerda (`negocio-marketing-vista`).
    pub fn mk_go_view(&mut self, view: &'static str, cx: &mut Context<Self>) {
        self.mk_flush_portal(cx);
        self.mk.view = view;
        self.mk.menu = None;
        self.mk.post = None;
        self.mk.campaign = None;
        self.mk.brand_page = None;
        let _ = self.db.set_meta(VIEW_META, view);
        self.reset_main_scroll();
        cx.notify();
    }

    pub fn mk_set_brand(&mut self, id: &str, cx: &mut Context<Self>) {
        self.mk.brand = id.to_string();
        self.mk.menu = None;
        let _ = self.db.set_meta(BRAND_META, id);
        cx.notify();
    }

    pub fn mk_toggle_menu(&mut self, menu: MkMenu, cx: &mut Context<Self>) {
        let same = self.mk.menu.as_ref() == Some(&menu);
        self.close_floating_menus(cx);
        if !same {
            self.mk.seq += 1;
            self.mk.menu = Some(menu);
        }
        cx.notify();
    }

    /// `ensureBrands`: la primera vez se crean las tres marcas del estudio (solo con la cuenta ya
    /// descargada, para no duplicar las de la web).
    pub fn mk_ensure_brands(&mut self) {
        if !self.snapshot.brands.is_empty() || !self.db.crm_pulled_once() {
            return;
        }
        if self.db.ensure_brands().unwrap_or(0) > 0 {
            self.refresh_data();
        }
    }

    /// `#/marketing/nueva`: la publicación se crea (en el día pedido, con la marca elegida) y se abre.
    pub fn mk_new_post(&mut self, date: Option<&str>, time: Option<&str>, brand: Option<&str>, campaign: Option<&str>, cx: &mut Context<Self>) {
        let chosen = self.mk.brand.clone();
        let brand = brand.or((chosen != "all").then_some(chosen.as_str())).map(str::to_string);
        let mut x = mk::new_post(&self.snapshot.brands, brand.as_deref(), date, time, campaign, &today_iso());
        if !self.brand_has_space(&x.brand_id) {
            self.stamp_space(&mut x);
        }
        if let Ok(saved) = self.db.save_post(x) {
            self.refresh_data();
            self.mk_open_post(&saved.id, cx);
        }
    }

    pub fn mk_open_post(&mut self, id: &str, cx: &mut Context<Self>) {
        self.mk.menu = None;
        self.mk.post = Some(id.to_string());
        self.mk.campaign = None;
        self.mk.brand_page = None;
        self.mk.copy_fb = false;
        self.reset_main_scroll();
        cx.notify();
    }

    pub fn mk_open_campaign(&mut self, id: &str, cx: &mut Context<Self>) {
        self.mk.menu = None;
        self.mk.campaign = Some(id.to_string());
        self.mk.post = None;
        self.mk.brand_page = None;
        self.reset_main_scroll();
        cx.notify();
    }

    pub fn mk_open_brand(&mut self, id: &str, cx: &mut Context<Self>) {
        self.mk_flush_portal(cx);
        // Su ficha dice si tiene portal: si aún no se sabe, se mira.
        if self.known_portals().is_none() && self.session_email.is_some() {
            self.portal_load_portals(cx);
        }
        self.mk.menu = None;
        self.mk.brand_page = Some(id.to_string());
        self.mk.post = None;
        self.mk.campaign = None;
        self.reset_main_scroll();
        cx.notify();
    }

    /// Mover de etapa (tablero, menú o pasos de la pieza): «t → Etapa».
    pub fn mk_set_status(&mut self, id: &str, status: &'static str, cx: &mut Context<Self>) {
        self.mk.menu = None;
        let Some(mut x) = self.snapshot.posts.iter().find(|x| x.id == id).cloned() else { return };
        if x.status == status {
            cx.notify();
            return;
        }
        x.status = status.into();
        let title = if x.title.is_empty() { "La pieza".to_string() } else { x.title.clone() };
        let _ = self.db.save_post(x);
        self.refresh_data();
        self.push_toast(format!("{title} → {}", mk::status_label(status)), Tone::Default, cx);
    }

    /// «Duplicar» (una semana después). Desde la pieza se abre la copia.
    pub fn mk_duplicate(&mut self, id: &str, from_page: bool, cx: &mut Context<Self>) {
        self.mk.menu = None;
        let Some(x) = self.snapshot.posts.iter().find(|x| x.id == id).cloned() else { return };
        let dup = mk::duplicate_post(&x, from_page);
        let new_id = dup.id.clone();
        let _ = self.db.save_post(dup);
        self.refresh_data();
        if from_page {
            self.push_toast("Duplicada una semana después", Tone::Success, cx);
            self.mk_open_post(&new_id, cx);
        } else {
            self.push_toast("Duplicada una semana después", Tone::Default, cx);
        }
    }

    /// «Publicada» en Copias: si era para más adelante, con fecha de hoy.
    pub fn mk_mark_published(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(mut x) = self.snapshot.posts.iter().find(|x| x.id == id).cloned() else { return };
        let today = today_iso();
        x.status = "publicado".into();
        if x.date > today {
            x.date = today;
        }
        let _ = self.db.save_post(x);
        self.refresh_data();
        self.push_toast("Marcada como publicada · Apunta sus resultados en unos días.", Tone::Success, cx);
    }

    /// `copy`: «No hay … que copiar.» o «… copiado».
    pub fn mk_copy(&mut self, text: &str, what: &str, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.push_toast(format!("No hay {} que copiar.", what.to_lowercase()), Tone::Warning, cx);
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        self.push_toast(format!("{what} copiado"), Tone::Success, cx);
    }

    /// El feed: soltar una casilla sobre otra intercambia sus fechas.
    pub fn mk_swap(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        self.mk.feed_over = None;
        let a = self.snapshot.posts.iter().find(|x| x.id == from).cloned();
        let b = self.snapshot.posts.iter().find(|x| x.id == to).cloned();
        if let (Some(mut a), Some(mut b)) = (a, b)
            && mk::swap_dates(&mut a, &mut b)
        {
            let _ = self.db.save_post(a);
            let _ = self.db.save_post(b);
            self.refresh_data();
            self.push_toast("Intercambiadas de fecha", Tone::Default, cx);
        }
        cx.notify();
    }

    /// «Nueva marca»: se crea y se abre su ficha.
    pub fn mk_new_brand(&mut self, cx: &mut Context<Self>) {
        let b = mk::new_brand(self.snapshot.brands.len());
        if let Ok(saved) = self.db.save_brand(b) {
            self.refresh_data();
            self.mk_open_brand(&saved.id, cx);
            self.mk.portal_pending = self.mk_auto_portal().then_some(saved.id);
        }
    }

    /// Si cada marca nueva crea su portal sola.
    pub fn mk_auto_portal(&self) -> bool {
        self.db.get_meta(AUTO_PORTAL_META).ok().flatten().as_deref() == Some("1")
    }

    /// Al salir de la ficha de una marca recién creada: su portal, si ya tiene nombre.
    pub fn mk_flush_portal(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.mk.portal_pending.take() else { return };
        if self.snapshot.brands.iter().any(|b| b.id == id && !b.name.trim().is_empty() && b.name.trim() != mk::NEW_BRAND_NAME) {
            self.portal_make_for_brands(vec![id], cx);
        }
    }

    /// Guarda un campo de la pieza abierta (cada cambio se guarda solo).
    pub fn mk_post_field(&mut self, key: &str, text: String, cx: &mut Context<Self>) {
        let Some(id) = self.mk.post.clone() else { return };
        if self.mk.loaded.as_deref() != Some(id.as_str()) {
            return;
        }
        let Some(mut x) = self.snapshot.posts.iter().find(|x| x.id == id).cloned() else { return };
        let before = serde_json::to_value(&x).ok();
        match key {
            "title" => x.title = text.chars().take(160).collect(),
            "time" => {
                let t = text.trim();
                if t.is_empty() {
                    x.time.clear();
                } else if let Some((h, m)) = t.split_once(':')
                    && let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>())
                    && h < 24
                    && m < 60
                    && m.to_string().len() <= 2
                {
                    x.time = format!("{h:02}:{m:02}");
                } else {
                    return;
                }
            }
            "hashtags" => x.hashtags = text.chars().take(600).collect(),
            "url" => x.url = text.chars().take(500).collect(),
            "visualScript" => x.visual_script = text.chars().take(4000).collect(),
            "copyIg" => x.copy_ig = text.chars().take(2200).collect(),
            "copyFb" => x.copy_fb = text.chars().take(4000).collect(),
            "notes" => x.notes = text.chars().take(2000).collect(),
            _ => return,
        }
        // Lo que pone el código al abrir la pieza no es un cambio.
        if serde_json::to_value(&x).ok() == before {
            return;
        }
        // Al escribir solo cambia esta pieza: se guarda y se pone al día en lo cargado, sin releer
        // toda la base en cada tecla.
        match self.db.save_post(x) {
            Ok(saved) => {
                if let Some(slot) = self.snapshot.posts.iter_mut().find(|p| p.id == saved.id) {
                    *slot = saved;
                }
            }
            Err(e) => self.push_toast(format!("No se pudo guardar la pieza: {e}"), Tone::Danger, cx),
        }
        cx.notify();
    }

    /// Guarda un campo de la marca abierta.
    pub fn mk_brand_field(&mut self, key: &str, text: String, cx: &mut Context<Self>) {
        let Some(id) = self.mk.brand_page.clone() else { return };
        if self.mk.b_loaded.as_deref() != Some(id.as_str()) {
            return;
        }
        let Some(mut b) = self.snapshot.brands.iter().find(|b| b.id == id).cloned() else { return };
        let before = serde_json::to_value(&b).ok();
        let digits = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<String>().parse::<f64>().unwrap_or(0.0).max(0.0).round();
        let hex_ok = |t: &str| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit());
        match key {
            "name" => b.name = text.chars().take(80).collect(),
            "handle" => b.handle = text.chars().take(60).collect(),
            "industry" => b.industry = text.chars().take(160).collect(),
            "fonts" => b.fonts = text.chars().take(160).collect(),
            "cadence" => b.cadence = digits(&text),
            "followers" => b.followers = digits(&text),
            "cta" => b.cta = text.chars().take(200).collect(),
            "link" => b.link = text.chars().take(300).collect(),
            "tone" => b.tone = text.chars().take(1000).collect(),
            "audience" => b.audience = text.chars().take(2000).collect(),
            "pillars" => b.pillars = text.chars().take(2000).collect(),
            "hashtags" => b.hashtags = text.chars().take(1000).collect(),
            "hashtagSets" => b.hashtag_sets = text.chars().take(3000).collect(),
            "guidelines" => b.guidelines = text.chars().take(3000).collect(),
            "primary" | "secondary" | "accent" => {
                let t = text.trim();
                if !hex_ok(t) {
                    return;
                }
                let v = t.to_lowercase();
                match key {
                    "primary" => b.colors.primary = v,
                    "secondary" => b.colors.secondary = v,
                    _ => b.colors.accent = v,
                }
            }
            _ => return,
        }
        if serde_json::to_value(&b).ok() == before {
            return;
        }
        match self.db.save_brand(b) {
            Ok(saved) => {
                if let Some(slot) = self.snapshot.brands.iter_mut().find(|x| x.id == saved.id) {
                    *slot = saved;
                }
            }
            Err(e) => self.push_toast(format!("No se pudo guardar la marca: {e}"), Tone::Danger, cx),
        }
        cx.notify();
    }

    /// Carga los campos de la pieza y de la marca abiertas cuando cambian.
    pub fn mk_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mk.post != self.mk.loaded {
            self.mk.loaded = None;
            if let Some(x) = self.mk.post.as_ref().and_then(|id| self.snapshot.posts.iter().find(|x| &x.id == id)).cloned() {
                let set = |st: &Entity<InputState>, v: String, window: &mut Window, cx: &mut Context<Self>| st.update(cx, |s, cx| s.set_value(v, window, cx));
                let set_a = |st: &Entity<TextareaState>, v: String, window: &mut Window, cx: &mut Context<Self>| st.update(cx, |s, cx| s.set_value(v, window, cx));
                set(&self.mk.title.clone(), x.title.clone(), window, cx);
                set(&self.mk.time.clone(), x.time.clone(), window, cx);
                set(&self.mk.hashtags.clone(), x.hashtags.clone(), window, cx);
                set(&self.mk.url.clone(), x.url.clone(), window, cx);
                set_a(&self.mk.script.clone(), x.visual_script.clone(), window, cx);
                set_a(&self.mk.copy_ig.clone(), x.copy_ig.clone(), window, cx);
                set_a(&self.mk.copy_fb_in.clone(), x.copy_fb.clone(), window, cx);
                set_a(&self.mk.notes.clone(), x.notes.clone(), window, cx);
                if x.title.is_empty() {
                    let t = self.mk.title.clone();
                    t.update(cx, |s, cx| s.focus(window, cx));
                }
                self.mk.loaded = Some(x.id);
            }
        }
        if self.mk.brand_page != self.mk.b_loaded {
            self.mk.b_loaded = None;
            if let Some(b) = self.mk.brand_page.as_ref().and_then(|id| self.snapshot.brands.iter().find(|b| &b.id == id)).cloned() {
                let num = |v: f64| if v > 0.0 { schwarck_core::models::js_number(v) } else { String::new() };
                for (key, st) in self.mk.b_inputs.clone() {
                    let v = match key {
                        "name" => b.name.clone(),
                        "handle" => b.handle.clone(),
                        "industry" => b.industry.clone(),
                        "fonts" => b.fonts.clone(),
                        "cadence" => num(b.cadence),
                        "followers" => num(b.followers),
                        "cta" => b.cta.clone(),
                        "link" => b.link.clone(),
                        "primary" => if b.colors.primary.is_empty() { "#000000".into() } else { b.colors.primary.clone() },
                        "secondary" => if b.colors.secondary.is_empty() { "#000000".into() } else { b.colors.secondary.clone() },
                        _ => if b.colors.accent.is_empty() { "#000000".into() } else { b.colors.accent.clone() },
                    };
                    st.update(cx, |s, cx| s.set_value(v, window, cx));
                }
                for (key, st) in self.mk.b_areas.clone() {
                    let v = match key {
                        "tone" => b.tone.clone(),
                        "audience" => b.audience.clone(),
                        "pillars" => b.pillars.clone(),
                        "hashtags" => b.hashtags.clone(),
                        "hashtagSets" => b.hashtag_sets.clone(),
                        _ => b.guidelines.clone(),
                    };
                    st.update(cx, |s, cx| s.set_value(v, window, cx));
                }
                self.mk.b_loaded = Some(b.id);
            }
        }
    }

    /// Lo que se pide al formulario de campaña (`CampaignForm`).
    pub fn mk_open_campaign_form(&mut self, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let found = id.and_then(|id| self.snapshot.campaigns.iter().find(|c| c.id == id)).cloned();
        let c = found.clone().unwrap_or_else(|| {
            let mut c = mk::new_campaign(&self.snapshot.brands, self.snapshot.campaigns.len(), &today_iso());
            if self.mk.brand != "all" {
                c.brand_id = self.mk.brand.clone();
            }
            c
        });
        let mut v = std::collections::BTreeMap::new();
        v.insert("name", c.name.clone());
        v.insert("brand", c.brand_id.clone());
        v.insert("status", if c.status.is_empty() { "planned".into() } else { c.status.clone() });
        v.insert("color", if c.color.is_empty() { mk::CAMPAIGN_COLORS[0].into() } else { c.color.clone() });
        v.insert("icon", c.icon.clone());
        v.insert("start", c.start.clone());
        v.insert("end", c.end.clone());
        v.insert("goal", c.goal.clone());
        v.insert("budget", forms::amount_text_es(c.budget));
        v.insert("spent", forms::amount_text_es(c.spent));
        v.insert("currency", if c.currency.is_empty() { BASE_CURRENCY.into() } else { c.currency.clone() });
        v.insert("target", forms::amount_text_es(c.leads_target));
        v.insert("per_week", forms::amount_text_es(c.plan.per_week));
        v.insert("message", c.plan.message.clone());
        v.insert("notes", c.notes.clone());
        self.editing_campaign = Some(c);
        let kind = if found.is_some() { crate::ModalKind::EditCampaign } else { crate::ModalKind::NewCampaign };
        self.prefill_form(kind, v, window, cx);
    }
}
