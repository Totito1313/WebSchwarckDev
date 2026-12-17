//! Adaptadores ligeros que conectan [`SchwarckApp`] con los componentes cerrados de `schwarck-ui`
//! (`CopyButton`, `StatusPill`, `Segmented`, `Stat`, `Toolbar`, `SearchField`, `MenuState`).
//! Ningún componente visual se dibuja aquí: todo vive en `schwarck-ui`.

use crate::SchwarckApp;
use gpui::{
    AnyElement, App, Context, Corners, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use schwarck_ui::*;

/// La columna de una pantalla: cabecera, barra y contenido con la misma separación en todas.
pub fn screen() -> Div {
    div().w_full().min_w_0().flex().flex_col().gap_token(Space::Xl)
}

/// «1 factura», «3 facturas».
pub fn count_text(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// La cifra de una ficha: etiqueta, número y su línea de contexto.
pub fn stat(label: impl Into<SharedString>, value: impl Into<SharedString>, sub: impl Into<SharedString>, tone: Option<Tone>, p: Palette) -> Stat {
    Stat::new(label, value, p).hint(sub).tone_opt(tone)
}

/// Rejilla de tarjetas: las columnas que caben (cada una de `min` px como poco), todas del mismo
/// ancho y, en cada fila, del mismo alto. Si hay menos tarjetas que columnas se reparten el ancho,
/// sin pasar de unos 560 px cada una.
pub fn card_grid(app: &SchwarckApp, min: f32, cards: Vec<AnyElement>) -> Div {
    let gap = Space::L.f32();
    let fit = (((app.content_w() + gap) / (min + gap)).floor() as u16).clamp(1, 6);
    let wide = (app.content_w() / 560.0).ceil() as u16;
    let cols = fit.min((cards.len() as u16).max(wide)).max(1);
    div().w_full().grid().grid_cols(cols).gap_token(Space::L).children(cards)
}

/// Como [`card_grid`], pero las tarjetas llenan siempre el ancho: con menos de las que caben se
/// estiran, y la última ocupa lo que sobre en su fila. Para las que son pocas y dicen mucho.
pub fn fill_grid(app: &SchwarckApp, min: f32, cards: Vec<AnyElement>) -> Div {
    let (gap, n) = (Space::L.f32(), cards.len());
    let fit = (((app.content_w() + gap) / (min + gap)).floor() as usize).clamp(1, 6);
    // Entre las columnas posibles, las que dejan la última fila completa; si ninguna, las que caben.
    let cols = if n <= fit { n.max(1) } else { (2..=fit).rev().find(|c| n.is_multiple_of(*c)).unwrap_or(fit) };
    let spare = (cols - n % cols) % cols;
    div().w_full().grid().grid_cols(cols as u16).gap_token(Space::L).children(cards.into_iter().enumerate().map(|(i, card)| {
        let last = i + 1 == n && spare > 0;
        div().min_w_0().h_full().col_span(if last { spare as u16 + 1 } else { 1 }).child(card)
    }))
}

/// Pestañas con cuántos hay en cada una, conectadas a la app. `n` en `None` no enseña la cuenta.
pub fn count_tabs(
    app: &SchwarckApp,
    key: &'static str,
    items: impl IntoIterator<Item = (&'static str, Option<IconName>, &'static str, Option<usize>)>,
    active: &'static str,
    on_pick: impl Fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Tabs {
    let specs = items
        .into_iter()
        .map(|(k, ico, label, n)| {
            let mut t = TabSpec::new(k, label);
            if let Some(i) = ico {
                t = t.icon(i);
            }
            if let Some(n) = n {
                t = t.badge(n.to_string());
            }
            t
        })
        .collect();
    Tabs::new(&app.tabs_reg, key, specs, active, p).on_pick(cb1(cx, move |this, k, _w, cx| {
        on_pick(this, k, cx);
        cx.notify();
    }))
}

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
    split_menu_placed(app, id, ico, label, variant, size, MenuPlacement::BelowEnd, items, menu_width, on_primary, on_pick, p, cx)
}

/// Igual que [`split_menu`], eligiendo hacia qué lado abre el desplegable (`BelowStart` para
/// botones alineados a la izquierda de una tarjeta).
#[allow(clippy::too_many_arguments)]
pub fn split_menu_placed(
    app: &SchwarckApp,
    id: impl Into<SharedString>,
    ico: IconName,
    label: impl Into<SharedString>,
    variant: BtnVariant,
    size: ControlSize,
    placement: MenuPlacement,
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
        .placement(placement)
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

/// Un botón con su lista: elegir el portal, filtrar las cuentas… Enseña lo elegido y una flecha.
#[allow(clippy::too_many_arguments)]
pub fn pick_menu(
    app: &SchwarckApp,
    id: &'static str,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    items: Vec<MenuItem>,
    width: f32,
    placement: MenuPlacement,
    on_pick: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let key: SharedString = format!("pick:{id}").into();
    let (open, seq) = (app.menu.is_open(&key), app.menu.seq());
    let mut btn = MenuButton::new(id, label, p).size(ControlSize::Md).placement(placement).menu_width(width).items(items).open(open, seq);
    if let Some(i) = ico {
        btn = btn.icon(i);
    }
    btn.on_toggle(cb0(cx, move |this, _w, cx| this.toggle_menu(key.clone(), cx)))
        .on_pick(cb_str(cx, move |this, k, w, cx| {
            this.menu.close();
            on_pick(this, k, w, cx);
            cx.notify();
        }))
        .into_any_element()
}

/// «⋮» con su menú, conectado al [`MenuState`] único de la app: el de las tarjetas y las filas.
#[allow(clippy::too_many_arguments)]
pub fn more_menu(
    app: &SchwarckApp,
    id: impl Into<SharedString>,
    variant: BtnVariant,
    items: Vec<MenuItem>,
    width: f32,
    on_pick: impl Fn(&mut SchwarckApp, &str, &mut Window, &mut Context<SchwarckApp>) + 'static,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> AnyElement {
    let id: SharedString = id.into();
    let key: SharedString = format!("more:{id}").into();
    let open = app.menu.is_open(&key);
    let (sel, toggle) = (id.to_string(), cb0(cx, move |this, _w, cx| this.toggle_menu(key.clone(), cx)));
    let btn = icon_button(ElementId::Name(id.clone()), IconName::EllipsisVertical, variant, BtnSize::Sm, p)
        .debug_selector(move || sel)
        .tip("Más acciones", p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_ev, w, cx| {
            cx.stop_propagation();
            toggle(w, cx);
        });
    let mut wrap = div().relative().flex_none().child(btn);
    if open {
        let menu = Menu::new(format!("{id}-m"), app.menu.seq(), p)
            .width(width)
            .flip_span(32.0)
            .placement(MenuPlacement::BelowEnd)
            .items(items)
            .on_pick(cb_str(cx, move |this, k, w, cx| {
                this.menu.close();
                on_pick(this, k, w, cx);
                cx.notify();
            }));
        wrap = wrap.child(div().absolute().top(px(36.0)).right_0().child(menu));
    }
    wrap.into_any_element()
}

/// La foto guardada en `uri`, llenando su hueco. Lleva las esquinas porque GPUI no recorta a los
/// hijos con las de su caja. `None` si no hay o su copia aún no está en este equipo.
pub fn photo_fill(app: &SchwarckApp, uri: &str, r: Corners<Pixels>) -> Option<AnyElement> {
    let path = app.local_copy_of(uri)?;
    let img = gpui::img(path).size_full().rounded_tl(r.top_left).rounded_tr(r.top_right).rounded_bl(r.bottom_left).rounded_br(r.bottom_right);
    Some(gpui::StyledImage::object_fit(img, gpui::ObjectFit::Cover).into_any_element())
}

/// La imagen guardada en `uri`, ajustada entera sin recortar (p. ej. firma dibujada).
pub fn photo_contain(app: &SchwarckApp, uri: &str, max_w: f32, max_h: f32) -> Option<AnyElement> {
    let path = app.local_copy_of(uri)?;
    let img = gpui::img(path).max_w(px(max_w)).max_h(px(max_h));
    Some(gpui::StyledImage::object_fit(img, gpui::ObjectFit::Contain).into_any_element())
}

/// La foto de un servicio en miniatura; sin ella, su icono.
pub fn photo_tile(app: &SchwarckApp, uri: &str, side: f32, p: Palette) -> Div {
    let r = px((side * 0.35).min(Radius::Card.f32()));
    match photo_fill(app, uri, Corners::all(r)) {
        Some(img) => div().size(px(side)).flex_none().child(img),
        None => icon_tile(IconName::Box, side, None, p),
    }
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

/// El campo de una línea de los formularios, con su anillo al tener el foco.
pub fn input_box(app: &SchwarckApp, st: &Entity<InputState>, invalid: bool, p: Palette) -> Div {
    let input = Input::new(st).appearance(false).px_token(Space::M).py_token(Space::S).size_full();
    hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), invalid, p)
}

/// El título grande de una ficha, que se escribe en el sitio. `Input` pone su propio alto, tamaño y
/// color y después lo que se le pasa: si no mide lo que su letra, la corta por abajo.
pub fn title_input(app: &SchwarckApp, st: &Entity<InputState>, done: bool, p: Palette) -> Div {
    let (size, line) = if app.view_w >= 640.0 { (36.0, 46.0) } else { (30.0, 40.0) };
    let input = Input::new(st).appearance(false).px_0().py_0().w_full().h(px(line)).text_size(px(size)).line_height(px(line)).font_weight(FontWeight::SEMIBOLD);
    div().w_full().child(if done { input.text_color(p.muted).line_through() } else { input.text_color(p.fg) })
}

/// [`input_box`] encima de otra superficie (dentro de una tarjeta o una fila).
pub fn input_on_card(app: &SchwarckApp, st: &Entity<InputState>, p: Palette) -> Div {
    let input = Input::new(st).appearance(false).px_token(Space::M).py_token(Space::S).size_full();
    hero_field_secondary(input.into_any_element(), app.focused_input == Some(st.entity_id()), p)
}

/// El campo de varias líneas: redimensionable verticalmente (arrastre inferior + expandir/contraer).
pub fn area_box(app: &SchwarckApp, st: &Entity<TextareaState>, p: Palette) -> Div {
    let key = st.entity_id().as_u64();
    let ta = Textarea::new(st).appearance(false);
    let control = match app.area_sizes.height_of(key) {
        Some(h) => ta.h(Pixels::from(h)).into_any_element(),
        None => ta.into_any_element(),
    };
    resizable_field_frame(key, control, app.focused_input == Some(st.entity_id()), &app.area_sizes, p)
}

/// Un campo con su etiqueta y, debajo, su nota.
pub fn labeled(label: &str, hint: Option<&str>, control: impl IntoElement, p: Palette) -> Div {
    hero_text_field(Some(label.to_string().into()), false, hint.filter(|h| !h.is_empty()).map(|h| h.to_string().into()), None, control, p)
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
    search_in(app, &app.in_ventas_search, clear_id, width, p, cx)
}

/// [`search_field`] sobre el campo de texto de otra pantalla (Biblioteca, Páginas).
pub fn search_in(app: &SchwarckApp, st: &Entity<InputState>, clear_id: &'static str, width: SearchWidth, p: Palette, cx: &mut Context<SchwarckApp>) -> SearchField {
    let empty = st.read(cx).value().is_empty();
    let focused = app.focused_input == Some(st.entity_id());
    let input = Input::new(st).appearance(false).px_token(Space::S).py_token(Space::S).size_full();
    let st = st.clone();
    SearchField::new(input, p)
        .width(width)
        .focused(focused)
        .clear_action(
            clear_id,
            !empty,
            cb0(cx, move |_this, w, cx| {
                st.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx);
                });
                cx.notify();
            }),
        )
}
