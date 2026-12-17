//! La hoja interactiva de un documento (`src/ui/negocio/editor/Hoja.jsx` + `sheet.css`).
//!
//! Se edita escribiendo directamente sobre ella: los campos parecen texto hasta que se tocan
//! (`.sh-in`), y las líneas, los ajustes del total, la forma de cobro, las secciones del pie y
//! los bloques de una propuesta se añaden, se ordenan y se quitan en la propia hoja. Es siempre
//! papel claro (tinta `#16181b` sobre blanco), con el acento del estilo del documento.
//!
//! Escribir solo cambia el documento y las cifras (`set` → `ed_touch`); un cambio de estructura
//! vuelve a montar la hoja (`change` → `ed_change`).

use crate::doc_editor::{AfterForm, EdKind, EdMenu, EdPick, ed_float, ed_item, ed_item_rich, ed_menu_panel, ed_sep, set_path};
use crate::{ModalKind, SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{
    AbsoluteLength, AnyElement, BoxShadow, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseMoveEvent, MouseUpEvent, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div,
    linear_color_stop, linear_gradient, point, px, relative,
};
use schwarck_core::editor as ed;
use schwarck_core::models::money;
use schwarck_ui::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/* ── Papel (`.ng-sheet`) ───────────────────────────────────────────────── */

const INK: u32 = 0x16181b;
const SOFT: u32 = 0x686f76;
const FAINT: u32 = 0x9aa1a8;
const LINE: u32 = 0xe6eaee;
const BAND: u32 = 0xf2f5f8;
const BLUE: u32 = 0x0071bc;
const PLACEHOLDER: u32 = 0xb5bbc1;
const WHITE: u32 = 0xffffff;

fn hx(v: u32) -> Hsla {
    color_from_hex(v)
}

fn hxa(v: u32) -> Hsla {
    color_from_rgba(v)
}

/// `color-mix(in srgb, a pct, b)`.
fn mix(a: u32, pct: f32, b: u32) -> Hsla {
    let ch = |x: u32, s: u32| ((x >> s) & 0xff) as f32;
    let m = |s: u32| ((ch(a, s) * pct + ch(b, s) * (1.0 - pct)).round() as u32).min(255);
    hx((m(16) << 16) | (m(8) << 8) | m(0))
}

/// Un borde de grosor exacto (1,5 px de los botones de trazo y de la firma del cliente).
fn bw<E: Styled>(mut e: E, w: f32) -> E {
    let l: AbsoluteLength = px(w).into();
    let s = e.style();
    s.border_widths.top = Some(l);
    s.border_widths.right = Some(l);
    s.border_widths.bottom = Some(l);
    s.border_widths.left = Some(l);
    e
}

/// Las medidas de la hoja que dependen de la ventana y del estilo.
#[derive(Clone, Copy)]
pub(crate) struct Paper {
    /// `--pad: clamp(22px, 5.4vw, 56px)`.
    pad: f32,
    accent: u32,
    clean: bool,
    classic: bool,
    mono: bool,
    /// Ancho de la ventana (los `clamp(…vw…)` de `sheet.css`).
    vw: f32,
    /// Ancho del contenido de la hoja (sin el relleno).
    inner: f32,
    /// Tamaño de letra de la hoja (15, o 14 la monoespaciada).
    base: f32,
}

impl Paper {
    /// `.is-soft`: `font-size: 0.93em`.
    fn soft(&self) -> f32 {
        self.base * 0.93
    }
}

/// `.sh-label`: 11 px, seminegrita, en versalitas, color tenue.
fn sh_label(text: &str) -> Div {
    div().mb(px(6.0)).text_color(hx(FAINT)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).child(text.to_uppercase())
}

/// `.sh-in:focus`: `inset 0 0 0 1.5px rgba(0, 113, 188, .35)`.
fn focus_ring() -> Vec<BoxShadow> {
    vec![BoxShadow { color: hxa(0x0071bc59), offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.5), inset: true }]
}

/// `.sh-in`: el ancho más 12 px (`margin: 0 -6px; padding: 3px 6px`), radio 8, azul muy suave al
/// pasar (5 %) y al escribir (7 % y el anillo).
fn sh_in(el: AnyElement, focused: bool) -> Div {
    let d = div().mx(px(-6.0)).px(px(6.0)).py(px(3.0)).rounded(px(8.0)).min_w(px(0.0)).child(el);
    if focused { d.bg(hxa(0x0071bc12)).shadow(focus_ring()) } else { d.hover(|s| s.bg(hxa(0x0071bc0d))) }
}

/// `.sh-in.is-mini`: 70 px (96 los nombres, `is-label`), `padding: 3px 7px`, fondo de banda.
fn sh_mini(el: AnyElement, focused: bool, w: f32) -> Div {
    let d = div().w(px(w)).flex_none().px(px(7.0)).py(px(3.0)).rounded(px(8.0)).bg(hx(BAND)).child(el);
    if focused { d.shadow(focus_ring()) } else { d }
}

/// `Del` (`.sh-del`): 26 px, redondo, banda y gris; rojo suave al pasar. Si no está `shown`,
/// aparece al pasar por su fila (`group`).
fn sh_del(id: impl Into<ElementId>, ico: IconName, shown: bool, group: &'static str) -> Stateful<Div> {
    let d = div()
        .id(id)
        .group("sh-del")
        .size(px(26.0))
        .mt(px(2.0))
        .flex_none()
        .rounded_full()
        .bg(hx(BAND))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(hx(0xfde4e2)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(ico, 14.0, hx(SOFT)).group_hover("sh-del", |s| s.text_color(hx(0xc9302c))));
    let d = d.ripple(hx(0xd92d20).opacity(0.18), 999.0);
    if shown { d } else { d.opacity(0.0).group_hover(group, |s| s.opacity(1.0)) }
}

/// `.sh-adj .sh-del`: 22 px, sin fondo, siempre a la vista.
fn sh_del_adj(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .group("sh-del")
        .size(px(22.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(hx(0xfde4e2)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(IconName::Xmark, 14.0, hx(SOFT)).group_hover("sh-del", |s| s.text_color(hx(0xc9302c))))
}

/// `.sh-add` (14 px, `8px 12px`, radio 12) y `.sh-chip` (13 px, `6px 11px`, radio 16); con
/// `dashed`, el trazo discontinuo de 1,5 px. Altos fijos para colgar sus menús debajo.
fn sh_button(id: impl Into<ElementId>, chip: bool, dashed: bool, ico: IconName, label: impl Into<SharedString>, chevron: bool) -> Stateful<Div> {
    let fg = if dashed { SOFT } else { INK };
    let mut b = div()
        .id(id)
        .group("sh-btn")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(hx(fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    b = if chip {
        b.h(px(if dashed { 34.0 } else { 31.0 })).px(px(11.0)).rounded(px(16.0)).text_size(px(13.0))
    } else {
        b.h(px(36.0)).px(px(12.0)).rounded(px(12.0)).text_size(px(14.0))
    };
    b = if dashed {
        bw(b, 1.5).border_dashed().border_color(hx(0xc8d0d7)).hover(|s| s.border_color(hx(SOFT)).text_color(hx(INK)))
    } else {
        b.bg(hx(BAND)).hover(|s| s.bg(hx(0xe7edf2)))
    };
    let tint = |i: IconName| icon(i, 15.0, hx(fg)).group_hover("sh-btn", |s| s.text_color(hx(INK)));
    b.child(tint(ico)).child(label.into()).when(chevron, |b| b.child(tint(IconName::ChevronDown)))
}

/// `.sh-unit`: el conmutador `%`/moneda y «del impuesto»/«de la base».
fn sh_unit(id: impl Into<ElementId>, label: impl Into<SharedString>, word: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(8.0))
        .bg(hx(BAND))
        .text_color(hx(INK))
        .text_size(px(13.0))
        .font_weight(if word { FontWeight::MEDIUM } else { FontWeight::SEMIBOLD })
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
}

/// `.sh-pick` (el `select` de la equivalencia): `padding: 3px 24px 3px 8px`, `#e8edf1`, flecha de 12.
fn sh_pick(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(25.0))
        .pl(px(8.0))
        .pr(px(6.0))
        .rounded(px(8.0))
        .bg(hx(0xe8edf1))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_color(hx(INK))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
        .child(icon(IconName::ChevronDown, 12.0, hx(SOFT)))
}

/// `.sh-row`: etiqueta y cifra a los lados (`padding: 6px 0`).
fn sh_row(label: impl IntoElement, amount: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(6.0))
        .child(label)
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(amount.into()))
}

/// Las columnas de `.sh-items-head` y `.sh-item`: `minmax(0, 1fr) 76px 128px 132px 28px`, hueco 12.
fn sh_cols(desc: impl IntoElement, qty: impl IntoElement, price: impl IntoElement, amount: impl IntoElement, del: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(div().flex_1().min_w(px(0.0)).child(desc))
        .child(div().w(px(76.0)).flex_none().child(qty))
        .child(div().w(px(128.0)).flex_none().child(price))
        .child(div().w(px(132.0)).flex_none().child(amount))
        .child(div().w(px(28.0)).flex_none().child(del))
}

/// `.sh-items-head`: de borde a borde de la hoja, con un toque del acento sobre la banda.
fn sh_items_head(paper: Paper, cells: [&str; 4]) -> Div {
    let right = |t: &str| div().text_right().child(t.to_uppercase());
    div()
        .mx(px(-paper.pad))
        .px(px(paper.pad))
        .py(px(12.0))
        .bg(mix(paper.accent, 0.06, BAND))
        .text_color(hx(SOFT))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(sh_cols(div().child(cells[0].to_uppercase()), right(cells[1]), right(cells[2]), right(cells[3]), div()))
}

/// `.sh-cover`: la franja de color de arriba (cielo o noche), con manchas desenfocadas.
fn sh_cover(kind: &str) -> Div {
    let blob = |top: Option<f32>, bottom: Option<f32>, left: Option<f32>, right: Option<f32>, w: f32, h: f32, color: u32, alpha: f32| {
        let c = hx(color);
        let mut b = div()
            .absolute()
            .w(relative(w))
            .h(relative(h))
            .rounded_full()
            .shadow(vec![BoxShadow { color: c.opacity(alpha), offset: point(px(0.0), px(0.0)), blur_radius: px(72.0), spread_radius: px(0.0), inset: false }]);
        if let Some(v) = top {
            b = b.top(relative(v));
        }
        if let Some(v) = bottom {
            b = b.bottom(relative(v));
        }
        if let Some(v) = left {
            b = b.left(relative(v));
        }
        if let Some(v) = right {
            b = b.right(relative(v));
        }
        b
    };
    let base = div().relative().w_full().h(px(132.0)).overflow_hidden();
    if kind == "deep" {
        base.bg(hx(0x15181c))
            .child(blob(Some(0.10), None, Some(0.04), None, 0.46, 0.70, 0x0e7f9a, 0.75))
            .child(blob(Some(0.30), None, None, Some(0.0), 0.44, 0.70, 0x2a54c9, 0.6))
            .child(blob(None, Some(-0.40), Some(0.36), None, 0.40, 0.70, 0x8e5bd6, 0.4))
    } else {
        base.bg(linear_gradient(180.0, linear_color_stop(hx(0xcfe9f8), 0.0), linear_color_stop(hx(0xfff8ec), 1.0)))
            .child(blob(Some(0.30), None, Some(-0.06), None, 0.46, 0.60, 0x86e6f2, 0.7))
            .child(blob(Some(0.20), None, None, Some(-0.08), 0.44, 0.60, 0x95bcff, 0.6))
            .child(blob(None, Some(-0.30), Some(0.30), None, 0.50, 0.70, 0xfff1cf, 1.0))
    }
}

