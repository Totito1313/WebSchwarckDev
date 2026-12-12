//! Copias de seguridad de Negocio (`Copia.jsx` y `makeBackup`/`cleanBackup`/`restoreCrm` de
//! `worker/index.js`) sobre el almacén local.
//!
//! Una copia es todo lo de Negocio en el mismo formato que la web
//! (`{ version: 1, kind, at, data: { settings, customers, docs, … } }`), así un archivo descargado
//! en el panel web se restaura aquí y al revés. Las copias del escritorio se guardan en la carpeta
//! de datos de la app (`backups/`), cada una con sus metadatos al lado (`<id>.meta.json`) para
//! listarlas sin abrirlas: cuándo, de qué tipo, cuánto pesa, su huella y cuántos elementos tiene
//! cada lista. Las automáticas se hacen al abrir la app, una vez al día y solo si algo cambió, y se
//! guardan las últimas `keep` (14 si no se dice otra cosa, de 3 a 60); las hechas a mano y las de
//! antes de restaurar, hasta 20. Antes de restaurar se guarda siempre lo que había.
//!
//! Además, como `FolderCard`, una copia al día en una carpeta elegida (la de Google Drive,
//! OneDrive o Dropbox que se sincroniza sola), con las 30 últimas.

use crate::db::LocalDb;
use crate::models::{now_iso, today_iso};
use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// `COLS` de `negocio-core.js` con su tabla local.
pub const COLS: &[(&str, &str)] = &[
    ("customers", "crm_customers"),
    ("catalog", "crm_catalog"),
    ("paytemplates", "crm_paytemplates"),
    ("docs", "crm_docs"),
    ("projects", "crm_projects"),
    ("tasks", "crm_tasks"),
    ("time", "crm_time_entries"),
    ("expenses", "crm_expenses"),
    ("vendors", "crm_vendors"),
    ("categories", "crm_categories"),
    ("brands", "crm_brands"),
    ("posts", "crm_posts"),
    ("pages", "crm_pages"),
    ("leads", "crm_leads"),
    ("campaigns", "crm_campaigns"),
];

/// `WORDS`: [lista, singular, plural].
pub const WORDS: &[(&str, &str, &str)] = &[
    ("customers", "cliente", "clientes"),
    ("docs", "documento", "documentos"),
    ("catalog", "servicio", "servicios"),
    ("projects", "proyecto", "proyectos"),
    ("tasks", "tarea", "tareas"),
    ("time", "registro de horas", "registros de horas"),
    ("expenses", "gasto", "gastos"),
    ("pages", "página", "páginas"),
    ("leads", "lead", "leads"),
    ("posts", "publicación", "publicaciones"),
];

pub const BACKUP_KEEP: usize = 14;
pub const BACKUP_OTHERS: usize = 20;
pub const KEEP_FILES: usize = 30;
/// Clave en `sync_meta` de la carpeta sincronizada (es de este ordenador, no de la cuenta).
pub const FOLDER_META_KEY: &str = "negocio-copia-carpeta";

/// `KIND`: el nombre y el tono de cada tipo de copia.
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "auto" => "Automática",
        "manual" => "A mano",
        "restore" => "Antes de restaurar",
        _ => "Copia",
    }
}

/// `keepOf(settings)`: cuántas automáticas se guardan (de 3 a 60, 14 si no se dice).
pub fn keep_of(settings: &Map<String, Value>) -> usize {
    let n = settings.get("backup").and_then(|b| b.get("keep")).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0).round();
    if n <= 0.0 { BACKUP_KEEP } else { (n as usize).clamp(3, 60) }
}

/// `cfg.auto !== false`.
pub fn auto_on(settings: &Map<String, Value>) -> bool {
    settings.get("backup").and_then(|b| b.get("auto")) != Some(&Value::Bool(false))
}

