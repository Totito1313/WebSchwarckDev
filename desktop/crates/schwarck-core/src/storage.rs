//! Archivos de Negocio en Supabase Storage (`supabase/migrations/20261211130000_crm_files_storage.sql`).
//!
//! Tres buckets privados (archivos, exportables y copias) y un índice, `crm_files`. La fila que usa
//! un archivo (un gasto, una marca, un documento) guarda su referencia [`FileRef`]
//! (`{ id, bucket, path, type, name, size }`), nunca un enlace firmado: los enlaces caducan y se
//! piden al abrirlo ([`SupabaseClient::sign_object`]). La web y la app del teléfono leen igual.
//!
//! Sin conexión no se pierde nada: [`stage_file`] copia el archivo a la carpeta `media` junto a la
//! base, apunta su fila de `crm_files` en la base local y lo deja en `media_outbox`. La siguiente
//! sincronización ([`SupabaseClient::flush_media`]) lo sube y registra su fila en el servidor.

use crate::db::LocalDb;
use crate::sync::{SupabaseClient, rest_value};
use crate::{CoreError, Result};
use chrono::{Datelike, NaiveDate, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const BUCKET_FILES: &str = "negocio";
pub const BUCKET_EXPORTS: &str = "negocio-exports";
pub const BUCKET_BACKUPS: &str = "negocio-backups";
pub const FILES_TABLE: &str = "crm_files";
/// Cursor del pull de `crm_files` (no va en `crm_sync_pull`).
pub const FILES_CURSOR_META_KEY: &str = "files:cursor:v1";
/// El límite de los tres buckets (50 MB).
pub const MAX_BYTES: u64 = 52_428_800;

/// Cuánto vale un enlace firmado para abrir un archivo (una hora).
pub const SIGNED_URL_SECS: u32 = 3600;

/// La referencia que guarda la fila dueña del archivo. `type` y `size` como en la web (`uploadFile`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FileRef {
    pub id: String,
    pub bucket: String,
    pub path: String,
    #[serde(rename = "type", default)]
    pub mime: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: u64,
}

impl FileRef {
    /// La referencia de una fila (`receipt`, `logo`, `pdf`…). Las del panel viejo (solo `id`, en el
    /// almacén del Worker) no traen bucket ni ruta y no cuentan.
    pub fn from_value(v: &Value) -> Option<Self> {
        let r: FileRef = serde_json::from_value(v.clone()).ok()?;
        (!r.id.is_empty() && !r.bucket.is_empty() && !r.path.is_empty()).then_some(r)
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }

    pub fn is_pdf(&self) -> bool {
        self.mime == "application/pdf"
    }

    /// Para los campos que guardan un texto (la foto de un servicio, el logo de una marca, una
    /// imagen de página): `storage://{bucket}/{path}`. Se firma al mostrarlo, como la referencia.
    pub fn uri(&self) -> String {
        format!("{STORAGE_SCHEME}{}/{}", self.bucket, self.path)
    }

    /// Reconstruye una referencia mínima desde un `storage://{bucket}/{path}` aunque la fila de
    /// `crm_files` aún no haya sincronizado en este equipo. Usa el stem del archivo como `id`
    /// cuando coincide con el esquema de `crm_files` (`{carpeta}/{año}/{mes}/{id}.{ext}`), o un
    /// hash estable de `bucket/path`, para que la copia local (`local_path`) sea determinista.
    pub fn from_uri(uri: &str) -> Option<Self> {
        let (bucket, path) = parse_uri(uri)?;
        let file_name = path.rsplit('/').next().unwrap_or(path);
        let stem = file_name.rsplit_once('.').map(|(s, _)| s).unwrap_or(file_name);
        let clean_stem: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
        let id = if clean_stem.len() >= 8 {
            clean_stem
        } else {
            let h = sha256_hex(format!("{bucket}/{path}").as_bytes());
            format!("uri_{}", &h[..16])
        };
        Some(Self {
            id,
            bucket: bucket.to_string(),
            path: path.to_string(),
            mime: mime_for_name(path).to_string(),
            name: file_name.to_string(),
            size: 0,
        })
    }
}

pub const STORAGE_SCHEME: &str = "storage://";

/// `(bucket, path)` de un `storage://…`.
pub fn parse_uri(s: &str) -> Option<(&str, &str)> {
    let rest = s.strip_prefix(STORAGE_SCHEME)?;
    let (bucket, path) = rest.split_once('/')?;
    (!bucket.is_empty() && !path.is_empty()).then_some((bucket, path))
}

