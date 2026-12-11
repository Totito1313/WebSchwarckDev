//! Negocio › Espacios: la lista de espacios en árbol (con sus subdivisiones y los archivados) y lo
//! que se hace con cada uno: verlo, editarlo, añadirle una subdivisión, archivarlo o recuperarlo y
//! quitarlo (si tiene cosas, primero se pasan a otro espacio). El formulario es un `FormModal`
//! (`ModalKind::NewSpace` / `EditSpace` / `MoveSpace` en `forms.rs`).

use crate::{ConfirmDelete, ModalKind, SchwarckApp, Section, forms};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::spaces::{self, BillingProfile, Space, SpaceFilter, Spaced};
use schwarck_ui::*;
use std::collections::BTreeMap;

/// Lo de un espacio (sin contar sus subdivisiones): proyectos, tareas abiertas y horas de este mes.
fn counts(app: &SchwarckApp, id: &str) -> (usize, usize, f64) {
    let sn = &app.snapshot_all;
    let projects = sn.projects.iter().filter(|p| p.space_id() == id).count();
    let open = sn.tasks.iter().filter(|t| t.status != "done" && spaces::task_space(t, &sn.projects) == id).count();
    let month = &schwarck_core::models::today_iso()[..7];
    let minutes: f64 = sn.time_entries.iter().filter(|e| e.date.starts_with(month) && spaces::entry_space(e, &sn.tasks, &sn.projects) == id).map(|e| e.minutes).sum();
    (projects, open, minutes / 60.0)
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let new_btn = hero_button_icon("sp-new", IconName::Plus, "Nuevo espacio", BtnVariant::Primary, p)
        .on_click(cx.listener(|this, _ev, w, cx| this.space_open_new(None, w, cx)))
        .into_any_element();
    let header = page_header(
        "Negocio",
        "Espacios",
        "Dónde se trabaja: cada cliente o frente en su espacio, con subdivisiones si hace falta. Elegir uno arriba (Alt+1…9) muestra solo lo suyo y lo de sus subdivisiones.",
        Some(new_btn),
        p,
    );
    let col = div().w_full().flex().flex_col().gap(px(20.0)).child(header);
    let rows = spaces::tree(&app.spaces, true);
    if rows.is_empty() {
        let first = hero_button_icon("sp-first", IconName::Plus, "Crear el primero", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, w, cx| this.space_open_new(None, w, cx)))
            .into_any_element();
        return col
            .child(empty_state(IconName::Folder, "Todavía no hay espacios", "Crea uno por cliente o frente de trabajo.", Some(first), p))
            .into_any_element();
    }

    // Las cifras de arriba.
    let active: Vec<&Space> = app.spaces.iter().filter(|s| !s.archived).collect();
    let archived = app.spaces.len() - active.len();
    let groups: std::collections::BTreeSet<&str> = active.iter().map(|s| s.group.as_str()).filter(|g| !g.is_empty()).collect();
    let billing = active.iter().filter(|s| s.invoicing).count();
    let stat = |label: &str, value: String, ico: IconName| {
        div()
            .flex_1()
            .min_w(px(160.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(20.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .p(px(14.0))
            .child(div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(p.surface_secondary).child(icon(ico, 16.0, p.muted)))
            .child(div().flex().flex_col().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string())))
    };
    let stats = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .child(stat("Espacios activos", active.len().to_string(), IconName::Folder))
        .child(stat("Facturan desde la app", billing.to_string(), IconName::Receipt))
        .child(stat("Grupos", groups.len().to_string(), IconName::Persons))
        .child(stat("Archivados", archived.to_string(), IconName::Archive));

    // Los espacios por grupo: cada grupo en su tarjeta, con sus espacios y sus subdivisiones.
    let mut sections: Vec<(String, Vec<(&Space, usize)>)> = Vec::new();
    let mut archived_rows: Vec<(&Space, usize)> = Vec::new();
    let mut current_group = String::new();
    for (s, depth) in rows {
        if s.archived {
            archived_rows.push((s, 0));
            continue;
        }
        if depth == 0 {
            current_group = s.group.clone();
        }
        match sections.iter_mut().find(|(g, _)| *g == current_group) {
            Some((_, v)) => v.push((s, depth)),
            None => sections.push((current_group.clone(), vec![(s, depth)])),
        }
    }
    // Los que no tienen grupo, al final.
    sections.sort_by_key(|(g, _)| g.is_empty());
    let mut page = col.child(stats);
    for (group, list) in sections {
        let title = if group.is_empty() { "Sin grupo".to_string() } else { group.clone() };
        let n = list.iter().filter(|(_, d)| *d == 0).count();
        let mut card = surface_card(p).w_full().flex().flex_col().p(px(8.0));
        for (i, (s, depth)) in list.into_iter().enumerate() {
            if i > 0 && depth == 0 {
                card = card.child(div().px(px(12.0)).child(separator_h(p)));
            }
            card = card.child(space_row(app, s, depth, p, cx));
        }
        page = page.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(4.0))
                        .child(icon(if group.is_empty() { IconName::Folder } else { IconName::Persons }, 14.0, p.muted))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title))
                        .child(div().text_xs().text_color(p.muted).child(plural(n, "espacio", "espacios"))),
                )
                .child(card),
        );
    }
    if !archived_rows.is_empty() {
        let mut card = surface_card(p).w_full().flex().flex_col().p(px(8.0));
        for (i, (s, depth)) in archived_rows.into_iter().enumerate() {
            if i > 0 {
                card = card.child(div().px(px(12.0)).child(separator_h(p)));
            }
            card = card.child(space_row(app, s, depth, p, cx));
        }
        page = page.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().flex().items_center().gap(px(8.0)).px(px(4.0)).child(icon(IconName::Archive, 14.0, p.muted)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Archivados")).child(div().text_xs().text_color(p.muted).child("No salen en la barra ni en los menús")))
                .child(card),
        );
    }
    page.into_any_element()
}

