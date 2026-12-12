//! El motor de los tableros de widgets: Inicio, el Resumen de Marketing y el del Portal son el mismo.
//!
//! Cada tablero es un [`BoardDef`]: su clave, su catálogo y su disposición de siempre. Lo guardado
//! viaja con los ajustes (`settings.home.layout` y `settings.boards.<clave>`). Con «Personalizar»
//! los widgets se arrastran (una barra enseña dónde van a caer), cambian de ancho (XS a XL) y de
//! alto (de una a tres filas) desde su esquina o tirando de sus bordes, se quitan y se vuelven a
//! añadir; «Restablecer» vuelve a la disposición de siempre.
//!
//! La rejilla es de 12 columnas: XS = 3, S = 4, M = 6, L = 8 y XL = 12. Fuera de «Personalizar» no
//! quedan huecos: quien tiene sitio libre al lado o debajo crece ([`stretch`]), y cada widget se
//! dibuja con la densidad del sitio que ocupa de verdad.

use crate::SchwarckApp;
use crate::widget_grid as wg;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::models::HomeWidgetSlot;
use schwarck_ui::*;
use std::collections::HashMap;
use std::time::Duration;

/// Un widget puesto en un tablero, con su ancho y sus filas.
pub type Slot = HomeWidgetSlot;

/// Alto mínimo de cada fila que ocupa un widget alto.
const ROW_MIN: f32 = 216.0;

/// Un tablero: clave, catálogo y disposición de siempre (`"s2"` es un S de dos filas).
pub struct BoardDef {
    pub key: &'static str,
    pub catalog: &'static [WidgetSpec],
    pub default: &'static [(&'static str, &'static str)],
}

impl BoardDef {
    pub fn spec(&self, id: &str) -> Option<&'static WidgetSpec> {
        self.catalog.iter().find(|w| w.id == id)
    }
    fn default_layout(&self) -> Vec<Slot> {
        self.default.iter().map(|(id, size)| Slot::new(id, size)).collect()
    }
    fn is_home(&self) -> bool {
        self.key == crate::views::HOME_BOARD.key
    }
}

/// El widget tal como se pinta: la densidad es la del sitio que ocupa, no la guardada.
pub struct Shown<'a> {
    pub slot: &'a Slot,
    pub size: WidgetSize,
    pub rows: u16,
}

impl Shown<'_> {
    pub fn density(&self) -> Density {
        self.size.density()
    }
    /// Filas de una lista que caben con comodidad en cada columna.
    pub fn limit(&self) -> usize {
        self.density().list_limit() * self.rows as usize
    }
    /// Las filas que una lista enseña siempre; si el widget crece, [`FillRows`] añade las que caben.
    pub fn lines(&self) -> usize {
        if self.density().is_compact() { 4 } else { 5 }
    }
    /// Columnas para tarjetas (de tres en fila a todo lo ancho).
    pub fn cards(&self) -> u16 {
        match self.size {
            WidgetSize::Xl => 3,
            WidgetSize::L => 2,
            _ => 1,
        }
    }
    /// Columnas para una lista de filas con varias cosas cada una.
    pub fn columns(&self) -> u16 {
        if self.size == WidgetSize::Xl { 2 } else { 1 }
    }
    /// El más estrecho: solo cabe lo esencial de cada fila.
    pub fn tight(&self) -> bool {
        self.size == WidgetSize::Xs
    }
}

/// Dónde caería el widget que se arrastra: el de al lado y si va detrás.
#[derive(Debug, Clone, PartialEq)]
struct DropAt {
    board: &'static str,
    id: String,
    after: bool,
}

/// Lo que recuerdan los tableros mientras la app está abierta.
#[derive(Default)]
pub struct BoardsUi {
    /// El tablero que se está personalizando (Inicio lleva el suyo en `home_editing`).
    pub editing: Option<&'static str>,
    /// El tablero de «Añadir widget».
    pub gallery: Option<&'static BoardDef>,
    layouts: HashMap<&'static str, Vec<Slot>>,
    drop_at: Option<DropAt>,
}

