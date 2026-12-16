//! Ventas › Catálogo: lo que vendes, en tarjetas con su foto o en lista, por categorías. De cada
//! servicio se ve cómo se cobra, en cuántos documentos sale y cuánto llevas facturado con él; se
//! factura, se cotiza o se añade a un borrador con un toque, y lo que ya no vendes se archiva sin
//! perder su historial. Las cuentas están en `schwarck_core::catalog`.

use crate::shared::{self, cb0, cb1, count_tabs, count_text, filter_menu, more_menu, photo_fill, photo_tile, search_field, split_menu_placed};
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Corners, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::catalog::{self, AddNote, CatalogQuery, CatalogUse};
use schwarck_core::models::{BASE_CURRENCY, CatalogItem, add_days_iso, js_number, money, short_date_es, today_iso};
use schwarck_ui::*;
use std::collections::HashMap;

/// Dónde se recuerda si el catálogo va en tarjetas o en lista.
pub const VIEW_META: &str = "ui:catalog_view:v1";

const SORTS: [(&str, &str); 6] = [
    ("name", "Nombre"),
    ("category", "Categoría"),
    ("price_asc", "Precio, de menor a mayor"),
    ("price_desc", "Precio, de mayor a menor"),
    ("used", "Los más usados"),
    ("recent", "Usados hace poco"),
];

/// Los borradores a los que se puede añadir un servicio desde su tarjeta.
const DRAFTS: usize = 6;

impl SchwarckApp {
    /// El impuesto del negocio escrito: «IVA 16 %».
    pub fn tax_label(&self) -> String {
        let t = schwarck_core::editor::tax_of(&self.biz);
        format!("{} {} %", t["label"].as_str().unwrap_or("IVA"), js_number(t["rate"].as_f64().unwrap_or(16.0)).replace('.', ","))
    }

    /// Baja las fotos del catálogo que no estén en este equipo.
    pub fn catalog_fetch_photos(&mut self, cx: &mut Context<Self>) {
        let uris: Vec<String> = self.snapshot.catalog.iter().filter(|it| !it.image.is_empty()).map(|it| it.image.clone()).collect();
        if !uris.is_empty() {
            self.fetch_local_copies(uris, cx);
        }
    }

    /// Los avisos de poner un servicio en un documento: otra moneda o un impuesto añadido.
    pub(crate) fn catalog_tell(&mut self, notes: Vec<AddNote>, cx: &mut Context<Self>) {
        for n in notes {
            match n {
                AddNote::Currency { item, doc } => self.push_toast(format!("Ese precio está en {item} y el documento en {doc}. Revísalo."), Tone::Warning, cx),
                AddNote::TaxAdded { label, rate } => self.push_toast(format!("Se añadió {label} {} %: este servicio lo lleva.", js_number(rate).replace('.', ",")), Tone::Accent, cx),
            }
        }
    }

    fn catalog_item(&mut self, id: &str, cx: &mut Context<Self>) -> Option<CatalogItem> {
        let found = self.snapshot.catalog.iter().find(|x| x.id == id).cloned();
        if found.is_none() {
            self.push_toast("Ese servicio ya no está en el catálogo", Tone::Danger, cx);
        }
        found
    }

    /// «Facturar», «Cotizar» o «Proponer»: un documento nuevo con el servicio ya puesto.
    pub fn catalog_use(&mut self, item_id: &str, doc_type: &'static str, cx: &mut Context<Self>) {
        let Some(item) = self.catalog_item(item_id, cx) else { return };
        let mut doc = self.ed_new_doc(doc_type);
        self.stamp_space_json(&mut doc);
        let notes = catalog::add_to_doc(&mut doc, &item, &schwarck_core::editor::tax_of(&self.biz));
        self.catalog_tell(notes, cx);
        self.go_section(crate::documents::list_section(doc_type), cx);
        self.ed_put_new(doc, cx);
    }

