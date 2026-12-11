//! Crecer › Portal de clientes 1:1 con `src/ui/negocio/screens/Portal.jsx`: la cabecera con
//! «Abrir el portal» y sus demos, la entrada con la cuenta del estudio y las pestañas Resumen,
//! Portales, Accesos e Identidad. El Resumen trae las cifras, la actividad de 8 semanas, las
//! personas por portal, lo que piden los clientes (convertible en tarea), «Al día con los
//! portales» y el trabajo de hoy para el reporte de cada cliente. Las reglas están en
//! `schwarck_core::portal` y las llamadas a Supabase en `schwarck_core::portal_io`.

use crate::customers::panel;
use crate::marketing_view::hexc;
use crate::pages_view::{below_end, menu_row, panel_box};
use crate::tasks::WEB_ADMIN;
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_core::db::LocalDb;
use schwarck_core::models::{DashboardSnapshot, now_iso, today_iso};
use schwarck_core::portal::{self as pt, Ask, AskKind, Differ, PortalClient, WorkGroup};
use schwarck_core::portal_io::{self as pio, Summary};
use schwarck_ui::*;
use serde_json::Value;
use std::collections::HashSet;

/// `PORTAL_TABS`.
pub const TABS: [(&str, &str); 4] = [("resumen", "Resumen"), ("clientes", "Portales"), ("accesos", "Accesos"), ("identidad", "Identidad")];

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

#[derive(Default)]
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
    /// El menú abierto: «open» (las demos) o el id de un portal.
    pub menu: Option<String>,
    pub seq: u64,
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
                let portals = (tab == "clientes").then(|| block(pio::load_portals(&c)));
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
                            this.portal_set_portals(p);
                        }
                    }
                    Err(e) => this.portal.conn = Conn::Out(e),
                }
                let _ = cx;
            },
        );
    }

    fn portal_set_portals(&mut self, r: Result<(Vec<PortalClient>, Vec<Value>), String>) {
        match r {
            Ok(p) => {
                self.portal.portals = Some(p);
                self.portal.portals_error.clear();
            }
            Err(e) => self.portal.portals_error = e,
        }
    }

    pub fn portal_go_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.portal.tab = tab;
        self.portal.menu = None;
        if tab == "clientes" {
            self.portal_load_portals(cx);
        }
        cx.notify();
    }

    fn portal_load_portals(&mut self, cx: &mut Context<Self>) {
        self.portal_job(cx, |db, _| block(pio::load_portals(&conn_of(&db)?)), |this, r, _| this.portal_set_portals(r));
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

/* ── Pantalla ──────────────────────────────────────────────────────────── */

pub fn render_portal(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    // «Abrir el portal» con el menú de las demos.
    let open_btn = hero_button_md("pt-open", Some(IconName::ArrowUpRightFromSquare), "Abrir el portal", BtnVariant::Primary, p).on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(&pt::portal_home_url())));
    let more = hero_button_icon("pt-open-more", IconName::ChevronDown, "Otras formas de abrirlo", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_toggle_menu("open".into(), cx)));
    let mut actions = div().relative().flex().items_center().gap(px(2.0)).child(open_btn).child(more);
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
            let bar = div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(sliding_tabs(&app.tabs_reg, "pt-tabs", idx, TabsVariant::Track, items, p))
                .child(div().flex().items_center().gap(px(8.0)).text_xs().text_color(p.muted).child(soft_chip("Conectado", Tone::Success, p)).child(email.clone()));
            let view = match ui.tab {
                "clientes" => portales(app, p, cx),
                "accesos" => on_the_web("Accesos y permisos", "Quién entra en cada portal, sus invitaciones y lo que puede hacer cada persona.", "#/portal/accesos", p, cx),
                "identidad" => on_the_web("Identidad", "Los colores, la tipografía, las esquinas, la portada y el nombre de la app de cada cliente.", "#/portal/identidad", p, cx),
                _ => resumen(app, p, cx),
            };
            div().flex().flex_col().gap(px(16.0)).child(bar).child(view).into_any_element()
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
        .child(div().text_sm().text_color(p.muted).child("Entra con el correo y la contraseña de tu cuenta del estudio. Si aún no la tienes, créala una vez desde el panel web (Crecer › Portal de clientes › Crear cuenta)."))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(hero_button_md("pt-login", None, "Entrar", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::Login, w, cx))))
                .child(hero_button_md("pt-retry", Some(IconName::ArrowRotateRight), "Volver a probar", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.portal_refresh(cx))))
                .child(
                    hero_button_md("pt-web", Some(IconName::ArrowUpRightFromSquare), "Crear la cuenta en la web", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(&format!("{WEB_ADMIN}#/portal")))),
                ),
        );
    surface_card(p).p(px(24.0)).flex().flex_wrap().gap(px(24.0)).child(left).child(right).into_any_element()
}

