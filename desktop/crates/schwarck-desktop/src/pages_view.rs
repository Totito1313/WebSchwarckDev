//! Páginas (`src/ui/negocio/screens/Paginas.jsx`): notas, guías, briefs y actas, como en Notion.
//! El árbol a la izquierda (favoritas primero, con sus subpáginas plegables) y la página con su
//! portada, su icono, su cliente y proyecto y sus bloques. Cada bloque se escribe en un campo y,
//! sin foco, se lee con sus enlaces (la clave de una tarea, el número de un documento o
//! `[[otra página]]`). Las reglas están en `schwarck_core::pages`.
//!
//! Los iconos de página son emojis en los datos (como en la web); aquí se pintan con el icono
//! equivalente, sin emojis en pantalla.

use crate::customers::eyebrow;
use crate::{ConfirmDelete, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, AppContext, Bounds, ClipboardItem, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, anchored, deferred, div, linear_color_stop, linear_gradient, point, px, relative, rgb, size,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::models::{Page, edited_text_es};
use schwarck_core::pages::{
    self, Backlink, PageScope, TEMPLATES, Token, b_checked, b_kind, b_str, b_text, block, is_list, is_textual, kind_label, kind_placeholder, page_title,
};
use schwarck_core::work::{Work, task_status_label};
use schwarck_ui::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// `localStorage['ng-pages-open']`: las ramas abiertas del árbol.
pub const OPEN_META: &str = "ng-pages-open";

/* ── Iconos (los emojis de la web, pintados con su icono) ──────────────── */

/// El selector de iconos: cada emoji que se guarda y el icono con el que se pinta.
pub const ICONS: [(&str, IconName); 34] = [
    ("\u{1F4C4}", IconName::FileText),
    ("\u{1F4DD}", IconName::PencilToSquare),
    ("\u{1F4CC}", IconName::MapPin),
    ("\u{1F4CE}", IconName::Paperclip),
    ("\u{1F4DA}", IconName::BookOpen),
    ("\u{1F5C2}\u{FE0F}", IconName::Folder),
    ("\u{1F4A1}", IconName::CircleInfo),
    ("\u{1F680}", IconName::Rocket),
    ("\u{1F3AF}", IconName::Flag),
    ("\u{2705}", IconName::CircleCheck),
    ("\u{1F4C5}", IconName::Calendar),
    ("\u{1F4CA}", IconName::ChartColumn),
    ("\u{1F4C8}", IconName::ChartLine),
    ("\u{1F4B0}", IconName::CircleDollar),
    ("\u{1F9FE}", IconName::Receipt),
    ("\u{1F91D}", IconName::ThumbsUp),
    ("\u{1F465}", IconName::Persons),
    ("\u{1F3A8}", IconName::Palette),
    ("\u{1F4F1}", IconName::Smartphone),
    ("\u{1F4BB}", IconName::Display),
    ("\u{2699}\u{FE0F}", IconName::Gear),
    ("\u{1F527}", IconName::Wrench),
    ("\u{1F4E3}", IconName::Megaphone),
    ("\u{2728}", IconName::Sparkles),
    ("\u{1F525}", IconName::Thunderbolt),
    ("\u{2B50}", IconName::Star),
    ("\u{1F4E6}", IconName::Box),
    ("\u{1F3F7}\u{FE0F}", IconName::Bookmark),
    ("\u{1F3E0}", IconName::House),
    ("\u{1F3E2}", IconName::Briefcase),
    ("\u{1F310}", IconName::Globe),
    ("\u{1F512}", IconName::Lock),
    ("\u{1F3AC}", IconName::CirclePlay),
    ("\u{1F4F8}", IconName::Picture),
];

/// El icono de un emoji guardado (`pageIcon`); los que no se conocen, como una página.
pub fn emoji_icon(emoji: &str) -> IconName {
    let bare = emoji.trim_end_matches('\u{FE0F}');
    if bare == "\u{1F501}" {
        return IconName::ArrowsRotateRight;
    }
    ICONS.iter().find(|(e, _)| e.trim_end_matches('\u{FE0F}') == bare).map_or(IconName::FileText, |(_, i)| *i)
}

fn page_icon(p: &Page) -> IconName {
    if p.icon.is_empty() { IconName::FileText } else { emoji_icon(&p.icon) }
}

/// `COVERS`: el cielo y ocho colores (`coverBg`: el color y, al fondo, el mismo al 62 % hacia negro).
pub const COVERS: [&str; 9] = ["sky", "#1d2126", "#00b8d4", "#0071bc", "#1f9d46", "#8e5bd6", "#f97316", "#d9a406", "#e0352b"];

fn hex_color(c: &str) -> Option<u32> {
    u32::from_str_radix(c.trim_start_matches('#'), 16).ok().filter(|_| c.starts_with('#') && c.len() == 7)
}

fn cover_bg(color: &str) -> gpui::Background {
    if color == "sky" {
        return linear_gradient(160.0, linear_color_stop(rgb(0xcfe9f8), 0.0), linear_color_stop(rgb(0xfff6e6), 1.0));
    }
    let hex = hex_color(color).unwrap_or(0x00b8d4);
    let dark = (((hex >> 16 & 0xff) as f32 * 0.62) as u32) << 16 | (((hex >> 8 & 0xff) as f32 * 0.62) as u32) << 8 | ((hex & 0xff) as f32 * 0.62) as u32;
    linear_gradient(140.0, linear_color_stop(rgb(hex), 0.0), linear_color_stop(rgb(dark), 1.0))
}

/// La portada (`CoverArt`): un color, o el sitio de una imagen subida (que se ve en la web).
fn cover_art(cover: &Value, p: Palette) -> Option<Div> {
    if cover.is_null() || !cover.is_object() {
        return None;
    }
    if cover.get("url").and_then(Value::as_str).is_some_and(|u| !u.is_empty()) {
        return Some(div().size_full().bg(p.surface_secondary).flex().items_center().justify_center().child(icon(IconName::Picture, 24.0, p.muted)));
    }
    let color = cover.get("color").and_then(Value::as_str).unwrap_or("sky").to_string();
    Some(div().size_full().bg(cover_bg(&color)))
}

/* ── Estado de la pantalla ─────────────────────────────────────────────── */

/// Dónde se abre un buscador: en un punto (lo que se tocó) o bajo un bloque (lo que se escribió).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    Point(Point<Pixels>),
    Block,
}

/// Qué busca el buscador (`PointPicker`).
#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    /// «/» o «Añadir un bloque»: los tipos de bloque para un bloque.
    Kinds { block: String, slash: bool },
    /// «[[»: un enlace dentro del texto.
    LinkText { block: String, caret: usize },
    /// Un bloque «Enlace».
    LinkBlock { block: String },
    Move,
    Customer,
    Project,
}

/// El menú o buscador abierto.
#[derive(Clone, PartialEq, Debug)]
pub enum PageMenu {
    /// ⋮ de la página.
    More,
    /// La flecha de «Nueva página» (`where`: dónde está el botón).
    New(&'static str),
    /// El asa de un bloque, en el punto tocado.
    Block(String, Point<Pixels>),
    /// El icono de la página (`None`) o el de un destacado.
    Icon(Option<String>),
    Cover,
    Pick(Pick, At),
}

/// Los campos de la pantalla y el bloque que se está escribiendo.
pub struct PagesUi {
    pub search: Entity<InputState>,
    pub title: Entity<InputState>,
    pub block: Entity<TextareaState>,
    pub pick_q: Entity<InputState>,
    pub pick_active: usize,
    pub active: Option<String>,
    pub loaded: Option<String>,
    pub title_before: String,
    pub open: BTreeSet<String>,
    pub menu: Option<PageMenu>,
    pub save_seq: u64,
    /// Hay cambios de la página abierta sin guardar.
    pub dirty: bool,
    pub seq: u64,
}

impl PagesUi {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>, open: BTreeSet<String>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar páginas…"));
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Sin título"));
        let block_in = cx.new(|cx| TextareaState::new(window, cx).rows(1));
        let pick_q = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar…"));
        cx.subscribe_in(&search, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        cx.subscribe_in(&title, window, |this, st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let text: String = st.read(cx).value().replace('\n', " ").chars().take(200).collect();
                this.page_edit(cx, |p| p.title = text);
            }
            InputEvent::PressEnter { .. } => this.page_title_enter(window, cx),
            InputEvent::Blur => this.page_title_blur(cx),
            _ => cx.notify(),
        })
        .detach();
        cx.subscribe_in(&block_in, window, |this, st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let text = st.read(cx).value().to_string();
                this.page_block_input(text, window, cx);
            }
            InputEvent::PressEnter { secondary, shift } => this.page_block_enter(*secondary, *shift, window, cx),
            InputEvent::Blur => {
                this.page_flush(cx);
                if !matches!(this.pages_ui.menu, Some(PageMenu::Pick(..))) {
                    this.pages_ui.active = None;
                }
                cx.notify();
            }
            _ => cx.notify(),
        })
        .detach();
        cx.subscribe_in(&pick_q, window, |this, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.page_pick_enter(window, cx),
            InputEvent::Change => {
                this.pages_ui.pick_active = 0;
                cx.notify();
            }
            _ => cx.notify(),
        })
        .detach();
        Self {
            search,
            title,
            block: block_in,
            pick_q,
            pick_active: 0,
            active: None,
            loaded: None,
            title_before: String::new(),
            open,
            menu: None,
            save_seq: 0,
            dirty: false,
            seq: 0,
        }
    }

    pub fn inputs(&self) -> [&Entity<InputState>; 3] {
        [&self.search, &self.title, &self.pick_q]
    }
}

/* ── Lo que se enlaza (`linkItems`) ────────────────────────────────────── */

/// Una opción del buscador: id, lo de delante, el nombre, debajo y lo que se escribe al elegirla.
pub struct PickItem {
    pub id: String,
    pub lead: AnyElement,
    pub label: String,
    pub sub: String,
    pub insert: String,
}

fn doc_word(kind: &str) -> &'static str {
    match kind {
        "invoice" => "Factura",
        "quote" => "Cotización",
        "receipt" => "Recibo",
        "proposal" => "Propuesta",
        _ => "Documento",
    }
}

fn status_dot(status: &str, p: Palette) -> Hsla {
    match status {
        "request" | "doing" => p.accent,
        "review" => p.tone_solid(Tone::Warning),
        "done" => p.tone_solid(Tone::Success),
        _ => p.muted,
    }
}

fn link_items(w: &Work, pages: &[Page], p: Palette) -> Vec<PickItem> {
    let mut out: Vec<PickItem> = pages
        .iter()
        .map(|pg| PickItem {
            id: format!("page:{}", pg.id),
            lead: icon(page_icon(pg), 16.0, p.muted).into_any_element(),
            label: page_title(pg),
            sub: "Página".into(),
            insert: format!("[[{}]]", page_title(pg)),
        })
        .collect();
    let mut tasks: Vec<_> = w.tasks.iter().filter(|t| t.num > 0).collect();
    tasks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    out.extend(tasks.into_iter().map(|t| PickItem {
        id: format!("task:{}", t.id),
        lead: div().size(px(8.0)).rounded_full().bg(status_dot(&t.status, p)).into_any_element(),
        label: format!("{} · {}", w.task_key(t), if t.title.is_empty() { "Sin título" } else { t.title.as_str() }),
        sub: {
            let n = w.project_name(&t.project_id);
            if n.is_empty() { "Tarea sin proyecto".into() } else { n }
        },
        insert: w.task_key(t),
    }));
    let mut docs: Vec<_> = w.docs.iter().filter(|d| !d.number.is_empty()).collect();
    docs.sort_by(|a, b| b.issue_date.cmp(&a.issue_date));
    out.extend(docs.into_iter().map(|d| PickItem {
        id: format!("doc:{}", d.id),
        lead: icon(IconName::FileText, 16.0, p.muted).into_any_element(),
        label: format!("{} · {}", d.number, d.customer.as_ref().map(|c| c.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Sin cliente".into())),
        sub: doc_word(&d.doc_type).into(),
        insert: d.number.clone(),
    }));
    out
}

/* ── Chips y texto con enlaces (`Inline`) ──────────────────────────────── */

/// `chip`: `rounded-lg bg-default px-1.5 text-[0.88em] font-medium`, hover `bg-default-hover`.
fn chip(id: String, p: Palette) -> Stateful<Div> {
    let hover = p.default_hover;
    div()
        .id(ElementId::Name(id.into()))
        .mx(px(2.0))
        .flex()
        .flex_none()
        .max_w_full()
        .items_center()
        .gap(px(4.0))
        .rounded(px(8.0))
        .bg(p.surface_tertiary)
        .px(px(6.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
}

fn page_chip(id: String, pg: &Page, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let pid = pg.id.clone();
    chip(id, p)
        .child(icon(page_icon(pg), 13.0, p.muted))
        .child(div().truncate().child(page_title(pg)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&pid, cx)))
        .into_any_element()
}

fn task_chip(id: String, w: &Work, t: &schwarck_core::models::Task, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let tid = t.id.clone();
    let done = t.status == "done";
    let mut name = div().truncate().child(if t.title.is_empty() { "Sin título".to_string() } else { t.title.clone() });
    if done {
        name = name.text_color(p.muted).line_through();
    }
    chip(id, p)
        .child(div().size(px(6.0)).flex_none().rounded_full().bg(status_dot(&t.status, p)))
        .child(div().flex_none().font_family("Consolas").text_color(p.muted).child(w.task_key(t)))
        .child(name)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task(&tid, cx)))
        .into_any_element()
}

fn doc_chip(id: String, d: &schwarck_core::models::DocRecord, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let did = d.id.clone();
    let who = d.customer.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    chip(id, p)
        .child(icon(IconName::FileText, 13.0, p.muted))
        .child(div().flex_none().font_family("Consolas").child(d.number.clone()))
        .when(!who.is_empty(), |c| c.child(div().truncate().text_color(p.muted).child(who)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&did, cx)))
        .into_any_element()
}

