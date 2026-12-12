//! Negocio › Formas de cobro 1:1 con `FormasDeCobro`, `PayCard`, `MethodBadge` y `PayForm` de
//! `src/ui/negocio/screens/Ajustes.jsx`: tarjetas con los datos que verá el cliente (cada uno se
//! copia), «Por defecto», el menú Editar / Usar por defecto / Copiar los datos / Eliminar, y la
//! ventana con los métodos a la vista, sus datos (etiqueta y valor), el enlace de pago y «Usar por
//! defecto en las facturas nuevas».

use crate::doc_editor::AfterForm;
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, ClipboardItem, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use gpui_component::input::{Input, InputState};
use schwarck_core::editor::{METHODS, method_label, safe_link};
use schwarck_core::models::PayTemplate;
use schwarck_ui::*;
use serde_json::{Value, json};
use std::collections::HashMap;

/// `METHOD_LOOK`: el color de fondo, el del icono y el icono de cada método (USDT es su moneda).
pub fn method_look(m: &str) -> (u32, u32, IconName) {
    match m {
        "pagomovil" => (0x0f766e, 0xffffff, IconName::Smartphone),
        "transfer" => (0x475569, 0xffffff, IconName::Wallet),
        "zelle" => (0x6d1ed4, 0xffffff, IconName::Envelope),
        "binance" => (0xf0b90b, 0x1e1600, IconName::CircleDollar),
        "wise" => (0x9fe870, 0x163300, IconName::Globe),
        "paypal" => (0x003087, 0xffffff, IconName::CreditCard),
        "cash" => (0x15803d, 0xffffff, IconName::Wallet),
        _ => (0x71717a, 0xffffff, IconName::CreditCard),
    }
}

/// `MethodBadge`: 44 px (o 32 px con `small`).
pub fn method_badge(m: &str, small: bool) -> Div {
    let side = if small { 32.0 } else { 44.0 };
    if m == "usdt" {
        return currency_coin("USDT", side);
    }
    let (bg, fg, ico) = method_look(m);
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_token(if small { Radius::Control } else { Radius::Card })
        .bg(color_from_hex(bg))
        .child(icon(ico, if small { 16.0 } else { 20.0 }, color_from_hex(fg)))
}

/// El nombre que se ve: el suyo o el del método.
fn shown_name(t: &PayTemplate) -> String {
    if t.name.trim().is_empty() { method_label(&t.method).to_string() } else { t.name.clone() }
}

/// Los datos con valor (`t.fields.filter((f) => f.value)`).
fn shown_fields(t: &PayTemplate) -> Vec<(String, String)> {
    let s = |f: &Value, k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    t.fields.iter().map(|f| (s(f, "label"), s(f, "value"))).filter(|(_, v)| !v.is_empty()).collect()
}

/// `PayForm` abierto.
pub struct PayEdit {
    pub base: Option<PayTemplate>,
    pub method: String,
    pub name: Entity<InputState>,
    pub link: Entity<InputState>,
    pub fields: Vec<(Entity<InputState>, Entity<InputState>)>,
    pub is_default: bool,
    pub error: String,
    pub seq: u64,
}

#[derive(Default)]
pub struct FormasUi {
    pub menu: Option<String>,
    pub seq: u64,
    pub edit: Option<PayEdit>,
}

impl FormasUi {
    pub fn inputs(&self) -> Vec<&Entity<InputState>> {
        let mut out = Vec::new();
        if let Some(e) = &self.edit {
            out.extend([&e.name, &e.link]);
            for (l, v) in &e.fields {
                out.extend([l, v]);
            }
        }
        out
    }
}

fn new_input(window: &mut Window, cx: &mut Context<SchwarckApp>, value: &str, placeholder: &str) -> Entity<InputState> {
    let (value, placeholder) = (value.to_string(), placeholder.to_string());
    cx.new(|cx| {
        let mut s = InputState::new(window, cx).placeholder(placeholder);
        s.set_value(value, window, cx);
        s
    })
}

