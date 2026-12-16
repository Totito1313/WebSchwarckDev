//! Crecer › Portal de clientes › lo de cada portal, como en la app del teléfono en modo estudio:
//! el calendario de publicaciones (con la carga desde Claude), las peticiones y lo que entregan,
//! la cronología (el tablón y el reporte del día, también pegado de Nexus), los recursos, las
//! reuniones y los resultados (las cifras del mes y los leads del cliente), más las plantillas y
//! «Hoy en todos tus clientes» en el Resumen.
//!
//! Las filas y sus reglas están en `schwarck_core::portal_data` y las llamadas a Supabase en
//! `portal_data_io`, con la sesión del estudio: la base deja al estudio tocarlo todo y a cada
//! cliente solo ver lo de sus portales, según sus permisos.

use std::collections::BTreeMap;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, TimeZone};
use gpui::{AnyElement, ClipboardItem, Context, Div, ElementId, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Window};
use schwarck_core::models::{now_iso, today_iso};
use schwarck_core::portal::{self as pt, PortalClient};
use schwarck_core::portal_data::*;
use schwarck_core::portal_data_io as pdio;
use schwarck_ui::*;
use serde_json::{Value, json};

use crate::forms::{FieldKind, FieldSpec, Options};
use crate::portal_view::{block, conn_of};
use crate::shared::{count_text, fill_grid, more_menu, pick_menu, split_menu, stat, status_menu};
use crate::{ModalKind, SchwarckApp};

/// Las pestañas que trabajan sobre un portal.
pub const PORTAL_TABS: [&str; 5] = ["marketing", "peticiones", "cronologia", "recursos", "reuniones"];

pub fn is_portal_tab(tab: &str) -> bool {
    PORTAL_TABS.contains(&tab)
}

/// Los formularios de lo de cada portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalForm {
    Content,
    Import,
    Task,
    Post,
    Work,
    Report,
    Nexus,
    Resource,
    Meeting,
    Confirm,
    Metric,
    Lead,
    Template,
}

/// Estado de lo de cada portal.
#[derive(Default)]
pub struct ClienteUi {
    /// El portal elegido (su id).
    pub active: String,
    pub data: Option<PortalData>,
    pub loading: bool,
    pub error: String,
    /// El mes del calendario y de los resultados (`AAAA-MM`).
    pub month: String,
    pub cal_filter: &'static str,
    pub task_filter: &'static str,
    pub crono_view: &'static str,
    pub meet_filter: &'static str,
    pub templates: Option<Vec<TemplateItem>>,
    pub today: Option<BTreeMap<String, TodayPortal>>,
    pub today_loading: bool,
    /// El id de lo que se edita en el formulario abierto (vacío: nuevo).
    pub editing: String,
    /// Un trabajo con la red en marcha.
    pub busy: bool,
    /// El calendario de Claude ya revisado: (huella del texto, cuántas entran).
    pub import_checked: Option<(u64, usize)>,
    /// Un archivo recién subido para un recurso: (ruta, nombre, tamaño, tipo).
    pub uploaded: Option<(String, String, u64, String)>,
    /// Lo que se guarda como plantilla: (tipo, datos).
    pub template_src: Option<(&'static str, Value)>,
}

impl ClienteUi {
    fn filter(&self, tab: &str) -> &'static str {
        let f = match tab {
            "marketing" => self.cal_filter,
            "peticiones" => self.task_filter,
            "cronologia" => self.crono_view,
            "reuniones" => self.meet_filter,
            _ => "",
        };
        if !f.is_empty() {
            return f;
        }
        match tab {
            "marketing" => "todas",
            "peticiones" => "pending",
            "cronologia" => "tablon",
            "reuniones" => "pedidas",
            _ => "",
        }
    }
}

/* ── Fechas para leer ── */

const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const WEEKDAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];

fn this_month() -> String {
    today_iso().chars().take(7).collect()
}

fn month_title(ym: &str) -> String {
    let (y, m) = (ym.get(0..4).unwrap_or(""), ym.get(5..7).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1));
    let name = MONTHS.get(m.saturating_sub(1)).copied().unwrap_or("");
    format!("{}{} {y}", name.get(0..1).unwrap_or("").to_uppercase(), name.get(1..).unwrap_or(""))
}

fn shift_month(ym: &str, by: i32) -> String {
    let y: i32 = ym.get(0..4).and_then(|v| v.parse().ok()).unwrap_or(2026);
    let m: i32 = ym.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1);
    let total = y * 12 + (m - 1) + by;
    format!("{:04}-{:02}", total.div_euclid(12), total.rem_euclid(12) + 1)
}

/// «lun 14 dic».
fn day_text(day: &str) -> String {
    match NaiveDate::parse_from_str(day.get(0..10).unwrap_or(""), "%Y-%m-%d") {
        Ok(d) => format!("{} {} {}", WEEKDAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize].get(0..3).unwrap_or("")),
        Err(_) => day.to_string(),
    }
}

/// Día y hora de una marca de tiempo, en la hora de este equipo: («2026-12-15», «15:00»).
fn local_parts(iso: &str) -> (String, String) {
    match chrono::DateTime::parse_from_rfc3339(iso) {
        Ok(t) => {
            let l = t.with_timezone(&Local);
            (l.format("%Y-%m-%d").to_string(), l.format("%H:%M").to_string())
        }
        Err(_) => (iso.chars().take(10).collect(), String::new()),
    }
}

fn when_text(iso: &str) -> String {
    let (d, h) = local_parts(iso);
    if h.is_empty() { day_text(&d) } else { format!("{} · {h}", day_text(&d)) }
}

/// Día (`AAAA-MM-DD`) y hora (`HH:MM`) de este equipo como marca de tiempo con su zona.
fn to_iso(day: &str, time: &str) -> Result<String, String> {
    let d = valid_day(day).ok_or("Elige el día.")?;
    let t = valid_time(time).ok_or("La hora va como 15:30.")?;
    let naive = NaiveDateTime::parse_from_str(&format!("{d} {t}"), "%Y-%m-%d %H:%M").map_err(|_| "La fecha no es válida.".to_string())?;
    Local.from_local_datetime(&naive).single().map(|x| x.to_rfc3339()).ok_or_else(|| "Esa hora no existe en este día.".into())
}

fn number_text(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{:.1} M", v / 1_000_000.0).replace('.', ",")
    } else if v >= 10_000.0 {
        format!("{:.1} k", v / 1000.0).replace('.', ",")
    } else {
        crate::forms::amount_text_es(v)
    }
}

fn size_text(bytes: f64) -> String {
    if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0).replace('.', ",")
    } else {
        format!("{} KB", (bytes / 1024.0).round().max(1.0))
    }
}

/* ── Tonos e iconos ── */

const CONTENT_TONES: [(&str, &str, Tone); 6] = [
    ("idea", "Idea", Tone::Default),
    ("production", "Producción", Tone::Warning),
    ("review", "Por aprobar", Tone::Accent),
    ("approved", "Aprobada", Tone::Success),
    ("scheduled", "Programada", Tone::Blue),
    ("published", "Publicada", Tone::Purple),
];
const TASK_TONES: [(&str, &str, Tone); 3] = [("pending", "Por hacer", Tone::Warning), ("submitted", "En revisión", Tone::Accent), ("done", "Revisada", Tone::Success)];
const WORK_TONES: [(&str, &str, Tone); 3] = [("planned", "Planificada", Tone::Default), ("doing", "En curso", Tone::Warning), ("done", "Hecha", Tone::Success)];
const MEETING_TONES: [(&str, &str, Tone); 5] = [
    ("requested", "Pedida", Tone::Warning),
    ("confirmed", "Confirmada", Tone::Success),
    ("done", "Hecha", Tone::Default),
    ("cancelled", "Cancelada", Tone::Danger),
    ("declined", "Rechazada", Tone::Danger),
];
const LEAD_TONES: [(&str, &str, Tone); 6] = [
    ("nuevo", "Nuevo", Tone::Accent),
    ("contactado", "Contactado", Tone::Blue),
    ("calificado", "Calificado", Tone::Purple),
    ("propuesta", "Propuesta", Tone::Warning),
    ("ganado", "Ganado", Tone::Success),
    ("perdido", "Perdido", Tone::Danger),
];

fn channel_icon(ch: &str) -> IconName {
    match ch {
        "web" => IconName::Globe,
        "email" => IconName::Envelope,
        "youtube" => IconName::CirclePlay,
        "tiktok" => IconName::Play,
        "linkedin" => IconName::Briefcase,
        "facebook" => IconName::ThumbsUp,
        _ => IconName::Picture,
    }
}

fn post_icon(kind: &str) -> IconName {
    match kind {
        "update" => IconName::Rocket,
        "delivery" => IconName::Folder,
        "milestone" => IconName::Flag,
        "report" => IconName::ChartColumn,
        _ => IconName::Megaphone,
    }
}

fn post_tone(kind: &str) -> Tone {
    match kind {
        "update" => Tone::Accent,
        "delivery" => Tone::Success,
        "milestone" => Tone::Purple,
        "report" => Tone::Blue,
        _ => Tone::Warning,
    }
}

fn resource_icon(kind: &str) -> IconName {
    match kind {
        "doc" => IconName::FileText,
        "video" => IconName::CirclePlay,
        "image" => IconName::Picture,
        "file" => IconName::Paperclip,
        _ => IconName::Link,
    }
}

fn meeting_icon(mode: &str) -> IconName {
    match mode {
        "call" => IconName::Handset,
        "in_person" => IconName::MapPin,
        _ => IconName::Display,
    }
}

fn expects_icon(e: &str) -> IconName {
    match e {
        "link" => IconName::Link,
        "text" => IconName::FileText,
        "none" => IconName::Check,
        "any" => IconName::Paperclip,
        _ => IconName::FileArrowUp,
    }
}

fn tile(ico: IconName, tone: Tone, p: Palette) -> AnyElement {
    icon_tile(ico, 36.0, Some(tone), p).into_any_element()
}

/* ── Los formularios ── */

const NONE_FUNNEL: [(&str, &str); 5] = [("", "Sin papel"), ("atraccion", "Atracción"), ("autoridad", "Autoridad"), ("conversion", "Conversión"), ("comunidad", "Comunidad")];
const RESOURCE_LINK_KINDS: [(&str, &str); 4] = [("link", "Enlace"), ("doc", "Documento"), ("video", "Vídeo"), ("image", "Fotos")];

