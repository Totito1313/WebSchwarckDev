//! Negocio › Mi negocio 1:1 con `src/ui/negocio/screens/MiNegocio.jsx`: la ficha del negocio
//! (portada con sus colores, el logo, lo hecho y cuánto le falta al perfil) y las pestañas Perfil,
//! Identidad de marca y Facturación; cada cambio se guarda solo. Una cuarta pestaña, Escritorio,
//! guarda lo que solo tiene la app de Windows (la cuenta de Supabase, la tasa del día, el Modo
//! Turno y el tema). Las reglas están en `schwarck_core::negocio`.
//!
//! Los logos extra y los «Documentos de marca» se suben al bucket `negocio` de Supabase Storage
//! (con su fila en `crm_files`) y en los ajustes queda la referencia `{fileId, bucket, path…}`;
//! los antiguos del panel web (solo `id`) se siguen abriendo desde la web. El logo principal viaja
//! dentro de los ajustes como `data:` URL.

use crate::marketing_view::hexc;
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::{ConfirmDelete, Section, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Div, ElementId, Entity, FontWeight, Image, ImageFormat, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    StyledImage, Window, div, img, linear_color_stop, linear_gradient, px,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::editor::Settings;
use schwarck_core::models::{money, today_iso};
use schwarck_core::negocio::{self as ng, BrandColor, BrandFile};
use schwarck_core::pages::WEB_ORIGIN;
use schwarck_ui::*;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::sync::Arc;

/// Las pestañas (la última solo existe en el escritorio).
pub const TABS: [(&str, &str); 5] = [("perfil", "Perfil"), ("marca", "Identidad de marca"), ("facturacion", "Facturación"), ("conexiones", "Conexiones"), ("escritorio", "Escritorio")];

/// Los campos de una línea: clave en los ajustes, etiqueta, lo que se propone y la nota.
const FIELDS: [(&str, &str, &str, &str); 10] = [
    ("name", "Nombre o razón social", "", ""),
    ("taxId", "RIF, cédula o NIF", "", ""),
    ("tagline", "Tu frase", "Diseño y desarrollo web para marcas que quieren crecer", "Una línea que diga qué haces. Sale en tu ficha y en tus propuestas."),
    ("industry", "A qué te dedicas", "Estudio de diseño y desarrollo", ""),
    ("founded", "Desde", "", "El año en que empezaste."),
    ("signature", "Firma", "", "El nombre que sale firmado al pie (y en el saludo del inicio)."),
    ("email", "Correo", "", ""),
    ("phone", "Teléfono", "", ""),
    ("website", "Web", "", ""),
    ("taxLabel", "Nombre", "IVA", ""),
];

/// Los de varias líneas: clave (`brand.` delante si va en la marca), etiqueta, filas y lo que se propone.
const AREAS: [(&str, &str, usize, &str); 5] = [
    ("address", "Dirección", 2, ""),
    ("notes", "Nota al pie", 2, ""),
    ("terms", "Términos y condiciones", 4, "Se añaden a cada documento nuevo. Vacío: no se añaden."),
    ("brand.voice", "Tono", 4, "Cercano y claro, sin tecnicismos. Tuteamos. Frases cortas."),
    ("brand.guidelines", "Reglas de marca", 4, "El logo siempre con aire alrededor. Nunca sobre fotos recargadas. Usamos el cian solo para destacar."),
];

pub struct NegocioUi {
    pub tab: &'static str,
    pub fields: Vec<(&'static str, Entity<InputState>)>,
    pub areas: Vec<(&'static str, Entity<TextareaState>)>,
    pub socials: Vec<(&'static str, Entity<InputState>)>,
    /// El nombre de cada color de la paleta, por su id.
    pub color_names: Vec<(String, Entity<InputState>)>,
    /// El código del color que se está cambiando.
    pub color_hex: Entity<InputState>,
    /// Hay que poner los ajustes en los campos en el próximo dibujo (hace falta la ventana).
    pub fill: bool,
    /// El campo al que hay que llevar el foco en el próximo dibujo.
    pub focus: Option<&'static str>,
    /// El menú abierto: `color:<id>`, `edit:<id>`, `font:heading` o `font:body`.
    pub menu: Option<String>,
    pub seq: u64,
    pub logo_busy: bool,
    /// El logo ya leído (la `data:` URL y su imagen), para no descodificarlo en cada dibujo.
    logo_cache: RefCell<Option<(String, Option<Arc<Image>>)>>,
    /// Conexiones: lo último que se comprobó (nada: aún sin mirar).
    pub health: Option<schwarck_core::health::Report>,
    pub health_busy: bool,
}

impl NegocioUi {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let mut fields = Vec::new();
        for (k, _, ph, _) in FIELDS {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    this.neg_set_text(k, v, cx);
                }
                cx.notify();
            })
            .detach();
            fields.push((k, st));
        }
        let mut areas = Vec::new();
        for (k, _, rows, ph) in AREAS {
            let st = cx.new(|cx| TextareaState::new(window, cx).rows(rows).placeholder(ph));
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    this.neg_set_text(k, v, cx);
                }
                cx.notify();
            })
            .detach();
            areas.push((k, st));
        }
        let mut socials = Vec::new();
        for (k, _, ph) in ng::SOCIALS {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().trim().to_string();
                    this.neg_put(
                        |s| {
                            let mut social = s.get("social").and_then(Value::as_object).cloned().unwrap_or_default();
                            social.insert(k.into(), Value::String(v));
                            s.insert("social".into(), Value::Object(social));
                        },
                        cx,
                    );
                }
                cx.notify();
            })
            .detach();
            socials.push((k, st));
        }
        let color_hex = cx.new(|cx| InputState::new(window, cx).placeholder("#00b8d4"));
        cx.subscribe_in(&color_hex, window, |this, st, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change)
                && let Some(hex) = ng::normalize_hex(&st.read(cx).value())
                && let Some(id) = this.neg.menu.as_deref().and_then(|m| m.strip_prefix("edit:")).map(str::to_string)
            {
                this.neg_color_set(&id, |c| c.hex = hex, cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            tab: "perfil",
            fields,
            areas,
            socials,
            color_names: Vec::new(),
            color_hex,
            fill: true,
            focus: None,
            menu: None,
            seq: 0,
            logo_busy: false,
            logo_cache: RefCell::new(None),
            health: None,
            health_busy: false,
        }
    }

    /// Los campos de una línea (para el anillo de foco).
    pub fn inputs(&self) -> impl Iterator<Item = &Entity<InputState>> {
        self.fields.iter().map(|(_, e)| e).chain(self.socials.iter().map(|(_, e)| e)).chain(self.color_names.iter().map(|(_, e)| e)).chain(std::iter::once(&self.color_hex))
    }

    pub fn text_areas(&self) -> impl Iterator<Item = &Entity<TextareaState>> {
        self.areas.iter().map(|(_, e)| e)
    }

    fn field(&self, k: &str) -> &Entity<InputState> {
        &self.fields.iter().find(|(x, _)| *x == k).expect("campo de Mi negocio").1
    }

    fn area(&self, k: &str) -> &Entity<TextareaState> {
        &self.areas.iter().find(|(x, _)| *x == k).expect("área de Mi negocio").1
    }

    /// La imagen del logo guardado como `data:` URL (o nada si no lo es).
    pub fn logo_image(&self, url: &str) -> Option<Arc<Image>> {
        if let Some((cached, image)) = self.logo_cache.borrow().as_ref()
            && cached == url
        {
            return image.clone();
        }
        let image = ng::parse_data_url(url).and_then(|(mime, bytes)| {
            let format = match mime.as_str() {
                "image/png" => ImageFormat::Png,
                "image/jpeg" => ImageFormat::Jpeg,
                "image/webp" => ImageFormat::Webp,
                "image/svg+xml" => ImageFormat::Svg,
                "image/gif" => ImageFormat::Gif,
                _ => return None,
            };
            Some(Arc::new(Image::from_bytes(format, bytes)))
        });
        *self.logo_cache.borrow_mut() = Some((url.to_string(), image.clone()));
        image
    }
}

/// Lee un logo del disco como lo deja `readLogo`: un SVG pequeño va tal cual; una foto se reduce a
/// 360 px de lado mayor y se guarda en PNG (o en WebP si así ocupa menos de lo que pasa del límite).
pub fn read_logo(path: &std::path::Path) -> Result<String, String> {
    let name = path.to_string_lossy();
    let mime = ng::image_mime(&name).ok_or_else(|| "El logo tiene que ser PNG, JPG, WebP o SVG.".to_string())?;
    let bytes = std::fs::read(path).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    if mime == "image/svg+xml" {
        if bytes.len() < ng::SVG_INLINE_MAX {
            return Ok(ng::data_url(mime, &bytes));
        }
        return Err("Ese SVG pesa demasiado: prueba con un PNG.".into());
    }
    let pic = image::load_from_memory(&bytes).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    let side = pic.width().max(pic.height()).max(1);
    let pic = if side > ng::LOGO_SIDE { pic.resize(pic.width() * ng::LOGO_SIDE / side, pic.height() * ng::LOGO_SIDE / side, image::imageops::FilterType::Lanczos3) } else { pic };
    let mut png = Vec::new();
    pic.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    if png.len() < ng::PNG_INLINE_MAX {
        return Ok(ng::data_url("image/png", &png));
    }
    let mut webp = Vec::new();
    let rgba = pic.to_rgba8();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
        .encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
        .map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    Ok(if webp.len() < png.len() { ng::data_url("image/webp", &webp) } else { ng::data_url("image/png", &png) })
}

