#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — Plataforma nativa de Negocio en Windows (Rust + GPUI · 0 % Chromium).
//! Estética y arquitectura HeroUI réplica de `/admin/negocio/`:
//! - Isla flotante superior (`rounded-full`) con 6 zonas (`Inicio`, `Ventas`, `Trabajo`, `Dinero`, `Crecer`, `Negocio`).
//! - Pestañas segmentadas por zona (`AreaTabs`), tema Claro/Oscuro AMOLED y formularios nativos `Input`.
//! - Arranca 100 % limpia desde cero (sin datos demo automáticos) lista para el 11 de diciembre.

mod theme;
mod views;

use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, ElementId, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions, div, hsla, px, rgb,
    size,
};
use gpui_component::input::{Input, InputState};
use gpui_component::{Root, Theme as ComponentTheme, ThemeMode as ComponentThemeMode};
use schwarck_core::chat::ChatMessage;
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::finance::{DocTax, parse_amount};
use schwarck_core::markup::VisualAnnotation;
use schwarck_core::models::{
    Campaign, Customer, DashboardSnapshot, DocLineItem, DocRecord, Expense, Lead, Page, Project,
    Task, TimeEntry, build_whatsapp_reminder, today_iso,
};
use schwarck_core::notifications::{
    DndPrefs, DndStatus, StudioNotification, build_unified_notifications, evaluate_dnd,
    pause_until_hours,
};
use schwarck_core::{DEFAULT_SUPABASE_KEY, default_db_path};
use schwarck_pdf::{export_doc_pdf_to_dir, export_statement_pdf_to_dir};
use std::time::Instant;
use theme::{AppTheme, BtnVariant, Palette, Tone, hero_button, icon_pill, soft_chip};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Inicio,
    Ventas,
    Trabajo,
    Dinero,
    Crecer,
    Negocio,
}

impl Area {
    const ALL: [Area; 6] = [
        Area::Inicio,
        Area::Ventas,
        Area::Trabajo,
        Area::Dinero,
        Area::Crecer,
        Area::Negocio,
    ];

