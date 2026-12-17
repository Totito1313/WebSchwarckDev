//! Ventanas flotantes de Tareas:
//! - Asistente de creación por pasos (`TaskWizardState`, `ModalKind::NewTask`):
//!   1. Básico y requisitos · 2. Estado, tipo y fechas · 3. Checklist · 4. Valor y tarifas · 5. Aviso al cliente.
//! - Ficha flotante de detalle (`render_task_detail_modal`): envuelve `task_page::render_task_page`.
//! - Resumen diario con presets para WhatsApp, Correo y Portal (`TaskSummaryState`, `ModalKind::TaskSummary`).
//! - Envío de avisos de avance al portal / APK del cliente y creación automática de tareas recurrentes.

use crate::portal_view::{block, conn_of};
use crate::{ModalKind, SchwarckApp, shared};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, ClipboardItem, Context, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, SharedString, Stateful, StatefulInteractiveElement, Window};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use schwarck_core::editor::uid;
use schwarck_core::models::{TaskCheck, now_iso, today_iso};
use schwarck_core::portal_io as pio;
use schwarck_core::work::{
    self, NOTIFY_MODES, PRIORITY, RECURRENCE, SUMMARY_PRESETS, TASK_STATUS, build_daily_summary,
    currency_equivalents, next_morning_ve_iso, next_recurrence_date, notify_mode_label,
    priority_label, recurrence_label, task_status_label, urlencode,
};
use schwarck_ui::*;

const WIZARD_STEPS: [(&str, IconName); 5] = [
    ("Básico", IconName::PencilToSquare),
    ("Tipo y fechas", IconName::Calendar),
    ("Checklist", IconName::ListCheck),
    ("Valor y tarifa", IconName::CircleDollar),
    ("Aviso cliente", IconName::Bell),
];

pub struct TaskWizardState {
    pub step: usize,
    pub seq: u64,
    pub title: Entity<InputState>,
    pub desc: Entity<TextareaState>,
    pub due: Entity<InputState>,
    pub start: Entity<InputState>,
    pub check_in: Entity<InputState>,
    pub checks: Vec<String>,
    pub project_id: String,
    pub status: String,
    pub priority: String,
    pub recurrence: String,
    /// `"none"` | `"fixed"` | `"hourly"`.
    pub billing_mode: &'static str,
    pub amount: Entity<InputState>,
    pub currency: &'static str,
    pub notify_mode: &'static str,
    pub error: String,
}

impl TaskWizardState {
    pub fn new(project_id: String, status: String, seq: u64, window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Diseñar pantalla de checkout"));
        let desc = cx.new(|cx| TextareaState::new(window, cx).rows(4).placeholder("Requisitos, objetivo, criterios de entrega o [[enlaces]]…"));
        let start = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD (opcional)"));
        let due = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD (opcional)"));
        let check_in = cx.new(|cx| InputState::new(window, cx).placeholder("Añadir punto de checklist o subtarea…"));
        let amount = cx.new(|cx| InputState::new(window, cx).placeholder("0,00"));
        start.update(cx, |s, cx| s.set_value(today_iso(), window, cx));
        cx.subscribe_in(&check_in, window, |this, _st, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.task_wizard_add_check(w, cx);
            } else {
                cx.notify();
            }
        })
        .detach();
        for inp in [&title, &start, &due, &amount] {
            cx.subscribe_in(inp, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        }
        cx.subscribe_in(&desc, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        title.update(cx, |s, cx| s.focus(window, cx));
        Self {
            step: 0,
            seq,
            title,
            desc,
            due,
            start,
            check_in,
            checks: Vec::new(),
            project_id,
            status: if status.is_empty() { "todo".into() } else { status },
            priority: "medium".into(),
            recurrence: String::new(),
            billing_mode: "hourly",
            amount,
            currency: "USD",
            notify_mode: "manual",
            error: String::new(),
        }
    }
}

pub struct TaskSummaryState {
    pub preset: &'static str,
    pub project_id: Option<String>,
    pub seq: u64,
    pub sending: bool,
}

fn parse_num(raw: &str) -> f64 {
    let cleaned = raw.trim().replace(' ', "").replace(',', ".");
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0)
}

