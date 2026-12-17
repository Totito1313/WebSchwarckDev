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
    Anchor, AnchoredPositionMode, AnyElement, AppContext, Bounds, ClipboardItem, Context, Corners, Div, DragMoveEvent, ElementId, Entity, FontWeight, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Point, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, anchored, deferred, div, linear_color_stop, linear_gradient, point, px, relative, size,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::models::{Page, edited_text_es};
use schwarck_core::pages_io;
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

pub(crate) fn page_icon(p: &Page) -> IconName {
    if p.icon.is_empty() { IconName::FileText } else { emoji_icon(&p.icon) }
}

/// `COVERS`: el cielo y ocho colores (`coverBg`: el color y, al fondo, el mismo al 62 % hacia negro).
pub const COVERS: [&str; 9] = ["sky", "#1d2126", "#00b8d4", "#0071bc", "#1f9d46", "#8e5bd6", "#f97316", "#d9a406", "#e0352b"];

fn hex_color(c: &str) -> Option<u32> {
    u32::from_str_radix(c.trim_start_matches('#'), 16).ok().filter(|_| c.starts_with('#') && c.len() == 7)
}

pub(crate) fn cover_bg(color: &str) -> gpui::Background {
    if color == "sky" {
        return linear_gradient(160.0, linear_color_stop(color_from_hex(0xcfe9f8), 0.0), linear_color_stop(color_from_hex(0xfff6e6), 1.0));
    }
    let hex = hex_color(color).unwrap_or(0x00b8d4);
    let dark = (((hex >> 16 & 0xff) as f32 * 0.62) as u32) << 16 | (((hex >> 8 & 0xff) as f32 * 0.62) as u32) << 8 | ((hex & 0xff) as f32 * 0.62) as u32;
    linear_gradient(140.0, linear_color_stop(color_from_hex(hex), 0.0), linear_color_stop(color_from_hex(dark), 1.0))
}

/// La portada (`CoverArt`): un color, o el sitio de una imagen subida (que se ve en la web).
/// `r`: las cuatro esquinas, porque GPUI no recorta a los hijos con las de su caja.
fn cover_art(cover: &Value, r: Corners<Pixels>, p: Palette) -> Option<Div> {
    let round = |d: Div| d.rounded_tl(r.top_left).rounded_tr(r.top_right).rounded_bl(r.bottom_left).rounded_br(r.bottom_right);
    if cover.is_null() || !cover.is_object() {
        return None;
    }
    if cover.get("url").and_then(Value::as_str).is_some_and(|u| !u.is_empty()) {
        return Some(round(div()).size_full().bg(p.surface_secondary).flex().items_center().justify_center().child(icon(IconName::Picture, 24.0, p.muted)));
    }
    let color = cover.get("color").and_then(Value::as_str).unwrap_or("sky").to_string();
    Some(round(div()).size_full().bg(cover_bg(&color)))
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

/// Qué se escribe del bloque activo: su texto, el cuerpo de un desplegable, una celda o un campo estructurado.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Field {
    Text,
    Body,
    Cell(usize, usize),
    /// El título de un enlace web.
    Title,
    /// El título de un bloque estructurado (`numbers`, `gallery`, `goals`, etc.).
    BlockTitle,
    /// Una propiedad de un elemento dentro de un bloque estructurado (`items[idx][prop]`).
    Item(usize, &'static str),
}

/// Lo que se hace con una tabla.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TableAction {
    AddRow,
    AddCol,
    ToggleHeader,
    RemoveRow(usize),
    RemoveCol(usize),
}