    fn label(self) -> &'static str {
        match self {
            Area::Inicio => "Inicio",
            Area::Ventas => "Ventas",
            Area::Trabajo => "Trabajo",
            Area::Dinero => "Dinero",
            Area::Crecer => "Crecer",
            Area::Negocio => "Negocio",
        }
    }

    fn sections(self) -> &'static [Section] {
        match self {
            Area::Inicio => &[Section::Resumen, Section::Alertas],
            Area::Ventas => &[
                Section::Leads,
                Section::Clientes,
                Section::Propuestas,
                Section::Cotizaciones,
                Section::Facturas,
            ],
            Area::Trabajo => &[
                Section::Proyectos,
                Section::Tareas,
                Section::Horas,
                Section::Paginas,
            ],
            Area::Dinero => &[Section::Cobros, Section::Gastos],
            Area::Crecer => &[Section::Marketing, Section::Chat, Section::Revision],
            Area::Negocio => &[Section::MiNegocio],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Resumen,
    Alertas,
    Leads,
    Clientes,
    Propuestas,
    Cotizaciones,
    Facturas,
    Proyectos,
    Tareas,
    Horas,
    Paginas,
    Cobros,
    Gastos,
    Marketing,
    Chat,
    Revision,
    MiNegocio,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Resumen => "Resumen",
            Section::Alertas => "Alertas (F3)",
            Section::Leads => "Leads",
            Section::Clientes => "Clientes",
            Section::Propuestas => "Propuestas",
            Section::Cotizaciones => "Cotizaciones",
            Section::Facturas => "Facturas",
            Section::Proyectos => "Proyectos",
            Section::Tareas => "Tareas",
            Section::Horas => "Horas",
            Section::Paginas => "Páginas",
            Section::Cobros => "Cobros",
            Section::Gastos => "Gastos",
            Section::Marketing => "Marketing",
            Section::Chat => "Chat v3",
            Section::Revision => "Revisión",
            Section::MiNegocio => "Mi negocio",
        }
    }

    fn area(self) -> Area {
        match self {
            Section::Resumen | Section::Alertas => Area::Inicio,
            Section::Leads
            | Section::Clientes
            | Section::Propuestas
            | Section::Cotizaciones
            | Section::Facturas => Area::Ventas,
            Section::Proyectos | Section::Tareas | Section::Horas | Section::Paginas => {
                Area::Trabajo
            }
            Section::Cobros | Section::Gastos => Area::Dinero,
            Section::Marketing | Section::Chat | Section::Revision => Area::Crecer,
            Section::MiNegocio => Area::Negocio,
        }
    }

    fn primary_create(self) -> (&'static str, ModalKind) {
        match self {
            Section::Leads => ("+ Nuevo lead", ModalKind::NewLead),
            Section::Clientes => ("+ Nuevo cliente", ModalKind::NewCustomer),
            Section::Propuestas => ("+ Nueva propuesta", ModalKind::NewDoc("proposal")),
            Section::Cotizaciones => ("+ Nueva cotización", ModalKind::NewDoc("quote")),
            Section::Proyectos => ("+ Nuevo proyecto", ModalKind::NewProject),
            Section::Tareas => ("+ Nueva tarea", ModalKind::NewTask),
            Section::Paginas => ("+ Nueva página", ModalKind::NewPage),
            Section::Gastos => ("+ Nuevo gasto", ModalKind::NewExpense),
            Section::Marketing => ("+ Nueva campaña", ModalKind::NewCampaign),
            Section::Chat => ("+ Nuevo mensaje", ModalKind::NewChat),
            _ => ("+ Nueva factura", ModalKind::NewDoc("invoice")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    Login,
    NewCustomer,
    NewLead,
    NewProject,
    NewTask,
    NewDoc(&'static str),
    NewExpense,
    NewCampaign,
    NewPage,
    NewChat,
    SetBcvRate,
    CommandPalette,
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
    pub annotations: Vec<VisualAnnotation>,
    pub bcv_rate: f64,
    pub session_email: Option<String>,
    pub theme: AppTheme,
    pub active_section: Section,
    pub timer_started_at: Option<Instant>,
    pub active_modal: Option<ModalKind>,
    pub status_banner: String,
    pub syncing: bool,
    // Campos de texto nativos HeroUI reutilizados por los modales
    in_1: Entity<InputState>,
    in_2: Entity<InputState>,
    in_3: Entity<InputState>,
    in_4: Entity<InputState>,
    in_pass: Entity<InputState>,
    focus_handle: FocusHandle,
}

impl SchwarckApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (db, db_path) = match default_db_path().and_then(|p| {
            let s = p.display().to_string();
            let db = LocalDb::open(&p)?;
            Ok((db, s))
        }) {
            Ok(v) => v,
            Err(_) => (
                LocalDb::open_in_memory().expect("SQLite fallback"),
                ":memory:".to_string(),
            ),
        };

        // Sin datos demo automáticos: arranca 100 % limpio desde cero (listo para el 11 de diciembre).
        let theme = match db.get_meta("ui:theme:v1").ok().flatten().as_deref() {
            Some("dark") => AppTheme::Dark,
            _ => AppTheme::Light,
        };
        ComponentTheme::change(
            if theme.is_dark() {
                ComponentThemeMode::Dark
            } else {
                ComponentThemeMode::Light
            },
            Some(window),
            cx,
        );

        let snapshot = db.dashboard_snapshot().unwrap_or_default();
        let stats = db.stats().unwrap_or_default();
        let dnd_prefs = db.load_dnd_prefs().unwrap_or_default();
        let dnd_status = evaluate_dnd(&dnd_prefs, chrono::Local::now());
        let dismissed = db.load_dismissed_notifications().unwrap_or_default();
        let notifications = build_unified_notifications(&snapshot, &dismissed);
        let chat_messages = db.list_chat_messages().unwrap_or_default();
        let annotations = db.list_annotations().unwrap_or_default();
        let bcv_rate = db.load_bcv_rate().unwrap_or(52.40);
        let session_email = db
            .load_auth_session()
            .ok()
            .flatten()
            .and_then(|s| s.user_email);

        let in_1 = cx.new(|cx| InputState::new(window, cx));
        let in_2 = cx.new(|cx| InputState::new(window, cx));
        let in_3 = cx.new(|cx| InputState::new(window, cx));
        let in_4 = cx.new(|cx| InputState::new(window, cx));
        let in_pass = cx.new(|cx| InputState::new(window, cx).masked(true));

        Self {
            db,
            db_path,
            snapshot,
            stats,
            notifications,
            dnd_prefs,
            dnd_status,
            chat_messages,
            annotations,
            bcv_rate,
            session_email,
            theme,
            active_section: Section::Resumen,
            timer_started_at: None,
            active_modal: None,
            status_banner: "Base de datos limpia · Listo para operar".into(),
            syncing: false,
            in_1,
            in_2,
            in_3,
            in_4,
            in_pass,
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
        self.chat_messages = self.db.list_chat_messages().unwrap_or_default();
        self.annotations = self.db.list_annotations().unwrap_or_default();
        self.bcv_rate = self.db.load_bcv_rate().unwrap_or(52.40);
        self.session_email = self
            .db
            .load_auth_session()
            .ok()
            .flatten()
            .and_then(|s| s.user_email);
        self.status_banner = msg.into();
        cx.notify();
    }

    pub fn go_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.active_section = section;
        self.active_modal = None;
        cx.notify();
    }

    pub fn go_area(&mut self, area: Area, cx: &mut Context<Self>) {
        if self.active_section.area() != area {
            if let Some(&first) = area.sections().first() {
                self.active_section = first;
            }
        }
        self.active_modal = None;
        cx.notify();
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = if self.theme.is_dark() {
            AppTheme::Light
        } else {
            AppTheme::Dark
        };
        let _ = self
            .db
            .set_meta("ui:theme:v1", if self.theme.is_dark() { "dark" } else { "light" });
        ComponentTheme::change(
            if self.theme.is_dark() {
                ComponentThemeMode::Dark
            } else {
                ComponentThemeMode::Light
            },
            Some(window),
            cx,
        );
        cx.notify();
    }

    pub fn open_modal(&mut self, kind: ModalKind, window: &mut Window, cx: &mut Context<Self>) {
        let default_1 = match kind {
            ModalKind::SetBcvRate => format!("{:.2}", self.bcv_rate),
            ModalKind::Login => self.session_email.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let default_2 = match kind {
            ModalKind::NewTask => today_iso(),
            _ => String::new(),
        };
        let default_3 = match kind {
            ModalKind::NewDoc(_) => "16".to_string(),
            ModalKind::NewTask => "normal".to_string(),
            _ => String::new(),
        };
        self.in_1.update(cx, |s, cx| s.set_value(default_1, window, cx));
        self.in_2.update(cx, |s, cx| s.set_value(default_2, window, cx));
        self.in_3.update(cx, |s, cx| s.set_value(default_3, window, cx));
        self.in_4.update(cx, |s, cx| s.set_value("", window, cx));
        self.in_pass.update(cx, |s, cx| s.set_value("", window, cx));
        self.active_modal = Some(kind);
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.active_modal = None;
        cx.notify();
    }

    pub fn submit_modal(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.active_modal else {
            return;
        };
        let v1 = self.in_1.read(cx).value().trim().to_string();
        let v2 = self.in_2.read(cx).value().trim().to_string();
        let v3 = self.in_3.read(cx).value().trim().to_string();
        let v4 = self.in_4.read(cx).value().trim().to_string();
        let vp = self.in_pass.read(cx).value().to_string();

        match kind {
            ModalKind::Login => {
                if v1.is_empty() || vp.is_empty() {
                    self.status_banner = "Escribe tu correo y contraseña de Supabase".into();
                    cx.notify();
                    return;
                }
                let db = self.db.clone();
                let res = std::thread::spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(async move {
                        let mut client =
                            schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                        let session = client
                            .sign_in_password(&v1, &vp)
                            .await
                            .map_err(|e| e.to_string())?;
                        db.save_auth_session(&session).map_err(|e| e.to_string())?;
                        let rep = client.sync_crm(&db).await.map_err(|e| e.to_string())?;
                        Ok::<String, String>(format!(
                            "Sesión iniciada ({}) · Sync: {} subidos, {} descargados",
                            session.user_email.unwrap_or(v1),
                            rep.pushed,
                            rep.pulled
                        ))
                    })
                })
                .join();
                self.active_modal = None;
                match res {
                    Ok(Ok(msg)) => self.reload(msg, cx),
                    Ok(Err(e)) => self.reload(format!("Error de acceso: {e}"), cx),
                    Err(_) => self.reload("Error interno de autenticación", cx),
                }
                return;
            }
            ModalKind::NewCustomer => {
                if v1.is_empty() {
                    self.status_banner = "El nombre del cliente es obligatorio".into();
                    cx.notify();
                    return;
                }
                let _ = self.db.save_customer(Customer {
                    name: v1.clone(),
                    company: v2,
                    email: v3,
                    phone: v4,
                    currency: "USD".into(),
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Clientes;
                self.reload(format!("Cliente '{v1}' guardado en SQLite + outbox"), cx);
            }
            ModalKind::NewLead => {
                if v1.is_empty() {
                    self.status_banner = "El nombre del lead es obligatorio".into();
                    cx.notify();
                    return;
                }
                let _ = self.db.save_lead(Lead {
                    name: v1.clone(),
                    company: v2,
                    value: parse_amount(&v3),
                    source: if v4.is_empty() { "Directo".into() } else { v4 },
                    stage: "new".into(),
                    currency: "USD".into(),
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Leads;
                self.reload(format!("Lead '{v1}' guardado en SQLite + outbox"), cx);
            }
            ModalKind::NewProject => {
                if v1.is_empty() {
                    self.status_banner = "El nombre del proyecto es obligatorio".into();
                    cx.notify();
                    return;
                }
                let cust_id = self
                    .snapshot
                    .customers
                    .first()
                    .map(|c| c.id.clone())
                    .unwrap_or_default();
                let _ = self.db.save_project(Project {
                    name: v1.clone(),
                    customer_id: cust_id,
                    status: "active".into(),
                    budget: parse_amount(&v2),
                    hourly_rate: parse_amount(&v3).max(40.0),
                    currency: "USD".into(),
                    due_date: if v4.is_empty() { today_iso() } else { v4 },
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Proyectos;
                self.reload(format!("Proyecto '{v1}' creado"), cx);
            }
            ModalKind::NewTask => {
                if v1.is_empty() {
                    self.status_banner = "Escribe el título de la tarea".into();
                    cx.notify();
                    return;
                }
                let prj_id = self
                    .snapshot
                    .projects
                    .first()
                    .map(|p| p.id.clone())
                    .unwrap_or_default();
                let _ = self.db.save_task(Task {
                    project_id: prj_id,
                    title: v1.clone(),
                    status: "todo".into(),
                    priority: if v3.is_empty() { "normal".into() } else { v3 },
                    due_date: if v2.is_empty() { today_iso() } else { v2 },
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Tareas;
                self.reload(format!("Tarea '{v1}' creada"), cx);
            }
            ModalKind::NewDoc(doc_type) => {
                let desc = if v1.is_empty() { "Servicio profesional".to_string() } else { v1 };
                let price = parse_amount(&v2);
                let tax_rate = parse_amount(&v3);
                let customer_id = self
                    .snapshot
                    .customers
                    .first()
                    .map(|c| c.id.clone())
                    .unwrap_or_default();
                let _ = self.db.save_doc(DocRecord {
                    doc_type: doc_type.into(),
                    status: "draft".into(),
                    customer_id,
                    currency: "USD".into(),
                    issue_date: today_iso(),
                    notes: v4,
                    items: vec![DocLineItem {
                        description: desc,
                        qty: 1.0,
                        price,
                    }],
                    tax: if tax_rate > 0.0 { Some(DocTax { rate: tax_rate }) } else { None },
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = match doc_type {
                    "quote" => Section::Cotizaciones,
                    "proposal" => Section::Propuestas,
                    _ => Section::Facturas,
                };
                self.reload("Documento guardado en SQLite + outbox", cx);
            }
            ModalKind::NewExpense => {
                if v1.is_empty() {
                    self.status_banner = "Describe el concepto del gasto".into();
                    cx.notify();
                    return;
                }
                let _ = self.db.save_expense(Expense {
                    concept: v1.clone(),
                    category: if v2.is_empty() { "Operación".into() } else { v2 },
                    vendor: if v3.is_empty() { "General".into() } else { v3 },
                    date: today_iso(),
                    amount: parse_amount(&v4),
                    currency: "USD".into(),
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Gastos;
                self.reload(format!("Gasto '{v1}' registrado"), cx);
            }
            ModalKind::NewCampaign => {
                if v1.is_empty() {
                    return;
                }
                let _ = self.db.save_campaign(Campaign {
                    name: v1.clone(),
                    channel: if v2.is_empty() { "Instagram".into() } else { v2 },
                    budget: parse_amount(&v3),
                    status: "active".into(),
                    currency: "USD".into(),
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Marketing;
                self.reload(format!("Campaña '{v1}' creada"), cx);
            }
            ModalKind::NewPage => {
                if v1.is_empty() {
                    return;
                }
                let _ = self.db.save_page(Page {
                    title: v1.clone(),
                    icon: "📝".into(),
                    summary: v2,
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Paginas;
                self.reload(format!("Página '{v1}' guardada"), cx);
            }
            ModalKind::NewChat => {
                if v2.is_empty() {
                    return;
                }
                let _ = self.db.save_chat_message(ChatMessage {
                    client_id: String::new(),
                    author: if v1.is_empty() { "Schwarck Estudio".into() } else { v1 },
                    body: v2,
                    ..Default::default()
                });
                self.active_modal = None;
                self.active_section = Section::Chat;
                self.reload("Mensaje guardado e indexado en FTS5", cx);
            }
            ModalKind::SetBcvRate => {
                let rate = parse_amount(&v1);
                if rate > 0.0 {
                    let _ = self.db.save_bcv_rate(rate);
                    self.active_modal = None;
                    self.reload(format!("Tasa BCV actualizada a Bs. {rate:.2} / USD"), cx);
                }
            }
            ModalKind::CommandPalette => {
                self.active_modal = None;
                cx.notify();
            }
        }
    }

    pub fn convert_lead(&mut self, lead_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(c)) = self.db.convert_lead_to_customer(lead_id) {
            self.reload(format!("Lead convertido en cliente: {}", c.name), cx);
        }
    }

    pub fn cycle_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(t)) = self.db.cycle_task_status(task_id) {
            self.reload(format!("Tarea '{}' actualizada", t.title), cx);
        }
    }

    pub fn bill_project_hours(&mut self, project_id: &str, cx: &mut Context<Self>) {
        match self.db.bill_unbilled_hours(project_id) {
            Ok(Some(doc_id)) => {
                self.active_section = Section::Facturas;
                self.reload(format!("billWork: borrador {doc_id} generado en Facturas"), cx);
            }
            _ => self.reload("Sin horas facturables pendientes", cx),
        }
    }

    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(started) = self.timer_started_at.take() {
            let mins = (started.elapsed().as_secs() / 60).max(1);
            self.quick_add_time(mins, cx);
        } else {
            self.timer_started_at = Some(Instant::now());
            self.status_banner = "Cronómetro en marcha · Pulsa de nuevo para guardar".into();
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
            description: "Bloque de trabajo registrado".into(),
            date: today_iso(),
            minutes,
            rate,
            billable: true,
            ..Default::default()
        });
        self.reload(format!("+{minutes} min registrados"), cx);
    }

    pub fn record_payment(&mut self, doc_id: &str, amount: f64, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.record_doc_payment(doc_id, amount, "Transferencia / Zelle") {
            self.reload(format!("Cobro de ${amount:.2} registrado"), cx);
        }
    }

    pub fn share_doc_link(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(url)) = self.db.ensure_doc_share_url(doc_id) {
            cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
            self.reload(format!("Enlace copiado: {url}"), cx);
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
        if let Ok(path) = export_doc_pdf_to_dir(&pdf_dir, &doc, cust.as_ref()) {
            let p_str = path.display().to_string();
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &p_str])
                .spawn();
            self.status_banner = format!("PDF vectorial abierto: {p_str}");
            cx.notify();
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
        if let Ok(path) = export_statement_pdf_to_dir(&pdf_dir, &st) {
            let p_str = path.display().to_string();
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &p_str])
                .spawn();
            self.status_banner = format!(
                "Estado de cuenta PDF abierto ({} · ${:.2} / Bs. {:.2})",
                st.customer.name, st.total_due_usd, st.total_due_ves
            );
            cx.notify();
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
            format!("Recordatorio WhatsApp abierto (${:.2} / Bs. {:.2})", st.total_due_usd, st.total_due_ves),
            cx,
        );
    }

    pub fn delete_row(&mut self, tbl: &str, id: &str, label: &str, cx: &mut Context<Self>) {
        let _ = self.db.delete_crm_local(tbl, id);
        self.reload(label, cx);
    }

    pub fn dismiss_notification(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.db.dismiss_notification(id);
        self.reload("Aviso descartado", cx);
    }

    pub fn restore_notifications(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.clear_dismissed_notifications();
        self.reload("Avisos restaurados", cx);
    }

    pub fn toggle_dnd_schedule(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = !p.enabled;
        p.start = "19:00".into();
        p.end = "09:00".into();
        p.weekends = true;
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload(if p.enabled { "Turno silencioso activado" } else { "Turno desactivado" }, cx);
    }

    pub fn pause_dnd_1h(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.paused_until = Some(pause_until_hours(1));
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Avisos pausados por 1 hora", cx);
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
            "Documentos" => Section::Facturas,
            "Leads" => Section::Leads,
            "Proyectos" => Section::Proyectos,
            "Marketing" => Section::Marketing,
            "Clientes" => Section::Clientes,
            _ => Section::Resumen,
        };
        self.go_section(target, cx);
    }

    pub fn convert_chat_to_task(&mut self, msg_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(t)) = self.db.convert_message_to_task(msg_id) {
            self.reload(format!("Mensaje convertido en tarea: {}", t.title), cx);
        }
    }

    pub fn quick_add_annotation(&mut self, cx: &mut Context<Self>) {
        let n = self.annotations.len() + 1;
        let _ = self.db.save_annotation(VisualAnnotation {
            content_id: "pieza_activa".into(),
            x: ((n as f64 * 0.23) % 0.78) + 0.10,
            y: ((n as f64 * 0.31) % 0.68) + 0.14,
            timestamp_ms: Some((n as u64) * 3_000),
            author: "Schwarck Estudio".into(),
            note: format!("Observación visual #{n}"),
            resolved: false,
            ..Default::default()
        });
        self.reload(format!("Pin #{n} guardado"), cx);
    }

    pub fn toggle_annotation(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.toggle_annotation_resolved(id) {
            self.reload("Estado del pin actualizado", cx);
        }
    }

    pub fn export_backup_json(&mut self, cx: &mut Context<Self>) {
        let dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("backups")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_backups"));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("schwarck-backup-{}.json", today_iso()));
        if let Ok(json) = self.db.export_json_backup()
            && std::fs::write(&path, json).is_ok()
        {
            self.status_banner = format!("Backup guardado en: {}", path.display());
            cx.notify();
        }
    }

    pub fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        if let Ok(p) = default_db_path()
            && let Some(dir) = p.parent()
        {
            let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
        }
        cx.notify();
    }

    pub fn wipe_local_database(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.wipe_all();
        self.reload("SQLite local reiniciada a 0 filas", cx);
    }

    pub fn trigger_sync(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        cx.notify();

        let db = self.db.clone();
        let res = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(async move {
                let mut client =
                    schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                if let Ok(Some(sess)) = db.load_auth_session() {
                    client.set_access_token(Some(sess.access_token.clone()));
                    match client.sync_crm(&db).await {
                        Ok(r) => return Ok(format!("Sync OK: {} subidos · {} descargados", r.pushed, r.pulled)),
                        Err(_) if !sess.refresh_token.is_empty() => {
                            let renewed = client
                                .refresh_session(&sess.refresh_token)
                                .await
                                .map_err(|e| e.to_string())?;
                            let _ = db.save_auth_session(&renewed);
                            let r = client.sync_crm(&db).await.map_err(|e| e.to_string())?;
                            return Ok(format!("Sync OK: {} subidos · {} descargados", r.pushed, r.pulled));
                        }
                        Err(e) => return Err(e.to_string()),
                    }
                }
                Err("Inicia sesión primero con tu cuenta del estudio".into())
            })
        })
        .join();

        self.syncing = false;
        let msg = match res {
            Ok(Ok(ok)) => ok,
            Ok(Err(e)) => e,
            Err(_) => "Error interno de sincronización".into(),
        };
        self.reload(msg, cx);
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        if ev.keystroke.modifiers.control && key.eq_ignore_ascii_case("k") {
            if self.active_modal == Some(ModalKind::CommandPalette) {
                self.close_modal(cx);
            } else {
                self.open_modal(ModalKind::CommandPalette, window, cx);
            }
            return;
        }
        if key == "escape" && self.active_modal.is_some() {
            self.close_modal(cx);
        }
    }

    fn render_modal(&self, kind: ModalKind, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        if kind == ModalKind::CommandPalette {
            let q = self.in_1.read(cx).value().to_lowercase();
            let all_sections: Vec<Section> = Area::ALL
                .iter()
                .flat_map(|a| a.sections().iter().copied())
                .filter(|s| q.is_empty() || s.label().to_lowercase().contains(&q))
                .collect();

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .flex()
                .items_start()
                .justify_center()
                .pt(px(88.0))
                .child(
                    div()
                        .w(px(520.0))
                        .rounded(px(26.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .p(px(18.0))
                        .shadow(p.overlay_shadow())
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Buscar en Negocio"))
                                .child(
                                    hero_button("cmd-close", "ESC", BtnVariant::Secondary, p)
                                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))),
                                ),
                        )
                        .child(Input::new(&self.in_1))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(all_sections.into_iter().take(12).map(|sec| {
                                    hero_button(
                                        ElementId::Name(format!("pal-{}", sec.label()).into()),
                                        format!("{} · {}", sec.area().label(), sec.label()),
                                        BtnVariant::Secondary,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.go_section(sec, cx);
                                    }))
                                })),
                        ),
                );
        }

        let (heading, subtitle, fields): (&str, &str, Vec<(&str, &Entity<InputState>)>) = match kind {
            ModalKind::Login => (
                "Entrar a Schwarck Supabase",
                "Usa tu correo y contraseña de administrador del estudio.",
                vec![("Correo electrónico", &self.in_1), ("Contraseña", &self.in_pass)],
            ),
            ModalKind::NewCustomer => (
                "Nuevo cliente",
                "Se guarda al instante en SQLite WAL y se sincroniza con Supabase.",
                vec![
                    ("Nombre completo *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Correo electrónico", &self.in_3),
                    ("Teléfono (WhatsApp)", &self.in_4),
                ],
            ),
            ModalKind::NewLead => (
                "Nuevo lead",
                "Registra un prospecto en tu pipeline de Ventas.",
                vec![
                    ("Nombre *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Valor estimado (USD)", &self.in_3),
                    ("Fuente (WhatsApp, Instagram, Referido)", &self.in_4),
                ],
            ),
            ModalKind::NewProject => (
                "Nuevo proyecto",
                "Configura presupuesto y tarifa por hora para billWork.",
                vec![
                    ("Nombre del proyecto *", &self.in_1),
                    ("Presupuesto (USD)", &self.in_2),
                    ("Tarifa por hora (USD)", &self.in_3),
                    ("Fecha de entrega (YYYY-MM-DD)", &self.in_4),
                ],
            ),
            ModalKind::NewTask => (
                "Nueva tarea",
                "Aparecerá inmediatamente en Resumen y Trabajo.",
                vec![
                    ("Título de la tarea *", &self.in_1),
                    ("Fecha de entrega (YYYY-MM-DD)", &self.in_2),
                    ("Prioridad (normal / high)", &self.in_3),
                ],
            ),
            ModalKind::NewDoc(t) => (
                match t {
                    "quote" => "Nueva cotización",
                    "proposal" => "Nueva propuesta",
                    _ => "Nueva factura",
                },
                "Nace como borrador offline y puedes exportar su PDF vectorial al instante.",
                vec![
                    ("Concepto / servicio principal *", &self.in_1),
                    ("Monto (USD)", &self.in_2),
                    ("IVA % (0 si exento)", &self.in_3),
                    ("Notas / condiciones de pago", &self.in_4),
                ],
            ),
            ModalKind::NewExpense => (
                "Nuevo gasto",
                "Registra una salida operativa en USD.",
                vec![
                    ("Concepto *", &self.in_1),
                    ("Categoría (Infraestructura, Software…)", &self.in_2),
                    ("Proveedor", &self.in_3),
                    ("Monto (USD)", &self.in_4),
                ],
            ),
            ModalKind::NewCampaign => (
                "Nueva campaña",
                "Campaña de marketing en Crecer.",
                vec![
                    ("Nombre de la campaña *", &self.in_1),
                    ("Canal (Instagram, Meta Ads…)", &self.in_2),
                    ("Presupuesto (USD)", &self.in_3),
                ],
            ),
            ModalKind::NewPage => (
                "Nueva página",
                "SOP, guía o nota operativa interna.",
                vec![("Título *", &self.in_1), ("Resumen / contenido", &self.in_2)],
            ),
            ModalKind::NewChat => (
                "Nuevo mensaje (Chat v3)",
                "Se indexa automáticamente en SQLite FTS5.",
                vec![("Autor", &self.in_1), ("Mensaje *", &self.in_2)],
            ),
            ModalKind::SetBcvRate => (
                "Actualizar tasa BCV (F4)",
                "Se usa para Estados de Cuenta PDF y recordatorios WhatsApp USD/VES.",
                vec![("Bolívares por 1 USD (ej. 52.40)", &self.in_1)],
            ),
            ModalKind::CommandPalette => unreachable!(),
        };

        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(p.backdrop)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(460.0))
                    .rounded(px(28.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .p(px(24.0))
                    .shadow(p.overlay_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(heading))
                            .child(div().text_xs().text_color(p.muted).child(subtitle)),
                    )
                    .children(fields.into_iter().map(|(label, state)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(label))
                            .child(Input::new(state))
                    }))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .mt(px(6.0))
                            .child(
                                hero_button("modal-cancel", "Cancelar", BtnVariant::Secondary, p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))),
                            )
                            .child(
                                hero_button(
                                    "modal-submit",
                                    if kind == ModalKind::Login { "Entrar y sincronizar" } else { "Guardar" },
                                    BtnVariant::Primary,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| this.submit_modal(cx))),
                            ),
                    ),
            )
    }
}

