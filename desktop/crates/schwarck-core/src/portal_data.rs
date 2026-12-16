//! Lo de cada portal que el estudio crea y lleva desde el escritorio: el calendario de
//! publicaciones, las peticiones y lo que entregan, el tablón, el reporte del día, los recursos,
//! las reuniones, las cifras del mes, los leads y las plantillas.
//!
//! Las filas se arman igual que en la app del teléfono (`mobile/src/lib/portal-store.tsx`), para
//! que el cliente vea lo mismo venga de donde venga, y se comprueban con las mismas reglas que la
//! base (`CHECK` de cada tabla), para avisar en español antes de enviar. Quién ve qué lo decide la
//! base: el estudio entra como administrador y cada cliente solo lee lo de sus portales, según sus
//! permisos (las reglas por fila de cada tabla `portal_*`).

use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveTime};
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::portal::str_of;

/* ── Valores que admite la base, con su nombre ─────────────────────────── */

pub type Choice = (&'static str, &'static str);

/// `portal_content.status`.
pub const CONTENT_STATUS: [Choice; 6] =
    [("idea", "Idea"), ("production", "Producción"), ("review", "Por aprobar"), ("approved", "Aprobada"), ("scheduled", "Programada"), ("published", "Publicada")];
/// `portal_content.channel` y `channels`.
pub const CHANNELS: [Choice; 8] =
    [("instagram", "Instagram"), ("facebook", "Facebook"), ("tiktok", "TikTok"), ("youtube", "YouTube"), ("linkedin", "LinkedIn"), ("web", "Web"), ("email", "Correo"), ("otro", "Otra")];
/// `portal_content.format`.
pub const FORMATS: [Choice; 7] =
    [("post", "Post"), ("carrusel", "Carrusel"), ("reel", "Reel"), ("historia", "Historia"), ("video", "Vídeo"), ("articulo", "Artículo"), ("otro", "Otro")];
/// `portal_content.funnel`: el papel de la pieza en el embudo.
pub const FUNNELS: [Choice; 4] = [("atraccion", "Atracción"), ("autoridad", "Autoridad"), ("conversion", "Conversión"), ("comunidad", "Comunidad")];
/// `portal_content.client_verdict`.
pub const VERDICTS: [Choice; 3] = [("approved", "Aprobada por el cliente"), ("changes", "Pide cambios"), ("rejected", "Rechazada")];

/// `portal_tasks.status`, como las pestañas del teléfono.
pub const TASK_STATUS: [Choice; 3] = [("pending", "Por hacer"), ("submitted", "En revisión"), ("done", "Revisada")];
/// `portal_tasks.expects`: qué tiene que mandar el cliente.
pub const TASK_EXPECTS: [Choice; 5] =
    [("file", "Un archivo"), ("link", "Un enlace"), ("text", "Un texto"), ("any", "Lo que sea"), ("none", "Nada: solo marcarla")];
pub const TASK_PRIORITY: [Choice; 3] = [("high", "Urgente"), ("normal", "Normal"), ("low", "Sin prisa")];

/// `portal_posts.kind`.
pub const POST_KINDS: [Choice; 5] = [("announcement", "Aviso"), ("update", "Avance"), ("delivery", "Entrega"), ("milestone", "Hito"), ("report", "Resultados")];
/// `portal_work.status`.
pub const WORK_STATUS: [Choice; 3] = [("planned", "Planificada"), ("doing", "En curso"), ("done", "Hecha")];
/// `portal_resources.kind`.
pub const RESOURCE_KINDS: [Choice; 5] = [("link", "Enlace"), ("doc", "Documento"), ("video", "Vídeo"), ("image", "Fotos"), ("file", "Archivo")];

/// `portal_meetings.mode`.
pub const MEETING_MODES: [Choice; 3] = [("video", "Videollamada"), ("call", "Llamada"), ("in_person", "En persona")];
/// `portal_meetings.status`.
pub const MEETING_STATUS: [Choice; 5] =
    [("requested", "Pedida"), ("confirmed", "Confirmada"), ("done", "Hecha"), ("cancelled", "Cancelada"), ("declined", "Rechazada")];

/// `portal_leads.stage`.
pub const LEAD_STAGES: [Choice; 6] =
    [("nuevo", "Nuevo"), ("contactado", "Contactado"), ("calificado", "Calificado"), ("propuesta", "Propuesta"), ("ganado", "Ganado"), ("perdido", "Perdido")];
/// `portal_leads.source`.
pub const LEAD_SOURCES: [Choice; 8] = [
    ("instagram", "Instagram"),
    ("facebook", "Facebook"),
    ("tiktok", "TikTok"),
    ("whatsapp", "WhatsApp"),
    ("web", "Web"),
    ("google", "Google"),
    ("referido", "Referido"),
    ("otro", "Otro"),
];
/// `portal_metrics.channel`: «total» y una por red.
pub const METRIC_CHANNELS: [Choice; 10] = [
    ("total", "Total del mes"),
    ("instagram", "Instagram"),
    ("facebook", "Facebook"),
    ("tiktok", "TikTok"),
    ("youtube", "YouTube"),
    ("linkedin", "LinkedIn"),
    ("web", "Web"),
    ("google", "Google"),
    ("email", "Correo"),
    ("otro", "Otra"),
];
/// Las cifras de un mes: (columna, nombre, ¿con decimales?).
pub const METRIC_FIELDS: [(&str, &str, bool); 10] = [
    ("reach", "Alcance", false),
    ("impressions", "Impresiones", false),
    ("engagement", "Interacciones", false),
    ("followers", "Seguidores", false),
    ("new_followers", "Seguidores nuevos", false),
    ("clicks", "Clics", false),
    ("leads", "Leads", false),
    ("posts", "Publicaciones", false),
    ("sales", "Ventas", true),
    ("spend", "Inversión", true),
];

/// El nombre de un valor, o el propio valor si no está en la lista.
pub fn label_of<'a>(list: &[Choice], key: &'a str) -> &'a str
where
    'static: 'a,
{
    list.iter().find(|(k, _)| *k == key).map(|(_, l)| *l).unwrap_or(key)
}

fn allowed(list: &[Choice], key: &str) -> bool {
    list.iter().any(|(k, _)| *k == key)
}

/* ── Lectura de filas ──────────────────────────────────────────────────── */

fn s(row: &Value, k: &str) -> String {
    str_of(row, k).to_string()
}

fn num(row: &Value, k: &str) -> Option<f64> {
    match row.get(k) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(t)) => t.parse().ok(),
        _ => None,
    }
}

fn list(row: &Value, k: &str) -> Vec<String> {
    row.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// Una publicación del calendario del cliente (`portal_content`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContentItem {
    pub id: String,
    pub title: String,
    pub date: String,
    /// `HH:MM` (la base guarda `HH:MM:SS`).
    pub time: String,
    pub channels: Vec<String>,
    pub format: String,
    pub status: String,
    pub funnel: String,
    pub pillar: String,
    pub objective: String,
    pub cta: String,
    pub caption: String,
    pub hashtags: String,
    pub script: String,
    pub duration: String,
    pub campaign: String,
    pub notes: String,
    pub link: String,
    pub origin: String,
    pub verdict: String,
    pub verdict_name: String,
    pub verdict_note: String,
    pub verdict_at: String,
    pub crm_post_id: String,
    pub image_url: String,
    pub created_at: String,
    pub row: Value,
}

impl ContentItem {
    pub fn from_row(row: &Value) -> Self {
        let mut channels = list(row, "channels");
        if channels.is_empty() && !str_of(row, "channel").is_empty() {
            channels.push(s(row, "channel"));
        }
        Self {
            id: s(row, "id"),
            title: s(row, "title"),
            date: s(row, "date"),
            time: str_of(row, "time").chars().take(5).collect(),
            channels,
            format: s(row, "format"),
            status: s(row, "status"),
            funnel: s(row, "funnel"),
            pillar: s(row, "pillar"),
            objective: s(row, "objective"),
            cta: s(row, "cta"),
            caption: s(row, "caption"),
            hashtags: s(row, "hashtags"),
            script: s(row, "script"),
            duration: s(row, "duration"),
            campaign: s(row, "campaign"),
            notes: s(row, "notes"),
            link: s(row, "link"),
            origin: s(row, "origin"),
            verdict: s(row, "client_verdict"),
            verdict_name: s(row, "client_verdict_name"),
            verdict_note: s(row, "client_note"),
            verdict_at: s(row, "client_verdict_at"),
            crm_post_id: s(row, "crm_post_id"),
            image_url: s(row, "image_url"),
            created_at: s(row, "created_at"),
            row: row.clone(),
        }
    }

    /// La red principal (la primera).
    pub fn channel(&self) -> &str {
        self.channels.first().map(String::as_str).unwrap_or("instagram")
    }

    /// Lo que espera del estudio: el cliente pidió cambios o la rechazó.
    pub fn needs_studio(&self) -> bool {
        matches!(self.verdict.as_str(), "changes" | "rejected")
    }

