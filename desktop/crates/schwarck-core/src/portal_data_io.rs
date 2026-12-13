//! Lo de cada portal contra Supabase, con la sesión del estudio (las reglas por fila dejan al
//! administrador leer y escribir todo; cada cliente solo ve lo suyo según sus permisos). Mismas
//! tablas, filtros y orden que la app del teléfono (`fetchLiveDataset` y las acciones de
//! `portal-store.tsx`); las filas las arma `portal_data`.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{CoreError, Result};
use crate::portal_data::*;
use crate::portal_io::{PortalConn, human};
use crate::sync::rest_value;

/// Cuántas filas de cada tabla trae, como el teléfono.
const LIMIT: usize = 600;

fn bad(msg: impl Into<String>) -> CoreError {
    CoreError::Other(msg.into())
}

fn by_id(id: &str) -> String {
    format!("id=eq.{}", rest_value(id))
}

async fn rows(c: &PortalConn, table: &str, client_id: &str, order: &str) -> Result<Vec<Value>> {
    let q = format!("select=*&client_id=eq.{}&deleted_at=is.null&order={order}&limit={LIMIT}", rest_value(client_id));
    c.client.rest_select(table, &q).await.map_err(human)
}

/// `fetchLiveDataset`: todo lo de un portal.
pub async fn load_portal(c: &PortalConn, client_id: &str) -> Result<PortalData> {
    let (content, tasks, subs, posts, work, reports, resources, meetings, metrics, leads) = tokio::join!(
        rows(c, "portal_content", client_id, "date.asc,time.asc"),
        rows(c, "portal_tasks", client_id, "created_at.desc"),
        rows(c, "portal_submissions", client_id, "created_at.desc"),
        rows(c, "portal_posts", client_id, "occurred_at.desc"),
        rows(c, "portal_work", client_id, "day.desc,created_at.desc"),
        rows(c, "portal_reports", client_id, "day.desc"),
        rows(c, "portal_resources", client_id, "created_at.desc"),
        rows(c, "portal_meetings", client_id, "created_at.desc"),
        rows(c, "portal_metrics", client_id, "month.desc"),
        rows(c, "portal_leads", client_id, "date.desc"),
    );
    Ok(PortalData {
        client_id: client_id.to_string(),
        content: content?.iter().map(ContentItem::from_row).collect(),
        tasks: tasks?.iter().map(TaskItem::from_row).collect(),
        submissions: subs?.iter().map(SubmissionItem::from_row).collect(),
        posts: posts?.iter().map(PostItem::from_row).collect(),
        work: work?.iter().map(WorkLine::from_row).collect(),
        reports: reports?.iter().map(ReportDay::from_row).collect(),
        resources: resources?.iter().map(ResourceItem::from_row).collect(),
        meetings: meetings?.iter().map(MeetingItem::from_row).collect(),
        metrics: metrics?.iter().map(MetricRow::from_row).collect(),
        leads: leads?.iter().map(LeadItem::from_row).collect(),
    })
}

async fn insert(c: &PortalConn, table: &str, row: &Value) -> Result<Value> {
    c.client.rest_insert(table, row, None).await.map_err(human)?.into_iter().next().ok_or_else(|| bad("El servidor no devolvió lo guardado."))
}

async fn update(c: &PortalConn, table: &str, id: &str, patch: &Value) -> Result<()> {
    c.client.rest_update(table, &by_id(id), patch).await.map_err(human)
}

/// Borra una fila (como el teléfono: el estudio puede borrar lo de cualquier portal).
pub async fn delete_row(c: &PortalConn, table: &str, id: &str) -> Result<()> {
    if !table.starts_with("portal_") {
        return Err(bad("Esa tabla no es de los portales."));
    }
    c.client.rest_delete(table, &by_id(id)).await.map_err(human)
}

/* ── Calendario ── */

/// Crea (con `origin = 'studio'`) o cambia una publicación.
pub async fn save_content(c: &PortalConn, client_id: &str, id: Option<&str>, d: &ContentDraft) -> Result<()> {
    let row = content_row(client_id, d).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_content", id, &row).await,
        None => insert(c, "portal_content", &with_origin(row, "studio")).await.map(|_| ()),
    }
}