/// Limpia una disposición guardada: sin widgets que ya no existan, sin repetidos y con tamaños que
/// el widget admita. Sin nada guardado, la de siempre; quitarlos todos se respeta.
pub fn normalize_layout(saved: Option<Vec<Slot>>, b: &BoardDef) -> Vec<Slot> {
    let Some(list) = saved else { return b.default_layout() };
    let mut out: Vec<Slot> = Vec::new();
    for s in list {
        let Some(w) = b.spec(&s.id) else { continue };
        if out.iter().any(|o| o.id == s.id) {
            continue;
        }
        let size = if w.sizes.contains(&s.size.as_str()) { s.size.clone() } else { w.default_size.to_string() };
        out.push(Slot::new(&s.id, &size).with_rows(s.rows() as u64));
    }
    out
}

/// El arrastre de un widget.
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
        widget_drag_preview(self.title.clone(), self.icon, self.p)
    }
}

impl SchwarckApp {
    pub fn wb_editing(&self, b: &BoardDef) -> bool {
        if b.is_home() { self.home_editing } else { self.boards.editing == Some(b.key) }
    }

    pub fn wb_toggle_edit(&mut self, b: &'static BoardDef, cx: &mut Context<Self>) {
        if b.is_home() {
            self.home_editing = !self.home_editing;
        } else {
            self.boards.editing = if self.boards.editing == Some(b.key) { None } else { Some(b.key) };
        }
        self.home_context_menu = None;
        self.boards.drop_at = None;
        cx.notify();
    }

    pub fn wb_layout(&self, b: &BoardDef) -> Vec<Slot> {
        if b.is_home() {
            return self.home_layout.clone();
        }
        match self.boards.layouts.get(b.key) {
            Some(l) => l.clone(),
            None => normalize_layout(self.db.load_board_layout_raw(b.key), b),
        }
    }

    fn wb_store(&mut self, b: &BoardDef, layout: Vec<Slot>, cx: &mut Context<Self>) {
        if b.is_home() {
            self.home_layout = layout;
            self.save_home_layout_now();
        } else {
            let _ = self.db.save_board_layout_raw(b.key, &layout);
            self.boards.layouts.insert(b.key, layout);
        }
        cx.notify();
    }

    /// Cambia el widget `id` y guarda, si de verdad cambió.
    fn wb_change(&mut self, b: &BoardDef, id: &str, f: impl FnOnce(&mut Slot), cx: &mut Context<Self>) -> bool {
        let mut l = self.wb_layout(b);
        let Some(s) = l.iter_mut().find(|s| s.id == id) else { return false };
        let before = s.clone();
        f(s);
        let changed = *s != before;
        if changed {
            self.wb_store(b, l, cx);
        }
        changed
    }

    /// Pone `id` justo antes (o después) de `target`.
    pub fn wb_move(&mut self, b: &BoardDef, id: &str, target: &str, after: bool, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(b);
        let Some(from) = l.iter().position(|s| s.id == id).filter(|_| id != target) else { return };
        let s = l.remove(from);
        let Some(to) = l.iter().position(|s| s.id == target) else { return };
        l.insert(to + after as usize, s);
        self.wb_store(b, l, cx);
    }

    /// Un paso a la izquierda (-1) o a la derecha (+1).
    pub fn wb_step(&mut self, b: &BoardDef, id: &str, delta: isize, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(b);
        let Some(i) = l.iter().position(|s| s.id == id) else { return };
        let Some(j) = i.checked_add_signed(delta).filter(|j| *j < l.len()) else { return };
        l.swap(i, j);
        self.wb_store(b, l, cx);
    }

