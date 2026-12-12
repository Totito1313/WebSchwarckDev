//! Negocio › Archivos: todo lo que la app guarda en Supabase Storage (recibos, logos, fotos, PDF de
//! documentos, exportables, imágenes de Páginas y copias), con su estado, y Abrir / Copiar enlace.
//!
//! Lee las filas de `crm_files` de este equipo (las de otros equipos llegan con cada sincronización)
//! y la cola `media_outbox` para saber qué falta por subir. Abrir usa la copia local si está; si no,
//! un enlace firmado de una hora. «Copiar enlace» copia ese enlace firmado (caduca en una hora).

use crate::SchwarckApp;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, StyledImage, div, px};
use schwarck_core::backup::{ago, size_text};
use schwarck_core::storage::{self as st, FileRef};
use schwarck_core::work::now_ms;
use schwarck_ui::*;
use serde_json::Value;
use std::collections::HashSet;

/// Las vistas de la pantalla: (clave, etiqueta).
pub const VIEWS: [(&str, &str); 6] = [("all", "Todos"), ("images", "Imágenes"), ("pdf", "PDF"), ("exports", "Exportables"), ("backups", "Copias"), ("pending", "Por subir")];

/// Una fila de la lista.
#[derive(Debug, Clone, PartialEq)]
pub struct FileItem {
    pub file: FileRef,
    pub kind: String,
    pub owner_table: String,
    pub owner_id: String,
    pub space_id: String,
    pub created_at: String,
    pub pending: bool,
}

fn s(r: &Value, k: &str) -> String {
    r.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// Qué es, en palabras (`kind` de `crm_files`).
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "receipt" => "Recibo",
        "logo" => "Logo",
        "photo" => "Foto",
        "brand_asset" => "Recurso de marca",
        "page_asset" => "Imagen de página",
        "doc_pdf" => "PDF de documento",
        "export" => "Exportable",
        "backup" => "Copia de seguridad",
        _ => "Archivo",
    }
}

/// Las filas de `crm_files` que se ven con esta vista, búsqueda y espacio (`allowed`: los espacios
/// elegidos; los archivos sin espacio se ven siempre), del más nuevo al más viejo.
pub fn list_items(rows: &[Value], pending: &HashSet<String>, view: &str, query: &str, allowed: Option<&[String]>) -> Vec<FileItem> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<FileItem> = rows
        .iter()
        .map(|r| FileItem {
            file: st::row_ref(r),
            kind: s(r, "kind"),
            owner_table: s(r, "owner_table"),
            owner_id: s(r, "owner_id"),
            space_id: s(r, "space_id"),
            created_at: s(r, "created_at"),
            pending: pending.contains(&s(r, "id")),
        })
        .filter(|it| !it.file.path.is_empty())
        .filter(|it| match view {
            "images" => it.file.is_image(),
            "pdf" => it.file.is_pdf(),
            "exports" => it.kind == "export" || (it.file.bucket == st::BUCKET_EXPORTS && it.kind != "doc_pdf"),
            "backups" => it.kind == "backup" || it.file.bucket == st::BUCKET_BACKUPS,
            "pending" => it.pending,
            _ => true,
        })
        .filter(|it| allowed.is_none_or(|ids| it.space_id.is_empty() || ids.iter().any(|x| x == &it.space_id)))
        .filter(|it| q.is_empty() || it.file.name.to_lowercase().contains(&q) || kind_label(&it.kind).to_lowercase().contains(&q))
        .collect();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

