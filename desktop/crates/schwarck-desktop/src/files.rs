//! Archivos en Supabase Storage desde el escritorio (`schwarck_core::storage`).
//!
//! Elegir del disco ([`SchwarckApp::pick_and_stage`]) guarda una copia en la carpeta `media` de la
//! app, apunta el archivo en `crm_files` y lo deja en cola; enseguida se intenta subir
//! ([`SchwarckApp::flush_files`]) y, si no hay conexión o sesión, sube en la siguiente
//! sincronización. La fila que lo usa guarda la referencia (`{ id, bucket, path, type, name, size }`
//! o `storage://bucket/ruta` en los campos de texto). Abrir un archivo usa la copia local si está
//! en este equipo y, si no, un enlace firmado de una hora.

use crate::SchwarckApp;
use gpui::{Context, Window};
use schwarck_core::DEFAULT_SUPABASE_KEY;
use schwarck_core::db::LocalDb;
use schwarck_core::storage::{self as st, FileRef, NewFile};
use schwarck_core::sync::SupabaseClient;
use schwarck_core::CoreError;
use schwarck_ui::Tone;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Metadatos visuales cacheados para una portada a tamaño completo con pie desenfocado.
#[derive(Clone)]
pub struct PosterCover {
    /// Proporción natural `ancho / alto` de la imagen (acotada para que encaje en la cuadrícula).
    pub aspect: f32,
    /// Recorte inferior con desenfoque gaussiano real para el pie translúcido (`Card isFooterBlurred`).
    pub footer_blur: Arc<gpui::Image>,
}

/// Lee una sola vez las dimensiones reales de la imagen y prepara una versión desenfocada del tercio
/// inferior para el efecto glass blur sobre portadas muy luminosas.
pub fn poster_cover_of(path: &Path) -> Option<PosterCover> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<PosterCover>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(path)
    {
        return hit.clone();
    }
    let computed = build_poster_cover(path);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(path.to_path_buf(), computed.clone());
    }
    computed
}

fn build_poster_cover(path: &Path) -> Option<PosterCover> {
    let img = image::open(path).ok()?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let aspect = (w as f32 / h as f32).clamp(0.56, 1.35);
    let crop_y = (h as f32 * 0.56).floor() as u32;
    let crop_h = h.saturating_sub(crop_y).max(1);
    let strip = img.crop_imm(0, crop_y, w, crop_h);
    let small_w = 160u32.min(w).max(32);
    let small_h = ((small_w as f32 * crop_h as f32 / w as f32).round() as u32).clamp(24, 160);
    let resized = strip.resize_exact(small_w, small_h, image::imageops::FilterType::Triangle).to_rgba8();
    let blurred = image::imageops::fast_blur(&resized, 14.0);
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(blurred)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(PosterCover {
        aspect,
        footer_blur: Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png)),
    })
}

pub const NO_SESSION: &str = "Inicia sesión con tu cuenta del estudio para usar Supabase.";

/// Qué se sube y a qué fila pertenece.
#[derive(Clone, Debug)]
pub struct UploadSpec {
    pub kind: &'static str,
    pub bucket: &'static str,
    pub owner_table: Option<&'static str>,
    pub owner_id: Option<String>,
    /// Solo imágenes (logos, fotos).
    pub images_only: bool,
}

impl UploadSpec {
    pub fn new(kind: &'static str) -> Self {
        Self { kind, bucket: st::BUCKET_FILES, owner_table: None, owner_id: None, images_only: false }
    }

    pub fn owner(mut self, table: &'static str, id: impl Into<String>) -> Self {
        let id = id.into();
        self.owner_table = Some(table);
        self.owner_id = (!id.is_empty()).then_some(id);
        self
    }

    pub fn images(mut self) -> Self {
        self.images_only = true;
        self
    }
}

/// El error en palabras para el aviso.
pub fn friendly(e: &CoreError) -> String {
    match e {
        CoreError::Http(_) => "Sin conexión con Supabase: queda guardado en este equipo y se sube al volver.".into(),
        CoreError::Api { status: 413, .. } => "El archivo pasa del límite de 50 MB.".into(),
        CoreError::Api { status: 415, .. } => "Supabase no acepta ese tipo de archivo.".into(),
        CoreError::Api { status: 401 | 403, .. } => "Tu cuenta no tiene permiso para los archivos del estudio.".into(),
        CoreError::Api { message, .. } if message.to_ascii_lowercase().contains("row-level security") => {
            "Tu cuenta no tiene permiso para los archivos del estudio.".into()
        }
        other => other.to_string(),
    }
}