    /// Cambia el ancho, con una animación desde el que tenía.
    pub fn wb_resize(&mut self, b: &BoardDef, id: &str, size: &str, cx: &mut Context<Self>) {
        let old = self.wb_layout(b).iter().find(|s| s.id == id).map_or(12.0, |s| widget_span(&s.size) as f32);
        if !self.wb_change(b, id, |s| s.size = size.to_string(), cx) {
            return;
        }
        let new = widget_span(size) as f32;
        let key = format!("{}/{id}", b.key);
        let from_w = self.widget_widths.width_of(&key).unwrap_or(old * 96.0);
        self.home_resize_seq = self.home_resize_seq.wrapping_add(1);
        let seq = self.home_resize_seq;
        self.home_resize_anim = Some((key, seq, from_w, (from_w * (new / old)).clamp(240.0, 1640.0), new > old));
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_millis(280)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.home_resize_anim.as_ref().is_some_and(|a| a.1 == seq) {
                    this.home_resize_anim = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Cambia el alto: de una a tres filas.
    pub fn wb_set_rows(&mut self, b: &BoardDef, id: &str, rows: u16, cx: &mut Context<Self>) {
        self.wb_change(b, id, |s| *s = s.clone().with_rows(rows as u64), cx);
    }

    pub fn wb_remove(&mut self, b: &BoardDef, id: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(b);
        l.retain(|s| s.id != id);
        self.wb_store(b, l, cx);
    }

    pub fn wb_add(&mut self, b: &BoardDef, id: &str, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(b);
        if let Some(w) = b.spec(id).filter(|_| !l.iter().any(|s| s.id == id)) {
            l.push(Slot::new(id, w.default_size));
            self.wb_store(b, l, cx);
        }
    }

    /// Suelta `id` en un hueco de `free` columnas, delante de `before` (o al final). Si no cabe, se
    /// queda con el mayor tamaño que entra.
    pub fn wb_drop_into_gap(&mut self, b: &BoardDef, id: &str, before: Option<&str>, free: u16, cx: &mut Context<Self>) {
        let mut l = self.wb_layout(b);
        let Some(from) = l.iter().position(|s| s.id == id) else { return };
        let mut slot = l.remove(from);
        let mut fitted = None;
        if widget_span(&slot.size) > free
            && let Some(fit) = WidgetSize::fit_columns(free)
            && b.spec(id).is_some_and(|w| w.sizes.contains(&fit.as_str()))
        {
            slot.size = fit.as_str().to_string();
            fitted = Some(fit.label());
        }
        let at = before.and_then(|x| l.iter().position(|s| s.id == x)).unwrap_or(l.len());
        l.insert(at, slot);
        self.wb_store(b, l, cx);
        if let Some(label) = fitted {
            self.push_toast(format!("Ajustado a {label} para encajar en el hueco"), Tone::Default, cx);
        }
    }

    pub fn wb_reset(&mut self, b: &BoardDef, cx: &mut Context<Self>) {
        self.wb_store(b, b.default_layout(), cx);
        self.push_toast("El tablero vuelve a estar como venía", Tone::Default, cx);
    }

    /// «Añadir widget»: la misma ventana para todos los tableros.
    pub fn wb_open_gallery(&mut self, b: &'static BoardDef, window: &mut Window, cx: &mut Context<Self>) {
        self.boards.gallery = Some(b);
        self.open_modal(crate::ModalKind::WidgetGallery, window, cx);
    }

    fn wb_hint(&mut self, at: Option<DropAt>, cx: &mut Context<Self>) {
        if self.boards.drop_at != at {
            self.boards.drop_at = at;
            cx.notify();
        }
    }
}

/// El botón «Personalizar» (mientras se personaliza, «Listo» vive en la barra de ayuda).
pub fn edit_button(app: &SchwarckApp, b: &'static BoardDef, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    (!app.wb_editing(b)).then(|| {
        hero_button_icon(ElementId::Name(format!("board-edit-{}", b.key).into()), IconName::Sliders, "Personalizar", BtnVariant::Secondary, p)
            .debug_selector(|| format!("board-edit-{}", b.key))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(b, cx)))
            .into_any_element()
    })
}

