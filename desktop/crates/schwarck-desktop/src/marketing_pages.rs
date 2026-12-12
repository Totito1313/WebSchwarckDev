//! Las fichas de Marketing: una publicación (`Pieza.jsx`), una campaña (`CampanaPage`) y una
//! marca (`MarcaPage` de `MarketingMas.jsx`). Cada cambio se guarda solo.

use std::sync::Arc;

use crate::customers::{eyebrow, panel};
use crate::marketing_view::{MkMenu, brand_mark, brand_of, hexc, post_status_chip};
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::projects::{StepTarget, stepper};
use crate::{ConfirmDelete, SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{linear_color_stop, linear_gradient};
use gpui::{AnyElement, ClickEvent, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use schwarck_core::marketing::{self as mk};
use schwarck_core::models::{BASE_CURRENCY, Lead, Post, date_text_es, js_number, money, now_iso, today_iso};
use schwarck_ui::*;

/// `RATIO` de la vista previa: el alto sobre el ancho.
fn ratio(format: &str) -> f32 {
    match format {
        "reel" | "carrusel" => 5.0 / 4.0,
        "historia" => 4.0 / 3.0,
        "video" => 9.0 / 16.0,
        _ => 1.0,
    }
}

fn field_input(app: &SchwarckApp, st: &Entity<InputState>, p: Palette) -> Div {
    let input = Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
    hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), false, p)
}

fn field_area(app: &SchwarckApp, st: &Entity<TextareaState>, p: Palette) -> Div {
    hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(st).appearance(false)).into_any_element(), app.focused_input == Some(st.entity_id()), false, None, p)
}

fn labeled(label: &str, hint: Option<&str>, control: Div, p: Palette) -> Div {
    hero_text_field(Some(label.to_string().into()), false, hint.map(|h| SharedString::from(h.to_string())), None, control, p)
}

/// `Stat` de `parts.jsx` con su icono arriba a la derecha.
fn stat_icon(label: &str, value: String, sub: String, ico: Option<IconName>, tone: Option<gpui::Hsla>, p: Palette) -> Div {
    hero_card(CardVariant::Default, p)
        .h_full()
        .min_w(px(0.0))
        .child(div().flex().items_start().justify_between().gap(px(8.0)).child(eyebrow(label, p)).children(ico.map(|i| icon(i, 16.0, p.muted))))
        .child(sw_figure(value, 36.0, tone.unwrap_or(p.fg)).truncate())
        .when(!sub.is_empty(), |d| d.child(div().truncate().text_xs().text_color(p.muted).child(sub)))
}

/* ── La publicación ────────────────────────────────────────────────────── */

pub fn render_post(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(x) = app.snapshot.posts.iter().find(|x| x.id == id) else {
        let action = hero_button_md("mk-post-back", None, "Ver Marketing", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_close_page(cx))).into_any_element();
        return empty_state(IconName::Picture, "Esa publicación ya no existe", "", Some(action), p).into_any_element();
    };
    let b = brand_of(app, &x.brand_id);
    let sets = mk::hashtag_sets(app.snapshot.brands.iter().find(|bb| bb.id == x.brand_id));
    let leads: Vec<&Lead> = mk::leads_of(x, &app.snapshot.leads);
    let eng = mk::engagement(x);
    let at = mk::status_index(&x.status);
    let last = mk::POST_STATUS.len() - 1;

    // La ruta y «Copiar el copy» / «Duplicar».
    let back_hover = p.fg;
    let nav = div()
        .flex()
        .min_w(px(0.0))
        .items_center()
        .gap(px(6.0))
        .text_sm()
        .text_color(p.muted)
        .child(
            div()
                .id("mk-post-crumb")
                .flex()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .hover(move |s| s.text_color(back_hover))
                .child(icon(IconName::ArrowLeft, 16.0, p.muted))
                .child("Marketing")
                .on_click(cx.listener(|this, _ev, _w, cx| this.mk_close_page(cx))),
        )
        .child("/")
        .child(div().flex().items_center().gap(px(6.0)).text_color(p.fg).child(div().size(px(8.0)).rounded_full().bg(hexc(&mk::brand_color(b)))).child(b.map(|b| b.name.clone()).unwrap_or_else(|| "Sin marca".into())));
    let ig = mk::ig_text(x);
    let ig_copy = ig.clone();
    let id_dup = x.id.clone();
    let actions = button_group(
        vec![
            group_segment_button_edge("mk-post-copy", Some(IconName::Copy), Some("Copiar el copy".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Left, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&ig_copy, "Copy de Instagram", cx)))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-post-dup", None, Some("Duplicar".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Right, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_duplicate(&id_dup, true, cx)))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    );
    let top = div().w_full().flex().flex_wrap().items_center().justify_between().gap(px(12.0)).child(nav).child(actions);
    let big = app.view_w >= 640.0;
    let title = Input::new(&app.mk.title).appearance(false).text_size(px(if big { 36.0 } else { 30.0 })).font_weight(FontWeight::SEMIBOLD).py(px(4.0)).w_full();

    // «Etapa».
    let steps: Vec<(String, Option<String>)> = mk::POST_STATUS.iter().map(|(_, l)| ((*l).to_string(), None)).collect();
    let current = if at == last { mk::POST_STATUS.len() } else { at };
    let etapa = widget_pro(
        "Etapa",
        None,
        Some(div().text_xs().text_color(p.muted).child(mk::status_label(&x.status)).into_any_element()),
        false,
        stepper("mk-stage", steps, current, StepTarget::Post(x.id.clone()), false, p, cx),
        p,
    );

    // «Planificación».
    let col_w = if app.view_w >= 1024.0 { (app.view_w - 360.0 - 160.0) / 2.0 } else { 280.0 };
    let brands: Vec<(String, String, Option<String>)> = mk::sorted_brands(&app.snapshot.brands).iter().map(|b| (b.id.clone(), b.name.clone(), None)).collect();
    let mut camps: Vec<(String, String, Option<String>)> = vec![("_none".into(), "Sin campaña".into(), None)];
    camps.extend(mk::sorted_campaigns(&app.snapshot.campaigns).iter().map(|c| (c.id.clone(), c.name.clone(), None)));
    let formats: Vec<(String, String, Option<String>)> = mk::FORMATS.iter().map(|(k, l)| ((*k).into(), (*l).into(), None)).collect();
    let roles: Vec<(String, String, Option<String>)> = mk::ROLES.iter().map(|(k, l, s, d)| ((*k).into(), format!("{l} · {s}"), Some((*d).into()))).collect();
    let cats: Vec<(String, String, Option<String>)> = mk::POST_CATEGORIES.iter().map(|c| ((*c).into(), (*c).into(), None)).collect();
    let pillars = mk::pillars_of(b);
    let sel = |key: &'static str, label: &'static str, value: String, opts: Vec<(String, String, Option<String>)>, cx: &mut Context<SchwarckApp>| -> AnyElement {
        crate::hours::select_field(
            &format!("mk-{key}"),
            Some(label),
            &value,
            &opts,
            app.active_combobox == Some(key),
            col_w.max(220.0),
            22,
            app.combobox_seq,
            move |this, cx| this.toggle_combobox(key, cx),
            move |this, v, _w, cx| {
                this.active_combobox = None;
                this.mk_post_pick(key, v, cx);
            },
            p,
            cx,
        )
        .into_any_element()
    };
    let mut plan = div().w_full().grid().grid_cols(if big { 2 } else { 1 }).gap(px(16.0));
    plan = plan
        .child(sel("mk-brand", "Marca", x.brand_id.clone(), brands, cx))
        .child(sel("mk-campaign", "Campaña", if x.campaign_id.is_empty() { "_none".into() } else { x.campaign_id.clone() }, camps, cx))
        .child(post_date_field(app, &x.date, p, cx))
        .child(labeled("Hora", None, field_input(app, &app.mk.time, p), p))
        .child(sel("mk-format", "Formato", x.format.clone(), formats, cx))
        .child(sel("mk-role", "Rol en el embudo", x.role.clone(), roles, cx))
        .child(sel("mk-category", "Categoría", x.category.clone(), cats, cx));
    if !pillars.is_empty() {
        let mut opts: Vec<(String, String, Option<String>)> = vec![("_none".into(), "Sin pilar".into(), None)];
        opts.extend(pillars.iter().map(|x| (x.clone(), x.clone(), None)));
        plan = plan.child(sel("mk-pillar", "Pilar", if x.pillar.is_empty() { "_none".into() } else { x.pillar.clone() }, opts, cx));
    }
    let planning = widget_pro(
        "Planificación",
        None,
        None,
        false,
        div().w_full().flex().flex_col().gap(px(16.0)).child(plan).child(labeled("Guion visual", None, field_area(app, &app.mk.script, p), p)),
        p,
    );

    // «Copy» con Instagram y Facebook.
    let cidx = usize::from(app.mk.copy_fb);
    let copy_tabs = sliding_tabs(
        &app.tabs_reg,
        "mk-copy-net",
        cidx,
        TabsVariant::Track,
        vec![
            tab_item("mk-net-ig", None, "Instagram", cidx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.copy_fb = false;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("mk-net-fb", None, "Facebook", cidx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.copy_fb = true;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );
    let copy_body: Div = if !app.mk.copy_fb {
        let ig_copy = ig.clone();
        let mut tpl = div().relative().child(
            group_segment_button_edge("mk-tpl", Some(IconName::ChevronDown), Some("Plantilla".into()), BtnVariant::Tertiary, BtnSize::Sm, SegmentEdge::Left, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| this.mk_toggle_menu(MkMenu::Template, cx))),
        );
        if app.mk.menu == Some(MkMenu::Template) {
            let rows: Vec<AnyElement> = mk::TEMPLATES
                .iter()
                .map(|&(k, label, note)| {
                    menu_row(format!("mk-tpl-{k}"), None, label, Some(note), false, false, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_apply_template(k, window, cx))).into_any_element()
                })
                .collect();
            tpl = tpl.child(div().absolute().top(px(36.0)).right_0().child(below_end(app.mk.seq, 40.0, panel_box(240.0, rows, p))));
        }
        let group = button_group(
            vec![
                tpl.into_any_element(),
                button_group_separator(false, p).into_any_element(),
                group_segment_button_edge("mk-ig-copy", Some(IconName::Copy), Some("Copiar".into()), BtnVariant::Tertiary, BtnSize::Sm, SegmentEdge::Right, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&ig_copy, "Copy de Instagram", cx)))
                    .into_any_element(),
            ],
            BtnVariant::Tertiary,
            p,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().flex().justify_end().child(group))
            .child(field_area(app, &app.mk.copy_ig, p))
            .child(div().mt(px(-4.0)).flex().justify_end().text_xs().text_color(p.muted).child(format!("{} / 2.200", x.copy_ig.chars().count())))
            .child(labeled("Hashtags", None, field_input(app, &app.mk.hashtags, p), p))
            .when(!sets.is_empty(), |d| {
                // Los grupos de hashtags de la marca: un clic los suma a los de la pieza.
                let mut row = div().mt(px(-4.0)).flex().flex_wrap().gap(px(6.0));
                for (i, (name, tags)) in sets.into_iter().enumerate() {
                    let tip: SharedString = tags.clone().into();
                    row = row.child(
                        div()
                            .id(ElementId::Name(format!("mk-hset-{i}").into()))
                            .cursor_pointer()
                            .tip(tip, p)
                            .on_click(cx.listener(move |this, _ev, window, cx| this.mk_add_hashtags(&tags, window, cx)))
                            .child(hero_chip_sized(name, Tone::Default, ChipVariant::Soft, ChipSize::Sm, Some(IconName::Plus), false, p)),
                    );
                }
                d.child(row)
            })
    } else {
        let fb = x.copy_fb.clone();
        let group = button_group(
            vec![
                group_segment_button_edge("mk-fb-from", None, Some("Desde Instagram".into()), BtnVariant::Tertiary, BtnSize::Sm, SegmentEdge::Left, p)
                    .on_click(cx.listener(|this, _ev, window, cx| this.mk_from_instagram(window, cx)))
                    .into_any_element(),
                button_group_separator(false, p).into_any_element(),
                group_segment_button_edge("mk-fb-copy", Some(IconName::Copy), Some("Copiar".into()), BtnVariant::Tertiary, BtnSize::Sm, SegmentEdge::Right, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&fb, "Copy de Facebook", cx)))
                    .into_any_element(),
            ],
            BtnVariant::Tertiary,
            p,
        );
        div().flex().flex_col().gap(px(12.0)).child(div().flex().justify_end().child(group)).child(field_area(app, &app.mk.copy_fb_in, p))
    };
    let copy = widget_pro("Copy", None, Some(copy_tabs.into_any_element()), false, copy_body, p);

    // «Resultados».
    let mut steppers = div().w_full().grid().grid_cols(if big { 4 } else { 2 }).gap_x(px(16.0)).gap_y(px(20.0));
    for (k, label) in mk::METRICS {
        let v = x.metric(k);
        // Con Mayús va de 10 en 10, para pasar el alcance de una publicación sin cien clics.
        let step = |ev: &ClickEvent| if ev.modifiers().shift { 10.0 } else { 1.0 };
        let dec = stepper_btn(ElementId::Name(format!("mk-m-dec-{k}").into()), IconName::Minus, p)
            .tip("Restar (Mayús: de 10 en 10)", p)
            .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| this.mk_metric(k, -step(ev), cx)));
        let inc = stepper_btn(ElementId::Name(format!("mk-m-inc-{k}").into()), IconName::Plus, p)
            .tip("Sumar (Mayús: de 10 en 10)", p)
            .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| this.mk_metric(k, step(ev), cx)));
        steppers = steppers.child(number_stepper(label, js_number(v), dec.into_any_element(), inc.into_any_element(), p));
    }
    let leads_box: AnyElement = if leads.is_empty() {
        div().text_sm().text_color(p.muted).child("Ninguno todavía.").into_any_element()
    } else {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .children(leads.iter().map(|l| {
                let lid = l.id.clone();
                div()
                    .id(ElementId::Name(format!("mk-lead-{}", l.id).into()))
                    .cursor_pointer()
                    .child(hero_chip_sized(if l.name.is_empty() { l.company.clone() } else { l.name.clone() }, Tone::Accent, ChipVariant::Soft, ChipSize::Sm, None, false, p))
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.go_section(crate::Section::Leads, cx);
                        this.open_lead(&lid, window, cx);
                    }))
            }))
            .into_any_element()
    };
    let results = widget_pro(
        "Resultados",
        None,
        Some(div().text_xs().text_color(p.muted).child(format!("Interacción: {}", mk::pct_text(eng))).into_any_element()),
        false,
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(steppers)
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(if big { 2 } else { 1 })
                    .gap(px(16.0))
                    .child(labeled("Enlace a la publicación", None, field_input(app, &app.mk.url, p), p))
                    .child(div().flex().flex_col().gap(px(6.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Leads que trajo")).child(div().min_h(px(40.0)).flex().items_center().child(leads_box))),
            ),
        p,
    );
    let notes = labeled("Notas", None, field_area(app, &app.mk.notes, p), p);
    let id_del = x.id.clone();
    let title_del = if x.title.is_empty() { "la publicación".to_string() } else { x.title.clone() };
    let delete = div().child(
        hero_button_icon("mk-post-del", IconName::TrashBin, "Eliminar la publicación", BtnVariant::DangerSoft, p).on_click(cx.listener(move |this, _ev, _w, cx| {
            this.request_delete(
                ConfirmDelete { table: "crm_posts", ids: vec![id_del.clone()], heading: format!("¿Eliminar «{title_del}»?"), message: String::new(), close_editor: true },
                cx,
            )
        })),
    );
    let left = div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(24.0)).child(planning).child(copy).child(results).child(notes).child(delete);

    // La vista previa.
    let mut chips = div().flex().flex_wrap().justify_center().gap(px(6.0));
    if let Some(r) = mk::role(&x.role) {
        chips = chips.child(hero_chip_sized(r.1, Tone::Default, ChipVariant::Soft, ChipSize::Sm, None, false, p));
    }
    chips = chips.child(hero_chip_sized(mk::format_label(&x.format), Tone::Default, ChipVariant::Tertiary, ChipSize::Sm, None, false, p));
    let aside = div()
        .flex()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(12.0))
        .child(div().flex().justify_center().child(eyebrow("Vista previa", p)))
        .child(phone_preview(app, x, b, p, cx))
        .child(chips);
    let body = if app.view_w >= 1024.0 {
        div().w_full().flex().items_start().gap(px(24.0)).child(left).child(div().w(px(360.0)).flex_none().child(aside))
    } else {
        div().w_full().flex().flex_col().gap(px(24.0)).child(left).child(aside)
    };
    div().w_full().flex().flex_col().gap(px(24.0)).child(top).child(title).child(etapa).child(body).into_any_element()
}

