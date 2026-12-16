//! Marketing: marcas, publicaciones, campañas y plantillas de copy, con las reglas de
//! `src/negocio-contenido.js` y lo que cuentan `Marketing.jsx`, `Pieza.jsx` y `MarketingMas.jsx`
//! (el calendario, las copias, los resultados, el feed y las cifras de cada campaña).

use crate::dinero::{Range, change, period_range, within};
use crate::editor::num_text;
use crate::finance::round2;
use crate::models::{BASE_CURRENCY, Brand, BrandAsset, BrandColors, Campaign, Lead, Post, add_days_iso, date_text_es, gen_crm_id};
use regex::Regex;
use serde_json::Value;

/* ── Catálogos ─────────────────────────────────────────────────────────── */

/// `POST_STATUS` en su orden (`STATUS_ORDER`).
pub const POST_STATUS: [(&str, &str); 6] =
    [("idea", "Idea"), ("guion", "Guion"), ("diseno", "Diseño"), ("aprobado", "Aprobado"), ("programado", "Programado"), ("publicado", "Publicado")];

pub fn status_label(k: &str) -> &'static str {
    POST_STATUS.iter().find(|(x, _)| *x == k).map(|(_, l)| *l).unwrap_or("Idea")
}

pub fn status_index(k: &str) -> usize {
    POST_STATUS.iter().position(|(x, _)| *x == k).unwrap_or(0)
}

/// `ROLES`: clave, nombre, sigla y para qué sirve.
pub const ROLES: [(&str, &str, &str, &str); 4] = [
    ("tof", "Atracción", "TOF", "Llega a gente nueva: problemas comunes, tendencias, curiosidades."),
    ("mof", "Autoridad", "MOF", "Enseña y genera confianza: tutoriales, comparativas, procesos."),
    ("bof", "Conversión", "BOF", "Lleva a la acción: lanzamientos, ofertas, testimonios, llamadas a descargar."),
    ("com", "Comunidad", "COM", "Cuida a quien ya te sigue: preguntas, respuestas, detrás de cámaras."),
];

pub fn role(k: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    ROLES.iter().find(|r| r.0 == k)
}

/// `ROLE_HEX` de `Marketing.jsx`.
pub fn role_hex(k: &str) -> u32 {
    match k {
        "tof" => 0x00b8d4,
        "mof" => 0x8e5bd6,
        "bof" => 0x34c759,
        _ => 0xf97316,
    }
}

/// `FORMATS`.
pub const FORMATS: [(&str, &str); 5] = [("reel", "Reel"), ("carrusel", "Carrusel"), ("imagen", "Imagen"), ("historia", "Historia"), ("video", "Video largo")];

/// `FORMATS[k]?.[0] || k`.
pub fn format_label(k: &str) -> String {
    FORMATS.iter().find(|(x, _)| *x == k).map(|(_, l)| (*l).to_string()).unwrap_or_else(|| k.to_string())
}

pub const POST_CATEGORIES: [&str; 8] = ["Lanzamiento", "Producto", "Educativo", "Testimonio", "Detrás de cámaras", "Promoción", "Comunidad", "Tendencia"];
pub const COVER_COLORS: [&str; 8] = ["#1d2126", "#00b8d4", "#0071bc", "#1f9d46", "#8e5bd6", "#f97316", "#d9a406", "#e0352b"];

/// `METRICS`: los resultados que se apuntan de cada publicación.
pub const METRICS: [(&str, &str); 7] = [
    ("reach", "Alcance"),
    ("likes", "Me gusta"),
    ("comments", "Comentarios"),
    ("saves", "Guardados"),
    ("shares", "Compartidos"),
    ("clicks", "Clics en el enlace"),
    ("follows", "Seguidores nuevos"),
];

/// `CAMPAIGN_STATUS`.
pub const CAMPAIGN_STATUS: [(&str, &str); 4] = [("planned", "Planificada"), ("active", "En marcha"), ("paused", "En pausa"), ("done", "Terminada")];

pub fn campaign_status_label(k: &str) -> &'static str {
    CAMPAIGN_STATUS.iter().find(|(x, _)| *x == k).map(|(_, l)| *l).unwrap_or("Planificada")
}

pub const CAMPAIGN_COLORS: [&str; 8] = ["#00b8d4", "#0071bc", "#8e5bd6", "#1f9d46", "#f97316", "#d9a406", "#e0352b", "#1d2126"];

/// `TEMPLATES`: las plantillas de copy.
pub const TEMPLATES: [(&str, &str, &str); 3] = [("aida", "AIDA", "Atención, interés, deseo y acción"), ("pas", "PAS", "Problema, agitación y solución"), ("launch", "Lanzamiento", "Para anunciar algo nuevo")];

/// Los periodos de Marketing (a la derecha de las vistas): de una semana a todo.
pub const PERIODS: [(&str, &str); 5] = [("7d", "7 días"), ("30d", "30 días"), ("month", "Este mes"), ("year", "Este año"), ("all", "Todo")];

/// Las vistas de Marketing: el resumen (el hub con los widgets) y las seis de trabajo. Los copys
/// viven dentro del Calendario.
pub const VIEWS: [(&str, &str); 7] = [
    ("resumen", "Resumen"),
    ("calendario", "Calendario"),
    ("tablero", "Tablero"),
    ("campanas", "Campañas"),
    ("resultados", "Resultados"),
    ("feed", "Feed"),
    ("marcas", "Marcas"),
];

/// Un color `#rrggbb` como número (o el gris de siempre).
pub fn hex(c: &str) -> u32 {
    let t = c.trim().trim_start_matches('#');
    if t.len() == 6 { u32::from_str_radix(t, 16).unwrap_or(0x8a9096) } else { 0x8a9096 }
}

/* ── Marcas ────────────────────────────────────────────────────────────── */

fn asset(title: &str, url: &str, dark: &str, note: &str) -> BrandAsset {
    BrandAsset { id: gen_crm_id("ast"), title: title.into(), url: url.into(), dark_url: dark.into(), note: note.into(), ..Default::default() }
}

/// `DEFAULT_BRANDS`: las tres marcas del estudio, con sus capturas reales.
pub fn default_brands() -> Vec<Brand> {
    let cf = |slug: &str, title: &str| asset(title, &format!("/img/cerofiao/{slug}-540.webp"), &format!("/img/cerofiao/{slug}-dark-540.webp"), "Captura real de la app");
    let colors = |p: &str, s: &str, a: &str| BrandColors { primary: p.into(), secondary: s.into(), accent: a.into(), ..Default::default() };
    vec![
        Brand {
            name: "CeroFiao".into(),
            handle: "@cerofiao".into(),
            industry: "App de finanzas personales para Venezuela".into(),
            tone: "Claro, práctico y cercano. Habla de tú y sin tecnicismos. Cuenta en bolívares, dólares, euros y USDT con la tasa del día.".into(),
            fonts: "Inter (titulares 600, texto 400) · Anton para las cifras".into(),
            colors: colors("#1d2126", "#00b8d4", "#1f9d46"),
            guidelines: "Capturas reales de la app, en claro y en oscuro. Fondo de cielo (celeste a crema) y tarjetas azul nube. Cifras grandes y pocas palabras. Nada de fotos de banco ni promesas de dinero fácil.".into(),
            audience: "Venezolanos de 22 a 45 años que cobran o gastan en varias monedas y quieren saber cuánto tienen de verdad. Usan Android, viven pendientes de la tasa y desconfían de las apps que piden sus datos.".into(),
            pillars: "Tasas del día y conversión\nCuentas y presupuestos en varias monedas\nDeudas y metas de ahorro\nPrivacidad: tus datos se quedan en tu teléfono".into(),
            hashtags: "#CeroFiao #FinanzasPersonales #Venezuela #DólarBCV #USDT".into(),
            cta: "Descárgala gratis desde el enlace del perfil".into(),
            link: "https://schwarckdev.com/cerofiao/".into(),
            logo: "/img/cerofiao/icon.webp".into(),
            assets: [("home", "Inicio"), ("conversor", "Conversor"), ("cuentas", "Cuentas"), ("deudas", "Deudas"), ("escaner", "Escáner de precios"), ("ahorros", "Ahorros"), ("analiticas", "Analíticas"), ("historial", "Historial")]
                .iter()
                .map(|(s, t)| cf(s, t))
                .collect(),
            order: 0.0,
            ..Default::default()
        },
        Brand {
            name: "Schwarck Developer".into(),
            handle: "@schwarckdev".into(),
            industry: "Estudio de apps nativas para Android".into(),
            tone: "Directo y artesanal: cuenta cómo se hacen las cosas, sin humo ni jerga.".into(),
            fonts: "DM Sans (texto) · Inter".into(),
            colors: colors("#09090b", "#0284c7", "#5eead4"),
            guidelines: "Negro obsidiana y blanco, con el degradado cian del logo como único color. Mucho aire, capturas reales y el proceso de desarrollo.".into(),
            audience: "Personas y negocios que quieren una app propia bien hecha, y desarrolladores que siguen el proceso de un estudio pequeño.".into(),
            pillars: "Detrás de cámaras del desarrollo\nLas apps del estudio: CeroFiao y Lion Fitness\nDiseño y privacidad\nConsejos para quien quiere su app".into(),
            hashtags: "#SchwarckDev #Android #DesarrolloDeApps #Kotlin #IndieDev".into(),
            cta: "Conoce el estudio en schwarckdev.com".into(),
            link: "https://schwarckdev.com/".into(),
            logo: "/favicon.svg".into(),
            assets: vec![
                asset("Isotipo S", "/favicon.svg", "", "SVG del logo"),
                asset("Logotipo SD", "/img/schwarck-sd.svg", "", "SVG del logo"),
                asset("Imagen para compartir", "/img/og-schwarck.jpg", "", "1200 × 630"),
            ],
            order: 1.0,
            ..Default::default()
        },
        Brand {
            name: "Lion Fitness".into(),
            handle: "@lionfitness".into(),
            industry: "App de entrenamiento (en desarrollo)".into(),
            tone: "Enérgico y motivador, sin exagerar: progreso real, semana a semana.".into(),
            fonts: "Inter".into(),
            colors: colors("#111111", "#f59e0b", "#ef4444"),
            guidelines: "Todavía en desarrollo: enseña los avances de la app y suma gente a la lista de espera. Ajusta los colores cuando la marca esté cerrada.".into(),
            audience: "Gente que entrena en casa o en el gimnasio y quiere registrar su progreso sin complicarse.".into(),
            pillars: "Avances de la app\nRutinas y consejos\nConstancia y progreso\nComunidad".into(),
            hashtags: "#LionFitness #Entrenamiento #Gym #Fitness".into(),
            cta: "Apúntate para probarla antes que nadie".into(),
            link: "https://schwarckdev.com/lionfitness/".into(),
            logo: "/img/lionfitness/logo.webp".into(),
            assets: vec![asset("Logo", "/img/lionfitness/logo.webp", "", "")],
            order: 2.0,
            ..Default::default()
        },
    ]
}