/// «1 cliente», «2 clientes».
pub fn n(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// `sizeText`: «12 KB», «1,4 MB».
pub fn size_text(bytes: u64) -> String {
    if bytes > 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0).replace('.', ",")
    } else {
        format!("{} KB", ((bytes as f64 / 1000.0).round() as u64).max(1))
    }
}

/// Lo que se guarda de cada copia para listarla sin abrirla.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BackupMeta {
    pub id: String,
    pub at: String,
    pub kind: String,
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub counts: BTreeMap<String, usize>,
    /// De qué base es ([`db_id`]): la copia de otra no cuenta como la de hoy.
    #[serde(default)]
    pub db: String,
}

/// El nombre propio de una base, fijo desde la primera vez que se pide.
pub fn db_id(db: &LocalDb) -> String {
    const KEY: &str = "db:id";
    if let Ok(Some(id)) = db.get_meta(KEY)
        && !id.is_empty()
    {
        return id;
    }
    let id = crate::models::gen_crm_id("db");
    let _ = db.set_meta(KEY, &id);
    id
}

impl BackupMeta {
    pub fn count(&self, col: &str) -> usize {
        self.counts.get(col).copied().unwrap_or(0)
    }
}

/// La carpeta de las copias del escritorio, junto a la base de datos.
pub fn backups_dir() -> PathBuf {
    crate::default_db_path().ok().and_then(|p| p.parent().map(|d| d.join("backups"))).unwrap_or_else(|| std::env::temp_dir().join("schwarck_backups"))
}

/// Todo lo de Negocio, tal como lo restaura el servidor (`readCrm`).
pub fn crm_data(db: &LocalDb) -> Result<Map<String, Value>> {
    let mut data = Map::new();
    let mut settings = db.stored_settings()?;
    settings.remove("updatedAt");
    data.insert("settings".into(), Value::Object(settings));
    for (col, tbl) in COLS {
        data.insert((*col).into(), Value::Array(db.list_crm_rows(tbl)?));
    }
    Ok(data)
}

/// Cuántos elementos tiene cada lista.
pub fn counts_of(data: &Map<String, Value>) -> BTreeMap<String, usize> {
    COLS.iter().map(|(c, _)| ((*c).to_string(), data.get(*c).and_then(Value::as_array).map_or(0, Vec::len))).collect()
}

/// `backupJson()`: el archivo que se descarga.
pub fn export_text(db: &LocalDb, kind: &str) -> Result<String> {
    let data = crm_data(db)?;
    Ok(serde_json::to_string_pretty(&json!({ "version": 1, "kind": kind, "at": now_iso(), "data": data }))?)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `id` de una copia: su fecha sin dos puntos ni puntos (`2026-12-11T05-12-03-120Z`).
fn backup_id(at: &str) -> String {
    at.replace([':', '.'], "-")
}

/// Las copias guardadas, la más nueva primero.
pub fn list_backups(dir: &Path) -> Vec<BackupMeta> {
    let mut out: Vec<BackupMeta> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".meta.json"))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|t| serde_json::from_str::<BackupMeta>(&t).ok())
                .filter(|m| dir.join(format!("{}.json", m.id)).exists())
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

/// El archivo de una copia.
pub fn backup_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

/// Borra una copia (y sus metadatos).
pub fn delete_backup(dir: &Path, id: &str) -> Result<()> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err(CoreError::Other("Esa copia ya no existe.".into()));
    }
    let _ = std::fs::remove_file(dir.join(format!("{id}.meta.json")));
    std::fs::remove_file(backup_path(dir, id))?;
    Ok(())
}