/* ── Guardar ─────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// `put('settings', …)`: cambia los ajustes del negocio y los vuelve a leer (sin cambios, nada).
    pub fn neg_put(&mut self, f: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        let mut next = self.biz.clone();
        f(&mut next);
        if next == self.biz {
            return;
        }
        match self.db.save_settings(next) {
            Ok(()) => self.biz = self.db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default())),
            Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
        }
        cx.notify();
    }

    /// `setSetting(k, v)` o, con `brand.` delante, `setBrand({ k: v })`.
    fn neg_set_text(&mut self, k: &str, v: String, cx: &mut Context<Self>) {
        let v = if k == "taxLabel" { v.trim().to_string() } else { v };
        // «IVA» es lo que se ve cuando no hay nombre guardado: llenar el campo no lo guarda.
        if k == "taxLabel" && v == "IVA" && ng::text(&self.biz, "taxLabel").is_empty() {
            return;
        }
        self.neg_put(
            |s| match k.strip_prefix("brand.") {
                Some(bk) => {
                    let mut patch = Map::new();
                    patch.insert(bk.into(), Value::String(v));
                    ng::set_brand(s, patch);
                }
                None => {
                    s.insert(k.into(), Value::String(v));
                }
            },
            cx,
        );
    }

    /// Al entrar en Mi negocio: los campos con lo guardado.
    pub fn neg_open(&mut self) {
        self.neg.menu = None;
        self.neg.fill = true;
    }

    /// Pone lo guardado en los campos (se llama al dibujar, con la ventana).
    pub fn neg_fill_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // La paleta: un campo para el nombre de cada color (los que sobran se van).
        let colors = ng::brand_colors(&self.biz);
        self.neg.color_names.retain(|(id, _)| colors.iter().any(|c| c.id == *id));
        for c in &colors {
            if self.neg.color_names.iter().any(|(id, _)| *id == c.id) {
                continue;
            }
            let id = c.id.clone();
            let i = colors.iter().position(|x| x.id == c.id).unwrap_or(0);
            let st = cx.new(|cx| {
                let mut s = InputState::new(window, cx).placeholder(ng::COLOR_ROLES.get(i).copied().unwrap_or("Color"));
                s.set_value(c.name.clone(), window, cx);
                s
            });
            let cid = id.clone();
            cx.subscribe_in(&st, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    this.neg_color_set(&cid, |c| c.name = v, cx);
                }
                cx.notify();
            })
            .detach();
            self.neg.color_names.push((id, st));
        }
        if std::mem::take(&mut self.neg.fill) {
            let s = self.biz.clone();
            for (k, st) in &self.neg.fields {
                let mut v = ng::text(&s, k);
                if *k == "taxLabel" && v.is_empty() {
                    v = "IVA".into();
                }
                st.update(cx, |x, cx| {
                    if x.value() != v.as_str() {
                        x.set_value(v.clone(), window, cx);
                    }
                    match *k {
                        "signature" => x.set_placeholder(ng::text(&s, "name"), window, cx),
                        "founded" => x.set_placeholder(today_iso()[..4].to_string(), window, cx),
                        _ => {}
                    }
                });
            }
            for (k, st) in &self.neg.areas {
                let v = match k.strip_prefix("brand.") {
                    Some(bk) => ng::brand_text(&s, bk),
                    None => ng::text(&s, k),
                };
                st.update(cx, |x, cx| {
                    if x.value() != v.as_str() {
                        x.set_value(v.clone(), window, cx);
                    }
                });
            }
            let social = s.get("social").and_then(Value::as_object).cloned().unwrap_or_default();
            for (k, st) in &self.neg.socials {
                let v = social.get(*k).and_then(Value::as_str).unwrap_or_default().to_string();
                st.update(cx, |x, cx| {
                    if x.value() != v.as_str() {
                        x.set_value(v.clone(), window, cx);
                    }
                });
            }
        }
        if let Some(k) = self.neg.focus.take() {
            if let Some((_, st)) = self.neg.fields.iter().find(|(x, _)| *x == k) {
                st.update(cx, |s, cx| s.focus(window, cx));
            } else if let Some((_, st)) = self.neg.areas.iter().find(|(x, _)| *x == k) {
                st.update(cx, |s, cx| s.focus(window, cx));
            }
        }
    }

    pub fn neg_go_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.neg.tab = tab;
        self.neg.menu = None;
        // Conexiones se mira al entrar (y luego con «Comprobar ahora»).
        if tab == "conexiones" && self.neg.health.is_none() {
            self.neg_check_health(cx);
        }
        cx.notify();
    }

    /// Mi negocio › Conexiones › «Comprobar ahora»: Supabase, la web, las funciones y el MCP.
    pub fn neg_check_health(&mut self, cx: &mut Context<Self>) {
        if self.neg.health_busy {
            return;
        }
        self.neg.health_busy = true;
        cx.notify();
        let db = self.db.clone();
        let job = cx.background_executor().spawn(async move {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
            Some(rt.block_on(schwarck_core::health::check_all(&db, schwarck_core::DEFAULT_SUPABASE_KEY)))
        });
        cx.spawn(async move |weak, cx| {
            let report = job.await;
            let _ = weak.update(cx, |this, cx| {
                this.neg.health_busy = false;
                if let Some(r) = report {
                    this.neg.health = Some(r);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `goTo(check)`: a su pestaña y a su campo, o a Formas de cobro.
    fn neg_go_check(&mut self, c: ng::Check, cx: &mut Context<Self>) {
        if c.tab.is_empty() {
            self.go_section(Section::FormasCobro, cx);
            return;
        }
        if c.key == "logo" {
            self.neg_pick_logo(cx);
            return;
        }
        if c.tab == "marca" && c.key == "colors" && ng::brand_colors(&self.biz).is_empty() {
            self.neg.tab = "marca";
            self.neg_color_add(cx);
            return;
        }
        if c.tab == "marca" && c.key == "fonts" {
            self.neg.tab = "marca";
            self.neg.seq += 1;
            self.neg.menu = Some("font:heading".into());
            cx.notify();
            return;
        }
        self.neg.tab = c.tab;
        self.neg.focus = Some(c.key);
        cx.notify();
    }

    /// «Sube tu logo»: se elige del disco y se guarda dentro de los ajustes.
    pub fn neg_pick_logo(&mut self, cx: &mut Context<Self>) {
        if self.neg.logo_busy {
            return;
        }
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = weak.update(cx, |this, cx| {
                this.neg.logo_busy = true;
                cx.notify();
            });
            let read = cx.background_executor().spawn(async move { read_logo(&path) }).await;
            let _ = weak.update(cx, |this, cx| {
                this.neg.logo_busy = false;
                match read {
                    Ok(url) => {
                        this.neg_put(|s| {
                            s.insert("logo".into(), Value::String(url));
                        }, cx);
                        this.push_toast("Logo actualizado", Tone::Success, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            });
        })
        .detach();
    }

    /* ── La paleta ── */

    fn neg_colors_put(&mut self, f: impl FnOnce(&mut Vec<BrandColor>), cx: &mut Context<Self>) {
        self.neg_put(
            |s| {
                let mut colors = ng::brand_colors(s);
                f(&mut colors);
                ng::set_brand_colors(s, &colors);
            },
            cx,
        );
    }

    fn neg_color_set(&mut self, id: &str, f: impl FnOnce(&mut BrandColor), cx: &mut Context<Self>) {
        let id = id.to_string();
        self.neg_colors_put(
            move |list| {
                if let Some(c) = list.iter_mut().find(|c| c.id == id) {
                    f(c);
                }
            },
            cx,
        );
    }

    /// «Añadir»: el siguiente color de la lista, con el nombre de su sitio.
    pub fn neg_color_add(&mut self, cx: &mut Context<Self>) {
        if ng::brand_colors(&self.biz).len() >= ng::MAX_COLORS {
            return;
        }
        let id = schwarck_core::editor::uid();
        self.neg_colors_put(move |list| list.push(ng::next_brand_color(list, id)), cx);
    }

    fn neg_color_menu(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        self.neg.menu = None;
        let Some(c) = ng::brand_colors(&self.biz).into_iter().find(|c| c.id == id) else { return };
        match action {
            "doc" => {
                let hex = c.hex.clone();
                self.neg_put(
                    move |s| {
                        let mut style = s.get("style").and_then(Value::as_object).cloned().unwrap_or_default();
                        style.insert("accent".into(), Value::String(hex));
                        s.insert("style".into(), Value::Object(style));
                    },
                    cx,
                );
                self.push_toast("Tus documentos nuevos salen con este color", Tone::Success, cx);
            }
            "copy" => {
                cx.write_to_clipboard(ClipboardItem::new_string(c.hex.clone()));
                self.push_toast("Copiado", Tone::Success, cx);
            }
            "remove" => {
                let id = id.to_string();
                self.neg_colors_put(move |list| list.retain(|x| x.id != id), cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Abre el cambio de color de uno de la paleta, con su código en el campo.
    fn neg_color_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let key = format!("edit:{id}");
        if self.neg.menu.as_deref() == Some(key.as_str()) {
            self.neg.menu = None;
            cx.notify();
            return;
        }
        let hex = ng::brand_colors(&self.biz).into_iter().find(|c| c.id == id).map(|c| c.hex).unwrap_or_default();
        self.neg.color_hex.update(cx, |s, cx| s.set_value(hex, window, cx));
        self.neg.seq += 1;
        self.neg.menu = Some(key);
        cx.notify();
    }

    fn neg_toggle_menu(&mut self, key: String, cx: &mut Context<Self>) {
        if self.neg.menu.as_deref() == Some(key.as_str()) {
            self.neg.menu = None;
        } else {
            self.neg.seq += 1;
            self.neg.menu = Some(key);
        }
        cx.notify();
    }

    fn neg_font(&mut self, which: &'static str, key: &'static str, cx: &mut Context<Self>) {
        self.neg.menu = None;
        let k = if which == "heading" { "headingFont" } else { "bodyFont" };
        self.neg_put(
            |s| {
                let mut patch = Map::new();
                patch.insert(k.into(), Value::String(key.into()));
                ng::set_brand(s, patch);
            },
            cx,
        );
    }

    /* ── Logos y documentos ── */

    /// Una versión extra del logo: a Supabase Storage (`negocio/logos/…`) y su entrada en `brand.logos`.
    fn neg_upload_logo(&mut self, slot: &'static str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.pick_and_stage(crate::files::UploadSpec::new("logo").images().owner("crm_settings", "default"), window, cx, move |this, file, _w, cx| {
            let entry = BrandFile::entry(&file, &schwarck_core::models::now_iso());
            this.neg_put(|s| ng::set_brand_logo(s, slot, entry), cx);
        });
    }

    /// «Subir» en Documentos de marca: a Supabase Storage (`negocio/brand/…`) y a `brand.files`.
    fn neg_upload_brand_file(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.pick_and_stage(crate::files::UploadSpec::new("brand_asset").owner("crm_settings", "default"), window, cx, |this, file, _w, cx| {
            let entry = BrandFile::entry(&file, &schwarck_core::models::now_iso());
            this.neg_put(|s| ng::add_brand_file(s, entry), cx);
        });
    }

    /// Abre un archivo de marca: el de Supabase (copia local o enlace firmado) o, si es del panel
    /// viejo, su dirección en la web.
    fn neg_open_file(&mut self, f: &BrandFile, cx: &mut Context<Self>) {
        match &f.storage {
            Some(file) => self.open_stored(file.clone(), cx),
            None => cx.open_url(&format!("{WEB_ORIGIN}/api/admin/crm/files/{}", f.file_id)),
        }
    }

    fn neg_clear_logo(&mut self, slot: &'static str, cx: &mut Context<Self>) {
        self.neg_put(|s| ng::clear_logo(s, slot), cx);
    }

    fn neg_ask_remove_file(&mut self, f: &BrandFile, cx: &mut Context<Self>) {
        self.alert_seq += 1;
        self.confirm_delete = Some(ConfirmDelete {
            table: "__neg_file__",
            ids: vec![f.id.clone()],
            heading: format!("¿Quitar «{}»?", f.name),
            message: "Se quita de tus documentos de marca. No se puede deshacer.".into(),
            close_editor: false,
        });
        cx.notify();
    }

    /// Lo que confirma el aviso de «Documentos de marca». Devuelve si era suyo.
    pub fn neg_confirmed(&mut self, table: &str, ids: &[String], cx: &mut Context<Self>) -> bool {
        if table != "__neg_file__" {
            return false;
        }
        if let Some(id) = ids.first() {
            let id = id.clone();
            self.neg_put(move |s| ng::remove_brand_file(s, &id), cx);
        }
        true
    }

    /// «Llevar a Marketing» / «Actualizar en Marketing».
    fn neg_to_marketing(&mut self, cx: &mut Context<Self>) {
        let linked_id = ng::brand_text(&self.biz, "marketingId");
        let existing = self.snapshot.brands.iter().find(|b| !linked_id.is_empty() && b.id == linked_id).cloned();
        let was_linked = existing.is_some();
        let item = ng::to_marketing(&self.biz, existing.as_ref(), schwarck_core::editor::uid(), self.snapshot.brands.len());
        match self.db.save_brand(item) {
            Ok(saved) => {
                if !was_linked {
                    let id = saved.id.clone();
                    self.neg_put(
                        move |s| {
                            let mut patch = Map::new();
                            patch.insert("marketingId".into(), Value::String(id));
                            ng::set_brand(s, patch);
                        },
                        cx,
                    );
                }
                self.refresh_data();
                self.push_toast(if was_linked { "Tu marca en Marketing está al día" } else { "Tu marca ya está en Marketing" }, Tone::Success, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
        }
    }

    fn neg_step(&mut self, k: &'static str, delta: f64, min: f64, max: f64, cx: &mut Context<Self>) {
        let now = if k == "taxRate" && !self.biz.contains_key("taxRate") { 16.0 } else { ng::num(&self.biz, k) };
        let mut next = (now + delta).clamp(min, max);
        if k != "hourlyRate" {
            next = next.round();
        }
        self.neg_put(
            move |s| {
                s.insert(k.into(), json!(next));
            },
            cx,
        );
    }
}

/* ── Piezas ──────────────────────────────────────────────────────────── */

fn card(title: &str, description: &str, action: Option<AnyElement>, content: impl IntoElement, p: Palette) -> Div {
    crate::customers::panel(title, Some(description.to_string()), action, content, p)
}

fn text_field(app: &SchwarckApp, k: &str, p: Palette) -> Div {
    let (_, label, _, desc) = FIELDS.iter().find(|f| f.0 == k).copied().unwrap_or(("", "", "", ""));
    let st = app.neg.field(k);
    let input = Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
    let control = hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), false, p);
    hero_text_field(Some(label.to_string().into()), false, (!desc.is_empty()).then(|| desc.to_string().into()), None, control, p)
}

