//! Dinero: lo que entra (cobros) y lo que sale (gastos), con las cuentas de la web.
//!
//! - `src/ui/negocio/domain.js`: `collected`, `spent`, `receivable`.
//! - `src/ui/negocio/series.js`: `monthKeys`, `billedAndCollected`, `spentByMonth`, `aging`.
//! - `src/negocio-gastos.js`: los periodos (`periodRange`, `within`, `change`), `expenseBase`, las
//!   categorías de siempre, `sortedCategories`, `cleanDomain` y las fuentes de la tasa.
//! - `src/ui/negocio/screens/Gastos.jsx`: lo que pinta la lista (por categoría, por mes, la búsqueda),
//!   `upsertVendor`, la validación de `ExpenseForm`, el CSV de la barra de acciones y el orden de
//!   las categorías.
//! - `src/ui/negocio/screens/Cobros.jsx`: lo pendiente (la que vence antes primero) y el historial.
//!
//! Las cuentas van en la moneda principal del escritorio (`BASE_CURRENCY`).

use crate::finance::{convert, doc_status, round2};
use crate::models::{BASE_CURRENCY, Category, DocPaymentRecord, DocRecord, Expense, Vendor, add_days_iso, doc_counts, doc_issued, in_base, js_number, payment_base};

/* ── Periodos (`negocio-gastos.js`) ────────────────────────────────────── */

/// `PERIODS`: los que se eligen en Inicio y en Gastos.
pub const PERIODS: [(&str, &str); 4] = [("30d", "30 días"), ("month", "Este mes"), ("year", "Este año"), ("all", "Todo")];

/// Un tramo de fechas ISO, los dos extremos dentro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub from: String,
    pub to: String,
}

impl Range {
    fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self { from: from.into(), to: to.into() }
    }
}

/// El tramo de un periodo y el anterior del mismo largo, para comparar (`all` no tiene).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub range: Range,
    pub prev: Option<Range>,
}

/// `periodRange(p, today)`.
pub fn period_range(p: &str, today: &str) -> Period {
    match p {
        "all" => Period { range: Range::new("0000-01-01", "9999-12-31"), prev: None },
        "year" => {
            let y: i32 = today.get(..4).and_then(|s| s.parse().ok()).unwrap_or(0);
            let rest = today.get(4..).unwrap_or("");
            Period { range: Range::new(format!("{y}-01-01"), today), prev: Some(Range::new(format!("{}-01-01", y - 1), format!("{}{rest}", y - 1))) }
        }
        "month" => {
            let from = format!("{}-01", today.get(..7).unwrap_or(today));
            let last_prev = add_days_iso(&from, -1);
            let same_day = format!("{}{}", last_prev.get(..7).unwrap_or(""), today.get(7..).unwrap_or(""));
            let to = if same_day < last_prev { same_day } else { last_prev.clone() };
            Period { range: Range::new(from, today), prev: Some(Range::new(format!("{}-01", last_prev.get(..7).unwrap_or("")), to)) }
        }
        "7d" => Period { range: Range::new(add_days_iso(today, -6), today), prev: Some(Range::new(add_days_iso(today, -13), add_days_iso(today, -7))) },
        _ => Period {
            range: Range::new(add_days_iso(today, -29), today),
            prev: Some(Range::new(add_days_iso(today, -59), add_days_iso(today, -30))),
        },
    }
}

/// `within(iso, r)`: con fecha y dentro del tramo.
pub fn within(iso: &str, r: &Range) -> bool {
    !iso.is_empty() && iso >= r.from.as_str() && iso <= r.to.as_str()
}

/// `change(now, before)`: la variación, o nada si antes no había con qué comparar.
pub fn change(now: f64, before: f64) -> Option<f64> {
    (before > 0.0).then(|| (now - before) / before)
}

/// Una suma en la moneda principal, cuántos no se pudieron pasar y cuántos entraron.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sum {
    pub sum: f64,
    pub skipped: usize,
    pub count: usize,
}

/* ── Gastos en la moneda principal ─────────────────────────────────────── */

/// `expenseBase(e)`: el gasto en la moneda principal, o nada si está en otra y no tiene tasa (o
/// su tasa se escribió frente a otra moneda principal).
pub fn expense_base(e: &Expense) -> Option<f64> {
    let cur = if e.currency.is_empty() { BASE_CURRENCY } else { e.currency.as_str() };
    if cur == BASE_CURRENCY {
        return Some(e.amount);
    }
    if !e.rate_base.is_empty() && e.rate_base != BASE_CURRENCY {
        return None;
    }
    convert(e.amount, cur, BASE_CURRENCY, e.rate)
}

/// `spent(r)`: lo gastado en el tramo.
pub fn spent(expenses: &[Expense], r: &Range) -> Sum {
    let mut out = Sum::default();
    for e in expenses.iter().filter(|e| within(&e.date, r)) {
        match expense_base(e) {
            Some(v) => out.sum += v,
            None => out.skipped += 1,
        }
        out.count += 1;
    }
    out.sum = round2(out.sum);
    out
}

/* ── Cobros (`domain.js`) ──────────────────────────────────────────────── */

/// `invoices()`: las facturas que cuentan (ni borradores ni anuladas).
pub fn invoices(docs: &[DocRecord]) -> impl Iterator<Item = &DocRecord> {
    docs.iter().filter(|d| d.doc_type == "invoice" && doc_counts(d))
}

/// `collected(r)`: lo cobrado (cada pago a su tasa del día) con fecha de pago en el tramo.
pub fn collected(docs: &[DocRecord], r: &Range) -> Sum {
    let mut out = Sum::default();
    for d in invoices(docs) {
        for p in d.payments.iter().filter(|p| within(&p.date, r)) {
            match payment_base(d, p) {
                Some(v) => out.sum += v,
                None => out.skipped += 1,
            }
            out.count += 1;
        }
    }
    out.sum = round2(out.sum);
    out
}

