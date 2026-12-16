//! Las llamadas del Portal de clientes a Supabase, con la sesión del estudio que ya usa la
//! sincronización (la misma cuenta que `portal:auth` en la web). Las cuentas están en `portal.rs`;
//! aquí sólo se lee, se escribe y se guarda lo que cambió en la base local.

use crate::db::LocalDb;
use crate::models::{DashboardSnapshot, DocRecord, now_iso};
use crate::portal::{
    self, Ask, Differ, PortalClient, PortalUser, Rating, SyncReport, Week, WorkItem, client_asks, customer_sync, doc_patch, doc_row, friendly, project_row, same_project,
    set_customer_field, stage_posts, str_of, work_rows,
};
use crate::sync::{SupabaseClient, rest_in, rest_value};
use crate::{CoreError, Result};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// La conexión del estudio con los portales.
pub struct PortalConn {
    pub client: SupabaseClient,
    pub email: String,
    /// `app_metadata.role === 'admin'`: sólo así deja tocar los portales.
    pub admin: bool,
}

pub(crate) fn human(e: CoreError) -> CoreError {
    match e {
        CoreError::Api { status, message } => CoreError::Api { status, message: friendly(&message) },
        CoreError::Http(err) => CoreError::Other(friendly(&err.to_string())),
        other => other,
    }
}

/// Entra con la sesión guardada; si caducó, la renueva y la guarda.
pub async fn connect(db: &LocalDb, anon_key: &str) -> Result<PortalConn> {
    let Some(sess) = db.load_auth_session()? else {
        return Err(CoreError::Other("Inicia sesión con tu cuenta del estudio.".into()));
    };
    let mut client = SupabaseClient::for_schwarck(anon_key);
    client.set_access_token(Some(sess.access_token.clone()));
    let user = match client.auth_user().await {
        Ok(u) => u,
        Err(e) if crate::sync::session_expired(&e) && !sess.refresh_token.is_empty() => {
            client.renew_saved_session(db).await.map_err(human)?;
            client.auth_user().await.map_err(human)?
        }
        Err(e) => return Err(human(e)),
    };
    let admin = user.get("app_metadata").and_then(|m| m.get("role")).and_then(Value::as_str) == Some("admin");
    Ok(PortalConn { email: str_of(&user, "email").to_string(), admin, client })
}

/// `linkedPortals`: los portales activos (con los datos que se cruzan con la ficha del cliente).
pub async fn linked_portals(c: &PortalConn) -> Result<Vec<PortalClient>> {
    let rows = c
        .client
        .rest_select("portal_clients", "select=id,name,crm_customer_id,crm_brand_id,archived,email,phone,address,website,accent,industry,logo_url,instagram&archived=eq.false")
        .await
        .map_err(human)?;
    Ok(rows.iter().map(PortalClient::from_row).collect())
}

/// `loadPortals`: todos los portales (archivados al final) y quién entra en cada uno.
pub async fn load_portals(c: &PortalConn) -> Result<(Vec<PortalClient>, Vec<Value>)> {
    let clients = c.client.rest_select("portal_clients", "select=*&order=archived.asc,name.asc").await.map_err(human)?;
    let members = c.client.rest_select("portal_members", "select=*&order=created_at.asc").await.map_err(human)?;
    Ok((clients.iter().map(PortalClient::from_row).collect(), members))
}

/// Lo que cuenta el Resumen.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub clients: Vec<PortalClient>,
    pub members: Vec<Value>,
    pub people: usize,
    pub unseen: usize,
    pub sent: usize,
    /// `None` si la tabla de reuniones no existe todavía.
    pub meetings: Option<usize>,
    pub ratings: Vec<Rating>,
    pub weeks: Vec<Week>,
}

impl Summary {
    pub fn active(&self) -> usize {
        self.clients.iter().filter(|x| !x.archived).count()
    }
    pub fn archived(&self) -> usize {
        self.clients.len() - self.active()
    }
    pub fn avg(&self) -> Option<f64> {
        (!self.ratings.is_empty()).then(|| self.ratings.iter().map(|r| r.avg).sum::<f64>() / self.ratings.len() as f64)
    }
    /// «Personas por portal»: (nombre, personas) de los activos.
    pub fn by_portal(&self) -> Vec<(String, usize)> {
        self.clients.iter().filter(|x| !x.archived).map(|x| (x.name.clone(), portal::people_in(&self.members, &x.id))).collect()
    }
}

pub async fn load_summary(c: &PortalConn, now_ms: i64) -> Result<Summary> {
    let cl = &c.client;
    let since = chrono::DateTime::from_timestamp_millis(now_ms - 56 * 86_400_000).map(|d| d.to_rfc3339()).unwrap_or_default();
    let since = rest_value(&since);
    let clients = cl.rest_select("portal_clients", "select=id,name,archived,accent").await.map_err(human)?;
    let members = cl.rest_select("portal_members", "select=user_id,client_id").await.map_err(human)?;
    let unseen = cl.rest_count("portal_submissions", "seen_at=is.null").await.unwrap_or(0);
    let sent = cl.rest_count("portal_tasks", "status=eq.submitted").await.unwrap_or(0);
    let meetings = cl.rest_count("portal_meetings", "status=eq.requested").await.ok();
    let ratings = cl.rest_select("portal_ratings", "select=client_id,month,score").await.unwrap_or_default();
    let subs = cl.rest_select("portal_submissions", &format!("select=created_at&created_at=gte.{since}")).await.unwrap_or_default();
    let tasks = cl.rest_select("portal_tasks", &format!("select=created_at,status&created_at=gte.{since}")).await.unwrap_or_default();
    Ok(Summary {
        people: members.iter().map(|m| str_of(m, "user_id")).collect::<HashSet<_>>().len(),
        clients: clients.iter().map(PortalClient::from_row).collect(),
        members,
        unseen,
        sent,
        meetings,
        ratings: portal::ratings_by_portal(&ratings),
        weeks: portal::activity_weeks(&subs, &tasks, now_ms),
    })
}