/// `CURRENCIES[cur].sign`.
fn sign_of(code: &str) -> &str {
    match code {
        "USD" => "$",
        "EUR" => "€",
        "USDT" => "USDT",
        "VES" => "Bs",
        other => other,
    }
}

/// Lo que enseña un `<input type="date">` en español: «07/12/2026».
fn date_input_text(iso: &str) -> Option<String> {
    let d = iso.get(..10)?;
    let p: Vec<&str> = d.split('-').collect();
    (p.len() == 3 && p.iter().all(|x| !x.is_empty())).then(|| format!("{}/{}/{}", p[2], p[1], p[0]))
}

/// `stampText` de `negocio-sheet.js`: «7 de diciembre de 2026, 14:05» (hora local).
pub(crate) fn stamp_text(iso: &str) -> String {
    use chrono::{Datelike, Timelike};
    const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    match chrono::DateTime::parse_from_rfc3339(iso) {
        Ok(dt) => {
            let l = dt.with_timezone(&chrono::Local);
            format!("{} de {} de {}, {:02}:{:02}", l.day(), MONTHS[l.month0() as usize], l.year(), l.hour(), l.minute())
        }
        Err(_) => iso.to_string(),
    }
}

fn arr_mut<'a>(d: &'a mut Value, ptr: &str) -> Option<&'a mut Vec<Value>> {
    d.pointer_mut(ptr).and_then(Value::as_array_mut)
}

fn has_obj(doc: &Value, key: &str) -> bool {
    doc.get(key).is_some_and(Value::is_object)
}

/// Aviso de las imágenes: aquí todavía no se suben (se ven y se cambian en la web).

/// La cantidad con su unidad debajo («2 / horas») cuando la línea se cobra por unidad.
fn with_unit(field: impl IntoElement, item: &Value, qty: f64) -> Div {
    let unit = schwarck_core::catalog::unit_text(&ed::text_of(item.get("unit")), qty);
    let d = div().flex().flex_col().min_w(px(0.0)).child(field);
    if unit.is_empty() { d } else { d.child(div().text_right().text_size(px(11.0)).text_color(hx(FAINT)).child(unit)) }
}