/// `DateInput` de la pieza.
fn post_date_field(app: &SchwarckApp, value: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let key = "mk-date";
    let open = app.active_combobox == Some(key);
    let shown = format_date_es(value);
    let current = value.to_string();
    let trigger = hero_date_trigger("mk-date-t", shown.clone().unwrap_or_else(|| "dd/mm/aaaa".to_string()), shown.is_none(), open, p)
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
            let mut cell = hero_calendar_cell(ElementId::Name(format!("mk-date-c{i}").into()), d, iso == value, iso == today, p);
            if !d.outside {
                cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.active_combobox = None;
                    this.mk_post_pick("mk-date", iso.clone(), cx);
                }));
            }
            cells.push(cell.into_any_element());
        }
        let prev = hero_calendar_nav("mk-date-prev", true, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.task_cal = step_month(this.task_cal.0, this.task_cal.1, -1);
                cx.notify();
            }))
            .into_any_element();
        let next = hero_calendar_nav("mk-date-next", false, p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.task_cal = step_month(this.task_cal.0, this.task_cal.1, 1);
                cx.notify();
            }))
            .into_any_element();
        wrap = wrap.child(hero_date_popover(app.combobox_seq, 140.0, hero_calendar(y, m, prev, next, cells, p).into_any_element(), 22, p));
    }
    hero_text_field(Some("Fecha".into()), false, None, None, wrap, p).into_any_element()
}

