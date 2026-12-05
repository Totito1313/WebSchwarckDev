//! `schwarck-desktop` — App de escritorio nativa en Windows (Rust + GPUI, 0 % Chromium).
//! Spike Fase 3A: shell nativo GPU conectado en vivo a `schwarck-core` (SQLite WAL + dominio financiero).

use gpui::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled,
    Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use schwarck_core::db::{LocalDb, LocalDbStats};
use schwarck_core::default_db_path;
use schwarck_core::finance::{DocDiscount, DocInput, DocItem, DocPayment, DocShipping, DocTax, DocWithholding};
use schwarck_pdf::summarize_for_pdf;

struct SchwarckShell {
    db_path: String,
    stats: LocalDbStats,
    sample_total_usd: f64,
    sample_due_usd: f64,
    active_nav: &'static str,
}

impl SchwarckShell {
    fn new(_cx: &mut Context<Self>) -> Self {
        let (db_path, stats) = match default_db_path().and_then(|p| {
            let path_str = p.display().to_string();
            let db = LocalDb::open(&p)?;
            let stats = db.stats()?;
            Ok((path_str, stats))
        }) {
            Ok(v) => v,
            Err(err) => (format!("Error SQLite: {err}"), LocalDbStats::default()),
        };

        // Demostración en vivo del motor financiero canónico (misma fórmula que Android/TS)
        let sample = DocInput {
            doc_type: "invoice".into(),
            status: "sent".into(),
            items: vec![DocItem { qty: 1.0, price: 1000.0 }],
            discount: Some(DocDiscount { kind: "percent".into(), value: 10.0 }),
            tax: Some(DocTax { rate: 16.0 }),
            withholding: Some(DocWithholding { on: "tax".into(), rate: 75.0 }),
            shipping: Some(DocShipping { amount: 25.0 }),
            payments: vec![DocPayment { amount: 650.5 }],
            ..Default::default()
        };
        let summary = summarize_for_pdf(&sample);
        let totals = summary.totals;

        Self {
            db_path,
            stats,
            sample_total_usd: totals.total,
            sample_due_usd: totals.due,
            active_nav: "Resumen",
        }
    }
}

impl Render for SchwarckShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let nav_items = [
            "Resumen",
            "Clientes",
            "Leads",
            "Documentos",
            "Proyectos",
            "Horas",
            "Gastos",
            "Portal",
        ];

        div()
            .flex()
            .size_full()
            .bg(rgb(0x0b0e14))
            .text_color(rgb(0xe6edf3))
            // Sidebar estilo Linear
            .child(
                div()
                    .w(px(230.0))
                    .h_full()
                    .bg(rgb(0x11161f))
                    .border_r_1()
                    .border_color(rgb(0x1f2937))
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_lg()
                            .text_color(rgb(0xffffff))
                            .mb(px(12.0))
                            .child("Schwarck Desktop"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x64748b))
                            .mb(px(8.0))
                            .child("Rust + GPUI · 0 % Chromium"),
                    )
                    .children(nav_items.iter().map(|&label| {
                        let active = label == self.active_nav;
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(if active { rgb(0x1e293b) } else { rgb(0x11161f) })
                            .text_color(if active { rgb(0x38bdf8) } else { rgb(0x94a3b8) })
                            .text_sm()
                            .child(label)
                    })),
            )
            // Área principal
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .p(px(28.0))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .text_2xl()
                            .text_color(rgb(0xffffff))
                            .child("Spike Fase 3A — Motor Nativo Offline-First"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x94a3b8))
                            .child(format!("SQLite WAL activo en: {}", self.db_path)),
                    )
                    // Tarjetas KPI
                    .child(
                        div()
                            .flex()
                            .gap(px(14.0))
                            .child(kpi_card(
                                "Modo SQLite",
                                self.stats.journal_mode.to_uppercase(),
                                "Cero latencia de lectura",
                            ))
                            .child(kpi_card(
                                "Filas CRM locales",
                                self.stats.crm_active_rows.to_string(),
                                "Tabla crm_rows activa",
                            ))
                            .child(kpi_card(
                                "Cola Outbox",
                                self.stats.pending_outbox.to_string(),
                                "Pendientes por subir",
                            ))
                            .child(kpi_card(
                                "Fixture VE (Total / Saldo)",
                                format!("${:.2} / ${:.2}", self.sample_total_usd, self.sample_due_usd),
                                "Paridad 0.00 con Android",
                            )),
                    ),
            )
    }
}

fn kpi_card(title: &'static str, value: String, subtitle: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .bg(rgb(0x11161f))
        .border_1()
        .border_color(rgb(0x1f2937))
        .rounded(px(12.0))
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_xs().text_color(rgb(0x94a3b8)).child(title))
        .child(div().text_xl().text_color(rgb(0x38bdf8)).child(value))
        .child(div().text_xs().text_color(rgb(0x64748b)).child(subtitle))
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1160.0), px(720.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_window, cx| cx.new(SchwarckShell::new),
        );
    });
}
