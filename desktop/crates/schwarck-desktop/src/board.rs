//! Tableros de widgets que se personalizan como Inicio: el Resumen de Marketing y el del Portal.
//!
//! Cada tablero tiene su catálogo (qué widgets hay, sus tamaños y el de siempre) y su disposición
//! guardada en los ajustes sincronizados (`settings.boards.<clave>`), igual que Inicio. Con
//! «Personalizar» los widgets se arrastran para ordenarlos, cambian de tamaño desde su esquina,
//! se quitan y se vuelven a añadir desde la tira de abajo; «Restablecer» vuelve a la disposición
//! de siempre.
//!
//! La rejilla es de 12 columnas: XS = 3, S = 4, M = 6, L = 8 y XL = 12.

use crate::SchwarckApp;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::models::HomeWidgetSlot;
use schwarck_ui::*;
use std::collections::HashMap;

/// Definición única de widget compartida con Inicio (`schwarck_ui::WidgetSpec`).
pub type BoardWidget = WidgetSpec;

/// Un widget puesto en el tablero, con su tamaño (mismo tipo que Inicio: `HomeWidgetSlot`).
pub type Slot = HomeWidgetSlot;

/// Lo que recuerda cada tablero mientras la app está abierta.
#[derive(Default)]
pub struct BoardsUi {
    /// El tablero que se está personalizando.
    pub editing: Option<&'static str>,
    /// Con «Añadir widget» abierto: la tira de los que no están puestos.
    pub adding: bool,
    layouts: HashMap<&'static str, Vec<Slot>>,
}

/// Columnas de un tamaño (XS = 3, S = 4, M = 6, L = 8, XL = 12).
pub fn span(size: &str) -> u16 {
    widget_span(size)
}

/// Limpia una lista de slots: sin widgets inexistentes, sin repetidos y con tamaños válidos.
pub fn normalize_layout(saved: Option<Vec<Slot>>, catalog: &[BoardWidget], default: &[(&str, &str)]) -> Vec<Slot> {
    let Some(list) = saved else {
        return default.iter().map(|(id, size)| Slot { id: id.to_string(), size: size.to_string() }).collect();
    };
    let mut out: Vec<Slot> = Vec::new();
    for s in list {
        let Some(w) = catalog.iter().find(|w| w.id == s.id) else { continue };
        if out.iter().any(|o| o.id == s.id) {
            continue;
        }
        let size = if w.sizes.contains(&s.size.as_str()) { s.size } else { w.default_size.to_string() };
        out.push(Slot { id: s.id, size });
    }
    out
}

/// Lee una disposición serializada en JSON (pruebas de compatibilidad).
#[cfg(test)]
pub fn read_layout(raw: Option<&str>, catalog: &[BoardWidget], default: &[(&str, &str)]) -> Vec<Slot> {
    let parsed = raw
        .filter(|r| !r.trim().is_empty())
        .and_then(|r| serde_json::from_str::<Vec<Slot>>(r).ok());
    normalize_layout(parsed, catalog, default)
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
        crate::widget_grid::drag_preview(self.title.clone(), self.icon, self.p)
    }
}