/// Corre `job` con un cliente de Supabase con la sesión puesta; si caducó, la renueva una vez.
pub async fn with_session<T, F, Fut>(db: LocalDb, job: F) -> Result<T, String>
where
    F: Fn(SupabaseClient, LocalDb) -> Fut,
    Fut: Future<Output = schwarck_core::Result<T>>,
{
    let sess = match db.load_auth_session() {
        Ok(Some(s)) if !s.access_token.is_empty() => s,
        _ => return Err(NO_SESSION.into()),
    };
    let mut client = SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
    client.set_access_token(Some(sess.access_token.clone()));
    match job(client.clone(), db.clone()).await {
        Ok(v) => Ok(v),
        Err(e) if schwarck_core::sync::session_expired(&e) && !sess.refresh_token.is_empty() => {
            client.renew_saved_session(&db).await.map_err(|_| NO_SESSION.to_string())?;
            job(client, db).await.map_err(|e| friendly(&e))
        }
        Err(e) => Err(friendly(&e)),
    }
}

/// Lee un archivo elegido: su nombre y sus bytes.
pub(crate) fn read_picked(path: &PathBuf) -> Result<(String, Vec<u8>), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "archivo".into());
    let meta = std::fs::metadata(path).map_err(|_| "No se pudo leer ese archivo.".to_string())?;
    if meta.len() > st::MAX_BYTES {
        return Err("El archivo pasa de 50 MB.".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "No se pudo leer ese archivo.".to_string())?;
    Ok((name, bytes))
}

