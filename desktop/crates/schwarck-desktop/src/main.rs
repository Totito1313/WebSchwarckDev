#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `schwarck-desktop` — Paridad HeroUI v3 + Pro de `/admin/negocio/` en Rust + GPUI (0 % Chromium).
//! - Isla flotante con 6 zonas deslizantes (`Segment` 120 FPS), `AlertsPopover`, `TimerPill`,
//!   `CreateButton` multifunción (`SplitButton` + `Dropdown`) y `Account` Popover (`ThemeSwitch` + Catálogo UI).
//! - Fase P1: Gráficos vectoriales interactivos (globos + foco en anillo), `DataGrid` Pro y `ActionBar` flotante.
//! - Fase P2: Tablero `Inicio` personalizable (`Personalizar` + Galería de 10 widgets en SQLite) y `DocEditor` tipo hoja.
//! - Fase P3: `Select`, `DatePicker`/`Calendar`, `Drawer` lateral derecho (fichas Clientes/Leads) y `AlertDialog` destructivo.

mod archivos_view;
mod biblioteca_view;
mod board;
mod catalog_view;
mod customer_modal;
mod customers;
mod copia_view;
mod conexiones_view;
mod create_view;
mod dinero_view;
mod files;
mod formas_view;
mod doc_editor;
mod doc_panels;
mod doc_sheet;
mod documents;
mod forms;
mod hours;
mod lead_dialogs;
mod markdown;
mod marks;
mod marketing_campaigns;
mod marketing_hub;
mod marketing_pages;
mod marketing_view;
mod negocio_view;
mod pages_view;
mod portal_cliente;
mod portal_view;
mod spaces_view;
mod sync_auto;
mod projects;
mod richtext;
mod servicios_view;
mod shared;
mod widget_grid;
mod task_modal;
mod task_page;
#[cfg(test)]
mod shots;
mod tasks;
mod timer_pop;
mod views;

use gpui::{
    AnyElement, App, AppContext, Bounds, ClipboardItem, Context, ElementId, Entity,
    EntityId, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, ScrollDelta, ScrollEvent, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions, deferred, div, point,
    px, size,
};
use gpui::prelude::FluentBuilder;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::{Root, Theme as ComponentTheme, ThemeMode as ComponentThemeMode};
use schwarck_core::chat::ChatMessage;
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::finance::DocTax;
use schwarck_core::markup::VisualAnnotation;
use schwarck_core::models::{
    CatalogItem, Customer, DashboardSnapshot, DocLineItem, DocRecord,
    HomeWidgetSlot, Lead, Page, TimeEntry, build_whatsapp_reminder,
    today_iso,
};
use schwarck_core::notifications::{
    DndPrefs, DndStatus, StudioNotification, build_unified_notifications, evaluate_dnd,
    pause_until_hours,
};
use schwarck_core::spaces::{self, Space, SpaceFilter};
use schwarck_core::work::TimerStop;
use schwarck_core::{DEFAULT_SUPABASE_KEY, default_db_path};
use schwarck_ui::{Pressable, Radius, Space as Gap, Tip, UiTokenExt, ScrollAxis, scroll_shadow, 
    AppTheme, BtnSize, BtnVariant, ChartHoverRegistry, ControlSize, MenuState, SplitButton, Toast, muted_text, action_bar_button, action_bar_clear, hero_button_md, ChipVariant, IconName, Palette, SortDir, TabsRegistry,
    TabsVariant, Tone, WidgetBoundsRegistry, alert_dialog_shell, animate_live_dot,
    animate_modal_enter, animate_screen_fade_in, animate_screen_fade_out, badge_anchor,
    button_group, button_group_separator, close_button, drawer_right_shell, dropdown_item, dropdown_item_lead,
    dropdown_section_header, floating_action_bar, group_segment_right,
    hero_button, hero_button_icon, hero_stepper_horizontal, icon, icon_button, icon_pill, icon_pill_lead,
    popover_surface, separator_h, sliding_tabs, spinner_icon,
    tab_item, toggle_button_group,
    toggle_group_item, CURRENCY_CODES, SwitchIcons, SwitchSize, calendar_month_days,
    currency_segment_content, form_grid, format_date_es, hero_calendar, hero_calendar_cell,
    hero_calendar_nav, hero_date_popover, hero_date_trigger, hero_description, hero_field_frame,
    hero_field_group, hero_label, hero_chip, hero_list_item_sel, hero_radio, hero_listbox_item, hero_search_field, hero_select_popover, hero_select_trigger,
    hero_text_field, hero_toggle_segment, search_clear_button, step_month, switch_field,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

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
            Area::Negocio => &[Section::MiNegocio, Section::Espacios, Section::FormasCobro, Section::Biblioteca, Section::Archivos, Section::Copia],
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
    Espacios,
    FormasCobro,
    Biblioteca,
    Archivos,
    Copia,
}

/// La última sincronización: cuándo fue (ms), qué dijo y si salió bien (`"1"`).
pub const SYNC_LAST_META: &str = "ui:sync_last";
pub const SYNC_RESULT_META: &str = "ui:sync_result";
pub const SYNC_OK_META: &str = "ui:sync_ok";

/// La sección abierta al cerrar, para volver a ella en el próximo arranque.
const LAST_SECTION_META: &str = "ui:ultima_seccion";

/// Tamaño de la ventana al salir: «ancho x alto», y «max» si estaba maximizada. La posición no se
/// guarda: se vuelve a centrar, así nunca abre fuera de una pantalla que ya no está.
const WINDOW_META: &str = "ui:ventana";

fn encode_window(wb: WindowBounds) -> String {
    let (b, max) = match wb {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
    };
    let (w, h) = (f32::from(b.size.width).round(), f32::from(b.size.height).round());
    if max { format!("{w}x{h} max") } else { format!("{w}x{h}") }
}

/// Lo contrario de `encode_window`; un valor raro o diminuto se descarta y se usa 1400 x 880.
fn decode_window(s: &str) -> Option<(f32, f32, bool)> {
    let mut parts = s.split_whitespace();
    let (w, h) = parts.next()?.split_once('x')?;
    let (w, h): (f32, f32) = (w.parse().ok()?, h.parse().ok()?);
    let max = parts.next() == Some("max");
    (w >= 800.0 && h >= 560.0 && w <= 8000.0 && h <= 8000.0).then_some((w, h, max))
}

fn last_section(db: &LocalDb) -> Option<Section> {
    let label = db.get_meta(LAST_SECTION_META).ok().flatten()?;
    Area::ALL.iter().flat_map(|a| a.sections().iter().copied()).find(|s| s.label() == label)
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
            Section::Espacios => "Espacios",
            Section::FormasCobro => "Formas de cobro",
            Section::Biblioteca => "Biblioteca",
            Section::Archivos => "Archivos",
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
            Section::Espacios => IconName::Folder,
            Section::FormasCobro => IconName::CreditCard,
            Section::Biblioteca => IconName::BookOpen,
            Section::Archivos => IconName::Folder,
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
            Section::MiNegocio | Section::Espacios | Section::FormasCobro | Section::Biblioteca | Section::Archivos | Section::Copia => Area::Negocio,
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
            Section::Horas => ("Registrar horas", ModalKind::HoursEntry),
            // `SECTION_PRIMARY` de `App.jsx`: en Cobros, el botón es «Nuevo gasto».
            Section::Gastos | Section::Cobros => ("Nuevo gasto", ModalKind::NewExpense),
            // Zona Crecer: «Nueva publicación» (`CREATE.crecer`).
            Section::Marketing | Section::Portal => ("Nueva publicación", ModalKind::NewPost),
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
    ("hours", "Trabajo", "Registrar horas", IconName::Clock, ModalKind::HoursEntry),
    ("page", "Trabajo", "Nueva página", IconName::SquareArticle, ModalKind::NewPage),
    ("expense", "Dinero", "Nuevo gasto", IconName::Wallet, ModalKind::NewExpense),
    ("post", "Crecer", "Nueva publicación", IconName::Megaphone, ModalKind::NewPost),
];

/// `gpui-component` toma del tema el marcador, el cursor y la selección de sus campos: se
/// alinean con `--field-placeholder`, `--foreground` y `--accent` cada vez que cambia el tema.
/// `placeholder` del `SearchField` de cada pantalla de Ventas (`searchPlaceholder` de su `DataGrid`,
/// `Leads.jsx:937` y `Catalogo.jsx:102`).
/// `ring-2 ring-offset-2`: el aro con su hueco del color de fondo.
fn ring_offset(gap: gpui::Hsla, color: gpui::Hsla) -> Vec<gpui::BoxShadow> {
    let shadow = |spread: f32, c: gpui::Hsla| gpui::BoxShadow { color: c, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(spread), inset: false };
    vec![shadow(4.0, color), shadow(2.0, gap)]
}

/// Lo pulsable que vive dentro de una zona `WindowControlArea::Drag` (la isla hace de barra de título)
/// tiene que quedarse con el clic izquierdo. Windows responde `HTCAPTION` a todo lo que cae en esa zona y
/// GPUI pasa el clic como `MouseDown`: si nadie lo detiene, `DefWindowProc` empieza a mover la ventana,
/// el `MouseUp` no llega y `on_click` no salta (el hover sí funciona). El hueco de la isla no lo lleva,
/// así que sigue arrastrando la ventana y el doble clic la maximiza.
fn claim_island_clicks<E: InteractiveElement>(el: E) -> E {
    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// `localStorage['negocio-periodo']`: el periodo de Inicio y Gastos.
const PERIOD_META_KEY: &str = "ui:negocio-periodo";

fn ventas_search_placeholder(section: Section) -> &'static str {
    match section {
        Section::Gastos => "Buscar un gasto…",
        Section::Leads => "Buscar un lead…",
        Section::Catalogo => "Buscar en el catálogo…",
        Section::Propuestas | Section::Cotizaciones | Section::Facturas => "Número o cliente…",
        Section::Tareas => "Clave o título…",
        Section::Horas => "Tarea, proyecto o nota…",
        Section::Clientes => "Buscar un cliente…",
        Section::Proyectos => "Proyecto o cliente…",
        _ => "Buscar…",
    }
}

fn sync_field_colors(p: Palette, cx: &mut App) {
    let t = ComponentTheme::global_mut(cx);
    // `--font-sans`: Inter en toda la ventana (el `Root` la aplica a todo lo que pinta).
    t.font_family = schwarck_ui::UI_FONT.into();
    t.muted_foreground = p.field_placeholder;
    t.foreground = p.fg;
    t.caret = p.fg;
    t.selection = p.accent.opacity(if p.dark { 0.35 } else { 0.25 });
}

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
    Spaces,
    Alerts,
    Timer,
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
    CatalogDemo,
}

/// A dónde lleva un resultado del buscador (`CommandPalette` de `App.jsx`).
#[derive(Debug, Clone)]
pub enum PaletteTarget {
    Section(Section),
    Customer(String),
    Lead(String),
    Doc(Section, String),
    Project(String),
    Task(String),
    Page(String),
    /// Una de «Crear» (`CREATE_ACTIONS`), por su clave.
    Create(&'static str),
    /// Acciones de la app que no son crear: sincronizar, el temporizador, el tema.
    Command(PaletteCommand),
    /// Ver un espacio (o todos), como el selector de la isla.
    Space(SpaceFilter),
}

/// Lo que se puede hacer desde el buscador sin ir a una pantalla (como los comandos de Linear).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCommand {
    Sync,
    /// Copiar el resumen de horas de la semana (0) o de la pasada (-7).
    WeekHours(i64),
    MonthHours(i32),
    MonthClose(i32),
    Timer,
    Theme,
}

