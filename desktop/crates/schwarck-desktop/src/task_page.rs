//! La ficha de una tarea (`src/ui/negocio/screens/Tarea.jsx`): arriba, de dónde viene, el
//! temporizador y «Marcar hecha»; el título grande escrito en el sitio; sus estados como pasos que
//! se tocan; a la izquierda la descripción con formato, el checklist, las subtareas y la
//! conversación; a la derecha lo que la define (proyecto, prioridad, fechas, valor y tarifa), su
//! tiempo y «Más». Cada cambio se guarda solo, como en la web.

use crate::customers::{eyebrow, hover_underline};
use crate::projects::{StepTarget, stepper};
use crate::richtext::rich_text;
use crate::tasks::{progress_track, title_of};
use crate::{ConfirmDelete, SchwarckApp, Section, forms, markdown};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, relative,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::editor::uid;
use schwarck_core::models::{Task, TaskCheck, TaskComment, TimeEntry, activity_when_es, money, now_iso, short_date_es};
use schwarck_core::work::{TASK_ORDER, duration_text, is_fixed, task_status_label};
use schwarck_ui::*;

/// `maxLength` de cada campo de la ficha.
const TITLE_MAX: usize = 200;
const DESC_MAX: usize = 8000;
const CHECK_MAX: usize = 300;
const COMMENT_MAX: usize = 4000;

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Los campos de texto de la ficha (uno por cosa, como los `useState` de `Tarea`).
pub struct TaskInputs {
    pub title: Entity<InputState>,
    pub check: Entity<InputState>,
    pub comment: Entity<TextareaState>,
    pub desc: Entity<TextareaState>,
    pub value: Entity<InputState>,
    pub rate: Entity<InputState>,
    /// La tarea cuyos datos están cargados (`key={t.id}`).
    pub loaded: Option<String>,
}

impl TaskInputs {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("¿Qué hay que hacer?"));
        let check = cx.new(|cx| InputState::new(window, cx).placeholder("Añadir un punto…"));
        let value = cx.new(|cx| InputState::new(window, cx));
        let rate = cx.new(|cx| InputState::new(window, cx));
        let comment = cx.new(|cx| TextareaState::new(window, cx).rows(2).placeholder("Escribe un comentario…"));
        let desc = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(7)
                .placeholder("Qué hay que hacer, cómo y para qué. Escribe la clave de otra tarea (WEB-3) o [[una página]] para enlazarla.")
        });
        // El título se guarda al escribir (`onChange={(x) => save({ title: x })}`).
        cx.subscribe_in(&title, window, |this, st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let typed = st.read(cx).value().to_string();
                let text = if typed.chars().count() > TITLE_MAX {
                    let short = cut(&typed, TITLE_MAX);
                    st.update(cx, |s, cx| s.set_value(short.clone(), window, cx));
                    short
                } else {
                    typed
                };
                if let Some(id) = this.task_page.clone() {
                    this.save_task_with(&id, cx, |t| t.title = text);
                }
            }
            _ => cx.notify(),
        })
        .detach();
        // Intro añade el punto al checklist.
        cx.subscribe_in(&check, window, |this, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.task_add_check(window, cx),
            _ => cx.notify(),
        })
        .detach();
        // `AmountField`: el número se toma al salir del campo o con Intro.
        for (st, is_rate) in [(&value, false), (&rate, true)] {
            cx.subscribe_in(st, window, move |this, _st, ev: &InputEvent, window, cx| match ev {
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.task_save_amount(is_rate, window, cx);
                    cx.notify();
                }
                _ => cx.notify(),
            })
            .detach();
        }
        cx.subscribe_in(&comment, window, |_this, _st, _ev: &InputEvent, _window, cx| cx.notify()).detach();
        // La descripción se guarda al escribir (hasta 8000 caracteres).
        cx.subscribe_in(&desc, window, |this, _st, ev: &InputEvent, _window, cx| match ev {
            InputEvent::Change => this.save_task_desc(cx),
            _ => cx.notify(),
        })
        .detach();
        Self { title, check, comment, desc, value, rate, loaded: None }
    }

    /// Campos de una línea (para el anillo de foco).
    pub fn inputs(&self) -> [&Entity<InputState>; 4] {
        [&self.title, &self.check, &self.value, &self.rate]
    }

    pub fn areas(&self) -> [&Entity<TextareaState>; 2] {
        [&self.comment, &self.desc]
    }
}

/* ── Piezas ────────────────────────────────────────────────────────────── */

/// `Link` de HeroUI en la ruta de arriba: `font-medium`, subrayado al pasar.
fn crumb(id: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .min_w(px(0.0))
        .items_center()
        .gap_token(Space::Xs)
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .cursor_pointer()
        .hover(hover_underline(p))
}

fn slash(p: Palette) -> Div {
    div().flex_none().text_color(p.muted).child("/")
}

