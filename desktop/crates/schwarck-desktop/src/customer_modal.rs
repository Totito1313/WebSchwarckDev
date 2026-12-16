//! Modal en dos columnas «Nuevo cliente» / «Editar cliente».
//! Izquierda: Negocio (logo circular, nombre, web, dirección, país, RIF/NIF, moneda preferida, impuesto %).
//! Derecha: Contactos múltiples (contacto principal con insignia, avatar circular, nombre, cargo, correo, teléfono).
//! Mantiene `name`/`email`/`phone` sincronizados con el contacto principal mediante `Customer::sync_primary_contact`.

use crate::{ModalKind, SchwarckApp, forms, shared};
use gpui::{AnyElement, AppContext, Context, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use schwarck_core::editor as ed;
use schwarck_core::models::{Customer, CustomerContact, gen_crm_id};
use schwarck_ui::*;

pub struct ContactDraft {
    pub id: String,
    pub avatar: String,
    pub primary: bool,
    pub expanded: bool,
    pub name: Entity<InputState>,
    pub role: Entity<InputState>,
    pub email: Entity<InputState>,
    pub phone: Entity<InputState>,
}

pub struct CustomerModalState {
    pub editing_id: Option<String>,
    pub logo: String,
    pub company: Entity<InputState>,
    pub website: Entity<InputState>,
    pub address: Entity<InputState>,
    pub country: Entity<InputState>,
    pub tax_id: Entity<InputState>,
    pub currency: String,
    pub currency_open: bool,
    pub default_tax: Entity<InputState>,
    pub contacts: Vec<ContactDraft>,
    pub error: Option<SharedString>,
}

fn new_input(ph: &'static str, initial: &str, window: &mut Window, cx: &mut Context<SchwarckApp>) -> Entity<InputState> {
    let val = initial.to_string();
    let ent = cx.new(|cx| {
        let mut s = InputState::new(window, cx).placeholder(ph);
        if !val.is_empty() {
            s.set_value(val, window, cx);
        }
        s
    });
    cx.subscribe_in(&ent, window, |this: &mut SchwarckApp, _st, ev: &InputEvent, _w, cx| {
        if matches!(ev, InputEvent::Change) {
            if let Some(m) = this.customer_modal.as_mut() {
                m.error = None;
            }
            cx.notify();
        }
    })
    .detach();
    ent
}

fn draft_from_contact(c: &CustomerContact, expanded: bool, window: &mut Window, cx: &mut Context<SchwarckApp>) -> ContactDraft {
    ContactDraft {
        id: if c.id.is_empty() { gen_crm_id("cnt") } else { c.id.clone() },
        avatar: c.avatar.clone(),
        primary: c.primary,
        expanded,
        name: new_input("ej. María García", &c.name, window, cx),
        role: new_input("ej. Directora financiera", &c.role, window, cx),
        email: new_input("maria@empresa.com", &c.email, window, cx),
        phone: new_input("+58 412 …", &c.phone, window, cx),
    }
}

impl CustomerModalState {
    pub fn from_customer(c: Option<&Customer>, window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let base = c.cloned().unwrap_or_default();
        let contacts_src = base.resolved_contacts();
        let contacts: Vec<ContactDraft> = contacts_src
            .iter()
            .enumerate()
            .map(|(i, ct)| draft_from_contact(ct, i == 0, window, cx))
            .collect();
        let tax_txt = base.default_tax_rate.map(forms::amount_text_es).unwrap_or_default();
        let company_val = if !base.company.trim().is_empty() {
            base.company.clone()
        } else if base.contacts.is_empty() {
            base.name.clone()
        } else {
            String::new()
        };
        let company = new_input("Acme Inc.", &company_val, window, cx);
        company.update(cx, |s, cx| s.focus(window, cx));
        Self {
            editing_id: c.map(|x| x.id.clone()),
            logo: base.logo,
            company,
            website: new_input("empresa.com", &base.website, window, cx),
            address: new_input("Calle Principal 123, Ciudad", &base.address, window, cx),
            country: new_input("Venezuela / España", &base.country, window, cx),
            tax_id: new_input("J-12345678-9", &base.tax_id, window, cx),
            currency: base.currency,
            currency_open: false,
            default_tax: new_input("ej. 16", &tax_txt, window, cx),
            contacts,
            error: None,
        }
    }
}

impl SchwarckApp {
    pub fn open_customer_modal(&mut self, editing: Option<&Customer>, window: &mut Window, cx: &mut Context<Self>) {
        self.customer_modal = Some(CustomerModalState::from_customer(editing, window, cx));
        self.editing_customer_id = editing.map(|c| c.id.clone());
        self.active_modal = Some(if editing.is_some() { ModalKind::EditCustomer } else { ModalKind::NewCustomer });
        self.modal_seq += 1;
        cx.notify();
    }

    pub fn customer_modal_add_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = CustomerContact { id: gen_crm_id("cnt"), primary: false, ..Default::default() };
        let draft = draft_from_contact(&empty, true, window, cx);
        if let Some(m) = self.customer_modal.as_mut() {
            for c in &mut m.contacts {
                c.expanded = false;
            }
            m.contacts.push(draft);
        }
        cx.notify();
    }

    pub fn customer_modal_pick_image(&mut self, contact_idx: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let owner_id = self
            .customer_modal
            .as_ref()
            .and_then(|m| m.editing_id.clone())
            .unwrap_or_else(|| "draft".into());
        self.pick_and_stage(
            crate::files::UploadSpec::new("photo").images().owner("crm_customers", owner_id),
            window,
            cx,
            move |this, file, _w, cx| {
                let uri = file.uri();
                if let Some(m) = this.customer_modal.as_mut() {
                    match contact_idx {
                        None => m.logo = uri,
                        Some(i) if i < m.contacts.len() => m.contacts[i].avatar = uri,
                        _ => {}
                    }
                }
                cx.notify();
            },
        );
    }

    pub fn submit_customer_modal(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.customer_modal.as_ref() else { return };
        let company = m.company.read(cx).value().trim().to_string();
        let primary_contact_name = m
            .contacts
            .iter()
            .find(|ct| ct.primary)
            .or_else(|| m.contacts.first())
            .map(|ct| ct.name.read(cx).value().trim().to_string())
            .unwrap_or_default();
        if company.is_empty() && primary_contact_name.is_empty() {
            if let Some(m) = self.customer_modal.as_mut() {
                m.error = Some("Escribe el nombre del negocio o del contacto principal.".into());
            }
            cx.notify();
            return;
        }
        let editing = m.editing_id.is_some();
        let mut c = m
            .editing_id
            .as_ref()
            .and_then(|id| self.snapshot.customers.iter().find(|x| &x.id == id))
            .cloned()
            .unwrap_or_default();
        c.company = company;
        c.logo = m.logo.clone();
        c.website = m.website.read(cx).value().trim().to_string();
        c.address = m.address.read(cx).value().trim().to_string();
        c.country = m.country.read(cx).value().trim().to_string();
        c.tax_id = m.tax_id.read(cx).value().trim().to_string();
        c.currency = m.currency.clone();
        let tax_raw = m.default_tax.read(cx).value().trim().to_string();
        c.default_tax_rate = if tax_raw.is_empty() {
            None
        } else {
            forms::parse_amount_es(&tax_raw).filter(|r| *r >= 0.0 && *r <= 100.0)
        };
        c.contacts = m
            .contacts
            .iter()
            .map(|ct| CustomerContact {
                id: ct.id.clone(),
                name: ct.name.read(cx).value().trim().to_string(),
                role: ct.role.read(cx).value().trim().to_string(),
                email: ct.email.read(cx).value().trim().to_string(),
                phone: ct.phone.read(cx).value().trim().to_string(),
                avatar: ct.avatar.clone(),
                primary: ct.primary,
            })
            .collect();
        c.sync_primary_contact();

        let display_name = if !c.company.is_empty() { c.company.clone() } else { c.name.clone() };
        let after = self.doc_edit.after_form.take();
        let from_home = self.active_section == crate::Section::Resumen || after.is_some();
        let from_wizard = !editing && self.project_wizard.as_ref().is_some_and(|w| w.customer_open);

        let saved = self.db.save_customer(c);
        self.editing_customer_id = None;
        self.customer_modal = None;
        self.close_modal(cx);

        if from_wizard && let Ok(c) = &saved {
            if let Some(w) = self.project_wizard.as_mut() {
                w.customer_id = c.id.clone();
                w.error = None;
            }
            if !c.currency.is_empty() {
                self.form_values.insert("currency", c.currency.clone());
            }
        }
        if !editing && !from_home && !from_wizard && let Ok(c) = &saved {
            self.open_customer(&c.id, cx);
        }
        if after == Some(crate::doc_editor::AfterForm::Customer) && let Ok(c) = &saved {
            self.ed_after_customer(c, cx);
        }
        self.reload(
            if editing {
                "Cliente guardado".to_string()
            } else {
                format!("{display_name} ya está en tus clientes")
            },
            Tone::Success,
            cx,
        );
    }

    pub fn render_customer_modal_card(&self, p: Palette, vh: f32, cx: &mut Context<Self>) -> Div {
        let Some(m) = self.customer_modal.as_ref() else {
            return panel_stack(vec![]);
        };
        let editing = m.editing_id.is_some();
        let field_box = |ent: &Entity<InputState>, invalid: bool| {
            hero_field_group(
                Input::new(ent).appearance(false).w_full().into_any_element(),
                false,
                invalid,
                p,
            )
            .into_any_element()
        };

        // Columna izquierda: Negocio.
        let logo_preview = (!m.logo.is_empty()).then(|| shared::photo_fill(self, &m.logo, gpui::Corners::all(gpui::px(999.0)))).flatten();
        let logo_tile = circular_upload_tile("cust-logo-up", logo_preview, None, "Subir logotipo", p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, w, cx| this.customer_modal_pick_image(None, w, cx)))
            .into_any_element();
        let name_field = labeled_icon_field(
            None,
            "Nombre del negocio",
            true,
            m.error.clone(),
            field_box(&m.company, m.error.is_some()),
            p,
        )
        .into_any_element();

        let default_cur = schwarck_core::work::settings_currency(&self.biz);
        let cur_label = if m.currency.is_empty() {
            format!("Por defecto ({default_cur})")
        } else {
            m.currency.clone()
        };
        let mut cur_col: Vec<AnyElement> = vec![
            hero_field_group(
                select_trigger_row("cust-cur-btn", IconName::CircleDollar, cur_label, false, p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        if let Some(m) = this.customer_modal.as_mut() {
                            m.currency_open = !m.currency_open;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                m.currency_open,
                false,
                p,
            )
            .into_any_element(),
        ];
        if m.currency_open {
            let mut opts: Vec<AnyElement> = vec![
                dropdown_item(
                    "cust-cur-def",
                    Some(if m.currency.is_empty() { IconName::Check } else { IconName::CircleDollar }),
                    format!("Por defecto ({default_cur})"),
                    None,
                    None,
                    false,
                    p,
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    if let Some(m) = this.customer_modal.as_mut() {
                        m.currency.clear();
                        m.currency_open = false;
                    }
                    cx.notify();
                }))
                .into_any_element(),
            ];
            for code in ed::CURRENCY_CODES {
                let code_s = *code;
                let sel = m.currency == code_s;
                opts.push(
                    dropdown_item(
                        ElementId::Name(format!("cust-cur-{code_s}").into()),
                        Some(if sel { IconName::Check } else { IconName::CircleDollar }),
                        code_s,
                        None,
                        None,
                        false,
                        p,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        if let Some(m) = this.customer_modal.as_mut() {
                            m.currency = code_s.to_string();
                            m.currency_open = false;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                );
            }
            cur_col.push(
                popover_surface(
                    ElementId::Name(format!("cust-cur-pop-{}", self.modal_seq).into()),
                    196.0,
                    panel_stack(opts).into_any_element(),
                    p,
                )
                .into_any_element(),
            );
        }

        let left_col = panel_stack(vec![
            modal_section_header(IconName::Briefcase, "Negocio", "Datos de empresa y facturación", None, p).into_any_element(),
            business_hero_row(logo_tile, name_field).into_any_element(),
            labeled_icon_field(Some(IconName::Globe), "Sitio web", false, None, field_box(&m.website, false), p).into_any_element(),
            labeled_icon_field(Some(IconName::MapPin), "Dirección", false, None, field_box(&m.address, false), p).into_any_element(),
            field_pair_row(
                labeled_icon_field(Some(IconName::Globe), "País", false, None, field_box(&m.country, false), p).into_any_element(),
                labeled_icon_field(Some(IconName::Tag), "RIF / NIF / Tax ID", false, None, field_box(&m.tax_id, false), p).into_any_element(),
            )
            .into_any_element(),
            field_pair_row(
                labeled_icon_field(Some(IconName::CircleDollar), "Moneda preferida", false, None, panel_stack(cur_col).into_any_element(), p)
                    .into_any_element(),
                labeled_icon_field(Some(IconName::Sliders), "Impuesto por defecto (%)", false, None, field_box(&m.default_tax, false), p)
                    .into_any_element(),
            )
            .into_any_element(),
        ])
        .into_any_element();

        // Columna derecha: Contactos múltiples.
        let count = m.contacts.len();
        let count_lbl = if count == 1 { "1 contacto".to_string() } else { format!("{count} contactos") };
        let mut right_items: Vec<AnyElement> = vec![
            modal_section_header(
                IconName::Persons,
                "Contactos",
                "Personas con las que trabajas en esta empresa",
                Some(hero_chip_sized(count_lbl, Tone::Default, ChipVariant::Soft, ChipSize::Sm, None, false, p).into_any_element()),
                p,
            )
            .into_any_element(),
        ];

        for (i, ct) in m.contacts.iter().enumerate() {
            let ct_name = ct.name.read(cx).value().trim().to_string();
            let card_title = if !ct_name.is_empty() {
                ct_name.clone()
            } else if ct.primary {
                "Contacto principal".to_string()
            } else {
                format!("Contacto {}", i + 1)
            };
            let initials = ed::initials(&card_title);
            let av_preview = (!ct.avatar.is_empty()).then(|| shared::photo_fill(self, &ct.avatar, gpui::Corners::all(gpui::px(999.0)))).flatten();

            let mut hdr_actions: Vec<AnyElement> = Vec::new();
            if !ct.primary {
                hdr_actions.push(
                    compact_icon_btn(ElementId::Name(format!("ct-prim-{i}").into()), IconName::Star, false, false, p)
                        .tip("Marcar como principal", p)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(m) = this.customer_modal.as_mut() {
                                for (idx, item) in m.contacts.iter_mut().enumerate() {
                                    item.primary = idx == i;
                                }
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
            if count > 1 {
                hdr_actions.push(
                    compact_icon_btn(ElementId::Name(format!("ct-del-{i}").into()), IconName::TrashBin, true, false, p)
                        .tip("Quitar contacto", p)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            if let Some(m) = this.customer_modal.as_mut()
                                && m.contacts.len() > 1
                                && i < m.contacts.len()
                            {
                                let was_primary = m.contacts[i].primary;
                                m.contacts.remove(i);
                                if was_primary && let Some(first) = m.contacts.first_mut() {
                                    first.primary = true;
                                }
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }

            let (hdr, mut frame) = contact_card_shell(
                ElementId::Name(format!("ct-hdr-{i}").into()),
                card_title,
                ct.primary,
                ct.expanded,
                (!hdr_actions.is_empty()).then(|| inline_row(Space::Xs, hdr_actions).into_any_element()),
                None,
                p,
            );
            let hdr = hdr
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if let Some(m) = this.customer_modal.as_mut()
                        && let Some(item) = m.contacts.get_mut(i)
                    {
                        item.expanded = !item.expanded;
                    }
                    cx.notify();
                }));
            frame = frame.child(hdr);
            if ct.expanded {
                let avatar_btn = circular_upload_tile(
                    ElementId::Name(format!("ct-av-{i}").into()),
                    av_preview,
                    Some(SharedString::from(initials)),
                    "Subir foto",
                    p,
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, w, cx| this.customer_modal_pick_image(Some(i), w, cx)))
                .into_any_element();
                frame = frame.child(contact_card_body(
                    vec![
                        avatar_btn,
                        labeled_icon_field(Some(IconName::Person), "Nombre completo", false, None, field_box(&ct.name, false), p).into_any_element(),
                        labeled_icon_field(Some(IconName::Briefcase), "Cargo", false, None, field_box(&ct.role, false), p).into_any_element(),
                        field_pair_row(
                            labeled_icon_field(Some(IconName::Envelope), "Correo", false, None, field_box(&ct.email, false), p).into_any_element(),
                            labeled_icon_field(Some(IconName::Handset), "Teléfono", false, None, field_box(&ct.phone, false), p).into_any_element(),
                        )
                        .into_any_element(),
                    ],
                    p,
                ));
            }
            right_items.push(frame.into_any_element());
        }

        right_items.push(
            dashed_full_button("cust-add-contact", IconName::Plus, "Añadir contacto", p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _ev, w, cx| this.customer_modal_add_contact(w, cx)))
                .into_any_element(),
        );
        let right_col = panel_stack(right_items).into_any_element();

        let footer = inline_row(
            Space::S,
            vec![
                hero_button("cust-cancel", "Cancelar", BtnVariant::Secondary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| {
                        this.customer_modal = None;
                        this.close_modal(cx);
                    }))
                    .into_any_element(),
                hero_button("cust-submit", if editing { "Guardar cliente" } else { "Crear cliente" }, BtnVariant::Primary, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.submit_customer_modal(cx)))
                    .into_any_element(),
            ],
        )
        .into_any_element();

        let close_btn = close_button("cust-x", p)
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.customer_modal = None;
                this.close_modal(cx);
            }))
            .into_any_element();

        customer_split_shell(
            if editing { "Editar cliente" } else { "Nuevo cliente" },
            "Añade una empresa y sus contactos. Puedes editar todo más adelante.",
            close_btn,
            left_col,
            right_col,
            footer,
            (vh - 72.0).max(460.0),
            p,
        )
    }
}
