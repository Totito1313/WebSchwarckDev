//! `Kanban`, `KanbanColumn` y `KanbanCard` cerrados (`#[derive(IntoElement)]` + `RenderOnce`)
//! de `schwarck-ui` (Fase 4 de `PLAN_UX_COMPONENTES.md`, cierra #31 y #32).
//!
//! Unifica los tableros de Tareas, Leads (Embudo) y Marketing (Tablero) sobre un mismo contenedor
//! horizontal con sombra lateral fija (`KANBAN_SHADOW = 72 px`), desplazamiento suave `Shift+rueda`
//! / touchpad, columnas homogéneas y tarjetas con `StatusPill` y menú unificado (`Menu`).

use crate::buttons::{BtnVariant, resolve_button_colors};
use crate::components::{kanban_column_header, kanban_drop_hint};
use crate::feedback::{Pressable, ScrollAxis, scroll_shadow};
use crate::icons::{IconName, icon};
use crate::motion::{animate_fill, animate_row_enter};
use crate::overlays::{Menu, MenuItem, MenuPlacement};
use crate::tokens::{ControlSize, Palette, Radius, Space, TextStyle, Tone, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, RenderOnce, ScrollEvent, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, point, px, relative,
};
use std::rc::Rc;

/// Ancho estándar de la sombra lateral en todos los tableros Kanban.
pub const KANBAN_SHADOW: f32 = 72.0;

/// Cuánto avanza el tablero con cada flecha lateral: una columna.
pub const KANBAN_STEP: f32 = 280.0;

type ScrollFn = Box<dyn Fn(&ScrollEvent, &mut Window, &mut App) + 'static>;
type StepFn = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type StatefulWrap = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div> + 'static>;
type ActionFn = Rc<dyn Fn(&mut Window, &mut App)>;
type PickMenuFn = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Aro de foco / selección de 2 px (mismo que `ring-2` de HeroUI).
pub fn kanban_ring(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(2.0),
        inset: false,
    }
}

/// Hueco discontinuo del alto de la tarjeta que indica dónde caerá al soltar.
pub fn kanban_drop_slot(height_px: f32, p: Palette) -> AnyElement {
    div()
        .w_full()
        .h(px(height_px.max(48.0)))
        .flex_none()
        .rounded(px(20.0))
        .border_2()
        .border_dashed()
        .border_color(p.accent.opacity(0.6))
        .bg(p.accent.opacity(0.08))
        .into_any_element()
}

/// Botón discreto al pie de una columna Kanban (p. ej. «Nueva tarea»).
pub fn kanban_add_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    p: Palette,
) -> AnyElement {
    let hover = resolve_button_colors(BtnVariant::Ghost, p).1;
    div()
        .id(id)
        .w_full()
        .h_control(ControlSize::Sm)
        .px_token(Space::M)
        .rounded_token(Radius::Pill)
        .flex()
        .items_center()
        .justify_start()
        .gap_token(Space::S)
        .text_token(TextStyle::BodyStrong)
        .text_color(p.muted)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(IconName::Plus, 16.0, p.muted))
        .child(label.into())
        .on_click(move |_ev, window, cx| on_click(window, cx))
        .into_any_element()
}

/// Contenedor horizontal del tablero Kanban: siempre incluye sombra lateral (`KANBAN_SHADOW`),
/// pista `ScrollHandle` opcional y captura de `Shift+rueda` / touchpad.
#[derive(IntoElement)]
pub struct Kanban {
    id: SharedString,
    scroll_selector: Option<SharedString>,
    cols_selector: Option<SharedString>,
    handle: Option<ScrollHandle>,
    on_scroll: Option<ScrollFn>,
    on_step: Option<StepFn>,
    top_pad: f32,
    min_height: f32,
    columns: Vec<AnyElement>,
    p: Palette,
}

