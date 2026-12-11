//! Fase 4 — Cápsula F3: Centro de Notificaciones Unificado + Modo Turno / No Molestar.
//! Espejo 1:1 de `mobile/src/lib/notifications.ts` para paridad Android ↔ Windows.

use crate::Result;
use crate::db::LocalDb;
use crate::models::DashboardSnapshot;
use chrono::{DateTime, Datelike, Duration, Local, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DND_META_KEY: &str = "f3:dnd_prefs:v1";
const DISMISSED_META_KEY: &str = "f3:notif_dismissed:v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DndPrefs {
    pub enabled: bool,
    #[serde(rename = "pausedUntil")]
    pub paused_until: Option<String>,
    pub start: String,
    pub end: String,
    pub weekends: bool,
    #[serde(rename = "allowUrgent")]
    pub allow_urgent: bool,
    pub tz: String,
}

impl Default for DndPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            paused_until: None,
            start: "20:00".into(),
            end: "09:00".into(),
            weekends: false,
            allow_urgent: true,
            tz: "America/Caracas".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DndStatus {
    pub active: bool,
    pub reason: Option<&'static str>,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Urgency {
    Urgent,
    Today,
    Recent,
}

impl Urgency {
    pub fn label(self) -> &'static str {
        match self {
            Urgency::Urgent => "URGENTE",
            Urgency::Today => "HOY",
            Urgency::Recent => "RECIENTE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudioNotification {
    pub id: String,
    pub urgency: Urgency,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub target_section: String,
}

/// La moneda del documento, o USD si no tiene.
fn cur(c: &str) -> &str {
    if c.is_empty() { "USD" } else { c }
}

fn parse_hm(hm: &str) -> Option<u32> {
    let (h, m) = hm.split_once(':')?;
    let hh: u32 = h.parse().ok()?;
    let mm: u32 = m.parse().ok()?;
    if hh < 24 && mm < 60 {
        Some(hh * 60 + mm)
    } else {
        None
    }
}

/// Evalúa si el modo «No molestar / Turno» está silenciando avisos en el instante dado.
pub fn evaluate_dnd(prefs: &DndPrefs, now_local: DateTime<Local>) -> DndStatus {
    if let Some(until_str) = prefs.paused_until.as_deref()
        && let Ok(until_dt) = DateTime::parse_from_rfc3339(until_str)
        && until_dt.with_timezone(&Utc) > Utc::now()
    {
        return DndStatus {
            active: true,
            reason: Some("paused"),
            summary: format!("Pausado temporalmente hasta {}", until_dt.format("%H:%M")),
        };
    }

    if !prefs.enabled {
        return DndStatus {
            active: false,
            reason: None,
            summary: "Avisos activos (horario silencioso desactivado)".into(),
        };
    }

    let wd = now_local.weekday();
    if prefs.weekends && matches!(wd, chrono::Weekday::Sat | chrono::Weekday::Sun) {
        return DndStatus {
            active: true,
            reason: Some("weekend"),
            summary: "Silencio de fin de semana activo".into(),
        };
    }

    if let (Some(start_m), Some(end_m)) = (parse_hm(&prefs.start), parse_hm(&prefs.end)) {
        let cur = now_local.hour() * 60 + now_local.minute();
        let in_window = if start_m <= end_m {
            cur >= start_m && cur < end_m
        } else {
            cur >= start_m || cur < end_m
        };
        if in_window {
            return DndStatus {
                active: true,
                reason: Some("schedule"),
                summary: format!("Turno silencioso ({}–{})", prefs.start, prefs.end),
            };
        }
    }

    DndStatus {
        active: false,
        reason: None,
        summary: format!("En turno · Silencio programado {}–{}", prefs.start, prefs.end),
    }
}

/// Calcula la marca ISO para pausar notificaciones `hours` horas desde ahora.
pub fn pause_until_hours(hours: i64) -> String {
    (Utc::now() + Duration::hours(hours)).to_rfc3339()
}

/// Construye la bandeja unificada de notificaciones accionables desde el snapshot SQLite local.
pub fn build_unified_notifications(
    snap: &DashboardSnapshot,
    dismissed: &HashSet<String>,
) -> Vec<StudioNotification> {
    let mut items = Vec::new();

    // 1. Facturas vencidas o con saldo pendiente
    for doc in &snap.docs {
        let status = doc.computed_status();
        let totals = doc.totals();
        let num = if doc.number.is_empty() {
            doc.id.as_str()
        } else {
            doc.number.as_str()
        };
        if status == "overdue" {
            items.push(StudioNotification {
                id: format!("doc-overdue:{}", doc.id),
                urgency: Urgency::Urgent,
                kind: "billing".into(),
                title: format!("Factura vencida: {num}"),
                body: format!("Falta cobrar {}", crate::models::money(totals.due, cur(&doc.currency))),
                target_section: "Documentos".into(),
            });
        } else if matches!(status.as_str(), "partial" | "pending") && totals.due > 0.0 {
            items.push(StudioNotification {
                id: format!("doc-due:{}", doc.id),
                urgency: Urgency::Today,
                kind: "billing".into(),
                title: format!("Cobro pendiente: {num}"),
                body: format!("Falta cobrar {}", crate::models::money(totals.due, cur(&doc.currency))),
                target_section: "Documentos".into(),
            });
        }
    }

    // 2. Leads en etapa de propuesta listos para cierre / conversión F1
    for lead in &snap.leads {
        if lead.stage == "proposal" {
            items.push(StudioNotification {
                id: format!("lead-hot:{}", lead.id),
                urgency: Urgency::Today,
                kind: "lead".into(),
                title: format!("Lead en propuesta: {}", [lead.name.trim(), lead.company.trim()].into_iter().find(|s| !s.is_empty()).unwrap_or("Sin nombre")),
                body: {
                    let value = if lead.value > 0.0 { Some(crate::models::money(lead.value, "USD")) } else { None };
                    let company = Some(lead.company.trim().to_string()).filter(|c| !c.is_empty() && *c != lead.name.trim());
                    let head: Vec<String> = [company, value].into_iter().flatten().collect();
                    if head.is_empty() { "Toca hacerle seguimiento".to_string() } else { format!("{} · toca hacerle seguimiento", head.join(" · ")) }
                },
                target_section: "Leads".into(),
            });
        }
    }

    // 3. Horas acumuladas listas para facturar (billWork)
    if snap.unbilled_hours >= 1.0 {
        items.push(StudioNotification {
            id: "hours-unbilled".into(),
            urgency: Urgency::Today,
            kind: "time".into(),
            title: format!("{:.1} h facturables sin facturar", snap.unbilled_hours),
            body: format!("{} listos para pasar a una factura", crate::models::money(snap.unbilled_amount, "USD")),
            target_section: "Proyectos".into(),
        });
    }

    // 4. Tareas de prioridad alta sin completar
    for task in &snap.tasks {
        if task.status != "done" && task.priority == "high" {
            items.push(StudioNotification {
                id: format!("task-high:{}", task.id),
                urgency: Urgency::Urgent,
                kind: "task".into(),
                title: format!("Tarea prioritaria: {}", task.title),
                body: {
                    let state = crate::work::task_status_label(&task.status).to_string();
                    if task.due_date.is_empty() { state } else { format!("{state} · vence {}", crate::models::date_text_es(&task.due_date)) }
                },
                target_section: "Proyectos".into(),
            });
        }
    }

    // 5. Actividad reciente (campañas activas)
    for cmp in &snap.campaigns {
        if cmp.status == "active" {
            items.push(StudioNotification {
                id: format!("cmp-active:{}", cmp.id),
                urgency: Urgency::Recent,
                kind: "marketing".into(),
                title: format!("Campaña activa: {}", cmp.name),
                body: {
                    let budget = format!("Presupuesto {}", crate::models::money(cmp.budget, if cmp.currency.is_empty() { "USD" } else { &cmp.currency }));
                    if cmp.goal.is_empty() { budget } else { format!("{} · {budget}", cmp.goal) }
                },
                target_section: "Marketing".into(),
            });
        }
    }

    items.retain(|n| !dismissed.contains(&n.id));
    items.sort_by_key(|n| n.urgency);
    items
}

impl LocalDb {
    pub fn load_dnd_prefs(&self) -> Result<DndPrefs> {
        Ok(self
            .get_meta(DND_META_KEY)?
            .and_then(|s| serde_json::from_str::<DndPrefs>(&s).ok())
            .unwrap_or_default())
    }