/// Un `ListBox.Item` del buscador: `Label` + `Description`.
#[derive(Debug, Clone)]
pub struct PaletteHit {
    pub id: String,
    pub label: String,
    pub sub: String,
    pub target: PaletteTarget,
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
    /// `NuevoProyecto.jsx`: el asistente por pasos (no es un `FormModal`).
    NewProject,
    /// `ProjectForm` (`Proyectos.jsx`): «Editar proyecto».
    EditProject,
    /// Negocio › Espacios: crear un espacio (o una subdivisión) y editarlo.
    NewSpace,
    EditSpace,
    /// Quitar un espacio con cosas dentro: a qué espacio pasan antes.
    MoveSpace,
    /// `BillHours` (`Proyectos.jsx`): «Facturar horas» de un proyecto.
    BillHours,
    NewTask,
    NewDoc(&'static str),
    AddDocLine,
    NewExpense,
    /// `ExpenseForm` con un gasto («Editar gasto», con la papelera).
    EditExpense,
    /// «Cambiar categoría» de la barra de acciones de Gastos.
    RecatExpenses,
    /// `#/marketing/nueva`: la publicación se crea y se abre.
    NewPost,
    /// `CampaignForm` con una campaña.
    EditCampaign,
    /// Un anuncio de una campaña (`MkUi::editing_ad`).
    NewAd,
    EditAd,
    /// Una llave de la API de Negocio (Mi negocio › Conexiones).
    NewApiKey,
    /// `AssetForm` y `SvgForm` de la ficha de una marca.
    AddBrandAsset,
    AddBrandSvg,
    NewCampaign,
    NewPage,
    NewChat,
    SetBcvRate,
    CommandPalette,
    WidgetGallery,
    ProposalTemplates,
    /// `LostDialog` de `Leads.jsx`: el motivo antes de marcar un lead como perdido.
    LostLead,
    /// `LeadOnboardingModal.jsx`: «Activar a…» (cliente, proyecto inicial y propuesta).
    LeadOnboarding,
    /// `PaymentForm` (`payments.jsx`): «Registrar pago» de una factura.
    RecordPayment,
    /// `EntryForm` (`Horas.jsx`): «Registrar horas» (varias tareas) o «Editar horas».
    HoursEntry,
    /// `PermsDialog` de `PortalAdmin.jsx`: los permisos de un portal o de una persona en él.
    PortalPerms,
    /// `NewPortalDialog`: «Nuevo portal», paso a paso.
    PortalNew,
    /// `CredentialsDialog`: «Datos de acceso» de una cuenta recién creada.
    PortalCreds,
    /// `NewUserDialog`: «Nueva cuenta» en Accesos.
    PortalNewUser,
    /// `ClaudeDialog`: «Conectar Claude» de un portal.
    PortalClaude,
    /// `SectionForm` o `BlockForm` de la Biblioteca.
    LibEdit,
    /// `PayForm` de Formas de cobro.
    PayEdit,
    /// Resumen del día / avance de tareas para compartir o enviar al portal.
    TaskSummary,
    /// Informe ejecutivo «Estado de negocio» desde Dinero.
    BusinessBrief,
    /// Lo de cada portal: publicación, petición, anuncio, trabajo, reporte, recurso, reunión,
    /// cifras, lead o plantilla (`portal_cliente.rs`).
    PortalItem(portal_cliente::PortalForm),
}

/// Estado de `LeadOnboardingModal` (`useState` de cada interruptor y el resultado de `run`).
#[derive(Debug, Clone)]
pub struct LeadOnboarding {
    pub lead_id: String,
    pub create_project: bool,
    pub create_proposal: bool,
    pub template: &'static str,
    pub template_open: bool,
    pub result: Option<OnboardingResult>,
}

/// Lo que devuelve `runWebLeadOnboarding` (sin la parte del portal, que llega con la Fase C).
#[derive(Debug, Clone)]
pub struct OnboardingResult {
    pub customer_id: String,
    pub customer_created: bool,
    pub project_id: Option<String>,
    pub proposal_id: Option<String>,
}

pub struct SchwarckApp {
    pub db: LocalDb,
    pub db_path: String,
    /// Lo que se ve: el snapshot de `snapshot_all` filtrado por el espacio elegido arriba.
    pub snapshot: DashboardSnapshot,
    /// Todo, sin filtrar por espacio (alertas, claves de proyecto únicas…).
    pub snapshot_all: DashboardSnapshot,
    /// Los espacios por frente (GTC, PBR, FFH, TSM, Estudio) y el que se está viendo.
    pub spaces: Vec<Space>,
    /// Estado único de menús desplegables de toda la app (`schwarck_ui::MenuState`).
    pub menu: MenuState,
    /// Tamaño y estado de la ventana, para abrirla igual la próxima vez (se guarda al salir).
    pub win_bounds: Option<WindowBounds>,
    /// Envuelve la ventana abierta encima: Tab no sale de ella hacia la pantalla de detrás.
    pub modal_scope: FocusHandle,
    pub space_filter: SpaceFilter,
    /// `state.settings`: los ajustes efectivos del negocio (tarifa general, moneda…).
    pub biz: schwarck_core::editor::Settings,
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
    /// Los tableros que se personalizan como Inicio (Resumen de Marketing y del Portal).
    pub boards: board::BoardsUi,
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
    /// El editor de documentos abierto (`DocEditor`): la hoja, sus campos y lo desplegado.
    pub doc_edit: doc_editor::DocEdit,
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
    /// `LostDialog`: el lead que se pierde y el motivo marcado (`LOST_REASONS[0]` al abrir).
    pub lost_lead: Option<String>,
    pub lost_reason: usize,
    in_lost_other: Entity<InputState>,
    /// `LeadOnboardingModal` abierto.
    pub onboarding: Option<LeadOnboarding>,
    /// Ficha del lead abierta (`LeadDrawer`, ventana de 1040 px).
    pub lead_detail: Option<lead_dialogs::LeadDetail>,
    pub lead_form: lead_dialogs::LeadForm,
    lead_detail_seq: u64,
    lead_save_seq: u64,
    in_onb_project: Entity<InputState>,
    pub doc_row_menu: Option<String>,
    /// Orden de la lista de leads (`List`: `{ column: 'next', direction: 'ascending' }`).
    pub leads_sort: (&'static str, SortDir),
    pub leads_analysis_chart_focus: Option<usize>,
    pub leads_source_donut_focus: Option<usize>,
    pub leads_stage_donut_focus: Option<usize>,
    pub customers_filter: &'static str,
    pub customers_filters_picked: BTreeSet<&'static str>,
    pub customers_show_email: bool,
    pub customers_show_phone: bool,
    pub customers_show_projects: bool,
    pub customer_row_menu: Option<String>,
    /// Ficha abierta (`#/clientes/<id>`): ocupa la sección Clientes en lugar de la lista.
    pub customer_page: Option<String>,
    /// Orden del `DataGrid` de clientes (`defaultSort` nombre ascendente).
    pub customers_sort: (&'static str, SortDir),
    /// Filtro «Moneda» (solo con más de una moneda entre los clientes).
    pub customers_currency_picked: BTreeSet<String>,
    /// Ancho de la ventana en el último pintado, para los `lg:` de Tailwind (1024 px).
    pub view_w: f32,
    pub view_h: f32,
    /// Ficha desde la que se creó una página nueva (`PagesPanel` → `createPage({ customerId })`).
    pub page_scope_customer: Option<String>,
    /// Ficha de proyecto desde la que se creó una página (`createPage({ projectId })`).
    pub page_scope_project: Option<String>,
    /// Ficha abierta (`#/proyectos/<id>`): ocupa la sección Proyectos en lugar de la lista.
    pub project_page: Option<String>,
    /// Pestaña de la lista de proyectos (`useState('open')`).
    pub projects_filter: &'static str,
    pub editing_project_id: Option<String>,
    pub billing_project_id: Option<String>,
    /// El asistente «Nuevo proyecto» abierto y sus campos de texto.
    pub project_wizard: Option<projects::ProjectWizard>,
    pub wiz: projects::WizardInputs,
    pub docs_filter: &'static str,
    /// Catálogo: la pestaña («all», «used», «unused») y el orden («name», «price_asc»,
    /// «price_desc», «used», «recent»).
    pub catalog_filter: &'static str,
    pub catalog_sort: &'static str,
    /// La categoría que se ve (vacía: todas) y si el catálogo va en lista en vez de en tarjetas.
    pub catalog_category: String,
    pub catalog_list: bool,
    /// Dónde está en este equipo cada `storage://…` ya encontrado (`files.rs`).
    pub media_paths: std::cell::RefCell<std::collections::HashMap<String, std::path::PathBuf>>,
    pub docs_chart_focus: Option<usize>,
    pub docs_donut_focus: Option<usize>,
    /// Ficha abierta de un documento (`#/documentos/<id>`): ocupa la lista de su tipo.
    pub doc_page: Option<String>,
    /// Orden del `DataGrid` de documentos (`defaultSort` fecha descendente).
    pub docs_sort: (&'static str, SortDir),
    /// Filtro «Moneda» (solo con más de una moneda entre los documentos del tipo).
    pub docs_currency_picked: BTreeSet<String>,
    /// Columnas que se pueden ocultar: «Fecha» y «Vence» / «Válida hasta».
    pub docs_show_date: bool,
    pub docs_show_due: bool,
    /// Menú de la flecha de `DocActions` en la ficha.
    /// Factura de «Registrar pago» y si ya se avisó de que sobra (`confirmOver`).
    pub paying_doc: Option<String>,
    pub pay_confirm_over: bool,
    /// `ConfirmDialog` de «Anular».
    pub confirm_void: Option<documents::VoidRequest>,
    pub editing_customer_id: Option<String>,
    pub editing_catalog_id: Option<String>,
    pub tasks_kanban: bool,
    pub tasks_view: &'static str,
    pub task_wizard: Option<task_modal::TaskWizardState>,
    pub task_summary: Option<task_modal::TaskSummaryState>,
    pub brief_seq: u64,
    /// Tareas (`Tareas.jsx`): la ficha abierta (`#/tareas/<id>`), el proyecto elegido (`?p=`),
    /// «Ocultar hechas», el menú de una tarea (y su submenú), el de la barra de acciones, la lista
    /// (orden, filtros, columnas ocultas y cuántas filas se ven), el arrastre del tablero (la
    /// tarjeta y su alto; la columna y el sitio donde caería) y el mes del calendario de la ficha.
    pub task_page: Option<String>,
    pub tasks_project: String,
    pub tasks_hide_done: bool,
    pub tasks_menu: Option<tasks::TaskMenu>,
    pub tasks_sub: Option<&'static str>,
    pub tasks_sort: Option<(&'static str, SortDir)>,
    pub tasks_f_status: BTreeSet<String>,
    pub tasks_f_prio: BTreeSet<String>,
    pub tasks_hidden: BTreeSet<&'static str>,
    pub tasks_limit: usize,
    pub tasks_drag: Option<(String, f32)>,
    pub tasks_drop: Option<(&'static str, usize)>,
    pub task_cal: (i32, u32),
    pub task_in: task_page::TaskInputs,
    /// `RichText`: el enlace que se está poniendo y su campo.
    pub rich_link: Option<richtext::LinkDraft>,
    pub rich_link_url: Entity<InputState>,
    /// Horas (`Horas.jsx`): «Registrar horas» abierto, y el proyecto, la tarea y la nota del
    /// temporizador antes de iniciarlo.
    pub hours_form: Option<hours::HoursForm>,
    /// Qué registros salen en Horas: `all`, `unbilled` (por facturar) o `billed` (ya en una factura).
    pub hours_view: &'static str,
    /// Cuántos días de registros enseña Horas (30, y de 30 en 30 con «Ver 30 días más»).
    pub hours_days: usize,
    /// Negocio › Archivos: la vista elegida (`archivos_view::VIEWS`).
    pub files_view: &'static str,
    /// Páginas (`Paginas.jsx`): la página abierta (`#/paginas/<id>`) y lo de la pantalla.
    pub page_open: Option<String>,
    pub pages_ui: pages_view::PagesUi,
    /// Marketing: la vista, la marca elegida, lo abierto y sus campos.
    pub mk: marketing_view::MkUi,
    pub portal: portal_view::PortalUi,
    pub neg: negocio_view::NegocioUi,
    pub lib: biblioteca_view::BibliotecaUi,
    pub formas: formas_view::FormasUi,
    pub copia: copia_view::CopiaUi,
    /// La campaña de `CampaignForm`.
    pub editing_campaign: Option<schwarck_core::models::Campaign>,
    pub hours_note: Entity<InputState>,
    pub hours_t_project: String,
    pub hours_t_task: String,
    pub cobros_history: bool,
    /// Gastos: la pestaña «Categorías» (`#/gastos/categorias`).
    pub gastos_categories: bool,
    /// «Ver como tabla» del gráfico de Cobros o Gastos.
    pub dinero_chart_table: bool,
    /// El gasto que se edita en `ExpenseForm`.
    pub editing_expense_id: Option<String>,
    /// El nombre de cada categoría en «Categorías» (se guarda al escribir).
    pub cat_inputs: std::collections::HashMap<String, Entity<InputState>>,
    pub portal_tab_markup: bool,
    pub active_popover: Option<IslandPopover>,
    pub popover_seq: u64,
    pub last_create_key: Option<String>,
    pub create_usage: BTreeMap<String, u32>,
    /// El temporizador vive en los datos (`runningEntry()`); esto solo dice si ya hay un contador
    /// de segundos repintando.
    pub timer_ticking: bool,
    pub timer_task_id: Option<String>,
    pub timer_project_id: Option<String>,
    pub timer_billable: bool,
    pub timer_pomodoro_mode: bool,
    pub timer_picker_open: bool,
    pub timer_pop: timer_pop::TimerPopState,
    pub timer_btn_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<gpui::Pixels>>>>,
    pub customer_modal: Option<customer_modal::CustomerModalState>,
    pub active_modal: Option<ModalKind>,
    pub syncing: bool,
    /// La que corre se pidió a mano: enseña la rueda y avisa al terminar.
    sync_loud: bool,
    /// Cuántos cambios no aceptó el servidor.
    sync_rejected: usize,
    /// Cuándo toca la siguiente y cómo fue la última (`schwarck_core::autosync`).
    auto: schwarck_core::autosync::AutoSync,
    /// Subiendo la cola de archivos a Supabase Storage (`files.rs`).
    pub files_flushing: bool,
    /// Archivos de Storage que se están bajando a la carpeta `media` (por id de `crm_files`).
    pub files_fetching: std::collections::HashSet<String>,
    pub tabs_reg: TabsRegistry,
    pub area_sizes: schwarck_ui::AreaSizeRegistry,
    pub nav_seq: u64,
    pub switch_seq: u64,
    pub last_toggled_switch: Option<&'static str>,
    /// La plantilla marcada en «Nueva propuesta» (`useState('app')`).
    pub proposal_template: &'static str,
    pub modal_seq: u64,
    pub toast_seq: u64,
    pub toast: Option<(u64, String, Tone)>,
    /// El aviso de `toast` está saliendo (se pinta con la animación de salida).
    pub toast_leaving: bool,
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
    pub in_home_notes: Entity<TextareaState>,
    /// Turno del guardado diferido de las notas (`setTimeout(…, 600)` de `Notas`).
    pub notes_save_seq: u64,
    pub in_ventas_search: Entity<InputState>,
    /// Sección para la que está preparado el buscador de Ventas: al cambiar se vacía y toma su
    /// `placeholder` (cada pantalla web monta su propio `SearchField`).
    pub ventas_search_for: Option<Section>,
    /// Buscador de la paleta de comandos (botón de la lupa).
    in_1: Entity<InputState>,
    /// La fila del buscador elegida con las flechas.
    palette_sel: usize,
    /// El desplazamiento de la lista del buscador, para que la fila elegida con flechas se vea.
    palette_scroll: ScrollHandle,
    in_pass: Entity<InputState>,
    /// Campos de los formularios (`FormModal`): textos y áreas reutilizados por cada ventana.
    form_inputs: Vec<Entity<InputState>>,
    form_areas: Vec<Entity<TextareaState>>,
    /// Valores de `Select`, `CurrencyPicker`, `DateInput` y `SwitchField` del formulario abierto.
    pub form_values: BTreeMap<&'static str, String>,
    /// `FieldError` por campo y error general (`<p className="text-sm text-danger">`).
    form_errors: BTreeMap<&'static str, SharedString>,
    form_error: Option<SharedString>,
    form_open_select: Option<&'static str>,
    /// El `ComboBox` se abrió con su botón: enseña todo (escribiendo, lo que coincide).
    form_combo_all: bool,
    form_open_date: Option<&'static str>,
    form_cal: (i32, u32),
    form_seq: u64,
    /// Campo con el foco en este fotograma (para el anillo `ring-2 ring-focus`).
    pub focused_input: Option<EntityId>,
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
        sync_field_colors(theme.palette(), cx);

        let home_layout = db.load_home_layout();
        let home_shortcuts = db.load_home_shortcuts();
        let saved_notes = db.load_home_notes();
        // `ensureKeys()` al abrir: clave a cada proyecto y número a cada tarea que no los tengan.
        let _ = db.ensure_work_keys();
        // Los cinco espacios de inicio (solo la primera vez) y cada tarea, hora y documento en el de su proyecto.
        let _ = db.ensure_spaces();
        let _ = db.align_spaces();
        let snapshot_all = db.dashboard_snapshot().unwrap_or_default();
        let biz = db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default()));
        let spaces = db.list_spaces().unwrap_or_default();
        let mut space_filter = db.load_space_filter();
        if let SpaceFilter::One(id) = &space_filter
            && !spaces::ordered(&spaces).iter().any(|s| &s.id == id)
        {
            space_filter = SpaceFilter::All;
        }
        let snapshot = spaces::filter_snapshot_in(&snapshot_all, &space_filter, &spaces, &biz);
        let stats = db.stats().unwrap_or_default();
        let dnd_prefs = db.load_dnd_prefs().unwrap_or_default();
        let dnd_status = evaluate_dnd(&dnd_prefs, chrono::Local::now());
        let dismissed = db.load_dismissed_notifications().unwrap_or_default();
        let notifications = build_unified_notifications(&snapshot_all, &dismissed);
        let chat_messages = db.list_chat_messages().unwrap_or_default();
        let annotations = db.list_annotations().unwrap_or_default();
        let bcv_rate = db.load_bcv_rate().unwrap_or(52.40);
        let home_period = db
            .get_meta(PERIOD_META_KEY)
            .ok()
            .flatten()
            .and_then(|k| schwarck_core::dinero::PERIODS.iter().find(|(x, _)| *x == k).map(|(x, _)| *x))
            .unwrap_or("year");
        let session_email = db.load_auth_session().ok().flatten().and_then(|s| s.user_email);
        let leads_view = db.get_meta("ui:leads_view:v1").ok().flatten().and_then(|v| v.parse::<usize>().ok()).filter(|v| *v <= 2).unwrap_or(0);
        let last_create_key = db.get_meta("ui:last_create:v1").ok().flatten().filter(|k| find_create_action(k).is_some());
        let create_usage = db
            .get_meta("ui:create_usage:v1")
            .ok()
            .flatten()
            .map(|s| parse_usage_meta(&s))
            .unwrap_or_default();

        let in_home_notes = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .rows(7)
                .placeholder("Ideas, llamadas, recordatorios…");
            if !saved_notes.is_empty() {
                s.set_value(saved_notes, window, cx);
            }
            s
        });
        let in_ventas_search = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre, empresa, correo o teléfono"));
        let in_1 = cx.new(|cx| InputState::new(window, cx).placeholder("Clientes, facturas, tareas, páginas o secciones…"));
        cx.observe(&in_ventas_search, |_, _, cx| cx.notify()).detach();
        // Solo repintamos al teclear en `in_1` si está abierto CommandPalette (evita recargar widgets de fondo en otros modales).
        cx.observe(&in_1, |this, _, cx| {
            if this.active_modal == Some(ModalKind::CommandPalette) {
                this.palette_sel = 0;
                this.palette_scroll.set_offset(point(px(0.0), px(0.0)));
                cx.notify();
            }
        })
        .detach();
        let in_pass = cx.new(|cx| InputState::new(window, cx).masked(true));
        let in_lost_other = cx.new(|cx| InputState::new(window, cx).placeholder("Cuéntalo en pocas palabras"));
        let in_onb_project = cx.new(|cx| InputState::new(window, cx));
        let lead_form = lead_dialogs::LeadForm::new(window, cx);
        // `LostDialog`: Intro en «Otro motivo» equivale a «Marcar como perdido».
        cx.subscribe_in(&in_lost_other, window, |this, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => this.confirm_lost_lead(window, cx),
            InputEvent::Change => {}
        })
        .detach();
        cx.subscribe_in(&in_onb_project, window, |_this, _st, ev: &InputEvent, _window, cx| {
            if matches!(ev, InputEvent::Focus | InputEvent::Blur) {
                cx.notify();
            }
        })
        .detach();
        let form_inputs: Vec<Entity<InputState>> = (0..forms::INPUT_SLOTS).map(|_| cx.new(|cx| InputState::new(window, cx))).collect();
        let form_areas: Vec<Entity<TextareaState>> = (0..forms::AREA_SLOTS).map(|_| cx.new(|cx| TextareaState::new(window, cx).rows(2))).collect();
        // Foco y errores del formulario: solo se repinta al entrar o salir de un campo, al pulsar
        // Intro (envía, como el `<Form>` web) o al corregir un campo marcado en rojo.
        for st in form_inputs.iter().chain([&in_pass, &in_1, &in_ventas_search]) {
            cx.subscribe_in(st, window, |this, st, ev: &InputEvent, window, cx| match ev {
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    if this.active_modal.is_some_and(Self::is_form_modal)
                        && this.form_inputs.iter().chain(std::iter::once(&this.in_pass)).any(|x| x.entity_id() == st.entity_id())
                    {
                        this.submit_modal(window, cx);
                    }
                }
                InputEvent::Change => {
                    if this.active_modal == Some(ModalKind::RecordPayment)
                        && let Some(key) = this.form_key_of(st.entity_id())
                    {
                        this.payment_field_changed(key, cx);
                    }
                    if matches!(this.active_modal, Some(ModalKind::NewExpense | ModalKind::EditExpense | ModalKind::NewCatalogItem | ModalKind::EditCatalogItem))
                        && let Some(key) = this.form_key_of(st.entity_id())
                    {
                        // Lo que pone el código (al abrir, al elegir uno) ya está guardado: solo lo
                        // escrito a mano abre la lista.
                        let typed = st.read(cx).value().to_string();
                        let combo = key == "vendor" || (key == "category" && matches!(this.active_modal, Some(ModalKind::NewCatalogItem | ModalKind::EditCatalogItem)));
                        if combo && this.form_values.get(key).map(String::as_str) != Some(typed.as_str()) {
                            this.form_values.insert(key, typed);
                            if this.form_open_select != Some(key) {
                                this.form_seq += 1;
                            }
                            this.form_open_select = Some(key);
                            this.form_combo_all = false;
                        }
                        if this.form_error.is_some() {
                            this.form_error = None;
                        }
                        cx.notify();
                    }
                    // `ProjectForm`: la clave se limpia al escribir y su descripción la repite.
                    if this.active_modal == Some(ModalKind::EditProject) && this.form_key_of(st.entity_id()) == Some("code") {
                        let typed = st.read(cx).value().to_string();
                        let clean = schwarck_core::work::clean_code(&typed);
                        if clean != typed {
                            st.update(cx, |s, cx| s.set_value(clean, window, cx));
                        }
                        cx.notify();
                    }
                    if !this.form_errors.is_empty() || this.form_error.is_some() {
                        this.clear_form_error_for(st.entity_id(), cx);
                    }
                    // Tareas: al cambiar la búsqueda, lo marcado se suelta (ya no se vería).
                    if this.active_section == Section::Tareas
                        && st.entity_id() == this.in_ventas_search.entity_id()
                        && !this.selected_ids.is_empty()
                    {
                        this.selected_ids.clear();
                        cx.notify();
                    }
                }
            })
            .detach();
        }
        for st in form_areas.iter() {
            cx.subscribe_in(st, window, |this, st, ev: &InputEvent, _window, cx| match ev {
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::Change => {
                    if !this.form_errors.is_empty() || this.form_error.is_some() {
                        this.clear_form_error_for(st.entity_id(), cx);
                    }
                }
                InputEvent::PressEnter { .. } => {}
            })
            .detach();
        }
        // `Notas` se guarda sola 600 ms después de dejar de escribir.
        cx.subscribe_in(&in_home_notes, window, |this, _st, ev: &InputEvent, _window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::Change => this.schedule_home_notes_save(cx),
            InputEvent::PressEnter { .. } => {}
        })
        .detach();
        // Cerrar la ventana con la X guarda lo pendiente como «Salir».
        let weak_self = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_w, cx| {
            let _ = weak_self.update(cx, |this, cx| this.flush_before_quit(cx));
            true
        });
        cx.observe_window_bounds(window, |this, window, _cx| {
            this.win_bounds = Some(window.window_bounds());
        })
        .detach();
        let doc_edit = doc_editor::DocEdit::new(window, cx);
        let wiz = projects::WizardInputs::new(window, cx);
        let task_in = task_page::TaskInputs::new(window, cx);
        let rich_link_url = richtext::link_input(window, cx);
        let pages_ui = pages_view::PagesUi::new(window, cx, pages_view::read_open(db.get_meta(pages_view::OPEN_META).ok().flatten()));
        let mk_meta = |k: &str| db.get_meta(k).ok().flatten();
        let mk_view = mk_meta(marketing_view::VIEW_META)
            .and_then(|v| schwarck_core::marketing::VIEWS.iter().find(|(k, _)| *k == v).map(|(k, _)| *k))
            .unwrap_or("resumen");
        let mk_period = mk_meta(marketing_view::PERIOD_META)
            .and_then(|v| schwarck_core::marketing::PERIODS.iter().find(|(k, _)| *k == v).map(|(k, _)| *k))
            .unwrap_or("month");
        let mk_brand = mk_meta(marketing_view::BRAND_META).unwrap_or_else(|| "all".into());
        let mk = marketing_view::MkUi::new(window, cx, mk_view, mk_brand, mk_period);
        let portal = portal_view::PortalUi::new(window, cx);
        let neg = negocio_view::NegocioUi::new(window, cx);
        let lib = biblioteca_view::BibliotecaUi::new(window, cx);
        let hours_note = cx.new(|cx| InputState::new(window, cx).placeholder("En qué estás"));
        let timer_pop = timer_pop::TimerPopState::new(window, cx);
        // Intro en la nota del temporizador lo inicia.
        cx.subscribe_in(&hours_note, window, |this, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.hours_start_timer(window, cx),
            _ => cx.notify(),
        })
        .detach();
        // `localStorage['negocio-tareas-vista']`: resumen por defecto, o tablero/lista si se eligió.
        let tasks_view: &'static str = match db.get_meta(tasks::VIEW_META).ok().flatten().as_deref() {
            Some("board") => "board",
            Some("list") => "list",
            _ => "overview",
        };
        let tasks_board = tasks_view == "board";
        let catalog_list = db.get_meta(servicios_view::VIEW_META).ok().flatten().as_deref() == Some("list");

        copia_view::startup(&db);
        let mut app = Self {
            db,
            db_path,
            snapshot,
            snapshot_all,
            spaces,
            menu: MenuState::new(),
            win_bounds: None,
            modal_scope: cx.focus_handle(),
            space_filter,
            biz,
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
            home_period,
            home_layout,
            home_shortcuts,
            home_editing: false,
            boards: board::BoardsUi::default(),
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
            doc_edit,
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
            leads_view,
            leads_filter_stages: BTreeSet::new(),
            leads_filter_source: None,
            lead_row_menu: None,
            lost_lead: None,
            lost_reason: 0,
            in_lost_other,
            onboarding: None,
            lead_detail: None,
            lead_form,
            lead_detail_seq: 0,
            lead_save_seq: 0,
            in_onb_project,
            doc_row_menu: None,
            leads_sort: ("next", SortDir::Asc),
            leads_analysis_chart_focus: None,
            leads_source_donut_focus: None,
            leads_stage_donut_focus: None,
            customers_filter: "all",
            customers_filters_picked: BTreeSet::new(),
            customers_show_email: false,
            customers_show_phone: false,
            customers_show_projects: true,
            customer_row_menu: None,
            customer_page: None,
            customers_sort: customers::DEFAULT_SORT,
            customers_currency_picked: BTreeSet::new(),
            view_w: 1280.0,
            view_h: 800.0,
            page_scope_customer: None,
            page_scope_project: None,
            project_page: None,
            projects_filter: "open",
            editing_project_id: None,
            billing_project_id: None,
            project_wizard: None,
            wiz,
            docs_filter: "all",
            catalog_filter: "all",
            catalog_sort: "name",
            catalog_category: String::new(),
            catalog_list,
            media_paths: Default::default(),
            docs_chart_focus: None,
            docs_donut_focus: None,
            doc_page: None,
            docs_sort: documents::DEFAULT_SORT,
            docs_currency_picked: BTreeSet::new(),
            docs_show_date: true,
            docs_show_due: true,
            paying_doc: None,
            pay_confirm_over: false,
            confirm_void: None,
            editing_customer_id: None,
            editing_catalog_id: None,
            tasks_kanban: tasks_board,
            tasks_view,
            task_wizard: None,
            task_summary: None,
            brief_seq: 0,
            task_page: None,
            tasks_project: "all".into(),
            tasks_hide_done: false,
            tasks_menu: None,
            tasks_sub: None,
            tasks_sort: None,
            tasks_f_status: BTreeSet::new(),
            tasks_f_prio: BTreeSet::new(),
            tasks_hidden: BTreeSet::from(["value"]),
            tasks_limit: tasks::PAGE,
            tasks_drag: None,
            tasks_drop: None,
            task_cal: (2026, 12),
            task_in,
            rich_link: None,
            rich_link_url,
            hours_form: None,
            hours_view: "all",
            hours_days: 30,
            files_view: "all",
            page_open: None,
            pages_ui,
            mk,
            portal,
            neg,
            lib,
            formas: formas_view::FormasUi::default(),
            // La lista de copias de este equipo, para el widget de Inicio y la pantalla.
            copia: copia_view::CopiaUi { list: Some(schwarck_core::backup::list_backups(&schwarck_core::backup::backups_dir())), ..Default::default() },
            editing_campaign: None,
            hours_note,
            hours_t_project: String::new(),
            hours_t_task: "_none".into(),
            cobros_history: false,
            gastos_categories: false,
            dinero_chart_table: false,
            editing_expense_id: None,
            cat_inputs: std::collections::HashMap::new(),
            portal_tab_markup: false,
            active_popover: None,
            popover_seq: 0,
            last_create_key,
            create_usage,
            timer_ticking: false,
            timer_task_id: None,
            timer_project_id: None,
            timer_billable: true,
            timer_pomodoro_mode: false,
            timer_picker_open: false,
            timer_pop,
            timer_btn_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            customer_modal: None,
            active_modal: None,
            syncing: false,
            sync_loud: false,
            sync_rejected: 0,
            auto: Default::default(),
            files_flushing: false,
            files_fetching: std::collections::HashSet::new(),
            tabs_reg: TabsRegistry::new(),
            area_sizes: schwarck_ui::AreaSizeRegistry::new(),
            nav_seq: 1,
            switch_seq: 0,
            last_toggled_switch: None,
            proposal_template: "app",
            modal_seq: 1,
            toast_seq: 0,
            toast_leaving: false,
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
            notes_save_seq: 0,
            in_ventas_search,
            ventas_search_for: None,
            in_1,
            palette_sel: 0,
            palette_scroll: ScrollHandle::new(),
            in_pass,
            form_inputs,
            form_areas,
            form_values: BTreeMap::new(),
            form_errors: BTreeMap::new(),
            form_error: None,
            form_open_select: None,
            form_combo_all: false,
            form_open_date: None,
            form_cal: (2026, 12),
            form_seq: 0,
            focused_input: None,
            focus_handle: cx.focus_handle(),
        };
        // Se abre donde se dejó: la última sección de la sesión anterior (si sigue existiendo).
        if let Some(last) = last_section(&app.db) {
            if last != Section::Resumen {
                app.go_section(last, cx);
            }
        }
        app
    }

    /// `runningEntry()`: el temporizador es una entrada `running` (sobrevive a cerrar la app y se
    /// sincroniza con la web).
    pub fn running_entry(&self) -> Option<&TimeEntry> {
        self.snapshot.time_entries.iter().find(|e| e.running)
    }

    /// Hay temporizador (en marcha o en pausa).
    pub fn timer_is_active(&self) -> bool {
        self.running_entry().is_some()
    }

    /// En marcha (no en pausa).
    pub fn timer_is_running(&self) -> bool {
        self.running_entry().is_some_and(|e| !e.resumed_at.is_empty())
    }

    pub fn timer_elapsed_secs(&self) -> u64 {
        self.running_entry()
            .map_or(0, |e| (schwarck_core::work::elapsed_ms(e, schwarck_core::work::now_ms()) / 1000.0).max(0.0) as u64)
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

    /// Las cuentas de `negocio-work.js` sobre lo cargado.
    pub fn work(&self) -> schwarck_core::work::Work<'_> {
        schwarck_core::work::Work::of(&self.snapshot, &self.biz)
    }

    /// Como `work()`, pero con todos los espacios (las claves de proyecto no se repiten entre espacios).
    pub fn work_all(&self) -> schwarck_core::work::Work<'_> {
        schwarck_core::work::Work::of(&self.snapshot_all, &self.biz)
    }

    /// `rateOf` de la entrada que se guardaría: la de su tarea, su proyecto o la general.
    pub fn timer_current_rate(&self) -> f64 {
        let w = self.work();
        if let Some(e) = self.running_entry() {
            return w.rate_of(e);
        }
        if let Some(t) = self.timer_task_id.as_deref().and_then(|id| w.task(id)) {
            return w.task_rate(t);
        }
        self.timer_project_id.as_deref().and_then(|id| w.project(id)).map_or(w.hourly_rate, |p| p.rate)
    }

    pub fn timer_live_value(&self) -> f64 {
        if !self.running_entry().map_or(self.timer_billable, |e| e.billable) {
            return 0.0;
        }
        (self.timer_elapsed_secs() as f64 / 3600.0) * self.timer_current_rate()
    }

    pub fn resolve_primary_create(&self) -> (&'static str, ModalKind) {
        // Como `SECTION_PRIMARY` de la web, manda la sección abierta. Solo donde la sección no crea
        // nada propio (Inicio y los ajustes de Negocio) se usa lo último o lo más creado.
        if !matches!(self.active_section, Section::Resumen | Section::Facturas | Section::MiNegocio | Section::Biblioteca | Section::Archivos | Section::Copia) {
            return self.active_section.primary_create();
        }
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
        // Con el temporizador en marcha, lo de su entrada; si no, lo elegido para el siguiente.
        let (task_id, project_id) = match self.running_entry() {
            Some(e) => (Some(e.task_id.clone()).filter(|x| !x.is_empty()), Some(e.project_id.clone()).filter(|x| !x.is_empty())),
            None => (self.timer_task_id.clone(), self.timer_project_id.clone()),
        };
        let task_name = task_id
            .as_deref()
            .and_then(|tid| self.snapshot.tasks.iter().find(|t| t.id == tid))
            .map(|t| t.title.trim().to_string())
            .filter(|s| !s.is_empty());
        let proj_name = project_id
            .as_deref()
            .and_then(|pid| self.snapshot.projects.iter().find(|pr| pr.id == pid))
            .map(|pr| pr.name.trim().to_string())
            .filter(|s| !s.is_empty());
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
        self.toast_leaving = false;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_millis(schwarck_ui::TOAST_MS)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.0 == next_seq) {
                    this.toast_leaving = true;
                    cx.notify();
                }
            });
            // Deja terminar la animación de salida antes de quitarlo.
            cx.background_executor().timer(Duration::from_millis(200)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.0 == next_seq) {
                    this.toast = None;
                    this.toast_leaving = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reload(&mut self, msg: impl Into<String>, tone: Tone, cx: &mut Context<Self>) {
        self.refresh_data();
        self.push_toast(msg, tone, cx);
    }

    /// Vuelve a leer SQLite sin avisar (lo que la web guarda en silencio, como un lead nuevo).
    fn refresh_data(&mut self) {
        // Lo escrito en una página y aún sin guardar no se pierde al volver a leer.
        self.page_save_pending();
        self.snapshot_all = self.db.dashboard_snapshot().unwrap_or_default();
        self.biz = self.db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default()));
        self.spaces = self.db.list_spaces().unwrap_or_default();
        if let SpaceFilter::One(id) = &self.space_filter
            && !spaces::ordered(&self.spaces).iter().any(|s| &s.id == id)
        {
            self.space_filter = SpaceFilter::All;
        }
        self.snapshot = spaces::filter_snapshot_in(&self.snapshot_all, &self.space_filter, &self.spaces, &self.biz);
        // Si la marca elegida en Marketing se borró (o no está en el espacio que se ve), vuelve a «Todas».
        if self.mk.brand != "all" && !self.snapshot.brands.iter().any(|b| b.id == self.mk.brand) {
            self.mk.brand = "all".into();
        }
        // La disposición de Inicio viaja en los ajustes: si llegó otra desde la web, se ve aquí.
        self.home_layout = self.db.load_home_layout();
        self.home_shortcuts = self.db.load_home_shortcuts();
        self.stats = self.db.stats().unwrap_or_default();
        self.dnd_prefs = self.db.load_dnd_prefs().unwrap_or_default();
        self.dnd_status = evaluate_dnd(&self.dnd_prefs, chrono::Local::now());
        let dismissed = self.db.load_dismissed_notifications().unwrap_or_default();
        self.notifications = build_unified_notifications(&self.snapshot_all, &dismissed);
        self.chat_messages = self.db.list_chat_messages().unwrap_or_default();
        self.annotations = self.db.list_annotations().unwrap_or_default();
        self.bcv_rate = self.db.load_bcv_rate().unwrap_or(52.40);
        self.session_email = self.db.load_auth_session().ok().flatten().and_then(|s| s.user_email);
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
        // Un menú flotante (ComboBox, ⋮ de fila, menú contextual) se ancla a una fila que se mueve:
        // al empezar a desplazarse se cierra, como hace React Aria al hacer scroll fuera del popover.
        self.close_floating_menus(cx);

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

        self.start_main_scroll_anim(cx);
    }

    /// Arranca (si no va ya) el movimiento suave hacia `scroll_target_x/y`.
    fn start_main_scroll_anim(&mut self, cx: &mut Context<Self>) {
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

    /// Desplaza el contenido hasta `y` (negativa, como el `offset`) con el mismo movimiento suave.
    pub fn scroll_main_to_y(&mut self, y: f32, cx: &mut Context<Self>) {
        let max_y: f32 = f32::from(self.main_scroll.max_offset().y).max(0.0);
        if !self.scroll_animating {
            self.scroll_target_x = self.main_scroll.offset().x.into();
        }
        self.scroll_target_y = y.clamp(-max_y, 0.0);
        self.scroll_vel_x = 0.0;
        self.scroll_vel_y = 0.0;
        self.start_main_scroll_anim(cx);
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
        if dx.abs() < 0.01 || f32::from(self.kanban_scroll.max_offset().x) <= 0.5 {
            return;
        }
        cx.stop_propagation();
        self.kanban_vel_x = (self.kanban_vel_x * 0.45 + dx * 0.15).clamp(-96.0, 96.0);
        self.kanban_push(dx, cx);
    }

    /// Lleva el tablero `dx` píxeles, con suavidad (la rueda lateral y las flechas de los lados).
    pub fn kanban_push(&mut self, dx: f32, cx: &mut Context<Self>) {
        let max_x: f32 = f32::from(self.kanban_scroll.max_offset().x).max(0.0);
        self.close_floating_menus(cx);
        if !self.kanban_animating {
            self.kanban_target_x = self.kanban_scroll.offset().x.into();
        }
        self.kanban_target_x = (self.kanban_target_x + dx).clamp(-max_x, 0.0);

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

    pub fn go_section(&mut self, section: Section, cx: &mut Context<Self>) {
        // `rememberSection` de `nav.js`.
        let _ = self.db.set_meta(&format!("ui:zona:{}", section.area().label()), section.label());
        let _ = self.db.set_meta(LAST_SECTION_META, section.label());
        // Una página a medio escribir se guarda antes de salir.
        self.page_flush(cx);
        self.mk_flush_portal(cx);
        self.page_open = None;
        self.pages_ui.menu = None;
        self.pages_ui.active = None;
        if self.lead_detail.is_some() {
            self.flush_lead_save(cx);
            self.lead_detail = None;
        }
        self.customer_page = None;
        self.project_page = None;
        self.menu.close();
        // Tareas se monta de nuevo: todos los proyectos, el tablero o la lista que se eligió.
        self.task_page = None;
        self.tasks_project = "all".into();
        self.tasks_hide_done = false;
        self.tasks_menu = None;
        self.tasks_sub = None;
        self.tasks_sort = None;
        self.tasks_f_status.clear();
        self.tasks_f_prio.clear();
        self.tasks_hidden = BTreeSet::from(["value"]);
        self.tasks_limit = tasks::PAGE;
        self.tasks_drag = None;
        self.tasks_drop = None;
        self.rich_link = None;
        // Cobros abre en «Por cobrar»; Gastos, en la lista (y la primera vez trae sus categorías).
        self.cobros_history = false;
        self.gastos_categories = false;
        self.dinero_chart_table = false;
        self.cat_inputs.clear();
        self.editing_expense_id = None;
        if section == Section::Gastos {
            self.gastos_ensure_categories();
        }
        // El catálogo enseña las fotos: las subidas desde otro equipo se bajan al entrar.
        self.catalog_category.clear();
        if section == Section::Catalogo {
            self.catalog_fetch_photos(cx);
        }
        // Marketing abre en su vista (sin pieza, campaña ni marca abiertas) y trae sus marcas.
        self.mk.post = None;
        self.mk.campaign = None;
        self.mk.brand_page = None;
        self.mk.menu = None;
        if section == Section::Marketing {
            self.mk_ensure_brands();
            self.mk_fetch_media(cx);
        }
        // Portal de clientes: la cuenta del estudio, el resumen y lo que piden.
        self.portal.sending = None;
        if section == Section::Portal {
            self.portal_open(cx);
            self.mk_fetch_media(cx);
        }
        // Horas: el temporizador sin proyecto ni tarea elegidos.
        self.hours_t_project.clear();
        self.hours_t_task = "_none".into();
        self.projects_filter = "open";
        self.project_wizard = None;
        self.customers_sort = customers::DEFAULT_SORT;
        self.customers_currency_picked.clear();
        self.customers_show_email = false;
        self.customers_show_phone = false;
        self.customers_show_projects = true;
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
        self.selected_ids.clear();
        self.home_bulk_kind = None;
        self.docs_filter = "all";
        self.customers_filter = "all";
        self.customers_filters_picked.clear();
        self.leads_filter_stages.clear();
        self.leads_filter_source = None;
        self.docs_chart_focus = None;
        self.docs_donut_focus = None;
        self.doc_page = None;
        self.docs_sort = documents::DEFAULT_SORT;
        self.docs_currency_picked.clear();
        self.docs_show_date = true;
        self.docs_show_due = true;
        self.reset_main_scroll();
        // Mi negocio: los campos se vuelven a llenar con lo guardado al entrar.
        if section == Section::MiNegocio {
            self.neg_open();
        }
        if section == Section::Copia {
            self.bk_open();
        }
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
                // `lastSection` de `nav.js`: se vuelve a la última sección abierta de la zona.
                let last = self.db.get_meta(&format!("ui:zona:{}", area.label())).ok().flatten();
                let target = last.and_then(|l| area.sections().iter().copied().find(|s| s.label() == l)).unwrap_or(first);
                self.go_section(target, cx);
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
        self.sync_biz_home();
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
            "horas" => self.open_modal(ModalKind::HoursEntry, window, cx),
            "pagina" => self.open_modal(ModalKind::NewPage, window, cx),
            "gasto" => self.open_modal(ModalKind::NewExpense, window, cx),
            "publicacion" => self.open_modal(ModalKind::NewPost, window, cx),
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

    fn schedule_home_notes_save(&mut self, cx: &mut Context<Self>) {
        self.notes_save_seq = self.notes_save_seq.wrapping_add(1);
        let seq = self.notes_save_seq;
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.notes_save_seq == seq {
                    let text = this.in_home_notes.read(cx).value().to_string();
                    let _ = this.db.save_home_notes(&text);
                    this.sync_biz_home();
                }
            });
        })
        .detach();
    }

    /// Guarda la disposición de Inicio en los ajustes y deja `biz` al día.
    pub(crate) fn save_home_layout_now(&mut self) {
        let _ = self.db.save_home_layout(&self.home_layout);
        self.sync_biz_home();
    }

    /// `settings.home` cambió en SQLite: lo copia a `biz` para que otro guardado de ajustes no lo pise.
    fn sync_biz_home(&mut self) {
        if let Ok(stored) = self.db.stored_settings() {
            match stored.get("home") {
                Some(h) => {
                    self.biz.insert("home".into(), h.clone());
                }
                None => {
                    self.biz.remove("home");
                }
            }
            if let Some(u) = stored.get("updatedAt") {
                self.biz.insert("updatedAt".into(), u.clone());
            }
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

    /// Abre o cierra un menú del [`MenuState`] único, cerrando cualquier otro flotante antes.
    pub fn toggle_menu(&mut self, key: impl Into<SharedString>, cx: &mut Context<Self>) {
        let key: SharedString = key.into();
        let was_open = self.menu.is_open(&key);
        self.close_floating_menus(cx);
        if !was_open {
            self.menu.open(key);
        }
        cx.notify();
    }

    pub fn toggle_home_context_menu(&mut self, target: HomeContextMenu, cx: &mut Context<Self>) {
        let was_open = self.home_context_menu.as_ref() == Some(&target);
        self.close_floating_menus(cx);
        if !was_open {
            self.context_menu_seq = self.context_menu_seq.wrapping_add(1);
            self.home_context_menu = Some(target);
        }
        cx.notify();
    }

    /// Cierra la app guardando antes lo que estaba a medio escribir (una página, un lead).
    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.flush_before_quit(cx);
        cx.quit();
    }

    /// Lo escrito y aún sin guardar (página, lead, notas de Inicio y documento abierto) va a la base
    /// antes de salir, también al cerrar la ventana con la X.
    pub fn flush_before_quit(&mut self, cx: &mut Context<Self>) {
        if let Some(wb) = self.win_bounds {
            let _ = self.db.set_meta(WINDOW_META, &encode_window(wb));
        }
        self.page_close_flush();
        if self.lead_detail.is_some() {
            self.flush_lead_save(cx);
        }
        let notes = self.in_home_notes.read(cx).value().to_string();
        if notes.chars().take(4000).collect::<String>() != self.db.load_home_notes() {
            self.notes_save_seq = self.notes_save_seq.wrapping_add(1);
            let _ = self.db.save_home_notes(&notes);
        }
        if self.doc_edit.dirty {
            self.ed_save_now(cx);
        }
    }

    /// Hay algún menú flotante abierto (los que cierra `close_floating_menus`).
    fn floating_menu_open(&self) -> bool {
        self.menu.is_any_open()
            || self.active_combobox.is_some()
            || self.home_context_menu.is_some()
            || self.customer_row_menu.is_some()
            || self.lead_row_menu.is_some()
            || self.doc_row_menu.is_some()
            || self.tasks_menu.is_some()
            || self.pages_ui.menu.is_some()
            || self.mk.menu.is_some()
            || self.doc_edit.menu.is_some()
            || self.doc_edit.pick.is_some()
            || self.timer_picker_open
            || self.timer_pop.project_menu_open
    }

    pub fn close_floating_menus(&mut self, cx: &mut Context<Self>) {
        let changed = self.floating_menu_open();
        if changed {
            self.menu.close();
            self.active_combobox = None;
            self.home_context_menu = None;
            self.customer_row_menu = None;
            self.lead_row_menu = None;
            self.doc_row_menu = None;
            self.tasks_menu = None;
            self.tasks_sub = None;
            self.pages_ui.menu = None;
            self.mk.menu = None;
            self.doc_edit.menu = None;
            self.doc_edit.pick = None;
            self.timer_picker_open = false;
            self.timer_pop.project_menu_open = false;
            cx.notify();
        }
    }

    /// Crea un borrador limpio y abre el editor visual `DocEditor` directamente (paridad 1:1 `Documentos.jsx:140`).
    /// Para propuestas, abre el selector de plantillas `ProposalTemplates`.
    pub fn create_and_edit_doc(&mut self, doc_type: &'static str, cx: &mut Context<Self>) {
        if doc_type == "proposal" {
            self.active_popover = None;
            self.modal_seq += 1;
            self.proposal_template = "app";
            self.active_modal = Some(ModalKind::ProposalTemplates);
            cx.notify();
            return;
        }
        // `newDoc(type)` + `put('docs', doc, { now: true })` + `go(editorHash(doc.id))`.
        let mut doc = self.ed_new_doc(doc_type);
        self.stamp_space_json(&mut doc);
        let sec = if doc_type == "quote" { Section::Cotizaciones } else { Section::Facturas };
        self.go_section(sec, cx);
        self.ed_put_new(doc, cx);
    }

    /// Factura o cotización nueva ya a nombre del cliente (desde su ficha): moneda y datos del cliente
    /// copiados como en `newDoc(type, customer)`.
    pub fn create_doc_for_customer(&mut self, doc_type: &'static str, customer_id: &str, cx: &mut Context<Self>) {
        let Some(cust) = self.snapshot.customers.iter().find(|c| c.id == customer_id).cloned() else {
            return self.push_toast("Ese cliente ya no existe", Tone::Danger, cx);
        };
        let settings = self.db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default()));
        let doc = schwarck_core::editor::new_doc(doc_type, Some(&cust), &settings, &self.snapshot.pay_templates);
        let sec = if doc_type == "quote" { Section::Cotizaciones } else { Section::Facturas };
        self.go_section(sec, cx);
        self.ed_put_new(doc, cx);
    }

    /// `onSubmit` de `NewProposal`: borrador sin cliente con las líneas de la plantilla y directo al
    /// editor, sin aviso. El título y los bloques de la hoja web llegan con la paridad del `DocEditor`.
    pub fn create_proposal_from_template(&mut self, key: &str, cx: &mut Context<Self>) {
        let mut doc = self.ed_new_doc("proposal");
        schwarck_core::editor::apply_template(&mut doc, key);
        self.go_section(Section::Propuestas, cx);
        self.ed_put_new(doc, cx);
    }

    /// `newDoc(type)` con los ajustes y las formas de cobro de ahora.
    fn ed_new_doc(&self, doc_type: &str) -> serde_json::Value {
        let settings = self.db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default()));
        schwarck_core::editor::new_doc(doc_type, None, &settings, &self.snapshot.pay_templates)
    }

    /// Guarda el borrador recién creado y lo abre en el editor.
    pub(crate) fn ed_put_new(&mut self, doc: serde_json::Value, cx: &mut Context<Self>) {
        match self.db.save_doc_value(&doc) {
            Ok(rec) => {
                self.editing_doc_id = Some(rec.id);
                self.refresh_data();
                cx.notify();
            }
            Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
        }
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

    /// Embudo, Lista o Análisis; se recuerda para la próxima vez.
    pub fn set_leads_view(&mut self, view: usize, cx: &mut Context<Self>) {
        self.leads_view = view;
        self.selected_ids.clear();
        let _ = self.db.set_meta("ui:leads_view:v1", &view.to_string());
        cx.notify();
    }

    pub fn bulk_set_leads_stage(&mut self, ids: Vec<String>, stage: &str, cx: &mut Context<Self>) {
        let mut n = 0usize;
        let mut err: Option<String> = None;
        for id in ids {
            match self.db.set_lead_stage(&id, stage) {
                Ok(Some(_)) => n += 1,
                Ok(None) => {}
                Err(e) => err = Some(e.to_string()),
            }
            self.selected_ids.remove(&id);
        }
        self.lead_row_menu = None;
        let lbl = schwarck_core::models::lead_stage_label(stage);
        match (n, err) {
            (0, Some(e)) => self.push_toast(format!("No se pudo cambiar la etapa: {e}"), Tone::Danger, cx),
            (n, Some(e)) => self.reload(format!("{n} pasados a {lbl}; alguno falló: {e}"), Tone::Warning, cx),
            (0, None) => cx.notify(),
            (n, None) => self.reload(format!("{n} {} a {lbl}", if n == 1 { "lead pasado" } else { "leads pasados" }), Tone::Success, cx),
        }
    }

    pub fn bulk_set_leads_followup_today(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let today = today_iso();
        let mut n = 0usize;
        let mut closed = 0usize;
        let mut err: Option<String> = None;
        for id in ids {
            self.selected_ids.remove(&id);
            // Un lead ganado o perdido ya no tiene seguimiento: se salta.
            if self.snapshot.leads.iter().any(|l| l.id == id && (l.stage == "won" || l.stage == "lost")) {
                closed += 1;
                continue;
            }
            match self.db.set_lead_followup(&id, Some(today.clone()), None) {
                Ok(Some(_)) => n += 1,
                Ok(None) => {}
                Err(e) => err = Some(e.to_string()),
            }
        }
        self.lead_row_menu = None;
        let skipped = if closed > 0 { format!(" ({closed} cerrados se dejaron igual)") } else { String::new() };
        match (n, err) {
            (0, Some(e)) => self.push_toast(format!("No se pudo programar el seguimiento: {e}"), Tone::Danger, cx),
            (0, None) => self.push_toast(format!("Ninguno abierto para programar{skipped}"), Tone::Warning, cx),
            (n, e) => {
                let tail = e.map(|e| format!("; alguno falló: {e}")).unwrap_or_default();
                self.reload(format!("{n} para hoy{skipped}{tail}"), Tone::Accent, cx);
            }
        }
    }

    /// La etapa siguiente de `STAGE_ORDER` (de «Negociación» pasa a «Ganado»).
    pub fn advance_lead_stage(&mut self, lead_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.lead_row_menu = None;
        let Some(cur) = self.snapshot.leads.iter().find(|l| l.id == lead_id).map(|l| l.stage.clone()) else {
            return;
        };
        let idx = schwarck_core::models::OPEN_STAGES.iter().position(|s| *s == cur).unwrap_or(0);
        let next = schwarck_core::models::OPEN_STAGES.get(idx + 1).copied().unwrap_or("won");
        self.request_lead_stage(lead_id, next, window, cx);
    }

    /// `move` del embudo (`Leads.jsx:219-231`): «Perdido» pide el motivo; «Ganado» avisa y abre el
    /// onboarding; el resto cambia la etapa con el aviso «Nombre → Etapa».
    pub fn request_lead_stage(&mut self, lead_id: &str, stage: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.close();
        self.lead_row_menu = None;
        let Some(lead) = self.snapshot.leads.iter().find(|l| l.id == lead_id).cloned() else {
            return;
        };
        if lead.stage == stage {
            cx.notify();
            return;
        }
        if stage == "lost" {
            self.open_lost_dialog(lead_id, window, cx);
            return;
        }
        match self.db.set_lead_stage(lead_id, stage) {
            Ok(Some(_)) => {
                if stage == "won" {
                    self.reload("¡Ganado! Puedes activar cliente, portal y propuesta ahora.", Tone::Default, cx);
                    self.open_lead_onboarding(lead_id, window, cx);
                } else {
                    let label = schwarck_core::models::lead_stage_label(stage);
                    self.reload(format!("{} → {label}", lead.display_name()), Tone::Default, cx);
                }
            }
            Ok(None) => self.reload("Ese lead ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo cambiar la etapa: {e}"), Tone::Danger, cx),
        }
    }

    pub fn open_lost_dialog(&mut self, lead_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.close();
        self.lead_row_menu = None;
        self.active_popover = None;
        self.lost_lead = Some(lead_id.to_string());
        self.lost_reason = 0;
        self.in_lost_other.update(cx, |s, cx| s.set_value("", window, cx));
        self.modal_seq += 1;
        self.active_modal = Some(ModalKind::LostLead);
        cx.notify();
    }

    pub fn pick_lost_reason(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.lost_reason = idx;
        // `TextField autoFocus` de «Otro motivo».
        if schwarck_core::models::LOST_REASONS.get(idx) == Some(&"Otro") {
            self.in_lost_other.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    /// `onContinue` de `LostDialog`: «Otro» pide el texto; si no, se marca con el motivo elegido.
    pub fn confirm_lost_lead(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active_modal != Some(ModalKind::LostLead) {
            return;
        }
        let Some(lead_id) = self.lost_lead.clone() else {
            return;
        };
        let picked = schwarck_core::models::LOST_REASONS.get(self.lost_reason).copied().unwrap_or("Precio");
        let reason = if picked == "Otro" {
            let text = self.in_lost_other.read(cx).value().trim().to_string();
            if text.is_empty() {
                self.push_toast("Cuenta el motivo en pocas palabras.", Tone::Warning, cx);
                return;
            }
            text
        } else {
            picked.to_string()
        };
        let name = self.snapshot.leads.iter().find(|l| l.id == lead_id).map(|l| l.display_name()).unwrap_or_default();
        self.lost_lead = None;
        self.close_modal(cx);
        match self.db.set_lead_stage_with_reason(&lead_id, "lost", &reason) {
            Ok(Some(_)) => self.reload(format!("{name} pasó a «Perdido»"), Tone::Default, cx),
            Ok(None) => self.reload("Ese lead ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo marcar como perdido: {e}"), Tone::Danger, cx),
        }
    }

    /// Abre `LeadOnboardingModal` con los valores iniciales de sus `useState`.
    pub fn open_lead_onboarding(&mut self, lead_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(lead) = self.snapshot.leads.iter().find(|l| l.id == lead_id).cloned() else {
            return;
        };
        self.menu.close();
        self.lead_row_menu = None;
        self.active_popover = None;
        let default_name = if !lead.company.trim().is_empty() {
            lead.company.trim().to_string()
        } else if !lead.name.trim().is_empty() {
            lead.name.trim().to_string()
        } else {
            "Cliente".to_string()
        };
        let cust = lead.converted_customer_id.clone().unwrap_or_default();
        // `hasProposal`: ya hay una propuesta de este lead o de su cliente.
        let has_proposal = self.snapshot.docs.iter().any(|d| d.doc_type == "proposal" && !cust.is_empty() && d.customer_id == cust);
        let project_name = if !lead.interest.trim().is_empty() { lead.interest.trim().to_string() } else { format!("{default_name} · Proyecto") };
        self.in_onb_project.update(cx, |s, cx| s.set_value(project_name, window, cx));
        self.onboarding = Some(LeadOnboarding {
            lead_id: lead_id.to_string(),
            create_project: true,
            create_proposal: !has_proposal,
            template: "blank",
            template_open: false,
            result: None,
        });
        self.modal_seq += 1;
        self.active_modal = Some(ModalKind::LeadOnboarding);
        cx.notify();
    }

    pub fn close_lead_onboarding(&mut self, cx: &mut Context<Self>) {
        self.onboarding = None;
        self.close_modal(cx);
    }

    /// `runWebLeadOnboarding` (pasos 1 a 3): ganado y cliente, proyecto inicial y propuesta borrador.
    pub fn run_lead_onboarding(&mut self, cx: &mut Context<Self>) {
        let Some(onb) = self.onboarding.clone() else {
            return;
        };
        let lead_id = onb.lead_id.clone();
        let Some(lead) = self.snapshot.leads.iter().find(|l| l.id == lead_id).cloned() else {
            return;
        };
        if lead.stage != "won" {
            let _ = self.db.set_lead_stage(&lead_id, "won");
        }
        let Ok(Some((customer, customer_created))) = self.db.lead_to_customer(&lead_id) else {
            self.push_toast("No se pudo completar el onboarding", Tone::Danger, cx);
            return;
        };
        let currency = if !lead.currency.is_empty() { lead.currency.clone() } else if !customer.currency.is_empty() { customer.currency.clone() } else { "USD".into() };
        let mut project_id = None;
        let mut project_name = String::new();
        if onb.create_project {
            let typed = self.in_onb_project.read(cx).value().trim().to_string();
            let name = if !typed.is_empty() {
                typed
            } else if !lead.interest.trim().is_empty() {
                lead.interest.trim().to_string()
            } else {
                format!("{} · Proyecto", if customer.company.is_empty() { &customer.name } else { &customer.company })
            };
            // `{ ...newProject(customer), name, status: 'active', currency, budget, description }`.
            let mut project = schwarck_core::work::new_project(Some(&customer), &self.biz);
            project.name = name.clone();
            project.status = "active".into();
            project.budget = lead.value;
            project.currency = currency.clone();
            project.description = lead.interest.trim().to_string();
            if let Ok(pr) = self.db.save_project(project) {
                let _ = self.db.update_lead(&lead_id, |l| l.log_activity("note", format!("Proyecto inicial creado: {}", pr.name)));
                project_id = Some(pr.id);
                project_name = name;
            }
        }
        let mut proposal_id = None;
        if onb.create_proposal {
            // `applyTemplate` pone el título y los bloques de la hoja; las líneas se cambian por la del lead.
            let (_, _, tpl_title, _) = forms::proposal_template(onb.template);
            let item_title = if !lead.interest.trim().is_empty() {
                lead.interest.trim().to_string()
            } else if !project_name.is_empty() {
                project_name.clone()
            } else {
                format!("Propuesta para {}", if customer.company.is_empty() { &customer.name } else { &customer.company })
            };
            let doc_title = if !lead.interest.trim().is_empty() { lead.interest.trim().to_string() } else if !tpl_title.is_empty() { tpl_title.to_string() } else { item_title.clone() };
            let valid = (chrono::Local::now().date_naive() + chrono::Duration::days(15)).format("%Y-%m-%d").to_string();
            if let Ok(doc) = self.db.save_doc(DocRecord {
                doc_type: "proposal".into(),
                status: "draft".into(),
                customer_id: customer.id.clone(),
                currency: currency.clone(),
                issue_date: today_iso(),
                valid_until: Some(valid),
                title: doc_title,
                customer: Some(schwarck_core::models::DocCustomer::of(&customer)),
                items: vec![DocLineItem {
                    id: schwarck_core::models::gen_crm_id("itm"),
                    name: item_title.clone(),
                    qty: 1.0,
                    price: lead.value,
                    ..Default::default()
                }],
                ..Default::default()
            }) {
                let _ = self.db.update_lead(&lead_id, |l| l.log_activity("note", format!("Propuesta borrador preparada: {item_title}")));
                proposal_id = Some(doc.id);
            }
        }
        if let Some(o) = self.onboarding.as_mut() {
            o.template_open = false;
            o.result = Some(OnboardingResult { customer_id: customer.id.clone(), customer_created, project_id, proposal_id });
        }
        self.reload("¡Cliente activado y listo!", Tone::Success, cx);
    }

    /// «Solo pasar a cliente» (`leadToCustomer`): desde el embudo avisa «ya es cliente» o
    /// «Vinculado a…»; desde la ficha, «ya está en tus clientes» o «ya era cliente: quedó enlazado».
    pub fn lead_only_to_customer(&mut self, lead_id: &str, from_board: bool, cx: &mut Context<Self>) {
        self.menu.close();
        self.lead_row_menu = None;
        match self.db.lead_to_customer(lead_id) {
            Ok(Some((c, created))) => {
                let msg = match (from_board, created) {
                    (true, true) => format!("{} ya es cliente", c.name),
                    (true, false) => format!("Vinculado a {}", c.name),
                    (false, true) => format!("{} ya está en tus clientes", c.name),
                    (false, false) => format!("{} ya era cliente: quedó enlazado", c.name),
                };
                self.reload(msg, if from_board { Tone::Default } else { Tone::Success }, cx);
            }
            Ok(None) => self.reload("Ese lead ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo crear el cliente: {e}"), Tone::Danger, cx),
        }
    }

    /// Cabecera ordenable de la lista de leads: otra columna empieza ascendente; la misma se invierte.
    pub fn toggle_leads_sort(&mut self, col: &'static str, cx: &mut Context<Self>) {
        self.leads_sort = if self.leads_sort.0 == col { (col, self.leads_sort.1.flip()) } else { (col, SortDir::Asc) };
        cx.notify();
    }

    pub fn set_sort_exact(&mut self, col: &'static str, dir: SortDir, cx: &mut Context<Self>) {
        self.grid_sort_col = col;
        self.grid_sort_dir = dir;
        self.active_combobox = None;
        cx.notify();
    }

    pub fn set_doc_tax_rate(&mut self, doc_id: &str, rate: f64, cx: &mut Context<Self>) {
        if let Ok(docs) = self.db.list_docs()
            && let Some(mut d) = docs.into_iter().find(|x| x.id == doc_id)
        {
            d.tax = if rate > 0.0 {
                // Se conserva el nombre que ya tuviera el impuesto (`label`).
                Some(match d.tax.take() {
                    Some(t) => DocTax { rate, ..t },
                    None => DocTax::iva(rate),
                })
            } else {
                None
            };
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
        let mut currencies: std::collections::BTreeSet<String> = Default::default();
        let mut err: Option<String> = None;
        // La forma de cobro predeterminada de «Formas de cobro» (la primera si ninguna lo es).
        let method = {
            let t = self.snapshot.pay_templates.iter().find(|t| t.is_default).or_else(|| self.snapshot.pay_templates.first());
            t.map(|t| if t.method.trim().is_empty() { t.name.trim().to_string() } else { t.method.trim().to_string() })
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| "Sin indicar".to_string())
        };
        for id in ids {
            if let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == id).cloned() {
                let due = doc.totals().due;
                if due > 0.004 {
                    match self.db.record_doc_payment(&id, due, &method) {
                        Ok(Some(_)) => {
                            collected_n += 1;
                            total_paid += due;
                            currencies.insert(if doc.currency.is_empty() { "USD".into() } else { doc.currency.clone() });
                        }
                        Ok(None) => {}
                        Err(e) => err = Some(e.to_string()),
                    }
                }
            }
            self.selected_ids.remove(&id);
        }
        if let Some(e) = err {
            self.push_toast(format!("Algún cobro no se pudo guardar: {e}"), Tone::Danger, cx);
        }
        self.home_bulk_kind = None;
        self.active_combobox = None;
        self.home_context_menu = None;
        if collected_n > 0 {
            self.reload(
                format!(
                    "{collected_n} {}{}",
                    if collected_n == 1 { "factura cobrada" } else { "facturas cobradas" },
                    match currencies.iter().next() {
                        Some(cur) if currencies.len() == 1 => format!(" ({})", schwarck_core::models::money(total_paid, cur)),
                        _ => String::new(),
                    }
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
            // `Tareas.jsx`: «Prioridad media».
            let label = forms::task_priority_label(priority).map(|l| l.to_lowercase()).unwrap_or_else(|| "quitada".into());
            self.reload(format!("Prioridad {label}"), Tone::Accent, cx);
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

    pub fn open_edit_customer(&mut self, customer_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.snapshot.customers.iter().find(|x| x.id == customer_id).cloned() else {
            return;
        };
        self.open_customer_modal(Some(&c), window, cx);
    }

    pub fn open_edit_catalog(&mut self, item_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(it) = self.snapshot.catalog.iter().find(|x| x.id == item_id).cloned() else {
            return;
        };
        self.editing_catalog_id = Some(it.id.clone());
        let values = BTreeMap::from([
            ("name", it.name),
            ("description", it.description),
            ("price", forms::amount_text_es(it.price)),
            ("currency", if it.currency.is_empty() { "USD".to_string() } else { it.currency }),
            ("image", it.image),
            ("category", it.category),
            ("unit", it.unit),
            ("taxed", if it.taxed { "1".into() } else { String::new() }),
            ("__tax", self.tax_label()),
        ]);
        self.prefill_form(ModalKind::EditCatalogItem, values, window, cx);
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
            self.reload(format!("Fuente actualizada a {}", forms::lead_source_label(source)), Tone::Accent, cx);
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

    /// «CSV» de la barra de selección (leads o documentos): el archivo en Descargas, como «Exportar»
    /// de Clientes, y además copiado.
    pub fn export_selected_csv(&mut self, table: &'static str, cx: &mut Context<Self>) {
        use schwarck_core::models::{csv_text, js_number, lead_stage_label};
        let head = |cols: &[&str]| cols.iter().map(|c| c.to_string()).collect::<Vec<String>>();
        let (stem, rows): (&str, Vec<Vec<String>>) = if table == "crm_leads" {
            let mut rows = vec![head(&["Nombre", "Empresa", "Correo", "Teléfono", "Interés", "Etapa", "Fuente", "Valor", "Siguiente paso", "Fecha"])];
            for l in self.snapshot.leads.iter().filter(|l| self.selected_ids.contains(&l.id)) {
                rows.push(vec![
                    l.name.clone(),
                    l.company.clone(),
                    l.email.clone(),
                    l.phone.clone(),
                    l.interest.clone(),
                    lead_stage_label(&l.stage).to_string(),
                    forms::lead_source_label(&l.source).to_string(),
                    js_number(l.value),
                    l.next_note.clone(),
                    l.next_at.clone().unwrap_or_default(),
                ]);
            }
            ("leads", rows)
        } else {
            let mut rows = vec![head(&["Número", "Tipo", "Cliente", "Fecha", "Moneda", "Total", "Por cobrar", "Estado"])];
            for d in self.snapshot.docs.iter().filter(|d| self.selected_ids.contains(&d.id)) {
                let t = d.totals();
                rows.push(vec![
                    d.number.clone(),
                    d.type_label().to_string(),
                    d.customer_name(&self.snapshot.customers),
                    d.issue_date.clone(),
                    d.currency.clone(),
                    js_number(t.total),
                    js_number(t.due),
                    forms::doc_status(&d.computed_status()).0.to_string(),
                ]);
            }
            ("documentos", rows)
        };
        let n = rows.len().saturating_sub(1);
        if n == 0 {
            return self.push_toast("No hay nada seleccionado", Tone::Warning, cx);
        }
        let csv = csv_text(&rows);
        let dir = schwarck_core::downloads_dir();
        let base = format!("{stem}-{}", forms::local_today());
        let mut path = dir.join(format!("{base}.csv"));
        let mut k = 1;
        while path.exists() {
            path = dir.join(format!("{base} ({k}).csv"));
            k += 1;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(csv.clone()));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, csv)) {
            Ok(()) => {
                self.keep_export("export", &path, None, cx);
                let name = path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string();
                self.push_toast(format!("{n} en Descargas ({name}) y copiados"), Tone::Success, cx);
            }
            Err(e) => self.push_toast(format!("Copiados, pero no se pudo guardar el archivo: {e}"), Tone::Warning, cx),
        }
    }

    /// Resultados del buscador, en el orden de la web: secciones (con su zona) y, si hay texto,
    /// clientes, leads, documentos, proyectos, tareas y páginas. Como mucho 40.
    fn palette_results(&self, q: &str) -> Vec<PaletteHit> {
        let t = forms::plain(q.trim());
        let hit = |s: &str| t.is_empty() || forms::plain(s).contains(&t);
        let mut out: Vec<PaletteHit> = Vec::new();
        for area in Area::ALL {
            for &sec in area.sections() {
                if hit(&format!("{} {}", sec.label(), area.label())) {
                    out.push(PaletteHit { id: format!("s-{}", sec.label()), label: sec.label().into(), sub: format!("Sección · {}", area.label()), target: PaletteTarget::Section(sec) });
                }
            }
        }
        if !t.is_empty() {
            let snap = &self.snapshot;
            for c in &snap.customers {
                if hit(&format!("{} {} {}", c.name, c.company, c.email)) {
                    out.push(PaletteHit { id: format!("c-{}", c.id), label: c.name.clone(), sub: "Cliente".into(), target: PaletteTarget::Customer(c.id.clone()) });
                }
            }
            for l in &snap.leads {
                if hit(&format!("{} {} {}", l.name, l.company, l.interest)) {
                    let name = [l.name.trim(), l.company.trim()].into_iter().find(|s| !s.is_empty()).unwrap_or("Sin nombre");
                    out.push(PaletteHit { id: format!("l-{}", l.id), label: name.into(), sub: "Lead".into(), target: PaletteTarget::Lead(l.id.clone()) });
                }
            }
            for d in &snap.docs {
                let customer = snap
                    .customers
                    .iter()
                    .find(|c| c.id == d.customer_id)
                    .map(|c| if c.name.trim().is_empty() { c.company.clone() } else { c.name.clone() })
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| "Sin cliente".into());
                if hit(&format!("{} {} {}", d.number, customer, d.title)) {
                    let (word, sec) = match d.doc_type.as_str() {
                        "quote" => ("Cotización", Section::Cotizaciones),
                        "proposal" => ("Propuesta", Section::Propuestas),
                        "receipt" => ("Recibo", Section::Facturas),
                        _ => ("Factura", Section::Facturas),
                    };
                    let number = if d.number.trim().is_empty() { "(borrador)" } else { d.number.as_str() };
                    out.push(PaletteHit { id: format!("d-{}", d.id), label: format!("{word} {number}"), sub: customer, target: PaletteTarget::Doc(sec, d.id.clone()) });
                }
            }
            let work = self.work();
            for pr in &snap.projects {
                if hit(&format!("{} {}", pr.name, pr.code)) {
                    let name = if pr.name.trim().is_empty() { "Proyecto" } else { pr.name.as_str() };
                    let sub = if pr.code.trim().is_empty() { "Proyecto".to_string() } else { format!("Proyecto · {}", pr.code) };
                    out.push(PaletteHit { id: format!("p-{}", pr.id), label: name.into(), sub, target: PaletteTarget::Project(pr.id.clone()) });
                }
            }
            for k in &snap.tasks {
                let key = work.task_key(k);
                if hit(&format!("{} {}", k.title, key)) {
                    let title = if k.title.trim().is_empty() { "Sin título" } else { k.title.as_str() };
                    let sub = if key.is_empty() { "Tarea".to_string() } else { format!("Tarea · {key}") };
                    out.push(PaletteHit { id: format!("t-{}", k.id), label: title.into(), sub, target: PaletteTarget::Task(k.id.clone()) });
                }
            }
            for g in &snap.pages {
                if hit(&g.title) {
                    let title = if g.title.trim().is_empty() { "Sin título" } else { g.title.as_str() };
                    out.push(PaletteHit { id: format!("g-{}", g.id), label: title.into(), sub: "Página".into(), target: PaletteTarget::Page(g.id.clone()) });
                }
            }
        }
        // Espacios: cambiar el que se ve sin ir a la isla.
        if !self.spaces.is_empty() {
            if self.space_filter != SpaceFilter::All && hit("ver todos los espacios todo") {
                out.push(PaletteHit { id: "sp-all".into(), label: "Ver todos los espacios".into(), sub: "Espacio".into(), target: PaletteTarget::Space(SpaceFilter::All) });
            }
            for sp in &self.spaces {
                let f = SpaceFilter::One(sp.id.clone());
                if f != self.space_filter && hit(&format!("ver espacio {} {}", sp.name, sp.key)) {
                    out.push(PaletteHit { id: format!("sp-{}", sp.id), label: format!("Ver {}", sp.name), sub: format!("Espacio · {}", sp.key), target: PaletteTarget::Space(f) });
                }
            }
        }
        // Acciones: crear cualquier cosa, sincronizar, el temporizador y el tema.
        for &(key, zone, lbl, _ico, _kind) in CREATE_ACTIONS {
            if hit(&format!("{lbl} crear {zone}")) {
                out.push(PaletteHit { id: format!("a-{key}"), label: lbl.into(), sub: format!("Crear · {zone}"), target: PaletteTarget::Create(key) });
            }
        }
        let timer_label = if self.running_entry().is_some() { "Parar el temporizador" } else { "Iniciar el temporizador" };
        let theme_label = if self.theme.is_dark() { "Cambiar a tema claro" } else { "Cambiar a tema oscuro" };
        for (cmd, lbl, extra) in [
            (PaletteCommand::Sync, "Sincronizar ahora", "sync subir bajar actualizar"),
            (PaletteCommand::Timer, timer_label, "cronometro horas pausar"),
            (PaletteCommand::Theme, theme_label, "tema oscuro claro modo"),
            (PaletteCommand::WeekHours(0), "Copiar horas de esta semana", "resumen informe semanal reporte"),
            (PaletteCommand::WeekHours(-7), "Copiar horas de la semana pasada", "resumen informe semanal reporte anterior"),
            (PaletteCommand::MonthHours(0), "Copiar horas de este mes", "resumen informe mensual reporte cobrar"),
            (PaletteCommand::MonthHours(-1), "Copiar horas del mes pasado", "resumen informe mensual reporte anterior cobrar"),
            (PaletteCommand::MonthClose(0), "Copiar cierre de este mes", "resumen dinero cobrado gastado facturado neto espacios"),
            (PaletteCommand::MonthClose(-1), "Copiar cierre del mes pasado", "resumen dinero cobrado gastado facturado neto espacios anterior"),
        ] {
            if hit(&format!("{lbl} {extra}")) {
                out.push(PaletteHit { id: format!("x-{lbl}"), label: lbl.into(), sub: "Acción".into(), target: PaletteTarget::Command(cmd) });
            }
        }
        out.truncate(40);
        out
    }

    /// `onAction` del `ListBox`: cierra, vacía la búsqueda y abre el destino.
    fn palette_go(&mut self, target: PaletteTarget, window: &mut Window, cx: &mut Context<Self>) {
        self.close_modal(cx);
        self.in_1.update(cx, |s, cx| s.set_value("", window, cx));
        match target {
            PaletteTarget::Section(sec) => self.go_section(sec, cx),
            PaletteTarget::Customer(id) => self.open_customer(&id, cx),
            PaletteTarget::Lead(id) => {
                self.go_section(Section::Leads, cx);
                self.open_lead(&id, window, cx);
            }
            PaletteTarget::Doc(_, id) => self.open_doc(&id, cx),
            PaletteTarget::Project(id) => {
                self.go_section(Section::Proyectos, cx);
                self.open_project(&id, cx);
            }
            PaletteTarget::Task(id) => {
                self.go_section(Section::Tareas, cx);
                self.open_task_page(&id, cx);
            }
            PaletteTarget::Page(id) => {
                self.go_section(Section::Paginas, cx);
                self.open_page(&id, cx);
            }
            PaletteTarget::Create(key) => {
                if let Some((_, _, kind)) = find_create_action(key) {
                    self.trigger_create_action(key, kind, window, cx);
                }
            }
            PaletteTarget::Space(f) => self.set_space_filter(f, cx),
            PaletteTarget::Command(PaletteCommand::Sync) => self.trigger_sync(cx),
            PaletteTarget::Command(PaletteCommand::WeekHours(offset)) => self.copy_week_report(offset, cx),
            PaletteTarget::Command(PaletteCommand::MonthHours(offset)) => self.copy_month_report(offset, cx),
            PaletteTarget::Command(PaletteCommand::MonthClose(offset)) => self.copy_month_close(offset, cx),
            PaletteTarget::Command(PaletteCommand::Timer) => self.toggle_timer(cx),
            PaletteTarget::Command(PaletteCommand::Theme) => {
                let next = if self.theme.is_dark() { AppTheme::Light } else { AppTheme::Dark };
                self.set_theme(next, window, cx);
            }
        }
    }

    /// Flechas e Intro en el buscador: mueven la fila elegida y la abren.
    fn palette_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let q = self.in_1.read(cx).value().to_string();
        let hits = self.palette_results(&q);
        if hits.is_empty() {
            return false;
        }
        let last = hits.len() - 1;
        match key {
            "down" => self.palette_sel = if self.palette_sel >= last { 0 } else { self.palette_sel + 1 },
            "up" => self.palette_sel = if self.palette_sel == 0 { last } else { self.palette_sel - 1 },
            "enter" => {
                let target = hits[self.palette_sel.min(last)].target.clone();
                self.palette_go(target, window, cx);
            }
            _ => return false,
        }
        self.palette_scroll.scroll_to_item(self.palette_sel.min(last));
        cx.notify();
        true
    }

    /// Baja las fotos de las líneas, el logo del negocio y la firma dibujada de un documento que no estén en este equipo.
    pub(crate) fn fetch_line_photos(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        let mut uris: Vec<String> = self
            .snapshot
            .docs
            .iter()
            .filter(|d| d.id == doc_id)
            .flat_map(|d| d.items.iter().map(|it| it.image().to_string()))
            .filter(|u| !u.is_empty())
            .collect();
        if let Some(d) = self.snapshot.docs.iter().find(|d| d.id == doc_id)
            && let Some(sig) = d.pub_signature_uri()
            && !uris.contains(&sig)
        {
            uris.push(sig);
        }
        let logo = schwarck_core::negocio::text(&self.biz, "logo");
        if logo.starts_with("storage://") && !uris.contains(&logo) {
            uris.push(logo);
        }
        if !uris.is_empty() {
            self.fetch_local_copies(uris, cx);
        }
    }

    pub fn open_doc_editor(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        let has_share = self.snapshot.docs.iter().find(|d| d.id == doc_id).is_some_and(DocRecord::has_share);
        self.editing_doc_id = Some(doc_id.to_string());
        self.doc_edit.menu = None;
        self.doc_edit.pick = None;
        self.selected_ids.clear();
        self.reset_main_scroll();
        self.nav_seq += 1;
        if has_share {
            self.sync_quiet_if_stale(8_000, cx);
        }
        cx.notify();
    }

    pub fn duplicate_doc(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        match self.db.duplicate_doc(doc_id) {
            Ok(Some(dup)) => {
                self.editing_doc_id = Some(dup.id);
                self.reload("Copia creada como borrador", Tone::Success, cx);
            }
            Ok(None) => self.push_toast("Ese documento ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo duplicar: {e}"), Tone::Danger, cx),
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
        if self.mk_confirm(&req, cx) {
            return;
        }
        // «Eliminar página»: con sus subpáginas; se vuelve a la madre (o a la lista).
        if req.table == "crm_pages" {
            if let Some(id) = req.ids.first() {
                self.page_delete_now(id, cx);
            }
            return;
        }
        // Portal de clientes: borrar un portal, quitar a alguien, contraseña nueva o borrar una cuenta.
        if self.portal_confirmed(req.table, &req.ids, cx) {
            return;
        }
        // Espacios: quitar uno vacío.
        if req.table == schwarck_core::spaces::SPACES_TABLE {
            if let Some(id) = req.ids.first() {
                self.space_delete_now(id, cx);
            }
            return;
        }
        // Conexiones: dejar de intentar lo que el servidor no acepta.
        if req.table == "__sync_rejected__" {
            self.sync_discard_now(cx);
            return;
        }
        // Conexiones: revocar una llave de la API.
        if req.table == "__api_key__" {
            if let Some(id) = req.ids.first().cloned() {
                self.api_key_revoke(id, cx);
            }
            return;
        }
        // Mi negocio: quitar un documento de marca.
        if self.neg_confirmed(req.table, &req.ids, cx) {
            return;
        }
        // Biblioteca: quitar una sección o un bloque guardado.
        if self.lib_confirmed(req.table, &req.ids, cx) {
            return;
        }
        // Copia de seguridad: restaurar.
        if self.bk_confirmed(req.table, cx) {
            return;
        }
        // «Descartar» el temporizador: lo contado no se guarda.
        if req.table == "__timer__" {
            let _ = self.db.discard_timer();
            self.refresh_data();
            cx.notify();
            return;
        }
        // Gastos: desde `ExpenseForm` se cierra sin aviso; desde la barra, «Gasto borrado.».
        if req.table == "crm_expenses" {
            self.expenses_delete_now(&req.ids, req.close_editor, cx);
            return;
        }
        // Horas: «Borrado.» / «3 borrados.» y se suelta lo marcado.
        if req.table == "crm_time_entries" {
            let n = req.ids.len();
            for id in &req.ids {
                let _ = self.db.delete_crm_local("crm_time_entries", id);
            }
            self.selected_ids.clear();
            self.refresh_data();
            self.push_toast(if n == 1 { "Borrado.".to_string() } else { format!("{n} borrados.") }, Tone::Default, cx);
            return;
        }
        // `removeTask`: con sus subtareas; sus horas se quedan sin tarea. Desde la ficha se vuelve a
        // la lista sin aviso; desde la lista o el tablero, «Tarea eliminada».
        if req.table == "crm_tasks" {
            let n = req.ids.len();
            for id in &req.ids {
                let _ = self.db.remove_task(id);
                self.selected_ids.remove(id);
            }
            if req.close_editor {
                self.task_page = None;
                self.reset_main_scroll();
            }
            self.refresh_data();
            if req.close_editor {
                cx.notify();
            } else {
                self.push_toast(if n == 1 { "Tarea eliminada".to_string() } else { format!("{n} tareas eliminadas") }, Tone::Default, cx);
            }
            return;
        }
        if req.table == "crm_projects" {
            for id in &req.ids {
                let _ = self.db.remove_project(id);
            }
            if self.project_page.as_ref().is_some_and(|id| req.ids.contains(id)) {
                self.project_page = None;
            }
            self.refresh_data();
            cx.notify();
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
        if req.table == "crm_leads" && self.lead_detail.as_ref().is_some_and(|d| req.ids.contains(&d.id)) {
            self.lead_detail = None;
        }
        // La ficha borrada vuelve a la lista (`go('#/clientes')`) con «Cliente eliminado».
        let from_customer_page = req.table == "crm_customers" && self.customer_page.as_ref().is_some_and(|id| req.ids.contains(id));
        if from_customer_page {
            self.customer_page = None;
        }
        self.active_drawer = None;
        self.reload(
            if from_customer_page {
                "Cliente eliminado".into()
            } else if n == 1 {
                "Registro eliminado".into()
            } else {
                format!("{n} registros eliminados")
            },
            Tone::Default,
            cx,
        );
    }

    /* ── Acciones estándar de app ────────────────────────────────────────── */

    /// Cambia el espacio que se ve (Todos, GTC, PBR, FFH, TSM o Estudio) y lo recuerda.
    pub fn set_space_filter(&mut self, f: SpaceFilter, cx: &mut Context<Self>) {
        self.active_popover = None;
        if f != self.space_filter {
            let _ = self.db.save_space_filter(&f);
            self.space_filter = f;
            self.selected_ids.clear();
            self.refresh_data();
        }
        cx.notify();
    }

    /// Un aviso de la isla: abre lo que lo provocó.
    pub fn open_notification(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.active_popover = None;
        let (kind, rest) = id.split_once(':').unwrap_or((id, ""));
        match kind {
            "doc-overdue" | "doc-due" => self.open_doc(rest, cx),
            "lead-hot" => {
                self.go_section(Section::Leads, cx);
                self.open_lead(rest, window, cx);
            }
            "task-high" => self.open_task_page(rest, cx),
            "hours-unbilled" => self.go_section(Section::Horas, cx),
            "cmp-active" => {
                self.go_section(Section::Marketing, cx);
                self.mk_go_view("campanas", cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Descarta un aviso (no vuelve a salir).
    pub fn dismiss_notification(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Err(e) = self.db.dismiss_notification(id) {
            self.push_toast(format!("No se pudo descartar: {e}"), Tone::Danger, cx);
        }
        self.notifications.retain(|n| n.id != id);
        cx.notify();
    }

    /// El espacio que se ve, o `None` con «Todos».
    pub fn current_space(&self) -> Option<&Space> {
        match &self.space_filter {
            SpaceFilter::All => None,
            SpaceFilter::One(id) => self.spaces.iter().find(|s| &s.id == id),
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
        let _ = self.db.set_meta("ui:theme:v1", if next.is_dark() { "dark" } else { "light" });
        ComponentTheme::change(
            if next.is_dark() { ComponentThemeMode::Dark } else { ComponentThemeMode::Light },
            Some(window),
            cx,
        );
        sync_field_colors(next.palette(), cx);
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
        self.page_scope_customer = None;
        self.page_scope_project = None;
        if kind == ModalKind::NewProject {
            self.open_project_wizard(window, cx);
            return;
        }
        // `PayForm` (Formas de cobro), también desde el editor de documentos.
        if kind == ModalKind::NewPayTemplate {
            self.pay_open(None, window, cx);
            return;
        }
        // `#/horas/nueva`: «Registrar horas» (`EntryForm`) encima de Horas.
        if kind == ModalKind::HoursEntry {
            if self.active_section != Section::Horas {
                self.go_section(Section::Horas, cx);
            }
            self.open_hours_form(None, None, None, window, cx);
            return;
        }
        // `createPage()`: la página se crea al momento (en blanco) y se abre.
        if kind == ModalKind::NewPage {
            let scope = schwarck_core::pages::PageScope {
                customer_id: self.page_scope_customer.take().unwrap_or_default(),
                project_id: self.page_scope_project.take().unwrap_or_default(),
                ..Default::default()
            };
            self.create_page_now(&scope, "blank", cx);
            return;
        }
        // `#/tareas/nueva`: asistente flotante paso a paso para crear una tarea.
        if kind == ModalKind::NewTask {
            self.open_task_wizard(None, "todo", window, cx);
            return;
        }
        if let ModalKind::NewDoc(doc_type) = kind {
            self.create_and_edit_doc(doc_type, cx);
            return;
        }
        // `#/marketing/nueva`: Marketing con la publicación nueva abierta.
        if kind == ModalKind::NewPost {
            if self.active_section != Section::Marketing {
                self.go_section(Section::Marketing, cx);
            }
            self.mk_new_post(None, None, None, None, cx);
            return;
        }
        if kind == ModalKind::NewCampaign {
            if self.active_section != Section::Marketing {
                self.go_section(Section::Marketing, cx);
            }
            self.mk_open_campaign_form(None, window, cx);
            return;
        }
        // `#/gastos/nuevo`: Gastos con `ExpenseForm` abierto encima.
        if kind == ModalKind::NewExpense {
            if self.active_section != Section::Gastos || self.gastos_categories {
                self.go_section(Section::Gastos, cx);
            }
            self.open_expense(None, window, cx);
            return;
        }
        if kind == ModalKind::NewCustomer {
            self.open_customer_modal(None, window, cx);
            return;
        }
        if !Self::is_form_modal(kind) {
            if kind == ModalKind::CommandPalette {
                self.palette_sel = 0;
                self.in_1.update(cx, |s, cx| {
                    s.set_value("", window, cx);
                    s.focus(window, cx);
                });
            }
            self.modal_seq += 1;
            self.active_modal = Some(kind);
            cx.notify();
            return;
        }
        // Lo que trae cada formulario nuevo en la web (`newProject`, `newCampaign`, `PayForm`…).
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        match kind {
            ModalKind::Login => {
                v.insert("email", self.session_email.clone().unwrap_or_default());
            }
            ModalKind::NewCustomer => {
                v.insert("currency", "USD".into());
            }
            ModalKind::NewLead => {
                v.insert("source", "instagram".into());
            }
            ModalKind::NewCatalogItem => {
                v.insert("price", "0".into());
                v.insert("currency", "USD".into());
                v.insert("unit", String::new());
                v.insert("__tax", self.tax_label());
            }
            ModalKind::NewTask => {
                v.insert("priority", "medium".into());
            }
            ModalKind::AddDocLine => {
                v.insert("qty", "1".into());
                v.insert("price", "0".into());
            }
            ModalKind::SetBcvRate => {
                v.insert("rate", forms::amount_text_es(self.bcv_rate));
            }
            _ => {}
        }
        self.prefill_form(kind, v, window, cx);
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        // `CustomerForm` abierto desde el asistente: al cerrarse queda el asistente como estaba.
        if self.active_modal == Some(ModalKind::NewCustomer)
            && let Some(w) = self.project_wizard.as_mut()
            && w.customer_open
        {
            w.customer_open = false;
            self.customer_modal = None;
            self.form_values = std::mem::take(&mut w.stash);
            self.form_errors.clear();
            self.form_error = None;
            self.form_open_select = None;
            self.form_open_date = None;
            self.active_modal = Some(ModalKind::NewProject);
            cx.notify();
            return;
        }
        self.active_modal = None;
        self.customer_modal = None;
        self.project_wizard = None;
        self.hours_form = None;
        self.doc_edit.after_form = None;
        self.form_open_select = None;
        self.form_open_date = None;
        cx.notify();
    }

    /// `onSubmit` de cada formulario: obligatorios (`FieldError` o el párrafo general), reglas
    /// propias (importe > 0, tasa > 0) y guardado. Desde Inicio nunca se cambia de pantalla.
    pub fn submit_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.active_modal else {
            return;
        };
        if matches!(kind, ModalKind::NewCustomer | ModalKind::EditCustomer) && self.customer_modal.is_some() {
            self.submit_customer_modal(cx);
            return;
        }
        if !Self::is_form_modal(kind) {
            self.close_modal(cx);
            return;
        }
        let spec = forms::form_spec(kind, Self::form_editing(kind), &self.form_values);
        let v = self.collect_form(&spec, cx);
        let text = |k: &str| v.get(k).cloned().unwrap_or_default();
        let amount = |k: &str| forms::parse_amount_es(&text(k)).unwrap_or(0.0);
        let cur = |k: &str| Some(text(k)).filter(|c| !c.is_empty()).unwrap_or_else(|| "USD".to_string());
        self.form_open_select = None;
        self.form_open_date = None;
        self.form_errors.clear();
        self.form_error = None;
        for f in &spec.fields {
            if f.required && text(f.key).is_empty() {
                if spec.inline_errors {
                    self.form_errors.insert(f.key, f.missing.clone());
                } else {
                    self.form_errors.insert(f.key, SharedString::default());
                    // Sin mensaje propio, React Aria solo marca el campo (`isRequired` nativo).
                    self.form_error = (!f.missing.is_empty()).then(|| f.missing.clone());
                    break;
                }
            }
        }
        if self.form_errors.is_empty() {
            match kind {
                ModalKind::SetBcvRate if amount("rate") <= 0.0 => {
                    self.form_errors.insert("rate", "Escribe una tasa mayor que cero.".into());
                }
                _ => {}
            }
        }
        if !self.form_errors.is_empty() {
            if let Some(first) = spec.fields.iter().map(|f| f.key).find(|k| self.form_errors.contains_key(k)) {
                self.focus_form_field(first, window, cx);
            }
            cx.notify();
            return;
        }
        // Un formulario abierto desde el editor vuelve a él (`onSaved` / `then`) y no cambia de pantalla.
        let after = self.doc_edit.after_form.take();
        let from_home = self.active_section == Section::Resumen || after.is_some();

        match kind {
            ModalKind::Login => {
                let email = text("email");
                let pass = text("password");
                let db = self.db.clone();
                self.close_modal(cx);
                self.syncing = true;
                self.push_toast("Entrando…", Tone::Default, cx);
                // En otro hilo, como «Sincronizar»: la ventana no se queda congelada mientras entra.
                let job = cx.background_executor().spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
                    rt.block_on(async move {
                        let mut client = schwarck_core::sync::SupabaseClient::for_schwarck(DEFAULT_SUPABASE_KEY);
                        let session = client.sign_in_password(&email, &pass).await.map_err(|e| e.to_string())?;
                        db.save_auth_session(&session).map_err(|e| e.to_string())?;
                        let who = session.user_email.clone().unwrap_or(email);
                        // La contraseña ya valió: un fallo al sincronizar no deshace la entrada.
                        let synced = client.sync_crm(&db).await.map(|rep| (rep.pushed, rep.pulled)).map_err(|e| e.to_string());
                        Ok::<(String, Result<(usize, usize), String>), String>((who, synced))
                    })
                });
                cx.spawn(async move |weak, cx| {
                    let res = job.await;
                    let _ = weak.update(cx, |this, cx| {
                        this.syncing = false;
                        match res {
                            Ok((who, synced)) => {
                                this.sync_signed_in(synced.is_ok());
                                match synced {
                                    Ok((up, down)) => this.reload(format!("Conectado ({who}) · Sync {up}↑ / {down}↓"), Tone::Success, cx),
                                    Err(e) => this.reload(format!("Has entrado como {who}, pero la sincronización falló: {e}"), Tone::Warning, cx),
                                }
                                // En Portal de clientes, la entrada se mira de nuevo con la cuenta recién puesta.
                                if this.active_section == Section::Portal {
                                    this.portal.conn = portal_view::Conn::Checking;
                                    this.portal_refresh(cx);
                                }
                            }
                            Err(e) => this.reload(format!("Error de acceso: {e}"), Tone::Danger, cx),
                        }
                    });
                })
                .detach();
            }
            ModalKind::NewCustomer | ModalKind::EditCustomer => {
                let editing = kind == ModalKind::EditCustomer;
                let mut c = if editing {
                    let found = self
                        .editing_customer_id
                        .as_ref()
                        .and_then(|id| self.snapshot.customers.iter().find(|x| &x.id == id))
                        .cloned();
                    let Some(c) = found else {
                        self.close_modal(cx);
                        return;
                    };
                    c
                } else {
                    Customer::default()
                };
                c.name = text("name");
                c.company = text("company");
                c.email = text("email");
                c.phone = text("phone");
                c.website = text("website");
                c.tax_id = text("tax_id");
                c.address = text("address");
                c.currency = cur("currency");
                c.notes = text("notes");
                let name = c.name.clone();
                let saved = self.db.save_customer(c);
                self.editing_customer_id = None;
                let from_wizard = !editing && self.project_wizard.as_ref().is_some_and(|w| w.customer_open);
                self.close_modal(cx);
                // «Cliente nuevo» del asistente: queda elegido y trae su moneda (`onSaved` de `NuevoProyecto`).
                if from_wizard && let Ok(c) = &saved {
                    if let Some(w) = self.project_wizard.as_mut() {
                        w.customer_id = c.id.clone();
                        w.error = None;
                    }
                    if !c.currency.is_empty() {
                        self.form_values.insert("currency", c.currency.clone());
                    }
                }
                // `onSaved={(c) => go('#/clientes/<id>')}`: el cliente nuevo abre su ficha (desde Inicio no se navega).
                if !editing
                    && !from_home
                    && !from_wizard
                    && let Ok(c) = &saved
                {
                    self.open_customer(&c.id, cx);
                }
                if after == Some(doc_editor::AfterForm::Customer)
                    && let Ok(c) = &saved
                {
                    self.ed_after_customer(c, cx);
                }
                self.reload(if editing { "Cliente guardado".to_string() } else { format!("{name} ya está en tus clientes") }, Tone::Success, cx);
            }
            ModalKind::NewLead => {
                // `newLead` (`negocio-leads.js`): primer contacto hoy, sin probabilidad y la fuente elegida.
                let today = forms::local_today();
                let mut lead = Lead {
                    name: text("name"),
                    interest: text("interest"),
                    source: Some(text("source")).filter(|s| !s.is_empty()).unwrap_or_else(|| "instagram".into()),
                    stage: "new".into(),
                    currency: "USD".into(),
                    created_on: today.clone(),
                    next_at: Some(today),
                    next_note: "Primer contacto".into(),
                    probability: None,
                    stage_at: schwarck_core::models::now_iso(),
                    ..Default::default()
                };
                self.stamp_space(&mut lead);
                let saved = self.db.save_lead(lead);
                self.close_modal(cx);
                if from_home {
                    self.reload("Lead creado", Tone::Success, cx);
                } else {
                    // Como `go('#/leads/<id>')`: se abre su ficha, sin aviso.
                    if self.active_section != Section::Leads {
                        self.go_section(Section::Leads, cx);
                    }
                    self.refresh_data();
                    if let Ok(l) = saved {
                        self.open_lead(&l.id, window, cx);
                    }
                    cx.notify();
                }
            }
            ModalKind::NewCatalogItem | ModalKind::EditCatalogItem => {
                let editing = kind == ModalKind::EditCatalogItem;
                let mut it = if editing {
                    let found = self
                        .editing_catalog_id
                        .as_ref()
                        .and_then(|id| self.snapshot.catalog.iter().find(|x| &x.id == id))
                        .cloned();
                    let Some(it) = found else {
                        self.close_modal(cx);
                        return;
                    };
                    it
                } else {
                    CatalogItem::default()
                };
                it.name = text("name");
                it.description = text("description");
                it.price = amount("price");
                it.currency = cur("currency");
                it.image = text("image");
                it.category = text("category");
                it.unit = text("unit");
                it.taxed = !text("taxed").is_empty();
                let name = it.name.clone();
                let saved = self.db.save_catalog_item(it);
                if let Err(e) = &saved {
                    // El formulario sigue abierto con lo escrito para intentarlo otra vez.
                    self.push_toast(format!("No se pudo guardar el servicio: {e}"), Tone::Danger, cx);
                    return;
                }
                self.editing_catalog_id = None;
                self.close_modal(cx);
                if after == Some(doc_editor::AfterForm::CatalogAdd)
                    && let Ok(item) = saved
                {
                    self.ed_add_item(Some(item), cx);
                }
                if !editing && !from_home && self.active_section != Section::Catalogo {
                    self.go_section(Section::Catalogo, cx);
                }
                self.reload(if editing { "Servicio guardado".to_string() } else { format!("{name} está en el catálogo") }, Tone::Success, cx);
            }
            ModalKind::EditProject => self.submit_edit_project(&v, cx),
            ModalKind::NewSpace | ModalKind::EditSpace | ModalKind::MoveSpace => self.space_submit(kind, &v, cx),
            ModalKind::BillHours => self.submit_bill_hours(&v, cx),
            ModalKind::NewTask => {
                let mut task = self.work().new_task(&text("project"), "todo", "");
                task.title = text("title");
                task.priority = text("priority");
                task.due_date = text("due");
                let _ = self.db.save_task(task);
                self.close_modal(cx);
                if !from_home && self.active_section != Section::Tareas {
                    self.go_section(Section::Tareas, cx);
                }
                self.reload("Tarea creada", Tone::Success, cx);
            }
            ModalKind::NewDoc(doc_type) => {
                self.close_modal(cx);
                self.create_and_edit_doc(doc_type, cx);
            }
            ModalKind::AddDocLine => {
                if let Some(doc_id) = self.editing_doc_id.clone() {
                    let qty = amount("qty");
                    let _ = self.db.add_doc_line_item(
                        &doc_id,
                        DocLineItem {
                            id: schwarck_core::models::gen_crm_id("itm"),
                            name: text("description"),
                            qty: if qty > 0.0 { qty } else { 1.0 },
                            price: amount("price"),
                            ..Default::default()
                        },
                    );
                }
                self.close_modal(cx);
                self.reload("Línea añadida", Tone::Success, cx);
            }
            ModalKind::NewExpense | ModalKind::EditExpense => {
                self.submit_expense(&v, cx);
            }
            ModalKind::RecatExpenses => self.submit_recat(&v, cx),
            ModalKind::NewCampaign | ModalKind::EditCampaign => self.submit_campaign(&v, cx),
            ModalKind::NewAd | ModalKind::EditAd => self.submit_ad(&v, cx),
            ModalKind::PortalItem(f) => self.pc_submit(f, &v, window, cx),
            ModalKind::NewApiKey => self.submit_api_key(&v, cx),
            ModalKind::AddBrandAsset => self.submit_brand_asset(&v, cx),
            ModalKind::AddBrandSvg => self.submit_brand_svg(&v, cx),
            ModalKind::NewPage => {
                let scope = self.page_scope_customer.take();
                let scope_project = self.page_scope_project.take();
                let _ = self.db.save_page(Page {
                    title: text("title"),
                    icon: "article".into(),
                    summary: text("summary"),
                    customer_id: scope.clone().unwrap_or_default(),
                    project_id: scope_project.clone().unwrap_or_default(),
                    ..Default::default()
                });
                self.close_modal(cx);
                // Desde la ficha de un cliente o de un proyecto se queda en ella (`PagesPanel`).
                if scope.is_none() && scope_project.is_none() && !from_home && self.active_section != Section::Paginas {
                    self.go_section(Section::Paginas, cx);
                }
                self.reload("Página creada", Tone::Success, cx);
            }
            ModalKind::NewChat => {
                let _ = self.db.save_chat_message(ChatMessage {
                    client_id: String::new(),
                    author: Some(text("author")).filter(|a| !a.is_empty()).unwrap_or_else(|| "Schwarck Estudio".into()),
                    body: text("body"),
                    ..Default::default()
                });
                self.close_modal(cx);
                if !from_home {
                    self.portal_tab_markup = false;
                    if self.active_section != Section::Portal {
                        self.go_section(Section::Portal, cx);
                    }
                }
                self.reload("Mensaje enviado", Tone::Success, cx);
            }
            ModalKind::SetBcvRate => {
                let rate = amount("rate");
                let _ = self.db.save_bcv_rate(rate);
                self.close_modal(cx);
                self.reload(format!("Tasa del día: 1 USD = {} Bs", forms::amount_text_es(rate)), Tone::Success, cx);
            }
            ModalKind::RecordPayment => self.submit_payment(&v, cx),
            ModalKind::CommandPalette
            | ModalKind::WidgetGallery
            | ModalKind::ProposalTemplates
            | ModalKind::LostLead
            | ModalKind::LeadOnboarding
            | ModalKind::NewProject
            | ModalKind::TaskSummary
            | ModalKind::BusinessBrief
            | ModalKind::HoursEntry
            | ModalKind::PortalPerms
            | ModalKind::PortalNew
            | ModalKind::PortalCreds
            | ModalKind::PortalNewUser
            | ModalKind::PortalClaude
            | ModalKind::NewPayTemplate
            | ModalKind::LibEdit
            | ModalKind::PayEdit
            | ModalKind::NewPost => self.close_modal(cx),
        }
    }

    /* ── FormModal (`src/ui/negocio/fields.jsx`) ─────────────────────────────────────────── */

    /// Ventanas con formulario (las demás son la paleta, la galería y las plantillas).
    fn is_form_modal(kind: ModalKind) -> bool {
        !matches!(
            kind,
            ModalKind::CommandPalette
                | ModalKind::WidgetGallery
                | ModalKind::ProposalTemplates
                | ModalKind::LostLead
                | ModalKind::LeadOnboarding
                | ModalKind::NewProject
                | ModalKind::NewTask
                | ModalKind::TaskSummary
                | ModalKind::BusinessBrief
                | ModalKind::HoursEntry
                | ModalKind::PortalPerms
                | ModalKind::PortalNew
                | ModalKind::PortalCreds
                | ModalKind::PortalNewUser
                | ModalKind::PortalClaude
                | ModalKind::LibEdit
                | ModalKind::PayEdit
                | ModalKind::NewPost
        )
    }

    fn form_editing(kind: ModalKind) -> bool {
        matches!(
            kind,
            ModalKind::EditCustomer | ModalKind::EditCatalogItem | ModalKind::EditProject | ModalKind::EditExpense | ModalKind::EditCampaign | ModalKind::EditSpace
        )
    }

    fn current_form_spec(&self) -> Option<forms::FormSpec> {
        let kind = self.active_modal.filter(|k| Self::is_form_modal(*k))?;
        Some(forms::form_spec(kind, Self::form_editing(kind), &self.form_values))
    }

    fn slot_entity_id(&self, slot: forms::Slot) -> Option<EntityId> {
        match slot {
            forms::Slot::Input(i) => self.form_inputs.get(i).map(|e| e.entity_id()),
            forms::Slot::Area(i) => self.form_areas.get(i).map(|e| e.entity_id()),
            forms::Slot::Password => Some(self.in_pass.entity_id()),
            forms::Slot::Value => None,
        }
    }

    /// Al corregir un campo marcado, su `FieldError` desaparece (validación en vivo de React Aria
    /// tras el primer envío). El párrafo general de `ProjectForm`/`ExpenseForm` se queda hasta el
    /// siguiente envío, como en la web.
    fn clear_form_error_for(&mut self, id: EntityId, cx: &mut Context<Self>) {
        let Some(spec) = self.current_form_spec() else {
            return;
        };
        let keys: Vec<&'static str> = spec
            .fields
            .iter()
            .zip(forms::slots(&spec))
            .filter(|(_, slot)| self.slot_entity_id(*slot) == Some(id))
            .map(|(f, _)| f.key)
            .collect();
        let mut changed = false;
        for k in keys {
            changed |= self.form_errors.remove(k).is_some();
        }
        if changed {
            cx.notify();
        }
    }

    /// La clave del campo que escribe en ese `InputState` / `TextareaState`.
    fn form_key_of(&self, id: EntityId) -> Option<&'static str> {
        let spec = self.current_form_spec()?;
        spec.fields.iter().zip(forms::slots(&spec)).find(|(_, slot)| self.slot_entity_id(*slot) == Some(id)).map(|(f, _)| f.key)
    }

    /// Los valores con que se pinta el formulario. En «Registrar pago» también lo escrito en el
    /// importe y la tasa (la etiqueta de la tasa, su descripción y el botón dependen de ellos) y
    /// `confirmOver`.
    fn form_values_live(&self, kind: ModalKind, cx: &App) -> BTreeMap<&'static str, String> {
        let mut v = self.form_values.clone();
        // `BillHours`: el nombre del proyecto y lo que entra con el tramo elegido.
        if kind == ModalKind::BillHours {
            let w = self.work();
            if let Some(pr) = self.billing_project_id.as_deref().and_then(|id| w.project(id)) {
                let period = v.get("period").cloned().filter(|x| !x.is_empty()).unwrap_or_else(|| "all".into());
                let (entries, tasks) = w.unbilled_work(pr, &period, &forms::local_today());
                let (summary, nothing) = projects::bill_summary(&entries, &tasks);
                v.insert("__project", pr.name.clone());
                v.insert("__summary", summary);
                v.insert("__nothing", if nothing { "1".into() } else { String::new() });
            }
        }
        // `ProjectForm`: la descripción de la clave repite lo escrito.
        if kind == ModalKind::EditProject {
            let spec = forms::form_spec(kind, true, &self.form_values);
            for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
                if matches!(slot, forms::Slot::Input(_)) {
                    v.insert(f.key, self.form_value(f.key, slot, cx));
                }
            }
        }
        if kind == ModalKind::RecordPayment {
            let spec = forms::form_spec(kind, false, &self.form_values);
            for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
                if matches!(slot, forms::Slot::Input(_)) {
                    v.insert(f.key, self.form_value(f.key, slot, cx));
                }
            }
            if self.pay_confirm_over {
                v.insert("__confirm", "1".into());
            }
        }
        // `ExpenseForm`: «Son …» repite el importe y la tasa escritos.
        if matches!(kind, ModalKind::NewExpense | ModalKind::EditExpense) {
            let spec = forms::form_spec(kind, Self::form_editing(kind), &self.form_values);
            for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
                if matches!(slot, forms::Slot::Input(_)) {
                    v.insert(f.key, self.form_value(f.key, slot, cx));
                }
            }
        }
        v
    }

    /// El valor de un campo: lo escrito en su `Input`/`TextArea` o lo elegido (`Select`, moneda…).
    fn form_value(&self, key: &'static str, slot: forms::Slot, cx: &App) -> String {
        match slot {
            forms::Slot::Input(i) => self.form_inputs[i].read(cx).value().trim().to_string(),
            forms::Slot::Area(i) => self.form_areas[i].read(cx).value().trim().to_string(),
            forms::Slot::Password => self.in_pass.read(cx).value().to_string(),
            forms::Slot::Value => self.form_values.get(key).cloned().unwrap_or_default(),
        }
    }

    /// `Object.fromEntries(new FormData(form))` + el estado de los controles: `clave → texto`.
    fn collect_form(&self, spec: &forms::FormSpec, cx: &App) -> BTreeMap<&'static str, String> {
        spec.fields
            .iter()
            .zip(forms::slots(spec))
            .map(|(f, slot)| (f.key, self.form_value(f.key, slot, cx)))
            .collect()
    }

    /// Elegir en un `Select`, `CurrencyPicker`, `DatePicker` o `SwitchField`: guarda, quita el
    /// error del campo y cierra el popover. Cambiar el método de cobro cambia el marcador del nombre.
    fn set_form_value(&mut self, key: &'static str, value: String, window: &mut Window, cx: &mut Context<Self>) {
        // Si cambian los campos (la tasa sale o se va con la moneda), lo escrito sigue en su campo:
        // los `Input` se reparten por orden y los de después cambiarían de casilla.
        let before = self.current_form_spec();
        let typed: BTreeMap<&'static str, String> = match &before {
            Some(spec) => spec
                .fields
                .iter()
                .zip(forms::slots(spec))
                .filter(|(_, slot)| matches!(slot, forms::Slot::Input(_) | forms::Slot::Area(_)))
                .map(|(f, slot)| (f.key, self.form_value(f.key, slot, cx)))
                .collect(),
            None => BTreeMap::new(),
        };
        let old_keys: Vec<&'static str> = before.as_ref().map(|s| s.fields.iter().map(|f| f.key).collect()).unwrap_or_default();
        for (k, v) in &typed {
            self.form_values.insert(k, v.clone());
        }
        self.form_values.insert(key, value);
        if let Some(spec) = self.current_form_spec()
            && spec.fields.iter().map(|f| f.key).collect::<Vec<_>>() != old_keys
        {
            for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
                let text = self.form_values.get(f.key).cloned().unwrap_or_default();
                let ph = f.placeholder.clone();
                match slot {
                    forms::Slot::Input(i) => self.form_inputs[i].update(cx, |s, cx| {
                        s.set_placeholder(ph, window, cx);
                        s.set_value(text, window, cx);
                    }),
                    forms::Slot::Area(i) => self.form_areas[i].update(cx, |s, cx| {
                        s.set_placeholder(ph, window, cx);
                        s.set_value(text, window, cx);
                    }),
                    _ => {}
                }
            }
        }
        self.form_errors.remove(key);
        self.form_open_select = None;
        self.form_open_date = None;
        if key == "method" {
            self.sync_form_placeholders(window, cx);
        }
        cx.notify();
    }

    fn sync_form_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = self.current_form_spec() else {
            return;
        };
        for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
            let ph = f.placeholder.clone();
            match slot {
                forms::Slot::Input(i) => self.form_inputs[i].update(cx, |s, cx| s.set_placeholder(ph, window, cx)),
                forms::Slot::Area(i) => self.form_areas[i].update(cx, |s, cx| s.set_placeholder(ph, window, cx)),
                _ => {}
            }
        }
    }

    /// Escribe en el `Input` de un campo (elegir un proveedor rellena su nombre y su web).
    pub fn form_set_text(&mut self, key: &'static str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = self.current_form_spec() else { return };
        if let Some(forms::Slot::Input(i)) = spec.fields.iter().zip(forms::slots(&spec)).find(|(f, _)| f.key == key).map(|(_, s)| s) {
            let text = text.to_string();
            self.form_inputs[i].update(cx, |s, cx| s.set_value(text, window, cx));
        }
        self.form_values.insert(key, text.to_string());
    }

    /// Recuerda el periodo de Inicio y Gastos (`localStorage['negocio-periodo']`).
    pub fn save_period(&self) {
        let _ = self.db.set_meta(PERIOD_META_KEY, self.home_period);
    }

    /// Lleva el foco a un campo (`autoFocus` al abrir; el primero inválido al enviar).
    fn focus_form_field(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = self.current_form_spec() else {
            return;
        };
        let Some(slot) = spec.fields.iter().zip(forms::slots(&spec)).find(|(f, _)| f.key == key).map(|(_, s)| s) else {
            return;
        };
        match slot {
            forms::Slot::Input(i) => self.form_inputs[i].update(cx, |s, cx| s.focus(window, cx)),
            forms::Slot::Area(i) => self.form_areas[i].update(cx, |s, cx| s.focus(window, cx)),
            forms::Slot::Password => self.in_pass.update(cx, |s, cx| s.focus(window, cx)),
            forms::Slot::Value => {}
        }
    }

    /// Abre una ventana con formulario ya rellenado (`defaultValue` de cada campo web).
    fn prefill_form(&mut self, kind: ModalKind, values: BTreeMap<&'static str, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.active_popover = None;
        self.form_values = values;
        self.form_errors.clear();
        self.form_error = None;
        self.form_open_select = None;
        self.form_open_date = None;
        for st in self.form_inputs.clone() {
            st.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.set_placeholder("", window, cx);
            });
        }
        for st in self.form_areas.clone() {
            st.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.set_placeholder("", window, cx);
            });
        }
        self.in_pass.update(cx, |s, cx| s.set_value("", window, cx));
        let spec = forms::form_spec(kind, Self::form_editing(kind), &self.form_values);
        let mut first: Option<&'static str> = None;
        for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
            let value = self.form_values.get(f.key).cloned().unwrap_or_default();
            let ph = f.placeholder.clone();
            match slot {
                forms::Slot::Input(i) => self.form_inputs[i].update(cx, |s, cx| {
                    s.set_placeholder(ph, window, cx);
                    s.set_value(value, window, cx);
                }),
                forms::Slot::Area(i) => {
                    let rows = match f.kind {
                        forms::FieldKind::Area(n) => n,
                        _ => 2,
                    };
                    self.form_areas[i].update(cx, |s, cx| {
                        s.set_rows(rows, cx);
                        s.set_placeholder(ph, window, cx);
                        s.set_value(value, window, cx);
                    });
                }
                forms::Slot::Password => {}
                forms::Slot::Value => continue,
            }
            first.get_or_insert(f.key);
        }
        self.form_seq += 1;
        self.modal_seq += 1;
        self.active_modal = Some(kind);
        if let Some(k) = first {
            self.focus_form_field(k, window, cx);
        }
        cx.notify();
    }

    /// `FormModal` (`fields.jsx`) con la anatomía de `modal.css`: `Modal.Dialog` `bg-overlay
    /// shadow-overlay rounded-3xl p-6` sin borde, `Modal.CloseTrigger` a `top-4 end-4`,
    /// `Modal.Heading` `text-base font-medium`, cuerpo `grid gap-4 sm:grid-cols-2` que se desliza
    /// a partir de `68dvh` (`mt-2`) y pie `mt-5 gap-2` con Cancelar (`secondary`) y enviar (`primary`).
    fn render_form_card(&self, kind: ModalKind, p: Palette, vh: f32, cx: &mut Context<Self>) -> gpui::Div {
        use forms::{FieldKind, Slot};
        let live = self.form_values_live(kind, cx);
        let spec = forms::form_spec(kind, Self::form_editing(kind), &live);
        let inner_w = spec.width - 48.0;
        let two_cols = spec.columns == 2;
        // Ancho útil: el cuerpo sale 3 px a cada lado (`-mx-[3px]`) y lo recupera con su relleno.
        let inner_w = inner_w + 6.0 - 2.0 * spec.body_pad_x;
        let col_w = if two_cols { (inner_w - 16.0) / 2.0 } else { inner_w };
        let mut cells: Vec<(AnyElement, bool)> = Vec::with_capacity(spec.fields.len());
        for (f, slot) in spec.fields.iter().zip(forms::slots(&spec)) {
            let full = f.full || !two_cols;
            let cell_w = if full { inner_w } else { col_w };
            let error = self.form_errors.get(f.key).cloned();
            let invalid = error.is_some();
            let error = error.filter(|e| !e.is_empty());
            let desc = (!f.description.is_empty()).then(|| f.description.clone());
            let cell: AnyElement = match (f.kind, slot) {
                // `ComboBox allowsCustomValue` (el proveedor): se escribe libre, el botón enseña todos
                // y, escribiendo, salen los que coinciden («Se crea al guardar.» si ninguno).
                (FieldKind::Combo(opts), Slot::Input(i)) => {
                    let st = &self.form_inputs[i];
                    let key = f.key;
                    let open = self.form_open_select == Some(key);
                    let focused = self.focused_input == Some(st.entity_id());
                    let input = Input::new(st).appearance(false).px_token(Gap::M).py_token(Gap::S).size_full();
                    let hover = p.surface_tertiary;
                    let trigger = div()
                        .id(ElementId::Name(format!("fcb-{key}").into()))
                        .flex_none()
                        .size(px(28.0))
                        .mr(px(4.0))
                        .rounded_token(Radius::Sm)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(icon(IconName::ChevronDown, 16.0, p.muted))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.form_open_date = None;
                            if this.form_open_select == Some(key) {
                                this.form_open_select = None;
                            } else {
                                this.form_seq += 1;
                                this.form_open_select = Some(key);
                                this.form_combo_all = true;
                            }
                            cx.notify();
                        }));
                    let row = div().size_full().flex().items_center().child(div().flex_1().min_w(px(0.0)).h_full().child(input)).child(trigger);
                    let control = hero_field_group(row.into_any_element(), focused, invalid, p);
                    let mut wrap = div().relative().w_full().child(control);
                    if open {
                        let typed = st.read(cx).value().trim().to_string();
                        let q = forms::plain(&typed);
                        let all: Vec<(String, String)> = match opts {
                            forms::Options::Vendors => self.snapshot.vendors.iter().map(|v| (v.id.clone(), v.name.clone())).collect(),
                            forms::Options::CatalogCategories => schwarck_core::catalog::categories(&self.snapshot.catalog).into_iter().map(|(c, _)| (c.clone(), c)).collect(),
                            _ => Vec::new(),
                        };
                        let shown: Vec<(String, String)> =
                            if self.form_combo_all || q.is_empty() { all } else { all.into_iter().filter(|(_, n)| forms::plain(n).contains(&q)).collect() };
                        let items: Vec<AnyElement> = if shown.is_empty() {
                            vec![div().p_token(Gap::M).text_sm().text_color(p.muted).child("Se crea al guardar.").into_any_element()]
                        } else {
                            shown
                                .into_iter()
                                .enumerate()
                                .map(|(n, (id, name))| {
                                    let selected = name.eq_ignore_ascii_case(&typed);
                                    hero_listbox_item(ElementId::Name(format!("fcbo-{key}-{n}").into()), name, None, selected, false, p)
                                        .on_click(cx.listener(move |this, _ev, window, cx| {
                                            if key == "vendor" {
                                                this.expense_vendor_picked(&id, window, cx);
                                            } else {
                                                this.form_set_text(key, &id, window, cx);
                                                this.form_open_select = None;
                                                cx.notify();
                                            }
                                        }))
                                        .into_any_element()
                                })
                                .collect()
                        };
                        wrap = wrap.child(hero_select_popover(self.form_seq, cell_w, items, 47, p));
                    }
                    hero_text_field(Some(f.label.clone()), f.required, desc, error, wrap, p).into_any_element()
                }
                (_, Slot::Input(_)) | (_, Slot::Password) => {
                    let st = match slot {
                        Slot::Input(i) => &self.form_inputs[i],
                        _ => &self.in_pass,
                    };
                    let input = Input::new(st).appearance(false).px_token(Gap::M).py_token(Gap::S).size_full();
                    // `className="font-mono uppercase"` (la clave de un proyecto).
                    let input = if f.mono { input.font_family("Consolas") } else { input };
                    let control = hero_field_group(input.into_any_element(), self.focused_input == Some(st.entity_id()), invalid, p);
                    hero_text_field(Some(f.label.clone()), f.required, desc, error, control, p).into_any_element()
                }
                (_, Slot::Area(i)) => {
                    let st = &self.form_areas[i];
                    // `TextArea` `px-3 py-2`: el editor ya pone 10/8, el marco suma 2 a los lados.
                    let control = hero_field_frame(
                        div().w_full().px(px(2.0)).child(Textarea::new(st).appearance(false)).into_any_element(),
                        self.focused_input == Some(st.entity_id()),
                        invalid,
                        None,
                        p,
                    );
                    hero_text_field(Some(f.label.clone()), f.required, desc, error, control, p).into_any_element()
                }
                (FieldKind::Select(opts), _) => self.render_form_select(f, opts, cell_w, invalid, error, desc, p, cx),
                (FieldKind::Currency, _) => self.render_form_currency(f, desc, p, cx),
                (FieldKind::Radio(opts), _) => {
                    // `RadioGroup` vertical (`radio-group.css`): `Label` y cada `Radio` con `mt-4`.
                    let key = f.key;
                    let current = self.form_values.get(key).cloned().unwrap_or_default();
                    let mut group = div().w_full().flex().flex_col().child(hero_label(f.label.clone(), f.required, p));
                    for &(k, label, text) in opts {
                        group = group.child(
                            hero_radio(
                                ElementId::Name(format!("frd-{key}-{k}").into()),
                                label,
                                (!text.is_empty()).then(|| SharedString::from(text)),
                                current == k,
                                p,
                            )
                            .mt(px(16.0))
                            .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, k.to_string(), window, cx))),
                        );
                    }
                    group.into_any_element()
                }
                (FieldKind::Date, _) => self.render_form_date(f, cell_w, invalid, error, desc, p, cx),
                (FieldKind::Switch, _) => {
                    let key = f.key;
                    let on = self.form_values.get(key).is_some_and(|v| !v.is_empty());
                    switch_field(
                        ElementId::Name(format!("fsw-{key}").into()),
                        f.label.clone(),
                        desc,
                        on,
                        SwitchSize::Md,
                        SwitchIcons::default(),
                        if self.last_toggled_switch == Some(key) { self.switch_seq } else { 0 },
                        p,
                    )
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.last_toggled_switch = Some(key);
                        this.switch_seq += 1;
                        let next = if this.form_values.get(key).is_some_and(|v| !v.is_empty()) { String::new() } else { "1".to_string() };
                        this.set_form_value(key, next, window, cx);
                    }))
                    .into_any_element()
                }
                (FieldKind::Photo, _) => {
                    // `Catalogo.jsx` `ServiceForm`: `flex items-center gap-3` con la miniatura
                    // `size-16 rounded-2xl bg-surface-secondary` (sin foto, `Box size-6 text-muted`) y,
                    // al lado, `flex flex-col gap-1`: los botones `flex gap-2` y la nota.
                    let key = f.key;
                    let has = self.form_values.get(key).is_some_and(|v| !v.is_empty());
                    let mut buttons = div().flex().gap_token(Gap::S).child(
                        hero_button_icon("fph-up", IconName::ArrowUpFromLine, if has { "Cambiar foto" } else { "Subir foto" }, BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                // La foto va a Supabase Storage y el servicio guarda `storage://negocio/photos/…`.
                                this.pick_and_stage(files::UploadSpec::new("photo").images(), window, cx, move |this, file, window, cx| {
                                    this.set_form_value(key, file.uri(), window, cx);
                                });
                            })),
                    );
                    if has {
                        buttons = buttons.child(
                            hero_button("fph-rm", "Quitar", BtnVariant::Ghost, p)
                                .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, String::new(), window, cx))),
                        );
                    }
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_token(Gap::M)
                        .child(
                            div()
                                .w(px(112.0))
                                .aspect_ratio(4.0 / 3.0)
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .overflow_hidden()
                                .rounded_token(Radius::Card)
                                .bg(p.surface_secondary)
                                .child(match self.form_values.get(key).and_then(|v| self.local_copy_of(v)) {
                                    Some(path) => gpui::StyledImage::object_fit(gpui::img(path), gpui::ObjectFit::Cover).size_full().rounded_token(Radius::Card).into_any_element(),
                                    None => icon(IconName::Box, 24.0, p.muted).into_any_element(),
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_token(Gap::Xs)
                                .child(buttons)
                                .child(div().text_xs().text_color(p.muted).child("Se ve en su tarjeta, al elegirlo en una factura, en la línea del documento y en el PDF.")),
                        )
                        .into_any_element()
                }
                // «Recibo» de `ExpenseForm`: `UploadButton` («Subir foto o PDF» o «Cambiar»), «Ver» y
                // «Quitar». Sube a Supabase Storage (`files.rs`); lo del panel viejo se ve en la web.
                // Varias a la vez (las redes de una publicación): un `ToggleButton` por opción.
                (FieldKind::Multi(opts), _) => {
                    let key = f.key;
                    let current = self.form_values.get(key).cloned().unwrap_or_default();
                    let chosen: Vec<&str> = current.split(',').filter(|x| !x.is_empty()).collect();
                    let options: Vec<AnyElement> = opts
                        .iter()
                        .map(|&(k, label)| {
                            schwarck_ui::toggle_button(ElementId::Name(format!("fmu-{key}-{k}").into()), None, Some(SharedString::from(label)), chosen.contains(&k), BtnSize::Sm, p)
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    let cur = this.form_values.get(key).cloned().unwrap_or_default();
                                    let mut list: Vec<String> = cur.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect();
                                    match list.iter().position(|x| x == k) {
                                        Some(i) => {
                                            list.remove(i);
                                        }
                                        None => list.push(k.to_string()),
                                    }
                                    this.set_form_value(key, list.join(","), window, cx);
                                }))
                                .into_any_element()
                        })
                        .collect();
                    schwarck_ui::multi_toggle_field(f.label.clone(), f.required, options, desc, p).into_any_element()
                }
                // El color de `CampaignForm`: círculos `size-8` y el elegido con su aro.
                (FieldKind::Swatches(colors), _) => {
                    let key = f.key;
                    let current = self.form_values.get(key).cloned().unwrap_or_default();
                    let mut row = div().flex().flex_wrap().gap_token(Gap::S);
                    for c in colors.iter().copied() {
                        let on = current == c;
                        row = row.child(
                            div()
                                .id(ElementId::Name(format!("fsw-{key}-{c}").into()))
                                .size(px(32.0))
                                .rounded_full()
                                .bg(schwarck_ui::color_from_hex(schwarck_core::marketing::hex(c)))
                                .cursor_pointer()
                                .when(on, |d| d.shadow(ring_offset(p.overlay, p.fg)))
                                .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, c.to_string(), window, cx))).pressable(None, 999.0, p),
                        );
                    }
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(f.label.clone()))
                        .child(row)
                        .into_any_element()
                }
                // La marca de un espacio o una campaña: vista previa con su color, la rejilla de
                // iconos y «Subir imagen» (se recorta al cuadrado y se guarda a 96 px).
                (FieldKind::Mark, _) => {
                    let key = f.key;
                    let current = self.form_values.get(key).cloned().unwrap_or_default();
                    let color_hex = self.form_values.get("color").cloned().unwrap_or_default();
                    let color: gpui::Hsla = schwarck_ui::color_from_hex(schwarck_core::marketing::hex(if color_hex.starts_with('#') { &color_hex } else { schwarck_core::spaces::color_hex(&color_hex) }));
                    let text = marks::letters(self.form_values.get("key").map(String::as_str).unwrap_or(""), self.form_values.get("name").map(String::as_str).unwrap_or(""));
                    let mut grid = div().flex().flex_wrap().gap(px(6.0));
                    let none_on = marks::parse(&current) == marks::Mark::Letters;
                    grid = grid.child(
                        div()
                            .id(ElementId::Name(format!("fmk-{key}-none").into()))
                            .size(px(36.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_token(Radius::Sm)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.fg)
                            .bg(p.surface_secondary)
                            .cursor_pointer()
                            .when(none_on, |d| d.shadow(ring_offset(p.overlay, p.fg)))
                            .hover(|s| s.bg(p.surface_tertiary))
                            .child(if text.is_empty() { "Aa".to_string() } else { text.chars().take(2).collect() })
                            .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, String::new(), window, cx)))
                            .pressable(None, 10.0, p),
                    );
                    for (k, ico, _) in marks::MARK_ICONS {
                        let on = current == marks::icon_mark(k);
                        grid = grid.child(
                            div()
                                .id(ElementId::Name(format!("fmk-{key}-{k}").into()))
                                .debug_selector(move || format!("fmk-{key}-{k}"))
                                .size(px(36.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_token(Radius::Sm)
                                .bg(if on { color } else { p.surface_secondary })
                                .cursor_pointer()
                                .when(on, |d| d.shadow(ring_offset(p.overlay, p.fg)))
                                .when(!on, |d| d.hover(|s| s.bg(p.surface_tertiary)))
                                .child(icon(ico, 18.0, if on { marks::ink_on(color) } else { p.muted }))
                                .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, marks::icon_mark(k), window, cx)))
                                .pressable(None, 10.0, p),
                        );
                    }
                    let is_image = matches!(marks::parse(&current), marks::Mark::Image(_));
                    let mut buttons = div().flex().flex_wrap().gap_token(Gap::S).child(
                        hero_button_icon(ElementId::Name(format!("fmk-{key}-up").into()), IconName::Picture, if is_image { "Cambiar imagen" } else { "Subir imagen" }, BtnVariant::Secondary, p).on_click(cx.listener(move |_this, _ev, window, cx| {
                            let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
                            cx.spawn_in(window, async move |weak, cx| {
                                let Ok(Ok(Some(paths))) = rx.await else { return };
                                let Some(path) = paths.into_iter().next() else { return };
                                let read = cx.background_executor().spawn(async move { marks::read_favicon(&path) }).await;
                                let _ = weak.update_in(cx, move |this, window, cx| match read {
                                    Ok(mark) => this.set_form_value(key, mark, window, cx),
                                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                                });
                            })
                            .detach();
                        })),
                    );
                    if !current.is_empty() {
                        buttons = buttons.child(hero_button(ElementId::Name(format!("fmk-{key}-rm").into()), "Quitar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, String::new(), window, cx))));
                    }
                    let preview = div()
                        .flex()
                        .items_center()
                        .gap_token(Gap::M)
                        .child(marks::mark_view(&current, &text, color, 56.0))
                        .child(marks::mark_view(&current, &text, color, 28.0))
                        .child(marks::mark_view(&current, &text, color, 18.0))
                        .child(div().flex().flex_col().gap(px(6.0)).child(buttons).child(div().text_xs().text_color(p.muted).child("Una imagen cuadrada se ve mejor; se recorta al centro.")));
                    let mut col = div().w_full().flex().flex_col().gap_token(Gap::S).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(f.label.clone())).child(preview).child(grid);
                    if !f.description.is_empty() {
                        col = col.child(div().text_xs().text_color(p.muted).child(f.description.clone()));
                    }
                    col.into_any_element()
                }
                (FieldKind::Receipt, _) => {
                    let key = f.key;
                    let receipt: Option<serde_json::Value> =
                        self.form_values.get(key).and_then(|v| serde_json::from_str::<serde_json::Value>(v).ok()).filter(|v| v.is_object());
                    let mut row = div().flex().flex_wrap().items_center().gap_token(Gap::S).child(
                        hero_button_icon("frc-up", IconName::ArrowUpFromLine, if receipt.is_some() { "Cambiar" } else { "Subir foto o PDF" }, BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                // Se guarda en Supabase Storage (`negocio/receipts/…`) y el gasto lleva su referencia.
                                let owner = this.editing_expense_id.clone().unwrap_or_default();
                                this.pick_and_stage(files::UploadSpec::new("receipt").owner("crm_expenses", owner), window, cx, move |this, file, window, cx| {
                                    this.set_form_value(key, file.to_value().to_string(), window, cx);
                                });
                            })),
                    );
                    if let Some(id) = receipt.as_ref().and_then(|r| r.get("id")).and_then(|v| v.as_str()).map(str::to_string) {
                        // De Supabase: la copia local o un enlace firmado. Los del panel viejo, en la web.
                        let stored = receipt.as_ref().and_then(schwarck_core::storage::FileRef::from_value);
                        let url = format!("{}/api/admin/crm/files/{id}", schwarck_core::pages::WEB_ORIGIN);
                        row = row
                            .child(
                                div()
                                    .id("frc-see")
                                    .text_sm()
                                    .text_color(p.fg)
                                    .underline()
                                    .cursor_pointer()
                                    .child("Ver")
                                    .on_click(cx.listener(move |this, _ev, _w, cx| match &stored {
                                        Some(f) => this.open_stored(f.clone(), cx),
                                        None => cx.open_url(&url),
                                    })),
                            )
                            .child(
                                hero_button("frc-rm", "Quitar", BtnVariant::Ghost, p)
                                    .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, String::new(), window, cx))),
                            );
                    }
                    div().w_full().flex().flex_col().gap_token(Gap::Xs).child(hero_label(f.label.clone(), false, p)).child(row).into_any_element()
                }
                _ => div().into_any_element(),
            };
            cells.push((cell, full));
        }

        let mut body = if two_cols {
            form_grid(cells)
        } else {
            div().w_full().flex().flex_col().gap_token(Gap::L).children(cells.into_iter().map(|(c, _)| c))
        };
        if let Some(note) = spec.note.clone() {
            body = body.child(hero_description(note, p));
        }
        // `<p className="rounded-2xl bg-surface-secondary p-3 text-sm …">`: el color es el `text-muted`
        // de `Modal.Body` tanto si hay algo como si no.
        if let Some((text, _)) = spec.callout.clone() {
            body = body.child(div().w_full().rounded_token(Radius::Card).bg(p.surface_secondary).p_token(Gap::M).text_sm().text_color(p.muted).child(text));
        }
        if let Some(err) = self.form_error.clone() {
            body = body.child(div().text_sm().text_color(p.danger).child(err));
        }
        // `Modal.Body` `-mx-[3px] p-[3px]` (el anillo de foco no se recorta) y, en `FormModal`,
        // `px-0` + la rejilla `px-1 py-1`.
        let body = scroll_shadow("form-body-ss", div()
            .id(ElementId::Name(format!("form-body-{}", self.modal_seq).into()))
            .mt(px(spec.header_gap))
            .mx(px(-3.0))
            .max_h(px((vh * 0.68).max(240.0)))
            .overflow_y_scroll()
            .child(body.px(px(spec.body_pad_x)).py(px(spec.body_pad_y))), ScrollAxis::Vertical, p.overlay);

        let mut footer = div().mt(px(20.0)).flex().flex_wrap().items_center().justify_end().gap_token(Gap::S);
        // `extra`: la papelera (`ConfirmButton variant="danger-soft" size="sm" isIconOnly`) y, entre
        // ella y los botones, `<span className="flex-1" />`.
        if spec.delete.is_some() {
            footer = footer
                .child(
                    icon_button("m-delete", IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p).tip("Eliminar", p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if matches!(kind, ModalKind::EditExpense) {
                                this.expense_ask_delete(cx);
                            }
                            if matches!(kind, ModalKind::EditCampaign) {
                                this.mk_ask_delete_campaign(cx);
                            }
                            if matches!(kind, ModalKind::EditSpace) {
                                this.space_ask_remove_editing(_w, cx);
                            }
                        })),
                )
                .child(div().flex_1());
        }
        let footer = footer
            .child(hero_button("m-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))))
            .child(hero_button("m-submit", spec.submit.clone(), BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.submit_modal(window, cx))));

        let mut card = div()
            .relative()
            .w(px(spec.width))
            .rounded_token(Radius::Panel)
            .bg(p.overlay)
            .shadow(p.overlay_shadow())
            .p_token(Gap::Xl)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, _w, cx| {
                    cx.stop_propagation();
                    if this.form_open_select.is_some() || this.form_open_date.is_some() {
                        this.form_open_select = None;
                        this.form_open_date = None;
                        cx.notify();
                    }
                }),
            )
            .flex()
            .flex_col()
            .child(match create_view::create_meta(kind) {
                // Lo que se crea desde «Crear»: el icono de su zona y para qué sirve, como en el panel.
                Some((ico, tone, hint)) => div()
                    .flex()
                    .items_center()
                    .gap_token(Gap::M)
                    .pr(px(32.0))
                    .child(div().size(px(38.0)).flex_none().rounded_token(Radius::Control).bg(p.tone_soft_bg(tone)).flex().items_center().justify_center().child(icon(ico, 18.0, p.tone_fg(tone))))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(spec.title.clone()))
                            .child(div().text_xs().text_color(p.muted).child(hint)),
                    )
                    .into_any_element(),
                None => div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(spec.title.clone()).into_any_element(),
            })
            .child(body)
            .child(footer);
        if spec.close_trigger {
            card = card.child(
                div()
                    .absolute()
                    .top(px(16.0))
                    .right(px(16.0))
                    .child(close_button("m-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))),
            );
        }
        card
    }

    /// `SelectField` / `Select` de la web: disparador + `ListBox` anclado (prioridad 47 dentro del modal).
    #[allow(clippy::too_many_arguments)]
    fn render_form_select(
        &self,
        f: &forms::FieldSpec,
        opts: forms::Options,
        width: f32,
        invalid: bool,
        error: Option<SharedString>,
        desc: Option<SharedString>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = f.key;
        let open = self.form_open_select == Some(key);
        let value = self.form_values.get(key).cloned().unwrap_or_default();
        let options: Vec<(String, String)> = match opts {
            forms::Options::Static(list) => list.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
            forms::Options::Customers => self.snapshot.customers.iter().map(|c| (c.id.clone(), c.name.clone())).collect(),
            forms::Options::Projects => self.snapshot.projects.iter().map(|pr| (pr.id.clone(), pr.name.clone())).collect(),
            forms::Options::ExpenseCategories => {
                schwarck_core::dinero::sorted_categories(&self.snapshot.categories, false).into_iter().map(|c| (c.id.clone(), c.name.clone())).collect()
            }
            forms::Options::Vendors => self.snapshot.vendors.iter().map(|v| (v.id.clone(), v.name.clone())).collect(),
            forms::Options::CatalogCategories => Vec::new(),
            forms::Options::Brands => schwarck_core::marketing::sorted_brands(&self.snapshot.brands).into_iter().map(|b| (b.id.clone(), b.name.clone())).collect(),
            forms::Options::Objectives => schwarck_core::campaigns::OBJECTIVES.iter().map(|(k, l, _)| (k.to_string(), l.to_string())).collect(),
            forms::Options::CampaignPosts => self.mk_ad_post_options(),
            forms::Options::PayMethods => self.pay_method_options(),
            forms::Options::Spaces => self.space_options(true),
            forms::Options::SpaceTargets => self.space_options(false),
        };
        let current = options.iter().find(|(k, _)| *k == value).map(|(_, l)| l.clone());
        let shown: SharedString = match &current {
            Some(l) => l.clone().into(),
            None if f.placeholder.is_empty() => "Elegir…".into(),
            None => f.placeholder.clone(),
        };
        let mut trigger = hero_select_trigger(ElementId::Name(format!("fsel-{key}").into()), shown, current.is_none(), open, p).on_click(
            cx.listener(move |this, _ev, _w, cx| {
                this.form_open_date = None;
                if this.form_open_select == Some(key) {
                    this.form_open_select = None;
                } else {
                    this.form_seq += 1;
                    this.form_open_select = Some(key);
                }
                cx.notify();
            }),
        );
        if invalid && !open {
            trigger = trigger.shadow(p.field_invalid_ring(false));
        }
        let mut wrap = div().relative().w_full().child(trigger);
        if open {
            let items: Vec<AnyElement> = options
                .into_iter()
                .enumerate()
                .map(|(i, (k, l))| {
                    let selected = k == value;
                    hero_listbox_item(ElementId::Name(format!("fopt-{key}-{i}").into()), l, None, selected, false, p)
                        .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, k.clone(), window, cx)))
                        .into_any_element()
                })
                .collect();
            wrap = wrap.child(hero_select_popover(self.form_seq, width, items, 47, p));
        }
        hero_text_field(Some(f.label.clone()), f.required, desc, error, wrap, p).into_any_element()
    }

    /// `CurrencyPicker` (`currency.jsx`, `showName={false}`): `flex-col gap-1.5` con la etiqueta y
    /// el `ToggleButtonGroup` de monedas.
    fn render_form_currency(&self, f: &forms::FieldSpec, desc: Option<SharedString>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let key = f.key;
        let value = self.form_values.get(key).cloned().unwrap_or_else(|| "USD".into());
        let count = CURRENCY_CODES.len();
        let group = div().flex().flex_wrap().max_w_full().children(CURRENCY_CODES.iter().enumerate().map(|(i, code)| {
            let code: &'static str = code;
            hero_toggle_segment(ElementId::Name(format!("fcur-{key}-{code}").into()), i, count, value == code, p)
                .child(currency_segment_content(code))
                .on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, code.to_string(), window, cx)))
        }));
        let mut col = div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(6.0)).child(hero_label(f.label.clone(), false, p)).child(group);
        if let Some(d) = desc {
            col = col.child(hero_description(d, p));
        }
        col.into_any_element()
    }

    /// `DateInput` (`fields.jsx`): `DateField.Group` + `DatePicker.Popover` con el `Calendar`.
    #[allow(clippy::too_many_arguments)]
    fn render_form_date(
        &self,
        f: &forms::FieldSpec,
        width: f32,
        invalid: bool,
        error: Option<SharedString>,
        desc: Option<SharedString>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = f.key;
        let open = self.form_open_date == Some(key);
        let value = self.form_values.get(key).cloned().unwrap_or_default();
        let shown = format_date_es(&value);
        let mut trigger = hero_date_trigger(
            ElementId::Name(format!("fdate-{key}").into()),
            shown.clone().unwrap_or_else(|| "dd/mm/aaaa".to_string()),
            shown.is_none(),
            open,
            p,
        )
        .on_click(cx.listener(move |this, _ev, _w, cx| {
            this.form_open_select = None;
            if this.form_open_date == Some(key) {
                this.form_open_date = None;
            } else {
                let v = this.form_values.get(key).cloned().unwrap_or_default();
                this.form_cal = forms::iso_year_month(&v).unwrap_or_else(|| forms::iso_year_month(&forms::local_today()).unwrap_or((2026, 12)));
                this.form_seq += 1;
                this.form_open_date = Some(key);
            }
            cx.notify();
        }));
        if invalid && !open {
            trigger = trigger.shadow(p.field_invalid_ring(false));
        }
        let mut wrap = div().relative().w_full().child(trigger);
        if open {
            let (y, m) = self.form_cal;
            let today = forms::local_today();
            let cells: Vec<AnyElement> = calendar_month_days(y, m)
                .into_iter()
                .enumerate()
                .map(|(i, d)| {
                    let iso = d.iso();
                    let mut cell = hero_calendar_cell(ElementId::Name(format!("fcal-{key}-{i}").into()), d, iso == value, iso == today, p);
                    if !d.outside {
                        cell = cell.on_click(cx.listener(move |this, _ev, window, cx| this.set_form_value(key, iso.clone(), window, cx)));
                    }
                    cell.into_any_element()
                })
                .collect();
            let prev = hero_calendar_nav(ElementId::Name(format!("fcal-prev-{key}").into()), true, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.form_cal = step_month(this.form_cal.0, this.form_cal.1, -1);
                    cx.notify();
                }))
                .into_any_element();
            let next = hero_calendar_nav(ElementId::Name(format!("fcal-next-{key}").into()), false, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.form_cal = step_month(this.form_cal.0, this.form_cal.1, 1);
                    cx.notify();
                }))
                .into_any_element();
            let calendar = hero_calendar(y, m, prev, next, cells, p).into_any_element();
            wrap = wrap.child(hero_date_popover(self.form_seq, width, calendar, 47, p));
        }
        hero_text_field(Some(f.label.clone()), f.required, desc, error, wrap, p).into_any_element()
    }

    pub fn inject_catalog_line(&mut self, doc_id: &str, name: &str, price: f64, cx: &mut Context<Self>) {
        let _ = self.db.add_doc_line_item(
            doc_id,
            DocLineItem { id: schwarck_core::models::gen_crm_id("itm"), name: name.to_string(), qty: 1.0, price, ..Default::default() },
        );
        self.reload(format!("Añadido '{name}' (${price:.2})"), Tone::Success, cx);
    }

    pub fn move_task_status(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        if let Ok(Some(_)) = self.db.set_task_status(task_id, status) {
            self.reload("Estado de tarea actualizado", Tone::Accent, cx);
        }
    }

    /// `billWork` con todo lo pendiente del proyecto, agrupado por tarea.
    pub fn bill_project_hours(&mut self, project_id: &str, cx: &mut Context<Self>) {
        let (entries, tasks): (Vec<String>, Vec<String>) = {
            let w = self.work();
            let Some(p) = w.project(project_id) else { return };
            let (entries, tasks) = w.unbilled_work(p, "all", &today_iso());
            (entries.iter().map(|e| e.id.clone()).collect(), tasks.iter().map(|t| t.id.clone()).collect())
        };
        match self.db.bill_work(project_id, &entries, &tasks, "task") {
            Ok(Some(doc)) => {
                self.go_section(Section::Facturas, cx);
                self.editing_doc_id = Some(doc.id.clone());
                self.reload("Factura creada con las horas", Tone::Success, cx);
            }
            _ => self.push_toast("No hay horas ni tareas por facturar", Tone::Warning, cx),
        }
    }

    /// Repinta cada segundo mientras el temporizador corre (un solo contador a la vez). En modo
    /// pomodoro, a los 25 minutos se para y se guarda.
    pub fn ensure_timer_ticker(&mut self, cx: &mut Context<Self>) {
        if self.timer_ticking || !self.timer_is_running() {
            return;
        }
        self.timer_ticking = true;
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let keep = weak
                .update(cx, |this, cx| {
                    if !this.timer_is_running() {
                        this.timer_ticking = false;
                        return false;
                    }
                    if this.timer_pomodoro_mode && this.timer_elapsed_secs() >= 1500 {
                        this.timer_ticking = false;
                        this.stop_and_save_timer(cx);
                        return false;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !keep {
                break;
            }
        })
        .detach();
    }

    /// `startTimer({ projectId, taskId, note })`: para el que hubiera (guardándolo) y arranca uno
    /// nuevo en los datos. Devuelve lo que se guardó del anterior.
    pub fn timer_start(&mut self, project_id: &str, task_id: &str, note: &str, cx: &mut Context<Self>) -> Option<TimeEntry> {
        let saved = match self.db.start_timer(project_id, task_id, note) {
            Ok((mut entry, saved)) => {
                if !self.timer_billable {
                    entry.billable = false;
                    let _ = self.db.save_time_entry(entry);
                }
                saved
            }
            Err(_) => None,
        };
        self.timer_task_id = (!task_id.is_empty()).then(|| task_id.to_string());
        self.timer_project_id = (!project_id.is_empty()).then(|| project_id.to_string());
        self.refresh_data();
        self.ensure_timer_ticker(cx);
        cx.notify();
        saved
    }

    /// `stopTimer({ quiet: true })`: lo guardado, o nada si fue menos de un minuto.
    pub fn timer_stop(&mut self) -> TimerStop {
        let out = self.db.stop_timer().unwrap_or(TimerStop::Nothing);
        self.refresh_data();
        out
    }

    /// `pauseTimer` / `resumeTimer`.
    pub fn timer_pause(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.pause_timer();
        self.refresh_data();
        cx.notify();
    }

    pub fn timer_resume(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.resume_timer();
        self.refresh_data();
        self.ensure_timer_ticker(cx);
        cx.notify();
    }

    pub fn start_timer_for(
        &mut self,
        task_id: Option<String>,
        project_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.home_context_menu = None;
        self.timer_picker_open = false;
        let task = task_id.or_else(|| self.timer_task_id.clone()).unwrap_or_default();
        let project = project_id
            .or_else(|| self.snapshot.tasks.iter().find(|t| t.id == task).map(|t| t.project_id.clone()).filter(|pid| !pid.is_empty()))
            .or_else(|| self.timer_project_id.clone())
            .unwrap_or_default();
        self.timer_start(&project, &task, "", cx);
        let lbl = self.timer_target_label();
        self.push_toast(format!("Cronómetro en marcha · {lbl}"), Tone::Accent, cx);
    }

    /// Elegir a qué va el temporizador; si ya corre, la entrada en marcha cambia con él.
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
        if let Some(mut e) = self.running_entry().cloned() {
            e.task_id = self.timer_task_id.clone().unwrap_or_default();
            e.project_id = self.timer_project_id.clone().unwrap_or_default();
            let _ = self.db.save_time_entry(e);
            self.refresh_data();
        }
        cx.notify();
    }

    pub fn pause_or_resume_timer(&mut self, cx: &mut Context<Self>) {
        match self.running_entry().map(|e| !e.resumed_at.is_empty()) {
            Some(true) => {
                self.timer_pause(cx);
                self.push_toast("Cronómetro en pausa", Tone::Warning, cx);
            }
            Some(false) => {
                self.timer_resume(cx);
                self.push_toast("Cronómetro reanudado", Tone::Success, cx);
            }
            None => self.start_timer_for(self.timer_task_id.clone(), self.timer_project_id.clone(), cx),
        }
    }

    /// «Parar y guardar»: «Guardado: 1 h 5 min» o «Menos de un minuto: no se guardó.».
    pub fn stop_and_save_timer(&mut self, cx: &mut Context<Self>) {
        let msg = match self.timer_stop() {
            TimerStop::Saved(e) => format!("Guardado: {}", schwarck_core::work::duration_text(e.minutes)),
            _ => "Menos de un minuto: no se guardó.".to_string(),
        };
        self.push_toast(msg, Tone::Default, cx);
    }

    pub fn discard_timer(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.discard_timer();
        self.refresh_data();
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
        // Como `startTimer({ projectId: t?.projectId || projectId, taskId })` de `Horas.jsx`.
        let (entry, title) = {
            let w = self.work();
            let task = self.timer_task_id.as_deref().and_then(|id| w.task(id));
            let project_id =
                task.map(|t| t.project_id.clone()).filter(|id| !id.is_empty()).or_else(|| self.timer_project_id.clone());
            let mut e = schwarck_core::work::new_entry(
                project_id.as_deref().unwrap_or(""),
                task.map_or("", |t| t.id.as_str()),
                &date_iso,
                minutes as f64,
                "",
            );
            e.billable = self.timer_billable;
            let title = w.entry_title(&e);
            (e, title)
        };
        let _ = self.db.save_time_entry(entry);
        self.reload(
            format!("Guardado: {} en «{title}».", schwarck_core::work::duration_text(minutes as f64)),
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

    /// La cabecera de los PDF con los datos de «Mi negocio» (lo que falte sale como en la web de Schwarck).
    pub(crate) fn pdf_brand(&self) -> schwarck_pdf::PdfBrand {
        use schwarck_core::negocio as ng;
        let mut brand = schwarck_pdf::PdfBrand::default();
        let name = ng::text(&self.biz, "name");
        if !name.trim().is_empty() {
            brand.name = name.trim().to_string();
            brand.tagline = ng::text(&self.biz, "tagline").trim().to_string();
            let site = ng::site_text(ng::text(&self.biz, "website").trim());
            let parts: Vec<String> = [site, ng::text(&self.biz, "email"), ng::text(&self.biz, "phone")]
                .into_iter()
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
            brand.contact = parts.join(" · ");
        }
        brand.logo_uri = ng::text(&self.biz, "logo").trim().to_string();
        brand
    }

    /// Carpeta `pdfs` junto a la base local que está abierta (también con `SCHWARCK_DB_PATH`).
    pub(crate) fn pdf_dir(&self) -> std::path::PathBuf {
        let p = std::path::Path::new(&self.db_path);
        if self.db_path != ":memory:" && let Some(dir) = p.parent() {
            return dir.join("pdfs");
        }
        std::env::temp_dir().join("schwarck_pdfs")
    }

    pub fn export_and_open_pdf(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        let fresh = self.db.list_docs().ok().and_then(|v| v.into_iter().find(|d| d.id == doc_id));
        let Some(doc) = fresh.or_else(|| self.snapshot.docs.iter().find(|d| d.id == doc_id).cloned()) else {
            self.push_toast("Ese documento ya no existe", Tone::Danger, cx);
            return;
        };
        let cust = self.snapshot.customers.iter().find(|c| c.id == doc.customer_id).cloned();
        // Resuelve `storage://…` desde la copia local y `data:…` directamente (p. ej. el logo del estudio).
        let image_bytes = |uri: &str| {
            if uri.starts_with("data:") {
                return schwarck_core::negocio::parse_data_url(uri).map(|(_, b)| b);
            }
            self.local_copy_of(uri).and_then(|p| std::fs::read(p).ok())
        };
        let made = schwarck_pdf::export_doc_pdf_to_dir_with_images(self.pdf_dir(), &doc, cust.as_ref(), &self.pdf_brand(), &image_bytes);
        match made {
            Ok(path) => {
                cx.open_with_system(&path);
                self.keep_export("doc_pdf", &path, Some(("crm_docs", doc.id.clone())), cx);
                let name = path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string();
                self.push_toast(format!("PDF listo: {name}"), Tone::Success, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo crear el PDF: {e}"), Tone::Danger, cx),
        }
    }

    /// «Estado de cuenta»: el PDF con todas sus facturas, lo pagado y el saldo (en USD y Bs.).
    pub fn export_customer_statement_pdf(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let st = match self.db.customer_statement(customer_id) {
            Ok(Some(st)) => self.statement_in_view(st),
            Ok(None) => return self.push_toast("Ese cliente ya no existe", Tone::Danger, cx),
            Err(e) => return self.push_toast(format!("No se pudo leer su estado de cuenta: {e}"), Tone::Danger, cx),
        };
        if st.invoices.is_empty() {
            let place = self.current_space().map(|s| format!(" en {}", s.name)).unwrap_or_default();
            return self.push_toast(format!("{} aún no tiene facturas{place}", st.customer.name), Tone::Warning, cx);
        }
        match schwarck_pdf::export_statement_pdf_to_dir_branded(self.pdf_dir(), &st, &self.pdf_brand()) {
            Ok(path) => {
                cx.open_with_system(&path);
                self.keep_export("export", &path, Some(("crm_customers", st.customer.id.clone())), cx);
                self.push_toast(format!("Estado de cuenta de {} listo", st.customer.name), Tone::Success, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo crear el PDF: {e}"), Tone::Danger, cx),
        }
    }

    /// Con un espacio a la vista, el estado de cuenta solo cuenta sus facturas y usa los datos
    /// fiscales del cliente para ese espacio (las tres empresas de Patricio, cada una por su lado).
    fn statement_in_view(&self, st: schwarck_core::models::CustomerStatement) -> schwarck_core::models::CustomerStatement {
        match self.current_space() {
            Some(space) => spaces::statement_in_space(&st, &self.spaces, &space.id, &self.snapshot_all.projects),
            None => st,
        }
    }

    /// «Recordar por WhatsApp»: abre WhatsApp con el saldo escrito y deja el enlace copiado.
    /// Queda anotado en los recordatorios del cliente.
    pub fn send_whatsapp_reminder(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let st = match self.db.customer_statement(customer_id) {
            Ok(Some(st)) => self.statement_in_view(st),
            Ok(None) => return self.push_toast("Ese cliente ya no existe", Tone::Danger, cx),
            Err(e) => return self.push_toast(format!("No se pudo leer su saldo: {e}"), Tone::Danger, cx),
        };
        if st.total_due_usd <= 0.005 {
            return self.push_toast(format!("{} no debe nada", st.customer.name), Tone::Accent, cx);
        }
        let business = schwarck_core::negocio::text(&self.biz, "name");
        let (msg, url) = build_whatsapp_reminder(&st, &business);
        if let Err(e) = self.db.log_payment_reminder(&st, "whatsapp", &msg) {
            self.push_toast(format!("No se pudo anotar el recordatorio: {e}"), Tone::Warning, cx);
        }
        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
        cx.open_url(&url);
        let hint = if st.customer.phone.chars().any(|c| c.is_ascii_digit()) { "" } else { " Elige el contacto en WhatsApp: su ficha no tiene teléfono." };
        self.reload(format!("WhatsApp abierto con el saldo de USD {:.2}.{hint}", st.total_due_usd), Tone::Success, cx);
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

    pub fn logout(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.clear_auth_session();
        self.active_popover = None;
        self.reload("Sesión Supabase cerrada", Tone::Default, cx);
    }


    fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // La app no tiene atajos de teclado (Alan los quitó el 12 dic: Alt+número chocaba con la
        // @ de su teclado). Solo quedan Tab para moverse entre campos y Esc para cerrar.
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control;
        // Tab y Mayús+Tab pasan de un campo al siguiente (o al anterior), en los formularios y en
        // cualquier pantalla con campos. Nadie más usa Tab.
        if key == "tab" && !ctrl && !ev.keystroke.modifiers.alt && !ev.keystroke.modifiers.platform {
            let back = ev.keystroke.modifiers.shift;
            let step = |window: &mut Window, cx: &mut Context<Self>| if back { window.focus_prev(cx) } else { window.focus_next(cx) };
            step(window, cx);
            // Con una ventana encima, el foco da la vuelta dentro de ella y no se va a la pantalla de detrás.
            if self.active_modal.is_some() {
                let mut hops = 0;
                while !self.modal_scope.contains_focused(window, cx) && hops < 64 {
                    step(window, cx);
                    hops += 1;
                }
                if !self.modal_scope.contains_focused(window, cx) {
                    self.modal_scope.focus(window, cx);
                }
            }
            return;
        }
        if key == "escape" {
            if self.doc_edit.ask.is_some() {
                self.doc_edit.ask = None;
                cx.notify();
            } else if self.confirm_void.is_some() {
                self.confirm_void = None;
                cx.notify();
            } else if self.confirm_delete.is_some() {
                self.confirm_delete = None;
                cx.notify();
            } else if let Some(f) = self.hours_form.as_mut()
                && f.open.is_some()
            {
                f.open = None;
                cx.notify();
            } else if self.form_open_select.is_some() || self.form_open_date.is_some() {
                self.form_open_select = None;
                self.form_open_date = None;
                cx.notify();
            } else if self.active_modal.is_some() {
                self.close_modal(cx);
            } else if self.ed_escape(cx) {
            } else if let Some(d) = self.lead_detail.as_mut() {
                if d.date_open {
                    d.date_open = false;
                    cx.notify();
                } else {
                    self.close_lead_detail(cx);
                }
            } else if self.active_drawer.is_some() {
                self.close_drawer(cx);
            } else if self.floating_menu_open() {
                self.close_floating_menus(cx);
            } else if self.rich_link.is_some() {
                self.rich_link = None;
                cx.notify();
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

    /// Ancho útil de una pantalla: el de la ventana sin los márgenes, con el tope de `main-scroll`.
    pub fn content_w(&self) -> f32 {
        (self.view_w - 56.0).clamp(320.0, 1640.0)
    }

    /// Alto que le queda a una pieza que llega al fondo de la ventana con `above` px encima.
    pub fn fill_h(&self, above: f32) -> f32 {
        (self.view_h - above).clamp(320.0, 900.0)
    }

    fn render_section_body(&self, sec: Section, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        match sec {
            Section::Resumen => views::render_home(self, p, cx).into_any_element(),
            Section::Leads => views::render_leads(self, p, cx).into_any_element(),
            Section::Clientes => customers::render_customers(self, p, cx),
            Section::Propuestas => documents::render_documents(self, "proposal", p, cx),
            Section::Cotizaciones => documents::render_documents(self, "quote", p, cx),
            Section::Facturas => documents::render_documents(self, "invoice", p, cx),
            Section::Catalogo => servicios_view::render(self, p, cx),
            Section::Proyectos => projects::render_projects(self, p, cx),
            Section::Tareas => tasks::render_tasks(self, p, cx),
            Section::Horas => hours::render_hours(self, p, cx),
            Section::Paginas => pages_view::render_pages(self, p, cx),
            Section::Cobros => dinero_view::render_cobros(self, p, cx),
            Section::Gastos => dinero_view::render_gastos(self, p, cx),
            Section::Marketing => marketing_view::render_marketing(self, p, cx),
            Section::Portal => portal_view::render_portal(self, p, cx),
            Section::MiNegocio => negocio_view::render(self, p, cx),
            Section::Espacios => spaces_view::render(self, p, cx),
            Section::FormasCobro => formas_view::render(self, p, cx),
            Section::Biblioteca => biblioteca_view::render(self, p, cx),
            Section::Archivos => archivos_view::render(self, p, cx),
            Section::Copia => copia_view::render(self, p, cx),
        }
    }

    fn render_drawer(&self, target: &DrawerTarget, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let close = close_button("dr-close", p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.close_drawer(cx)))
            .into_any_element();

        match target {
            DrawerTarget::CatalogDemo => {
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_token(Gap::M)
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
            IslandPopover::Spaces => {
                let mut col = div()
                    .w(px(268.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(dropdown_section_header("Ver", p))
                    .child(
                        dropdown_item(
                            "sp-all",
                            Some(if self.space_filter.is_all() { IconName::CircleCheck } else { IconName::Circle }),
                            "Todos los espacios",
                            None,
                            None,
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.set_space_filter(SpaceFilter::All, cx))),
                    )
                    .child(div().my(px(3.0)).child(separator_h(p)));
                for (s, depth) in spaces::tree(&self.spaces, false) {
                    let id = s.id.clone();
                    let on = self.space_filter == SpaceFilter::One(id.clone());
                    let desc: Option<SharedString> = if !s.invoicing {
                        Some("Solo tareas y horas".into())
                    } else if !s.group.is_empty() {
                        Some(s.group.clone().into())
                    } else if s.internal {
                        Some("Trabajo interno".into())
                    } else {
                        None
                    };
                    col = col.child(div().pl(px(depth as f32 * 14.0)).child(
                        dropdown_item_lead(
                            ElementId::Name(format!("sp-{id}").into()),
                            Some(div().relative().child(marks::space_mark(s, 24.0)).when(on, |d| d.child(div().absolute().right(px(-3.0)).bottom(px(-3.0)).size(px(12.0)).rounded_full().bg(p.overlay).flex().items_center().justify_center().child(icon(IconName::CircleCheck, 12.0, p.accent)))).into_any_element()),
                            format!("{} · {}", s.key, s.name),
                            desc,
                            None,
                            false,
                            p,
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.set_space_filter(SpaceFilter::One(id.clone()), cx))),
                    ));
                }
                col = col.child(div().my(px(3.0)).child(separator_h(p))).child(
                    dropdown_item("sp-manage", Some(IconName::Gear), "Gestionar espacios…", None, None, false, p).on_click(cx.listener(|this, _ev, _w, cx| {
                        this.active_popover = None;
                        this.go_section(Section::Espacios, cx);
                    })),
                );
                (262.0, popover_surface(anim_id, 280.0, col.into_any_element(), p).into_any_element())
            }
            IslandPopover::Alerts => {
                let mut col = div().w(px(340.0)).p_token(Gap::S).flex().flex_col().gap(px(10.0)).child(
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
                    // Cada aviso abre lo suyo (la factura, el lead, la tarea…) y se puede descartar.
                    for (i, n) in self.notifications.iter().take(6).enumerate() {
                        let open_id = n.id.clone();
                        let dismiss_id = n.id.clone();
                        let hover = p.surface_tertiary;
                        col = col.child(
                            div()
                                .id(ElementId::Name(format!("ntf-{i}").into()))
                                .px_token(Gap::S)
                                .py(px(6.0))
                                .rounded_token(Radius::Control)
                                .bg(p.surface_secondary)
                                .hover(move |st| st.bg(hover))
                                .cursor_pointer()
                                .flex()
                                .items_start()
                                .gap(px(6.0))
                                .on_click(cx.listener(move |this, _ev, w, cx| this.open_notification(&open_id, w, cx)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(n.title.clone()))
                                        .child(div().text_xs().text_color(p.muted).child(n.body.clone())),
                                )
                                .child(
                                    icon_button(ElementId::Name(format!("ntf-x-{i}").into()), IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p)
                                        .tip("Descartar", p)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                                            cx.stop_propagation();
                                            this.dismiss_notification(&dismiss_id, cx);
                                        })),
                                ),
                        );
                    }
                    if self.notifications.len() > 6 {
                        col = col.child(div().px_token(Gap::S).text_xs().text_color(p.muted).child(format!("Y {} más.", self.notifications.len() - 6)));
                    }
                }
                col = col.child(separator_h(p)).child(
                    dropdown_item("pop-open-dnd", Some(IconName::Sliders), "Configurar Modo Turno", None, None, false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.go_section(Section::MiNegocio, cx);
                            this.neg_go_tab("escritorio", cx);
                        })),
                );
                (210.0, popover_surface(anim_id, 352.0, col.into_any_element(), p).into_any_element())
            }
            IslandPopover::Timer => (176.0, self.render_timer_popover(anim_id, p, cx)),
            IslandPopover::Create => (70.0, self.render_create_panel(anim_id, p, cx)),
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
                    .gap_token(Gap::S)
                    .child(div().px(px(6.0)).flex().items_center().justify_between().child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Tema")).child(theme_grp))
                    .child(
                        div()
                            .px_token(Gap::S)
                            .py_token(Gap::S)
                            .rounded_token(Radius::Control)
                            .bg(p.surface_secondary)
                            .flex()
                            .items_center()
                            .gap_token(Gap::S)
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

    fn render_modal(&self, kind: ModalKind, p: Palette, vh: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let modal_id = ElementId::Name(format!("modal-anim-{}", self.modal_seq).into());
        if kind == ModalKind::LostLead {
            return lead_dialogs::render_lost_dialog(self, p, cx);
        }
        if kind == ModalKind::LeadOnboarding {
            return lead_dialogs::render_lead_onboarding(self, p, vh, cx);
        }
        if kind == ModalKind::NewProject {
            return projects::render_project_wizard(self, p, vh, cx);
        }
        if kind == ModalKind::NewTask {
            return self.render_task_wizard(p, vh, cx);
        }
        if kind == ModalKind::TaskSummary {
            return self.render_task_summary_modal(p, vh, cx);
        }
        if kind == ModalKind::BusinessBrief {
            return dinero_view::render_business_brief_modal(self, p, vh, cx);
        }
        if kind == ModalKind::HoursEntry {
            return hours::render_hours_form(self, p, vh, cx);
        }
        if kind == ModalKind::PortalPerms {
            return portal_view::render_perms_dialog(self, p, vh, cx);
        }
        if kind == ModalKind::PortalNew {
            return portal_view::render_new_portal(self, p, vh, cx);
        }
        if kind == ModalKind::PortalCreds {
            return portal_view::render_creds(self, p, vh, cx);
        }
        if kind == ModalKind::PortalNewUser {
            return portal_view::render_new_user(self, p, vh, cx);
        }
        if kind == ModalKind::PortalClaude {
            return portal_view::render_claude(self, p, vh, cx);
        }
        if kind == ModalKind::LibEdit {
            return biblioteca_view::render_edit(self, p, vh, cx);
        }
        if kind == ModalKind::PayEdit {
            return formas_view::render_edit(self, p, vh, cx);
        }

        if kind == ModalKind::WidgetGallery {
            // `Gallery` de `Inicio.jsx`: `Modal.Dialog sm:max-w-[760px]`, cabecera con texto de ayuda y
            // `Modal.Body px-1` > `ScrollShadow max-h-[62vh]` > `ul grid gap-2 p-1 sm:grid-cols-2`. Tocar uno
            // libre lo añade al final y cierra; los que ya están salen apagados y no responden.
            let board = self.boards.gallery.unwrap_or(&views::HOME_BOARD);
            let layout = self.wb_layout(board);
            let items = board.catalog.iter().map(|w| {
                let used = layout.iter().any(|s| s.id == w.id);
                let (wid, wtitle) = (w.id, w.title);
                let hover_bg = p.surface_tertiary;
                let title = div()
                    .flex()
                    .items_center()
                    .gap_token(Gap::S)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(w.title)
                    .children(used.then(|| hero_chip("Ya está", Tone::Success, ChipVariant::Soft, Some(IconName::Check), false, p)));
                let sizes = div().mt(px(4.0)).flex().gap_token(Gap::Xs).children(w.sizes.iter().map(|sz| {
                    div()
                        .px(px(6.0))
                        .rounded_token(Radius::Sm)
                        .bg(p.surface)
                        .text_token(schwarck_ui::TextStyle::Micro)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(sz.to_uppercase())
                }));
                div()
                    .id(ElementId::Name(format!("wg-add-{wid}").into()))
                    .w_full()
                    .h_full()
                    .flex()
                    .items_start()
                    .gap_token(Gap::M)
                    .rounded_token(Radius::Card)
                    .bg(p.surface_secondary)
                    .p_token(Gap::M)
                    .text_color(p.muted)
                    .when(used, |el| el.opacity(0.6))
                    .when(!used, |el| {
                        el.cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.wb_add(board, wid, cx);
                                this.close_modal(cx);
                                this.push_toast(format!("«{wtitle}» añadido al final"), Tone::Success, cx);
                            }))
                    })
                    .child(div().flex_none().size(px(40.0)).rounded_token(Radius::Control).bg(p.surface).flex().items_center().justify_center().child(icon(w.icon, 20.0, p.muted)))
                    .child(div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(2.0)).child(title).child(div().text_xs().child(w.desc)).child(sizes))
                    .children((!used).then(|| div().flex_none().child(icon(IconName::Plus, 16.0, p.muted))))
            });
            let card = div()
                .relative()
                .w(px(760.0))
                .rounded_token(Radius::Panel)
                .bg(p.overlay)
                .p_token(Gap::Xl)
                .shadow(p.overlay_shadow())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_token(Gap::M)
                        .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Añadir un widget"))
                        .child(muted_text("Elige qué quieres ver en este tablero. Luego lo cambias de tamaño o de sitio.", p)),
                )
                .child(
                    scroll_shadow("wg-gallery-ss", div()
                        .id(("wg-gallery-scroll", self.modal_seq))
                        .mt(px(8.0))
                        .mx(px(-3.0))
                        .px_token(Gap::Xs)
                        .py(px(3.0))
                        .max_h(px((vh * 0.62).max(240.0)))
                        .overflow_y_scroll()
                        .child(div().w_full().p_token(Gap::Xs).grid().grid_cols(2).gap_token(Gap::S).children(items)), ScrollAxis::Vertical, p.overlay),
                )
                .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("wg-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))));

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
            // `NewProposal` (`Editor.jsx:651-697`): un `FormModal` con la ayuda y el `radiogroup` de plantillas.
            let chosen = self.proposal_template;
            let accent_border = p.accent;
            let default_border = p.surface_tertiary;
            let options = forms::PROPOSAL_TEMPLATES.iter().map(|&(key, label, title, _)| {
                let on = chosen == key;
                div()
                    .id(ElementId::Name(format!("pt-{key}").into()))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_token(Gap::Xs)
                    .rounded_token(Radius::Card)
                    .border_2()
                    .p_token(Gap::M)
                    .cursor_pointer()
                    .when(on, |el| el.border_color(accent_border).bg(p.accent.opacity(0.08)))
                    .when(!on, |el| el.border_color(gpui::transparent_black()).bg(p.surface_secondary).hover(move |s| s.border_color(default_border)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.proposal_template = key;
                        cx.notify();
                    }))
                    .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(label))
                    .child(div().text_xs().text_color(p.muted).child(if title.is_empty() { "Solo introducción y precio" } else { title })).pressable(None, 16.0, p)
            });
            let body = div()
                .w_full()
                .flex()
                .flex_col()
                .gap_token(Gap::L)
                .text_color(p.muted)
                .child(div().text_sm().child("Empieza desde una plantilla con objetivos, alcance y calendario. Todo se puede cambiar en la propia hoja."))
                .child(div().w_full().grid().grid_cols(2).gap_token(Gap::S).children(options));
            let card = div()
                .relative()
                .w(px(560.0))
                .rounded_token(Radius::Panel)
                .bg(p.overlay)
                .shadow(p.overlay_shadow())
                .p_token(Gap::Xl)
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Nueva propuesta"))
                .child(
                    scroll_shadow("pt-body-ss", div()
                        .id(("pt-body", self.modal_seq))
                        .mt(px(8.0))
                        .mx(px(-3.0))
                        .max_h(px((vh * 0.68).max(240.0)))
                        .overflow_y_scroll()
                        .child(body.px_token(Gap::Xs).py(px(7.0))), ScrollAxis::Vertical, p.overlay),
                )
                .child(
                    div()
                        .mt(px(20.0))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_token(Gap::S)
                        .child(hero_button("pt-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))))
                        .child(hero_button("pt-submit", "Crear propuesta", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                            let key = this.proposal_template;
                            this.create_proposal_from_template(key, cx);
                        }))),
                )
                .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("pt-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))));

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
            // `Modal.Container placement="top"` + `Modal.Dialog sm:max-w-[560px]` con `SearchField` y
            // `ListBox` dentro de `ScrollShadow max-h-[55vh]`.
            let q = self.in_1.read(cx).value().to_string();
            let hits = self.palette_results(&q);
            let focused = self.focused_input == Some(self.in_1.entity_id());
            let clear = (!q.is_empty()).then(|| {
                search_clear_button("pal-clear", p)
                    .on_click(cx.listener(|this, _ev, window, cx| {
                        this.in_1.update(cx, |s, cx| {
                            s.set_value("", window, cx);
                            s.focus(window, cx);
                        });
                    }))
                    .into_any_element()
            });
            let field = hero_search_field(Input::new(&self.in_1).appearance(false).pl(px(8.0)).pr(px(8.0)).py_token(Gap::S).size_full().into_any_element(), clear, focused, p);
            let list: AnyElement = if hits.is_empty() {
                div().p_token(Gap::L).text_center().text_sm().text_color(p.muted).child(format!("Nada coincide con «{q}».")).into_any_element()
            } else {
                scroll_shadow("pal-results-ss", div()
                    .id(("pal-results", self.modal_seq))
                    .track_scroll(&self.palette_scroll)
                    .max_h(px(vh * 0.55))
                    .overflow_y_scroll()
                    .w_full()
                    .p_token(Gap::Xs)
                    .flex()
                    .flex_col()
                    .gap_token(Gap::Xs)
                    .children(hits.into_iter().enumerate().map(|(i, h)| {
                        let target = h.target.clone();
                        hero_list_item_sel(ElementId::Name(format!("pal-{}", h.id).into()), h.label, Some(h.sub.into()), i == self.palette_sel, p)
                            .on_click(cx.listener(move |this, _ev, window, cx| this.palette_go(target.clone(), window, cx)))
                    })), ScrollAxis::Vertical, p.overlay).handle(&self.palette_scroll)
                    .into_any_element()
            };
            let card = div()
                .w(px(560.0))
                .rounded_token(Radius::Panel)
                .bg(p.overlay)
                .p_token(Gap::Xl)
                .shadow(p.overlay_shadow())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Antes que el campo: ↑/↓ eligen fila e Intro la abre (`ListBox` con teclado).
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    if matches!(key, "up" | "down" | "enter") && this.palette_key(key, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .flex()
                .flex_col()
                .gap_token(Gap::M)
                .child(field)
                .child(list);

            return div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop)
                .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
                .flex()
                .items_start()
                .justify_center()
                .pt(px(40.0))
                .child(animate_modal_enter(modal_id, card));
        }

        let card = if matches!(kind, ModalKind::NewCustomer | ModalKind::EditCustomer) && self.customer_modal.is_some() {
            self.render_customer_modal_card(p, vh, cx)
        } else {
            self.render_form_card(kind, p, vh, cx)
        };
        let backdrop = div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(p.backdrop)
            .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
            .flex()
            .items_center()
            .justify_center()
            .child(animate_modal_enter(modal_id, card));
        // «Cliente nuevo» desde el asistente: el `CustomerForm` va encima y tapa los clics del de abajo.
        if kind == ModalKind::NewCustomer && self.project_wizard.as_ref().is_some_and(|w| w.customer_open) {
            return div()
                .id("modal-stack")
                .absolute()
                .inset_0()
                .child(projects::render_project_wizard(self, p, vh, cx))
                .child(div().absolute().inset_0().occlude().child(backdrop));
        }
        backdrop
    }
}

impl Render for SchwarckApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let vh = f32::from(window.viewport_size().height);
        self.view_w = f32::from(window.viewport_size().width);
        self.view_h = vh;
        // El editor abierto: carga el documento nuevo o vuelve a leer el que cambió fuera.
        self.ed_sync(window, cx);
        // Identidad del Portal: los campos de texto del portal elegido.
        self.portal_fill_inputs(window, cx);
        // Mi negocio: los campos con lo guardado y el foco que pidió la ficha.
        if self.active_section == Section::MiNegocio {
            self.neg_fill_inputs(window, cx);
        }
        // La ficha de una tarea: carga sus campos al abrir otra; lo mismo con una página.
        self.task_sync(window, cx);
        self.page_sync(window, cx);
        self.mk_sync(window, cx);
        // Un temporizador en marcha (de antes de abrir la app o de la web) cuenta los segundos.
        if !self.timer_ticking && self.timer_is_running() {
            self.ensure_timer_ticker(cx);
        }
        if self.ventas_search_for != Some(self.active_section) {
            self.ventas_search_for = Some(self.active_section);
            let placeholder = ventas_search_placeholder(self.active_section);
            self.in_ventas_search.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.set_placeholder(placeholder, window, cx);
            });
        }
        // Campo con el foco: los marcos HeroUI pintan su `ring-2 ring-focus` con este dato.
        self.focused_input = self
            .form_inputs
            .iter()
            .chain([&self.in_pass, &self.in_1, &self.in_ventas_search, &self.in_lost_other, &self.in_onb_project])
            .chain(self.lead_form.inputs())
            .chain(self.doc_edit.ui_inputs())
            .chain(self.wiz.inputs())
            .chain(self.task_in.inputs())
            .chain(self.pages_ui.inputs())
            .chain(self.mk.inputs())
            .chain(self.neg.inputs())
            .chain(self.lib.inputs())
            .chain(self.formas.inputs())
            .chain([&self.rich_link_url, &self.hours_note])
            .chain(self.hours_form.iter().flat_map(|f| f.inputs()))
            .map(|e| (e.entity_id(), e.read(cx).focus_handle(cx)))
            .chain(
                self.form_areas
                    .iter()
                    .chain(std::iter::once(&self.in_home_notes))
                    .chain(self.lead_form.areas())
                    .chain(self.wiz.areas())
                    .chain(self.task_in.areas())
                    .chain([&self.pages_ui.block, &self.mk.script, &self.mk.copy_ig, &self.mk.copy_fb_in, &self.mk.notes])
                    .chain(self.mk.b_areas.iter().map(|(_, e)| e))
                    .chain(self.neg.text_areas())
                    .chain(self.lib.text_areas())
                    .map(|e| (e.entity_id(), e.read(cx).focus_handle(cx))),
            )
            .find(|(_, h)| h.is_focused(window))
            .map(|(id, _)| id);
        let active_sec = self.active_section;
        let active_area = active_sec.area();
        let active_area_idx = Area::ALL.iter().position(|a| *a == active_area).unwrap_or(0);
        let area_sections = active_area.sections();
        let active_sec_idx = area_sections.iter().position(|s| *s == active_sec).unwrap_or(0);
        let (create_label, create_kind) = self.resolve_primary_create();
        // La barra en una ventana estrecha: primero «Nueva publicación» se queda en «Nueva» y después
        // las zonas, en su icono (menos la abierta).
        let create_label = if self.view_w < 1180.0 { create_label.split(' ').next().unwrap_or(create_label) } else { create_label };
        let zone_names = self.view_w >= 1090.0;
        let alerts_count = self.notifications.len();
        let space_label = self.current_space().map(|s| s.key.clone()).unwrap_or_else(|| "Todos".into());
        // La marca del espacio que se ve (o la carpeta de «Todos»).
        let space_lead = match self.current_space() {
            Some(s) => marks::space_mark(s, 18.0),
            None => icon(IconName::Folder, 15.0, if self.active_popover == Some(IslandPopover::Spaces) { p.accent_soft_fg } else { p.fg }).into_any_element(),
        };
        let timer_active = self.timer_is_active();
        let timer_running = self.timer_is_running();

        let is_doc_editor = self.editing_doc_id.is_some();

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
                    let on = i == active_area_idx;
                    tab_item(ElementId::Name(format!("zone-{}", area.label()).into()), Some(area.icon()), if on || zone_names { area.label() } else { "" }, on, TabsVariant::Track, p)
                        .when(!on && !zone_names, |d| d.tip(area.label(), p))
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
                        .h_control(ControlSize::Sm)
                        .px(px(10.0))
                        .rounded_tl(px(16.0))
                        .rounded_bl(px(16.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_hover).rounded_tl(px(16.0)).rounded_bl(px(16.0)))
                        .active(move |s| s.bg(p.surface_hover).opacity(0.88).rounded_tl(px(16.0)).rounded_bl(px(16.0)))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Timer, cx)))
                        .child(if timer_running {
                            animate_live_dot("isl-t-dot", div().size(px(7.0)).rounded_full().bg(p.success)).into_any_element()
                        } else {
                            div().size(px(7.0)).rounded_full().bg(p.warning).into_any_element()
                        })
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(if timer_running { p.fg } else { p.muted }).child(self.timer_clock_text()))
                        .ripple_corners(schwarck_ui::ripple_color(p), gpui::Corners { top_left: 16.0, top_right: 0.0, bottom_right: 0.0, bottom_left: 16.0 })
                        .into_any_element(),
                    button_group_separator(false, p).into_any_element(),
                    div()
                        .id("isl-tm-pause")
                        .h_control(ControlSize::Sm)
                        .px_token(Gap::S)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_hover))
                        .active(move |s| s.bg(p.surface_hover).opacity(0.88))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _ev, _w, cx| this.pause_or_resume_timer(cx)))
                        .child(icon(if timer_running { IconName::Pause } else { IconName::Play }, 13.0, p.fg))
                        .ripple_corners(schwarck_ui::ripple_color(p), gpui::Corners::all(0.0))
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
            icon_pill("isl-tm-start", IconName::Clock, None, self.active_popover == Some(IslandPopover::Timer), p)
                .tip("Temporizador", p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Timer, cx)))
                .into_any_element()
        };

        let create_split = SplitButton::new("isl-create", create_label, p)
            .icon(IconName::Plus)
            .variant(BtnVariant::Primary)
            .size(ControlSize::Sm)
            .chevron_tip("Todo lo que puedes crear")
            .on_primary(shared::cb0(cx, move |this, w, cx| this.open_modal(create_kind, w, cx)))
            .on_toggle(shared::cb0(cx, |this, _w, cx| this.toggle_popover(IslandPopover::Create, cx)));

        let (sync_text, sync_tone) = self.sync_state();
        let sync_btn = div()
            .id("isl-sync")
            .w(px(32.0))
            .h_control(ControlSize::Sm)
            .rounded_full()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |s| s.bg(p.surface_tertiary))
            .on_click(cx.listener(|this, _ev, w, cx| {
                if this.sync_needs_login() { this.open_modal(ModalKind::Login, w, cx); } else { this.trigger_sync(cx); }
            }))
            .tip(if self.files_flushing { "Subiendo archivos…".to_string() } else { sync_text }, p)
            .child(if (self.syncing && self.sync_loud) || self.files_flushing {
                spinner_icon(15.0, p.accent).into_any_element()
            } else {
                icon(IconName::CloudCheck, 16.0, sync_tone.map_or(p.muted, |t| p.tone_fg(t))).into_any_element()
            });

        let incoming_body = if self.show_ui_catalog {
            catalog_view::render_ui_catalog(self, p, cx).into_any_element()
        } else if is_doc_editor {
            self.render_doc_editor(window, cx)
        } else {
            self.render_section_body(active_sec, p, cx)
        };

        let in_anim_id = ElementId::Name(format!("scr-in-{}-{}-{}", self.nav_seq, self.show_ui_catalog, is_doc_editor).into());
        let mut stage = div().relative().w_full();

        // La pantalla que se va se desvanece debajo y sin responder: encima, se quedaba con los clics
        // de la nueva mientras duraba la animación.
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
            stage = stage.child(div().absolute().inset_0().block_mouse_except_scroll());
        }
        let stage = stage.child(div().relative().w_full().child(animate_screen_fade_in(in_anim_id, div().w_full().child(incoming_body))));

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
                scroll_shadow("main-scroll-ss", div()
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
                    ), ScrollAxis::Vertical, p.bg).handle(&self.main_scroll),
            )
            // Isla flotante superior superpuesta en absoluto (`sw-glass` translúcida sobre el contenido,
            // capa diferida prioridad 26 para estar siempre por encima de menús de widgets y debajo de popovers de isla)
            .child(
                deferred(
                    div()
                        .id("island-drag")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .px_token(Gap::Xl)
                        .pt_token(Gap::M)
                        .flex()
                        .justify_center()
                        // Lo que rodea a la isla arrastra la ventana.
                        .window_control_area(gpui::WindowControlArea::Drag)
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
                                .gap_token(Gap::S)
                                // Logo + slider de zonas. Están dentro de la zona que arrastra la ventana, así que
                                // tienen que quedarse con el clic (ver `claim_island_clicks`): si no, Windows lo toma
                                // como el inicio de un arrastre y el slider no cambia de zona.
                                .child(
                                    claim_island_clicks(div().id("island-left").flex().items_center().gap_token(Gap::S))
                                    // `<a href="#/inicio" className="rounded-full p-1"><img src="/favicon.svg" width="30" /></a>`.
                                    .child(
                                        div()
                                            .id("brand-logo")
                                            .flex_none()
                                            .rounded_full()
                                            .p_token(Gap::Xs)
                                            .cursor_pointer()
                                            .child(schwarck_ui::brand_logo(30.0))
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Resumen, cx))).pressable(None, 999.0, p),
                                    )
                                    .child(zone_tabs),
                                )
                                // El hueco de la isla también arrastra la ventana.
                                .child(div().id("island-gap").flex_1().h_control(ControlSize::Md).window_control_area(gpui::WindowControlArea::Drag))
                                // Controles de la derecha: igual que el slider, se quedan con el clic.
                                .child(
                                    claim_island_clicks(div().id("island-right").flex().items_center().gap_token(Gap::S))
                                    // El espacio que se ve: Todos, GTC, PBR, FFH, TSM o Estudio.
                                    .child(
                                        icon_pill_lead("isl-space", space_lead, Some(space_label.into()), self.active_popover == Some(IslandPopover::Spaces), p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Spaces, cx))),
                                    )
                                    .child(
                                        icon_pill("isl-search", IconName::Magnifier, None, false, p).tip("Buscar y acciones", p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::CommandPalette, w, cx))),
                                    )
                                    .child(badge_anchor(
                                        icon_pill("isl-alerts", if self.dnd_status.active { IconName::BellSlash } else { IconName::Bell }, None, self.active_popover == Some(IslandPopover::Alerts), p).tip("Avisos", p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Alerts, cx)))
                                            .into_any_element(),
                                        (alerts_count > 0).then(|| alerts_count.to_string().into()),
                                        if self.dnd_status.active { Tone::Warning } else { Tone::Danger },
                                        p,
                                    ))
                                    .child(schwarck_ui::bounds_anchor(self.timer_btn_bounds.clone(), timer_el))
                                    .child(sync_btn)
                                    .child(create_split)
                                    .child(
                                        icon_pill("isl-account", IconName::Display, None, self.active_popover == Some(IslandPopover::Account), p).tip("Cuenta, tema y ajustes", p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Account, cx))),
                                    )
                                    // Minimizar y cerrar la app (la ventana ya no lleva la barra de Windows).
                                    .child(
                                        icon_pill("isl-min", IconName::Minus, None, false, p).tip("Minimizar", p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|_this, _ev, window, _cx| window.minimize_window())),
                                    )
                                    .child(
                                        icon_pill("isl-close", IconName::Xmark, None, false, p).tip("Cerrar Schwarck", p)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(|this, _ev, _w, cx| this.quit_app(cx))),
                                    ),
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
                        action_bar_button("hab-pay", IconName::CircleDollar, format!("Cobrar (${due_sum:.2})"), false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_collect_invoices(ids_pay.clone(), cx)))
                        .into_any_element(),
                    );
                    bulk_actions.push(
                        action_bar_button("hab-wa", IconName::Comment, "WhatsApp", false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_copy_whatsapp_reminders(ids_wa.clone(), cx)))
                            .into_any_element(),
                    );
                    if ids_vec.len() == 1 {
                        let first_id = ids_vec[0].clone();
                        bulk_actions.push(
                            action_bar_button("hab-open", IconName::ArrowUpRightFromSquare, "Abrir", false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.selected_ids.clear();
                                    this.home_bulk_kind = None;
                                    this.open_doc(&first_id, cx);
                                }))
                                .into_any_element(),
                        );
                    }
                    bulk_actions.push(
                        action_bar_button("hab-void", IconName::Xmark, "Anular", true, p)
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
                        action_bar_button("htab-done", IconName::CircleCheck, "Marcar hechas", false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_status(ids_done.clone(), "done", cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        action_bar_button("htab-doing", IconName::Play, "En curso", false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_status(ids_doing.clone(), "doing", cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        action_bar_button("htab-today", IconName::Calendar, "Para hoy", false, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_tasks_due_today(ids_today.clone(), cx)))
                            .into_any_element(),
                    );
                    bulk_actions.push(
                        action_bar_button("htab-del", IconName::TrashBin, "Eliminar", true, p)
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
                                action_bar_clear("hab-clear", p)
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
                    action_bar_button("ab-ld-prop", IconName::PaperPlane, "A Propuesta", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_stage(ids_prop.clone(), "proposal", cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-ld-won", IconName::CircleCheck, "Ganado", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_stage(ids_won.clone(), "won", cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-ld-today", IconName::Calendar, "Para hoy", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bulk_set_leads_followup_today(ids_today.clone(), cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-ld-csv", IconName::ArrowDownToLine, "CSV", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_selected_csv(tbl, cx)))
                        .into_any_element(),
                );
            }
            if tbl == "crm_customers" {
                bulk_actions.push(
                    action_bar_button("ab-csv", IconName::ArrowDownToLine, "Exportar CSV", false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.export_customers_csv(cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-mails", IconName::Envelope, "Copiar correos", false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.copy_customer_mails(cx)))
                        .into_any_element(),
                );
            }
            if tbl == "crm_docs" {
                // `bulkActions` de `Documentos.jsx:291`: CSV, números y anular (confirmado).
                let doc_type = documents::section_doc_type(active_sec);
                bulk_actions.push(
                    action_bar_button("ab-dcsv", IconName::ArrowDownToLine, "Exportar CSV", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_docs_csv(doc_type, cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-nums", IconName::Copy, "Copiar números", false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.copy_doc_numbers(doc_type, cx)))
                        .into_any_element(),
                );
                bulk_actions.push(
                    action_bar_button("ab-void", IconName::Xmark, "Anular", true, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.request_bulk_void(doc_type, cx)))
                        .into_any_element(),
                );
            }
            // Clientes y documentos no se borran desde la barra (la web no lo ofrece).
            if tbl != "crm_customers" && tbl != "crm_docs" {
                bulk_actions.push(
                    action_bar_button("ab-del", IconName::TrashBin, "Eliminar", true, p)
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
            }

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
                            action_bar_clear("ab-clear", p)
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

        // Tareas y Horas: la `ActionBar` de lo marcado.
        let screen_bar = match active_sec {
            Section::Tareas => tasks::action_bar(self, p, cx),
            Section::Horas if self.active_modal.is_none() => hours::action_bar(self, p, cx),
            Section::Gastos if self.active_modal.is_none() && self.confirm_delete.is_none() => dinero_view::action_bar(self, p, cx),
            _ => None,
        };
        if let Some(bar) = screen_bar {
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .bottom(px(24.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(bar)),
                )
                .with_priority(35),
            );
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
                .child(schwarck_ui::island_popover_frame(
                    66.0,
                    (pop == IslandPopover::Timer).then(|| {
                        schwarck_ui::centered_popover_left(self.timer_btn_bounds.get(), 348.0, self.view_w, right_px)
                    }),
                    right_px,
                    content,
                ));
        }

        // El editor de documentos: su barra, la navegación de abajo, el panel como hoja y sus diálogos.
        if is_doc_editor && !self.show_ui_catalog {
            root = self.render_doc_editor_overlays(root, window, cx);
        }

        // Fase P3: Drawer lateral derecho (prioridad 40 sobre popovers e isla)
        if let Some(ref dr) = self.active_drawer {
            root = root.child(deferred(self.render_drawer(dr, p, cx)).with_priority(40));
        }

        // Ficha flotante de tarea: se abre desde cualquier vista sin saltar a pantalla completa.
        if let Some(ref tid) = self.task_page {
            let vw = f32::from(window.viewport_size().width);
            root = root.child(deferred(self.render_task_detail_modal(tid, p, vw, vh, cx)).with_priority(42));
        }

        // Ficha del lead: debajo de sus propios diálogos («Perdido», onboarding) y del `AlertDialog`.
        if self.lead_detail.is_some() {
            let vw = f32::from(window.viewport_size().width);
            root = root.child(deferred(lead_dialogs::render_lead_modal(self, p, vw, vh, cx)).with_priority(44));
        }

        if let Some(modal) = self.active_modal {
            let scope = div().absolute().inset_0().track_focus(&self.modal_scope).child(self.render_modal(modal, p, vh, cx));
            // El velo de detrás entra con un fundido corto en vez de aparecer de golpe.
            let scope = gpui::AnimationExt::with_animation(
                scope,
                ElementId::Name(format!("modal-veil-{}", self.modal_seq).into()),
                gpui::Animation::new(Duration::from_millis(140)).with_easing(schwarck_ui::ease_out_fluid),
                |this, delta| this.opacity(delta),
            );
            root = root.child(deferred(scope).with_priority(45));
        }

        // Fase P3: AlertDialog destructivo (prioridad 50 sobre modales y drawers)
        if let Some(ref req) = self.confirm_delete {
            root = root.child(
                deferred(alert_dialog_shell(
                    self.alert_seq,
                    req.heading.clone(),
                    req.message.clone(),
                    hero_button_md("ad-cancel", None, "Cancelar", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.confirm_delete = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                    hero_button_md(
                        "ad-confirm",
                        None,
                        match req.table {
                            "crm_time_entries" => "Borrar",
                            "crm_expenses" if !req.close_editor => "Borrar",
                            "__brand_asset__" | "__brand_svg__" => "Quitar",
                            "__timer__" => "Descartar",
                            "__portal__" => "Borrar todo",
                            "__portal_leave__" => "Quitar",
                            "__portal_pass__" => "Crear",
                            "__portal_user__" => "Borrar",
                            "__portal_ident__" => "Cambiar",
                            "__portal_mcp_new__" => "Cambiar",
                            "__portal_mcp_off__" => "Desconectar",
                            "__neg_file__" => "Quitar",
                            "__lib_section__" | "__lib_block__" => "Quitar",
                            "__bk_restore__" => "Restaurar",
                            _ => "Eliminar",
                        },
                        BtnVariant::Danger,
                        p,
                    )
                        .on_click(cx.listener(|this, _ev, _w, cx| this.confirm_delete_now(cx)))
                        .into_any_element(),
                    p,
                ))
                .with_priority(50),
            );
        }

        // `ConfirmDialog` de «Anular» (`Documentos.jsx:299`).
        if let Some(ref req) = self.confirm_void {
            root = root.child(
                deferred(alert_dialog_shell(
                    self.alert_seq,
                    req.title.clone(),
                    "Dejan de contar en las cifras y no se pueden pagar ni firmar. Se pueden volver a borrador después.",
                    hero_button_md("av-cancel", None, "Cancelar", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.confirm_void = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                    hero_button_md("av-confirm", None, "Anular", BtnVariant::Danger, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.confirm_void_now(cx)))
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
                        .child(Toast::new(seq, msg.clone(), p).tone(tone).leaving(self.toast_leaving)),
                )
                .with_priority(55),
            );
        }

        root
    }
}

fn main() {
    // Guarda cualquier pánico no controlado en `%LOCALAPPDATA%/Schwarck/crash.log` (junto al hook por defecto)
    // para diagnosticar cierres en Windows aunque el ejecutable release no tenga consola.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(base) = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("HOME"))
            .map(std::path::PathBuf::from)
        {
            let dir = base.join("Schwarck");
            let _ = std::fs::create_dir_all(&dir);
            let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
            let line = format!("[{ts}] PANIC: {info}\n");
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("crash.log")).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
        prev_hook(info);
    }));

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);
        // Inter y Anton, incrustadas: la misma letra que la web sin depender del equipo.
        schwarck_ui::load_fonts(cx);
        // Abre con el tamaño (y el maximizado) con que se cerró la última vez.
        let saved = default_db_path()
            .ok()
            .and_then(|p| LocalDb::open(&p).ok())
            .and_then(|db| db.get_meta(WINDOW_META).ok().flatten())
            .and_then(|s| decode_window(&s));
        let (w, h, max) = saved.unwrap_or((1400.0, 880.0, false));
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(if max { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
                // Sin la barra de título de Windows: la isla de arriba hace de barra (se arrastra
                // desde sus márgenes y su hueco, doble clic maximiza o restaura) y se sigue
                // pudiendo redimensionar y encajar con el «snap» de Windows.
                titlebar: Some(gpui::TitlebarOptions { title: Some("Schwarck".into()), appears_transparent: true, traffic_light_position: None }),
                // Por debajo de esto la barra y las tarjetas ya no caben.
                window_min_size: Some(size(px(900.0), px(560.0))),
                ..Default::default()
            },
            |window, cx| {
                // Nombre en la barra de tareas y en Alt+Tab.
                window.set_window_title("Schwarck");
                let view = cx.new(|cx| SchwarckApp::new(window, cx));
                view.update(cx, |app, cx| app.start_auto_sync(window, cx));
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
                cx.new(|cx| Root::new(view, window, cx))
            },
        );
    });
}

#[cfg(all(test, windows))]
mod font_tests {
    use gpui::{FontRun, FontWeight, font, px};

    /// Inter es variable: DirectWrite tiene que dar un ancho distinto (y creciente) para 400, 500
    /// y 600 desde el archivo cargado en memoria, y Anton tiene que existir con su nombre.
    #[test]
    fn embedded_inter_and_anton_load_with_their_weights() {
        // La plataforma «headless» no trae texto: la normal sí (DirectWrite), sin abrir ventanas.
        let ts = gpui_platform::current_platform(false).text_system();
        ts.add_fonts(schwarck_ui::font_data()).expect("las fuentes se cargan");
        let names = ts.all_font_names();
        assert!(names.iter().any(|n| n == "Inter"), "Inter no aparece: {names:?}");
        assert!(names.iter().any(|n| n == "Anton"), "Anton no aparece: {names:?}");
        let text = "Facturación de horas 0123456789 Schwarck";
        let measure = |family: &str, weight: FontWeight| {
            let mut f = font(family.to_string());
            f.weight = weight;
            let id = ts.font_id(&f).expect("la fuente se encuentra");
            (id, f32::from(ts.layout_line(text, px(16.0), &[FontRun { len: text.len(), font_id: id }]).width))
        };
        let (id4, w4) = measure("Inter", FontWeight::NORMAL);
        let (id5, w5) = measure("Inter", FontWeight::MEDIUM);
        let (id6, w6) = measure("Inter", FontWeight::SEMIBOLD);
        let (_, w7) = measure("Inter", FontWeight::BOLD);
        eprintln!("Inter 400 {w4:.2} px · 500 {w5:.2} px · 600 {w6:.2} px · 700 {w7:.2} px");
        assert!(id4 != id5 && id5 != id6, "los pesos dan la misma fuente: {id4:?} {id5:?} {id6:?}");
        assert!(w4 < w5 && w5 < w6 && w6 < w7, "los pesos no cambian el ancho: {w4} {w5} {w6} {w7}");
        let (_, anton) = measure("Anton", FontWeight::NORMAL);
        eprintln!("Anton 400 {anton:.2} px");
        assert!(anton > 0.0 && anton < w4, "Anton es más estrecha que Inter: {anton} frente a {w4}");
    }
}

#[cfg(test)]
mod window_memory_tests {
    use super::{decode_window, encode_window};
    use gpui::{Bounds, WindowBounds, point, px, size};

    #[test]
    fn window_size_round_trips_and_rejects_odd_values() {
        let b = Bounds { origin: point(px(10.0), px(20.0)), size: size(px(1280.0), px(800.0)) };
        assert_eq!(decode_window(&encode_window(WindowBounds::Windowed(b))), Some((1280.0, 800.0, false)));
        assert_eq!(decode_window(&encode_window(WindowBounds::Maximized(b))), Some((1280.0, 800.0, true)));
        assert_eq!(decode_window("200x100"), None);
        assert_eq!(decode_window("basura"), None);
    }
}

#[cfg(test)]
mod tab_focus_tests {
    use gpui::{AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Styled, TestAppContext, Window, div};
    use gpui_component::input::{Input, InputState};

    /// Como `on_key_down` de la app: Tab y Mayús+Tab llaman a `focus_next` / `focus_prev`.
    struct Form {
        a: Entity<InputState>,
        b: Entity<InputState>,
    }
    impl Render for Form {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .on_key_down(cx.listener(|_, ev: &KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "tab" {
                        if ev.keystroke.modifiers.shift { window.focus_prev(cx) } else { window.focus_next(cx) }
                    }
                }))
                .child(Input::new(&self.a))
                .child(Input::new(&self.b))
        }
    }

    /// Los campos de gpui-component son paradas de Tab, pero nada en la librería mueve el foco con
    /// Tab: lo hace la app. Si una versión nueva cambia eso, esta prueba avisa.
    #[gpui::test]
    fn tab_and_shift_tab_move_between_fields(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (form, cx) = cx.add_window_view(|window, cx| Form {
            a: cx.new(|cx| InputState::new(window, cx)),
            b: cx.new(|cx| InputState::new(window, cx)),
        });
        cx.run_until_parked();
        let (a, b) = form.read_with(cx, |f, _| (f.a.clone(), f.b.clone()));
        cx.update(|window, cx| a.update(cx, |s, cx| s.focus(window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert!(cx.update(|window, cx| b.read(cx).presentation().focus_handle().is_focused(window)), "Tab no pasó al segundo campo");
        cx.simulate_keystrokes("shift-tab");
        cx.run_until_parked();
        assert!(cx.update(|window, cx| a.read(cx).presentation().focus_handle().is_focused(window)), "Mayús+Tab no volvió al primero");
    }
    /// Como la ventana encima (`modal_scope` dentro de `deferred`): Tab da la vuelta dentro de ella
    /// y las teclas siguen llegando al `on_key_down` de la raíz.
    struct WithModal {
        behind: Entity<InputState>,
        x: Entity<InputState>,
        y: Entity<InputState>,
        scope: gpui::FocusHandle,
        keys: usize,
    }
    impl Render for WithModal {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .relative()
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    this.keys += 1;
                    if ev.keystroke.key == "tab" {
                        window.focus_next(cx);
                        let mut hops = 0;
                        while !this.scope.contains_focused(window, cx) && hops < 64 {
                            window.focus_next(cx);
                            hops += 1;
                        }
                    }
                }))
                .child(Input::new(&self.behind))
                .child(gpui::deferred(
                    div().absolute().inset_0().track_focus(&self.scope).child(Input::new(&self.x)).child(Input::new(&self.y)),
                ))
        }
    }

    #[gpui::test]
    fn tab_stays_inside_the_open_modal(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(|window, cx| WithModal {
            behind: cx.new(|cx| InputState::new(window, cx)),
            x: cx.new(|cx| InputState::new(window, cx)),
            y: cx.new(|cx| InputState::new(window, cx)),
            scope: cx.focus_handle(),
            keys: 0,
        });
        cx.run_until_parked();
        let (behind, x, y) = view.read_with(cx, |v, _| (v.behind.clone(), v.x.clone(), v.y.clone()));
        cx.update(|window, cx| x.update(cx, |s, cx| s.focus(window, cx)));
        cx.run_until_parked();
        let focused = |cx: &mut gpui::VisualTestContext, e: &Entity<InputState>| cx.update(|window, cx| e.read(cx).presentation().focus_handle().is_focused(window));
        for want_y in [true, false, true] {
            cx.simulate_keystrokes("tab");
            cx.run_until_parked();
            assert_eq!(focused(cx, &y), want_y);
            assert_eq!(focused(cx, &x), !want_y);
            assert!(!focused(cx, &behind), "Tab se fue a la pantalla de detrás");
        }
        assert_eq!(view.read_with(cx, |v, _| v.keys), 3, "las teclas de la ventana encima no llegan a la raíz");
    }
}