/// Las palabras de un trozo de texto (para que el renglón parta entre palabras).
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        cur.push(c);
        if c == ' ' {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `Inline`: el texto con sus enlaces, negritas, cursivas, tachados y código.
fn inline(key: &str, text: &str, w: &Work, pages: &[Page], p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut lines = div().flex().flex_col().min_w(px(0.0));
    for (li, line) in text.split('\n').enumerate() {
        let mut row = div().flex().flex_wrap().items_baseline().min_w(px(0.0)).min_h(px(24.0));
        for (ti, tok) in pages::tokens(line).into_iter().enumerate() {
            let id = format!("{key}-{li}-{ti}");
            match tok {
                Token::Text(t) => {
                    row = row.children(words(t).into_iter().map(|w| div().whitespace_nowrap().child(w)));
                }
                Token::Bold(t) => row = row.children(words(t).into_iter().map(|w| div().font_weight(FontWeight::BOLD).whitespace_nowrap().child(w))),
                Token::Em(t) => row = row.children(words(t).into_iter().map(|w| div().italic().whitespace_nowrap().child(w))),
                Token::Strike(t) => row = row.children(words(t).into_iter().map(|w| div().line_through().whitespace_nowrap().child(w))),
                Token::Code(t) => {
                    row = row.child(div().rounded(px(6.0)).bg(p.surface_tertiary).px(px(4.0)).font_family("Consolas").text_size(px(13.0)).child(t.to_string()))
                }
                Token::Url(u) => {
                    let url = u.to_string();
                    let shown = u.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").to_string();
                    row = row.child(
                        div()
                            .id(ElementId::Name(id.into()))
                            .text_color(p.accent)
                            .underline()
                            .cursor_pointer()
                            .child(shown)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_ev, _w, cx| cx.open_url(&url)),
                    );
                }
                Token::MdLink { label, href } => {
                    let url = href.to_string();
                    row = row.child(
                        div()
                            .id(ElementId::Name(id.into()))
                            .text_color(p.accent)
                            .underline()
                            .cursor_pointer()
                            .child(label.to_string())
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_ev, _w, cx| cx.open_url(&url)),
                    );
                }
                Token::Page(title) => match pages::page_by_title(pages, title) {
                    Some(pg) => row = row.child(page_chip(id, pg, p, cx)),
                    None => {
                        let t = title.to_string();
                        row = row.child(
                            chip(id, p)
                                .bg(gpui::transparent_black())
                                .border_1()
                                .border_dashed()
                                .border_color(p.border)
                                .child(icon(IconName::Plus, 12.0, p.muted))
                                .child(div().truncate().child(title.to_string()))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.create_page_now(&PageScope { title: t.clone(), ..Default::default() }, "blank", cx))),
                        );
                    }
                },
                Token::Doc(n) => match w.docs.iter().find(|d| d.number == n) {
                    Some(d) => row = row.child(doc_chip(id, d, p, cx)),
                    None => row = row.child(div().child(n.to_string())),
                },
                Token::Task(k) => match w.find_task_by_key(k) {
                    Some(t) => row = row.child(task_chip(id, w, t, p, cx)),
                    None => row = row.child(div().child(k.to_string())),
                },
            }
        }
        lines = lines.child(row);
    }
    lines
}

/* ── Piezas ────────────────────────────────────────────────────────────── */

/// Una fila de menú (como `dropdown_item`).
fn menu_row(id: String, ico: Option<IconName>, label: &str, desc: Option<&str>, danger: bool, disabled: bool, p: Palette) -> Stateful<Div> {
    let row = dropdown_item(ElementId::Name(id.into()), ico, label.to_string(), desc.map(|d| SharedString::from(d.to_string())), None, danger, p);
    if disabled { row.opacity(0.5).cursor_default().hover(|s| s.bg(gpui::transparent_black())) } else { row }
}

fn panel_box(width: f32, rows: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .w(px(width))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(rows)
}

/// Un menú abierto en un punto de la ventana (`PointMenu`, `bottom start`, a 4 px).
fn at_point(seq: u64, at: Point<Pixels>, body: Div, priority: usize) -> AnyElement {
    deferred(anchored().position(point(at.x, at.y + px(4.0))).child(animate_popover_enter(ElementId::Name(format!("pg-pt-{seq}").into()), body)))
        .with_priority(priority)
        .into_any_element()
}

/// Un menú debajo de su botón, pegado a su borde derecho (`bottom end`; se voltea si no cabe).
fn below_end(seq: u64, span: f32, body: Div) -> AnyElement {
    let target = Bounds::new(point(px(0.0), px(-span)), size(px(0.0), px(span)));
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .anchor(Anchor::TopRight)
            .attach(target, Anchor::BottomRight)
            .child(animate_popover_enter(ElementId::Name(format!("pg-be-{seq}").into()), body)),
    )
    .with_priority(22)
    .into_any_element()
}

/// Un menú debajo de su botón, desde su borde izquierdo (`bottom start`).
fn below_start(seq: u64, span: f32, body: Div) -> AnyElement {
    let target = Bounds::new(point(px(0.0), px(-span)), size(px(0.0), px(span)));
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .anchor(Anchor::TopLeft)
            .attach(target, Anchor::BottomLeft)
            .child(animate_popover_enter(ElementId::Name(format!("pg-bs-{seq}").into()), body)),
    )
    .with_priority(22)
    .into_any_element()
}

/// `NewPageButton`: «Nueva página» (en blanco) y la flecha con las plantillas.
fn new_page_button(app: &SchwarckApp, place: &'static str, scope: PageScope, small: bool, label: &str, variant: BtnVariant, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let size = if small { BtnSize::Sm } else { BtnSize::Md };
    let s1 = scope.clone();
    let main = group_segment_left(ElementId::Name(format!("pg-new-{place}").into()), Some(IconName::Plus), Some(label.to_string().into()), variant, size, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.create_page_now(&s1, "blank", cx)));
    let arrow = group_segment_right(ElementId::Name(format!("pg-new-more-{place}").into()), Some(IconName::ChevronDown), None, variant, size, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_page_menu(PageMenu::New(place), cx)));
    let mut wrap = div().relative().flex_none().child(split_button_shell(main.into_any_element(), arrow.into_any_element(), variant == BtnVariant::Primary, variant, p));
    if app.pages_ui.menu == Some(PageMenu::New(place)) {
        let mut rows: Vec<AnyElement> = Vec::new();
        for (key, name, emoji, note) in TEMPLATES {
            let s = scope.clone();
            rows.push(
                dropdown_item(ElementId::Name(format!("pg-tpl-{place}-{key}").into()), Some(emoji_icon(emoji)), name, Some(note.into()), None, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.create_page_now(&s, key, cx)))
                    .into_any_element(),
            );
        }
        let h = if small { 32.0 } else { 36.0 };
        wrap = wrap.child(div().absolute().top(px(h + 4.0)).right_0().child(below_end(app.pages_ui.seq, h + 8.0, panel_box(288.0, rows, p))));
    }
    wrap
}

/* ── El árbol (`Tree`) ─────────────────────────────────────────────────── */

fn tree_row(app: &SchwarckApp, pg: &Page, depth: usize, seen: &mut Vec<String>, current: Option<&str>, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    if seen.iter().any(|x| *x == pg.id) {
        return Vec::new();
    }
    seen.push(pg.id.clone());
    let pages_all = &app.snapshot.pages;
    let kids = pages::children_of(&pg.id, pages_all);
    let open = app.pages_ui.open.contains(&pg.id);
    let on = current == Some(pg.id.as_str());
    let group: SharedString = format!("pg-tree-{}", pg.id).into();
    let hover = p.surface_tertiary;
    let toggle: AnyElement = if kids.is_empty() {
        div().size(px(24.0)).flex_none().into_any_element()
    } else {
        let id = pg.id.clone();
        div()
            .id(ElementId::Name(format!("pg-tw-{}", pg.id).into()))
            .size(px(24.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |s| s.bg(p.default_hover))
            .child(icon(if open { IconName::ChevronDown } else { IconName::ChevronRight }, 14.0, p.muted))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tree(&id, cx)))
            .into_any_element()
    };
    let id_open = pg.id.clone();
    let id_sub = pg.id.clone();
    let row = div()
        .id(ElementId::Name(format!("pg-tr-{}", pg.id).into()))
        .group(group.clone())
        .flex()
        .items_center()
        .gap(px(2.0))
        .rounded(px(12.0))
        .pr(px(4.0))
        .pl(px(4.0 + depth as f32 * 14.0))
        .when(on, |d| d.bg(hover))
        .when(!on, |d| d.hover(move |s| s.bg(hover)))
        .child(toggle)
        .child(
            div()
                .id(ElementId::Name(format!("pg-tl-{}", pg.id).into()))
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .items_center()
                .gap(px(8.0))
                .py(px(6.0))
                .text_sm()
                .cursor_pointer()
                .when(on, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.fg))
                .when(!on, |d| d.text_color(p.muted).hover(move |s| s.text_color(p.fg)))
                .child(icon(page_icon(pg), 14.0, p.muted))
                .child(div().truncate().child(page_title(pg)))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&id_open, cx))),
        )
        .child(
            div()
                .id(ElementId::Name(format!("pg-ta-{}", pg.id).into()))
                .size(px(24.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .opacity(0.0)
                .group_hover(group, |s| s.opacity(1.0))
                .hover(move |s| s.bg(p.default_hover))
                .child(icon(IconName::Plus, 14.0, p.muted))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.pages_ui.open.insert(id_sub.clone());
                    this.save_tree_open();
                    this.create_page_now(&PageScope { parent_id: id_sub.clone(), ..Default::default() }, "blank", cx);
                })),
        );
    let mut out = vec![row.into_any_element()];
    if open {
        for k in kids {
            out.extend(tree_row(app, k, depth + 1, &mut seen.clone(), current, p, cx));
        }
    }
    out
}

