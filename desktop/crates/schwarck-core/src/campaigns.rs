//! Lo que sabe una campaña además de sus cifras (`marketing::campaign_stats`): qué tipo de
//! resultado busca, a qué página lleva, los anuncios que tiene dentro, las publicaciones que se
//! quedaron fuera, si va al día entre su inicio y su final y qué le falta.

use crate::finance::round2;
use crate::marketing::{by_date, has_metrics, plan_rows};
use crate::models::{Brand, Campaign, CampaignAd, Post, add_days_iso, gen_crm_id, short_date_es};

/// Los objetivos, con los nombres de Meta: (clave, nombre, para qué sirve).
pub const OBJECTIVES: [(&str, &str, &str); 6] = [
    ("awareness", "Reconocimiento", "Que te conozca más gente"),
    ("traffic", "Tráfico", "Que entren a tu página"),
    ("engagement", "Interacción", "Que comenten, guarden y escriban"),
    ("leads", "Clientes potenciales", "Que dejen sus datos o pidan precio"),
    ("app", "Promoción de la app", "Que la instalen y la usen"),
    ("sales", "Ventas", "Que compren o contraten"),
];

/// El nombre del objetivo; vacío si no tiene.
pub fn objective_label(k: &str) -> &'static str {
    OBJECTIVES.iter().find(|(key, ..)| *key == k).map(|(_, l, _)| *l).unwrap_or("")
}

/// Plataformas de campaña para su distintivo: (clave, nombre).
pub const PLATFORMS: [(&str, &str); 6] = [
    ("meta", "Meta Ads"),
    ("google", "Google Ads"),
    ("tiktok", "TikTok Ads"),
    ("linkedin", "LinkedIn Ads"),
    ("organic", "Orgánica"),
    ("other", "Otra"),
];

pub fn platform_label(k: &str) -> &'static str {
    PLATFORMS.iter().find(|(key, _)| *key == k).map(|(_, l)| *l).unwrap_or("")
}

/// Plataforma efectiva: la elegida o `meta` si la campaña trae datos de Meta o anuncios de IG/FB.
pub fn inferred_platform(c: &Campaign) -> &str {
    if !c.platform.is_empty() {
        return c.platform.as_str();
    }
    if !c.meta.is_empty()
        || !c.attribution.is_empty()
        || !c.delivery.is_empty()
        || c.ads.iter().any(|a| matches!(a.channel.as_str(), "instagram" | "facebook" | "meta"))
    {
        return "meta";
    }
    ""
}

/// Tipos de campaña para su distintivo: (clave, nombre).
pub const CAMPAIGN_KINDS: [(&str, &str); 6] = [
    ("paid", "De pago"),
    ("organic", "Orgánica"),
    ("mixed", "Mixta"),
    ("launch", "Lanzamiento"),
    ("evergreen", "Siempre activa"),
    ("testing", "Testing"),
];

pub fn campaign_kind_label(k: &str) -> &'static str {
    CAMPAIGN_KINDS.iter().find(|(key, _)| *key == k).map(|(_, l)| *l).unwrap_or("")
}

/// Tipo de presupuesto (como en el exportable de Meta Ads).
pub const BUDGET_TYPES: [(&str, &str); 2] = [("daily", "Diario"), ("lifetime", "Toda la campaña")];

pub fn budget_type_label(k: &str) -> &'static str {
    BUDGET_TYPES.iter().find(|(key, _)| *key == k).map(|(_, l)| *l).unwrap_or("")
}

/// Traduce el `Indicador de resultado` técnico de Meta Ads a español legible.
pub fn result_indicator_label(ind: &str) -> String {
    let raw = ind.trim();
    if raw.is_empty() {
        return "Resultados".into();
    }
    match raw.to_lowercase().as_str() {
        "actions:lead" | "lead" => "Formularios".into(),
        "actions:offsite_conversion.fb_pixel_lead" | "offsite_conversion.fb_pixel_lead" => "Registros web".into(),
        "profile_visit_view" | "ig_profile_visits" => "Visitas al perfil".into(),
        "actions:purchase" | "actions:offsite_conversion.fb_pixel_purchase" | "purchase" => "Compras".into(),
        "actions:landing_page_view" | "landing_page_view" => "Visitas a destino".into(),
        "actions:link_click" | "link_click" => "Clics en enlace".into(),
        "actions:onsite_conversion.messaging_conversation_started_7d" | "messaging_conversation_started_7d" => "Conversaciones".into(),
        "reach" => "Alcance".into(),
        _ => raw.to_string(),
    }
}

/// Cómo va un anuncio.
pub const AD_STATUS: [(&str, &str); 4] = [("draft", "Preparado"), ("active", "En circulación"), ("paused", "En pausa"), ("done", "Terminado")];

/* ── El enlace ──────────────────────────────────────────────────────────── */

/// La dirección tal como se guarda: con `https://` si no lo trae. `None` si no es una dirección web.
pub fn clean_link(v: &str) -> Option<String> {
    let v = v.trim();
    if v.is_empty() {
        return Some(String::new());
    }
    let lower = v.to_lowercase();
    let full = if lower.starts_with("https://") || lower.starts_with("http://") {
        v.to_string()
    } else if v.contains("://") || v.starts_with('/') {
        return None;
    } else {
        format!("https://{v}")
    };
    let host = full.split_once("://").map(|(_, r)| r).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("");
    // «javascript:…» y compañía acaban aquí: su «servidor» no tiene punto o lleva algo raro.
    let ok = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !full.contains(char::is_whitespace) && host.chars().all(|c| c.is_alphanumeric() || ".-:".contains(c));
    ok.then(|| full.chars().take(500).collect())
}

/// El enlace de la campaña: el suyo y, si no tiene, el de su marca.
pub fn link_of<'a>(c: &'a Campaign, brand: Option<&'a Brand>) -> &'a str {
    if c.url.is_empty() { brand.map(|b| b.link.as_str()).unwrap_or("") } else { &c.url }
}

/// «Lanzamiento de la app» → «lanzamiento-de-la-app».
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(60).collect()
}

/// El enlace con la marca de dónde viene la visita (`utm_source`, `utm_medium`, `utm_campaign`),
/// para que Analytics la apunte a esta campaña. Si ya trae las suyas, se deja como está.
pub fn tracked_link(url: &str, channel: &str, paid: bool, campaign: &str) -> String {
    if url.is_empty() || url.contains("utm_source=") {
        return url.to_string();
    }
    let (base, hash) = url.split_once('#').map(|(a, b)| (a, format!("#{b}"))).unwrap_or((url, String::new()));
    let name = Some(slug(campaign)).filter(|s| !s.is_empty()).unwrap_or_else(|| "campana".into());
    let sep = if base.contains('?') { if base.ends_with(['?', '&']) { "" } else { "&" } } else { "?" };
    format!("{base}{sep}utm_source={channel}&utm_medium={}&utm_campaign={name}{hash}", if paid { "paid" } else { "social" })
}

