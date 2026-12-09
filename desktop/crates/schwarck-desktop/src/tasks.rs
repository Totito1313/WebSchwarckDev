//! Tareas (`src/ui/negocio/screens/Tareas.jsx`): el tablero por estados o la lista, de todos los
//! proyectos o de uno, con el menú de cada tarea (clic derecho o «⋮»), varias marcadas a la vez
//! desde la barra de acciones y la ficha de una tarea (`Tarea.jsx`). Las reglas son las de
//! `schwarck_core::work` (`negocio-work.js`).

use crate::{ConfirmDelete, SchwarckApp, Section};
use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, AppContext, Bounds, BoxShadow, ClickEvent, ClipboardItem, Context, Div, DragMoveEvent, ElementId,
    FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, point, px, relative, size,
};
use schwarck_core::editor::uid;
use schwarck_core::models::{Project, Task, TaskCheck, add_days_iso, locale_cmp_es, money, short_date_es, today_iso};
use schwarck_core::work::{self, PRIORITY, TASK_ORDER, Work, duration_text, plain, priority_label, task_status_label};
use schwarck_ui::*;

/// `location.origin + location.pathname` del panel web: «Copiar enlace» lleva a la tarea allí.
pub const WEB_ADMIN: &str = "https://schwarckdev.com/admin/negocio/";

/// `localStorage['negocio-tareas-vista']`: tablero o lista.
pub const VIEW_META: &str = "negocio-tareas-vista";

/// `COLOR`: el color de cada estado (chip y columna).
pub fn status_tone(status: &str) -> Tone {
    match status {
        "request" | "doing" => Tone::Accent,
        "review" => Tone::Warning,
        "done" => Tone::Success,
        _ => Tone::Default,
    }
}

/// `STATUS_ICON`.
pub fn status_icon(status: &str) -> IconName {
    match status {
        "request" => IconName::Envelope,
        "doing" => IconName::CirclePlay,
        "review" => IconName::Eye,
        "done" => IconName::CircleCheck,
        _ => IconName::CircleDashed,
    }
}

/// `PRIO_COLOR`: el `Chip` de la prioridad.
pub fn prio_tone(priority: &str) -> Tone {
    match priority {
        "medium" => Tone::Warning,
        "high" => Tone::Danger,
        _ => Tone::Default,
    }
}

/// `PRIO_RANK`.
pub fn prio_rank(priority: &str) -> i64 {
    match priority {
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

/// `titleOf`.
pub fn title_of(t: &Task) -> String {
    let title = t.title.trim();
    if title.is_empty() { "Sin título".into() } else { title.into() }
}

/// `many`.
pub fn many(n: usize, one: &str, more: &str) -> String {
    if n == 1 { one.into() } else { more.into() }
}

/// Las prioridades de los menús: de la más alta a la más baja (`Object.entries(PRIORITY).reverse()`).
pub fn priorities_desc() -> impl Iterator<Item = (&'static str, &'static str)> {
    PRIORITY.iter().rev().copied()
}

/// Las tareas que se ven: sin las subtareas, del proyecto elegido (`_none` = sin proyecto), sin las
/// hechas si se ocultan y con la búsqueda en la clave, el título y la descripción.
pub fn visible_tasks<'a>(w: &Work<'a>, project: &str, query: &str, hide_done: bool) -> Vec<&'a Task> {
    let q = plain(query.trim());
    w.tasks
        .iter()
        .filter(|k| {
            k.parent_id.is_empty()
                && (project == "all" || if project == "_none" { k.project_id.is_empty() } else { k.project_id == project })
                && (!hide_done || k.status != "done")
                && (q.is_empty() || plain(&format!("{} {} {}", w.task_key(k), k.title, k.description)).contains(&q))
        })
        .collect()
}

/// `byOrder`: por su `order` (estable).
pub fn sort_by_order(list: &mut [&Task]) {
    list.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal));
}

/// `move` del tablero: la columna de destino se numera de 10 en 10 con la tarea en su sitio nuevo.
/// Devuelve el orden de cada tarea de esa columna (la movida incluida).
pub fn board_orders(sorted: &[&Task], key: &str, status: &str, index: usize) -> Vec<(String, f64)> {
    let mut col: Vec<&str> = sorted.iter().filter(|t| t.status == status && t.id != key).map(|t| t.id.as_str()).collect();
    col.insert(index.min(col.len()), key);
    col.into_iter().enumerate().map(|(i, id)| (id.to_string(), ((i + 1) * 10) as f64)).collect()
}

/// `due:today|tomorrow|week|` de los menús.
pub fn due_date_for(value: &str, today: &str) -> String {
    match value {
        "today" => today.to_string(),
        "tomorrow" => add_days_iso(today, 1),
        "week" => add_days_iso(today, 7),
        _ => String::new(),
    }
}

/// `kind:value` de una acción del menú o de la barra.
pub fn split_action(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or((id, ""))
}

/// El aviso de cada acción (`toast(...)` de `runTaskAction`) sobre las tareas de `list`.
pub fn action_toast(kind: &str, value: &str, list: &[&Task], w: &Work, today: &str) -> Option<String> {
    let n = list.len();
    let first = list.first()?;
    let who = || {
        let key = w.task_key(first);
        if key.is_empty() { title_of(first) } else { key }
    };
    Some(match kind {
        "timer" if value != "stop" => format!("Cronometrando {}", who()),
        "status" => format!("{} → {}", if n == 1 { who() } else { format!("{n} tareas") }, task_status_label(value)),
        "prio" => {
            if value.is_empty() {
                "Sin prioridad".into()
            } else {
                format!("Prioridad {}", priority_label(value).to_lowercase())
            }
        }
        "project" => format!(
            "{n} {} → {}",
            many(n, "tarea", "tareas"),
            if value.is_empty() { "sin proyecto".to_string() } else { w.project_name(value) }
        ),
        "due" => {
            let date = due_date_for(value, today);
            if date.is_empty() { "Sin fecha".into() } else { format!("Vence el {}", short_date_es(&date)) }
        }
        "dup" => {
            if n == 1 {
                "Tarea duplicada".into()
            } else {
                format!("{n} tareas duplicadas")
            }
        }
        _ => return None,
    })
}

/// `dup`: una tarea nueva en su proyecto (las hechas vuelven a «Por hacer») con el título
/// «(copia)», su descripción, prioridad, fecha, valor y el checklist sin marcar.
pub fn duplicate_of(t: &Task, w: &Work, new_id: impl Fn() -> String) -> Task {
    let status = if t.status == "done" { "todo" } else { t.status.as_str() };
    let mut copy = w.new_task(&t.project_id, status, "");
    copy.title = format!("{} (copia)", title_of(t));
    copy.description = t.description.clone();
    copy.priority = t.priority.clone();
    copy.due_date = t.due_date.clone();
    copy.value = t.value;
    copy.checklist = t.checklist.iter().map(|c| TaskCheck { id: new_id(), done: false, ..c.clone() }).collect();
    copy
}

/// La línea de debajo del título en la lista: «2/5 del checklist · 1 subtarea».
pub fn list_subtitle(t: &Task, subtasks: usize) -> Option<String> {
    let checks = t.checklist.len();
    let mut parts: Vec<String> = Vec::new();
    if checks > 0 {
        parts.push(format!("{}/{checks} del checklist", t.checklist.iter().filter(|c| c.done).count()));
    }
    if subtasks > 0 {
        parts.push(format!("{subtasks} {}", many(subtasks, "subtarea", "subtareas")));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Si está vencida: con fecha, sin hacer y antes de hoy.
pub fn is_overdue(t: &Task, today: &str) -> bool {
    !t.due_date.is_empty() && t.status != "done" && t.due_date.as_str() < today
}

/// El orden de la lista al tocar una cabecera (`sortValue` de cada columna; los textos con el
/// `localeCompare(…, 'es', { numeric: true })` del `DataGrid`).
pub fn sort_tasks(list: &mut [&Task], col: &str, dir: SortDir, w: &Work) {
    let status_ix = |t: &Task| TASK_ORDER.iter().position(|s| *s == t.status).map_or(-1, |i| i as i64);
    let due = |t: &Task| if t.due_date.is_empty() { "9999".to_string() } else { t.due_date.clone() };
    list.sort_by(|a, b| {
        let ord = match col {
            "status" => status_ix(a).cmp(&status_ix(b)),
            "priority" => prio_rank(&a.priority).cmp(&prio_rank(&b.priority)),
            "project" => locale_cmp_es(&w.project_name(&a.project_id), &w.project_name(&b.project_id)),
            "due" => locale_cmp_es(&due(a), &due(b)),
            "hours" => w.task_minutes(&a.id).partial_cmp(&w.task_minutes(&b.id)).unwrap_or(std::cmp::Ordering::Equal),
            "value" => w.task_value(a).partial_cmp(&w.task_value(b)).unwrap_or(std::cmp::Ordering::Equal),
            _ => locale_cmp_es(&title_of(a).to_lowercase(), &title_of(b).to_lowercase()),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });
}

/// Los filtros de la lista: «Estado» y «Prioridad» (`_none` = sin prioridad).
pub fn list_filter_match(t: &Task, statuses: &std::collections::BTreeSet<String>, prios: &std::collections::BTreeSet<String>) -> bool {
    (statuses.is_empty() || statuses.contains(&t.status))
        && (prios.is_empty() || prios.iter().any(|v| if v == "_none" { t.priority.is_empty() } else { &t.priority == v }))
}

/* ══ Interfaz ═════════════════════════════════════════════════════════════ */

/* ── Colores ───────────────────────────────────────────────────────────── */

/// `colorVar(COLOR[status])`: el tono sólido del estado, o el gris apagado si es `default`.
pub fn tone_color(tone: Tone, p: Palette) -> Hsla {
    if tone == Tone::Default { p.muted } else { p.tone_solid(tone) }
}

/// `PRIO_DOT`; «Sin prioridad» lleva `var(--default)`.
pub fn prio_dot(priority: &str, p: Palette) -> Hsla {
    match priority {
        "high" => p.tone_solid(Tone::Danger),
        "medium" => p.tone_solid(Tone::Warning),
        "low" => p.tone_solid(Tone::Accent),
        _ => p.surface_tertiary,
    }
}

/// `ring-2`: el aro de una tarjeta marcada o de la columna donde caería la tarjeta.
fn ring(color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(2.0), inset: false }
}

/* ── El menú de una tarea (`menuNodes` de `ContextMenu.jsx`) ───────────── */

/// Una opción: `{ id, label, icon?, dot?, checked?, danger?, isDisabled? }`.
#[derive(Clone, Default, Debug)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub icon: Option<IconName>,
    pub dot: Option<Hsla>,
    pub checked: bool,
    pub danger: bool,
    pub disabled: bool,
}

impl Item {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), ..Default::default() }
    }
    fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }
    fn dot(mut self, color: Hsla) -> Self {
        self.dot = Some(color);
        self
    }
    fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }
    fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }
}