fn tree(app: &SchwarckApp, current: Option<&str>, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let q = app.pages_ui.search.read(cx).value().trim().to_string();
    let focused = app.focused_input == Some(app.pages_ui.search.entity_id());
    let input = Input::new(&app.pages_ui.search).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element();
    let clear = (!q.is_empty()).then(|| {
        search_clear_button("pg-q-clr", p)
            .on_click(cx.listener(|this, _ev, w, cx| {
                this.pages_ui.search.update(cx, |s, cx| s.set_value("", w, cx));
                cx.notify();
            }))
            .into_any_element()
    });
    let mut nav = div().flex().flex_col().gap(px(12.0));
    let all = &app.snapshot.pages;
    if !q.is_empty() {
        let found = pages::search(all, &q);
        if found.is_empty() {
            nav = nav.child(div().px(px(8.0)).text_sm().text_color(p.muted).child("Ninguna página coincide."));
        } else {
            let mut rows: Vec<AnyElement> = Vec::new();
            for pg in found {
                rows.extend(tree_row(app, pg, 0, &mut Vec::new(), current, p, cx));
            }
            nav = nav.child(div().flex().flex_col().children(rows));
        }
    } else {
        let favs = pages::favorites(all);
        if !favs.is_empty() {
            let mut rows: Vec<AnyElement> = Vec::new();
            for pg in favs {
                rows.extend(tree_row(app, pg, 0, &mut Vec::new(), current, p, cx));
            }
            nav = nav.child(div().child(div().px(px(8.0)).pb(px(4.0)).child(eyebrow("Favoritas", p))).child(div().flex().flex_col().children(rows)));
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        for pg in pages::roots(all) {
            rows.extend(tree_row(app, pg, 0, &mut Vec::new(), current, p, cx));
        }
        nav = nav.child(div().child(div().px(px(8.0)).pb(px(4.0)).child(eyebrow("Todas", p))).child(div().flex().flex_col().children(rows)));
    }
    div().flex().flex_col().gap(px(12.0)).child(hero_search_field(input, clear, focused, p)).child(nav)
}

/* ── Portada de la sección (`Overview`) ────────────────────────────────── */

fn page_card(app: &SchwarckApp, w: &Work, pg: &Page, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let kids = pages::children_of(&pg.id, &app.snapshot.pages).len();
    let mut wheres: Vec<String> = Vec::new();
    if !pg.project_id.is_empty() {
        let n = w.project_name(&pg.project_id);
        if !n.is_empty() {
            wheres.push(n);
        }
    }
    if let Some(c) = app.snapshot.customers.iter().find(|c| !pg.customer_id.is_empty() && c.id == pg.customer_id) {
        wheres.push(c.name.clone());
    }
    let mut parts: Vec<String> = Vec::new();
    if !wheres.is_empty() {
        parts.push(wheres.join(" · "));
    }
    if kids > 0 {
        parts.push(pages::plural(kids, "subpágina", "subpáginas"));
    }
    parts.push(edited_text_es(&pg.updated_at));
    let id = pg.id.clone();
    div()
        .id(ElementId::Name(format!("pg-card-{}", pg.id).into()))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(24.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .cursor_pointer()
        .child(div().h(px(64.0)).bg(p.surface_secondary).children(cover_art(&pg.cover, p)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(16.0))
                .pb(px(16.0))
                .child(div().mt(px(-20.0)).size(px(40.0)).rounded(px(12.0)).bg(p.surface).flex().items_center().justify_center().child(icon(page_icon(pg), 24.0, p.fg)))
                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(page_title(pg)))
                .child(div().line_clamp(2).text_xs().text_color(p.muted).child(parts.join(" · "))),
        )
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&id, cx)))
        .into_any_element()
}

fn overview(app: &SchwarckApp, w: &Work, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let cols = if app.view_w >= 1280.0 { 3 } else if app.view_w >= 640.0 { 2 } else { 1 };
    let mut templates = div().flex().gap(px(12.0)).pb(px(4.0));
    for (key, name, emoji, note) in TEMPLATES {
        templates = templates.child(
            div()
                .id(ElementId::Name(format!("pg-ov-{key}").into()))
                .w(px(192.0))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .rounded(px(24.0))
                .bg(p.surface)
                .shadow(p.surface_shadow())
                .p(px(16.0))
                .cursor_pointer()
                .child(icon(emoji_icon(emoji), 24.0, p.fg))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name))
                .child(div().line_clamp(2).text_xs().text_color(p.muted).child(note))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.create_page_now(&PageScope::default(), key, cx))),
        );
    }
    let mut out = div().flex().min_w(px(0.0)).flex_col().gap(px(32.0)).child(
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Empieza desde una plantilla"))
                    .child(div().text_sm().text_color(p.muted).child("Todo se puede cambiar después.")),
            )
            .child(div().id("pg-ov-scroll").w_full().overflow_x_scroll().child(templates)),
    );
    let all = &app.snapshot.pages;
    let favs = pages::favorites(all);
    if !favs.is_empty() {
        let cards: Vec<AnyElement> = favs.into_iter().map(|pg| page_card(app, w, pg, p, cx)).collect();
        out = out.child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Favoritas"))
                .child(div().grid().grid_cols(cols).gap(px(12.0)).children(cards)),
        );
    }
    let recent = pages::recent(all);
    let body: AnyElement = if recent.is_empty() {
        empty_state(
            IconName::SquareArticle,
            "Todavía no hay páginas",
            "Crea una para tus notas de reunión, el brief de un proyecto o una guía de trabajo.",
            Some(new_page_button(app, "empty", PageScope::default(), false, "Nueva página", BtnVariant::Primary, p, cx).into_any_element()),
            p,
        )
        .into_any_element()
    } else {
        let cards: Vec<AnyElement> = recent.into_iter().map(|pg| page_card(app, w, pg, p, cx)).collect();
        div().grid().grid_cols(cols).gap(px(12.0)).children(cards).into_any_element()
    };
    out.child(div().flex().flex_col().gap(px(12.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Recientes")).child(body))
}

/* ── La sección (`Paginas`) ────────────────────────────────────────────── */

pub fn render_pages(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let w = app.work();
    let id = app.page_open.clone();
    let lg = app.view_w >= 1024.0;
    let count = app.snapshot.pages.len();
    let mut screen = div().w_full().flex().flex_col().gap(px(24.0));
    if id.is_none() {
        screen = screen.child(page_header(
            "TRABAJO",
            "Páginas",
            "Notas, guías, briefs y actas. Enlázalas desde cualquier tarea o página escribiendo [[su título]]; dentro, la clave de una tarea o el número de un documento se convierten en enlaces.",
            Some(new_page_button(app, "header", PageScope::default(), false, "Nueva página", BtnVariant::Primary, p, cx).into_any_element()),
            p,
        ));
    }
    let mut aside = div().flex().flex_col().gap(px(12.0));
    if id.is_some() {
        aside = aside.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .px(px(4.0))
                .child(
                    div()
                        .id("pg-home")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .cursor_pointer()
                        .child(icon(IconName::SquareArticle, 16.0, p.fg))
                        .child("Páginas")
                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_page(cx))),
                )
                .child(new_page_button(app, "aside", PageScope::default(), true, "Nueva", BtnVariant::Secondary, p, cx)),
        );
    }
    aside = if count > 0 { aside.child(tree(app, id.as_deref(), p, cx)) } else { aside.child(div().px(px(8.0)).text_sm().text_color(p.muted).child("Todavía no hay páginas.")) };
    let main: AnyElement = match id.as_deref() {
        Some(pid) => match pages::find_page(&app.snapshot.pages, pid) {
            Some(pg) => hero_card(CardVariant::Default, p)
                .min_w(px(0.0))
                .overflow_hidden()
                .px(px(if app.view_w >= 640.0 { 40.0 } else { 20.0 }))
                .pt(px(if app.view_w >= 640.0 { 32.0 } else { 20.0 }))
                .pb(px(40.0))
                .child(editor(app, &w, pg, p, cx))
                .into_any_element(),
            None => empty_state(
                IconName::SquareArticle,
                "Esa página ya no existe",
                "",
                Some(
                    hero_button_md("pg-gone", None, "Ver páginas", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_page(cx)))
                        .into_any_element(),
                ),
                p,
            )
            .into_any_element(),
        },
        None => overview(app, &w, p, cx).into_any_element(),
    };
    let grid = if lg {
        div().w_full().flex().items_start().gap(px(24.0)).child(aside.w(px(260.0)).flex_none()).child(div().flex_1().min_w(px(0.0)).child(main))
    } else if id.is_some() {
        div().w_full().child(main)
    } else {
        div().w_full().flex().flex_col().gap(px(24.0)).child(aside).child(main)
    };
    screen.child(grid).into_any_element()
}

/* ── El editor (`Editor`) ──────────────────────────────────────────────── */

const TEXT_SIZE: f32 = 15.0;

/// `TEXT_STYLE` y `TOP` de cada bloque: tamaño, alto de renglón, peso y margen de arriba.
fn text_style(kind: &str) -> (f32, f32, FontWeight, f32) {
    match kind {
        "h1" => (30.0, 37.5, FontWeight::BOLD, 24.0),
        "h2" => (24.0, 33.0, FontWeight::SEMIBOLD, 20.0),
        "h3" => (18.0, 24.75, FontWeight::SEMIBOLD, 12.0),
        "code" => (13.0, 21.125, FontWeight::NORMAL, 0.0),
        "image" | "video" => (12.0, 16.0, FontWeight::NORMAL, 0.0),
        "toggle" => (TEXT_SIZE, 24.375, FontWeight::MEDIUM, 0.0),
        _ => (TEXT_SIZE, 24.375, FontWeight::NORMAL, 0.0),
    }
}

/// El texto de un bloque: el campo si es el que se escribe; si no, su lectura (o su ayuda).
fn text_block(app: &SchwarckApp, w: &Work, b: &Value, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let id = b_str(b, "id").to_string();
    let kind = b_kind(b).to_string();
    let (size_px, line, weight, _) = text_style(&kind);
    let checked = kind == "todo" && b_checked(b);
    let mut wrap = div().relative().min_w(px(0.0)).flex_1().text_size(px(size_px)).line_height(px(line)).font_weight(weight);
    if kind == "quote" {
        wrap = wrap.italic();
    }
    if kind == "code" {
        wrap = wrap.font_family("Consolas");
    }
    if checked {
        wrap = wrap.text_color(p.muted).line_through();
    } else {
        wrap = wrap.text_color(p.fg);
    }
    if app.pages_ui.active.as_deref() == Some(id.as_str()) {
        let area = Textarea::new(&app.pages_ui.block)
            .appearance(false)
            .text_size(px(size_px))
            .line_height(px(line))
            .font_weight(weight)
            .when(kind == "code", |t| t.font_family("Consolas"))
            .when(checked, |t| t.text_color(p.muted))
            .when(!checked, |t| t.text_color(p.fg));
        return wrap.child(
            div()
                .w_full()
                .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| this.page_block_key(ev, window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::Backspace, window, cx| this.page_block_backspace(window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::MoveUp, window, cx| this.page_block_arrow(true, window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::MoveDown, window, cx| this.page_block_arrow(false, window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::IndentInline, window, cx| this.page_block_tab(window, cx)))
                .child(area),
        );
    }
    let text = b_text(b);
    let bid = id.clone();
    let body: AnyElement = if text.is_empty() {
        let ph = if kind == "p" { "" } else { kind_placeholder(&kind) };
        div().min_h(px(line)).text_color(p.muted.opacity(0.7)).font_weight(weight).child(ph.to_string()).into_any_element()
    } else if kind == "code" {
        div().flex().flex_col().children(text.split('\n').map(|l| div().whitespace_nowrap().child(l.to_string()))).into_any_element()
    } else {
        inline(&format!("pg-in-{id}"), text, w, &app.snapshot.pages, p, cx).into_any_element()
    };
    wrap.child(
        div()
            .id(ElementId::Name(format!("pg-tx-{id}").into()))
            .w_full()
            .min_h(px(line))
            .cursor_text()
            .child(body)
            .on_click(cx.listener(move |this, _ev, window, cx| this.page_activate(&bid, None, window, cx))),
    )
}

/// `LinkCard`: lo enlazado (una página con sus subpáginas, una tarea o un documento).
fn link_card(app: &SchwarckApp, w: &Work, b: &Value, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let target = b_str(b, "target");
    let rid = b_str(b, "ref").to_string();
    let key = format!("pg-lc-{}", b_str(b, "id"));
    let gone = || {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(16.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px(px(12.0))
            .py(px(10.0))
            .text_sm()
            .text_color(p.muted)
            .child(icon(IconName::Link, 16.0, p.muted))
            .child("Lo enlazado ya no existe.")
            .into_any_element()
    };
    let hover = p.surface_tertiary;
    match target {
        "page" => {
            let Some(pg) = pages::find_page(&app.snapshot.pages, &rid) else { return gone() };
            let kids = pages::children_of(&pg.id, &app.snapshot.pages).len();
            let sub = [(kids > 0).then(|| pages::plural(kids, "subpágina", "subpáginas")), Some(edited_text_es(&pg.updated_at))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            div()
                .id(ElementId::Name(key.into()))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .px(px(12.0))
                .py(px(10.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(icon(page_icon(pg), 20.0, p.fg))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(page_title(pg)))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub)),
                )
                .child(icon(IconName::ChevronRight, 16.0, p.muted))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&rid, cx)))
                .into_any_element()
        }
        "task" => {
            let Some(t) = w.task(&rid) else { return gone() };
            let project = w.project_name(&t.project_id);
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .px(px(12.0))
                .py(px(10.0))
                .text_sm()
                .child(task_chip(key, w, t, p, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("{} · {}", task_status_label(&t.status), if project.is_empty() { "Sin proyecto".to_string() } else { project })),
                )
                .into_any_element()
        }
        _ => {
            let Some(d) = w.doc(&rid) else { return gone() };
            let who = d.customer.as_ref().map(|c| c.name.clone()).unwrap_or_default();
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .px(px(12.0))
                .py(px(10.0))
                .text_sm()
                .child(doc_chip(key, d, p, cx))
                .child(div().text_xs().text_color(p.muted).child(who))
                .into_any_element()
        }
    }
}

