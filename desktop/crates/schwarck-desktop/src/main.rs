#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — Paridad HeroUI v3 + Pro de `/admin/negocio/` en Rust + GPUI (0 % Chromium).
//! - Isla flotante con 6 zonas deslizantes (`Segment` 120 FPS), `AlertsPopover`, `TimerPill`,
//!   `CreateButton` multifunción (`SplitButton` + `Dropdown`) y `Account` Popover (`ThemeSwitch` + Catálogo UI).
//! - Fase P1: Gráficos vectoriales interactivos (globos + foco en anillo), `DataGrid` Pro y `ActionBar` flotante.
//! - Fase P2: Tablero `Inicio` personalizable (`Personalizar` + Galería de 10 widgets en SQLite) y `DocEditor` tipo hoja.
//! - Fase P3: `Select`, `DatePicker`/`Calendar`, `Drawer` lateral derecho (fichas Clientes/Leads) y `AlertDialog` destructivo.

mod catalog_view;
mod doc_editor;
mod views;

use gpui::{
    AnyElement, App, AppContext, Bounds, ClipboardItem, Context, DragMoveEvent, ElementId, Entity,
    FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, ScrollDelta, ScrollEvent, ScrollHandle, StatefulInteractiveElement,
    Styled, Window, WindowBounds, WindowOptions, deferred, div, point, px, size,
};
use gpui_component::input::{Input, InputState};
use gpui_component::{Root, Theme as ComponentTheme, ThemeMode as ComponentThemeMode};
use schwarck_core::chat::ChatMessage;
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::finance::{DocTax, parse_amount};
use schwarck_core::markup::VisualAnnotation;
use schwarck_core::models::{
    Campaign, CatalogItem, Customer, DashboardSnapshot, DocLineItem, DocRecord, Expense,
    HomeWidgetSlot, Lead, Page, PayTemplate, Project, Task, TimeEntry, build_whatsapp_reminder,
    default_home_layout, today_iso,
};
use schwarck_core::notifications::{
    DndPrefs, DndStatus, StudioNotification, build_unified_notifications, evaluate_dnd,
    pause_until_hours,
};
use schwarck_core::{DEFAULT_SUPABASE_KEY, default_db_path};
use schwarck_pdf::{export_doc_pdf_to_dir, export_statement_pdf_to_dir};
use schwarck_ui::{
    AppTheme, BtnSize, BtnVariant, ChartHoverRegistry, IconName, Palette, SortDir, TabsRegistry,
    TabsVariant, Tone, WidgetBoundsRegistry, alert_dialog_shell, animate_live_dot,
    animate_modal_enter, animate_screen_fade_in, animate_screen_fade_out, badge_anchor,
    button_group, button_group_separator, close_button, drawer_right_shell, dropdown_item,
    dropdown_section_header, floating_action_bar, group_segment_left, group_segment_right,
    hero_button, hero_button_icon, hero_stepper_horizontal, icon, icon_button, icon_pill, kbd,
    person_avatar, popover_surface, separator_h, sliding_tabs, soft_chip, spinner_icon,
    split_button_shell, stat_card, status_chip, tab_item, toast_banner, toggle_button_group,
    toggle_group_item,
};
use std::collections::{BTreeMap, BTreeSet};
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

    fn bulk_table(self) -> Option<&'static str> {
        match self {
            Section::Leads => Some("crm_leads"),
            Section::Clientes => Some("crm_customers"),
            Section::Propuestas | Section::Cotizaciones | Section::Facturas => Some("crm_docs"),
            Section::Gastos => Some("crm_expenses"),
            _ => None,
        }
    }
}

const CREATE_ACTIONS: &[(&str, &str, &str, IconName, ModalKind)] = &[
    ("invoice", "Ventas", "Nueva factura", IconName::Receipt, ModalKind::NewDoc("invoice")),
    ("quote", "Ventas", "Nueva cotización", IconName::FileText, ModalKind::NewDoc("quote")),
    ("proposal", "Ventas", "Nueva propuesta", IconName::PaperPlane, ModalKind::NewDoc("proposal")),
    ("lead", "Ventas", "Nuevo lead", IconName::Funnel, ModalKind::NewLead),
    ("customer", "Ventas", "Nuevo cliente", IconName::Persons, ModalKind::NewCustomer),
    ("catalog", "Ventas", "Nuevo servicio", IconName::Box, ModalKind::NewCatalogItem),
    ("task", "Trabajo", "Nueva tarea", IconName::ListCheck, ModalKind::NewTask),
    ("project", "Trabajo", "Nuevo proyecto", IconName::Folder, ModalKind::NewProject),
    ("page", "Trabajo", "Nueva página", IconName::SquareArticle, ModalKind::NewPage),
    ("expense", "Dinero", "Nuevo gasto", IconName::Wallet, ModalKind::NewExpense),
    ("campaign", "Crecer", "Nueva campaña", IconName::Megaphone, ModalKind::NewCampaign),
];

fn find_create_action(key: &str) -> Option<(&'static str, IconName, ModalKind)> {
    CREATE_ACTIONS
        .iter()
        .find(|(k, _, _, _, _)| *k == key)
        .map(|(_, _, lbl, ico, kind)| (*lbl, *ico, *kind))
}

fn parse_usage_meta(raw: &str) -> BTreeMap<String, u32> {
    let mut map = BTreeMap::new();
    for pair in raw.split(';') {
        if let Some((k, v)) = pair.split_once('=')
            && !k.is_empty()
            && let Ok(n) = v.parse::<u32>()
        {
            map.insert(k.to_string(), n);
        }
    }
    map
}