/// Cómo se llama una marca recién creada, hasta que se le pone nombre.
pub const NEW_BRAND_NAME: &str = "Marca nueva";

/// «Marca nueva» de `Marcas`.
pub fn new_brand(count: usize) -> Brand {
    Brand {
        name: NEW_BRAND_NAME.into(),
        colors: BrandColors { primary: "#1d2126".into(), secondary: "#00b8d4".into(), accent: "#1f9d46".into(), ..Default::default() },
        cadence: 3.0,
        order: count as f64,
        ..Default::default()
    }
}

/// La ficha de una marca en texto, para pegarla en Claude o pasarla a quien diseña.
pub fn brand_brief(b: &Brand) -> String {
    let mut out = format!("Marca: {}", if b.name.is_empty() { "Sin nombre" } else { &b.name });
    if !b.handle.is_empty() {
        out.push_str(&format!(" ({})", b.handle));
    }
    let pillars = pillars_of(Some(b));
    let colors: Vec<String> = [("principal", &b.colors.primary), ("secundario", &b.colors.secondary), ("acento", &b.colors.accent)].iter().filter(|(_, c)| !c.is_empty()).map(|(k, c)| format!("{k} {c}")).collect();
    let rows: Vec<(&str, String)> = vec![
        ("A qué se dedica", b.industry.clone()),
        ("Tono de voz", b.tone.clone()),
        ("Público", b.audience.clone()),
        ("Pilares de contenido", if pillars.is_empty() { String::new() } else { format!("\n{}", pillars.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")) }),
        ("Cadencia", if b.cadence > 0.0 { format!("{} publicaciones por semana", crate::models::js_number(b.cadence)) } else { String::new() }),
        ("Llamada a la acción", b.cta.clone()),
        ("Enlace", b.link.clone()),
        ("Hashtags", b.hashtags.clone()),
        ("Grupos de hashtags", b.hashtag_sets.clone()),
        ("Colores", colors.join(", ")),
        ("Tipografía", b.fonts.clone()),
        ("Pautas de diseño", b.guidelines.clone()),
    ];
    for (label, v) in rows {
        let v = v.trim_end();
        if v.trim().is_empty() {
            continue;
        }
        if v.starts_with('\n') {
            out.push_str(&format!("\n{label}:{v}"));
        } else {
            out.push_str(&format!("\n{label}: {}", v.trim()));
        }
    }
    out
}

/// `brands()`: por orden y luego por nombre.
pub fn sorted_brands(list: &[Brand]) -> Vec<&Brand> {
    let mut v: Vec<&Brand> = list.iter().collect();
    v.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then_with(|| crate::models::locale_cmp_es(&a.name, &b.name)));
    v
}

/// `brandColor`: el secundario de la marca, o el gris.
pub fn brand_color(b: Option<&Brand>) -> String {
    b.map(|b| b.colors.secondary.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "#8a9096".into())
}

/// `pillarsOf`: los pilares, uno por línea.
pub fn pillars_of(b: Option<&Brand>) -> Vec<String> {
    b.map(|b| b.pillars.split('\n').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default()
}

/// `hashtagSets`: «Nombre: #uno #dos», uno por línea.
pub fn hashtag_sets(b: Option<&Brand>) -> Vec<(String, String)> {
    let re = Regex::new(r"^\s*([^:#]+?)\s*:\s*(.+)$").expect("regex");
    b.map(|b| {
        b.hashtag_sets
            .split('\n')
            .filter_map(|line| re.captures(line).map(|m| (m[1].to_string(), m[2].trim().to_string())))
            .filter(|(_, tags)| tags.contains('#'))
            .collect()
    })
    .unwrap_or_default()
}

/* ── Publicaciones ─────────────────────────────────────────────────────── */

/// `newPost`: en la marca pedida (o la primera), hoy a las 12:00, como reel de producto.
pub fn new_post(brands: &[Brand], brand_id: Option<&str>, date: Option<&str>, time: Option<&str>, campaign_id: Option<&str>, today: &str) -> Post {
    let sorted = sorted_brands(brands);
    let b = brand_id.and_then(|id| brands.iter().find(|b| b.id == id)).or_else(|| sorted.first().copied());
    Post {
        id: gen_crm_id("pst"),
        brand_id: b.map(|b| b.id.clone()).unwrap_or_default(),
        date: date.unwrap_or(today).to_string(),
        time: time.unwrap_or("12:00").to_string(),
        format: "reel".into(),
        category: "Producto".into(),
        role: "tof".into(),
        status: "idea".into(),
        color: COVER_COLORS[1].into(),
        hashtags: b.map(|b| b.hashtags.clone()).unwrap_or_default(),
        campaign_id: campaign_id.unwrap_or("").to_string(),
        ..Default::default()
    }
}

/// «Duplicar»: una semana después, como idea y sin resultados. Desde la pieza también sin enlace.
pub fn duplicate_post(p: &Post, clear_url: bool) -> Post {
    let mut d = p.clone();
    d.id = gen_crm_id("pst");
    if !d.date.is_empty() {
        d.date = add_days_iso(&d.date, 7);
    }
    d.status = "idea".into();
    d.metrics = serde_json::Map::new();
    if clear_url {
        d.url.clear();
    }
    d
}

/// `engagement`: me gusta, comentarios, guardados y compartidos sobre el alcance.
pub fn engagement(p: &Post) -> Option<f64> {
    let reach = p.metric("reach");
    let touches: f64 = ["likes", "comments", "saves", "shares"].iter().map(|k| p.metric(k)).sum();
    (reach != 0.0).then(|| touches / reach)
}

pub fn has_metrics(p: &Post) -> bool {
    METRICS.iter().any(|(k, _)| p.metric(k) > 0.0)
}

/// `pctText`: «12,5 %» o «—».
pub fn pct_text(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{} %", num_text(round2(x * 100.0))),
        None => "—".into(),
    }
}

/// `bigNum` (`es-VE`, sin decimales): «950», «12.345».
pub fn big_num(n: f64) -> String {
    let v = n.round() as i64;
    let digits = v.abs().to_string();
    let mut out = String::new();
    if digits.len() > 4 {
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push('.');
            }
            out.push(ch);
        }
    } else {
        out = digits;
    }
    if v < 0 { format!("-{out}") } else { out }
}

/// `leadsOf`: los leads que trajo una publicación.
pub fn leads_of<'a>(post: &Post, leads: &'a [Lead]) -> Vec<&'a Lead> {
    leads.iter().filter(|l| l.post_id == post.id).collect()
}

