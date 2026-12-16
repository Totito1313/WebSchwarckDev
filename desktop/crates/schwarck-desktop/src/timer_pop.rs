//! Pop-up del temporizador en la barra superior (`IslandPopover::Timer`).
//! Reloj grande en vivo, Play/Pausa/Detener, creación rápida de tarea con selector de proyecto,
//! métricas de Hoy / Esta semana / Este mes y pestañas `Hoy | Mis tareas | Todas`.

use crate::{SchwarckApp, shared};
use chrono::{Datelike, Local, NaiveDate};
use gpui::{AnyElement, AppContext, Context, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, SharedString, StatefulInteractiveElement, Styled, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use schwarck_core::models::{Task, TimeEntry, gen_crm_id, today_iso};
use schwarck_ui::*;

pub struct TimerPopState {
    /// Pestaña activa: `"today" | "mine" | "all"`.
    pub tab: &'static str,
    pub create_open: bool,
    pub project_menu_open: bool,
    pub task_name: Entity<InputState>,
    pub project_id: Option<String>,
}

impl TimerPopState {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let task_name = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre de la tarea (opcional)"));
        cx.subscribe_in(&task_name, window, |this: &mut SchwarckApp, _st, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.timer_pop_toggle_run(cx);
            } else {
                cx.notify();
            }
        })
        .detach();
        Self {
            tab: "mine",
            create_open: false,
            project_menu_open: false,
            task_name,
            project_id: None,
        }
    }
}

/// Formatea segundos en formato compacto (`0m`, `45m`, `2h 15m`).
fn fmt_compact_secs(secs: i64) -> String {
    let mins = (secs.max(0) + 29) / 60;
    if mins <= 0 {
        return "0m".into();
    }
    let h = mins / 60;
    let m = mins % 60;
    if h == 0 {
        format!("{m}m")
    } else if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m}m")
    }
}

/// Calcula los segundos totales (Hoy, Esta semana, Este mes) sumando los registros guardados
/// más el tiempo en curso del cronómetro activo.
fn timer_period_totals(entries: &[TimeEntry], running_secs: i64) -> (i64, i64, i64) {
    let now = Local::now().date_naive();
    let iso_week = now.iso_week();
    let (year, month) = (now.year(), now.month());
    let mut day = 0_i64;
    let mut week = 0_i64;
    let mut mo = 0_i64;
    for e in entries {
        if e.running {
            continue;
        }
        let secs = (e.minutes.max(0.0) * 60.0).round() as i64;
        if secs <= 0 {
            continue;
        }
        let Ok(d) = NaiveDate::parse_from_str(e.date.get(..10).unwrap_or(&e.date), "%Y-%m-%d") else {
            continue;
        };
        if d == now {
            day += secs;
        }
        if d.iso_week() == iso_week {
            week += secs;
        }
        if d.year() == year && d.month() == month {
            mo += secs;
        }
    }
    (day + running_secs, week + running_secs, mo + running_secs)
}

impl SchwarckApp {
    /// Arranca el cronómetro con la tarea/proyecto elegidos en el pop-up (creando la tarea si se
    /// escribió un título nuevo), o lo detiene y guarda si ya está corriendo.
    pub fn timer_pop_toggle_run(&mut self, cx: &mut Context<Self>) {
        self.timer_pop.project_menu_open = false;
        if self.timer_is_running() {
            self.stop_and_save_timer(cx);
            return;
        }
        if self.timer_is_active() {
            self.timer_resume(cx);
            return;
        }
        let typed = self.timer_pop.task_name.read(cx).value().trim().to_string();
        let proj_id = self
            .timer_pop
            .project_id
            .clone()
            .or_else(|| self.timer_project_id.clone())
            .unwrap_or_default();
        let mut task_id = self.timer_task_id.clone().unwrap_or_default();

        if !typed.is_empty() {
            // Reutiliza si ya existe una tarea abierta con el mismo título; si no, la crea al momento.
            if let Some(existing) = self
                .snapshot
                .tasks
                .iter()
                .find(|t| t.status != "done" && t.title.eq_ignore_ascii_case(&typed))
            {
                task_id = existing.id.clone();
            } else {
                let t = Task {
                    id: gen_crm_id("tsk"),
                    title: typed.clone(),
                    project_id: proj_id.clone(),
                    status: "doing".into(),
                    priority: "medium".into(),
                    due_date: today_iso(),
                    ..Default::default()
                };
                if let Ok(saved) = self.db.save_task(t) {
                    task_id = saved.id;
                }
            }
        }
        self.timer_start(&proj_id, &task_id, if task_id.is_empty() { &typed } else { "" }, cx);
        let lbl = self.timer_target_label();
        self.push_toast(format!("Cronómetro en marcha · {lbl}"), Tone::Accent, cx);
    }