impl SchwarckApp {
    /// Abre `PayForm` (nueva, o la que se edita).
    pub fn pay_open(&mut self, template: Option<PayTemplate>, window: &mut Window, cx: &mut Context<Self>) {
        let method = template.as_ref().map(|t| if t.method.is_empty() { "other".to_string() } else { t.method.clone() }).unwrap_or_else(|| "pagomovil".into());
        let pairs: Vec<(String, String)> = match &template {
            Some(t) => {
                let s = |f: &Value, k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                let mut v: Vec<(String, String)> = t.fields.iter().map(|f| (s(f, "label"), s(f, "value"))).collect();
                // Las de antes del escritorio guardaban sus datos en una nota.
                if v.is_empty() && !t.details.trim().is_empty() {
                    v.push(("Detalle".into(), t.details.trim().to_string()));
                }
                v
            }
            None => METHODS.iter().find(|m| m.0 == method).map(|m| m.2.iter().map(|l| (l.to_string(), String::new())).collect()).unwrap_or_default(),
        };
        let fields = pairs.iter().map(|(l, v)| (new_input(window, cx, l, "Dato"), new_input(window, cx, v, "Valor"))).collect();
        let is_default = template.as_ref().map(|t| t.is_default).unwrap_or(self.snapshot.pay_templates.is_empty());
        let edit = PayEdit {
            name: new_input(window, cx, template.as_ref().map(|t| t.name.as_str()).unwrap_or(""), method_label(&method)),
            link: new_input(window, cx, template.as_ref().map(|t| t.link.as_str()).unwrap_or(""), "https://…"),
            base: template,
            method,
            fields,
            is_default,
            error: String::new(),
            seq: self.formas.seq + 1,
        };
        self.formas.seq += 1;
        self.formas.menu = None;
        self.active_popover = None;
        self.formas.edit = Some(edit);
        self.active_modal = Some(ModalKind::PayEdit);
        cx.notify();
    }

    pub fn pay_close(&mut self, cx: &mut Context<Self>) {
        self.formas.edit = None;
        self.close_modal(cx);
    }

    /// Cambiar de método: se proponen sus datos sin perder lo ya escrito.
    fn pay_set_method(&mut self, k: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.formas.edit.as_ref() else { return };
        if e.method == k {
            return;
        }
        let filled: Vec<(String, String)> = e
            .fields
            .iter()
            .map(|(l, v)| (l.read(cx).value().to_string(), v.read(cx).value().to_string()))
            .filter(|(_, v)| !v.trim().is_empty())
            .collect();
        let mut pairs = filled.clone();
        if let Some(m) = METHODS.iter().find(|m| m.0 == k) {
            for l in m.2 {
                if !filled.iter().any(|(x, _)| x == l) {
                    pairs.push((l.to_string(), String::new()));
                }
            }
        }
        let fields = pairs.iter().map(|(l, v)| (new_input(window, cx, l, "Dato"), new_input(window, cx, v, "Valor"))).collect();
        let label = method_label(k);
        if let Some(e) = self.formas.edit.as_mut() {
            e.method = k.to_string();
            e.fields = fields;
            e.name.update(cx, |s, cx| s.set_placeholder(label, window, cx));
        }
        cx.notify();
    }

    fn pay_field_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pair = (new_input(window, cx, "", "Dato"), new_input(window, cx, "", "Valor"));
        if let Some(e) = self.formas.edit.as_mut() {
            e.fields.push(pair);
        }
        cx.notify();
    }

    fn pay_field_remove(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(e) = self.formas.edit.as_mut()
            && i < e.fields.len()
        {
            e.fields.remove(i);
        }
        cx.notify();
    }

    /// Solo una forma de cobro sale por defecto: quita la marca a las demás.
    fn pay_clear_defaults(&mut self, keep: &str) {
        let others: Vec<PayTemplate> = self.snapshot.pay_templates.iter().filter(|t| t.is_default && t.id != keep).cloned().collect();
        for mut other in others {
            other.is_default = false;
            let _ = self.db.save_pay_template(other);
        }
    }

    /// «Guardar» de `PayForm`.
    pub fn pay_submit(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.formas.edit.as_mut() else { return };
        let url = e.link.read(cx).value().trim().to_string();
        if !url.is_empty() && safe_link(&url).is_empty() {
            e.error = "El enlace tiene que empezar por https://".into();
            cx.notify();
            return;
        }
        let fields: Vec<Value> = e
            .fields
            .iter()
            .map(|(l, v)| (l.read(cx).value().trim().to_string(), v.read(cx).value().trim().to_string()))
            .filter(|(l, v)| !l.is_empty() || !v.is_empty())
            .map(|(l, v)| json!({ "label": l, "value": v }))
            .collect();
        let mut next = e.base.clone().unwrap_or_default();
        next.method = e.method.clone();
        next.name = e.name.read(cx).value().trim().to_string();
        next.link = if url.is_empty() { String::new() } else { safe_link(&url) };
        next.fields = fields;
        next.details = String::new();
        next.is_default = e.is_default;
        if next.is_default {
            self.pay_clear_defaults(&next.id);
        }
        let saved = self.db.save_pay_template(next);
        let after = self.doc_edit.after_form.take();
        self.formas.edit = None;
        self.close_modal(cx);
        match saved {
            Ok(tp) => {
                if after == Some(AfterForm::PayTemplate) {
                    self.ed_after_pay_template(&tp, cx);
                }
                self.reload("Forma de cobro guardada", Tone::Success, cx);
            }
            Err(err) => self.push_toast(format!("No se pudo guardar: {err}"), Tone::Danger, cx),
        }
    }

    fn pay_toggle_menu(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.formas.menu.as_deref() == Some(id) {
            self.formas.menu = None;
        } else {
            self.formas.seq += 1;
            self.formas.menu = Some(id.to_string());
        }
        cx.notify();
    }

    fn pay_action(&mut self, t: &PayTemplate, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.formas.menu = None;
        match action {
            "edit" => self.pay_open(Some(t.clone()), window, cx),
            "default" => {
                self.pay_clear_defaults(&t.id);
                let mut next = t.clone();
                next.is_default = true;
                let _ = self.db.save_pay_template(next);
                self.reload(format!("{} sale ahora en tus facturas nuevas", shown_name(t)), Tone::Success, cx);
            }
            "copy" => {
                let text = shown_fields(t).iter().map(|(l, v)| format!("{l}: {v}")).collect::<Vec<_>>().join("\n");
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.push_toast("Datos copiados", Tone::Success, cx);
            }
            "remove" => self.request_delete(
                ConfirmDelete {
                    table: "crm_paytemplates",
                    ids: vec![t.id.clone()],
                    heading: format!("¿Eliminar {}?", shown_name(t)),
                    message: "Las facturas que ya la llevan no cambian.".into(),
                    close_editor: false,
                },
                cx,
            ),
            _ => {}
        }
        cx.notify();
    }
}