    /// Espera el visto bueno del cliente.
    pub fn waiting_client(&self) -> bool {
        self.status == "review" && self.verdict.is_empty()
    }
}

/// Una petición al cliente (`portal_tasks`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub due_date: String,
    pub expects: String,
    pub priority: String,
    pub status: String,
    pub client_note: String,
    pub submitted_at: String,
    pub done_at: String,
    pub created_at: String,
}

impl TaskItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            title: s(row, "title"),
            description: s(row, "description"),
            due_date: s(row, "due_date"),
            expects: s(row, "expects"),
            priority: s(row, "priority"),
            status: s(row, "status"),
            client_note: s(row, "client_note"),
            submitted_at: s(row, "submitted_at"),
            done_at: s(row, "done_at"),
            created_at: s(row, "created_at"),
        }
    }
}

/// Algo que mandó el cliente (`portal_submissions`): con petición o suelto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubmissionItem {
    pub id: String,
    pub task_id: String,
    pub kind: String,
    pub body: String,
    pub url: String,
    pub author: String,
    pub file_name: String,
    pub size: Option<f64>,
    pub mime: String,
    pub storage_path: String,
    pub seen_at: String,
    pub created_at: String,
}

impl SubmissionItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            task_id: s(row, "task_id"),
            kind: s(row, "kind"),
            body: s(row, "body"),
            url: s(row, "url"),
            author: s(row, "author"),
            file_name: s(row, "file_name"),
            size: num(row, "size"),
            mime: s(row, "mime"),
            storage_path: s(row, "storage_path"),
            seen_at: s(row, "seen_at"),
            created_at: s(row, "created_at"),
        }
    }
}

/// Un anuncio del tablón (`portal_posts`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PostItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub pinned: bool,
    pub origin: String,
    pub author: String,
    pub occurred_at: String,
    pub notify_at: String,
    pub source: String,
}

impl PostItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            kind: s(row, "kind"),
            title: s(row, "title"),
            body: s(row, "body"),
            link: s(row, "link"),
            pinned: row.get("pinned").and_then(Value::as_bool).unwrap_or(false),
            origin: s(row, "origin"),
            author: s(row, "author"),
            occurred_at: s(row, "occurred_at"),
            notify_at: s(row, "notify_at"),
            source: s(row, "source"),
        }
    }
}

/// Una línea del reporte de trabajo (`portal_work`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkLine {
    pub id: String,
    pub title: String,
    pub status: String,
    pub day: String,
    pub minutes: Option<f64>,
    pub category: String,
    pub description: String,
    pub link: String,
    pub notify_at: String,
    pub source: String,
}

impl WorkLine {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            title: s(row, "title"),
            status: s(row, "status"),
            day: s(row, "day"),
            minutes: num(row, "minutes"),
            category: s(row, "category"),
            description: s(row, "description"),
            link: s(row, "link"),
            notify_at: s(row, "notify_at"),
            source: s(row, "source"),
        }
    }
}

/// Las notas del reporte de un día (`portal_reports`, una por portal y día).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportDay {
    pub day: String,
    pub author: String,
    pub sent_at: String,
    pub blockers: String,
    pub notes: String,
}

impl ReportDay {
    pub fn from_row(row: &Value) -> Self {
        Self { day: s(row, "day"), author: s(row, "author"), sent_at: str_of(row, "sent_at").chars().take(5).collect(), blockers: s(row, "blockers"), notes: s(row, "notes") }
    }
}

/// Un recurso del cliente (`portal_resources`): un enlace o un archivo del bucket `portal`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResourceItem {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub category: String,
    pub description: String,
    pub url: String,
    pub storage_path: String,
    pub file_name: String,
    pub size: Option<f64>,
    pub mime: String,
    pub origin: String,
    pub created_at: String,
    pub notify_at: String,
}

impl ResourceItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            title: s(row, "title"),
            kind: s(row, "kind"),
            category: s(row, "category"),
            description: s(row, "description"),
            url: s(row, "url"),
            storage_path: s(row, "storage_path"),
            file_name: s(row, "file_name"),
            size: num(row, "size"),
            mime: s(row, "mime"),
            origin: s(row, "origin"),
            created_at: s(row, "created_at"),
            notify_at: s(row, "notify_at"),
        }
    }
}

/// Una reunión (`portal_meetings`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeetingItem {
    pub id: String,
    pub origin: String,
    pub author: String,
    pub topic: String,
    pub notes: String,
    pub studio_note: String,
    pub mode: String,
    pub starts_at: String,
    /// Las horas que propuso el cliente (como mucho tres).
    pub options: Vec<String>,
    pub duration: Option<f64>,
    pub status: String,
    pub link: String,
    pub place: String,
    pub created_at: String,
}

impl MeetingItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            origin: s(row, "origin"),
            author: s(row, "author"),
            topic: s(row, "topic"),
            notes: s(row, "notes"),
            studio_note: s(row, "studio_note"),
            mode: s(row, "mode"),
            starts_at: s(row, "starts_at"),
            options: list(row, "options"),
            duration: num(row, "duration"),
            status: s(row, "status"),
            link: s(row, "link"),
            place: s(row, "place"),
            created_at: s(row, "created_at"),
        }
    }
}

/// Las cifras de un mes en una red (`portal_metrics`, una por portal, mes y red).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricRow {
    pub id: String,
    /// `AAAA-MM-01`.
    pub month: String,
    pub channel: String,
    pub values: BTreeMap<&'static str, f64>,
    pub notes: String,
}

impl MetricRow {
    pub fn from_row(row: &Value) -> Self {
        let values = METRIC_FIELDS.iter().filter_map(|(k, _, _)| num(row, k).map(|v| (*k, v))).collect();
        Self { id: s(row, "id"), month: s(row, "month"), channel: s(row, "channel"), values, notes: s(row, "notes") }
    }

    pub fn get(&self, k: &str) -> f64 {
        self.values.get(k).copied().unwrap_or(0.0)
    }
}

/// Un lead del cliente (`portal_leads`): su embudo, no el del estudio.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeadItem {
    pub id: String,
    pub name: String,
    pub contact: String,
    pub source: String,
    pub stage: String,
    pub value: Option<f64>,
    pub date: String,
    pub campaign: String,
    pub notes: String,
    pub origin: String,
}

impl LeadItem {
    pub fn from_row(row: &Value) -> Self {
        Self {
            id: s(row, "id"),
            name: s(row, "name"),
            contact: s(row, "contact"),
            source: s(row, "source"),
            stage: s(row, "stage"),
            value: num(row, "value"),
            date: s(row, "date"),
            campaign: s(row, "campaign"),
            notes: s(row, "notes"),
            origin: s(row, "origin"),
        }
    }
}

/// Una plantilla de publicación o de petición (`portal_templates`, del estudio, para todos los portales).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplateItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub data: Value,
}

impl TemplateItem {
    pub fn from_row(row: &Value) -> Self {
        Self { id: s(row, "id"), kind: s(row, "kind"), name: s(row, "name"), data: row.get("data").cloned().unwrap_or(Value::Null) }
    }
}

/// Todo lo de un portal, como lo carga el teléfono (`fetchLiveDataset`).
#[derive(Debug, Clone, Default)]
pub struct PortalData {
    pub client_id: String,
    pub content: Vec<ContentItem>,
    pub tasks: Vec<TaskItem>,
    pub submissions: Vec<SubmissionItem>,
    pub posts: Vec<PostItem>,
    pub work: Vec<WorkLine>,
    pub reports: Vec<ReportDay>,
    pub resources: Vec<ResourceItem>,
    pub meetings: Vec<MeetingItem>,
    pub metrics: Vec<MetricRow>,
    pub leads: Vec<LeadItem>,
}

/* ── Comprobaciones (las de la base, dichas en español) ────────────────── */

/// El texto sin espacios de más, o nada si queda vacío.
pub fn clean(v: &str) -> Option<String> {
    let t = v.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn opt(v: &str) -> Value {
    clean(v).map(Value::String).unwrap_or(Value::Null)
}

fn too_long(v: &str, max: usize, what: &str) -> Result<(), String> {
    if v.trim().chars().count() > max { Err(format!("{what} pasa de {max} caracteres.")) } else { Ok(()) }
}

/// Un día `AAAA-MM-DD`.
pub fn valid_day(v: &str) -> Option<String> {
    NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").ok().map(|d| d.format("%Y-%m-%d").to_string())
}

/// Una hora `HH:MM` (también `9:30` o `9.30`).
pub fn valid_time(v: &str) -> Option<String> {
    let t = v.trim().replace('.', ":");
    NaiveTime::parse_from_str(&t, "%H:%M").ok().map(|h| h.format("%H:%M").to_string())
}

/// Un enlace `http(s)://`. Sin esquema y con pinta de dirección, se le pone `https://`.
pub fn valid_link(v: &str) -> Result<Option<String>, String> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.starts_with("http://") || t.starts_with("https://") {
        return Ok(Some(t.to_string()));
    }
    if t.contains('.') && !t.contains(char::is_whitespace) && !t.contains(':') {
        return Ok(Some(format!("https://{t}")));
    }
    Err("El enlace tiene que ser una dirección web, como https://…".into())
}

