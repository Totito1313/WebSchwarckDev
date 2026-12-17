//! Proyectos, tareas y horas: los datos y las cuentas de `src/negocio-work.js`.
//!
//! Las horas guardan su tarifa solo si se cambió a mano: si no, valen lo que diga su tarea, su
//! proyecto o los ajustes en ese momento. Así una tarifa puesta tarde sirve también para lo ya
//! cronometrado. Al facturar, la tarifa queda fija en la factura.
//!
//! Las cuentas van sobre una vista (`Work`) de las listas ya cargadas, como las funciones de la web
//! sobre `state`; lo que cambia datos (borrar, mover, el temporizador, facturar) va sobre `LocalDb`,
//! como su `put`/`remove`.

use crate::Result;
use crate::db::LocalDb;
use crate::editor::{self, Settings, number_of, text_of, uid};
use crate::finance::{convert, round2};
use crate::models::{
    Customer, DashboardSnapshot, DocPaymentRecord, DocRecord, Project, ProjectStage, Task, TaskLink, TimeEntry,
    date_text_es, doc_counts, now_iso, short_date_es, today_iso,
};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/* ── Estados ─────────────────────────────────────────────────────────── */

/// `PROJECT_STATUS`: clave y nombre, en el orden de la web.
pub const PROJECT_STATUS: [(&str, &str); 4] =
    [("pending", "Pendiente"), ("active", "En curso"), ("paused", "En pausa"), ("completed", "Completado")];

/// `TASK_STATUS`; su orden es `TASK_ORDER` (las columnas del tablero).
pub const TASK_STATUS: [(&str, &str); 5] =
    [("request", "Solicitud"), ("todo", "Por hacer"), ("doing", "En curso"), ("review", "Revisión"), ("done", "Hecho")];
pub const TASK_ORDER: [&str; 5] = ["request", "todo", "doing", "review", "done"];

/// `PRIORITY`.
pub const PRIORITY: [(&str, &str); 3] = [("low", "Baja"), ("medium", "Media"), ("high", "Alta")];

/// Frecuencia de repetición de una tarea (`""` = única / fija).
pub const RECURRENCE: [(&str, &str, &str); 5] = [
    ("", "Única / fija", "Se realiza una sola vez"),
    ("daily", "Diaria", "Se repite cada día"),
    ("weekly", "Semanal", "Se repite cada 7 días"),
    ("biweekly", "Quincenal", "Se repite cada 14 días"),
    ("monthly", "Mensual", "Se repite cada mes"),
];

/// Modo de aviso al portal / APK del cliente (por defecto manual).
pub const NOTIFY_MODES: [(&str, &str, &str); 4] = [
    ("manual", "Solo manual", "Tú eliges cuándo enviar el avance"),
    ("on_done", "Al completar", "Avisa automáticamente al marcar Hecho"),
    ("on_status", "Cada cambio", "Avisa cada vez que cambia de estado"),
    ("daily", "Resumen diario", "Programa el aviso a las 9:00 AM (VE)"),
];

pub fn recurrence_label(key: &str) -> &'static str {
    RECURRENCE.iter().find(|(k, _, _)| *k == key).map_or("Única / fija", |(_, l, _)| l)
}

pub fn notify_mode_label(key: &str) -> &'static str {
    let k = if key.is_empty() { "manual" } else { key };
    NOTIFY_MODES.iter().find(|(id, _, _)| *id == k).map_or("Solo manual", |(_, l, _)| l)
}

/// Calcula la próxima fecha ISO `YYYY-MM-DD` para una tarea recurrente.
pub fn next_recurrence_date(current: &str, rec: &str) -> Option<String> {
    if rec.is_empty() {
        return None;
    }
    let base = NaiveDate::parse_from_str(current.get(..10).unwrap_or(current), "%Y-%m-%d")
        .unwrap_or_else(|_| chrono::Local::now().date_naive());
    let next = match rec {
        "daily" => base + Duration::days(1),
        "weekly" => base + Duration::days(7),
        "biweekly" => base + Duration::days(14),
        "monthly" => {
            let (y, m) = if base.month() == 12 { (base.year() + 1, 1) } else { (base.year(), base.month() + 1) };
            let last_day = NaiveDate::from_ymd_opt(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1)
                .map_or(28, |d| (d - Duration::days(1)).day());
            NaiveDate::from_ymd_opt(y, m, base.day().min(last_day))?
        }
        _ => return None,
    };
    Some(next.format("%Y-%m-%d").to_string())
}

/// Próximas 9:00 AM hora de Venezuela (UTC-4 = 13:00 UTC) en RFC-3339 para `notify_at`.
pub fn next_morning_ve_iso() -> String {
    let now_utc = chrono::Utc::now();
    let ve = now_utc - Duration::hours(4);
    let target_date = if ve.format("%H").to_string().parse::<u32>().unwrap_or(10) >= 9 {
        ve.date_naive() + Duration::days(1)
    } else {
        ve.date_naive()
    };
    format!("{}T13:00:00Z", target_date.format("%Y-%m-%d"))
}

/// Codifica texto UTF-8 en porcentaje para enlaces `wa.me` y `mailto:`.
pub fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 32);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Calcula equivalencias rápidas entre USD, EUR y VES usando la tasa BCV (Bs/USD).
pub fn currency_equivalents(amount: f64, currency: &str, bcv_usd: f64) -> Vec<(String, String)> {
    if !amount.is_finite() || amount <= 0.0 {
        return Vec::new();
    }
    let usd_rate = if bcv_usd > 0.0 { bcv_usd } else { 0.0 };
    let eur_per_usd = 0.92_f64;
    let in_usd = match currency.to_ascii_uppercase().as_str() {
        "VES" | "BS" => if usd_rate > 0.0 { amount / usd_rate } else { 0.0 },
        "EUR" => amount / eur_per_usd,
        _ => amount,
    };
    if in_usd <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let cur = currency.to_ascii_uppercase();
    if cur != "USD" && cur != "USDT" {
        out.push(("USD".into(), format!("${:.2}", round2(in_usd))));
    }
    if cur != "EUR" {
        out.push(("EUR".into(), format!("€{:.2}", round2(in_usd * eur_per_usd))));
    }
    if cur != "VES" && cur != "BS" && usd_rate > 0.0 {
        out.push(("Bs (BCV)".into(), format!("Bs {:.2}", round2(in_usd * usd_rate))));
    }
    out
}

/// Presets de resumen diario / semanal para enviar por WhatsApp, correo o portal del cliente.
pub const SUMMARY_PRESETS: [(&str, &str); 4] = [
    ("today", "Resumen de hoy"),
    ("client", "Avance para cliente"),
    ("tomorrow", "Pendientes de mañana"),
    ("week", "Cierre semanal"),
];

pub fn build_daily_summary(preset: &str, w: &Work, today: &str, project_filter: Option<&str>) -> String {
    let pf = project_filter.filter(|s| !s.is_empty() && *s != "all");
    let matches_proj = |pid: &str| match pf {
        None => true,
        Some("_none") => pid.is_empty(),
        Some(id) => pid == id,
    };
    let tasks: Vec<&Task> = w.tasks.iter().filter(|t| t.parent_id.is_empty() && matches_proj(&t.project_id)).collect();
    let today_mins: f64 = w.time.iter().filter(|e| !e.running && e.date == today && matches_proj(&e.project_id)).map(|e| e.minutes.max(0.0)).sum();
    let date_lbl = date_text_es(today);
    let proj_hdr = pf
        .filter(|s| *s != "_none")
        .and_then(|id| w.project(id))
        .map(|pr| format!(" — {}", pr.name))
        .unwrap_or_default();
    fn title_of(t: &Task) -> &str {
        let s = t.title.trim();
        if s.is_empty() { "Sin título" } else { s }
    }
    let line_of = |t: &Task| {
        let key = w.task_key(t);
        let pr = if pf.is_none() && !t.project_id.is_empty() {
            let n = w.project_name(&t.project_id);
            if n.is_empty() { String::new() } else { format!(" ({n})") }
        } else {
            String::new()
        };
        if key.is_empty() { format!("• {}{pr}", title_of(t)) } else { format!("• [{key}] {}{pr}", title_of(t)) }
    };
    let mut lines: Vec<String> = Vec::new();
    match preset {
        "client" => {
            lines.push(format!("Hola! Te comparto el avance{proj_hdr} ({date_lbl}):"));
            let done_today: Vec<&&Task> = tasks.iter().filter(|t| t.status == "done" && (t.done_at.starts_with(today) || t.updated_at.starts_with(today))).collect();
            let doing: Vec<&&Task> = tasks.iter().filter(|t| t.status == "doing" || t.status == "review").collect();
            let next: Vec<&&Task> = tasks.iter().filter(|t| t.status == "todo").take(4).collect();
            if !done_today.is_empty() {
                lines.push(String::new());
                lines.push("Completado:".into());
                for t in &done_today {
                    lines.push(format!("• {}", title_of(t)));
                }
            }
            if !doing.is_empty() {
                lines.push(String::new());
                lines.push("En progreso / revisión:".into());
                for t in &doing {
                    lines.push(format!("• {} ({})", title_of(t), task_status_label(&t.status)));
                }
            }
            if !next.is_empty() {
                lines.push(String::new());
                lines.push("Próximos pasos:".into());
                for t in next {
                    lines.push(format!("• {}", title_of(t)));
                }
            }
            if done_today.is_empty() && doing.is_empty() {
                lines.push(String::new());
                lines.push("Seguimos trabajando según lo planificado.".into());
            }
            lines.push(String::new());
            lines.push("Cualquier comentario me dices por aquí o desde tu portal.".into());
        }
        "tomorrow" => {
            let tomorrow = NaiveDate::parse_from_str(today, "%Y-%m-%d")
                .map(|d| (d + Duration::days(1)).format("%Y-%m-%d").to_string())
                .unwrap_or_else(|_| today.to_string());
            lines.push(format!("Plan y pendientes{proj_hdr} — próximo día ({})", short_date_es(&tomorrow)));
            let overdue: Vec<&&Task> = tasks.iter().filter(|t| t.status != "done" && !t.due_date.is_empty() && t.due_date.as_str() < today).collect();
            let due_soon: Vec<&&Task> = tasks.iter().filter(|t| t.status != "done" && (t.due_date == today || t.due_date == tomorrow)).collect();
            let high: Vec<&&Task> = tasks.iter().filter(|t| t.status != "done" && t.priority == "high" && !overdue.iter().any(|x| x.id == t.id) && !due_soon.iter().any(|x| x.id == t.id)).collect();
            if !overdue.is_empty() {
                lines.push(String::new());
                lines.push("Atrasadas:".into());
                for t in overdue { lines.push(format!("{} · venció {}", line_of(t), short_date_es(&t.due_date))); }
            }
            if !due_soon.is_empty() {
                lines.push(String::new());
                lines.push("Vencen hoy / mañana:".into());
                for t in due_soon { lines.push(line_of(t)); }
            }
            if !high.is_empty() {
                lines.push(String::new());
                lines.push("Prioridad alta:".into());
                for t in high { lines.push(line_of(t)); }
            }
            if lines.len() == 1 {
                lines.push(String::new());
                lines.push("Sin vencimientos urgentes ni tareas de prioridad alta pendientes.".into());
            }
        }
        "week" => {
            let week_ago = NaiveDate::parse_from_str(today, "%Y-%m-%d")
                .map(|d| (d - Duration::days(6)).format("%Y-%m-%d").to_string())
                .unwrap_or_else(|_| today.to_string());
            let week_mins: f64 = w.time.iter().filter(|e| !e.running && e.date.as_str() >= week_ago.as_str() && e.date.as_str() <= today && matches_proj(&e.project_id)).map(|e| e.minutes.max(0.0)).sum();
            let done_wk: Vec<&&Task> = tasks.iter().filter(|t| t.status == "done" && (t.done_at.get(..10).unwrap_or("") >= week_ago.as_str() || t.updated_at.get(..10).unwrap_or("") >= week_ago.as_str())).collect();
            let open_n = tasks.iter().filter(|t| t.status != "done").count();
            lines.push(format!("Cierre semanal{proj_hdr} ({} – {})", short_date_es(&week_ago), short_date_es(today)));
            lines.push(format!("• Completadas: {}  ·  Pendientes: {}  ·  Tiempo: {}", done_wk.len(), open_n, duration_text(week_mins)));
            if !done_wk.is_empty() {
                lines.push(String::new());
                lines.push("Logros de la semana:".into());
                for t in done_wk.iter().take(15) { lines.push(line_of(t)); }
            }
        }
        _ => {
            let done_today: Vec<&&Task> = tasks.iter().filter(|t| t.status == "done" && (t.done_at.starts_with(today) || t.updated_at.starts_with(today))).collect();
            let doing: Vec<&&Task> = tasks.iter().filter(|t| t.status == "doing").collect();
            let review: Vec<&&Task> = tasks.iter().filter(|t| t.status == "review").collect();
            lines.push(format!("Resumen del día{proj_hdr} — {date_lbl}"));
            lines.push(format!("Tiempo registrado hoy: {}", duration_text(today_mins)));
            if !done_today.is_empty() {
                lines.push(String::new());
                lines.push(format!("Terminadas hoy ({}):", done_today.len()));
                for t in &done_today { lines.push(line_of(t)); }
            }
            if !doing.is_empty() {
                lines.push(String::new());
                lines.push(format!("En curso ({}):", doing.len()));
                for t in &doing { lines.push(line_of(t)); }
            }
            if !review.is_empty() {
                lines.push(String::new());
                lines.push(format!("En revisión ({}):", review.len()));
                for t in &review { lines.push(line_of(t)); }
            }
            if done_today.is_empty() && doing.is_empty() && review.is_empty() {
                lines.push(String::new());
                lines.push("Todavía no hay tareas en curso ni completadas hoy.".into());
            }
        }
    }
    lines.join("\n")
}