/// `clientAsks`, con las tareas de Negocio para saber qué ya tiene tarea.
pub async fn load_asks(c: &PortalConn, snap: &DashboardSnapshot) -> Result<Vec<Ask>> {
    let cl = &c.client;
    let portals = linked_portals(c).await?;
    let subs = cl
        .rest_select("portal_submissions", "select=id,client_id,kind,body,url,file_name,author,created_at&seen_at=is.null&order=created_at.desc&limit=40")
        .await
        .map_err(human)?;
    let tasks = cl.rest_select("portal_tasks", "select=id,client_id,title,client_note,submitted_at&status=eq.submitted&limit=40").await.map_err(human)?;
    let content = cl
        .rest_select(
            "portal_content",
            "select=id,client_id,title,client_verdict,client_note,client_verdict_name,client_verdict_at,origin,status,created_at&or=(client_verdict.in.(changes,rejected),and(origin.eq.client,status.eq.idea))&limit=40",
        )
        .await
        .map_err(human)?;
    let meetings = cl.rest_select("portal_meetings", "select=id,client_id,topic,notes,author,options,created_at&status=eq.requested&limit=40").await.unwrap_or_default();
    Ok(client_asks(&portals, &subs, &tasks, &content, &meetings, &snap.tasks))
}

/// `syncProjects`: los proyectos de cada cliente enlazado, y sus etapas completadas como hitos.
async fn sync_projects(c: &PortalConn, portals: &[PortalClient], snap: &DashboardSnapshot, today: &str) -> Result<(usize, usize)> {
    let linked: Vec<&PortalClient> = portals.iter().filter(|p| !p.crm_customer_id.is_empty()).collect();
    if linked.is_empty() {
        return Ok((0, 0));
    }
    let ids: Vec<&str> = linked.iter().map(|p| p.id.as_str()).collect();
    let rows = c.client.rest_select("portal_projects", &format!("select=*&client_id={}", rest_in(&ids))).await.map_err(human)?;
    let posts = c.client.rest_select("portal_posts", &format!("select=client_id,source&client_id={}&source=like.negocio:stage:*", rest_in(&ids))).await.map_err(human)?;
    let mut seen: HashSet<String> = posts.iter().map(|x| format!("{}|{}", str_of(x, "client_id"), str_of(x, "source"))).collect();
    let (mut projects, mut milestones) = (0, 0);
    let now = now_iso();
    let now_ms = chrono::Utc::now().timestamp_millis();
    for portal in linked {
        for p in snap.projects.iter().filter(|x| x.customer_id == portal.crm_customer_id) {
            let next = project_row(p, &snap.tasks, &snap.time_entries, &portal.id, today);
            let before = rows.iter().find(|r| str_of(r, "client_id") == portal.id && str_of(r, "crm_project_id") == p.id);
            if !before.is_some_and(|b| same_project(&next, b)) {
                c.client.rest_insert("portal_projects", &next, Some("client_id,crm_project_id")).await.map_err(human)?;
                projects += 1;
            }
            for post in stage_posts(p, &portal.id, &seen, &now, now_ms) {
                let source = str_of(&post, "source").to_string();
                if c.client.rest_insert("portal_posts", &post, None).await.is_ok() {
                    milestones += 1;
                }
                seen.insert(format!("{}|{source}", portal.id));
            }
        }
    }
    Ok((projects, milestones))
}

/// `syncDocs`: pagos, aperturas, firmas e importes de lo ya publicado.
async fn sync_docs(c: &PortalConn, snap: &DashboardSnapshot) -> Result<usize> {
    let rows = c.client.rest_select("portal_documents", "select=*").await.map_err(human)?;
    let mut changed = 0;
    for row in &rows {
        let Some(doc) = snap.docs.iter().find(|d| d.id == str_of(row, "crm_doc_id")) else { continue };
        let next = doc_row(doc, str_of(row, "client_id"));
        if let Some(patch) = doc_patch(&next, row) {
            c.client.rest_update("portal_documents", &format!("id=eq.{}", rest_value(str_of(row, "id"))), &patch).await.map_err(human)?;
            changed += 1;
        }
    }
    Ok(changed)
}

/// `syncCustomers`: rellena lo que falte a cada lado; lo que difiere lo decide la persona.
async fn sync_customers(c: &PortalConn, db: &LocalDb, portals: &[PortalClient], snap: &DashboardSnapshot) -> Result<(usize, usize, Vec<Differ>)> {
    let (mut to_portal, mut to_negocio, mut differ) = (0, 0, Vec::new());
    for portal in portals.iter().filter(|p| !p.crm_customer_id.is_empty()) {
        let Some(customer) = snap.customers.iter().find(|x| x.id == portal.crm_customer_id) else { continue };
        let s = customer_sync(customer, portal);
        if !s.to_portal.is_empty() {
            c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(&portal.id)), &Value::Object(s.to_portal.clone())).await.map_err(human)?;
            to_portal += 1;
        }
        if !s.to_negocio.is_empty() {
            let mut next = customer.clone();
            for (k, v) in &s.to_negocio {
                set_customer_field(&mut next, k, v);
            }
            db.save_customer(next)?;
            to_negocio += 1;
        }
        differ.extend(s.differ);
    }
    Ok((to_portal, to_negocio, differ))
}