/// `'-'` separa grupos; con `items`, la opción abre un submenú (Mover a ›, Prioridad ›…).
#[derive(Clone, Debug)]
pub enum Node {
    Sep,
    Item(Item),
    Sub { id: &'static str, label: &'static str, icon: IconName, items: Vec<Node> },
}

impl From<Item> for Node {
    fn from(it: Item) -> Self {
        Node::Item(it)
    }
}

/// `statusItems`: cada estado con su punto de color y el actual marcado.
pub fn status_items(current: &str, p: Palette) -> Vec<Node> {
    TASK_ORDER
        .iter()
        .map(|st| Item::new(format!("status:{st}"), task_status_label(st)).dot(tone_color(status_tone(st), p)).checked(current == *st).into())
        .collect()
}

/// `prioItems`: de la más alta a la más baja y «Sin prioridad» aparte (`None`: nada marcado).
pub fn prio_items(current: Option<&str>, p: Palette) -> Vec<Node> {
    let mut out: Vec<Node> =
        priorities_desc().map(|(k, label)| Item::new(format!("prio:{k}"), label).dot(prio_dot(k, p)).checked(current == Some(k)).into()).collect();
    out.push(Node::Sep);
    out.push(Item::new("prio:", "Sin prioridad").dot(prio_dot("", p)).checked(current == Some("")).into());
    out
}

/// `projectItems`.
pub fn project_items(projects: &[Project], current: Option<&str>) -> Vec<Node> {
    let mut out: Vec<Node> = projects
        .iter()
        .map(|pr| {
            let name = if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() };
            Item::new(format!("project:{}", pr.id), name).checked(current == Some(pr.id.as_str())).into()
        })
        .collect();
    out.push(Node::Sep);
    out.push(Item::new("project:", "Sin proyecto").checked(current == Some("")).into());
    out
}

/// `dueItems`: «Sin fecha» apagado si no tiene.
pub fn due_items(has_due: bool) -> Vec<Node> {
    vec![
        Item::new("due:today", "Hoy").into(),
        Item::new("due:tomorrow", "Mañana").into(),
        Item::new("due:week", "En una semana").into(),
        Node::Sep,
        Item::new("due:", "Sin fecha").disabled(!has_due).into(),
    ]
}

/// `taskMenu`: en el tablero, «Abrir» y «Mover a» los pone el propio tablero.
pub fn task_menu(t: &Task, projects: &[Project], timing: bool, board: bool, p: Palette) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::new();
    if !board {
        out.push(Item::new("open", "Abrir").into());
    }
    out.push(
        if timing {
            Item::new("timer:stop", "Detener el cronómetro").icon(IconName::Stop)
        } else {
            Item::new("timer:start", "Cronometrar").icon(IconName::Play)
        }
        .into(),
    );
    out.push(Node::Sep);
    if !board {
        out.push(Node::Sub { id: "status", label: "Mover a", icon: IconName::ArrowRight, items: status_items(&t.status, p) });
    }
    out.push(Node::Sub { id: "prio", label: "Prioridad", icon: IconName::Flag, items: prio_items(Some(&t.priority), p) });
    out.push(Node::Sub { id: "project", label: "Proyecto", icon: IconName::Folder, items: project_items(projects, Some(&t.project_id)) });
    out.push(Node::Sub { id: "due", label: "Vence", icon: IconName::Calendar, items: due_items(!t.due_date.is_empty()) });
    out.push(Node::Sep);
    out.push(Item::new("dup", "Duplicar").icon(IconName::Copy).into());
    out.push(Item::new("link", "Copiar enlace").icon(IconName::Link).into());
    out.push(Node::Sep);
    out.push(Item::new("delete", "Eliminar").icon(IconName::TrashBin).danger().into());
    out
}

/// `fullMenu` del `Kanban` con `moveAsSubmenu`: Abrir, Seleccionar, «Mover a ›» (las otras columnas
/// con su icono) y el menú de la tarea.
pub fn board_menu(t: &Task, projects: &[Project], timing: bool, selected: bool, p: Palette) -> Vec<Node> {
    let moves: Vec<Node> =
        TASK_ORDER.iter().filter(|c| **c != t.status).map(|c| Item::new(format!("move:{c}"), task_status_label(c)).icon(status_icon(c)).into()).collect();
    let mut out: Vec<Node> = vec![
        Item::new("open", "Abrir").into(),
        Item::new("select", if selected { "Quitar de la selección" } else { "Seleccionar" }).icon(IconName::CircleCheck).into(),
        Node::Sub { id: "move", label: "Mover a", icon: IconName::ArrowRight, items: moves },
        Node::Sep,
    ];
    out.extend(task_menu(t, projects, timing, true, p));
    out
}

/// `bulkActions`: lo que se hace con varias marcadas.
pub fn bulk_actions(projects: &[Project], p: Palette) -> Vec<Node> {
    vec![
        Item::new("status:done", "Hechas").icon(IconName::CircleCheck).into(),
        Node::Sub { id: "status", label: "Mover a", icon: IconName::ArrowRight, items: status_items("", p) },
        Node::Sub { id: "prio", label: "Prioridad", icon: IconName::Flag, items: prio_items(None, p) },
        Node::Sub { id: "project", label: "Proyecto", icon: IconName::Folder, items: project_items(projects, None) },
        Node::Sub { id: "due", label: "Vence", icon: IconName::Calendar, items: due_items(true) },
        Item::new("dup", "Duplicar").icon(IconName::Copy).into(),
        Item::new("delete", "Eliminar").icon(IconName::TrashBin).danger().into(),
    ]
}

/// `menuNodes`: un separador solo entre dos grupos (ni al principio, ni al final, ni dos seguidos).
pub fn shown_nodes(nodes: &[Node]) -> Vec<&Node> {
    let mut out: Vec<&Node> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        if matches!(n, Node::Sep) {
            if !out.is_empty() && i + 1 < nodes.len() && !matches!(nodes[i + 1], Node::Sep) {
                out.push(n);
            }
        } else {
            out.push(n);
        }
    }
    out
}

/// Qué hace elegir una opción: el menú de una tarea o la barra de acciones.
pub type Pick = fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>);

/// `min-w-52` del menú de una tarea (fijo: el submenú se coloca contra su borde).
const MENU_W: f32 = 208.0;

/// Delante del texto: el punto `size-2.5` o el icono `size-4`.
fn menu_lead(ico: Option<IconName>, dot: Option<Hsla>, danger: bool, p: Palette) -> Option<AnyElement> {
    if let Some(c) = dot {
        return Some(div().size(px(10.0)).flex_none().rounded_full().bg(c).into_any_element());
    }
    ico.map(|i| div().flex_none().child(icon(i, 16.0, if danger { p.danger } else { p.muted })).into_any_element())
}

/// `Dropdown.Item` (como `dropdown_item`): `min-h-9 rounded-2xl px-2.5 py-1.5 gap-3`, hover `bg-default`;
/// apagado, `status-disabled` (opacidad 50 %, sin respuesta).
fn menu_row(id: String, lead: Option<AnyElement>, label: String, danger: bool, disabled: bool, open: bool, p: Palette) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    let row = div()
        .id(ElementId::Name(id.into()))
        .relative()
        .w_full()
        .min_h(px(36.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(16.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .when(open, |d| d.bg(hover))
        .children(lead)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .whitespace_nowrap()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if danger { p.danger } else { p.fg })
                .child(label),
        );
    if disabled { row.opacity(0.5) } else { row.cursor_pointer().hover(move |s| s.bg(hover)) }
}

