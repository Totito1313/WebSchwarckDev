//! Horas (`src/ui/negocio/screens/Horas.jsx`): el temporizador (uno a la vez; vive en los datos,
//! así sobrevive a cerrar la app) y el registro a mano. La tarifa sale de la entrada, la tarea, el
//! proyecto o Ajustes, en ese orden. Las cuentas son las de `schwarck_core::work`.

use crate::customers::eyebrow;
use crate::{ConfirmDelete, ModalKind, SchwarckApp, forms};
use chrono::Datelike;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px, relative,
};
use gpui_component::input::{InputEvent, InputState};
use schwarck_core::models::{Task, TimeEntry, add_days_iso, csv_text, date_text_es, js_number, money, today_iso};
use schwarck_core::work::{Work, clock_text, duration_text, parse_duration};
use schwarck_ui::*;

/// Si el temporizador parece olvidado: más de 8 h contadas, o empezó otro día.
pub fn forgotten_timer(minutes: f64, started: &str, today: &str) -> bool {
    minutes >= 480.0 || (!started.is_empty() && started < today && minutes >= 60.0)
}

/// `QUICK`: los atajos de tiempo de cada línea.
pub const QUICK: [f64; 8] = [15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 180.0, 240.0];

/// La opción «+ Nueva tarea…» del selector de cada línea.
pub const NEW_TASK: &str = "_new";

/* ── Cuentas (sin interfaz, con pruebas) ───────────────────────────────── */

/// El lunes de la semana de `today` (`weekStart`).
pub fn week_start(today: &str) -> String {
    chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d")
        .map(|d| (d - chrono::Duration::days(i64::from(d.weekday().num_days_from_monday()))).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| today.to_string())
}

/// `data` de `Horas`: lo de hoy, la semana y el mes, lo que falta por facturar (en la moneda
/// principal) y los registros por día (los 30 más recientes).
pub struct HoursData<'a> {
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub unbilled_value: f64,
    pub unbilled_minutes: f64,
    pub days: Vec<(String, Vec<&'a TimeEntry>)>,
    /// Quedan días más viejos fuera de la lista.
    pub more: bool,
}

#[cfg(test)]
pub fn hours_data<'a>(w: &Work<'a>, today: &str, view: &str) -> HoursData<'a> {
    hours_data_n(w, today, view, 30)
}

/// Como [`hours_data`], con los `max_days` días más recientes («Ver más días»).
pub fn hours_data_n<'a>(w: &Work<'a>, today: &str, view: &str, max_days: usize) -> HoursData<'a> {
    let done: Vec<&TimeEntry> = w.time.iter().filter(|e| !e.running).collect();
    let sum = |list: &[&TimeEntry]| list.iter().map(|e| w.entry_minutes(e)).sum::<f64>();
    let pick = |f: &dyn Fn(&TimeEntry) -> bool| done.iter().copied().filter(|e| f(e)).collect::<Vec<_>>();
    let week = week_start(today);
    let month = today.get(..7).unwrap_or(today);
    let unbilled: Vec<&TimeEntry> = pick(&|e| w.is_unbilled(e));
    // El filtro de la lista (las cifras de arriba son siempre de todo).
    let mut sorted: Vec<&TimeEntry> = done
        .iter()
        .copied()
        .filter(|e| match view {
            "unbilled" => w.is_unbilled(e),
            "billed" => w.billed_doc_of(&e.invoice_id).is_some(),
            _ => true,
        })
        .collect();
    sorted.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.start.cmp(&a.start)));
    let mut days: Vec<(String, Vec<&TimeEntry>)> = Vec::new();
    for e in sorted {
        match days.iter_mut().find(|(d, _)| *d == e.date) {
            Some((_, list)) => list.push(e),
            None => days.push((e.date.clone(), vec![e])),
        }
    }
    let more = days.len() > max_days;
    days.truncate(max_days);
    HoursData {
        today: sum(&pick(&|e| e.date == today)),
        week: sum(&pick(&|e| e.date.as_str() >= week.as_str())),
        month: sum(&pick(&|e| e.date.get(..7) == Some(month))),
        unbilled_value: unbilled.iter().filter(|e| w.entry_currency(e) == w.currency).map(|e| w.entry_value(e)).sum(),
        unbilled_minutes: sum(&unbilled),
        days,
        more,
    }
}

/// «Copiar resumen de la semana»: las horas de la semana que empieza el lunes `monday`, por
/// proyecto y tarea (con sus notas) y por día, en texto para pegar en un informe o un correo.
/// `scope` es el espacio que se ve («GTC»), o vacío con todos.
const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

pub fn week_report(w: &Work, monday: &str, scope: &str) -> String {
    let Ok(start) = chrono::NaiveDate::parse_from_str(monday, "%Y-%m-%d") else { return String::new() };
    let end = start + chrono::Duration::days(6);
    period_report(w, start, end, &week_range(monday), scope)
}

/// «del 7 al 13 de diciembre de 2026» para la semana que empieza el lunes `monday`.
pub fn week_range(monday: &str) -> String {
    let Ok(start) = chrono::NaiveDate::parse_from_str(monday, "%Y-%m-%d") else { return String::new() };
    let end = start + chrono::Duration::days(6);
    if start.month() == end.month() {
        format!("del {} al {} de {} de {}", start.day(), end.day(), MONTHS[end.month0() as usize], end.year())
    } else {
        format!("del {} de {} al {} de {} de {}", start.day(), MONTHS[start.month0() as usize], end.day(), MONTHS[end.month0() as usize], end.year())
    }
}

/// «de diciembre de 2026»: el mes que está `offset_months` meses de hoy.
pub fn month_range(offset_months: i32) -> String {
    month_day(offset_months).map(|d| format!("de {} de {}", MONTHS[d.month0() as usize], d.year())).unwrap_or_default()
}

fn month_day(offset_months: i32) -> Option<chrono::NaiveDate> {
    let today = chrono::NaiveDate::parse_from_str(&today_iso(), "%Y-%m-%d").ok()?;
    let total = today.year() * 12 + today.month0() as i32 + offset_months;
    chrono::NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1)
}

/// Las horas de un mes entero (el de `day`), para cobrar por horas o cerrar el mes con un cliente.
/// En lugar de «Por día» lleva «Por semana» (semanas de lunes a domingo, recortadas al mes).
pub fn month_report(w: &Work, day: &str, scope: &str) -> String {
    let Ok(d) = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") else { return String::new() };
    let Some(start) = d.with_day(1) else { return String::new() };
    let next = if start.month() == 12 { chrono::NaiveDate::from_ymd_opt(start.year() + 1, 1, 1) } else { chrono::NaiveDate::from_ymd_opt(start.year(), start.month() + 1, 1) };
    let Some(end) = next.map(|n| n - chrono::Duration::days(1)) else { return String::new() };
    let range = format!("de {} de {}", MONTHS[start.month0() as usize], start.year());
    period_report(w, start, end, &range, scope)
}