/// `syncNow({ customers: true })`: proyectos, documentos y datos del cliente.
pub async fn sync_now(c: &PortalConn, db: &LocalDb, snap: &DashboardSnapshot, today: &str) -> Result<SyncReport> {
    if !c.admin {
        return Err(CoreError::Other("Conecta la cuenta del estudio.".into()));
    }
    let portals = linked_portals(c).await?;
    let (projects, milestones) = sync_projects(c, &portals, snap, today).await?;
    let docs = sync_docs(c, snap).await?;
    let (to_portal, to_negocio, differ) = sync_customers(c, db, &portals, snap).await?;
    let (mut posts_synced, mut media_synced) = (0usize, 0usize);
    for portal in &portals {
        if !portal.crm_brand_id.is_empty()
            && let Ok(rep) = sync_brand_to_portal(c, db, snap, &portal.id, &portal.crm_brand_id).await
        {
            posts_synced += rep.posts;
            media_synced += rep.media;
        }
    }
    Ok(SyncReport { projects, milestones, docs, to_portal, to_negocio, posts_synced, media_synced, differ })
}

/// `settleField`: deja el dato igual en los dos lados (el de Negocio o el de la app).
pub async fn settle_field(c: &PortalConn, db: &LocalDb, snap: &DashboardSnapshot, d: &Differ, from_negocio: bool) -> Result<()> {
    if from_negocio {
        let patch = json!({ d.field: d.negocio });
        c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(&d.portal_id)), &patch).await.map_err(human)?;
    } else {
        let Some(customer) = snap.customers.iter().find(|x| x.id == d.customer_id) else {
            return Err(CoreError::Other("Ese cliente ya no está en Negocio.".into()));
        };
        let mut next = customer.clone();
        set_customer_field(&mut next, d.field, &d.app);
        db.save_customer(next)?;
    }
    Ok(())
}

/// `sendWork`: lo elegido entra en el reporte de hoy del portal, sin repetir. Devuelve cuántas líneas.
pub async fn send_work(c: &PortalConn, customer_id: &str, items: &[WorkItem], day: &str) -> Result<usize> {
    let portals = linked_portals(c).await?;
    let Some(portal) = portal::portal_of_customer(&portals, customer_id) else {
        return Err(CoreError::Other("Este cliente no tiene portal enlazado.".into()));
    };
    let sources: Vec<&str> = items.iter().map(|it| it.source.as_str()).filter(|s| !s.is_empty()).collect();
    let have: Vec<String> = if sources.is_empty() {
        Vec::new()
    } else {
        c.client
            .rest_select("portal_work", &format!("select=source&client_id=eq.{}&source={}", rest_value(&portal.id), rest_in(&sources)))
            .await
            .map_err(human)?
            .iter()
            .map(|r| str_of(r, "source").to_string())
            .collect()
    };
    let rows = work_rows(&portal.id, items, &have, day, &now_iso());
    if rows.is_empty() {
        return Ok(0);
    }
    c.client.rest_insert("portal_work", &Value::Array(rows.clone()), None).await.map_err(human)?;
    Ok(rows.len())
}

/// Archivar o reactivar un portal.
pub async fn set_archived(c: &PortalConn, id: &str, archived: bool) -> Result<()> {
    c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(id)), &json!({ "archived": archived })).await.map_err(human)
}

/// Borra un portal con todo lo suyo (la base borra en cascada).
pub async fn delete_portal(c: &PortalConn, id: &str) -> Result<()> {
    c.client.rest_delete("portal_clients", &format!("id=eq.{}", rest_value(id))).await.map_err(human)
}

/* ── MCP de Negocio (F11): Claude y el calendario de las marcas ────────── */

/// Si el estudio tiene dirección para Claude: `{ active, created_at, last_used_at }` o nada.
pub async fn negocio_mcp_status(c: &PortalConn) -> Result<Option<Value>> {
    let v = c.client.rest_rpc("negocio_mcp_status", &json!({})).await.map_err(human)?;
    Ok(v.is_object().then_some(v))
}

/// «Crear la dirección» (o cambiarla): la anterior deja de valer. Solo se ve ahora.
pub async fn negocio_mcp_issue(c: &PortalConn) -> Result<String> {
    let v = c.client.rest_rpc("negocio_mcp_issue", &json!({})).await.map_err(human)?;
    let token = v.as_str().unwrap_or_default();
    if token.is_empty() {
        return Err(CoreError::Other("La base no devolvió la dirección.".into()));
    }
    Ok(portal::negocio_mcp_url(token))
}

pub async fn negocio_mcp_revoke(c: &PortalConn) -> Result<()> {
    c.client.rest_rpc("negocio_mcp_revoke", &json!({})).await.map_err(human)?;
    Ok(())
}

/* ── Conversaciones (el chat de la app: `portal_comments`) ─────────────── */

/// Lo que se carga para Conversaciones: los mensajes (los 1000 más nuevos), hasta dónde leyó el
/// estudio cada hilo, el título de cada cosa comentada y el nombre de cada portal.
#[derive(Debug, Clone, Default)]
pub struct ChatData {
    pub msgs: Vec<portal::ChatMsg>,
    pub reads: HashMap<(String, String), String>,
    pub titles: HashMap<String, String>,
    pub portal_names: HashMap<String, String>,
}

impl ChatData {
    pub fn threads(&self) -> Vec<portal::ChatThread> {
        portal::group_threads(&self.msgs, &self.reads, &self.titles, &self.portal_names)
    }
}