/// `PhonePreview`: cabecera de la marca, la pieza, las acciones y el copy, como en el teléfono.
fn phone_preview(app: &SchwarckApp, x: &Post, b: Option<&schwarck_core::models::Brand>, _p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let color = hexc(&mk::brand_color(b));
    let handle = b.map(|b| if b.handle.is_empty() { b.name.clone() } else { b.handle.clone() }).unwrap_or_else(|| "marca".into());
    let handle = handle.trim_start_matches('@').to_string();
    let text = mk::ig_text(x);
    let ink = Palette::ink_dark();
    let soft = color_from_hex(0x6e6e73);
    let avatar = div().size(px(32.0)).rounded_full().p(px(2.0)).bg(linear_gradient(135.0, linear_color_stop(color, 0.0), linear_color_stop(color_from_hex(0xf97316), 1.0))).child(
        div()
            .size_full()
            .rounded_full()
            .border_2()
            .border_color(gpui::white())
            .bg(color)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(gpui::white())
            .child(handle.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default()),
    );
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(10.0))
        .child(avatar)
        .child(
            div()
                .min_w(px(0.0))
                .flex_1()
                .child(div().truncate().font_weight(FontWeight::BOLD).child(handle.clone()))
                .child(div().truncate().text_size(px(11.0)).text_color(soft).child(if x.format.is_empty() { "Publicación".to_string() } else { mk::format_label(&x.format) })),
        );
    let headline = if !x.headline().is_empty() {
        x.headline().to_string()
    } else if !x.title.is_empty() {
        x.title.clone()
    } else {
        "Título de la pieza".into()
    };
    let width = 320.0;
    let mut media = div()
        .relative()
        .w_full()
        .h(px(width * ratio(&x.format)))
        .flex()
        .items_center()
        .justify_center()
        .p(px(20.0))
        .bg(linear_gradient(160.0, linear_color_stop(color.opacity(0.13), 0.0), linear_color_stop(color.opacity(0.4), 1.0)))
        .child(
            div()
                .max_w(relative_w(0.85))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .text_center()
                .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink.opacity(0.6)).child(if x.category.is_empty() { "PIEZA".to_string() } else { x.category.to_uppercase() }))
                .child(div().text_lg().font_weight(FontWeight::BOLD).line_height(px(22.0)).child(headline))
                .when(!x.visual_script.is_empty(), |d| d.child(div().line_clamp(3).text_size(px(11.0)).text_color(ink.opacity(0.7)).child(x.visual_script.clone()))),
        );
    if x.format == "carrusel" {
        media = media.child(div().absolute().bottom(px(8.0)).left_0().right_0().flex().justify_center().gap(px(4.0)).children((0..4).map(|i| div().size(px(6.0)).rounded_full().bg(if i == 0 { gpui::white() } else { gpui::white().opacity(0.6) }))));
    }
    let actions = div()
        .flex()
        .items_center()
        .gap(px(14.0))
        .px(px(12.0))
        .pt(px(10.0))
        .pb(px(4.0))
        .child(icon(IconName::Heart, 20.0, ink.into()))
        .child(icon(IconName::Comment, 20.0, ink.into()))
        .child(icon(IconName::PaperPlane, 20.0, ink.into()))
        .child(div().flex_1())
        .child(icon(IconName::Bookmark, 20.0, ink.into()));
    let likes = x.metric("likes");
    let open = app.mk.preview_open;
    let long = text.chars().count() > 120;
    let mut caption = div()
        .px(px(12.0))
        .pt(px(4.0))
        .pb(px(12.0))
        .child({
            let line = div().child(div().font_weight(FontWeight::BOLD).child(format!("{handle} ")));
            let line = if text.is_empty() { line.child(div().text_color(soft).child("El copy aparecerá aquí.")) } else { line.child(text.clone()) };
            if open { line } else { line.line_clamp(3) }
        });
    if long {
        caption = caption.child(
            div()
                .id("mk-prev-more")
                .text_size(px(12.0))
                .text_color(soft)
                .cursor_pointer()
                .child(if open { "menos" } else { "… más" })
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.mk.preview_open = !this.mk.preview_open;
                    cx.notify();
                })),
        );
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(&x.date, "%Y-%m-%d") {
        use chrono::Datelike;
        const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
        let when = format!("{} de {}{}", d.day(), MONTHS[d.month0() as usize], if x.time.is_empty() { String::new() } else { format!(" · {}", x.time) });
        caption = caption.child(div().mt(px(4.0)).text_size(px(10.0)).text_color(soft).child(when.to_uppercase()));
    }
    div()
        .mx_auto()
        .w_full()
        .max_w(px(340.0))
        .rounded(px(36.0))
        .bg(Palette::ink_dark())
        .p(px(10.0))
        .child(
            div()
                .overflow_hidden()
                .rounded(px(28.0))
                .bg(gpui::white())
                .text_size(px(13.0))
                .text_color(ink)
                .child(head)
                .child(media)
                .child(actions)
                .when(likes > 0.0, |d| d.child(div().px(px(12.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(format!("{} Me gusta", mk::big_num(likes)))))
                .child(caption),
        )
        .into_any_element()
}

fn relative_w(f: f32) -> gpui::DefiniteLength {
    gpui::relative(f)
}

/* ── La campaña ────────────────────────────────────────────────────────── */

pub fn render_campaign(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(c) = app.snapshot.campaigns.iter().find(|c| c.id == id) else {
        let action = hero_button_md("mk-cmp-back", None, "Ver campañas", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("campanas", cx))).into_any_element();
        return empty_state(IconName::Flag, "Esa campaña ya no existe", "", Some(action), p).into_any_element();
    };
    let s = mk::campaign_stats(c, &app.snapshot.posts, &app.snapshot.leads);
    let b = brand_of(app, &c.brand_id);
    let color = if c.color.is_empty() { mk::CAMPAIGN_COLORS[0].to_string() } else { c.color.clone() };
    let when = (!c.start.is_empty()).then(|| format!("{} → {}", date_text_es(&c.start), if c.end.is_empty() { "sin final".to_string() } else { date_text_es(&c.end) }));
    let sub: Vec<String> = [b.map(|b| b.name.clone()), when].into_iter().flatten().collect();
    let status_btn = crate::marketing_view::campaign_status_menu(app, c, p, cx);
    let text = div()
        .flex()
        .min_w(px(0.0))
        .flex_1()
        .flex_col()
        .gap(px(4.0))
        .child(eyebrow("Campaña", p))
        .child(div().text_size(px(if app.view_w >= 640.0 { 30.0 } else { 24.0 })).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(c.name.clone()))
        .child(div().text_sm().text_color(p.muted).child(sub.join(" · ")))
        .child(div().mt(px(4.0)).flex().flex_wrap().items_center().gap(px(8.0)).child(status_btn).when(!c.goal.is_empty(), |d| d.child(div().text_sm().text_color(p.fg).child(c.goal.clone()))));
    let cid_edit = c.id.clone();
    let cid_lead = c.id.clone();
    let cid_post = c.id.clone();
    let group = button_group(
        vec![
            group_segment_button_edge("mk-cmp-edit", Some(IconName::Pencil), Some("Editar".into()), BtnVariant::Secondary, BtnSize::Md, SegmentEdge::Left, p)
                .on_click(cx.listener(move |this, _ev, window, cx| this.mk_open_campaign_form(Some(&cid_edit), window, cx)))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-cmp-lead", Some(IconName::Funnel), Some("Nuevo lead".into()), BtnVariant::Secondary, BtnSize::Md, SegmentEdge::Right, p)
                .on_click(cx.listener(move |this, _ev, window, cx| this.mk_campaign_lead(&cid_lead, window, cx)))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    );
    let new_post = hero_button_md("mk-cmp-post", Some(IconName::Plus), "Nueva publicación", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_campaign_post(&cid_post, cx)));
    let back = icon_button("mk-cmp-x", IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Md, p).tip("Volver", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("campanas", cx)));
    let head = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_start()
        .gap(px(12.0))
        .child(back)
        .child(crate::marks::mark_view(if c.icon.is_empty() { "i:flag" } else { &c.icon }, &crate::marks::letters("", &c.name), hexc(&color), 48.0))
        .child(text)
        .child(group)
        .child(new_post);

    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let cur = if c.currency.is_empty() { BASE_CURRENCY } else { c.currency.as_str() };
    let stats = div()
        .w_full()
        .grid()
        .grid_cols(if app.view_w >= 1024.0 { 4 } else { 2 })
        .gap(px(12.0))
        .child(stat_icon(
            "Publicaciones",
            format!("{} / {}", s.published.len(), s.posts.len()),
            if s.reach > 0.0 { format!("{} de alcance", mk::big_num(s.reach)) } else { "Publicadas del total".into() },
            Some(IconName::Calendar),
            None,
            p,
        ))
        .child(stat_icon(
            "Leads",
            if s.target > 0.0 { format!("{} / {}", s.leads.len(), s.target as i64) } else { s.leads.len().to_string() },
            plural(s.won.len(), "ganado", "ganados"),
            Some(IconName::Funnel),
            None,
            p,
        ))
        .child(stat_icon(
            "Coste por lead",
            s.cpl.map(|v| money(v, cur)).unwrap_or_else(|| "—".into()),
            if s.spent != 0.0 {
                format!("{} gastados", money(s.spent, cur))
            } else if c.budget != 0.0 {
                format!("Con el presupuesto de {}", money(c.budget, cur))
            } else {
                "Sin presupuesto".into()
            },
            None,
            None,
            p,
        ))
        .child(stat_icon(
            "Ventas",
            money(s.won_value, cur),
            s.roi.map(|r| format!("Retorno del {} %", (r * 100.0).round() as i64)).unwrap_or_else(|| "De los leads ganados".into()),
            Some(IconName::ChartColumn),
            s.roi.filter(|r| *r < 0.0).map(|_| p.danger),
            p,
        ));

    let row_link = |key: String, title: String, sub: String, chip: Div| {
        let hover = p.surface_secondary;
        div()
            .id(ElementId::Name(key.into()))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(16.0))
            .px(px(8.0))
            .py(px(8.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title)).child(div().truncate().text_xs().text_color(p.muted).child(sub)))
            .child(chip)
    };
    let posts_body: AnyElement = if s.posts.is_empty() {
        div().text_sm().text_color(p.muted).child("Crea una publicación en esta campaña o elígela en la ficha de una existente.").into_any_element()
    } else {
        let mut list: Vec<&Post> = s.posts.clone();
        list.sort_by(|a, b| mk::by_date(a, b));
        let mut ul = div().flex().flex_col();
        for x in list {
            let e = mk::engagement(x);
            let n = mk::leads_of(x, &app.snapshot.leads).len();
            let sub: Vec<String> = [Some(date_text_es(&x.date)).filter(|d| !d.is_empty()), e.map(|_| format!("Interacción {}", mk::pct_text(e))), (n > 0).then(|| plural(n, "lead", "leads"))].into_iter().flatten().collect();
            let pid = x.id.clone();
            ul = ul.child(
                row_link(format!("mk-cmp-p-{}", x.id), if x.title.is_empty() { "Sin título".into() } else { x.title.clone() }, sub.join(" · "), post_status_chip(&x.status, p))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_open_post(&pid, cx))),
            );
        }
        ul.into_any_element()
    };
    let leads_body: AnyElement = if s.leads.is_empty() {
        div().text_sm().text_color(p.muted).child("Al apuntar un lead, elige esta campaña en «De dónde vino».").into_any_element()
    } else {
        let mut ul = div().flex().flex_col();
        for l in &s.leads {
            let (label, tone) = crate::forms::lead_stage(&l.stage);
            let sub: Vec<String> = [Some(l.interest.clone()).filter(|x| !x.is_empty()), (l.value != 0.0).then(|| money(l.value, if l.currency.is_empty() { BASE_CURRENCY } else { &l.currency }))].into_iter().flatten().collect();
            let lid = l.id.clone();
            let name = if !l.name.is_empty() { l.name.clone() } else if !l.company.is_empty() { l.company.clone() } else { "Sin nombre".into() };
            ul = ul.child(
                row_link(format!("mk-cmp-l-{}", l.id), name, if sub.is_empty() { "Sin detalle".into() } else { sub.join(" · ") }, hero_chip_sized(label, tone, ChipVariant::Soft, ChipSize::Sm, None, false, p))
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.go_section(crate::Section::Leads, cx);
                        this.open_lead(&lid, window, cx);
                    })),
            );
        }
        ul.into_any_element()
    };
    let two = div().w_full().gap(px(16.0));
    let two = if app.view_w >= 1024.0 { two.grid().grid_cols(2) } else { two.flex().flex_col() };
    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(24.0))
        .child(head)
        .child(stats)
        .child(plan_panel(app, c, p, cx))
        .child(
            two.child(panel("Publicaciones", Some(if s.posts.is_empty() { "Ninguna todavía." } else { "Por fecha." }.into()), None, posts_body, p))
                .child(panel("Leads", Some(if s.leads.is_empty() { "Ninguno todavía." } else { "Los que llegaron por esta campaña." }.into()), None, leads_body, p)),
        );
    if !c.notes.is_empty() {
        page = page.child(panel("Notas", None, None, div().text_sm().text_color(p.fg).child(c.notes.clone()), p));
    }
    page.into_any_element()
}