/* ── Cómo va ────────────────────────────────────────────────────────────── */

fn day(iso: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d").ok()
}

/// Si lo publicado va con el calendario de la campaña.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// Sin inicio y final no se puede decir.
    NoDates,
    /// Todavía no empieza: los días que faltan.
    Upcoming(i64),
    OnTrack,
    /// Las que ya deberían haber salido y no han salido.
    Behind(usize),
    /// Se acabó el tiempo y quedaron estas por publicar.
    Ended(usize),
    /// Todo publicado.
    Complete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// Por qué día va y cuántos dura.
    pub day: i64,
    pub days: i64,
    /// La parte del tiempo que ya pasó, de 0 a 1.
    pub time: Option<f32>,
    pub published: usize,
    /// Las piezas que lleva: las del plan o, si hay más, las que existen.
    pub goal: usize,
    pub pace: Pace,
}

pub fn progress(c: &Campaign, posts: &[Post], today: &str) -> Progress {
    let mine: Vec<&Post> = posts.iter().filter(|x| x.campaign_id == c.id).collect();
    let published = mine.iter().filter(|x| x.status == "publicado").count();
    let planned: usize = c.plan.formats.values().map(|n| *n as usize).sum();
    let goal = planned.max(mine.len());
    let span = day(&c.start).zip(day(&c.end)).filter(|(a, b)| b >= a).zip(day(today));
    let Some(((from, to), now)) = span else {
        return Progress { day: 0, days: 0, time: None, published, goal, pace: if goal > 0 && published >= goal { Pace::Complete } else { Pace::NoDates } };
    };
    let days = (to - from).num_days() + 1;
    let gone = (now - from).num_days().clamp(0, days);
    let time = gone as f32 / days as f32;
    let pace = if goal > 0 && published >= goal {
        Pace::Complete
    } else if now < from {
        Pace::Upcoming((from - now).num_days())
    } else if now > to {
        Pace::Ended(goal - published)
    } else {
        // Lo que tocaría a estas alturas si salieran repartidas por igual, sin contar hoy.
        match (time * goal as f32).floor() as usize {
            due if due > published => Pace::Behind(due - published),
            _ => Pace::OnTrack,
        }
    };
    Progress { day: (gone + 1).min(days), days, time: Some(time), published, goal, pace }
}

/// Dónde cae cada publicación en la línea de la campaña, de 0 a 1 (las de fuera, en el borde), y
/// si ya salió.
pub fn marks(c: &Campaign, posts: &[Post]) -> Vec<(f32, bool)> {
    let Some((from, to)) = day(&c.start).zip(day(&c.end)).filter(|(a, b)| b > a) else { return Vec::new() };
    let days = (to - from).num_days() as f32;
    let mut out: Vec<(f32, bool)> = posts
        .iter()
        .filter(|x| x.campaign_id == c.id)
        .filter_map(|x| day(&x.date).map(|d| (((d - from).num_days() as f32 / days).clamp(0.0, 1.0), x.status == "publicado")))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// La próxima publicación que sale.
pub fn next_post<'a>(c: &Campaign, posts: &'a [Post], today: &str) -> Option<&'a Post> {
    posts.iter().filter(|x| x.campaign_id == c.id && x.status != "publicado" && x.date.as_str() >= today).min_by(|a, b| by_date(a, b))
}

/* ── Lo que tiene dentro y lo que no ────────────────────────────────────── */

/// Las publicaciones de su marca que no están en ninguna campaña: primero las que caen en sus
/// fechas y, dentro de cada grupo, la más próxima a su inicio.
pub fn posts_outside<'a>(c: &Campaign, posts: &'a [Post]) -> Vec<&'a Post> {
    let inside = |x: &Post| !x.date.is_empty() && x.date >= c.start && (c.end.is_empty() || x.date <= c.end);
    let mut out: Vec<&Post> = posts.iter().filter(|x| x.campaign_id.is_empty() && (c.brand_id.is_empty() || x.brand_id == c.brand_id)).collect();
    out.sort_by(|a, b| inside(b).cmp(&inside(a)).then_with(|| if inside(a) { by_date(a, b) } else { by_date(b, a) }));
    out
}

/// Las publicaciones de la campaña que ningún anuncio promociona.
pub fn posts_without_ad<'a>(c: &Campaign, posts: &'a [Post]) -> Vec<&'a Post> {
    let mut out: Vec<&Post> = posts.iter().filter(|x| x.campaign_id == c.id && !c.ads.iter().any(|a| a.post_id == x.id)).collect();
    out.sort_by(|a, b| by_date(a, b));
    out
}

/* ── Los anuncios ───────────────────────────────────────────────────────── */

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdTotals {
    pub active: usize,
    pub budget: f64,
    pub spent: f64,
    pub impressions: f64,
    pub reach: f64,
    pub link_clicks: f64,
    pub clicks: f64,
    pub leads: f64,
    pub results: f64,
    pub landing_page_views: f64,
    pub purchases: f64,
    /// Lo que costó cada clic (en enlace si hay, si no total).
    pub cpc: Option<f64>,
    /// Qué parte de los que lo vieron tocó, de 0 a 1.
    pub ctr: Option<f64>,
    /// CTR en enlace sobre impresiones (si hay impresiones).
    pub ctr_link: Option<f64>,
    pub cost_per_result: Option<f64>,
    pub cost_per_lpv: Option<f64>,
    pub cpm: Option<f64>,
    pub frequency: Option<f64>,
}

pub fn ad_totals(ads: &[CampaignAd]) -> AdTotals {
    let sum = |f: fn(&CampaignAd) -> f64| round2(ads.iter().map(f).sum());
    let spent = sum(|a| a.spent);
    let impressions = sum(|a| a.impressions);
    let reach = sum(|a| a.reach);
    let link_clicks = sum(|a| a.link_clicks);
    let clicks = sum(|a| a.clicks);
    let leads = sum(|a| a.leads);
    let results = sum(|a| a.results.max(a.leads));
    let landing_page_views = sum(|a| a.landing_page_views);
    let purchases = sum(|a| a.purchases);
    let cpc_denom = if link_clicks > 0.0 { link_clicks } else { clicks };
    let ctr_denom = if impressions > 0.0 { impressions } else { reach };
    AdTotals {
        active: ads.iter().filter(|a| a.status == "active").count(),
        budget: sum(|a| a.budget),
        spent,
        impressions,
        reach,
        link_clicks,
        clicks,
        leads,
        results,
        landing_page_views,
        purchases,
        cpc: (cpc_denom > 0.0 && spent > 0.0).then(|| spent / cpc_denom),
        ctr: (ctr_denom > 0.0 && clicks > 0.0).then(|| clicks / ctr_denom),
        ctr_link: (impressions > 0.0 && link_clicks > 0.0).then(|| link_clicks / impressions),
        cost_per_result: (results > 0.0 && spent > 0.0).then(|| spent / results),
        cost_per_lpv: (landing_page_views > 0.0 && spent > 0.0).then(|| spent / landing_page_views),
        cpm: (impressions > 0.0 && spent > 0.0).then(|| spent * 1000.0 / impressions),
        frequency: (reach > 0.0 && impressions > 0.0).then(|| impressions / reach),
    }
}