pub async fn load_chat(c: &PortalConn) -> Result<ChatData> {
    let rows = c
        .client
        .rest_select("portal_comments", "select=id,client_id,target,target_id,author,from_studio,body,created_at,attachments&order=created_at.desc&limit=1000")
        .await
        .map_err(human)?;
    let msgs: Vec<portal::ChatMsg> = rows.iter().map(portal::ChatMsg::from_row).collect();
    let mut reads = HashMap::new();
    for r in c.client.rest_select("portal_chat_reads", "select=client_id,thread,read_at&from_studio=eq.true").await.map_err(human)? {
        let key = (str_of(&r, "client_id").to_string(), str_of(&r, "thread").to_string());
        let at = str_of(&r, "read_at").to_string();
        if reads.get(&key).is_none_or(|prev: &String| at > *prev) {
            reads.insert(key, at);
        }
    }
    // El título de lo comentado, una consulta por tabla.
    let mut titles = HashMap::new();
    for (target, table, col) in [("content", "portal_content", "title"), ("task", "portal_tasks", "title"), ("post", "portal_posts", "title"), ("work", "portal_work", "title"), ("meeting", "portal_meetings", "topic")] {
        let mut ids: Vec<&str> = msgs.iter().filter(|m| m.target == target).map(|m| m.target_id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            continue;
        }
        for chunk in ids.chunks(100) {
            let found = c.client.rest_select(table, &format!("select=id,{col}&id={}", rest_in(chunk))).await.map_err(human)?;
            for f in found {
                titles.insert(str_of(&f, "id").to_string(), str_of(&f, col).to_string());
            }
        }
    }
    let portal_names = c.client.rest_select("portal_clients", "select=id,name").await.map_err(human)?.iter().map(|r| (str_of(r, "id").to_string(), str_of(r, "name").to_string())).collect();
    Ok(ChatData { msgs, reads, titles, portal_names })
}

/// Contestar como estudio en una conversación (al cliente le llega el aviso, como desde la app).
pub async fn send_comment(c: &PortalConn, client_id: &str, target: &str, target_id: &str, body: &str, author: &str) -> Result<portal::ChatMsg> {
    let text = body.trim();
    if text.is_empty() {
        return Err(CoreError::Other("Escribe el mensaje.".into()));
    }
    let row = json!({
        "client_id": client_id,
        "target": target,
        "target_id": target_id,
        "body": text.chars().take(4000).collect::<String>(),
        "from_studio": true,
        "author": author.chars().take(120).collect::<String>(),
    });
    let saved = c.client.rest_insert("portal_comments", &row, None).await.map_err(human)?;
    saved.first().map(portal::ChatMsg::from_row).ok_or_else(|| CoreError::Other("La base no devolvió el mensaje.".into()))
}

/// La fila de un mensaje con fotos. La base no admite un mensaje vacío: sin texto lleva «Foto
/// adjunta», como el teléfono.
fn photos_row(client_id: &str, target: &str, target_id: &str, body: &str, author: &str, files: &[(String, String, String)]) -> Value {
    let attachments: Vec<Value> = files.iter().map(|(path, name, mime)| json!({ "path": path, "name": name, "mime": mime })).collect();
    let text = match body.trim() {
        "" if files.len() > 1 => "Fotos adjuntas",
        "" => "Foto adjunta",
        t => t,
    };
    json!({
        "client_id": client_id,
        "target": target,
        "target_id": target_id,
        "body": text.chars().take(4000).collect::<String>(),
        "from_studio": true,
        "author": author.chars().take(120).collect::<String>(),
        "attachments": attachments,
    })
}

/// Un mensaje del estudio con fotos (`attachments` como las del teléfono: `{ path, name, mime }`).
pub async fn send_photos(c: &PortalConn, client_id: &str, target: &str, target_id: &str, body: &str, author: &str, files: &[(String, String, String)]) -> Result<portal::ChatMsg> {
    let row = photos_row(client_id, target, target_id, body, author, files);
    let saved = c.client.rest_insert("portal_comments", &row, None).await.map_err(human)?;
    saved.first().map(portal::ChatMsg::from_row).ok_or_else(|| CoreError::Other("La base no devolvió el mensaje.".into()))
}

/// Comparte un archivo ya subido al bucket `portal` como recurso del cliente (sale en Recursos de
/// su app, con aviso).
pub async fn share_resource(c: &PortalConn, client_id: &str, title: &str, path: &str, file_name: &str, size: u64, mime: &str) -> Result<Value> {
    let row = json!({
        "client_id": client_id,
        "title": title.chars().take(160).collect::<String>(),
        "kind": portal::resource_kind(mime),
        "category": "Del chat",
        "storage_path": path,
        "file_name": file_name,
        "size": size,
        "mime": mime,
        "origin": "studio",
        "notify": true,
    });
    let rows = c.client.rest_insert("portal_resources", &row, None).await.map_err(human)?;
    rows.into_iter().next().ok_or_else(|| CoreError::Other("La base no devolvió el recurso.".into()))
}

/// «Visto»: hasta dónde leyó el estudio un hilo (el cliente lo ve en su app).
pub async fn mark_chat_read(c: &PortalConn, client_id: &str, thread: &str, at: &str) -> Result<()> {
    let row = json!({ "client_id": client_id, "thread": thread, "from_studio": true, "read_at": at });
    c.client.rest_insert("portal_chat_reads", &row, Some("user_id,client_id,thread")).await.map_err(human)?;
    Ok(())
}

/* ── Documentos en la app del cliente (`PortalPublish`) ──────────────────── */

/// Cómo está un documento en la app de su cliente.
#[derive(Debug, Clone, PartialEq)]
pub enum DocPortal {
    /// La sesión no es la del estudio: no se puede publicar.
    NoStudio,
    /// Su cliente no tiene portal.
    NoPortal,
    /// El portal de su cliente y si el documento ya está publicado allí.
    Ready { portal_id: String, portal_name: String, published: bool },
}

/// `load` de `PortalPublish`: la cuenta, el portal del cliente y si ya está en él.
pub async fn doc_portal(c: &PortalConn, customer_id: &str, doc_id: &str) -> Result<DocPortal> {
    if !c.admin {
        return Ok(DocPortal::NoStudio);
    }
    let portals = linked_portals(c).await?;
    let Some(portal) = portals.iter().find(|p| !customer_id.is_empty() && p.crm_customer_id == customer_id) else {
        return Ok(DocPortal::NoPortal);
    };
    let rows = c.client.rest_select("portal_documents", &format!("select=id&crm_doc_id=eq.{}", rest_value(doc_id))).await.map_err(human)?;
    Ok(DocPortal::Ready { portal_id: portal.id.clone(), portal_name: portal.name.clone(), published: !rows.is_empty() })
}