/// `makeBackup(env, kind, { onlyIfChanged })`: guarda la copia y deja solo las que tocan.
pub fn make_backup(db: &LocalDb, dir: &Path, kind: &str, only_if_changed: bool) -> Result<Option<BackupMeta>> {
    std::fs::create_dir_all(dir)?;
    let data = crm_data(db)?;
    let keep = keep_of(data.get("settings").and_then(Value::as_object).unwrap_or(&Map::new()));
    let text = serde_json::to_string(&data)?;
    let hash = hex(&crate::share::sha256(text.as_bytes())[..16]);
    let list = list_backups(dir);
    if only_if_changed && list.first().is_some_and(|b| b.hash == hash) {
        return Ok(None);
    }
    let mut at = now_iso();
    let mut id = backup_id(&at);
    // Dos copias en el mismo instante (antes de restaurar y luego a mano) no se pisan.
    while backup_path(dir, &id).exists() {
        std::thread::sleep(std::time::Duration::from_millis(2));
        at = now_iso();
        id = backup_id(&at);
    }
    let body = format!("{{\"version\":1,\"kind\":\"{kind}\",\"at\":\"{at}\",\"data\":{text}}}");
    let meta = BackupMeta { id: id.clone(), at, kind: kind.to_string(), hash, bytes: text.len() as u64, counts: counts_of(&data), db: db_id(db) };
    std::fs::write(backup_path(dir, &id), body)?;
    std::fs::write(dir.join(format!("{id}.meta.json")), serde_json::to_string(&meta)?)?;
    // La misma copia va a Supabase (bucket `negocio-backups`) en la siguiente sincronía.
    let _ = stage_remote(db, dir, &meta);
    // Las automáticas más viejas que las últimas `keep` se van; las demás, a partir de 20.
    let all = list_backups(dir);
    let autos = all.iter().filter(|b| b.kind == "auto").skip(keep);
    let others = all.iter().filter(|b| b.kind != "auto").skip(BACKUP_OTHERS);
    for old in autos.chain(others) {
        let _ = delete_backup(dir, &old.id);
        forget_remote(db, dir, &old.id);
    }
    Ok(Some(meta))
}

/// Los archivos del escritorio (`media/`) junto a la carpeta de copias.
fn media_near(dir: &Path) -> PathBuf {
    dir.parent().map(|p| p.join("media")).unwrap_or_else(crate::storage::media_dir)
}

/// Pone una copia local en la cola de subida a `negocio-backups`, con sus cifras en `meta`
/// para listarla desde otro equipo o el teléfono sin abrirla.
pub fn stage_remote(db: &LocalDb, dir: &Path, meta: &BackupMeta) -> Result<crate::storage::FileRef> {
    use crate::storage as st;
    let bytes = std::fs::read(backup_path(dir, &meta.id))?;
    let mut m = Map::new();
    m.insert("backup".into(), serde_json::to_value(meta)?);
    let f = st::NewFile {
        kind: "backup".into(),
        bucket: st::BUCKET_BACKUPS.into(),
        name: format!("negocio-{}.json", meta.id.get(..10).unwrap_or(&meta.id)),
        mime: "application/json".into(),
        bytes,
        meta: m,
        ..Default::default()
    };
    st::stage_file(db, &media_near(dir), f)
}

/// Las copias que están en Supabase (de este equipo o de otro), la más nueva primero.
pub fn remote_backups(db: &LocalDb) -> Vec<(crate::storage::FileRef, BackupMeta)> {
    let mut out: Vec<(crate::storage::FileRef, BackupMeta)> = db
        .list_files()
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.get("kind").and_then(Value::as_str) == Some("backup"))
        .filter_map(|r| {
            let meta: BackupMeta = serde_json::from_value(r.get("meta")?.get("backup")?.clone()).ok()?;
            Some((crate::storage::row_ref(&r), meta))
        })
        .collect();
    out.sort_by(|a, b| b.1.at.cmp(&a.1.at));
    out
}

/// Quita de Supabase la copia `backup_id` (si estaba).
pub fn forget_remote(db: &LocalDb, dir: &Path, backup_id: &str) {
    for (file, meta) in remote_backups(db) {
        if meta.id == backup_id {
            let _ = crate::storage::forget_file(db, &media_near(dir), &file);
        }
    }
}

