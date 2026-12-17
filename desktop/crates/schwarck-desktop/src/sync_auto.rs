//! La sincronización con Supabase desde la app: la que se pide a mano y la que va sola. Cuándo toca
//! lo decide `schwarck_core::autosync`; aquí están el reloj, la llamada y lo que se cuenta de ella.

use crate::{ConfirmDelete, DEFAULT_SUPABASE_KEY, SYNC_LAST_META, SYNC_OK_META, SYNC_RESULT_META, SchwarckApp};
use crate::shared::count_text;
use gpui::{Context, Window};
use schwarck_core::autosync::{Health, READY_META};
use schwarck_core::sync::{SupabaseClient, SyncOutcome, SyncReport, sync_saved};
use schwarck_core::work::now_ms;
use schwarck_ui::Tone;
use std::time::Duration;

/// Cada cuánto se mira si toca.
const TICK: Duration = Duration::from_secs(2);

/// «3 subidos y 1 bajado», «Todo al día».
fn report_text(r: &SyncReport) -> String {
    let up = (r.pushed > 0).then(|| count_text(r.pushed, "cambio subido", "cambios subidos"));
    let down = (r.pulled > 0).then(|| count_text(r.pulled, "recibido", "recibidos"));
    match (up, down) {
        (Some(u), Some(d)) => format!("Sincronizado: {u} y {d}"),
        (Some(x), None) | (None, Some(x)) => format!("Sincronizado: {x}"),
        (None, None) => "Todo al día".into(),
    }
}

/// Qué es cada tabla, para contar lo que no subió.
fn table_name(tbl: &str) -> &'static str {
    match tbl {
        "crm_settings" => "los ajustes del negocio",
        "crm_spaces" => "espacios",
        "crm_customers" => "clientes",
        "crm_catalog" => "servicios del catálogo",
        "crm_paytemplates" => "formas de cobro",
        "crm_docs" | "crm_doc_payments" | "crm_doc_shares" | "crm_doc_events" => "documentos",
        "crm_projects" => "proyectos",
        "crm_tasks" => "tareas",
        "crm_time_entries" => "horas",
        "crm_expenses" | "crm_vendors" | "crm_categories" => "gastos",
        "crm_pages" => "páginas",
        "crm_leads" => "leads",
        "crm_brands" => "marcas",
        "crm_campaigns" => "campañas",
        "crm_posts" => "publicaciones",
        "portal_content_annotations" => "anotaciones sobre piezas",
        "crm_payment_reminders" => "recordatorios de cobro",
        _ => "otros datos",
    }
}