/// «Plan y reparto»: el ritmo, las redes, el mensaje y cuántas de cada formato y de cada papel en
/// el embudo, frente a lo que ya tiene la campaña, y cómo caen sus semanas. «Crear las que faltan»
/// pone como ideas lo que el reparto pide y todavía no existe.
fn plan_panel(app: &SchwarckApp, c: &schwarck_core::models::Campaign, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let (formats, roles) = mk::plan_rows(c, &app.snapshot.posts);
    let weeks = mk::plan_weeks(c, &app.snapshot.posts);
    let n_weeks = mk::campaign_weeks(c);
    let planned_total: u32 = formats.iter().map(|r| r.planned).sum();
    let missing: usize = formats.iter().map(|r| (r.planned as usize).saturating_sub(r.actual)).sum();
    let color = hexc(if c.color.is_empty() { mk::CAMPAIGN_COLORS[0] } else { &c.color });

    // Una fila del reparto: nombre, «hay / se quieren», su barra y − / +.
    let row = |group: &'static str, r: &mk::PlanRow, bar: gpui::Hsla, cx: &mut Context<SchwarckApp>| {
        let (k1, k2, cid1, cid2) = (r.key, r.key, c.id.clone(), c.id.clone());
        let inc_sel = format!("mk-plan-{group}-{}-inc", r.key);
        let pct = if r.planned == 0 { if r.actual > 0 { 1.0 } else { 0.0 } } else { (r.actual as f32 / r.planned as f32).min(1.0) };
        let done = r.planned > 0 && r.actual >= r.planned as usize;
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .py(px(4.0))
            .child(div().w(px(96.0)).flex_none().truncate().text_sm().text_color(p.fg).child(r.label))
            .child(div().flex_1().h(px(6.0)).rounded_full().bg(p.surface_tertiary).child(div().h_full().w(gpui::relative(pct)).rounded_full().bg(if done { p.success } else { bar })))
            .child(div().w(px(56.0)).flex_none().text_right().text_xs().text_color(if done { p.success } else { p.muted }).child(if r.planned == 0 { format!("{}", r.actual) } else { format!("{} / {}", r.actual, r.planned) }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .child(icon_button(ElementId::Name(format!("mk-plan-{group}-{}-dec", r.key).into()), IconName::Minus, BtnVariant::Ghost, BtnSize::Sm, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.mk_plan(&cid1, cx, |plan| {
                            let map = if group == "f" { &mut plan.formats } else { &mut plan.roles };
                            let v = map.get(k1).copied().unwrap_or(0).saturating_sub(1);
                            if v == 0 {
                                map.remove(k1);
                            } else {
                                map.insert(k1.to_string(), v);
                            }
                        })
                    })))
                    .child(icon_button(ElementId::Name(format!("mk-plan-{group}-{}-inc", r.key).into()), IconName::Plus, BtnVariant::Ghost, BtnSize::Sm, p).debug_selector(move || inc_sel).on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.mk_plan(&cid2, cx, |plan| {
                            let map = if group == "f" { &mut plan.formats } else { &mut plan.roles };
                            let v = (map.get(k2).copied().unwrap_or(0) + 1).min(200);
                            map.insert(k2.to_string(), v);
                        })
                    }))),
            )
    };
    let mut fmt_col = div().flex().flex_col().child(div().pb(px(4.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("POR FORMATO"));
    for r in &formats {
        fmt_col = fmt_col.child(row("f", r, color, cx));
    }
    let mut role_col = div().flex().flex_col().child(div().pb(px(4.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("POR PAPEL EN EL EMBUDO"));
    for r in &roles {
        role_col = role_col.child(row("r", r, hexc(&format!("#{:06x}", mk::role_hex(r.key))), cx));
    }

    // Las redes.
    let mut chans = div().flex().flex_wrap().gap(px(6.0));
    for (k, label) in mk::CHANNELS {
        let on = c.plan.channels.iter().any(|x| x == k);
        let cid = c.id.clone();
        chans = chans.child(
            div()
                .id(ElementId::Name(format!("mk-plan-ch-{k}").into()))
                .h(px(28.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded_full()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(on, |d| d.bg(p.fg).text_color(p.bg))
                .when(!on, |d| d.bg(p.surface_secondary).text_color(p.muted).hover(|s| s.text_color(p.fg)))
                .when(on, |d| d.child(icon(IconName::Check, 12.0, p.bg)))
                .child(label)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk_plan(&cid, cx, |plan| {
                        if let Some(i) = plan.channels.iter().position(|x| x == k) {
                            plan.channels.remove(i);
                        } else {
                            plan.channels.push(k.to_string());
                        }
                    })
                }))
                .pressable(None, 999.0, p),
        );
    }

    // Las semanas: cuántas caen en cada una frente al ritmo.
    let per = c.plan.per_week;
    let top = weeks.iter().map(|(_, n)| *n as f64).fold(per.max(1.0), f64::max) as f32;
    let mut strip = div().w_full().h(px(96.0)).flex().items_end().gap(px(6.0));
    for (from, n) in &weeks {
        let met = per > 0.0 && *n as f64 >= per;
        strip = strip.child(
            div()
                .flex_1()
                .min_w(px(18.0))
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .items_center()
                .gap(px(4.0))
                .child(div().text_xs().text_color(p.muted).child(n.to_string()))
                .child(div().w_full().h(gpui::relative((*n as f32 / top).max(0.05))).rounded(px(6.0)).bg(if met { p.success } else if *n > 0 { color } else { p.surface_tertiary }))
                .child(div().text_size(px(10.0)).text_color(p.muted).child(schwarck_core::models::short_date_es(from))),
        );
    }
    let rhythm = if per > 0.0 && n_weeks > 0 {
        format!("{} por semana · unas {} en {} semanas", forms::amount_text_es(per), (per * n_weeks as f64).round() as i64, n_weeks)
    } else if n_weeks > 0 {
        format!("{n_weeks} semanas · ponle un ritmo en «Editar»")
    } else {
        "Ponle fechas de inicio y final para ver sus semanas".to_string()
    };
    let cid = c.id.clone();
    let fill = button(
        "mk-plan-fill",
        if missing == 0 { "Nada que crear".to_string() } else { format!("Crear las {missing} que faltan como idea") },
        BtnVariant::Secondary,
        BtnSize::Sm,
        Some(IconName::Sparkles),
        None,
        missing == 0,
        false,
        p,
    )
    .when(missing > 0, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.mk_plan_fill(&cid, cx))));
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Plan y reparto")).child(div().text_xs().text_color(p.muted).child(if planned_total == 0 { "Elige cuántas quieres de cada formato y de cada papel".to_string() } else { format!("{planned_total} piezas en el plan · {rhythm}") })))
        .child(fill);
    let mut body = surface_card(p).w_full().flex().flex_col().gap(px(16.0)).p(px(20.0)).child(head);
    if !c.plan.message.is_empty() {
        body = body.child(div().flex().items_start().gap(px(8.0)).rounded(px(14.0)).bg(color.opacity(0.08)).p(px(12.0)).child(icon(IconName::Megaphone, 16.0, color)).child(div().flex().flex_col().child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("MENSAJE CLAVE")).child(div().text_sm().text_color(p.fg).child(c.plan.message.clone()))));
    }
    let lg = app.view_w >= 1024.0;
    let cols = div().w_full().gap(px(24.0));
    let cols = if lg { cols.grid().grid_cols(2) } else { cols.flex().flex_col() };
    body = body
        .child(div().flex().flex_col().gap(px(8.0)).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("REDES")).child(chans))
        .child(cols.child(fmt_col).child(role_col));
    if !weeks.is_empty() {
        body = body.child(div().flex().flex_col().gap(px(8.0)).child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("SEMANA A SEMANA")).child(strip));
    }
    body.into_any_element()
}