pub const DEFAULT_STAGES: [&str; 4] = ["Arranque", "En curso", "Revisión", "Entregado"];

/// `RELATIONS`: tipo, cómo se lee desde la tarea que la guarda, cómo desde la otra, y su color
/// (`--expense`, `--blue`, `--body` de la web).
pub const RELATIONS: [(&str, &str, &str, &str); 3] = [
    ("blocks", "Bloquea a", "Bloqueada por", "expense"),
    ("related", "Relacionada con", "Relacionada con", "blue"),
    ("duplicate", "Duplicado de", "Tiene un duplicado", "body"),
];

/// `BILL_PERIODS` del menú «Qué horas» de Facturar horas.
pub const BILL_PERIODS: [(&str, &str); 5] = [
    ("all", "Todo lo pendiente"),
    ("month", "Este mes"),
    ("last", "El mes pasado"),
    ("7d", "Últimos 7 días"),
    ("30d", "Últimos 30 días"),
];

pub fn project_status_label(key: &str) -> &str {
    PROJECT_STATUS.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| l)
}

pub fn task_status_label(key: &str) -> &str {
    TASK_STATUS.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| l)
}

pub fn priority_label(key: &str) -> &str {
    PRIORITY.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| l)
}

/* ── Claves (al estilo de Linear) ────────────────────────────────────── */
// Cada proyecto tiene una clave corta (CF, WEB…) y cada tarea un número dentro de su proyecto:
// CF-12. Las tareas sin proyecto usan TAR. Si un proyecto cambia de clave o una tarea de
// proyecto, las claves viejas siguen llevando a la tarea.

pub const NO_PROJECT_CODE: &str = "TAR";

const SMALL_WORDS: [&str; 24] = [
    "Y", "E", "O", "U", "A", "AL", "DE", "DEL", "LA", "LAS", "EL", "LOS", "EN", "PARA", "POR", "CON", "UN", "UNA",
    "TU", "MI", "SU", "THE", "OF", "AND",
];

/// Una letra sin su acento, como `normalize('NFD')` + quitar las marcas `̀-ͯ`.
fn fold(c: char) -> Option<char> {
    Some(match c {
        'À'..='Å' | 'à'..='å' => 'A',
        'Ç' | 'ç' => 'C',
        'È'..='Ë' | 'è'..='ë' => 'E',
        'Ì'..='Ï' | 'ì'..='ï' => 'I',
        'Ñ' | 'ñ' => 'N',
        'Ò'..='Ö' | 'ò'..='ö' => 'O',
        'Ù'..='Ü' | 'ù'..='ü' => 'U',
        'Ý' | 'ý' | 'ÿ' => 'Y',
        '\u{0300}'..='\u{036f}' => return None,
        _ => c,
    })
}

/// `plain`: en mayúsculas y sin acentos.
pub fn plain(s: &str) -> String {
    s.chars().filter_map(fold).collect::<String>().to_uppercase()
}

/// `codeFrom`: clave libre a partir del nombre: iniciales de dos o tres palabras, o las tres
/// primeras letras.
pub fn code_from(name: &str, taken: &BTreeSet<String>) -> String {
    let p = plain(name);
    let all: Vec<&str> =
        p.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit())).filter(|w| !w.is_empty()).collect();
    let big: Vec<&str> = all.iter().copied().filter(|w| !SMALL_WORDS.contains(w)).collect();
    let words = if big.is_empty() { all } else { big };
    let mut code: String = if words.len() > 1 {
        words.iter().take(3).map(|w| &w[..1]).collect()
    } else {
        words.first().copied().unwrap_or("PRY").chars().take(3).collect()
    };
    if !code.starts_with(|c: char| c.is_ascii_uppercase()) {
        code = format!("P{code}").chars().take(4).collect();
    }
    if code == NO_PROJECT_CODE {
        code = "TA".into();
    }
    let mut out = code.clone();
    let mut i = 2;
    while taken.contains(&out) {
        out = format!("{code}{i}");
        i += 1;
    }
    out
}

/// `cleanCode`: lo que se escribe en el campo Clave (letras y números, hasta 6).
pub fn clean_code(text: &str) -> String {
    plain(text).chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).take(6).collect()
}

/// `projectCode`.
pub fn project_code(p: &Project) -> String {
    if p.code.is_empty() { code_from(&p.name, &BTreeSet::new()) } else { p.code.clone() }
}

/// `ensureKeys`: la primera vez, clave a cada proyecto y número a cada tarea, por orden de
/// creación. Devuelve qué proyectos y qué tareas cambiaron (sus posiciones).
pub fn ensure_keys(projects: &mut [Project], tasks: &mut [Task]) -> (Vec<usize>, Vec<usize>) {
    let mut taken: BTreeSet<String> = projects.iter().filter(|p| !p.code.is_empty()).map(|p| p.code.clone()).collect();
    let mut changed_projects = Vec::new();
    for (i, p) in projects.iter_mut().enumerate() {
        if !p.code.is_empty() {
            continue;
        }
        p.code = code_from(&p.name, &taken);
        taken.insert(p.code.clone());
        changed_projects.push(i);
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, t) in tasks.iter().enumerate() {
        groups.entry(t.project_id.clone()).or_default().push(i);
    }
    let mut changed_tasks = Vec::new();
    for list in groups.values() {
        let mut top = list.iter().map(|&i| tasks[i].num).max().unwrap_or(0);
        let mut missing: Vec<usize> = list.iter().copied().filter(|&i| tasks[i].num == 0).collect();
        missing.sort_by(|&a, &b| tasks[a].created_at.cmp(&tasks[b].created_at));
        for i in missing {
            top += 1;
            tasks[i].num = top;
            changed_tasks.push(i);
        }
    }
    (changed_projects, changed_tasks)
}

/* ── Ajustes que usan las cuentas ────────────────────────────────────── */

/// `Number(state.settings.hourlyRate) || 0`.
pub fn settings_rate(s: &Settings) -> f64 {
    number_of(s.get("hourlyRate")).unwrap_or(0.0)
}

/// `state.settings.currency || 'USD'`.
pub fn settings_currency(s: &Settings) -> String {
    let c = text_of(s.get("currency"));
    if c.is_empty() { "USD".into() } else { c }
}

/* ── Proyectos ───────────────────────────────────────────────────────── */

/// `newProject`.
pub fn new_project(customer: Option<&Customer>, s: &Settings) -> Project {
    let currency = customer.map(|c| c.currency.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| settings_currency(s));
    Project {
        id: uid(),
        customer_id: customer.map(|c| c.id.clone()).unwrap_or_default(),
        status: "pending".into(),
        currency,
        rate: settings_rate(s),
        start_date: today_iso(),
        stages: DEFAULT_STAGES
            .iter()
            .map(|name| ProjectStage { id: uid(), name: (*name).into(), ..Default::default() })
            .collect(),
        ..Default::default()
    }
}

/// `logProject`: lo que no se puede deducir de los datos queda anotado, lo último primero.
pub fn log_project(p: &mut Project, kind: &str, text: &str) {
    p.log.insert(0, json!({ "at": now_iso(), "kind": kind, "text": text }));
    p.log.truncate(120);
}

