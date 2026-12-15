//! Mi negocio › Conexiones: cómo está todo con lo que habla la app, medido de verdad
//! (`schwarck_core::health`): el servidor y la base de Supabase, la web, las funciones de Supabase,
//! Claude (el MCP de Negocio), la API de Negocio y Meta.

use crate::portal_view::{block, conn_of};
use crate::shared::{MenuChoice, copy_menu_button, count_text};
use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use schwarck_core::api_keys;
use schwarck_core::health::{self, Level, Probe};
use schwarck_core::work::now_ms;
use schwarck_ui::*;
use serde_json::Value;
use std::collections::BTreeMap;

/// El chip de estado de una prueba.
fn level_chip(level: Option<Level>, p: Palette) -> Div {
    let (label, tone) = match level {
        Some(Level::Ok) => ("Conectado", Tone::Success),
        Some(Level::Slow) => ("Lento", Tone::Warning),
        Some(Level::Down) => ("Sin conexión", Tone::Danger),
        None => ("Sin mirar", Tone::Default),
    };
    hero_chip(label, tone, ChipVariant::Soft, None, false, p)
}

/// Un punto de color con el estado.
fn dot(level: Option<Level>, p: Palette) -> Div {
    let c = match level {
        Some(Level::Ok) => p.success,
        Some(Level::Slow) => p.warning,
        Some(Level::Down) => p.danger,
        None => p.muted,
    };
    div().size(px(8.0)).flex_none().rounded_full().bg(c)
}

/// Una línea «etiqueta · valor» dentro de una tarjeta.
fn line(label: &str, value: impl Into<String>, p: Palette) -> Div {
    detail_row(label.to_string(), div().truncate().font_weight(FontWeight::MEDIUM).child(value.into()), p)
}

/// Los botones del pie de una tarjeta.
fn actions(items: Vec<AnyElement>) -> Div {
    div().flex().flex_wrap().gap_token(Space::S).pt_token(Space::Xs).children(items)
}

/// La tarjeta de un servicio: icono, nombre, qué hace, su estado y sus datos.
fn service(ico: IconName, title: &str, desc: &str, chip: Div, body: Div, p: Palette) -> Div {
    icon_panel(ico, None, title.to_string(), desc.to_string(), Some(chip.into_any_element()), body.flex_1(), p).flex_1().min_w(px(340.0))
}

/// Lo que traerá un servicio que aún no está: una línea por cosa, con su marca.
fn soon_list(items: &[&str], note: &str, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_token(Space::S)
        .children(items.iter().map(|t| div().flex().items_start().gap_token(Space::S).child(div().pt(px(2.0)).child(icon(IconName::Check, 14.0, p.muted))).child(div().text_sm().text_color(p.fg).child(t.to_string()))))
        .child(div().pt_token(Space::Xs).text_xs().text_color(p.muted).child(note.to_string()))
}

fn probe_level(p: &Option<Probe>) -> Option<Level> {
    p.as_ref().map(Probe::level)
}

fn probe_text(p: &Option<Probe>) -> String {
    p.as_ref().map(Probe::text).unwrap_or_else(|| "Sin mirar".into())
}

/// «hace 3 min» a partir de milisegundos.
fn ago_ms(ms: i64, now: i64) -> String {
    let s = ((now - ms) / 1000).max(0);
    match s {
        0..=44 => "hace un momento".into(),
        45..=5399 => format!("hace {} min", (s + 30) / 60),
        5400..=86_399 => format!("hace {} h", (s + 1800) / 3600),
        _ => format!("hace {} días", s / 86_400),
    }
}