fn space_row(app: &SchwarckApp, s: &Space, depth: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let id = s.id.clone();
    let (projects, open, hours) = counts(app, &s.id);
    let viewing = app.space_filter == SpaceFilter::One(s.id.clone());
    let mut tags = div().flex().flex_wrap().items_center().gap(px(6.0));
    if viewing {
        tags = tags.child(soft_chip("Viendo ahora", Tone::Accent, p));
    }
    if !s.invoicing {
        tags = tags.child(soft_chip("Solo tareas y horas", Tone::Warning, p));
    }
    if s.internal {
        tags = tags.child(soft_chip("Interno", Tone::Accent, p));
    }
    if let Some(c) = app.snapshot_all.customers.iter().find(|c| !s.customer_id.is_empty() && c.id == s.customer_id) {
        tags = tags.child(soft_chip(format!("Factura a {}", c.name), Tone::Default, p));
    }
    if !s.currency.is_empty() && s.currency != schwarck_core::models::BASE_CURRENCY {
        tags = tags.child(soft_chip(format!("En {}", s.currency), Tone::Default, p));
    }

    let (i1, i2, i3, i4, i5) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let archived = s.archived;
    let mut actions = div().flex().items_center().gap(px(4.0)).flex_none();
    if !archived {
        actions = actions.child(
            hero_button(ElementId::Name(format!("sp-view-{id}").into()), if viewing { "Viendo" } else { "Ver" }, BtnVariant::Ghost, p).on_click(cx.listener(
                move |this, _ev, _w, cx| {
                    this.set_space_filter(SpaceFilter::One(i1.clone()), cx);
                    this.go_section(Section::Proyectos, cx);
                },
            )),
        );
        actions = actions.child(
            icon_button(ElementId::Name(format!("sp-sub-{id}").into()), IconName::Plus, BtnVariant::Ghost, BtnSize::Sm, p).tip("Añadir subespacio", p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.space_open_new(Some(i2.clone()), w, cx))),
        );
    }
    actions = actions
        .child(
            icon_button(ElementId::Name(format!("sp-edit-{id}").into()), IconName::Pencil, BtnVariant::Ghost, BtnSize::Sm, p).tip("Editar espacio", p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.space_open_edit(&i3, w, cx))),
        )
        .child(
            icon_button(ElementId::Name(format!("sp-arch-{id}").into()), IconName::Archive, BtnVariant::Ghost, BtnSize::Sm, p).tip(if archived { "Sacar del archivo" } else { "Archivar espacio" }, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.space_set_archived(&i4, !archived, cx))),
        )
        .child(
            icon_button(ElementId::Name(format!("sp-del-{id}").into()), IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Sm, p).tip("Eliminar espacio", p)
                .on_click(cx.listener(move |this, _ev, w, cx| this.space_ask_remove(&i5, w, cx))),
        );

    // Las cifras, en pequeño y a la derecha del nombre.
    let figure = |value: String, label: &str| div().flex().flex_col().items_end().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string()));
    let hours_text = if hours <= 0.0 { "0 h".to_string() } else if hours < 10.0 { format!("{:.1} h", hours).replace('.', ",") } else { format!("{:.0} h", hours) };
    let figures = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(20.0))
        .child(figure(projects.to_string(), if projects == 1 { "proyecto" } else { "proyectos" }))
        .child(figure(open.to_string(), if open == 1 { "tarea abierta" } else { "tareas abiertas" }))
        .child(figure(hours_text, "este mes"));

    let side = if depth == 0 { 40.0 } else { 28.0 };
    div()
        .id(ElementId::Name(format!("sp-row-{id}").into()))
        .w_full()
        .flex()
        .items_center()
        .gap(px(14.0))
        .py(px(if depth == 0 { 12.0 } else { 8.0 }))
        .pr(px(8.0))
        .pl(px(12.0 + depth as f32 * 28.0))
        .rounded(px(16.0))
        .when(archived, |d| d.opacity(0.6))
        .when(viewing, |d| d.bg(p.surface_secondary))
        .when(!viewing, |d| d.hover(move |st| st.bg(p.surface_hover)))
        .when(depth > 0, |d| d.child(div().w(px(10.0)).h(px(1.0)).flex_none().bg(p.border)))
        .child(crate::marks::space_mark(s, side))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_none().text_xs().font_family("monospace").font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(s.key.clone()))
                        // Un nombre largo se corta con «…»; la clave se queda entera.
                        .child(div().min_w_0().font_weight(FontWeight::MEDIUM).text_color(p.fg).truncate().child(s.name.clone())),
                )
                .child(tags),
        )
        .child(figures)
        .child(actions)
        .into_any_element()
}