/// Un enlace, vídeo o PDF: la tarjeta con su dirección (se abre en el navegador).
fn url_card(id: &str, ico: IconName, title: &str, url: &str, empty: &str, p: Palette) -> AnyElement {
    if url.is_empty() {
        return div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(16.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px(px(12.0))
            .py(px(10.0))
            .text_sm()
            .text_color(p.muted)
            .child(icon(ico, 16.0, p.muted))
            .child(empty.to_string())
            .into_any_element();
    }
    let href = url.to_string();
    let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or("").to_string();
    let hover = p.surface_tertiary;
    div()
        .id(ElementId::Name(format!("pg-url-{id}").into()))
        .flex()
        .items_center()
        .gap(px(12.0))
        .rounded(px(16.0))
        .bg(p.surface_secondary)
        .px(px(12.0))
        .py(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(ico, 18.0, p.muted))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if title.is_empty() { host.clone() } else { title.to_string() }))
                .child(div().truncate().text_xs().text_color(p.muted).child(host)),
        )
        .child(icon(IconName::ArrowUpRightFromSquare, 14.0, p.muted))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_ev, _w, cx| cx.open_url(&href))
        .into_any_element()
}

/// Un bloque con su asa (`BlockRow`).
fn block_row(app: &SchwarckApp, w: &Work, page: &Page, i: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let b = &page.blocks[i];
    let id = b_str(b, "id").to_string();
    let kind = b_kind(b).to_string();
    let (_, line, _, top) = text_style(&kind);
    let group: SharedString = format!("pg-blk-{id}").into();

    let mark: Option<AnyElement> = match kind.as_str() {
        "bullet" => Some(div().mt(px(line / 2.0 - 3.0)).size(px(6.0)).flex_none().rounded_full().bg(p.fg).into_any_element()),
        "number" => {
            let mut n = 1;
            let mut j = i;
            while j > 0 && b_kind(&page.blocks[j - 1]) == "number" {
                n += 1;
                j -= 1;
            }
            Some(div().min_w(px(20.0)).flex_none().text_size(px(TEXT_SIZE)).line_height(px(line)).text_color(p.muted).child(format!("{n}.")).into_any_element())
        }
        "todo" => {
            let bid = id.clone();
            let on = b_checked(b);
            Some(
                div()
                    .id(ElementId::Name(format!("pg-chk-{id}").into()))
                    .mt(px(4.0))
                    .flex_none()
                    .cursor_pointer()
                    .child(hero_checkbox(ElementId::Name(format!("pg-cb-{id}").into()), "", None, if on { CheckState::Checked } else { CheckState::Unchecked }, false, false, p))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.page_block_edit(&bid, cx, |b| b["checked"] = json!(!b_checked(b))))),
            )
            .map(IntoElement::into_any_element)
        }
        _ => None,
    };

    let content: AnyElement = match kind.as_str() {
        "callout" => {
            let emoji = b_str(b, "emoji");
            let bid = id.clone();
            let mut pick = div().relative().flex_none().child(
                icon_button(ElementId::Name(format!("pg-co-{id}").into()), emoji_icon(if emoji.is_empty() { pages::EMOJI_CALLOUT } else { emoji }), BtnVariant::Ghost, BtnSize::Sm, p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_page_menu(PageMenu::Icon(Some(bid.clone())), cx))),
            );
            if app.pages_ui.menu == Some(PageMenu::Icon(Some(id.clone()))) {
                pick = pick.child(div().absolute().top(px(36.0)).left_0().child(below_start(app.pages_ui.seq, 40.0, icon_grid(Some(id.clone()), false, p, cx))));
            }
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .items_start()
                .gap(px(8.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .px(px(12.0))
                .py(px(10.0))
                .child(pick)
                .child(text_block(app, w, b, p, cx).pt(px(2.0)))
                .into_any_element()
        }
        "quote" => div()
            .relative()
            .flex()
            .min_w(px(0.0))
            .flex_1()
            .pl(px(15.0))
            .child(div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(p.fg))
            .child(text_block(app, w, b, p, cx))
            .into_any_element(),
        "code" => div().flex().min_w(px(0.0)).flex_1().rounded(px(16.0)).bg(p.surface_secondary).px(px(14.0)).py(px(12.0)).child(text_block(app, w, b, p, cx)).into_any_element(),
        "toggle" => {
            let open = b.get("open").and_then(Value::as_bool).unwrap_or(true);
            let bid = id.clone();
            let body = b_str(b, "body");
            let mut col = div().flex().min_w(px(0.0)).flex_1().flex_col().child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(4.0))
                    .child(
                        icon_button(ElementId::Name(format!("pg-tg-{id}").into()), if open { IconName::ChevronDown } else { IconName::ChevronRight }, BtnVariant::Ghost, BtnSize::Xs, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.page_block_edit(&bid, cx, |b| b["open"] = json!(!b.get("open").and_then(Value::as_bool).unwrap_or(true))))),
                    )
                    .child(text_block(app, w, b, p, cx)),
            );
            if open && !body.is_empty() {
                col = col.child(div().pl(px(28.0)).text_size(px(TEXT_SIZE)).text_color(p.fg).child(inline(&format!("pg-tb-{id}"), body, w, &app.snapshot.pages, p, cx)));
            }
            col.into_any_element()
        }
        k if is_textual(k) => text_block(app, w, b, p, cx).into_any_element(),
        "divider" => div().flex_1().my(px(12.0)).child(separator_h(p)).into_any_element(),
        "image" => {
            let url = b_str(b, "url");
            let fig: AnyElement = if url.is_empty() {
                div()
                    .h(px(128.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_dashed()
                    .border_color(p.border)
                    .text_sm()
                    .text_color(p.muted)
                    .child(icon(IconName::Picture, 16.0, p.muted))
                    .child("Las imágenes se suben desde el panel web")
                    .into_any_element()
            } else {
                url_card(&id, IconName::Picture, "Imagen", url, "", p)
            };
            div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(6.0)).child(fig).child(text_block(app, w, b, p, cx)).into_any_element()
        }
        "link" => div().min_w(px(0.0)).flex_1().child(link_card(app, w, b, p, cx)).into_any_element(),
        "bookmark" => div().min_w(px(0.0)).flex_1().child(url_card(&id, IconName::Globe, b_text(b), b_str(b, "url"), "Enlace web sin dirección", p)).into_any_element(),
        "video" => div().min_w(px(0.0)).flex_1().child(url_card(&id, IconName::CirclePlay, b_text(b), b_str(b, "url"), "Vídeo sin dirección", p)).into_any_element(),
        "file" => div().min_w(px(0.0)).flex_1().child(url_card(&id, IconName::Paperclip, b_text(b), b_str(b, "url"), "PDF sin archivo", p)).into_any_element(),
        "table" => {
            let rows: Vec<Vec<String>> = b
                .get("rows")
                .and_then(Value::as_array)
                .map(|r| r.iter().map(|row| row.as_array().map(|c| c.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()).collect())
                .unwrap_or_default();
            let header = b.get("header").and_then(Value::as_bool) != Some(false);
            let mut grid = div().w_full().flex().flex_col().rounded(px(16.0)).border_1().border_color(p.border).overflow_hidden();
            for (ri, r) in rows.iter().enumerate() {
                let head = header && ri == 0;
                grid = grid.child(
                    div()
                        .flex()
                        .when(ri > 0, |d| d.border_t_1().border_color(p.separator))
                        .when(head, |d| d.bg(p.surface_secondary).font_weight(FontWeight::SEMIBOLD))
                        .children(r.iter().map(|c| div().flex_1().min_w(px(0.0)).px(px(12.0)).py(px(8.0)).text_sm().text_color(p.fg).child(c.clone()))),
                );
            }
            div().min_w(px(0.0)).flex_1().child(grid).into_any_element()
        }
        "toc" => {
            let heads: Vec<(String, String)> = page
                .blocks
                .iter()
                .filter(|x| matches!(b_kind(x), "h1" | "h2" | "h3") && !b_text(x).trim().is_empty())
                .map(|x| (b_kind(x).to_string(), b_text(x).to_string()))
                .collect();
            let mut list = div().flex().flex_col().gap(px(2.0)).rounded(px(16.0)).bg(p.surface_secondary).px(px(12.0)).py(px(10.0));
            if heads.is_empty() {
                list = list.child(div().text_sm().text_color(p.muted).child("Los títulos de esta página salen aquí."));
            }
            for (k, t) in heads {
                let pad = match k.as_str() {
                    "h2" => 12.0,
                    "h3" => 24.0,
                    _ => 0.0,
                };
                list = list.child(div().pl(px(pad)).text_sm().text_color(p.fg).child(t));
            }
            div().min_w(px(0.0)).flex_1().child(list).into_any_element()
        }
        _ => div().flex_1().into_any_element(),
    };

    // El asa: tocarla abre las opciones del bloque en ese punto.
    let bid = id.clone();
    let handle = div()
        .id(ElementId::Name(format!("pg-grip-{id}").into()))
        .absolute()
        .left(px(-28.0))
        .top(px(4.0))
        .h(px(24.0))
        .w(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .cursor_pointer()
        .opacity(0.0)
        .group_hover(group.clone(), |s| s.opacity(1.0))
        .hover(move |s| s.bg(p.surface_tertiary))
        .child(icon(IconName::Grip, 14.0, p.muted))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                cx.stop_propagation();
                this.toggle_page_menu(PageMenu::Block(bid.clone(), ev.position), cx);
            }),
        );
    let mut row = div().group(group).relative().flex().items_start().gap(px(8.0)).py(px(2.0)).mt(px(top)).child(handle).children(mark).child(content);
    // «/» y «[[» abren su buscador debajo del bloque.
    if let Some(PageMenu::Pick(pick, At::Block)) = &app.pages_ui.menu {
        let mine = match pick {
            Pick::Kinds { block, .. } | Pick::LinkText { block, .. } | Pick::LinkBlock { block } => *block == id,
            _ => false,
        };
        if mine {
            row = row.child(div().absolute().top(relative(1.0)).left_0().child(picker(app, w, pick.clone(), p, cx, true)));
        }
    }
    row.into_any_element()
}

/// El selector de iconos (`EmojiGrid`): ocho por fila y «Quitar icono» si se puede.
fn icon_grid(callout: Option<String>, removable: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut grid = div().grid().grid_cols(8).gap(px(2.0));
    for (i, (emoji, ico)) in ICONS.iter().enumerate() {
        let target = callout.clone();
        let e = emoji.to_string();
        grid = grid.child(
            icon_button(ElementId::Name(format!("pg-ic-{i}").into()), *ico, BtnVariant::Ghost, BtnSize::Sm, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.page_set_icon(target.clone(), e.clone(), cx))),
        );
    }
    let mut col = div().w(px(320.0)).rounded(px(22.0)).bg(p.overlay).shadow(p.overlay_shadow()).occlude().p(px(12.0)).flex().flex_col().gap(px(8.0)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(grid);
    if removable {
        col = col.child(
            button("pg-ic-rm", "Quitar icono", BtnVariant::DangerSoft, BtnSize::Sm, Some(IconName::Xmark), None, false, false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.page_set_icon(None, String::new(), cx))),
        );
    }
    col
}

/// El selector de portada (`CoverPicker`): colores, subir (en la web) y quitar.
fn cover_picker(has: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut swatches = div().grid().grid_cols(5).gap(px(8.0));
    for c in COVERS {
        swatches = swatches.child(
            div()
                .id(ElementId::Name(format!("pg-cv-{c}").into()))
                .h(px(36.0))
                .w_full()
                .rounded(px(12.0))
                .bg(cover_bg(c))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.page_set_cover(json!({ "color": c }), cx))),
        );
    }
    let mut col = div()
        .w(px(288.0))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(eyebrow("Portada", p))
        .child(swatches)
        .child(
            button("pg-cv-up", "Subir una imagen", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Picture), None, false, false, p).on_click(cx.listener(|this, _ev, _w, cx| {
                this.pages_ui.menu = None;
                this.push_toast("Las imágenes se suben desde el panel web por ahora", Tone::Accent, cx);
            })),
        );
    if has {
        col = col.child(
            button("pg-cv-rm", "Quitar portada", BtnVariant::DangerSoft, BtnSize::Sm, Some(IconName::TrashBin), None, false, false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.page_set_cover(Value::Null, cx))),
        );
    }
    col
}