impl Kanban {
    pub fn new(id: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            id: id.into(),
            scroll_selector: None,
            cols_selector: None,
            handle: None,
            on_scroll: None,
            on_step: None,
            top_pad: 0.0,
            min_height: 0.0,
            columns: Vec::new(),
            p,
        }
    }

    pub fn scroll_selector(mut self, sel: impl Into<SharedString>) -> Self {
        self.scroll_selector = Some(sel.into());
        self
    }

    pub fn cols_selector(mut self, sel: impl Into<SharedString>) -> Self {
        self.cols_selector = Some(sel.into());
        self
    }

    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    pub fn on_scroll(mut self, f: impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_scroll = Some(Box::new(f));
        self
    }

    /// Flechas a los lados cuando quedan columnas fuera: con un ratón sin rueda lateral, la rueda
    /// baja la página y estas mueven el tablero. Recibe lo que hay que desplazarlo.
    pub fn on_step(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_step = Some(Rc::new(f));
        self
    }

    /// Margen superior para círculos flotantes sobre la esquina superior de las tarjetas (Tareas).
    pub fn top_pad(mut self, px_val: f32) -> Self {
        self.top_pad = px_val.max(0.0);
        self
    }

    /// Alto mínimo del tablero: lo que queda de ventana, para que no acabe en un hueco negro.
    pub fn min_height(mut self, px_val: f32) -> Self {
        self.min_height = px_val.max(0.0);
        self
    }

    pub fn columns(mut self, cols: Vec<AnyElement>) -> Self {
        self.columns = cols;
        self
    }

    pub fn column(mut self, col: impl IntoElement) -> Self {
        self.columns.push(col.into_any_element());
        self
    }
}

/// Flecha redonda sobre el borde de un tablero.
fn kanban_arrow(id: String, ico: IconName, dx: f32, step: StepFn, p: Palette) -> Stateful<Div> {
    let sel = id.clone();
    div()
        .id(ElementId::Name(id.into()))
        .debug_selector(move || sel)
        .absolute()
        .top(Space::S.px())
        .size(ControlSize::Md.height_px())
        .rounded_token(Radius::Pill)
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_tertiary))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(ico, 16.0, p.fg))
        .on_click(move |_ev, window, cx| step(dx, window, cx))
}

impl RenderOnce for Kanban {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        // Lo que queda fuera se sabe tras medir el tablero una vez: se vuelve a pintar entonces.
        let measured = window.use_keyed_state(ElementId::Name(format!("{}-measured", self.id).into()), cx, |_, _| false);
        if !*measured.read(cx) {
            measured.update(cx, |m, _| *m = true);
            window.request_animation_frame();
        }
        let mut arrows: Vec<AnyElement> = Vec::new();
        if let (Some(h), Some(step)) = (self.handle.as_ref(), self.on_step) {
            let (scrolled, total) = (-f32::from(h.offset().x), f32::from(h.max_offset().x));
            if total > 1.0 && scrolled > 4.0 {
                arrows.push(kanban_arrow(format!("{}-prev", self.id), IconName::ChevronLeft, KANBAN_STEP, step.clone(), p).left(Space::S.px()).into_any_element());
            }
            if total > 1.0 && scrolled < total - 4.0 {
                arrows.push(kanban_arrow(format!("{}-next", self.id), IconName::ChevronRight, -KANBAN_STEP, step, p).right(Space::S.px()).into_any_element());
            }
        }
        let ss_id = ElementId::Name(format!("{}-ss", self.id).into());
        let scroll_id = ElementId::Name(self.id.clone());

        let mut cols_row = div()
            .flex()
            .flex_none()
            .min_w_full()
            .min_h(px(self.min_height))
            .items_stretch()
            .gap_token(Space::M)
            .px_token(Space::Xs)
            .when(self.top_pad > 0.0, |d| d.pt(px(self.top_pad)))
            .children(self.columns);
        if let Some(csel) = self.cols_selector {
            cols_row = cols_row.debug_selector(move || csel.to_string());
        }

        let mut scroller = div()
            .id(scroll_id)
            .w_full()
            .min_w(px(0.0))
            .flex()
            .overflow_x_scroll()
            .pb_token(Space::M)
            .when_some(self.handle.as_ref(), |d, h| d.track_scroll(h))
            .child(cols_row);

        if let Some(ssel) = self.scroll_selector {
            scroller = scroller.debug_selector(move || ssel.to_string());
        }
        if let Some(cb) = self.on_scroll {
            scroller = scroller.on_scroll(move |ev, window, cx| cb(ev, window, cx));
        }

        let mut wrapped = scroll_shadow(ss_id, scroller, ScrollAxis::Horizontal, p.bg).depth(KANBAN_SHADOW);
        if let Some(h) = self.handle.as_ref() {
            wrapped = wrapped.handle(h);
        }
        div().relative().w_full().child(wrapped).children(arrows)
    }
}

/// Columna cerrada de un tablero [`Kanban`]: cabecera con icono/tono/contador/meta, cuerpo de
/// tarjetas (con aviso «Suelta aquí» si está vacía), aro de destino y pie opcional.
#[derive(IntoElement)]
pub struct KanbanColumn {
    id: SharedString,
    title: SharedString,
    count: usize,
    meta: Option<SharedString>,
    ico: IconName,
    tone: Tone,
    width: f32,
    dragging: bool,
    drop_active: bool,
    cards: Vec<AnyElement>,
    footer: Option<AnyElement>,
    on_list: Option<StatefulWrap>,
    on_column: Option<StatefulWrap>,
    p: Palette,
}