/* ── La marca ──────────────────────────────────────────────────────────── */

pub fn render_brand(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(b) = app.snapshot.brands.iter().find(|b| b.id == id) else {
        let action = hero_button_md("mk-brd-back", None, "Ver marcas", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("marcas", cx))).into_any_element();
        return empty_state(IconName::Palette, "Esa marca ya no existe", "", Some(action), p).into_any_element();
    };
    let posts = app.snapshot.posts.iter().filter(|x| x.brand_id == b.id).count();
    let sub: Vec<String> = [b.handle.clone(), b.industry.clone()].into_iter().filter(|s| !s.is_empty()).collect();
    let (bid_cal, bid_res, bid_post) = (b.id.clone(), b.id.clone(), b.id.clone());
    let group = button_group(
        vec![
            group_segment_button_edge("mk-brd-cal", Some(IconName::Calendar), Some(format!("Su calendario ({posts})").into()), BtnVariant::Secondary, BtnSize::Md, SegmentEdge::Left, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk_set_brand(&bid_cal, cx);
                    this.mk_go_view("calendario", cx);
                }))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-brd-res", Some(IconName::ChartColumn), Some("Resultados".into()), BtnVariant::Secondary, BtnSize::Md, SegmentEdge::Right, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.mk_set_brand(&bid_res, cx);
                    this.mk_go_view("resultados", cx);
                }))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    );
    let new_post = hero_button_md("mk-brd-post", Some(IconName::Plus), "Nueva publicación", BtnVariant::Primary, p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_new_post(None, None, Some(&bid_post), None, cx)));
    let bid_brief = b.id.clone();
    let brief_btn = hero_button_md("mk-brd-brief", Some(IconName::Copy), "Copiar ficha", BtnVariant::Secondary, p)
        .tip("La marca en texto, para pegarla en Claude o pasarla a quien diseña", p)
        .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy_brand_brief(&bid_brief, cx)));
    // Arriba a la izquierda, juntos: volver, el logo y el nombre. Las acciones, a la derecha
    // (y debajo, alineadas a la izquierda, si no caben).
    let title = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .flex_1()
        .min_w(px(280.0))
        .child(icon_button("mk-brd-x", IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Md, p).tip("Volver", p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_go_view("marcas", cx))))
        .child(brand_logo_tile(app, b, 56.0, p))
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .gap(px(2.0))
                .child(eyebrow("Marca", p))
                .child(div().truncate().text_size(px(if app.view_w >= 640.0 { 28.0 } else { 22.0 })).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if b.name.is_empty() { "Sin nombre".to_string() } else { b.name.clone() }))
                .child(div().truncate().text_sm().text_color(p.muted).child(if sub.is_empty() { "Completa sus datos abajo.".to_string() } else { sub.join(" · ") })),
        );
    let head = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(title)
        .child(div().flex().flex_wrap().items_center().gap(px(8.0)).child(group).child(brief_btn).child(new_post));

    // Sus cifras: este mes, lo que viene, leads y seguidores.
    let pulse = mk::brand_pulse(b, &app.snapshot.posts, &app.snapshot.leads, &schwarck_core::models::today_iso());
    let figure = |label: &str, value: String, ico: IconName| {
        div()
            .flex_1()
            .min_w(px(150.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(18.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .p(px(12.0))
            .child(div().size(px(32.0)).flex_none().flex().items_center().justify_center().rounded(px(10.0)).bg(p.surface_secondary).child(icon(ico, 15.0, p.muted)))
            .child(div().flex().flex_col().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string())))
    };
    let figures = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .child(figure("Este mes", pulse.month.to_string(), IconName::Calendar))
        .child(figure(if b.cadence > 0.0 { "Esta semana, de su cadencia" } else { "Esta semana" }, if b.cadence > 0.0 { format!("{} de {}", pulse.week, schwarck_core::models::js_number(b.cadence)) } else { pulse.week.to_string() }, IconName::ChartColumn))
        .child(figure("Por publicar", pulse.upcoming.to_string(), IconName::Clock))
        .child(figure("Leads este mes", pulse.leads_month.to_string(), IconName::Funnel))
        .child(figure("Seguidores", if b.followers > 0.0 { mk::big_num(b.followers) } else { "—".into() }, IconName::Persons));

    // Su portal: un portal por marca para que su cliente (y solo quien trabaja para ella) entre.
    // Hasta saber qué portales hay no se dice «sin portal» ni se ofrece crear otro.
    let known = app.brand_portal(&b.id);
    let portal = known.clone().flatten();
    let bid_portal = b.id.clone();
    let portal_row = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .rounded(px(20.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .px(px(16.0))
        .py(px(12.0))
        .child(div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(p.surface_secondary).child(icon(IconName::Smartphone, 16.0, p.muted)))
        .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(match &portal {
            Some(c) => format!("Portal del cliente: {}", c.name),
            None if known.is_none() => "Portal del cliente".to_string(),
            None => "Todavía sin portal".to_string(),
        })).child(div().text_xs().text_color(p.muted).child(if portal.is_some() {
            "Su cliente ve aquí el calendario, aprueba y te escribe. Los accesos se dan por marca."
        } else if known.is_none() && app.session_email.is_none() {
            "Inicia sesión con la cuenta del estudio para ver si ya tiene portal."
        } else if known.is_none() {
            if app.portal.portals_error.is_empty() { "Mirando si ya tiene portal…" } else { "No se pudo mirar si ya tiene portal. Prueba a entrar en Portal de clientes." }
        } else { "Crea su portal para que el cliente vea el calendario, apruebe y te escriba." })))
        .child(match &portal {
            Some(c) => {
                let cid = c.id.clone();
                hero_button("mk-brd-portal-open", "Ver el portal", BtnVariant::Secondary, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.go_section(crate::Section::Portal, cx);
                        this.portal_to_identity(&cid, cx);
                    }))
                    .into_any_element()
            }
            None if known.is_none() => div().into_any_element(),
            None => hero_button_icon("mk-brd-portal-new", IconName::Plus, "Crear portal", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, w, cx| this.portal_new_for_brand(&bid_portal, w, cx))).into_any_element(),
        });

    let input = |key: &str, label: &str, hint: Option<&str>| labeled(label, hint, field_input(app, app.mk.b_input(key), p), p);
    let area = |key: &str, label: &str, hint: Option<&str>| labeled(label, hint, field_area(app, app.mk.b_area(key), p), p);
    let two = |a: Div, b2: Div| div().w_full().grid().grid_cols(if app.view_w >= 640.0 { 2 } else { 1 }).gap(px(12.0)).child(a).child(b2);
    let has_logo = !b.logo.is_empty();
    let bid_logo = b.id.clone();
    let mut logo_btns = div().flex().gap(px(8.0)).child(
        hero_button_icon("mk-brd-logo", IconName::Picture, if has_logo { "Cambiar logo" } else { "Subir logo" }, BtnVariant::Secondary, p)
            .on_click(cx.listener(|this, _ev, window, cx| this.mk_upload_logo(window, cx))),
    );
    if has_logo {
        logo_btns = logo_btns.child(hero_button("mk-brd-logo-x", "Quitar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_brand_logo_clear(&bid_logo, cx))));
    }
    let logo = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Logo"))
        .child(div().flex().items_center().gap(px(12.0)).child(brand_logo_tile(app, b, 64.0, p)).child(logo_btns));
    // Su icono: el que la identifica en la barra, los menús, el calendario y el feed.
    let brand_color = hexc(&mk::brand_color(Some(b)));
    let first: String = b.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    let mut icons = div().flex().flex_wrap().gap(px(6.0));
    for (k, ico, _) in crate::marks::MARK_ICONS {
        let on = b.icon == crate::marks::icon_mark(k);
        let bid = b.id.clone();
        icons = icons.child(
            div()
                .id(ElementId::Name(format!("mk-brd-ico-{k}").into()))
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .bg(if on { brand_color } else { p.surface_secondary })
                .cursor_pointer()
                .when(!on, |d| d.hover(|s| s.bg(p.surface_tertiary)))
                .child(icon(ico, 16.0, if on { crate::marks::ink_on(brand_color) } else { p.muted }))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_brand_icon(&bid, crate::marks::icon_mark(k), cx))),
        );
    }
    let (bid_up, bid_rm) = (b.id.clone(), b.id.clone());
    let icon_field = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Icono"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .child(crate::marks::mark_view(&b.icon, &first, brand_color, 40.0))
                .child(crate::marks::mark_view(&b.icon, &first, brand_color, 22.0))
                .child(hero_button_icon("mk-brd-ico-up", IconName::Picture, "Subir imagen", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, window, cx| this.mk_brand_icon_upload(&bid_up, window, cx))))
                .when(!b.icon.is_empty(), |d| d.child(hero_button("mk-brd-ico-rm", "Quitar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_brand_icon(&bid_rm, String::new(), cx))))),
        )
        .child(icons)
        .child(div().text_xs().text_color(p.muted).child("Sale junto a su nombre en el selector de marcas, el calendario, el tablero y el feed."));
    let colors = div().w_full().grid().grid_cols(if app.view_w >= 640.0 { 3 } else { 1 }).gap(px(12.0)).children(
        [("primary", "Principal", &b.colors.primary), ("secondary", "Secundario", &b.colors.secondary), ("accent", "Acento", &b.colors.accent)]
            .into_iter()
            .map(|(key, label, value)| color_field(app, key, label, value, p, cx)),
    );
    let identity = panel(
        "Identidad",
        None,
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(two(input("name", "Nombre", None), input("handle", "Usuario", None)))
            .child(input("industry", "A qué se dedica", None))
            .child(logo)
            .child(icon_field)
            .child(colors)
            .child(input("fonts", "Tipografía", None))
            .child(area("tone", "Tono de voz", None)),
        p,
    );
    let strategy = panel(
        "Estrategia",
        None,
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(area("audience", "Público (buyer persona)", None))
            .child(area("pillars", "Pilares de contenido", Some("Uno por línea. Cada publicación puede llevar el suyo.")))
            .child(two(input("cadence", "Publicaciones por semana", Some("El calendario te dice si vas al día.")), input("followers", "Seguidores", Some("Para la vista del feed."))))
            .child(input("cta", "Llamada a la acción", None))
            .child(input("link", "Enlace", Some("Sustituye a «link en la bio» al adaptar un copy a Facebook.")))
            .child(area("hashtags", "Hashtags de la marca", Some("Se ponen solos en cada publicación nueva.")))
            .child(area("hashtagSets", "Grupos de hashtags", Some("Uno por línea, «Nombre: #uno #dos». Se añaden con un toque al escribir una publicación.")))
            .child(area("guidelines", "Pautas de diseño", None)),
        p,
    );
    let lg = app.view_w >= 1024.0;
    // Las dos columnas miden lo mismo: la más corta se estira en vez de dejar un hueco vacío debajo.
    let cols = if lg {
        div()
            .w_full()
            .flex()
            .items_stretch()
            .gap(px(16.0))
            .child(div().flex_1().min_w(px(0.0)).flex().flex_col().debug_selector(|| "mk-brd-identity".into()).child(identity.flex_1()))
            .child(div().flex_1().min_w(px(0.0)).flex().flex_col().debug_selector(|| "mk-brd-strategy".into()).child(strategy.flex_1()))
    } else { div().w_full().flex().flex_col().gap(px(16.0)).child(identity).child(strategy) };

    // «Imágenes y capturas».
    let grid_cols = if app.view_w >= 1024.0 {
        5
    } else if app.view_w >= 640.0 {
        3
    } else {
        2
    };
    let mut asset_action = div().flex().flex_wrap().items_center().gap(px(8.0));
    if b.assets.iter().any(|a| !a.dark_url.is_empty()) {
        let idx = usize::from(app.mk.dark);
        asset_action = asset_action.child(sliding_tabs(
            &app.tabs_reg,
            "mk-brd-dark",
            idx,
            TabsVariant::Track,
            vec![
                tab_item("mk-brd-light", None, "Claro", idx == 0, TabsVariant::Track, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.mk.dark = false;
                        cx.notify();
                    }))
                    .into_any_element(),
                tab_item("mk-brd-darkt", None, "Oscuro", idx == 1, TabsVariant::Track, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.mk.dark = true;
                        cx.notify();
                    }))
                    .into_any_element(),
            ],
            p,
        ));
    }
    asset_action = asset_action.child(button_group(
        vec![
            group_segment_button_edge("mk-ast-url", Some(IconName::Link), Some("Por dirección".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Left, p)
                .on_click(cx.listener(|this, _ev, window, cx| this.mk_open_asset_form(window, cx)))
                .into_any_element(),
            button_group_separator(false, p).into_any_element(),
            group_segment_button_edge("mk-ast-up", Some(IconName::Picture), Some("Subir".into()), BtnVariant::Secondary, BtnSize::Sm, SegmentEdge::Right, p)
                .on_click(cx.listener(|this, _ev, window, cx| this.mk_upload_asset(window, cx)))
                .into_any_element(),
        ],
        BtnVariant::Secondary,
        p,
    ));
    let assets: AnyElement = if b.assets.is_empty() {
        div().text_sm().text_color(p.muted).child("Todavía no hay imágenes.").into_any_element()
    } else {
        let mut g = div().w_full().grid().grid_cols(grid_cols).gap(px(12.0));
        for a in &b.assets {
            let src = if app.mk.dark && !a.dark_url.is_empty() { a.dark_url.clone() } else { a.url.clone() };
            let full = absolute(&src);
            let open = full.clone();
            let copy = full.clone();
            let (bid, aid, title) = (b.id.clone(), a.id.clone(), a.title.clone());
            let hover = p.surface_tertiary;
            g = g.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(ElementId::Name(format!("mk-ast-{}", a.id).into()))
                            .w_full()
                            .aspect_ratio(1.0)
                            .rounded(px(16.0))
                            .bg(p.surface_secondary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .overflow_hidden()
                            .child(match app.local_copy_of(&src) {
                                // Entera dentro de su casilla, sin estirarse.
                                Some(local) => gpui::img(local).size_full().p(px(6.0)).rounded(px(12.0)).object_fit(gpui::ObjectFit::Contain).into_any_element(),
                                None => icon(IconName::Picture, 24.0, p.muted).into_any_element(),
                            })
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.open_stored_uri(&open, cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().min_w(px(0.0)).flex_1().truncate().text_xs().text_color(p.fg).child(a.title.clone()))
                            .child(icon_button(ElementId::Name(format!("mk-ast-c-{}", a.id).into()), IconName::Copy, BtnVariant::Ghost, BtnSize::Sm, p).tip("Copiar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&copy, "Dirección", cx))))
                            .child(icon_button(ElementId::Name(format!("mk-ast-x-{}", a.id).into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_ask_remove("asset", &bid, &aid, &title, cx)))),
                    ),
            );
        }
        g.into_any_element()
    };
    let assets_panel = panel("Imágenes y capturas", Some("Se eligen al crear una publicación.".into()), Some(asset_action.into_any_element()), assets, p);

    // «Logos en SVG»: se ven como imagen, así su código no se ejecuta nunca.
    let svgs: AnyElement = if b.svgs.is_empty() {
        div().text_sm().text_color(p.muted).child("Sin SVG todavía.").into_any_element()
    } else {
        let mut g = div().w_full().grid().grid_cols(grid_cols).gap(px(12.0));
        for s in &b.svgs {
            let image = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, s.code.clone().into_bytes()));
            let (code, title, bid, sid) = (s.code.clone(), s.title.clone(), b.id.clone(), s.id.clone());
            let (dl_code, dl_title) = (s.code.clone(), s.title.clone());
            g = g.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(div().w_full().aspect_ratio(1.0).rounded(px(16.0)).bg(p.surface_tertiary).p(px(16.0)).flex().items_center().justify_center().child(img(image).max_w_full().max_h_full()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().min_w(px(0.0)).flex_1().truncate().text_xs().text_color(p.fg).child(s.title.clone()))
                            .child(icon_button(ElementId::Name(format!("mk-svg-c-{}", s.id).into()), IconName::Copy, BtnVariant::Ghost, BtnSize::Sm, p).tip("Copiar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_copy(&code, "Código SVG", cx))))
                            .child(
                                icon_button(ElementId::Name(format!("mk-svg-d-{}", s.id).into()), IconName::ArrowDownToLine, BtnVariant::Ghost, BtnSize::Sm, p).tip("Descargar", p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.mk_download_svg(&dl_title, &dl_code, cx))),
                            )
                            .child(icon_button(ElementId::Name(format!("mk-svg-x-{}", s.id).into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.mk_ask_remove("svg", &bid, &sid, &title, cx)))),
                    ),
            );
        }
        g.into_any_element()
    };
    let svg_btn = hero_button_icon("mk-svg-add", IconName::Code, "Añadir SVG", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, window, cx| this.mk_open_svg_form(window, cx)));
    let svg_panel = panel("Logos en SVG", Some("Pega el código una vez y cópialo o descárgalo cuando haga falta.".into()), Some(svg_btn.into_any_element()), svgs, p);

    let (bid_del, name_del) = (b.id.clone(), b.name.clone());
    let delete = div().flex().justify_end().child(hero_button_icon("mk-brd-del", IconName::TrashBin, "Eliminar marca", BtnVariant::DangerSoft, p).on_click(cx.listener(move |this, _ev, _w, cx| {
        this.request_delete(
            ConfirmDelete {
                table: "crm_brands",
                ids: vec![bid_del.clone()],
                heading: format!("¿Eliminar la marca {name_del}?"),
                message: if posts > 0 { format!("Sus {posts} publicaciones se quedan sin marca.") } else { "No se puede deshacer.".into() },
                close_editor: true,
            },
            cx,
        )
    })));
    div().w_full().flex().flex_col().gap(px(24.0)).child(head).child(figures).child(portal_row).child(cols).child(assets_panel).child(svg_panel).child(delete).into_any_element()
}