impl SchwarckApp {
    /// Pone en marcha la sincronización sola: al abrir, tras cada cambio, al volver a la ventana y
    /// cada pocos minutos. Solo en la ventana de verdad; las pruebas no la arrancan.
    pub fn start_auto_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_activation(window, |this, window, _cx| {
            if window.is_window_active() {
                this.auto.focused();
            }
        })
        .detach();
        let waiting = self.stats.pending_outbox as usize;
        // Los rechazos de antes de la primera vuelta son de versiones viejas: esa vuelta los repite.
        if self.db.auto_sync_ready() {
            self.sync_rejected = self.db.rejected_outbox().map(|v| v.len()).unwrap_or(0);
        } else if self.session_email.is_some() && waiting > 0 {
            self.push_toast(format!("{} solo en este equipo. Pulsa la nube de arriba para subirlos; desde entonces va solo.", count_text(waiting, "cambio está", "cambios están")), Tone::Warning, cx);
        }
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if weak.update(cx, |this, cx| this.auto_tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// ¿Está abierta la ficha o el editor de un documento compartido que puede recibir respuestas?
    fn viewing_live_doc(&self) -> bool {
        let Some(id) = self.editing_doc_id.as_deref().or(self.doc_page.as_deref()) else { return false };
        self.snapshot.docs.iter().find(|d| d.id == id).is_some_and(|d| {
            d.has_share() && !matches!(d.status.as_str(), "draft" | "void")
        })
    }

    fn auto_tick(&mut self, cx: &mut Context<Self>) {
        if self.syncing || self.files_flushing || self.session_email.is_none() || !self.db.auto_sync_on() || !self.db.auto_sync_ready() {
            return;
        }
        let mark = self.db.fresh_outbox().unwrap_or_default();
        let fast = self.viewing_live_doc().then_some(15_000);
        if self.auto.due_with_interval(now_ms(), mark, fast) {
            self.run_sync(false, cx);
        }
    }

    /// «Sincronizar ahora»: avisa de cómo fue.
    pub fn trigger_sync(&mut self, cx: &mut Context<Self>) {
        self.run_sync(true, cx);
    }

    /// Sincronización silenciosa en segundo plano (p. ej. tras editar el calendario unificado en Portal).
    pub fn sync_quiet(&mut self, cx: &mut Context<Self>) {
        if self.session_email.is_some() {
            self.run_sync(false, cx);
        }
    }

    /// Sincroniza en silencio solo si pasó al menos `min_age_ms` desde el último sync correcto.
    pub fn sync_quiet_if_stale(&mut self, min_age_ms: i64, cx: &mut Context<Self>) {
        if self.syncing || self.session_email.is_none() || !self.db.auto_sync_ready() {
            return;
        }
        let stale = self.auto.last_ok.is_none_or(|t| now_ms() - t >= min_age_ms);
        if stale {
            self.run_sync(false, cx);
        }
    }

    /// En otro hilo: la app sigue respondiendo. La que va sola no avisa si todo fue bien.
    fn run_sync(&mut self, loud: bool, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        (self.syncing, self.sync_loud) = (true, loud);
        self.auto.started(now_ms());
        cx.notify();
        let before = self.db.fresh_outbox().unwrap_or_default();
        let db = self.db.clone();
        let job = cx.background_executor().spawn(async move {
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt.block_on(sync_saved(&db, SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY))),
                Err(e) => SyncOutcome::Failed(e.to_string()),
            }
        });
        cx.spawn(async move |weak, cx| {
            let outcome = job.await;
            let _ = weak.update(cx, |this, cx| this.sync_done(outcome, &before, loud, cx));
        })
        .detach();
    }

    pub(crate) fn sync_done(&mut self, outcome: SyncOutcome, before: &schwarck_core::autosync::Mark, loud: bool, cx: &mut Context<Self>) {
        (self.syncing, self.sync_loud) = (false, false);
        let was = self.auto.health.clone();
        let after = self.db.fresh_outbox().unwrap_or_default();
        self.auto.finished(now_ms(), &outcome, before, &after);
        let text = match &outcome {
            SyncOutcome::Done(r) => report_text(r),
            SyncOutcome::Offline => "Sin conexión con Supabase: lo tuyo queda guardado aquí y se sube al volver.".into(),
            SyncOutcome::SignedOut => "Tu sesión caducó: entra otra vez para seguir sincronizando.".into(),
            SyncOutcome::Failed(e) => format!("No se pudo sincronizar: {e}"),
        };
        // Mi negocio › Conexiones enseña cuándo fue la última y cómo salió.
        let good = matches!(outcome, SyncOutcome::Done(_));
        let _ = self.db.set_meta(SYNC_LAST_META, &now_ms().to_string());
        let _ = self.db.set_meta(SYNC_RESULT_META, &text);
        let _ = self.db.set_meta(SYNC_OK_META, if good { "1" } else { "" });
        if let SyncOutcome::Done(r) = &outcome {
            let _ = self.db.set_meta(READY_META, "1");
            let known = self.sync_rejected;
            self.sync_rejected = self.db.rejected_outbox().map(|v| v.len()).unwrap_or(0);
            // Si no bajó nada distinto, no hace falta volver a leerlo todo.
            if r.pulled > 0 || loud {
                self.refresh_data();
                if matches!(self.active_section, crate::Section::Marketing | crate::Section::Portal) {
                    self.mk_fetch_media(cx);
                }
                if let Some(id) = self.doc_page.clone().or_else(|| self.editing_doc_id.clone()) {
                    self.fetch_line_photos(&id, cx);
                }
            } else {
                self.stats = self.db.stats().unwrap_or_default();
            }
            if self.sync_rejected > known || (loud && self.sync_rejected > 0) {
                self.push_toast(format!("{} no se pudieron subir: míralo en Mi negocio › Conexiones", count_text(self.sync_rejected, "cambio", "cambios")), Tone::Warning, cx);
            } else if loud {
                self.push_toast(text, Tone::Success, cx);
            }
            // Los archivos que se quedaron sin subir (sin conexión o sin sesión) suben con el sync.
            if loud && self.files_waiting() > 0 {
                self.flush_files(false, cx);
            }
        } else if loud || (self.auto.health == Health::SignedOut && was != Health::SignedOut) {
            self.push_toast(text, Tone::Warning, cx);
        }
        cx.notify();
    }

    /// Se entró con la cuenta (y ya se sincronizó, si `synced`).
    pub(crate) fn sync_signed_in(&mut self, synced: bool) {
        self.auto.signed_in();
        if synced {
            let _ = self.db.set_meta(READY_META, "1");
            let _ = self.db.set_meta(SYNC_LAST_META, &now_ms().to_string());
            let _ = self.db.set_meta(SYNC_OK_META, "1");
        }
    }

    /// Hay que entrar (otra vez) para poder sincronizar.
    pub(crate) fn sync_needs_login(&self) -> bool {
        self.session_email.is_none() || self.auto.health == Health::SignedOut
    }

    /// Lo que dice la nube de la barra y su color (sin tono, en gris).
    pub(crate) fn sync_state(&self) -> (String, Option<Tone>) {
        let now = now_ms();
        let waiting = self.stats.pending_outbox as usize;
        let pending = || count_text(waiting, "cambio por subir", "cambios por subir");
        if self.session_email.is_none() {
            return ("Iniciar sesión para sincronizar".into(), None);
        }
        if self.syncing && self.sync_loud {
            return ("Sincronizando…".into(), Some(Tone::Accent));
        }
        match &self.auto.health {
            Health::SignedOut => return ("Tu sesión caducó: pulsa para volver a entrar".into(), Some(Tone::Danger)),
            Health::Offline => return (format!("Sin conexión. {}: se sube al volver", if waiting == 0 { "Todo está guardado aquí".into() } else { pending() }), Some(Tone::Warning)),
            Health::Failed(_) => return ("La última sincronización falló: pulsa para repetirla".into(), Some(Tone::Warning)),
            Health::Unknown | Health::Ok => {}
        }
        if !self.db.auto_sync_ready() {
            return if waiting > 0 { (format!("{}: pulsa para empezar", pending()), Some(Tone::Warning)) } else { ("Sincronizar ahora".into(), None) };
        }
        if waiting > 0 {
            return (pending(), Some(if self.sync_rejected > 0 { Tone::Warning } else { Tone::Accent }));
        }
        match self.auto.last_ok {
            Some(t) if now - t < 90_000 => ("Todo al día".into(), Some(Tone::Success)),
            Some(t) => (format!("Todo al día hace {} min", (now - t + 30_000) / 60_000), Some(Tone::Success)),
            None => ("Sincronizar ahora".into(), Some(Tone::Success)),
        }
    }

    pub(crate) fn set_auto_sync(&mut self, on: bool, cx: &mut Context<Self>) {
        let _ = self.db.set_auto_sync(on);
        self.last_toggled_switch = Some("conn-auto");
        self.switch_seq += 1;
        cx.notify();
    }

    /// «2 cambios no se pudieron subir» y por qué; nada si no hay ninguno.
    pub(crate) fn sync_rejected_text(&self) -> Option<(String, String)> {
        if self.sync_rejected == 0 {
            return None;
        }
        let items = self.db.rejected_outbox().ok().filter(|v| !v.is_empty())?;
        let mut names: Vec<&str> = items.iter().map(|i| table_name(&i.tbl)).collect();
        names.sort_unstable();
        names.dedup();
        let why = items[0].last_error.clone().unwrap_or_default();
        let why: String = why.split_once("): ").map(|(_, m)| m.to_string()).unwrap_or(why).chars().take(160).collect();
        Some((format!("{} no se pudieron subir", count_text(items.len(), "cambio", "cambios")), format!("Son de {}. El servidor dice: {why}", names.join(", "))))
    }

    pub(crate) fn sync_ask_discard(&mut self, cx: &mut Context<Self>) {
        self.request_delete(
            ConfirmDelete {
                table: "__sync_rejected__",
                ids: vec!["all".into()],
                heading: "¿Dejar de subir esos cambios?".into(),
                message: "Se quedan en este equipo, pero no llegan a Supabase ni al teléfono. Si los vuelves a editar, se intenta otra vez.".into(),
                close_editor: false,
            },
            cx,
        );
    }

    pub(crate) fn sync_discard_now(&mut self, cx: &mut Context<Self>) {
        let n = self.db.discard_rejected().unwrap_or(0);
        self.sync_rejected = 0;
        self.stats = self.db.stats().unwrap_or_default();
        self.push_toast(format!("{}: ya no se intentan subir", count_text(n, "cambio descartado", "cambios descartados")), Tone::Default, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_reads_as_words() {
        let r = |pushed, pulled| report_text(&SyncReport { pushed, pulled, ..Default::default() });
        assert_eq!(r(0, 0), "Todo al día");
        assert_eq!(r(1, 0), "Sincronizado: 1 cambio subido");
        assert_eq!(r(3, 1), "Sincronizado: 3 cambios subidos y 1 recibido");
        assert!(schwarck_core::sync::RPC_PUSH_TABLES.iter().all(|t| table_name(t) != "otros datos"), "cada tabla tiene nombre");
    }
}