/// El primer día del mes de `AAAA-MM` o `AAAA-MM-DD`.
pub fn month_start(v: &str) -> Option<String> {
    let t = v.trim();
    let ym: String = t.chars().take(7).collect();
    valid_day(&format!("{ym}-01"))
}

/* ── Filas, como las arma el teléfono ──────────────────────────────────── */

/// Lo que se escribe en el formulario de una publicación.
#[derive(Debug, Clone, Default)]
pub struct ContentDraft {
    pub title: String,
    pub date: String,
    pub time: String,
    pub channels: Vec<String>,
    pub format: String,
    pub status: String,
    pub funnel: String,
    pub pillar: String,
    pub objective: String,
    pub cta: String,
    pub caption: String,
    pub hashtags: String,
    pub script: String,
    pub duration: String,
    pub campaign: String,
    pub notes: String,
    pub link: String,
    pub notify: bool,
}

impl ContentDraft {
    pub fn from_item(c: &ContentItem) -> Self {
        Self {
            title: c.title.clone(),
            date: c.date.clone(),
            time: c.time.clone(),
            channels: c.channels.clone(),
            format: c.format.clone(),
            status: c.status.clone(),
            funnel: c.funnel.clone(),
            pillar: c.pillar.clone(),
            objective: c.objective.clone(),
            cta: c.cta.clone(),
            caption: c.caption.clone(),
            hashtags: c.hashtags.clone(),
            script: c.script.clone(),
            duration: c.duration.clone(),
            campaign: c.campaign.clone(),
            notes: c.notes.clone(),
            link: c.link.clone(),
            notify: true,
        }
    }
}

/// `createContent` / `updateContent`: la fila de una publicación (sin `origin`: va al crearla).
pub fn content_row(client_id: &str, d: &ContentDraft) -> Result<Value, String> {
    let title = clean(&d.title).ok_or("Ponle un título.")?;
    too_long(&title, 200, "El título")?;
    let date = valid_day(&d.date).ok_or("Elige el día en que sale.")?;
    let time = match clean(&d.time) {
        Some(t) => Value::String(valid_time(&t).ok_or("La hora va como 18:30.")?),
        None => Value::Null,
    };
    let mut channels: Vec<String> = Vec::new();
    for c in &d.channels {
        let c = c.trim().to_lowercase();
        if allowed(&CHANNELS, &c) && !channels.contains(&c) {
            channels.push(c);
        }
    }
    if channels.is_empty() {
        channels.push("instagram".into());
    }
    let format = if allowed(&FORMATS, &d.format) { d.format.clone() } else { "post".into() };
    let status = if allowed(&CONTENT_STATUS, &d.status) { d.status.clone() } else { "review".into() };
    let funnel = if allowed(&FUNNELS, &d.funnel) { Value::String(d.funnel.clone()) } else { Value::Null };
    for (v, max, what) in [
        (&d.pillar, 80, "El pilar"),
        (&d.objective, 500, "El objetivo"),
        (&d.cta, 200, "La llamada a la acción"),
        (&d.campaign, 120, "La campaña"),
        (&d.caption, 5000, "El copy"),
        (&d.hashtags, 1000, "Los hashtags"),
        (&d.script, 8000, "El guion"),
        (&d.duration, 40, "La duración"),
        (&d.notes, 5000, "Las notas"),
    ] {
        too_long(v, max, what)?;
    }
    let link = valid_link(&d.link)?;
    Ok(json!({
        "client_id": client_id,
        "title": title,
        "date": date,
        "time": time,
        "channel": channels[0],
        "channels": channels,
        "format": format,
        "funnel": funnel,
        "pillar": opt(&d.pillar),
        "campaign": opt(&d.campaign),
        "objective": opt(&d.objective),
        "cta": opt(&d.cta),
        "caption": opt(&d.caption),
        "hashtags": opt(&d.hashtags),
        "script": opt(&d.script),
        "duration": opt(&d.duration),
        "notes": opt(&d.notes),
        "link": link,
        "status": status,
        "notify": d.notify,
    }))
}

/// Al crear: la fila con `origin = 'studio'` (el teléfono pone `studio` en modo estudio).
pub fn with_origin(mut row: Value, origin: &str) -> Value {
    if let Some(m) = row.as_object_mut() {
        m.insert("origin".into(), Value::String(origin.into()));
    }
    row
}

/// `duplicateContent`: la copia vuelve a «Idea», sin avisar al cliente.
pub fn duplicate_row(c: &ContentItem, client_id: &str) -> Value {
    let title: String = format!("{} (copia)", c.title).chars().take(180).collect();
    let mut row = c.row.as_object().cloned().unwrap_or_default();
    for k in [
        "id",
        "created_at",
        "updated_at",
        "server_updated_at",
        "deleted_at",
        "created_by",
        "client_verdict",
        "client_verdict_at",
        "client_verdict_by",
        "client_verdict_name",
        "client_note",
        "assets",
        "image_url",
        "link",
    ] {
        row.remove(k);
    }
    row.insert("client_id".into(), Value::String(client_id.into()));
    row.insert("title".into(), Value::String(title));
    row.insert("status".into(), Value::String("idea".into()));
    row.insert("origin".into(), Value::String("studio".into()));
    row.insert("notify".into(), Value::Bool(false));
    Value::Object(row)
}

/// Lo que se escribe en el formulario de una petición.
#[derive(Debug, Clone, Default)]
pub struct TaskDraft {
    pub title: String,
    pub description: String,
    pub due_date: String,
    pub expects: String,
    pub priority: String,
    pub status: String,
    pub notify: bool,
}

/// `createTask`.
pub fn task_row(client_id: &str, d: &TaskDraft) -> Result<Value, String> {
    let title = clean(&d.title).ok_or("Escribe qué le pides.")?;
    too_long(&title, 200, "El título")?;
    too_long(&d.description, 5000, "El detalle")?;
    let due = match clean(&d.due_date) {
        Some(v) => Value::String(valid_day(&v).ok_or("La fecha límite no es válida.")?),
        None => Value::Null,
    };
    Ok(json!({
        "client_id": client_id,
        "title": title,
        "description": opt(&d.description),
        "due_date": due,
        "priority": if allowed(&TASK_PRIORITY, &d.priority) { d.priority.as_str() } else { "normal" },
        "expects": if allowed(&TASK_EXPECTS, &d.expects) { d.expects.as_str() } else { "file" },
        "notify": d.notify,
        "status": if allowed(&TASK_STATUS, &d.status) { d.status.as_str() } else { "pending" },
    }))
}

/// `markTaskSubmitted` en modo estudio: la da por revisada.
pub fn task_done_patch(now_iso: &str) -> Value {
    json!({ "status": "done", "done_at": now_iso })
}

/// Cambiar el estado de una petición desde su menú.
pub fn task_status_patch(status: &str, now_iso: &str) -> Value {
    match status {
        "done" => task_done_patch(now_iso),
        "submitted" => json!({ "status": "submitted", "submitted_at": now_iso }),
        _ => json!({ "status": "pending", "submitted_at": Value::Null, "done_at": Value::Null }),
    }
}

/// Lo que se escribe en el formulario de un anuncio del tablón.
#[derive(Debug, Clone, Default)]
pub struct PostDraft {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub pinned: bool,
    pub notify: bool,
    /// Día y hora en que se avisa (vacío: al momento).
    pub notify_at: Option<String>,
    pub occurred_at: String,
}

/// `createPost` (sin `origin` ni `author`: van al crearlo).
pub fn post_row(client_id: &str, d: &PostDraft, now_iso: &str) -> Result<Value, String> {
    let title = clean(&d.title).ok_or("Ponle un título.")?;
    too_long(&title, 200, "El título")?;
    too_long(&d.body, 20000, "El texto")?;
    let mut row = json!({
        "client_id": client_id,
        "kind": if allowed(&POST_KINDS, &d.kind) { d.kind.as_str() } else { "announcement" },
        "title": title,
        "body": opt(&d.body),
        "link": valid_link(&d.link)?,
        "pinned": d.pinned,
        "notify": d.notify,
        "occurred_at": clean(&d.occurred_at).unwrap_or_else(|| now_iso.to_string()),
    });
    if let (Some(at), Some(m)) = (&d.notify_at, row.as_object_mut()) {
        m.insert("notify_at".into(), clean(at).map(Value::String).unwrap_or(Value::Null));
    }
    Ok(row)
}

/// Al crear algo del estudio que lleva autor (anuncios y reuniones).
pub fn with_author(mut row: Value, origin: &str, author: &str) -> Value {
    if let Some(m) = row.as_object_mut() {
        m.insert("origin".into(), Value::String(origin.into()));
        m.insert("author".into(), Value::String(author.chars().take(120).collect()));
    }
    row
}