/// Guarda en la carpeta de copias una copia bajada de Supabase, para restaurarla como las demás.
pub fn save_downloaded(dir: &Path, meta: &BackupMeta, bytes: &[u8]) -> Result<()> {
    if meta.id.is_empty() || meta.id.contains(['/', '\\', '.']) {
        return Err(not_a_backup());
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| not_a_backup())?;
    clean_backup(&v)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(backup_path(dir, &meta.id), bytes)?;
    std::fs::write(dir.join(format!("{}.meta.json", meta.id)), serde_json::to_string(meta)?)?;
    Ok(())
}

/// La copia automática del día (el cron del Worker): si no se apagaron, si hoy no hay una y si
/// algo cambió desde la última.
pub fn scheduled_backup(db: &LocalDb, dir: &Path) -> Result<Option<BackupMeta>> {
    let settings = db.stored_settings()?;
    if !auto_on(&settings) {
        return Ok(None);
    }
    let today = today_iso();
    let local_day = |iso: &str| chrono::DateTime::parse_from_rfc3339(iso).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default();
    let own = db_id(db);
    if list_backups(dir).iter().any(|b| b.kind == "auto" && b.db == own && local_day(&b.at) == today) {
        return Ok(None);
    }
    make_backup(db, dir, "auto", true)
}

/// `cleanBackup(input)`: lo que llega para restaurar, limpio. Sin ninguna lista conocida, no es una
/// copia de Negocio.
pub fn clean_backup(input: &Value) -> Result<Map<String, Value>> {
    let src = match input.get("data") {
        Some(Value::Object(d)) => d,
        _ => input.as_object().ok_or_else(not_a_backup)?,
    };
    if !COLS.iter().any(|(c, _)| src.get(*c).is_some_and(Value::is_array)) {
        return Err(not_a_backup());
    }
    let mut out = Map::new();
    if let Some(Value::Object(s)) = src.get("settings") {
        let mut s = s.clone();
        s.remove("updatedAt");
        out.insert("settings".into(), Value::Object(s));
    }
    for (col, _) in COLS {
        let mut seen = HashSet::new();
        let list: Vec<Value> = src
            .get(*col)
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter(|x| {
                        let id = x.get("id").and_then(Value::as_str).unwrap_or_default();
                        x.is_object() && !id.is_empty() && id.len() <= 80 && seen.insert(id.to_string())
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        out.insert((*col).into(), Value::Array(list));
    }
    Ok(out)
}

fn not_a_backup() -> CoreError {
    CoreError::Other("Ese archivo no es una copia de Negocio.".into())
}

/// Lee un archivo de copia (de aquí o descargado del panel web).
pub fn read_backup_file(path: &Path) -> Result<Map<String, Value>> {
    let text = std::fs::read_to_string(path).map_err(|_| not_a_backup())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| not_a_backup())?;
    clean_backup(&v)
}

/// `restoreCrm`: guarda antes lo que había y deja Negocio como en la copia (lo que no está en la
/// copia se borra; lo demás se escribe tal cual). Devuelve la copia de antes de restaurar.
pub fn restore(db: &LocalDb, dir: &Path, data: &Map<String, Value>) -> Result<Option<BackupMeta>> {
    let before = make_backup(db, dir, "restore", false)?;
    for (col, tbl) in COLS {
        let next = data.get(*col).and_then(Value::as_array).cloned().unwrap_or_default();
        let keep: HashSet<String> = next.iter().filter_map(|x| x.get("id").and_then(Value::as_str).map(String::from)).collect();
        for row in db.list_crm_rows(tbl)? {
            if let Some(id) = row.get("id").and_then(Value::as_str)
                && !keep.contains(id)
            {
                db.delete_crm_local(tbl, id)?;
            }
        }
        for item in &next {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                db.upsert_crm_local(tbl, id, item)?;
            }
        }
    }
    if let Some(Value::Object(s)) = data.get("settings") {
        let mut s = s.clone();
        s.insert("updatedAt".into(), json!(now_iso()));
        db.upsert_crm_local("crm_settings", "default", &Value::Object(s))?;
    }
    Ok(before)
}