/// Lo que todavía se hace en el panel web (Accesos e Identidad).
fn on_the_web(title: &str, text: &str, route: &'static str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let btn = hero_button_md(ElementId::Name(format!("pt-web-{route}").into()), Some(IconName::ArrowUpRightFromSquare), "Abrir en la web", BtnVariant::Secondary, p)
        .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&format!("{WEB_ADMIN}{route}"))))
        .into_any_element();
    empty_state(IconName::Globe, title.to_string(), format!("{text} En el escritorio llega pronto; mientras, se hace en el panel web."), Some(btn), p).into_any_element()
}

/* ── Resumen ───────────────────────────────────────────────────────────── */

fn resumen(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    let wide = app.view_w >= 1024.0;
    let mut col = div().flex().flex_col().gap(px(16.0));
    match &ui.summary {
        None => {
            col = col.child(skeleton_box("pt-sk-kpi", 1100.0, 144.0, 24.0, p)).child(skeleton_box("pt-sk-ch", 1100.0, 256.0, 24.0, p));
        }
        Some(s) => {
            let cell = |id: &str, label: &'static str, value: String, sub: String, tone: Option<Tone>, tab: Option<&'static str>, cx: &mut Context<SchwarckApp>| {
                let spec = KpiSpec { label, value, sub, tone, delta: None, spark: Vec::new(), spark_color: None };
                let c = kpi_cell(ElementId::Name(format!("pt-kpi-{id}").into()), spec, tab.is_some(), p);
                match tab {
                    Some(t) => c.on_click(cx.listener(move |this, _ev, _w, cx| this.portal_go_tab(t, cx))).into_any_element(),
                    None => c.into_any_element(),
                }
            };
            let avg = s.avg();
            let kpis = kpi_group_interactive(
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
                    cell(
                        "rate",
                        "Valoración",
                        pt::rating_text(avg),
                        if avg.is_some() { format!("Media de {}", pt::plural(s.ratings.len(), "cliente", "clientes")) } else { "Sin valoraciones".into() },
                        None,
                        None,
                        cx,
                    ),
                ],
                p,
            );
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
            let activity = widget("Actividad", Some("Lo que te mandaron y las peticiones, semana a semana".into()), None, chart, p);
            let by = s.by_portal();
            let people: AnyElement = if by.iter().any(|(_, n)| *n > 0) {
                let parts: Vec<DonutPart> = by.iter().map(|(l, n)| DonutPart { label: l.clone(), value: *n as f64, color: None }).collect();
                donut_chart_fmt(&parts, "Accesos", None, 140.0, DonutLayout::Stack, None, vec![], &|v: f64| format!("{v:.0}"), p).into_any_element()
            } else {
                div().text_sm().text_color(p.muted).child("Nadie con acceso todavía. Dalo en Accesos.").into_any_element()
            };
            let per_portal = widget("Personas por portal", None, None, people, p);
            let row = if wide {
                div().flex().gap(px(16.0)).child(div().flex_1().min_w(px(0.0)).child(activity)).child(div().w(px(380.0)).flex_none().child(per_portal))
            } else {
                div().flex().flex_col().gap(px(16.0)).child(activity).child(per_portal)
            };
            col = col.child(kpis).child(row);
        }
    }
    let asks = asks_panel(app, p, cx);
    let sync = sync_panel(app, p, cx);
    let pair = if wide {
        div().flex().items_start().gap(px(16.0)).child(div().flex_1().min_w(px(0.0)).child(asks)).child(div().flex_1().min_w(px(0.0)).child(sync))
    } else {
        div().flex().flex_col().gap(px(16.0)).child(asks).child(sync)
    };
    col.child(pair).child(today_panel(app, p, cx)).into_any_element()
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
        return col.child(panel("Lo que te piden tus clientes", Some("Cargando…".into()), None, body, p)).into_any_element();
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
        col = col.child(card);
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
            list = list.child(
                div()
                    .id(ElementId::Name(format!("pt-ask-{i}").into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(16.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .hover(move |s| s.bg(hover))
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
                        hero_button_icon(ElementId::Name(format!("pt-ask-o-{i}").into()), IconName::ArrowUpRightFromSquare, "Abrir en la app", BtnVariant::Ghost, p)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url))),
                    ),
            );
        }
        list.into_any_element()
    };
    col.child(panel("Lo que te piden tus clientes", Some(desc), None, body, p)).into_any_element()
}

