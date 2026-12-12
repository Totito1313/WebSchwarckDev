//! Proyectos (`src/ui/negocio/screens/Proyectos.jsx`): la lista con su avance (`ProjectCard`), la ficha
//! (`Proyecto`: las seis cifras, las etapas, sus tareas, documentos, páginas y actividad), «Editar
//! proyecto» (`ProjectForm`) y «Facturar horas» (`BillHours`), que viven en `forms.rs`, y el asistente
//! «Nuevo proyecto» por pasos (`NuevoProyecto.jsx`). Las cuentas son las de `schwarck_core::work`
//! (`negocio-work.js`).

use std::collections::{BTreeMap, BTreeSet};

use crate::customers::{hover_underline, panel, stat};
use crate::{ConfirmDelete, ModalKind, SchwarckApp, Section, forms, markdown};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, UnderlineStyle, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::models::{DocRecord, Project, ProjectStage, Task, TimeEntry, add_days_iso, date_text_es, money, short_date_es};
use schwarck_core::work::{self, DEFAULT_STAGES, TASK_ORDER, Work, clean_code, code_from, duration_text, project_code};
use schwarck_ui::*;

/* ── Datos de `NuevoProyecto.jsx` ──────────────────────────────────────── */

/// Una plantilla de `PROJECT_TEMPLATES`: sus etapas y sus primeras tareas.
pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: IconName,
    pub stages: &'static [&'static str],
    pub tasks: &'static [&'static str],
}

/// `PROJECT_TEMPLATES` (`NuevoProyecto.jsx:17`).
pub static PROJECT_TEMPLATES: [Template; 6] = [
    Template {
        id: "web",
        label: "Página web",
        icon: IconName::Globe,
        stages: &["Descubrimiento", "Diseño", "Desarrollo", "Revisión", "Publicación"],
        tasks: &[
            "Reunión de arranque",
            "Mapa del sitio y contenidos",
            "Diseño de la portada",
            "Diseño de las páginas internas",
            "Maquetar y programar",
            "Probar en el teléfono",
            "Publicar y entregar los accesos",
        ],
    },
    Template {
        id: "app",
        label: "App",
        icon: IconName::Smartphone,
        stages: &["Descubrimiento", "Prototipo", "Desarrollo", "Pruebas", "Publicación"],
        tasks: &["Reunión de arranque", "Flujo de pantallas", "Prototipo navegable", "Primera versión", "Pruebas con usuarios", "Publicar en las tiendas"],
    },
    Template {
        id: "brand",
        label: "Identidad de marca",
        icon: IconName::Palette,
        stages: &["Brief", "Bocetos", "Propuesta", "Ajustes", "Entrega"],
        tasks: &["Brief con el cliente", "Referencias y moodboard", "Bocetos del logo", "Propuesta final", "Manual de marca", "Entregar los archivos"],
    },
    Template {
        id: "marketing",
        label: "Marketing",
        icon: IconName::Megaphone,
        stages: &["Estrategia", "Contenido", "Publicación", "Resultados"],
        tasks: &["Objetivos y público", "Calendario de contenido", "Diseñar las piezas", "Publicar y responder", "Informe de resultados"],
    },
    Template {
        id: "care",
        label: "Mantenimiento",
        icon: IconName::Wrench,
        stages: &["Arranque", "En curso", "Informe"],
        tasks: &["Accesos y copias de seguridad", "Revisión del mes", "Informe al cliente"],
    },
    Template { id: "blank", label: "En blanco", icon: IconName::Folder, stages: &DEFAULT_STAGES, tasks: &[] },
];

/// La plantilla de una clave (la primera si no existe, como `|| PROJECT_TEMPLATES[0]`).
pub fn template(id: &str) -> &'static Template {
    PROJECT_TEMPLATES.iter().find(|t| t.id == id).unwrap_or(&PROJECT_TEMPLATES[0])
}

/// `MODES`: cómo se cobra.
pub const MODES: [(&str, &str, &str); 3] = [
    ("fixed", "Precio cerrado", "Un total acordado. Las horas se cuentan para saber si sale a cuenta."),
    ("hours", "Por horas", "Cobras las horas que registres, a una tarifa."),
    ("both", "Las dos", "Un presupuesto y, aparte, las horas extra."),
];

/// `SPANS`: los atajos de «Entrega en…».
pub const SPANS: [(&str, i64); 4] = [("2 semanas", 14), ("1 mes", 30), ("2 meses", 60), ("3 meses", 90)];

/// `STEPS` del asistente.
pub const STEPS: [&str; 5] = ["El proyecto", "Cliente", "Cobro", "Plazos", "Listo"];

/// Las pestañas de la lista (`Proyectos.jsx:234`).
pub const FILTERS: [(&str, &str); 6] =
    [("open", "Abiertos"), ("active", "En curso"), ("pending", "Pendientes"), ("paused", "En pausa"), ("completed", "Completados"), ("all", "Todos")];

/* ── Cuentas sin pantalla ──────────────────────────────────────────────── */

/// El filtro de una pestaña: «Abiertos» son los que no están completados.
pub fn filter_match(status: &str, filter: &str) -> bool {
    match filter {
        "all" => true,
        "open" => status != "completed",
        _ => status == filter,
    }
}

/// `list` de `Proyectos`: los de la pestaña, primero los en curso y después por fecha de entrega
/// (sin fecha, al final).
pub fn shown_projects<'a>(all: &'a [Project], filter: &str) -> Vec<&'a Project> {
    let mut list: Vec<&Project> = all.iter().filter(|p| filter_match(&p.status, filter)).collect();
    let due = |p: &Project| if p.due_date.is_empty() { "9999".to_string() } else { p.due_date.clone() };
    list.sort_by(|a, b| (a.status != "active").cmp(&(b.status != "active")).then_with(|| due(a).cmp(&due(b))));
    list
}

/// `whenText`: «7 dic». Una fecha sola se lee a mediodía; una marca de tiempo, en la hora local.
pub fn when_text(iso: &str) -> String {
    if iso.len() == 10 {
        return short_date_es(iso);
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
        return short_date_es(&dt.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string());
    }
    ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|f| chrono::NaiveDateTime::parse_from_str(iso, f).ok())
        .map(|n| short_date_es(&n.format("%Y-%m-%d").to_string()))
        .unwrap_or_default()
}

/// Qué cuenta un paso de `ProjectActivity`.
#[derive(Debug, Clone, PartialEq)]
pub enum ActivityKind {
    Stage(String),
    Task { id: String, label: String },
    Doc { id: String, label: String },
    Payment(String),
    /// Lo anotado en `log` (cambios de estado, tareas borradas).
    Note { kind: String, text: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub at: String,
    pub kind: ActivityKind,
}

/// `ProjectActivity`: etapas cumplidas, tareas hechas, documentos emitidos, cobros y lo anotado
/// en el registro del proyecto (cambios de estado, tareas borradas); lo último primero y como mucho ocho.
pub fn project_activity(p: &Project, tasks: &[&Task], docs: &[&DocRecord], w: &Work) -> Vec<Activity> {
    let mut items: Vec<Activity> = Vec::new();
    for st in &p.stages {
        if st.done && !st.done_at.is_empty() {
            items.push(Activity { at: st.done_at.clone(), kind: ActivityKind::Stage(format!("Etapa «{}» hecha", st.name)) });
        }
    }
    for t in tasks {
        if t.status == "done" && !t.done_at.is_empty() {
            let title = if t.title.is_empty() { "Sin título" } else { t.title.as_str() };
            items.push(Activity {
                at: t.done_at.clone(),
                kind: ActivityKind::Task { id: t.id.clone(), label: format!("{} · {title}", w.task_key(t)) },
            });
        }
    }
    for d in docs {
        if !d.issue_date.is_empty() && d.status != "draft" {
            items.push(Activity { at: d.issue_date.clone(), kind: ActivityKind::Doc { id: d.id.clone(), label: format!("{} {}", d.type_label(), d.number) } });
        }
        for pay in &d.payments {
            items.push(Activity { at: pay.date.clone(), kind: ActivityKind::Payment(format!("Cobrado {}", money(pay.amount, &d.currency))) });
        }
    }
    for entry in &p.log {
        let at = entry.get("at").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let text = entry.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let kind = entry.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if !text.is_empty() {
            items.push(Activity { at, kind: ActivityKind::Note { kind, text } });
        }
    }
    items.retain(|x| !x.at.is_empty());
    items.sort_by(|a, b| b.at.cmp(&a.at));
    items.truncate(8);
    items
}

/// El párrafo de `BillHours`: lo que entra en la factura o que no hay nada (`true`).
pub fn bill_summary(entries: &[&TimeEntry], tasks: &[&Task]) -> (String, bool) {
    if entries.is_empty() && tasks.is_empty() {
        return ("No hay nada pendiente de facturar en ese tramo.".into(), true);
    }
    let minutes: f64 = entries.iter().map(|e| e.minutes).sum();
    (format!("{} registros ({}) y {} tareas a precio cerrado.", entries.len(), duration_text(minutes), tasks.len()), false)
}

/// `/^[A-Z][A-Z0-9]{0,5}$/`.
pub fn valid_code(code: &str) -> bool {
    let b = code.as_bytes();
    !b.is_empty() && b.len() <= 6 && b[0].is_ascii_uppercase() && b.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Lo escrito en el asistente que piden las comprobaciones de cada paso.
pub struct WizardDraft<'a> {
    pub name: &'a str,
    /// `shownCode`: la clave tocada o la que sale del nombre.
    pub code: &'a str,
    pub customer_id: &'a str,
    pub start: &'a str,
    pub due: &'a str,
}

/// `check(i)` de `NuevoProyecto`: el error del paso o nada.
pub fn wizard_check(step: usize, d: &WizardDraft, taken: &BTreeSet<String>) -> Option<String> {
    match step {
        0 => {
            if d.name.trim().is_empty() {
                return Some("Ponle un nombre al proyecto.".into());
            }
            let c = clean_code(d.code);
            if !valid_code(&c) {
                return Some("La clave tiene que empezar por una letra (hasta 6 letras o números).".into());
            }
            taken.contains(&c).then(|| format!("La clave {c} ya la usa otro proyecto."))
        }
        1 if d.customer_id.is_empty() => Some("Elige de qué cliente es (o crea uno nuevo).".into()),
        3 if !d.due.is_empty() && !d.start.is_empty() && d.due < d.start => Some("La entrega no puede ser antes del comienzo.".into()),
        _ => None,
    }
}

/// La fila «Cobro» del resumen.
pub fn charge_text(mode: &str, budget: f64, rate: f64, cur: &str) -> String {
    if mode == "hours" {
        return format!("Por horas a {}", money(rate, cur));
    }
    let extra = if mode == "both" { format!(" + horas a {}", money(rate, cur)) } else { String::new() };
    format!("{}{extra}", money(budget, cur))
}

/// `oldCodes` al cambiar la clave: sin repetir, sin la nueva y las diez últimas.
pub fn next_old_codes(old: &[String], previous: &str, next: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in old.iter().map(String::as_str).chain(std::iter::once(previous)) {
        if !out.iter().any(|x| x == c) {
            out.push(c.to_string());
        }
    }
    out.retain(|c| c != next);
    let skip = out.len().saturating_sub(10);
    out.split_off(skip)
}

/* ── El asistente: estado y campos ─────────────────────────────────────── */

/// Los `useState` de `NuevoProyecto` que no son campos de texto. La moneda y las fechas viven en
/// `form_values` (`currency`, `start`, `due`) para usar el `CurrencyPicker` y el `DateInput` de los
/// formularios; mientras está abierto «Cliente nuevo» se guardan en `stash`.
#[derive(Debug, Clone)]
pub struct ProjectWizard {
    pub step: usize,
    pub code_touched: bool,
    pub tpl: &'static str,
    pub customer_id: String,
    /// El espacio del proyecto (GTC, PBR, FFH, TSM o Estudio): de inicio, el que se está viendo.
    pub space_id: String,
    pub mode: &'static str,
    pub make_tasks: bool,
    pub start_now: bool,
    pub error: Option<String>,
    /// La animación de entrada (no se repite al volver de «Cliente nuevo»).
    pub seq: u64,
    pub customer_open: bool,
    pub stash: BTreeMap<&'static str, String>,
}

/// Los campos de texto del asistente.
pub struct WizardInputs {
    pub name: Entity<InputState>,
    pub code: Entity<InputState>,
    pub query: Entity<InputState>,
    pub budget: Entity<InputState>,
    pub rate: Entity<InputState>,
    pub desc: Entity<TextareaState>,
}

impl WizardInputs {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Rediseño de la web de Café Ávila"));
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("WEB"));
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar cliente…"));
        let budget = cx.new(|cx| InputState::new(window, cx));
        let rate = cx.new(|cx| InputState::new(window, cx));
        let desc = cx.new(|cx| TextareaState::new(window, cx).rows(2).placeholder("Qué se entrega y para qué"));
        // El nombre propone la clave mientras no se haya tocado (`shownCode`).
        cx.subscribe_in(&name, window, |this, st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => this.wizard_submit(window, cx),
            InputEvent::Change => {
                if this.project_wizard.as_ref().is_some_and(|w| !w.code_touched) {
                    let name = st.read(cx).value().to_string();
                    let code = if name.trim().is_empty() { String::new() } else { code_from(&name, &this.work_all().taken_codes("")) };
                    this.wiz.code.update(cx, |s, cx| s.set_value(code, window, cx));
                }
                cx.notify();
            }
        })
        .detach();
        // La clave se limpia al escribir (`cleanCode`): mayúsculas, letras y números, hasta 6.
        cx.subscribe_in(&code, window, |this, st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => this.wizard_submit(window, cx),
            InputEvent::Change => {
                let typed = st.read(cx).value().to_string();
                let clean = clean_code(&typed);
                if clean != typed {
                    st.update(cx, |s, cx| s.set_value(clean, window, cx));
                }
                if let Some(w) = this.project_wizard.as_mut() {
                    w.code_touched = true;
                }
                cx.notify();
            }
        })
        .detach();
        for st in [&query, &budget, &rate] {
            cx.subscribe_in(st, window, |this, _st, ev: &InputEvent, window, cx| match ev {
                InputEvent::Focus | InputEvent::Blur | InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.wizard_submit(window, cx),
            })
            .detach();
        }
        cx.subscribe_in(&desc, window, |_this, _st, ev: &InputEvent, _window, cx| {
            if matches!(ev, InputEvent::Focus | InputEvent::Blur) {
                cx.notify();
            }
        })
        .detach();
        Self { name, code, query, budget, rate, desc }
    }

    /// Campos de una línea (para el anillo de foco).
    pub fn inputs(&self) -> [&Entity<InputState>; 5] {
        [&self.name, &self.code, &self.query, &self.budget, &self.rate]
    }

    pub fn areas(&self) -> [&Entity<TextareaState>; 1] {
        [&self.desc]
    }
}

