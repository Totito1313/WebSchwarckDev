//! Retratos de la app sin abrir ninguna ventana: cada pantalla, con datos de prueba en una base
//! temporal, dibujada a un PNG por la tarjeta gráfica. Sirve para mirar un cambio sin ocupar la
//! pantalla de nadie.
//!
//! ```text
//! SCHWARCK_SHOTS=C:/ruta/de/salida cargo test -p schwarck-desktop shots -- --ignored --nocapture
//! ```
//! Con `SCHWARCK_SHOTS_ONLY=marketing,inicio` solo salen las que empiezan así.

use crate::{AppTheme, SchwarckApp, Section};
use gpui::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use schwarck_core::marketing as mk;
use schwarck_core::models::{Brand, Campaign, CatalogItem, Category, Customer, DocLineItem, DocPaymentRecord, DocRecord, Expense, HomeWidgetSlot, Lead, Post, Project, Task, TimeEntry, add_days_iso, today_iso};
use std::sync::Arc;
use std::time::Duration;

/// Alto de la ventana en la que se dibuja.
const PAGE: f32 = 7000.0;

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
        let win = cx.open_window(size(px(1440.0), px(PAGE)), |window, cx| cx.new(|cx| SchwarckApp::new(window, cx))).expect("ventana");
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
        let img = image::imageops::crop_imm(&img, 0, 0, img.width(), img.height().min(h as u32)).to_image();
        img.save(self.out.join(format!("{name}.png"))).expect("png");
        println!("retrato {name}");
    }
}