/// `receivable()`: lo que falta por cobrar hoy.
pub struct Receivable<'a> {
    pub sum: f64,
    pub skipped: usize,
    /// Las abiertas, en el orden de las facturas.
    pub open: Vec<&'a DocRecord>,
}

pub fn receivable(docs: &[DocRecord]) -> Receivable<'_> {
    let open: Vec<&DocRecord> = invoices(docs).filter(|d| d.totals().due > 0.004).collect();
    let (mut sum, mut skipped) = (0.0, 0usize);
    for d in &open {
        match in_base(d, d.totals().due) {
            Some(v) => sum += v,
            None => skipped += 1,
        }
    }
    Receivable { sum: round2(sum), skipped, open }
}

/// «Por cobrar» de `Cobros.jsx`: la que vence antes primero (sin vencimiento, al final).
pub fn open_by_due<'a>(open: &[&'a DocRecord]) -> Vec<&'a DocRecord> {
    let mut list = open.to_vec();
    list.sort_by(|a, b| a.due_date.as_deref().filter(|s| !s.is_empty()).unwrap_or("9999").cmp(b.due_date.as_deref().filter(|s| !s.is_empty()).unwrap_or("9999")));
    list
}

/// Un pago del historial con su factura y lo que vale en la moneda principal.
pub struct Paid<'a> {
    pub d: &'a DocRecord,
    pub p: &'a DocPaymentRecord,
    pub base: Option<f64>,
}

/// El historial de `Cobros.jsx`: cada pago de cada factura, el más reciente primero.
pub fn payment_history(docs: &[DocRecord]) -> Vec<Paid<'_>> {
    let mut list: Vec<Paid> = invoices(docs).flat_map(|d| d.payments.iter().map(move |p| Paid { d, p, base: payment_base(d, p) })).collect();
    list.sort_by(|a, b| b.p.date.cmp(&a.p.date));
    list
}

/// El estado de una factura hoy (`docStatus`).
pub fn status_of(d: &DocRecord, today: &str) -> String {
    doc_status(&d.to_doc_input(), today, None)
}

/* ── Series por mes (`series.js`) ──────────────────────────────────────── */

const MONTHS_SHORT: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];
const MONTHS_LONG: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

fn key_parts(key: &str) -> Option<(i32, usize)> {
    let y: i32 = key.get(..4)?.parse().ok()?;
    let m: usize = key.get(5..7)?.parse().ok()?;
    (1..=12).contains(&m).then_some((y, m))
}

/// `monthKeys(n, today)`: «2026-11» de los últimos `n` meses, del más viejo al actual.
pub fn month_keys(n: usize, today: &str) -> Vec<String> {
    let Some((y, m)) = key_parts(today) else { return Vec::new() };
    let now = y * 12 + (m as i32 - 1);
    (0..n as i32).rev().map(|back| {
        let t = now - back;
        format!("{:04}-{:02}", t.div_euclid(12), t.rem_euclid(12) + 1)
    }).collect()
}

/// `monthRange(key)`.
pub fn month_range(key: &str) -> Range {
    Range::new(format!("{key}-01"), format!("{key}-31"))
}

/// `shortMonth(key)`: «nov».
pub fn short_month(key: &str) -> String {
    key_parts(key).map(|(_, m)| MONTHS_SHORT[m - 1].to_string()).unwrap_or_default()
}

/// `monthText(key)`: «Noviembre de 2026».
pub fn month_text(key: &str) -> String {
    match key_parts(key) {
        Some((y, m)) => {
            let name = MONTHS_LONG[m - 1];
            let mut c = name.chars();
            let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
            format!("{first}{} de {y}", c.as_str())
        }
        None => String::new(),
    }
}

/// Un mes del gráfico «Cobrado y facturado».
#[derive(Debug, Clone, PartialEq)]
pub struct BilledMonth {
    pub key: String,
    pub label: String,
    pub billed: f64,
    pub collected: f64,
}

/// `billedAndCollected(docs, n)`: lo facturado (por fecha de emisión) y lo cobrado (por fecha de
/// cada pago), mes a mes.
pub fn billed_and_collected(docs: &[DocRecord], n: usize, today: &str) -> Vec<BilledMonth> {
    month_keys(n, today)
        .into_iter()
        .map(|key| {
            let mut billed = 0.0;
            for d in docs.iter().filter(|d| d.doc_type == "invoice" && doc_issued(d) && d.issue_date.get(..7) == Some(key.as_str())) {
                if let Some(v) = in_base(d, d.totals().total) {
                    billed += v;
                }
            }
            BilledMonth { label: short_month(&key), billed: (billed * 100.0).round() / 100.0, collected: collected(docs, &month_range(&key)).sum, key }
        })
        .collect()
}

/// `spentByMonth(n)`: lo gastado en cada uno de los últimos `n` meses.
pub fn spent_by_month(expenses: &[Expense], n: usize, today: &str) -> Vec<(String, String, f64)> {
    month_keys(n, today).into_iter().map(|key| (short_month(&key), spent(expenses, &month_range(&key)).sum, key)).map(|(l, v, k)| (k, l, v)).collect()
}

/// Un tramo de «Por cobrar según el atraso».
#[derive(Debug, Clone, PartialEq)]
pub struct AgingBucket {
    pub key: &'static str,
    pub label: &'static str,
    pub value: f64,
    pub n: usize,
}