impl KanbanColumn {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        count: usize,
        ico: IconName,
        tone: Tone,
        p: Palette,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            count,
            meta: None,
            ico,
            tone,
            width: 268.0,
            dragging: false,
            drop_active: false,
            cards: Vec::new(),
            footer: None,
            on_list: None,
            on_column: None,
            p,
        }
    }

    pub fn width(mut self, width_px: f32) -> Self {
        self.width = width_px.clamp(220.0, 340.0);
        self
    }

    pub fn meta(mut self, text: Option<SharedString>) -> Self {
        self.meta = text.filter(|s| !s.is_empty());
        self
    }

    pub fn dragging(mut self, yes: bool) -> Self {
        self.dragging = yes;
        self
    }

    pub fn drop_active(mut self, yes: bool) -> Self {
        self.drop_active = yes;
        self
    }

    pub fn cards(mut self, cards: Vec<AnyElement>) -> Self {
        self.cards = cards;
        self
    }

    pub fn footer(mut self, el: impl IntoElement) -> Self {
        self.footer = Some(el.into_any_element());
        self
    }

    /// Conecta manejadores tipados (`on_drag_move`, `on_drop`) sobre la lista interior de tarjetas.
    pub fn on_list(mut self, f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.on_list = Some(Box::new(f));
        self
    }

    /// Conecta manejadores tipados (`drag_over`, `on_drag_move`, `on_drop`) sobre toda la columna.
    pub fn on_column(mut self, f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.on_column = Some(Box::new(f));
        self
    }
}

impl RenderOnce for KanbanColumn {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let list_id = ElementId::Name(format!("{}-list", self.id).into());
        let col_id = ElementId::Name(self.id);

        let mut cards = self.cards;
        if cards.is_empty() && !self.dragging {
            cards.push(kanban_drop_hint(p).into_any_element());
        }

        let mut list = div()
            .id(list_id)
            .flex_1()
            .min_h(px(64.0))
            .flex()
            .flex_col()
            .gap_token(Space::S)
            .children(cards);
        if let Some(attach) = self.on_list {
            list = attach(list);
        }

        let mut col = div()
            .id(col_id)
            // Al menos su ancho; si sobra sitio, las columnas se lo reparten y no queda un hueco.
            .w(px(self.width))
            .flex_grow_1()
            .flex_shrink_0()
            .rounded(px(28.0))
            .bg(p.surface_secondary)
            .p_token(Space::S)
            .flex()
            .flex_col()
            .child(kanban_column_header(self.title, self.count, self.meta, self.ico, self.tone, p))
            .child(list);

        if let Some(ft) = self.footer {
            col = col.child(div().pt_token(Space::S).child(ft));
        }
        if self.drop_active {
            col = col.shadow(vec![kanban_ring(p.accent.opacity(0.5))]);
        }
        if let Some(attach) = self.on_column {
            col = attach(col);
        }
        col
    }
}

struct SelectableSpec {
    id: SharedString,
    selected: bool,
    selecting: bool,
    on_toggle: ActionFn,
}

enum DotsMenuSpec {
    Unified {
        id: SharedString,
        open: bool,
        seq: u64,
        width: f32,
        items: Vec<MenuItem>,
        on_toggle: ActionFn,
        on_pick: PickMenuFn,
    },
    Custom {
        id: SharedString,
        open: bool,
        on_toggle: ActionFn,
        popover: Option<AnyElement>,
    },
}

/// Tarjeta cerrada de [`Kanban`]: superficie HeroUI (`rounded-[20px]`), elevación al pasar el ratón,
/// selección opcional, menú «⋮», avance, fichas, contadores y [`crate::display::StatusPill`] al pie.
#[derive(IntoElement)]
pub struct KanbanCard {
    id: SharedString,
    title: SharedString,
    index: usize,
    done: bool,
    grab_cursor: bool,
    leading: Option<AnyElement>,
    leading_top: bool,
    subtitle: Option<SharedString>,
    chips: Vec<AnyElement>,
    progress: Option<f64>,
    status: Option<AnyElement>,
    meta: Vec<AnyElement>,
    selectable: Option<SelectableSpec>,
    menu: Option<DotsMenuSpec>,
    extra_overlay: Option<AnyElement>,
    on_card: Option<StatefulWrap>,
    p: Palette,
}