/// Un estudio con algo de todo: marcas, campañas, publicaciones de varios días y etapas.
fn fill(app: &mut SchwarckApp) {
    let today = today_iso();
    let b1 = app.db.save_brand(Brand { name: "CeroFiao".into(), handle: "@cerofiao".into(), industry: "Finanzas personales".into(), cadence: 3.0, followers: 12_345.0, ..mk::new_brand(0) }).expect("marca");
    let b2 = app.db.save_brand(Brand { name: "Física".into(), handle: "@fisica".into(), cadence: 2.0, followers: 830.0, ..mk::new_brand(1) }).expect("marca");
    let c1 = app
        .db
        .save_campaign(Campaign { name: "Lanzamiento de la app".into(), brand_id: b1.id.clone(), status: "active".into(), start: add_days_iso(&today, -9), end: add_days_iso(&today, 18), goal: "Descargas de la app".into(), spent: 120.0, budget: 400.0, leads_target: 20.0, ..Default::default() })
        .expect("campaña");
    app.db.save_campaign(Campaign { name: "Navidad".into(), brand_id: b2.id.clone(), start: add_days_iso(&today, 6), end: add_days_iso(&today, 16), budget: 150.0, ..Default::default() }).expect("campaña");
    let plan = [(-8, "publicado", "reel", "tof"), (-6, "publicado", "carrusel", "mof"), (-3, "publicado", "imagen", "bof"), (0, "programado", "reel", "tof"), (0, "aprobado", "historia", "com"), (1, "diseno", "carrusel", "mof"), (2, "guion", "reel", "tof"), (4, "idea", "video", "tof"), (7, "idea", "reel", "bof"), (9, "guion", "imagen", "com"), (12, "idea", "carrusel", "tof")];
    let titles = ["Tres gastos hormiga", "Cómo leer la tasa del día", "Antes y después de ordenar tus cuentas", "Lo que nadie te cuenta del ahorro", "Pregunta de la semana", "Guía para empezar en enero", "Un mes sin fiar", "Detrás de la app", "Oferta de fin de año", "Equipo", "Los cinco errores"];
    for (i, (offset, status, format, role)) in plan.into_iter().enumerate() {
        let brand = if i % 3 == 2 { &b2 } else { &b1 };
        let mut x = Post { title: titles[i].into(), brand_id: brand.id.clone(), date: add_days_iso(&today, offset), time: format!("{:02}:00", 9 + i), status: status.into(), format: format.into(), role: role.into(), category: "Educativo".into(), color: mk::brand_color(Some(brand)), ..Default::default() };
        if i % 3 != 2 {
            x.campaign_id = c1.id.clone();
        }
        if status == "publicado" {
            for (k, v) in [("reach", 1500 * (i + 1)), ("likes", 90 * (i + 1)), ("comments", 12), ("saves", 31)] {
                x.metrics.insert(k.into(), serde_json::json!(v));
            }
        }
        app.db.save_post(x).expect("pieza");
    }
    let day = |n: i64| add_days_iso(&today, n);
    let people = ["Patricio Fernández", "Estudio Norte", "Cristina Salas", "Panadería La Espiga"].map(|n| app.db.save_customer(Customer { name: n.into(), company: n.into(), currency: "USD".into(), ..Default::default() }).expect("cliente").id);
    for (i, (name, stage, source, value)) in [("Ana Ruiz", "new", "instagram", 400.0), ("Gimnasio Vital", "contacted", "referral", 900.0), ("Clínica Sur", "qualified", "web", 1500.0), ("Tienda Olmo", "proposal", "instagram", 700.0), ("Café Central", "new", "other", 250.0), ("Academia Faro", "won", "instagram", 1200.0), ("Taller Río", "lost", "web", 300.0)].into_iter().enumerate() {
        app.db.save_lead(Lead { name: name.into(), stage: stage.into(), source: source.into(), value, currency: "USD".into(), created_on: day(-(i as i64) * 3), next_at: (i % 2 == 0).then(|| day(i as i64 - 2)), next_note: "Llamar".into(), ..Default::default() }).expect("lead");
    }
    for (i, (name, status)) in [("Web de Total Safety", "active"), ("Identidad de Estudio Norte", "active"), ("App de reservas", "pending"), ("Campaña de invierno", "active"), ("Rediseño del catálogo", "pending")].into_iter().enumerate() {
        let pr = app.db.save_project(Project { name: name.into(), status: status.into(), customer_id: people[i % 4].clone(), currency: "USD".into(), rate: 25.0, budget: 900.0, due_date: day(10 + i as i64 * 4), ..Default::default() }).expect("proyecto");
        for (j, (title, status, priority)) in [("Preparar los textos", "doing", "high"), ("Revisar el diseño con el cliente", "todo", "medium"), ("Publicar la primera versión", "done", "low")].into_iter().enumerate() {
            let t = app.db.save_task(Task { title: title.into(), project_id: pr.id.clone(), status: status.into(), priority: priority.into(), due_date: day(j as i64 + i as i64 - 1), ..Default::default() }).expect("tarea");
            app.db.save_time_entry(TimeEntry { project_id: pr.id.clone(), task_id: t.id, date: day(-(i as i64)), minutes: 35.0 + 20.0 * j as f64, billable: j != 1, note: title.into(), ..Default::default() }).expect("horas");
        }
    }
    let cats = ["Herramientas", "Dominio y hosting", "Publicidad", "Transporte"].map(|n| app.db.save_category(Category { name: n.into(), ..Default::default() }).expect("categoría").id);
    for i in 0..14i64 {
        app.db.save_expense(Expense { title: ["Figma", "Hosting", "Anuncios", "Taxi"][i as usize % 4].into(), category_id: cats[i as usize % 4].clone(), amount: 18.0 + 11.0 * i as f64, currency: "USD".into(), date: day(-i * 21), ..Default::default() }).expect("gasto");
    }
    app.db.save_catalog_item(CatalogItem { name: "Página web".into(), description: "Diseño y desarrollo de una página con formulario de contacto.".into(), price: 600.0, currency: "USD".into(), ..Default::default() }).expect("servicio");
    app.db.save_catalog_item(CatalogItem { name: "Logo".into(), description: "Tres propuestas y dos rondas de cambios.".into(), price: 180.0, currency: "EUR".into(), ..Default::default() }).expect("servicio");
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
                items: vec![DocLineItem { name: "Página web".into(), qty: 1.0, price: total, ..Default::default() }],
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

#[test]
#[ignore = "dibuja con la tarjeta gráfica; se pide a mano con SCHWARCK_SHOTS"]
fn shots() {
    let Some(mut s) = Studio::open() else {
        println!("Falta SCHWARCK_SHOTS: la carpeta donde dejar los retratos.");
        return;
    };
    s.app(|a, w, cx| {
        fill(a);
        a.set_theme(AppTheme::Dark, w, cx);
        a.go_section(Section::Resumen, cx);
    });
    s.shot("inicio", 1500.0);
    for (size, h) in [("xs", 2600.0), ("s", 3000.0), ("m", 4000.0), ("l2", 7600.0), ("xl", 6800.0)] {
        all_in(&mut s, &crate::views::HOME_BOARD, size, h);
    }
    s.app(|a, _, cx| a.go_section(Section::Marketing, cx));
    for (view, _) in mk::VIEWS {
        s.app(|a, _, cx| a.mk_go_view(view, cx));
        s.shot(&format!("marketing-{view}"), 1800.0);
    }
    s.app(|a, _, cx| a.mk_go_view("resumen", cx));
    for (size, h) in [("xs", 2600.0), ("s", 2800.0), ("m", 3600.0), ("l2", 7000.0), ("xl", 4600.0)] {
        all_in(&mut s, &crate::marketing_hub::HUB, size, h);
    }
}