/// `aging(open, today)`: al día, 1 a 30, 31 a 60 y más de 60 días tarde.
pub fn aging(open: &[&DocRecord], today: &str) -> [AgingBucket; 4] {
    let mut b = [
        AgingBucket { key: "ok", label: "Al día", value: 0.0, n: 0 },
        AgingBucket { key: "30", label: "1 a 30 días tarde", value: 0.0, n: 0 },
        AgingBucket { key: "60", label: "31 a 60 días tarde", value: 0.0, n: 0 },
        AgingBucket { key: "old", label: "Más de 60 días tarde", value: 0.0, n: 0 },
    ];
    let day = |iso: &str| chrono::NaiveDate::parse_from_str(iso.get(..10).unwrap_or(iso), "%Y-%m-%d").ok();
    for d in open {
        let Some(v) = in_base(d, d.totals().due) else { continue };
        let due = d.due_date.as_deref().unwrap_or("");
        let late = if !due.is_empty() && due < today {
            match (day(today), day(due)) {
                (Some(t), Some(u)) => (t - u).num_days(),
                _ => 0,
            }
        } else {
            0
        };
        let i = if late <= 0 {
            0
        } else if late <= 30 {
            1
        } else if late <= 60 {
            2
        } else {
            3
        };
        b[i].value += v;
        b[i].n += 1;
    }
    b
}

/* ── Categorías (`negocio-gastos.js`) ──────────────────────────────────── */

/// `DEFAULT_CATEGORIES`: las que se proponen la primera vez.
pub const DEFAULT_CATEGORIES: [(&str, &str); 8] = [
    ("Software y suscripciones", "cyan"),
    ("Nube y servidores", "blue"),
    ("Equipos", "violet"),
    ("Publicidad", "bs"),
    ("Servicios profesionales", "income"),
    ("Oficina e internet", "usdt"),
    ("Impuestos y comisiones", "expense"),
    ("Otros", "body"),
];

/// Los colores de las categorías, por nombre (los de CeroFiao).
pub const CAT_COLORS: [&str; 8] = ["cyan", "blue", "violet", "bs", "income", "usdt", "expense", "body"];

/// `HEX` de `Gastos.jsx` (`catHex`): el de cada nombre, y el de `body` si no se conoce.
pub fn cat_hex(color: &str) -> u32 {
    match color {
        "cyan" => 0x00b8d4,
        "blue" => 0x387aff,
        "violet" => 0x8e5bd6,
        "bs" => 0xf97316,
        "income" => 0x34c759,
        "usdt" => 0xd9a406,
        "expense" => 0xff3b30,
        _ => 0x8a9096,
    }
}

/// El color propio de una categoría en el anillo: ninguno si es `body` o no se conoce (entonces
/// va el de la paleta de los gráficos).
pub fn donut_hex(color: &str) -> Option<u32> {
    (color != "body" && CAT_COLORS.contains(&color)).then(|| cat_hex(color))
}

/// El siguiente color al tocar la muestra (`COLORS[(indexOf + 1) % n]`).
pub fn next_color(color: &str) -> &'static str {
    let i = CAT_COLORS.iter().position(|c| *c == color).map(|i| i as isize).unwrap_or(-1);
    CAT_COLORS[((i + 1) as usize) % CAT_COLORS.len()]
}

/// `sortedCategories(withArchived)`: por orden y luego por nombre.
pub fn sorted_categories(cats: &[Category], with_archived: bool) -> Vec<&Category> {
    let mut list: Vec<&Category> = cats.iter().filter(|c| with_archived || !c.archived).collect();
    list.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then_with(|| crate::models::locale_cmp_es(&a.name, &b.name)));
    list
}

/// «Nueva» en Categorías: «Nueva categoría», el color que toca y la última posición.
pub fn new_category(cats: &[Category]) -> Category {
    let sorted = sorted_categories(cats, true);
    let order = sorted.iter().map(|c| c.order).fold(-1.0_f64, f64::max) + 1.0;
    Category { name: "Nueva categoría".into(), color: CAT_COLORS[sorted.len() % CAT_COLORS.len()].into(), order, archived: false, ..Default::default() }
}

/// Subir o bajar una categoría (`move` de `Categorias`): se numeran todas y se cambian de sitio
/// las dos. Devuelve las que cambiaron de orden.
pub fn move_category(cats: &[Category], i: usize, up: bool) -> Vec<Category> {
    let mut list: Vec<Category> = sorted_categories(cats, true).into_iter().cloned().collect();
    let j = if up { i.checked_sub(1) } else { Some(i + 1) };
    let Some(j) = j.filter(|j| *j < list.len()) else { return Vec::new() };
    if i >= list.len() {
        return Vec::new();
    }
    let before: Vec<(String, f64)> = list.iter().map(|c| (c.id.clone(), c.order)).collect();
    for (k, c) in list.iter_mut().enumerate() {
        c.order = k as f64;
    }
    let (a, b) = (list[i].order, list[j].order);
    list[i].order = b;
    list[j].order = a;
    list.into_iter().filter(|c| before.iter().find(|(id, _)| *id == c.id).is_none_or(|(_, o)| *o != c.order)).collect()
}

/* ── Proveedores ───────────────────────────────────────────────────────── */

/// `cleanDomain`: «https://www.figma.com/precios» → «figma.com»; si no parece un dominio, nada.
pub fn clean_domain(text: &str) -> String {
    let t = text.trim().to_lowercase();
    let t = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).unwrap_or(&t);
    let t = t.strip_prefix("www.").unwrap_or(t);
    let d = t.split(['/', '?', '#']).next().unwrap_or("");
    let ok_len = (3..=120).contains(&d.chars().count());
    let labels: Vec<&str> = d.split('.').collect();
    let ok = ok_len && labels.len() >= 2 && labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    if ok { d.to_string() } else { String::new() }
}

