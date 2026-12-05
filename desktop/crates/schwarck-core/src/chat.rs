//! Fase 4 — Cápsula F5: Chat v3 (Voz, Reply, búsqueda FTS5 en SQLite y Mensaje -> Tarea).

use crate::Result;
use crate::db::LocalDb;
use crate::models::{Task, gen_crm_id, now_iso, today_iso};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub client_id: String,
    pub author: String,
    pub body: String,
    pub reply_to_id: Option<String>,
    pub audio_path: Option<String>,
    pub duration_ms: Option<i64>,
    pub converted_task_id: Option<String>,
    pub created_at: String,
}

impl LocalDb {
    /// Guarda un mensaje de Chat v3 e indexa su contenido en `chat_messages_fts` (FTS5) en la misma transacción.
    pub fn save_chat_message(&self, mut msg: ChatMessage) -> Result<ChatMessage> {
        if msg.id.is_empty() {
            msg.id = gen_crm_id("msg");
        }
        if msg.created_at.is_empty() {
            msg.created_at = now_iso();
        }
        let mut conn = self.conn().lock().expect("sqlite lock poisoned");
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO chat_messages (id, client_id, author, body, reply_to_id, audio_path, duration_ms, converted_task_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               body = excluded.body,
               reply_to_id = excluded.reply_to_id,
               audio_path = excluded.audio_path,
               duration_ms = excluded.duration_ms,
               converted_task_id = excluded.converted_task_id",
            params![
                msg.id,
                msg.client_id,
                msg.author,
                msg.body,
                msg.reply_to_id,
                msg.audio_path,
                msg.duration_ms,
                msg.converted_task_id,
                msg.created_at
            ],
        )?;
        tx.execute("DELETE FROM chat_messages_fts WHERE id = ?1", params![msg.id])?;
        tx.execute(
            "INSERT INTO chat_messages_fts (id, author, body) VALUES (?1, ?2, ?3)",
            params![msg.id, msg.author, msg.body],
        )?;
        tx.commit()?;
        Ok(msg)
    }

    pub fn list_chat_messages(&self) -> Result<Vec<ChatMessage>> {
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, client_id, author, body, reply_to_id, audio_path, duration_ms, converted_task_id, created_at
             FROM chat_messages ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_chat)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Búsqueda instantánea offline vía SQLite FTS5 (`chat_messages_fts`).
    pub fn search_chat_fts(&self, query: &str) -> Result<Vec<ChatMessage>> {
        let cleaned = query.trim();
        if cleaned.is_empty() {
            return self.list_chat_messages();
        }
        let fts_query = format!("\"{}\"*", cleaned.replace('"', ""));
        let conn = self.conn().lock().expect("sqlite lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT m.id, m.client_id, m.author, m.body, m.reply_to_id, m.audio_path, m.duration_ms, m.converted_task_id, m.created_at
             FROM chat_messages_fts f
             JOIN chat_messages m ON m.id = f.id
             WHERE chat_messages_fts MATCH ?1
             ORDER BY m.created_at DESC",
        )?;
        let rows = stmt.query_map(params![fts_query], row_to_chat)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Convierte un mensaje de chat en una tarea operativa en `crm_tasks` (1 clic) y enlaza `converted_task_id`.
    pub fn convert_message_to_task(&self, msg_id: &str) -> Result<Option<Task>> {
        let msgs = self.list_chat_messages()?;
        let Some(mut msg) = msgs.into_iter().find(|m| m.id == msg_id) else {
            return Ok(None);
        };
        let prj_id = self
            .list_projects()?
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let title = if msg.body.trim().is_empty() {
            format!("Revisar nota de voz de {}", msg.author)
        } else {
            let trimmed: String = msg.body.chars().take(72).collect();
            format!("Chat ({}): {trimmed}", msg.author)
        };
        let task = self.save_task(Task {
            project_id: prj_id,
            title,
            status: "todo".into(),
            priority: "high".into(),
            due_date: today_iso(),
            ..Default::default()
        })?;
        msg.converted_task_id = Some(task.id.clone());
        self.save_chat_message(msg)?;
        Ok(Some(task))
    }

    pub fn seed_demo_chat_if_empty(&self) -> Result<bool> {
        if !self.list_chat_messages()?.is_empty() {
            return Ok(false);
        }
        let m1 = self.save_chat_message(ChatMessage {
            id: "m_demo_chat_1".into(),
            client_id: "m_demo_cus_1".into(),
            author: "Elena Rojas (Café Ávila)".into(),
            body: "Aprobamos el logo final; por favor ajusten el botón de pago en bolívares.".into(),
            ..Default::default()
        })?;
        self.save_chat_message(ChatMessage {
            id: "m_demo_chat_2".into(),
            client_id: "m_demo_cus_1".into(),
            author: "Schwarck Estudio".into(),
            body: "Recibido Elena, lo incluimos hoy en el sprint y subimos preview.".into(),
            reply_to_id: Some(m1.id),
            ..Default::default()
        })?;
        self.save_chat_message(ChatMessage {
            id: "m_demo_chat_3".into(),
            client_id: "m_demo_cus_2".into(),
            author: "Carlos Mendoza (Sonrisa+)".into(),
            body: "Nota de voz con detalles de la campaña de ortodoncia".into(),
            audio_path: Some("portal/m_demo_cus_2/voz_campana.m4a".into()),
            duration_ms: Some(18_400),
            ..Default::default()
        })?;
        Ok(true)
    }
}

fn row_to_chat(r: &rusqlite::Row<'_>) -> rusqlite::Result<ChatMessage> {
    Ok(ChatMessage {
        id: r.get(0)?,
        client_id: r.get(1)?,
        author: r.get(2)?,
        body: r.get(3)?,
        reply_to_id: r.get(4)?,
        audio_path: r.get(5)?,
        duration_ms: r.get(6)?,
        converted_task_id: r.get(7)?,
        created_at: r.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts5_search_reply_voice_and_message_to_task_work() {
        let db = LocalDb::open_in_memory().expect("db");
        db.seed_demo_if_empty().expect("seed");
        assert!(db.seed_demo_chat_if_empty().expect("seed chat"));

        let hits = db.search_chat_fts("bolívares").expect("fts5");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "m_demo_chat_1");

        let voice = db.search_chat_fts("ortodoncia").expect("fts5 voice");
        assert_eq!(voice.len(), 1);
        assert_eq!(voice[0].duration_ms, Some(18_400));

        let task = db
            .convert_message_to_task("m_demo_chat_1")
            .expect("convert")
            .expect("task");
        assert!(task.title.contains("Elena Rojas"));
        let reloaded = db.list_chat_messages().expect("list");
        let linked = reloaded.iter().find(|m| m.id == "m_demo_chat_1").unwrap();
        assert_eq!(linked.converted_task_id.as_deref(), Some(task.id.as_str()));
    }
}