    /// «Añadir a…»: el servicio entra en un borrador que ya existe, y se abre.
    pub fn catalog_add_to(&mut self, item_id: &str, doc_id: &str, cx: &mut Context<Self>) {
        let Some(item) = self.catalog_item(item_id, cx) else { return };
        let Ok(Some(mut doc)) = self.db.doc_value(doc_id) else {
            return self.push_toast("Ese documento ya no existe", Tone::Danger, cx);
        };
        let notes = catalog::add_to_doc(&mut doc, &item, &schwarck_core::editor::tax_of(&self.biz));
        match self.db.save_doc_value(&doc) {
            Ok(rec) => {
                self.refresh_data();
                self.go_section(crate::documents::list_section(&rec.doc_type), cx);
                self.open_doc_editor(&rec.id, cx);
                self.push_toast(format!("{} añadido", item.name), Tone::Success, cx);
                self.catalog_tell(notes, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo añadir: {e}"), Tone::Danger, cx),
        }
    }

    /// «Duplicar»: una copia con «(copia)» en el nombre, para variar precio o detalle.
    pub fn catalog_duplicate(&mut self, item_id: &str, cx: &mut Context<Self>) {
        let Some(mut item) = self.catalog_item(item_id, cx) else { return };
        item.id = String::new();
        item.extra.clear();
        item.archived = false;
        item.name = format!("{} (copia)", item.name);
        let text = format!("{} está en el catálogo", item.name);
        self.catalog_save(item, text, cx);
    }

    /// «Archivar» y «Devolver al catálogo».
    pub fn catalog_archive(&mut self, item_id: &str, archived: bool, cx: &mut Context<Self>) {
        let Some(mut item) = self.catalog_item(item_id, cx) else { return };
        item.archived = archived;
        let text = if archived { format!("{} archivado: ya no se ofrece al facturar", item.name) } else { format!("{} vuelve al catálogo", item.name) };
        self.catalog_save(item, text, cx);
    }

    fn catalog_save(&mut self, item: CatalogItem, text: String, cx: &mut Context<Self>) {
        match self.db.save_catalog_item(item) {
            Ok(_) => self.reload(text, Tone::Success, cx),
            Err(e) => self.push_toast(format!("No se pudo guardar el servicio: {e}"), Tone::Danger, cx),
        }
    }

    /// Tocar el hueco de la foto: se elige del equipo y queda puesta, sin abrir el formulario.
    pub fn catalog_pick_photo(&mut self, item_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = item_id.to_string();
        self.pick_and_stage(crate::files::UploadSpec::new("photo").images().owner("crm_catalog", id.clone()), window, cx, move |this, file, _w, cx| {
            if let Some(mut item) = this.catalog_item(&id, cx) {
                item.image = file.uri();
                this.catalog_save(item, "Foto puesta".into(), cx);
            }
        });
    }

    pub fn set_catalog_list(&mut self, list: bool, cx: &mut Context<Self>) {
        self.catalog_list = list;
        let _ = self.db.set_meta(VIEW_META, if list { "list" } else { "cards" });
        cx.notify();
    }

    /// Lo que hace cada opción de los menús de un servicio.
    fn catalog_action(&mut self, item_id: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "quote" => self.catalog_use(item_id, "quote", cx),
            "proposal" => self.catalog_use(item_id, "proposal", cx),
            "edit" => self.open_edit_catalog(item_id, window, cx),
            "photo" => self.catalog_pick_photo(item_id, window, cx),
            "dup" => self.catalog_duplicate(item_id, cx),
            "archive" => self.catalog_archive(item_id, true, cx),
            "restore" => self.catalog_archive(item_id, false, cx),
            "remove" => {
                let Some(item) = self.catalog_item(item_id, cx) else { return };
                self.request_delete(
                    ConfirmDelete {
                        table: "crm_catalog",
                        ids: vec![item.id],
                        heading: format!("¿Quitar {} del catálogo?", item.name),
                        message: "Las facturas que ya lo llevan no cambian. Si solo dejas de venderlo, archívalo y conservas sus cuentas.".into(),
                        close_editor: false,
                    },
                    cx,
                );
            }
            k => {
                if let Some(doc) = k.strip_prefix("doc:") {
                    self.catalog_add_to(item_id, doc, cx);
                }
            }
        }
    }
}

/// «Facturar» con lo demás en su flecha: cotizar, proponer o añadirlo a un borrador.
fn use_button(app: &SchwarckApp, it: &CatalogItem, placement: MenuPlacement, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut items = vec![
        MenuItem::new("quote", "Cotizar").icon(IconName::FileText).description("Una cotización nueva con este servicio"),
        MenuItem::new("proposal", "Proponer").icon(IconName::PaperPlane).description("Una propuesta nueva con este servicio"),
    ];
    let mut drafts: Vec<_> = app.snapshot.docs.iter().filter(|d| d.status == "draft" && d.doc_type != "receipt").collect();
    drafts.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    for (i, d) in drafts.into_iter().take(DRAFTS).enumerate() {
        let name = d.customer_name(&app.snapshot.customers);
        let label = format!("Añadir a {}", if d.number.is_empty() { format!("{} en borrador", d.type_label().to_lowercase()) } else { d.number.clone() });
        items.push(MenuItem::new(format!("doc:{}", d.id), label).icon(IconName::Plus).description(format!("{name} · {}", money(d.totals().total, &d.currency))).divider_before(i == 0));
    }
    let (id1, id2) = (it.id.clone(), it.id.clone());
    split_menu_placed(
        app,
        format!("cat-use-{}", it.id),
        IconName::Receipt,
        "Facturar",
        BtnVariant::Secondary,
        ControlSize::Sm,
        placement,
        items,
        300.0,
        move |this, _w, cx| this.catalog_use(&id1, "invoice", cx),
        move |this, k, w, cx| this.catalog_action(&id2, k, w, cx),
        p,
        cx,
    )
}

/// «⋮»: editar, cambiar la foto, duplicar, archivar o quitar.
fn item_menu(app: &SchwarckApp, it: &CatalogItem, on_photo: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let items = vec![
        MenuItem::new("edit", "Editar").icon(IconName::Pencil),
        MenuItem::new("photo", if it.image.is_empty() { "Poner una foto" } else { "Cambiar la foto" }).icon(IconName::Picture),
        MenuItem::new("dup", "Duplicar").icon(IconName::Copy),
        if it.archived {
            MenuItem::new("restore", "Devolver al catálogo").icon(IconName::ArrowRotateLeft)
        } else {
            MenuItem::new("archive", "Archivar").icon(IconName::Archive).description("Deja de ofrecerse al facturar")
        },
        MenuItem::new("remove", "Quitar del catálogo").icon(IconName::TrashBin).danger(true).divider_before(true),
    ];
    let id = it.id.clone();
    let variant = if on_photo { BtnVariant::Secondary } else { BtnVariant::Ghost };
    more_menu(app, format!("cat-more-{}", it.id), variant, items, 232.0, move |this, k, w, cx| this.catalog_action(&id, k, w, cx), p, cx)
}

/// Dónde sale: «En 3 documentos · última vez el 12 dic».
fn use_line(u: &CatalogUse) -> String {
    match u.docs {
        0 => "Todavía no sale en ningún documento".into(),
        n => format!("En {} · última vez el {}", count_text(n, "documento", "documentos"), short_date_es(&u.last)),
    }
}

/// Si la última vez se cobró distinto a lo que pone el catálogo.
fn price_note(it: &CatalogItem, u: &CatalogUse) -> Option<String> {
    u.last_price.filter(|lp| (lp - it.price).abs() > 0.004).map(|lp| format!("La última vez se cobró {}", money(lp, currency(it))))
}

fn currency(it: &CatalogItem) -> &str {
    if it.currency.is_empty() { BASE_CURRENCY } else { &it.currency }
}

/// El precio con su unidad: la cifra grande y «/ hora» al lado.
fn price(it: &CatalogItem, p: Palette) -> Div {
    let unit = catalog::unit_text(&it.unit, 1.0);
    div()
        .flex()
        .items_baseline()
        .gap_token(Space::Xs)
        .child(sw_figure(money(it.price, currency(it)), 24.0, p.fg))
        .when(!unit.is_empty(), |d| d.child(div().text_token(TextStyle::Caption).text_color(p.muted).child(format!("/ {unit}"))))
}

/// La tarjeta: la foto arriba a todo el ancho y, debajo, qué es, cuánto vale y dónde sale.
fn card(app: &SchwarckApp, it: &CatalogItem, u: &CatalogUse, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let r = Radius::Panel.px();
    let top: Corners<Pixels> = Corners { top_left: r, top_right: r, ..Default::default() };
    let (id_photo, id_edit) = (it.id.clone(), it.id.clone());
    let sel = format!("cat-photo-{}", it.id);
    let photo = photo_fill(app, &it.image, top).unwrap_or_else(|| {
        // Sin foto, el hueco invita a ponerla.
        let none = it.image.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_token(Space::Xs)
            .child(icon(if none { IconName::Box } else { IconName::Picture }, 28.0, p.muted))
            .child(div().text_token(TextStyle::Caption).text_color(p.muted).child(if none { "Poner una foto" } else { "La foto está en otro equipo" }))
            .into_any_element()
    });
    let mut tags = div().flex().flex_wrap().gap_token(Space::Xs);
    if !it.category.trim().is_empty() {
        tags = tags.child(hero_chip_sized(it.category.trim().to_string(), Tone::Default, ChipVariant::Secondary, ChipSize::Sm, None, false, p));
    }
    if it.taxed {
        tags = tags.child(hero_chip_sized(app.tax_label(), Tone::Accent, ChipVariant::Soft, ChipSize::Sm, None, false, p));
    }
    if it.archived {
        tags = tags.child(hero_chip_sized("Archivado", Tone::Warning, ChipVariant::Soft, ChipSize::Sm, None, false, p));
    }
    let cover = div()
        .relative()
        .w_full()
        .aspect_ratio(16.0 / 9.0)
        .rounded_t(r)
        .bg(p.surface_secondary)
        .child(
            div()
                .id(ElementId::Name(sel.clone().into()))
                .debug_selector(move || sel)
                .size_full()
                .cursor_pointer()
                .child(photo)
                .on_click(cx.listener(move |this, _ev, w, cx| this.catalog_pick_photo(&id_photo, w, cx))),
        )
        .child(
            div()
                .absolute()
                .top(Space::M.px())
                .right(Space::M.px())
                .rounded_full()
                .border_1()
                .border_color(p.border.opacity(0.6))
                .child(item_menu(app, it, true, p, cx)),
        );
    let mut facts = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .text_token(TextStyle::Caption)
        .child(div().truncate().text_color(if u.docs == 0 { p.muted } else { p.fg }).child(use_line(u)));
    if u.billed_year > 0.0 {
        facts = facts.child(div().truncate().text_color(p.muted).child(format!("{} facturado este año", money(u.billed_year, currency(it)))));
    }
    if let Some(n) = price_note(it, u) {
        facts = facts.child(div().truncate().text_color(p.tone_fg(Tone::Warning)).child(n));
    }
    let text = if it.description.is_empty() { "Sin descripción".to_string() } else { it.description.clone() };
    let body = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_token(Space::M)
        .p_token(Space::L)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_token(Space::Xs)
                .child(div().truncate().text_token(TextStyle::BodyStrong).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(it.name.clone()))
                .child(div().line_clamp(2).text_token(TextStyle::Caption).text_color(p.muted).child(text)),
        )
        .child(price(it, p))
        .child(tags)
        // Empuja las cuentas y los botones al pie: las tarjetas de una fila acaban igual.
        .child(div().flex_1())
        .child(facts)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_token(Space::S)
                .child(use_button(app, it, MenuPlacement::BelowStart, p, cx))
                .child(hero_button(ElementId::Name(format!("cat-ed-{}", it.id).into()), "Editar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_catalog(&id_edit, w, cx)))),
        );
    div()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .rounded(r)
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .when(it.archived, |d| d.opacity(0.7))
        .child(cover)
        .child(body)
        .into_any_element()
}

const W_CAT: f32 = 160.0;
const W_PRICE: f32 = 170.0;
const W_USE: f32 = 180.0;
const W_BILLED: f32 = 140.0;
const W_DO: f32 = 210.0;

/// La lista: la misma tabla que Facturas, con la foto en miniatura.
fn list(app: &SchwarckApp, items: &[&CatalogItem], uses: &HashMap<String, CatalogUse>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let headers = vec![
        list_plain_header("Servicio", None, false, p),
        list_plain_header("Categoría", Some(W_CAT), false, p),
        list_plain_header("Precio", Some(W_PRICE), true, p),
        list_plain_header("En documentos", Some(W_USE), false, p),
        list_plain_header("Este año", Some(W_BILLED), true, p),
        list_plain_header("", Some(W_DO), true, p),
    ];
    let n = items.len();
    let rows = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let u = uses.get(&it.id).cloned().unwrap_or_default();
            let id = it.id.clone();
            let name = list_cell(None, false).gap_token(Space::M).child(photo_tile(app, &it.image, 40.0, p)).child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(it.name.clone()))
                    .when(!it.description.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(it.description.clone()))),
            );
            let category = if it.category.trim().is_empty() { "—".to_string() } else { it.category.trim().to_string() };
            let docs = if u.docs == 0 { "Sin usar".to_string() } else { count_text(u.docs, "documento", "documentos") };
            let used = div()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .text_sm()
                .child(div().text_color(if u.docs == 0 { p.muted } else { p.fg }).child(docs))
                .when(u.docs > 0, |d| d.child(div().truncate().text_xs().text_color(p.muted).child(format!("El {}", short_date_es(&u.last)))));
            let price_col = div()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .items_end()
                .child(div().text_sm().text_color(p.fg).child(catalog::price_text(it)))
                .when(it.taxed, |d| d.child(div().text_xs().text_color(p.accent_soft_fg).child(format!("+ {}", app.tax_label()))));
            let cells = vec![
                name.into_any_element(),
                list_cell(Some(W_CAT), false).text_sm().text_color(p.muted).child(div().truncate().child(category)).into_any_element(),
                list_cell(Some(W_PRICE), true).child(price_col).into_any_element(),
                list_cell(Some(W_USE), false).child(used).into_any_element(),
                list_cell(Some(W_BILLED), true).text_sm().text_color(p.muted).child(if u.billed_year > 0.0 { money(u.billed_year, currency(it)) } else { "—".into() }).into_any_element(),
                list_cell(Some(W_DO), true).gap_token(Space::Xs).child(use_button(app, it, MenuPlacement::BelowEnd, p, cx)).child(item_menu(app, it, false, p, cx)).into_any_element(),
            ];
            data_grid_row_at(i, n, ElementId::Name(format!("cat-row-{}", it.id).into()), false, cells, p)
                .cursor_pointer()
                .when(it.archived, |d| d.opacity(0.7))
                .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_catalog(&id, w, cx)))
                .into_any_element()
        })
        .collect();
    ListView::new("cat-list-x", p).min_width(960.0).headers(headers).rows(rows).into_any_element()
}

