//! `schwarck-core` — Motor Offline-First compartido para Schwarck Desktop (Windows nativo).
//!
//! Contiene:
//! - `finance`: cálculos canónicos de documentos, tasas y estados (paridad 0.00 con TypeScript).
//! - `db`: persistencia SQLite en modo WAL (`sync_meta`, `crm_rows`, `portal_cache`, `outbox`, `media_outbox`).
//! - `sync`: cliente Supabase Auth + RPCs delta (`crm_sync_pull`, `crm_sync_push`, `crm_issue_doc_number`).
//! - `storage`: archivos en Supabase Storage (buckets privados + `crm_files`), con cola sin conexión.

pub mod api_keys;
pub mod autosync;
pub mod backup;
pub mod chat;
pub mod campaigns;
pub mod catalog;
pub mod db;
pub mod editor;
pub mod inicio;
pub mod share;
pub mod spaces;
pub mod storage;
pub mod finance;
pub mod health;
pub mod marketing;
pub mod markup;
pub mod models;
pub mod negocio;
pub mod notifications;
pub mod dinero;
pub mod pages;
pub mod pages_io;
pub mod portal;
pub mod portal_data;
pub mod portal_data_io;
pub mod portal_io;
pub mod sync;
pub mod work;

use std::path::PathBuf;
use thiserror::Error;

/// URL pública del proyecto Supabase unificado de Schwarck (`zblcnysojrogwbflived`).
pub const DEFAULT_SUPABASE_URL: &str = "https://zblcnysojrogwbflived.supabase.co";
/// Clave pública publishable (anon) de Supabase para clientes nativos.
pub const DEFAULT_SUPABASE_KEY: &str = "sb_publishable_hxX91IjQd5CsKYN4rkf31w_QICMqcC0";

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Auth / API error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Carpeta de descargas del usuario, donde la web deja sus CSV (`a.download`); si no hay, la temporal.
pub fn downloads_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|u| u.download_dir().map(|d| d.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir)
}

/// Devuelve la ruta estándar del archivo SQLite en `%LOCALAPPDATA%\Schwarck\Desktop\schwarck_v2.db`.
///
/// `SCHWARCK_DB_PATH` abre otra base (pruebas y retratos). Las carpetas de copias y de archivos
/// cuelgan de esta ruta, así que van con ella: si no, las pruebas escribían en las de verdad.
pub fn default_db_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("SCHWARCK_DB_PATH") {
        return Ok(PathBuf::from(path));
    }
    let dirs = directories::ProjectDirs::from("dev", "Schwarck", "SchwarckDesktop")
        .ok_or_else(|| CoreError::Other("No se pudo resolver el directorio de datos local".into()))?;
    let data_dir = dirs.data_local_dir();
    std::fs::create_dir_all(data_dir)?;
    Ok(data_dir.join("schwarck_v2.db"))
}