fn serialize_usage_meta(map: &BTreeMap<String, u32>) -> String {
    map.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(";")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandPopover {
    Alerts,
    Create,
    Account,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeBulkKind {
    Receivable,
    Tasks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeContextMenu {
    Invoice(String),
    Task(String),
    Widget(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawerTarget {
    Customer(String),
    Lead(String),
    CatalogDemo,
}

#[derive(Debug, Clone)]
pub struct ConfirmDelete {
    pub table: &'static str,
    pub ids: Vec<String>,
    pub heading: String,
    pub message: String,
    pub close_editor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    Login,
    NewCustomer,
    EditCustomer,
    NewLead,
    NewCatalogItem,
    EditCatalogItem,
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
    WidgetGallery,
    ProposalTemplates,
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
    // Fase P2: tablero personalizable Inicio (15 widgets + drag-and-drop + accesos + notas) + DocEditor
    pub home_period: &'static str,
    pub home_layout: Vec<HomeWidgetSlot>,
    pub home_shortcuts: Vec<String>,
    pub home_editing: bool,
    pub home_tasks_filter: &'static str, // "all" | "doing" | "today"
    pub home_bulk_kind: Option<HomeBulkKind>,
    pub active_combobox: Option<&'static str>,
    pub combobox_seq: u64,
    pub home_context_menu: Option<HomeContextMenu>,
    pub context_menu_seq: u64,
    pub widget_widths: WidgetBoundsRegistry,
    pub chart_hover_reg: ChartHoverRegistry,
    pub home_resize_anim: Option<(String, u64, f32, f32, bool)>,
    home_resize_seq: u64,
    pub home_chart_table: bool,
    pub home_chart_focus: Option<usize>,
    pub home_week_focus: Option<usize>,
    pub home_week_mode: u8, // 0 = Gráfico, 1 = Mixto (Gráfico + Sidebar diario), 2 = Diario completo
    pub home_week_selected_day: Option<usize>,
    pub home_donut_focus: Option<usize>,
    pub gastos_chart_focus: Option<usize>,
    pub gastos_donut_focus: Option<usize>,
    pub editing_doc_id: Option<String>,
    pub doc_editor_panel_tab: usize,
    pub doc_editor_menu_open: bool,
    pub doc_editor_customer_picker_open: bool,
    // Fase P1: DataGrid + ActionBar
    pub grid_sort_col: &'static str,
    pub grid_sort_dir: SortDir,
    pub selected_ids: BTreeSet<String>,
    pub action_bar_seq: u64,
    // Fase P3: Drawer + AlertDialog
    pub active_drawer: Option<DrawerTarget>,
    pub drawer_seq: u64,
    pub confirm_delete: Option<ConfirmDelete>,
    pub alert_seq: u64,
    // Scroll suave inercial 2D a 120 FPS (vertical + horizontal + Kanban)
    pub main_scroll: ScrollHandle,
    scroll_target_x: f32,
    scroll_vel_x: f32,
    scroll_target_y: f32,
    scroll_vel_y: f32,
    scroll_animating: bool,
    pub kanban_scroll: ScrollHandle,
    kanban_target_x: f32,
    kanban_vel_x: f32,
    kanban_animating: bool,
    // Subvistas y paridad Ventas 1:1
    pub leads_view: usize, // 0 = Embudo, 1 = Lista, 2 = Análisis
    pub leads_filter_stages: BTreeSet<&'static str>,
    pub leads_filter_source: Option<String>,
    pub lead_row_menu: Option<String>,
    pub doc_row_menu: Option<String>,
    pub leads_analysis_order: Vec<&'static str>,
    pub leads_analysis_chart_focus: Option<usize>,
    pub leads_source_donut_focus: Option<usize>,
    pub leads_stage_donut_focus: Option<usize>,
    pub customers_filter: &'static str,
    pub customers_filters_picked: BTreeSet<&'static str>,
    pub customers_show_email: bool,
    pub customers_show_phone: bool,
    pub customers_show_projects: bool,
    pub customer_row_menu: Option<String>,
    pub docs_filter: &'static str,
    pub docs_chart_focus: Option<usize>,
    pub docs_donut_focus: Option<usize>,
    pub editing_customer_id: Option<String>,
    pub editing_catalog_id: Option<String>,
    pub tasks_kanban: bool,
    pub cobros_history: bool,
    pub portal_tab_markup: bool,
    pub active_popover: Option<IslandPopover>,
    pub popover_seq: u64,
    pub last_create_key: Option<String>,
    pub create_usage: BTreeMap<String, u32>,
    pub timer_started_at: Option<Instant>,
    pub timer_paused_secs: u64,
    pub timer_task_id: Option<String>,
    pub timer_project_id: Option<String>,
    pub timer_billable: bool,
    pub timer_pomodoro_mode: bool,
    pub timer_picker_open: bool,
    pub active_modal: Option<ModalKind>,
    pub syncing: bool,
    pub tabs_reg: TabsRegistry,
    pub nav_seq: u64,
    pub switch_seq: u64,
    pub last_toggled_switch: Option<&'static str>,
    pub modal_seq: u64,
    pub toast_seq: u64,
    pub toast: Option<(u64, String, Tone)>,
    // Estado interactivo del Catálogo UI (en Configuración)
    pub catalog_tab: usize,
    pub catalog_toggle: bool,
    pub catalog_dropdown_open: bool,
    pub catalog_select_open: bool,
    pub catalog_currency: &'static str,
    pub catalog_date_open: bool,
    pub catalog_cal_year: i32,
    pub catalog_cal_month: u32,
    pub catalog_cal_day: u32,
    pub catalog_switch_a: bool,
    pub catalog_switch_b: bool,
    pub catalog_check: bool,
    pub catalog_radio: usize,
    pub catalog_stepper: f64,
    pub catalog_color_idx: usize,
    pub catalog_chart_table: bool,
    pub catalog_chart_focus: Option<usize>,
    pub catalog_donut_focus: Option<usize>,
    pub catalog_grid_selected: BTreeSet<String>,
    pub catalog_accordion: Option<usize>,
    pub catalog_page: usize,
    pub in_home_notes: Entity<InputState>,
    pub in_ventas_search: Entity<InputState>,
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
            if theme.is_dark() { ComponentThemeMode::Dark } else { ComponentThemeMode::Light },
            Some(window),
            cx,
        );

        let home_layout = db.load_home_layout();
        let home_shortcuts = db.load_home_shortcuts();
        let saved_notes = db.load_home_notes();
        let snapshot = db.dashboard_snapshot().unwrap_or_default();
        let stats = db.stats().unwrap_or_default();
        let dnd_prefs = db.load_dnd_prefs().unwrap_or_default();
        let dnd_status = evaluate_dnd(&dnd_prefs, chrono::Local::now());
        let dismissed = db.load_dismissed_notifications().unwrap_or_default();
        let notifications = build_unified_notifications(&snapshot, &dismissed);
        let chat_messages = db.list_chat_messages().unwrap_or_default();
        let annotations = db.list_annotations().unwrap_or_default();
        let bcv_rate = db.load_bcv_rate().unwrap_or(52.40);
        let session_email = db.load_auth_session().ok().flatten().and_then(|s| s.user_email);
        let last_create_key = db.get_meta("ui:last_create:v1").ok().flatten().filter(|k| find_create_action(k).is_some());
        let create_usage = db
            .get_meta("ui:create_usage:v1")
            .ok()
            .flatten()
            .map(|s| parse_usage_meta(&s))
            .unwrap_or_default();

        let in_home_notes = cx.new(|cx| {
            let mut s = InputState::new(window, cx)
                .placeholder("Lo que no quieres olvidar: ideas, llamadas pendientes, recordatorios...");
            if !saved_notes.is_empty() {
                s.set_value(saved_notes, window, cx);
            }
            s
        });
        let in_ventas_search = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre, empresa, correo o teléfono"));
        let in_1 = cx.new(|cx| InputState::new(window, cx));
        cx.observe(&in_ventas_search, |_, _, cx| cx.notify()).detach();
        // Solo repintamos al teclear en `in_1` si está abierto CommandPalette (evita recargar widgets de fondo en otros modales).
        cx.observe(&in_1, |this, _, cx| {
            if this.active_modal == Some(ModalKind::CommandPalette) {
                cx.notify();
            }
        })
        .detach();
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
            home_layout,
            home_shortcuts,
            home_editing: false,
            home_tasks_filter: "all",
            home_bulk_kind: None,
            active_combobox: None,
            combobox_seq: 0,
            home_context_menu: None,
            context_menu_seq: 0,
            widget_widths: WidgetBoundsRegistry::new(),
            chart_hover_reg: ChartHoverRegistry::new(),
            home_resize_anim: None,
            home_resize_seq: 0,
            home_chart_table: false,
            home_chart_focus: None,
            home_week_focus: None,
            home_week_mode: 1,
            home_week_selected_day: None,
            home_donut_focus: None,
            gastos_chart_focus: None,
            gastos_donut_focus: None,
            editing_doc_id: None,
            doc_editor_panel_tab: 0,
            doc_editor_menu_open: false,
            doc_editor_customer_picker_open: false,
            grid_sort_col: "date",
            grid_sort_dir: SortDir::Desc,
            selected_ids: BTreeSet::new(),
            action_bar_seq: 0,
            active_drawer: None,
            drawer_seq: 0,
            confirm_delete: None,
            alert_seq: 0,
            main_scroll: ScrollHandle::new(),
            scroll_target_x: 0.0,
            scroll_vel_x: 0.0,
            scroll_target_y: 0.0,
            scroll_vel_y: 0.0,
            scroll_animating: false,
            kanban_scroll: ScrollHandle::new(),
            kanban_target_x: 0.0,
            kanban_vel_x: 0.0,
            kanban_animating: false,
            leads_view: 0,
            leads_filter_stages: BTreeSet::new(),
            leads_filter_source: None,
            lead_row_menu: None,
            doc_row_menu: None,
            leads_analysis_order: vec!["funnel", "source", "result"],
            leads_analysis_chart_focus: None,
            leads_source_donut_focus: None,
            leads_stage_donut_focus: None,
            customers_filter: "all",
            customers_filters_picked: BTreeSet::new(),
            customers_show_email: false,
            customers_show_phone: false,
            customers_show_projects: true,
            customer_row_menu: None,
            docs_filter: "all",
            docs_chart_focus: None,
            docs_donut_focus: None,
            editing_customer_id: None,
            editing_catalog_id: None,
            tasks_kanban: true,
            cobros_history: false,
            portal_tab_markup: false,
            active_popover: None,
            popover_seq: 0,
            last_create_key,
            create_usage,
            timer_started_at: None,
            timer_paused_secs: 0,
            timer_task_id: None,
            timer_project_id: None,
            timer_billable: true,
            timer_pomodoro_mode: false,
            timer_picker_open: false,
            active_modal: None,
            syncing: false,
            tabs_reg: TabsRegistry::new(),
            nav_seq: 1,
            switch_seq: 0,
            last_toggled_switch: None,
            modal_seq: 1,
            toast_seq: 0,
            toast: None,
            catalog_tab: 0,
            catalog_toggle: false,
            catalog_dropdown_open: false,
            catalog_select_open: false,
            catalog_currency: "USD",
            catalog_date_open: false,
            catalog_cal_year: 2026,
            catalog_cal_month: 12,
            catalog_cal_day: 11,
            catalog_switch_a: true,
            catalog_switch_b: false,
            catalog_check: true,
            catalog_radio: 0,
            catalog_stepper: 125.0,
            catalog_color_idx: 0,
            catalog_chart_table: false,
            catalog_chart_focus: Some(5),
            catalog_donut_focus: None,
            catalog_grid_selected: BTreeSet::new(),
            catalog_accordion: Some(0),
            catalog_page: 2,
            in_home_notes,
            in_ventas_search,
            in_1,
            in_2,
            in_3,
            in_4,
            in_pass,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn timer_elapsed_secs(&self) -> u64 {
        self.timer_paused_secs
            + self.timer_started_at.map(|st| st.elapsed().as_secs()).unwrap_or(0)
    }

    pub fn timer_is_active(&self) -> bool {
        self.timer_started_at.is_some() || self.timer_paused_secs > 0
    }

    pub fn timer_clock_text(&self) -> String {
        let s = self.timer_elapsed_secs();
        if self.timer_pomodoro_mode {
            let rem = 1500u64.saturating_sub(s);
            format!("{:02}:{:02}", rem / 60, rem % 60)
        } else {
            format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
        }
    }

    pub fn timer_pomodoro_progress(&self) -> f32 {
        (self.timer_elapsed_secs() as f32 / 1500.0).clamp(0.0, 1.0)
    }

    pub fn timer_current_rate(&self) -> f64 {
        self.timer_project_id
            .as_deref()
            .and_then(|pid| self.snapshot.projects.iter().find(|pr| pr.id == pid))
            .or_else(|| self.snapshot.projects.first())
            .map(|pr| pr.hourly_rate.max(50.0))
            .unwrap_or(50.0)
    }

    pub fn timer_live_value(&self) -> f64 {
        if !self.timer_billable {
            return 0.0;
        }
        (self.timer_elapsed_secs() as f64 / 3600.0) * self.timer_current_rate()
    }

    pub fn resolve_primary_create(&self) -> (&'static str, ModalKind) {
        if let Some(ref key) = self.last_create_key
            && let Some((lbl, _ico, kind)) = find_create_action(key)
        {
            return (lbl, kind);
        }
        if let Some((top_k, &cnt)) = self.create_usage.iter().max_by_key(|(_, v)| *v)
            && cnt >= 2
            && let Some((lbl, _ico, kind)) = find_create_action(top_k)
        {
            return (lbl, kind);
        }
        self.active_section.primary_create()
    }

    pub fn most_used_create_key(&self) -> Option<String> {
        self.create_usage
            .iter()
            .max_by_key(|(_, v)| *v)
            .filter(|(_, v)| **v >= 2)
            .map(|(k, _)| k.clone())
    }

    pub fn trigger_create_action(
        &mut self,
        key: &'static str,
        kind: ModalKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_create_key = Some(key.to_string());
        *self.create_usage.entry(key.to_string()).or_insert(0) += 1;
        let _ = self.db.set_meta("ui:last_create:v1", key);
        let serialized = serialize_usage_meta(&self.create_usage);
        let _ = self.db.set_meta("ui:create_usage:v1", &serialized);
        self.open_modal(kind, window, cx);
    }

    pub fn timer_target_label(&self) -> String {
        let task_name = self
            .timer_task_id
            .as_deref()
            .and_then(|tid| self.snapshot.tasks.iter().find(|t| t.id == tid))
            .map(|t| t.title.clone());
        let proj_name = self
            .timer_project_id
            .as_deref()
            .and_then(|pid| self.snapshot.projects.iter().find(|pr| pr.id == pid))
            .map(|pr| pr.name.clone());
        match (task_name, proj_name) {
            (Some(t), Some(pr)) => format!("{t} · {pr}"),
            (Some(t), None) => t,
            (None, Some(pr)) => pr,
            (None, None) => "Sesión general del estudio".into(),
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
        self.session_email = self.db.load_auth_session().ok().flatten().and_then(|s| s.user_email);
        self.push_toast(msg, tone, cx);
    }

    pub fn reset_main_scroll(&mut self) {
        self.scroll_target_x = 0.0;
        self.scroll_vel_x = 0.0;
        self.scroll_target_y = 0.0;
        self.scroll_vel_y = 0.0;
        self.scroll_animating = false;
        self.main_scroll.set_offset(point(px(0.0), px(0.0)));
        self.kanban_target_x = 0.0;
        self.kanban_vel_x = 0.0;
        self.kanban_animating = false;
        self.kanban_scroll.set_offset(point(px(0.0), px(0.0)));
    }

    /// Motor de desplazamiento suave e inercial 2D a 120 FPS (vertical + horizontal + `Shift+Wheel`).
    fn on_main_scroll(&mut self, ev: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let (mut dx, mut dy): (f32, f32) = match ev.delta {
            ScrollDelta::Lines(pt) => (pt.x * 64.0, pt.y * 64.0),
            ScrollDelta::Pixels(pt) => (pt.x.into(), pt.y.into()),
        };
        if ev.modifiers.shift && dx.abs() < 0.01 && dy.abs() > 0.01 {
            dx = dy;
            dy = 0.0;
        }
        if dx.abs() < 0.01 && dy.abs() < 0.01 {
            return;
        }

        let max_x: f32 = f32::from(self.main_scroll.max_offset().x).max(0.0);
        let max_y: f32 = f32::from(self.main_scroll.max_offset().y).max(0.0);
        let can_x = max_x > 0.5 && dx.abs() >= 0.01;
        let can_y = max_y > 0.5 && dy.abs() >= 0.01;
        if !can_x && !can_y {
            return;
        }
        cx.stop_propagation();

        let cur = self.main_scroll.offset();
        let cur_x: f32 = cur.x.into();
        let cur_y: f32 = cur.y.into();
        if !self.scroll_animating {
            self.scroll_target_x = cur_x;
            self.scroll_target_y = cur_y;
        }
        if can_x {
            self.scroll_target_x = (self.scroll_target_x + dx).clamp(-max_x, 0.0);
            self.scroll_vel_x = (self.scroll_vel_x * 0.45 + dx * 0.14).clamp(-92.0, 92.0);
        }
        if can_y {
            self.scroll_target_y = (self.scroll_target_y + dy).clamp(-max_y, 0.0);
            self.scroll_vel_y = (self.scroll_vel_y * 0.45 + dy * 0.14).clamp(-92.0, 92.0);
        }

        if !self.scroll_animating {
            self.scroll_animating = true;
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                    let keep_going = weak
                        .update(cx, |this, cx| {
                            if !this.scroll_animating {
                                return false;
                            }
                            let max_x: f32 = f32::from(this.main_scroll.max_offset().x).max(0.0);
                            let max_y: f32 = f32::from(this.main_scroll.max_offset().y).max(0.0);
                            this.scroll_target_x = (this.scroll_target_x + this.scroll_vel_x).clamp(-max_x, 0.0);
                            this.scroll_target_y = (this.scroll_target_y + this.scroll_vel_y).clamp(-max_y, 0.0);
                            this.scroll_vel_x *= 0.84;
                            this.scroll_vel_y *= 0.84;

                            let cur = this.main_scroll.offset();
                            let cx_pos: f32 = cur.x.into();
                            let cy_pos: f32 = cur.y.into();
                            let diff_x = this.scroll_target_x - cx_pos;
                            let diff_y = this.scroll_target_y - cy_pos;

                            if diff_x.abs() < 0.35
                                && diff_y.abs() < 0.35
                                && this.scroll_vel_x.abs() < 0.20
                                && this.scroll_vel_y.abs() < 0.20
                            {
                                this.main_scroll.set_offset(point(px(this.scroll_target_x), px(this.scroll_target_y)));
                                this.scroll_animating = false;
                                this.scroll_vel_x = 0.0;
                                this.scroll_vel_y = 0.0;
                                cx.notify();
                                return false;
                            }
                            let next_x = (cx_pos + diff_x * 0.21).clamp(-max_x, 0.0);
                            let next_y = (cy_pos + diff_y * 0.21).clamp(-max_y, 0.0);
                            this.main_scroll.set_offset(point(px(next_x), px(next_y)));
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !keep_going {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    /// Motor de desplazamiento horizontal suave e inercial a 120 FPS para tableros Kanban anchos
    /// (soporta gesto horizontal de touchpad y `Shift + Rueda`).
    pub fn on_kanban_scroll(&mut self, ev: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let (mut dx, dy): (f32, f32) = match ev.delta {
            ScrollDelta::Lines(pt) => (pt.x * 68.0, pt.y * 68.0),
            ScrollDelta::Pixels(pt) => (pt.x.into(), pt.y.into()),
        };
        if ev.modifiers.shift && dx.abs() < 0.01 && dy.abs() > 0.01 {
            dx = dy;
        }
        if dx.abs() < 0.01 {
            return;
        }
        let max_x: f32 = f32::from(self.kanban_scroll.max_offset().x).max(0.0);
        if max_x <= 0.5 {
            return;
        }
        cx.stop_propagation();

        let cur_x: f32 = self.kanban_scroll.offset().x.into();
        if !self.kanban_animating {
            self.kanban_target_x = cur_x;
        }
        self.kanban_target_x = (self.kanban_target_x + dx).clamp(-max_x, 0.0);
        self.kanban_vel_x = (self.kanban_vel_x * 0.45 + dx * 0.15).clamp(-96.0, 96.0);

        if !self.kanban_animating {
            self.kanban_animating = true;
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                    let keep = weak
                        .update(cx, |this, cx| {
                            if !this.kanban_animating {
                                return false;
                            }
                            let max_x: f32 = f32::from(this.kanban_scroll.max_offset().x).max(0.0);
                            this.kanban_target_x = (this.kanban_target_x + this.kanban_vel_x).clamp(-max_x, 0.0);
                            this.kanban_vel_x *= 0.84;

                            let cur_x: f32 = this.kanban_scroll.offset().x.into();
                            let diff = this.kanban_target_x - cur_x;
                            if diff.abs() < 0.35 && this.kanban_vel_x.abs() < 0.20 {
                                this.kanban_scroll.set_offset(point(px(this.kanban_target_x), px(0.0)));
                                this.kanban_animating = false;
                                this.kanban_vel_x = 0.0;
                                cx.notify();
                                return false;
                            }
                            let next_x = (cur_x + diff * 0.22).clamp(-max_x, 0.0);
                            this.kanban_scroll.set_offset(point(px(next_x), px(0.0)));
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    /// Redimensionamiento en vivo de widgets de `Inicio` arrastrando su borde lateral derecho.
    fn on_widget_resize_move(
        &mut self,
        ev: &DragMoveEvent<views::ResizingHomeWidget>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drag = ev.drag(cx);
        if drag.sizes.len() <= 1 {
            return;
        }
        let cur_x: f32 = ev.event.position.x.into();
        let start_x = match drag.start_x.get() {
            Some(x) => x,
            None => {
                drag.start_x.set(Some(cur_x));
                cur_x
            }
        };
        let dx = cur_x - start_x;
        let step = (dx / 105.0).round() as isize;
        let target_idx = (drag.start_size_idx as isize + step)
            .clamp(0, (drag.sizes.len() - 1) as isize) as usize;
        let next_sz = drag.sizes[target_idx];
        let id = drag.id.clone();
        if self.home_layout.iter().any(|w| w.id == id && w.size != next_sz) {
            self.resize_home_widget(&id, next_sz, cx);
        }
    }

    pub fn go_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.active_popover = None;
        self.active_modal = None;
        self.active_drawer = None;
        self.active_combobox = None;
        self.home_context_menu = None;
        self.customer_row_menu = None;
        self.lead_row_menu = None;
        self.doc_row_menu = None;
        self.timer_picker_open = false;
        self.editing_doc_id = None;
        self.doc_editor_menu_open = false;
        self.doc_editor_customer_picker_open = false;
        self.selected_ids.clear();
        self.home_bulk_kind = None;
        self.docs_filter = "all";
        self.customers_filter = "all";
        self.customers_filters_picked.clear();
        self.leads_filter_stages.clear();
        self.leads_filter_source = None;
        self.docs_chart_focus = None;
        self.docs_donut_focus = None;
        self.reset_main_scroll();
        let leaving_catalog = self.show_ui_catalog;
        self.show_ui_catalog = false;

        if self.active_section != section || leaving_catalog {
            let old = self.active_section;
            self.prev_section = if self.active_section != section { Some(old) } else { None };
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
            if self.active_section.area() != area || self.show_ui_catalog || self.editing_doc_id.is_some() {
                self.go_section(first, cx);
            } else {
                self.active_popover = None;
                cx.notify();
            }
        }
    }

    /* ── Fase P1: DataGrid Sort & Selection + ActionBar ──────────────────── */

    pub fn toggle_sort(&mut self, col: &'static str, cx: &mut Context<Self>) {
        if self.grid_sort_col == col {
            self.grid_sort_dir = self.grid_sort_dir.flip();
        } else {
            self.grid_sort_col = col;
            self.grid_sort_dir = SortDir::Asc;
        }
        cx.notify();
    }

    pub fn toggle_select_id(&mut self, id: &str, cx: &mut Context<Self>) {
        let was_empty = self.selected_ids.is_empty();
        if !self.selected_ids.remove(id) {
            self.selected_ids.insert(id.to_string());
        }
        if was_empty && !self.selected_ids.is_empty() {
            self.action_bar_seq += 1;
        }
        cx.notify();
    }

    pub fn toggle_select_all(&mut self, ids: &[String], cx: &mut Context<Self>) {
        let all_selected = !ids.is_empty() && ids.iter().all(|id| self.selected_ids.contains(id));
        if all_selected {
            self.selected_ids.clear();
        } else {
            let was_empty = self.selected_ids.is_empty();
            for id in ids {
                self.selected_ids.insert(id.clone());
            }
            if was_empty && !self.selected_ids.is_empty() {
                self.action_bar_seq += 1;
            }
        }
        cx.notify();
    }

    /* ── Fase P2: Inicio Personalizable & DocEditor ──────────────────────── */

    pub fn move_home_widget(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from < self.home_layout.len() && to < self.home_layout.len() && from != to {
            let w = self.home_layout.remove(from);
            self.home_layout.insert(to, w);
            let _ = self.db.save_home_layout(&self.home_layout);
            cx.notify();
        }
    }

    pub fn reorder_home_widget_by_id(&mut self, dragged_id: &str, target_id: &str, cx: &mut Context<Self>) {
        if dragged_id == target_id {
            return;
        }
        let from = self.home_layout.iter().position(|w| w.id == dragged_id);
        let to = self.home_layout.iter().position(|w| w.id == target_id);
        if let (Some(f), Some(t)) = (from, to) {
            let w = self.home_layout.remove(f);
            self.home_layout.insert(t, w);
            let _ = self.db.save_home_layout(&self.home_layout);
            cx.notify();
        }
    }

    pub fn move_home_widget_to_end(&mut self, dragged_id: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.home_layout.iter().position(|w| w.id == dragged_id) {
            let w = self.home_layout.remove(f);
            self.home_layout.push(w);
            let _ = self.db.save_home_layout(&self.home_layout);
            cx.notify();
        }
    }

    pub fn toggle_home_shortcut(&mut self, shortcut_id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.home_shortcuts.iter().position(|s| s == shortcut_id) {
            if self.home_shortcuts.len() > 1 {
                self.home_shortcuts.remove(pos);
            } else {
                self.push_toast("Mantén al menos un acceso directo", Tone::Warning, cx);
                return;
            }
        } else {
            self.home_shortcuts.push(shortcut_id.to_string());
        }
        let _ = self.db.save_home_shortcuts(&self.home_shortcuts);
        cx.notify();
    }

    pub fn run_home_shortcut(&mut self, shortcut_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match shortcut_id {
            "factura" => self.open_modal(ModalKind::NewDoc("invoice"), window, cx),
            "cotizacion" => self.open_modal(ModalKind::NewDoc("quote"), window, cx),
            "propuesta" => self.open_modal(ModalKind::NewDoc("proposal"), window, cx),
            "lead" => self.open_modal(ModalKind::NewLead, window, cx),
            "cliente" => self.open_modal(ModalKind::NewCustomer, window, cx),
            "servicio" => self.open_modal(ModalKind::NewCatalogItem, window, cx),
            "proyecto" => self.open_modal(ModalKind::NewProject, window, cx),
            "tarea" => self.open_modal(ModalKind::NewTask, window, cx),
            "horas" => self.go_section(Section::Horas, cx),
            "pagina" => self.open_modal(ModalKind::NewPage, window, cx),
            "gasto" => self.open_modal(ModalKind::NewExpense, window, cx),
            "publicacion" => self.open_modal(ModalKind::NewCampaign, window, cx),
            "go:cobros" => self.go_section(Section::Cobros, cx),
            "go:facturas" => self.go_section(Section::Facturas, cx),
            "go:tareas" => self.go_section(Section::Tareas, cx),
            "go:horas" => self.go_section(Section::Horas, cx),
            "go:leads" => self.go_section(Section::Leads, cx),
            "go:marketing" => self.go_section(Section::Marketing, cx),
            "go:paginas" => self.go_section(Section::Paginas, cx),
            "go:portal" => self.go_section(Section::Portal, cx),
            _ => {}
        }
    }

    pub fn save_home_notes_now(&mut self, cx: &mut Context<Self>) {
        let text = self.in_home_notes.read(cx).value().to_string();
        let _ = self.db.save_home_notes(&text);
        self.push_toast("Notas guardadas en SQLite", Tone::Success, cx);
    }

    pub fn resize_home_widget(&mut self, id: &str, size: &str, cx: &mut Context<Self>) {
        let units = |s: &str| -> f32 {
            match s {
                "s" => 4.0,
                "m" => 6.0,
                "l" => 8.0,
                _ => 12.0,
            }
        };
        if let Some(w) = self.home_layout.iter_mut().find(|w| w.id == id) {
            if w.size == size {
                return;
            }
            let old_u = units(&w.size);
            let new_u = units(size);
            let expanding = new_u > old_u;
            let from_w = self.widget_widths.width_of(id).unwrap_or(old_u * 96.0);
            let to_w = (from_w * (new_u / old_u)).clamp(240.0, 1640.0);

            w.size = size.to_string();
            let _ = self.db.save_home_layout(&self.home_layout);

            self.home_resize_seq = self.home_resize_seq.wrapping_add(1);
            let seq = self.home_resize_seq;
            self.home_resize_anim = Some((id.to_string(), seq, from_w, to_w, expanding));
            cx.notify();

            cx.spawn(async move |weak, cx| {
                cx.background_executor().timer(Duration::from_millis(280)).await;
                let _ = weak.update(cx, |this, cx| {
                    if this.home_resize_anim.as_ref().is_some_and(|a| a.1 == seq) {
                        this.home_resize_anim = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub fn toggle_combobox(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.home_context_menu = None;
        self.timer_picker_open = false;
        if self.active_combobox == Some(key) {
            self.active_combobox = None;
        } else {
            self.combobox_seq = self.combobox_seq.wrapping_add(1);
            self.active_combobox = Some(key);
        }
        cx.notify();
    }

    pub fn toggle_home_context_menu(&mut self, target: HomeContextMenu, cx: &mut Context<Self>) {
        self.active_combobox = None;
        self.timer_picker_open = false;
        if self.home_context_menu.as_ref() == Some(&target) {
            self.home_context_menu = None;
        } else {
            self.context_menu_seq = self.context_menu_seq.wrapping_add(1);
            self.home_context_menu = Some(target);
        }
        cx.notify();
    }

    pub fn close_floating_menus(&mut self, cx: &mut Context<Self>) {
        let changed = self.active_combobox.is_some()
            || self.home_context_menu.is_some()
            || self.customer_row_menu.is_some()
            || self.lead_row_menu.is_some()
            || self.doc_row_menu.is_some()
            || self.doc_editor_menu_open
            || self.doc_editor_customer_picker_open
            || self.timer_picker_open;
        if changed {
            self.active_combobox = None;
            self.home_context_menu = None;
            self.customer_row_menu = None;
            self.lead_row_menu = None;
            self.doc_row_menu = None;
            self.doc_editor_menu_open = false;
            self.doc_editor_customer_picker_open = false;
            self.timer_picker_open = false;
            cx.notify();
        }
    }

    /// Crea un borrador limpio y abre el editor visual `DocEditor` directamente (paridad 1:1 `Documentos.jsx:140`).
    /// Para propuestas, abre el selector de plantillas `ProposalTemplates`.
    pub fn create_and_edit_doc(&mut self, doc_type: &'static str, cx: &mut Context<Self>) {
        if doc_type == "proposal" {
            self.active_popover = None;
            self.modal_seq += 1;
            self.active_modal = Some(ModalKind::ProposalTemplates);
            cx.notify();
            return;
        }
        let today = today_iso();
        let due = (chrono::Local::now().date_naive() + chrono::Duration::days(15))
            .format("%Y-%m-%d")
            .to_string();
        let customer_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
        let saved = self.db.save_doc(DocRecord {
            doc_type: doc_type.into(),
            status: "draft".into(),
            customer_id,
            currency: "USD".into(),
            issue_date: today,
            due_date: (doc_type == "invoice").then_some(due.clone()),
            valid_until: (doc_type == "quote").then_some(due),
            items: vec![DocLineItem {
                description: "Servicio profesional".into(),
                qty: 1.0,
                price: 0.0,
            }],
            tax: Some(DocTax { rate: 16.0 }),
            ..Default::default()
        });
        let sec = if doc_type == "quote" { Section::Cotizaciones } else { Section::Facturas };
        self.go_section(sec, cx);
        if let Ok(doc) = saved {
            self.editing_doc_id = Some(doc.id);
        }
        self.reload(
            if doc_type == "quote" {
                "Cotización borrador abierta en DocEditor"
            } else {
                "Factura borrador abierta en DocEditor"
            },
            Tone::Success,
            cx,
        );
    }

    pub fn create_proposal_from_template(
        &mut self,
        title: &str,
        items: Vec<(&str, f64)>,
        notes: &str,
        cx: &mut Context<Self>,
    ) {
        let today = today_iso();
        let valid = (chrono::Local::now().date_naive() + chrono::Duration::days(15))
            .format("%Y-%m-%d")
            .to_string();
        let customer_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
        let line_items = items
            .into_iter()
            .map(|(d, p)| DocLineItem {
                description: d.to_string(),
                qty: 1.0,
                price: p,
            })
            .collect();
        let saved = self.db.save_doc(DocRecord {
            doc_type: "proposal".into(),
            status: "draft".into(),
            customer_id,
            currency: "USD".into(),
            issue_date: today,
            valid_until: Some(valid),
            notes: notes.to_string(),
            items: line_items,
            ..Default::default()
        });
        self.go_section(Section::Propuestas, cx);
        if let Ok(doc) = saved {
            self.editing_doc_id = Some(doc.id);
        }
        self.reload(format!("Propuesta «{title}» abierta en DocEditor"), Tone::Success, cx);
    }

    pub fn toggle_customer_filter_opt(&mut self, opt: &'static str, cx: &mut Context<Self>) {
        if !self.customers_filters_picked.remove(opt) {
            self.customers_filters_picked.insert(opt);
        }
        self.selected_ids.clear();
        cx.notify();
    }

    pub fn toggle_lead_stage_filter(&mut self, stage: &'static str, cx: &mut Context<Self>) {
        if !self.leads_filter_stages.remove(stage) {
            self.leads_filter_stages.insert(stage);
        }
        self.selected_ids.clear();
        cx.notify();
    }

    pub fn bulk_set_leads_stage(&mut self, ids: Vec<String>, stage: &str, cx: &mut Context<Self>) {
        let mut n = 0usize;
        for id in ids {
            if let Ok(Some(_)) = self.db.set_lead_stage(&id, stage) {
                n += 1;
            }
            self.selected_ids.remove(&id);
        }
        self.lead_row_menu = None;
        if n > 0 {
            let lbl = match stage {
                "contacted" => "Contactado",
                "proposal" => "Propuesta",
                "won" => "Ganado",
                "lost" => "Perdido",
                _ => "Nuevo",
            };
            self.reload(format!("{n} leads pasados a {lbl}"), Tone::Success, cx);
        }
    }

    pub fn bulk_set_leads_followup_today(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let today = today_iso();
        let mut n = 0usize;
        for id in ids {
            if let Ok(Some(_)) = self.db.set_lead_followup(&id, Some(today.clone()), None) {
                n += 1;
            }
            self.selected_ids.remove(&id);
        }
        self.lead_row_menu = None;
        if n > 0 {
            self.reload(format!("{n} seguimientos programados para hoy"), Tone::Accent, cx);
        }
    }

    pub fn advance_lead_stage(&mut self, lead_id: &str, cx: &mut Context<Self>) {
        self.lead_row_menu = None;
        let next = self
            .snapshot
            .leads
            .iter()
            .find(|l| l.id == lead_id)
            .map(|l| match l.stage.as_str() {
                "new" => "contacted",
                "contacted" => "proposal",
                "proposal" => "won",
                _ => "won",
            })
            .unwrap_or("contacted");
        self.move_lead_stage(lead_id, next, cx);
    }

    pub fn set_sort_exact(&mut self, col: &'static str, dir: SortDir, cx: &mut Context<Self>) {
        self.grid_sort_col = col;
        self.grid_sort_dir = dir;
        self.active_combobox = None;
        cx.notify();
    }

    pub fn move_leads_analysis_card(&mut self, idx: usize, delta: isize, cx: &mut Context<Self>) {
        let next = (idx as isize + delta).clamp(0, (self.leads_analysis_order.len() - 1) as isize) as usize;
        if idx < self.leads_analysis_order.len() && next != idx {
            self.leads_analysis_order.swap(idx, next);
            cx.notify();
        }
    }

    pub fn onboard_lead_one_click(&mut self, lead_id: &str, cx: &mut Context<Self>) {
        let Some(lead) = self.snapshot.leads.iter().find(|l| l.id == lead_id).cloned() else {
            return;
        };
        let _ = self.db.set_lead_stage(lead_id, "won");
        let cust_id = if let Ok(Some(c)) = self.db.convert_lead_to_customer(lead_id) {
            c.id
        } else {
            lead.converted_customer_id.clone().unwrap_or_default()
        };
        let today = today_iso();
        let valid = (chrono::Local::now().date_naive() + chrono::Duration::days(15))
            .format("%Y-%m-%d")
            .to_string();
        let saved = self.db.save_doc(DocRecord {
            doc_type: "proposal".into(),
            status: "draft".into(),
            customer_id: cust_id,
            currency: if lead.currency.is_empty() { "USD".into() } else { lead.currency },
            issue_date: today,
            valid_until: Some(valid),
            notes: format!("Propuesta generada desde onboarding 1-clic para {}.", lead.name),
            items: vec![DocLineItem {
                description: if lead.interest.is_empty() { "Servicios profesionales Schwarck".into() } else { lead.interest },
                qty: 1.0,
                price: lead.value,
            }],
            ..Default::default()
        });
        self.active_drawer = None;
        self.go_section(Section::Propuestas, cx);
        if let Ok(doc) = saved {
            self.editing_doc_id = Some(doc.id);
        }
        self.reload(format!("Onboarding 1-clic listo para {}", lead.name), Tone::Success, cx);
    }

    pub fn set_doc_tax_rate(&mut self, doc_id: &str, rate: f64, cx: &mut Context<Self>) {
        if let Ok(docs) = self.db.list_docs()
            && let Some(mut d) = docs.into_iter().find(|x| x.id == doc_id)
        {
            d.tax = if rate > 0.0 { Some(DocTax { rate }) } else { None };
            let _ = self.db.save_doc(d);
            self.reload(
                if rate > 0.0 { format!("IVA {rate:.0}% aplicado") } else { "Documento exento de IVA".into() },
                Tone::Accent,
                cx,
            );
        }
    }

    pub fn bump_doc_line_qty(&mut self, doc_id: &str, idx: usize, delta: f64, cx: &mut Context<Self>) {
        if let Ok(docs) = self.db.list_docs()
            && let Some(mut d) = docs.into_iter().find(|x| x.id == doc_id)
            && let Some(line) = d.items.get_mut(idx)
        {
            line.qty = (line.qty + delta).max(1.0);
            let _ = self.db.save_doc(d);
            self.reload("Cantidad actualizada", Tone::Accent, cx);
        }
    }

    pub fn toggle_home_bulk_id(&mut self, kind: HomeBulkKind, id: &str, cx: &mut Context<Self>) {
        if self.home_bulk_kind != Some(kind) {
            self.selected_ids.clear();
            self.home_bulk_kind = Some(kind);
        }
        let was_empty = self.selected_ids.is_empty();
        if !self.selected_ids.remove(id) {
            self.selected_ids.insert(id.to_string());
        }
        if self.selected_ids.is_empty() {
            self.home_bulk_kind = None;
        } else if was_empty {
            self.action_bar_seq += 1;
        }
        cx.notify();
    }

    pub fn toggle_select_all_home_bulk(&mut self, kind: HomeBulkKind, ids: &[String], cx: &mut Context<Self>) {
        let all_on = self.home_bulk_kind == Some(kind)
            && !ids.is_empty()
            && ids.iter().all(|id| self.selected_ids.contains(id));
        if all_on {
            self.selected_ids.clear();
            self.home_bulk_kind = None;
        } else {
            let was_empty = self.selected_ids.is_empty();
            self.selected_ids.clear();
            self.home_bulk_kind = Some(kind);
            for id in ids {
                self.selected_ids.insert(id.clone());
            }
            if was_empty && !self.selected_ids.is_empty() {
                self.action_bar_seq += 1;
            }
        }
        cx.notify();
    }

    pub fn bulk_collect_invoices(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let mut collected_n = 0usize;
        let mut total_paid = 0.0_f64;
        for id in ids {
            if let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == id).cloned() {
                let due = doc.totals().due;
                if due > 0.004 && self.db.record_doc_payment(&id, due, "Transferencia / Zelle").is_ok() {
                    collected_n += 1;
                    total_paid += due;
                }
            }
            self.selected_ids.remove(&id);
        }
        self.home_bulk_kind = None;
        self.active_combobox = None;
        self.home_context_menu = None;
        if collected_n > 0 {
            self.reload(
                format!(
                    "{collected_n} {} (${total_paid:.2})",
                    if collected_n == 1 { "factura cobrada" } else { "facturas cobradas" }
                ),
                Tone::Success,
                cx,
            );
        }
    }

    pub fn bulk_copy_whatsapp_reminders(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let mut lines = Vec::new();
        for id in &ids {
            if let Some(doc) = self.snapshot.docs.iter().find(|d| &d.id == id) {
                let due = doc.totals().due;
                let cust = self
                    .snapshot
                    .customers
                    .iter()
                    .find(|c| c.id == doc.customer_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("Cliente");
                let num = if doc.number.is_empty() { "Factura" } else { doc.number.as_str() };
                lines.push(format!(
                    "Hola {cust}, te recordamos el saldo pendiente de {num}: ${due:.2} (Bs. {:.2} a tasa BCV {:.2}).",
                    due * self.bcv_rate,
                    self.bcv_rate
                ));
            }
        }
        self.home_context_menu = None;
        if lines.is_empty() {
            self.push_toast("No hay facturas válidas seleccionadas", Tone::Warning, cx);
        } else {
            let n = lines.len();
            self.copy_text_toast(
                lines.join("\n"),
                if n == 1 {
                    "Recordatorio de WhatsApp copiado".into()
                } else {
                    format!("{n} recordatorios de WhatsApp copiados")
                },
                cx,
            );
        }
    }

    pub fn bulk_set_tasks_status(&mut self, ids: Vec<String>, status: &str, cx: &mut Context<Self>) {
        let mut n = 0usize;
        for id in ids {
            if let Ok(Some(_)) = self.db.set_task_status(&id, status) {
                n += 1;
            }
            self.selected_ids.remove(&id);
        }
        self.home_bulk_kind = None;
        self.active_combobox = None;
        self.home_context_menu = None;
        if n > 0 {
            let lbl = match status {
                "done" => "marcadas como hechas",
                "doing" => "pasadas a En curso",
                "review" => "enviadas a Revisión",
                _ => "actualizadas",
            };
            self.reload(format!("{n} tareas {lbl}"), Tone::Success, cx);
        }
    }

    pub fn bulk_set_tasks_due_today(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let today = today_iso();
        let mut n = 0usize;
        for id in ids {
            if let Ok(Some(_)) = self.db.set_task_due_date(&id, &today) {
                n += 1;
            }
            self.selected_ids.remove(&id);
        }
        self.home_bulk_kind = None;
        self.active_combobox = None;
        if n > 0 {
            self.reload(format!("{n} tareas programadas para hoy"), Tone::Accent, cx);
        }
    }

    pub fn set_task_priority(&mut self, task_id: &str, priority: &str, cx: &mut Context<Self>) {
        self.home_context_menu = None;
        if let Ok(Some(_)) = self.db.set_task_priority(task_id, priority) {
            self.reload(format!("Prioridad actualizada a {priority}"), Tone::Accent, cx);
        }
    }

    pub fn set_task_due_offset(&mut self, task_id: &str, days_from_today: i64, cx: &mut Context<Self>) {
        self.home_context_menu = None;
        let iso = (chrono::Local::now().date_naive() + chrono::Duration::days(days_from_today))
            .format("%Y-%m-%d")
            .to_string();
        if let Ok(Some(_)) = self.db.set_task_due_date(task_id, &iso) {
            let lbl = if days_from_today == 0 {
                "Hoy".to_string()
            } else if days_from_today == 1 {
                "Mañana".to_string()
            } else {
                iso
            };
            self.reload(format!("Fecha actualizada: {lbl}"), Tone::Accent, cx);
        }
    }

    pub fn remove_home_widget(&mut self, id: &str, cx: &mut Context<Self>) {
        self.home_layout.retain(|w| w.id != id);
        let _ = self.db.save_home_layout(&self.home_layout);
        self.push_toast("Widget quitado de Inicio", Tone::Default, cx);
    }

    /// Añade o quita un widget desde la galería SIN cerrar el pop-up hasta que el usuario pulse «Listo».
    pub fn toggle_home_widget_in_gallery(&mut self, id: &str, size: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.home_layout.iter().position(|w| w.id == id) {
            self.home_layout.remove(pos);
            let _ = self.db.save_home_layout(&self.home_layout);
            self.push_toast("Widget quitado de Inicio", Tone::Default, cx);
        } else {
            self.home_layout.push(HomeWidgetSlot { id: id.into(), size: size.into() });
            let _ = self.db.save_home_layout(&self.home_layout);
            self.push_toast("Widget añadido a Inicio", Tone::Success, cx);
        }
    }

    pub fn reset_home_layout(&mut self, cx: &mut Context<Self>) {
        self.home_layout = default_home_layout();
        let _ = self.db.save_home_layout(&self.home_layout);
        self.push_toast("Tablero Inicio restablecido", Tone::Accent, cx);
    }

    pub fn open_edit_customer(&mut self, customer_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.snapshot.customers.iter().find(|x| x.id == customer_id).cloned() else {
            return;
        };
        self.editing_customer_id = Some(c.id);
        self.active_popover = None;
        self.in_1.update(cx, |s, cx| s.set_value(c.name, window, cx));
        self.in_2.update(cx, |s, cx| s.set_value(c.company, window, cx));
        self.in_3.update(cx, |s, cx| s.set_value(c.email, window, cx));
        self.in_4.update(cx, |s, cx| s.set_value(c.phone, window, cx));
        self.modal_seq += 1;
        self.active_modal = Some(ModalKind::EditCustomer);
        cx.notify();
    }

    pub fn open_edit_catalog(&mut self, item_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(it) = self.snapshot.catalog.iter().find(|x| x.id == item_id).cloned() else {
            return;
        };
        self.editing_catalog_id = Some(it.id);
        self.active_popover = None;
        self.in_1.update(cx, |s, cx| s.set_value(it.name, window, cx));
        self.in_2.update(cx, |s, cx| s.set_value(it.description, window, cx));
        self.in_3.update(cx, |s, cx| s.set_value(format!("{:.2}", it.price), window, cx));
        self.in_4.update(cx, |s, cx| s.set_value(it.currency, window, cx));
        self.modal_seq += 1;
        self.active_modal = Some(ModalKind::EditCatalogItem);
        cx.notify();
    }

    pub fn set_lead_followup(
        &mut self,
        lead_id: &str,
        days_from_today: Option<i64>,
        note: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let next_at = days_from_today.map(|d| {
            (chrono::Local::now().date_naive() + chrono::Duration::days(d))
                .format("%Y-%m-%d")
                .to_string()
        });
        if let Ok(Some(_)) = self.db.set_lead_followup(lead_id, next_at, note) {
            self.reload("Siguiente paso actualizado", Tone::Success, cx);
        }
    }

    pub fn set_lead_source(&mut self, lead_id: &str, source: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_lead_source(lead_id, source) {
            self.reload(format!("Fuente actualizada a {source}"), Tone::Accent, cx);
        }
    }

    pub fn copy_text_toast(&mut self, text: String, msg: impl Into<String>, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.push_toast(msg, Tone::Success, cx);
    }

    pub fn bulk_void_docs(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let mut count = 0usize;
        for id in ids {
            if let Ok(Some(_)) = self.db.set_doc_status(&id, "void") {
                count += 1;
            }
            self.selected_ids.remove(&id);
        }
        self.reload(
            if count == 1 { "Documento anulado".into() } else { format!("{count} documentos anulados") },
            Tone::Warning,
            cx,
        );
    }

    pub fn export_selected_csv(&mut self, table: &'static str, cx: &mut Context<Self>) {
        let mut lines = Vec::new();
        if table == "crm_customers" {
            lines.push("Nombre,Empresa,Correo,Telefono,Moneda".to_string());
            for c in &self.snapshot.customers {
                if self.selected_ids.contains(&c.id) {
                    lines.push(format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"", c.name, c.company, c.email, c.phone, c.currency));
                }
            }
        } else if table == "crm_leads" {
            lines.push("Nombre,Empresa,Interes,Etapa,Fuente,Valor,SiguientePaso".to_string());
            for l in &self.snapshot.leads {
                if self.selected_ids.contains(&l.id) {
                    lines.push(format!(
                        "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{:.2},\"{}\"",
                        l.name,
                        l.company,
                        l.interest,
                        l.stage,
                        l.source,
                        l.value,
                        l.next_at.as_deref().unwrap_or("")
                    ));
                }
            }
        } else if table == "crm_docs" {
            lines.push("Numero,Tipo,Cliente,Fecha,Moneda,Total,PorCobrar,Estado".to_string());
            for d in &self.snapshot.docs {
                if self.selected_ids.contains(&d.id) {
                    let t = d.totals();
                    let cust = self.snapshot.customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.as_str()).unwrap_or("");
                    lines.push(format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{:.2},{:.2},\"{}\"", d.number, d.type_label(), cust, d.issue_date, d.currency, t.total, t.due, d.computed_status()));
                }
            }
        }
        let csv = lines.join("\n");
        let dir = std::env::temp_dir().join("schwarck_exports");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{table}-{}.csv", today_iso()));
        let _ = std::fs::write(&path, &csv);
        cx.write_to_clipboard(ClipboardItem::new_string(csv));
        self.push_toast(format!("CSV exportado y copiado ({} filas)", lines.len().saturating_sub(1)), Tone::Success, cx);
    }

    pub fn open_doc_editor(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        self.editing_doc_id = Some(doc_id.to_string());
        self.doc_editor_menu_open = false;
        self.selected_ids.clear();
        self.reset_main_scroll();
        self.nav_seq += 1;
        cx.notify();
    }

    pub fn duplicate_doc(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(dup)) = self.db.duplicate_doc(doc_id) {
            self.editing_doc_id = Some(dup.id);
            self.reload("Documento duplicado como borrador", Tone::Success, cx);
        }
    }

    pub fn convert_doc_to_invoice(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(inv)) = self.db.convert_doc_to_invoice(doc_id) {
            self.active_section = Section::Facturas;
            self.editing_doc_id = Some(inv.id);
            self.reload("Convertido a factura borrador", Tone::Success, cx);
        }
    }

    pub fn set_doc_status(&mut self, doc_id: &str, status: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_doc_status(doc_id, status) {
            self.reload("Estado del documento actualizado", Tone::Accent, cx);
        }
    }

    pub fn remove_doc_line(&mut self, doc_id: &str, idx: usize, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.remove_doc_line_item(doc_id, idx) {
            self.reload("Línea eliminada", Tone::Default, cx);
        }
    }

    pub fn set_doc_customer(&mut self, doc_id: &str, customer_id: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_doc_customer(doc_id, customer_id) {
            self.reload("Cliente del documento actualizado", Tone::Accent, cx);
        }
    }

    pub fn set_doc_currency(&mut self, doc_id: &str, currency: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_doc_currency(doc_id, currency) {
            self.reload(format!("Moneda cambiada a {currency}"), Tone::Accent, cx);
        }
    }

    /* ── Fase P3: Drawer lateral & AlertDialog destructivo ───────────────── */

    pub fn open_drawer(&mut self, target: DrawerTarget, cx: &mut Context<Self>) {
        self.active_popover = None;
        self.drawer_seq += 1;
        self.active_drawer = Some(target);
        cx.notify();
    }

    pub fn close_drawer(&mut self, cx: &mut Context<Self>) {
        self.active_drawer = None;
        cx.notify();
    }

    pub fn request_delete(&mut self, req: ConfirmDelete, cx: &mut Context<Self>) {
        self.alert_seq += 1;
        self.confirm_delete = Some(req);
        cx.notify();
    }

    pub fn confirm_delete_now(&mut self, cx: &mut Context<Self>) {
        let Some(req) = self.confirm_delete.take() else {
            return;
        };
        if req.table == "__demo__" {
            self.push_toast("AlertDialog verificado (ningún dato real borrado)", Tone::Accent, cx);
            return;
        }
        let n = req.ids.len();
        for id in &req.ids {
            let _ = self.db.delete_crm_local(req.table, id);
            self.selected_ids.remove(id);
        }
        if req.close_editor {
            self.editing_doc_id = None;
        }
        self.active_drawer = None;
        self.reload(
            if n == 1 { "Registro eliminado".into() } else { format!("{n} registros eliminados") },
            Tone::Default,
            cx,
        );
    }

    /* ── Acciones estándar de app ────────────────────────────────────────── */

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
        let _ = self.db.set_meta("ui:theme:v1", if next.is_dark() { "dark" } else { "light" });
        ComponentTheme::change(
            if next.is_dark() { ComponentThemeMode::Dark } else { ComponentThemeMode::Light },
            Some(window),
            cx,
        );
        self.push_toast(
            if next.is_dark() { "Tema Oscuro AMOLED activado" } else { "Tema Claro Schwarck activado" },
            Tone::Accent,
            cx,
        );
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if self.theme.is_dark() { AppTheme::Light } else { AppTheme::Dark };
        self.set_theme(next, window, cx);
    }

    pub fn open_modal(&mut self, kind: ModalKind, window: &mut Window, cx: &mut Context<Self>) {
        self.active_popover = None;
        if let ModalKind::NewDoc(doc_type) = kind {
            self.create_and_edit_doc(doc_type, cx);
            return;
        }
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
                    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
                    rt.block_on(async move {
                        let mut client = schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                        let session = client.sign_in_password(&v1, &vp).await.map_err(|e| e.to_string())?;
                        db.save_auth_session(&session).map_err(|e| e.to_string())?;
                        let rep = client.sync_crm(&db).await.map_err(|e| e.to_string())?;
                        Ok::<String, String>(format!("Conectado ({}) · Sync {}↑ / {}↓", session.user_email.unwrap_or(v1), rep.pushed, rep.pulled))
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
                let _ = self.db.save_customer(Customer { name: v1.clone(), company: v2, email: v3, phone: v4, currency: "USD".into(), ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Clientes, cx);
                }
                self.reload(format!("Cliente '{v1}' guardado"), Tone::Success, cx);
            }
            ModalKind::EditCustomer => {
                if v1.is_empty() {
                    self.push_toast("El nombre del cliente es obligatorio", Tone::Warning, cx);
                    return;
                }
                if let Some(cid) = self.editing_customer_id.take()
                    && let Some(mut c) = self.snapshot.customers.iter().find(|x| x.id == cid).cloned()
                {
                    c.name = v1.clone();
                    c.company = v2;
                    c.email = v3;
                    c.phone = v4;
                    let _ = self.db.save_customer(c);
                    self.active_modal = None;
                    self.reload(format!("Cliente '{v1}' actualizado"), Tone::Success, cx);
                }
            }
            ModalKind::NewLead => {
                if v1.is_empty() {
                    self.push_toast("El nombre del lead es obligatorio", Tone::Warning, cx);
                    return;
                }
                let today = today_iso();
                let _ = self.db.save_lead(Lead {
                    name: v1.clone(),
                    company: v2.clone(),
                    interest: v2,
                    value: parse_amount(&v3),
                    source: if v4.is_empty() { "Instagram".into() } else { v4 },
                    stage: "new".into(),
                    currency: "USD".into(),
                    created_on: today.clone(),
                    next_at: Some(today),
                    next_note: "Primer contacto".into(),
                    probability: Some(25),
                    ..Default::default()
                });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Leads, cx);
                }
                self.reload(format!("Lead '{v1}' añadido al embudo"), Tone::Success, cx);
            }
            ModalKind::NewCatalogItem => {
                if v1.is_empty() { return; }
                let _ = self.db.save_catalog_item(CatalogItem { name: v1.clone(), description: v2, price: parse_amount(&v3), currency: if v4.is_empty() { "USD".into() } else { v4 }, ..Default::default() });
                self.go_section(Section::Catalogo, cx);
                self.reload(format!("Servicio '{v1}' guardado"), Tone::Success, cx);
            }
            ModalKind::EditCatalogItem => {
                if v1.is_empty() { return; }
                if let Some(iid) = self.editing_catalog_id.take()
                    && let Some(mut it) = self.snapshot.catalog.iter().find(|x| x.id == iid).cloned()
                {
                    it.name = v1.clone();
                    it.description = v2;
                    it.price = parse_amount(&v3);
                    if !v4.is_empty() {
                        it.currency = v4;
                    }
                    let _ = self.db.save_catalog_item(it);
                    self.active_modal = None;
                    self.reload(format!("Servicio '{v1}' actualizado"), Tone::Success, cx);
                }
            }
            ModalKind::NewPayTemplate => {
                if v1.is_empty() { return; }
                let _ = self.db.save_pay_template(PayTemplate { name: v1.clone(), method: if v2.is_empty() { "Transferencia".into() } else { v2 }, details: v3, is_default: false, ..Default::default() });
                self.go_section(Section::FormasCobro, cx);
                self.reload(format!("Forma de cobro '{v1}' guardada"), Tone::Success, cx);
            }
            ModalKind::NewProject => {
                if v1.is_empty() { return; }
                let cust_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
                let _ = self.db.save_project(Project { name: v1.clone(), customer_id: cust_id, status: "active".into(), budget: parse_amount(&v2), hourly_rate: parse_amount(&v3).max(40.0), currency: "USD".into(), due_date: if v4.is_empty() { today_iso() } else { v4 }, ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Proyectos, cx);
                }
                self.reload(format!("Proyecto '{v1}' creado"), Tone::Success, cx);
            }
            ModalKind::NewTask => {
                if v1.is_empty() { return; }
                let prj_id = self.snapshot.projects.first().map(|p| p.id.clone()).unwrap_or_default();
                let _ = self.db.save_task(Task { project_id: prj_id, title: v1.clone(), status: "todo".into(), priority: if v3.is_empty() { "normal".into() } else { v3 }, due_date: if v2.is_empty() { today_iso() } else { v2 }, ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Tareas, cx);
                }
                self.reload(format!("Tarea '{v1}' creada"), Tone::Success, cx);
            }
            ModalKind::NewDoc(doc_type) => {
                let desc = if v1.is_empty() { "Servicio profesional".into() } else { v1 };
                let price = parse_amount(&v2);
                let tax_rate = parse_amount(&v3);
                let customer_id = self.snapshot.customers.first().map(|c| c.id.clone()).unwrap_or_default();
                let saved = self.db.save_doc(DocRecord {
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
                if let Ok(doc) = saved {
                    self.editing_doc_id = Some(doc.id);
                }
                self.reload("Documento creado y abierto en DocEditor", Tone::Success, cx);
            }
            ModalKind::AddDocLine => {
                if let Some(doc_id) = self.editing_doc_id.clone()
                    && !v1.is_empty()
                {
                    let qty = parse_amount(&v2).max(1.0);
                    let price = parse_amount(&v3);
                    let _ = self.db.add_doc_line_item(&doc_id, DocLineItem { description: v1, qty, price });
                    self.active_modal = None;
                    self.reload("Línea añadida a la hoja", Tone::Success, cx);
                }
            }
            ModalKind::NewExpense => {
                if v1.is_empty() { return; }
                let _ = self.db.save_expense(Expense { concept: v1.clone(), category: if v2.is_empty() { "Operación".into() } else { v2 }, vendor: if v3.is_empty() { "General".into() } else { v3 }, date: today_iso(), amount: parse_amount(&v4), currency: "USD".into(), ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Gastos, cx);
                }
                self.reload(format!("Gasto '{v1}' registrado"), Tone::Success, cx);
            }
            ModalKind::NewCampaign => {
                if v1.is_empty() { return; }
                let _ = self.db.save_campaign(Campaign { name: v1.clone(), channel: if v2.is_empty() { "Instagram".into() } else { v2 }, budget: parse_amount(&v3), status: "active".into(), currency: "USD".into(), ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Marketing, cx);
                }
                self.reload(format!("Campaña '{v1}' creada"), Tone::Success, cx);
            }
            ModalKind::NewPage => {
                if v1.is_empty() { return; }
                let _ = self.db.save_page(Page { title: v1.clone(), icon: "article".into(), summary: v2, ..Default::default() });
                if self.active_section == Section::Resumen {
                    self.active_modal = None;
                } else {
                    self.go_section(Section::Paginas, cx);
                }
                self.reload(format!("Página '{v1}' guardada"), Tone::Success, cx);
            }
            ModalKind::NewChat => {
                if v2.is_empty() { return; }
                let _ = self.db.save_chat_message(ChatMessage { client_id: String::new(), author: if v1.is_empty() { "Schwarck Estudio".into() } else { v1 }, body: v2, ..Default::default() });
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
            ModalKind::CommandPalette | ModalKind::WidgetGallery | ModalKind::ProposalTemplates => {
                self.close_modal(cx)
            }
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
            self.active_drawer = None;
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
                self.editing_doc_id = Some(doc_id.clone());
                self.reload(format!("billWork: borrador {doc_id} abierto"), Tone::Success, cx);
            }
            _ => self.push_toast("Sin horas facturables pendientes", Tone::Warning, cx),
        }
    }

    fn spawn_timer_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let keep = weak
                .update(cx, |this, cx| {
                    if this.timer_started_at.is_some() {
                        if this.timer_pomodoro_mode && this.timer_elapsed_secs() >= 1500 {
                            this.timer_started_at = None;
                            this.timer_paused_secs = 0;
                            this.quick_add_time_for(25, cx);
                            return false;
                        }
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

    pub fn start_timer_for(
        &mut self,
        task_id: Option<String>,
        project_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.home_context_menu = None;
        self.timer_picker_open = false;
        let resolved_project = project_id.or_else(|| {
            task_id
                .as_deref()
                .and_then(|tid| self.snapshot.tasks.iter().find(|t| t.id == tid))
                .map(|t| t.project_id.clone())
                .filter(|pid| !pid.is_empty())
        });
        if task_id.is_some() {
            self.timer_task_id = task_id;
        }
        if resolved_project.is_some() {
            self.timer_project_id = resolved_project;
        }
        let was_running = self.timer_started_at.is_some();
        if !was_running {
            self.timer_started_at = Some(Instant::now());
            self.spawn_timer_ticker(cx);
        }
        let lbl = self.timer_target_label();
        self.push_toast(format!("Cronómetro en marcha · {lbl}"), Tone::Accent, cx);
    }

    pub fn assign_timer_target(
        &mut self,
        task_id: Option<String>,
        project_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.timer_picker_open = false;
        let resolved_project = project_id.or_else(|| {
            task_id
                .as_deref()
                .and_then(|tid| self.snapshot.tasks.iter().find(|t| t.id == tid))
                .map(|t| t.project_id.clone())
                .filter(|pid| !pid.is_empty())
        });
        self.timer_task_id = task_id;
        self.timer_project_id = resolved_project;
        cx.notify();
    }

    pub fn pause_or_resume_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(started) = self.timer_started_at.take() {
            self.timer_paused_secs += started.elapsed().as_secs();
            self.push_toast("Cronómetro en pausa", Tone::Warning, cx);
        } else if self.timer_paused_secs > 0 {
            self.timer_started_at = Some(Instant::now());
            self.spawn_timer_ticker(cx);
            self.push_toast("Cronómetro reanudado", Tone::Success, cx);
        } else {
            self.start_timer_for(self.timer_task_id.clone(), self.timer_project_id.clone(), cx);
        }
    }

    pub fn stop_and_save_timer(&mut self, cx: &mut Context<Self>) {
        let secs = self.timer_elapsed_secs();
        self.timer_started_at = None;
        self.timer_paused_secs = 0;
        let mins = (secs / 60).max(1);
        self.quick_add_time_for(mins, cx);
    }

    pub fn discard_timer(&mut self, cx: &mut Context<Self>) {
        self.timer_started_at = None;
        self.timer_paused_secs = 0;
        self.push_toast("Sesión de cronómetro descartada", Tone::Default, cx);
    }

    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) {
        if self.timer_is_active() {
            self.stop_and_save_timer(cx);
        } else {
            self.start_timer_for(self.timer_task_id.clone(), self.timer_project_id.clone(), cx);
        }
    }

    pub fn quick_add_time(&mut self, minutes: u64, cx: &mut Context<Self>) {
        self.quick_add_time_for(minutes, cx);
    }

    pub fn quick_add_time_for(&mut self, minutes: u64, cx: &mut Context<Self>) {
        self.quick_add_time_on_date(today_iso(), minutes, cx);
    }

    pub fn quick_add_time_on_date(&mut self, date_iso: String, minutes: u64, cx: &mut Context<Self>) {
        let target_proj = self
            .timer_project_id
            .as_deref()
            .and_then(|pid| self.snapshot.projects.iter().find(|p| p.id == pid))
            .or_else(|| self.snapshot.projects.first());
        let (prj_id, rate) = target_proj
            .map(|p| (p.id.clone(), p.hourly_rate.max(50.0)))
            .unwrap_or_else(|| (String::new(), 50.0));
        let desc = self
            .timer_task_id
            .as_deref()
            .and_then(|tid| self.snapshot.tasks.iter().find(|t| t.id == tid))
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Bloque de trabajo registrado".into());
        let _ = self.db.save_time_entry(TimeEntry {
            project_id: prj_id,
            description: desc.clone(),
            date: date_iso,
            minutes,
            rate,
            billable: self.timer_billable,
            ..Default::default()
        });
        self.reload(
            format!("+{minutes} min en «{desc}»{}", if self.timer_billable { "" } else { " (interno)" }),
            Tone::Success,
            cx,
        );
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
        let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == doc_id).cloned() else { return; };
        let cust = self.snapshot.customers.iter().find(|c| c.id == doc.customer_id).cloned();
        let pdf_dir = default_db_path().ok().and_then(|p| p.parent().map(|d| d.join("pdfs"))).unwrap_or_else(|| std::env::temp_dir().join("schwarck_pdfs"));
        if let Ok(path) = export_doc_pdf_to_dir(&pdf_dir, &doc, cust.as_ref()) {
            let p_str = path.display().to_string();
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &p_str]).spawn();
            self.push_toast("PDF vectorial generado y abierto", Tone::Success, cx);
        }
    }

    pub fn export_customer_statement_pdf(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(st)) = self.db.customer_statement(customer_id) else { return; };
        let pdf_dir = default_db_path().ok().and_then(|p| p.parent().map(|d| d.join("pdfs"))).unwrap_or_else(|| std::env::temp_dir().join("schwarck_pdfs"));
        if let Ok(path) = export_statement_pdf_to_dir(&pdf_dir, &st) {
            let p_str = path.display().to_string();
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &p_str]).spawn();
            self.push_toast(format!("Estado PDF abierto ({})", st.customer.name), Tone::Success, cx);
        }
    }

    pub fn send_whatsapp_reminder(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(st)) = self.db.customer_statement(customer_id) else { return; };
        let (msg, url) = build_whatsapp_reminder(&st);
        let _ = self.db.log_payment_reminder(&st, "whatsapp", &msg);
        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
        self.reload(format!("WhatsApp listo (${:.2} / Bs. {:.2})", st.total_due_usd, st.total_due_ves), Tone::Success, cx);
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
        let dir = default_db_path().ok().and_then(|p| p.parent().map(|d| d.join("backups"))).unwrap_or_else(|| std::env::temp_dir().join("schwarck_backups"));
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
        if self.syncing { return; }
        self.syncing = true;
        cx.notify();
        let db = self.db.clone();
        let res = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            rt.block_on(async move {
                let mut client = schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                if let Ok(Some(sess)) = db.load_auth_session() {
                    client.set_access_token(Some(sess.access_token.clone()));
                    match client.sync_crm(&db).await {
                        Ok(r) => return Ok(format!("Sync OK: {}↑ · {}↓", r.pushed, r.pulled)),
                        Err(_) if !sess.refresh_token.is_empty() => {
                            let renewed = client.refresh_session(&sess.refresh_token).await.map_err(|e| e.to_string())?;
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
            if self.confirm_delete.is_some() {
                self.confirm_delete = None;
                cx.notify();
            } else if self.active_modal.is_some() {
                self.close_modal(cx);
            } else if self.active_drawer.is_some() {
                self.close_drawer(cx);
            } else if self.home_context_menu.is_some()
                || self.active_combobox.is_some()
                || self.customer_row_menu.is_some()
                || self.lead_row_menu.is_some()
                || self.doc_row_menu.is_some()
                || self.timer_picker_open
            {
                self.close_floating_menus(cx);
            } else if self.active_popover.is_some() {
                self.active_popover = None;
                cx.notify();
            } else if !self.selected_ids.is_empty() {
                self.selected_ids.clear();
                self.home_bulk_kind = None;
                cx.notify();
            }
        }
    }

    fn render_section_body(&self, sec: Section, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        match sec {
            Section::Resumen => views::render_home(self, p, cx).into_any_element(),
            Section::Leads => views::render_leads(self, p, cx).into_any_element(),
            Section::Clientes => views::render_customers(self, p, cx).into_any_element(),
            Section::Propuestas => views::render_documents(self, "proposal", "Propuestas", "Nueva propuesta", IconName::PaperPlane, p, cx).into_any_element(),
            Section::Cotizaciones => views::render_documents(self, "quote", "Cotizaciones", "Nueva cotización", IconName::FileText, p, cx).into_any_element(),
            Section::Facturas => views::render_documents(self, "invoice", "Facturas", "Nueva factura", IconName::Receipt, p, cx).into_any_element(),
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

    fn render_drawer(&self, target: &DrawerTarget, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let close = close_button("dr-close", p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.close_drawer(cx)))
            .into_any_element();

        match target {
            DrawerTarget::Customer(cid) => {
                let Some(c) = self.snapshot.customers.iter().find(|x| &x.id == cid) else {
                    return div().into_any_element();
                };
                let docs: Vec<&DocRecord> = self.snapshot.docs.iter().filter(|d| d.customer_id == c.id).collect();
                let projects_n = self.snapshot.projects.iter().filter(|pr| pr.customer_id == c.id).count();
                let billed: f64 = docs.iter().filter(|d| d.doc_type == "invoice" && d.status != "draft" && d.status != "void").map(|d| d.totals().total).sum();
                let collected: f64 = docs.iter().map(|d| d.totals().paid).sum();
                let due: f64 = docs.iter().filter(|d| d.doc_type == "invoice" && d.status != "void").map(|d| d.totals().due).sum();
                let overdue_n = docs.iter().filter(|d| d.doc_type == "invoice" && d.computed_status() == "overdue").count();
                let cid_edit = c.id.clone();
                let cid_del = c.id.clone();
                let cname = c.name.clone();
                let cid_pdf = c.id.clone();
                let cid_wa = c.id.clone();
                let c_email = c.email.clone();

                let body = div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(person_avatar(&c.name, p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(c.name.clone()))
                                            .child(div().text_xs().text_color(p.muted).child(if c.company.is_empty() { "Cliente directo".into() } else { c.company.clone() })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        hero_button_icon("dr-cu-edit", IconName::Pencil, "Editar", BtnVariant::Secondary, p)
                                            .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_customer(&cid_edit, w, cx))),
                                    )
                                    .child(
                                        icon_button("dr-cu-del", IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p)
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                this.request_delete(
                                                    ConfirmDelete {
                                                        table: "crm_customers",
                                                        ids: vec![cid_del.clone()],
                                                        heading: format!("¿Eliminar a {cname}?"),
                                                        message: "Sus documentos se quedan como están: cada uno guarda su copia de sus datos.".into(),
                                                        close_editor: false,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
                    // 4 tarjetas Stat exactas de `Clientes.jsx:314-319`
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(2)
                            .gap(px(8.0))
                            .child(stat_card("Facturado", format!("${billed:.2}"), format!("{} documentos", docs.len()), None, p))
                            .child(stat_card("Cobrado", format!("${collected:.2}"), "Pagos registrados", Some(Tone::Success), p))
                            .child(stat_card(
                                "Por cobrar",
                                format!("${due:.2}"),
                                if overdue_n > 0 { format!("{overdue_n} vencidas") } else { format!("Bs. {:.0}", due * self.bcv_rate) },
                                if overdue_n > 0 { Some(Tone::Danger) } else { Some(Tone::Accent) },
                                p,
                            ))
                            .child(stat_card("Proyectos", projects_n.to_string(), "En espacio Trabajo", None, p)),
                    )
                    // Datos de contacto
                    .child(
                        div()
                            .rounded(px(18.0))
                            .bg(p.surface_secondary)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("CONTACTO"))
                            .children((!c.email.is_empty()).then(|| {
                                let em = c_email.clone();
                                div()
                                    .id("dr-cu-copy-em")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .rounded(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.surface))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.copy_text_toast(em.clone(), "Correo copiado", cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Envelope, 14.0, p.muted)).child(div().text_xs().child(c.email.clone())))
                                    .child(icon(IconName::Copy, 13.0, p.muted))
                            }))
                            .children((!c.phone.is_empty()).then(|| {
                                div().px(px(6.0)).py(px(3.0)).flex().items_center().gap(px(8.0)).child(icon(IconName::Smartphone, 14.0, p.muted)).child(div().text_xs().child(c.phone.clone()))
                            }))
                            .children((!c.notes.is_empty()).then(|| {
                                div().mt(px(4.0)).p(px(8.0)).rounded(px(12.0)).bg(p.surface).text_xs().text_color(p.muted).child(c.notes.clone())
                            })),
                    )
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(format!("DOCUMENTOS ({})", docs.len())))
                    .children(docs.into_iter().map(|d| {
                        let did = d.id.clone();
                        let t = d.totals();
                        div()
                            .id(ElementId::Name(format!("dr-doc-{}", d.id).into()))
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_tertiary))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.active_drawer = None;
                                this.open_doc_editor(&did, cx);
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("{} {}", d.type_label(), if d.number.is_empty() { "(borrador)" } else { &d.number })))
                                    .child(div().text_xs().text_color(p.muted).child(d.issue_date.clone())),
                            )
                            .child(div().flex().items_center().gap(px(6.0)).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("${:.2}", t.total))).child(status_chip(&d.computed_status(), p)))
                    }))
                    .into_any_element();

                let footer = div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        hero_button_icon("dr-cu-pdf", IconName::FileText, "Estado PDF", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_pdf, cx))),
                    )
                    .child(
                        hero_button_icon("dr-cu-wa", IconName::PaperPlane, "WhatsApp USD/VES", BtnVariant::Primary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                    )
                    .into_any_element();

                drawer_right_shell(self.drawer_seq, "VENTAS · CLIENTE", c.name.clone(), close, body, Some(footer), p)
                    .into_any_element()
            }
            DrawerTarget::Lead(lid) => {
                let Some(l) = self.snapshot.leads.iter().find(|x| &x.id == lid) else {
                    return div().into_any_element();
                };
                let lid_conv = l.id.clone();
                let lid_del = l.id.clone();
                let lname = l.name.clone();
                let stages = [
                    ("new", "Nuevo"),
                    ("contacted", "Contactado"),
                    ("proposal", "Propuesta"),
                    ("won", "Ganado"),
                    ("lost", "Perdido"),
                ];
                let sources = ["Instagram", "WhatsApp", "Web", "Referido", "Directo"];

                let lid_onboard = l.id.clone();
                let l_email = l.email.clone();
                let l_phone = l.phone.clone();
                let body = div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(person_avatar(&l.name, p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(l.name.clone()))
                                            .child(div().text_xs().text_color(p.muted).child(format!(
                                                "Llegó {} por {} · ${:.0} {}",
                                                if l.created_on.is_empty() { "reciente" } else { l.created_on.as_str() },
                                                if l.source.is_empty() { "Directo" } else { l.source.as_str() },
                                                l.value,
                                                if l.currency.is_empty() { "USD" } else { l.currency.as_str() }
                                            ))),
                                    ),
                            )
                            .child(status_chip(&l.stage, p)),
                    )
                    // Barra de acción rápida Onboarding 1-clic (`Leads.jsx:507-529`)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                hero_button_icon(
                                    "dr-ld-onboard",
                                    IconName::Sparkles,
                                    "Onboarding 1-clic (Cliente + Propuesta)",
                                    if l.stage == "won" { BtnVariant::Primary } else { BtnVariant::Secondary },
                                    p,
                                )
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.onboard_lead_one_click(&lid_onboard, cx);
                                })),
                            ),
                    )
                    // Contacto rápido del lead con copia en 1 clic
                    .children((!l.email.is_empty() || !l.phone.is_empty() || !l.interest.is_empty()).then(|| {
                        div()
                            .rounded(px(16.0))
                            .bg(p.surface_secondary)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("CONTACTO E INTERÉS"))
                            .children((!l.interest.is_empty()).then(|| {
                                div().text_xs().text_color(p.fg).child(format!("Interés: {}", l.interest))
                            }))
                            .children((!l.email.is_empty()).then(|| {
                                let em = l_email.clone();
                                div()
                                    .id("dr-ld-cp-em")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .rounded(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.surface))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.copy_text_toast(em.clone(), "Correo del lead copiado", cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Envelope, 13.0, p.muted)).child(div().text_xs().child(l.email.clone())))
                                    .child(icon(IconName::Copy, 12.0, p.muted))
                            }))
                            .children((!l.phone.is_empty()).then(|| {
                                let ph = l_phone.clone();
                                div()
                                    .id("dr-ld-cp-ph")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .rounded(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.surface))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.copy_text_toast(ph.clone(), "Teléfono copiado", cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Smartphone, 13.0, p.muted)).child(div().text_xs().child(l.phone.clone())))
                                    .child(icon(IconName::Copy, 12.0, p.muted))
                            }))
                    }))
                    // Selector de etapa en 1 clic (`Leads.jsx:476-506`)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("ETAPA"))
                            .child(
                                div()
                                    .p(px(4.0))
                                    .rounded(px(18.0))
                                    .bg(p.surface_secondary)
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.0))
                                    .children(stages.into_iter().map(|(st, lbl)| {
                                        let on = l.stage == st;
                                        let lid_st = l.id.clone();
                                        let bg = if on {
                                            match st {
                                                "won" => p.success,
                                                "lost" => p.danger,
                                                _ => p.fg,
                                            }
                                        } else {
                                            gpui::hsla(0.0, 0.0, 0.0, 0.0)
                                        };
                                        let fg = if on {
                                            match st {
                                                "won" => p.success_fg,
                                                "lost" => p.danger_fg,
                                                _ => p.bg,
                                            }
                                        } else {
                                            p.muted
                                        };
                                        div()
                                            .id(ElementId::Name(format!("dr-st-{st}").into()))
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded_full()
                                            .bg(bg)
                                            .text_color(fg)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .cursor_pointer()
                                            .hover(move |s| if on { s } else { s.bg(p.surface).text_color(p.fg) })
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                this.move_lead_stage(&lid_st, st, cx);
                                            }))
                                            .child(lbl)
                                    })),
                            ),
                    )
                    // Tarjeta «Siguiente paso» (`Leads.jsx:531-586`)
                    .child(
                        div()
                            .rounded(px(18.0))
                            .bg(p.surface_secondary)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("SIGUIENTE PASO"))
                                    .children(l.next_at.as_ref().filter(|s| !s.is_empty()).map(|dt| soft_chip(dt.clone(), Tone::Warning, p))),
                            )
                            .child(div().text_xs().text_color(p.fg).child(if l.next_note.is_empty() { "Sin nota de seguimiento".into() } else { l.next_note.clone() }))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children([("Mañana", 1i64), ("En 3 días", 3), ("En 1 semana", 7)].into_iter().map(|(lbl, d)| {
                                        let lid_f = l.id.clone();
                                        hero_button(ElementId::Name(format!("dr-fl-{d}").into()), lbl, BtnVariant::Tertiary, p)
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                this.set_lead_followup(&lid_f, Some(d), None, cx);
                                            }))
                                    }))
                                    .child({
                                        let lid_f = l.id.clone();
                                        hero_button_icon("dr-fl-done", IconName::CircleCheck, "Hecho", BtnVariant::Soft(Tone::Success), p)
                                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                this.set_lead_followup(&lid_f, Some(3), Some("Volver a escribirle".into()), cx);
                                            }))
                                    }),
                            ),
                    )
                    // De dónde llegó (`Leads.jsx:606-624`)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("DE DÓNDE LLEGÓ"))
                            .child(div().flex().flex_wrap().gap(px(6.0)).children(sources.into_iter().map(|src| {
                                let on = l.source.eq_ignore_ascii_case(src);
                                let lid_src = l.id.clone();
                                div()
                                    .id(ElementId::Name(format!("dr-src-{src}").into()))
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(if on { p.accent } else { p.surface_secondary })
                                    .text_color(if on { p.accent_fg } else { p.muted })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .cursor_pointer()
                                    .hover(move |s| if on { s } else { s.bg(p.surface_tertiary).text_color(p.fg) })
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.set_lead_source(&lid_src, src, cx);
                                    }))
                                    .child(src)
                            }))),
                    )
                    .children((!l.notes.is_empty() || !l.interest.is_empty()).then(|| {
                        div()
                            .rounded(px(16.0))
                            .bg(p.surface_secondary)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("INTERÉS Y NOTAS"))
                            .child(div().text_xs().text_color(p.fg).child(if !l.interest.is_empty() { l.interest.clone() } else { l.notes.clone() }))
                    }))
                    .into_any_element();

                let footer = div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        hero_button_icon("dr-ld-del", IconName::TrashBin, "Eliminar", BtnVariant::DangerSoft, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.request_delete(
                                    ConfirmDelete {
                                        table: "crm_leads",
                                        ids: vec![lid_del.clone()],
                                        heading: format!("¿Eliminar a {lname}?"),
                                        message: "Se borra del embudo local y al sincronizar con Supabase.".into(),
                                        close_editor: false,
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        hero_button_icon("dr-ld-conv", IconName::PersonPlus, "Pasar a cliente", BtnVariant::Primary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_lead(&lid_conv, cx))),
                    )
                    .into_any_element();

                drawer_right_shell(self.drawer_seq, "VENTAS · LEAD", l.name.clone(), close, body, Some(footer), p)
                    .into_any_element()
            }
            DrawerTarget::CatalogDemo => {
                let body = div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(div().text_sm().child("Este es el Drawer lateral derecho nativo de HeroUI v3 (220 ms ease-out-fluid)."))
                    .child(div().text_xs().text_color(p.muted).child("Se usa en Ventas › Clientes y Ventas › Leads para inspeccionar fichas sin abandonar la tabla o el embudo."))
                    .child(hero_stepper_horizontal(&[("Lead", ""), ("Propuesta", ""), ("Cliente", "")], 1, p))
                    .into_any_element();
                let footer = hero_button("dr-demo-ok", "Entendido", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.close_drawer(cx)))
                    .into_any_element();
                drawer_right_shell(self.drawer_seq, "CATÁLOGO HEROUI V3", "Laura Díaz · Instagram", close, body, Some(footer), p)
                    .into_any_element()
            }
        }
    }

    fn render_island_popover(&self, pop: IslandPopover, p: Palette, cx: &mut Context<Self>) -> (f32, AnyElement) {
        let anim_id = ElementId::Name(format!("isl-pop-{}", self.popover_seq).into());
        match pop {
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
                            hero_button("pop-dnd-btn", if self.dnd_status.active { "Reanudar" } else { "Pausar 1 h" }, BtnVariant::Secondary, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    if this.dnd_status.active { this.resume_dnd(cx); } else { this.pause_dnd_1h(cx); }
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
                    dropdown_item("pop-open-dnd", Some(IconName::Sliders), "Configurar Modo Turno (F3)", None, None, false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::MiNegocio, cx))),
                );
                (210.0, popover_surface(anim_id, 352.0, col.into_any_element(), p).into_any_element())
            }
            IslandPopover::Create => {
                let zones = ["Ventas", "Trabajo", "Dinero", "Crecer"];
                let active_key = self.last_create_key.as_deref();
                let top_key = self.most_used_create_key();
                let mut col = div().w(px(252.0)).flex().flex_col().gap(px(2.0));
                for (gi, zone) in zones.into_iter().enumerate() {
                    if gi > 0 { col = col.child(div().my(px(3.0)).child(separator_h(p))); }
                    col = col.child(dropdown_section_header(zone, p));
                    for (ii, &(key, z, lbl, ico, modal)) in CREATE_ACTIONS.iter().enumerate() {
                        if z != zone { continue; }
                        let badge = if active_key == Some(key) {
                            Some("Botón".into())
                        } else if top_key.as_deref() == Some(key) {
                            Some("Frec.".into())
                        } else {
                            None
                        };
                        col = col.child(
                            dropdown_item(ElementId::Name(format!("cr-drop-{gi}-{ii}").into()), Some(ico), lbl, None, badge, false, p)
                                .on_click(cx.listener(move |this, _ev, w, cx| this.trigger_create_action(key, modal, w, cx))),
                        );
                    }
                }
                (70.0, popover_surface(anim_id, 264.0, col.into_any_element(), p).into_any_element())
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
                    .child(div().px(px(6.0)).flex().items_center().justify_between().child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Tema")).child(theme_grp))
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
                                    .child(div().text_xs().text_color(p.muted).child(self.session_email.clone().unwrap_or_else(|| "Modo local SQLite WAL".into()))),
                            ),
                    )
                    .child(separator_h(p))
                    .child(
                        dropdown_item("acc-open-settings", Some(IconName::Gear), "Mi negocio y ajustes", None, None, false, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::MiNegocio, cx))),
                    )
                    .child(
                        dropdown_item("acc-open-catalog", Some(IconName::Palette), "Catálogo de componentes", Some("HeroUI v3 · Desarrollador".into()), None, false, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.active_popover = None;
                                this.editing_doc_id = None;
                                this.show_ui_catalog = true;
                                cx.notify();
                            })),
                    );

                if self.session_email.is_some() {
                    col = col.child(
                        dropdown_item("acc-logout", Some(IconName::ArrowRightFromSquare), "Cerrar sesión", None, None, true, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.logout(cx))),
                    );
                } else {
                    col = col.child(
                        dropdown_item("acc-login", Some(IconName::CloudCheck), "Conectar Supabase", None, None, false, p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::Login, w, cx))),
                    );
                }
                (28.0, popover_surface(anim_id, 264.0, col.into_any_element(), p).into_any_element())
            }
        }
    }

    fn render_modal(&self, kind: ModalKind, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let modal_id = ElementId::Name(format!("modal-anim-{}", self.modal_seq).into());

        if kind == ModalKind::WidgetGallery {
            let card = div()
                .w(px(760.0))
                .rounded(px(28.0))
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .p(px(22.0))
                .shadow(p.overlay_shadow())
                .flex()
                .flex_col()
                .gap(px(14.0))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_lg().font_weight(FontWeight::BOLD).child("Añadir un widget"))
                                .child(div().text_xs().text_color(p.muted).child("Elige qué quieres ver en Inicio (15 widgets disponibles). Luego lo cambias de tamaño o lo arrastras.")),
                        )
                        .child(close_button("wg-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))),
                )
                .child(
                    div()
                        .id("wg-gallery-scroll")
                        .max_h(px(520.0))
                        .overflow_y_scroll()
                        .pr(px(4.0))
                        .child(
                            div()
                                .w_full()
                                .grid()
                                .grid_cols(2)
                                .gap(px(10.0))
                                .children(views::HOME_WIDGETS_CATALOG.iter().map(|w| {
                                    let used = self.home_layout.iter().any(|s| s.id == w.id);
                                    let wid = w.id;
                                    let def_sz = w.default_size;
                                    div()
                                        .id(ElementId::Name(format!("wg-add-{wid}").into()))
                                        .w_full()
                                        .h_full()
                                        .rounded(px(18.0))
                                        .bg(p.surface_secondary)
                                        .p(px(12.0))
                                        .opacity(if used { 0.85 } else { 1.0 })
                                        .cursor_pointer()
                                        .border_1()
                                        .border_color(if used { p.success.opacity(0.45) } else { gpui::hsla(0.0, 0.0, 0.0, 0.0) })
                                        .hover(move |s| s.bg(p.surface_tertiary))
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            this.toggle_home_widget_in_gallery(wid, def_sz, cx);
                                        }))
                                        .flex()
                                        .items_start()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex_none()
                                                .w(px(40.0))
                                                .h(px(40.0))
                                                .rounded(px(12.0))
                                                .bg(p.surface)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(icon(w.icon, 18.0, p.fg)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(w.title))
                                                        .children(used.then(|| soft_chip("Ya está", Tone::Success, p))),
                                                )
                                                .child(div().text_xs().text_color(p.muted).child(w.desc))
                                                .child(
                                                    div()
                                                        .mt(px(2.0))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .children(w.sizes.iter().map(|sz| {
                                                            div()
                                                                .px(px(6.0))
                                                                .py(px(1.0))
                                                                .rounded(px(6.0))
                                                                .bg(p.surface)
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.muted)
                                                                .child(sz.to_uppercase())
                                                        })),
                                                ),
                                        )
                                        .children((!used).then(|| icon(IconName::Plus, 15.0, p.muted)))
                                })),
                        ),
                )
                .child(separator_h(p))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!(
                                    "{} de {} widgets en Inicio · toca para añadir o quitar",
                                    self.home_layout.len(),
                                    views::HOME_WIDGETS_CATALOG.len()
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    hero_button_icon("wg-reset", IconName::ArrowRotateLeft, "Restablecer", BtnVariant::Ghost, p)
                                        .on_click(cx.listener(|this, _ev, _w, cx| this.reset_home_layout(cx))),
                                )
                                .child(
                                    hero_button_icon("wg-done", IconName::Check, "Listo", BtnVariant::Primary, p)
                                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))),
                                ),
                        ),
                );

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
                .flex()
                .items_center()
                .justify_center()
                .child(animate_modal_enter(modal_id, card));
        }

        if kind == ModalKind::ProposalTemplates {
            let templates: [(&'static str, &'static str, IconName, Vec<(&'static str, f64)>, &'static str); 5] = [
                (
                    "Sitio Web & Landing",
                    "Diseño UX/UI, desarrollo moderno, SEO técnico y despliegue.",
                    IconName::Globe,
                    vec![
                        ("Arquitectura y diseño UX/UI", 450.0),
                        ("Desarrollo frontend responsivo y animaciones", 650.0),
                        ("Optimización SEO, velocidad y publicación", 200.0),
                    ],
                    "Entrega estimada en 3 semanas. 50 % al iniciar y 50 % al publicar.",
                ),
                (
                    "Branding e Identidad",
                    "Sistema visual completo, logotipo, paleta, tipografía y manual.",
                    IconName::Palette,
                    vec![
                        ("Estrategia de marca y moodboard", 300.0),
                        ("Diseño de identidad visual y logotipo", 550.0),
                        ("Manual de marca y kit de redes sociales", 250.0),
                    ],
                    "Incluye 2 rondas de ajustes y entregables editables vectoriales.",
                ),
                (
                    "Marketing & Contenido",
                    "Calendario editorial, piezas gráficas/video y pauta mensual.",
                    IconName::Megaphone,
                    vec![
                        ("Estrategia mensual y calendario de contenido", 250.0),
                        ("Producción de 12 piezas creativas", 420.0),
                        ("Gestión de pauta y reporte de métricas", 180.0),
                    ],
                    "Renovación mensual flexible sin permanencia forzosa.",
                ),
                (
                    "Retainer de Estudio",
                    "Bolsa mensual de horas dedicadas para diseño, web y soporte.",
                    IconName::Sparkles,
                    vec![
                        ("Bolsa mensual dedicada (20 h)", 900.0),
                        ("Soporte prioritario y mejoras continuas", 200.0),
                    ],
                    "Horas reportadas semanalmente desde el portal de clientes.",
                ),
                (
                    "Propuesta en blanco",
                    "Empieza desde cero directamente en la hoja del editor.",
                    IconName::FileText,
                    vec![("Servicio profesional", 0.0)],
                    "",
                ),
            ];

            let card = div()
                .w(px(660.0))
                .rounded(px(28.0))
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .p(px(22.0))
                .shadow(p.overlay_shadow())
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("NUEVA PROPUESTA"))
                                .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child("Elige una plantilla para empezar"))
                                .child(div().text_xs().text_color(p.muted).child("Se abrirá directamente en la hoja visual editable (DocEditor).")),
                        )
                        .child(close_button("pt-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(px(10.0))
                        .children(templates.into_iter().enumerate().map(|(i, (title, desc, ico, items, notes))| {
                            let sum: f64 = items.iter().map(|x| x.1).sum();
                            div()
                                .id(ElementId::Name(format!("pt-tpl-{i}").into()))
                                .rounded(px(18.0))
                                .bg(p.surface_secondary)
                                .border_1()
                                .border_color(p.border)
                                .p(px(14.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_tertiary).border_color(p.accent))
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.create_proposal_from_template(title, items.clone(), notes, cx);
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .w(px(34.0))
                                                .h(px(34.0))
                                                .rounded(px(12.0))
                                                .bg(p.tone_soft_bg(Tone::Accent))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(icon(ico, 17.0, p.accent_soft_fg)),
                                        )
                                        .children((sum > 0.0).then(|| soft_chip(format!("Base ${sum:.0}"), Tone::Default, p))),
                                )
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title))
                                .child(div().text_xs().text_color(p.muted).child(desc))
                        })),
                );

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
                .flex()
                .items_center()
                .justify_center()
                .child(animate_modal_enter(modal_id, card));
        }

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
                .border_color(p.fg.opacity(if p.dark { 0.16 } else { 0.11 }))
                .p(px(20.0))
                .shadow(p.overlay_shadow())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().flex().items_center().gap(px(8.0)).child(icon(IconName::Magnifier, 16.0, p.muted)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Buscar en Negocio")))
                        .child(div().flex().items_center().gap(px(6.0)).child(kbd("ESC", p)).child(close_button("pal-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))))),
                )
                .child(Input::new(&self.in_1))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(all_sections.into_iter().take(18).map(|sec| {
                            hero_button_icon(ElementId::Name(format!("pal-{}", sec.label()).into()), sec.icon(), format!("{} · {}", sec.area().label(), sec.label()), BtnVariant::Tertiary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.go_section(sec, cx)))
                        })),
                );

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
                .flex()
                .items_start()
                .justify_center()
                .pt(px(88.0))
                .child(animate_modal_enter(modal_id, card));
        }

        let (heading, subtitle, fields): (&str, &str, Vec<(&str, &Entity<InputState>)>) = match kind {
            ModalKind::Login => ("Entrar a Schwarck Supabase", "Usa tu correo y contraseña de administrador.", vec![("Correo electrónico", &self.in_1), ("Contraseña", &self.in_pass)]),
            ModalKind::NewCustomer => ("Nuevo cliente", "Se guarda al instante en SQLite WAL + outbox.", vec![("Nombre completo *", &self.in_1), ("Empresa", &self.in_2), ("Correo electrónico", &self.in_3), ("Teléfono (WhatsApp)", &self.in_4)]),
            ModalKind::EditCustomer => ("Editar cliente", "Actualiza los datos del cliente (documentos previos conservan su copia).", vec![("Nombre completo *", &self.in_1), ("Empresa", &self.in_2), ("Correo electrónico", &self.in_3), ("Teléfono (WhatsApp)", &self.in_4)]),
            ModalKind::NewLead => ("Nuevo lead", "Entra al embudo comercial en Ventas › Leads.", vec![("Nombre *", &self.in_1), ("Empresa o interés", &self.in_2), ("Valor estimado (USD)", &self.in_3), ("Fuente (Instagram, WhatsApp, Web, Referido)", &self.in_4)]),
            ModalKind::NewCatalogItem => ("Nuevo servicio del Catálogo", "Reutilizable en 1 clic desde el DocEditor.", vec![("Nombre del servicio *", &self.in_1), ("Descripción breve", &self.in_2), ("Precio unitario", &self.in_3), ("Moneda (USD / VES)", &self.in_4)]),
            ModalKind::EditCatalogItem => ("Editar servicio", "Los cambios aplican a documentos futuros.", vec![("Nombre del servicio *", &self.in_1), ("Descripción breve", &self.in_2), ("Precio unitario", &self.in_3), ("Moneda (USD / VES)", &self.in_4)]),
            ModalKind::NewPayTemplate => ("Nueva forma de cobro", "Zelle, Pago Móvil, Binance Pay o transferencia.", vec![("Nombre *", &self.in_1), ("Método", &self.in_2), ("Datos / cuenta / titular", &self.in_3)]),
            ModalKind::NewProject => ("Nuevo proyecto", "Presupuesto y tarifa por hora para billWork.", vec![("Nombre del proyecto *", &self.in_1), ("Presupuesto (USD)", &self.in_2), ("Tarifa por hora (USD)", &self.in_3), ("Fecha de entrega (YYYY-MM-DD)", &self.in_4)]),
            ModalKind::NewTask => ("Nueva tarea", "Aparece en el tablero Kanban de Trabajo › Tareas.", vec![("Título de la tarea *", &self.in_1), ("Fecha de entrega (YYYY-MM-DD)", &self.in_2), ("Prioridad (normal / high)", &self.in_3)]),
            ModalKind::NewDoc(t) => (
                match t { "quote" => "Nueva cotización", "proposal" => "Nueva propuesta", _ => "Nueva factura" },
                "Se abrirá directamente en el Editor visual tipo Hoja (DocEditor).",
                vec![("Concepto principal *", &self.in_1), ("Monto (USD)", &self.in_2), ("IVA % (0 si exento)", &self.in_3), ("Notas / condiciones", &self.in_4)],
            ),
            ModalKind::AddDocLine => ("Añadir línea al documento", "Recalcula Subtotal, IVA, Total y Saldo al instante.", vec![("Descripción *", &self.in_1), ("Cantidad", &self.in_2), ("Precio unitario (USD)", &self.in_3)]),
            ModalKind::NewExpense => ("Nuevo gasto", "Se reflejará en la tendencia mensual y gráfico circular.", vec![("Concepto *", &self.in_1), ("Categoría", &self.in_2), ("Proveedor", &self.in_3), ("Monto (USD)", &self.in_4)]),
            ModalKind::NewCampaign => ("Nueva campaña", "Crecer › Marketing.", vec![("Nombre de la campaña *", &self.in_1), ("Canal", &self.in_2), ("Presupuesto (USD)", &self.in_3)]),
            ModalKind::NewPage => ("Nueva página", "Brief, SOP o nota del estudio.", vec![("Título *", &self.in_1), ("Resumen / contenido", &self.in_2)]),
            ModalKind::NewChat => ("Nuevo mensaje (Chat v3)", "Indexado automáticamente en SQLite FTS5.", vec![("Autor", &self.in_1), ("Mensaje *", &self.in_2)]),
            ModalKind::SetBcvRate => ("Tasa BCV de referencia", "Conversión USD/VES para Estados PDF y WhatsApp.", vec![("Bolívares por 1 USD (ej. 52.40)", &self.in_1)]),
            ModalKind::CommandPalette | ModalKind::WidgetGallery | ModalKind::ProposalTemplates => unreachable!(),
        };

        let card = div()
            .w(px(470.0))
            .rounded(px(28.0))
            .bg(p.overlay)
            .border_1()
            .border_color(p.fg.opacity(if p.dark { 0.16 } else { 0.11 }))
            .p(px(24.0))
            .shadow(p.overlay_shadow())
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                div().flex().flex_col().gap(px(5.0)).child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(label)).child(Input::new(state))
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .mt(px(6.0))
                    .child(hero_button("m-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))))
                    .child(
                        hero_button_icon("m-submit", IconName::FloppyDisk, if kind == ModalKind::Login { "Entrar y sincronizar" } else { "Guardar" }, BtnVariant::Primary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.submit_modal(cx))),
                    ),
            );

        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(p.backdrop)
            .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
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
        let (create_label, create_kind) = self.resolve_primary_create();
        let alerts_count = self.notifications.len();
        let timer_active = self.timer_is_active();
        let timer_running = self.timer_started_at.is_some();

        let editing_doc = self
            .editing_doc_id
            .as_ref()
            .and_then(|id| self.snapshot.docs.iter().find(|d| &d.id == id))
            .cloned();
        let is_doc_editor = editing_doc.is_some();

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
                    tab_item(ElementId::Name(format!("zone-{}", area.label()).into()), Some(area.icon()), area.label(), i == active_area_idx, TabsVariant::Track, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.go_area(area, cx)))
                        .into_any_element()
                })
                .collect(),
            p,
        );

        let timer_el: AnyElement = if timer_active {
            button_group(
                vec![
                    div()
                        .id("isl-tm-open")
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded_tl(px(16.0))
                        .rounded_bl(px(16.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_hover).rounded_tl(px(16.0)).rounded_bl(px(16.0)))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx)))
                        .child(if timer_running {
                            animate_live_dot("isl-t-dot", div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.success)).into_any_element()
                        } else {
                            div().w(px(7.0)).h(px(7.0)).rounded_full().bg(p.warning).into_any_element()
                        })
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if timer_running { p.fg } else { p.muted }).child(self.timer_clock_text()))
                        .into_any_element(),
                    button_group_separator(false, p).into_any_element(),
                    div()
                        .id("isl-tm-pause")
                        .h(px(32.0))
                        .px(px(8.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _ev, _w, cx| this.pause_or_resume_timer(cx)))
                        .child(icon(if timer_running { IconName::Pause } else { IconName::Play }, 13.0, p.fg))
                        .into_any_element(),
                    button_group_separator(false, p).into_any_element(),
                    group_segment_right("isl-tm-stop", Some(IconName::Square), None, BtnVariant::Tertiary, BtnSize::Sm, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.stop_and_save_timer(cx)))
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

        let create_split = split_button_shell(
            group_segment_left("isl-create-main", Some(IconName::Plus), Some(create_label.into()), BtnVariant::Primary, BtnSize::Sm, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, w, cx| this.open_modal(create_kind, w, cx)))
                .into_any_element(),
            group_segment_right("isl-create-more", Some(IconName::ChevronDown), None, BtnVariant::Primary, BtnSize::Sm, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Create, cx)))
                .into_any_element(),
            true,
            BtnVariant::Primary,
            p,
        );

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
                if this.session_email.is_some() { this.trigger_sync(cx); } else { this.open_modal(ModalKind::Login, w, cx); }
            }))
            .child(if self.syncing {
                spinner_icon(15.0, p.accent).into_any_element()
            } else {
                icon(IconName::CloudCheck, 16.0, if self.session_email.is_some() { p.success } else { p.muted }).into_any_element()
            });

        let incoming_body = if self.show_ui_catalog {
            catalog_view::render_ui_catalog(self, p, cx).into_any_element()
        } else if let Some(ref doc) = editing_doc {
            doc_editor::render_doc_editor(self, doc, p, cx).into_any_element()
        } else {
            self.render_section_body(active_sec, p, cx)
        };

        let in_anim_id = ElementId::Name(format!("scr-in-{}-{}-{}", self.nav_seq, self.show_ui_catalog, is_doc_editor).into());
        let mut stage = div()
            .relative()
            .w_full()
            .child(animate_screen_fade_in(in_anim_id, div().w_full().child(incoming_body)));

        if let Some(prev) = self.prev_section
            && !self.show_ui_catalog
            && !is_doc_editor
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

        // Contenido desplazable a pantalla completa (`top: 0`, con `pt: 78px`) para que el contenido
        // pase realmente POR DETRÁS de la isla flotante translúcida `sw-glass` (`App.jsx:478, 730`).
        let mut root = div()
            .key_context("SchwarckApp")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_drag_move(cx.listener(Self::on_widget_resize_move))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
                this.close_floating_menus(cx);
            }))
            .relative()
            .size_full()
            .bg(p.bg)
            .text_color(p.fg)
            .child(
                div()
                    .id("main-scroll")
                    .track_scroll(&self.main_scroll)
                    .size_full()
                    .overflow_scroll()
                    .child(
                        div()
                            .w_full()
                            .min_h_full()
                            .on_scroll(cx.listener(Self::on_main_scroll))
                            .px(px(28.0))
                            .pb(px(96.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(1640.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(18.0))
                                    .pt(px(80.0))
                                    .children((!self.show_ui_catalog && !is_doc_editor && area_sections.len() > 1).then(|| {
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
                                                    tab_item(ElementId::Name(format!("tab-{}", sec.label()).into()), Some(sec.icon()), sec.label(), i == active_sec_idx, TabsVariant::Track, p)
                                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.go_section(sec, cx)))
                                                        .into_any_element()
                                                })
                                                .collect(),
                                            p,
                                        )
                                    }))
                                    .child(stage),
                            ),
                    ),
            )
            // Isla flotante superior superpuesta en absoluto (`sw-glass` translúcida sobre el contenido,
            // capa diferida prioridad 26 para estar siempre por encima de menús de widgets y debajo de popovers de isla)
            .child(
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .px(px(24.0))
                        .pt(px(12.0))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(1640.0))
                                .rounded_full()
                                .bg(p.glass)
                                .border_1()
                                .border_color(p.border)
                                .p(px(6.0))
                                .shadow(p.overlay_shadow())
                                .block_mouse_except_scroll()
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
                                        .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Resumen, cx)))
                                        .child("S"),
                                )
                                .child(zone_tabs)
                                .child(div().flex_1())
                                .child(
                                    icon_pill("isl-search", IconName::Magnifier, None, false, p)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::CommandPalette, w, cx))),
                                )
                                .child(badge_anchor(
                                    icon_pill("isl-alerts", if self.dnd_status.active { IconName::BellSlash } else { IconName::Bell }, None, self.active_popover == Some(IslandPopover::Alerts), p)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                    icon_pill("isl-account", IconName::Display, None, self.active_popover == Some(IslandPopover::Account), p)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Account, cx))),
                                ),
                        ),
                )
                .with_priority(26),
            );

        // Fase P1 + Inicio: ActionBar flotante inferior centrada cuando hay ítems seleccionados
        // (desde DataGrid, ComboBox multiselección o widgets interactivos de Inicio)
        if !self.selected_ids.is_empty() && active_sec == Section::Resumen && !self.show_ui_catalog && !is_doc_editor {
            let count = self.selected_ids.len();
            let ids_vec: Vec<String> = self.selected_ids.iter().cloned().collect();
            let mut bulk_actions: Vec<AnyElement> = Vec::new();
            match self.home_bulk_kind {
                Some(HomeBulkKind::Receivable) => {
                    let due_sum: f64 = self
                        .snapshot
                        .docs
                        .iter()
                        .filter(|d| self.selected_ids.contains(&d.id))
                        .map(|d| d.totals().due)
                        .sum();
                    let ids_pay = ids_vec.clone();
                    let ids_wa = ids_vec.clone();
                    let ids_void = ids_vec.clone();
                    bulk_actions.push(
                        hero_button_icon(
                            "hab-pay",
                            IconName::CircleDollar,
                            format!("Cobrar (${due_sum:.2})"),
                            BtnVariant::Primary,
                            p,
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_collect_invoices(ids_pay.clone(), cx)))
                        .into_any_element(),
                    );
                    bulk_actions.push(
                        hero_button_icon("hab-wa", IconName::Comment, "WhatsApp", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_copy_whatsapp_reminders(ids_wa.clone(), cx)))
                            .into_any_element(),
                    );
                    if ids_vec.len() == 1 {
                        let first_id = ids_vec[0].clone();
                        bulk_actions.push(
                            hero_button_icon("hab-open", IconName::ArrowUpRightFromSquare, "Abrir", BtnVariant::Ghost, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.selected_ids.clear();
                                    this.home_bulk_kind = None;
                                    this.open_doc_editor(&first_id, cx);
                                }))
                                .into_any_element(),
                        );
                    }
                    bulk_actions.push(
                        hero_button_icon("hab-void", IconName::Ban, "Anular", BtnVariant::DangerSoft, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.home_bulk_kind = None;
                                this.bulk_void_docs(ids_void.clone(), cx);
                            }))
                            .into_any_element(),
                    );
                }
                Some(HomeBulkKind::Tasks) => {
                    let ids_done = ids_vec.clone();
                    let ids_doing = ids_vec.clone();
                    let ids_today = ids_vec.clone();
                    let ids_del = ids_vec.clone();
                    bulk_actions.push(
                        hero_button_icon("htab-done", IconName::CircleCheck, "Marcar hechas", BtnVariant::Primary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_status(ids_done.clone(), "done", cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        hero_button_icon("htab-doing", IconName::Play, "En curso", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_status(ids_doing.clone(), "doing", cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        hero_button_icon("htab-today", IconName::Calendar, "Para hoy", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_due_today(ids_today.clone(), cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        hero_button_icon("htab-del", IconName::TrashBin, "Eliminar", BtnVariant::DangerSoft, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.request_delete(
                                    ConfirmDelete {
                                        table: "crm_tasks",
                                        ids: ids_del.clone(),
                                        heading: format!("¿Eliminar {count} tareas seleccionadas?"),
                                        message: "Se quitarán de Mis tareas, del tablero Kanban y de Supabase.".into(),
                                        close_editor: false,
                                    },
                                    cx,
                                );
                            }))
                            .into_any_element(),
                    );
                }
                None => {}
            }
            if !bulk_actions.is_empty() {
                root = root.child(
                    deferred(
                        div()
                            .absolute()
                            .bottom(px(24.0))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(floating_action_bar(
                                self.action_bar_seq,
                                count,
                                bulk_actions,
                                close_button("hab-clear", p)
                                    .on_click(cx.listener(|this, _ev, _w, cx| {
                                        this.selected_ids.clear();
                                        this.home_bulk_kind = None;
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                p,
                            )),
                    )
                    .with_priority(35),
                );
            }
        } else if !self.selected_ids.is_empty()
            && let Some(tbl) = active_sec.bulk_table()
        {
            // Alcance estricto: filtramos solo IDs que realmente pertenecen a la tabla/pantalla activa
            let ids_vec: Vec<String> = self
                .selected_ids
                .iter()
                .filter(|id| match active_sec {
                    Section::Leads => self.snapshot.leads.iter().any(|l| &l.id == *id),
                    Section::Clientes => self.snapshot.customers.iter().any(|c| &c.id == *id),
                    Section::Propuestas => self.snapshot.docs.iter().any(|d| &d.id == *id && d.doc_type == "proposal"),
                    Section::Cotizaciones => self.snapshot.docs.iter().any(|d| &d.id == *id && d.doc_type == "quote"),
                    Section::Facturas => self.snapshot.docs.iter().any(|d| &d.id == *id && d.doc_type == "invoice"),
                    Section::Gastos => self.snapshot.expenses.iter().any(|e| &e.id == *id),
                    _ => false,
                })
                .cloned()
                .collect();
            let count = ids_vec.len();
            if count > 0 {
            let mut bulk_actions: Vec<AnyElement> = Vec::new();
            if tbl == "crm_leads" {
                let ids_prop = ids_vec.clone();
                let ids_won = ids_vec.clone();
                let ids_today = ids_vec.clone();
                bulk_actions.push(
                    hero_button_icon("ab-ld-prop", IconName::PaperPlane, "A Propuesta", BtnVariant::Primary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_stage(ids_prop.clone(), "proposal", cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    hero_button_icon("ab-ld-won", IconName::CircleCheck, "Ganado", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_stage(ids_won.clone(), "won", cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    hero_button_icon("ab-ld-today", IconName::Calendar, "Para hoy", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_followup_today(ids_today.clone(), cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    hero_button_icon("ab-ld-csv", IconName::ArrowDownToLine, "CSV", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_selected_csv(tbl, cx)))
                        .into_any_element(),
                );
            }
            if tbl == "crm_customers" {
                let mails: Vec<String> = self.snapshot.customers.iter().filter(|c| self.selected_ids.contains(&c.id) && !c.email.is_empty()).map(|c| c.email.clone()).collect();
                bulk_actions.push(
                    hero_button_icon("ab-csv", IconName::ArrowDownToLine, "Exportar CSV", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_selected_csv(tbl, cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    hero_button_icon("ab-mails", IconName::Envelope, "Copiar correos", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if mails.is_empty() {
                                this.push_toast("Ninguno tiene correo registrado", Tone::Warning, cx);
                            } else {
                                this.copy_text_toast(mails.join(", "), format!("{} correos copiados", mails.len()), cx);
                            }
                        }))
                        .into_any_element(),
                );
            }
            if tbl == "crm_docs" {
                let nums: Vec<String> = self.snapshot.docs.iter().filter(|d| self.selected_ids.contains(&d.id) && !d.number.is_empty()).map(|d| d.number.clone()).collect();
                let ids_void = ids_vec.clone();
                bulk_actions.push(
                    hero_button_icon("ab-dcsv", IconName::ArrowDownToLine, "CSV", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_selected_csv(tbl, cx)))
                        .into_any_element(),
                );
                if !nums.is_empty() {
                    bulk_actions.push(
                        hero_button_icon("ab-nums", IconName::Copy, "Números", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.copy_text_toast(nums.join(", "), format!("{} números copiados", nums.len()), cx);
                            }))
                            .into_any_element(),
                    );
                }
                if ids_vec.len() == 1 {
                    let first_id = ids_vec[0].clone();
                    bulk_actions.push(
                        hero_button_icon("ab-dup", IconName::Copy, "Duplicar", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.selected_ids.clear();
                                this.duplicate_doc(&first_id, cx);
                            }))
                            .into_any_element(),
                    );
                }
                bulk_actions.push(
                    hero_button_icon("ab-void", IconName::Ban, "Anular", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_void_docs(ids_void.clone(), cx)))
                        .into_any_element(),
                );
            }
            bulk_actions.push(
                hero_button_icon("ab-del", IconName::TrashBin, "Eliminar", BtnVariant::DangerSoft, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.request_delete(
                            ConfirmDelete {
                                table: tbl,
                                ids: ids_vec.clone(),
                                heading: format!("¿Eliminar {count} elementos seleccionados?"),
                                message: "Esta acción eliminará los registros de SQLite local y enviará la baja a Supabase.".into(),
                                close_editor: false,
                            },
                            cx,
                        );
                    }))
                    .into_any_element(),
            );

            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .bottom(px(24.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(floating_action_bar(
                            self.action_bar_seq,
                            count,
                            bulk_actions,
                            close_button("ab-clear", p)
                                .on_click(cx.listener(|this, _ev, _w, cx| {
                                    this.selected_ids.clear();
                                    cx.notify();
                                }))
                                .into_any_element(),
                            p,
                        )),
                )
                .with_priority(35),
            );
            }
        }

        if let Some(pop) = self.active_popover {
            let (right_px, content) = self.render_island_popover(pop, p, cx);
            // Capa de cierre por debajo de la isla superior (`top: 64px`): así pulsar de nuevo
            // el botón de la isla actúa siempre como un toggle real (abre / cierra sin reabrirse).
            root = root
                .child(
                    deferred(
                        div()
                            .id("popover-dismiss-layer")
                            .absolute()
                            .top(px(64.0))
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
                                this.active_popover = None;
                                cx.notify();
                            })),
                    )
                    .with_priority(28),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(66.0))
                        .right(px(right_px))
                        .child(content),
                );
        }

        // Fase P3: Drawer lateral derecho (prioridad 40 sobre popovers e isla)
        if let Some(ref dr) = self.active_drawer {
            root = root.child(deferred(self.render_drawer(dr, p, cx)).with_priority(40));
        }

        if let Some(modal) = self.active_modal {
            root = root.child(deferred(self.render_modal(modal, p, cx)).with_priority(45));
        }

        // Fase P3: AlertDialog destructivo (prioridad 50 sobre modales y drawers)
        if let Some(ref req) = self.confirm_delete {
            root = root.child(
                deferred(alert_dialog_shell(
                    self.alert_seq,
                    req.heading.clone(),
                    req.message.clone(),
                    hero_button("ad-cancel", "Cancelar", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.confirm_delete = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                    hero_button_icon("ad-confirm", IconName::TrashBin, "Eliminar", BtnVariant::Danger, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.confirm_delete_now(cx)))
                        .into_any_element(),
                    close_button("ad-x", p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.confirm_delete = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                    p,
                ))
                .with_priority(50),
            );
        }

        if let Some((seq, ref msg, tone)) = self.toast {
            root = root.child(
                deferred(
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
                )
                .with_priority(55),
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
        let bounds = Bounds::centered(None, size(px(1400.0), px(880.0)), cx);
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