/* ── La pantalla ─────────────────────────────────────────────────────── */

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let header = page_header("Negocio", "Formas de cobro", "Cómo te pagan tus clientes. La marcada por defecto sale sola en cada factura nueva.", None, p);
    let mut col = div().w_full().flex().flex_col().gap(px(24.0)).child(header);
    let mut list = app.snapshot.pay_templates.clone();
    if list.is_empty() {
        let first = hero_button_icon("pay-first", IconName::Plus, "Añadir la primera", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.pay_open(None, w, cx))).into_any_element();
        return col.child(empty_state(IconName::CreditCard, "Todavía no hay formas de cobro", "Añade cómo te pagan y saldrá en cada factura, con su enlace y su QR.", Some(first), p)).into_any_element();
    }
    list.sort_by_key(|t| !t.is_default);
    let mut uses: HashMap<String, usize> = HashMap::new();
    for d in &app.snapshot.docs {
        if let Some(id) = d.payment_template_id() {
            *uses.entry(id.to_string()).or_insert(0) += 1;
        }
    }
    // El resumen: la que sale sola en las facturas nuevas y cómo se usan las demás.
    let total_uses: usize = uses.values().sum();
    let with_link = list.iter().filter(|t| !t.link.is_empty()).count();
    let default = list.iter().find(|t| t.is_default);
    let lead = match default {
        Some(t) => div()
            .flex()
            .min_w(px(260.0))
            .flex_1()
            .items_center()
            .gap(px(14.0))
            .child(method_badge(&t.method, false))
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().flex().items_center().gap(px(6.0)).text_xs().text_color(p.muted).child(icon(IconName::Star, 12.0, p.accent)).child("POR DEFECTO EN LAS FACTURAS NUEVAS"))
                    .child(div().truncate().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(shown_name(t)))
                    .child(div().text_xs().text_color(p.muted).child(format!("{} · {}", method_label(&t.method), if t.link.is_empty() { "sin enlace de pago" } else { "con enlace y QR" }))),
            ),
        None => div()
            .flex()
            .min_w(px(260.0))
            .flex_1()
            .items_center()
            .gap(px(14.0))
            .child(div().size(px(44.0)).flex_none().flex().items_center().justify_center().rounded(px(16.0)).bg(p.tone_soft_bg(Tone::Warning)).child(icon(IconName::Star, 20.0, p.tone_fg(Tone::Warning))))
            .child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Ninguna por defecto")).child(div().text_xs().text_color(p.muted).child("Marca una con «Usar por defecto» para que salga sola en cada factura."))),
    };
    let figure = |value: String, label: &str| div().flex().flex_col().items_start().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(value)).child(div().text_xs().text_color(p.muted).child(label.to_string()));
    let summary = hero_card(CardVariant::Default, p)
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(28.0))
        .child(lead)
        .child(figure(list.len().to_string(), if list.len() == 1 { "forma de cobro" } else { "formas de cobro" }))
        .child(figure(total_uses.to_string(), if total_uses == 1 { "documento la usa" } else { "documentos las usan" }))
        .child(figure(with_link.to_string(), "con enlace y QR"));
    col = col.child(summary);

    let mut grid = div().w_full().flex().flex_wrap().gap(px(16.0));
    for t in &list {
        grid = grid.child(pay_card(app, t, uses.get(&t.id).copied().unwrap_or(0), p, cx));
    }
    grid = grid.child(
        div()
            .id("pay-new-card")
            .flex_1()
            .min_w(px(300.0))
            .max_w(px(560.0))
            .min_h(px(192.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .rounded(px(24.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .p(px(24.0))
            .cursor_pointer()
            .hover(|s| s.bg(p.surface_secondary))
            .child(div().size(px(44.0)).flex().items_center().justify_center().rounded(px(16.0)).bg(p.surface_secondary).child(icon(IconName::Plus, 20.0, p.fg)))
            .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Nueva forma de cobro"))
            .child(div().max_w(px(224.0)).text_center().text_sm().text_color(p.muted).child("Pago Móvil, Zelle, Binance, USDT, Wise…"))
            .on_click(cx.listener(|this, _ev, w, cx| this.pay_open(None, w, cx))),
    );
    col = col.child(grid);
    col.into_any_element()
}

fn pay_card(app: &SchwarckApp, t: &PayTemplate, uses: usize, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let shown = shown_fields(t);
    let name = shown_name(t);
    let menu_open = app.formas.menu.as_deref() == Some(t.id.as_str());
    let tid = t.id.clone();
    let mut more = div().relative().child(
        icon_button(ElementId::Name(format!("pay-more-{}", t.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.pay_toggle_menu(&tid, cx))),
    );
    if menu_open {
        let actions: [(&'static str, IconName, &'static str, bool, bool); 4] = [
            ("edit", IconName::Pencil, "Editar", false, false),
            ("default", IconName::Star, "Usar por defecto", false, t.is_default),
            ("copy", IconName::Copy, "Copiar los datos", false, false),
            ("remove", IconName::TrashBin, "Eliminar", true, false),
        ];
        let rows: Vec<AnyElement> = actions
            .into_iter()
            .map(|(a, ico, label, danger, disabled)| {
                let tc = t.clone();
                let row = menu_row(format!("pay-act-{a}-{}", t.id), Some(ico), label, None, danger, disabled, p);
                if disabled { row.into_any_element() } else { row.on_click(cx.listener(move |this, _ev, w, cx| this.pay_action(&tc, a, w, cx))).into_any_element() }
            })
            .collect();
        more = more.child(below_end(app.formas.seq, 32.0, panel_box(224.0, rows, p)));
    }
    let mut dl = div().flex().flex_1().flex_col().gap(px(6.0)).rounded(px(16.0)).bg(p.surface_secondary).p(px(12.0)).text_sm();
    if shown.is_empty() {
        dl = dl.child(div().text_xs().text_color(p.muted).child("Sin datos. El cliente solo verá el nombre."));
    }
    for (i, (label, value)) in shown.iter().enumerate() {
        let group = format!("pay-row-{}-{i}", t.id);
        let (v, l) = (value.clone(), label.clone());
        dl = dl.child(
            div()
                .group(group.clone())
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(112.0)).flex_none().truncate().text_xs().text_color(p.muted).child(label.clone()))
                .child(div().min_w(px(0.0)).flex_1().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(value.clone()))
                .child(
                    div()
                        .id(ElementId::Name(format!("pay-copy-{}-{i}", t.id).into()))
                        .flex_none()
                        .rounded(px(8.0))
                        .p(px(4.0))
                        .cursor_pointer()
                        .opacity(0.0)
                        .group_hover(group, |s| s.opacity(1.0))
                        .child(icon(IconName::Copy, 14.0, p.muted))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(v.clone()));
                            this.push_toast(format!("{l} copiado"), Tone::Success, cx);
                        })).pressable(None, 8.0, p),
                ),
        );
    }
    let tc = t.clone();
    let mut card = hero_card(CardVariant::Default, p)
        .flex_1()
        .min_w(px(300.0))
        .max_w(px(560.0))
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(method_badge(&t.method, false))
                .child(
                    div()
                        .id(ElementId::Name(format!("pay-open-{}", t.id).into()))
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .cursor_pointer()
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(name))
                        .child(div().text_xs().text_color(p.muted).child(method_label(&t.method)))
                        .on_click(cx.listener(move |this, _ev, w, cx| this.pay_open(Some(tc.clone()), w, cx))),
                )
                .when(t.is_default, |d| d.child(hero_chip("Por defecto", Tone::Accent, ChipVariant::Soft, Some(IconName::Star), false, p)))
                .child(more),
        )
        .child(dl)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .text_xs()
                .text_color(p.muted)
                .child(match uses {
                    0 => "Aún sin usar".to_string(),
                    1 => "En 1 documento".to_string(),
                    n => format!("En {n} documentos"),
                })
                .when(!t.link.is_empty(), |d| d.child(div().flex().items_center().gap(px(4.0)).child(icon(IconName::Link, 14.0, p.muted)).child("Con enlace y QR"))),
        );
    if t.is_default {
        card = card.border_2().border_color(p.accent);
    }
    card
}

