//! Modelos de dominio CRM tipados para Schwarck Desktop (`schwarck-core`).
//! Compatibles 1:1 con los JSON de `crm_*` en Supabase y `mobile/src/lib/negocio-types.ts`.

use crate::Result;
use crate::db::LocalDb;
use crate::finance::{
    DocDiscount, DocInput, DocItem, DocPayment, DocPub, DocShipping, DocTax, DocTotals, DocWithholding,
    convert, doc_status, doc_totals, round2,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

static ID_SEQ: AtomicU64 = AtomicU64::new(1);

/// Genera un ID ordenado por tiempo compatible con `CRM_ID = /^[A-Za-z0-9_-]{6,64}$/`.
pub fn gen_crm_id(prefix: &str) -> String {
    let ms = Utc::now().timestamp_millis() as u64;
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("m{prefix}_{ms:x}_{seq:x}")
}

pub fn today_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

/// Un contacto asociado a un cliente (guardado dentro de `crm_customers.data.contacts`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CustomerContact {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub avatar: String,
    #[serde(default)]
    pub primary: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Customer {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(rename = "taxId", default)]
    pub tax_id: String,
    /// `CustomerForm` web: «Web» (`empresa.com`).
    #[serde(default)]
    pub website: String,
    /// `CustomerForm` web: «Dirección» (hasta 400 caracteres).
    #[serde(default)]
    pub address: String,
    /// País del negocio (ej. «Venezuela», «España», «Estados Unidos»).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub country: String,
    /// Logotipo del cliente (`storage://…` o `data:image/…`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub logo: String,
    /// Impuesto por defecto (%) para facturas/cotizaciones de este cliente.
    #[serde(rename = "defaultTaxRate", default, skip_serializing_if = "Option::is_none")]
    pub default_tax_rate: Option<f64>,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub notes: String,
    /// Contactos múltiples del cliente (el principal se espeja en `name`, `email`, `phone`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<CustomerContact>,
    /// `leadId` de la web: el lead del que salió (`leadToCustomer`).
    #[serde(rename = "leadId", default)]
    pub lead_id: String,
    /// `createdAt`: cuándo se creó (lo usa «Lo último que pasó» con «Nuevo cliente»).
    #[serde(rename = "createdAt", default, skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    /// Sus datos de facturación, cuando factura con varias empresas (uno por espacio).
    #[serde(rename = "billingProfiles", default, skip_serializing_if = "Vec::is_empty")]
    pub billing_profiles: Vec<crate::spaces::BillingProfile>,
}

impl Customer {
    /// Devuelve los contactos efectivos: si el registro antiguo no tiene `contacts`, sintetiza
    /// el contacto principal con `name`, `email` y `phone` para editarlo sin perder compatibilidad.
    pub fn resolved_contacts(&self) -> Vec<CustomerContact> {
        if !self.contacts.is_empty() {
            return self.contacts.clone();
        }
        if !self.name.trim().is_empty() || !self.email.trim().is_empty() || !self.phone.trim().is_empty() {
            let contact_name = if !self.company.trim().is_empty() && self.name.trim() == self.company.trim() {
                String::new()
            } else {
                self.name.clone()
            };
            return vec![CustomerContact {
                id: gen_crm_id("cnt"),
                name: contact_name,
                role: String::new(),
                email: self.email.clone(),
                phone: self.phone.clone(),
                avatar: String::new(),
                primary: true,
            }];
        }
        vec![CustomerContact { id: gen_crm_id("cnt"), primary: true, ..Default::default() }]
    }

    /// Mantiene sincronizados los campos raíz (`name`, `email`, `phone`) con el contacto principal
    /// para que facturas, WhatsApp, MCP y móvil sigan funcionando sin cambios.
    pub fn sync_primary_contact(&mut self) {
        self.contacts.retain(|c| {
            !c.name.trim().is_empty()
                || !c.role.trim().is_empty()
                || !c.email.trim().is_empty()
                || !c.phone.trim().is_empty()
                || !c.avatar.trim().is_empty()
        });
        if self.contacts.is_empty() {
            if self.name.trim().is_empty() && !self.company.trim().is_empty() {
                self.name = self.company.trim().to_string();
            }
            return;
        }
        let primary_idx = self.contacts.iter().position(|c| c.primary).unwrap_or(0);
        for (i, c) in self.contacts.iter_mut().enumerate() {
            if c.id.is_empty() {
                c.id = gen_crm_id("cnt");
            }
            c.primary = i == primary_idx;
        }
        let p = &self.contacts[primary_idx];
        let p_name = p.name.trim();
        self.name = if !p_name.is_empty() {
            p_name.to_string()
        } else if !self.company.trim().is_empty() {
            self.company.trim().to_string()
        } else {
            self.name.clone()
        };
        if !p.email.trim().is_empty() || self.email.trim().is_empty() {
            self.email = p.email.trim().to_string();
        }
        if !p.phone.trim().is_empty() || self.phone.trim().is_empty() {
            self.phone = p.phone.trim().to_string();
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Lead {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    /// `LEAD_STAGES` de `domain.js`: new, contacted, qualified, proposal, negotiation, won, lost.
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub interest: String,
    #[serde(default)]
    pub probability: Option<u8>,
    #[serde(rename = "createdOn", default)]
    pub created_on: String,
    #[serde(rename = "nextAt", default)]
    pub next_at: Option<String>,
    #[serde(rename = "nextNote", default)]
    pub next_note: String,
    /// `customerId` de la web (antes `convertedCustomerId` en escritorio: se sigue leyendo).
    #[serde(rename = "customerId", alias = "convertedCustomerId", default)]
    pub converted_customer_id: Option<String>,
    #[serde(default)]
    pub website: String,
    #[serde(rename = "brandId", default)]
    pub brand_id: String,
    #[serde(rename = "campaignId", default)]
    pub campaign_id: String,
    #[serde(rename = "postId", default)]
    pub post_id: String,
    #[serde(rename = "lostReason", default)]
    pub lost_reason: String,
    #[serde(rename = "lostFrom", default)]
    pub lost_from: String,
    #[serde(rename = "stageAt", default)]
    pub stage_at: String,
    #[serde(rename = "wonAt", default)]
    pub won_at: String,
    #[serde(rename = "lostAt", default)]
    pub lost_at: String,
    /// «Lo hablado»: lo más reciente primero, como `logActivity` (hasta 300).
    #[serde(default)]
    pub activities: Vec<LeadActivity>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    /// Su espacio (`spaceId`); vacío = el de su marca (ver `spaces::brand_space`).
    #[serde(rename = "spaceId", default, skip_serializing_if = "String::is_empty")]
    pub space_id: String,
}

/// Una entrada de «Lo hablado» (`logActivity` de `domain.js`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LeadActivity {
    #[serde(default)]
    pub id: String,
    /// message | call | email | meeting | note | stage
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub at: String,
}

/// `LEAD_STAGES` de `domain.js`: clave, nombre y probabilidad de cierre por defecto.
pub const LEAD_STAGES: [(&str, &str, u8); 7] = [
    ("new", "Nuevo", 10),
    ("contacted", "Contactado", 20),
    ("qualified", "Calificado", 40),
    ("proposal", "Propuesta", 60),
    ("negotiation", "Negociación", 80),
    ("won", "Ganado", 100),
    ("lost", "Perdido", 0),
];
/// `OPEN_STAGES` de `domain.js`.
pub const OPEN_STAGES: [&str; 5] = ["new", "contacted", "qualified", "proposal", "negotiation"];
/// `LOST_REASONS` de `domain.js`.
pub const LOST_REASONS: [&str; 6] = ["Precio", "No respondió", "Eligió a otro", "No era el momento", "No encaja con lo que hacemos", "Otro"];
/// `ACTIVITIES` de `domain.js`.
pub const LEAD_ACTIVITIES: [(&str, &str); 5] = [("message", "Mensaje"), ("call", "Llamada"), ("email", "Correo"), ("meeting", "Reunión"), ("note", "Nota")];

/// `SOURCES` de `domain.js`.
pub const LEAD_SOURCES: &[(&str, &str)] = &[
    ("instagram", "Instagram"),
    ("facebook", "Facebook"),
    ("tiktok", "TikTok"),
    ("whatsapp", "WhatsApp"),
    ("web", "Web"),
    ("google", "Google"),
    ("referral", "Recomendación"),
    ("ads", "Anuncios"),
    ("event", "Evento"),
    ("email", "Correo"),
    ("other", "Otro"),
];

/// Clave web de la fuente de un lead (`l.source || 'other'`): acepta la clave, su texto o los
/// textos que guardaba la app antes («Referido», «Directo»).
pub fn lead_source_key(src: &str) -> Option<&'static str> {
    let s = src.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("directo") {
        return Some("other");
    }
    if s.eq_ignore_ascii_case("referido") {
        return Some("referral");
    }
    LEAD_SOURCES
        .iter()
        .find(|(k, l)| k.eq_ignore_ascii_case(s) || l.eq_ignore_ascii_case(s))
        .map(|(k, _)| *k)
}

/// Texto de la fuente (`SOURCES[l.source || 'other']`); un texto propio desconocido se muestra tal cual.
pub fn lead_source_label(src: &str) -> String {
    match lead_source_key(src) {
        Some(k) => LEAD_SOURCES.iter().find(|(key, _)| *key == k).map(|(_, l)| (*l).to_string()).unwrap_or_default(),
        None => src.trim().to_string(),
    }
}

/// `nf2` de `negocio-core.js` (`es-VE`, dos decimales y siempre con miles): «1.450,00».
pub fn amount_text2(v: f64) -> String {
    let v = if v.is_finite() { v.abs() } else { 0.0 };
    let s = format!("{v:.2}");
    let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{grouped},{frac}")
}

/// `money(value, code)` de `negocio-core.js`: «$1.450,00», «€90,00», «Bs 36,50», «12,00 USDT» y
/// el signo «−» delante si es negativo.
pub fn money(value: f64, code: &str) -> String {
    let code = if code.is_empty() { "USD" } else { code };
    let n = amount_text2(value);
    let text = match code {
        "USD" => format!("${n}"),
        "EUR" => format!("€{n}"),
        "VES" => format!("Bs {n}"),
        other => format!("{n} {other}"),
    };
    if value < -0.004 { format!("−{text}") } else { text }
}

/// Meses cortos de `Intl.DateTimeFormat('es', { month: 'short' })` sin el punto.
const MONTHS_SHORT_ES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];

fn parse_iso_day(iso: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(iso.get(..10).unwrap_or(iso), "%Y-%m-%d").ok()
}

/// `shortDate` de `negocio-core.js`: «7 dic».
pub fn short_date_es(iso: &str) -> String {
    use chrono::Datelike;
    match parse_iso_day(iso) {
        Some(d) => format!("{} {}", d.day(), MONTHS_SHORT_ES[d.month0() as usize]),
        None => String::new(),
    }
}

/// `dateText` de `negocio-core.js`: «7 dic 2026».
pub fn date_text_es(iso: &str) -> String {
    use chrono::Datelike;
    match parse_iso_day(iso) {
        Some(d) => format!("{} {} {}", d.day(), MONTHS_SHORT_ES[d.month0() as usize], d.year()),
        None => String::new(),
    }
}

/// Fecha y hora local en español: «17 de diciembre de 2026, 01:47».
pub fn stamp_text_es(iso: &str) -> String {
    use chrono::{Datelike, Timelike};
    const MONTHS: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio",
        "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre",
    ];
    match chrono::DateTime::parse_from_rfc3339(iso) {
        Ok(dt) => {
            let l = dt.with_timezone(&chrono::Local);
            format!("{} de {} de {}, {:02}:{:02}", l.day(), MONTHS[l.month0() as usize], l.year(), l.hour(), l.minute())
        }
        Err(_) => date_text_es(iso),
    }
}

/// `addDays` de `negocio-core.js`.
pub fn add_days_iso(iso: &str, days: i64) -> String {
    match parse_iso_day(iso) {
        Some(d) => (d + chrono::Duration::days(days)).format("%Y-%m-%d").to_string(),
        None => iso.to_string(),
    }
}

/// `followText` de `domain.js`: Hoy, Mañana, «Hace N d» o la fecha corta.
pub fn follow_text(iso: &str, today: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    if iso == today {
        return "Hoy".into();
    }
    if iso == add_days_iso(today, 1) {
        return "Mañana".into();
    }
    if iso < today {
        if let (Some(a), Some(b)) = (parse_iso_day(iso), parse_iso_day(today)) {
            return format!("Hace {} d", (b - a).num_days());
        }
    }
    short_date_es(iso)
}

/// Hora de una anotación de «Lo hablado» (`toLocaleString('es', { day: 'numeric', month: 'short',
/// hour: '2-digit', minute: '2-digit' })`): «6 dic, 14:05» en la hora local.
/// `editedText` de `Paginas.jsx:114`: «Editada el 6 dic 2026, 14:05» o «Sin guardar todavía».
pub fn edited_text_es(updated_at: &str) -> String {
    edited_text_tz(updated_at, &chrono::Local)
}

fn edited_text_tz<Tz: chrono::TimeZone>(updated_at: &str, tz: &Tz) -> String {
    use chrono::{Datelike, Timelike};
    if updated_at.trim().is_empty() {
        return "Sin guardar todavía".into();
    }
    match chrono::DateTime::parse_from_rfc3339(updated_at) {
        Ok(d) => {
            let d = d.with_timezone(tz);
            format!("Editada el {} {} {}, {:02}:{:02}", d.day(), MONTHS_SHORT_ES[d.month0() as usize], d.year(), d.hour(), d.minute())
        }
        Err(_) => format!("Editada el {}", date_text_es(updated_at)),
    }
}

pub fn activity_when_es(at: &str) -> String {
    activity_when_tz(at, &chrono::Local)
}

fn activity_when_tz<Tz: chrono::TimeZone>(at: &str, tz: &Tz) -> String {
    use chrono::{Datelike, Timelike};
    match chrono::DateTime::parse_from_rfc3339(at) {
        Ok(d) => {
            let d = d.with_timezone(tz);
            format!("{} {}, {:02}:{:02}", d.day(), MONTHS_SHORT_ES[d.month0() as usize], d.hour(), d.minute())
        }
        Err(_) => short_date_es(at),
    }
}

/// Nombre de la etapa (`stageOf`: lo desconocido cuenta como «Nuevo»).
pub fn lead_stage_label(stage: &str) -> &'static str {
    LEAD_STAGES.iter().find(|s| s.0 == stage).map(|s| s.1).unwrap_or("Nuevo")
}

/// Posición en `STAGE_ORDER` (lo desconocido, como «Nuevo»).
pub fn lead_stage_index(stage: &str) -> usize {
    LEAD_STAGES.iter().position(|s| s.0 == stage).unwrap_or(0)
}

pub fn is_open_stage(stage: &str) -> bool {
    OPEN_STAGES.contains(&stage)
}

impl Lead {
    /// `leadName`: nombre, si no la empresa, si no «Sin nombre».
    pub fn display_name(&self) -> String {
        let n = self.name.trim();
        if !n.is_empty() {
            return n.to_string();
        }
        let c = self.company.trim();
        if !c.is_empty() {
            return c.to_string();
        }
        "Sin nombre".into()
    }

    /// `probOf`: la probabilidad propia o la de su etapa.
    pub fn prob(&self) -> u8 {
        self.probability.unwrap_or_else(|| {
            let st = if LEAD_STAGES.iter().any(|s| s.0 == self.stage) { self.stage.as_str() } else { "new" };
            LEAD_STAGES.iter().find(|s| s.0 == st).map(|s| s.2).unwrap_or(10)
        })
    }

    pub fn is_open(&self) -> bool {
        is_open_stage(&self.stage)
    }

    /// `isDue`: abierto y con el siguiente paso para hoy o antes.
    pub fn is_due(&self, today: &str) -> bool {
        self.is_open() && self.next_at.as_deref().is_some_and(|d| !d.is_empty() && d <= today)
    }

    /// `logActivity`: lo nuevo arriba y, como mucho, 300 entradas.
    pub fn log_activity(&mut self, kind: &str, text: impl Into<String>) {
        self.activities.insert(0, LeadActivity { id: gen_crm_id("act"), kind: kind.into(), text: text.into(), at: now_iso() });
        self.activities.truncate(300);
    }

    /// `setLeadStage` de `domain.js`: cambia la etapa, guarda fechas y motivo, y lo anota.
    /// Devuelve `false` si ya estaba en esa etapa.
    pub fn apply_stage(&mut self, stage: &str, reason: &str) -> bool {
        if self.stage == stage {
            return false;
        }
        let from = self.stage.clone();
        self.stage = stage.to_string();
        self.stage_at = now_iso();
        self.probability = None;
        match stage {
            "won" => {
                self.won_at = now_iso();
                self.lost_at.clear();
                self.next_at = None;
            }
            "lost" => {
                self.lost_at = now_iso();
                self.lost_from = if is_open_stage(&from) {
                    from.clone()
                } else if self.lost_from.is_empty() {
                    "new".into()
                } else {
                    self.lost_from.clone()
                };
                self.lost_reason = reason.to_string();
                self.won_at.clear();
                self.next_at = None;
            }
            _ => {
                self.won_at.clear();
                self.lost_at.clear();
            }
        }
        let from_label = LEAD_STAGES.iter().find(|s| s.0 == from).map(|s| s.1).unwrap_or("Sin etapa");
        let mut text = format!("{from_label} → {}", lead_stage_label(stage));
        if !reason.is_empty() {
            text.push_str(&format!(" · {reason}"));
        }
        self.log_activity("stage", text);
        true
    }
}

/// Una etapa del proyecto (`{ id, name, done, doneAt }`): se completan en orden.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectStage {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_bool")]
    pub done: bool,
    #[serde(rename = "doneAt", default, deserialize_with = "de_str")]
    pub done_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un proyecto (`newProject` de `negocio-work.js`). La tarifa es `rate`; los proyectos guardados
