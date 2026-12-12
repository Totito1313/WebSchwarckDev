//! Negocio › Copia de seguridad 1:1 con `Copia.jsx`: cómo está todo, las automáticas, la carpeta
//! sincronizada (`FolderCard`), el historial y restaurar (de una copia o de un archivo). Las reglas
//! están en `schwarck_core::backup`.
//!
//! En la web las automáticas y el historial viven en el servidor; aquí viven en este ordenador
//! (la carpeta de datos de la app), con el mismo formato de archivo, así una copia descargada en un
//! sitio se restaura en el otro.

use crate::{ConfirmDelete, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, ElementId, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use schwarck_core::backup::{self as bk, BackupMeta, FolderCfg, WORDS};
use schwarck_core::work::now_ms;
use schwarck_ui::*;
use serde_json::{Map, Value};
use std::path::PathBuf;

/// Lo que se va a restaurar (`ask`).
pub enum Ask {
    Backup(BackupMeta),
    File { name: String, data: Map<String, Value> },
}

#[derive(Default)]
pub struct CopiaUi {
    /// `list` (`None`: aún sin mirar).
    pub list: Option<Vec<BackupMeta>>,
    pub error: String,
    pub busy: &'static str,
    pub ask: Option<Ask>,
    pub folder: Option<FolderCfg>,
    /// Las copias que están en Supabase (de este equipo o de otro).
    pub remote: Vec<(schwarck_core::storage::FileRef, BackupMeta)>,
    /// La copia de Supabase que se está bajando para restaurarla.
    pub fetching: String,
    /// La pestaña del historial: `""` (todas), `auto`, `manual` o `remote` (solo en Supabase).
    pub hist: &'static str,
}

const RESTORE: &str = "__bk_restore__";

fn counts_of(data: &Map<String, Value>) -> std::collections::BTreeMap<String, usize> {
    bk::counts_of(data)
}

impl SchwarckApp {
    /// Al entrar en la pantalla: se miran las copias y la carpeta.
    pub fn bk_open(&mut self) {
        self.copia.list = Some(bk::list_backups(&bk::backups_dir()));
        self.copia.remote = bk::remote_backups(&self.db);
        self.copia.error.clear();
        self.copia.folder = Some(FolderCfg::load(&self.db));
    }

    fn bk_reload_list(&mut self) {
        self.copia.list = Some(bk::list_backups(&bk::backups_dir()));
        self.copia.remote = bk::remote_backups(&self.db);
    }

    /// «Restaurar» de una copia que solo está en Supabase: se baja, se guarda con las demás y se pregunta.
    fn bk_fetch_remote(&mut self, file: schwarck_core::storage::FileRef, meta: BackupMeta, cx: &mut Context<Self>) {
        if !self.copia.fetching.is_empty() {
            return;
        }
        self.copia.fetching = meta.id.clone();
        cx.notify();
        let (bucket, path) = (file.bucket.clone(), file.path.clone());
        self.spawn_supabase(
            cx,
            move |client, _db| {
                let (bucket, path) = (bucket.clone(), path.clone());
                async move { client.download_object(&bucket, &path).await }
            },
            move |this, res, cx| {
                this.copia.fetching.clear();
                let saved = res.and_then(|bytes| bk::save_downloaded(&bk::backups_dir(), &meta, &bytes).map_err(|e| e.to_string()));
                match saved {
                    Ok(()) => {
                        this.bk_reload_list();
                        this.bk_ask(Ask::Backup(meta), cx);
                    }
                    Err(e) => this.push_toast(e, Tone::Danger, cx),
                }
                cx.notify();
            },
        );
    }

    /// `setCfg(patch)`: los ajustes de las automáticas (`settings.backup`).
    fn bk_cfg(&mut self, k: &'static str, v: Value, cx: &mut Context<Self>) {
        self.neg_put(
            move |s| {
                let mut b = s.get("backup").and_then(Value::as_object).cloned().unwrap_or_default();
                b.insert(k.into(), v);
                s.insert("backup".into(), Value::Object(b));
            },
            cx,
        );
    }

    /// «Hacer copia ahora».
    pub(crate) fn bk_make_now(&mut self, cx: &mut Context<Self>) {
        self.copia.busy = "make";
        match bk::make_backup(&self.db, &bk::backups_dir(), "manual", false) {
            Ok(_) => {
                self.flush_files(false, cx);
                self.push_toast("Copia hecha en este ordenador y en camino a Supabase", Tone::Success, cx);
            }
            Err(e) => self.push_toast(e.to_string(), Tone::Danger, cx),
        }
        self.copia.busy = "";
        self.bk_reload_list();
        cx.notify();
    }

    /// `download()`: `negocio-AAAA-MM-DD.json` en Descargas.
    fn bk_download(&mut self, cx: &mut Context<Self>) {
        let name = format!("negocio-{}.json", schwarck_core::models::today_iso());
        let path = schwarck_core::downloads_dir().join(&name);
        match bk::export_text(&self.db, "export").and_then(|t| std::fs::write(&path, t).map_err(Into::into)) {
            Ok(()) => self.push_toast(format!("«{name}» guardado en Descargas"), Tone::Success, cx),
            Err(e) => self.push_toast(format!("No se pudo guardar la copia: {e}"), Tone::Danger, cx),
        }
    }

    /// «Descargar» de una copia del historial.
    fn bk_download_one(&mut self, b: &BackupMeta, cx: &mut Context<Self>) {
        let name = format!("negocio-{}.json", b.id.get(..10).unwrap_or(&b.id));
        let dest = schwarck_core::downloads_dir().join(&name);
        match std::fs::copy(bk::backup_path(&bk::backups_dir(), &b.id), &dest) {
            Ok(_) => self.push_toast(format!("«{name}» guardado en Descargas"), Tone::Success, cx),
            Err(_) => self.push_toast("Esa copia ya no existe.", Tone::Danger, cx),
        }
    }

    fn bk_delete_one(&mut self, b: &BackupMeta, cx: &mut Context<Self>) {
        bk::forget_remote(&self.db, &bk::backups_dir(), &b.id);
        self.flush_files(false, cx);
        if let Err(e) = bk::delete_backup(&bk::backups_dir(), &b.id) {
            self.push_toast(e.to_string(), Tone::Danger, cx);
        }
        self.bk_reload_list();
        cx.notify();
    }

    /// `setAsk(...)` con su `ConfirmDialog`.
    fn bk_ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        let (heading, c) = match &ask {
            Ask::Backup(b) => (format!("¿Volver a la copia del {}?", bk::long_date(&b.at)), b.counts.clone()),
            Ask::File { name, data } => (format!("¿Restaurar «{name}»?"), counts_of(data)),
        };
        let g = |k: &str| c.get(k).copied().unwrap_or(0);
        let message = format!(
            "Negocio queda como en la copia: {}, {}, {} y {}. Lo que tienes ahora se guarda antes como copia, por si quieres volver.",
            bk::n(g("customers"), "cliente", "clientes"),
            bk::n(g("docs"), "documento", "documentos"),
            bk::n(g("projects"), "proyecto", "proyectos"),
            bk::n(g("tasks"), "tarea", "tareas"),
        );
        self.copia.ask = Some(ask);
        self.request_delete(ConfirmDelete { table: RESTORE, ids: vec![], heading, message, close_editor: false }, cx);
    }

    /// «Restaurar desde archivo».
    fn bk_pick_file(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = weak.update(cx, |this, cx| {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                match bk::read_backup_file(&path) {
                    Ok(data) => this.bk_ask(Ask::File { name, data }, cx),
                    Err(_) => this.push_toast("Ese archivo no es una copia de Negocio.", Tone::Danger, cx),
                }
            });
        })
        .detach();
    }

    /// `restore()`, desde el aviso.
    pub fn bk_confirmed(&mut self, table: &str, cx: &mut Context<Self>) -> bool {
        if table != RESTORE {
            return false;
        }
        let Some(ask) = self.copia.ask.take() else { return true };
        let dir = bk::backups_dir();
        let data = match ask {
            Ask::Backup(b) => bk::read_backup_file(&bk::backup_path(&dir, &b.id)),
            Ask::File { data, .. } => Ok(data),
        };
        self.copia.busy = "restore";
        match data.and_then(|d| bk::restore(&self.db, &dir, &d)) {
            Ok(_) => {
                self.biz = self.db.load_settings().unwrap_or_else(|_| schwarck_core::editor::effective_settings(&Default::default()));
                self.reload("Copia restaurada. Lo que había quedó guardado como copia.", Tone::Success, cx);
            }
            Err(e) => self.push_toast(e.to_string(), Tone::Danger, cx),
        }
        self.copia.busy = "";
        self.bk_reload_list();
        cx.notify();
        true
    }

    /* ── La carpeta ── */

    fn bk_folder_save(&mut self, cx: &mut Context<Self>) {
        let mut cfg = self.copia.folder.clone().unwrap_or_else(|| FolderCfg::load(&self.db));
        self.copia.busy = "folder";
        match bk::write_to_folder(&self.db, &mut cfg) {
            Ok(()) => self.push_toast(format!("Copia guardada en «{}»", cfg.name()), Tone::Success, cx),
            Err(e) => self.push_toast(e.to_string(), Tone::Danger, cx),
        }
        self.copia.busy = "";
        self.copia.folder = Some(cfg);
        cx.notify();
    }

    fn bk_folder_choose(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path): Option<PathBuf> = paths.into_iter().next() else { return };
            let _ = weak.update(cx, |this, cx| {
                let mut cfg = this.copia.folder.clone().unwrap_or_else(|| FolderCfg::load(&this.db));
                cfg.path = path.to_string_lossy().to_string();
                cfg.at.clear();
                if cfg.save(&this.db).is_err() {
                    this.push_toast("No se pudo usar esa carpeta.", Tone::Danger, cx);
                    return;
                }
                this.copia.folder = Some(cfg);
                this.bk_folder_save(cx);
            });
        })
        .detach();
    }

    fn bk_folder_forget(&mut self, cx: &mut Context<Self>) {
        let mut cfg = self.copia.folder.clone().unwrap_or_default();
        cfg.path.clear();
        cfg.at.clear();
        let _ = cfg.save(&self.db);
        self.copia.folder = Some(cfg);
        cx.notify();
    }

    fn bk_folder_auto(&mut self, cx: &mut Context<Self>) {
        let mut cfg = self.copia.folder.clone().unwrap_or_default();
        cfg.auto = !cfg.auto;
        let _ = cfg.save(&self.db);
        self.copia.folder = Some(cfg);
        cx.notify();
    }
}