    /// Crea la tarea escrita en el pop-up sin arrancar todavía, o abre el campo si estaba oculto.
    pub fn timer_pop_create_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.timer_pop.task_name.read(cx).value().trim().to_string();
        if typed.is_empty() {
            self.timer_pop.create_open = !self.timer_pop.create_open;
            if self.timer_pop.create_open {
                self.timer_pop.task_name.update(cx, |s, cx| s.focus(window, cx));
            }
            cx.notify();
            return;
        }
        let proj_id = self.timer_pop.project_id.clone().unwrap_or_default();
        let t = Task {
            id: gen_crm_id("tsk"),
            title: typed.clone(),
            project_id: proj_id,
            status: "todo".into(),
            priority: "medium".into(),
            due_date: today_iso(),
            ..Default::default()
        };
        if let Ok(saved) = self.db.save_task(t) {
            self.timer_task_id = Some(saved.id);
            self.timer_pop.task_name.update(cx, |s, cx| s.set_value("", window, cx));
            self.refresh_data();
            self.push_toast(format!("Tarea «{typed}» lista para medir"), Tone::Success, cx);
        }
        cx.notify();
    }

    /// Pinta el contenido completo del pop-up del temporizador de la barra superior.
    pub fn render_timer_popover(&self, anim_id: ElementId, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let active = self.timer_is_active();
        let running = self.timer_is_running();
        let elapsed = if active { self.timer_elapsed_secs() as i64 } else { 0_i64 };
        let clock = if active { self.timer_clock_text() } else { "00:00:00".to_string() };
        let active_target = active.then(|| SharedString::from(self.timer_target_label()));

        // Botón circular Play/Stop + botón Pausa si está activo.
        let mut play_items: Vec<AnyElement> = vec![
            timer_play_circle("tm-pop-play", running, active && !running, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| this.timer_pop_toggle_run(cx)))
                .into_any_element(),
        ];
        if active {
            play_items.push(
                icon_button(
                    "tm-pop-pause",
                    if running { IconName::Pause } else { IconName::Square },
                    BtnVariant::Secondary,
                    BtnSize::Md,
                    p,
                )
                .tip(if running { "Pausar sin guardar" } else { "Detener y guardar" }, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if running {
                        this.timer_pause(cx);
                    } else {
                        this.stop_and_save_timer(cx);
                    }
                }))
                .into_any_element(),
            );
        }
        let play_controls = inline_row(Space::M, play_items).into_any_element();

        let create_trigger = timer_action_trigger("tm-pop-create", IconName::Plus, "Crear nueva tarea", self.timer_pop.create_open, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, w, cx| this.timer_pop_create_task(w, cx)))
            .into_any_element();

        // Caja compuesta: nombre de tarea + proyecto opcional.
        let chosen_proj_id = self.timer_pop.project_id.as_deref().or(self.timer_project_id.as_deref()).unwrap_or("");
        let proj_label = self
            .snapshot
            .projects
            .iter()
            .find(|pr| pr.id == chosen_proj_id)
            .map(|pr| pr.name.clone())
            .unwrap_or_else(|| "Sin proyecto (opcional)".into());
        let proj_is_placeholder = chosen_proj_id.is_empty();

        let task_input = Input::new(&self.timer_pop.task_name)
            .appearance(false)
            .w_full()
            .into_any_element();
        let proj_trigger = select_trigger_row("tm-pop-proj-btn", IconName::Folder, proj_label, proj_is_placeholder, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.timer_pop.project_menu_open = !this.timer_pop.project_menu_open;
                cx.notify();
            }))
            .into_any_element();
        let compound_box = timer_compound_box(task_input, proj_trigger, p).into_any_element();

        let project_dropdown = self.timer_pop.project_menu_open.then(|| {
            let mut items: Vec<AnyElement> = vec![
                dropdown_item("tm-pr-none", Some(if proj_is_placeholder { IconName::Check } else { IconName::Folder }), "Sin proyecto", None, None, false, p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.timer_pop.project_id = None;
                        this.timer_project_id = None;
                        this.timer_pop.project_menu_open = false;
                        cx.notify();
                    }))
                    .into_any_element(),
            ];
            for (i, pr) in self.snapshot.projects.iter().filter(|pr| pr.status != "done" && pr.status != "archived").take(10).enumerate() {
                let pid = pr.id.clone();
                let sel = pid == chosen_proj_id;
                items.push(
                    dropdown_item(
                        ElementId::Name(format!("tm-pr-{i}").into()),
                        Some(if sel { IconName::Check } else { IconName::Folder }),
                        pr.name.clone(),
                        (!pr.code.is_empty()).then(|| SharedString::from(pr.code.clone())),
                        None,
                        false,
                        p,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.timer_pop.project_id = Some(pid.clone());
                        this.timer_project_id = Some(pid.clone());
                        this.timer_pop.project_menu_open = false;
                        cx.notify();
                    }))
                    .into_any_element(),
                );
            }
            popover_surface(
                ElementId::Name(format!("tm-proj-pop-{}", self.popover_seq).into()),
                304.0,
                panel_stack(items).into_any_element(),
                p,
            )
            .into_any_element()
        });

        // Totales de Hoy / Esta semana / Este mes.
        let (day_s, week_s, month_s) = timer_period_totals(&self.snapshot.time_entries, elapsed);

        // Pestañas Hoy | Mis tareas | Todas.
        let tab = self.timer_pop.tab;
        let tabs = Segmented::new(
            &self.tabs_reg,
            "tm-pop-tabs",
            vec![
                SegmentedItem::new("today", "Hoy"),
                SegmentedItem::new("mine", "Mis tareas"),
                SegmentedItem::new("all", "Todas"),
            ],
            tab,
            p,
        )
        .full_width(true)
        .on_pick(shared::cb1(cx, |this, k, _w, cx| {
            this.timer_pop.tab = k;
            cx.notify();
        }))
        .into_any_element();

        let today = today_iso();
        let active_tid = self.running_entry().map(|e| e.task_id.clone()).unwrap_or_default();
        let mut tasks: Vec<&Task> = self
            .snapshot
            .tasks
            .iter()
            .filter(|t| match tab {
                "today" => {
                    t.status == "doing"
                        || t.due_date.starts_with(today.as_str())
                        || (!active_tid.is_empty() && t.id == active_tid)
                }
                "mine" => t.status != "done",
                _ => true,
            })
            .collect();
        tasks.sort_by_key(|t| (t.id != active_tid, t.status == "done", t.status != "doing"));

        let task_rows: Vec<AnyElement> = tasks
            .into_iter()
            .take(12)
            .enumerate()
            .map(|(i, t)| {
                let tid = t.id.clone();
                let pid = (!t.project_id.is_empty()).then(|| t.project_id.clone());
                let proj = self.snapshot.projects.iter().find(|pr| pr.id == t.project_id).map(|pr| SharedString::from(pr.name.clone()));
                let mins: f64 = self
                    .snapshot
                    .time_entries
                    .iter()
                    .filter(|e| !e.running && e.task_id == t.id)
                    .map(|e| e.minutes)
                    .sum();
                let is_this_running = running && t.id == active_tid;
                let secs = (mins * 60.0).round() as i64 + if is_this_running { elapsed } else { 0 };
                let display_title = if t.title.trim().is_empty() {
                    let key = self.work().task_key(t);
                    if key.is_empty() { "Sin título".to_string() } else { format!("{key} · Sin título") }
                } else {
                    t.title.trim().to_string()
                };
                timer_task_row(
                    ElementId::Name(format!("tm-pop-t-{i}").into()),
                    display_title,
                    proj,
                    fmt_compact_secs(secs),
                    is_this_running,
                    p,
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if is_this_running {
                        this.timer_pause(cx);
                    } else {
                        this.start_timer_for(Some(tid.clone()), pid.clone(), cx);
                    }
                }))
                .into_any_element()
            })
            .collect();

        let empty_label = match tab {
            "today" => "Sin tareas activas para hoy.",
            "mine" => "No tienes tareas pendientes.",
            _ => "Aún no hay tareas creadas.",
        };

        let body = timer_popover_body(
            clock,
            active_target,
            play_controls,
            create_trigger,
            compound_box,
            project_dropdown,
            fmt_compact_secs(day_s),
            fmt_compact_secs(week_s),
            fmt_compact_secs(month_s),
            tabs,
            task_rows,
            empty_label,
            p,
        );
        popover_surface(anim_id, 348.0, body.into_any_element(), p).into_any_element()
    }
}