#[cfg(test)]
mod island_click_tests {
    use super::claim_island_clicks;
    use gpui::{
        Context, InteractiveElement, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PlatformInput, Render,
        StatefulInteractiveElement, Styled, TestAppContext, Window, WindowControlArea, div, point, px,
    };

    /// Una isla mínima como la de verdad: todo dentro de una zona que arrastra la ventana, una pestaña
    /// del slider (x 0–80) dentro de un grupo que se queda con el clic y el hueco (x 80–160), que no.
    struct Island {
        clicks: usize,
    }

    impl Render for Island {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("island-drag")
                .size_full()
                .flex()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    claim_island_clicks(div().id("island-left")).child(
                        div()
                            .id("zone-tab")
                            .w(px(80.0))
                            .h(px(36.0))
                            .on_click(cx.listener(|this, _ev, _w, _cx| this.clicks += 1)),
                    ),
                )
                .child(div().id("island-gap").w(px(80.0)).h(px(36.0)).window_control_area(WindowControlArea::Drag))
        }
    }

    fn down(x: f32) -> PlatformInput {
        PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: point(px(x), px(18.0)), modifiers: Modifiers::default(), click_count: 1, first_mouse: false })
    }

    fn up(x: f32) -> PlatformInput {
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: point(px(x), px(18.0)), modifiers: Modifiers::default(), click_count: 1 })
    }

    /// En Windows, un `MouseDown` que nadie detiene dentro de la zona de arrastre se convierte en un
    /// arrastre de la ventana y el clic se pierde: la pestaña tiene que detenerlo (y recibir su clic),
    /// y el hueco tiene que dejarlo pasar para que la ventana se siga moviendo.
    #[gpui::test]
    fn the_slider_keeps_its_click_and_the_gap_still_drags(cx: &mut TestAppContext) {
        let (island, cx) = cx.add_window_view(|_, _| Island { clicks: 0 });
        cx.run_until_parked();

        let on_tab = cx.update(|window, cx| window.dispatch_event(down(40.0), cx));
        assert!(!on_tab.propagate, "el clic en la pestaña sigue de largo y Windows lo tomaría como arrastre");
        cx.update(|window, cx| window.dispatch_event(up(40.0), cx));
        assert_eq!(island.read_with(cx, |i, _| i.clicks), 1, "la pestaña no recibió su clic");

        let on_gap = cx.update(|window, cx| window.dispatch_event(down(120.0), cx));
        assert!(on_gap.propagate, "el hueco tiene que dejar pasar el clic para mover la ventana");
        cx.update(|window, cx| window.dispatch_event(up(120.0), cx));
        assert_eq!(island.read_with(cx, |i, _| i.clicks), 1);
    }
}