/// Título, botón, ancho, campos y nota de cada formulario.
pub fn form_fields(f: PortalForm, v: &BTreeMap<&'static str, String>) -> (String, String, f32, Vec<FieldSpec>, Option<String>) {
    use FieldKind::*;
    let editing = v.get("__id").is_some_and(|x| !x.is_empty());
    let pick = |e: bool, a: &str, b: &str| if e { a.to_string() } else { b.to_string() };
    let notify = || FieldSpec::new("notify", "Avisar al cliente", Switch).full().desc("Le llega un aviso a su teléfono.");
    match f {
        PortalForm::Content => (
            pick(editing, "Editar publicación", "Nueva publicación"),
            pick(editing, "Guardar", "Crear publicación"),
            720.0,
            vec![
                FieldSpec::new("title", "Título", Text).req("Ponle un título.").full().ph("Reel: así tostamos el café"),
                FieldSpec::new("date", "Día", Date).req("Elige el día."),
                FieldSpec::new("time", "Hora", Text).ph("18:30"),
                FieldSpec::new("channels", "Redes", Multi(&CHANNELS)).full(),
                FieldSpec::new("format", "Formato", Select(Options::Static(&FORMATS))),
                FieldSpec::new("status", "Estado", Select(Options::Static(&CONTENT_STATUS))).desc("«Por aprobar» se la enseña al cliente para que la apruebe."),
                FieldSpec::new("funnel", "Papel en el embudo", Select(Options::Static(&NONE_FUNNEL))),
                FieldSpec::new("pillar", "Pilar", Text).ph("Educativo"),
                FieldSpec::new("objective", "Objetivo", Text).full().ph("Que conozcan cómo tostamos"),
                FieldSpec::new("cta", "Llamada a la acción", Text).ph("Escríbenos por WhatsApp"),
                FieldSpec::new("campaign", "Campaña", Text).ph("Navidad"),
                FieldSpec::new("caption", "Copy", Area(4)).full().ph("El texto que acompaña la publicación"),
                FieldSpec::new("hashtags", "Hashtags", Text).full().ph("#cafe #especialidad"),
                FieldSpec::new("script", "Guion", Area(3)).full().ph("0–3 s: …"),
                FieldSpec::new("duration", "Duración", Text).ph("30 s"),
                FieldSpec::new("link", "Enlace", Text).ph("https://…").desc("La publicación ya en la red."),
                FieldSpec::new("notes", "Notas para producirla", Area(3)).full(),
                notify(),
            ],
            None,
        ),
        PortalForm::Import => (
            "Importar el calendario".into(),
            match v.get("__checked") {
                Some(n) if !n.is_empty() => format!("Importar {n}"),
                _ => "Revisar".into(),
            },
            720.0,
            vec![FieldSpec::new("json", "El bloque del calendario", Area(14)).req("Pega el bloque JSON.").full().ph("[ { \"titulo\": \"Reel: …\", \"fecha\": \"AAAA-MM-DD\", … } ]")],
            Some(v.get("__summary").filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| {
                "Entran como ideas, sin avisar al cliente: revísalas y pásalas a «Por aprobar» cuando estén listas. Primero se revisan; después, el botón dice cuántas entran.".into()
            })),
        ),
        PortalForm::Task => (
            pick(editing, "Editar petición", "Nueva petición"),
            pick(editing, "Guardar", "Pedírselo"),
            640.0,
            {
                let mut fields = vec![
                    FieldSpec::new("title", "Qué le pides", Text).req("Escribe qué le pides.").full().ph("Mándanos el logo en vectorial"),
                    FieldSpec::new("description", "Detalle", Area(3)).full().ph("En PDF o, si no lo tienes, una foto bien nítida."),
                    FieldSpec::new("due_date", "Para cuándo", Date),
                    FieldSpec::new("expects", "Qué tiene que mandar", Select(Options::Static(&TASK_EXPECTS))),
                    FieldSpec::new("priority", "Prioridad", Select(Options::Static(&TASK_PRIORITY))),
                ];
                if editing {
                    fields.push(FieldSpec::new("status", "Estado", Select(Options::Static(&TASK_STATUS))));
                }
                fields.push(notify());
                fields
            },
            None,
        ),
        PortalForm::Post => (
            pick(editing, "Editar anuncio", "Nuevo anuncio"),
            pick(editing, "Guardar", "Publicar en su tablón"),
            640.0,
            vec![
                FieldSpec::new("kind", "Tipo", Select(Options::Static(&POST_KINDS))),
                FieldSpec::new("pinned", "Fijarlo arriba", Switch),
                FieldSpec::new("title", "Título", Text).req("Ponle un título.").full().ph("Arrancamos la campaña de Navidad"),
                FieldSpec::new("body", "Texto", Area(5)).full(),
                FieldSpec::new("link", "Enlace", Text).full().ph("https://…"),
                FieldSpec::new("notify_day", "Avisar el día", Date).desc("Vacío: se ve y se avisa al momento."),
                FieldSpec::new("notify_time", "A la hora", Text).ph("09:00"),
                notify(),
            ],
            None,
        ),
        PortalForm::Work => (
            pick(editing, "Editar trabajo", "Trabajo puntual"),
            pick(editing, "Guardar", "Añadir al reporte"),
            640.0,
            vec![
                FieldSpec::new("title", "Qué se hizo", Text).req("Escribe qué se hizo.").full().ph("Editar el reel de tostado"),
                FieldSpec::new("status", "Estado", Select(Options::Static(&WORK_STATUS))).desc("«Planificada» no la ve el cliente."),
                FieldSpec::new("day", "Día", Date),
                FieldSpec::new("minutes", "Minutos", Amount),
                FieldSpec::new("category", "Categoría", Text).ph("Diseño"),
                FieldSpec::new("link", "Enlace", Text).full().ph("https://…"),
                FieldSpec::new("description", "Detalle", Area(3)).full(),
                notify(),
            ],
            None,
        ),
        PortalForm::Report => (
            "Reporte del día".into(),
            "Mandar el reporte".into(),
            720.0,
            vec![
                FieldSpec::new("day", "Día", Date),
                FieldSpec::new("author", "Quién lo manda", Text).ph("Carla"),
                FieldSpec::new("lines", "Lo que se hizo", Area(8))
                    .full()
                    .ph("- Diseño del carrusel (45 min)\n- Copys de la semana 1 h 30\n- Editar el reel [en curso]")
                    .desc("Una línea por tarea. «(45 min)» o «1 h 30» al final suma el tiempo; «[en curso]» o «[planificada]» cambia su estado."),
                FieldSpec::new("blockers", "Bloqueos", Area(2)).full().ph("Falta el logo en vectorial"),
                FieldSpec::new("notes", "Notas", Area(2)).full(),
                notify(),
            ],
            None,
        ),
        PortalForm::Nexus => (
            "Pegar el reporte de Nexus".into(),
            "Leer el reporte".into(),
            640.0,
            vec![FieldSpec::new("text", "El reporte, tal como llega", Area(14)).req("Pega el reporte.").full().ph("REPORTE DIARIO\nFecha: …\nTareas realizadas:\n- …")],
            Some("Se divide tarea por tarea y se abre «Reporte del día» para que lo revises antes de mandarlo.".into()),
        ),
        PortalForm::Resource => {
            let file = v.get("__file").is_some_and(|x| !x.is_empty());
            let mut fields = vec![FieldSpec::new("title", "Nombre", Text).req("Ponle un nombre.").full().ph("Guía de marca")];
            if !file {
                fields.push(FieldSpec::new("url", "Enlace", Text).req("Pega el enlace.").full().ph("https://drive.google.com/…"));
                fields.push(FieldSpec::new("kind", "Tipo", Select(Options::Static(&RESOURCE_LINK_KINDS))));
            }
            fields.push(FieldSpec::new("category", "Categoría", Text).ph("General"));
            fields.push(FieldSpec::new("description", "Descripción", Area(3)).full());
            fields.push(notify());
            (
                pick(editing, "Editar recurso", if file { "Compartir archivo" } else { "Nuevo recurso" }),
                pick(editing, "Guardar", "Compartir"),
                600.0,
                fields,
                file.then(|| format!("Archivo: {}", v.get("__file").cloned().unwrap_or_default())),
            )
        }
        PortalForm::Meeting => (
            pick(editing, "Editar reunión", "Nueva reunión"),
            pick(editing, "Guardar", "Agendar"),
            640.0,
            vec![
                FieldSpec::new("topic", "De qué es", Text).req("Escribe de qué es la reunión.").full().ph("Revisión del calendario"),
                FieldSpec::new("day", "Día", Date),
                FieldSpec::new("time", "Hora", Text).ph("15:00"),
                FieldSpec::new("mode", "Cómo", Select(Options::Static(&MEETING_MODES))),
                FieldSpec::new("duration", "Minutos", Amount).ph("45"),
                FieldSpec::new("link", "Enlace de la llamada", Text).full().ph("https://meet.google.com/…"),
                FieldSpec::new("place", "Lugar", Text).full().ph("Si es en persona"),
                FieldSpec::new("notes", "Notas", Area(2)).full(),
                FieldSpec::new("studio_note", "Nota para el cliente", Area(2)).full(),
            ],
            None,
        ),
        PortalForm::Confirm => (
            "Confirmar la reunión".into(),
            "Confirmar".into(),
            560.0,
            vec![
                FieldSpec::new("day", "Día", Date).req("Elige el día."),
                FieldSpec::new("time", "Hora", Text).req("Escribe la hora.").ph("15:00"),
                FieldSpec::new("link", "Enlace de la llamada", Text).full().ph("https://meet.google.com/…"),
                FieldSpec::new("place", "Lugar", Text).full().ph("Si es en persona"),
            ],
            v.get("__options").filter(|o| !o.is_empty()).map(|o| format!("Propuso: {o}.")),
        ),
        PortalForm::Metric => {
            let mut fields = vec![
                FieldSpec::new("month", "Mes", Date).req("Elige el mes.").desc("Cualquier día del mes."),
                FieldSpec::new("channel", "Red", Select(Options::Static(&METRIC_CHANNELS))),
            ];
            fields.extend(METRIC_FIELDS.iter().map(|(k, label, _)| FieldSpec::new(k, *label, Amount)));
            fields.push(FieldSpec::new("notes", "Notas", Area(2)).full());
            ("Cifras del mes".into(), "Guardar cifras".into(), 680.0, fields, Some("Una fila por mes y red: si ya había cifras, se cambian. Lo que quede vacío cuenta como 0.".into()))
        }
        PortalForm::Lead => (
            pick(editing, "Editar lead", "Nuevo lead"),
            pick(editing, "Guardar", "Añadir lead"),
            600.0,
            vec![
                FieldSpec::new("name", "Nombre", Text).req("Escribe el nombre.").full().ph("Ana Pérez"),
                FieldSpec::new("contact", "Contacto", Text).ph("+58 412 …"),
                FieldSpec::new("source", "De dónde llegó", Select(Options::Static(&LEAD_SOURCES))),
                FieldSpec::new("stage", "Etapa", Select(Options::Static(&LEAD_STAGES))),
                FieldSpec::new("value", "Valor", Amount),
                FieldSpec::new("date", "Día", Date),
                FieldSpec::new("campaign", "Campaña", Text),
                FieldSpec::new("notes", "Notas", Area(3)).full(),
            ],
            None,
        ),
        PortalForm::Template => (
            "Guardar como plantilla".into(),
            "Guardar plantilla".into(),
            520.0,
            vec![FieldSpec::new("name", "Nombre de la plantilla", Text).req("Ponle un nombre.").full().ph("Reel de proceso")],
            Some("Sirve para todos los portales: sale en «Nueva publicación» o «Nueva petición».".into()),
        ),
    }
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

fn amount(v: &BTreeMap<&'static str, String>, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| crate::forms::parse_amount_es(x))
}

fn txt(v: &BTreeMap<&'static str, String>, k: &str) -> String {
    v.get(k).map(|x| x.trim().to_string()).unwrap_or_default()
}

fn on(v: &BTreeMap<&'static str, String>, k: &str) -> bool {
    v.get(k).is_some_and(|x| !x.is_empty())
}

fn flag(b: bool) -> String {
    if b { "1".into() } else { String::new() }
}

/* ── Acciones ── */

impl SchwarckApp {
    /// Los portales activos que se conocen.
    pub(crate) fn pc_portals(&self) -> Vec<PortalClient> {
        self.known_portals().map(|l| l.iter().filter(|c| !c.archived).cloned().collect()).unwrap_or_default()
    }

    pub(crate) fn pc_active(&self) -> Option<PortalClient> {
        let list = self.pc_portals();
        list.iter().find(|c| c.id == self.portal.work.active).cloned().or_else(|| list.into_iter().next())
    }

    /// Al entrar en una pestaña de un portal: los portales y lo del elegido.
    pub fn pc_enter(&mut self, cx: &mut Context<Self>) {
        if self.portal.portals.is_none() {
            self.portal_load_portals(cx);
        }
        if self.portal.work.month.is_empty() {
            self.portal.work.month = this_month();
        }
        let fresh = self.portal.work.data.as_ref().is_some_and(|d| d.client_id == self.portal.work.active);
        if !fresh {
            self.pc_reload(cx);
        }
    }

    pub fn pc_pick(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.portal.work.active == id {
            return;
        }
        self.portal.work.active = id.to_string();
        self.portal.work.data = None;
        self.pc_reload(cx);
    }

