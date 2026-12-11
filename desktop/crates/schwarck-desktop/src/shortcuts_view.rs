//! Hoja de atajos de teclado (Ctrl+/ o F1): lo que la app entiende sin ratón, en un solo sitio.
//! Se cierra con Esc, con la X o pulsando fuera. Los espacios salen de los que hay, en su orden
//! de Alt+1…9, así que la lista no se queda vieja al crear o archivar uno.
use crate::SchwarckApp;
use gpui::{AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_core::spaces;
use schwarck_ui::*;

/// Las teclas de un atajo, cada una en su `Kbd`.
fn kbd_keys(keys: &[&str], p: Palette) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .children(keys.iter().map(|k| {
            div()
                .min_w(px(22.0))
                .h(px(22.0))
                .px(px(6.0))
                .rounded(px(6.0))
                .bg(p.default_soft)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(k.to_string())
        }))
        .into_any_element()
}

fn row(label: impl Into<gpui::SharedString>, keys: &[&str], p: Palette) -> AnyElement {
    div()
        .w_full()
        .min_h(px(32.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().min_w(px(0.0)).truncate().text_sm().text_color(p.fg).child(label.into()))
        .child(kbd_keys(keys, p))
        .into_any_element()
}

fn group(title: &str, rows: Vec<AnyElement>, p: Palette) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().pb(px(4.0)).text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(title.to_string()))
        .children(rows)
        .into_any_element()
}

/// Las filas de la hoja, por grupo. Aparte para poder probar que no falta ninguno.
pub fn sections(app: &SchwarckApp) -> Vec<(&'static str, Vec<(String, Vec<String>)>)> {
    let s = |a: &str| a.to_string();
    let general = vec![
        (s("Buscar y acciones"), vec![s("Ctrl"), s("K")]),
        (s("Crear (según la sección)"), vec![s("Ctrl"), s("N")]),
        (s("Buscar en la lista abierta"), vec![s("Ctrl"), s("F")]),
        (s("Sincronizar con Supabase"), vec![s("F5")]),
        (s("Cerrar ventana, menú o selección"), vec![s("Esc")]),
        (s("Esta hoja de atajos"), vec![s("Ctrl"), s("/")]),
    ];
    let areas = ["Inicio", "Ventas", "Trabajo", "Dinero", "Crecer", "Negocio"]
        .iter()
        .enumerate()
        .map(|(i, a)| (s(a), vec![s("Ctrl"), (i + 1).to_string()]))
        .collect();
    let mut sp = vec![(s("Todos los espacios"), vec![s("Alt"), s("0")])];
    for n in 1..=9 {
        if let Some(x) = spaces::by_shortcut(&app.spaces, n) {
            let name = if x.key.is_empty() { x.name.clone() } else { format!("{} · {}", x.key, x.name) };
            sp.push((name, vec![s("Alt"), n.to_string()]));
        }
    }
    let editor = vec![
        (s("Negrita en Páginas"), vec![s("Ctrl"), s("B")]),
        (s("Cursiva en Páginas"), vec![s("Ctrl"), s("I")]),
    ];
    vec![("General", general), ("Ir a", areas), ("Espacios", sp), ("Escribir", editor)]
}

pub fn render(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let groups: Vec<AnyElement> = sections(app)
        .into_iter()
        .map(|(title, rows)| {
            let rows = rows
                .into_iter()
                .map(|(label, keys)| {
                    let keys: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
                    row(label, &keys, p)
                })
                .collect();
            group(title, rows, p)
        })
        .collect();
    let (left, right): (Vec<_>, Vec<_>) = groups.into_iter().enumerate().partition(|(i, _)| i % 2 == 0);
    let col = |items: Vec<(usize, AnyElement)>| div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(20.0)).children(items.into_iter().map(|(_, e)| e));

    let body = div().w_full().flex().gap(px(28.0)).child(col(left)).child(col(right));
    let scroll = scroll_shadow(
        "kb-sheet-ss",
        div().id("kb-sheet-body").w_full().max_h(px((vh * 0.7).max(240.0))).overflow_y_scroll().child(body),
        ScrollAxis::Vertical,
        p.overlay,
    );
    let card = div()
        .w(px(640.0))
        .max_w(px(640.0))
        .rounded(px(28.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Atajos de teclado"))
                .child(close_button("kb-sheet-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.set_shortcuts_open(false, cx)))),
        )
        .child(scroll);

    div()
        .id("kb-sheet-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _ev, _w, cx| this.set_shortcuts_open(false, cx)))
        .child(animate_modal_enter(ElementId::Name("kb-sheet".into()), card))
        .into_any_element()
}