/* ── La carpeta sincronizada (Drive, OneDrive…) ─────────────────────── */

/// `readLast()` y la carpeta elegida.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FolderCfg {
    #[serde(default)]
    pub path: String,
    #[serde(default = "yes")]
    pub auto: bool,
    #[serde(default)]
    pub at: String,
}

fn yes() -> bool {
    true
}

impl Default for FolderCfg {
    fn default() -> Self {
        Self { path: String::new(), auto: true, at: String::new() }
    }
}

impl FolderCfg {
    pub fn load(db: &LocalDb) -> Self {
        db.get_meta(FOLDER_META_KEY).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, db: &LocalDb) -> Result<()> {
        db.set_meta(FOLDER_META_KEY, &serde_json::to_string(self)?)
    }

    /// El nombre de la carpeta (`dir.name`).
    pub fn name(&self) -> String {
        Path::new(&self.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| self.path.clone())
    }
}

fn is_folder_copy(name: &str) -> bool {
    let b = name.as_bytes();
    name.len() == 23 && name.starts_with("negocio-") && name.ends_with(".json") && b[8..18].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// `writeToFolder(dir)`: la copia de hoy en la carpeta, y solo las últimas 30.
pub fn write_to_folder(db: &LocalDb, cfg: &mut FolderCfg) -> Result<()> {
    let dir = PathBuf::from(&cfg.path);
    if cfg.path.is_empty() || !dir.is_dir() {
        return Err(CoreError::Other("Esa carpeta ya no existe. Elige otra.".into()));
    }
    std::fs::write(dir.join(format!("negocio-{}.json", today_iso())), export_text(db, "export")?)?;
    let mut names: Vec<String> = std::fs::read_dir(&dir)?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| is_folder_copy(n)).collect();
    names.sort();
    names.reverse();
    for old in names.iter().skip(KEEP_FILES) {
        let _ = std::fs::remove_file(dir.join(old));
    }
    cfg.at = now_iso();
    cfg.save(db)
}

/// `autoFolderBackup()`: al abrir, si hay carpeta y hoy no hay copia, se guarda.
pub fn auto_folder_backup(db: &LocalDb) -> Result<bool> {
    let mut cfg = FolderCfg::load(db);
    if cfg.path.is_empty() || !cfg.auto {
        return Ok(false);
    }
    let local_day = chrono::DateTime::parse_from_rfc3339(&cfg.at).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default();
    if local_day == today_iso() {
        return Ok(false);
    }
    write_to_folder(db, &mut cfg)?;
    Ok(true)
}

/// `ago(iso)` con `Intl.RelativeTimeFormat('es', { numeric: 'auto' })`.
pub fn ago(iso: &str, now_ms: i64) -> String {
    let Some(t) = crate::portal::parse_ms(iso) else { return String::new() };
    let s = (t - now_ms) as f64 / 1000.0;
    let (v, unit) = if s.abs() < 60.0 {
        (s, "second")
    } else if s.abs() < 3600.0 {
        (s / 60.0, "minute")
    } else if s.abs() < 86_400.0 {
        (s / 3600.0, "hour")
    } else if s.abs() < 604_800.0 {
        (s / 86_400.0, "day")
    } else {
        (s / 604_800.0, "week")
    };
    let n = v.round() as i64;
    match (unit, n) {
        ("second", 0) => return "ahora".into(),
        ("minute", 0) => return "este minuto".into(),
        ("hour", 0) => return "esta hora".into(),
        ("day", 0) => return "hoy".into(),
        ("day", -1) => return "ayer".into(),
        ("day", -2) => return "anteayer".into(),
        ("day", 1) => return "mañana".into(),
        ("week", 0) => return "esta semana".into(),
        ("week", -1) => return "la semana pasada".into(),
        _ => {}
    }
    let (one, many) = match unit {
        "second" => ("segundo", "segundos"),
        "minute" => ("minuto", "minutos"),
        "hour" => ("hora", "horas"),
        "day" => ("día", "días"),
        _ => ("semana", "semanas"),
    };
    let k = n.unsigned_abs();
    let word = if k == 1 { one } else { many };
    if n < 0 { format!("hace {k} {word}") } else { format!("dentro de {k} {word}") }
}