/// Cambia campos sueltos (estado, día y hora al moverla).
pub async fn patch_content(c: &PortalConn, id: &str, patch: &Value) -> Result<()> {
    update(c, "portal_content", id, patch).await
}

pub async fn duplicate_content(c: &PortalConn, client_id: &str, item: &ContentItem) -> Result<()> {
    insert(c, "portal_content", &duplicate_row(item, client_id)).await.map(|_| ())
}

/// `bulkCreateContent`: todas de una vez (si una falla, no entra ninguna).
pub async fn import_content(c: &PortalConn, rows: &[Value]) -> Result<usize> {
    if rows.is_empty() {
        return Ok(0);
    }
    let saved = c.client.rest_insert("portal_content", &Value::Array(rows.to_vec()), None).await.map_err(human)?;
    Ok(saved.len())
}

/* ── Peticiones y lo que entregan ── */

pub async fn save_task(c: &PortalConn, client_id: &str, id: Option<&str>, d: &TaskDraft) -> Result<()> {
    let row = task_row(client_id, d).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_tasks", id, &row).await,
        None => insert(c, "portal_tasks", &row).await.map(|_| ()),
    }
}

pub async fn set_task_status(c: &PortalConn, id: &str, status: &str, now_iso: &str) -> Result<()> {
    update(c, "portal_tasks", id, &task_status_patch(status, now_iso)).await
}

/// `markSubmissionSeen` / `markAllSubmissionsSeen`.
pub async fn mark_seen(c: &PortalConn, ids: &[String], now_iso: &str) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let list: Vec<&str> = ids.iter().map(String::as_str).collect();
    c.client.rest_update("portal_submissions", &format!("id={}", crate::sync::rest_in(&list)), &json!({ "seen_at": now_iso })).await.map_err(human)
}

/* ── Tablón ── */

pub async fn save_post(c: &PortalConn, client_id: &str, id: Option<&str>, d: &PostDraft, author: &str, now_iso: &str) -> Result<()> {
    let row = post_row(client_id, d, now_iso).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_posts", id, &row).await,
        None => insert(c, "portal_posts", &with_author(row, "studio", author)).await.map(|_| ()),
    }
}

pub async fn pin_post(c: &PortalConn, id: &str, pinned: bool) -> Result<()> {
    update(c, "portal_posts", id, &json!({ "pinned": pinned })).await
}

/* ── Reporte de trabajo ── */

pub async fn save_work(c: &PortalConn, client_id: &str, id: Option<&str>, d: &WorkDraft, today: &str, now_iso: &str) -> Result<()> {
    let row = work_row(client_id, d, today, now_iso).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_work", id, &row).await,
        None => insert(c, "portal_work", &row).await.map(|_| ()),
    }
}

pub async fn set_work_status(c: &PortalConn, id: &str, status: &str, now_iso: &str) -> Result<()> {
    update(c, "portal_work", id, &work_status_patch(status, now_iso)).await
}

/// `saveReportDay`: las líneas como trabajo y las notas del día (una fila por portal y día).
/// Devuelve cuántas líneas entraron y si se guardaron notas.
pub async fn save_report(c: &PortalConn, client_id: &str, d: &ReportDraft, today: &str, now_iso: &str) -> Result<(usize, bool)> {
    let (work, report) = report_rows(client_id, d, today, now_iso).map_err(bad)?;
    let mut n = 0;
    if !work.is_empty() {
        n = c.client.rest_insert("portal_work", &Value::Array(work), None).await.map_err(human)?.len();
    }
    if let Some(r) = &report {
        c.client.rest_insert("portal_reports", r, Some("client_id,day")).await.map_err(human)?;
    }
    Ok((n, report.is_some()))
}

/* ── Recursos ── */

pub async fn save_resource(c: &PortalConn, client_id: &str, id: Option<&str>, d: &ResourceDraft) -> Result<()> {
    let row = resource_row(client_id, d).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_resources", id, &row).await,
        None => insert(c, "portal_resources", &with_origin(row, "studio")).await.map(|_| ()),
    }
}

/// Quita un recurso y, si era un archivo, también el archivo del bucket.
pub async fn delete_resource(c: &PortalConn, r: &ResourceItem) -> Result<()> {
    delete_row(c, "portal_resources", &r.id).await?;
    if !r.storage_path.is_empty() {
        let _ = c.client.remove_objects(crate::portal::PORTAL_BUCKET, std::slice::from_ref(&r.storage_path)).await;
    }
    Ok(())
}