/// «Conexiones MCP y API»: una llave por cada aplicación, con sus permisos. Vale para el
/// conector de Claude (en su dirección) y para la API. La recién creada se enseña una vez.
fn api_card(app: &SchwarckApp, now: i64, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let report = app.neg.health.as_ref();
    let probe = report.and_then(|r| r.functions.iter().find(|(n, _)| *n == "negocio-api")).map(|(_, pr)| pr);
    let keys = report.and_then(|r| r.api_keys.as_deref());
    let signed = report.is_some_and(|r| r.email.is_some());
    let chip = |text: String, tone: Tone| hero_chip(text, tone, ChipVariant::Soft, None, false, p);
    let state = match (probe, keys) {
        (Some(pr), _) if pr.status == 404 => chip("Sin publicar".into(), Tone::Warning),
        (_, Some([])) => chip("Sin conexiones".into(), Tone::Default),
        (_, Some(list)) => chip(count_text(list.len(), "conexión", "conexiones"), Tone::Success),
        (_, None) if report.is_some() && !signed => chip("Sin sesión".into(), Tone::Default),
        (_, None) => chip("Sin mirar".into(), Tone::Default),
    };
    let mut body = div().flex().flex_col().gap_token(Space::S);
    if let Some((name, token)) = &app.neg.api_token {
        let (copy, mcp) = (token.clone(), api_keys::mcp_url(token));
        let shown = mcp.clone();
        body = body.child(
            Card::new(p)
                .variant(CardSurface::Secondary)
                .radius(Radius::Card)
                .header(
                    format!("Conexión «{name}»"),
                    Some("Cópiala ahora: no se vuelve a enseñar. Trátala como una contraseña. Pega la dirección como conector personalizado (MCP).".into()),
                    None,
                )
                .child(div().w_full().text_xs().font_family("Consolas").text_color(p.fg).child(shown))
                .child(actions(vec![
                    hero_button_icon("conn-api-mcp", IconName::Copy, "Copiar dirección MCP", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.copy_text_toast(mcp.clone(), "Dirección MCP copiada", cx))).into_any_element(),
                    hero_button("conn-api-copy", "Copiar llave de la API", BtnVariant::Secondary, p).on_click(cx.listener(move |this, _ev, _w, cx| this.copy_text_toast(copy.clone(), "Llave copiada", cx))).into_any_element(),
                    hero_button("conn-api-done", "Ya la guardé", BtnVariant::Ghost, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.neg.api_token = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                ])),
        );
    }
    body = match keys {
        Some([]) | None if app.neg.api_token.is_none() => body.child(soon_list(
            &["Una conexión por cada app que conectes, con lo que puede tocar", "Marketing, Ventas, Trabajo, Páginas y Dinero, con imágenes, vídeos y recibos", "Se quita una sin tocar las demás"],
            if signed || report.is_none() { "La dirección se enseña una sola vez, al crearla." } else { "Inicia sesión para crear conexiones." },
            p,
        )),
        list => body.children(list.unwrap_or_default().iter().map(|k| {
            let (id, name) = (k.id.clone(), k.name.clone());
            let used = match &k.last_used_at {
                Some(t) => format!("usada {}", schwarck_core::portal::ago(t, now)),
                None => "sin usar".into(),
            };
            let drop = icon_button(gpui::ElementId::Name(format!("conn-api-rm-{}", k.id).into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p)
                .tip("Quitar la conexión", p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.api_key_ask_revoke(&id, &name, cx)));
            ListRow::new(format!("conn-api-{}", k.id), format!("{} · {}… · {used}", k.name, k.prefix), p).lead(icon_tile(IconName::Lock, 36.0, None, p)).detail(api_keys::scopes_text(&k.scopes)).trailing(drop)
        })),
    };
    let copy = copy_menu_button(
        app,
        "conn-api-info",
        "Copiar",
        vec![MenuChoice::new("url", "La dirección", "Donde empieza la API"), MenuChoice::new("example", "Un ejemplo", "La primera petición, para pegar en una terminal")],
        |this, k, cx| {
            let (text, said) = if k == "url" { (api_keys::base_url(), "Dirección copiada") } else { (api_keys::example(""), "Ejemplo copiado") };
            this.copy_text_toast(text, said, cx);
        },
        p,
        cx,
    );
    let busy = app.neg.api_busy;
    let new = button("conn-api-new", if busy { "Un momento…" } else { "Nueva conexión" }, BtnVariant::Secondary, BtnSize::Md, Some(IconName::Plus), None, busy, busy, p).on_click(cx.listener(|this, _ev, w, cx| this.api_key_open_form(w, cx)));
    body = body.child(actions(vec![new.into_any_element(), copy]).mt_auto());
    service(IconName::Code, "Conexiones MCP y API", "Una por cada app que conectes, con lo que puede tocar. La misma sirve para el conector MCP y para la API.", state, body, p)
}