/// Las animaciones de entrada del kit (gráficas, barras, filas, avisos) se pintan varios
/// fotogramas seguidos sin fallar, también con valores raros (cero, negativos, NaN).
#[cfg(test)]
mod motion_render_tests {
    use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};
    use schwarck_ui::*;

    struct Showcase {
        p: Palette,
        leaving: bool,
    }
    impl Render for Showcase {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let p = self.p;
            let series = vec![
                ChartSeries { name: "Ingresos".into(), kind: SeriesKind::Bar, color: p.accent, values: vec![3.0, 0.0, 5.0, 2.0] },
                ChartSeries { name: "Gastos".into(), kind: SeriesKind::Line, color: p.danger, values: vec![1.0, 2.0, f64::NAN, 1.0] },
                ChartSeries { name: "Saldo".into(), kind: SeriesKind::Area, color: p.success, values: vec![-1.0, 2.0, 0.5, 4.0] },
            ];
            let labels = vec!["E".into(), "F".into(), "M".into(), "A".into()];
            let parts = vec![
                DonutPart { label: "A".into(), value: 3.0, color: None },
                DonutPart { label: "B".into(), value: 0.0, color: None },
            ];
            let rows: Vec<AnyElement> = (0..20)
                .map(|i| data_grid_row_at(i, 20, ElementId::Name(format!("r-{i}").into()), i == 3, vec![div().child(format!("fila {i}")).into_any_element()], p).into_any_element())
                .collect();
            let toast = Toast::new(1, "Guardado", p).tone(Tone::Success).leaving(self.leaving).into_any_element();
            div()
                .w(px(900.0))
                .flex()
                .flex_col()
                .child(composed_chart(labels, series, 200.0, false, p))
                .child(donut_chart(&parts, "Total", "3", 160.0, p))
                .child(donut_chart(&[DonutPart { label: "Nada".into(), value: 0.0, color: None }], "Total", "0", 120.0, p))
                .child(progress_circle(42.0, 60.0, Tone::Accent, true, p))
                .child(progress_circle(f32::NAN, 60.0, Tone::Accent, true, p))
                .child(composed_chart(vec![], vec![], 120.0, false, p))
                .child(hero_meter_sm("Meta", "40 %", 0.4, p.accent, p))
                .child(mini_proportion_bar(f32::NAN, 6.0, p.accent, p))
                .child(milestone_progress_bar(5, 2, 55.0, Tone::Accent, p))
                .child(div().flex().flex_col().children(rows))
                .child(toast)
        }
    }

    #[gpui::test]
    fn entrance_animations_paint_frame_after_frame(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        for theme in [AppTheme::Light, AppTheme::Dark] {
            let (view, cx) = cx.add_window_view(|_, _| Showcase { p: theme.palette(), leaving: false });
            for _ in 0..6 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
            view.update(cx, |v, cx| {
                v.leaving = true;
                cx.notify();
            });
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        }
    }
}