/// `AmountField` con su etiqueta y su descripción.
fn amount_field(app: &SchwarckApp, st: &Entity<InputState>, label: String, desc: &str, p: Palette) -> Div {
    let focused = app.focused_input == Some(st.entity_id());
    let input = Input::new(st).appearance(false).px_token(Space::M).py_token(Space::S).size_full();
    hero_text_field(Some(label.into()), false, Some(desc.to_string().into()), None, hero_field_group(input.into_any_element(), focused, false, p), p)
}

/// `DateInput`: el campo con su calendario (`key` es el menú abierto: `task-start` / `task-due`).
fn date_field(app: &SchwarckApp, key: &'static str, label: &str, value: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let open = app.active_combobox == Some(key);
    let shown = format_date_es(value);
    let current = value.to_string();
    let trigger = hero_date_trigger(
        ElementId::Name(format!("tk-{key}").into()),
        shown.clone().unwrap_or_else(|| "dd/mm/aaaa".to_string()),
        shown.is_none(),
        open,
        p,
    )
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(cx.listener(move |this, _ev, _w, cx| {
        if this.active_combobox != Some(key) {
            this.task_cal = forms::iso_year_month(&current).unwrap_or_else(|| forms::iso_year_month(&forms::local_today()).unwrap_or((2026, 12)));
        }
        this.toggle_combobox(key, cx);
    }));
    let mut wrap = div().relative().w_full().child(trigger);
    if open {
        let (y, m) = app.task_cal;
        let today = forms::local_today();
        let mut cells: Vec<AnyElement> = Vec::new();
        for (i, d) in calendar_month_days(y, m).into_iter().enumerate() {
            let iso = d.iso();
            let mut cell = hero_calendar_cell(ElementId::Name(format!("tk-{key}-c{i}").into()), d, iso == value, iso == today, p);
            if !d.outside {
                cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| this.task_set_date(key, &iso, cx)));
            }
            cells.push(cell.into_any_element());
        }
        let prev = hero_calendar_nav(ElementId::Name(format!("tk-{key}-prev").into()), true, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.task_cal = step_month(this.task_cal.0, this.task_cal.1, -1);
                cx.notify();
            }))
            .into_any_element();
        let next = hero_calendar_nav(ElementId::Name(format!("tk-{key}-next").into()), false, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.task_cal = step_month(this.task_cal.0, this.task_cal.1, 1);
                cx.notify();
            }))
            .into_any_element();
        let calendar = hero_calendar(y, m, prev, next, cells, p).into_any_element();
        wrap = wrap.child(hero_date_popover(app.combobox_seq, 140.0, calendar, 22, p));
    }
    hero_text_field(Some(label.to_string().into()), false, None, None, wrap, p).into_any_element()
}

/// `ChatMessage`: los comentarios sin autor son «míos» (burbuja a la derecha, `bg-default`); con
/// autor, su avatar y su nombre. Al pasar, «Copiar» y «Quitar el comentario».
fn chat_message(i: usize, c: &TaskComment, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let who = ["author", "by", "name"]
        .iter()
        .find_map(|k| c.extra.get(*k).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from));
    let time = activity_when_es(&c.at);
    let group: SharedString = format!("tkmsg-{i}").into();
    let tool = |id: String, ico: IconName| {
        let hover = p.surface_tertiary;
        div()
            .id(ElementId::Name(id.into()))
            .size(px(28.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(icon(ico, 14.0, p.muted))
    };
    let mut tools = div().flex().items_center().gap(px(2.0)).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0));
    if !c.text.is_empty() {
        let text = c.text.clone();
        tools = tools.child(tool(format!("tkmsg-copy-{i}"), IconName::Copy).on_click(cx.listener(move |this, _ev, _w, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            this.push_toast("Copiado", Tone::Default, cx);
        })));
    }
    tools = tools.child(
        tool(format!("tkmsg-del-{i}"), IconName::TrashBin).on_click(cx.listener(move |this, _ev, _w, cx| this.task_remove_comment(i, cx))),
    );
    let body = markdown::rich_view(&format!("tkmsg-md-{i}"), &c.text, p).text_sm();
    match who {
        None => div()
            .group(group)
            .flex()
            .flex_col()
            .items_end()
            .gap_token(Space::Xs)
            .when(!time.is_empty(), |d| d.child(div().px_token(Space::Xs).text_token(TextStyle::Micro).text_color(p.muted).child(time.clone())))
            .child(div().max_w(relative(0.85)).rounded_token(Radius::Card).rounded_br(px(6.0)).bg(p.surface_tertiary).px_token(Space::L).py(px(10.0)).text_sm().child(body))
            .child(tools.justify_end())
            .into_any_element(),
        Some(name) => {
            let letters: String = name.chars().map(|ch| if ch.is_alphabetic() || ch.is_whitespace() { ch } else { ' ' }).collect();
            div()
                .group(group)
                .flex()
                .gap_token(Space::M)
                .child(div().flex_none().pt(px(2.0)).child(person_avatar(&letters, p)))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .gap_token(Space::Xs)
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_token(Space::S)
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name.clone()))
                                .when(!time.is_empty(), |d| d.child(div().text_token(TextStyle::Micro).text_color(p.muted).child(time.clone()))),
                        )
                        .child(body)
                        .child(tools),
                )
                .into_any_element()
        }
    }
}

