//! Fase 4 — Cápsula F7: Revisión Visual Anotada (Markup sobre piezas gráficas y video).
//! Coordenadas normalizadas `x, y ∈ [0.0, 1.0]` + `timestamp_ms` opcional para video.

use crate::Result;
use crate::db::LocalDb;
use crate::models::{gen_crm_id, now_iso};
use serde::{Deserialize, Serialize};

const TBL: &str = "portal_content_annotations";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VisualAnnotation {
    pub id: String,
    pub content_id: String,
    #[serde(default)]
    pub content_title: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub asset_idx: u32,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub timestamp_ms: Option<u64>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub created_at: String,
}

impl VisualAnnotation {
    pub fn timecode_label(&self) -> Option<String> {
        let ms = self.timestamp_ms?;
        let total_secs = ms / 1000;
        Some(format!("{}:{:02}", total_secs / 60, total_secs % 60))
    }
}

impl LocalDb {
    pub fn list_annotations(&self) -> Result<Vec<VisualAnnotation>> {
        let rows = self.list_crm_rows(TBL)?;
        let mut out = Vec::with_capacity(rows.len());
        for v in rows {
            if let Ok(a) = serde_json::from_value::<VisualAnnotation>(v) {
                out.push(a);
            }
        }
        Ok(out)
    }

    pub fn save_annotation(&self, mut ann: VisualAnnotation) -> Result<VisualAnnotation> {
        if ann.id.is_empty() {
            ann.id = gen_crm_id("ann");
        }
        ann.x = ann.x.clamp(0.0, 1.0);
        ann.y = ann.y.clamp(0.0, 1.0);
        if ann.author.is_empty() {
            ann.author = "Schwarck Estudio".into();
        }
        if ann.created_at.is_empty() {
            ann.created_at = now_iso();
        }
        self.upsert_crm_local(TBL, &ann.id, &serde_json::to_value(&ann)?)?;
        Ok(ann)
    }

    pub fn toggle_annotation_resolved(&self, id: &str) -> Result<Option<VisualAnnotation>> {
        let Some(mut ann) = self.list_annotations()?.into_iter().find(|a| a.id == id) else {
            return Ok(None);
        };
        ann.resolved = !ann.resolved;
        Ok(Some(self.save_annotation(ann)?))
    }

    pub fn seed_demo_annotations_if_empty(&self) -> Result<bool> {
        if !self.list_annotations()?.is_empty() {
            return Ok(false);
        }
        let now = now_iso();
        let demos = [
            VisualAnnotation {
                id: "m_demo_ann_1".into(),
                content_id: "cnt_reel_lanzamiento".into(),
                content_title: "Reel Lanzamiento — Café Ávila".into(),
                client_id: "m_demo_cus_1".into(),
                asset_idx: 0,
                x: 0.28,
                y: 0.34,
                timestamp_ms: Some(4_200),
                author: "Elena Rojas".into(),
                note: "Subir ligeramente el contraste del logo en el segundo 0:04.".into(),
                resolved: false,
                created_at: now.clone(),
            },
            VisualAnnotation {
                id: "m_demo_ann_2".into(),
                content_id: "cnt_reel_lanzamiento".into(),
                content_title: "Reel Lanzamiento — Café Ávila".into(),
                client_id: "m_demo_cus_1".into(),
                asset_idx: 0,
                x: 0.68,
                y: 0.62,
                timestamp_ms: Some(12_000),
                author: "Schwarck Estudio".into(),
                note: "Botón CTA ajustado al color acento cian y precio actualizado.".into(),
                resolved: true,
                created_at: now,
            },
        ];
        for ann in demos {
            self.apply_remote_crm_row(TBL, &ann.id, &serde_json::to_value(&ann)?, &ann.created_at, None)?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_annotations_clamp_coords_and_toggle_resolved() {
        let db = LocalDb::open_in_memory().expect("db");
        assert!(db.seed_demo_annotations_if_empty().expect("seed"));
        let list = db.list_annotations().expect("list");
        assert_eq!(list.len(), 2);

        let saved = db
            .save_annotation(VisualAnnotation {
                content_id: "cnt_1".into(),
                x: 1.8,
                y: -0.4,
                timestamp_ms: Some(75_000),
                note: "Ajustar margen superior".into(),
                ..Default::default()
            })
            .expect("save");
        assert_eq!(saved.x, 1.0);
        assert_eq!(saved.y, 0.0);
        assert_eq!(saved.timecode_label().as_deref(), Some("1:15"));

        let toggled = db
            .toggle_annotation_resolved(&saved.id)
            .expect("toggle")
            .expect("some");
        assert!(toggled.resolved);
    }
}