/// Lo que se escribe en el formulario de un trabajo puntual.
#[derive(Debug, Clone, Default)]
pub struct WorkDraft {
    pub title: String,
    pub status: String,
    pub day: String,
    pub minutes: Option<f64>,
    pub category: String,
    pub description: String,
    pub link: String,
    pub notify: bool,
    pub notify_at: Option<String>,
}

/// `createWork`.
pub fn work_row(client_id: &str, d: &WorkDraft, today: &str, now_iso: &str) -> Result<Value, String> {
    let title = clean(&d.title).ok_or("Escribe qué se hizo.")?;
    too_long(&title, 200, "El título")?;
    too_long(&d.category, 60, "La categoría")?;
    too_long(&d.description, 5000, "El detalle")?;
    let status = if allowed(&WORK_STATUS, &d.status) { d.status.clone() } else { "done".into() };
    let day = match clean(&d.day) {
        Some(v) => valid_day(&v).ok_or("El día no es válido.")?,
        None => today.to_string(),
    };
    let minutes = match d.minutes {
        Some(m) if m > 0.0 => {
            if m > 1440.0 {
                return Err("Un trabajo no puede pasar de 1440 minutos (un día).".into());
            }
            json!(m.round() as i64)
        }
        _ => Value::Null,
    };
    let mut row = json!({
        "client_id": client_id,
        "title": title,
        "category": opt(&d.category),
        "minutes": minutes,
        "status": status,
        "day": day,
        "description": opt(&d.description),
        "link": valid_link(&d.link)?,
        "notify": d.notify,
        "done_at": if status == "done" { Value::String(now_iso.into()) } else { Value::Null },
    });
    if let (Some(at), Some(m)) = (&d.notify_at, row.as_object_mut()) {
        m.insert("notify_at".into(), clean(at).map(Value::String).unwrap_or(Value::Null));
    }
    Ok(row)
}

/// `cycleWorkStatus`: planificada → en curso → hecha → planificada.
pub fn next_work_status(status: &str) -> &'static str {
    match status {
        "planned" => "doing",
        "doing" => "done",
        _ => "planned",
    }
}

pub fn work_status_patch(status: &str, now_iso: &str) -> Value {
    json!({ "status": status, "done_at": if status == "done" { Value::String(now_iso.into()) } else { Value::Null } })
}

/// Una línea del reporte del día.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportLine {
    pub title: String,
    pub status: String,
    pub minutes: Option<f64>,
}

/// Lo que se escribe en «Reporte del día».
#[derive(Debug, Clone, Default)]
pub struct ReportDraft {
    pub day: String,
    pub lines: Vec<ReportLine>,
    pub author: String,
    pub blockers: String,
    pub notes: String,
    pub sent_at: String,
    pub notify: bool,
}

/// Las líneas de un texto: una por renglón, «- » o «1.» delante se quitan, y «(45 min)» o
/// «1 h 30» al final pasan a minutos. Un «[en curso]» o «[planificada]» cambia su estado.
pub fn report_lines(text: &str, status: &str) -> Vec<ReportLine> {
    // «1 h 30», «2 horas», «1,5 h» o «(45 min)» al final de la línea.
    let hours_re = Regex::new(r"(?i)[\s,·(-]*(\d+(?:[.,]\d+)?)\s*h(?:oras?|s)?\s*(?:(\d{1,2})\s*(?:min(?:utos)?|m)?)?\)?\s*$").expect("regex");
    let mins_re = Regex::new(r"(?i)[\s,·(-]*\(?()(\d+)\s*(?:min(?:utos)?|m)\)?\s*$").expect("regex");
    text.lines()
        .filter_map(|raw| {
            let mut line = bullet(raw);
            if line.is_empty() || nothing(&line) {
                return None;
            }
            let mut st = status.to_string();
            for (tag, value) in [("[en curso]", "doing"), ("[planificada]", "planned"), ("[hecha]", "done")] {
                if line.to_lowercase().contains(tag) {
                    st = value.into();
                    line = line.replace(tag, "").replace(&tag.to_uppercase(), "").trim().to_string();
                }
            }
            let mut minutes = None;
            if let Some(c) = hours_re.captures(&line).or_else(|| mins_re.captures(&line))
                && (c.get(1).is_some_and(|m| !m.as_str().is_empty()) || c.get(2).is_some())
            {
                let h: f64 = c.get(1).and_then(|m| m.as_str().replace(',', ".").parse().ok()).unwrap_or(0.0);
                let m: f64 = c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0.0);
                let total = h * 60.0 + m;
                if total > 0.0 && total <= 1440.0 {
                    minutes = Some(total.round());
                    let cut = c.get(0).map(|m| m.start()).unwrap_or(line.len());
                    line = line[..cut].trim().to_string();
                }
            }
            let title: String = line.chars().take(200).collect();
            (!title.is_empty()).then_some(ReportLine { title, status: st, minutes })
        })
        .collect()
}

/// `saveReportDay`: las líneas como trabajo y las notas del día (si hay alguna).
pub fn report_rows(client_id: &str, d: &ReportDraft, today: &str, now_iso: &str) -> Result<(Vec<Value>, Option<Value>), String> {
    let day = match clean(&d.day) {
        Some(v) => valid_day(&v).ok_or("El día no es válido.")?,
        None => today.to_string(),
    };
    for (v, max, what) in [(&d.blockers, 4000, "Los bloqueos"), (&d.notes, 4000, "Las notas"), (&d.author, 120, "Quién lo manda")] {
        too_long(v, max, what)?;
    }
    let work: Vec<Value> = d
        .lines
        .iter()
        .filter(|l| !l.title.trim().is_empty())
        .map(|l| {
            let status = if allowed(&WORK_STATUS, &l.status) { l.status.as_str() } else { "done" };
            json!({
                "client_id": client_id,
                "title": l.title.trim().chars().take(200).collect::<String>(),
                "status": status,
                "minutes": l.minutes.filter(|m| *m > 0.0 && *m <= 1440.0).map(|m| json!(m.round() as i64)).unwrap_or(Value::Null),
                "day": day,
                "notify": d.notify,
                "done_at": if status == "done" { Value::String(now_iso.into()) } else { Value::Null },
            })
        })
        .collect();
    let has_notes = [&d.author, &d.blockers, &d.notes].iter().any(|v| !v.trim().is_empty());
    if work.is_empty() && !has_notes {
        return Err("Escribe al menos una línea o una nota.".into());
    }
    let sent_at = clean(&d.sent_at).and_then(|t| valid_time(&t)).unwrap_or_else(|| now_iso.get(11..16).unwrap_or("12:00").to_string());
    let report = has_notes.then(|| {
        json!({
            "client_id": client_id,
            "day": day,
            "author": opt(&d.author),
            "blockers": opt(&d.blockers),
            "notes": opt(&d.notes),
            "sent_at": sent_at,
            "source": "escritorio",
        })
    });
    Ok((work, report))
}

/// Lo que se escribe en el formulario de un recurso.
#[derive(Debug, Clone, Default)]
pub struct ResourceDraft {
    pub title: String,
    pub kind: String,
    pub category: String,
    pub description: String,
    pub url: String,
    /// Un archivo ya subido al bucket `portal`: (ruta, nombre, tamaño, tipo).
    pub file: Option<(String, String, u64, String)>,
    pub notify: bool,
    pub notify_at: Option<String>,
}

/// `createResource`.
pub fn resource_row(client_id: &str, d: &ResourceDraft) -> Result<Value, String> {
    let title = clean(&d.title).ok_or("Ponle un nombre.")?;
    too_long(&title, 200, "El nombre")?;
    too_long(&d.category, 60, "La categoría")?;
    too_long(&d.description, 2000, "La descripción")?;
    let mut row = Map::new();
    row.insert("client_id".into(), json!(client_id));
    row.insert("title".into(), json!(title));
    row.insert("category".into(), json!(clean(&d.category).unwrap_or_else(|| "General".into())));
    row.insert("description".into(), opt(&d.description));
    match &d.file {
        Some((path, name, size, mime)) => {
            row.insert("kind".into(), json!(crate::portal::resource_kind(mime)));
            row.insert("url".into(), Value::Null);
            row.insert("storage_path".into(), json!(path));
            row.insert("file_name".into(), json!(name));
            row.insert("size".into(), json!(size));
            row.insert("mime".into(), json!(mime));
        }
        None => {
            let url = valid_link(&d.url)?.ok_or("Pega el enlace del recurso.")?;
            row.insert("kind".into(), json!(if allowed(&RESOURCE_KINDS, &d.kind) { d.kind.as_str() } else { "link" }));
            row.insert("url".into(), json!(url));
        }
    }
    row.insert("notify".into(), json!(d.notify));
    if let Some(at) = &d.notify_at {
        row.insert("notify_at".into(), clean(at).map(Value::String).unwrap_or(Value::Null));
    }
    Ok(Value::Object(row))
}

/// Lo que se escribe en el formulario de una reunión.
#[derive(Debug, Clone, Default)]
pub struct MeetingDraft {
    pub topic: String,
    pub mode: String,
    pub duration: Option<f64>,
    /// Día y hora (ISO con zona) o vacío.
    pub starts_at: String,
    pub link: String,
    pub place: String,
    pub notes: String,
    pub studio_note: String,
}