/// El logo de una marca a `side` px: la imagen guardada (en este equipo o como `data:`), entera y
/// con sus esquinas; sin ella, su icono o su inicial.
pub(crate) fn brand_logo_tile(app: &SchwarckApp, b: &schwarck_core::models::Brand, side: f32, p: Palette) -> AnyElement {
    let radius = (side * 0.28).round();
    let local = (!b.logo.is_empty()).then(|| app.local_copy_of(&b.logo)).flatten();
    if let Some(path) = local {
        return div().size(px(side)).flex_none().rounded(px(radius)).overflow_hidden().bg(gpui::white()).border_1().border_color(p.border).flex().items_center().justify_center().child(gpui::img(path).size(px(side - 8.0)).object_fit(gpui::ObjectFit::Contain)).into_any_element();
    }
    if b.logo.starts_with("data:image/")
        && let Some(image) = crate::marks::data_image(&b.logo)
    {
        return div().size(px(side)).flex_none().rounded(px(radius)).overflow_hidden().bg(gpui::white()).border_1().border_color(p.border).flex().items_center().justify_center().child(img(image).size(px(side - 8.0)).object_fit(gpui::ObjectFit::Contain)).into_any_element();
    }
    brand_mark(Some(b), side, radius).into_any_element()
}

/// `ColorField`: la muestra, el código en hexadecimal y «Copiar».
fn color_field(app: &SchwarckApp, key: &'static str, label: &str, value: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let st = app.mk.b_input(key);
    let typed = st.read(cx).value().to_string();
    let ok = |t: &str| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit());
    let shown = if ok(&typed) { typed.clone() } else { value.to_string() };
    let copy = typed.clone();
    let what = label.to_string();
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.to_string()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .p(px(6.0))
                .child(div().size(px(36.0)).flex_none().rounded(px(12.0)).border_1().border_color(p.border).bg(hexc(&shown)))
                .child(div().flex_1().min_w(px(0.0)).child(Input::new(st).appearance(false).font_family("Consolas").text_sm().w_full()))
                .child(icon_button(ElementId::Name(format!("mk-col-c-{key}").into()), IconName::Copy, BtnVariant::Ghost, BtnSize::Sm, p).tip("Copiar", p).on_click(cx.listener(move |this, _ev, _w, cx| {
                    let _ = &what;
                    this.mk_copy(&copy, "Color", cx)
                }))),
        )
}