fn area_field(app: &SchwarckApp, k: &str, label_icon: Option<IconName>, p: Palette) -> Div {
    let (_, label, _, _) = AREAS.iter().find(|f| f.0 == k).copied().unwrap_or(("", "", 2, ""));
    let st = app.neg.area(k);
    let control = hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(st).appearance(false)).into_any_element(), app.focused_input == Some(st.entity_id()), false, None, p);
    let mut col = div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(4.0));
    col = match label_icon {
        Some(i) => col.child(div().flex().items_center().gap(px(6.0)).child(icon(i, 14.0, p.muted)).child(hero_label(label.to_string(), false, p))),
        None => col.child(hero_label(label.to_string(), false, p)),
    };
    col.child(control)
}

/// Dos columnas que pasan a una cuando no caben (`sm:grid-cols-2`).
fn two(a: Div, b: Div) -> Div {
    div().w_full().flex().flex_wrap().gap(px(16.0)).child(a.flex_1().min_w(px(240.0))).child(b.flex_1().min_w(px(240.0)))
}

/// Lo de la izquierda y una columna de 400 px a la derecha (`xl:grid-cols-[minmax(0,1fr)_400px]`).
fn with_side(main: Div, side: Div) -> Div {
    div().w_full().flex().flex_wrap().items_start().gap(px(16.0)).child(main.flex_1().min_w(px(520.0))).child(side.w(px(400.0)).flex_none())
}

/// El logo guardado, a `side` px: la imagen, el logo de Schwarck o nada.
fn logo_view(app: &SchwarckApp, url: &str, side: f32) -> Option<AnyElement> {
    if url.is_empty() {
        return None;
    }
    if url.ends_with("/favicon.svg") {
        return Some(brand_logo(side).into_any_element());
    }
    // Entero dentro de su caja (sin estirarse ni salirse), sea cuadrado, ancho o alto.
    app.neg.logo_image(url).map(|image| img(image).size(px(side)).object_fit(gpui::ObjectFit::Contain).into_any_element())
}