impl SchwarckApp {
    /// «Nueva conexión»: hace falta la sesión del estudio.
    pub fn api_key_open_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session_email.is_none() {
            return self.open_modal(ModalKind::Login, window, cx);
        }
        self.prefill_form(ModalKind::NewApiKey, BTreeMap::from([("preset", "marketing".to_string())]), window, cx);
    }

    pub fn submit_api_key(&mut self, v: &BTreeMap<&'static str, String>, cx: &mut Context<Self>) {
        let text = |k: &str| v.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let name: String = text("name").chars().take(60).collect();
        let preset = text("preset");
        let scopes: Vec<String> = if preset == "custom" {
            api_keys::SCOPES.iter().filter(|(k, ..)| !text(k).is_empty()).map(|(k, ..)| k.to_string()).collect()
        } else {
            api_keys::preset_scopes(&preset).into_iter().map(String::from).collect()
        };
        if scopes.is_empty() {
            self.form_error = Some("Elige al menos un permiso.".into());
            return cx.notify();
        }
        self.close_modal(cx);
        self.neg.api_busy = true;
        self.portal_job(
            cx,
            {
                let name = name.clone();
                move |db, _| {
                    let c = conn_of(&db)?;
                    let token = block(api_keys::issue(&c, &name, &scopes))?;
                    Ok((token, block(api_keys::list(&c)).ok()))
                }
            },
            move |this, r, cx| {
                this.neg.api_busy = false;
                match r {
                    Ok((token, keys)) => {
                        this.neg.api_token = Some((name, token));
                        this.api_keys_set(keys);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
        cx.notify();
    }

    /// La lista recién leída; si no se pudo leer, se queda la que había.
    fn api_keys_set(&mut self, keys: Option<Vec<api_keys::ApiKey>>) {
        if let (Some(r), Some(keys)) = (self.neg.health.as_mut(), keys) {
            r.api_keys = Some(keys);
        }
    }

    fn api_key_ask_revoke(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        self.request_delete(
            ConfirmDelete { table: "__api_key__", ids: vec![id.into()], heading: format!("¿Quitar la conexión «{name}»?"), message: "Esa aplicación deja de entrar al momento. No se puede deshacer: si hace falta, se crea otra.".into(), close_editor: false },
            cx,
        );
    }

    pub fn api_key_revoke(&mut self, id: String, cx: &mut Context<Self>) {
        self.neg.api_busy = true;
        self.portal_job(
            cx,
            move |db, _| {
                let c = conn_of(&db)?;
                block(api_keys::revoke(&c, &id))?;
                Ok(block(api_keys::list(&c)).ok())
            },
            |this, r, cx| {
                this.neg.api_busy = false;
                match r {
                    Ok(keys) => {
                        this.api_keys_set(keys);
                        this.push_toast("Conexión quitada", Tone::Default, cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
            },
        );
        cx.notify();
    }
}

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let now = now_ms();
    let report = app.neg.health.as_ref();
    let busy = app.neg.health_busy;

    // Arriba: cómo está todo y «Comprobar ahora».
    let (good, total) = report.map(|r| r.score()).unwrap_or((0, 0));
    let all_good = total > 0 && good == total;
    let (title, tone) = if report.is_none() {
        ("Comprobando las conexiones…".to_string(), Tone::Default)
    } else if all_good {
        ("Todo conectado".to_string(), Tone::Success)
    } else {
        let bad = total - good;
        (format!("{bad} {} por revisar", if bad == 1 { "conexión" } else { "conexiones" }), Tone::Warning)
    };
    let pct = if total == 0 { 0.0 } else { good as f32 * 100.0 / total as f32 };
    let ring = div().relative().flex_none().size(px(64.0)).child(progress_circle(pct, 64.0, tone, false, p)).child(
        div().absolute().inset_0().flex().items_center().justify_center().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(if total == 0 { "…".to_string() } else { format!("{good}/{total}") }),
    );
    let when = match report {
        Some(r) => format!("Comprobado {}", ago_ms(r.checked_at, now)),
        None => "Midiendo cuánto tarda cada una…".into(),
    };
    let head = hero_card(CardVariant::Default, p).w_full().child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_token(Space::L)
            .child(ring)
            .child(div().flex().min_w(px(240.0)).flex_1().flex_col().gap(px(2.0)).child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title)).child(div().text_sm().text_color(p.muted).child(when)))
            .child(
                button("conn-check", if busy { "Comprobando…" } else { "Comprobar ahora" }, BtnVariant::Secondary, BtnSize::Md, Some(IconName::ArrowsRotateRight), None, busy, busy, p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.neg_check_health(cx))),
            ),
    );

    // Supabase: el servidor y tu base.
    let server = report.and_then(|r| r.server.clone());
    let database = report.and_then(|r| r.database.clone());
    let last_sync = app.db.get_meta(crate::SYNC_LAST_META).ok().flatten().and_then(|v| v.parse::<i64>().ok());
    let sync_ok = app.db.get_meta(crate::SYNC_OK_META).ok().flatten().is_some_and(|v| v == "1");
    let sync_result = app.db.get_meta(crate::SYNC_RESULT_META).ok().flatten().unwrap_or_default();
    let session = report.and_then(|r| r.email.clone()).or_else(|| app.session_email.clone());
    let supa_level = match (probe_level(&Some(server.clone()).flatten()), probe_level(&database)) {
        (Some(Level::Down), _) | (_, Some(Level::Down)) => Some(Level::Down),
        (Some(Level::Slow), _) | (_, Some(Level::Slow)) => Some(Level::Slow),
        (Some(Level::Ok), _) => Some(Level::Ok),
        _ => None,
    };
    let mut supa_body = div()
        .flex()
        .flex_col()
        .child(line("Servidor", probe_text(&server), p))
        .child(line("Tu base de datos", if session.is_some() { probe_text(&database) } else { "Sin sesión".to_string() }, p))
        .child(line("Sesión", session.clone().unwrap_or_else(|| "Sin iniciar".into()), p))
        .child(line(
            "Última sincronización",
            match last_sync {
                Some(ms) => format!("{} · {}", ago_ms(ms, now), if sync_ok { "bien" } else { "con error" }),
                None => "Aún ninguna en este equipo".into(),
            },
            p,
        ))
        .child(line("Cambios por subir", app.stats.pending_outbox.to_string(), p))
        .child(line("Archivos por subir", app.stats.pending_media.to_string(), p))
        .child(line("Proyecto", "zblcnysojrogwbflived", p));
    let mut auto = div().flex().flex_col().gap_token(Space::M).py_token(Space::S).child(
        switch_field("conn-auto", "Sincronizar sola", Some("Al abrir, tras cada cambio y cada pocos minutos.".into()), app.db.auto_sync_on(), SwitchSize::Md, SwitchIcons::default(), if app.last_toggled_switch == Some("conn-auto") { app.switch_seq } else { 0 }, p)
            .debug_selector(|| "conn-auto".into())
            .on_click(cx.listener(|this, _ev, _w, cx| this.set_auto_sync(!this.db.auto_sync_on(), cx))),
    );
    let rejected = app.sync_rejected_text();
    if let Some((title, why)) = rejected.clone() {
        auto = auto.child(hero_alert(Tone::Warning, title, Some(why.into()), None, p));
    }
    supa_body = supa_body.child(auto);
    if !sync_ok && !sync_result.is_empty() && last_sync.is_some() {
        supa_body = supa_body.child(hero_alert(Tone::Warning, "La última sincronización falló", Some(sync_result.into()), None, p));
    }
    let supa_actions = actions(vec![
            hero_button_icon("conn-sync", IconName::ArrowsRotateRight, if app.syncing && app.sync_loud { "Sincronizando…" } else { "Sincronizar ahora" }, BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, w, cx| {
                if this.sync_needs_login() {
                    this.open_modal(crate::ModalKind::Login, w, cx);
                } else {
                    this.trigger_sync(cx);
                }
            })).into_any_element(),
        ])
        .children(rejected.map(|_| hero_button("conn-sync-drop", "Dejar de subirlos", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| this.sync_ask_discard(cx)))));
    let supabase = service(IconName::CloudCheck, "Supabase", "Donde viven tus datos: el puente entre el escritorio y el teléfono.", level_chip(supa_level, p), supa_body.child(supa_actions), p);

    // La web.
    let web = report.and_then(|r| r.web.clone());
    let web_card = service(
        IconName::Globe,
        "La web",
        "schwarckdev.com: tu página y los enlaces públicos que compartes.",
        level_chip(probe_level(&web), p),
        div()
            .flex()
            .flex_col()
            .child(line("Dirección", health::WEB_URL.trim_start_matches("https://"), p))
            .child(line("Estado", probe_text(&web), p))
            .child(line("Código", web.as_ref().map(|w| if w.status == 0 { "—".to_string() } else { w.status.to_string() }).unwrap_or_else(|| "—".into()), p))
            .child(line("Enlaces públicos", "Documentos, propuestas y portal", p))
            .children(web.as_ref().filter(|w| !w.ok && !w.detail.is_empty()).map(|w| hero_alert(Tone::Warning, "No responde", Some(w.detail.clone().into()), None, p)))
            .child(actions(vec![hero_button_icon("conn-web-open", IconName::Globe, "Abrir la web", BtnVariant::Secondary, p).on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(health::WEB_URL))).into_any_element()])),
        p,
    );

    // Las funciones de Supabase.
    let mut fn_body = div().flex().flex_col();
    let fns = report.map(|r| r.functions.clone()).unwrap_or_default();
    for (name, desc) in health::FUNCTIONS {
        let probe = fns.iter().find(|(n, _)| *n == name).map(|(_, pr)| pr.clone());
        fn_body = fn_body.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .py(px(6.0))
                .child(dot(probe.as_ref().map(Probe::level), p))
                .child(row_text(name, desc, p))
                .child(div().flex_none().text_xs().text_color(p.muted).child(probe.as_ref().map(Probe::text).unwrap_or_else(|| "Sin mirar".into()))),
        );
    }
    let fn_level = if fns.is_empty() {
        None
    } else if fns.iter().any(|(_, pr)| !pr.ok) {
        Some(Level::Down)
    } else if fns.iter().any(|(_, pr)| pr.level() == Level::Slow) {
        Some(Level::Slow)
    } else {
        Some(Level::Ok)
    };
    let functions = service(IconName::Thunderbolt, "Funciones de Supabase", "Lo que corre en el servidor por ti, sin la web.", level_chip(fn_level, p), fn_body, p);

    // Claude: el MCP de Negocio.
    let mcp: Option<Value> = report.and_then(|r| r.negocio_mcp.clone());
    let str_of = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let (mcp_chip, mcp_lines) = match (&mcp, report) {
        (Some(st), _) => {
            let used = str_of(st, "last_used_at");
            (
                hero_chip("Conectado", Tone::Success, ChipVariant::Soft, None, false, p),
                div().flex().flex_col().child(line("Dirección creada", schwarck_core::portal::ago(&str_of(st, "created_at"), now), p)).child(line("Se usó", if used.is_empty() { "Aún no".to_string() } else { schwarck_core::portal::ago(&used, now) }, p)),
            )
        }
        (None, Some(r)) if r.email.is_none() => (hero_chip("Sin sesión", Tone::Default, ChipVariant::Soft, None, false, p), muted_text("Inicia sesión para ver si hay dirección MCP.", p)),
        (None, Some(_)) => (hero_chip("Sin conectar", Tone::Default, ChipVariant::Soft, None, false, p), muted_text("Crea la dirección y pégala como conector personalizado: se verán tus marcas y se cargará el calendario del mes.", p)),
        (None, None) => (hero_chip("Sin mirar", Tone::Default, ChipVariant::Soft, None, false, p), div()),
    };
    let month = schwarck_core::models::today_iso();
    let month = &month[..7];
    let by_claude: Vec<&schwarck_core::models::Post> = app.snapshot.posts.iter().filter(|x| x.extra.get("origin").and_then(Value::as_str) == Some("claude")).collect();
    let claude_month = by_claude.iter().filter(|x| x.date.starts_with(month)).count();
    let mcp_lines = mcp_lines.child(line("Agregadas por MCP este mes", format!("{claude_month} de {} publicaciones", by_claude.len()), p));
    let claude = service(
        IconName::Sparkles,
        "Conector MCP (dirección de antes)",
        "La dirección de antes, para todo Marketing: marcas, campañas y calendario con sus imágenes y vídeos. Para otros permisos, crea una conexión.",
        mcp_chip,
        mcp_lines.child(actions(vec![hero_button_icon("conn-claude", IconName::Sparkles, "Gestionar la conexión", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_open_claude(cx))).into_any_element()])),
        p,
    );

    let api = api_card(app, now, p, cx);

    // Lo que viene (plan F12): Meta.
    let soon = |ico: IconName, title: &str, desc: &str, items: &[&str], note: &str| {
        service(ico, title, desc, hero_chip("Próximamente", Tone::Accent, ChipVariant::Soft, None, false, p), soon_list(items, note, p), p)
    };
    let meta = soon(
        IconName::Megaphone,
        "Meta: Instagram y Facebook",
        "Publicar lo programado y traer los resultados de cada publicación.",
        &["Publicar a su hora lo que está programado", "Traer alcance, interacción y leads de cada publicación", "Ver la cuenta conectada, sus permisos y cuándo caduca"],
        "Falta la app de Meta verificada (Business Login).",
    );

    // Las tarjetas de una misma fila miden lo mismo.
    let grid = div().w_full().flex().flex_wrap().items_stretch().gap_token(Space::L).child(supabase).child(web_card).child(functions).child(claude).child(api).child(meta);
    div().w_full().flex().flex_col().gap_token(Space::L).child(head).when(report.is_some_and(|r| !r.session_error.is_empty() && r.email.is_none()), |d| {
        d.child(hero_alert(Tone::Default, "Sin sesión del estudio", Some("Lo que necesita tu cuenta (la base y el conector MCP) se mira al iniciar sesión.".into()), None, p))
    }).child(grid).into_any_element()
}