/// `dropdown.css` + `menu.css`: `rounded-[22px] bg-overlay p-1.5` con la sombra de superposición.
fn menu_panel(width: Option<f32>, min_w: f32, rows: Vec<AnyElement>, p: Palette) -> Div {
    let panel = div()
        .min_w(px(min_w))
        .rounded(px(22.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .children(rows);
    match width {
        Some(w) => panel.w(px(w)),
        None => panel,
    }
}

/// Las filas de un menú. Pasar por un submenú lo abre a su derecha (`min-w-48`), y por una opción
/// suelta lo cierra; en la barra (`nested`) no hay submenús.
#[allow(clippy::too_many_arguments)]
fn menu_rows(
    app: &SchwarckApp,
    key: &'static str,
    nodes: &[Node],
    nested: bool,
    pick: Pick,
    sub_priority: usize,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Vec<AnyElement> {
    let mut out: Vec<AnyElement> = Vec::new();
    for n in shown_nodes(nodes) {
        match n {
            Node::Sep => out.push(div().my(px(2.0)).child(separator_h(p)).into_any_element()),
            Node::Item(it) => {
                let mut row = menu_row(format!("{key}-{}", it.id), menu_lead(it.icon, it.dot, it.danger, p), it.label.clone(), it.danger, it.disabled, false, p);
                if it.checked {
                    row = row.child(div().flex_none().child(icon(IconName::Check, 16.0, p.accent)));
                }
                if !nested {
                    row = row.on_hover(cx.listener(|this, on: &bool, _w, cx| {
                        if *on && this.tasks_sub.is_some() {
                            this.tasks_sub = None;
                            cx.notify();
                        }
                    }));
                }
                if !it.disabled {
                    let id = it.id.clone();
                    row = row.on_click(cx.listener(move |this, _ev, window, cx| pick(this, &id, window, cx)));
                }
                out.push(row.into_any_element());
            }
            Node::Sub { id, label, icon: ico, items } => {
                let sid: &'static str = *id;
                let open = app.tasks_sub == Some(sid);
                let disabled = items.is_empty();
                let mut row = menu_row(format!("{key}-sub-{sid}"), menu_lead(Some(*ico), None, false, p), label.to_string(), false, disabled, open, p)
                    .pr(px(28.0))
                    .child(div().absolute().right(px(8.0)).top_0().bottom_0().flex().items_center().child(icon(IconName::ChevronRight, 14.0, p.muted)));
                if !disabled {
                    row = row
                        .on_hover(cx.listener(move |this, on: &bool, _w, cx| {
                            if *on && this.tasks_sub != Some(sid) {
                                this.tasks_sub = Some(sid);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.tasks_sub = Some(sid);
                            cx.notify();
                        }));
                }
                if open && !disabled {
                    let rows = menu_rows(app, key, items, true, pick, sub_priority, p, cx);
                    // A la derecha de la fila (`placement="end top"`); si no cabe, a la izquierda.
                    let target = Bounds::new(point(px(0.0), px(0.0)), size(px(MENU_W - 12.0), px(36.0)));
                    row = row.child(
                        div().absolute().top_0().left_0().child(
                            deferred(
                                anchored()
                                    .position_mode(AnchoredPositionMode::Local)
                                    .anchor(Anchor::TopLeft)
                                    .attach(target, Anchor::TopRight)
                                    .offset(point(px(8.0), px(-6.0)))
                                    .child(animate_popover_enter(
                                        ElementId::Name(format!("{key}-subpop-{sid}-{}", app.context_menu_seq).into()),
                                        menu_panel(None, 192.0, rows, p),
                                    )),
                            )
                            .with_priority(sub_priority),
                        ),
                    );
                }
                out.push(row.into_any_element());
            }
        }
    }
    out
}

/// `PointMenu`: abierto donde se hizo clic derecho (`placement="bottom start" offset={4}`).
fn point_menu(seq: u64, at: Point<Pixels>, rows: Vec<AnyElement>, p: Palette) -> AnyElement {
    deferred(
        anchored()
            .position(point(at.x, at.y + px(4.0)))
            .child(animate_popover_enter(ElementId::Name(format!("tk-pmenu-{seq}").into()), menu_panel(Some(MENU_W), MENU_W, rows, p))),
    )
    .with_priority(22)
    .into_any_element()
}

/// El menú del «⋮» (`placement="bottom end"`); si no cabe debajo, se abre hacia arriba. `span`: lo
/// que hay que subir desde su esquina para quedar encima del botón.
fn dots_menu(seq: u64, span: f32, rows: Vec<AnyElement>, p: Palette) -> AnyElement {
    let target = Bounds::new(point(px(0.0), px(-span)), size(px(0.0), px(span)));
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .anchor(Anchor::TopRight)
            .attach(target, Anchor::BottomRight)
            .child(animate_popover_enter(ElementId::Name(format!("tk-dmenu-{seq}").into()), menu_panel(Some(MENU_W), MENU_W, rows, p))),
    )
    .with_priority(22)
    .into_any_element()
}

/// Dónde se abrió el menú de una tarea: en su «⋮» o en el punto del clic derecho.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuAt {
    Dots,
    Point(Point<Pixels>),
}

/// El menú abierto: de qué tarea, dónde y si es el del tablero (`fullMenu`) o el de la lista.
#[derive(Clone, PartialEq, Debug)]
pub struct TaskMenu {
    pub id: String,
    pub at: MenuAt,
    pub board: bool,
}

/// Las filas del menú de una tarea.
fn task_menu_rows(app: &SchwarckApp, t: &Task, board: bool, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let timing = app.task_timing(&t.id);
    let nodes = if board {
        board_menu(t, &app.snapshot.projects, timing, app.selected_ids.contains(&t.id), p)
    } else {
        task_menu(t, &app.snapshot.projects, timing, false, p)
    };
    menu_rows(app, "tm", &nodes, false, pick_task_menu, 23, p, cx)
}

/// `runMenu` del tablero y `onRowMenu` de la lista: lo de una tarea no suelta la selección.
fn pick_task_menu(this: &mut SchwarckApp, action: &str, window: &mut Window, cx: &mut Context<SchwarckApp>) {
    let Some(menu) = this.tasks_menu.take() else { return };
    this.tasks_sub = None;
    let (kind, value) = split_action(action);
    match kind {
        "open" => this.open_task_page(&menu.id, cx),
        "select" => this.toggle_select_id(&menu.id, cx),
        // `onMove(key, col, byCol(col).length)`: al final de la columna.
        "move" => {
            if let Some(st) = TASK_ORDER.iter().copied().find(|s| *s == value) {
                let end = this.tasks_in_column(st, cx);
                this.board_move(&menu.id, st, end, cx);
            }
        }
        _ => this.run_task_action(action, std::slice::from_ref(&menu.id), false, window, cx),
    }
    cx.notify();
}

/// `onAction` de la `ActionBar`: «Todas» marca todas las que se ven; lo demás, sobre las marcadas.
fn pick_bar(this: &mut SchwarckApp, action: &str, window: &mut Window, cx: &mut Context<SchwarckApp>) {
    this.tasks_bar_menu = None;
    if action == "all" {
        for id in this.tasks_visible_ids(cx) {
            this.selected_ids.insert(id);
        }
        cx.notify();
        return;
    }
    let ids = this.tasks_picked(cx);
    this.run_task_action(action, &ids, true, window, cx);
}

/* ── La tarjeta del tablero (`BoardCard` + `KanbanCard`) ───────────────── */

/// Lo que pinta una tarjeta (también la que se arrastra).
#[derive(Clone, Debug)]
pub struct CardData {
    pub title: String,
    pub done: bool,
    pub desc: String,
    pub tags: Vec<(String, Tone)>,
    pub progress: Option<f64>,
    pub comments: usize,
    pub subtasks: usize,
}

impl CardData {
    /// Clave y proyecto debajo del título; prioridad y fecha (en rojo si venció); el avance del
    /// checklist; comentarios y subtareas.
    pub fn of(t: &Task, w: &Work, today: &str) -> Self {
        let mut tags: Vec<(String, Tone)> = Vec::new();
        if !t.priority.is_empty() {
            tags.push((priority_label(&t.priority).to_string(), prio_tone(&t.priority)));
        }
        if !t.due_date.is_empty() {
            tags.push((short_date_es(&t.due_date), if is_overdue(t, today) { Tone::Danger } else { Tone::Default }));
        }
        tags.retain(|(label, _)| !label.is_empty());
        let project = if t.project_id.is_empty() { String::new() } else { w.project_name(&t.project_id) };
        let desc = [w.task_key(t), project].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let checks = t.checklist.len();
        CardData {
            title: title_of(t),
            done: t.status == "done",
            desc,
            tags,
            progress: (checks > 0).then(|| t.checklist.iter().filter(|c| c.done).count() as f64 / checks as f64),
            comments: t.comments.len(),
            subtasks: w.subtasks_of(&t.id).len(),
        }
    }
}

/// La pista de `ProgressBar size="sm"`: 4 px, `bg-default` y el relleno en `--accent`.
pub(crate) fn progress_track(ratio: f64, p: Palette) -> Div {
    let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) as f32 } else { 0.0 };
    div()
        .w_full()
        .h(px(4.0))
        .rounded(px(2.0))
        .bg(p.surface_tertiary)
        .overflow_hidden()
        .child(div().h_full().w(relative(ratio)).rounded(px(2.0)).bg(p.accent))
}

/// `KanbanCard`: `flex-col gap-2.5 p-3`; título `text-sm font-semibold leading-snug` (`pe-6` por el
/// «⋮»), descripción `line-clamp-2 text-xs text-muted`, fichas `sm soft`, el avance con su cifra
/// (`text-[11px]`) y los contadores `text-xs text-muted` con su icono de 14 px.
fn card_body(d: &CardData, p: Palette) -> Div {
    let mut title = div().text_sm().font_weight(FontWeight::SEMIBOLD).line_height(relative(1.375)).child(d.title.clone());
    title = if d.done { title.text_color(p.muted).line_through() } else { title.text_color(p.fg) };
    let mut head = div().flex().flex_col().gap(px(4.0)).pr(px(24.0)).child(title);
    if !d.desc.is_empty() {
        head = head.child(div().line_clamp(2).text_xs().text_color(p.muted).child(d.desc.clone()));
    }
    let mut body = div().flex().flex_col().gap(px(10.0)).p(px(12.0)).child(head);
    if !d.tags.is_empty() {
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .children(d.tags.iter().map(|(label, tone)| hero_chip_sized(label.clone(), *tone, ChipVariant::Soft, ChipSize::Sm, None, false, p))),
        );
    }
    if let Some(r) = d.progress {
        let pct = (r * 100.0).round() as i64;
        body = body.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().flex().justify_end().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(p.muted).child(format!("{pct}%")))
                .child(progress_track(r, p)),
        );
    }
    let mut meta: Vec<AnyElement> = Vec::new();
    for (ico, n) in [(IconName::Comment, d.comments), (IconName::ListUl, d.subtasks)] {
        if n > 0 {
            meta.push(div().flex().items_center().gap(px(4.0)).child(icon(ico, 14.0, p.muted)).child(n.to_string()).into_any_element());
        }
    }
    if !meta.is_empty() {
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(div())
                .child(div().flex().items_center().gap(px(10.0)).text_xs().text_color(p.muted).children(meta)),
        );
    }
    body
}

/// Lo que viaja al arrastrar una tarjeta.
#[derive(Clone)]
pub struct DraggedTask {
    pub id: String,
    pub data: CardData,
}

/// La tarjeta que sigue al puntero: la sombra de superposición y `opacity: .95`.
struct TaskDragPreview {
    data: CardData,
    p: Palette,
}

impl Render for TaskDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div().w(px(264.0)).rounded(px(20.0)).bg(p.surface).shadow(p.overlay_shadow()).opacity(0.95).child(card_body(&self.data, p))
    }
}

/// `sw-drop-slot`: el hueco donde caería, del alto de la tarjeta, con el borde discontinuo.
fn drop_slot(h: f32, p: Palette) -> AnyElement {
    div()
        .w_full()
        .h(px(h))
        .flex_none()
        .rounded(px(20.0))
        .border_2()
        .border_dashed()
        .border_color(p.accent.opacity(0.6))
        .bg(p.accent.opacity(0.08))
        .into_any_element()
}

