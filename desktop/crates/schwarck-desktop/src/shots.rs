//! Retratos de la app sin abrir ninguna ventana: cada pantalla, con datos de prueba en una base
//! temporal, dibujada a un PNG por la tarjeta gráfica. Sirve para mirar un cambio sin ocupar la
//! pantalla de nadie.
//!
//! ```text
//! SCHWARCK_SHOTS=C:/ruta/de/salida cargo test -p schwarck-desktop shots -- --ignored --nocapture
//! ```
//! Con `SCHWARCK_SHOTS_ONLY=marketing,inicio` solo salen las que empiezan así, y con
//! `SCHWARCK_SHOTS_W=1900` la ventana mide ese ancho; con `SCHWARCK_SHOTS_H=900`, ese alto (para ver
//! una ventana emergente como en una pantalla de verdad). Con `SCHWARCK_SHOTS_THEME=claro`, en tema claro.

use crate::{AppTheme, SchwarckApp, Section};
use gpui::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use schwarck_core::marketing as mk;
use schwarck_core::models::{Brand, Campaign, CatalogItem, Category, Customer, DocLineItem, DocPaymentRecord, DocRecord, Expense, HomeWidgetSlot, Lead, Page, PayTemplate, Post, Project, Task, TimeEntry, add_days_iso, today_iso};
use std::sync::Arc;
use std::time::Duration;

/// Alto de la ventana en la que se dibuja.
const PAGE: f32 = 7000.0;

fn env_size(key: &str, or: f32) -> f32 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

struct Studio {
    cx: HeadlessAppContext,
    win: WindowHandle<SchwarckApp>,
    out: std::path::PathBuf,
    only: Vec<String>,
}

impl Studio {
    fn open() -> Option<Self> {
        let out = std::path::PathBuf::from(std::env::var("SCHWARCK_SHOTS").ok()?);
        std::fs::create_dir_all(&out).expect("carpeta de salida");
        let dir = std::env::temp_dir().join(format!("schwarck-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("carpeta temporal");
        // SAFETY: esta prueba se lanza sola (`--ignored`), antes de crear la app.
        unsafe { std::env::set_var("SCHWARCK_DB_PATH", dir.join("t.db")) };
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("Segoe UI"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || Ok(Some(Box::new(gpui_wgpu::WgpuHeadlessRenderer::new()?))));
        cx.update(|cx| {
            gpui_component::init(cx);
            schwarck_ui::load_fonts(cx);
        });
        let win = cx.open_window(size(px(env_size("SCHWARCK_SHOTS_W", 1440.0)), px(env_size("SCHWARCK_SHOTS_H", PAGE))), |window, cx| cx.new(|cx| SchwarckApp::new(window, cx))).expect("ventana");
        cx.simulate_window_scale_factor_change(win.into(), 1.0);
        let only = std::env::var("SCHWARCK_SHOTS_ONLY").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        Some(Self { cx, win, out, only })
    }

    fn app(&mut self, f: impl FnOnce(&mut SchwarckApp, &mut gpui::Window, &mut gpui::Context<SchwarckApp>)) {
        let win = self.win;
        self.cx.update(|cx| win.update(cx, f)).expect("app");
        self.settle();
    }

    /// Deja pasar las animaciones y los avisos.
    fn settle(&mut self) {
        for _ in 0..14 {
            self.cx.run_until_parked();
            self.cx.advance_clock(Duration::from_millis(60));
            let _ = self.cx.update_window(self.win.into(), |_, window, cx| {
                window.refresh();
                let _ = window.draw(cx);
            });
        }
    }

    fn wanted(&self, name: &str) -> bool {
        self.only.is_empty() || self.only.iter().any(|o| name.starts_with(o))
    }

    /// La ventana es muy alta, así sale la página entera; `h` es hasta dónde interesa.
    fn shot(&mut self, name: &str, h: f32) {
        if !self.wanted(name) {
            return;
        }
        self.settle();
        let img = self.cx.capture_screenshot(self.win.into()).expect("retrato");
        // Hasta la última línea con algo dibujado.
        let last = img.rows().rposition(|r| r.into_iter().any(|p| p.0[..3].iter().any(|c| *c > 14))).unwrap_or(0) as u32;
        let img = image::imageops::crop_imm(&img, 0, 0, img.width(), (last + 24).min(h as u32).min(img.height())).to_image();
        img.save(self.out.join(format!("{name}.png"))).expect("png");
        println!("retrato {name}");
    }
}

/// Una foto de mentira (un degradado) guardada como las de verdad. Devuelve su `storage://…`.
fn photo_size(app: &SchwarckApp, name: &str, w: u32, h: u32, a: [u8; 3], b: [u8; 3]) -> String {
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        let t = (x as f32 / w as f32 + y as f32 / h as f32) / 2.0;
        image::Rgb([0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8))
    });
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).expect("png");
    let file = schwarck_core::storage::NewFile { kind: "photo".into(), bucket: schwarck_core::storage::BUCKET_FILES.into(), name: name.into(), mime: "image/png".into(), bytes, ..Default::default() };
    schwarck_core::storage::stage_file(&app.db, &schwarck_core::storage::media_dir(), file).expect("foto").uri()
}

fn photo(app: &SchwarckApp, name: &str, a: [u8; 3], b: [u8; 3]) -> String {
    photo_size(app, name, 640, 360, a, b)
}