/// `igText`: el copy y, si no los lleva ya, los hashtags.
pub fn ig_text(p: &Post) -> String {
    let copy = p.copy_ig.trim();
    let tags = p.hashtags.trim();
    if !tags.is_empty() && !copy.contains(tags) { format!("{copy}\n\n{tags}").trim().to_string() } else { copy.to_string() }
}

const POINT: &str = "\u{1F449}";
const CHECK: &str = "\u{2705}";

/// `template(kind, post, brand)`: el esqueleto del copy (lo que va entre corchetes se reescribe).
pub fn template(kind: &str, post: &Post, brand: Option<&Brand>) -> String {
    let title = if post.title.is_empty() { "[tema]".to_string() } else { post.title.clone() };
    let name = brand.map(|b| b.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "la marca".into());
    let cta = brand.map(|b| b.cta.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "[llamada a la acción]".into());
    let lines: Vec<String> = match kind {
        "pas" => vec![
            title,
            String::new(),
            "[El problema, dicho como lo diría tu cliente.]".into(),
            String::new(),
            "[Lo que cuesta no resolverlo: tiempo, dinero, tranquilidad.]".into(),
            String::new(),
            format!("La solución: {name}. [Cómo lo resuelve, en una o dos frases.]"),
            String::new(),
            format!("{POINT} {cta}"),
        ],
        "launch" => {
            let when = date_text_es(&post.date);
            vec![
                format!("Nuevo en {name}: {title}"),
                String::new(),
                format!("{CHECK} [Lo primero que puedes hacer]"),
                format!("{CHECK} [Lo segundo]"),
                format!("{CHECK} [Lo tercero]"),
                String::new(),
                format!("Desde el {}.", if when.is_empty() { "[fecha]".to_string() } else { when }),
                format!("{POINT} {cta}"),
            ]
        }
        _ => vec![
            title,
            String::new(),
            "¿Te ha pasado que [el problema o la duda de tu público]?".into(),
            String::new(),
            format!("Con {name} [cómo lo resuelves, en una frase]."),
            String::new(),
            "Imagina [el resultado que quiere].".into(),
            String::new(),
            format!("{POINT} {cta}"),
        ],
    };
    lines.join("\n")
}

/// `toFacebook`: sin el bloque de hashtags, con el enlace en vez de «link en la bio» y, al final,
/// tres hashtags.
pub fn to_facebook(ig: &str, brand: Option<&Brand>) -> String {
    let tag_line = Regex::new(r"^\s*(#[\p{L}\p{N}_]+\s*)+$").expect("regex");
    let joined: Vec<&str> = ig.split('\n').filter(|l| !tag_line.is_match(l)).collect();
    let many = Regex::new(r"\n{3,}").expect("regex");
    let mut text = many.replace_all(&joined.join("\n"), "\n\n").trim().to_string();
    let link = brand.map(|b| b.link.clone()).unwrap_or_default();
    let bio = Regex::new(r"(?i)(?:el |en el )?(?:link|enlace) (?:en|de|del) (?:(?:la|mi|nuestra|el|nuestro) )?(?:bio|perfil)").expect("regex");
    text = bio.replace_all(&text, if link.is_empty() { "el enlace" } else { link.as_str() }).to_string();
    if !link.is_empty() && !text.contains(&link) {
        text.push_str(&format!("\n\n{link}"));
    }
    let tag = Regex::new(r"#[\p{L}\p{N}_]+").expect("regex");
    let mut tags: Vec<&str> = Vec::new();
    for m in tag.find_iter(ig) {
        if !tags.contains(&m.as_str()) {
            tags.push(m.as_str());
        }
    }
    let tags = tags.into_iter().take(3).collect::<Vec<_>>().join(" ");
    if tags.is_empty() { text } else { format!("{text}\n\n{tags}") }
}

/* ── Calendario y copias ──────────────────────────────────────────────── */

/// Los 42 días de la rejilla del mes (de lunes) y cuántas semanas se ven (5 o 6).
pub fn month_grid(ym: &str) -> (Vec<String>, usize) {
    let Ok(first) = chrono::NaiveDate::parse_from_str(&format!("{ym}-01"), "%Y-%m-%d") else { return (Vec::new(), 5) };
    use chrono::Datelike;
    let start = first - chrono::Duration::days(i64::from(first.weekday().num_days_from_monday()));
    let days: Vec<String> = (0..42).map(|i| (start + chrono::Duration::days(i)).format("%Y-%m-%d").to_string()).collect();
    let weeks = if days[35].get(..7) == Some(ym) { 6 } else { 5 };
    (days, weeks)
}

/// El mes `n` meses antes o después de `ym`.
pub fn shift_month(ym: &str, n: i32) -> String {
    let y: i32 = ym.get(..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let m: i32 = ym.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
    let t = y * 12 + (m - 1) + n;
    format!("{:04}-{:02}", t.div_euclid(12), t.rem_euclid(12) + 1)
}

/// `Copias`: `upcoming` (de hoy en adelante y sin publicar, por fecha), `missing` (sin copy de
/// Instagram, por fecha) o `all` (todas, la más reciente primero).
pub fn copies<'a>(posts: &[&'a Post], scope: &str, today: &str) -> Vec<&'a Post> {
    let when = |p: &Post| format!("{} {}", p.date, p.time);
    let mut list: Vec<&Post> = posts
        .iter()
        .copied()
        .filter(|p| match scope {
            "upcoming" => p.date.as_str() >= today && p.status != "publicado",
            "missing" => p.copy_ig.trim().is_empty(),
            _ => true,
        })
        .collect();
    if scope == "all" {
        list.sort_by_key(|p| std::cmp::Reverse(when(p)));
    } else {
        list.sort_by_key(|p| when(p));
    }
    list
}

/// `byDate`.
pub fn by_date(a: &Post, b: &Post) -> std::cmp::Ordering {
    format!("{} {}", a.date, a.time).cmp(&format!("{} {}", b.date, b.time))
}

/* ── Campañas ──────────────────────────────────────────────────────────── */

/// `campaigns()`: la que empieza más tarde primero, y por nombre.
pub fn sorted_campaigns(list: &[Campaign]) -> Vec<&Campaign> {
    let mut v: Vec<&Campaign> = list.iter().collect();
    v.sort_by(|a, b| b.start.cmp(&a.start).then_with(|| a.name.cmp(&b.name)));
    v
}

/// `newCampaign`: de la primera marca, planificada, de hoy a 30 días, con el color que toca.
pub fn new_campaign(brands: &[Brand], count: usize, today: &str) -> Campaign {
    Campaign {
        id: gen_crm_id("cmp"),
        brand_id: sorted_brands(brands).first().map(|b| b.id.clone()).unwrap_or_default(),
        status: "planned".into(),
        start: today.into(),
        end: add_days_iso(today, 30),
        currency: BASE_CURRENCY.into(),
        color: CAMPAIGN_COLORS[count % CAMPAIGN_COLORS.len()].into(),
        ..Default::default()
    }
}

/* ── El plan de una campaña ──────────────────────────────────────────────── */

/// Las redes que se pueden elegir para una campaña: (clave, nombre).
pub const CHANNELS: [(&str, &str); 6] = [("instagram", "Instagram"), ("tiktok", "TikTok"), ("facebook", "Facebook"), ("youtube", "YouTube"), ("linkedin", "LinkedIn"), ("whatsapp", "WhatsApp")];

/// Las semanas que dura una campaña (al menos una; sin fechas, ninguna).
pub fn campaign_weeks(c: &Campaign) -> usize {
    let (Ok(a), Ok(b)) = (chrono::NaiveDate::parse_from_str(&c.start, "%Y-%m-%d"), chrono::NaiveDate::parse_from_str(&c.end, "%Y-%m-%d")) else { return 0 };
    if b < a {
        return 0;
    }
    (((b - a).num_days() + 1) as usize).div_ceil(7).max(1)
}

/// Una fila del reparto: lo que se quiere y lo que ya hay en la campaña.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanRow {
    pub key: &'static str,
    pub label: &'static str,
    pub planned: u32,
    pub actual: usize,
}

/// El reparto por formato y por papel en el embudo de una campaña, frente a sus publicaciones.
pub fn plan_rows(c: &Campaign, posts: &[Post]) -> (Vec<PlanRow>, Vec<PlanRow>) {
    let mine: Vec<&Post> = posts.iter().filter(|p| p.campaign_id == c.id).collect();
    let formats = FORMATS.iter().map(|(k, l)| PlanRow { key: k, label: l, planned: c.plan.formats.get(*k).copied().unwrap_or(0), actual: mine.iter().filter(|p| p.format == *k).count() }).collect();
    let roles = ROLES.iter().map(|(k, l, ..)| PlanRow { key: k, label: l, planned: c.plan.roles.get(*k).copied().unwrap_or(0), actual: mine.iter().filter(|p| p.role == *k).count() }).collect();
    (formats, roles)
}