/// antes por el escritorio la tenían como `hourlyRate` y se leen igual (`list_projects`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    /// La clave corta (`WEB`, `CF`) con la que se numeran sus tareas.
    #[serde(default, deserialize_with = "de_str")]
    pub code: String,
    /// Claves de antes: las claves viejas de sus tareas siguen llevando a ellas.
    #[serde(rename = "oldCodes", default, deserialize_with = "de_str_vec", skip_serializing_if = "Vec::is_empty")]
    pub old_codes: Vec<String>,
    #[serde(rename = "customerId", default, deserialize_with = "de_str")]
    pub customer_id: String,
    /// `pending` | `active` | `paused` | `completed`.
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    #[serde(default, deserialize_with = "de_num")]
    pub budget: f64,
    /// Tarifa por hora de sus tareas y horas (si no tienen otra).
    #[serde(default, deserialize_with = "de_num")]
    pub rate: f64,
    #[serde(rename = "startDate", default, deserialize_with = "de_str")]
    pub start_date: String,
    #[serde(rename = "dueDate", default, deserialize_with = "de_str")]
    pub due_date: String,
    #[serde(default, deserialize_with = "de_str")]
    pub description: String,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub stages: Vec<ProjectStage>,
    /// `logProject`: cambios de estado y tareas borradas (`{ at, kind, text }`), lo último primero.
    #[serde(default, deserialize_with = "de_null_vec", skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Value>,
    /// Modo de aviso al portal/APK del cliente: `""` / `manual` | `on_done` | `on_status` | `daily`.
    #[serde(rename = "notifyMode", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub notify_mode: String,
    #[serde(rename = "createdAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un punto del checklist de una tarea.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskCheck {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub text: String,
    #[serde(default, deserialize_with = "de_bool")]
    pub done: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un comentario de la conversación de una tarea.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskComment {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub text: String,
    #[serde(default, deserialize_with = "de_str")]
    pub at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Una relación guardada en la tarea (`{ id, type: blocks | related | duplicate, to }`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskLink {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(rename = "type", default, deserialize_with = "de_str")]
    pub kind: String,
    #[serde(default, deserialize_with = "de_str")]
    pub to: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Una tarea (`newTask` de `negocio-work.js`): su número dentro del proyecto da la clave (`WEB-12`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Task {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_count")]
    pub num: u64,
    #[serde(rename = "projectId", default, deserialize_with = "de_str")]
    pub project_id: String,
    #[serde(rename = "parentId", default, deserialize_with = "de_str")]
    pub parent_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    /// `request` | `todo` | `doing` | `review` | `done`.
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    /// `""` | `low` | `medium` | `high`.
    #[serde(default, deserialize_with = "de_str")]
    pub priority: String,
    #[serde(rename = "startDate", default, deserialize_with = "de_str")]
    pub start_date: String,
    #[serde(rename = "dueDate", default, deserialize_with = "de_str")]
    pub due_date: String,
    /// Precio cerrado: si es mayor que cero, la tarea se cobra por ese valor y sus horas no suman dinero.
    #[serde(default, deserialize_with = "de_num")]
    pub value: f64,
    /// Su tarifa; `null` = la del proyecto (o la general).
    #[serde(default, deserialize_with = "de_opt_num")]
    pub rate: Option<f64>,
    /// Moneda explícita de la tarea (vacía = la del proyecto o la moneda base).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub currency: String,
    /// Recurrencia: `""` (única/fija) | `daily` | `weekly` | `biweekly` | `monthly`.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub recurrence: String,
    /// Modo de aviso al portal/APK: `""` / `manual` | `on_done` | `on_status` | `daily`.
    #[serde(rename = "notifyMode", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub notify_mode: String,
    /// Última vez que se envió un aviso de avance al portal del cliente (ISO-8601).
    #[serde(rename = "lastNotifiedAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub last_notified_at: String,
    #[serde(default, deserialize_with = "de_str")]
    pub description: String,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub checklist: Vec<TaskCheck>,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub comments: Vec<TaskComment>,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub links: Vec<TaskLink>,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub refs: Vec<Value>,
    /// Claves de antes (al cambiar de proyecto).
    #[serde(rename = "oldKeys", default, deserialize_with = "de_str_vec", skip_serializing_if = "Vec::is_empty")]
    pub old_keys: Vec<String>,
    /// Su sitio en la columna del tablero.
    #[serde(default, deserialize_with = "de_num")]
    pub order: f64,
    #[serde(rename = "doneAt", default, deserialize_with = "de_str")]
    pub done_at: String,
    #[serde(rename = "invoiceId", default, deserialize_with = "de_str")]
    pub invoice_id: String,
    #[serde(rename = "createdAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Unas horas (`newEntry` de `negocio-work.js`). El temporizador es la entrada con `running`.
/// Las guardadas antes por el escritorio tenían `description` y `billedDocId`; se leen igual.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeEntry {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(rename = "projectId", default, deserialize_with = "de_str")]
    pub project_id: String,
    #[serde(rename = "taskId", default, deserialize_with = "de_str")]
    pub task_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub note: String,
    #[serde(default, deserialize_with = "de_str")]
    pub date: String,
    #[serde(default, deserialize_with = "de_str")]
    pub start: String,
    #[serde(default, deserialize_with = "de_str")]
    pub end: String,
    #[serde(default, deserialize_with = "de_num")]
    pub minutes: f64,
    #[serde(default, deserialize_with = "de_bool")]
    pub running: bool,
    /// Lo acumulado antes de cada pausa, en milisegundos.
    #[serde(rename = "accMs", default, deserialize_with = "de_num")]
    pub acc_ms: f64,
    /// Cuándo se reanudó (vacío = en pausa).
    #[serde(rename = "resumedAt", default, deserialize_with = "de_str")]
    pub resumed_at: String,
    /// Tarifa puesta a mano; `null` = la de su tarea, su proyecto o la general en cada momento.
    #[serde(default, deserialize_with = "de_opt_num")]
    pub rate: Option<f64>,
    /// `billable !== false`: si falta o es `null`, cuenta como facturable.
    #[serde(default = "yes", deserialize_with = "de_billable")]
    pub billable: bool,
    #[serde(rename = "invoiceId", default, deserialize_with = "de_str")]
    pub invoice_id: String,
    #[serde(rename = "createdAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl Default for TimeEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            project_id: String::new(),
            task_id: String::new(),
            note: String::new(),
            date: String::new(),
            start: String::new(),
            end: String::new(),
            minutes: 0.0,
            running: false,
            acc_ms: 0.0,
            resumed_at: String::new(),
            rate: None,
            billable: true,
            invoice_id: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
            extra: serde_json::Map::new(),
        }
    }
}

/// Un gasto como lo guarda la web (`ExpenseForm` de `Gastos.jsx`): su concepto, el importe en su
/// moneda y, si no es la principal, la tasa del día con la que se pasó (`rate`, frente a `rateBase`,
/// con su fuente); el proveedor (`vendorId` y su nombre), la categoría, la forma de pago, las notas
/// y el recibo subido (`{ id, type, name, size }` o `null`). Lo que no se conoce se guarda tal cual.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Expense {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    #[serde(default, deserialize_with = "de_num")]
    pub amount: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    #[serde(default, deserialize_with = "de_num")]
    pub rate: f64,
    #[serde(rename = "rateBase", default, deserialize_with = "de_str")]
    pub rate_base: String,
    #[serde(rename = "rateSource", default, deserialize_with = "de_str")]
    pub rate_source: String,
    #[serde(rename = "vendorId", default, deserialize_with = "de_str")]
    pub vendor_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub vendor: String,
    #[serde(rename = "categoryId", default, deserialize_with = "de_str")]
    pub category_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub date: String,
    #[serde(default, deserialize_with = "de_str")]
    pub method: String,
    /// Frecuencia explícita de gasto recurrente: `""` (único) | `weekly` | `monthly` | `quarterly` | `yearly`.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub recurrence: String,
    #[serde(default, deserialize_with = "de_str")]
    pub notes: String,
    #[serde(default)]
    pub receipt: Value,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl Expense {
    /// El recibo subido, si lo hay: su `id` en el almacén de archivos del panel.
    pub fn receipt_id(&self) -> Option<&str> {
        self.receipt.get("id").and_then(Value::as_str).filter(|s| !s.is_empty())
    }
}

/// Un proveedor (`vendors`): se crea solo al escribir su nombre en un gasto; con su web se ve su logo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Vendor {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub domain: String,
    #[serde(rename = "categoryId", default, deserialize_with = "de_str")]
    pub category_id: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Una categoría de gastos (`categories`): nombre, color por nombre (los de CeroFiao), orden y si
/// está archivada (no sale en el formulario, pero los gastos que la usan la conservan).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub color: String,
    #[serde(default, deserialize_with = "de_num")]
    pub order: f64,
    #[serde(default, deserialize_with = "de_bool")]
    pub archived: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// `Number(x) || 0` de la web: acepta números, textos con número y `null` (la línea o el pago no se
/// pierde por un `"2"` o un `null`, que antes hacía descartar el documento entero al leerlo).
fn de_num<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<f64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0),
        Value::String(t) => t.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0),
        Value::Bool(b) => f64::from(u8::from(b)),
        _ => 0.0,
    })
}

/// Un texto que puede llegar como `null`.
fn de_str<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(t) => t,
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    })
}

/// Una lista que puede llegar como `null`.
fn de_null_vec<'de, D, T>(d: D) -> std::result::Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default())
}

/// `Boolean(x)` de la web para los interruptores guardados (`true`, `1`, `"true"`).
fn de_bool<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(t) => !t.is_empty() && t != "false",
        _ => false,
    })
}

/// `billable !== false`: solo un `false` explícito deja las horas fuera de lo que se cobra.
fn de_billable<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<bool, D::Error> {
    Ok(!matches!(Value::deserialize(d)?, Value::Bool(false)))
}

fn yes() -> bool {
    true
}

/// Un número que puede faltar o ser `null` (la tarifa «heredada»).
fn de_opt_num<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().filter(|v| v.is_finite()),
        Value::String(t) if !t.trim().is_empty() => t.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        _ => None,
    })
}

/// Un contador entero (`num` de las tareas) que puede llegar como texto o decimal.
fn de_count<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<u64, D::Error> {
    let v = de_num(d)?;
    Ok(if v > 0.0 { v.round() as u64 } else { 0 })
}

/// Una lista de textos que puede llegar como `null` (los que no son texto se saltan).
fn de_str_vec<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(a) => a.into_iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    })
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Una línea de la hoja (`{ id, name, description, qty, price }` de `newDoc`): `name` es el concepto y
/// `description` el detalle de debajo. Lo que la web guarde aparte (unidad, catálogo…) se conserva.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocLineItem {
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub description: String,
    #[serde(default, deserialize_with = "de_num")]
    pub qty: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub price: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un pago (`payments.jsx`): fuera de la moneda principal guarda la tasa del día (`rate` frente a
/// `rateBase`, con su fuente) y, si se generó, el recibo enlazado.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocPaymentRecord {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_num")]
    pub amount: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub date: String,
    #[serde(default, deserialize_with = "de_str")]
    pub method: String,
    #[serde(default, deserialize_with = "de_str")]
    pub note: String,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero")]
    pub rate: f64,
    #[serde(rename = "rateBase", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub rate_base: String,
    #[serde(rename = "rateSource", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub rate_source: String,
    #[serde(rename = "receiptId", default, deserialize_with = "de_str")]
    pub receipt_id: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl DocLineItem {
    /// El concepto de la línea: `name` y, en las hojas de antes (solo `description`), la descripción.
    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() { self.description.as_str() } else { self.name.as_str() }
    }

    /// La imagen de la línea (`image`): un `storage://…` del escritorio o una dirección de antes.
    pub fn image(&self) -> &str {
        self.extra.get("image").and_then(Value::as_str).map(str::trim).unwrap_or("")
    }

    /// El servicio del catálogo del que salió, si salió de uno.
    pub fn catalog_id(&self) -> &str {
        self.extra.get("catalogId").and_then(Value::as_str).unwrap_or("")
    }

    /// Cómo se cobra (`catalog::UNITS`), escrito para esta cantidad: «2 horas» → `horas`.
    pub fn unit_text(&self) -> String {
        crate::catalog::unit_text(self.extra.get("unit").and_then(Value::as_str).unwrap_or(""), self.qty)
    }
}

/// La copia de los datos del cliente que guarda cada documento (`snapshotCustomer`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocCustomer {
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub company: String,
    #[serde(default, deserialize_with = "de_str")]
    pub email: String,
    #[serde(default, deserialize_with = "de_str")]
    pub phone: String,
    #[serde(default, deserialize_with = "de_str")]
    pub address: String,
    #[serde(rename = "taxId", default, deserialize_with = "de_str")]
    pub tax_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub website: String,
    /// Campos extra personalizados (`extraFields`) y claves futuras de la hoja.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl DocCustomer {
    /// `snapshotCustomer(c)`.
    pub fn of(c: &Customer) -> Self {
        Self {
            name: c.name.clone(),
            company: c.company.clone(),
            email: c.email.clone(),
            phone: c.phone.clone(),
            address: c.address.clone(),
            tax_id: c.tax_id.clone(),
            website: c.website.clone(),
            extra: serde_json::Map::new(),
        }
    }
}

/// La equivalencia del documento en otra moneda (`equiv`: «1 USD = 36,50 Bs» del día de emisión).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocEquiv {
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    #[serde(default, deserialize_with = "de_num")]
    pub rate: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocRecord {
    pub id: String,
    #[serde(rename = "type", default)]
    pub doc_type: String, // "invoice" | "quote" | "proposal" | "receipt"
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    #[serde(default, deserialize_with = "de_str")]
    pub number: String,
    #[serde(rename = "customerId", default, deserialize_with = "de_str")]
    pub customer_id: String,
    #[serde(rename = "projectId", default, deserialize_with = "de_str")]
    pub project_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    #[serde(rename = "issueDate", default, deserialize_with = "de_str")]
    pub issue_date: String,
    #[serde(rename = "dueDate", default)]
    pub due_date: Option<String>,
    #[serde(rename = "validUntil", default)]
    pub valid_until: Option<String>,
    #[serde(default, deserialize_with = "de_str")]
    pub notes: String,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub items: Vec<DocLineItem>,
    #[serde(default)]
    pub discount: Option<DocDiscount>,
    #[serde(default)]
    pub tax: Option<DocTax>,
    #[serde(default)]
    pub withholding: Option<DocWithholding>,
    #[serde(default)]
    pub shipping: Option<DocShipping>,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub payments: Vec<DocPaymentRecord>,
    #[serde(rename = "shareToken", default)]
    pub share_token: Option<String>,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    /// `snapshotCustomer` del momento en que se hizo (lo que se ve en la hoja y en la lista).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer: Option<DocCustomer>,
    /// Título de las propuestas (la cabecera de la ficha lo prefiere al número).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equiv: Option<DocEquiv>,
    #[serde(rename = "createdAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "sentAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub sent_at: String,
    /// Número de la cotización de la que salió esta factura (`toInvoice`).
    #[serde(rename = "fromQuote", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub from_quote: String,
    #[serde(rename = "fromQuoteId", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub from_quote_id: String,
    /// La factura en que se convirtió una cotización o propuesta; en un recibo, la factura que paga.
    #[serde(rename = "invoiceId", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub invoice_id: String,
    #[serde(rename = "invoiceNumber", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub invoice_number: String,
    #[serde(rename = "paymentId", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub payment_id: String,
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub method: String,
    #[serde(rename = "balanceAfter", default, skip_serializing_if = "Option::is_none")]
    pub balance_after: Option<f64>,
    /// Lo demás de la hoja web (`from`, `style`, `blocks`, `sections`, `payment`, `signature`…):
    /// el escritorio no lo pinta todavía, pero lo devuelve intacto al guardar.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl DocRecord {
    pub fn to_doc_input(&self) -> DocInput {
        DocInput {
            doc_type: self.doc_type.clone(),
            status: self.status.clone(),
            due_date: self.due_date.clone(),
            valid_until: self.valid_until.clone(),
            items: self
                .items
                .iter()
                .map(|i| DocItem {
                    qty: i.qty,
                    price: i.price,
                })
                .collect(),
            discount: self.discount.clone(),
            tax: self.tax.clone(),
            withholding: self.withholding.clone(),
            shipping: self.shipping.clone(),
            payments: self
                .payments
                .iter()
                .map(|p| DocPayment { amount: p.amount })
                .collect(),
        }
    }

    pub fn totals(&self) -> DocTotals {
        doc_totals(&self.to_doc_input())
    }

    pub fn computed_status(&self) -> String {
        let p = self.doc_pub();
        doc_status(&self.to_doc_input(), &today_iso(), p.as_ref())
    }

    /// Resumen público del documento reconstruido desde `crm_doc_events` (vistas, firma o rechazo).
    pub fn doc_pub(&self) -> Option<DocPub> {
        self.extra.get("pub").filter(|v| v.is_object()).and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    /// Token activo del enlace compartido (`shareToken` o `share.token`).
    pub fn share_token_resolved(&self) -> Option<&str> {
        self.share_token
            .as_deref()
            .filter(|t| !t.is_empty())
            .or_else(|| self.extra.get("share").and_then(|s| s.get("token")).and_then(Value::as_str).filter(|t| !t.is_empty()))
    }

    /// URI `storage://negocio/...` de la firma dibujada, si el cliente firmó a mano.
    pub fn pub_signature_uri(&self) -> Option<String> {
        let path = self.extra.get("pub")?.get("signaturePath")?.as_str()?;
        signature_storage_uri(path)
    }

    pub fn type_label(&self) -> &'static str {
        match self.doc_type.as_str() {
            "invoice" => "Factura",
            "quote" => "Cotización",
            "proposal" => "Propuesta",
            "receipt" => "Recibo",
            _ => "Documento",
        }
    }

    /// `customerName(d)` de `domain.js:133`: la copia del documento y, si no, la ficha del cliente.
    pub fn customer_name(&self, customers: &[Customer]) -> String {
        let snap = self.customer.as_ref();
        snap.map(|c| c.name.as_str())
            .filter(|x| !x.is_empty())
            .or_else(|| snap.map(|c| c.company.as_str()).filter(|x| !x.is_empty()))
            .or_else(|| customers.iter().find(|c| !self.customer_id.is_empty() && c.id == self.customer_id).map(|c| c.name.as_str()).filter(|x| !x.is_empty()))
            .unwrap_or("Sin cliente")
            .to_string()
    }

    /// El cliente tiene un enlace para verlo (`d.share` de la web o el `shareToken` del escritorio).
    pub fn has_share(&self) -> bool {
        self.extra.get("share").is_some_and(|v| !v.is_null()) || self.share_token.as_deref().is_some_and(|t| !t.is_empty())
    }

    /// `SIGNABLE`: cotizaciones y propuestas, las que el cliente acepta o rechaza.
    pub fn signable(&self) -> bool {
        self.doc_type == "quote" || self.doc_type == "proposal"
    }

    /// `d.payment?.templateId`: la forma de cobro elegida en la hoja.
    pub fn payment_template_id(&self) -> Option<&str> {
        self.extra.get("payment").and_then(|p| p.get("templateId")).and_then(Value::as_str).filter(|x| !x.is_empty())
    }
}

/// Evento público de un documento (`crm_doc_events`: apertura, firma o rechazo desde `/documento/`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocEvent {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub doc_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub event_type: String,
    #[serde(default, deserialize_with = "de_str")]
    pub actor_name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub mode: String,
    #[serde(default, deserialize_with = "de_str")]
    pub reason: String,
    #[serde(default, deserialize_with = "de_str")]
    pub signature_path: String,
    #[serde(default, deserialize_with = "de_str")]
    pub occurred_at: String,
    #[serde(default, deserialize_with = "de_str")]
    pub created_at: String,
}

impl DocEvent {
    pub fn at(&self) -> &str {
        if self.occurred_at.is_empty() { &self.created_at } else { &self.occurred_at }
    }
}