/// `toggleStage`: las etapas van en orden: completar una completa las anteriores, y reabrirla
/// reabre las siguientes. El estado del proyecto sigue a sus etapas (salvo en pausa).
pub fn toggle_stage(p: &mut Project, index: usize) {
    let Some(target) = p.stages.get(index) else { return };
    let done = !target.done;
    let before = p.status.clone();
    let now = now_iso();
    for (i, s) in p.stages.iter_mut().enumerate() {
        if done && i <= index && !s.done {
            s.done = true;
            s.done_at = now.clone();
        }
        if !done && i >= index {
            s.done = false;
            s.done_at.clear();
        }
    }
    let count = p.stages.iter().filter(|s| s.done).count();
    if p.status != "paused" {
        if count == p.stages.len() {
            p.status = "completed".into();
        } else if count > 0 {
            p.status = "active".into();
        } else if p.status == "completed" {
            p.status = "pending".into();
        }
    }
    if p.status != before {
        let text = format!("Pasó a «{}»", project_status_label(&p.status));
        log_project(p, "status", &text);
    }
}

/// `setProjectStatus`: completarlo completa las etapas que falten.
pub fn set_project_status(p: &mut Project, status: &str) {
    if p.status != status {
        log_project(p, "status", &format!("Pasó a «{}»", project_status_label(status)));
    }
    p.status = status.into();
    if status == "completed" {
        let now = now_iso();
        for s in p.stages.iter_mut().filter(|s| !s.done) {
            s.done = true;
            s.done_at = now.clone();
        }
    }
}

/* ── Tareas ──────────────────────────────────────────────────────────── */

/// `setTaskStatus`: va al final de su columna nueva; `doneAt` marca cuándo se terminó.
/// `tasks` son las demás tareas (la propia, si está, no cuenta dos veces).
pub fn set_task_status(task: &mut Task, status: &str, tasks: &[Task]) {
    if task.status == status {
        return;
    }
    // En la web la tarea ya está en `state.tasks` con su estado nuevo y su orden de antes.
    let mut top = task.order;
    for t in tasks.iter().filter(|t| t.id != task.id && t.status == status) {
        top = top.max(t.order);
    }
    task.status = status.into();
    task.order = top + 1.0;
    task.done_at = if status == "done" { now_iso() } else { String::new() };
}

/// `isFixed`: una tarea con valor fijo se cobra por ese valor; sus horas se cuentan, pero no suman.
pub fn is_fixed(task: &Task) -> bool {
    task.value > 0.0
}

/* ── Horas ───────────────────────────────────────────────────────────── */

/// `newEntry`.
pub fn new_entry(project_id: &str, task_id: &str, date: &str, minutes: f64, note: &str) -> TimeEntry {
    TimeEntry {
        id: uid(),
        project_id: project_id.into(),
        task_id: task_id.into(),
        note: note.into(),
        date: if date.is_empty() { today_iso() } else { date.into() },
        minutes,
        ..Default::default()
    }
}

fn iso_ms(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso).ok().map(|d| d.timestamp_millis())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// `elapsedMs`: una entrada en marcha suma lo acumulado antes de cada pausa más el tramo actual.
pub fn elapsed_ms(e: &TimeEntry, now: i64) -> f64 {
    if !e.running {
        return e.minutes * 60000.0;
    }
    let live = if e.resumed_at.is_empty() { 0.0 } else { iso_ms(&e.resumed_at).map_or(0.0, |t| (now - t).max(0) as f64) };
    e.acc_ms + live
}

/// Horas con un decimal y sin sobras: «1,5 h», «12 h», «0 h». Una suma vacía da −0 en coma flotante:
/// aquí nunca sale «-0».
pub fn hours_text(minutes: f64) -> String {
    let h = if minutes.is_finite() { (minutes / 60.0 * 10.0).round() / 10.0 + 0.0 } else { 0.0 };
    if h.fract() == 0.0 { format!("{h:.0} h") } else { format!("{h:.1} h").replace('.', ",") }
}

/// `durationText`: «2 h 30 min», «2 h», «45 min».
pub fn duration_text(minutes: f64) -> String {
    let total = if minutes.is_finite() { minutes.round().max(0.0) as i64 } else { 0 };
    let (h, m) = (total / 60, total % 60);
    if h == 0 {
        format!("{m} min")
    } else if m > 0 {
        format!("{h} h {m} min")
    } else {
        format!("{h} h")
    }
}

/// `clockText`: el cronómetro, «04:09» o «1:02:03».
pub fn clock_text(ms: f64) -> String {
    let s = if ms.is_finite() { (ms / 1000.0).floor().max(0.0) as i64 } else { 0 };
    let (h, mm, ss) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{mm:02}:{ss:02}") } else { format!("{mm:02}:{ss:02}") }
}

/// `parseDuration`: «1:30», «90 min», «2 h», «1,5 h», «1h 30m» o «1,5» (horas). Lo que no se
/// entiende, nada.
pub fn parse_duration(text: &str) -> Option<f64> {
    let s = text.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        return None;
    }
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
    // `^(\d+):(\d{1,2})$`
    if let Some((h, m)) = s.split_once(':') {
        return (digits(h) && digits(m) && m.len() <= 2).then(|| h.parse::<f64>().unwrap_or(0.0) * 60.0 + m.parse::<f64>().unwrap_or(0.0));
    }
    // `^(?:(\d+(?:[.,]\d+)?) ?h(?:oras?|rs?)?)? ?(?:(\d+) ?m(?:in(?:utos?)?)?)?$`
    let b = s.as_bytes();
    let number = |mut i: usize, decimals: bool| -> Option<usize> {
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        if decimals && i + 1 < b.len() && (b[i] == b'.' || b[i] == b',') && b[i + 1].is_ascii_digit() {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
        Some(i)
    };
    let space = |i: usize| if i < b.len() && b[i] == b' ' { i + 1 } else { i };
    let suffix = |i: usize, options: &[&str]| options.iter().find(|o| s[i..].starts_with(*o)).map_or(i, |o| i + o.len());
    let hours = number(0, true).and_then(|end| {
        let at = space(end);
        (at < b.len() && b[at] == b'h').then(|| (&s[..end], suffix(at + 1, &["oras", "ora", "rs", "r"])))
    });
    let (h_text, mut i) = hours.map_or(("", 0), |(t, at)| (t, at));
    let after_h = i;
    i = space(i);
    let minutes = number(i, false).and_then(|end| {
        let at = space(end);
        (at < b.len() && b[at] == b'm').then(|| (&s[i..end], suffix(at + 1, &["inutos", "inuto", "in"])))
    });
    let end = minutes.map_or(after_h, |(_, at)| at);
    if end == b.len() && (!h_text.is_empty() || minutes.is_some()) {
        let m = minutes.map_or(0.0, |(t, _)| t.parse::<f64>().unwrap_or(0.0));
        return Some((crate::editor::parse_num(if h_text.is_empty() { "0" } else { h_text }) * 60.0).round() + m);
    }
    // `^\d+(?:[.,]\d+)?$`: horas.
    (number(0, true) == Some(b.len())).then(|| (crate::editor::parse_num(&s) * 60.0).round())
}

/* ── Facturar horas ──────────────────────────────────────────────────── */

/// `periodRange`: el tramo `[desde, hasta]` de un periodo de `BILL_PERIODS` (o `week`); vacío = todo.
pub fn period_range(period: &str, today: &str) -> (String, String) {
    let Ok(d) = NaiveDate::parse_from_str(today, "%Y-%m-%d") else { return (String::new(), String::new()) };
    let iso = |x: NaiveDate| x.format("%Y-%m-%d").to_string();
    match period {
        "month" => (format!("{}-01", &today[..7]), today.into()),
        "last" => {
            let last = d.with_day(1).unwrap_or(d) - Duration::days(1);
            (iso(last.with_day(1).unwrap_or(last)), iso(last))
        }
        "7d" | "30d" => (iso(d - Duration::days(if period == "7d" { 6 } else { 29 })), today.into()),
        "week" => (iso(d - Duration::days(i64::from(d.weekday().num_days_from_monday()))), today.into()),
        _ => (String::new(), String::new()),
    }
}

/// `rangeText`: «7 dic 2026» o «del 1 dic al 7 dic 2026».
fn range_text(dates: &[&str]) -> String {
    let mut sorted: Vec<&str> = dates.to_vec();
    sorted.sort_unstable();
    match sorted.as_slice() {
        [] => String::new(),
        [one] => date_text_es(one),
        [first, .., last] if first == last => date_text_es(first),
        [first, .., last] => format!("del {} al {}", short_date_es(first), date_text_es(last)),
    }
}

/// Una línea de la factura de horas (`billLines`); `minutes` no pasa a la factura.
#[derive(Debug, Clone, PartialEq)]
pub struct BillLine {
    pub name: String,
    pub description: String,
    pub qty: f64,
    pub price: f64,
    pub minutes: f64,
}

/// `[...new Set(list)]` sin los vacíos.
fn unique(list: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in list {
        if !s.is_empty() && !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// `inCurrency`: un importe del documento en otra moneda, si el documento da la equivalencia.
pub fn in_currency(doc: &DocRecord, amount: f64, code: &str) -> Option<f64> {
    if doc.currency == code {
        return Some(amount);
    }
    match &doc.equiv {
        Some(e) if e.currency == code => convert(amount, &doc.currency, code, e.rate),
        _ => None,
    }
}

/// `paymentIn`: un pago en otra moneda, a la tasa del día en que entró (o la de la factura).
pub fn payment_in(doc: &DocRecord, p: &DocPaymentRecord, code: &str) -> Option<f64> {
    if doc.currency == code {
        return Some(p.amount);
    }
    if p.rate > 0.0 && p.rate_base == code {
        return convert(p.amount, &doc.currency, code, p.rate);
    }
    match &doc.equiv {
        Some(e) if e.currency == code => convert(p.amount, &doc.currency, code, e.rate),
        _ => None,
    }
}

/* ── La vista: las cuentas sobre lo cargado ──────────────────────────── */

/// Una relación vista desde una tarea (`relationsOf`).
#[derive(Debug, Clone)]
pub struct Relation<'a> {
    pub link: &'a TaskLink,
    /// La tarea que guarda la relación.
    pub owner: &'a Task,
    pub other: &'a Task,
    pub label: &'static str,
    pub tone: &'static str,
}

/// `projectStats`.
#[derive(Debug, Clone, Default)]
pub struct ProjectStats<'a> {
    pub cur: String,
    pub tasks: Vec<&'a Task>,
    pub done: Vec<&'a Task>,
    pub entries: Vec<&'a TimeEntry>,
    pub docs: Vec<&'a DocRecord>,
    pub invoices: Vec<&'a DocRecord>,
    pub minutes: f64,
    pub earned: f64,
    pub budget: f64,
    /// Facturas que no se pudieron pasar a la moneda del proyecto.
    pub skipped: usize,
    pub unbilled_minutes: f64,
    pub unbilled_tasks: Vec<&'a Task>,
    pub stages_done: usize,
    pub stages_total: usize,
    pub left: f64,
    pub unbilled_value: f64,
    pub invoiced: f64,
    pub paid: f64,
    pub due: f64,
    pub progress: f64,
}