/// El archivo conocido que vive en `bucket/path` (para encontrar su copia local o su id).
pub fn find_by_location(db: &LocalDb, bucket: &str, path: &str) -> Option<FileRef> {
    db.list_files().ok()?.into_iter().find(|r| r.get("bucket").and_then(Value::as_str) == Some(bucket) && r.get("path").and_then(Value::as_str) == Some(path)).map(|r| row_ref(&r))
}

/// Los archivos vivos de una fila (`crm_docs` + id) de un tipo, el más nuevo primero.
pub fn files_of(db: &LocalDb, owner_table: &str, owner_id: &str, kind: &str) -> Vec<FileRef> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut rows: Vec<Value> = db
        .list_files()
        .unwrap_or_default()
        .into_iter()
        .filter(|r| s(r, "owner_table") == owner_table && s(r, "owner_id") == owner_id && s(r, "kind") == kind)
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(s(r, "created_at")));
    rows.iter().map(row_ref).collect()
}

/// La referencia de una fila de `crm_files`.
pub fn row_ref(r: &Value) -> FileRef {
    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    FileRef { id: s("id"), bucket: s("bucket"), path: s("path"), mime: s("mime"), name: s("name"), size: r.get("size_bytes").and_then(Value::as_u64).unwrap_or(0) }
}

/// Un archivo nuevo para Storage.
#[derive(Debug, Clone, Default)]
pub struct NewFile {
    /// `receipt`, `photo`, `logo`, `brand_asset`, `page_asset`, `portal_asset`, `attachment`,
    /// `doc_pdf`, `export`, `backup` u `other` (la lista de la migración).
    pub kind: String,
    pub bucket: String,
    pub name: String,
    /// Vacío: se deduce del nombre.
    pub mime: String,
    pub bytes: Vec<u8>,
    /// La fila que lo usa (`crm_expenses`, `crm_brands`…), para listarlo con ella.
    pub owner_table: Option<String>,
    pub owner_id: Option<String>,
    pub space_id: Option<String>,
    pub meta: Map<String, Value>,
    /// Ruta fija (las copias y los PDF de un documento); vacía: `{carpeta}/{año}/{mes}/{id}.{ext}`.
    pub path: Option<String>,
}

/// Los tipos que aceptan los buckets, por extensión.
pub fn mime_for_name(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "zip" => "application/zip",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "gz" => "application/gzip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

/// La extensión con la que se guarda un tipo.
pub fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/avif" => "avif",
        "image/heic" => "heic",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "audio/mpeg" => "mp3",
        "audio/mp4" => "m4a",
        "audio/ogg" => "ogg",
        "audio/wav" => "wav",
        "font/ttf" => "ttf",
        "font/otf" => "otf",
        "font/woff" => "woff",
        "font/woff2" => "woff2",
        "application/zip" => "zip",
        "text/plain" => "txt",
        "text/csv" => "csv",
        "application/json" => "json",
        "application/gzip" => "gz",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        _ => "bin",
    }
}

/// Si el bucket acepta ese tipo (la misma lista que la migración).
pub fn bucket_accepts(bucket: &str, mime: &str) -> bool {
    match bucket {
        BUCKET_FILES => !matches!(mime, "application/json" | "application/gzip" | "application/octet-stream"),
        BUCKET_EXPORTS => matches!(
            mime,
            "application/pdf" | "text/csv" | "application/json" | "application/zip" | "image/png" | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        ),
        BUCKET_BACKUPS => matches!(mime, "application/json" | "application/gzip" | "application/zip" | "application/octet-stream"),
        _ => false,
    }
}

/// Un trozo de ruta seguro: minúsculas, letras, cifras y guiones (sin tildes ni espacios).
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    out.chars().take(60).collect::<String>().trim_end_matches('-').to_string()
}

/// La carpeta de cada tipo dentro de su bucket.
fn folder_of(kind: &str) -> &'static str {
    match kind {
        "receipt" => "receipts",
        "photo" => "photos",
        "logo" => "logos",
        "brand_asset" => "brand",
        "page_asset" => "pages",
        "portal_asset" => "portal",
        "attachment" => "attachments",
        "doc_pdf" => "docs",
        "export" => "exports",
        "backup" => "backups",
        _ => "other",
    }
}

