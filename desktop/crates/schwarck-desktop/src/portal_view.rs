//! Crecer › Portal de clientes 1:1 con `src/ui/negocio/screens/Portal.jsx`: la cabecera con
//! «Abrir el portal» y sus demos, la entrada con la cuenta del estudio y las pestañas Resumen,
//! Portales, Accesos e Identidad. El Resumen trae las cifras, la actividad de 8 semanas, las
//! personas por portal, lo que piden los clientes (convertible en tarea), «Al día con los
//! portales» y el trabajo de hoy para el reporte de cada cliente. Las reglas están en
//! `schwarck_core::portal` y las llamadas a Supabase en `schwarck_core::portal_io`. Desde que la
//! web dejó de mantenerse, aquí también se suben el logo y la imagen del inicio de cada portal
//! (bucket `portal` de Storage, con la sesión del estudio) y nada manda ya al panel web.

use crate::marketing_view::hexc;
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, ClipboardItem, Context, Div, ElementId, Entity, Window, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_core::db::LocalDb;
use schwarck_core::models::{DashboardSnapshot, now_iso, today_iso};
use schwarck_core::portal::{self as pt, Ask, AskKind, Differ, Identity, PortalClient, PortalUser, WorkGroup};
use schwarck_core::portal_io::{self as pio, Summary};
use schwarck_ui::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// `PORTAL_TABS`.
pub const TABS: [(&str, &str); 5] = [("resumen", "Resumen"), ("chat", "Conversaciones"), ("clientes", "Portales"), ("accesos", "Accesos"), ("identidad", "Identidad")];

/// Cómo está la entrada con la cuenta del estudio.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Conn {
    /// Aún no se miró (o se está mirando).
    #[default]
    Checking,
    /// Sin sesión, o con una que no es del estudio: el texto dice cuál.
    Out(String),
    /// Dentro como administrador, con este correo.
    Ready(String),
}

/// Lo que carga Accesos: los portales, sus membresías y todas las cuentas.
pub type AccessData = (Vec<PortalClient>, Vec<Value>, Vec<PortalUser>);

pub struct PortalUi {
    pub tab: &'static str,
    pub conn: Conn,
    /// Un trabajo con la red en marcha (para no lanzar dos veces lo mismo).
    pub loading: bool,
    pub summary: Option<Summary>,
    pub asks: Option<Vec<Ask>>,
    pub asks_error: String,
    /// «Más tarde» en la tarjeta de lo siguiente que piden.
    pub skipped: HashSet<String>,
    pub sync_status: String,
    pub syncing: bool,
    pub differ: Vec<Differ>,
    pub portals: Option<(Vec<PortalClient>, Vec<Value>)>,
    pub portals_error: String,
    /// «Mandar al portal»: el cliente y lo marcado.
    pub sending: Option<(String, HashSet<String>)>,
    pub send_busy: bool,
    /// El menú abierto: «open» (las demos), «filter», «add» o el id de un portal.
    pub menu: Option<String>,
    pub seq: u64,
    /* Accesos */
    pub access: Option<AccessData>,
    pub access_error: String,
    /// «todos», «estudio», «sin» o el id de un portal.
    pub access_filter: String,
    pub search: Entity<InputState>,
    /// La cuenta abierta (su ficha se despliega bajo su fila).
    pub open_user: Option<String>,
    pub add_portal: String,
    pub add_role: &'static str,
    /// La contraseña nueva, para enseñarla una sola vez: (correo, contraseña).
    pub password_shown: Option<(String, String)>,
    pub access_busy: bool,
    /* Identidad */
    /// El portal que se edita, lo que tenía al abrirlo y lo que se va cambiando (sin los textos).
    pub ident_id: String,
    pub ident_orig: Option<Identity>,
    pub ident_draft: Identity,
    /// Los textos que hay que poner en los campos en el próximo dibujo (hace falta la ventana).
    pub ident_fill: Option<Identity>,
    pub ident_saving: bool,
    /// Subiendo el logo (`logo`) o la imagen del inicio (`cover`) del portal que se edita.
    pub ident_uploading: Option<&'static str>,
    /// Las imágenes del bucket `portal` ya bajadas (o recién subidas), por su ruta; `None`: no se
    /// pudo pintar. Las que se están bajando, en `images_pending`.
    pub images: HashMap<String, Option<Arc<gpui::Image>>>,
    pub images_pending: HashSet<String>,
    /* Conversaciones (el chat de la app) */
    pub chat: Option<pio::ChatData>,
    pub chat_error: String,
    /// La conversación abierta: (portal, objetivo, id de lo comentado).
    pub chat_open: Option<(String, String, String)>,
    pub chat_unread_only: bool,
    pub chat_input: Entity<InputState>,
    pub chat_sending: bool,
    /// El menú «Adjuntar» del chat, abierto.
    pub chat_attach: bool,
    /// Se están creando los portales de las marcas que no tienen.
    pub making_brands: bool,
    /// Vaciar el campo del mensaje en el próximo dibujo (hace falta la ventana).
    pub chat_clear: bool,
    pub chat_scroll: gpui::ScrollHandle,
    pub id_name: Entity<InputState>,
    pub id_app: Entity<InputState>,
    pub id_welcome: Entity<TextareaState>,
    /* Permisos */
    pub perms: Option<PermsEdit>,
    /* Nuevo portal y «Datos de acceso» */
    pub new_portal: Option<NewPortal>,
    pub new_user: Option<NewUser>,
    pub claude: Option<ClaudeEdit>,
    pub nu_pass: Entity<InputState>,
    pub creds: Option<Creds>,
    pub np_query: Entity<InputState>,
    pub np_name: Entity<InputState>,
    pub np_other: Entity<InputState>,
    pub np_person: Entity<InputState>,
    pub np_email: Entity<InputState>,
    pub np_welcome: Entity<TextareaState>,
    /// Textos que hay que poner en los campos de «Nuevo portal» en el próximo dibujo.
    pub np_fill: Vec<(NpField, String)>,
}

/// Los campos de «Nuevo portal» que se rellenan solos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpField {
    Query,
    Name,
    Other,
    Person,
    Email,
    Welcome,
    Pass,
}

/// `NewPortalDialog`: lo elegido en cada paso (los textos van en sus campos).
pub struct NewPortal {
    pub step: usize,
    pub crm: String,
    /// La marca de Marketing para la que se crea (un portal por marca), o ninguna.
    pub brand: String,
    /// El sector elegido de `SECTORS` (si no, vale lo escrito en «U otro»).
    pub sector: String,
    pub accent: &'static str,
    pub preset: &'static str,
    pub invite: bool,
    pub role: &'static str,
    pub error: String,
    pub busy: bool,
    pub seq: u64,
}

/// `NewUserDialog`: «Nueva cuenta» (nombre y correo van en `np_person` y `np_email`).
pub struct NewUser {
    /// «client» o «studio».
    pub kind: &'static str,
    /// «auto» (generarla) u «own» (elegirla yo).
    pub pass_mode: &'static str,
    pub role: &'static str,
    pub perms: pt::PermDraft,
    pub portal: String,
    pub busy: bool,
    pub seq: u64,
}

/// `ClaudeDialog`: la dirección del conector de Claude de un portal.
pub struct ClaudeEdit {
    pub client_id: String,
    pub name: String,
    /// `None` mientras se mira; luego, el estado (o `None` dentro si no hay dirección).
    pub status: Option<Option<Value>>,
    /// La dirección recién creada: solo se ve ahora.
    pub url: Option<String>,
    pub error: String,
    pub busy: bool,
    pub seq: u64,
}

/// `CredentialsDialog`: la contraseña, que solo se ve ahora, y el mensaje listo.
pub struct Creds {
    pub name: String,
    pub email: String,
    pub password: String,
    pub portal_name: Option<String>,
    /// Al cerrar, abrir la identidad de este portal (al venir de «Nuevo portal»).
    pub then_ident: Option<String>,
    pub seq: u64,
}

/// `PermsDialog` abierto: de un portal (sin `user_id`) o de una persona en un portal.
pub struct PermsEdit {
    pub client_id: String,
    pub user_id: Option<String>,
    pub title: String,
    /// La fila del portal, para saber qué deja a su gente.
    pub portal_row: Value,
    pub role: &'static str,
    pub draft: pt::PermDraft,
    pub group: usize,
    pub seq: u64,
    pub saving: bool,
    /// Abierto desde «Nueva cuenta»: «Guardar» solo vuelve a ella con lo elegido.
    pub for_new_user: bool,
}

impl PortalUi {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre o correo"));
        let chat_input = cx.new(|cx| InputState::new(window, cx).placeholder("Escribe un mensaje…"));
        // Intro envía; escribir solo repinta.
        cx.subscribe_in(&chat_input, window, |this, _st, ev: &InputEvent, _w, cx| match ev {
            InputEvent::PressEnter { .. } => this.portal_chat_send(cx),
            _ => cx.notify(),
        })
        .detach();
        cx.subscribe_in(&search, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        let id_name = cx.new(|cx| InputState::new(window, cx));
        let id_app = cx.new(|cx| InputState::new(window, cx));
        let id_welcome = cx.new(|cx| TextareaState::new(window, cx).rows(3).placeholder("Aquí verás cada avance de tu proyecto…"));
        for st in [&id_name, &id_app] {
            cx.subscribe_in(st, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        }
        cx.subscribe_in(&id_welcome, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        let np_query = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar…"));
        let np_name = cx.new(|cx| InputState::new(window, cx).placeholder("Café Aroma"));
        let np_other = cx.new(|cx| InputState::new(window, cx).placeholder("U otro: panadería artesanal…"));
        let np_person = cx.new(|cx| InputState::new(window, cx).placeholder("Laura Méndez"));
        let np_email = cx.new(|cx| InputState::new(window, cx).placeholder("correo@cliente.com"));
        let nu_pass = cx.new(|cx| InputState::new(window, cx).placeholder("Mínimo 8 caracteres"));
        cx.subscribe_in(&nu_pass, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        let np_welcome = cx.new(|cx| TextareaState::new(window, cx).rows(3).placeholder("Sale arriba en el inicio de su app."));
        for st in [&np_query, &np_name, &np_person, &np_email] {
            cx.subscribe_in(st, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        }
        // Escribir otro sector quita el elegido de la lista.
        cx.subscribe_in(&np_other, window, |this, st, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change)
                && !st.read(cx).value().trim().is_empty()
                && let Some(n) = this.portal.new_portal.as_mut()
            {
                n.sector.clear();
            }
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&np_welcome, window, |_this, _st, _ev: &InputEvent, _w, cx| cx.notify()).detach();
        Self {
            tab: "resumen",
            conn: Conn::default(),
            loading: false,
            summary: None,
            asks: None,
            asks_error: String::new(),
            skipped: HashSet::new(),
            sync_status: String::new(),
            syncing: false,
            differ: Vec::new(),
            portals: None,
            portals_error: String::new(),
            sending: None,
            send_busy: false,
            menu: None,
            seq: 0,
            access: None,
            access_error: String::new(),
            access_filter: "todos".into(),
            search,
            open_user: None,
            add_portal: String::new(),
            add_role: "member",
            password_shown: None,
            access_busy: false,
            ident_id: String::new(),
            ident_orig: None,
            ident_draft: Identity::default(),
            ident_fill: None,
            ident_saving: false,
            ident_uploading: None,
            images: HashMap::new(),
            images_pending: HashSet::new(),
            chat: None,
            chat_error: String::new(),
            chat_open: None,
            chat_unread_only: false,
            chat_input,
            chat_sending: false,
            chat_attach: false,
            making_brands: false,
            chat_clear: false,
            chat_scroll: gpui::ScrollHandle::new(),
            id_name,
            id_app,
            id_welcome,
            perms: None,
            new_portal: None,
            new_user: None,
            claude: None,
            nu_pass,
            creds: None,
            np_query,
            np_name,
            np_other,
            np_person,
            np_email,
            np_welcome,
            np_fill: Vec::new(),
        }
    }
}


/* ── Permisos (`PermsDialog`) ──────────────────────────────────────────── */

impl SchwarckApp {
    /// Abre «Permisos» de un portal o, con `user_id`, los de esa persona en ese portal.
    pub fn portal_open_perms(&mut self, client_id: &str, user_id: Option<&str>, cx: &mut Context<Self>) {
        let ui = &self.portal;
        let client = ui
            .portals
            .as_ref()
            .and_then(|(c, _)| c.iter().find(|x| x.id == client_id))
            .or_else(|| ui.access.as_ref().and_then(|(c, _, _)| c.iter().find(|x| x.id == client_id)))
            .cloned();
        let Some(client) = client else { return };
        let (title, role, draft) = match user_id {
            None => (format!("Permisos de {}", client.name), "member", pt::perms_draft(&client.row)),
            Some(uid) => {
                let Some((_, members, users)) = ui.access.as_ref() else { return };
                let Some(m) = members.iter().find(|m| pt::str_of(m, "client_id") == client_id && pt::str_of(m, "user_id") == uid) else { return };
                let who = users.iter().find(|u| u.id == uid).map(|u| u.label().to_string()).unwrap_or_else(|| pt::str_of(m, "email").to_string());
                let role = pt::ROLES.iter().map(|r| r.0).find(|k| *k == pt::str_of(m, "role")).unwrap_or("member");
                (format!("{who} en {}", client.name), role, pt::perms_draft(m))
            }
        };
        self.portal.menu = None;
        self.modal_seq += 1;
        self.portal.perms = Some(PermsEdit {
            client_id: client.id.clone(),
            user_id: user_id.map(str::to_string),
            title,
            portal_row: client.row.clone(),
            role,
            draft,
            group: 0,
            seq: self.modal_seq,
            saving: false,
            for_new_user: false,
        });
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalPerms);
        cx.notify();
    }

    pub fn portal_close_perms(&mut self, cx: &mut Context<Self>) {
        let back = self.portal.perms.take().is_some_and(|e| e.for_new_user);
        if back && self.portal.new_user.is_some() {
            self.active_modal = Some(ModalKind::PortalNewUser);
            cx.notify();
            return;
        }
        self.close_modal(cx);
    }

    fn portal_perms_edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut PermsEdit)) {
        if let Some(e) = self.portal.perms.as_mut()
            && !e.saving
        {
            f(e);
            cx.notify();
        }
    }

    pub fn portal_perm_set(&mut self, k: &'static str, on: bool, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| {
            e.draft.insert(k.into(), on);
        });
    }

    /// «Todo» / «Nada» del grupo abierto.
    pub fn portal_perm_group_all(&mut self, on: bool, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| {
            if let Some((_, list)) = pt::PERMS.get(e.group) {
                for (k, _, _) in list.iter() {
                    e.draft.insert((*k).into(), on);
                }
            }
        });
    }

    pub fn portal_perm_group(&mut self, i: usize, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| e.group = i);
    }

    pub fn portal_perm_preset(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| e.draft = pt::preset_draft(id));
    }

    pub fn portal_perm_role(&mut self, role: &'static str, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| e.role = role);
    }

    /// «Quitar sus excepciones» / «Volver a lo de siempre».
    pub fn portal_perm_reset(&mut self, cx: &mut Context<Self>) {
        self.portal_perms_edit(cx, |e| e.draft.clear());
    }

    /// «Guardar»: `portal_clients` o `portal_members`, y se vuelve a cargar lo que se ve.
    pub fn portal_perm_save(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.portal.perms.as_mut() else { return };
        if e.saving {
            return;
        }
        if e.for_new_user {
            let (draft, role) = (e.draft.clone(), e.role);
            if let Some(n) = self.portal.new_user.as_mut() {
                n.perms = draft;
                n.role = role;
            }
            self.portal_close_perms(cx);
            return;
        }
        e.saving = true;
        let (cid, uid, draft, role) = (e.client_id.clone(), e.user_id.clone(), e.draft.clone(), e.role);
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                match uid {
                    None => block(pio::save_portal_perms(&c, &cid, &draft)),
                    Some(uid) => block(pio::save_member_perms(&c, &cid, &uid, &draft, role)),
                }
            },
            |this, r, cx| match r {
                Ok(()) => {
                    this.portal_close_perms(cx);
                    this.push_toast("Permisos guardados", Tone::Success, cx);
                    this.portal_load_portals(cx);
                    if this.portal.access.is_some() {
                        this.portal_load_access(cx);
                    }
                }
                Err(e) => {
                    if let Some(x) = this.portal.perms.as_mut() {
                        x.saving = false;
                    }
                    this.push_toast(e, Tone::Danger, cx);
                }
            },
        );
    }
}

/// `PermsDialog`: atajos (del portal), rol (de una persona), la cuenta de lo permitido, un grupo
/// cada vez con su `n/total`, «Todo» / «Nada», un interruptor por permiso y «Guardar».
pub fn render_perms_dialog(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let backdrop = div()
        .id("pt-perms-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_perms(cx)))
        .flex()
        .items_center()
        .justify_center();
    let Some(e) = app.portal.perms.as_ref() else { return backdrop };
    let member = e.user_id.as_ref().map(|_| e.role);
    let all = pt::all_perm_keys();
    let on = all.iter().filter(|k| pt::draft_allows(&e.draft, member, &e.portal_row, k)).count();

    let mut body = div().flex().flex_col().gap(px(16.0));
    if member.is_some() {
        let seg: Vec<AnyElement> = pt::ROLES
            .iter()
            .map(|&(k, l, _)| {
                toggle_group_item(ElementId::Name(format!("pt-pr-role-{k}").into()), None, Some(l.into()), k == e.role, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_perm_role(k, cx)))
                    .into_any_element()
            })
            .collect();
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Rol"))
                .child(toggle_button_group(seg, p)),
        );
    }
    body = body.child(div().text_sm().text_color(p.muted).child(if member.is_some() {
        "Lo marcado como «excepción» es solo para esta persona; lo demás sigue a su rol y a lo que permite su portal."
    } else {
        "Lo que su gente puede ver y hacer. A cada persona le puedes poner excepciones en Accesos. La base lo aplica: no es solo esconderlo en la app."
    }));
    if member.is_none() {
        let presets = pt::PERM_PRESETS.iter().map(|&(id, label, text)| {
            let active = pt::same_draft(&e.draft, &pt::preset_draft(id));
            div()
                .id(ElementId::Name(format!("pt-pr-pre-{id}").into()))
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .rounded(px(16.0))
                .p(px(12.0))
                .cursor_pointer()
                .when(active, |d| d.bg(p.accent_soft).border_2().border_color(p.accent))
                .when(!active, |d| d.bg(p.surface_secondary).hover(move |s| s.bg(p.surface_tertiary)))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label))
                .child(div().text_xs().text_color(p.muted).child(text))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_perm_preset(id, cx))).pressable(None, 16.0, p)
        });
        body = body.child(div().flex().gap(px(8.0)).children(presets));
    }
    body = body.child(
        div()
            .flex()
            .items_baseline()
            .gap(px(4.0))
            .text_sm()
            .child(div().font_weight(FontWeight::BOLD).text_color(p.fg).child(on.to_string()))
            .child(div().text_color(p.muted).child(format!("de {} permitidos", all.len()))),
    );

    let tabs: Vec<AnyElement> = pt::PERMS
        .iter()
        .enumerate()
        .map(|(i, (title, list))| {
            let n = list.iter().filter(|x| pt::draft_allows(&e.draft, member, &e.portal_row, x.0)).count();
            tab_item(ElementId::Name(format!("pt-pr-tab-{i}").into()), None, format!("{title}  {n}/{}", list.len()), i == e.group, TabsVariant::Underline, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_perm_group(i, cx)))
                .into_any_element()
        })
        .collect();
    body = body.child(sliding_tabs(&app.tabs_reg, "pt-perms-tabs", e.group, TabsVariant::Underline, tabs, p));

    let (_, list) = pt::PERMS[e.group.min(pt::PERMS.len() - 1)];
    let switches: Vec<AnyElement> = list
        .iter()
        .map(|&(k, label, sub)| {
            let value = pt::draft_allows(&e.draft, member, &e.portal_row, k);
            let note: String = match member {
                Some(role) => pt::member_perm_note(&e.draft, role, &e.portal_row, k, sub),
                None => sub.into(),
            };
            div()
                .w(px(300.0))
                .child(
                    switch_field(ElementId::Name(format!("pt-pr-{k}").into()), label, Some(note.into()), value, SwitchSize::Sm, SwitchIcons::default(), e.seq, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_perm_set(k, !value, cx))),
                )
                .into_any_element()
        })
        .collect();
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(4.0))
                    .child(button("pt-pr-all", "Todo", BtnVariant::Ghost, BtnSize::Sm, None, None, false, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_perm_group_all(true, cx))))
                    .child(button("pt-pr-none", "Nada", BtnVariant::Ghost, BtnSize::Sm, None, None, false, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_perm_group_all(false, cx)))),
            )
            .child(div().flex().flex_wrap().gap_x(px(24.0)).gap_y(px(16.0)).rounded(px(16.0)).bg(p.surface_secondary).p(px(16.0)).children(switches)),
    );
    if !e.draft.is_empty() {
        body = body.child(
            div().child(
                button("pt-pr-reset", if member.is_some() { "Quitar sus excepciones" } else { "Volver a lo de siempre" }, BtnVariant::Ghost, BtnSize::Sm, Some(IconName::ArrowRotateLeft), None, false, false, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.portal_perm_reset(cx))),
            ),
        );
    }

    let footer = div()
        .mt(px(20.0))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .child(hero_button("pt-pr-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_perms(cx))))
        .child(
            button("pt-pr-save", "Guardar", BtnVariant::Primary, BtnSize::Sm, None, None, e.saving, e.saving, p)
                .when(!e.saving, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_perm_save(cx)))),
        );

    let card = div()
        .relative()
        .w(px(720.0))
        .max_h(px((vh - 48.0).max(320.0)))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(24.0))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(div().pr(px(32.0)).text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(e.title.clone()))
        .child(scroll_shadow("pt-pr-ss", div().id("pt-pr-body").mt(px(16.0)).flex_1().min_h(px(0.0)).overflow_y_scroll().child(body), ScrollAxis::Vertical, p.overlay))
        .child(footer)
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button("pt-pr-x", p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_perms(cx)))));
    backdrop.child(animate_modal_enter(ElementId::Name(format!("pt-pr-anim-{}", e.seq).into()), card))
}


/* ── Nuevo portal (`NewPortalDialog`) y «Datos de acceso» (`CredentialsDialog`) ── */

impl SchwarckApp {
    fn np_text(&self, st: &Entity<InputState>, cx: &gpui::App) -> String {
        st.read(cx).value().trim().to_string()
    }

