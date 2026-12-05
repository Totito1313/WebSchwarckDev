#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — App de escritorio nativa en Windows (Rust + GPUI, 0 % Chromium).
//! Fase 3D: Suite completa (10 secciones), PDF vectorial, backups JSON y binario GUI sin consola.

mod theme;
mod views;

use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled, Window, WindowBounds,
    WindowOptions, div, px, rgb, size,
};
use schwarck_core::chat::ChatMessage;
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::finance::DocTax;
use schwarck_core::markup::VisualAnnotation;
use schwarck_core::models::{
    Campaign, Customer, DashboardSnapshot, DocLineItem, DocRecord, Expense, Lead, Page, Task,
    TimeEntry, build_whatsapp_reminder, today_iso,
};
use schwarck_core::notifications::{
    DndPrefs, DndStatus, StudioNotification, build_unified_notifications, evaluate_dnd,
    pause_until_hours,
};
use schwarck_core::{DEFAULT_SUPABASE_KEY, default_db_path};
use schwarck_pdf::{export_doc_pdf_to_dir, export_statement_pdf_to_dir};
use std::time::Instant;
use theme::{
    ACCENT, BG, BORDER, DIM, ELEVATED, MUTED, SIDEBAR, SUCCESS, SUCCESS_BG, SURFACE,
    TEXT, WARNING, WARNING_BG, badge, pill_button,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Resumen,
    Bandeja,
    Chat,
    Revision,
    Clientes,
    Leads,
    Proyectos,
    Horas,
    Gastos,
    Documentos,
    Marketing,
    Paginas,
    Ajustes,
}

impl NavSection {
    const ALL: [NavSection; 13] = [
        NavSection::Resumen,
        NavSection::Bandeja,
        NavSection::Chat,
        NavSection::Revision,
        NavSection::Clientes,
        NavSection::Leads,
        NavSection::Proyectos,
        NavSection::Horas,
        NavSection::Gastos,
        NavSection::Documentos,
        NavSection::Marketing,
        NavSection::Paginas,
        NavSection::Ajustes,
    ];

    fn label(self) -> &'static str {
        match self {
            NavSection::Resumen => "Resumen",
            NavSection::Bandeja => "Bandeja (F3)",
            NavSection::Chat => "Chat v3 (F5)",
            NavSection::Revision => "Revisión (F7)",
            NavSection::Clientes => "Clientes",
            NavSection::Leads => "Leads (F1)",
            NavSection::Proyectos => "Proyectos",
            NavSection::Horas => "Horas",
            NavSection::Gastos => "Gastos",
            NavSection::Documentos => "Documentos (PDF)",
            NavSection::Marketing => "Marketing",
            NavSection::Paginas => "Páginas",
            NavSection::Ajustes => "Ajustes & Backups",
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            NavSection::Resumen => "1",
            NavSection::Bandeja => "B",
            NavSection::Chat => "C",
            NavSection::Revision => "R",
            NavSection::Clientes => "2",
            NavSection::Leads => "3",
            NavSection::Proyectos => "4",
            NavSection::Horas => "5",
            NavSection::Gastos => "6",
            NavSection::Documentos => "7",
            NavSection::Marketing => "8",
            NavSection::Paginas => "9",
            NavSection::Ajustes => "0",
        }
    }
}

pub struct SchwarckApp {
    pub db: LocalDb,
    pub db_path: String,
    pub snapshot: DashboardSnapshot,
    pub stats: LocalDbStats,
    pub notifications: Vec<StudioNotification>,
    pub dnd_prefs: DndPrefs,
    pub dnd_status: DndStatus,
    pub chat_messages: Vec<ChatMessage>,
    pub chat_fts_filter: String,
    pub annotations: Vec<VisualAnnotation>,
    pub active_nav: NavSection,
    pub timer_started_at: Option<Instant>,
    pub palette_open: bool,
    pub status_banner: String,
    pub syncing: bool,
    focus_handle: FocusHandle,
}

