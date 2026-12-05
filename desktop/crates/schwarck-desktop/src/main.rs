#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — Réplica completa en Rust + GPUI de `/admin/negocio/` (0 % Chromium).
//! Construido sobre el crate reutilizable `schwarck-ui` (HeroUI Schwarck, 120 FPS `AnimationExt`,
//! transiciones entre pantallas, toasts flotantes, cronómetro vivo cada segundo y Catálogo UI).

mod catalog_view;
mod views;

use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, ElementId, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions, div, hsla, px, size,
};
use gpui_component::input::{Input, InputState};
use gpui_component::{Root, Theme as ComponentTheme, ThemeMode as ComponentThemeMode};
use schwarck_core::chat::ChatMessage;
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::finance::{DocTax, parse_amount};
use schwarck_core::markup::VisualAnnotation;
use schwarck_core::models::{
    Campaign, CatalogItem, Customer, DashboardSnapshot, DocLineItem, DocRecord, Expense, Lead,
    Page, PayTemplate, Project, Task, TimeEntry, build_whatsapp_reminder, today_iso,
};
use schwarck_core::notifications::{
    DndPrefs, DndStatus, StudioNotification, build_unified_notifications, evaluate_dnd,
    pause_until_hours,
};
use schwarck_core::{DEFAULT_SUPABASE_KEY, default_db_path};
use schwarck_pdf::{export_doc_pdf_to_dir, export_statement_pdf_to_dir};
use schwarck_ui::{
    AppTheme, BtnVariant, Palette, Tone, animate_live_dot, animate_modal_enter,
    animate_screen_enter, close_button, hero_button, icon_pill, kbd, segment_pill, segment_tray,
    toast_banner,
};
use std::time::{Duration, Instant};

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
                Section::Catalogo,
            ],
            Area::Trabajo => &[
                Section::Proyectos,
                Section::Tareas,
                Section::Horas,
                Section::Paginas,
            ],
            Area::Dinero => &[Section::Cobros, Section::Gastos],
            Area::Crecer => &[Section::Marketing, Section::Chat, Section::Revision],
            Area::Negocio => &[
                Section::MiNegocio,
                Section::FormasCobro,
                Section::CatalogoUi,
            ],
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
    Catalogo,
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
    FormasCobro,
    CatalogoUi,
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
            Section::Catalogo => "Catálogo",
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
            Section::FormasCobro => "Formas de cobro",
            Section::CatalogoUi => "Catálogo UI",
        }
    }

    fn area(self) -> Area {
        match self {
            Section::Resumen | Section::Alertas => Area::Inicio,
            Section::Leads
            | Section::Clientes
            | Section::Propuestas
            | Section::Cotizaciones
            | Section::Facturas
            | Section::Catalogo => Area::Ventas,
            Section::Proyectos | Section::Tareas | Section::Horas | Section::Paginas => {
                Area::Trabajo
            }
            Section::Cobros | Section::Gastos => Area::Dinero,
            Section::Marketing | Section::Chat | Section::Revision => Area::Crecer,
            Section::MiNegocio | Section::FormasCobro | Section::CatalogoUi => Area::Negocio,
        }
    }

    fn primary_create(self) -> (&'static str, ModalKind) {
        match self {
            Section::Leads => ("+ Nuevo lead", ModalKind::NewLead),
            Section::Clientes => ("+ Nuevo cliente", ModalKind::NewCustomer),
            Section::Propuestas => ("+ Nueva propuesta", ModalKind::NewDoc("proposal")),
            Section::Cotizaciones => ("+ Nueva cotización", ModalKind::NewDoc("quote")),
            Section::Catalogo => ("+ Nuevo servicio", ModalKind::NewCatalogItem),
            Section::Proyectos => ("+ Nuevo proyecto", ModalKind::NewProject),
            Section::Tareas => ("+ Nueva tarea", ModalKind::NewTask),
            Section::Paginas => ("+ Nueva página", ModalKind::NewPage),
            Section::Gastos => ("+ Nuevo gasto", ModalKind::NewExpense),
            Section::Marketing => ("+ Nueva campaña", ModalKind::NewCampaign),
            Section::Chat => ("+ Nuevo mensaje", ModalKind::NewChat),
            Section::FormasCobro => ("+ Forma de cobro", ModalKind::NewPayTemplate),
            _ => ("+ Nueva factura", ModalKind::NewDoc("invoice")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    Login,
    NewCustomer,
    NewLead,
    NewCatalogItem,
    NewPayTemplate,
    NewProject,
    NewTask,
    NewDoc(&'static str),
    AddDocLine,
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
    pub home_period: &'static str,
    pub leads_kanban: bool,
    pub tasks_kanban: bool,
    pub cobros_history: bool,
    pub selected_customer_id: Option<String>,
    pub editing_doc_id: Option<String>,
    pub catalog_toggle: bool,
    pub timer_started_at: Option<Instant>,
    pub active_modal: Option<ModalKind>,
    pub syncing: bool,
    // Secuencias para disparar animaciones GPU en cada transición/modal/toast
    pub nav_seq: u64,
    pub modal_seq: u64,
    pub toast_seq: u64,
    pub toast: Option<(u64, String, Tone)>,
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
            home_period: "year",
            leads_kanban: true,
            tasks_kanban: true,
            cobros_history: false,
            selected_customer_id: None,
            editing_doc_id: None,
            catalog_toggle: false,
            timer_started_at: None,
            active_modal: None,
            syncing: false,
            nav_seq: 1,
            modal_seq: 1,
            toast_seq: 0,
            toast: None,
            in_1,
            in_2,
            in_3,
            in_4,
            in_pass,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn timer_clock_text(&self) -> String {
        if let Some(st) = self.timer_started_at {
            let s = st.elapsed().as_secs();
            format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
        } else {
            "00:00:00".into()
        }
    }

    pub fn push_toast(&mut self, msg: impl Into<String>, tone: Tone, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let next_seq = self.toast_seq;
        self.toast = Some((next_seq, msg.into(), tone));
        cx.notify();
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.0 == next_seq) {
                    this.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reload(&mut self, msg: impl Into<String>, tone: Tone, cx: &mut Context<Self>) {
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
        self.push_toast(msg, tone, cx);
    }

    pub fn go_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.active_section != section {
            self.active_section = section;
            self.nav_seq += 1;
        }
        self.active_modal = None;
        cx.notify();
    }

    pub fn go_area(&mut self, area: Area, cx: &mut Context<Self>) {
        if self.active_section.area() != area
            && let Some(&first) = area.sections().first()
        {
            self.active_section = first;
            self.nav_seq += 1;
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
        self.push_toast(
            if self.theme.is_dark() {
                "Tema Oscuro AMOLED activado"
            } else {
                "Tema Claro Schwarck activado"
            },
            Tone::Accent,
            cx,
        );
    }

    pub fn open_modal(&mut self, kind: ModalKind, window: &mut Window, cx: &mut Context<Self>) {
        let default_1 = match kind {
            ModalKind::SetBcvRate => format!("{:.2}", self.bcv_rate),
            ModalKind::Login => self.session_email.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let default_2 = match kind {
            ModalKind::NewTask => today_iso(),
            ModalKind::AddDocLine => "1".into(),
            _ => String::new(),
        };
        let default_3 = match kind {
            ModalKind::NewDoc(_) => "16".into(),
            ModalKind::NewTask => "normal".into(),
            _ => String::new(),
        };
        self.in_1.update(cx, |s, cx| s.set_value(default_1, window, cx));
        self.in_2.update(cx, |s, cx| s.set_value(default_2, window, cx));
        self.in_3.update(cx, |s, cx| s.set_value(default_3, window, cx));
        self.in_4.update(cx, |s, cx| s.set_value("", window, cx));
        self.in_pass.update(cx, |s, cx| s.set_value("", window, cx));
        self.modal_seq += 1;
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
                    self.push_toast("Escribe tu correo y contraseña de Supabase", Tone::Warning, cx);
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
                            "Conectado ({}) · Sync {}↑ / {}↓",
                            session.user_email.unwrap_or(v1),
                            rep.pushed,
                            rep.pulled
                        ))
                    })
                })
                .join();
                self.active_modal = None;
                match res {
                    Ok(Ok(msg)) => self.reload(msg, Tone::Success, cx),
                    Ok(Err(e)) => self.reload(format!("Error de acceso: {e}"), Tone::Danger, cx),
                    Err(_) => self.reload("Error interno de autenticación", Tone::Danger, cx),
                }
            }
            ModalKind::NewCustomer => {
                if v1.is_empty() {
                    self.push_toast("El nombre del cliente es obligatorio", Tone::Warning, cx);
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
                self.go_section(Section::Clientes, cx);
                self.reload(format!("Cliente '{v1}' guardado"), Tone::Success, cx);
            }
            ModalKind::NewLead => {
                if v1.is_empty() {
                    self.push_toast("El nombre del lead es obligatorio", Tone::Warning, cx);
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
                self.go_section(Section::Leads, cx);
                self.reload(format!("Lead '{v1}' añadido al embudo"), Tone::Success, cx);
            }
            ModalKind::NewCatalogItem => {
                if v1.is_empty() {
                    self.push_toast("Escribe el nombre del servicio", Tone::Warning, cx);
                    return;
                }
                let _ = self.db.save_catalog_item(CatalogItem {
                    name: v1.clone(),
                    description: v2,
                    price: parse_amount(&v3),
                    currency: if v4.is_empty() { "USD".into() } else { v4 },
                    ..Default::default()
                });
                self.active_modal = None;
                self.go_section(Section::Catalogo, cx);
                self.reload(format!("Servicio '{v1}' añadido al Catálogo"), Tone::Success, cx);
            }
            ModalKind::NewPayTemplate => {
                if v1.is_empty() {
                    self.push_toast("Escribe el nombre de la forma de cobro", Tone::Warning, cx);
                    return;
                }
                let _ = self.db.save_pay_template(PayTemplate {
                    name: v1.clone(),
                    method: if v2.is_empty() { "Transferencia".into() } else { v2 },
                    details: v3,
                    is_default: false,
                    ..Default::default()
                });
                self.active_modal = None;
                self.go_section(Section::FormasCobro, cx);
                self.reload(format!("Forma de cobro '{v1}' guardada"), Tone::Success, cx);
            }
            ModalKind::NewProject => {
                if v1.is_empty() {
                    self.push_toast("El nombre del proyecto es obligatorio", Tone::Warning, cx);
                    return;
                }
                let cust_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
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
                self.go_section(Section::Proyectos, cx);
                self.reload(format!("Proyecto '{v1}' creado"), Tone::Success, cx);
            }
            ModalKind::NewTask => {
                if v1.is_empty() {
                    self.push_toast("Escribe el título de la tarea", Tone::Warning, cx);
                    return;
                }
                let prj_id = self.snapshot.projects.first().map(|p| p.id.clone()).unwrap_or_default();
                let _ = self.db.save_task(Task {
                    project_id: prj_id,
                    title: v1.clone(),
                    status: "todo".into(),
                    priority: if v3.is_empty() { "normal".into() } else { v3 },
                    due_date: if v2.is_empty() { today_iso() } else { v2 },
                    ..Default::default()
                });
                self.active_modal = None;
                self.go_section(Section::Tareas, cx);
                self.reload(format!("Tarea '{v1}' añadida al tablero"), Tone::Success, cx);
            }
            ModalKind::NewDoc(doc_type) => {
                let desc = if v1.is_empty() { "Servicio profesional".into() } else { v1 };
                let price = parse_amount(&v2);
                let tax_rate = parse_amount(&v3);
                let customer_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
                let _ = self.db.save_doc(DocRecord {
                    doc_type: doc_type.into(),
                    status: "draft".into(),
                    customer_id,
                    currency: "USD".into(),
                    issue_date: today_iso(),
                    notes: v4,
                    items: vec![DocLineItem { description: desc, qty: 1.0, price }],
                    tax: if tax_rate > 0.0 { Some(DocTax { rate: tax_rate }) } else { None },
                    ..Default::default()
                });
                self.active_modal = None;
                let sec = match doc_type {
                    "quote" => Section::Cotizaciones,
                    "proposal" => Section::Propuestas,
                    _ => Section::Facturas,
                };
                self.go_section(sec, cx);
                self.reload("Documento creado en SQLite + outbox", Tone::Success, cx);
            }
            ModalKind::AddDocLine => {
                if let Some(doc_id) = self.editing_doc_id.clone()
                    && !v1.is_empty()
                {
                    let qty = parse_amount(&v2).max(1.0);
                    let price = parse_amount(&v3);
                    let _ = self.db.add_doc_line_item(&doc_id, DocLineItem { description: v1, qty, price });
                    self.active_modal = None;
                    self.reload("Línea añadida al documento", Tone::Success, cx);
                }
            }
            ModalKind::NewExpense => {
                if v1.is_empty() {
                    self.push_toast("Describe el concepto del gasto", Tone::Warning, cx);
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
                self.go_section(Section::Gastos, cx);
                self.reload(format!("Gasto '{v1}' registrado"), Tone::Success, cx);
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
                self.go_section(Section::Marketing, cx);
                self.reload(format!("Campaña '{v1}' creada"), Tone::Success, cx);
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
                self.go_section(Section::Paginas, cx);
                self.reload(format!("Página '{v1}' guardada"), Tone::Success, cx);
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
                self.go_section(Section::Chat, cx);
                self.reload("Mensaje guardado e indexado en FTS5", Tone::Success, cx);
            }
            ModalKind::SetBcvRate => {
                let rate = parse_amount(&v1);
                if rate > 0.0 {
                    let _ = self.db.save_bcv_rate(rate);
                    self.active_modal = None;
                    self.reload(format!("Tasa BCV actualizada: Bs. {rate:.2} / USD"), Tone::Success, cx);
                }
            }
            ModalKind::CommandPalette => self.close_modal(cx),
        }
    }

    pub fn inject_catalog_line(&mut self, doc_id: &str, name: &str, price: f64, cx: &mut Context<Self>) {
        let _ = self.db.add_doc_line_item(
            doc_id,
            DocLineItem {
                description: name.to_string(),
                qty: 1.0,
                price,
            },
        );
        self.reload(format!("Añadido '{name}' (${price:.2}) desde Catálogo"), Tone::Success, cx);
    }

    pub fn move_lead_stage(&mut self, lead_id: &str, stage: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_lead_stage(lead_id, stage) {
            self.reload("Etapa de lead actualizada", Tone::Accent, cx);
        }
    }

    pub fn convert_lead(&mut self, lead_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(c)) = self.db.convert_lead_to_customer(lead_id) {
            self.reload(format!("Lead convertido en cliente: {}", c.name), Tone::Success, cx);
        }
    }

    pub fn move_task_status(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_task_status(task_id, status) {
            self.reload("Estado de tarea actualizado", Tone::Accent, cx);
        }
    }

    pub fn cycle_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(t)) = self.db.cycle_task_status(task_id) {
            self.reload(format!("Tarea '{}' actualizada", t.title), Tone::Accent, cx);
        }
    }

    pub fn bill_project_hours(&mut self, project_id: &str, cx: &mut Context<Self>) {
        match self.db.bill_unbilled_hours(project_id) {
            Ok(Some(doc_id)) => {
                self.go_section(Section::Facturas, cx);
                self.reload(format!("billWork: borrador {doc_id} creado en Facturas"), Tone::Success, cx);
            }
            _ => self.push_toast("Sin horas facturables pendientes", Tone::Warning, cx),
        }
    }

    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(started) = self.timer_started_at.take() {
            let mins = (started.elapsed().as_secs() / 60).max(1);
            self.quick_add_time(mins, cx);
        } else {
            self.timer_started_at = Some(Instant::now());
            self.push_toast("Cronómetro en marcha", Tone::Accent, cx);
            // Ticker vivo de 1 segundo mientras el cronómetro siga corriendo
            cx.spawn(async move |weak, cx| loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let keep = weak
                    .update(cx, |this, cx| {
                        if this.timer_started_at.is_some() {
                            cx.notify();
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            })
            .detach();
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
        self.reload(format!("+{minutes} min registrados"), Tone::Success, cx);
    }

    pub fn record_payment(&mut self, doc_id: &str, amount: f64, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.record_doc_payment(doc_id, amount, "Transferencia / Zelle") {
            self.reload(format!("Cobro de ${amount:.2} registrado"), Tone::Success, cx);
        }
    }

    pub fn share_doc_link(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(url)) = self.db.ensure_doc_share_url(doc_id) {
            cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
            self.reload(format!("Enlace copiado: {url}"), Tone::Accent, cx);
        }
    }

    pub fn export_and_open_pdf(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == doc_id).cloned() else {
            return;
        };
        let cust = self.snapshot.customers.iter().find(|c| c.id == doc.customer_id).cloned();
        let pdf_dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("pdfs")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_pdfs"));
        if let Ok(path) = export_doc_pdf_to_dir(&pdf_dir, &doc, cust.as_ref()) {
            let p_str = path.display().to_string();
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &p_str]).spawn();
            self.push_toast("PDF vectorial generado y abierto", Tone::Success, cx);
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
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &p_str]).spawn();
            self.push_toast(
                format!("Estado de cuenta PDF abierto ({})", st.customer.name),
                Tone::Success,
                cx,
            );
        }
    }

    pub fn send_whatsapp_reminder(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(st)) = self.db.customer_statement(customer_id) else {
            return;
        };
        let (msg, url) = build_whatsapp_reminder(&st);
        let _ = self.db.log_payment_reminder(&st, "whatsapp", &msg);
        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
        self.reload(
            format!("WhatsApp abierto (${:.2} / Bs. {:.2})", st.total_due_usd, st.total_due_ves),
            Tone::Success,
            cx,
        );
    }

    pub fn delete_row(&mut self, tbl: &str, id: &str, label: &str, cx: &mut Context<Self>) {
        let _ = self.db.delete_crm_local(tbl, id);
        self.reload(label, Tone::Default, cx);
    }

    pub fn dismiss_notification(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.db.dismiss_notification(id);
        self.reload("Aviso descartado", Tone::Default, cx);
    }

    pub fn restore_notifications(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.clear_dismissed_notifications();
        self.reload("Avisos restaurados", Tone::Accent, cx);
    }

    pub fn toggle_dnd_schedule(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = !p.enabled;
        p.start = "19:00".into();
        p.end = "09:00".into();
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload(if p.enabled { "Turno silencioso activado" } else { "Turno desactivado" }, Tone::Accent, cx);
    }

    pub fn toggle_dnd_weekends(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.weekends = !p.weekends;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Preferencia de fines de semana guardada", Tone::Accent, cx);
    }

    pub fn toggle_dnd_urgent(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.allow_urgent = !p.allow_urgent;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Regla de urgentes guardada", Tone::Accent, cx);
    }

    pub fn pause_dnd_1h(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.paused_until = Some(pause_until_hours(1));
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Avisos pausados por 1 hora", Tone::Warning, cx);
    }

    pub fn resume_dnd(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = false;
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Avisos reanudados", Tone::Success, cx);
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
            self.reload(format!("Tarea creada: {}", t.title), Tone::Success, cx);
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
        self.reload(format!("Pin #{n} guardado"), Tone::Success, cx);
    }

    pub fn toggle_annotation(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.toggle_annotation_resolved(id) {
            self.reload("Pin actualizado", Tone::Accent, cx);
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
            self.push_toast("Backup JSON exportado correctamente", Tone::Success, cx);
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
        self.reload("SQLite local reiniciada a 0 filas", Tone::Warning, cx);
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
                        Ok(r) => return Ok(format!("Sync OK: {}↑ · {}↓", r.pushed, r.pulled)),
                        Err(_) if !sess.refresh_token.is_empty() => {
                            let renewed = client
                                .refresh_session(&sess.refresh_token)
                                .await
                                .map_err(|e| e.to_string())?;
                            let _ = db.save_auth_session(&renewed);
                            let r = client.sync_crm(&db).await.map_err(|e| e.to_string())?;
                            return Ok(format!("Sync OK: {}↑ · {}↓", r.pushed, r.pulled));
                        }
                        Err(e) => return Err(e.to_string()),
                    }
                }
                Err("Inicia sesión con tu cuenta de estudio".into())
            })
        })
        .join();
        self.syncing = false;
        match res {
            Ok(Ok(ok)) => self.reload(ok, Tone::Success, cx),
            Ok(Err(e)) => self.reload(e, Tone::Warning, cx),
            Err(_) => self.reload("Error interno de sync", Tone::Danger, cx),
        }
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
        let modal_id = ElementId::Name(format!("modal-anim-{}", self.modal_seq).into());

        if kind == ModalKind::CommandPalette {
            let q = self.in_1.read(cx).value().to_lowercase();
            let all_sections: Vec<Section> = Area::ALL
                .iter()
                .flat_map(|a| a.sections().iter().copied())
                .filter(|s| q.is_empty() || s.label().to_lowercase().contains(&q))
                .collect();

            let card = div()
                .w(px(540.0))
                .rounded(px(28.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .p(px(20.0))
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
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(kbd("ESC", p))
                                .child(close_button("pal-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))),
                        ),
                )
                .child(Input::new(&self.in_1))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(all_sections.into_iter().take(16).map(|sec| {
                            hero_button(
                                ElementId::Name(format!("pal-{}", sec.label()).into()),
                                format!("{} · {}", sec.area().label(), sec.label()),
                                BtnVariant::Tertiary,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.go_section(sec, cx)))
                        })),
                );

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .flex()
                .items_start()
                .justify_center()
                .pt(px(88.0))
                .child(animate_modal_enter(modal_id, card));
        }

        let (heading, subtitle, fields): (&str, &str, Vec<(&str, &Entity<InputState>)>) = match kind {
            ModalKind::Login => (
                "Entrar a Schwarck Supabase",
                "Usa tu correo y contraseña de administrador.",
                vec![("Correo electrónico", &self.in_1), ("Contraseña", &self.in_pass)],
            ),
            ModalKind::NewCustomer => (
                "Nuevo cliente",
                "Se guarda al instante en SQLite WAL + Supabase.",
                vec![
                    ("Nombre completo *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Correo electrónico", &self.in_3),
                    ("Teléfono (WhatsApp)", &self.in_4),
                ],
            ),
            ModalKind::NewLead => (
                "Nuevo lead",
                "Entra al embudo Kanban en Ventas › Leads.",
                vec![
                    ("Nombre *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Valor estimado (USD)", &self.in_3),
                    ("Fuente (WhatsApp, Instagram, Referido)", &self.in_4),
                ],
            ),
            ModalKind::NewCatalogItem => (
                "Nuevo servicio del Catálogo",
                "Disponible en 1 clic al armar facturas y cotizaciones.",
                vec![
                    ("Nombre del servicio *", &self.in_1),
                    ("Descripción breve", &self.in_2),
                    ("Precio unitario", &self.in_3),
                    ("Moneda (USD / VES)", &self.in_4),
                ],
            ),
            ModalKind::NewPayTemplate => (
                "Nueva forma de cobro",
                "Zelle, Pago Móvil, Binance USDT o transferencia.",
                vec![
                    ("Nombre (ej. Zelle Estudio) *", &self.in_1),
                    ("Método", &self.in_2),
                    ("Datos / cuenta / titular", &self.in_3),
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
                "Aparece en el tablero Kanban de Trabajo › Tareas.",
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
                "Nace como borrador y puedes añadir más líneas en el editor.",
                vec![
                    ("Concepto principal *", &self.in_1),
                    ("Monto (USD)", &self.in_2),
                    ("IVA % (0 si exento)", &self.in_3),
                    ("Notas / condiciones", &self.in_4),
                ],
            ),
            ModalKind::AddDocLine => (
                "Añadir línea al documento",
                "Se recalcula Subtotal, IVA, Total y Saldo al instante.",
                vec![
                    ("Descripción *", &self.in_1),
                    ("Cantidad", &self.in_2),
                    ("Precio unitario (USD)", &self.in_3),
                ],
            ),
            ModalKind::NewExpense => (
                "Nuevo gasto",
                "Registra una salida operativa en USD.",
                vec![
                    ("Concepto *", &self.in_1),
                    ("Categoría", &self.in_2),
                    ("Proveedor", &self.in_3),
                    ("Monto (USD)", &self.in_4),
                ],
            ),
            ModalKind::NewCampaign => (
                "Nueva campaña",
                "Crecer › Marketing.",
                vec![
                    ("Nombre de la campaña *", &self.in_1),
                    ("Canal", &self.in_2),
                    ("Presupuesto (USD)", &self.in_3),
                ],
            ),
            ModalKind::NewPage => (
                "Nueva página",
                "SOP, guía o nota operativa.",
                vec![("Título *", &self.in_1), ("Resumen / contenido", &self.in_2)],
            ),
            ModalKind::NewChat => (
                "Nuevo mensaje (Chat v3)",
                "Indexado automáticamente en SQLite FTS5.",
                vec![("Autor", &self.in_1), ("Mensaje *", &self.in_2)],
            ),
            ModalKind::SetBcvRate => (
                "Tasa BCV de referencia (F4)",
                "Usada en Estados de Cuenta PDF y recordatorios WhatsApp USD/VES.",
                vec![("Bolívares por 1 USD (ej. 52.40)", &self.in_1)],
            ),
            ModalKind::CommandPalette => unreachable!(),
        };

        let card = div()
            .w(px(470.0))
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
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(heading))
                            .child(div().text_xs().text_color(p.muted).child(subtitle)),
                    )
                    .child(close_button("m-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))),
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
                        hero_button("m-cancel", "Cancelar", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))),
                    )
                    .child(
                        hero_button(
                            "m-submit",
                            if kind == ModalKind::Login { "Entrar y sincronizar" } else { "Guardar" },
                            BtnVariant::Primary,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.submit_modal(cx))),
                    ),
            );

        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(p.backdrop)
            .flex()
            .items_center()
            .justify_center()
            .child(animate_modal_enter(modal_id, card))
    }
}