/// El tablero. `render` dibuja cada widget para el sitio que ocupa.
pub fn board_view(app: &SchwarckApp, b: &'static BoardDef, p: Palette, cx: &mut Context<SchwarckApp>, mut render: impl FnMut(&Shown, &mut Context<SchwarckApp>) -> AnyElement) -> AnyElement {
    let editing = app.wb_editing(b);
    let layout: Vec<Slot> = app.wb_layout(b).into_iter().filter(|s| b.spec(&s.id).is_some()).collect();
    if layout.is_empty() && !editing {
        return empty_board(b, p, cx);
    }
    let narrow = app.view_w < 900.0;
    let n = layout.len();
    let mut placed = pack(&layout.iter().map(|s| if narrow { (GRID_COLS, 1) } else { (widget_span(&s.size), s.rows()) }).collect::<Vec<_>>());
    if !editing {
        stretch(&mut placed);
    }

    let mut cells: Vec<AnyElement> = Vec::with_capacity(n + 3);
    for (i, (slot, at)) in layout.iter().zip(&placed).enumerate() {
        let Some(spec) = b.spec(&slot.id) else { continue };
        let size = if narrow { WidgetSize::for_width(app.view_w - 56.0) } else { WidgetSize::for_columns(at.span) };
        let key = format!("{}/{}", b.key, slot.id);
        let inner = div().w_full().h_full().flex_1().min_w(px(0.0)).flex().flex_col().child(render(&Shown { slot, size, rows: at.rows }, cx));
        let content: AnyElement = match &app.home_resize_anim {
            Some((k, seq, from_w, to_w, expanding)) if *k == key => animate_widget_expand_contract(ElementId::Name(format!("wb-rz-{key}-{seq}").into()), *from_w, *to_w, *expanding, inner).into_any_element(),
            _ => animate_row_enter(ElementId::Name(format!("wb-in-{key}").into()), i, inner).into_any_element(),
        };
        let (widths, measured) = (app.widget_widths.clone(), key.clone());
        let mut cell = div()
            .on_children_prepainted(move |bounds, _w, _cx| {
                if let Some(first) = bounds.first() {
                    widths.record_width(&measured, first.size.width.into());
                }
            })
            .id(ElementId::Name(format!("wb-{key}").into()))
            .debug_selector(|| format!("{}-slot-{}", b.key, slot.id))
            .relative()
            .col_start(at.col as i16 + 1)
            .col_end(at.end_col() as i16 + 1)
            .row_start(at.row as i16 + 1)
            .row_end(at.end_row() as i16 + 1)
            .min_w(px(0.0))
            .when(at.rows > 1, |d| d.min_h(px(at.rows as f32 * (ROW_MIN + Space::L.f32()) - Space::L.f32())))
            .flex()
            .flex_col();
        cell = if editing { editing_cell(app, b, spec, slot, i, n, narrow, cell, content, p, cx) } else { plain_cell(app, b, spec, slot, narrow, cell.child(content), p, cx) };
        cells.push(cell.into_any_element());
    }

    let mut board = WidgetBoard::new(editing, p);
    if editing {
        for run in free_runs(&placed) {
            let before = run.before.and_then(|i| layout.get(i)).map(|s| s.id.clone());
            cells.push(free_cell(b, run, before, p, cx));
        }
        board = board.banner(wg::edit_banner(b, p, cx));
    }
    board.cells(cells).into_any_element()
}

/// Un tablero sin widgets: un botón de rayas que entra en «Personalizar».
fn empty_board(b: &'static BoardDef, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    div()
        .id(ElementId::Name(format!("board-empty-{}", b.key).into()))
        .w_full()
        .rounded_token(Radius::Panel)
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .p_token(Space::Xxl)
        .flex()
        .justify_center()
        .text_sm()
        .text_color(p.muted)
        .cursor_pointer()
        .hover(move |s| s.text_color(p.fg))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(b, cx)))
        .child("Este tablero está vacío. Toca para añadir widgets.")
        .into_any_element()
}

