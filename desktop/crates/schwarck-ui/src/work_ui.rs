//! Piezas HeroUI v3 para el rediseño de Trabajo (Tareas, Proyectos y Horas):
//! - Modal flotante genérico con `ScrollArea` y `scroll_shadow` (`floating_sheet_modal`).
//! - Indicador de pasos del asistente de creación de tareas (`wizard_step_bar`).
//! - Tarjetas de selección (`choice_tile`), vista previa de tareas (`task_preview_card`),
//!   distribución de estados (`status_breakdown_card`), fila de proyecto (`project_summary_row`),
//!   tira de conversiones de moneda (`conversion_strip`), barra de aviso al portal (`portal_notify_card`)
//!   y caja de resumen diario para WhatsApp / Correo (`summary_preview_box`).

use crate::{
    IconName, Palette, Pressable, Radius, ScrollArea, Space, TextStyle, UiTokenExt,
    animate_modal_enter, animate_panel_swap, icon, icon_button, separator_h, BtnSize, BtnVariant,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, div, px, relative,
};

/// Modal flotante centrado con cabecera fija, cuerpo desplazable con `scroll_shadow` y pie opcional.
#[allow(clippy::too_many_arguments)]
pub fn floating_sheet_modal(
    id: impl Into<ElementId>,
    seq: u64,
    width_px: f32,
    max_body_h: f32,
    eyebrow: Option<SharedString>,
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    header_extra: Option<AnyElement>,
    body: AnyElement,
    footer: Option<AnyElement>,
    on_close: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    p: Palette,
) -> Stateful<Div> {
    let on_close = std::rc::Rc::new(on_close);
    let close_btn_cb = on_close.clone();
    let close_bg_cb = on_close;
    let header = div()
        .w_full()
        .px_token(Space::Xl)
        .py_token(Space::L)
        .border_b_1()
        .border_color(p.border.opacity(0.8))
        .flex()
        .items_start()
        .justify_between()
        .gap_token(Space::M)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(eyebrow.map(|e| {
                    div()
                        .text_token(TextStyle::Micro)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .child(e)
                }))
                .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(p.fg).child(title.into()))
                .children(subtitle.map(|s| div().text_xs().text_color(p.muted).child(s))),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .children(header_extra)
                .child(
                    icon_button(
                        ElementId::Name(format!("fsm-x-{seq}").into()),
                        IconName::Xmark,
                        BtnVariant::Ghost,
                        BtnSize::Sm,
                        p,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_ev, w, cx| {
                        close_btn_cb(w, cx);
                        cx.stop_propagation();
                    }),
                ),
        );
    let scroll_body = ScrollArea::vertical(ElementId::Name(format!("fsm-scroll-{seq}").into()), p.overlay)
        .max_height(px(max_body_h.max(260.0)))
        .shadow_depth(22.0)
        .child(div().w_full().px_token(Space::Xl).py_token(Space::L).child(body));
    let mut card = div()
        .w(px(width_px))
        .max_w(relative(0.94))
        .rounded_token(Radius::Panel)
        .bg(p.overlay)
        .border_1()
        .border_color(p.border.opacity(0.85))
        .shadow(p.overlay_shadow())
        .overflow_hidden()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(header)
        .child(scroll_body);
    if let Some(ft) = footer {
        card = card.child(
            div()
                .w_full()
                .px_token(Space::Xl)
                .py_token(Space::M)
                .border_t_1()
                .border_color(p.border.opacity(0.8))
                .bg(p.surface_secondary.opacity(0.45))
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::M)
                .child(ft),
        );
    }
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |_ev, w, cx| {
            close_bg_cb(w, cx);
            cx.stop_propagation();
        })
        .child(animate_modal_enter(ElementId::Name(format!("fsm-anim-{seq}").into()), card))
}