    /// Vuelve a traer lo del portal elegido (y las plantillas).
    pub fn pc_reload(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.pc_active() else {
            // Aún sin portales: se cargan y se vuelve a intentar al dibujar.
            return;
        };
        if self.portal.work.loading {
            return;
        }
        self.portal.work.active = active.id.clone();
        self.portal.work.loading = true;
        let id = active.id.clone();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                let data = block(pdio::load_portal(&c, &id))?;
                let templates = block(pdio::load_templates(&c)).ok();
                Ok((data, templates))
            },
            |this, r, cx| {
                this.portal.work.loading = false;
                match r {
                    Ok((data, templates)) => {
                        if data.client_id == this.portal.work.active {
                            this.portal.work.data = Some(data);
                        }
                        if templates.is_some() {
                            this.portal.work.templates = templates;
                        }
                        this.portal.work.error.clear();
                    }
                    Err(e) => this.portal.work.error = e,
                }
                cx.notify();
            },
        );
    }

    /// «Hoy en todos tus clientes».
    pub fn pc_load_today(&mut self, cx: &mut Context<Self>) {
        if self.portal.work.today_loading {
            return;
        }
        self.portal.work.today_loading = true;
        let today = today_iso();
        self.portal_job(
            cx,
            move |db, _| block(pdio::load_today(&conn_of(&db)?, &today, |iso| local_parts(iso).0)),
            |this, r, cx| {
                this.portal.work.today_loading = false;
                if let Ok(t) = r {
                    this.portal.work.today = Some(t);
                }
                cx.notify();
            },
        );
    }

    /// Un cambio contra Supabase: al terminar, el aviso y lo del portal de nuevo.
    fn pc_do(&mut self, ok: impl Into<String>, cx: &mut Context<Self>, work: impl FnOnce(&pdio_conn::Conn, &str) -> Result<(), String> + Send + 'static) {
        let Some(active) = self.pc_active() else { return };
        let ok = ok.into();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                work(&c, &active.id)
            },
            move |this, r, cx| {
                match r {
                    Ok(()) => {
                        if !ok.is_empty() {
                            this.push_toast(ok, Tone::Success, cx);
                        }
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
                this.pc_reload(cx);
                this.pc_load_today(cx);
                this.sync_quiet(cx);
            },
        );
    }

    /// Guarda lo de un formulario: si va bien se cierra; si no, el error queda en el formulario.
    fn pc_save(&mut self, ok: impl Into<String>, cx: &mut Context<Self>, work: impl FnOnce(&pdio_conn::Conn, &str) -> Result<(), String> + Send + 'static) {
        let Some(active) = self.pc_active() else { return };
        if self.portal.work.busy {
            return;
        }
        self.portal.work.busy = true;
        let ok = ok.into();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                work(&c, &active.id)
            },
            move |this, r, cx| {
                this.portal.work.busy = false;
                match r {
                    Ok(()) => {
                        this.portal.work.editing.clear();
                        this.portal.work.uploaded = None;
                        this.close_modal(cx);
                        if !ok.is_empty() {
                            this.push_toast(ok, Tone::Success, cx);
                        }
                        this.pc_reload(cx);
                        this.pc_load_today(cx);
                    }
                    Err(e) => this.form_error = Some(SharedString::from(e)),
                }
                cx.notify();
            },
        );
    }

    fn pc_item_open(&mut self, form: PortalForm, id: &str, values: BTreeMap<&'static str, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.portal.work.editing = id.to_string();
        let mut values = values;
        values.insert("__id", id.to_string());
        self.prefill_form(ModalKind::PortalItem(form), values, window, cx);
    }

    /// Abre un formulario: nuevo (`id` vacío) o con lo que ya hay.
    pub fn pc_open(&mut self, form: PortalForm, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.portal.work.data.clone() else { return };
        let today = today_iso();
        let v: BTreeMap<&'static str, String> = match form {
            PortalForm::Content => match data.content.iter().find(|c| c.id == id) {
                Some(c) => BTreeMap::from([
                    ("title", c.title.clone()),
                    ("date", c.date.clone()),
                    ("time", c.time.clone()),
                    ("channels", c.channels.join(",")),
                    ("format", c.format.clone()),
                    ("status", c.status.clone()),
                    ("funnel", c.funnel.clone()),
                    ("pillar", c.pillar.clone()),
                    ("objective", c.objective.clone()),
                    ("cta", c.cta.clone()),
                    ("campaign", c.campaign.clone()),
                    ("caption", c.caption.clone()),
                    ("hashtags", c.hashtags.clone()),
                    ("script", c.script.clone()),
                    ("duration", c.duration.clone()),
                    ("link", c.link.clone()),
                    ("notes", c.notes.clone()),
                    ("notify", "1".to_string()),
                ]),
                None => BTreeMap::from([
                    ("date", if self.portal.work.month == this_month() || self.portal.work.month.is_empty() { today.clone() } else { format!("{}-01", self.portal.work.month) }),
                    ("time", "18:00".into()),
                    ("channels", "instagram".into()),
                    ("format", "post".into()),
                    ("status", "review".into()),
                    ("notify", "1".into()),
                ]),
            },
            PortalForm::Task => match data.tasks.iter().find(|t| t.id == id) {
                Some(t) => BTreeMap::from([
                    ("title", t.title.clone()),
                    ("description", t.description.clone()),
                    ("due_date", t.due_date.clone()),
                    ("expects", t.expects.clone()),
                    ("priority", t.priority.clone()),
                    ("status", t.status.clone()),
                    ("notify", "1".to_string()),
                ]),
                None => BTreeMap::from([("expects", "file".into()), ("priority", "normal".into()), ("notify", "1".into())]),
            },
            PortalForm::Post => match data.posts.iter().find(|x| x.id == id) {
                Some(x) => {
                    let (nd, nt) = if x.notify_at.is_empty() { (String::new(), String::new()) } else { local_parts(&x.notify_at) };
                    BTreeMap::from([
                        ("kind", x.kind.clone()),
                        ("pinned", flag(x.pinned)),
                        ("title", x.title.clone()),
                        ("body", x.body.clone()),
                        ("link", x.link.clone()),
                        ("notify_day", nd),
                        ("notify_time", nt),
                        ("notify", "1".to_string()),
                    ])
                }
                None => BTreeMap::from([("kind", if id.is_empty() { "announcement".into() } else { id.to_string() }), ("notify", "1".into())]),
            },
            PortalForm::Work => match data.work.iter().find(|w| w.id == id) {
                Some(w) => BTreeMap::from([
                    ("title", w.title.clone()),
                    ("status", w.status.clone()),
                    ("day", w.day.clone()),
                    ("minutes", w.minutes.map(crate::forms::amount_text_es).unwrap_or_default()),
                    ("category", w.category.clone()),
                    ("link", w.link.clone()),
                    ("description", w.description.clone()),
                    ("notify", "1".to_string()),
                ]),
                None => BTreeMap::from([("status", "done".into()), ("day", today.clone()), ("notify", "1".into())]),
            },
            PortalForm::Report => BTreeMap::from([("day", today.clone()), ("author", self.chat_author_name()), ("notify", "1".into())]),
            PortalForm::Meeting => match data.meetings.iter().find(|m| m.id == id) {
                Some(m) => {
                    let (d, t) = if m.starts_at.is_empty() { (String::new(), String::new()) } else { local_parts(&m.starts_at) };
                    BTreeMap::from([
                        ("topic", m.topic.clone()),
                        ("day", d),
                        ("time", t),
                        ("mode", m.mode.clone()),
                        ("duration", m.duration.map(crate::forms::amount_text_es).unwrap_or_default()),
                        ("link", m.link.clone()),
                        ("place", m.place.clone()),
                        ("notes", m.notes.clone()),
                        ("studio_note", m.studio_note.clone()),
                    ])
                }
                None => BTreeMap::from([("day", today.clone()), ("time", "15:00".into()), ("mode", "video".into()), ("duration", "45".into())]),
            },
            PortalForm::Confirm => {
                let Some(m) = data.meetings.iter().find(|m| m.id == id) else { return };
                let first = m.options.first().map(|o| local_parts(o)).unwrap_or_else(|| (today.clone(), "15:00".into()));
                BTreeMap::from([
                    ("day", first.0),
                    ("time", first.1),
                    ("link", m.link.clone()),
                    ("place", m.place.clone()),
                    ("__options", m.options.iter().map(|o| when_text(o)).collect::<Vec<_>>().join(", ")),
                ])
            }
            PortalForm::Metric => {
                let month = if id.is_empty() { format!("{}-01", self.portal.work.month) } else { id.split('|').next().unwrap_or("").to_string() };
                let channel = id.split('|').nth(1).unwrap_or("total").to_string();
                let found = data.metrics.iter().find(|m| m.month == month && m.channel == channel);
                let mut v = BTreeMap::from([("month", month.clone()), ("channel", channel.clone())]);
                if let Some(m) = found {
                    for (k, _, _) in METRIC_FIELDS {
                        v.insert(k, m.values.get(k).map(|x| crate::forms::amount_text_es(*x)).unwrap_or_default());
                    }
                    v.insert("notes", m.notes.clone());
                }
                self.portal.work.editing.clear();
                return self.prefill_form(ModalKind::PortalItem(form), v, window, cx);
            }
            PortalForm::Lead => match data.leads.iter().find(|l| l.id == id) {
                Some(l) => BTreeMap::from([
                    ("name", l.name.clone()),
                    ("contact", l.contact.clone()),
                    ("source", l.source.clone()),
                    ("stage", l.stage.clone()),
                    ("value", l.value.map(crate::forms::amount_text_es).unwrap_or_default()),
                    ("date", l.date.clone()),
                    ("campaign", l.campaign.clone()),
                    ("notes", l.notes.clone()),
                ]),
                None => BTreeMap::from([("source", "instagram".into()), ("stage", "nuevo".into()), ("date", today.clone())]),
            },
            PortalForm::Resource => match data.resources.iter().find(|r| r.id == id) {
                Some(r) => BTreeMap::from([
                    ("title", r.title.clone()),
                    ("url", r.url.clone()),
                    ("kind", r.kind.clone()),
                    ("category", r.category.clone()),
                    ("description", r.description.clone()),
                    ("__file", r.file_name.clone()),
                    ("notify", "1".to_string()),
                ]),
                None => BTreeMap::from([("kind", "link".into()), ("category", "General".into()), ("notify", "1".into())]),
            },
            PortalForm::Import | PortalForm::Nexus | PortalForm::Template => BTreeMap::new(),
        };
        // Los que se crean con un valor de partida (un tipo de anuncio) no se editan.
        let edit_id = match form {
            PortalForm::Post if !data.posts.iter().any(|x| x.id == id) => "",
            PortalForm::Confirm => id,
            _ => id,
        };
        self.portal.work.import_checked = None;
        self.pc_item_open(form, edit_id, v, window, cx);
    }

    fn chat_author_name(&self) -> String {
        let name = self.pdf_brand().name;
        if name.trim().is_empty() { "Estudio".to_string() } else { name }
    }

    /// Lo que se manda al pulsar el botón del formulario.
    pub fn pc_submit(&mut self, f: PortalForm, v: &BTreeMap<&'static str, String>, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.portal.work.editing.clone();
        let editing = (!id.is_empty()).then(|| id.clone());
        let (today, now) = (today_iso(), now_iso());
        let author = self.chat_author_name();
        match f {
            PortalForm::Content => {
                let d = ContentDraft {
                    title: txt(v, "title"),
                    date: txt(v, "date"),
                    time: txt(v, "time"),
                    channels: txt(v, "channels").split(',').filter(|x| !x.is_empty()).map(str::to_string).collect(),
                    format: txt(v, "format"),
                    status: txt(v, "status"),
                    funnel: txt(v, "funnel"),
                    pillar: txt(v, "pillar"),
                    objective: txt(v, "objective"),
                    cta: txt(v, "cta"),
                    caption: txt(v, "caption"),
                    hashtags: txt(v, "hashtags"),
                    script: txt(v, "script"),
                    duration: txt(v, "duration"),
                    campaign: txt(v, "campaign"),
                    notes: txt(v, "notes"),
                    link: txt(v, "link"),
                    notify: on(v, "notify"),
                };
                if let Err(e) = content_row("x", &d) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Publicación guardada" } else { "Publicación creada" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_content(c, cid, editing.as_deref(), &d)));
            }
            PortalForm::Import => {
                let text = txt(v, "json");
                let Some(active) = self.pc_active() else { return };
                let parsed = match parse_calendar(&text, &active.id) {
                    Ok(p) => p,
                    Err(e) => return self.pc_form_error(e, cx),
                };
                let h = hash(&text);
                let ready = self.portal.work.import_checked.is_some_and(|(x, _)| x == h);
                if !ready || parsed.rows.is_empty() {
                    let mut msg = format!("{} listas para entrar.", count_text(parsed.rows.len(), "publicación", "publicaciones"));
                    if !parsed.errors.is_empty() {
                        msg.push_str(&format!(" No entran: {}.", parsed.errors.join("; ")));
                    }
                    if parsed.skipped > 0 {
                        msg.push_str(&format!(" Se leen 120 como mucho: quedan {} fuera.", parsed.skipped));
                    }
                    self.portal.work.import_checked = (!parsed.rows.is_empty()).then_some((h, parsed.rows.len()));
                    self.form_values.insert("__checked", if parsed.rows.is_empty() { String::new() } else { parsed.rows.len().to_string() });
                    self.form_values.insert("__summary", msg.clone());
                    self.form_values.insert("json", text);
                    if parsed.rows.is_empty() {
                        return self.pc_form_error(msg, cx);
                    }
                    self.form_error = None;
                    return cx.notify();
                }
                let rows = parsed.rows;
                let n = rows.len();
                self.pc_save(format!("{} en el calendario, como ideas", count_text(n, "publicación", "publicaciones")), cx, move |c, _| block(pdio::import_content(c, &rows)).map(|_| ()));
            }
            PortalForm::Task => {
                let d = TaskDraft {
                    title: txt(v, "title"),
                    description: txt(v, "description"),
                    due_date: txt(v, "due_date"),
                    expects: txt(v, "expects"),
                    priority: txt(v, "priority"),
                    status: txt(v, "status"),
                    notify: on(v, "notify"),
                };
                if let Err(e) = task_row("x", &d) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Petición guardada" } else { "Petición enviada a su portal" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_task(c, cid, editing.as_deref(), &d)));
            }
            PortalForm::Post => {
                let (nd, nt) = (txt(v, "notify_day"), txt(v, "notify_time"));
                let notify_at = if nd.is_empty() {
                    editing.as_ref().map(|_| String::new())
                } else {
                    match to_iso(&nd, if nt.is_empty() { "09:00" } else { &nt }) {
                        Ok(at) => Some(at),
                        Err(e) => return self.pc_form_error(e, cx),
                    }
                };
                let d = PostDraft { kind: txt(v, "kind"), title: txt(v, "title"), body: txt(v, "body"), link: txt(v, "link"), pinned: on(v, "pinned"), notify: on(v, "notify"), notify_at, occurred_at: String::new() };
                if let Err(e) = post_row("x", &d, &now) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Anuncio guardado" } else { "Anuncio publicado en su tablón" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_post(c, cid, editing.as_deref(), &d, &author, &now)));
            }
            PortalForm::Work => {
                let d = WorkDraft {
                    title: txt(v, "title"),
                    status: txt(v, "status"),
                    day: txt(v, "day"),
                    minutes: amount(v, "minutes"),
                    category: txt(v, "category"),
                    description: txt(v, "description"),
                    link: txt(v, "link"),
                    notify: on(v, "notify"),
                    notify_at: None,
                };
                if let Err(e) = work_row("x", &d, &today, &now) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Trabajo guardado" } else { "Trabajo añadido al reporte" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_work(c, cid, editing.as_deref(), &d, &today, &now)));
            }
            PortalForm::Report => {
                let d = ReportDraft {
                    day: txt(v, "day"),
                    lines: report_lines(&txt(v, "lines"), "done"),
                    author: txt(v, "author"),
                    blockers: txt(v, "blockers"),
                    notes: txt(v, "notes"),
                    sent_at: String::new(),
                    notify: on(v, "notify"),
                };
                if let Err(e) = report_rows("x", &d, &today, &now) {
                    return self.pc_form_error(e, cx);
                }
                let n = d.lines.len();
                self.pc_save(format!("Reporte mandado: {}", count_text(n, "línea", "líneas")), cx, move |c, cid| block(pdio::save_report(c, cid, &d, &today, &now)).map(|_| ()));
            }
            PortalForm::Nexus => {
                let text = txt(v, "text");
                if !is_nexus_report(&text) {
                    return self.pc_form_error("No parece un reporte de Nexus: tiene que traer «Reporte diario» y «Tareas realizadas».".into(), cx);
                }
                let draft = nexus_to_draft(&parse_nexus_report(&text), &today);
                let lines: Vec<String> = draft
                    .lines
                    .iter()
                    .map(|l| format!("- {}{}", l.title, if l.status == "doing" { " [en curso]" } else { "" }))
                    .collect();
                let values = BTreeMap::from([
                    ("day", draft.day.clone()),
                    ("author", draft.author.clone()),
                    ("lines", lines.join("\n")),
                    ("blockers", draft.blockers.clone()),
                    ("notes", draft.notes.clone()),
                    ("notify", "1".to_string()),
                ]);
                self.portal.work.editing.clear();
                self.prefill_form(ModalKind::PortalItem(PortalForm::Report), values, window, cx);
            }
            PortalForm::Resource => {
                if editing.is_none() && on(v, "__file") && self.portal.work.uploaded.is_none() {
                    return self.pc_form_error("Espera un momento: el archivo aún se está subiendo.".into(), cx);
                }
                let file = if editing.is_some() { None } else { self.portal.work.uploaded.clone() };
                let d = ResourceDraft {
                    title: txt(v, "title"),
                    kind: txt(v, "kind"),
                    category: txt(v, "category"),
                    description: txt(v, "description"),
                    url: txt(v, "url"),
                    file: file.clone(),
                    notify: on(v, "notify"),
                    notify_at: None,
                };
                // Al editar un archivo se conserva el archivo: solo cambian nombre, categoría y descripción.
                let keep_file = editing.as_ref().and_then(|id| self.portal.work.data.as_ref().and_then(|x| x.resources.iter().find(|r| &r.id == id).cloned())).filter(|r| !r.storage_path.is_empty());
                let d = match keep_file {
                    Some(r) => ResourceDraft { file: Some((r.storage_path.clone(), r.file_name.clone(), r.size.unwrap_or(0.0) as u64, r.mime.clone())), ..d },
                    None => d,
                };
                if let Err(e) = resource_row("x", &d) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Recurso guardado" } else { "Recurso compartido en su portal" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_resource(c, cid, editing.as_deref(), &d)));
            }
            PortalForm::Meeting => {
                let (day, time) = (txt(v, "day"), txt(v, "time"));
                let starts_at = if day.is_empty() && time.is_empty() {
                    String::new()
                } else {
                    match to_iso(&day, &time) {
                        Ok(at) => at,
                        Err(e) => return self.pc_form_error(e, cx),
                    }
                };
                let d = MeetingDraft {
                    topic: txt(v, "topic"),
                    mode: txt(v, "mode"),
                    duration: amount(v, "duration"),
                    starts_at,
                    link: txt(v, "link"),
                    place: txt(v, "place"),
                    notes: txt(v, "notes"),
                    studio_note: txt(v, "studio_note"),
                };
                if let Err(e) = meeting_row("x", &d) {
                    return self.pc_form_error(e, cx);
                }
                if editing.is_none() && d.starts_at.is_empty() {
                    return self.pc_form_error("Ponle día y hora a la reunión.".into(), cx);
                }
                let ok = if editing.is_some() { "Reunión guardada" } else { "Reunión agendada y confirmada" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_meeting(c, cid, editing.as_deref(), &d, &author)));
            }
            PortalForm::Confirm => {
                let Some(id) = editing else { return };
                let at = match to_iso(&txt(v, "day"), &txt(v, "time")) {
                    Ok(at) => at,
                    Err(e) => return self.pc_form_error(e, cx),
                };
                let patch = match meeting_confirm_patch(&at, &txt(v, "link"), &txt(v, "place")) {
                    Ok(p) => p,
                    Err(e) => return self.pc_form_error(e, cx),
                };
                self.pc_save("Reunión confirmada: le llega el aviso", cx, move |c, _| block(pdio::patch_meeting(c, &id, &patch)));
            }
            PortalForm::Metric => {
                let month = txt(v, "month");
                let channel = Some(txt(v, "channel")).filter(|x| !x.is_empty()).unwrap_or_else(|| "total".into());
                let values: BTreeMap<&str, f64> = METRIC_FIELDS.iter().map(|(k, _, _)| (*k, amount(v, k).unwrap_or(0.0))).collect();
                let notes = txt(v, "notes");
                if let Err(e) = metric_row("x", &month, &channel, &values, &notes) {
                    return self.pc_form_error(e, cx);
                }
                self.pc_save("Cifras guardadas: las ve en Rendimiento y en su informe", cx, move |c, cid| {
                    let values: BTreeMap<&str, f64> = values;
                    block(pdio::save_metric(c, cid, &month, &channel, &values, &notes))
                });
            }
            PortalForm::Lead => {
                let d = LeadDraft {
                    name: txt(v, "name"),
                    contact: txt(v, "contact"),
                    source: txt(v, "source"),
                    stage: txt(v, "stage"),
                    value: amount(v, "value"),
                    date: txt(v, "date"),
                    campaign: txt(v, "campaign"),
                    notes: txt(v, "notes"),
                };
                if let Err(e) = lead_row("x", &d, &today) {
                    return self.pc_form_error(e, cx);
                }
                let ok = if editing.is_some() { "Lead guardado" } else { "Lead añadido" };
                self.pc_save(ok, cx, move |c, cid| block(pdio::save_lead(c, cid, editing.as_deref(), &d, &today)));
            }
            PortalForm::Template => {
                let Some((kind, data)) = self.portal.work.template_src.clone() else { return };
                let name = txt(v, "name");
                if let Err(e) = template_row(kind, &name, data.clone()) {
                    return self.pc_form_error(e, cx);
                }
                self.pc_save("Plantilla guardada", cx, move |c, _| block(pdio::save_template(c, kind, &name, data)));
            }
        }
        let _ = window;
    }

    fn pc_form_error(&mut self, e: String, cx: &mut Context<Self>) {
        self.form_error = Some(SharedString::from(e));
        cx.notify();
    }

    /* Cambios desde los menús de cada fila */

    pub fn pc_content_status(&mut self, id: &str, status: &'static str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let ok = format!("Ahora está en «{}»", label_of(&CONTENT_STATUS, status));
        self.pc_do(ok, cx, move |c, _| block(pdio::patch_content(c, &id, &json!({ "status": status }))));
    }

    pub fn pc_task_status(&mut self, id: &str, status: &'static str, cx: &mut Context<Self>) {
        let (id, now) = (id.to_string(), now_iso());
        self.pc_do(format!("Petición: {}", label_of(&TASK_STATUS, status).to_lowercase()), cx, move |c, _| block(pdio::set_task_status(c, &id, status, &now)));
    }

    pub fn pc_work_status(&mut self, id: &str, status: &'static str, cx: &mut Context<Self>) {
        let (id, now) = (id.to_string(), now_iso());
        self.pc_do("", cx, move |c, _| block(pdio::set_work_status(c, &id, status, &now)));
    }

    pub fn pc_meeting_status(&mut self, id: &str, status: &'static str, cx: &mut Context<Self>) {
        let Some(m) = self.portal.work.data.as_ref().and_then(|d| d.meetings.iter().find(|m| m.id == id).cloned()) else { return };
        let patch = match meeting_status_patch(&m, status) {
            Ok(p) => p,
            Err(e) => return self.push_toast(e, Tone::Warning, cx),
        };
        let id = id.to_string();
        self.pc_do(format!("Reunión {}", label_of(&MEETING_STATUS, status).to_lowercase()), cx, move |c, _| block(pdio::patch_meeting(c, &id, &patch)));
    }

    pub fn pc_lead_stage(&mut self, id: &str, stage: &'static str, cx: &mut Context<Self>) {
        let id = id.to_string();
        self.pc_do("", cx, move |c, _| block(pdio::set_lead_stage(c, &id, stage)));
    }

    pub fn pc_mark_seen(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let now = now_iso();
        let n = ids.len();
        self.pc_do(if n > 1 { format!("{} marcadas como vistas", n) } else { String::new() }, cx, move |c, _| block(pdio::mark_seen(c, &ids, &now)));
    }

    /// Abre lo que mandó el cliente o un recurso: su enlace o el archivo del bucket (firmado).
    pub fn pc_open_file(&mut self, url: &str, path: &str, cx: &mut Context<Self>) {
        if !path.is_empty() {
            self.portal_chat_open_file(path.to_string(), cx);
        } else if url.starts_with("http://") || url.starts_with("https://") {
            cx.open_url(url);
        }
    }

    pub fn pc_ask_delete(&mut self, table: &'static str, id: &str, heading: String, message: &str, cx: &mut Context<Self>) {
        self.portal_confirm("__portal_row__", vec![table.into(), id.into()], heading, message.into(), cx);
    }

    /// Lo que confirma el aviso de borrar.
    pub fn pc_delete_now(&mut self, table: &str, id: &str, cx: &mut Context<Self>) {
        let (table, id) = (table.to_string(), id.to_string());
        let resource = (table == "portal_resources").then(|| self.portal.work.data.as_ref().and_then(|d| d.resources.iter().find(|r| r.id == id).cloned())).flatten();
        if table == "portal_templates"
            && let Some(list) = self.portal.work.templates.as_mut()
        {
            list.retain(|t| t.id != id);
        }
        self.pc_do("Borrado", cx, move |c, _| match resource {
            Some(r) => block(pdio::delete_resource(c, &r)),
            None => block(pdio::delete_row(c, &table, &id)),
        });
    }

    pub fn pc_duplicate(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(item) = self.portal.work.data.as_ref().and_then(|d| d.content.iter().find(|c| c.id == id).cloned()) else { return };
        self.pc_do("Copia creada como idea", cx, move |c, cid| block(pdio::duplicate_content(c, cid, &item)));
    }

    /// Mover una publicación un día antes o después.
    pub fn pc_move_content(&mut self, id: &str, days: i64, cx: &mut Context<Self>) {
        let Some(item) = self.portal.work.data.as_ref().and_then(|d| d.content.iter().find(|c| c.id == id).cloned()) else { return };
        let Ok(d) = NaiveDate::parse_from_str(&item.date, "%Y-%m-%d") else { return };
        let next = (d + chrono::Duration::days(days)).format("%Y-%m-%d").to_string();
        let id = id.to_string();
        self.pc_do(format!("Movida al {}", day_text(&next)), cx, move |c, _| block(pdio::patch_content(c, &id, &json!({ "date": next }))));
    }

    pub fn pc_pin(&mut self, id: &str, pinned: bool, cx: &mut Context<Self>) {
        let id = id.to_string();
        self.pc_do(if pinned { "Fijado arriba" } else { "Ya no está fijado" }, cx, move |c, _| block(pdio::pin_post(c, &id, pinned)));
    }

    /// «Guardar como plantilla» de una publicación o una petición.
    pub fn pc_save_template(&mut self, kind: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.portal.work.data.as_ref() else { return };
        let src = match kind {
            "content" => data.content.iter().find(|c| c.id == id).map(|c| content_template_data(&ContentDraft::from_item(c))),
            _ => data.tasks.iter().find(|t| t.id == id).map(|t| {
                task_template_data(&TaskDraft { title: t.title.clone(), description: t.description.clone(), expects: t.expects.clone(), priority: t.priority.clone(), ..Default::default() })
            }),
        };
        let Some(src) = src else { return };
        let name = src.get("title").and_then(Value::as_str).unwrap_or("").to_string();
        self.portal.work.template_src = Some((kind, src));
        self.portal.work.editing.clear();
        self.prefill_form(ModalKind::PortalItem(PortalForm::Template), BTreeMap::from([("name", name)]), window, cx);
    }

    /// Una publicación o una petición nueva a partir de una plantilla.
    pub fn pc_use_template(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.portal.work.templates.as_ref().and_then(|l| l.iter().find(|t| t.id == id).cloned()) else { return };
        let g = |k: &str| t.data.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (form, v) = if t.kind == "content" {
            let channels = t.data.get("channels").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(",")).unwrap_or_default();
            (
                PortalForm::Content,
                BTreeMap::from([
                    ("title", g("title")),
                    ("date", today_iso()),
                    ("time", Some(g("time")).filter(|x| !x.is_empty()).unwrap_or_else(|| "18:00".into())),
                    ("channels", if channels.is_empty() { "instagram".into() } else { channels }),
                    ("format", Some(g("format")).filter(|x| !x.is_empty()).unwrap_or_else(|| "post".into())),
                    ("status", "review".into()),
                    ("funnel", g("funnel")),
                    ("pillar", g("pillar")),
                    ("objective", g("objective")),
                    ("cta", g("cta")),
                    ("campaign", g("campaign")),
                    ("caption", g("caption")),
                    ("hashtags", g("hashtags")),
                    ("script", g("script")),
                    ("duration", g("duration")),
                    ("notes", g("notes")),
                    ("notify", "1".into()),
                ]),
            )
        } else {
            (
                PortalForm::Task,
                BTreeMap::from([
                    ("title", g("title")),
                    ("description", g("description")),
                    ("expects", Some(g("expects")).filter(|x| !x.is_empty()).unwrap_or_else(|| "file".into())),
                    ("priority", Some(g("priority")).filter(|x| !x.is_empty()).unwrap_or_else(|| "normal".into())),
                    ("notify", "1".into()),
                ]),
            )
        };
        self.pc_item_open(form, "", v, window, cx);
    }

    /// «Subir archivo» de Recursos: se elige, se comprueba el tipo, se sube al bucket `portal` y se
    /// abre el formulario para ponerle nombre y categoría.
    pub fn pc_upload_resource(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.pc_active() else { return };
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = cx.background_executor().spawn(async move { crate::files::read_picked(&path) }).await;
            let _ = weak.update_in(cx, move |this, window, cx| {
                let (name, bytes) = match read {
                    Ok(v) => v,
                    Err(e) => return this.push_toast(e, Tone::Danger, cx),
                };
                if bytes.len() as u64 > 50 * 1024 * 1024 {
                    return this.push_toast("Pasa de 50 MB: compártelo con un enlace de Drive.", Tone::Danger, cx);
                }
                let mime = pt::image_mime(&bytes).unwrap_or_else(|| pt::file_mime(&name));
                if let Some(problem) = pt::portal_type_problem(mime) {
                    return this.push_toast(problem, Tone::Danger, cx);
                }
                let tag = format!("{:x}", chrono::Utc::now().timestamp_millis());
                let storage = pt::resource_path(&active.id, &name, &tag);
                let size = bytes.len() as u64;
                // El formulario se abre ya; el archivo sube mientras se le pone nombre.
                this.portal.work.uploaded = None;
                let title = name.rsplit_once('.').map(|(t, _)| t.to_string()).unwrap_or_else(|| name.clone());
                this.pc_item_open(
                    PortalForm::Resource,
                    "",
                    BTreeMap::from([("title", title), ("category", "General".to_string()), ("__file", name.clone()), ("notify", "1".to_string())]),
                    window,
                    cx,
                );
                let (st, mm) = (storage.clone(), mime.to_string());
                this.portal_job(
                    cx,
                    move |db, _| {
                        let c = conn_of(&db)?;
                        block(c.client.upload_object(pt::PORTAL_BUCKET, &st, bytes, &mm, false))
                    },
                    move |this, r, _cx| match r {
                        Ok(()) => this.portal.work.uploaded = Some((storage, name, size, mime.to_string())),
                        Err(e) => this.form_error = Some(SharedString::from(format!("No se pudo subir el archivo: {e}"))),
                    },
                );
            });
        })
        .detach();
    }

    pub fn pc_copy_claude(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.pc_active() else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(pt::claude_instructions(&active.name)));
        self.push_toast("Instrucciones copiadas: pégalas antes de idear el calendario", Tone::Success, cx);
    }
}