impl SchwarckApp {
    /// La ficha de la que sale el archivo («Factura 0012», «Gasto: Hosting», «Mi negocio»…).
    fn file_owner_label(&self, it: &FileItem) -> String {
        let sn = &self.snapshot_all;
        match it.owner_table.as_str() {
            "crm_docs" => sn
                .docs
                .iter()
                .find(|d| d.id == it.owner_id)
                .map(|d| format!("{} {}", crate::doc_editor::title_of(&d.doc_type), d.number).trim().to_string())
                .unwrap_or_else(|| "Documento".into()),
            "crm_expenses" => sn.expenses.iter().find(|e| e.id == it.owner_id).map(|e| format!("Gasto: {}", e.title)).unwrap_or_else(|| "Gasto".into()),
            "crm_customers" => sn
                .customers
                .iter()
                .find(|c| c.id == it.owner_id)
                .map(|c| if c.company.is_empty() { c.name.clone() } else { c.company.clone() })
                .unwrap_or_else(|| "Cliente".into()),
            "crm_pages" => sn.pages.iter().find(|x| x.id == it.owner_id).map(|x| format!("Página: {}", x.title)).unwrap_or_else(|| "Página".into()),
            "crm_brands" => sn.brands.iter().find(|b| b.id == it.owner_id).map(|b| format!("Marca: {}", b.name)).unwrap_or_else(|| "Marca".into()),
            "crm_settings" => "Mi negocio".into(),
            _ => String::new(),
        }
    }