    pub fn portal_open_new(&mut self, cx: &mut Context<Self>) {
        self.portal.menu = None;
        self.modal_seq += 1;
        self.portal.new_portal = Some(NewPortal {
            step: 0,
            crm: String::new(),
            brand: String::new(),
            sector: String::new(),
            accent: pt::COLORS[0],
            preset: "base",
            invite: true,
            role: "owner",
            error: String::new(),
            busy: false,
            seq: self.modal_seq,
        });
        self.portal.np_fill = [NpField::Query, NpField::Name, NpField::Other, NpField::Person, NpField::Email, NpField::Welcome].into_iter().map(|f| (f, String::new())).collect();
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalNew);
        cx.notify();
    }

    /// «Crear portal» de una marca: el asistente con la marca elegida y su nombre puesto.
    pub fn portal_new_for_brand(&mut self, brand_id: &str, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active_section != crate::Section::Portal {
            self.go_section(crate::Section::Portal, cx);
        }
        self.portal_open_new(cx);
        let name = self.snapshot.brands.iter().find(|b| b.id == brand_id).map(|b| b.name.clone()).unwrap_or_default();
        if let Some(n) = self.portal.new_portal.as_mut() {
            n.brand = brand_id.to_string();
        }
        if !name.is_empty() {
            self.portal.np_fill.push((NpField::Name, name));
        }
        cx.notify();
    }

    pub fn portal_close_new(&mut self, cx: &mut Context<Self>) {
        self.portal.new_portal = None;
        self.close_modal(cx);
    }

    fn np_edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut NewPortal)) {
        if let Some(n) = self.portal.new_portal.as_mut()
            && !n.busy
        {
            f(n);
            cx.notify();
        }
    }

    /// `pick`: enlazar con un cliente de Negocio (o con ninguno) y tomar su nombre y su correo.
    pub fn portal_np_pick(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let c = id.as_ref().and_then(|id| self.snapshot.customers.iter().find(|c| &c.id == id)).cloned();
        if let Some(c) = &c {
            let name = if c.company.trim().is_empty() { c.name.clone() } else { c.company.clone() };
            self.portal.np_fill.push((NpField::Name, name));
            if self.np_text(&self.portal.np_email, cx).is_empty() && !c.email.is_empty() {
                self.portal.np_fill.push((NpField::Email, c.email.clone()));
            }
            if self.np_text(&self.portal.np_person, cx).is_empty() && !c.name.is_empty() {
                self.portal.np_fill.push((NpField::Person, c.name.clone()));
            }
        }
        self.np_edit(cx, |n| n.crm = id.unwrap_or_default());
    }

    pub fn portal_np_sector(&mut self, x: &'static str, cx: &mut Context<Self>) {
        let mut cleared = false;
        self.np_edit(cx, |n| {
            n.sector = if n.sector == x { String::new() } else { x.to_string() };
            cleared = true;
        });
        if cleared {
            self.portal.np_fill.push((NpField::Other, String::new()));
        }
    }

    pub fn portal_np_set(&mut self, f: impl FnOnce(&mut NewPortal), cx: &mut Context<Self>) {
        self.np_edit(cx, f);
    }

    pub fn portal_np_welcome(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let name = self.np_text(&self.portal.np_name, cx);
        let n = if name.is_empty() { "equipo".to_string() } else { name };
        self.portal.np_fill.push((NpField::Welcome, pt::welcome_text(kind, &n)));
        cx.notify();
    }

    /// El sector que vale: el elegido o lo escrito en «U otro».
    fn np_industry(&self, cx: &gpui::App) -> String {
        match self.portal.new_portal.as_ref() {
            Some(n) if !n.sector.is_empty() => n.sector.clone(),
            _ => self.np_text(&self.portal.np_other, cx),
        }
    }

    /// `check(i)`: lo que falta en un paso.
    fn np_check(&self, i: usize, cx: &gpui::App) -> String {
        let Some(n) = self.portal.new_portal.as_ref() else { return String::new() };
        if i == 0 && self.np_text(&self.portal.np_name, cx).is_empty() {
            return "Ponle el nombre que verá el cliente.".into();
        }
        let email = self.np_text(&self.portal.np_email, cx);
        if i == 3 && n.invite && !email.is_empty() && !pt::valid_email(&email) {
            return "Ese correo no parece válido.".into();
        }
        String::new()
    }

    /// `goTo`: avanzar se para en el primer paso con algo que falta.
    pub fn portal_np_go(&mut self, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.portal.new_portal.as_ref().map(|n| n.step) else { return };
        for i in from..to {
            let msg = self.np_check(i, cx);
            if !msg.is_empty() {
                self.np_edit(cx, |n| {
                    n.step = i;
                    n.error = msg;
                });
                return;
            }
        }
        self.np_edit(cx, |n| {
            n.error.clear();
            n.step = to.min(pt::NEW_STEPS.len() - 1);
        });
    }

    /// «Siguiente» o, en el último paso, «Crear portal».
    pub fn portal_np_submit(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.portal.new_portal.as_ref().map(|n| n.step) else { return };
        if step + 1 < pt::NEW_STEPS.len() {
            self.portal_np_go(step + 1, cx);
            return;
        }
        for i in 0..pt::NEW_STEPS.len() {
            let msg = self.np_check(i, cx);
            if !msg.is_empty() {
                self.np_edit(cx, |n| {
                    n.step = i;
                    n.error = msg;
                });
                return;
            }
        }
        let Some(n) = self.portal.new_portal.as_mut() else { return };
        if n.busy {
            return;
        }
        n.busy = true;
        n.error.clear();
        let (accent, preset, invite, role, crm, brand) = (n.accent, n.preset, n.invite, n.role, n.crm.clone(), n.brand.clone());
        let name = self.np_text(&self.portal.np_name, cx);
        let welcome = self.portal.np_welcome.read(cx).value().trim().to_string();
        let industry = self.np_industry(cx);
        let (person, email) = (self.np_text(&self.portal.np_person, cx), self.np_text(&self.portal.np_email, cx));
        let mut row = pt::new_portal_row(&name, &crm, accent, &welcome, &industry, preset);
        if !brand.is_empty() {
            row["crm_brand_id"] = serde_json::json!(brand);
        }
        cx.notify();
        type Made = (Value, Option<Result<Value, String>>, Result<(Vec<PortalClient>, Vec<Value>), String>);
        self.portal_job(
            cx,
            move |db, _| -> Result<Made, String> {
                let c = conn_of(&db)?;
                let made = block(pio::create_portal(&c, &row))?;
                let id = pt::str_of(&made, "id").to_string();
                let invited = (invite && !email.is_empty()).then(|| {
                    let body = serde_json::json!({"email": email, "name": person, "portals": [{"client_id": id, "role": role, "perms": {}}]});
                    block(pio::create_user(&c, body))
                });
                let portals = block(pio::load_portals(&c));
                Ok((made, invited, portals))
            },
            |this, r, cx| match r {
                Ok((made, invited, portals)) => {
                    let (id, name) = (pt::str_of(&made, "id").to_string(), pt::str_of(&made, "name").to_string());
                    this.portal.new_portal = None;
                    this.close_modal(cx);
                    this.push_toast(format!("Portal de {name} creado"), Tone::Success, cx);
                    this.portal_set_portals(portals, cx);
                    let mut creds = None;
                    match invited {
                        Some(Err(e)) => this.push_toast(format!("El portal se creó, pero no la cuenta: {e}"), Tone::Warning, cx),
                        Some(Ok(v)) => {
                            let pass = pt::str_of(&v, "password").to_string();
                            let u = v.get("user").cloned().unwrap_or(Value::Null);
                            if pass.is_empty() {
                                this.push_toast(format!("{} ya tenía cuenta: entra con su contraseña de siempre", pt::str_of(&u, "email")), Tone::Default, cx);
                            } else {
                                creds = Some((pt::str_of(&u, "name").to_string(), pt::str_of(&u, "email").to_string(), pass));
                            }
                        }
                        None => {}
                    }
                    match creds {
                        Some((uname, uemail, pass)) => this.portal_show_creds(uname, uemail, pass, Some(name), Some(id), cx),
                        None => this.portal_to_identity(&id, cx),
                    }
                }
                Err(e) => {
                    if let Some(n) = this.portal.new_portal.as_mut() {
                        n.busy = false;
                        n.error = e;
                    }
                }
            },
        );
    }

    /// `go('#/portal/identidad/<id>')`.
    pub(crate) fn portal_to_identity(&mut self, id: &str, cx: &mut Context<Self>) {
        self.portal.tab = "identidad";
        self.portal.menu = None;
        self.portal_ident_go(id, cx);
    }

    /// «Identidad» en la tarjeta de un portal: abre la suya (con cambios sin guardar, pregunta).
    pub fn portal_open_identity(&mut self, id: &str, cx: &mut Context<Self>) {
        self.portal.tab = "identidad";
        self.portal.menu = None;
        self.portal_ident_pick(id, cx);
    }

    pub fn portal_show_creds(&mut self, name: String, email: String, password: String, portal_name: Option<String>, then_ident: Option<String>, cx: &mut Context<Self>) {
        self.modal_seq += 1;
        self.portal.creds = Some(Creds { name, email, password, portal_name, then_ident, seq: self.modal_seq });
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalCreds);
        cx.notify();
    }

    pub fn portal_close_creds(&mut self, cx: &mut Context<Self>) {
        let then = self.portal.creds.take().and_then(|c| c.then_ident);
        self.close_modal(cx);
        if let Some(id) = then {
            self.portal_to_identity(&id, cx);
        }
    }

    pub fn portal_copy_creds(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = self.portal.creds.as_ref() {
            let text = pt::credentials_text(&c.name, &c.email, &c.password, c.portal_name.as_deref());
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.push_toast("Mensaje copiado", Tone::Success, cx);
        }
        self.portal_close_creds(cx);
    }
}

/// La ventana de una de estas pantallas: fondo, tarjeta con título, cuerpo con scroll y pie.
pub(crate) fn dialog_shell(
    id: &str,
    title: String,
    width: f32,
    vh: f32,
    seq: u64,
    body: Div,
    footer: Div,
    on_close: fn(&mut SchwarckApp, &mut Context<SchwarckApp>),
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> gpui::Stateful<Div> {
    let card = div()
        .relative()
        .w(px(width))
        .max_h(px((vh - 48.0).max(320.0)))
        .rounded(px(24.0))
        .bg(p.overlay)
        .shadow(p.overlay_shadow())
        .p(px(24.0))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .child(div().pr(px(32.0)).text_base().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title))
        .child(scroll_shadow("pt-body-ss", div().id(ElementId::Name(format!("{id}-body").into())).mt(px(16.0)).flex_1().min_h(px(0.0)).overflow_y_scroll().child(body), ScrollAxis::Vertical, p.overlay))
        .child(footer.mt(px(20.0)))
        .child(div().absolute().top(px(16.0)).right(px(16.0)).child(close_button(ElementId::Name(format!("{id}-x").into()), p).on_click(cx.listener(move |this, _ev, _w, cx| on_close(this, cx)))));
    div()
        .id(ElementId::Name(format!("{id}-backdrop").into()))
        .absolute()
        .inset_0()
        .bg(p.backdrop)
        .on_click(cx.listener(move |this, _ev, _w, cx| on_close(this, cx)))
        .flex()
        .items_center()
        .justify_center()
        .child(animate_modal_enter(ElementId::Name(format!("{id}-anim-{seq}").into()), card))
}

/// Una opción en tarjeta (`aria-pressed`): resaltada con el anillo del acento si está elegida.
fn pick_card(id: String, active: bool, p: Palette) -> gpui::Stateful<Div> {
    div()
        .id(ElementId::Name(id.into()))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .rounded(px(16.0))
        .p(px(12.0))
        .cursor_pointer()
        .when(active, |d| d.bg(p.accent_soft).border_2().border_color(p.accent))
        .when(!active, |d| d.bg(p.surface_secondary).hover(move |s| s.bg(p.surface_tertiary)))
        .ripple(ripple_color(p), 16.0)
}

/// `NewPortalDialog`: cinco pasos con su `Stepper`, «Atrás», «Siguiente» y «Crear portal».
pub fn render_new_portal(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let ui = &app.portal;
    let Some(n) = ui.new_portal.as_ref() else {
        return div().id("pt-np-none");
    };
    let steps: Vec<(&str, &str)> = pt::NEW_STEPS.iter().map(|s| (*s, "")).collect();
    let stepper = div()
        .id("pt-np-steps")
        .child(hero_stepper_horizontal(&steps, n.step, p))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
    let name = ui.np_name.read(cx).value().trim().to_string();
    let mut body = div().flex().flex_col().gap(px(20.0)).min_h(px(320.0)).child(stepper);
    let label = |t: &str| div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(t.to_string());
    match n.step {
        0 => {
            let q = ui.np_query.read(cx).value().trim().to_lowercase();
            let mut customers: Vec<_> = app.snapshot.customers.iter().collect();
            customers.sort_by_key(|c| c.name.to_lowercase());
            let shown = customers.into_iter().filter(|c| q.is_empty() || format!("{} {}", c.name, c.company).to_lowercase().contains(&q)).take(30);
            let search = div().w(px(240.0)).child(hero_search_field(
                Input::new(&ui.np_query).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element(),
                None,
                app.focused_input == Some(ui.np_query.entity_id()),
                p,
            ));
            let mut grid = div().flex().flex_wrap().gap(px(8.0)).child(
                pick_card("pt-np-none".into(), n.crm.is_empty(), p)
                    .w(px(212.0))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Sin enlazar"))
                    .child(div().text_xs().text_color(p.muted).child("Un portal suelto"))
                    .on_click(cx.listener(|this, _ev, _w, cx| this.portal_np_pick(None, cx))),
            );
            for c in shown {
                let id = c.id.clone();
                grid = grid.child(
                    pick_card(format!("pt-np-c-{}", c.id), n.crm == c.id, p)
                        .w(px(212.0))
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(avatar_initials(&c.name, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.0))
                                .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(c.name.clone()))
                                .child(div().truncate().text_xs().text_color(p.muted).child(if c.company.is_empty() { "Cliente".to_string() } else { c.company.clone() })),
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_pick(Some(id.clone()), cx))),
                );
            }
            // La marca: un portal por marca, así cada persona entra solo en el de las suyas.
            let mut brands_row = div().flex().flex_wrap().gap(px(8.0)).child(
                pick_card("pt-np-b-none".into(), n.brand.is_empty(), p)
                    .w(px(160.0))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Sin marca"))
                    .child(div().text_xs().text_color(p.muted).child("Un portal general"))
                    .on_click(cx.listener(|this, _ev, _w, cx| this.np_edit(cx, |n| n.brand.clear()))),
            );
            for b in schwarck_core::marketing::sorted_brands(&app.snapshot.brands) {
                let (bid, bname) = (b.id.clone(), b.name.clone());
                brands_row = brands_row.child(
                    pick_card(format!("pt-np-b-{}", b.id), n.brand == b.id, p)
                        .w(px(160.0))
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(crate::marketing_view::brand_mark(Some(b), 24.0, 6.0))
                        .child(div().min_w(px(0.0)).truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(b.name.clone()))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            let id = bid.clone();
                            this.np_edit(cx, move |n| n.brand = id);
                            if this.np_text(&this.portal.np_name, cx).is_empty() {
                                this.portal.np_fill.push((NpField::Name, bname.clone()));
                            }
                        })),
                );
            }
            body = body
                .child(div().flex().flex_col().gap(px(8.0)).child(label("¿Para qué marca?")).child(brands_row).child(div().text_xs().text_color(p.muted).child("Un portal por marca: quien trabaja solo para una marca entra solo en el suyo. Se da en Accesos.")))
                .child(div().flex().flex_wrap().items_center().justify_between().gap(px(8.0)).child(label("¿De qué cliente de Negocio es?")).child(search))
                .child(grid)
                .child(div().text_xs().text_color(p.muted).child("Enlazado, desde Negocio le llegan solos sus proyectos, sus documentos y el trabajo de cada día."))
                .child(text_field(app, "Nombre que ve el cliente", None, &ui.np_name, p));
        }
        1 => {
            let industry = if n.sector.is_empty() { ui.np_other.read(cx).value().trim().to_string() } else { n.sector.clone() };
            let mut chips = div().flex().flex_wrap().gap(px(6.0));
            for x in pt::SECTORS {
                let on = n.sector == x;
                chips = chips.child(
                    div()
                        .id(ElementId::Name(format!("pt-np-s-{x}").into()))
                        .rounded_full()
                        .px(px(12.0))
                        .py(px(4.0))
                        .text_xs()
                        .cursor_pointer()
                        .when(on, |d| d.bg(p.fg).text_color(p.bg))
                        .when(!on, |d| d.bg(p.surface_secondary).text_color(p.muted).hover(move |s| s.text_color(p.fg)))
                        .child(x)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_sector(x, cx))).pressable(None, 999.0, p),
                );
            }
            let other = hero_field_group(
                Input::new(&ui.np_other).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(),
                app.focused_input == Some(ui.np_other.entity_id()),
                false,
                p,
            );
            let mut sw = div().flex().flex_wrap().items_center().gap(px(8.0));
            for c in pt::COLORS {
                let on = c.eq_ignore_ascii_case(n.accent);
                sw = sw.child(
                    div()
                        .id(ElementId::Name(format!("pt-np-sw-{c}").into()))
                        .size(px(32.0))
                        .rounded_full()
                        .bg(hexc(c))
                        .cursor_pointer()
                        .when(on, |d| d.border_2().border_color(p.fg))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_set(|n| n.accent = c, cx))).pressable(None, 999.0, p),
                );
            }
            let accent = hexc(n.accent);
            let preview = div()
                .w(px(220.0))
                .flex_none()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(28.0))
                .bg(p.surface_secondary)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(8.0))
                        .p(px(16.0))
                        .bg(accent)
                        .text_color(gpui::white())
                        .child(div().size(px(40.0)).rounded_token(Radius::Control).bg(Palette::white().opacity(0.2)).flex().items_center().justify_center().text_sm().font_weight(FontWeight::BOLD).child(pt::initials(&name)))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(if name.is_empty() { "Su negocio".to_string() } else { name.clone() }))
                        .child(div().text_xs().opacity(0.8).child(if industry.is_empty() { "Su sector".to_string() } else { industry })),
                )
                .child(div().flex().flex_col().gap(px(8.0)).p(px(12.0)).children(["Cronología", "Calendario", "Peticiones"].map(|x| div().rounded(px(12.0)).bg(p.surface).px(px(12.0)).py(px(8.0)).text_xs().text_color(p.fg).child(x))));
            body = body.child(
                div()
                    .flex()
                    .gap(px(20.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .child(div().flex().flex_col().gap(px(6.0)).child(label("¿A qué se dedica?")).child(chips).child(other))
                            .child(div().flex().flex_col().gap(px(6.0)).child(label("Su color")).child(sw)),
                    )
                    .child(preview),
            );
        }
        2 => {
            let mut grid = div().flex().flex_wrap().gap(px(8.0));
            for (id, l, t) in pt::PERM_PRESETS {
                grid = grid.child(
                    pick_card(format!("pt-np-p-{id}"), n.preset == id, p)
                        .w(px(320.0))
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(l))
                        .child(div().text_xs().text_color(p.muted).child(t))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_set(|n| n.preset = id, cx))),
                );
            }
            body = body
                .child(label("¿Qué podrá hacer su gente?"))
                .child(grid)
                .child(div().text_xs().text_color(p.muted).child("Luego lo afinas en Permisos, y a cada persona le pones excepciones en Accesos."));
        }
        3 => {
            let invite = n.invite;
            body = body.child(
                switch_field("pt-np-invite", "Darle acceso a alguien ya", Some("Se crea su cuenta con una contraseña segura y te damos el mensaje listo para mandar.".into()), invite, SwitchSize::Md, SwitchIcons::default(), n.seq, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_set(|n| n.invite = !invite, cx))),
            );
            if invite {
                let roles: Vec<AnyElement> = pt::ROLES
                    .iter()
                    .map(|&(k, l, _)| {
                        toggle_group_item(ElementId::Name(format!("pt-np-r-{k}").into()), None, Some(l.into()), k == n.role, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_set(|n| n.role = k, cx)))
                            .into_any_element()
                    })
                    .collect();
                let desc = pt::ROLES.iter().find(|r| r.0 == n.role).map_or("", |r| r.2);
                body = body
                    .child(
                        div()
                            .flex()
                            .gap(px(16.0))
                            .child(div().flex_1().child(text_field(app, "Nombre", None, &ui.np_person, p)))
                            .child(div().flex_1().child(text_field(app, "Correo", None, &ui.np_email, p))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(label("Rol"))
                            .child(div().flex().child(toggle_button_group(roles, p)))
                            .child(div().text_xs().text_color(p.muted).child(desc)),
                    );
            }
        }
        _ => {
            let mut chips = div().flex().flex_wrap().gap(px(6.0));
            for w in pt::WELCOMES {
                chips = chips.child(button(ElementId::Name(format!("pt-np-w-{w}").into()), w, BtnVariant::Tertiary, BtnSize::Sm, None, None, false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_welcome(w, cx))));
            }
            let email = ui.np_email.read(cx).value().trim().to_string();
            let person = ui.np_person.read(cx).value().trim().to_string();
            let customer = (!n.crm.is_empty()).then(|| app.snapshot.customers.iter().find(|c| c.id == n.crm).map(|c| c.name.clone())).flatten().unwrap_or_else(|| "Sin enlazar".into());
            let industry = if n.sector.is_empty() { ui.np_other.read(cx).value().trim().to_string() } else { n.sector.clone() };
            let can = pt::PERM_PRESETS.iter().find(|x| x.0 == n.preset).map_or("", |x| x.1).to_string();
            let who = if n.invite && !email.is_empty() {
                format!("{} ({})", if person.is_empty() { email.clone() } else { person }, pt::role_label(n.role))
            } else {
                "Nadie todavía".into()
            };
            let dash = |v: String| if v.is_empty() { "—".to_string() } else { v };
            let facts = [("Portal", dash(name.clone())), ("Cliente de Negocio", customer), ("Sector", dash(industry)), ("Puede", can), ("Entra", who)];
            let mut dl = div().flex().flex_wrap().gap_x(px(24.0)).gap_y(px(8.0)).rounded(px(16.0)).bg(p.surface_secondary).p(px(16.0));
            for (k, v) in facts {
                dl = dl.child(div().w(px(300.0)).flex().flex_col().child(div().text_xs().text_color(p.muted).child(k)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(v)));
            }
            body = body.child(chips).child(hero_text_field(
                Some("Bienvenida".into()),
                false,
                None,
                None,
                hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(&ui.np_welcome).appearance(false)).into_any_element(), app.focused_input == Some(ui.np_welcome.entity_id()), false, None, p),
                p,
            ))
            .child(dl);
        }
    }
    if !n.error.is_empty() {
        body = body.child(div().text_sm().text_color(p.danger).child(n.error.clone()));
    }
    if n.busy {
        body = body.child(div().text_sm().text_color(p.muted).child("Creando…"));
    }
    let last = n.step + 1 == pt::NEW_STEPS.len();
    let step = n.step;
    let mut footer = div().flex().items_center().gap(px(8.0));
    if step > 0 {
        footer = footer.child(hero_button("pt-np-back", "Atrás", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_np_go(step - 1, cx))));
    }
    footer = footer
        .child(div().flex_1())
        .child(hero_button("pt-np-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_new(cx))))
        .child(
            button("pt-np-next", if last { "Crear portal" } else { "Siguiente" }, BtnVariant::Primary, BtnSize::Sm, None, None, n.busy, n.busy, p)
                .when(!n.busy, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_np_submit(cx)))),
        );
    dialog_shell("pt-np", "Nuevo portal".into(), 720.0, vh, n.seq, body, footer, |this, cx| this.portal_close_new(cx), p, cx)
}

/// `CredentialsDialog`.
pub fn render_creds(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let Some(c) = app.portal.creds.as_ref() else {
        return div().id("pt-cr-none");
    };
    let text = pt::credentials_text(&c.name, &c.email, &c.password, c.portal_name.as_deref());
    let row = |k: &str, v: AnyElement| div().flex().gap(px(16.0)).child(div().w(px(90.0)).text_sm().text_color(p.muted).child(k.to_string())).child(v);
    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().text_sm().text_color(p.muted).child("La contraseña solo se ve ahora. Mándala por WhatsApp o como prefieras; luego se puede cambiar desde el perfil de la app."))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .rounded(px(16.0))
                .bg(p.surface_secondary)
                .p(px(12.0))
                .child(row("Correo", div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(c.email.clone()).into_any_element()))
                .child(row("Contraseña", div().rounded(px(6.0)).bg(p.surface).px(px(6.0)).text_sm().font_family("Consolas").text_color(p.fg).child(c.password.clone()).into_any_element())),
        )
        .child(div().rounded(px(16.0)).bg(p.surface_secondary).p(px(12.0)).text_xs().text_color(p.fg).whitespace_normal().children(text.split('\n').map(|l| div().min_h(px(14.0)).child(l.to_string())).collect::<Vec<_>>()));
    let footer = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .child(hero_button("pt-cr-close", "Cerrar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_creds(cx))))
        .child(hero_button("pt-cr-copy", "Copiar mensaje", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_copy_creds(cx))));
    dialog_shell("pt-cr", "Datos de acceso".into(), 520.0, vh, c.seq, body, footer, |this, cx| this.portal_close_creds(cx), p, cx)
}

/// `Person`: las iniciales en un círculo.
fn avatar_initials(name: &str, p: Palette) -> Div {
    div()
        .size(px(32.0))
        .flex_none()
        .rounded_full()
        .bg(p.surface_tertiary)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.fg)
        .child(pt::initials(name))
}