/// `publishDoc`: publica (o pone al día) el documento en el portal de su cliente, con aviso.
/// El enlace público lo pone quien llama (la hoja tiene que llevarlo ya).
pub async fn publish_doc(c: &PortalConn, doc: &DocRecord, client_id: &str) -> Result<()> {
    if doc.number.trim().is_empty() {
        return Err(CoreError::Other("Guárdalo primero: necesita número.".into()));
    }
    let mut row = doc_row(doc, client_id);
    row["notify"] = json!(true);
    c.client.rest_insert("portal_documents", &row, Some("client_id,crm_doc_id")).await.map_err(human)?;
    Ok(())
}

/// `unpublishDoc`: el cliente deja de verlo en su app.
pub async fn unpublish_doc(c: &PortalConn, doc_id: &str) -> Result<()> {
    c.client.rest_delete("portal_documents", &format!("crm_doc_id=eq.{}", rest_value(doc_id))).await.map_err(human)
}

/* ── Accesos ──────────────────────────────────────────────────────────── */

/// `fn(action, body)`: la función `portal` con la sesión del estudio.
async fn portal_fn(c: &PortalConn, action: &str, mut body: Value) -> Result<Value> {
    if !c.admin {
        return Err(CoreError::Other("Conecta la cuenta del estudio.".into()));
    }
    if let Some(o) = body.as_object_mut() {
        o.insert("action".into(), json!(action));
    }
    c.client.function_call("portal", &body).await.map_err(human)
}

/// `Accesos`: los portales, sus membresías y todas las cuentas.
pub async fn load_access(c: &PortalConn) -> Result<(Vec<PortalClient>, Vec<Value>, Vec<PortalUser>)> {
    let (clients, members) = load_portals(c).await?;
    let users = portal_fn(c, "users", json!({})).await?;
    let users = users.get("users").and_then(Value::as_array).map(|l| l.iter().map(PortalUser::from_row).collect()).unwrap_or_default();
    Ok((clients, members, users))
}

/// «Cuenta del estudio (entra en todo)».
pub async fn set_studio(c: &PortalConn, user_id: &str, on: bool) -> Result<()> {
    portal_fn(c, "set_studio", json!({"user_id": user_id, "studio": on})).await.map(|_| ())
}

/// El rol de una cuenta en un portal.
pub async fn set_member_role(c: &PortalConn, client_id: &str, user_id: &str, role: &str) -> Result<()> {
    let q = format!("client_id=eq.{}&user_id=eq.{}", rest_value(client_id), rest_value(user_id));
    c.client.rest_update("portal_members", &q, &json!({"role": role})).await.map_err(human)
}

/// «Añadir» una cuenta a un portal con su rol.
pub async fn add_member(c: &PortalConn, client_id: &str, u: &PortalUser, role: &str) -> Result<()> {
    let row = json!({"client_id": client_id, "user_id": u.id, "email": u.email, "name": u.name, "role": role});
    c.client.rest_insert("portal_members", &row, None).await.map(|_| ()).map_err(human)
}

/// «Quitar de este portal».
pub async fn remove_member(c: &PortalConn, client_id: &str, user_id: &str) -> Result<()> {
    let q = format!("client_id=eq.{}&user_id=eq.{}", rest_value(client_id), rest_value(user_id));
    c.client.rest_delete("portal_members", &q).await.map_err(human)
}

/// «Nueva contraseña»: la anterior deja de valer; devuelve la nueva para enseñarla una vez.
pub async fn new_password(c: &PortalConn, user_id: &str) -> Result<String> {
    let r = portal_fn(c, "password", json!({"user_id": user_id})).await?;
    Ok(str_of(&r, "password").to_string())
}

/// «Copiar enlace de acceso»: entra sin contraseña una vez y caduca en una hora.
pub async fn access_link(c: &PortalConn, email: &str) -> Result<String> {
    let redirect = format!("{}/cliente-nuevo/", crate::share::SHARE_ORIGIN);
    let r = portal_fn(c, "link", json!({"email": email, "redirect_to": redirect})).await?;
    Ok(str_of(&r, "link").to_string())
}

/// «Borrar cuenta»: pierde el acceso a todos los portales.
pub async fn delete_user(c: &PortalConn, user_id: &str) -> Result<()> {
    portal_fn(c, "delete_user", json!({"user_id": user_id})).await.map(|_| ())
}

/* ── Identidad ────────────────────────────────────────────────────────── */

/// «Guardar» en Identidad: nombre, color, bienvenida, logo y `brand` del portal.
pub async fn save_identity(c: &PortalConn, client_id: &str, id: &portal::Identity) -> Result<()> {
    if id.name.trim().is_empty() {
        return Err(CoreError::Other("El portal necesita un nombre.".into()));
    }
    c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(client_id)), &id.patch()).await.map_err(human)
}

/* ── Permisos ─────────────────────────────────────────────────────────── */

/// «Guardar» en los permisos de un portal (las secciones ocultas pasan a `perms`).
pub async fn save_portal_perms(c: &PortalConn, client_id: &str, d: &portal::PermDraft) -> Result<()> {
    let body = json!({"perms": portal::draft_json(d), "hidden": []});
    c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(client_id)), &body).await.map_err(human)
}