impl SchwarckApp {
    /// La disposición sincronizada de un tablero (`settings.boards.<board>`, migrando una vez
    /// desde `ui:board:<board>` si hace falta).
    pub fn wb_layout(&self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)]) -> Vec<Slot> {
        if let Some(l) = self.boards.layouts.get(board) {
            return l.clone();
        }
        let saved = self.db.load_board_layout_raw(board);
        normalize_layout(saved, catalog, default)
    }

    fn wb_store(&mut self, board: &'static str, layout: Vec<Slot>, cx: &mut Context<Self>) {
        let _ = self.db.save_board_layout_raw(board, &layout);
        self.boards.layouts.insert(board, layout);
        cx.notify();
    }

    pub fn wb_toggle_edit(&mut self, board: &'static str, cx: &mut Context<Self>) {
        self.boards.editing = if self.boards.editing == Some(board) { None } else { Some(board) };
        self.boards.adding = false;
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

    /// Lleva `id` al final.
    pub fn wb_move_to_end(&mut self, board: &'static str, catalog: &[BoardWidget], default: &[(&str, &str)], id: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(board, catalog, default);
        let Some(from) = l.iter().position(|s| s.id == id) else { return };
        let s = l.remove(from);
        l.push(s);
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

    /// Suelta `id` dentro de un hueco libre de `gap_span` columnas (delante de `before` o al final).
    /// Si el widget no cabe en el hueco pero el hueco admite al menos `XS` (3 col), ajusta su tamaño
    /// al mayor que encaje en ese hueco (#26).
    #[allow(clippy::too_many_arguments)]
    pub fn wb_drop_into_gap(
        &mut self,
        board: &'static str,
        catalog: &'static [BoardWidget],
        default: &'static [(&'static str, &'static str)],
        id: &str,
        before: Option<&str>,
        gap_span: u16,
        cx: &mut Context<Self>,
    ) {
        let mut l = self.wb_layout(board, catalog, default);
        let Some(from) = l.iter().position(|s| s.id == id) else { return };
        let mut slot = l.remove(from);
        let mut adjusted: Option<&'static str> = None;
        if span(&slot.size) > gap_span
            && let Some(fit) = WidgetSize::fit_columns(gap_span)
            && catalog.iter().find(|w| w.id == slot.id).is_some_and(|w| w.sizes.contains(&fit.as_str()))
        {
            slot.size = fit.as_str().to_string();
            adjusted = Some(fit.label());
        }
        match before.and_then(|b| l.iter().position(|s| s.id == b)) {
            Some(to) => l.insert(to, slot),
            None => l.push(slot),
        }
        self.wb_store(board, l, cx);
        if let Some(lbl) = adjusted {
            self.push_toast(format!("Ajustado a {lbl} para encajar en el hueco"), Tone::Default, cx);
        }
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
        .debug_selector(move || format!("board-edit-{board}"))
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
) -> AnyElement {
    use crate::widget_grid as wg;
    let editing = app.boards.editing == Some(board);
    let layout = app.wb_layout(board, catalog, default);
    let narrow = app.view_w < 900.0;

    // Primero los que se dibujan (un widget sin nada que enseñar no ocupa sitio).
    let mut items: Vec<(&Slot, &BoardWidget, Div)> = Vec::new();
    for slot in &layout {
        let Some(meta) = catalog.iter().find(|w| w.id == slot.id) else { continue };
        let Some(body) = render(&slot.id, &slot.size, cx) else { continue };
        items.push((slot, meta, body));
    }
    let n = items.len();
    let saved: Vec<u16> = items.iter().map(|(s, _, _)| if narrow { 12 } else { span(&s.size) }).collect();
    let spans = if editing { saved } else { wg::fill_spans(&saved) };

    let mut cells: Vec<AnyElement> = Vec::new();
    let mut used: u16 = 0;
    for (i, (slot, meta, body)) in items.into_iter().enumerate() {
        let cols = spans[i];
        let id = slot.id.clone();
        // Personalizando, lo que sobra de la fila se ve punteado y admite soltar delante de este.
        if editing && used > 0 && used + cols > 12 {
            cells.push(board_gap(board, catalog, default, i, 12 - used, Some(id.clone()), p, cx));
            used = 0;
        }
        used = (used + cols) % 12;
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
            let (step_id, size_id, rm_id) = (id.clone(), id.clone(), id.clone());
            let pill = wg::edit_pill(
                format!("board-sz-{board}-{id}"),
                i,
                n,
                meta.sizes,
                &slot.size,
                "Quitar del tablero",
                move |this, d, cx| this.wb_step(board, catalog, default, &step_id, d as i64, cx),
                move |this, sz, cx| this.wb_resize(board, catalog, default, &size_id, sz, cx),
                move |this, cx| this.wb_remove(board, catalog, default, &rm_id, cx),
                p,
                cx,
            );
            let cur_idx = meta.sizes.iter().position(|s| *s == slot.size).unwrap_or(0);
            cell = wg::edit_frame(cell, p)
                .child(div().relative().w_full().h_full().flex().flex_col().opacity(0.92).child(body))
                .child(
                    div()
                        .id(ElementId::Name(format!("board-grab-{board}-{id}").into()))
                        .absolute()
                        .inset_0()
                        .rounded(px(26.0))
                        .block_mouse_except_scroll()
                        .cursor_grab()
                        .on_drag(DraggedSlot { board, id: drag_id, title: title.clone(), icon: ico, p }, |d, _offset, _w, cx| cx.new(|_| d.clone()))
                        .drag_over::<DraggedSlot>(move |s, d, _w, _cx| if d.board == board { s.border_2().border_color(p.accent).bg(p.accent.opacity(0.08)) } else { s })
                        .on_drop(cx.listener(move |this, d: &DraggedSlot, _w, cx| {
                            if d.board == board {
                                this.wb_move(board, catalog, default, &d.id, &drop_id, cx);
                            }
                        })),
                )
                .child(pill)
                .when(meta.sizes.len() > 1 && !narrow, |c| {
                    c.child(wg::resize_handle(
                        format!("board-rz-{board}-{id}"),
                        wg::ResizingWidget { target: wg::ResizeTarget::Board { board, catalog, default }, id: id.clone(), start_x: std::cell::Cell::new(None), start_size_idx: cur_idx, sizes: meta.sizes },
                        title,
                        p,
                    ))
                });
        } else {
            cell = cell.child(body);
        }
        cells.push(cell.into_any_element());
    }
    if editing {
        let rest = if used > 0 { 12 - used } else { 12 };
        cells.push(board_gap(board, catalog, default, n, rest.max(if narrow { 12 } else { 3 }), None, p, cx));
    }

    let mut wb = WidgetBoard::new(editing, p).cells(cells);
    if editing {
        wb = wb.banner(wg::edit_banner(
            &format!("board-{board}"),
            move |this, _w, cx| this.wb_reset(board, default, cx),
            |this, _w, cx| {
                this.boards.adding = !this.boards.adding;
                cx.notify();
            },
            move |this, _w, cx| this.wb_toggle_edit(board, cx),
            p,
            cx,
        ));
        if app.boards.adding {
            wb = wb.add_strip(add_strip(&layout, board, catalog, default, p, cx));
        }
    }
    wb.into_any_element()
}

/// Un hueco punteado del tablero personalizando: soltar un widget ahí lo encaja delante de `before`
/// (o al final) ajustando su tamaño si es necesario, y pulsarlo abre «Añadir widget».
#[allow(clippy::too_many_arguments)]
fn board_gap(board: &'static str, catalog: &'static [BoardWidget], default: &'static [(&'static str, &'static str)], seq: usize, span: u16, before: Option<String>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let gap_span = span.min(12);
    crate::widget_grid::dot_gap(format!("board-gap-{board}-{seq}"), gap_span, true, p)
        .drag_over::<DraggedSlot>(move |s, d, _w, _cx| if d.board == board { s.border_2().border_color(p.accent).bg(p.accent.opacity(0.09)) } else { s })
        .on_drop(cx.listener(move |this, d: &DraggedSlot, _w, cx| {
            if d.board != board {
                return;
            }
            this.wb_drop_into_gap(board, catalog, default, &d.id, before.as_deref(), gap_span, cx);
        }))
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.boards.adding = true;
            cx.notify();
        }))
        .into_any_element()
}

/// «Añadir widget»: los que no están puestos, cada uno con lo que enseña.
fn add_strip(layout: &[Slot], board: &'static str, catalog: &'static [BoardWidget], default: &'static [(&'static str, &'static str)], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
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
    surface_card(p)
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(16.0))
        .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Plus, 14.0, p.muted)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Añadir widgets")))
        .child(strip)
        .into_any_element()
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
        assert_eq!((span("xs"), span("s"), span("m"), span("l"), span("xl")), (3, 4, 6, 8, 12));
    }
}