/// Una tarjeta: abrir al tocarla (o marcarla con Ctrl/⌘/Mayús o si ya hay marcadas), el menú con
/// el clic derecho o el «⋮», el círculo de la esquina para marcarla y el arrastre.
#[allow(clippy::too_many_arguments)]
fn board_card(
    app: &SchwarckApp,
    w: &Work,
    t: &Task,
    st: &'static str,
    ix: usize,
    today: &str,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let data = CardData::of(t, w, today);
    let sel = app.selected_ids.contains(&t.id);
    let selecting = !app.selected_ids.is_empty();
    let menu_open = app.tasks_menu.as_ref().is_some_and(|m| m.id == t.id && m.board && m.at == MenuAt::Dots);
    let group: SharedString = format!("tkc-{}", t.id).into();

    let mut shadow = p.surface_shadow();
    if sel {
        shadow.push(ring(p.accent));
    }

    // `absolute -top-1.5 -left-1.5 size-6 rounded-full border-2 border-surface-secondary`.
    let mark_group: SharedString = format!("tkcs-{}", t.id).into();
    let mark = if sel {
        div().child(icon(IconName::Check, 14.0, p.accent_fg))
    } else {
        div().opacity(0.0).group_hover(mark_group.clone(), |s| s.opacity(1.0)).child(icon(IconName::Check, 14.0, p.muted))
    };
    let tid_sel = t.id.clone();
    let mut circle = div()
        .id(ElementId::Name(format!("tkc-sel-{}", t.id).into()))
        .group(mark_group)
        .absolute()
        .top(px(-6.0))
        .left(px(-6.0))
        .size(px(24.0))
        .rounded_full()
        .border_2()
        .border_color(p.surface_secondary)
        .bg(if sel { p.accent } else { p.surface })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(mark)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&tid_sel, cx)));
    if !(sel || selecting) {
        circle = circle.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0));
    }

    // «⋮»: `absolute top-2 right-2`, `size-7` `tertiary` sobre `bg-surface/90`.
    let tid_dots = t.id.clone();
    let dots_btn = div()
        .id(ElementId::Name(format!("tkc-dots-{}", t.id).into()))
        .size(px(28.0))
        .rounded_full()
        .bg(p.surface.opacity(0.9))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icon(IconName::EllipsisVertical, 14.0, p.fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task_menu(&tid_dots, MenuAt::Dots, true, cx)));
    let mut dots = div().absolute().top(px(8.0)).right(px(8.0)).child(dots_btn);
    if menu_open {
        let rows = task_menu_rows(app, t, true, p, cx);
        dots = dots.child(div().absolute().top(px(32.0)).right_0().child(dots_menu(app.context_menu_seq, 36.0, rows, p)));
    } else {
        dots = dots.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0));
    }

    let tid_open = t.id.clone();
    let tid_menu = t.id.clone();
    let tid_move = t.id.clone();
    div()
        .id(ElementId::Name(format!("tkc-{}", t.id).into()))
        .group(group)
        .relative()
        .w_full()
        .rounded(px(20.0))
        .bg(p.surface)
        .shadow(shadow)
        .cursor_pointer()
        // Un arrastre nuevo empieza sin lo del anterior.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _ev: &MouseDownEvent, _w, _cx| {
                this.tasks_drag = None;
                this.tasks_drop = None;
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                cx.stop_propagation();
                this.open_task_menu(&tid_menu, MenuAt::Point(ev.position), true, cx);
            }),
        )
        .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
            let m = ev.modifiers();
            if m.control || m.platform || m.shift || !this.selected_ids.is_empty() {
                this.toggle_select_id(&tid_open, cx);
            } else {
                this.open_task_page(&tid_open, cx);
            }
        }))
        .on_drag(DraggedTask { id: t.id.clone(), data: data.clone() }, move |d, _offset, _w, cx| {
            cx.new(|_| TaskDragPreview { data: d.data.clone(), p })
        })
        .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedTask>, _w, cx| {
            let b = ev.bounds;
            // La propia tarjeta: se anota cuál es y su alto (el hueco medirá lo mismo).
            if ev.drag(cx).id == tid_move {
                if this.tasks_drag.as_ref().map(|d| d.0.as_str()) != Some(tid_move.as_str()) {
                    this.tasks_drag = Some((tid_move.clone(), f32::from(b.size.height)));
                    cx.notify();
                }
                return;
            }
            // `target`: antes de la primera tarjeta cuya mitad queda por debajo del puntero.
            let pos = ev.event.position;
            if b.contains(&pos) {
                let at = if pos.y < b.origin.y + b.size.height / 2.0 { ix } else { ix + 1 };
                if this.tasks_drop != Some((st, at)) {
                    this.tasks_drop = Some((st, at));
                    cx.notify();
                }
            }
        }))
        .child(card_body(&data, p))
        .child(circle)
        .child(dots)
        .into_any_element()
}