/* ── La pantalla ─────────────────────────────────────────────────────── */

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let body = match app.neg.tab {
        "marca" => marca(app, p, cx),
        "facturacion" => facturacion(app, p, cx),
        "escritorio" => crate::views::render_desktop_settings(app, p, cx).into_any_element(),
        "conexiones" => crate::conexiones_view::render(app, p, cx),
        _ => perfil(app, p),
    };
    div().w_full().flex().flex_col().gap(px(16.0)).child(identity_card(app, p, cx)).child(body).into_any_element()
}

fn identity_card(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let s = &app.biz;
    let [h1, h2, h3] = ng::brand_hues(s);
    let prof = ng::profile(s, app.snapshot.pay_templates.len());
    let issued = app.snapshot.docs.iter().filter(|d| !d.number.is_empty() && d.doc_type != "receipt").count();
    let colors: Vec<BrandColor> = ng::brand_colors(s).into_iter().filter(|c| ng::is_hex(&c.hex)).collect();
    let name = ng::text(s, "name");
    let shown_name = if name.is_empty() { "Tu negocio".to_string() } else { name.clone() };

    // La portada: tus colores, en suave.
    let cover = div()
        .relative()
        .h(px(128.0))
        .overflow_hidden()
        .child(div().absolute().top_0().bottom_0().left_0().w(gpui::relative(0.56)).opacity(0.85).bg(linear_gradient(90.0, linear_color_stop(hexc(&h1), 0.0), linear_color_stop(hexc(&h2), 1.0))))
        .child(div().absolute().top_0().bottom_0().right_0().w(gpui::relative(0.45)).opacity(0.85).bg(linear_gradient(90.0, linear_color_stop(hexc(&h2), 0.0), linear_color_stop(hexc(&h3), 1.0))))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(48.0)).bg(linear_gradient(0.0, linear_color_stop(p.surface, 0.0), linear_color_stop(p.surface.opacity(0.0), 1.0))));

    // El logo (pulsarlo lo cambia).
    let logo_url = ng::text(s, "logo");
    let ink = ng::ink_on(&h1);
    // El recuadro es de 112 px con 4 px de borde: dentro quedan 104 px con esquinas de 24 px, y el
    // logo va a 76 px para que ninguna esquina lo corte. GPUI no recorta a los hijos por las esquinas
    // redondeadas, así que el fondo de dentro lleva su propio redondeo.
    let inner = match logo_view(app, &logo_url, 76.0) {
        Some(el) => div().size_full().rounded(px(24.0)).overflow_hidden().bg(gpui::white()).flex().items_center().justify_center().child(el),
        None => div().size_full().rounded(px(24.0)).bg(hexc(&h1)).flex().items_center().justify_center().text_size(px(30.0)).font_weight(FontWeight::BOLD).text_color(hexc(ink)).child(ng::initial(&name)),
    };
    let tile = div()
        .id("neg-logo")
        .group("neg-logo")
        .relative()
        .size(px(112.0))
        .flex_none()
        .rounded(px(28.0))
        .overflow_hidden()
        .border_4()
        .border_color(p.surface)
        .shadow(p.overlay_shadow())
        .cursor_pointer()
        .child(inner)
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .rounded(px(24.0))
                .bg(gpui::black().opacity(0.55))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(gpui::white())
                .opacity(if app.neg.logo_busy { 1.0 } else { 0.0 })
                .group_hover("neg-logo", |s| s.opacity(1.0))
                .child(icon(IconName::Pencil, 16.0, gpui::white()))
                .child(if app.neg.logo_busy { "Leyendo…" } else if logo_url.is_empty() { "Subir" } else { "Cambiar" }),
        )
        .on_click(cx.listener(|this, _ev, _w, cx| this.neg_pick_logo(cx))).pressable(None, 28.0, p);

    // Nombre, frase y lo que te identifica.
    let mut chips = div().mt(px(4.0)).flex().flex_wrap().items_center().gap(px(6.0));
    let site = ng::site_text(&ng::text(s, "website"));
    if !site.is_empty() {
        chips = chips.child(hero_chip(site, Tone::Default, ChipVariant::Secondary, Some(IconName::Globe), false, p));
    }
    for (k, ico) in [("email", IconName::Envelope), ("phone", IconName::Handset)] {
        let v = ng::text(s, k);
        if !v.is_empty() {
            chips = chips.child(hero_chip(v, Tone::Default, ChipVariant::Secondary, Some(ico), false, p));
        }
    }
    let currency = schwarck_core::work::settings_currency(s);
    chips = chips.child(hero_chip(format!("Cobras en {currency}"), Tone::Default, ChipVariant::Secondary, Some(IconName::CircleDollar), false, p));
    if !colors.is_empty() {
        let mut dots = div().ml(px(4.0)).flex();
        for (i, c) in colors.iter().take(6).enumerate() {
            dots = dots.child(div().size(px(20.0)).rounded_full().border_2().border_color(p.surface).bg(hexc(&c.hex)).when(i > 0, |d| d.ml(px(-6.0))));
        }
        chips = chips.child(dots);
    }
    let tagline = ng::text(s, "tagline");
    let mut who = div()
        .flex()
        .min_w(px(0.0))
        .flex_1()
        .flex_col()
        .gap(px(6.0))
        .pb(px(4.0))
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(ng::eyebrow(s).to_uppercase()))
        .child(div().truncate().text_size(px(30.0)).line_height(px(36.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(shown_name));
    who = if tagline.is_empty() {
        who.child(
            div()
                .id("neg-add-tagline")
                .text_sm()
                .text_color(p.muted)
                .underline()
                .cursor_pointer()
                .hover(|s| s.text_color(p.fg))
                .child("Añade una frase que diga qué haces")
                .on_click(cx.listener(|this, _ev, _w, cx| this.neg_go_check(ng::CHECKS[2], cx))),
        )
    } else {
        who.child(div().max_w(px(672.0)).text_color(p.muted).child(tagline))
    };
    who = who.child(chips);

    // Cuánto le falta al perfil.
    let tone = if prof.pct == 100 { Tone::Success } else { Tone::Accent };
    let ring = div().relative().flex_none().size(px(64.0)).child(progress_circle(prof.pct as f32, 64.0, tone, false, p)).child(
        div().absolute().inset_0().flex().items_center().justify_center().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if prof.pct == 100 {
            icon(IconName::CircleCheck, 20.0, p.success).into_any_element()
        } else {
            format!("{}%", prof.pct).into_any_element()
        }),
    );
    let mut text = div()
        .flex()
        .min_w(px(0.0))
        .flex_col()
        .items_start()
        .gap(px(4.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(prof.title()))
        .child(div().text_xs().text_color(p.muted).child(prof.missing_text()));
    if let Some(next) = prof.missing.first().copied() {
        text = text.child(
            hero_button_icon("neg-next", IconName::Plus, next.cta, BtnVariant::Tertiary, p)
                .mt(px(2.0))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_go_check(next, cx))),
        );
    }
    let progress = div().w(px(320.0)).flex_none().flex().items_center().gap(px(16.0)).rounded(px(24.0)).bg(p.surface_secondary).p(px(12.0)).pr(px(16.0)).mb(px(4.0)).child(ring).child(text);

    let head = div().relative().mt(px(-64.0)).px(px(28.0)).pb(px(8.0)).flex().flex_wrap().items_end().gap(px(20.0)).child(tile).child(who).child(progress);

    // Lo que llevas hecho con este nombre.
    let stats: [(&str, usize, IconName, Section); 4] = [
        ("Clientes", app.snapshot.customers.len(), IconName::Persons, Section::Clientes),
        ("Documentos emitidos", issued, IconName::Receipt, Section::Facturas),
        ("Proyectos", app.snapshot.projects.len(), IconName::Folder, Section::Proyectos),
        ("Servicios", app.snapshot.catalog.len(), IconName::Box, Section::Catalogo),
    ];
    let mut row = div().w_full().flex().px(px(20.0)).pt(px(12.0)).gap(px(1.0));
    for (label, value, ico, sec) in stats {
        row = row.child(
            div()
                .id(ElementId::Name(format!("neg-stat-{label}").into()))
                .group(ElementId::Name(format!("neg-stat-{label}").into()).to_string())
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .px(px(12.0))
                .py(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_secondary))
                .child(div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(p.surface_secondary).child(icon(ico, 16.0, p.muted)))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_col()
                        .child(div().text_lg().line_height(px(22.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value.to_string()))
                        .child(div().truncate().text_xs().text_color(p.muted).child(label)),
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| this.go_section(sec, cx))),
        );
    }

    // Las pestañas.
    let idx = TABS.iter().position(|(k, _)| *k == app.neg.tab).unwrap_or(0);
    let items: Vec<AnyElement> = TABS
        .iter()
        .enumerate()
        .map(|(i, &(k, l))| {
            let ico = match k {
                "marca" => IconName::Palette,
                "facturacion" => IconName::Receipt,
                "escritorio" => IconName::Display,
                "conexiones" => IconName::CloudCheck,
                _ => IconName::Briefcase,
            };
            tab_item(ElementId::Name(format!("neg-tab-{k}").into()), Some(ico), l, i == idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_go_tab(k, cx)))
                .into_any_element()
        })
        .collect();
    // La píldora con la que se cambia de vista en toda la app (decisión de Alan, 12 dic); en
    // estrecho se desliza de lado en vez de cortarse.
    let tabs = div()
        .px(px(20.0))
        .pt(px(4.0))
        .pb(px(16.0))
        .child(div().id("neg-tabs-scroll").max_w_full().flex().overflow_x_scroll().child(div().flex_none().child(sliding_tabs(&app.tabs_reg, "neg-tabs", idx, TabsVariant::Track, items, p))));

    hero_card(CardVariant::Default, p).p(px(0.0)).gap(px(0.0)).overflow_hidden().child(cover).child(head).child(row).child(tabs).into_any_element()
}