/// `dfLong`: «jue, 11 dic, 05:12» en la hora de este ordenador, con la primera en mayúscula.
pub fn long_date(iso: &str) -> String {
    let Ok(d) = chrono::DateTime::parse_from_rfc3339(iso) else { return iso.to_string() };
    let d = d.with_timezone(&chrono::Local);
    use chrono::{Datelike, Timelike};
    const DAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    const MONTHS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];
    let text = format!("{}, {} {}, {:02}:{:02}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize], d.hour(), d.minute());
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("schwarck-bk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    /// La copia del día es de cada base: la de otra (unas pruebas, otro equipo en la misma carpeta) no
    /// impide hacer la propia.
    #[test]
    fn the_daily_copy_belongs_to_its_database() {
        let dir = std::env::temp_dir().join(format!("schwarck-bk-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (LocalDb::open_in_memory().unwrap(), LocalDb::open_in_memory().unwrap());
        assert_eq!(db_id(&a), db_id(&a));
        assert_ne!(db_id(&a), db_id(&b));
        b.save_customer(crate::models::Customer { name: "Ana".into(), ..Default::default() }).unwrap();
        assert!(scheduled_backup(&a, &dir).unwrap().is_some());
        assert!(scheduled_backup(&a, &dir).unwrap().is_none(), "una al día");
        assert!(scheduled_backup(&b, &dir).unwrap().is_some(), "la de otra base no cuenta");
        assert!(scheduled_backup(&b, &dir).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copias_se_hacen_se_podan_y_se_restauran() {
        let db = LocalDb::open_in_memory().expect("db");
        let dir = tmp("make");
        db.upsert_crm_local("crm_customers", "c1", &json!({ "id": "c1", "name": "Ana" })).expect("c1");
        db.upsert_crm_local("crm_settings", "default", &json!({ "name": "Estudio", "backup": { "keep": 3 } })).expect("s");
        let first = make_backup(&db, &dir, "auto", true).expect("make").expect("hecha");
        assert_eq!(first.count("customers"), 1);
        assert_eq!(first.kind, "auto");
        // Sin cambios, la automática no se repite.
        assert!(make_backup(&db, &dir, "auto", true).expect("again").is_none());
        // Solo quedan las 3 automáticas más nuevas.
        for i in 0..4 {
            db.upsert_crm_local("crm_tasks", &format!("t{i}"), &json!({ "id": format!("t{i}") })).expect("t");
            make_backup(&db, &dir, "auto", true).expect("auto");
        }
        let list = list_backups(&dir);
        assert_eq!(list.iter().filter(|b| b.kind == "auto").count(), 3);
        assert_eq!(list[0].count("tasks"), 4);
        // Las que quedan también esperan subir a Supabase; las podadas ya no.
        let remote: Vec<String> = remote_backups(&db).into_iter().map(|(_, m)| m.id).collect();
        assert_eq!(remote, list.iter().map(|b| b.id.clone()).collect::<Vec<_>>());
        // Una bajada de Supabase se guarda como las demás (en otro equipo).
        let other = tmp("make-other");
        let bytes = std::fs::read(backup_path(&dir, &list[0].id)).expect("bytes");
        save_downloaded(&other, &list[0], &bytes).expect("save");
        assert_eq!(list_backups(&other), vec![list[0].clone()]);
        assert!(save_downloaded(&other, &list[0], b"{}").is_err());

        // Restaurar la primera: lo que no estaba se va y lo de antes queda como copia.
        let saved = read_backup_file(&backup_path(&dir, &list[2].id)).expect("read");
        db.upsert_crm_local("crm_customers", "c2", &json!({ "id": "c2", "name": "Beto" })).expect("c2");
        let before = restore(&db, &dir, &saved).expect("restore").expect("antes");
        assert_eq!(before.kind, "restore");
        assert_eq!(before.count("customers"), 2);
        let names: Vec<String> = db.list_crm_rows("crm_customers").expect("rows").iter().map(|r| r["name"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(names, vec!["Ana"]);
        assert_eq!(db.list_crm_rows("crm_tasks").expect("tasks").len(), 2);
        assert_eq!(db.stored_settings().expect("s")["name"], "Estudio");

        // Un archivo que no es una copia.
        assert!(clean_backup(&json!({ "hola": 1 })).is_err());
        // El formato de la web (sin `data`) también vale, y los repetidos o sin id se quitan.
        let web = clean_backup(&json!({ "docs": [{ "id": "d1" }, { "id": "d1" }, { "x": 1 }] })).expect("web");
        assert_eq!(web["docs"].as_array().map(Vec::len), Some(1));
        assert_eq!(web["customers"].as_array().map(Vec::len), Some(0));

        // Borrar una copia.
        delete_backup(&dir, &before.id).expect("del");
        assert!(list_backups(&dir).iter().all(|b| b.id != before.id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn carpeta_textos_y_fechas() {
        let db = LocalDb::open_in_memory().expect("db");
        let dir = tmp("folder");
        for d in 1..=32 {
            std::fs::write(dir.join(format!("negocio-2025-01-{d:02}.json")), "{}").ok();
        }
        std::fs::write(dir.join("otro.json"), "{}").expect("otro");
        let mut cfg = FolderCfg { path: dir.to_string_lossy().to_string(), ..Default::default() };
        cfg.save(&db).expect("save");
        assert!(auto_folder_backup(&db).expect("auto"));
        // Ya hay copia hoy: no se repite.
        assert!(!auto_folder_backup(&db).expect("again"));
        let copies = std::fs::read_dir(&dir).expect("rd").flatten().filter(|e| is_folder_copy(&e.file_name().to_string_lossy())).count();
        assert_eq!(copies, KEEP_FILES);
        assert!(dir.join(format!("negocio-{}.json", today_iso())).exists());
        assert!(dir.join("otro.json").exists());
        cfg = FolderCfg::load(&db);
        assert!(!cfg.at.is_empty());
        cfg.path = dir.join("no-existe").to_string_lossy().to_string();
        assert!(write_to_folder(&db, &mut cfg).is_err());

        assert_eq!(size_text(500), "1 KB");
        assert_eq!(size_text(12_400), "12 KB");
        assert_eq!(size_text(1_450_000), "1,4 MB");
        assert_eq!(n(1, "cliente", "clientes"), "1 cliente");
        assert_eq!(n(0, "cliente", "clientes"), "0 clientes");
        assert_eq!(keep_of(&Map::new()), 14);
        assert_eq!(keep_of(json!({ "backup": { "keep": 100 } }).as_object().expect("o")), 60);
        assert!(!auto_on(json!({ "backup": { "auto": false } }).as_object().expect("o")));

        let now = crate::portal::parse_ms("2026-12-11T12:00:00Z").expect("now");
        assert_eq!(ago("2026-12-11T11:59:50Z", now), "hace 10 segundos");
        assert_eq!(ago("2026-12-11T11:30:00Z", now), "hace 30 minutos");
        assert_eq!(ago("2026-12-11T09:00:00Z", now), "hace 3 horas");
        assert_eq!(ago("2026-12-10T12:00:00Z", now), "ayer");
        assert_eq!(ago("2026-12-06T12:00:00Z", now), "hace 5 días");
        assert_eq!(ago("2026-11-20T12:00:00Z", now), "hace 3 semanas");
        assert!(long_date("2026-12-11T12:00:00Z").contains("dic"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