/// Las opciones del buscador abierto.
fn pick_items(app: &SchwarckApp, w: &Work, pick: &Pick, p: Palette) -> Vec<PickItem> {
    let pages_all = &app.snapshot.pages;
    match pick {
        Pick::Kinds { .. } => pages::KINDS
            .iter()
            .map(|(k, label, _, help)| PickItem {
                id: k.to_string(),
                lead: div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(kind_lead(k)).into_any_element(),
                label: label.to_string(),
                sub: help.to_string(),
                insert: String::new(),
            })
            .collect(),
        Pick::LinkText { .. } | Pick::LinkBlock { .. } => link_items(w, pages_all, p),
        Pick::Move => {
            let Some(page) = app.page_open.as_deref().and_then(|id| pages::find_page(pages_all, id)) else { return Vec::new() };
            let banned: Vec<String> = pages::family_of(page, pages_all).iter().map(|x| x.id.clone()).collect();
            let mut list: Vec<&Page> = pages_all.iter().filter(|x| !banned.contains(&x.id)).collect();
            list.sort_by(|a, b| pages::by_order(a, b));
            list.into_iter()
                .map(|x| {
                    let path = pages::ancestors(x, pages_all).iter().map(|a| page_title(a)).collect::<Vec<_>>().join(" / ");
                    PickItem {
                        id: x.id.clone(),
                        lead: icon(page_icon(x), 16.0, p.muted).into_any_element(),
                        label: page_title(x),
                        sub: if path.is_empty() { "Página principal".into() } else { path },
                        insert: String::new(),
                    }
                })
                .collect()
        }
        Pick::Customer => {
            let mut list: Vec<_> = app.snapshot.customers.iter().collect();
            list.sort_by(|a, b| schwarck_core::models::locale_cmp_es(&a.name, &b.name));
            list.into_iter()
                .map(|c| PickItem {
                    id: c.id.clone(),
                    lead: person_avatar_sized(&c.name, 24.0, p).into_any_element(),
                    label: if c.name.is_empty() { "Sin nombre".into() } else { c.name.clone() },
                    sub: if c.company.is_empty() { c.email.clone() } else { c.company.clone() },
                    insert: String::new(),
                })
                .collect()
        }
        Pick::Project => {
            let mut list: Vec<_> = w.projects.iter().collect();
            list.sort_by(|a, b| schwarck_core::models::locale_cmp_es(&a.name, &b.name));
            list.into_iter()
                .map(|pr| PickItem {
                    id: pr.id.clone(),
                    lead: icon(IconName::Briefcase, 16.0, p.muted).into_any_element(),
                    label: if pr.name.is_empty() { "Sin nombre".into() } else { pr.name.clone() },
                    sub: w.customer_of(pr).map(|c| c.name.clone()).unwrap_or_else(|| "Sin cliente".into()),
                    insert: String::new(),
                })
                .collect()
        }
    }
}

/// `KIND_LEAD`: la marca de cada tipo en el buscador (sin emojis).
fn kind_lead(kind: &str) -> &'static str {
    match kind {
        "p" => "¶",
        "h1" => "H1",
        "h2" => "H2",
        "h3" => "H3",
        "bullet" => "•",
        "number" => "1.",
        "todo" => "[ ]",
        "quote" => "“",
        "callout" => "i",
        "code" => "{ }",
        "divider" => "—",
        "image" => "Img",
        "link" => "↗",
        "subpage" => "Pág",
        "toggle" => "▸",
        "table" => "▦",
        "bookmark" => "www",
        "video" => "▶",
        "file" => "PDF",
        _ => "≡",
    }
}

fn pick_placeholder(pick: &Pick) -> &'static str {
    match pick {
        Pick::Kinds { .. } => "Buscar un tipo de bloque…",
        Pick::LinkText { .. } | Pick::LinkBlock { .. } => "Enlazar una página, tarea o documento…",
        Pick::Move => "Mover dentro de…",
        Pick::Customer => "Buscar cliente…",
        Pick::Project => "Buscar proyecto…",
    }
}

/// `PointPicker`: el buscador con su lista (`max-h-72`) y lo que va debajo (`extra`).
fn picker(app: &SchwarckApp, w: &Work, pick: Pick, p: Palette, cx: &mut Context<SchwarckApp>, local: bool) -> AnyElement {
    let q = schwarck_core::work::plain(app.pages_ui.pick_q.read(cx).value().trim());
    let items: Vec<PickItem> = pick_items(app, w, &pick, p)
        .into_iter()
        .filter(|it| q.is_empty() || schwarck_core::work::plain(&format!("{} {}", it.label, it.sub)).contains(&q))
        .collect();
    let n = items.len();
    let active = app.pages_ui.pick_active.min(n.saturating_sub(1));
    let mut list: Vec<AnyElement> = Vec::new();
    for (i, it) in items.into_iter().enumerate() {
        let on = i == active;
        let hover = p.surface_secondary;
        let id = it.id.clone();
        let insert = it.insert.clone();
        list.push(
            div()
                .id(ElementId::Name(format!("pg-pk-{i}").into()))
                .flex()
                .items_center()
                .gap(px(10.0))
                .rounded(px(12.0))
                .px(px(10.0))
                .py(px(8.0))
                .text_sm()
                .cursor_pointer()
                .when(on, |d| d.bg(p.surface_tertiary))
                .when(!on, |d| d.hover(move |s| s.bg(hover)))
                .child(div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(it.lead))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(it.label))
                        .when(!it.sub.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(it.sub))),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| this.page_pick(&id, &insert, window, cx)))
                .into_any_element(),
        );
    }
    if list.is_empty() {
        list.push(div().px(px(10.0)).py(px(16.0)).text_center().text_sm().text_color(p.muted).child("Nada coincide.").into_any_element());
    }
    let page = app.page_open.as_deref().and_then(|id| pages::find_page(&app.snapshot.pages, id));
    let extra: Option<AnyElement> = match (&pick, page) {
        (Pick::Move, Some(pg)) if !pg.parent_id.is_empty() => Some(
            button("pg-pk-root", "Sacarla a la raíz", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::ArrowUpFromLine), None, false, false, p)
                .justify_start()
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.pages_ui.menu = None;
                    this.page_edit_now(cx, |pg| pg.parent_id.clear());
                }))
                .into_any_element(),
        ),
        (Pick::Customer, Some(pg)) if !pg.customer_id.is_empty() => Some(
            button("pg-pk-noc", "Sin cliente", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Xmark), None, false, false, p)
                .justify_start()
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.pages_ui.menu = None;
                    this.page_edit_now(cx, |pg| pg.customer_id.clear());
                }))
                .into_any_element(),
        ),
        (Pick::Project, Some(pg)) if !pg.project_id.is_empty() => Some(
            button("pg-pk-nop", "Sin proyecto", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Xmark), None, false, false, p)
                .justify_start()
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.pages_ui.menu = None;
                    this.page_edit_now(cx, |pg| pg.project_id.clear());
                }))
                .into_any_element(),
        ),
        _ => None,
    };
    let focused = app.focused_input == Some(app.pages_ui.pick_q.entity_id());
    let input = Input::new(&app.pages_ui.pick_q).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element();
    let body = div()
        .w(px(352.0))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, _w, cx| match ev.keystroke.key.as_str() {
            "down" => {
                this.pages_ui.pick_active = (this.pages_ui.pick_active + 1).min(n.saturating_sub(1));
                cx.stop_propagation();
                cx.notify();
            }
            "up" => {
                this.pages_ui.pick_active = this.pages_ui.pick_active.saturating_sub(1);
                cx.stop_propagation();
                cx.notify();
            }
            "escape" => {
                this.pages_ui.menu = None;
                cx.stop_propagation();
                cx.notify();
            }
            _ => {}
        }))
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(hero_search_field(input, None, focused, p))
        .child(div().id("pg-pk-list").max_h(px(288.0)).overflow_y_scroll().flex().flex_col().gap(px(2.0)).children(list))
        .children(extra);
    let seq = app.pages_ui.seq;
    if local {
        return below_start(seq, 8.0, body.mt(px(6.0)));
    }
    match app.pages_ui.menu.as_ref() {
        Some(PageMenu::Pick(_, At::Point(at))) => at_point(seq, *at, body, 22),
        _ => body.into_any_element(),
    }
}

