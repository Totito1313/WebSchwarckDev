//! Negocio › Biblioteca 1:1 con `Biblioteca`, `SectionForm` y `BlockForm` de
//! `src/ui/negocio/screens/Ajustes.jsx`: los textos (secciones) y los bloques de propuesta que se
//! reutilizan en las facturas, cotizaciones y propuestas. Las reglas están en
//! `schwarck_core::negocio` (`library`, `lib_filter`, `lib_save_*`…).

use crate::pages_view::{below_end, menu_row, panel_box};
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::editor::{BLOCK_KINDS, block, block_label, uid};
use schwarck_core::negocio::{self as ng, LibItem};
use schwarck_ui::*;
use serde_json::{Value, json};

/// Los campos de un elemento de un bloque con lista.
pub struct ItemInputs {
    /// El elemento como estaba (para no perder campos que no se editan aquí).
    pub base: Value,
    pub short: Vec<(&'static str, Entity<InputState>)>,
    pub image: Option<Entity<InputState>>,
    pub long: Vec<(&'static str, Entity<TextareaState>)>,
}

/// `SectionForm` o `BlockForm` abiertos.
pub struct LibEdit {
    pub section: bool,
    /// La entrada que se edita (sin ella, una nueva).
    pub entry_id: Option<String>,
    /// El tipo de bloque (`BLOCKS[kind]`).
    pub kind: String,
    pub category: String,
    /// El bloque tal cual (lo que no tiene campo aquí se guarda igual).
    pub block: Value,
    pub label: Entity<InputState>,
    pub title: Entity<InputState>,
    pub body: Entity<TextareaState>,
    pub image: Entity<InputState>,
    pub caption: Entity<InputState>,
    pub items: Vec<ItemInputs>,
    pub error: bool,
    pub seq: u64,
}

pub struct BibliotecaUi {
    pub search: Entity<InputState>,
    /// «Todo», «Secciones» o «Bloques».
    pub show: &'static str,
    /// El tipo de sección elegido ("" = todos).
    pub cat: &'static str,
    /// El menú abierto: `add` o `item:<s|b>:<id>`.
    pub menu: Option<String>,
    pub seq: u64,
    pub edit: Option<LibEdit>,
}

impl BibliotecaUi {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar…"));
        cx.subscribe_in(&search, window, |_this, _st, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self { search, show: "all", cat: "", menu: None, seq: 0, edit: None }
    }

    /// Los campos de una línea (para el anillo de foco).
    pub fn inputs(&self) -> Vec<&Entity<InputState>> {
        let mut out = vec![&self.search];
        if let Some(e) = &self.edit {
            out.extend([&e.label, &e.title, &e.image, &e.caption]);
            for it in &e.items {
                out.extend(it.short.iter().map(|(_, x)| x));
                out.extend(it.image.iter());
            }
        }
        out
    }

    pub fn text_areas(&self) -> Vec<&Entity<TextareaState>> {
        let mut out = Vec::new();
        if let Some(e) = &self.edit {
            out.push(&e.body);
            for it in &e.items {
                out.extend(it.long.iter().map(|(_, x)| x));
            }
        }
        out
    }
}

fn new_input(window: &mut Window, cx: &mut Context<SchwarckApp>, value: &str, placeholder: &str) -> Entity<InputState> {
    let (value, placeholder) = (value.to_string(), placeholder.to_string());
    cx.new(|cx| {
        let mut s = InputState::new(window, cx).placeholder(placeholder);
        s.set_value(value, window, cx);
        s
    })
}

fn new_area(window: &mut Window, cx: &mut Context<SchwarckApp>, value: &str, rows: usize, placeholder: &str) -> Entity<TextareaState> {
    let (value, placeholder) = (value.to_string(), placeholder.to_string());
    cx.new(|cx| {
        let mut s = TextareaState::new(window, cx).rows(rows).placeholder(placeholder);
        s.set_value(value, window, cx);
        s
    })
}

fn item_inputs(kind: &str, it: &Value, window: &mut Window, cx: &mut Context<SchwarckApp>) -> ItemInputs {
    let mut keys: Vec<&'static str> = ng::item_keys(kind).to_vec();
    // Un elemento guardado con campos de otro tipo: también se editan.
    for k in ["when", "name", "role", "title", "quote", "text", "image"] {
        if it.get(k).is_some() && !keys.contains(&k) {
            keys.push(k);
        }
    }
    let val = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut out = ItemInputs { base: it.clone(), short: Vec::new(), image: None, long: Vec::new() };
    for k in keys {
        if ng::ROW_KEYS.contains(&k) {
            out.short.push((k, new_input(window, cx, &val(k), ng::field_label(k))));
        } else if k == "image" {
            out.image = Some(new_input(window, cx, &val(k), ng::field_label(k)));
        } else {
            out.long.push((k, new_area(window, cx, &val(k), 2, ng::field_label(k))));
        }
    }
    out
}

impl SchwarckApp {
    /// «Sección» / «Editar» de una sección: abre `SectionForm`.
    pub fn lib_open_section(&mut self, entry: Option<&LibItem>, window: &mut Window, cx: &mut Context<Self>) {
        let title = entry.map(|x| x.title.clone()).unwrap_or_default();
        let body = entry.map(|x| x.body.clone()).unwrap_or_default();
        let edit = LibEdit {
            section: true,
            entry_id: entry.map(|x| x.id.clone()),
            kind: String::new(),
            category: entry.map(|x| x.category.clone()).unwrap_or_default(),
            block: Value::Null,
            label: new_input(window, cx, "", ""),
            title: new_input(window, cx, &title, "Garantía"),
            body: new_area(window, cx, &body, 9, ""),
            image: new_input(window, cx, "", ""),
            caption: new_input(window, cx, "", ""),
            items: Vec::new(),
            error: false,
            seq: self.lib.seq + 1,
        };
        self.lib_show_edit(edit, window, cx);
    }

    /// «Bloque de propuesta» › tipo, o «Editar» de un bloque guardado: abre `BlockForm`.
    pub fn lib_open_block(&mut self, entry: Option<&LibItem>, kind: &str, window: &mut Window, cx: &mut Context<Self>) {
        let b = match entry {
            Some(x) => x.block.clone(),
            None => {
                let mut b = block(kind, json!({}));
                if let Some(m) = b.as_object_mut() {
                    m.remove("id");
                }
                b
            }
        };
        let kind = b.get("kind").and_then(Value::as_str).unwrap_or("text").to_string();
        let s = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let label = entry.map(|x| x.title.clone()).unwrap_or_else(|| block_label(&kind).to_string());
        let items: Vec<Value> = b.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let items = items.iter().map(|it| item_inputs(&kind, it, window, cx)).collect();
        let edit = LibEdit {
            section: false,
            entry_id: entry.map(|x| x.id.clone()),
            kind: kind.clone(),
            category: String::new(),
            label: new_input(window, cx, &label, ""),
            title: new_input(window, cx, &s("title"), block_label(&kind)),
            body: new_area(window, cx, &s("body"), 6, ""),
            image: new_input(window, cx, &s("image"), "https://…"),
            caption: new_input(window, cx, &s("caption"), ""),
            items,
            block: b,
            error: false,
            seq: self.lib.seq + 1,
        };
        self.lib_show_edit(edit, window, cx);
    }

    fn lib_show_edit(&mut self, edit: LibEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.lib.seq += 1;
        self.lib.menu = None;
        let first = if edit.section { edit.title.clone() } else { edit.label.clone() };
        self.lib.edit = Some(edit);
        self.active_modal = Some(ModalKind::LibEdit);
        first.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub fn lib_close(&mut self, cx: &mut Context<Self>) {
        self.lib.edit = None;
        self.close_modal(cx);
    }

    fn lib_item_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.lib.edit.as_ref().map(|e| e.kind.clone()) else { return };
        let it = ng::empty_item(&kind, uid());
        let inputs = item_inputs(&kind, &it, window, cx);
        if let Some(e) = self.lib.edit.as_mut() {
            e.items.push(inputs);
        }
        cx.notify();
    }

    fn lib_item_move(&mut self, i: usize, step: i64, cx: &mut Context<Self>) {
        if let Some(e) = self.lib.edit.as_mut() {
            let to = i as i64 + step;
            if i < e.items.len() && to >= 0 && (to as usize) < e.items.len() {
                let x = e.items.remove(i);
                e.items.insert(to as usize, x);
            }
        }
        cx.notify();
    }

    fn lib_item_remove(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(e) = self.lib.edit.as_mut()
            && i < e.items.len()
        {
            e.items.remove(i);
        }
        cx.notify();
    }

    fn lib_set_category(&mut self, c: &str, cx: &mut Context<Self>) {
        if let Some(e) = self.lib.edit.as_mut() {
            e.category = if e.category == c { String::new() } else { c.to_string() };
        }
        cx.notify();
    }

    /// «Guardar»: la sección (con título) o el bloque, en los ajustes.
    pub fn lib_submit(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.lib.edit.as_mut() else { return };
        let read = |st: &Entity<InputState>, cx: &Context<SchwarckApp>| st.read(cx).value().to_string();
        if e.section {
            let title = read(&e.title, cx).trim().to_string();
            if title.is_empty() {
                e.error = true;
                cx.notify();
                return;
            }
            let body = e.body.read(cx).value().to_string();
            let id = e.entry_id.clone().unwrap_or_else(uid);
            let category = e.category.clone();
            self.neg_put(|s| ng::lib_save_section(s, &id, &title, &body, &category), cx);
            self.push_toast("Sección guardada en la biblioteca", Tone::Success, cx);
        } else {
            let mut b = e.block.clone();
            let title = read(&e.title, cx);
            b["title"] = json!(title);
            if b.get("body").is_some() {
                b["body"] = json!(e.body.read(cx).value().to_string());
            }
            if b.get("image").is_some() && b.get("items").is_none() {
                b["image"] = json!(read(&e.image, cx));
                b["caption"] = json!(read(&e.caption, cx));
            }
            if b.get("items").is_some() {
                let items: Vec<Value> = e
                    .items
                    .iter()
                    .map(|it| {
                        let mut v = it.base.clone();
                        for (k, st) in &it.short {
                            v[*k] = json!(read(st, cx));
                        }
                        if let Some(st) = &it.image {
                            v["image"] = json!(read(st, cx));
                        }
                        for (k, st) in &it.long {
                            v[*k] = json!(st.read(cx).value().to_string());
                        }
                        v
                    })
                    .collect();
                b["items"] = Value::Array(items);
            }
            let label = {
                let l = read(&e.label, cx).trim().to_string();
                if !l.is_empty() {
                    l
                } else if !title.trim().is_empty() {
                    title.clone()
                } else {
                    block_label(&e.kind).to_string()
                }
            };
            let id = e.entry_id.clone().unwrap_or_else(uid);
            self.neg_put(|s| ng::lib_save_block(s, &id, &label, &b), cx);
            self.push_toast("Bloque guardado en la biblioteca", Tone::Success, cx);
        }
        self.lib_close(cx);
    }

    fn lib_toggle_menu(&mut self, key: String, cx: &mut Context<Self>) {
        if self.lib.menu.as_deref() == Some(key.as_str()) {
            self.lib.menu = None;
        } else {
            self.lib.seq += 1;
            self.lib.menu = Some(key);
        }
        cx.notify();
    }

    fn lib_action(&mut self, x: &LibItem, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.lib.menu = None;
        match action {
            "edit" => {
                if x.section {
                    self.lib_open_section(Some(x), window, cx);
                } else {
                    self.lib_open_block(Some(x), "", window, cx);
                }
            }
            "dup" => {
                let id = uid();
                self.neg_put(|s| ng::lib_duplicate(s, x, &id), cx);
                self.push_toast("Duplicado", Tone::Success, cx);
            }
            "up" => self.neg_put(|s| ng::lib_move(s, x.section, x.i, -1), cx),
            "down" => self.neg_put(|s| ng::lib_move(s, x.section, x.i, 1), cx),
            "remove" => {
                self.alert_seq += 1;
                self.confirm_delete = Some(ConfirmDelete {
                    table: if x.section { "__lib_section__" } else { "__lib_block__" },
                    ids: vec![x.id.clone()],
                    heading: format!("¿Quitar «{}» de la biblioteca?", x.title),
                    message: "Los documentos que ya lo llevan no cambian.".into(),
                    close_editor: false,
                });
            }
            _ => {}
        }
        cx.notify();
    }

    /// Lo que confirma el aviso de la biblioteca. Devuelve si era suyo.
    pub fn lib_confirmed(&mut self, table: &str, ids: &[String], cx: &mut Context<Self>) -> bool {
        let section = match table {
            "__lib_section__" => true,
            "__lib_block__" => false,
            _ => return false,
        };
        if let Some(id) = ids.first() {
            let id = id.clone();
            self.neg_put(move |s| ng::lib_remove(s, section, &id), cx);
        }
        true
    }
}

/* ── La pantalla ─────────────────────────────────────────────────────── */

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.lib;
    let all = ng::library(&app.biz);
    let n_sections = all.iter().filter(|x| x.section).count();
    let n_blocks = all.len() - n_sections;
    let query = ui.search.read(cx).value().to_string();
    let items = ng::lib_filter(&all, ui.show, ui.cat, &query);
    let used = ng::lib_used_cats(&app.biz);
    let uses = ng::lib_uses(app.snapshot.docs.iter().map(|d| &d.extra));

    // La barra: buscar, qué mostrar, «Sección» y «Bloque de propuesta».
    let search = div().w(px(256.0)).child(hero_field_group(
        div()
            .flex()
            .items_center()
            .pl(px(12.0))
            .child(icon(IconName::Magnifier, 16.0, p.muted))
            .child(Input::new(&ui.search).appearance(false).px(px(8.0)).py(px(6.0)).cleanable(true).w_full())
            .into_any_element(),
        app.focused_input == Some(ui.search.entity_id()),
        false,
        p,
    ));
    // Qué mostrar: pestañas con su indicador que se desliza.
    let shows: [(&'static str, String, Option<IconName>); 3] =
        [("all", format!("Todo {}", all.len()), None), ("sections", format!("Secciones {n_sections}"), Some(IconName::SquareArticle)), ("blocks", format!("Bloques {n_blocks}"), Some(IconName::LayoutHeaderCellsLarge))];
    let show_idx = shows.iter().position(|(k, _, _)| *k == ui.show).unwrap_or(0);
    let show_items: Vec<AnyElement> = shows
        .into_iter()
        .enumerate()
        .map(|(i, (k, label, ico))| {
            tab_item(ElementId::Name(format!("lib-show-{k}").into()), ico, label, i == show_idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.lib.show = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let seg = sliding_tabs(&app.tabs_reg, "lib-show", show_idx, TabsVariant::Track, show_items, p);
    let mut add_block = div().relative().child(
        hero_button_icon("lib-add-block", IconName::Plus, "Bloque de propuesta", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.lib_toggle_menu("add".into(), cx))),
    );
    if ui.menu.as_deref() == Some("add") {
        let rows: Vec<AnyElement> = BLOCK_KINDS
            .iter()
            .map(|&(k, label)| {
                menu_row(format!("lib-kind-{k}"), Some(IconName::LayoutHeaderCellsLarge), label, None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.lib_open_block(None, k, w, cx)))
                    .into_any_element()
            })
            .collect();
        add_block = add_block.child(below_end(ui.seq, 36.0, panel_box(224.0, rows, p)));
    }
    let bar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(search)
        .child(seg)
        .child(div().flex_1())
        .child(hero_button_icon("lib-add-section", IconName::Plus, "Sección", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, w, cx| this.lib_open_section(None, w, cx))))
        .child(add_block);

    let mut col = div().w_full().flex().flex_col().gap(px(16.0)).child(page_header("Negocio", "Biblioteca", "Los textos y bloques que reutilizas en tus facturas, cotizaciones y propuestas.", None, p)).child(bar);

    // Los tipos de sección, cuando hay más de uno: también con su indicador deslizante.
    if used.len() > 1 && ui.show != "blocks" {
        let cats: Vec<&'static str> = std::iter::once("").chain(used.iter().copied()).collect();
        let cat_idx = cats.iter().position(|c| *c == ui.cat).unwrap_or(0);
        let cat_items: Vec<AnyElement> = cats
            .iter()
            .copied()
            .enumerate()
            .map(|(i, c)| {
                tab_item(ElementId::Name(format!("lib-cat-{c}").into()), None, if c.is_empty() { "Todos los tipos" } else { c }, i == cat_idx, TabsVariant::Track, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.lib.cat = c;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        col = col.child(sliding_tabs(&app.tabs_reg, "lib-cats", cat_idx, TabsVariant::Track, cat_items, p));
    }

    if all.is_empty() {
        let first = hero_button_icon("lib-first", IconName::Plus, "Primera sección", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.lib_open_section(None, w, cx))).into_any_element();
        return col
            .child(empty_state(IconName::BookOpen, "La biblioteca está vacía", "Guarda aquí los textos que repites (términos, garantías, condiciones de pago) y los bloques de propuesta que reutilizas.", Some(first), p))
            .into_any_element();
    }
    if items.is_empty() {
        return col.child(empty_state(IconName::BookOpen, "Nada coincide", "Prueba con otra palabra o quita el filtro.", None, p)).into_any_element();
    }

    // Las tarjetas, en tres columnas que se reparten el ancho.
    let mut grid = div().w_full().flex().flex_wrap().gap(px(16.0));
    for x in items {
        grid = grid.child(lib_card(app, &x, n_sections, n_blocks, &uses, p, cx));
    }
    col.child(grid).into_any_element()
}

fn lib_card(app: &SchwarckApp, x: &LibItem, n_sections: usize, n_blocks: usize, uses: &std::collections::HashMap<String, usize>, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let key = format!("item:{}:{}", if x.section { "s" } else { "b" }, x.id);
    let total = if x.section { n_sections } else { n_blocks };
    let menu_open = app.lib.menu.as_deref() == Some(key.as_str());
    let tag = format!("{}-{}", if x.section { "s" } else { "b" }, x.id);
    let (tile_bg, tile_fg, ico) = if x.section {
        (p.chip_soft_bg(Tone::Accent), p.accent, IconName::SquareArticle)
    } else {
        (p.chip_soft_bg(Tone::Warning), p.warning, IconName::LayoutHeaderCellsLarge)
    };
    let (xo, xe, xb) = (x.clone(), x.clone(), x.clone());
    let mut more = div().relative().child(
        icon_button(ElementId::Name(format!("lib-more-{tag}").into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p).on_click(cx.listener({
            let key = key.clone();
            move |this, _ev, _w, cx| this.lib_toggle_menu(key.clone(), cx)
        })),
    );
    if menu_open {
        let actions: [(&'static str, IconName, &'static str, bool, bool); 5] = [
            ("edit", IconName::Pencil, "Editar", false, false),
            ("dup", IconName::Copy, "Duplicar", false, false),
            ("up", IconName::ArrowUp, "Subir", false, x.i == 0),
            ("down", IconName::ArrowDown, "Bajar", false, x.i + 1 >= total),
            ("remove", IconName::TrashBin, "Quitar de la biblioteca", true, false),
        ];
        let rows: Vec<AnyElement> = actions
            .into_iter()
            .map(|(a, ico, label, danger, disabled)| {
                let xa = x.clone();
                let row = menu_row(format!("lib-act-{a}-{tag}"), Some(ico), label, None, danger, disabled, p);
                if disabled { row.into_any_element() } else { row.on_click(cx.listener(move |this, _ev, w, cx| this.lib_action(&xa, a, w, cx))).into_any_element() }
            })
            .collect();
        more = more.child(below_end(app.lib.seq, 32.0, panel_box(208.0, rows, p)));
    }
    let excerpt = {
        let t = x.excerpt().trim().to_string();
        if t.is_empty() { "Sin texto todavía.".to_string() } else { t }
    };
    hero_card(CardVariant::Default, p)
        .flex_1()
        .min_w(px(300.0))
        .max_w(px(560.0))
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(div().size(px(40.0)).flex_none().flex().items_center().justify_center().rounded(px(16.0)).bg(tile_bg).child(icon(ico, 20.0, tile_fg)))
                .child(
                    div()
                        .id(ElementId::Name(format!("lib-open-{tag}").into()))
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .cursor_pointer()
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if x.title.is_empty() { "Sin título".to_string() } else { x.title.clone() }))
                        .child(div().text_xs().text_color(p.muted).child(x.kind_text()))
                        .on_click(cx.listener(move |this, _ev, w, cx| this.lib_action(&xo, "edit", w, cx))),
                )
                .child(more),
        )
        .child(
            div()
                .id(ElementId::Name(format!("lib-ex-{tag}").into()))
                .flex_1()
                .h(px(80.0))
                .overflow_hidden()
                .cursor_pointer()
                .text_sm()
                .text_color(p.muted)
                .child(excerpt)
                .on_click(cx.listener(move |this, _ev, w, cx| this.lib_action(&xe, "edit", w, cx))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .text_xs()
                .text_color(p.muted)
                .child(x.foot(uses))
                .child(hero_button_icon(ElementId::Name(format!("lib-edit-{tag}").into()), IconName::Pencil, "Editar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, w, cx| this.lib_action(&xb, "edit", w, cx)))),
        )
}

/* ── SectionForm y BlockForm ─────────────────────────────────────────── */

fn input_box(app: &SchwarckApp, st: &Entity<InputState>, invalid: bool, p: Palette) -> AnyElement {
    hero_field_group(Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), app.focused_input == Some(st.entity_id()), invalid, p).into_any_element()
}

fn area_box(app: &SchwarckApp, st: &Entity<TextareaState>, p: Palette) -> AnyElement {
    hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(st).appearance(false)).into_any_element(), app.focused_input == Some(st.entity_id()), false, None, p).into_any_element()
}

fn labeled(label: &str, control: AnyElement, desc: Option<&str>, p: Palette) -> Div {
    let mut d = div().w_full().flex().flex_col().gap(px(6.0)).child(hero_label(label.to_string(), false, p)).child(control);
    if let Some(t) = desc {
        d = d.child(hero_description(t.to_string(), p));
    }
    d
}

pub fn render_edit(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let Some(e) = app.lib.edit.as_ref() else {
        return div().id("lib-ed-none");
    };
    let mut body = div().flex().flex_col().gap(px(16.0)).px(px(4.0)).py(px(4.0));
    let (title, width) = if e.section {
        let mut cats = div().flex().flex_wrap().gap(px(6.0));
        for c in ng::LIB_CATEGORIES {
            let on = e.category == c;
            cats = cats.child(
                div()
                    .id(ElementId::Name(format!("lib-ed-cat-{c}").into()))
                    .rounded(px(12.0))
                    .px(px(12.0))
                    .py(px(6.0))
                    .text_sm()
                    .cursor_pointer()
                    .when(on, |d| d.bg(p.accent).text_color(p.accent_fg))
                    .when(!on, |d| d.bg(p.surface_secondary).text_color(p.fg).hover(move |s| s.bg(p.surface_tertiary)))
                    .child(c)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.lib_set_category(c, cx))).pressable(None, 12.0, p),
            );
        }
        body = body
            .child(labeled("Título", input_box(app, &e.title, e.error, p), None, p).when(e.error, |d| d.child(div().text_xs().text_color(p.danger).child("Escribe un título."))))
            .child(labeled("Tipo", cats.into_any_element(), None, p))
            .child(labeled("Texto", area_box(app, &e.body, p), Some("Se añade tal cual a cualquier factura, cotización o propuesta (en la hoja, «Añadir sección» › Biblioteca)."), p));
        (if e.entry_id.is_some() { "Editar sección".to_string() } else { "Nueva sección".to_string() }, 560.0)
    } else {
        let b = &e.block;
        body = body.child(labeled("Nombre en la biblioteca", input_box(app, &e.label, false, p), None, p)).child(labeled("Título del bloque", input_box(app, &e.title, false, p), None, p));
        if b.get("body").is_some() {
            body = body.child(labeled("Texto", area_box(app, &e.body, p), None, p));
        }
        if b.get("image").is_some() && b.get("items").is_none() {
            body = body.child(labeled("Imagen (enlace https://)", input_box(app, &e.image, false, p), None, p)).child(labeled("Pie de foto", input_box(app, &e.caption, false, p), None, p));
        }
        if b.get("items").is_some() {
            let n = e.items.len();
            let mut list = div().flex().flex_col().gap(px(12.0)).child(hero_label("Elementos", false, p));
            for (i, it) in e.items.iter().enumerate() {
                let mut shorts = div().flex().min_w(px(0.0)).flex_1().flex_wrap().gap(px(8.0));
                for (_, st) in &it.short {
                    shorts = shorts.child(div().flex_1().min_w(px(160.0)).child(input_box(app, st, false, p)));
                }
                let buttons = div()
                    .flex()
                    .flex_none()
                    .child(icon_button(ElementId::Name(format!("lib-it-up-{i}").into()), IconName::ArrowUp, BtnVariant::Ghost, BtnSize::Sm, p).tip("Subir", p).when(i == 0, |b| b.opacity(0.4)).when(i > 0, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.lib_item_move(i, -1, cx)))))
                    .child(icon_button(ElementId::Name(format!("lib-it-dn-{i}").into()), IconName::ArrowDown, BtnVariant::Ghost, BtnSize::Sm, p).tip("Bajar", p).when(i + 1 == n, |b| b.opacity(0.4)).when(i + 1 < n, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.lib_item_move(i, 1, cx)))))
                    .child(icon_button(ElementId::Name(format!("lib-it-rm-{i}").into()), IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p).tip("Quitar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.lib_item_remove(i, cx))));
                let mut card = div()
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
                            .child(div().size(px(24.0)).flex_none().flex().items_center().justify_center().rounded_full().bg(p.surface).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child((i + 1).to_string()))
                            .child(shorts)
                            .child(buttons),
                    );
                for (_, st) in &it.long {
                    card = card.child(area_box(app, st, p));
                }
                if let Some(st) = &it.image {
                    card = card.child(input_box(app, st, false, p));
                }
                list = list.child(card);
            }
            list = list.child(div().child(hero_button_icon("lib-it-add", IconName::Plus, "Añadir elemento", BtnVariant::Tertiary, p).on_click(cx.listener(|this, _ev, w, cx| this.lib_item_add(w, cx)))));
            body = body.child(list);
        }
        if e.kind == "pricing" {
            body = body.child(div().text_sm().text_color(p.muted).child("El precio sale de las líneas de la propuesta: aquí solo se guarda el título."));
        }
        let title = match &e.entry_id {
            Some(_) => format!("Editar «{}»", e.label.read(cx).value()),
            None => format!("Nuevo bloque: {}", block_label(&e.kind)),
        };
        (title, 680.0)
    };
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_1())
        .child(hero_button("lib-ed-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.lib_close(cx))))
        .child(hero_button("lib-ed-save", "Guardar", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.lib_submit(cx))));
    crate::portal_view::dialog_shell("lib-ed", title, width, vh, e.seq, body, footer, |this, cx| this.lib_close(cx), p, cx)
}
