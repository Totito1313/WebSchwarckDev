//! Tableros de widgets que se personalizan como Inicio: el Resumen de Marketing y el del Portal.
//!
//! Cada tablero tiene su catálogo (qué widgets hay, sus tamaños y el de siempre) y su disposición
//! guardada en este equipo (`ui:board:<clave>`). Con «Personalizar» los widgets se arrastran para
//! ordenarlos, cambian de tamaño desde su esquina, se quitan y se vuelven a añadir desde la tira de
//! abajo; «Restablecer» vuelve a la disposición de siempre.
//!
//! La rejilla es de 12 columnas: S = 4, M = 6, L = 8 y XL = 12.

use crate::SchwarckApp;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_ui::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Un widget del catálogo de un tablero.
pub struct BoardWidget {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub icon: IconName,
    pub sizes: &'static [&'static str],
    pub default_size: &'static str,
}

/// Un widget puesto en el tablero, con su tamaño.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    pub size: String,
}

/// Lo que recuerda cada tablero mientras la app está abierta.
#[derive(Default)]
pub struct BoardsUi {
    /// El tablero que se está personalizando.
    pub editing: Option<&'static str>,
    layouts: HashMap<&'static str, Vec<Slot>>,
}

/// Columnas de un tamaño.
pub fn span(size: &str) -> u16 {
    match size {
        "s" => 4,
        "m" => 6,
        "l" => 8,
        _ => 12,
    }
}

fn size_label(size: &str) -> &'static str {
    match size {
        "s" => "S",
        "m" => "M",
        "l" => "L",
        _ => "XL",
    }
}

fn meta_key(board: &str) -> String {
    format!("ui:board:{board}")
}

/// Lee una disposición guardada: sin widgets que ya no existan, sin repetidos y con tamaños que
/// admitan. Vacía o ilegible, la de siempre.
pub fn read_layout(raw: Option<&str>, catalog: &[BoardWidget], default: &[(&str, &str)]) -> Vec<Slot> {
    let saved: Vec<Slot> = raw.and_then(|r| serde_json::from_str(r).ok()).unwrap_or_default();
    let mut out: Vec<Slot> = Vec::new();
    for s in saved {
        let Some(w) = catalog.iter().find(|w| w.id == s.id) else { continue };
        if out.iter().any(|o| o.id == s.id) {
            continue;
        }
        let size = if w.sizes.contains(&s.size.as_str()) { s.size } else { w.default_size.to_string() };
        out.push(Slot { id: s.id, size });
    }
    if out.is_empty() && raw.is_none_or(|r| r.trim().is_empty() || serde_json::from_str::<Vec<Slot>>(r).is_err()) {
        return default.iter().map(|(id, size)| Slot { id: id.to_string(), size: size.to_string() }).collect();
    }
    out
}

/// El arrastre de un widget del tablero.
#[derive(Clone)]
pub struct DraggedSlot {
    pub board: &'static str,
    pub id: String,
    pub title: SharedString,
    pub icon: IconName,
    pub p: Palette,
}

impl Render for DraggedSlot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div()
            .px(px(14.0))
            .py(px(9.0))
            .rounded_full()
            .bg(p.overlay)
            .border_2()
            .border_color(p.accent)
            .shadow(p.overlay_shadow())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(icon(IconName::Grip, 14.0, p.muted))
            .child(icon(self.icon, 15.0, p.accent_soft_fg))
            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(self.title.clone()))
    }
}