impl Render for SchwarckApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let active_sec = self.active_section;
        let active_area = active_sec.area();
        let (create_label, create_kind) = active_sec.primary_create();
        let alerts_count = self.notifications.len();
        let timer_running = self.timer_started_at.is_some();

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
            Section::Catalogo => views::render_catalogo(self, p, cx).into_any_element(),
            Section::Proyectos => views::render_proyectos(self, p, cx).into_any_element(),
            Section::Tareas => views::render_tareas(self, p, cx).into_any_element(),
            Section::Horas => views::render_horas(self, p, cx).into_any_element(),
            Section::Paginas => views::render_paginas(self, p, cx).into_any_element(),
            Section::Cobros => views::render_cobros(self, p, cx).into_any_element(),
            Section::Gastos => views::render_gastos(self, p, cx).into_any_element(),
            Section::Marketing => views::render_marketing(self, p, cx).into_any_element(),
            Section::Chat => views::render_chat(self, p, cx).into_any_element(),
            Section::Revision => views::render_revision(self, p, cx).into_any_element(),
            Section::MiNegocio => views::render_negocio_ajustes(self, p, cx).into_any_element(),
            Section::FormasCobro => views::render_formas_cobro(self, p, cx).into_any_element(),
            Section::CatalogoUi => catalog_view::render_ui_catalog(self, p, cx).into_any_element(),
        };

        let area_sections = active_area.sections();
        let screen_anim_id = ElementId::Name(format!("scr-anim-{}", self.nav_seq).into());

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
            // ── Isla Flotante Superior (`/admin/negocio/`) ──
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
                            .max_w(px(1380.0))
                            .rounded_full()
                            .bg(p.glass)
                            .border_1()
                            .border_color(p.border)
                            .p(px(6.0))
                            .shadow(p.overlay_shadow())
                            .flex()
                            .items_center()
                            .gap(px(8.0))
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
                            .child(segment_tray(
                                Area::ALL
                                    .iter()
                                    .copied()
                                    .map(|area| {
                                        let is_cur = area == active_area;
                                        segment_pill(
                                            ElementId::Name(format!("zone-{}", area.label()).into()),
                                            area.label(),
                                            is_cur,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.go_area(area, cx);
                                        }))
                                        .into_any_element()
                                    })
                                    .collect(),
                                p,
                            ))
                            .child(div().flex_1())
                            .child(
                                icon_pill("isl-search", "🔍 Ctrl+K", false, p).on_click(cx.listener(
                                    |this, _ev, w, cx| this.open_modal(ModalKind::CommandPalette, w, cx),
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
                                        "🔔".into()
                                    },
                                    self.dnd_status.active || alerts_count > 0,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Alertas, cx))),
                            )
                            // Temporizador vivo con punto pulsante 120 FPS
                            .child(
                                div()
                                    .id("isl-timer")
                                    .h(px(34.0))
                                    .px(px(11.0))
                                    .rounded_full()
                                    .bg(if timer_running {
                                        p.tone_soft_bg(Tone::Success)
                                    } else {
                                        hsla(0.0, 0.0, 0.0, 0.0)
                                    })
                                    .text_color(if timer_running { p.success } else { p.fg })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .hover(move |s| s.bg(p.surface_tertiary))
                                    .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx)))
                                    .child(if timer_running {
                                        animate_live_dot("isl-t-dot", div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.success)).into_any_element()
                                    } else {
                                        div().child("⏱").into_any_element()
                                    })
                                    .child(if timer_running {
                                        self.timer_clock_text()
                                    } else {
                                        String::new()
                                    }),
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
                            .child(
                                hero_button("isl-create", create_label, BtnVariant::Primary, p)
                                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(create_kind, w, cx))),
                            )
                            .child(
                                icon_pill(
                                    "isl-theme",
                                    if self.theme.is_dark() { "☀ Claro" } else { "☾ Oscuro" },
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, w, cx| this.toggle_theme(w, cx))),
                            ),
                    ),
            )
            // ── Contenido central scrolleable con AreaTabs + transición animada de pantalla ──
            .child(
                div()
                    .id("main-scroll")
                    .flex_1()
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(28.0))
                    .pb(px(56.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1240.0))
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .pt(px(8.0))
                            .child(if area_sections.len() > 1 {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(segment_tray(
                                        area_sections
                                            .iter()
                                            .copied()
                                            .map(|sec| {
                                                let is_cur = sec == active_sec;
                                                segment_pill(
                                                    ElementId::Name(format!("tab-{}", sec.label()).into()),
                                                    sec.label(),
                                                    is_cur,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                    this.go_section(sec, cx);
                                                }))
                                                .into_any_element()
                                            })
                                            .collect(),
                                        p,
                                    ))
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .child(animate_screen_enter(screen_anim_id, div().w_full().child(body))),
                    ),
            );

        if let Some(modal) = self.active_modal {
            root = root.child(self.render_modal(modal, p, cx));
        }

        // Toast flotante animado HeroUI (esquina inferior derecha; clic para descartar)
        if let Some((seq, ref msg, tone)) = self.toast {
            root = root.child(
                div()
                    .id("toast-dismiss")
                    .absolute()
                    .right(px(24.0))
                    .bottom(px(24.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.toast = None;
                        cx.notify();
                    }))
                    .child(toast_banner(seq, msg.clone(), tone, p)),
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
        let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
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