fn period_report(w: &Work, start: chrono::NaiveDate, end: chrono::NaiveDate, range: &str, scope: &str) -> String {
    const DAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    let (from, to) = (start.format("%Y-%m-%d").to_string(), end.format("%Y-%m-%d").to_string());
    let list: Vec<&TimeEntry> = w.time.iter().filter(|e| !e.running && e.date.as_str() >= from.as_str() && e.date.as_str() <= to.as_str()).collect();
    let total: f64 = list.iter().map(|e| e.minutes).sum();
    let scope = if scope.trim().is_empty() { String::new() } else { format!(" · {}", scope.trim()) };
    let mut out = vec![format!("Horas {range}{scope}: {}", duration_text(total))];
    if list.is_empty() {
        out.push("Sin horas registradas.".into());
        return out.join("\n");
    }
    // Proyectos (y dentro, tareas) de más a menos tiempo.
    let mut projects: Vec<(String, Vec<&TimeEntry>)> = Vec::new();
    for e in &list {
        match projects.iter_mut().find(|(id, _)| *id == e.project_id) {
            Some((_, v)) => v.push(e),
            None => projects.push((e.project_id.clone(), vec![e])),
        }
    }
    let mins = |v: &[&TimeEntry]| v.iter().map(|e| e.minutes).sum::<f64>();
    projects.sort_by(|a, b| mins(&b.1).total_cmp(&mins(&a.1)));
    for (pid, entries) in &projects {
        let name = w.project_name(pid);
        out.push(String::new());
        out.push(format!("{} — {}", if name.is_empty() { "Sin proyecto" } else { name.as_str() }, duration_text(mins(entries))));
        let mut tasks: Vec<(String, Vec<&TimeEntry>)> = Vec::new();
        for e in entries {
            match tasks.iter_mut().find(|(id, _)| *id == e.task_id) {
                Some((_, v)) => v.push(e),
                None => tasks.push((e.task_id.clone(), vec![e])),
            }
        }
        tasks.sort_by(|a, b| mins(&b.1).total_cmp(&mins(&a.1)));
        for (tid, es) in &tasks {
            let title = w.task(tid).map(|t| format!("{} {}", w.task_key(t), t.title).trim().to_string()).unwrap_or_else(|| "Sin tarea".into());
            let mut notes: Vec<&str> = Vec::new();
            for e in es {
                let n = e.note.trim();
                if !n.is_empty() && !notes.contains(&n) {
                    notes.push(n);
                }
            }
            let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join("; ")) };
            out.push(format!("- {title}: {}{notes}", duration_text(mins(es))));
        }
    }
    let days = (end - start).num_days();
    out.push(String::new());
    if days <= 6 {
        let per_day: Vec<String> = (0..=days)
            .filter_map(|i| {
                let day = start + chrono::Duration::days(i);
                let d = day.format("%Y-%m-%d").to_string();
                let m: f64 = list.iter().filter(|e| e.date == d).map(|e| e.minutes).sum();
                (m > 0.0).then(|| format!("{} {}", DAYS[day.weekday().num_days_from_monday() as usize], duration_text(m)))
            })
            .collect();
        out.push(format!("Por día: {}", per_day.join(" · ")));
    } else {
        // Semanas de lunes a domingo, recortadas al periodo: «1–7 dic 4 h».
        let mut weeks: Vec<String> = Vec::new();
        let mut a = start;
        while a <= end {
            let b = (a + chrono::Duration::days(6 - a.weekday().num_days_from_monday() as i64)).min(end);
            let (fa, fb) = (a.format("%Y-%m-%d").to_string(), b.format("%Y-%m-%d").to_string());
            let m: f64 = list.iter().filter(|e| e.date.as_str() >= fa.as_str() && e.date.as_str() <= fb.as_str()).map(|e| e.minutes).sum();
            if m > 0.0 {
                let label = if a == b { a.day().to_string() } else { format!("{}–{}", a.day(), b.day()) };
                weeks.push(format!("{label} {} {}", &MONTHS[a.month0() as usize][..3], duration_text(m)));
            }
            a = b + chrono::Duration::days(1);
        }
        out.push(format!("Por semana: {}", weeks.join(" · ")));
    }
    out.join("\n")
}

/// `taskOptions`: «Sin tarea» y las que no están hechas (del proyecto, si hay uno).
pub fn task_options(w: &Work, project_id: &str) -> Vec<(String, String)> {
    let mut out = vec![("_none".to_string(), "Sin tarea".to_string())];
    out.extend(
        w.tasks
            .iter()
            .filter(|t| t.status != "done" && (project_id.is_empty() || t.project_id == project_id))
            .map(|t| (t.id.clone(), format!("{} {}", w.task_key(t), if t.title.is_empty() { "Sin título" } else { t.title.as_str() }))),
    );
    out
}

/// La línea de debajo del temporizador: «WEB-3 Portada · Web · nota» o «Sin tarea ni proyecto».
pub fn timer_label(w: &Work, e: &TimeEntry) -> String {
    let task = w.task(&e.task_id).map(|t| format!("{} {}", w.task_key(t), t.title));
    let parts: Vec<String> = [task, Some(w.project_name(&e.project_id)), Some(e.note.clone())].into_iter().flatten().filter(|s| !s.trim().is_empty()).collect();
    if parts.is_empty() { "Sin tarea ni proyecto".into() } else { parts.join(" · ") }
}

/// Un día de la lista: «Hoy», «Ayer» o la fecha.
pub fn day_title(day: &str, today: &str) -> String {
    if day == today {
        "Hoy".into()
    } else if day == add_days_iso(today, -1) {
        "Ayer".into()
    } else {
        date_text_es(day)
    }
}

/// Una línea del formulario ya leída: la tarea elegida, el nombre de la nueva, los minutos y la nota.
pub struct LineValues {
    pub task: String,
    pub title: String,
    pub minutes: Option<f64>,
    pub note: String,
}

/// `check` y las reglas de `onSubmit` de `EntryForm`; `None` si se puede guardar.
pub fn form_error(lines: &[LineValues]) -> Option<&'static str> {
    if lines.iter().any(|l| l.task == NEW_TASK && l.title.is_empty()) {
        return Some("Ponle un nombre a la tarea nueva.");
    }
    if !lines.iter().any(|l| l.minutes.is_some()) {
        return Some("Escribe cuánto tiempo: «1:30», «90 min», «2 h» o «1,5», o toca un atajo.");
    }
    if lines.iter().any(|l| l.minutes.is_none() && (l.task != "_none" || !l.note.is_empty())) {
        return Some("A una de las tareas le falta su tiempo.");
    }
    None
}

/// El aviso al guardar: «Horas guardadas», «Registradas 1 h 30 min» o «… en 2 tareas».
pub fn saved_toast(editing: bool, minutes: &[f64]) -> String {
    let sum: f64 = minutes.iter().sum();
    if editing {
        "Horas guardadas".into()
    } else if minutes.len() > 1 {
        format!("Registradas {} en {} tareas", duration_text(sum), minutes.len())
    } else {
        format!("Registradas {}", duration_text(sum))
    }
}

/* ── El formulario «Registrar horas» (`EntryForm`) ─────────────────────── */

/// Una tarea del formulario con su tiempo (`blankLine`).
pub struct HourLine {
    pub key: u64,
    pub task_id: String,
    pub title: Entity<InputState>,
    pub dur: Entity<InputState>,
    pub note: Entity<InputState>,
}

/// El formulario abierto: nuevo (o desde una tarea o un proyecto) o editando un registro.
pub struct HoursForm {
    pub entry_id: Option<String>,
    pub from_task: bool,
    pub project_id: String,
    pub date: String,
    pub lines: Vec<HourLine>,
    pub billable: bool,
    pub done_new: bool,
    pub rate: Entity<InputState>,
    pub error: Option<String>,
    pub seq: u64,
    /// El menú abierto: `date`, `project` o `task-<línea>`.
    pub open: Option<String>,
    pub cal: (i32, u32),
    pub next_key: u64,
    pub switch_seq: u64,
}

fn field_input(placeholder: &str, window: &mut Window, cx: &mut Context<SchwarckApp>) -> Entity<InputState> {
    let st = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.to_string()));
    cx.subscribe_in(&st, window, |this, _st, ev: &InputEvent, window, cx| match ev {
        InputEvent::PressEnter { .. } => this.submit_hours_form(window, cx),
        InputEvent::Change => {
            if let Some(f) = this.hours_form.as_mut() {
                f.error = None;
            }
            cx.notify();
        }
        _ => cx.notify(),
    })
    .detach();
    st
}

fn new_line(key: u64, task_id: &str, minutes: f64, note: &str, window: &mut Window, cx: &mut Context<SchwarckApp>) -> HourLine {
    let title = field_input("Nombre de la tarea nueva", window, cx);
    let dur = field_input("1:30, 2 h…", window, cx);
    let note_in = field_input("Qué hiciste (opcional)", window, cx);
    if minutes > 0.0 {
        dur.update(cx, |s, cx| s.set_value(duration_text(minutes), window, cx));
    }
    if !note.is_empty() {
        note_in.update(cx, |s, cx| s.set_value(note.to_string(), window, cx));
    }
    HourLine { key, task_id: task_id.to_string(), title, dur, note: note_in }
}

impl HoursForm {
    /// Los campos del formulario (para el anillo de foco).
    pub fn inputs(&self) -> Vec<&Entity<InputState>> {
        let mut out: Vec<&Entity<InputState>> = vec![&self.rate];
        for l in &self.lines {
            out.extend([&l.title, &l.dur, &l.note]);
        }
        out
    }
}

/* ── Piezas ────────────────────────────────────────────────────────────── */