/// Cuántas publicaciones de la campaña caen en cada una de sus semanas (desde su inicio).
pub fn plan_weeks(c: &Campaign, posts: &[Post]) -> Vec<(String, usize)> {
    let n = campaign_weeks(c);
    (0..n)
        .map(|i| {
            let from = add_days_iso(&c.start, (i * 7) as i64);
            let to = add_days_iso(&from, 6);
            let count = posts.iter().filter(|p| p.campaign_id == c.id && p.date >= from && p.date <= to).count();
            (from, count)
        })
        .collect()
}

/// «Crear las que faltan»: una idea por cada pieza del reparto por formato que todavía no existe,
/// repartidas en días seguidos desde `max(hoy, inicio)` hasta el final, con su marca y su campaña.
/// El papel en el embudo se reparte con lo que falte de cada uno.
pub fn missing_posts(c: &Campaign, brands: &[Brand], posts: &[Post], today: &str) -> Vec<Post> {
    let (formats, roles) = plan_rows(c, posts);
    let mut wanted: Vec<&'static str> = Vec::new();
    for r in &formats {
        for _ in r.actual..r.planned as usize {
            wanted.push(r.key);
        }
    }
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut role_pool: Vec<&'static str> = Vec::new();
    for r in &roles {
        for _ in r.actual..r.planned as usize {
            role_pool.push(r.key);
        }
    }
    let start = if c.start.as_str() > today { c.start.clone() } else { today.to_string() };
    let end = if c.end.is_empty() || c.end < start { add_days_iso(&start, 27) } else { c.end.clone() };
    let span = chrono::NaiveDate::parse_from_str(&end, "%Y-%m-%d").ok().zip(chrono::NaiveDate::parse_from_str(&start, "%Y-%m-%d").ok()).map(|(e, s)| (e - s).num_days().max(0)).unwrap_or(0);
    let n = wanted.len() as i64;
    wanted
        .into_iter()
        .enumerate()
        .map(|(i, format)| {
            let day = add_days_iso(&start, if n <= 1 { 0 } else { span * i as i64 / (n - 1).max(1) });
            let mut post = new_post(brands, Some(&c.brand_id).filter(|b| !b.is_empty()).map(String::as_str), Some(&day), None, Some(&c.id), today);
            post.format = format.into();
            post.title = format!("{} · {}", if c.name.is_empty() { "Campaña" } else { &c.name }, format_label(format));
            if let Some(role) = role_pool.get(i) {
                post.role = (*role).into();
            }
            if !c.plan.message.is_empty() {
                post.notes = format!("Mensaje clave: {}", c.plan.message);
            }
            post
        })
        .collect()
}

/// `campaignStats`: publicaciones, leads, ventas y coste por lead.
pub struct CampaignStats<'a> {
    pub posts: Vec<&'a Post>,
    pub published: Vec<&'a Post>,
    pub leads: Vec<&'a Lead>,
    pub won: Vec<&'a Lead>,
    pub won_value: f64,
    pub spent: f64,
    pub cost: f64,
    pub reach: f64,
    pub cpl: Option<f64>,
    pub roi: Option<f64>,
    pub target: f64,
}

pub fn campaign_stats<'a>(c: &Campaign, posts: &'a [Post], leads: &'a [Lead]) -> CampaignStats<'a> {
    let posts: Vec<&Post> = posts.iter().filter(|p| p.campaign_id == c.id).collect();
    let published: Vec<&Post> = posts.iter().copied().filter(|p| p.status == "publicado").collect();
    let leads: Vec<&Lead> = leads.iter().filter(|l| l.campaign_id == c.id).collect();
    let won: Vec<&Lead> = leads.iter().copied().filter(|l| l.stage == "won").collect();
    let won_value = round2(won.iter().map(|l| if l.currency == c.currency || l.currency.is_empty() { l.value } else { 0.0 }).sum());
    let ads_spent: f64 = c.ads.iter().map(|a| a.spent).sum();
    let spent = round2(c.spent.max(ads_spent));
    let cost = if spent != 0.0 { spent } else { c.budget };
    let reach = published.iter().map(|p| p.metric("reach")).sum();
    let ads_results: f64 = c.ads.iter().map(|a| a.results.max(a.leads)).sum();
    let paid_results = c.meta.results.max(ads_results);
    let eff_results = (leads.len() as f64).max(paid_results);
    CampaignStats {
        cpl: if c.meta.cost_per_result > 0.0 && leads.is_empty() {
            Some(c.meta.cost_per_result)
        } else {
            (eff_results > 0.0 && cost != 0.0).then(|| cost / eff_results)
        },
        roi: (spent != 0.0 && (!won.is_empty() || c.status == "done")).then(|| (won_value - spent) / spent),
        target: c.leads_target,
        posts,
        published,
        leads,
        won,
        won_value,
        spent,
        cost,
        reach,
    }
}

/// «Retorno»: «+25 %», «-40 %» o «—».
pub fn roi_text(roi: Option<f64>) -> String {
    match roi {
        Some(r) => format!("{}{} %", if r >= 0.0 { "+" } else { "" }, (r * 100.0).round() as i64),
        None => "—".into(),
    }
}

/* ── Resultados ────────────────────────────────────────────────────────── */

/// Un papel o un formato en Resultados: publicaciones, interacción media y leads o alcance.
pub struct Slice {
    pub key: &'static str,
    pub posts: usize,
    pub eng: Option<f64>,
    pub leads: usize,
    pub reach: f64,
}

pub struct Results<'a> {
    pub published: Vec<&'a Post>,
    pub before: usize,
    pub reach: f64,
    pub reach_before: f64,
    pub follows: f64,
    pub measured: usize,
    pub avg_eng: Option<f64>,
    pub leads: usize,
    pub social: usize,
    pub won: usize,
    /// Las publicadas: primero las que trajeron leads, luego por interacción.
    pub ranked: Vec<(&'a Post, Option<f64>, usize)>,
    pub missing: usize,
    pub roles: Vec<Slice>,
    pub formats: Vec<Slice>,
    pub top: f64,
}

impl Results<'_> {
    pub fn delta_posts(&self) -> Option<f64> {
        change(self.published.len() as f64, self.before as f64)
    }
    pub fn delta_reach(&self) -> Option<f64> {
        change(self.reach, self.reach_before)
    }
}

fn avg_eng(list: &[&Post]) -> Option<f64> {
    let m: Vec<f64> = list.iter().filter_map(|p| engagement(p)).collect();
    (!m.is_empty()).then(|| m.iter().sum::<f64>() / m.len() as f64)
}

pub fn results<'a>(posts: &'a [Post], leads: &'a [Lead], brand: &str, period: &str, today: &str) -> Results<'a> {
    let r = period_range(period, today);
    let in_brand = |id: &str| brand == "all" || id == brand;
    let pick = |range: &Range| posts.iter().filter(|p| in_brand(&p.brand_id) && p.status == "publicado" && within(&p.date, range)).collect::<Vec<&Post>>();
    let published = pick(&r.range);
    let before = r.prev.as_ref().map(&pick).unwrap_or_default();
    let sum = |list: &[&Post], k: &str| list.iter().map(|p| p.metric(k)).sum::<f64>();
    let in_period: Vec<&Lead> = leads.iter().filter(|l| in_brand(&l.brand_id) && within(&l.created_on, &r.range)).collect();
    let leads_n = |p: &Post| leads.iter().filter(|l| l.post_id == p.id).count();
    let roles: Vec<Slice> = ROLES
        .iter()
        .map(|(k, ..)| {
            let list: Vec<&Post> = published.iter().copied().filter(|p| p.role == *k).collect();
            Slice { key: k, posts: list.len(), eng: avg_eng(&list), leads: list.iter().map(|p| leads_n(p)).sum(), reach: 0.0 }
        })
        .collect();
    let formats: Vec<Slice> = FORMATS
        .iter()
        .map(|(k, _)| {
            let list: Vec<&Post> = published.iter().copied().filter(|p| p.format == *k).collect();
            Slice { key: k, posts: list.len(), eng: avg_eng(&list), leads: 0, reach: sum(&list, "reach") }
        })
        .filter(|x| x.posts > 0)
        .collect();
    let mut ranked: Vec<(&Post, Option<f64>, usize)> = published.iter().map(|p| (*p, engagement(p), leads_n(p))).collect();
    ranked.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.unwrap_or(-1.0).partial_cmp(&a.1.unwrap_or(-1.0)).unwrap_or(std::cmp::Ordering::Equal)));
    let top = roles.iter().chain(formats.iter()).map(|x| x.eng.unwrap_or(0.0)).fold(0.0001_f64, f64::max);
    Results {
        before: before.len(),
        reach: sum(&published, "reach"),
        reach_before: sum(&before, "reach"),
        follows: sum(&published, "follows"),
        measured: published.iter().filter(|p| engagement(p).is_some()).count(),
        avg_eng: avg_eng(&published),
        leads: in_period.len(),
        social: in_period.iter().filter(|l| !l.post_id.is_empty() || matches!(l.source.as_str(), "instagram" | "facebook" | "tiktok")).count(),
        won: in_period.iter().filter(|l| l.stage == "won").count(),
        missing: published.iter().filter(|p| !has_metrics(p)).count(),
        ranked,
        roles,
        formats,
        top,
        published,
    }
}