/// «Así te ven tus clientes»: el encabezado de la próxima factura con los datos de hoy.
fn preview(app: &SchwarckApp, p: Palette) -> Div {
    let s = &app.biz;
    let accent_key = s.get("style").and_then(|v| v.get("accent")).and_then(Value::as_str).unwrap_or("ink").to_string();
    let accent = color_from_hex(schwarck_core::editor::accent_color(&accent_key));
    let ink = color_from_hex(0x16181b);
    let body = color_from_hex(0x3a3f46);
    let muted = color_from_hex(0x7a8088);
    let faint = color_from_hex(0xa3a8ae);
    let eyebrow = |t: &str| div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).text_color(muted).child(t.to_uppercase());
    let name = ng::text(s, "name");
    let tax = ng::text(s, "taxId");
    let year = &today_iso()[..4];
    let number = ng::next_number("invoice", year, app.snapshot.docs.iter().map(|d| d.number.as_str()));
    let mut brand = div().flex().min_w(px(0.0)).items_center().gap(px(12.0));
    if let Some(logo) = logo_view(app, &ng::text(s, "logo"), 40.0) {
        brand = brand.child(div().max_w(px(96.0)).max_h(px(40.0)).flex().items_center().child(logo));
    }
    brand = brand.child(
        div()
            .min_w(px(0.0))
            .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(ink).child(if name.is_empty() { "Tu negocio".to_string() } else { name.clone() }))
            .when(!tax.is_empty(), |d| d.child(div().text_size(px(11.0)).text_color(muted).child(tax.clone()))),
    );
    let lines = ng::preview_lines(s);
    let mut from = div().flex_1().min_w(px(0.0)).child(eyebrow("De"));
    if lines.is_empty() {
        from = from.child(div().text_color(faint).child("Tus datos de contacto"));
    }
    for l in lines {
        from = from.child(div().truncate().child(l));
    }
    let to = div().flex_1().min_w(px(0.0)).child(eyebrow("Para")).child(div().child("Tu cliente")).child(div().text_color(faint).child("Su dirección y su correo"));
    let currency = schwarck_core::work::settings_currency(s);
    let mut sheet = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .rounded(px(16.0))
        .bg(gpui::white())
        .p(px(20.0))
        .text_size(px(12.0))
        .line_height(px(19.0))
        .text_color(body)
        .shadow(p.overlay_shadow())
        .child(div().h(px(4.0)).rounded_full().bg(accent))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(brand)
                .child(div().flex_none().flex().flex_col().items_end().child(eyebrow("Factura")).child(div().font_weight(FontWeight::SEMIBOLD).text_color(accent).child(number))),
        )
        .child(div().flex().gap(px(16.0)).child(from).child(to))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .border_t_1()
                .border_color(gpui::black().opacity(0.05))
                .pt(px(12.0))
                .child(format!("Vence en {} días", ng::num(s, "dueDays").round() as i64))
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(ink).child(format!("Total en {currency}"))),
        );
    let notes = ng::text(s, "notes");
    let signature = ng::text(s, "signature");
    if !notes.is_empty() || !signature.is_empty() || !name.is_empty() {
        sheet = sheet.child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .gap(px(12.0))
                .text_size(px(11.0))
                .child(div().flex_1().min_w(px(0.0)).text_color(muted).child(notes))
                .child(div().flex_none().border_t_1().border_color(ink.opacity(0.4)).pt(px(4.0)).italic().text_color(ink).child(if signature.is_empty() { name } else { signature })),
        );
    }
    card("Así te ven tus clientes", "El encabezado de tu próxima factura, con tus datos de hoy.", None, sheet, p)
}

/* ── Perfil ──────────────────────────────────────────────────────────── */

fn perfil(app: &SchwarckApp, p: Palette) -> AnyElement {
    let who = card(
        "Quién eres",
        "Sale en el encabezado de cada factura, cotización y propuesta.",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(two(text_field(app, "name", p), text_field(app, "taxId", p)))
            .child(text_field(app, "tagline", p))
            .child(two(text_field(app, "industry", p), text_field(app, "founded", p)))
            .child(text_field(app, "signature", p)),
        p,
    );
    let contact = card(
        "Contacto",
        "Cómo te encuentran tus clientes.",
        None,
        div().flex().flex_col().gap(px(16.0)).child(two(text_field(app, "email", p), text_field(app, "phone", p))).child(text_field(app, "website", p)).child(area_field(app, "address", None, p)),
        p,
    );
    let mut grid = div().flex().flex_col().gap(px(12.0));
    let socials: Vec<Div> = ng::SOCIALS
        .iter()
        .map(|(k, name, _)| {
            let st = &app.neg.socials.iter().find(|(x, _)| x == k).expect("red").1;
            let ico = match *k {
                "instagram" => IconName::At,
                "linkedin" => IconName::Briefcase,
                "whatsapp" => IconName::Handset,
                "github" => IconName::Code,
                "facebook" => IconName::Persons,
                _ => IconName::PaperPlane,
            };
            let input = Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().flex().items_center().gap(px(6.0)).child(icon(ico, 14.0, p.muted)).child(hero_label(name.to_string(), false, p)))
                .child(hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), false, p))
        })
        .collect();
    let mut it = socials.into_iter();
    while let (Some(a), b) = (it.next(), it.next()) {
        grid = grid.child(match b {
            Some(b) => two(a, b),
            None => a,
        });
    }
    let nets = card("Redes", "Donde te siguen. Vacías, no salen en ningún sitio.", None, grid, p);
    with_side(div().flex().flex_col().gap(px(16.0)).child(who).child(contact).child(nets), div().flex().flex_col().gap(px(16.0)).child(preview(app, p))).into_any_element()
}

/* ── Identidad de marca ──────────────────────────────────────────────── */

fn marca(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(en_uso(app, p, cx))
        .child(div().w_full().flex().flex_wrap().gap(px(16.0)).child(colores(app, p, cx).flex_1().min_w(px(420.0))).child(tipografia(app, p, cx).flex_1().min_w(px(420.0))))
        .child(div().w_full().flex().flex_wrap().gap(px(16.0)).child(logos(app, p, cx).flex_1().min_w(px(420.0))).child(documentos(app, p, cx).flex_1().min_w(px(420.0))))
        .child(voz(app, p, cx))
        .into_any_element()
}