/* ── La lista (`Proyectos`) ────────────────────────────────────────────── */

/// El aviso de un proyecto que pasó su fecha de entrega sin terminarse: el título («La entrega
/// era hace 3 días») y qué hacer. Nada si no tiene fecha, si está completado o en pausa, o si aún no vence.
/// Días que lleva pasada la entrega de un proyecto abierto (ni completado ni en pausa).
pub fn late_days(due: &str, status: &str, today: &str) -> Option<i64> {
    if due.is_empty() || status == "completed" || status == "paused" || due >= today {
        return None;
    }
    match (chrono::NaiveDate::parse_from_str(due, "%Y-%m-%d"), chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d")) {
        (Ok(a), Ok(b)) => Some((b - a).num_days()),
        _ => None,
    }
}

pub fn late_delivery(due: &str, status: &str, open_tasks: usize, today: &str) -> Option<(String, String)> {
    let days = late_days(due, status, today)?;
    let title = match days {
        1 => "La entrega era ayer".to_string(),
        n => format!("La entrega era hace {n} días"),
    };
    let rest = match open_tasks {
        0 => "No quedan tareas abiertas: márcalo como completado o mueve la fecha de entrega.".to_string(),
        1 => "Queda 1 tarea abierta. Termínala o mueve la fecha de entrega.".to_string(),
        n => format!("Quedan {n} tareas abiertas. Termínalas o mueve la fecha de entrega."),
    };
    Some((title, rest))
}

pub fn render_projects(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    if let Some(id) = app.project_page.clone() {
        return render_project_page(app, &id, p, cx);
    }
    let all = &app.snapshot.projects;
    let count = |f: &str| all.iter().filter(|x| filter_match(&x.status, f)).count();
    let new_btn = |id: &'static str, ico: Option<IconName>, cx: &mut Context<SchwarckApp>| -> AnyElement {
        hero_button_md(id, ico, "Nuevo proyecto", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewProject, w, cx)))
            .into_any_element()
    };
    let page = div().w_full().flex().flex_col().gap(px(24.0)).child(page_header(
        "TRABAJO",
        "Proyectos",
        {
            let today = forms::local_today();
            let late = all.iter().filter(|x| late_days(&x.due_date, &x.status, &today).is_some()).count();
            let base = format!("{} en curso · {} pendientes · {} completados", count("active"), count("pending"), count("completed"));
            match late {
                0 => base,
                1 => format!("{base} · 1 con la entrega pasada"),
                n => format!("{base} · {n} con la entrega pasada"),
            }
        },
        Some(new_btn("pr-new", Some(IconName::Plus), cx)),
        p,
    ));
    if all.is_empty() {
        return page
            .child(empty_state(
                IconName::Folder,
                "Todavía no hay proyectos",
                "Cada proyecto es de un cliente: tiene etapas, tareas, horas y sus documentos.",
                Some(new_btn("pr-emp", None, cx)),
                p,
            ))
            .into_any_element();
    }

    // `Tabs` con la cuenta de cada pestaña (`ms-1 text-xs text-muted`).
    let f_idx = FILTERS.iter().position(|(k, _)| *k == app.projects_filter).unwrap_or(0);
    let tab_items: Vec<AnyElement> = FILTERS
        .iter()
        .enumerate()
        .map(|(i, &(k, label))| {
            tab_item(ElementId::Name(format!("pf-{k}").into()), None, label, i == f_idx, TabsVariant::Track, p)
                .child(div().ml(px(-2.0)).text_xs().text_color(p.muted).child(count(k).to_string()))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.projects_filter = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let page = page.child(sliding_tabs(&app.tabs_reg, "projects-filter-tabs", f_idx, TabsVariant::Track, tab_items, p));

    let list = shown_projects(all, app.projects_filter);
    if list.is_empty() {
        return page.child(div().text_sm().text_color(p.muted).child("Ninguno en este filtro.")).into_any_element();
    }
    // `grid gap-3 sm:grid-cols-2 xl:grid-cols-3`.
    let cols = if app.view_w >= 1280.0 {
        3
    } else if app.view_w >= 640.0 {
        2
    } else {
        1
    };
    let w = app.work();
    let cards: Vec<AnyElement> = list.into_iter().map(|pr| project_card(&w, pr, p, cx).into_any_element()).collect();
    page.child(div().w_full().grid().grid_cols(cols).gap(px(12.0)).children(cards)).into_any_element()
}

/// `ProjectCard`: la `Card` entera abre la ficha y se aclara al pasar (`hover:bg-surface-hover`).
fn project_card(w: &Work, pr: &Project, p: Palette, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let s = w.project_stats(pr);
    let customer = w.customer_of(pr).map(|c| c.name.clone()).unwrap_or_else(|| "Sin cliente".into());
    let (label, tone) = forms::project_status(&pr.status);
    let name = if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() };
    let money_line =
        if s.budget != 0.0 { format!("{} de {}", money(s.earned, &s.cur), money(s.budget, &s.cur)) } else { format!("{} ganado", money(s.earned, &s.cur)) };
    let hover = p.card_hover();
    let pid = pr.id.clone();
    hero_card(CardVariant::Default, p)
        .id(ElementId::Name(format!("pr-card-{}", pr.id).into()))
        .h_full()
        .min_w(px(0.0))
        .cursor_pointer()
        .hover(move |st| st.bg(hover))
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_project(&pid, cx)))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_col()
                        .child(div().font_family("Consolas").text_xs().text_color(p.muted).child(project_code(pr)))
                        .child(div().truncate().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name))
                        .child(div().truncate().text_xs().text_color(p.muted).child(customer)),
                )
                .child(soft_chip(label, tone, p).flex_none()),
        )
        .child(progress_sm(
            format!("{}/{} etapas", s.stages_done, s.stages_total),
            format!("{}/{} tareas", s.done.len(), s.tasks.len()),
            s.progress,
            if pr.status == "completed" { p.success } else { p.accent },
            p,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .text_color(p.muted)
                .child(money_line)
                .child(duration_text(s.minutes)),
        )
        .when_some(late_days(&pr.due_date, &pr.status, &forms::local_today()), |card, days| {
            let text = match days {
                1 => "La entrega era ayer".to_string(),
                n => format!("La entrega era hace {n} días"),
            };
            card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_xs()
                    .text_color(p.danger)
                    .child(icon(IconName::Clock, 12.0, p.danger))
                    .child(text),
            )
        })
}

/// `ProgressBar size="sm"` (`progress-bar.css`): rejilla «label output / track track» con `gap-1`,
/// la salida `text-xs font-medium text-muted` y la pista de 4 px (`rounded` 2 px, `bg-default`).
pub(crate) fn progress_sm(label: String, output: String, ratio: f64, fill: Hsla, p: Palette) -> Div {
    let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) as f32 } else { 0.0 };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(p.muted).child(label))
                .child(div().flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(output)),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(p.surface_tertiary)
                .overflow_hidden()
                .child(schwarck_ui::animate_fill("proj-bar", ratio, div().h_full().rounded(px(2.0)).bg(fill))),
        )
}

/* ── `Stepper` (`src/ui/pro/Stepper.jsx`, horizontal y con `onChange`) ─── */

/// Qué hace tocar un paso.
#[derive(Clone)]
pub(crate) enum StepTarget {
    Wizard,
    Stages(String),
    /// El estado de una tarea (`Tarea.jsx`).
    Task(String),
    /// La etapa de una publicación (`Pieza.jsx`).
    Post(String),
}