/* ── Nueva cuenta (`NewUserDialog`) ────────────────────────────────────── */

impl SchwarckApp {
    fn nu_clients(&self) -> Vec<PortalClient> {
        self.portal.access.as_ref().map(|(c, _, _)| c.iter().filter(|x| !x.archived).cloned().collect()).unwrap_or_default()
    }

    pub fn portal_open_new_user(&mut self, cx: &mut Context<Self>) {
        let active = self.nu_clients();
        let f = self.portal.access_filter.clone();
        let portal = if active.iter().any(|c| c.id == f) { f } else { active.first().map(|c| c.id.clone()).unwrap_or_default() };
        self.portal.menu = None;
        self.modal_seq += 1;
        self.portal.new_user = Some(NewUser { kind: "client", pass_mode: "auto", role: "owner", perms: pt::PermDraft::new(), portal, busy: false, seq: self.modal_seq });
        self.portal.np_fill = [NpField::Person, NpField::Email, NpField::Pass].into_iter().map(|f| (f, String::new())).collect();
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalNewUser);
        cx.notify();
    }

    pub fn portal_close_new_user(&mut self, cx: &mut Context<Self>) {
        self.portal.new_user = None;
        self.portal.menu = None;
        self.close_modal(cx);
    }

    pub fn portal_nu_set(&mut self, f: impl FnOnce(&mut NewUser), cx: &mut Context<Self>) {
        if let Some(n) = self.portal.new_user.as_mut()
            && !n.busy
        {
            f(n);
            cx.notify();
        }
    }

    /// «Permisos» de la cuenta nueva: el mismo diálogo, sin guardar en la base.
    pub fn portal_nu_perms(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.portal.new_user.as_ref() else { return };
        let Some(client) = self.nu_clients().into_iter().find(|c| c.id == n.portal) else { return };
        let who = [self.np_text(&self.portal.np_person, cx), self.np_text(&self.portal.np_email, cx)].into_iter().find(|x| !x.is_empty()).unwrap_or_else(|| "Nueva cuenta".into());
        self.portal.menu = None;
        self.modal_seq += 1;
        self.portal.perms = Some(PermsEdit {
            client_id: client.id.clone(),
            user_id: Some(String::new()),
            title: format!("{who} en {}", client.name),
            portal_row: client.row.clone(),
            role: n.role,
            draft: n.perms.clone(),
            group: 0,
            seq: self.modal_seq,
            saving: false,
            for_new_user: true,
        });
        self.active_modal = Some(ModalKind::PortalPerms);
        cx.notify();
    }

    /// «Crear cuenta».
    pub fn portal_nu_submit(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.portal.new_user.as_ref() else { return };
        if n.busy {
            return;
        }
        let (name, email, pass) = (self.np_text(&self.portal.np_person, cx), self.np_text(&self.portal.np_email, cx), self.portal.nu_pass.read(cx).value().to_string());
        if !pt::valid_email(&email) {
            self.push_toast("Escribe un correo válido.", Tone::Warning, cx);
            return;
        }
        if n.pass_mode == "own" && pass.chars().count() < 8 {
            self.push_toast("La contraseña tiene que tener al menos 8 caracteres.", Tone::Warning, cx);
            return;
        }
        let client = n.kind == "client";
        if client && n.portal.is_empty() {
            self.push_toast("Crea primero un portal.", Tone::Warning, cx);
            return;
        }
        let portal_name = client.then(|| self.nu_clients().into_iter().find(|c| c.id == n.portal).map(|c| c.name)).flatten();
        let mut body = serde_json::json!({
            "email": email,
            "name": name,
            "studio": !client,
            "portals": if client { serde_json::json!([{"client_id": n.portal, "role": n.role, "perms": pt::draft_json(&n.perms)}]) } else { serde_json::json!([]) },
        });
        if n.pass_mode == "own" {
            body["password"] = Value::String(pass);
        }
        if let Some(n) = self.portal.new_user.as_mut() {
            n.busy = true;
        }
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                let r = block(pio::create_user(&c, body))?;
                Ok((r, block(pio::load_access(&c))))
            },
            move |this, r, cx| match r {
                Ok((v, access)) => {
                    if let Ok(d) = access {
                        this.portal.access = Some(d);
                    }
                    this.portal_close_new_user(cx);
                    let u = v.get("user").cloned().unwrap_or(Value::Null);
                    let pass = pt::str_of(&v, "password").to_string();
                    if pass.is_empty() {
                        this.push_toast(format!("{} ya tenía cuenta: se añadió con su contraseña de siempre", pt::str_of(&u, "email")), Tone::Default, cx);
                    } else {
                        this.portal_show_creds(pt::str_of(&u, "name").to_string(), pt::str_of(&u, "email").to_string(), pass, portal_name, None, cx);
                    }
                }
                Err(e) => {
                    if let Some(n) = this.portal.new_user.as_mut() {
                        n.busy = false;
                    }
                    this.push_toast(e, Tone::Danger, cx);
                }
            },
        );
    }
}

fn seg_row(label: &str, items: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.to_string()))
        .child(div().flex().child(toggle_button_group(items, p)))
}

/// `NewUserDialog`.
pub fn render_new_user(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let ui = &app.portal;
    let Some(n) = ui.new_user.as_ref() else {
        return div().id("pt-nu-none");
    };
    let opts = |id: &str, list: &[(&'static str, &'static str)], value: &str, set: fn(&mut NewUser, &'static str), cx: &mut Context<SchwarckApp>| -> Vec<AnyElement> {
        list.iter()
            .map(|&(k, l)| {
                toggle_group_item(ElementId::Name(format!("pt-nu-{id}-{k}").into()), None, Some(l.into()), k == value, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_nu_set(|n| set(n, k), cx)))
                    .into_any_element()
            })
            .collect()
    };
    let kind = opts("kind", &[("client", "Un cliente"), ("studio", "El estudio")], n.kind, |n, k| n.kind = k, cx);
    let pass_mode = opts("pass", &[("auto", "Generarla"), ("own", "Elegirla yo")], n.pass_mode, |n, k| n.pass_mode = k, cx);
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(seg_row("Para", kind, p))
        .child(
            div()
                .flex()
                .gap(px(16.0))
                .child(div().flex_1().child(text_field(app, "Nombre", None, &ui.np_person, p)))
                .child(div().flex_1().child(text_field(app, "Correo", None, &ui.np_email, p))),
        )
        .child(seg_row("Contraseña", pass_mode, p));
    body = if n.pass_mode == "own" {
        body.child(text_field(app, "Contraseña", Some("Se la mandas tú; luego la puede cambiar desde su perfil."), &ui.nu_pass, p))
    } else {
        body.child(div().text_sm().text_color(p.muted).child("Se crea una contraseña segura y la ves una sola vez, con el mensaje listo para mandar."))
    };
    if n.kind == "client" {
        let clients = app.nu_clients();
        let current = clients.iter().find(|c| c.id == n.portal).map(|c| c.name.clone()).unwrap_or_else(|| "Elige un portal".into());
        let mut select = div().relative().child(
            hero_button_md("pt-nu-portal", Some(IconName::ChevronDown), current, BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("nu-portal".into(), cx))),
        );
        if ui.menu.as_deref() == Some("nu-portal") {
            let rows: Vec<AnyElement> = clients
                .iter()
                .map(|c| {
                    let id = c.id.clone();
                    menu_row(format!("pt-nu-p-{}", c.id), (c.id == n.portal).then_some(IconName::Check), &c.name, None, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            let id = id.clone();
                            this.portal.menu = None;
                            this.portal_nu_set(move |n| {
                                if n.portal != id {
                                    n.perms.clear();
                                }
                                n.portal = id;
                            }, cx);
                        }))
                        .into_any_element()
                })
                .collect();
            select = select.child(div().absolute().top(px(40.0)).left_0().child(below_end(ui.seq, 0.0, panel_box(260.0, rows, p))));
        }
        let roles: Vec<AnyElement> = pt::ROLES
            .iter()
            .map(|&(k, l, _)| {
                toggle_group_item(ElementId::Name(format!("pt-nu-r-{k}").into()), None, Some(l.into()), k == n.role, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_nu_set(|n| n.role = k, cx)))
                    .into_any_element()
            })
            .collect();
        let own = n.perms.len();
        let perms_label = if own > 0 { pt::plural(own, "excepción", "excepciones") } else { "Como su rol".into() };
        let has_portal = clients.iter().any(|c| c.id == n.portal);
        body = body
            .child(div().flex().flex_col().gap(px(6.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Portal")).child(select))
            .child(seg_row("Rol", roles, p))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Permisos"))
                    .child(
                        button("pt-nu-perms", perms_label, BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Lock), None, !has_portal, false, p)
                            .when(has_portal, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_nu_perms(cx)))),
                    ),
            );
    } else {
        body = body.child(
            div()
                .rounded(px(16.0))
                .bg(p.warning.opacity(0.1))
                .p(px(12.0))
                .text_sm()
                .text_color(p.fg)
                .child("Una cuenta del estudio entra en todos los portales y lo puede todo (también esta sección). Dásela solo a tu equipo."),
        );
    }
    let footer = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .child(hero_button("pt-nu-cancel", "Cancelar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_new_user(cx))))
        .child(
            button("pt-nu-create", "Crear cuenta", BtnVariant::Primary, BtnSize::Sm, None, None, n.busy, n.busy, p)
                .when(!n.busy, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_nu_submit(cx)))),
        );
    dialog_shell("pt-nu", "Nueva cuenta".into(), 640.0, vh, n.seq, body, footer, |this, cx| this.portal_close_new_user(cx), p, cx)
}


/* ── Claude y el calendario (`ClaudeDialog`) ───────────────────────────── */

impl SchwarckApp {
    pub fn portal_open_claude(&mut self, client_id: &str, cx: &mut Context<Self>) {
        let Some(name) = self.portal.portals.as_ref().and_then(|(c, _)| c.iter().find(|x| x.id == client_id)).map(|x| x.name.clone()) else { return };
        self.portal.menu = None;
        self.modal_seq += 1;
        self.portal.claude = Some(ClaudeEdit { client_id: client_id.into(), name, status: None, url: None, error: String::new(), busy: false, seq: self.modal_seq });
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalClaude);
        let id = client_id.to_string();
        self.portal_job(
            cx,
            move |db, _| block(pio::mcp_status(&conn_of(&db)?, &id)),
            |this, r, _| {
                if let Some(e) = this.portal.claude.as_mut() {
                    match r {
                        Ok(st) => e.status = Some(st),
                        Err(err) => e.error = err,
                    }
                }
            },
        );
        cx.notify();
    }

    /// Crecer › Marketing › «Conectar Claude»: la dirección del estudio (F11, `negocio-mcp`) para
    /// que Claude vea tus marcas y cargue el calendario del mes. Es el mismo diálogo que el de cada
    /// portal, sin portal (`client_id` vacío).
    pub fn mk_open_claude(&mut self, cx: &mut Context<Self>) {
        self.mk.menu = None;
        self.modal_seq += 1;
        self.portal.claude = Some(ClaudeEdit { client_id: String::new(), name: "tus marcas".into(), status: None, url: None, error: String::new(), busy: false, seq: self.modal_seq });
        self.active_popover = None;
        self.active_modal = Some(ModalKind::PortalClaude);
        self.portal_job(
            cx,
            |db, _| block(pio::negocio_mcp_status(&conn_of(&db)?)),
            |this, r, _| {
                if let Some(e) = this.portal.claude.as_mut() {
                    match r {
                        Ok(st) => e.status = Some(st),
                        Err(err) => e.error = err,
                    }
                }
            },
        );
        cx.notify();
    }

    pub fn portal_close_claude(&mut self, cx: &mut Context<Self>) {
        self.portal.claude = None;
        self.close_modal(cx);
    }

    /// «Crear la dirección» o, tras confirmarlo, «Cambiar la dirección».
    fn portal_claude_issue(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.portal.claude.as_mut() else { return };
        if e.busy {
            return;
        }
        e.busy = true;
        let id = e.client_id.clone();
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                // Sin portal es la del estudio (el calendario de las marcas).
                if id.is_empty() {
                    let url = block(pio::negocio_mcp_issue(&c))?;
                    return Ok((url, block(pio::negocio_mcp_status(&c)).ok().flatten()));
                }
                let url = block(pio::mcp_key(&c, &id))?;
                Ok((url, block(pio::mcp_status(&c, &id)).ok().flatten()))
            },
            |this, r, cx| {
                let Some(e) = this.portal.claude.as_mut() else { return };
                e.busy = false;
                match r {
                    Ok((url, st)) => {
                        e.url = Some(url);
                        e.status = Some(st);
                    }
                    Err(err) => this.push_toast(err, Tone::Danger, cx),
                }
            },
        );
    }

    fn portal_claude_revoke(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.portal.claude.as_mut() else { return };
        if e.busy {
            return;
        }
        e.busy = true;
        let id = e.client_id.clone();
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                if id.is_empty() { block(pio::negocio_mcp_revoke(&c)) } else { block(pio::mcp_revoke(&c, &id)) }
            },
            |this, r, cx| {
                let Some(e) = this.portal.claude.as_mut() else { return };
                e.busy = false;
                match r {
                    Ok(()) => {
                        e.status = Some(None);
                        e.url = None;
                        this.push_toast("Desconectado", Tone::Default, cx);
                    }
                    Err(err) => this.push_toast(err, Tone::Danger, cx),
                }
            },
        );
    }

    pub fn portal_claude_ask(&mut self, what: &'static str, cx: &mut Context<Self>) {
        let Some(e) = self.portal.claude.as_ref() else { return };
        let (heading, message) = if what == "__portal_mcp_new__" {
            ("¿Cambiar la dirección?".to_string(), "La anterior deja de valer al momento y tendrás que poner la nueva en Claude.".to_string())
        } else {
            (format!("¿Desconectar a Claude del calendario de {}?", e.name), "La dirección deja de valer.".to_string())
        };
        let id = e.client_id.clone();
        self.portal_confirm(what, vec![id], heading, message, cx);
    }

    fn portal_copy(&mut self, text: String, msg: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.push_toast(msg.to_string(), Tone::Success, cx);
    }
}

/// `ClaudeDialog`.
pub fn render_claude(app: &SchwarckApp, p: Palette, vh: f32, cx: &mut Context<SchwarckApp>) -> gpui::Stateful<Div> {
    let Some(e) = app.portal.claude.as_ref() else {
        return div().id("pt-cl-none");
    };
    let box_ = |bg| div().flex().flex_col().gap(px(8.0)).rounded(px(16.0)).bg(bg).p(px(12.0));
    let h3 = |t: &str| div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(t.to_string());
    // Sin portal: el conector del estudio (F11), con el calendario de tus marcas.
    let studio = e.client_id.is_empty();
    let mut body = div().flex().flex_col().gap(px(16.0)).child(div().text_sm().text_color(p.muted).child(if studio {
        "Con el conector, Claude ve tus marcas (tono, público, pilares y cadencia), tus campañas y el calendario, y carga de una vez lo que planificaste para el mes: cada publicación en su marca, con su formato, su papel en el embudo, el guion y el copy. Entra como «Idea» o «Guion» y llega aquí y al teléfono al sincronizar; diseño, aprobado, programado y publicado los llevas tú."
    } else {
        "Con el conector, Claude ve el calendario de este cliente y carga de una vez lo que ideaste: cada publicación con sus redes, su formato, el copy, el guion o el diseño. Entra como «Idea» y el cliente no lo ve ni recibe aviso hasta que la pasas a producción o a revisión."
    }));
    if !e.error.is_empty() {
        body = body.child(div().text_sm().text_color(p.danger).child(e.error.clone()));
    }
    if e.status.is_none() && e.error.is_empty() {
        body = body.child(skeleton_box("pt-cl-sk", 590.0, 64.0, 16.0, p));
    }
    if let Some(url) = e.url.clone() {
        let u = url.clone();
        body = body.child(
            box_(p.accent.opacity(0.1))
                .child(h3("Tu dirección"))
                .child(div().rounded(px(12.0)).bg(p.surface).p(px(8.0)).text_xs().font_family("Consolas").text_color(p.fg).whitespace_normal().child(url))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(button("pt-cl-copy", "Copiar", BtnVariant::Primary, BtnSize::Sm, Some(IconName::Copy), None, false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_copy(u.clone(), "Dirección copiada", cx))))
                        .child(div().text_xs().text_color(p.muted).child("Solo se ve ahora: guárdala en Claude. Si la pierdes, crea otra.")),
                ),
        );
    }
    match &e.status {
        Some(Some(st)) => {
            body = body.child(
                box_(p.surface_secondary)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_sm()
                            .text_color(p.fg)
                            .child(div().size(px(8.0)).rounded_full().bg(p.success))
                            .child(pt::mcp_status_text(st, now_ms())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(button("pt-cl-new", "Cambiar la dirección", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::ArrowRotateLeft), None, e.busy, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_claude_ask("__portal_mcp_new__", cx))))
                            .child(button("pt-cl-off", "Desconectar", BtnVariant::Soft(Tone::Danger), BtnSize::Sm, Some(IconName::Xmark), None, e.busy, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_claude_ask("__portal_mcp_off__", cx)))),
                    ),
            );
        }
        Some(None) if e.url.is_none() => {
            body = body.child(div().child(
                button("pt-cl-issue", "Crear la dirección", BtnVariant::Primary, BtnSize::Sm, Some(IconName::Link), None, e.busy, e.busy, p)
                    .when(!e.busy, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_claude_issue(cx)))),
            ));
        }
        _ => {}
    }
    let step = |n: &str, bold: &str, rest: String| {
        div().flex().gap(px(6.0)).text_sm().text_color(p.fg).child(div().flex_none().text_color(p.muted).child(n.to_string())).child(
            div().flex_1().min_w(px(0.0)).whitespace_normal().child(gpui::StyledText::new(format!("{bold} {rest}")).with_highlights([(0..bold.len(), gpui::HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() })])),
        )
    };
    let name = e.name.clone();
    if studio {
        body = body.child(
            box_(p.surface_secondary)
                .child(h3("Cómo se usa"))
                .child(step("1.", "En Claude:", "Ajustes › Conectores › Añadir conector personalizado, y pega la dirección.".into()))
                .child(step("2.", "En tu proyecto de marketing:", "activa el conector en la conversación.".into()))
                .child(step("3.", "Pídeselo:", "«Mira mis marcas y planifica el calendario de enero: tres publicaciones por semana de cada una, y cárgalo».".into())),
        );
        let footer = div().flex().justify_end().child(hero_button("pt-cl-done", "Listo", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_claude(cx))));
        return dialog_shell("pt-cl", "Claude y el calendario de tus marcas".into(), 640.0, vh, e.seq, body, footer, |this, cx| this.portal_close_claude(cx), p, cx);
    }
    body = body
        .child(
            box_(p.surface_secondary)
                .child(h3("Cómo se usa"))
                .child(step("1.", "En Claude:", "Ajustes › Conectores › Añadir conector personalizado, y pega la dirección.".into()))
                .child(step("2.", "En el proyecto del cliente:", "activa el conector en la conversación.".into()))
                .child(step("3.", "Pídeselo:", format!("«Carga en el calendario de {name} lo que planificamos para noviembre en Instagram y TikTok»."))),
        )
        .child(
            box_(p.surface_secondary)
                .child(h3("Sin conector"))
                .child(div().text_sm().text_color(p.muted).child("Pega estas instrucciones en Claude: te dará un bloque que pegas en la app (Crear › Importar calendario de Claude)."))
                .child(div().child(
                    button("pt-cl-instr", "Copiar instrucciones", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Copy), None, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_copy(pt::claude_instructions(&name), "Instrucciones copiadas", cx))),
                )),
        );
    let footer = div().flex().justify_end().child(hero_button("pt-cl-done", "Listo", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_close_claude(cx))));
    dialog_shell("pt-cl", format!("Claude y el calendario de {}", e.name), 640.0, vh, e.seq, body, footer, |this, cx| this.portal_close_claude(cx), p, cx)
}

/// Corre un futuro con red en un runtime propio (la red de `reqwest` necesita tokio).
fn block<T>(f: impl std::future::Future<Output = schwarck_core::Result<T>>) -> Result<T, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(f).map_err(|e| match e {
        schwarck_core::CoreError::Api { message, .. } => message,
        other => pt::friendly(&other.to_string()),
    })
}

