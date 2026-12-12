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
    pub reach: f64,
    pub clicks: f64,
    pub leads: f64,
    /// Lo que costó cada clic.
    pub cpc: Option<f64>,
    /// Qué parte de los que lo vieron tocó, de 0 a 1.
    pub ctr: Option<f64>,
}

pub fn ad_totals(ads: &[CampaignAd]) -> AdTotals {
    let sum = |f: fn(&CampaignAd) -> f64| round2(ads.iter().map(f).sum());
    let (spent, reach, clicks) = (sum(|a| a.spent), sum(|a| a.reach), sum(|a| a.clicks));
    AdTotals {
        active: ads.iter().filter(|a| a.status == "active").count(),
        budget: sum(|a| a.budget),
        spent,
        reach,
        clicks,
        leads: sum(|a| a.leads),
        cpc: (clicks > 0.0 && spent > 0.0).then(|| spent / clicks),
        ctr: (reach > 0.0).then(|| clicks / reach),
    }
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
    if c.budget > 0.0 && c.spent > c.budget {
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
}