/// La conexión que usan los trabajos (alias para las firmas de arriba).
mod pdio_conn {
    pub type Conn = schwarck_core::portal_io::PortalConn;
}

/* ── El dibujo ── */

/// La barra de la derecha y la vista de la pestaña abierta.
pub fn tab_view(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> (Option<AnyElement>, AnyElement) {
    let tab = app.portal.tab;
    let ui = &app.portal.work;
    let portals = app.pc_portals();
    if app.portal.portals.is_none() && portals.is_empty() {
        return (None, skeleton_box("pc-sk-portals", 1100.0, 320.0, 24.0, p).into_any_element());
    }
    let Some(active) = app.pc_active() else {
        let action = hero_button_md("pc-new-portal", Some(IconName::Plus), "Crear un portal", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_open_new(cx)));
        return (None, empty_state(IconName::Smartphone, "Todavía no hay portales", "Crea el portal de un cliente para llevar aquí su calendario, sus peticiones, su reporte y sus resultados.", Some(action.into_any_element()), p).into_any_element());
    };
    // Primera vez en la pestaña con los portales ya cargados: se trae lo del elegido.
    if ui.data.is_none() && !ui.loading && ui.error.is_empty() {
        let me = cx.entity();
        cx.defer(move |cx| me.update(cx, |this, cx| this.pc_reload(cx)));
    }

    let picker = {
        let items: Vec<MenuItem> = portals.iter().map(|c| MenuItem::new(c.id.clone(), c.name.clone()).icon(IconName::Smartphone).description(if c.industry.is_empty() { "Portal".to_string() } else { c.industry.clone() })).collect();
        pick_menu(app, "pc-portal", Some(IconName::Smartphone), active.name.clone(), items, 300.0, MenuPlacement::BelowEnd, |this, id, _w, cx| this.pc_pick(id, cx), p, cx)
    };

    let Some(data) = ui.data.as_ref().filter(|d| d.client_id == active.id) else {
        let body = if ui.error.is_empty() {
            skeleton_box("pc-sk-data", 1100.0, 420.0, 24.0, p).into_any_element()
        } else {
            let retry = hero_button_md("pc-retry", Some(IconName::ArrowRotateRight), "Volver a probar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.pc_reload(cx)));
            hero_alert(Tone::Danger, "No se pudo traer lo del portal", Some(ui.error.clone().into()), Some(retry.into_any_element()), p).into_any_element()
        };
        return (Some(controls_row(vec![picker])), body);
    };

    let (mut controls, view) = match tab {
        "marketing" if matches!(ui.filter("marketing"), "cifras" | "leads") => resultados(app, data, p, cx),
        "marketing" => calendario(app, &active, data, p, cx),
        "peticiones" => peticiones(app, data, p, cx),
        "cronologia" => cronologia(app, data, p, cx),
        "recursos" => recursos(app, data, p, cx),
        _ => reuniones(app, data, p, cx),
    };
    controls.insert(0, picker);
    (Some(controls_row(controls)), view)
}

fn controls_row(items: Vec<AnyElement>) -> AnyElement {
    crate::portal_view::controls().children(items).into_any_element()
}

/// El selector de la vista o el filtro de una pestaña (a la derecha, en la fila de las pestañas).
fn filter_pick(app: &SchwarckApp, id: &'static str, current: &'static str, items: Vec<(&'static str, String)>, on_pick: fn(&mut SchwarckApp, &'static str), p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let label = items.iter().find(|(k, _)| *k == current).map(|(_, l)| l.clone()).unwrap_or_default();
    let keys: Vec<&'static str> = items.iter().map(|(k, _)| *k).collect();
    let menu: Vec<MenuItem> = items.into_iter().map(|(k, l)| MenuItem::new(k, l)).collect();
    pick_menu(
        app,
        id,
        Some(IconName::Funnel),
        label,
        menu,
        240.0,
        MenuPlacement::BelowEnd,
        move |this, k, _w, cx| {
            if let Some(key) = keys.iter().find(|x| **x == k) {
                on_pick(this, key);
                cx.notify();
            }
        },
        p,
        cx,
    )
}

fn row_more(app: &SchwarckApp, id: String, items: Vec<MenuItem>, on_pick: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    more_menu(app, id, BtnVariant::Ghost, items, 240.0, on_pick, p, cx)
}

fn del_item() -> MenuItem {
    MenuItem::new("del", "Borrar").icon(IconName::TrashBin)
}

/* Marketing: calendario, cifras del mes y leads (como Empresa › Marketing en el teléfono) */

/// La vista de Marketing: el calendario (con su filtro), las cifras del mes o los leads.
fn marketing_pick(app: &SchwarckApp, data: &PortalData, current: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal.work;
    let month = if ui.month.is_empty() { this_month() } else { ui.month.clone() };
    let n = |f: &dyn Fn(&ContentItem) -> bool| data.content.iter().filter(|c| f(c)).count();
    let items = vec![
        ("todas", format!("Calendario · {}", n(&|c| c.date.starts_with(&month)))),
        ("aprobar", format!("Esperan al cliente · {}", n(&|c| c.waiting_client()))),
        ("cambios", format!("Piden cambios · {}", n(&|c| c.needs_studio()))),
        ("ideas", format!("Ideas · {}", n(&|c| c.status == "idea"))),
        ("cifras", format!("Cifras del mes · {}", data.metrics.len())),
        ("leads", format!("Leads · {}", data.leads.len())),
    ];
    filter_pick(app, "pc-mk-f", current, items, |this, k| this.portal.work.cal_filter = k, p, cx)
}

/* Calendario */

fn calendario(app: &SchwarckApp, active: &PortalClient, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let ui = &app.portal.work;
    let filter = ui.filter("marketing");
    let month = if ui.month.is_empty() { this_month() } else { ui.month.clone() };
    let in_month: Vec<&ContentItem> = data.content.iter().filter(|c| c.date.starts_with(&month)).collect();
    let waiting = data.content.iter().filter(|c| c.waiting_client()).count();
    let changes = data.content.iter().filter(|c| c.needs_studio()).count();
    let done = in_month.iter().filter(|c| matches!(c.status.as_str(), "scheduled" | "published")).count();

    let filter_el = marketing_pick(app, data, filter, p, cx);

    let mut items: Vec<MenuItem> = vec![
        MenuItem::new("import", "Importar calendario").icon(IconName::Sparkles).description("Pega el bloque JSON del calendario"),
        MenuItem::new("claude", "Copiar instrucciones del calendario").icon(IconName::Copy).description("Para recibir el calendario listo para pegar"),
    ];
    for t in ui.templates.iter().flatten().filter(|t| t.kind == "content") {
        items.push(MenuItem::new(format!("tpl:{}", t.id), format!("Desde «{}»", t.name)).icon(IconName::Bookmark).description("Plantilla"));
    }
    let create = split_menu(
        app,
        "pc-cal-new",
        IconName::Plus,
        "Nueva publicación",
        BtnVariant::Primary,
        ControlSize::Md,
        items,
        300.0,
        |this, w, cx| this.pc_open(PortalForm::Content, "", w, cx),
        |this, k, w, cx| match k {
            "import" => {
                this.portal.work.import_checked = None;
                this.portal.work.editing.clear();
                this.prefill_form(ModalKind::PortalItem(PortalForm::Import), BTreeMap::new(), w, cx);
            }
            "claude" => this.pc_copy_claude(cx),
            other => {
                if let Some(id) = other.strip_prefix("tpl:") {
                    this.pc_use_template(id, w, cx);
                }
            }
        },
        p,
        cx,
    );

    let stats = fill_grid(
        app,
        200.0,
        vec![
            stat("En el mes", in_month.len().to_string(), month_title(&month), None, p).into_any_element(),
            stat("Esperan al cliente", waiting.to_string(), "En «Por aprobar» sin respuesta", (waiting > 0).then_some(Tone::Accent), p).into_any_element(),
            stat("Piden cambios", changes.to_string(), "Rechazadas o con cambios", (changes > 0).then_some(Tone::Danger), p).into_any_element(),
            stat("Programadas o publicadas", done.to_string(), "Este mes", (done > 0).then_some(Tone::Success), p).into_any_element(),
        ],
    );

    let shown: Vec<&ContentItem> = match filter {
        "aprobar" => data.content.iter().filter(|c| c.waiting_client()).collect(),
        "cambios" => data.content.iter().filter(|c| c.needs_studio()).collect(),
        "ideas" => data.content.iter().filter(|c| c.status == "idea").collect(),
        _ => in_month,
    };
    let mut list = ListView::new("pc-cal-list", p);
    let mut day = String::new();
    let mut group: Vec<AnyElement> = Vec::new();
    let flush = |list: ListView, day: &str, group: Vec<AnyElement>| if group.is_empty() { list } else { list.group(day_text(day), Some(count_text(group.len(), "pieza", "piezas").into()), None, 0.0, group) };
    for c in shown {
        if c.date != day {
            list = flush(list, &day, std::mem::take(&mut group));
            day = c.date.clone();
        }
        group.push(content_row_el(app, c, p, cx));
    }
    list = flush(list, &day, group);
    let empty_text = match filter {
        "aprobar" => "Nada espera al cliente: lo que pases a «Por aprobar» sale aquí hasta que responda.",
        "cambios" => "Ninguna pieza con cambios pedidos.",
        "ideas" => "No hay ideas. Las que lleguen por MCP entran aquí, sin que las vea el cliente.",
        _ => "Este mes no tiene publicaciones. Crea una o importa el calendario que ideaste.",
    };
    let list = list.empty_element(empty_state(IconName::Calendar, "Sin publicaciones", empty_text, None, p));

    let nav = button_group(
        vec![
            group_segment_button_edge("pc-cal-prev", Some(IconName::ChevronLeft), None, BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Left, p)
                .tip("Mes anterior", p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    let m = if this.portal.work.month.is_empty() { this_month() } else { this.portal.work.month.clone() };
                    this.portal.work.month = shift_month(&m, -1);
                    cx.notify();
                }))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("pc-cal-today", None, Some("Hoy".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Middle, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.portal.work.month = this_month();
                    cx.notify();
                }))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("pc-cal-next", Some(IconName::ChevronRight), None, BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Right, p)
                .tip("Mes siguiente", p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    let m = if this.portal.work.month.is_empty() { this_month() } else { this.portal.work.month.clone() };
                    this.portal.work.month = shift_month(&m, 1);
                    cx.notify();
                }))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    );
    let title = if filter == "todas" { month_title(&month) } else { "Todas las fechas".into() };
    let linked_brand = (!active.crm_brand_id.is_empty())
        .then(|| app.snapshot.brands.iter().find(|b| b.id == active.crm_brand_id))
        .flatten();
    let subtitle = match linked_brand {
        Some(b) => format!("Calendario unificado con la marca «{}»: cualquier cambio aquí o en Marketing se sincroniza solo.", b.name),
        None => format!("El calendario de {}: lo que ve en su app, con su visto bueno.", active.name),
    };
    let body = panel(title, Some(subtitle), (filter == "todas").then(|| nav.into_any_element()), list, p);
    (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn content_row_el(app: &SchwarckApp, c: &ContentItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let chans: Vec<&str> = c.channels.iter().map(|x| label_of(&CHANNELS, x)).collect();
    let mut detail = [c.time.clone(), label_of(&FORMATS, &c.format).to_string(), chans.join(", ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    if c.origin == "claude" {
        detail.push_str(" · Agregada por MCP");
    }
    if c.needs_studio() {
        let who = if c.verdict_name.is_empty() { "El cliente".to_string() } else { c.verdict_name.clone() };
        detail = format!("{who} {}: «{}»", if c.verdict == "rejected" { "la rechazó" } else { "pide cambios" }, c.verdict_note);
    } else if c.verdict == "approved" {
        detail.push_str(" · Aprobada por el cliente");
    }
    let id = c.id.clone();
    let status = {
        let id = id.clone();
        status_menu(app, format!("pc-cs-{id}"), &c.status, &CONTENT_TONES, move |this, k, cx| this.pc_content_status(&id, k, cx), p, cx)
    };
    let linked_post = app.snapshot.posts.iter().find(|post| {
        (!c.crm_post_id.is_empty() && post.id == c.crm_post_id) || post.portal_content_id() == Some(c.id.as_str())
    });
    let linked_post_id = linked_post.map(|post| post.id.clone());
    let thumb = linked_post.and_then(|post| post.cover_uri()).and_then(|u| app.local_copy_of(&u));
    let more = {
        let id = id.clone();
        let title = c.title.clone();
        let link = c.link.clone();
        let post_id = linked_post_id.clone();
        let mut items = vec![
            MenuItem::new("edit", "Editar").icon(IconName::Pencil),
            MenuItem::new("chat", "Comentarios").icon(IconName::Comment),
            MenuItem::new("back", "Un día antes").icon(IconName::ChevronLeft),
            MenuItem::new("fwd", "Un día después").icon(IconName::ChevronRight),
            MenuItem::new("dup", "Duplicar").icon(IconName::Copy),
            MenuItem::new("tpl", "Guardar como plantilla").icon(IconName::Bookmark),
        ];
        if post_id.is_some() {
            items.insert(1, MenuItem::new("marketing", "Abrir en Marketing").icon(IconName::Megaphone));
        }
        if !link.is_empty() {
            items.insert(1, MenuItem::new("open", "Abrir en la red").icon(IconName::ArrowUpRightFromSquare));
        }
        items.push(del_item());
        row_more(
            app,
            format!("pc-cm-{id}"),
            items,
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Content, &id, w, cx),
                "marketing" => {
                    if let Some(pid) = post_id.as_deref() {
                        this.go_section(crate::Section::Marketing, cx);
                        this.mk_open_post(pid, cx);
                    }
                }
                "open" => cx.open_url(&link),
                "chat" => {
                    let cid = this.portal.work.active.clone();
                    this.portal_go_tab("chat", cx);
                    this.portal_chat_open(&cid, "content", &id, cx);
                }
                "back" => this.pc_move_content(&id, -1, cx),
                "fwd" => this.pc_move_content(&id, 1, cx),
                "dup" => this.pc_duplicate(&id, cx),
                "tpl" => this.pc_save_template("content", &id, w, cx),
                "del" => this.pc_ask_delete("portal_content", &id, format!("¿Borrar «{title}»?"), "Desaparece de su calendario y se pierden sus comentarios.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    let tone = if c.needs_studio() { Tone::Danger } else { CONTENT_TONES.iter().find(|(k, _, _)| *k == c.status).map(|x| x.2).unwrap_or(Tone::Default) };
    let open_id = id.clone();
    let lead = match thumb {
        Some(path) => cover_thumb(path, 36.0, p).into_any_element(),
        None => tile(channel_icon(c.channel()), tone, p),
    };
    ListRow::new(format!("pc-c-{id}"), c.title.clone(), p)
        .lead(lead)
        .detail(detail)
        .trailing(status)
        .trailing(more)
        .on_click(crate::shared::cb0(cx, move |this, w, cx| this.pc_open(PortalForm::Content, &open_id, w, cx)))
        .into_any_element()
}

/* Peticiones */

fn peticiones(app: &SchwarckApp, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let ui = &app.portal.work;
    let filter = ui.filter("peticiones");
    let count = |s: &str| data.tasks.iter().filter(|t| t.status == s).count();
    let loose: Vec<&SubmissionItem> = data.submissions.iter().filter(|s| s.task_id.is_empty()).collect();
    let unseen = loose.iter().filter(|s| s.seen_at.is_empty()).count();
    let filters = vec![
        ("pending", format!("Por hacer · {}", count("pending"))),
        ("submitted", format!("En revisión · {}", count("submitted"))),
        ("done", format!("Revisadas · {}", count("done"))),
        ("entregas", format!("Te enviaron · {}", loose.len())),
    ];
    let filter_el = filter_pick(app, "pc-task-f", filter, filters, |this, k| this.portal.work.task_filter = k, p, cx);
    let mut items: Vec<MenuItem> = ui.templates.iter().flatten().filter(|t| t.kind == "task").map(|t| MenuItem::new(format!("tpl:{}", t.id), format!("Desde «{}»", t.name)).icon(IconName::Bookmark).description("Plantilla")).collect();
    if items.is_empty() {
        items.push(MenuItem::new("none", "Sin plantillas todavía").description("«Guardar como plantilla» en el menú de una petición"));
    }
    let create = split_menu(
        app,
        "pc-task-new",
        IconName::Plus,
        "Nueva petición",
        BtnVariant::Primary,
        ControlSize::Md,
        items,
        300.0,
        |this, w, cx| this.pc_open(PortalForm::Task, "", w, cx),
        |this, k, w, cx| {
            if let Some(id) = k.strip_prefix("tpl:") {
                this.pc_use_template(id, w, cx);
            }
        },
        p,
        cx,
    );
    let stats = fill_grid(
        app,
        200.0,
        vec![
            stat("Por hacer", count("pending").to_string(), "Esperan al cliente", (count("pending") > 0).then_some(Tone::Warning), p).into_any_element(),
            stat("En revisión", count("submitted").to_string(), "Las entregó: revísalas", (count("submitted") > 0).then_some(Tone::Accent), p).into_any_element(),
            stat("Revisadas", count("done").to_string(), "Cerradas", None, p).into_any_element(),
            stat("Te enviaron", unseen.to_string(), "Sin ver, fuera de una petición", (unseen > 0).then_some(Tone::Accent), p).into_any_element(),
        ],
    );
    let body: AnyElement = if filter == "entregas" {
        let rows: Vec<AnyElement> = loose.iter().map(|s| submission_row(app, s, p, cx)).collect();
        let action = (unseen > 0).then(|| {
            let ids: Vec<String> = loose.iter().filter(|s| s.seen_at.is_empty()).map(|s| s.id.clone()).collect();
            hero_button("pc-seen-all", "Marcar todo como visto", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.pc_mark_seen(ids.clone(), cx))).into_any_element()
        });
        panel("Lo que te enviaron", Some("Archivos, enlaces y mensajes que mandó sin una petición.".into()), action, ListView::new("pc-subs", p).rows(rows).empty_element(empty_state(IconName::Paperclip, "Nada por ahora", "Lo que mande desde «Enviar» en su app sale aquí.", None, p)), p).into_any_element()
    } else {
        let rows: Vec<AnyElement> = data.tasks.iter().filter(|t| t.status == filter).map(|t| task_row_el(app, t, data, p, cx)).collect();
        let (title, text) = match filter {
            "submitted" => ("En revisión", "Las que entregó: mira lo que mandó y dalas por revisadas."),
            "done" => ("Revisadas", "Las que ya diste por buenas."),
            _ => ("Por hacer", "Lo que le pediste y aún no ha entregado."),
        };
        panel(title, Some(text.into()), None, ListView::new("pc-tasks", p).rows(rows).empty_element(empty_state(IconName::ListCheck, "Nada aquí", "Pídele un archivo, un enlace o un visto bueno con «Nueva petición».", None, p)), p).into_any_element()
    };
    (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn task_row_el(app: &SchwarckApp, t: &TaskItem, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut bits: Vec<String> = Vec::new();
    if !t.due_date.is_empty() {
        bits.push(format!("Para el {}", day_text(&t.due_date)));
    }
    if t.priority == "high" {
        bits.push("Urgente".into());
    }
    bits.push(label_of(&TASK_EXPECTS, &t.expects).to_string());
    let subs: Vec<&SubmissionItem> = data.submissions.iter().filter(|s| s.task_id == t.id).collect();
    if !subs.is_empty() {
        bits.push(count_text(subs.len(), "entrega", "entregas"));
    }
    if !t.client_note.is_empty() {
        bits.push(format!("«{}»", t.client_note));
    }
    let id = t.id.clone();
    let status = {
        let id = id.clone();
        status_menu(app, format!("pc-ts-{id}"), &t.status, &TASK_TONES, move |this, k, cx| this.pc_task_status(&id, k, cx), p, cx)
    };
    let mut items = vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil), MenuItem::new("chat", "Comentarios").icon(IconName::Comment)];
    for (i, s) in subs.iter().enumerate().take(5) {
        items.push(MenuItem::new(format!("sub:{i}"), format!("Abrir {}", if s.file_name.is_empty() { "la entrega".to_string() } else { format!("«{}»", s.file_name) })).icon(IconName::Paperclip));
    }
    items.push(MenuItem::new("tpl", "Guardar como plantilla").icon(IconName::Bookmark));
    items.push(del_item());
    let files: Vec<(String, String)> = subs.iter().map(|s| (s.url.clone(), s.storage_path.clone())).collect();
    let title = t.title.clone();
    let more = row_more(
        app,
        format!("pc-tm-{id}"),
        items,
        {
            let id = id.clone();
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Task, &id, w, cx),
                "chat" => {
                    let cid = this.portal.work.active.clone();
                    this.portal_go_tab("chat", cx);
                    this.portal_chat_open(&cid, "task", &id, cx);
                }
                "tpl" => this.pc_save_template("task", &id, w, cx),
                "del" => this.pc_ask_delete("portal_tasks", &id, format!("¿Borrar «{title}»?"), "Desaparece de su portal. Lo que ya mandó se queda en «Te enviaron».", cx),
                other => {
                    if let Some((url, path)) = other.strip_prefix("sub:").and_then(|i| i.parse::<usize>().ok()).and_then(|i| files.get(i)) {
                        this.pc_open_file(url, path, cx);
                    }
                }
            }
        },
        p,
        cx,
    );
    let tone = TASK_TONES.iter().find(|(k, _, _)| *k == t.status).map(|x| x.2).unwrap_or(Tone::Default);
    let open_id = id.clone();
    ListRow::new(format!("pc-t-{id}"), t.title.clone(), p)
        .lead(tile(expects_icon(&t.expects), tone, p))
        .detail(bits.join(" · "))
        .struck(t.status == "done")
        .trailing(status)
        .trailing(more)
        .on_click(crate::shared::cb0(cx, move |this, w, cx| this.pc_open(PortalForm::Task, &open_id, w, cx)))
        .into_any_element()
}

fn submission_row(app: &SchwarckApp, s: &SubmissionItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let title = if !s.file_name.is_empty() {
        s.file_name.clone()
    } else if !s.url.is_empty() {
        s.url.clone()
    } else {
        s.body.chars().take(120).collect()
    };
    let mut bits = vec![if s.author.is_empty() { "El cliente".to_string() } else { s.author.clone() }, pt::ago(&s.created_at, chrono::Utc::now().timestamp_millis())];
    if let Some(sz) = s.size {
        bits.push(size_text(sz));
    }
    if !s.file_name.is_empty() && !s.body.is_empty() {
        bits.push(format!("«{}»", s.body.chars().take(80).collect::<String>()));
    }
    let id = s.id.clone();
    let (url, path) = (s.url.clone(), s.storage_path.clone());
    let mut row = ListRow::new(format!("pc-s-{id}"), title, p).lead(tile(if s.storage_path.is_empty() { if s.url.is_empty() { IconName::Comment } else { IconName::Link } } else { IconName::Paperclip }, if s.seen_at.is_empty() { Tone::Accent } else { Tone::Default }, p)).detail(bits.join(" · "));
    if !url.is_empty() || !path.is_empty() {
        row = row.trailing(hero_button(ElementId::Name(format!("pc-so-{id}").into()), "Abrir", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.pc_open_file(&url, &path, cx))));
    }
    if s.seen_at.is_empty() {
        let sid = id.clone();
        row = row.trailing(hero_button(ElementId::Name(format!("pc-ss-{id}").into()), "Visto", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.pc_mark_seen(vec![sid.clone()], cx))));
    } else {
        row = row.trailing(soft_chip("Visto", Tone::Success, p));
    }
    let _ = app;
    row.into_any_element()
}