fn conn_of(db: &LocalDb) -> Result<pio::PortalConn, String> {
    block(pio::connect(db, crate::DEFAULT_SUPABASE_KEY))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl SchwarckApp {
    /// Hace un trabajo con la red sin parar la ventana y vuelve con el resultado.
    fn portal_job<R: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(LocalDb, DashboardSnapshot) -> Result<R, String> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<R, String>, &mut Context<Self>) + 'static,
    ) {
        let (db, snap) = (self.db.clone(), self.snapshot.clone());
        let task = cx.background_executor().spawn(async move { work(db, snap) });
        cx.spawn(async move |weak, cx| {
            let r = task.await;
            let _ = weak.update(cx, |this, cx| {
                done(this, r, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Al entrar en Portal de clientes: se mira la cuenta y se cargan el resumen y lo que piden.
    pub fn portal_open(&mut self, cx: &mut Context<Self>) {
        if self.portal.tab.is_empty() {
            self.portal.tab = "resumen";
        }
        self.portal.menu = None;
        self.portal_refresh(cx);
        if self.portal.tab == "accesos" {
            self.portal_load_access(cx);
        }
        if self.portal.tab == "identidad" {
            self.portal_load_portals(cx);
        }
        if self.portal.tab == "chat" {
            self.portal_load_chat(cx);
        }
    }

    /// Vuelve a mirar la cuenta y a traer lo de la pestaña abierta.
    pub fn portal_refresh(&mut self, cx: &mut Context<Self>) {
        if self.portal.loading {
            return;
        }
        self.portal.loading = true;
        if !matches!(self.portal.conn, Conn::Ready(_)) {
            self.portal.conn = Conn::Checking;
        }
        let tab = self.portal.tab;
        type Loaded = (String, Option<Summary>, Result<Vec<Ask>, String>, Option<Result<(Vec<PortalClient>, Vec<Value>), String>>);
        self.portal_job::<Loaded>(
            cx,
            move |db, snap| {
                let c = conn_of(&db)?;
                if !c.admin {
                    return Err(format!("Has entrado con {}, que no es la cuenta del estudio. Entra con la del estudio.", c.email));
                }
                let summary = block(pio::load_summary(&c, now_ms())).ok();
                let asks = block(pio::load_asks(&c, &snap));
                let portals = matches!(tab, "clientes" | "identidad").then(|| block(pio::load_portals(&c)));
                Ok((c.email, summary, asks, portals))
            },
            |this, r, cx| {
                this.portal.loading = false;
                match r {
                    Ok((email, summary, asks, portals)) => {
                        this.portal.conn = Conn::Ready(email);
                        if summary.is_some() {
                            this.portal.summary = summary;
                        }
                        match asks {
                            Ok(a) => {
                                this.portal.asks = Some(a);
                                this.portal.asks_error.clear();
                            }
                            Err(e) => this.portal.asks_error = e,
                        }
                        if let Some(p) = portals {
                            this.portal_set_portals(p, cx);
                        }
                    }
                    Err(e) => this.portal.conn = Conn::Out(e),
                }
                let _ = cx;
            },
        );
    }

    fn portal_set_portals(&mut self, r: Result<(Vec<PortalClient>, Vec<Value>), String>, cx: &mut Context<Self>) {
        match r {
            Ok(p) => {
                // Identidad abre el primero (o sigue con el que estaba, si nadie lo cambió).
                let keep = p.0.iter().any(|c| c.id == self.portal.ident_id) && self.portal.ident_orig.is_some();
                if !keep && let Some(first) = p.0.first() {
                    let (id, row) = (first.id.clone(), first.row.clone());
                    self.portal_ident_load(&id, &row);
                }
                self.portal.portals = Some(p);
                self.portal.portals_error.clear();
                self.portal_fetch_images(cx);
            }
            Err(e) => self.portal.portals_error = e,
        }
    }

    pub fn portal_go_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.portal.tab = tab;
        self.portal.menu = None;
        if tab == "chat" {
            self.portal_load_chat(cx);
        }
        if tab == "clientes" {
            self.portal_load_portals(cx);
        }
        if tab == "accesos" {
            self.portal_load_access(cx);
        }
        if tab == "identidad" {
            self.portal_load_portals(cx);
        }
        cx.notify();
    }

    /// «Volver a cargar»: la cuenta, el resumen, lo que piden y lo de la pestaña abierta.
    pub fn portal_reload_tab(&mut self, cx: &mut Context<Self>) {
        self.portal_refresh(cx);
        if self.portal.tab == "accesos" {
            self.portal_load_access(cx);
        }
        if self.portal.tab == "chat" {
            self.portal_load_chat(cx);
        }
        cx.notify();
    }

    pub(crate) fn portal_load_portals(&mut self, cx: &mut Context<Self>) {
        self.portal_job(cx, |db, _| block(pio::load_portals(&conn_of(&db)?)), |this, r, cx| this.portal_set_portals(r, cx));
    }

    /// Los portales que se conocen, o nada si todavía no se han mirado (entonces no se sabe si una
    /// marca tiene portal y no se ofrece crear otro).
    pub(crate) fn known_portals(&self) -> Option<&[PortalClient]> {
        self.portal.portals.as_ref().map(|(c, _)| c.as_slice()).or_else(|| self.portal.summary.as_ref().map(|s| s.clients.as_slice()))
    }

    /// El portal de una marca: nada si aún no se sabe, `Some(None)` si no tiene.
    pub(crate) fn brand_portal(&self, brand_id: &str) -> Option<Option<PortalClient>> {
        self.known_portals().map(|list| list.iter().find(|x| x.crm_brand_id == brand_id && !x.archived).cloned())
    }

    /// Crea el portal de esas marcas. Antes de crear vuelve a mirar cuáles hay, para no repetir.
    pub(crate) fn portal_make_for_brands(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        if self.portal.making_brands || ids.is_empty() {
            return;
        }
        let brands: Vec<schwarck_core::models::Brand> = self.snapshot.brands.iter().filter(|b| ids.contains(&b.id)).cloned().collect();
        self.portal.making_brands = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                let (existing, _) = block(pio::load_portals(&c))?;
                let rows = pt::rows_for_brands(&brands.iter().collect::<Vec<_>>(), &existing);
                let (mut names, mut failed) = (Vec::new(), None);
                for row in &rows {
                    match block(pio::create_portal(&c, row)) {
                        Ok(v) => names.push(pt::str_of(&v, "name").to_string()),
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    }
                }
                Ok((names, failed, block(pio::load_portals(&c))))
            },
            |this, r: Result<(Vec<String>, Option<String>, Result<(Vec<PortalClient>, Vec<Value>), String>), String>, cx| {
                this.portal.making_brands = false;
                match r {
                    Ok((names, failed, portals)) => {
                        this.portal_set_portals(portals, cx);
                        match names.as_slice() {
                            [] => {}
                            [one] => this.push_toast(format!("Portal de {one} creado. Da acceso a su cliente en Accesos."), Tone::Success, cx),
                            many => this.push_toast(format!("{} portales creados. Da acceso a cada cliente en Accesos.", many.len()), Tone::Success, cx),
                        }
                        if let Some(e) = failed {
                            this.push_toast(format!("No se pudo crear un portal: {e}"), Tone::Danger, cx);
                        }
                    }
                    Err(e) => this.push_toast(format!("No se pudo crear el portal: {e}"), Tone::Danger, cx),
                }
            },
        );
    }

    pub fn portal_toggle_menu(&mut self, key: String, cx: &mut Context<Self>) {
        if self.portal.menu.as_deref() == Some(key.as_str()) {
            self.portal.menu = None;
        } else {
            self.portal.seq += 1;
            self.portal.menu = Some(key);
        }
        cx.notify();
    }

    /// `askToTask`: la tarea «Solicitud» en el proyecto activo del cliente.
    pub fn portal_make_task(&mut self, r: &str, cx: &mut Context<Self>) {
        let Some(item) = self.portal.asks.as_ref().and_then(|l| l.iter().find(|x| x.r#ref == r)).cloned() else { return };
        let (task, project) = pt::ask_to_task(&item, &self.work(), &now_iso());
        match self.db.save_task(task) {
            Ok(saved) => {
                let key = self.work().task_key(&saved);
                if let Some(list) = self.portal.asks.as_mut()
                    && let Some(x) = list.iter_mut().find(|x| x.r#ref == r)
                {
                    x.task_id = Some(saved.id.clone());
                }
                let msg = match project {
                    Some(name) => format!("Tarea {key} creada en {name}"),
                    None => format!("Tarea {key} creada"),
                };
                self.reload(msg, Tone::Success, cx);
            }
            Err(e) => self.push_toast(e.to_string(), Tone::Danger, cx),
        }
    }

    pub fn portal_skip(&mut self, r: &str, cx: &mut Context<Self>) {
        self.portal.skipped.insert(r.to_string());
        cx.notify();
    }

    /// «Sincronizar ahora»: proyectos, documentos y datos de cada cliente.
    pub fn portal_sync(&mut self, cx: &mut Context<Self>) {
        if self.portal.syncing {
            return;
        }
        self.portal.syncing = true;
        self.portal.sync_status = "Sincronizando…".into();
        cx.notify();
        self.portal_job(
            cx,
            |db, snap| {
                let c = conn_of(&db)?;
                block(pio::sync_now(&c, &db, &snap, &today_iso()))
            },
            |this, r, cx| {
                this.portal.syncing = false;
                match r {
                    Ok(rep) => {
                        this.portal.sync_status = rep.text();
                        this.portal.differ = rep.differ;
                        if rep.to_negocio > 0 {
                            this.refresh_data();
                        }
                    }
                    Err(e) => this.portal.sync_status = e,
                }
                let _ = cx;
            },
        );
    }

    /// Deja un dato igual en los dos lados: el de Negocio (`from_negocio`) o el de la app.
    pub fn portal_settle(&mut self, idx: usize, from_negocio: bool, cx: &mut Context<Self>) {
        let Some(d) = self.portal.differ.get(idx).cloned() else { return };
        self.portal_job(
            cx,
            move |db, snap| {
                let c = conn_of(&db)?;
                block(pio::settle_field(&c, &db, &snap, &d, from_negocio)).map(|_| d)
            },
            |this, r, cx| match r {
                Ok(d) => {
                    this.portal.differ.retain(|x| *x != d);
                    this.refresh_data();
                }
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }

    pub fn portal_open_send(&mut self, customer_id: &str, cx: &mut Context<Self>) {
        let groups = pt::today_work(&self.snapshot.customers, &self.snapshot.projects, &self.snapshot.tasks, &self.snapshot.time_entries, &today_iso());
        let chosen = groups.iter().find(|g| g.customer_id == customer_id).map(|g| g.items.iter().map(|i| i.source.clone()).collect()).unwrap_or_default();
        self.portal.sending = Some((customer_id.to_string(), chosen));
        cx.notify();
    }

    pub fn portal_toggle_item(&mut self, source: &str, cx: &mut Context<Self>) {
        if let Some((_, chosen)) = self.portal.sending.as_mut()
            && !chosen.remove(source)
        {
            chosen.insert(source.to_string());
        }
        cx.notify();
    }

    /// «Mandar al reporte»: lo marcado entra en el reporte de hoy del cliente, sin repetir.
    pub fn portal_send_work(&mut self, cx: &mut Context<Self>) {
        let Some((cid, chosen)) = self.portal.sending.clone() else { return };
        let groups = pt::today_work(&self.snapshot.customers, &self.snapshot.projects, &self.snapshot.tasks, &self.snapshot.time_entries, &today_iso());
        let items: Vec<pt::WorkItem> = groups.into_iter().find(|g| g.customer_id == cid).map(|g| g.items.into_iter().filter(|i| chosen.contains(&i.source)).collect()).unwrap_or_default();
        if items.is_empty() || self.portal.send_busy {
            return;
        }
        self.portal.send_busy = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::send_work(&c, &cid, &items, &today_iso()))
            },
            |this, r, cx| {
                this.portal.send_busy = false;
                match r {
                    Ok(n) => {
                        this.portal.sending = None;
                        let msg = if n > 0 { format!("{} en su reporte de hoy", pt::plural(n, "línea", "líneas")) } else { "Eso ya estaba en su reporte".into() };
                        this.push_toast(msg, Tone::Success, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }

    pub fn portal_archive(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(archived) = self.portal.portals.as_ref().and_then(|(l, _)| l.iter().find(|x| x.id == id)).map(|x| x.archived) else { return };
        self.portal.menu = None;
        let id = id.to_string();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::set_archived(&c, &id, !archived))?;
                block(pio::load_portals(&c))
            },
            move |this, r, cx| match r {
                Ok(p) => {
                    this.portal.portals = Some(p);
                    this.push_toast(if archived { "Activo otra vez" } else { "Archivado: su gente ya no lo ve" }, Tone::Default, cx);
                }
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }

    pub fn portal_ask_delete(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(name) = self.portal.portals.as_ref().and_then(|(l, _)| l.iter().find(|x| x.id == id)).map(|x| x.name.clone()) else { return };
        self.portal.menu = None;
        self.alert_seq += 1;
        self.confirm_delete = Some(ConfirmDelete {
            table: "__portal__",
            ids: vec![id.to_string()],
            heading: format!("¿Borrar el portal de {name}?"),
            message: "Se borra con todo lo publicado, lo recibido y sus accesos. No se puede deshacer.".into(),
            close_editor: false,
        });
        cx.notify();
    }

    pub fn portal_delete_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::delete_portal(&c, &id))?;
                block(pio::load_portals(&c))
            },
            |this, r, cx| match r {
                Ok(p) => {
                    this.portal.portals = Some(p);
                    this.push_toast("Portal borrado", Tone::Default, cx);
                }
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }
}

impl SchwarckApp {
    /* ── Accesos ── */

    pub fn portal_load_access(&mut self, cx: &mut Context<Self>) {
        self.portal_job(
            cx,
            |db, _| block(pio::load_access(&conn_of(&db)?)),
            |this, r, cx| match r {
                Ok(d) => {
                    this.portal.access = Some(d);
                    this.portal.access_error.clear();
                    this.portal_fetch_images(cx);
                }
                Err(e) => this.portal.access_error = e,
            },
        );
    }

    /// Hace un cambio en Accesos, vuelve a cargar y avisa con `msg` si sale bien.
    fn portal_access_do(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&pio::PortalConn) -> Result<String, String> + Send + 'static) {
        if self.portal.access_busy {
            return;
        }
        self.portal.access_busy = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                let msg = work(&c)?;
                Ok((msg, block(pio::load_access(&c))?))
            },
            |this, r, cx| {
                this.portal.access_busy = false;
                match r {
                    Ok((msg, d)) => {
                        this.portal.access = Some(d);
                        if !msg.is_empty() {
                            this.push_toast(msg, Tone::Default, cx);
                        }
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }

    fn portal_user(&self, id: &str) -> Option<PortalUser> {
        self.portal.access.as_ref().and_then(|(_, _, u)| u.iter().find(|x| x.id == id)).cloned()
    }

    pub fn portal_toggle_user(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.portal.open_user.as_deref() == Some(id) {
            self.portal.open_user = None;
        } else {
            self.portal.open_user = Some(id.to_string());
            // El primer portal libre y «Equipo», como `UserDialog`.
            self.portal.add_portal = self
                .portal
                .access
                .as_ref()
                .and_then(|(clients, members, _)| clients.iter().find(|p| !p.archived && !pt::memberships(members, id).iter().any(|m| pt::str_of(m, "client_id") == p.id)))
                .map(|p| p.id.clone())
                .unwrap_or_default();
            self.portal.add_role = "member";
        }
        self.portal.password_shown = None;
        self.portal.menu = None;
        cx.notify();
    }

    pub fn portal_set_filter(&mut self, f: String, cx: &mut Context<Self>) {
        self.portal.access_filter = f;
        self.portal.menu = None;
        cx.notify();
    }

    pub fn portal_set_studio(&mut self, user_id: &str, on: bool, cx: &mut Context<Self>) {
        let id = user_id.to_string();
        self.portal_access_do(cx, move |c| {
            block(pio::set_studio(c, &id, on))?;
            Ok(if on { "Ahora es del estudio" } else { "Ya no es del estudio" }.into())
        });
    }

    pub fn portal_set_role(&mut self, client_id: &str, user_id: &str, role: &'static str, cx: &mut Context<Self>) {
        let name = self.portal.access.as_ref().and_then(|(c, _, _)| c.iter().find(|x| x.id == client_id)).map(|x| x.name.clone()).unwrap_or_default();
        let (cid, uid) = (client_id.to_string(), user_id.to_string());
        self.portal_access_do(cx, move |c| {
            block(pio::set_member_role(c, &cid, &uid, role))?;
            Ok(format!("Ahora es {} en {name}", pt::role_label(role).to_lowercase()))
        });
    }

    pub fn portal_add_member(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let Some(u) = self.portal_user(user_id) else { return };
        let (cid, role) = (self.portal.add_portal.clone(), self.portal.add_role);
        if cid.is_empty() {
            return;
        }
        self.portal.menu = None;
        self.portal_access_do(cx, move |c| {
            block(pio::add_member(c, &cid, &u, role))?;
            Ok("Añadido al portal".into())
        });
    }

    pub fn portal_ask_leave(&mut self, client_id: &str, user_id: &str, cx: &mut Context<Self>) {
        let Some(u) = self.portal_user(user_id) else { return };
        let name = self.portal.access.as_ref().and_then(|(c, _, _)| c.iter().find(|x| x.id == client_id)).map(|x| x.name.clone()).unwrap_or_default();
        self.portal_confirm("__portal_leave__", vec![client_id.into(), user_id.into()], format!("¿Quitar a {} de {name}?", u.email), String::new(), cx);
    }

    pub fn portal_ask_password(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let Some(u) = self.portal_user(user_id) else { return };
        self.portal_confirm("__portal_pass__", vec![user_id.into()], format!("¿Contraseña nueva para {}?", u.email), "La anterior deja de valer.".into(), cx);
    }

    pub fn portal_ask_delete_user(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let Some(u) = self.portal_user(user_id) else { return };
        self.portal_confirm(
            "__portal_user__",
            vec![user_id.into()],
            format!("¿Borrar la cuenta de {}?", u.email),
            "Pierde el acceso a todos los portales. No se puede deshacer.".into(),
            cx,
        );
    }

    fn portal_confirm(&mut self, table: &'static str, ids: Vec<String>, heading: String, message: String, cx: &mut Context<Self>) {
        self.alert_seq += 1;
        self.confirm_delete = Some(ConfirmDelete { table, ids, heading, message, close_editor: false });
        cx.notify();
    }

    /// Lo que confirman los avisos de Accesos (`confirm_delete_now`). Devuelve si era suyo.
    pub fn portal_confirmed(&mut self, table: &str, ids: &[String], cx: &mut Context<Self>) -> bool {
        match (table, ids) {
            ("__portal__", [id, ..]) => self.portal_delete_now(id, cx),
            ("__portal_ident__", [id, ..]) => self.portal_ident_go(id, cx),
            ("__portal_leave__", [cid, uid, ..]) => {
                let (cid, uid) = (cid.clone(), uid.clone());
                self.portal_access_do(cx, move |c| block(pio::remove_member(c, &cid, &uid)).map(|_| String::new()));
            }
            ("__portal_pass__", [uid, ..]) => {
                let Some(u) = self.portal_user(uid) else { return true };
                let uid = uid.clone();
                self.portal_job(
                    cx,
                    move |db, _| block(pio::new_password(&conn_of(&db)?, &uid)),
                    move |this, r, cx| match r {
                        Ok(pass) => this.portal.password_shown = Some((u.email.clone(), pass)),
                        Err(e) => this.push_toast(e, Tone::Danger, cx),
                    },
                );
            }
            ("__portal_mcp_new__", _) => self.portal_claude_issue(cx),
            ("__portal_mcp_off__", _) => self.portal_claude_revoke(cx),
            ("__portal_user__", [uid, ..]) => {
                let uid = uid.clone();
                self.portal.open_user = None;
                self.portal_access_do(cx, move |c| block(pio::delete_user(c, &uid)).map(|_| "Cuenta borrada".into()));
            }
            _ => return false,
        }
        true
    }

    /// «Copiar enlace de acceso»: entra sin contraseña una vez y caduca en una hora.
    pub fn portal_copy_link(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let Some(u) = self.portal_user(user_id) else { return };
        self.portal_job(
            cx,
            move |db, _| block(pio::access_link(&conn_of(&db)?, &u.email)),
            |this, r, cx| match r {
                Ok(link) if !link.is_empty() => {
                    cx.write_to_clipboard(ClipboardItem::new_string(link));
                    this.push_toast("Enlace copiado: entra sin contraseña una vez y caduca en una hora", Tone::Success, cx);
                }
                Ok(_) => this.push_toast("No llegó el enlace", Tone::Danger, cx),
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }
}

impl SchwarckApp {
    /* ── Identidad ── */

    fn portal_ident_load(&mut self, id: &str, row: &Value) {
        let ident = Identity::from_row(row);
        self.portal.ident_id = id.to_string();
        self.portal.ident_orig = Some(ident.clone());
        self.portal.ident_fill = Some(ident.clone());
        self.portal.ident_draft = ident;
    }

    /// Pone los textos del portal elegido en sus campos (se llama al dibujar, con la ventana).
    pub fn portal_fill_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.portal.chat_clear) {
            self.portal.chat_input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        for (f, v) in std::mem::take(&mut self.portal.np_fill) {
            let st = match f {
                NpField::Query => &self.portal.np_query,
                NpField::Name => &self.portal.np_name,
                NpField::Other => &self.portal.np_other,
                NpField::Person => &self.portal.np_person,
                NpField::Email => &self.portal.np_email,
                NpField::Pass => &self.portal.nu_pass,
                NpField::Welcome => {
                    self.portal.np_welcome.update(cx, |s, cx| s.set_value(v, window, cx));
                    continue;
                }
            };
            st.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        let Some(ident) = self.portal.ident_fill.take() else { return };
        self.portal.id_name.update(cx, |s, cx| s.set_value(ident.name.clone(), window, cx));
        self.portal.id_app.update(cx, |s, cx| {
            s.set_placeholder(ident.name.clone(), window, cx);
            s.set_value(ident.app_name.clone(), window, cx);
        });
        self.portal.id_welcome.update(cx, |s, cx| s.set_value(ident.welcome.clone(), window, cx));
    }

    /// Lo que se ve ahora: lo elegido más los textos de los campos.
    pub fn portal_ident_now(&self, cx: &gpui::App) -> Identity {
        let mut d = self.portal.ident_draft.clone();
        if self.portal.ident_fill.is_none() {
            d.name = self.portal.id_name.read(cx).value().to_string();
            d.app_name = self.portal.id_app.read(cx).value().to_string();
            d.welcome = self.portal.id_welcome.read(cx).value().to_string();
        }
        d
    }

    pub fn portal_ident_dirty(&self, cx: &gpui::App) -> bool {
        self.portal.ident_orig.as_ref().is_some_and(|o| *o != self.portal_ident_now(cx))
    }

    /// Cambiar de portal; con cambios sin guardar, pregunta antes.
    pub fn portal_ident_pick(&mut self, id: &str, cx: &mut Context<Self>) {
        self.portal.menu = None;
        if id == self.portal.ident_id {
            cx.notify();
            return;
        }
        if self.portal_ident_dirty(cx) {
            self.portal_confirm("__portal_ident__", vec![id.to_string()], "Hay cambios sin guardar".into(), "¿Cambiar de portal igualmente? Se pierden.".into(), cx);
            return;
        }
        self.portal_ident_go(id, cx);
    }

    fn portal_ident_go(&mut self, id: &str, cx: &mut Context<Self>) {
        let row = self.portal.portals.as_ref().and_then(|(l, _)| l.iter().find(|c| c.id == id)).map(|c| c.row.clone());
        if let Some(row) = row {
            self.portal_ident_load(id, &row);
            self.portal_fetch_images(cx);
        }
        cx.notify();
    }

    pub fn portal_ident_set(&mut self, f: impl FnOnce(&mut Identity), cx: &mut Context<Self>) {
        f(&mut self.portal.ident_draft);
        cx.notify();
    }

    /// «Guardar»: el cliente la ve al abrir su app.
    pub fn portal_ident_save(&mut self, cx: &mut Context<Self>) {
        let ident = self.portal_ident_now(cx);
        if ident.name.trim().is_empty() {
            self.push_toast("El portal necesita un nombre.", Tone::Warning, cx);
            return;
        }
        if self.portal.ident_saving {
            return;
        }
        self.portal.ident_saving = true;
        cx.notify();
        let id = self.portal.ident_id.clone();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::save_identity(&c, &id, &ident))?;
                block(pio::load_portals(&c))
            },
            |this, r, cx| {
                this.portal.ident_saving = false;
                match r {
                    Ok(p) => {
                        // Lo guardado pasa a ser lo de partida, sin tocar lo que se está escribiendo.
                        this.portal.ident_orig = Some(this.portal_ident_now(cx));
                        this.portal.portals = Some(p);
                        this.portal_fetch_images(cx);
                        this.push_toast("Identidad guardada: el cliente la ve al abrir su app", Tone::Success, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }
}

/* ── Documentos en la app del cliente (`PortalPublish` del editor) ─────── */

impl SchwarckApp {
    /// Mira cómo está la hoja abierta en la app de su cliente (`key` es `id|cliente`).
    pub(crate) fn ed_portal_load(&mut self, key: String, customer: String, doc_id: String, cx: &mut Context<Self>) {
        use crate::doc_editor::EdPortal;
        self.doc_edit.portal = Some((key.clone(), EdPortal::Loading));
        self.portal_job(
            cx,
            move |db, _| {
                // Sin sesión guardada no hay cuenta del estudio; con ella, un fallo es de la red.
                if !matches!(db.load_auth_session(), Ok(Some(ref s)) if !s.access_token.is_empty()) {
                    return Ok(pio::DocPortal::NoStudio);
                }
                let c = conn_of(&db)?;
                block(pio::doc_portal(&c, &customer, &doc_id))
            },
            move |this, r, _cx| {
                if this.doc_edit.portal.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
                    return;
                }
                this.doc_edit.portal = Some((key, r.map_or_else(EdPortal::Error, EdPortal::Ready)));
            },
        );
    }

    /// «Publicar en su portal»: le llega el aviso y la ve (y la paga o la firma) en su app. Si la
    /// hoja aún no tiene enlace público, se crea uno sin contraseña ni caducidad, como en la web.
    pub(crate) fn ed_portal_publish(&mut self, cx: &mut Context<Self>) {
        use crate::doc_editor::EdPortal;
        let Some((key, EdPortal::Ready(pio::DocPortal::Ready { portal_id, portal_name, .. }))) = self.doc_edit.portal.clone() else { return };
        let Some(id) = self.doc_edit.id.clone() else { return };
        if self.doc_edit.portal_busy {
            return;
        }
        if self.doc_edit.dirty {
            self.ed_save_now(cx);
        }
        let token = schwarck_core::editor::text_of(self.doc_edit.doc.pointer("/share/token"));
        if token.is_empty() {
            match self.db.create_doc_share(&id, "", 0) {
                Ok(Ok(share)) => self.ed_change(cx, move |d, _| {
                    d["share"] = share;
                    if schwarck_core::editor::text_of(d.get("status")) == "draft" {
                        d["status"] = serde_json::json!("sent");
                    }
                }),
                Ok(Err(msg)) => return self.push_toast(msg, Tone::Danger, cx),
                Err(e) => return self.push_toast(format!("No se pudo crear su enlace: {e}"), Tone::Danger, cx),
            }
        }
        let Some(rec) = self.snapshot.docs.iter().find(|d| d.id == id).cloned() else { return };
        if rec.number.trim().is_empty() {
            return self.push_toast("Guárdalo primero: necesita número.", Tone::Warning, cx);
        }
        self.doc_edit.portal_busy = true;
        cx.notify();
        // El enlace nuevo (y la hoja) suben ya, para que se abra desde su app.
        self.trigger_sync(cx);
        self.portal_job(
            cx,
            move |db, _| block(pio::publish_doc(&conn_of(&db)?, &rec, &portal_id)),
            move |this, r, cx| {
                this.doc_edit.portal_busy = false;
                match r {
                    Ok(()) => {
                        if let Some((k, EdPortal::Ready(pio::DocPortal::Ready { published, .. }))) = this.doc_edit.portal.as_mut()
                            && *k == key
                        {
                            *published = true;
                        }
                        this.push_toast(format!("Publicada en el portal de {portal_name}"), Tone::Success, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }

    /// «Quitar de su portal»: deja de verla en su app (el enlace público sigue como esté).
    pub(crate) fn ed_portal_unpublish(&mut self, cx: &mut Context<Self>) {
        use crate::doc_editor::EdPortal;
        let Some((key, EdPortal::Ready(pio::DocPortal::Ready { .. }))) = self.doc_edit.portal.clone() else { return };
        let Some(id) = self.doc_edit.id.clone() else { return };
        if self.doc_edit.portal_busy {
            return;
        }
        self.doc_edit.portal_busy = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| block(pio::unpublish_doc(&conn_of(&db)?, &id)),
            move |this, r, cx| {
                this.doc_edit.portal_busy = false;
                match r {
                    Ok(()) => {
                        if let Some((k, EdPortal::Ready(pio::DocPortal::Ready { published, .. }))) = this.doc_edit.portal.as_mut()
                            && *k == key
                        {
                            *published = false;
                        }
                        this.push_toast("Quitada de su portal", Tone::Default, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }
}

/* ── Conversaciones: el chat, los hilos y los comentarios de la app ─────── */

impl SchwarckApp {
    /// Trae las conversaciones de todos los portales (lo que el estudio ve en la app).
    pub fn portal_load_chat(&mut self, cx: &mut Context<Self>) {
        self.portal_job(
            cx,
            |db, _| block(pio::load_chat(&conn_of(&db)?)),
            |this, r, cx| match r {
                Ok(d) => {
                    this.portal.chat = Some(d);
                    this.portal.chat_error.clear();
                    this.portal_chat_mark_read(cx);
                    this.portal_fetch_images(cx);
                }
                Err(e) => this.portal.chat_error = e,
            },
        );
    }

    /// Abre una conversación (y la marca como leída, como al entrar en ella en la app).
    pub fn portal_chat_open(&mut self, client_id: &str, target: &str, target_id: &str, cx: &mut Context<Self>) {
        self.portal.menu = None;
        self.portal.chat_open = Some((client_id.to_string(), target.to_string(), target_id.to_string()));
        self.portal_chat_mark_read(cx);
        self.portal_fetch_images(cx);
        self.portal.chat_scroll.scroll_to_bottom();
        cx.notify();
    }

    /// «Visto»: hasta el último mensaje de la conversación abierta.
    fn portal_chat_mark_read(&mut self, cx: &mut Context<Self>) {
        let Some((client, target, tid)) = self.portal.chat_open.clone() else { return };
        let Some(data) = self.portal.chat.as_mut() else { return };
        let key = pt::thread_key(&target, &tid);
        let Some(last) = data.msgs.iter().filter(|m| m.client_id == client && m.thread_key() == key).map(|m| m.created_at.clone()).max() else { return };
        if data.reads.get(&(client.clone(), key.clone())).is_some_and(|r| *r >= last) {
            return;
        }
        data.reads.insert((client.clone(), key.clone()), last.clone());
        self.portal_job(cx, move |db, _| block(pio::mark_chat_read(&conn_of(&db)?, &client, &key, &last)), |_, _, _| {});
    }

    /// Contestar como estudio en la conversación abierta.
    pub fn portal_chat_send(&mut self, cx: &mut Context<Self>) {
        let text = self.portal.chat_input.read(cx).value().trim().to_string();
        let Some((client, target, tid)) = self.portal.chat_open.clone() else { return };
        if text.is_empty() || self.portal.chat_sending {
            return;
        }
        let author = {
            let name = self.pdf_brand().name;
            if name.trim().is_empty() { "Estudio".to_string() } else { name }
        };
        self.portal.chat_sending = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| block(pio::send_comment(&conn_of(&db)?, &client, &target, &tid, &text, &author)),
            |this, r, cx| {
                this.portal.chat_sending = false;
                match r {
                    Ok(msg) => {
                        this.portal.chat_clear = true;
                        if let Some(data) = this.portal.chat.as_mut() {
                            data.reads.insert((msg.client_id.clone(), msg.thread_key()), msg.created_at.clone());
                            data.msgs.insert(0, msg);
                        }
                        this.portal.chat_scroll.scroll_to_bottom();
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
    }
}

/* ── Adjuntos del chat ─────────────────────────────────────────────────── */

impl SchwarckApp {
    fn chat_author(&self) -> String {
        let name = self.pdf_brand().name;
        if name.trim().is_empty() { "Estudio".to_string() } else { name }
    }

    /// «Adjuntar» › «Foto o imagen» o «Archivo o PDF»: se elige del equipo y se manda. Una foto va
    /// en el mensaje (como las del teléfono); un archivo se comparte en Recursos de su app y el
    /// mensaje lo avisa.
    pub fn portal_chat_attach(&mut self, photo: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.portal.chat_attach = false;
        let Some((client, target, tid)) = self.portal.chat_open.clone() else { return };
        if self.portal.chat_sending {
            return;
        }
        let text = self.portal.chat_input.read(cx).value().trim().to_string();
        let author = self.chat_author();
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = cx.background_executor().spawn(async move { crate::files::read_picked(&path) }).await;
            let _ = weak.update_in(cx, move |this, _w, cx| {
                let (name, bytes) = match read {
                    Ok(v) => v,
                    Err(e) => return this.push_toast(e, Tone::Danger, cx),
                };
                if bytes.len() as u64 > 25 * 1024 * 1024 {
                    return this.push_toast("Pesa más de 25 MB: compártelo con un enlace.", Tone::Danger, cx);
                }
                let image = pt::image_mime(&bytes);
                if photo && image.is_none() {
                    return this.push_toast("Elige una imagen PNG, JPG, WebP o GIF.", Tone::Danger, cx);
                }
                this.portal.chat_sending = true;
                cx.notify();
                let tag = format!("{:x}", now_ms());
                this.portal_job(
                    cx,
                    move |db, _| {
                        let c = conn_of(&db)?;
                        if let Some(mime) = image.filter(|_| photo) {
                            let path = pt::chat_file_path(&client, &name, &tag);
                            block(c.client.upload_object(pt::PORTAL_BUCKET, &path, bytes, mime, false))?;
                            block(pio::send_photos(&c, &client, &target, &tid, &text, &author, &[(path, name.clone(), mime.to_string())]))
                        } else {
                            let mime = image.unwrap_or_else(|| pt::file_mime(&name));
                            let path = pt::resource_path(&client, &name, &tag);
                            let size = bytes.len() as u64;
                            block(c.client.upload_object(pt::PORTAL_BUCKET, &path, bytes, mime, false))?;
                            let title = name.rsplit_once('.').map(|(t, _)| t.to_string()).unwrap_or_else(|| name.clone());
                            block(pio::share_resource(&c, &client, &title, &path, &name, size, mime))?;
                            let note = format!("Te compartí «{name}»: lo tienes en Recursos de tu app.");
                            let body = if text.is_empty() { note } else { format!("{text}\n\n{note}") };
                            block(pio::send_comment(&c, &client, &target, &tid, &body, &author))
                        }
                    },
                    |this, r, cx| this.portal_chat_sent(r, cx),
                );
            });
        })
        .detach();
    }

    /// «Adjuntar» › un documento: se publica en Documentos de su app y el mensaje lo avisa.
    pub fn portal_chat_send_doc(&mut self, doc_id: &str, cx: &mut Context<Self>) {
        self.portal.chat_attach = false;
        let Some((client, target, tid)) = self.portal.chat_open.clone() else { return };
        let Some(doc) = self.snapshot.docs.iter().find(|d| d.id == doc_id).cloned() else { return };
        if self.portal.chat_sending {
            return;
        }
        let text = self.portal.chat_input.read(cx).value().trim().to_string();
        let author = self.chat_author();
        let label = format!("{} {}", crate::doc_editor::title_of(&doc.doc_type), doc.number).trim().to_string();
        self.portal.chat_sending = true;
        cx.notify();
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(pio::publish_doc(&c, &doc, &client))?;
                let note = format!("Te envié {label}: la tienes en Documentos de tu app.");
                let body = if text.is_empty() { note } else { format!("{text}\n\n{note}") };
                block(pio::send_comment(&c, &client, &target, &tid, &body, &author))
            },
            |this, r, cx| this.portal_chat_sent(r, cx),
        );
    }

    /// Lo que pasa al mandar algo: el mensaje entra en la conversación y se limpia el campo.
    fn portal_chat_sent(&mut self, r: Result<pt::ChatMsg, String>, cx: &mut Context<Self>) {
        self.portal.chat_sending = false;
        match r {
            Ok(msg) => {
                self.portal.chat_clear = true;
                if let Some(data) = self.portal.chat.as_mut() {
                    data.reads.insert((msg.client_id.clone(), msg.thread_key()), msg.created_at.clone());
                    data.msgs.insert(0, msg);
                }
                self.portal_fetch_images(cx);
                self.portal.chat_scroll.scroll_to_bottom();
            }
            Err(e) => self.push_toast(e, Tone::Danger, cx),
        }
        cx.notify();
    }

    /// Abre una foto del chat con un enlace firmado de una hora.
    pub fn portal_chat_open_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.spawn_supabase(
            cx,
            move |c, _db| {
                let path = path.clone();
                async move { c.sign_object(pt::PORTAL_BUCKET, &path, 3600).await }
            },
            |this, res, cx| match res {
                Ok(url) => cx.open_url(&url),
                Err(e) => this.push_toast(e, Tone::Danger, cx),
            },
        );
    }
}

/* ── Imágenes de la marca: el logo y la imagen del inicio ──────────────── */

/// Una imagen bajada o recién subida, lista para pintarse (PNG, JPG, WebP, GIF o SVG).
pub(crate) fn image_of(bytes: Vec<u8>) -> Option<Arc<gpui::Image>> {
    use gpui::ImageFormat as F;
    let format = match pt::image_mime(&bytes)? {
        "image/png" => F::Png,
        "image/jpeg" => F::Jpeg,
        "image/webp" => F::Webp,
        "image/gif" => F::Gif,
        _ => F::Svg,
    };
    Some(Arc::new(gpui::Image::from_bytes(format, bytes)))
}

/// Cuántas fotos de una conversación se bajan para verlas dentro de sus mensajes.
const CHAT_PHOTOS: usize = 30;

/// Una ruta del bucket `portal` (las direcciones completas no se bajan con la sesión).
fn bucket_path(v: &str) -> bool {
    !v.is_empty() && !v.contains("://") && !v.contains("..")
}

impl SchwarckApp {
    /// La imagen de una ruta del bucket `portal`, si ya está en el equipo.
    pub fn portal_image(&self, path: &str) -> Option<Arc<gpui::Image>> {
        if path.is_empty() {
            return None;
        }
        self.portal.images.get(path).cloned().flatten()
    }

    /// Baja con la sesión del estudio lo que falte: los logos de los portales y el logo y la
    /// imagen del inicio del que se edita (antes lo hacía la web con enlaces firmados).
    pub fn portal_fetch_images(&mut self, cx: &mut Context<Self>) {
        let mut want: Vec<String> = Vec::new();
        if let Some((clients, _)) = &self.portal.portals {
            want.extend(clients.iter().map(|c| c.logo_url.clone()));
        }
        if let Some((clients, _, _)) = &self.portal.access {
            want.extend(clients.iter().map(|c| c.logo_url.clone()));
        }
        if let Some(o) = &self.portal.ident_orig {
            want.push(o.logo_url.clone());
            want.push(o.cover.clone());
        }
        want.push(self.portal.ident_draft.logo_url.clone());
        want.push(self.portal.ident_draft.cover.clone());
        // Las fotos de la conversación abierta (las de los mensajes más nuevos).
        if let (Some((client, target, tid)), Some(data)) = (&self.portal.chat_open, &self.portal.chat) {
            let key = pt::thread_key(target, tid);
            let mut msgs: Vec<&pt::ChatMsg> = data.msgs.iter().filter(|m| m.client_id == *client && m.thread_key() == key && !m.files.is_empty()).collect();
            msgs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            want.extend(msgs.into_iter().flat_map(|m| m.files.iter().map(|(p, _)| p.clone())).take(CHAT_PHOTOS));
        }
        want.retain(|p| bucket_path(p));
        want.sort();
        want.dedup();
        want.retain(|p| !self.portal.images.contains_key(p) && !self.portal.images_pending.contains(p));
        if want.is_empty() {
            return;
        }
        self.portal.images_pending.extend(want.iter().cloned());
        let list = want.clone();
        self.spawn_supabase(
            cx,
            move |client, _db| {
                let list = list.clone();
                async move {
                    let mut out: Vec<(String, Option<Vec<u8>>)> = Vec::new();
                    let mut first_err = None;
                    for path in list {
                        match client.download_object(pt::PORTAL_BUCKET, &path).await {
                            Ok(bytes) => out.push((path, Some(bytes))),
                            Err(e) => {
                                first_err.get_or_insert(e);
                                out.push((path, None));
                            }
                        }
                    }
                    // Si no bajó ninguna, que se vea el error (y, si la sesión caducó, se renueve).
                    match first_err {
                        Some(e) if out.iter().all(|(_, b)| b.is_none()) => Err(e),
                        _ => Ok(out),
                    }
                }
            },
            move |this, r, cx| {
                for p in &want {
                    this.portal.images_pending.remove(p);
                }
                if let Ok(list) = r {
                    for (path, bytes) in list {
                        this.portal.images.insert(path, bytes.and_then(image_of));
                    }
                }
                cx.notify();
            },
        );
    }

    /// «Subir» o «Cambiar» el logo (`logo`) o la imagen del inicio (`cover`) del portal que se
    /// edita: se elige del equipo y sube al bucket `portal`; luego hay que «Guardar».
    pub fn portal_pick_image(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let client_id = self.portal.ident_id.clone();
        if self.portal.ident_uploading.is_some() || client_id.is_empty() {
            return;
        }
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = cx.background_executor().spawn(async move { crate::files::read_picked(&path) }).await;
            let _ = weak.update_in(cx, move |this, _window, cx| this.portal_upload_image(kind, &client_id, read, cx));
        })
        .detach();
    }

    /// Sube la imagen elegida y la deja puesta en el borrador de la identidad.
    pub fn portal_upload_image(&mut self, kind: &'static str, client_id: &str, read: Result<(String, Vec<u8>), String>, cx: &mut Context<Self>) {
        let (name, bytes) = match read {
            Ok(v) => v,
            Err(e) => return self.push_toast(e, Tone::Danger, cx),
        };
        if bytes.len() as u64 > pt::BRAND_IMAGE_MAX {
            return self.push_toast("La imagen pesa más de 8 MB.", Tone::Danger, cx);
        }
        let Some(mime) = pt::image_mime(&bytes) else {
            return self.push_toast("Elige una imagen PNG, JPG, WebP, GIF o SVG.", Tone::Danger, cx);
        };
        let path = pt::brand_image_path(client_id, kind, &name, &format!("{:x}", now_ms()));
        self.portal.ident_uploading = Some(kind);
        cx.notify();
        let (up_path, up_bytes) = (path.clone(), bytes.clone());
        let client_id = client_id.to_string();
        self.spawn_supabase(
            cx,
            move |client, _db| {
                let (path, bytes) = (up_path.clone(), up_bytes.clone());
                async move { client.upload_object(pt::PORTAL_BUCKET, &path, bytes, mime, false).await }
            },
            move |this, r, cx| {
                this.portal.ident_uploading = None;
                match r {
                    Ok(()) => {
                        this.portal.images.insert(path.clone(), image_of(bytes));
                        if this.portal.ident_id == client_id {
                            this.portal_ident_set(
                                move |d| {
                                    if kind == "logo" {
                                        d.logo_url = path;
                                    } else {
                                        d.cover = path;
                                        d.hero = "imagen".into();
                                    }
                                },
                                cx,
                            );
                            this.push_toast("Imagen lista. Guarda para que la vea el cliente.", Tone::Success, cx);
                        } else {
                            this.push_toast("La imagen se subió, pero cambiaste de portal: súbela en el suyo.", Tone::Warning, cx);
                        }
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
                cx.notify();
            },
        );
    }

    /// «Quitar» el logo o la imagen del inicio (al guardar, el portal se queda sin ella).
    pub fn portal_clear_image(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        self.portal_ident_set(
            |d| {
                if kind == "logo" {
                    d.logo_url.clear();
                } else {
                    d.cover.clear();
                }
            },
            cx,
        );
    }
}

/* ── Pantalla ──────────────────────────────────────────────────────────── */

pub fn render_portal(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    // «Abrir el portal» con el menú de las demos: un solo botón partido, como en la web.
    let open_btn = group_segment_button_edge("pt-open", Some(IconName::ArrowUpRightFromSquare), Some("Abrir el portal".into()), BtnVariant::Primary, BtnSize::Md, SegmentEdge::Left, p)
        .on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(&pt::portal_home_url())));
    let more = group_segment_button_edge("pt-open-more", Some(IconName::ChevronDown), None, BtnVariant::Primary, BtnSize::Md, SegmentEdge::Right, p)
        .tip("Otras formas de abrirlo", p)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("open".into(), cx)));
    let split = button_group(vec![open_btn.into_any_element(), button_group_separator(true, p).into_any_element(), more.into_any_element()], BtnVariant::Primary, p);
    let mut actions = div().relative().flex().items_center().child(split);
    if ui.menu.as_deref() == Some("open") {
        let rows: Vec<AnyElement> = pt::demo_links()
            .into_iter()
            .enumerate()
            .map(|(i, (url, label, desc))| {
                menu_row(format!("pt-demo-{i}"), Some(if i == 0 { IconName::Star } else { IconName::Smartphone }), label, Some(desc), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.menu = None;
                        cx.open_url(&url);
                    }))
                    .into_any_element()
            })
            .collect();
        actions = actions.child(div().absolute().top(px(40.0)).right_0().child(below_end(ui.seq, 0.0, panel_box(260.0, rows, p))));
    }
    let header = page_header("CRECER", "Portal de clientes", "La app de cada cliente: quién entra, qué puede hacer, cómo se ve y lo que te piden.", Some(actions.into_any_element()), p);

    let body: AnyElement = match &ui.conn {
        Conn::Checking => div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().text_sm().text_color(p.muted).child("Entrando como administrador…"))
            .child(skeleton_box("pt-sk-conn", 900.0, 160.0, 24.0, p))
            .into_any_element(),
        Conn::Out(why) => connect_card(why, p, cx),
        Conn::Ready(email) => {
            let idx = TABS.iter().position(|(k, _)| *k == ui.tab).unwrap_or(0);
            let icon_of = |k: &str| match k {
                "chat" => IconName::Comment,
                "clientes" => IconName::Smartphone,
                "accesos" => IconName::Persons,
                "identidad" => IconName::Palette,
                _ => IconName::Bell,
            };
            let items: Vec<AnyElement> = TABS
                .iter()
                .enumerate()
                .map(|(i, &(k, l))| {
                    tab_item(ElementId::Name(format!("pt-tab-{k}").into()), Some(icon_of(k)), l, i == idx, TabsVariant::Track, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_go_tab(k, cx)))
                        .into_any_element()
                })
                .collect();
            let (controls, view): (Option<AnyElement>, AnyElement) = match ui.tab {
                "chat" => conversaciones(app, p, cx),
                "clientes" => (None, portales(app, p, cx)),
                "accesos" => (None, accesos(app, email, p, cx)),
                "identidad" => (None, identidad(app, p, cx)),
                // «Personalizar» a la derecha de las pestañas; personalizando, «Listo» está en su barra.
                _ => ((app.boards.editing != Some("portal")).then(|| crate::board::edit_button(app, "portal", p, cx)), resumen(app, p, cx)),
            };
            let bar = div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(sliding_tabs(&app.tabs_reg, "pt-tabs", idx, TabsVariant::Track, items, p))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .text_xs()
                        .text_color(p.muted)
                        .children(controls)
                        .child(soft_chip("Conectado", Tone::Success, p))
                        .child(email.clone())
                        .child(
                            icon_button("pt-reload", IconName::ArrowRotateRight, BtnVariant::Ghost, BtnSize::Sm, p)
                                .tip(if ui.loading { "Cargando…" } else { "Volver a cargar" }, p)
                                .when(!ui.loading, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_reload_tab(cx))))
                                .when(ui.loading, |b| b.opacity(0.5)),
                        ),
                );
            div().flex().flex_col().gap(px(16.0)).child(bar.debug_selector(|| "pt-bar".to_string())).child(view).into_any_element()
        }
    };
    div().w_full().flex().flex_col().gap(px(24.0)).child(header).child(body).into_any_element()
}

/// `Connect`: sin la cuenta del estudio no se ve nada de los portales.
fn connect_card(why: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let point = |ico: IconName, text: &str| {
        div().flex().gap(px(8.0)).text_sm().text_color(p.fg).child(div().mt(px(2.0)).text_color(p.muted).child(icon(ico, 16.0, p.muted))).child(text.to_string())
    };
    let left = div()
        .flex()
        .flex_1()
        .min_w(px(260.0))
        .flex_col()
        .gap(px(12.0))
        .child(icon(IconName::ShieldCheck, 32.0, p.accent))
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Conecta tu cuenta del estudio"))
        .child(div().text_sm().text_color(p.muted).child("Es la cuenta con la que administras los portales y entras en la app de tu teléfono en modo estudio."))
        .child(point(IconName::Persons, "Lo que te piden tus clientes, convertido en tareas."))
        .child(point(IconName::ArrowRotateRight, "Proyectos, documentos y datos al día en cada portal."))
        .child(point(IconName::Smartphone, "El trabajo de hoy, directo al reporte de cada cliente."));
    let right = div()
        .flex()
        .flex_1()
        .min_w(px(260.0))
        .flex_col()
        .gap(px(12.0))
        .when(!why.is_empty(), |d| d.child(hero_alert(Tone::Warning, why.to_string(), None, None, p)))
        .child(div().text_sm().text_color(p.muted).child(
            "Entra con el correo y la contraseña de tu cuenta del estudio: la misma con la que entras en la app del teléfono en modo estudio. Si alguien del equipo aún no tiene la suya, se la creas aquí, en Accesos › Nueva cuenta, una vez dentro.",
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(hero_button_md("pt-login", None, "Entrar", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::Login, w, cx))))
                .child(hero_button_md("pt-retry", Some(IconName::ArrowRotateRight), "Volver a probar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_refresh(cx)))),
        );
    surface_card(p).p(px(24.0)).flex().flex_wrap().gap(px(24.0)).child(left).child(right).into_any_element()
}

/* ── Conversaciones ────────────────────────────────────────────────────── */

/// El portal de una conversación: su nombre, su color y su logo (si ya están cargados).
fn chat_portal(app: &SchwarckApp, client_id: &str, p: Palette) -> (String, gpui::Hsla, String) {
    let ui = &app.portal;
    let found = ui
        .portals
        .as_ref()
        .and_then(|(l, _)| l.iter().find(|c| c.id == client_id))
        .or_else(|| ui.access.as_ref().and_then(|(l, _, _)| l.iter().find(|c| c.id == client_id)))
        .or_else(|| ui.summary.as_ref().and_then(|s| s.clients.iter().find(|c| c.id == client_id)));
    let name = found
        .map(|c| c.name.clone())
        .or_else(|| ui.chat.as_ref().and_then(|d| d.portal_names.get(client_id).cloned()))
        .unwrap_or_else(|| "Portal".into());
    let accent = found.map(|c| c.accent.as_str()).filter(|a| !a.is_empty()).map_or(p.accent, hexc);
    (name, accent, found.map(|c| c.logo_url.clone()).unwrap_or_default())
}

/// El chat de la app desde el escritorio: todas las conversaciones de todos los portales (el chat
/// directo y los comentarios de piezas, peticiones, anuncios, trabajos y reuniones), para leerlas
/// y contestar como estudio.
/// Conversaciones: devuelve sus controles (los filtros y «Escribir a un portal», que van a la
/// derecha de las pestañas, como «Personalizar» en el Resumen) y la vista.
fn conversaciones(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> (Option<AnyElement>, AnyElement) {
    let ui = &app.portal;
    if !ui.chat_error.is_empty() && ui.chat.is_none() {
        return (None, div().text_sm().text_color(p.danger).child(ui.chat_error.clone()).into_any_element());
    }
    let Some(data) = &ui.chat else {
        return (None, skeleton_box("pt-sk-chat", 1100.0, 420.0, 24.0, p).into_any_element());
    };
    let now = now_ms();
    let all = data.threads();
    let unread_total: usize = all.iter().map(|t| t.unread).sum();
    let shown: Vec<&pt::ChatThread> = all.iter().filter(|t| !ui.chat_unread_only || t.unread > 0).collect();
    let wide = app.view_w >= 1024.0;

    // Arriba: «Todas» / «Sin leer» y «Escribir a un portal».
    let filter_idx = usize::from(ui.chat_unread_only);
    let filter_items: Vec<AnyElement> = [("all", "Todas".to_string()), ("unread", if unread_total > 0 { format!("Sin leer · {unread_total}") } else { "Sin leer".into() })]
        .into_iter()
        .enumerate()
        .map(|(i, (k, label))| {
            tab_item(ElementId::Name(format!("pt-chat-f-{k}").into()), None, label, i == filter_idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.portal.chat_unread_only = i == 1;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let mut new_cell = div().relative().child(
        hero_button_md("pt-chat-new", Some(IconName::Plus), "Escribir a un portal", BtnVariant::Secondary, p)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("chat-new".into(), cx))),
    );
    if ui.menu.as_deref() == Some("chat-new") {
        let mut names: Vec<(&String, &String)> = data.portal_names.iter().collect();
        names.sort_by(|a, b| a.1.cmp(b.1));
        let rows: Vec<AnyElement> = if names.is_empty() {
            vec![div().p(px(10.0)).text_sm().text_color(p.muted).child("Todavía no hay portales.").into_any_element()]
        } else {
            names
                .into_iter()
                .map(|(id, name)| {
                    let id = id.clone();
                    menu_row(format!("pt-chat-n-{id}"), Some(IconName::Comment), name, Some("Chat directo"), false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_chat_open(&id, "portal", &id, cx)))
                        .into_any_element()
                })
                .collect()
        };
        new_cell = new_cell.child(div().absolute().top(px(40.0)).right_0().child(below_end(ui.seq, 0.0, panel_box(260.0, rows, p))));
    }
    let top = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(sliding_tabs(&app.tabs_reg, "pt-chat-filter", filter_idx, TabsVariant::Track, filter_items, p))
        .child(new_cell);

    // La lista de conversaciones.
    let open_key = ui.chat_open.as_ref().map(|(c, t, id)| (c.clone(), pt::thread_key(t, id)));
    let list_body: AnyElement = if shown.is_empty() {
        let (title, text) = if ui.chat_unread_only {
            ("Nada sin leer", "Lo que te escriban tus clientes aparece aquí hasta que lo leas.")
        } else {
            ("Todavía no hay conversaciones", "Cuando un cliente comente una pieza, una petición o un anuncio, o te escriba al chat, aparece aquí para contestarle.")
        };
        empty_state(IconName::Comment, title, text, None, p).into_any_element()
    } else {
        let mut col = div().flex().flex_col().gap(px(2.0));
        for (i, t) in shown.iter().enumerate() {
            let (portal, accent, logo) = chat_portal(app, &t.client_id, p);
            let selected = open_key.as_ref().is_some_and(|(c, k)| *c == t.client_id && *k == t.key);
            let preview = if t.last.from_studio { format!("Tú: {}", t.last.text()) } else { t.last.text() };
            let (cid, target, tid) = (t.client_id.clone(), t.target.clone(), t.target_id.clone());
            let hover = p.surface_secondary;
            let row = div()
                .id(ElementId::Name(format!("pt-th-{i}").into()))
                .relative()
                .flex()
                .items_center()
                .gap(px(10.0))
                .rounded(px(16.0))
                .px(px(8.0))
                .py(px(8.0))
                .when(selected, |d| d.bg(p.surface_secondary))
                .hover(move |s| s.bg(hover))
                .child(portal_mark(app.portal_image(&logo), &portal, accent, 36.0, 10.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().min_w(px(0.0)).flex_1().truncate().text_sm().font_weight(if t.unread > 0 { FontWeight::BOLD } else { FontWeight::SEMIBOLD }).text_color(p.fg).child(t.title.clone()))
                                .child(div().flex_none().text_size(px(10.0)).text_color(p.muted).child(pt::ago(&t.last.created_at, now))),
                        )
                        .child(div().truncate().text_xs().text_color(p.muted).child(format!("{portal} · {}", pt::target_label(&t.target))))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().min_w(px(0.0)).flex_1().truncate().text_xs().text_color(if t.unread > 0 { p.fg } else { p.muted }).child(preview))
                                .when(t.unread > 0, |d| {
                                    d.child(div().flex_none().min_w(px(18.0)).h(px(18.0)).px(px(5.0)).rounded_full().bg(p.accent).flex().items_center().justify_center().text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(p.accent_fg).child(t.unread.to_string()))
                                }),
                        ),
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_chat_open(&cid, &target, &tid, cx)))
                .pressable(None, 16.0, p);
            col = col.child(animate_row_enter(ElementId::Name(format!("pt-th-in-{}-{}", t.client_id, t.key).into()), i, row));
        }
        col.into_any_element()
    };
    let list = widget_pro(
        "Conversaciones",
        Some(format!("{} · {} sin leer", pt::plural(all.len(), "conversación", "conversaciones"), unread_total).into()),
        None,
        true,
        list_body,
        p,
    );

    // La conversación abierta.
    let convo: Option<Div> = ui.chat_open.as_ref().map(|(client, target, tid)| {
        let key = pt::thread_key(target, tid);
        let mut msgs: Vec<&pt::ChatMsg> = data.msgs.iter().filter(|m| m.client_id == *client && m.thread_key() == key).collect();
        msgs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let (portal, _, _) = chat_portal(app, client, p);
        let title = all.iter().find(|t| t.client_id == *client && t.key == key).map(|t| t.title.clone()).unwrap_or_else(|| if target == "portal" { portal.clone() } else { pt::target_label(target).to_string() });
        let url = pt::portal_url(client, "");
        let action = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .when(!wide, |d| {
                d.child(
                    icon_button("pt-chat-back", IconName::ArrowLeft, BtnVariant::Ghost, BtnSize::Sm, p).tip("Volver a la lista", p).on_click(cx.listener(|this, _ev, _w, cx| {
                        this.portal.chat_open = None;
                        cx.notify();
                    })),
                )
            })
            .child(icon_button("pt-chat-app", IconName::ArrowUpRightFromSquare, BtnVariant::Ghost, BtnSize::Sm, p).tip("Abrir en su app", p).on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url))));
        let mut lines = div().flex().flex_col().gap(px(10.0)).p(px(4.0));
        if msgs.is_empty() {
            lines = lines.child(div().py(px(24.0)).text_center().text_sm().text_color(p.muted).child("Todavía no hay mensajes. Escribe el primero: le llega el aviso en su app."));
        }
        for m in &msgs {
            let mine = m.from_studio;
            let bubble = div()
                .max_w(gpui::relative(0.78))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .rounded(px(18.0))
                .px(px(12.0))
                .py(px(8.0))
                .bg(if mine { p.accent.opacity(0.14) } else { p.surface_secondary })
                .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(if m.author.is_empty() { if mine { "Estudio".to_string() } else { "Cliente".to_string() } } else { m.author.clone() }))
                .when(!m.body.trim().is_empty() || m.files.is_empty(), |d| d.child(div().text_sm().text_color(p.fg).child(m.text())))
                .children(m.files.iter().enumerate().map(|(fi, (path, name))| {
                    let open = path.clone();
                    // Ya bajada: la foto dentro del mensaje (pulsarla la abre entera).
                    if let Some(image) = app.portal_image(path) {
                        return div()
                            .id(ElementId::Name(format!("pt-chat-f-{}-{fi}", m.id).into()))
                            .debug_selector(|| "pt-chat-photo".into())
                            .mt(px(4.0))
                            .w(px(240.0))
                            .h(px(180.0))
                            .max_w_full()
                            .rounded(px(14.0))
                            .overflow_hidden()
                            .bg(p.surface_tertiary)
                            .cursor_pointer()
                            .child(gpui::StyledImage::object_fit(gpui::img(image), gpui::ObjectFit::Cover).size_full().rounded(px(14.0)))
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_chat_open_file(open.clone(), cx)));
                    }
                    div()
                        .id(ElementId::Name(format!("pt-chat-f-{}-{fi}", m.id).into()))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .mt(px(4.0))
                        .rounded(px(12.0))
                        .bg(p.surface)
                        .px(px(10.0))
                        .py(px(6.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.surface_tertiary))
                        .child(icon(IconName::Picture, 14.0, p.muted))
                        .child(div().min_w(px(0.0)).truncate().text_xs().text_color(p.fg).child(if name.is_empty() { "Foto".to_string() } else { name.clone() }))
                        .child(icon(IconName::ArrowUpRightFromSquare, 12.0, p.muted))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_chat_open_file(open.clone(), cx)))
                }))
                .child(div().text_size(px(10.0)).text_color(p.muted).child(pt::ago(&m.created_at, now)));
            lines = lines.child(div().w_full().flex().when(mine, |d| d.justify_end()).child(bubble));
        }
        let scroll = div().id("pt-chat-scroll").track_scroll(&ui.chat_scroll).overflow_y_scroll().h(px(420.0)).child(lines);
        let focused = app.focused_input == Some(ui.chat_input.entity_id());
        let input = Input::new(&ui.chat_input).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element();
        let typed = !ui.chat_input.read(cx).value().trim().is_empty();
        let sending = ui.chat_sending;
        // «Adjuntar»: una foto, un archivo o PDF (va a Recursos) o un documento de su cliente.
        let customer = app
            .portal
            .portals
            .as_ref()
            .and_then(|(list, _)| list.iter().find(|x| x.id == *client))
            .or_else(|| app.portal.summary.as_ref().and_then(|s| s.clients.iter().find(|x| x.id == *client)))
            .map(|x| x.crm_customer_id.clone())
            .unwrap_or_default();
        let mut docs: Vec<&schwarck_core::models::DocRecord> = app
            .snapshot
            .docs
            .iter()
            .filter(|d| !customer.is_empty() && d.customer_id == customer && !d.number.trim().is_empty() && matches!(d.doc_type.as_str(), "proposal" | "quote" | "invoice"))
            .collect();
        docs.sort_by(|a, b| b.issue_date.cmp(&a.issue_date));
        let mut attach = div().relative().child(
            icon_button("pt-chat-attach", IconName::Paperclip, BtnVariant::Secondary, BtnSize::Md, p).debug_selector(|| "pt-chat-attach".into()).tip("Adjuntar", p).on_click(cx.listener(|this, _ev, _w, cx| {
                this.portal.chat_attach = !this.portal.chat_attach;
                cx.notify();
            })),
        );
        if ui.chat_attach && !sending {
            let mut rows: Vec<AnyElement> = vec![
                menu_row("pt-chat-at-photo".to_string(), Some(IconName::Picture), "Foto o imagen", Some("Se ve en el mensaje"), false, false, p).on_click(cx.listener(|this, _ev, w, cx| this.portal_chat_attach(true, w, cx))).into_any_element(),
                menu_row("pt-chat-at-file".to_string(), Some(IconName::Paperclip), "Archivo o PDF", Some("Va a Recursos de su app"), false, false, p).on_click(cx.listener(|this, _ev, w, cx| this.portal_chat_attach(false, w, cx))).into_any_element(),
            ];
            if docs.is_empty() {
                rows.push(menu_row("pt-chat-at-nodoc".to_string(), Some(IconName::FileText), "Documento o propuesta", Some("Su cliente no tiene documentos con número"), false, true, p).into_any_element());
            } else {
                rows.push(div().px(px(10.0)).pt(px(6.0)).pb(px(2.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("DOCUMENTOS Y PROPUESTAS").into_any_element());
                for d in docs.iter().take(6) {
                    let did = d.id.clone();
                    let label = format!("{} {}", crate::doc_editor::title_of(&d.doc_type), d.number).trim().to_string();
                    rows.push(menu_row(format!("pt-chat-at-doc-{}", d.id), Some(if d.doc_type == "invoice" { IconName::Receipt } else { IconName::FileText }), &label, Some("Se publica en Documentos"), false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_chat_send_doc(&did, cx))).into_any_element());
                }
            }
            attach = attach.child(div().absolute().bottom(px(44.0)).left_0().child(panel_box(280.0, rows, p).debug_selector(|| "pt-chat-menu".into())));
        }
        let composer = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(attach)
            .child(div().flex_1().min_w(px(0.0)).child(hero_field_group(input, focused, false, p)))
            .child(
                hero_button_md("pt-chat-send", Some(IconName::PaperPlane), if sending { "Enviando…" } else { "Enviar" }, BtnVariant::Primary, p)
                    .when(typed && !sending, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_chat_send(cx))))
                    .when(!typed || sending, |b| b.opacity(0.5)),
            );
        widget_pro(
            title,
            Some(format!("{portal} · {}", pt::target_label(target)).into()),
            Some(action.into_any_element()),
            false,
            div().flex().flex_col().gap(px(12.0)).child(scroll).child(composer),
            p,
        )
    });
    let body = if wide {
        let right = convo.unwrap_or_else(|| {
            widget_pro("Conversación", None, None, false, empty_state(IconName::Comment, "Elige una conversación", "A la izquierda, lo que te escriben tus clientes en su app.", None, p), p)
        });
        div().w_full().flex().items_start().gap(px(16.0)).child(div().w(px(380.0)).flex_none().child(list)).child(div().flex_1().min_w(px(0.0)).child(right))
    } else {
        match convo {
            Some(c) => div().w_full().child(c),
            None => div().w_full().child(list),
        }
    };
    (Some(top.debug_selector(|| "pt-chat-controls".to_string()).into_any_element()), body.into_any_element())
}