/// Un `SelectField` con etiqueta (o sin ella) y su lista; `key` es el menú que lo abre.
#[allow(clippy::too_many_arguments)]
pub(crate) fn select_field(
    id: &str,
    label: Option<&str>,
    value: &str,
    options: &[(String, String, Option<String>)],
    open: bool,
    width: f32,
    priority: usize,
    seq: u64,
    on_toggle: impl Fn(&mut SchwarckApp, &mut Context<SchwarckApp>) + 'static,
    on_pick: impl Fn(&mut SchwarckApp, String, &mut Window, &mut Context<SchwarckApp>) + Clone + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Div {
    let current = options.iter().find(|(k, _, _)| k == value).map(|(_, l, _)| l.clone());
    let trigger = hero_select_trigger(
        ElementId::Name(format!("{id}-trigger").into()),
        current.clone().unwrap_or_else(|| "Elegir…".to_string()),
        current.is_none(),
        open,
        p,
    )
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(cx.listener(move |this, _ev, _w, cx| on_toggle(this, cx)));
    let mut wrap = div().relative().w_full().child(trigger);
    if open {
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, (k, l, desc)) in options.iter().enumerate() {
            let pick = on_pick.clone();
            let key = k.clone();
            items.push(
                hero_listbox_item(ElementId::Name(format!("{id}-opt-{i}").into()), l.clone(), desc.clone().map(SharedString::from), k == value, false, p)
                    .on_click(cx.listener(move |this, _ev, window, cx| pick(this, key.clone(), window, cx)))
                    .into_any_element(),
            );
        }
        wrap = wrap.child(hero_select_popover(seq, width, items, priority, p));
    }
    match label {
        Some(l) => hero_text_field(Some(l.to_string().into()), false, None, None, wrap, p),
        None => wrap,
    }
}

/* ── El temporizador (`Timer`) ─────────────────────────────────────────── */

fn timer_card(app: &SchwarckApp, w: &Work, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let card = hero_card(CardVariant::Default, p).p(px(20.0)).gap_token(Space::L);
    if let Some(e) = w.time.iter().find(|e| e.running) {
        let running = !e.resumed_at.is_empty();
        let (sec_bg, sec_hover, sec_fg, _) = resolve_button_colors(BtnVariant::Secondary, p);
        let (pri_bg, pri_hover, pri_fg, _) = resolve_button_colors(BtnVariant::Primary, p);
        // GPUI no recorta a los hijos con la curva del grupo: cada mitad lleva sus esquinas.
        let r = px(18.0);
        let pause = div()
            .id("hr-pause")
            .h_control(ControlSize::Md)
            .px_token(Space::L)
            .rounded_tl(r)
            .rounded_bl(r)
            .flex()
            .items_center()
            .gap_token(Space::S)
            .bg(sec_bg)
            .text_color(sec_fg)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |s| s.bg(sec_hover).rounded_tl(r).rounded_bl(r))
            .active(move |s| s.bg(sec_hover).opacity(0.88).rounded_tl(r).rounded_bl(r))
            .child(icon(if running { IconName::Pause } else { IconName::Play }, 16.0, sec_fg))
            .child(if running { "Pausar" } else { "Seguir" })
            .ripple_corners(ripple_color(p), gpui::Corners { top_left: 18.0, top_right: 0.0, bottom_right: 0.0, bottom_left: 18.0 })
            .on_click(cx.listener(move |this, _ev, _w, cx| if running { this.timer_pause(cx) } else { this.timer_resume(cx) }));
        // `ButtonGroup.Separator` dentro del segundo botón (sobre `--accent`).
        let stop = div()
            .id("hr-stop")
            .relative()
            .h_control(ControlSize::Md)
            .px_token(Space::L)
            .rounded_tr(r)
            .rounded_br(r)
            .flex()
            .items_center()
            .gap_token(Space::S)
            .bg(pri_bg)
            .text_color(pri_fg)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |s| s.bg(pri_hover).rounded_tr(r).rounded_br(r))
            .active(move |s| s.bg(pri_hover).opacity(0.88).rounded_tr(r).rounded_br(r))
            .child(div().absolute().left_0().top(relative(0.25)).h(relative(0.5)).w(px(1.0)).bg(p.accent_fg.opacity(0.22)))
            .child(icon(IconName::Square, 16.0, pri_fg))
            .child("Parar y guardar")
            .ripple_corners(ripple_on(pri_fg), gpui::Corners { top_left: 0.0, top_right: 18.0, bottom_right: 18.0, bottom_left: 0.0 })
            .on_click(cx.listener(|this, _ev, _w, cx| this.stop_and_save_timer(cx)));
        let group = div().flex().items_center().child(pause).child(stop);
        let clock = clock_text(w.elapsed_ms(e));
        // Un temporizador olvidado (más de 8 h, o de otro día) llena las horas de tiempo que no se
        // trabajó: se avisa y se ofrece pararlo y corregir lo contado antes de guardarlo.
        let forgot = forgotten_timer(w.elapsed_ms(e) / 60000.0, &e.date, &today_iso()).then(|| {
            let fix = hero_button("hr-fix", "Parar y corregir", BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, window, cx| this.stop_and_fix_timer(window, cx)))
                .into_any_element();
            hero_alert(
                Tone::Warning,
                format!("Lleva {} contando", duration_text(w.elapsed_ms(e) / 60000.0)),
                Some("Si se te quedó encendido, páralo y pon el tiempo que trabajaste de verdad.".into()),
                Some(fix),
                p,
            )
        });
        let card = card.when_some(forgot, |d, a| d.child(a));
        return card
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_token(Space::L)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(eyebrow(if running { "En marcha" } else { "En pausa" }, p))
                            .child(sw_figure(clock, 48.0, if running { p.fg } else { p.muted }))
                            .child(div().text_sm().text_color(p.muted).child(timer_label(w, e))),
                    )
                    .child(group),
            )
            .child(
                div().self_start().child(button("hr-discard", "Descartar", BtnVariant::Ghost, BtnSize::Sm, None, None, false, false, p).on_click(
                    cx.listener(|this, _ev, _w, cx| {
                        this.request_delete(
                            ConfirmDelete {
                                table: "__timer__",
                                ids: Vec::new(),
                                heading: "¿Descartar el temporizador?".into(),
                                message: "Lo contado no se guarda.".into(),
                                close_editor: false,
                            },
                            cx,
                        );
                    }),
                )),
            );
    }

    // Sin temporizador: proyecto, tarea, nota e «Iniciar».
    let wide = app.view_w >= 768.0;
    let mut projects: Vec<(String, String, Option<String>)> = vec![("_none".into(), "Sin proyecto".into(), None)];
    projects.extend(
        w.projects
            .iter()
            .filter(|pr| pr.status != "completed")
            .map(|pr| (pr.id.clone(), if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() }, None)),
    );
    let project_value = if app.hours_t_project.is_empty() { "_none".to_string() } else { app.hours_t_project.clone() };
    let tasks: Vec<(String, String, Option<String>)> = task_options(w, &app.hours_t_project).into_iter().map(|(k, l)| (k, l, None)).collect();
    let project = select_field(
        "hr-t-project",
        Some("Proyecto"),
        &project_value,
        &projects,
        app.active_combobox == Some("hours-t-project"),
        240.0,
        22,
        app.combobox_seq,
        |this, cx| this.toggle_combobox("hours-t-project", cx),
        |this, v, _w, cx| {
            this.hours_t_project = if v == "_none" { String::new() } else { v };
            this.hours_t_task = "_none".into();
            this.active_combobox = None;
            cx.notify();
        },
        p,
        cx,
    );
    let task = select_field(
        "hr-t-task",
        Some("Tarea"),
        &app.hours_t_task,
        &tasks,
        app.active_combobox == Some("hours-t-task"),
        280.0,
        22,
        app.combobox_seq,
        |this, cx| this.toggle_combobox("hours-t-task", cx),
        |this, v, _w, cx| {
            this.hours_t_task = v;
            this.active_combobox = None;
            cx.notify();
        },
        p,
        cx,
    );
    let note = hero_text_field(Some("Nota".into()), false, None, None, crate::shared::input_box(app, &app.hours_note, false, p), p);
    let start = hero_button_md("hr-start", Some(IconName::Play), "Iniciar", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, window, cx| this.hours_start_timer(window, cx)));
    let row = if wide {
        div()
            .w_full()
            .flex()
            .items_end()
            .gap_token(Space::M)
            .child(div().flex_1().min_w(px(0.0)).child(project))
            .child(div().flex_1().min_w(px(0.0)).child(task))
            .child(div().flex_1().min_w(px(0.0)).child(note))
            .child(div().flex_none().child(start))
    } else {
        div().w_full().flex().flex_col().gap_token(Space::M).child(project).child(task).child(note).child(div().self_start().child(start))
    };
    card.child(eyebrow("Temporizador", p)).child(row)
}

/* ── La pantalla (`Horas`) ─────────────────────────────────────────────── */

/// «Copiar ▾» de Horas: semana pasada, esta semana, este mes y el mes pasado, cada una con su periodo.
fn hours_copy_menu(app: &SchwarckApp, today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    use crate::shared::{MenuChoice, copy_menu_button};
    let monday = week_start(today);
    let choices = vec![
        MenuChoice::new("week", "Horas de esta semana", format!("Por proyecto, tarea y día, {}", week_range(&monday))),
        MenuChoice::new("week-prev", "Horas de la semana pasada", format!("Por proyecto, tarea y día, {}", week_range(&add_days_iso(&monday, -7)))),
        MenuChoice::new("month", "Horas de este mes", format!("Por proyecto y semana, {}", month_range(0))),
        MenuChoice::new("month-prev", "Horas del mes pasado", format!("Por proyecto y semana, {}", month_range(-1))),
    ];
    copy_menu_button(
        app,
        "hours-copy",
        "Copiar",
        choices,
        |this, k, cx| match k {
            "week" => this.copy_week_report(0, cx),
            "week-prev" => this.copy_week_report(-7, cx),
            "month" => this.copy_month_report(0, cx),
            _ => this.copy_month_report(-1, cx),
        },
        p,
        cx,
    )
}