/// Un widget fuera de «Personalizar»: con el botón derecho (o su «⋯»), su tamaño y quitarlo.
#[allow(clippy::too_many_arguments)]
fn plain_cell(app: &SchwarckApp, b: &'static BoardDef, spec: &'static WidgetSpec, slot: &Slot, narrow: bool, cell: Stateful<Div>, p: Palette, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let key = format!("{}/{}", b.key, slot.id);
    let open = matches!(&app.home_context_menu, Some(crate::HomeContextMenu::Widget(k)) if *k == key);
    let cell = cell.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, _ev, _w, cx| {
            cx.stop_propagation();
            this.toggle_home_context_menu(crate::HomeContextMenu::Widget(key.clone()), cx);
        }),
    );
    if !open {
        return cell;
    }
    let mut items: Vec<AnyElement> = Vec::new();
    if !narrow {
        let line = |label: &'static str, group: Vec<AnyElement>| {
            div()
                .px_token(Space::S)
                .py_token(Space::Xs)
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::S)
                .child(div().text_xs().text_color(p.muted).child(label))
                .child(toggle_button_group(group, p))
                .into_any_element()
        };
        let widths = spec.sizes.iter().map(|&sz| {
            let id = slot.id.clone();
            toggle_group_item_compact(ElementId::Name(format!("wctx-sz-{}-{sz}", slot.id).into()), sz.to_uppercase(), slot.size == sz, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.home_context_menu = None;
                    this.wb_resize(b, &id, sz, cx);
                }))
                .into_any_element()
        });
        items.push(line("Ancho", widths.collect()));
        let heights = (1..=MAX_WIDGET_ROWS).map(|r| {
            let id = slot.id.clone();
            toggle_group_item_compact(ElementId::Name(format!("wctx-h-{}-{r}", slot.id).into()), r.to_string(), slot.rows() == r, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.home_context_menu = None;
                    this.wb_set_rows(b, &id, r, cx);
                }))
                .into_any_element()
        });
        items.push(line("Alto", heights.collect()));
        items.push(separator_h(p).into_any_element());
    }
    items.push(
        dropdown_item(ElementId::Name(format!("wctx-edit-{}", slot.id).into()), Some(IconName::Sliders), "Personalizar tablero", None, None, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.wb_toggle_edit(b, cx)))
            .into_any_element(),
    );
    let id = slot.id.clone();
    items.push(
        dropdown_item(ElementId::Name(format!("wctx-rm-{}", slot.id).into()), Some(IconName::TrashBin), "Quitar del tablero", None, None, true, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.home_context_menu = None;
                this.wb_remove(b, &id, cx);
            }))
            .into_any_element(),
    );
    cell.child(div().absolute().top(px(40.0)).right_3().child(context_menu_popover_flip(app.context_menu_seq, Some(SharedString::from(spec.title)), items, 248.0, 42.0, p)))
}

/// Un widget mientras se personaliza: se arrastra, recibe a otros y lleva sus controles.
#[allow(clippy::too_many_arguments)]
fn editing_cell(app: &SchwarckApp, b: &'static BoardDef, spec: &'static WidgetSpec, slot: &Slot, i: usize, n: usize, narrow: bool, cell: Stateful<Div>, content: AnyElement, p: Palette, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let id = &slot.id;
    let title = SharedString::from(spec.title);
    let hint = app.boards.drop_at.as_ref().filter(|d| d.board == b.key && d.id == *id).map(|d| d.after);
    let (over_id, drop_id) = (id.clone(), id.clone());
    let mut cell = widget_edit_frame(cell, p)
        .child(div().relative().w_full().h_full().flex_1().flex().flex_col().opacity(0.92).child(content))
        // Lo de dentro no se pulsa: esta capa se queda con el ratón (y por eso es la que se arrastra
        // y la que recibe), pero deja pasar la rueda para que la página siga bajando.
        .child(
            div()
                .id(ElementId::Name(format!("board-grab-{}-{id}", b.key).into()))
                .absolute()
                .inset_0()
                .rounded_token(Radius::Panel)
                .block_mouse_except_scroll()
                .cursor_grab()
                .on_drag(DraggedSlot { board: b.key, id: id.clone(), title: title.clone(), icon: spec.icon, p }, |d, _offset, _w, cx| cx.new(|_| d.clone()))
                .drag_over::<DraggedSlot>(move |s, d, _w, _cx| if d.board == b.key { s.border_2().border_color(p.accent).bg(p.accent.opacity(0.08)) } else { s })
                .on_drag_move(cx.listener(move |this, ev: &gpui::DragMoveEvent<DraggedSlot>, _w, cx| {
                    let d = ev.drag(cx);
                    if d.board != b.key {
                        return;
                    }
                    let mine = this.boards.drop_at.as_ref().is_some_and(|x| x.board == b.key && x.id == over_id);
                    if ev.bounds.contains(&ev.event.position) && d.id != over_id {
                        this.wb_hint(Some(DropAt { board: b.key, id: over_id.clone(), after: ev.event.position.x > ev.bounds.center().x }), cx);
                    } else if mine {
                        this.wb_hint(None, cx);
                    }
                }))
                .on_drop(cx.listener(move |this, d: &DraggedSlot, _w, cx| {
                    let after = this.boards.drop_at.take().is_some_and(|x| x.id == drop_id && x.after);
                    if d.board == b.key {
                        this.wb_move(b, &d.id, &drop_id, after, cx);
                    }
                    cx.notify();
                })),
        );
    // Dónde va a caer: una barra al lado por el que entra.
    if let Some(after) = hint {
        let bar = div().absolute().top_2().bottom_2().w(Space::Xs.px()).rounded_full().bg(p.accent).debug_selector(|| "board-drop-bar".into());
        cell = cell.child(if after { bar.right(px(-12.0)) } else { bar.left(px(-12.0)) });
    }
    cell = cell.child(wg::edit_pill(b, spec, slot, i, n, narrow, p, cx));
    if !narrow {
        cell = cell.child(wg::resize_handle(b, spec, slot, wg::ResizeAxis::Width, p)).child(wg::resize_handle(b, spec, slot, wg::ResizeAxis::Height, p));
    }
    cell
}