/* ── Resumen ───────────────────────────────────────────────────────────── */

/// Los widgets del Resumen del Portal (se ponen, se ordenan y se quitan con «Personalizar»).
pub const PORTAL_WIDGETS: &[crate::board::BoardWidget] = &[
    crate::board::BoardWidget { id: "kpis", title: "Tus portales", desc: "Activos, lo que te enviaron, peticiones y valoración.", icon: IconName::ChartColumn, sizes: &["s", "m", "l", "xl"], default_size: "xl" },
    crate::board::BoardWidget { id: "activity", title: "Actividad", desc: "Lo que te mandaron y las peticiones, semana a semana.", icon: IconName::ChartLine, sizes: &["s", "m", "l", "xl"], default_size: "l" },
    crate::board::BoardWidget { id: "people", title: "Personas por portal", desc: "Quién tiene acceso a cada portal.", icon: IconName::Persons, sizes: &["s", "m", "l"], default_size: "s" },
    crate::board::BoardWidget { id: "asks", title: "Lo que piden", desc: "Lo que te enviaron y las peticiones por revisar.", icon: IconName::Bell, sizes: &["s", "m", "l", "xl"], default_size: "m" },
    crate::board::BoardWidget { id: "sync", title: "Sincronización", desc: "Proyectos, documentos y datos de cada cliente en su portal.", icon: IconName::ArrowsRotateRight, sizes: &["s", "m", "l", "xl"], default_size: "m" },
    crate::board::BoardWidget { id: "today", title: "Hoy para mandar", desc: "Lo terminado hoy, listo para enviarlo a su portal.", icon: IconName::CircleCheck, sizes: &["s", "m", "l", "xl"], default_size: "xl" },
    crate::board::BoardWidget { id: "chat", title: "Conversaciones", desc: "Los hilos con mensajes sin leer.", icon: IconName::Comment, sizes: &["xs", "s", "m"], default_size: "s" },
    crate::board::BoardWidget { id: "ratings", title: "Valoraciones", desc: "La nota de cada portal en su último mes valorado.", icon: IconName::Star, sizes: &["xs", "s", "m"], default_size: "s" },
    crate::board::BoardWidget { id: "brands", title: "Marcas y portales", desc: "Qué marcas tienen ya su portal y crear el que falta.", icon: IconName::Palette, sizes: &["s", "m", "l"], default_size: "m" },
];