/// `{carpeta}/{año}/{mes}/{id}.{ext}`.
pub fn object_path(kind: &str, id: &str, ext: &str, date: NaiveDate) -> String {
    format!("{}/{:04}/{:02}/{id}.{ext}", folder_of(kind), date.year(), date.month())
}

/// El PDF de un documento: `docs/{docId}/{id}.pdf` (todos sus PDF juntos).
pub fn doc_pdf_path(doc_id: &str, id: &str) -> String {
    format!("docs/{}/{id}.pdf", slug(doc_id).replace('-', "_"))
}

/// Un exportable: `exports/{año}/{mes}/{id}-{nombre}.{ext}`.
pub fn export_path(id: &str, name: &str, date: NaiveDate) -> String {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "bin"));
    let stem = slug(stem);
    let stem = if stem.is_empty() { "export".to_string() } else { stem };
    format!("exports/{:04}/{:02}/{id}-{stem}.{}", date.year(), date.month(), ext.to_ascii_lowercase())
}

/// Una copia: `backups/{año}/{mes}/{id}.json`.
pub fn backup_object_path(id: &str, date: NaiveDate) -> String {
    format!("backups/{:04}/{:02}/{}.json", date.year(), date.month(), slug(id))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// La carpeta de los archivos locales (copias de lo que se sube), junto a la base.
pub fn media_dir() -> PathBuf {
    crate::default_db_path().ok().and_then(|p| p.parent().map(|d| d.join("media"))).unwrap_or_else(|| std::env::temp_dir().join("schwarck_media"))
}

/// Dónde vive la copia local de un archivo (exista o no).
pub fn local_path(dir: &Path, file: &FileRef) -> PathBuf {
    let ext = file.path.rsplit_once('.').map(|(_, e)| e).unwrap_or("bin");
    dir.join(format!("{}.{ext}", file.id))
}

/// La fila de `crm_files` de un archivo nuevo.
fn file_row(f: &NewFile, r: &FileRef, sha: &str) -> Value {
    json!({
        "id": r.id,
        "bucket": r.bucket,
        "path": r.path,
        "name": r.name,
        "mime": r.mime,
        "size_bytes": r.size,
        "sha256": sha,
        "kind": if f.kind.is_empty() { "other" } else { f.kind.as_str() },
        "owner_table": f.owner_table,
        "owner_id": f.owner_id,
        "space_id": f.space_id,
        "meta": Value::Object(f.meta.clone()),
    })
}

/// Comprueba un archivo nuevo y le da id, tipo y ruta.
pub fn prepare(f: &NewFile, today: NaiveDate) -> Result<(FileRef, String)> {
    if f.bytes.is_empty() {
        return Err(CoreError::Other("El archivo está vacío.".into()));
    }
    if f.bytes.len() as u64 > MAX_BYTES {
        return Err(CoreError::Other("El archivo pasa de 50 MB.".into()));
    }
    let mime = if f.mime.is_empty() { mime_for_name(&f.name).to_string() } else { f.mime.clone() };
    let bucket = if f.bucket.is_empty() { BUCKET_FILES.to_string() } else { f.bucket.clone() };
    if !bucket_accepts(&bucket, &mime) {
        return Err(CoreError::Other("Ese tipo de archivo no se puede guardar aquí.".into()));
    }
    let id = crate::models::gen_crm_id("fl");
    let path = match &f.path {
        Some(p) if !p.is_empty() => p.clone(),
        _ => match (f.kind.as_str(), f.owner_id.as_deref()) {
            ("doc_pdf", Some(doc)) if !doc.is_empty() => doc_pdf_path(doc, &id),
            ("export", _) => export_path(&id, &f.name, today),
            ("backup", _) => backup_object_path(&id, today),
            _ => object_path(&f.kind, &id, ext_for_mime(&mime), today),
        },
    };
    let name = if f.name.trim().is_empty() { path.rsplit('/').next().unwrap_or("archivo").to_string() } else { f.name.trim().to_string() };
    let file = FileRef { id, bucket, path, mime, name, size: f.bytes.len() as u64 };
    Ok((file, sha256_hex(&f.bytes)))
}

/// Guarda el archivo en local y lo deja en la cola de subida. Devuelve la referencia para la fila.
pub fn stage_file(db: &LocalDb, dir: &Path, f: NewFile) -> Result<FileRef> {
    let (file, sha) = prepare(&f, Utc::now().date_naive())?;
    std::fs::create_dir_all(dir)?;
    let local = local_path(dir, &file);
    std::fs::write(&local, &f.bytes)?;
    let mut row = file_row(&f, &file, &sha);
    row["created_at"] = Value::String(Utc::now().to_rfc3339());
    db.apply_remote_crm_row(FILES_TABLE, &file.id, &row, "", None)?;
    db.queue_media(&file, &local, "pending")?;
    Ok(file)
}

/// Quita un archivo: deja de verse en local y se borra del servidor en la siguiente sincronización.
pub fn forget_file(db: &LocalDb, dir: &Path, file: &FileRef) -> Result<()> {
    let now = Utc::now().to_rfc3339();
    let row = db.get_crm_row(FILES_TABLE, &file.id)?.unwrap_or_else(|| json!({ "id": file.id, "bucket": file.bucket, "path": file.path }));
    db.apply_remote_crm_row(FILES_TABLE, &file.id, &row, "", Some(&now))?;
    // Si aún no había subido, basta con no subirlo.
    let never_uploaded = db.cancel_pending_media(&file.id)?;
    let _ = std::fs::remove_file(local_path(dir, file));
    if !never_uploaded {
        db.queue_media(file, Path::new(""), "delete")?;
    }
    Ok(())
}

/// Un archivo de la cola.
#[derive(Debug, Clone)]
pub struct MediaItem {
    pub id: String,
    pub file_id: String,
    pub bucket: String,
    pub path: String,
    pub local: String,
    pub mime: String,
    pub status: String,
}

impl LocalDb {
    /// Apunta una subida (`pending`) o un borrado (`delete`) en `media_outbox`.
    pub fn queue_media(&self, file: &FileRef, local: &Path, status: &str) -> Result<()> {
        let id = if status == "delete" { format!("del:{}", file.id) } else { file.id.clone() };
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        conn.execute(
            "INSERT INTO media_outbox (id, bucket, local_uri, storage_path, mime, outbox_id, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET status = excluded.status, local_uri = excluded.local_uri",
            params![id, file.bucket, local.display().to_string(), file.path, file.mime, file.id, status, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    /// Lo que falta por subir o borrar, en orden.
    pub fn pending_media(&self) -> Result<Vec<MediaItem>> {
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, outbox_id, bucket, storage_path, local_uri, mime, status FROM media_outbox
             WHERE status IN ('pending', 'delete') ORDER BY created_at",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(MediaItem {
                id: r.get(0)?,
                file_id: r.get(1)?,
                bucket: r.get(2)?,
                path: r.get(3)?,
                local: r.get(4)?,
                mime: r.get(5)?,
                status: r.get(6)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn finish_media(&self, id: &str) -> Result<()> {
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        conn.execute("UPDATE media_outbox SET status = 'done' WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Quita una subida pendiente; `true` si estaba (el archivo nunca llegó al servidor).
    pub fn cancel_pending_media(&self, file_id: &str) -> Result<bool> {
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        let n = conn.execute("DELETE FROM media_outbox WHERE id = ?1 AND status = 'pending'", params![file_id])?;
        Ok(n > 0)
    }

    /// Los archivos que se conocen (de este equipo o bajados del servidor), sin los borrados.
    pub fn list_files(&self) -> Result<Vec<Value>> {
        self.list_crm_rows(FILES_TABLE)
    }
}

impl SupabaseClient {
    fn storage_url(&self, rest: &str) -> String {
        format!("{}/storage/v1/{rest}", self.base_url)
    }

    /// Sube (o reemplaza con `upsert`) un objeto.
    pub async fn upload_object(&self, bucket: &str, path: &str, bytes: Vec<u8>, mime: &str, upsert: bool) -> Result<()> {
        let res = self
            .http
            .post(self.storage_url(&format!("object/{bucket}/{path}")))
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .header("content-type", mime)
            .header("x-upsert", if upsert { "true" } else { "false" })
            .header("cache-control", "max-age=3600")
            .body(bytes)
            .send()
            .await?;
        Self::rest_result(res).await.map(|_| ())
    }

    /// Baja un objeto con la sesión.
    pub async fn download_object(&self, bucket: &str, path: &str) -> Result<Vec<u8>> {
        let res = self
            .http
            .get(self.storage_url(&format!("object/authenticated/{bucket}/{path}")))
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .send()
            .await?;
        if res.status().as_u16() >= 400 {
            return Self::rest_result(res).await.map(|_| Vec::new());
        }
        Ok(res.bytes().await?.to_vec())
    }

    /// Un enlace firmado para abrir el objeto en el navegador (vale `secs` segundos).
    pub async fn sign_object(&self, bucket: &str, path: &str, secs: u32) -> Result<String> {
        let res = self
            .http
            .post(self.storage_url(&format!("object/sign/{bucket}/{path}")))
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .json(&json!({ "expiresIn": secs }))
            .send()
            .await?;
        let body = Self::rest_result(res).await?;
        let signed = body.get("signedURL").or_else(|| body.get("signedUrl")).and_then(Value::as_str).unwrap_or_default();
        if signed.is_empty() {
            return Err(CoreError::Other("Supabase no devolvió el enlace del archivo.".into()));
        }
        Ok(if signed.starts_with("http") { signed.to_string() } else { self.storage_url(signed.trim_start_matches('/')) })
    }

    /// Borra objetos de un bucket.
    pub async fn remove_objects(&self, bucket: &str, paths: &[String]) -> Result<()> {
        let res = self
            .http
            .delete(self.storage_url(&format!("object/{bucket}")))
            .header("apikey", &self.anon_key)
            .bearer_auth(self.bearer())
            .json(&json!({ "prefixes": paths }))
            .send()
            .await?;
        Self::rest_result(res).await.map(|_| ())
    }

    /// Sube lo pendiente de `media_outbox` y registra (o marca borrada) su fila en `crm_files`.
    /// Lo que falla se queda en la cola para la próxima vez; devuelve cuántos terminaron.
    pub async fn flush_media(&self, db: &LocalDb) -> Result<usize> {
        let mut done = 0;
        let mut first_err: Option<CoreError> = None;
        for item in db.pending_media()? {
            let res = if item.status == "delete" { self.flush_delete(db, &item).await } else { self.flush_upload(db, &item).await };
            match res {
                Ok(()) => {
                    db.finish_media(&item.id)?;
                    done += 1;
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
        match first_err {
            Some(e) if done == 0 => Err(e),
            _ => Ok(done),
        }
    }

    async fn flush_upload(&self, db: &LocalDb, item: &MediaItem) -> Result<()> {
        let bytes = std::fs::read(&item.local)?;
        self.upload_object(&item.bucket, &item.path, bytes, &item.mime, true).await?;
        let mut row = db.get_crm_row(FILES_TABLE, &item.file_id)?.unwrap_or_else(|| json!({ "id": item.file_id, "bucket": item.bucket, "path": item.path, "mime": item.mime }));
        if let Some(m) = row.as_object_mut() {
            for key in ["server_updated_at", "updated_at", "deleted_at", "created_by"] {
                m.remove(key);
            }
        }
        let saved = self.rest_insert(FILES_TABLE, &row, Some("id")).await?;
        if let Some(s) = saved.first() {
            let srv = s.get("server_updated_at").and_then(Value::as_str).unwrap_or_default();
            db.apply_remote_crm_row(FILES_TABLE, &item.file_id, s, srv, None)?;
        }
        Ok(())
    }

    async fn flush_delete(&self, db: &LocalDb, item: &MediaItem) -> Result<()> {
        self.remove_objects(&item.bucket, std::slice::from_ref(&item.path)).await?;
        let now = Utc::now().to_rfc3339();
        self.rest_update(FILES_TABLE, &format!("id=eq.{}", rest_value(&item.file_id)), &json!({ "deleted_at": now })).await?;
        let _ = db;
        Ok(())
    }

    /// Baja los cambios de `crm_files` desde la última vez (`server_updated_at > cursor`).
    pub async fn pull_files(&self, db: &LocalDb) -> Result<usize> {
        let mut cursor = db.get_meta(FILES_CURSOR_META_KEY)?.unwrap_or_default();
        let mut n = 0;
        for _ in 0..50 {
            let filter = if cursor.is_empty() { String::new() } else { format!("&server_updated_at=gt.{}", rest_value(&cursor)) };
            let rows = self.rest_select(FILES_TABLE, &format!("select=*&order=server_updated_at.asc,id.asc&limit=500{filter}")).await?;
            let got = rows.len();
            for row in &rows {
                let id = row.get("id").and_then(Value::as_str).unwrap_or_default();
                if id.is_empty() {
                    continue;
                }
                let srv = row.get("server_updated_at").and_then(Value::as_str).unwrap_or_default();
                let deleted = row.get("deleted_at").and_then(Value::as_str);
                db.apply_remote_crm_row(FILES_TABLE, id, row, srv, deleted)?;
                if srv > cursor.as_str() {
                    cursor = srv.to_string();
                }
                n += 1;
            }
            db.set_meta(FILES_CURSOR_META_KEY, &cursor)?;
            if got < 500 {
                break;
            }
        }
        Ok(n)
    }

    /// Sube ahora (si hay conexión) lo que se acaba de poner en cola.
    pub async fn upload_now(&self, db: &LocalDb, dir: &Path, f: NewFile) -> Result<FileRef> {
        let file = stage_file(db, dir, f)?;
        self.flush_media(db).await?;
        Ok(file)
    }

    /// Las copias guardadas en Supabase, de la más nueva a la más vieja.
    pub async fn list_remote_backups(&self) -> Result<Vec<Value>> {
        self.rest_select(FILES_TABLE, "select=*&kind=eq.backup&deleted_at=is.null&order=created_at.desc&limit=100").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()
    }

    #[test]
    fn paths_types_and_refs() {
        assert_eq!(object_path("receipt", "fl_1", "webp", day()), "receipts/2026/12/fl_1.webp");
        assert_eq!(doc_pdf_path("ng_abc", "fl_2"), "docs/ng_abc/fl_2.pdf");
        assert_eq!(export_path("fl_3", "Gastos de Diciembre.csv", day()), "exports/2026/12/fl_3-gastos-de-diciembre.csv");
        assert_eq!(slug("Logo Ñandú (final)"), "logo-nandu-final");
        assert_eq!(mime_for_name("Recibo.JPG"), "image/jpeg");
        assert_eq!(ext_for_mime("application/pdf"), "pdf");
        assert!(bucket_accepts(BUCKET_EXPORTS, "text/csv"));
        assert!(!bucket_accepts(BUCKET_FILES, "application/json"));
        assert!(bucket_accepts(BUCKET_BACKUPS, "application/json"));
        // Un recibo viejo del panel (solo `id`) no es una referencia de Storage.
        assert!(FileRef::from_value(&json!({ "id": "abc123", "type": "image/png" })).is_none());
        let r = FileRef { id: "fl_1".into(), bucket: BUCKET_FILES.into(), path: "receipts/2026/12/fl_1.png".into(), mime: "image/png".into(), name: "r.png".into(), size: 3 };
        assert_eq!(r.to_value()["type"], "image/png");
        assert_eq!(FileRef::from_value(&r.to_value()), Some(r.clone()));
        assert_eq!(r.uri(), "storage://negocio/receipts/2026/12/fl_1.png");
        assert_eq!(parse_uri(&r.uri()), Some(("negocio", "receipts/2026/12/fl_1.png")));
        assert_eq!(parse_uri("https://x/y.png"), None);
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn staging_queues_and_forgetting_cancels_an_unsent_upload() {
        let db = LocalDb::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("schwarck_media_test_{}", std::process::id()));
        let f = NewFile { kind: "receipt".into(), name: "Factura luz.pdf".into(), bytes: b"%PDF-1.4".to_vec(), owner_table: Some("crm_expenses".into()), owner_id: Some("ex_1".into()), ..Default::default() };
        let file = stage_file(&db, &dir, f).unwrap();
        assert_eq!(file.bucket, BUCKET_FILES);
        assert_eq!(file.mime, "application/pdf");
        assert!(file.path.starts_with("receipts/"));
        assert!(local_path(&dir, &file).exists());
        let queued = db.pending_media().unwrap();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].status, "pending");
        let rows = db.list_files().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["owner_id"], "ex_1");
        assert_eq!(rows[0]["kind"], "receipt");
        assert_eq!(find_by_location(&db, &file.bucket, &file.path).map(|f| f.id), Some(file.id.clone()));

        forget_file(&db, &dir, &file).unwrap();
        assert!(db.pending_media().unwrap().is_empty(), "nunca subió: no hay nada que borrar en el servidor");
        assert!(db.list_files().unwrap().is_empty());
        assert!(!local_path(&dir, &file).exists());

        // Un archivo vacío o de un tipo que el bucket no acepta no entra.
        assert!(stage_file(&db, &dir, NewFile { name: "x.png".into(), ..Default::default() }).is_err());
        assert!(stage_file(&db, &dir, NewFile { bucket: BUCKET_EXPORTS.into(), name: "x.mp4".into(), bytes: vec![1], ..Default::default() }).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