/* ── Reuniones ── */

/// Crea (confirmada, como desde el teléfono en modo estudio: necesita día y hora) o cambia una reunión.
pub async fn save_meeting(c: &PortalConn, client_id: &str, id: Option<&str>, d: &MeetingDraft, author: &str) -> Result<()> {
    let row = meeting_row(client_id, d).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_meetings", id, &row).await,
        None => {
            if d.starts_at.trim().is_empty() {
                return Err(bad("Ponle día y hora a la reunión."));
            }
            let mut row = with_author(row, "studio", author);
            if let Some(m) = row.as_object_mut() {
                m.insert("status".into(), json!("confirmed"));
            }
            insert(c, "portal_meetings", &row).await.map(|_| ())
        }
    }
}

pub async fn patch_meeting(c: &PortalConn, id: &str, patch: &Value) -> Result<()> {
    update(c, "portal_meetings", id, patch).await
}

/* ── Cifras y leads ── */

/// `upsertMetrics`: una fila por portal, mes y red.
pub async fn save_metric(c: &PortalConn, client_id: &str, month: &str, channel: &str, values: &BTreeMap<&str, f64>, notes: &str) -> Result<()> {
    let row = metric_row(client_id, month, channel, values, notes).map_err(bad)?;
    c.client.rest_insert("portal_metrics", &row, Some("client_id,month,channel")).await.map_err(human).map(|_| ())
}

pub async fn save_lead(c: &PortalConn, client_id: &str, id: Option<&str>, d: &LeadDraft, today: &str) -> Result<()> {
    let row = lead_row(client_id, d, today).map_err(bad)?;
    match id {
        Some(id) => update(c, "portal_leads", id, &row).await,
        None => insert(c, "portal_leads", &with_origin(row, "studio")).await.map(|_| ()),
    }
}

pub async fn set_lead_stage(c: &PortalConn, id: &str, stage: &str) -> Result<()> {
    if !LEAD_STAGES.iter().any(|(k, _)| *k == stage) {
        return Err(bad("Esa etapa no existe."));
    }
    update(c, "portal_leads", id, &json!({ "stage": stage })).await
}

/* ── Plantillas (del estudio, para todos los portales) ── */

pub async fn load_templates(c: &PortalConn) -> Result<Vec<TemplateItem>> {
    let rows = c.client.rest_select("portal_templates", "select=id,kind,name,data,created_at&deleted_at=is.null&order=created_at.desc").await.map_err(human)?;
    Ok(rows.iter().map(TemplateItem::from_row).collect())
}

pub async fn save_template(c: &PortalConn, kind: &str, name: &str, data: Value) -> Result<()> {
    let row = template_row(kind, name, data).map_err(bad)?;
    insert(c, "portal_templates", &row).await.map(|_| ())
}

/* ── Hoy en todos ── */

/// Lo de hoy en todos los portales (el estudio los ve todos).
pub async fn load_today(c: &PortalConn, today: &str, day_of: impl Fn(&str) -> String) -> Result<BTreeMap<String, TodayPortal>> {
    let day = rest_value(today);
    let cl = &c.client;
    let work_q = format!("select=client_id,day,status,minutes&day=eq.{day}&deleted_at=is.null");
    let content_q = format!("select=client_id,date,status,client_verdict&deleted_at=is.null&or=(date.eq.{day},status.eq.review,client_verdict.in.(changes,rejected))&limit=2000");
    let (work, content, tasks, subs, meetings) = tokio::join!(
        cl.rest_select("portal_work", &work_q),
        cl.rest_select("portal_content", &content_q),
        cl.rest_select("portal_tasks", "select=client_id,status&status=eq.submitted&deleted_at=is.null"),
        cl.rest_select("portal_submissions", "select=client_id,task_id,seen_at&seen_at=is.null&deleted_at=is.null"),
        cl.rest_select("portal_meetings", "select=client_id,status,starts_at&status=in.(requested,confirmed)&deleted_at=is.null&limit=2000"),
    );
    Ok(today_by_portal(today, &work.map_err(human)?, &content.map_err(human)?, &tasks.map_err(human)?, &subs.map_err(human)?, &meetings.map_err(human)?, day_of))
}