/// Los campos de la pantalla y el bloque que se está escribiendo.
pub struct PagesUi {
    pub search: Entity<InputState>,
    pub title: Entity<InputState>,
    pub block: Entity<TextareaState>,
    pub pick_q: Entity<InputState>,
    pub pick_active: usize,
    pub active: Option<String>,
    pub field: Field,
    /// La dirección que se pega en un enlace web o un vídeo, y de qué bloque.
    pub url_in: Entity<InputState>,
    pub url_for: Option<String>,
    /// El bloque que se arrastra y dónde caería.
    pub drag: Option<String>,
    pub drop_at: Option<usize>,
    /// Dónde van las páginas que se importan.
    pub import_scope: PageScope,
    /// El título al que lleva el índice (se busca al pintar su fila).
    pub scroll_to: Option<String>,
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
        let url_in = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&url_in, window, |this, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.page_url_submit(window, cx),
            _ => cx.notify(),
        })
        .detach();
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
            field: Field::Text,
            url_in,
            url_for: None,
            drag: None,
            drop_at: None,
            import_scope: PageScope::default(),
            scroll_to: None,
            loaded: None,
            title_before: String::new(),
            open,
            menu: None,
            save_seq: 0,
            dirty: false,
            seq: 0,
        }
    }

    pub fn inputs(&self) -> [&Entity<InputState>; 4] {
        [&self.search, &self.title, &self.pick_q, &self.url_in]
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
        .gap_token(Space::Xs)
        .rounded_token(Radius::Sm)
        .bg(p.surface_tertiary)
        .px(px(6.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .ripple(ripple_color(p), 8.0)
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
                    row = row.child(div().rounded_token(Radius::Sm).bg(p.surface_tertiary).px_token(Space::Xs).font_family("Consolas").text_size(px(13.0)).child(t.to_string()))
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
pub(crate) fn menu_row(id: String, ico: Option<IconName>, label: &str, desc: Option<&str>, danger: bool, disabled: bool, p: Palette) -> Stateful<Div> {
    if disabled {
        // Sin el realce de `dropdown_item`: GPUI no deja poner dos estilos de «hover» al mismo elemento.
        let mut text = div().flex_1().min_w(px(0.0)).flex().flex_col().child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.to_string()));
        if let Some(d) = desc {
            text = text.child(div().text_xs().text_color(p.muted).child(d.to_string()));
        }
        return div()
            .id(ElementId::Name(id.into()))
            .w_full()
            .min_h(px(36.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded_token(Radius::Card)
            .flex()
            .items_center()
            .gap_token(Space::M)
            .opacity(0.5)
            .cursor_default()
            .children(ico.map(|i| div().flex_none().child(icon(i, 16.0, p.muted))))
            .child(text);
    }
    dropdown_item(ElementId::Name(id.into()), ico, label.to_string(), desc.map(|d| SharedString::from(d.to_string())), None, danger, p)
}

pub(crate) fn panel_box(width: f32, rows: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .w(px(width))
        .rounded_token(Radius::Panel)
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
pub(crate) fn at_point(seq: u64, at: Point<Pixels>, body: Div, priority: usize) -> AnyElement {
    deferred(anchored().position(point(at.x, at.y + px(4.0))).child(animate_popover_enter(ElementId::Name(format!("pg-pt-{seq}").into()), body)))
        .with_priority(priority)
        .into_any_element()
}

/// Un menú debajo de su botón, pegado a su borde derecho (`bottom end`; se voltea si no cabe).
pub(crate) fn below_end(seq: u64, span: f32, body: Div) -> AnyElement {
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
pub(crate) fn below_start(seq: u64, span: f32, body: Div) -> AnyElement {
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
fn new_page_button(app: &SchwarckApp, place: &'static str, scope: PageScope, small: bool, label: &str, variant: BtnVariant, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut items: Vec<MenuItem> = TEMPLATES.into_iter().map(|(key, name, emoji, note)| MenuItem::new(key, name).icon(emoji_icon(emoji)).description(note)).collect();
    items.push(MenuItem::new("import", "Importar archivos…").icon(IconName::FileArrowUp).description("Markdown, texto o HTML (Notion, Google Docs…)").divider_before(true));
    let blank = scope.clone();
    crate::shared::split_menu(
        app,
        format!("pg-new-{place}"),
        IconName::Plus,
        label.to_string(),
        variant,
        if small { ControlSize::Sm } else { ControlSize::Md },
        items,
        288.0,
        move |this, _w, cx| this.create_page_now(&blank, "blank", cx),
        move |this, k, _w, cx| match TEMPLATES.iter().find(|t| t.0 == k) {
            Some(t) => this.create_page_now(&scope, t.0, cx),
            None => this.import_pages(scope.clone(), cx),
        },
        p,
        cx,
    )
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
            .rounded_token(Radius::Sm)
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
        .rounded_token(Radius::Control)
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
                .gap_token(Space::S)
                .py(px(6.0))
                .text_sm()
                .cursor_pointer()
                .when(on, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.fg))
                .when(!on, |d| d.text_color(p.muted).hover(move |s| s.text_color(p.fg)))
                .child(icon(page_icon(pg), 14.0, p.muted))
                .child(div().truncate().child(page_title(pg)))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&id_open, cx))).pressable(None, 0.0, p),
        )
        .child(
            div()
                .id(ElementId::Name(format!("pg-ta-{}", pg.id).into()))
                .size(px(24.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_token(Radius::Sm)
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
    let mut nav = div().flex().flex_col().gap_token(Space::M);
    let all = &app.snapshot.pages;
    if !q.is_empty() {
        let found = pages::search(all, &q);
        if found.is_empty() {
            nav = nav.child(div().px_token(Space::S).text_sm().text_color(p.muted).child("Ninguna página coincide."));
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
            nav = nav.child(div().child(div().px_token(Space::S).pb_token(Space::Xs).child(eyebrow("Favoritas", p))).child(div().flex().flex_col().children(rows)));
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        for pg in pages::roots(all) {
            rows.extend(tree_row(app, pg, 0, &mut Vec::new(), current, p, cx));
        }
        nav = nav.child(div().child(div().px_token(Space::S).pb_token(Space::Xs).child(eyebrow("Todas", p))).child(div().flex().flex_col().children(rows)));
    }
    div().flex().flex_col().gap_token(Space::M).child(crate::shared::search_in(app, &app.pages_ui.search, "pg-q-clr", SearchWidth::Full, p, cx)).child(nav)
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
        .rounded_token(Radius::Panel)
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .cursor_pointer()
        .child(div().h(px(64.0)).rounded_t(Radius::Panel.px()).bg(p.surface_secondary).children(cover_art(&pg.cover, Corners { top_left: Radius::Panel.px(), top_right: Radius::Panel.px(), ..Default::default() }, p)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_token(Space::Xs)
                .px_token(Space::L)
                .pb_token(Space::L)
                .child(div().mt(px(-20.0)).size(px(40.0)).rounded_token(Radius::Control).bg(p.surface).flex().items_center().justify_center().child(icon(page_icon(pg), 24.0, p.fg)))
                .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(page_title(pg)))
                .child(div().line_clamp(2).text_xs().text_color(p.muted).child(parts.join(" · "))),
        )
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_page(&id, cx))).pressable(None, 24.0, p)
        .into_any_element()
}

fn overview(app: &SchwarckApp, w: &Work, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let cols = if app.view_w >= 1280.0 { 3 } else if app.view_w >= 640.0 { 2 } else { 1 };
    let mut templates = div().flex().gap_token(Space::M).pb_token(Space::Xs);
    for (key, name, emoji, note) in TEMPLATES {
        templates = templates.child(
            div()
                .id(ElementId::Name(format!("pg-ov-{key}").into()))
                .w(px(192.0))
                .flex_none()
                .flex()
                .flex_col()
                .gap_token(Space::Xs)
                .rounded_token(Radius::Panel)
                .bg(p.surface)
                .shadow(p.surface_shadow())
                .p_token(Space::L)
                .cursor_pointer()
                .child(icon(emoji_icon(emoji), 24.0, p.fg))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name))
                .child(div().line_clamp(2).text_xs().text_color(p.muted).child(note))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.create_page_now(&PageScope::default(), key, cx))).pressable(None, 24.0, p),
        );
    }
    let hover = p.surface_secondary;
    templates = templates.child(
        div()
            .id("pg-ov-import")
            .w(px(192.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_token(Space::Xs)
            .rounded_token(Radius::Panel)
            .border_2()
            .border_dashed()
            .border_color(p.border)
            .p_token(Space::L)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(icon(IconName::FileArrowUp, 28.0, p.muted))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Importar"))
            .child(div().line_clamp(2).text_xs().text_color(p.muted).child("Markdown, texto o HTML: de Notion, Google Docs u Obsidian."))
            .on_click(cx.listener(|this, _ev, _w, cx| this.import_pages(PageScope::default(), cx))),
    );
    let mut out = div().flex().min_w(px(0.0)).flex_col().gap_token(Space::Xxl).child(
        div()
            .flex()
            .flex_col()
            .gap_token(Space::M)
            .child(
                div()
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Empieza desde una plantilla"))
                    .child(muted_text("Todo se puede cambiar después.", p)),
            )
            .child(ScrollArea::horizontal("pg-ov-scroll", p.bg).child(templates)),
    );
    let all = &app.snapshot.pages;
    let favs = pages::favorites(all);
    if !favs.is_empty() {
        let cards: Vec<AnyElement> = favs.into_iter().map(|pg| page_card(app, w, pg, p, cx)).collect();
        out = out.child(
            div()
                .flex()
                .flex_col()
                .gap_token(Space::M)
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Favoritas"))
                .child(div().grid().grid_cols(cols).gap_token(Space::M).children(cards)),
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
        div().grid().grid_cols(cols).gap_token(Space::M).children(cards).into_any_element()
    };
    out.child(div().flex().flex_col().gap_token(Space::M).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Recientes")).child(body))
}

/* ── La sección (`Paginas`) ────────────────────────────────────────────── */

pub fn render_pages(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let w = app.work();
    let id = app.page_open.clone();
    let lg = app.view_w >= 1024.0;
    let count = app.snapshot.pages.len();
    let mut screen = div().w_full().flex().flex_col().gap_token(Space::Xl);
    if id.is_none() {
        screen = screen.child(
            PageHeader::new("Páginas", p)
                .eyebrow("Trabajo")
                .description("Notas, guías, briefs y actas. Enlázalas desde cualquier tarea o página escribiendo [[su título]]; dentro, la clave de una tarea o el número de un documento se convierten en enlaces.")
                .action(new_page_button(app, "header", PageScope::default(), false, "Nueva página", BtnVariant::Primary, p, cx)),
        );
    }
    let mut aside = div().flex().flex_col().gap_token(Space::M);
    if id.is_some() {
        aside = aside.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::S)
                .px_token(Space::Xs)
                .child(
                    div()
                        .id("pg-home")
                        .flex()
                        .items_center()
                        .gap_token(Space::S)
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
    if count > 0 {
        aside = aside.child(tree(app, id.as_deref(), p, cx));
    }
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
    // Sin ninguna página no hay árbol que enseñar: la portada usa todo el ancho.
    let grid = if count == 0 && id.is_none() {
        div().w_full().child(main)
    } else if lg {
        div().w_full().flex().items_start().gap_token(Space::Xl).child(aside.w(px(260.0)).flex_none()).child(div().flex_1().min_w(px(0.0)).child(main))
    } else if id.is_some() {
        div().w_full().child(main)
    } else {
        div().w_full().flex().flex_col().gap_token(Space::Xl).child(aside).child(main)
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
    if app.pages_ui.active.as_deref() == Some(id.as_str()) && app.pages_ui.field == Field::Text {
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
                .capture_action(cx.listener(|this, _a: &gpui_component::input::Backspace, window, cx| this.page_block_backspace(window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::MoveUp, window, cx| this.page_block_arrow(true, window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::MoveDown, window, cx| this.page_block_arrow(false, window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::IndentInline, window, cx| this.page_block_tab(window, cx)))
                .capture_action(cx.listener(|this, _a: &gpui_component::input::Paste, window, cx| this.page_block_paste(window, cx)))
                .child(area),
        );
    }
    let text = b_text(b);
    let bid = id.clone();
    let body: AnyElement = if text.is_empty() {
        let ph = if kind == "p" { String::new() } else { kind_placeholder(&kind).to_string() };
        div().min_h(px(line)).text_color(p.muted.opacity(0.7)).font_weight(weight).child(ph).into_any_element()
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
            .gap_token(Space::S)
            .rounded_token(Radius::Card)
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px_token(Space::M)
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
                .gap_token(Space::M)
                .rounded_token(Radius::Card)
                .bg(p.surface_secondary)
                .px_token(Space::M)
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
                .gap_token(Space::S)
                .rounded_token(Radius::Card)
                .bg(p.surface_secondary)
                .px_token(Space::M)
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
                .gap_token(Space::S)
                .rounded_token(Radius::Card)
                .bg(p.surface_secondary)
                .px_token(Space::M)
                .py(px(10.0))
                .text_sm()
                .child(doc_chip(key, d, p, cx))
                .child(div().text_xs().text_color(p.muted).child(who))
                .into_any_element()
        }
    }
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
                icon_button(ElementId::Name(format!("pg-co-{id}").into()), emoji_icon(if emoji.is_empty() { pages::EMOJI_CALLOUT } else { emoji }), BtnVariant::Ghost, BtnSize::Sm, p).tip("Cambiar el emoji", p)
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
                .gap_token(Space::S)
                .rounded_token(Radius::Card)
                .bg(p.surface_secondary)
                .px_token(Space::M)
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
        "code" => div().flex().min_w(px(0.0)).flex_1().rounded_token(Radius::Card).bg(p.surface_secondary).px(px(14.0)).py_token(Space::M).child(text_block(app, w, b, p, cx)).into_any_element(),
        "toggle" => {
            let open = b.get("open").and_then(Value::as_bool).unwrap_or(false);
            let bid = id.clone();
            let mut col = div().flex().min_w(px(0.0)).flex_1().flex_col().child(
                div()
                    .flex()
                    .items_start()
                    .gap_token(Space::Xs)
                    .child(
                        div()
                            .id(ElementId::Name(format!("pg-tg-{id}").into()))
                            .mt(px(2.0))
                            .size(px(24.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_token(Radius::Sm)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_tertiary))
                            .child(icon(if open { IconName::ChevronDown } else { IconName::ChevronRight }, 16.0, p.muted))
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.page_block_edit(&bid, cx, |b| b["open"] = json!(!b.get("open").and_then(Value::as_bool).unwrap_or(false))))),
                    )
                    .child(text_block(app, w, b, p, cx)),
            );
            if open {
                // `ms-3 border-s-2 border-border ps-4 pt-1` con el cuerpo, que se escribe en el sitio.
                let body = b_str(b, "body");
                let editing = app.pages_ui.active.as_deref() == Some(id.as_str()) && app.pages_ui.field == Field::Body;
                let inner: AnyElement = if editing {
                    field_editor(app, TEXT_SIZE, 24.375, p).into_any_element()
                } else {
                    let bid = id.clone();
                    let shown: AnyElement = if body.is_empty() {
                        div().text_color(p.muted.opacity(0.7)).child("Lo que se ve al abrirlo…").into_any_element()
                    } else {
                        inline(&format!("pg-tb-{id}"), body, w, &app.snapshot.pages, p, cx).into_any_element()
                    };
                    div()
                        .id(ElementId::Name(format!("pg-tbody-{id}").into()))
                        .min_h(px(24.0))
                        .cursor_text()
                        .child(shown)
                        .on_click(cx.listener(move |this, _ev, window, cx| this.page_activate_field(&bid, Field::Body, None, window, cx)))
                        .into_any_element()
                };
                col = col.child(
                    div().ml(px(12.0)).border_l_2().border_color(p.border).pl(px(16.0)).pt_token(Space::Xs).text_size(px(TEXT_SIZE)).line_height(px(24.375)).text_color(p.fg).child(inner),
                );
            }
            col.into_any_element()
        }
        k if is_textual(k) => text_block(app, w, b, p, cx).into_any_element(),
        "divider" => div().flex_1().my(px(12.0)).child(separator_h(p)).into_any_element(),
        "image" => {
            let url = b_str(b, "url").to_string();
            let fig: AnyElement = if url.is_empty() {
                div()
                    .id(ElementId::Name(format!("pg-img-up-{id}").into()))
                    .h(px(128.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_token(Space::S)
                    .rounded_token(Radius::Card)
                    .border_1()
                    .border_dashed()
                    .border_color(p.border)
                    .text_sm()
                    .text_color(p.muted)
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .child(icon(IconName::Picture, 16.0, p.muted))
                    .child("Subir una imagen")
                    .on_click(cx.listener({
                        let bid = id.clone();
                        move |this, _ev, window, cx| this.page_upload(bid.clone(), "image", window, cx)
                    }))
                    .into_any_element()
            } else if let Some(local) = app.local_copy_of(&url) {
                let open = url.clone();
                div()
                    .id(ElementId::Name(format!("pg-img-{id}").into()))
                    .max_h(px(420.0))
                    .rounded_token(Radius::Card)
                    .overflow_hidden()
                    .cursor_pointer()
                    .child(gpui::StyledImage::object_fit(gpui::img(local), gpui::ObjectFit::Contain).w_full().max_h(px(420.0)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_stored_uri(&open, cx)))
                    .into_any_element()
            } else {
                let href = pages_abs(&url);
                let stored = url.starts_with(schwarck_core::storage::STORAGE_SCHEME);
                div()
                    .id(ElementId::Name(format!("pg-img-{id}").into()))
                    .h(px(160.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_token(Space::S)
                    .rounded_token(Radius::Card)
                    .bg(p.surface_secondary)
                    .text_sm()
                    .text_color(p.muted)
                    .cursor_pointer()
                    .child(icon(IconName::Picture, 24.0, p.muted))
                    .child("Abrir la imagen")
                    .on_click(cx.listener(move |this, _ev, _w, cx| if stored { this.open_stored_uri(&href, cx) } else { cx.open_url(&href) })).pressable(None, 16.0, p)
                    .into_any_element()
            };
            div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(6.0)).child(fig).child(text_block(app, w, b, p, cx)).into_any_element()
        }
        "link" => div().min_w(px(0.0)).flex_1().child(link_card(app, w, b, p, cx)).into_any_element(),
        "bookmark" => {
            let url = b_str(b, "url").to_string();
            match pages_io::safe_http_href(&url) {
                None => url_form(app, &id, "Pega un enlace: https://…", p, cx),
                Some(href) => {
                    let open = href.clone();
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .items_center()
                        .gap_token(Space::M)
                        .rounded_token(Radius::Card)
                        .border_1()
                        .border_color(p.border)
                        .px_token(Space::M)
                        .py(px(10.0))
                        .child(div().size(px(36.0)).flex_none().rounded_token(Radius::Control).bg(p.surface_secondary).flex().items_center().justify_center().child(icon(IconName::Globe, 16.0, p.muted)))
                        .child({
                            let editing = app.pages_ui.active.as_deref() == Some(id.as_str()) && app.pages_ui.field == Field::Title;
                            let title: AnyElement = if editing {
                                field_editor_w(app, 14.0, 20.0, FontWeight::SEMIBOLD, p).into_any_element()
                            } else {
                                let bid = id.clone();
                                let t = b_text(b);
                                let (shown, color) = if t.is_empty() { (pages_io::host_of(&href), p.muted.opacity(0.7)) } else { (t.to_string(), p.fg) };
                                div()
                                    .id(ElementId::Name(format!("pg-bm-t-{id}").into()))
                                    .min_h(px(20.0))
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color)
                                    .cursor_text()
                                    .child(shown)
                                    .on_click(cx.listener(move |this, _ev, window, cx| this.page_activate_field(&bid, Field::Title, None, window, cx)))
                                    .into_any_element()
                            };
                            let link = href.clone();
                            div().flex().min_w(px(0.0)).flex_1().flex_col().child(title).child(
                                div()
                                    .id(ElementId::Name(format!("pg-bm-a-{id}").into()))
                                    .truncate()
                                    .text_xs()
                                    .text_color(p.muted)
                                    .cursor_pointer()
                                    .hover(|s| s.underline())
                                    .child(href.clone())
                                    .on_click(move |_ev, _w, cx| cx.open_url(&link)),
                            )
                        })
                        .child(
                            icon_button(ElementId::Name(format!("pg-bm-open-{id}").into()), IconName::ArrowUpRightFromSquare, BtnVariant::Ghost, BtnSize::Sm, p).tip("Abrir", p)
                                .on_click(move |_ev, _w, cx| cx.open_url(&open)),
                        )
                        .into_any_element()
                }
            }
        }
        "video" => {
            let url = b_str(b, "url").to_string();
            if pages_io::embed_url(&url).is_none() {
                url_form(app, &id, "Pega el enlace de YouTube, Vimeo o Loom", p, cx)
            } else {
                let site = pages_io::video_site(&url);
                let open = url.clone();
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(ElementId::Name(format!("pg-vid-{id}").into()))
                            .w_full()
                            .aspect_ratio(16.0 / 9.0)
                            .rounded_token(Radius::Card)
                            .bg(gpui::black())
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .child(div().size(px(56.0)).rounded_full().bg(gpui::white().opacity(0.14)).flex().items_center().justify_center().child(icon(IconName::Play, 24.0, gpui::white())))
                            .child(div().text_sm().text_color(gpui::white().opacity(0.8)).child(format!("Ver en {site}")))
                            .on_click(move |_ev, _w, cx| cx.open_url(&open)).pressable(None, 16.0, p),
                    )
                    .child(text_block(app, w, b, p, cx))
                    .into_any_element()
            }
        }
        "file" => {
            let url = b_str(b, "url").to_string();
            if url.is_empty() {
                div()
                    .id(ElementId::Name(format!("pg-file-up-{id}").into()))
                    .h(px(80.0))
                    .min_w(px(0.0))
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_token(Space::S)
                    .rounded_token(Radius::Card)
                    .border_1()
                    .border_dashed()
                    .border_color(p.border)
                    .text_sm()
                    .text_color(p.muted)
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .child(icon(IconName::Paperclip, 16.0, p.muted))
                    .child("Subir un PDF")
                    .on_click(cx.listener({
                        let bid = id.clone();
                        move |this, _ev, window, cx| this.page_upload(bid.clone(), "file", window, cx)
                    }))
                    .into_any_element()
            } else {
                let href = pages_abs(&url);
                let size_n = b.get("size").and_then(Value::as_f64).unwrap_or(0.0);
                let sub = ["PDF".to_string(), pages_io::size_text(size_n)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                let name = if b_text(b).is_empty() { "Documento.pdf".to_string() } else { b_text(b).to_string() };
                let hover = p.surface_secondary;
                div()
                    .id(ElementId::Name(format!("pg-file-{id}").into()))
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .items_center()
                    .gap_token(Space::M)
                    .rounded_token(Radius::Card)
                    .border_1()
                    .border_color(p.border)
                    .px_token(Space::M)
                    .py(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .size(px(36.0))
                            .flex_none()
                            .rounded_token(Radius::Control)
                            .bg(p.tone_solid(Tone::Danger).opacity(0.1))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::FileText, 16.0, p.tone_solid(Tone::Danger))),
                    )
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name))
                            .child(div().text_xs().text_color(p.muted).child(sub)),
                    )
                    .child(icon(IconName::ArrowUpRightFromSquare, 16.0, p.muted))
                    .on_click(cx.listener(move |this, _ev, _w, cx| if href.contains(schwarck_core::storage::STORAGE_SCHEME) { this.open_stored_uri(&url, cx) } else { cx.open_url(&href) }))
                    .into_any_element()
            }
        }
        "table" => table_block(app, w, b, p, cx),
        k if pages::is_rich(k) => rich_block(app, b, p, cx),
        "toc" => {
            let heads: Vec<(String, String, String)> = page
                .blocks
                .iter()
                .filter(|x| matches!(b_kind(x), "h1" | "h2" | "h3") && !b_text(x).trim().is_empty())
                .map(|x| (b_str(x, "id").to_string(), b_kind(x).to_string(), b_text(x).to_string()))
                .collect();
            if heads.is_empty() {
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .rounded_token(Radius::Card)
                    .bg(p.surface_secondary)
                    .px_token(Space::M)
                    .py(px(10.0))
                    .text_sm()
                    .text_color(p.muted)
                    .child("Añade títulos a la página y aquí saldrá su índice.")
                    .into_any_element()
            } else {
                let mut nav = div().min_w(px(0.0)).flex_1().flex().flex_col().rounded_token(Radius::Card).bg(p.surface_secondary).px_token(Space::S).py_token(Space::S);
                for (hid, k, t) in heads {
                    let hover = p.surface_tertiary;
                    nav = nav.child(
                        div()
                            .id(ElementId::Name(format!("pg-toc-{id}-{hid}").into()))
                            .truncate()
                            .rounded_token(Radius::Sm)
                            .px_token(Space::S)
                            .py_token(Space::Xs)
                            .text_sm()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .when(k == "h1", |d| d.font_weight(FontWeight::SEMIBOLD).text_color(p.fg))
                            .when(k == "h2", |d| d.pl(px(20.0)).text_color(p.fg))
                            .when(k == "h3", |d| d.pl(px(32.0)).text_color(p.muted))
                            .child(t)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.pages_ui.scroll_to = Some(hid.clone());
                                cx.notify();
                            })),
                    );
                }
                nav.into_any_element()
            }
        }
        _ => div().flex_1().into_any_element(),
    };

    // El asa: tocarla abre las opciones del bloque; arrastrarla lo cambia de sitio.
    let bid = id.clone();
    let label = {
        let t = b_text(b).trim();
        if t.is_empty() { kind_label(&kind).to_string() } else { t.chars().take(60).collect() }
    };
    let dragged = DraggedBlock { id: id.clone(), label };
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
        .rounded_token(Radius::Sm)
        .cursor_grab()
        .opacity(0.0)
        .group_hover(group.clone(), |s| s.opacity(1.0))
        .hover(move |s| s.bg(p.surface_tertiary))
        .child(icon(IconName::Grip, 14.0, p.muted))
        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _w, cx| this.toggle_page_menu(PageMenu::Block(bid.clone(), ev.position()), cx)))
        .on_drag(dragged, move |d, _offset, _w, cx| cx.new(|_| BlockDragPreview { label: d.label.clone(), p }));
    let bid_move = id.clone();
    let faded = cx.has_active_drag() && app.pages_ui.drag.as_deref() == Some(id.as_str());
    let mut row = div()
        .id(ElementId::Name(format!("pg-row-{id}").into()))
        .group(group)
        .relative()
        .flex()
        .items_start()
        .gap_token(Space::S)
        .py(px(2.0))
        .mt(px(top))
        .when(faded, |d| d.opacity(0.4))
        .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedBlock>, _w, cx| {
            let b = ev.bounds;
            if ev.drag(cx).id == bid_move && this.pages_ui.drag.as_deref() != Some(bid_move.as_str()) {
                this.pages_ui.drag = Some(bid_move.clone());
                this.pages_ui.drop_at = None;
                cx.notify();
            }
            let pos = ev.event.position;
            if b.contains(&pos) {
                let at = if pos.y < b.origin.y + b.size.height / 2.0 { i } else { i + 1 };
                if this.pages_ui.drop_at != Some(at) {
                    this.pages_ui.drop_at = Some(at);
                    cx.notify();
                }
            }
        }))
        .child(handle)
        .children(mark)
        .child(content);
    // El índice lleva hasta aquí: el bloque al centro de la vista (`scrollIntoView`, `block: center`).
    if app.pages_ui.scroll_to.as_deref() == Some(id.as_str()) {
        let handle = app.main_scroll.clone();
        let weak = cx.entity().downgrade();
        row = row.child(
            gpui::canvas(
                move |b, _window, cx| {
                    let view = handle.bounds();
                    let now: f32 = handle.offset().y.into();
                    let delta: f32 = ((b.origin.y + b.size.height / 2.0) - (view.origin.y + view.size.height / 2.0)).into();
                    let _ = weak.update(cx, |this, cx| {
                        this.pages_ui.scroll_to = None;
                        this.scroll_main_to_y(now - delta, cx);
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    }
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

/// `file:///C:/…` con lo que no es letra, cifra o `/:.-_~` en `%XX` (para abrirlo en el navegador).
pub(crate) fn file_url(path: &std::path::Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for byte in raw.trim_start_matches('/').bytes() {
        if byte.is_ascii_alphanumeric() || b"/:.-_~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// La dirección completa de algo subido a la web (las rutas relativas son del panel).
fn pages_abs(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with(schwarck_core::storage::STORAGE_SCHEME) {
        url.to_string()
    } else {
        format!("{}{}", pages::WEB_ORIGIN, if url.starts_with('/') { url.to_string() } else { format!("/{url}") })
    }
}

/// El campo que se escribe para el cuerpo de un desplegable o una celda (salto con Intro).
fn field_editor(app: &SchwarckApp, size_px: f32, line: f32, p: Palette) -> Div {
    field_editor_w(app, size_px, line, FontWeight::NORMAL, p)
}

fn field_editor_w(app: &SchwarckApp, size_px: f32, line: f32, weight: FontWeight, p: Palette) -> Div {
    div().w_full().child(Textarea::new(&app.pages_ui.block).appearance(false).text_size(px(size_px)).line_height(px(line)).font_weight(weight).text_color(p.fg))
}

/// `UrlInput`: el recuadro discontinuo para pegar una dirección y «Añadir».
fn url_form(app: &SchwarckApp, id: &str, placeholder: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mine = app.pages_ui.url_for.as_deref() == Some(id);
    let mut form = div()
        .id(ElementId::Name(format!("pg-url-form-{id}").into()))
        .flex()
        .min_w(px(0.0))
        .flex_1()
        .items_center()
        .gap_token(Space::S)
        .rounded_token(Radius::Card)
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .p(px(6.0));
    if mine {
        form = form
            .child(div().flex_1().min_w(px(0.0)).text_sm().child(Input::new(&app.pages_ui.url_in).appearance(false).px_token(Space::S).py(px(6.0)).w_full()))
            .child(hero_button(ElementId::Name(format!("pg-url-add-{id}").into()), "Añadir", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.page_url_submit(window, cx))));
    } else {
        let bid = id.to_string();
        form = form
            .cursor_text()
            .child(div().flex_1().min_w(px(0.0)).px_token(Space::S).py(px(6.0)).text_sm().text_color(p.muted.opacity(0.7)).child(placeholder))
            .child(hero_button(ElementId::Name(format!("pg-url-add-{id}").into()), "Añadir", BtnVariant::Primary, p))
            .on_click(cx.listener(move |this, _ev, window, cx| this.page_url_open(&bid, placeholder, window, cx)));
    }
    form.into_any_element()
}

/// `TableBlock`: celdas que se escriben, con filas y columnas que se añaden y se quitan. Como en
/// la web, las «×» de las columnas salen dentro del borde, arriba, al pasar por la tabla, y las de
/// las filas en su columna estrecha de la derecha.
fn table_block(app: &SchwarckApp, w: &Work, b: &Value, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let _ = w;
    let id = b_str(b, "id").to_string();
    let rows: Vec<Vec<String>> = b
        .get("rows")
        .and_then(Value::as_array)
        .map(|r| r.iter().map(|row| row.as_array().map(|c| c.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()).collect())
        .unwrap_or_else(|| vec![vec![String::new(); 2]; 2]);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let header = b.get("header").and_then(Value::as_bool).unwrap_or(false);
    let n_rows = rows.len();
    let group: SharedString = format!("pg-tbl-{id}").into();
    // `min-w-28` cada celda y `ms-1 size-6` la columna de las «×» de las filas.
    let (cell_w, x_w) = (112.0, 28.0);
    let danger = p.tone_solid(Tone::Danger);

    // `thead`: siempre `flex` con opacidad 0 hasta pasar el ratón por la tabla.
    // (En GPUI 0.3.15 alternar `.hidden()` -> `.flex()` en `group_hover` omite `prepaint`
    // y lanza `panic!("must call prepaint before paint")` al pasar el cursor.)
    let mut head = table_col_head_row(group.clone());
    for c in 0..cols {
        let (bid, act) = (id.clone(), TableAction::RemoveCol(c));
        head = head.child(
            div().flex_1().min_w(px(cell_w)).flex().justify_center().when(cols > 1, |d| {
                d.child(
                    div()
                        .id(ElementId::Name(format!("pg-tc-x-{id}-{c}").into()))
                        .h(px(16.0))
                        .w(px(32.0))
                        .rounded_b(px(6.0))
                        .bg(p.surface_tertiary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .group("pg-xbtn")
                        .child(icon(IconName::Xmark, 12.0, p.muted).group_hover("pg-xbtn", move |s| s.text_color(danger)))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.page_table(&bid, act, cx))).pressable(None, 0.0, p),
                )
            }),
        );
    }
    head = head.child(div().w(px(x_w)).flex_none());

    let mut table = div().flex().flex_col().rounded_token(Radius::Control).border_1().border_color(p.border).text_sm().child(head);
    for (r, row) in rows.iter().enumerate() {
        let is_head = header && r == 0;
        let last_row = r + 1 == n_rows;
        let row_group: SharedString = format!("pg-tr-{id}-{r}").into();
        let mut line = div().group(row_group.clone()).flex().items_stretch();
        for c in 0..cols {
            let value = row.get(c).cloned().unwrap_or_default();
            let editing = app.pages_ui.active.as_deref() == Some(id.as_str()) && app.pages_ui.field == Field::Cell(r, c);
            // La esquina de abajo a la izquierda es la de la tabla (la de arriba la ocupa `thead`).
            let mut cell = div()
                .id(ElementId::Name(format!("pg-cell-{id}-{r}-{c}").into()))
                .flex_1()
                .min_w(px(cell_w))
                .border_r_1()
                .border_color(p.border)
                .when(!last_row, |d| d.border_b_1())
                .when(last_row && c == 0, |d| d.rounded_bl(px(11.0)))
                .when(r == 0 && c == 0, |d| d.rounded_tl(px(11.0)).group_hover(group.clone(), |s| s.rounded_tl(px(0.0))))
                .when(is_head, |d| d.bg(p.surface_secondary).font_weight(FontWeight::SEMIBOLD))
                .px(px(10.0))
                .py_token(Space::S)
                .text_color(p.fg);
            if editing {
                cell = cell.bg(p.accent.opacity(0.08)).child(field_editor(app, 14.0, 20.0, p));
            } else {
                let bid = id.clone();
                cell = cell.cursor_text().min_h(px(36.0)).child(value).on_click(cx.listener(move |this, _ev, window, cx| this.page_activate_field(&bid, Field::Cell(r, c), None, window, cx)));
            }
            line = line.child(cell);
        }
        let (bid, act) = (id.clone(), TableAction::RemoveRow(r));
        line = line.child(
            div().w(px(x_w)).flex_none().flex().items_center().child(
                div()
                    .id(ElementId::Name(format!("pg-tr-x-{id}-{r}").into()))
                    .ml(px(4.0))
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_token(Radius::Sm)
                    .cursor_pointer()
                    .group("pg-xbtn")
                    .opacity(0.0)
                    .group_hover(row_group, |s| s.opacity(1.0))
                    .child(icon(IconName::Xmark, 14.0, p.muted).group_hover("pg-xbtn", move |s| s.text_color(danger)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.page_table(&bid, act, cx))).pressable(None, 6.0, p),
            ),
        );
        table = table.child(line);
    }
    let ghost = |key: &str, label: &str, plus: bool, act: TableAction, cx: &mut Context<SchwarckApp>| {
        let bid = id.clone();
        button(ElementId::Name(format!("pg-tb-{key}-{id}").into()), label.to_string(), BtnVariant::Ghost, BtnSize::Sm, plus.then_some(IconName::Plus), None, false, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.page_table(&bid, act, cx)))
    };
    let tools = div()
        .mt(px(6.0))
        .flex()
        .flex_wrap()
        .gap_token(Space::Xs)
        .opacity(0.7)
        .group_hover(group.clone(), |s| s.opacity(1.0))
        .child(ghost("row", "Fila", true, TableAction::AddRow, cx))
        .child(ghost("col", "Columna", true, TableAction::AddCol, cx))
        .child(ghost("head", if header { "Sin fila de títulos" } else { "Primera fila como títulos" }, false, TableAction::ToggleHeader, cx));
    div()
        .group(group)
        .min_w(px(0.0))
        .flex_1()
        .child(ScrollArea::horizontal(ElementId::Name(format!("pg-tbl-x-{id}").into()), p.surface).child(div().min_w(px(cols as f32 * cell_w + x_w + 2.0)).flex_1().child(table)))
        .child(tools)
        .into_any_element()
}

/// `rich_block`: renderiza y edita en línea los 8 bloques estructurados (paridad con propuestas).
fn rich_block(app: &SchwarckApp, b: &Value, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let id = b_str(b, "id").to_string();
    let kind = b_kind(b).to_string();
    let ico = match kind.as_str() {
        "numbers" => IconName::ChartColumn,
        "gallery" => IconName::Picture,
        "goals" => IconName::Flag,
        "scope" => IconName::CircleCheck,
        "timeline" => IconName::Calendar,
        "team" => IconName::Persons,
        "testimonials" => IconName::QuoteOpen,
        _ => IconName::Briefcase,
    };
    let slot = |key: String, field: Field, val: &str, ph: &str, sz: f32, bold: bool, accent: bool, muted: bool, italic: bool, cx: &mut Context<SchwarckApp>| -> AnyElement {
        let editing = app.pages_ui.active.as_deref() == Some(id.as_str()) && app.pages_ui.field == field;
        let ed = editing.then(|| field_editor_w(app, sz, sz * 1.38, if bold { FontWeight::BOLD } else if !muted { FontWeight::MEDIUM } else { FontWeight::NORMAL }, p).into_any_element());
        let bid = id.clone();
        rich_text_slot(ElementId::Name(key.into()), val, ph, ed, sz, bold, accent, muted, italic, p)
            .on_click(cx.listener(move |this, _ev, win, cx| this.page_activate_field(&bid, field, None, win, cx)))
            .into_any_element()
    };
    let title_val = b.get("title").and_then(Value::as_str).unwrap_or("");
    let title_el = slot(format!("pg-rb-t-{id}"), Field::BlockTitle, title_val, kind_label(&kind), 15.0, true, false, false, false, cx);
    let bid_add = id.clone();
    let k_add = kind.clone();
    let add_btn = button(ElementId::Name(format!("pg-rb-add-{id}").into()), "Añadir", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Plus), None, false, false, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.page_rich_add_item(&bid_add, &k_add, cx)))
        .into_any_element();
    let items: Vec<Value> = b.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let total = items.len();
    let wide = app.view_w >= 860.0;
    let body: AnyElement = match kind.as_str() {
        "numbers" => {
            let cards: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                rich_item_card(None, rm, vec![
                    slot(format!("pg-rb-{id}-{i}-v"), Field::Item(i, "value"), s("value"), "99 %", 22.0, true, true, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-l"), Field::Item(i, "label"), s("label"), "Métrica", 13.0, false, false, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-n"), Field::Item(i, "note"), s("note"), "Nota opcional", 11.5, false, false, true, false, cx),
                ], p).into_any_element()
            }).collect();
            rich_grid(if wide { 3 } else { 1 }, cards).into_any_element()
        }
        "gallery" | "work" => {
            let is_work = kind == "work";
            let cards: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                let img_uri = s("image");
                let img_el = crate::shared::photo_fill(app, img_uri, Corners::all(Radius::Sm.px()));
                let (bid_u, idx) = (id.clone(), i);
                let fields = if is_work {
                    vec![
                        slot(format!("pg-rb-{id}-{i}-t"), Field::Item(i, "title"), s("title"), "Nombre del proyecto", 13.5, true, false, false, false, cx),
                        slot(format!("pg-rb-{id}-{i}-x"), Field::Item(i, "text"), s("text"), "Resultado o breve resumen…", 12.0, false, false, true, false, cx),
                    ]
                } else {
                    vec![slot(format!("pg-rb-{id}-{i}-c"), Field::Item(i, "caption"), s("caption"), "Pie de imagen…", 12.0, false, false, true, false, cx)]
                };
                rich_media_item_card(
                    ElementId::Name(format!("pg-rb-img-{id}-{i}").into()),
                    img_el,
                    rm,
                    fields,
                    |box_el| box_el.on_click(cx.listener(move |this, _ev, win, cx| this.page_upload_item_image(bid_u.clone(), idx, win, cx))),
                    p,
                ).into_any_element()
            }).collect();
            rich_grid(if wide { if is_work { 2 } else { 3 } } else { 1 }, cards).into_any_element()
        }
        "timeline" => {
            let rows: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                rich_timeline_row(
                    i,
                    total,
                    slot(format!("pg-rb-{id}-{i}-w"), Field::Item(i, "when"), s("when"), "Semana 1", 11.5, true, true, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-t"), Field::Item(i, "title"), s("title"), "Nombre de la fase", 14.0, true, false, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-x"), Field::Item(i, "text"), s("text"), "Entregables y detalles…", 12.5, false, false, true, false, cx),
                    rm,
                    p,
                ).into_any_element()
            }).collect();
            rich_stack(rows).into_any_element()
        }
        "team" => {
            let cards: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                let av = rich_team_avatar(s("name"), p);
                rich_item_card(Some(av), rm, vec![
                    slot(format!("pg-rb-{id}-{i}-n"), Field::Item(i, "name"), s("name"), "Nombre", 13.5, true, false, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-r"), Field::Item(i, "role"), s("role"), "Rol o especialidad", 12.0, false, true, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-x"), Field::Item(i, "text"), s("text"), "Breve descripción…", 12.0, false, false, true, false, cx),
                ], p).into_any_element()
            }).collect();
            rich_grid(if wide { 2 } else { 1 }, cards).into_any_element()
        }
        "testimonials" => {
            let cards: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                let lead = icon(IconName::QuoteOpen, 16.0, p.accent).into_any_element();
                rich_item_card(Some(lead), rm, vec![
                    slot(format!("pg-rb-{id}-{i}-q"), Field::Item(i, "quote"), s("quote"), "Escribe la cita del cliente…", 13.0, false, false, false, true, cx),
                    slot(format!("pg-rb-{id}-{i}-n"), Field::Item(i, "name"), s("name"), "Nombre", 12.5, true, false, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-r"), Field::Item(i, "role"), s("role"), "Cargo · Empresa", 11.5, false, false, true, false, cx),
                ], p).into_any_element()
            }).collect();
            rich_grid(if wide { 2 } else { 1 }, cards).into_any_element()
        }
        _ => {
            // `goals` | `scope`
            let is_scope = kind == "scope";
            let rows: Vec<AnyElement> = items.iter().enumerate().map(|(i, it)| {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("");
                let rm = (total > 1).then(|| rich_rm_btn(&id, i, p, cx));
                let lead = icon(if is_scope { IconName::CircleCheck } else { IconName::Flag }, 16.0, if is_scope { p.success } else { p.accent }).into_any_element();
                rich_item_card(Some(lead), rm, vec![
                    slot(format!("pg-rb-{id}-{i}-t"), Field::Item(i, "title"), s("title"), if is_scope { "Entregable o partida" } else { "Objetivo clave" }, 13.5, true, false, false, false, cx),
                    slot(format!("pg-rb-{id}-{i}-x"), Field::Item(i, "text"), s("text"), "Descripción…", 12.5, false, false, true, false, cx),
                ], p).into_any_element()
            }).collect();
            rich_stack(rows).into_any_element()
        }
    };
    rich_block_shell(ico, kind_label(&kind), title_el, add_btn, body, p).into_any_element()
}