/// `createMeeting` (sin `origin`, `author` ni `status`: van al crearla).
pub fn meeting_row(client_id: &str, d: &MeetingDraft) -> Result<Value, String> {
    let topic = clean(&d.topic).ok_or("Escribe de qué es la reunión.")?;
    too_long(&topic, 200, "El tema")?;
    too_long(&d.notes, 2000, "Las notas")?;
    too_long(&d.place, 300, "El lugar")?;
    too_long(&d.studio_note, 2000, "La nota del estudio")?;
    let duration = d.duration.map(|m| m.round() as i64).unwrap_or(45);
    if !(10..=480).contains(&duration) {
        return Err("La duración va de 10 a 480 minutos.".into());
    }
    Ok(json!({
        "client_id": client_id,
        "topic": topic,
        "mode": if allowed(&MEETING_MODES, &d.mode) { d.mode.as_str() } else { "video" },
        "duration": duration,
        "starts_at": opt(&d.starts_at),
        "link": valid_link(&d.link)?,
        "place": opt(&d.place),
        "notes": opt(&d.notes),
        "studio_note": opt(&d.studio_note),
    }))
}

/// El estado de una reunión cambiado desde su menú: confirmarla pide que tenga hora.
pub fn meeting_status_patch(m: &MeetingItem, status: &str) -> Result<Value, String> {
    if !allowed(&MEETING_STATUS, status) {
        return Err("Ese estado no existe.".into());
    }
    if status == "confirmed" && m.starts_at.is_empty() {
        return Err("Para confirmarla, ponle día y hora.".into());
    }
    Ok(json!({ "status": status }))
}

/// Confirmar una reunión pedida a una de las horas que propuso el cliente.
pub fn meeting_confirm_patch(starts_at: &str, link: &str, place: &str) -> Result<Value, String> {
    let at = clean(starts_at).ok_or("Elige la hora.")?;
    Ok(json!({ "status": "confirmed", "starts_at": at, "link": valid_link(link)?, "place": opt(place) }))
}

/// `upsertMetrics`: las cifras de un mes en una red (lo que no se escribe va a 0, como en el teléfono).
pub fn metric_row(client_id: &str, month: &str, channel: &str, values: &BTreeMap<&str, f64>, notes: &str) -> Result<Value, String> {
    let month = month_start(month).ok_or("Elige el mes.")?;
    if !allowed(&METRIC_CHANNELS, channel) {
        return Err("Elige la red.".into());
    }
    too_long(notes, 2000, "Las notas")?;
    let mut row = Map::new();
    row.insert("client_id".into(), json!(client_id));
    row.insert("month".into(), json!(month));
    row.insert("channel".into(), json!(channel));
    for (k, label, decimals) in METRIC_FIELDS {
        let v = values.get(k).copied().unwrap_or(0.0);
        if v < 0.0 {
            return Err(format!("{label} no puede ser negativo."));
        }
        row.insert(k.into(), if decimals { json!((v * 100.0).round() / 100.0) } else { json!(v.round() as i64) });
    }
    row.insert("notes".into(), opt(notes));
    Ok(Value::Object(row))
}

/// Lo que se escribe en el formulario de un lead.
#[derive(Debug, Clone, Default)]
pub struct LeadDraft {
    pub name: String,
    pub contact: String,
    pub source: String,
    pub stage: String,
    pub value: Option<f64>,
    pub date: String,
    pub campaign: String,
    pub notes: String,
}

/// `saveLead`.
pub fn lead_row(client_id: &str, d: &LeadDraft, today: &str) -> Result<Value, String> {
    let name = clean(&d.name).ok_or("Escribe el nombre del contacto.")?;
    too_long(&name, 120, "El nombre")?;
    too_long(&d.contact, 200, "El contacto")?;
    too_long(&d.campaign, 120, "La campaña")?;
    too_long(&d.notes, 2000, "Las notas")?;
    if d.value.is_some_and(|v| v < 0.0) {
        return Err("El valor no puede ser negativo.".into());
    }
    let date = match clean(&d.date) {
        Some(v) => valid_day(&v).ok_or("El día no es válido.")?,
        None => today.to_string(),
    };
    Ok(json!({
        "client_id": client_id,
        "name": name,
        "contact": opt(&d.contact),
        "source": if allowed(&LEAD_SOURCES, &d.source) { d.source.as_str() } else { "instagram" },
        "stage": if allowed(&LEAD_STAGES, &d.stage) { d.stage.as_str() } else { "nuevo" },
        "value": d.value.filter(|v| *v > 0.0).map(|v| json!(v)).unwrap_or(Value::Null),
        "campaign": opt(&d.campaign),
        "notes": opt(&d.notes),
        "date": date,
    }))
}

/// `saveTemplate`.
pub fn template_row(kind: &str, name: &str, data: Value) -> Result<Value, String> {
    let name: String = clean(name).ok_or("Ponle un nombre a la plantilla.")?.chars().take(120).collect();
    if !matches!(kind, "content" | "task") {
        return Err("Solo hay plantillas de publicaciones y de peticiones.".into());
    }
    Ok(json!({ "kind": kind, "name": name, "data": if data.is_object() { data } else { json!({}) } }))
}

/// Lo que guarda una plantilla de una publicación (sin fecha ni estado: se ponen al usarla).
pub fn content_template_data(d: &ContentDraft) -> Value {
    json!({
        "title": d.title, "time": d.time, "channels": d.channels, "format": d.format, "funnel": d.funnel,
        "pillar": d.pillar, "objective": d.objective, "cta": d.cta, "caption": d.caption, "hashtags": d.hashtags,
        "script": d.script, "duration": d.duration, "campaign": d.campaign, "notes": d.notes,
    })
}

/// Lo que guarda una plantilla de una petición.
pub fn task_template_data(d: &TaskDraft) -> Value {
    json!({ "title": d.title, "description": d.description, "expects": d.expects, "priority": d.priority })
}

/* ── Lectores: el calendario JSON de Claude y el reporte de Nexus ──────── */

const NOTHING: &str = r"(?i)^(ning[uú]n[oa]?|nada|n/?a|no|sin (novedad(es)?|pendientes?|bloqueos?)|-+|—)\.?$";

fn nothing(line: &str) -> bool {
    Regex::new(NOTHING).expect("regex").is_match(line.trim())
}

/// Quita la viñeta de una línea (`- `, `• `, `1.`, `✅`…).
fn bullet(line: &str) -> String {
    let re = Regex::new(r"^\s*(?:[-–—•*·▪●◦]|\d+[.)]|[✔✅☑🔹🔸▫\u{FE0F}]+)\s*").expect("regex");
    re.replace(line, "").trim().to_string()
}

fn iso_date(text: &str) -> Option<String> {
    let t = text.trim();
    if let Some(c) = Regex::new(r"(\d{4})-(\d{1,2})-(\d{1,2})").expect("regex").captures(t) {
        return valid_day(&format!("{}-{:0>2}-{:0>2}", &c[1], &c[2], &c[3]));
    }
    let c = Regex::new(r"(\d{1,2})[/.-](\d{1,2})[/.-](\d{2,4})").expect("regex").captures(t)?;
    let year = if c[3].len() == 2 { format!("20{}", &c[3]) } else { c[3].to_string() };
    valid_day(&format!("{year}-{:0>2}-{:0>2}", &c[2], &c[1]))
}

fn iso_time(text: &str) -> Option<String> {
    let c = Regex::new(r"(?i)(\d{1,2})[:.h](\d{2})\s*(a\.?\s*m\.?|p\.?\s*m\.?)?").expect("regex").captures(text)?;
    let mut h: u32 = c[1].parse().ok()?;
    let m: u32 = c[2].parse().ok()?;
    if let Some(ap) = c.get(3).map(|x| x.as_str().to_lowercase()) {
        if ap.contains('p') && h < 12 {
            h += 12;
        }
        if ap.contains('a') && h == 12 {
            h = 0;
        }
    }
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// El reporte diario de Nexus, ya leído.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NexusReport {
    pub day: Option<String>,
    pub author: Option<String>,
    pub sent_at: Option<String>,
    pub done: Vec<String>,
    pub doing: Vec<String>,
    pub blockers: Option<String>,
    pub notes: Option<String>,
}

/// `isNexusReport`.
pub fn is_nexus_report(text: &str) -> bool {
    Regex::new(r"(?i)reporte\s+diario").expect("regex").is_match(text) && Regex::new(r"(?i)tareas?\s+realizadas?").expect("regex").is_match(text)
}