/// `Board`: una columna de 280 px por estado (`rounded-[1.75rem] bg-surface-secondary p-2`) con su
/// cabecera, las tarjetas por su orden, «Suelta aquí» si está vacía y «Nueva tarea» al pie. Al
/// arrastrar, la tarjeta deja su sitio, el hueco marca dónde caería y la columna lleva el aro.
fn render_board(app: &SchwarckApp, w: &Work, tasks: &[&Task], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let today = today_iso();
    let mut sorted: Vec<&Task> = tasks.to_vec();
    sort_by_order(&mut sorted);
    let dragging = cx.has_active_drag() && app.tasks_drag.is_some();
    let drag_id = if dragging { app.tasks_drag.as_ref().map(|d| d.0.clone()) } else { None };
    let slot_h = app.tasks_drag.as_ref().map_or(72.0, |d| d.1);
    let drop = if dragging { app.tasks_drop } else { None };
    let ghost_hover = resolve_button_colors(BtnVariant::Ghost, p).1;

    let mut cols: Vec<AnyElement> = Vec::new();
    for &st in TASK_ORDER.iter() {
        let col: Vec<&Task> = sorted.iter().copied().filter(|t| t.status == st).collect();
        let count = col.len();
        let mut cards: Vec<AnyElement> = Vec::new();
        for t in col.iter().filter(|t| drag_id.as_deref() != Some(t.id.as_str())) {
            let ix = cards.len();
            cards.push(board_card(app, w, t, st, ix, &today, p, cx));
        }
        let shown = cards.len();
        if let Some((c, at)) = drop
            && c == st
        {
            cards.insert(at.min(cards.len()), drop_slot(slot_h, p));
        }
        if shown == 0 && !dragging {
            cards.push(kanban_drop_hint(p).into_any_element());
        }
        let list = div()
            .id(ElementId::Name(format!("tk-list-{st}").into()))
            .flex_1()
            .min_h(px(64.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(cards)
            .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DraggedTask>, _w, cx| {
                if ev.bounds.contains(&ev.event.position) {
                    if this.tasks_drop.map(|d| d.0) != Some(st) {
                        this.tasks_drop = Some((st, shown));
                        cx.notify();
                    }
                } else if this.tasks_drop.is_some_and(|d| d.0 == st) {
                    this.tasks_drop = None;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, d: &DraggedTask, _w, cx| this.board_drop(&d.id, cx)));
        // `columnFooter`: `Button size="sm" variant="ghost" className="w-full justify-start text-muted"`.
        let add = div()
            .id(ElementId::Name(format!("tk-add-{st}").into()))
            .w_full()
            .h(px(32.0))
            .px(px(12.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_start()
            .gap(px(8.0))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.muted)
            .cursor_pointer()
            .hover(move |s| s.bg(ghost_hover))
            .child(icon(IconName::Plus, 16.0, p.muted))
            .child("Nueva tarea")
            .on_click(cx.listener(move |this, _ev, _w, cx| this.add_task(st, cx)));
        let mut column = div()
            .id(ElementId::Name(format!("tk-col-{st}").into()))
            .w(px(280.0))
            .flex_none()
            .rounded(px(28.0))
            .bg(p.surface_secondary)
            .p(px(8.0))
            .flex()
            .flex_col()
            .child(kanban_column_header(task_status_label(st).to_string().into(), count, None, status_icon(st), status_tone(st), p))
            .child(list)
            .child(div().pt(px(8.0)).child(add));
        if drop.is_some_and(|d| d.0 == st) {
            column = column.shadow(vec![ring(p.accent.opacity(0.5))]);
        }
        cols.push(column.into_any_element());
    }
    // `ScrollShadow orientation="horizontal"` > `flex w-max items-start gap-3 px-1`.
    div()
        .id("tk-board-scroll")
        .track_scroll(&app.kanban_scroll)
        .w_full()
        .overflow_x_scroll()
        .on_scroll(cx.listener(SchwarckApp::on_kanban_scroll))
        .pb(px(12.0))
        .child(div().flex().items_start().gap(px(12.0)).px(px(4.0)).pt(px(6.0)).children(cols))
        .into_any_element()
}

/* ── La lista (`List`: el `DataGrid` de las tareas) ────────────────────── */

/// Las columnas que ordenan (`sortValue`), en el orden de la tabla.
pub const SORTABLE: [(&str, &str); 7] =
    [("title", "Tarea"), ("status", "Estado"), ("priority", "Prioridad"), ("project", "Proyecto"), ("due", "Vence"), ("hours", "Horas"), ("value", "Valor")];

/// Las que se pueden ocultar (`hideable`); «Valor» empieza oculta.
pub const HIDEABLE: [(&str, &str); 4] = [("project", "Proyecto"), ("due", "Vence"), ("hours", "Horas"), ("value", "Valor")];

/// `PAGE`: las filas que se ven antes de «Mostrar más».
pub const PAGE: usize = 50;

/// `shown` del `DataGrid`: los filtros «Estado» y «Prioridad» y el orden elegido.
fn list_rows<'a>(app: &SchwarckApp, w: &Work<'a>, list: Vec<&'a Task>) -> Vec<&'a Task> {
    let mut rows: Vec<&Task> = list.into_iter().filter(|t| list_filter_match(t, &app.tasks_f_status, &app.tasks_f_prio)).collect();
    if let Some((col, dir)) = app.tasks_sort {
        sort_tasks(&mut rows, col, dir, w);
    }
    rows
}

/// `<p className="rounded-3xl border border-dashed border-border px-6 py-10 text-center text-sm text-muted">`.
fn dashed_note(text: &str, p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(24.0))
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .px(px(24.0))
        .py(px(40.0))
        .text_center()
        .text_sm()
        .text_color(p.muted)
        .child(text.to_string())
}

fn render_list(app: &SchwarckApp, w: &Work, tasks: Vec<&Task>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let rows = list_rows(app, w, tasks);
    let today = today_iso();
    let n_status = app.tasks_f_status.len();
    let n_prio = app.tasks_f_prio.len();

    // La barra del `DataGrid`: un `Dropdown` por filtro, «Orden», «Columnas» y «Quitar filtros».
    let dropdown = |key: &'static str, btn: Stateful<Div>, menu: Option<AnyElement>, cx: &mut Context<SchwarckApp>| -> Div {
        let mut wrap = div().relative().child(
            btn.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_combobox(key, cx))),
        );
        if let Some(m) = menu {
            wrap = wrap.child(div().absolute().top(px(38.0)).left(px(0.0)).child(m));
        }
        wrap
    };
    let status_menu = (app.active_combobox == Some("tasks-f-status")).then(|| {
        let items: Vec<AnyElement> = TASK_ORDER
            .iter()
            .map(|&st| {
                dropdown_check_item(ElementId::Name(format!("tk-fs-{st}").into()), task_status_label(st), None, app.tasks_f_status.contains(st), p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tasks_filter("status", st, cx)))
                    .into_any_element()
            })
            .collect();
        context_menu_popover(app.combobox_seq, None, items, 208.0, p).into_any_element()
    });
    let prio_menu = (app.active_combobox == Some("tasks-f-prio")).then(|| {
        let items: Vec<AnyElement> = priorities_desc()
            .chain(std::iter::once(("_none", "Sin prioridad")))
            .map(|(k, label)| {
                dropdown_check_item(ElementId::Name(format!("tk-fp-{k}").into()), label, None, app.tasks_f_prio.contains(k), p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tasks_filter("prio", k, cx)))
                    .into_any_element()
            })
            .collect();
        context_menu_popover(app.combobox_seq, None, items, 208.0, p).into_any_element()
    });
    let order_menu = (app.active_combobox == Some("tasks-orden")).then(|| {
        let mut items: Vec<AnyElement> = Vec::new();
        for (col, label) in SORTABLE {
            for (dir, arrow) in [(SortDir::Asc, "↑"), (SortDir::Desc, "↓")] {
                items.push(
                    dropdown_check_item(ElementId::Name(format!("tk-ord-{col}-{arrow}").into()), label, Some(arrow.into()), app.tasks_sort == Some((col, dir)), p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.tasks_sort = if this.tasks_sort == Some((col, dir)) { None } else { Some((col, dir)) };
                            this.active_combobox = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        context_menu_popover(app.combobox_seq, None, items, 224.0, p).into_any_element()
    });
    let cols_menu = (app.active_combobox == Some("tasks-cols")).then(|| {
        let items: Vec<AnyElement> = HIDEABLE
            .into_iter()
            .map(|(col, label)| {
                dropdown_check_item(ElementId::Name(format!("tk-col-{col}").into()), label, None, !app.tasks_hidden.contains(col), p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tasks_column(col, cx)))
                    .into_any_element()
            })
            .collect();
        context_menu_popover(app.combobox_seq, Some("Mostrar".into()), items, 208.0, p).into_any_element()
    });
    let mut toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(dropdown("tasks-f-status", data_grid_filter_button("tk-btn-st", IconName::Funnel, "Estado", n_status > 0, n_status, p), status_menu, cx))
        .child(dropdown("tasks-f-prio", data_grid_filter_button("tk-btn-pr", IconName::Funnel, "Prioridad", n_prio > 0, n_prio, p), prio_menu, cx))
        .child(dropdown(
            "tasks-orden",
            data_grid_filter_button("tk-btn-ord", IconName::ArrowUpArrowDown, "Orden", app.tasks_sort.is_some(), 0, p),
            order_menu,
            cx,
        ))
        .child(dropdown("tasks-cols", data_grid_filter_button("tk-btn-col", IconName::LayoutColumns, "Columnas", false, 0, p), cols_menu, cx));
    if n_status + n_prio > 0 {
        toolbar = toolbar.child(
            hero_button("tk-clr-filters", "Quitar filtros", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| this.clear_tasks_filters(cx))),
        );
    }

    if rows.is_empty() {
        return div().w_full().flex().flex_col().gap(px(12.0)).child(toolbar).child(dashed_note("Ninguna tarea coincide.", p)).into_any_element();
    }

    let show = |col: &str| !app.tasks_hidden.contains(col);
    let all_ids: Vec<String> = rows.iter().map(|t| t.id.clone()).collect();
    let sel_n = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
    let sorted_by = |col: &str| app.tasks_sort.filter(|s| s.0 == col).map(|s| s.1);
    let header = |id: &'static str, col: &'static str, label: &'static str, width: Option<f32>, right: bool, cx: &mut Context<SchwarckApp>| {
        grid_col_header(id, label, width, right, sorted_by(col), p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tasks_sort(col, cx)))
            .into_any_element()
    };
    let mut headers: Vec<AnyElement> = vec![
        div()
            .w(px(40.0))
            .flex()
            .justify_center()
            .child(
                hero_checkbox(
                    "tk-sel-all",
                    "",
                    None,
                    if sel_n > 0 && sel_n == all_ids.len() {
                        CheckState::Checked
                    } else if sel_n > 0 {
                        CheckState::Indeterminate
                    } else {
                        CheckState::Unchecked
                    },
                    false,
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
            )
            .into_any_element(),
        header("tk-h-title", "title", "Tarea", None, false, cx),
        header("tk-h-status", "status", "Estado", Some(128.0), false, cx),
        header("tk-h-prio", "priority", "Prioridad", Some(116.0), false, cx),
    ];
    if show("project") {
        headers.push(header("tk-h-proj", "project", "Proyecto", Some(160.0), false, cx));
    }
    if show("due") {
        headers.push(header("tk-h-due", "due", "Vence", Some(100.0), false, cx));
    }
    if show("hours") {
        headers.push(header("tk-h-hours", "hours", "Horas", Some(96.0), true, cx));
    }
    if show("value") {
        headers.push(header("tk-h-value", "value", "Valor", Some(124.0), true, cx));
    }
    headers.push(div().w(px(48.0)).flex_none().into_any_element());

    let total = rows.len();
    let limit = app.tasks_limit.max(PAGE);
    let mut row_els: Vec<AnyElement> = Vec::new();
    for t in rows.iter().take(limit) {
        let sel = app.selected_ids.contains(&t.id);
        let done = t.status == "done";
        let key = w.task_key(t);
        let mut title = div().min_w(px(0.0)).truncate().child(title_of(t));
        title = if done { title.text_color(p.muted).line_through() } else { title.text_color(p.fg).font_weight(FontWeight::MEDIUM) };
        let tid_sel = t.id.clone();
        let mut cells: Vec<AnyElement> = vec![
            div()
                .w(px(40.0))
                .flex()
                .justify_center()
                .child(
                    hero_checkbox(
                        ElementId::Name(format!("tk-chk-{}", t.id).into()),
                        "",
                        None,
                        if sel { CheckState::Checked } else { CheckState::Unchecked },
                        false,
                        false,
                        p,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&tid_sel, cx))),
                )
                .into_any_element(),
            div()
                .flex_1()
                .min_w(px(0.0))
                .px(px(14.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_w(px(0.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(div().flex_none().font_family("Consolas").text_xs().text_color(p.muted).child(key))
                        .child(title),
                )
                .children(list_subtitle(t, w.subtasks_of(&t.id).len()).map(|s| div().truncate().text_xs().text_color(p.muted).child(s)))
                .into_any_element(),
            div()
                .w(px(128.0))
                .flex_none()
                .px(px(14.0))
                .child(hero_chip_sized(task_status_label(&t.status).to_string(), status_tone(&t.status), ChipVariant::Soft, ChipSize::Sm, None, false, p))
                .into_any_element(),
            if t.priority.is_empty() {
                div().w(px(116.0)).flex_none().px(px(14.0)).text_color(p.muted).child("—").into_any_element()
            } else {
                div()
                    .w(px(116.0))
                    .flex_none()
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_color(p.fg)
                    .child(div().size(px(8.0)).flex_none().rounded_full().bg(prio_dot(&t.priority, p)))
                    .child(priority_label(&t.priority).to_string())
                    .into_any_element()
            },
        ];
        if show("project") {
            let name = w.project_name(&t.project_id);
            cells.push(
                div().w(px(160.0)).flex_none().px(px(14.0)).truncate().text_color(p.muted).child(if name.is_empty() { "—".to_string() } else { name }).into_any_element(),
            );
        }
        if show("due") {
            let late = is_overdue(t, &today);
            let due = if t.due_date.is_empty() { "—".to_string() } else { short_date_es(&t.due_date) };
            let cell = div().w(px(100.0)).flex_none().px(px(14.0));
            let cell = if late { cell.font_weight(FontWeight::MEDIUM).text_color(p.danger) } else { cell.text_color(p.muted) };
            cells.push(cell.child(due).into_any_element());
        }
        if show("hours") {
            cells.push(
                div().w(px(96.0)).flex_none().px(px(14.0)).flex().justify_end().text_color(p.fg).child(duration_text(w.task_minutes(&t.id))).into_any_element(),
            );
        }
        if show("value") {
            let v = w.task_value(t);
            cells.push(
                div()
                    .w(px(124.0))
                    .flex_none()
                    .px(px(14.0))
                    .flex()
                    .justify_end()
                    .text_color(p.fg)
                    .child(if v != 0.0 { money(v, &w.task_currency(t)) } else { "—".to_string() })
                    .into_any_element(),
            );
        }
        let menu_open = app.tasks_menu.as_ref().is_some_and(|m| m.id == t.id && !m.board && m.at == MenuAt::Dots);
        let tid_dots = t.id.clone();
        let mut menu_cell = div().relative().w(px(48.0)).flex_none().flex().justify_end().child(
            icon_button(ElementId::Name(format!("tk-m-{}", t.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task_menu(&tid_dots, MenuAt::Dots, false, cx))),
        );
        if menu_open {
            let rows = task_menu_rows(app, t, false, p, cx);
            menu_cell = menu_cell.child(div().absolute().top(px(34.0)).right(px(0.0)).child(dots_menu(app.context_menu_seq, 36.0, rows, p)));
        }
        cells.push(menu_cell.into_any_element());

        let tid_open = t.id.clone();
        let tid_menu = t.id.clone();
        row_els.push(
            data_grid_row(ElementId::Name(format!("tk-row-{}", t.id).into()), sel, cells, p)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_task_page(&tid_open, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.open_task_menu(&tid_menu, MenuAt::Point(ev.position), false, cx);
                    }),
                )
                .into_any_element(),
        );
    }

    // `minWidth={760}`: por debajo, la tabla se desliza de lado.
    let mut out = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(toolbar)
        .child(div().id("tk-list-x").w_full().overflow_x_scroll().child(div().min_w(px(760.0)).child(data_grid_shell(None, headers, row_els, p))));
    if total > limit {
        out = out.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(12.0))
                .text_sm()
                .text_color(p.muted)
                .child(format!("{limit} de {total}"))
                .child(
                    button("tk-more", "Mostrar más", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Bars), None, false, false, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.tasks_limit = this.tasks_limit.max(PAGE) + PAGE;
                            cx.notify();
                        })),
                ),
        );
    }
    out.into_any_element()
}

/* ── La pantalla (`Tareas`) ────────────────────────────────────────────── */