fn editor(app: &SchwarckApp, w: &Work, page: &Page, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let all = &app.snapshot.pages;
    let seq = app.pages_ui.seq;
    let crumbs = pages::ancestors(page, all);

    // La barra de arriba: volver, la ruta, cuándo se editó, favorita y ⋮.
    let mut nav = div().flex().min_w(px(0.0)).flex_1().items_center().gap(px(4.0)).overflow_hidden().text_sm().text_color(p.muted).child(
        div()
            .id("pg-crumb-root")
            .flex_none()
            .cursor_pointer()
            .hover(move |s| s.text_color(p.fg))
            .child("Páginas")
            .on_click(cx.listener(|this, _ev, _w, cx| this.close_page(cx))),
    );
    for c in crumbs {
        let cid = c.id.clone();
        nav = nav.child(div().flex_none().child("/")).child(
            div()
                .id(ElementId::Name(format!("pg-crumb-{}", c.id).into()))
                .flex()
                .min_w(px(0.0))
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .hover(move |s| s.text_color(p.fg))
                .when(!c.icon.is_empty(), |d| d.child(icon(page_icon(c), 13.0, p.muted)))
                .child(div().truncate().child(page_title(c)))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&cid, cx))),
        );
    }
    let fav = page.favorite;
    let star_hover = p.surface_tertiary;
    let star = div()
        .id("pg-fav")
        .size(px(32.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(star_hover))
        .child(icon(IconName::Star, 16.0, if fav { p.tone_solid(Tone::Warning) } else { p.fg }))
        .on_click(cx.listener(|this, _ev, _w, cx| this.page_edit_now(cx, |pg| pg.favorite = !pg.favorite)));
    let more_btn = icon_button("pg-more", IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_page_menu(PageMenu::More, cx)));
    let mut more = div().relative().flex_none().child(more_btn);
    if app.pages_ui.menu == Some(PageMenu::More) {
        let family = pages::family_of(page, all).len();
        let item = |id: &str, ico: IconName, label: &str, danger: bool| menu_row(format!("pg-m-{id}"), Some(ico), label, None, danger, false, p);
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(item("sub", IconName::SquareArticle, "Añadir subpágina", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("sub", cx))).into_any_element());
        rows.push(
            item("move", IconName::ArrowUpFromLine, "Mover a…", false)
                .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| this.open_pick(Pick::Move, At::Point(ev.position()), window, cx)))
                .into_any_element(),
        );
        rows.push(item("dup", IconName::Copy, "Duplicar", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("dup", cx))).into_any_element());
        rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
        rows.push(item("md", IconName::Copy, "Copiar como Markdown", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("md", cx))).into_any_element());
        rows.push(item("dl", IconName::ArrowDownToLine, "Descargar (.md)", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("download", cx))).into_any_element());
        rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
        rows.push(
            item("del", IconName::TrashBin, "Eliminar página", true)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.page_ask_delete(family, cx)))
                .into_any_element(),
        );
        more = more.child(div().absolute().top(px(36.0)).right_0().child(below_end(seq, 40.0, panel_box(224.0, rows, p))));
    }
    let bar = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon_button("pg-back", IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Sm, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_page(cx))))
        .child(nav)
        .when(app.view_w >= 640.0, |d| d.child(div().flex_none().text_xs().text_color(p.muted).child(edited_text_es(&page.updated_at))))
        .child(star)
        .child(more);

    let mut art = div().flex().min_w(px(0.0)).flex_col().child(bar);

    // La portada (`h-36 sm:h-52`) con «Cambiar portada».
    let has_cover = cover_art(&page.cover, p).is_some();
    if let Some(cover) = cover_art(&page.cover, p) {
        let open = app.pages_ui.menu == Some(PageMenu::Cover);
        let group: SharedString = "pg-cover".into();
        let mut change = div()
            .absolute()
            .right(px(12.0))
            .bottom(px(12.0))
            .when(!open, |d| d.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)))
            .child(
                button("pg-cover-change", "Cambiar portada", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Picture), None, false, false, p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_page_menu(PageMenu::Cover, cx))),
            );
        if open {
            change = change.child(div().absolute().top(px(36.0)).right_0().child(below_end(seq, 40.0, cover_picker(true, p, cx))));
        }
        art = art.child(
            div()
                .group(group)
                .relative()
                .mt(px(12.0))
                .h(px(if app.view_w >= 640.0 { 208.0 } else { 144.0 }))
                .overflow_hidden()
                .rounded(px(24.0))
                .child(cover)
                .child(change),
        );
    }

    let mut col = div().mx_auto().w_full().max_w(px(768.0)).flex().flex_col();
    let mut head = div().flex().flex_col().gap(px(4.0)).when(!has_cover, |d| d.pt(px(32.0)));
    if !page.icon.is_empty() {
        let mut ic = div().relative().w(px(72.0)).when(has_cover, |d| d.mt(px(if app.view_w >= 640.0 { -48.0 } else { -40.0 }))).child(
            div()
                .id("pg-icon")
                .size(px(72.0))
                .rounded(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(if has_cover { p.surface } else { gpui::transparent_black() })
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_tertiary))
                .child(icon(page_icon(page), 48.0, p.fg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_page_menu(PageMenu::Icon(None), cx))),
        );
        if app.pages_ui.menu == Some(PageMenu::Icon(None)) {
            ic = ic.child(div().absolute().top(px(76.0)).left_0().child(below_start(seq, 80.0, icon_grid(None, true, p, cx))));
        }
        head = head.child(ic);
    }
    if page.icon.is_empty() || !has_cover {
        let mut extras = div().flex().gap(px(4.0));
        if page.icon.is_empty() {
            let mut add_icon = div().relative().child(
                button("pg-add-icon", "Añadir icono", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Sparkles), None, false, false, p)
                    .text_color(p.muted)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_page_menu(PageMenu::Icon(None), cx))),
            );
            if app.pages_ui.menu == Some(PageMenu::Icon(None)) {
                add_icon = add_icon.child(div().absolute().top(px(36.0)).left_0().child(below_start(seq, 40.0, icon_grid(None, false, p, cx))));
            }
            extras = extras.child(add_icon);
        }
        if !has_cover {
            let mut add_cover = div().relative().child(
                button("pg-add-cover", "Añadir portada", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Picture), None, false, false, p)
                    .text_color(p.muted)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_page_menu(PageMenu::Cover, cx))),
            );
            if app.pages_ui.menu == Some(PageMenu::Cover) {
                add_cover = add_cover.child(div().absolute().top(px(36.0)).left_0().child(below_start(seq, 40.0, cover_picker(false, p, cx))));
            }
            extras = extras.child(add_cover);
        }
        head = head.child(extras);
    }
    // El título (`text-4xl font-bold leading-tight tracking-tight`).
    head = head.child(
        Input::new(&app.pages_ui.title)
            .appearance(false)
            .px(px(0.0))
            .py(px(0.0))
            .w_full()
            .h(px(45.0))
            .text_size(px(36.0))
            .line_height(px(45.0))
            .font_weight(FontWeight::BOLD)
            .text_color(p.fg),
    );
    // Cliente y proyecto (`Button size="sm" variant="tertiary"`).
    let customer = app.snapshot.customers.iter().find(|c| !page.customer_id.is_empty() && c.id == page.customer_id);
    let project = w.project(&page.project_id);
    let props = div()
        .mt(px(8.0))
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .child(
            button("pg-cust", customer.map_or("Cliente".to_string(), |c| c.name.clone()), BtnVariant::Tertiary, BtnSize::Sm, Some(IconName::Person), None, false, false, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| this.open_pick(Pick::Customer, At::Point(ev.position()), window, cx))),
        )
        .child(
            button("pg-proj", project.map_or("Proyecto".to_string(), |pr| pr.name.clone()), BtnVariant::Tertiary, BtnSize::Sm, Some(IconName::Briefcase), None, false, false, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| this.open_pick(Pick::Project, At::Point(ev.position()), window, cx))),
        );
    head = head.child(props);
    col = col.child(head).child(div().my(px(20.0)).child(separator_h(p)));

    // Los bloques. Tocar debajo del último es seguir escribiendo.
    let mut blocks = div().relative().flex().min_h(px(96.0)).flex_col();
    for i in 0..page.blocks.len() {
        blocks = blocks.child(block_row(app, w, page, i, p, cx));
    }
    blocks = blocks.child(div().id("pg-tail").h(px(24.0)).w_full().cursor_text().on_click(cx.listener(|this, _ev, window, cx| this.page_tail(window, cx))));
    col = col.child(blocks);

    // «Añadir un bloque», las subpáginas sueltas y quién la menciona.
    let linked: Vec<String> = page.blocks.iter().filter(|b| b_kind(b) == "link" && b_str(b, "target") == "page").map(|b| b_str(b, "ref").to_string()).collect();
    let loose: Vec<&Page> = pages::children_of(&page.id, all).into_iter().filter(|k| !linked.contains(&k.id)).collect();
    let back = pages::page_backlinks(&page.id, w, all);
    let mut foot = div().mt(px(12.0)).flex().flex_col().gap(px(24.0)).child(
        div().self_start().child(
            button("pg-add-block", "Añadir un bloque", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Plus), None, false, false, p)
                .text_color(p.muted)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| this.page_add_block(ev.position(), window, cx))),
        ),
    );
    if !loose.is_empty() {
        let cols = if app.view_w >= 640.0 { 2 } else { 1 };
        let cards: Vec<AnyElement> = loose.into_iter().map(|k| link_card(app, w, &json!({ "id": format!("loose-{}", k.id), "target": "page", "ref": k.id }), p, cx)).collect();
        foot = foot.child(div().flex().flex_col().gap(px(8.0)).child(eyebrow("Subpáginas", p)).child(div().grid().grid_cols(cols).gap(px(8.0)).children(cards)));
    }
    if !back.is_empty() {
        let mut chips = div().flex().flex_wrap().gap(px(6.0));
        for (i, x) in back.into_iter().enumerate() {
            chips = chips.child(match x {
                Backlink::Page(pg) => page_chip(format!("pg-back-{i}"), pg, p, cx),
                Backlink::Task(t) => task_chip(format!("pg-back-{i}"), w, t, p, cx),
            });
        }
        foot = foot.child(div().flex().flex_col().gap(px(8.0)).child(eyebrow("La mencionan", p)).child(chips));
    }
    col = col.child(foot);
    art = art.child(col);

    // Los menús en un punto: las opciones de un bloque y los buscadores.
    match app.pages_ui.menu.clone() {
        Some(PageMenu::Block(bid, at)) => {
            if let Some(i) = page.blocks.iter().position(|b| b_str(b, "id") == bid) {
                art = art.child(at_point(seq, at, block_menu(page, i, p, cx), 22));
            }
        }
        Some(PageMenu::Pick(pick, At::Point(_))) => art = art.child(picker(app, w, pick, p, cx, false)),
        _ => {}
    }
    art
}