/// Métricas efectivas de una campaña combinando `c.meta` (informe de Meta) y `c.ads`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectiveMetrics {
    pub has_paid_data: bool,
    pub spent: f64,
    pub impressions: f64,
    pub reach: f64,
    pub results: f64,
    pub result_indicator: String,
    pub cost_per_result: Option<f64>,
    pub link_clicks: f64,
    pub clicks: f64,
    pub cpc: Option<f64>,
    pub cost_per_lpv: Option<f64>,
    pub landing_page_views: f64,
    pub purchases: f64,
    pub ctr_link: Option<f64>,
    pub ctr_all: Option<f64>,
    pub cpm: Option<f64>,
    pub frequency: Option<f64>,
}

pub fn effective_metrics(c: &Campaign) -> EffectiveMetrics {
    let ads = ad_totals(&c.ads);
    let m = &c.meta;
    let spent = round2(c.spent.max(ads.spent));
    let impressions = m.impressions.max(ads.impressions);
    let reach = m.reach.max(ads.reach);
    let results = m.results.max(ads.results);
    let link_clicks = m.link_clicks.max(ads.link_clicks);
    let clicks = m.clicks.max(ads.clicks).max(link_clicks);
    let purchases = m.purchases.max(ads.purchases);
    let cost_per_result = if m.cost_per_result > 0.0 {
        Some(m.cost_per_result)
    } else if results > 0.0 && spent > 0.0 {
        Some(spent / results)
    } else {
        None
    };
    let cpc = if m.cpc > 0.0 {
        Some(m.cpc)
    } else if link_clicks > 0.0 && spent > 0.0 {
        Some(spent / link_clicks)
    } else if clicks > 0.0 && spent > 0.0 {
        Some(spent / clicks)
    } else {
        None
    };
    let cost_per_lpv = if m.cost_per_lpv > 0.0 {
        Some(m.cost_per_lpv)
    } else if m.landing_page_views.max(ads.landing_page_views) > 0.0 && spent > 0.0 {
        Some(spent / m.landing_page_views.max(ads.landing_page_views))
    } else {
        None
    };
    let landing_page_views = if m.landing_page_views.max(ads.landing_page_views) > 0.0 {
        m.landing_page_views.max(ads.landing_page_views)
    } else if let Some(clpv) = cost_per_lpv.filter(|v| *v > 0.0 && spent > 0.0) {
        (spent / clpv).round()
    } else {
        0.0
    };
    let result_indicator = if !m.result_indicator.is_empty() {
        m.result_indicator.clone()
    } else {
        c.ads.iter().find_map(|a| (!a.result_indicator.is_empty()).then(|| a.result_indicator.clone())).unwrap_or_default()
    };
    let has_paid_data = spent > 0.0 || impressions > 0.0 || reach > 0.0 || results > 0.0 || clicks > 0.0 || !c.ads.is_empty() || inferred_platform(c) == "meta";
    EffectiveMetrics {
        has_paid_data,
        spent,
        impressions,
        reach,
        results,
        result_indicator,
        cost_per_result,
        link_clicks,
        clicks,
        cpc,
        cost_per_lpv,
        landing_page_views,
        purchases,
        ctr_link: (impressions > 0.0 && link_clicks > 0.0).then(|| link_clicks / impressions),
        ctr_all: (impressions > 0.0 && clicks > 0.0).then(|| clicks / impressions),
        cpm: (impressions > 0.0 && spent > 0.0).then(|| spent * 1000.0 / impressions),
        frequency: (reach > 0.0 && impressions > 0.0).then(|| impressions / reach),
    }
}