pub const PORTAL_DEFAULT: &[(&str, &str)] = &[("kpis", "xl"), ("activity", "l"), ("people", "s"), ("asks", "m"), ("sync", "m"), ("brands", "m"), ("chat", "s"), ("ratings", "s"), ("today", "xl")];

fn resumen(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    let board = crate::board::board_view(app, "portal", PORTAL_WIDGETS, PORTAL_DEFAULT, p, cx, |id, size, cx| {
        let needs_summary = matches!(id, "kpis" | "activity" | "people" | "ratings");
        if needs_summary && ui.summary.is_none() {
            return Some(div().w_full().child(skeleton_box(ElementId::Name(format!("pt-sk-{id}").into()), 1100.0, if id == "kpis" { 144.0 } else { 256.0 }, 24.0, p)));
        }
        let s = ui.summary.as_ref();
        let w: Div = match id {
            "kpis" => {
                let s = s?;
                let cell = |id: &str, label: &'static str, value: String, sub: String, tone: Option<Tone>, tab: Option<&'static str>, cx: &mut Context<SchwarckApp>| {
                    let spec = KpiSpec { label, value, sub, tone, delta: None, spark: Vec::new(), spark_color: None };
                    let c = kpi_cell(ElementId::Name(format!("pt-kpi-{id}").into()), spec, tab.is_some(), p);
                    match tab {
                        Some(t) => c.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_go_tab(t, cx))).into_any_element(),
                        None => c.into_any_element(),
                    }
                };
                let avg = s.avg();
                kpi_group_cols(
                    "Tus portales",
                    Some(div().text_xs().text_color(p.muted).child(pt::plural(s.archived(), "archivado", "archivados")).into_any_element()),
                    vec![
                        cell("act", "Portales activos", s.active().to_string(), format!("{} con acceso", pt::plural(s.people, "persona", "personas")), None, Some("clientes"), cx),
                        cell("unseen", "Te enviaron", s.unseen.to_string(), "Sin ver todavía".into(), (s.unseen > 0).then_some(Tone::Accent), None, cx),
                        cell(
                            "sent",
                            "Peticiones",
                            s.sent.to_string(),
                            match s.meetings {
                                Some(m) if m > 0 => format!("Esperan revisión · {}", pt::plural(m, "reunión pedida", "reuniones pedidas")),
                                _ => "Esperan tu revisión".into(),
                            },
                            None,
                            None,
                            cx,
                        ),
                        cell("rate", "Valoración", pt::rating_text(avg), if avg.is_some() { format!("Sobre 5 · media de {}", pt::plural(s.ratings.len(), "cliente", "clientes")) } else { "Sin valoraciones".into() }, None, None, cx),
                    ],
                    match size { "xl" => 4, "s" | "xs" => 1, _ => 2 },
                    p,
                )
            }
            "activity" => {
                let s = s?;
                let chart = composed_chart(
                    s.weeks.iter().map(|w| w.label.clone()).collect(),
                    vec![
                        ChartSeries { name: "Te enviaron".into(), kind: SeriesKind::Bar, color: p.chart_in, values: s.weeks.iter().map(|w| w.subs as f64).collect() },
                        ChartSeries { name: "Peticiones".into(), kind: SeriesKind::Bar, color: p.cat_other, values: s.weeks.iter().map(|w| w.tasks as f64).collect() },
                    ],
                    200.0,
                    false,
                    p,
                );
                widget("Actividad", Some("Lo que te mandaron y las peticiones, semana a semana".into()), None, chart, p).debug_selector(|| "pt-activity".into())
            }
            "people" => {
                let s = s?;
                let by = s.by_portal();
                let people: AnyElement = if by.iter().any(|(_, n)| *n > 0) {
                    let parts: Vec<DonutPart> = by.iter().map(|(l, n)| DonutPart { label: l.clone(), value: *n as f64, color: None }).collect();
                    donut_chart_fmt(&parts, "Accesos", None, 140.0, DonutLayout::Stack, None, vec![], &|v: f64| format!("{v:.0}"), p).into_any_element()
                } else {
                    div().text_sm().text_color(p.muted).child("Nadie con acceso todavía. Dalo en Accesos.").into_any_element()
                };
                widget("Personas por portal", None, None, people, p).debug_selector(|| "pt-people".into())
            }
            "ratings" => {
                let s = s?;
                let names: std::collections::HashMap<&str, &str> = s.clients.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect();
                let mut list = div().flex().flex_col().gap(px(8.0));
                if s.ratings.is_empty() {
                    list = list.child(div().text_sm().text_color(p.muted).child("Ningún cliente ha valorado todavía."));
                }
                let mut rs = s.ratings.clone();
                rs.sort_by(|a, b| b.avg.partial_cmp(&a.avg).unwrap_or(std::cmp::Ordering::Equal));
                for r in rs.iter().take(6) {
                    let pct = (r.avg / 5.0).clamp(0.0, 1.0) as f32;
                    list = list.child(crate::marketing_view::meter_row(names.get(r.client_id.as_str()).copied().unwrap_or("Portal"), format!("{:.1}", r.avg).replace('.', ","), pct, if r.avg >= 4.0 { p.success } else if r.avg >= 3.0 { p.warning } else { p.danger }, p));
                }
                widget("Valoraciones", Some("Sobre 5, su último mes valorado".into()), None, list, p)
            }
            "chat" => {
                let mut list = div().flex().flex_col().gap(px(2.0));
                match ui.chat.as_ref() {
                    None => {
                        list = list.child(div().text_sm().text_color(p.muted).child("Se cargan al abrir Conversaciones.")).child(div().pt(px(8.0)).child(hero_button("pt-w-chat", "Abrir conversaciones", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_go_tab("chat", cx)))));
                    }
                    Some(data) => {
                        let threads: Vec<pt::ChatThread> = data.threads().into_iter().filter(|t| t.unread > 0).collect();
                        if threads.is_empty() {
                            list = list.child(div().text_sm().text_color(p.muted).child("Todo leído."));
                        }
                        for t in threads.iter().take(5) {
                            let (cid, target, tid) = (t.client_id.clone(), t.target.clone(), t.target_id.clone());
                            list = list.child(
                                div()
                                    .id(ElementId::Name(format!("pt-w-th-{}-{}", t.client_id, t.key).into()))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .rounded(px(12.0))
                                    .px(px(6.0))
                                    .py(px(6.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.surface_secondary))
                                    .child(div().size(px(8.0)).flex_none().rounded_full().bg(p.accent))
                                    .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(t.title.clone())).child(div().truncate().text_xs().text_color(p.muted).child(t.last.text())))
                                    .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(p.accent).child(t.unread.to_string()))
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.portal_go_tab("chat", cx);
                                        this.portal_chat_open(&cid, &target, &tid, cx);
                                    })),
                            );
                        }
                    }
                }
                widget("Conversaciones", Some("Con mensajes sin leer".into()), None, list, p)
            }
            "brands" => brands_portals(app, p, cx),
            "asks" => div().w_full().child(asks_panel(app, p, cx)),
            "sync" => sync_panel(app, p, cx),
            "today" => today_panel(app, p, cx),
            _ => return None,
        };
        Some(w)
    });
    board.into_any_element()
}