/// `blockMenuItems`: convertir (los de texto), duplicar, subir, bajar y eliminar.
fn block_menu(page: &Page, i: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let b = &page.blocks[i];
    let kind = b_kind(b).to_string();
    let bid = b_str(b, "id").to_string();
    let mut rows: Vec<AnyElement> = Vec::new();
    if is_textual(&kind) {
        for k in pages::TEXTUAL.iter().filter(|k| **k != kind) {
            let (id, to) = (bid.clone(), *k);
            rows.push(
                menu_row(format!("pg-bm-to-{k}"), None, &format!("Convertir en {}", kind_label(k).to_lowercase()), None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.pages_ui.menu = None;
                        this.page_convert(&id, to, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
    }
    let last = page.blocks.len() - 1;
    for (key, ico, label, danger, disabled) in [
        ("dup", IconName::Copy, "Duplicar", false, false),
        ("up", IconName::ArrowUp, "Subir", false, i == 0),
        ("down", IconName::ArrowDown, "Bajar", false, i == last),
        ("delete", IconName::TrashBin, "Eliminar bloque", true, false),
    ] {
        if key == "delete" {
            rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
        }
        let id = bid.clone();
        let row = menu_row(format!("pg-bm-{key}"), Some(ico), label, None, danger, disabled, p);
        rows.push(if disabled { row.into_any_element() } else { row.on_click(cx.listener(move |this, _ev, _w, cx| this.page_block_action(&id, key, cx))).into_any_element() });
    }
    panel_box(240.0, rows, p)
}

/* ── Lo que se hace ────────────────────────────────────────────────────── */

impl SchwarckApp {
    fn page_now_ms() -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    /// Guarda las ramas abiertas del árbol.
    fn save_tree_open(&self) {
        let list: Vec<&String> = self.pages_ui.open.iter().collect();
        let _ = self.db.set_meta(OPEN_META, &serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()));
    }

    fn toggle_tree(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.pages_ui.open.remove(id) {
            self.pages_ui.open.insert(id.to_string());
        }
        self.save_tree_open();
        cx.notify();
    }

    /// `go('#/paginas/<id>')`: abre la página (y sus ramas en el árbol).
    pub fn open_page(&mut self, id: &str, cx: &mut Context<Self>) {
        self.page_flush(cx);
        if self.active_section != crate::Section::Paginas {
            self.go_section(crate::Section::Paginas, cx);
        }
        self.pages_ui.menu = None;
        self.pages_ui.active = None;
        self.page_open = Some(id.to_string());
        let ups: Vec<String> = pages::find_page(&self.snapshot.pages, id)
            .map(|pg| pages::ancestors(pg, &self.snapshot.pages).iter().map(|a| a.id.clone()).collect())
            .unwrap_or_default();
        if ups.iter().any(|a| !self.pages_ui.open.contains(a)) {
            self.pages_ui.open.extend(ups);
            self.save_tree_open();
        }
        self.reset_main_scroll();
        cx.notify();
    }

    pub fn close_page(&mut self, cx: &mut Context<Self>) {
        self.page_flush(cx);
        self.page_open = None;
        self.pages_ui.menu = None;
        self.pages_ui.active = None;
        self.reset_main_scroll();
        cx.notify();
    }

    /// `createPage`: la guarda y la abre.
    pub fn create_page_now(&mut self, scope: &PageScope, template: &str, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        let page = pages::create_page(&self.snapshot.pages, scope, template, Self::page_now_ms());
        if let Ok(saved) = self.db.save_page(page) {
            self.refresh_data();
            self.open_page(&saved.id, cx);
        }
    }

    pub fn toggle_page_menu(&mut self, menu: PageMenu, cx: &mut Context<Self>) {
        let same = self.pages_ui.menu.as_ref() == Some(&menu);
        self.close_floating_menus(cx);
        if !same {
            self.pages_ui.menu = Some(menu);
            self.pages_ui.seq = self.pages_ui.seq.wrapping_add(1);
        }
        cx.notify();
    }

    /// Abre un buscador con el campo vacío y el foco en él.
    pub fn open_pick(&mut self, pick: Pick, at: At, window: &mut Window, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        let placeholder = pick_placeholder(&pick);
        self.pages_ui.menu = Some(PageMenu::Pick(pick, at));
        self.pages_ui.seq = self.pages_ui.seq.wrapping_add(1);
        self.pages_ui.pick_active = 0;
        self.pages_ui.pick_q.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder(placeholder, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// Carga el título y suelta el bloque activo al abrir otra página.
    pub fn page_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pages_ui.loaded == self.page_open {
            return;
        }
        self.pages_ui.loaded = self.page_open.clone();
        self.pages_ui.active = None;
        let Some(page) = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).cloned() else { return };
        self.pages_ui.title_before = page.title.clone();
        self.pages_ui.title.update(cx, |s, cx| s.set_value(page.title.clone(), window, cx));
        if page.title.is_empty() {
            self.pages_ui.title.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    /// Cambia la página abierta en lo cargado y guarda a los dos segundos sin escribir.
    pub fn page_edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Page)) {
        let Some(id) = self.page_open.clone() else { return };
        let Some(pg) = self.snapshot.pages.iter_mut().find(|p| p.id == id) else { return };
        f(pg);
        self.pages_ui.dirty = true;
        self.page_touch(cx);
        cx.notify();
    }

    /// Lo mismo, guardado al momento (`changed()`).
    pub fn page_edit_now(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Page)) {
        let Some(id) = self.page_open.clone() else { return };
        let Some(pg) = self.snapshot.pages.iter_mut().find(|p| p.id == id) else { return };
        f(pg);
        self.pages_ui.dirty = true;
        self.page_flush(cx);
        cx.notify();
    }

    fn page_touch(&mut self, cx: &mut Context<Self>) {
        self.pages_ui.save_seq = self.pages_ui.save_seq.wrapping_add(1);
        let seq = self.pages_ui.save_seq;
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.pages_ui.save_seq == seq {
                    this.page_flush(cx);
                }
            });
        })
        .detach();
    }

    /// `flush`: guarda la página abierta (si cambió algo desde el último guardado).
    pub fn page_flush(&mut self, _cx: &mut Context<Self>) {
        self.page_save_pending();
    }

    /// Lo escrito y aún sin guardar va a la base (antes de volver a leerla o de salir).
    pub fn page_save_pending(&mut self) {
        if !self.pages_ui.dirty {
            return;
        }
        self.pages_ui.dirty = false;
        let Some(id) = self.page_open.clone() else { return };
        let Some(pg) = self.snapshot.pages.iter().find(|p| p.id == id).cloned() else { return };
        self.pages_ui.save_seq = self.pages_ui.save_seq.wrapping_add(1);
        if let Ok(saved) = self.db.save_page(pg)
            && let Some(slot) = self.snapshot.pages.iter_mut().find(|p| p.id == saved.id)
        {
            slot.updated_at = saved.updated_at;
            slot.created_at = saved.created_at;
        }
    }

    /// Intro en el título: al primer bloque de texto (o uno nuevo al principio).
    fn page_title_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).and_then(|pg| pg.blocks.iter().find(|b| is_textual(b_kind(b))).map(|b| b_str(b, "id").to_string()));
        let id = match first {
            Some(id) => id,
            None => {
                let b = block("p", "");
                let id = b_str(&b, "id").to_string();
                self.page_edit_now(cx, |pg| pg.blocks.insert(0, b));
                id
            }
        };
        self.page_activate(&id, Some(0), window, cx);
    }

    /// Al salir del título, los `[[enlaces]]` al título viejo pasan al nuevo.
    fn page_title_blur(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).cloned() else { return };
        let before = std::mem::replace(&mut self.pages_ui.title_before, page.title.clone());
        if !before.is_empty() && before != page.title {
            let (changed_pages, changed_tasks) = pages::rename_page_refs(&self.snapshot.pages, &self.snapshot.tasks, &before, &page.title);
            for pg in changed_pages {
                if let Some(slot) = self.snapshot.pages.iter_mut().find(|x| x.id == pg.id) {
                    slot.blocks = pg.blocks.clone();
                }
                let _ = self.db.save_page(pg);
            }
            for t in changed_tasks {
                let _ = self.db.save_task(t);
            }
        }
        self.page_flush(cx);
        cx.notify();
    }

    /// Empezar a escribir en un bloque: su texto al campo y el cursor donde toca.
    pub fn page_activate(&mut self, id: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.page_open.as_deref().and_then(|pid| pages::find_page(&self.snapshot.pages, pid)).and_then(|pg| pg.blocks.iter().find(|b| b_str(b, "id") == id)).map(|b| b_text(b).to_string()) else {
            return;
        };
        let kind = self.page_block(id).map(|b| b_kind(b).to_string()).unwrap_or_default();
        self.pages_ui.active = Some(id.to_string());
        let pos = caret.unwrap_or(text.len()).min(text.len());
        let placeholder = kind_placeholder(&kind).to_string();
        let code = kind == "code";
        self.pages_ui.block.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.set_placeholder(placeholder, window, cx);
            s.set_submit_on_enter(!code, cx);
            s.set_selected_range(pos..pos, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    fn page_block(&self, id: &str) -> Option<&Value> {
        self.page_open.as_deref().and_then(|pid| pages::find_page(&self.snapshot.pages, pid)).and_then(|pg| pg.blocks.iter().find(|b| b_str(b, "id") == id))
    }

    fn page_block_edit(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut Value)) {
        let id = id.to_string();
        self.page_edit_now(cx, |pg| {
            if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == id) {
                f(b);
            }
        });
    }

    /// `onInput`: el texto del bloque, «/» abre los tipos, los atajos convierten y «[[» enlaza.
    fn page_block_input(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.pages_ui.active.clone() else { return };
        let Some(kind) = self.page_block(&id).map(|b| b_kind(b).to_string()) else { return };
        let prev = self.page_block(&id).map(|b| b_text(b).to_string()).unwrap_or_default();
        let t = text.clone();
        let id2 = id.clone();
        self.page_edit(cx, |pg| {
            if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == id2) {
                b["text"] = json!(t);
            }
        });
        if text == "/" {
            self.open_pick(Pick::Kinds { block: id, slash: true }, At::Block, window, cx);
            self.pages_ui.block.update(cx, |s, cx| s.focus(window, cx));
            return;
        }
        if (kind == "p" || (text.starts_with('#') && matches!(kind.as_str(), "h1" | "h2" | "h3")))
            && let Some((to, eat)) = pages::shortcut(&text)
        {
            let rest = text[eat..].to_string();
            let id3 = id.clone();
            self.page_edit(cx, |pg| {
                if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == id3) {
                    b["text"] = json!(rest);
                }
            });
            self.page_convert(&id, to, window, cx);
            return;
        }
        // «[[» recién escrito: el buscador de enlaces.
        if text.len() == prev.len() + 1 {
            let caret = self.pages_ui.block.read(cx).selected_range().end;
            if caret >= 2 && text.get(caret - 2..caret) == Some("[[") {
                self.open_pick(Pick::LinkText { block: id, caret }, At::Block, window, cx);
            }
        }
    }

    /// `convert`: el bloque cambia de tipo (algunos crean algo más: separador, subpágina…).
    pub fn page_convert(&mut self, id: &str, kind: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id_s = id.to_string();
        match kind {
            "divider" => {
                let next = block("p", "");
                let next_id = b_str(&next, "id").to_string();
                self.page_edit_now(cx, |pg| {
                    if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id_s) {
                        pg.blocks[i]["kind"] = json!("divider");
                        pg.blocks[i]["text"] = json!("");
                        pg.blocks.insert(i + 1, next);
                    }
                });
                self.page_activate(&next_id, Some(0), window, cx);
            }
            "image" => {
                self.page_block_edit(id, cx, |b| {
                    b["kind"] = json!("image");
                    b["text"] = json!("");
                });
                self.pages_ui.active = None;
                self.push_toast("Las imágenes se suben desde el panel web por ahora", Tone::Accent, cx);
            }
            "file" => {
                self.push_toast("Los PDF se adjuntan desde el panel web por ahora", Tone::Accent, cx);
            }
            "link" => self.open_pick(Pick::LinkBlock { block: id_s }, At::Block, window, cx),
            "table" | "bookmark" | "video" | "toc" => {
                let next = block("p", "");
                let next_id = b_str(&next, "id").to_string();
                let to = kind.to_string();
                self.page_edit_now(cx, |pg| {
                    if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id_s) {
                        let b = &mut pg.blocks[i];
                        b["kind"] = json!(to);
                        b["text"] = json!("");
                        match to.as_str() {
                            "table" => {
                                b["rows"] = json!([["", "", ""], ["", "", ""], ["", "", ""]]);
                                b["header"] = json!(true);
                            }
                            "toc" => {}
                            _ => b["url"] = json!(""),
                        }
                        pg.blocks.insert(i + 1, next);
                    }
                });
                self.pages_ui.active = None;
                if kind == "toc" {
                    self.page_activate(&next_id, Some(0), window, cx);
                }
            }
            "subpage" => {
                let Some(page_id) = self.page_open.clone() else { return };
                let child = pages::create_page(&self.snapshot.pages, &PageScope { parent_id: page_id, ..Default::default() }, "blank", Self::page_now_ms());
                let child_id = child.id.clone();
                let _ = self.db.save_page(child);
                let cid = child_id.clone();
                self.page_edit_now(cx, |pg| {
                    if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == id_s) {
                        b["kind"] = json!("link");
                        b["target"] = json!("page");
                        b["ref"] = json!(cid);
                        b["text"] = json!("");
                    }
                });
                self.refresh_data();
                self.open_page(&child_id, cx);
            }
            _ => {
                let to = kind.to_string();
                let caret = if self.pages_ui.active.as_deref() == Some(id) { Some(self.pages_ui.block.read(cx).selected_range().end) } else { None };
                self.page_block_edit(id, cx, |b| {
                    if to == "toggle" {
                        b["open"] = json!(true);
                        if b.get("body").is_none() {
                            b["body"] = json!("");
                        }
                    }
                    if to == "callout" && b_str(b, "emoji").is_empty() {
                        b["emoji"] = json!(pages::EMOJI_CALLOUT);
                    }
                    b["kind"] = json!(to);
                });
                let len = self.page_block(id).map(|b| b_text(b).len()).unwrap_or(0);
                self.page_activate(id, Some(caret.unwrap_or(len).min(len)), window, cx);
            }
        }
    }

    /// El bloque activo: su página, su posición, su tipo, el texto del campo y lo elegido.
    fn page_active_state(&self, cx: &gpui::App) -> Option<(Page, usize, String, String, usize, usize)> {
        let id = self.pages_ui.active.clone()?;
        let page = self.page_open.as_deref().and_then(|pid| pages::find_page(&self.snapshot.pages, pid)).cloned()?;
        let i = page.blocks.iter().position(|b| b_str(b, "id") == id)?;
        let kind = b_kind(&page.blocks[i]).to_string();
        let st = self.pages_ui.block.read(cx);
        let value = st.value().to_string();
        let sel = st.selected_range();
        let (s, e) = (sel.start.min(value.len()), sel.end.min(value.len()));
        Some((page, i, kind, value, s, e))
    }

    /// Ctrl+B y Ctrl+I: `**negrita**` y `*cursiva*` alrededor de lo elegido (o de «texto»).
    fn page_block_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let m = ev.keystroke.modifiers;
        if !((m.control || m.platform) && (key == "b" || key == "i")) {
            return;
        }
        let Some((_, _, _, value, s, e)) = self.page_active_state(cx) else { return };
        cx.stop_propagation();
        let mark = if key == "b" { "**" } else { "*" };
        let inner = if s < e { value[s..e].to_string() } else { "texto".to_string() };
        let next = format!("{}{mark}{inner}{mark}{}", &value[..s], &value[e..]);
        let start = s + mark.len();
        self.pages_ui.block.update(cx, |st, cx| {
            st.set_value(next.clone(), window, cx);
            st.set_selected_range(start..start + inner.len(), cx);
        });
        self.page_block_input(next, window, cx);
    }

    /// Tab en un bloque de código: dos espacios.
    fn page_block_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, kind, value, s, e)) = self.page_active_state(cx) else { return };
        if kind != "code" {
            return;
        }
        cx.stop_propagation();
        let next = format!("{}  {}", &value[..s], &value[e..]);
        self.pages_ui.block.update(cx, |st, cx| {
            st.set_value(next.clone(), window, cx);
            st.set_selected_range(s + 2..s + 2, cx);
        });
        self.page_block_input(next, window, cx);
    }

    /// Intro (`PressEnter` del campo): parte el bloque. Las listas siguen; una lista vacía vuelve
    /// a texto. En código, Intro es un salto y Ctrl+Intro parte; Mayús+Intro, un salto siempre.
    fn page_block_enter(&mut self, secondary: bool, shift: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, kind, value, s, e)) = self.page_active_state(cx) else { return };
        let Some(id) = self.pages_ui.active.clone() else { return };
        if shift || (kind == "code" && !secondary) {
            return;
        }
        if is_list(&kind) && value.trim().is_empty() {
            self.page_block_edit(&id, cx, |b| b["kind"] = json!("p"));
            self.page_activate(&id, Some(0), window, cx);
            return;
        }
        let next = block(if is_list(&kind) { &kind } else { "p" }, &value[e..]);
        let next_id = b_str(&next, "id").to_string();
        let head = value[..s].to_string();
        let id2 = id.clone();
        self.page_edit_now(cx, |pg| {
            if let Some(j) = pg.blocks.iter().position(|b| b_str(b, "id") == id2) {
                pg.blocks[j]["text"] = json!(head);
                pg.blocks.insert(j + 1, next);
            }
        });
        self.page_activate(&next_id, Some(0), window, cx);
    }

    /// Retroceso al principio: un bloque que no es texto vuelve a texto; uno de texto se une al
    /// de antes (o, vacío, se va); delante de un separador, se lleva el separador.
    fn page_block_backspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, i, kind, value, s, e)) = self.page_active_state(cx) else { return };
        if s != 0 || e != 0 {
            return;
        }
        let Some(id) = self.pages_ui.active.clone() else { return };
        if kind != "p" && kind != "image" {
            cx.stop_propagation();
            self.page_block_edit(&id, cx, |b| b["kind"] = json!("p"));
            self.page_activate(&id, Some(0), window, cx);
            return;
        }
        let Some(prev) = i.checked_sub(1).map(|j| page.blocks[j].clone()) else { return };
        let prev_id = b_str(&prev, "id").to_string();
        if is_textual(b_kind(&prev)) {
            cx.stop_propagation();
            let join = b_text(&prev).len();
            let merged = format!("{}{value}", b_text(&prev));
            let (pid, cid) = (prev_id.clone(), id.clone());
            self.page_edit_now(cx, |pg| {
                if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == pid) {
                    b["text"] = json!(merged);
                }
                pg.blocks.retain(|b| b_str(b, "id") != cid);
            });
            self.page_activate(&prev_id, Some(join), window, cx);
        } else if value.is_empty() {
            cx.stop_propagation();
            let before = page.blocks[..i].iter().rev().find(|b| is_textual(b_kind(b))).map(|b| b_str(b, "id").to_string());
            let cid = id.clone();
            self.page_edit_now(cx, |pg| pg.blocks.retain(|b| b_str(b, "id") != cid));
            match before {
                Some(bid) => self.page_activate(&bid, None, window, cx),
                None => {
                    self.pages_ui.active = None;
                    cx.notify();
                }
            }
        } else if b_kind(&prev) == "divider" {
            cx.stop_propagation();
            self.page_edit_now(cx, |pg| pg.blocks.retain(|b| b_str(b, "id") != prev_id));
            self.page_activate(&id, Some(0), window, cx);
        }
    }

    /// Las flechas en la primera o la última línea pasan al bloque de texto de al lado.
    fn page_block_arrow(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, i, _, value, s, e)) = self.page_active_state(cx) else { return };
        if up {
            if value[..s].contains('\n') {
                return;
            }
            if let Some(prev) = page.blocks[..i].iter().rev().find(|b| is_textual(b_kind(b))) {
                cx.stop_propagation();
                let pid = b_str(prev, "id").to_string();
                self.page_activate(&pid, None, window, cx);
            }
        } else {
            if value[e..].contains('\n') {
                return;
            }
            if let Some(next) = page.blocks[i + 1..].iter().find(|b| is_textual(b_kind(b))) {
                cx.stop_propagation();
                let nid = b_str(next, "id").to_string();
                self.page_activate(&nid, Some(0), window, cx);
            }
        }
    }

    /// `onBlockAction`.
    fn page_block_action(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        let id = id.to_string();
        match action {
            "dup" => self.page_edit_now(cx, |pg| {
                if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id) {
                    let mut copy = pg.blocks[i].clone();
                    copy["id"] = json!(schwarck_core::editor::uid());
                    pg.blocks.insert(i + 1, copy);
                }
            }),
            "up" | "down" => self.page_edit_now(cx, |pg| {
                if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id) {
                    let j = if action == "up" { i.checked_sub(1) } else { (i + 1 < pg.blocks.len()).then_some(i + 1) };
                    if let Some(j) = j {
                        pg.blocks.swap(i, j);
                    }
                }
            }),
            "delete" => {
                if self.pages_ui.active.as_deref() == Some(id.as_str()) {
                    self.pages_ui.active = None;
                }
                self.page_edit_now(cx, |pg| {
                    pg.blocks.retain(|b| b_str(b, "id") != id);
                    if pg.blocks.is_empty() {
                        pg.blocks.push(block("p", ""));
                    }
                });
            }
            _ => {}
        }
        cx.notify();
    }

    /// Tocar debajo del último bloque: seguir escribiendo (o uno nuevo).
    fn page_tail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).and_then(|pg| pg.blocks.last()).cloned();
        match last {
            Some(b) if is_textual(b_kind(&b)) && b_text(&b).is_empty() => {
                let id = b_str(&b, "id").to_string();
                self.page_activate(&id, None, window, cx);
            }
            _ => {
                let b = block("p", "");
                let id = b_str(&b, "id").to_string();
                self.page_edit_now(cx, |pg| pg.blocks.push(b));
                self.page_activate(&id, None, window, cx);
            }
        }
    }

    /// «Añadir un bloque»: el último vacío elige su tipo; si no, uno nuevo de texto.
    fn page_add_block(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).and_then(|pg| pg.blocks.last()).cloned();
        if let Some(b) = last
            && is_textual(b_kind(&b))
            && b_text(&b).is_empty()
        {
            self.open_pick(Pick::Kinds { block: b_str(&b, "id").to_string(), slash: false }, At::Point(at), window, cx);
            return;
        }
        let b = block("p", "");
        let id = b_str(&b, "id").to_string();
        self.page_edit_now(cx, |pg| pg.blocks.push(b));
        self.page_activate(&id, None, window, cx);
    }

    /// Intro en el buscador: la primera (o la marcada) de la lista.
    fn page_pick_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(PageMenu::Pick(pick, _)) = self.pages_ui.menu.clone() else { return };
        let q = schwarck_core::work::plain(self.pages_ui.pick_q.read(cx).value().trim());
        let p = self.theme.palette();
        let chosen = {
            let w = self.work();
            let items: Vec<PickItem> = pick_items(self, &w, &pick, p)
                .into_iter()
                .filter(|it| q.is_empty() || schwarck_core::work::plain(&format!("{} {}", it.label, it.sub)).contains(&q))
                .collect();
            items.get(self.pages_ui.pick_active.min(items.len().saturating_sub(1))).map(|it| (it.id.clone(), it.insert.clone()))
        };
        if let Some((id, insert)) = chosen {
            self.page_pick(&id, &insert, window, cx);
        }
    }

    /// `onPick` de cada buscador.
    fn page_pick(&mut self, id: &str, insert: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(PageMenu::Pick(pick, _)) = self.pages_ui.menu.take() else { return };
        match pick {
            Pick::Kinds { block, slash } => {
                if slash && self.page_block(&block).is_some_and(|b| b_text(b) == "/") {
                    let bid = block.clone();
                    self.page_block_edit(&bid, cx, |b| b["text"] = json!(""));
                }
                self.page_convert(&block, id, window, cx);
            }
            Pick::LinkText { block, caret } => {
                let text = self.page_block(&block).map(|b| b_text(b).to_string()).unwrap_or_default();
                let c = caret.min(text.len());
                let start = c.saturating_sub(2);
                let next = format!("{}{insert}{}", &text[..start], &text[c..]);
                let pos = start + insert.len();
                let bid = block.clone();
                let n2 = next.clone();
                self.page_block_edit(&bid, cx, |b| b["text"] = json!(n2));
                self.page_activate(&block, Some(pos), window, cx);
            }
            Pick::LinkBlock { block } => {
                let Some((target, rid)) = id.split_once(':') else { return };
                let (target, rid) = (target.to_string(), rid.to_string());
                let next = schwarck_core::pages::block("p", "");
                let next_id = b_str(&next, "id").to_string();
                let bid = block.clone();
                self.page_edit_now(cx, |pg| {
                    if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == bid) {
                        let b = &mut pg.blocks[i];
                        b["kind"] = json!("link");
                        b["target"] = json!(target);
                        b["ref"] = json!(rid);
                        b["text"] = json!("");
                        pg.blocks.insert(i + 1, next);
                    }
                });
                self.page_activate(&next_id, Some(0), window, cx);
            }
            Pick::Move => {
                let name = pages::find_page(&self.snapshot.pages, id).map(page_title).unwrap_or_default();
                let to = id.to_string();
                self.page_edit_now(cx, |pg| pg.parent_id = to);
                self.push_toast(format!("Ahora está dentro de «{name}»"), Tone::Default, cx);
            }
            Pick::Customer => {
                let to = id.to_string();
                self.page_edit_now(cx, |pg| pg.customer_id = to);
            }
            Pick::Project => {
                let owner = self.work().project(id).map(|pr| pr.customer_id.clone()).unwrap_or_default();
                let to = id.to_string();
                self.page_edit_now(cx, |pg| {
                    pg.project_id = to;
                    if pg.customer_id.is_empty() && !owner.is_empty() {
                        pg.customer_id = owner;
                    }
                });
            }
        }
        cx.notify();
    }

    fn page_set_icon(&mut self, callout: Option<String>, emoji: String, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        match callout {
            Some(bid) => self.page_block_edit(&bid, cx, |b| b["emoji"] = json!(emoji)),
            None => self.page_edit_now(cx, |pg| pg.icon = emoji),
        }
    }

    fn page_set_cover(&mut self, cover: Value, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        self.page_edit_now(cx, |pg| pg.cover = cover);
    }

    /// ⋮ de la página.
    fn page_more(&mut self, what: &str, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        let Some(page) = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).cloned() else { return };
        match what {
            "sub" => self.create_page_now(&PageScope { parent_id: page.id.clone(), ..Default::default() }, "blank", cx),
            "dup" => {
                self.page_flush(cx);
                let copy = pages::duplicate_page(&page, Self::page_now_ms());
                if let Ok(saved) = self.db.save_page(copy) {
                    self.refresh_data();
                    self.open_page(&saved.id, cx);
                    self.push_toast("Página duplicada", Tone::Default, cx);
                }
            }
            "md" => {
                let md = {
                    let w = self.work();
                    pages::to_markdown(&page, &w, &self.snapshot.pages)
                };
                cx.write_to_clipboard(ClipboardItem::new_string(md));
                self.push_toast("Copiada como Markdown", Tone::Success, cx);
            }
            "download" => {
                let md = {
                    let w = self.work();
                    pages::to_markdown(&page, &w, &self.snapshot.pages)
                };
                let name: String = page_title(&page).chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
                let dir = schwarck_core::downloads_dir();
                let mut path = dir.join(format!("{name}.md"));
                let mut n = 1;
                while path.exists() {
                    path = dir.join(format!("{name} ({n}).md"));
                    n += 1;
                }
                match std::fs::write(&path, md) {
                    Ok(()) => self.push_toast(format!("Guardada en Descargas: {}", path.file_name().and_then(|f| f.to_str()).unwrap_or("")), Tone::Success, cx),
                    Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// «Eliminar página»: «¿Eliminar «t»?» (con sus subpáginas). No se puede deshacer.
    fn page_ask_delete(&mut self, family: usize, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        let Some(page) = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).cloned() else { return };
        let message = if family > 1 {
            format!("También se borran sus {}. No se puede deshacer.", pages::plural(family - 1, "subpágina", "subpáginas"))
        } else {
            "No se puede deshacer.".to_string()
        };
        self.request_delete(ConfirmDelete { table: "crm_pages", ids: vec![page.id.clone()], heading: format!("¿Eliminar «{}»?", page_title(&page)), message, close_editor: true }, cx);
    }

    /// Lo que hace la confirmación: borra la familia y vuelve a la madre (o a la lista).
    pub fn page_delete_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let parent = pages::find_page(&self.snapshot.pages, id).map(|p| p.parent_id.clone()).filter(|pid| pages::find_page(&self.snapshot.pages, pid).is_some());
        // Lo que quedara sin guardar de la página no debe volver a crearla.
        self.pages_ui.save_seq = self.pages_ui.save_seq.wrapping_add(1);
        self.pages_ui.dirty = false;
        let _ = self.db.remove_page_family(id);
        self.refresh_data();
        self.pages_ui.active = None;
        self.page_open = parent;
        self.reset_main_scroll();
        self.push_toast("Página eliminada", Tone::Default, cx);
    }
}