/// Los mini widgets: cuántos hay, el más pedido, lo facturado y los que nadie pide.
fn stats(catalog: &[CatalogItem], uses: &HashMap<String, CatalogUse>, p: Palette) -> Vec<Stat> {
    let live: Vec<&CatalogItem> = catalog.iter().filter(|it| !it.archived).collect();
    let docs = |it: &CatalogItem| uses.get(&it.id).map_or(0, |u| u.docs);
    let used_n = live.iter().filter(|it| docs(it) > 0).count();
    let top = live.iter().filter(|it| docs(it) > 0).max_by_key(|it| docs(it));
    let billed: f64 = catalog.iter().filter(|it| currency(it) == BASE_CURRENCY).map(|it| uses.get(&it.id).map_or(0.0, |u| u.billed_year)).sum();
    let cutoff = add_days_iso(&today_iso(), -90);
    let stale = live.iter().filter(|it| uses.get(&it.id).is_none_or(|u| u.last < cutoff)).count();
    let stat = |label: &'static str, value: String, hint: String| Stat::new(label, value, p).size(StatSize::Sm).hint(hint);
    vec![
        stat("Servicios", live.len().to_string(), format!("{used_n} ya en documentos")),
        match top {
            Some(it) => stat("El más pedido", it.name.clone(), format!("En {}", count_text(docs(it), "documento", "documentos"))),
            None => stat("El más pedido", "—".into(), "Ninguno usado todavía".into()),
        },
        stat("Facturado este año", money(billed, BASE_CURRENCY), "Con servicios del catálogo".into()),
        if stale > 0 {
            stat("Sin salir en 90 días", stale.to_string(), "Revisa si siguen vigentes".into()).tone(Tone::Warning)
        } else {
            stat("Sin salir en 90 días", "0".into(), "Todo se está usando".into())
        },
    ]
}