/// Un estudio con algo de todo: marcas, campañas, clientes, proyectos, páginas, biblioteca…
pub(crate) fn fill(app: &mut SchwarckApp) {
    let today = today_iso();
    let b1 = app.db.save_brand(Brand {
        name: "CeroFiao".into(),
        handle: "@cerofiao".into(),
        industry: "Finanzas personales".into(),
        tone: "Cercana, clara y directa. Tutea en español. Frases cortas con saltos de línea limpios, sin tecnicismos ni rodeos.".into(),
        fonts: "Roboto Flex 900 (titulares) · Permanent Marker (acentos) · Space Mono (etiquetas) · Inter (cuerpo)".into(),
        guidelines: "El rayo es el protagonista. Logo arriba a la izquierda, 210–232 px en 1080; nunca girado, deformado ni con sombras.\nTexto oscuro sobre lima y menta, claro sobre noche.".into(),
        cadence: 3.0,
        followers: 12_345.0,
        ..mk::new_brand(0)
    }).expect("marca");
    let b2 = app.db.save_brand(Brand { name: "Física".into(), handle: "@fisica".into(), cadence: 2.0, followers: 830.0, ..mk::new_brand(1) }).expect("marca");
    let c1 = app
        .db
        .save_campaign(Campaign {
            name: "Lanzamiento de la app".into(),
            brand_id: b1.id.clone(),
            status: "active".into(),
            platform: "meta".into(),
            campaign_type: "launch".into(),
            budget_type: "lifetime".into(),
            delivery: "active".into(),
            report_start: add_days_iso(&today, -30),
            report_end: today.clone(),
            attribution: "7 días después del clic o 1 día después de la visualización".into(),
            currency: "EUR".into(),
            start: add_days_iso(&today, -9),
            end: add_days_iso(&today, 18),
            goal: "200 descargas antes de fin de año y que la gente deje de apuntar lo fiado en un cuaderno.".into(),
            objective: "app".into(),
            url: "https://cerofiao.com/descargar".into(),
            spent: 0.0,
            budget: 400.0,
            leads_target: 40.0,
            meta: schwarck_core::models::CampaignMetrics {
                impressions: 14_920.0,
                reach: 8_410.0,
                results: 34.0,
                result_indicator: "actions:offsite_conversion.fb_pixel_lead".into(),
                cost_per_result: 5.43,
                link_clicks: 285.0,
                clicks: 412.0,
                cpc: 0.65,
                cost_per_lpv: 0.98,
                landing_page_views: 188.0,
                purchases: 6.0,
            },
            monthly: vec![
                schwarck_core::models::CampaignMonthRow { month: "2026-11".into(), spent: 98.20, results: 19.0, cost_per_result: 5.17, ..Default::default() },
                schwarck_core::models::CampaignMonthRow { month: "2026-12".into(), spent: 86.30, results: 15.0, cost_per_result: 5.75, ..Default::default() },
            ],
            ..Default::default()
        })
        .expect("campaña");
    app.db.save_campaign(Campaign { name: "Navidad".into(), brand_id: b2.id.clone(), platform: "meta".into(), campaign_type: "paid".into(), status: "paused".into(), start: add_days_iso(&today, 6), end: add_days_iso(&today, 16), budget: 150.0, ..Default::default() }).expect("campaña");
    let post_photos = [
        photo_size(app, "post1.png", 480, 600, [14, 108, 92], [180, 245, 70]),
        photo_size(app, "post2.png", 480, 600, [186, 255, 76], [235, 255, 198]),
        photo_size(app, "post3.png", 480, 600, [215, 250, 232], [115, 215, 175]),
    ];
    let plan = [(-8, "publicado", "reel", "tof"), (-6, "publicado", "carrusel", "mof"), (-3, "publicado", "imagen", "bof"), (0, "programado", "reel", "tof"), (0, "aprobado", "historia", "com"), (1, "diseno", "carrusel", "mof"), (2, "guion", "reel", "tof"), (4, "idea", "video", "tof"), (7, "idea", "reel", "bof"), (9, "guion", "imagen", "com"), (12, "idea", "carrusel", "tof")];
    let titles = ["Tres gastos hormiga", "Cómo leer la tasa del día", "Antes y después de ordenar tus cuentas", "Lo que nadie te cuenta del ahorro", "Pregunta de la semana", "Guía para empezar en enero", "Un mes sin fiar", "Detrás de la app", "Oferta de fin de año", "Equipo", "Los cinco errores"];
    for (i, (offset, status, format, role)) in plan.into_iter().enumerate() {
        let brand = if i % 3 == 2 { &b2 } else { &b1 };
        let mut x = Post { title: titles[i].into(), brand_id: brand.id.clone(), date: add_days_iso(&today, offset), time: format!("{:02}:00", 9 + i), status: status.into(), format: format.into(), role: role.into(), category: "Educativo".into(), color: mk::brand_color(Some(brand)), asset_url: post_photos[i % post_photos.len()].clone(), ..Default::default() };
        if i == 0 {
            x.extra.insert("clientVerdict".into(), serde_json::json!("changes"));
            x.extra.insert("clientNote".into(), serde_json::json!("Subir un poco el tamaño del precio en la portada."));
        }
        if i % 3 != 2 && i != 7 && i != 10 {
            x.campaign_id = c1.id.clone();
        }
        if status == "publicado" {
            for (k, v) in [("reach", 1500 * (i + 1)), ("likes", 90 * (i + 1)), ("comments", 12), ("saves", 31)] {
                x.metrics.insert(k.into(), serde_json::json!(v));
            }
        }
        app.db.save_post(x).expect("pieza");
    }
    app.refresh_data();
    // La campaña en marcha, con su plan, dos anuncios de sus piezas y uno suelto.
    let mut c = app.snapshot.campaigns.iter().find(|c| c.id == c1.id).cloned().expect("campaña");
    c.plan.per_week = 3.0;
    c.plan.channels = vec!["instagram".into(), "tiktok".into()];
    c.plan.message = "Deja de fiar a ciegas".into();
    c.plan.formats = [("reel".to_string(), 5), ("carrusel".to_string(), 3), ("imagen".to_string(), 2)].into();
    c.plan.roles = [("tof".to_string(), 5), ("bof".to_string(), 3)].into();
    let mine: Vec<Post> = app.snapshot.posts.iter().filter(|x| x.campaign_id == c.id).cloned().collect();
    for (i, (status, budget, spent, reach, clicks, leads)) in [("active", 80.0, 108.5, 5200.0, 248.0, 21.0), ("paused", 40.0, 76.0, 3210.0, 164.0, 13.0), ("draft", 60.0, 0.0, 0.0, 0.0, 0.0)].into_iter().enumerate() {
        let mut ad = schwarck_core::campaigns::new_ad(&c, if i < 2 { mine.get(i) } else { None });
        if i == 2 {
            (ad.name, ad.channel, ad.url) = ("Vídeo corto para TikTok".into(), "tiktok".into(), "https://cerofiao.com/tiktok".into());
        }
        (ad.status, ad.budget, ad.spent, ad.reach, ad.clicks, ad.leads) = (status.into(), budget, spent, reach, clicks, leads);
        ad.impressions = reach * 1.65;
        ad.link_clicks = (clicks * 0.7).round();
        ad.results = leads;
        if leads > 0.0 {
            ad.cost_per_result = (spent / leads * 100.0).round() / 100.0;
        }
        if ad.link_clicks > 0.0 {
            ad.cpc = (spent / ad.link_clicks * 100.0).round() / 100.0;
        }
        ad.landing_page_views = (ad.link_clicks * 0.65).round();
        if ad.landing_page_views > 0.0 {
            ad.cost_per_lpv = (spent / ad.landing_page_views * 100.0).round() / 100.0;
        }
        schwarck_core::campaigns::put_ad(&mut c, ad);
    }
    app.db.save_campaign(c).expect("campaña");
    let day = |n: i64| add_days_iso(&today, n);
    let people = ["Patricio Fernández", "Estudio Norte", "Cristina Salas", "Panadería La Espiga"].map(|n| app.db.save_customer(Customer { name: n.into(), company: n.into(), currency: "USD".into(), ..Default::default() }).expect("cliente").id);
    for (i, (name, stage, source, value)) in [("Ana Ruiz", "new", "instagram", 400.0), ("Gimnasio Vital", "contacted", "referral", 900.0), ("Clínica Sur", "qualified", "web", 1500.0), ("Tienda Olmo", "proposal", "instagram", 700.0), ("Café Central", "new", "other", 250.0), ("Academia Faro", "won", "instagram", 1200.0), ("Taller Río", "lost", "web", 300.0)].into_iter().enumerate() {
        app.db.save_lead(Lead { name: name.into(), stage: stage.into(), source: source.into(), value, currency: "USD".into(), campaign_id: if source == "instagram" { c1.id.clone() } else { String::new() }, created_on: day(-(i as i64) * 3), next_at: (i % 2 == 0).then(|| day(i as i64 - 2)), next_note: "Llamar".into(), ..Default::default() }).expect("lead");
    }
    for (i, (name, status)) in [("Web de Total Safety", "active"), ("Identidad de Estudio Norte", "active"), ("App de reservas", "pending"), ("Campaña de invierno", "active"), ("Rediseño del catálogo", "pending")].into_iter().enumerate() {
        let code = ["WEB", "IEN", "APP", "INV", "CAT"][i].to_string();
        let pr = app.db.save_project(Project { name: name.into(), code, status: status.into(), customer_id: people[i % 4].clone(), currency: "USD".into(), rate: 25.0, budget: 900.0, due_date: day(10 + i as i64 * 4), ..Default::default() }).expect("proyecto");
        for (j, (title, status, priority)) in [("Preparar los textos", "doing", "high"), ("Revisar el diseño con el cliente", "todo", "medium"), ("Publicar la primera versión", "done", "low")].into_iter().enumerate() {
            let t = app.db.save_task(Task { title: title.into(), project_id: pr.id.clone(), status: status.into(), priority: priority.into(), due_date: day(j as i64 + i as i64 - 1), ..Default::default() }).expect("tarea");
            app.db.save_time_entry(TimeEntry { project_id: pr.id.clone(), task_id: t.id, date: day(-(i as i64)), minutes: 35.0 + 20.0 * j as f64, billable: j != 1, note: title.into(), ..Default::default() }).expect("horas");
        }
    }
    let cats = ["Herramientas", "Dominio y hosting", "Publicidad", "Transporte"].map(|n| app.db.save_category(Category { name: n.into(), ..Default::default() }).expect("categoría").id);
    for i in 0..14i64 {
        let rec = if i == 0 || i == 1 { "monthly" } else { "" };
        app.db.save_expense(Expense { title: ["Figma", "Hosting", "Anuncios", "Taxi"][i as usize % 4].into(), category_id: cats[i as usize % 4].clone(), amount: 18.0 + 11.0 * i as f64, currency: "USD".into(), date: day(-i * 21), recurrence: rec.into(), ..Default::default() }).expect("gasto");
    }
    let shot = |name: &str, a: [u8; 3], b: [u8; 3]| photo(app, name, a, b);
    let photos = [shot("web.png", [14, 116, 144], [99, 102, 241]), shot("logo.png", [190, 24, 93], [251, 146, 60]), shot("fotos.png", [21, 128, 61], [250, 204, 21])];
    for (name, description, price, currency, category, unit, image, taxed, archived) in [
        ("Página web", "Diseño y desarrollo de una página con formulario de contacto.", 600.0, "USD", "Desarrollo", "", photos[0].as_str(), true, false),
        ("Logo", "Tres propuestas y dos rondas de cambios.", 180.0, "EUR", "Diseño", "", photos[1].as_str(), false, false),
        ("Soporte", "Arreglos, dudas y cambios pequeños.", 25.0, "USD", "Desarrollo", "hora", "", true, false),
        ("Sesión de fotos", "Media jornada en tu local, con 30 fotos editadas.", 140.0, "USD", "Contenido", "sesion", photos[2].as_str(), false, false),
        ("Tarjetas de visita", "", 40.0, "USD", "Diseño", "", "", false, true),
    ] {
        let it = CatalogItem { name: name.into(), description: description.into(), price, currency: currency.into(), category: category.into(), unit: unit.into(), image: image.into(), taxed, archived, ..Default::default() };
        app.db.save_catalog_item(it).expect("servicio");
    }
    for (i, (name, method, link)) in [("Zelle del estudio", "zelle", ""), ("Pago Móvil", "pagomovil", ""), ("Binance Pay", "binance", "https://pay.binance.com/x")].into_iter().enumerate() {
        let fields = vec![serde_json::json!({ "label": "Titular", "value": "Schwarck Developer" }), serde_json::json!({ "label": "Correo", "value": "pagos@schwarck.dev" })];
        app.db.save_pay_template(PayTemplate { name: name.into(), method: method.into(), link: link.into(), fields, is_default: i == 0, ..Default::default() }).expect("forma de cobro");
    }
    for (i, title) in ["Acta de la reunión de enero", "Guía de marca", "Brief de la app"].into_iter().enumerate() {
        app.db.save_page(Page { title: title.into(), favorite: i == 0, pinned_home: i < 2, summary: "Lo hablado y lo que queda por hacer.".into(), ..Default::default() }).expect("página");
    }
    let mut biz = app.biz.clone();
    for (id, title, body, cat) in [("s1", "Garantía", "Corregimos sin coste cualquier fallo durante los 30 días siguientes a la entrega.", "Garantía"), ("s2", "Forma de pago", "El 50 % al empezar y el resto contra entrega.", "Pagos")] {
        schwarck_core::negocio::lib_save_section(&mut biz, id, title, body, cat);
    }
    app.db.save_settings(biz).expect("biblioteca");
    for i in 0..12i64 {
        let total = 220.0 + 90.0 * i as f64;
        let paid = i % 3 != 0;
        app.db
            .save_doc(DocRecord {
                doc_type: if i % 5 == 4 { "quote" } else { "invoice" }.into(),
                status: if i % 5 == 4 { "sent" } else if paid { "paid" } else { "sent" }.into(),
                number: format!("FAC-2026-{:04}", i + 1),
                customer_id: people[i as usize % 4].clone(),
                currency: "USD".into(),
                issue_date: day(-i * 24),
                due_date: Some(day(-i * 24 + 12)),
                items: {
                    let mut lines = vec![DocLineItem { name: "Página web".into(), description: "Diseño y desarrollo, con formulario de contacto.".into(), qty: 1.0, price: total, ..Default::default() }];
                    lines[0].extra.insert("image".into(), serde_json::json!(photos[0]));
                    if i % 2 == 1 {
                        let mut s = DocLineItem { name: "Soporte".into(), qty: 3.0, price: 25.0, ..Default::default() };
                        s.extra.insert("unit".into(), serde_json::json!("hora"));
                        lines.push(s);
                    }
                    lines
                },
                payments: if paid && i % 5 != 4 { vec![DocPaymentRecord { amount: total, date: day(-i * 24 + 5), method: "Transferencia".into(), ..Default::default() }] } else { Vec::new() },
                ..Default::default()
            })
            .expect("documento");
    }
    app.refresh_data();
}

