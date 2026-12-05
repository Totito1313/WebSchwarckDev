#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — Paridad HeroUI v3 + `@gravity-ui/icons` de `/admin/negocio/` en Rust + GPUI (0 % Chromium).
//! - Isla flotante superior con 6 zonas deslizantes (`Segment` 120 FPS), `AlertsPopover`, `TimerPill`,
//!   `CreateButton` multifunción (`SplitButton` + `Dropdown.Popover`) y `Account` Popover (`ThemeSwitch` + Catálogo UI).
//! - Transiciones suaves Cross-Fade (fade-out saliente + fade-in entrante) entre páginas y pestañas.
//! - Cero emojis: 88 iconos SVG vectoriales `@gravity-ui/icons` y gráficos vectoriales GPU (Sparkline, Line/Area, Composed, Donut).

mod catalog_view;
mod views;

use gpui::{
    AnyElement, App, AppContext, Bounds, ClipboardItem, Context, ElementId, Entity, FocusHandle,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions, div, px, size,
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
    AppTheme, BtnSize, BtnVariant, IconName, Palette, TabsRegistry, TabsVariant, Tone,
    animate_live_dot, animate_modal_enter, animate_screen_fade_in, animate_screen_fade_out,
    badge_anchor, button_group, button_group_separator, close_button, dropdown_item,
    dropdown_section_header, group_segment_button, hero_button, hero_button_icon, icon, icon_pill,
    kbd, popover_surface, separator_h, sliding_tabs, spinner_icon, split_button_shell, tab_item,
    toast_banner, toggle_button_group, toggle_group_item,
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

    fn icon(self) -> IconName {
        match self {
            Area::Inicio => IconName::House,
            Area::Ventas => IconName::Funnel,
            Area::Trabajo => IconName::Folder,
            Area::Dinero => IconName::Wallet,
            Area::Crecer => IconName::Megaphone,
            Area::Negocio => IconName::Gear,
        }
    }

    /// Organización exacta de `src/ui/negocio/nav.js` (sin Catálogo UI en las pestañas principales).
    fn sections(self) -> &'static [Section] {
        match self {
            Area::Inicio => &[Section::Resumen],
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
            Area::Crecer => &[Section::Marketing, Section::Portal],
            Area::Negocio => &[Section::MiNegocio, Section::FormasCobro, Section::Copia],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Resumen,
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
    Portal,
    MiNegocio,
    FormasCobro,
    Copia,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Resumen => "Resumen",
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
            Section::Portal => "Portal de clientes",
            Section::MiNegocio => "Mi negocio",
            Section::FormasCobro => "Formas de cobro",
            Section::Copia => "Copia de seguridad",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Section::Resumen => IconName::House,
            Section::Leads => IconName::Funnel,
            Section::Clientes => IconName::Persons,
            Section::Propuestas => IconName::PaperPlane,
            Section::Cotizaciones => IconName::FileText,
            Section::Facturas => IconName::Receipt,
            Section::Catalogo => IconName::Box,
            Section::Proyectos => IconName::Folder,
            Section::Tareas => IconName::ListCheck,
            Section::Horas => IconName::Clock,
            Section::Paginas => IconName::SquareArticle,
            Section::Cobros => IconName::CircleDollar,
            Section::Gastos => IconName::Wallet,
            Section::Marketing => IconName::Megaphone,
            Section::Portal => IconName::Smartphone,
            Section::MiNegocio => IconName::Gear,
            Section::FormasCobro => IconName::CreditCard,
            Section::Copia => IconName::ArrowDownToLine,
        }
    }

    fn area(self) -> Area {
        match self {
            Section::Resumen => Area::Inicio,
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
            Section::Marketing | Section::Portal => Area::Crecer,
            Section::MiNegocio | Section::FormasCobro | Section::Copia => Area::Negocio,
        }
    }

    fn primary_create(self) -> (&'static str, ModalKind) {
        match self {
            Section::Leads => ("Nuevo lead", ModalKind::NewLead),
            Section::Clientes => ("Nuevo cliente", ModalKind::NewCustomer),
            Section::Propuestas => ("Nueva propuesta", ModalKind::NewDoc("proposal")),
            Section::Cotizaciones => ("Nueva cotización", ModalKind::NewDoc("quote")),
            Section::Catalogo => ("Nuevo servicio", ModalKind::NewCatalogItem),
            Section::Proyectos => ("Nuevo proyecto", ModalKind::NewProject),
            Section::Tareas => ("Nueva tarea", ModalKind::NewTask),
            Section::Paginas => ("Nueva página", ModalKind::NewPage),
            Section::Gastos => ("Nuevo gasto", ModalKind::NewExpense),
            Section::Marketing => ("Nueva campaña", ModalKind::NewCampaign),
            Section::Portal => ("Nuevo mensaje", ModalKind::NewChat),
            Section::FormasCobro => ("Forma de cobro", ModalKind::NewPayTemplate),
            _ => ("Nueva factura", ModalKind::NewDoc("invoice")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandPopover {
    Alerts,
    Create,
    Account,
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
    pub prev_section: Option<Section>,
    pub show_ui_catalog: bool,
    pub home_period: &'static str,
    pub home_chart_table: bool,
    pub leads_kanban: bool,
    pub tasks_kanban: bool,
    pub cobros_history: bool,
    pub portal_tab_markup: bool,
    pub selected_customer_id: Option<String>,
    pub editing_doc_id: Option<String>,
    pub active_popover: Option<IslandPopover>,
    pub popover_seq: u64,
    pub timer_started_at: Option<Instant>,
    pub active_modal: Option<ModalKind>,
    pub syncing: bool,
    // Registro de pestañas deslizantes 120 FPS y secuencias de animación GPU
    pub tabs_reg: TabsRegistry,
    pub nav_seq: u64,
    pub switch_seq: u64,
    pub modal_seq: u64,
    pub toast_seq: u64,
    pub toast: Option<(u64, String, Tone)>,
    // Estado interactivo del Catálogo UI (en Configuración)
    pub catalog_tab: usize,
    pub catalog_toggle: bool,
    pub catalog_dropdown_open: bool,
    pub catalog_switch_a: bool,
    pub catalog_switch_b: bool,
    pub catalog_check: bool,
    pub catalog_radio: usize,
    pub catalog_stepper: f64,
    pub catalog_color_idx: usize,
    pub catalog_chart_table: bool,
    pub catalog_accordion: Option<usize>,
    pub catalog_page: usize,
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
            prev_section: None,
            show_ui_catalog: false,
            home_period: "year",
            home_chart_table: false,
            leads_kanban: true,
            tasks_kanban: true,
            cobros_history: false,
            portal_tab_markup: false,
            selected_customer_id: None,
            editing_doc_id: None,
            active_popover: None,
            popover_seq: 0,
            timer_started_at: None,
            active_modal: None,
            syncing: false,
            tabs_reg: TabsRegistry::new(),
            nav_seq: 1,
            switch_seq: 0,
            modal_seq: 1,
            toast_seq: 0,
            toast: None,
            catalog_tab: 0,
            catalog_toggle: false,
            catalog_dropdown_open: false,
            catalog_switch_a: true,
            catalog_switch_b: false,
            catalog_check: true,
            catalog_radio: 0,
            catalog_stepper: 125.0,
            catalog_color_idx: 0,
            catalog_chart_table: false,
            catalog_accordion: Some(0),
            catalog_page: 2,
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

    /// Navegación con Cross-Fade rápido y suave (fade-out saliente 110ms + fade-in entrante 170ms).
    pub fn go_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.active_popover = None;
        self.active_modal = None;
        let leaving_catalog = self.show_ui_catalog;
        self.show_ui_catalog = false;

        if self.active_section != section || leaving_catalog {
            let old = self.active_section;
            self.prev_section = if self.active_section != section {
                Some(old)
            } else {
                None
            };
            self.active_section = section;
            self.nav_seq += 1;
            let seq = self.nav_seq;
            if self.prev_section.is_some() {
                cx.spawn(async move |weak, cx| {
                    cx.background_executor().timer(Duration::from_millis(165)).await;
                    let _ = weak.update(cx, |this, cx| {
                        if this.nav_seq == seq {
                            this.prev_section = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    pub fn go_area(&mut self, area: Area, cx: &mut Context<Self>) {
        if let Some(&first) = area.sections().first() {
            if self.active_section.area() != area || self.show_ui_catalog {
                self.go_section(first, cx);
            } else {
                self.active_popover = None;
                cx.notify();
            }
        }
    }

    pub fn toggle_popover(&mut self, pop: IslandPopover, cx: &mut Context<Self>) {
        if self.active_popover == Some(pop) {
            self.active_popover = None;
        } else {
            self.popover_seq += 1;
            self.active_popover = Some(pop);
        }
        cx.notify();
    }

    pub fn set_theme(&mut self, next: AppTheme, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme == next {
            return;
        }
        self.theme = next;
        let _ = self
            .db
            .set_meta("ui:theme:v1", if next.is_dark() { "dark" } else { "light" });
        ComponentTheme::change(
            if next.is_dark() {
                ComponentThemeMode::Dark
            } else {
                ComponentThemeMode::Light
            },
            Some(window),
            cx,
        );
        self.push_toast(
            if next.is_dark() {
                "Tema Oscuro AMOLED activado"
            } else {
                "Tema Claro Schwarck activado"
            },
            Tone::Accent,
            cx,
        );
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if self.theme.is_dark() {
            AppTheme::Light
        } else {
            AppTheme::Dark
        };
        self.set_theme(next, window, cx);
    }

    pub fn open_modal(&mut self, kind: ModalKind, window: &mut Window, cx: &mut Context<Self>) {
        self.active_popover = None;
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
                    self.push_toast("Escribe correo y contraseña de Supabase", Tone::Warning, cx);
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
                self.go_section(Section::Leads, cx);
                self.reload(format!("Lead '{v1}' añadido al embudo"), Tone::Success, cx);
            }
            ModalKind::NewCatalogItem => {
                if v1.is_empty() {
                    return;
                }
                let _ = self.db.save_catalog_item(CatalogItem {
                    name: v1.clone(),
                    description: v2,
                    price: parse_amount(&v3),
                    currency: if v4.is_empty() { "USD".into() } else { v4 },
                    ..Default::default()
                });
                self.go_section(Section::Catalogo, cx);
                self.reload(format!("Servicio '{v1}' guardado"), Tone::Success, cx);
            }
            ModalKind::NewPayTemplate => {
                if v1.is_empty() {
                    return;
                }
                let _ = self.db.save_pay_template(PayTemplate {
                    name: v1.clone(),
                    method: if v2.is_empty() { "Transferencia".into() } else { v2 },
                    details: v3,
                    is_default: false,
                    ..Default::default()
                });
                self.go_section(Section::FormasCobro, cx);
                self.reload(format!("Forma de cobro '{v1}' guardada"), Tone::Success, cx);
            }
            ModalKind::NewProject => {
                if v1.is_empty() {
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
                self.go_section(Section::Proyectos, cx);
                self.reload(format!("Proyecto '{v1}' creado"), Tone::Success, cx);
            }
            ModalKind::NewTask => {
                if v1.is_empty() {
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
                self.go_section(Section::Tareas, cx);
                self.reload(format!("Tarea '{v1}' creada"), Tone::Success, cx);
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
                let sec = match doc_type {
                    "quote" => Section::Cotizaciones,
                    "proposal" => Section::Propuestas,
                    _ => Section::Facturas,
                };
                self.go_section(sec, cx);
                self.reload("Documento guardado en SQLite + outbox", Tone::Success, cx);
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
                self.go_section(Section::Marketing, cx);
                self.reload(format!("Campaña '{v1}' creada"), Tone::Success, cx);
            }
            ModalKind::NewPage => {
                if v1.is_empty() {
                    return;
                }
                let _ = self.db.save_page(Page {
                    title: v1.clone(),
                    icon: "article".into(),
                    summary: v2,
                    ..Default::default()
                });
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
                self.portal_tab_markup = false;
                self.go_section(Section::Portal, cx);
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
        let _ = self.db.add_doc_line_item(doc_id, DocLineItem { description: name.to_string(), qty: 1.0, price });
        self.reload(format!("Añadido '{name}' (${price:.2})"), Tone::Success, cx);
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
                self.reload(format!("billWork: borrador {doc_id} creado"), Tone::Success, cx);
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
            self.push_toast(format!("Estado PDF abierto ({})", st.customer.name), Tone::Success, cx);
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
        self.reload(format!("WhatsApp listo (${:.2} / Bs. {:.2})", st.total_due_usd, st.total_due_ves), Tone::Success, cx);
    }

    pub fn delete_row(&mut self, tbl: &str, id: &str, label: &str, cx: &mut Context<Self>) {
        let _ = self.db.delete_crm_local(tbl, id);
        self.reload(label, Tone::Default, cx);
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
        self.reload("Modo No molestar activado por 1 hora", Tone::Warning, cx);
    }

    pub fn resume_dnd(&mut self, cx: &mut Context<Self>) {
        let mut p = self.dnd_prefs.clone();
        p.enabled = false;
        p.paused_until = None;
        let _ = self.db.save_dnd_prefs(&p);
        self.reload("Avisos reanudados", Tone::Success, cx);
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

    pub fn export_backup(&mut self, cx: &mut Context<Self>) {
        let dir = default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("backups")))
            .unwrap_or_else(|| std::env::temp_dir().join("schwarck_backups"));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("schwarck-backup-{}.json", today_iso()));
        if let Ok(json) = self.db.export_json_backup()
            && std::fs::write(&path, json).is_ok()
        {
            self.push_toast("Respaldo JSON exportado", Tone::Success, cx);
        }
    }

    pub fn logout(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.clear_auth_session();
        self.active_popover = None;
        self.reload("Sesión Supabase cerrada", Tone::Default, cx);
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
        if key == "escape" {
            if self.active_modal.is_some() {
                self.close_modal(cx);
            } else if self.active_popover.is_some() {
                self.active_popover = None;
                cx.notify();
            }
        }
    }

    fn render_section_body(&self, sec: Section, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        match sec {
            Section::Resumen => views::render_home(self, p, cx).into_any_element(),
            Section::Leads => views::render_leads(self, p, cx).into_any_element(),
            Section::Clientes => views::render_customers(self, p, cx).into_any_element(),
            Section::Propuestas => views::render_documents(
                self,
                "proposal",
                "Propuestas",
                "Nueva propuesta",
                IconName::PaperPlane,
                p,
                cx,
            )
            .into_any_element(),
            Section::Cotizaciones => views::render_documents(
                self,
                "quote",
                "Cotizaciones",
                "Nueva cotización",
                IconName::FileText,
                p,
                cx,
            )
            .into_any_element(),
            Section::Facturas => views::render_documents(
                self,
                "invoice",
                "Facturas",
                "Nueva factura",
                IconName::Receipt,
                p,
                cx,
            )
            .into_any_element(),
            Section::Catalogo => views::render_catalog(self, p, cx).into_any_element(),
            Section::Proyectos => views::render_projects(self, p, cx).into_any_element(),
            Section::Tareas => views::render_tasks(self, p, cx).into_any_element(),
            Section::Horas => views::render_hours(self, p, cx).into_any_element(),
            Section::Paginas => views::render_pages(self, p, cx).into_any_element(),
            Section::Cobros => views::render_cobros(self, p, cx).into_any_element(),
            Section::Gastos => views::render_gastos(self, p, cx).into_any_element(),
            Section::Marketing => views::render_marketing(self, p, cx).into_any_element(),
            Section::Portal => views::render_portal(self, p, cx).into_any_element(),
            Section::MiNegocio => views::render_settings(self, p, cx).into_any_element(),
            Section::FormasCobro => views::render_pay_templates(self, p, cx).into_any_element(),
            Section::Copia => views::render_backup(self, p, cx).into_any_element(),
        }
    }

    fn render_island_popover(
        &self,
        pop: IslandPopover,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let anim_id = ElementId::Name(format!("isl-pop-{}", self.popover_seq).into());
        let (right_px, content) = match pop {
            IslandPopover::Alerts => {
                let mut col = div().w(px(340.0)).p(px(8.0)).flex().flex_col().gap(px(10.0)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Centro de alertas"))
                                .child(div().text_xs().text_color(p.muted).child(if self.dnd_status.active {
                                    self.dnd_status.summary.clone()
                                } else if self.notifications.is_empty() {
                                    "Todo al día en Negocio".into()
                                } else {
                                    format!("{} pendientes", self.notifications.len())
                                })),
                        )
                        .child(
                            hero_button(
                                "pop-dnd-btn",
                                if self.dnd_status.active { "Reanudar" } else { "Pausar 1 h" },
                                BtnVariant::Secondary,
                                p,
                            )
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                if this.dnd_status.active {
                                    this.resume_dnd(cx);
                                } else {
                                    this.pause_dnd_1h(cx);
                                }
                            })),
                        ),
                );
                if self.notifications.is_empty() {
                    col = col.child(
                        div()
                            .py(px(18.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon(IconName::CircleCheck, 22.0, p.success))
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Sin alertas urgentes"))
                            .child(div().text_xs().text_color(p.muted).child("Facturas, leads y tareas están al día.")),
                    );
                } else {
                    for n in self.notifications.iter().take(6) {
                        col = col.child(
                            div()
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(12.0))
                                .bg(p.surface_secondary)
                                .flex()
                                .flex_col()
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(n.title.clone()))
                                .child(div().text_xs().text_color(p.muted).child(n.body.clone())),
                        );
                    }
                }
                col = col.child(separator_h(p)).child(
                    dropdown_item(
                        "pop-open-dnd",
                        Some(IconName::Sliders),
                        "Configurar Modo Turno (F3)",
                        None,
                        None,
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::MiNegocio, cx))),
                );
                (210.0, popover_surface(anim_id, 352.0, col.into_any_element(), p).into_any_element())
            }
            IslandPopover::Create => {
                let groups: [(&str, &[(&str, IconName, ModalKind)]); 4] = [
                    (
                        "Ventas",
                        &[
                            ("Nueva factura", IconName::Receipt, ModalKind::NewDoc("invoice")),
                            ("Nueva cotización", IconName::FileText, ModalKind::NewDoc("quote")),
                            ("Nueva propuesta", IconName::PaperPlane, ModalKind::NewDoc("proposal")),
                            ("Nuevo lead", IconName::Funnel, ModalKind::NewLead),
                            ("Nuevo cliente", IconName::Persons, ModalKind::NewCustomer),
                            ("Nuevo servicio", IconName::Box, ModalKind::NewCatalogItem),
                        ],
                    ),
                    (
                        "Trabajo",
                        &[
                            ("Nueva tarea", IconName::ListCheck, ModalKind::NewTask),
                            ("Nuevo proyecto", IconName::Folder, ModalKind::NewProject),
                            ("Nueva página", IconName::SquareArticle, ModalKind::NewPage),
                        ],
                    ),
                    ("Dinero", &[("Nuevo gasto", IconName::Wallet, ModalKind::NewExpense)]),
                    ("Crecer", &[("Nueva campaña", IconName::Megaphone, ModalKind::NewCampaign)]),
                ];
                let mut col = div().w(px(236.0)).flex().flex_col().gap(px(2.0));
                for (gi, (zone, items)) in groups.into_iter().enumerate() {
                    if gi > 0 {
                        col = col.child(div().my(px(3.0)).child(separator_h(p)));
                    }
                    col = col.child(dropdown_section_header(zone, p));
                    for (ii, (lbl, ico, modal)) in items.iter().enumerate() {
                        let m = *modal;
                        col = col.child(
                            dropdown_item(
                                ElementId::Name(format!("cr-drop-{gi}-{ii}").into()),
                                Some(*ico),
                                *lbl,
                                None,
                                None,
                                false,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(m, w, cx))),
                        );
                    }
                }
                (70.0, popover_surface(anim_id, 248.0, col.into_any_element(), p).into_any_element())
            }
            IslandPopover::Account => {
                let theme_grp = toggle_button_group(
                    vec![
                        toggle_group_item("acc-th-l", Some(IconName::Sun), None, !self.theme.is_dark(), p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.set_theme(AppTheme::Light, w, cx)))
                            .into_any_element(),
                        toggle_group_item("acc-th-d", Some(IconName::Moon), None, self.theme.is_dark(), p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.set_theme(AppTheme::Dark, w, cx)))
                            .into_any_element(),
                    ],
                    p,
                );
                let mut col = div()
                    .w(px(252.0))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Tema"))
                            .child(theme_grp),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(8.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon(IconName::Display, 16.0, p.muted))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child("Schwarck Desktop"))
                                    .child(div().text_xs().text_color(p.muted).child(
                                        self.session_email
                                            .clone()
                                            .unwrap_or_else(|| "Modo local SQLite WAL".into()),
                                    )),
                            ),
                    )
                    .child(separator_h(p))
                    .child(
                        dropdown_item(
                            "acc-open-settings",
                            Some(IconName::Gear),
                            "Mi negocio y ajustes",
                            None,
                            None,
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::MiNegocio, cx))),
                    )
                    .child(
                        dropdown_item(
                            "acc-open-catalog",
                            Some(IconName::Palette),
                            "Catálogo de componentes",
                            Some("HeroUI v3 · Desarrollador".into()),
                            None,
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.active_popover = None;
                            this.show_ui_catalog = true;
                            cx.notify();
                        })),
                    );

                if self.session_email.is_some() {
                    col = col.child(
                        dropdown_item(
                            "acc-logout",
                            Some(IconName::ArrowRightFromSquare),
                            "Cerrar sesión",
                            None,
                            None,
                            true,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.logout(cx))),
                    );
                } else {
                    col = col.child(
                        dropdown_item(
                            "acc-login",
                            Some(IconName::CloudCheck),
                            "Conectar Supabase",
                            None,
                            None,
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::Login, w, cx))),
                    );
                }
                (28.0, popover_surface(anim_id, 264.0, col.into_any_element(), p).into_any_element())
            }
        };

        div()
            .id("popover-dismiss-layer")
            .absolute()
            .inset_0()
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.active_popover = None;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(66.0))
                    .right(px(right_px))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(content),
            )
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
                .bg(p.overlay)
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
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icon(IconName::Magnifier, 16.0, p.muted))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Buscar en Negocio")),
                        )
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
                        .children(all_sections.into_iter().take(18).map(|sec| {
                            hero_button_icon(
                                ElementId::Name(format!("pal-{}", sec.label()).into()),
                                sec.icon(),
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
                "Se guarda al instante en SQLite WAL + outbox.",
                vec![
                    ("Nombre completo *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Correo electrónico", &self.in_3),
                    ("Teléfono (WhatsApp)", &self.in_4),
                ],
            ),
            ModalKind::NewLead => (
                "Nuevo lead",
                "Entra al embudo comercial en Ventas › Leads.",
                vec![
                    ("Nombre *", &self.in_1),
                    ("Empresa", &self.in_2),
                    ("Valor estimado (USD)", &self.in_3),
                    ("Fuente (WhatsApp, Instagram, Referido)", &self.in_4),
                ],
            ),
            ModalKind::NewCatalogItem => (
                "Nuevo servicio del Catálogo",
                "Reutilizable en 1 clic en facturas y cotizaciones.",
                vec![
                    ("Nombre del servicio *", &self.in_1),
                    ("Descripción breve", &self.in_2),
                    ("Precio unitario", &self.in_3),
                    ("Moneda (USD / VES)", &self.in_4),
                ],
            ),
            ModalKind::NewPayTemplate => (
                "Nueva forma de cobro",
                "Zelle, Pago Móvil, Binance Pay o transferencia.",
                vec![
                    ("Nombre *", &self.in_1),
                    ("Método", &self.in_2),
                    ("Datos / cuenta / titular", &self.in_3),
                ],
            ),
            ModalKind::NewProject => (
                "Nuevo proyecto",
                "Presupuesto y tarifa por hora para billWork.",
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
                "Nace como borrador y puedes inyectar servicios del Catálogo.",
                vec![
                    ("Concepto principal *", &self.in_1),
                    ("Monto (USD)", &self.in_2),
                    ("IVA % (0 si exento)", &self.in_3),
                    ("Notas / condiciones", &self.in_4),
                ],
            ),
            ModalKind::AddDocLine => (
                "Añadir línea al documento",
                "Recalcula Subtotal, IVA, Total y Saldo al instante.",
                vec![
                    ("Descripción *", &self.in_1),
                    ("Cantidad", &self.in_2),
                    ("Precio unitario (USD)", &self.in_3),
                ],
            ),
            ModalKind::NewExpense => (
                "Nuevo gasto",
                "Se reflejará en la tendencia mensual y gráfico circular.",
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
                "Brief, SOP o nota del estudio.",
                vec![("Título *", &self.in_1), ("Resumen / contenido", &self.in_2)],
            ),
            ModalKind::NewChat => (
                "Nuevo mensaje (Chat v3)",
                "Indexado automáticamente en SQLite FTS5.",
                vec![("Autor", &self.in_1), ("Mensaje *", &self.in_2)],
            ),
            ModalKind::SetBcvRate => (
                "Tasa BCV de referencia",
                "Conversión USD/VES para Estados PDF y WhatsApp.",
                vec![("Bolívares por 1 USD (ej. 52.40)", &self.in_1)],
            ),
            ModalKind::CommandPalette => unreachable!(),
        };

        let card = div()
            .w(px(470.0))
            .rounded(px(28.0))
            .bg(p.overlay)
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
                        hero_button_icon(
                            "m-submit",
                            IconName::FloppyDisk,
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
        let active_area_idx = Area::ALL.iter().position(|a| *a == active_area).unwrap_or(0);
        let area_sections = active_area.sections();
        let active_sec_idx = area_sections.iter().position(|s| *s == active_sec).unwrap_or(0);
        let (create_label, create_kind) = active_sec.primary_create();
        let alerts_count = self.notifications.len();
        let timer_running = self.timer_started_at.is_some();

        // Isla superior: 6 zonas deslizantes (`Segment` con iconos `@gravity-ui/icons`)
        let zone_tabs = sliding_tabs(
            &self.tabs_reg,
            "island-zones",
            active_area_idx,
            TabsVariant::Track,
            Area::ALL
                .iter()
                .copied()
                .enumerate()
                .map(|(i, area)| {
                    tab_item(
                        ElementId::Name(format!("zone-{}", area.label()).into()),
                        Some(area.icon()),
                        area.label(),
                        i == active_area_idx,
                        TabsVariant::Track,
                        p,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.go_area(area, cx)))
                    .into_any_element()
                })
                .collect(),
            p,
        );

        // Temporizador HeroUI `ButtonGroup` cuando está activo; icono limpio cuando está detenido
        let timer_el: AnyElement = if timer_running {
            button_group(
                vec![
                    div()
                        .id("isl-tm-open")
                        .h(px(32.0))
                        .px(px(10.0))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx)))
                        .child(animate_live_dot("isl-t-dot", div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.success)))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(self.timer_clock_text()))
                        .into_any_element(),
                    button_group_separator(false, p).into_any_element(),
                    group_segment_button("isl-tm-stop", Some(IconName::Square), None, BtnVariant::Tertiary, BtnSize::Sm, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx)))
                        .into_any_element(),
                ],
                BtnVariant::Tertiary,
                p,
            )
            .into_any_element()
        } else {
            icon_pill("isl-tm-start", IconName::Clock, None, false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_timer(cx)))
                .into_any_element()
        };

        // Botón multifunción «Crear» (`SplitButton`: acción principal + flecha `Dropdown`)
        let create_split = split_button_shell(
            group_segment_button(
                "isl-create-main",
                Some(IconName::Plus),
                Some(create_label.into()),
                BtnVariant::Primary,
                BtnSize::Sm,
                p,
            )
            .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(create_kind, w, cx)))
            .into_any_element(),
            group_segment_button(
                "isl-create-more",
                Some(IconName::ChevronDown),
                None,
                BtnVariant::Primary,
                BtnSize::Sm,
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Create, cx)))
            .into_any_element(),
            true,
            BtnVariant::Primary,
            p,
        );

        // Estado Sync (`CloudCheck` o `spinner_icon` GPU girando)
        let sync_btn = div()
            .id("isl-sync")
            .w(px(32.0))
            .h(px(32.0))
            .rounded_full()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |s| s.bg(p.surface_tertiary))
            .on_click(cx.listener(|this, _ev, w, cx| {
                if this.session_email.is_some() {
                    this.trigger_sync(cx);
                } else {
                    this.open_modal(ModalKind::Login, w, cx);
                }
            }))
            .child(if self.syncing {
                spinner_icon(15.0, p.accent).into_any_element()
            } else {
                icon(IconName::CloudCheck, 16.0, if self.session_email.is_some() { p.success } else { p.muted })
                    .into_any_element()
            });

        // Contenido principal + Cross-Fade (Fade-Out saliente + Fade-In entrante)
        let incoming_body = if self.show_ui_catalog {
            catalog_view::render_ui_catalog(self, p, cx).into_any_element()
        } else {
            self.render_section_body(active_sec, p, cx)
        };

        let in_anim_id = ElementId::Name(format!("scr-in-{}-{}", self.nav_seq, self.show_ui_catalog).into());
        let mut stage = div()
            .relative()
            .w_full()
            .child(animate_screen_fade_in(in_anim_id, div().w_full().child(incoming_body)));

        if let Some(prev) = self.prev_section
            && !self.show_ui_catalog
        {
            let out_body = self.render_section_body(prev, p, cx);
            let out_anim_id = ElementId::Name(format!("scr-out-{}", self.nav_seq).into());
            stage = stage.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .child(animate_screen_fade_out(out_anim_id, div().w_full().child(out_body))),
            );
        }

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
            // ── Isla Flotante Superior (1:1 con `src/ui/negocio/App.jsx`) ──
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
                            .max_w(px(1440.0))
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
                                    .w(px(32.0))
                                    .h(px(32.0))
                                    .rounded_full()
                                    .bg(p.brand_gradient())
                                    .text_color(gpui::rgb(0xffffff))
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
                            .child(zone_tabs)
                            .child(div().flex_1())
                            .child(
                                icon_pill("isl-search", IconName::Magnifier, None, false, p)
                                    .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::CommandPalette, w, cx))),
                            )
                            .child(badge_anchor(
                                icon_pill(
                                    "isl-alerts",
                                    if self.dnd_status.active { IconName::BellSlash } else { IconName::Bell },
                                    None,
                                    self.active_popover == Some(IslandPopover::Alerts),
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Alerts, cx)))
                                .into_any_element(),
                                (alerts_count > 0).then(|| alerts_count.to_string().into()),
                                if self.dnd_status.active { Tone::Warning } else { Tone::Danger },
                                p,
                            ))
                            .child(timer_el)
                            .child(sync_btn)
                            .child(create_split)
                            .child(
                                icon_pill(
                                    "isl-account",
                                    IconName::Display,
                                    None,
                                    self.active_popover == Some(IslandPopover::Account),
                                    p,
                                )
                                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Account, cx))),
                            ),
                    ),
            )
            // ── Contenido scrolleable con AreaTabs deslizantes + Cross-Fade ──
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
                            .max_w(px(1260.0))
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .pt(px(8.0))
                            .children((!self.show_ui_catalog && area_sections.len() > 1).then(|| {
                                sliding_tabs(
                                    &self.tabs_reg,
                                    "area-tabs",
                                    active_sec_idx,
                                    TabsVariant::Track,
                                    area_sections
                                        .iter()
                                        .copied()
                                        .enumerate()
                                        .map(|(i, sec)| {
                                            tab_item(
                                                ElementId::Name(format!("tab-{}", sec.label()).into()),
                                                Some(sec.icon()),
                                                sec.label(),
                                                i == active_sec_idx,
                                                TabsVariant::Track,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _ev, _w, cx| this.go_section(sec, cx)))
                                            .into_any_element()
                                        })
                                        .collect(),
                                    p,
                                )
                            }))
                            .child(stage),
                    ),
            );

        if let Some(pop) = self.active_popover {
            root = root.child(self.render_island_popover(pop, p, cx));
        }

        if let Some(modal) = self.active_modal {
            root = root.child(self.render_modal(modal, p, cx));
        }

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
        let bounds = Bounds::centered(None, size(px(1380.0), px(860.0)), cx);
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