/// Barra de pasos clickable del asistente flotante de creación de tareas.
pub fn wizard_step_bar(
    steps: &[(&str, IconName)],
    active: usize,
    on_pick: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static,
    p: Palette,
) -> Div {
    let on_pick = std::rc::Rc::new(on_pick);
    let mut row = div().w_full().flex().flex_wrap().items_center().gap(px(6.0));
    for (i, (label, ico)) in steps.iter().enumerate() {
        let on = i == active;
        let done = i < active;
        let cb = on_pick.clone();
        let hover = p.surface_tertiary;
        row = row.child(
            div()
                .id(ElementId::Name(format!("wz-step-{i}").into()))
                .rounded_full()
                .px(px(10.0))
                .py(px(5.0))
                .border_1()
                .border_color(if on { p.accent } else if done { p.success.opacity(0.45) } else { p.border.opacity(0.75) })
                .bg(if on { p.accent_soft } else if done { p.success_soft } else { p.surface_secondary.opacity(0.6) })
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_xs()
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(if on { p.accent_soft_fg } else if done { p.success } else { p.muted })
                .child(icon(if done { IconName::CircleCheck } else { *ico }, 12.0, if on { p.accent } else if done { p.success } else { p.muted }))
                .child(format!("{}. {label}", i + 1))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_ev, w, cx| cb(i, w, cx))
                .pressable(None, 999.0, p),
        );
    }
    row
}

/// Cuerpo de un paso del asistente con transición suave.
pub fn wizard_step_body(step: usize, seq: u64, content: Vec<AnyElement>) -> AnyElement {
    animate_panel_swap(
        ElementId::Name(format!("wz-body-{seq}-{step}").into()),
        div().w_full().flex().flex_col().gap_token(Space::M).children(content),
    )
    .into_any_element()
}

/// Tarjeta/píldora seleccionable (recurrencia, modalidad de cobro, modo de aviso al cliente).
pub fn choice_tile(
    id: impl Into<ElementId>,
    ico: IconName,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    selected: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.7);
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .rounded_token(Radius::Control)
        .border_1()
        .border_color(if selected { p.accent } else { p.border.opacity(0.8) })
        .bg(if selected { p.accent_soft } else { p.surface_secondary.opacity(0.55) })
        .hover(move |s| s.bg(hover))
        .px(px(12.0))
        .py(px(10.0))
        .cursor_pointer()
        .flex()
        .items_start()
        .gap_token(Space::S)
        .child(
            div()
                .size(px(24.0))
                .flex_none()
                .rounded_full()
                .bg(if selected { p.accent } else { p.surface_tertiary })
                .flex()
                .items_center()
                .justify_center()
                .child(icon(if selected { IconName::Check } else { ico }, 12.0, if selected { p.accent_fg } else { p.muted })),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(if selected { p.accent_soft_fg } else { p.fg }).child(label.into()))
                .children(desc.map(|d| div().text_xs().text_color(p.muted).child(d))),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .pressable(None, 12.0, p)
}

/// Tira de equivalencias rápidas de moneda (`USD`, `EUR`, `Bs`) en tiempo real.
pub fn conversion_strip(items: Vec<(String, String)>, p: Palette) -> Div {
    let mut row = div()
        .w_full()
        .rounded_token(Radius::Control)
        .bg(p.surface_secondary.opacity(0.65))
        .border_1()
        .border_color(p.border.opacity(0.7))
        .px(px(12.0))
        .py(px(8.0))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_token(Space::M)
        .child(div().text_xs().text_color(p.muted).child("Equivale aprox.:"));
    for (cur, val) in items {
        row = row.child(
            div()
                .rounded_full()
                .bg(p.surface)
                .border_1()
                .border_color(p.border.opacity(0.7))
                .px(px(8.0))
                .py(px(2.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().text_token(TextStyle::Micro).text_color(p.muted).child(cur))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(val)),
        );
    }
    row
}