/// `Empty` sin icono: `rounded-3xl border border-dashed px-6 py-10 gap-2`, título `font-medium`.
fn empty_box(title: &str, text: &str, action: Option<AnyElement>, p: Palette) -> Div {
    let mut b = div()
        .w_full()
        .rounded(px(24.0))
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .py(px(40.0))
        .px(px(24.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .text_sm()
        .text_color(p.muted)
        .child(div().text_center().font_weight(FontWeight::MEDIUM).child(title.to_string()));
    if !text.is_empty() {
        b = b.child(div().max_w(px(384.0)).text_center().child(text.to_string()));
    }
    if let Some(a) = action {
        b = b.child(div().mt(px(8.0)).child(a));
    }
    b
}

/// `ToggleButton size="sm"`: `h-8 px-3 rounded-3xl text-sm font-medium`, fondo `--default`;
/// encendido, `--accent-soft` con `--accent-soft-foreground`.
fn toggle_sm(id: &'static str, label: &'static str, selected: bool, p: Palette) -> Stateful<Div> {
    let (bg, hover, fg) = if selected { (p.accent_soft, p.accent_soft_hover, p.accent_soft_fg) } else { (p.surface_tertiary, p.default_hover, p.fg) };
    div()
        .id(id)
        .flex_none()
        .h(px(32.0))
        .px(px(12.0))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label)
}

/// La barra: proyecto (`w-64`), búsqueda (`w-64`), «Ocultar hechas» y Tablero / Lista.
fn toolbar(app: &SchwarckApp, w: &Work, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let name_of = |pr: &Project| if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() };
    let current = match app.tasks_project.as_str() {
        "all" => "Todos los proyectos".to_string(),
        "_none" => "Sin proyecto".to_string(),
        id => w.project(id).map(name_of).unwrap_or_else(|| "Todos los proyectos".to_string()),
    };
    let open = app.active_combobox == Some("tasks-project");
    let trigger = hero_select_trigger("tk-proj", current, false, open, p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_combobox("tasks-project", cx)));
    let mut select = div().relative().w(px(256.0)).flex_none().child(trigger);
    if open {
        let mut opts: Vec<(String, String)> = vec![("all".into(), "Todos los proyectos".into()), ("_none".into(), "Sin proyecto".into())];
        opts.extend(app.snapshot.projects.iter().map(|pr| (pr.id.clone(), name_of(pr))));
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, (k, label)) in opts.into_iter().enumerate() {
            let on = k == app.tasks_project;
            items.push(
                hero_listbox_item(ElementId::Name(format!("tk-proj-{i}").into()), label, None, on, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.set_tasks_project(&k, cx)))
                    .into_any_element(),
            );
        }
        select = select.child(hero_select_popover(app.combobox_seq, 256.0, items, 22, p));
    }

    let hide = toggle_sm("tk-hide-done", "Ocultar hechas", app.tasks_hide_done, p).on_click(cx.listener(|this, _ev, _w, cx| this.toggle_tasks_hide_done(cx)));
    let seg = |id: &'static str, i: usize, on: bool, ico: IconName, label: &'static str| {
        hero_toggle_segment(id, i, 2, on, p).h(px(32.0)).px(px(12.0)).child(icon(ico, 16.0, if on { p.accent_soft_fg } else { p.fg })).child(label)
    };
    let view = div()
        .flex()
        .flex_none()
        .items_center()
        .child(
            seg("tk-v-board", 0, app.tasks_kanban, IconName::LayoutColumns, "Tablero")
                .on_click(cx.listener(|this, _ev, _w, cx| this.set_tasks_view(true, cx))),
        )
        .child(seg("tk-v-list", 1, !app.tasks_kanban, IconName::ListUl, "Lista").on_click(cx.listener(|this, _ev, _w, cx| this.set_tasks_view(false, cx))));

    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_end()
        .gap(px(12.0))
        .child(select)
        .child(crate::views::ventas_search_field(app, "tk-q-clr", 256.0, p, cx))
        .child(div().flex_1())
        .child(hide)
        .child(view)
}

/// `Tareas`: la cabecera, la barra y el tablero o la lista; una tarea abierta ocupa la pantalla.
pub fn render_tasks(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    if let Some(id) = app.task_page.clone() {
        return crate::task_page::render_task_page(app, &id, p, cx);
    }
    let w = app.work();
    let q = app.in_ventas_search.read(cx).value().to_string();
    let tasks = visible_tasks(&w, &app.tasks_project, &q, app.tasks_hide_done);
    let pending = w.tasks.iter().filter(|t| t.status != "done").count();
    let new_btn = hero_button_md("tk-new", Some(IconName::Plus), "Nueva tarea", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, _w, cx| this.add_task("todo", cx)))
        .into_any_element();
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(24.0))
        .child(page_header("TRABAJO", "Tareas", format!("{pending} sin terminar en todos los proyectos"), Some(new_btn), p))
        .child(toolbar(app, &w, p, cx));

    if w.tasks.is_empty() {
        let action = hero_button_md("tk-empty-new", None, "Nueva tarea", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.add_task("todo", cx)))
            .into_any_element();
        return page
            .child(empty_box(
                "Todavía no hay tareas",
                "Cada tarea tiene su clave dentro del proyecto (WEB-12), su estado, sus horas y su checklist.",
                Some(action),
                p,
            ))
            .into_any_element();
    }

    if app.tasks_kanban {
        let picked = tasks.iter().filter(|t| app.selected_ids.contains(&t.id)).count();
        let empty = tasks.is_empty();
        page = page.child(render_board(app, &w, &tasks, p, cx));
        if picked == 0 && !empty {
            page = page.child(
                div()
                    .mt(px(-12.0))
                    .text_xs()
                    .text_color(p.muted)
                    .child("Ctrl o ⌘ + clic marca varias tarjetas para cambiarlas a la vez; clic derecho, para el menú de una."),
            );
        }
    } else {
        page = page.child(render_list(app, &w, tasks, p, cx));
    }

    // El menú del clic derecho (`PointMenu`).
    if let Some(m) = app.tasks_menu.as_ref()
        && let MenuAt::Point(at) = m.at
        && let Some(t) = w.task(&m.id)
    {
        let rows = task_menu_rows(app, t, m.board, p, cx);
        page = page.child(point_menu(app.context_menu_seq, at, rows, p));
    }
    page.into_any_element()
}

/// La `ActionBar` de la pantalla: en el tablero, «Todas» si faltan por marcar; las acciones con
/// submenú abren su lista hacia arriba (`placement="top"`).
pub fn action_bar(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<AnyElement> {
    if app.active_section != Section::Tareas || app.task_page.is_some() {
        return None;
    }
    let count = app.tasks_picked(cx).len();
    if count == 0 {
        return None;
    }
    let mut nodes: Vec<Node> = Vec::new();
    if app.tasks_kanban && count < app.tasks_visible_ids(cx).len() {
        nodes.push(Item::new("all", "Todas").icon(IconName::CheckDouble).into());
    }
    nodes.extend(bulk_actions(&app.snapshot.projects, p));
    let hover = p.surface_tertiary;
    let mut els: Vec<AnyElement> = Vec::new();
    for n in &nodes {
        match n {
            Node::Item(it) => {
                let id = it.id.clone();
                els.push(
                    action_bar_button(ElementId::Name(format!("tkb-{}", it.id).into()), it.icon.unwrap_or(IconName::Check), it.label.clone(), it.danger, p)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, window, cx| pick_bar(this, &id, window, cx)))
                        .into_any_element(),
                );
            }
            Node::Sub { id, label, icon: ico, items } => {
                let sid: &'static str = *id;
                let open = app.tasks_bar_menu == Some(sid);
                let btn = div()
                    .id(ElementId::Name(format!("tkb-sub-{sid}").into()))
                    .flex_none()
                    .h(px(32.0))
                    .px(px(12.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .text_color(p.fg)
                    .cursor_pointer()
                    .when(open, |d| d.bg(hover))
                    .hover(move |s| s.bg(hover))
                    .child(icon(*ico, 16.0, p.fg))
                    .child(label.to_string())
                    .child(icon(IconName::ChevronDown, 14.0, p.muted))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_tasks_bar_menu(sid, cx)));
                let mut wrap = div().relative().flex_none().child(btn);
                if open {
                    let rows = menu_rows(app, "tb", items, true, pick_bar, 36, p, cx);
                    wrap = wrap.child(
                        div().absolute().top_0().left(relative(0.5)).child(
                            deferred(
                                anchored()
                                    .position_mode(AnchoredPositionMode::Local)
                                    .anchor(Anchor::BottomCenter)
                                    .position(point(px(0.0), px(-8.0)))
                                    .child(animate_popover_enter(
                                        ElementId::Name(format!("tkb-pop-{sid}-{}", app.context_menu_seq).into()),
                                        menu_panel(None, MENU_W, rows, p),
                                    )),
                            )
                            .with_priority(36),
                        ),
                    );
                }
                els.push(wrap.into_any_element());
            }
            Node::Sep => {}
        }
    }
    let clear = action_bar_clear("tkb-clear", p)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            this.selected_ids.clear();
            this.tasks_bar_menu = None;
            cx.notify();
        }))
        .into_any_element();
    Some(floating_action_bar(app.action_bar_seq, count, els, clear, p).into_any_element())
}

/* ── Lo que se hace ────────────────────────────────────────────────────── */

impl SchwarckApp {
    fn tasks_query(&self, cx: &gpui::App) -> String {
        self.in_ventas_search.read(cx).value().to_string()
    }

    /// `tasks`: las que se ven con el proyecto, la búsqueda y «Ocultar hechas».
    pub fn tasks_visible_ids(&self, cx: &gpui::App) -> Vec<String> {
        let q = self.tasks_query(cx);
        visible_tasks(&self.work(), &self.tasks_project, &q, self.tasks_hide_done).into_iter().map(|t| t.id.clone()).collect()
    }

    /// Las marcadas que se ven (`pickedTasks` del tablero, `selectedRows` de la lista), en su orden.
    pub fn tasks_picked(&self, cx: &gpui::App) -> Vec<String> {
        let q = self.tasks_query(cx);
        let w = self.work();
        let mut list = visible_tasks(&w, &self.tasks_project, &q, self.tasks_hide_done);
        if !self.tasks_kanban {
            list = list_rows(self, &w, list);
        }
        list.into_iter().filter(|t| self.selected_ids.contains(&t.id)).map(|t| t.id.clone()).collect()
    }

    /// `byCol(col).length`: las que se ven en una columna.
    fn tasks_in_column(&self, status: &str, cx: &gpui::App) -> usize {
        let q = self.tasks_query(cx);
        visible_tasks(&self.work(), &self.tasks_project, &q, self.tasks_hide_done).into_iter().filter(|t| t.status == status).count()
    }

    /// `runningEntry()?.taskId === t.id`.
    pub fn task_timing(&self, id: &str) -> bool {
        self.timer_is_active() && self.timer_task_id.as_deref() == Some(id)
    }

    /// `go('#/tareas/<id>')`: la ficha ocupa la pantalla.
    pub fn open_task_page(&mut self, id: &str, cx: &mut Context<Self>) {
        self.tasks_menu = None;
        self.tasks_sub = None;
        self.tasks_bar_menu = None;
        self.active_combobox = None;
        self.rich_link = None;
        self.task_page = Some(id.to_string());
        self.reset_main_scroll();
        cx.notify();
    }

    /// `go(backTo)`: de vuelta a la lista (con el mismo proyecto, búsqueda y vista).
    pub fn close_task_page(&mut self, cx: &mut Context<Self>) {
        self.task_page = None;
        self.active_combobox = None;
        self.rich_link = None;
        self.reset_main_scroll();
        cx.notify();
    }

    /// `add(status)`: una tarea nueva en el proyecto elegido (no en «Todos» ni «Sin proyecto») que
    /// se abre al momento.
    pub fn add_task(&mut self, status: &str, cx: &mut Context<Self>) {
        let project = if self.tasks_project == "all" || self.tasks_project == "_none" { String::new() } else { self.tasks_project.clone() };
        let task = self.work().new_task(&project, status, "");
        if let Ok(saved) = self.db.save_task(task) {
            self.refresh_data();
            self.open_task_page(&saved.id, cx);
        }
    }

    pub fn set_tasks_project(&mut self, value: &str, cx: &mut Context<Self>) {
        self.active_combobox = None;
        if self.tasks_project != value {
            self.tasks_project = value.to_string();
            self.selected_ids.clear();
        }
        cx.notify();
    }

    pub fn toggle_tasks_hide_done(&mut self, cx: &mut Context<Self>) {
        self.tasks_hide_done = !self.tasks_hide_done;
        self.selected_ids.clear();
        cx.notify();
    }