/// «Marcas y portales»: cada marca de Marketing con su portal (un portal por marca) o «Crear
/// portal» con sus datos.
fn brands_portals(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let brands = schwarck_core::marketing::sorted_brands(&app.snapshot.brands);
    let Some(clients) = app.known_portals() else {
        // Sin saber qué portales hay no se ofrece crear ninguno: saldrían repetidos.
        return widget("Marcas y portales", None, None, div().text_sm().text_color(p.muted).child("Mirando qué marcas tienen portal…"), p);
    };
    let missing: Vec<String> = brands.iter().filter(|b| !clients.iter().any(|c| c.crm_brand_id == b.id) && b.name.trim() != schwarck_core::marketing::NEW_BRAND_NAME).map(|b| b.id.clone()).collect();
    let mut list = div().flex().flex_col().gap(px(2.0));
    if brands.is_empty() {
        list = list.child(div().text_sm().text_color(p.muted).child("Crea tus marcas en Crecer › Marketing y aquí verás cuáles tienen portal."));
    }
    for b in brands.iter().take(8) {
        let portal = clients.iter().find(|c| c.crm_brand_id == b.id && !c.archived);
        let bid = b.id.clone();
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(6.0))
            .py(px(6.0))
            .child(crate::marketing_view::brand_mark(Some(b), 28.0, 8.0))
            .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(b.name.clone())).child(div().truncate().text_xs().text_color(p.muted).child(match portal {
                Some(c) => format!("Portal: {}", c.name),
                None => "Sin portal".to_string(),
            })));
        row = match portal {
            Some(c) => {
                let cid = c.id.clone();
                row.child(hero_chip_sized("Con portal", Tone::Success, ChipVariant::Soft, ChipSize::Sm, None, false, p)).child(
                    hero_button(ElementId::Name(format!("pt-br-open-{}", b.id).into()), "Ver", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_to_identity(&cid, cx))),
                )
            }
            None => row.child(hero_button_icon(ElementId::Name(format!("pt-br-new-{}", b.id).into()), IconName::Plus, "Crear portal", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, w, cx| this.portal_new_for_brand(&bid, w, cx)))),
        };
        list = list.child(row);
    }
    let with = brands.iter().filter(|b| clients.iter().any(|c| c.crm_brand_id == b.id && !c.archived)).count();
    let busy = app.portal.making_brands;
    let all = (missing.len() > 1).then(|| {
        button("pt-br-all", if busy { "Creando…".to_string() } else { format!("Crear los {} que faltan", missing.len()) }, BtnVariant::Secondary, BtnSize::Sm, Some(IconName::Plus), None, busy, busy, p)
            .when(!busy, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_make_for_brands(missing.clone(), cx))))
            .into_any_element()
    });
    widget("Marcas y portales", Some(format!("{with} de {} con su portal: cada marca da acceso a su cliente", brands.len()).into()), all, list, p)
}

fn ask_icon(k: AskKind) -> IconName {
    match k {
        AskKind::Submission => IconName::ArrowDownToSquare,
        AskKind::Task => IconName::Check,
        AskKind::Idea => IconName::Sparkles,
        AskKind::Changes => IconName::Pencil,
        AskKind::Meeting => IconName::Calendar,
    }
}

/// `Asks`: la tarjeta de lo siguiente para decidir rápido y la lista de todo.
fn asks_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    let now = now_ms();
    let mut col = div().flex().min_w(px(0.0)).flex_col().gap(px(16.0));
    let Some(items) = &ui.asks else {
        let body: AnyElement = if ui.asks_error.is_empty() {
            div().flex().flex_col().gap(px(8.0)).child(skeleton_box("pt-sk-a1", 600.0, 40.0, 12.0, p)).child(skeleton_box("pt-sk-a2", 600.0, 40.0, 12.0, p)).into_any_element()
        } else {
            div().text_sm().text_color(p.danger).child(ui.asks_error.clone()).into_any_element()
        };
        return col.child(widget_pro("Lo que te piden tus clientes", Some("Cargando…".into()), None, false, body, p)).into_any_element();
    };
    let open: Vec<&Ask> = items.iter().filter(|x| x.task_id.is_none()).collect();
    if let Some(next) = open.iter().copied().find(|x| !ui.skipped.contains(&x.r#ref)) {
        let (r1, r2) = (next.r#ref.clone(), next.r#ref.clone());
        let url = pt::portal_url(&next.client_id, &next.route);
        let mut card = surface_card(p)
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().size(px(48.0)).flex_none().rounded(px(14.0)).bg(p.accent_soft).flex().items_center().justify_center().child(icon(ask_icon(next.kind), 22.0, p.accent)))
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(next.title.clone()))
                            .child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {} · {}", next.client, next.what, pt::ago(&next.at, now)))),
                    )
                    .when(open.len() > 1, |d| d.child(soft_chip(format!("{} más esperando", open.len() - 1), Tone::Default, p))),
            );
        if !next.detail.is_empty() {
            card = card.child(div().text_sm().text_color(p.muted).line_clamp(4).child(next.detail.clone()));
        }
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(hero_button_md("pt-next-later", None, "Más tarde", BtnVariant::Tertiary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_skip(&r1, cx))))
                .child(hero_button_md("pt-next-open", Some(IconName::ArrowUpRightFromSquare), "Abrir en su app", BtnVariant::Secondary, p).on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url))))
                .child(hero_button_md("pt-next-task", Some(IconName::Plus), "Crear tarea", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_make_task(&r2, cx)))),
        );
        col = col.child(animate_row_enter("pt-in-next", 3, card));
    }
    let desc = if items.is_empty() { "Envíos, cambios, ideas y reuniones de todos los portales.".to_string() } else { format!("{} de {}", pt::plural(open.len(), "sin tarea", "sin tarea"), items.len()) };
    let body: AnyElement = if !ui.asks_error.is_empty() {
        div().text_sm().text_color(p.danger).child(ui.asks_error.clone()).into_any_element()
    } else if items.is_empty() {
        empty_state(IconName::Bell, "Nada pendiente", "Cuando un cliente te envíe algo, pida cambios, proponga una idea o pida una reunión, aparecerá aquí para convertirlo en tarea.", None, p).into_any_element()
    } else {
        let w = app.work();
        let hover = p.surface_secondary;
        let mut list = div().flex().flex_col();
        for (i, x) in items.iter().take(14).enumerate() {
            let url = pt::portal_url(&x.client_id, &x.route);
            let action: AnyElement = match x.task_id.as_ref().and_then(|id| w.task(id)) {
                Some(t) => {
                    let id = t.id.clone();
                    hero_button_md(ElementId::Name(format!("pt-ask-t-{i}").into()), Some(IconName::CircleCheck), w.task_key(t), BtnVariant::Tertiary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.go_section(crate::Section::Tareas, cx);
                            this.open_task_page(&id, cx);
                        }))
                        .into_any_element()
                }
                None => {
                    let r = x.r#ref.clone();
                    hero_button_md(ElementId::Name(format!("pt-ask-n-{i}").into()), Some(IconName::Plus), "Crear tarea", BtnVariant::Secondary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_make_task(&r, cx)))
                        .into_any_element()
                }
            };
            let row = div()
                .id(ElementId::Name(format!("pt-ask-{i}").into()))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .px(px(8.0))
                .py(px(8.0))
                .hover(move |s| s.bg(hover))
                .child(div().size(px(32.0)).flex_none().rounded(px(10.0)).bg(p.surface_secondary).flex().items_center().justify_center().child(icon(ask_icon(x.kind), 15.0, p.muted)))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!("{} · {} · {}", x.client, x.what, pt::ago(&x.at, now))),
                        )
                        .child(div().truncate().text_sm().text_color(p.fg).child(x.title.clone())),
                )
                .child(action)
                .child(
                    icon_button(ElementId::Name(format!("pt-ask-o-{i}").into()), IconName::ArrowUpRightFromSquare, BtnVariant::Ghost, BtnSize::Sm, p)
                        .tip("Abrir en su app", p)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url))),
                );
            list = list.child(animate_row_enter(ElementId::Name(format!("pt-ask-in-{i}").into()), i, row));
        }
        list.into_any_element()
    };
    col.child(animate_row_enter("pt-in-asks", 3, widget_pro("Lo que te piden tus clientes", Some(desc.into()), None, true, body, p))).into_any_element()
}

/// `Sync`: «Al día con los portales» y los datos que difieren.
fn sync_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let ui = &app.portal;
    let status = if ui.sync_status.is_empty() { "Proyectos, documentos y datos de cada cliente.".to_string() } else { ui.sync_status.clone() };
    let btn = hero_button_md("pt-sync", Some(IconName::ArrowRotateRight), if ui.syncing { "Sincronizando…" } else { "Sincronizar ahora" }, BtnVariant::Secondary, p)
        .when(!ui.syncing, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_sync(cx))))
        .into_any_element();
    let mut body = div().flex().flex_col().gap(px(10.0)).text_sm().text_color(p.muted).children(
        [
            (IconName::Briefcase, "Proyectos: etapas, avance, horas y lo próximo; cada etapa completada llega como hito."),
            (IconName::Receipt, "Facturas y propuestas publicadas: pagos, aperturas y firmas."),
            (IconName::Person, "Datos del cliente: correo, teléfono, dirección y web, en los dos lados."),
        ]
        .map(|(ico, t)| {
            div()
                .flex()
                .items_start()
                .gap(px(10.0))
                .child(div().size(px(28.0)).flex_none().rounded(px(9.0)).bg(p.surface_secondary).flex().items_center().justify_center().child(icon(ico, 14.0, p.muted)))
                .child(div().pt(px(4.0)).flex_1().min_w(px(0.0)).child(t))
        }),
    );
    if !ui.differ.is_empty() {
        let mut list = div().mt(px(12.0)).flex().flex_col().gap(px(8.0)).child(div().text_color(p.fg).child("Estos datos son distintos en Negocio y en la app del cliente. Elige cuál vale:"));
        for (i, d) in ui.differ.iter().enumerate() {
            list = list.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(16.0))
                    .bg(p.surface_secondary)
                    .p(px(8.0))
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(format!("{} · {}", d.customer_name, pt::field_label(d.field))))
                    .child(
                        hero_button(ElementId::Name(format!("pt-dif-n-{i}").into()), format!("Negocio: {}", d.negocio), BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_settle(i, true, cx))),
                    )
                    .child(
                        hero_button(ElementId::Name(format!("pt-dif-a-{i}").into()), format!("App: {}", d.app), BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_settle(i, false, cx))),
                    ),
            );
        }
        body = body.child(list);
    }
    widget_pro("Al día con los portales", Some(status.into()), Some(btn), false, body, p)
}

/// `Today`: lo terminado hoy, listo para el reporte diario de cada cliente.
fn today_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let groups: Vec<WorkGroup> = pt::today_work(&app.snapshot.customers, &app.snapshot.projects, &app.snapshot.tasks, &app.snapshot.time_entries, &today_iso());
    let body: AnyElement = if groups.is_empty() {
        empty_state(
            IconName::CircleCheck,
            "Hoy no hay nada terminado",
            "Cuando marques tareas como hechas o apuntes horas en proyectos de un cliente, aparecerán aquí para mandarlas a su portal.",
            None,
            p,
        )
        .into_any_element()
    } else {
        let mut col = div().flex().flex_col().gap(px(12.0));
        for (gi, g) in groups.iter().enumerate() {
            let sending = app.portal.sending.as_ref().filter(|(cid, _)| *cid == g.customer_id);
            let cid = g.customer_id.clone();
            let mut card = div().rounded(px(20.0)).bg(p.surface_secondary).p(px(16.0)).flex().flex_col().gap(px(8.0)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(g.customer_name.clone()))
                    .when(sending.is_none(), |d| {
                        d.child(
                            hero_button(ElementId::Name(format!("pt-send-{gi}").into()), "Mandar al portal", BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_open_send(&cid, cx))),
                        )
                    }),
            );
            match sending {
                None => {
                    for it in &g.items {
                        card = card.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_sm()
                                .child(icon(IconName::CircleCheck, 16.0, p.success))
                                .child(div().flex_1().truncate().text_color(p.fg).child(it.title.clone()))
                                .when_some(it.minutes, |d, m| d.child(div().text_xs().text_color(p.muted).child(pt::minutes_text(m)))),
                        );
                    }
                }
                Some((_, chosen)) => {
                    card = card.child(div().text_sm().text_color(p.muted).child("Entra en su reporte de hoy como hecho y le llega el aviso. Lo que ya esté en su reporte no se repite."));
                    for (ii, it) in g.items.iter().enumerate() {
                        let src = it.source.clone();
                        let label = match it.minutes {
                            Some(m) => format!("{} · {}", it.title, pt::minutes_text(m)),
                            None => it.title.clone(),
                        };
                        let state = if chosen.contains(&it.source) { CheckState::Checked } else { CheckState::Unchecked };
                        card = card.child(
                            hero_checkbox(ElementId::Name(format!("pt-chk-{gi}-{ii}").into()), label, None, state, false, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_toggle_item(&src, cx))),
                        );
                    }
                    let busy = app.portal.send_busy;
                    card = card.child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(hero_button("pt-send-cancel", "Cancelar", BtnVariant::Tertiary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                                this.portal.sending = None;
                                cx.notify();
                            })))
                            .child(
                                hero_button("pt-send-go", if busy { "Mandando…" } else { "Mandar al reporte" }, BtnVariant::Primary, p)
                                    .when(!busy && !chosen.is_empty(), |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_send_work(cx))))
                                    .when(chosen.is_empty(), |b| b.opacity(0.5)),
                            ),
                    );
                }
            }
            col = col.child(animate_row_enter(ElementId::Name(format!("pt-today-in-{gi}").into()), gi, card));
        }
        col.into_any_element()
    };
    widget_pro("Trabajo de hoy", Some("Lo que terminaste hoy, listo para el reporte diario de cada cliente.".into()), None, false, body, p)
}

/// El logo del portal (si está subido y ya en el equipo) o sus iniciales sobre su color.
fn portal_mark(logo: Option<Arc<gpui::Image>>, name: &str, accent: gpui::Hsla, size: f32, radius: f32) -> Div {
    let mark = div().size(px(size)).flex_none().rounded(px(radius)).overflow_hidden().flex().items_center().justify_center();
    match logo {
        Some(img) => mark.child(gpui::StyledImage::object_fit(gpui::img(img), gpui::ObjectFit::Cover).size_full()),
        None => mark
            .bg(accent)
            .text_size(px(if size >= 40.0 { 14.0 } else { 11.0 }))
            .font_weight(FontWeight::BOLD)
            .text_color(gpui::white())
            .child(pt::initials(name)),
    }
}

/* ── Portales ──────────────────────────────────────────────────────────── */

fn portales(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    if !ui.portals_error.is_empty() && ui.portals.is_none() {
        return div().text_sm().text_color(p.danger).child(ui.portals_error.clone()).into_any_element();
    }
    let Some((clients, members)) = &ui.portals else {
        return div().flex().gap(px(12.0)).children((0..3).map(|i| skeleton_box(ElementId::Name(format!("pt-sk-p{i}").into()), 320.0, 176.0, 24.0, p))).into_any_element();
    };
    let top = div().flex().flex_wrap().justify_end().gap(px(8.0)).child(
        hero_button_md("pt-to-access", Some(IconName::Persons), "Accesos y permisos", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_go_tab("accesos", cx))),
    )
    .child(hero_button_md("pt-new", Some(IconName::Plus), "Nuevo portal", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_open_new(cx))));
    if clients.is_empty() {
        let btn = hero_button_md("pt-new-empty", Some(IconName::Plus), "Nuevo portal", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_open_new(cx)))
            .into_any_element();
        return div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(top)
            .child(empty_state(IconName::Smartphone, "Todavía no hay portales", "Crea uno por cliente; luego le das acceso a su gente y le pones su identidad.", Some(btn), p))
            .into_any_element();
    }
    let cols = if app.view_w >= 1280.0 { 3 } else if app.view_w >= 640.0 { 2 } else { 1 };
    let mut grid = div().w_full().grid().grid_cols(cols).gap(px(12.0));
    for (ix, x) in clients.iter().enumerate() {
        let people: Vec<&Value> = members.iter().filter(|m| pt::str_of(m, "client_id") == x.id).collect();
        let customer = app.snapshot.customers.iter().find(|c| !x.crm_customer_id.is_empty() && c.id == x.crm_customer_id);
        let changed = pt::changed_perms(&x.row);
        let accent = if x.accent.is_empty() { p.accent } else { hexc(&x.accent) };
        let sub: Vec<String> = [
            x.archived.then(|| "Archivado".to_string()),
            Some(match customer {
                Some(c) => format!("Cliente: {}", c.name),
                None if !x.industry.is_empty() => x.industry.clone(),
                None => "Sin ficha en Negocio".into(),
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        let id = x.id.clone();
        let open_url = pt::portal_url(&x.id, "");
        let mut menu_cell = div().relative().flex_none().child(
            icon_button(ElementId::Name(format!("pt-p-menu-{}", x.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p)
                .tip(format!("Opciones de {}", x.name), p)
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_toggle_menu(id.clone(), cx))),
        );
        if ui.menu.as_deref() == Some(x.id.as_str()) {
            let (a, d, o) = (x.id.clone(), x.id.clone(), open_url.clone());
            let (pid, cid) = (x.id.clone(), x.id.clone());
            let rows = vec![
                menu_row(format!("pt-m-open-{}", x.id), Some(IconName::ArrowUpRightFromSquare), "Abrir su app", None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.menu = None;
                        cx.open_url(&o);
                    }))
                    .into_any_element(),
                menu_row(format!("pt-m-perms-{}", x.id), Some(IconName::Lock), "Permisos", Some("Qué puede ver y hacer su gente"), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_open_perms(&pid, None, cx)))
                    .into_any_element(),
                menu_row(format!("pt-m-claude-{}", x.id), Some(IconName::Link), "Conectar Claude", Some("Que cargue su calendario"), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_open_claude(&cid, cx)))
                    .into_any_element(),
                menu_row(format!("pt-m-arch-{}", x.id), Some(IconName::Archive), if x.archived { "Reactivar" } else { "Archivar" }, None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_archive(&a, cx)))
                    .into_any_element(),
                menu_row(format!("pt-m-del-{}", x.id), Some(IconName::TrashBin), "Borrar portal", None, true, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ask_delete(&d, cx)))
                    .into_any_element(),
            ];
            menu_cell = menu_cell.child(div().absolute().top(px(36.0)).right_0().child(below_end(ui.seq, 0.0, panel_box(260.0, rows, p))));
        }
        let names: Vec<&str> = people.iter().map(|m| [pt::str_of(m, "name"), pt::str_of(m, "email")].into_iter().find(|s| !s.is_empty()).unwrap_or("?")).collect();
        let who: AnyElement = if names.is_empty() { div().text_xs().text_color(p.muted).child("Nadie con acceso").into_any_element() } else { avatar_group(&names, 5, p).into_any_element() };
        let o2 = open_url.clone();
        let ident_id = x.id.clone();
        let sel = format!("pt-card-{}", x.id);
        let card = surface_card(p)
            .debug_selector(move || sel)
            .h_full()
            .relative()
            .overflow_hidden()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .when(x.archived, |d| d.opacity(0.6))
            .child(div().absolute().top_0().left_0().right_0().h(px(4.0)).bg(accent))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(portal_mark(app.portal_image(&x.logo_url), &x.name, accent, 44.0, 12.0))
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(x.name.clone()))
                            .child(div().truncate().text_xs().text_color(p.muted).child(sub.join(" · "))),
                    )
                    .child(menu_cell),
            )
            // La marca para la que es (un portal por marca).
            .children(app.snapshot.brands.iter().find(|b| !x.crm_brand_id.is_empty() && b.id == x.crm_brand_id).map(|b| {
                div().flex().items_center().gap(px(6.0)).text_xs().text_color(p.muted).child(crate::marketing_view::brand_mark(Some(b), 18.0, 5.0)).child(format!("Portal de la marca {}", b.name))
            }))
            .child(div().flex().items_center().gap(px(8.0)).child(who).child(div().flex_1()).when(changed > 0, |d| {
                d.child(div().text_xs().text_color(p.muted).child(pt::plural(changed, "permiso cambiado", "permisos cambiados")))
            }))
            .child(
                div()
                    .mt_auto()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(hero_button(ElementId::Name(format!("pt-p-open-{}", x.id).into()), "Abrir", BtnVariant::Secondary, p).on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&o2))))
                    .child(
                        hero_button(ElementId::Name(format!("pt-p-people-{}", x.id).into()), format!("Personas · {}", people.len()), BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_go_tab("accesos", cx))),
                    )
                    .child(
                        hero_button(ElementId::Name(format!("pt-p-ident-{}", x.id).into()), "Identidad", BtnVariant::Tertiary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_open_identity(&ident_id, cx))),
                    ),
            );
        grid = grid.child(animate_row_enter(ElementId::Name(format!("pt-p-in-{}", x.id).into()), ix, card));
    }
    div().flex().flex_col().gap(px(16.0)).child(top).child(grid).into_any_element()
}

/* ── Accesos ───────────────────────────────────────────────────────────── */

fn role_tone(k: &str) -> Tone {
    match k {
        "owner" => Tone::Success,
        "member" => Tone::Accent,
        _ => Tone::Default,
    }
}

/// `Accesos`: todas las cuentas, su rol, a qué portales entran y sus excepciones.
fn accesos(app: &SchwarckApp, me: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    if !ui.access_error.is_empty() && ui.access.is_none() {
        return div().text_sm().text_color(p.danger).child(ui.access_error.clone()).into_any_element();
    }
    let Some((clients, members, users)) = &ui.access else {
        return skeleton_box("pt-sk-acc", 1100.0, 256.0, 24.0, p).into_any_element();
    };
    let now = now_ms();

    // Arriba: «Nueva cuenta», el filtro y la búsqueda.
    let filter_label = pt::ACCESS_FILTERS
        .iter()
        .find(|(k, _)| *k == ui.access_filter)
        .map(|(_, l)| l.to_string())
        .or_else(|| clients.iter().find(|c| c.id == ui.access_filter).map(|c| c.name.clone()))
        .unwrap_or_else(|| "Todas las cuentas".into());
    let mut filter_cell = div().relative().child(
        hero_button_md("pt-acc-filter", Some(IconName::ChevronDown), filter_label, BtnVariant::Secondary, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("filter".into(), cx))),
    );
    if ui.menu.as_deref() == Some("filter") {
        let mut rows: Vec<AnyElement> = Vec::new();
        let opts: Vec<(String, String)> =
            pt::ACCESS_FILTERS.iter().map(|(k, l)| (k.to_string(), l.to_string())).chain(clients.iter().map(|c| (c.id.clone(), c.name.clone()))).collect();
        for (i, (k, l)) in opts.into_iter().enumerate() {
            let sel = k == ui.access_filter;
            rows.push(
                menu_row(format!("pt-f-{i}"), sel.then_some(IconName::Check), &l, None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_set_filter(k.clone(), cx)))
                    .into_any_element(),
            );
        }
        filter_cell = filter_cell.child(div().absolute().top(px(40.0)).right_0().child(below_end(ui.seq, 0.0, panel_box(240.0, rows, p))));
    }
    let q = ui.search.read(cx).value().trim().to_string();
    let focused = app.focused_input == Some(ui.search.entity_id());
    let input = Input::new(&ui.search).appearance(false).pl(px(8.0)).pr(px(8.0)).py(px(8.0)).size_full().into_any_element();
    let clear = (!q.is_empty()).then(|| {
        search_clear_button("pt-q-clr", p)
            .on_click(cx.listener(|this, _ev, w, cx| {
                this.portal.search.update(cx, |s, cx| s.set_value("", w, cx));
                cx.notify();
            }))
            .into_any_element()
    });
    let top = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            hero_button_md("pt-acc-new", Some(IconName::Plus), "Nueva cuenta", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.portal_open_new_user(cx))),
        )
        .child(div().flex_1())
        .child(filter_cell)
        .child(div().w(px(256.0)).child(hero_search_field(input, clear, focused, p)));

    // La lista.
    let shown = pt::access_shown(users, members, &ui.access_filter, &q);
    let hover = p.surface_secondary;
    let mut list = surface_card(p).p(px(8.0)).flex().flex_col();
    if shown.is_empty() {
        list = list.child(div().p(px(24.0)).text_center().text_sm().text_color(p.muted).child("Nadie coincide."));
    }
    for (ix, u) in shown.into_iter().enumerate() {
        let mine = pt::memberships(members, &u.id);
        let mut chips = div().flex().flex_wrap().gap(px(4.0));
        if u.studio {
            chips = chips.child(soft_chip("Estudio · todo", Tone::Accent, p));
        }
        for m in &mine {
            if let Some(c) = clients.iter().find(|x| x.id == pt::str_of(m, "client_id")) {
                let extra = if pt::member_exceptions(m) > 0 { " · con excepciones" } else { "" };
                chips = chips.child(soft_chip(format!("{} · {}{extra}", c.name, pt::role_label(pt::str_of(m, "role"))), Tone::Default, p));
            }
        }
        if !u.studio && mine.is_empty() {
            chips = chips.child(soft_chip("Sin portal", Tone::Default, p));
        }
        let id = u.id.clone();
        let open = ui.open_user.as_deref() == Some(u.id.as_str());
        list = list.child(animate_row_enter(
            ElementId::Name(format!("pt-u-in-{}", u.id).into()),
            ix,
            div()
                .id(ElementId::Name(format!("pt-u-{}", u.id).into()))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .px(px(12.0))
                .py(px(10.0))
                .cursor_pointer()
                .when(open, |d| d.bg(hover))
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_toggle_user(&id, cx)))
                .child(avatar_group(&[u.label()], 1, p))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(u.label().to_string()))
                        .child(div().truncate().text_xs().text_color(p.muted).child(format!("{} · {}", u.email, u.seen_text(now)))),
                )
                .child(chips),
        ));
        if open {
            list = list.child(user_card(app, u, me, clients, members, p, cx));
        }
    }

    // Los roles.
    let mut roles = div()
        .rounded(px(24.0))
        .bg(p.surface_secondary)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .text_sm()
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Roles"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(soft_chip("Estudio", Tone::Accent, p))
                .child(div().text_color(p.muted).child("Tu equipo: entra en todos los portales y lo puede todo, también aquí.")),
        );
    for (k, label, sub) in pt::ROLES {
        roles = roles.child(div().flex().flex_wrap().items_center().gap(px(8.0)).child(soft_chip(label, role_tone(k), p)).child(div().text_color(p.muted).child(sub)));
    }
    // Por marca: cada marca tiene su portal; una persona entra en los portales de las marcas para
    // las que trabaja (Cristina, solo en el de Patryk BioHacker aunque Patricio tenga tres).
    let by_brand = hero_alert(
        Tone::Default,
        "Accesos por marca",
        Some("Cada marca tiene su portal. Da a cada persona solo los portales de las marcas para las que trabaja: quien lleva una marca no ve lo de las demás aunque sean del mismo cliente.".into()),
        None,
        p,
    );
    div().flex().flex_col().gap(px(16.0)).child(top).child(by_brand).child(list).child(roles).into_any_element()
}