/// Una ruta del sitio con su dirección completa.
fn absolute(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") { url.to_string() } else { format!("{}{}", schwarck_core::pages::WEB_ORIGIN, url) }
}

/* ── Lo que hacen las fichas ───────────────────────────────────────────── */

impl SchwarckApp {
    /// Vuelve a la vista de la que se vino.
    pub fn mk_close_page(&mut self, cx: &mut Context<Self>) {
        let view = self.mk.view;
        self.mk_go_view(view, cx);
    }

    /// Los selectores y la fecha de la pieza.
    pub fn mk_post_pick(&mut self, key: &str, v: String, cx: &mut Context<Self>) {
        let Some(mut x) = self.mk.post.as_ref().and_then(|id| self.snapshot.posts.iter().find(|x| &x.id == id)).cloned() else { return };
        let none = |v: String| if v == "_none" { String::new() } else { v };
        match key {
            "mk-brand" => x.brand_id = v,
            "mk-campaign" => x.campaign_id = none(v),
            "mk-date" => x.date = v,
            "mk-format" => x.format = v,
            "mk-role" => x.role = v,
            "mk-category" => x.category = v,
            "mk-pillar" => x.pillar = none(v),
            _ => return,
        }
        if let Err(e) = self.db.save_post(x) {
            self.push_toast(format!("No se pudo guardar la pieza: {e}"), Tone::Danger, cx);
        }
        self.refresh_data();
        cx.notify();
    }

    /// Un resultado más o menos (nunca por debajo de cero).
    pub fn mk_metric(&mut self, key: &str, step: f64, cx: &mut Context<Self>) {
        let Some(mut x) = self.mk.post.as_ref().and_then(|id| self.snapshot.posts.iter().find(|x| &x.id == id)).cloned() else { return };
        let v = (x.metric(key) + step).max(0.0).round();
        x.metrics.insert(key.to_string(), serde_json::json!(v as i64));
        // Solo cambia esta pieza: se pone al día en lo cargado sin releer toda la base.
        match self.db.save_post(x) {
            Ok(saved) => {
                if let Some(slot) = self.snapshot.posts.iter_mut().find(|p| p.id == saved.id) {
                    *slot = saved;
                }
            }
            Err(e) => self.push_toast(format!("No se pudo guardar el resultado: {e}"), Tone::Danger, cx),
        }
        cx.notify();
    }

    /// Suma un grupo de hashtags de la marca a los de la pieza, sin repetir ninguno.
    pub fn mk_add_hashtags(&mut self, tags: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.mk.hashtags.read(cx).value().to_string();
        let text = mk_merge_hashtags(&current, tags);
        if text == current {
            self.push_toast("Esos hashtags ya están en la pieza", Tone::Default, cx);
            return;
        }
        let st = self.mk.hashtags.clone();
        st.update(cx, |s, cx| s.set_value(text.clone(), window, cx));
        self.mk_post_field("hashtags", text, cx);
    }

    /// «Plantilla»: reescribe el copy de Instagram con el esqueleto.
    pub fn mk_apply_template(&mut self, kind: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.mk.menu = None;
        let Some(x) = self.mk.post.as_ref().and_then(|id| self.snapshot.posts.iter().find(|x| &x.id == id)).cloned() else { return };
        let b = self.snapshot.brands.iter().find(|b| b.id == x.brand_id).cloned();
        let text = mk::template(kind, &x, b.as_ref());
        let st = self.mk.copy_ig.clone();
        st.update(cx, |s, cx| s.set_value(text.clone(), window, cx));
        self.mk_post_field("copyIg", text, cx);
    }

    /// «Desde Instagram»: el de Facebook a partir del de Instagram.
    pub fn mk_from_instagram(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(x) = self.mk.post.as_ref().and_then(|id| self.snapshot.posts.iter().find(|x| &x.id == id)).cloned() else { return };
        let b = self.snapshot.brands.iter().find(|b| b.id == x.brand_id).cloned();
        let text = mk::to_facebook(&mk::ig_text(&x), b.as_ref());
        let st = self.mk.copy_fb_in.clone();
        st.update(cx, |s, cx| s.set_value(text.clone(), window, cx));
        self.mk_post_field("copyFb", text, cx);
    }

    /// El botón de estado de la campaña la pasa a la siguiente.
    pub fn mk_cycle_campaign(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(mut c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        let i = mk::CAMPAIGN_STATUS.iter().position(|(k, _)| *k == c.status).map(|i| i as isize).unwrap_or(-1);
        c.status = mk::CAMPAIGN_STATUS[((i + 1) as usize) % mk::CAMPAIGN_STATUS.len()].0.into();
        let _ = self.db.save_campaign(c);
        self.refresh_data();
        cx.notify();
    }

    /// Elegir el estado de la campaña en su menú.
    pub fn mk_set_campaign_status(&mut self, id: &str, status: &str, cx: &mut Context<Self>) {
        let Some(mut c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        if c.status == status {
            return;
        }
        c.status = status.into();
        let _ = self.db.save_campaign(c);
        self.refresh_data();
        cx.notify();
    }

    /// «Nuevo lead» de la campaña: se crea con la campaña y su marca, y se abre.
    pub fn mk_campaign_lead(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        let today = today_iso();
        let l = Lead {
            source: "instagram".into(),
            brand_id: c.brand_id.clone(),
            campaign_id: c.id.clone(),
            currency: BASE_CURRENCY.into(),
            stage: "new".into(),
            next_at: Some(today.clone()),
            next_note: "Primer contacto".into(),
            created_on: today,
            stage_at: now_iso(),
            ..Default::default()
        };
        if let Ok(saved) = self.db.save_lead(l) {
            self.refresh_data();
            self.go_section(crate::Section::Leads, cx);
            self.open_lead(&saved.id, window, cx);
        }
    }

    /// «Nueva publicación» de la campaña: de su marca, en ella y desde su inicio (si es futuro).
    pub fn mk_campaign_post(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        let today = today_iso();
        let date = if !c.start.is_empty() && c.start > today { c.start.clone() } else { today };
        let brand = if c.brand_id.is_empty() { mk::sorted_brands(&self.snapshot.brands).first().map(|b| b.id.clone()).unwrap_or_default() } else { c.brand_id.clone() };
        self.mk_new_post(Some(&date), None, Some(&brand), Some(&c.id), cx);
    }

    /// «Subir logo» de una marca: a Supabase Storage y la marca guarda `storage://negocio/logos/…`.
    pub fn mk_upload_logo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.mk.brand_page.clone() else { return };
        self.pick_and_stage(crate::files::UploadSpec::new("logo").images().owner("crm_brands", id.clone()), window, cx, move |this, file, _w, cx| {
            if let Some(mut b) = this.snapshot.brands.iter().find(|b| b.id == id).cloned() {
                b.logo = file.uri();
                // Sin icono propio, el logo hace de icono (recortado a 96 px) en toda la app.
                if b.icon.is_empty()
                    && let Some(mark) = this.local_copy_of(&b.logo).and_then(|path| std::fs::read(path).ok()).and_then(|bytes| crate::marks::favicon_from_bytes(&bytes).ok())
                {
                    b.icon = mark;
                }
                let _ = this.db.save_brand(b);
                this.refresh_data();
            }
            cx.notify();
        });
    }

    /// «Subir» en Imágenes y capturas: a Supabase Storage y una imagen nueva de la marca.
    pub fn mk_upload_asset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.mk.brand_page.clone() else { return };
        self.pick_and_stage(crate::files::UploadSpec::new("brand_asset").images().owner("crm_brands", id.clone()), window, cx, move |this, file, _w, cx| {
            if let Some(mut b) = this.snapshot.brands.iter().find(|b| b.id == id).cloned() {
                let title = file.name.rsplit_once('.').map(|(t, _)| t.to_string()).unwrap_or_else(|| file.name.clone());
                b.assets.push(schwarck_core::models::BrandAsset { id: schwarck_core::models::gen_crm_id("ast"), title, url: file.uri(), ..Default::default() });
                let _ = this.db.save_brand(b);
                this.refresh_data();
            }
            cx.notify();
        });
    }

    /// El icono de una marca (de la lista, una imagen o ninguno).
    pub fn mk_brand_icon(&mut self, id: &str, mark: String, cx: &mut Context<Self>) {
        if let Some(mut b) = self.snapshot.brands.iter().find(|b| b.id == id).cloned() {
            b.icon = mark;
            let _ = self.db.save_brand(b);
            self.refresh_data();
        }
        cx.notify();
    }