/// Las listas de Trabajo y los ajustes, como `state` en la web.
pub struct Work<'a> {
    pub projects: &'a [Project],
    pub tasks: &'a [Task],
    pub time: &'a [TimeEntry],
    pub docs: &'a [DocRecord],
    pub customers: &'a [Customer],
    pub hourly_rate: f64,
    pub currency: String,
    /// `Date.now()` de las cuentas (fijo en las pruebas).
    pub now_ms: i64,
}

impl<'a> Work<'a> {
    pub fn new(
        projects: &'a [Project],
        tasks: &'a [Task],
        time: &'a [TimeEntry],
        docs: &'a [DocRecord],
        customers: &'a [Customer],
        settings: &Settings,
    ) -> Self {
        Self {
            projects,
            tasks,
            time,
            docs,
            customers,
            hourly_rate: settings_rate(settings),
            currency: settings_currency(settings),
            now_ms: now_ms(),
        }
    }

    pub fn of(s: &'a DashboardSnapshot, settings: &Settings) -> Self {
        Self::new(&s.projects, &s.tasks, &s.time_entries, &s.docs, &s.customers, settings)
    }

    pub fn project(&self, id: &str) -> Option<&'a Project> {
        if id.is_empty() { None } else { self.projects.iter().find(|p| p.id == id) }
    }

    pub fn task(&self, id: &str) -> Option<&'a Task> {
        if id.is_empty() { None } else { self.tasks.iter().find(|t| t.id == id) }
    }

    pub fn doc(&self, id: &str) -> Option<&'a DocRecord> {
        if id.is_empty() { None } else { self.docs.iter().find(|d| d.id == id) }
    }

    /* Claves */

    /// `takenCodes`: las claves en uso (también las viejas), menos las del proyecto `except`.
    pub fn taken_codes(&self, except: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for p in self.projects.iter().filter(|p| p.id != except) {
            out.insert(project_code(p));
            out.extend(p.old_codes.iter().cloned());
        }
        out
    }

    /// Las claves que llevan a las tareas de un proyecto (o `TAR` sin proyecto).
    fn codes_of(&self, project_id: &str) -> Vec<String> {
        match self.project(project_id) {
            Some(p) => std::iter::once(project_code(p)).chain(p.old_codes.iter().cloned()).collect(),
            None => vec![NO_PROJECT_CODE.into()],
        }
    }

    /// `taskKey`: «WEB-12» (vacío si la tarea aún no tiene número).
    /// La tarea en una línea, para pegarla en un chat o un correo: «WEB-12 · Diseñar el logo».
    pub fn task_line(&self, task: &Task) -> String {
        let title = if task.title.trim().is_empty() { "Sin título" } else { task.title.trim() };
        let key = self.task_key(task);
        if key.is_empty() { title.to_string() } else { format!("{key} · {title}") }
    }

    pub fn task_key(&self, task: &Task) -> String {
        if task.num == 0 {
            return String::new();
        }
        let prefix = self.project(&task.project_id).map_or_else(|| NO_PROJECT_CODE.to_string(), project_code);
        format!("{prefix}-{}", task.num)
    }

    /// `nextNum`: el siguiente número libre del proyecto. Los de tareas que se fueron a otro
    /// proyecto no se reutilizan.
    pub fn next_num(&self, project_id: &str) -> u64 {
        let codes = self.codes_of(project_id);
        let mut top = 0;
        for t in self.tasks {
            if t.project_id == project_id {
                top = top.max(t.num);
            }
            for key in &t.old_keys {
                let mut parts = key.split('-');
                let (prefix, n) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                if codes.iter().any(|c| c == prefix) {
                    top = top.max(n.parse::<u64>().unwrap_or(0));
                }
            }
        }
        top + 1
    }

    /// `findTaskByKey`: la tarea de una clave, también de las viejas.
    pub fn find_task_by_key(&self, key: &str) -> Option<&'a Task> {
        let key = key.to_uppercase();
        let (prefix, n) = key.split_once('-')?;
        let ok_prefix = prefix.len() <= 6
            && prefix.starts_with(|c: char| c.is_ascii_uppercase())
            && prefix.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        let ok_num = (1..=5).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit());
        if !ok_prefix || !ok_num {
            return None;
        }
        let num: u64 = n.parse().ok()?;
        let old = format!("{prefix}-{num}");
        self.tasks
            .iter()
            .find(|t| t.num == num && self.codes_of(&t.project_id).iter().any(|c| c == prefix))
            .or_else(|| self.tasks.iter().find(|t| t.old_keys.contains(&old)))
    }

    /* Proyectos */

    /// `projectCurrency`.
    pub fn project_currency(&self, p: &Project) -> String {
        if p.currency.is_empty() { self.currency.clone() } else { p.currency.clone() }
    }

    /// `customerOf`.
    pub fn customer_of(&self, p: &Project) -> Option<&'a Customer> {
        if p.customer_id.is_empty() { None } else { self.customers.iter().find(|c| c.id == p.customer_id) }
    }

    /// `projectName`.
    pub fn project_name(&self, id: &str) -> String {
        self.project(id).map(|p| p.name.clone()).unwrap_or_default()
    }

    /* Tareas */

    /// `newTask`.
    pub fn new_task(&self, project_id: &str, status: &str, parent_id: &str) -> Task {
        let mut extra = serde_json::Map::new();
        extra.insert("cover".into(), Value::Null);
        Task {
            id: uid(),
            num: self.next_num(project_id),
            project_id: project_id.into(),
            parent_id: parent_id.into(),
            status: status.into(),
            order: self.next_order(status),
            done_at: if status == "done" { now_iso() } else { String::new() },
            extra,
            ..Default::default()
        }
    }

    /// `nextOrder`: el hueco al final de una columna del tablero.
    pub fn next_order(&self, status: &str) -> f64 {
        self.tasks.iter().filter(|t| t.status == status).fold(0.0_f64, |top, t| top.max(t.order)) + 1.0
    }

    pub fn subtasks_of(&self, id: &str) -> Vec<&'a Task> {
        self.tasks.iter().filter(|t| !id.is_empty() && t.parent_id == id).collect()
    }

    pub fn parent_of(&self, task: &Task) -> Option<&'a Task> {
        self.task(&task.parent_id)
    }

    /// `familyOf`: la tarea y todas las que cuelgan de ella, a cualquier profundidad.
    pub fn family_of(&self, task: &'a Task) -> Vec<&'a Task> {
        let mut out = vec![task];
        let mut i = 0;
        while i < out.len() {
            for t in self.subtasks_of(&out[i].id) {
                if !out.iter().any(|x| x.id == t.id) {
                    out.push(t);
                }
            }
            i += 1;
        }
        out
    }

    /// `relationsOf`: las relaciones se guardan en una de las dos tareas; aquí se ven desde las dos.
    pub fn relations_of(&self, task: &'a Task) -> Vec<Relation<'a>> {
        let mut out = Vec::new();
        for link in &task.links {
            let Some((_, label, _, tone)) = RELATIONS.iter().find(|r| r.0 == link.kind) else { continue };
            if let Some(other) = self.task(&link.to) {
                out.push(Relation { link, owner: task, other, label, tone });
            }
        }
        for t in self.tasks {
            for link in t.links.iter().filter(|l| l.to == task.id) {
                if let Some((_, _, label, tone)) = RELATIONS.iter().find(|r| r.0 == link.kind) {
                    out.push(Relation { link, owner: t, other: t, label, tone });
                }
            }
        }
        out
    }

    /// `blockersOf`: bloqueada si otra tarea sin terminar la bloquea.
    pub fn blockers_of(&self, task: &Task) -> Vec<&'a Task> {
        self.tasks
            .iter()
            .filter(|t| t.status != "done" && t.links.iter().any(|l| l.kind == "blocks" && l.to == task.id))
            .collect()
    }

    pub fn task_entries(&self, id: &str) -> Vec<&'a TimeEntry> {
        self.time.iter().filter(|e| !id.is_empty() && e.task_id == id).collect()
    }

    pub fn task_minutes(&self, id: &str) -> f64 {
        self.task_entries(id).iter().map(|e| self.entry_minutes(e)).sum()
    }

    /// `taskValue`: su precio cerrado, o lo que valen sus horas.
    pub fn task_value(&self, task: &Task) -> f64 {
        if is_fixed(task) {
            task.value
        } else {
            round2(self.task_entries(&task.id).iter().map(|e| self.entry_value(e)).sum())
        }
    }

    pub fn task_currency(&self, task: &Task) -> String {
        if !task.currency.trim().is_empty() {
            return task.currency.clone();
        }
        self.project(&task.project_id).map_or_else(|| self.currency.clone(), |p| self.project_currency(p))
    }

    /// `taskRate`: la suya o la de su proyecto (o la general, si no tiene proyecto).
    pub fn task_rate(&self, task: &Task) -> f64 {
        if let Some(r) = task.rate {
            return r;
        }
        self.project(&task.project_id).map_or(self.hourly_rate, |p| p.rate)
    }

    /// `billedDocOf`: la factura viva (no anulada) en la que se facturó.
    pub fn billed_doc_of(&self, invoice_id: &str) -> Option<&'a DocRecord> {
        self.doc(invoice_id).filter(|d| d.status != "void")
    }

    /* Horas */

    pub fn elapsed_ms(&self, e: &TimeEntry) -> f64 {
        elapsed_ms(e, self.now_ms)
    }

    /// `entryMinutes`: la que corre cuenta hasta ahora.
    pub fn entry_minutes(&self, e: &TimeEntry) -> f64 {
        if e.running { self.elapsed_ms(e) / 60000.0 } else { e.minutes }
    }

    /// `rateOf`: la suya si se puso a mano; si no, la de su tarea, su proyecto o la general.
    pub fn rate_of(&self, e: &TimeEntry) -> f64 {
        if let Some(r) = e.rate {
            return r;
        }
        if let Some(task) = self.task(&e.task_id) {
            return self.task_rate(task);
        }
        self.project(&e.project_id).map_or(self.hourly_rate, |p| p.rate)
    }

    pub fn entry_currency(&self, e: &TimeEntry) -> String {
        self.project(&e.project_id).map_or_else(|| self.currency.clone(), |p| self.project_currency(p))
    }

    fn on_fixed_task(&self, e: &TimeEntry) -> bool {
        self.task(&e.task_id).is_some_and(is_fixed)
    }

    /// `entryValue`: las no facturables y las de tareas a precio cerrado no suman dinero.
    pub fn entry_value(&self, e: &TimeEntry) -> f64 {
        if !e.billable || self.on_fixed_task(e) {
            return 0.0;
        }
        round2(self.entry_minutes(e) / 60.0 * self.rate_of(e))
    }

    /// `isUnbilled`: terminada, facturable, fuera de tareas a precio cerrado y sin factura viva.
    pub fn is_unbilled(&self, e: &TimeEntry) -> bool {
        !e.running && e.billable && e.minutes > 0.0 && !self.on_fixed_task(e) && self.billed_doc_of(&e.invoice_id).is_none()
    }

    /// El título de una fila de horas (`Horas.jsx:398`): «WEB-3 Portada», la nota o «Sin tarea».
    pub fn entry_title(&self, e: &TimeEntry) -> String {
        match self.task(&e.task_id) {
            Some(t) => format!("{} {}", self.task_key(t), t.title).trim().to_string(),
            None if !e.note.is_empty() => e.note.clone(),
            None => "Sin tarea".into(),
        }
    }

    /// `runningEntry`: el temporizador (solo hay uno).
    pub fn running_entry(&self) -> Option<&'a TimeEntry> {
        self.time.iter().find(|e| e.running)
    }

    /* Cuentas */

    /// `projectStats`.
    pub fn project_stats(&self, p: &Project) -> ProjectStats<'a> {
        let cur = self.project_currency(p);
        let tasks: Vec<&Task> = self.tasks.iter().filter(|t| t.project_id == p.id).collect();
        let done: Vec<&Task> = tasks.iter().copied().filter(|t| t.status == "done").collect();
        let entries: Vec<&TimeEntry> = self.time.iter().filter(|e| e.project_id == p.id).collect();
        let (mut minutes, mut time_value, mut unbilled_minutes, mut unbilled_value) = (0.0, 0.0, 0.0, 0.0);
        for e in &entries {
            let (m, v) = (self.entry_minutes(e), self.entry_value(e));
            minutes += m;
            time_value += v;
            if self.is_unbilled(e) {
                unbilled_minutes += m;
                unbilled_value += v;
            }
        }
        let fixed_done: Vec<&Task> = done.iter().copied().filter(|t| is_fixed(t)).collect();
        let fixed_value: f64 = fixed_done.iter().map(|t| t.value).sum();
        let unbilled_tasks: Vec<&Task> =
            fixed_done.iter().copied().filter(|t| self.billed_doc_of(&t.invoice_id).is_none()).collect();
        unbilled_value += unbilled_tasks.iter().map(|t| t.value).sum::<f64>();
        let earned = round2(time_value + fixed_value);

        let docs: Vec<&DocRecord> = self.docs.iter().filter(|d| !p.id.is_empty() && d.project_id == p.id).collect();
        let invoices: Vec<&DocRecord> = docs.iter().copied().filter(|d| d.doc_type == "invoice" && doc_counts(d)).collect();
        let (mut invoiced, mut paid, mut due, mut skipped) = (0.0, 0.0, 0.0, 0usize);
        for d in &invoices {
            let t = d.totals();
            let Some(total) = in_currency(d, t.total, &cur) else {
                skipped += 1;
                continue;
            };
            invoiced += total;
            // Cada pago con su tasa del día. Lo que pase del total (un pago de más) no cuenta.
            let got: f64 = d.payments.iter().map(|x| payment_in(d, x, &cur).unwrap_or(0.0)).sum();
            paid += if t.paid > t.total { got * t.total / t.paid } else { got };
            due += in_currency(d, t.due, &cur).unwrap_or(0.0);
        }
        let stages_done = p.stages.iter().filter(|s| s.done).count();
        let stages_total = p.stages.len();
        ProjectStats {
            cur,
            tasks,
            done,
            entries,
            docs,
            invoices,
            minutes,
            earned,
            budget: p.budget,
            skipped,
            unbilled_minutes,
            unbilled_tasks,
            stages_done,
            stages_total,
            left: round2(p.budget - earned),
            unbilled_value: round2(unbilled_value),
            invoiced: round2(invoiced),
            paid: round2(paid),
            due: round2(due),
            progress: if stages_total > 0 { stages_done as f64 / stages_total as f64 } else { 0.0 },
        }
    }

    /// `unbilledWork`: lo que falta por facturar de un proyecto en un periodo.
    pub fn unbilled_work(&self, p: &Project, period: &str, today: &str) -> (Vec<&'a TimeEntry>, Vec<&'a Task>) {
        let (from, to) = period_range(period, today);
        let mut entries: Vec<&TimeEntry> = self
            .time
            .iter()
            .filter(|e| {
                e.project_id == p.id
                    && self.is_unbilled(e)
                    && (from.is_empty() || (e.date.as_str() >= from.as_str() && e.date.as_str() <= to.as_str()))
            })
            .collect();
        entries.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.start.cmp(&b.start)));
        let tasks = self
            .tasks
            .iter()
            .filter(|t| {
                t.project_id == p.id && t.status == "done" && is_fixed(t) && self.billed_doc_of(&t.invoice_id).is_none()
            })
            .collect();
        (entries, tasks)
    }

    fn task_title(&self, id: &str) -> String {
        self.task(id).map(|t| t.title.trim().to_string()).unwrap_or_default()
    }

    /// `billLines`: las líneas de la factura: por tarea (`task`), por día (`day`) o una por entrada
    /// (`entry`). Cada tarifa va en su línea.
    pub fn bill_lines(&self, p: &Project, entries: &[&TimeEntry], tasks: &[&Task], group: &str) -> Vec<BillLine> {
        let mut groups: Vec<(String, f64, Vec<&TimeEntry>)> = Vec::new();
        for e in entries {
            let rate = self.rate_of(e);
            let key = match group {
                "entry" => e.id.clone(),
                "day" => format!("{}|{rate}", e.date),
                _ => format!("{}|{rate}", e.task_id),
            };
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.2.push(e),
                None => groups.push((key, rate, vec![e])),
            }
        }
        let mut lines = Vec::new();
        for (_, rate, list) in &groups {
            let first = list[0];
            let minutes: f64 = list.iter().map(|e| e.minutes).sum();
            let notes = unique(list.iter().map(|e| e.note.trim().to_string()));
            let (name, detail) = match group {
                "day" => (
                    format!("Trabajo del {}", date_text_es(&first.date)),
                    unique(list.iter().map(|e| {
                        let t = self.task_title(&e.task_id);
                        if t.is_empty() { e.note.trim().to_string() } else { t }
                    }))
                    .join(" · "),
                ),
                "entry" => {
                    let title = self.task_title(&first.task_id);
                    let note = first.note.trim().to_string();
                    let name = if !title.is_empty() {
                        title.clone()
                    } else if !note.is_empty() {
                        note.clone()
                    } else {
                        format!("Horas de {}", p.name)
                    };
                    let with = if title.is_empty() { String::new() } else { note };
                    let parts = [date_text_es(&first.date), with];
                    (name, parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))
                }
                _ => {
                    let title = self.task_title(&first.task_id);
                    let name = if title.is_empty() {
                        format!("Horas de {}", if p.name.is_empty() { "proyecto" } else { p.name.as_str() })
                    } else {
                        title
                    };
                    let dates: Vec<&str> = list.iter().map(|e| e.date.as_str()).collect();
                    let parts = [range_text(&dates), notes.join(" · ")];
                    (name, parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))
                }
            };
            let description: String = [duration_text(minutes), detail]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
                .chars()
                .take(600)
                .collect();
            lines.push(BillLine { name, description, qty: round2(minutes / 60.0), price: *rate, minutes });
        }
        for t in tasks {
            let title = t.title.trim();
            lines.push(BillLine {
                name: if title.is_empty() { "Tarea".into() } else { title.into() },
                description: "Tarea terminada, a precio cerrado".into(),
                qty: 1.0,
                price: t.value,
                minutes: 0.0,
            });
        }
        lines
    }
}