/* ── PayForm ─────────────────────────────────────────────────────────── */

fn input_box(app: &SchwarckApp, st: &Entity<InputState>, invalid: bool, p: Palette) -> AnyElement {
    hero_field_group(Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), app.focused_input == Some(st.entity_id()), invalid, p).into_any_element()
}

pub fn render_edit(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let Some(e) = app.formas.edit.as_ref() else {
        return div().id("pay-ed-none");
    };
    let mut methods = div().w_full().flex().flex_wrap().gap(px(8.0));
    for &(k, label, _) in METHODS {
        let on = e.method == k;
        methods = methods.child(
            div()
                .id(ElementId::Name(format!("pay-m-{k}").into()))
                .w(px(92.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .rounded(px(16.0))
                .p(px(8.0))
                .text_xs()
                .text_center()
                .cursor_pointer()
                .when(on, |d| d.bg(p.accent_soft).border_1().border_color(p.accent).text_color(p.accent_soft_fg).font_weight(FontWeight::MEDIUM))
                .when(!on, |d| d.bg(p.surface_secondary).text_color(p.fg).hover(move |s| s.bg(p.surface_tertiary)))
                .child(method_badge(k, true))
                .child(div().line_height(px(14.0)).child(label))
                .on_click(cx.listener(move |this, _ev, w, cx| this.pay_set_method(k, w, cx))).pressable(None, 16.0, p),
        );
    }
    let mut data = div().w_full().flex().flex_col().gap(px(8.0)).child(hero_label("Datos que verá el cliente", false, p));
    for (i, (l, v)) in e.fields.iter().enumerate() {
        data = data.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(160.0)).flex_none().child(input_box(app, l, false, p)))
                .child(div().flex_1().min_w(px(0.0)).child(input_box(app, v, false, p)))
                .child(icon_button(ElementId::Name(format!("pay-f-rm-{i}").into()), IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p).tip("Quitar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.pay_field_remove(i, cx)))),
        );
    }
    data = data.child(div().child(hero_button_icon("pay-f-add", IconName::Plus, "Añadir dato", BtnVariant::Tertiary, p).on_click(cx.listener(|this, _ev, w, cx| this.pay_field_add(w, cx)))));
    let body = div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .px(px(4.0))
        .py(px(4.0))
        .child(div().flex().flex_col().gap(px(6.0)).child(hero_label("Método", false, p)).child(methods))
        .child(div().flex().flex_col().gap(px(6.0)).child(hero_label("Nombre en la factura", false, p)).child(input_box(app, &e.name, false, p)))
        .child(data)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(hero_label("Enlace de pago (opcional)", false, p))
                .child(input_box(app, &e.link, !e.error.is_empty(), p))
                .child(hero_description("Sale en la factura como botón y como código QR.", p)),
        )
        .child(
            switch_field(
                "pay-default",
                "Usar por defecto en las facturas nuevas",
                None,
                e.is_default,
                SwitchSize::Md,
                SwitchIcons::default(),
                if app.last_toggled_switch == Some("pay-default") { app.switch_seq } else { 0 },
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.last_toggled_switch = Some("pay-default");
                this.switch_seq += 1;
                if let Some(e) = this.formas.edit.as_mut() {
                    e.is_default = !e.is_default;
                }
                cx.notify();
            })),
        )
        .when(!e.error.is_empty(), |d| d.child(div().text_sm().text_color(p.danger).child(e.error.clone())));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_1())
        .child(hero_button("pay-ed-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.pay_close(cx))))
        .child(hero_button("pay-ed-save", "Guardar", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.pay_submit(cx))));
    let title = if e.base.is_some() { "Editar forma de cobro" } else { "Nueva forma de cobro" };
    crate::portal_view::dialog_shell("pay-ed", title.into(), 560.0, vh, e.seq, body, footer, |this, cx| this.pay_close(cx), p, cx)
}