/// Al abrir la app: la automática del día y la de la carpeta, sin esperar.
pub fn startup(db: &schwarck_core::db::LocalDb) {
    let db = db.clone();
    std::thread::spawn(move || {
        let _ = bk::scheduled_backup(&db, &bk::backups_dir());
        let _ = bk::auto_folder_backup(&db);
    });
}

/* ── La pantalla ─────────────────────────────────────────────────────── */

pub(crate) fn round_icon(ico: IconName, side: f32, radius: f32, bg: gpui::Hsla, fg: gpui::Hsla) -> Div {
    div().size(px(side)).flex_none().flex().items_center().justify_center().rounded(px(radius)).bg(bg).child(icon(ico, side / 2.0, fg))
}

fn card_head(ico: Div, title: &str, desc: &str, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(ico)
        .child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.to_string())).child(div().text_sm().text_color(p.muted).child(desc.to_string())))
}

pub fn render(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let now = now_ms();
    let list = app.copia.list.as_ref();
    let latest = list.and_then(|l| l.first());
    let safe = latest.and_then(|b| schwarck_core::portal::parse_ms(&b.at)).is_some_and(|t| now - t < 3 * 86_400_000);
    let sn = &app.snapshot;
    let counts: std::collections::HashMap<&str, usize> = [
        ("customers", sn.customers.len()),
        ("docs", sn.docs.len()),
        ("catalog", sn.catalog.len()),
        ("projects", sn.projects.len()),
        ("tasks", sn.tasks.len()),
        ("time", sn.time_entries.len()),
        ("expenses", sn.expenses.len()),
        ("pages", sn.pages.len()),
        ("leads", sn.leads.len()),
        ("posts", sn.posts.len()),
    ]
    .into_iter()
    .collect();

    // Cómo está todo
    let title = match (list, safe, latest) {
        (None, _, _) => "Mirando tus copias…",
        (_, true, _) => "Tus datos están a salvo",
        (_, _, Some(_)) => "Hace días que no hay copia",
        _ => "Todavía no hay copias en este ordenador",
    };
    let sub = match latest {
        Some(b) => format!("Última copia {} ({}) · {} guardadas", bk::ago(&b.at, now), bk::kind_label(&b.kind).to_lowercase(), list.map_or(0, Vec::len)),
        None => "Haz la primera ahora: luego se hacen solas cada día.".to_string(),
    };
    let status = round_icon(
        if safe { IconName::ShieldCheck } else { IconName::TriangleExclamation },
        56.0,
        24.0,
        if safe { p.tone_soft_bg(Tone::Success) } else { p.tone_soft_bg(Tone::Warning) },
        if safe { p.tone_fg(Tone::Success) } else { p.tone_fg(Tone::Warning) },
    );
    let actions = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .child(button("bk-make", "Hacer copia ahora", BtnVariant::Primary, BtnSize::Md, Some(IconName::FloppyDisk), None, false, app.copia.busy == "make", p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_make_now(cx))))
        .child(button("bk-down", "Descargar", BtnVariant::Secondary, BtnSize::Md, Some(IconName::ArrowDownToLine), None, false, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_download(cx))))
        .child(button("bk-file", "Restaurar desde archivo", BtnVariant::Tertiary, BtnSize::Md, Some(IconName::ArrowRotateLeft), None, false, app.copia.busy == "restore", p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_pick_file(cx))));
    let mut chips = div().flex().flex_wrap().gap(px(6.0));
    for (col, one, more) in WORDS {
        let c = counts.get(*col).copied().unwrap_or(0);
        chips = chips.child(hero_chip(format!("{c} {}", if c == 1 { one } else { more }), Tone::Default, ChipVariant::Tertiary, None, false, p));
    }
    let top = hero_card(CardVariant::Default, p)
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(20.0))
                .child(
                    div()
                        .flex()
                        .min_w(px(280.0))
                        .flex_1()
                        .items_center()
                        .gap(px(16.0))
                        .child(status)
                        .child(div().flex().min_w(px(0.0)).flex_col().gap(px(2.0)).child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title)).child(div().text_sm().text_color(p.muted).child(sub))),
                )
                .child(actions),
        )
        .child(chips);

    // Los tres sitios donde se guarda, cada uno con cómo está.
    let folder = app.copia.folder.clone().unwrap_or_default();
    let remote_last = app.copia.remote.iter().map(|(_, m)| m.at.as_str()).max().unwrap_or("");
    let place = |ico: IconName, title: &str, line: String, ok: Option<bool>| {
        let (dot, state) = match ok {
            Some(true) => (p.success, "Al día"),
            Some(false) => (p.warning, "Revisar"),
            None => (p.muted, "Sin usar"),
        };
        div()
            .flex_1()
            .min_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(20.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .p(px(14.0))
            .child(round_icon(ico, 40.0, 14.0, p.surface_secondary, p.fg))
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().flex().items_center().gap(px(6.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(title.to_string())).child(div().size(px(7.0)).rounded_full().bg(dot)).child(div().text_xs().text_color(p.muted).child(state)))
                    .child(div().truncate().text_xs().text_color(p.muted).child(line)),
            )
    };
    let fresh = |at: &str| schwarck_core::portal::parse_ms(at).is_some_and(|t| now - t < 3 * 86_400_000);
    let places = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .child(place(
            IconName::Display,
            "Este ordenador",
            match latest {
                Some(b) => format!("{} · {} guardadas", bk::ago(&b.at, now), list.map_or(0, Vec::len)),
                None => "Todavía sin copias".into(),
            },
            latest.map(|b| fresh(&b.at)),
        ))
        .child(place(
            IconName::CloudCheck,
            "Supabase",
            if remote_last.is_empty() { "Se suben solas al hacer una copia".into() } else { format!("{} · {} subidas", bk::ago(remote_last, now), app.copia.remote.len()) },
            (!remote_last.is_empty()).then(|| fresh(remote_last)),
        ))
        .child(place(
            IconName::Folder,
            "Tu Drive",
            if folder.path.is_empty() { "Elige una carpeta abajo".into() } else if folder.at.is_empty() { format!("{} · aún sin copias", folder.name()) } else { format!("{} · {}", folder.name(), bk::ago(&folder.at, now)) },
            (!folder.path.is_empty()).then(|| !folder.at.is_empty() && fresh(&folder.at) && std::path::Path::new(&folder.path).is_dir()),
        ));

    let mut col = div().w_full().flex().flex_col().gap(px(16.0)).child(page_header("Negocio", "Copia de seguridad", "Todo lo de Negocio, guardado en tres sitios: cada día en este ordenador, en Supabase y en tu Drive, y cuando quieras en un archivo.", None, p)).child(top).child(places);
    if !app.copia.error.is_empty() {
        col = col.child(hero_alert(Tone::Warning, "Las copias de este ordenador no responden", Some(format!("{} Puedes descargar la copia o guardarla en tu Drive igualmente.", app.copia.error).into()), None, p));
    }

    // Automáticas
    let auto = bk::auto_on(&app.biz);
    let keep = bk::keep_of(&app.biz);
    let dec = stepper_btn("bk-keep-dec", IconName::Minus, p).on_click(cx.listener(move |this, _ev, _w, cx| {
        if bk::auto_on(&this.biz) {
            this.bk_cfg("keep", Value::from((keep.saturating_sub(1)).max(3) as u64), cx);
        }
    }));
    let inc = stepper_btn("bk-keep-inc", IconName::Plus, p).on_click(cx.listener(move |this, _ev, _w, cx| {
        if bk::auto_on(&this.biz) {
            this.bk_cfg("keep", Value::from((keep + 1).min(60) as u64), cx);
        }
    }));
    let stepper = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .when(!auto, |d| d.opacity(0.5))
        .child(number_stepper("Copias automáticas que se guardan", keep.to_string(), dec.into_any_element(), inc.into_any_element(), p))
        .child(hero_description(format!("Las de los últimos {keep} días con cambios. Las hechas a mano se guardan aparte (hasta 20)."), p));
    let autos = hero_card(CardVariant::Default, p)
        .flex_1()
        .min_w(px(320.0))
        .gap(px(20.0))
        .child(card_head(round_icon(IconName::Clock, 40.0, 16.0, p.surface_secondary, p.fg), "Automáticas, en este ordenador", "Una al día al abrir la app, si cambió algo. Aparte de tus datos.", p))
        .child(
            switch_field("bk-auto", "Hacer una copia cada día", Some("Apágalo solo si guardas tus copias en otro sitio.".into()), auto, SwitchSize::Md, SwitchIcons::default(), if app.last_toggled_switch == Some("bk-auto") { app.switch_seq } else { 0 }, p).on_click(cx.listener(|this, _ev, _w, cx| {
                this.last_toggled_switch = Some("bk-auto");
                this.switch_seq += 1;
                let on = bk::auto_on(&this.biz);
                this.bk_cfg("auto", Value::Bool(!on), cx);
            })),
        )
        .child(stepper);

    let grid = div().w_full().flex().flex_wrap().gap(px(16.0)).child(autos).child(folder_card(app, now, p, cx));
    col = col.child(grid);

    // El historial: todas las copias (de este ordenador y las que solo están en Supabase), con
    // pestañas deslizantes por tipo.
    let local: std::collections::HashSet<&str> = list.map(|l| l.iter().map(|b| b.id.as_str()).collect()).unwrap_or_default();
    let only_remote: Vec<&(schwarck_core::storage::FileRef, BackupMeta)> = app.copia.remote.iter().filter(|(_, m)| !local.contains(m.id.as_str())).collect();
    let all_local: Vec<&BackupMeta> = list.map(|l| l.iter().collect()).unwrap_or_default();
    let n_auto = all_local.iter().filter(|b| b.kind == "auto").count();
    let n_manual = all_local.len() - n_auto;
    let tabs: [(&'static str, String); 4] = [
        ("", format!("Todas {}", all_local.len() + only_remote.len())),
        ("auto", format!("Automáticas {n_auto}")),
        ("manual", format!("A mano y antes de restaurar {n_manual}")),
        ("remote", format!("Solo en Supabase {}", only_remote.len())),
    ];
    let tab_idx = tabs.iter().position(|(k, _)| *k == app.copia.hist).unwrap_or(0);
    let tab_items: Vec<AnyElement> = tabs
        .into_iter()
        .enumerate()
        .map(|(i, (k, label))| {
            tab_item(ElementId::Name(format!("bk-hist-{}", if k.is_empty() { "all" } else { k }).into()), None, label, i == tab_idx, TabsVariant::Track, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.copia.hist = k;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();
    let hist_tabs = sliding_tabs(&app.tabs_reg, "bk-hist", tab_idx, TabsVariant::Track, tab_items, p);

    let kind_icon = |kind: &str| match kind {
        "manual" => (IconName::FloppyDisk, Tone::Accent),
        "restore" => (IconName::ArrowRotateLeft, Tone::Warning),
        _ => (IconName::Clock, Tone::Default),
    };
    let row_head = |b: &BackupMeta, tone: Tone, ico: IconName, extra: Option<AnyElement>| {
        div()
            .flex()
            .min_w(px(0.0))
            .flex_1()
            .items_center()
            .gap(px(12.0))
            .child(round_icon(ico, 36.0, 12.0, if tone == Tone::Default { p.surface_secondary } else { p.tone_soft_bg(tone) }, if tone == Tone::Default { p.muted } else { p.tone_fg(tone) }))
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .child(div().flex().items_center().gap(px(8.0)).font_weight(FontWeight::MEDIUM).text_color(p.fg).child(bk::long_date(&b.at)).child(hero_chip(bk::kind_label(&b.kind), tone, ChipVariant::Soft, None, false, p)).children(extra))
                    .child(div().truncate().text_xs().text_color(p.muted).child(format!(
                        "{} · {} · {} · {} · {}",
                        bk::ago(&b.at, now),
                        bk::size_text(b.bytes),
                        bk::n(b.count("customers"), "cliente", "clientes"),
                        bk::n(b.count("docs"), "documento", "documentos"),
                        bk::n(b.count("tasks"), "tarea", "tareas"),
                    ))),
            )
    };

    let show_local = |b: &BackupMeta| match app.copia.hist {
        "auto" => b.kind == "auto",
        "manual" => b.kind != "auto",
        "remote" => false,
        _ => true,
    };
    let content: AnyElement = match list {
        None => div().flex().flex_col().gap(px(8.0)).children((0..3).map(|i| skeleton_box(ElementId::Name(format!("bk-sk-{i}").into()), 600.0, 56.0, 16.0, p).into_any_element())).into_any_element(),
        Some(_) => {
            let mut ul = div().flex().flex_col();
            let mut n = 0;
            for b in all_local.iter().filter(|b| show_local(b)) {
                let (ico, tone) = kind_icon(&b.kind);
                let (b1, b2, b3) = ((*b).clone(), (*b).clone(), (*b).clone());
                let mut btns = div()
                    .flex()
                    .flex_none()
                    .gap(px(4.0))
                    .child(button(ElementId::Name(format!("bk-dl-{}", b.id).into()), "Descargar", BtnVariant::Ghost, BtnSize::Sm, Some(IconName::ArrowDownToLine), None, false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.bk_download_one(&b1, cx))))
                    .child(button(ElementId::Name(format!("bk-rs-{}", b.id).into()), "Restaurar", BtnVariant::Secondary, BtnSize::Sm, Some(IconName::ArrowRotateLeft), None, false, false, p).on_click(cx.listener(move |this, _ev, _w, cx| this.bk_ask(Ask::Backup(b2.clone()), cx))));
                if b.kind != "auto" {
                    btns = btns.child(icon_button(ElementId::Name(format!("bk-rm-{}", b.id).into()), IconName::TrashBin, BtnVariant::Ghost, BtnSize::Sm, p).tip("Eliminar", p).on_click(cx.listener(move |this, _ev, _w, cx| this.bk_delete_one(&b3, cx))));
                }
                let in_cloud = app.copia.remote.iter().any(|(_, m)| m.id == b.id);
                let extra = in_cloud.then(|| div().flex().items_center().gap(px(4.0)).text_xs().text_color(p.success).child(icon(IconName::CloudCheck, 14.0, p.success)).child("En Supabase").into_any_element());
                ul = ul.child(div().flex().flex_wrap().items_center().gap(px(12.0)).py(px(10.0)).when(n > 0, |d| d.border_t_1().border_color(p.border)).child(row_head(b, tone, ico, extra)).child(btns));
                n += 1;
            }
            if matches!(app.copia.hist, "" | "remote") {
                for (file, b) in &only_remote {
                    let (f1, b1) = (file.clone(), b.clone());
                    let busy = app.copia.fetching == b.id;
                    let extra = Some(div().flex().items_center().gap(px(4.0)).text_xs().text_color(p.muted).child(icon(IconName::CloudCheck, 14.0, p.muted)).child("Solo en Supabase").into_any_element());
                    ul = ul.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(12.0))
                            .py(px(10.0))
                            .when(n > 0, |d| d.border_t_1().border_color(p.border))
                            .child(row_head(b, Tone::Default, IconName::CloudCheck, extra))
                            .child(
                                button(ElementId::Name(format!("bk-rr-{}", b.id).into()), if busy { "Bajando…" } else { "Restaurar" }, BtnVariant::Secondary, BtnSize::Sm, Some(IconName::ArrowRotateLeft), None, busy, busy, p)
                                    .on_click(cx.listener(move |this, _ev, _w, cx| this.bk_fetch_remote(f1.clone(), b1.clone(), cx))),
                            ),
                    );
                    n += 1;
                }
            }
            if n == 0 {
                let text = match app.copia.hist {
                    "remote" => "Todas las copias de Supabase están también en este ordenador.",
                    "auto" => "Aún no hay automáticas. Se hace una al día al abrir la app, si cambió algo.",
                    "manual" => "Aún no hay copias hechas a mano.",
                    _ => "Aún no hay copias. La primera se hace al volver a abrir la app, o ahora con «Hacer copia ahora».",
                };
                ul = ul.child(div().py(px(12.0)).text_sm().text_color(p.muted).child(text));
            }
            ul.into_any_element()
        }
    };
    let history = surface_card(p)
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .p(px(20.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(div().flex().flex_col().gap(px(2.0)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Historial")).child(div().text_sm().text_color(p.muted).child("Cada copia guarda todo lo de Negocio de ese momento. Restaurar una no borra las demás.")))
                .child(hist_tabs),
        )
        .child(content);
    col.child(history).into_any_element()
}

/// `FolderCard`: «En tu Drive».
fn folder_card(app: &SchwarckApp, now: i64, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let card = hero_card(CardVariant::Default, p)
        .flex_1()
        .min_w(px(320.0))
        .gap(px(16.0))
        .child(card_head(round_icon(IconName::CloudCheck, 40.0, 16.0, p.accent_soft, p.accent_soft_fg), "En tu Drive", "En una carpeta de Google Drive, OneDrive o Dropbox de este ordenador.", p));
    let cfg = app.copia.folder.clone().unwrap_or_default();
    if cfg.path.is_empty() {
        let step = |n: &str, text: &str| {
            div()
                .flex()
                .gap(px(8.0))
                .text_sm()
                .text_color(p.muted)
                .child(div().size(px(20.0)).flex_none().flex().items_center().justify_center().rounded_full().bg(p.surface_secondary).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(n.to_string()))
                .child(text.to_string())
        };
        return card
            .child(div().flex().flex_col().gap(px(8.0)).child(step("1", "Elige una carpeta dentro de tu Google Drive (o OneDrive, Dropbox…).")).child(step("2", &format!("Negocio guarda allí una copia cada día que abras la app, y las {} últimas.", bk::KEEP_FILES))))
            .child(div().child(button("bk-folder-pick", "Elegir carpeta", BtnVariant::Primary, BtnSize::Md, Some(IconName::Folder), None, false, false, p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_folder_choose(cx)))));
    }
    let exists = std::path::Path::new(&cfg.path).is_dir();
    let last = if cfg.at.is_empty() { "Todavía sin copias aquí".to_string() } else { format!("Última copia {}", bk::ago(&cfg.at, now)) };
    card.child(
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(12.0))
            .child(icon(IconName::Folder, 20.0, p.muted))
            .child(div().flex().min_w(px(0.0)).flex_1().flex_col().child(div().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(cfg.name())).child(div().text_xs().text_color(p.muted).child(format!("{last} · guarda las últimas {}", bk::KEEP_FILES))))
            .child(hero_button("bk-folder-change", "Cambiar", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_folder_choose(cx)))),
    )
    .when(!exists, |d| d.child(hero_alert(Tone::Warning, "Esa carpeta ya no está", Some("Elige otra con «Cambiar», o vuelve a conectar el disco donde estaba.".into()), None, p)))
    .child(
        switch_field("bk-folder-auto", "Una copia cada día que abras la app", Some("Tu Drive la sube sola a la nube.".into()), cfg.auto, SwitchSize::Md, SwitchIcons::default(), if app.last_toggled_switch == Some("bk-folder-auto") { app.switch_seq } else { 0 }, p).on_click(cx.listener(|this, _ev, _w, cx| {
            this.last_toggled_switch = Some("bk-folder-auto");
            this.switch_seq += 1;
            this.bk_folder_auto(cx);
        })),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(button("bk-folder-save", "Guardar ahora", BtnVariant::Secondary, BtnSize::Md, Some(IconName::ArrowUpFromLine), None, false, app.copia.busy == "folder", p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_folder_save(cx))))
            .child(hero_button("bk-folder-off", "Dejar de usarla", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, _w, cx| this.bk_folder_forget(cx)))),
    )
}