fn new_btn(id: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    hero_button_md(id, Some(IconName::Plus), "Nuevo servicio", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx)))
        .into_any_element()
}

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all = &app.snapshot.catalog;
    let live = all.iter().filter(|it| !it.archived).count();
    let mut header = PageHeader::new("Catálogo", p)
        .eyebrow("Ventas")
        .description(format!("{} · lo que vendes, listo para las facturas", count_text(live, "servicio", "servicios")))
        .action(new_btn("srv-new", p, cx));
    if all.is_empty() {
        let first = new_btn("srv-emp", p, cx);
        return shared::screen()
            .child(header)
            .child(empty_state(IconName::Box, "El catálogo está vacío", "Guarda lo que vendes con su foto y su precio, y añádelo a una factura con un toque.", Some(first), p))
            .into_any_element();
    }
    let uses = catalog::usage(all, &app.snapshot.docs, &today_iso());
    header = header.stats("cat-mini", stats(all, &uses, p), app.view_w);

    // Una sola fila: qué se ve, y a la derecha la categoría, el orden, el buscador y tarjetas o lista.
    let used_n = all.iter().filter(|it| !it.archived && uses.get(&it.id).is_some_and(|u| u.docs > 0)).count();
    let mut tab_items = vec![("all", None, "Todos", Some(live)), ("used", None, "En uso", Some(used_n)), ("unused", None, "Sin usar", Some(live - used_n))];
    if live < all.len() {
        tab_items.push(("archived", None, "Archivados", Some(all.len() - live)));
    }
    let tab = if app.catalog_filter == "archived" && live == all.len() { "all" } else { app.catalog_filter };
    let tabs = count_tabs(app, "cat-filter-tabs", tab_items, tab, |this, k, _cx| this.catalog_filter = k, p, cx);
    let mut bar = Toolbar::new("cat-toolbar").left(tabs);
    let cats = catalog::categories(all);
    if !cats.is_empty() {
        let chosen = app.catalog_category.clone();
        let mut items = vec![MenuItem::new("", "Todas las categorías").selected(chosen.is_empty())];
        items.extend(cats.iter().map(|(c, n)| MenuItem::new(c.clone(), c.clone()).trailing(n.to_string()).selected(*c == chosen)));
        let label = if chosen.is_empty() { "Categoría".to_string() } else { chosen.clone() };
        bar = bar.filter(filter_menu(
            app,
            "cat-cat",
            IconName::Tag,
            label,
            !chosen.is_empty(),
            0,
            None,
            MenuPlacement::BelowEnd,
            240.0,
            true,
            items,
            |this, k, _w, cx| {
                this.catalog_category = k.to_string();
                cx.notify();
            },
            p,
            cx,
        ));
    }
    let sort_label = SORTS.iter().find(|s| s.0 == app.catalog_sort).map_or("Nombre", |s| s.1);
    let sorts = SORTS.iter().map(|&(k, label)| MenuItem::new(k, label).selected(app.catalog_sort == k)).collect();
    let sort_btn = filter_menu(
        app,
        "cat-orden",
        IconName::ArrowUpArrowDown,
        "Orden",
        app.catalog_sort != "name",
        0,
        Some(format!("Orden: {sort_label}").into()),
        MenuPlacement::BelowEnd,
        240.0,
        true,
        sorts,
        |this, k, _w, cx| {
            this.catalog_sort = SORTS.iter().find(|s| s.0 == k).map_or("name", |s| s.0);
            cx.notify();
        },
        p,
        cx,
    );
    let views = vec![SegmentedItem::new("cards", "Tarjetas"), SegmentedItem::new("list", "Lista")];
    let bar = bar.filter(sort_btn).search(search_field(app, "cat-q-clr", SearchWidth::Sm, p, cx)).action(
        Segmented::new(&app.tabs_reg, "cat-view-seg", views, if app.catalog_list { "list" } else { "cards" }, p)
            .on_pick(cb1(cx, |this, k: &'static str, _w, cx| this.set_catalog_list(k == "list", cx))),
    );

    let search = app.in_ventas_search.read(cx).value().to_string();
    let items = catalog::shown(all, &uses, &CatalogQuery { tab, category: &app.catalog_category, search: &search, sort: app.catalog_sort });
    let body: AnyElement = if items.is_empty() {
        let (title, text) = if search.trim().is_empty() {
            ("Nada por aquí", "No hay servicios en esta pestaña o categoría.")
        } else {
            ("Nada coincide", "Prueba con otra palabra: busca en el nombre, la descripción y la categoría.")
        };
        let reset = cb0(cx, |this, w, cx| {
            this.catalog_filter = "all";
            this.catalog_category.clear();
            this.in_ventas_search.update(cx, |s, cx| s.set_value("", w, cx));
            cx.notify();
        });
        let clear = hero_button_md("cat-clear", None, "Ver todos", BtnVariant::Secondary, p).on_click(move |_ev, w, cx| reset(w, cx));
        empty_state(IconName::Box, title, text, Some(clear.into_any_element()), p).into_any_element()
    } else if app.catalog_list {
        list(app, &items, &uses, p, cx)
    } else {
        let none = CatalogUse::default();
        let cards = items.iter().map(|it| card(app, it, uses.get(&it.id).unwrap_or(&none), p, cx)).collect();
        shared::card_grid(app, 300.0, cards).into_any_element()
    };
    shared::screen().child(header).child(bar).child(body).into_any_element()
}