pub fn render_hours(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let w = app.work();
    let today = today_iso();
    let data = hours_data_n(&w, &today, app.hours_view, app.hours_days.max(30));
    let header = PageHeader::new("Horas", p)
        .eyebrow("Trabajo")
        .description("El temporizador y lo registrado a mano. «Facturar horas» está en cada proyecto.")
        .action(
            hero_button_md("hr-wa-sum", Some(IconName::PaperPlane), "Resumen del día", BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.open_task_summary("today", None, cx))),
        )
        .action(hours_copy_menu(app, &today, p, cx))
        .action(
            hero_button_md("hr-add", Some(IconName::Plus), "Registrar a mano", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, window, cx| this.open_hours_form(None, None, None, window, cx))),
        );
    let today_n = w.time.iter().filter(|e| !e.running && e.date == today).count();
    let week_s = week_start(&today);
    let month_p = today.get(..7).unwrap_or(&today);
    let week_days: std::collections::BTreeSet<&str> = w.time.iter().filter(|e| !e.running && e.date.as_str() >= week_s.as_str()).map(|e| e.date.as_str()).collect();
    let month_days: std::collections::BTreeSet<&str> = w.time.iter().filter(|e| !e.running && e.date.get(..7) == Some(month_p)).map(|e| e.date.as_str()).collect();
    let stats = div()
        .w_full()
        .grid()
        .grid_cols(if app.view_w >= 1024.0 { 4 } else { 2 })
        .gap_token(Space::M)
        .child(
            Stat::new("Hoy", duration_text(data.today), p)
                .icon(IconName::Clock)
                .hint(if today_n == 0 { "Sin registros hoy".into() } else { crate::shared::count_text(today_n, "registro", "registros") }),
        )
        .child(
            Stat::new("Esta semana", duration_text(data.week), p)
                .hint(if week_days.is_empty() { "Sin actividad".into() } else { crate::shared::count_text(week_days.len(), "día activo", "días activos") }),
        )
        .child(
            Stat::new("Este mes", duration_text(data.month), p)
                .hint(if month_days.is_empty() { "Sin actividad".into() } else { crate::shared::count_text(month_days.len(), "día activo", "días activos") }),
        )
        .child(Stat::new("Sin facturar", money(data.unbilled_value, &w.currency), p).hint(duration_text(data.unbilled_minutes)));
    let mut page = crate::shared::screen().child(header).child(timer_card(app, &w, p, cx)).child(stats);

    let any = w.time.iter().any(|e| !e.running);
    if !any {
        return page.child(empty_state(IconName::Clock, "Todavía no hay horas", "Inicia el temporizador o registra horas a mano.", None, p)).into_any_element();
    }
    // Todas, por facturar o ya facturadas + buscador rápido.
    let tabs = crate::shared::count_tabs(
        app,
        "hr-view",
        [("all", None, "Todas", None), ("unbilled", None, "Por facturar", None), ("billed", None, "Facturadas", None)],
        app.hours_view,
        |this, k, _cx| {
            this.hours_view = k;
            this.hours_days = 30;
            this.selected_ids.clear();
        },
        p,
        cx,
    );
    page = page.child(Toolbar::new("hr-toolbar").left(tabs).search(crate::shared::search_field(app, "hr-q-clr", SearchWidth::Sm, p, cx)));
    let q = forms::plain(app.in_ventas_search.read(cx).value().trim());
    let days: Vec<(String, Vec<&TimeEntry>)> = if q.is_empty() {
        data.days
    } else {
        data.days
            .into_iter()
            .filter_map(|(day, list)| {
                let kept: Vec<&TimeEntry> = list
                    .into_iter()
                    .filter(|e| {
                        let task_txt = w.task(&e.task_id).map(|t| format!("{} {}", w.task_key(t), t.title)).unwrap_or_default();
                        let hay = format!("{} {task_txt} {}", w.project_name(&e.project_id), e.note);
                        forms::plain(&hay).contains(&q)
                    })
                    .collect();
                (!kept.is_empty()).then_some((day, kept))
            })
            .collect()
    };
    if days.is_empty() {
        let (title, desc) = if !q.is_empty() {
            ("Nada coincide", "Prueba con otra tarea, proyecto o nota.")
        } else if app.hours_view == "billed" {
            ("Ninguna está en una factura", "Las horas facturadas salen aquí.")
        } else {
            ("Nada por facturar", "Todas las horas facturables ya están en una factura.")
        };
        return page.child(empty_state(IconName::Clock, title, desc, None, p)).into_any_element();
    }
    page = page.child(entries_grid(app, &w, &days, &today, p, cx));
    if data.more {
        page = page.child(
            div().flex().justify_center().child(
                hero_button("hr-more", "Ver 30 días más", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.hours_days = this.hours_days.max(30) + 30;
                    cx.notify();
                })),
            ),
        );
    }
    page.into_any_element()
}

const HR_W_STATE: f32 = 150.0;
const HR_W_TIME: f32 = 110.0;
const HR_W_VALUE: f32 = 140.0;

/// Los registros en la misma tabla que Facturas y Gastos: casilla, estado, tiempo e importe, con
/// cada día como fila de grupo y su total.
fn entries_grid(app: &SchwarckApp, w: &Work, days: &[(String, Vec<&TimeEntry>)], today: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all_ids: Vec<String> = days.iter().flat_map(|(_, l)| l.iter().map(|e| e.id.clone())).collect();
    let picked = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
    let all_state = match picked {
        0 => CheckState::Unchecked,
        n if n == all_ids.len() => CheckState::Checked,
        _ => CheckState::Indeterminate,
    };
    let headers = vec![
        list_select_header("hr-sel-all", all_state, crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_all(&all_ids, cx)), p),
        list_plain_header("Registro", None, false, p),
        list_plain_header("Estado", Some(HR_W_STATE), false, p),
        list_plain_header("Tiempo", Some(HR_W_TIME), true, p),
        list_plain_header("Importe", Some(HR_W_VALUE), true, p),
    ];
    let n_rows: usize = days.iter().map(|(_, l)| l.len() + 1).sum();
    let mut list = ListView::new("hr-list-x", p).min_width(640.0).headers(headers);
    let mut ri = 0usize;
    for (day, entries) in days {
        ri += 1;
        let mut rows = Vec::with_capacity(entries.len());
        for e in entries {
            rows.push(entry_row(app, w, e, ri, n_rows, p, cx));
            ri += 1;
        }
        let total: f64 = entries.iter().map(|e| w.entry_minutes(e)).sum();
        list = list.group(day_title(day, today), Some(crate::shared::count_text(entries.len(), "registro", "registros").into()), Some(duration_text(total).into()), HR_W_VALUE - 4.0, rows);
    }
    list.into_any_element()
}

/// Una fila: tocarla abre «Editar horas».
fn entry_row(app: &SchwarckApp, w: &Work, e: &TimeEntry, ri: usize, n_rows: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let sel = app.selected_ids.contains(&e.id);
    let task: Option<&Task> = w.task(&e.task_id);
    let title = match task {
        Some(t) => format!("{} {}", w.task_key(t), t.title).trim().to_string(),
        None if !e.note.is_empty() => e.note.clone(),
        None => "Sin tarea".into(),
    };
    let extra_note = task.and_then(|t| {
        let n = e.note.trim();
        (!n.is_empty() && !n.eq_ignore_ascii_case(title.trim()) && !n.eq_ignore_ascii_case(t.title.trim())).then(|| n.to_string())
    });
    let desc: Vec<String> = [Some(w.project_name(&e.project_id)), extra_note].into_iter().flatten().filter(|s| !s.is_empty()).collect();
    let id_sel = e.id.clone();
    let (label, tone) = if w.billed_doc_of(&e.invoice_id).is_some() {
        ("Facturada", Tone::Success)
    } else if e.billable {
        ("Por facturar", Tone::Warning)
    } else {
        ("No facturable", Tone::Default)
    };
    let cells = vec![
        list_select_cell(ElementId::Name(format!("hr-chk-{}", e.id).into()), sel, crate::shared::cb0(cx, move |this, _w, cx| this.toggle_select_id(&id_sel, cx)), p),
        list_cell(None, false)
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title))
                    .when(!desc.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(desc.join(" · ")))),
            )
            .into_any_element(),
        list_cell(Some(HR_W_STATE), false).child(hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p)).into_any_element(),
        list_cell(Some(HR_W_TIME), true).text_sm().text_color(p.fg).child(duration_text(w.entry_minutes(e))).into_any_element(),
        list_cell(Some(HR_W_VALUE), true).text_sm().text_color(p.muted).child(money(w.entry_value(e), &w.entry_currency(e))).into_any_element(),
    ];
    let id_open = e.id.clone();
    data_grid_row_at(ri, n_rows, ElementId::Name(format!("hr-row-{}", e.id).into()), sel, cells, p)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _ev, window, cx| this.open_hours_form(Some(&id_open), None, None, window, cx)))
        .into_any_element()
}