/* ── La ficha ──────────────────────────────────────────────────────────── */

pub fn render_task_page(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let w = app.work();
    let Some(t) = w.task(id) else {
        return div()
            .w_full()
            .child(empty_state(
                IconName::ListCheck,
                "Esa tarea ya no existe",
                "",
                Some(
                    hero_button_md("tk-gone", None, "Ver tareas", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.close_task_page(cx)))
                        .into_any_element(),
                ),
                p,
            ))
            .into_any_element();
    };
    let key = w.task_key(t);
    let timing = app.task_timing(&t.id);
    let subs = w.subtasks_of(&t.id);
    let cur = w.task_currency(t);
    let done = t.status == "done";
    let lg = app.view_w >= 1024.0;

    /* De dónde viene y qué se puede hacer con ella */
    let mut nav = div()
        .flex()
        .min_w(px(0.0))
        .items_center()
        .gap(px(6.0))
        .text_sm()
        .text_color(p.muted)
        .child(
            crumb("tk-back", p)
                .flex_none()
                .child(icon(IconName::ArrowLeft, 16.0, p.muted))
                .child("Volver")
                .on_click(cx.listener(|this, _ev, _w, cx| this.close_task_page(cx))),
        );
    if !t.project_id.is_empty() {
        let pid = t.project_id.clone();
        nav = nav.child(slash(p)).child(
            crumb("tk-crumb-project", p)
                .child(div().truncate().child(w.project_name(&t.project_id)))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_project(&pid, cx))),
        );
    }
    if let Some(parent) = w.parent_of(t) {
        let parent_id = parent.id.clone();
        nav = nav.child(slash(p)).child(
            crumb("tk-crumb-parent", p)
                .font_family("Consolas")
                .text_xs()
                .child(w.task_key(parent))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task_page(&parent_id, cx))),
        );
    }
    if !key.trim().is_empty() {
        nav = nav.child(slash(p)).child(div().flex_none().font_family("Consolas").text_xs().text_color(p.fg).child(key.clone()));
    }

    let tid_timer = t.id.clone();
    let timer = group_segment_left(
        "tk-timer",
        Some(if timing { IconName::Pause } else { IconName::Play }),
        Some((if timing { "Parar" } else { "Iniciar temporizador" }).into()),
        BtnVariant::Secondary,
        BtnSize::Sm,
        p,
    )
    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_task_timer(&tid_timer, cx)));
    // «Registrar horas» (`#/horas/nueva?t=<id>`): Horas con el formulario abierto en esta tarea.
    let tid_hours = t.id.clone();
    let hours = group_segment_right("tk-hours", Some(IconName::Clock), Some("Registrar horas".into()), BtnVariant::Secondary, BtnSize::Sm, p)
        .on_click(cx.listener(move |this, _ev, window, cx| {
            this.go_section(Section::Horas, cx);
            this.open_hours_form(None, Some(&tid_hours), None, window, cx);
        }));
    let pair = vec![timer.into_any_element(), button_group_separator(false, p).into_any_element(), hours.into_any_element()];
    let mut actions = div().flex().flex_wrap().items_center().gap_token(Space::S).child(button_group(pair, BtnVariant::Secondary, p));
    if !done {
        let tid_done = t.id.clone();
        actions = actions.child(
            button("tk-done", "Marcar hecha", BtnVariant::Primary, BtnSize::Sm, Some(IconName::CircleCheck), None, false, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.task_mark_done(&tid_done, cx))),
        );
    } else {
        let label = if t.done_at.is_empty() { "Hecha".to_string() } else { format!("Hecha el {}", short_date_es(t.done_at.get(..10).unwrap_or(&t.done_at))) };
        actions = actions.child(hero_chip_sized(label, Tone::Success, ChipVariant::Soft, ChipSize::Md, Some(IconName::CircleCheck), false, p));
    }
    let top = div().w_full().flex().flex_wrap().items_center().justify_between().gap_token(Space::M).child(nav).child(actions);

    let title = crate::shared::title_input(app, &app.task_in.title, done, p);

    /* Sus estados: tocar uno la lleva ahí */
    let status_ix = TASK_ORDER.iter().position(|s| *s == t.status).unwrap_or(0);
    let steps: Vec<(String, Option<String>)> = TASK_ORDER.iter().map(|s| (task_status_label(s).to_string(), None)).collect();
    let estado = panel(
        "Estado",
        None,
        Some(div().text_xs().text_color(p.muted).child(task_status_label(&t.status).to_string()).into_any_element()),
        div().mx(px(-4.0)).overflow_hidden().px_token(Space::Xs).child(stepper(
            "tk-step",
            steps,
            if done { TASK_ORDER.len() } else { status_ix },
            StepTarget::Task(t.id.clone()),
            false,
            p,
            cx,
        )),
        p,
    );

    /* Lo que hay que hacer */
    let description = div().flex().flex_col().gap_token(Space::S).child(eyebrow("Descripción", p)).child(rich_text(app, "task-desc", &app.task_in.desc, 180.0, p, cx));

    let checks = &t.checklist;
    let done_checks = checks.iter().filter(|c| c.done).count();
    let mut check_body = div().flex().flex_col();
    if !checks.is_empty() {
        check_body = check_body.child(div().mb(px(12.0)).child(progress_track(done_checks as f64 / checks.len() as f64, p)));
    }
    let mut list = div().flex().flex_col();
    for (i, c) in checks.iter().enumerate() {
        let group: SharedString = format!("tkchk-{i}").into();
        let hover = p.surface_secondary;
        let mut label = div().min_w(px(0.0)).text_sm().child(c.text.clone());
        label = if c.done { label.text_color(p.muted).line_through() } else { label.text_color(p.fg) };
        list = list.child(
            div()
                .id(ElementId::Name(format!("tkchk-row-{i}").into()))
                .group(group.clone())
                .flex()
                .items_center()
                .gap_token(Space::S)
                .rounded_token(Radius::Control)
                .px_token(Space::Xs)
                .py_token(Space::Xs)
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .id(ElementId::Name(format!("tkchk-box-{i}").into()))
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .child(hero_checkbox(
                            ElementId::Name(format!("tkchk-cb-{i}").into()),
                            "",
                            None,
                            if c.done { CheckState::Checked } else { CheckState::Unchecked },
                            false,
                            false,
                            p,
                        ))
                        .child(label)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.task_toggle_check(i, cx))),
                )
                .child(
                    div().flex_none().opacity(0.0).group_hover(group, |s| s.opacity(1.0)).child(
                        icon_button(ElementId::Name(format!("tkchk-x-{i}").into()), IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p).tip("Quitar", p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.task_remove_check(i, cx))),
                    ),
                ),
        );
    }
    let check_empty = app.task_in.check.read(cx).value().trim().is_empty();
    let check_input = Input::new(&app.task_in.check).appearance(false).px_token(Space::M).py_token(Space::S).size_full();
    let check_field = hero_field_secondary(check_input.into_any_element(), app.focused_input == Some(app.task_in.check.entity_id()), p);
    let mut add = button("tkchk-add", "Añadir", BtnVariant::Tertiary, BtnSize::Sm, Some(IconName::Plus), None, check_empty, false, p);
    if !check_empty {
        add = add.on_click(cx.listener(|this, _ev, window, cx| this.task_add_check(window, cx)));
    }
    check_body = check_body.child(list).child(div().mt(px(8.0)).flex().items_center().gap_token(Space::S).child(div().flex_1().min_w(px(0.0)).child(check_field)).child(add));
    let checklist = panel(
        "Checklist",
        Some(if checks.is_empty() { "Los pasos pequeños de la tarea.".to_string() } else { format!("{done_checks} de {} hechos", checks.len()) }),
        None,
        check_body,
        p,
    );

    let tid_sub = t.id.clone();
    let sub_action = button("tk-sub-new", "Subtarea", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Plus), None, false, false, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.add_subtask(&tid_sub, cx)))
        .into_any_element();
    let sub_body: AnyElement = if subs.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin subtareas.").into_any_element()
    } else {
        let mut rows = div().flex().flex_col();
        for st in &subs {
            let sdone = st.status == "done";
            let mark: AnyElement = if sdone {
                icon(IconName::CircleCheck, 16.0, p.tone_solid(Tone::Success)).into_any_element()
            } else {
                div().size(px(16.0)).flex_none().rounded_full().border_2().border_color(p.surface_tertiary).into_any_element()
            };
            let mut name = div().flex_1().min_w(px(0.0)).truncate().child(title_of(st));
            name = if sdone { name.text_color(p.muted).line_through() } else { name.text_color(p.fg) };
            let hover = p.surface_secondary;
            let sid = st.id.clone();
            rows = rows.child(
                div()
                    .id(ElementId::Name(format!("tk-sub-{}", st.id).into()))
                    .flex()
                    .items_center()
                    .gap_token(Space::M)
                    .rounded_token(Radius::Control)
                    .px_token(Space::S)
                    .py_token(Space::S)
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(div().flex_none().child(mark))
                    .child(div().flex_none().font_family("Consolas").text_xs().text_color(p.muted).child(w.task_key(st)))
                    .child(name)
                    .child(hero_chip_sized(task_status_label(&st.status).to_string(), Tone::Default, ChipVariant::Soft, ChipSize::Sm, None, false, p))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task_page(&sid, cx))),
            );
        }
        rows.into_any_element()
    };
    let sub_done = subs.iter().filter(|s| s.status == "done").count();
    let subtasks = panel(
        "Subtareas",
        Some(if subs.is_empty() { "Partes de la tarea con su propia clave.".to_string() } else { format!("{sub_done} de {} hechas", subs.len()) }),
        Some(sub_action),
        sub_body,
        p,
    );

    let mut conv_body = div().flex().flex_col();
    if !t.comments.is_empty() {
        let mut thread = div().flex().flex_col().gap(px(20.0));
        for (i, c) in t.comments.iter().enumerate() {
            thread = thread.child(chat_message(i, c, p, cx));
        }
        conv_body = conv_body.child(div().mb(px(16.0)).child(thread));
    }
    let comment_empty = app.task_in.comment.read(cx).value().trim().is_empty();
    let mut send = button("tk-comment-send", "Comentar", BtnVariant::Primary, BtnSize::Sm, None, None, comment_empty, false, p);
    if !comment_empty {
        send = send.on_click(cx.listener(|this, _ev, window, cx| this.task_add_comment(window, cx)));
    }
    conv_body = conv_body.child(
        div()
            .flex()
            .items_end()
            .gap_token(Space::S)
            .rounded_token(Radius::Card)
            .bg(p.surface_secondary)
            .p_token(Space::S)
            .child(div().flex_1().min_w(px(0.0)).px_token(Space::M).py(px(6.0)).text_sm().child(Textarea::new(&app.task_in.comment).appearance(false)))
            .child(send),
    );
    let conversation = panel(
        "Conversación",
        Some(if t.comments.is_empty() { "Notas, avances y lo que dijo el cliente.".to_string() } else { format!("{} comentarios", t.comments.len()) }),
        None,
        conv_body,
        p,
    );

    let left = div().flex().min_w(px(0.0)).flex_col().gap_token(Space::Xl).child(description).child(checklist).child(subtasks).child(conversation);

    /* Lo que la define */
    let field_w = 292.0;
    let project_value = if t.project_id.is_empty() { "_none".to_string() } else { t.project_id.clone() };
    let project_label = w
        .project(&t.project_id)
        .map(|x| if x.name.is_empty() { "Sin nombre".to_string() } else { x.name.clone() })
        .unwrap_or_else(|| "Sin proyecto".to_string());
    let open = app.active_combobox == Some("task-project");
    let trigger = hero_select_trigger("tk-d-project", project_label, false, open, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("task-project", cx)));
    let mut select = div().relative().w_full().child(trigger);
    if open {
        let mut opts: Vec<(String, String)> = vec![("_none".into(), "Sin proyecto".into())];
        opts.extend(app.snapshot.projects.iter().map(|x| (x.id.clone(), if x.name.is_empty() { "Sin nombre".to_string() } else { x.name.clone() })));
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, (k, label)) in opts.into_iter().enumerate() {
            let on = k == project_value;
            let tid = t.id.clone();
            items.push(
                hero_listbox_item(ElementId::Name(format!("tk-d-project-{i}").into()), label, None, on, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.task_move_project(&tid, if k == "_none" { "" } else { &k }, cx)))
                    .into_any_element(),
            );
        }
        select = select.child(hero_select_popover(app.combobox_seq, field_w, items, 22, p));
    }

    // «Prioridad»: píldora deslizante repartida a partes iguales (clara en los cuatro niveles).
    let active_prio = match t.priority.as_str() {
        "low" => "low",
        "medium" => "medium",
        "high" => "high",
        _ => "none",
    };
    let tid_prio = t.id.clone();
    let prio_seg = Segmented::new(
        &app.tabs_reg,
        "tk-prio-seg",
        vec![
            SegmentedItem::new("none", "Ninguna"),
            SegmentedItem::new("low", "Baja"),
            SegmentedItem::new("medium", "Media"),
            SegmentedItem::new("high", "Alta"),
        ],
        active_prio,
        p,
    )
    .full_width(true)
    .on_pick(crate::shared::cb1(cx, move |this, k: &'static str, _w, cx| {
        this.task_set_priority(&tid_prio, if k == "none" { "" } else { k }, cx);
    }));
    let priority = div()
        .flex()
        .flex_col()
        .gap_token(Space::Xs)
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Prioridad"))
        .child(prio_seg);

    let dates = div()
        .w_full()
        .grid()
        .grid_cols(2)
        .gap_token(Space::M)
        .child(date_field(app, "task-start", "Empieza", &t.start_date, p, cx))
        .child(date_field(app, "task-due", "Vence", &t.due_date, p, cx));
    let mut details = div().flex().flex_col().gap_token(Space::L).child(hero_text_field(Some("Proyecto".into()), false, None, None, select, p)).child(priority).child(dates);
    if crate::tasks::is_overdue(t, &schwarck_core::models::today_iso()) {
        details = details.child(div().mt(px(-8.0)).text_xs().text_color(p.danger).child(format!("Venció el {}.", short_date_es(&t.due_date))));
    }
    let tid_rec = t.id.clone();
    let cur_rec = match t.recurrence.as_str() { "daily" => "daily", "weekly" => "weekly", "biweekly" => "biweekly", "monthly" => "monthly", _ => "" };
    let rec_seg = Segmented::new(
        &app.tabs_reg,
        "tk-rec-seg",
        vec![
            SegmentedItem::new("", "Única"),
            SegmentedItem::new("daily", "Diaria"),
            SegmentedItem::new("weekly", "Semanal"),
            SegmentedItem::new("monthly", "Mensual"),
        ],
        if cur_rec == "biweekly" { "weekly" } else { cur_rec },
        p,
    )
    .full_width(true)
    .on_pick(crate::shared::cb1(cx, move |this, k: &'static str, _w, cx| {
        this.save_task_with(&tid_rec, cx, |t| t.recurrence = k.into());
    }));
    let eq_val = if is_fixed(t) { t.value } else { w.task_rate(t) };
    let eqs = schwarck_core::work::currency_equivalents(eq_val, &cur, app.bcv_rate);
    details = details
        .child(hero_text_field(Some("Repetición".into()), false, None, None, rec_seg, p))
        .child(separator_h(p))
        .child(amount_field(app, &app.task_in.value, format!("Valor fijo ({cur})"), "Si tiene valor, se cobra por él y sus horas no suman dinero.", p))
        .child(amount_field(
            app,
            &app.task_in.rate,
            format!("Tarifa por hora ({cur})"),
            if is_fixed(t) { "No cuenta: tiene valor fijo." } else { "Vacía: la del proyecto o la de Ajustes." },
            p,
        ))
        .when(!eqs.is_empty(), |d| d.child(conversion_strip(eqs, p)));
    let details = panel("Detalles", None, None, details, p);

    // «Tiempo»: lo registrado, lo que vale y las cinco últimas entradas.
    let fixed = is_fixed(t);
    let mut entries: Vec<&TimeEntry> = w.task_entries(&t.id).into_iter().filter(|e| !e.running).collect();
    entries.sort_by(|a, b| b.date.cmp(&a.date));
    let mut time_body = div().flex().flex_col().child(
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap_token(Space::M)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().text_color(p.muted).child("Registrado"))
                    .child(sw_figure(duration_text(w.task_minutes(&t.id)), 30.0, p.fg)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .child(div().text_xs().text_color(p.muted).child(if fixed { "Valor fijo" } else { "Vale" }))
                    .child(sw_figure(money(w.task_value(t), &cur), 24.0, p.fg)),
            ),
    );
    if !entries.is_empty() {
        let items: Vec<TimelineItem> = entries
            .iter()
            .take(5)
            .map(|e| TimelineItem {
                marker: TimelineMarker::Icon(IconName::Clock, None),
                title: div().child(duration_text(w.entry_minutes(e))).into_any_element(),
                badge: None,
                trailing: short_date_es(&e.date),
                description: (!e.note.is_empty()).then(|| e.note.clone()),
            })
            .collect();
        time_body = time_body.child(div().my(px(12.0)).child(separator_h(p))).child(pro_timeline(items, p));
        if entries.len() > 5 {
            time_body = time_body.child(
                div()
                    .id("tk-all-hours")
                    .mt(px(8.0))
                    .self_start()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .cursor_pointer()
                    .hover(hover_underline(p))
                    .child("Ver todas en Horas")
                    .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Horas, cx))),
            );
        }
    }
    let time_action = timing.then(|| hero_chip_sized("En marcha", Tone::Accent, ChipVariant::Soft, ChipSize::Sm, None, false, p).into_any_element());
    let time = panel("Tiempo", None, time_action, time_body, p);

    // «Más»: copiar la clave (si tiene) o la tarea como texto y eliminar (con confirmación).
    let has_key = !key.trim().is_empty();
    let (key_copy, key_toast) = (key.clone(), format!("{key} copiada"));
    let line = w.task_line(t);
    let dup_id = t.id.clone();
    let del_id = t.id.clone();
    let del_heading = if has_key { format!("¿Eliminar {key}?") } else { "¿Eliminar esta tarea?".to_string() };
    let del_text = if subs.is_empty() { "Sus horas se quedan, sin tarea." } else { "Se borran también sus subtareas. Sus horas se quedan, sin tarea." };
    let more = div()
        .flex()
        .flex_col()
        .gap_token(Space::Xs)
        .when(has_key, |d| {
            d.child(
                button("tk-copy-key", format!("Copiar la clave ({key})"), BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Copy), None, false, false, p)
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.copy_with_toast(key_copy.clone(), key_toast.clone(), cx))),
            )
        })
        .child(
            button("tk-copy-text", "Copiar como texto", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Copy), None, false, false, p)
                .w_full()
                .justify_start()
                .tip(line.clone(), p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.copy_with_toast(line.clone(), "Tarea copiada como texto".into(), cx))),
        )
        .child(
            button("tk-dup", "Duplicar la tarea", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::Copy), None, false, false, p)
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.duplicate_task_and_open(&dup_id, cx))),
        )
        .child(
            button("tk-delete", "Eliminar la tarea", BtnVariant::DangerSoft, BtnSize::Sm, Some(IconName::TrashBin), None, false, false, p)
                .self_start()
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.request_delete(
                        ConfirmDelete {
                            table: "crm_tasks",
                            ids: vec![del_id.clone()],
                            heading: del_heading.clone(),
                            message: del_text.into(),
                            close_editor: true,
                        },
                        cx,
                    );
                })),
        );
    let more = panel("Más", None, None, more, p);

    let tid_nm = t.id.clone();
    let tid_send = t.id.clone();
    let cur_nm = match t.notify_mode.as_str() { "on_done" => "on_done", "on_status" => "on_status", "daily" => "daily", _ => "manual" };
    let nm_seg = Segmented::new(
        &app.tabs_reg,
        "tk-nm-seg",
        vec![
            SegmentedItem::new("manual", "Manual"),
            SegmentedItem::new("on_done", "Al cerrar"),
            SegmentedItem::new("on_status", "Cambios"),
            SegmentedItem::new("daily", "Diario"),
        ],
        cur_nm,
        p,
    )
    .full_width(true)
    .on_pick(crate::shared::cb1(cx, move |this, k: &'static str, _w, cx| {
        this.save_task_with(&tid_nm, cx, |t| t.notify_mode = if k == "manual" { String::new() } else { k.into() });
    }))
    .into_any_element();
    let last_sent = (!t.last_notified_at.is_empty()).then(|| SharedString::from(format!("Último aviso: {}", activity_when_es(&t.last_notified_at))));
    let send_btn = hero_button_icon("tk-portal-send", IconName::PaperPlane, "Enviar avance", BtnVariant::Secondary, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.notify_task_portal(&tid_send, false, cx)))
        .into_any_element();
    let notify_panel = panel("Portal del cliente", None, None, portal_notify_box(last_sent, nm_seg, send_btn, p), p);

    let aside = div().flex().min_w(px(0.0)).flex_col().gap_token(Space::L).child(details).child(notify_panel).child(time).child(more);
    let grid = if lg {
        div().w_full().flex().items_start().gap_token(Space::Xl).child(left.flex_1()).child(aside.w(px(340.0)).flex_none())
    } else {
        div().w_full().flex().flex_col().gap_token(Space::Xl).child(left).child(aside)
    };

    div().w_full().flex().flex_col().gap_token(Space::Xl).child(top).child(title).child(estado).child(grid).into_any_element()
}