/// Un tramo de la evolución de los resultados (una semana o un mes).
#[derive(Debug, Clone, PartialEq)]
pub struct Bucket {
    pub label: String,
    pub posts: usize,
    pub reach: f64,
    pub eng: Option<f64>,
}

/// La evolución de lo publicado en el periodo: por semanas (desde el lunes) si dura dos meses o
/// menos; si no, por meses. En «Todo» empieza en la primera publicada.
pub fn results_series(posts: &[Post], brand: &str, period: &str, today: &str) -> Vec<Bucket> {
    let in_brand = |id: &str| brand == "all" || id == brand;
    let published: Vec<&Post> = posts.iter().filter(|p| in_brand(&p.brand_id) && p.status == "publicado" && !p.date.is_empty()).collect();
    let mut r = period_range(period, today).range;
    if period == "all" {
        match published.iter().map(|p| p.date.as_str()).min() {
            Some(first) => r.from = first.to_string(),
            None => return Vec::new(),
        }
        r.to = today.to_string();
    }
    let (Ok(from), Ok(to)) = (chrono::NaiveDate::parse_from_str(&r.from, "%Y-%m-%d"), chrono::NaiveDate::parse_from_str(&r.to, "%Y-%m-%d")) else { return Vec::new() };
    let bucket = |list: Vec<&Post>, label: String| Bucket { posts: list.len(), reach: list.iter().map(|p| p.metric("reach")).sum(), eng: avg_eng(&list), label };
    let mut out = Vec::new();
    if (to - from).num_days() <= 62 {
        let mut start = monday_of(&r.from);
        while start.as_str() <= r.to.as_str() {
            let end = add_days_iso(&start, 6);
            let list: Vec<&Post> = published.iter().copied().filter(|p| p.date >= start && p.date <= end && p.date >= r.from && p.date <= r.to).collect();
            out.push(bucket(list, crate::models::short_date_es(&start)));
            start = add_days_iso(&start, 7);
        }
    } else {
        let mut ym = r.from.get(..7).unwrap_or("").to_string();
        let last = r.to.get(..7).unwrap_or("").to_string();
        while ym <= last && out.len() < 60 {
            let list: Vec<&Post> = published.iter().copied().filter(|p| p.date.starts_with(&ym) && p.date >= r.from && p.date <= r.to).collect();
            out.push(bucket(list, crate::dinero::month_text(&ym)));
            ym = shift_month(&ym, 1);
        }
    }
    out
}

/// Qué día de la semana funciona mejor: (día, publicadas, interacción media) de lunes a domingo.
pub fn by_weekday<'a>(published: &[&'a Post]) -> Vec<(&'static str, usize, Option<f64>)> {
    use chrono::Datelike;
    const WD: [&str; 7] = ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"];
    (0..7)
        .map(|i| {
            let list: Vec<&Post> = published
                .iter()
                .copied()
                .filter(|p| chrono::NaiveDate::parse_from_str(&p.date, "%Y-%m-%d").map(|d| d.weekday().num_days_from_monday() as usize == i).unwrap_or(false))
                .collect();
            (WD[i], list.len(), avg_eng(&list))
        })
        .collect()
}

/// Lo publicado por marca: (id de la marca, publicadas, alcance, interacción media), de más a menos alcance.
pub fn by_brand<'a>(published: &[&'a Post]) -> Vec<(String, usize, f64, Option<f64>)> {
    let mut ids: Vec<String> = Vec::new();
    for p in published {
        if !ids.contains(&p.brand_id) {
            ids.push(p.brand_id.clone());
        }
    }
    let mut out: Vec<(String, usize, f64, Option<f64>)> = ids
        .into_iter()
        .map(|id| {
            let list: Vec<&Post> = published.iter().copied().filter(|p| p.brand_id == id).collect();
            let reach = list.iter().map(|p| p.metric("reach")).sum();
            (id, list.len(), reach, avg_eng(&list))
        })
        .collect();
    out.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/* ── Feed ──────────────────────────────────────────────────────────────── */

/// Lo que se nota en las nueve primeras casillas del perfil (las que se ven al entrar): formatos
/// repetidos seguidos, portadas del mismo color juntas y piezas sin imagen.
pub fn grid_notes(grid: &[&Post]) -> Vec<String> {
    let first: Vec<&Post> = grid.iter().copied().take(9).collect();
    let mut out = Vec::new();
    let mut run = 1;
    for w in first.windows(2) {
        if w[0].format == w[1].format && !w[0].format.is_empty() {
            run += 1;
            if run == 3 {
                out.push(format!("Tres {} seguidos: alterna con otro formato", format_label(&w[0].format).to_lowercase()));
            }
        } else {
            run = 1;
        }
    }
    // En la cuadrícula de 3 en 3, una casilla toca la de al lado y la de debajo.
    let same_color = (0..first.len()).any(|i| {
        let c = first[i].color.to_lowercase();
        !c.is_empty() && ((i % 3 != 2 && first.get(i + 1).is_some_and(|n| n.color.to_lowercase() == c)) || first.get(i + 3).is_some_and(|n| n.color.to_lowercase() == c))
    });
    if same_color {
        out.push("Hay portadas del mismo color juntas: cambia una para que el perfil respire".into());
    }
    let no_image = first.iter().filter(|p| p.asset_url.is_empty()).count();
    if no_image > 0 {
        out.push(format!("{no_image} de las primeras nueve todavía no tienen imagen"));
    }
    out
}

/// Los próximos `days` días sin nada de la marca (para rellenar los huecos de su cadencia).
pub fn feed_gaps(posts: &[Post], brand_id: &str, today: &str, days: i64) -> Vec<String> {
    (0..days).map(|i| add_days_iso(today, i)).filter(|d| !posts.iter().any(|p| p.brand_id == brand_id && p.date == *d)).collect()
}


/// Una semana del «Ritmo»: desde el lunes, publicadas, programadas y la cadencia.
pub struct Week {
    pub from: String,
    pub done: usize,
    pub planned: usize,
}

pub struct Feed<'a> {
    /// La cuadrícula (sin historias; sin borradores salvo que se pidan), la más nueva primero.
    pub grid: Vec<&'a Post>,
    pub this_month: Vec<&'a Post>,
    pub next: Vec<&'a Post>,
    pub weeks: Vec<Week>,
    pub measured: usize,
    pub reach_avg: f64,
    pub eng_avg: Option<f64>,
}

pub fn feed<'a>(posts: &'a [Post], brand_id: &str, drafts: bool, today: &str) -> Feed<'a> {
    let shown = |p: &Post| drafts || matches!(p.status.as_str(), "aprobado" | "programado" | "publicado");
    let mine: Vec<&Post> = posts.iter().filter(|p| p.brand_id == brand_id).collect();
    let mut grid: Vec<&Post> = mine.iter().copied().filter(|p| p.format != "historia" && shown(p)).collect();
    grid.sort_by(|a, b| by_date(b, a));
    let ym = today.get(..7).unwrap_or("");
    let this_month: Vec<&Post> = mine.iter().copied().filter(|p| p.date.starts_with(ym)).collect();
    let mut next: Vec<&Post> = mine.iter().copied().filter(|p| p.date.as_str() >= today && p.status != "publicado").collect();
    next.sort_by(|a, b| by_date(a, b));
    next.truncate(4);
    let dow = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d").map(|d| { use chrono::Datelike; i64::from(d.weekday().num_days_from_monday()) }).unwrap_or(0);
    let monday = add_days_iso(today, -dow);
    let dated: Vec<&Post> = mine.iter().copied().filter(|p| !p.date.is_empty()).collect();
    let weeks: Vec<Week> = (0..8)
        .map(|i| {
            let from = add_days_iso(&monday, (i - 6) * 7);
            let to = add_days_iso(&from, 6);
            let in_week: Vec<&&Post> = dated.iter().filter(|p| p.date >= from && p.date <= to).collect();
            Week {
                done: in_week.iter().filter(|p| p.status == "publicado").count(),
                planned: in_week.iter().filter(|p| p.status != "publicado" && matches!(p.status.as_str(), "aprobado" | "programado")).count(),
                from,
            }
        })
        .collect();
    let measured: Vec<&Post> = dated.iter().copied().filter(|p| p.status == "publicado" && has_metrics(p)).collect();
    let n = measured.len();
    Feed {
        grid,
        this_month,
        next,
        weeks,
        measured: n,
        reach_avg: if n > 0 { measured.iter().map(|p| p.metric("reach")).sum::<f64>() / n as f64 } else { 0.0 },
        eng_avg: (n > 0).then(|| measured.iter().map(|p| engagement(p).unwrap_or(0.0)).sum::<f64>() / n as f64),
    }
}