impl KanbanCard {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, p: Palette) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            index: 0,
            done: false,
            grab_cursor: false,
            leading: None,
            leading_top: false,
            subtitle: None,
            chips: Vec::new(),
            progress: None,
            status: None,
            meta: Vec::new(),
            selectable: None,
            menu: None,
            extra_overlay: None,
            on_card: None,
            p,
        }
    }

    pub fn index(mut self, ix: usize) -> Self {
        self.index = ix;
        self
    }

    pub fn done(mut self, yes: bool) -> Self {
        self.done = yes;
        self
    }

    pub fn grab_cursor(mut self, yes: bool) -> Self {
        self.grab_cursor = yes;
        self
    }

    pub fn leading(mut self, el: impl IntoElement) -> Self {
        self.leading = Some(el.into_any_element());
        self
    }

    /// Alinea el elemento `leading` a la primera línea del título (ideal para puntos de color).
    pub fn leading_top(mut self, yes: bool) -> Self {
        self.leading_top = yes;
        self
    }

    pub fn subtitle(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.subtitle = Some(s);
        }
        self
    }

    pub fn chips(mut self, chips: Vec<AnyElement>) -> Self {
        self.chips = chips;
        self
    }

    pub fn progress(mut self, ratio: Option<f64>) -> Self {
        self.progress = ratio;
        self
    }

    /// Píldora de estado interactiva (`StatusPill`) en el pie izquierdo de la tarjeta.
    pub fn status(mut self, pill: impl IntoElement) -> Self {
        self.status = Some(pill.into_any_element());
        self
    }

    pub fn meta(mut self, items: Vec<AnyElement>) -> Self {
        self.meta = items;
        self
    }

    pub fn selectable(
        mut self,
        id: impl Into<SharedString>,
        selected: bool,
        selecting: bool,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.selectable = Some(SelectableSpec {
            id: id.into(),
            selected,
            selecting,
            on_toggle: Rc::new(on_toggle),
        });
        self
    }

    /// Menú «⋮» con [`Menu`] unificado del kit.
    #[allow(clippy::too_many_arguments)]
    pub fn menu(
        mut self,
        dots_id: impl Into<SharedString>,
        open: bool,
        seq: u64,
        width: f32,
        items: Vec<MenuItem>,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
        on_pick: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu = Some(DotsMenuSpec::Unified {
            id: dots_id.into(),
            open,
            seq,
            width,
            items,
            on_toggle: Rc::new(on_toggle),
            on_pick: Rc::new(on_pick),
        });
        self
    }

    /// Menú «⋮» con un desplegable existente (p. ej. submenús anidados de Tareas).
    pub fn custom_menu(
        mut self,
        dots_id: impl Into<SharedString>,
        open: bool,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
        popover: Option<AnyElement>,
    ) -> Self {
        self.menu = Some(DotsMenuSpec::Custom {
            id: dots_id.into(),
            open,
            on_toggle: Rc::new(on_toggle),
            popover,
        });
        self
    }

    pub fn extra_overlay(mut self, el: Option<AnyElement>) -> Self {
        self.extra_overlay = el;
        self
    }

    /// Conecta eventos de tarjeta (`on_click`, `on_mouse_down`, `on_drag`, `on_drag_move`).
    pub fn on_card(mut self, f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.on_card = Some(Box::new(f));
        self
    }
}

impl RenderOnce for KanbanCard {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let group: SharedString = format!("kc-g-{}", self.id).into();
        let selected = self.selectable.as_ref().is_some_and(|s| s.selected);

        let mut shadow = p.surface_shadow();
        let mut hover_shadow = p.overlay_shadow();
        if selected {
            shadow.push(kanban_ring(p.accent));
            hover_shadow.push(kanban_ring(p.accent));
        }