/* ── Importación de exportables de Meta Ads (CSV) ───────────────────────── */

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetaReportRow {
    pub report_start: String,
    pub report_end: String,
    pub campaign_name: String,
    pub ad_name: String,
    pub delivery: String,
    pub results: f64,
    pub result_indicator: String,
    pub cost_per_result: f64,
    pub budget: f64,
    pub budget_type: String,
    pub spent: f64,
    pub currency: String,
    pub impressions: f64,
    pub reach: f64,
    pub link_clicks: f64,
    pub clicks: f64,
    pub cpc: f64,
    pub cost_per_lpv: f64,
    pub landing_page_views: f64,
    pub purchases: f64,
    pub end_date: String,
    pub attribution: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetaImportSummary {
    pub updated_campaigns: usize,
    pub created_campaigns: usize,
    pub updated_ads: usize,
    pub skipped_rows: usize,
}

fn parse_csv_lines(raw: &str) -> Vec<Vec<String>> {
    let src = raw.trim_start_matches('\u{feff}');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|c| !c.trim().is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|c| !c.trim().is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(ch),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|c| !c.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn norm_header(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace(['á', 'à', 'ä', 'â'], "a")
        .replace(['é', 'è', 'ë', 'ê'], "e")
        .replace(['í', 'ì', 'ï', 'î'], "i")
        .replace(['ó', 'ò', 'ö', 'ô'], "o")
        .replace(['ú', 'ù', 'ü', 'û'], "u")
        .replace('ñ', "n")
}

fn extract_currency_code(header: &str) -> Option<String> {
    let start = header.rfind('(')?;
    let end = header[start..].find(')')?;
    let code = header[start + 1..start + end].trim().to_uppercase();
    (code.len() == 3 && code.chars().all(|c| c.is_ascii_uppercase())).then_some(code)
}

fn parse_meta_num(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() || t == "-" || t == "—" {
        return 0.0;
    }
    if let Ok(v) = t.parse::<f64>() {
        return if v.is_finite() { v } else { 0.0 };
    }
    // Soporta formato europeo con coma decimal («3,22» o «1.234,56»).
    let cleaned = if t.contains(',') && !t.contains('.') {
        t.replace(',', ".")
    } else if t.contains('.') && t.contains(',') {
        t.replace('.', "").replace(',', ".")
    } else {
        t.to_string()
    };
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn norm_budget_type(s: &str) -> String {
    let t = norm_header(s);
    if t.contains("diario") || t.contains("daily") {
        "daily".into()
    } else if t.contains("toda") || t.contains("total") || t.contains("lifetime") || t.contains("conjunto") {
        "lifetime".into()
    } else {
        String::new()
    }
}

fn norm_delivery(s: &str) -> String {
    match norm_header(s).as_str() {
        "active" | "activa" | "activo" | "en circulacion" => "active".into(),
        "inactive" | "inactiva" | "inactivo" | "paused" | "pausada" | "en pausa" => "paused".into(),
        "completed" | "completada" | "terminada" | "archived" => "done".into(),
        _ => String::new(),
    }
}

/// Parsea un archivo CSV exportado desde Meta Ads Manager (español o inglés, por campaña o por anuncio).
pub fn parse_meta_csv(raw: &str) -> Result<Vec<MetaReportRow>, String> {
    let rows = parse_csv_lines(raw);
    if rows.len() < 2 {
        return Err("El archivo CSV no tiene suficientes filas.".into());
    }
    let headers = &rows[0];
    let norm_h: Vec<String> = headers.iter().map(|h| norm_header(h)).collect();
    let find = |preds: &[&str]| -> Option<usize> {
        norm_h
            .iter()
            .position(|h| preds.iter().any(|p| h == p))
            .or_else(|| norm_h.iter().position(|h| preds.iter().any(|p| h.starts_with(p))))
    };
    let find_contains = |preds: &[&str]| -> Option<usize> {
        norm_h.iter().position(|h| preds.iter().any(|p| h.contains(p)))
    };

    let col_start = find(&["inicio del informe", "reporting starts"]);
    let col_end = find(&["fin del informe", "reporting ends"]);
    let col_camp = find(&["nombre de la campana", "campaign name"]);
    let col_ad = find(&["nombre del anuncio", "ad name"]);
    let col_delivery = find_contains(&["entrega de la campana", "entrega del anuncio", "campaign delivery", "ad delivery", "entrega"]);
    let col_results = find(&["resultados", "results"]);
    let col_indicator = find(&["indicador de resultado", "result indicator"]);
    let col_cpr = find_contains(&["coste por resultado", "costo por resultado", "cost per result"]);
    let col_budget = find(&["presupuesto del conjunto de anuncios", "presupuesto de la campana", "ad set budget", "campaign budget", "presupuesto"]);
    let col_budget_type = find_contains(&["tipo de presupuesto", "budget type"]);
    let col_spent = find_contains(&["importe gastado", "amount spent"]);
    let col_impr = find(&["impresiones", "impressions"]);
    let col_reach = find(&["alcance", "reach"]);
    let col_link_clicks = find(&["clics en el enlace", "link clicks"]);
    let col_clicks = find(&["clics (todos)", "clicks (all)"]);
    let col_cpc = find_contains(&["cpc (coste por clic en el enlace)", "cpc (costo por clic en el enlace)", "cpc (cost per link click)", "cpc"]);
    let col_clpv = find_contains(&["coste por visita a la pagina de destino", "costo por visita a la pagina de destino", "cost per landing page view"]);
    let col_lpv = find(&["visitas a la pagina de destino", "landing page views"]);
    let col_purchases = find(&["compras", "purchases"]);
    let col_ends = find(&["fin", "ends"]);
    let col_attr = find_contains(&["configuracion de atribucion", "attribution setting"]);

    if col_camp.is_none() && col_ad.is_none() {
        return Err("No se encontró la columna «Nombre de la campaña» ni «Nombre del anuncio» de Meta Ads.".into());
    }
    let currency = col_spent
        .and_then(|i| headers.get(i))
        .and_then(|h| extract_currency_code(h))
        .or_else(|| col_cpc.and_then(|i| headers.get(i)).and_then(|h| extract_currency_code(h)))
        .unwrap_or_else(|| "EUR".into());

    fn get<'a>(r: &'a [String], idx: Option<usize>) -> &'a str {
        idx.and_then(|i| r.get(i)).map(String::as_str).unwrap_or("").trim()
    }

    let mut out = Vec::new();
    for r in rows.iter().skip(1) {
        let campaign_name = get(r, col_camp).to_string();
        let ad_name = get(r, col_ad).to_string();
        // La fila de totales de Meta Ads deja vacío el nombre de campaña y anuncio.
        if campaign_name.is_empty() && ad_name.is_empty() {
            continue;
        }
        let raw_end = get(r, col_ends);
        let end_date = if day(raw_end).is_some() { raw_end.to_string() } else { String::new() };
        out.push(MetaReportRow {
            report_start: get(r, col_start).to_string(),
            report_end: get(r, col_end).to_string(),
            campaign_name,
            ad_name,
            delivery: get(r, col_delivery).to_lowercase(),
            results: parse_meta_num(get(r, col_results)),
            result_indicator: get(r, col_indicator).to_string(),
            cost_per_result: parse_meta_num(get(r, col_cpr)),
            budget: parse_meta_num(get(r, col_budget)),
            budget_type: norm_budget_type(get(r, col_budget_type)),
            spent: round2(parse_meta_num(get(r, col_spent))),
            currency: currency.clone(),
            impressions: parse_meta_num(get(r, col_impr)),
            reach: parse_meta_num(get(r, col_reach)),
            link_clicks: parse_meta_num(get(r, col_link_clicks)),
            clicks: parse_meta_num(get(r, col_clicks)),
            cpc: parse_meta_num(get(r, col_cpc)),
            cost_per_lpv: parse_meta_num(get(r, col_clpv)),
            landing_page_views: parse_meta_num(get(r, col_lpv)),
            purchases: parse_meta_num(get(r, col_purchases)),
            end_date,
            attribution: get(r, col_attr).to_string(),
        });
    }
    if out.is_empty() {
        return Err("El archivo CSV no contiene filas de campañas ni anuncios.".into());
    }
    Ok(out)
}

fn norm_name_key(s: &str) -> String {
    norm_header(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Aplica filas de un informe de Meta Ads a la lista de campañas (actualizando las que coinciden
/// por nombre y creando las nuevas si no existen). Devuelve las campañas modificadas/creadas.
pub fn apply_meta_report(
    existing: &[Campaign],
    rows: &[MetaReportRow],
    default_brand_id: &str,
    default_campaign_id: Option<&str>,
) -> (Vec<Campaign>, MetaImportSummary) {
    let mut touched: Vec<Campaign> = Vec::new();
    let mut summary = MetaImportSummary::default();

    let take_or_clone = |id: &str, touched: &mut Vec<Campaign>| -> Option<usize> {
        if let Some(i) = touched.iter().position(|c| c.id == id) {
            return Some(i);
        }
        let found = existing.iter().find(|c| c.id == id)?.clone();
        touched.push(found);
        Some(touched.len() - 1)
    };

    for row in rows {
        // Caso 1: fila de anuncio dentro de una campaña concreta (o encontrada por nombre de campaña).
        if !row.ad_name.is_empty() {
            let target_id = if !row.campaign_name.is_empty() {
                let key = norm_name_key(&row.campaign_name);
                existing.iter().find(|c| norm_name_key(&c.name) == key).map(|c| c.id.clone()).or_else(|| default_campaign_id.map(str::to_string))
            } else {
                default_campaign_id.map(str::to_string)
            };
            let Some(cid) = target_id else {
                summary.skipped_rows += 1;
                continue;
            };
            let Some(idx) = take_or_clone(&cid, &mut touched) else {
                summary.skipped_rows += 1;
                continue;
            };
            let c = &mut touched[idx];
            if c.platform.is_empty() {
                c.platform = "meta".into();
            }
            if c.campaign_type.is_empty() {
                c.campaign_type = "paid".into();
            }
            if !row.currency.is_empty() {
                c.currency = row.currency.clone();
            }
            if !row.report_start.is_empty() {
                c.report_start = row.report_start.clone();
            }
            if !row.report_end.is_empty() {
                c.report_end = row.report_end.clone();
            }
            let ad_key = norm_name_key(&row.ad_name);
            let st = match norm_delivery(&row.delivery).as_str() {
                "active" => "active",
                "paused" => "paused",
                "done" => "done",
                _ => "active",
            };
            let existing_ad = c.ads.iter_mut().find(|a| norm_name_key(&a.name) == ad_key);
            let ad = match existing_ad {
                Some(a) => a,
                None => {
                    c.ads.push(CampaignAd { id: gen_crm_id("ad"), name: row.ad_name.clone(), channel: "instagram".into(), ..Default::default() });
                    c.ads.last_mut().unwrap()
                }
            };
            ad.status = st.into();
            if row.budget > 0.0 {
                ad.budget = row.budget;
            }
            if !row.budget_type.is_empty() {
                ad.budget_type = row.budget_type.clone();
            }
            if row.spent > 0.0 || ad.spent == 0.0 {
                ad.spent = row.spent;
            }
            if row.impressions > 0.0 {
                ad.impressions = row.impressions;
            }
            if row.reach > 0.0 {
                ad.reach = row.reach;
            }
            if row.link_clicks > 0.0 {
                ad.link_clicks = row.link_clicks;
            }
            if row.clicks > 0.0 {
                ad.clicks = row.clicks;
            }
            if row.results > 0.0 {
                ad.results = row.results;
                ad.leads = row.results;
            }
            if !row.result_indicator.is_empty() {
                ad.result_indicator = row.result_indicator.clone();
            }
            if row.cost_per_result > 0.0 {
                ad.cost_per_result = row.cost_per_result;
            }
            if row.cpc > 0.0 {
                ad.cpc = row.cpc;
            }
            if row.cost_per_lpv > 0.0 {
                ad.cost_per_lpv = row.cost_per_lpv;
            }
            if row.landing_page_views > 0.0 {
                ad.landing_page_views = row.landing_page_views;
            }
            if row.purchases > 0.0 {
                ad.purchases = row.purchases;
            }
            if !row.attribution.is_empty() {
                ad.attribution = row.attribution.clone();
            }
            settle_spent(c);
            summary.updated_ads += 1;
            continue;
        }

        // Caso 2: fila de campaña.
        let key = norm_name_key(&row.campaign_name);
        let matched = existing
            .iter()
            .find(|c| norm_name_key(&c.name) == key)
            .map(|c| c.id.clone());

        let idx = if let Some(cid) = matched {
            summary.updated_campaigns += 1;
            take_or_clone(&cid, &mut touched).unwrap()
        } else {
            let mut c = Campaign {
                id: gen_crm_id("cmp"),
                name: row.campaign_name.clone(),
                brand_id: default_brand_id.to_string(),
                status: "planned".into(),
                platform: "meta".into(),
                campaign_type: "paid".into(),
                currency: row.currency.clone(),
                color: crate::marketing::CAMPAIGN_COLORS[(existing.len() + touched.len()) % crate::marketing::CAMPAIGN_COLORS.len()].into(),
                ..Default::default()
            };
            if !row.report_start.is_empty() {
                c.start = row.report_start.clone();
            }
            touched.push(c);
            summary.created_campaigns += 1;
            touched.len() - 1
        };

        let c = &mut touched[idx];
        c.platform = "meta".into();
        if c.campaign_type.is_empty() {
            c.campaign_type = "paid".into();
        }
        if !row.currency.is_empty() {
            c.currency = row.currency.clone();
        }
        if row.budget > 0.0 {
            c.budget = row.budget;
        }
        if !row.budget_type.is_empty() {
            c.budget_type = row.budget_type.clone();
        }
        if !row.delivery.is_empty() {
            c.delivery = row.delivery.clone();
            let mapped = norm_delivery(&row.delivery);
            if !mapped.is_empty() && c.status != "done" {
                c.status = mapped;
            }
        }
        if !row.end_date.is_empty() {
            c.end = row.end_date.clone();
        }
        if !row.report_start.is_empty() {
            c.report_start = row.report_start.clone();
        }
        if !row.report_end.is_empty() {
            c.report_end = row.report_end.clone();
        }
        if !row.attribution.is_empty() {
            c.attribution = row.attribution.clone();
        }
        // Solo pisa métricas si la fila trae actividad en el periodo (evita borrar históricos con
        // filas de 0 € de campañas ya pausadas).
        let has_activity = row.spent > 0.0 || row.impressions > 0.0 || row.results > 0.0 || row.clicks > 0.0;
        if has_activity {
            if row.spent > c.spent || c.spent == 0.0 {
                c.spent = row.spent;
            }
            if row.impressions > c.meta.impressions || c.meta.impressions == 0.0 {
                c.meta.impressions = row.impressions;
            }
            if row.reach > c.meta.reach || c.meta.reach == 0.0 {
                c.meta.reach = row.reach;
            }
            if row.results > c.meta.results || c.meta.results == 0.0 {
                c.meta.results = row.results;
            }
            if !row.result_indicator.is_empty() {
                c.meta.result_indicator = row.result_indicator.clone();
            }
            if row.cost_per_result > 0.0 && (c.meta.cost_per_result == 0.0 || row.spent >= c.spent) {
                c.meta.cost_per_result = row.cost_per_result;
            }
            if row.link_clicks > c.meta.link_clicks || c.meta.link_clicks == 0.0 {
                c.meta.link_clicks = row.link_clicks;
            }
            if row.clicks > c.meta.clicks || c.meta.clicks == 0.0 {
                c.meta.clicks = row.clicks;
            }
            if row.cpc > 0.0 && (c.meta.cpc == 0.0 || row.spent >= c.spent) {
                c.meta.cpc = row.cpc;
            }
            if row.cost_per_lpv > 0.0 {
                c.meta.cost_per_lpv = row.cost_per_lpv;
            }
            if row.landing_page_views > c.meta.landing_page_views {
                c.meta.landing_page_views = row.landing_page_views;
            }
            if row.purchases > c.meta.purchases {
                c.meta.purchases = row.purchases;
            }
            settle_spent(c);
        }
    }

    (touched, summary)
}

/// Un anuncio nuevo: de esa publicación (con su nombre) o suelto, en la primera red del plan.
pub fn new_ad(c: &Campaign, post: Option<&Post>) -> CampaignAd {
    CampaignAd {
        id: gen_crm_id("ad"),
        name: post.map(|x| x.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Anuncio {}", c.ads.len() + 1)),
        post_id: post.map(|x| x.id.clone()).unwrap_or_default(),
        channel: c.plan.channels.first().cloned().unwrap_or_else(|| "instagram".into()),
        status: "draft".into(),
        ..Default::default()
    }
}

/// Guarda un anuncio (nuevo o cambiado) y pone al día lo gastado de la campaña: lo que sube o baja
/// el suyo sube o baja el total, que también cuenta lo que no son anuncios.
pub fn put_ad(c: &mut Campaign, ad: CampaignAd) {
    let before = c.ads.iter().find(|a| a.id == ad.id).map(|a| a.spent).unwrap_or(0.0);
    c.spent = (c.spent - before + ad.spent).max(0.0);
    match c.ads.iter_mut().find(|a| a.id == ad.id) {
        Some(a) => *a = ad,
        None => c.ads.push(ad),
    }
    settle_spent(c);
}

pub fn remove_ad(c: &mut Campaign, id: &str) {
    if let Some(i) = c.ads.iter().position(|a| a.id == id) {
        c.spent = (c.spent - c.ads.remove(i).spent).max(0.0);
        settle_spent(c);
    }
}

/// Lo gastado nunca es menos que lo de sus anuncios.
pub fn settle_spent(c: &mut Campaign) {
    c.spent = round2(c.spent.max(c.ads.iter().map(|a| a.spent).sum()));
}

/// Una campaña igual que empieza hoy, con la misma duración, planificada y sin gasto ni resultados.
/// Las publicaciones no se copian: el plan dice cuántas hacen falta.
pub fn duplicate(c: &Campaign, today: &str) -> Campaign {
    let mut n = c.clone();
    n.id = gen_crm_id("cmp");
    n.name = if c.name.is_empty() { String::new() } else { format!("{} (copia)", c.name) };
    n.status = "planned".into();
    n.start = today.into();
    n.end = match day(&c.start).zip(day(&c.end)).filter(|(a, b)| b >= a) {
        Some((a, b)) => add_days_iso(today, (b - a).num_days()),
        None => String::new(),
    };
    n.spent = 0.0;
    for a in &mut n.ads {
        *a = CampaignAd { id: gen_crm_id("ad"), name: a.name.clone(), channel: a.channel.clone(), status: "draft".into(), url: a.url.clone(), budget: a.budget, ..Default::default() };
    }
    n
}

/* ── Qué le falta ───────────────────────────────────────────────────────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapKind {
    Objective,
    Dates,
    Link,
    Pieces,
    Late,
    Undated,
    Outside,
    AdLink,
    Budget,
    Metrics,
}

/// Algo que le falta a la campaña. `warn`: conviene mirarlo ya.
#[derive(Debug, Clone, PartialEq)]
pub struct Gap {
    pub kind: GapKind,
    pub text: String,
    pub warn: bool,
}

pub fn gaps(c: &Campaign, brand: Option<&Brand>, posts: &[Post], today: &str) -> Vec<Gap> {
    let mut out = Vec::new();
    let mut add = |kind, warn, text: String| out.push(Gap { kind, text, warn });
    let many = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    let mine: Vec<&Post> = posts.iter().filter(|x| x.campaign_id == c.id).collect();
    let done = c.status == "done";
    let has_link = !link_of(c, brand).is_empty();
    if !done {
        if c.objective.is_empty() {
            add(GapKind::Objective, false, "Elige qué tipo de resultado busca".into());
        }
        if c.start.is_empty() || c.end.is_empty() {
            add(GapKind::Dates, false, "Ponle inicio y final".into());
        }
        if !has_link {
            add(GapKind::Link, false, "Falta el enlace al que lleva".into());
        }
        let missing: usize = plan_rows(c, posts).0.iter().map(|r| (r.planned as usize).saturating_sub(r.actual)).sum();
        if missing > 0 {
            add(GapKind::Pieces, false, format!("{} del plan por crear", many(missing, "pieza", "piezas")));
        }
        let late = mine.iter().filter(|x| x.status != "publicado" && !x.date.is_empty() && x.date.as_str() < today).count();
        if late > 0 {
            add(GapKind::Late, true, format!("{} de fecha sin publicar", many(late, "publicación pasada", "publicaciones pasadas")));
        }
        let undated = mine.iter().filter(|x| x.date.is_empty()).count();
        if undated > 0 {
            add(GapKind::Undated, false, format!("{} sin fecha", many(undated, "publicación", "publicaciones")));
        }
        let outside = mine.iter().filter(|x| !x.date.is_empty() && ((!c.start.is_empty() && x.date < c.start) || (!c.end.is_empty() && x.date > c.end))).count();
        if outside > 0 {
            let when = if c.end.is_empty() { format!("antes del {}", short_date_es(&c.start)) } else { "fuera de sus fechas".into() };
            add(GapKind::Outside, false, format!("{} {when}", many(outside, "publicación", "publicaciones")));
        }
        let blind = c.ads.iter().filter(|a| a.status == "active" && a.url.is_empty()).count();
        if blind > 0 && !has_link {
            add(GapKind::AdLink, true, format!("{} sin enlace", many(blind, "anuncio en circulación", "anuncios en circulación")));
        }
    }
    if c.budget > 0.0 && c.budget_type != "daily" && c.spent > c.budget {
        add(GapKind::Budget, true, "Pasaste el presupuesto".into());
    }
    let blind = mine.iter().filter(|x| x.status == "publicado" && !has_metrics(x) && !x.date.is_empty() && x.date <= add_days_iso(today, -3)).count();
    if blind > 0 {
        add(GapKind::Metrics, false, format!("{} sin resultados apuntados", many(blind, "publicada", "publicadas")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marketing::campaign_stats;

    const TODAY: &str = "2026-12-12";

    fn post(id: &str, date: &str, status: &str) -> Post {
        Post { id: id.into(), date: date.into(), status: status.into(), brand_id: "b1".into(), campaign_id: "c1".into(), format: "reel".into(), ..Default::default() }
    }

    fn camp() -> Campaign {
        Campaign { id: "c1".into(), name: "Lanzamiento de la app".into(), brand_id: "b1".into(), status: "active".into(), start: "2026-12-03".into(), end: "2026-12-22".into(), ..Default::default() }
    }

    #[test]
    fn the_contract_with_the_phone_lists_the_same_keys() {
        let all: serde_json::Value = serde_json::from_str(include_str!("../../../../shared/sync-contract.json")).expect("contrato");
        let c = &all["campaigns"];
        assert_eq!(c["objectives"], serde_json::json!(OBJECTIVES.map(|(k, ..)| k)));
        assert_eq!(c["ad"]["status"], serde_json::json!(AD_STATUS.map(|(k, _)| k)));
        let full = CampaignAd { id: "a".into(), post_id: "p".into(), url: "u".into(), ..Default::default() };
        let mut keys: Vec<String> = serde_json::to_value(&full).unwrap().as_object().unwrap().keys().cloned().collect();
        let mut listed: Vec<String> = serde_json::from_value(c["ad"]["fields"].clone()).unwrap();
        keys.sort();
        listed.sort();
        assert_eq!(keys, listed);
    }

    #[test]
    fn links_are_web_addresses_and_carry_the_campaign() {
        assert_eq!(clean_link(" schwarck.com/app "), Some("https://schwarck.com/app".into()));
        assert_eq!(clean_link("http://wa.me/58412"), Some("http://wa.me/58412".into()));
        assert_eq!(clean_link(""), Some(String::new()));
        for bad in ["javascript:alert(1)", "file:///c:/x", "hola", "/app", "https://", "dos palabras.com", "https://user@evil.com"] {
            assert_eq!(clean_link(bad), None, "{bad}");
        }
        assert_eq!(slug("  ¡Año Nuevo, 50 %! "), "ano-nuevo-50");
        assert_eq!(tracked_link("https://a.co/x", "instagram", false, "Lanzamiento"), "https://a.co/x?utm_source=instagram&utm_medium=social&utm_campaign=lanzamiento");
        assert_eq!(tracked_link("https://a.co/x?p=1#top", "tiktok", true, ""), "https://a.co/x?p=1&utm_source=tiktok&utm_medium=paid&utm_campaign=campana#top");
        assert_eq!(tracked_link("https://a.co/?utm_source=x", "tiktok", true, "A"), "https://a.co/?utm_source=x");
        let b = Brand { link: "https://marca.co".into(), ..Default::default() };
        assert_eq!(link_of(&camp(), Some(&b)), "https://marca.co");
        assert_eq!(link_of(&Campaign { url: "https://suya.co".into(), ..camp() }, Some(&b)), "https://suya.co");
    }

    #[test]
    fn progress_compares_time_with_what_came_out() {
        // Día 10 de 20: a 8 piezas les tocaría llevar 3 (9 días completos, el 45 %).
        let mut c = camp();
        c.plan.formats.insert("reel".into(), 8);
        let posts = vec![post("a", "2026-12-04", "publicado"), post("b", "2026-12-20", "idea")];
        let p = progress(&c, &posts, TODAY);
        assert_eq!((p.day, p.days, p.published, p.goal), (10, 20, 1, 8));
        assert!((p.time.unwrap() - 0.45).abs() < 1e-6);
        assert_eq!(p.pace, Pace::Behind(2));
        assert_eq!(progress(&c, &posts, "2026-12-01").pace, Pace::Upcoming(2));
        assert_eq!(progress(&c, &posts, "2026-12-22").day, 20);
        assert_eq!(progress(&c, &posts, "2026-12-30").pace, Pace::Ended(7));
        c.plan.formats.clear();
        assert_eq!(progress(&c, &posts, TODAY).pace, Pace::OnTrack, "1 de 2 a mitad de camino");
        assert_eq!(progress(&c, &posts[..1], TODAY).pace, Pace::Complete);
        assert_eq!(progress(&Campaign { end: String::new(), ..c.clone() }, &posts, TODAY).pace, Pace::NoDates);
        // Sin ninguna pieza no hay atraso que contar.
        assert_eq!(progress(&c, &[], TODAY).pace, Pace::OnTrack);
        let m = marks(&c, &posts);
        assert_eq!(m.len(), 2);
        assert!(m[0].1 && !m[1].1 && m[0].0 < 0.06 && m[1].0 > 0.88);
        assert_eq!(next_post(&c, &posts, TODAY).map(|x| x.id.as_str()), Some("b"));
    }

    #[test]
    fn ads_keep_the_spending_of_the_campaign_up_to_date() {
        let mut c = Campaign { spent: 40.0, ..camp() };
        let x = post("a", "2026-12-04", "publicado");
        let mut ad = new_ad(&c, Some(&Post { title: "Tres gastos".into(), ..x.clone() }));
        assert_eq!((ad.name.as_str(), ad.post_id.as_str(), ad.channel.as_str()), ("Tres gastos", "a", "instagram"));
        ad.spent = 25.0;
        put_ad(&mut c, ad.clone());
        assert_eq!(c.spent, 65.0, "los 40 de antes no eran de anuncios");
        (ad.spent, ad.clicks, ad.reach) = (30.0, 60.0, 2000.0);
        put_ad(&mut c, ad.clone());
        assert_eq!((c.ads.len(), c.spent), (1, 70.0));
        let t = ad_totals(&c.ads);
        assert_eq!((t.cpc, t.ctr, t.active), (Some(0.5), Some(0.03), 0));
        assert!(posts_without_ad(&c, &[x]).is_empty());
        // Escribir a mano menos de lo que llevan los anuncios no cuadra: se queda en lo suyo.
        c.spent = 10.0;
        settle_spent(&mut c);
        assert_eq!(c.spent, 30.0);
        remove_ad(&mut c, &ad.id);
        assert_eq!((c.ads.len(), c.spent), (0, 0.0));
        assert_eq!(campaign_stats(&c, &[], &[]).spent, 0.0);
        // Y sobrevive a guardarse y leerse, con lo que traiga de más.
        let raw = serde_json::json!({ "id": "c1", "ads": [{ "id": "x", "name": "A", "spent": "12.5", "metaId": "238" }] });
        let back: Campaign = serde_json::from_value(raw).unwrap();
        assert_eq!(back.ads[0].spent, 12.5);
        assert_eq!(serde_json::to_value(&back).unwrap()["ads"][0]["metaId"], "238");
        assert!(serde_json::to_value(camp()).unwrap().get("ads").is_none(), "lo vacío no viaja");
    }

    #[test]
    fn a_copy_starts_clean_and_lasts_the_same() {
        let mut c = Campaign { spent: 90.0, budget: 100.0, url: "https://a.co".into(), ..camp() };
        c.ads.push(CampaignAd { id: "x".into(), name: "A".into(), post_id: "p".into(), status: "active".into(), budget: 50.0, spent: 90.0, clicks: 4.0, ..Default::default() });
        let n = duplicate(&c, TODAY);
        assert_ne!(n.id, c.id);
        assert_eq!((n.start.as_str(), n.end.as_str(), n.status.as_str(), n.spent), (TODAY, "2026-12-31", "planned", 0.0));
        let a = &n.ads[0];
        assert_eq!((a.status.as_str(), a.post_id.as_str(), a.spent, a.budget, a.clicks), ("draft", "", 0.0, 50.0, 0.0));
        assert_eq!(n.name, "Lanzamiento de la app (copia)");
    }

    #[test]
    fn outside_posts_are_of_its_brand_and_the_closest_first() {
        let free = |id: &str, date: &str| Post { campaign_id: String::new(), ..post(id, date, "idea") };
        let mut other = free("otra", "2026-12-10");
        other.brand_id = "b2".into();
        let posts = vec![free("vieja", "2026-10-01"), free("dentro2", "2026-12-15"), post("suya", "2026-12-10", "idea"), free("dentro1", "2026-12-05"), other, free("reciente", "2026-11-20")];
        let ids: Vec<&str> = posts_outside(&camp(), &posts).iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["dentro1", "dentro2", "reciente", "vieja"]);
    }

    #[test]
    fn gaps_say_what_is_missing_and_stop_when_it_is_done() {
        let mut c = camp();
        c.plan.formats.insert("reel".into(), 5);
        c.ads.push(CampaignAd { id: "x".into(), status: "active".into(), ..Default::default() });
        let posts = vec![post("a", "2026-12-04", "publicado"), post("b", "2026-12-09", "idea"), post("c", "", "idea"), post("d", "2027-01-09", "idea")];
        let g = gaps(&c, None, &posts, TODAY);
        let kinds: Vec<GapKind> = g.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, [GapKind::Objective, GapKind::Link, GapKind::Pieces, GapKind::Late, GapKind::Undated, GapKind::Outside, GapKind::AdLink, GapKind::Metrics]);
        assert_eq!(g[2].text, "1 pieza del plan por crear");
        assert!(g[3].warn && !g[0].warn);
        // El enlace de la marca vale: ni a la campaña ni al anuncio les falta.
        let b = Brand { link: "https://marca.co".into(), ..Default::default() };
        c.objective = "app".into();
        let kinds: Vec<GapKind> = gaps(&c, Some(&b), &posts, TODAY).iter().map(|x| x.kind).collect();
        assert!(!kinds.contains(&GapKind::Link) && !kinds.contains(&GapKind::AdLink) && !kinds.contains(&GapKind::Objective));
        c.status = "done".into();
        (c.budget, c.spent) = (50.0, 60.0);
        let kinds: Vec<GapKind> = gaps(&c, None, &posts, TODAY).iter().map(|x| x.kind).collect();
        assert_eq!(kinds, [GapKind::Budget, GapKind::Metrics]);
        assert_eq!(objective_label("sales"), "Ventas");
        assert_eq!(objective_label("otro"), "");
    }

    #[test]
    fn meta_csv_parser_reads_real_spanish_export_and_updates_campaigns() {
        let csv = "\u{feff}\"Inicio del informe\",\"Fin del informe\",\"Nombre de la campaña\",\"Entrega de la campaña\",Resultados,\"Indicador de resultado\",\"Coste por resultados\",\"Presupuesto del conjunto de anuncios\",\"Tipo de presupuesto del conjunto de anuncios\",\"Importe gastado (EUR)\",Impresiones,Alcance,\"Clics en el enlace\",\"Clics (todos)\",\"CPC (Coste por clic en el enlace) (EUR)\",\"Coste por visita a la página de destino (EUR)\",Fin,\"Configuración de atribución\",\"Resultados (iniciales)\",\"Indicador de resultados (inicial)\"\n\
2026-11-16,2026-12-15,,0,,,,0,0,282.04,32679,15592,,4019,,,,\"Configuración de atribución múltiple\",,\n\
2026-11-16,2026-12-15,\"TUF - REINICIA TU PESO - Formularios\",inactive,363,actions:lead,0.59239669,15,Diario,215.04,29300,13318,3587,3922,0.05995,3.308308,\"En curso\",\"7 días después del clic o 1 día después de la visualización\",,\n\
2026-11-16,2026-12-15,\"DIRECTO 8 ENE 2027 - Registro web\",active,13,actions:offsite_conversion.fb_pixel_lead,4.90615385,200,\"Toda la campaña\",63.78,2459,1619,43,65,1.483256,2.057419,2027-01-08,\"7 días después del clic o 1 día después de la visualización\",,\n\
2026-11-16,2026-12-15,\"SEGUIDORES - Visitas perfil IG - 3,30 €/día\",active,28,profile_visit_view,0.115,3.3,Diario,3.22,920,915,31,32,0.103871,,\"En curso\",\"1 día después del clic\",,\n";

        let rows = parse_meta_csv(csv).expect("csv válido");
        assert_eq!(rows.len(), 3, "salta la fila de totales sin nombre");
        assert_eq!(rows[0].currency, "EUR");
        assert_eq!(rows[0].budget_type, "daily");
        assert_eq!(rows[1].campaign_name, "DIRECTO 8 ENE 2027 - Registro web");
        assert_eq!(rows[1].budget_type, "lifetime");
        assert_eq!(rows[1].end_date, "2027-01-08");
        assert_eq!(rows[1].spent, 63.78);
        assert_eq!(rows[1].results, 13.0);
        assert_eq!(rows[1].link_clicks, 43.0);
        assert_eq!(rows[1].clicks, 65.0);
        assert!((rows[1].cost_per_lpv - 2.057419).abs() < 1e-6);
        assert_eq!(result_indicator_label(&rows[1].result_indicator), "Registros web");
        assert_eq!(result_indicator_label(&rows[2].result_indicator), "Visitas al perfil");

        let existing = vec![Campaign {
            id: "c_dir".into(),
            name: "DIRECTO 8 ENE 2027 - Registro web".into(),
            brand_id: "b1".into(),
            status: "active".into(),
            ..Default::default()
        }];
        let (touched, sum) = apply_meta_report(&existing, &rows, "b1", None);
        assert_eq!((sum.updated_campaigns, sum.created_campaigns), (1, 2));
        let dir = touched.iter().find(|c| c.id == "c_dir").unwrap();
        assert_eq!(dir.platform, "meta");
        assert_eq!(dir.spent, 63.78);
        let eff = effective_metrics(dir);
        assert_eq!((eff.impressions, eff.reach, eff.results, eff.link_clicks, eff.clicks), (2459.0, 1619.0, 13.0, 43.0, 65.0));
        assert!((eff.cost_per_result.unwrap() - 4.90615385).abs() < 1e-6);
        assert!((eff.cpc.unwrap() - 1.483256).abs() < 1e-6);
        assert!((eff.cost_per_lpv.unwrap() - 2.057419).abs() < 1e-6);
    }
}