/// `upsertVendor`: el proveedor se crea al escribir su nombre; si cambian su web o su categoría, se
/// pone al día. Devuelve su id y, si hay que guardarlo, el proveedor.
pub fn upsert_vendor(name: &str, domain: &str, category_id: &str, vendors: &[Vendor]) -> (String, Option<Vendor>) {
    let clean = name.trim();
    if clean.is_empty() {
        return (String::new(), None);
    }
    let low = clean.to_lowercase();
    match vendors.iter().find(|v| v.name.to_lowercase() == low) {
        None => {
            let v = Vendor { id: crate::models::gen_crm_id("ven"), name: clean.into(), domain: domain.into(), category_id: category_id.into(), ..Default::default() };
            (v.id.clone(), Some(v))
        }
        Some(found) => {
            let changed = (!domain.is_empty() && domain != found.domain) || (!category_id.is_empty() && category_id != found.category_id);
            let update = changed.then(|| Vendor {
                domain: if domain.is_empty() { found.domain.clone() } else { domain.into() },
                category_id: if category_id.is_empty() { found.category_id.clone() } else { category_id.into() },
                ..found.clone()
            });
            (found.id.clone(), update)
        }
    }
}

/* ── Gastos (`Gastos.jsx`) ─────────────────────────────────────────────── */

/// `RATE_SOURCES`: de dónde sale la tasa del día.
pub const RATE_SOURCES: [&str; 5] = ["BCV", "Paralelo", "Binance P2P", "Banco", "Acordada"];

/// `plain` de `Gastos.jsx`: sin acentos y en minúsculas, para buscar.
pub fn plain(s: &str) -> String {
    crate::work::plain(s).to_lowercase()
}

/// Lo que pinta la pantalla de gastos en un periodo.
pub struct ExpensesView<'a> {
    pub now: Sum,
    pub delta: Option<f64>,
    /// Cuántos hay en el periodo (sin la búsqueda).
    pub count: usize,
    pub with_receipt: usize,
    /// Por categoría (`''` = sin categoría), de más a menos.
    pub by_cat: Vec<(String, f64)>,
    /// Los que se ven (con la búsqueda), por mes, el más reciente primero.
    pub months: Vec<(String, Vec<&'a Expense>)>,
}

pub fn expenses_view<'a>(expenses: &'a [Expense], period: &str, query: &str, today: &str) -> ExpensesView<'a> {
    let r = period_range(period, today);
    let now = spent(expenses, &r.range);
    let delta = r.prev.as_ref().and_then(|prev| change(now.sum, spent(expenses, prev).sum));
    let list: Vec<&Expense> = expenses.iter().filter(|e| within(&e.date, &r.range)).collect();
    let mut by_cat: Vec<(String, f64)> = Vec::new();
    for e in &list {
        if let Some(v) = expense_base(e) {
            match by_cat.iter_mut().find(|(k, _)| *k == e.category_id) {
                Some(slot) => slot.1 += v,
                None => by_cat.push((e.category_id.clone(), v)),
            }
        }
    }
    by_cat.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let q = plain(query.trim());
    let mut shown: Vec<&Expense> = list.iter().copied().filter(|e| q.is_empty() || plain(&format!("{} {} {} {}", e.title, e.vendor, e.notes, e.method)).contains(&q)).collect();
    shown.sort_by(|a, b| b.date.cmp(&a.date));
    let mut months: Vec<(String, Vec<&Expense>)> = Vec::new();
    for e in shown {
        let key = if e.date.len() >= 7 { e.date[..7].to_string() } else { today.get(..7).unwrap_or("").to_string() };
        match months.iter_mut().find(|(k, _)| *k == key) {
            Some(m) => m.1.push(e),
            None => months.push((key, vec![e])),
        }
    }
    ExpensesView { now, delta, count: list.len(), with_receipt: list.iter().filter(|e| e.receipt_id().is_some()).count(), by_cat, months }
}

/// La clave con la que se reconoce un gasto que se repite: el proveedor o, sin él, el concepto.
fn recurring_key(e: &Expense) -> String {
    let base = if e.vendor.trim().is_empty() { &e.title } else { &e.vendor };
    plain(base.trim())
}

/// Frecuencia explícita de gastos recurrentes (suscripciones, mantenimiento, hosting…).
pub const EXPENSE_RECURRENCE: [(&str, &str); 5] = [
    ("", "Único"),
    ("weekly", "Semanal"),
    ("monthly", "Mensual"),
    ("quarterly", "Trimestral"),
    ("yearly", "Anual"),
];

pub const EXPENSE_RECURRENCE_LABELS: [&str; 5] = ["Único", "Semanal", "Mensual", "Trimestral", "Anual"];

pub fn recurrence_from_label(label: &str) -> &'static str {
    match label.trim() {
        "Semanal" | "weekly" => "weekly",
        "Mensual" | "monthly" => "monthly",
        "Trimestral" | "quarterly" => "quarterly",
        "Anual" | "yearly" => "yearly",
        _ => "",
    }
}

pub fn recurrence_label(key: &str) -> &'static str {
    EXPENSE_RECURRENCE.iter().find(|(k, _)| *k == key).map_or("Único", |(_, l)| l)
}

/// Última instancia deduplicada de cada gasto marcado como recurrente (`recurrence != ""`).
pub fn recurring_expenses<'a>(expenses: &'a [Expense]) -> Vec<&'a Expense> {
    let mut sorted: Vec<&Expense> = expenses.iter().filter(|e| !e.recurrence.trim().is_empty()).collect();
    sorted.sort_by(|a, b| b.date.cmp(&a.date));
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<&Expense> = Vec::new();
    for e in sorted {
        let k = recurring_key(e);
        if !k.is_empty() && seen.iter().any(|x| x == &k) {
            continue;
        }
        if !k.is_empty() {
            seen.push(k);
        }
        out.push(e);
    }
    out
}

