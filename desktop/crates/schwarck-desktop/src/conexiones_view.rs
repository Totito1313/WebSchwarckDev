//! Mi negocio › Conexiones: cómo está todo con lo que habla la app, medido de verdad
//! (`schwarck_core::health`): el servidor y la base de Supabase, la web, las funciones de Supabase,
//! Claude (el MCP de Negocio), la API de Negocio y Meta.

use crate::SchwarckApp;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_core::health::{self, Level, Probe};
use schwarck_core::work::now_ms;
use schwarck_ui::*;
use serde_json::Value;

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
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(6.0))
        .text_sm()
        .child(div().text_color(p.muted).child(label.to_string()))
        .child(div().min_w(px(0.0)).truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(value.into()))
}

/// La tarjeta de un servicio: icono, nombre, qué hace, su estado y sus datos.
fn service(ico: IconName, title: &str, desc: &str, chip: Div, body: Div, p: Palette) -> Div {
    hero_card(CardVariant::Default, p)
        .flex_1()
        .min_w(px(340.0))
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(crate::copia_view::round_icon(ico, 40.0, 14.0, p.surface_secondary, p.fg))
                .child(div().flex().min_w(px(0.0)).flex_1().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.to_string())).child(div().text_xs().text_color(p.muted).child(desc.to_string())))
                .child(chip),
        )
        .child(body.flex_1())
}

/// Lo que traerá un servicio que aún no está: una línea por cosa, con su marca.
fn soon_list(items: &[&str], note: &str, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(items.iter().map(|t| div().flex().items_start().gap(px(8.0)).child(div().pt(px(2.0)).child(icon(IconName::Check, 14.0, p.muted))).child(div().text_sm().text_color(p.fg).child(t.to_string()))))
        .child(div().pt(px(4.0)).text_xs().text_color(p.muted).child(note.to_string()))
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
            .gap(px(16.0))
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
    if !sync_ok && !sync_result.is_empty() && last_sync.is_some() {
        supa_body = supa_body.child(hero_alert(Tone::Warning, "La última sincronización falló", Some(sync_result.into()), None, p));
    }
    let supa_actions = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .pt(px(4.0))
        .child(
            hero_button_icon("conn-sync", IconName::ArrowsRotateRight, if app.syncing { "Sincronizando…" } else { "Sincronizar ahora" }, BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, w, cx| {
                if this.session_email.is_some() {
                    this.trigger_sync(cx);
                } else {
                    this.open_modal(crate::ModalKind::Login, w, cx);
                }
            })),
        );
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
            .child(div().flex().pt(px(4.0)).child(hero_button_icon("conn-web-open", IconName::Globe, "Abrir la web", BtnVariant::Secondary, p).on_click(cx.listener(|_this, _ev, _w, cx| cx.open_url(health::WEB_URL))))),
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
                .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name)).child(div().truncate().text_xs().text_color(p.muted).child(desc)))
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
                div().flex().flex_col().child(line("Dirección creada", schwarck_core::portal::ago(&str_of(st, "created_at"), now), p)).child(line("Claude la usó", if used.is_empty() { "Aún no".to_string() } else { schwarck_core::portal::ago(&used, now) }, p)),
            )
        }
        (None, Some(r)) if r.email.is_none() => (hero_chip("Sin sesión", Tone::Default, ChipVariant::Soft, None, false, p), div().text_sm().text_color(p.muted).child("Inicia sesión para ver si Claude tiene dirección.")),
        (None, Some(_)) => (hero_chip("Sin conectar", Tone::Default, ChipVariant::Soft, None, false, p), div().text_sm().text_color(p.muted).child("Crea la dirección y pégala en Claude: verá tus marcas y cargará el calendario del mes.")),
        (None, None) => (hero_chip("Sin mirar", Tone::Default, ChipVariant::Soft, None, false, p), div()),
    };
    let month = schwarck_core::models::today_iso();
    let month = &month[..7];
    let by_claude: Vec<&schwarck_core::models::Post> = app.snapshot.posts.iter().filter(|x| x.extra.get("origin").and_then(Value::as_str) == Some("claude")).collect();
    let claude_month = by_claude.iter().filter(|x| x.date.starts_with(month)).count();
    let mcp_lines = mcp_lines.child(line("Cargó este mes", format!("{claude_month} de {} publicaciones", by_claude.len()), p));
    let claude = service(
        IconName::Sparkles,
        "Claude (MCP de Negocio)",
        "Claude ve tus marcas, tus campañas y el calendario, y carga lo planificado.",
        mcp_chip,
        mcp_lines.child(div().pt(px(8.0)).child(hero_button_icon("conn-claude", IconName::Sparkles, "Gestionar la conexión", BtnVariant::Secondary, p).on_click(cx.listener(|this, _ev, _w, cx| this.mk_open_claude(cx))))),
        p,
    );

    // Lo que viene (plan F12): la API de Negocio y Meta.
    let soon = |ico: IconName, title: &str, desc: &str, items: &[&str], note: &str| {
        service(ico, title, desc, hero_chip("Próximamente", Tone::Accent, ChipVariant::Soft, None, false, p), soon_list(items, note, p), p)
    };
    let api = soon(
        IconName::Code,
        "API de Negocio",
        "Para conectar otras apps con llaves por integración y permisos por recurso.",
        &["Una llave por cada app que conectes, con sus permisos", "Leer y escribir publicaciones, campañas y marcas", "Después, OAuth para apps de terceros"],
        "En el plan (F12).",
    );
    let meta = soon(
        IconName::Megaphone,
        "Meta: Instagram y Facebook",
        "Publicar lo programado y traer los resultados de cada publicación.",
        &["Publicar a su hora lo que está programado", "Traer alcance, interacción y leads de cada publicación", "Ver la cuenta conectada, sus permisos y cuándo caduca"],
        "Falta la app de Meta verificada (Business Login).",
    );

    // Las tarjetas de una misma fila miden lo mismo.
    let grid = div().w_full().flex().flex_wrap().items_stretch().gap(px(16.0)).child(supabase).child(web_card).child(functions).child(claude).child(api).child(meta);
    div().w_full().flex().flex_col().gap(px(16.0)).child(head).when(report.is_some_and(|r| !r.session_error.is_empty() && r.email.is_none()), |d| {
        d.child(hero_alert(Tone::Default, "Sin sesión del estudio", Some("Lo que necesita tu cuenta (la base y Claude) se mira al iniciar sesión.".into()), None, p))
    }).child(grid).into_any_element()
}