/// «Tu marca en uso»: el logo, los colores y la frase en una tarjeta, una publicación y un botón,
/// sobre claro y sobre oscuro. Cambia en cuanto cambias algo abajo.
fn en_uso(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let s = &app.biz;
    let [h1, h2, h3] = ng::brand_hues(s);
    let (c1, c2, c3) = (hexc(&h1), hexc(&h2), hexc(&h3));
    let (i1, i2) = (hexc(ng::ink_on(&h1)), hexc(ng::ink_on(&h2)));
    let name = { let n = ng::text(s, "name"); if n.is_empty() { "Tu negocio".to_string() } else { n } };
    let tagline = { let t = ng::text(s, "tagline"); if t.is_empty() { "La frase que dice qué haces".to_string() } else { t } };
    let site = ng::site_text(&ng::text(s, "website"));
    let logo_url = ng::text(s, "logo");
    let logo = |side: f32| -> AnyElement {
        match logo_view(app, &logo_url, side - 10.0) {
            Some(el) => div().size(px(side)).flex_none().rounded(px(side * 0.28)).bg(gpui::white()).flex().items_center().justify_center().child(el).into_any_element(),
            None => div().size(px(side)).flex_none().rounded(px(side * 0.28)).bg(c2).flex().items_center().justify_center().font_weight(FontWeight::BOLD).text_color(i2).child(ng::initial(&name)).into_any_element(),
        }
    };
    let frame = |label: &str, el: Div| div().flex_1().min_w(px(220.0)).flex().flex_col().gap(px(8.0)).child(el.h(px(168.0)).w_full().rounded(px(20.0)).overflow_hidden()).child(div().text_xs().text_color(p.muted).child(label.to_string()));
    let business = div().bg(c1).p(px(18.0)).flex().flex_col().justify_between().child(logo(44.0)).child(
        div().flex().flex_col().gap(px(2.0)).child(div().truncate().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(i1).child(name.clone())).child(div().truncate().text_xs().text_color(i1.opacity(0.75)).child(if site.is_empty() { tagline.clone() } else { site.clone() })),
    );
    let post = div().bg(linear_gradient(135.0, linear_color_stop(c2, 0.0), linear_color_stop(c3, 1.0))).p(px(18.0)).flex().flex_col().justify_between().child(div().text_xl().line_height(px(26.0)).font_weight(FontWeight::BOLD).text_color(i2).line_clamp(3).child(tagline)).child(div().flex().items_center().gap(px(8.0)).child(logo(24.0)).child(div().truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(i2).child(name)));
    let half = |bg: gpui::Hsla, label: &str, hex: &str, base: &str| {
        // El enlace, en el primer color que se lea sobre ese fondo.
        let link = [&h2, &h3, &h1].into_iter().find(|c| ng::contrast(c, base) >= 4.5).cloned().unwrap_or_else(|| hex.to_string());
        div().flex_1().bg(bg).p(px(14.0)).flex().flex_col().items_center().justify_center().gap(px(10.0)).child(div().px(px(14.0)).py(px(7.0)).rounded_full().bg(c2).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(i2).child("Escríbeme")).child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(hexc(&link)).child(label.to_string()))
    };
    let buttons = div().flex().border_1().border_color(p.border).child(half(gpui::white(), "Ver más", "#16181b", "#ffffff")).child(half(hexc("#16181b"), "Ver más", "#ffffff", "#16181b"));
    let copy = hero_button_icon("neg-brief", IconName::Copy, "Copiar identidad", BtnVariant::Secondary, p)
        .tip("Colores, letras, voz y pautas en texto, para Claude o para quien diseña", p)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(ng::identity_brief(&this.biz)));
            this.push_toast("Identidad copiada", Tone::Success, cx);
        }))
        .into_any_element();
    card("Tu marca en uso", "Así se ve con lo que eliges abajo. Cambia al momento.", Some(copy), div().w_full().flex().flex_wrap().gap(px(16.0)).child(frame("Tarjeta", business)).child(frame("Publicación", post)).child(frame("Botones y enlaces, en claro y en oscuro", buttons)), p)
}

fn colores(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let colors = ng::brand_colors(&app.biz);
    let doc_accent = app.biz.get("style").and_then(|v| v.get("accent")).and_then(Value::as_str).unwrap_or_default().to_string();
    let full = colors.len() >= ng::MAX_COLORS;
    let add = hero_button_icon("neg-col-add", IconName::Plus, "Añadir", BtnVariant::Secondary, p)
        .when(full, |b| b.opacity(0.45))
        .on_click(cx.listener(|this, _ev, _w, cx| this.neg_color_add(cx)))
        .into_any_element();
    if colors.is_empty() {
        let mut dots = div().flex();
        for (i, c) in schwarck_core::portal::COLORS.iter().take(5).enumerate() {
            dots = dots.child(div().size(px(32.0)).rounded_full().border_2().border_color(p.surface).bg(hexc(c)).when(i > 0, |d| d.ml(px(-8.0))));
        }
        let empty = div()
            .id("neg-col-empty")
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .rounded(px(24.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px(px(24.0))
            .py(px(32.0))
            .cursor_pointer()
            .hover(|s| s.bg(p.surface_secondary))
            .child(dots)
            .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Elige los colores de tu marca"))
            .child(div().max_w(px(320.0)).text_center().text_sm().text_color(p.muted).child("Pintan tu ficha, y puedes usarlos en tus facturas y propuestas."))
            .on_click(cx.listener(|this, _ev, _w, cx| this.neg_color_add(cx)));
        return card("Colores", "Tu paleta. Cualquiera puede ser el color de tus documentos.", Some(add), empty, p);
    }
    // La franja con toda la paleta.
    let mut strip = div().h(px(80.0)).flex().overflow_hidden().rounded(px(16.0)).border_1().border_color(p.border);
    for c in &colors {
        let ink = hexc(ng::ink_on(&c.hex));
        strip = strip.child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .justify_end()
                .gap(px(2.0))
                .p(px(10.0))
                .bg(hexc(&c.hex))
                .child(div().truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(ink).child(c.name.clone()))
                .child(div().truncate().text_size(px(10.0)).text_color(ink.opacity(0.8)).child(c.hex.to_uppercase())),
        );
    }
    let mut list = div().flex().flex_col().gap(px(8.0));
    for (i, c) in colors.iter().enumerate() {
        let id = c.id.clone();
        let edit_open = app.neg.menu.as_deref() == Some(format!("edit:{id}").as_str());
        let menu_open = app.neg.menu.as_deref() == Some(format!("color:{id}").as_str());
        let id_e = id.clone();
        let mut swatch = div().relative().child(
            div()
                .id(ElementId::Name(format!("neg-col-sw-{id}").into()))
                .size(px(40.0))
                .rounded(px(12.0))
                .bg(hexc(&c.hex))
                .border_1()
                .border_color(gpui::black().opacity(0.08))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, w, cx| this.neg_color_edit(&id_e, w, cx))).pressable(None, 12.0, p),
        );
        if edit_open {
            let mut presets = div().flex().flex_wrap().justify_center().gap(px(6.0));
            for preset in schwarck_core::portal::COLORS {
                let idp = id.clone();
                presets = presets.child(
                    div()
                        .id(ElementId::Name(format!("neg-col-p-{id}-{preset}").into()))
                        .size(px(20.0))
                        .rounded_full()
                        .bg(hexc(preset))
                        .cursor_pointer()
                        .when(preset.eq_ignore_ascii_case(&c.hex), |d| d.border_2().border_color(p.fg))
                        .on_click(cx.listener(move |this, _ev, w, cx| {
                            this.neg_color_set(&idp, |c| c.hex = preset.to_string(), cx);
                            this.neg.color_hex.update(cx, |s, cx| s.set_value(preset, w, cx));
                        })).pressable(None, 999.0, p),
                );
            }
            let hex_in = Input::new(&app.neg.color_hex).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
            let body = panel_box(
                256.0,
                vec![
                    div().h(px(48.0)).rounded(px(14.0)).bg(hexc(&c.hex)).into_any_element(),
                    div()
                        .pt(px(8.0))
                        .child(hero_field_group(hex_in.into_any_element(), app.focused_input == Some(app.neg.color_hex.entity_id()), false, p))
                        .into_any_element(),
                    presets.pt(px(10.0)).pb(px(4.0)).into_any_element(),
                ],
                p,
            )
            .p(px(12.0));
            swatch = swatch.child(crate::pages_view::below_start(app.neg.seq, 40.0, body));
        }
        let name_st = app.neg.color_names.iter().find(|(x, _)| *x == id).map(|(_, e)| e.clone());
        let name_el = match name_st {
            Some(st) => Input::new(&st).appearance(false).px(px(4.0)).py(px(2.0)).w_full().font_weight(FontWeight::MEDIUM).into_any_element(),
            None => div().px(px(4.0)).font_weight(FontWeight::MEDIUM).child(c.name.clone()).into_any_element(),
        };
        let idm = id.clone();
        let mut more = div().relative().child(
            icon_button(ElementId::Name(format!("neg-col-more-{id}").into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_toggle_menu(format!("color:{idm}"), cx))),
        );
        if menu_open {
            let (a, b, d) = (id.clone(), id.clone(), id.clone());
            let rows = vec![
                menu_row(format!("neg-cm-doc-{id}"), Some(IconName::Receipt), "Usar en mis documentos", None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_color_menu(&a, "doc", cx)))
                    .into_any_element(),
                menu_row(format!("neg-cm-copy-{id}"), Some(IconName::Copy), &format!("Copiar {}", c.hex), None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_color_menu(&b, "copy", cx)))
                    .into_any_element(),
                menu_row(format!("neg-cm-rm-{id}"), Some(IconName::TrashBin), "Quitar", None, true, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_color_menu(&d, "remove", cx)))
                    .into_any_element(),
            ];
            more = more.child(below_end(app.neg.seq, 32.0, panel_box(224.0, rows, p)));
        }
        let _ = i;
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .p(px(8.0))
                .pr(px(6.0))
                .child(swatch)
                .child(div().flex().min_w(px(0.0)).flex_1().flex_col().text_sm().text_color(p.fg).child(name_el).child(div().px(px(4.0)).truncate().text_xs().text_color(p.muted).child(if ng::is_hex(&c.hex) { format!("{} · {}", c.hex.to_uppercase(), ng::color_use(&c.hex)) } else { c.hex.to_uppercase() })))
                .when(doc_accent.eq_ignore_ascii_case(&c.hex), |d| d.child(hero_chip("En documentos", Tone::Accent, ChipVariant::Soft, None, false, p)))
                .child(more),
        );
    }
    card("Colores", "Tu paleta. Cualquiera puede ser el color de tus documentos.", Some(add), div().flex().flex_col().gap(px(12.0)).child(strip).child(list), p)
}