/* ── La hoja ───────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// La imagen de la hoja (`storage://…`): su copia en este equipo, recortada para llenar su
    /// hueco; si todavía no está (se baja al abrir la hoja) o no es de Storage, el icono.
    fn sheet_image(&self, uri: &str, icon_px: f32, radius: f32) -> AnyElement {
        match crate::shared::photo_fill(self, uri, gpui::Corners::all(px(radius))) {
            Some(img) => img,
            None => icon(IconName::Picture, icon_px, hx(FAINT)).into_any_element(),
        }
    }

    /// `<article className="ng-sheet">`: la hoja entera, hasta 860 px, papel blanco con su sombra.
    pub(crate) fn render_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let doc = self.doc_edit.doc.clone();
        let st = doc.get("style").cloned().unwrap_or(Value::Null);
        let layout = ed::text_of(st.get("layout"));
        let font = ed::text_of(st.get("font"));
        let cover = ed::text_of(st.get("cover"));
        let accent = ed::accent_color(&ed::text_of(st.get("accent")));
        let vw = self.view_w;
        let pad = (vw * 0.054).clamp(22.0, 56.0);
        let sheet_w = self.doc_edit.sheet_w.get().clamp(320.0, 860.0);
        let mono = font == "mono";
        let clean = layout.is_empty() || layout == "clean";
        let paper = Paper { pad, accent, clean, classic: layout == "classic", mono, vw, inner: (sheet_w - pad * 2.0).max(200.0), base: if mono { 14.0 } else { 15.0 } };
        let kind = ed::text_of(doc.get("type"));
        let proposal = kind == "proposal";
        let receipt = kind == "receipt";

        let logo_url = ed::text_of(self.doc_edit.settings.get("logo"));
        let logo_sz = ed::number_of(st.get("logoSize")).filter(|v| *v > 0.0).unwrap_or(46.0) as f32;
        let logo_el = crate::negocio_view::logo_view(self, &logo_url, if clean { logo_sz.clamp(36.0, 68.0) } else { logo_sz.clamp(24.0, 96.0) });
        let mut body = div().p(px(pad)).flex().flex_col();
        if clean {
            let num = ed::text_of(doc.get("number"));
            let shown_num = if num.is_empty() { "Se numera al guardar".to_string() } else { num };
            let biz_name = ed::text_of(doc.pointer("/from/name"));
            let initial = ed::initials(if biz_name.is_empty() { "S" } else { &biz_name });
            if proposal {
                let title_el = self.sh_proposal_title_clean(paper, window, cx).into_any_element();
                body = body.child(paper_clean_header_with(Some("Propuesta"), title_el, shown_num, logo_el, initial, logo_sz));
            } else {
                body = body.child(paper_clean_header(
                    crate::doc_editor::title_of(&kind).to_uppercase(),
                    shown_num,
                    paper.accent,
                    logo_el,
                    initial,
                    logo_sz,
                ));
            }
        } else {
            body = body.child(sh_top(&doc, logo_el));
            body = body.child(if proposal { self.sh_proposal_title(paper, window, cx) } else { sh_title(&kind, paper) });
        }
        body = body.child(self.sh_parties(paper, window, cx));
        if proposal {
            body = body.children(self.sh_blocks(paper, window, cx));
        } else if receipt {
            body = body.child(self.sh_receipt_lines(paper, window, cx));
            body = body.child(self.sh_foot(paper, window, cx));
        } else {
            let blocks = doc.get("blocks").and_then(Value::as_array).cloned().unwrap_or_default();
            let block_count = blocks.len();
            for key in ed::doc_body_order(&doc) {
                match key.as_str() {
                    "items" => body = body.child(self.sh_lines(paper, window, cx)),
                    "payment_totals" => body = body.child(self.sh_foot(paper, window, cx)),
                    other => {
                        if let Some(bid) = other.strip_prefix("block:")
                            && let Some((idx, blk)) = blocks.iter().enumerate().find(|(_, b)| ed::text_of(b.get("id")) == bid)
                        {
                            body = body.child(self.sh_block(paper, idx, block_count, blk, window, cx));
                        }
                    }
                }
            }
        }
        for key in ed::doc_footer_order(&doc) {
            if key == "notes" {
                let (notes, nf) = self.ed_input_styled("/notes", EdKind::Area, "Nota para el cliente (opcional)", SOFT, false, window, cx);
                body = body.child(sh_in(notes, nf).mt(px(34.0)));
            } else if key == "sections" && !receipt {
                body = body.child(self.sh_sections(paper, window, cx));
            }
        }
        body = body.children(sh_accept(self, &doc));

        let sw = self.doc_edit.sheet_w.clone();
        let mut sheet = div()
            .relative()
            .w_full()
            .max_w(px(860.0))
            .rounded(px(22.0))
            .bg(hx(WHITE))
            .overflow_hidden()
            .text_color(hx(INK))
            .text_size(px(paper.base))
            .line_height(relative(1.45))
            .shadow(vec![
                BoxShadow { color: hsla_rgba(15, 45, 70, 0.35), offset: point(px(0.0), px(30.0)), blur_radius: px(60.0), spread_radius: px(-30.0), inset: false },
                BoxShadow { color: hsla_rgba(15, 45, 70, 0.06), offset: point(px(0.0), px(2.0)), blur_radius: px(10.0), spread_radius: px(0.0), inset: false },
            ])
            .child(canvas(move |b, _w, _cx| sw.set(f32::from(b.size.width)), |_, _, _, _| {}).absolute().size_full());
        if mono {
            sheet = sheet.font_family("Consolas");
        }
        if !cover.is_empty() && cover != "none" {
            sheet = sheet.child(sh_cover(&cover));
        }
        sheet.child(body).into_any_element()
    }

    /// Un campo plano de texto sobre la hoja (`Flat` / `FlatArea`), ya con su caja `.sh-in`.
    fn sh_flat(&mut self, ptr: &str, kind: EdKind, ph: &str, fg: u32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (el, f) = self.ed_input_styled(ptr, kind, ph, fg, false, window, cx);
        sh_in(el, f)
    }

    /// `Flat` en negrita (`is-strong`).
    fn sh_strong(&mut self, ptr: &str, ph: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.sh_flat(ptr, EdKind::Text, ph, INK, window, cx).font_weight(FontWeight::SEMIBOLD)
    }

    /// `FlatArea is-soft`: gris y un poco más pequeño.
    fn sh_soft(&mut self, paper: Paper, ptr: &str, kind: EdKind, ph: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.sh_flat(ptr, kind, ph, SOFT, window, cx).text_size(px(paper.soft()))
    }

    /// `NumIn` pequeño (`is-mini`) de los ajustes del total.
    fn sh_num_mini(&mut self, ptr: &str, kind: EdKind, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (el, f) = self.ed_input_styled(ptr, kind, "", INK, false, window, cx);
        sh_mini(el, f, 70.0)
    }

    /// `Flat is-mini is-label`: el nombre del impuesto o del cargo.
    fn sh_label_mini(&mut self, ptr: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (el, f) = self.ed_input_styled(ptr, EdKind::Text, "", INK, false, window, cx);
        sh_mini(el, f, 96.0)
    }

    /// Título editable de una propuesta en la cabecera limpia (proporcionado al lado del logo).
    fn sh_proposal_title_clean(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (el, f) = self.ed_input_styled("/title", EdKind::Area, "Título de la propuesta", paper.accent, false, window, cx);
        sh_in(el, f)
            .text_size(px(26.0))
            .font_weight(if paper.mono { FontWeight::BOLD } else { FontWeight::EXTRA_BOLD })
            .line_height(relative(1.16))
    }

    /// El título de una propuesta (`FlatArea.sh-proposal-title`): grande y en el color del acento.
    fn sh_proposal_title(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (el, f) = self.ed_input_styled("/title", EdKind::Area, "Título de la propuesta", paper.accent, false, window, cx);
        sh_in(el, f)
            .mt(px(22.0))
            .mb(px(30.0))
            .text_size(px((paper.vw * 0.06).clamp(34.0, 56.0)))
            .font_weight(if paper.mono { FontWeight::BOLD } else { FontWeight::EXTRA_BOLD })
            .line_height(relative(1.08))
    }

    /// `parties()`: de quién, para quién y las fechas.
    fn sh_parties(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let doc = self.doc_edit.doc.clone();
        let kind = ed::text_of(doc.get("type"));
        let signable = ed::is_signable(&doc);
        let receipt = kind == "receipt";

        let underlined = paper.clean;
        let mut from = div().flex_1().min_w(px(0.0)).flex().flex_col().child(sh_label("De"));
        from = from.child(paper_underlined_field(self.sh_strong("/from/name", "Tu nombre o empresa", window, cx).into_any_element(), underlined));
        for (key, ph) in [("taxId", "RIF o cédula"), ("email", "Correo"), ("phone", "Teléfono"), ("website", "Web")] {
            from = from.child(paper_underlined_field(
                self.sh_flat(&format!("/from/{key}"), EdKind::Text, ph, INK, window, cx).text_size(px(paper.soft())).line_height(relative(1.38)).into_any_element(),
                underlined,
            ));
        }
        from = from.child(paper_underlined_field(
            self.sh_flat("/from/address", EdKind::Area, "Dirección", SOFT, window, cx).text_size(px(paper.soft())).line_height(relative(1.38)).into_any_element(),
            underlined,
        ));
        let from_extras = doc.pointer("/from/extraFields").and_then(Value::as_array).cloned().unwrap_or_default();
        for (idx, _) in from_extras.iter().enumerate() {
            let k = self.sh_flat(&format!("/from/extraFields/{idx}/label"), EdKind::Text, "Etiqueta", SOFT, window, cx).into_any_element();
            let v = self.sh_flat(&format!("/from/extraFields/{idx}/value"), EdKind::Text, "Valor", INK, window, cx).into_any_element();
            let x = sh_del_adj(ElementId::Name(format!("sh-fex-x-{idx}").into()))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.ed_change(cx, move |d, _| {
                        if let Some(a) = arr_mut(d, "/from/extraFields")
                            && idx < a.len()
                        {
                            a.remove(idx);
                        }
                    });
                }))
                .into_any_element();
            from = from.child(paper_extra_kv_row(k, v, x));
        }
        if !receipt {
            from = from.child(
                sh_button("sh-from-add-field", true, true, IconName::Plus, "Añadir campo", false)
                    .mt_auto()
                    .self_start()
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.ed_change(cx, |d, _| {
                            if !d.pointer("/from/extraFields").is_some_and(Value::is_array) {
                                d["from"]["extraFields"] = json!([]);
                            }
                            if let Some(a) = arr_mut(d, "/from/extraFields") {
                                a.push(json!({ "id": ed::uid(), "label": "", "value": "" }));
                            }
                        });
                    })),
            );
        }

        let to_label = if signable {
            "Preparada para"
        } else if receipt {
            "Recibido de"
        } else {
            "Facturar a"
        };
        let mut to = div().flex_1().min_w(px(0.0)).flex().flex_col().child(sh_label(to_label));
        to = to.child(paper_underlined_field(self.sh_strong("/customer/name", "Nombre del cliente", window, cx).into_any_element(), underlined));
        for (key, ph) in [("company", "Empresa"), ("taxId", "RIF, cédula o NIF"), ("email", "Correo"), ("phone", "Teléfono")] {
            to = to.child(paper_underlined_field(
                self.sh_flat(&format!("/customer/{key}"), EdKind::Text, ph, INK, window, cx).text_size(px(paper.soft())).line_height(relative(1.38)).into_any_element(),
                underlined,
            ));
        }
        to = to.child(paper_underlined_field(
            self.sh_flat("/customer/address", EdKind::Area, "Dirección", SOFT, window, cx).text_size(px(paper.soft())).line_height(relative(1.38)).into_any_element(),
            underlined,
        ));
        let to_extras = doc.pointer("/customer/extraFields").and_then(Value::as_array).cloned().unwrap_or_default();
        for (idx, _) in to_extras.iter().enumerate() {
            let k = self.sh_flat(&format!("/customer/extraFields/{idx}/label"), EdKind::Text, "Etiqueta", SOFT, window, cx).into_any_element();
            let v = self.sh_flat(&format!("/customer/extraFields/{idx}/value"), EdKind::Text, "Valor", INK, window, cx).into_any_element();
            let x = sh_del_adj(ElementId::Name(format!("sh-cex-x-{idx}").into()))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.ed_change(cx, move |d, _| {
                        if let Some(a) = arr_mut(d, "/customer/extraFields")
                            && idx < a.len()
                        {
                            a.remove(idx);
                        }
                    });
                }))
                .into_any_element();
            to = to.child(paper_extra_kv_row(k, v, x));
        }
        if !receipt {
            to = to.child(
                sh_button("sh-to-add-field", true, true, IconName::Plus, "Añadir campo", false)
                    .mt_auto()
                    .self_start()
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.ed_change(cx, |d, _| {
                            if !d.pointer("/customer/extraFields").is_some_and(Value::is_array) {
                                d["customer"]["extraFields"] = json!([]);
                            }
                            if let Some(a) = arr_mut(d, "/customer/extraFields") {
                                a.push(json!({ "id": ed::uid(), "label": "", "value": "" }));
                            }
                        });
                    })),
            );
        }

        let mut dates = div().flex_none().flex().flex_col().items_end().text_right();
        dates = dates.child(sh_label(if receipt { "Fecha del pago" } else { "Emisión" })).child(self.sh_date("issueDate", cx));
        if kind == "invoice" {
            dates = dates.child(sh_label("Vence").mt(px(14.0))).child(self.sh_date("dueDate", cx));
            let has_supply = !ed::text_of(doc.get("supplyDate")).is_empty();
            if has_supply {
                dates = dates
                    .child(
                        inline_row(
                            Space::Xs,
                            vec![
                                sh_label("Entrega").mb(px(0.0)).into_any_element(),
                                sh_del_adj("sh-supply-x")
                                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["supplyDate"] = json!(""))))
                                    .into_any_element(),
                            ],
                        )
                        .mt(px(14.0)),
                    )
                    .child(self.sh_date("supplyDate", cx));
            } else {
                dates = dates.child(
                    sh_button("sh-add-supply", true, true, IconName::Plus, "Fecha de entrega", false)
                        .mt(px(12.0))
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            let issue = ed::text_of(this.doc_edit.doc.get("issueDate"));
                            let fallback = if issue.is_empty() { forms::local_today() } else { issue };
                            this.ed_change(cx, move |d, _| d["supplyDate"] = json!(fallback));
                        })),
                );
            }
        }
        if signable {
            dates = dates.child(sh_label("Válida hasta").mt(px(14.0))).child(self.sh_date("validUntil", cx));
        }
        let inv = ed::text_of(doc.get("invoiceNumber"));
        if receipt && !inv.is_empty() {
            dates = dates.child(sh_label("Factura").mt(px(14.0))).child(div().py(px(3.0)).font_weight(FontWeight::MEDIUM).child(inv));
        }
        paper_parties_row(from.gap_token(Space::Xs), to.gap_token(Space::Xs), dates)
    }

    /// `DateIn`: la fecha como la enseña el campo de fecha del navegador, con su calendario.
    fn sh_date(&mut self, field: &'static str, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let iso = self.doc_edit.text(&format!("/{field}"));
        let open = self.doc_edit.menu == Some(EdMenu::Date(field));
        let shown = date_input_text(&iso);
        let trigger = div()
            .id(ElementId::Name(format!("sh-date-{field}").into()))
            .min_w(px(150.0))
            .mx(px(-6.0))
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .map(|d| if open { d.bg(hxa(0x0071bc12)).shadow(focus_ring()) } else { d.hover(|s| s.bg(hxa(0x0071bc0d))) })
            .child(
                div()
                    .text_color(hx(if shown.is_some() { INK } else { PLACEHOLDER }))
                    .whitespace_nowrap()
                    .child(shown.unwrap_or_else(|| "dd/mm/aaaa".into())),
            )
            .child(icon(IconName::Calendar, 14.0, hx(INK)).opacity(0.45))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Date(field), cx))).pressable(None, 8.0, p);
        let mut wrap = div().relative().child(trigger);
        if open {
            let (y, m) = self.doc_edit.cal;
            let today = forms::local_today();
            let cells: Vec<AnyElement> = calendar_month_days(y, m)
                .into_iter()
                .enumerate()
                .map(|(i, d)| {
                    let day = d.iso();
                    let mut cell = hero_calendar_cell(ElementId::Name(format!("sh-cal-{field}-{i}").into()), d, day == iso, day == today, p);
                    if !d.outside {
                        cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.ed_close_menu(cx);
                            set_path(&mut this.doc_edit.doc, &format!("/{field}"), json!(day.clone()));
                            this.ed_touch(cx);
                        }));
                    }
                    cell.into_any_element()
                })
                .collect();
            let prev = hero_calendar_nav(ElementId::Name(format!("sh-cal-prev-{field}").into()), true, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.doc_edit.cal = step_month(this.doc_edit.cal.0, this.doc_edit.cal.1, -1);
                    cx.notify();
                }))
                .into_any_element();
            let next = hero_calendar_nav(ElementId::Name(format!("sh-cal-next-{field}").into()), false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.doc_edit.cal = step_month(this.doc_edit.cal.0, this.doc_edit.cal.1, 1);
                    cx.notify();
                }))
                .into_any_element();
            let panel = div()
                .p(px(12.0))
                .rounded(px(20.0))
                .bg(p.overlay)
                .shadow(p.overlay_shadow())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .text_color(p.fg)
                .child(hero_calendar(y, m, prev, next, cells, p));
            wrap = wrap.child(ed_float(&format!("date-{field}"), self.doc_edit.menu_seq, 28.0, 4.0, true, panel));
        }
        wrap
    }

    /* ── Líneas ── */

    /// `Lines`: cada línea con su foto, su asa (arrastrar para mover, tocar para el menú) y su `Del`.
    fn sh_lines(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        let doc = self.doc_edit.doc.clone();
        let cur = ed::text_of(doc.get("currency"));
        let items = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let n = items.len();
        let ver = self.doc_edit.ver;
        let seq = self.doc_edit.menu_seq;
        let dragging = self.doc_edit.drag.filter(|d| d.2).map(|d| d.0);
        let drop_at = self.doc_edit.drop_at.filter(|_| dragging.is_some());
        let drop_line = || div().h(px(3.0)).my(px(-1.0)).rounded(px(2.0)).bg(hx(BLUE));
        let handle_left = -paper.pad.min(34.0);

        let mut sec = div()
            .id("sh-items")
            .relative()
            .flex()
            .flex_col()
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, cx| this.sh_drag_move(f32::from(ev.position.y), cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _ev: &MouseUpEvent, _w, cx| this.sh_drop(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _ev: &MouseUpEvent, _w, cx| this.sh_drop(cx)))
            .child(sh_items_head(paper, ["Descripción", "Cant.", "Precio", "Importe"]));

        for (i, item) in items.iter().enumerate() {
            if drop_at == Some(i) {
                sec = sec.child(drop_line());
            }
            let base = format!("/items/{i}");
            let image = ed::text_of(item.get("image"));
            let qty = ed::number_of(item.get("qty")).unwrap_or(0.0);
            let price = ed::number_of(item.get("price")).unwrap_or(0.0);

            let name = self.sh_strong(&format!("{base}/name"), "Concepto", window, cx);
            let detail = self.sh_soft(paper, &format!("{base}/description"), EdKind::Area, "Detalle (opcional)", window, cx);
            let (qty_el, qf) = self.ed_input_styled(&format!("{base}/qty"), EdKind::Whole, "", INK, false, window, cx);
            let (price_el, pf) = self.ed_input_styled(&format!("{base}/price"), EdKind::Amount, "", INK, false, window, cx);

            let fields = div().flex_1().min_w(px(0.0)).flex().flex_col().child(name).child(detail);
            let desc = if image.is_empty() {
                div().flex().flex_col().min_w(px(0.0)).child(fields)
            } else {
                // La imagen de la línea: su copia en este equipo (mientras baja, la banda y un icono).
                let media = div()
                    .relative()
                    .size(px(56.0))
                    .flex_none()
                    .rounded(px(12.0))
                    .overflow_hidden()
                    .bg(hx(BAND))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.sheet_image(&image, 20.0, 12.0))
                    .child(
                        div()
                            .id(ElementId::Name(format!("sh-media-x-{ver}-{i}").into()))
                            .absolute()
                            .top(px(3.0))
                            .right(px(3.0))
                            .size(px(20.0))
                            .rounded_full()
                            .bg(hxa(0x0f141999))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .opacity(0.0)
                            .group_hover("sh-item", |s| s.opacity(1.0))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(icon(IconName::Xmark, 12.0, hx(WHITE)))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.ed_change(cx, move |d, _| set_path(d, &format!("/items/{i}/image"), json!("")));
                            })).pressable(None, 999.0, p),
                    );
                div().flex().items_start().gap(px(12.0)).min_w(px(0.0)).child(media).child(fields)
            };

            // El asa: arrastrar mueve la línea; tocarla abre sus opciones.
            let line_open = self.doc_edit.menu == Some(EdMenu::Line(i));
            let mut handle = div().absolute().top(px(16.0)).left(px(handle_left)).w(px(22.0)).h(px(26.0)).child(
                div()
                    .id(ElementId::Name(format!("sh-handle-{ver}-{i}").into()))
                    .size_full()
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_grab()
                    .group("sh-handle")
                    .map(|d| if line_open { d.opacity(1.0).bg(hx(BAND)) } else { d.opacity(0.0).group_hover("sh-item", |s| s.opacity(1.0)) })
                    .hover(|s| s.bg(hx(BAND)))
                    .child(icon(IconName::Grip, 15.0, hx(FAINT)).group_hover("sh-handle", |s| s.text_color(hx(INK))))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.doc_edit.drag = Some((i, f32::from(ev.position.y), false));
                            this.doc_edit.drop_at = None;
                        }),
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        if matches!(this.doc_edit.drag, Some((_, _, true))) {
                            return;
                        }
                        this.doc_edit.drag = None;
                        this.ed_toggle_menu(EdMenu::Line(i), cx);
                    })),
            );
            if line_open {
                handle = handle.child(ed_float("line", seq, 26.0, 4.0, false, ed_menu_panel(208.0, self.sh_line_menu(i, item, n, cx), p)));
            }

            let amount = div()
                .py(px(3.0))
                .text_right()
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(money(qty * price, &cur));
            let del = sh_del(ElementId::Name(format!("sh-del-{ver}-{i}").into()), IconName::Xmark, false, "sh-item").on_click(cx.listener(move |this, _ev, _w, cx| {
                this.ed_change(cx, move |d, _| {
                    if let Some(a) = arr_mut(d, "/items")
                        && i < a.len()
                    {
                        a.remove(i);
                    }
                });
            }));
            let rb = self.doc_edit.row_bounds.clone();
            let row = div()
                .relative()
                .group("sh-item")
                .py(px(14.0))
                .border_b_1()
                .border_color(hx(LINE))
                .when(dragging == Some(i), |d| d.opacity(0.35))
                .child(
                    canvas(
                        move |b, _w, _cx| {
                            rb.borrow_mut().insert(i, b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(sh_cols(desc, with_unit(sh_in(qty_el, qf), item, qty), sh_in(price_el, pf), amount, del))
                .child(handle);
            sec = sec.child(row);
        }
        if drop_at == Some(n) {
            sec = sec.child(drop_line());
        }

        let pick_open = self.doc_edit.pick == Some(EdPick::Catalog);
        let mut catalog = div().relative().flex_none().child(
            sh_button("sh-add-catalog", false, false, IconName::Box, "Del catálogo", false).on_click(cx.listener(|this, _ev, w, cx| this.ed_open_pick(EdPick::Catalog, w, cx))),
        );
        if pick_open {
            catalog = catalog.child(self.ed_picker(EdPick::Catalog, 36.0, cx));
        }
        let hours_open = self.doc_edit.pick == Some(EdPick::Hours);
        let mut hours_btn = div().relative().flex_none().child(
            sh_button("sh-add-hours", false, false, IconName::Clock, "Desde horas", false).on_click(cx.listener(|this, _ev, w, cx| this.ed_open_pick(EdPick::Hours, w, cx))),
        );
        if hours_open {
            hours_btn = hours_btn.child(self.ed_picker(EdPick::Hours, 36.0, cx));
        }
        sec.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .mt(px(14.0))
                .child(sh_button("sh-add-line", false, false, IconName::Plus, "Añadir línea", false).on_click(cx.listener(|this, _ev, _w, cx| this.ed_add_item(None, cx))))
                .child(catalog)
                .child(hours_btn),
        )
        .into_any_element()
    }

    /// Mientras se arrastra una línea por su asa: dónde caería (`indexAt`).
    fn sh_drag_move(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some((from, y0, moved)) = self.doc_edit.drag else { return };
        if !moved && (y - y0).abs() < 4.0 {
            return;
        }
        let n = self.doc_edit.doc.get("items").and_then(Value::as_array).map_or(0, Vec::len);
        let mut to = n;
        {
            let rows = self.doc_edit.row_bounds.borrow();
            for i in 0..n {
                if i == from {
                    continue;
                }
                if let Some(b) = rows.get(&i)
                    && y < f32::from(b.origin.y) + f32::from(b.size.height) / 2.0
                {
                    to = i;
                    break;
                }
            }
        }
        self.doc_edit.drag = Some((from, y0, true));
        self.doc_edit.drop_at = Some(to);
        cx.notify();
    }

    /// `onDrop`: la línea va delante de la que estaba en ese sitio (o al final).
    fn sh_drop(&mut self, cx: &mut Context<Self>) {
        let Some((from, _, moved)) = self.doc_edit.drag.take() else { return };
        let to = self.doc_edit.drop_at.take();
        let (true, Some(to)) = (moved, to) else {
            cx.notify();
            return;
        };
        self.ed_change(cx, move |d, _| {
            let Some(items) = arr_mut(d, "/items") else { return };
            if from >= items.len() {
                return;
            }
            let item = items[from].clone();
            let id = ed::text_of(item.get("id"));
            let next_id = items.get(to).map(|x| ed::text_of(x.get("id")));
            if next_id.as_deref() == Some(id.as_str()) {
                return;
            }
            items.remove(from);
            let at = next_id.and_then(|nid| items.iter().position(|x| ed::text_of(x.get("id")) == nid)).unwrap_or(items.len());
            items.insert(at, item);
        });
    }

    /// `lineMenu`: imagen, duplicar, subir, bajar, guardar en el catálogo y quitar.
    fn sh_line_menu(&mut self, i: usize, item: &Value, n: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.theme.palette();
        let has_image = !ed::text_of(item.get("image")).is_empty();
        let named = !ed::text_of(item.get("name")).trim().is_empty();
        let mut out: Vec<AnyElement> = Vec::new();
        out.push(
            ed_item("sh-lm-image", Some(IconName::Picture), if has_image { "Cambiar la imagen" } else { "Poner una imagen" }, None, false, false, p)
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.ed_close_menu(cx);
                    this.ed_pick_image(format!("/items/{i}/image"), window, cx);
                }))
                .into_any_element(),
        );
        if has_image {
            out.push(
                ed_item("sh-lm-noimage", Some(IconName::Xmark), "Quitar la imagen", None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, move |d, _| set_path(d, &format!("/items/{i}/image"), json!("")))))
                    .into_any_element(),
            );
        }
        out.push(
            ed_item("sh-lm-dup", Some(IconName::Copy), "Duplicar línea", None, false, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.ed_change(cx, move |d, _| {
                        if let Some(a) = arr_mut(d, "/items")
                            && let Some(src) = a.get(i).cloned()
                        {
                            let mut copy = src;
                            copy["id"] = json!(ed::uid());
                            a.insert(i + 1, copy);
                        }
                    })
                }))
                .into_any_element(),
        );
        let mv = move |to: usize| {
            move |d: &mut Value, _: &ed::Settings| {
                if let Some(a) = arr_mut(d, "/items")
                    && i < a.len()
                    && to < a.len()
                {
                    let it = a.remove(i);
                    a.insert(to, it);
                }
            }
        };
        let up = ed_item("sh-lm-up", Some(IconName::ArrowUp), "Subir", None, false, i == 0, p);
        out.push(if i == 0 { up.into_any_element() } else { up.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, mv(i - 1)))).into_any_element() });
        let last = i + 1 >= n;
        let down = ed_item("sh-lm-down", Some(IconName::ArrowDown), "Bajar", None, false, last, p);
        out.push(if last { down.into_any_element() } else { down.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, mv(i + 1)))).into_any_element() });
        let it = item.clone();
        let save = ed_item("sh-lm-catalog", Some(IconName::Box), "Guardar en el catálogo", None, false, !named, p);
        out.push(if named {
            save.on_click(cx.listener(move |this, _ev, w, cx| {
                let cur = this.doc_edit.text("/currency");
                let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
                v.insert("name", ed::text_of(it.get("name")));
                v.insert("description", ed::text_of(it.get("description")));
                v.insert("price", forms::amount_text_es(ed::number_of(it.get("price")).unwrap_or(0.0)));
                v.insert("currency", cur);
                v.insert("image", ed::text_of(it.get("image")));
                v.insert("unit", ed::text_of(it.get("unit")));
                v.insert("__tax", this.tax_label());
                this.ed_open_form(ModalKind::NewCatalogItem, AfterForm::CatalogSave, Some(v), w, cx);
            }))
            .into_any_element()
        } else {
            save.into_any_element()
        });
        out.push(ed_sep(p));
        out.push(
            ed_item("sh-lm-remove", Some(IconName::TrashBin), "Quitar línea", None, true, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.ed_change(cx, move |d, _| {
                        if let Some(a) = arr_mut(d, "/items")
                            && i < a.len()
                        {
                            a.remove(i);
                        }
                    })
                }))
                .into_any_element(),
        );
        out
    }

    /// `receiptLines()`: las líneas de un recibo (concepto, referencia e importe).
    fn sh_receipt_lines(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let doc = self.doc_edit.doc.clone();
        let cur = ed::text_of(doc.get("currency"));
        let items = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut sec = div().flex().flex_col().child(sh_items_head(paper, ["Concepto", "", "", "Importe"]));
        for (i, item) in items.iter().enumerate() {
            let name = self.sh_strong(&format!("/items/{i}/name"), "", window, cx);
            let reference = self.sh_soft(paper, &format!("/items/{i}/description"), EdKind::Area, "Referencia (opcional)", window, cx);
            let amount = div()
                .py(px(3.0))
                .text_right()
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(money(ed::number_of(item.get("price")).unwrap_or(0.0), &cur));
            sec = sec.child(
                div()
                    .py(px(14.0))
                    .border_b_1()
                    .border_color(hx(LINE))
                    .child(sh_cols(div().flex().flex_col().min_w(px(0.0)).child(name).child(reference), div(), div(), amount, div())),
            );
        }
        sec.into_any_element()
    }

    /* ── Pie: forma de cobro y totales ── */

    /// `foot()`: los datos de pago a la izquierda y los totales (hasta 350 px) a la derecha.
    fn sh_foot(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let pay = self.sh_pay(paper, window, cx);
        let totals = self.sh_totals(paper, window, cx);
        div().flex().items_start().gap(px(40.0)).mt(px(32.0)).child(pay).child(totals)
    }

    /// `payBlock()`: la forma de cobro (o, en un recibo, cómo se pagó y lo que queda).
    fn sh_pay(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let doc = self.doc_edit.doc.clone();
        let cur = ed::text_of(doc.get("currency"));
        let col = div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(4.0));
        if ed::text_of(doc.get("type")) == "receipt" {
            let method = ed::text_of(doc.get("method"));
            let mut col = col.child(sh_label("Forma de pago")).child(
                div().py(px(3.0)).font_weight(FontWeight::SEMIBOLD).child(if method.is_empty() { "Sin indicar".to_string() } else { method }),
            );
            if let Some(b) = doc.get("balanceAfter").filter(|v| !v.is_null()) {
                col = col
                    .child(sh_label("Saldo pendiente de la factura").mt(px(12.0)))
                    .child(div().py(px(3.0)).font_weight(FontWeight::MEDIUM).child(money(ed::number_of(Some(b)).unwrap_or(0.0), &cur)));
            }
            return col;
        }
        let payment = doc.get("payment").filter(|v| v.is_object()).cloned();
        let cur_method = payment.as_ref().map(|x| ed::text_of(x.get("method"))).unwrap_or_default();
        let cur_name = payment
            .as_ref()
            .map(|x| {
                let n = ed::text_of(x.get("name"));
                if n.is_empty() { ed::method_label(&cur_method).to_string() } else { n }
            })
            .unwrap_or_else(|| "Elegir método de pago".to_string());
        let open = self.doc_edit.menu == Some(EdMenu::Pay);
        let trigger_btn = div()
            .id("sh-pay-chip")
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(12.0))
            .bg(hx(BAND))
            .hover(|s| s.bg(hx(0xe7edf2)))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(hx(INK))
            .child(if payment.is_some() {
                payment_method_badge(&cur_method, ed::method_accent_hex(&cur_method), 20.0).into_any_element()
            } else {
                icon(IconName::Wallet, 15.0, hx(SOFT)).into_any_element()
            })
            .child(cur_name)
            .child(icon(IconName::ChevronDown, 13.0, hx(SOFT)))
            .on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Pay, cx)));
        let mut chip = div().relative().flex_none().mb(px(6.0)).child(trigger_btn);
        if open {
            let selected = payment.as_ref().map(|x| ed::text_of(x.get("templateId"))).unwrap_or_default();
            let tps = self.snapshot.pay_templates.clone();
            let mut items: Vec<AnyElement> = Vec::new();
            for (k, tp) in tps.iter().enumerate() {
                let sel = !selected.is_empty() && tp.id == selected;
                let label = if tp.name.is_empty() { ed::method_label(&tp.method).to_string() } else { tp.name.clone() };
                let tp = tp.clone();
                let badge = payment_method_badge(&tp.method, ed::method_accent_hex(&tp.method), 22.0).into_any_element();
                items.push(
                    ed_item_rich(ElementId::Name(format!("sh-pm-{k}").into()), Some(badge), label, Some("Guardada".into()), Some(sel), false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            let snap = ed::snapshot_payment(Some(&tp));
                            this.ed_change(cx, move |d, _| d["payment"] = snap);
                        }))
                        .into_any_element(),
                );
            }
            if !tps.is_empty() {
                items.push(ed_sep(p));
            }
            for &(mkey, mlabel, _) in ed::METHODS {
                let sel = selected.is_empty() && cur_method == mkey;
                let badge = payment_method_badge(mkey, ed::method_accent_hex(mkey), 22.0).into_any_element();
                items.push(
                    ed_item_rich(ElementId::Name(format!("sh-pmd-{mkey}").into()), Some(badge), mlabel, None, Some(sel), false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            let snap = ed::payment_from_method(mkey);
                            this.ed_change(cx, move |d, _| d["payment"] = snap);
                        }))
                        .into_any_element(),
                );
            }
            items.push(ed_sep(p));
            items.push(
                ed_item("sh-pm-new", Some(IconName::Plus), "Nueva forma de cobro guardada", None, false, false, p)
                    .on_click(cx.listener(|this, _ev, w, cx| this.ed_open_form(ModalKind::NewPayTemplate, AfterForm::PayTemplate, None, w, cx)))
                    .into_any_element(),
            );
            if payment.is_some() {
                items.push(
                    ed_item("sh-pm-none", Some(IconName::Xmark), "Sin datos de pago", None, false, false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["payment"] = Value::Null)))
                        .into_any_element(),
                );
            }
            chip = chip.child(ed_float("pay", self.doc_edit.menu_seq, 34.0, 4.0, false, ed_menu_panel(244.0, items, p)));
        }
        let mut col = col.child(sh_label("Datos de pago")).child(div().flex().child(chip));
        let Some(pay) = payment else { return col };

        let method = ed::method_label(&ed::text_of(pay.get("method")));
        col = col.child(self.sh_strong("/payment/name", method, window, cx));
        let fields = pay.get("fields").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut kv = div().mt(px(2.0)).flex().flex_col();
        for (i, _) in fields.iter().enumerate() {
            let dt = self.sh_flat(&format!("/payment/fields/{i}/label"), EdKind::Text, "Campo", SOFT, window, cx);
            let dd = self.sh_flat(&format!("/payment/fields/{i}/value"), EdKind::Text, "Detalle", INK, window, cx);
            let rm = sh_del_adj(ElementId::Name(format!("sh-pf-x-{i}").into()))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.ed_change(cx, move |d, _| {
                        if let Some(a) = arr_mut(d, "/payment/fields")
                            && i < a.len()
                        {
                            a.remove(i);
                        }
                    });
                }));
            kv = kv.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().w(px(120.0)).min_w(px(76.0)).flex_none().child(dt))
                    .child(div().flex_1().min_w(px(0.0)).child(dd))
                    .child(rm),
            );
        }
        col = col.child(kv);
        col = col.child(
            inline_row(
                Space::S,
                vec![
                    sh_button("sh-pay-add-field", true, true, IconName::Plus, "Añadir campo", false)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.ed_change(cx, |d, _| {
                                if !d.pointer("/payment/fields").is_some_and(Value::is_array) {
                                    d["payment"]["fields"] = json!([]);
                                }
                                if let Some(a) = arr_mut(d, "/payment/fields") {
                                    a.push(json!({ "label": "", "value": "" }));
                                }
                            });
                        }))
                        .into_any_element(),
                ],
            )
            .mt(px(6.0)),
        );
        col = col.child(self.sh_flat("/payment/link", EdKind::Text, "Enlace de pago (opcional): https://…", BLUE, window, cx).mt(px(6.0)).text_size(px(13.0)));
        let link = ed::safe_link(&ed::text_of(pay.get("link")));
        if !link.is_empty() {
            // `sh-qr-box`: el botón «Pagar en línea» con el color del acento (el QR no se dibuja aquí).
            let url = link.clone();
            col = col.child(
                div().mt(px(12.0)).flex().child(
                    div()
                        .id("sh-paybtn")
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(px(20.0))
                        .bg(hx(paper.accent))
                        .text_color(hx(WHITE))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child("Pagar en línea")
                        .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url))).pressable(None, 20.0, p),
                ),
            );
        }
        col
    }

    /// `totalsBlock()`: subtotal, ajustes, total, equivalencia, pagos y firma.
    fn sh_totals(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let doc = self.doc_edit.doc.clone();
        let rec = self.doc_edit.record();
        let t = rec.totals();
        let cur = ed::text_of(doc.get("currency"));
        let receipt = ed::text_of(doc.get("type")) == "receipt";
        let seq = self.doc_edit.menu_seq;
        let mut col = div().w(px(350.0)).min_w(px(0.0)).flex().flex_col().gap(px(2.0));
        if !receipt {
            col = col.child(sh_row(div().child("Subtotal"), money(t.subtotal, &cur)));
        }
        let adj = |id: &'static str, pieces: Vec<AnyElement>, amount: String, del: Stateful<Div>| {
            sh_row(div().flex().flex_wrap().items_center().gap(px(6.0)).min_w(px(0.0)).children(pieces).child(del).into_any_element(), amount).id(id)
        };
        if has_obj(&doc, "discount") {
            let amount_kind = ed::text_of(doc.pointer("/discount/type")) == "amount";
            let pieces = vec![
                div().child("Descuento").into_any_element(),
                self.sh_num_mini("/discount/value", EdKind::Amount, window, cx).into_any_element(),
                sh_unit("sh-disc-unit", if amount_kind { sign_of(&cur).to_string() } else { "%".into() }, false)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.ed_change(cx, |d, _| {
                            let next = if ed::text_of(d.pointer("/discount/type")) == "amount" { "percent" } else { "amount" };
                            set_path(d, "/discount/type", json!(next));
                        })
                    }))
                    .into_any_element(),
            ];
            let del = sh_del_adj("sh-disc-x").on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["discount"] = Value::Null)));
            col = col.child(adj("sh-adj-discount", pieces, money(-t.discount, &cur), del));
        }
        if has_obj(&doc, "tax") {
            let pieces = vec![
                self.sh_label_mini("/tax/label", window, cx).into_any_element(),
                self.sh_num_mini("/tax/rate", EdKind::Whole, window, cx).into_any_element(),
                div().child("%").into_any_element(),
            ];
            let del = sh_del_adj("sh-tax-x").on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["tax"] = Value::Null)));
            col = col.child(adj("sh-adj-tax", pieces, money(t.tax, &cur), del));
        }
        if has_obj(&doc, "withholding") {
            let on_tax = ed::text_of(doc.pointer("/withholding/on")) == "tax";
            let pieces = vec![
                div().child("Retención").into_any_element(),
                self.sh_num_mini("/withholding/rate", EdKind::Whole, window, cx).into_any_element(),
                div().child("%").into_any_element(),
                sh_unit("sh-wh-unit", if on_tax { "del impuesto" } else { "de la base" }, true)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.ed_change(cx, |d, _| {
                            let next = if ed::text_of(d.pointer("/withholding/on")) == "tax" { "base" } else { "tax" };
                            set_path(d, "/withholding/on", json!(next));
                        })
                    }))
                    .into_any_element(),
            ];
            let del = sh_del_adj("sh-wh-x").on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["withholding"] = Value::Null)));
            col = col.child(adj("sh-adj-withholding", pieces, money(-t.withholding, &cur), del));
        }
        if has_obj(&doc, "shipping") {
            let pieces = vec![self.sh_label_mini("/shipping/label", window, cx).into_any_element(), self.sh_num_mini("/shipping/amount", EdKind::Amount, window, cx).into_any_element()];
            let del = sh_del_adj("sh-ship-x").on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["shipping"] = Value::Null)));
            col = col.child(adj("sh-adj-shipping", pieces, money(t.shipping, &cur), del));
        }

        // Los ajustes que faltan, como botones de trazo.
        if !receipt {
            let mut chips: Vec<AnyElement> = Vec::new();
            let chip = |key: &'static str, label: &'static str, cx: &mut Context<Self>| {
                sh_button(ElementId::Name(format!("sh-chip-{key}").into()), true, true, IconName::Plus, label, false)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        let settings = this.doc_edit.settings.clone();
                        this.ed_change(cx, move |d, _| {
                            let cur = ed::text_of(d.get("currency"));
                            d[key] = match key {
                                "discount" => json!({ "type": "percent", "value": 10 }),
                                "tax" => ed::tax_of(&settings),
                                "withholding" => json!({ "rate": 75, "on": "tax" }),
                                "shipping" => json!({ "label": "Envío", "amount": 0 }),
                                _ => json!({ "currency": if cur == "VES" { "USD" } else { "VES" }, "rate": 0, "source": "BCV" }),
                            };
                        });
                    }))
                    .into_any_element()
            };
            for (key, label) in [("discount", "Descuento"), ("tax", "Impuesto"), ("withholding", "Retención"), ("shipping", "Otro cargo"), ("equiv", "Equivalencia")] {
                if !has_obj(&doc, key) {
                    chips.push(chip(key, label, cx));
                }
            }
            if !chips.is_empty() {
                col = col.child(div().flex().flex_wrap().gap(px(6.0)).my(px(8.0)).children(chips));
            }
        }

        col = col.child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(12.0))
                .mt(px(6.0))
                .pt(px(14.0))
                .pb(px(8.0))
                .border_t_2()
                .border_color(hx(INK))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(if receipt { "Total recibido" } else { "Total" }))
                .child(
                    div()
                        .text_color(hx(paper.accent))
                        .text_size(px((paper.vw * 0.034).clamp(24.0, 30.0)))
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .child(money(t.total, &cur)),
                ),
        );

        if let Some(e) = doc.get("equiv").filter(|v| v.is_object()) {
            let ecur = ed::text_of(e.get("currency"));
            let rate = ed::number_of(e.get("rate")).unwrap_or(0.0);
            let strong = ed::strongest(&cur, &ecur).to_string();
            let value = if rate > 0.0 {
                let v = if strong == cur { t.total * rate } else { t.total / rate };
                money((v * 100.0).round() / 100.0, &ecur)
            } else {
                "Falta la tasa".to_string()
            };
            let source = ed::text_of(e.get("source"));
            let cur_open = self.doc_edit.menu == Some(EdMenu::EquivCur);
            let src_open = self.doc_edit.menu == Some(EdMenu::RateSource);

            let mut cur_pick = div()
                .relative()
                .flex_none()
                .child(sh_pick("sh-equiv-cur", ecur.clone()).on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::EquivCur, cx))));
            if cur_open {
                let items: Vec<AnyElement> = ed::CURRENCY_CODES
                    .iter()
                    .filter(|k| **k != cur)
                    .map(|k| {
                        let k: &'static str = k;
                        ed_item_rich(ElementId::Name(format!("sh-eq-{k}").into()), None, k, None, Some(k == ecur), false, false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, move |d, _| set_path(d, "/equiv/currency", json!(k)))))
                            .into_any_element()
                    })
                    .collect();
                cur_pick = cur_pick.child(ed_float("equiv-cur", seq, 25.0, 4.0, false, ed_menu_panel(120.0, items, p)));
            }
            let mut src_pick = div()
                .relative()
                .flex_none()
                .child(sh_pick("sh-rate-src", source.clone()).on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::RateSource, cx))));
            if src_open {
                let items: Vec<AnyElement> = ed::RATE_SOURCES
                    .iter()
                    .map(|s| {
                        let s: &'static str = s;
                        ed_item_rich(ElementId::Name(format!("sh-src-{s}").into()), None, s, None, Some(s == source), false, false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.ed_close_menu(cx);
                                set_path(&mut this.doc_edit.doc, "/equiv/source", json!(s));
                                this.ed_touch(cx);
                            }))
                            .into_any_element()
                    })
                    .collect();
                src_pick = src_pick.child(ed_float("rate-src", seq, 25.0, 4.0, false, ed_menu_panel(160.0, items, p)));
            }
            let del = sh_del_adj("sh-equiv-x").on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["equiv"] = Value::Null)));
            let label = div().flex().flex_wrap().items_center().gap(px(6.0)).min_w(px(0.0)).child("Equivale a").child(cur_pick).child(del);
            let other = if strong == cur { ecur.clone() } else { cur.clone() };
            let rate_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .text_color(hx(SOFT))
                .text_size(px(13.0))
                .child(format!("1 {} =", ed::unit_name(&strong)))
                .child(self.sh_num_mini("/equiv/rate", EdKind::Amount, window, cx).text_color(hx(INK)))
                .child(ed::unit_name(&other).to_string())
                .child(src_pick);
            col = col.child(
                div()
                    .mt(px(6.0))
                    .px(px(12.0))
                    .pt(px(8.0))
                    .pb(px(10.0))
                    .rounded(px(14.0))
                    .bg(hx(0xf5f8fa))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(sh_row(label, value))
                    .child(rate_row),
            );
        }

        if ed::text_of(doc.get("type")) == "invoice" && doc.get("payments").and_then(Value::as_array).is_some_and(|x| !x.is_empty()) {
            col = col
                .child(sh_row(div().child("Pagado"), money(-t.paid, &cur)).text_color(hx(SOFT)))
                .child(sh_row(div().child("Saldo pendiente"), money(t.due, &cur)).font_weight(FontWeight::SEMIBOLD));
        }

        let signature_on = doc.get("signature") != Some(&Value::Bool(false));
        let sig = ed::text_of(doc.pointer("/from/signature"));
        let from_name = ed::text_of(doc.pointer("/from/name"));
        if signature_on && (!sig.is_empty() || !from_name.is_empty()) {
            col = col.child(
                div()
                    .mt(px(26.0))
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(2.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .pb(px(6.0))
                            .border_b_1()
                            .border_color(hx(LINE))
                            .font_family("Segoe Script")
                            .text_size(px(30.0))
                            .line_height(relative(1.1))
                            .child(if sig.is_empty() { from_name.clone() } else { sig }),
                    )
                    .child(div().text_color(hx(FAINT)).text_size(px(12.0)).child(from_name)),
            );
        } else if !signature_on && !receipt {
            col = col.child(
                div().mt(px(14.0)).flex().justify_end().child(
                    sh_button("sh-add-sign", true, true, IconName::Plus, "Firma", false)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.ed_change(cx, |d, _| d["signature"] = json!(true)))),
                ),
            );
        }
        col
    }

    /* ── Secciones del pie ── */

    /// `sectionsBlock()`: términos, garantía… cada una con su menú, y los botones para añadir más.
    fn sh_sections(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let doc = self.doc_edit.doc.clone();
        let sections = doc.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
        let library = self.doc_edit.settings.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
        let n = sections.len();
        let seq = self.doc_edit.menu_seq;
        let ver = self.doc_edit.ver;
        let mut col = div().mt(px(22.0)).flex().flex_col().gap(px(18.0));
        for (i, s) in sections.iter().enumerate() {
            let title = self
                .sh_flat(&format!("/sections/{i}/title"), EdKind::Text, "", SOFT, window, cx)
                .flex_1()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD);
            let (body, bf) = self.ed_input_styled(&format!("/sections/{i}/body"), EdKind::Area, "Escribe aquí…", INK, false, window, cx);
            let open = self.doc_edit.menu == Some(EdMenu::Section(i));
            let mut menu = div().relative().flex_none().child(
                sh_del(ElementId::Name(format!("sh-sec-menu-{ver}-{i}").into()), IconName::EllipsisVertical, true, "sh-section")
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Section(i), cx))),
            );
            if open {
                let filled = !format!("{}{}", ed::text_of(s.get("title")), ed::text_of(s.get("body"))).trim().is_empty();
                let mv = move |to: usize| {
                    move |d: &mut Value, _: &ed::Settings| {
                        if let Some(a) = arr_mut(d, "/sections")
                            && i < a.len()
                            && to < a.len()
                        {
                            let it = a.remove(i);
                            a.insert(to, it);
                        }
                    }
                };
                let mut items: Vec<AnyElement> = Vec::new();
                let up = ed_item("sh-sm-up", Some(IconName::ArrowUp), "Subir", None, false, i == 0, p);
                items.push(if i == 0 { up.into_any_element() } else { up.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, mv(i - 1)))).into_any_element() });
                let last = i + 1 >= n;
                let down = ed_item("sh-sm-down", Some(IconName::ArrowDown), "Bajar", None, false, last, p);
                items.push(if last { down.into_any_element() } else { down.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, mv(i + 1)))).into_any_element() });
                let save = ed_item("sh-sm-save", Some(IconName::Bookmark), "Guardar en la biblioteca", None, false, !filled, p);
                items.push(if filled {
                    save.on_click(cx.listener(move |this, _ev, _w, cx| this.sh_save_section(i, cx))).into_any_element()
                } else {
                    save.into_any_element()
                });
                items.push(ed_sep(p));
                items.push(
                    ed_item("sh-sm-remove", Some(IconName::TrashBin), "Quitar sección", None, true, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.ed_change(cx, move |d, _| {
                                if let Some(a) = arr_mut(d, "/sections")
                                    && i < a.len()
                                {
                                    a.remove(i);
                                }
                            })
                        }))
                        .into_any_element(),
                );
                menu = menu.child(ed_float("section", seq, 28.0, 4.0, false, ed_menu_panel(208.0, items, p)));
            }
            col = col.child(
                div()
                    .group("sh-section")
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().flex().items_center().gap(px(6.0)).child(title).child(menu))
                    .child(sh_in(body, bf).text_size(px(14.0))),
            );
        }

        // Botones: de la biblioteca y las secciones de siempre que aún no están.
        let used: Vec<String> = sections.iter().map(|s| ed::text_of(s.get("title"))).collect();
        let mut chips = div().flex().flex_wrap().gap(px(6.0)).my(px(8.0));
        if !library.is_empty() {
            let mut lib = div().relative().flex_none().child(
                sh_button("sh-sec-lib", true, false, IconName::Bookmark, "De la biblioteca", true).on_click(cx.listener(|this, _ev, w, cx| this.ed_open_pick(EdPick::Library, w, cx))),
            );
            if self.doc_edit.pick == Some(EdPick::Library) {
                lib = lib.child(self.ed_picker(EdPick::Library, 31.0, cx));
            }
            chips = chips.child(lib);
        }
        let titles: Vec<&'static str> = ed::SECTION_TITLES.iter().copied().filter(|t| !used.iter().any(|u| u == t)).chain(std::iter::once("Otra sección")).collect();
        for title in titles {
            chips = chips.child(sh_button(ElementId::Name(format!("sh-sec-add-{title}").into()), true, true, IconName::Plus, title, false).on_click(cx.listener(
                move |this, _ev, _w, cx| {
                    let lib = this.doc_edit.settings.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
                    let saved = lib.iter().find(|x| ed::text_of(x.get("title")) == title);
                    let body = match saved {
                        Some(x) => ed::text_of(x.get("body")),
                        None if title == "Términos y condiciones" => ed::text_of(this.doc_edit.settings.get("terms")),
                        None => String::new(),
                    };
                    let lib_id = saved.map(|x| ed::text_of(x.get("id"))).unwrap_or_default();
                    this.ed_add_section(if title == "Otra sección" { String::new() } else { title.to_string() }, body, lib_id, cx);
                },
            )));
        }
        let _ = paper;
        col.child(chips)
    }

    /// «Guardar en la biblioteca» de una sección (`saveSection(s)`).
    fn sh_save_section(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(mut sec) = self.doc_edit.doc.pointer(&format!("/sections/{i}")).cloned() else { return };
        let mut settings = self.doc_edit.settings.clone();
        let updated = ed::save_section(&mut settings, &mut sec);
        if self.ed_save_settings(settings, cx) {
            self.ed_change(cx, move |d, _| set_path(d, &format!("/sections/{i}"), sec));
            self.push_toast(
                if updated { "Actualizada en la biblioteca" } else { "Guardada en la biblioteca: ya la puedes añadir a cualquier documento" },
                Tone::Success,
                cx,
            );
        }
    }

    /* ── Bloques de una propuesta ── */

    /// `proposalBlocks()`: los bloques y «Añadir bloque».
    fn sh_blocks(&mut self, paper: Paper, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.theme.palette();
        let blocks = self.doc_edit.doc.get("blocks").and_then(Value::as_array).cloned().unwrap_or_default();
        let count = blocks.len();
        let mut out: Vec<AnyElement> = Vec::new();
        for (i, b) in blocks.iter().enumerate() {
            out.push(self.sh_block(paper, i, count, b, window, cx));
        }
        let open = self.doc_edit.menu == Some(EdMenu::AddBlock);
        let mut add = div().relative().flex_none().child(
            sh_button("pb-addblock", true, true, IconName::Plus, "Añadir bloque", true).on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::AddBlock, cx))),
        );
        if open {
            let has_pricing = blocks.iter().any(|b| ed::text_of(b.get("kind")) == "pricing");
            let library = ed::block_library(&self.doc_edit.settings);
            let mut items: Vec<AnyElement> = ed::BLOCK_KINDS
                .iter()
                .filter(|(k, _)| *k != "pricing" || !has_pricing)
                .map(|(k, label)| {
                    let k: &'static str = k;
                    ed_item(ElementId::Name(format!("pb-add-{k}").into()), None, *label, None, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.sh_push_block(ed::block(k, json!({})), cx)))
                        .into_any_element()
                })
                .collect();
            if !library.is_empty() {
                items.push(ed_sep(p));
            }
            for (j, lib) in library.into_iter().enumerate() {
                let b = lib.block.clone();
                items.push(
                    ed_item(ElementId::Name(format!("pb-lib-{j}").into()), Some(IconName::Bookmark), lib.label, None, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.sh_push_block(b.clone(), cx)))
                        .into_any_element(),
                );
            }
            add = add.child(ed_float("addblock", self.doc_edit.menu_seq, 34.0, 4.0, false, ed_menu_panel(208.0, items, p)));
        }
        out.push(div().mt(px(28.0)).flex().child(add).into_any_element());
        out
    }

    pub(crate) fn sh_push_block(&mut self, b: Value, cx: &mut Context<Self>) {
        self.ed_change(cx, move |d, _| {
            let bid = ed::text_of(b.get("id"));
            if !d.get("blocks").is_some_and(Value::is_array) {
                d["blocks"] = json!([]);
            }
            if let Some(a) = arr_mut(d, "/blocks") {
                a.push(b);
            }
            if ed::text_of(d.get("type")) != "proposal" && !bid.is_empty() {
                let mut ord = ed::doc_body_order(d);
                let key = format!("block:{bid}");
                if !ord.contains(&key) {
                    ord.push(key);
                }
                ed::set_body_order(d, ord);
            }
        });
    }

    /// `saveBlock(b)`: los de texto, como sección de la biblioteca; el resto, enteros.
    fn sh_save_block(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(b) = self.doc_edit.doc.pointer(&format!("/blocks/{i}")).cloned() else { return };
        let kind = ed::text_of(b.get("kind"));
        let mut settings = self.doc_edit.settings.clone();
        if kind == "intro" || kind == "text" {
            let mut sec = json!({ "title": ed::text_of(b.get("title")), "body": ed::text_of(b.get("body")) });
            let updated = ed::save_section(&mut settings, &mut sec);
            if self.ed_save_settings(settings, cx) {
                self.push_toast(
                    if updated { "Actualizada en la biblioteca" } else { "Guardada en la biblioteca: ya la puedes añadir a cualquier documento" },
                    Tone::Success,
                    cx,
                );
            }
        } else {
            ed::save_block(&mut settings, &b);
            if self.ed_save_settings(settings, cx) {
                self.push_toast("Bloque guardado: lo verás en «Añadir bloque» de cualquier propuesta", Tone::Success, cx);
            }
        }
        cx.notify();
    }

    /// `ProposalBlock`: título, herramientas (subir, bajar, guardar, quitar) y su contenido.
    fn sh_block(&mut self, paper: Paper, i: usize, count: usize, b: &Value, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let kind = ed::text_of(b.get("kind"));
        let base = format!("/blocks/{i}");
        let items = b.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let ver = self.doc_edit.ver;

        let title = self
            .sh_flat(&format!("{base}/title"), EdKind::Text, ed::block_label(&kind), INK, window, cx)
            .flex_1()
            .text_size(px(22.0))
            .font_weight(FontWeight::BOLD);
        let tool = |id: String, ico: IconName, hidden: bool, blue: bool| {
            let hover_fg = if blue { BLUE } else { INK };
            div()
                .id(ElementId::Name(id.into()))
                .group("pb-ibtn")
                .size(px(30.0))
                .flex_none()
                .rounded_full()
                .bg(hx(BAND))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(icon(ico, 15.0, hx(SOFT)).group_hover("pb-ibtn", move |s| s.text_color(hx(hover_fg))))
                .map(|d| if hidden { d.opacity(0.0) } else { d.cursor_pointer().hover(|s| s.bg(hx(0xe7edf2))) })
        };
        let mut tools = div().flex().gap(px(4.0)).ml_auto().flex_none().opacity(0.0).group_hover("pb", |s| s.opacity(1.0));
        let first = i == 0;
        let last = i + 1 >= count;
        let swap = move |j: usize| {
            move |d: &mut Value, _: &ed::Settings| {
                if let Some(a) = arr_mut(d, "/blocks")
                    && i < a.len()
                    && j < a.len()
                {
                    a.swap(i, j);
                }
            }
        };
        let up = tool(format!("pb-up-{ver}-{i}"), IconName::ArrowUp, first, false);
        tools = tools.child(if first { up } else { up.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, swap(i - 1)))) });
        let down = tool(format!("pb-down-{ver}-{i}"), IconName::ArrowDown, last, false);
        tools = tools.child(if last { down } else { down.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_change(cx, swap(i + 1)))) });
        if kind != "pricing" {
            tools = tools.child(tool(format!("pb-save-{ver}-{i}"), IconName::Bookmark, false, true).on_click(cx.listener(move |this, _ev, _w, cx| this.sh_save_block(i, cx))));
        }
        tools = tools.child(tool(format!("pb-del-{ver}-{i}"), IconName::TrashBin, false, false).on_click(cx.listener(move |this, _ev, _w, cx| {
            this.ed_change(cx, move |d, _| {
                if let Some(a) = arr_mut(d, "/blocks")
                    && i < a.len()
                {
                    a.remove(i);
                }
            })
        })));
        let head = div().flex().items_center().gap(px(8.0)).mb(px(14.0)).child(title).child(tools);

        // Piezas de los bloques con lista.
        let item_del = |cx: &mut Context<Self>, j: usize| {
            sh_del(ElementId::Name(format!("pb-it-x-{ver}-{i}-{j}").into()), IconName::Xmark, false, "pb-item").on_click(cx.listener(move |this, _ev, _w, cx| {
                this.ed_change(cx, move |d, _| {
                    if let Some(a) = arr_mut(d, &format!("/blocks/{i}/items"))
                        && j < a.len()
                    {
                        a.remove(j);
                    }
                })
            }))
        };
        let add_item = |cx: &mut Context<Self>| {
            let kind = kind.clone();
            sh_button(ElementId::Name(format!("pb-add-it-{ver}-{i}").into()), false, false, IconName::Plus, "Añadir", false)
                .mt(px(10.0))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    let kind = kind.clone();
                    this.ed_change(cx, move |d, _| {
                        let ptr = format!("/blocks/{i}");
                        let Some(b) = d.pointer_mut(&ptr) else { return };
                        if !b.get("items").is_some_and(Value::is_array) {
                            b["items"] = json!([]);
                        }
                        let existing = b["items"].as_array().cloned().unwrap_or_default();
                        let mut fields = ed::item_fields(&kind);
                        if kind == "timeline" {
                            fields["when"] = json!(ed::next_timeline_when(&existing));
                        }
                        let mut it = Map::new();
                        it.insert("id".into(), json!(ed::uid()));
                        if let Value::Object(m) = fields {
                            it.extend(m);
                        }
                        if let Some(a) = b["items"].as_array_mut() {
                            a.push(Value::Object(it));
                        }
                    });
                }))
        };
        let soft = paper.soft();
        let it_ptr = |j: usize, key: &str| format!("/blocks/{i}/items/{j}/{key}");
        let corner_del = |d: Stateful<Div>| div().absolute().top(px(6.0)).right(px(6.0)).child(d.bg(hx(WHITE)).mt(px(0.0)));

        let body: Option<AnyElement> = match kind.as_str() {
            "numbers" => {
                let mut grid = div().grid().grid_cols(3).gap(px(12.0));
                for (j, _) in items.iter().enumerate() {
                    let val = self
                        .sh_flat(&it_ptr(j, "value"), EdKind::Text, "99 %", paper.accent, window, cx)
                        .text_size(px(28.0))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .into_any_element();
                    let lbl = self.sh_strong(&it_ptr(j, "label"), "Indicador", window, cx).into_any_element();
                    let note = self.sh_soft(paper, &it_ptr(j, "note"), EdKind::Text, "Detalle opcional", window, cx).into_any_element();
                    let del = item_del(cx, j).bg(hx(WHITE)).mt(px(0.0)).into_any_element();
                    grid = grid.child(paper_metric_card(val, lbl, note, del));
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "gallery" => {
                let mut grid = div().grid().grid_cols(3).gap(px(12.0));
                for (j, it) in items.iter().enumerate() {
                    let uri = ed::text_of(it.get("image"));
                    let has = !uri.is_empty();
                    let ptr = it_ptr(j, "image");
                    let media = self.sheet_image(&uri, 24.0, 14.0);
                    let pick = sh_button(
                        ElementId::Name(format!("pb-gal-pick-{ver}-{i}-{j}").into()),
                        true,
                        false,
                        IconName::Picture,
                        if has { "Cambiar" } else { "Subir" },
                        false,
                    )
                    .bg(hx(WHITE))
                    .on_click(cx.listener(move |this, _ev, window, cx| this.ed_pick_image(ptr.clone(), window, cx)))
                    .into_any_element();
                    let cap = self.sh_soft(paper, &it_ptr(j, "caption"), EdKind::Text, "Pie de foto", window, cx).into_any_element();
                    let del = item_del(cx, j).bg(hx(WHITE)).mt(px(0.0)).into_any_element();
                    grid = grid.child(paper_gallery_tile(media, pick, cap, del));
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "intro" | "text" => Some(
                self.sh_flat(&format!("{base}/body"), EdKind::Area, "Cuenta en dos o tres frases qué vas a hacer y por qué.", INK, window, cx)
                    .text_size(px(16.0))
                    .line_height(relative(1.6))
                    .into_any_element(),
            ),
            "goals" => {
                let mut list = div().flex().flex_col().gap(px(14.0));
                for (j, _) in items.iter().enumerate() {
                    let t = self.sh_strong(&it_ptr(j, "title"), "Objetivo", window, cx);
                    let x = self.sh_soft(paper, &it_ptr(j, "text"), EdKind::Area, "Cómo se nota que se cumplió", window, cx);
                    list = list.child(
                        div()
                            .group("pb-item")
                            .flex()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                div().w(px(30.0)).flex_none().child(
                                    div()
                                        .size(px(28.0))
                                        .mt(px(2.0))
                                        .rounded_full()
                                        .bg(mix(paper.accent, 0.12, WHITE))
                                        .text_color(hx(paper.accent))
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::BOLD)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child((j + 1).to_string()),
                                ),
                            )
                            .child(div().flex_1().min_w(px(0.0)).flex().flex_col().child(t).child(x))
                            .child(item_del(cx, j)),
                    );
                }
                Some(div().flex().flex_col().child(list).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "scope" => {
                let mut grid = div().grid().grid_cols(3).gap(px(12.0));
                for (j, _) in items.iter().enumerate() {
                    let t = self.sh_strong(&it_ptr(j, "title"), "Qué", window, cx);
                    let x = self.sh_soft(paper, &it_ptr(j, "text"), EdKind::Area, "En qué consiste", window, cx);
                    grid = grid.child(
                        div()
                            .group("pb-item")
                            .relative()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .px(px(16.0))
                            .py(px(14.0))
                            .rounded(px(14.0))
                            .bg(hx(BAND))
                            .child(t)
                            .child(x)
                            .child(corner_del(item_del(cx, j))),
                    );
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "timeline" => {
                let mut list = div().flex().flex_col().gap(px(18.0)).ml(px(6.0)).pl(px(22.0)).border_l_2().border_color(hx(LINE));
                for (j, _) in items.iter().enumerate() {
                    let when = self
                        .sh_flat(&it_ptr(j, "when"), EdKind::Text, "Semana 1", FAINT, window, cx)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD);
                    let t = self.sh_strong(&it_ptr(j, "title"), "Fase", window, cx);
                    let x = self.sh_soft(paper, &it_ptr(j, "text"), EdKind::Area, "Qué pasa en esta fase", window, cx);
                    // El punto del acento con su aro blanco (`box-shadow: 0 0 0 3px #fff`) sobre la línea.
                    let dot = bw(div().absolute().top(px(4.0)).left(px(-32.0)).size(px(18.0)).rounded_full().bg(hx(paper.accent)), 3.0).border_color(hx(WHITE));
                    list = list.child(
                        div()
                            .group("pb-item")
                            .relative()
                            .flex()
                            .flex_col()
                            .pr(px(30.0))
                            .child(dot)
                            .child(when)
                            .child(t)
                            .child(x)
                            .child(div().absolute().top_0().right_0().child(item_del(cx, j).mt(px(0.0)))),
                    );
                }
                Some(div().flex().flex_col().child(list).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "team" => {
                let cols = (((paper.inner + 16.0) / 186.0).floor() as u16).max(1);
                let mut grid = div().grid().grid_cols(cols).gap(px(16.0));
                for (j, it) in items.iter().enumerate() {
                    let (name, nf) = self.ed_input_styled(&it_ptr(j, "name"), EdKind::Text, "Nombre", INK, true, window, cx);
                    let (role, rf) = self.ed_input_styled(&it_ptr(j, "role"), EdKind::Text, "Papel", SOFT, true, window, cx);
                    let x = self.sh_soft(paper, &it_ptr(j, "text"), EdKind::Area, "Experiencia en una frase", window, cx);
                    grid = grid.child(
                        div()
                            .group("pb-item")
                            .relative()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .text_center()
                            .child(
                                div()
                                    .size(px(58.0))
                                    .mb(px(6.0))
                                    .rounded_full()
                                    .bg(mix(paper.accent, 0.12, WHITE))
                                    .text_color(hx(paper.accent))
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::BOLD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(ed::initials(&ed::text_of(it.get("name")))),
                            )
                            .child(sh_in(name, nf).w_full().font_weight(FontWeight::SEMIBOLD))
                            .child(sh_in(role, rf).w_full().text_size(px(soft)))
                            .child(x.w_full())
                            .child(corner_del(item_del(cx, j))),
                    );
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "testimonials" => {
                let mut grid = div().grid().grid_cols(2).gap(px(12.0));
                for (j, _) in items.iter().enumerate() {
                    let q = self
                        .sh_flat(&it_ptr(j, "quote"), EdKind::Area, "«Lo que dijo»", INK, window, cx)
                        .text_size(px(15.0))
                        .italic()
                        .line_height(relative(1.5));
                    let name = self.sh_strong(&it_ptr(j, "name"), "Nombre", window, cx);
                    let role = self.sh_soft(paper, &it_ptr(j, "role"), EdKind::Text, "Cargo y empresa", window, cx);
                    grid = grid.child(
                        div()
                            .group("pb-item")
                            .relative()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .px(px(18.0))
                            .py(px(16.0))
                            .rounded(px(16.0))
                            .bg(hx(BAND))
                            .child(q)
                            .child(div().flex().flex_col().child(name).child(role))
                            .child(corner_del(item_del(cx, j))),
                    );
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "work" => {
                let mut grid = div().grid().grid_cols(2).gap(px(16.0));
                for (j, it) in items.iter().enumerate() {
                    let shot_uri = ed::text_of(it.get("image"));
                    let has = !shot_uri.is_empty();
                    let t = self.sh_strong(&it_ptr(j, "title"), "Proyecto", window, cx);
                    let x = self.sh_soft(paper, &it_ptr(j, "text"), EdKind::Area, "Qué se hizo y qué se logró", window, cx);
                    let shot = div()
                        .w_full()
                        .aspect_ratio(4.0 / 3.0)
                        .mb(px(6.0))
                        .rounded(px(14.0))
                        .bg(hx(BAND))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.sheet_image(&shot_uri, 28.0, 14.0));
                    let shot_ptr = it_ptr(j, "image");
                    let pick = div().absolute().top(px(10.0)).left(px(10.0)).child(
                        sh_button(ElementId::Name(format!("pb-shot-pick-{ver}-{i}-{j}").into()), true, false, IconName::Picture, if has { "Cambiar imagen" } else { "Poner imagen" }, false)
                            .bg(hx(WHITE))
                            .on_click(cx.listener(move |this, _ev, window, cx| this.ed_pick_image(shot_ptr.clone(), window, cx))),
                    );
                    grid = grid.child(
                        div()
                            .group("pb-item")
                            .relative()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(shot)
                            .child(pick)
                            .child(t)
                            .child(x)
                            .child(corner_del(item_del(cx, j))),
                    );
                }
                Some(div().flex().flex_col().child(grid).child(div().flex().child(add_item(cx))).into_any_element())
            }
            "image" => {
                let fig_uri = ed::text_of(b.get("image"));
                let has = !fig_uri.is_empty();
                let fig_ptr = format!("{base}/image");
                let (cap, cf) = self.ed_input_styled(&format!("{base}/caption"), EdKind::Text, "Pie de foto (opcional)", SOFT, true, window, cx);
                let mut fig = div().relative().flex().flex_col().gap(px(6.0));
                if has {
                    fig = fig
                        .child(
                            div()
                                .w_full()
                                .aspect_ratio(16.0 / 9.0)
                                .rounded(px(18.0))
                                .bg(hx(BAND))
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(self.sheet_image(&fig_uri, 28.0, 18.0)),
                        )
                        .child(
                            div().absolute().top(px(12.0)).left(px(12.0)).child({
                                let ptr = fig_ptr.clone();
                                sh_button(ElementId::Name(format!("pb-fig-pick-{ver}-{i}").into()), true, false, IconName::Picture, "Cambiar imagen", false)
                                    .bg(hx(WHITE))
                                    .on_click(cx.listener(move |this, _ev, window, cx| this.ed_pick_image(ptr.clone(), window, cx)))
                            }),
                        );
                } else {
                    fig = fig.child(
                        bw(
                            div()
                                .id(ElementId::Name(format!("pb-fig-empty-{ver}-{i}").into()))
                                .group("pb-fig")
                                .h(px(180.0))
                                .rounded(px(18.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(8.0))
                                .text_color(hx(SOFT))
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer(),
                            1.5,
                        )
                        .border_dashed()
                        .border_color(hx(0xc8d0d7))
                        .hover(|s| s.border_color(hx(SOFT)).text_color(hx(INK)))
                        .child(icon(IconName::Picture, 18.0, hx(SOFT)).group_hover("pb-fig", |s| s.text_color(hx(INK))))
                        .child("Subir una imagen")
                        .on_click(cx.listener(move |this, _ev, window, cx| this.ed_pick_image(fig_ptr.clone(), window, cx))),
                    );
                }
                Some(fig.child(sh_in(cap, cf).text_size(px(14.0))).into_any_element())
            }
            "pricing" => {
                let lines = self.sh_lines(paper, window, cx);
                let foot = self.sh_foot(paper, window, cx);
                Some(div().flex().flex_col().child(lines).child(foot).into_any_element())
            }
            _ => None,
        };

        div().group("pb").relative().mt(px(36.0)).flex().flex_col().child(head).children(body).into_any_element()
    }
}

/* ── Piezas sin estado ─────────────────────────────────────────────────── */

/// `rgba(r, g, b, a)` como color.
fn hsla_rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    hxa(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | alpha)
}

/// `sh-top`: el logo del estudio (si existe) y el número.
fn sh_top(doc: &Value, logo_el: Option<AnyElement>) -> Div {
    let num = ed::text_of(doc.get("number"));
    let logo = ed::number_of(doc.pointer("/style/logoSize")).filter(|v| *v > 0.0).unwrap_or(44.0).clamp(24.0, 96.0);
    let left = logo_el.unwrap_or_else(|| div().w(px(1.0)).h(px(logo as f32)).into_any_element());
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.0))
        .child(left)
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .pt(px(4.0))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(div().text_color(hx(FAINT)).child("#"))
                .child(if num.is_empty() { "Se numera al guardar".to_string() } else { num }),
        )
}

/// `<h1 className="sh-title">`: FACTURA, COTIZACIÓN, RECIBO, enorme y del color del acento.
fn sh_title(kind: &str, paper: Paper) -> Div {
    let text = crate::doc_editor::title_of(kind).to_uppercase();
    if paper.classic {
        return div()
            .mt(px(22.0))
            .mb(px(30.0))
            .text_color(hx(paper.accent))
            .text_size(px(26.0))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.1))
            .child(text);
    }
    div()
        .mt(px(26.0))
        .mb(px(40.0))
        .text_color(hx(paper.accent))
        .text_size(px((paper.vw * 0.10).clamp(48.0, 104.0)))
        .font_weight(if paper.mono { FontWeight::BOLD } else { FontWeight::EXTRA_BOLD })
        .line_height(relative(0.9))
        .child(text)
}

/// `acceptance(response)`: la firma (dibujada o escrita) o el rechazo del cliente desde el enlace.
fn sh_accept(app: &SchwarckApp, doc: &Value) -> Option<Div> {
    if !ed::is_signable(doc) {
        return None;
    }
    let p = doc.get("pub")?;
    let accepted = ed::text_of(p.get("acceptedAt"));
    let declined = ed::text_of(p.get("declinedAt"));
    let name = ed::text_of(p.get("name"));
    if !accepted.is_empty() {
        let sig_path = ed::text_of(p.get("signaturePath"));
        let drawn = schwarck_core::models::signature_storage_uri(&sig_path)
            .and_then(|u| crate::shared::photo_contain(app, &u, 280.0, 96.0));
        let body = drawn.or_else(|| {
            (!name.is_empty()).then(|| div().font_family("Segoe Script").text_size(px(44.0)).line_height(relative(1.05)).child(name.clone()).into_any_element())
        });
        let sub = if name.is_empty() { stamp_text(&accepted) } else { format!("{name} · {}", stamp_text(&accepted)) };
        return Some(paper_accept_card(true, "ACEPTADO Y FIRMADO", body, sub));
    }
    if !declined.is_empty() {
        let reason = ed::text_of(p.get("reason"));
        let body = (!reason.is_empty()).then(|| div().text_sm().text_color(hx(INK)).child(reason).into_any_element());
        return Some(paper_accept_card(false, "RECHAZADO", body, format!("El {}", stamp_text(&declined))));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_input_text_reads_like_the_browser() {
        assert_eq!(date_input_text("2026-12-07").as_deref(), Some("07/12/2026"));
        assert_eq!(date_input_text("2026-12-07T10:00:00Z").as_deref(), Some("07/12/2026"));
        assert_eq!(date_input_text(""), None);
        assert_eq!(date_input_text("nope"), None);
    }

    #[test]
    fn color_mix_matches_css() {
        // `color-mix(in srgb, #0071bc 12%, #fff)`.
        let c = mix(0x0071bc, 0.12, WHITE);
        let expect: Hsla = color_from_hex(0xe0eef7);
        assert!((c.h - expect.h).abs() < 0.01 && (c.s - expect.s).abs() < 0.02 && (c.l - expect.l).abs() < 0.01);
        assert_eq!(sign_of("VES"), "Bs");
        assert_eq!(sign_of("GBP"), "GBP");
    }
}