/// «Guardar» en los permisos de una persona en un portal: su rol y sus excepciones.
pub async fn save_member_perms(c: &PortalConn, client_id: &str, user_id: &str, d: &portal::PermDraft, role: &str) -> Result<()> {
    let q = format!("client_id=eq.{}&user_id=eq.{}", rest_value(client_id), rest_value(user_id));
    let body = json!({"perms": portal::draft_json(d), "role": role, "hidden": []});
    c.client.rest_update("portal_members", &q, &body).await.map_err(human)
}

/* ── Nuevo portal y cuentas ───────────────────────────────────────────── */

/// Resultado de transferir una marca y su calendario (`crm_posts`) a un portal (`portal_content`).
#[derive(Debug, Clone, Default)]
pub struct BrandSyncReport {
    pub identity_updated: bool,
    pub posts: usize,
    pub media: usize,
}

impl BrandSyncReport {
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.identity_updated {
            parts.push("datos de marca".to_string());
        }
        if self.posts > 0 {
            parts.push(portal::plural(self.posts, "publicación", "publicaciones"));
        }
        if self.media > 0 {
            parts.push(portal::plural(self.media, "imagen", "imágenes"));
        }
        if parts.is_empty() {
            "El calendario y la marca ya estaban al día.".into()
        } else {
            format!("Sincronizado: {}.", parts.join(" · "))
        }
    }
}

fn map_crm_status(s: &str) -> &'static str {
    match s {
        "guion" | "diseno" => "production",
        "aprobado" => "approved",
        "programado" => "scheduled",
        "publicado" => "published",
        _ => "idea",
    }
}

fn map_crm_format(f: &str) -> &'static str {
    match f {
        "carrusel" => "carrusel",
        "reel" => "reel",
        "historia" => "historia",
        "video" => "video",
        _ => "post",
    }
}

fn map_crm_funnel(r: &str) -> Option<&'static str> {
    match r {
        "tof" => Some("atraccion"),
        "mof" => Some("autoridad"),
        "bof" => Some("conversion"),
        "com" => Some("comunidad"),
        _ => None,
    }
}

fn clean_post_key(title: &str) -> String {
    let t = title.trim().to_lowercase();
    for pfx in ["reel · ", "post · ", "carrusel · ", "historia · ", "video · "] {
        if let Some(rest) = t.strip_prefix(pfx) {
            return rest.trim().to_string();
        }
    }
    t
}

fn is_valid_iso_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn is_valid_hhmm(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 5 && b[2] == b':' && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[3].is_ascii_digit() && b[4].is_ascii_digit()
}

/// Copia una imagen de `storage://negocio/...` (o local) al bucket privado `portal` en `dest_stem.<ext>`
/// para que la APK del cliente pueda firmarla con `createSignedUrl` bajo `{portal_id}/...`.
async fn mirror_uri_to_portal(c: &PortalConn, db: &LocalDb, uri: &str, dest_stem: &str) -> Option<String> {
    let u = uri.trim();
    if u.is_empty() {
        return None;
    }
    if u.starts_with("https://") || u.starts_with("http://") {
        return Some(u.to_string());
    }
    let (bucket, path) = crate::storage::parse_uri(u)?;
    if bucket == portal::PORTAL_BUCKET {
        return Some(path.to_string());
    }
    let ext = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "heic" | "mp4" | "mov" | "webm"))
        .unwrap_or_else(|| "jpg".to_string());
    let dest = format!("{dest_stem}.{ext}");
    let mime = crate::storage::mime_for_name(&dest);
    let local_bytes = crate::storage::find_by_location(db, bucket, path)
        .map(|f| crate::storage::local_path(&crate::storage::media_dir(), &f))
        .and_then(|p| std::fs::read(p).ok());
    let bytes = match local_bytes {
        Some(b) if !b.is_empty() => b,
        _ => c.client.download_object(bucket, path).await.ok()?,
    };
    if bytes.is_empty() {
        return None;
    }
    c.client.upload_object(portal::PORTAL_BUCKET, &dest, bytes, mime, true).await.ok()?;
    Some(dest)
}