impl SchwarckApp {
    /// La disposición de un tablero (la guardada o la de siempre).
    pub fn wb_layout(&self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)]) -> Vec<Slot> {
        if let Some(l) = self.boards.layouts.get(board) {
            return l.clone();
        }
        let raw = self.db.get_meta(&meta_key(board)).ok().flatten();
        read_layout(raw.as_deref(), catalog, default)
    }

    fn wb_store(&mut self, board: &'static str, layout: Vec<Slot>, cx: &mut Context<Self>) {
        let _ = self.db.set_meta(&meta_key(board), &serde_json::to_string(&layout).unwrap_or_default());
        self.boards.layouts.insert(board, layout);
        cx.notify();
    }

    pub fn wb_toggle_edit(&mut self, board: &'static str, cx: &mut Context<Self>) {
        self.boards.editing = if self.boards.editing == Some(board) { None } else { Some(board) };
        cx.notify();
    }

    /// Lleva `id` al sitio de `target` (los de en medio se corren).
    pub fn wb_move(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, target: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        let (Some(from), Some(to)) = (l.iter().position(|s| s.id == id), l.iter().position(|s| s.id == target)) else { return };
        if from == to {
            return;
        }
        let s = l.remove(from);
        l.insert(to, s);
        self.wb_store(board, l, cx);
    }

    /// Un paso a la izquierda (-1) o a la derecha (+1).
    pub fn wb_step(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, delta: i64, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        let Some(i) = l.iter().position(|s| s.id == id) else { return };
        let j = i as i64 + delta;
        if j < 0 || j >= l.len() as i64 {
            return;
        }
        l.swap(i, j as usize);
        self.wb_store(board, l, cx);
    }

    pub fn wb_resize(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, size: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        if let Some(s) = l.iter_mut().find(|s| s.id == id) {
            s.size = size.to_string();
        }
        self.wb_store(board, l, cx);
    }

    pub fn wb_remove(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        l.retain(|s| s.id != id);
        self.wb_store(board, l, cx);
    }

    pub fn wb_add(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        if l.iter().any(|s| s.id == id) {
            return;
        }
        let size = catalog.iter().find(|w| w.id == id).map(|w| w.default_size).unwrap_or("m");
        l.push(Slot { id: id.to_string(), size: size.to_string() });
        self.wb_store(board, l, cx);
    }

    pub fn wb_reset(&mut self, board: &'static str, default: &[(&str, &str)], cx: &mut Context<Self>) {
        let l: Vec<Slot> = default.iter().map(|(id, size)| Slot { id: id.to_string(), size: size.to_string() }).collect();
        self.wb_store(board, l, cx);
    }
}

/// El botón «Personalizar» / «Listo» de un tablero.
pub fn edit_button(app: &SchwarckApp, board: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let on = app.boards.editing == Some(board);
    hero_button_icon(ElementId::Name(format!("board-edit-{board}").into()), if on { IconName::Check } else { IconName::Sliders }, if on { "Listo" } else { "Personalizar" }, if on { BtnVariant::Primary } else { BtnVariant::Secondary }, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(board, cx)))
        .into_any_element()
}