/* ── Lo que se guarda ──────────────────────────────────────────────────── */

impl SchwarckApp {
    /// «Duplicar la tarea» desde su ficha: la copia (como «Duplicar» del tablero) y se abre.
    pub fn duplicate_task_and_open(&mut self, id: &str, cx: &mut Context<Self>) {
        let copy = {
            let w = self.work();
            w.task(id).map(|t| crate::tasks::duplicate_of(t, &w, uid))
        };
        let Some(copy) = copy else {
            return self.push_toast("Esa tarea ya no existe", Tone::Warning, cx);
        };
        match self.db.save_task(copy) {
            Ok(saved) => {
                self.refresh_data();
                self.open_task_page(&saved.id, cx);
                self.push_toast("Tarea duplicada", Tone::Success, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo duplicar: {e}"), Tone::Danger, cx),
        }
    }
}


impl SchwarckApp {
    /// Al abrir otra tarea, sus campos se cargan con lo guardado (y el título vacío toma el foco).
    pub fn task_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.task_in.loaded == self.task_page {
            return;
        }
        self.task_in.loaded = self.task_page.clone();
        let Some(id) = self.task_page.clone() else { return };
        let Some(t) = self.snapshot.tasks.iter().find(|t| t.id == id).cloned() else { return };
        let value = if t.value != 0.0 { forms::amount_text_es(t.value) } else { "0".to_string() };
        let rate = t.rate.filter(|r| *r != 0.0).map_or_else(|| "0".to_string(), forms::amount_text_es);
        self.task_in.title.update(cx, |s, cx| s.set_value(t.title.clone(), window, cx));
        self.task_in.desc.update(cx, |s, cx| s.set_value(t.description.clone(), window, cx));
        self.task_in.check.update(cx, |s, cx| s.set_value("", window, cx));
        self.task_in.comment.update(cx, |s, cx| s.set_value("", window, cx));
        self.task_in.value.update(cx, |s, cx| s.set_value(value, window, cx));
        self.task_in.rate.update(cx, |s, cx| s.set_value(rate, window, cx));
        if t.title.is_empty() {
            self.task_in.title.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    /// `save(patch)`: cambia la tarea en lo cargado y la guarda (sin volver a leerlo todo).
    pub fn save_task_with(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut Task)) {
        let Some(t) = self.snapshot.tasks.iter_mut().find(|t| t.id == id) else { return };
        f(t);
        if let Ok(saved) = self.db.save_task(t.clone()) {
            *t = saved;
        }
        cx.notify();
    }

    /// La descripción de la ficha (`md.slice(0, 8000)`).
    pub fn save_task_desc(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.task_page.clone() else { return };
        let text = cut(&self.task_in.desc.read(cx).value(), DESC_MAX);
        self.save_task_with(&id, cx, |t| t.description = text);
    }

    fn task_add_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cut(self.task_in.check.read(cx).value().trim(), CHECK_MAX);
        let Some(id) = self.task_page.clone() else { return };
        if text.is_empty() {
            return;
        }
        self.save_task_with(&id, cx, |t| t.checklist.push(TaskCheck { id: uid(), text, done: false, ..Default::default() }));
        self.task_in.check.update(cx, |s, cx| s.set_value("", window, cx));
    }

    fn task_toggle_check(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.task_page.clone() else { return };
        self.save_task_with(&id, cx, |t| {
            if let Some(c) = t.checklist.get_mut(index) {
                c.done = !c.done;
            }
        });
    }

    fn task_remove_check(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.task_page.clone() else { return };
        self.save_task_with(&id, cx, |t| {
            if index < t.checklist.len() {
                t.checklist.remove(index);
            }
        });
    }

    fn task_add_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cut(self.task_in.comment.read(cx).value().trim(), COMMENT_MAX);
        let Some(id) = self.task_page.clone() else { return };
        if text.is_empty() {
            return;
        }
        self.save_task_with(&id, cx, |t| t.comments.push(TaskComment { id: uid(), text, at: now_iso(), ..Default::default() }));
        self.task_in.comment.update(cx, |s, cx| s.set_value("", window, cx));
    }