/// Convierte `signature_path` (`signatures/<id>.png`) a URI `storage://negocio/...`.
pub fn signature_storage_uri(signature_path: &str) -> Option<String> {
    let clean = signature_path.trim().trim_start_matches("storage://").trim_start_matches('/');
    if clean.is_empty() {
        return None;
    }
    if clean.starts_with("http://") || clean.starts_with("https://") || clean.starts_with("data:") {
        return Some(clean.to_string());
    }
    if clean.starts_with("negocio/") {
        Some(format!("storage://{clean}"))
    } else {
        Some(format!("storage://negocio/{clean}"))
    }
}

/// Resume una lista de eventos públicos en el mismo objeto `pub` que usan web, móvil y `doc_sheet`.
pub fn summarize_doc_events(events: &[DocEvent]) -> Value {
    let mut ordered: Vec<&DocEvent> = events.iter().collect();
    ordered.sort_by(|a, b| a.at().cmp(b.at()).then_with(|| a.id.cmp(&b.id)));
    let mut views: u64 = 0;
    let mut viewed_at = String::new();
    let mut last_view_at = String::new();
    let mut accepted_at = String::new();
    let mut declined_at = String::new();
    let mut name = String::new();
    let mut mode = String::new();
    let mut reason = String::new();
    let mut signature_path = String::new();
    for ev in ordered {
        let at = ev.at();
        match ev.event_type.as_str() {
            "viewed" => {
                views += 1;
                if viewed_at.is_empty() || (!at.is_empty() && at < viewed_at.as_str()) {
                    viewed_at = at.to_string();
                }
                if !at.is_empty() && (last_view_at.is_empty() || at > last_view_at.as_str()) {
                    last_view_at = at.to_string();
                }
            }
            "accepted" => {
                accepted_at = at.to_string();
                name = ev.actor_name.clone();
                mode = if ev.mode.is_empty() { "typed".into() } else { ev.mode.clone() };
                signature_path = ev.signature_path.clone();
            }
            "declined" => {
                declined_at = at.to_string();
                reason = ev.reason.clone();
            }
            _ => {}
        }
    }
    let mut map = serde_json::Map::new();
    map.insert("views".into(), json!(views));
    if !viewed_at.is_empty() {
        map.insert("viewedAt".into(), json!(viewed_at));
    }
    if !last_view_at.is_empty() {
        map.insert("lastViewAt".into(), json!(last_view_at));
    }
    if !accepted_at.is_empty() {
        map.insert("acceptedAt".into(), json!(accepted_at));
        map.insert("name".into(), json!(name));
        map.insert("mode".into(), json!(mode));
        if !signature_path.is_empty() {
            map.insert("signaturePath".into(), json!(signature_path));
        }
    }
    if !declined_at.is_empty() {
        map.insert("declinedAt".into(), json!(declined_at));
        if !reason.is_empty() {
            map.insert("reason".into(), json!(reason));
        }
    }
    Value::Object(map)
}

/// `DOC_PREFIX` del servidor (`worker/index.js:460`): la serie de cada tipo.
pub fn doc_prefix(doc_type: &str) -> Option<&'static str> {
    match doc_type {
        "invoice" => Some("FAC"),
        "quote" => Some("COT"),
        "receipt" => Some("REC"),
        "proposal" => Some("PRO"),
        _ => None,
    }
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Lo que pide «Registrar pago» (`PaymentForm`).
#[derive(Debug, Clone, Default)]
pub struct PaymentInput {
    pub amount: f64,
    pub date: String,
    /// El nombre de la forma de pago tal como se guarda (`methodLabel` o el nombre de la plantilla).
    pub method: String,
    pub note: String,
    /// Fuera de la moneda principal: la tasa del día, la moneda principal y su fuente.
    pub rate: Option<(f64, String, String)>,
    pub receipt: bool,
}

/// `receiptFor` de `payments.jsx:29`: el recibo de un pago, enlazado a su factura.
pub fn receipt_for(doc: &DocRecord, pay: &DocPaymentRecord, balance_after: f64) -> DocRecord {
    let mut extra = serde_json::Map::new();
    for key in ["from", "style"] {
        if let Some(v) = doc.extra.get(key) {
            extra.insert(key.into(), v.clone());
        }
    }
    extra.insert("sections".into(), Value::Array(Vec::new()));
    extra.insert("signature".into(), Value::Bool(doc.extra.get("signature") != Some(&Value::Bool(false))));
    let equiv = doc.equiv.clone().map(|mut e| {
        if !e.extra.get("date").and_then(Value::as_str).is_some_and(|x| !x.is_empty()) {
            e.extra.insert("date".into(), Value::String(doc.issue_date.clone()));
        }
        e
    });
    DocRecord {
        id: gen_crm_id("doc"),
        doc_type: "receipt".into(),
        status: "issued".into(),
        issue_date: pay.date.clone(),
        currency: doc.currency.clone(),
        equiv,
        customer_id: doc.customer_id.clone(),
        customer: doc.customer.clone(),
        items: vec![DocLineItem {
            id: gen_crm_id("itm"),
            name: format!("Pago de la factura {}", doc.number).trim().to_string(),
            description: pay.note.clone(),
            qty: 1.0,
            price: pay.amount,
            ..Default::default()
        }],
        invoice_id: doc.id.clone(),
        invoice_number: doc.number.clone(),
        payment_id: pay.id.clone(),
        method: pay.method.clone(),
        balance_after: Some(balance_after),
        notes: "Gracias por tu pago.".into(),
        extra,
        ..Default::default()
    }
}

/// `issued` de `series.js:24`: emitido (ni borrador ni anulado) y ya numerado.
pub fn doc_issued(d: &DocRecord) -> bool {
    d.status != "draft" && d.status != "void" && !d.number.is_empty()
}

/// Moneda principal de las cuentas (`state.settings.currency` de la web; el escritorio cuenta en USD).
pub const BASE_CURRENCY: &str = "USD";

/// `counts` de `negocio-core.js:447`: cuenta para lo facturado (ni recibos, ni borradores, ni anuladas).
pub fn doc_counts(d: &DocRecord) -> bool {
    d.doc_type != "receipt" && d.status != "draft" && d.status != "void"
}

fn doc_currency(d: &DocRecord) -> &str {
    if d.currency.is_empty() { BASE_CURRENCY } else { d.currency.as_str() }
}

/// `inBase` de `negocio-core.js:424`: el importe en la moneda principal (con la equivalencia `equiv`
/// del documento si está en otra), o `None` si no se puede pasar.
pub fn in_base(d: &DocRecord, amount: f64) -> Option<f64> {
    let code = doc_currency(d);
    if code == BASE_CURRENCY {
        return Some(amount);
    }
    match &d.equiv {
        Some(e) if e.currency == BASE_CURRENCY => convert(amount, code, BASE_CURRENCY, e.rate),
        _ => None,
    }
}

/// `paymentBase` (`paymentIn` de `negocio-core.js:436`): cada pago a la tasa del día en que entró; los
/// de antes, sin tasa propia, con la equivalencia de la factura.
pub fn payment_base(d: &DocRecord, p: &DocPaymentRecord) -> Option<f64> {
    let code = doc_currency(d);
    if code == BASE_CURRENCY {
        return Some(p.amount);
    }
    if p.rate > 0.0 && p.rate_base == BASE_CURRENCY {
        return convert(p.amount, code, BASE_CURRENCY, p.rate);
    }
    match &d.equiv {
        Some(e) if e.currency == BASE_CURRENCY => convert(p.amount, code, BASE_CURRENCY, e.rate),
        _ => None,
    }
}

/// `sumBase` de `domain.js:50`: la suma en la moneda principal y cuántos no se pudieron pasar.
pub fn sum_base<'a>(pairs: impl IntoIterator<Item = (&'a DocRecord, f64)>) -> (f64, usize) {
    let (mut sum, mut skipped) = (0.0, 0usize);
    for (d, x) in pairs {
        match in_base(d, x) {
            Some(v) => sum += v,
            None => skipped += 1,
        }
    }
    (round2(sum), skipped)
}

/// `collected(r)` de `domain.js:65`: lo cobrado de las facturas que cuentan, con fecha de pago en el
/// tramo `[from, to]` (ISO), en la moneda principal.
pub fn collected_between(docs: &[DocRecord], from: &str, to: &str) -> f64 {
    let mut sum = 0.0;
    for d in docs.iter().filter(|d| d.doc_type == "invoice" && doc_counts(d)) {
        for p in &d.payments {
            if p.date.as_str() >= from && p.date.as_str() <= to {
                sum += payment_base(d, p).unwrap_or(0.0);
            }
        }
    }
    round2(sum)
}

/// `localeCompare(…, 'es', { numeric: true })` del `DataGrid`: sin distinguir mayúsculas ni acentos en
/// la primera pasada, los números por su valor («F-9» antes que «F-10») y la ñ después de la n.
pub fn locale_cmp_es(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn base(ch: char) -> char {
        match ch {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_lowercase().next().unwrap_or(c),
        }
    }
    // Clave primaria: trozos de texto (sin acentos ni mayúsculas, la ñ tras la n) y de cifras.
    fn key(s: &str) -> Vec<(u8, String)> {
        let mut out: Vec<(u8, String)> = Vec::new();
        for ch in s.chars() {
            let digit = ch.is_ascii_digit();
            let piece = if digit {
                ch.to_string()
            } else if ch == 'ñ' || ch == 'Ñ' {
                "n\u{10FFFF}".to_string()
            } else {
                base(ch).to_string()
            };
            match out.last_mut() {
                Some((kind, text)) if (*kind == 1) == digit => text.push_str(&piece),
                _ => out.push((u8::from(digit), piece)),
            }
        }
        out
    }
    let (ka, kb) = (key(a), key(b));
    for (x, y) in ka.iter().zip(kb.iter()) {
        let ord = match (x.0, y.0) {
            (1, 1) => {
                let (tx, ty) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
                tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty))
            }
            // Las cifras van antes que las letras.
            (1, _) => Ordering::Less,
            (_, 1) => Ordering::Greater,
            _ => x.1.cmp(&y.1),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ka.len().cmp(&kb.len()).then_with(|| {
        // Empate: los acentos y luego las minúsculas antes que las mayúsculas, como ICU.
        let strip = |s: &str| s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<String>();
        strip(a).cmp(&strip(b)).then_with(|| b.cmp(a))
    })
}

/// Lo que devuelve `customerStats` de `src/ui/negocio/domain.js:113`, ya contado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomerStats {
    /// Todos sus documentos (`s.docs.length`).
    pub docs: usize,
    /// Sus facturas, borradores incluidos (`s.docs.filter(type === 'invoice').length`).
    pub invoices: usize,
    pub billed: f64,
    pub collected: f64,
    pub due: f64,
    /// Facturas abiertas que ya vencieron (`s.overdue`).
    pub overdue: usize,
    pub projects: usize,
    /// Proyectos en curso (`status === 'active'`).
    pub active_projects: usize,
}

/// `customerStats(id)`: facturado, cobrado (cada pago a su tasa) y por cobrar en la moneda principal,
/// con las facturas que cuentan (`counts`) y el estado del día `today`.
pub fn customer_stats(id: &str, docs: &[DocRecord], projects: &[Project], today: &str) -> CustomerStats {
    let mine: Vec<&DocRecord> = docs.iter().filter(|d| d.customer_id == id).collect();
    let inv: Vec<(&DocRecord, DocTotals)> =
        mine.iter().filter(|d| d.doc_type == "invoice" && doc_counts(d)).map(|d| (*d, d.totals())).collect();
    let billed = round2(inv.iter().filter_map(|(d, t)| in_base(d, t.total)).sum());
    let collected = round2(inv.iter().flat_map(|(d, _)| d.payments.iter().filter_map(|p| payment_base(d, p))).sum());
    let open: Vec<&(&DocRecord, DocTotals)> = inv.iter().filter(|(_, t)| t.due > 0.004).collect();
    let due = round2(open.iter().filter_map(|(d, t)| in_base(d, t.due)).sum());
    let overdue = open.iter().filter(|(d, _)| doc_status(&d.to_doc_input(), today, None) == "overdue").count();
    let mine_prj: Vec<&Project> = projects.iter().filter(|p| p.customer_id == id).collect();
    CustomerStats {
        docs: mine.len(),
        invoices: mine.iter().filter(|d| d.doc_type == "invoice").count(),
        billed,
        collected,
        due,
        overdue,
        projects: mine_prj.len(),
        active_projects: mine_prj.iter().filter(|p| p.status == "active").count(),
    }
}

/// `String(n)` de JavaScript para un importe: «1450», «1450.5», «0».
pub fn js_number(n: f64) -> String {
    if n == 0.0 { "0".into() } else { format!("{n}") }
}

/// `downloadCsv` de `src/ui/kit/csv.js`: celdas separadas por «;», filas con CRLF y la marca UTF-8
/// delante, para que Excel en español separe bien las columnas y respete los acentos.
pub fn csv_text(rows: &[Vec<String>]) -> String {
    let cell = |v: &String| {
        if v.contains(['"', ';', '\n', '\r']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.clone() }
    };
    let body: Vec<String> = rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(";")).collect();
    format!("\u{feff}{}", body.join("\r\n"))
}

/// Una campaña de Marketing (`newCampaign` de `negocio-contenido.js`): marca, estado, fechas,
fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// Métricas de rendimiento de una campaña (exportable de Meta Ads u otra red).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CampaignMetrics {
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub impressions: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub reach: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub results: f64,
    #[serde(rename = "resultIndicator", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub result_indicator: String,
    #[serde(rename = "costPerResult", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cost_per_result: f64,
    #[serde(rename = "linkClicks", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub link_clicks: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub clicks: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cpc: f64,
    #[serde(rename = "costPerLpv", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cost_per_lpv: f64,
    #[serde(rename = "landingPageViews", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub landing_page_views: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub purchases: f64,
}

impl CampaignMetrics {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Desglose mensual de una campaña (cuando dura varios meses o viene del exportable).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CampaignMonthRow {
    #[serde(default, deserialize_with = "de_str")]
    pub month: String,
    #[serde(default, deserialize_with = "de_num")]
    pub spent: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub results: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub impressions: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub reach: f64,
    #[serde(rename = "linkClicks", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub link_clicks: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub clicks: f64,
    #[serde(rename = "costPerResult", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cost_per_result: f64,
}

/// Una campaña de marketing (`crm_campaigns`): marca, estado, fechas, plataforma, tipo, objetivo,
/// presupuesto y lo gastado, métricas de Meta/anuncios, plan de contenido y color. Lo que no se
/// conoce se guarda tal cual.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Campaign {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(rename = "brandId", default, deserialize_with = "de_str")]
    pub brand_id: String,
    /// `planned` | `active` | `paused` | `done`.
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    /// Plataforma donde corre (`campaigns::PLATFORMS`: `meta`, `google`, `tiktok`, `linkedin`, `organic`, `other`).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub platform: String,
    /// Tipo de campaña (`campaigns::CAMPAIGN_KINDS`: `paid`, `organic`, `mixed`, `launch`, `evergreen`, `testing`).
    #[serde(rename = "campaignType", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub campaign_type: String,
    #[serde(default, deserialize_with = "de_str")]
    pub start: String,
    #[serde(default, deserialize_with = "de_str")]
    pub end: String,
    /// Lo que se quiere conseguir, con sus palabras.
    #[serde(default, deserialize_with = "de_str")]
    pub goal: String,
    /// Qué tipo de resultado busca (`campaigns::OBJECTIVES`, los mismos objetivos de Meta).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub objective: String,
    /// La página a la que llevan sus publicaciones y sus anuncios.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// Los anuncios de pago que lleva dentro.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ads: Vec<CampaignAd>,
    #[serde(default, deserialize_with = "de_num")]
    pub budget: f64,
    /// `daily` (Diario) | `lifetime` (Toda la campaña).
    #[serde(rename = "budgetType", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub budget_type: String,
    /// Todo lo gastado, con lo de los anuncios dentro (`campaigns::put_ad` lo lleva al día).
    #[serde(default, deserialize_with = "de_num")]
    pub spent: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    #[serde(rename = "leadsTarget", default, deserialize_with = "de_num")]
    pub leads_target: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub color: String,
    /// Su icono o imagen (`""`, `i:<icono>` o `img:data:…`), como los espacios y las marcas.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Estado de entrega en la plataforma (`active`, `inactive`, `paused`, `completed`).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub delivery: String,
    /// Periodo del último informe importado (`AAAA-MM-DD`).
    #[serde(rename = "reportStart", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub report_start: String,
    #[serde(rename = "reportEnd", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub report_end: String,
    /// Configuración de atribución de Meta Ads (p. ej. «7 días después del clic…»).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub attribution: String,
    /// Métricas agregadas de rendimiento de la campaña (Meta Ads / exportables / MCP).
    #[serde(default, skip_serializing_if = "CampaignMetrics::is_empty")]
    pub meta: CampaignMetrics,
    /// Desglose mensual opcional (para campañas de varios meses).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly: Vec<CampaignMonthRow>,
    /// El plan de contenido: cuántas por semana, en qué redes y el reparto por formato y embudo.
    #[serde(default, skip_serializing_if = "CampaignPlan::is_empty")]
    pub plan: CampaignPlan,
    #[serde(default, deserialize_with = "de_str")]
    pub notes: String,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un anuncio de una campaña: en qué red, qué publicación promociona (si sale de una), a dónde
/// lleva, lo que cuesta y todas las métricas del informe de Meta Ads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CampaignAd {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    /// La publicación que promociona; vacío si el anuncio va por su cuenta.
    #[serde(rename = "postId", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub post_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub channel: String,
    /// `draft` | `active` | `paused` | `done`.
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    /// Su enlace, si no es el de la campaña.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, deserialize_with = "de_num")]
    pub budget: f64,
    #[serde(rename = "budgetType", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub budget_type: String,
    #[serde(default, deserialize_with = "de_num")]
    pub spent: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub impressions: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub reach: f64,
    #[serde(rename = "linkClicks", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub link_clicks: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub clicks: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub leads: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub results: f64,
    #[serde(rename = "resultIndicator", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub result_indicator: String,
    #[serde(rename = "costPerResult", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cost_per_result: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cpc: f64,
    #[serde(rename = "costPerLpv", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub cost_per_lpv: f64,
    #[serde(rename = "landingPageViews", default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub landing_page_views: f64,
    #[serde(default, deserialize_with = "de_num", skip_serializing_if = "is_zero_f64")]
    pub purchases: f64,
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub attribution: String,
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// El plan de contenido de una campaña: el ritmo, las redes y cuántas piezas de cada formato y de
/// cada papel en el embudo se quieren en toda la campaña.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CampaignPlan {
    #[serde(rename = "perWeek", default)]
    pub per_week: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<String>,
    /// Formato (`reel`, `carrusel`…) → cuántas.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub formats: std::collections::BTreeMap<String, u32>,
    /// Papel en el embudo (`tof`, `mof`, `bof`, `com`) → cuántas.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub roles: std::collections::BTreeMap<String, u32>,
    /// El mensaje clave que repiten todas las piezas.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

impl CampaignPlan {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Una publicación (`newPost`): marca, fecha y hora, formato, categoría, papel en el embudo,
/// etapa, color de portada, guion visual, los copys de Instagram y Facebook, hashtags, campaña,
/// pilar, enlace y sus resultados (`metrics`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    #[serde(rename = "brandId", default, deserialize_with = "de_str")]
    pub brand_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    #[serde(default, deserialize_with = "de_str")]
    pub date: String,
    #[serde(default, deserialize_with = "de_str")]
    pub time: String,
    #[serde(default, deserialize_with = "de_str")]
    pub format: String,
    #[serde(default, deserialize_with = "de_str")]
    pub category: String,
    #[serde(default, deserialize_with = "de_str")]
    pub role: String,
    #[serde(default, deserialize_with = "de_str")]
    pub status: String,
    #[serde(default, deserialize_with = "de_str")]
    pub assignee: String,
    #[serde(default, deserialize_with = "de_str")]
    pub color: String,
    #[serde(rename = "assetUrl", default, deserialize_with = "de_str")]
    pub asset_url: String,
    #[serde(rename = "visualScript", default, deserialize_with = "de_str")]
    pub visual_script: String,
    #[serde(rename = "copyIg", default, deserialize_with = "de_str")]
    pub copy_ig: String,
    #[serde(rename = "copyFb", default, deserialize_with = "de_str")]
    pub copy_fb: String,
    #[serde(default, deserialize_with = "de_str")]
    pub hashtags: String,
    #[serde(default, deserialize_with = "de_str")]
    pub notes: String,
    #[serde(rename = "campaignId", default, deserialize_with = "de_str")]
    pub campaign_id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub pillar: String,
    #[serde(default, deserialize_with = "de_str")]
    pub url: String,
    /// `{ reach, likes, comments, saves, shares, clicks, follows }`.
    #[serde(default)]
    pub metrics: serde_json::Map<String, Value>,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl Post {
    /// `Number(p.metrics?.[k]) || 0`.
    pub fn metric(&self, key: &str) -> f64 {
        match self.metrics.get(key) {
            Some(Value::Number(n)) => n.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0),
            Some(Value::String(s)) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0),
            _ => 0.0,
        }
    }