impl SchwarckApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let (db, db_path) = match default_db_path().and_then(|p| {
            let s = p.display().to_string();
            let db = LocalDb::open(&p)?;
            Ok((db, s))
        }) {
            Ok(v) => v,
            Err(_) => (
                LocalDb::open_in_memory().expect("SQLite in-memory fallback"),
                ":memory:".to_string(),
            ),
        };

        let _ = db.seed_demo_if_empty();
        let _ = db.seed_demo_chat_if_empty();
        let _ = db.seed_demo_annotations_if_empty();
        let snapshot = db.dashboard_snapshot().unwrap_or_default();
        let stats = db.stats().unwrap_or_default();
        let dnd_prefs = db.load_dnd_prefs().unwrap_or_default();
        let dnd_status = evaluate_dnd(&dnd_prefs, chrono::Local::now());
        let dismissed = db.load_dismissed_notifications().unwrap_or_default();
        let notifications = build_unified_notifications(&snapshot, &dismissed);
        let chat_messages = db.list_chat_messages().unwrap_or_default();
        let annotations = db.list_annotations().unwrap_or_default();

        Self {
            db,
            db_path,
            snapshot,
            stats,
            notifications,
            dnd_prefs,
            dnd_status,
            chat_messages,
            chat_fts_filter: String::new(),
            annotations,
            active_nav: NavSection::Resumen,
            timer_started_at: None,
            palette_open: false,
            status_banner: "Offline-First activo · SQLite WAL listo (Ctrl+K para comandos)".into(),
            syncing: false,
            focus_handle: cx.focus_handle(),
        }
    }

    fn reload(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.snapshot = self.db.dashboard_snapshot().unwrap_or_default();
        self.stats = self.db.stats().unwrap_or_default();
        self.dnd_prefs = self.db.load_dnd_prefs().unwrap_or_default();
        self.dnd_status = evaluate_dnd(&self.dnd_prefs, chrono::Local::now());
        let dismissed = self.db.load_dismissed_notifications().unwrap_or_default();
        self.notifications = build_unified_notifications(&self.snapshot, &dismissed);
        self.chat_messages = self
            .db
            .search_chat_fts(&self.chat_fts_filter)
            .unwrap_or_default();
        self.annotations = self.db.list_annotations().unwrap_or_default();
        self.status_banner = msg.into();
        cx.notify();
    }

    pub fn set_nav(&mut self, nav: NavSection, cx: &mut Context<Self>) {
        self.active_nav = nav;
        self.palette_open = false;
        cx.notify();
    }

    pub fn quick_add_customer(&mut self, cx: &mut Context<Self>) {
        let n = self.snapshot.customers.len() + 1;
        let _ = self.db.save_customer(Customer {
            name: format!("Nuevo Cliente #{n}"),
            company: format!("Empresa {n} C.A."),
            email: format!("contacto{n}@cliente.ve"),
            phone: "+58 412 000 0000".into(),
            tax_id: "J-00000000-0".into(),
            currency: "USD".into(),
            ..Default::default()
        });
        self.reload(format!("Cliente #{n} guardado en SQLite + encolado en outbox"), cx);
    }

    pub fn quick_add_lead(&mut self, cx: &mut Context<Self>) {
        let n = self.snapshot.leads.len() + 1;
        let _ = self.db.save_lead(Lead {
            name: format!("Prospecto #{n}"),
            company: format!("Estudio Aliado #{n}"),
            stage: "new".into(),
            source: "WhatsApp".into(),
            value: 650.0,
            currency: "USD".into(),
            notes: "Capturado desde Schwarck Desktop".into(),
            ..Default::default()
        });
        self.reload(format!("Lead #{n} guardado en SQLite + outbox"), cx);
    }

    pub fn convert_lead(&mut self, lead_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(c)) = self.db.convert_lead_to_customer(lead_id) {
            self.reload(format!("Lead convertido en cliente: {} ({})", c.name, c.company), cx);
        }
    }

    pub fn quick_add_task(&mut self, cx: &mut Context<Self>) {
        let prj_id = self
            .snapshot
            .projects
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let n = self.snapshot.tasks.len() + 1;
        let _ = self.db.save_task(Task {
            project_id: prj_id,
            title: format!("Entregable operativo #{n}"),
            status: "todo".into(),
            priority: "normal".into(),
            due_date: today_iso(),
            ..Default::default()
        });
        self.reload(format!("Tarea #{n} creada en SQLite + outbox"), cx);
    }

    pub fn cycle_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(t)) = self.db.cycle_task_status(task_id) {
            self.reload(format!("Tarea '{}' → {}", t.title, t.status.to_uppercase()), cx);
        }
    }

    pub fn bill_project_hours(&mut self, project_id: &str, cx: &mut Context<Self>) {
        match self.db.bill_unbilled_hours(project_id) {
            Ok(Some(doc_id)) => self.reload(
                format!("billWork OK: borrador de factura {doc_id} creado en crm_docs + outbox"),
                cx,
            ),
            _ => self.reload("No hay horas facturables pendientes en este proyecto", cx),
        }
    }

    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(started) = self.timer_started_at.take() {
            let mins = (started.elapsed().as_secs() / 60).max(1);
            self.quick_add_time(mins, cx);
        } else {
            self.timer_started_at = Some(Instant::now());
            self.status_banner = "Cronómetro activo · Pulsa nuevamente para detener y guardar".into();
            cx.notify();
        }
    }

    pub fn quick_add_time(&mut self, minutes: u64, cx: &mut Context<Self>) {
        let (prj_id, rate) = self
            .snapshot
            .projects
            .first()
            .map(|p| (p.id.clone(), p.hourly_rate.max(50.0)))
            .unwrap_or_else(|| (String::new(), 50.0));
        let _ = self.db.save_time_entry(TimeEntry {
            project_id: prj_id,
            description: "Sesión de desarrollo / diseño (Desktop)".into(),
            date: today_iso(),
            minutes,
            rate,
            billable: true,
            ..Default::default()
        });
        self.reload(format!("+{minutes} min registrados en crm_time_entries + outbox"), cx);
    }

    pub fn quick_add_expense(&mut self, cx: &mut Context<Self>) {
        let n = self.snapshot.expenses.len() + 1;
        let _ = self.db.save_expense(Expense {
            concept: format!("Gasto operativo #{n}"),
            category: "Operación".into(),
            vendor: "Proveedor local".into(),
            date: today_iso(),
            amount: 25.0,
            currency: "USD".into(),
            ..Default::default()
        });
        self.reload(format!("Gasto #{n} ($25.00) guardado en SQLite + outbox"), cx);
    }

    pub fn delete_row(&mut self, tbl: &str, id: &str, label: &str, cx: &mut Context<Self>) {
        let _ = self.db.delete_crm_local(tbl, id);
        self.reload(format!("{label} (soft-delete + outbox)"), cx);
    }

    pub fn quick_add_doc(&mut self, doc_type: &str, cx: &mut Context<Self>) {
        let customer_id = self
            .snapshot
            .customers
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let label = if doc_type == "quote" { "Cotización" } else { "Factura" };
        let _ = self.db.save_doc(DocRecord {
            doc_type: doc_type.into(),
            status: "draft".into(),
            customer_id,
            currency: "USD".into(),
            issue_date: today_iso(),
            notes: "Emitido desde Schwarck Desktop (Offline-First)".into(),
            items: vec![DocLineItem {
                description: format!("Servicio profesional ({label})"),
                qty: 1.0,
                price: 450.0,
            }],
            tax: Some(DocTax { rate: 16.0 }),
            ..Default::default()
        });
        self.reload(format!("Borrador de {label} creado en crm_docs + outbox"), cx);
    }

    pub fn record_payment(&mut self, doc_id: &str, amount: f64, cx: &mut Context<Self>) {
        if let Ok(Some(doc)) = self.db.record_doc_payment(doc_id, amount, "Transferencia / Zelle") {
            let num = if doc.number.is_empty() { doc.id } else { doc.number };
            self.reload(format!("Cobro de ${amount:.2} registrado en {num} (append-only)"), cx);
        }
    }

    pub fn share_doc_link(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(url)) = self.db.ensure_doc_share_url(doc_id) {
            cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
            self.reload(format!("Enlace copiado al portapapeles: {url}"), cx);
        }
    }

    pub fn export_and_open_pdf(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == doc_id).cloned() else {
            return;
        };
        let cust = self
            .snapshot
            .customers
            .iter()
            .find(|c| c.id == doc.customer_id)
            .cloned();
        let pdf_dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("pdfs")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_pdfs"));

        match export_doc_pdf_to_dir(&pdf_dir, &doc, cust.as_ref()) {
            Ok(path) => {
                let p_str = path.display().to_string();
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &p_str])
                    .spawn();
                self.status_banner = format!("PDF vectorial generado y abierto: {p_str}");
                cx.notify();
            }
            Err(err) => {
                self.status_banner = format!("Error exportando PDF: {err}");
                cx.notify();
            }
        }
    }

    pub fn quick_add_campaign(&mut self, cx: &mut Context<Self>) {
        let n = self.snapshot.campaigns.len() + 1;
        let _ = self.db.save_campaign(Campaign {
            name: format!("Campaña Digital #{n}"),
            channel: "Instagram + Meta Ads".into(),
            status: "active".into(),
            budget: 250.0,
            currency: "USD".into(),
            ..Default::default()
        });
        self.reload(format!("Campaña #{n} creada en crm_campaigns + outbox"), cx);
    }

    pub fn quick_add_page(&mut self, cx: &mut Context<Self>) {
        let n = self.snapshot.pages.len() + 1;
        let _ = self.db.save_page(Page {
            title: format!("Nota operativa #{n}"),
            icon: "📝".into(),
            summary: "Documento interno sincronizado vía SQLite WAL.".into(),
            ..Default::default()
        });
        self.reload(format!("Página #{n} guardada en crm_pages + outbox"), cx);
    }

    pub fn export_backup_json(&mut self, cx: &mut Context<Self>) {
        let dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("backups")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_backups"));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("schwarck-backup-{}.json", today_iso()));
        match self.db.export_json_backup().and_then(|json| {
            std::fs::write(&path, json)?;
            Ok(())
        }) {
            Ok(()) => {
                self.status_banner = format!("Backup JSON guardado en: {}", path.display());
                cx.notify();
            }
            Err(err) => {
                self.status_banner = format!("Error exportando backup: {err}");
                cx.notify();
            }
        }
    }

    pub fn export_customer_statement_pdf(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(st)) = self.db.customer_statement(customer_id) else {
            return;
        };
        let pdf_dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("pdfs")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_pdfs"));
        match export_statement_pdf_to_dir(&pdf_dir, &st) {
            Ok(path) => {
                let p_str = path.display().to_string();
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &p_str])
                    .spawn();
                self.status_banner = format!(
                    "Estado de Cuenta PDF abierto ({} · ${:.2} / Bs. {:.2})",
                    st.customer.name, st.total_due_usd, st.total_due_ves
                );
                cx.notify();
            }
            Err(err) => {
                self.status_banner = format!("Error generando Estado de Cuenta: {err}");
                cx.notify();
            }
        }
    }

    pub fn send_whatsapp_reminder(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(st)) = self.db.customer_statement(customer_id) else {
            return;
        };
        let (msg, url) = build_whatsapp_reminder(&st);
        let _ = self.db.log_payment_reminder(&st, "whatsapp", &msg);
        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
        self.reload(
            format!(
                "Recordatorio WhatsApp abierto y registrado (${:.2} / Bs. {:.2} a tasa {:.2})",
                st.total_due_usd, st.total_due_ves, st.bcv_rate
            ),
            cx,
        );
    }

    pub fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        if let Ok(p) = default_db_path()
            && let Some(dir) = p.parent()
        {
            let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
            self.status_banner = format!("Carpeta abierta: {}", dir.display());
            cx.notify();
        }
    }

    pub fn dismiss_notification(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.db.dismiss_notification(id);
        self.reload("Alerta descartada", cx);
    }

    pub fn restore_notifications(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.clear_dismissed_notifications();
        self.reload("Alertas descartadas restauradas", cx);
    }

    pub fn toggle_dnd_schedule(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = !p.enabled;
        p.start = "19:00".into();
        p.end = "09:00".into();
        p.weekends = true;
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload(
            if p.enabled {
                "Turno laboral activado (19:00–09:00 + fines de semana)"
            } else {
                "Horario silencioso desactivado"
            },
            cx,
        );
    }

    pub fn pause_dnd_1h(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.paused_until = Some(pause_until_hours(1));
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Notificaciones pausadas por 1 hora", cx);
    }

    pub fn resume_dnd(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = false;
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Avisos reanudados", cx);
    }

    pub fn jump_to_section(&mut self, section: &str, cx: &mut Context<Self>) {
        let target = match section {
            "Documentos" => NavSection::Documentos,
            "Leads" => NavSection::Leads,
            "Proyectos" => NavSection::Proyectos,
            "Marketing" => NavSection::Marketing,
            "Clientes" => NavSection::Clientes,
            _ => NavSection::Resumen,
        };
        self.set_nav(target, cx);
    }

    pub fn set_chat_fts_filter(&mut self, q: &str, cx: &mut Context<Self>) {
        self.chat_fts_filter = q.to_string();
        let label = if q.is_empty() {
            "FTS5: mostrando todos los mensajes".to_string()
        } else {
            format!("FTS5 activo: '{q}'")
        };
        self.reload(label, cx);
    }

    pub fn quick_send_chat(&mut self, cx: &mut Context<Self>) {
        let reply_to = self.chat_messages.first().map(|m| m.id.clone());
        let _ = self.db.save_chat_message(ChatMessage {
            client_id: "m_demo_cus_1".into(),
            author: "Schwarck Estudio".into(),
            body: "Actualización enviada desde Schwarck Desktop (indexada en FTS5).".into(),
            reply_to_id: reply_to,
            ..Default::default()
        });
        self.reload("Respuesta guardada e indexada en SQLite FTS5", cx);
    }

    pub fn convert_chat_to_task(&mut self, msg_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(task)) = self.db.convert_message_to_task(msg_id) {
            self.reload(format!("Mensaje convertido en tarea: '{}'", task.title), cx);
        }
    }

    pub fn quick_add_annotation(&mut self, cx: &mut Context<Self>) {
        let n = self.annotations.len() + 1;
        let x = ((n as f64 * 0.23) % 0.80) + 0.10;
        let y = ((n as f64 * 0.31) % 0.70) + 0.15;
        let _ = self.db.save_annotation(VisualAnnotation {
            content_id: "cnt_reel_lanzamiento".into(),
            content_title: "Reel Lanzamiento — Café Ávila".into(),
            client_id: "m_demo_cus_1".into(),
            asset_idx: 0,
            x,
            y,
            timestamp_ms: Some((n as u64) * 3_500),
            author: "Schwarck Estudio".into(),
            note: format!("Observación visual #{n} agregada sobre el lienzo."),
            resolved: false,
            ..Default::default()
        });
        self.reload(format!("Pin #{n} guardado en SQLite + outbox"), cx);
    }

    pub fn toggle_annotation(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(ann)) = self.db.toggle_annotation_resolved(id) {
            self.reload(
                if ann.resolved {
                    "Anotación marcada como resuelta"
                } else {
                    "Anotación reabierta"
                },
                cx,
            );
        }
    }

    pub fn trigger_sync(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.status_banner = "Sincronizando outbox contra Supabase (crm_sync_push / pull)...".into();
        cx.notify();

        let db = self.db.clone();
        let res = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let Ok(rt) = rt else {
                return Err("No se pudo iniciar Tokio".to_string());
            };
            rt.block_on(async move {
                let client = schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                client
                    .sync_crm(&db)
                    .await
                    .map(|r| format!("Sync OK: {} subidos, {} descargados", r.pushed, r.pulled))
                    .map_err(|e| format!("Modo local seguro (Supabase pendiente de login/SQL): {e}"))
            })
        })
        .join();

        self.syncing = false;
        let msg = match res {
            Ok(Ok(ok)) => ok,
            Ok(Err(err)) => err,
            Err(_) => "Error interno de hilo de sincronización".into(),
        };
        self.reload(msg, cx);
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        if ev.keystroke.modifiers.control && key.eq_ignore_ascii_case("k") {
            self.palette_open = !self.palette_open;
            cx.notify();
            return;
        }
        if key == "escape" && self.palette_open {
            self.palette_open = false;
            cx.notify();
            return;
        }
        if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
            match key {
                "1" => self.set_nav(NavSection::Resumen, cx),
                "b" | "B" => self.set_nav(NavSection::Bandeja, cx),
                "c" | "C" => self.set_nav(NavSection::Chat, cx),
                "r" | "R" => self.set_nav(NavSection::Revision, cx),
                "2" => self.set_nav(NavSection::Clientes, cx),
                "3" => self.set_nav(NavSection::Leads, cx),
                "4" => self.set_nav(NavSection::Proyectos, cx),
                "5" => self.set_nav(NavSection::Horas, cx),
                "6" => self.set_nav(NavSection::Gastos, cx),
                "7" => self.set_nav(NavSection::Documentos, cx),
                "8" => self.set_nav(NavSection::Marketing, cx),
                "9" => self.set_nav(NavSection::Paginas, cx),
                "0" => self.set_nav(NavSection::Ajustes, cx),
                _ => {}
            }
        }
    }
}