/// Un tablero con todos sus widgets en un mismo tamaño, para verlos de una vez.
fn all_in(s: &mut Studio, b: &'static crate::board::BoardDef, size: &str, h: f32) {
    let name = format!("{}-{size}", b.key);
    if !s.wanted(&name) {
        return;
    }
    s.app(|a, _, cx| {
        for slot in a.wb_layout(b) {
            a.wb_remove(b, &slot.id, cx);
        }
        for w in b.catalog {
            a.wb_add(b, w.id, cx);
            a.wb_resize(b, w.id, size.trim_end_matches(char::is_numeric), cx);
            a.wb_set_rows(b, w.id, HomeWidgetSlot::new("", size).rows(), cx);
        }
    });
    s.shot(&name, h);
}

/// El Portal con dos clientes, sin red.
/// Lo de un portal de mentira (solo para las capturas): todo lo que lleva cada pestaña.
fn shots_portal_work() -> crate::portal_cliente::ClienteUi {
    use schwarck_core::portal_data::*;
    use serde_json::json;
    let today = schwarck_core::models::today_iso();
    let month: String = today.chars().take(7).collect();
    let day = |d: u32| format!("{month}-{d:02}");
    let content = [
        json!({"id": "k1", "title": "Reel: así tostamos el café", "date": day(3), "time": "18:30:00", "channels": ["instagram", "tiktok"], "format": "reel", "status": "review"}),
        json!({"id": "k2", "title": "Carrusel: 5 métodos de preparación", "date": day(5), "time": "12:00:00", "channels": ["instagram"], "format": "carrusel", "status": "approved", "client_verdict": "approved"}),
        json!({"id": "k3", "title": "Promo 2x1 los lunes", "date": day(8), "time": "09:00:00", "channels": ["facebook"], "format": "post", "status": "review", "client_verdict": "changes", "client_verdict_name": "Laura", "client_note": "El precio más grande, por favor"}),
        json!({"id": "k4", "title": "Historia: encuesta de sabores", "date": day(12), "time": "20:00:00", "channels": ["instagram"], "format": "historia", "status": "scheduled"}),
        json!({"id": "k5", "title": "Vídeo: cata guiada", "date": day(19), "time": "19:00:00", "channels": ["tiktok"], "format": "video", "status": "idea", "origin": "claude"}),
        json!({"id": "k6", "title": "Post: nuestro equipo", "date": day(2), "time": "11:00:00", "channels": ["instagram"], "format": "post", "status": "published"}),
    ];
    let tasks = [
        json!({"id": "t1", "title": "Mándanos el logo en vectorial", "due_date": day(20), "expects": "file", "priority": "high", "status": "pending"}),
        json!({"id": "t2", "title": "Fotos del local por la mañana", "due_date": day(22), "expects": "file", "priority": "normal", "status": "submitted", "client_note": "Van 12 fotos"}),
        json!({"id": "t3", "title": "Aprobar la paleta de color", "expects": "none", "priority": "normal", "status": "done"}),
    ];
    let subs = [
        json!({"id": "s1", "task_id": "t2", "kind": "file", "file_name": "fotos-local.zip", "size": 18_400_000, "author": "Laura", "storage_path": "c1/entregas/u/a.zip", "created_at": format!("{today}T10:00:00Z")}),
        json!({"id": "s2", "kind": "link", "url": "https://drive.google.com/x", "body": "Ideas para enero", "author": "Carlos", "created_at": format!("{today}T09:00:00Z")}),
    ];
    let posts = [
        json!({"id": "p1", "kind": "announcement", "title": "Arrancamos la campaña del mes", "pinned": true, "origin": "studio", "occurred_at": format!("{today}T08:00:00Z")}),
        json!({"id": "p2", "kind": "delivery", "title": "Entregado: kit de plantillas", "origin": "studio", "occurred_at": format!("{}T08:00:00Z", day(1))}),
        json!({"id": "p3", "kind": "announcement", "title": "El sábado cerramos a las 15:00", "origin": "client", "author": "Carlos Ruiz", "occurred_at": format!("{}T08:00:00Z", day(1))}),
    ];
    let work = [
        json!({"id": "w1", "title": "Ajustar la paleta de color", "status": "done", "day": today, "minutes": 45, "category": "Diseño"}),
        json!({"id": "w2", "title": "Editar el reel de tostado", "status": "doing", "day": today}),
        json!({"id": "w3", "title": "Plantilla de historias destacadas", "status": "done", "day": today, "minutes": 90}),
        json!({"id": "w4", "title": "Programar las publicaciones de la semana", "status": "done", "day": day(1), "minutes": 30}),
    ];
    let reports = [json!({"day": today, "author": "Carla", "sent_at": "18:15:00", "blockers": "Falta el logo en vectorial"})];
    let resources = [
        json!({"id": "r1", "title": "Guía de marca", "kind": "doc", "category": "Marca", "file_name": "guia-marca.pdf", "size": 2_400_000, "storage_path": "c1/recursos/a-guia.pdf"}),
        json!({"id": "r2", "title": "Plantillas en Canva", "kind": "link", "category": "Diseño", "url": "https://www.canva.com/design/x"}),
        json!({"id": "r3", "title": "Fotos del producto", "kind": "image", "category": "Diseño", "url": "https://drive.google.com/y", "origin": "client"}),
    ];
    let meetings = [
        json!({"id": "m1", "topic": "Revisión del calendario de enero", "mode": "video", "status": "requested", "duration": 45, "author": "Laura", "options": [format!("{}T15:00:00-04:00", day(15)), format!("{}T10:00:00-04:00", day(16))]}),
        json!({"id": "m2", "topic": "Sesión de fotos", "mode": "in_person", "status": "confirmed", "duration": 120, "starts_at": format!("{}T09:00:00-04:00", day(27)), "place": "El local"}),
        json!({"id": "m3", "topic": "Arranque del proyecto", "mode": "video", "status": "done", "duration": 30, "starts_at": format!("{}T09:00:00-04:00", day(1))}),
    ];
    let metrics = [
        json!({"id": "x1", "month": format!("{month}-01"), "channel": "total", "reach": 41200, "followers": 4800, "new_followers": 320, "leads": 38, "clicks": 610, "sales": 2900, "spend": 300, "engagement": 3900, "posts": 18}),
        json!({"id": "x2", "month": format!("{month}-01"), "channel": "instagram", "reach": 30100, "followers": 4100, "leads": 25, "engagement": 3100}),
        json!({"id": "x3", "month": format!("{month}-01"), "channel": "tiktok", "reach": 11100, "followers": 700, "leads": 13}),
    ];
    let leads = [
        json!({"id": "l1", "name": "Ana Pérez", "source": "instagram", "stage": "nuevo", "date": today, "contact": "+58 412 000 0000"}),
        json!({"id": "l2", "name": "Bodega La Esquina", "source": "whatsapp", "stage": "propuesta", "value": 450, "date": day(1)}),
        json!({"id": "l3", "name": "Mario Gil", "source": "web", "stage": "ganado", "value": 120, "date": day(1)}),
        json!({"id": "l4", "name": "Rosa Díaz", "source": "referido", "stage": "perdido", "date": day(1)}),
    ];
    let data = PortalData {
        client_id: "c1".into(),
        content: content.iter().map(ContentItem::from_row).collect(),
        tasks: tasks.iter().map(TaskItem::from_row).collect(),
        submissions: subs.iter().map(SubmissionItem::from_row).collect(),
        posts: posts.iter().map(PostItem::from_row).collect(),
        work: work.iter().map(WorkLine::from_row).collect(),
        reports: reports.iter().map(ReportDay::from_row).collect(),
        resources: resources.iter().map(ResourceItem::from_row).collect(),
        meetings: meetings.iter().map(MeetingItem::from_row).collect(),
        metrics: metrics.iter().map(MetricRow::from_row).collect(),
        leads: leads.iter().map(LeadItem::from_row).collect(),
    };
    let today_map = std::collections::BTreeMap::from([
        ("c1".to_string(), TodayPortal { client_id: "c1".into(), done: 2, doing: 1, minutes: 135.0, needs_studio: 1, to_review: 1, unseen: 1, meetings_requested: 1, ..Default::default() }),
        ("c2".to_string(), TodayPortal { client_id: "c2".into(), done: 1, minutes: 30.0, posts_today: 1, ..Default::default() }),
    ]);
    crate::portal_cliente::ClienteUi {
        active: "c1".into(),
        data: Some(data),
        month,
        templates: Some(vec![TemplateItem { id: "tp1".into(), kind: "content".into(), name: "Reel de proceso".into(), data: json!({"title": "Reel: proceso", "format": "reel"}) }]),
        today: Some(today_map),
        ..Default::default()
    }
}