fn rich_rm_btn(block_id: &str, idx: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let bid = block_id.to_string();
    compact_icon_btn(ElementId::Name(format!("pg-rb-rm-{block_id}-{idx}").into()), IconName::Xmark, true, false, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.page_rich_remove_item(&bid, idx, cx)))
        .into_any_element()
}

/// Lo que viaja al arrastrar un bloque por su asa.
#[derive(Clone)]
pub struct DraggedBlock {
    pub id: String,
    pub label: String,
}

/// La etiqueta que sigue al puntero mientras se arrastra un bloque.
struct BlockDragPreview {
    label: String,
    p: Palette,
}

impl gpui::Render for BlockDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div()
            .max_w(px(320.0))
            .flex()
            .items_center()
            .gap_token(Space::S)
            .rounded_token(Radius::Control)
            .bg(p.overlay)
            .shadow(p.overlay_shadow())
            .px(px(10.0))
            .py(px(6.0))
            .text_sm()
            .text_color(p.fg)
            .opacity(0.95)
            .child(icon(IconName::Grip, 14.0, p.muted))
            .child(div().truncate().child(self.label.clone()))
    }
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
    let mut col = div().w(px(320.0)).rounded_token(Radius::Panel).bg(p.overlay).shadow(p.overlay_shadow()).occlude().p_token(Space::M).flex().flex_col().gap_token(Space::S).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(grid);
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
    let mut swatches = div().grid().grid_cols(5).gap_token(Space::S);
    for c in COVERS {
        swatches = swatches.child(
            div()
                .id(ElementId::Name(format!("pg-cv-{c}").into()))
                .h_control(ControlSize::Md)
                .w_full()
                .rounded_token(Radius::Control)
                .bg(cover_bg(c))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.page_set_cover(json!({ "color": c }), cx))).pressable(None, 12.0, p),
        );
    }
    let mut col = div()
        .w(px(288.0))
        .rounded_token(Radius::Panel)
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .p_token(Space::M)
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(eyebrow("Portada", p))
        .child(swatches)
        .child(
            button("pg-cv-up", "Subir una imagen", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Picture), None, false, false, p).on_click(cx.listener(|this, _ev, window, cx| this.page_upload_cover(window, cx))),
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
        "numbers" => "123",
        "gallery" => "Gal",
        "goals" => "Meta",
        "scope" => "Alc",
        "timeline" => "Cal",
        "team" => "Eq",
        "testimonials" => "Cita",
        "work" => "Caso",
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
                .rounded_token(Radius::Control)
                .px(px(10.0))
                .py_token(Space::S)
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
                .on_click(cx.listener(move |this, _ev, window, cx| this.page_pick(&id, &insert, window, cx))).pressable(None, 12.0, p)
                .into_any_element(),
        );
    }
    if list.is_empty() {
        list.push(div().px(px(10.0)).py_token(Space::L).text_center().text_sm().text_color(p.muted).child("Nada coincide.").into_any_element());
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
    let input = Input::new(&app.pages_ui.pick_q).appearance(false).pl(px(8.0)).pr(px(8.0)).py_token(Space::S).size_full().into_any_element();
    let body = div()
        .w(px(352.0))
        .rounded_token(Radius::Panel)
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
        .p_token(Space::S)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(hero_search_field(input, None, focused, p))
        .child(scroll_shadow("pg-pk-ss", div().id("pg-pk-list").max_h(px(288.0)).overflow_y_scroll().flex().flex_col().gap(px(2.0)).children(list), ScrollAxis::Vertical, p.overlay))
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
    let mut nav = div().flex().min_w(px(0.0)).flex_1().items_center().gap_token(Space::Xs).overflow_hidden().text_sm().text_color(p.muted).child(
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
                .gap_token(Space::Xs)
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
        .child(if fav { icon(IconName::StarFill, 16.0, p.tone_solid(Tone::Warning)) } else { icon(IconName::Star, 16.0, p.fg) })
        .on_click(cx.listener(|this, _ev, _w, cx| this.page_edit_now(cx, |pg| pg.favorite = !pg.favorite)));
    let more_btn = icon_button("pg-more", IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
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
        rows.push(item("md", IconName::LogoMarkdown, "Copiar como Markdown", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("md", cx))).into_any_element());
        rows.push(item("dl", IconName::ArrowDownToLine, "Descargar (.md)", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("download", cx))).into_any_element());
        rows.push(item("imp", IconName::FileArrowUp, "Importar aquí…", false).on_click(cx.listener(|this, _ev, _w, cx| this.import_here(cx))).into_any_element());
        rows.push(item("print", IconName::Printer, "Imprimir o PDF", false).on_click(cx.listener(|this, _ev, _w, cx| this.page_more("print", cx))).into_any_element());
        rows.push(div().my(px(2.0)).child(separator_h(p)).into_any_element());
        rows.push(
            item("del", IconName::TrashBin, "Eliminar página", true)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.page_ask_delete(family, cx)))
                .into_any_element(),
        );
        more = more.child(div().absolute().top(px(36.0)).right_0().child(below_end(seq, 40.0, panel_box(224.0, rows, p))));
    }
    let pinned = page.pinned_home;
    let pin_btn = icon_button("pg-pin", IconName::MapPin, if pinned { BtnVariant::Secondary } else { BtnVariant::Ghost }, BtnSize::Sm, p)
        .tip(if pinned { "Quitar de Inicio" } else { "Fijar en Inicio" }, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.page_toggle_pin(cx)));
    let bar = div()
        .flex()
        .items_center()
        .gap_token(Space::S)
        .child(icon_button("pg-back", IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Sm, p).tip("Volver", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_page(cx))))
        .child(nav)
        .when(app.view_w >= 640.0, |d| d.child(div().flex_none().text_xs().text_color(p.muted).child(edited_text_es(&page.updated_at))))
        .child(pin_btn)
        .child(star)
        .child(more);

    let mut art = div().flex().min_w(px(0.0)).flex_col().child(bar);

    // La portada (`h-36 sm:h-52`) con «Cambiar portada».
    let cover = cover_art(&page.cover, Corners::all(Radius::Panel.px()), p);
    let has_cover = cover.is_some();
    if let Some(cover) = cover {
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
                .rounded_token(Radius::Panel)
                .child(cover)
                .child(change),
        );
    }

    let mut col = div().mx_auto().w_full().max_w(px(768.0)).flex().flex_col();
    let mut head = div().flex().flex_col().gap_token(Space::Xs).when(!has_cover, |d| d.pt_token(Space::Xxl));
    if !page.icon.is_empty() {
        let mut ic = div().relative().w(px(72.0)).when(has_cover, |d| d.mt(px(if app.view_w >= 640.0 { -48.0 } else { -40.0 }))).child(
            div()
                .id("pg-icon")
                .size(px(72.0))
                .rounded_token(Radius::Card)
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
        let mut extras = div().flex().gap_token(Space::Xs);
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
    let dragging = cx.has_active_drag() && app.pages_ui.drag.is_some();
    let drop_line = || div().h(px(2.0)).w_full().rounded_full().bg(p.accent);
    let mut blocks = div()
        .relative()
        .flex()
        .min_h(px(96.0))
        .flex_col()
        .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DraggedBlock>, _w, cx| {
            if !ev.bounds.contains(&ev.event.position) && this.pages_ui.drop_at.is_some() {
                this.pages_ui.drop_at = None;
                cx.notify();
            }
        }))
        .on_drop(cx.listener(|this, d: &DraggedBlock, _w, cx| this.page_drop_block(&d.id, cx)))
        .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _w, cx| this.page_drop_files(paths.paths().to_vec(), cx)));
    for i in 0..page.blocks.len() {
        if dragging && app.pages_ui.drop_at == Some(i) {
            blocks = blocks.child(drop_line());
        }
        blocks = blocks.child(block_row(app, w, page, i, p, cx));
    }
    if dragging && app.pages_ui.drop_at == Some(page.blocks.len()) {
        blocks = blocks.child(drop_line());
    }
    blocks = blocks.child(div().id("pg-tail").h(px(24.0)).w_full().cursor_text().on_click(cx.listener(|this, _ev, window, cx| this.page_tail(window, cx))));
    col = col.child(blocks);

    // «Añadir un bloque», las subpáginas sueltas y quién la menciona.
    let linked: Vec<String> = page.blocks.iter().filter(|b| b_kind(b) == "link" && b_str(b, "target") == "page").map(|b| b_str(b, "ref").to_string()).collect();
    let loose: Vec<&Page> = pages::children_of(&page.id, all).into_iter().filter(|k| !linked.contains(&k.id)).collect();
    let back = pages::page_backlinks(&page.id, w, all);
    let mut foot = div().mt(px(12.0)).flex().flex_col().gap_token(Space::Xl).child(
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
        foot = foot.child(div().flex().flex_col().gap_token(Space::S).child(eyebrow("Subpáginas", p)).child(div().grid().grid_cols(cols).gap_token(Space::S).children(cards)));
    }
    if !back.is_empty() {
        let mut chips = div().flex().flex_wrap().gap(px(6.0));
        for (i, x) in back.into_iter().enumerate() {
            chips = chips.child(match x {
                Backlink::Page(pg) => page_chip(format!("pg-back-{i}"), pg, p, cx),
                Backlink::Task(t) => task_chip(format!("pg-back-{i}"), w, t, p, cx),
            });
        }
        foot = foot.child(div().flex().flex_col().gap_token(Space::S).child(eyebrow("La mencionan", p)).child(chips));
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
        self.page_apply_rename();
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
        self.page_apply_rename();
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
        let mut page = pages::create_page(&self.snapshot.pages, scope, template, Self::page_now_ms());
        if page.project_id.is_empty() {
            self.stamp_space(&mut page);
        }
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

    /// Antes de salir: los enlaces al título nuevo y lo pendiente de la página abierta.
    pub fn page_close_flush(&mut self) {
        self.page_apply_rename();
        self.page_save_pending();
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
        self.page_apply_rename();
        self.page_flush(cx);
        cx.notify();
    }

    /// Si el título de la página abierta cambió desde que se cargó, los `[[enlaces]]` de otras
    /// páginas y de las tareas pasan al título nuevo (en la base y en lo cargado, para que la
    /// próxima edición de una tarea no vuelva a dejar el enlace viejo).
    fn page_apply_rename(&mut self) {
        let Some(page) = self.page_open.as_deref().and_then(|id| pages::find_page(&self.snapshot.pages, id)).cloned() else { return };
        let before = std::mem::replace(&mut self.pages_ui.title_before, page.title.clone());
        if before.is_empty() || before == page.title {
            return;
        }
        let (changed_pages, changed_tasks) = pages::rename_page_refs(&self.snapshot.pages, &self.snapshot.tasks, &before, &page.title);
        for pg in changed_pages {
            if let Some(slot) = self.snapshot.pages.iter_mut().find(|x| x.id == pg.id) {
                slot.blocks = pg.blocks.clone();
            }
            let _ = self.db.save_page(pg);
        }
        for t in changed_tasks {
            if let Ok(saved) = self.db.save_task(t)
                && let Some(slot) = self.snapshot.tasks.iter_mut().find(|x| x.id == saved.id)
            {
                *slot = saved;
            }
        }
    }

    /// Empezar a escribir en un bloque: su texto al campo y el cursor donde toca.
    pub fn page_activate(&mut self, id: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.page_open.as_deref().and_then(|pid| pages::find_page(&self.snapshot.pages, pid)).and_then(|pg| pg.blocks.iter().find(|b| b_str(b, "id") == id)).map(|b| b_text(b).to_string()) else {
            return;
        };
        let kind = self.page_block(id).map(|b| b_kind(b).to_string()).unwrap_or_default();
        self.pages_ui.active = Some(id.to_string());
        self.pages_ui.field = Field::Text;
        let pos = text.floor_char_boundary(caret.unwrap_or(text.len()).min(text.len()));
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

    /// Escribir el cuerpo de un desplegable o una celda (Intro es un salto de línea).
    pub fn page_activate_field(&mut self, id: &str, field: Field, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.page_block(id) else { return };
        let text = match field {
            Field::Text | Field::Title => b_text(b).to_string(),
            Field::Body => b_str(b, "body").to_string(),
            Field::Cell(r, c) => b.get("rows").and_then(|rows| rows.get(r)).and_then(|row| row.get(c)).and_then(Value::as_str).unwrap_or("").to_string(),
            Field::BlockTitle => b.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
            Field::Item(i, prop) => b.get("items").and_then(|arr| arr.get(i)).and_then(|it| it.get(prop)).and_then(Value::as_str).unwrap_or("").to_string(),
        };
        let host = pages_io::host_of(b_str(b, "url"));
        if field == Field::Text {
            self.page_activate(id, caret, window, cx);
            return;
        }
        self.pages_ui.active = Some(id.to_string());
        self.pages_ui.field = field;
        let pos = text.floor_char_boundary(caret.unwrap_or(text.len()).min(text.len()));
        let placeholder = match field {
            Field::Body => "Lo que se ve al abrirlo…".to_string(),
            Field::Title => host,
            _ => String::new(),
        };
        self.pages_ui.block.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.set_placeholder(placeholder, window, cx);
            // Un `<input>` no salta de línea: Intro no hace nada.
            s.set_submit_on_enter(field == Field::Title, cx);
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
        // El cuerpo de un desplegable o una celda: se guarda tal cual.
        if self.pages_ui.field != Field::Text {
            let field = self.pages_ui.field;
            self.page_edit(cx, |pg| {
                if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == id) {
                    match field {
                        Field::Body => b["body"] = json!(text),
                        Field::Title => b["text"] = json!(text.replace('\n', " ")),
                        Field::Cell(r, c) => {
                            if let Some(cell) = b.get_mut("rows").and_then(|rows| rows.get_mut(r)).and_then(|row| row.get_mut(c)) {
                                *cell = json!(text);
                            }
                        }
                        Field::BlockTitle => b["title"] = json!(text.replace('\n', " ")),
                        Field::Item(i, prop) => {
                            if let Some(it) = b.get_mut("items").and_then(Value::as_array_mut).and_then(|arr| arr.get_mut(i)) {
                                it[prop] = json!(text);
                            }
                        }
                        Field::Text => {}
                    }
                }
            });
            return;
        }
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
            // `pickImage` / `pickFile`: el bloque solo cambia cuando la subida sale bien.
            "image" => self.page_upload(id_s, "image", window, cx),
            "file" => self.page_upload(id_s, "file", window, cx),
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
                match kind {
                    "toc" => self.page_activate(&next_id, Some(0), window, cx),
                    "bookmark" => self.page_url_open(id, "Pega un enlace: https://…", window, cx),
                    "video" => self.page_url_open(id, "Pega el enlace de YouTube, Vimeo o Loom", window, cx),
                    _ => {}
                }
            }
            k if pages::is_rich(k) => {
                let mut seeded = schwarck_core::editor::block(k, json!({}));
                seeded["id"] = json!(id_s.clone());
                let next = block("p", "");
                self.page_edit_now(cx, |pg| {
                    if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id_s) {
                        pg.blocks[i] = seeded;
                        pg.blocks.insert(i + 1, next);
                    }
                });
                self.pages_ui.active = None;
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
        if self.pages_ui.field != Field::Text {
            return None;
        }
        let id = self.pages_ui.active.clone()?;
        let page = self.page_open.as_deref().and_then(|pid| pages::find_page(&self.snapshot.pages, pid)).cloned()?;
        let i = page.blocks.iter().position(|b| b_str(b, "id") == id)?;
        let kind = b_kind(&page.blocks[i]).to_string();
        let st = self.pages_ui.block.read(cx);
        let value = st.value().to_string();
        let sel = st.selected_range();
        let (s, e) = (
            value.floor_char_boundary(sel.start.min(value.len())),
            value.floor_char_boundary(sel.end.min(value.len())),
        );
        Some((page, i, kind, value, s, e))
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

    /// Lo subido desde una página: bucket `negocio`, carpeta `pages/`, ligado a la página.
    fn page_spec(&self, kind_images: bool) -> crate::files::UploadSpec {
        let spec = crate::files::UploadSpec::new("page_asset").owner("crm_pages", self.page_open.clone().unwrap_or_default());
        if kind_images { spec.images() } else { spec }
    }

    /// Pone en el bloque `block` (que pasa a ser `kind`) lo que se acaba de subir.
    fn page_fill_block(&mut self, block: &str, kind: &str, file: &schwarck_core::storage::FileRef, cx: &mut Context<Self>) {
        let (block, kind, file) = (block.to_string(), kind.to_string(), file.clone());
        self.page_edit_now(cx, move |pg| {
            if let Some(b) = pg.blocks.iter_mut().find(|b| b_str(b, "id") == block) {
                b["kind"] = json!(kind);
                b["url"] = json!(file.uri());
                if kind == "file" {
                    b["size"] = json!(file.size);
                    if b_text(b).is_empty() {
                        b["text"] = json!(file.name);
                    }
                }
            }
        });
    }

    /// «Subir una imagen» / «Subir un PDF» de un bloque (o al convertirlo desde «/»).
    fn page_upload(&mut self, block: String, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let spec = self.page_spec(kind == "image");
        self.pick_and_stage(spec, window, cx, move |this, file, _w, cx| {
            if kind == "file" && !file.is_pdf() {
                let _ = schwarck_core::storage::forget_file(&this.db, &schwarck_core::storage::media_dir(), &file);
                return this.push_toast("Elige un PDF.", Tone::Danger, cx);
            }
            this.page_fill_block(&block, kind, &file, cx);
        });
    }

    /// «Subir una imagen» de la portada.
    fn page_upload_cover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages_ui.menu = None;
        let spec = self.page_spec(true);
        self.pick_and_stage(spec, window, cx, |this, file, _w, cx| this.page_set_cover(json!({ "url": file.uri() }), cx));
    }

    /// Imágenes y PDF soltados sobre la página: cada uno, un bloque nuevo al final.
    fn page_drop_files(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        let spec = self.page_spec(false);
        let mut added = 0usize;
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mime = schwarck_core::storage::mime_for_name(&name);
            let kind = if mime.starts_with("image/") { "image" } else if mime == "application/pdf" { "file" } else { continue };
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let Some(file) = self.stage_bytes(&spec, &name, bytes, None, cx) else { continue };
            let b = block(kind, "");
            let bid = b_str(&b, "id").to_string();
            self.page_edit_now(cx, |pg| pg.blocks.push(b));
            self.page_fill_block(&bid, kind, &file, cx);
            added += 1;
        }
        if added == 0 {
            self.push_toast("Suelta imágenes o PDF.", Tone::Default, cx);
        }
    }

    /// Una captura pegada: se sube y entra como imagen después del bloque activo.
    fn page_paste_image(&mut self, img: gpui::Image, cx: &mut Context<Self>) {
        let spec = self.page_spec(true);
        let name = format!("captura.{}", img.format.extension());
        let Some(file) = self.stage_bytes(&spec, &name, img.bytes, None, cx) else { return };
        let b = block("image", "");
        let bid = b_str(&b, "id").to_string();
        let after = self.pages_ui.active.clone();
        self.page_edit_now(cx, |pg| {
            let at = after.and_then(|a| pg.blocks.iter().position(|x| b_str(x, "id") == a)).map_or(pg.blocks.len(), |i| i + 1);
            pg.blocks.insert(at, b);
        });
        self.page_fill_block(&bid, "image", &file, cx);
    }

    /// Abre el recuadro de la dirección de un enlace web o un vídeo, con el foco en él.
    fn page_url_open(&mut self, id: &str, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.pages_ui.url_for = Some(id.to_string());
        self.pages_ui.url_in.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder(placeholder, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// «Añadir»: una dirección `https://…`; en un vídeo, de YouTube, Vimeo o Loom.
    fn page_url_submit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.pages_ui.url_for.clone() else { return };
        let url = self.pages_ui.url_in.read(cx).value().trim().to_string();
        let lower = url.to_lowercase();
        let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
        if rest.is_none_or(|r| r.is_empty()) || url.contains(char::is_whitespace) {
            self.push_toast("Escribe una dirección que empiece por https://", Tone::Warning, cx);
            return;
        }
        let kind = self.page_block(&id).map(|b| b_kind(b).to_string()).unwrap_or_default();
        if kind == "video" && pages_io::embed_url(&url).is_none() {
            self.push_toast("Ese enlace no es de un vídeo de YouTube, Vimeo o Loom", Tone::Warning, cx);
            return;
        }
        self.pages_ui.url_for = None;
        let host = pages_io::host_of(&url);
        self.page_block_edit(&id, cx, |b| {
            b["url"] = json!(url);
            if kind == "bookmark" && b_text(b).is_empty() {
                b["text"] = json!(host);
            }
        });
    }

    /// Fija o quita la página actual del widget «Páginas fijadas» de la pantalla de Inicio.
    pub fn page_toggle_pin(&mut self, cx: &mut Context<Self>) {
        let mut now_pinned = false;
        self.page_edit_now(cx, |pg| {
            pg.pinned_home = !pg.pinned_home;
            now_pinned = pg.pinned_home;
        });
        if now_pinned {
            if !self.home_layout.iter().any(|s| s.id == "pinned_pages") {
                self.home_layout.push(schwarck_core::models::HomeWidgetSlot {
                    id: "pinned_pages".into(),
                    size: "m".into(),
                    rows: 1,
                });
                self.save_home_layout_now();
            }
            self.push_toast("Página fijada en Inicio", Tone::Success, cx);
        } else {
            self.push_toast("Página quitada de Inicio", Tone::Default, cx);
        }
    }

    fn page_rich_add_item(&mut self, block_id: &str, kind: &str, cx: &mut Context<Self>) {
        let mut fields = schwarck_core::editor::item_fields(kind);
        if let Some(o) = fields.as_object_mut() {
            o.insert("id".into(), json!(schwarck_core::editor::uid()));
        }
        self.page_block_edit(block_id, cx, |b| {
            if !b.get("items").is_some_and(Value::is_array) {
                b["items"] = json!([]);
            }
            if let Some(arr) = b.get_mut("items").and_then(Value::as_array_mut) {
                arr.push(fields);
            }
        });
    }

    fn page_rich_remove_item(&mut self, block_id: &str, idx: usize, cx: &mut Context<Self>) {
        self.pages_ui.active = None;
        self.page_block_edit(block_id, cx, |b| {
            if let Some(arr) = b.get_mut("items").and_then(Value::as_array_mut)
                && idx < arr.len()
                && arr.len() > 1
            {
                arr.remove(idx);
            }
        });
    }

    fn page_upload_item_image(&mut self, block_id: String, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let spec = self.page_spec(true);
        self.pick_and_stage(spec, window, cx, move |this, file, _w, cx| {
            let uri = file.uri();
            this.page_block_edit(&block_id, cx, |b| {
                if let Some(it) = b.get_mut("items").and_then(Value::as_array_mut).and_then(|arr| arr.get_mut(idx)) {
                    it["image"] = json!(uri);
                }
            });
        });
    }

    /// Lo que se hace con una tabla (filas, columnas y fila de títulos).
    fn page_table(&mut self, id: &str, act: TableAction, cx: &mut Context<Self>) {
        self.pages_ui.active = None;
        self.page_block_edit(id, cx, |b| {
            let mut rows: Vec<Vec<String>> = b
                .get("rows")
                .and_then(Value::as_array)
                .map(|r| r.iter().map(|row| row.as_array().map(|c| c.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()).collect())
                .unwrap_or_else(|| vec![vec![String::new(); 2]; 2]);
            let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            match act {
                TableAction::AddRow => rows.push(vec![String::new(); cols]),
                TableAction::AddCol => {
                    for r in &mut rows {
                        r.resize(cols, String::new());
                        r.push(String::new());
                    }
                }
                TableAction::ToggleHeader => {
                    let on = b.get("header").and_then(Value::as_bool).unwrap_or(false);
                    b["header"] = json!(!on);
                }
                TableAction::RemoveRow(i) => {
                    if i < rows.len() {
                        rows.remove(i);
                    }
                    if rows.is_empty() {
                        rows.push(vec![String::new(); cols]);
                    }
                }
                TableAction::RemoveCol(c) => {
                    if cols > 1 {
                        for r in &mut rows {
                            if c < r.len() {
                                r.remove(c);
                            }
                        }
                    }
                }
            }
            b["rows"] = json!(rows);
        });
    }

    /// Soltar un bloque arrastrado: va al hueco que marcaba la línea.
    pub fn page_drop_block(&mut self, id: &str, cx: &mut Context<Self>) {
        let to = self.pages_ui.drop_at.take();
        self.pages_ui.drag = None;
        let Some(to) = to else {
            cx.notify();
            return;
        };
        let id = id.to_string();
        self.page_edit_now(cx, |pg| {
            if let Some(from) = pg.blocks.iter().position(|b| b_str(b, "id") == id) {
                let b = pg.blocks.remove(from);
                let at = if to > from { to - 1 } else { to };
                pg.blocks.insert(at.min(pg.blocks.len()), b);
            }
        });
    }

    /// Pegar Markdown en un bloque: si son varios bloques (o uno que no es texto), entran como
    /// bloques: ocupan el bloque vacío o van detrás. En código se pega tal cual.
    fn page_block_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, kind, value, _, _)) = self.page_active_state(cx) else { return };
        if kind == "code" {
            return;
        }
        let Some(item) = cx.read_from_clipboard() else { return };
        if item.text().is_none() && let Some(img) = item.entries().iter().find_map(|e| if let gpui::ClipboardEntry::Image(i) = e { Some(i.clone()) } else { None }) {
            cx.stop_propagation();
            self.page_paste_image(img, cx);
            return;
        }
        let Some(plain) = item.text() else { return };
        let Some(list) = pages_io::paste_blocks(&plain) else { return };
        let Some(id) = self.pages_ui.active.clone() else { return };
        cx.stop_propagation();
        let n = list.len();
        let last = list.iter().rev().find(|b| is_textual(b_kind(b))).map(|b| b_str(b, "id").to_string());
        let replace = is_textual(&kind) && value.trim().is_empty();
        self.page_edit_now(cx, |pg| {
            if let Some(i) = pg.blocks.iter().position(|b| b_str(b, "id") == id) {
                if replace {
                    pg.blocks.splice(i..=i, list);
                } else {
                    pg.blocks.splice(i + 1..i + 1, list);
                }
            }
        });
        match last {
            Some(lid) => self.page_activate(&lid, None, window, cx),
            None => self.pages_ui.active = None,
        }
        self.push_toast(format!("Pegado como {}", pages::plural(n, "bloque", "bloques")), Tone::Default, cx);
    }

    /// Elige archivos de texto (.md, .markdown, .txt, .html, .htm) y los lee.
    fn pick_text_files(&mut self, cx: &mut Context<Self>, then: fn(&mut SchwarckApp, Vec<(String, String)>, &mut Context<SchwarckApp>)) {
        self.pages_ui.menu = None;
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let mut files: Vec<(String, String)> = Vec::new();
            let mut bad: Vec<String> = Vec::new();
            for path in paths {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                let ok_ext = ["md", "markdown", "txt", "html", "htm"].iter().any(|e| name.to_lowercase().ends_with(&format!(".{e}")));
                match std::fs::read(&path) {
                    Ok(bytes) if ok_ext => files.push((name, String::from_utf8_lossy(&bytes).into_owned())),
                    _ => bad.push(name),
                }
            }
            let _ = weak.update(cx, |this, cx| {
                for name in bad {
                    this.push_toast(format!("No se pudo leer {name}"), Tone::Danger, cx);
                }
                if !files.is_empty() {
                    then(this, files, cx);
                }
            });
        })
        .detach();
    }

    /// `importPages`: cada archivo, una página nueva (dentro de su sitio, si lo hay), y se abre la última.
    pub fn import_pages(&mut self, scope: PageScope, cx: &mut Context<Self>) {
        self.pages_ui.import_scope = scope;
        self.pick_text_files(cx, |this, files, cx| {
            let scope = std::mem::take(&mut this.pages_ui.import_scope);
            let n = files.len();
            let mut last: Option<(String, String)> = None;
            for (name, raw) in files {
                let (title, blocks) = pages_io::read_page_file(&name, &raw);
                let mut page = pages::create_page(&this.snapshot.pages, &PageScope { title: title.clone(), ..scope.clone() }, "blank", SchwarckApp::page_now_ms());
                page.blocks = if blocks.is_empty() { vec![block("p", "")] } else { blocks };
                if let Ok(saved) = this.db.save_page(page) {
                    this.refresh_data();
                    last = Some((saved.id, title));
                }
            }
            let Some((id, title)) = last else { return };
            this.open_page(&id, cx);
            let shown = if title.trim().is_empty() { "Sin título".to_string() } else { title };
            this.push_toast(if n > 1 { format!("Importadas {n} páginas") } else { format!("Importada «{shown}»") }, Tone::Success, cx);
        });
    }

    /// «Importar aquí…»: los bloques de los archivos van al final de la página abierta.
    fn import_here(&mut self, cx: &mut Context<Self>) {
        self.pick_text_files(cx, |this, files, cx| {
            let many = files.len() > 1;
            let mut added = 0usize;
            let mut first_title: Option<String> = None;
            let mut all: Vec<Value> = Vec::new();
            for (name, raw) in files {
                let (title, blocks) = pages_io::read_page_file(&name, &raw);
                if blocks.is_empty() {
                    continue;
                }
                if many {
                    all.push(block("h2", &title));
                }
                added += blocks.len();
                all.extend(blocks);
                first_title.get_or_insert(title);
            }
            if added > 0 {
                this.page_edit_now(cx, |pg| {
                    let empty = pg.blocks.len() == 1 && is_textual(b_kind(&pg.blocks[0])) && b_text(&pg.blocks[0]).is_empty();
                    if empty {
                        pg.blocks.clear();
                    }
                    pg.blocks.extend(all);
                    if pg.title.is_empty() && !many {
                        pg.title = first_title.unwrap_or_default();
                    }
                });
                this.pages_ui.loaded = None;
            }
            this.push_toast(if added > 0 { format!("Importados {}", pages::plural(added, "bloque", "bloques")) } else { "No había nada que importar".to_string() }, if added > 0 { Tone::Success } else { Tone::Default }, cx);
        });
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
                let c = text.floor_char_boundary(caret.min(text.len()));
                let start = text.floor_char_boundary(c.saturating_sub(2));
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
            // `printPage`: la página sola, en el navegador, con su diálogo de imprimir (o guardar en PDF).
            "print" => {
                let html = {
                    let w = self.work();
                    pages_io::to_print_html(&page, &w, &self.snapshot.pages)
                };
                let dir = std::env::temp_dir().join("schwarck-paginas");
                let path = dir.join(format!("pagina-{}.html", page.id));
                match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, html)) {
                    Ok(()) => cx.open_url(&file_url(&path)),
                    Err(e) => self.push_toast(format!("No se pudo preparar la página para imprimir: {e}"), Tone::Danger, cx),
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
        div()
            .flex()
            .flex_col()
            .children(list.into_iter().map(|pg| {
                let id = pg.id.clone();
                ListRow::new(format!("pp-{}", pg.id), page_title(pg), p)
                    .lead(icon(page_icon(pg), 18.0, p.muted))
                    .detail(edited_text_es(&pg.updated_at))
                    .trailing(icon(IconName::ChevronRight, 16.0, p.muted))
                    .on_click(crate::shared::cb0(cx, move |this, _w, cx| this.open_page(&id, cx)))
            }))
            .into_any_element()
    };
    panel(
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