/// `ol flex items-start`: cada paso `flex-1` centrado con su botón `rounded-2xl p-1`, el punto
/// `size-7` y el texto debajo (`gap-2`). La línea `h-0.5` a `top-3.5` va del centro de un paso + 20 px
/// al centro del siguiente − 20 px: aquí cada paso pinta su mitad de las dos líneas que lo tocan.
/// `numbered={false}`: el actual lleva un punto `size-2 bg-accent` y los que faltan, el círculo vacío.
pub(crate) fn stepper(
    id: &str,
    steps: Vec<(String, Option<String>)>,
    current: usize,
    target: StepTarget,
    numbered: bool,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Div {
    let n = steps.len();
    let line_color = move |i: usize| if i < current { p.accent } else { p.surface_tertiary };
    div().w_full().flex().items_start().children(steps.into_iter().enumerate().map(|(i, (title, desc))| {
        let done = i < current;
        let active = i == current;
        let last = i + 1 == n;
        let line = div()
            .absolute()
            .top(px(14.0))
            .left_0()
            .right_0()
            .h(px(2.0))
            .flex()
            .child(div().flex_1().h_full().when(i > 0, |d| d.bg(line_color(i.saturating_sub(1))).rounded_r(px(1.0))))
            .child(div().w(px(40.0)).flex_none())
            .child(div().flex_1().h_full().when(!last, |d| d.bg(line_color(i)).rounded_l(px(1.0))));
        let dot = div()
            .size(px(28.0))
            .flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD);
        let dot = if done {
            dot.bg(p.accent).child(icon(IconName::Check, 14.0, p.accent_fg))
        } else if active {
            let dot = dot.border_2().border_color(p.accent).bg(p.surface).text_color(p.accent);
            if numbered { dot.child((i + 1).to_string()) } else { dot.child(div().size(px(8.0)).rounded_full().bg(p.accent)) }
        } else {
            let dot = dot.border_2().border_color(p.surface_tertiary).bg(p.surface).text_color(p.muted);
            if numbered { dot.child((i + 1).to_string()) } else { dot }
        };
        let mut text = div().flex().min_w(px(0.0)).flex_col().items_center().text_center().child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active {
                    p.accent
                } else if done {
                    p.fg
                } else {
                    p.muted
                })
                .child(title),
        );
        if let Some(d) = desc {
            text = text.child(div().text_xs().text_color(p.muted).child(d));
        }
        let tgt = target.clone();
        let button = div()
            .id(ElementId::Name(format!("{id}-{i}").into()))
            .flex()
            .min_w(px(0.0))
            .rounded(px(16.0))
            .p(px(4.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, window, cx| match &tgt {
                StepTarget::Wizard => this.wizard_go(i, window, cx),
                StepTarget::Stages(pid) => this.toggle_project_stage(pid, i, cx),
                StepTarget::Task(tid) => this.set_task_status_from_page(tid, i, cx),
                StepTarget::Post(pid) => {
                    if let Some((st, _)) = schwarck_core::marketing::POST_STATUS.get(i) {
                        this.mk_set_status(pid, st, cx);
                    }
                }
            }))
            .child(div().flex().flex_col().items_center().gap(px(8.0)).child(dot).child(text)).pressable(None, 16.0, p);
        div().relative().flex().min_w(px(0.0)).flex_1().justify_center().child(line).child(button)
    }))
}

/* ── La ficha (`Proyecto`) ─────────────────────────────────────────────── */

pub fn render_project_page(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let w = app.work();
    let Some(pr) = w.project(id) else {
        return div()
            .w_full()
            .child(empty_state(
                IconName::Folder,
                "Ese proyecto ya no existe",
                "",
                Some(
                    hero_button_md("pr-gone", None, "Ver proyectos", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_project_page(cx)))
                        .into_any_element(),
                ),
                p,
            ))
            .into_any_element();
    };
    let s = w.project_stats(pr);
    let customer = w.customer_of(pr).map(|c| c.name.clone());
    let md = app.view_w >= 768.0;
    let lg = app.view_w >= 1024.0;
    let xl = app.view_w >= 1280.0;

    // `Link href="#/proyectos" className="w-fit text-sm text-muted"` con `ArrowLeft size-4`.
    let back = div()
        .id("pr-back")
        .self_start()
        .flex()
        .items_center()
        .rounded(px(12.0))
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .cursor_pointer()
        .hover(hover_underline(p))
        .child(icon(IconName::ArrowLeft, 16.0, p.muted))
        .child("Proyectos")
        .on_click(cx.listener(|this, _ev, _w, cx| this.close_project_page(cx)));

    let eyebrow = format!("{} · {}", project_code(pr), customer.clone().unwrap_or_else(|| "Sin cliente".into())).to_uppercase();
    let when: Vec<String> = [
        (!pr.start_date.is_empty()).then(|| format!("Desde el {}", short_date_es(&pr.start_date))),
        (!pr.due_date.is_empty()).then(|| format!("entrega el {}", short_date_es(&pr.due_date))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let actions = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(space_dropdown(app, pr, p, cx))
        .child(status_dropdown(app, pr, p, cx))
        .child(actions_group(app, pr, s.unbilled_value, &s.cur, p, cx));
    let header = page_header(eyebrow, pr.name.clone(), when.join(", "), Some(actions.into_any_element()), p);

    let stats = div()
        .w_full()
        .grid()
        .grid_cols(if xl {
            6
        } else if md {
            3
        } else {
            2
        })
        .gap(px(12.0))
        .child(stat(
            "Presupuesto restante",
            money(s.left, &s.cur),
            if s.budget != 0.0 { format!("de {}", money(s.budget, &s.cur)) } else { "Sin presupuesto".into() },
            (s.left < 0.0).then_some(p.danger),
            p,
        ))
        .child(stat("Ganado", money(s.earned, &s.cur), "Horas y tareas cerradas".into(), None, p))
        .child(stat("Facturado", money(s.invoiced, &s.cur), format!("{} facturas", s.invoices.len()), None, p))
        .child(stat("Cobrado", money(s.paid, &s.cur), if s.due != 0.0 { format!("faltan {}", money(s.due, &s.cur)) } else { "Al día".into() }, None, p))
        .child(stat(
            "Horas",
            duration_text(s.minutes),
            if s.unbilled_minutes != 0.0 { format!("{} sin facturar", duration_text(s.unbilled_minutes)) } else { "Todo facturado".into() },
            None,
            p,
        ))
        .child(stat("Tareas", format!("{}/{}", s.done.len(), s.tasks.len()), "hechas".into(), None, p));

    let mut page = div().w_full().flex().flex_col().gap(px(24.0)).child(back).child(header);
    if let Some(text) = late_delivery(&pr.due_date, &pr.status, s.tasks.len().saturating_sub(s.done.len()), &forms::local_today()) {
        page = page.child(hero_alert(Tone::Warning, text.0, Some(text.1.into()), None, p));
    }
    page = page.child(stats);

    // «Etapas»: el `Stepper` en un `ScrollShadow` horizontal (`-mx-1 px-1 pb-1`, `min-w-[30rem]`).
    if !pr.stages.is_empty() {
        let steps: Vec<(String, Option<String>)> = pr
            .stages
            .iter()
            .map(|st| (st.name.clone(), (st.done && !st.done_at.is_empty()).then(|| short_date_es(st.done_at.get(..10).unwrap_or(&st.done_at)))))
            .collect();
        let current = pr.stages.iter().filter(|st| st.done).count();
        let scroll = scroll_shadow("pr-stages-ss", div()
            .id("pr-stages-scroll")
            .w_full()
            .overflow_x_scroll()
            .mx(px(-4.0))
            .px(px(4.0))
            .pb(px(4.0))
            .child(stepper("pr-stage", steps, current, StepTarget::Stages(pr.id.clone()), true, p, cx).min_w(px(480.0))), ScrollAxis::Horizontal, p.surface);
        page = page.child(panel(
            "Etapas",
            Some("Toca una etapa para marcarla hecha (y las de antes); toca una hecha para volver a ella.".into()),
            None,
            scroll,
            p,
        ));
    }

    let tasks = tasks_panel(&w, &s.tasks, &pr.id, p, cx);
    let right = div()
        .flex()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(16.0))
        .child(docs_panel(&s.docs, p, cx))
        .child(crate::pages_view::pages_panel(app, "", &pr.id, p, cx))
        .child(activity_panel(&w, pr, &s.tasks, &s.docs, p, cx));
    page = page.child(if lg {
        div().w_full().grid().grid_cols(3).gap(px(16.0)).child(tasks.col_span(2)).child(right)
    } else {
        div().w_full().flex().flex_col().gap(px(16.0)).child(tasks).child(right)
    });

    if !pr.description.is_empty() {
        page = page.child(panel("Descripción", None, None, markdown::rich_view("pr-desc", &pr.description, p), p));
    }

    let pid = pr.id.clone();
    let pname = pr.name.clone();
    page.child(
        div().w_full().flex().justify_end().child(
            button("pr-del", "Eliminar proyecto", BtnVariant::DangerSoft, BtnSize::Sm, None, None, false, false, p).on_click(cx.listener(
                move |this, _ev, _w, cx| {
                    this.request_delete(
                        ConfirmDelete {
                            table: "crm_projects",
                            ids: vec![pid.clone()],
                            heading: format!("¿Eliminar {pname}?"),
                            message: "Se borran sus tareas y sus horas. Los documentos y las páginas se quedan, sin proyecto.".into(),
                            close_editor: false,
                        },
                        cx,
                    );
                },
            )),
        ),
    )
    .into_any_element()
}

/// El espacio del proyecto (GTC, PBR, FFH, TSM o Estudio). Al cambiarlo se mueven con él sus
/// tareas, horas y documentos.
fn space_dropdown(app: &SchwarckApp, pr: &Project, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    use schwarck_core::spaces::{self, Spaced};
    let (bg, hover, fg, _) = resolve_button_colors(BtnVariant::Secondary, p);
    let cur = pr.space_id();
    let label: SharedString = app.spaces.iter().find(|s| s.id == cur).map(|s| s.key.clone()).unwrap_or_else(|| "Sin espacio".into()).into();
    let trigger = div()
        .id("pr-space")
        .h(px(36.0))
        .px(px(14.0))
        .rounded_full()
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_sm()
        .text_color(fg)
        .child(match app.spaces.iter().find(|s| s.id == cur) {
            Some(s) => crate::marks::space_mark(s, 20.0),
            None => icon(IconName::Folder, 15.0, fg).into_any_element(),
        })
        .child(label)
        .child(icon(IconName::ChevronDown, 16.0, fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_project_menu("space", cx)));
    let mut wrap = div().relative().child(trigger);
    if app.project_menu == Some("space") {
        let items: Vec<AnyElement> = spaces::ordered(&app.spaces)
            .into_iter()
            .map(|sp| {
                let (pid, sid) = (pr.id.clone(), sp.id.clone());
                schwarck_ui::dropdown_item_lead(ElementId::Name(format!("pr-sp-{}", sp.id).into()), Some(crate::marks::space_mark(sp, 22.0)), format!("{} · {}", sp.key, sp.name), None, None, false, p)
                    .children((cur == sp.id).then(|| div().flex_none().child(icon(IconName::Check, 14.0, p.accent))))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.move_project_to_space(&pid, &sid, cx)))
                    .into_any_element()
            })
            .collect();
        wrap = wrap.child(div().absolute().top(px(42.0)).right(px(0.0)).child(context_menu_popover(app.context_menu_seq, None, items, 240.0, p)));
    }
    wrap
}