    fn task_remove_comment(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.task_page.clone() else { return };
        self.save_task_with(&id, cx, |t| {
            if index < t.comments.len() {
                t.comments.remove(index);
            }
        });
    }

    /// «Valor fijo» y «Tarifa por hora» (`n || null`): el número escrito, nunca negativo.
    fn task_save_amount(&mut self, is_rate: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.task_page.clone() else { return };
        let st = if is_rate { self.task_in.rate.clone() } else { self.task_in.value.clone() };
        let n = forms::parse_amount_es(&st.read(cx).value()).unwrap_or(0.0).max(0.0);
        self.save_task_with(&id, cx, |t| {
            if is_rate {
                t.rate = (n != 0.0).then_some(n);
            } else {
                t.value = n;
            }
        });
        let shown = if n != 0.0 { forms::amount_text_es(n) } else { "0".to_string() };
        st.update(cx, |s, cx| s.set_value(shown, window, cx));
    }

    /// Tocar un paso del `Stepper`: «WEB-3 → En curso».
    pub fn set_task_status_from_page(&mut self, id: &str, index: usize, cx: &mut Context<Self>) {
        let Some(&status) = TASK_ORDER.get(index) else { return };
        let Some((current, key)) = ({
            let w = self.work();
            w.task(id).map(|t| (t.status.clone(), w.task_key(t)))
        }) else {
            return;
        };
        if current == status {
            return;
        }
        let _ = self.db.set_task_status(id, status);
        self.refresh_data();
        self.push_toast(format!("{key} → {}", task_status_label(status)), Tone::Default, cx);
        self.on_task_status_changed(id, &current, status, cx);
    }