/// Arrastrar una casilla del feed sobre otra intercambia sus fechas y horas (las publicadas no se
/// mueven).
pub fn swap_dates(a: &mut Post, b: &mut Post) -> bool {
    if a.id == b.id || b.status == "publicado" {
        return false;
    }
    std::mem::swap(&mut a.date, &mut b.date);
    std::mem::swap(&mut a.time, &mut b.time);
    true
}

/* ── Resumen ───────────────────────────────────────────────────────────── */

/// Las piezas que de verdad salen: aprobadas, programadas o publicadas.
fn goes_out(p: &Post) -> bool {
    matches!(p.status.as_str(), "aprobado" | "programado" | "publicado")
}

/// El lunes de la semana de `day`.
fn monday_of(day: &str) -> String {
    let dow = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| {
            use chrono::Datelike;
            i64::from(d.weekday().num_days_from_monday())
        })
        .unwrap_or(0);
    add_days_iso(day, -dow)
}

/// El resumen de Marketing (la vista con los widgets), de todas las marcas (`all`) o de una.
pub struct Hub<'a> {
    /// Las del mes, con cualquier estado, y cuántas ya publicadas.
    pub posts: usize,
    pub published: usize,
    /// El alcance de las publicadas del mes.
    pub reach: f64,
    /// En guion o en diseño, de cualquier fecha.
    pub to_approve: usize,
    pub active_campaigns: usize,
    /// Lo gastado en las campañas en marcha (solo las de la moneda principal).
    pub spent: f64,
    /// Las últimas 8 semanas (de lunes a domingo, la última es la de hoy): publicadas y su alcance.
    pub week_posts: Vec<f64>,
    pub week_reach: Vec<f64>,
    /// De hoy en adelante y sin publicar, por fecha: las 6 primeras.
    pub next: Vec<&'a Post>,
    /// Aprobadas o programadas con la fecha ya pasada y sin marcar como publicadas.
    pub late: Vec<&'a Post>,
    /// Las que siguen vivas: en marcha primero y luego las planificadas, la que empieza antes primero.
    pub campaigns: Vec<&'a Campaign>,
}

pub fn hub<'a>(posts: &'a [Post], campaigns: &'a [Campaign], brand: &str, today: &str) -> Hub<'a> {
    let in_brand = |id: &str| brand == "all" || id == brand;
    let mine: Vec<&Post> = posts.iter().filter(|p| in_brand(&p.brand_id)).collect();
    let ym = today.get(..7).unwrap_or("");
    let month: Vec<&Post> = mine.iter().copied().filter(|p| p.date.get(..7) == Some(ym)).collect();
    let published: Vec<&Post> = month.iter().copied().filter(|p| p.status == "publicado").collect();
    let monday = monday_of(today);
    let (mut week_posts, mut week_reach) = (Vec::with_capacity(8), Vec::with_capacity(8));
    for i in 0..8 {
        let from = add_days_iso(&monday, (i - 7) * 7);
        let to = add_days_iso(&from, 6);
        let done: Vec<&&Post> = mine.iter().filter(|p| p.status == "publicado" && !p.date.is_empty() && p.date >= from && p.date <= to).collect();
        week_posts.push(done.len() as f64);
        week_reach.push(done.iter().map(|p| p.metric("reach")).sum());
    }
    let mut next: Vec<&Post> = mine.iter().copied().filter(|p| !p.date.is_empty() && p.date.as_str() >= today && p.status != "publicado").collect();
    next.sort_by(|a, b| by_date(a, b));
    next.truncate(6);
    let mut late: Vec<&Post> = mine.iter().copied().filter(|p| !p.date.is_empty() && p.date.as_str() < today && matches!(p.status.as_str(), "aprobado" | "programado")).collect();
    late.sort_by(|a, b| by_date(a, b));
    let theirs: Vec<&Campaign> = campaigns.iter().filter(|c| in_brand(&c.brand_id)).collect();
    let active: Vec<&Campaign> = theirs.iter().copied().filter(|c| c.status == "active").collect();
    let mut alive: Vec<&Campaign> = theirs.iter().copied().filter(|c| c.status != "done").collect();
    alive.sort_by(|a, b| (a.status != "active").cmp(&(b.status != "active")).then_with(|| a.start.cmp(&b.start)).then_with(|| a.name.cmp(&b.name)));
    Hub {
        posts: month.len(),
        published: published.len(),
        reach: published.iter().map(|p| p.metric("reach")).sum(),
        to_approve: mine.iter().filter(|p| matches!(p.status.as_str(), "guion" | "diseno")).count(),
        active_campaigns: active.len(),
        spent: round2(active.iter().filter(|c| c.currency.is_empty() || c.currency == BASE_CURRENCY).map(|c| c.spent).sum()),
        week_posts,
        week_reach,
        next,
        late,
        campaigns: alive,
    }
}

/// Cómo va una marca: su semana frente a la cadencia, el mes y lo que viene.
pub struct BrandPulse {
    /// Aprobadas, programadas o publicadas con fecha en esta semana.
    pub week: usize,
    pub month: usize,
    /// De hoy en adelante y sin publicar.
    pub upcoming: usize,
    pub leads_month: usize,
    pub reach_month: f64,
    /// La fecha de la última publicada.
    pub last_published: Option<String>,
}

impl BrandPulse {
    /// La semana frente a la cadencia, de 0 a 1 (sin cadencia, `None`).
    pub fn week_ratio(&self, cadence: f64) -> Option<f32> {
        (cadence > 0.0).then(|| (self.week as f64 / cadence).min(1.0) as f32)
    }
}

pub fn brand_pulse(b: &Brand, posts: &[Post], leads: &[Lead], today: &str) -> BrandPulse {
    let mine: Vec<&Post> = posts.iter().filter(|p| p.brand_id == b.id).collect();
    let ym = today.get(..7).unwrap_or("");
    let from = monday_of(today);
    let to = add_days_iso(&from, 6);
    let month_done: Vec<&&Post> = mine.iter().filter(|p| p.date.get(..7) == Some(ym) && p.status == "publicado").collect();
    BrandPulse {
        week: mine.iter().filter(|p| goes_out(p) && !p.date.is_empty() && p.date >= from && p.date <= to).count(),
        month: mine.iter().filter(|p| p.date.get(..7) == Some(ym)).count(),
        upcoming: mine.iter().filter(|p| !p.date.is_empty() && p.date.as_str() >= today && p.status != "publicado").count(),
        leads_month: leads.iter().filter(|l| l.brand_id == b.id && l.created_on.get(..7) == Some(ym)).count(),
        reach_month: month_done.iter().map(|p| p.metric("reach")).sum(),
        last_published: mine.iter().filter(|p| p.status == "publicado" && !p.date.is_empty() && p.date.as_str() <= today).map(|p| p.date.clone()).max(),
    }
}

/// Las campañas con piezas en el feed de una marca, o de esa marca, sin repetir (la que empieza
/// más tarde primero): las que se pueden resaltar en el visor del feed.
pub fn feed_campaigns<'a>(campaigns: &'a [Campaign], grid: &[&Post], brand_id: &str) -> Vec<&'a Campaign> {
    sorted_campaigns(campaigns).into_iter().filter(|c| c.brand_id == brand_id || grid.iter().any(|p| p.campaign_id == c.id)).collect()
}

/* ── Marcas: lo que se valida al añadir ────────────────────────────────── */