/// El `Dropdown` del estado: `Button variant="secondary"` con el `StatusChip` y la flecha; el menú
/// (`placement="bottom end"`, `selectionMode="single"`) marca el actual.
fn status_dropdown(app: &SchwarckApp, pr: &Project, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let (bg, hover, fg, _) = resolve_button_colors(BtnVariant::Secondary, p);
    let (label, tone) = forms::project_status(&pr.status);
    let trigger = div()
        .id("pr-status")
        .h(px(36.0))
        .px(px(16.0))
        .rounded_full()
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(soft_chip(label, tone, p))
        .child(icon(IconName::ChevronDown, 16.0, fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_project_menu("status", cx)));
    let mut wrap = div().relative().child(trigger);
    if app.project_menu == Some("status") {
        let items: Vec<AnyElement> = work::PROJECT_STATUS
            .iter()
            .map(|&(k, label)| {
                let pid = pr.id.clone();
                dropdown_check_item(ElementId::Name(format!("pr-st-{k}").into()), label, None, pr.status == k, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.set_project_status_now(&pid, k, cx)))
                    .into_any_element()
            })
            .collect();
        wrap = wrap.child(div().absolute().top(px(42.0)).right(px(0.0)).child(context_menu_popover(app.context_menu_seq, None, items, 220.0, p)));
    }
    wrap
}

/// `ButtonGroup`: «Nueva tarea» y la flecha con Editar, Registrar horas y Facturar horas.
fn actions_group(app: &SchwarckApp, pr: &Project, unbilled: f64, cur: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let pid_new = pr.id.clone();
    let primary = group_segment_left("pr-newtask", Some(IconName::Plus), Some("Nueva tarea".into()), BtnVariant::Primary, BtnSize::Md, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.new_task_in_project(&pid_new, cx)));
    let chevron = group_segment_right("pr-more", Some(IconName::ChevronDown), None, BtnVariant::Primary, BtnSize::Md, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_project_menu("more", cx)));
    let mut wrap = div().relative().child(split_button_shell(primary.into_any_element(), chevron.into_any_element(), true, BtnVariant::Primary, p));
    if app.project_menu == Some("more") {
        let (pid_e, pid_h, pid_b) = (pr.id.clone(), pr.id.clone(), pr.id.clone());
        let bill_desc: SharedString = if unbilled != 0.0 { format!("{} pendientes", money(unbilled, cur)).into() } else { "Nada pendiente".into() };
        let invoicing = schwarck_core::spaces::invoicing_allowed(&app.spaces, &schwarck_core::spaces::Spaced::space_id(pr));
        let mut items: Vec<AnyElement> = vec![
            dropdown_item("pr-edit", Some(IconName::Pencil), "Editar proyecto", None, None, false, p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_project(&pid_e, w, cx)))
                .into_any_element(),
            dropdown_item("pr-hours", Some(IconName::Clock), "Registrar horas", None, None, false, p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.open_hours_for_project(&pid_h, w, cx)))
                .into_any_element(),
        ];
        // En un espacio sin facturación (GTC: solo tareas y horas) no se ofrece facturar.
        if invoicing {
            items.push(
                dropdown_item("pr-bill", Some(IconName::Receipt), "Facturar horas", Some(bill_desc), None, false, p)
                    .on_click(cx.listener(move |this, _ev, w, cx| this.open_bill_hours(&pid_b, w, cx)))
                    .into_any_element(),
            );
        }
        wrap = wrap.child(div().absolute().top(px(42.0)).right(px(0.0)).child(context_menu_popover(app.context_menu_seq, None, items, 220.0, p)));
    }
    wrap
}

/// Panel «Tareas»: por estado (`TASK_STATUS`), cada una con su clave y su `Chip`.
fn tasks_panel(w: &Work, tasks: &[&Task], pid: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let rank = |t: &Task| TASK_ORDER.iter().position(|k| *k == t.status).map_or(-1, |i| i as i64);
    let mut list: Vec<&Task> = tasks.to_vec();
    list.sort_by_key(|t| rank(t));
    let body: AnyElement = if list.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin tareas todavía.").into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .children(list.into_iter().map(|t| {
                let done = t.status == "done";
                let (label, tone) = forms::task_status(&t.status);
                let tid = t.id.clone();
                let title = if t.title.is_empty() { "Sin título".to_string() } else { t.title.clone() };
                div()
                    .id(ElementId::Name(format!("pr-task-{}", t.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(16.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task(&tid, cx)))
                    .child(if done { icon(IconName::CircleCheck, 16.0, p.success) } else { icon(IconName::ListCheck, 16.0, p.muted) })
                    .child(div().flex_none().font_family("Consolas").text_xs().text_color(p.muted).child(w.task_key(t)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_sm()
                            .text_color(if done { p.muted } else { p.fg })
                            .when(done, |d| d.line_through())
                            .child(title),
                    )
                    .child(soft_chip(label, tone, p).flex_none())
            }))
            .into_any_element()
    };
    let pid = pid.to_string();
    let board = div()
        .id("pr-board")
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.fg)
        .cursor_pointer()
        .hover(hover_underline(p))
        .child("Tablero")
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_project_board(&pid, cx)))
        .into_any_element();
    panel("Tareas", Some(format!("{} en total", tasks.len())), Some(board), body, p)
}

/// Panel «Documentos»: tipo y número, su estado y el total.
fn docs_panel(docs: &[&DocRecord], p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let body: AnyElement = if docs.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin documentos. En una factura, el chip «Proyecto» la enlaza aquí.").into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .children(docs.iter().map(|d| {
                let did = d.id.clone();
                let (label, tone) = forms::doc_status(&d.computed_status());
                let number = if d.number.is_empty() { "(borrador)" } else { d.number.as_str() };
                div()
                    .id(ElementId::Name(format!("pr-doc-{}", d.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(16.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&did, cx)))
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_color(p.fg).child(format!("{} {number}", d.type_label())))
                    .child(soft_chip(label, tone, p).flex_none())
                    .child(div().flex_none().text_color(p.muted).child(money(d.totals().total, &d.currency)))
            }))
            .into_any_element()
    };
    panel("Documentos", None, None, body, p)
}

/// Panel «Actividad»: el `Timeline` de `ProjectActivity` con la fecha a la derecha.
fn activity_panel(w: &Work, pr: &Project, tasks: &[&Task], docs: &[&DocRecord], p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let list = project_activity(pr, tasks, docs, w);
    let body: AnyElement = if list.is_empty() {
        div().text_sm().text_color(p.muted).child("Aquí saldrán las etapas cumplidas, las tareas hechas y los cobros.").into_any_element()
    } else {
        // `<a className="hover:underline">`: subrayado del color del texto.
        let link = |id: String, label: String| {
            div().id(ElementId::Name(id.into())).cursor_pointer().hover(|mut s| {
                s.text_style().underline = Some(UnderlineStyle { thickness: px(1.0), color: None, wavy: false });
                s
            }).child(label)
        };
        let items: Vec<TimelineItem> = list
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                let trailing = when_text(&a.at);
                let (marker, title) = match a.kind {
                    ActivityKind::Stage(t) => (TimelineMarker::Check(p.success), div().child(t).into_any_element()),
                    ActivityKind::Payment(t) => (TimelineMarker::Icon(IconName::CircleCheck, Some(p.success)), div().child(t).into_any_element()),
                    ActivityKind::Note { kind, text } => (
                        TimelineMarker::Icon(if kind == "task-deleted" { IconName::TrashBin } else { IconName::ArrowRightArrowLeft }, None),
                        div().child(text).into_any_element(),
                    ),
                    ActivityKind::Task { id, label } => (
                        TimelineMarker::Icon(IconName::CircleCheck, Some(p.success)),
                        link(format!("pr-act-{i}"), label).on_click(cx.listener(move |this, _ev, _w, cx| this.open_task(&id, cx))).into_any_element(),
                    ),
                    ActivityKind::Doc { id, label } => (
                        TimelineMarker::Icon(IconName::Receipt, None),
                        link(format!("pr-act-{i}"), label).on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&id, cx))).into_any_element(),
                    ),
                };
                TimelineItem { marker, title, badge: None, trailing, description: None }
            })
            .collect();
        pro_timeline(items, p).into_any_element()
    };
    panel("Actividad", None, None, body, p)
}

/* ── El asistente (`NuevoProyecto`) ────────────────────────────────────── */

/// `Modal` con `Modal.Dialog sm:max-w-[720px]`: el fondo cierra; la animación entra una vez.
pub fn render_project_wizard(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let backdrop = div()
        .id("wiz-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
        .flex()
        .items_center()
        .justify_center();
    let Some(wz) = app.project_wizard.as_ref() else {
        return backdrop;
    };
    let seq = wz.seq;
    backdrop.child(animate_modal_enter(ElementId::Name(format!("wiz-anim-{seq}").into()), wizard_card(app, wz, p, vh, cx)))
}

/// `Choice`: `flex items-start gap-3 rounded-2xl p-3`; marcada, `bg-accent-soft ring-2 ring-accent`;
/// si no, `bg-surface-secondary hover:bg-default`. El texto hereda el `text-muted` de `Modal.Body`.
fn choice(id: impl Into<ElementId>, on: bool, p: Palette) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    let el = div().id(id).flex().items_start().gap(px(12.0)).rounded(px(16.0)).p(px(12.0)).cursor_pointer();
    let el = el.ripple(ripple_color(p), 16.0);
    if on { el.bg(p.accent_soft).shadow(p.field_focus_ring()) } else { el.bg(p.surface_secondary).hover(move |s| s.bg(hover)) }
}

fn choice_text(title: String, sub: String, truncate: bool, p: Palette) -> Div {
    let t = div().text_sm().font_weight(FontWeight::MEDIUM).child(title);
    let s = div().text_xs().text_color(p.muted).child(sub);
    let (t, s) = if truncate { (t.truncate(), s.truncate()) } else { (t, s) };
    div().flex().min_w(px(0.0)).flex_col().child(t).child(s)
}