/// El tablero: los widgets en su rejilla y, personalizando, la barra de ayuda, los controles de
/// cada widget y la tira de los que se pueden añadir. `render` dibuja el cuerpo de cada widget
/// (con su tamaño); lo que devuelve `None` no sale.
pub fn board_view(
    app: &SchwarckApp,
    board: &'static str,
    catalog: &'static [BoardWidget],
    default: &'static [(&'static str, &'static str)],
    p: Palette,
    cx: &mut Context<SchwarckApp>,
    mut render: impl FnMut(&str, &str, &mut Context<SchwarckApp>) -> Option<Div>,
) -> Div {
    let editing = app.boards.editing == Some(board);
    let layout = app.wb_layout(board, catalog, default);
    let narrow = app.view_w < 900.0;
    let mut page = div().w_full().flex().flex_col().gap(px(16.0));

    if editing {
        page = page.child(
            div()
                .w_full()
                .rounded_full()
                .bg(p.glass)
                .border_1()
                .border_color(p.border)
                .shadow(p.overlay_shadow())
                .px(px(16.0))
                .py(px(7.0))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Grip, 14.0, p.accent_soft_fg)).child(div().text_xs().text_color(p.muted).child("Arrastra los widgets para ordenarlos; cambia su tamaño o quítalos desde su esquina.")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(hero_button_icon(ElementId::Name(format!("board-reset-{board}").into()), IconName::ArrowRotateLeft, "Restablecer", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.wb_reset(board, default, cx))))
                        .child(hero_button_icon(ElementId::Name(format!("board-done-{board}").into()), IconName::Check, "Listo", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(board, cx)))),
                ),
        );
    }

    let mut grid = div().w_full().grid().grid_cols(12).gap(px(16.0));
    let n = layout.len();
    for (i, slot) in layout.iter().enumerate() {
        let Some(meta) = catalog.iter().find(|w| w.id == slot.id) else { continue };
        let Some(body) = render(&slot.id, &slot.size, cx) else { continue };
        let cols = if narrow { 12 } else { span(&slot.size) };
        let id = slot.id.clone();
        let mut cell = div()
            .id(ElementId::Name(format!("board-{board}-{id}").into()))
            .relative()
            .col_span(cols)
            .min_w(px(0.0))
            .flex()
            .flex_col();
        let body = animate_row_enter(ElementId::Name(format!("board-in-{board}-{id}").into()), i, body.h_full().flex_1());
        if editing {
            let (drag_id, drop_id) = (id.clone(), id.clone());
            let (title, ico) = (SharedString::from(meta.title), meta.icon);
            // Los controles de la esquina: mover, tamaño y quitar.
            let mut sizes = div().flex().items_center().rounded_full().bg(p.surface_secondary).p(px(2.0));
            for &sz in meta.sizes {
                let on = slot.size == sz;
                let (rid, sel) = (id.clone(), format!("board-sz-{board}-{id}-{sz}"));
                sizes = sizes.child(
                    div()
                        .id(ElementId::Name(sel.clone().into()))
                        .debug_selector(move || sel)
                        .h(px(24.0))
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .when(on, |d| d.bg(p.segment).text_color(p.fg).shadow(p.segment_shadow()))
                        .when(!on, |d| d.text_color(p.muted).hover(|s| s.text_color(p.fg)))
                        .child(size_label(sz))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_resize(board, catalog, default, &rid, sz, cx))),
                );
            }
            let (left_id, right_id, rm_id) = (id.clone(), id.clone(), id.clone());
            let tools = div()
                .absolute()
                .top(px(8.0))
                .right(px(8.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded_full()
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .shadow(p.overlay_shadow())
                .p(px(3.0))
                .child(icon_button(ElementId::Name(format!("board-l-{board}-{id}").into()), IconName::ChevronLeft, BtnVariant::Ghost, BtnSize::Sm, p).tip("Antes", p).when(i > 0, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.wb_step(board, catalog, default, &left_id, -1, cx)))))
                .child(icon_button(ElementId::Name(format!("board-r-{board}-{id}").into()), IconName::ChevronRight, BtnVariant::Ghost, BtnSize::Sm, p).tip("Después", p).when(i + 1 < n, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.wb_step(board, catalog, default, &right_id, 1, cx)))))
                .when(meta.sizes.len() > 1, |d| d.child(sizes))
                .child(icon_button(ElementId::Name(format!("board-x-{board}-{id}").into()), IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p).tip("Quitar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.wb_remove(board, catalog, default, &rm_id, cx))));
            cell = cell
                .p(px(3.0))
                .rounded(px(28.0))
                .border_2()
                .border_dashed()
                .border_color(p.border)
                .child(div().relative().w_full().h_full().flex().flex_col().opacity(0.92).child(body))
                // Personalizando, lo de dentro no se pulsa: una capa encima se queda con el ratón, y
                // por eso es ella la que se arrastra y la que recibe (a lo de debajo no le llega).
                .child(
                    div()
                        .id(ElementId::Name(format!("board-grab-{board}-{id}").into()))
                        .absolute()
                        .inset_0()
                        .rounded(px(26.0))
                        .occlude()
                        .cursor_grab()
                        .on_drag(DraggedSlot { board, id: drag_id, title, icon: ico, p }, |d, _offset, _w, cx| cx.new(|_| d.clone()))
                        .drag_over::<DraggedSlot>(move |s, d, _w, _cx| if d.board == board { s.border_2().border_color(p.accent).bg(p.accent.opacity(0.08)) } else { s })
                        .on_drop(cx.listener(move |this, d: &DraggedSlot, _w, cx| {
                            if d.board == board {
                                this.wb_move(board, catalog, default, &d.id, &drop_id, cx);
                            }
                        })),
                )
                .child(tools.occlude());
        } else {
            cell = cell.child(body);
        }
        grid = grid.child(cell);
    }
    page = page.child(grid);

    // Los que no están puestos, para añadirlos.
    if editing {
        let missing: Vec<&BoardWidget> = catalog.iter().filter(|w| !layout.iter().any(|s| s.id == w.id)).collect();
        let mut strip = div().w_full().flex().flex_wrap().gap(px(10.0));
        if missing.is_empty() {
            strip = strip.child(div().text_sm().text_color(p.muted).child("Ya están todos los widgets en el tablero."));
        }
        for w in missing {
            let wid = w.id;
            strip = strip.child(
                div()
                    .id(ElementId::Name(format!("board-add-{board}-{wid}").into()))
                    .w(px(260.0))
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .rounded(px(20.0))
                    .border_1()
                    .border_dashed()
                    .border_color(p.border)
                    .p(px(12.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_secondary))
                    .child(div().size(px(32.0)).flex_none().flex().items_center().justify_center().rounded(px(10.0)).bg(p.surface_secondary).child(icon(w.icon, 16.0, p.fg)))
                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(2.0)).child(div().flex().items_center().gap(px(6.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(w.title)).child(icon(IconName::Plus, 12.0, p.accent))).child(div().text_xs().text_color(p.muted).child(w.desc)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_add(board, catalog, default, wid, cx)))
                    .pressable(None, 20.0, p),
            );
        }
        page = page.child(
            surface_card(p)
                .w_full()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .p(px(16.0))
                .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Plus, 14.0, p.muted)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Añadir widgets")))
                .child(strip),
        );
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAT: &[BoardWidget] = &[
        BoardWidget { id: "a", title: "A", desc: "", icon: IconName::Star, sizes: &["s", "m"], default_size: "s" },
        BoardWidget { id: "b", title: "B", desc: "", icon: IconName::Star, sizes: &["m", "l", "xl"], default_size: "l" },
        BoardWidget { id: "c", title: "C", desc: "", icon: IconName::Star, sizes: &["xl"], default_size: "xl" },
    ];
    const DEF: &[(&str, &str)] = &[("c", "xl"), ("a", "s"), ("b", "l")];

    #[test]
    fn a_saved_layout_is_cleaned_and_falls_back_to_the_default() {
        let ids = |v: Vec<Slot>| v.into_iter().map(|s| format!("{}:{}", s.id, s.size)).collect::<Vec<_>>();
        assert_eq!(ids(read_layout(None, CAT, DEF)), ["c:xl", "a:s", "b:l"]);
        assert_eq!(ids(read_layout(Some("roto"), CAT, DEF)), ["c:xl", "a:s", "b:l"]);
        // Un widget que ya no existe se va, un repetido también y un tamaño que no admite se corrige.
        let raw = r#"[{"id":"b","size":"s"},{"id":"zz","size":"m"},{"id":"a","size":"m"},{"id":"b","size":"xl"}]"#;
        assert_eq!(ids(read_layout(Some(raw), CAT, DEF)), ["b:l", "a:m"]);
        // Quitarlos todos se respeta: el tablero se queda vacío.
        assert!(read_layout(Some("[]"), CAT, DEF).is_empty());
    }

    #[test]
    fn sizes_take_their_columns() {
        assert_eq!((span("s"), span("m"), span("l"), span("xl")), (4, 6, 8, 12));
    }
}