/// Un hueco punteado: soltar un widget ahí lo encaja, y pulsarlo abre «Añadir widget».
fn free_cell(b: &'static BoardDef, run: FreeRun, before: Option<String>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let hint = WidgetSize::fit_columns(run.span).map(|s| SharedString::from(format!("Cabe hasta {}", s.label())));
    widget_dot_gap(ElementId::Name(format!("board-gap-{}-{}-{}", b.key, run.row, run.col).into()), run.span, true, hint, p)
        .col_start(run.col as i16 + 1)
        .col_end((run.col + run.span) as i16 + 1)
        .row_start(run.row as i16 + 1)
        .row_end(run.row as i16 + 2)
        .drag_over::<DraggedSlot>(move |s, d, _w, _cx| if d.board == b.key { s.border_2().border_color(p.accent).bg(p.accent.opacity(0.09)) } else { s })
        .on_drop(cx.listener(move |this, d: &DraggedSlot, _w, cx| {
            this.boards.drop_at = None;
            if d.board == b.key {
                this.wb_drop_into_gap(b, &d.id, before.as_deref(), run.span, cx);
            }
        }))
        .on_click(cx.listener(move |this, _ev, w, cx| this.wb_open_gallery(b, w, cx)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn w(id: &'static str, sizes: &'static [&'static str], default_size: &'static str) -> WidgetSpec {
        WidgetSpec { id, title: id, desc: "", icon: IconName::Star, sizes, default_size }
    }
    static B: BoardDef = BoardDef { key: "prueba", catalog: &[w("a", &["s", "m"], "s"), w("b", &["m", "l", "xl"], "l"), w("c", &["xl"], "xl")], default: &[("c", "xl"), ("a", "s2"), ("b", "l")] };

    #[test]
    fn a_saved_layout_is_cleaned_and_falls_back_to_the_default() {
        let show = |v: Vec<Slot>| v.into_iter().map(|s| format!("{}:{}{}", s.id, s.size, s.rows())).collect::<Vec<_>>();
        let read = |raw: &str| show(normalize_layout(serde_json::from_str(raw).ok(), &B));
        assert_eq!(show(normalize_layout(None, &B)), ["c:xl1", "a:s2", "b:l1"]);
        assert_eq!(read("roto"), ["c:xl1", "a:s2", "b:l1"]);
        // Un widget que ya no existe se va, un repetido también, y el tamaño y el alto que no valen se corrigen.
        assert_eq!(read(r#"[{"id":"b","size":"s"},{"id":"zz","size":"m"},{"id":"a","size":"m","rows":9},{"id":"b","size":"xl"}]"#), ["b:l1", "a:m3"]);
        assert!(read("[]").is_empty());
    }
}