fn wizard_card(app: &SchwarckApp, wz: &ProjectWizard, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> Div {
    // `Modal.Container sm:p-10` y `max-w-[720px]`; el cuerpo: `-mx-[3px] px-1` y `ScrollShadow px-1`.
    let width = (app.view_w - 80.0).clamp(320.0, 720.0);
    let inner = width - 48.0 + 6.0 - 8.0 - 8.0;
    let sm = app.view_w >= 640.0;
    let step = wz.step;
    let last = step + 1 == STEPS.len();

    let header = div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Nuevo proyecto"))
        .child(stepper("wiz-step", STEPS.iter().map(|t| (t.to_string(), None)).collect(), step, StepTarget::Wizard, true, p, cx));

    let content: Vec<AnyElement> = match step {
        0 => wizard_step_what(app, wz, sm, p, cx),
        1 => wizard_step_who(app, wz, sm, p, cx),
        2 => wizard_step_money(app, wz, sm, inner, p, cx),
        3 => wizard_step_when(app, sm, inner, p, cx),
        _ => wizard_step_done(app, wz, sm, p, cx),
    };
    let mut form = div().flex().min_h(px(304.0)).flex_col().gap(px(20.0)).py(px(4.0)).text_sm().text_color(p.muted).children(content);
    if let Some(err) = wz.error.clone() {
        form = form.child(div().text_sm().text_color(p.danger).child(err));
    }
    let body = div().mt(px(8.0)).mx(px(-3.0)).px(px(4.0)).py(px(3.0)).child(
        scroll_shadow("wiz-body-ss", div().id(ElementId::Name(format!("wiz-body-{}", wz.seq).into())).max_h(px(vh * 0.56)).overflow_y_scroll().px(px(4.0)).child(form), ScrollAxis::Vertical, p.overlay),
    );

    let mut footer = div().mt(px(20.0)).flex().flex_wrap().items_center().justify_end().gap(px(8.0));
    if step > 0 {
        footer = footer.child(
            button("wiz-back", "Atrás", BtnVariant::Ghost, BtnSize::Md, Some(IconName::ArrowLeft), None, false, false, p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.wizard_go(step - 1, w, cx))),
        );
    }
    footer = footer.child(div().flex_1());
    footer = footer.child(if last {
        button("wiz-create", "Crear proyecto", BtnVariant::Primary, BtnSize::Md, Some(IconName::CircleCheck), None, false, false, p)
            .on_click(cx.listener(|this, _ev, w, cx| this.wizard_create(w, cx)))
    } else {
        button("wiz-next", "Siguiente", BtnVariant::Primary, BtnSize::Md, None, Some(IconName::ArrowRight), false, false, p)
            .on_click(cx.listener(move |this, _ev, w, cx| this.wizard_go(step + 1, w, cx)))
    });

    div()
        .relative()
        .w(px(width))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(24.0))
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
        .child(header)
        .child(body)
        .child(footer)
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("wiz-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))))
}

/// `TextField` + `Input` de una línea con el marco de HeroUI.
fn text_input(app: &SchwarckApp, st: &Entity<InputState>, label: &str, desc: Option<String>, mono: bool, big: bool, p: Palette) -> Div {
    let input = Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
    let input = if mono { input.font_family("Consolas") } else { input };
    // `Input` pone su propio tamaño de letra y después lo que se le pasa: el grande va en él.
    let input = if big { input.text_base() } else { input };
    let control = hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), false, p);
    hero_text_field(Some(label.to_string().into()), false, desc.map(SharedString::from), None, control, p)
}

/// Paso «El proyecto»: nombre, tipo (plantilla), clave y la frase.
fn wizard_step_what(app: &SchwarckApp, wz: &ProjectWizard, sm: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let tpl = template(wz.tpl);
    let tiles: Vec<AnyElement> = PROJECT_TEMPLATES
        .iter()
        .map(|t| {
            let id = t.id;
            let sub = if t.tasks.is_empty() { format!("{} etapas", t.stages.len()) } else { format!("{} etapas · {} tareas", t.stages.len(), t.tasks.len()) };
            choice(ElementId::Name(format!("wiz-tpl-{id}").into()), wz.tpl == id, p)
                .h_full()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if let Some(w) = this.project_wizard.as_mut() {
                        w.tpl = id;
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(36.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(12.0))
                        .bg(p.surface)
                        .child(icon(t.icon, 16.0, p.muted)),
                )
                .child(choice_text(t.label.to_string(), sub, false, p))
                .into_any_element()
        })
        .collect();
    let kinds = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(hero_label("¿Qué tipo de proyecto es?", false, p))
        .child(div().w_full().grid().grid_cols(if sm { 3 } else { 2 }).gap(px(8.0)).children(tiles))
        .child(hero_description(format!("Etapas: {}", tpl.stages.join(" → ")), p));

    let code = app.wiz.code.read(cx).value().to_string();
    let code_field = text_input(app, &app.wiz.code, "Clave", Some(format!("Tareas: {}-1, -2…", if code.is_empty() { "WEB" } else { &code })), true, false, p);
    let desc_field = hero_text_field(
        Some("En una frase (opcional)".into()),
        false,
        None,
        None,
        hero_field_frame(
            div().w_full().px(px(2.0)).child(Textarea::new(&app.wiz.desc).appearance(false)).into_any_element(),
            app.focused_input == Some(app.wiz.desc.entity_id()),
            false,
            None,
            p,
        ),
        p,
    );
    // `grid gap-4 sm:grid-cols-[10rem_1fr]`.
    let row = if sm {
        div().w_full().flex().items_start().gap(px(16.0)).child(div().w(px(160.0)).flex_none().child(code_field)).child(div().flex_1().min_w(px(0.0)).child(desc_field))
    } else {
        div().w_full().flex().flex_col().gap(px(16.0)).child(code_field).child(desc_field)
    };
    vec![text_input(app, &app.wiz.name, "¿Cómo se llama?", None, false, true, p).into_any_element(), kinds.into_any_element(), row.into_any_element()]
}

/// Paso «Cliente»: buscador, «Cliente nuevo» y los clientes (hasta 40).
fn wizard_step_who(app: &SchwarckApp, wz: &ProjectWizard, sm: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let query = app.wiz.query.read(cx).value().to_string();
    let q = forms::plain(query.trim());
    let customers: Vec<_> = app
        .snapshot
        .customers
        .iter()
        .filter(|c| q.is_empty() || forms::plain(&format!("{} {} {}", c.name, c.company, c.email)).contains(&q))
        .collect();

    let clear = (!query.is_empty()).then(|| {
        search_clear_button("wiz-q-clr", p)
            .on_click(cx.listener(|this, _ev, w, cx| {
                this.wiz.query.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx);
                });
                cx.notify();
            }))
            .into_any_element()
    });
    let input = Input::new(&app.wiz.query).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element();
    let search = hero_search_field(input, clear, app.focused_input == Some(app.wiz.query.entity_id()), p);
    let head = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(hero_label("¿Para quién es?", false, p))
        .child(if sm { div().w(px(256.0)).flex_none().child(search) } else { div().w_full().child(search) });

    let hover = p.surface_tertiary;
    let mut tiles: Vec<AnyElement> = vec![
        div()
            .id("wiz-newcust")
            .h_full()
            .flex()
            .items_start()
            .gap(px(12.0))
            .rounded(px(16.0))
            .p(px(12.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(|this, _ev, w, cx| this.wizard_new_customer(w, cx)))
            .child(
                div()
                    .size(px(36.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(p.surface_secondary)
                    .child(icon(IconName::PersonPlus, 16.0, p.muted)),
            )
            .child(choice_text("Cliente nuevo".into(), "Lo creas ahora y sigues".into(), false, p))
            .into_any_element(),
    ];
    for c in customers.iter().take(40) {
        let cid = c.id.clone();
        let cur = c.currency.clone();
        let sub = [c.company.as_str(), c.currency.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        tiles.push(
            choice(ElementId::Name(format!("wiz-cu-{}", c.id).into()), wz.customer_id == c.id, p)
                .h_full()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if let Some(w) = this.project_wizard.as_mut() {
                        w.customer_id = cid.clone();
                        w.error = None;
                    }
                    if !cur.is_empty() {
                        this.form_values.insert("currency", cur.clone());
                    }
                    cx.notify();
                }))
                .child(person_avatar(&c.name, p).flex_none())
                .child(choice_text(c.name.clone(), if sub.is_empty() { "Cliente".into() } else { sub }, true, p))
                .into_any_element(),
        );
    }
    let mut out = vec![head.into_any_element(), div().w_full().grid().grid_cols(if sm { 2 } else { 1 }).gap(px(8.0)).children(tiles).into_any_element()];
    if customers.is_empty() {
        out.push(div().text_sm().text_color(p.muted).child("Ningún cliente coincide. Crea uno nuevo.").into_any_element());
    }
    if !app.spaces.is_empty() {
        out.push(wizard_space_picker(app, wz, sm, p, cx));
    }
    out
}

/// «¿En qué espacio?»: un `Choice` por espacio, con su clave y su nombre.
fn wizard_space_picker(app: &SchwarckApp, wz: &ProjectWizard, sm: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let tiles: Vec<AnyElement> = schwarck_core::spaces::ordered(&app.spaces)
        .into_iter()
        .map(|sp| {
            let sid = sp.id.clone();
            let sub = if !sp.invoicing {
                "Solo tareas y horas".to_string()
            } else if !sp.group.is_empty() {
                sp.group.clone()
            } else if sp.internal {
                "Trabajo interno".to_string()
            } else {
                sp.name.clone()
            };
            choice(ElementId::Name(format!("wiz-sp-{}", sp.id).into()), wz.space_id == sp.id, p)
                .h_full()
                .flex_col()
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    let before = this.project_wizard.as_ref().map(|w| w.space_id.clone()).unwrap_or_default();
                    if let Some(w) = this.project_wizard.as_mut() {
                        w.space_id = sid.clone();
                        w.error = None;
                    }
                    this.wizard_follow_space(&before, &sid, window, cx);
                    cx.notify();
                }))
                .child(div().flex().items_center().gap(px(8.0)).child(crate::marks::space_mark(sp, 24.0)).child(div().min_w(px(0.0)).truncate().text_sm().font_weight(FontWeight::MEDIUM).child(format!("{} · {}", sp.key, sp.name))))
                .child(div().text_xs().text_color(p.muted).child(sub))
                .into_any_element()
        })
        .collect();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(hero_label("¿En qué espacio va?", false, p))
        .child(div().w_full().grid().grid_cols(if sm { 3 } else { 1 }).gap(px(8.0)).children(tiles))
        .into_any_element()
}

/// Paso «Cobro»: el modo, la moneda y los importes.
fn wizard_step_money(app: &SchwarckApp, wz: &ProjectWizard, sm: bool, inner: f32, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let cur = app.form_values.get("currency").cloned().filter(|c| !c.is_empty()).unwrap_or_else(|| "USD".into());
    // `Choice className="flex-col gap-1"`: en la hoja pesa `gap-3` (va después que `gap-1`).
    let modes: Vec<AnyElement> = MODES
        .iter()
        .map(|&(id, title, text)| {
            choice(ElementId::Name(format!("wiz-mode-{id}").into()), wz.mode == id, p)
                .h_full()
                .flex_col()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if let Some(w) = this.project_wizard.as_mut() {
                        w.mode = id;
                    }
                    cx.notify();
                }))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(div().text_xs().text_color(p.muted).child(text))
                .into_any_element()
        })
        .collect();
    let mode_box = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(hero_label("¿Cómo lo cobras?", false, p))
        .child(div().w_full().grid().grid_cols(if sm { 3 } else { 1 }).gap(px(8.0)).children(modes));
    let currency = app.render_form_currency(&forms::FieldSpec::new("currency", "Moneda", forms::FieldKind::Currency), None, p, cx);

    let mut cells: Vec<Div> = Vec::new();
    if wz.mode != "hours" {
        let label = format!("{} ({cur})", if wz.mode == "both" { "Presupuesto" } else { "Precio total" });
        cells.push(text_input(app, &app.wiz.budget, &label, None, false, false, p));
    }
    let rate_desc = if wz.mode == "fixed" { "Solo para saber cuánto vale tu tiempo; no se cobra aparte." } else { "La de sus tareas y horas, si no tienen otra." };
    cells.push(text_input(app, &app.wiz.rate, &format!("Tarifa por hora ({cur})"), Some(rate_desc.into()), false, false, p));
    let col_w = if sm { (inner - 16.0) / 2.0 } else { inner };
    let amounts = div().w_full().flex().flex_wrap().items_start().gap(px(16.0)).children(cells.into_iter().map(|c| div().w(px(col_w)).child(c)));
    vec![mode_box.into_any_element(), currency, amounts.into_any_element()]
}

