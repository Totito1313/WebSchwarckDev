//! Negocio › Biblioteca 1:1 con `Biblioteca`, `SectionForm` y `BlockForm` de
//! `src/ui/negocio/screens/Ajustes.jsx`: los textos (secciones) y los bloques de propuesta que se
//! reutilizan en las facturas, cotizaciones y propuestas. Las reglas están en
//! `schwarck_core::negocio` (`library`, `lib_filter`, `lib_save_*`…).

use crate::pages_view::{below_end, menu_row, panel_box};
use crate::shared::labeled;
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use gpui_component::input::{InputEvent, InputState, TextareaState};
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
        Self { search, show: "all", cat: "", seq: 0, edit: None }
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
        self.menu.close();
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
        self.toggle_menu(format!("lib:{key}"), cx);
    }

    fn lib_action(&mut self, x: &LibItem, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.close();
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

    let kinds: Vec<MenuItem> = BLOCK_KINDS.iter().map(|&(k, label)| MenuItem::new(k, label).icon(IconName::LayoutHeaderCellsLarge)).collect();
    let add = crate::shared::split_menu(
        app,
        "lib-add",
        IconName::Plus,
        "Nueva sección",
        BtnVariant::Primary,
        ControlSize::Md,
        kinds,
        240.0,
        |this, w, cx| this.lib_open_section(None, w, cx),
        |this, k, w, cx| {
            if let Some((kind, _)) = BLOCK_KINDS.iter().find(|(x, _)| *x == k) {
                this.lib_open_block(None, kind, w, cx);
            }
        },
        p,
        cx,
    );
    let header = PageHeader::new("Biblioteca", p)
        .eyebrow("Negocio")
        .description("Los textos y bloques que reutilizas en tus facturas, cotizaciones y propuestas. La flecha del botón crea un bloque de propuesta.")
        .action(add);
    let tabs = crate::shared::count_tabs(
        app,
        "lib-show",
        [
            ("all", None, "Todo", Some(all.len())),
            ("sections", Some(IconName::SquareArticle), "Secciones", Some(n_sections)),
            ("blocks", Some(IconName::LayoutHeaderCellsLarge), "Bloques", Some(n_blocks)),
        ],
        ui.show,
        |this, k, _cx| this.lib.show = k,
        p,
        cx,
    );
    let mut bar = Toolbar::new("lib-toolbar").left(tabs).search(crate::shared::search_in(app, &ui.search, "lib-q-clr", SearchWidth::Sm, p, cx));
    // Los tipos de sección, cuando hay más de uno.
    if used.len() > 1 && ui.show != "blocks" {
        let cats = std::iter::once("").chain(used.iter().copied());
        let items = cats.map(|c| MenuItem::new(c, if c.is_empty() { "Todos los tipos" } else { c }).selected(c == ui.cat)).collect();
        bar = bar.filter(crate::shared::filter_menu(
            app,
            "lib-cat",
            IconName::Funnel,
            if ui.cat.is_empty() { "Tipo" } else { ui.cat },
            !ui.cat.is_empty(),
            0,
            None,
            MenuPlacement::BelowEnd,
            220.0,
            true,
            items,
            |this, k, _w, cx| {
                this.lib.cat = ng::LIB_CATEGORIES.into_iter().find(|c| *c == k).unwrap_or("");
                cx.notify();
            },
            p,
            cx,
        ));
    }
    let col = crate::shared::screen().child(header).child(bar);

    if all.is_empty() {
        let first = hero_button_icon("lib-first", IconName::Plus, "Primera sección", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.lib_open_section(None, w, cx))).into_any_element();
        return col
            .child(empty_state(IconName::BookOpen, "La biblioteca está vacía", "Guarda aquí los textos que repites (términos, garantías, condiciones de pago) y los bloques de propuesta que reutilizas.", Some(first), p))
            .into_any_element();
    }
    if items.is_empty() {
        return col.child(empty_state(IconName::BookOpen, "Nada coincide", "Prueba con otra palabra o quita el filtro.", None, p)).into_any_element();
    }

    let cards = items.iter().map(|x| lib_card(app, x, n_sections, n_blocks, &uses, p, cx).into_any_element()).collect();
    col.child(crate::shared::card_grid(app, 340.0, cards)).into_any_element()
}

fn lib_card(app: &SchwarckApp, x: &LibItem, n_sections: usize, n_blocks: usize, uses: &std::collections::HashMap<String, usize>, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let key = format!("item:{}:{}", if x.section { "s" } else { "b" }, x.id);
    let total = if x.section { n_sections } else { n_blocks };
    let menu_open = app.menu.is_open(&format!("lib:{key}"));
    let tag = format!("{}-{}", if x.section { "s" } else { "b" }, x.id);
    let (tone, ico) = if x.section { (Tone::Accent, IconName::SquareArticle) } else { (Tone::Warning, IconName::LayoutHeaderCellsLarge) };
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
        more = more.child(below_end(app.menu.seq(), 32.0, panel_box(208.0, rows, p)));
    }
    let excerpt = {
        let t = x.excerpt().trim().to_string();
        if t.is_empty() { "Sin texto todavía.".to_string() } else { t }
    };
    hero_card(CardVariant::Default, p)
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(icon_tile(ico, 40.0, Some(tone), p))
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
                .line_clamp(4)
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
            .child(labeled("Título", None, crate::shared::input_box(app, &e.title, e.error, p), p).when(e.error, |d| d.child(div().text_xs().text_color(p.danger).child("Escribe un título."))))
            .child(labeled("Tipo", None, cats, p))
            .child(labeled("Texto", Some("Se añade tal cual a cualquier factura, cotización o propuesta (en la hoja, «Añadir sección» › Biblioteca)."), crate::shared::area_box(app, &e.body, p), p));
        (if e.entry_id.is_some() { "Editar sección".to_string() } else { "Nueva sección".to_string() }, 560.0)
    } else {
        let b = &e.block;
        body = body.child(labeled("Nombre en la biblioteca", None, crate::shared::input_box(app, &e.label, false, p), p)).child(labeled("Título del bloque", None, crate::shared::input_box(app, &e.title, false, p), p));
        if b.get("body").is_some() {
            body = body.child(labeled("Texto", None, crate::shared::area_box(app, &e.body, p), p));
        }
        if b.get("image").is_some() && b.get("items").is_none() {
            body = body.child(labeled("Imagen (enlace https://)", None, crate::shared::input_box(app, &e.image, false, p), p)).child(labeled("Pie de foto", None, crate::shared::input_box(app, &e.caption, false, p), p));
        }
        if b.get("items").is_some() {
            let n = e.items.len();
            let mut list = div().flex().flex_col().gap(px(12.0)).child(hero_label("Elementos", false, p));
            for (i, it) in e.items.iter().enumerate() {
                let mut shorts = div().flex().min_w(px(0.0)).flex_1().flex_wrap().gap(px(8.0));
                for (_, st) in &it.short {
                    shorts = shorts.child(div().flex_1().min_w(px(160.0)).child(crate::shared::input_box(app, st, false, p)));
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
                    card = card.child(crate::shared::area_box(app, st, p));
                }
                if let Some(st) = &it.image {
                    card = card.child(crate::shared::input_box(app, st, false, p));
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
