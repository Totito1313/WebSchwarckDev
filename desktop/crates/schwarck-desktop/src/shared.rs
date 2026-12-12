//! Adaptadores ligeros que conectan [`SchwarckApp`] con los componentes cerrados de `schwarck-ui`
//! (`CopyButton`, `StatusPill`, `Segmented`, `Stat`, `Toolbar`, `SearchField`, `MenuState`).
//! Ningún componente visual se dibuja aquí: todo vive en `schwarck-ui`.

use crate::SchwarckApp;
use gpui::{AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, Window, div};
use gpui_component::input::Input;
use schwarck_ui::*;
use std::rc::Rc;

/// Ancho de la sombra de los tableros que se deslizan de lado (Marketing › Tablero, Leads › Embudo).
pub const BOARD_SHADOW: f32 = 72.0;

/// Callback sin argumentos desde un componente cerrado de `schwarck-ui` hacia [`SchwarckApp`].
pub fn cb0(
    cx: &mut Context<SchwarckApp>,
    f: impl Fn(&mut SchwarckApp, &mut Window, &mut Context<SchwarckApp>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let view = cx.entity().downgrade();
    move |window, cx| {
        let _ = view.update(cx, |this, cx| f(this, window, cx));
    }
}

/// Callback con un argumento desde un componente cerrado de `schwarck-ui` hacia [`SchwarckApp`].
pub fn cb1<T: 'static>(
    cx: &mut Context<SchwarckApp>,
    f: impl Fn(&mut SchwarckApp, T, &mut Window, &mut Context<SchwarckApp>) + 'static,
) -> impl Fn(T, &mut Window, &mut App) + 'static {
    let view = cx.entity().downgrade();
    move |value, window, cx| {
        let _ = view.update(cx, |this, cx| f(this, value, window, cx));
    }
}

/// Callback con `&str` prestado (para [`Menu`], [`MenuButton`] y [`SplitButton`]).
pub fn cb_str(
    cx: &mut Context<SchwarckApp>,
    f: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static,
) -> impl Fn(&str, &mut Window, &mut App) + 'static {
    let view = cx.entity().downgrade();
    move |value, window, cx| {
        let _ = view.update(cx, |this, cx| f(this, value, window, cx));
    }
}

/// Una opción de [`copy_menu_button`] (alias directo de [`CopyOption`] de `schwarck-ui`).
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

/// `CopyButton` de `schwarck-ui` conectado al [`MenuState`] único de la app.
pub fn copy_menu_button(
    app: &SchwarckApp,
    menu: &'static str,
    label: &str,
    choices: Vec<MenuChoice>,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let mkey: SharedString = format!("copy:{menu}").into();
    let open = app.menu.is_open(&mkey);
    let seq = app.menu.seq();
    let opts: Vec<CopyOption> = choices
        .into_iter()
        .map(|c| {
            let mut o = CopyOption::new(c.key, c.label, c.desc);
            if let Some(ico) = c.icon {
                o = o.icon(ico);
            }
            o
        })
        .collect();
    let toggle_key = mkey.clone();
    CopyButton::new(menu, label.to_string(), opts, p)
        .open(open, seq)
        .on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(toggle_key.clone(), cx)))
        .on_copy(cb1(cx, move |this, k, _w, cx| {
            this.menu.close();
            on_pick(this, k, cx);
            cx.notify();
        }))
        .into_any_element()
}

/// `StatusPill` de `schwarck-ui` conectado al [`MenuState`] único de la app.
pub fn status_menu(
    app: &SchwarckApp,
    key: String,
    current: &str,
    choices: &[(&'static str, &'static str, Tone)],
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let mkey: SharedString = format!("status:{key}").into();
    let open = app.menu.is_open(&mkey);
    let seq = app.menu.seq();
    let toggle_key = mkey.clone();
    StatusPill::from_tuples(key, current.to_string(), choices, p)
        .open(open, seq)
        .on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(toggle_key.clone(), cx)))
        .on_pick(cb1(cx, move |this, k, _w, cx| {
            this.menu.close();
            on_pick(this, k, cx);
            cx.notify();
        }))
        .into_any_element()
}

/// `Segmented` de `schwarck-ui` (píldora deslizante estándar de toda la app).
pub fn segmented(
    app: &SchwarckApp,
    key: &'static str,
    items: &[(&'static str, Option<IconName>, String)],
    active: &'static str,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let seg_items: Vec<SegmentedItem> = items
        .iter()
        .map(|(k, ico, label)| {
            let mut it = SegmentedItem::new(*k, label.clone());
            if let Some(i) = *ico {
                it = it.icon(i);
            }
            it
        })
        .collect();
    let on_pick = Rc::new(on_pick);
    Segmented::new(&app.tabs_reg, key, seg_items, active, p)
        .on_pick(cb1(cx, move |this, k, _w, cx| {
            on_pick(this, k, cx);
            cx.notify();
        }))
        .into_any_element()
}

/// Una cifra corta para [`mini_stats`] (delega en [`Stat`] con `StatSize::Sm`).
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

    pub fn into_stat(self, p: Palette) -> Stat {
        Stat::new(self.label, self.value, p)
            .size(StatSize::Sm)
            .hint(self.sub)
            .tone_opt(self.tone)
    }
}

/// Tira de mini widgets con [`Stat`] (`StatSize::Sm`): una fila a >= 1100 px y dos columnas en estrecho.
pub fn mini_stats(id: &'static str, cells: Vec<MiniStat>, view_w: f32, p: Palette) -> AnyElement {
    let n = cells.len().max(1);
    let cols = if view_w >= 1100.0 { n } else { 2.min(n) };
    let stats: Vec<Stat> = cells.into_iter().map(|c| c.into_stat(p)).collect();
    div()
        .debug_selector(move || id.to_string())
        .w_full()
        .grid()
        .grid_cols(cols as u16)
        .gap_token(Space::M)
        .children(stats)
        .into_any_element()
}

/// `Toolbar` compartido de `schwarck-ui`: pestañas a la izquierda y controles a la derecha.
pub fn tabs_row(id: &'static str, tabs: impl IntoElement, controls: Vec<AnyElement>) -> Toolbar {
    Toolbar::new(id).left(tabs).filters(controls)
}

/// `SearchField` compartido de `schwarck-ui` conectado a `app.in_ventas_search`.
/// Solo acepta anchos del token [`SearchWidth`] (`Sm` 240 px, `Md` 320 px, `Full`).
pub fn search_field(
    app: &SchwarckApp,
    clear_id: &'static str,
    width: SearchWidth,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> SearchField {
    let empty = app.in_ventas_search.read(cx).value().is_empty();
    let focused = app.focused_input == Some(app.in_ventas_search.entity_id());
    let input = Input::new(&app.in_ventas_search)
        .appearance(false)
        .px_token(Space::S)
        .py_token(Space::S)
        .size_full();
    SearchField::new(input, p)
        .width(width)
        .focused(focused)
        .clear_action(
            clear_id,
            !empty,
            cb0(cx, |this, w, cx| {
                this.in_ventas_search.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx);
                });
                cx.notify();
            }),
        )
}