/// La `ActionBar` de Horas: Facturables, No facturables, Exportar CSV y Borrar (apagadas si no
/// hay nada a lo que aplicarlas; lo que ya está en una factura no cambia).
pub fn action_bar(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    let w = app.work();
    let picked: Vec<&TimeEntry> = w.time.iter().filter(|e| app.selected_ids.contains(&e.id) && !e.running).collect();
    if picked.is_empty() {
        return None;
    }
    let free: Vec<&&TimeEntry> = picked.iter().filter(|e| w.billed_doc_of(&e.invoice_id).is_none()).collect();
    let actions: [(&'static str, IconName, &str, bool, bool); 4] = [
        ("billable", IconName::CircleCheck, "Facturables", false, free.iter().any(|e| !e.billable)),
        ("nobill", IconName::CircleXmark, "No facturables", false, free.iter().any(|e| e.billable)),
        ("csv", IconName::ArrowDownToLine, "Exportar CSV", false, true),
        ("delete", IconName::TrashBin, "Borrar", true, !free.is_empty()),
    ];
    let els: Vec<AnyElement> = actions
        .into_iter()
        .map(|(id, ico, label, danger, enabled)| {
            let btn = action_bar_button(ElementId::Name(format!("hrb-{id}").into()), ico, label, danger, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            if enabled {
                btn.on_click(cx.listener(move |this, _ev, _w, cx| this.hours_bulk(id, cx))).into_any_element()
            } else {
                btn.opacity(0.5).cursor_default().hover(|s| s.bg(gpui::transparent_black())).into_any_element()
            }
        })
        .collect();
    let clear = action_bar_clear("hrb-clear", p)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.selected_ids.clear();
            cx.notify();
        }))
        .into_any_element();
    Some(floating_action_bar(app.action_bar_seq, picked.len(), els, clear, p).into_any_element())
}

/* ── El formulario ─────────────────────────────────────────────────────── */

pub fn render_hours_form(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let backdrop = div()
        .id("hours-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))
        .flex()
        .items_center()
        .justify_center();
    let Some(form) = app.hours_form.as_ref() else {
        return backdrop;
    };
    let w = app.work();
    let editing = form.entry_id.is_some();
    let today = today_iso();
    let yesterday = add_days_iso(&today, -1);
    let col_w = 300.0;

    // «Día»: el campo con su calendario y, debajo, «Hoy» y «Ayer».
    let date_open = form.open.as_deref() == Some("date");
    let shown = format_date_es(&form.date);
    let trigger = hero_date_trigger("hf-date", shown.clone().unwrap_or_else(|| "dd/mm/aaaa".to_string()), shown.is_none(), date_open, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.hours_form_toggle("date", cx)));
    let mut date_wrap = div().relative().w_full().child(trigger);
    if date_open {
        let (y, m) = form.cal;
        let local_today = forms::local_today();
        let mut cells: Vec<AnyElement> = Vec::new();
        for (i, d) in calendar_month_days(y, m).into_iter().enumerate() {
            let iso = d.iso();
            let mut cell = hero_calendar_cell(ElementId::Name(format!("hf-cal-{i}").into()), d, iso == form.date, iso == local_today, p);
            if !d.outside {
                cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| this.hours_form_date(&iso, cx)));
            }
            cells.push(cell.into_any_element());
        }
        let prev = hero_calendar_nav("hf-cal-prev", true, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if let Some(f) = this.hours_form.as_mut() {
                    f.cal = step_month(f.cal.0, f.cal.1, -1);
                }
                cx.notify();
            }))
            .into_any_element();
        let next = hero_calendar_nav("hf-cal-next", false, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if let Some(f) = this.hours_form.as_mut() {
                    f.cal = step_month(f.cal.0, f.cal.1, 1);
                }
                cx.notify();
            }))
            .into_any_element();
        date_wrap = date_wrap.child(hero_date_popover(form.seq, col_w, hero_calendar(y, m, prev, next, cells, p).into_any_element(), 47, p));
    }
    let mut quick_days = div().flex().gap(px(6.0));
    for (d, label) in [(today.clone(), "Hoy"), (yesterday.clone(), "Ayer")] {
        let on = form.date == d;
        quick_days = quick_days.child(
            button(ElementId::Name(format!("hf-day-{label}").into()), label, if on { BtnVariant::Secondary } else { BtnVariant::Ghost }, BtnSize::Sm, None, None, false, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.hours_form_date(&d, cx))),
        );
    }
    let day = div().flex().flex_col().gap(px(6.0)).child(hero_text_field(Some("Día".into()), false, None, None, date_wrap, p)).child(quick_days);

    // «Proyecto».
    let mut projects: Vec<(String, String, Option<String>)> = vec![("_none".into(), "Sin proyecto".into(), None)];
    projects.extend(w.projects.iter().map(|pr| (pr.id.clone(), if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() }, None)));
    let project_value = if form.project_id.is_empty() { "_none".to_string() } else { form.project_id.clone() };
    let project = select_field(
        "hf-project",
        Some("Proyecto"),
        &project_value,
        &projects,
        form.open.as_deref() == Some("project"),
        col_w,
        47,
        form.seq,
        |this, cx| this.hours_form_toggle("project", cx),
        |this, v, _w, cx| this.hours_form_project(&v, cx),
        p,
        cx,
    );

    // Las tareas, cada una con su tiempo.
    let mut options: Vec<(String, String, Option<String>)> = task_options(&w, &form.project_id).into_iter().map(|(k, l)| (k, l, None)).collect();
    options.push((NEW_TASK.into(), "+ Nueva tarea…".into(), Some("Se crea al guardar".into())));
    let many = form.lines.len() > 1;
    let mut lines = div().w_full().flex().flex_col().gap_token(Space::M);
    for (i, l) in form.lines.iter().enumerate() {
        let minutes = parse_duration(&l.dur.read(cx).value()).filter(|m| *m > 0.0);
        let key = l.key;
        let open_key = format!("task-{key}");
        let mut head = div()
            .flex()
            .items_center()
            .gap_token(Space::S)
            .child(div().flex_1().child(eyebrow(&if many { format!("Tarea {}", i + 1) } else { "Tarea".to_string() }, p)))
            .children(minutes.map(|m| div().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(duration_text(m))));
        if many {
            head = head.child(
                icon_button(ElementId::Name(format!("hf-rm-{key}").into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.hours_form_remove_line(key, cx))),
            );
        }
        let open_toggle = open_key.clone();
        let task = select_field(
            &format!("hf-task-{key}"),
            None,
            &l.task_id,
            &options,
            form.open.as_deref() == Some(open_key.as_str()),
            294.0,
            47,
            form.seq,
            move |this, cx| this.hours_form_toggle(&open_toggle, cx),
            move |this, v, window, cx| this.hours_form_line_task(key, &v, window, cx),
            p,
            cx,
        );
        let is_new = l.task_id == NEW_TASK;
        let second = if is_new { crate::shared::input_box(app, &l.title, false, p) } else { crate::shared::input_box(app, &l.note, false, p) };
        let mut section = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_token(Space::M)
            .rounded_token(Radius::Card)
            .bg(p.surface_secondary)
            .p_token(Space::M)
            .child(head)
            .child(div().w_full().grid().grid_cols(2).gap_token(Space::M).child(task).child(second));
        if is_new {
            section = section.child(crate::shared::input_box(app, &l.note, false, p));
        }
        let invalid = form.error.is_some() && minutes.is_none();
        let mut quick = div().flex().flex_wrap().items_center().gap(px(6.0)).child(div().w(px(144.0)).flex_none().child(crate::shared::input_box(app, &l.dur, invalid, p)));
        for m in QUICK {
            let on = minutes == Some(m);
            quick = quick.child(
                button(
                    ElementId::Name(format!("hf-q-{key}-{m}").into()),
                    duration_text(m),
                    if on { BtnVariant::Secondary } else { BtnVariant::Ghost },
                    BtnSize::Sm,
                    None,
                    None,
                    false,
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, window, cx| this.hours_form_quick(key, m, window, cx))),
            );
        }
        lines = lines.child(section.child(quick));
    }
    if !editing {
        lines = lines.child(
            div().self_start().child(
                button("hf-add-line", "Añadir otra tarea", BtnVariant::Tertiary, BtnSize::Sm, Some(IconName::Plus), None, false, false, p)
                    .on_click(cx.listener(|this, _ev, window, cx| this.hours_form_add_line(window, cx))),
            ),
        );
    }

    // «Facturable», «La tarea nueva ya está hecha» y la tarifa propia.
    let billable = switch_field("hf-billable", "Facturable", None, form.billable, SwitchSize::Md, SwitchIcons::default(), form.switch_seq, p).on_click(
        cx.listener(|this, _ev, _w, cx| {
            if let Some(f) = this.hours_form.as_mut() {
                f.billable = !f.billable;
                f.switch_seq += 1;
            }
            cx.notify();
        }),
    );
    let mut extras = div().w_full().flex().flex_wrap().items_end().gap_x(px(24.0)).gap_y(px(12.0)).child(billable);
    if form.lines.iter().any(|l| l.task_id == NEW_TASK) {
        extras = extras.child(
            switch_field("hf-done-new", "La tarea nueva ya está hecha", None, form.done_new, SwitchSize::Md, SwitchIcons::default(), form.switch_seq, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    if let Some(f) = this.hours_form.as_mut() {
                        f.done_new = !f.done_new;
                        f.switch_seq += 1;
                    }
                    cx.notify();
                })),
        );
    }
    extras = extras.child(div().w(px(224.0)).child(hero_text_field(
        Some(format!("Tarifa propia ({})", w.currency).into()),
        false,
        Some("0: la de la tarea, el proyecto o Ajustes.".into()),
        None,
        crate::shared::input_box(app, &form.rate, false, p),
        p,
    )));

    // Una hora que ya está en una factura se puede corregir, pero la factura no cambia sola.
    let billed_in = form
        .entry_id
        .as_deref()
        .and_then(|id| w.time.iter().find(|e| e.id == id))
        .and_then(|e| w.billed_doc_of(&e.invoice_id))
        .map(|d| if d.number.is_empty() { "un borrador".to_string() } else { d.number.clone() });
    let mut body = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::L)
        .when_some(billed_in, |d, num| {
            d.child(hero_alert(
                Tone::Warning,
                format!("Ya está en la factura {num}"),
                Some("Si cambias el tiempo o la tarifa, la factura sigue igual: corrígela aparte si hace falta.".into()),
                None,
                p,
            ))
        })
        .child(div().w_full().grid().grid_cols(2).gap_token(Space::L).child(day).child(project))
        .child(lines)
        .child(extras);
    if let Some(err) = form.error.clone() {
        body = body.child(div().text_sm().text_color(p.danger).child(err));
    }
    let body = scroll_shadow("hf-body-ss", div()
        .id(ElementId::Name(format!("hf-body-{}", form.seq).into()))
        .mt(px(8.0))
        .mx(px(-3.0))
        .max_h(px((vh * 0.68).max(240.0)))
        .overflow_y_scroll()
        .child(body.px(px(7.0)).py(px(7.0))), ScrollAxis::Vertical, p.overlay);

    let total: f64 = form.lines.iter().filter_map(|l| parse_duration(&l.dur.read(cx).value())).sum();
    let submit = if editing {
        "Guardar".to_string()
    } else if total > 0.0 {
        format!("Registrar {}", duration_text(total))
    } else {
        "Registrar".to_string()
    };
    let mut footer = div().mt(px(20.0)).flex().flex_wrap().items_center().gap_token(Space::S);
    if !editing {
        footer = footer.child(
            button("hf-timer", "Cronometrar", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Play), None, false, false, p)
                .on_click(cx.listener(|this, _ev, window, cx| this.hours_form_timer(window, cx))),
        );
    }
    footer = footer
        .child(div().flex_1())
        .child(hero_button("hf-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx))))
        .child(hero_button("hf-submit", submit, BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, window, cx| this.submit_hours_form(window, cx))));

    let card = div()
        .relative()
        .w(px(680.0))
        .rounded_token(Radius::Panel)
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p_token(Space::Xl)
        .occlude()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _ev, _w, cx| {
                cx.stop_propagation();
                if let Some(f) = this.hours_form.as_mut()
                    && f.open.is_some()
                {
                    f.open = None;
                    cx.notify();
                }
            }),
        )
        .flex()
        .flex_col()
        .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(if editing { "Editar horas" } else { "Registrar horas" }))
        .child(body)
        .child(footer)
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("hf-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_modal(cx)))));
    backdrop.child(animate_modal_enter(ElementId::Name(format!("hf-anim-{}", form.seq).into()), card))
}