/// La dirección de una imagen: una ruta del sitio (`/img/…`) o una dirección https.
pub fn clean_asset_url(v: &str) -> String {
    let s = v.trim();
    let path = Regex::new(r"^/[\w./-]+$").expect("regex");
    let https = Regex::new(r#"^https://[^\s"'<>]+$"#).expect("regex");
    // `storage://negocio/…`: lo subido a Supabase Storage desde el escritorio.
    let stored = crate::storage::parse_uri(s).is_some_and(|(_, p)| !p.contains("..") && !p.contains(char::is_whitespace));
    if path.is_match(s) || https.is_match(s) || stored { s.to_string() } else { String::new() }
}

/// El código de un SVG: empieza por `<svg` y termina en `</svg>`.
pub fn valid_svg(code: &str) -> bool {
    Regex::new(r"(?is)^<svg[\s>].*</svg>$").expect("regex").is_match(code.trim())
}

/// El nombre del archivo al descargar un SVG.
pub fn svg_file_name(title: &str) -> String {
    let re = Regex::new(r"[^\p{L}\p{N}]+").expect("regex");
    let s = re.replace_all(title, "-").to_lowercase();
    if s.is_empty() { "logo".into() } else { s }
}

/// `Value` vacío de métricas (`{}`).
pub fn no_metrics() -> serde_json::Map<String, Value> {
    serde_json::Map::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(id: &str, date: &str, status: &str, role: &str, format: &str, reach: f64, likes: f64) -> Post {
        let mut p = Post { id: id.into(), brand_id: "b1".into(), title: format!("Pieza {id}"), date: date.into(), time: "12:00".into(), status: status.into(), role: role.into(), format: format.into(), ..Default::default() };
        if reach > 0.0 {
            p.metrics.insert("reach".into(), serde_json::json!(reach));
        }
        if likes > 0.0 {
            p.metrics.insert("likes".into(), serde_json::json!(likes));
        }
        p
    }

    #[test]
    fn copy_templates_and_facebook() {
        let b = Brand { name: "CeroFiao".into(), cta: "Descárgala".into(), link: "https://x.com/cf".into(), ..Default::default() };
        let p = Post { title: "Tasas".into(), copy_ig: "Hola".into(), hashtags: "#a #b".into(), date: "2026-12-07".into(), ..Default::default() };
        assert_eq!(ig_text(&p), "Hola\n\n#a #b");
        assert_eq!(ig_text(&Post { copy_ig: "Hola #a #b".into(), hashtags: "#a #b".into(), ..Default::default() }), "Hola #a #b");
        let t = template("launch", &p, Some(&b));
        assert!(t.starts_with("Nuevo en CeroFiao: Tasas\n\n\u{2705} [Lo primero que puedes hacer]"));
        assert!(t.ends_with("Desde el 7 dic 2026.\n\u{1F449} Descárgala"));
        assert!(template("aida", &Post::default(), None).starts_with("[tema]\n\n¿Te ha pasado que"));
        let fb = to_facebook("Mira el link en la bio\n\n\n\n#uno #dos\n#tres #cuatro", Some(&b));
        assert_eq!(fb, "Mira https://x.com/cf\n\n#uno #dos #tres");
        assert_eq!(to_facebook("Escríbenos", None), "Escríbenos");
    }

    #[test]
    fn engagement_stats_and_numbers() {
        let p = post("1", "2026-12-01", "publicado", "tof", "reel", 200.0, 30.0);
        assert_eq!(engagement(&p), Some(0.15));
        assert_eq!(pct_text(engagement(&p)), "15 %");
        assert_eq!(pct_text(None), "—");
        assert_eq!((big_num(950.4), big_num(1234.0), big_num(12345.0)), ("950".to_string(), "1234".to_string(), "12.345".to_string()));
        let c = Campaign { id: "c1".into(), spent: 100.0, currency: "USD".into(), status: "active".into(), ..Default::default() };
        let mut p2 = p.clone();
        p2.campaign_id = "c1".into();
        let posts = vec![p2, post("2", "2026-12-02", "idea", "mof", "imagen", 0.0, 0.0)];
        let leads = vec![
            Lead { id: "l1".into(), campaign_id: "c1".into(), stage: "won".into(), value: 150.0, currency: "USD".into(), ..Default::default() },
            Lead { id: "l2".into(), campaign_id: "c1".into(), stage: "new".into(), ..Default::default() },
        ];
        let s = campaign_stats(&c, &posts, &leads);
        assert_eq!((s.posts.len(), s.published.len(), s.leads.len(), s.won.len(), s.won_value, s.reach), (1, 1, 2, 1, 150.0, 200.0));
        assert_eq!((s.cpl, s.roi), (Some(50.0), Some(0.5)));
        assert_eq!(roi_text(s.roi), "+50 %");
        let nc = new_campaign(&[], 9, "2026-12-11");
        assert_eq!((nc.status.as_str(), nc.end.as_str(), nc.color.as_str()), ("planned", "2027-01-10", CAMPAIGN_COLORS[1]));
    }

    #[test]
    fn calendar_copies_feed_and_results() {
        let (days, weeks) = month_grid("2026-12");
        assert_eq!((days[0].as_str(), weeks), ("2026-11-30", 5));
        assert_eq!(month_grid("2026-03").1, 6);
        assert_eq!((shift_month("2026-01", -1), shift_month("2026-12", 1)), ("2025-12".to_string(), "2027-01".to_string()));
        let posts = vec![
            post("a", "2026-12-20", "guion", "tof", "reel", 0.0, 0.0),
            post("b", "2026-12-15", "publicado", "mof", "imagen", 100.0, 10.0),
            Post { copy_ig: "listo".into(), ..post("c", "2026-12-12", "aprobado", "bof", "historia", 0.0, 0.0) },
        ];
        let refs: Vec<&Post> = posts.iter().collect();
        assert_eq!(copies(&refs, "upcoming", "2026-12-11").iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["c", "a"]);
        assert_eq!(copies(&refs, "missing", "2026-12-11").iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["b", "a"]);
        assert_eq!(copies(&refs, "all", "2026-12-11")[0].id, "a");
        let f = feed(&posts, "b1", false, "2026-12-11");
        assert_eq!(f.grid.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(f.next.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["c", "a"]);
        assert_eq!((f.weeks.len(), f.weeks[6].from.as_str()), (8, "2026-12-07"));
        assert_eq!(f.weeks[7].done, 1);
        let r = results(&posts, &[], "all", "month", "2026-12-31");
        assert_eq!((r.published.len(), r.reach, r.measured), (1, 100.0, 1));
        assert_eq!(r.formats.iter().map(|x| x.key).collect::<Vec<_>>(), vec!["imagen"]);
        let k = hub(&posts, &[], "all", "2026-12-11");
        assert_eq!((k.posts, k.published, k.to_approve), (3, 1, 1));
        let mut x = posts[0].clone();
        let mut y = posts[2].clone();
        assert!(swap_dates(&mut x, &mut y) && x.date == "2026-12-12" && y.date == "2026-12-20");
        let d = duplicate_post(&posts[1], true);
        assert_eq!((d.date.as_str(), d.status.as_str(), d.metrics.len()), ("2026-12-22", "idea", 0));
    }

    #[test]
    fn hub_brand_pulse_and_feed_campaigns() {
        let today = "2026-12-11";
        let other = |p: Post| Post { brand_id: "b2".into(), ..p };
        let mut posts = vec![
            post("a", "2026-12-20", "guion", "tof", "reel", 0.0, 0.0),
            post("b", "2026-12-08", "publicado", "mof", "imagen", 100.0, 10.0),
            post("c", "2026-12-09", "programado", "bof", "reel", 0.0, 0.0),
            post("d", "2026-12-01", "publicado", "tof", "carrusel", 50.0, 0.0),
            other(post("e", "2026-12-12", "idea", "com", "reel", 0.0, 0.0)),
            post("f", "2026-11-25", "publicado", "tof", "reel", 10.0, 0.0),
        ];
        posts[2].campaign_id = "c4".into();
        let camp = |id: &str, brand: &str, status: &str, start: &str, spent: f64, currency: &str| Campaign {
            id: id.into(),
            name: id.to_uppercase(),
            brand_id: brand.into(),
            status: status.into(),
            start: start.into(),
            spent,
            currency: currency.into(),
            ..Default::default()
        };
        let campaigns = vec![
            camp("c1", "b1", "active", "2026-12-01", 40.0, BASE_CURRENCY),
            camp("c2", "b1", "planned", "2026-11-01", 0.0, BASE_CURRENCY),
            camp("c3", "b1", "done", "2026-10-01", 80.0, BASE_CURRENCY),
            camp("c4", "b2", "active", "2026-12-05", 99.0, "XYZ"),
        ];
        let h = hub(&posts, &campaigns, "b1", today);
        assert_eq!((h.posts, h.published, h.reach, h.to_approve), (4, 2, 150.0, 1));
        assert_eq!(h.week_posts, vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(h.week_reach[5..], [10.0, 50.0, 100.0]);
        assert_eq!(h.next.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(h.late.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["c"]);
        assert_eq!(h.campaigns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["c1", "c2"]);
        assert_eq!((h.active_campaigns, h.spent), (1, 40.0));
        let all = hub(&posts, &campaigns, "all", today);
        assert_eq!(all.next.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["e", "a"]);
        // La campaña en otra moneda no se suma a lo gastado.
        assert_eq!((all.active_campaigns, all.spent), (2, 40.0));
        let b1 = Brand { id: "b1".into(), cadence: 3.0, ..Default::default() };
        let leads = vec![
            Lead { id: "l1".into(), brand_id: "b1".into(), created_on: "2026-12-03".into(), ..Default::default() },
            Lead { id: "l2".into(), brand_id: "b1".into(), created_on: "2026-11-30".into(), ..Default::default() },
        ];
        let pulse = brand_pulse(&b1, &posts, &leads, today);
        assert_eq!((pulse.week, pulse.month, pulse.upcoming, pulse.leads_month, pulse.reach_month), (2, 4, 1, 1, 150.0));
        assert_eq!(pulse.last_published.as_deref(), Some("2026-12-08"));
        assert!((pulse.week_ratio(3.0).unwrap_or(0.0) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(pulse.week_ratio(0.0), None);
        let f = feed(&posts, "b1", false, today);
        let ids: Vec<&str> = feed_campaigns(&campaigns, &f.grid, "b1").iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["c4", "c1", "c2", "c3"]);
    }

    #[test]
    fn brands_and_checks() {
        let list = default_brands();
        assert_eq!(list.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["CeroFiao", "Schwarck Developer", "Lion Fitness"]);
        assert_eq!(list[0].assets.len(), 8);
        assert_eq!(brand_color(Some(&list[0])), "#00b8d4");
        assert_eq!(brand_color(None), "#8a9096");
        assert_eq!(pillars_of(Some(&list[2])).len(), 4);
        let b = Brand { hashtag_sets: "Finanzas: #ahorro #presupuesto\nMal\nVen: nada".into(), ..Default::default() };
        assert_eq!(hashtag_sets(Some(&b)), vec![("Finanzas".to_string(), "#ahorro #presupuesto".to_string())]);
        assert_eq!(clean_asset_url(" /img/a.webp "), "/img/a.webp");
        assert_eq!(clean_asset_url("http://x.com/a.png"), "");
        assert!(valid_svg("<svg viewBox=\"0 0 1 1\"><path/></svg>") && !valid_svg("<div></div>"));
        assert_eq!(svg_file_name("Logo en blanco"), "logo-en-blanco");
        let p = new_post(&list, None, Some("2026-12-20"), None, None, "2026-12-11");
        assert_eq!((p.date.as_str(), p.time.as_str(), p.format.as_str(), p.status.as_str()), ("2026-12-20", "12:00", "reel", "idea"));
        assert_eq!(p.hashtags, list[0].hashtags);
    }

    #[test]
    fn a_campaign_plan_counts_and_fills_what_is_missing() {
        use crate::models::CampaignPlan;
        let mut c = Campaign { id: "c1".into(), name: "Verano".into(), brand_id: "b1".into(), start: "2026-12-14".into(), end: "2026-12-27".into(), ..Default::default() };
        assert_eq!(campaign_weeks(&c), 2);
        assert_eq!(campaign_weeks(&Campaign::default()), 0);
        c.plan = CampaignPlan { per_week: 3.0, formats: [("reel".to_string(), 3), ("carrusel".to_string(), 1)].into_iter().collect(), roles: [("tof".to_string(), 2), ("bof".to_string(), 2)].into_iter().collect(), message: "Ahorra sin pensarlo".into(), ..Default::default() };
        let brands = vec![Brand { id: "b1".into(), name: "Uno".into(), ..Default::default() }];
        let posts = vec![Post { id: "p1".into(), campaign_id: "c1".into(), format: "reel".into(), role: "tof".into(), date: "2026-12-15".into(), ..Default::default() }];
        let (formats, roles) = plan_rows(&c, &posts);
        let reel = formats.iter().find(|r| r.key == "reel").unwrap();
        assert_eq!((reel.planned, reel.actual), (3, 1));
        assert_eq!(roles.iter().find(|r| r.key == "tof").map(|r| (r.planned, r.actual)), Some((2, 1)));
        assert_eq!(plan_weeks(&c, &posts), vec![("2026-12-14".to_string(), 1), ("2026-12-21".to_string(), 0)]);
        // Faltan 2 reels y 1 carrusel: tres ideas entre hoy (o el inicio) y el final, con su papel.
        let made = missing_posts(&c, &brands, &posts, "2026-12-11");
        assert_eq!(made.len(), 3);
        assert_eq!(made.iter().filter(|p| p.format == "reel").count(), 2);
        assert!(made.iter().all(|p| p.status == "idea" && p.campaign_id == "c1" && p.brand_id == "b1" && p.date.as_str() >= "2026-12-14" && p.date.as_str() <= "2026-12-27"));
        assert_eq!(made.first().map(|p| p.date.as_str()), Some("2026-12-14"));
        assert_eq!(made.last().map(|p| p.date.as_str()), Some("2026-12-27"));
        assert_eq!(made.iter().filter(|p| p.role == "bof").count(), 2);
        assert!(made[0].notes.contains("Ahorra sin pensarlo"));
        // Con todo hecho, nada que crear; y el plan vacío no se guarda.
        c.plan.formats.clear();
        assert!(missing_posts(&c, &brands, &posts, "2026-12-11").is_empty());
        let v = serde_json::to_value(Campaign { id: "x".into(), ..Default::default() }).unwrap();
        assert!(v.get("plan").is_none());
    }


    #[test]
    fn results_are_grouped_by_week_weekday_and_brand() {
        let mk_post = |id: &str, brand: &str, date: &str, reach: f64, likes: f64| {
            let mut p = Post { id: id.into(), brand_id: brand.into(), date: date.into(), status: "publicado".into(), ..Default::default() };
            p.metrics.insert("reach".into(), serde_json::json!(reach));
            p.metrics.insert("likes".into(), serde_json::json!(likes));
            p
        };
        // 2026-12-07 es lunes.
        let posts = vec![mk_post("a", "b1", "2026-12-07", 1000.0, 100.0), mk_post("b", "b1", "2026-12-09", 500.0, 10.0), mk_post("c", "b2", "2026-12-14", 2000.0, 40.0), Post { id: "d".into(), brand_id: "b1".into(), date: "2026-12-10".into(), status: "idea".into(), ..Default::default() }];
        let weeks = results_series(&posts, "all", "month", "2026-12-15");
        assert_eq!(weeks.iter().map(|b| b.posts).collect::<Vec<_>>(), vec![0, 2, 1]);
        assert_eq!(weeks[1].reach, 1500.0);
        assert_eq!(results_series(&posts, "b2", "month", "2026-12-15").iter().map(|b| b.posts).sum::<usize>(), 1);
        // En «Todo», desde la primera publicada; con más de dos meses, por meses.
        let all = results_series(&posts, "all", "all", "2026-12-15");
        assert_eq!(all.iter().map(|b| b.posts).sum::<usize>(), 3);
        assert!(results_series(&[], "all", "all", "2026-12-15").is_empty());
        assert!(results_series(&posts, "all", "year", "2026-12-15").len() == 12);
        let published: Vec<&Post> = posts.iter().filter(|p| p.status == "publicado").collect();
        let days = by_weekday(&published);
        assert_eq!((days[0].0, days[0].1), ("Lunes", 2));
        assert_eq!(days[2].1, 1);
        let brands = by_brand(&published);
        assert_eq!(brands.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["b2", "b1"]);
        assert_eq!(brands[1].1, 2);
    }


    #[test]
    fn the_grid_notes_repeats_colors_and_missing_images() {
        let tile = |id: &str, format: &str, color: &str, asset: &str| Post { id: id.into(), format: format.into(), color: color.into(), asset_url: asset.into(), ..Default::default() };
        let a = [tile("1", "reel", "#111111", "x"), tile("2", "reel", "#222222", "x"), tile("3", "reel", "#111111", ""), tile("4", "carrusel", "#111111", "x")];
        let grid: Vec<&Post> = a.iter().collect();
        let notes = grid_notes(&grid);
        assert!(notes.iter().any(|n| n.starts_with("Tres reel")), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("mismo color")), "1 y 4 se tocan en vertical");
        assert!(notes.iter().any(|n| n.starts_with("1 de las primeras")));
        let clean = [tile("1", "reel", "#111111", "x"), tile("2", "carrusel", "#222222", "x"), tile("3", "imagen", "#333333", "x")];
        assert!(grid_notes(&clean.iter().collect::<Vec<_>>()).is_empty());
        let posts = vec![Post { brand_id: "b".into(), date: "2026-12-12".into(), ..Default::default() }];
        assert_eq!(feed_gaps(&posts, "b", "2026-12-11", 3), vec!["2026-12-11".to_string(), "2026-12-13".to_string()]);
    }


    #[test]
    fn a_brand_brief_reads_like_a_sheet() {
        let b = Brand { name: "CeroFiao".into(), handle: "@cerofiao".into(), tone: "Claro".into(), pillars: "Tasas\nAhorro".into(), cadence: 3.0, colors: BrandColors { primary: "#111111".into(), ..Default::default() }, ..Default::default() };
        let t = brand_brief(&b);
        assert!(t.starts_with("Marca: CeroFiao (@cerofiao)\nTono de voz: Claro"), "{t}");
        assert!(t.contains("Pilares de contenido:\n- Tasas\n- Ahorro"), "{t}");
        assert!(t.contains("Cadencia: 3 publicaciones por semana"));
        assert!(t.contains("Colores: principal #111111"));
        assert!(!t.contains("Público"));
    }

}
