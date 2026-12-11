//! Diálogos de Leads: `LostDialog` (`Leads.jsx:104-140`, la `QuestionCard` de `ApprovalCard.jsx`
//! hace de ventana) y `LeadOnboardingModal.jsx` (cliente, proyecto inicial y propuesta; el portal en
//! Supabase y la invitación llegan con la pantalla Portal).

use crate::{SchwarckApp, forms};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div, px, relative,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use schwarck_core::models::{
    LEAD_ACTIVITIES, LEAD_SOURCES, LEAD_STAGES, LOST_REASONS, Lead, activity_when_es, add_days_iso, lead_source_key, lead_source_label, money,
    short_date_es,
};
use schwarck_ui::*;
use std::{cell::Cell, rc::Rc, time::Duration};

/// Fondo del `Modal.Backdrop`: un clic fuera cierra (`onOpenChange(false)`).
fn backdrop(card: Div, seq: u64, p: Palette, cx: &mut Context<SchwarckApp>, on_close: fn(&mut SchwarckApp, &mut Context<SchwarckApp>)) -> Stateful<Div> {
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(move |this, _ev, _w, cx| on_close(this, cx)))
        .flex()
        .items_center()
        .justify_center()
        .child(animate_modal_enter(ElementId::Name(format!("modal-anim-{seq}").into()), card))
}

fn close_lost(this: &mut SchwarckApp, cx: &mut Context<SchwarckApp>) {
    this.lost_lead = None;
    this.close_modal(cx);
}

fn close_onboarding(this: &mut SchwarckApp, cx: &mut Context<SchwarckApp>) {
    this.close_lead_onboarding(cx);
}

/// `LostDialog`: «¿Por qué se perdió…?», los motivos de `LOST_REASONS`, «Otro motivo» si toca y
/// «Marcar como perdido» en rojo. La tarjeta es la ventana (`Modal.Dialog bg-transparent p-0
/// shadow-none sm:max-w-[440px]`).
pub fn render_lost_dialog(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let name = app
        .lost_lead
        .as_ref()
        .and_then(|id| app.snapshot.leads.iter().find(|l| &l.id == id))
        .map(|l| l.display_name())
        .unwrap_or_default();
    let picked = LOST_REASONS.get(app.lost_reason).copied().unwrap_or(LOST_REASONS[0]);

    let radios = LOST_REASONS.iter().enumerate().map(|(i, r)| {
        hero_radio(ElementId::Name(format!("lost-r-{i}").into()), *r, None, i == app.lost_reason, p)
            .on_click(cx.listener(move |this, _ev, window, cx| this.pick_lost_reason(i, window, cx)))
    });

    let other = (picked == "Otro").then(|| {
        let focused = app.focused_input == Some(app.in_lost_other.entity_id());
        let control = hero_field_group(Input::new(&app.in_lost_other).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), focused, false, p);
        hero_text_field(Some("Otro motivo".into()), false, None, None, control, p)
    });

    // `QuestionCard`: `flex flex-col gap-4 rounded-3xl bg-surface p-4 shadow-[var(--surface-shadow)]`.
    let card = div()
        .w(px(440.0))
        .rounded(px(24.0))
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .p(px(16.0))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_base().line_height(px(22.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("¿Por qué se perdió {name}?")))
                        .child(div().text_sm().text_color(p.muted).child("Saldrá en el análisis de los leads perdidos.")),
                )
                .child(
                    div().mr(px(-4.0)).mt(px(-4.0)).child(
                        icon_button("lost-x", IconName::Xmark, BtnVariant::Ghost, BtnSize::Sm, p).tip("Quitar", p)
                            .on_click(cx.listener(|this, _ev, _w, cx| close_lost(this, cx))),
                    ),
                ),
        )
        .child(div().flex().flex_col().gap(px(12.0)).children(radios))
        .children(other)
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(
                    hero_button("lost-ok", "Marcar como perdido", BtnVariant::Danger, p)
                        .on_click(cx.listener(|this, _ev, window, cx| this.confirm_lost_lead(window, cx))),
                ),
        );

    backdrop(card, app.modal_seq, p, cx, close_lost)
}

/// Cabecera de `Modal.Header` (`flex flex-col gap-3`) con el `sw-eyebrow` de arriba.
fn modal_header(eyebrow: &str, heading: impl Into<SharedString>, sub: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .pr(px(32.0))
        .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(eyebrow.to_uppercase()))
        .child(div().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(heading.into()))
        .child(div().text_xs().text_color(p.muted).child(sub.into()))
}