impl Render for SchwarckApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active_nav;
        let pending = self.stats.pending_outbox;

        let body = match active {
            NavSection::Resumen => views::render_resumen(self, cx).into_any_element(),
            NavSection::Bandeja => views::render_bandeja(self, cx).into_any_element(),
            NavSection::Chat => views::render_chat(self, cx).into_any_element(),
            NavSection::Revision => views::render_revision(self, cx).into_any_element(),
            NavSection::Clientes => views::render_clientes(self, cx).into_any_element(),
            NavSection::Leads => views::render_leads(self, cx).into_any_element(),
            NavSection::Proyectos => views::render_proyectos(self, cx).into_any_element(),
            NavSection::Horas => views::render_horas(self, cx).into_any_element(),
            NavSection::Gastos => views::render_gastos(self, cx).into_any_element(),
            NavSection::Documentos => views::render_documentos(self, cx).into_any_element(),
            NavSection::Marketing => views::render_marketing(self, cx).into_any_element(),
            NavSection::Paginas => views::render_paginas(self, cx).into_any_element(),
            NavSection::Ajustes => views::render_ajustes(self, cx).into_any_element(),
        };

        let mut root = div()
            .key_context("SchwarckApp")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .flex()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            // Sidebar estilo Linear
            .child(
                div()
                    .w(px(236.0))
                    .h_full()
                    .bg(rgb(SIDEBAR))
                    .border_r_1()
                    .border_color(rgb(BORDER))
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(div().text_lg().text_color(rgb(TEXT)).child("Schwarck Desktop"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(DIM))
                                    .mb(px(12.0))
                                    .child("Rust + GPUI · 0 % Chromium"),
                            )
                            .children(NavSection::ALL.iter().copied().map(|nav| {
                                let is_active = nav == active;
                                div()
                                    .id(gpui::ElementId::Name(format!("nav-{}", nav.label()).into()))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(rgb(if is_active { ELEVATED } else { SIDEBAR }))
                                    .text_color(rgb(if is_active { ACCENT } else { MUTED }))
                                    .hover(|s| s.bg(rgb(ELEVATED)))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.set_nav(nav, cx);
                                    }))
                                    .child(div().text_sm().child(nav.label()))
                                    .child(div().text_xs().text_color(rgb(DIM)).child(nav.shortcut()))
                            })),
                    )
                    // Pie del sidebar: estado SQLite + atajo Ctrl+K
                    .child(
                        div()
                            .pt(px(12.0))
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_xs().text_color(rgb(MUTED)).child("Cola Outbox"))
                                    .child(if pending > 0 {
                                        badge(format!("{pending} pend."), WARNING, WARNING_BG)
                                    } else {
                                        badge("Al día", SUCCESS, SUCCESS_BG)
                                    }),
                            )
                            .child(
                                pill_button("btn-open-palette", "⌘ Paleta rápida (Ctrl+K)", false)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.palette_open = !this.palette_open;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            // Contenedor derecho: barra superior + vista activa
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    // Top bar
                    .child(
                        div()
                            .h(px(52.0))
                            .px(px(22.0))
                            .bg(rgb(SIDEBAR))
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(MUTED)).child(self.status_banner.clone()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        pill_button(
                                            "top-bandeja",
                                            if self.dnd_status.active {
                                                format!("🔕 Silencio ({})", self.notifications.len())
                                            } else {
                                                format!("🔔 Bandeja ({})", self.notifications.len())
                                            },
                                            self.dnd_status.active,
                                        )
                                        .on_click(cx.listener(|this, _ev, _w, cx| {
                                            this.set_nav(NavSection::Bandeja, cx);
                                        })),
                                    )
                                    .child(
                                        pill_button(
                                            "top-timer",
                                            if self.timer_started_at.is_some() {
                                                "● Cronómetro activo"
                                            } else {
                                                "▶ Cronómetro"
                                            },
                                            self.timer_started_at.is_some(),
                                        )
                                        .on_click(cx.listener(|this, _ev, _w, cx| {
                                            this.toggle_timer(cx);
                                        })),
                                    )
                                    .child(
                                        pill_button(
                                            "top-sync",
                                            if self.syncing { "Sincronizando..." } else { "↻ Sincronizar" },
                                            true,
                                        )
                                        .on_click(cx.listener(|this, _ev, _w, cx| {
                                            this.trigger_sync(cx);
                                        })),
                                    ),
                            ),
                    )
                    // Contenido scrolleable
                    .child(
                        div()
                            .flex_1()
                            .p(px(24.0))
                            .overflow_hidden()
                            .child(body),
                    ),
            );

        // Paleta rápida Ctrl+K (overlay nativo GPU)
        if self.palette_open {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::hsla(0.0, 0.0, 0.0, 0.65))
                    .flex()
                    .items_start()
                    .justify_center()
                    .pt(px(96.0))
                    .child(
                        div()
                            .w(px(460.0))
                            .bg(rgb(SURFACE))
                            .border_1()
                            .border_color(rgb(ACCENT))
                            .rounded(px(14.0))
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .child(div().text_sm().text_color(rgb(TEXT)).child("Paleta de Comandos (Ctrl+K)"))
                                    .child(badge("ESC para cerrar", MUTED, ELEVATED)),
                            )
                            .child(
                                pill_button("cmd-cus", "+ Crear cliente rápido", false).on_click(
                                    cx.listener(|this, _ev, _w, cx| {
                                        this.palette_open = false;
                                        this.active_nav = NavSection::Clientes;
                                        this.quick_add_customer(cx);
                                    }),
                                ),
                            )
                            .child(
                                pill_button("cmd-lead", "+ Crear lead rápido", false).on_click(
                                    cx.listener(|this, _ev, _w, cx| {
                                        this.palette_open = false;
                                        this.active_nav = NavSection::Leads;
                                        this.quick_add_lead(cx);
                                    }),
                                ),
                            )
                            .child(
                                pill_button("cmd-task", "+ Crear tarea rápida", false).on_click(
                                    cx.listener(|this, _ev, _w, cx| {
                                        this.palette_open = false;
                                        this.active_nav = NavSection::Proyectos;
                                        this.quick_add_task(cx);
                                    }),
                                ),
                            )
                            .child(
                                pill_button("cmd-sync", "↻ Sincronizar SQLite ↔ Supabase", true).on_click(
                                    cx.listener(|this, _ev, _w, cx| {
                                        this.palette_open = false;
                                        this.trigger_sync(cx);
                                    }),
                                ),
                            ),
                    ),
            );
        }

        root
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1240.0), px(760.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(SchwarckApp::new);
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
                view
            },
        );
    });
}