/// Compromiso mensual estimado (en moneda base) de todos los gastos recurrentes activos.
pub fn monthly_recurring_total(expenses: &[Expense]) -> f64 {
    let mut sum = 0.0;
    for e in recurring_expenses(expenses) {
        let base = expense_base(e).unwrap_or(0.0);
        sum += match e.recurrence.as_str() {
            "weekly" => base * 4.333,
            "quarterly" => base / 3.0,
            "yearly" => base / 12.0,
            _ => base,
        };
    }
    round2(sum)
}

/// Enlace directo de Dinero con Ventas (facturas, cotizaciones, propuestas y gastos recurrentes).
#[derive(Debug, Default)]
pub struct SalesLinkage<'a> {
    pub incoming_invoices: Vec<&'a DocRecord>,
    pub incoming_sum: f64,
    pub overdue_invoices: Vec<&'a DocRecord>,
    pub overdue_sum: f64,
    pub accepted_docs: Vec<&'a DocRecord>,
    pub accepted_sum: f64,
    pub pending_docs: Vec<&'a DocRecord>,
    pub pending_sum: f64,
    pub recurring_monthly: f64,
    pub recurring_count: usize,
}

impl SalesLinkage<'_> {
    pub fn projected_net(&self, collected_month: f64, spent_month: f64) -> f64 {
        round2(collected_month + self.incoming_sum + self.overdue_sum - spent_month - self.recurring_monthly)
    }
}

pub fn sales_linkage<'a>(docs: &'a [DocRecord], expenses: &[Expense], today: &str) -> SalesLinkage<'a> {
    let mut out = SalesLinkage::default();
    let rec = receivable(docs);
    for d in rec.open {
        let due = in_base(d, d.totals().due).unwrap_or(0.0);
        let due_date = d.due_date.as_deref().unwrap_or("");
        if !due_date.is_empty() && due_date < today {
            out.overdue_sum += due;
            out.overdue_invoices.push(d);
        } else {
            out.incoming_sum += due;
            out.incoming_invoices.push(d);
        }
    }
    for d in docs {
        if !matches!(d.doc_type.as_str(), "quote" | "proposal") {
            continue;
        }
        let val = in_base(d, d.totals().total).unwrap_or(0.0);
        match d.status.as_str() {
            "accepted" | "signed" => {
                out.accepted_sum += val;
                out.accepted_docs.push(d);
            }
            "sent" | "viewed" => {
                out.pending_sum += val;
                out.pending_docs.push(d);
            }
            _ => {}
        }
    }
    out.incoming_sum = round2(out.incoming_sum);
    out.overdue_sum = round2(out.overdue_sum);
    out.accepted_sum = round2(out.accepted_sum);
    out.pending_sum = round2(out.pending_sum);
    let recs = recurring_expenses(expenses);
    out.recurring_count = recs.len();
    out.recurring_monthly = monthly_recurring_total(expenses);
    out
}

/// Genera el texto ejecutivo «Estado de negocio» listo para copiar, enviar por WhatsApp o exportar.
pub fn business_brief_text(
    docs: &[DocRecord],
    expenses: &[Expense],
    customers: &[crate::models::Customer],
    today: &str,
    bcv_rate: f64,
    studio_name: &str,
) -> String {
    use crate::models::money;
    let usd = |v: f64| money(round2(v), BASE_CURRENCY);
    fn who_of<'a>(d: &'a DocRecord, customers: &'a [crate::models::Customer]) -> &'a str {
        d.customer
            .as_ref()
            .map(|c| c.name.trim())
            .filter(|s| !s.is_empty())
            .or_else(|| customers.iter().find(|c| c.id == d.customer_id).map(|c| c.name.trim()).filter(|s| !s.is_empty()))
            .unwrap_or("Sin cliente")
    }
    let name = if studio_name.trim().is_empty() { "Schwarck" } else { studio_name.trim() };
    let month_key = today.get(..7).unwrap_or(today);
    let month_lbl = month_text(month_key);
    let month_r = period_range("month", today).range;
    let col = collected(docs, &month_r);
    let sp = spent(expenses, &month_r);
    let net = round2(col.sum - sp.sum);
    let link = sales_linkage(docs, expenses, today);
    let proj = link.projected_net(col.sum, sp.sum);
    let bcv_line = if bcv_rate > 0.0 {
        format!("Referencia BCV: 1 USD = {} Bs (neto del mes ≈ {})", money(round2(bcv_rate), "VES").trim_start_matches("Bs ").trim_start_matches("Bs."), money(round2(net * bcv_rate), "VES"))
    } else {
        String::new()
    };
    let mut lines = vec![
        format!("ESTADO DE NEGOCIO — {name}"),
        format!("Periodo: {month_lbl} (corte {today})"),
        String::new(),
        "1. RESULTADO DEL MES".into(),
        format!("• Cobrado: {}", usd(col.sum)),
        format!("• Gastado: {}", usd(sp.sum)),
        format!("• Beneficio neto: {}", usd(net)),
        String::new(),
        "2. INGRESOS EN CAMINO (ENLACE CON VENTAS)".into(),
        format!("• Facturas al día por cobrar ({}): {}", link.incoming_invoices.len(), usd(link.incoming_sum)),
        format!("• Facturas vencidas / en reposición ({}): {}", link.overdue_invoices.len(), usd(link.overdue_sum)),
        format!("• Cotizaciones/propuestas aceptadas por facturar ({}): {}", link.accepted_docs.len(), usd(link.accepted_sum)),
        format!("• Propuestas y cotizaciones enviadas ({}): {}", link.pending_docs.len(), usd(link.pending_sum)),
        String::new(),
        "3. COMPROMISOS Y PROYECCIÓN".into(),
        format!("• Gastos recurrentes mensuales ({}): {}/mes", link.recurring_count, usd(link.recurring_monthly)),
        format!("• Flujo neto proyectado: {}", usd(proj)),
    ];
    if !bcv_line.is_empty() {
        lines.push(bcv_line);
    }
    if !link.overdue_invoices.is_empty() {
        lines.push(String::new());
        lines.push("Atención prioritaria (vencidas):".into());
        for d in link.overdue_invoices.iter().take(5) {
            lines.push(format!("• {} · {} · {}", d.number, who_of(d, customers), usd(d.totals().due)));
        }
    }
    if !link.accepted_docs.is_empty() {
        lines.push(String::new());
        lines.push("Listas para facturar:".into());
        for d in link.accepted_docs.iter().take(5) {
            lines.push(format!("• {} · {} · {}", d.number, who_of(d, customers), usd(d.totals().total)));
        }
    }
    lines.join("\n")
}