/// `LeadOnboardingModal` (`sm:max-w-[660px]`): antes de activar, las tarjetas con los interruptores
/// de proyecto y propuesta; después, los chips de lo hecho y los atajos «Ver…».
pub fn render_lead_onboarding(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> Stateful<Div> {
    let Some(onb) = app.onboarding.as_ref() else {
        return backdrop(div(), app.modal_seq, p, cx, close_onboarding);
    };
    let lead = app.snapshot.leads.iter().find(|l| l.id == onb.lead_id);
    let lead_name = lead.map(|l| l.display_name()).unwrap_or_default();
    let done = onb.result.clone();

    let header = if done.is_some() {
        modal_header("Onboarding 1-clic", "¡Cliente activado!", "Todo quedó enlazado en Negocio.", p)
    } else {
        modal_header(
            "Onboarding 1-clic",
            format!("Activar a {lead_name}"),
            "Cliente en Negocio, proyecto inicial y propuesta borrador en un clic.",
            p,
        )
    };

    let body: AnyElement = match &done {
        Some(res) => {
            let mut chips = div().flex().flex_wrap().items_center().gap(px(8.0)).child(hero_chip(
                if res.customer_created { "Cliente creado" } else { "Cliente enlazado" },
                Tone::Success,
                ChipVariant::Soft,
                Some(IconName::Check),
                false,
                p,
            ));
            if res.project_id.is_some() {
                chips = chips.child(hero_chip("Proyecto activo", Tone::Accent, ChipVariant::Soft, None, false, p));
            }
            if res.proposal_id.is_some() {
                chips = chips.child(hero_chip("Propuesta lista", Tone::Accent, ChipVariant::Soft, None, false, p));
            }
            let mut links = div().flex().flex_wrap().gap(px(8.0));
            if let Some(doc_id) = res.proposal_id.clone() {
                links = links.child(hero_button("onb-see-doc", "Ver propuesta", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.close_lead_onboarding(cx);
                    this.active_drawer = None;
                    this.open_doc(&doc_id, cx);
                })));
            }
            if res.project_id.is_some() {
                links = links.child(hero_button("onb-see-prj", "Ver proyecto", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.close_lead_onboarding(cx);
                    this.active_drawer = None;
                    this.go_section(crate::Section::Proyectos, cx);
                })));
            }
            let cid = res.customer_id.clone();
            links = links.child(hero_button("onb-see-cus", "Ver cliente", BtnVariant::Tertiary, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                this.close_lead_onboarding(cx);
                this.open_customer(&cid, cx);
            })));
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(hero_card(CardVariant::Secondary, p).child(chips))
                .child(links)
                .into_any_element()
        }
        None => {
            let project_switch = switch_field(
                "onb-sw-project",
                "Crear proyecto inicial",
                Some("Con etapas estándar y sincronizado al portal del cliente.".into()),
                onb.create_project,
                SwitchSize::Md,
                SwitchIcons::default(),
                if app.last_toggled_switch == Some("onb-project") { app.switch_seq } else { 0 },
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.last_toggled_switch = Some("onb-project");
                this.switch_seq += 1;
                if let Some(o) = this.onboarding.as_mut() {
                    o.create_project = !o.create_project;
                }
                cx.notify();
            }));
            let project_name = onb.create_project.then(|| {
                let focused = app.focused_input == Some(app.in_onb_project.entity_id());
                let control = hero_field_group(Input::new(&app.in_onb_project).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), focused, false, p);
                hero_text_field(Some("Nombre del proyecto".into()), false, None, None, control, p)
            });
            let proposal_switch = switch_field(
                "onb-sw-proposal",
                "Preparar propuesta borrador",
                Some("Precargada con el interés y valor del lead.".into()),
                onb.create_proposal,
                SwitchSize::Md,
                SwitchIcons::default(),
                if app.last_toggled_switch == Some("onb-proposal") { app.switch_seq } else { 0 },
                p,
            )
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.last_toggled_switch = Some("onb-proposal");
                this.switch_seq += 1;
                if let Some(o) = this.onboarding.as_mut() {
                    o.create_proposal = !o.create_proposal;
                    o.template_open = false;
                }
                cx.notify();
            }));
            let template = onb.create_proposal.then(|| {
                let (_, label, _, _) = forms::proposal_template(onb.template);
                let open = onb.template_open;
                let trigger = hero_select_trigger("onb-tpl", label, false, open, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    if let Some(o) = this.onboarding.as_mut() {
                        o.template_open = !o.template_open;
                    }
                    this.form_seq += 1;
                    cx.notify();
                }));
                let mut wrap = div().relative().w_full().child(trigger);
                if open {
                    let items: Vec<AnyElement> = forms::PROPOSAL_TEMPLATES
                        .iter()
                        .map(|&(key, label, _, _)| {
                            hero_listbox_item(ElementId::Name(format!("onb-tpl-{key}").into()), label, None, onb.template == key, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    if let Some(o) = this.onboarding.as_mut() {
                                        o.template = key;
                                        o.template_open = false;
                                    }
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                        .collect();
                    wrap = wrap.child(hero_select_popover(app.form_seq, 564.0, items, 47, p));
                }
                hero_text_field(Some("Plantilla de propuesta".into()), false, None, None, wrap, p)
            });
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    hero_card(CardVariant::Secondary, p)
                        .child(project_switch)
                        .children(project_name)
                        .child(proposal_switch)
                        .children(template),
                )
                .into_any_element()
        }
    };

    let footer = if done.is_some() {
        div().flex().justify_end().gap(px(8.0)).child(hero_button("onb-done", "Listo", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_lead_onboarding(cx))))
    } else {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .child(hero_button("onb-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_lead_onboarding(cx))))
            .child(hero_button_icon("onb-run", IconName::Rocket, "Activar todo", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.run_lead_onboarding(cx))))
    };

    let card = div()
        .relative()
        .w(px(660.0))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(24.0))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(header)
        .child(
            scroll_shadow("onb-body-ss", div()
                .id(("onb-body", app.modal_seq))
                .mt(px(8.0))
                .max_h(px((vh * 0.68).max(240.0)))
                .overflow_y_scroll()
                .child(div().px(px(4.0)).py(px(4.0)).child(body)), ScrollAxis::Vertical, p.overlay),
        )
        .child(div().mt(px(20.0)).child(footer))
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("onb-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_lead_onboarding(cx)))));

    backdrop(card, app.modal_seq, p, cx, close_onboarding)
}