    /// «Subir imagen» del icono: se recorta al cuadrado del centro y se guarda a 96 px.
    pub fn mk_brand_icon_upload(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.to_string();
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = cx.background_executor().spawn(async move { crate::marks::read_favicon(&path) }).await;
            let _ = weak.update_in(cx, move |this, _w, cx| match read {
                Ok(mark) => this.mk_brand_icon(&id, mark, cx),
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            });
        })
        .detach();
    }

    /// «Copiar ficha»: la marca en texto, para Claude o para quien diseña.
    pub fn mk_copy_brand_brief(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(b) = self.snapshot.brands.iter().find(|b| b.id == id) {
            let text = mk::brand_brief(b);
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            self.push_toast("Ficha de la marca copiada", Tone::Success, cx);
        }
    }

    pub fn mk_brand_logo_clear(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(mut b) = self.snapshot.brands.iter().find(|b| b.id == id).cloned() {
            b.logo.clear();
            let _ = self.db.save_brand(b);
            self.refresh_data();
        }
        cx.notify();
    }

    /// «¿Quitar «t» de marca?» / «¿Quitar «t»?».
    pub fn mk_ask_remove(&mut self, kind: &str, brand: &str, item: &str, title: &str, cx: &mut Context<Self>) {
        let name = self.snapshot.brands.iter().find(|b| b.id == brand).map(|b| b.name.clone()).unwrap_or_default();
        self.request_delete(
            ConfirmDelete {
                table: if kind == "asset" { "__brand_asset__" } else { "__brand_svg__" },
                ids: vec![brand.to_string(), item.to_string()],
                heading: if kind == "asset" { format!("¿Quitar «{title}» de {name}?") } else { format!("¿Quitar «{title}»?") },
                message: String::new(),
                close_editor: false,
            },
            cx,
        );
    }

    /// Quita una imagen o un SVG de la marca.
    pub fn mk_remove_resource(&mut self, svg: bool, brand: &str, item: &str, cx: &mut Context<Self>) {
        if let Some(mut b) = self.snapshot.brands.iter().find(|b| b.id == brand).cloned() {
            if svg {
                b.svgs.retain(|s| s.id != item);
            } else {
                b.assets.retain(|a| a.id != item);
            }
            let _ = self.db.save_brand(b);
            self.refresh_data();
        }
        cx.notify();
    }

    /// Descarga el SVG a Descargas.
    pub fn mk_download_svg(&mut self, title: &str, code: &str, cx: &mut Context<Self>) {
        let dir = schwarck_core::downloads_dir();
        let stem = mk::svg_file_name(title);
        let mut path = dir.join(format!("{stem}.svg"));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{stem} ({n}).svg"));
            n += 1;
        }
        match std::fs::write(&path, code) {
            Ok(()) => self.push_toast(format!("Guardado en Descargas: {}", path.file_name().and_then(|f| f.to_str()).unwrap_or("")), Tone::Success, cx),
            Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
        }
    }

    pub fn mk_open_asset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefill_form(crate::ModalKind::AddBrandAsset, std::collections::BTreeMap::new(), window, cx);
    }

    pub fn mk_open_svg_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefill_form(crate::ModalKind::AddBrandSvg, std::collections::BTreeMap::new(), window, cx);
    }

    /// `AssetForm`: un nombre y una ruta del sitio o una dirección https.
    pub fn submit_brand_asset(&mut self, v: &std::collections::BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let url = mk::clean_asset_url(&text("url"));
        let title = text("title");
        if title.is_empty() || url.is_empty() {
            self.push_toast("Pon un nombre y una dirección que empiece por / o por https://", Tone::Danger, cx);
            return;
        }
        if let Some(mut b) = self.mk.brand_page.as_ref().and_then(|id| self.snapshot.brands.iter().find(|b| &b.id == id)).cloned() {
            b.assets.push(schwarck_core::models::BrandAsset {
                id: schwarck_core::models::gen_crm_id("ast"),
                title,
                url,
                dark_url: mk::clean_asset_url(&text("darkUrl")),
                ..Default::default()
            });
            let _ = self.db.save_brand(b);
        }
        self.close_modal(cx);
        self.refresh_data();
        cx.notify();
    }

    /// `SvgForm`: el código de `<svg` a `</svg>`.
    pub fn submit_brand_svg(&mut self, v: &std::collections::BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let title = v.get("title").map(|s| s.trim().to_string()).unwrap_or_default();
        let code = v.get("code").map(|s| s.trim().to_string()).unwrap_or_default();
        if title.is_empty() || !mk::valid_svg(&code) {
            self.push_toast("El código tiene que empezar por <svg y terminar en </svg>.", Tone::Danger, cx);
            return;
        }
        if let Some(mut b) = self.mk.brand_page.as_ref().and_then(|id| self.snapshot.brands.iter().find(|b| &b.id == id)).cloned() {
            b.svgs.push(schwarck_core::models::BrandSvg { id: schwarck_core::models::gen_crm_id("svg"), title, code, ..Default::default() });
            let _ = self.db.save_brand(b);
        }
        self.close_modal(cx);
        self.refresh_data();
        cx.notify();
    }

    /// `CampaignForm`: guarda la campaña (y, nueva, abre su ficha).
    pub fn submit_campaign(&mut self, v: &std::collections::BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let num = |k: &str| forms::parse_amount_es(v.get(k).map(String::as_str).unwrap_or("")).unwrap_or(0.0);
        let Some(mut c) = self.editing_campaign.take() else { return };
        let is_new = !self.snapshot.campaigns.iter().any(|x| x.id == c.id);
        c.name = text("name").chars().take(120).collect();
        c.brand_id = text("brand");
        c.status = Some(text("status")).filter(|s| !s.is_empty()).unwrap_or_else(|| "planned".into());
        c.color = Some(text("color")).filter(|s| !s.is_empty()).unwrap_or_else(|| mk::CAMPAIGN_COLORS[0].into());
        c.icon = v.get("icon").cloned().unwrap_or_default();
        c.start = text("start");
        c.end = text("end");
        c.goal = text("goal").chars().take(1000).collect();
        c.budget = num("budget");
        c.spent = num("spent");
        c.currency = Some(text("currency")).filter(|s| !s.is_empty()).unwrap_or_else(|| BASE_CURRENCY.into());
        c.leads_target = num("target");
        c.plan.per_week = num("per_week").clamp(0.0, 50.0);
        c.plan.message = text("message").chars().take(500).collect();
        c.notes = text("notes").chars().take(4000).collect();
        let id = c.id.clone();
        let _ = self.db.save_campaign(c);
        self.close_modal(cx);
        self.refresh_data();
        if is_new {
            self.mk_open_campaign(&id, cx);
        }
        cx.notify();
    }

    /// Cambia el plan de una campaña y lo guarda (viaja con ella a Supabase).
    pub fn mk_plan(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut schwarck_core::models::CampaignPlan)) {
        let Some(mut c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        f(&mut c.plan);
        let _ = self.db.save_campaign(c);
        self.refresh_data();
        cx.notify();
    }

    /// «Crear las que faltan»: las ideas que pide el reparto y todavía no existen.
    pub fn mk_plan_fill(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(c) = self.snapshot.campaigns.iter().find(|c| c.id == id).cloned() else { return };
        let made = mk::missing_posts(&c, &self.snapshot.brands, &self.snapshot.posts, &today_iso());
        let n = made.len();
        for x in made {
            let _ = self.db.save_post(x);
        }
        self.refresh_data();
        self.push_toast(if n == 1 { "1 idea creada en la campaña".to_string() } else { format!("{n} ideas creadas en la campaña") }, Tone::Success, cx);
        cx.notify();
    }

    /// La papelera del formulario de campaña.
    pub fn mk_ask_delete_campaign(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.editing_campaign.clone() else { return };
        self.request_delete(
            ConfirmDelete { table: "crm_campaigns", ids: vec![c.id.clone()], heading: format!("¿Eliminar «{}»?", c.name), message: "Sus publicaciones y leads se quedan, sin campaña.".into(), close_editor: true },
            cx,
        );
    }

    /// `unlinkCampaign` y borrar: sus publicaciones y leads se quedan, sin campaña.
    pub fn mk_delete_campaign_now(&mut self, id: &str, cx: &mut Context<Self>) {
        for mut x in self.snapshot.posts.iter().filter(|x| x.campaign_id == id).cloned().collect::<Vec<_>>() {
            x.campaign_id.clear();
            let _ = self.db.save_post(x);
        }
        for mut l in self.snapshot.leads.iter().filter(|l| l.campaign_id == id).cloned().collect::<Vec<_>>() {
            l.campaign_id.clear();
            let _ = self.db.save_lead(l);
        }
        let _ = self.db.delete_campaign(id);
        self.editing_campaign = None;
        self.close_modal(cx);
        self.refresh_data();
        self.push_toast("Campaña eliminada", Tone::Default, cx);
        self.mk_go_view("campanas", cx);
    }

    /// Lo que pasa al confirmar en Marketing (pieza, marca, recursos, campaña).
    pub fn mk_confirm(&mut self, req: &ConfirmDelete, cx: &mut Context<Self>) -> bool {
        match req.table {
            "crm_posts" => {
                for id in &req.ids {
                    let _ = self.db.delete_post(id);
                }
                self.refresh_data();
                self.mk_close_page(cx);
            }
            "crm_brands" => {
                for id in &req.ids {
                    let _ = self.db.delete_brand(id);
                }
                self.refresh_data();
                self.push_toast("Marca eliminada", Tone::Default, cx);
                self.mk_go_view("marcas", cx);
            }
            "crm_campaigns" => {
                if let Some(id) = req.ids.first() {
                    self.mk_delete_campaign_now(id, cx);
                }
            }
            "__brand_asset__" | "__brand_svg__" => {
                if let [brand, item] = req.ids.as_slice() {
                    self.mk_remove_resource(req.table == "__brand_svg__", brand, item, cx);
                }
            }
            _ => return false,
        }
        true
    }
}

/// Junta los hashtags que ya hay con los de un grupo, en orden y sin repetir (sin distinguir mayúsculas).
pub(crate) fn mk_merge_hashtags(current: &str, add: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for t in current.split_whitespace().chain(add.split_whitespace()) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod hashtag_tests {
    use super::mk_merge_hashtags;

    #[test]
    fn merging_hashtags_keeps_order_and_skips_repeats() {
        assert_eq!(mk_merge_hashtags("#ahorro #Caracas", "#caracas #venezuela"), "#ahorro #Caracas #venezuela");
        assert_eq!(mk_merge_hashtags("", "#uno  #dos"), "#uno #dos");
    }
}