impl SchwarckApp {
    /// Corre `job` contra Supabase fuera del hilo de la interfaz y entrega el resultado en `done`.
    pub fn spawn_supabase<T, F, Fut>(&self, cx: &mut Context<Self>, job: F, done: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static)
    where
        T: Send + 'static,
        F: Fn(SupabaseClient, LocalDb) -> Fut + Send + 'static,
        Fut: Future<Output = schwarck_core::Result<T>>,
    {
        let db = self.db.clone();
        let task = cx.background_executor().spawn(async move {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            rt.block_on(with_session(db, job))
        });
        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| done(this, res, cx));
        })
        .detach();
    }

    /// Copia en Supabase (bucket `negocio-exports`) de un PDF o CSV que se acaba de guardar en el equipo.
    /// El PDF de un documento reemplaza al anterior del mismo documento.
    pub fn keep_export(&mut self, kind: &'static str, local: &std::path::Path, owner: Option<(&'static str, String)>, cx: &mut Context<Self>) -> Option<FileRef> {
        let bytes = std::fs::read(local).ok()?;
        let name = local.file_name().and_then(|n| n.to_str()).unwrap_or("export").to_string();
        let mut spec = UploadSpec::new(kind);
        spec.bucket = st::BUCKET_EXPORTS;
        if let Some((table, id)) = owner {
            if kind == "doc_pdf" {
                for old in st::files_of(&self.db, table, &id, kind) {
                    let _ = st::forget_file(&self.db, &st::media_dir(), &old);
                }
            }
            spec = spec.owner(table, id);
        }
        self.stage_bytes(&spec, &name, bytes, None, cx)
    }

    /// Guarda en la cola un archivo ya en memoria (un PDF, un CSV, una copia) y lo sube enseguida.
    pub fn stage_bytes(&mut self, spec: &UploadSpec, name: &str, bytes: Vec<u8>, path: Option<String>, cx: &mut Context<Self>) -> Option<FileRef> {
        let f = NewFile {
            kind: spec.kind.into(),
            bucket: spec.bucket.into(),
            name: name.into(),
            bytes,
            owner_table: spec.owner_table.map(str::to_string),
            owner_id: spec.owner_id.clone(),
            // El espacio elegido al subirlo, para que Negocio › Archivos lo filtre como lo demás.
            space_id: self.current_space().map(|sp| sp.id.clone()),
            path,
            ..Default::default()
        };
        match st::stage_file(&self.db, &st::media_dir(), f) {
            Ok(r) => {
                self.flush_files(false, cx);
                Some(r)
            }
            Err(e) => {
                self.push_toast(e.to_string(), Tone::Danger, cx);
                None
            }
        }
    }

    /// Elige un archivo del equipo, lo pone en cola para Supabase y entrega su referencia a `then`.
    pub fn pick_and_stage(
        &mut self,
        spec: UploadSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, FileRef, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = cx.background_executor().spawn(async move { read_picked(&path) }).await;
            let _ = weak.update_in(cx, move |this, window, cx| {
                let (name, bytes) = match read {
                    Ok(v) => v,
                    Err(e) => return this.push_toast(e, Tone::Danger, cx),
                };
                if spec.images_only && !st::mime_for_name(&name).starts_with("image/") {
                    return this.push_toast("Elige una imagen (PNG, JPG, WebP o SVG).", Tone::Danger, cx);
                }
                if let Some(file) = this.stage_bytes(&spec, &name, bytes, None, cx) {
                    then(this, file, window, cx);
                }
            });
        })
        .detach();
    }

    /// Sube lo que está en cola. `loud`: avisa también si no hay nada que subir o falta la sesión.
    pub fn flush_files(&mut self, loud: bool, cx: &mut Context<Self>) {
        if self.files_flushing {
            return;
        }
        if !matches!(self.db.load_auth_session(), Ok(Some(ref s)) if !s.access_token.is_empty()) {
            if loud {
                self.push_toast("Guardado en este equipo. Se sube a Supabase cuando inicies sesión.", Tone::Accent, cx);
            }
            return;
        }
        self.files_flushing = true;
        self.spawn_supabase(cx, |c, db| async move { c.flush_media(&db).await }, move |this, res, cx| {
            this.files_flushing = false;
            match res {
                Ok(n) if n > 0 => this.push_toast(if n == 1 { "Archivo guardado en Supabase".to_string() } else { format!("{n} archivos guardados en Supabase") }, Tone::Success, cx),
                Ok(_) => {
                    if loud {
                        this.push_toast("No había archivos por subir", Tone::Default, cx);
                    }
                }
                Err(e) => this.push_toast(e, Tone::Warning, cx),
            }
            cx.notify();
        });
    }

    /// Abre un archivo: la copia de este equipo si está; si no, un enlace firmado.
    pub fn open_stored(&mut self, file: FileRef, cx: &mut Context<Self>) {
        let local = st::local_path(&st::media_dir(), &file);
        if local.exists() {
            cx.open_with_system(&local);
            return;
        }
        let (bucket, path) = (file.bucket.clone(), file.path.clone());
        self.spawn_supabase(
            cx,
            move |c, _db| {
                let (bucket, path) = (bucket.clone(), path.clone());
                async move { c.sign_object(&bucket, &path, st::SIGNED_URL_SECS).await }
            },
            |this, res, cx| match res {
                Ok(url) => cx.open_url(&url),
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }

    /// Abre lo que guarda un campo de texto: `storage://…` (de Supabase) o una dirección normal.
    pub fn open_stored_uri(&mut self, uri: &str, cx: &mut Context<Self>) {
        if let Some((bucket, path)) = st::parse_uri(uri) {
            let file = st::find_by_location(&self.db, bucket, path).unwrap_or_else(|| FileRef {
                id: String::new(),
                bucket: bucket.into(),
                path: path.into(),
                mime: st::mime_for_name(path).into(),
                ..Default::default()
            });
            self.open_stored(file, cx);
        } else if !uri.is_empty() {
            cx.open_url(uri);
        }
    }

    /// Copia al portapapeles un enlace utilizable: si es `storage://…`, genera un enlace firmado
    /// temporal de Supabase Storage; si ya es una dirección normal, la copia tal cual.
    pub fn copy_stored_uri(&mut self, uri: &str, what: &str, cx: &mut Context<Self>) {
        if uri.trim().is_empty() {
            self.push_toast(format!("No hay {} que copiar.", what.to_lowercase()), Tone::Warning, cx);
            return;
        }
        if let Some((bucket, path)) = st::parse_uri(uri) {
            let (bucket, path, label) = (bucket.to_string(), path.to_string(), what.to_string());
            self.spawn_supabase(
                cx,
                move |c, _| {
                    let (bucket, path) = (bucket.clone(), path.clone());
                    async move { c.sign_object(&bucket, &path, st::SIGNED_URL_SECS).await }
                },
                move |this, res, cx| match res {
                    Ok(url) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
                        this.push_toast(format!("{label} copiada (enlace válido 1 h)"), Tone::Success, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                },
            );
        } else {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(uri.to_string()));
            self.push_toast(format!("{what} copiada"), Tone::Success, cx);
        }
    }

    /// La copia local de un `storage://…` (para enseñar la imagen), si está en este equipo.
    ///
    /// Se pregunta en cada fotograma por cada foto a la vista: dónde está se recuerda, y solo se
    /// comprueba que el archivo siga ahí.
    pub fn local_copy_of(&self, uri: &str) -> Option<PathBuf> {
        if let Some(known) = self.media_paths.borrow().get(uri) {
            return known.exists().then(|| known.clone());
        }
        let (bucket, path) = st::parse_uri(uri)?;
        let file = st::find_by_location(&self.db, bucket, path).or_else(|| FileRef::from_uri(uri))?;
        let local = st::local_path(&st::media_dir(), &file);
        if !local.exists() {
            return None;
        }
        self.media_paths.borrow_mut().insert(uri.to_string(), local.clone());
        Some(local)
    }

    /// Baja a la carpeta `media` la copia de los `storage://…` que falten (subidos desde otro equipo
    /// o desde el teléfono), para poder enseñarlos y meterlos en el PDF. Sin sesión no hace nada; lo
    /// que no se pudo bajar se vuelve a intentar la próxima vez que se pida.
    pub fn fetch_local_copies(&mut self, uris: Vec<String>, cx: &mut Context<Self>) {
        let dir = st::media_dir();
        let mut want: Vec<FileRef> = Vec::new();
        for uri in uris {
            let Some((bucket, path)) = st::parse_uri(&uri) else { continue };
            let Some(file) = st::find_by_location(&self.db, bucket, path).or_else(|| FileRef::from_uri(&uri)) else { continue };
            if st::local_path(&dir, &file).exists() || self.files_fetching.contains(&file.id) || want.iter().any(|f| f.id == file.id) {
                continue;
            }
            want.push(file);
        }
        if want.is_empty() {
            return;
        }
        self.files_fetching.extend(want.iter().map(|f| f.id.clone()));
        let list = want.clone();
        self.spawn_supabase(
            cx,
            move |client, _db| {
                let (list, dir) = (list.clone(), dir.clone());
                async move {
                    let mut got = 0;
                    let mut first_err = None;
                    for f in &list {
                        match client.download_object(&f.bucket, &f.path).await {
                            Ok(bytes) => {
                                let _ = std::fs::create_dir_all(&dir);
                                if std::fs::write(st::local_path(&dir, f), bytes).is_ok() {
                                    got += 1;
                                }
                            }
                            Err(e) => {
                                first_err.get_or_insert(e);
                            }
                        }
                    }
                    // Si no bajó ninguno, que se vea el error (y, si la sesión caducó, se renueve).
                    match first_err {
                        Some(e) if got == 0 => Err(e),
                        _ => Ok(got),
                    }
                }
            },
            move |this, r, cx| {
                for f in &want {
                    this.files_fetching.remove(&f.id);
                }
                if matches!(r, Ok(n) if n > 0) {
                    cx.notify();
                }
            },
        );
    }

    /// Cuántos archivos esperan subir (para la isla y la pantalla de copias).
    pub fn files_waiting(&self) -> usize {
        self.db.pending_media().map(|v| v.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_sessions_are_told_apart_from_other_errors() {
        assert!(schwarck_core::sync::session_expired(&CoreError::Api { status: 400, message: "jwt expired".into() }));
        assert!(schwarck_core::sync::session_expired(&CoreError::Api { status: 401, message: String::new() }));
        assert!(!schwarck_core::sync::session_expired(&CoreError::Api { status: 413, message: "Payload too large".into() }));
        assert_eq!(friendly(&CoreError::Api { status: 413, message: String::new() }), "El archivo pasa del límite de 50 MB.");
        assert!(friendly(&CoreError::Api { status: 400, message: "new row violates row-level security policy".into() }).contains("permiso"));
    }

    #[test]
    fn specs_carry_their_owner() {
        let s = UploadSpec::new("receipt").owner("crm_expenses", "ex_1");
        assert_eq!(s.bucket, st::BUCKET_FILES);
        assert_eq!(s.owner_id.as_deref(), Some("ex_1"));
        assert!(UploadSpec::new("logo").owner("crm_brands", "").owner_id.is_none());
        assert!(UploadSpec::new("logo").images().images_only);
    }
}