/// Paso «Plazos»: las dos fechas y los atajos de entrega.
fn wizard_step_when(app: &SchwarckApp, sm: bool, inner: f32, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let col_w = if sm { (inner - 16.0) / 2.0 } else { inner };
    let start_f = forms::FieldSpec::new("start", "Empieza", forms::FieldKind::Date);
    let due_f = forms::FieldSpec::new("due", "Entrega", forms::FieldKind::Date);
    let start_el = app.render_form_date(&start_f, col_w, false, None, None, p, cx);
    let due_el = app.render_form_date(&due_f, col_w, false, None, None, p, cx);
    let dates = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_start()
        .gap(px(16.0))
        .child(div().w(px(col_w)).child(start_el))
        .child(div().w(px(col_w)).child(due_el));

    let start = app.form_values.get("start").cloned().filter(|s| !s.is_empty()).unwrap_or_else(forms::local_today);
    let due = app.form_values.get("due").cloned().unwrap_or_default();
    let mut spans = div().flex().flex_wrap().gap(px(6.0));
    for (label, days) in SPANS {
        let target = add_days_iso(&start, days);
        let variant = if due == target { BtnVariant::Primary } else { BtnVariant::Tertiary };
        spans = spans.child(
            button(ElementId::Name(format!("wiz-span-{days}").into()), label, variant, BtnSize::Sm, Some(IconName::Calendar), None, false, false, p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.set_form_value("due", target.clone(), w, cx))),
        );
    }
    spans = spans.child(
        button("wiz-span-none", "Sin fecha", if due.is_empty() { BtnVariant::Primary } else { BtnVariant::Tertiary }, BtnSize::Sm, None, None, false, false, p)
            .on_click(cx.listener(|this, _ev, w, cx| this.set_form_value("due", String::new(), w, cx))),
    );
    let quick = div().flex().flex_col().gap(px(8.0)).child(hero_label("Entrega en…", false, p)).child(spans);
    vec![dates.into_any_element(), quick.into_any_element()]
}

/// Paso «Listo»: el resumen, las primeras tareas y «Empieza ya».
fn wizard_step_done(app: &SchwarckApp, wz: &ProjectWizard, sm: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let tpl = template(wz.tpl);
    let name = app.wiz.name.read(cx).value().trim().to_string();
    let code = clean_code(&app.wizard_shown_code(cx));
    let cur = app.form_values.get("currency").cloned().filter(|c| !c.is_empty()).unwrap_or_else(|| "USD".into());
    let budget = forms::parse_amount_es(app.wiz.budget.read(cx).value().trim()).unwrap_or(0.0);
    let rate = forms::parse_amount_es(app.wiz.rate.read(cx).value().trim()).unwrap_or(0.0);
    let start = app.form_values.get("start").cloned().unwrap_or_default();
    let due = app.form_values.get("due").cloned().unwrap_or_default();
    let customer = app.snapshot.customers.iter().find(|c| c.id == wz.customer_id).map(|c| c.name.clone()).unwrap_or_else(|| "—".into());
    let space = app.spaces.iter().find(|s| s.id == wz.space_id).map(|s| format!("{} · {}", s.key, s.name)).unwrap_or_else(|| "Sin espacio".into());
    let rows: [(&str, String); 7] = [
        ("Proyecto", format!("{name} · {code}")),
        ("Cliente", customer),
        ("Espacio", space),
        ("Tipo", format!("{} ({} etapas)", tpl.label, tpl.stages.len())),
        ("Cobro", charge_text(wz.mode, budget, rate, &cur)),
        ("Empieza", if start.is_empty() { "—".into() } else { date_text_es(&start) }),
        ("Entrega", if due.is_empty() { "Sin fecha".into() } else { date_text_es(&due) }),
    ];
    // `dl grid gap-x-6 gap-y-3 rounded-2xl bg-surface-secondary p-4 text-sm sm:grid-cols-2`.
    let dl = div()
        .w_full()
        .grid()
        .grid_cols(if sm { 2 } else { 1 })
        .gap_x(px(24.0))
        .gap_y(px(12.0))
        .rounded(px(16.0))
        .bg(p.surface_secondary)
        .p(px(16.0))
        .text_sm()
        .children(rows.into_iter().map(|(k, v)| {
            div().flex().flex_col().child(div().text_xs().text_color(p.muted).child(k)).child(div().font_weight(FontWeight::MEDIUM).child(v))
        }));
    let mut out = vec![dl.into_any_element()];
    let anim = |key: &'static str| if app.last_toggled_switch == Some(key) { app.switch_seq } else { 0 };
    if !tpl.tasks.is_empty() {
        let mut block = div().flex().flex_col().gap(px(8.0)).child(
            switch_field(
                "wiz-sw-tasks",
                format!("Crear sus {} primeras tareas", tpl.tasks.len()),
                None,
                wz.make_tasks,
                SwitchSize::Md,
                SwitchIcons::default(),
                anim("wiz-tasks"),
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.last_toggled_switch = Some("wiz-tasks");
                this.switch_seq += 1;
                if let Some(w) = this.project_wizard.as_mut() {
                    w.make_tasks = !w.make_tasks;
                }
                cx.notify();
            })),
        );
        if wz.make_tasks {
            block = block.child(
                div()
                    .ml(px(48.0))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(tpl.tasks.iter().map(|t| div().rounded_full().bg(p.surface_secondary).px(px(10.0)).py(px(4.0)).text_xs().child(*t))),
            );
        }
        out.push(block.into_any_element());
    }
    out.push(
        switch_field(
            "wiz-sw-now",
            "Empieza ya",
            Some("En curso desde hoy. Si no, queda pendiente.".into()),
            wz.start_now,
            SwitchSize::Md,
            SwitchIcons::default(),
            anim("wiz-now"),
            p,
        )
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.last_toggled_switch = Some("wiz-now");
            this.switch_seq += 1;
            if let Some(w) = this.project_wizard.as_mut() {
                w.start_now = !w.start_now;
            }
            cx.notify();
        }))
        .into_any_element(),
    );
    out
}