/// `parseNexusReport`: el texto que se pega de Nexus, en tareas hechas, en curso, bloqueos y notas.
pub fn parse_nexus_report(text: &str) -> NexusReport {
    let sections: [(&str, Regex); 4] = [
        ("done", Regex::new(r"(?i)tareas?\s+realizadas?|lo\s+que\s+hice|completad[ao]s").expect("regex")),
        ("doing", Regex::new(r"(?i)pendientes?|en\s+proceso|en\s+curso").expect("regex")),
        ("blockers", Regex::new(r"(?i)dificultades|bloqueos?|problemas").expect("regex")),
        ("notes", Regex::new(r"(?i)observaciones|sugerencias|comentarios|notas").expect("regex")),
    ];
    let kv = Regex::new(r"^([^:]{2,60}):\s*(.*)$").expect("regex");
    let lead = Regex::new(r"^[^\p{L}\p{N}]+").expect("regex");
    let mut out = NexusReport::default();
    let (mut blockers, mut notes): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut section: Option<&str> = None;
    let clean_text = text.replace('\r', "").replace(['\u{200B}', '\u{FE0F}'], "");
    for raw in clean_text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let label = lead.replace(line, "").to_string();
        let (key, value) = kv.captures(&label).map(|c| (c[1].trim().to_string(), c[2].to_string())).unwrap_or_default();
        let key_l = key.to_lowercase();
        if key_l == "fecha" {
            out.day = iso_date(&value).or(out.day.take());
            section = None;
            continue;
        }
        if ["asistente", "nombre", "responsable", "enviado por"].iter().any(|w| key_l.contains(w)) {
            let v: String = value.trim().chars().take(120).collect();
            if !v.is_empty() {
                out.author = Some(v);
            }
            section = None;
            continue;
        }
        if key_l.contains("hora") {
            out.sent_at = iso_time(&value).or(out.sent_at.take());
            section = None;
            continue;
        }
        let target = if key.is_empty() { label.as_str() } else { key.as_str() };
        let header = sections.iter().find(|(_, re)| re.is_match(target) && (!key.is_empty() || label.trim_end().ends_with(':') || label.chars().count() < 60));
        if let Some((name, _)) = header
            && (!key.is_empty() || line.trim_end().ends_with(':'))
        {
            section = Some(name);
            let rest = value.trim();
            if !rest.is_empty() && !nothing(rest) {
                match *name {
                    "done" => out.done.push(bullet(rest)),
                    "doing" => out.doing.push(bullet(rest)),
                    "blockers" => blockers.push(bullet(rest)),
                    _ => notes.push(bullet(rest)),
                }
            }
            continue;
        }
        if Regex::new(r"(?i)reporte\s+diario").expect("regex").is_match(&label) {
            continue;
        }
        let Some(sec) = section else { continue };
        let item = bullet(line);
        if item.is_empty() || nothing(&item) {
            continue;
        }
        match sec {
            "done" => out.done.push(item.chars().take(200).collect()),
            "doing" => out.doing.push(item.chars().take(200).collect()),
            "blockers" => blockers.push(item),
            _ => notes.push(item),
        }
    }
    let joined = |v: Vec<String>| {
        let t: String = v.join("\n").chars().take(4000).collect();
        (!t.is_empty()).then_some(t)
    };
    out.blockers = joined(blockers);
    out.notes = joined(notes);
    out
}

/// El reporte de Nexus como «Reporte del día».
pub fn nexus_to_draft(r: &NexusReport, today: &str) -> ReportDraft {
    let mut lines: Vec<ReportLine> = r.done.iter().map(|t| ReportLine { title: t.clone(), status: "done".into(), minutes: None }).collect();
    lines.extend(r.doing.iter().map(|t| ReportLine { title: t.clone(), status: "doing".into(), minutes: None }));
    ReportDraft {
        day: r.day.clone().unwrap_or_else(|| today.to_string()),
        lines,
        author: r.author.clone().unwrap_or_default(),
        blockers: r.blockers.clone().unwrap_or_default(),
        notes: r.notes.clone().unwrap_or_default(),
        sent_at: r.sent_at.clone().unwrap_or_default(),
        notify: true,
    }
}

fn plain(v: &Value) -> String {
    let t = match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    crate::work::plain(t.trim()).to_lowercase()
}

fn clip(v: Option<&Value>, max: usize) -> Option<String> {
    v.and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(max).collect())
}

fn clip_list(v: Option<&Value>, max: usize, each: usize) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| clip(Some(x), each)).take(max).collect()).unwrap_or_default()
}

fn first<'a>(p: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| p.get(*k).filter(|v| !v.is_null()))
}

/// `pieceToRow`: una publicación del JSON de Claude, como fila de `portal_content` (origen `claude`,
/// sin avisar al cliente: el estudio la revisa antes).
pub fn piece_to_row(raw: &Value, client_id: &str) -> Result<Value, String> {
    let empty = Map::new();
    let p = raw.as_object().unwrap_or(&empty);
    let title = clip(first(p, &["titulo", "title"]), 200).ok_or("falta el título")?;
    let fecha = first(p, &["fecha", "date"]);
    let date = fecha.and_then(Value::as_str).and_then(iso_date).ok_or_else(|| match fecha.and_then(Value::as_str) {
        Some(f) => format!("«{f}» no es una fecha"),
        None => "falta la fecha".into(),
    })?;
    let raw_channels: Vec<Value> = match first(p, &["redes", "channels"]) {
        Some(Value::Array(a)) => a.clone(),
        _ => vec![first(p, &["redes", "red", "channel"]).cloned().unwrap_or(Value::Null)],
    };
    let mut channels: Vec<String> = Vec::new();
    for c in raw_channels.iter().map(plain) {
        if allowed(&CHANNELS, &c) && !channels.contains(&c) {
            channels.push(c);
        }
    }
    if channels.is_empty() {
        return Err("falta la red (instagram, tiktok…)".into());
    }
    let format = plain(first(p, &["formato", "format"]).unwrap_or(&Value::Null));
    if !allowed(&FORMATS, &format) {
        return Err(format!("«{}» no es un formato", first(p, &["formato"]).and_then(Value::as_str).unwrap_or("")));
    }
    let mut production = Map::new();
    let mut put = |k: &str, v: Value| {
        let keep = match &v {
            Value::Null => false,
            Value::Array(a) => !a.is_empty(),
            _ => true,
        };
        if keep {
            production.insert(k.into(), v);
        }
    };
    put("headline", clip(p.get("texto_en_pieza"), 500).map(Value::String).unwrap_or(Value::Null));
    put("design_notes", clip(p.get("indicaciones_diseno"), 3000).map(Value::String).unwrap_or(Value::Null));
    put("slides", json!(clip_list(p.get("diapositivas"), 20, 1000)));
    put("frames", json!(clip_list(p.get("historias"), 20, 500)));
    put("outline", clip(p.get("esquema"), 5000).map(Value::String).unwrap_or(Value::Null));
    put("keyword", clip(p.get("palabra_clave"), 100).map(Value::String).unwrap_or(Value::Null));
    let st = plain(first(p, &["estado", "status"]).unwrap_or(&Value::Null));
    let status = match st.as_str() {
        "production" | "produccion" => "production",
        "review" | "revision" => "review",
        _ => "idea",
    };
    let funnel = plain(first(p, &["embudo", "funnel"]).unwrap_or(&Value::Null));
    let host = |u: &str| u.split("://").nth(1).unwrap_or(u).split('/').next().unwrap_or(u).trim_start_matches("www.").to_string();
    let refs: Vec<Value> = clip_list(p.get("referencias"), 10, 500)
        .into_iter()
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .map(|u| json!({ "url": u, "label": host(&u) }))
        .collect();
    let opt_v = |v: Option<String>| v.map(Value::String).unwrap_or(Value::Null);
    Ok(json!({
        "client_id": client_id,
        "title": title,
        "date": date,
        "time": opt_v(first(p, &["hora", "time"]).and_then(Value::as_str).and_then(iso_time)),
        "channel": channels[0],
        "channels": channels,
        "format": format,
        "status": status,
        "funnel": if allowed(&FUNNELS, &funnel) { Value::String(funnel) } else { Value::Null },
        "pillar": opt_v(clip(first(p, &["pilar", "pillar"]), 80)),
        "objective": opt_v(clip(first(p, &["objetivo", "objective"]), 500)),
        "cta": opt_v(clip(p.get("cta"), 200)),
        "campaign": opt_v(clip(first(p, &["campana", "campaña", "campaign"]), 120)),
        "caption": opt_v(clip(first(p, &["copy", "caption"]), 5000)),
        "hashtags": opt_v(clip(p.get("hashtags"), 1000)),
        "script": opt_v(clip(first(p, &["guion", "script"]), 8000)),
        "duration": opt_v(clip(first(p, &["duracion", "duration"]), 40)),
        "notes": opt_v(clip(first(p, &["notas", "notes"]), 5000)),
        "refs": refs,
        "production": Value::Object(production),
        "origin": "claude",
        "notify": false,
    }))
}

/// Lo que sale de leer un calendario pegado de Claude.
#[derive(Debug, Clone, Default)]
pub struct ParsedCalendar {
    pub rows: Vec<Value>,
    pub errors: Vec<String>,
    /// Las que no se leyeron por pasar de 120.
    pub skipped: usize,
}