/* ── Lo que se hace ────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// «Iniciar» del temporizador: con la tarea elegida (y su proyecto) o el proyecto, y la nota.
    /// Copia el resumen de la semana (0: esta, -7: la pasada) del espacio que se ve.
    pub fn copy_week_report(&mut self, offset_days: i64, cx: &mut Context<Self>) {
        let monday = add_days_iso(&week_start(&today_iso()), offset_days);
        let scope = self.current_space().map(|s| if s.key.is_empty() { s.name.clone() } else { s.key.clone() }).unwrap_or_default();
        let text = week_report(&self.work(), &monday, &scope);
        self.copy_text_toast(text, format!("Copiaste las horas {}", week_range(&monday)), cx);
    }

    /// «Parar y corregir» de un temporizador olvidado: lo guarda y abre su registro para ajustar
    /// el tiempo (o borrarlo) antes de que cuente en una factura.
    pub fn stop_and_fix_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.timer_stop() {
            crate::TimerStop::Saved(e) => {
                self.open_hours_form(Some(&e.id), None, None, window, cx);
                self.push_toast("Guardado. Corrige el tiempo y vuelve a guardar", Tone::Default, cx);
            }
            _ => self.push_toast("Menos de un minuto: no se guardó.", Tone::Default, cx),
        }
    }

    /// «Copiar horas del mes»: `offset_months` 0 = este mes, -1 = el anterior.
    pub fn copy_month_report(&mut self, offset_months: i32, cx: &mut Context<Self>) {
        let today = chrono::NaiveDate::parse_from_str(&today_iso(), "%Y-%m-%d").unwrap_or_default();
        let total = today.year() * 12 + today.month0() as i32 + offset_months;
        let day = chrono::NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).unwrap_or(today);
        let scope = self.current_space().map(|s| if s.key.is_empty() { s.name.clone() } else { s.key.clone() }).unwrap_or_default();
        let text = month_report(&self.work(), &day.format("%Y-%m-%d").to_string(), &scope);
        self.copy_text_toast(text, format!("Copiaste las horas {}", month_range(offset_months)), cx);
    }

    pub fn hours_start_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note: String = self.hours_note.read(cx).value().trim().chars().take(200).collect();
        let task = (self.hours_t_task != "_none").then(|| self.hours_t_task.clone()).unwrap_or_default();
        let project = self
            .snapshot
            .tasks
            .iter()
            .find(|t| !task.is_empty() && t.id == task)
            .map(|t| t.project_id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| self.hours_t_project.clone());
        self.timer_start(&project, &task, &note, cx);
        self.hours_note.update(cx, |s, cx| s.set_value("", window, cx));
    }

    /// Abre «Registrar horas» (nuevo, o desde una tarea o un proyecto) o «Editar horas».
    pub fn open_hours_form(&mut self, entry_id: Option<&str>, task_id: Option<&str>, project_id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let today = today_iso();
        let entry = entry_id.and_then(|id| self.snapshot.time_entries.iter().find(|e| e.id == id)).cloned();
        let from_task = task_id.and_then(|id| self.snapshot.tasks.iter().find(|t| t.id == id)).cloned();
        let (project, date, task, minutes, note, billable, rate) = match &entry {
            Some(e) => (
                e.project_id.clone(),
                if e.date.is_empty() { today.clone() } else { e.date.clone() },
                if e.task_id.is_empty() { "_none".to_string() } else { e.task_id.clone() },
                e.minutes,
                e.note.clone(),
                e.billable,
                e.rate.unwrap_or(0.0),
            ),
            None => (
                from_task.as_ref().map(|t| t.project_id.clone()).filter(|p| !p.is_empty()).or_else(|| project_id.map(String::from)).unwrap_or_default(),
                today.clone(),
                from_task.as_ref().map_or_else(|| "_none".to_string(), |t| t.id.clone()),
                0.0,
                String::new(),
                true,
                0.0,
            ),
        };
        let line = new_line(1, &task, minutes, &note, window, cx);
        let rate_in = field_input("", window, cx);
        rate_in.update(cx, |s, cx| s.set_value(if rate > 0.0 { forms::amount_text_es(rate) } else { "0".to_string() }, window, cx));
        if entry.is_none() && from_task.is_none() {
            line.dur.update(cx, |s, cx| s.focus(window, cx));
        }
        self.modal_seq += 1;
        self.hours_form = Some(HoursForm {
            entry_id: entry.map(|e| e.id),
            from_task: from_task.is_some(),
            project_id: project,
            cal: forms::iso_year_month(&date).unwrap_or((2026, 12)),
            date,
            lines: vec![line],
            billable,
            done_new: false,
            rate: rate_in,
            error: None,
            seq: self.modal_seq,
            open: None,
            next_key: 2,
            switch_seq: 0,
        });
        self.active_modal = Some(ModalKind::HoursEntry);
        cx.notify();
    }

    fn hours_form_toggle(&mut self, which: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.hours_form.as_mut() {
            let next = (f.open.as_deref() != Some(which)).then(|| which.to_string());
            if next.as_deref() == Some("date") {
                f.cal = forms::iso_year_month(&f.date).unwrap_or(f.cal);
            }
            f.open = next;
        }
        cx.notify();
    }

    fn hours_form_date(&mut self, iso: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.hours_form.as_mut() {
            f.date = iso.to_string();
            f.open = None;
        }
        cx.notify();
    }

    /// Cambiar de proyecto suelta las tareas elegidas (salvo las nuevas).
    fn hours_form_project(&mut self, value: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.hours_form.as_mut() {
            f.project_id = if value == "_none" { String::new() } else { value.to_string() };
            for l in &mut f.lines {
                if l.task_id != NEW_TASK {
                    l.task_id = "_none".into();
                }
            }
            f.open = None;
            f.error = None;
        }
        cx.notify();
    }

    fn hours_form_line_task(&mut self, key: u64, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut focus = None;
        if let Some(f) = self.hours_form.as_mut() {
            if let Some(l) = f.lines.iter_mut().find(|l| l.key == key) {
                l.task_id = value.to_string();
                if value == NEW_TASK {
                    focus = Some(l.title.clone());
                }
            }
            f.open = None;
            f.error = None;
        }
        if let Some(st) = focus {
            st.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    fn hours_form_quick(&mut self, key: u64, minutes: f64, window: &mut Window, cx: &mut Context<Self>) {
        let st = self.hours_form.as_ref().and_then(|f| f.lines.iter().find(|l| l.key == key)).map(|l| l.dur.clone());
        if let Some(st) = st {
            st.update(cx, |s, cx| s.set_value(duration_text(minutes), window, cx));
        }
        if let Some(f) = self.hours_form.as_mut() {
            f.error = None;
        }
        cx.notify();
    }

    fn hours_form_add_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.hours_form.as_ref().map(|f| f.next_key) else { return };
        let line = new_line(key, "_none", 0.0, "", window, cx);
        if let Some(f) = self.hours_form.as_mut() {
            f.next_key += 1;
            f.lines.push(line);
        }
        cx.notify();
    }

    fn hours_form_remove_line(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(f) = self.hours_form.as_mut()
            && f.lines.len() > 1
        {
            f.lines.retain(|l| l.key != key);
        }
        cx.notify();
    }

    fn hours_form_values(&self, cx: &gpui::App) -> Vec<LineValues> {
        self.hours_form
            .as_ref()
            .map(|f| {
                f.lines
                    .iter()
                    .map(|l| LineValues {
                        task: l.task_id.clone(),
                        title: l.title.read(cx).value().trim().chars().take(200).collect(),
                        minutes: parse_duration(&l.dur.read(cx).value()).filter(|m| *m > 0.0),
                        note: l.note.read(cx).value().trim().chars().take(300).collect(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `resolveTask`: la tarea elegida, o la nueva (se crea ahora, en curso o hecha).
    fn hours_resolve_task(&mut self, line: &LineValues, project: &str, done_new: bool) -> String {
        if line.task == NEW_TASK {
            if line.title.is_empty() {
                return String::new();
            }
            let mut t = self.work().new_task(project, "todo", "");
            t.title = line.title.clone();
            t.status = if done_new { "done" } else { "doing" }.into();
            return match self.db.save_task(t) {
                Ok(saved) => {
                    self.refresh_data();
                    saved.id
                }
                Err(_) => String::new(),
            };
        }
        if line.task == "_none" { String::new() } else { line.task.clone() }
    }

    fn task_project(&self, task_id: &str) -> Option<String> {
        self.snapshot.tasks.iter().find(|t| !task_id.is_empty() && t.id == task_id).map(|t| t.project_id.clone()).filter(|p| !p.is_empty())
    }

    /// `onSubmit`: cada línea con tiempo es un registro (la primera, al editar, es el de siempre).
    pub fn submit_hours_form(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let lines = self.hours_form_values(cx);
        let Some((entry_id, project, date, billable, done_new, rate)) = self.hours_form.as_ref().map(|f| {
            let rate = forms::parse_amount_es(&f.rate.read(cx).value()).unwrap_or(0.0);
            (f.entry_id.clone(), f.project_id.clone(), f.date.clone(), f.billable, f.done_new, rate)
        }) else {
            return;
        };
        if let Some(why) = form_error(&lines) {
            if let Some(f) = self.hours_form.as_mut() {
                f.error = Some(why.to_string());
            }
            cx.notify();
            return;
        }
        let mut saved: Vec<f64> = Vec::new();
        for (i, l) in lines.iter().filter(|l| l.minutes.is_some()).enumerate() {
            let task_id = self.hours_resolve_task(l, &project, done_new);
            let base = if i == 0 { entry_id.as_deref().and_then(|id| self.snapshot.time_entries.iter().find(|e| e.id == id)).cloned() } else { None };
            let mut e = base.unwrap_or_else(|| schwarck_core::work::new_entry("", "", "", 0.0, ""));
            e.project_id = self.task_project(&task_id).unwrap_or_else(|| project.clone());
            e.task_id = task_id;
            e.date = date.clone();
            e.minutes = l.minutes.unwrap_or(0.0);
            e.note = l.note.clone();
            e.billable = billable;
            e.rate = (rate > 0.0).then_some(rate);
            saved.push(e.minutes);
            if let Err(err) = self.db.save_time_entry(e) {
                self.push_toast(format!("No se pudo guardar: {err}"), Tone::Danger, cx);
                self.refresh_data();
                return;
            }
        }
        self.refresh_data();
        self.close_modal(cx);
        self.push_toast(saved_toast(entry_id.is_some(), &saved), Tone::Success, cx);
    }

    /// «Cronometrar»: arranca el temporizador con la primera tarea (y su nota) en vez de apuntar
    /// un tiempo.
    fn hours_form_timer(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let lines = self.hours_form_values(cx);
        let Some((project, done_new)) = self.hours_form.as_ref().map(|f| (f.project_id.clone(), f.done_new)) else { return };
        if lines.iter().any(|l| l.task == NEW_TASK && l.title.is_empty()) {
            if let Some(f) = self.hours_form.as_mut() {
                f.error = Some("Ponle un nombre a la tarea nueva.".into());
            }
            cx.notify();
            return;
        }
        let Some(first) = lines.first() else { return };
        let task_id = self.hours_resolve_task(first, &project, done_new);
        let project = self.task_project(&task_id).unwrap_or(project);
        self.timer_start(&project, &task_id, &first.note, cx);
        self.close_modal(cx);
        self.push_toast("Temporizador en marcha", Tone::Success, cx);
    }

    /// Lo de la barra: Facturables / No facturables, Exportar CSV y Borrar.
    pub fn hours_bulk(&mut self, action: &str, cx: &mut Context<Self>) {
        let (picked, free): (Vec<TimeEntry>, Vec<TimeEntry>) = {
            let w = self.work();
            let picked: Vec<TimeEntry> = w.time.iter().filter(|e| self.selected_ids.contains(&e.id) && !e.running).cloned().collect();
            let free = picked.iter().filter(|e| w.billed_doc_of(&e.invoice_id).is_none()).cloned().collect();
            (picked, free)
        };
        match action {
            "billable" | "nobill" => {
                let want = action == "billable";
                let free_len = free.len();
                let list: Vec<TimeEntry> = free.into_iter().filter(|e| e.billable != want).collect();
                let n = list.len();
                for mut e in list {
                    e.billable = want;
                    let _ = self.db.save_time_entry(e);
                }
                self.refresh_data();
                let note = if picked.len() > free_len { " (las facturadas no cambian)" } else { "" };
                self.push_toast(format!("{n} {}{note}", if want { "ahora cuentan para facturar" } else { "ya no se facturan" }), Tone::Default, cx);
            }
            "csv" => {
                let rows = {
                    let w = self.work();
                    let mut rows: Vec<Vec<String>> = vec![
                        ["Fecha", "Tarea", "Proyecto", "Nota", "Minutos", "Horas", "Valor", "Moneda", "Facturable", "Facturada"].into_iter().map(String::from).collect(),
                    ];
                    for e in &picked {
                        let m = w.entry_minutes(e);
                        rows.push(vec![
                            e.date.clone(),
                            w.task(&e.task_id).map(|t| format!("{} {}", w.task_key(t), t.title)).unwrap_or_default(),
                            w.project_name(&e.project_id),
                            e.note.clone(),
                            js_number(m),
                            format!("{:.2}", m / 60.0).replace('.', ","),
                            js_number(w.entry_value(e)),
                            w.entry_currency(e),
                            if e.billable { "Sí" } else { "No" }.to_string(),
                            w.billed_doc_of(&e.invoice_id).map(|d| d.number.clone()).unwrap_or_default(),
                        ]);
                    }
                    rows
                };
                let dir = schwarck_core::downloads_dir();
                let stem = format!("horas-{}", today_iso());
                let mut path = dir.join(format!("{stem}.csv"));
                let mut n = 1;
                while path.exists() {
                    path = dir.join(format!("{stem} ({n}).csv"));
                    n += 1;
                }
                match std::fs::write(&path, csv_text(&rows)) {
                    Ok(()) => {
                        self.keep_export("export", &path, None, cx);
                        self.push_toast(format!("{} en el archivo", picked.len()), Tone::Default, cx);
                    }
                    Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
                }
            }
            "delete" => {
                let n = free.len();
                self.request_delete(
                    ConfirmDelete {
                        table: "crm_time_entries",
                        ids: free.into_iter().map(|e| e.id).collect(),
                        heading: if n == 1 { "¿Borrar este registro?".into() } else { format!("¿Borrar {n} registros?") },
                        message: if picked.len() > n { "Los que ya están en una factura no se borran.".into() } else { "Sus horas dejan de contar.".into() },
                        close_editor: false,
                    },
                    cx,
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::models::{Customer, DocRecord, Project};

    fn entry(id: &str, date: &str, minutes: f64) -> TimeEntry {
        TimeEntry { id: id.into(), date: date.into(), minutes, project_id: "p1".into(), ..Default::default() }
    }

    #[test]
    fn weeks_start_on_monday() {
        assert_eq!(week_start("2026-12-09"), "2026-12-07");
        assert_eq!(week_start("2026-12-07"), "2026-12-07");
        assert_eq!(week_start("2026-12-06"), "2026-11-30");
    }

    #[test]
    fn data_groups_days_and_sums_like_horas_jsx() {
        let projects = vec![Project { id: "p1".into(), name: "Web".into(), code: "WEB".into(), rate: 20.0, ..Default::default() }];
        let mut no_bill = entry("c", "2026-12-08", 30.0);
        no_bill.billable = false;
        let mut running = entry("r", "2026-12-09", 0.0);
        running.running = true;
        let time = vec![entry("a", "2026-12-09", 60.0), entry("b", "2026-11-30", 90.0), no_bill, running];
        let tasks: Vec<Task> = Vec::new();
        let docs: Vec<DocRecord> = Vec::new();
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, &tasks, &time, &docs, &customers, &Default::default());
        let d = hours_data(&w, "2026-12-09", "all");
        assert_eq!((d.today, d.week, d.month), (60.0, 90.0, 90.0));
        assert_eq!(d.unbilled_minutes, 150.0);
        assert_eq!(d.unbilled_value, 50.0);
        assert_eq!(d.days.iter().map(|(day, list)| (day.as_str(), list.len())).collect::<Vec<_>>(), [("2026-12-09", 1), ("2026-12-08", 1), ("2026-11-30", 1)]);
        // «Por facturar» deja fuera la que no es facturable; nada está en una factura.
        let u = hours_data(&w, "2026-12-09", "unbilled");
        assert_eq!(u.days.iter().map(|(_, list)| list.len()).sum::<usize>(), 2);
        assert_eq!(u.unbilled_minutes, 150.0);
        assert!(hours_data(&w, "2026-12-09", "billed").days.is_empty());
        let one = hours_data_n(&w, "2026-12-09", "all", 1);
        assert_eq!(one.days.len(), 1);
        assert_eq!(one.more, d.days.len() > 1);
        assert!(!d.more);
        assert_eq!(day_title("2026-12-09", "2026-12-09"), "Hoy");
        assert_eq!(day_title("2026-12-08", "2026-12-09"), "Ayer");
    }

    #[test]
    fn a_long_or_old_timer_looks_forgotten() {
        assert!(!forgotten_timer(120.0, "2026-12-11", "2026-12-11"));
        assert!(forgotten_timer(480.0, "2026-12-11", "2026-12-11"));
        assert!(forgotten_timer(90.0, "2026-12-10", "2026-12-11"), "de ayer y con más de una hora");
        assert!(!forgotten_timer(20.0, "2026-12-10", "2026-12-11"), "empezado justo antes de medianoche");
    }

    #[test]
    fn week_report_groups_by_project_task_and_day() {
        let projects = vec![Project { id: "p1".into(), name: "Web".into(), code: "WEB".into(), ..Default::default() }, Project { id: "p2".into(), name: "Ads".into(), code: "ADS".into(), ..Default::default() }];
        let tasks = vec![Task { id: "t1".into(), project_id: "p1".into(), title: "Portada".into(), num: 3, ..Default::default() }];
        let mut a = entry("a", "2026-12-07", 60.0);
        a.task_id = "t1".into();
        a.note = "Hero".into();
        let mut b = entry("b", "2026-12-08", 30.0);
        b.task_id = "t1".into();
        b.note = "Hero".into();
        let mut c = entry("c", "2026-12-09", 120.0);
        c.project_id = "p2".into();
        let old = entry("d", "2026-12-06", 45.0);
        let time = vec![a, b, c, old];
        let docs: Vec<DocRecord> = Vec::new();
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, &tasks, &time, &docs, &customers, &Default::default());
        let r = week_report(&w, "2026-12-07", "GTC");
        let lines: Vec<&str> = r.lines().collect();
        assert_eq!(lines[0], "Horas del 7 al 13 de diciembre de 2026 · GTC: 3 h 30 min");
        assert_eq!(lines[2], "Ads — 2 h");
        assert_eq!(lines[3], "- Sin tarea: 2 h");
        assert_eq!(lines[5], "Web — 1 h 30 min");
        assert!(lines[6].ends_with("Portada: 1 h 30 min (Hero)"), "{}", lines[6]);
        assert_eq!(lines.last().copied(), Some("Por día: lun 1 h · mar 30 min · mié 2 h"));
        assert!(week_report(&w, "2026-11-30", "").starts_with("Horas del 30 de noviembre al 6 de diciembre de 2026: 45 min"));
        assert!(week_report(&w, "2026-11-23", "").ends_with("Sin horas registradas."));
        // El mes: todo diciembre (sin la entrada de noviembre), con semanas recortadas al mes.
        let m = month_report(&w, "2026-12-15", "GTC");
        assert!(m.starts_with("Horas de diciembre de 2026 · GTC: 4 h 15 min"), "{m}");
        assert_eq!(m.lines().last(), Some("Por semana: 1–6 dic 45 min · 7–13 dic 3 h 30 min"));
        assert!(month_report(&w, "2026-11-02", "").ends_with("Sin horas registradas."));
    }

    #[test]
    fn form_rules_and_toasts_match_entry_form() {
        let line = |task: &str, title: &str, minutes: Option<f64>, note: &str| LineValues { task: task.into(), title: title.into(), minutes, note: note.into() };
        assert_eq!(form_error(&[line(NEW_TASK, "", Some(30.0), "")]), Some("Ponle un nombre a la tarea nueva."));
        assert_eq!(form_error(&[line("_none", "", None, "")]), Some("Escribe cuánto tiempo: «1:30», «90 min», «2 h» o «1,5», o toca un atajo."));
        assert_eq!(form_error(&[line("_none", "", Some(30.0), ""), line("t1", "", None, "")]), Some("A una de las tareas le falta su tiempo."));
        assert_eq!(form_error(&[line("_none", "", Some(30.0), ""), line("_none", "", None, "")]), None);
        assert_eq!(saved_toast(true, &[30.0]), "Horas guardadas");
        assert_eq!(saved_toast(false, &[90.0]), "Registradas 1 h 30 min");
        assert_eq!(saved_toast(false, &[30.0, 60.0]), "Registradas 1 h 30 min en 2 tareas");
    }
}