/* ── Ficha del lead (`LeadDrawer` de `Leads.jsx:430-807`) ──────────────────────────────────── */

/// Ficha abierta: qué lead es y el estado de sus controles.
pub struct LeadDetail {
    pub id: String,
    pub seq: u64,
    /// Tipo de la próxima anotación de «Lo hablado».
    pub kind: &'static str,
    pub date_open: bool,
    pub cal: (i32, u32),
    /// «Anotar» se activa en cuanto hay texto.
    pub act_empty: bool,
}

/// Campos de la ficha: se rellenan al abrirla y cada cambio se guarda solo.
pub struct LeadForm {
    pub name: Entity<InputState>,
    pub company: Entity<InputState>,
    pub email: Entity<InputState>,
    pub phone: Entity<InputState>,
    pub value: Entity<InputState>,
    pub interest: Entity<InputState>,
    pub next_note: Entity<InputState>,
    pub notes: Entity<TextareaState>,
    pub activity: Entity<TextareaState>,
    /// Caja del riel de «Probabilidad de cierre» (para convertir la posición del ratón en %).
    pub prob_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

fn text_input(placeholder: &'static str, window: &mut Window, cx: &mut Context<SchwarckApp>) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

impl LeadForm {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let name = text_input("Laura Díaz", window, cx);
        let company = text_input("", window, cx);
        let email = text_input("", window, cx);
        let phone = text_input("", window, cx);
        let value = text_input("0", window, cx);
        let interest = text_input("Una app para su panadería", window, cx);
        let next_note = text_input("Llamarla para enseñarle la propuesta", window, cx);
        let notes = cx.new(|cx| TextareaState::new(window, cx).rows(3));
        let activity = cx.new(|cx| TextareaState::new(window, cx).rows(2).placeholder("Le mandé la propuesta por WhatsApp…"));
        for st in [&name, &company, &email, &phone, &value, &interest, &next_note] {
            cx.subscribe_in(st, window, |this, _st, ev: &InputEvent, _window, cx| match ev {
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::Change => this.schedule_lead_save(cx),
                InputEvent::PressEnter { .. } => this.flush_lead_save(cx),
            })
            .detach();
        }
        cx.subscribe_in(&notes, window, |this, _st, ev: &InputEvent, _window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::Change => this.schedule_lead_save(cx),
            InputEvent::PressEnter { .. } => {}
        })
        .detach();
        cx.subscribe_in(&activity, window, |this, st, ev: &InputEvent, _window, cx| match ev {
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::Change => {
                let empty = st.read(cx).value().trim().is_empty();
                if let Some(d) = this.lead_detail.as_mut()
                    && d.act_empty != empty
                {
                    d.act_empty = empty;
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => {}
        })
        .detach();
        Self { name, company, email, phone, value, interest, next_note, notes, activity, prob_bounds: Rc::new(Cell::new(None)) }
    }

    /// Campos de una línea (para el anillo de foco).
    pub fn inputs(&self) -> [&Entity<InputState>; 7] {
        [&self.name, &self.company, &self.email, &self.phone, &self.value, &self.interest, &self.next_note]
    }

    pub fn areas(&self) -> [&Entity<TextareaState>; 2] {
        [&self.notes, &self.activity]
    }
}

/// `NumberField` con `maximumFractionDigits: 2` en `es`: «1450», «99,5».
pub fn lead_value_text(v: f64) -> String {
    if v.fract().abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}").trim_end_matches('0').replace('.', ",")
    }
}

/// `%` de la posición `x` sobre el riel del `Slider` (bordes transparentes de 12 px, paso de 5).
pub fn slider_value_at(x: f32, left: f32, width: f32) -> u8 {
    let inner = (width - 24.0).max(1.0);
    let ratio = ((x - left - 12.0) / inner).clamp(0.0, 1.0);
    ((ratio * 20.0).round() * 5.0) as u8
}