/// «Se repiten cada mes»: los gastos que estuvieron en cada uno de los dos meses anteriores y
/// todavía no están en el mes de `today` (alquiler, hosting, suscripciones…). De cada uno, el del
/// mes pasado; primero el que se pagó antes en el mes.
pub fn missing_recurring<'a>(expenses: &'a [Expense], today: &str) -> Vec<&'a Expense> {
    let keys = month_keys(3, today);
    let [two, one, now] = keys.as_slice() else { return Vec::new() };
    let in_month = |m: &str, k: &str| expenses.iter().any(|e| e.date.get(..7) == Some(m) && recurring_key(e) == k);
    let mut out: Vec<&Expense> = Vec::new();
    let mut last: Vec<&Expense> = expenses.iter().filter(|e| e.date.get(..7) == Some(one.as_str())).collect();
    last.sort_by(|a, b| b.date.cmp(&a.date));
    for e in last {
        let k = recurring_key(e);
        if k.is_empty() || out.iter().any(|x| recurring_key(x) == k) {
            continue;
        }
        if in_month(two, &k) && !in_month(now, &k) {
            out.push(e);
        }
    }
    out.sort_by(|a, b| a.date.get(8..).cmp(&b.date.get(8..)));
    out
}

/// «Cómo cierra el mes»: lo cobrado y gastado hasta hoy, lo que vence por cobrar hasta fin de
/// mes (vencidas incluidas) y los gastos de cada mes que faltan por apuntar.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MonthOutlook {
    pub key: String,
    pub collected: f64,
    pub spent: f64,
    /// Saldo de las facturas emitidas que vencen este mes o ya vencieron.
    pub to_collect: f64,
    pub to_collect_n: usize,
    /// Los gastos fijos que el mes pasado y el anterior sí tuvieron.
    pub fixed_missing: f64,
    pub fixed_missing_n: usize,
    /// Cobros o gastos en otra moneda sin tasa: no entran en las cuentas.
    pub skipped: usize,
}

impl MonthOutlook {
    /// Lo que queda hoy: cobrado menos gastado.
    pub fn net_now(&self) -> f64 {
        round2(self.collected - self.spent)
    }
    /// Si se cobra lo que vence y se pagan los gastos fijos que faltan.
    pub fn projected(&self) -> f64 {
        round2(self.collected + self.to_collect - self.spent - self.fixed_missing)
    }
}

pub fn month_outlook(docs: &[DocRecord], expenses: &[Expense], today: &str) -> MonthOutlook {
    let Some(key) = month_keys(1, today).pop() else { return MonthOutlook::default() };
    let r = month_range(&key);
    let (c, g) = (collected(docs, &r), spent(expenses, &r));
    let mut o = MonthOutlook { key: key.clone(), collected: c.sum, spent: g.sum, skipped: c.skipped + g.skipped, ..Default::default() };
    for d in receivable(docs).open {
        let due = d.due_date.as_deref().unwrap_or("");
        if due.is_empty() || due > r.to.as_str() {
            continue;
        }
        match in_base(d, d.totals().due) {
            Some(v) => {
                o.to_collect += v;
                o.to_collect_n += 1;
            }
            None => o.skipped += 1,
        }
    }
    for e in missing_recurring(expenses, today) {
        match expense_base(e) {
            Some(v) => {
                o.fixed_missing += v;
                o.fixed_missing_n += 1;
            }
            None => o.skipped += 1,
        }
    }
    o.to_collect = round2(o.to_collect);
    o.fixed_missing = round2(o.fixed_missing);
    o
}

/// La validación de `ExpenseForm`: el primer error, o nada.
pub fn expense_error(title: &str, amount: f64, needs_rate: bool, rate: f64) -> Option<String> {
    if title.trim().is_empty() {
        return Some("Escribe el concepto.".into());
    }
    if amount <= 0.0 {
        return Some("Escribe un importe mayor que cero.".into());
    }
    if needs_rate && rate <= 0.0 {
        return Some(format!("Falta la tasa del día para pasarlo a {BASE_CURRENCY}."));
    }
    None
}