    pub fn save_dnd_prefs(&self, prefs: &DndPrefs) -> Result<()> {
        let json = serde_json::to_string(prefs)?;
        self.set_meta(DND_META_KEY, &json)?;
        // Encola también la preferencia en `crm_settings` para sincronizar con Android/Supabase,
        // fusionada con el resto de los ajustes (el servidor reemplaza `data` entero).
        let mut patch = serde_json::Map::new();
        patch.insert("quiet_hours".into(), serde_json::to_value(prefs)?);
        let _ = self.merge_crm_settings(patch);
        Ok(())
    }

    pub fn load_dismissed_notifications(&self) -> Result<HashSet<String>> {
        Ok(self
            .get_meta(DISMISSED_META_KEY)?
            .and_then(|s| serde_json::from_str::<HashSet<String>>(&s).ok())
            .unwrap_or_default())
    }

    pub fn dismiss_notification(&self, id: &str) -> Result<()> {
        let mut set = self.load_dismissed_notifications()?;
        set.insert(id.to_string());
        self.set_meta(DISMISSED_META_KEY, &serde_json::to_string(&set)?)?;
        Ok(())
    }

    pub fn clear_dismissed_notifications(&self) -> Result<()> {
        self.set_meta(DISMISSED_META_KEY, "[]")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnd_schedule_and_unified_notifications_work() {
        let db = LocalDb::open_in_memory().expect("db");
        db.seed_demo_if_empty().expect("seed");
        let snap = db.dashboard_snapshot().expect("snap");

        let list = build_unified_notifications(&snap, &HashSet::new());
        assert!(list.len() >= 3, "Debe generar alertas accionables desde SQLite");
        assert_eq!(list[0].urgency, Urgency::Urgent);

        // Descartar primera alerta y verificar persistencia
        let first_id = list[0].id.clone();
        db.dismiss_notification(&first_id).expect("dismiss");
        let dismissed = db.load_dismissed_notifications().expect("load");
        let list2 = build_unified_notifications(&snap, &dismissed);
        assert_eq!(list2.len(), list.len() - 1);

        // Pausa manual 1h activa el modo silencio inmediatamente
        let prefs = DndPrefs {
            enabled: false,
            paused_until: Some(pause_until_hours(1)),
            ..Default::default()
        };
        let status = evaluate_dnd(&prefs, Local::now());
        assert!(status.active);
        assert_eq!(status.reason, Some("paused"));
    }
}