impl SchwarckApp {
    /// Abre la ficha (`go('#/leads/<id>')`): rellena sus campos sin disparar el guardado.
    pub fn open_lead(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(l) = self.snapshot.leads.iter().find(|l| l.id == id).cloned() else {
            return;
        };
        self.flush_lead_save(cx);
        self.lead_row_menu = None;
        self.lead_card_menu = None;
        self.active_combobox = None;
        self.active_drawer = None;
        let f = &self.lead_form;
        let texts = [
            (&f.name, l.name.clone()),
            (&f.company, l.company.clone()),
            (&f.email, l.email.clone()),
            (&f.phone, l.phone.clone()),
            (&f.value, lead_value_text(l.value)),
            (&f.interest, l.interest.clone()),
            (&f.next_note, l.next_note.clone()),
        ];
        for (st, v) in texts {
            st.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        f.notes.update(cx, |s, cx| s.set_value(l.notes.clone(), window, cx));
        f.activity.update(cx, |s, cx| s.set_value("", window, cx));
        let today = forms::local_today();
        let cal = forms::iso_year_month(l.next_at.as_deref().unwrap_or(""))
            .or_else(|| forms::iso_year_month(&today))
            .unwrap_or((2026, 12));
        self.lead_detail_seq = self.lead_detail_seq.wrapping_add(1);
        self.lead_detail = Some(LeadDetail { id: l.id, seq: self.lead_detail_seq, kind: "message", date_open: false, cal, act_empty: true });
        cx.notify();
    }

    pub fn close_lead_detail(&mut self, cx: &mut Context<Self>) {
        self.flush_lead_save(cx);
        self.lead_detail = None;
        cx.notify();
    }

    /// Guarda 500 ms después de la última tecla.
    pub fn schedule_lead_save(&mut self, cx: &mut Context<Self>) {
        if self.lead_detail.is_none() {
            return;
        }
        self.lead_save_seq = self.lead_save_seq.wrapping_add(1);
        let seq = self.lead_save_seq;
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.lead_save_seq == seq {
                    this.flush_lead_save(cx);
                }
            });
        })
        .detach();
    }

    /// `save(patch)`: escribe lo que cambió en los campos de texto de la ficha.
    pub fn flush_lead_save(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.lead_detail.as_ref().map(|d| d.id.clone()) else {
            return;
        };
        let Some(cur) = self.snapshot.leads.iter().find(|l| l.id == id) else {
            return;
        };
        let f = &self.lead_form;
        let read = |st: &Entity<InputState>| st.read(cx).value().to_string();
        let (name, company, email, phone, interest, next_note) = (read(&f.name), read(&f.company), read(&f.email), read(&f.phone), read(&f.interest), read(&f.next_note));
        let value_txt = read(&f.value);
        let value = if value_txt.trim().is_empty() { 0.0 } else { forms::parse_amount_es(&value_txt).map(|v| v.max(0.0)).unwrap_or(cur.value) };
        let notes = f.notes.read(cx).value().to_string();
        let same = name == cur.name
            && company == cur.company
            && email == cur.email
            && phone == cur.phone
            && interest == cur.interest
            && next_note == cur.next_note
            && notes == cur.notes
            && (value - cur.value).abs() < 1e-9;
        if same {
            return;
        }
        let res = self.db.update_lead(&id, |l| {
            l.name = name;
            l.company = company;
            l.email = email;
            l.phone = phone;
            l.interest = interest;
            l.next_note = next_note;
            l.notes = notes;
            l.value = value;
        });
        if let Err(e) = res {
            self.push_toast(format!("No se pudo guardar el lead: {e}"), Tone::Danger, cx);
        }
        self.refresh_data();
        cx.notify();
    }

    fn lead_detail_update(&mut self, f: impl FnOnce(&mut Lead), cx: &mut Context<Self>) {
        let Some(id) = self.lead_detail.as_ref().map(|d| d.id.clone()) else {
            return;
        };
        match self.db.update_lead(&id, f) {
            Ok(Some(_)) => {
                self.refresh_data();
                cx.notify();
            }
            Ok(None) => self.push_toast("Ese lead ya no existe", Tone::Warning, cx),
            Err(e) => self.push_toast(format!("No se pudo guardar el lead: {e}"), Tone::Danger, cx),
        }
    }

    /// Un toque en la etapa la cambia («Perdido» pide el motivo, «Ganado» abre el onboarding).
    pub fn lead_detail_stage(&mut self, stage: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.lead_detail.as_ref().map(|d| d.id.clone()) else {
            return;
        };
        if self.snapshot.leads.iter().any(|l| l.id == id && l.stage == stage) {
            return;
        }
        self.flush_lead_save(cx);
        self.request_lead_stage(&id, stage, window, cx);
    }

    pub fn lead_next_on(&mut self, iso: String, cx: &mut Context<Self>) {
        if let Some(d) = self.lead_detail.as_mut() {
            d.date_open = false;
        }
        self.lead_detail_update(|l| l.next_at = (!iso.is_empty()).then_some(iso), cx);
    }

    /// «Hecho»: lo anota, y el siguiente paso queda en 3 días con «Volver a escribirle».
    pub fn lead_next_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_lead_save(cx);
        let next = add_days_iso(&forms::local_today(), 3);
        self.lead_detail_update(
            |l| {
                let what = if l.next_note.trim().is_empty() { "seguimiento".to_string() } else { l.next_note.clone() };
                l.log_activity("note", format!("Hecho: {what}"));
                l.next_at = Some(next);
                l.next_note = "Volver a escribirle".into();
            },
            cx,
        );
        self.lead_form.next_note.update(cx, |s, cx| s.set_value("Volver a escribirle", window, cx));
        self.push_toast("Hecho. El siguiente, en 3 días.", Tone::Success, cx);
    }

    pub fn lead_detail_source(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.lead_detail_update(|l| l.source = key.to_string(), cx);
    }

    pub fn lead_detail_prob(&mut self, n: u8, cx: &mut Context<Self>) {
        let Some(id) = self.lead_detail.as_ref().map(|d| d.id.clone()) else {
            return;
        };
        if self.snapshot.leads.iter().any(|l| l.id == id && l.prob() == n) {
            return;
        }
        self.lead_detail_update(|l| l.probability = Some(n), cx);
    }

    /// «Anotar»: guarda la nota con su tipo, arriba del todo.
    pub fn lead_log_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.lead_form.activity.read(cx).value().trim().to_string();
        let Some(kind) = self.lead_detail.as_ref().map(|d| d.kind) else {
            return;
        };
        if text.is_empty() {
            return;
        }
        self.lead_detail_update(|l| l.log_activity(kind, text), cx);
        self.lead_form.activity.update(cx, |s, cx| s.set_value("", window, cx));
        if let Some(d) = self.lead_detail.as_mut() {
            d.act_empty = true;
        }
        cx.notify();
    }
}

