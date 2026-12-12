//! Piezas de pantalla compartidas: se escriben una vez aquí y todas las pantallas las llaman,
//! para que un mismo control se vea y se comporte igual en toda la app (pedido de Alan, 12 dic).
//!
//! - [`copy_menu_button`]: botón «Copiar» con desplegable; cada opción dice qué copia y de qué
//!   periodo, y al elegir sale un aviso con lo copiado.
//! - [`segmented`]: el selector en píldora con la píldora activa que se desliza (`Segment` de
//!   Hero UI). Es el único selector de vista o periodo dentro de una pantalla.

use crate::SchwarckApp;
use crate::pages_view::{below_end, menu_row, panel_box};
use gpui::{AnyElement, Context, Div, ElementId, FontWeight, prelude::FluentBuilder, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_ui::*;
use std::rc::Rc;

/// Ancho de la sombra de los tableros que se deslizan de lado (Marketing › Tablero, Leads ›
/// Embudo): ancha, como el `ScrollShadow` de Hero UI, para que la columna cortada se vea a medias
/// a propósito y no como un corte seco.
pub const BOARD_SHADOW: f32 = 72.0;

/// Una opción de un desplegable compartido.
pub struct MenuChoice {
    pub key: &'static str,
    pub icon: Option<IconName>,
    pub label: String,
    pub desc: String,
}

impl MenuChoice {
    pub fn new(key: &'static str, label: impl Into<String>, desc: impl Into<String>) -> Self {
        Self { key, icon: Some(IconName::Copy), label: label.into(), desc: desc.into() }
    }
}

/// `Button` + `Dropdown` de Hero UI: «Copiar ▾». Cada fila lleva lo que copia y su periodo;
/// `on_pick` recibe la clave de la fila (y es quien copia y avisa con el toast).
pub fn copy_menu_button(
    app: &SchwarckApp,
    menu: &'static str,
    label: &str,
    choices: Vec<MenuChoice>,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let open = app.shared_menu == Some(menu);
    let btn = button(
        ElementId::Name(format!("sm-{menu}").into()),
        label.to_string(),
        BtnVariant::Secondary,
        BtnSize::Md,
        Some(IconName::Copy),
        Some(IconName::ChevronDown),
        false,
        false,
        p,
    )
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(cx.listener(move |this, _ev, _w, cx| {
        let was = this.shared_menu == Some(menu);
        this.close_floating_menus(cx);
        this.shared_menu = if was { None } else { Some(menu) };
        this.shared_menu_seq += 1;
        cx.notify();
    }));
    let mut wrap = div().relative().flex_none().child(btn);
    if open {
        let on_pick = Rc::new(on_pick);
        let rows: Vec<AnyElement> = choices
            .into_iter()
            .map(|c| {
                let f = on_pick.clone();
                let key = c.key;
                menu_row(format!("sm-{menu}-{key}"), c.icon, &c.label, Some(&c.desc), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.shared_menu = None;
                        f(this, key, cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        wrap = wrap.child(div().absolute().top(px(40.0)).right_0().child(below_end(app.shared_menu_seq, 44.0, panel_box(320.0, rows, p))));
    }
    wrap.into_any_element()
}

/// Un estado que se cambia en su sitio: la píldora con su color y una flecha, y al pulsarla un
/// menú con todos los estados (el actual marcado). `key` identifica el menú abierto
/// (por ejemplo `cmp-<id>`), así que vale para filas y tarjetas de una lista.
pub fn status_menu(
    app: &SchwarckApp,
    key: String,
    current: &str,
    choices: &[(&'static str, &'static str, Tone)],
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let open = app.status_menu.as_deref() == Some(key.as_str());
    let (label, tone) = choices.iter().find(|(k, _, _)| *k == current).map(|(_, l, t)| (*l, *t)).unwrap_or_else(|| choices.first().map(|(_, l, t)| (*l, *t)).unwrap_or(("", Tone::Default)));
    let dot = |t: Tone| div().size(px(8.0)).flex_none().rounded_full().bg(if t == Tone::Default { p.muted } else { p.tone_solid(t) });
    let toggle_key = key.clone();
    let pill = div()
        .id(ElementId::Name(format!("stm-{key}").into()))
        .debug_selector({
            let sel = format!("stm-{key}");
            move || sel
        })
        .h(px(28.0))
        .pl(px(10.0))
        .pr(px(6.0))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .bg(if tone == Tone::Default { p.surface_tertiary } else { p.tone_soft_bg(tone) })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if tone == Tone::Default { p.fg } else { p.tone_fg(tone) })
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(dot(tone))
        .child(label)
        .child(icon(IconName::ChevronDown, 12.0, if tone == Tone::Default { p.muted } else { p.tone_fg(tone) }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _ev, _w, cx| {
            cx.stop_propagation();
            let was = this.status_menu.as_deref() == Some(toggle_key.as_str());
            this.close_floating_menus(cx);
            this.status_menu = if was { None } else { Some(toggle_key.clone()) };
            this.shared_menu_seq += 1;
            cx.notify();
        }));
    let mut wrap = div().relative().flex_none().child(pill);
    if open {
        let on_pick = Rc::new(on_pick);
        let rows: Vec<AnyElement> = choices
            .iter()
            .map(|&(k, l, t)| {
                let f = on_pick.clone();
                let selected = k == current;
                div()
                    .id(ElementId::Name(format!("stm-{key}-{k}").into()))
                    .debug_selector({
                        let sel = format!("stm-{key}-{k}");
                        move || sel
                    })
                    .w_full()
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_hover))
                    .child(dot(t))
                    .child(div().flex_1().text_sm().text_color(p.fg).child(l))
                    .when(selected, |d| d.child(icon(IconName::Check, 14.0, p.accent)))
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        cx.stop_propagation();
                        this.status_menu = None;
                        f(this, k, cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        wrap = wrap.child(div().absolute().top(px(28.0)).right_0().child(below_end(app.shared_menu_seq, 32.0, panel_box(200.0, rows, p))));
    }
    wrap.into_any_element()
}

/// El selector en píldora de toda la app (`Segment` de Hero UI, variante con bandeja): una
/// bandeja gris y la píldora activa que se desliza. `items` = (clave, icono, texto).
pub fn segmented(
    app: &SchwarckApp,
    key: &'static str,
    items: &[(&'static str, Option<IconName>, String)],
    active: &str,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Div {
    let idx = items.iter().position(|(k, _, _)| *k == active).unwrap_or(0);
    let on_pick = Rc::new(on_pick);
    let els: Vec<AnyElement> = items
        .iter()
        .enumerate()
        .map(|(i, (k, ico, label))| {
            let f = on_pick.clone();
            let k = *k;
            tab_item(ElementId::Name(format!("seg-{key}-{k}").into()), *ico, label.clone(), i == idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    f(this, k, cx);
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    div().flex_none().child(sliding_tabs(&app.tabs_reg, key, idx, TabsVariant::Track, els, p))
}

/// Una cifra corta para [`mini_stats`]: el nombre, el valor, una línea debajo y, si hace falta,
/// un color de estado para el valor.
pub struct MiniStat {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Option<Tone>,
}

impl MiniStat {
    pub fn new(label: &'static str, value: impl Into<String>, sub: impl Into<String>) -> Self {
        Self { label, value: value.into(), sub: sub.into(), tone: None }
    }
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = Some(t);
        self
    }
}

/// La tira de mini widgets bajo el título de una pantalla (Leads, Catálogo): tarjetas bajas, todas
/// del mismo alto, en una fila a lo ancho y en dos columnas en estrecho. Para ver las cifras sin
/// cambiar de pestaña.
pub fn mini_stats(id: &'static str, cells: Vec<MiniStat>, view_w: f32, p: Palette) -> Div {
    let n = cells.len().max(1);
    let cols = if view_w >= 1100.0 { n } else { 2.min(n) };
    div()
        .debug_selector(move || id.to_string())
        .w_full()
        .grid()
        .grid_cols(cols as u16)
        .gap(px(12.0))
        .children(cells.into_iter().map(|c| {
            let value_color = c.tone.map(|t| p.tone_fg(t)).unwrap_or(p.fg);
            div()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(16.0))
                .py(px(12.0))
                .rounded(px(16.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border.opacity(0.5))
                .child(div().truncate().text_xs().text_color(p.muted).child(c.label))
                .child(div().truncate().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(value_color).child(c.value))
                .child(div().truncate().text_xs().text_color(p.muted).child(c.sub))
        }))
}

/// La fila de las pestañas de una pantalla con sus controles a la derecha (filtros, orden y
/// buscador), en una sola línea; en estrecho los controles bajan debajo.
pub fn tabs_row(id: &'static str, tabs: impl IntoElement, controls: Vec<AnyElement>) -> Div {
    div()
        .debug_selector(move || id.to_string())
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().min_w(px(0.0)).max_w_full().child(tabs))
        .child(div().flex().flex_wrap().items_center().justify_end().gap(px(8.0)).children(controls))
}