    /// Tablero o lista (`localStorage['negocio-tareas-vista']`).
    pub fn set_tasks_view(&mut self, kanban: bool, cx: &mut Context<Self>) {
        if self.tasks_kanban == kanban {
            return;
        }
        self.tasks_kanban = kanban;
        let _ = self.db.set_meta(VIEW_META, if kanban { "board" } else { "list" });
        self.selected_ids.clear();
        self.tasks_menu = None;
        self.tasks_sub = None;
        self.tasks_bar_menu = None;
        cx.notify();
    }

    /// Tocar una cabecera: de menor a mayor y, otra vez, al revés.
    pub fn toggle_tasks_sort(&mut self, col: &'static str, cx: &mut Context<Self>) {
        self.tasks_sort = Some(match self.tasks_sort {
            Some((c, SortDir::Asc)) if c == col => (col, SortDir::Desc),
            _ => (col, SortDir::Asc),
        });
        cx.notify();
    }

    /// Un filtro de varias opciones (se queda abierto); vuelve a las 50 primeras.
    pub fn toggle_tasks_filter(&mut self, which: &str, value: &str, cx: &mut Context<Self>) {
        let set = if which == "status" { &mut self.tasks_f_status } else { &mut self.tasks_f_prio };
        if !set.remove(value) {
            set.insert(value.to_string());
        }
        self.tasks_limit = PAGE;
        cx.notify();
    }

    pub fn clear_tasks_filters(&mut self, cx: &mut Context<Self>) {
        self.tasks_f_status.clear();
        self.tasks_f_prio.clear();
        self.tasks_limit = PAGE;
        cx.notify();
    }

    pub fn toggle_tasks_column(&mut self, col: &'static str, cx: &mut Context<Self>) {
        if !self.tasks_hidden.remove(col) {
            self.tasks_hidden.insert(col);
        }
        cx.notify();
    }

    /// Abre (o cierra, si es el mismo «⋮») el menú de una tarea. El clic derecho siempre lo abre.
    pub fn open_task_menu(&mut self, id: &str, at: MenuAt, board: bool, cx: &mut Context<Self>) {
        let next = TaskMenu { id: id.to_string(), at, board };
        let same = self.tasks_menu.as_ref() == Some(&next);
        self.close_floating_menus(cx);
        if !same || matches!(at, MenuAt::Point(_)) {
            self.tasks_menu = Some(next);
            self.tasks_sub = None;
            self.context_menu_seq = self.context_menu_seq.wrapping_add(1);
        }
        cx.notify();
    }

    pub fn toggle_tasks_bar_menu(&mut self, which: &'static str, cx: &mut Context<Self>) {
        let open = self.tasks_bar_menu != Some(which);
        self.close_floating_menus(cx);
        self.tasks_bar_menu = open.then_some(which);
        if open {
            self.context_menu_seq = self.context_menu_seq.wrapping_add(1);
        }
        cx.notify();
    }

    /// Soltar una tarjeta: va a la columna y al sitio que marcaba el hueco.
    pub fn board_drop(&mut self, id: &str, cx: &mut Context<Self>) {
        let drop = self.tasks_drop.take();
        self.tasks_drag = None;
        match drop {
            Some((status, index)) => self.board_move(id, status, index, cx),
            None => cx.notify(),
        }
    }

    /// `Board.move`: `setTaskStatus`, la columna de destino se numera de 10 en 10 con la tarea en su
    /// sitio y, si cambió de estado, «WEB-3 → En curso».
    pub fn board_move(&mut self, key: &str, status: &str, index: usize, cx: &mut Context<Self>) {
        let q = self.tasks_query(cx);
        let (orders, label) = {
            let w = self.work();
            let Some(task) = w.task(key) else { return };
            let mut sorted = visible_tasks(&w, &self.tasks_project, &q, self.tasks_hide_done);
            sort_by_order(&mut sorted);
            (board_orders(&sorted, key, status, index), w.task_key(task))
        };
        let all = self.snapshot.tasks.clone();
        let Some(mut task) = all.iter().find(|t| t.id == key).cloned() else { return };
        let before = task.status.clone();
        work::set_task_status(&mut task, status, &all);
        for (id, order) in orders {
            if id == key {
                task.order = order;
            } else if let Some(t) = all.iter().find(|t| t.id == id)
                && t.order != order
            {
                let mut t = t.clone();
                t.order = order;
                let _ = self.db.save_task(t);
            }
        }
        let _ = self.db.save_task(task);
        self.refresh_data();
        if before != status {
            self.push_toast(format!("{label} → {}", task_status_label(status)), Tone::Default, cx);
        } else {
            cx.notify();
        }
    }

    fn patch_tasks(&mut self, ids: &[String], f: impl Fn(&mut Task)) {
        for id in ids {
            if let Some(mut t) = self.snapshot.tasks.iter().find(|t| &t.id == id).cloned() {
                f(&mut t);
                let _ = self.db.save_task(t);
            }
        }
        self.refresh_data();
    }

    /// `runTaskAction` (y `act`): la acción del menú o de la barra sobre una o varias tareas.
    /// Desde la barra, lo que cambia las tareas suelta la selección; abrir, cronometrar, copiar o
    /// eliminar (que se confirma aparte), no.
    pub fn run_task_action(&mut self, action: &str, ids: &[String], from_bar: bool, _window: &mut Window, cx: &mut Context<Self>) {
        let (kind, value) = split_action(action);
        let today = today_iso();
        let (toast, first_id, first_project, heading, ids) = {
            let w = self.work();
            let list: Vec<&Task> = ids.iter().filter_map(|id| w.task(id)).collect();
            let Some(first) = list.first() else { return };
            let heading = if list.len() == 1 { format!("¿Eliminar «{}»?", title_of(first)) } else { format!("¿Eliminar {} tareas?", list.len()) };
            let ids: Vec<String> = list.iter().map(|t| t.id.clone()).collect();
            (action_toast(kind, value, &list, &w, &today), first.id.clone(), first.project_id.clone(), heading, ids)
        };
        let n = ids.len();
        match kind {
            "open" => self.open_task_page(&first_id, cx),
            "timer" => {
                if value == "stop" {
                    let saved = self.task_timer_finish();
                    let msg = match saved {
                        Some(m) => format!("Guardado: {}.", duration_text(m)),
                        None => "Menos de un minuto: no se guardó.".to_string(),
                    };
                    self.push_toast(msg, Tone::Default, cx);
                } else {
                    self.task_timer_start(&first_id, &first_project, cx);
                    self.push_toast(toast.unwrap_or_default(), Tone::Success, cx);
                }
            }
            "status" => {
                for id in &ids {
                    let _ = self.db.set_task_status(id, value);
                }
                self.refresh_data();
                self.push_toast(toast.unwrap_or_default(), Tone::Default, cx);
            }
            "prio" => {
                self.patch_tasks(&ids, |t| t.priority = value.to_string());
                self.push_toast(toast.unwrap_or_default(), Tone::Default, cx);
            }
            "project" => {
                for id in &ids {
                    let _ = self.db.move_task(id, value);
                }
                self.refresh_data();
                self.push_toast(toast.unwrap_or_default(), Tone::Default, cx);
            }
            "due" => {
                let date = due_date_for(value, &today);
                self.patch_tasks(&ids, |t| t.due_date = date.clone());
                self.push_toast(toast.unwrap_or_default(), Tone::Default, cx);
            }
            "dup" => {
                // Una a una: cada copia toma el número siguiente de su proyecto.
                for id in &ids {
                    let copy = {
                        let w = self.work();
                        w.task(id).map(|t| duplicate_of(t, &w, uid))
                    };
                    if let Some(c) = copy {
                        let _ = self.db.save_task(c);
                        self.refresh_data();
                    }
                }
                self.push_toast(toast.unwrap_or_default(), Tone::Success, cx);
            }
            "link" => {
                cx.write_to_clipboard(ClipboardItem::new_string(format!("{WEB_ADMIN}#/tareas/{first_id}")));
                self.push_toast("Enlace copiado", Tone::Success, cx);
            }
            "delete" => self.request_delete(
                ConfirmDelete {
                    table: "crm_tasks",
                    ids,
                    heading,
                    message: "Con sus subtareas. Las horas registradas se quedan, sin tarea.".into(),
                    close_editor: false,
                },
                cx,
            ),
            _ => {}
        }
        if from_bar && n > 0 && !matches!(kind, "open" | "timer" | "link" | "delete") {
            self.selected_ids.clear();
        }
        cx.notify();
    }

    /* ── El temporizador de una tarea (`startTimer` / `stopTimer`) ─────── */

    /// `stopTimer({ quiet: true })`: guarda lo hecho en la tarea (o proyecto) del cronómetro;
    /// menos de un minuto no se guarda. Devuelve los minutos guardados.
    pub fn task_timer_finish(&mut self) -> Option<f64> {
        if !self.timer_is_active() {
            return None;
        }
        let secs = self.timer_elapsed_secs();
        self.timer_started_at = None;
        self.timer_paused_secs = 0;
        if secs < 60 {
            return None;
        }
        let minutes = (secs as f64 / 60.0).round();
        let entry = {
            let w = self.work();
            let task = self.timer_task_id.as_deref().and_then(|id| w.task(id));
            let project = task.map(|t| t.project_id.clone()).filter(|id| !id.is_empty()).or_else(|| self.timer_project_id.clone()).unwrap_or_default();
            let mut e = work::new_entry(&project, task.map_or("", |t| t.id.as_str()), "", minutes, "");
            e.billable = self.timer_billable;
            e
        };
        let _ = self.db.save_time_entry(entry);
        self.refresh_data();
        Some(minutes)
    }

    /// `startTimer({ projectId, taskId })`: para el que hubiera (guardándolo) y arranca con esta tarea.
    pub fn task_timer_start(&mut self, task_id: &str, project_id: &str, cx: &mut Context<Self>) {
        // El contador que ya corre sigue sirviendo (solo se para si ve el cronómetro quieto).
        let ticking = self.timer_started_at.is_some();
        self.task_timer_finish();
        self.timer_task_id = Some(task_id.to_string());
        self.timer_project_id = (!project_id.is_empty()).then(|| project_id.to_string());
        self.timer_paused_secs = 0;
        self.timer_started_at = Some(std::time::Instant::now());
        if !ticking {
            self.spawn_timer_ticker(cx);
        }
        cx.notify();
    }