impl Render for SchwarckApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let active_sec = self.active_section;
        let active_area = active_sec.area();
        let (create_label, create_kind) = active_sec.primary_create();
        let alerts_count = self.notifications.len();

        let body = match active_sec {
            Section::Resumen => views::render_inicio(self, p, cx).into_any_element(),
            Section::Alertas => views::render_alertas(self, p, cx).into_any_element(),
            Section::Leads => views::render_leads(self, p, cx).into_any_element(),
            Section::Clientes => views::render_clientes(self, p, cx).into_any_element(),
            Section::Propuestas => {
                views::render_documentos(self, "proposal", "Propuestas", p, cx).into_any_element()
            }
            Section::Cotizaciones => {
                views::render_documentos(self, "quote", "Cotizaciones", p, cx).into_any_element()
            }
            Section::Facturas => {
                views::render_documentos(self, "invoice", "Facturas", p, cx).into_any_element()
            }
            Section::Cobros => {
                views::render_documentos(self, "invoice", "Cobros y Facturas", p, cx)
                    .into_any_element()
            }
            Section::Proyectos => views::render_proyectos(self, p, cx).into_any_element(),
            Section::Tareas => views::render_tareas(self, p, cx).into_any_element(),
            Section::Horas => views::render_horas(self, p, cx).into_any_element(),
            Section::Paginas => views::render_paginas(self, p, cx).into_any_element(),
            Section::Gastos => views::render_gastos(self, p, cx).into_any_element(),
            Section::Marketing => views::render_marketing(self, p, cx).into_any_element(),
            Section::Chat => views::render_chat(self, p, cx).into_any_element(),
            Section::Revision => views::render_revision(self, p, cx).into_any_element(),
            Section::MiNegocio => views::render_negocio_ajustes(self, p, cx).into_any_element(),
        };

        let area_sections = active_area.sections();

        let mut root = div()
            .key_context("SchwarckApp")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .bg(p.bg)
            .text_color(p.fg)
            .flex()
            .flex_col()
            // ── Isla Flotante Superior (réplica exacta de `Island` en src/ui/negocio/App.jsx) ──
            .child(
                div()
                    .w_full()
                    .px(px(24.0))
                    .pt(px(14.0))
                    .pb(px(10.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1360.0))
                            .rounded_full()
                            .bg(p.glass)
                            .border_1()
                            .border_color(p.border)
                            .p(px(6.0))
                            .shadow(p.overlay_shadow())
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            // Monograma Schwarck
                            .child(
                                div()
                                    .id("brand-logo")
                                    .w(px(34.0))
                                    .h(px(34.0))
                                    .rounded_full()
                                    .bg(p.accent)
                                    .text_color(p.accent_fg)
                                    .text_sm()
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.go_section(Section::Resumen, cx);
                                    }))
                                    .child("S"),
                            )
                            // Segmento de 6 zonas (`Inicio`, `Ventas`, `Trabajo`, `Dinero`, `Crecer`, `Negocio`)
                            .child(
                                div()
                                    .rounded_full()
                                    .bg(p.surface_tertiary)
                                    .p(px(3.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children(Area::ALL.iter().copied().map(|area| {
                                        let is_cur = area == active_area;
                                        div()
                                            .id(ElementId::Name(format!("zone-{}", area.label()).into()))
                                            .px(px(13.0))
                                            .py(px(6.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(if is_cur { p.segment } else { hsla(0.0, 0.0, 0.0, 0.0) })
                                            .text_color(if is_cur { p.segment_fg } else { p.muted })
                                            .text_xs()
                                            .font_weight(if is_cur { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                            .shadow(if is_cur { p.segment_shadow() } else { vec![] })
                                            .hover(move |s| {
                                                if is_cur {
                                                    s
                                                } else {
                                                    s.text_color(p.fg)
                                                }
                                            })
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                this.go_area(area, cx);
                                            }))
                                            .child(area.label())
                                    })),
                            )
                            .child(div().flex_1())
                            // Herramientas derechas de la isla
                            .child(
                                icon_pill("isl-search", "🔍 Ctrl+K", false, p).on_click(cx.listener(
                                    |this, _ev, w, cx| {
                                        this.open_modal(ModalKind::CommandPalette, w, cx);
                                    },
                                )),
                            )
                            .child(
                                icon_pill(
                                    "isl-alerts",
                                    if self.dnd_status.active {
                                        format!("🔕 {alerts_count}")
                                    } else if alerts_count > 0 {
                                        format!("🔔 {alerts_count}")
                                    } else {
                                        "🔔".to_string()
                                    },
                                    self.dnd_status.active || alerts_count > 0,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.go_section(Section::Alertas, cx);
                                })),
                            )
                            .child(
                                icon_pill(
                                    "isl-timer",
                                    if self.timer_started_at.is_some() {
                                        "● Cronómetro"
                                    } else {
                                        "⏱"
                                    },
                                    self.timer_started_at.is_some(),
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.toggle_timer(cx);
                                })),
                            )
                            .child(
                                icon_pill(
                                    "isl-sync",
                                    if self.syncing {
                                        "↻ ..."
                                    } else if self.session_email.is_some() {
                                        "☁ Sync"
                                    } else {
                                        "☁ Entrar"
                                    },
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, w, cx| {
                                    if this.session_email.is_some() {
                                        this.trigger_sync(cx);
                                    } else {
                                        this.open_modal(ModalKind::Login, w, cx);
                                    }
                                })),
                            )
                            // Botón principal `+ Crear` (cian sólido con texto oscuro)
                            .child(
                                hero_button("isl-create", create_label, BtnVariant::Primary, p)
                                    .on_click(cx.listener(move |this, _ev, w, cx| {
                                        this.open_modal(create_kind, w, cx);
                                    })),
                            )
                            // Selector de tema Claro / Oscuro AMOLED
                            .child(
                                icon_pill(
                                    "isl-theme",
                                    if self.theme.is_dark() { "☀ Claro" } else { "☾ Oscuro" },
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, w, cx| {
                                    this.toggle_theme(w, cx);
                                })),
                            ),
                    ),
            )
            // ── Cuerpo central scrolleable con AreaTabs (Segment) + Vista ──
            .child(
                div()
                    .id("main-scroll")
                    .flex_1()
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(28.0))
                    .pb(px(36.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1220.0))
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .pt(px(8.0))
                            // Pestañas segmentadas de la zona (`AreaTabs`)
                            .child(if area_sections.len() > 1 {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .rounded_full()
                                            .bg(p.surface_tertiary)
                                            .p(px(4.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(3.0))
                                            .children(area_sections.iter().copied().map(|sec| {
                                                let is_cur = sec == active_sec;
                                                div()
                                                    .id(ElementId::Name(format!("tab-{}", sec.label()).into()))
                                                    .px(px(14.0))
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(if is_cur { p.segment } else { hsla(0.0, 0.0, 0.0, 0.0) })
                                                    .text_color(if is_cur { p.segment_fg } else { p.muted })
                                                    .text_xs()
                                                    .font_weight(if is_cur { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                    .shadow(if is_cur { p.segment_shadow() } else { vec![] })
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        this.go_section(sec, cx);
                                                    }))
                                                    .child(sec.label())
                                            })),
                                    )
                                    .child(soft_chip(self.status_banner.clone(), Tone::Default, p))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .justify_end()
                                    .child(soft_chip(self.status_banner.clone(), Tone::Default, p))
                                    .into_any_element()
                            })
                            // Pantalla activa
                            .child(body),
                    ),
            );

        if let Some(modal) = self.active_modal {
            root = root.child(self.render_modal(modal, p, cx));
        }

        // Fondo raíz fallback por si GPUI necesita color opaco
        let _ = rgb(0xf1f2f3);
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
        let bounds = Bounds::centered(None, size(px(1320.0), px(820.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| SchwarckApp::new(window, cx));
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
                cx.new(|cx| Root::new(view, window, cx))
            },
        );
    });
}