fn font_select(app: &SchwarckApp, which: &'static str, label: &str, value: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let family = schwarck_core::portal::FONTS.iter().find(|f| f.0 == value).map_or("Elegir…", |f| f.1);
    let key = format!("font:{which}");
    let open = app.neg.menu.as_deref() == Some(key.as_str());
    let k2 = key.clone();
    let trigger = hero_select_trigger(ElementId::Name(format!("neg-{key}").into()), family, false, open, p).on_click(cx.listener(move |this, _ev, _w, cx| this.neg_toggle_menu(k2.clone(), cx)));
    let mut wrap = div().relative().w_full().child(trigger);
    if open {
        let rows: Vec<AnyElement> = schwarck_core::portal::FONTS
            .iter()
            .map(|&(k, fam)| {
                menu_row(format!("neg-font-{which}-{k}"), if k == value { Some(IconName::Check) } else { None }, fam, None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_font(which, k, cx)))
                    .into_any_element()
            })
            .collect();
        wrap = wrap.child(crate::pages_view::below_start(app.neg.seq, 36.0, panel_box(240.0, rows, p)));
    }
    div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(4.0)).child(hero_label(label.to_string(), false, p)).child(wrap)
}

fn tipografia(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let s = &app.biz;
    let heading = { let h = ng::brand_text(s, "headingFont"); if h.is_empty() { "inter".to_string() } else { h } };
    let body = { let b = ng::brand_text(s, "bodyFont"); if b.is_empty() { "inter".to_string() } else { b } };
    let fam = |k: &str| schwarck_core::portal::FONTS.iter().find(|f| f.0 == k).map_or("Inter", |f| f.1);
    let name = ng::text(s, "name");
    let tagline = ng::text(s, "tagline");
    let sample = div()
        .flex()
        .flex_1()
        .flex_col()
        .justify_center()
        .gap(px(8.0))
        .rounded(px(16.0))
        .bg(p.surface_secondary)
        .p(px(20.0))
        .child(div().flex().items_baseline().gap(px(16.0)).child(div().text_size(px(48.0)).line_height(px(48.0)).font_weight(FontWeight::BOLD).text_color(p.fg).child("Aa")).child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", fam(&heading), fam(&body)))))
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if name.is_empty() { "Tu negocio".to_string() } else { name }))
        .child(div().text_sm().text_color(p.muted).child(if tagline.is_empty() { "Así se lee un párrafo escrito con tu letra de textos: claro, cercano y con tu estilo.".to_string() } else { tagline }));
    card(
        "Tipografía",
        "La letra de tus títulos y la de tus textos.",
        None,
        div().flex().flex_1().flex_col().gap(px(16.0)).child(two(font_select(app, "heading", "Títulos", &heading, p, cx), font_select(app, "body", "Textos", &body, p, cx))).child(sample),
        p,
    )
}

fn logos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let s = &app.biz;
    let mut grid = div().w_full().flex().flex_wrap().gap(px(12.0));
    for (slot, name, hint) in ng::LOGO_SLOTS {
        let dark = slot == "light";
        let main_url = ng::text(s, "logo");
        let extra = (slot != "main").then(|| ng::brand_logo(s, slot)).flatten();
        let has = if slot == "main" { !main_url.is_empty() } else { extra.is_some() };
        let bg = if dark { color_from_hex(0x16181b) } else if has { Palette::white() } else { p.surface_secondary };
        let content: AnyElement = if slot == "main" && has {
            logo_view(app, &main_url, 96.0).unwrap_or_else(|| div().into_any_element())
        } else if let Some(local) = extra.as_ref().and_then(|f| f.storage.as_ref()).map(|r| schwarck_core::storage::local_path(&schwarck_core::storage::media_dir(), r)).filter(|l| l.exists()) {
            gpui::img(local).size(px(96.0)).object_fit(gpui::ObjectFit::Contain).into_any_element()
        } else if let Some(f) = &extra {
            // Las versiones extra: la imagen si está en este equipo; si no, su nombre.
            div().flex().flex_col().items_center().gap(px(4.0)).px(px(8.0)).text_xs().text_color(if dark { gpui::white().opacity(0.7) } else { p.muted }).child(icon(IconName::Picture, 20.0, if dark { gpui::white().opacity(0.7) } else { p.muted })).child(div().max_w_full().truncate().child(f.name.clone())).into_any_element()
        } else {
            div().flex().flex_col().items_center().gap(px(4.0)).text_xs().text_color(if dark { gpui::white().opacity(0.7) } else { p.muted }).child(icon(IconName::Picture, 20.0, if dark { gpui::white().opacity(0.7) } else { p.muted })).child(if slot == "main" && app.neg.logo_busy { "Subiendo…" } else { "Subir" }).into_any_element()
        };
        let mut tile = div()
            .id(ElementId::Name(format!("neg-logo-{slot}").into()))
            .relative()
            .w_full()
            .h(px(132.0))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(px(16.0))
            .bg(bg)
            .p(px(12.0))
            .cursor_pointer()
            .child(content);
        tile = if has { tile.border_1().border_color(gpui::black().opacity(0.05)) } else { tile.border_1().border_dashed().border_color(p.border) };
        tile = tile.on_click(cx.listener(move |this, _ev, window, cx| {
            if slot == "main" {
                this.neg_pick_logo(cx);
            } else {
                this.neg_upload_logo(slot, window, cx);
            }
        }));
        let mut corner = div().absolute().top(px(6.0)).right(px(6.0)).flex().rounded_full().bg(p.surface.opacity(0.9)).shadow(p.surface_shadow());
        if has {
            if let Some(f) = &extra {
                let fc = f.clone();
                corner = corner.child(icon_button(ElementId::Name(format!("neg-logo-dl-{slot}").into()), IconName::ArrowDownToLine, BtnVariant::Ghost, BtnSize::Sm, p).tip("Descargar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.neg_open_file(&fc, cx))));
            }
            corner = corner.child(
                icon_button(ElementId::Name(format!("neg-logo-rm-{slot}").into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_clear_logo(slot, cx))),
            );
        }
        grid = grid.child(
            div()
                .relative()
                .flex_1()
                .min_w(px(120.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(tile)
                .when(has, |d| d.child(corner))
                .child(div().flex().min_w(px(0.0)).flex_col().child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name)).child(div().truncate().text_xs().text_color(p.muted).child(hint))),
        );
    }
    card("Logos", "Todas las versiones de tu logo, a mano para descargarlas.", None, grid, p)
}

fn documentos(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let files = ng::brand_files(&app.biz);
    let up = hero_button_icon("neg-doc-up", IconName::Plus, "Subir", BtnVariant::Secondary, p)
        .on_click(cx.listener(|this, _ev, window, cx| this.neg_upload_brand_file(window, cx)))
        .into_any_element();
    let content: AnyElement = if files.is_empty() {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .rounded(px(24.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px(px(24.0))
            .py(px(32.0))
            .child(icon(IconName::FileText, 28.0, p.muted))
            .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Tu manual de marca, aquí"))
            .child(div().max_w(px(320.0)).text_center().text_sm().text_color(p.muted).child("O cualquier archivo de tu identidad: guías, plantillas, tarjetas. Hasta 50 MB cada uno, guardados en Supabase."))
            .into_any_element()
    } else {
        let mut list = div().flex().flex_col().gap(px(6.0));
        for f in files {
            let (f1, f2) = (f.clone(), f.clone());
            let fc = f.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(16.0))
                    .p(px(8.0))
                    .hover(|s| s.bg(p.surface_secondary))
                    .child(div().size(px(40.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(if f.is_pdf() { p.chip_soft_bg(Tone::Danger) } else { p.surface_secondary }).child(icon(if f.is_pdf() { IconName::FileText } else { IconName::Picture }, 20.0, if f.is_pdf() { p.danger } else { p.muted })))
                    .child(
                        div()
                            .id(ElementId::Name(format!("neg-doc-{}", f.id).into()))
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .cursor_pointer()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(f.name.clone()))
                            .child(div().text_xs().text_color(p.muted).child(f.meta()))
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_open_file(&f1, cx))),
                    )
                    .child(icon_button(ElementId::Name(format!("neg-doc-open-{}", f.id).into()), IconName::ArrowUpRightFromSquare, BtnVariant::Ghost, BtnSize::Sm, p).tip("Abrir", p).on_click(cx.listener(move |this, _ev, _w, cx| this.neg_open_file(&f2, cx))))
                    .child(
                        icon_button(ElementId::Name(format!("neg-doc-rm-{}", f.id).into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.neg_ask_remove_file(&fc, cx))),
                    ),
            );
        }
        list.into_any_element()
    };
    card("Documentos de marca", "Tu manual de marca, plantillas, presentaciones… En PDF o imagen.", Some(up), content, p)
}