    /// «Copiar enlace»: un enlace firmado que caduca en una hora (los buckets son privados).
    pub fn files_copy_link(&mut self, file: FileRef, cx: &mut Context<Self>) {
        let (bucket, path) = (file.bucket.clone(), file.path.clone());
        self.spawn_supabase(
            cx,
            move |c, _db| {
                let (bucket, path) = (bucket.clone(), path.clone());
                async move { c.sign_object(&bucket, &path, st::SIGNED_URL_SECS).await }
            },
            |this, res, cx| match res {
                Ok(url) => this.copy_with_toast(url, "Enlace copiado: vale una hora".into(), cx),
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }
}

/// Los archivos guardados de una ficha (`owner_table` y `owner_id`), del más nuevo al más viejo.
pub fn owner_items(rows: &[Value], pending: &HashSet<String>, table: &str, owner_id: &str) -> Vec<FileItem> {
    list_items(rows, pending, "all", "", None).into_iter().filter(|it| it.owner_table == table && it.owner_id == owner_id).collect()
}

/// El panel «Archivos» de una factura o un cliente: sus PDF y exportables guardados en Supabase,
/// con Abrir, Copiar enlace y Mostrar en la carpeta. Nada si no tiene ninguno.
pub fn owner_files_panel(app: &SchwarckApp, table: &str, owner_id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<gpui::Div> {
    let rows = app.db.list_files().unwrap_or_default();
    let pending: HashSet<String> = app.db.pending_media().unwrap_or_default().into_iter().map(|m| m.file_id).collect();
    let items = owner_items(&rows, &pending, table, owner_id);
    if items.is_empty() {
        return None;
    }
    let media = st::media_dir();
    let now = now_ms();
    let n = items.len();
    let mut list = div().mx(px(-8.0)).flex().flex_col();
    for it in items.iter().take(20) {
        list = list.child(file_row(app, it, &media, now, p, cx));
    }
    let desc = if n == 1 { "1 guardado en Supabase".to_string() } else { format!("{n} guardados en Supabase") };
    Some(crate::customers::panel("Archivos", Some(desc), None, list, p))
}

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let rows = app.db.list_files().unwrap_or_default();
    let pending: HashSet<String> = app.db.pending_media().unwrap_or_default().into_iter().map(|m| m.file_id).collect();
    let q = app.in_ventas_search.read(cx).value().to_string();
    let allowed = app.current_space().map(|sp| schwarck_core::spaces::with_descendants(&app.spaces, &sp.id));
    let all = list_items(&rows, &pending, "all", "", allowed.as_deref());
    let items = list_items(&rows, &pending, app.files_view, &q, allowed.as_deref());
    let waiting = all.iter().filter(|i| i.pending).count();
    let total: u64 = all.iter().map(|i| i.file.size).sum();

    let header = page_header(
        "NEGOCIO",
        "Archivos",
        "Todo lo que la app guarda en Supabase: recibos, logos, PDF, exportables, imágenes y copias. Abrir usa la copia de este equipo si está.",
        Some(
            button("fl-flush", if waiting > 0 { "Subir pendientes" } else { "Comprobar subidas" }, BtnVariant::Secondary, BtnSize::Md, Some(IconName::ArrowUpFromLine), None, false, app.files_flushing, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.flush_files(true, cx)))
                .into_any_element(),
        ),
        p,
    );
    let media = st::media_dir();
    let here = all.iter().filter(|i| st::local_path(&media, &i.file).exists()).count();
    let tile = |label: &str, value: String, ico: IconName, tone: Option<Tone>| {
        let (bg, fg) = match tone {
            Some(t) => (p.tone_soft_bg(t), p.tone_fg(t)),
            None => (p.surface_secondary, p.muted),
        };
        div()
            .flex_1()
            .min_w(px(160.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(20.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .p(px(14.0))
            .child(div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(bg).child(icon(ico, 16.0, fg)))
            .child(div().flex().flex_col().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string())))
    };
    let stats = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .child(tile("Archivos", all.len().to_string(), IconName::Folder, None))
        .child(tile("Ocupan en Supabase", size_text(total), IconName::CloudCheck, None))
        .child(tile("En este equipo", here.to_string(), IconName::Display, None))
        .child(tile("Por subir", waiting.to_string(), IconName::ArrowUpFromLine, (waiting > 0).then_some(Tone::Warning)));

    // Cuánto ocupa cada tipo: una barra repartida y su leyenda.
    let groups: [(&str, gpui::Hsla, u64); 5] = [
        ("Imágenes", p.accent, all.iter().filter(|i| i.file.is_image()).map(|i| i.file.size).sum()),
        ("PDF", p.danger, all.iter().filter(|i| i.file.is_pdf()).map(|i| i.file.size).sum()),
        ("Exportables", p.success, all.iter().filter(|i| !i.file.is_image() && !i.file.is_pdf() && i.kind == "export").map(|i| i.file.size).sum()),
        ("Copias", p.warning, all.iter().filter(|i| i.kind == "backup").map(|i| i.file.size).sum()),
        ("Otros", p.muted, all.iter().filter(|i| !i.file.is_image() && !i.file.is_pdf() && i.kind != "export" && i.kind != "backup").map(|i| i.file.size).sum()),
    ];
    let used: u64 = groups.iter().map(|g| g.2).sum();
    let usage = (used > 0).then(|| {
        let mut bar = div().w_full().h(px(10.0)).flex().rounded_full().overflow_hidden().bg(p.surface_secondary);
        let mut legend = div().flex().flex_wrap().gap(px(16.0));
        for (label, color, bytes) in groups {
            if bytes == 0 {
                continue;
            }
            bar = bar.child(div().h_full().w(gpui::relative(bytes as f32 / used as f32)).border_r_2().border_color(p.surface).bg(color));
            legend = legend.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_xs()
                    .text_color(p.muted)
                    .child(div().size(px(8.0)).rounded_full().bg(color))
                    .child(label)
                    .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(size_text(bytes))),
            );
        }
        surface_card(p).w_full().flex().flex_col().gap(px(10.0)).p(px(16.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Qué ocupa más")).child(bar).child(legend)
    });

    // Las vistas: pestañas con su indicador que se desliza y cuántos hay en cada una.
    let view_idx = VIEWS.iter().position(|(k, _)| *k == app.files_view).unwrap_or(0);
    let tab_items: Vec<gpui::AnyElement> = VIEWS
        .into_iter()
        .enumerate()
        .map(|(i, (k, label))| {
            let n = list_items(&rows, &pending, k, "", allowed.as_deref()).len();
            tab_item(ElementId::Name(format!("fl-view-{k}").into()), None, if n > 0 { format!("{label} {n}") } else { label.to_string() }, i == view_idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.files_view = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let tabs = sliding_tabs(&app.tabs_reg, "fl-views", view_idx, TabsVariant::Track, tab_items, p);
    let bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(crate::shared::search_field(app, "fl-q-clr", SearchWidth::Sm, p, cx))
        .child(tabs);
    let mut page = div().w_full().flex().flex_col().gap(px(20.0)).child(header).child(stats).children(usage).child(bar);

    if items.is_empty() {
        let (title, text) = if all.is_empty() {
            ("Todavía no hay archivos", "Sube un recibo, un logo o exporta un PDF o un CSV: aparecerá aquí, guardado en Supabase.")
        } else if app.files_view == "pending" {
            ("Todo está subido", "No queda nada en cola en este equipo.")
        } else {
            ("Nada por aquí", "Prueba con otra vista o con otra búsqueda.")
        };
        return page.child(empty_state(IconName::Folder, title, text, None, p)).into_any_element();
    }

    let now = now_ms();
    let shown = items.len().min(300);
    let mut list = div().mx(px(-8.0)).flex().flex_col();
    for it in items.iter().take(shown) {
        list = list.child(file_row(app, it, &media, now, p, cx));
    }
    let note = (items.len() > shown).then(|| format!("Se ven los {shown} más nuevos de {}. Busca por nombre para encontrar el resto.", items.len()));
    page = page.child(crate::customers::panel(&format!("{} archivos", items.len()), note, None, list, p));
    page.into_any_element()
}

fn file_row(app: &SchwarckApp, it: &FileItem, media: &std::path::Path, now: i64, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let local = st::local_path(media, &it.file);
    let here = local.exists();
    let ico = if it.file.is_image() {
        IconName::Picture
    } else if it.kind == "backup" {
        IconName::Archive
    } else if it.kind == "receipt" {
        IconName::Receipt
    } else {
        IconName::FileText
    };
    let owner = app.file_owner_label(it);
    let mut desc: Vec<String> = vec![kind_label(&it.kind).to_string()];
    if !owner.is_empty() {
        desc.push(owner);
    }
    if it.file.size > 0 {
        desc.push(size_text(it.file.size));
    }
    let when = ago(&it.created_at, now);
    if !when.is_empty() {
        desc.push(when);
    }
    let (chip, tone) = if it.pending && app.files_flushing {
        ("Subiendo…", Tone::Accent)
    } else if it.pending {
        ("Por subir", Tone::Warning)
    } else if here {
        ("En Supabase", Tone::Success)
    } else {
        ("Solo en Supabase", Tone::Default)
    };
    let id = it.file.id.clone();
    let (f_open, f_link) = (it.file.clone(), it.file.clone());
    let reveal = local.clone();
    let hover = p.surface_secondary;
    div()
        .id(ElementId::Name(format!("fl-row-{id}").into()))
        .flex()
        .items_center()
        .gap(px(12.0))
        .rounded(px(17.6))
        .px(px(12.0))
        .py(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_stored(f_open.clone(), cx)))
        // Una imagen que está en este equipo se ve en miniatura; lo demás, con su icono.
        .child(if here && it.file.is_image() {
            div().size(px(40.0)).flex_none().rounded(px(12.0)).overflow_hidden().bg(p.surface_tertiary).child(gpui::img(local.clone()).size(px(40.0)).rounded(px(12.0)).object_fit(gpui::ObjectFit::Cover)).into_any_element()
        } else {
            crate::copia_view::round_icon(ico, 40.0, 12.0, p.surface_tertiary, p.muted).into_any_element()
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_sm().text_color(p.fg).truncate().child(it.file.name.clone()))
                .child(div().text_xs().text_color(p.muted).truncate().child(desc.join(" · "))),
        )
        .child(hero_chip_sized(chip, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p))
        .when(!it.pending, |d| {
            d.child(
                icon_button(ElementId::Name(format!("fl-link-{id}").into()), IconName::Link, BtnVariant::Ghost, BtnSize::Sm, p)
                    .tip("Copiar enlace (una hora)", p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        cx.stop_propagation();
                        this.files_copy_link(f_link.clone(), cx);
                    })),
            )
        })
        .when(here, |d| {
            d.child(
                icon_button(ElementId::Name(format!("fl-dir-{id}").into()), IconName::Folder, BtnVariant::Ghost, BtnSize::Sm, p)
                    .tip("Mostrar en la carpeta", p)
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        cx.stop_propagation();
                        cx.reveal_path(&reveal);
                    })),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn views_search_and_spaces_pick_the_right_files() {
        let rows = vec![
            json!({"id":"f1","bucket":"negocio","path":"receipts/a.jpg","name":"Ticket.jpg","mime":"image/jpeg","kind":"receipt","space_id":"sp_gtc","created_at":"2026-12-10T10:00:00Z","size_bytes":1200}),
            json!({"id":"f2","bucket":"negocio-exports","path":"docs/d1/f2.pdf","name":"Factura 0012.pdf","mime":"application/pdf","kind":"doc_pdf","space_id":"sp_pbr","created_at":"2026-12-11T10:00:00Z"}),
            json!({"id":"f3","bucket":"negocio-exports","path":"exports/x.csv","name":"clientes.csv","mime":"text/csv","kind":"export","created_at":"2026-12-09T10:00:00Z"}),
            json!({"id":"f4","bucket":"negocio-backups","path":"b/f4.json","name":"copia.json","mime":"application/json","kind":"backup","created_at":"2026-12-08T10:00:00Z"}),
            json!({"id":"f5","bucket":"negocio","path":"","name":"roto","kind":"logo"}),
        ];
        let pending: HashSet<String> = ["f1".to_string()].into_iter().collect();
        let ids = |v: Vec<FileItem>| v.into_iter().map(|i| i.file.id).collect::<Vec<_>>();
        assert_eq!(ids(list_items(&rows, &pending, "all", "", None)), ["f2", "f1", "f3", "f4"]);
        assert_eq!(ids(list_items(&rows, &pending, "images", "", None)), ["f1"]);
        assert_eq!(ids(list_items(&rows, &pending, "pdf", "", None)), ["f2"]);
        assert_eq!(ids(list_items(&rows, &pending, "exports", "", None)), ["f3"]);
        assert_eq!(ids(list_items(&rows, &pending, "backups", "", None)), ["f4"]);
        assert_eq!(ids(list_items(&rows, &pending, "pending", "", None)), ["f1"]);
        assert_eq!(ids(list_items(&rows, &pending, "all", "factura", None)), ["f2"]);
        assert_eq!(ids(list_items(&rows, &pending, "all", "recibo", None)), ["f1"]);
        // Con GTC elegido: lo de GTC y lo que no tiene espacio, no lo de PBR.
        let gtc = vec!["sp_gtc".to_string()];
        assert_eq!(ids(list_items(&rows, &pending, "all", "", Some(&gtc))), ["f1", "f3", "f4"]);
    }

    #[test]
    fn owner_items_are_the_files_of_one_record() {
        let rows = vec![
            json!({"id":"a","bucket":"negocio-exports","path":"docs/d1/a.pdf","name":"F-1.pdf","kind":"doc_pdf","owner_table":"crm_docs","owner_id":"d1","created_at":"2026-12-10T10:00:00Z"}),
            json!({"id":"b","bucket":"negocio-exports","path":"docs/d1/b.pdf","name":"F-1 (2).pdf","kind":"doc_pdf","owner_table":"crm_docs","owner_id":"d1","created_at":"2026-12-11T10:00:00Z"}),
            json!({"id":"c","bucket":"negocio-exports","path":"docs/d2/c.pdf","name":"F-2.pdf","kind":"doc_pdf","owner_table":"crm_docs","owner_id":"d2"}),
            json!({"id":"e","bucket":"negocio-exports","path":"st/e.pdf","name":"Estado.pdf","kind":"export","owner_table":"crm_customers","owner_id":"d1"}),
        ];
        let none = HashSet::new();
        let ids: Vec<String> = owner_items(&rows, &none, "crm_docs", "d1").into_iter().map(|i| i.file.id).collect();
        assert_eq!(ids, ["b", "a"]);
        assert_eq!(owner_items(&rows, &none, "crm_customers", "d1").len(), 1);
        assert!(owner_items(&rows, &none, "crm_docs", "nadie").is_empty());
    }
}