/* ── Lo que cambia datos (`put` / `remove` de la web) ────────────────── */

/// Lo que se cargó para una operación de Trabajo; `view()` da la `Work` sobre ello.
pub struct WorkData {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub time: Vec<TimeEntry>,
    pub docs: Vec<DocRecord>,
    pub customers: Vec<Customer>,
    pub settings: Settings,
}

impl WorkData {
    pub fn view(&self) -> Work<'_> {
        Work::new(&self.projects, &self.tasks, &self.time, &self.docs, &self.customers, &self.settings)
    }
}

/// Lo que pasó al parar el temporizador.
#[derive(Debug, Clone)]
pub enum TimerStop {
    /// No había ninguno.
    Nothing,
    /// Menos de un minuto: no se guardó.
    TooShort,
    Saved(TimeEntry),
}

impl LocalDb {
    pub fn work_data(&self) -> Result<WorkData> {
        Ok(WorkData {
            projects: self.list_projects()?,
            tasks: self.list_tasks()?,
            time: self.list_time_entries()?,
            docs: self.list_docs()?,
            customers: self.list_customers()?,
            settings: self.load_settings()?,
        })
    }

    /// `ensureKeys` guardando lo que cambió. Devuelve cuántas filas tocó.
    pub fn ensure_work_keys(&self) -> Result<usize> {
        let mut projects = self.list_projects()?;
        let mut tasks = self.list_tasks()?;
        let (cp, ct) = ensure_keys(&mut projects, &mut tasks);
        for &i in &cp {
            self.save_project(projects[i].clone())?;
        }
        for &i in &ct {
            self.save_task(tasks[i].clone())?;
        }
        Ok(cp.len() + ct.len())
    }

    /// Cambia un campo de una fila guardada tal cual (sin pasar por el modelo).
    fn patch_crm_row(&self, tbl: &str, id: &str, key: &str, value: Value) -> Result<()> {
        if let Some(Value::Object(mut row)) = self.get_crm_row(tbl, id)? {
            row.insert(key.into(), value);
            row.insert("updatedAt".into(), json!(now_iso()));
            self.upsert_crm_local(tbl, id, &Value::Object(row))?;
        }
        Ok(())
    }

    /// `removeProject`: con sus tareas y sus horas. Los documentos y las páginas se quedan, sin proyecto.
    pub fn remove_project(&self, id: &str) -> Result<()> {
        if id.is_empty() {
            return Ok(());
        }
        let d = self.work_data()?;
        for t in d.tasks.iter().filter(|t| t.project_id == id) {
            self.delete_crm_local("crm_tasks", &t.id)?;
        }
        for e in d.time.iter().filter(|e| e.project_id == id) {
            self.delete_crm_local("crm_time_entries", &e.id)?;
        }
        for doc in d.docs.iter().filter(|x| x.project_id == id) {
            self.patch_crm_row("crm_docs", &doc.id, "projectId", json!(""))?;
        }
        for pg in self.list_pages()?.iter().filter(|x| x.project_id == id) {
            self.patch_crm_row("crm_pages", &pg.id, "projectId", json!(""))?;
        }
        self.delete_crm_local("crm_projects", id)?;
        Ok(())
    }