/// Marco de `Input variant="secondary"` (`input.css`: `bg-default`, sin sombra, hover `default-hover`).
fn secondary_field(control: AnyElement, focused: bool, p: Palette) -> Div {
    let hover = p.default_hover;
    let frame = hero_field_group(control, focused, false, p).bg(p.surface_tertiary);
    if focused { frame } else { frame.hover(move |s| s.bg(hover)) }
}

fn line_input(app: &SchwarckApp, st: &Entity<InputState>, p: Palette) -> Div {
    let focused = app.focused_input == Some(st.entity_id());
    hero_field_group(Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), focused, false, p)
}

fn area_input(app: &SchwarckApp, st: &Entity<TextareaState>, p: Palette) -> Div {
    let focused = app.focused_input == Some(st.entity_id());
    hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(st).appearance(false)).into_any_element(), focused, false, None, p)
}

fn eyebrow(text: &str, p: Palette) -> Div {
    div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(text.to_uppercase())
}

/// Icono de cada anotación (`ACTIVITY_ICON`).
fn activity_icon(kind: &str) -> IconName {
    match kind {
        "call" => IconName::Handset,
        "email" => IconName::Envelope,
        "meeting" => IconName::Persons,
        "note" => IconName::FileText,
        "stage" => IconName::ArrowRightArrowLeft,
        _ => IconName::Comment,
    }
}

/// `Timeline` de `pro/Timeline.jsx` con marcas de icono (`size-7 rounded-[0.6rem] bg-surface-secondary`
/// y sombra de superficie), título `text-sm font-medium`, hora `text-xs text-muted` y el texto debajo.
fn lead_timeline(l: &Lead, p: Palette) -> Div {
    let last = l.activities.len().saturating_sub(1);
    div().flex().flex_col().children(l.activities.iter().enumerate().map(|(i, a)| {
        let title = if a.kind == "stage" {
            "Cambio de etapa".to_string()
        } else {
            LEAD_ACTIVITIES.iter().find(|(k, _)| *k == a.kind).map(|(_, t)| (*t).to_string()).unwrap_or_else(|| "Nota".into())
        };
        let color = if a.kind == "stage" { p.accent } else { p.fg };
        let marker = div()
            .size(px(28.0))
            .rounded(px(9.6))
            .bg(p.surface_secondary)
            .shadow(p.surface_shadow())
            .flex()
            .items_center()
            .justify_center()
            .child(icon(activity_icon(&a.kind), 14.0, color));
        let rail = div()
            .relative()
            .w(px(28.0))
            .flex_none()
            .flex()
            .justify_center()
            .child(div().h(px(28.0)).flex().items_center().child(marker))
            .when(i < last, |d| d.child(div().absolute().top(px(32.0)).bottom(px(-4.0)).left(px(13.5)).w(px(1.0)).bg(p.separator)));
        div()
            .flex()
            .gap(px(12.0))
            .when(i < last, |d| d.pb(px(20.0)))
            .child(rail)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .pt(px(2.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(12.0))
                            .child(div().min_w(px(0.0)).text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title))
                            .child(div().flex_none().text_xs().text_color(p.muted).child(activity_when_es(&a.at))),
                    )
                    .child(div().text_sm().text_color(p.fg).child(a.text.clone())),
            )
    }))
}