/// Los datos fiscales que usa el espacio con su cliente (los atados a él, o los elegidos).
fn profile_of<'a>(app: &'a SchwarckApp, s: &Space) -> Option<&'a BillingProfile> {
    let c = app.snapshot_all.customers.iter().find(|c| !s.customer_id.is_empty() && c.id == s.customer_id)?;
    spaces::billing_profile_for(s, c)
}

impl SchwarckApp {
    /// Las opciones de «Dentro de» (con «Ninguno») o de «Pasar lo suyo a»: los espacios en árbol,
    /// sin el que se edita ni sus subdivisiones.
    pub(crate) fn space_options(&self, with_none: bool) -> Vec<(String, String)> {
        let me = self.form_values.get("__self").cloned().unwrap_or_default();
        let skip = if me.is_empty() { Vec::new() } else { spaces::with_descendants(&self.spaces, &me) };
        let mut out = Vec::new();
        if with_none {
            out.push((String::new(), "Ninguno (primer nivel)".to_string()));
        }
        for (s, depth) in spaces::tree(&self.spaces, false) {
            if skip.contains(&s.id) {
                continue;
            }
            out.push((s.id.clone(), format!("{}{}", "   ".repeat(depth), s.label())));
        }
        out
    }

    /// «Nuevo espacio», o una subdivisión de `parent` (hereda lo suyo).
    pub fn space_open_new(&mut self, parent: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let base = match parent.as_deref().and_then(|id| self.spaces.iter().find(|s| s.id == id)) {
            Some(par) => Space::child_of(par),
            None => Space { color: "blue".into(), ..Default::default() },
        };
        let values = self.space_values(&base, String::new());
        self.prefill_form(ModalKind::NewSpace, values, window, cx);
    }