/// Tarjeta rica de vista previa de una tarea dentro de Tareas › Resumen.
#[allow(clippy::too_many_arguments)]
pub fn task_preview_card(
    id: impl Into<ElementId>,
    key_code: impl Into<SharedString>,
    title: impl Into<SharedString>,
    project: Option<SharedString>,
    excerpt: Option<SharedString>,
    badges: Vec<AnyElement>,
    hours_text: impl Into<SharedString>,
    value_text: Option<SharedString>,
    check_text: Option<SharedString>,
    due_text: Option<(SharedString, bool)>,
    running: bool,
    actions: AnyElement,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.55);
    let mut meta = div().w_full().flex().flex_wrap().items_center().gap_token(Space::S).text_xs().text_color(p.muted);
    if let Some((due, overdue)) = due_text {
        meta = meta.child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .text_color(if overdue { p.danger } else { p.muted })
                .child(icon(IconName::Calendar, 11.0, if overdue { p.danger } else { p.muted }))
                .child(due),
        );
    }
    meta = meta.child(
        div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .text_color(if running { p.accent } else { p.muted })
            .child(icon(IconName::Clock, 11.0, if running { p.accent } else { p.muted }))
            .child(hours_text.into()),
    );
    if let Some(chk) = check_text {
        meta = meta.child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(icon(IconName::ListCheck, 11.0, p.muted))
                .child(chk),
        );
    }
    if let Some(val) = value_text {
        meta = meta.child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(val));
    }
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .rounded_token(Radius::Card)
        .bg(p.surface)
        .border_1()
        .border_color(if running { p.accent.opacity(0.6) } else { p.border.opacity(0.8) })
        .shadow(p.surface_shadow())
        .hover(move |s| s.bg(hover).border_color(p.accent.opacity(0.45)))
        .p(px(14.0))
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::S)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(div().font_family("Consolas").text_token(TextStyle::Micro).text_color(p.muted).child(key_code.into()))
                        .children(project.map(|pr| div().truncate().text_xs().text_color(p.muted).child(format!("· {pr}")))),
                )
                .child(actions),
        )
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.into()))
        .children(excerpt.map(|ex| div().truncate().text_xs().text_color(p.muted).child(ex)))
        .when(!badges.is_empty(), |d| d.child(div().w_full().flex().flex_wrap().gap(px(4.0)).children(badges)))
        .child(separator_h(p))
        .child(meta)
        .pressable(None, 16.0, p)
}

/// Barra apilada de distribución de estados en Tareas › Resumen.
pub fn status_breakdown_bar(segments: Vec<(&'static str, usize, Hsla)>, total: usize, p: Palette) -> Div {
    let mut bar = div().w_full().h(px(10.0)).rounded_full().bg(p.surface_tertiary).overflow_hidden().flex();
    let mut legend = div().w_full().flex().flex_wrap().gap_token(Space::M);
    let denom = total.max(1) as f32;
    for (label, count, col) in segments {
        if count > 0 {
            bar = bar.child(div().h_full().w(relative(count as f32 / denom)).bg(col));
        }
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_xs()
                .child(div().size(px(8.0)).rounded_full().bg(col))
                .child(div().text_color(p.muted).child(label))
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(count.to_string())),
        );
    }
    div().w_full().flex().flex_col().gap_token(Space::S).child(bar).child(legend)
}

/// Fila interactiva de proyecto dentro de Tareas › Resumen.
#[allow(clippy::too_many_arguments)]
pub fn project_summary_row(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    pct: f32,
    hours_text: impl Into<SharedString>,
    tasks_text: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.65);
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Control)
        .bg(p.surface_secondary.opacity(0.55))
        .border_1()
        .border_color(p.border.opacity(0.7))
        .hover(move |s| s.bg(hover))
        .p(px(12.0))
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::S)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name.into()))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub.into())),
                )
                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.accent).child(format!("{}%", (pct * 100.0).round() as i32))),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(p.surface_tertiary)
                .overflow_hidden()
                .child(div().h_full().w(relative(pct.clamp(0.0, 1.0))).rounded_full().bg(p.accent)),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .text_token(TextStyle::Micro)
                .text_color(p.muted)
                .child(tasks_text.into())
                .child(hours_text.into()),
        )
        .pressable(None, 12.0, p)
}

/// Caja de vista previa de texto (resúmenes diarios WhatsApp / Correo / Estado de negocio).
pub fn summary_preview_box(id: impl Into<ElementId>, text: impl Into<SharedString>, max_h: f32, p: Palette) -> Div {
    div()
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary.opacity(0.75))
        .border_1()
        .border_color(p.border.opacity(0.85))
        .overflow_hidden()
        .child(
            ScrollArea::vertical(id, p.surface_secondary)
                .max_height(px(max_h))
                .shadow_depth(20.0)
                .child(
                    div()
                        .w_full()
                        .p_token(Space::L)
                        .text_sm()
                        .line_height(px(21.0))
                        .text_color(p.fg)
                        .child(text.into()),
                ),
        )
}