/// `LeadDrawer`: ventana `sm:max-w-[1040px]` con la ficha a la izquierda y «Lo hablado» a la derecha.
pub fn render_lead_modal(app: &SchwarckApp, p: Palette, vw: f32, vh: f32, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(d) = app.lead_detail.as_ref() else {
        return div().into_any_element();
    };
    let Some(l) = app.snapshot.leads.iter().find(|l| l.id == d.id) else {
        return div().into_any_element();
    };
    let today = forms::local_today();
    let name = l.display_name();
    let is_new = l.name.trim().is_empty() && l.company.trim().is_empty() && l.activities.is_empty();
    let base = l.currency.is_empty() || l.currency == "USD";
    let source_label = if l.source.trim().is_empty() { "otra vía".to_string() } else { lead_source_key(&l.source).map(lead_source_label).unwrap_or_else(|| "otra vía".into()) };
    let sub = format!(
        "Llegó{} por {}{}",
        if l.created_on.is_empty() { String::new() } else { format!(" el {}", short_date_es(&l.created_on)) },
        source_label,
        if base && l.value > 0.0 { format!(" · {}", money(l.value, "USD")) } else { String::new() }
    );
    let (stage_lbl, stage_tone) = forms::lead_stage(&l.stage);

    // `Modal.Header className="flex-row flex-wrap items-center gap-3 pe-10"`.
    let header = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .pr(px(40.0))
        .child(person_avatar_sized(&name, 40.0, p))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(div().truncate().text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(if is_new { "Nuevo lead".to_string() } else { name.clone() }))
                .child(div().text_xs().text_color(p.muted).child(sub)),
        )
        .child(hero_chip_sized(stage_lbl, stage_tone, ChipVariant::Soft, ChipSize::Md, None, false, p));

    // La etapa, a la vista: `rounded-[1.25rem] bg-surface-secondary p-1` con píldoras `px-3 py-1.5 text-xs`.
    let stages = div().flex().flex_wrap().gap(px(4.0)).rounded(px(20.0)).bg(p.surface_secondary).p(px(4.0)).children(LEAD_STAGES.iter().map(|&(st, lbl, _)| {
        let on = l.stage == st;
        let (bg, fg) = match (on, st) {
            (true, "won") => (p.success, p.success_fg),
            (true, "lost") => (p.danger, p.danger_fg),
            (true, _) => (p.fg, p.bg),
            _ => (gpui::transparent_black(), p.muted),
        };
        let (hover_bg, hover_fg) = (p.surface, p.fg);
        div()
            .id(ElementId::Name(format!("ld-stage-{st}").into()))
            .rounded_full()
            .px(px(12.0))
            .py(px(6.0))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .bg(bg)
            .text_color(fg)
            .cursor_pointer()
            .when(!on, |el| el.hover(move |s| s.bg(hover_bg).text_color(hover_fg)))
            .on_click(cx.listener(move |this, _ev, window, cx| this.lead_detail_stage(st, window, cx)))
            .child(lbl).pressable(None, 999.0, p)
    }));

    let lid = l.id.clone();
    let mut actions = div().flex().flex_wrap().items_center().gap(px(8.0)).child(
        button("ld-onb", "Onboarding 1-clic", if l.stage == "won" { BtnVariant::Primary } else { BtnVariant::Secondary }, BtnSize::Sm, Some(IconName::Rocket), None, false, false, p)
            .on_click(cx.listener(move |this, _ev, window, cx| {
                this.flush_lead_save(cx);
                this.open_lead_onboarding(&lid, window, cx);
            })),
    );
    match l.converted_customer_id.clone().filter(|c| !c.is_empty()) {
        Some(cid) => {
            actions = actions.child(hero_button("ld-see-cus", "Ver cliente", BtnVariant::Tertiary, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                this.close_lead_detail(cx);
                this.open_customer(&cid, cx);
            })));
        }
        None => {
            let lid = l.id.clone();
            actions = actions.child(hero_button_icon("ld-to-cus", IconName::PersonPlus, "Solo pasar a cliente", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                this.flush_lead_save(cx);
                this.lead_only_to_customer(&lid, false, cx);
            })));
        }
    }

    // «Siguiente paso», solo con el lead abierto.
    let next_card = l.is_open().then(|| {
        let focused = app.focused_input == Some(app.lead_form.next_note.entity_id());
        let note = secondary_field(Input::new(&app.lead_form.next_note).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), focused, p);
        let next_at = l.next_at.clone().unwrap_or_default();
        let shown = format_date_es(&next_at);
        let hover = p.default_hover;
        let trigger = hero_date_trigger("ld-next-date", shown.clone().unwrap_or_else(|| "dd/mm/aaaa".into()), shown.is_none(), d.date_open, p)
            .bg(p.surface_tertiary)
            .when(!d.date_open, |el| el.hover(move |s| s.bg(hover)))
            .on_click(cx.listener(|this, _ev, _w, cx| {
                if let Some(d) = this.lead_detail.as_mut() {
                    d.date_open = !d.date_open;
                }
                this.form_seq += 1;
                cx.notify();
            }));
        let mut date = div().relative().w(px(176.0)).child(trigger);
        if d.date_open {
            let (y, m) = d.cal;
            let cells: Vec<AnyElement> = calendar_month_days(y, m)
                .into_iter()
                .enumerate()
                .map(|(i, day)| {
                    let iso = day.iso();
                    let mut cell = hero_calendar_cell(ElementId::Name(format!("ld-cal-{i}").into()), day, iso == next_at, iso == today, p);
                    if !day.outside {
                        cell = cell.on_click(cx.listener(move |this, _ev, _w, cx| this.lead_next_on(iso.clone(), cx)));
                    }
                    cell.into_any_element()
                })
                .collect();
            let nav = |id: &'static str, prev: bool, delta: i32| {
                hero_calendar_nav(id, prev, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        if let Some(d) = this.lead_detail.as_mut() {
                            d.cal = step_month(d.cal.0, d.cal.1, delta);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            };
            let (prev, next) = (nav("ld-cal-prev", true, -1), nav("ld-cal-next", false, 1));
            let calendar = hero_calendar(y, m, prev, next, cells, p).into_any_element();
            date = date.child(hero_date_popover(app.form_seq, 176.0, calendar, 47, p));
        }
        let quick: Vec<AnyElement> = [("Mañana", 1i64), ("En 3 días", 3), ("En una semana", 7)]
            .into_iter()
            .map(|(label, days)| {
                hero_button(ElementId::Name(format!("ld-next-{days}").into()), label, BtnVariant::Tertiary, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.lead_next_on(add_days_iso(&forms::local_today(), days), cx);
                    }))
                    .into_any_element()
            })
            .collect();
        hero_card(CardVariant::Secondary, p)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(eyebrow("Siguiente paso", p))
                    .children(crate::views::lead_follow_chip(l, &today, p)),
            )
            .child(note)
            .child(div().flex().flex_wrap().items_end().gap(px(8.0)).child(date).children(quick))
            .child(
                div().flex().child(
                    hero_button_icon("ld-next-done", IconName::CircleCheck, "Hecho", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, window, cx| this.lead_next_done(window, cx))),
                ),
            )
    });

    // «De dónde llegó»: `rounded-full px-3 py-1 text-xs`, la elegida `bg-accent font-medium`.
    let current_src = lead_source_key(&l.source).unwrap_or("other");
    let sources = div().w_full().flex().flex_col().gap(px(6.0)).child(hero_label("De dónde llegó", false, p)).child(
        div().flex().flex_wrap().gap(px(6.0)).children(LEAD_SOURCES.iter().map(|&(k, label)| {
            let on = current_src == k;
            let fg_hover = p.fg;
            div()
                .id(ElementId::Name(format!("ld-src-{k}").into()))
                .rounded_full()
                .px(px(12.0))
                .py(px(4.0))
                .text_xs()
                .cursor_pointer()
                .when(on, |el| el.bg(p.accent).font_weight(FontWeight::MEDIUM).text_color(p.accent_fg))
                .when(!on, |el| el.bg(p.surface_secondary).text_color(p.muted).hover(move |s| s.text_color(fg_hover)))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.lead_detail_source(k, cx)))
                .child(label).pressable(None, 999.0, p)
        })),
    );

    let field = |label: &str, st: &Entity<InputState>| hero_text_field(Some(label.to_string().into()), false, None, None, line_input(app, st, p), p).into_any_element();
    let f = &app.lead_form;
    let mut cells: Vec<(AnyElement, bool)> = vec![
        (field("Nombre", &f.name), false),
        (field("Empresa", &f.company), false),
        (field("Correo", &f.email), false),
        (field("Teléfono", &f.phone), false),
        (sources.into_any_element(), true),
        (field(&format!("Valor ({})", if l.currency.is_empty() { "USD" } else { l.currency.as_str() }), &f.value), false),
        (field("Qué le interesa", &f.interest), true),
    ];
    if l.is_open() {
        let prob = l.prob();
        let bounds = app.lead_form.prob_bounds.clone();
        let (b_down, b_move) = (bounds.clone(), bounds.clone());
        let ratio = prob as f32 / 100.0;
        // `Slider`: riel `h-5 rounded-xl bg-default` con bordes de 12 px (el de la izquierda, del relleno)
        // y perilla `bg-accent` de 28 px con su pastilla blanca `24×16 rounded-lg`.
        let track = div()
            .id("ld-prob-track")
            .relative()
            .w_full()
            .h(px(20.0))
            .rounded(px(12.0))
            .bg(p.surface_tertiary)
            .cursor_pointer()
            .child(canvas(move |b, _w, _cx| bounds.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
            .child(div().absolute().left_0().top_0().bottom_0().w(px(12.0)).rounded_l(px(12.0)).bg(p.accent))
            .child(
                div()
                    .absolute()
                    .left(px(12.0))
                    .right(px(12.0))
                    .top_0()
                    .bottom_0()
                    .child(div().absolute().left_0().top_0().bottom_0().w(relative(ratio)).bg(p.accent))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(ratio))
                            .child(
                                div()
                                    .ml(px(-14.0))
                                    .w(px(28.0))
                                    .h_full()
                                    .rounded(px(12.0))
                                    .bg(p.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(div().w(px(24.0)).h(px(16.0)).rounded(px(8.0)).bg(p.accent_fg).shadow(p.switch_thumb_shadow())),
                            ),
                    ),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                if let Some(b) = b_down.get() {
                    let n = slider_value_at(f32::from(ev.position.x), f32::from(b.origin.x), f32::from(b.size.width));
                    this.lead_detail_prob(n, cx);
                }
            }))
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| {
                if ev.pressed_button == Some(MouseButton::Left)
                    && let Some(b) = b_move.get()
                {
                    let n = slider_value_at(f32::from(ev.position.x), f32::from(b.origin.x), f32::from(b.size.width));
                    this.lead_detail_prob(n, cx);
                }
            }));
        let slider = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .child("Probabilidad de cierre")
                    .child(format!("{prob} %")),
            )
            .child(track);
        cells.push((slider.into_any_element(), true));
    }
    cells.push((hero_text_field(Some("Notas".into()), false, None, None, area_input(app, &f.notes, p), p).into_any_element(), true));

    let left = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(div().flex().flex_col().gap(px(8.0)).child(eyebrow("Etapa", p)).child(stages))
        .child(actions)
        .children(next_card)
        .child(form_grid(cells));

    // «Lo hablado»: tipo de anotación, el texto, «Anotar» y la línea de tiempo.
    let kinds = div().flex().flex_wrap().gap(px(6.0)).children(LEAD_ACTIVITIES.iter().map(|&(k, label)| {
        hero_button(ElementId::Name(format!("ld-kind-{k}").into()), label, if d.kind == k { BtnVariant::Primary } else { BtnVariant::Tertiary }, p).on_click(cx.listener(move |this, _ev, _w, cx| {
            if let Some(d) = this.lead_detail.as_mut() {
                d.kind = k;
            }
            cx.notify();
        }))
    }));
    let note_btn = hero_button_ex("ld-anotar", "Anotar", BtnVariant::Secondary, BtnSize::Sm, d.act_empty, false, p);
    let note_btn = if d.act_empty { note_btn } else { note_btn.on_click(cx.listener(|this, _ev, window, cx| this.lead_log_note(window, cx))) };
    let two_cols = vw >= 1024.0;
    let right = div()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .when(two_cols, |el| el.w(px(380.0)).flex_none().border_l_1().border_color(p.border).pl(px(24.0)))
        .child(eyebrow("Lo hablado", p))
        .child(div().flex().flex_col().gap(px(8.0)).child(kinds).child(area_input(app, &f.activity, p)).child(div().flex().child(note_btn)))
        .when(!l.activities.is_empty(), |el| el.child(lead_timeline(l, p)));

    let body = if two_cols { div().flex().items_start().gap(px(24.0)).child(left).child(right) } else { div().flex().flex_col().gap(px(24.0)).child(left).child(right) };

    let (lid_del, lname) = (l.id.clone(), name.clone());
    let footer = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(hero_button_icon("ld-del", IconName::TrashBin, "Eliminar", BtnVariant::DangerSoft, p).on_click(cx.listener(move |this, _ev, _w, cx| {
            this.request_delete(
                crate::ConfirmDelete {
                    table: "crm_leads",
                    ids: vec![lid_del.clone()],
                    heading: format!("¿Eliminar a {lname}?"),
                    message: "Se borra con todo lo anotado. No se puede deshacer.".into(),
                    close_editor: false,
                },
                cx,
            );
        })))
        .child(hero_button_md("ld-done", None, "Listo", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.close_lead_detail(cx))));

    let card_w = (vw - 32.0).min(1040.0);
    let card = div()
        .relative()
        .w(px(card_w))
        .max_h(px((vh - 48.0).max(320.0)))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(24.0))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(header)
        .child(
            scroll_shadow("ld-body-ss", div()
                .id(("ld-body", d.seq as usize))
                .mt(px(8.0))
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .child(div().p(px(3.0)).child(body)), ScrollAxis::Vertical, p.overlay),
        )
        .child(div().mt(px(20.0)).child(footer))
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("ld-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.close_lead_detail(cx)))));

    div()
        .id("lead-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(|this, _ev, _w, cx| {
            if this.lead_detail.as_ref().is_some_and(|d| d.date_open) {
                if let Some(d) = this.lead_detail.as_mut() {
                    d.date_open = false;
                }
                cx.notify();
            } else {
                this.close_lead_detail(cx);
            }
        }))
        .flex()
        .items_center()
        .justify_center()
        .child(animate_modal_enter(ElementId::Name(format!("lead-anim-{}", d.seq).into()), card))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_reasons_match_web_order() {
        assert_eq!(LOST_REASONS[0], "Precio");
        assert_eq!(LOST_REASONS[LOST_REASONS.len() - 1], "Otro");
        assert_eq!(LOST_REASONS.len(), 6);
    }

    #[test]
    fn slider_maps_position_to_steps_of_five() {
        // Riel de 424 px que empieza en x = 100: el recorrido útil va de 112 a 512.
        assert_eq!(slider_value_at(90.0, 100.0, 424.0), 0);
        assert_eq!(slider_value_at(112.0, 100.0, 424.0), 0);
        assert_eq!(slider_value_at(312.0, 100.0, 424.0), 50);
        assert_eq!(slider_value_at(322.0, 100.0, 424.0), 55);
        assert_eq!(slider_value_at(600.0, 100.0, 424.0), 100);
    }

    #[test]
    fn lead_value_text_matches_number_field() {
        assert_eq!(lead_value_text(0.0), "0");
        assert_eq!(lead_value_text(1450.0), "1450");
        assert_eq!(lead_value_text(99.5), "99,5");
        assert_eq!(lead_value_text(12.25), "12,25");
        assert_eq!(forms::parse_amount_es("99,5"), Some(99.5));
    }
}