    /// `removeTask`: con sus subtareas. Sus horas se quedan en el proyecto, sin tarea.
    pub fn remove_task(&self, id: &str) -> Result<()> {
        let d = self.work_data()?;
        let w = d.view();
        let Some(task) = w.task(id) else { return Ok(()) };
        let gone: BTreeSet<String> = w.family_of(task).iter().map(|t| t.id.clone()).collect();
        // Si la tarea ya estaba guardada, el proyecto lo anota (una nueva y vacía no cuenta).
        if let Some(p) = w.project(&task.project_id)
            && !task.created_at.is_empty()
        {
            let mut p = p.clone();
            let title = task.title.trim();
            let text = format!("Se eliminó la tarea «{}»", if title.is_empty() { "Sin título" } else { title });
            log_project(&mut p, "task-deleted", &text);
            self.save_project(p)?;
        }
        for gid in &gone {
            for e in w.task_entries(gid) {
                let mut e = e.clone();
                e.task_id.clear();
                self.save_time_entry(e)?;
            }
            self.delete_crm_local("crm_tasks", gid)?;
        }
        for t in d.tasks.iter().filter(|t| !gone.contains(&t.id) && t.links.iter().any(|l| gone.contains(&l.to))) {
            let mut t = t.clone();
            t.links.retain(|l| !gone.contains(&l.to));
            self.save_task(t)?;
        }
        Ok(())
    }

    /// `moveTask`: cambia de proyecto la tarea y sus subtareas. Su clave nueva sigue a las viejas.
    pub fn move_task(&self, id: &str, project_id: &str) -> Result<()> {
        use crate::spaces::Spaced;
        let mut d = self.work_data()?;
        // El espacio del proyecto nuevo va con la tarea y sus horas (las reglas del servidor lo miran).
        let space = self.list_projects()?.iter().find(|p| p.id == project_id).map(Spaced::space_id).unwrap_or_default();
        let family: Vec<String> = {
            let w = d.view();
            let Some(task) = w.task(id) else { return Ok(()) };
            w.family_of(task).iter().map(|t| t.id.clone()).collect()
        };
        for fid in family {
            let Some(i) = d.tasks.iter().position(|t| t.id == fid) else { continue };
            if d.tasks[i].project_id == project_id {
                continue;
            }
            let (old, num, entries) = {
                let w = d.view();
                let t = &d.tasks[i];
                let entries: Vec<TimeEntry> = w
                    .task_entries(&t.id)
                    .into_iter()
                    .filter(|e| w.billed_doc_of(&e.invoice_id).is_none())
                    .cloned()
                    .collect();
                (w.task_key(t), w.next_num(project_id), entries)
            };
            let t = &mut d.tasks[i];
            t.project_id = project_id.into();
            t.num = num;
            if !old.is_empty() {
                let mut keys = unique(t.old_keys.iter().cloned().chain(std::iter::once(old)));
                let extra = keys.len().saturating_sub(10);
                keys.drain(..extra);
                t.old_keys = keys;
            }
            if !space.is_empty() {
                t.set_space_id(&space);
            }
            for mut e in entries {
                e.project_id = project_id.into();
                if !space.is_empty() {
                    e.set_space_id(&space);
                }
                self.save_time_entry(e)?;
            }
            let saved = self.save_task(d.tasks[i].clone())?;
            d.tasks[i] = saved;
        }
        Ok(())
    }

    /// `addRelation`: `kind` es `blocks`, `blockedBy`, `related` o `duplicate`.
    pub fn add_relation(&self, task_id: &str, kind: &str, other_id: &str) -> Result<()> {
        if task_id == other_id {
            return Ok(());
        }
        let d = self.work_data()?;
        let w = d.view();
        let (Some(task), Some(other)) = (w.task(task_id), w.task(other_id)) else { return Ok(()) };
        let (owner, link_type, to) =
            if kind == "blockedBy" { (other, "blocks", task.id.clone()) } else { (task, kind, other.id.clone()) };
        if w.relations_of(task).iter().any(|r| r.other.id == other.id && r.link.kind == link_type) {
            return Ok(());
        }
        let mut owner = owner.clone();
        owner.links.push(TaskLink { id: uid(), kind: link_type.into(), to, ..Default::default() });
        self.save_task(owner)?;
        Ok(())
    }

    /// `removeRelation`.
    pub fn remove_relation(&self, owner_id: &str, link_id: &str) -> Result<()> {
        if let Some(mut owner) = self.list_tasks()?.into_iter().find(|t| t.id == owner_id) {
            owner.links.retain(|l| l.id != link_id);
            self.save_task(owner)?;
        }
        Ok(())
    }

    fn running_time_entry(&self) -> Result<Option<TimeEntry>> {
        Ok(self.list_time_entries()?.into_iter().find(|e| e.running))
    }

    /// `startTimer`: para el que hubiera (guardándolo) y arranca uno nuevo. Devuelve el nuevo y lo
    /// que se guardó del anterior («Se guardaron 25 min de lo anterior.»).
    pub fn start_timer(&self, project_id: &str, task_id: &str, note: &str) -> Result<(TimeEntry, Option<TimeEntry>)> {
        let saved = match self.stop_timer()? {
            TimerStop::Saved(e) => Some(e),
            _ => None,
        };
        let now = now_iso();
        let mut entry = new_entry(project_id, task_id, "", 0.0, note);
        entry.start = now.clone();
        entry.running = true;
        entry.resumed_at = now;
        Ok((self.save_time_entry(entry)?, saved))
    }

    /// `pauseTimer`.
    pub fn pause_timer(&self) -> Result<()> {
        if let Some(mut e) = self.running_time_entry()?
            && !e.resumed_at.is_empty()
        {
            e.acc_ms = elapsed_ms(&e, now_ms());
            e.resumed_at.clear();
            self.save_time_entry(e)?;
        }
        Ok(())
    }

    /// `resumeTimer`.
    pub fn resume_timer(&self) -> Result<()> {
        if let Some(mut e) = self.running_time_entry()?
            && e.resumed_at.is_empty()
        {
            e.resumed_at = now_iso();
            self.save_time_entry(e)?;
        }
        Ok(())
    }

    /// `stopTimer`: para el temporizador y guarda lo hecho. Menos de un minuto no se guarda.
    pub fn stop_timer(&self) -> Result<TimerStop> {
        let Some(mut e) = self.running_time_entry()? else { return Ok(TimerStop::Nothing) };
        let ms = elapsed_ms(&e, now_ms());
        if ms < 60000.0 {
            self.delete_crm_local("crm_time_entries", &e.id)?;
            return Ok(TimerStop::TooShort);
        }
        e.running = false;
        e.end = now_iso();
        e.minutes = (ms / 60000.0).round();
        e.acc_ms = 0.0;
        e.resumed_at.clear();
        Ok(TimerStop::Saved(self.save_time_entry(e)?))
    }

    /// `discardTimer`.
    pub fn discard_timer(&self) -> Result<()> {
        if let Some(e) = self.running_time_entry()? {
            self.delete_crm_local("crm_time_entries", &e.id)?;
        }
        Ok(())
    }

