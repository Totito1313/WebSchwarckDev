//! Adaptadores ligeros que conectan [`SchwarckApp`] con los componentes cerrados de `schwarck-ui`
//! (`CopyButton`, `StatusPill`, `Segmented`, `Stat`, `Toolbar`, `SearchField`, `MenuState`).
//! Ningún componente visual se dibuja aquí: todo vive en `schwarck-ui`.

use crate::SchwarckApp;
use gpui::{AnyElement, App, Context, IntoElement, SharedString, Styled, Window};
use gpui_component::input::Input;
use schwarck_ui::*;
use std::rc::Rc;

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
    status_menu_w(
        app,
        key,
        current,
        None,
        choices,
        MenuPlacement::BelowEnd,
        move |this, k, _w, cx| on_pick(this, k, cx),
        p,
        cx,
    )
}

/// Variante de [`status_menu`] que pasa `Window` (p. ej. Leads al pedir motivo o abrir onboarding)
/// y permite mostrar una etiqueta derivada cuando el estado actual no está en el menú (p. ej. «Caducada»).
#[allow(clippy::too_many_arguments)]
pub fn status_menu_w(
    app: &SchwarckApp,
    key: String,
    current: &str,
    current_override: Option<(&'static str, Tone)>,
    choices: &[(&'static str, &'static str, Tone)],
    placement: MenuPlacement,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let mkey: SharedString = format!("status:{key}").into();
    let open = app.menu.is_open(&mkey);
    let seq = app.menu.seq();
    let toggle_key = mkey.clone();
    let mut pill = StatusPill::from_tuples(key, current.to_string(), choices, p)
        .placement(placement)
        .open(open, seq)
        .on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(toggle_key.clone(), cx)))
        .on_pick(cb1(cx, move |this, k, w, cx| {
            this.menu.close();
            on_pick(this, k, w, cx);
            cx.notify();
        }));
    if let Some((lbl, tone)) = current_override {
        pill = pill.current_override(lbl, tone);
    }
    pill.into_any_element()
}

/// `SplitButton` (acción principal y flecha con su menú) conectado al [`MenuState`] único de la app.
/// Es el único botón partido: la barra, la factura, el proyecto, las páginas y el portal usan este.
#[allow(clippy::too_many_arguments)]
pub fn split_menu(
    app: &SchwarckApp,
    id: impl Into<SharedString>,
    ico: IconName,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: ControlSize,
    items: Vec<MenuItem>,
    menu_width: f32,
    on_primary: impl Fn(&mut SchwarckApp, &mut Window, &mut Context<SchwarckApp>) + 'static,
    on_pick: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let id: SharedString = id.into();
    let mkey: SharedString = format!("split:{id}").into();
    SplitButton::new(id, label, p)
        .icon(ico)
        .variant(variant)
        .size(size)
        .chevron_tip("Más opciones")
        .menu_width(menu_width)
        .menu_items(items)
        .open(app.menu.is_open(&mkey), app.menu.seq())
        .on_primary(cb0(cx, move |this, w, cx| {
            this.menu.close();
            on_primary(this, w, cx);
        }))
        .on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(mkey.clone(), cx)))
        .on_pick(cb_str(cx, move |this, k, w, cx| {
            this.menu.close();
            on_pick(this, k, w, cx);
            cx.notify();
        }))
        .into_any_element()
}

/// `MenuButton::filter` conectado al [`MenuState`] único de la app.
#[allow(clippy::too_many_arguments)]
pub fn filter_menu(
    app: &SchwarckApp,
    id: &'static str,
    ico: IconName,
    label: impl Into<SharedString>,
    active: bool,
    badge: usize,
    heading: Option<SharedString>,
    placement: MenuPlacement,
    menu_width: f32,
    close_on_pick: bool,
    items: Vec<MenuItem>,
    on_pick: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let mkey: SharedString = format!("flt:{id}").into();
    let open = app.menu.is_open(&mkey);
    let seq = app.menu.seq();
    let toggle_key = mkey.clone();
    let mut btn = MenuButton::filter(id, ico, label, active, badge, p)
        .open(open, seq)
        .placement(placement)
        .menu_width(menu_width)
        .items(items)
        .on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(toggle_key.clone(), cx)))
        .on_pick(cb_str(cx, move |this, k, w, cx| {
            if close_on_pick {
                this.menu.close();
            }
            on_pick(this, k, w, cx);
        }));
    if let Some(h) = heading {
        btn = btn.heading(h);
    }
    btn.into_any_element()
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