/* Cronología: tablón y reporte */

fn cronologia(app: &SchwarckApp, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let view = app.portal.work.filter("cronologia");
    let today = today_iso();
    let filters = vec![("tablon", format!("Tablón · {}", data.posts.len())), ("reporte", format!("Reporte · {}", data.work.len()))];
    let filter_el = filter_pick(app, "pc-cr-f", view, filters, |this, k| this.portal.work.crono_view = k, p, cx);
    let create = if view == "tablon" {
        let items: Vec<MenuItem> = POST_KINDS.iter().map(|(k, l)| MenuItem::new(*k, *l).icon(post_icon(k))).collect();
        split_menu(app, "pc-post-new", IconName::Megaphone, "Nuevo anuncio", BtnVariant::Primary, ControlSize::Md, items, 240.0, |this, w, cx| this.pc_open(PortalForm::Post, "", w, cx), |this, k, w, cx| this.pc_open(PortalForm::Post, k, w, cx), p, cx)
    } else {
        let items = vec![
            MenuItem::new("work", "Trabajo puntual").icon(IconName::CircleCheck).description("Una tarea con su tiempo y su enlace"),
            MenuItem::new("nexus", "Pegar de Nexus").icon(IconName::Copy).description("Divide el reporte tarea por tarea"),
        ];
        split_menu(
            app,
            "pc-rep-new",
            IconName::ListCheck,
            "Reporte del día",
            BtnVariant::Primary,
            ControlSize::Md,
            items,
            280.0,
            |this, w, cx| this.pc_open(PortalForm::Report, "", w, cx),
            |this, k, w, cx| match k {
                "work" => this.pc_open(PortalForm::Work, "", w, cx),
                _ => {
                    this.portal.work.editing.clear();
                    this.prefill_form(ModalKind::PortalItem(PortalForm::Nexus), BTreeMap::new(), w, cx);
                }
            },
            p,
            cx,
        )
    };
    let body: AnyElement = if view == "tablon" {
        let mut posts: Vec<&PostItem> = data.posts.iter().collect();
        posts.sort_by_key(|x| !x.pinned);
        let rows: Vec<AnyElement> = posts.iter().map(|x| post_row_el(app, x, p, cx)).collect();
        panel("Tablón", Some("Los avisos, avances, entregas e hitos que ve en su app.".into()), None, ListView::new("pc-posts", p).rows(rows).empty_element(empty_state(IconName::Megaphone, "Sin anuncios", "Cuéntale lo que avanza con «Nuevo anuncio».", None, p)), p).into_any_element()
    } else {
        let mut list = ListView::new("pc-work", p);
        let mut days: Vec<String> = data.work.iter().map(|w| w.day.clone()).chain(data.reports.iter().map(|r| r.day.clone())).collect();
        days.sort();
        days.dedup();
        days.reverse();
        for d in days.iter().take(30) {
            let lines: Vec<&WorkLine> = data.work.iter().filter(|w| &w.day == d).collect();
            let mins: f64 = lines.iter().filter(|w| w.status == "done").filter_map(|w| w.minutes).sum();
            let mut rows: Vec<AnyElement> = lines.iter().map(|w| work_row_el(app, w, p, cx)).collect();
            if let Some(r) = data.reports.iter().find(|r| &r.day == d) {
                let text = [(!r.blockers.is_empty()).then(|| format!("Bloqueos: {}", r.blockers)), (!r.notes.is_empty()).then(|| format!("Notas: {}", r.notes))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                let who = [r.author.clone(), r.sent_at.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                rows.insert(0, ListRow::new(format!("pc-rep-{d}"), if who.is_empty() { "Notas del día".to_string() } else { format!("Notas del día · {who}") }, p).lead(tile(IconName::FileText, Tone::Blue, p)).detail(text).into_any_element());
            }
            let meta = format!("{}{}", count_text(lines.len(), "línea", "líneas"), if mins > 0.0 { format!(" · {}", pt::minutes_text(mins)) } else { String::new() });
            let title = if d == &today { format!("Hoy, {}", day_text(d)) } else { day_text(d) };
            list = list.group(title, Some(meta.into()), None, 0.0, rows);
        }
        panel("Reporte de trabajo", Some("Lo hecho cada día, como lo lee el cliente en su Cronología. Lo planificado no lo ve.".into()), None, list.empty_element(empty_state(IconName::ListCheck, "Sin reporte todavía", "Manda el reporte del día o pégalo desde Nexus.", None, p)), p).into_any_element()
    };
    let done_today: Vec<&WorkLine> = data.work.iter().filter(|w| w.day == today && w.status == "done").collect();
    let mins: f64 = done_today.iter().filter_map(|w| w.minutes).sum();
    let doing = data.work.iter().filter(|w| w.status == "doing").count();
    let last_note = data.reports.first().map(|r| day_text(&r.day)).unwrap_or_else(|| "Sin notas".into());
    let stats = fill_grid(
        app,
        200.0,
        vec![
            stat("Hecho hoy", done_today.len().to_string(), if mins > 0.0 { pt::minutes_text(mins) } else { "Sin tiempo apuntado".into() }, (!done_today.is_empty()).then_some(Tone::Success), p).into_any_element(),
            stat("En curso", doing.to_string(), "Lo que el cliente ve como «Ahora»", (doing > 0).then_some(Tone::Warning), p).into_any_element(),
            stat("Anuncios", data.posts.len().to_string(), count_text(data.posts.iter().filter(|x| x.pinned).count(), "fijado", "fijados"), None, p).into_any_element(),
            stat("Últimas notas", last_note, "Bloqueos y notas del reporte", None, p).into_any_element(),
        ],
    );
    (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn post_row_el(app: &SchwarckApp, x: &PostItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let now = chrono::Utc::now().timestamp_millis();
    let mut bits = vec![label_of(&POST_KINDS, &x.kind).to_string(), if x.origin == "client" { if x.author.is_empty() { "Su equipo".into() } else { x.author.clone() } } else { "Estudio".into() }, pt::ago(&x.occurred_at, now)];
    if x.pinned {
        bits.insert(0, "Fijado".into());
    }
    if !x.notify_at.is_empty() && pt::parse_ms(&x.notify_at).is_some_and(|ms| ms > now) {
        bits.push(format!("Se avisa el {}", when_text(&x.notify_at)));
    }
    let id = x.id.clone();
    let (title, pinned) = (x.title.clone(), x.pinned);
    let mut items = vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil), MenuItem::new("pin", if pinned { "Soltar de arriba" } else { "Fijar arriba" }).icon(IconName::Bookmark), MenuItem::new("chat", "Comentarios").icon(IconName::Comment)];
    items.push(del_item());
    let more = {
        let id = id.clone();
        row_more(
            app,
            format!("pc-pm-{id}"),
            items,
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Post, &id, w, cx),
                "pin" => this.pc_pin(&id, !pinned, cx),
                "chat" => {
                    let cid = this.portal.work.active.clone();
                    this.portal_go_tab("chat", cx);
                    this.portal_chat_open(&cid, "post", &id, cx);
                }
                "del" => this.pc_ask_delete("portal_posts", &id, format!("¿Borrar «{title}»?"), "Desaparece de su tablón.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    let open_id = id.clone();
    let mut row = ListRow::new(format!("pc-p-{id}"), x.title.clone(), p).lead(tile(post_icon(&x.kind), post_tone(&x.kind), p)).detail(bits.join(" · "));
    if x.origin == "client" {
        row = row.trailing(soft_chip("Del cliente", Tone::Accent, p));
    }
    row.trailing(more).on_click(crate::shared::cb0(cx, move |this, w, cx| this.pc_open(PortalForm::Post, &open_id, w, cx))).into_any_element()
}

fn work_row_el(app: &SchwarckApp, w: &WorkLine, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let bits: Vec<String> = [w.minutes.filter(|m| *m > 0.0).map(pt::minutes_text), (!w.category.is_empty()).then(|| w.category.clone()), (!w.description.is_empty()).then(|| w.description.chars().take(80).collect())].into_iter().flatten().collect();
    let id = w.id.clone();
    let status = {
        let id = id.clone();
        status_menu(app, format!("pc-ws-{id}"), &w.status, &WORK_TONES, move |this, k, cx| this.pc_work_status(&id, k, cx), p, cx)
    };
    let title = w.title.clone();
    let link = w.link.clone();
    let mut items = vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil)];
    if !link.is_empty() {
        items.push(MenuItem::new("open", "Abrir el enlace").icon(IconName::ArrowUpRightFromSquare));
    }
    items.push(del_item());
    let more = {
        let id = id.clone();
        row_more(
            app,
            format!("pc-wm-{id}"),
            items,
            move |this, k, win, cx| match k {
                "edit" => this.pc_open(PortalForm::Work, &id, win, cx),
                "open" => cx.open_url(&link),
                "del" => this.pc_ask_delete("portal_work", &id, format!("¿Borrar «{title}»?"), "Sale de su reporte.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    let ico = match w.status.as_str() {
        "done" => IconName::CircleCheck,
        "doing" => IconName::Thunderbolt,
        _ => IconName::CircleDashed,
    };
    let tone = WORK_TONES.iter().find(|(k, _, _)| *k == w.status).map(|x| x.2).unwrap_or(Tone::Default);
    let open_id = id.clone();
    ListRow::new(format!("pc-w-{id}"), w.title.clone(), p).lead(tile(ico, tone, p)).detail(bits.join(" · ")).trailing(status).trailing(more).on_click(crate::shared::cb0(cx, move |this, win, cx| this.pc_open(PortalForm::Work, &open_id, win, cx))).into_any_element()
}

/* Recursos */

fn recursos(app: &SchwarckApp, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let items = vec![MenuItem::new("file", "Subir un archivo").icon(IconName::ArrowUpFromLine).description("PDF, imagen, vídeo, audio, Office o ZIP, hasta 50 MB")];
    let create = split_menu(app, "pc-res-new", IconName::Link, "Nuevo recurso", BtnVariant::Primary, ControlSize::Md, items, 300.0, |this, w, cx| this.pc_open(PortalForm::Resource, "", w, cx), |this, _k, w, cx| this.pc_upload_resource(w, cx), p, cx);
    let mut cats: Vec<String> = data.resources.iter().map(|r| if r.category.is_empty() { "General".to_string() } else { r.category.clone() }).collect();
    cats.sort();
    cats.dedup();
    let mut list = ListView::new("pc-res", p);
    for cat in &cats {
        let rows: Vec<AnyElement> = data.resources.iter().filter(|r| (if r.category.is_empty() { "General" } else { r.category.as_str() }) == cat).map(|r| resource_row_el(app, r, p, cx)).collect();
        list = list.group(cat.clone(), Some(count_text(rows.len(), "recurso", "recursos").into()), None, 0.0, rows);
    }
    let files = data.resources.iter().filter(|r| !r.storage_path.is_empty()).count();
    let stats = fill_grid(
        app,
        220.0,
        vec![
            stat("Recursos", data.resources.len().to_string(), count_text(cats.len(), "categoría", "categorías"), None, p).into_any_element(),
            stat("Archivos", files.to_string(), "Guardados en su portal", None, p).into_any_element(),
            stat("Enlaces", (data.resources.len() - files).to_string(), "Drive, Canva, Figma…", None, p).into_any_element(),
        ],
    );
    let body = panel("Recursos", Some("Guías, archivos y enlaces que tiene a mano en su app.".into()), None, list.empty_element(empty_state(IconName::Folder, "Sin recursos", "Comparte una guía, un kit o un enlace con «Nuevo recurso».", None, p)), p);
    (vec![create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn resource_row_el(app: &SchwarckApp, r: &ResourceItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut bits = vec![label_of(&RESOURCE_KINDS, &r.kind).to_string()];
    if !r.file_name.is_empty() {
        bits.push(r.file_name.clone());
    }
    if let Some(sz) = r.size {
        bits.push(size_text(sz));
    }
    if !r.url.is_empty() {
        bits.push(r.url.split("://").nth(1).unwrap_or(&r.url).split('/').next().unwrap_or("").trim_start_matches("www.").to_string());
    }
    if r.origin == "client" {
        bits.push("Lo subió el cliente".into());
    }
    let id = r.id.clone();
    let (url, path, title) = (r.url.clone(), r.storage_path.clone(), r.title.clone());
    let more = {
        let id = id.clone();
        let (url, path) = (url.clone(), path.clone());
        row_more(
            app,
            format!("pc-rm-{id}"),
            vec![MenuItem::new("open", "Abrir").icon(IconName::ArrowUpRightFromSquare), MenuItem::new("edit", "Editar").icon(IconName::Pencil), del_item()],
            move |this, k, w, cx| match k {
                "open" => this.pc_open_file(&url, &path, cx),
                "edit" => this.pc_open(PortalForm::Resource, &id, w, cx),
                "del" => this.pc_ask_delete("portal_resources", &id, format!("¿Borrar «{title}»?"), "Desaparece de su portal y, si era un archivo, se borra.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    ListRow::new(format!("pc-r-{id}"), r.title.clone(), p)
        .lead(tile(resource_icon(&r.kind), Tone::Accent, p))
        .detail(bits.join(" · "))
        .trailing(more)
        .on_click(crate::shared::cb0(cx, move |this, _w, cx| this.pc_open_file(&url, &path, cx)))
        .into_any_element()
}

/* Reuniones */

fn reuniones(app: &SchwarckApp, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let filter = app.portal.work.filter("reuniones");
    let now = chrono::Utc::now().timestamp_millis();
    let upcoming = |m: &MeetingItem| m.status == "confirmed" && pt::parse_ms(&m.starts_at).is_some_and(|ms| ms + 3_600_000 > now);
    let requested: Vec<&MeetingItem> = data.meetings.iter().filter(|m| m.status == "requested").collect();
    let next: Vec<&MeetingItem> = {
        let mut v: Vec<&MeetingItem> = data.meetings.iter().filter(|m| upcoming(m)).collect();
        v.sort_by(|a, b| a.starts_at.cmp(&b.starts_at));
        v
    };
    let past: Vec<&MeetingItem> = data.meetings.iter().filter(|m| m.status != "requested" && !upcoming(m)).collect();
    let filters = vec![("pedidas", format!("Pedidas · {}", requested.len())), ("proximas", format!("Próximas · {}", next.len())), ("pasadas", format!("Pasadas · {}", past.len()))];
    let filter_el = filter_pick(app, "pc-mt-f", filter, filters, |this, k| this.portal.work.meet_filter = k, p, cx);
    let create = hero_button_md("pc-mt-new", Some(IconName::Plus), "Nueva reunión", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.pc_open(PortalForm::Meeting, "", w, cx))).into_any_element();
    let (title, text, list): (&str, &str, Vec<&MeetingItem>) = match filter {
        "proximas" => ("Próximas", "Confirmadas, por orden.", next),
        "pasadas" => ("Pasadas", "Hechas, canceladas y rechazadas.", past),
        _ => ("Pedidas", "Las que te pide el cliente: confírmalas a una de sus horas o recházalas.", requested),
    };
    let rows: Vec<AnyElement> = list.iter().map(|m| meeting_row_el(app, m, p, cx)).collect();
    let n_req = data.meetings.iter().filter(|m| m.status == "requested").count();
    let n_next = data.meetings.iter().filter(|m| upcoming(m)).count();
    let next_when = data.meetings.iter().filter(|m| upcoming(m)).min_by(|a, b| a.starts_at.cmp(&b.starts_at)).map(|m| when_text(&m.starts_at)).unwrap_or_else(|| "Nada agendado".into());
    let n_done = data.meetings.iter().filter(|m| m.status == "done").count();
    let stats = fill_grid(
        app,
        200.0,
        vec![
            stat("Pedidas", n_req.to_string(), "Esperan que las confirmes", (n_req > 0).then_some(Tone::Warning), p).into_any_element(),
            stat("Próximas", n_next.to_string(), "Confirmadas", (n_next > 0).then_some(Tone::Success), p).into_any_element(),
            stat("La siguiente", next_when, "Le llega el aviso antes", None, p).into_any_element(),
            stat("Hechas", n_done.to_string(), "Desde el principio", None, p).into_any_element(),
        ],
    );
    let body = panel(title, Some(text.into()), None, ListView::new("pc-mt", p).rows(rows).empty_element(empty_state(IconName::Persons, "Nada aquí", "Agenda una con «Nueva reunión»: le llega el aviso con el enlace.", None, p)), p);
    (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn meeting_row_el(app: &SchwarckApp, m: &MeetingItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let mut bits: Vec<String> = Vec::new();
    if m.status == "requested" {
        if m.options.is_empty() {
            bits.push("Sin horas propuestas".into());
        } else {
            bits.push(format!("Propone: {}", m.options.iter().map(|o| when_text(o)).collect::<Vec<_>>().join(", ")));
        }
        if !m.author.is_empty() {
            bits.push(format!("Pide {}", m.author));
        }
    } else if !m.starts_at.is_empty() {
        bits.push(when_text(&m.starts_at));
    }
    if let Some(d) = m.duration {
        bits.push(format!("{} min", d.round()));
    }
    bits.push(label_of(&MEETING_MODES, &m.mode).to_string());
    if !m.notes.is_empty() {
        bits.push(format!("«{}»", m.notes.chars().take(80).collect::<String>()));
    }
    let id = m.id.clone();
    let (link, topic) = (m.link.clone(), m.topic.clone());
    let mut trailing: Vec<AnyElement> = Vec::new();
    if m.status == "requested" {
        let cid = id.clone();
        trailing.push(hero_button(ElementId::Name(format!("pc-mc-{id}").into()), "Confirmar", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, w, cx| this.pc_open(PortalForm::Confirm, &cid, w, cx))).into_any_element());
    } else {
        let sid = id.clone();
        trailing.push(status_menu(app, format!("pc-ms-{id}"), &m.status, &MEETING_TONES, move |this, k, cx| this.pc_meeting_status(&sid, k, cx), p, cx));
    }
    let mut items = vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil)];
    if m.status == "requested" {
        items.push(MenuItem::new("decline", "Rechazar").icon(IconName::Xmark));
    }
    if !link.is_empty() {
        items.push(MenuItem::new("open", "Abrir el enlace").icon(IconName::ArrowUpRightFromSquare));
    }
    items.push(MenuItem::new("chat", "Comentarios").icon(IconName::Comment));
    items.push(del_item());
    let more = {
        let id = id.clone();
        row_more(
            app,
            format!("pc-mm-{id}"),
            items,
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Meeting, &id, w, cx),
                "decline" => this.pc_meeting_status(&id, "declined", cx),
                "open" => cx.open_url(&link),
                "chat" => {
                    let cid = this.portal.work.active.clone();
                    this.portal_go_tab("chat", cx);
                    this.portal_chat_open(&cid, "meeting", &id, cx);
                }
                "del" => this.pc_ask_delete("portal_meetings", &id, format!("¿Borrar «{topic}»?"), "Desaparece de su portal.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    let tone = MEETING_TONES.iter().find(|(k, _, _)| *k == m.status).map(|x| x.2).unwrap_or(Tone::Default);
    let mut row = ListRow::new(format!("pc-m-{id}"), m.topic.clone(), p).lead(tile(meeting_icon(&m.mode), tone, p)).detail(bits.join(" · "));
    for t in trailing {
        row = row.trailing(t);
    }
    row.trailing(more).into_any_element()
}

/* Resultados: cifras del mes y leads */

fn resultados(app: &SchwarckApp, data: &PortalData, p: Palette, cx: &mut Context<SchwarckApp>) -> (Vec<AnyElement>, AnyElement) {
    let view = app.portal.work.filter("marketing");
    let filter_el = marketing_pick(app, data, view, p, cx);
    if view == "leads" {
        let create = hero_button_md("pc-ld-new", Some(IconName::PersonPlus), "Nuevo lead", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.pc_open(PortalForm::Lead, "", w, cx))).into_any_element();
        let won: Vec<&LeadItem> = data.leads.iter().filter(|l| l.stage == "ganado").collect();
        let lost = data.leads.iter().filter(|l| l.stage == "perdido").count();
        let active_value: f64 = data.leads.iter().filter(|l| !matches!(l.stage.as_str(), "ganado" | "perdido")).filter_map(|l| l.value).sum();
        let closed = won.len() + lost;
        let stats = fill_grid(
            app,
            200.0,
            vec![
                stat("Leads", data.leads.len().to_string(), "Registrados", None, p).into_any_element(),
                stat("Ganados", won.len().to_string(), crate::forms::amount_text_es(won.iter().filter_map(|l| l.value).sum()), (!won.is_empty()).then_some(Tone::Success), p).into_any_element(),
                stat("Conversión", if closed > 0 { format!("{}%", (won.len() * 100) / closed) } else { "—".into() }, format!("De {}", count_text(closed, "cerrado", "cerrados")), None, p).into_any_element(),
                stat("Valor en curso", crate::forms::amount_text_es(active_value), "Sin cerrar", None, p).into_any_element(),
            ],
        );
        let mut list = ListView::new("pc-leads", p);
        for (stage, label, _) in LEAD_TONES {
            let rows: Vec<AnyElement> = data.leads.iter().filter(|l| l.stage == stage).map(|l| lead_row_el(app, l, p, cx)).collect();
            if !rows.is_empty() {
                list = list.group(label, Some(count_text(rows.len(), "lead", "leads").into()), None, 0.0, rows);
            }
        }
        let body = panel("Embudo del cliente", Some("Sus contactos y ventas, que ve en Marketing › Leads.".into()), None, list.empty_element(empty_state(IconName::Funnel, "Sin leads", "Apunta los contactos que le llegan para que vea su embudo.", None, p)), p);
        return (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element());
    }
    let create = hero_button_md("pc-mt-cifras", Some(IconName::ChartColumn), "Apuntar cifras", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.pc_open(PortalForm::Metric, "", w, cx))).into_any_element();
    let mut months: Vec<String> = data.metrics.iter().map(|m| m.month.clone()).collect();
    months.sort();
    months.dedup();
    months.reverse();
    let latest = months.first().cloned();
    let total = |m: &str| data.metrics.iter().find(|x| x.month == m && x.channel == "total");
    let stats = match latest.as_deref().and_then(total) {
        Some(t) => fill_grid(
            app,
            200.0,
            vec![
                stat("Alcance", number_text(t.get("reach")), month_title(&t.month), None, p).into_any_element(),
                stat("Seguidores", number_text(t.get("followers")), format!("+{} nuevos", number_text(t.get("new_followers"))), None, p).into_any_element(),
                stat("Leads", number_text(t.get("leads")), format!("{} clics", number_text(t.get("clicks"))), None, p).into_any_element(),
                stat("Ventas", crate::forms::amount_text_es(t.get("sales")), format!("Inversión {}", crate::forms::amount_text_es(t.get("spend"))), None, p).into_any_element(),
            ],
        )
        .into_any_element(),
        None => gpui::Empty.into_any_element(),
    };
    let mut list = ListView::new("pc-metrics", p);
    for m in &months {
        let rows: Vec<AnyElement> = data.metrics.iter().filter(|x| &x.month == m).map(|x| metric_row_el(app, x, p, cx)).collect();
        list = list.group(month_title(m), Some(count_text(rows.len(), "red", "redes").into()), None, 0.0, rows);
    }
    let body = panel("Cifras del mes", Some("Lo que ve en Rendimiento y en su informe del mes. Una fila por mes y red; «Total del mes» es la que resume.".into()), None, list.empty_element(empty_state(IconName::ChartColumn, "Sin cifras", "Apunta el alcance, los seguidores, los leads y las ventas de cada mes.", None, p)), p);
    (vec![filter_el, create], crate::shared::screen().child(stats).child(body).into_any_element())
}

fn metric_row_el(app: &SchwarckApp, m: &MetricRow, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let bits: Vec<String> = [("reach", "alcance"), ("engagement", "interacciones"), ("followers", "seguidores"), ("leads", "leads"), ("posts", "publicaciones")]
        .iter()
        .filter(|(k, _)| m.get(k) > 0.0)
        .map(|(k, l)| format!("{} {l}", number_text(m.get(k))))
        .chain((m.get("sales") > 0.0).then(|| format!("{} en ventas", crate::forms::amount_text_es(m.get("sales")))))
        .collect();
    let key = format!("{}|{}", m.month, m.channel);
    let more = {
        let (key, id, label) = (key.clone(), m.id.clone(), format!("{} de {}", label_of(&METRIC_CHANNELS, &m.channel), month_title(&m.month)));
        row_more(
            app,
            format!("pc-xm-{}", m.id),
            vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil), del_item()],
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Metric, &key, w, cx),
                "del" => this.pc_ask_delete("portal_metrics", &id, format!("¿Borrar las cifras de {label}?"), "Dejan de salir en su Rendimiento y su informe.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    ListRow::new(format!("pc-x-{}", m.id), label_of(&METRIC_CHANNELS, &m.channel).to_string(), p)
        .lead(tile(if m.channel == "total" { IconName::ChartColumn } else { channel_icon(&m.channel) }, if m.channel == "total" { Tone::Accent } else { Tone::Default }, p))
        .detail(if bits.is_empty() { "Sin cifras".to_string() } else { bits.join(" · ") })
        .trailing(more)
        .on_click(crate::shared::cb0(cx, move |this, w, cx| this.pc_open(PortalForm::Metric, &key, w, cx)))
        .into_any_element()
}

fn lead_row_el(app: &SchwarckApp, l: &LeadItem, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let bits: Vec<String> = [
        Some(label_of(&LEAD_SOURCES, &l.source).to_string()),
        (!l.contact.is_empty()).then(|| l.contact.clone()),
        l.value.filter(|v| *v > 0.0).map(crate::forms::amount_text_es),
        (!l.date.is_empty()).then(|| day_text(&l.date)),
        (!l.campaign.is_empty()).then(|| l.campaign.clone()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let id = l.id.clone();
    let stage = {
        let id = id.clone();
        status_menu(app, format!("pc-ls-{id}"), &l.stage, &LEAD_TONES, move |this, k, cx| this.pc_lead_stage(&id, k, cx), p, cx)
    };
    let name = l.name.clone();
    let more = {
        let id = id.clone();
        row_more(
            app,
            format!("pc-lm-{id}"),
            vec![MenuItem::new("edit", "Editar").icon(IconName::Pencil), del_item()],
            move |this, k, w, cx| match k {
                "edit" => this.pc_open(PortalForm::Lead, &id, w, cx),
                "del" => this.pc_ask_delete("portal_leads", &id, format!("¿Borrar a {name}?"), "Sale de su embudo.", cx),
                _ => {}
            },
            p,
            cx,
        )
    };
    let open_id = id.clone();
    ListRow::new(format!("pc-l-{id}"), l.name.clone(), p)
        .lead(tile(IconName::Person, LEAD_TONES.iter().find(|(k, _, _)| *k == l.stage).map(|x| x.2).unwrap_or(Tone::Default), p))
        .detail(bits.join(" · "))
        .trailing(stage)
        .trailing(more)
        .on_click(crate::shared::cb0(cx, move |this, w, cx| this.pc_open(PortalForm::Lead, &open_id, w, cx)))
        .into_any_element()
}

/* «Hoy en todos tus clientes» (widget del Resumen) */

pub fn today_widget(app: &SchwarckApp, shown: &crate::board::Shown, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let ui = &app.portal.work;
    let names: BTreeMap<String, String> = app.pc_portals().into_iter().map(|c| (c.id, c.name)).collect();
    let mut list = FillRows::new("pc-today-rows", shown.lines()).columns(shown.columns());
    match ui.today.as_ref() {
        None => list = list.child(muted_text(if ui.today_loading { "Mirando cada portal…" } else { "Se carga al abrir el Resumen." }, p)),
        Some(all) => {
            let mut rows: Vec<&TodayPortal> = all.values().filter(|t| names.contains_key(&t.client_id)).collect();
            rows.sort_by(|a, b| b.attention().cmp(&a.attention()).then(b.done.cmp(&a.done)));
            if rows.iter().all(|t| t.attention() == 0 && t.done == 0 && t.doing == 0 && t.posts_today == 0 && t.meetings_today == 0) {
                list = list.child(muted_text("Hoy no hay nada que mirar en tus portales.", p));
            }
            for t in rows.into_iter().take(FILL_MAX) {
                let mut bits: Vec<String> = Vec::new();
                if t.needs_studio > 0 {
                    bits.push(count_text(t.needs_studio, "pieza con cambios", "piezas con cambios"));
                }
                if t.to_review > 0 {
                    bits.push(count_text(t.to_review, "entrega por revisar", "entregas por revisar"));
                }
                if t.unseen > 0 {
                    bits.push(count_text(t.unseen, "envío sin ver", "envíos sin ver"));
                }
                if t.meetings_requested > 0 {
                    bits.push(count_text(t.meetings_requested, "reunión pedida", "reuniones pedidas"));
                }
                if t.meetings_today > 0 {
                    bits.push(count_text(t.meetings_today, "reunión hoy", "reuniones hoy"));
                }
                if t.posts_today > 0 {
                    bits.push(count_text(t.posts_today, "publicación hoy", "publicaciones hoy"));
                }
                if t.done > 0 {
                    bits.push(format!("{}{}", count_text(t.done, "hecha", "hechas"), if t.minutes > 0.0 { format!(" · {}", pt::minutes_text(t.minutes)) } else { String::new() }));
                }
                if bits.is_empty() {
                    continue;
                }
                let (id, tab) = (t.client_id.clone(), if t.needs_studio > 0 { "marketing" } else if t.to_review + t.unseen > 0 { "peticiones" } else if t.meetings_requested > 0 { "reuniones" } else { "cronologia" });
                let name = names.get(&t.client_id).cloned().unwrap_or_else(|| "Portal".into());
                let attention = t.attention();
                list = list.child(
                    ListRow::new(format!("pc-td-{id}"), name, p)
                        .lead(tile(IconName::Smartphone, if attention > 0 { Tone::Warning } else { Tone::Success }, p))
                        .detail(bits.join(" · "))
                        .on_click(crate::shared::cb0(cx, move |this, _w, cx| {
                            this.portal.work.active = id.clone();
                            this.portal.work.data = None;
                            this.portal_go_tab(tab, cx);
                        })),
                );
            }
        }
    }
    let reload = icon_button("pc-today-reload", IconName::ArrowRotateRight, BtnVariant::Ghost, BtnSize::Sm, p).tip("Volver a mirar", p).on_click(cx.listener(|this, _ev, _w, cx| this.pc_load_today(cx)));
    widget("Hoy en todos tus clientes", Some("Lo que espera al estudio y lo hecho hoy".into()), Some(reload.into_any_element()), list, p)
}