/// `parseCalendar`: el bloque JSON que entrega Claude (una lista o `{ "publicaciones": [...] }`).
pub fn parse_calendar(raw: &str, client_id: &str) -> Result<ParsedCalendar, String> {
    let mut body = raw.replace('\r', "").replace(['\u{200B}', '\u{FE0F}'], "");
    if let Some(i) = body.find("```") {
        body = body[i + 3..].trim_start_matches("json").to_string();
        if let Some(j) = body.find("```") {
            body.truncate(j);
        }
    }
    let start = body.find(['[', '{']).ok_or("No encuentro el bloque JSON: pega lo que generó Claude empezando por [ o {.")?;
    let parsed: Value = serde_json::from_str(body[start..].trim()).map_err(|_| "El bloque JSON está incompleto o mal copiado: vuelve a copiarlo entero.".to_string())?;
    let items: Vec<Value> = match parsed {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove("publicaciones") {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    if items.is_empty() {
        return Err("No hay publicaciones dentro del bloque JSON.".into());
    }
    let mut out = ParsedCalendar { skipped: items.len().saturating_sub(120), ..Default::default() };
    for (i, p) in items.iter().take(120).enumerate() {
        match piece_to_row(p, client_id) {
            Ok(row) => out.rows.push(row),
            Err(e) => {
                let hint = p.get("titulo").and_then(Value::as_str).map(|t| format!(" «{}»", t.chars().take(42).collect::<String>())).unwrap_or_default();
                out.errors.push(format!("#{}{hint}: {e}", i + 1));
            }
        }
    }
    Ok(out)
}

/* ── Hoy en todos los portales ─────────────────────────────────────────── */

/// Lo de hoy en un portal, para «Hoy en todos tus clientes».
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TodayPortal {
    pub client_id: String,
    pub done: usize,
    pub doing: usize,
    pub minutes: f64,
    /// Publicaciones de hoy.
    pub posts_today: usize,
    /// Esperan el visto bueno del cliente.
    pub waiting_client: usize,
    /// El cliente pidió cambios o las rechazó.
    pub needs_studio: usize,
    /// Peticiones que el cliente ya entregó y hay que revisar.
    pub to_review: usize,
    /// Entregas sueltas sin ver.
    pub unseen: usize,
    pub meetings_requested: usize,
    pub meetings_today: usize,
}

impl TodayPortal {
    /// Lo que pide atención del estudio.
    pub fn attention(&self) -> usize {
        self.needs_studio + self.to_review + self.unseen + self.meetings_requested
    }
}

/// Junta lo de hoy por portal a partir de las filas de todos (las ve el estudio).
pub fn today_by_portal(today: &str, work: &[Value], content: &[Value], tasks: &[Value], subs: &[Value], meetings: &[Value], day_of: impl Fn(&str) -> String) -> BTreeMap<String, TodayPortal> {
    let mut out: BTreeMap<String, TodayPortal> = BTreeMap::new();
    let at = |row: &Value| -> String { str_of(row, "client_id").to_string() };
    for w in work.iter().filter(|w| str_of(w, "day") == today) {
        let e = out.entry(at(w)).or_default();
        match str_of(w, "status") {
            "done" => {
                e.done += 1;
                e.minutes += num(w, "minutes").unwrap_or(0.0);
            }
            "doing" => e.doing += 1,
            _ => {}
        }
    }
    for c in content {
        let item = ContentItem::from_row(c);
        let e = out.entry(at(c)).or_default();
        if item.date == today {
            e.posts_today += 1;
        }
        if item.waiting_client() {
            e.waiting_client += 1;
        }
        if item.needs_studio() {
            e.needs_studio += 1;
        }
    }
    for t in tasks.iter().filter(|t| str_of(t, "status") == "submitted") {
        out.entry(at(t)).or_default().to_review += 1;
    }
    for sub in subs.iter().filter(|x| str_of(x, "seen_at").is_empty() && str_of(x, "task_id").is_empty()) {
        out.entry(at(sub)).or_default().unseen += 1;
    }
    for m in meetings {
        let e = out.entry(at(m)).or_default();
        match str_of(m, "status") {
            "requested" => e.meetings_requested += 1,
            "confirmed" if day_of(str_of(m, "starts_at")) == today => e.meetings_today += 1,
            _ => {}
        }
    }
    for (id, e) in out.iter_mut() {
        e.client_id = id.clone();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: &str = "11111111-1111-1111-1111-111111111111";

    #[test]
    fn content_rows_follow_the_phone_and_the_database_rules() {
        let d = ContentDraft {
            title: "  Reel: así tostamos  ".into(),
            date: "2026-12-14".into(),
            time: "9.30".into(),
            channels: vec!["TikTok".into(), "instagram".into(), "inventada".into(), "tiktok".into()],
            format: "reel".into(),
            funnel: "atraccion".into(),
            link: "schwarck.com/x".into(),
            notify: true,
            ..Default::default()
        };
        let row = content_row(C, &d).unwrap();
        assert_eq!(row["title"], "Reel: así tostamos");
        assert_eq!(row["time"], "09:30");
        assert_eq!(row["channel"], "tiktok");
        assert_eq!(row["channels"], json!(["tiktok", "instagram"]));
        assert_eq!(row["status"], "review", "desde el estudio va a «Por aprobar», como en el teléfono");
        assert_eq!(row["link"], "https://schwarck.com/x");
        assert_eq!(row["pillar"], Value::Null);
        assert!(row.get("origin").is_none());
        assert_eq!(with_origin(row, "studio")["origin"], "studio");

        assert_eq!(content_row(C, &ContentDraft { date: "2026-12-14".into(), ..Default::default() }).unwrap_err(), "Ponle un título.");
        assert!(content_row(C, &ContentDraft { title: "x".into(), date: "14/12".into(), ..Default::default() }).is_err());
        assert!(content_row(C, &ContentDraft { title: "x".into(), date: "2026-12-14".into(), time: "25:00".into(), ..Default::default() }).is_err());
        assert!(content_row(C, &ContentDraft { title: "x".into(), date: "2026-12-14".into(), pillar: "p".repeat(81), ..Default::default() }).unwrap_err().contains("80"));
        assert!(content_row(C, &ContentDraft { title: "x".into(), date: "2026-12-14".into(), link: "no es un enlace".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn a_copy_goes_back_to_idea_without_the_client_verdict() {
        let item = ContentItem::from_row(&json!({
            "id": "a", "client_id": C, "title": "Post", "date": "2026-12-01", "status": "published",
            "channels": ["instagram"], "format": "post", "client_verdict": "approved", "client_note": "ok", "created_at": "x"
        }));
        let row = duplicate_row(&item, C);
        assert_eq!((row["title"].as_str(), row["status"].as_str(), row["notify"].as_bool()), (Some("Post (copia)"), Some("idea"), Some(false)));
        assert!(row.get("id").is_none() && row.get("client_verdict").is_none() && row.get("client_note").is_none());
    }

    #[test]
    fn tasks_posts_work_and_meetings_build_like_the_phone() {
        let t = task_row(C, &TaskDraft { title: "Mándanos el logo".into(), due_date: "2026-12-20".into(), notify: true, ..Default::default() }).unwrap();
        assert_eq!((t["expects"].as_str(), t["priority"].as_str(), t["status"].as_str()), (Some("file"), Some("normal"), Some("pending")));
        assert_eq!(task_status_patch("done", "T")["done_at"], "T");
        assert_eq!(task_status_patch("pending", "T")["done_at"], Value::Null);

        let p = post_row(C, &PostDraft { title: "Cerramos el sábado".into(), notify: true, notify_at: Some("2026-12-14T09:00:00-04:00".into()), ..Default::default() }, "NOW").unwrap();
        assert_eq!((p["kind"].as_str(), p["occurred_at"].as_str(), p["notify_at"].as_str()), (Some("announcement"), Some("NOW"), Some("2026-12-14T09:00:00-04:00")));
        assert!(post_row(C, &PostDraft::default(), "NOW").is_err());
        let p = with_author(post_row(C, &PostDraft { title: "x".into(), ..Default::default() }, "NOW").unwrap(), "studio", "Estudio");
        assert_eq!((p["origin"].as_str(), p["author"].as_str(), p.get("notify_at")), (Some("studio"), Some("Estudio"), None));

        let w = work_row(C, &WorkDraft { title: "Editar el reel".into(), minutes: Some(44.6), ..Default::default() }, "2026-12-13", "NOW").unwrap();
        assert_eq!((w["status"].as_str(), w["day"].as_str(), w["minutes"].as_i64(), w["done_at"].as_str()), (Some("done"), Some("2026-12-13"), Some(45), Some("NOW")));
        assert!(work_row(C, &WorkDraft { title: "x".into(), minutes: Some(2000.0), ..Default::default() }, "d", "n").is_err());
        assert_eq!((next_work_status("planned"), next_work_status("doing"), next_work_status("done")), ("doing", "done", "planned"));

        let m = meeting_row(C, &MeetingDraft { topic: "Revisión".into(), ..Default::default() }).unwrap();
        assert_eq!((m["mode"].as_str(), m["duration"].as_i64(), m["starts_at"].clone()), (Some("video"), Some(45), Value::Null));
        assert!(meeting_row(C, &MeetingDraft { topic: "x".into(), duration: Some(5.0), ..Default::default() }).is_err());
        let pending = MeetingItem { status: "requested".into(), ..Default::default() };
        assert!(meeting_status_patch(&pending, "confirmed").is_err());
        assert_eq!(meeting_confirm_patch("2026-12-15T15:00:00-04:00", "meet.google.com/abc", "").unwrap()["link"], "https://meet.google.com/abc");
    }

    #[test]
    fn report_lines_read_bullets_minutes_and_states() {
        let lines = report_lines("- Ajustar la paleta (45 min)\n• Plantilla de historias 1 h 30\n3. Programar posts [en curso]\nNinguna\n\n", "done");
        assert_eq!(lines.len(), 3);
        assert_eq!((lines[0].title.as_str(), lines[0].minutes), ("Ajustar la paleta", Some(45.0)));
        assert_eq!((lines[1].title.as_str(), lines[1].minutes), ("Plantilla de historias", Some(90.0)));
        assert_eq!((lines[2].title.as_str(), lines[2].status.as_str(), lines[2].minutes), ("Programar posts", "doing", None));

        let d = ReportDraft { lines: lines.clone(), blockers: "Falta el logo".into(), notify: true, ..Default::default() };
        let (work, report) = report_rows(C, &d, "2026-12-13", "2026-12-13T18:20:00Z").unwrap();
        assert_eq!(work.len(), 3);
        assert_eq!((work[2]["status"].as_str(), work[2]["done_at"].clone()), (Some("doing"), Value::Null));
        let report = report.unwrap();
        assert_eq!((report["day"].as_str(), report["sent_at"].as_str(), report["source"].as_str()), (Some("2026-12-13"), Some("18:20"), Some("escritorio")));
        assert!(report_rows(C, &ReportDraft::default(), "d", "n").is_err());
    }

    #[test]
    fn resources_metrics_leads_and_templates_check_their_values() {
        let link = resource_row(C, &ResourceDraft { title: "Guía de marca".into(), url: "https://drive.google.com/x".into(), kind: "doc".into(), notify: true, ..Default::default() }).unwrap();
        assert_eq!((link["kind"].as_str(), link["category"].as_str()), (Some("doc"), Some("General")));
        assert!(resource_row(C, &ResourceDraft { title: "x".into(), ..Default::default() }).is_err());
        let file = resource_row(C, &ResourceDraft { title: "Kit".into(), file: Some(("c/recursos/a-kit.pdf".into(), "kit.pdf".into(), 1200, "application/pdf".into())), ..Default::default() }).unwrap();
        assert_eq!((file["kind"].as_str(), file["url"].clone(), file["storage_path"].as_str()), (Some("doc"), Value::Null, Some("c/recursos/a-kit.pdf")));

        let values = BTreeMap::from([("reach", 41200.4), ("sales", 2900.555)]);
        let m = metric_row(C, "2026-12", "total", &values, "").unwrap();
        assert_eq!((m["month"].as_str(), m["reach"].as_i64(), m["sales"].as_f64(), m["clicks"].as_i64()), (Some("2026-12-01"), Some(41200), Some(2900.56), Some(0)));
        assert!(metric_row(C, "2026-12", "myspace", &values, "").is_err());
        assert!(metric_row(C, "2026-12", "total", &BTreeMap::from([("reach", -1.0)]), "").is_err());

        let l = lead_row(C, &LeadDraft { name: "Ana".into(), value: Some(0.0), ..Default::default() }, "2026-12-13").unwrap();
        assert_eq!((l["source"].as_str(), l["stage"].as_str(), l["value"].clone(), l["date"].as_str()), (Some("instagram"), Some("nuevo"), Value::Null, Some("2026-12-13")));
        assert!(lead_row(C, &LeadDraft::default(), "d").is_err());

        assert_eq!(template_row("task", "  Pedir logo ", json!({"title": "Logo"})).unwrap()["name"], "Pedir logo");
        assert!(template_row("otra", "x", json!({})).is_err());
    }

    #[test]
    fn claude_calendar_reads_like_the_phone() {
        let raw = "Aquí va:\n```json\n[\n {\"titulo\": \"Reel: tostado\", \"fecha\": \"14/12/2026\", \"hora\": \"6:30 pm\", \"redes\": [\"Instagram\", \"TikTok\"], \"formato\": \"reel\", \"estado\": \"revisión\", \"embudo\": \"atraccion\", \"diapositivas\": [], \"referencias\": [\"https://www.pinterest.com/pin/1\", \"no\"]},\n {\"titulo\": \"Sin fecha\", \"redes\": [\"instagram\"], \"formato\": \"post\"},\n {\"titulo\": \"Red rara\", \"fecha\": \"2026-12-15\", \"redes\": [\"myspace\"], \"formato\": \"post\"}\n]\n```\nListo.";
        let out = parse_calendar(raw, C).unwrap();
        assert_eq!(out.rows.len(), 1);
        let r = &out.rows[0];
        assert_eq!((r["date"].as_str(), r["time"].as_str(), r["status"].as_str(), r["origin"].as_str()), (Some("2026-12-14"), Some("18:30"), Some("review"), Some("claude")));
        assert_eq!(r["channels"], json!(["instagram", "tiktok"]));
        assert_eq!(r["refs"], json!([{ "url": "https://www.pinterest.com/pin/1", "label": "pinterest.com" }]));
        assert!(r["production"].get("slides").is_none(), "una lista vacía no se guarda");
        assert_eq!(out.errors, vec!["#2 «Sin fecha»: falta la fecha".to_string(), "#3 «Red rara»: falta la red (instagram, tiktok…)".to_string()]);
        assert!(parse_calendar("nada de json", C).is_err());
        assert!(parse_calendar("{\"publicaciones\": []}", C).is_err());
    }

    #[test]
    fn nexus_reports_split_into_done_doing_blockers_and_notes() {
        let text = "📋 REPORTE DIARIO\nFecha: 13/12/2026\nAsistente: Carla Pérez\nHora: 6:15 pm\n\nTareas realizadas:\n- Diseño del carrusel\n- Copys de la semana\n\nPendientes:\n• Editar el reel\n\nDificultades: Ninguna\nObservaciones:\nEl cliente pidió cambiar el color\n";
        assert!(is_nexus_report(text));
        let r = parse_nexus_report(text);
        assert_eq!(r.day.as_deref(), Some("2026-12-13"));
        assert_eq!(r.author.as_deref(), Some("Carla Pérez"));
        assert_eq!(r.sent_at.as_deref(), Some("18:15"));
        assert_eq!(r.done, vec!["Diseño del carrusel", "Copys de la semana"]);
        assert_eq!(r.doing, vec!["Editar el reel"]);
        assert_eq!(r.blockers, None);
        assert_eq!(r.notes.as_deref(), Some("El cliente pidió cambiar el color"));
        let d = nexus_to_draft(&r, "2026-12-14");
        assert_eq!((d.day.as_str(), d.lines.len(), d.lines[2].status.as_str()), ("2026-12-13", 3, "doing"));
    }

    #[test]
    fn today_counts_what_needs_the_studio_in_each_portal() {
        let (a, b) = ("a", "b");
        let work = [json!({"client_id": a, "day": "2026-12-13", "status": "done", "minutes": 30}), json!({"client_id": a, "day": "2026-12-13", "status": "doing"}), json!({"client_id": a, "day": "2026-12-12", "status": "done"})];
        let content = [json!({"client_id": b, "date": "2026-12-13", "status": "review"}), json!({"client_id": b, "date": "2026-12-20", "status": "review", "client_verdict": "changes"})];
        let tasks = [json!({"client_id": a, "status": "submitted"})];
        let subs = [json!({"client_id": b, "seen_at": null}), json!({"client_id": b, "task_id": "t", "seen_at": null})];
        let meetings = [json!({"client_id": a, "status": "requested"}), json!({"client_id": b, "status": "confirmed", "starts_at": "2026-12-13T15:00:00-04:00"})];
        let out = today_by_portal("2026-12-13", &work, &content, &tasks, &subs, &meetings, |iso| iso.chars().take(10).collect());
        let pa = &out["a"];
        assert_eq!((pa.done, pa.doing, pa.minutes, pa.to_review, pa.meetings_requested, pa.attention()), (1, 1, 30.0, 1, 1, 2));
        let pb = &out["b"];
        assert_eq!((pb.posts_today, pb.waiting_client, pb.needs_studio, pb.unseen, pb.meetings_today, pb.attention()), (1, 1, 1, 1, 1, 2));
    }

    #[test]
    fn labels_fall_back_to_the_raw_value() {
        assert_eq!(label_of(&CONTENT_STATUS, "review"), "Por aprobar");
        assert_eq!(label_of(&TASK_STATUS, "rara"), "rara");
        assert_eq!(month_start("2026-12-17").as_deref(), Some("2026-12-01"));
        assert_eq!(valid_link("").unwrap(), None);
    }
}