fn portal(s: &mut Studio) {
    use schwarck_core::portal::{Ask, AskKind, ChatMsg, PortalClient, Rating, Week};
    if !s.wanted("portal") && !s.only.iter().any(|o| o.starts_with("portal")) {
        return;
    }
    s.app(|a, _, cx| {
        a.go_section(Section::Portal, cx);
        let client = |id: &str, name: &str| PortalClient::from_row(&serde_json::json!({ "id": id, "name": name, "industry": "Cafetería", "accent": "#b45309", "archived": false }));
        let clients = vec![client("c1", "Café Aroma"), client("c2", "Estudio Norte")];
        let members = vec![serde_json::json!({ "user_id": "u1", "client_id": "c1", "role": "owner" }), serde_json::json!({ "user_id": "u2", "client_id": "c2", "role": "editor" })];
        let ask = |r: &str, kind: AskKind, title: &str| Ask { r#ref: r.into(), client_id: "c1".into(), client: "Café Aroma".into(), customer_id: String::new(), at: schwarck_core::models::now_iso(), kind, what: "Cambios".into(), title: title.into(), detail: "Un poco más grande, por favor.".into(), task_id: None };
        let msg = |id: &str, target: &str, studio: bool, at: &str, body: &str| ChatMsg { id: id.into(), client_id: "c1".into(), target: target.into(), target_id: if target == "portal" { "c1" } else { "k1" }.into(), author: if studio { "Estudio" } else { "Laura" }.into(), from_studio: studio, body: body.into(), created_at: at.into(), photos: 0, files: Vec::new() };
        a.portal.conn = crate::portal_view::Conn::Ready("estudio@schwarck.dev".into());
        a.portal.summary = Some(schwarck_core::portal_io::Summary {
            clients: clients.clone(),
            members: members.clone(),
            people: 2,
            unseen: 2,
            sent: 3,
            meetings: Some(1),
            ratings: vec![Rating { client_id: "c1".into(), month: "2026-12".into(), avg: 4.5, count: 2 }, Rating { client_id: "c2".into(), month: "2026-11".into(), avg: 3.5, count: 1 }],
            weeks: (0..8).map(|i| Week { label: format!("S{i}"), subs: i, tasks: 8 - i }).collect(),
        });
        a.portal.asks = Some(vec![ask("r1", AskKind::Changes, "Cambiar el logo"), ask("r2", AskKind::Meeting, "Reunión el jueves"), ask("r3", AskKind::Idea, "Un sorteo en enero")]);
        a.portal.portals = Some((clients.clone(), members.clone()));
    let users = vec![
        schwarck_core::portal::PortalUser { id: "u1".into(), email: "laura@cafearoma.com".into(), name: "Laura Gómez".into(), studio: false, created_at: "2026-12-10T10:00:00Z".into(), last_sign_in_at: "2026-12-15T14:20:00Z".into() },
        schwarck_core::portal::PortalUser { id: "u2".into(), email: "estudio@schwarck.dev".into(), name: "SchwarckDev".into(), studio: true, created_at: "2026-11-01T09:00:00Z".into(), last_sign_in_at: "2026-12-16T11:00:00Z".into() },
    ];
    a.portal.access = Some((clients, members, users));
    a.portal.open_user = Some("u1".into());
        a.portal.chat = Some(schwarck_core::portal_io::ChatData {
            msgs: vec![msg("m3", "content", false, "2026-12-11T10:00:00Z", "¿Podemos poner el precio más grande?"), msg("m2", "portal", true, "2026-12-10T10:00:00Z", "Listo, ya está subido."), msg("m1", "portal", false, "2026-12-10T09:00:00Z", "Hola, ¿cómo va?")],
            reads: Default::default(),
            titles: [("k1".to_string(), "Reel del lanzamiento".to_string())].into_iter().collect(),
            portal_names: [("c1".to_string(), "Café Aroma".to_string())].into_iter().collect(),
        });
        a.portal_ident_pick("c1", cx);
        a.portal.work = shots_portal_work();
    });
    for (tab, _) in crate::portal_view::TABS {
        // Sin red, la app dice que no hay sesión: se le pone la de mentira justo antes de dibujar.
        s.app(|a, _, _| {
            a.portal.conn = crate::portal_view::Conn::Ready("estudio@schwarck.dev".into());
            a.portal.tab = tab;
            a.portal.loading = false;
        });
        s.shot(&format!("portal-{tab}"), 2600.0);
    }
    // Las vistas de dentro de cada pestaña de un portal.
    for (tab, view, name) in [("marketing", "cifras", "portal-marketing-cifras"), ("marketing", "leads", "portal-marketing-leads"), ("cronologia", "reporte", "portal-cronologia-reporte"), ("reuniones", "proximas", "portal-reuniones-proximas"), ("peticiones", "entregas", "portal-peticiones-entregas")] {
        s.app(|a, _, _| {
            a.portal.conn = crate::portal_view::Conn::Ready("estudio@schwarck.dev".into());
            a.portal.tab = tab;
            match tab {
                "marketing" => a.portal.work.cal_filter = view,
                "cronologia" => a.portal.work.crono_view = view,
                "reuniones" => a.portal.work.meet_filter = view,
                _ => a.portal.work.task_filter = view,
            }
        });
        s.shot(name, 2600.0);
    }
    s.app(|a, _, _| a.portal.tab = "resumen");
    for (size, h) in [("xs", 2600.0), ("s", 2600.0), ("m", 2600.0), ("xl", 3600.0)] {
        all_in(s, &crate::portal_view::PORTAL_BOARD, size, h);
    }
}

#[test]
#[ignore = "dibuja con la tarjeta gráfica; se pide a mano con SCHWARCK_SHOTS"]
fn shots() {
    let Some(mut s) = Studio::open() else {
        println!("Falta SCHWARCK_SHOTS: la carpeta donde dejar los retratos.");
        return;
    };
    s.app(|a, w, cx| {
        fill(a);
        let light = std::env::var("SCHWARCK_SHOTS_THEME").is_ok_and(|t| t == "claro");
        a.set_theme(if light { AppTheme::Light } else { AppTheme::Dark }, w, cx);
        a.go_section(Section::Resumen, cx);
    });
    s.shot("inicio", 1500.0);
    for (size, h) in [("xs", 2600.0), ("s", 3000.0), ("m", 4000.0), ("l2", 7600.0), ("xl", 6800.0)] {
        all_in(&mut s, &crate::views::HOME_BOARD, size, h);
    }
    // Todas las secciones.
    for (name, sec) in [
        ("leads", Section::Leads), ("clientes", Section::Clientes), ("propuestas", Section::Propuestas), ("cotizaciones", Section::Cotizaciones), ("facturas", Section::Facturas), ("catalogo", Section::Catalogo), ("catalogo-lista", Section::Catalogo),
        ("proyectos", Section::Proyectos), ("tareas", Section::Tareas), ("horas", Section::Horas), ("paginas", Section::Paginas), ("cobros", Section::Cobros), ("gastos", Section::Gastos),
        ("espacios", Section::Espacios), ("formas", Section::FormasCobro), ("biblioteca", Section::Biblioteca), ("archivos", Section::Archivos), ("copia", Section::Copia),
    ] {
        if s.wanted(&format!("sec-{name}")) {
            s.app(|a, _, cx| {
                a.set_catalog_list(name.ends_with("-lista"), cx);
                a.go_section(sec, cx);
            });
            s.shot(&format!("sec-{name}"), 3000.0);
        }
    }
    for (tab, name) in [(0, "embudo"), (1, "lista"), (2, "analisis")] {
        if s.wanted(&format!("leads-{name}")) {
            s.app(|a, _, cx| {
                a.go_section(Section::Leads, cx);
                a.leads_view = tab;
            });
            s.shot(&format!("leads-{name}"), 3000.0);
        }
    }
    for (tab, _) in crate::negocio_view::TABS {
        if s.wanted(&format!("negocio-{tab}")) {
            s.app(|a, _, cx| {
                a.go_section(Section::MiNegocio, cx);
                a.neg_go_tab(tab, cx);
            });
            s.shot(&format!("negocio-{tab}"), 3000.0);
        }
    }
    // Conexiones con su informe y una llave de la API recién creada (todo de mentira).
    if s.wanted("negocio-conexiones-con-datos") {
        s.app(|a, _, cx| {
            use schwarck_core::{api_keys::ApiKey, health};
            let ok = health::Probe { ok: true, status: 200, ms: 140, detail: String::new() };
            let key = |id: &str, name: &str, preset: &str, used: Option<&str>| ApiKey { id: id.into(), name: name.into(), prefix: "nk_demo1".into(), scopes: schwarck_core::api_keys::preset_scopes(preset).into_iter().map(String::from).collect(), created_at: "2026-12-10T10:00:00Z".into(), last_used_at: used.map(String::from) };
            a.neg.health = Some(health::Report {
                server: Some(ok.clone()),
                database: Some(ok.clone()),
                web: Some(ok.clone()),
                functions: health::FUNCTIONS.map(|(n, _)| (n, ok.clone())).into(),
                negocio_mcp: Some(serde_json::json!({ "active": true, "created_at": "2026-12-11T10:00:00Z", "last_used_at": null })),
                api_keys: Some(vec![key("k1", "Panel de resultados", "read", Some("2026-12-12T09:00:00Z")), key("k2", "Programador de redes", "publish", None)]),
                email: Some("estudio@schwarck.dev".into()),
                checked_at: chrono::Utc::now().timestamp_millis(),
                ..Default::default()
            });
            a.neg.api_token = Some(("Programador de redes".into(), format!("nk_{}", "demo".repeat(11).get(..43).unwrap_or_default())));
            // Dos cambios que el servidor no aceptó.
            for item in a.db.list_outbox("crm").expect("cola").iter().take(2) {
                a.db.fail_outbox(item, "Auth / API error (400): invalid input syntax for type numeric").expect("rechazo");
            }
            a.sync_done(schwarck_core::sync::SyncOutcome::Done(Default::default()), &(0, String::new()), false, cx);
            a.go_section(Section::MiNegocio, cx);
            a.session_email = Some("estudio@schwarck.dev".into());
            a.neg_go_tab("conexiones", cx);
        });
        s.shot("negocio-conexiones-con-datos", 3000.0);
        s.app(|a, _, _| (a.neg.health, a.neg.api_token, a.session_email) = (None, None, None));
    }
    // Ventanas y menús abiertos.
    // «Nueva conexión», con los conjuntos y con los permisos uno a uno.
    for (name, preset) in [("ventana-conexion", "marketing"), ("ventana-conexion-a-medida", "custom")] {
        if s.wanted(name) {
            s.app(|a, w, cx| {
                a.go_section(Section::MiNegocio, cx);
                a.prefill_form(crate::ModalKind::NewApiKey, std::collections::BTreeMap::from([("preset", preset.to_string())]), w, cx);
            });
            // La entrada de la ventana va con el reloj de verdad.
            std::thread::sleep(Duration::from_millis(700));
            s.shot(name, 3000.0);
            s.app(|a, _, cx| a.close_modal(cx));
        }
    }
    if s.wanted("timer-popover") {
        s.app(|a, _, cx| {
            a.go_section(Section::Resumen, cx);
            a.toggle_popover(crate::IslandPopover::Timer, cx);
        });
        s.shot("timer-popover", 960.0);
        s.app(|a, _, cx| {
            a.active_popover = None;
            cx.notify();
        });
    }
    if s.wanted("timer-popover-light") || s.wanted("timer-popover-dark") {
        s.app(|a, w, cx| {
            a.db.save_task(Task { title: String::new(), status: "todo".into(), ..Default::default() }).expect("blank task");
            a.refresh_data();
            let pr = a.snapshot.projects[0].id.clone();
            let tk = a.snapshot.tasks[0].id.clone();
            a.timer_start(&pr, &tk, "", cx);
            a.set_theme(AppTheme::Light, w, cx);
            a.go_section(Section::Resumen, cx);
        });
        s.app(|a, _, cx| {
            a.toggle_popover(crate::IslandPopover::Timer, cx);
        });
        s.shot("timer-popover-light", 920.0);
        s.app(|a, w, cx| {
            a.set_theme(AppTheme::Dark, w, cx);
        });
        s.shot("timer-popover-dark", 920.0);
        s.app(|a, _, cx| {
            a.active_popover = None;
            cx.notify();
        });
    }
    if s.wanted("paginas-rich") || s.wanted("inicio-pinned") {
        s.app(|a, _, cx| {
            a.go_section(Section::Paginas, cx);
            a.create_page_now(&schwarck_core::pages::PageScope::default(), "blank", cx);
        });
        for kind in ["numbers", "timeline", "team", "table"] {
            s.app(|a, w, cx| {
                let pid = a.page_open.clone().expect("pid");
                let bid = schwarck_core::pages::find_page(&a.snapshot.pages, &pid)
                    .and_then(|pg| pg.blocks.last())
                    .map(|b| schwarck_core::pages::b_str(b, "id").to_string())
                    .expect("bid");
                a.page_activate(&bid, Some(0), w, cx);
                a.page_convert(&bid, kind, w, cx);
                a.pages_ui.menu = None;
            });
        }
        s.app(|a, _, cx| a.page_toggle_pin(cx));
        s.shot("paginas-rich", 1800.0);
        s.app(|a, _, cx| {
            // Mover pinned_pages al inicio del tablero en la captura para verlo arriba sin depender del scroll.
            a.home_layout.retain(|sl| sl.id != "pinned_pages");
            a.home_layout.insert(0, HomeWidgetSlot::new("pinned_pages", "m"));
            a.go_section(Section::Resumen, cx);
        });
        s.shot("inicio-pinned", 1400.0);
    }
    if s.wanted("tareas-resumen") || s.wanted("tareas-wizard") || s.wanted("tareas-detalle-modal") || s.wanted("tareas-resumen-modal") {
        s.app(|a, _, cx| {
            a.go_section(Section::Tareas, cx);
            a.set_tasks_mode("overview", cx);
        });
        if s.only.is_empty() || s.only.iter().any(|o| o == "tareas-resumen") {
            s.shot("tareas-resumen", 1400.0);
        }
        if s.wanted("tareas-wizard") {
            s.app(|a, w, cx| a.open_task_wizard(None, "todo", w, cx));
            s.shot("tareas-wizard", 920.0);
            s.app(|a, _, cx| a.close_modal(cx));
        }
        if s.wanted("tareas-detalle-modal") {
            s.app(|a, _, cx| {
                let tid = a.snapshot.tasks.iter().find(|t| !t.title.trim().is_empty()).unwrap_or(&a.snapshot.tasks[0]).id.clone();
                a.open_task_page(&tid, cx);
            });
            s.shot("tareas-detalle-modal", 920.0);
            s.app(|a, _, cx| a.close_task_page(cx));
        }
        if s.only.is_empty() || s.only.iter().any(|o| o == "tareas-resumen-modal") {
            s.app(|a, _, cx| a.open_task_summary("today", None, cx));
            s.shot("tareas-resumen-modal", 920.0);
            s.app(|a, _, cx| a.close_modal(cx));
        }
    }
    if s.wanted("cobros-linkage") || s.wanted("estado-negocio-modal") {
        s.app(|a, _, cx| {
            let cid = a.snapshot.customers[0].id.clone();
            a.db.save_doc(DocRecord { doc_type: "quote".into(), status: "accepted".into(), number: "COT-2026-0099".into(), customer_id: cid.clone(), currency: "USD".into(), issue_date: today_iso(), items: vec![DocLineItem { name: "App móvil".into(), qty: 1.0, price: 1400.0, ..Default::default() }], ..Default::default() }).expect("cot");
            a.db.save_doc(DocRecord { doc_type: "proposal".into(), status: "sent".into(), number: "PRO-2026-0012".into(), customer_id: cid, currency: "USD".into(), issue_date: today_iso(), items: vec![DocLineItem { name: "Retainer Q1".into(), qty: 1.0, price: 950.0, ..Default::default() }], ..Default::default() }).expect("prop");
            a.refresh_data();
            a.go_section(Section::Cobros, cx);
        });
        s.shot("cobros-linkage", 1800.0);
        if s.wanted("estado-negocio-modal") {
            s.app(|a, _, cx| a.open_business_brief(cx));
            s.shot("estado-negocio-modal", 920.0);
            s.app(|a, _, cx| a.close_modal(cx));
        }
    }
    if s.wanted("marca-textareas") {
        s.app(|a, _, cx| {
            a.go_section(Section::Marketing, cx);
            let bid = a.snapshot.brands.iter().find(|b| b.name == "CeroFiao").unwrap_or(&a.snapshot.brands[0]).id.clone();
            a.mk_open_brand(&bid, cx);
        });
        s.shot("marca-textareas", 2200.0);
        s.app(|a, _, cx| a.go_section(Section::Resumen, cx));
    }
    if s.wanted("customer-modal") {
        s.app(|a, w, cx| {
            a.go_section(Section::Clientes, cx);
            a.open_modal(crate::ModalKind::NewCustomer, w, cx);
        });
        s.shot("customer-modal", 920.0);
        s.app(|a, _, cx| a.close_modal(cx));
    }
    if s.wanted("editor-invoice-order") {
        s.app(|a, _, cx| {
            let id = a.snapshot.docs[0].id.clone();
            a.open_doc_editor(&id, cx);
        });
        s.app(|a, _, cx| a.ed_set_panel(crate::doc_editor::EdPanel::Order, cx));
        s.shot("editor-invoice-order", 920.0);
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    if s.wanted("editor-proposal-blocks") {
        s.app(|a, _, cx| {
            let mut d = a.ed_new_doc("proposal");
            schwarck_core::editor::apply_template(&mut d, "project");
            let saved = a.db.save_doc_value(&d).expect("propuesta");
            a.refresh_data();
            a.open_doc_editor(&saved.id, cx);
        });
        s.app(|a, _, cx| a.ed_set_panel(crate::doc_editor::EdPanel::Blocks, cx));
        s.shot("editor-proposal-blocks", 920.0);
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    if s.wanted("editor-proposal-templates") {
        s.app(|a, _, cx| {
            let mut d = a.ed_new_doc("proposal");
            schwarck_core::editor::apply_template(&mut d, "quick");
            let saved = a.db.save_doc_value(&d).expect("propuesta tpl");
            a.refresh_data();
            a.open_doc_editor(&saved.id, cx);
        });
        s.app(|a, _, cx| a.ed_set_panel(crate::doc_editor::EdPanel::Templates, cx));
        s.shot("editor-proposal-templates", 920.0);
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    if s.wanted("editor-compartir") {
        s.app(|a, _, cx| {
            let mut d = a.ed_new_doc("proposal");
            schwarck_core::editor::apply_template(&mut d, "quick");
            let saved = a.db.save_doc_value(&d).expect("propuesta");
            a.refresh_data();
            a.open_doc_editor(&saved.id, cx);
        });
        s.app(|a, _, cx| a.ed_set_panel(crate::doc_editor::EdPanel::Share, cx));
        s.shot("editor-compartir", 920.0);
        s.app(|a, _, cx| a.ed_create_share(false, cx));
        s.shot("editor-compartir-previa", 920.0);
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    if s.wanted("doc-propuesta-aceptada") || s.wanted("editor-propuesta-larga") {
        s.app(|a, _, cx| {
            let mut d = a.ed_new_doc("proposal");
            schwarck_core::editor::apply_template(&mut d, "web");
            d["status"] = serde_json::json!("sent");
            d["title"] = serde_json::json!("Plan mensual de crecimiento y soporte");
            d["currency"] = serde_json::json!("EUR");
            d["equiv"] = serde_json::json!({ "currency": "USD", "rate": 1.08, "source": "BCV", "date": today_iso() });
            d["share"] = serde_json::json!({ "token": "AbCdEfGhIjKlMnOpQrStUvWxYz012345", "hasPassword": false });
            d["customer"] = serde_json::json!({
                "name": "Lucía Navarro",
                "company": "Estudio Norte Creativo, S.L.",
                "taxId": "B99001122",
                "email": "lucia@estudionorte.example",
                "phone": "+34 600 000 123",
                "address": "Avenida de la Brisa del Norte, Número 48, Piso 4\n28001 Madrid (Comunidad de Madrid)"
            });
            schwarck_core::editor::substitute_customer_name(&mut d);
            let saved = a.db.save_doc_value(&d).expect("propuesta aceptada");
            let _ = a.db.apply_remote_crm_row("crm_doc_events", "ev_shot_v", &serde_json::json!({ "id": "ev_shot_v", "doc_id": saved.id, "event_type": "viewed", "occurred_at": "2026-12-31T08:01:00Z" }), "2026-12-31T08:01:00Z", None);
            let _ = a.db.apply_remote_crm_row("crm_doc_events", "ev_shot_a", &serde_json::json!({ "id": "ev_shot_a", "doc_id": saved.id, "event_type": "accepted", "actor_name": "Lucía Navarro", "mode": "typed", "occurred_at": "2026-12-31T08:05:00Z" }), "2026-12-31T08:05:00Z", None);
            a.refresh_data();
            a.open_doc(&saved.id, cx);
        });
        if s.wanted("doc-propuesta-aceptada") {
            s.shot("doc-propuesta-aceptada", 1040.0);
        }
        if s.wanted("editor-propuesta-larga") {
            s.app(|a, _, cx| {
                if let Some(id) = a.doc_page.clone() {
                    a.open_doc_editor(&id, cx);
                }
            });
            s.app(|a, _, cx| {
                a.doc_edit.panel = None;
                cx.notify();
            });
            s.shot("editor-propuesta-larga", 920.0);
        }
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.doc_page = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    if s.wanted("ventana-servicio") {
        s.app(|a, w, cx| {
            a.go_section(Section::Catalogo, cx);
            let id = a.snapshot.catalog.iter().find(|x| x.name == "Página web").map(|x| x.id.clone()).expect("servicio");
            a.open_edit_catalog(&id, w, cx);
        });
        s.shot("ventana-servicio", 3000.0);
        s.app(|a, _, cx| a.close_modal(cx));
    }
    if s.wanted("menu-paginas") {
        s.app(|a, _, cx| {
            a.go_section(Section::Paginas, cx);
            a.toggle_menu("split:pg-new-header", cx);
        });
        s.shot("menu-paginas", 1000.0);
        s.app(|a, _, cx| a.close_floating_menus(cx));
    }
    if s.wanted("menu-servicio") {
        s.app(|a, _, cx| {
            a.go_section(Section::Catalogo, cx);
            let id = a.snapshot.catalog.iter().find(|x| x.name == "Logo").map(|x| x.id.clone()).expect("servicio");
            let d = DocRecord { doc_type: "quote".into(), status: "draft".into(), currency: "USD".into(), customer_id: a.snapshot.customers[0].id.clone(), ..Default::default() };
            a.db.save_doc(d).expect("borrador");
            a.refresh_data();
            a.toggle_menu(format!("split:cat-use-{id}"), cx);
        });
        s.shot("menu-servicio", 3000.0);
        s.app(|a, _, cx| a.close_floating_menus(cx));
    }
    // Las fichas.
    for what in ["ficha-cliente", "ficha-proyecto", "ficha-tarea", "ficha-factura", "editor-factura", "ficha-publicacion", "ficha-campana", "ficha-marca"] {
        if !s.wanted(what) {
            continue;
        }
        s.app(|a, _, cx| {
            let sn = a.snapshot.clone();
            if what == "ficha-tarea" {
                a.go_section(Section::Tareas, cx);
            }
            if matches!(what, "ficha-publicacion" | "ficha-campana" | "ficha-marca") {
                a.go_section(Section::Marketing, cx);
            }
            match what {
                "ficha-cliente" => a.open_customer(&sn.customers[0].id, cx),
                "ficha-proyecto" => a.open_project(&sn.projects[0].id, cx),
                "ficha-tarea" => a.open_task_page(&sn.tasks[0].id, cx),
                "ficha-factura" => a.open_doc(&sn.docs[0].id, cx),
                "editor-factura" => a.open_doc_editor(&sn.docs[0].id, cx),
                "ficha-publicacion" => a.mk_open_post(&sn.posts[0].id, cx),
                "ficha-campana" => a.mk_open_campaign(&sn.campaigns[0].id, cx),
                _ => a.mk_open_brand(&sn.brands[0].id, cx),
            }
        });
        s.shot(what, 3600.0);
        s.app(|a, _, cx| {
            a.editing_doc_id = None;
            a.go_section(Section::Resumen, cx);
        });
    }
    s.app(|a, _, cx| a.go_section(Section::Marketing, cx));
    for (view, name) in [("piezas", "campana-piezas"), ("anuncios", "campana-anuncios"), ("leads", "campana-leads"), ("plan", "campana-plan")] {
        s.app(|a, _, cx| {
            let id = a.snapshot.campaigns.iter().find(|c| !c.ads.is_empty()).map(|c| c.id.clone()).expect("campaña");
            a.mk_open_campaign(&id, cx);
            a.mk.camp_view = view;
        });
        s.shot(name, 2400.0);
    }
    for (view, _) in mk::VIEWS {
        s.app(|a, _, cx| a.mk_go_view(view, cx));
        s.shot(&format!("marketing-{view}"), 1800.0);
    }
    s.app(|a, _, cx| a.mk_go_view("resumen", cx));
    portal(&mut s);
    s.app(|a, _, cx| {
        a.go_section(Section::Marketing, cx);
        a.mk_go_view("resumen", cx);
    });
    for (size, h) in [("xs", 2600.0), ("s", 2800.0), ("m", 3600.0), ("l2", 7000.0), ("xl", 4600.0)] {
        all_in(&mut s, &crate::marketing_hub::HUB, size, h);
    }
}