    /// `production.headline` (el titular de la pieza en la vista previa).
    pub fn headline(&self) -> &str {
        self.extra.get("production").and_then(|p| p.get("headline")).and_then(Value::as_str).unwrap_or("")
    }

    /// Los archivos adjuntos (`data.media`, lista de `FileRef` en Storage).
    pub fn media_refs(&self) -> Vec<crate::storage::FileRef> {
        self.extra
            .get("media")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(crate::storage::FileRef::from_value).collect())
            .unwrap_or_default()
    }

    /// La dirección `storage://…` (o URL) de la portada de la pieza: `assetUrl` o la primera
    /// imagen en `media`.
    pub fn cover_uri(&self) -> Option<String> {
        if !self.asset_url.trim().is_empty() {
            return Some(self.asset_url.clone());
        }
        self.media_refs().into_iter().find(|f| f.is_image()).map(|f| f.uri())
    }

    /// Veredicto del cliente desde el portal unificado (`approved` | `changes` | `rejected`).
    pub fn client_verdict(&self) -> Option<&str> {
        self.extra
            .get("clientVerdict")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Nota que dejó el cliente al revisar la pieza en su portal.
    pub fn client_note(&self) -> Option<&str> {
        self.extra
            .get("clientNote")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Id de la fila enlazada en `portal_content` cuando la marca tiene portal.
    pub fn portal_content_id(&self) -> Option<&str> {
        self.extra
            .get("portalContentId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

/// Los colores de una marca.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrandColors {
    #[serde(default, deserialize_with = "de_str")]
    pub primary: String,
    #[serde(default, deserialize_with = "de_str")]
    pub secondary: String,
    #[serde(default, deserialize_with = "de_str")]
    pub accent: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Una imagen o captura de una marca (por dirección o subida).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrandAsset {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    #[serde(default, deserialize_with = "de_str")]
    pub url: String,
    #[serde(rename = "darkUrl", default, deserialize_with = "de_str")]
    pub dark_url: String,
    #[serde(default, deserialize_with = "de_str")]
    pub note: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Un logo en SVG (su código).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrandSvg {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    #[serde(default, deserialize_with = "de_str")]
    pub code: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Una marca del estudio: identidad (colores, tono, tipografía, logo), estrategia (público,
/// pilares, cadencia, llamada a la acción, enlace, hashtags) y sus recursos.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Brand {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub handle: String,
    #[serde(default, deserialize_with = "de_str")]
    pub industry: String,
    #[serde(default, deserialize_with = "de_str")]
    pub tone: String,
    #[serde(default, deserialize_with = "de_str")]
    pub fonts: String,
    #[serde(default)]
    pub colors: BrandColors,
    #[serde(default, deserialize_with = "de_str")]
    pub guidelines: String,
    #[serde(default, deserialize_with = "de_str")]
    pub audience: String,
    #[serde(default, deserialize_with = "de_str")]
    pub pillars: String,
    #[serde(default, deserialize_with = "de_str")]
    pub hashtags: String,
    #[serde(rename = "hashtagSets", default, deserialize_with = "de_str")]
    pub hashtag_sets: String,
    #[serde(default, deserialize_with = "de_num")]
    pub cadence: f64,
    #[serde(default, deserialize_with = "de_num")]
    pub followers: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub cta: String,
    #[serde(default, deserialize_with = "de_str")]
    pub link: String,
    #[serde(default, deserialize_with = "de_str")]
    pub logo: String,
    /// Su marca para reconocerla de un vistazo (como la de los espacios): `""`, `i:<icono>` o
    /// `img:data:image/png;base64,…`.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default)]
    pub assets: Vec<BrandAsset>,
    #[serde(default)]
    pub svgs: Vec<BrandSvg>,
    #[serde(default, deserialize_with = "de_num")]
    pub order: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Page {
    #[serde(default, deserialize_with = "de_str")]
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub title: String,
    /// `customerId` / `projectId` de la web: la ficha a la que pertenece (`PagesPanel`).
    #[serde(rename = "customerId", default, deserialize_with = "de_str")]
    pub customer_id: String,
    #[serde(rename = "projectId", default, deserialize_with = "de_str")]
    pub project_id: String,
    /// El emoji de la página (vacío: sin icono).
    #[serde(default, deserialize_with = "de_str")]
    pub icon: String,
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// La página madre (`parentId`): las subpáginas cuelgan de ella en el árbol.
    #[serde(rename = "parentId", default, deserialize_with = "de_str")]
    pub parent_id: String,
    /// La portada: `null`, `{ color }` o `{ url }`.
    #[serde(default)]
    pub cover: Value,
    #[serde(default, deserialize_with = "de_bool")]
    pub favorite: bool,
    /// Fijada en la pantalla de Inicio con vista previa adaptable.
    #[serde(rename = "pinnedHome", default, deserialize_with = "de_bool")]
    pub pinned_home: bool,
    /// `Date.now()` al crearla: el orden del árbol.
    #[serde(default, deserialize_with = "de_num")]
    pub order: f64,
    #[serde(default, deserialize_with = "de_null_vec")]
    pub blocks: Vec<Value>,
    #[serde(rename = "createdAt", default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default, deserialize_with = "de_str")]
    pub updated_at: String,
    /// Lo que la web añada y el escritorio aún no use, para no perderlo al guardar.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomerStatement {
    pub customer: Customer,
    pub invoices: Vec<DocRecord>,
    pub total_invoiced_usd: f64,
    pub total_paid_usd: f64,
    pub total_due_usd: f64,
    pub bcv_rate: f64,
    pub total_due_ves: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentReminder {
    pub id: String,
    pub doc_id: Option<String>,
    pub customer_id: String,
    pub channel: String,
    pub amount_usd: f64,
    pub bcv_rate: f64,
    pub amount_ves: f64,
    pub message: String,
    pub sent_at: String,
}

pub fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Construye el mensaje y enlace WhatsApp 1-toque con el saldo en USD y equivalente en VES (tasa BCV).
/// `business` es el nombre de «Mi negocio»; vacío, el mensaje no nombra a nadie.
pub fn build_whatsapp_reminder(st: &CustomerStatement, business: &str) -> (String, String) {
    let first = st.customer.name.split_whitespace().next().unwrap_or("").to_string();
    let hello = if first.is_empty() { "Hola".to_string() } else { format!("Hola {first}") };
    let from = if business.trim().is_empty() { String::new() } else { format!(" con {}", business.trim()) };
    let pending: Vec<&str> = st
        .invoices
        .iter()
        .filter(|d| d.totals().due > 0.005)
        .map(|d| d.number.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    let detail = if pending.is_empty() { String::new() } else { format!("\nFacturas pendientes: {}.", pending.join(", ")) };
    let ves = if st.bcv_rate > 0.0 {
        format!(" (Bs. {:.2} a la tasa BCV de {:.2})", st.total_due_ves, st.bcv_rate)
    } else {
        String::new()
    };
    let msg = format!(
        "{hello}, te comparto tu estado de cuenta{from}.\nSaldo pendiente: USD {:.2}{ves}.{detail}\nCualquier duda, aquí estoy.",
        st.total_due_usd
    );
    let digits: String = st
        .customer
        .phone
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let encoded = encode_uri_component(&msg);
    let url = if digits.is_empty() {
        format!("https://wa.me/?text={encoded}")
    } else {
        format!("https://wa.me/{digits}?text={encoded}")
    };
    (msg, url)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    #[serde(default, deserialize_with = "de_str")]
    pub name: String,
    #[serde(default, deserialize_with = "de_str")]
    pub description: String,
    /// `Number(it.price) || 0` en la web: acepta también un precio guardado como texto.
    #[serde(default, deserialize_with = "de_num")]
    pub price: f64,
    #[serde(default, deserialize_with = "de_str")]
    pub currency: String,
    /// La foto del servicio (`ServiceForm`): una URL o `''`. Sale junto a la línea en los documentos.
    #[serde(default, deserialize_with = "de_str")]
    pub image: String,
    /// La categoría (texto libre: «Diseño», «Desarrollo»).
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// Cómo se cobra (`catalog::UNITS`): vacío es precio fijo.
    #[serde(default, deserialize_with = "de_str", skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Lleva impuesto: al ponerlo en un documento sin impuesto, se le añade el del negocio.
    #[serde(default, deserialize_with = "de_bool", skip_serializing_if = "std::ops::Not::not")]
    pub taxed: bool,
    /// Archivado: no se ofrece al facturar, pero se conserva con su historial.
    #[serde(default, deserialize_with = "de_bool", skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    /// Lo que la web guarde y aquí no se usa (`createdAt`, campos futuros) se conserva al guardar.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PayTemplate {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub method: String,
    /// Nota libre del formulario del escritorio (la web no la usa).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub details: String,
    /// Los datos de la forma de cobro (`[{ label, value }]` de `PayForm`): banco, titular, cuenta…
    #[serde(default, deserialize_with = "de_null_vec")]
    pub fields: Vec<Value>,
    /// El enlace de pago (`safeLink`), o vacío.
    #[serde(default, deserialize_with = "de_str")]
    pub link: String,
    #[serde(rename = "isDefault", default)]
    pub is_default: bool,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    /// Lo que la web guarde y aquí no se usa se conserva al guardar.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonthlyPoint {
    pub key: String,   // "YYYY-MM"
    pub label: String, // "ene", "feb", ...
    pub collected: f64,
    pub billed: f64,
    pub spent: f64,
}

#[derive(Debug, Clone, Default)]
pub struct AgingSummary {
    pub current: f64,
    pub days_1_30: f64,
    pub days_31_60: f64,
    pub days_60_plus: f64,
}

/// Un widget puesto en un tablero (Inicio, Marketing o Portal).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeWidgetSlot {
    pub id: String,
    /// El ancho: "xs" | "s" | "m" | "l" | "xl".
    pub size: String,
    /// Las filas que ocupa (2 o 3). Una es lo normal: es 0 y no se guarda.
    #[serde(default, skip_serializing_if = "one_row")]
    pub rows: u8,
}

fn one_row(rows: &u8) -> bool {
    *rows <= 1
}

impl HomeWidgetSlot {
    /// `size` admite las filas detrás: `"s2"` es un S de dos filas.
    pub fn new(id: &str, size: &str) -> Self {
        let width = size.trim_end_matches(|c: char| c.is_ascii_digit());
        Self { id: id.to_string(), size: width.to_string(), rows: 0 }.with_rows(size[width.len()..].parse().unwrap_or(1))
    }

    pub fn with_rows(mut self, rows: u64) -> Self {
        self.rows = if rows > 1 { rows.min(3) as u8 } else { 0 };
        self
    }

    pub fn rows(&self) -> u16 {
        self.rows.clamp(1, 3) as u16
    }
}

/// Disposición oficial por defecto de `Inicio` (`src/ui/negocio/home/widgets.jsx:DEFAULT_LAYOUT`).
pub fn default_home_layout() -> Vec<HomeWidgetSlot> {
    vec![
        HomeWidgetSlot::new("kpis", "xl"),
        HomeWidgetSlot::new("cashflow", "l"),
        HomeWidgetSlot::new("shortcuts", "s"),
        HomeWidgetSlot::new("tasks", "s"),
        HomeWidgetSlot::new("receivable", "s"),
        HomeWidgetSlot::new("followups", "s"),
        HomeWidgetSlot::new("categories", "s"),
        HomeWidgetSlot::new("activity", "s"),
    ]
}

/// Accesos directos por defecto (`src/ui/negocio/home/widgets.jsx:DEFAULT_SHORTCUTS`).
pub fn default_home_shortcuts() -> Vec<String> {
    vec![
        "factura".into(),
        "horas".into(),
        "tarea".into(),
        "gasto".into(),
        "lead".into(),
        "pagina".into(),
    ]
}

/// Todos los widgets de Inicio, Marketing y Portal admiten los 5 tamaños (`XS` a `XL`, Regla 4).
pub const ALL_WIDGET_SIZES: &[&str] = &["xs", "s", "m", "l", "xl"];

/// Tamaños que admite cada widget y el de siempre (`widgets.jsx:WIDGETS`).
pub const HOME_WIDGET_SIZES: &[(&str, &[&str], &str)] = &[
    ("kpis", ALL_WIDGET_SIZES, "xl"),
    ("cashflow", ALL_WIDGET_SIZES, "l"),
    ("categories", ALL_WIDGET_SIZES, "s"),
    ("shortcuts", ALL_WIDGET_SIZES, "s"),
    ("tasks", ALL_WIDGET_SIZES, "s"),
    ("timer", ALL_WIDGET_SIZES, "s"),
    ("week", ALL_WIDGET_SIZES, "m"),
    ("followups", ALL_WIDGET_SIZES, "s"),
    ("receivable", ALL_WIDGET_SIZES, "s"),
    ("monthend", ALL_WIDGET_SIZES, "s"),
    ("pipeline", ALL_WIDGET_SIZES, "m"),
    ("projects", ALL_WIDGET_SIZES, "m"),
    ("upcoming", ALL_WIDGET_SIZES, "m"),
    ("docs", ALL_WIDGET_SIZES, "m"),
    ("notes", ALL_WIDGET_SIZES, "s"),
    ("activity", ALL_WIDGET_SIZES, "s"),
    ("chat", ALL_WIDGET_SIZES, "s"),
    ("mk_week", ALL_WIDGET_SIZES, "m"),
    ("campaigns", ALL_WIDGET_SIZES, "s"),
    ("portal", ALL_WIDGET_SIZES, "s"),
    ("claude", ALL_WIDGET_SIZES, "s"),
    ("spaces", ALL_WIDGET_SIZES, "m"),
    ("backup", ALL_WIDGET_SIZES, "s"),
    ("pinned_pages", ALL_WIDGET_SIZES, "m"),
    ("health", ALL_WIDGET_SIZES, "s"),
];

/// `readLayout`: quita widgets que no existen y corrige tamaños que no admiten; vacía, la de siempre.
pub fn read_home_layout(saved: &[serde_json::Value]) -> Vec<HomeWidgetSlot> {
    if saved.is_empty() {
        return default_home_layout();
    }
    saved
        .iter()
        .filter_map(|w| {
            let id = w.get("id")?.as_str()?;
            let (_, sizes, default) = HOME_WIDGET_SIZES.iter().find(|(wid, _, _)| *wid == id)?;
            let size = w.get("size").and_then(|v| v.as_str()).filter(|s| sizes.contains(s)).unwrap_or(default);
            Some(HomeWidgetSlot::new(id, size).with_rows(w.get("rows").and_then(serde_json::Value::as_u64).unwrap_or(1)))
        })
        .collect()
}

#[derive(Debug, Clone, Default)]
pub struct DashboardSnapshot {
    pub customers: Vec<Customer>,
    pub leads: Vec<Lead>,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub time_entries: Vec<TimeEntry>,
    pub expenses: Vec<Expense>,
    pub vendors: Vec<Vendor>,
    pub categories: Vec<Category>,
    pub docs: Vec<DocRecord>,
    pub catalog: Vec<CatalogItem>,
    pub pay_templates: Vec<PayTemplate>,
    pub campaigns: Vec<Campaign>,
    pub posts: Vec<Post>,
    pub brands: Vec<Brand>,
    pub pages: Vec<Page>,
    pub monthly_12m: Vec<MonthlyPoint>,
    pub aging: AgingSummary,
    pub docs_count: usize,
    pub collected_total: f64,
    pub invoiced_total: f64,
    pub receivable_total: f64,
    pub overdue_count: usize,
    pub pipeline_value: f64,
    pub unbilled_hours: f64,
    pub unbilled_amount: f64,
    pub total_expenses: f64,
}

impl LocalDb {
    pub fn list_customers(&self) -> Result<Vec<Customer>> {
        parse_rows(self.list_crm_rows("crm_customers")?)
    }

    pub fn save_customer(&self, mut c: Customer) -> Result<Customer> {
        if c.id.is_empty() {
            c.id = gen_crm_id("cus");
        }
        if c.currency.is_empty() {
            c.currency = "USD".into();
        }
        c.updated_at = now_iso();
        if c.created_at.is_empty() {
            // El servidor de la web pone `createdAt` al crear; aquí se pone al guardar por primera vez.
            c.created_at = c.updated_at.clone();
        }
        self.upsert_crm_local("crm_customers", &c.id, &serde_json::to_value(&c)?)?;
        Ok(c)
    }

    pub fn list_leads(&self) -> Result<Vec<Lead>> {
        parse_rows(self.list_crm_rows("crm_leads")?)
    }

    pub fn save_lead(&self, mut l: Lead) -> Result<Lead> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_leads", &l.id) && l.brand_id.is_empty() {
            self.stamp_new_space(&mut l);
        }
        if l.id.is_empty() {
            l.id = gen_crm_id("led");
        }
        if l.stage.is_empty() {
            l.stage = "new".into();
        }
        if l.currency.is_empty() {
            l.currency = "USD".into();
        }
        l.updated_at = now_iso();
        self.upsert_crm_local("crm_leads", &l.id, &serde_json::to_value(&l)?)?;
        Ok(l)
    }

    /// `leadToCustomer` de `domain.js`: lo pasa a cliente o lo enlaza con el que ya tiene ese
    /// correo. No cambia la etapa. Devuelve `(cliente, ¿nuevo?)`.
    pub fn lead_to_customer(&self, lead_id: &str) -> Result<Option<(Customer, bool)>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        let customers = self.list_customers()?;
        let mail = lead.email.trim().to_lowercase();
        let existing = lead
            .converted_customer_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .and_then(|id| customers.iter().find(|c| c.id == id))
            .or_else(|| (!mail.is_empty()).then(|| customers.iter().find(|c| c.email.trim().to_lowercase() == mail)).flatten())
            .cloned();
        if let Some(c) = existing {
            if lead.converted_customer_id.as_deref() != Some(c.id.as_str()) {
                lead.converted_customer_id = Some(c.id.clone());
                lead.log_activity("note", format!("Enlazado con el cliente {}", c.name));
                self.save_lead(lead)?;
            }
            return Ok(Some((c, false)));
        }
        let created = if lead.created_on.is_empty() { today_iso() } else { lead.created_on.clone() };
        let src = lead_source_key(&lead.source).map(lead_source_label).unwrap_or_else(|| "otra vía".into());
        let mut notes = format!("Llegó como lead por {src} el {}.", date_text_es(&created));
        if !lead.notes.trim().is_empty() {
            notes.push_str("\n\n");
            notes.push_str(&lead.notes);
        }
        let name = {
            let n = lead.name.trim();
            if !n.is_empty() {
                n.to_string()
            } else if !lead.company.trim().is_empty() {
                lead.company.trim().to_string()
            } else {
                "Cliente".into()
            }
        };
        let customer = self.save_customer(Customer {
            id: gen_crm_id("cus"),
            name,
            company: lead.company.clone(),
            email: lead.email.clone(),
            phone: lead.phone.clone(),
            website: lead.website.clone(),
            currency: if lead.currency.is_empty() { "USD".into() } else { lead.currency.clone() },
            notes,
            lead_id: lead.id.clone(),
            ..Default::default()
        })?;
        lead.converted_customer_id = Some(customer.id.clone());
        lead.log_activity("note", format!("Ahora es cliente: {}", customer.name));
        self.save_lead(lead)?;
        Ok(Some((customer, true)))
    }

    /// `setLeadStage` sin motivo (para cualquier etapa salvo «Perdido»).
    pub fn set_lead_stage(&self, lead_id: &str, stage: &str) -> Result<Option<Lead>> {
        self.set_lead_stage_with_reason(lead_id, stage, "")
    }

    /// `setLeadStage(l, stage, reason)`: perder necesita el motivo.
    pub fn set_lead_stage_with_reason(&self, lead_id: &str, stage: &str, reason: &str) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        if !lead.apply_stage(stage, reason) {
            return Ok(Some(lead));
        }
        Ok(Some(self.save_lead(lead)?))
    }

    /// Cambia un lead y lo guarda (la ficha se guarda sola en cada cambio, como `save(patch)`).
    pub fn update_lead(&self, lead_id: &str, f: impl FnOnce(&mut Lead)) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        f(&mut lead);
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn set_lead_followup(
        &self,
        lead_id: &str,
        next_at: Option<String>,
        next_note: Option<String>,
    ) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        lead.next_at = next_at;
        if let Some(n) = next_note {
            lead.next_note = n;
        }
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn set_lead_source(&self, lead_id: &str, source: &str) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        lead.source = source.to_string();
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn list_catalog(&self) -> Result<Vec<CatalogItem>> {
        parse_rows(self.list_crm_rows("crm_catalog")?)
    }

    pub fn save_catalog_item(&self, mut item: CatalogItem) -> Result<CatalogItem> {
        if item.id.is_empty() {
            item.id = gen_crm_id("cat");
        }
        if item.currency.is_empty() {
            item.currency = "USD".into();
        }
        item.updated_at = now_iso();
        self.upsert_crm_local("crm_catalog", &item.id, &serde_json::to_value(&item)?)?;
        Ok(item)
    }

    pub fn list_pay_templates(&self) -> Result<Vec<PayTemplate>> {
        parse_rows(self.list_crm_rows("crm_paytemplates")?)
    }

    pub fn save_pay_template(&self, mut tpl: PayTemplate) -> Result<PayTemplate> {
        if tpl.id.is_empty() {
            tpl.id = gen_crm_id("payt");
        }
        tpl.updated_at = now_iso();
        self.upsert_crm_local("crm_paytemplates", &tpl.id, &serde_json::to_value(&tpl)?)?;
        Ok(tpl)
    }

    /// `setTaskStatus`: al final de su columna nueva, con `doneAt` si se terminó.
    pub fn set_task_status(&self, task_id: &str, status: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.iter().find(|t| t.id == task_id).cloned() else {
            return Ok(None);
        };
        crate::work::set_task_status(&mut task, status, &tasks);
        Ok(Some(self.save_task(task)?))
    }

    pub fn add_doc_line_item(&self, doc_id: &str, item: DocLineItem) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.items.push(item);
        Ok(Some(self.save_doc(doc)?))
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut list: Vec<Project> = parse_rows(self.list_crm_rows("crm_projects")?)?;
        for p in &mut list {
            // Los proyectos que guardó el escritorio antes tenían la tarifa en `hourlyRate`.
            if let Some(old) = p.extra.remove("hourlyRate")
                && p.rate == 0.0
            {
                p.rate = old.as_f64().unwrap_or(0.0);
            }
        }
        Ok(list)
    }

    pub fn save_project(&self, mut p: Project) -> Result<Project> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_projects", &p.id) {
            self.stamp_new_space(&mut p);
        }
        if p.id.is_empty() {
            p.id = gen_crm_id("prj");
        }
        if p.status.is_empty() {
            p.status = "pending".into();
        }
        let now = now_iso();
        if p.created_at.is_empty() {
            p.created_at = now.clone();
        }
        p.updated_at = now;
        self.upsert_crm_local("crm_projects", &p.id, &serde_json::to_value(&p)?)?;
        Ok(p)
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>> {
        parse_rows(self.list_crm_rows("crm_tasks")?)
    }

    pub fn save_task(&self, mut t: Task) -> Result<Task> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_tasks", &t.id) {
            let pid = t.project_id.clone();
            self.stamp_project_space(&mut t, &pid);
            self.stamp_new_space(&mut t);
        }
        if t.id.is_empty() {
            t.id = gen_crm_id("tsk");
        }
        if t.status.is_empty() {
            t.status = "todo".into();
        }
        let now = now_iso();
        if t.created_at.is_empty() {
            t.created_at = now.clone();
        }
        t.updated_at = now;
        self.upsert_crm_local("crm_tasks", &t.id, &serde_json::to_value(&t)?)?;
        Ok(t)
    }

    pub fn cycle_task_status(&self, task_id: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.iter().find(|t| t.id == task_id).cloned() else {
            return Ok(None);
        };
        let next = match task.status.as_str() {
            "todo" => "doing",
            "doing" => "review",
            "review" => "done",
            _ => "todo",
        };
        crate::work::set_task_status(&mut task, next, &tasks);
        Ok(Some(self.save_task(task)?))
    }

    pub fn set_task_priority(&self, task_id: &str, priority: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.priority = priority.into();
        Ok(Some(self.save_task(task)?))
    }

    pub fn set_task_due_date(&self, task_id: &str, due_date: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.due_date = due_date.into();
        Ok(Some(self.save_task(task)?))
    }

    pub fn list_time_entries(&self) -> Result<Vec<TimeEntry>> {
        let mut list: Vec<TimeEntry> = parse_rows(self.list_crm_rows("crm_time_entries")?)?;
        for e in &mut list {
            // Las horas que guardó el escritorio antes tenían `description` y `billedDocId`.
            if let Some(Value::String(old)) = e.extra.remove("description")
                && e.note.is_empty()
            {
                e.note = old;
            }
            if let Some(Value::String(old)) = e.extra.remove("billedDocId")
                && e.invoice_id.is_empty()
            {
                e.invoice_id = old;
            }
        }
        Ok(list)
    }

    pub fn save_time_entry(&self, mut e: TimeEntry) -> Result<TimeEntry> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_time_entries", &e.id) {
            let pid = e.project_id.clone();
            self.stamp_project_space(&mut e, &pid);
            self.stamp_new_space(&mut e);
        }
        if e.id.is_empty() {
            e.id = gen_crm_id("tim");
        }
        if e.date.is_empty() {
            e.date = today_iso();
        }
        let now = now_iso();
        if e.created_at.is_empty() {
            e.created_at = now.clone();
        }
        e.updated_at = now;
        self.upsert_crm_local("crm_time_entries", &e.id, &serde_json::to_value(&e)?)?;
        Ok(e)
    }

    pub fn list_expenses(&self) -> Result<Vec<Expense>> {
        let mut list: Vec<Expense> = parse_rows(self.list_crm_rows("crm_expenses")?)?;
        // Los gastos que apuntó el escritorio antes guardaban el concepto en `concept`.
        for x in &mut list {
            if x.title.is_empty()
                && let Some(c) = x.extra.get("concept").and_then(Value::as_str)
            {
                x.title = c.to_string();
            }
        }
        Ok(list)
    }

    pub fn save_expense(&self, mut x: Expense) -> Result<Expense> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_expenses", &x.id) {
            self.stamp_new_space(&mut x);
        }
        if x.id.is_empty() {
            x.id = gen_crm_id("exp");
        }
        if x.date.is_empty() {
            x.date = today_iso();
        }
        if x.currency.is_empty() {
            x.currency = BASE_CURRENCY.into();
        }
        x.updated_at = now_iso();
        self.upsert_crm_local("crm_expenses", &x.id, &serde_json::to_value(&x)?)?;
        Ok(x)
    }

    pub fn delete_expense(&self, id: &str) -> Result<()> {
        self.delete_crm_local("crm_expenses", id)?;
        Ok(())
    }

    pub fn list_vendors(&self) -> Result<Vec<Vendor>> {
        parse_rows(self.list_crm_rows("crm_vendors")?)
    }

    pub fn save_vendor(&self, mut v: Vendor) -> Result<Vendor> {
        if v.id.is_empty() {
            v.id = gen_crm_id("ven");
        }
        v.extra.insert("updatedAt".into(), Value::String(now_iso()));
        self.upsert_crm_local("crm_vendors", &v.id, &serde_json::to_value(&v)?)?;
        Ok(v)
    }

    pub fn list_categories(&self) -> Result<Vec<Category>> {
        parse_rows(self.list_crm_rows("crm_categories")?)
    }

    pub fn save_category(&self, mut c: Category) -> Result<Category> {
        if c.id.is_empty() {
            c.id = gen_crm_id("cat");
        }
        c.extra.insert("updatedAt".into(), Value::String(now_iso()));
        self.upsert_crm_local("crm_categories", &c.id, &serde_json::to_value(&c)?)?;
        Ok(c)
    }

    pub fn delete_category(&self, id: &str) -> Result<()> {
        self.delete_crm_local("crm_categories", id)?;
        Ok(())
    }

    /// `ensureCategories`: si no hay ninguna categoría, las de siempre (la primera vez que se abren
    /// los gastos). Devuelve cuántas creó.
    pub fn ensure_categories(&self) -> Result<usize> {
        if !self.list_categories()?.is_empty() {
            return Ok(0);
        }
        for (order, (name, color)) in crate::dinero::DEFAULT_CATEGORIES.iter().enumerate() {
            self.save_category(Category { name: (*name).into(), color: (*color).into(), order: order as f64, ..Default::default() })?;
        }
        Ok(crate::dinero::DEFAULT_CATEGORIES.len())
    }

    pub fn list_doc_events(&self) -> Result<Vec<DocEvent>> {
        let mut out: Vec<DocEvent> = parse_rows(self.list_crm_rows("crm_doc_events")?)?;
        out.sort_by(|a, b| a.at().cmp(b.at()).then_with(|| a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn doc_events_for(&self, doc_id: &str) -> Result<Vec<DocEvent>> {
        if doc_id.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.list_doc_events()?.into_iter().filter(|e| e.doc_id == doc_id).collect())
    }

    pub fn list_docs(&self) -> Result<Vec<DocRecord>> {
        let mut docs: Vec<DocRecord> = parse_rows(self.list_crm_rows("crm_docs")?)?;
        if let Ok(events) = self.list_doc_events()
            && !events.is_empty()
        {
            let mut by_doc: std::collections::HashMap<String, Vec<DocEvent>> = std::collections::HashMap::new();
            for ev in events {
                if !ev.doc_id.is_empty() {
                    by_doc.entry(ev.doc_id.clone()).or_default().push(ev);
                }
            }
            for d in &mut docs {
                if let Some(evs) = by_doc.get(&d.id) {
                    d.extra.insert("pub".into(), summarize_doc_events(evs));
                }
            }
        }
        if docs.iter().any(|d| !d.has_share())
            && let Ok(shares) = self.list_crm_rows("crm_doc_shares")
        {
            let mut by_doc: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
            for s in shares {
                let revoked = s.get("revoked_at").is_some_and(|v| !v.is_null() && v.as_str() != Some(""));
                if revoked {
                    continue;
                }
                let doc_id = s.get("doc_id").and_then(Value::as_str).unwrap_or_default();
                let token = s.get("id").and_then(Value::as_str).unwrap_or_default();
                if doc_id.is_empty() || token.is_empty() {
                    continue;
                }
                let has_pw = s.get("password_hash").and_then(Value::as_str).is_some_and(|x| !x.is_empty());
                let expires = s.get("expires_at").cloned().unwrap_or(Value::Null);
                by_doc.entry(doc_id.to_string()).or_insert_with(|| {
                    json!({ "token": token, "hasPassword": has_pw, "expiresAt": expires })
                });
            }
            for d in &mut docs {
                if !d.has_share()
                    && let Some(share) = by_doc.get(&d.id)
                {
                    d.extra.insert("share".into(), share.clone());
                }
            }
        }
        Ok(docs)
    }

    pub fn save_doc(&self, mut d: DocRecord) -> Result<DocRecord> {
        // `pub` se hidrata al leer desde `crm_doc_events`; nunca se serializa dentro de `crm_docs.data`.
        let hydrated_pub = d.extra.remove("pub");
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_docs", &d.id) {
            self.stamp_new_space(&mut d);
            // Un cliente con varios datos fiscales (Patricio): el documento lleva los del espacio.
            self.apply_billing_profile(&mut d)?;
        }
        if d.id.is_empty() {
            d.id = gen_crm_id("doc");
        }
        if d.doc_type.is_empty() {
            d.doc_type = "invoice".into();
        }
        if d.status.is_empty() {
            d.status = "draft".into();
        }
        if d.currency.is_empty() {
            d.currency = "USD".into();
        }
        if d.issue_date.is_empty() {
            d.issue_date = today_iso();
        }
        let list = self.list_docs()?;
        let before = list.iter().find(|x| x.id == d.id);
        let pub_after = hydrated_pub.or_else(|| before.and_then(|b| b.extra.get("pub").cloned()));
        self.number_doc(&mut d, &list, before)?;
        let now = now_iso();
        if let Some(b) = before.filter(|b| !b.created_at.is_empty()) {
            d.created_at = b.created_at.clone();
        } else if d.created_at.is_empty() {
            d.created_at = now.clone();
        }
        d.updated_at = now;
        self.upsert_crm_local("crm_docs", &d.id, &serde_json::to_value(&d)?)?;
        if let Some(p) = pub_after {
            d.extra.insert("pub".into(), p);
        }
        Ok(d)
    }

    /// `numberDoc` de `worker/index.js:507`: cada tipo y año lleva su serie (FAC-2026-0001); el
    /// documento conserva su número mientras no cambie de tipo y el último de cada serie queda
    /// guardado, así que borrar la última factura no libera su número.
    fn number_doc(&self, d: &mut DocRecord, list: &[DocRecord], before: Option<&DocRecord>) -> Result<()> {
        let Some(prefix) = doc_prefix(&d.doc_type) else {
            return Ok(());
        };
        if let Some(b) = before.filter(|b| !b.number.is_empty() && b.doc_type == d.doc_type) {
            d.number = b.number.clone();
            return Ok(());
        }
        // Un documento que llega ya numerado (del servidor o de otra copia) se respeta.
        if before.is_none() && !d.number.is_empty() {
            return Ok(());
        }
        let year = if is_iso_date(&d.issue_date) { d.issue_date[..4].to_string() } else { today_iso()[..4].to_string() };
        let series = format!("{prefix}-{year}");
        let key = format!("crm:seq:{series}");
        let pre = format!("{series}-");
        let mut top = self.get_meta(&key)?.and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        for other in list {
            if let Some(rest) = other.number.strip_prefix(&pre) {
                top = top.max(rest.parse::<u64>().unwrap_or(0));
            }
        }
        d.number = format!("{pre}{:04}", top + 1);
        self.set_meta(&key, &(top + 1).to_string())?;
        Ok(())
    }

    /// Registra un cobro rápido (sin tasa ni recibo) con la forma de pago dada.
    pub fn record_doc_payment(&self, doc_id: &str, amount: f64, method: &str) -> Result<Option<DocRecord>> {
        self.record_payment(doc_id, PaymentInput { amount, method: method.to_string(), ..Default::default() })
    }

    /// `onSubmit` de `PaymentForm` (`payments.jsx:81`): el pago con su tasa del día si la factura no
    /// está en la moneda principal, su recibo enlazado si se pide (`receiptFor`) y la factura fuera de
    /// borrador o anulada. Se anota también en `crm_doc_payments` para el historial de cobros.
    pub fn record_payment(&self, doc_id: &str, input: PaymentInput) -> Result<Option<DocRecord>> {
        let amount = round2(input.amount);
        if !(amount > 0.0 && amount.is_finite()) {
            return Ok(None);
        }
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        let due = doc.totals().due;
        let mut pay = DocPaymentRecord {
            id: gen_crm_id("pay"),
            amount,
            date: if input.date.is_empty() { today_iso() } else { input.date.clone() },
            method: input.method.clone(),
            note: input.note.trim().to_string(),
            ..Default::default()
        };
        if let Some((rate, base, source)) = input.rate.clone() {
            pay.rate = rate;
            pay.rate_base = base;
            pay.rate_source = source;
        }
        if input.receipt {
            let receipt = self.save_doc(receipt_for(&doc, &pay, round2((due - amount).max(0.0))))?;
            pay.receipt_id = receipt.id;
        }
        self.upsert_crm_local(
            "crm_doc_payments",
            &pay.id,
            &json!({
                "id": pay.id,
                "doc_id": doc.id,
                "amount": pay.amount,
                "date": pay.date,
                "method": pay.method,
                "note": pay.note,
            }),
        )?;
        doc.payments.push(pay);
        if doc.status == "draft" || doc.status == "void" {
            doc.status = "sent".into();
        }
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Genera o reutiliza el enlace público `/documento/#token` (tabla `crm_doc_shares`).
    pub fn ensure_doc_share_url(&self, doc_id: &str) -> Result<Option<String>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        let token = if let Some(existing) = doc.share_token.clone().filter(|t| !t.is_empty()) {
            existing
        } else {
            let fresh = format!("tok_{}", gen_crm_id("shr"));
            doc.share_token = Some(fresh.clone());
            self.upsert_crm_local(
                "crm_doc_shares",
                &fresh,
                &json!({
                    "id": fresh,
                    "doc_id": doc.id,
                    "token": fresh,
                    "created_at": now_iso(),
                }),
            )?;
            let _ = self.save_doc(doc)?;
            fresh
        };
        Ok(Some(format!("https://schwarckdev.com/documento/#{token}")))
    }

    /// Duplica un documento como borrador limpio (misma regla que `src/ui/negocio/editor/Editor.jsx:96`).
    pub fn duplicate_doc(&self, doc_id: &str) -> Result<Option<DocRecord>> {
        let Some(doc) = self.doc_value(doc_id)? else {
            return Ok(None);
        };
        let copy = crate::editor::duplicate(&doc, &self.load_settings()?);
        Ok(Some(self.save_doc_value(&copy)?))
    }

    /// «Repetir el mes que viene»: borrador nuevo un mes después, con los meses de las líneas al día.
    pub fn repeat_doc_next_month(&self, doc_id: &str) -> Result<Option<DocRecord>> {
        let Some(doc) = self.doc_value(doc_id)? else {
            return Ok(None);
        };
        let copy = crate::editor::repeat_next_month(&doc, &self.load_settings()?);
        Ok(Some(self.save_doc_value(&copy)?))
    }

    /// `toInvoice` de `payments.jsx:136`: la cotización o propuesta queda aceptada y enlazada a una
    /// factura borrador con las mismas líneas (vence a los 15 días); con `project`, también el proyecto
    /// con su presupuesto. Devuelve la factura nueva.
    pub fn convert_doc_to_invoice(&self, doc_id: &str) -> Result<Option<DocRecord>> {
        self.doc_to_invoice(doc_id, false)
    }

    pub fn doc_to_invoice(&self, doc_id: &str, project: bool) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        let today = today_iso();
        // `state.settings`: días de vencimiento, portada de las facturas y forma de cobro por defecto.
        let settings = self.load_settings()?;
        let due_days = crate::editor::number_of(settings.get("dueDays")).filter(|n| *n != 0.0).unwrap_or(15.0) as i64;
        let cover = settings.get("style").and_then(|st| st.get("cover")).and_then(Value::as_str).filter(|c| !c.is_empty()).unwrap_or("none").to_string();
        let mut inv = doc.clone();
        if let Some(e) = inv.equiv.as_mut()
            && !e.extra.get("date").and_then(Value::as_str).is_some_and(|x| !x.is_empty())
        {
            e.extra.insert("date".into(), Value::String(doc.issue_date.clone()));
        }
        inv.id = gen_crm_id("doc");
        inv.doc_type = "invoice".into();
        inv.status = "draft".into();
        inv.number = String::new();
        inv.due_date = Some(add_days_iso(&today, due_days));
        inv.issue_date = today;
        inv.valid_until = Some(String::new());
        inv.payments.clear();
        inv.from_quote_id = doc.id.clone();
        inv.from_quote = doc.number.clone();
        inv.extra.insert("share".into(), Value::Null);
        inv.share_token = None;
        inv.created_at = String::new();
        inv.updated_at = String::new();
        inv.extra.remove("blocks");
        inv.title = String::new();
        inv.invoice_id = String::new();
        inv.sent_at = String::new();
        if let Some(Value::Object(style)) = inv.extra.get_mut("style") {
            style.insert("cover".into(), Value::String(cover));
        }
        // `if (!inv.payment) inv.payment = snapshotPayment(state.paytemplates.find((x) => x.isDefault))`.
        if inv.extra.get("payment").is_none_or(Value::is_null) {
            let templates = self.list_pay_templates()?;
            inv.extra.insert("payment".into(), crate::editor::snapshot_payment(templates.iter().find(|t| t.is_default)));
        }
        for item in &mut inv.items {
            item.id = gen_crm_id("itm");
        }
        if project {
            let customer = self.list_customers()?.into_iter().find(|c| !doc.customer_id.is_empty() && c.id == doc.customer_id);
            let who = doc
                .customer
                .as_ref()
                .and_then(|c| [c.company.as_str(), c.name.as_str()].into_iter().find(|x| !x.is_empty()).map(str::to_string))
                .unwrap_or_else(|| "Cliente".into());
            let intro = doc
                .extra
                .get("blocks")
                .and_then(Value::as_array)
                .and_then(|b| b.iter().find(|x| x.get("kind").and_then(Value::as_str) == Some("intro")))
                .and_then(|x| x.get("body"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            // `{ ...newProject(customer), name, budget, currency, description }`.
            let mut project = crate::work::new_project(customer.as_ref(), &self.load_settings()?);
            project.name = if doc.title.is_empty() { format!("{who} · {}", doc.number) } else { doc.title.clone() };
            project.budget = doc.totals().total;
            project.currency = doc.currency.clone();
            project.description = intro;
            let p = self.save_project(project)?;
            inv.project_id = p.id.clone();
            doc.project_id = p.id;
        }
        doc.status = "accepted".into();
        doc.invoice_id = inv.id.clone();
        self.save_doc(doc)?;
        let saved = self.save_doc(inv)?;
        Ok(Some(saved))
    }

    /// Actualiza el estado de un documento (`draft`, `sent`, `accepted`, `declined`, `void`).
    pub fn set_doc_status(&self, doc_id: &str, status: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.status = status.into();
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Elimina una línea de concepto de un documento por índice.
    pub fn remove_doc_line_item(&self, doc_id: &str, idx: usize) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        if idx < doc.items.len() {
            doc.items.remove(idx);
        }
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Cambia el cliente asignado a un documento.
    pub fn set_doc_customer(&self, doc_id: &str, customer_id: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.customer_id = customer_id.into();
        // `snapshotCustomer`: la hoja guarda la copia de sus datos del momento.
        let c = self.list_customers()?.into_iter().find(|c| c.id == customer_id);
        doc.customer = Some(c.as_ref().map(DocCustomer::of).unwrap_or_default());
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Cambia la moneda (`USD` / `VES`) de un documento.
    pub fn set_doc_currency(&self, doc_id: &str, currency: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.currency = currency.into();
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// `settings.home` tal como lo guarda la web (la misma disposición en todos los equipos).
    fn home_settings(&self) -> serde_json::Map<String, serde_json::Value> {
        match self.stored_settings().ok().and_then(|mut s| s.remove("home")) {
            Some(serde_json::Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        }
    }

    /// `saveHome(patch)`: mezcla el cambio en `settings.home` y guarda los ajustes (se sincronizan).
    fn save_home(&self, key: &str, value: serde_json::Value) -> Result<()> {
        let mut settings = self.load_settings()?;
        let mut home = match settings.remove("home") {
            Some(serde_json::Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        home.insert(key.into(), value);
        settings.insert("home".into(), serde_json::Value::Object(home));
        self.save_settings(settings)
    }

    /// Carga la disposición de `Inicio` (`readLayout`): de `settings.home.layout`, sin widgets que
    /// ya no existan ni tamaños que no admitan. La primera vez toma la que se guardaba en este equipo.
    pub fn load_home_layout(&self) -> Vec<HomeWidgetSlot> {
        let saved = match self.home_settings().get("layout") {
            Some(v) => serde_json::from_value::<Vec<serde_json::Value>>(v.clone()).unwrap_or_default(),
            None => self
                .get_meta("ui:home_layout:v1")
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
                .unwrap_or_default(),
        };
        read_home_layout(&saved)
    }

    /// Guarda la disposición de `Inicio` en `settings.home.layout`.
    pub fn save_home_layout(&self, layout: &[HomeWidgetSlot]) -> Result<()> {
        self.save_home("layout", serde_json::to_value(layout)?)
    }

    /// Lee la disposición sincronizada de un tablero (`settings.boards.<board>`).
    /// La primera vez migra automáticamente lo guardado solo en este equipo (`ui:board:<board>`)
    /// hacia `settings.boards.<board>` para que no se pierda y se sincronice con el resto de equipos.
    pub fn load_board_layout_raw(&self, board: &str) -> Option<Vec<HomeWidgetSlot>> {
        if let Ok(settings) = self.stored_settings()
            && let Some(arr) = settings.get("boards").and_then(|b| b.get(board))
            && let Ok(slots) = serde_json::from_value::<Vec<HomeWidgetSlot>>(arr.clone())
        {
            return Some(slots);
        }
        // Migración única desde el almacenamiento local antiguo `ui:board:<board>`.
        let legacy_key = format!("ui:board:{board}");
        if let Ok(Some(raw)) = self.get_meta(&legacy_key)
            && let Ok(slots) = serde_json::from_str::<Vec<HomeWidgetSlot>>(&raw)
        {
            let _ = self.save_board_layout_raw(board, &slots);
            return Some(slots);
        }
        None
    }

    /// Guarda la disposición de un tablero (`marketing`, `portal`, …) en `settings.boards.<board>`
    /// para que viaje con `crm_settings` a todos los equipos.
    pub fn save_board_layout_raw(&self, board: &str, layout: &[HomeWidgetSlot]) -> Result<()> {
        let mut settings = self.load_settings()?;
        let mut boards = match settings.remove("boards") {
            Some(serde_json::Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        boards.insert(board.into(), serde_json::to_value(layout)?);
        settings.insert("boards".into(), serde_json::Value::Object(boards));
        self.save_settings(settings)
    }

    /// Los accesos directos de `Inicio` (`settings.home.shortcuts`, o los de siempre si no hay).
    pub fn load_home_shortcuts(&self) -> Vec<String> {
        let saved = match self.home_settings().get("shortcuts") {
            Some(v) => serde_json::from_value::<Vec<String>>(v.clone()).unwrap_or_default(),
            None => self
                .get_meta("ui:home_shortcuts:v1")
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
                .unwrap_or_default(),
        };
        if saved.is_empty() { default_home_shortcuts() } else { saved }
    }

    /// Guarda los accesos elegidos en el `ShortcutPicker` (`settings.home.shortcuts`).
    pub fn save_home_shortcuts(&self, shortcuts: &[String]) -> Result<()> {
        self.save_home("shortcuts", serde_json::to_value(shortcuts)?)
    }

    /// Las notas del widget `Notas` (`settings.home.notes`).
    pub fn load_home_notes(&self) -> String {
        match self.home_settings().get("notes") {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(_) => String::new(),
            None => self.get_meta("ui:home_notes:v1").ok().flatten().unwrap_or_default(),
        }
    }

    /// Guarda las notas del widget `Notas` (como la web, hasta 4000 caracteres).
    pub fn save_home_notes(&self, notes: &str) -> Result<()> {
        let notes: String = notes.chars().take(4000).collect();
        self.save_home("notes", serde_json::Value::String(notes))
    }

    pub fn list_campaigns(&self) -> Result<Vec<Campaign>> {
        parse_rows(self.list_crm_rows("crm_campaigns")?)
    }

    pub fn save_campaign(&self, mut c: Campaign) -> Result<Campaign> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_campaigns", &c.id) && c.brand_id.is_empty() {
            self.stamp_new_space(&mut c);
        }
        if c.id.is_empty() {
            c.id = gen_crm_id("cmp");
        }
        if c.status.is_empty() {
            c.status = "planned".into();
        }
        if c.currency.is_empty() {
            c.currency = BASE_CURRENCY.into();
        }
        c.updated_at = now_iso();
        self.upsert_crm_local("crm_campaigns", &c.id, &serde_json::to_value(&c)?)?;
        Ok(c)
    }

    pub fn delete_campaign(&self, id: &str) -> Result<()> {
        self.delete_crm_local("crm_campaigns", id)?;
        Ok(())
    }

    pub fn list_posts(&self) -> Result<Vec<Post>> {
        parse_rows(self.list_crm_rows("crm_posts")?)
    }

    pub fn save_post(&self, mut x: Post) -> Result<Post> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_posts", &x.id) && x.brand_id.is_empty() {
            self.stamp_new_space(&mut x);
        }
        if x.id.is_empty() {
            x.id = gen_crm_id("pst");
        }
        x.updated_at = now_iso();
        self.upsert_crm_local("crm_posts", &x.id, &serde_json::to_value(&x)?)?;
        Ok(x)
    }

    pub fn delete_post(&self, id: &str) -> Result<()> {
        self.delete_crm_local("crm_posts", id)?;
        Ok(())
    }

    pub fn list_brands(&self) -> Result<Vec<Brand>> {
        parse_rows(self.list_crm_rows("crm_brands")?)
    }

    pub fn save_brand(&self, mut b: Brand) -> Result<Brand> {
        if b.id.is_empty() {
            b.id = gen_crm_id("brd");
        }
        b.extra.insert("updatedAt".into(), Value::String(now_iso()));
        self.upsert_crm_local("crm_brands", &b.id, &serde_json::to_value(&b)?)?;
        Ok(b)
    }

    pub fn delete_brand(&self, id: &str) -> Result<()> {
        self.delete_crm_local("crm_brands", id)?;
        Ok(())
    }

    /// `ensureBrands`: si no hay ninguna marca, las tres del estudio. Devuelve cuántas creó.
    pub fn ensure_brands(&self) -> Result<usize> {
        if !self.list_brands()?.is_empty() {
            return Ok(0);
        }
        let list = crate::marketing::default_brands();
        let n = list.len();
        for b in list {
            self.save_brand(b)?;
        }
        Ok(n)
    }

    pub fn list_pages(&self) -> Result<Vec<Page>> {
        parse_rows(self.list_crm_rows("crm_pages")?)
    }

    pub fn save_page(&self, mut p: Page) -> Result<Page> {
        // Lo nuevo nace en el espacio que se está viendo (si no trae uno).
        if self.is_new_row("crm_pages", &p.id) {
            self.stamp_new_space(&mut p);
        }
        if p.id.is_empty() {
            p.id = gen_crm_id("pag");
        }
        let now = now_iso();
        if p.created_at.is_empty() {
            p.created_at = now.clone();
        }
        p.updated_at = now;
        self.upsert_crm_local("crm_pages", &p.id, &serde_json::to_value(&p)?)?;
        Ok(p)
    }

    /// Borra la página y todo lo que cuelga de ella (`familyOf`).
    pub fn remove_page_family(&self, id: &str) -> Result<usize> {
        let pages = self.list_pages()?;
        let Some(page) = pages.iter().find(|p| p.id == id) else { return Ok(0) };
        let ids: Vec<String> = crate::pages::family_of(page, &pages).iter().map(|p| p.id.clone()).collect();
        for pid in &ids {
            self.delete_crm_local("crm_pages", pid)?;
        }
        Ok(ids.len())
    }

    pub fn load_bcv_rate(&self) -> Result<f64> {
        let rate = self
            .get_meta("f4:bcv_rate:v1")?
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|r| *r > 0.0 && r.is_finite())
            .unwrap_or(52.40);
        Ok(rate)
    }

    pub fn save_bcv_rate(&self, rate: f64) -> Result<f64> {
        let safe = if rate > 0.0 && rate.is_finite() {
            round2(rate)
        } else {
            52.40
        };
        self.set_meta("f4:bcv_rate:v1", &format!("{safe:.2}"))?;
        // Fusiona: reemplazar la fila entera borraría los demás ajustes del negocio al sincronizar.
        let mut patch = serde_json::Map::new();
        patch.insert("bcv_rate".into(), json!(safe));
        let _ = self.merge_crm_settings(patch);
        Ok(safe)
    }

    pub fn customer_statement(&self, customer_id: &str) -> Result<Option<CustomerStatement>> {
        let Some(customer) = self
            .list_customers()?
            .into_iter()
            .find(|c| c.id == customer_id)
        else {
            return Ok(None);
        };
        let bcv_rate = self.load_bcv_rate()?;
        let invoices: Vec<DocRecord> = self
            .list_docs()?
            .into_iter()
            .filter(|d| d.customer_id == customer_id && d.doc_type == "invoice" && d.status != "void")
            .collect();

        let mut total_invoiced_usd = 0.0;
        let mut total_paid_usd = 0.0;
        let mut total_due_usd = 0.0;
        for inv in &invoices {
            let t = inv.totals();
            total_invoiced_usd += t.total;
            total_paid_usd += t.paid;
            total_due_usd += t.due;
        }
        let total_invoiced_usd = round2(total_invoiced_usd);
        let total_paid_usd = round2(total_paid_usd);
        let total_due_usd = round2(total_due_usd);
        let total_due_ves = round2(convert(total_due_usd, "USD", "VES", bcv_rate).unwrap_or(0.0));

        Ok(Some(CustomerStatement {
            customer,
            invoices,
            total_invoiced_usd,
            total_paid_usd,
            total_due_usd,
            bcv_rate,
            total_due_ves,
        }))
    }

    /// Registra un recordatorio append-only en `crm_payment_reminders` + outbox.
    pub fn log_payment_reminder(
        &self,
        st: &CustomerStatement,
        channel: &str,
        message: &str,
    ) -> Result<PaymentReminder> {
        let rem = PaymentReminder {
            id: gen_crm_id("rem"),
            doc_id: st.invoices.first().map(|d| d.id.clone()),
            customer_id: st.customer.id.clone(),
            channel: channel.into(),
            amount_usd: st.total_due_usd,
            bcv_rate: st.bcv_rate,
            amount_ves: st.total_due_ves,
            message: message.into(),
            sent_at: now_iso(),
        };
        self.upsert_crm_local("crm_payment_reminders", &rem.id, &serde_json::to_value(&rem)?)?;
        Ok(rem)
    }

    /// Exporta una copia de seguridad completa de todas las tablas CRM en JSON formateado.
    pub fn export_json_backup(&self) -> Result<String> {
        let backup = json!({
            "version": "2.0.0",
            "exportedAt": now_iso(),
            "customers": self.list_crm_rows("crm_customers")?,
            "leads": self.list_crm_rows("crm_leads")?,
            "projects": self.list_crm_rows("crm_projects")?,
            "tasks": self.list_crm_rows("crm_tasks")?,
            "time": self.list_crm_rows("crm_time_entries")?,
            "expenses": self.list_crm_rows("crm_expenses")?,
            "docs": self.list_crm_rows("crm_docs")?,
            "campaigns": self.list_crm_rows("crm_campaigns")?,
            "pages": self.list_crm_rows("crm_pages")?,
        });
        Ok(serde_json::to_string_pretty(&backup)?)
    }

    /// Calcula el snapshot operativo completo desde SQLite local (< 1 ms, 100 % offline).
    pub fn dashboard_snapshot(&self) -> Result<DashboardSnapshot> {
        let customers = self.list_customers()?;
        let leads = self.list_leads()?;
        let projects = self.list_projects()?;
        let tasks = self.list_tasks()?;
        let time_entries = self.list_time_entries()?;
        let expenses = self.list_expenses()?;
        let vendors = self.list_vendors()?;
        let categories = self.list_categories()?;
        let docs = self.list_docs()?;
        let catalog = self.list_catalog()?;
        let pay_templates = self.list_pay_templates()?;
        let campaigns = self.list_campaigns()?;
        let posts = self.list_posts()?;
        let brands = self.list_brands()?;
        let pages = self.list_pages()?;
        let settings = self.load_settings()?;
        Ok(snapshot_totals(
            DashboardSnapshot {
                customers,
                leads,
                projects,
                tasks,
                time_entries,
                expenses,
                vendors,
                categories,
                docs,
                catalog,
                pay_templates,
                campaigns,
                posts,
                brands,
                pages,
                ..Default::default()
            },
            &settings,
        ))
    }

    /// Carga datos de demostración locales (sin ensuciar `outbox`) solo si la BD está vacía.
    pub fn seed_demo_if_empty(&self) -> Result<bool> {
        if self.stats()?.crm_active_rows > 0 {
            return Ok(false);
        }
        let now = now_iso();
        let today = today_iso();

        let c1 = Customer {
            id: "m_demo_cus_1".into(),
            name: "Elena Rojas".into(),
            company: "Café Ávila Roasters".into(),
            email: "elena@cafeavila.ve".into(),
            phone: "+58 412 555 0142".into(),
            tax_id: "J-40918273-1".into(),
            currency: "USD".into(),
            notes: "Retainer mensual de branding y pauta".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        let c2 = Customer {
            id: "m_demo_cus_2".into(),
            name: "Carlos Mendoza".into(),
            company: "Clínica Dental Sonrisa+".into(),
            email: "direccion@sonrisaplus.com".into(),
            phone: "+58 414 555 0198".into(),
            tax_id: "J-50112233-4".into(),
            currency: "USD".into(),
            notes: "Web + automatización WhatsApp".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_customers", &c1.id, &serde_json::to_value(&c1)?, &now, None)?;
        self.apply_remote_crm_row("crm_customers", &c2.id, &serde_json::to_value(&c2)?, &now, None)?;

        let l1 = Lead {
            id: "m_demo_led_1".into(),
            name: "Andrea Silva".into(),
            company: "Norte Logística C.A.".into(),
            email: "andrea@nortelogistica.ve".into(),
            phone: "+58 424 555 0110".into(),
            stage: "proposal".into(),
            source: "Instagram".into(),
            value: 1450.0,
            currency: "USD".into(),
            notes: "Interesada en rediseño web + CRM".into(),
            interest: "Rediseño web + CRM".into(),
            probability: Some(70),
            created_on: today.clone(),
            next_at: Some(today.clone()),
            next_note: "Enviar propuesta revisada".into(),
            converted_customer_id: None,
            updated_at: now.clone(),
            ..Default::default()
        };
        let l2 = Lead {
            id: "m_demo_led_2".into(),
            name: "Mateo Vargas".into(),
            company: "Bistró Maracaibo".into(),
            email: "mateo@bistromcbo.com".into(),
            phone: "+58 412 555 0177".into(),
            stage: "contacted".into(),
            source: "Referido".into(),
            value: 850.0,
            currency: "USD".into(),
            notes: "Menú QR + fotografía de producto".into(),
            interest: "Menú QR + fotografía".into(),
            probability: Some(40),
            created_on: today.clone(),
            next_at: None,
            next_note: String::new(),
            converted_customer_id: None,
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_leads", &l1.id, &serde_json::to_value(&l1)?, &now, None)?;
        self.apply_remote_crm_row("crm_leads", &l2.id, &serde_json::to_value(&l2)?, &now, None)?;

        let p1 = Project {
            id: "m_demo_prj_1".into(),
            name: "Rebranding + Tienda Online".into(),
            customer_id: c1.id.clone(),
            status: "active".into(),
            budget: 1800.0,
            rate: 55.0,
            currency: "USD".into(),
            due_date: today.clone(),
            updated_at: now.clone(),
            ..Default::default()
        };
        let p2 = Project {
            id: "m_demo_prj_2".into(),
            name: "Embudo WhatsApp + Landing".into(),
            customer_id: c2.id.clone(),
            status: "active".into(),
            budget: 1200.0,
            rate: 50.0,
            currency: "USD".into(),
            due_date: today.clone(),
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_projects", &p1.id, &serde_json::to_value(&p1)?, &now, None)?;
        self.apply_remote_crm_row("crm_projects", &p2.id, &serde_json::to_value(&p2)?, &now, None)?;

        let tasks = [
            Task {
                id: "m_demo_tsk_1".into(),
                project_id: p1.id.clone(),
                title: "Definir paleta y tipografía final".into(),
                status: "done".into(),
                priority: "high".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
                ..Default::default()
            },
            Task {
                id: "m_demo_tsk_2".into(),
                project_id: p1.id.clone(),
                title: "Integrar pasarela de pagos USD/VES".into(),
                status: "doing".into(),
                priority: "high".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
                ..Default::default()
            },
            Task {
                id: "m_demo_tsk_3".into(),
                project_id: p2.id.clone(),
                title: "Configurar webhook de citas en Kapso".into(),
                status: "todo".into(),
                priority: "medium".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
                ..Default::default()
            },
        ];
        for t in tasks {
            self.apply_remote_crm_row("crm_tasks", &t.id, &serde_json::to_value(&t)?, &now, None)?;
        }

        let t1 = TimeEntry {
            id: "m_demo_tim_1".into(),
            project_id: p1.id.clone(),
            note: "Arquitectura de catálogo y diseño Figma".into(),
            date: today.clone(),
            minutes: 150.0,
            billable: true,
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_time_entries", &t1.id, &serde_json::to_value(&t1)?, &now, None)?;

        let exp = Expense {
            id: "m_demo_exp_1".into(),
            title: "Renovación dominio y servidor Supabase Pro".into(),
            vendor: "Cloudflare / Supabase".into(),
            date: today.clone(),
            amount: 45.0,
            currency: "USD".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_expenses", &exp.id, &serde_json::to_value(&exp)?, &now, None)?;

        let doc_demo = json!({
            "id": "m_demo_doc_1",
            "type": "invoice",
            "status": "sent",
            "number": "FAC-2026-0041",
            "customerId": c1.id,
            "projectId": p1.id,
            "currency": "USD",
            "issueDate": today,
            "dueDate": "2026-12-20",
            "items": [
                { "description": "Sprint 1 — Identidad y Diseño UI", "qty": 1, "price": 900.0 }
            ],
            "tax": { "rate": 16.0 },
            "payments": [
                { "amount": 500.0 }
            ],
            "updatedAt": now,
        });
        self.apply_remote_crm_row("crm_docs", "m_demo_doc_1", &doc_demo, &now, None)?;

        let cmp = Campaign {
            id: "m_demo_cmp_1".into(),
            name: "Lanzamiento Apps Nativas 2026".into(),
            status: "active".into(),
            budget: 350.0,
            currency: "USD".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_campaigns", &cmp.id, &serde_json::to_value(&cmp)?, &now, None)?;

        let pg = Page {
            id: "m_demo_pag_1".into(),
            title: "SOP — Onboarding de Clientes".into(),
            icon: String::new(),
            summary: "Checklist estándar de arranque: briefing, contrato, anticipo 50 % y alta en Portal.".into(),
            blocks: vec![],
            updated_at: now,
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_pages", &pg.id, &serde_json::to_value(&pg)?, &pg.updated_at, None)?;

        Ok(true)
    }
}

fn last_12_month_buckets() -> Vec<MonthlyPoint> {
    use chrono::Datelike;
    const ES_MONTHS: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
    ];
    let now = chrono::Local::now();
    let cur_year = now.year();
    let cur_month = now.month() as i32; // 1..=12
    let mut out = Vec::with_capacity(12);
    for back in (0..12).rev() {
        let total = cur_year * 12 + (cur_month - 1) - back;
        let y = total.div_euclid(12);
        let m0 = total.rem_euclid(12) as usize;
        out.push(MonthlyPoint {
            key: format!("{y:04}-{:02}", m0 + 1),
            label: ES_MONTHS[m0].to_string(),
            collected: 0.0,
            billed: 0.0,
            spent: 0.0,
        });
    }
    out
}

/// Las cifras del snapshot (cobrado, por cobrar, serie de 12 meses, horas sin facturar…) a partir de
/// sus listas. Sirve igual para todo el negocio que para un solo espacio (`spaces::filter_snapshot`).
pub fn snapshot_totals(s: DashboardSnapshot, settings: &crate::editor::Settings) -> DashboardSnapshot {
    let DashboardSnapshot {
        customers, leads, projects, tasks, time_entries, expenses, vendors, categories, docs, catalog,
        pay_templates, campaigns, posts, brands, pages, ..
    } = s;
    let today = today_iso();

    let mut collected_total = 0.0;
    let mut invoiced_total = 0.0;
    let mut receivable_total = 0.0;
    let mut overdue_count = 0usize;
    let mut aging = AgingSummary::default();

    // Serie de los últimos 12 meses (para ComposedChart de Inicio y Cobros)
    let mut monthly_12m = last_12_month_buckets();

    for doc in &docs {
        let input = doc.to_doc_input();
        if input.doc_type == "invoice" && input.status != "void" && input.status != "draft" {
            let t = doc_totals(&input);
            invoiced_total += t.total;
            collected_total += t.paid;
            receivable_total += t.due;
            if doc.issue_date.len() >= 7
                && doc_issued(doc)
                && let Some(m) = monthly_12m.iter_mut().find(|m| m.key == doc.issue_date[..7])
            {
                m.billed = round2(m.billed + in_base(doc, t.total).unwrap_or(0.0));
            }
            for pay in &doc.payments {
                let ym = if pay.date.len() >= 7 { &pay.date[..7] } else { "" };
                if let Some(m) = monthly_12m.iter_mut().find(|m| m.key == ym) {
                    m.collected = round2(m.collected + payment_base(doc, pay).unwrap_or(0.0));
                }
            }
            if doc_status(&input, &today, None) == "overdue" {
                overdue_count += 1;
                aging.days_31_60 = round2(aging.days_31_60 + t.due);
            } else if t.due > 0.0 {
                aging.current = round2(aging.current + t.due);
            }
        }
    }
    for exp in &expenses {
        if exp.date.len() >= 7 {
            if let Some(m) = monthly_12m.iter_mut().find(|m| m.key == &exp.date[..7]) {
                m.spent = round2(m.spent + crate::dinero::expense_base(exp).unwrap_or(0.0));
            }
        }
    }

    let pipeline_value: f64 = leads
        .iter()
        .filter(|l| !matches!(l.stage.as_str(), "won" | "lost"))
        .map(|l| l.value)
        .sum();

    // `isUnbilled` / `entryMinutes` / `entryValue` de `negocio-work.js`.
    let work = crate::work::Work::new(&projects, &tasks, &time_entries, &docs, &customers, settings);
    let (unbilled_mins, unbilled_amount) = time_entries
        .iter()
        .filter(|e| work.is_unbilled(e))
        .fold((0.0f64, 0.0f64), |(mins, amt), e| (mins + work.entry_minutes(e), amt + work.entry_value(e)));

    let total_expenses: f64 = expenses.iter().filter_map(crate::dinero::expense_base).sum();

    let docs_count = docs.len();
    DashboardSnapshot {
        customers,
        leads,
        projects,
        tasks,
        time_entries,
        expenses,
        vendors,
        categories,
        docs,
        catalog,
        pay_templates,
        campaigns,
        posts,
        brands,
        pages,
        monthly_12m,
        aging,
        docs_count,
        collected_total: round2(collected_total),
        invoiced_total: round2(invoiced_total),
        receivable_total: round2(receivable_total),
        overdue_count,
        pipeline_value,
        unbilled_hours: unbilled_mins / 60.0,
        unbilled_amount: round2(unbilled_amount),
        total_expenses,
    }
}

fn parse_rows<T: for<'de> Deserialize<'de>>(rows: Vec<Value>) -> Result<Vec<T>> {
    let mut out = Vec::with_capacity(rows.len());
    for v in rows {
        if let Ok(parsed) = serde_json::from_value::<T>(v) {
            out.push(parsed);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(id: &str, cust: &str, status: &str, cur: &str, price: f64, paid: &[f64], due: Option<&str>) -> DocRecord {
        DocRecord {
            id: id.into(),
            doc_type: "invoice".into(),
            status: status.into(),
            customer_id: cust.into(),
            currency: cur.into(),
            issue_date: "2026-11-01".into(),
            due_date: due.map(Into::into),
            items: vec![DocLineItem { name: "Servicio".into(), qty: 1.0, price, ..Default::default() }],
            payments: paid.iter().enumerate().map(|(i, a)| DocPaymentRecord { id: format!("p{i}"), amount: *a, ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn customer_stats_matches_domain_js() {
        let docs = vec![
            inv("a", "c1", "pending", "USD", 1000.0, &[400.0], Some("2026-11-15")),
            inv("b", "c1", "pending", "", 500.0, &[], Some("2026-12-31")),
            // Borrador: suma a «N facturas» pero no a lo facturado.
            inv("c", "c1", "draft", "USD", 900.0, &[], None),
            // En bolívares sin equivalencia: no se puede pasar a la moneda principal.
            inv("d", "c1", "pending", "VES", 3650.0, &[100.0], Some("2026-11-02")),
            inv("e", "c2", "pending", "USD", 77.0, &[], None),
            DocRecord { id: "q".into(), doc_type: "quote".into(), status: "sent".into(), customer_id: "c1".into(), ..Default::default() },
        ];
        let projects = vec![
            Project { id: "p1".into(), customer_id: "c1".into(), status: "done".into(), ..Default::default() },
            Project { id: "p2".into(), customer_id: "c1".into(), status: "active".into(), ..Default::default() },
            Project { id: "p3".into(), customer_id: "c2".into(), status: "active".into(), ..Default::default() },
        ];
        let s = customer_stats("c1", &docs, &projects, "2026-12-06");
        assert_eq!(s.docs, 5);
        assert_eq!(s.invoices, 4);
        assert_eq!(s.billed, 1500.0);
        assert_eq!(s.collected, 400.0);
        assert_eq!(s.due, 1100.0);
        // «a» y «d» vencieron; «d» no suma al saldo pero sí cuenta como vencida.
        assert_eq!(s.overdue, 2);
        assert_eq!((s.projects, s.active_projects), (2, 1));
        assert_eq!(customer_stats("nadie", &docs, &projects, "2026-12-06"), CustomerStats::default());
    }

    #[test]
    fn edited_text_matches_paginas_jsx() {
        let caracas = chrono::FixedOffset::west_opt(4 * 3600).unwrap();
        assert_eq!(edited_text_tz("2026-12-06T18:05:00Z", &caracas), "Editada el 6 dic 2026, 14:05");
        assert_eq!(edited_text_tz("2026-01-01T02:00:00Z", &caracas), "Editada el 31 dic 2025, 22:00");
        assert_eq!(edited_text_tz("", &caracas), "Sin guardar todavía");
    }

    #[test]
    fn docs_keep_unknown_web_fields_and_read_loose_numbers() {
        let raw = json!({
            "id": "d1", "type": "invoice", "status": "sent", "number": "F-0001", "currency": "VES",
            "issueDate": "2026-12-01",
            "customer": { "name": "Ana", "company": null, "taxId": "J-1" },
            "equiv": { "currency": "USD", "rate": 40, "source": "BCV" },
            "items": [{ "id": "i1", "name": "Diseño", "description": "", "qty": "2", "price": 100, "unit": "h" }],
            "payments": [{ "id": "p1", "amount": 80, "date": "2026-12-02", "rate": 40, "rateBase": "USD", "rateSource": "BCV", "receiptId": "" }],
            "style": { "accent": "#00a" }, "blocks": [{ "kind": "intro" }], "fromQuote": "C-0003"
        });
        let d: DocRecord = serde_json::from_value(raw).expect("se lee");
        assert_eq!(d.items[0].qty, 2.0);
        assert_eq!(d.customer.as_ref().map(|c| c.company.as_str()), Some(""));
        assert_eq!(d.from_quote, "C-0003");
        let back = serde_json::to_value(&d).unwrap();
        assert_eq!(back["style"]["accent"], "#00a");
        assert_eq!(back["items"][0]["unit"], "h");
        assert_eq!(back["equiv"]["source"], "BCV");
        assert_eq!(back["payments"][0]["rateSource"], "BCV");
        assert!(back.get("title").is_none());
        // 200 Bs a 40 Bs por dólar: 5 $; el pago de 80 Bs a su tasa, 2 $.
        assert_eq!(in_base(&d, 200.0), Some(5.0));
        assert_eq!(payment_base(&d, &d.payments[0]), Some(2.0));
        assert_eq!(d.customer_name(&[]), "Ana");
        let bare = DocRecord { customer_id: "c9".into(), ..Default::default() };
        let c9 = Customer { id: "c9".into(), name: "Marco".into(), ..Default::default() };
        assert_eq!(bare.customer_name(std::slice::from_ref(&c9)), "Marco");
        assert_eq!(DocRecord::default().customer_name(&[c9]), "Sin cliente");
    }

    #[test]
    fn docs_are_numbered_per_series_and_keep_their_number() {
        let db = LocalDb::open_in_memory().unwrap();
        let a = db.save_doc(DocRecord { doc_type: "invoice".into(), issue_date: "2026-12-01".into(), ..Default::default() }).unwrap();
        let b = db.save_doc(DocRecord { doc_type: "invoice".into(), issue_date: "2026-12-02".into(), ..Default::default() }).unwrap();
        let q = db.save_doc(DocRecord { doc_type: "quote".into(), issue_date: "2026-12-02".into(), ..Default::default() }).unwrap();
        assert_eq!((a.number.as_str(), b.number.as_str(), q.number.as_str()), ("FAC-2026-0001", "FAC-2026-0002", "COT-2026-0001"));
        let again = db.save_doc(DocRecord { notes: "otra".into(), ..b.clone() }).unwrap();
        assert_eq!(again.number, "FAC-2026-0002");
        assert_eq!(again.created_at, b.created_at);
        // Borrar la última no libera su número.
        db.delete_crm_local("crm_docs", &b.id).unwrap();
        let c = db.save_doc(DocRecord { doc_type: "invoice".into(), issue_date: "2026-12-03".into(), ..Default::default() }).unwrap();
        assert_eq!(c.number, "FAC-2026-0003");
    }

    #[test]
    fn payment_with_rate_makes_receipt_and_leaves_draft() {
        let db = LocalDb::open_in_memory().unwrap();
        let inv = db
            .save_doc(DocRecord {
                doc_type: "invoice".into(),
                currency: "VES".into(),
                issue_date: "2026-12-01".into(),
                items: vec![DocLineItem { name: "Diseño".into(), qty: 1.0, price: 4000.0, ..Default::default() }],
                ..Default::default()
            })
            .unwrap();
        let input = PaymentInput {
            amount: 1000.0,
            date: "2026-12-04".into(),
            method: "Pago Móvil".into(),
            note: " ref 123 ".into(),
            rate: Some((40.0, "USD".into(), "BCV".into())),
            receipt: true,
        };
        let paid = db.record_payment(&inv.id, input).unwrap().unwrap();
        assert_eq!(paid.status, "sent");
        let pay = &paid.payments[0];
        assert_eq!((pay.rate, pay.rate_base.as_str(), pay.note.as_str()), (40.0, "USD", "ref 123"));
        assert_eq!(payment_base(&paid, pay), Some(25.0));
        let receipt = db.list_docs().unwrap().into_iter().find(|d| d.id == pay.receipt_id).unwrap();
        assert_eq!(receipt.doc_type, "receipt");
        assert_eq!(receipt.number, "REC-2026-0001");
        assert_eq!(receipt.items[0].name, format!("Pago de la factura {}", inv.number));
        assert_eq!(receipt.balance_after, Some(3000.0));
        assert_eq!(receipt.invoice_id, inv.id);
    }

    #[test]
    fn quote_to_invoice_links_both_and_can_make_project() {
        let db = LocalDb::open_in_memory().unwrap();
        let mut style = serde_json::Map::new();
        style.insert("cover".into(), json!("sky"));
        let mut extra = serde_json::Map::new();
        extra.insert("style".into(), Value::Object(style));
        extra.insert("blocks".into(), json!([{ "kind": "intro", "body": "Hola" }]));
        let q = db
            .save_doc(DocRecord {
                doc_type: "proposal".into(),
                status: "sent".into(),
                title: "Tienda online".into(),
                customer: Some(DocCustomer { name: "Ana".into(), ..Default::default() }),
                items: vec![DocLineItem { id: "i1".into(), name: "Web".into(), qty: 1.0, price: 900.0, ..Default::default() }],
                extra,
                ..Default::default()
            })
            .unwrap();
        let inv = db.doc_to_invoice(&q.id, true).unwrap().unwrap();
        assert_eq!((inv.doc_type.as_str(), inv.status.as_str(), inv.from_quote.as_str()), ("invoice", "draft", q.number.as_str()));
        assert!(inv.number.starts_with("FAC-"));
        assert!(inv.title.is_empty() && inv.extra.get("blocks").is_none());
        assert_eq!(inv.extra["style"]["cover"], "none");
        assert_ne!(inv.items[0].id, "i1");
        let src = db.list_docs().unwrap().into_iter().find(|d| d.id == q.id).unwrap();
        assert_eq!((src.status.as_str(), src.invoice_id.as_str()), ("accepted", inv.id.as_str()));
        let project = db.list_projects().unwrap().into_iter().find(|p| p.id == inv.project_id).unwrap();
        assert_eq!((project.name.as_str(), project.budget, project.description.as_str()), ("Tienda online", 900.0, "Hola"));
    }

    #[test]
    fn locale_compare_is_numeric_and_accent_blind() {
        use std::cmp::Ordering::*;
        assert_eq!(locale_cmp_es("F-9", "F-10"), Less);
        assert_eq!(locale_cmp_es("ángel", "Beto"), Less);
        assert_eq!(locale_cmp_es("nube", "ñame"), Less);
        assert_eq!(locale_cmp_es("ñame", "oso"), Less);
        assert_eq!(locale_cmp_es("", "a"), Less);
        assert_eq!(locale_cmp_es("2026-12-01", "2026-11-30"), Greater);
        assert_eq!(locale_cmp_es("maria", "María"), Less);
    }

    #[test]
    fn whatsapp_reminder_names_the_business_and_the_phone() {
        let st = CustomerStatement {
            customer: Customer { id: "c1".into(), name: "Ana Pérez".into(), phone: "+58 412-555 1234".into(), ..Default::default() },
            invoices: vec![],
            total_invoiced_usd: 100.0,
            total_paid_usd: 40.0,
            total_due_usd: 60.0,
            bcv_rate: 50.0,
            total_due_ves: 3000.0,
        };
        let (msg, url) = build_whatsapp_reminder(&st, "Estudio Alan");
        assert!(msg.starts_with("Hola Ana, te comparto tu estado de cuenta con Estudio Alan."));
        assert!(msg.contains("USD 60.00 (Bs. 3000.00 a la tasa BCV de 50.00)"));
        assert!(url.starts_with("https://wa.me/584125551234?text=Hola%20Ana"));
        let (msg, _) = build_whatsapp_reminder(&st, "  ");
        assert!(msg.starts_with("Hola Ana, te comparto tu estado de cuenta.\n"));
    }

    #[test]
    fn csv_text_matches_download_csv() {
        let rows = vec![
            vec!["Nombre".to_string(), "Empresa".to_string(), "Facturado".to_string()],
            vec!["Ana; Pérez".to_string(), "Dice \"hola\"".to_string(), js_number(1450.5)],
            vec!["Luis".to_string(), String::new(), js_number(0.0)],
        ];
        assert_eq!(csv_text(&rows), "\u{feff}Nombre;Empresa;Facturado\r\n\"Ana; Pérez\";\"Dice \"\"hola\"\"\";1450.5\r\nLuis;;0");
        assert_eq!(js_number(1450.0), "1450");
    }

    #[test]
    fn lead_conversion_and_bill_work_end_to_end() {
        let db = LocalDb::open_in_memory().expect("db");
        assert!(db.seed_demo_if_empty().expect("seed"));
        assert!(!db.seed_demo_if_empty().expect("idempotent seed"));

        let snap = db.dashboard_snapshot().expect("snap");
        assert_eq!(snap.customers.len(), 2);
        assert_eq!(snap.leads.len(), 2);
        assert!(snap.unbilled_hours > 2.0);
        assert!(snap.receivable_total > 500.0);

        // Conversión F1 Lead -> Cliente
        let (converted, created) = db
            .lead_to_customer("m_demo_led_1")
            .expect("convert")
            .expect("customer");
        assert!(created);
        assert_eq!(converted.name, "Andrea Silva");
        assert_eq!(converted.lead_id, "m_demo_led_1");
        assert!(converted.notes.starts_with("Llegó como lead por Instagram el "));
        assert_eq!(db.list_customers().expect("customers").len(), 3);
        let linked = db.list_leads().expect("leads").into_iter().find(|l| l.id == "m_demo_led_1").expect("lead");
        // `leadToCustomer` no cambia la etapa; solo enlaza y lo anota.
        assert_eq!(linked.stage, "proposal");
        assert_eq!(linked.converted_customer_id.as_deref(), Some(converted.id.as_str()));
        assert_eq!(linked.activities[0].text, "Ahora es cliente: Andrea Silva");
        let (again, created_again) = db.lead_to_customer("m_demo_led_1").expect("again").expect("customer");
        assert!(!created_again);
        assert_eq!(again.id, converted.id);
        assert_eq!(db.list_customers().expect("customers").len(), 3);

        // billWork -> genera factura borrador en crm_docs y marca las horas como facturadas
        let data = db.work_data().expect("work");
        let work = data.view();
        let project = work.project("m_demo_prj_1").expect("project");
        let (entries, done_tasks) = work.unbilled_work(project, "all", &today_iso());
        assert_eq!(entries.len(), 1);
        assert!(done_tasks.is_empty());
        let ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
        let billed = db.bill_work("m_demo_prj_1", &ids, &[], "task").expect("bill").expect("doc");
        assert_eq!(billed.items[0].name, "Horas de Rebranding + Tienda Online");
        assert_eq!((billed.items[0].qty, billed.items[0].price), (2.5, 55.0));
        let doc_id = billed.id;
        let snap2 = db.dashboard_snapshot().expect("snap2");
        assert_eq!(snap2.unbilled_hours, 0.0);
        assert_eq!(snap2.docs_count, 2);
        assert!(db.stats().expect("stats").pending_outbox >= 3);

        // Fase P2: duplicar documento, eliminar línea y guardar layout personalizable de Inicio
        let dup = db.duplicate_doc(&doc_id).expect("dup").expect("doc");
        assert_eq!(dup.status, "draft");
        // Como en el servidor, la copia estrena el siguiente número de su serie.
        assert!(dup.number.starts_with("FAC-") && dup.number != db.list_docs().expect("docs").iter().find(|d| d.id == doc_id).expect("orig").number);
        let mut custom = default_home_layout();
        assert_eq!(custom.len(), 8);
        custom.push(HomeWidgetSlot::new("pipeline", "m"));
        db.save_home_layout(&custom).expect("save layout");
        assert_eq!(db.load_home_layout().len(), custom.len());
        db.save_home_shortcuts(&["factura".into(), "go:cobros".into()]).expect("save shortcuts");
        assert_eq!(db.load_home_shortcuts(), vec!["factura".to_string(), "go:cobros".to_string()]);
        db.save_home_notes("Llamar a cliente mañana").expect("save notes");
        assert_eq!(db.load_home_notes(), "Llamar a cliente mañana");
    }

    #[test]
    fn set_lead_stage_follows_web_rules() {
        let db = LocalDb::open_in_memory().expect("db");
        let lead = db
            .save_lead(Lead { name: "Laura Díaz".into(), stage: "qualified".into(), next_at: Some("2026-12-06".into()), probability: Some(55), ..Default::default() })
            .expect("lead");
        assert_eq!(lead.prob(), 55);
        let lost = db.set_lead_stage_with_reason(&lead.id, "lost", "Precio").expect("lost").expect("lead");
        assert_eq!(lost.lost_from, "qualified");
        assert_eq!(lost.lost_reason, "Precio");
        assert!(lost.next_at.is_none());
        assert!(lost.probability.is_none());
        assert!(!lost.lost_at.is_empty());
        assert_eq!(lost.activities[0].kind, "stage");
        assert_eq!(lost.activities[0].text, "Calificado → Perdido · Precio");
        // Repetir la misma etapa no anota nada.
        let same = db.set_lead_stage(&lead.id, "lost").expect("same").expect("lead");
        assert_eq!(same.activities.len(), 1);
        let won = db.set_lead_stage(&lead.id, "won").expect("won").expect("lead");
        assert!(won.lost_at.is_empty());
        assert!(!won.won_at.is_empty());
        assert_eq!(won.prob(), 100);
        assert_eq!(won.activities[0].text, "Perdido → Ganado");
        assert_eq!(lead_stage_label("negotiation"), "Negociación");
        assert_eq!(lead_stage_label("raro"), "Nuevo");
        assert_eq!(Lead { stage: "proposal".into(), ..Default::default() }.prob(), 60);
    }

    #[test]
    fn follow_text_and_dates_match_web_formatters() {
        let today = "2026-12-06";
        assert_eq!(follow_text("", today), "");
        assert_eq!(follow_text(today, today), "Hoy");
        assert_eq!(follow_text("2026-12-07", today), "Mañana");
        assert_eq!(follow_text("2026-12-03", today), "Hace 3 d");
        assert_eq!(follow_text("2026-12-20", today), "20 dic");
        assert_eq!(short_date_es("2026-09-02"), "2 sept");
        assert_eq!(date_text_es("2026-12-06"), "6 dic 2026");
        assert_eq!(add_days_iso("2026-12-30", 3), "2027-01-02");
        let old: Lead = serde_json::from_str(r#"{"id":"l1","convertedCustomerId":"c9"}"#).expect("old json");
        assert_eq!(old.converted_customer_id.as_deref(), Some("c9"));
        let json = serde_json::to_value(&old).expect("json");
        assert_eq!(json["customerId"], "c9");
        assert_eq!(lead_source_label("Referido"), "Recomendación");
        assert_eq!(lead_source_label("tiktok"), "TikTok");
        assert_eq!(money(1450.0, "USD"), "$1.450,00");
        assert_eq!(money(1234567.891, ""), "$1.234.567,89");
        assert_eq!(money(36.5, "VES"), "Bs 36,50");
        assert_eq!(money(12.0, "USDT"), "12,00 USDT");
        assert_eq!(money(-90.0, "EUR"), "−€90,00");
        let caracas = chrono::FixedOffset::west_opt(4 * 3600).expect("tz");
        assert_eq!(activity_when_tz("2026-12-06T18:05:00.000Z", &caracas), "6 dic, 14:05");
        assert_eq!(activity_when_tz("2026-09-01T03:30:00Z", &caracas), "31 ago, 23:30");
        assert_eq!(activity_when_tz("2026-12-06", &caracas), "6 dic");
    }

    #[test]
    fn catalog_item_keeps_the_photo_and_web_fields() {
        // `ServiceForm` guarda `image`; un precio viejo puede venir como texto (`Number(it.price) || 0`).
        let raw = serde_json::json!({
            "id": "cat_1",
            "name": "Diseño de interfaz",
            "description": "Pantallas y prototipo",
            "price": "250.5",
            "currency": "USD",
            "image": "/api/admin/files/abc",
            "createdAt": "2026-11-01T10:00:00.000Z",
        });
        let mut it: CatalogItem = serde_json::from_value(raw).unwrap();
        assert_eq!(it.price, 250.5);
        assert_eq!(it.image, "/api/admin/files/abc");
        it.name = "Diseño de app".into();
        let back = serde_json::to_value(&it).unwrap();
        assert_eq!(back["image"], "/api/admin/files/abc");
        assert_eq!(back["createdAt"], "2026-11-01T10:00:00.000Z");
        assert_eq!(back["name"], "Diseño de app");
        // Sin foto: `image: ''`, como lo crea la web.
        let bare: CatalogItem = serde_json::from_value(serde_json::json!({ "id": "cat_2", "name": "Hora" })).unwrap();
        assert_eq!(serde_json::to_value(&bare).unwrap()["image"], "");
    }

    #[test]
    fn inicio_se_guarda_en_los_ajustes_como_la_web() {
        let db = crate::db::LocalDb::open_in_memory().expect("db");
        // Lo que se guardaba en este equipo sirve la primera vez.
        db.set_meta("ui:home_layout:v1", r#"[{"id":"notes","size":"l"}]"#).unwrap();
        db.set_meta("ui:home_notes:v1", "vieja").unwrap();
        assert_eq!(db.load_home_layout(), vec![HomeWidgetSlot::new("notes", "l")]);
        assert_eq!(db.load_home_notes(), "vieja");
        assert_eq!(db.load_home_shortcuts(), default_home_shortcuts());

        // Al guardar va a `settings.home` y eso manda.
        db.save_home_layout(&[HomeWidgetSlot::new("kpis", "xl")]).unwrap();
        db.save_home_notes("nueva").unwrap();
        db.save_home_shortcuts(&["lead".into()]).unwrap();
        let home = db.stored_settings().unwrap()["home"].clone();
        assert_eq!(home["layout"], serde_json::json!([{ "id": "kpis", "size": "xl" }]));
        assert_eq!(home["notes"], "nueva");
        assert_eq!(home["shortcuts"], serde_json::json!(["lead"]));
        assert_eq!(db.load_home_notes(), "nueva");
        assert_eq!(db.load_home_shortcuts(), vec!["lead".to_string()]);

        // `readLayout`: todos los widgets aceptan XS..XL; fuera lo que no existe y tamaños inválidos.
        let raro = vec![
            serde_json::json!({ "id": "kpis", "size": "xs" }),
            serde_json::json!({ "id": "cashflow", "size": "xs", "rows": 2 }),
            serde_json::json!({ "id": "nada", "size": "m" }),
            serde_json::json!({ "id": "week", "size": "xxl" }),
        ];
        assert_eq!(
            read_home_layout(&raro),
            vec![
                HomeWidgetSlot::new("kpis", "xs"),
                HomeWidgetSlot::new("cashflow", "xs2"),
                HomeWidgetSlot::new("week", "m"),
            ]
        );
        assert_eq!(read_home_layout(&[]), default_home_layout());

        // Migración única de tableros de Marketing/Portal desde `ui:board:*` a `settings.boards.*`.
        db.set_meta("ui:board:marketing", r#"[{"id":"month","size":"xs"},{"id":"feed","size":"l"}]"#).unwrap();
        let migrated = db.load_board_layout_raw("marketing").expect("migrado");
        assert_eq!(
            migrated,
            vec![
                HomeWidgetSlot::new("month", "xs"),
                HomeWidgetSlot::new("feed", "l"),
            ]
        );
        // Al migrar ya quedó escrito en `settings.boards.marketing` para sincronizar.
        let stored_mk = db.stored_settings().unwrap()["boards"]["marketing"].clone();
        assert_eq!(stored_mk, serde_json::json!([{ "id": "month", "size": "xs" }, { "id": "feed", "size": "l" }]));
    }

    #[test]
    fn doc_events_hydrate_pub_and_save_strips_transient_pub() {
        let db = LocalDb::open_in_memory().unwrap();
        let saved = db
            .save_doc(DocRecord {
                id: "m_doc_ev".into(),
                doc_type: "proposal".into(),
                status: "sent".into(),
                number: "PRO-2026-0099".into(),
                currency: "EUR".into(),
                issue_date: "2026-12-17".into(),
                ..Default::default()
            })
            .unwrap();
        db.apply_remote_crm_row(
            "crm_doc_events",
            "ev_1",
            &json!({ "id": "ev_1", "doc_id": saved.id, "event_type": "viewed", "occurred_at": "2026-12-17T08:00:00Z" }),
            "2026-12-17T08:00:00Z",
            None,
        )
        .unwrap();
        db.apply_remote_crm_row(
            "crm_doc_events",
            "ev_2",
            &json!({
                "id": "ev_2",
                "doc_id": saved.id,
                "event_type": "accepted",
                "actor_name": "Lucía Navarro",
                "mode": "drawn",
                "signature_path": "signatures/m_doc_ev.png",
                "occurred_at": "2026-12-17T08:05:00Z"
            }),
            "2026-12-17T08:05:00Z",
            None,
        )
        .unwrap();
        let loaded = db.list_docs().unwrap().into_iter().find(|d| d.id == saved.id).unwrap();
        assert_eq!(loaded.computed_status(), "accepted");
        assert_eq!(loaded.pub_signature_uri().as_deref(), Some("storage://negocio/signatures/m_doc_ev.png"));
        assert_eq!(loaded.doc_pub().unwrap().views, 1);

        // Volver a guardar el documento conserva `pub` en memoria pero no lo duplica en `crm_docs`.
        let resaved = db.save_doc(loaded).unwrap();
        assert_eq!(resaved.computed_status(), "accepted");
        let raw = db.list_crm_rows("crm_docs").unwrap().into_iter().find(|r| r["id"] == "m_doc_ev").unwrap();
        assert!(raw.get("pub").is_none());
    }
}