/// «Exportar CSV» de la barra de acciones de Gastos.
pub fn expenses_csv(chosen: &[&Expense], vendors: &[Vendor], cats: &[Category]) -> Vec<Vec<String>> {
    let mut rows = vec![
        ["Fecha", "Concepto", "Proveedor", "Categoría", "Forma de pago", "Moneda", "Importe", "Tasa", &format!("En {BASE_CURRENCY}"), "Recibo", "Notas"].map(String::from).to_vec(),
    ];
    for e in chosen {
        let vendor = vendors.iter().find(|v| !e.vendor_id.is_empty() && v.id == e.vendor_id).map(|v| v.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| e.vendor.clone());
        let cat = cats.iter().find(|c| !e.category_id.is_empty() && c.id == e.category_id).map(|c| c.name.clone()).unwrap_or_default();
        rows.push(vec![
            e.date.clone(),
            e.title.clone(),
            vendor,
            cat,
            e.method.clone(),
            e.currency.clone(),
            js_number(e.amount),
            if e.rate != 0.0 { js_number(e.rate) } else { String::new() },
            expense_base(e).map(js_number).unwrap_or_default(),
            if e.receipt_id().is_some() { "Sí" } else { "No" }.into(),
            e.notes.clone(),
        ]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DocLineItem;

    #[test]
    fn missing_recurring_finds_monthly_bills_not_yet_logged() {
        let ex = |id: &str, title: &str, vendor: &str, date: &str| Expense { id: id.into(), title: title.into(), vendor: vendor.into(), date: date.into(), amount: 10.0, ..Default::default() };
        let list = vec![
            ex("h1", "Hosting", "Hostinger", "2026-10-05"),
            ex("h2", "Hosting dic", "Hostinger", "2026-11-05"),
            ex("a1", "Adobe", "", "2026-10-20"),
            ex("a2", "Adobe", "", "2026-11-18"),
            ex("a3", "Adobe", "", "2026-12-02"),
            ex("c1", "Café", "", "2026-11-03"),
            ex("r1", "Alquiler", "", "2026-10-01"),
            ex("r2", "Alquiler", "", "2026-11-01"),
        ];
        let ids: Vec<&str> = missing_recurring(&list, "2026-12-11").into_iter().map(|e| e.id.as_str()).collect();
        // Adobe ya está en diciembre y el café solo salió un mes.
        assert_eq!(ids, ["r2", "h2"]);
        assert!(missing_recurring(&list, "x").is_empty());
    }

    #[test]
    fn month_outlook_adds_what_is_due_and_the_fixed_bills_left() {
        let ex = |id: &str, title: &str, date: &str, amount: f64| Expense { id: id.into(), title: title.into(), date: date.into(), amount, ..Default::default() };
        let expenses = vec![
            ex("r0", "Alquiler", "2026-10-01", 300.0),
            ex("r1", "Alquiler", "2026-11-01", 300.0),
            ex("c1", "Café", "2026-12-03", 20.0),
        ];
        let o = month_outlook(&[], &expenses, "2026-12-11");
        assert_eq!(o.key, "2026-12");
        assert_eq!(o.spent, 20.0);
        assert_eq!((o.fixed_missing, o.fixed_missing_n), (300.0, 1));
        assert_eq!(o.net_now(), -20.0);
        assert_eq!(o.projected(), -320.0);
        assert_eq!(month_outlook(&[], &[], "x"), MonthOutlook::default());
    }

    fn expense(id: &str, date: &str, amount: f64, currency: &str, rate: f64, cat: &str) -> Expense {
        Expense { id: id.into(), title: format!("Gasto {id}"), date: date.into(), amount, currency: currency.into(), rate, category_id: cat.into(), ..Default::default() }
    }

    #[test]
    fn periods_like_period_range() {
        let y = period_range("year", "2026-12-10");
        assert_eq!(y.range, Range::new("2026-01-01", "2026-12-10"));
        assert_eq!(y.prev, Some(Range::new("2025-01-01", "2025-12-10")));
        let m = period_range("month", "2026-03-31");
        assert_eq!(m.range, Range::new("2026-03-01", "2026-03-31"));
        assert_eq!(m.prev, Some(Range::new("2026-02-01", "2026-02-28")));
        let d = period_range("30d", "2026-12-10");
        assert_eq!(d.range, Range::new("2026-11-11", "2026-12-10"));
        assert_eq!(d.prev, Some(Range::new("2026-10-12", "2026-11-10")));
        assert_eq!(period_range("all", "2026-12-10").prev, None);
        assert!(within("2026-12-10", &d.range) && !within("", &d.range) && !within("2026-11-10", &d.range));
        assert_eq!(change(150.0, 100.0), Some(0.5));
        assert_eq!(change(10.0, 0.0), None);
    }

    #[test]
    fn expenses_in_base_and_by_period() {
        let list = vec![
            expense("a", "2026-12-01", 100.0, "USD", 0.0, "c1"),
            // 3650 Bs a 36,5 Bs por dólar: 100 USD.
            expense("b", "2026-12-05", 3650.0, "VES", 36.5, "c2"),
            // Sin tasa: no se puede pasar.
            expense("c", "2026-11-20", 50.0, "VES", 0.0, "c1"),
            Expense { rate_base: "EUR".into(), ..expense("d", "2026-12-06", 10.0, "VES", 2.0, "c1") },
        ];
        assert_eq!(expense_base(&list[1]), Some(100.0));
        assert_eq!(expense_base(&list[2]), None);
        assert_eq!(expense_base(&list[3]), None);
        let s = spent(&list, &period_range("month", "2026-12-10").range);
        assert_eq!((s.sum, s.skipped, s.count), (200.0, 1, 3));
        let v = expenses_view(&list, "year", "", "2026-12-10");
        assert_eq!(v.count, 4);
        assert_eq!(v.by_cat, vec![("c1".to_string(), 100.0), ("c2".to_string(), 100.0)]);
        assert_eq!(v.months.iter().map(|(k, l)| (k.as_str(), l.len())).collect::<Vec<_>>(), vec![("2026-12", 3), ("2026-11", 1)]);
        let q = expenses_view(&list, "year", "GASTÓ b", "2026-12-10");
        assert_eq!(q.months.len(), 1);
        assert_eq!(q.months[0].1[0].id, "b");
        assert_eq!(expense_error(" ", 1.0, false, 0.0).as_deref(), Some("Escribe el concepto."));
        assert_eq!(expense_error("x", 0.0, false, 0.0).as_deref(), Some("Escribe un importe mayor que cero."));
        assert_eq!(expense_error("x", 1.0, true, 0.0).as_deref(), Some("Falta la tasa del día para pasarlo a USD."));
        assert_eq!(expense_error("x", 1.0, true, 2.0), None);
    }

    fn invoice(id: &str, issue: &str, due: &str, price: f64, payments: Vec<(&str, f64)>) -> DocRecord {
        DocRecord {
            id: id.into(),
            doc_type: "invoice".into(),
            status: "sent".into(),
            number: format!("FAC-2026-{id}"),
            currency: "USD".into(),
            issue_date: issue.into(),
            due_date: Some(due.into()),
            items: vec![DocLineItem { name: "Servicio".into(), qty: 1.0, price, ..Default::default() }],
            payments: payments.into_iter().enumerate().map(|(i, (date, amount))| DocPaymentRecord { id: format!("p{i}"), date: date.into(), amount, ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn receivable_aging_and_series() {
        let docs = vec![
            invoice("0001", "2026-10-01", "2026-10-15", 300.0, vec![("2026-10-20", 100.0)]),
            invoice("0002", "2026-12-01", "2026-12-31", 200.0, vec![]),
            invoice("0003", "2026-11-01", "2026-11-25", 50.0, vec![("2026-11-30", 50.0)]),
            DocRecord { status: "draft".into(), ..invoice("0004", "2026-12-02", "2026-12-20", 999.0, vec![]) },
        ];
        let r = receivable(&docs);
        assert_eq!(r.sum, 400.0);
        assert_eq!(r.open.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["0001", "0002"]);
        assert_eq!(open_by_due(&r.open).iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["0001", "0002"]);
        let a = aging(&r.open, "2026-12-10");
        // La 0001 venció hace 56 días; la 0002 está al día.
        assert_eq!((a[0].value, a[0].n), (200.0, 1));
        assert_eq!((a[2].value, a[2].n), (200.0, 1));
        let m = billed_and_collected(&docs, 3, "2026-12-10");
        assert_eq!(m.iter().map(|x| (x.label.as_str(), x.billed, x.collected)).collect::<Vec<_>>(), vec![("oct", 300.0, 100.0), ("nov", 50.0, 50.0), ("dic", 200.0, 0.0)]);
        let h = payment_history(&docs);
        assert_eq!(h.iter().map(|x| x.p.date.as_str()).collect::<Vec<_>>(), vec!["2026-11-30", "2026-10-20"]);
        assert_eq!(collected(&docs, &period_range("year", "2026-12-10").range).sum, 150.0);
        assert_eq!(month_keys(3, "2026-01-05"), vec!["2025-11", "2025-12", "2026-01"]);
        assert_eq!(month_text("2026-11"), "Noviembre de 2026");
    }

    #[test]
    fn categories_and_vendors() {
        let cats = vec![
            Category { id: "b".into(), name: "Beta".into(), color: "blue".into(), order: 1.0, ..Default::default() },
            Category { id: "a".into(), name: "Alfa".into(), color: "cyan".into(), order: 1.0, ..Default::default() },
            Category { id: "z".into(), name: "Zeta".into(), color: "body".into(), order: 0.0, archived: true, ..Default::default() },
        ];
        assert_eq!(sorted_categories(&cats, false).iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(sorted_categories(&cats, true).iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["z", "a", "b"]);
        let n = new_category(&cats);
        assert_eq!((n.name.as_str(), n.color.as_str(), n.order), ("Nueva categoría", "bs", 2.0));
        let moved = move_category(&cats, 2, true);
        assert_eq!(moved.iter().map(|c| (c.id.as_str(), c.order)).collect::<Vec<_>>(), vec![("a", 2.0)]);
        assert_eq!(next_color("expense"), "body");
        assert_eq!(next_color("body"), "cyan");
        assert_eq!(next_color("raro"), "cyan");
        assert_eq!(donut_hex("body"), None);
        assert_eq!(donut_hex("cyan"), Some(0x00b8d4));
        assert_eq!(clean_domain(" https://www.Figma.com/precios?x=1 "), "figma.com");
        assert_eq!(clean_domain("figma"), "");
        let vendors = vec![Vendor { id: "v1".into(), name: "Figma".into(), domain: "".into(), ..Default::default() }];
        let (id, upd) = upsert_vendor(" figma ", "figma.com", "", &vendors);
        assert_eq!((id.as_str(), upd.map(|v| v.domain)), ("v1", Some("figma.com".to_string())));
        let (id, upd) = upsert_vendor("Figma", "", "", &vendors);
        assert!(id == "v1" && upd.is_none());
        let (id, upd) = upsert_vendor("Notion", "", "c1", &vendors);
        assert!(!id.is_empty() && upd.is_some_and(|v| v.name == "Notion" && v.category_id == "c1"));
        assert_eq!(upsert_vendor("  ", "", "", &vendors).0, "");
    }

    #[test]
    fn csv_like_the_action_bar() {
        let e = Expense { vendor_id: "v1".into(), method: "Zelle".into(), receipt: serde_json::json!({ "id": "f1" }), ..expense("a", "2026-12-01", 3650.0, "VES", 36.5, "c1") };
        let vendors = vec![Vendor { id: "v1".into(), name: "Figma".into(), ..Default::default() }];
        let cats = vec![Category { id: "c1".into(), name: "Software".into(), ..Default::default() }];
        let rows = expenses_csv(&[&e], &vendors, &cats);
        assert_eq!(rows[0][8], "En USD");
        assert_eq!(rows[1], vec!["2026-12-01", "Gasto a", "Figma", "Software", "Zelle", "VES", "3650", "36.5", "100", "Sí", ""]);
    }
}