/// Recoge todas las URIs visuales de una publicación (`assetUrl` + posibles `assets`/`images`/`gallery`).
fn post_media_uris(post: &crate::models::Post) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |raw: &str| {
        let s = raw.trim();
        if !s.is_empty() && !out.iter().any(|x| x == s) {
            out.push(s.to_string());
        }
    };
    push(&post.asset_url);
    for key in ["assets", "images", "gallery", "media"] {
        if let Some(arr) = post.extra.get(key).and_then(Value::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    push(s);
                } else if let Some(obj) = item.as_object() {
                    for f in ["url", "uri", "path", "src", "image", "assetUrl"] {
                        if let Some(s) = obj.get(f).and_then(Value::as_str) {
                            push(s);
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Transfiere la identidad de `brand_id` (color, Instagram, web, sector, logo) y TODAS sus
/// publicaciones (`crm_posts`) + imágenes al portal `portal_id` (`portal_content` + bucket `portal`).
/// Idempotente: no duplica filas ni vuelve a subir imágenes ya alojadas en `{portal_id}/`.
pub async fn sync_brand_to_portal(
    c: &PortalConn,
    db: &LocalDb,
    snap: &DashboardSnapshot,
    portal_id: &str,
    brand_id: &str,
) -> Result<BrandSyncReport> {
    if !c.admin || portal_id.is_empty() || brand_id.is_empty() {
        return Ok(BrandSyncReport::default());
    }
    let Some(brand) = snap.brands.iter().find(|b| b.id == brand_id) else {
        return Ok(BrandSyncReport::default());
    };
    let mut rep = BrandSyncReport::default();

    // 1. Identidad básica + logo de marca -> portal_clients (solo rellena lo vacío o por defecto).
    if let Ok(found) = c.client.rest_select("portal_clients", &format!("select=id,accent,instagram,website,industry,logo_url,crm_brand_id&id=eq.{}", rest_value(portal_id))).await
        && let Some(cur) = found.first()
    {
        let mut patch = serde_json::Map::new();
        if str_of(cur, "crm_brand_id").is_empty() {
            patch.insert("crm_brand_id".into(), json!(brand_id));
        }
        let cur_accent = str_of(cur, "accent");
        let want_accent = brand.colors.secondary.trim();
        if want_accent.starts_with('#') && want_accent.len() == 7 && (cur_accent.is_empty() || cur_accent.eq_ignore_ascii_case("#00b8d4")) {
            patch.insert("accent".into(), json!(want_accent.to_ascii_lowercase()));
        }
        if str_of(cur, "instagram").is_empty() && !brand.handle.trim().is_empty() {
            patch.insert("instagram".into(), json!(brand.handle.trim()));
        }
        if str_of(cur, "website").is_empty() && !brand.link.trim().is_empty() {
            patch.insert("website".into(), json!(brand.link.trim()));
        }
        if str_of(cur, "industry").is_empty() && !brand.industry.trim().is_empty() {
            patch.insert("industry".into(), json!(brand.industry.trim()));
        }
        if str_of(cur, "logo_url").is_empty() && !brand.logo.trim().is_empty()
            && let Some(logo_path) = mirror_uri_to_portal(c, db, &brand.logo, &format!("{portal_id}/marca/logo")).await
        {
            patch.insert("logo_url".into(), json!(logo_path));
            rep.media += 1;
        }
        if !patch.is_empty()
            && c.client.rest_update("portal_clients", &format!("id=eq.{}", rest_value(portal_id)), &Value::Object(patch)).await.is_ok()
        {
            rep.identity_updated = true;
        }
    }

    // 2. Publicaciones existentes de la marca -> portal_content (sin duplicar ni disparar push).
    let existing = c
        .client
        .rest_select(
            "portal_content",
            &format!("select=id,crm_post_id,title,date,image_url,assets,status&client_id=eq.{}&deleted_at=is.null", rest_value(portal_id)),
        )
        .await
        .map_err(human)?;
    let mut by_crm: HashMap<String, &Value> = HashMap::new();
    let mut by_key: HashMap<(String, String), &Value> = HashMap::new();
    for r in &existing {
        let cid = str_of(r, "crm_post_id");
        if !cid.is_empty() {
            by_crm.insert(cid.to_string(), r);
        }
        by_key.insert((str_of(r, "date").chars().take(10).collect(), clean_post_key(str_of(r, "title"))), r);
    }

    let safe_id = |s: &str| -> String {
        s.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' }).take(48).collect()
    };

    for post in snap.posts.iter().filter(|p| p.brand_id == brand_id) {
        if !is_valid_iso_date(post.date.trim()) {
            continue;
        }
        let date = post.date.trim().to_string();
        let title: String = {
            let t = post.title.trim();
            if t.is_empty() { "Sin título".into() } else { t.chars().take(200).collect() }
        };
        let matched = by_crm.get(&post.id).copied().or_else(|| by_key.get(&(date.clone(), clean_post_key(&title))).copied());
        let uris = post_media_uris(post);
        let prefix = format!("{portal_id}/");

        if let Some(row) = matched {
            let pid = str_of(row, "id").to_string();
            let mut patch = serde_json::Map::new();
            if str_of(row, "crm_post_id").is_empty() {
                patch.insert("crm_post_id".into(), json!(post.id));
            }
            let cur_img = str_of(row, "image_url");
            let cur_assets_len = row.get("assets").and_then(Value::as_array).map_or(0, Vec::len);
            let needs_media = !uris.is_empty() && (cur_img.is_empty() || !cur_img.starts_with(&prefix) || (uris.len() > 1 && cur_assets_len < uris.len()));
            if needs_media {
                let mut uploaded: Vec<Value> = Vec::new();
                for (idx, u) in uris.iter().enumerate() {
                    let stem = format!("{portal_id}/contenido/{}-{idx}", safe_id(&post.id));
                    if let Some(dest) = mirror_uri_to_portal(c, db, u, &stem).await {
                        let is_vid = dest.ends_with(".mp4") || dest.ends_with(".mov") || dest.ends_with(".webm");
                        uploaded.push(json!({ "path": dest, "kind": if is_vid { "video" } else { "image" }, "order": idx }));
                        rep.media += 1;
                    }
                }
                if let Some(first_path) = uploaded.first().and_then(|v| v.get("path")).and_then(Value::as_str) {
                    patch.insert("image_url".into(), json!(first_path));
                }
                if !uploaded.is_empty() {
                    patch.insert("assets".into(), Value::Array(uploaded));
                }
            }
            if !patch.is_empty() {
                let _ = c.client.rest_update("portal_content", &format!("id=eq.{}", rest_value(&pid)), &Value::Object(patch)).await;
            }
            continue;
        }

        // Insertar nueva fila en portal_content.
        let mut uploaded: Vec<Value> = Vec::new();
        for (idx, u) in uris.iter().enumerate() {
            let stem = format!("{portal_id}/contenido/{}-{idx}", safe_id(&post.id));
            if let Some(dest) = mirror_uri_to_portal(c, db, u, &stem).await {
                let is_vid = dest.ends_with(".mp4") || dest.ends_with(".mov") || dest.ends_with(".webm");
                uploaded.push(json!({ "path": dest, "kind": if is_vid { "video" } else { "image" }, "order": idx }));
                rep.media += 1;
            }
        }
        let camp_name = if post.campaign_id.is_empty() {
            None
        } else {
            snap.campaigns.iter().find(|cp| cp.id == post.campaign_id).map(|cp| cp.name.chars().take(120).collect::<String>())
        };
        let mut body = json!({
            "client_id": portal_id,
            "crm_post_id": post.id,
            "title": title,
            "date": date,
            "channel": "instagram",
            "channels": ["instagram"],
            "format": map_crm_format(&post.format),
            "status": map_crm_status(&post.status),
            "notify": false,
            "origin": "studio",
        });
        let obj = body.as_object_mut().expect("object");
        if is_valid_hhmm(post.time.trim()) {
            obj.insert("time".into(), json!(post.time.trim()));
        }
        if let Some(f) = map_crm_funnel(&post.role) {
            obj.insert("funnel".into(), json!(f));
        }
        if !post.pillar.trim().is_empty() {
            obj.insert("pillar".into(), json!(post.pillar.trim().chars().take(80).collect::<String>()));
        }
        if !post.copy_ig.trim().is_empty() {
            obj.insert("caption".into(), json!(post.copy_ig.chars().take(5000).collect::<String>()));
        }
        if !post.hashtags.trim().is_empty() {
            obj.insert("hashtags".into(), json!(post.hashtags.chars().take(1000).collect::<String>()));
        }
        if !post.visual_script.trim().is_empty() {
            obj.insert("script".into(), json!(post.visual_script.chars().take(8000).collect::<String>()));
        }
        if !post.notes.trim().is_empty() {
            obj.insert("notes".into(), json!(post.notes.chars().take(5000).collect::<String>()));
        }
        let link = post.url.trim();
        if link.starts_with("https://") || link.starts_with("http://") {
            obj.insert("link".into(), json!(link.chars().take(500).collect::<String>()));
        }
        if let Some(cn) = camp_name {
            obj.insert("campaign".into(), json!(cn));
        }
        if let Some(first_path) = uploaded.first().and_then(|v| v.get("path")).and_then(Value::as_str) {
            obj.insert("image_url".into(), json!(first_path));
        }
        if !uploaded.is_empty() {
            obj.insert("assets".into(), Value::Array(uploaded));
        }
        if c.client.rest_insert("portal_content", &body, None).await.is_ok() {
            rep.posts += 1;
        }
    }
    Ok(rep)
}

/// Publica un avance de tarea o proyecto en `portal_posts` para notificar al cliente en su APK.
/// Usa `notify: true` (y opcionalmente `notify_at` ISO-8601 para avisos programados por `pg_cron`).
pub async fn send_task_progress(
    c: &PortalConn,
    customer_id: &str,
    title: &str,
    body: &str,
    notify: bool,
    notify_at: Option<&str>,
    source: &str,
) -> Result<String> {
    if !c.admin {
        return Err(CoreError::Other("Conecta la cuenta del estudio.".into()));
    }
    let portals = linked_portals(c).await?;
    let Some(portal) = portal::portal_of_customer(&portals, customer_id) else {
        return Err(CoreError::Other("Este cliente no tiene portal enlazado.".into()));
    };
    let mut row = json!({
        "client_id": portal.id,
        "title": title.trim().chars().take(180).collect::<String>(),
        "body": body.trim().chars().take(4000).collect::<String>(),
        "kind": "update",
        "notify": notify,
        "origin": "studio",
        "occurred_at": now_iso(),
        "source": source,
    });
    if let Some(at) = notify_at.filter(|s| !s.trim().is_empty()) {
        row["notify_at"] = json!(at.trim());
    }
    c.client.rest_insert("portal_posts", &row, None).await.map_err(human)?;
    Ok(portal.name.clone())
}

/// Crea la fila de `portal_clients` y devuelve la que guardó la base.
pub async fn create_portal(c: &PortalConn, row: &Value) -> Result<Value> {
    let rows = c.client.rest_insert("portal_clients", row, None).await.map_err(human)?;
    rows.into_iter().next().ok_or_else(|| CoreError::Other("La base no devolvió el portal creado.".into()))
}

/// `create_user` de la función `portal`: la cuenta (o la que ya había con ese correo) y sus portales.
/// Devuelve `{ user, members, password }`; `password` solo viene si se creó o se cambió.
pub async fn create_user(c: &PortalConn, body: Value) -> Result<Value> {
    portal_fn(c, "create_user", body).await
}

/* ── Claude y el calendario ───────────────────────────────────────────── */

/// `mcp_status`: si el portal tiene la dirección del conector (y desde cuándo, y su último uso).
pub async fn mcp_status(c: &PortalConn, client_id: &str) -> Result<Option<Value>> {
    let r = portal_fn(c, "mcp_status", json!({"client_id": client_id})).await?;
    Ok(r.get("status").filter(|v| v.is_object()).cloned())
}

/// `mcp_key`: una dirección nueva (la anterior deja de valer). Solo se ve ahora.
pub async fn mcp_key(c: &PortalConn, client_id: &str) -> Result<String> {
    let r = portal_fn(c, "mcp_key", json!({"client_id": client_id})).await?;
    Ok(str_of(&r, "url").to_string())
}

/// `mcp_revoke`: «Desconectar».
pub async fn mcp_revoke(c: &PortalConn, client_id: &str) -> Result<()> {
    portal_fn(c, "mcp_revoke", json!({"client_id": client_id})).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_without_text_still_has_a_body() {
        let one = [("c1/chat/estudio/a.jpg".to_string(), "a.jpg".to_string(), "image/jpeg".to_string())];
        let row = photos_row("c1", "portal", "c1", "  ", "Estudio", &one);
        assert_eq!(row["body"], "Foto adjunta");
        assert_eq!(row["attachments"][0]["path"], "c1/chat/estudio/a.jpg");
        let two = [one[0].clone(), one[0].clone()];
        assert_eq!(photos_row("c1", "portal", "c1", "", "Estudio", &two)["body"], "Fotos adjuntas");
        assert_eq!(photos_row("c1", "portal", "c1", " Mira esto ", "Estudio", &one)["body"], "Mira esto");
    }
}