    /// El botón de la ficha: «Parar» guarda y avisa; «Iniciar temporizador» para el que hubiera.
    pub fn toggle_task_timer(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.task_timing(id) {
            let msg = match self.task_timer_finish() {
                Some(m) => format!("Guardado: {}", duration_text(m)),
                None => "Menos de un minuto: no se guardó.".to_string(),
            };
            self.push_toast(msg, Tone::Default, cx);
        } else {
            let project = self.snapshot.tasks.iter().find(|t| t.id == id).map(|t| t.project_id.clone()).unwrap_or_default();
            self.task_timer_start(id, &project, cx);
            self.push_toast("Temporizador en marcha", Tone::Default, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::models::{Customer, DocRecord, Project, TimeEntry};
    use std::collections::BTreeSet;

    fn task(id: &str, num: u64, project: &str, status: &str, order: f64) -> Task {
        Task { id: id.into(), num, project_id: project.into(), status: status.into(), order, title: format!("Tarea {id}"), ..Default::default() }
    }

    fn with_work<R>(tasks: &[Task], f: impl FnOnce(&Work) -> R) -> R {
        let projects = vec![Project { id: "p1".into(), name: "Web".into(), code: "WEB".into(), ..Default::default() }];
        let time: Vec<TimeEntry> = Vec::new();
        let docs: Vec<DocRecord> = Vec::new();
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, tasks, &time, &docs, &customers, &Default::default());
        f(&w)
    }

    #[test]
    fn visible_tasks_filters_like_tareas_jsx() {
        let mut sub = task("s", 3, "p1", "todo", 1.0);
        sub.parent_id = "a".into();
        let mut done = task("d", 4, "p1", "done", 1.0);
        done.description = "Café con leche".into();
        let tasks = vec![task("a", 1, "p1", "todo", 2.0), task("b", 0, "", "doing", 1.0), sub, done];
        with_work(&tasks, |w| {
            let ids = |p: &str, q: &str, hide: bool| visible_tasks(w, p, q, hide).into_iter().map(|t| t.id.as_str()).collect::<Vec<_>>();
            assert_eq!(ids("all", "", false), vec!["a", "b", "d"]);
            assert_eq!(ids("_none", "", false), vec!["b"]);
            assert_eq!(ids("p1", "", true), vec!["a"]);
            assert_eq!(ids("all", "web-1", false), vec!["a"]);
            assert_eq!(ids("all", "cafe", false), vec!["d"]);
        });
    }

    #[test]
    fn board_move_renumbers_the_column() {
        let tasks = vec![task("a", 1, "p1", "todo", 5.0), task("b", 2, "p1", "todo", 7.0), task("c", 3, "p1", "doing", 1.0)];
        let mut sorted: Vec<&Task> = tasks.iter().collect();
        sort_by_order(&mut sorted);
        assert_eq!(board_orders(&sorted, "c", "todo", 1), vec![("a".into(), 10.0), ("c".into(), 20.0), ("b".into(), 30.0)]);
        assert_eq!(board_orders(&sorted, "a", "todo", 9), vec![("b".into(), 10.0), ("a".into(), 20.0)]);
        assert_eq!(board_orders(&sorted, "a", "done", 0), vec![("a".into(), 10.0)]);
    }

    #[test]
    fn actions_and_their_toasts() {
        let tasks = vec![task("a", 1, "p1", "todo", 1.0), task("b", 2, "p1", "todo", 2.0)];
        with_work(&tasks, |w| {
            let one = [&tasks[0]];
            let two = [&tasks[0], &tasks[1]];
            let today = "2026-12-07";
            assert_eq!(split_action("status:done"), ("status", "done"));
            assert_eq!(split_action("dup"), ("dup", ""));
            assert_eq!(action_toast("status", "done", &one, w, today).as_deref(), Some("WEB-1 → Hecho"));
            assert_eq!(action_toast("status", "review", &two, w, today).as_deref(), Some("2 tareas → Revisión"));
            assert_eq!(action_toast("prio", "high", &one, w, today).as_deref(), Some("Prioridad alta"));
            assert_eq!(action_toast("prio", "", &one, w, today).as_deref(), Some("Sin prioridad"));
            assert_eq!(action_toast("project", "", &two, w, today).as_deref(), Some("2 tareas → sin proyecto"));
            assert_eq!(action_toast("project", "p1", &one, w, today).as_deref(), Some("1 tarea → Web"));
            assert_eq!(action_toast("due", "tomorrow", &one, w, today).as_deref(), Some("Vence el 8 dic"));
            assert_eq!(action_toast("due", "", &one, w, today).as_deref(), Some("Sin fecha"));
            assert_eq!(action_toast("dup", "", &two, w, today).as_deref(), Some("2 tareas duplicadas"));
            assert_eq!(action_toast("timer", "start", &one, w, today).as_deref(), Some("Cronometrando WEB-1"));
            assert_eq!(action_toast("timer", "stop", &one, w, today), None);
            assert_eq!(due_date_for("week", today), "2026-12-14");
        });
    }

    #[test]
    fn duplicate_keeps_what_the_web_copies() {
        let mut t = task("a", 1, "p1", "done", 1.0);
        t.priority = "high".into();
        t.value = 50.0;
        t.checklist = vec![TaskCheck { id: "c1".into(), text: "Logo".into(), done: true, ..Default::default() }];
        let tasks = vec![t.clone()];
        with_work(&tasks, |w| {
            let copy = duplicate_of(&t, w, || "nuevo".into());
            assert_eq!(copy.status, "todo");
            assert_eq!(copy.title, "Tarea a (copia)");
            assert_eq!(copy.num, 2);
            assert_eq!((copy.priority.as_str(), copy.value), ("high", 50.0));
            assert_eq!(copy.checklist[0].id, "nuevo");
            assert!(!copy.checklist[0].done && copy.checklist[0].text == "Logo");
        });
    }

    #[test]
    fn list_helpers() {
        let mut t = task("a", 1, "p1", "todo", 1.0);
        t.checklist = vec![TaskCheck { done: true, ..Default::default() }, TaskCheck::default()];
        assert_eq!(list_subtitle(&t, 1).as_deref(), Some("1/2 del checklist · 1 subtarea"));
        assert_eq!(list_subtitle(&Task::default(), 0), None);
        t.due_date = "2026-12-01".into();
        assert!(is_overdue(&t, "2026-12-07"));
        t.status = "done".into();
        assert!(!is_overdue(&t, "2026-12-07"));
        let none: BTreeSet<String> = BTreeSet::new();
        let only_none: BTreeSet<String> = ["_none".to_string()].into_iter().collect();
        assert!(list_filter_match(&Task::default(), &none, &only_none));
        t.priority = "high".into();
        assert!(!list_filter_match(&t, &none, &only_none));
        let high: BTreeSet<String> = ["high".to_string()].into_iter().collect();
        assert!(list_filter_match(&t, &none, &high));
        assert_eq!(priorities_desc().map(|p| p.0).collect::<Vec<_>>(), ["high", "medium", "low"]);
    }

    fn menu_ids(nodes: &[Node]) -> Vec<String> {
        shown_nodes(nodes)
            .into_iter()
            .map(|n| match n {
                Node::Sep => "-".to_string(),
                Node::Item(it) => it.id.clone(),
                Node::Sub { id, .. } => format!("{id}>"),
            })
            .collect()
    }

    #[test]
    fn menus_follow_task_menu_and_menu_nodes() {
        let p = AppTheme::Light.palette();
        let projects = vec![Project { id: "p1".into(), name: "Web".into(), ..Default::default() }];
        let t = task("a", 1, "p1", "todo", 1.0);
        assert_eq!(
            menu_ids(&task_menu(&t, &projects, false, false, p)),
            ["open", "timer:start", "-", "status>", "prio>", "project>", "due>", "-", "dup", "link", "-", "delete"]
        );
        assert_eq!(
            menu_ids(&board_menu(&t, &projects, true, false, p)),
            ["open", "select", "move>", "-", "timer:stop", "-", "prio>", "project>", "due>", "-", "dup", "link", "-", "delete"]
        );
        // «Mover a ›» del tablero: las otras columnas, con su icono.
        let Node::Sub { items, .. } = &board_menu(&t, &projects, false, true, p)[2] else { panic!() };
        assert_eq!(menu_ids(items), ["move:request", "move:doing", "move:review", "move:done"]);
        let Node::Item(sel) = &board_menu(&t, &projects, false, true, p)[1] else { panic!() };
        assert_eq!(sel.label, "Quitar de la selección");
        // Prioridad: de la más alta a la más baja, «Sin prioridad» aparte; la barra no marca nada.
        assert_eq!(menu_ids(&prio_items(Some("medium"), p)), ["prio:high", "prio:medium", "prio:low", "-", "prio:"]);
        assert!(prio_items(None, p).iter().all(|n| !matches!(n, Node::Item(it) if it.checked)));
        assert_eq!(menu_ids(&project_items(&projects, Some(""))), ["project:p1", "-", "project:"]);
        let Node::Item(none) = &due_items(false)[4] else { panic!() };
        assert!(none.disabled && none.label == "Sin fecha");
        assert_eq!(menu_ids(&bulk_actions(&projects, p)), ["status:done", "status>", "prio>", "project>", "due>", "dup", "delete"]);
        // Separadores: ni al principio, ni al final, ni dos seguidos.
        let odd = vec![Node::Sep, Item::new("a", "A").into(), Node::Sep, Node::Sep, Item::new("b", "B").into(), Node::Sep];
        assert_eq!(menu_ids(&odd), ["a", "-", "b"]);
    }

    #[test]
    fn card_shows_key_project_tags_and_counts() {
        let mut t = task("a", 1, "p1", "doing", 1.0);
        t.priority = "high".into();
        t.due_date = "2026-12-01".into();
        t.checklist = vec![TaskCheck { done: true, ..Default::default() }, TaskCheck::default(), TaskCheck::default(), TaskCheck::default()];
        t.comments = vec![Default::default(), Default::default()];
        let mut sub = task("s", 2, "p1", "todo", 1.0);
        sub.parent_id = "a".into();
        let tasks = vec![t.clone(), sub];
        with_work(&tasks, |w| {
            let d = CardData::of(&t, w, "2026-12-07");
            assert_eq!(d.desc, "WEB-1 · Web");
            assert_eq!(d.tags, vec![("Alta".to_string(), Tone::Danger), ("1 dic".to_string(), Tone::Danger)]);
            assert_eq!(d.progress, Some(0.25));
            assert_eq!((d.comments, d.subtasks, d.done), (2, 1, false));
        });
    }

    #[test]
    fn list_sorts_like_the_data_grid() {
        let mut a = task("a", 1, "p1", "done", 1.0);
        a.title = "Árbol".into();
        let mut b = task("b", 2, "p1", "todo", 2.0);
        b.title = "tarea 10".into();
        let mut c = task("c", 3, "p1", "request", 3.0);
        c.title = "tarea 9".into();
        let tasks = vec![a, b, c];
        with_work(&tasks, |w| {
            let mut list: Vec<&Task> = tasks.iter().collect();
            sort_tasks(&mut list, "title", SortDir::Asc, w);
            assert_eq!(list.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "c", "b"]);
            sort_tasks(&mut list, "status", SortDir::Desc, w);
            assert_eq!(list.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        });
    }
}