impl SchwarckApp {
    /// Abre el asistente flotante de creación de tarea (en vez de saltar a una pantalla vacía).
    pub fn open_task_wizard(&mut self, project_id: Option<String>, status: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        let pid = project_id.unwrap_or_else(|| {
            if self.tasks_project == "all" || self.tasks_project == "_none" {
                String::new()
            } else {
                self.tasks_project.clone()
            }
        });
        self.modal_seq += 1;
        self.task_wizard = Some(TaskWizardState::new(pid, status.to_string(), self.modal_seq, window, cx));
        self.active_modal = Some(ModalKind::NewTask);
        cx.notify();
    }

    pub fn task_wizard_add_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wz) = self.task_wizard.as_mut() else { return };
        let text = wz.check_in.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        wz.checks.push(text.chars().take(240).collect());
        wz.check_in.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    pub fn submit_task_wizard(&mut self, start_timer: bool, cx: &mut Context<Self>) {
        let Some(wz) = self.task_wizard.as_ref() else { return };
        let title = wz.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            if let Some(w) = self.task_wizard.as_mut() {
                w.step = 0;
                w.error = "Escribe un título para la tarea.".into();
            }
            cx.notify();
            return;
        }
        let desc = wz.desc.read(cx).value().trim().to_string();
        let start = wz.start.read(cx).value().trim().to_string();
        let due = wz.due.read(cx).value().trim().to_string();
        let amt = parse_num(wz.amount.read(cx).value().as_str());
        let project_id = wz.project_id.clone();
        let status = wz.status.clone();
        let priority = wz.priority.clone();
        let recurrence = wz.recurrence.clone();
        let billing_mode = wz.billing_mode;
        let currency = wz.currency;
        let notify_mode = wz.notify_mode;
        let checks = wz.checks.clone();

        let mut task = self.work().new_task(&project_id, &status, &title);
        task.description = desc;
        task.priority = priority;
        if start.len() == 10 {
            task.start_date = start;
        }
        if due.len() == 10 {
            task.due_date = due;
        }
        task.recurrence = recurrence;
        task.currency = currency.to_string();
        task.notify_mode = if notify_mode == "manual" { String::new() } else { notify_mode.to_string() };
        match billing_mode {
            "fixed" if amt > 0.0 => task.value = amt,
            "hourly" if amt > 0.0 => task.rate = Some(amt),
            _ => {}
        }
        task.checklist = checks
            .into_iter()
            .map(|text| TaskCheck { id: uid(), text, done: false, extra: Default::default() })
            .collect();
        if project_id.is_empty() {
            self.stamp_space(&mut task);
        }
        match self.db.save_task(task) {
            Ok(saved) => {
                let tid = saved.id.clone();
                let pid = (!saved.project_id.is_empty()).then(|| saved.project_id.clone());
                self.task_wizard = None;
                self.close_modal(cx);
                self.refresh_data();
                let key = self.work().task_key(&saved);
                let lbl = if key.is_empty() { title } else { format!("{key} · {title}") };
                if start_timer {
                    self.start_timer_for(Some(tid), pid, cx);
                    self.push_toast(format!("Tarea creada y cronómetro en marcha · {lbl}"), Tone::Accent, cx);
                } else {
                    self.push_toast(format!("Tarea creada: {lbl}"), Tone::Success, cx);
                }
            }
            Err(e) => {
                if let Some(w) = self.task_wizard.as_mut() {
                    w.error = format!("No se pudo guardar: {e}");
                }
                cx.notify();
            }
        }
    }

    /// Abre el modal de resúmenes diarios/semanales para WhatsApp, Correo o Portal.
    pub fn open_task_summary(&mut self, preset: &'static str, project_id: Option<String>, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        self.modal_seq += 1;
        let pid = project_id.or_else(|| {
            if self.tasks_project == "all" || self.tasks_project == "_none" {
                None
            } else {
                Some(self.tasks_project.clone())
            }
        });
        self.task_summary = Some(TaskSummaryState { preset, project_id: pid, seq: self.modal_seq, sending: false });
        self.active_modal = Some(ModalKind::TaskSummary);
        cx.notify();
    }

    /// Envía un aviso de avance de `task_id` al portal / APK del cliente (`portal_posts`).
    pub fn notify_task_portal(&mut self, task_id: &str, scheduled_daily: bool, cx: &mut Context<Self>) {
        let w = self.work();
        let Some(t) = w.task(task_id) else {
            return self.push_toast("Esa tarea ya no existe.", Tone::Warning, cx);
        };
        let Some(pr) = w.project(&t.project_id) else {
            return self.push_toast("Asigna la tarea a un proyecto con cliente para avisar al portal.", Tone::Warning, cx);
        };
        if pr.customer_id.is_empty() {
            return self.push_toast("Este proyecto no tiene cliente asociado.", Tone::Warning, cx);
        }
        let customer_id = pr.customer_id.clone();
        let key = w.task_key(t);
        let t_title = if t.title.trim().is_empty() { "Tarea actualizada" } else { t.title.trim() };
        let st_lbl = task_status_label(&t.status);
        let done_chk = t.checklist.iter().filter(|c| c.done).count();
        let total_chk = t.checklist.len();
        let title = if key.is_empty() {
            format!("{st_lbl}: {t_title}")
        } else {
            format!("[{key}] {st_lbl}: {t_title}")
        };
        let mut body = format!("Proyecto: {}\nEstado actual: {st_lbl}.", pr.name);
        if total_chk > 0 {
            body.push_str(&format!("\nChecklist: {done_chk}/{total_chk} completados."));
        }
        if !t.due_date.is_empty() {
            body.push_str(&format!("\nFecha estimada: {}.", schwarck_core::models::short_date_es(&t.due_date)));
        }
        let notify_at = scheduled_daily.then(next_morning_ve_iso);
        let source = format!("negocio:task:{}:{}", t.id, chrono::Utc::now().timestamp());
        let tid_save = t.id.clone();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::send_task_progress(&c, &customer_id, &title, &body, true, notify_at.as_deref(), &source))
            },
            move |this, r, cx| match r {
                Ok(portal_name) => {
                    this.save_task_with(&tid_save, cx, |t| t.last_notified_at = now_iso());
                    let msg = if scheduled_daily {
                        format!("Aviso programado (9:00 AM VE) en el portal de {portal_name}")
                    } else {
                        format!("Avance enviado al portal y APK de {portal_name}")
                    };
                    this.push_toast(msg, Tone::Success, cx);
                }
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }

    /// Reacciona al cambio de estado de una tarea:
    /// 1) Si tiene modo de aviso opt-in (`on_done` / `on_status` / `daily`), dispara/programa la notificación.
    /// 2) Si es recurrente y pasó a `done`, crea automáticamente la siguiente ocurrencia.
    pub fn on_task_status_changed(&mut self, task_id: &str, old_status: &str, new_status: &str, cx: &mut Context<Self>) {
        if old_status == new_status {
            return;
        }
        let Some(t) = self.snapshot.tasks.iter().find(|x| x.id == task_id).cloned() else { return };
        // Modo efectivo: el de la tarea o, si está vacío, el del proyecto (manual por defecto).
        let mode = if !t.notify_mode.is_empty() {
            t.notify_mode.clone()
        } else {
            self.snapshot.projects.iter().find(|pr| pr.id == t.project_id).map(|pr| pr.notify_mode.clone()).unwrap_or_default()
        };
        match mode.as_str() {
            "on_status" => self.notify_task_portal(task_id, false, cx),
            "on_done" if new_status == "done" => self.notify_task_portal(task_id, false, cx),
            "daily" if new_status == "done" => self.notify_task_portal(task_id, true, cx),
            _ => {}
        }
        if new_status == "done"
            && !t.recurrence.is_empty()
            && let Some(next_due) = next_recurrence_date(&t.due_date, &t.recurrence)
        {
            let mut next = self.work().new_task(&t.project_id, "todo", &t.title);
            next.description = t.description.clone();
            next.priority = t.priority.clone();
            next.due_date = next_due.clone();
            next.recurrence = t.recurrence.clone();
            next.value = t.value;
            next.rate = t.rate;
            next.currency = t.currency.clone();
            next.notify_mode = t.notify_mode.clone();
            next.checklist = t.checklist.iter().map(|c| TaskCheck { id: uid(), text: c.text.clone(), done: false, extra: Default::default() }).collect();
            if self.db.save_task(next).is_ok() {
                self.refresh_data();
                self.push_toast(
                    format!("Próxima tarea recurrente creada ({})", schwarck_core::models::short_date_es(&next_due)),
                    Tone::Accent,
                    cx,
                );
            }
        }
    }

    /// Publica el resumen diario actual en el portal del cliente del proyecto elegido.
    pub fn send_summary_to_portal(&mut self, cx: &mut Context<Self>) {
        let Some(sum) = self.task_summary.as_mut() else { return };
        if sum.sending {
            return;
        }
        let Some(pid) = sum.project_id.clone() else {
            return self.push_toast("Elige un proyecto para enviar este resumen a su portal.", Tone::Warning, cx);
        };
        let Some(pr) = self.snapshot.projects.iter().find(|p| p.id == pid) else { return };
        if pr.customer_id.is_empty() {
            return self.push_toast("Ese proyecto no tiene cliente asociado.", Tone::Warning, cx);
        }
        let preset = sum.preset;
        sum.sending = true;
        let customer_id = pr.customer_id.clone();
        let body = build_daily_summary(preset, &self.work(), &today_iso(), Some(&pid));
        let preset_lbl = SUMMARY_PRESETS.iter().find(|(k, _)| *k == preset).map_or("Resumen de avance", |(_, l)| *l);
        let title = format!("{preset_lbl} · {}", pr.name);
        let source = format!("negocio:summary:{pid}:{}", chrono::Utc::now().timestamp());
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::send_task_progress(&c, &customer_id, &title, &body, true, None, &source))
            },
            |this, r, cx| {
                if let Some(s) = this.task_summary.as_mut() {
                    s.sending = false;
                }
                match r {
                    Ok(name) => this.push_toast(format!("Resumen publicado en el portal de {name}"), Tone::Success, cx),
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }

    /// Renderiza el asistente flotante de creación de tarea (`ModalKind::NewTask`).
    pub fn render_task_wizard(&self, p: Palette, vh: f32, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let Some(wz) = self.task_wizard.as_ref() else {
            return floating_sheet_modal("task-wizard-empty", 0, 460.0, 260.0, None, "Nueva tarea", None, None, empty_state(IconName::ListCheck, "Nueva tarea", "", None, p).into_any_element(), None, shared::cb0(cx, |this, _w, cx| this.close_modal(cx)), p);
        };
        let step_bar = wizard_step_bar(
            &WIZARD_STEPS,
            wz.step,
            shared::cb1(cx, |this, i, _w, cx| {
                if let Some(w) = this.task_wizard.as_mut() {
                    w.step = i;
                    w.error.clear();
                }
                cx.notify();
            }),
            p,
        )
        .into_any_element();

        let step_content: AnyElement = match wz.step {
            0 => {
                // Paso 1: Básico y requisitos.
                let mut proj_opts = vec![
                    choice_tile("tw-pr-none", IconName::Folder, "Sin proyecto", Some("Tarea general del estudio".into()), wz.project_id.is_empty(), p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            if let Some(w) = this.task_wizard.as_mut() { w.project_id.clear(); }
                            cx.notify();
                        }))
                        .into_any_element(),
                ];
                for (i, pr) in self.snapshot.projects.iter().filter(|pr| pr.status != "completed").take(7).enumerate() {
                    let pid = pr.id.clone();
                    let sel = wz.project_id == pid;
                    let sub = self.snapshot.customers.iter().find(|c| c.id == pr.customer_id).map(|c| SharedString::from(c.name.clone()));
                    proj_opts.push(
                        choice_tile(ElementId::Name(format!("tw-pr-{i}").into()), IconName::Briefcase, pr.name.clone(), sub, sel, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                if let Some(w) = this.task_wizard.as_mut() { w.project_id = pid.clone(); }
                                cx.notify();
                            }))
                            .into_any_element(),
                    );
                }
                let mut rows = vec![
                    hero_text_field(Some("Título de la tarea".into()), true, None, (!wz.error.is_empty()).then(|| wz.error.clone().into()), shared::input_box(self, &wz.title, !wz.error.is_empty(), p), p).into_any_element(),
                    shared::labeled("Descripción y requisitos", Some("Qué hay que entregar, criterios y enlaces [[página]] o clave de tarea.".into()), shared::area_box(self, &wz.desc, p), p).into_any_element(),
                    shared::labeled("Proyecto", None, rich_grid(2, proj_opts), p).into_any_element(),
                ];
                if !wz.error.is_empty() {
                    rows.insert(0, hero_alert(Tone::Danger, wz.error.clone(), None, None, p).into_any_element());
                }
                wizard_step_body(0, wz.seq, rows)
            }
            1 => {
                // Paso 2: Estado, prioridad, fechas y recurrencia.
                let st_items: Vec<SegmentedItem> = TASK_STATUS.iter().take(4).map(|(k, l)| SegmentedItem::new(*k, *l)).collect();
                let st_seg = Segmented::new(&self.tabs_reg, "tw-st-seg", st_items, match wz.status.as_str() { "request" => "request", "doing" => "doing", "review" => "review", _ => "todo" }, p)
                    .full_width(true)
                    .on_pick(shared::cb1(cx, |this, k: &'static str, _w, cx| {
                        if let Some(w) = this.task_wizard.as_mut() { w.status = k.into(); }
                        cx.notify();
                    }));
                let pr_items: Vec<SegmentedItem> = PRIORITY.iter().map(|(k, l)| SegmentedItem::new(*k, *l)).collect();
                let pr_seg = Segmented::new(&self.tabs_reg, "tw-pr-seg", pr_items, match wz.priority.as_str() { "low" => "low", "high" => "high", _ => "medium" }, p)
                    .full_width(true)
                    .on_pick(shared::cb1(cx, |this, k: &'static str, _w, cx| {
                        if let Some(w) = this.task_wizard.as_mut() { w.priority = k.into(); }
                        cx.notify();
                    }));
                let rec_tiles: Vec<AnyElement> = RECURRENCE.iter().map(|(k, lbl, desc)| {
                    let sel = wz.recurrence == *k;
                    let key_s = (*k).to_string();
                    choice_tile(ElementId::Name(format!("tw-rec-{k}").into()), if k.is_empty() { IconName::Calendar } else { IconName::ArrowsRotateRight }, *lbl, Some((*desc).into()), sel, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(w) = this.task_wizard.as_mut() { w.recurrence = key_s.clone(); }
                            cx.notify();
                        }))
                        .into_any_element()
                }).collect();
                wizard_step_body(1, wz.seq, vec![
                    shared::labeled("Estado inicial", None, st_seg, p).into_any_element(),
                    shared::labeled("Prioridad", None, pr_seg, p).into_any_element(),
                    field_pair_row(
                        shared::labeled("Fecha de inicio", None, shared::input_box(self, &wz.start, false, p), p).into_any_element(),
                        shared::labeled("Fecha límite", None, shared::input_box(self, &wz.due, false, p), p).into_any_element(),
                    ).into_any_element(),
                    shared::labeled("Tipo y repetición", Some("Al completar una tarea recurrente, se crea automáticamente la siguiente.".into()), rich_grid(2, rec_tiles), p).into_any_element(),
                ])
            }
            2 => {
                // Paso 3: Subtareas / checklist.
                let add_row = input_action_row(
                    shared::input_box(self, &wz.check_in, false, p).into_any_element(),
                    hero_button_icon("tw-chk-add", IconName::Plus, "Añadir", BtnVariant::Secondary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.task_wizard_add_check(w, cx)))
                        .into_any_element(),
                ).into_any_element();
                let mut items = vec![
                    muted_text("Divide la tarea en pasos comprobables (opcional). Puedes añadir más luego.", p).into_any_element(),
                    add_row,
                ];
                for (i, text) in wz.checks.iter().enumerate() {
                    let rm = compact_icon_btn(ElementId::Name(format!("tw-chk-rm-{i}").into()), IconName::Xmark, true, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(w) = this.task_wizard.as_mut() && i < w.checks.len() {
                                w.checks.remove(i);
                            }
                            cx.notify();
                        }))
                        .into_any_element();
                    items.push(wizard_check_row(text.clone(), rm, p).into_any_element());
                }
                if wz.checks.is_empty() {
                    items.push(muted_text("Todavía sin puntos en el checklist.", p).into_any_element());
                }
                wizard_step_body(2, wz.seq, items)
            }
            3 => {
                // Paso 4: Valor, tarifa y conversión de moneda.
                let modes = [
                    ("none", IconName::CircleDashed, "Sin cobro", "Tarea interna o incluida en fee"),
                    ("fixed", IconName::CircleDollar, "Valor fijo", "Precio cerrado independiente de las horas"),
                    ("hourly", IconName::Clock, "Por hora", "Tarifa horaria (vacía usa la del proyecto)"),
                ];
                let mode_tiles: Vec<AnyElement> = modes.into_iter().map(|(k, ico, l, d)| {
                    choice_tile(ElementId::Name(format!("tw-bm-{k}").into()), ico, l, Some(d.into()), wz.billing_mode == k, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(w) = this.task_wizard.as_mut() { w.billing_mode = k; }
                            cx.notify();
                        }))
                        .into_any_element()
                }).collect();
                let cur_seg = Segmented::new(
                    &self.tabs_reg,
                    "tw-cur-seg",
                    vec![SegmentedItem::new("USD", "USD"), SegmentedItem::new("USDT", "USDT"), SegmentedItem::new("EUR", "EUR"), SegmentedItem::new("VES", "Bs")],
                    wz.currency,
                    p,
                )
                .full_width(true)
                .on_pick(shared::cb1(cx, |this, k: &'static str, _w, cx| {
                    if let Some(w) = this.task_wizard.as_mut() { w.currency = k; }
                    cx.notify();
                }));
                let amt = parse_num(wz.amount.read(cx).value().as_str());
                let eqs = currency_equivalents(amt, wz.currency, self.bcv_rate);
                let mut rows = vec![
                    shared::labeled("Modalidad de cobro", None, rich_grid(3, mode_tiles), p).into_any_element(),
                    shared::labeled("Moneda", None, cur_seg, p).into_any_element(),
                ];
                if wz.billing_mode != "none" {
                    let lbl = if wz.billing_mode == "fixed" { format!("Importe fijo ({})", wz.currency) } else { format!("Tarifa por hora ({})", wz.currency) };
                    let hint = format!("Tasa BCV actual: 1 USD = {:.2} Bs", self.bcv_rate);
                    rows.push(shared::labeled(&lbl, Some(hint.as_str()), shared::input_box(self, &wz.amount, false, p), p).into_any_element());
                }
                if !eqs.is_empty() {
                    rows.push(conversion_strip(eqs, p).into_any_element());
                }
                wizard_step_body(3, wz.seq, rows)
            }
            _ => {
                // Paso 5: Aviso al cliente + resumen.
                let mode_tiles: Vec<AnyElement> = NOTIFY_MODES.iter().map(|(k, l, d)| {
                    choice_tile(ElementId::Name(format!("tw-nm-{k}").into()), IconName::Bell, *l, Some((*d).into()), wz.notify_mode == *k, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(w) = this.task_wizard.as_mut() { w.notify_mode = k; }
                            cx.notify();
                        }))
                        .into_any_element()
                }).collect();
                let title_now = wz.title.read(cx).value().trim().to_string();
                let proj_name = self.snapshot.projects.iter().find(|pr| pr.id == wz.project_id).map(|pr| pr.name.clone()).unwrap_or_else(|| "Sin proyecto".into());
                let due_now = wz.due.read(cx).value().trim().to_string();
                let review = wizard_review_card(vec![
                    ("Tarea".into(), if title_now.is_empty() { "Sin título".into() } else { title_now }),
                    ("Proyecto".into(), proj_name),
                    ("Estado · Prioridad".into(), format!("{} · {}", task_status_label(&wz.status), priority_label(&wz.priority))),
                    ("Repetición".into(), recurrence_label(&wz.recurrence).into()),
                    ("Fecha límite".into(), if due_now.is_empty() { "Sin fecha".into() } else { due_now }),
                    ("Checklist".into(), format!("{} puntos", wz.checks.len())),
                    ("Aviso al cliente".into(), notify_mode_label(wz.notify_mode).into()),
                ], p);
                wizard_step_body(4, wz.seq, vec![
                    shared::labeled("Notificaciones al portal y APK del cliente", Some("Solo se enviarán avisos si el proyecto está enlazado a un cliente con portal.".into()), rich_grid(2, mode_tiles), p).into_any_element(),
                    review.into_any_element(),
                ])
            }
        };

        let left_btns: Vec<AnyElement> = if wz.step > 0 {
            vec![
                hero_button_md("tw-prev", Some(IconName::ArrowLeft), "Atrás", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        if let Some(w) = this.task_wizard.as_mut() { w.step = w.step.saturating_sub(1); }
                        cx.notify();
                    }))
                    .into_any_element(),
            ]
        } else {
            vec![
                hero_button_md("tw-cancel", None, "Cancelar", BtnVariant::Ghost, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.task_wizard = None;
                        this.close_modal(cx);
                    }))
                    .into_any_element(),
            ]
        };
        let mut right_btns: Vec<AnyElement> = Vec::new();
        if wz.step + 1 < WIZARD_STEPS.len() {
            right_btns.push(
                hero_button_md("tw-create-now", Some(IconName::Check), "Crear ya", BtnVariant::Secondary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.submit_task_wizard(false, cx)))
                    .into_any_element(),
            );
            right_btns.push(
                hero_button_md("tw-next", Some(IconName::ArrowRight), "Siguiente", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        if let Some(w) = this.task_wizard.as_mut() {
                            if w.step == 0 && w.title.read(cx).value().trim().is_empty() {
                                w.error = "Escribe un título para continuar.".into();
                            } else {
                                w.error.clear();
                                w.step = (w.step + 1).min(WIZARD_STEPS.len() - 1);
                            }
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        } else {
            right_btns.push(
                hero_button_md("tw-save-run", Some(IconName::Play), "Crear e iniciar", BtnVariant::Secondary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.submit_task_wizard(true, cx)))
                    .into_any_element(),
            );
            right_btns.push(
                hero_button_md("tw-save", Some(IconName::Check), "Crear tarea", BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.submit_task_wizard(false, cx)))
                    .into_any_element(),
            );
        }

        floating_sheet_modal(
            "task-wizard-modal",
            wz.seq,
            680.0,
            (vh - 220.0).clamp(320.0, 580.0),
            Some("TRABAJO · NUEVA TAREA".into()),
            "Configurar tarea",
            Some("Define requisitos, recurrencia, checklist, tarifa y aviso al cliente.".into()),
            None,
            vstack(Space::L, vec![step_bar, step_content]).into_any_element(),
            Some(modal_footer_row(left_btns, right_btns).into_any_element()),
            shared::cb0(cx, |this, _w, cx| {
                this.task_wizard = None;
                this.close_modal(cx);
            }),
            p,
        )
    }

    /// Renderiza el modal de resúmenes diarios/semanales para WhatsApp, Correo y Portal.
    pub fn render_task_summary_modal(&self, p: Palette, vh: f32, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let Some(sum) = self.task_summary.as_ref() else {
            return floating_sheet_modal("task-summary-empty", 0, 460.0, 260.0, None, "Resumen", None, None, empty_state(IconName::FileText, "Resumen", "", None, p).into_any_element(), None, shared::cb0(cx, |this, _w, cx| this.close_modal(cx)), p);
        };
        let preset = sum.preset;
        let pid = sum.project_id.clone();
        let text = build_daily_summary(preset, &self.work(), &today_iso(), pid.as_deref());
        let preset_items: Vec<SegmentedItem> = SUMMARY_PRESETS.iter().map(|(k, l)| SegmentedItem::new(*k, *l)).collect();
        let seg = Segmented::new(&self.tabs_reg, "tsum-preset", preset_items, preset, p)
            .full_width(true)
            .on_pick(shared::cb1(cx, |this, k: &'static str, _w, cx| {
                if let Some(s) = this.task_summary.as_mut() { s.preset = k; }
                cx.notify();
            }));
        let cur_proj_lbl = pid
            .as_deref()
            .and_then(|id| self.snapshot.projects.iter().find(|pr| pr.id == id))
            .map(|pr| pr.name.clone())
            .unwrap_or_else(|| "Todos los proyectos".into());
        let mut p_items = vec![MenuItem::new("all", "Todos los proyectos").selected(pid.is_none())];
        for (i, pr) in self.snapshot.projects.iter().enumerate() {
            p_items.push(MenuItem::new(pr.id.clone(), pr.name.clone()).selected(pid.as_deref() == Some(pr.id.as_str())).divider_before(i == 0));
        }
        let proj_pick = shared::filter_menu(
            self,
            "tsum-proj",
            IconName::Briefcase,
            cur_proj_lbl,
            pid.is_some(),
            0,
            Some("Alcance".into()),
            MenuPlacement::BelowStart,
            260.0,
            true,
            p_items,
            |this, k, _w, cx| {
                if let Some(s) = this.task_summary.as_mut() {
                    s.project_id = (k != "all").then(|| k.to_string());
                }
                cx.notify();
            },
            p,
            cx,
        );
        let t_copy = text.clone();
        let t_wa = text.clone();
        let t_mail = text.clone();
        let subj = SUMMARY_PRESETS.iter().find(|(k, _)| *k == preset).map_or("Resumen", |(_, l)| *l).to_string();
        let footer = modal_footer_row(
            vec![
                hero_button_md("tsum-portal", Some(IconName::PaperPlane), if sum.sending { "Enviando…" } else { "Publicar en portal" }, BtnVariant::Secondary, p)
                    .when(!sum.sending && pid.is_some(), |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.send_summary_to_portal(cx))))
                    .into_any_element(),
            ],
            vec![
                hero_button_md("tsum-mail", Some(IconName::Envelope), "Correo", BtnVariant::Secondary, p)
                    .on_click(move |_ev, _w, cx| {
                        cx.open_url(&format!("mailto:?subject={}&body={}", urlencode(&subj), urlencode(&t_mail)));
                    })
                    .into_any_element(),
                hero_button_md("tsum-wa", Some(IconName::Comment), "WhatsApp", BtnVariant::Secondary, p)
                    .on_click(move |_ev, _w, cx| {
                        cx.open_url(&format!("https://wa.me/?text={}", urlencode(&t_wa)));
                    })
                    .into_any_element(),
                hero_button_md("tsum-copy", Some(IconName::Copy), "Copiar", BtnVariant::Primary, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(t_copy.clone()));
                        this.push_toast("Resumen copiado al portapapeles", Tone::Success, cx);
                    }))
                    .into_any_element(),
            ],
        );
        floating_sheet_modal(
            "task-summary-modal",
            sum.seq,
            640.0,
            (vh - 220.0).clamp(300.0, 520.0),
            Some("TRABAJO · RESUMEN LISTO PARA ENVIAR".into()),
            "Resumen de tareas y horas",
            Some("Elige un preset y envíalo por WhatsApp, correo o al portal del cliente.".into()),
            None,
            vstack(Space::M, vec![
                seg.into_any_element(),
                inline_row(Space::S, vec![proj_pick, muted_text(if pid.is_some() { "Listo para publicar en su portal." } else { "Selecciona un proyecto para publicar en su portal." }, p).into_any_element()]).into_any_element(),
                summary_preview_box("tsum-prev", text, 300.0, p).into_any_element(),
            ]).into_any_element(),
            Some(footer.into_any_element()),
            shared::cb0(cx, |this, _w, cx| {
                this.task_summary = None;
                this.close_modal(cx);
            }),
            p,
        )
    }

    /// Envuelve la ficha completa de una tarea dentro de una ventana flotante moderna.
    pub fn render_task_detail_modal(&self, id: &str, p: Palette, vw: f32, vh: f32, cx: &mut Context<Self>) -> AnyElement {
        let w = self.work();
        let (eyebrow, title, subtitle) = match w.task(id) {
            Some(t) => {
                let k = w.task_key(t);
                let pr = w.project_name(&t.project_id);
                let eb = match (k.is_empty(), pr.is_empty()) {
                    (false, false) => format!("{k} · {pr}"),
                    (false, true) => k,
                    (true, false) => pr,
                    (true, true) => "TAREA".into(),
                };
                let tt = if t.title.trim().is_empty() { "Sin título".to_string() } else { t.title.clone() };
                let sub = format!("{} · {}", work::task_status_label(&t.status), work::recurrence_label(&t.recurrence));
                (Some(SharedString::from(eb)), tt, Some(SharedString::from(sub)))
            }
            None => (Some("TAREA".into()), "Detalle de tarea".into(), None),
        };
        let tid_notify = id.to_string();
        let send_btn = hero_button_icon("tk-m-notify", IconName::Bell, "Enviar avance", BtnVariant::Secondary, p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _ev, _w, cx| this.notify_task_portal(&tid_notify, false, cx)))
            .into_any_element();
        let body = crate::task_page::render_task_page(self, id, p, cx);
        floating_sheet_modal(
            "task-detail-modal",
            self.modal_seq.wrapping_add(700),
            (vw - 96.0).clamp(680.0, 1080.0),
            (vh - 150.0).clamp(360.0, 760.0),
            eyebrow,
            title,
            subtitle,
            Some(send_btn),
            body,
            None,
            shared::cb0(cx, |this, _w, cx| this.close_task_page(cx)),
            p,
        )
        .into_any_element()
    }
}