/// Las ramas abiertas guardadas (`readOpen`).
pub fn read_open(raw: Option<String>) -> BTreeSet<String> {
    raw.and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok()).map(|v| v.into_iter().collect()).unwrap_or_default()
}

/// `PagesPanel` de las fichas de cliente y proyecto: sus páginas y «Nueva».
pub fn pages_panel(app: &SchwarckApp, customer_id: &str, project_id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut list: Vec<&Page> = app
        .snapshot
        .pages
        .iter()
        .filter(|pg| if !customer_id.is_empty() { pg.customer_id == customer_id } else { pg.project_id == project_id })
        .collect();
    list.sort_by(|a, b| pages::by_updated(a, b));
    let n = list.len();
    let scope = PageScope { customer_id: customer_id.to_string(), project_id: project_id.to_string(), ..Default::default() };
    let place: &'static str = if customer_id.is_empty() { "panel-project" } else { "panel-customer" };
    let action = new_page_button(app, place, scope, true, "Nueva", BtnVariant::Secondary, p, cx).into_any_element();
    let body: AnyElement = if list.is_empty() {
        div().text_sm().text_color(p.muted).child("Todavía no hay páginas aquí.").into_any_element()
    } else {
        let hover = p.surface_secondary;
        div()
            .flex()
            .flex_col()
            .children(list.into_iter().map(|pg| {
                let id = pg.id.clone();
                div()
                    .id(ElementId::Name(format!("pp-{}", pg.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(12.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(icon(page_icon(pg), 18.0, p.muted))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(page_title(pg)))
                            .child(div().truncate().text_xs().text_color(p.muted).child(edited_text_es(&pg.updated_at))),
                    )
                    .child(icon(IconName::ChevronRight, 16.0, p.muted))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&id, cx)))
            }))
            .into_any_element()
    };
    crate::customers::panel(
        "Páginas",
        Some(if n == 0 { "Notas, briefs y actas de reunión".to_string() } else { pages::plural(n, "página", "páginas") }),
        Some(action),
        body,
        p,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emojis_map_to_icons_and_tree_state_reads() {
        assert_eq!(emoji_icon("\u{1F680}"), IconName::Rocket);
        assert_eq!(emoji_icon("\u{2699}\u{FE0F}"), IconName::Gear);
        assert_eq!(emoji_icon("\u{2699}"), IconName::Gear);
        assert_eq!(emoji_icon("\u{1F501}"), IconName::ArrowsRotateRight);
        assert_eq!(emoji_icon("raro"), IconName::FileText);
        assert_eq!(read_open(Some(r#"["a","b"]"#.into())).len(), 2);
        assert!(read_open(Some("x".into())).is_empty());
        assert_eq!(hex_color("#00b8d4"), Some(0x00b8d4));
        assert_eq!(hex_color("sky"), None);
    }
}