    pub fn space_open_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.spaces.iter().find(|s| s.id == id).cloned() else { return };
        let values = self.space_values(&s, s.id.clone());
        self.prefill_form(ModalKind::EditSpace, values, window, cx);
    }

    fn space_values(&self, s: &Space, me: String) -> BTreeMap<&'static str, String> {
        let on = |b: bool| if b { "1".to_string() } else { String::new() };
        let bp = profile_of(self, s).cloned().unwrap_or_default();
        let money = |v: f64| if v > 0.0 { forms::amount_text_es(v) } else { String::new() };
        BTreeMap::from([
            ("__self", me),
            ("name", s.name.clone()),
            ("key", s.key.clone()),
            ("parent", s.parent_id.clone()),
            ("group", s.group.clone()),
            ("color", spaces::color_hex(&s.color).to_string()),
            ("icon", s.icon.clone()),
            ("invoicing", on(s.invoicing)),
            ("internal", on(s.internal)),
            ("currency", if s.currency.is_empty() { schwarck_core::models::BASE_CURRENCY.to_string() } else { s.currency.clone() }),
            ("rate", s.rate.map(money).unwrap_or_default()),
            ("budget", money(s.monthly_budget)),
            ("customer", s.customer_id.clone()),
            ("legal_name", bp.legal_name),
            ("tax_id", bp.tax_id),
            ("fiscal_address", bp.address),
            ("billing_email", bp.email),
            ("archived", on(s.archived)),
        ])
    }

    /// «Crear espacio», «Guardar» o «Pasar y quitar».
    pub(crate) fn space_submit(&mut self, kind: ModalKind, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).cloned().or_else(|| self.form_values.get(k).cloned()).unwrap_or_default().trim().to_string();
        let me = self.form_values.get("__self").cloned().unwrap_or_default();
        if kind == ModalKind::MoveSpace {
            let target = text("target");
            let name = self.spaces.iter().find(|s| s.id == me).map(|s| s.key.clone()).unwrap_or_default();
            let to = self.spaces.iter().find(|s| s.id == target).map(|s| s.key.clone()).unwrap_or_default();
            let res = self.db.move_space_contents(&me, &target).and_then(|_| self.db.delete_space(&me));
            match res {
                Ok(()) => {
                    self.close_modal(cx);
                    self.reload(format!("{name} quitado; lo suyo está ahora en {to}"), Tone::Success, cx);
                }
                Err(e) => {
                    self.form_error = Some(e.into());
                    cx.notify();
                }
            }
            return;
        }
        let editing = kind == ModalKind::EditSpace;
        let mut s = if editing {
            match self.spaces.iter().find(|s| s.id == me).cloned() {
                Some(s) => s,
                None => {
                    self.close_modal(cx);
                    return;
                }
            }
        } else {
            Space::default()
        };
        let amount = |k: &str| forms::parse_amount_es(&text(k)).filter(|n| *n > 0.0);
        s.name = text("name");
        s.key = text("key").to_ascii_uppercase();
        s.parent_id = text("parent");
        s.group = text("group");
        s.color = spaces::color_name(&text("color")).to_string();
        s.icon = text("icon");
        s.invoicing = !text("invoicing").is_empty();
        s.internal = !text("internal").is_empty();
        s.currency = text("currency");
        s.rate = amount("rate");
        s.monthly_budget = amount("budget").unwrap_or(0.0);
        s.customer_id = text("customer");
        s.archived = !text("archived").is_empty();
        if !editing {
            s.order = self.spaces.iter().map(|x| x.order).fold(0.0, f64::max) + 1.0;
            if let Some(par) = self.spaces.iter().find(|x| x.id == s.parent_id) {
                s.order = par.order;
            }
        }
        let saved = match self.db.save_space_checked(s) {
            Ok(saved) => saved,
            Err(e) => {
                if e.contains("clave") {
                    self.form_errors.insert("key", e.into());
                } else if e.contains("nombre") {
                    self.form_errors.insert("name", e.into());
                } else if e.contains("dentro") || e.contains("padre") || e.contains("subdivisiones") {
                    self.form_errors.insert("parent", e.into());
                } else {
                    self.form_error = Some(e.into());
                }
                cx.notify();
                return;
            }
        };
        self.space_save_billing(&saved, [text("legal_name"), text("tax_id"), text("fiscal_address"), text("billing_email")]);
        self.close_modal(cx);
        let label = saved.label();
        self.reload(if editing { format!("{label} guardado") } else { format!("{label} creado") }, Tone::Success, cx);
    }

    /// Guarda en el cliente del espacio los datos fiscales con los que factura este espacio.
    fn space_save_billing(&mut self, s: &Space, [legal, tax, address, email]: [String; 4]) {
        let Some(mut c) = self.snapshot_all.customers.iter().find(|c| !s.customer_id.is_empty() && c.id == s.customer_id).cloned() else {
            return;
        };
        let empty = [&legal, &tax, &address, &email].iter().all(|v| v.is_empty());
        let existing = c.billing_profiles.iter().position(|b| b.space_id == s.id).or_else(|| {
            c.billing_profiles.iter().position(|b| !s.billing_profile_id.is_empty() && b.id == s.billing_profile_id && b.space_id.is_empty())
        });
        match (existing, empty) {
            (None, true) => return,
            (Some(i), true) => {
                // Sin datos propios: el espacio vuelve a facturar con los del cliente.
                c.billing_profiles[i].space_id.clear();
            }
            (Some(i), false) => {
                let b = &mut c.billing_profiles[i];
                b.space_id = s.id.clone();
                b.label = s.name.clone();
                (b.legal_name, b.tax_id, b.address, b.email) = (legal, tax, address, email);
            }
            (None, false) => c.billing_profiles.push(BillingProfile {
                id: schwarck_core::models::gen_crm_id("bp"),
                label: s.name.clone(),
                legal_name: legal,
                tax_id: tax,
                address,
                email,
                space_id: s.id.clone(),
                ..Default::default()
            }),
        }
        let _ = self.db.save_customer(c);
    }

    pub fn space_set_archived(&mut self, id: &str, archived: bool, cx: &mut Context<Self>) {
        let label = self.spaces.iter().find(|s| s.id == id).map(Space::label).unwrap_or_default();
        let _ = self.db.set_space_archived(id, archived);
        self.reload(if archived { format!("{label} archivado") } else { format!("{label} recuperado") }, Tone::Default, cx);
    }

    /// La papelera del formulario de edición.
    pub(crate) fn space_ask_remove_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = self.form_values.get("__self").cloned().unwrap_or_default();
        if !me.is_empty() {
            self.close_modal(cx);
            self.space_ask_remove(&me, window, cx);
        }
    }

    /// «Quitar»: vacío, se confirma y se quita; con cosas, se elige antes a qué espacio pasan.
    pub fn space_ask_remove(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.spaces.iter().find(|s| s.id == id).cloned() else { return };
        let usage = self.db.space_usage(id).unwrap_or_default();
        if usage.is_empty() {
            self.request_delete(
                ConfirmDelete {
                    table: spaces::SPACES_TABLE,
                    ids: vec![id.to_string()],
                    heading: format!("¿Quitar {}?", s.label()),
                    message: "Está vacío. Si solo quieres dejar de verlo, archívalo.".into(),
                    close_editor: false,
                },
                cx,
            );
            return;
        }
        let values = BTreeMap::from([("__self", s.id.clone()), ("__name", s.key.clone()), ("__summary", usage.summary())]);
        self.prefill_form(ModalKind::MoveSpace, values, window, cx);
    }

    pub(crate) fn space_delete_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let label = self.spaces.iter().find(|s| s.id == id).map(Space::label).unwrap_or_default();
        match self.db.delete_space(id) {
            Ok(()) => {
                if self.space_filter == SpaceFilter::One(id.to_string()) {
                    self.space_filter = SpaceFilter::All;
                }
                self.reload(format!("{label} quitado"), Tone::Default, cx)
            }
            Err(e) => self.push_toast(e, Tone::Danger, cx),
        }
    }
}