    /// «Marcar hecha»: `toast.success('WEB-3 hecha')`.
    fn task_mark_done(&mut self, id: &str, cx: &mut Context<Self>) {
        let key = {
            let w = self.work();
            w.task(id).map(|t| w.task_key(t))
        };
        let Some(key) = key else { return };
        let _ = self.db.set_task_status(id, "done");
        self.refresh_data();
        self.push_toast(format!("{key} hecha"), Tone::Success, cx);
    }

    fn task_set_priority(&mut self, id: &str, priority: &str, cx: &mut Context<Self>) {
        let value = priority.to_string();
        self.save_task_with(id, cx, |t| t.priority = value);
    }

    /// `moveTask`: la tarea y sus subtareas cambian de proyecto (y de clave).
    fn task_move_project(&mut self, id: &str, project_id: &str, cx: &mut Context<Self>) {
        self.active_combobox = None;
        let _ = self.db.move_task(id, project_id);
        self.refresh_data();
        cx.notify();
    }

    /// «Empieza» y «Vence».
    fn task_set_date(&mut self, which: &str, iso: &str, cx: &mut Context<Self>) {
        self.active_combobox = None;
        let Some(id) = self.task_page.clone() else { return };
        let (start, value) = (which == "task-start", iso.to_string());
        self.save_task_with(&id, cx, |t| {
            if start {
                t.start_date = value;
            } else {
                t.due_date = value;
            }
        });
    }

    /// «Subtarea»: una nueva en el mismo proyecto que se abre al momento.
    fn add_subtask(&mut self, parent_id: &str, cx: &mut Context<Self>) {
        let task = {
            let w = self.work();
            let Some(parent) = w.task(parent_id) else { return };
            w.new_task(&parent.project_id, "todo", parent_id)
        };
        if let Ok(saved) = self.db.save_task(task) {
            self.refresh_data();
            self.open_task_page(&saved.id, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_capped_like_max_length() {
        assert_eq!(cut("ñandú", 3), "ñan");
        assert_eq!(cut(&"a".repeat(250), TITLE_MAX).len(), 200);
        assert_eq!((DESC_MAX, CHECK_MAX, COMMENT_MAX), (8000, 300, 4000));
    }
}