/// `Sync`: «Al día con los portales» y los datos que difieren.
fn sync_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let ui = &app.portal;
    let status = if ui.sync_status.is_empty() { "Proyectos, documentos y datos de cada cliente.".to_string() } else { ui.sync_status.clone() };
    let btn = hero_button_md("pt-sync", Some(IconName::ArrowRotateRight), if ui.syncing { "Sincronizando…" } else { "Sincronizar ahora" }, BtnVariant::Secondary, p)
        .when(!ui.syncing, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.portal_sync(cx))))
        .into_any_element();
    let mut body = div().flex().flex_col().gap(px(4.0)).text_sm().text_color(p.muted).children(
        [
            "Proyectos: etapas, avance, horas y lo próximo; cada etapa completada llega como hito.",
            "Facturas y propuestas publicadas: pagos, aperturas y firmas.",
            "Datos del cliente: correo, teléfono, dirección y web, en los dos lados.",
        ]
        .map(|t| div().child(format!("· {t}"))),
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
    panel("Al día con los portales", Some(status), Some(btn), body, p).into_any_element()
}

/// `Today`: lo terminado hoy, listo para el reporte diario de cada cliente.
fn today_panel(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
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
            col = col.child(card);
        }
        col.into_any_element()
    };
    panel("Trabajo de hoy", Some("Lo que terminaste hoy, listo para el reporte diario de cada cliente.".into()), None, body, p).into_any_element()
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
    );
    if clients.is_empty() {
        let btn = hero_button_md("pt-new-web", Some(IconName::Plus), "Nuevo portal", BtnVariant::Primary, p)
            .on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(&format!("{WEB_ADMIN}#/portal/clientes"))))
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
    let mut grid = div().flex().flex_wrap().gap(px(12.0));
    for x in clients {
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
        let mut menu_cell = div().relative().child(
            hero_button_icon(ElementId::Name(format!("pt-p-menu-{}", x.id).into()), IconName::EllipsisVertical, format!("Opciones de {}", x.name), BtnVariant::Ghost, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.portal_toggle_menu(id.clone(), cx))),
        );
        if ui.menu.as_deref() == Some(x.id.as_str()) {
            let (a, d, o) = (x.id.clone(), x.id.clone(), open_url.clone());
            let web = |route: &str| format!("{WEB_ADMIN}#/portal/{route}");
            let (perms_url, claude_url) = (web("clientes"), web("clientes"));
            let rows = vec![
                menu_row(format!("pt-m-open-{}", x.id), Some(IconName::ArrowUpRightFromSquare), "Abrir su app", None, false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.menu = None;
                        cx.open_url(&o);
                    }))
                    .into_any_element(),
                menu_row(format!("pt-m-perms-{}", x.id), Some(IconName::Lock), "Permisos", Some("Qué puede ver y hacer su gente (en la web)"), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.menu = None;
                        cx.open_url(&perms_url);
                    }))
                    .into_any_element(),
                menu_row(format!("pt-m-claude-{}", x.id), Some(IconName::Link), "Conectar Claude", Some("Que cargue su calendario (en la web)"), false, false, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.portal.menu = None;
                        cx.open_url(&claude_url);
                    }))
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
        let card = surface_card(p)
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
                    .child(
                        div()
                            .size(px(44.0))
                            .flex_none()
                            .rounded(px(12.0))
                            .bg(accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(gpui::white())
                            .child(pt::initials(&x.name)),
                    )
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
            .child(div().flex().items_center().gap(px(8.0)).child(who).child(div().flex_1()).when(changed > 0, |d| {
                d.child(div().text_xs().text_color(p.muted).child(pt::plural(changed, "permiso cambiado", "permisos cambiados")))
            }))
            .child(
                div().flex().gap(px(8.0)).child(
                    hero_button(ElementId::Name(format!("pt-p-open-{}", x.id).into()), "Abrir", BtnVariant::Secondary, p).on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&o2))),
                ).child(
                    hero_button(ElementId::Name(format!("pt-p-people-{}", x.id).into()), format!("Personas · {}", people.len()), BtnVariant::Secondary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.portal_go_tab("accesos", cx))),
                ),
            );
        let w = (app.view_w - 64.0 - 12.0 * (cols as f32 - 1.0)) / cols as f32;
        grid = grid.child(div().w(px(w.max(260.0))).child(card));
    }
    div().flex().flex_col().gap(px(16.0)).child(top).child(grid).into_any_element()
}