/* ── Acciones ──────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// `go('#/proyectos/<id>')`: la ficha ocupa la sección Proyectos.
    pub fn open_project(&mut self, id: &str, cx: &mut Context<Self>) {
        self.go_section(Section::Proyectos, cx);
        self.project_page = Some(id.to_string());
        cx.notify();
    }

    /// `go('#/proyectos')`: la lista recién montada (pestaña «Abiertos»).
    pub fn close_project_page(&mut self, cx: &mut Context<Self>) {
        self.go_section(Section::Proyectos, cx);
        cx.notify();
    }

    pub fn toggle_project_menu(&mut self, which: &'static str, cx: &mut Context<Self>) {
        let open = self.project_menu != Some(which);
        self.close_floating_menus(cx);
        self.project_menu = open.then_some(which);
        if open {
            self.context_menu_seq = self.context_menu_seq.wrapping_add(1);
        }
        cx.notify();
    }

    /// Mueve el proyecto (y sus tareas, horas y documentos) a otro espacio.
    pub fn move_project_to_space(&mut self, id: &str, space_id: &str, cx: &mut Context<Self>) {
        self.project_menu = None;
        let name = self.spaces.iter().find(|s| s.id == space_id).map(|s| s.key.clone()).unwrap_or_default();
        match self.db.set_project_space(id, space_id) {
            Ok(_) => {
                // Si el espacio que se ve ya no lo incluye, se pasa a ver el nuevo para no perderlo de vista.
                if !self.space_filter.allows_in(&self.spaces, space_id) {
                    self.space_filter = schwarck_core::spaces::SpaceFilter::One(space_id.to_string());
                    let _ = self.db.save_space_filter(&self.space_filter);
                }
                self.refresh_data();
                self.push_toast(format!("Proyecto movido a {name}, con sus tareas y horas"), Tone::Success, cx);
            }
            Err(_) => self.push_toast("No se pudo mover el proyecto", Tone::Danger, cx),
        }
        cx.notify();
    }

    fn update_project(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut Project)) {
        if let Some(mut pr) = self.snapshot.projects.iter().find(|x| x.id == id).cloned() {
            f(&mut pr);
            let _ = self.db.save_project(pr);
            self.refresh_data();
        }
        cx.notify();
    }

    /// `setProjectStatus` desde el menú del estado (sin aviso, como la web).
    pub fn set_project_status_now(&mut self, id: &str, status: &str, cx: &mut Context<Self>) {
        self.project_menu = None;
        self.update_project(id, cx, |pr| work::set_project_status(pr, status));
    }

    /// `toggleStage` al tocar una etapa.
    pub fn toggle_project_stage(&mut self, id: &str, index: usize, cx: &mut Context<Self>) {
        self.update_project(id, cx, |pr| work::toggle_stage(pr, index));
    }

    /// `#/tareas/nueva?p=<id>`: Tareas se abre con ese proyecto elegido, la tarea se crea al momento
    /// en él y se abre su ficha (al volver, la lista sigue en el proyecto).
    pub fn new_task_in_project(&mut self, project_id: &str, cx: &mut Context<Self>) {
        self.go_section(Section::Tareas, cx);
        self.tasks_project = project_id.to_string();
        self.add_task("todo", cx);
    }

    /// `#/tareas/<id>`: la ficha de la tarea vive en Tareas.
    pub fn open_task(&mut self, id: &str, cx: &mut Context<Self>) {
        self.go_section(Section::Tareas, cx);
        self.open_task_page(id, cx);
    }

    /// «Tablero» (`#/tareas?p=<id>`).
    pub fn open_project_board(&mut self, project_id: &str, cx: &mut Context<Self>) {
        self.go_section(Section::Tareas, cx);
        self.tasks_project = project_id.to_string();
        cx.notify();
    }

    /// «Registrar horas» (`#/horas/nueva?p=<id>`): Horas con el formulario abierto en el proyecto.
    pub fn open_hours_for_project(&mut self, project_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.project_menu = None;
        self.go_section(Section::Horas, cx);
        self.open_hours_form(None, None, Some(project_id), window, cx);
    }

    /// «Editar proyecto»: `ProjectForm` con lo guardado.
    pub fn open_edit_project(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.project_menu = None;
        let Some(pr) = self.snapshot.projects.iter().find(|x| x.id == id).cloned() else {
            return;
        };
        let code = if pr.code.is_empty() { code_from(&pr.name, &self.work_all().taken_codes(&pr.id)) } else { pr.code.clone() };
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        v.insert("name", pr.name.clone());
        v.insert("code", code);
        v.insert("customer", pr.customer_id.clone());
        v.insert("currency", pr.currency.clone());
        v.insert("budget", forms::amount_text_es(pr.budget));
        v.insert("rate", forms::amount_text_es(pr.rate));
        v.insert("start", pr.start_date.clone());
        v.insert("due", pr.due_date.clone());
        v.insert("description", pr.description.clone());
        self.editing_project_id = Some(pr.id);
        self.prefill_form(ModalKind::EditProject, v, window, cx);
    }

    /// «Facturar horas»: todo lo pendiente, una línea por tarea.
    pub fn open_bill_hours(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.project_menu = None;
        self.billing_project_id = Some(id.to_string());
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        v.insert("period", "all".into());
        v.insert("group", "task".into());
        self.prefill_form(ModalKind::BillHours, v, window, cx);
    }

    /// `onSubmit` de `ProjectForm` (el nombre ya lo comprobó el formulario).
    pub(crate) fn submit_edit_project(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).cloned().unwrap_or_default();
        let Some(mut pr) = self.editing_project_id.as_ref().and_then(|id| self.snapshot.projects.iter().find(|x| &x.id == id)).cloned() else {
            self.close_modal(cx);
            return;
        };
        let name = text("name");
        let taken = self.work_all().taken_codes(&pr.id);
        let typed = clean_code(&text("code"));
        let next = if typed.is_empty() { code_from(&name, &taken) } else { typed };
        let error = if !valid_code(&next) {
            Some("La clave tiene que empezar por una letra.".to_string())
        } else if taken.contains(&next) {
            Some(format!("La clave {next} ya la usa otro proyecto."))
        } else if text("customer").is_empty() {
            Some("Elige de qué cliente es el proyecto.".to_string())
        } else {
            None
        };
        if let Some(msg) = error {
            self.form_error = Some(msg.into());
            cx.notify();
            return;
        }
        if !pr.code.is_empty() && pr.code != next {
            pr.old_codes = next_old_codes(&pr.old_codes, &pr.code, &next);
        }
        let amount = |k: &str| forms::parse_amount_es(&text(k)).unwrap_or(0.0).max(0.0);
        pr.name = name;
        pr.code = next;
        pr.customer_id = text("customer");
        pr.currency = text("currency");
        pr.budget = amount("budget");
        pr.rate = amount("rate");
        pr.start_date = text("start");
        pr.due_date = text("due");
        pr.description = text("description");
        let _ = self.db.save_project(pr);
        self.editing_project_id = None;
        self.close_modal(cx);
        self.reload("Proyecto guardado", Tone::Success, cx);
    }

    /// `onSubmit` de `BillHours`: sin nada pendiente no hace nada; si no, crea la factura y la abre.
    pub(crate) fn submit_bill_hours(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let Some(pid) = self.billing_project_id.clone() else {
            self.close_modal(cx);
            return;
        };
        let period = v.get("period").cloned().filter(|x| !x.is_empty()).unwrap_or_else(|| "all".into());
        let group = v.get("group").cloned().filter(|x| !x.is_empty()).unwrap_or_else(|| "task".into());
        let (entries, tasks): (Vec<String>, Vec<String>) = {
            let w = self.work();
            let Some(pr) = w.project(&pid) else {
                return;
            };
            let (e, t) = w.unbilled_work(pr, &period, &forms::local_today());
            (e.iter().map(|x| x.id.clone()).collect(), t.iter().map(|x| x.id.clone()).collect())
        };
        if entries.is_empty() && tasks.is_empty() {
            return;
        }
        match self.db.bill_work(&pid, &entries, &tasks, &group) {
            Ok(Some(doc)) => {
                self.billing_project_id = None;
                self.close_modal(cx);
                self.reload("Factura creada con lo pendiente", Tone::Success, cx);
                self.open_doc(&doc.id, cx);
            }
            _ => self.push_toast("No se pudo crear la factura", Tone::Danger, cx),
        }
    }

    /* El asistente */

    /// La tarifa por hora y la moneda con que nace un proyecto de un espacio: las del espacio
    /// (Negocio › Espacios) si las tiene, y si no las de los ajustes.
    pub fn space_project_defaults(&self, space_id: &str) -> (f64, String) {
        let sp = self.spaces.iter().find(|s| !space_id.is_empty() && s.id == space_id);
        let rate = sp.and_then(|s| s.rate).filter(|r| *r > 0.0).unwrap_or_else(|| work::settings_rate(&self.biz));
        let cur = sp.map(|s| s.currency.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| work::settings_currency(&self.biz));
        (rate, cur)
    }

    /// Al cambiar de espacio en el asistente: la tarifa y la moneda siguen al espacio nuevo, salvo
    /// que ya se hayan cambiado a mano.
    fn wizard_follow_space(&mut self, before: &str, after: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (old_rate, old_cur) = self.space_project_defaults(before);
        let (new_rate, new_cur) = self.space_project_defaults(after);
        let typed = self.wiz.rate.read(cx).value().trim().to_string();
        if forms::parse_amount_es(&typed).unwrap_or(0.0) == old_rate && old_rate != new_rate {
            let text = forms::amount_text_es(new_rate);
            self.wiz.rate.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        if self.form_values.get("currency").is_some_and(|c| *c == old_cur) {
            self.form_values.insert("currency", new_cur);
        }
    }

    /// Abre `NuevoProyecto`: sin cliente, moneda y tarifa del espacio (o de los ajustes), empieza hoy.
    pub fn open_project_wizard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_popover = None;
        // Moneda y tarifa del espacio en el que se crea (si las tiene); si no, las de los ajustes.
        let (rate, cur) = self.space_project_defaults(&self.space_filter.new_space());
        let mut v: BTreeMap<&'static str, String> = BTreeMap::new();
        v.insert("currency", cur);
        v.insert("start", forms::local_today());
        v.insert("due", String::new());
        self.form_values = v;
        self.form_errors.clear();
        self.form_error = None;
        self.form_open_select = None;
        self.form_open_date = None;
        let budget = forms::amount_text_es(0.0);
        let rate = forms::amount_text_es(rate);
        for (st, value) in [
            (self.wiz.name.clone(), String::new()),
            (self.wiz.code.clone(), String::new()),
            (self.wiz.query.clone(), String::new()),
            (self.wiz.budget.clone(), budget),
            (self.wiz.rate.clone(), rate),
        ] {
            st.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        self.wiz.desc.update(cx, |s, cx| s.set_value("", window, cx));
        self.modal_seq += 1;
        self.project_wizard = Some(ProjectWizard {
            step: 0,
            code_touched: false,
            tpl: "web",
            customer_id: String::new(),
            space_id: self.space_filter.new_space(),
            mode: "fixed",
            make_tasks: true,
            start_now: true,
            error: None,
            seq: self.modal_seq,
            customer_open: false,
            stash: BTreeMap::new(),
        });
        self.active_modal = Some(ModalKind::NewProject);
        self.wiz.name.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// `shownCode`: la clave tocada o la que propone el nombre.
    pub fn wizard_shown_code(&self, cx: &gpui::App) -> String {
        let touched = self.project_wizard.as_ref().is_some_and(|w| w.code_touched);
        if touched {
            return self.wiz.code.read(cx).value().to_string();
        }
        let name = self.wiz.name.read(cx).value().to_string();
        if name.trim().is_empty() { String::new() } else { code_from(&name, &self.work_all().taken_codes("")) }
    }

    fn wizard_check_step(&self, step: usize, cx: &gpui::App) -> Option<String> {
        let wz = self.project_wizard.as_ref()?;
        let name = self.wiz.name.read(cx).value().to_string();
        let code = self.wizard_shown_code(cx);
        let start = self.form_values.get("start").cloned().unwrap_or_default();
        let due = self.form_values.get("due").cloned().unwrap_or_default();
        let draft = WizardDraft { name: &name, code: &code, customer_id: &wz.customer_id, start: &start, due: &due };
        wizard_check(step, &draft, &self.work_all().taken_codes("")).or_else(|| {
            (step == 1 && wz.space_id.is_empty() && !self.spaces.is_empty()).then(|| "Elige en qué espacio va.".to_string())
        })
    }

    /// `go(to)`: hacia delante cada paso tiene que estar bien; hacia atrás, siempre se puede.
    pub fn wizard_go(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.project_wizard.as_ref().map(|w| w.step) else {
            return;
        };
        self.form_open_select = None;
        self.form_open_date = None;
        for i in from..to {
            if let Some(msg) = self.wizard_check_step(i, cx) {
                if let Some(w) = self.project_wizard.as_mut() {
                    w.step = i;
                    w.error = Some(msg);
                }
                cx.notify();
                return;
            }
        }
        if let Some(w) = self.project_wizard.as_mut() {
            w.error = None;
            w.step = to;
        }
        // El paso nuevo se monta: el nombre lleva `autoFocus`; en los demás el foco se pierde.
        if to == 0 {
            self.wiz.name.update(cx, |s, cx| s.focus(window, cx));
        } else if from != to {
            window.blur(cx);
        }
        cx.notify();
    }

    /// Intro en un campo (el `<form onSubmit>`): siguiente paso o crear.
    pub fn wizard_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.project_wizard.as_ref().filter(|w| !w.customer_open).map(|w| w.step) else {
            return;
        };
        if self.active_modal != Some(ModalKind::NewProject) {
            return;
        }
        if step + 1 == STEPS.len() { self.wizard_create(window, cx) } else { self.wizard_go(step + 1, window, cx) }
    }

    /// «Cliente nuevo»: `CustomerForm` encima; al guardarlo queda elegido.
    pub fn wizard_new_customer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stash = self.form_values.clone();
        if let Some(w) = self.project_wizard.as_mut() {
            w.stash = stash;
            w.customer_open = true;
        }
        self.open_modal(ModalKind::NewCustomer, window, cx);
    }

    /// `create`: comprueba los cuatro primeros pasos, guarda el proyecto con las etapas de la
    /// plantilla y, si se pidió, sus primeras tareas; después abre su ficha.
    pub fn wizard_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for i in 0..4 {
            if let Some(msg) = self.wizard_check_step(i, cx) {
                let from = self.project_wizard.as_ref().map_or(0, |w| w.step);
                if let Some(w) = self.project_wizard.as_mut() {
                    w.step = i;
                    w.error = Some(msg);
                }
                if i == 0 && from != 0 {
                    self.wiz.name.update(cx, |s, cx| s.focus(window, cx));
                }
                cx.notify();
                return;
            }
        }
        let Some(wz) = self.project_wizard.clone() else {
            return;
        };
        let tpl = template(wz.tpl);
        let name = self.wiz.name.read(cx).value().trim().to_string();
        let code = clean_code(&self.wizard_shown_code(cx));
        let description = self.wiz.desc.read(cx).value().trim().to_string();
        let budget = forms::parse_amount_es(self.wiz.budget.read(cx).value().trim()).unwrap_or(0.0).max(0.0);
        let rate = forms::parse_amount_es(self.wiz.rate.read(cx).value().trim()).unwrap_or(0.0).max(0.0);
        let value = |k: &str| self.form_values.get(k).cloned().unwrap_or_default();
        let customer = self.snapshot.customers.iter().find(|c| c.id == wz.customer_id);
        let mut pr = work::new_project(customer, &self.biz);
        pr.name = name;
        pr.code = code.clone();
        pr.customer_id = wz.customer_id.clone();
        schwarck_core::spaces::Spaced::set_space_id(&mut pr, &wz.space_id);
        pr.currency = value("currency");
        pr.budget = if wz.mode == "hours" { 0.0 } else { budget };
        pr.rate = rate;
        pr.start_date = value("start");
        pr.due_date = value("due");
        pr.description = description;
        pr.status = if wz.start_now { "active".into() } else { "pending".into() };
        pr.stages = tpl.stages.iter().map(|s| ProjectStage { id: schwarck_core::editor::uid(), name: (*s).into(), ..Default::default() }).collect();
        let Ok(saved) = self.db.save_project(pr) else {
            self.push_toast("No se pudo crear el proyecto", Tone::Danger, cx);
            return;
        };
        // Creado en otro espacio que el que se ve: se pasa a verlo para no perderlo de vista.
        if !wz.space_id.is_empty() && !self.space_filter.allows_in(&self.spaces, &wz.space_id) {
            self.space_filter = schwarck_core::spaces::SpaceFilter::One(wz.space_id.clone());
            let _ = self.db.save_space_filter(&self.space_filter);
        }
        let made = if wz.make_tasks { tpl.tasks.len() } else { 0 };
        if made > 0 {
            // Cada `newTask` ve el proyecto nuevo y las tareas ya creadas (`put` va a `state`).
            let mut projects = self.snapshot.projects.clone();
            projects.push(saved.clone());
            let mut tasks = self.snapshot.tasks.clone();
            for (i, title) in tpl.tasks.iter().enumerate() {
                let mut t = {
                    let w = Work::new(&projects, &tasks, &self.snapshot.time_entries, &self.snapshot.docs, &self.snapshot.customers, &self.biz);
                    w.new_task(&saved.id, "todo", "")
                };
                t.title = (*title).into();
                t.order = ((i + 1) * 10) as f64;
                if let Ok(t) = self.db.save_task(t) {
                    tasks.push(t);
                }
            }
        }
        self.project_wizard = None;
        self.active_modal = None;
        let msg = if made > 0 { format!("Proyecto {code} creado con {made} tareas") } else { format!("Proyecto {code} creado") };
        self.reload(msg, Tone::Success, cx);
        self.open_project(&saved.id, cx);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn late_delivery_only_for_open_projects_past_their_date() {
        let today = "2026-12-11";
        assert!(late_delivery("", "active", 2, today).is_none());
        assert!(late_delivery("2026-12-11", "active", 2, today).is_none(), "vence hoy: aún no");
        assert!(late_delivery("2026-12-01", "completed", 0, today).is_none());
        assert!(late_delivery("2026-12-01", "paused", 3, today).is_none());
        let (t, d) = late_delivery("2026-12-10", "active", 1, today).unwrap_or_default();
        assert_eq!(t, "La entrega era ayer");
        assert!(d.starts_with("Queda 1 tarea abierta"));
        let (t, d) = late_delivery("2026-12-08", "active", 0, today).unwrap_or_default();
        assert_eq!(t, "La entrega era hace 3 días");
        assert!(d.contains("márcalo como completado"));
    }

    #[test]
    fn late_days_counts_only_open_projects() {
        assert_eq!(late_days("2026-12-08", "active", "2026-12-11"), Some(3));
        assert_eq!(late_days("2026-12-08", "pending", "2026-12-11"), Some(3));
        assert_eq!(late_days("2026-12-08", "completed", "2026-12-11"), None);
        assert_eq!(late_days("2026-12-12", "active", "2026-12-11"), None);
    }

    use super::*;
    use schwarck_core::models::{Customer, DocPaymentRecord};

    fn project(id: &str, status: &str, due: &str) -> Project {
        Project { id: id.into(), name: id.into(), status: status.into(), due_date: due.into(), ..Default::default() }
    }

    #[test]
    fn tabs_filter_and_sort_like_proyectos_jsx() {
        let all = vec![
            project("a", "pending", "2026-12-20"),
            project("b", "active", ""),
            project("c", "completed", "2026-12-01"),
            project("d", "active", "2026-12-15"),
            project("e", "paused", "2026-12-10"),
            project("f", "pending", ""),
        ];
        let ids = |f: &str| shown_projects(&all, f).into_iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
        // En curso primero (por entrega; sin fecha al final) y después el resto por entrega.
        assert_eq!(ids("open"), vec!["d", "b", "e", "a", "f"]);
        assert_eq!(ids("all"), vec!["d", "b", "c", "e", "a", "f"]);
        assert_eq!(ids("completed"), vec!["c"]);
        assert_eq!(ids("pending"), vec!["a", "f"]);
        assert!(filter_match("paused", "open") && !filter_match("completed", "open"));
    }

    #[test]
    fn templates_match_nuevo_proyecto_jsx() {
        assert_eq!(PROJECT_TEMPLATES.len(), 6);
        assert_eq!(template("web").tasks.len(), 7);
        assert_eq!(template("app").stages, ["Descubrimiento", "Prototipo", "Desarrollo", "Pruebas", "Publicación"]);
        assert_eq!(template("care").icon, IconName::Wrench);
        assert_eq!(template("blank").stages, DEFAULT_STAGES);
        assert!(template("blank").tasks.is_empty());
        assert_eq!(template("nada").id, "web");
        assert_eq!(SPANS.map(|s| s.1), [14, 30, 60, 90]);
    }

    #[test]
    fn wizard_checks_each_step() {
        let taken: BTreeSet<String> = ["WEB".to_string()].into_iter().collect();
        let d = |name: &'static str, code: &'static str, cust: &'static str, start: &'static str, due: &'static str| WizardDraft {
            name,
            code,
            customer_id: cust,
            start,
            due,
        };
        assert_eq!(wizard_check(0, &d("  ", "", "", "", ""), &taken).as_deref(), Some("Ponle un nombre al proyecto."));
        assert_eq!(
            wizard_check(0, &d("Web", "1AB", "", "", ""), &taken).as_deref(),
            Some("La clave tiene que empezar por una letra (hasta 6 letras o números).")
        );
        assert_eq!(wizard_check(0, &d("Web", "web", "", "", ""), &taken).as_deref(), Some("La clave WEB ya la usa otro proyecto."));
        assert_eq!(wizard_check(0, &d("Web", "WEB2", "", "", ""), &taken), None);
        assert_eq!(wizard_check(1, &d("", "", "", "", ""), &taken).as_deref(), Some("Elige de qué cliente es (o crea uno nuevo)."));
        assert_eq!(
            wizard_check(3, &d("", "", "", "2026-12-07", "2026-12-01"), &taken).as_deref(),
            Some("La entrega no puede ser antes del comienzo.")
        );
        assert_eq!(wizard_check(3, &d("", "", "", "", "2026-12-01"), &taken), None);
        assert!(valid_code("A") && valid_code("AB12CD") && !valid_code("AB12CDE") && !valid_code("") && !valid_code("9A"));
    }

    #[test]
    fn charge_and_codes_follow_the_web() {
        assert_eq!(charge_text("hours", 900.0, 25.0, "USD"), "Por horas a $25,00");
        assert_eq!(charge_text("fixed", 900.0, 25.0, "USD"), "$900,00");
        assert_eq!(charge_text("both", 900.0, 25.0, "EUR"), "€900,00 + horas a €25,00");
        let old: Vec<String> = ["A", "B"].map(String::from).to_vec();
        assert_eq!(next_old_codes(&old, "WEB", "B"), vec!["A", "WEB"]);
        assert_eq!(next_old_codes(&old, "A", "Z"), vec!["A", "B"]);
        let many: Vec<String> = (0..12).map(|i| format!("C{i}")).collect();
        let kept = next_old_codes(&many, "WEB", "X");
        assert_eq!(kept.len(), 10);
        assert_eq!(kept.last().map(String::as_str), Some("WEB"));
    }

    #[test]
    fn activity_is_latest_first_and_capped() {
        let mut pr = project("p1", "active", "");
        pr.stages = vec![
            ProjectStage { id: "s1".into(), name: "Diseño".into(), done: true, done_at: "2026-12-02T10:00:00.000Z".into(), ..Default::default() },
            ProjectStage { id: "s2".into(), name: "Código".into(), ..Default::default() },
        ];
        let task = Task { id: "t1".into(), num: 3, project_id: "p1".into(), status: "done".into(), done_at: "2026-12-05T09:00:00.000Z".into(), ..Default::default() };
        let mut doc = DocRecord { id: "d1".into(), doc_type: "invoice".into(), number: "F-1".into(), status: "sent".into(), issue_date: "2026-12-03".into(), currency: "USD".into(), ..Default::default() };
        doc.payments = vec![DocPaymentRecord { id: "y1".into(), amount: 50.0, date: "2026-12-06".into(), ..Default::default() }, DocPaymentRecord { id: "y2".into(), amount: 5.0, ..Default::default() }];
        let projects = vec![Project { code: "WEB".into(), ..pr.clone() }];
        let tasks = vec![task.clone()];
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, &tasks, &[], &[], &customers, &Default::default());
        let list = project_activity(&pr, &[&task], &[&doc], &w);
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].kind, ActivityKind::Payment("Cobrado $50,00".into()));
        assert_eq!(list[1].kind, ActivityKind::Task { id: "t1".into(), label: "WEB-3 · Sin título".into() });
        assert_eq!(list[2].kind, ActivityKind::Doc { id: "d1".into(), label: "Factura F-1".into() });
        assert_eq!(list[3].kind, ActivityKind::Stage("Etapa «Diseño» hecha".into()));
        let mut logged = pr.clone();
        logged.log = vec![serde_json::json!({ "at": "2026-12-07T08:00:00.000Z", "kind": "status", "text": "Pasó a «En pausa»" })];
        let list = project_activity(&logged, &[&task], &[&doc], &w);
        assert_eq!(list[0].kind, ActivityKind::Note { kind: "status".into(), text: "Pasó a «En pausa»".into() });
        assert_eq!(when_text("2026-12-07"), "7 dic");
        assert_eq!(when_text("nada"), "");
    }

    #[test]
    fn bill_summary_matches_bill_hours() {
        let e1 = TimeEntry { id: "e1".into(), minutes: 90.0, ..Default::default() };
        let e2 = TimeEntry { id: "e2".into(), minutes: 30.0, ..Default::default() };
        let t = Task { id: "t".into(), ..Default::default() };
        let (text, nothing) = bill_summary(&[&e1, &e2], &[&t]);
        assert!(!nothing);
        assert_eq!(text, format!("2 registros ({}) y 1 tareas a precio cerrado.", duration_text(120.0)));
        assert_eq!(bill_summary(&[], &[]), ("No hay nada pendiente de facturar en ese tramo.".to_string(), true));
    }
}