/// Barra de aviso manual y selector de modo al portal del cliente (para Tareas y Proyectos).
pub fn portal_notify_box(
    last_sent: Option<SharedString>,
    mode_selector: AnyElement,
    send_btn: AnyElement,
    p: Palette,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .child(div().text_xs().text_color(p.muted).child("Avisa al cliente en su APK cuando completes o avances en este trabajo. Por defecto es manual."))
        .child(mode_selector)
        .child(
            div()
                .w_full()
                .pt_token(Space::Xs)
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::S)
                .child(div().text_token(TextStyle::Micro).text_color(p.muted).child(last_sent.unwrap_or_else(|| "Sin avisos enviados aún".into())))
                .child(send_btn),
        )
}

/// Pie de modal alineado (izquierda + derecha).
pub fn modal_footer_row(left: Vec<AnyElement>, right: Vec<AnyElement>) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::M)
        .child(div().flex().items_center().gap_token(Space::S).children(left))
        .child(div().flex().items_center().gap_token(Space::S).children(right))
}

/// Fila con un punto de checklist dentro del asistente (texto + botón quitar).
pub fn wizard_check_row(text: impl Into<SharedString>, remove_btn: AnyElement, p: Palette) -> Div {
    div()
        .w_full()
        .rounded_token(Radius::Sm)
        .bg(p.surface_secondary.opacity(0.65))
        .border_1()
        .border_color(p.border.opacity(0.6))
        .px(px(10.0))
        .py(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::S)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(icon(IconName::CircleDashed, 13.0, p.muted))
                .child(div().truncate().text_sm().text_color(p.fg).child(text.into())),
        )
        .child(remove_btn)
}

/// Bloque de resumen final en el último paso del asistente.
pub fn wizard_review_card(rows: Vec<(String, String)>, p: Palette) -> Div {
    let mut col = div()
        .w_full()
        .rounded_token(Radius::Card)
        .bg(p.surface_secondary.opacity(0.55))
        .border_1()
        .border_color(p.border.opacity(0.8))
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0));
    for (k, v) in rows {
        col = col.child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_token(Space::M)
                .text_xs()
                .child(div().text_color(p.muted).child(k))
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(v)),
        );
    }
    col
}

/// Contenedor simple de columna con ancho completo y separación por token.
pub fn vstack(gap: Space, items: Vec<AnyElement>) -> Div {
    div().w_full().min_w_0().flex().flex_col().gap_token(gap).children(items)
}

/// Fila con botón flexible a la derecha (input + botón «Añadir»).
pub fn input_action_row(input: AnyElement, action: AnyElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_token(Space::S)
        .child(div().flex_1().min_w_0().child(input))
        .child(action)
}

/// Etiqueta de fila con `flex_1` y valor/acción a la derecha (para listas de Dinero y Estado de negocio).
pub fn linked_doc_row(
    id: impl Into<ElementId>,
    ico: IconName,
    tone_color: Hsla,
    title: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    amount: impl Into<SharedString>,
    badge: AnyElement,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary.opacity(0.6);
    div()
        .id(id)
        .w_full()
        .rounded_token(Radius::Control)
        .bg(p.surface_secondary.opacity(0.5))
        .border_1()
        .border_color(p.border.opacity(0.7))
        .hover(move |s| s.bg(hover))
        .px(px(12.0))
        .py(px(9.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::M)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .child(
                    div()
                        .size(px(28.0))
                        .flex_none()
                        .rounded_token(Radius::Sm)
                        .bg(tone_color.opacity(0.14))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 14.0, tone_color)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title.into()))
                        .child(div().truncate().text_xs().text_color(p.muted).child(sub.into())),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_token(Space::S)
                .child(badge)
                .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(amount.into())),
        )
        .pressable(None, 12.0, p)
}