        let mut title_el = div()
            .min_w(px(0.0))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.375))
            .child(self.title);
        title_el = if self.done {
            title_el.text_color(p.muted).line_through()
        } else {
            title_el.text_color(p.fg)
        };

        let mut title_col = div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(2.0)).child(title_el);
        if let Some(sub) = self.subtitle {
            title_col = title_col.child(div().line_clamp(2).text_token(TextStyle::Caption).text_color(p.muted).child(sub));
        }

        let head: AnyElement = if let Some(lead) = self.leading {
            let row = div()
                .flex()
                .min_w(px(0.0))
                .gap_token(Space::S)
                .pr(px(24.0))
                .child(lead)
                .child(title_col);
            if self.leading_top { row.items_start() } else { row.items_center() }.into_any_element()
        } else {
            div().pr(px(24.0)).child(title_col).into_any_element()
        };

        let mut body = div().flex().flex_col().gap(px(10.0)).p_token(Space::M).child(head);
        if !self.chips.is_empty() {
            body = body.child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(self.chips));
        }
        if let Some(ratio) = self.progress {
            let clamped = if ratio.is_finite() { ratio.clamp(0.0, 1.0) as f32 } else { 0.0 };
            let pct = (clamped * 100.0).round() as i64;
            let track = div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(p.surface_tertiary)
                .overflow_hidden()
                .child(animate_fill(format!("kc-bar-{}", self.id), clamped, div().h_full().rounded(px(2.0)).bg(p.accent)));
            body = body.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_token(Space::Xs)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child(format!("{pct}%")),
                    )
                    .child(track),
            );
        }
        if self.status.is_some() || !self.meta.is_empty() {
            let left = self.status.unwrap_or_else(|| div().into_any_element());
            let mut footer = div().flex().items_center().justify_between().gap_token(Space::S).child(left);
            if !self.meta.is_empty() {
                footer = footer.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_token(TextStyle::Caption)
                        .text_color(p.muted)
                        .children(self.meta),
                );
            }
            body = body.child(footer);
        }

        let enter_id = ElementId::Name(format!("kc-in-{}", self.id).into());
        let mut card = div()
            .id(ElementId::Name(self.id.clone()))
            .group(group.clone())
            .relative()
            .w_full()
            .rounded(px(20.0))
            .bg(p.surface)
            .shadow(shadow)
            .hover(move |s| s.shadow(hover_shadow));
        card = if self.grab_cursor { card.cursor_grab() } else { card.cursor_pointer() };
        card = card.child(animate_row_enter(enter_id, self.index, body));

        if let Some(sel_spec) = self.selectable {
            let mark_group: SharedString = format!("kcs-{}", sel_spec.id).into();
            let mark = if sel_spec.selected {
                div().child(icon(IconName::Check, 14.0, p.accent_fg))
            } else {
                div()
                    .opacity(0.0)
                    .group_hover(mark_group.clone(), |s| s.opacity(1.0))
                    .child(icon(IconName::Check, 14.0, p.muted))
            };
            let cb = sel_spec.on_toggle;
            let mut circle = div()
                .id(ElementId::Name(sel_spec.id))
                .group(mark_group)
                .absolute()
                .top(px(-6.0))
                .left(px(-6.0))
                .size(px(24.0))
                .rounded_token(Radius::Pill)
                .border_2()
                .border_color(p.surface_secondary)
                .bg(if sel_spec.selected { p.accent } else { p.surface })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(mark)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_ev, window, cx| {
                    cx.stop_propagation();
                    cb(window, cx);
                })
                .pressable(None, Radius::Pill.ripple(), p);
            if !(sel_spec.selected || sel_spec.selecting) {
                circle = circle.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0));
            }
            card = card.child(circle);
        }

        if let Some(menu_spec) = self.menu {
            let (dots_id, open, on_toggle, popover): (SharedString, bool, ActionFn, Option<AnyElement>) = match menu_spec {
                DotsMenuSpec::Unified { id, open, seq, width, items, on_toggle, on_pick } => {
                    let pop = open.then(|| {
                        Menu::new(format!("kcm-{id}"), seq, p)
                            .width(width)
                            .flip_span(32.0)
                            .placement(MenuPlacement::BelowEnd)
                            .items(items)
                            .on_pick(move |k, w, cx| on_pick(k, w, cx))
                            .into_any_element()
                    });
                    (id, open, on_toggle, pop)
                }
                DotsMenuSpec::Custom { id, open, on_toggle, popover } => (id, open, on_toggle, popover),
            };

            let dots_btn = div()
                .id(ElementId::Name(dots_id))
                .size(px(28.0))
                .rounded_token(Radius::Pill)
                .bg(p.surface.opacity(0.9))
                .hover(move |s| s.bg(p.default_hover))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(icon(IconName::EllipsisVertical, 14.0, p.fg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_ev, window, cx| {
                    cx.stop_propagation();
                    on_toggle(window, cx);
                })
                .pressable(None, Radius::Pill.ripple(), p);

            let mut dots = div().absolute().top(Space::S.px()).right(Space::S.px()).child(dots_btn);
            if let Some(pop) = popover {
                dots = dots.child(div().absolute().top(px(32.0)).right_0().child(pop));
            } else if !open {
                dots = dots.opacity(0.0).group_hover(group, |s| s.opacity(1.0));
            }
            card = card.child(dots);
        }

        if let Some(ov) = self.extra_overlay {
            card = card.child(ov);
        }
        if let Some(attach) = self.on_card {
            card = attach(card);
        }
        card.pressable(None, 20.0, p)
    }
}