/// La ficha de una cuenta (`UserDialog`), desplegada bajo su fila.
#[allow(clippy::too_many_arguments)]
fn user_card(app: &SchwarckApp, u: &PortalUser, me: &str, clients: &[PortalClient], members: &[Value], p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    let now = now_ms();
    let is_me = u.email.eq_ignore_ascii_case(me);
    let mine = pt::memberships(members, &u.id);
    let free: Vec<&PortalClient> = clients.iter().filter(|c| !c.archived && !mine.iter().any(|m| pt::str_of(m, "client_id") == c.id)).collect();
    let mut info = format!("{} · creada {} · {}", u.email, pt::ago(&u.created_at, now), u.seen_text(now));
    if is_me {
        info.push_str(" · eres tú");
    }
    let uid = u.id.clone();
    let studio_on = u.studio;
    let studio = switch_field(
        ElementId::Name(format!("pt-st-{}", u.id).into()),
        "Cuenta del estudio (entra en todo)",
        is_me.then(|| "No puedes quitarte a ti mismo el acceso del estudio.".into()),
        studio_on,
        SwitchSize::Md,
        SwitchIcons::default(),
        0,
        p,
    )
    .when(!is_me, |d| d.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_set_studio(&uid, !studio_on, cx))));

    let mut portals = div().flex().flex_col().gap(px(8.0)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Portales"));
    if mine.is_empty() {
        portals = portals.child(div().text_sm().text_color(p.muted).child(if u.studio {
            "Como es del estudio, entra en todos los portales."
        } else {
            "Todavía no entra en ningún portal."
        }));
    }
    for m in &mine {
        let Some(c) = clients.iter().find(|x| x.id == pt::str_of(m, "client_id")) else { continue };
        let own = pt::member_exceptions(m);
        let role = pt::str_of(m, "role");
        let accent = if c.accent.is_empty() { p.accent } else { hexc(&c.accent) };
        let seg: Vec<AnyElement> = pt::ROLES
            .iter()
            .map(|&(k, l, _)| {
                let (cid, uid) = (c.id.clone(), u.id.clone());
                toggle_group_item(ElementId::Name(format!("pt-r-{}-{}-{k}", c.id, u.id).into()), None, Some(l.into()), k == role, p)
                    .when(k != role, |d| d.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_set_role(&cid, &uid, k, cx))))
                    .into_any_element()
            })
            .collect();
        let (cid, uid) = (c.id.clone(), u.id.clone());
        portals = portals.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .rounded(px(12.0))
                .bg(p.surface)
                .p(px(8.0))
                .child(portal_mark(app.portal_image(&c.logo_url), &c.name, accent, 32.0, 10.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex_col()
                        .child(div().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(c.name.clone()))
                        .child(div().text_xs().text_color(p.muted).child(if own > 0 {
                            pt::plural(own, "excepción", "excepciones")
                        } else {
                            "Como su rol y su portal".into()
                        })),
                )
                .child(toggle_button_group(seg, p))
                .child({
                    let (cid, uid) = (c.id.clone(), u.id.clone());
                    hero_button_icon(ElementId::Name(format!("pt-perm-{}-{}", c.id, u.id).into()), IconName::Lock, "Sus permisos aquí", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_open_perms(&cid, Some(&uid), cx)))
                })
                .child(
                    hero_button_icon(ElementId::Name(format!("pt-leave-{}-{}", c.id, u.id).into()), IconName::TrashBin, "Quitar de este portal", BtnVariant::Ghost, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ask_leave(&cid, &uid, cx))),
                ),
        );
    }
    if !free.is_empty() {
        let pick_name = free.iter().find(|c| c.id == ui.add_portal).map(|c| c.name.clone()).unwrap_or_else(|| "Elige un portal".into());
        let mut pick = div().relative().flex_1().min_w(px(160.0)).child(
            hero_button_md("pt-add-pick", Some(IconName::ChevronDown), pick_name, BtnVariant::Secondary, p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("add".into(), cx))),
        );
        if ui.menu.as_deref() == Some("add") {
            let rows: Vec<AnyElement> = free
                .iter()
                .map(|c| {
                    let id = c.id.clone();
                    menu_row(format!("pt-add-{}", c.id), (c.id == ui.add_portal).then_some(IconName::Check), &c.name, None, false, false, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.portal.add_portal = id.clone();
                            this.portal.menu = None;
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect();
            pick = pick.child(div().absolute().top(px(40.0)).left_0().child(below_end(ui.seq, 0.0, panel_box(240.0, rows, p))));
        }
        let seg: Vec<AnyElement> = pt::ROLES
            .iter()
            .map(|&(k, l, _)| {
                toggle_group_item(ElementId::Name(format!("pt-add-r-{k}").into()), None, Some(l.into()), k == ui.add_role, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.add_role = k;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let uid = u.id.clone();
        let can_add = !ui.add_portal.is_empty() && !ui.access_busy;
        portals = portals.child(
            div().flex().flex_wrap().items_center().gap(px(8.0)).pt(px(4.0)).child(pick).child(toggle_button_group(seg, p)).child(
                hero_button("pt-add-go", "Añadir", BtnVariant::Primary, p)
                    .when(can_add, |b| b.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_add_member(&uid, cx))))
                    .when(!can_add, |b| b.opacity(0.5)),
            ),
        );
    }

    let (u1, u2, u3) = (u.id.clone(), u.id.clone(), u.id.clone());
    let mut actions = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .child(
            hero_button_md("pt-u-pass", Some(IconName::Lock), "Nueva contraseña", BtnVariant::Secondary, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ask_password(&u1, cx))),
        )
        .child(
            hero_button_md("pt-u-link", Some(IconName::Link), "Copiar enlace de acceso", BtnVariant::Secondary, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_copy_link(&u2, cx))),
        )
        .child(div().flex_1());
    if !is_me {
        actions = actions.child(
            hero_button_md("pt-u-del", Some(IconName::TrashBin), "Borrar cuenta", BtnVariant::DangerSoft, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ask_delete_user(&u3, cx))),
        );
    }

    let mut card = div()
        .mx(px(8.0))
        .mb(px(8.0))
        .rounded(px(20.0))
        .bg(p.surface_secondary)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().text_sm().text_color(p.muted).child(info))
        .child(studio)
        .child(portals);
    if let Some((email, pass)) = ui.password_shown.as_ref().filter(|(e, _)| e.eq_ignore_ascii_case(&u.email)) {
        let text = format!("Correo: {email}\nContraseña: {pass}");
        let copy = hero_button("pt-pass-copy", "Copiar", BtnVariant::Secondary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.push_toast("Copiado", Tone::Success, cx);
            }))
            .into_any_element();
        card = card.child(hero_alert(
            Tone::Warning,
            format!("Contraseña nueva: {pass}"),
            Some("Guárdala o mándasela ahora: no se vuelve a mostrar.".into()),
            Some(copy),
            p,
        ));
    }
    card.child(actions).into_any_element()
}

/* ── Identidad ─────────────────────────────────────────────────────────── */

/// Una fila de opciones (`Seg`).
fn seg(label: &str, id: &str, options: &[(&'static str, &'static str)], value: &str, set: fn(&mut Identity, &'static str), p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let items: Vec<AnyElement> = options
        .iter()
        .map(|&(k, l)| {
            toggle_group_item(ElementId::Name(format!("pt-seg-{id}-{k}").into()), None, Some(l.into()), k == value, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ident_set(|d| set(d, k), cx)))
                .into_any_element()
        })
        .collect();
    div().flex().flex_col().gap(px(6.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.to_string())).child(div().flex().child(toggle_button_group(items, p)))
}

/// `Swatches`: los colores de la marca.
fn swatches(id: &str, value: &str, set: fn(&mut Identity, &'static str), p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut row = div().flex().flex_wrap().items_center().gap(px(8.0));
    for c in pt::COLORS {
        let on = c.eq_ignore_ascii_case(value);
        row = row.child(
            div()
                .id(ElementId::Name(format!("pt-sw-{id}-{c}").into()))
                .size(px(32.0))
                .rounded_full()
                .bg(hexc(c))
                .cursor_pointer()
                .when(on, |d| d.border_2().border_color(p.fg))
                .tip(c.to_uppercase(), p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ident_set(|d| set(d, c), cx)))
                .pressable(None, 999.0, p),
        );
    }
    row
}

fn text_field(app: &SchwarckApp, label: &str, hint: Option<&str>, st: &Entity<InputState>, p: Palette) -> Div {
    let input = Input::new(st).appearance(false).px(px(12.0)).py(px(8.0)).size_full();
    let control = hero_field_group(input.into_any_element(), app.focused_input == Some(st.entity_id()), false, p);
    hero_text_field(Some(label.to_string().into()), false, hint.map(|h| h.to_string().into()), None, control, p)
}

/// `imageField`: la muestra, «Subir» o «Cambiar», «Quitar» y la pista. `logo` o `cover` (la imagen
/// del inicio). Lo subido va al bucket `portal` y se queda en el borrador hasta «Guardar».
fn image_field(app: &SchwarckApp, kind: &'static str, d: &Identity, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let ui = &app.portal;
    let logo = kind == "logo";
    let path = if logo { &d.logo_url } else { &d.cover };
    let has = !path.is_empty();
    let busy = ui.ident_uploading == Some(kind);
    let other_busy = ui.ident_uploading.is_some() && !busy;
    let (label, hint) = if logo {
        ("Logo", "Cuadrado, PNG o JPG. Se ve en la barra y en el inicio.")
    } else {
        ("Imagen del inicio", "Horizontal. Se usa con «Imagen»; encima va un velo para que se lea el texto.")
    };
    let accent = if d.accent.is_empty() { p.accent } else { hexc(&d.accent) };
    let thumb: Div = match app.portal_image(path) {
        Some(img) if logo => portal_mark(Some(img), &d.name, accent, 56.0, 16.0),
        Some(img) => div().w(px(96.0)).h(px(56.0)).flex_none().rounded(px(12.0)).overflow_hidden().child(gpui::StyledImage::object_fit(gpui::img(img), gpui::ObjectFit::Cover).size_full()),
        None => {
            let frame = div().flex_none().overflow_hidden().flex().items_center().justify_center().bg(p.surface_secondary);
            let frame = if logo { frame.size(px(56.0)).rounded(px(16.0)) } else { frame.w(px(96.0)).h(px(56.0)).rounded(px(12.0)) };
            if has {
                // Subida, pero todavía bajando (o no se pudo pintar).
                frame.child(icon(IconName::Picture, 18.0, p.muted))
            } else if logo {
                portal_mark(None, &d.name, accent, 56.0, 16.0)
            } else {
                frame.child(icon(IconName::Picture, 18.0, p.muted))
            }
        }
    };
    let mut buttons = div().flex().gap(px(8.0)).child(
        hero_button(ElementId::Name(format!("pt-img-up-{kind}").into()), if busy { "Subiendo…" } else if has { "Cambiar" } else { "Subir" }, BtnVariant::Secondary, p)
            .when(!busy && !other_busy, |b| b.on_click(cx.listener(move |this, _ev, window, cx| this.portal_pick_image(kind, window, cx))))
            .when(busy || other_busy, |b| b.opacity(0.6)),
    );
    if has && !busy {
        buttons = buttons.child(hero_button(ElementId::Name(format!("pt-img-x-{kind}").into()), "Quitar", BtnVariant::Ghost, p).on_click(cx.listener(move |this, _ev, _w, cx| this.portal_clear_image(kind, cx))));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(thumb)
                .child(div().flex().min_w(px(0.0)).flex_col().gap(px(4.0)).child(buttons).child(div().text_xs().text_color(p.muted).child(hint))),
        )
}

/// `IdentityEditor`: la marca (con el logo), el diseño (con la imagen del inicio) y una muestra de su
/// app al lado.
fn identidad(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    if !ui.portals_error.is_empty() && ui.portals.is_none() {
        return div().text_sm().text_color(p.danger).child(ui.portals_error.clone()).into_any_element();
    }
    let Some((clients, _)) = &ui.portals else {
        return skeleton_box("pt-sk-id", 1100.0, 384.0, 24.0, p).into_any_element();
    };
    if clients.is_empty() {
        let btn = hero_button_md("pt-id-go", None, "Ir a Portales", BtnVariant::Primary, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_go_tab("clientes", cx)))
            .into_any_element();
        return empty_state(IconName::Smartphone, "Todavía no hay portales", "Crea uno en Portales y vuelve aquí para ponerle su identidad.", Some(btn), p).into_any_element();
    }
    let Some(current) = clients.iter().find(|c| c.id == ui.ident_id) else {
        return skeleton_box("pt-sk-id2", 1100.0, 384.0, 24.0, p).into_any_element();
    };
    let d = app.portal_ident_now(cx);
    let dirty = app.portal_ident_dirty(cx);

    // Arriba: el portal, «Abrir su app» y «Guardar».
    let pick_label = if current.archived { format!("{} (archivado)", current.name) } else { current.name.clone() };
    let mut pick = div().relative().child(
        hero_button_md("pt-id-pick", Some(IconName::ChevronDown), pick_label, BtnVariant::Secondary, p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("ident".into(), cx))),
    );
    if ui.menu.as_deref() == Some("ident") {
        let rows: Vec<AnyElement> = clients
            .iter()
            .map(|c| {
                let id = c.id.clone();
                let label = if c.archived { format!("{} (archivado)", c.name) } else { c.name.clone() };
                menu_row(format!("pt-id-{}", c.id), (c.id == ui.ident_id).then_some(IconName::Check), &label, None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ident_pick(&id, cx)))
                    .into_any_element()
            })
            .collect();
        pick = pick.child(div().absolute().top(px(40.0)).left_0().child(below_end(ui.seq, 0.0, panel_box(280.0, rows, p))));
    }
    let open_url = pt::portal_url(&current.id, "");
    let saving = ui.ident_saving;
    let top = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(pick)
        .child(div().flex_1())
        .child(
            hero_button_md("pt-id-open", Some(IconName::ArrowUpRightFromSquare), "Abrir su app", BtnVariant::Secondary, p)
                .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&open_url))),
        )
        .child(
            hero_button_md("pt-id-save", None, if saving { "Guardando…" } else { "Guardar" }, BtnVariant::Primary, p)
                .when(dirty && !saving, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_ident_save(cx))))
                .when(!dirty, |b| b.opacity(0.5)),
        );

    // Marca.
    let logo = image_field(app, "logo", &d, p, cx);
    let auto2 = d.accent2.is_empty();
    let marca = surface_card(p)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Marca"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.0))
                .child(div().flex_1().min_w(px(220.0)).child(text_field(app, "Nombre del cliente", None, &ui.id_name, p)))
                .child(div().flex_1().min_w(px(220.0)).child(text_field(app, "Nombre en su app", Some("Sale arriba en su inicio."), &ui.id_app, p))),
        )
        .child(logo)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Color principal"))
                .child(swatches("a1", &d.accent, |d, c| d.accent = c.into(), p, cx)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Color secundario"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(12.0))
                        .child(swatches("a2", if auto2 { pt::ACCENT2_FALLBACK } else { &d.accent2 }, |d, c| d.accent2 = c.into(), p, cx))
                        .child(
                            hero_button("pt-a2-auto", "Automático", if auto2 { BtnVariant::Secondary } else { BtnVariant::Ghost }, p)
                                .on_click(cx.listener(|this, _ev, _w, cx| this.portal_ident_set(|d| d.accent2.clear(), cx))),
                        ),
                )
                .child(div().text_xs().text_color(p.muted).child("Se mezcla con el principal en el degradado del inicio.")),
        )
        .child(hero_text_field(
            Some("Bienvenida".into()),
            false,
            None,
            None,
            hero_field_frame(div().w_full().px(px(2.0)).child(Textarea::new(&ui.id_welcome).appearance(false)).into_any_element(), app.focused_input == Some(ui.id_welcome.entity_id()), false, None, p),
            p,
        ));

    // Diseño.
    let mut fonts = div().flex().flex_wrap().gap(px(8.0));
    for (k, family) in pt::FONTS {
        let on = d.font == k;
        fonts = fonts.child(
            div()
                .id(ElementId::Name(format!("pt-font-{k}").into()))
                .w(px(112.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .rounded(px(16.0))
                .border_2()
                .border_color(if on { p.accent } else { gpui::transparent_black() })
                .bg(if on { p.accent_soft } else { p.surface_secondary })
                .p(px(8.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_ident_set(|d| d.font = k.into(), cx)))
                .child(div().text_xl().font_weight(FontWeight::BOLD).text_color(p.fg).font_family(family).child("Aa"))
                .child(div().truncate().text_xs().text_color(p.muted).child(family)).pressable(None, 16.0, p),
        );
    }
    let radii: Vec<(&'static str, &'static str)> = pt::RADII.iter().map(|r| (r.0, r.1)).collect();
    let diseno = surface_card(p)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Diseño"))
        .child(div().flex().flex_col().gap(px(6.0)).child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Tipografía de los títulos")).child(fonts))
        .child(seg("Esquinas", "rad", &radii, &d.radius, |d, k| d.radius = k.into(), p, cx))
        .child(seg("Inicio", "hero", &pt::HEROES, &d.hero, |d, k| d.hero = k.into(), p, cx))
        .child(image_field(app, "cover", &d, p, cx))
        .child(seg("Tema por defecto", "theme", &pt::THEMES, &d.theme, |d, k| d.theme = k.into(), p, cx))
        .child(div().text_xs().text_color(p.muted).child("Si la persona elige otro en su perfil, manda el suyo."));

    let editor = div().flex().flex_1().min_w(px(0.0)).flex_col().gap(px(20.0)).child(marca).child(diseno);
    let preview = phone_preview(&d, app.portal_image(&d.logo_url), app.portal_image(&d.cover), p);
    let body = if app.view_w >= 1024.0 {
        div().flex().items_start().gap(px(20.0)).child(editor).child(preview)
    } else {
        div().flex().flex_col().gap(px(20.0)).child(editor).child(preview)
    };
    div().flex().flex_col().gap(px(16.0)).child(top).child(body).into_any_element()
}

/// Una muestra del inicio de su app, con su logo y su imagen del inicio si ya están en el equipo
/// (la app de verdad se abre con «Abrir su app»).
fn phone_preview(d: &Identity, logo: Option<Arc<gpui::Image>>, cover: Option<Arc<gpui::Image>>, p: Palette) -> Div {
    use gpui::{linear_color_stop, linear_gradient};
    let a1 = if d.accent.is_empty() { p.accent } else { hexc(&d.accent) };
    let a2 = if d.accent2.is_empty() { hexc(pt::ACCENT2_FALLBACK) } else { hexc(&d.accent2) };
    let dark = d.theme == "dark";
    let (bg, fg, muted, card) = if dark {
        (hexc("#0b0b0c"), gpui::white(), hexc("#a1a1aa"), hexc("#1c1c1f"))
    } else {
        (gpui::white(), hexc("#111111"), hexc("#71717a"), hexc("#f4f4f5"))
    };
    let r = d.card_radius();
    let title = if d.app_name.trim().is_empty() { d.name.clone() } else { d.app_name.trim().to_string() };
    // «Imagen» con la imagen subida: la imagen y un velo para que se lea el texto (como en su app).
    let cover = cover.filter(|_| d.hero == "imagen");
    let hero = div()
        .relative()
        .overflow_hidden()
        .rounded(px(r))
        .h(px(160.0))
        .map(|h| if d.hero == "liso" { h.bg(a1) } else { h.bg(linear_gradient(135.0, linear_color_stop(a1, 0.0), linear_color_stop(a2, 1.0))) })
        .children(cover.map(|img| {
            div()
                .absolute()
                .inset_0()
                .child(gpui::StyledImage::object_fit(gpui::img(img), gpui::ObjectFit::Cover).size_full())
                .child(div().absolute().inset_0().bg(linear_gradient(180.0, linear_color_stop(gpui::black().opacity(0.1), 0.0), linear_color_stop(gpui::black().opacity(0.6), 1.0))))
        }))
        .child(
            div()
                .absolute()
                .inset_0()
                .p(px(16.0))
                .flex()
                .flex_col()
                .justify_end()
                .gap(px(4.0))
                .child(div().text_xs().text_color(gpui::white().opacity(0.8)).child("Hola"))
                .child(div().text_xl().font_weight(FontWeight::BOLD).font_family(d.font_family()).text_color(gpui::white()).child(title.clone())),
        );
    let welcome = if d.welcome.trim().is_empty() { "Aquí verás cada avance de tu proyecto…".to_string() } else { d.welcome.trim().to_string() };
    let sample = |t: &str, s: &str| {
        div()
            .rounded(px(r))
            .bg(card)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).font_family(d.font_family()).text_color(fg).child(t.to_string()))
            .child(div().text_xs().text_color(muted).child(s.to_string()))
    };
    let screen = div()
        .h(px(620.0))
        .overflow_hidden()
        .rounded(px(32.0))
        .bg(bg)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(portal_mark(logo, &d.name, a1, 28.0, 8.0))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(fg).child(title)),
        )
        .child(hero)
        .child(div().text_sm().text_color(muted).line_clamp(3).child(welcome))
        .child(sample("Reporte de hoy", "3 cosas hechas"))
        .child(sample("Por aprobar", "2 publicaciones esperan"))
        .child(div().h(px(40.0)).rounded(px(if d.radius == "redondo" { 999.0 } else { r * 0.5 })).bg(a1).flex().items_center().justify_center().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(gpui::white()).child("Enviar"));
    div()
        .w(px(360.0))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .child(div().w_full().rounded(px(40.0)).bg(hexc("#0b0b0c")).p(px(10.0)).child(screen))
        .child(div().text_xs().text_color(p.muted).child("Una muestra con contenido de ejemplo. La app de verdad, con «Abrir su app»."))
}