/// La app entera en una ventana de prueba: el panel «Crear» y los formularios que abre se pintan
/// sin fallar, en claro y en oscuro.
#[cfg(test)]
mod create_panel_tests {
    use super::*;
    use gpui::TestAppContext;

    /// Las pruebas que abren la app entera eligen su base con `SCHWARCK_DB_PATH`: van de una en una.
    static APP_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[gpui::test]
    fn create_panel_and_its_forms_render(cx: &mut TestAppContext) {
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-create-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas de este módulo son las únicas que leen la variable.
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        for dark in [false, true] {
            app.update_in(cx, |a, w, cx| a.set_theme(if dark { AppTheme::Dark } else { AppTheme::Light }, w, cx));
            app.update(cx, |a, cx| a.toggle_popover(IslandPopover::Create, cx));
            frames(cx);
            assert_eq!(app.read_with(cx, |a, _| a.active_popover), Some(IslandPopover::Create));
            for kind in [ModalKind::NewCustomer, ModalKind::NewLead, ModalKind::NewCatalogItem, ModalKind::NewExpense, ModalKind::NewCampaign] {
                app.update_in(cx, |a, w, cx| a.open_modal(kind, w, cx));
                frames(cx);
                app.update(cx, |a, cx| a.close_modal(cx));
                frames(cx);
            }
        }
        // Con un espacio a la vista, lo nuevo se queda en él; con «Todos», sin espacio.
        app.update(cx, |a, _| {
            use schwarck_core::spaces::Spaced;
            a.space_filter = SpaceFilter::One("sp_test".into());
            let mut t = schwarck_core::models::Task::default();
            a.stamp_space(&mut t);
            assert_eq!(t.space_id(), "sp_test");
            let mut doc = serde_json::json!({ "type": "invoice" });
            a.stamp_space_json(&mut doc);
            assert_eq!(doc[schwarck_core::spaces::SPACE_FIELD], "sp_test");
            a.space_filter = SpaceFilter::All;
            let mut t2 = schwarck_core::models::Task::default();
            a.stamp_space(&mut t2);
            assert_eq!(t2.space_id(), "");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Crecer › Marketing: el Resumen (el hub) y cada vista se pintan con datos, a lo ancho y en
    /// estrecho, en claro y en oscuro; también con una marca elegida y una campaña resaltada en
    /// el visor del feed, y las fichas de la pieza, la campaña y la marca.
    #[gpui::test]
    fn marketing_hub_and_views_render(cx: &mut TestAppContext) {
        use schwarck_core::marketing as mk;
        use schwarck_core::models::{Brand, Campaign, Post, add_days_iso, today_iso};
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-mk-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas que leen la variable van de una en una (`APP_LOCK`).
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        // Sin nada guardado, Marketing abre en el Resumen.
        assert_eq!(app.read_with(cx, |a, _| a.mk.view), "resumen");
        let today = today_iso();
        let ids = app.update(cx, |a, _| {
            let b1 = a.db.save_brand(Brand { name: "Uno".into(), handle: "@uno".into(), cadence: 3.0, followers: 12_345.0, ..mk::new_brand(0) }).expect("marca");
            let b2 = a.db.save_brand(Brand { name: "Dos".into(), ..mk::new_brand(1) }).expect("marca");
            let c1 = a.db.save_campaign(Campaign { name: "Lanzamiento".into(), brand_id: b1.id.clone(), status: "active".into(), start: add_days_iso(&today, -5), end: add_days_iso(&today, 20), spent: 50.0, budget: 100.0, leads_target: 10.0, ..Default::default() }).expect("campaña");
            let _c2 = a.db.save_campaign(Campaign { name: "Más adelante".into(), brand_id: b2.id.clone(), start: add_days_iso(&today, 9), ..Default::default() }).expect("campaña");
            let mut first = String::new();
            for (i, (offset, status, format)) in [(-9, "publicado", "reel"), (-2, "programado", "carrusel"), (0, "aprobado", "imagen"), (1, "diseno", "historia"), (4, "guion", "reel"), (12, "idea", "video")].into_iter().enumerate() {
                let mut x = Post { title: format!("Pieza {i}"), brand_id: if i % 2 == 0 { b1.id.clone() } else { b2.id.clone() }, date: add_days_iso(&today, offset), time: "12:00".into(), status: status.into(), format: format.into(), role: "tof".into(), ..Default::default() };
                if i < 3 {
                    x.campaign_id = c1.id.clone();
                }
                if status == "publicado" {
                    x.metrics.insert("reach".into(), serde_json::json!(1500));
                    x.metrics.insert("likes".into(), serde_json::json!(90));
                }
                let saved = a.db.save_post(x).expect("pieza");
                if first.is_empty() {
                    first = saved.id;
                }
            }
            a.refresh_data();
            (b1.id, c1.id, first)
        });
        app.update(cx, |a, cx| a.go_section(Section::Marketing, cx));
        // El hub a lo ancho, con la disposición de siempre (rejilla de 12): Este mes arriba; el feed
        // (S de dos filas) con las campañas y los resultados apilados a su lado; etapas y lo que
        // falta por preparar; la semana entera; marcas (L) y lo próximo (S).
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        frames(cx);
        let bounds = |cx: &mut gpui::VisualTestContext, s: &'static str| cx.debug_bounds(s).unwrap_or_else(|| panic!("sin pintar: {s}"));
        let (month, feed, camps, stages, res, week, brands, next) = (
            bounds(cx, "mk-hub-month"),
            bounds(cx, "mk-hub-feed"),
            bounds(cx, "mk-hub-campaigns"),
            bounds(cx, "mk-hub-stages"),
            bounds(cx, "mk-hub-results"),
            bounds(cx, "mk-hub-week"),
            bounds(cx, "mk-hub-brands"),
            bounds(cx, "mk-hub-next"),
        );
        let near = |a: gpui::Pixels, b: gpui::Pixels| (f32::from(a) - f32::from(b)).abs() <= 7.0;
        assert!(feed.top() > month.bottom() && near(feed.top(), camps.top()) && camps.left() > feed.right(), "{feed:?} {camps:?}");
        assert!(near(res.left(), camps.left()) && res.top() > camps.bottom() && near(feed.bottom(), res.bottom()), "el feed ocupa las dos filas: {feed:?} {camps:?} {res:?}");
        assert!(camps.size.width > feed.size.width * 1.8, "L es el doble de S: {feed:?} {camps:?}");
        let todo = bounds(cx, "mk-hub-todo");
        assert!(stages.top() > feed.bottom() && near(stages.top(), todo.top()) && near(stages.size.width, todo.size.width) && near(stages.size.height, todo.size.height));
        assert!(week.top() > todo.bottom() && near(week.size.width, month.size.width));
        assert!(brands.top() > week.bottom() && near(brands.top(), next.top()) && next.left() > brands.right());
        assert!(near(month.size.width, brands.size.width + next.size.width + gpui::px(16.0)));
        // Los pies de Marcas y de Lo próximo, al fondo de su widget aunque tengan menos filas.
        let (bf, nf) = (bounds(cx, "mk-hub-brands-foot"), bounds(cx, "mk-hub-next-foot"));
        assert!(near(bf.bottom(), nf.bottom()) && brands.bottom() - bf.bottom() < gpui::px(30.0), "{bf:?} {nf:?} {brands:?}");
        // Personalizar: quitar uno, moverlo, cambiarle el tamaño, añadir los que faltan y volver a
        // la de siempre; todo queda guardado en este equipo.
        use crate::marketing_hub::{HUB, HUB_WIDGETS};
        app.update(cx, |a, cx| a.wb_toggle_edit(&crate::marketing_hub::HUB, cx));
        frames(cx);
        // Con el ratón de verdad: se coge «Campañas», se lleva sobre «Este mes» y se suelta.
        {
            let left = gpui::MouseButton::Left;
            let none = gpui::Modifiers::default();
            let (from, to) = (bounds(cx, "mk-hub-campaigns").center(), bounds(cx, "mk-hub-month").center());
            cx.simulate_mouse_move(from, None, none);
            cx.simulate_mouse_down(from, left, none);
            for i in 1..=6 {
                let t = i as f32 / 6.0;
                cx.simulate_mouse_move(gpui::point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t), Some(left), none);
                cx.run_until_parked();
            }
            cx.simulate_mouse_up(to, left, none);
            frames(cx);
            let first = app.read_with(cx, |a, _| a.wb_layout(&HUB).first().map(|s| s.id.clone()));
            assert_eq!(first.as_deref(), Some("campaigns"), "arrastrar un widget lo lleva a su sitio nuevo");
            // Soltarlo no abre nada de lo que hay dentro.
            assert!(app.read_with(cx, |a, _| a.mk.view == "resumen" && a.mk.campaign.is_none() && a.mk.post.is_none()));
            app.update(cx, |a, cx| a.wb_reset(&HUB, cx));
            frames(cx);
            // El tamaño desde su esquina, también con un clic.
            real_click(cx, "board-sz-marketing-feed-m");
            let size = app.read_with(cx, |a, _| a.wb_layout(&HUB).into_iter().find(|s| s.id == "feed").map(|s| s.size));
            assert_eq!(size.as_deref(), Some("m"));
            app.update(cx, |a, cx| a.wb_reset(&HUB, cx));
            frames(cx);
            // El desplegable de marcas: se abre, se elige la primera marca y se cierra.
            real_click(cx, "mk-br-pick");
            assert!(app.read_with(cx, |a, _| a.mk.menu.is_some()), "se abre la lista de marcas");
            real_click(cx, "mk-br-o-1");
            assert!(app.read_with(cx, |a, _| a.mk.brand != "all" && a.mk.menu.is_none()), "elige la marca y se cierra");
            app.update(cx, |a, cx| a.mk_set_brand("all", cx));
            frames(cx);
        }
        app.update(cx, |a, cx| {
            a.wb_remove(&HUB, "week", cx);
            a.wb_move(&HUB, "next", "month", false, cx);
            a.wb_resize(&HUB, "feed", "m", cx);
            for w in HUB_WIDGETS {
                a.wb_add(&HUB, w.id, cx);
            }
        });
        frames(cx);
        let saved = app.read_with(cx, |a, _| {
            assert!(
                a.db.stored_settings().unwrap().get("boards").and_then(|b| b.get("marketing")).is_some(),
                "el tablero de Marketing se guarda en ajustes sincronizados (`settings.boards.marketing`)"
            );
            a.db.load_board_layout_raw("marketing")
        });
        let layout = crate::board::normalize_layout(saved, &HUB);
        assert_eq!(layout.first().map(|s| s.id.as_str()), Some("next"));
        assert_eq!(layout.len(), HUB_WIDGETS.len());
        assert!(layout.iter().any(|s| s.id == "feed" && s.size == "m"));
        assert!(HUB_WIDGETS.iter().all(|w| layout.iter().any(|s| s.id == w.id)), "están todos tras añadirlos");
        app.update(cx, |a, cx| {
            a.wb_reset(&HUB, cx);
            a.wb_toggle_edit(&crate::marketing_hub::HUB, cx);
        });
        frames(cx);
        let back = app.read_with(cx, |a, _| a.wb_layout(&HUB));
        assert_eq!(back.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), HUB.default.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        for (w, h) in [(1440.0, 960.0), (900.0, 800.0)] {
            cx.simulate_resize(gpui::size(gpui::px(w), gpui::px(h)));
            for dark in [false, true] {
                app.update_in(cx, |a, win, cx| a.set_theme(if dark { AppTheme::Dark } else { AppTheme::Light }, win, cx));
                for (key, _) in mk::VIEWS {
                    app.update(cx, |a, cx| a.mk_go_view(key, cx));
                    frames(cx);
                }
            }
        }
        // El tablero no se sale de la página: sus seis columnas se deslizan dentro (con su sombra).
        cx.simulate_resize(gpui::size(gpui::px(1100.0), gpui::px(800.0)));
        app.update(cx, |a, cx| a.mk_go_view("tablero", cx));
        frames(cx);
        let board = bounds(cx, "mk-board-scroll");
        assert!(f32::from(board.size.width) < 1100.0, "el tablero cabe en la ventana: {board:?}");
        // Y sus columnas sí son más anchas que la caja, así que hay algo que deslizar (y sombra a la derecha).
        let cols = bounds(cx, "mk-board-cols");
        assert!(f32::from(cols.size.width) > f32::from(board.size.width) + 100.0, "las columnas desbordan la caja: {cols:?} vs {board:?}");
        // El calendario con sus copys como modo.
        app.update(cx, |a, cx| {
            a.mk_go_view("calendario", cx);
            a.mk.cal_mode = "copys";
        });
        frames(cx);
        app.update(cx, |a, _| a.mk.cal_mode = "cal");
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        frames(cx);
        // A lo ancho, el resumen del mes mide lo mismo que el calendario y su lista se desliza dentro;
        // debajo, el mes por semanas.
        let wide = app.read_with(cx, |a, _| a.view_w >= 1180.0);
        if wide {
            let cal = bounds(cx, "mk-cal");
            let brief = bounds(cx, "mk-brief");
            let (ch, bh) = (f32::from(cal.size.height), f32::from(brief.size.height));
            assert!((bh - ch).abs() <= 1.5, "el calendario y el resumen miden lo mismo, sin hueco debajo: {bh} vs {ch}");
            let _ = bounds(cx, "mk-tl-scroll");
        }
        let _ = bounds(cx, "mk-wk-0");
        // Una marca elegida arriba, y una campaña resaltada en el visor del feed.
        let (brand, campaign, post) = ids;
        app.update(cx, |a, cx| {
            a.mk_go_view("resumen", cx);
            a.mk.feed_campaign = Some(campaign.clone());
        });
        frames(cx);
        app.update(cx, |a, cx| a.mk_set_brand(&brand, cx));
        frames(cx);
        app.update(cx, |a, cx| a.mk_open_post(&post, cx));
        frames(cx);
        app.update(cx, |a, cx| a.mk_open_campaign(&campaign, cx));
        frames(cx);
        // El estado de la campaña se elige en su menú, sin dar vueltas.
        let pill: &'static str = Box::leak(format!("stm-cmp-{campaign}").into_boxed_str());
        let done: &'static str = Box::leak(format!("stm-cmp-{campaign}-done").into_boxed_str());
        let active: &'static str = Box::leak(format!("stm-cmp-{campaign}-active").into_boxed_str());
        real_click(cx, pill);
        real_click(cx, done);
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.campaigns.iter().find(|c| c.id == campaign).map(|c| c.status.clone())), Some("done".into()));
        assert!(app.read_with(cx, |a, _| !a.menu.is_any_open()));
        real_click(cx, pill);
        real_click(cx, active);
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.campaigns.iter().find(|c| c.id == campaign).map(|c| c.status.clone())), Some("active".into()));
        // La ficha es más alta que la ventana: se agranda para poder pulsar lo de abajo.
        let before_size = app.read_with(cx, |a, _| (a.view_w, a.view_h));
        cx.simulate_resize(gpui::size(gpui::px(before_size.0), gpui::px(2600.0)));
        frames(cx);
        // Una publicación de fuera entra con un toque y sale desde su menú.
        let outside = app.read_with(cx, |a, _| {
            let c = a.snapshot.campaigns.iter().find(|c| c.id == campaign).cloned().expect("campaña");
            schwarck_core::campaigns::posts_outside(&c, &a.snapshot.posts).first().map(|x| x.id.clone()).expect("una fuera")
        });
        let inside = |a: &SchwarckApp| a.snapshot.posts.iter().filter(|x| x.campaign_id == campaign).count();
        let had = app.read_with(cx, |a, _| inside(a));
        app.update(cx, |a, cx| a.mk_post_campaign(&outside, &campaign, cx));
        assert_eq!(app.read_with(cx, |a, _| inside(a)), had + 1);
        app.update(cx, |a, cx| a.mk_post_campaign(&outside, "", cx));
        assert_eq!(app.read_with(cx, |a, _| inside(a)), had);
        // Un anuncio de una de sus piezas: lo gastado entra en la campaña y, al quitarlo, sale.
        let camp = |a: &SchwarckApp| a.snapshot.campaigns.iter().find(|c| c.id == campaign).cloned().expect("campaña");
        let submit_ad = |url: &str, spent: &str| std::collections::BTreeMap::from([("name", "Reel".to_string()), ("post", post.clone()), ("channel", "tiktok".to_string()), ("status", "active".to_string()), ("url", url.to_string()), ("spent", spent.to_string()), ("clicks", "20".to_string())]);
        app.update_in(cx, |a, w, cx| a.mk_open_ad_form(&campaign, None, Some(&post), w, cx));
        frames(cx);
        app.update(cx, |a, cx| a.submit_ad(&submit_ad("javascript:alert(1)", "12,5"), cx));
        assert!(app.read_with(cx, |a, _| a.form_errors.contains_key("url") && a.mk.editing_ad.is_some()), "una dirección que no es web no pasa");
        app.update(cx, |a, cx| a.submit_ad(&submit_ad("uno.co/reel", "12,5"), cx));
        frames(cx);
        let c = app.read_with(cx, |a, _| camp(a));
        assert_eq!((c.spent, c.ads.len(), c.ads[0].url.as_str(), c.ads[0].clicks), (62.5, 1, "https://uno.co/reel", 20.0));
        assert!(app.read_with(cx, |a, _| a.mk.camp_view == "anuncios" && a.active_modal.is_none()));
        let ad = c.ads[0].id.clone();
        let state: &'static str = Box::leak(format!("stm-ad-{ad}").into_boxed_str());
        let paused: &'static str = Box::leak(format!("stm-ad-{ad}-paused").into_boxed_str());
        real_click(cx, state);
        assert!(app.read_with(cx, |a, _| a.active_modal.is_none()), "el estado se cambia sin abrir el anuncio");
        real_click(cx, paused);
        assert_eq!(app.read_with(cx, |a, _| (camp(a).ads[0].status.clone(), a.active_modal.is_none())), ("paused".to_string(), true));
        // Tocar la fila sí lo abre, con sus datos.
        let row: &'static str = Box::leak(format!("mk-ad-{ad}").into_boxed_str());
        real_click(cx, row);
        assert_eq!(app.read_with(cx, |a, _| (a.active_modal, a.form_values.get("spent").cloned())), (Some(ModalKind::EditAd), Some("12,5".to_string())));
        app.update(cx, |a, cx| a.close_modal(cx));
        frames(cx);
        app.update(cx, |a, cx| a.mk_ask_remove_ad(&campaign, &ad, cx));
        app.update(cx, |a, cx| a.confirm_delete_now(cx));
        frames(cx);
        assert_eq!(app.read_with(cx, |a, _| (camp(a).spent, camp(a).ads.len())), (50.0, 0));
        // «+» de un formato del plan, con un clic.
        app.update(cx, |a, cx| {
            a.mk.camp_view = "plan";
            cx.notify();
        });
        frames(cx);
        real_click(cx, "mk-plan-f-reel-inc");
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.campaigns.iter().find(|c| c.id == campaign).and_then(|c| c.plan.formats.get("reel").copied())), Some(1));
        cx.simulate_resize(gpui::size(gpui::px(before_size.0), gpui::px(before_size.1)));
        frames(cx);
        // El plan de la campaña: ritmo, redes y reparto; «Crear las que faltan» pone las ideas.
        let before = app.read_with(cx, |a, _| a.snapshot.posts.len());
        app.update(cx, |a, cx| {
            a.mk_plan(&campaign, cx, |plan| {
                plan.per_week = 2.0;
                plan.channels.push("instagram".into());
                plan.formats.insert("carrusel".into(), 2);
                plan.roles.insert("bof".into(), 1);
            });
        });
        frames(cx);
        app.update(cx, |a, cx| a.mk_plan_fill(&campaign, cx));
        frames(cx);
        let (after, planned) = app.read_with(cx, |a, _| (a.snapshot.posts.len(), a.snapshot.campaigns.iter().find(|c| c.id == campaign).map(|c| c.plan.clone()).unwrap_or_default()));
        assert_eq!(after, before + 1, "ya tenía un carrusel: falta uno, que entra como idea");
        assert_eq!((planned.per_week, planned.channels.len()), (2.0, 1));
        app.update(cx, |a, cx| a.mk_open_brand(&brand, cx));
        frames(cx);
        // Identidad y Estrategia miden lo mismo: ninguna deja un hueco negro debajo.
        if app.read_with(cx, |a, _| a.view_w >= 1024.0) {
            let (idn, st) = (bounds(cx, "mk-brd-identity"), bounds(cx, "mk-brd-strategy"));
            assert!((f32::from(idn.size.height) - f32::from(st.size.height)).abs() < 1.0, "mismo alto: {idn:?} {st:?}");
        }
        app.update(cx, |a, cx| a.mk_close_page(cx));
        frames(cx);
        assert_eq!(app.read_with(cx, |a, _| a.mk.view), "resumen");
        // El portal de una marca nueva: apagado de fábrica; encendido, espera a que tenga nombre y
        // a salir de su ficha. Sin haber mirado los portales no se sabe si una marca tiene uno.
        app.update(cx, |a, cx| {
            assert!(!a.mk_auto_portal() && a.brand_portal(&brand).is_none());
            a.mk_new_brand(cx);
            assert!(a.mk.portal_pending.is_none(), "apagado, no espera nada");
            let _ = a.db.set_meta(crate::marketing_view::AUTO_PORTAL_META, "1");
            a.mk_new_brand(cx);
            assert!(a.mk.portal_pending.is_some());
            // Se sale sin ponerle nombre: no se crea nada.
            a.mk_go_view("marcas", cx);
            assert!(a.mk.portal_pending.is_none() && !a.portal.making_brands);
            a.mk_new_brand(cx);
            let id = a.mk.brand_page.clone().expect("ficha abierta");
            let mut b = a.snapshot.brands.iter().find(|b| b.id == id).cloned().expect("marca");
            b.name = "Física".into();
            a.db.save_brand(b).expect("guardar");
            a.refresh_data();
            a.mk_go_view("marcas", cx);
            assert!(a.portal.making_brands, "con nombre, al salir se crea");
        });
        frames(cx);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Crecer › Portal de clientes con la cuenta del estudio (sin red: lo cargado se pone a mano).
    /// Resumen, Portales, Accesos e Identidad se pintan con datos y con el logo y la imagen del
    /// inicio, a lo ancho y en estrecho, en claro y en oscuro. En Identidad, «Quitar» deja cambios
    /// por guardar y una subida que no es imagen (o sin sesión) no deja nada a medias.
    #[gpui::test]
    fn portal_tabs_render_with_brand_images(cx: &mut TestAppContext) {
        use schwarck_core::portal::{Ask, AskKind, PortalClient, PortalUser, Rating, Week};
        use schwarck_core::portal_io::Summary;
        // Un PNG de 1 × 1.
        const PNG: [u8; 67] = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        const LOGO: &str = "c1/marca/aa-logo-logo.png";
        const COVER: &str = "c1/marca/bb-cover-foto.png";
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-portal-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas que leen la variable van de una en una (`APP_LOCK`).
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        // Al entrar se intenta conectar; sin sesión queda fuera y se ve la tarjeta para entrar.
        app.update(cx, |a, cx| a.go_section(Section::Portal, cx));
        frames(cx);
        assert!(matches!(app.read_with(cx, |a, _| a.portal.conn.clone()), portal_view::Conn::Out(_)));
        app.update(cx, |a, cx| {
            let client = |id: &str, name: &str, accent: &str, logo: &str, brand: serde_json::Value| {
                PortalClient::from_row(&serde_json::json!({ "id": id, "name": name, "accent": accent, "logo_url": logo, "industry": "Cafetería", "brand": brand }))
            };
            let clients = vec![
                client("c1", "Café Aroma", "#c26a3d", LOGO, serde_json::json!({ "hero": "imagen", "cover": COVER, "font": "inter" })),
                client("c2", "Lion Gym", "#7c4dff", "", serde_json::json!({})),
            ];
            let members = vec![serde_json::json!({ "client_id": "c1", "user_id": "u2", "role": "owner", "name": "Laura", "email": "laura@cafe.com" })];
            let users = vec![
                PortalUser { id: "u1".into(), email: "estudio@schwarck.dev".into(), name: "Estudio".into(), studio: true, ..Default::default() },
                PortalUser { id: "u2".into(), email: "laura@cafe.com".into(), name: "Laura".into(), ..Default::default() },
            ];
            let ask = |r: &str, kind: AskKind, title: &str| Ask {
                r#ref: r.into(),
                client_id: "c1".into(),
                client: "Café Aroma".into(),
                customer_id: String::new(),
                at: schwarck_core::models::now_iso(),
                kind,
                what: "Cambios".into(),
                title: title.into(),
                detail: "Un poco más grande, por favor.".into(),
                task_id: None,
            };
            a.portal.conn = portal_view::Conn::Ready("estudio@schwarck.dev".into());
            a.portal.summary = Some(Summary {
                clients: clients.clone(),
                members: members.clone(),
                people: 1,
                unseen: 2,
                sent: 3,
                meetings: Some(1),
                ratings: vec![Rating { client_id: "c1".into(), month: "2026-12".into(), avg: 4.5, count: 2 }],
                weeks: (0..8).map(|i| Week { label: format!("S{i}"), subs: i, tasks: 8 - i }).collect(),
            });
            a.portal.asks = Some(vec![ask("r1", AskKind::Changes, "Cambiar el logo"), ask("r2", AskKind::Meeting, "Reunión el jueves")]);
            a.portal.portals = Some((clients.clone(), members.clone()));
            a.portal.access = Some((clients, members, users));
            a.portal.open_user = Some("u2".into());
            a.portal.images.insert(LOGO.into(), portal_view::image_of(PNG.to_vec()));
            a.portal.images.insert(COVER.into(), portal_view::image_of(PNG.to_vec()));
            a.portal_ident_pick("c1", cx);
            // Conversaciones: un comentario sin leer en una pieza y un chat directo ya contestado.
            let msg = |id: &str, target: &str, tid: &str, studio: bool, at: &str, body: &str| schwarck_core::portal::ChatMsg {
                id: id.into(),
                client_id: "c1".into(),
                target: target.into(),
                target_id: tid.into(),
                author: if studio { "Estudio".into() } else { "Laura".into() },
                from_studio: studio,
                body: body.into(),
                created_at: at.into(),
                photos: 0,
                files: Vec::new(),
            };
            a.portal.chat = Some(schwarck_core::portal_io::ChatData {
                msgs: vec![
                    msg("m3", "content", "k1", false, "2026-12-11T10:00:00Z", "¿Podemos poner el precio más grande?"),
                    msg("m2", "portal", "c1", true, "2026-12-10T10:00:00Z", "Listo, ya está subido."),
                    msg("m1", "portal", "c1", false, "2026-12-10T09:00:00Z", "Hola, ¿cómo va?"),
                ],
                reads: [(("c1".to_string(), "portal:c1".to_string()), "2026-12-10T10:00:00Z".to_string())].into_iter().collect(),
                titles: [("k1".to_string(), "Reel del lanzamiento".to_string())].into_iter().collect(),
                portal_names: [("c1".to_string(), "Café Aroma".to_string())].into_iter().collect(),
            });
        });
        app.read_with(cx, |a, _| {
            let t = a.portal.chat.as_ref().expect("chat").threads();
            assert_eq!((t.len(), t[0].title.as_str(), t[0].unread, t[1].unread), (2, "Reel del lanzamiento", 1, 0));
        });
        assert!(app.read_with(cx, |a, _| a.portal_image(LOGO).is_some() && a.portal.ident_draft.cover == COVER));
        // A lo ancho: Actividad y Personas por portal con el mismo alto; las tarjetas de Portales en
        // cuadrícula, una al lado de otra y del mismo alto.
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        let near = |a: gpui::Pixels, b: gpui::Pixels| (f32::from(a) - f32::from(b)).abs() <= 7.0;
        app.update(cx, |a, cx| a.portal_go_tab("resumen", cx));
        frames(cx);
        let (act, ppl) = (cx.debug_bounds("pt-activity").expect("actividad"), cx.debug_bounds("pt-people").expect("personas"));
        assert!(near(act.size.height, ppl.size.height) && ppl.left() > act.right() && act.size.width > ppl.size.width * 1.8, "L y S en la misma fila: {act:?} {ppl:?}");
        // El Resumen se personaliza como Inicio: quitar, mover y volver a la de siempre.
        use crate::portal_view::PORTAL_BOARD;
        app.update(cx, |a, cx| {
            a.wb_toggle_edit(&PORTAL_BOARD, cx);
            a.wb_remove(&PORTAL_BOARD, "sync", cx);
            a.wb_move(&PORTAL_BOARD, "brands", "kpis", false, cx);
        });
        frames(cx);
        assert_eq!(app.read_with(cx, |a, _| a.wb_layout(&PORTAL_BOARD).first().map(|s| s.id.clone())), Some("brands".to_string()));
        // Personalizando, «Listo» sale una sola vez (en la barra de ayuda), no también arriba.
        assert!(cx.debug_bounds("board-edit-portal").is_none(), "sin «Listo» repetido arriba");
        app.update(cx, |a, cx| {
            a.wb_reset(&PORTAL_BOARD, cx);
            a.wb_toggle_edit(&PORTAL_BOARD, cx);
        });
        frames(cx);
        // «Personalizar» va en la fila de las pestañas, sin una línea propia encima del tablero.
        let (bar, edit) = (cx.debug_bounds("pt-bar").expect("barra"), cx.debug_bounds("board-edit-portal").expect("Personalizar"));
        assert!(edit.top() >= bar.top() && edit.bottom() <= bar.bottom(), "Personalizar en la barra: {bar:?} {edit:?}");
        // El chat con su menú de adjuntar abierto, y «Crear portal» de una marca (la marca y su
        // nombre quedan puestos en el asistente).
        app.update(cx, |a, cx| {
            a.portal_go_tab("chat", cx);
            if a.portal.chat_open.is_none()
                && let Some(t) = a.portal.chat.as_ref().and_then(|d| d.threads().into_iter().next())
            {
                a.portal_chat_open(&t.client_id, &t.target, &t.target_id, cx);
            }
        });
        frames(cx);
        // Una foto ya bajada se ve dentro de su mensaje, sin estirarse ni salirse.
        app.update(cx, |a, cx| {
            let logo = a.portal_image(LOGO);
            let (client, target, tid) = a.portal.chat_open.clone().expect("conversación abierta");
            a.portal.images.insert("c1/chat/u/foto.png".into(), logo);
            if let Some(data) = a.portal.chat.as_mut() {
                data.msgs.insert(0, schwarck_core::portal::ChatMsg::from_row(&serde_json::json!({"id": "foto", "client_id": client, "target": target, "target_id": tid, "author": "Cliente", "body": "", "created_at": "2026-12-11T12:00:00Z", "attachments": [{"path": "c1/chat/u/foto.png", "name": "foto.png"}]})));
            }
            a.portal.chat_scroll.scroll_to_bottom();
            cx.notify();
        });
        frames(cx);
        // Los filtros de Conversaciones y «Escribir a un portal», a la derecha de las pestañas.
        let (bar, ctl) = (cx.debug_bounds("pt-bar").expect("barra"), cx.debug_bounds("pt-chat-controls").expect("filtros"));
        assert!(ctl.top() >= bar.top() && ctl.bottom() <= bar.bottom() && ctl.right() > bar.center().x, "filtros en la barra: {bar:?} {ctl:?}");
        let photo = cx.debug_bounds("pt-chat-photo").expect("foto del mensaje");
        assert_eq!((f32::from(photo.size.width), f32::from(photo.size.height)), (240.0, 180.0));
        real_click(cx, "pt-chat-attach");
        assert!(app.read_with(cx, |a, _| a.portal.chat_attach), "el clip abre el menú");
        let menu = cx.debug_bounds("pt-chat-menu").expect("menú de adjuntar");
        assert!(f32::from(menu.top()) > 0.0 && f32::from(menu.left()) > 0.0, "cabe en la ventana: {menu:?}");
        app.update(cx, |a, _| a.portal.chat_attach = false);
        let brand = app.update(cx, |a, _| {
            let b = a.db.save_brand(schwarck_core::models::Brand { name: "Física".into(), ..schwarck_core::marketing::new_brand(0) }).expect("marca");
            a.refresh_data();
            b.id
        });
        app.update_in(cx, |a, w, cx| a.portal_new_for_brand(&brand, w, cx));
        frames(cx);
        app.update(cx, |a, _| assert_eq!(a.portal.new_portal.as_ref().map(|n| n.brand.clone()), Some(brand.clone())));
        app.update(cx, |a, cx| a.portal_close_new(cx));
        frames(cx);
        app.update(cx, |a, cx| a.portal_go_tab("resumen", cx));
        frames(cx);
        // «Ver» en lo siguiente por decidir abre lo de ese cliente aquí mismo, no una web.
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(2600.0)));
        frames(cx);
        let want = app.read_with(cx, |a, _| {
            let next = a.portal.asks.as_ref().and_then(|l| l.iter().find(|x| x.task_id.is_none())).expect("algo por decidir");
            (next.client_id.clone(), next.kind.tab())
        });
        real_click(cx, "pt-next-open");
        assert_eq!(app.read_with(cx, |a, _| (a.portal.work.active.clone(), a.portal.tab)), want);
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        app.update(cx, |a, cx| a.portal_go_tab("clientes", cx));
        frames(cx);
        let (c1, c2) = (cx.debug_bounds("pt-card-c1").expect("tarjeta 1"), cx.debug_bounds("pt-card-c2").expect("tarjeta 2"));
        assert!(near(c1.top(), c2.top()) && c2.left() > c1.right() && near(c1.size.height, c2.size.height), "{c1:?} {c2:?}");
        for (w, h) in [(1440.0, 960.0), (900.0, 800.0)] {
            cx.simulate_resize(gpui::size(gpui::px(w), gpui::px(h)));
            for dark in [false, true] {
                app.update_in(cx, |a, win, cx| a.set_theme(if dark { AppTheme::Dark } else { AppTheme::Light }, win, cx));
                for (tab, _) in portal_view::TABS {
                    app.update(cx, |a, cx| a.portal_go_tab(tab, cx));
                    frames(cx);
                }
            }
        }
        // Abrir la conversación sin leer la marca como leída; contestar sin sesión avisa y suelta el botón.
        app.update(cx, |a, cx| {
            a.portal_go_tab("chat", cx);
            a.portal_chat_open("c1", "content", "k1", cx);
        });
        frames(cx);
        app.read_with(cx, |a, _| assert_eq!(a.portal.chat.as_ref().expect("chat").threads().iter().map(|t| t.unread).sum::<usize>(), 0));
        app.update_in(cx, |a, w, cx| a.portal.chat_input.update(cx, |s, cx| s.set_value("Sí, ahora lo cambio", w, cx)));
        app.update(cx, |a, cx| a.portal_chat_send(cx));
        assert!(app.read_with(cx, |a, _| a.portal.chat_sending));
        frames(cx);
        assert!(app.read_with(cx, |a, _| !a.portal.chat_sending && a.portal.chat.as_ref().is_some_and(|d| d.msgs.len() == 4)), "los 3 de antes y la foto: sin sesión no entra ninguno más");
        for (w, h) in [(1440.0, 960.0), (900.0, 800.0)] {
            cx.simulate_resize(gpui::size(gpui::px(w), gpui::px(h)));
            frames(cx);
        }
        // «Quitar» el logo deja cambios por guardar.
        app.update(cx, |a, cx| a.portal_clear_image("logo", cx));
        frames(cx);
        assert!(app.update(cx, |a, cx| a.portal.ident_draft.logo_url.is_empty() && a.portal_ident_dirty(cx)));
        // Un archivo que no es imagen no empieza a subir.
        app.update(cx, |a, cx| a.portal_upload_image("logo", "c1", Ok(("factura.pdf".into(), b"%PDF-1.7".to_vec())), cx));
        assert!(app.read_with(cx, |a, _| a.portal.ident_uploading.is_none()));
        // Sin sesión, la subida falla con aviso y la imagen del inicio sigue la de antes.
        app.update(cx, |a, cx| a.portal_upload_image("cover", "c1", Ok(("foto nueva.png".into(), PNG.to_vec())), cx));
        assert_eq!(app.read_with(cx, |a, _| a.portal.ident_uploading), Some("cover"));
        frames(cx);
        assert!(app.read_with(cx, |a, _| a.portal.ident_uploading.is_none() && a.portal.ident_draft.cover == COVER));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Todas las secciones de las seis zonas se pintan sin tropezar (también las comprobaciones de
    /// GPUI que solo existen en desarrollo, como poner dos veces el estilo de «pasar el ratón»):
    /// vacías, como el día del lanzamiento, y con algo de trabajo; a lo ancho y en estrecho, en claro
    /// y en oscuro.
    #[gpui::test]
    fn every_section_renders_empty_and_with_data(cx: &mut TestAppContext) {
        use schwarck_core::models::{Customer, Expense, Lead, Project, Task, TimeEntry, add_days_iso, today_iso};
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-sections-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas que leen la variable van de una en una (`APP_LOCK`).
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..3 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        let tour = |cx: &mut gpui::VisualTestContext| {
            for (w, h) in [(1440.0, 960.0), (900.0, 760.0)] {
                cx.simulate_resize(gpui::size(gpui::px(w), gpui::px(h)));
                for dark in [false, true] {
                    app.update_in(cx, |a, win, cx| a.set_theme(if dark { AppTheme::Dark } else { AppTheme::Light }, win, cx));
                    for area in Area::ALL {
                        for &section in area.sections() {
                            app.update(cx, |a, cx| a.go_section(section, cx));
                            frames(cx);
                        }
                    }
                }
            }
        };
        tour(cx);
        let today = today_iso();
        app.update(cx, |a, _| {
            let c = a.db.save_customer(Customer { name: "Café Aroma".into(), email: "hola@cafe.com".into(), ..Default::default() }).expect("cliente");
            let _ = a.db.save_lead(Lead { name: "Lion Gym".into(), ..Default::default() }).expect("lead");
            let pr = a.db.save_project(Project { name: "App de pedidos".into(), customer_id: c.id.clone(), rate: 40.0, currency: "USD".into(), ..Default::default() }).expect("proyecto");
            let t = a.db.save_task(Task { title: "Diseñar el inicio".into(), project_id: pr.id.clone(), status: "doing".into(), due_date: add_days_iso(&today, 2), ..Default::default() }).expect("tarea");
            let _ = a
                .db
                .save_time_entry(TimeEntry { project_id: pr.id.clone(), task_id: t.id.clone(), date: today.clone(), minutes: 90.0, note: "Bocetos".into(), ..Default::default() })
                .expect("horas");
            let _ = a.db.save_expense(Expense { title: "Dominio".into(), amount: 12.0, currency: "USD".into(), date: today.clone(), ..Default::default() }).expect("gasto");
            a.refresh_data();
        });
        tour(cx);
        // Ventas: los mini widgets bajo el título y las pestañas con filtros, orden y buscador en
        // una sola fila (Leads, Facturas y Catálogo). El catálogo cuenta dónde sale cada servicio y
        // «Facturar» abre una factura con el servicio ya puesto.
        app.update(cx, |a, _| {
            use schwarck_core::models::{CatalogItem, DocLineItem, DocRecord};
            let _ = a.db.save_catalog_item(CatalogItem { name: "Landing page".into(), description: "Una página".into(), price: 300.0, currency: "USD".into(), ..Default::default() }).expect("servicio");
            let _ = a.db.save_catalog_item(CatalogItem { name: "Logo".into(), price: 120.0, currency: "USD".into(), ..Default::default() }).expect("servicio");
            let _ = a
                .db
                .save_doc(DocRecord {
                    doc_type: "invoice".into(),
                    status: "sent".into(),
                    number: "F-0001".into(),
                    currency: "USD".into(),
                    issue_date: today_iso(),
                    items: vec![DocLineItem { name: "landing page".into(), qty: 2.0, price: 280.0, ..Default::default() }],
                    ..Default::default()
                })
                .expect("factura");
            let _ = a
                .db
                .save_doc(DocRecord {
                    doc_type: "proposal".into(),
                    status: "sent".into(),
                    number: "PRO-2026-0001".into(),
                    currency: "USD".into(),
                    issue_date: today_iso(),
                    items: vec![DocLineItem { name: "Rediseño".into(), qty: 1.0, price: 800.0, ..Default::default() }],
                    ..Default::default()
                })
                .expect("propuesta");
            a.refresh_data();
        });
        // Fase 3: a 1280 px todas las barras (pestañas + filtros + buscador) caben en una sola fila;
        // en ventana estrecha (760 px) bajan limpiamente a dos filas. Además los `StatusPill` de
        // Leads, Propuestas y Tareas cambian el estado con menú (sin clic ciego).
        cx.simulate_resize(gpui::size(gpui::px(1280.0), gpui::px(900.0)));
        let one_row = |cx: &mut gpui::VisualTestContext, id: &'static str| {
            let b = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
            assert!(f32::from(b.size.height) < 60.0, "{id} en una fila a 1280 px: {b:?}");
        };
        app.update(cx, |a, cx| a.go_section(Section::Leads, cx));
        frames(cx);
        assert!(cx.debug_bounds("ld-mini").is_some(), "mini widgets en Embudo");
        one_row(cx, "ld-toolbar");
        // Fase 4: cambiar etapa desde `StatusPill` en tarjeta del tablero Embudo (`KanbanCard`).
        let lead_id = app.read_with(cx, |a, _| a.snapshot.leads[0].id.clone());
        real_click(cx, &format!("stm-ldb-st-{lead_id}"));
        real_click(cx, &format!("stm-ldb-st-{lead_id}-contacted"));
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.leads.iter().find(|l| l.id == lead_id).unwrap().stage.clone()), "contacted");

        app.update(cx, |a, cx| a.set_leads_view(1, cx));
        frames(cx);
        one_row(cx, "ld-toolbar");
        real_click(cx, &format!("stm-ld-st-{lead_id}"));
        real_click(cx, &format!("stm-ld-st-{lead_id}-qualified"));
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.leads.iter().find(|l| l.id == lead_id).unwrap().stage.clone()), "qualified");

        app.update(cx, |a, cx| a.go_section(Section::Clientes, cx));
        frames(cx);
        one_row(cx, "cu-toolbar");

        app.update(cx, |a, cx| a.go_section(Section::Propuestas, cx));
        frames(cx);
        one_row(cx, "dc-toolbar");
        let prop_id = app.read_with(cx, |a, _| a.snapshot.docs.iter().find(|d| d.doc_type == "proposal").unwrap().id.clone());
        real_click(cx, &format!("stm-doc-{prop_id}"));
        real_click(cx, &format!("stm-doc-{prop_id}-accepted"));
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.docs.iter().find(|d| d.id == prop_id).unwrap().status.clone()), "accepted");

        // En ventana estrecha (760 px) la barra de Propuestas baja limpiamente a dos filas.
        cx.simulate_resize(gpui::size(gpui::px(760.0), gpui::px(900.0)));
        frames(cx);
        let narrow_tb = cx.debug_bounds("dc-toolbar").expect("dc-toolbar en estrecho");
        assert!(f32::from(narrow_tb.size.height) >= 60.0, "dc-toolbar baja a dos filas en estrecho: {narrow_tb:?}");
        cx.simulate_resize(gpui::size(gpui::px(1280.0), gpui::px(900.0)));

        app.update(cx, |a, cx| a.go_section(Section::Facturas, cx));
        frames(cx);
        one_row(cx, "dc-toolbar");

        app.update(cx, |a, cx| a.go_section(Section::Gastos, cx));
        frames(cx);
        one_row(cx, "gs-toolbar");

        app.update(cx, |a, cx| {
            a.go_section(Section::Tareas, cx);
            a.set_tasks_view(true, cx);
        });
        frames(cx);
        // Fase 4: cambiar estado desde `StatusPill` en tarjeta del tablero de Tareas (`KanbanCard`).
        let task_id = app.read_with(cx, |a, _| a.snapshot.tasks[0].id.clone());
        real_click(cx, &format!("stm-tkb-st-{task_id}"));
        real_click(cx, &format!("stm-tkb-st-{task_id}-doing"));
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.tasks.iter().find(|t| t.id == task_id).unwrap().status.clone()), "doing");

        app.update(cx, |a, cx| a.set_tasks_view(false, cx));
        frames(cx);
        real_click(cx, &format!("stm-tk-st-{task_id}"));
        real_click(cx, &format!("stm-tk-st-{task_id}-review"));
        assert_eq!(app.read_with(cx, |a, _| a.snapshot.tasks.iter().find(|t| t.id == task_id).unwrap().status.clone()), "review");

        app.update(cx, |a, cx| a.go_section(Section::Catalogo, cx));
        frames(cx);
        assert!(cx.debug_bounds("cat-mini").is_some());
        one_row(cx, "cat-toolbar");
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        let landing = app.read_with(cx, |a, _| a.snapshot.catalog.iter().find(|c| c.name == "Landing page").map(|c| c.id.clone()).expect("landing"));
        app.update(cx, |a, cx| {
            a.catalog_filter = "unused";
            cx.notify();
        });
        frames(cx);
        app.update(cx, |a, cx| {
            a.catalog_filter = "all";
            a.catalog_sort = "used";
            a.catalog_duplicate(&landing, cx);
        });
        frames(cx);
        assert!(app.read_with(cx, |a, _| a.snapshot.catalog.iter().any(|c| c.name == "Landing page (copia)")));
        app.update(cx, |a, cx| a.catalog_use(&landing, "invoice", cx));
        frames(cx);
        app.read_with(cx, |a, _| {
            let id = a.editing_doc_id.clone().expect("factura nueva abierta");
            let d = a.snapshot.docs.iter().find(|d| d.id == id).expect("guardada");
            assert_eq!((d.doc_type.as_str(), d.items.len(), d.items[0].name.as_str(), d.items[0].price), ("invoice", 1, "Landing page", 300.0));
        });
        app.update(cx, |a, cx| {
            a.catalog_sort = "name";
            a.go_section(Section::Resumen, cx);
        });
        frames(cx);
        // Inicio con los widgets de las funciones nuevas (sin red: conversaciones y portal sin
        // cargar, y luego Conexiones con su informe).
        app.update(cx, |a, cx| {
            for id in ["chat", "mk_week", "campaigns", "portal", "claude", "spaces", "backup", "health"] {
                a.wb_add(&crate::views::HOME_BOARD, id, cx);
            }
            a.go_section(Section::Resumen, cx);
        });
        frames(cx);
        assert!(crate::views::HOME_WIDGETS_CATALOG.iter().all(|w| schwarck_core::models::HOME_WIDGET_SIZES.iter().any(|(id, _, _)| *id == w.id)), "cada widget tiene sus tamaños");
        // Mi negocio: cada pestaña, Conexiones con un informe sin red (bien, lenta y caída).
        app.update(cx, |a, cx| {
            use schwarck_core::health::{Probe, Report};
            let ok = Probe { ok: true, status: 200, ms: 120, detail: String::new() };
            let slow = Probe { ok: true, status: 200, ms: 2400, detail: String::new() };
            let down = Probe { ok: false, status: 0, ms: 8000, detail: "No contesta (más de 8 s)".into() };
            a.neg.health = Some(Report {
                server: Some(ok.clone()),
                database: Some(slow),
                web: Some(down.clone()),
                api_keys: Some(vec![schwarck_core::api_keys::ApiKey { id: "k1".into(), name: "Panel".into(), prefix: "nk_abcde".into(), scopes: vec!["marcas:leer".into()], created_at: "2026-12-11T10:00:00Z".into(), last_used_at: None }]),
                functions: vec![("negocio-mcp", ok.clone()), ("portal-mcp", ok.clone()), ("public-doc", down), ("portal", ok)],
                negocio_mcp: Some(serde_json::json!({"active": true, "created_at": "2026-12-11T10:00:00Z", "last_used_at": null})),
                email: Some("estudio@schwarck.dev".into()),
                checked_at: chrono::Utc::now().timestamp_millis(),
                ..Default::default()
            });
            a.go_section(Section::MiNegocio, cx);
        });
        for (tab, _) in crate::negocio_view::TABS {
            app.update(cx, |a, cx| a.neg_go_tab(tab, cx));
            frames(cx);
        }
        app.update(cx, |a, _| assert_eq!(a.neg.health.as_ref().map(|r| r.score()), Some((5, 7))));
        // La API: sin sesión no hay llaves que crear; con «Elegir los permisos» hace falta alguno, y
        // la recién creada se enseña hasta que se guarda.
        app.update(cx, |a, cx| a.neg_go_tab("conexiones", cx));
        app.update_in(cx, |a, w, cx| a.api_key_open_form(w, cx));
        assert_eq!(app.read_with(cx, |a, _| a.active_modal), Some(ModalKind::Login));
        app.update(cx, |a, cx| a.close_modal(cx));
        app.update_in(cx, |a, w, cx| {
            a.session_email = Some("estudio@schwarck.dev".into());
            a.api_key_open_form(w, cx);
        });
        frames(cx);
        let fields = |a: &SchwarckApp| a.current_form_spec().map(|s| s.fields.len()).unwrap_or(0);
        assert_eq!(app.read_with(cx, |a, _| (a.active_modal, fields(a))), (Some(ModalKind::NewApiKey), 2));
        app.update_in(cx, |a, w, cx| a.set_form_value("preset", "custom".into(), w, cx));
        frames(cx);
        assert_eq!(app.read_with(cx, |a, _| fields(a)), 2 + schwarck_core::api_keys::SCOPES.len());
        app.update(cx, |a, cx| a.submit_api_key(&std::collections::BTreeMap::from([("name", "Panel".to_string()), ("preset", "custom".to_string())]), cx));
        assert!(app.read_with(cx, |a, _| a.form_error.is_some() && a.active_modal.is_some() && !a.neg.api_busy), "sin permisos no se crea");
        app.update(cx, |a, cx| {
            a.close_modal(cx);
            a.session_email = None;
            a.neg.api_token = Some(("Panel".into(), format!("nk_{}", "x".repeat(43))));
            cx.notify();
        });
        frames(cx);
        app.update(cx, |a, _| a.neg.api_token = None);
        // Facturación: la moneda se elige con un clic en su pestaña.
        app.update(cx, |a, cx| a.neg_go_tab("facturacion", cx));
        frames(cx);
        real_click(cx, "neg-cur-EUR");
        assert_eq!(app.read_with(cx, |a, _| schwarck_core::work::settings_currency(&a.biz)), "EUR");
        real_click(cx, "neg-cur-USD");
        // Inicio otra vez, ya con el informe de Conexiones.
        app.update(cx, |a, cx| a.go_section(Section::Resumen, cx));
        frames(cx);
        // Cada widget crece al alto de su vecino de fila, y una fila incompleta se estira hasta
        // el borde para no dejar huecos negros (#21-#27).
        app.update(cx, |a, cx| {
            use schwarck_core::models::HomeWidgetSlot as W;
            a.home_layout = vec![
                W::new("kpis", "m"),
                W::new("week", "m"),
                W::new("cashflow", "l"),
                W::new("timer", "s"),
            ];
            cx.notify();
        });
        frames(cx);
        let bounds = |cx: &mut gpui::VisualTestContext, s: &'static str| {
            let b = cx.debug_bounds(s).unwrap_or_else(|| panic!("sin pintar: {s}"));
            (f32::from(b.origin.x), f32::from(b.size.width), f32::from(b.size.height))
        };
        let (kx, kwid, kh) = bounds(cx, "home-slot-kpis");
        let (wx, ww, wh) = bounds(cx, "home-slot-week");
        assert!((kh - wh).abs() < 1.0, "Cifras y Horas, mismo alto: {kh} y {wh}");
        let (_, _, inner) = bounds(cx, "hw-kpis");
        assert!(inner > kh - 2.0, "Cifras llena su hueco: {inner} de {kh}");
        let (cx0, cw, _) = bounds(cx, "home-slot-cashflow");
        let (tx, tw, _) = bounds(cx, "home-slot-timer");
        assert!((cx0 - kx).abs() < 1.0 && cw > 0.0, "Entradas abre la fila de abajo");
        assert!((tx + tw - (wx + ww)).abs() < 2.0, "la fila de abajo llega al borde: {} y {} ({kwid})", tx + tw, wx + ww);
        // Todos los widgets admiten los 5 tamaños (XS..XL, incluido `cashflow` en XS) y soltar un
        // widget ancho en un hueco libre lo ajusta para encajar.
        app.update(cx, |a, cx| {
            use schwarck_core::models::HomeWidgetSlot as W;
            a.home_layout = vec![
                W::new("kpis", "m"),
                W::new("week", "m"),
                W::new("cashflow", "xs"),
                W::new("categories", "xs"),
                W::new("tasks", "xs"),
                W::new("timer", "xs"),
            ];
            cx.notify();
        });
        frames(cx);
        let cf_b = cx.debug_bounds("home-slot-cashflow").expect("cashflow en XS");
        let tk_b = cx.debug_bounds("home-slot-tasks").expect("tasks en XS");
        assert!((f32::from(cf_b.size.height) - f32::from(tk_b.size.height)).abs() < 2.0, "vecinos XS igualan alto: cf={cf_b:?} tk={tk_b:?}");
        app.update(cx, |a, cx| {
            a.wb_resize(&crate::views::HOME_BOARD, "cashflow", "l", cx);
            a.wb_drop_into_gap(&crate::views::HOME_BOARD, "cashflow", Some("tasks"), 4, cx);
        });
        app.read_with(cx, |a, _| {
            let cf = a.home_layout.iter().find(|w| w.id == "cashflow").expect("cashflow");
            assert_eq!(cf.size, "s");
        });
        frames(cx);
        // Espacios: el formulario con su icono (de la lista y sin icono) y la marca en la lista.
        app.update(cx, |a, cx| a.go_section(Section::Espacios, cx));
        app.update_in(cx, |a, w, cx| a.space_open_new(None, w, cx));
        frames(cx);
        real_click(cx, "fmk-icon-rocket");
        app.update(cx, |a, _| assert_eq!(a.form_values.get("icon").map(String::as_str), Some("i:rocket")));
        app.update(cx, |a, cx| a.close_modal(cx));
        frames(cx);
        // Crecer › Marketing › «Conectar Claude» (F11): el diálogo del estudio, sin portal, en cada
        // estado; sin sesión dice por qué y no se queda cargando.
        app.update(cx, |a, cx| {
            a.go_section(Section::Marketing, cx);
            a.mk_open_claude(cx);
        });
        frames(cx);
        app.update(cx, |a, _| {
            let e = a.portal.claude.as_ref().expect("diálogo abierto");
            assert!(e.client_id.is_empty() && a.active_modal == Some(ModalKind::PortalClaude));
            assert!(!e.error.is_empty() || e.status.is_some(), "sin sesión no se queda cargando");
        });
        for st in [None, Some(serde_json::json!({"active": true, "created_at": "2026-12-01T00:00:00Z", "last_used_at": null}))] {
            app.update(cx, |a, _| {
                let e = a.portal.claude.as_mut().expect("diálogo");
                e.error.clear();
                e.url = st.as_ref().map(|_| schwarck_core::portal::negocio_mcp_url("x".repeat(43).as_str()));
                e.status = Some(st.clone());
            });
            frames(cx);
        }
        app.update(cx, |a, cx| a.portal_close_claude(cx));
        frames(cx);
        app.update(cx, |a, _| assert!(a.portal.claude.is_none() && a.active_modal.is_none()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un clic de verdad en el centro de lo marcado con `debug_selector`: mover, pulsar y soltar.
    fn real_click(cx: &mut gpui::VisualTestContext, selector: &str) {
        let sel: &'static str = Box::leak(selector.to_string().into_boxed_str());
        let at = cx.debug_bounds(sel).unwrap_or_else(|| panic!("sin pintar: {sel}")).center();
        let none = gpui::Modifiers::default();
        cx.simulate_mouse_move(at, None, none);
        cx.simulate_mouse_down(at, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(at, gpui::MouseButton::Left, none);
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
    }

    /// Abre la app con una base vacía propia de la prueba.
    fn open_app<'a>(name: &str, cx: &'a mut TestAppContext) -> (gpui::Entity<SchwarckApp>, &'a mut gpui::VisualTestContext) {
        let dir = std::env::temp_dir().join(format!("schwarck-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas que leen la variable van de una en una (`APP_LOCK`).
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        cx.add_window_view(|window, cx| SchwarckApp::new(window, cx))
    }

    fn repaint(cx: &mut gpui::VisualTestContext) {
        for _ in 0..4 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
    }

    /// El catálogo: la categoría filtra, la lista y las tarjetas se recuerdan, lo archivado deja de
    /// ofrecerse al facturar y un servicio entra en un borrador desde su tarjeta, con su unidad, su
    /// foto y su impuesto.
    #[gpui::test]
    fn the_catalog_feeds_the_documents(cx: &mut TestAppContext) {
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("catalog", cx);
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(1000.0)));
        app.update(cx, |a, cx| {
            crate::shots::fill(a);
            a.go_section(Section::Catalogo, cx);
        });
        repaint(cx);
        let id_of = |app: &gpui::Entity<SchwarckApp>, cx: &mut gpui::VisualTestContext, name: &str| app.read_with(cx, |a, _| a.snapshot.catalog.iter().find(|x| x.name == name).map(|x| x.id.clone()).expect("servicio"));
        let (web, soporte) = (id_of(&app, cx, "Página web"), id_of(&app, cx, "Soporte"));
        // La foto llena el ancho de la tarjeta.
        let web_photo: &'static str = Box::leak(format!("cat-photo-{web}").into_boxed_str());
        let b = cx.debug_bounds(web_photo).expect("la foto en su tarjeta");
        assert!(f32::from(b.size.width) > 280.0 && f32::from(b.size.height) > 150.0, "{b:?}");
        // Por categoría solo quedan los suyos.
        app.update(cx, |a, cx| {
            a.catalog_category = "Contenido".into();
            cx.notify();
        });
        repaint(cx);
        assert!(cx.debug_bounds(web_photo).is_none(), "fuera de su categoría no sale");
        app.update(cx, |a, cx| {
            a.catalog_category.clear();
            a.catalog_archive(&web, true, cx);
        });
        repaint(cx);
        assert!(cx.debug_bounds(web_photo).is_none(), "archivado, sale de la lista");
        let offered = app.update(cx, |a, cx| {
            a.doc_edit.pick = Some(doc_editor::EdPick::Catalog);
            let rows = a.ed_pick_rows(cx);
            a.doc_edit.pick = None;
            rows.into_iter().map(|r| r.label).collect::<Vec<_>>()
        });
        assert!(!offered.iter().any(|n| n == "Página web") && offered.iter().any(|n| n == "Soporte"), "{offered:?}");
        // A un borrador, desde la flecha de «Facturar».
        let draft = app.update(cx, |a, cx| {
            a.catalog_archive(&web, false, cx);
            let d = a.db.save_doc(DocRecord { doc_type: "quote".into(), status: "draft".into(), currency: "USD".into(), ..Default::default() }).expect("borrador");
            a.refresh_data();
            d.id
        });
        repaint(cx);
        assert!(cx.debug_bounds(web_photo).is_some(), "vuelve al catálogo");
        real_click(cx, &format!("cat-use-{soporte}-more"));
        app.update(cx, |a, cx| a.catalog_add_to(&soporte, &draft, cx));
        repaint(cx);
        app.read_with(cx, |a, _| {
            assert_eq!(a.editing_doc_id.as_deref(), Some(draft.as_str()), "se abre el borrador");
            let d = a.snapshot.docs.iter().find(|d| d.id == draft).expect("guardado");
            assert_eq!((d.items.len(), d.items[0].catalog_id(), d.items[0].unit_text().as_str()), (1, soporte.as_str(), "hora"));
            assert_eq!(d.tax.as_ref().map(|t| t.rate), Some(16.0), "lleva su impuesto");
        });
        app.update(cx, |a, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Catalogo, cx);
            a.set_catalog_list(true, cx);
        });
        repaint(cx);
        assert_eq!(app.read_with(cx, |a, _| a.db.get_meta(servicios_view::VIEW_META).ok().flatten()).as_deref(), Some("list"));
    }

    /// Todas las secciones y todas las fichas se pintan con datos dentro, en ancho y en estrecho. Una
    /// pieza mal montada (dos `hover` en el mismo elemento) tira la app al abrir su pantalla.
    #[gpui::test]
    fn every_screen_draws(cx: &mut TestAppContext) {
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("screens", cx);
        app.update(cx, |a, _| crate::shots::fill(a));
        for (w, h) in [(1440.0, 900.0), (900.0, 700.0)] {
            cx.simulate_resize(gpui::size(gpui::px(w), gpui::px(h)));
            for area in Area::ALL {
                for sec in area.sections() {
                    app.update(cx, |a, cx| a.go_section(*sec, cx));
                    repaint(cx);
                }
            }
            let sn = app.read_with(cx, |a, _| a.snapshot.clone());
            type Open<'a> = (Section, Box<dyn Fn(&mut SchwarckApp, &mut gpui::Context<SchwarckApp>) + 'a>);
            let pages: Vec<Open> = vec![
                (Section::Clientes, Box::new(|a, cx| a.open_customer(&sn.customers[0].id, cx))),
                (Section::Proyectos, Box::new(|a, cx| a.open_project(&sn.projects[0].id, cx))),
                (Section::Tareas, Box::new(|a, cx| a.open_task_page(&sn.tasks[0].id, cx))),
                (Section::Facturas, Box::new(|a, cx| a.open_doc(&sn.docs[0].id, cx))),
                (Section::Paginas, Box::new(|a, cx| a.open_page(&sn.pages[0].id, cx))),
                (Section::Marketing, Box::new(|a, cx| a.mk_open_post(&sn.posts[0].id, cx))),
                (Section::Marketing, Box::new(|a, cx| a.mk_open_campaign(&sn.campaigns[0].id, cx))),
                (Section::Marketing, Box::new(|a, cx| a.mk_open_brand(&sn.brands[0].id, cx))),
                (Section::Facturas, Box::new(|a, cx| a.open_doc_editor(&sn.docs[0].id, cx))),
            ];
            for (sec, open) in pages {
                app.update(cx, |a, cx| {
                    a.editing_doc_id = None;
                    a.go_section(sec, cx);
                    open(a, cx);
                });
                repaint(cx);
            }
            app.update(cx, |a, cx| {
                a.editing_doc_id = None;
                a.go_section(Section::MiNegocio, cx);
            });
            for (tab, _) in negocio_view::TABS {
                app.update(cx, |a, cx| a.neg_go_tab(tab, cx));
                repaint(cx);
            }
            app.update(cx, |a, cx| a.go_section(Section::Marketing, cx));
            for c in &sn.campaigns {
                for view in ["piezas", "anuncios", "leads", "plan"] {
                    app.update(cx, |a, cx| {
                        a.mk_open_campaign(&c.id, cx);
                        a.mk.camp_view = view;
                    });
                    repaint(cx);
                }
            }
            for (view, _) in schwarck_core::marketing::VIEWS {
                app.update(cx, |a, cx| a.mk_go_view(view, cx));
                repaint(cx);
            }
        }
    }

    /// La sincronización sola: hasta la primera vuelta a mano no sube nada, lo que sale bien no
    /// interrumpe, la sesión caducada se avisa una vez y lo que el servidor no acepta se puede dejar.
    #[gpui::test]
    fn automatic_sync_tells_only_what_matters(cx: &mut TestAppContext) {
        use schwarck_core::sync::{SyncOutcome, SyncReport};
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("autosync", cx);
        let done = |pushed, pulled| SyncOutcome::Done(SyncReport { pushed, pulled, ..Default::default() });
        let none = (0, String::new());
        app.update(cx, |a, cx| {
            assert_eq!(a.sync_state(), ("Iniciar sesión para sincronizar".into(), None));
            a.session_email = Some("estudio@schwarck.dev".into());
            a.db.save_customer(schwarck_core::models::Customer { name: "Ana".into(), ..Default::default() }).expect("cliente");
            a.stats = a.db.stats().expect("stats");
            let (text, tone) = a.sync_state();
            assert!(text.ends_with("pulsa para empezar") && tone == Some(Tone::Warning), "{text}");
            // A mano, la primera: avisa y desde ahí va sola.
            let toasts = a.toast_seq;
            a.sync_done(done(2, 0), &none, true, cx);
            assert!(a.toast_seq == toasts + 1 && a.db.auto_sync_ready());
            a.session_email = Some("estudio@schwarck.dev".into());
            // Sola: ni lo bueno ni quedarse sin internet interrumpen.
            a.sync_done(done(1, 0), &none, false, cx);
            a.sync_done(SyncOutcome::Offline, &none, false, cx);
            assert_eq!((a.toast_seq, a.sync_state().1), (toasts + 1, Some(Tone::Warning)));
            // La sesión caducada, una vez, y la nube pide entrar.
            a.sync_done(SyncOutcome::SignedOut, &none, false, cx);
            a.sync_done(SyncOutcome::SignedOut, &none, false, cx);
            assert!(a.toast_seq == toasts + 2 && a.sync_needs_login() && a.sync_state().1 == Some(Tone::Danger));
            a.sync_signed_in(true);
            assert!(!a.sync_needs_login());
            // Un cambio que el servidor no acepta: se avisa, sale en Conexiones y se puede dejar.
            for item in a.db.list_outbox("crm").expect("cola") {
                a.db.fail_outbox(&item, "Auth / API error (400): invalid input").expect("rechazo");
            }
            a.sync_done(done(0, 0), &none, false, cx);
            a.sync_done(done(0, 0), &none, false, cx);
            assert_eq!(a.toast_seq, toasts + 3, "el mismo rechazo no se repite");
            let (title, why) = a.sync_rejected_text().expect("rechazados");
            assert!(title.ends_with("no se pudieron subir") || title.contains("1 cambio"), "{title}");
            assert!(why.contains("clientes") && why.ends_with("invalid input"), "{why}");
            a.go_section(Section::MiNegocio, cx);
            a.neg_go_tab("conexiones", cx);
        });
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(2400.0)));
        repaint(cx);
        real_click(cx, "conn-auto");
        assert!(app.read_with(cx, |a, _| !a.db.auto_sync_on()));
        app.update(cx, |a, cx| {
            a.sync_ask_discard(cx);
            a.confirm_delete_now(cx);
            assert!(a.sync_rejected_text().is_none() && a.stats.pending_outbox == 0);
            assert_eq!(a.snapshot.customers.len(), 1, "el cliente sigue en este equipo");
        });
    }

    /// Una muesca de rueda (en líneas) con el ratón sobre `selector`.
    fn wheel(cx: &mut gpui::VisualTestContext, selector: &str, dx: f32, dy: f32) {
        let sel: &'static str = Box::leak(selector.to_string().into_boxed_str());
        let b = cx.debug_bounds(sel).unwrap_or_else(|| panic!("sin pintar: {sel}"));
        let at = gpui::point(b.center().x, b.top() + gpui::px(40.0));
        cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
        cx.simulate_event(gpui::ScrollEvent { position: at, delta: gpui::ScrollDelta::Lines(gpui::point(dx, dy)), ..Default::default() });
    }

    /// La rueda mueve una sola caja: en el tablero baja la página (y las flechas de los lados mueven
    /// las columnas) y sobre «Lo que sale» se desliza la lista, con la página quieta.
    #[gpui::test]
    fn one_wheel_moves_one_scroll(cx: &mut TestAppContext) {
        use schwarck_core::marketing as mk;
        use schwarck_core::models::{Post, today_iso};
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("wheel", cx);
        let today = today_iso();
        app.update(cx, |a, cx| {
            let b = a.db.save_brand(mk::new_brand(0)).expect("marca");
            for i in 0..16 {
                a.db.save_post(Post { title: format!("Pieza {i}"), brand_id: b.id.clone(), date: today.clone(), time: format!("{:02}:00", i), status: "idea".into(), format: "reel".into(), role: "tof".into(), ..Default::default() }).expect("pieza");
            }
            a.refresh_data();
            a.go_section(Section::Marketing, cx);
            a.mk_go_view("tablero", cx);
        });
        cx.simulate_resize(gpui::size(gpui::px(1240.0), gpui::px(700.0)));
        repaint(cx);
        let state = |app: &gpui::Entity<SchwarckApp>, cx: &mut gpui::VisualTestContext| app.read_with(cx, |a, _| (a.scroll_target_y, f32::from(a.kanban_scroll.offset().x), a.kanban_target_x));
        wheel(cx, "mk-board-scroll", 0.0, -2.0);
        let (page, off, target) = state(&app, cx);
        assert!(page < 0.0, "la rueda baja la página");
        assert_eq!((off, target), (0.0, 0.0), "y el tablero no se va de lado");
        app.update(cx, |a, _| a.reset_main_scroll());
        repaint(cx);
        wheel(cx, "mk-board-scroll", -2.0, 0.0);
        let (page, _, target) = state(&app, cx);
        assert!(page == 0.0 && target < 0.0, "la rueda lateral mueve el tablero y nada más: {page} {target}");
        app.update(cx, |a, _| a.reset_main_scroll());
        repaint(cx);
        real_click(cx, "mk-board-scroll-next");
        assert!(state(&app, cx).2 < -200.0, "la flecha avanza una columna");
        assert_eq!(app.read_with(cx, |a, _| a.active_section), Section::Marketing, "la pantalla que se va no recibe el clic");
        // El calendario: la lista de al lado tiene su propio scroll.
        app.update(cx, |a, cx| {
            a.reset_main_scroll();
            a.mk_go_view("calendario", cx);
        });
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(700.0)));
        repaint(cx);
        let (cal, brief) = (cx.debug_bounds("mk-cal").expect("mes"), cx.debug_bounds("mk-brief").expect("resumen"));
        assert!((f32::from(cal.size.height) - f32::from(brief.size.height)).abs() < 1.5, "misma altura: {cal:?} {brief:?}");
        wheel(cx, "mk-tl-scroll", 0.0, -2.0);
        assert_eq!(state(&app, cx).0, 0.0, "sobre la lista, la página no se mueve");
        wheel(cx, "mk-cal", 0.0, -2.0);
        assert!(state(&app, cx).0 < 0.0, "sobre el calendario, sí");
    }

    /// Cualquier widget admite cualquier ancho y alto, sin salirse de la rejilla ni pisar a otro, y
    /// los tiradores de los bordes los cambian con el ratón.
    #[gpui::test]
    fn every_widget_takes_every_size(cx: &mut TestAppContext) {
        use crate::{marketing_hub::HUB, views::HOME_BOARD};
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("sizes", cx);
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        for (board, section) in [(&HOME_BOARD, Section::Resumen), (&HUB, Section::Marketing)] {
            app.update(cx, |a, cx| {
                a.go_section(section, cx);
                for w in board.catalog {
                    a.wb_add(board, w.id, cx);
                }
            });
            for size in schwarck_ui::ALL_WIDGET_SIZES {
                for rows in [1, 3] {
                    app.update(cx, |a, cx| {
                        for w in board.catalog {
                            a.wb_resize(board, w.id, size, cx);
                            a.wb_set_rows(board, w.id, rows, cx);
                        }
                    });
                    repaint(cx);
                    let boxes: Vec<_> = board.catalog.iter().map(|w| {
                        let sel: &'static str = Box::leak(format!("{}-slot-{}", board.key, w.id).into_boxed_str());
                        (w.id, cx.debug_bounds(sel).unwrap_or_else(|| panic!("sin pintar: {sel} {size}{rows}")))
                    }).collect();
                    for (i, (a_id, a)) in boxes.iter().enumerate() {
                        assert!(f32::from(a.right()) <= 1413.0 && f32::from(a.left()) >= 27.0, "{a_id} se sale en {size}{rows}: {a:?}");
                        for (b_id, b) in &boxes[i + 1..] {
                            assert!(!a.inset(gpui::px(1.0)).intersects(&b.inset(gpui::px(1.0))), "{a_id} y {b_id} se pisan en {size}{rows}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
        // El tirador de abajo: bajarlo 160 px da una fila más.
        app.update(cx, |a, cx| {
            a.wb_reset(&HUB, cx);
            a.wb_toggle_edit(&HUB, cx);
        });
        repaint(cx);
        let rows_of = |app: &gpui::Entity<SchwarckApp>, cx: &mut gpui::VisualTestContext| app.read_with(cx, |a, _| a.wb_layout(&HUB).iter().find(|s| s.id == "month").map(|s| s.rows()));
        assert_eq!(rows_of(&app, cx), Some(1));
        let (left, none) = (gpui::MouseButton::Left, gpui::Modifiers::default());
        let from = cx.debug_bounds("board-rz-marketing-month-Height").expect("tirador").center();
        cx.simulate_mouse_move(from, None, none);
        cx.simulate_mouse_down(from, left, none);
        for dy in [10.0, 80.0, 170.0] {
            cx.simulate_mouse_move(gpui::point(from.x, from.y + gpui::px(dy)), Some(left), none);
        }
        cx.simulate_mouse_up(gpui::point(from.x, from.y + gpui::px(170.0)), left, none);
        assert_eq!(rows_of(&app, cx), Some(2));
        // «Alto» en la píldora da la vuelta: 2, 3 y 1.
        real_click(cx, "board-sz-marketing-month-rows");
        real_click(cx, "board-sz-marketing-month-rows");
        assert_eq!(rows_of(&app, cx), Some(1));
    }

    /// El botón partido es uno solo: el de la factura se abre, enseña su menú y hace lo elegido.
    #[gpui::test]
    fn the_invoice_split_button_is_the_shared_one(cx: &mut TestAppContext) {
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (app, cx) = open_app("split", cx);
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        app.update(cx, |a, cx| a.create_and_edit_doc("invoice", cx));
        repaint(cx);
        let (main, more) = (cx.debug_bounds("ed-do-main").expect("acción"), cx.debug_bounds("ed-do-more").expect("flecha"));
        assert!(more.left() >= main.right() && (f32::from(main.size.height) - f32::from(more.size.height)).abs() < 0.5, "{main:?} {more:?}");
        assert!(cx.debug_bounds("ed-do-0").is_none());
        real_click(cx, "ed-do-more");
        assert!(app.read_with(cx, |a, _| a.menu.is_open("split:ed-do")));
        let before = app.read_with(cx, |a, _| a.editing_doc_id.clone());
        real_click(cx, "ed-do-0");
        assert!(app.read_with(cx, |a, _| !a.menu.is_any_open()), "elegir cierra el menú");
        assert!(app.read_with(cx, |a, _| a.editing_doc_id.is_some() && a.editing_doc_id != before), "«Duplicar» abre la copia");
    }

    fn set_path_for_test(d: &mut serde_json::Value, ptr: &str, v: serde_json::Value) {
        crate::doc_editor::set_path(d, ptr, v);
    }

    /// Editor › Compartir › «App del cliente» (`PortalPublish`) sin la web: se mira con la cuenta
    /// del estudio al abrir el panel y se pinta en cada estado. Sin sesión, «Publicar en su portal»
    /// crea su enlace público (y la deja «Enviada») y no deja el botón bloqueado si Supabase falla.
    #[gpui::test]
    fn document_share_panel_publishes_to_the_client_app(cx: &mut TestAppContext) {
        use crate::doc_editor::{EdPanel, EdPortal};
        use schwarck_core::portal_io::DocPortal;
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-docportal-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: las pruebas que leen la variable van de una en una (`APP_LOCK`).
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(960.0)));
        app.update(cx, |a, cx| {
            let c = a.db.save_customer(schwarck_core::models::Customer { name: "Café Aroma".into(), ..Default::default() }).expect("cliente");
            a.refresh_data();
            a.create_doc_for_customer("invoice", &c.id, cx);
        });
        frames(cx);
        let (doc_id, customer) = app.read_with(cx, |a, _| (a.doc_edit.id.clone().expect("hoja abierta"), schwarck_core::editor::text_of(a.doc_edit.doc.get("customerId"))));
        assert!(!customer.is_empty());
        app.update(cx, |a, cx| {
            if schwarck_core::editor::text_of(a.doc_edit.doc.get("number")).is_empty() {
                a.ed_change(cx, |d, _| d["number"] = serde_json::json!("FAC-2026-0001"));
            }
            a.doc_edit.panel = Some(EdPanel::Share);
            cx.notify();
        });
        frames(cx);
        // Al abrir Compartir se mira su portal: sin sesión, no hay cuenta del estudio.
        let key = format!("{doc_id}|{customer}");
        assert_eq!(app.read_with(cx, |a, _| a.doc_edit.portal.clone()), Some((key.clone(), EdPortal::Ready(DocPortal::NoStudio))));
        let ready = |published: bool| EdPortal::Ready(DocPortal::Ready { portal_id: "c1".into(), portal_name: "Café Aroma".into(), published });
        for state in [EdPortal::Loading, EdPortal::Error("Sin conexión".into()), EdPortal::Ready(DocPortal::NoPortal), ready(true), ready(false)] {
            app.update(cx, |a, cx| {
                a.doc_edit.portal = Some((key.clone(), state.clone()));
                cx.notify();
            });
            frames(cx);
            assert_eq!(app.read_with(cx, |a, _| a.doc_edit.portal.clone().map(|(_, s)| s)), Some(state));
        }
        // Previsualizar: crea el enlace sin marcarla como enviada.
        app.update(cx, |a, cx| a.ed_create_share(false, cx));
        frames(cx);
        app.read_with(cx, |a, _| {
            assert!(!schwarck_core::editor::text_of(a.doc_edit.doc.pointer("/share/token")).is_empty());
            assert_eq!(schwarck_core::editor::text_of(a.doc_edit.doc.get("status")), "draft");
        });
        app.update(cx, |a, cx| a.ed_change(cx, |d, _| d["share"] = serde_json::Value::Null));
        // Publicar: crea el enlace, la deja «Enviada» y, sin sesión, avisa y suelta el botón.
        assert!(app.read_with(cx, |a, _| schwarck_core::editor::text_of(a.doc_edit.doc.pointer("/share/token")).is_empty()));
        app.update(cx, |a, cx| a.ed_portal_publish(cx));
        assert!(app.read_with(cx, |a, _| a.doc_edit.portal_busy));
        frames(cx);
        app.read_with(cx, |a, _| {
            assert!(!a.doc_edit.portal_busy);
            assert!(!schwarck_core::editor::text_of(a.doc_edit.doc.pointer("/share/token")).is_empty());
            assert_eq!(schwarck_core::editor::text_of(a.doc_edit.doc.get("status")), "sent");
            assert_eq!(a.doc_edit.portal.clone().map(|(_, s)| s), Some(ready(false)));
        });
        // El resto del editor también se pinta: Personalizar y Pagos, en claro y en oscuro, y una
        // cotización con sus paneles.
        for dark in [false, true] {
            app.update_in(cx, |a, win, cx| a.set_theme(if dark { AppTheme::Dark } else { AppTheme::Light }, win, cx));
            for panel in [EdPanel::Style, EdPanel::Pay, EdPanel::Share] {
                app.update(cx, |a, cx| {
                    a.doc_edit.panel = Some(panel);
                    cx.notify();
                });
                frames(cx);
            }
        }
        // Imágenes en la hoja: una guardada en este equipo (sale de verdad) y otra que no está (su
        // icono; sin sesión no se baja y no pasa nada). Sale también en la lista de la hoja.
        app.update(cx, |a, cx| {
            let png = {
                let mut out = Vec::new();
                let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 150, 200, 255]));
                image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).expect("png");
                out
            };
            let spec = files::UploadSpec::new("photo").images().owner("crm_docs", a.doc_edit.id.clone().unwrap_or_default());
            let file = a.stage_bytes(&spec, "taza.png", png, None, cx).expect("imagen en cola");
            let (here, far) = (file.uri(), "storage://negocio/photos/2026/12/lejos.png".to_string());
            assert!(a.local_copy_of(&here).is_some());
            a.ed_change(cx, move |d, _| {
                set_path_for_test(d, "/items/0/image", serde_json::json!(here));
                d["items"].as_array_mut().expect("líneas").push(serde_json::json!({ "name": "Bolsa", "qty": 1, "price": 5, "image": far }));
            });
            let uris = crate::doc_editor::image_uris(&a.doc_edit.doc);
            assert_eq!(uris.len(), 2);
            a.doc_edit.panel = Some(EdPanel::Style);
            cx.notify();
        });
        frames(cx);
        app.update(cx, |a, cx| {
            let c = a.snapshot.customers.first().map(|c| c.id.clone()).expect("cliente");
            a.create_doc_for_customer("quote", &c, cx);
        });
        frames(cx);
        for panel in [EdPanel::Style, EdPanel::Share, EdPanel::Pay] {
            app.update(cx, |a, cx| {
                a.doc_edit.panel = Some(panel);
                cx.notify();
            });
            frames(cx);
        }
        // Una propuesta con un bloque de imagen y otro de trabajos, con y sin su imagen.
        app.update(cx, |a, cx| a.create_proposal_from_template("app", cx));
        frames(cx);
        app.update(cx, |a, cx| {
            a.ed_change(cx, |d, _| {
                let blocks = d["blocks"].as_array_mut().expect("bloques");
                blocks.push(serde_json::json!({ "id": "b-img", "kind": "image", "image": "storage://negocio/photos/2026/12/portada.png", "caption": "La portada" }));
                blocks.push(serde_json::json!({ "id": "b-img2", "kind": "image", "image": "", "caption": "" }));
                blocks.push(serde_json::json!({ "id": "b-work", "kind": "work", "title": "Trabajos", "items": [
                    { "id": "w1", "title": "CeroFiao", "text": "App de finanzas", "image": "storage://negocio/photos/2026/12/cerofiao.png" },
                    { "id": "w2", "title": "Lion Fitness", "text": "", "image": "" }
                ] }));
            });
            assert_eq!(crate::doc_editor::image_uris(&a.doc_edit.doc).len(), 2);
            cx.notify();
        });
        frames(cx);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui::test]
    fn pages_insert_all_blocks_and_table_no_panic(cx: &mut TestAppContext) {
        let _turn = APP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("schwarck-pg-repro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: protegido por APP_LOCK.
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| SchwarckApp::new(window, cx));
        cx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(900.0)));
        let frames = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..4 {
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
            }
        };
        app.update(cx, |a, cx| {
            a.go_section(Section::Paginas, cx);
            a.create_page_now(&schwarck_core::pages::PageScope::default(), "blank", cx);
        });
        frames(cx);
        // Probar abrir picker con "/" y elegir "table", "bookmark", "video", "toc", "divider", "toggle", "callout", "code", "quote", "todo", "h1".."h3", "bullet", "number"
        for kind in [
            "table", "bookmark", "video", "toc", "divider", "toggle", "callout", "code", "quote", "todo",
            "h1", "h2", "h3", "bullet", "number",
            "numbers", "gallery", "goals", "scope", "timeline", "team", "testimonials", "work",
        ] {
            eprintln!(">>> testing kind={kind}");
            let bid = app.read_with(cx, |a, _| {
                let pid = a.page_open.as_deref().unwrap();
                let pg = schwarck_core::pages::find_page(&a.snapshot.pages, pid).unwrap();
                schwarck_core::pages::b_str(pg.blocks.last().unwrap(), "id").to_string()
            });
            app.update_in(cx, |a, win, cx| {
                a.page_activate(&bid, Some(0), win, cx);
            });
            frames(cx);
            app.update_in(cx, |a, win, cx| {
                a.open_pick(crate::pages_view::Pick::Kinds { block: bid.clone(), slash: true }, crate::pages_view::At::Block, win, cx);
                a.page_convert(&bid, kind, win, cx);
                a.pages_ui.menu = None;
            });
            frames(cx);
        }
        // Activar celda de tabla, escribir texto, activar body de toggle, cambiar tema
        let tbl_id = app.read_with(cx, |a, _| {
            let pid = a.page_open.as_deref().unwrap();
            let pg = schwarck_core::pages::find_page(&a.snapshot.pages, pid).unwrap();
            pg.blocks.iter().find(|b| schwarck_core::pages::b_kind(b) == "table").map(|b| schwarck_core::pages::b_str(b, "id").to_string()).unwrap()
        });
        app.update_in(cx, |a, win, cx| {
            a.page_activate_field(&tbl_id, crate::pages_view::Field::Cell(0, 0), None, win, cx);
        });
        frames(cx);
        app.update_in(cx, |a, win, cx| {
            a.page_activate_field(&tbl_id, crate::pages_view::Field::Cell(1, 2), None, win, cx);
        });
        frames(cx);
        // Simular pasar el cursor por encima de la tabla (regresión del crash `must call prepaint before paint`).
        let mut y = 260.0_f32;
        while y <= 760.0 {
            cx.simulate_mouse_move(gpui::point(gpui::px(640.0), gpui::px(y)), None, gpui::Modifiers::default());
            y += 40.0;
        }
        frames(cx);
        // Comprobar que el botón del temporizador registra sus bounds para centrar el pop-up.
        assert!(app.read_with(cx, |a, _| a.timer_btn_bounds.get().is_some()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