    /// `billWork`: crea la factura con lo elegido y lo marca como facturado en ella.
    pub fn bill_work(&self, project_id: &str, entry_ids: &[String], task_ids: &[String], group: &str) -> Result<Option<DocRecord>> {
        let d = self.work_data()?;
        let w = d.view();
        let Some(p) = w.project(project_id) else { return Ok(None) };
        let entries: Vec<&TimeEntry> = d.time.iter().filter(|e| entry_ids.contains(&e.id)).collect();
        let tasks: Vec<&Task> = d.tasks.iter().filter(|t| task_ids.contains(&t.id)).collect();
        if entries.is_empty() && tasks.is_empty() {
            return Ok(None);
        }
        let templates = self.list_pay_templates()?;
        let mut doc = editor::new_doc("invoice", w.customer_of(p), &d.settings, &templates);
        doc["currency"] = json!(w.project_currency(p));
        doc["projectId"] = json!(p.id);
        doc["items"] = Value::Array(
            w.bill_lines(p, &entries, &tasks, group)
                .into_iter()
                .map(|l| json!({ "id": uid(), "name": l.name, "description": l.description, "qty": l.qty, "price": l.price }))
                .collect(),
        );
        let saved = self.save_doc_value(&doc)?;
        for e in entries {
            let mut e = e.clone();
            e.invoice_id = saved.id.clone();
            self.save_time_entry(e)?;
        }
        for t in tasks {
            let mut t = t.clone();
            t.invoice_id = saved.id.clone();
            self.save_task(t)?;
        }
        Ok(Some(saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(rate: f64) -> Settings {
        let mut s = editor::default_settings();
        s.insert("hourlyRate".into(), json!(rate));
        s
    }

    fn project(id: &str, name: &str, code: &str, rate: f64) -> Project {
        Project { id: id.into(), name: name.into(), code: code.into(), rate, currency: "USD".into(), ..Default::default() }
    }

    fn task(id: &str, project_id: &str, num: u64) -> Task {
        Task { id: id.into(), project_id: project_id.into(), num, status: "todo".into(), ..Default::default() }
    }

    fn entry(id: &str, project_id: &str, task_id: &str, date: &str, minutes: f64) -> TimeEntry {
        TimeEntry {
            id: id.into(),
            project_id: project_id.into(),
            task_id: task_id.into(),
            date: date.into(),
            minutes,
            ..Default::default()
        }
    }

    #[test]
    fn hours_never_read_minus_zero() {
        assert_eq!([[].iter().sum::<f64>(), 90.0, 720.0, 4.0, f64::NAN].map(hours_text), ["0 h", "1,5 h", "12 h", "0,1 h", "0 h"]);
    }

    #[test]
    fn codes_follow_code_from() {
        let none = BTreeSet::new();
        assert_eq!(code_from("Café Ávila Roasters", &none), "CAR");
        assert_eq!(code_from("Tienda de la Esquina", &none), "TE");
        assert_eq!(code_from("web", &none), "WEB");
        assert_eq!(code_from("", &none), "PRY");
        assert_eq!(code_from("2026", &none), "P202");
        assert_eq!(code_from("Tarjetas", &none), "TA");
        assert_eq!(code_from("de la", &none), "DL");
        let taken: BTreeSet<String> = ["WEB".to_string(), "WEB2".to_string()].into();
        assert_eq!(code_from("Web", &taken), "WEB3");
        assert_eq!(clean_code("we-b ñu 12345"), "WEBNU1");
        assert_eq!(plain("Ñandú Él"), "NANDU EL");
    }

    #[test]
    fn keys_numbers_and_old_keys_follow_the_web() {
        let mut projects = vec![project("p1", "Sitio web", "WEB", 0.0), project("p2", "Rebranding", "", 0.0)];
        let mut tasks = vec![task("a", "p1", 3), task("b", "p1", 0), task("c", "", 0), task("d", "p1", 0)];
        tasks[1].created_at = "2026-12-02".into();
        tasks[3].created_at = "2026-12-01".into();
        tasks[2].old_keys = vec!["WEB-9".into()];
        let (cp, ct) = ensure_keys(&mut projects, &mut tasks);
        assert_eq!(cp, vec![1]);
        assert_eq!(projects[1].code, "REB");
        assert_eq!((tasks[3].num, tasks[1].num, tasks[2].num), (4, 5, 1));
        assert_eq!(ct.len(), 3);

        let s = settings(0.0);
        let w = Work::new(&projects, &tasks, &[], &[], &[], &s);
        assert_eq!(w.task_key(&tasks[0]), "WEB-3");
        assert_eq!(w.task_key(&tasks[2]), "TAR-1");
        // Como texto, para pegarla en un chat: la clave y el título (o «Sin título»).
        let titled = Task { title: "  Diseñar el logo ".into(), ..tasks[0].clone() };
        assert_eq!(w.task_line(&titled), "WEB-3 · Diseñar el logo");
        assert_eq!(w.task_line(&tasks[2]), "TAR-1 · Sin título");
        assert_eq!(w.task_line(&Task { title: "Suelta".into(), ..Default::default() }), "Suelta");
        // El 9 de una tarea que se fue de WEB no se reutiliza.
        assert_eq!(w.next_num("p1"), 10);
        assert_eq!(w.next_num(""), 2);
        assert_eq!(w.find_task_by_key("web-3").map(|t| t.id.as_str()), Some("a"));
        assert_eq!(w.find_task_by_key("WEB-9").map(|t| t.id.as_str()), Some("c"));
        assert_eq!(w.find_task_by_key("WEB-009").map(|t| t.id.as_str()), Some("c"));
        assert!(w.find_task_by_key("3WEB-1").is_none());
        assert!(w.find_task_by_key("WEB-123456").is_none());
        let taken = w.taken_codes("p2");
        assert!(taken.contains("WEB") && !taken.contains("REB"));
    }

    #[test]
    fn stages_and_status_follow_toggle_stage() {
        let s = settings(40.0);
        let mut p = new_project(None, &s);
        assert_eq!((p.status.as_str(), p.rate, p.stages.len()), ("pending", 40.0, 4));
        toggle_stage(&mut p, 1);
        assert_eq!(p.stages.iter().filter(|s| s.done).count(), 2);
        assert_eq!(p.status, "active");
        assert!(!p.stages[0].done_at.is_empty());
        toggle_stage(&mut p, 0);
        assert_eq!(p.stages.iter().filter(|s| s.done).count(), 0);
        assert_eq!(p.status, "active");
        for i in 0..4 {
            if !p.stages[i].done {
                toggle_stage(&mut p, 3);
            }
        }
        assert_eq!(p.status, "completed");
        toggle_stage(&mut p, 0);
        assert_eq!(p.status, "pending");
        assert_eq!(p.log.len(), 3);
        assert_eq!(p.log[0]["text"], "Pasó a «Pendiente»");
        set_project_status(&mut p, "paused");
        toggle_stage(&mut p, 3);
        assert_eq!(p.status, "paused");
        set_project_status(&mut p, "completed");
        assert!(p.stages.iter().all(|s| s.done));
        toggle_stage(&mut p, 9);
    }

    #[test]
    fn rates_values_and_unbilled_follow_rate_of() {
        let projects = vec![project("p1", "Sitio", "WEB", 50.0)];
        let mut fixed = task("tf", "p1", 1);
        fixed.value = 300.0;
        fixed.status = "done".into();
        let mut own = task("to", "p1", 2);
        own.rate = Some(80.0);
        let tasks = vec![fixed, own, task("tp", "", 3)];
        let mut manual = entry("e3", "p1", "", "2026-12-03", 60.0);
        manual.rate = Some(10.0);
        let mut not_billable = entry("e4", "p1", "", "2026-12-04", 60.0);
        not_billable.billable = false;
        let mut billed = entry("e5", "p1", "", "2026-12-05", 60.0);
        billed.invoice_id = "d1".into();
        let mut voided = entry("e6", "p1", "", "2026-12-06", 30.0);
        voided.invoice_id = "d2".into();
        let time = vec![
            entry("e1", "p1", "to", "2026-12-01", 90.0),
            entry("e2", "p1", "tf", "2026-12-02", 120.0),
            manual,
            not_billable,
            billed,
            voided,
            entry("e7", "", "tp", "2026-12-07", 60.0),
        ];
        let docs = vec![
            DocRecord { id: "d1".into(), doc_type: "invoice".into(), status: "sent".into(), ..Default::default() },
            DocRecord { id: "d2".into(), doc_type: "invoice".into(), status: "void".into(), ..Default::default() },
        ];
        let s = settings(25.0);
        let w = Work::new(&projects, &tasks, &time, &docs, &[], &s);
        assert_eq!(w.rate_of(&time[0]), 80.0);
        assert_eq!(w.entry_value(&time[0]), 120.0);
        assert_eq!(w.entry_value(&time[1]), 0.0, "horas de una tarea a precio cerrado");
        assert_eq!(w.rate_of(&time[2]), 10.0);
        assert_eq!(w.entry_value(&time[3]), 0.0);
        assert_eq!(w.rate_of(&time[6]), 25.0, "tarea sin proyecto: la general");
        let unbilled: Vec<&str> = time.iter().filter(|e| w.is_unbilled(e)).map(|e| e.id.as_str()).collect();
        assert_eq!(unbilled, vec!["e1", "e3", "e6", "e7"]);
        assert_eq!(w.task_value(&tasks[0]), 300.0);
        assert_eq!(w.task_value(&tasks[1]), 120.0);
        assert_eq!(w.task_minutes("to"), 90.0);

        let st = w.project_stats(&projects[0]);
        assert_eq!(st.minutes, 90.0 + 120.0 + 60.0 + 60.0 + 60.0 + 30.0);
        // 120 (e1) + 10 (e3) + 50 (e5) + 25 (e6) + 300 de la tarea cerrada.
        assert_eq!(st.earned, 505.0);
        assert_eq!(st.unbilled_value, 120.0 + 10.0 + 25.0 + 300.0);
        assert_eq!(st.unbilled_minutes, 90.0 + 60.0 + 30.0);
        assert_eq!(st.done.len(), 1);
        assert_eq!(st.unbilled_tasks.len(), 1);

        let (entries, tasks_due) = w.unbilled_work(&projects[0], "all", "2026-12-07");
        assert_eq!(entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["e1", "e3", "e6"]);
        assert_eq!(tasks_due.len(), 1);
        let (entries, _) = w.unbilled_work(&projects[0], "7d", "2026-12-07");
        assert_eq!(entries.len(), 3);
    }

    #[test]
    fn durations_parse_like_parse_duration() {
        let d = |t: &str| parse_duration(t);
        assert_eq!(d("1:30"), Some(90.0));
        assert_eq!(d("0:05"), Some(5.0));
        assert_eq!(d("1:300"), None);
        assert_eq!(d("90 min"), Some(90.0));
        assert_eq!(d("90min"), Some(90.0));
        assert_eq!(d("45 minutos"), Some(45.0));
        assert_eq!(d("2 h"), Some(120.0));
        assert_eq!(d("2 horas"), Some(120.0));
        assert_eq!(d("1,5 h"), Some(90.0));
        assert_eq!(d("1.25hrs"), Some(75.0));
        assert_eq!(d("1h 30m"), Some(90.0));
        assert_eq!(d("1h30min"), Some(90.0));
        assert_eq!(d("  2 H  "), Some(120.0));
        assert_eq!(d("1,5"), Some(90.0));
        assert_eq!(d("3"), Some(180.0));
        assert_eq!(d("1h 30"), None);
        assert_eq!(d("2hs"), None);
        assert_eq!(d("h"), None);
        assert_eq!(d(""), None);
        assert_eq!(d("abc"), None);
    }

    #[test]
    fn running_entries_count_until_now() {
        let mut e = entry("r", "", "", "2026-12-07", 0.0);
        e.running = true;
        e.acc_ms = 120_000.0;
        e.resumed_at = "2026-12-07T10:00:00.000Z".into();
        let now = iso_ms("2026-12-07T10:01:30.000Z").unwrap();
        assert_eq!(elapsed_ms(&e, now), 210_000.0);
        e.resumed_at.clear();
        assert_eq!(elapsed_ms(&e, now), 120_000.0);
        assert_eq!(clock_text(249_000.0), "04:09");
        assert_eq!(clock_text(3_723_000.0), "1:02:03");
        assert_eq!(clock_text(-5.0), "00:00");
        assert_eq!(duration_text(150.0), "2 h 30 min");
        assert_eq!(duration_text(120.0), "2 h");
        assert_eq!(duration_text(45.4), "45 min");
        assert_eq!(duration_text(0.0), "0 min");
    }

    #[test]
    fn periods_match_period_range() {
        let r = |p: &str| period_range(p, "2026-03-04");
        assert_eq!(r("month"), ("2026-03-01".into(), "2026-03-04".into()));
        assert_eq!(r("last"), ("2026-02-01".into(), "2026-02-28".into()));
        assert_eq!(r("7d"), ("2026-02-26".into(), "2026-03-04".into()));
        assert_eq!(r("30d"), ("2026-02-03".into(), "2026-03-04".into()));
        // 4 de marzo de 2026 es miércoles: la semana empezó el lunes 2.
        assert_eq!(r("week"), ("2026-03-02".into(), "2026-03-04".into()));
        assert_eq!(r("all"), (String::new(), String::new()));
        assert_eq!(period_range("last", "2026-01-15"), ("2025-12-01".into(), "2025-12-31".into()));
    }

    #[test]
    fn bill_lines_group_like_the_web() {
        let projects = vec![project("p1", "Sitio", "WEB", 50.0)];
        let mut t1 = task("t1", "p1", 1);
        t1.title = " Diseño ".into();
        let mut fixed = task("tf", "p1", 2);
        fixed.title = "Logo".into();
        fixed.value = 200.0;
        let tasks = vec![t1, fixed];
        let mut e1 = entry("e1", "p1", "t1", "2026-12-02", 90.0);
        e1.note = "Bocetos".into();
        let mut e2 = entry("e2", "p1", "t1", "2026-12-01", 30.0);
        e2.note = "Bocetos".into();
        let mut e3 = entry("e3", "p1", "", "2026-12-01", 60.0);
        e3.note = "Llamada".into();
        let mut e4 = entry("e4", "p1", "t1", "2026-12-03", 60.0);
        e4.rate = Some(70.0);
        let time = vec![e1, e2, e3, e4];
        let s = settings(0.0);
        let w = Work::new(&projects, &tasks, &time, &[], &[], &s);
        let entries: Vec<&TimeEntry> = time.iter().collect();
        let fixed: Vec<&Task> = vec![&tasks[1]];

        let by_task = w.bill_lines(&projects[0], &entries, &fixed, "task");
        assert_eq!(by_task.len(), 4);
        assert_eq!(by_task[0].name, "Diseño");
        assert_eq!(by_task[0].description, "2 h · del 1 dic al 2 dic 2026 · Bocetos");
        assert_eq!((by_task[0].qty, by_task[0].price), (2.0, 50.0));
        assert_eq!(range_text(&["2026-12-07", "2026-12-07"]), "7 dic 2026");
        assert_eq!(by_task[1].name, "Horas de Sitio");
        assert_eq!(by_task[1].description, "1 h · 1 dic 2026 · Llamada");
        assert_eq!((by_task[2].price, by_task[2].qty), (70.0, 1.0));
        assert_eq!(by_task[3].name, "Logo");
        assert_eq!(by_task[3].description, "Tarea terminada, a precio cerrado");
        assert_eq!((by_task[3].qty, by_task[3].price), (1.0, 200.0));

        let by_day = w.bill_lines(&projects[0], &entries, &[], "day");
        assert_eq!(by_day.len(), 3);
        assert_eq!(by_day[0].name, "Trabajo del 2 dic 2026");
        assert_eq!(by_day[1].name, "Trabajo del 1 dic 2026");
        assert_eq!(by_day[1].description, "1 h 30 min · Diseño · Llamada");

        let by_entry = w.bill_lines(&projects[0], &entries, &[], "entry");
        assert_eq!(by_entry.len(), 4);
        assert_eq!(by_entry[0].description, "1 h 30 min · 2 dic 2026 · Bocetos");
        assert_eq!(by_entry[2].name, "Llamada");
        assert_eq!(by_entry[2].description, "1 h · 1 dic 2026");
    }

    #[test]
    fn relations_read_from_both_tasks() {
        let mut a = task("a", "", 1);
        a.links = vec![TaskLink { id: "l1".into(), kind: "blocks".into(), to: "b".into(), ..Default::default() }];
        let mut done = task("c", "", 3);
        done.status = "done".into();
        done.links = vec![TaskLink { id: "l2".into(), kind: "blocks".into(), to: "b".into(), ..Default::default() }];
        let tasks = vec![a, task("b", "", 2), done];
        let s = settings(0.0);
        let w = Work::new(&[], &tasks, &[], &[], &[], &s);
        let from_a = w.relations_of(&tasks[0]);
        assert_eq!((from_a.len(), from_a[0].label, from_a[0].other.id.as_str()), (1, "Bloquea a", "b"));
        let from_b = w.relations_of(&tasks[1]);
        assert_eq!(from_b.len(), 2);
        assert_eq!((from_b[0].label, from_b[0].owner.id.as_str()), ("Bloqueada por", "a"));
        assert_eq!(w.blockers_of(&tasks[1]).len(), 1, "una tarea hecha ya no bloquea");
    }

    #[test]
    fn task_status_goes_to_the_end_of_its_column() {
        let mut a = task("a", "", 1);
        a.order = 7.0;
        let mut b = task("b", "", 2);
        b.status = "doing".into();
        b.order = 3.0;
        let tasks = vec![a.clone(), b];
        set_task_status(&mut a, "doing", &tasks);
        assert_eq!((a.status.as_str(), a.order), ("doing", 8.0));
        assert!(a.done_at.is_empty());
        set_task_status(&mut a, "done", &tasks);
        assert!(!a.done_at.is_empty());
        let s = settings(0.0);
        let w = Work::new(&[], &tasks, &[], &[], &[], &s);
        let t = w.new_task("", "doing", "");
        assert_eq!((t.num, t.order, t.status.as_str()), (3, 4.0, "doing"));
    }

    #[test]
    fn old_desktop_rows_read_with_web_fields() {
        let db = LocalDb::open_in_memory().expect("db");
        db.upsert_crm_local("crm_projects", "p", &json!({ "id": "p", "name": "Viejo", "hourlyRate": 45, "stages": null }))
            .expect("project");
        db.upsert_crm_local(
            "crm_time_entries",
            "e",
            &json!({ "id": "e", "projectId": "p", "description": "Diseño", "minutes": "90", "billedDocId": "d9" }),
        )
        .expect("entry");
        db.upsert_crm_local("crm_time_entries", "n", &json!({ "id": "n", "billable": null, "rate": "" })).expect("null");
        db.upsert_crm_local("crm_time_entries", "f", &json!({ "id": "f", "billable": false, "rate": 30 })).expect("false");
        db.upsert_crm_local("crm_tasks", "t", &json!({ "id": "t", "num": "4", "rate": null, "value": "120", "cover": null }))
            .expect("task");
        let d = db.work_data().expect("data");
        let p = &d.projects[0];
        assert_eq!((p.rate, p.stages.len()), (45.0, 0));
        assert!(!p.extra.contains_key("hourlyRate"));
        let e = d.time.iter().find(|e| e.id == "e").expect("e");
        assert_eq!((e.note.as_str(), e.minutes, e.invoice_id.as_str(), e.billable), ("Diseño", 90.0, "d9", true));
        let n = d.time.iter().find(|e| e.id == "n").expect("n");
        assert!(n.billable && n.rate.is_none());
        let f = d.time.iter().find(|e| e.id == "f").expect("f");
        assert!(!f.billable && f.rate == Some(30.0));
        let t = &d.tasks[0];
        assert_eq!((t.num, t.value, t.rate), (4, 120.0, None));
        let back = serde_json::to_value(t).expect("json");
        assert!(back["cover"].is_null() && back.get("cover").is_some(), "lo que el escritorio no usa vuelve intacto");
        assert!(back["rate"].is_null());
        let saved = serde_json::to_value(db.save_time_entry(e.clone()).expect("save")).expect("json");
        assert_eq!((saved["note"].as_str(), saved["invoiceId"].as_str()), (Some("Diseño"), Some("d9")));
        assert!(saved.get("description").is_none() && saved.get("billedDocId").is_none());
    }

    #[test]
    fn store_moves_removes_times_and_bills_work() {
        let db = LocalDb::open_in_memory().expect("db");
        let web = db.save_project(project("", "Sitio web", "WEB", 50.0)).expect("p1");
        let other = db.save_project(project("", "Rebranding", "REB", 40.0)).expect("p2");
        let mut parent = task("", &web.id, 1);
        parent.title = "Portada".into();
        let parent = db.save_task(parent).expect("t1");
        let mut child = task("", &web.id, 2);
        child.parent_id = parent.id.clone();
        let child = db.save_task(child).expect("t2");
        let mut blocker = task("", &other.id, 1);
        blocker.links = vec![TaskLink { id: "l".into(), kind: "blocks".into(), to: child.id.clone(), ..Default::default() }];
        let blocker = db.save_task(blocker).expect("t3");
        let worked = db.save_time_entry(entry("", &web.id, &child.id, "2026-12-01", 90.0)).expect("e1");

        db.move_task(&parent.id, &other.id).expect("move");
        let d = db.work_data().expect("data");
        let w = d.view();
        let moved = w.task(&parent.id).expect("moved");
        assert_eq!((moved.project_id.as_str(), w.task_key(moved).as_str()), (other.id.as_str(), "REB-2"));
        assert_eq!(moved.old_keys, vec!["WEB-1".to_string()]);
        assert_eq!(w.task_key(w.task(&child.id).expect("child")), "REB-3");
        assert_eq!(w.find_task_by_key("WEB-2").map(|t| t.id.clone()), Some(child.id.clone()));
        assert_eq!(d.time.iter().find(|e| e.id == worked.id).expect("e").project_id, other.id);

        let (first, before) = db.start_timer(&other.id, "", "Llamada").expect("start");
        assert!(first.running && before.is_none());
        db.pause_timer().expect("pause");
        let paused = db.work_data().expect("d").time.into_iter().find(|e| e.running).expect("running");
        assert!(paused.resumed_at.is_empty());
        db.resume_timer().expect("resume");
        assert!(matches!(db.stop_timer().expect("stop"), TimerStop::TooShort));
        assert!(matches!(db.stop_timer().expect("stop"), TimerStop::Nothing));

        let d = db.work_data().expect("d");
        let w = d.view();
        let p = w.project(&other.id).expect("p");
        let (entries, tasks) = w.unbilled_work(p, "all", "2026-12-07");
        let ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
        let doc = db.bill_work(&other.id, &ids, &[], "task").expect("bill").expect("doc");
        assert!(tasks.is_empty());
        assert_eq!((doc.doc_type.as_str(), doc.status.as_str(), doc.project_id.as_str()), ("invoice", "draft", other.id.as_str()));
        assert_eq!(doc.items.len(), 1);
        assert_eq!((doc.items[0].qty, doc.items[0].price), (1.5, 40.0));
        let d = db.work_data().expect("d");
        let w = d.view();
        assert!(d.time.iter().all(|e| !w.is_unbilled(e)));

        db.remove_task(&parent.id).expect("remove");
        let d = db.work_data().expect("d");
        assert!(d.tasks.iter().all(|t| t.id != parent.id && t.id != child.id));
        assert!(d.tasks.iter().find(|t| t.id == blocker.id).expect("blocker").links.is_empty());
        assert!(d.time.iter().find(|e| e.id == worked.id).expect("e").task_id.is_empty());
        let log = &d.projects.iter().find(|p| p.id == other.id).expect("p").log;
        assert_eq!(log[0]["text"], "Se eliminó la tarea «Portada»");

        db.remove_project(&other.id).expect("remove project");
        let d = db.work_data().expect("d");
        assert!(d.projects.iter().all(|p| p.id != other.id));
        assert!(d.time.is_empty() && d.tasks.is_empty());
        assert!(d.docs.iter().all(|x| x.project_id.is_empty()));
    }
}