fn voz(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let linked_id = ng::brand_text(&app.biz, "marketingId");
    let linked = !linked_id.is_empty() && app.snapshot.brands.iter().any(|b| b.id == linked_id);
    let btn = hero_button_icon("neg-to-mk", IconName::Megaphone, if linked { "Actualizar en Marketing" } else { "Llevar a Marketing" }, BtnVariant::Secondary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.neg_to_marketing(cx)))
        .into_any_element();
    card(
        "Voz y estilo",
        "Cómo hablas y lo que nunca harías con tu marca. Lo lee Claude al escribir por ti.",
        Some(btn),
        two(area_field(app, "brand.voice", Some(IconName::Sparkles), p), area_field(app, "brand.guidelines", Some(IconName::SquareArticle), p)),
        p,
    )
}

/* ── Facturación ─────────────────────────────────────────────────────── */

fn stepper(id: &'static str, label: &str, value: String, k: &'static str, step: f64, min: f64, max: f64, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let dec = stepper_btn(ElementId::Name(format!("{id}-dec").into()), IconName::Minus, p).on_click(cx.listener(move |this, _ev, _w, cx| this.neg_step(k, -step, min, max, cx))).into_any_element();
    let inc = stepper_btn(ElementId::Name(format!("{id}-inc").into()), IconName::Plus, p).on_click(cx.listener(move |this, _ev, _w, cx| this.neg_step(k, step, min, max, cx))).into_any_element();
    number_stepper(label.to_string(), value, dec, inc, p)
}

fn days(n: f64) -> String {
    let n = n.round() as i64;
    if n == 1 { "1 día".into() } else { format!("{n} días") }
}

fn facturacion(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let s = &app.biz;
    let currency = schwarck_core::work::settings_currency(s);
    let cash = currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase()) && currency != "USDT";
    let rate = ng::num(s, "hourlyRate");
    let rate_text = if cash { money(rate, &currency) } else { format!("{rate}") };
    // La moneda, con el indicador que se desliza como en el resto de pestañas.
    let cur_idx = CURRENCY_CODES.iter().position(|c| *c == currency).unwrap_or(CURRENCY_CODES.len());
    let cur_items: Vec<AnyElement> = CURRENCY_CODES
        .iter()
        .map(|code| {
            let code: &'static str = code;
            let on = currency == code;
            div()
                .id(ElementId::Name(format!("neg-cur-{code}").into()))
                .debug_selector(move || format!("neg-cur-{code}"))
                .h(px(32.0))
                .px(px(14.0))
                .flex()
                .items_center()
                .rounded_full()
                .text_color(if on { p.segment_fg } else { p.muted })
                .cursor_pointer()
                .when(!on, |d| d.hover(move |s| s.text_color(p.fg)))
                .child(currency_segment_content(code))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.neg_put(
                        |s| {
                            s.insert("currency".into(), Value::String(code.into()));
                        },
                        cx,
                    )
                }))
                .into_any_element()
        })
        .collect();
    let picker = div().flex().child(sliding_tabs(&app.tabs_reg, "neg-currency", cur_idx, TabsVariant::Track, cur_items, p));
    let money_card = card(
        "Moneda y plazos",
        "Lo que se propone al crear cada documento. Cada uno se puede cambiar después.",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(hero_label("Moneda principal", false, p))
                    .child(picker)
                    .child(hero_description("Las cifras de los listados y los documentos nuevos van en esta moneda (salvo que el cliente tenga otra).", p)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(stepper("neg-due", "Días para pagar", days(ng::num(s, "dueDays")), "dueDays", 1.0, 0.0, 365.0, p, cx))
                    .child(stepper("neg-quote", "Validez de una cotización", days(ng::num(s, "quoteDays")), "quoteDays", 1.0, 0.0, 365.0, p, cx))
                    .child(stepper("neg-rate", "Tarifa por hora", rate_text, "hourlyRate", 5.0, 0.0, 1_000_000.0, p, cx)),
            ),
        p,
    );
    let tax_rate = if s.contains_key("taxRate") { ng::num(s, "taxRate") } else { 16.0 };
    let auto_tax = s.get("autoTax").is_some_and(|v| v.as_bool().unwrap_or(false));
    let tax_card = card(
        "Impuesto",
        "El que se añade con un toque en la hoja y, si quieres, en cada factura y cotización nueva.",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(div().flex().flex_wrap().items_end().gap(px(24.0)).child(text_field(app, "taxLabel", p).w(px(144.0))).child(stepper("neg-tax", "Porcentaje", format!("{tax_rate}"), "taxRate", 1.0, 0.0, 100.0, p, cx)))
            .child(
                switch_field(
                    "neg-autotax",
                    "Añadirlo solo a las facturas y cotizaciones nuevas",
                    Some("Si no, lo añades tú desde «Total» en cada documento.".into()),
                    auto_tax,
                    SwitchSize::Md,
                    SwitchIcons::default(),
                    if app.last_toggled_switch == Some("neg-autotax") { app.switch_seq } else { 0 },
                    p,
                )
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.last_toggled_switch = Some("neg-autotax");
                    this.switch_seq += 1;
                    let on = this.biz.get("autoTax").is_some_and(|v| v.as_bool().unwrap_or(false));
                    this.neg_put(
                        |s| {
                            s.insert("autoTax".into(), Value::Bool(!on));
                        },
                        cx,
                    );
                })),
            ),
        p,
    );
    let texts = card(
        "Textos por defecto",
        "Van en cada documento nuevo. Para textos que eliges en cada caso, usa la Biblioteca.",
        None,
        div().flex().flex_col().gap(px(16.0)).child(area_field(app, "notes", None, p)).child(area_field(app, "terms", None, p)),
        p,
    );
    let year = &today_iso()[..4];
    let mut nums = div().flex().flex_col().gap(px(8.0));
    let kinds = [("invoice", "Factura"), ("quote", "Cotización"), ("proposal", "Propuesta"), ("receipt", "Recibo")];
    for pair in kinds.chunks(2) {
        let mut row = div().flex().gap(px(8.0));
        for &(t, word) in pair {
            row = row.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .px(px(12.0))
                    .py(px(10.0))
                    .child(div().text_xs().text_color(p.muted).child(word))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(ng::next_number(t, year, app.snapshot.docs.iter().map(|d| d.number.as_str())))),
            );
        }
        nums = nums.child(row);
    }
    // Lo que hacen estos ajustes con un trabajo de hoy.
    const HOURS: f64 = 10.0;
    let ex = ng::billing_example(s, HOURS, &today_iso());
    let amount = |v: f64| if cash { money(v, &currency) } else { format!("{v:.2} {currency}").replace('.', ",") };
    let line = |label: String, value: String, strong: bool| {
        div().flex().items_center().justify_between().gap(px(12.0)).py(px(5.0)).text_sm().child(div().text_color(p.muted).child(label)).child(div().flex_none().font_weight(if strong { FontWeight::BOLD } else { FontWeight::MEDIUM }).text_color(p.fg).child(value))
    };
    let tax_name = { let t = ng::text(s, "taxLabel"); if t.is_empty() { "Impuesto".to_string() } else { t } };
    let example = card(
        "Cómo quedaría hoy",
        "Un trabajo de 10 horas con estos ajustes.",
        None,
        if rate > 0.0 {
            div()
                .flex()
                .flex_col()
                .child(line(format!("{HOURS:.0} h a {}", amount(rate)), amount(ex.subtotal), false))
                .child(line(if auto_tax { format!("{tax_name} {tax_rate} %") } else { format!("{tax_name} (lo añades tú)") }, if auto_tax { amount(ex.tax) } else { "—".into() }, false))
                .child(div().my(px(4.0)).child(separator_h(p)))
                .child(line("Total".into(), amount(ex.total), true))
                .child(line("La factura vence".into(), schwarck_core::models::date_text_es(&ex.due), false))
                .child(line("La cotización vale hasta".into(), schwarck_core::models::date_text_es(&ex.valid_until), false))
        } else {
            div().text_sm().text_color(p.muted).child("Pon tu tarifa por hora y verás aquí el total, cuándo vence la factura y hasta cuándo vale la cotización.")
        },
        p,
    );
    let numbering = card("Numeración", "Los próximos números, por tipo y por año. Se asignan al emitir.", None, nums, p);
    with_side(div().flex().flex_col().gap(px(16.0)).child(money_card).child(tax_card).child(texts), div().flex().flex_col().gap(px(16.0)).child(example).child(numbering).child(preview(app, p))).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_grande_se_reduce_y_va_en_png() {
        let dir = std::env::temp_dir().join(format!("neg-logo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.png");
        image::RgbaImage::from_pixel(900, 450, image::Rgba([0, 184, 212, 255])).save(&path).unwrap();
        let url = read_logo(&path).unwrap();
        let (mime, bytes) = ng::parse_data_url(&url).unwrap();
        assert_eq!(mime, "image/png");
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (360, 180));
        let svg = dir.join("logo.svg");
        std::fs::write(&svg, "<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
        assert!(read_logo(&svg).unwrap().starts_with("data:image/svg+xml;base64,"));
        assert!(read_logo(&dir.join("logo.txt")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
