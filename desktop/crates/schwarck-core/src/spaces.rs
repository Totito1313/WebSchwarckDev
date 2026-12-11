//! Espacios: un frente de trabajo por encima de los proyectos (como los equipos de Linear).
//!
//! Decisión del 11 de diciembre de 2026 («Espacios por frente»):
//! - Cinco espacios: GTC, PBR, FFH y TSM (estos tres en el grupo «Patricio Fernández») y SCH, el
//!   Estudio, uno solo para todo lo interno, con un proyecto por producto.
//! - Patricio Fernández es un solo cliente con tres datos de facturación: cada espacio de su grupo
//!   factura con el suyo (`billingProfileId`).
//! - En GTC solo van tareas y horas: `invoicing = false` y la app no ofrece facturar.
//!
//! El cliente sigue siendo «a quién se factura»; el espacio es «dónde se trabaja».
//!
//! Cada fila guarda su espacio en `spaceId`, dentro de sus datos (Supabase lo copia a la columna
//! generada `space_id` para las reglas de acceso). Una tarea, unas horas o un documento con proyecto
//! llevan el espacio de su proyecto; sin proyecto, el suyo. Un lead, una campaña o una publicación
//! sin espacio toman el de su marca.

use crate::Result;
use crate::db::LocalDb;
use crate::models::{
    Brand, Campaign, Customer, DashboardSnapshot, DocRecord, Expense, Lead, Page, Post, Project, Task, TimeEntry, gen_crm_id,
    now_iso, snapshot_totals,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Tabla de espacios (en `crm_rows` y en Supabase).
pub const SPACES_TABLE: &str = "crm_spaces";
/// Campo con el que cada fila dice a qué espacio pertenece.
pub const SPACE_FIELD: &str = "spaceId";

/// Ids fijos de los espacios de partida: los mismos que crea la migración `crm_spaces`, así el
/// escritorio sin conexión y el servidor no los duplican.
pub const SPACE_GTC: &str = "space_gtc";
pub const SPACE_PBR: &str = "space_pbr";
pub const SPACE_FFH: &str = "space_ffh";
pub const SPACE_TSM: &str = "space_tsm";
pub const SPACE_SCH: &str = "space_sch";

/// Colores con nombre que entiende el kit (los mismos que usan las etiquetas y los chips).
pub const SPACE_COLORS: [&str; 8] = ["blue", "green", "teal", "amber", "purple", "pink", "orange", "gray"];

/// El tono de cada color de [`SPACE_COLORS`], en el mismo orden (para pintar los círculos).
pub const SPACE_SWATCHES: [&str; 8] = ["#0071bc", "#1f9d46", "#00a3a3", "#d9a406", "#8e5bd6", "#d63b8f", "#f97316", "#71717a"];

/// El tono (`#rrggbb`) de un color de espacio, por nombre; uno desconocido sale gris.
pub fn color_hex(color: &str) -> &'static str {
    SPACE_COLORS.iter().position(|c| *c == color).map(|i| SPACE_SWATCHES[i]).unwrap_or(SPACE_SWATCHES[7])
}

/// El nombre del color a partir de su tono (el de un círculo elegido); vale también un nombre.
pub fn color_name(value: &str) -> &'static str {
    let v = value.trim();
    SPACE_SWATCHES
        .iter()
        .position(|h| h.eq_ignore_ascii_case(v))
        .or_else(|| SPACE_COLORS.iter().position(|c| *c == v))
        .map(|i| SPACE_COLORS[i])
        .unwrap_or("gray")
}

/// Un espacio. Lo que no se conoce se guarda tal cual en `extra`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Space {
    #[serde(default)]
    pub id: String,
    /// Clave de 2 a 4 letras en mayúsculas (`GTC`).
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    /// Uno de [`SPACE_COLORS`].
    #[serde(default)]
    pub color: String,
    /// Grupo para ver varios juntos («Patricio Fernández»); vacío = sin grupo.
    #[serde(default)]
    pub group: String,
    /// Espacio padre para una subdivisión («Lanzamiento 2027» dentro de PBR); vacío = de primer nivel.
    #[serde(rename = "parentId", default, skip_serializing_if = "String::is_empty")]
    pub parent_id: String,
    #[serde(default)]
    pub order: f64,
    /// Si se le emiten facturas y presupuestos desde la app (GTC no).
    #[serde(default = "yes")]
    pub invoicing: bool,
    /// Trabajo propio del estudio (productos internos).
    #[serde(default)]
    pub internal: bool,
    #[serde(default)]
    pub currency: String,
    /// Tarifa por hora del espacio; `None` = la general.
    #[serde(default)]
    pub rate: Option<f64>,
    /// Presupuesto de gasto mensual; 0 = sin presupuesto.
    #[serde(rename = "monthlyBudget", default)]
    pub monthly_budget: f64,
    /// Cliente al que se factura por defecto lo de este espacio.
    #[serde(rename = "customerId", default)]
    pub customer_id: String,
    /// Cuál de los datos de facturación de ese cliente se usa (ver [`BillingProfile`]).
    #[serde(rename = "billingProfileId", default)]
    pub billing_profile_id: String,
    #[serde(default)]
    pub archived: bool,
    /// Su marca para reconocerlo de un vistazo: `""` (la clave sobre su color), `i:<icono>` (uno de
    /// los iconos de la app) o `img:data:image/png;base64,…` (una imagen pequeña, como un favicon).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(rename = "createdAt", default, skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

fn yes() -> bool {
    true
}

impl Default for Space {
    fn default() -> Self {
        Self {
            id: String::new(),
            key: String::new(),
            name: String::new(),
            color: "gray".into(),
            group: String::new(),
            parent_id: String::new(),
            order: 0.0,
            invoicing: true,
            internal: false,
            currency: String::new(),
            rate: None,
            monthly_budget: 0.0,
            customer_id: String::new(),
            billing_profile_id: String::new(),
            archived: false,
            icon: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
            extra: serde_json::Map::new(),
        }
    }
}

impl Space {
    /// «GTC · Global Talent Connections».
    pub fn label(&self) -> String {
        if self.key.is_empty() { self.name.clone() } else { format!("{} · {}", self.key, self.name) }
    }

    /// Un espacio nuevo dentro de `parent`: hereda grupo, color, facturación, moneda, tarifa,
    /// cliente y datos de facturación (todo se puede cambiar después).
    pub fn child_of(parent: &Space) -> Space {
        Space {
            parent_id: parent.id.clone(),
            color: parent.color.clone(),
            group: parent.group.clone(),
            invoicing: parent.invoicing,
            internal: parent.internal,
            currency: parent.currency.clone(),
            rate: parent.rate,
            customer_id: parent.customer_id.clone(),
            billing_profile_id: parent.billing_profile_id.clone(),
            order: parent.order,
            ..Default::default()
        }
    }
}

/// Unos datos de facturación de un cliente (razón social, identificación fiscal y dirección), para
/// un cliente que factura con varias empresas (`billingProfiles` en el cliente).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BillingProfile {
    #[serde(default)]
    pub id: String,
    /// Cómo se llama en la app («Patryk BioHacker»).
    #[serde(default)]
    pub label: String,
    #[serde(rename = "legalName", default)]
    pub legal_name: String,
    #[serde(rename = "taxId", default)]
    pub tax_id: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub email: String,
    /// El espacio que factura con estos datos (PBR, FFH o TSM).
    #[serde(rename = "spaceId", default, skip_serializing_if = "String::is_empty")]
    pub space_id: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Los cinco espacios de partida.
pub fn default_spaces() -> Vec<Space> {
    let sp = |id: &str, key: &str, name: &str, color: &str, group: &str, order: f64, invoicing: bool, internal: bool| Space {
        id: id.into(),
        key: key.into(),
        name: name.into(),
        color: color.into(),
        group: group.into(),
        order,
        invoicing,
        internal,
        currency: "USD".into(),
        ..Default::default()
    };
    vec![
        sp(SPACE_GTC, "GTC", "Global Talent Connections", "blue", "", 1.0, false, false),
        sp(SPACE_PBR, "PBR", "Patryk BioHacker", "green", PATRICIO_GROUP, 2.0, true, false),
        sp(SPACE_FFH, "FFH", "FisioForHealth", "teal", PATRICIO_GROUP, 3.0, true, false),
        sp(SPACE_TSM, "TSM", "Total Safety Management", "amber", PATRICIO_GROUP, 4.0, true, false),
        sp(SPACE_SCH, "SCH", "Estudio", "purple", "", 5.0, true, true),
    ]
}

/// El grupo de las tres empresas de Patricio Fernández.
pub const PATRICIO_GROUP: &str = "Patricio Fernández";

/// Una clave válida: 2 a 4 caracteres, empieza por letra, solo mayúsculas y cifras.
pub fn valid_key(key: &str) -> bool {
    (2..=4).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_uppercase())
        && key.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Una clave libre sacada del nombre («Lion Fitness» → `LF`, «Estudio» → `EST`).
pub fn key_from(name: &str, taken: &[String]) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            'á' | 'Á' => 'A',
            'é' | 'É' => 'E',
            'í' | 'Í' => 'I',
            'ó' | 'Ó' => 'O',
            'ú' | 'Ú' | 'ü' | 'Ü' => 'U',
            'ñ' | 'Ñ' => 'N',
            c => c,
        })
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    let words: Vec<&str> = clean.split_whitespace().filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic())).collect();
    let mut base: String = if words.len() >= 2 {
        words.iter().take(4).filter_map(|w| w.chars().next()).collect()
    } else {
        words.first().map(|w| w.chars().take(3).collect()).unwrap_or_default()
    };
    if base.len() < 2 {
        base = "ESP".into();
    }
    let is_taken = |k: &str| taken.iter().any(|t| t == k);
    if !is_taken(&base) {
        return base;
    }
    let stem: String = base.chars().take(3).collect();
    for n in 2..=9 {
        let k = format!("{stem}{n}");
        if !is_taken(&k) {
            return k;
        }
    }
    format!("E{}", taken.len() % 1000)
}

/* ── El espacio de cada fila ─────────────────────────────────────────── */

/// Una fila que puede pertenecer a un espacio. Se lee y se escribe en sus datos (`spaceId`).
pub trait Spaced {
    fn space_id(&self) -> String;
    fn set_space_id(&mut self, id: &str);
}

macro_rules! spaced_by_extra {
    ($($t:ty),*) => {$(
        impl Spaced for $t {
            fn space_id(&self) -> String {
                self.extra.get(SPACE_FIELD).and_then(Value::as_str).unwrap_or_default().to_string()
            }
            fn set_space_id(&mut self, id: &str) {
                if id.is_empty() {
                    self.extra.remove(SPACE_FIELD);
                } else {
                    self.extra.insert(SPACE_FIELD.into(), Value::String(id.into()));
                }
            }
        }
    )*};
}

spaced_by_extra!(Project, Task, TimeEntry, DocRecord, Expense, Campaign, Post, Page, Brand);

impl Spaced for Lead {
    fn space_id(&self) -> String {
        self.space_id.clone()
    }
    fn set_space_id(&mut self, id: &str) {
        self.space_id = id.into();
    }
}

/// El espacio efectivo de una tarea: el de su proyecto; sin proyecto, el suyo.
pub fn task_space(task: &Task, projects: &[Project]) -> String {
    project_space(&task.project_id, projects).unwrap_or_else(|| task.space_id())
}

/// El espacio efectivo de unas horas: el de su proyecto, si no el de su tarea, si no el suyo.
pub fn entry_space(entry: &TimeEntry, tasks: &[Task], projects: &[Project]) -> String {
    if let Some(s) = project_space(&entry.project_id, projects) {
        return s;
    }
    if let Some(t) = tasks.iter().find(|t| !entry.task_id.is_empty() && t.id == entry.task_id) {
        let s = task_space(t, projects);
        if !s.is_empty() {
            return s;
        }
    }
    entry.space_id()
}

/// El espacio efectivo de un documento: el de su proyecto; sin proyecto, el suyo.
pub fn doc_space(doc: &DocRecord, projects: &[Project]) -> String {
    project_space(&doc.project_id, projects).unwrap_or_else(|| doc.space_id())
}

/// El espacio de un lead, una campaña o una publicación: el suyo; si no tiene, el de su marca.
pub fn brand_space(own: String, brand_id: &str, brands: &[Brand]) -> String {
    if !own.is_empty() {
        return own;
    }
    brands.iter().find(|b| !brand_id.is_empty() && b.id == brand_id).map(Spaced::space_id).unwrap_or_default()
}

/// `Some(espacio)` si el proyecto existe y tiene espacio.
fn project_space(project_id: &str, projects: &[Project]) -> Option<String> {
    if project_id.is_empty() {
        return None;
    }
    projects.iter().find(|p| p.id == project_id).map(Spaced::space_id).filter(|s| !s.is_empty())
}

/* ── El filtro de la barra ───────────────────────────────────────────── */

/// Lo que se ve: todo, o un solo espacio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SpaceFilter {
    #[default]
    All,
    One(String),
}

impl SpaceFilter {
    /// Lee el filtro guardado (`""` = todos).
    pub fn from_saved(id: &str) -> Self {
        if id.is_empty() { Self::All } else { Self::One(id.into()) }
    }

    /// Para guardarlo (`""` = todos).
    pub fn saved(&self) -> &str {
        match self {
            Self::All => "",
            Self::One(id) => id,
        }
    }

    pub fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }

    /// Si una fila de ese espacio se ve. Con un espacio elegido, lo que no tiene espacio no sale.
    /// No mira las subdivisiones: para eso, [`SpaceFilter::allows_in`].
    pub fn allows(&self, space_id: &str) -> bool {
        match self {
            Self::All => true,
            Self::One(id) => id == space_id,
        }
    }

    /// Como [`SpaceFilter::allows`], pero un espacio elegido incluye sus subdivisiones.
    pub fn allows_in(&self, spaces: &[Space], space_id: &str) -> bool {
        match self {
            Self::All => true,
            Self::One(id) => id == space_id || (!space_id.is_empty() && with_descendants(spaces, id).iter().any(|s| s == space_id)),
        }
    }

    /// El espacio que toma una cosa nueva creada con este filtro (vacío con «Todos»).
    pub fn new_space(&self) -> String {
        self.saved().to_string()
    }
}

/// Meta local donde se recuerda el filtro (es de este ordenador, no se sincroniza).
pub const FILTER_META_KEY: &str = "ui:space_filter:v1";

/// Se marca cuando un pull trae la tabla `crm_spaces` (el servidor ya tiene la migración).
pub const SPACES_READY_META_KEY: &str = "sync:spaces_ready:v1";

/// Los espacios para la barra y los menús: sin los archivados (ni lo que cuelga de ellos), cada
/// padre seguido de sus subdivisiones, y por `order` y nombre dentro de cada nivel.
pub fn ordered(spaces: &[Space]) -> Vec<&Space> {
    tree(spaces, false).into_iter().map(|(s, _)| s).collect()
}

/// El árbol de espacios en orden, con la profundidad de cada uno (0 = primer nivel). Con
/// `with_archived` salen también los archivados (para la pantalla de espacios). Un espacio cuyo
/// padre no existe sale como de primer nivel; los ciclos no se repiten.
pub fn tree(spaces: &[Space], with_archived: bool) -> Vec<(&Space, usize)> {
    let sort = |v: &mut Vec<&Space>| {
        v.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name)))
    };
    let exists = |id: &str| !id.is_empty() && spaces.iter().any(|s| s.id == id);
    let mut roots: Vec<&Space> = spaces.iter().filter(|s| !exists(&s.parent_id) || s.parent_id == s.id).collect();
    sort(&mut roots);
    let mut out: Vec<(&Space, usize)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    fn walk<'a>(
        s: &'a Space,
        depth: usize,
        spaces: &'a [Space],
        with_archived: bool,
        seen: &mut Vec<&'a str>,
        out: &mut Vec<(&'a Space, usize)>,
        sort: &dyn Fn(&mut Vec<&'a Space>),
    ) {
        if seen.contains(&s.id.as_str()) || (s.archived && !with_archived) {
            return;
        }
        seen.push(&s.id);
        out.push((s, depth));
        let mut kids: Vec<&Space> = spaces.iter().filter(|c| c.parent_id == s.id && c.id != s.id).collect();
        sort(&mut kids);
        for k in kids {
            walk(k, depth + 1, spaces, with_archived, seen, out, sort);
        }
    }
    for r in roots {
        walk(r, 0, spaces, with_archived, &mut seen, &mut out, &sort);
    }
    // Lo que quedó fuera por un ciclo (A dentro de B y B dentro de A) sale al final, sin sangría.
    if with_archived {
        for s in spaces {
            if !seen.contains(&s.id.as_str()) {
                seen.push(&s.id);
                out.push((s, 0));
            }
        }
    }
    out
}

/// El espacio y todas sus subdivisiones, a cualquier profundidad (sus ids).
pub fn with_descendants(spaces: &[Space], id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    let mut i = 0;
    while i < out.len() {
        let cur = out[i].clone();
        for s in spaces {
            if s.parent_id == cur && !out.contains(&s.id) {
                out.push(s.id.clone());
            }
        }
        i += 1;
    }
    out
}

/// La ruta de un espacio desde arriba («PBR › Lanzamiento»).
pub fn path_label(spaces: &[Space], id: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = spaces.iter().find(|s| s.id == id);
    while let Some(s) = cur {
        if parts.len() > 8 {
            break;
        }
        parts.push(if s.key.is_empty() { s.name.clone() } else { s.key.clone() });
        cur = spaces.iter().find(|p| !s.parent_id.is_empty() && p.id == s.parent_id && p.id != s.id);
    }
    parts.reverse();
    parts.join(" › ")
}

/// Revisa un espacio antes de guardarlo. Devuelve el problema en palabras, si lo hay: nombre
/// vacío, clave no válida o repetida, color desconocido, o un padre que no existe o que está dentro
/// del propio espacio.
pub fn validate(space: &Space, spaces: &[Space]) -> std::result::Result<(), String> {
    if space.name.trim().is_empty() {
        return Err("Ponle un nombre al espacio.".into());
    }
    let key = space.key.trim().to_ascii_uppercase();
    if !valid_key(&key) {
        return Err("La clave va de 2 a 4 letras o números y empieza por letra (por ejemplo GTC).".into());
    }
    if spaces.iter().any(|s| s.id != space.id && s.key.eq_ignore_ascii_case(&key)) {
        return Err(format!("Ya hay un espacio con la clave {key}."));
    }
    if !space.parent_id.is_empty() {
        if space.parent_id == space.id {
            return Err("Un espacio no puede ir dentro de sí mismo.".into());
        }
        if !spaces.iter().any(|s| s.id == space.parent_id) {
            return Err("El espacio padre ya no existe.".into());
        }
        if !space.id.is_empty() && with_descendants(spaces, &space.id).contains(&space.parent_id) {
            return Err("No puede ir dentro de una de sus propias subdivisiones.".into());
        }
    }
    Ok(())
}

/// El espacio del atajo `n` (1 = el primero de la barra).
pub fn by_shortcut(spaces: &[Space], n: usize) -> Option<&Space> {
    if n == 0 {
        return None;
    }
    ordered(spaces).get(n - 1).copied()
}

/// Si se puede facturar lo de este espacio (sin espacio, sí).
pub fn invoicing_allowed(spaces: &[Space], space_id: &str) -> bool {
    spaces.iter().find(|s| s.id == space_id).is_none_or(|s| s.invoicing)
}

/// Los datos de facturación que tocan a un espacio para un cliente, si el espacio los fija.
pub fn billing_profile_for<'a>(space: &Space, customer: &'a Customer) -> Option<&'a BillingProfile> {
    customer
        .billing_profiles
        .iter()
        .find(|b| !b.space_id.is_empty() && b.space_id == space.id)
        .or_else(|| customer.billing_profiles.iter().find(|b| !space.billing_profile_id.is_empty() && b.id == space.billing_profile_id))
}

/// La copia del cliente en un documento, con los datos fiscales del perfil puestos encima
/// (razón social como empresa, RIF, dirección y correo, si los tiene).
pub fn doc_customer_with(c: &Customer, b: &BillingProfile) -> crate::models::DocCustomer {
    let mut dc = crate::models::DocCustomer::of(c);
    let put = |dst: &mut String, v: &str| {
        if !v.trim().is_empty() {
            *dst = v.trim().to_string();
        }
    };
    put(&mut dc.company, &b.legal_name);
    put(&mut dc.tax_id, &b.tax_id);
    put(&mut dc.address, &b.address);
    put(&mut dc.email, &b.email);
    dc
}

/// El estado de cuenta de un cliente visto desde un espacio: solo las facturas de ese espacio (y
/// sus subdivisiones), con las cifras vueltas a sumar y, si el cliente tiene datos fiscales para
/// ese espacio, con esos datos en la cabecera (las tres empresas de un mismo cliente).
pub fn statement_in_space(st: &crate::models::CustomerStatement, spaces: &[Space], space_id: &str, projects: &[Project]) -> crate::models::CustomerStatement {
    use crate::finance::{convert, round2};
    let ids = with_descendants(spaces, space_id);
    let mut out = st.clone();
    out.invoices.retain(|d| ids.contains(&doc_space(d, projects)));
    let (mut total, mut paid, mut due) = (0.0, 0.0, 0.0);
    for inv in &out.invoices {
        let t = inv.totals();
        total += t.total;
        paid += t.paid;
        due += t.due;
    }
    out.total_invoiced_usd = round2(total);
    out.total_paid_usd = round2(paid);
    out.total_due_usd = round2(due);
    out.total_due_ves = round2(convert(out.total_due_usd, "USD", "VES", out.bcv_rate).unwrap_or(0.0));
    if let Some(space) = spaces.iter().find(|s| s.id == space_id)
        && let Some(b) = billing_profile_for(space, &st.customer)
    {
        let dc = doc_customer_with(&st.customer, b);
        out.customer.company = dc.company;
        out.customer.tax_id = dc.tax_id;
        out.customer.address = dc.address;
        out.customer.email = dc.email;
    }
    out
}

/// Las cifras de un espacio de primer nivel para «Por espacio» (Dinero › Cobros con «Todos»).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceFigures {
    pub space_id: String,
    /// Horas del mes (en minutos), sin el temporizador en marcha.
    pub minutes_month: f64,
    /// Cobrado este mes y por cobrar, en la moneda base.
    pub collected_month: f64,
    pub receivable: f64,
    /// Facturas abiertas que ya pasaron su vencimiento.
    pub late: usize,
    /// Gastado este mes y su presupuesto (0 = sin presupuesto).
    pub spent_month: f64,
    pub budget: f64,
}

/// Una fila por espacio de primer nivel (con lo de sus subdivisiones), en su orden.
pub fn figures_by_space(snap: &DashboardSnapshot, spaces: &[Space], settings: &crate::editor::Settings, today: &str) -> Vec<SpaceFigures> {
    use crate::dinero;
    let month = dinero::period_range("month", today).range;
    let mut tops: Vec<&Space> = spaces.iter().filter(|s| s.parent_id.is_empty() && !s.archived).collect();
    tops.sort_by(|a, b| a.order.total_cmp(&b.order));
    tops.into_iter()
        .map(|s| {
            let one = filter_snapshot_in(snap, &SpaceFilter::One(s.id.clone()), spaces, settings);
            let rec = dinero::receivable(&one.docs);
            let late = dinero::aging(&rec.open, today).iter().filter(|b| b.key != "ok").map(|b| b.n).sum();
            SpaceFigures {
                space_id: s.id.clone(),
                minutes_month: one.time_entries.iter().filter(|e| !e.running && dinero::within(&e.date, &month)).map(|e| e.minutes).sum(),
                collected_month: dinero::collected(&one.docs, &month).sum,
                receivable: rec.sum,
                late,
                spent_month: dinero::spent(&one.expenses, &month).sum,
                budget: s.monthly_budget,
            }
        })
        .collect()
}

/// Las cifras de un mes cerrado («Cierre del mes»), en la moneda base.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonthClose {
    pub minutes: f64,
    /// Facturas emitidas en el mes (por fecha de emisión).
    pub billed: f64,
    /// Pagos con fecha en el mes.
    pub collected: f64,
    pub spent: f64,
    /// Montos que no se pudieron pasar a la moneda base (sin tasa).
    pub skipped: usize,
}

/// Las cifras del mes `key` («2026-12») de un snapshot (ya filtrado por espacio si hace falta).
pub fn month_close(snap: &DashboardSnapshot, key: &str) -> MonthClose {
    use crate::dinero;
    let r = dinero::month_range(key);
    let billed_row = dinero::billed_and_collected(&snap.docs, 1, &format!("{key}-01"));
    let billed = billed_row.first().map_or(0.0, |m| m.billed);
    let col = dinero::collected(&snap.docs, &r);
    let sp = dinero::spent(&snap.expenses, &r);
    MonthClose {
        minutes: snap.time_entries.iter().filter(|e| !e.running && dinero::within(&e.date, &r)).map(|e| e.minutes).sum(),
        billed,
        collected: col.sum,
        spent: sp.sum,
        skipped: col.skipped + sp.skipped,
    }
}

/// «Copiar cierre del mes»: horas, facturado, cobrado, gastado y lo que queda del mes `key`, lo que
/// falta por cobrar hoy y, con `spaces` (la vista «Todos»), una línea por cada espacio de primer
/// nivel con movimiento. Los espacios que no facturan (GTC) solo llevan horas y gasto.
pub fn month_close_text(snap: &DashboardSnapshot, spaces: &[Space], settings: &crate::editor::Settings, key: &str, today: &str, scope: &str) -> String {
    use crate::dinero;
    use crate::models::{BASE_CURRENCY, money};
    use crate::work::duration_text;
    let m = |v: f64| money(v, BASE_CURRENCY);
    let c = month_close(snap, key);
    let scope = if scope.trim().is_empty() { String::new() } else { format!(" · {}", scope.trim()) };
    let month = dinero::month_text(key);
    let mut first = month.chars();
    let month = first.next().map(|f| f.to_lowercase().collect::<String>() + first.as_str()).unwrap_or_default();
    let mut out = vec![format!("Cierre de {month}{scope}")];
    out.push(format!("Horas: {}", duration_text(c.minutes)));
    out.push(format!("Facturado: {}", m(c.billed)));
    out.push(format!("Cobrado: {}", m(c.collected)));
    out.push(format!("Gastado: {}", m(c.spent)));
    out.push(format!("Queda: {} (cobrado menos gastado)", m(round2_local(c.collected - c.spent))));
    let rec = dinero::receivable(&snap.docs);
    if rec.sum > 0.004 {
        let late: usize = dinero::aging(&rec.open, today).iter().filter(|b| b.key != "ok").map(|b| b.n).sum();
        let tail = match late {
            0 => String::new(),
            1 => ", 1 factura atrasada".into(),
            n => format!(", {n} facturas atrasadas"),
        };
        out.push(format!("Por cobrar hoy: {}{tail}", m(rec.sum)));
    }
    if c.skipped > 0 {
        out.push(format!("{} montos sin tasa no se cuentan.", c.skipped));
    }
    let mut tops: Vec<&Space> = spaces.iter().filter(|s| s.parent_id.is_empty() && !s.archived).collect();
    tops.sort_by(|a, b| a.order.total_cmp(&b.order));
    let mut lines = Vec::new();
    for s in tops {
        let one = filter_snapshot_in(snap, &SpaceFilter::One(s.id.clone()), spaces, settings);
        let f = month_close(&one, key);
        if f.minutes < 0.5 && f.billed.abs() < 0.005 && f.collected.abs() < 0.005 && f.spent.abs() < 0.005 {
            continue;
        }
        let mut parts = vec![duration_text(f.minutes)];
        if s.invoicing {
            parts.push(format!("facturado {}", m(f.billed)));
            parts.push(format!("cobrado {}", m(f.collected)));
        }
        parts.push(format!("gastado {}", m(f.spent)));
        lines.push(format!("- {}: {}", s.name, parts.join(" · ")));
    }
    if !lines.is_empty() {
        out.push(String::new());
        out.push("Por espacio".into());
        out.extend(lines);
    }
    out.join("\n")
}

fn round2_local(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// El snapshot de un solo espacio: proyectos, tareas, horas, documentos, gastos, leads, campañas,
/// publicaciones y páginas de ese espacio, con sus cifras vueltas a calcular. Clientes, catálogo,
/// formas de cobro, proveedores, categorías y marcas se quedan todos (son del negocio entero).
/// Con «Todos» devuelve el snapshot tal cual.
pub fn filter_snapshot(snap: &DashboardSnapshot, filter: &SpaceFilter, settings: &crate::editor::Settings) -> DashboardSnapshot {
    filter_snapshot_in(snap, filter, &[], settings)
}

/// Como [`filter_snapshot`], y un espacio elegido incluye lo de sus subdivisiones.
pub fn filter_snapshot_in(
    snap: &DashboardSnapshot,
    filter: &SpaceFilter,
    spaces: &[Space],
    settings: &crate::editor::Settings,
) -> DashboardSnapshot {
    if filter.is_all() {
        return snap.clone();
    }
    let allowed: Vec<String> = match filter {
        SpaceFilter::One(id) => with_descendants(spaces, id),
        SpaceFilter::All => Vec::new(),
    };
    let ok = |space: String| !space.is_empty() && allowed.contains(&space);
    let projects: Vec<Project> = snap.projects.iter().filter(|p| ok(p.space_id())).cloned().collect();
    let tasks: Vec<Task> = snap.tasks.iter().filter(|t| ok(task_space(t, &snap.projects))).cloned().collect();
    let time_entries: Vec<TimeEntry> =
        snap.time_entries.iter().filter(|e| ok(entry_space(e, &snap.tasks, &snap.projects))).cloned().collect();
    let docs: Vec<DocRecord> = snap.docs.iter().filter(|d| ok(doc_space(d, &snap.projects))).cloned().collect();
    let expenses: Vec<Expense> = snap.expenses.iter().filter(|x| ok(x.space_id())).cloned().collect();
    let leads: Vec<Lead> = snap.leads.iter().filter(|l| ok(brand_space(l.space_id(), &l.brand_id, &snap.brands))).cloned().collect();
    let campaigns: Vec<Campaign> =
        snap.campaigns.iter().filter(|c| ok(brand_space(c.space_id(), &c.brand_id, &snap.brands))).cloned().collect();
    let posts: Vec<Post> = snap.posts.iter().filter(|p| ok(brand_space(p.space_id(), &p.brand_id, &snap.brands))).cloned().collect();
    let pages: Vec<Page> = snap.pages.iter().filter(|pg| ok(page_space(pg, &snap.projects))).cloned().collect();
    snapshot_totals(
        DashboardSnapshot {
            customers: snap.customers.clone(),
            leads,
            projects,
            tasks,
            time_entries,
            expenses,
            vendors: snap.vendors.clone(),
            categories: snap.categories.clone(),
            docs,
            catalog: snap.catalog.clone(),
            pay_templates: snap.pay_templates.clone(),
            campaigns,
            posts,
            brands: snap.brands.clone(),
            pages,
            ..Default::default()
        },
        settings,
    )
}

/// El espacio de una página: el de su proyecto; si no, el suyo.
pub fn page_space(page: &Page, projects: &[Project]) -> String {
    project_space(&page.project_id, projects).unwrap_or_else(|| page.space_id())
}

/// Lo que hay en un espacio, para decir si se puede quitar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpaceUsage {
    pub subspaces: usize,
    pub projects: usize,
    pub tasks: usize,
    pub time_entries: usize,
    pub docs: usize,
    pub expenses: usize,
    pub leads: usize,
    pub campaigns: usize,
    pub posts: usize,
    pub pages: usize,
    pub brands: usize,
}

impl SpaceUsage {
    pub fn is_empty(&self) -> bool {
        self.summary().is_empty()
    }

    /// «2 proyectos, 14 tareas y 1 subdivisión»; vacío si no hay nada.
    pub fn summary(&self) -> String {
        let items = [
            (self.subspaces, "subdivisión", "subdivisiones"),
            (self.projects, "proyecto", "proyectos"),
            (self.tasks, "tarea", "tareas"),
            (self.time_entries, "registro de horas", "registros de horas"),
            (self.docs, "documento", "documentos"),
            (self.expenses, "gasto", "gastos"),
            (self.leads, "lead", "leads"),
            (self.campaigns, "campaña", "campañas"),
            (self.posts, "publicación", "publicaciones"),
            (self.pages, "página", "páginas"),
            (self.brands, "marca", "marcas"),
        ];
        let parts: Vec<String> =
            items.iter().filter(|(n, _, _)| *n > 0).map(|(n, one, many)| format!("{n} {}", if *n == 1 { one } else { many })).collect();
        match parts.len() {
            0 => String::new(),
            1 => parts[0].clone(),
            _ => format!("{} y {}", parts[..parts.len() - 1].join(", "), parts[parts.len() - 1]),
        }
    }
}

/* ── Guardar ─────────────────────────────────────────────────────────── */

impl LocalDb {
    pub fn list_spaces(&self) -> Result<Vec<Space>> {
        let mut out = Vec::new();
        for v in self.list_crm_rows(SPACES_TABLE)? {
            if let Ok(s) = serde_json::from_value::<Space>(v) {
                out.push(s);
            }
        }
        Ok(out)
    }

    pub fn save_space(&self, mut s: Space) -> Result<Space> {
        if s.id.is_empty() {
            s.id = gen_crm_id("spc");
        }
        s.key = s.key.trim().to_ascii_uppercase();
        let now = now_iso();
        if s.created_at.is_empty() {
            s.created_at = now.clone();
        }
        s.updated_at = now;
        self.upsert_crm_local(SPACES_TABLE, &s.id, &serde_json::to_value(&s)?)?;
        Ok(s)
    }

    /// Crea los cinco espacios de partida si aún no hay ninguno (ni siquiera borrado), y deja las
    /// marcas propias sin espacio en el Estudio. Devuelve cuántos espacios creó.
    pub fn ensure_spaces(&self) -> Result<usize> {
        let mut created = 0;
        if self.list_spaces()?.is_empty() && !self.has_any_crm_row(SPACES_TABLE)? {
            // Solo en este equipo y sin ponerlos en la cola: el servidor ya los crea con los mismos
            // ids en su migración, y el primer pull los deja como estén allí.
            let now = now_iso();
            for mut s in default_spaces() {
                s.created_at = now.clone();
                s.updated_at = now.clone();
                self.apply_remote_crm_row(SPACES_TABLE, &s.id, &serde_json::to_value(&s)?, "", None)?;
                created += 1;
            }
        }
        for mut b in self.list_brands()? {
            if b.space_id().is_empty() {
                b.set_space_id(SPACE_SCH);
                self.save_brand(b)?;
            }
        }
        Ok(created)
    }

    /// Cambia el espacio de un proyecto y lleva con él sus tareas y sus horas (las filas guardan su
    /// espacio para que las reglas de acceso del servidor las vean en el sitio correcto).
    pub fn set_project_space(&self, project_id: &str, space_id: &str) -> Result<Option<Project>> {
        let Some(mut p) = self.list_projects()?.into_iter().find(|p| p.id == project_id) else {
            return Ok(None);
        };
        if p.space_id() != space_id {
            p.set_space_id(space_id);
            p = self.save_project(p)?;
        }
        for mut t in self.list_tasks()?.into_iter().filter(|t| t.project_id == project_id) {
            if t.space_id() != space_id {
                t.set_space_id(space_id);
                self.save_task(t)?;
            }
        }
        for mut e in self.list_time_entries()?.into_iter().filter(|e| e.project_id == project_id) {
            if e.space_id() != space_id {
                e.set_space_id(space_id);
                self.save_time_entry(e)?;
            }
        }
        for mut d in self.list_docs()?.into_iter().filter(|d| d.project_id == project_id) {
            if d.space_id() != space_id {
                d.set_space_id(space_id);
                self.save_doc(d)?;
            }
        }
        Ok(Some(p))
    }

    /// Pone en cada tarea, horas y documento con proyecto el espacio de su proyecto, si falta o no
    /// coincide. Se llama al abrir la app; devuelve cuántas filas cambió.
    pub fn align_spaces(&self) -> Result<usize> {
        let projects = self.list_projects()?;
        let tasks = self.list_tasks()?;
        let mut changed = 0;
        for t in &tasks {
            let want = task_space(t, &projects);
            if !want.is_empty() && t.space_id() != want {
                let mut t = t.clone();
                t.set_space_id(&want);
                self.save_task(t)?;
                changed += 1;
            }
        }
        for e in self.list_time_entries()? {
            let want = entry_space(&e, &tasks, &projects);
            if !want.is_empty() && e.space_id() != want {
                let mut e = e;
                e.set_space_id(&want);
                self.save_time_entry(e)?;
                changed += 1;
            }
        }
        for d in self.list_docs()? {
            let want = doc_space(&d, &projects);
            if !want.is_empty() && d.space_id() != want {
                let mut d = d;
                d.set_space_id(&want);
                self.save_doc(d)?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Crea o cambia un espacio después de revisarlo con [`validate`].
    pub fn save_space_checked(&self, mut s: Space) -> std::result::Result<Space, String> {
        s.name = s.name.trim().to_string();
        s.key = s.key.trim().to_ascii_uppercase();
        if !s.color.is_empty() && !SPACE_COLORS.contains(&s.color.as_str()) {
            s.color = "gray".into();
        }
        let spaces = self.list_spaces().map_err(|e| e.to_string())?;
        validate(&s, &spaces)?;
        self.save_space(s).map_err(|e| e.to_string())
    }

    /// Archiva o recupera un espacio. Archivado deja de salir en la barra, en los menús y en los
    /// atajos (con sus subdivisiones), pero lo suyo se sigue viendo con «Todos».
    pub fn set_space_archived(&self, id: &str, archived: bool) -> Result<Option<Space>> {
        let Some(mut s) = self.list_spaces()?.into_iter().find(|s| s.id == id) else { return Ok(None) };
        if s.archived == archived {
            return Ok(Some(s));
        }
        s.archived = archived;
        Ok(Some(self.save_space(s)?))
    }

    /// Qué hay guardado en un espacio (sin contar sus subdivisiones).
    pub fn space_usage(&self, id: &str) -> Result<SpaceUsage> {
        let own = |sid: String| sid == id;
        let projects = self.list_projects()?;
        Ok(SpaceUsage {
            subspaces: self.list_spaces()?.iter().filter(|s| s.parent_id == id && s.id != id).count(),
            projects: projects.iter().filter(|p| own(p.space_id())).count(),
            tasks: self.list_tasks()?.iter().filter(|t| own(task_space(t, &projects))).count(),
            time_entries: self.list_time_entries()?.iter().filter(|e| own(e.space_id())).count(),
            docs: self.list_docs()?.iter().filter(|d| own(doc_space(d, &projects))).count(),
            expenses: self.list_expenses()?.iter().filter(|x| own(x.space_id())).count(),
            leads: self.list_leads()?.iter().filter(|l| own(l.space_id())).count(),
            campaigns: self.list_campaigns()?.iter().filter(|c| own(c.space_id())).count(),
            posts: self.list_posts()?.iter().filter(|x| own(x.space_id())).count(),
            pages: self.list_pages()?.iter().filter(|pg| own(page_space(pg, &projects))).count(),
            brands: self.list_brands()?.iter().filter(|b| own(b.space_id())).count(),
        })
    }

    /// Pasa todo lo de un espacio a otro: proyectos (con sus tareas, horas y documentos), lo suelto,
    /// gastos, leads, campañas, publicaciones, páginas, marcas y subdivisiones. Devuelve cuántas
    /// filas cambió. `to` no puede ser el mismo espacio ni una de sus subdivisiones.
    pub fn move_space_contents(&self, from: &str, to: &str) -> std::result::Result<usize, String> {
        let spaces = self.list_spaces().map_err(|e| e.to_string())?;
        if from.is_empty() || from == to || with_descendants(&spaces, from).iter().any(|s| s == to) {
            return Err("Elige otro espacio que no esté dentro de este.".into());
        }
        if !to.is_empty() && !spaces.iter().any(|s| s.id == to) {
            return Err("Ese espacio ya no existe.".into());
        }
        self.move_space_rows(from, to, &spaces).map_err(|e| e.to_string())
    }

    fn move_space_rows(&self, from: &str, to: &str, spaces: &[Space]) -> Result<usize> {
        let mut n = 0;
        for p in self.list_projects()?.into_iter().filter(|p| p.space_id() == from) {
            self.set_project_space(&p.id, to)?;
            n += 1;
        }
        macro_rules! move_own {
            ($list:ident, $save:ident) => {
                for mut x in self.$list()?.into_iter().filter(|x| x.space_id() == from) {
                    x.set_space_id(to);
                    self.$save(x)?;
                    n += 1;
                }
            };
        }
        move_own!(list_tasks, save_task);
        move_own!(list_time_entries, save_time_entry);
        move_own!(list_docs, save_doc);
        move_own!(list_expenses, save_expense);
        move_own!(list_leads, save_lead);
        move_own!(list_campaigns, save_campaign);
        move_own!(list_posts, save_post);
        move_own!(list_pages, save_page);
        move_own!(list_brands, save_brand);
        for mut s in spaces.iter().filter(|s| s.parent_id == from && s.id != from).cloned() {
            s.parent_id = to.to_string();
            self.save_space(s)?;
            n += 1;
        }
        Ok(n)
    }

    /// Quita un espacio. Solo si está vacío (ver [`LocalDb::space_usage`]); si no, primero hay que
    /// pasar lo suyo a otro con [`LocalDb::move_space_contents`]. Los datos de facturación de un
    /// cliente atados a él se quedan en el cliente, sin espacio.
    pub fn delete_space(&self, id: &str) -> std::result::Result<(), String> {
        let usage = self.space_usage(id).map_err(|e| e.to_string())?;
        if !usage.is_empty() {
            return Err(format!("Antes de quitarlo, pasa a otro espacio lo que tiene: {}.", usage.summary()));
        }
        for mut c in self.list_customers().map_err(|e| e.to_string())? {
            if c.billing_profiles.iter().any(|b| b.space_id == id) {
                for b in c.billing_profiles.iter_mut().filter(|b| b.space_id == id) {
                    b.space_id.clear();
                }
                self.save_customer(c).map_err(|e| e.to_string())?;
            }
        }
        if self.load_space_filter() == SpaceFilter::One(id.into()) {
            let _ = self.save_space_filter(&SpaceFilter::All);
        }
        self.delete_crm_local(SPACES_TABLE, id).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_space_filter(&self) -> SpaceFilter {
        SpaceFilter::from_saved(&self.get_meta(FILTER_META_KEY).ok().flatten().unwrap_or_default())
    }

    pub fn save_space_filter(&self, f: &SpaceFilter) -> Result<()> {
        self.set_meta(FILTER_META_KEY, f.saved())
    }

    /// Si la fila aún no existe en este equipo (sin id, o con un id que se acaba de inventar).
    pub(crate) fn is_new_row(&self, tbl: &str, id: &str) -> bool {
        id.is_empty() || self.get_crm_row(tbl, id).ok().flatten().is_none()
    }

    /// Para un documento nuevo de un cliente con datos fiscales por espacio: copia los del espacio.
    pub(crate) fn apply_billing_profile(&self, d: &mut DocRecord) -> Result<()> {
        if d.customer_id.is_empty() {
            return Ok(());
        }
        let Some(c) = self.list_customers()?.into_iter().find(|c| c.id == d.customer_id) else { return Ok(()) };
        if c.billing_profiles.is_empty() {
            return Ok(());
        }
        let space_id = doc_space(d, &self.list_projects()?);
        let spaces = self.list_spaces()?;
        if let Some(sp) = spaces.iter().find(|s| s.id == space_id)
            && let Some(b) = billing_profile_for(sp, &c)
        {
            d.customer = Some(doc_customer_with(&c, b));
        }
        Ok(())
    }

    /// Una tarea o unas horas nuevas de un proyecto llevan el espacio de ese proyecto, como
    /// hace `move_task`; el del filtro queda solo para lo que no tiene proyecto.
    pub(crate) fn stamp_project_space<T: Spaced>(&self, x: &mut T, project_id: &str) {
        if !x.space_id().is_empty() || project_id.is_empty() {
            return;
        }
        let space = self.list_projects().ok().and_then(|l| l.iter().find(|p| p.id == project_id).map(Spaced::space_id)).unwrap_or_default();
        if !space.is_empty() {
            x.set_space_id(&space);
        }
    }

    /// Pone el espacio que se está viendo a algo nuevo que no traiga uno, para que no
    /// desaparezca de la vista nada más crearlo.
    pub(crate) fn stamp_new_space<T: Spaced>(&self, x: &mut T) {
        if x.space_id().is_empty()
            && let SpaceFilter::One(s) = self.load_space_filter()
        {
            x.set_space_id(&s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::today_iso;

    fn project(id: &str, space: &str) -> Project {
        let mut p = Project { id: id.into(), name: id.into(), ..Default::default() };
        p.set_space_id(space);
        p
    }

    #[test]
    fn defaults_match_the_decision() {
        let list = default_spaces();
        let keys: Vec<&str> = list.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["GTC", "PBR", "FFH", "TSM", "SCH"]);
        assert!(!list[0].invoicing, "GTC: solo tareas y horas");
        assert!(list[1..].iter().all(|s| s.invoicing));
        assert_eq!(list.iter().filter(|s| s.group == PATRICIO_GROUP).count(), 3);
        assert!(list[4].internal);
        assert!(list.iter().all(|s| valid_key(&s.key)));
    }

    #[test]
    fn statements_split_by_space_with_its_billing_data() {
        use crate::models::{CustomerStatement, DocLineItem};
        let inv = |id: &str, space: &str, price: f64| {
            let mut d = DocRecord { id: id.into(), doc_type: "invoice".into(), status: "sent".into(), customer_id: "pat".into(), currency: "USD".into(), items: vec![DocLineItem { name: "x".into(), qty: 1.0, price, ..Default::default() }], ..Default::default() };
            d.set_space_id(space);
            d
        };
        let mut customer = Customer { id: "pat".into(), name: "Patricio".into(), company: "Personal".into(), ..Default::default() };
        customer.billing_profiles.push(BillingProfile { id: "bp1".into(), legal_name: "FisioForHealth C.A.".into(), tax_id: "J-1".into(), space_id: SPACE_FFH.into(), ..Default::default() });
        let invoices = vec![inv("a", SPACE_PBR, 100.0), inv("b", SPACE_FFH, 40.0), inv("c", SPACE_FFH, 60.0)];
        let st = CustomerStatement { customer, invoices, total_invoiced_usd: 200.0, total_paid_usd: 0.0, total_due_usd: 200.0, bcv_rate: 0.0, total_due_ves: 0.0 };
        let spaces = default_spaces();
        let ffh = statement_in_space(&st, &spaces, SPACE_FFH, &[]);
        assert_eq!(ffh.invoices.len(), 2);
        assert_eq!((ffh.total_invoiced_usd, ffh.total_due_usd), (100.0, 100.0));
        assert_eq!((ffh.customer.company.as_str(), ffh.customer.tax_id.as_str()), ("FisioForHealth C.A.", "J-1"));
        let pbr = statement_in_space(&st, &spaces, SPACE_PBR, &[]);
        assert_eq!(pbr.total_due_usd, 100.0);
        assert_eq!(pbr.customer.company, "Personal", "sin datos para PBR, los del cliente");
    }

    #[test]
    fn figures_by_space_add_up_each_front() {
        use crate::models::DocLineItem;
        let today = "2026-12-11";
        let projects = vec![project("p1", SPACE_GTC)];
        let mut late = DocRecord { id: "a".into(), doc_type: "invoice".into(), status: "sent".into(), currency: "USD".into(), issue_date: "2026-11-01".into(), due_date: Some("2026-11-15".into()), items: vec![DocLineItem { name: "x".into(), qty: 1.0, price: 100.0, ..Default::default() }], ..Default::default() };
        late.set_space_id(SPACE_FFH);
        let time = vec![
            TimeEntry { id: "t1".into(), project_id: "p1".into(), date: "2026-12-02".into(), minutes: 90.0, ..Default::default() },
            TimeEntry { id: "t2".into(), project_id: "p1".into(), date: "2026-11-30".into(), minutes: 30.0, ..Default::default() },
        ];
        let snap = DashboardSnapshot { projects, time_entries: time, docs: vec![late], ..Default::default() };
        let spaces = default_spaces();
        let rows = figures_by_space(&snap, &spaces, &Default::default(), today);
        let of = |id: &str| rows.iter().find(|r| r.space_id == id).cloned().unwrap_or_default();
        assert_eq!(rows.len(), spaces.iter().filter(|s| s.parent_id.is_empty() && !s.archived).count());
        assert_eq!(of(SPACE_GTC).minutes_month, 90.0, "solo las horas de diciembre");
        assert_eq!((of(SPACE_FFH).receivable, of(SPACE_FFH).late), (100.0, 1));
        assert_eq!(of(SPACE_PBR), SpaceFigures { space_id: SPACE_PBR.into(), ..Default::default() });
    }

    #[test]
    fn month_close_counts_the_month_and_names_each_front() {
        use crate::models::{DocLineItem, DocPaymentRecord};
        let today = "2026-12-11";
        let projects = vec![project("p1", SPACE_GTC), project("p2", SPACE_FFH)];
        let mut inv = DocRecord {
            id: "a".into(),
            number: "F-0001".into(),
            doc_type: "invoice".into(),
            status: "sent".into(),
            currency: "USD".into(),
            issue_date: "2026-12-01".into(),
            due_date: Some("2026-12-05".into()),
            items: vec![DocLineItem { name: "x".into(), qty: 1.0, price: 300.0, ..Default::default() }],
            payments: vec![DocPaymentRecord { id: "pay".into(), amount: 100.0, date: "2026-12-03".into(), ..Default::default() }],
            ..Default::default()
        };
        inv.set_space_id(SPACE_FFH);
        let time = vec![
            TimeEntry { id: "t1".into(), project_id: "p1".into(), date: "2026-12-02".into(), minutes: 90.0, ..Default::default() },
            TimeEntry { id: "t2".into(), project_id: "p1".into(), date: "2026-11-30".into(), minutes: 30.0, ..Default::default() },
        ];
        let snap = DashboardSnapshot { projects, time_entries: time, docs: vec![inv], ..Default::default() };
        let c = month_close(&snap, "2026-12");
        assert_eq!((c.minutes, c.billed, c.collected), (90.0, 300.0, 100.0));
        let text = month_close_text(&snap, &default_spaces(), &Default::default(), "2026-12", today, "");
        assert!(text.starts_with("Cierre de diciembre de 2026\nHoras: 1 h 30 min"), "{text}");
        assert!(text.contains("Queda: $100"), "{text}");
        assert!(text.contains("Por cobrar hoy: $200") && text.contains("1 factura atrasada"), "{text}");
        assert!(text.contains("Por espacio"), "{text}");
        // GTC no factura: solo horas y gasto. Los espacios sin movimiento no salen.
        let gtc = text.lines().find(|l| l.contains("1 h 30 min ·")).unwrap_or_default();
        assert!(!gtc.contains("facturado") && gtc.contains("gastado"), "{gtc}");
        assert!(text.lines().any(|l| l.contains("facturado $300")), "{text}");
        assert_eq!(text.lines().filter(|l| l.starts_with("- ")).count(), 2, "{text}");
        // Sin lista de espacios (un espacio elegido): sin «Por espacio».
        assert!(!month_close_text(&snap, &[], &Default::default(), "2026-12", today, "FFH").contains("Por espacio"));
    }

    #[test]
    fn keys() {
        assert!(valid_key("GTC") && valid_key("P2") && !valid_key("g") && !valid_key("2AB") && !valid_key("ABCDE"));
        assert_eq!(key_from("Lion Fitness", &[]), "LF");
        assert_eq!(key_from("Estudio", &[]), "EST");
        assert_eq!(key_from("Física Ñandú", &[]), "FN");
        assert_eq!(key_from("Estudio", &["EST".into()]), "EST2");
    }

    #[test]
    fn rows_inherit_the_project_space() {
        let projects = vec![project("p1", SPACE_PBR), project("p2", "")];
        let mut loose = Task { id: "t0".into(), ..Default::default() };
        loose.set_space_id(SPACE_GTC);
        let in_p1 = Task { id: "t1".into(), project_id: "p1".into(), ..Default::default() };
        let mut in_p2 = Task { id: "t2".into(), project_id: "p2".into(), ..Default::default() };
        in_p2.set_space_id(SPACE_TSM);
        assert_eq!(task_space(&loose, &projects), SPACE_GTC);
        assert_eq!(task_space(&in_p1, &projects), SPACE_PBR);
        assert_eq!(task_space(&in_p2, &projects), SPACE_TSM, "proyecto sin espacio: el de la tarea");

        let tasks = vec![loose.clone(), in_p1.clone()];
        let e = TimeEntry { id: "e".into(), task_id: "t0".into(), ..Default::default() };
        assert_eq!(entry_space(&e, &tasks, &projects), SPACE_GTC);
        let e = TimeEntry { id: "e".into(), project_id: "p1".into(), task_id: "t0".into(), ..Default::default() };
        assert_eq!(entry_space(&e, &tasks, &projects), SPACE_PBR);
    }

    #[test]
    fn spaced_roundtrip_keeps_json_without_space() {
        let mut p = Project { id: "p".into(), ..Default::default() };
        let before = serde_json::to_value(&p).unwrap();
        assert!(before.get(SPACE_FIELD).is_none());
        p.set_space_id(SPACE_FFH);
        assert_eq!(serde_json::to_value(&p).unwrap()[SPACE_FIELD], SPACE_FFH);
        p.set_space_id("");
        assert_eq!(serde_json::to_value(&p).unwrap(), before);

        let mut l = Lead { id: "l".into(), ..Default::default() };
        assert!(serde_json::to_value(&l).unwrap().get(SPACE_FIELD).is_none());
        l.set_space_id(SPACE_SCH);
        let back: Lead = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        assert_eq!(back.space_id(), SPACE_SCH);
    }

    #[test]
    fn brand_fallback() {
        let mut b = Brand { id: "b1".into(), ..Default::default() };
        b.set_space_id(SPACE_SCH);
        let brands = vec![b];
        assert_eq!(brand_space(String::new(), "b1", &brands), SPACE_SCH);
        assert_eq!(brand_space(SPACE_GTC.into(), "b1", &brands), SPACE_GTC);
        assert_eq!(brand_space(String::new(), "", &brands), "");
    }

    #[test]
    fn filter() {
        let all = SpaceFilter::All;
        let one = SpaceFilter::One(SPACE_GTC.into());
        assert!(all.allows("") && all.allows(SPACE_PBR));
        assert!(one.allows(SPACE_GTC) && !one.allows("") && !one.allows(SPACE_PBR));
        assert_eq!(SpaceFilter::from_saved(one.saved()), one);
        assert_eq!(SpaceFilter::from_saved(""), all);
        let spaces = default_spaces();
        assert_eq!(by_shortcut(&spaces, 1).map(|s| s.key.as_str()), Some("GTC"));
        assert_eq!(by_shortcut(&spaces, 5).map(|s| s.key.as_str()), Some("SCH"));
        assert!(by_shortcut(&spaces, 6).is_none() && by_shortcut(&spaces, 0).is_none());
        assert!(!invoicing_allowed(&spaces, SPACE_GTC) && invoicing_allowed(&spaces, SPACE_PBR) && invoicing_allowed(&spaces, ""));
    }

    #[test]
    fn billing_profile_per_space() {
        let customer = Customer {
            id: "c1".into(),
            name: "Patricio Fernández".into(),
            billing_profiles: vec![
                BillingProfile { id: "bp_pbr".into(), label: "Patryk BioHacker".into(), ..Default::default() },
                BillingProfile { id: "bp_ffh".into(), label: "FisioForHealth".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        let mut ffh = default_spaces().remove(2);
        assert!(billing_profile_for(&ffh, &customer).is_none());
        ffh.billing_profile_id = "bp_ffh".into();
        assert_eq!(billing_profile_for(&ffh, &customer).map(|b| b.label.as_str()), Some("FisioForHealth"));
        let json = serde_json::to_value(&customer).unwrap();
        assert_eq!(json["billingProfiles"][1]["id"], "bp_ffh");
        let plain = serde_json::to_value(Customer { id: "c2".into(), ..Default::default() }).unwrap();
        assert!(plain.get("billingProfiles").is_none());
    }

    #[test]
    fn db_seed_move_and_align() {
        let db = LocalDb::open_in_memory().unwrap();
        assert_eq!(db.ensure_spaces().unwrap(), 5);
        assert_eq!(db.ensure_spaces().unwrap(), 0, "no se duplican");
        assert_eq!(db.list_spaces().unwrap().len(), 5);

        let p = db.save_project(Project { id: "proj01".into(), name: "Web".into(), ..Default::default() }).unwrap();
        db.save_task(Task { id: "task01".into(), project_id: p.id.clone(), ..Default::default() }).unwrap();
        db.save_time_entry(TimeEntry { id: "time01".into(), project_id: p.id.clone(), minutes: 30.0, ..Default::default() }).unwrap();
        db.set_project_space(&p.id, SPACE_PBR).unwrap();
        assert_eq!(db.list_tasks().unwrap()[0].space_id(), SPACE_PBR);
        assert_eq!(db.list_time_entries().unwrap()[0].space_id(), SPACE_PBR);

        // Una tarea que llegó sin espacio se alinea con su proyecto.
        // (Al crearla ya toma el del proyecto, así que llega «sin espacio» como lo haría al sincronizar.)
        db.save_task(Task { id: "task02".into(), ..Default::default() }).unwrap();
        db.save_task(Task { id: "task02".into(), project_id: p.id.clone(), ..Default::default() }).unwrap();
        assert_eq!(db.align_spaces().unwrap(), 1);
        assert!(db.list_tasks().unwrap().iter().all(|t| t.space_id() == SPACE_PBR));

        let mut gasto = Expense { id: "exp001".into(), title: "Meta Ads".into(), amount: 50.0, currency: "USD".into(), date: today_iso(), ..Default::default() };
        gasto.set_space_id(SPACE_GTC);
        db.save_expense(gasto).unwrap();
        let snap = db.dashboard_snapshot().unwrap();
        let settings = db.load_settings().unwrap();
        let pbr = filter_snapshot(&snap, &SpaceFilter::One(SPACE_PBR.into()), &settings);
        assert_eq!((pbr.projects.len(), pbr.tasks.len(), pbr.time_entries.len(), pbr.expenses.len()), (1, 2, 1, 0));
        let gtc = filter_snapshot(&snap, &SpaceFilter::One(SPACE_GTC.into()), &settings);
        assert_eq!((gtc.projects.len(), gtc.tasks.len(), gtc.expenses.len()), (0, 0, 1));
        assert_eq!(gtc.total_expenses, 50.0);
        assert_eq!(filter_snapshot(&snap, &SpaceFilter::All, &settings).tasks.len(), 2);

        db.save_space_filter(&SpaceFilter::One(SPACE_FFH.into())).unwrap();
        let nuevo = db.save_project(Project { name: "Web FFH".into(), ..Default::default() }).unwrap();
        assert_eq!(nuevo.space_id(), SPACE_FFH);
        let suelta = db.save_task(Task { title: "Llamar".into(), ..Default::default() }).unwrap();
        assert_eq!(suelta.space_id(), SPACE_FFH);

        // Con otro espacio a la vista, la tarea y las horas de un proyecto van con el proyecto.
        db.save_space_filter(&SpaceFilter::One(SPACE_PBR.into())).unwrap();
        let de_ffh = db.save_task(Task { title: "Maqueta".into(), project_id: nuevo.id.clone(), ..Default::default() }).unwrap();
        assert_eq!(de_ffh.space_id(), SPACE_FFH);
        let horas = db.save_time_entry(TimeEntry { project_id: nuevo.id.clone(), minutes: 30.0, ..Default::default() }).unwrap();
        assert_eq!(horas.space_id(), SPACE_FFH);

        db.save_space_filter(&SpaceFilter::One(SPACE_GTC.into())).unwrap();
        assert_eq!(db.load_space_filter(), SpaceFilter::One(SPACE_GTC.into()));
    }

    #[test]
    fn spaces_wait_for_the_server_before_syncing() {
        let db = LocalDb::open_in_memory().unwrap();
        db.ensure_spaces().unwrap();
        // Los cinco de inicio no van a la cola: el servidor los crea igual.
        assert_eq!(db.list_spaces().unwrap().len(), 5);
        assert!(db.list_outbox("crm").unwrap().iter().all(|i| i.tbl != SPACES_TABLE));
        let mut gtc = db.list_spaces().unwrap().into_iter().find(|s| s.id == SPACE_GTC).unwrap();
        gtc.name = "GTC".into();
        db.save_space(gtc).unwrap();
        db.save_project(Project { name: "Web".into(), ..Default::default() }).unwrap();
        // Sin la migración en el servidor, el cambio del espacio espera y el proyecto sale.
        let tbls: Vec<String> = crate::sync::pushable_outbox(&db).unwrap().into_iter().map(|i| i.tbl).collect();
        assert_eq!(tbls, vec!["crm_projects".to_string()]);
        db.set_meta(SPACES_READY_META_KEY, "1").unwrap();
        assert_eq!(crate::sync::pushable_outbox(&db).unwrap().len(), 2);
    }

    #[test]
    fn patricio_invoices_carry_the_space_billing_data() {
        let db = LocalDb::open_in_memory().unwrap();
        db.ensure_spaces().unwrap();
        let mut c = Customer { id: "cus_pat".into(), name: "Patricio Fernández".into(), tax_id: "V-1".into(), ..Default::default() };
        c.billing_profiles = vec![
            BillingProfile { id: "bp1".into(), label: "PBR".into(), legal_name: "Patryk BioHacker LLC".into(), tax_id: "J-111".into(), space_id: SPACE_PBR.into(), ..Default::default() },
            BillingProfile { id: "bp2".into(), label: "FFH".into(), legal_name: "FisioForHealth C.A.".into(), tax_id: "J-222".into(), space_id: SPACE_FFH.into(), ..Default::default() },
        ];
        db.save_customer(c.clone()).unwrap();
        let ffh = db.save_project(project("prj_ffh", SPACE_FFH)).unwrap();
        // Un documento con id ya inventado (como los del editor) también cuenta como nuevo.
        let doc = DocRecord { id: "doc_x".into(), doc_type: "invoice".into(), customer_id: c.id.clone(), project_id: ffh.id.clone(), customer: Some(crate::models::DocCustomer::of(&c)), ..Default::default() };
        let saved = db.save_doc(doc).unwrap();
        let dc = saved.customer.clone().unwrap();
        assert_eq!((dc.company.as_str(), dc.tax_id.as_str()), ("FisioForHealth C.A.", "J-222"));
        // Al volver a guardarlo no se pisan los cambios hechos a mano.
        let mut again = saved.clone();
        again.customer.as_mut().unwrap().tax_id = "J-999".into();
        assert_eq!(db.save_doc(again).unwrap().customer.unwrap().tax_id, "J-999");
        // Sin espacio con perfil, quedan los datos del cliente.
        let plain = db.save_doc(DocRecord { doc_type: "invoice".into(), customer_id: c.id.clone(), customer: Some(crate::models::DocCustomer::of(&c)), ..Default::default() }).unwrap();
        assert_eq!(plain.customer.unwrap().tax_id, "V-1");
    }
    fn sub(id: &str, key: &str, parent: &str) -> Space {
        Space { id: id.into(), key: key.into(), name: key.into(), parent_id: parent.into(), ..Default::default() }
    }

    #[test]
    fn subspaces_tree_and_filter() {
        let mut spaces = default_spaces();
        spaces.push(sub("space_lan", "LAN", SPACE_PBR));
        spaces.push(sub("space_lan2", "LAN2", "space_lan"));
        let mut old = sub("space_old", "OLD", SPACE_PBR);
        old.archived = true;
        spaces.push(old);
        let keys: Vec<(&str, usize)> = tree(&spaces, false).iter().map(|(s, d)| (s.key.as_str(), *d)).collect();
        assert_eq!(keys, [("GTC", 0), ("PBR", 0), ("LAN", 1), ("LAN2", 2), ("FFH", 0), ("TSM", 0), ("SCH", 0)]);
        assert_eq!(tree(&spaces, true).len(), 8, "la pantalla de espacios ve también los archivados");
        assert_eq!(by_shortcut(&spaces, 3).map(|s| s.key.as_str()), Some("LAN"));
        assert_eq!(path_label(&spaces, "space_lan2"), "PBR › LAN › LAN2");

        let pbr = SpaceFilter::One(SPACE_PBR.into());
        assert!(pbr.allows_in(&spaces, "space_lan2") && !pbr.allows_in(&spaces, SPACE_FFH) && !pbr.allows_in(&spaces, ""));
        let lan = SpaceFilter::One("space_lan".into());
        assert!(!lan.allows_in(&spaces, SPACE_PBR), "un hijo no ve lo del padre");

        let snap = DashboardSnapshot {
            projects: vec![project("p1", SPACE_PBR), project("p2", "space_lan2"), project("p3", SPACE_FFH)],
            ..Default::default()
        };
        let settings = crate::editor::Settings::default();
        assert_eq!(filter_snapshot_in(&snap, &pbr, &spaces, &settings).projects.len(), 2);
        assert_eq!(filter_snapshot_in(&snap, &lan, &spaces, &settings).projects.len(), 1);
    }

    #[test]
    fn validate_and_child_defaults() {
        let mut spaces = default_spaces();
        spaces.push(sub("space_lan", "LAN", SPACE_PBR));
        let gtc = spaces[0].clone();
        let child = Space::child_of(&gtc);
        assert_eq!((child.parent_id.as_str(), child.invoicing), (SPACE_GTC, false), "hereda «sin facturar»");
        assert!(validate(&Space { name: "Nuevo".into(), key: "GTC".into(), ..Default::default() }, &spaces).unwrap_err().contains("GTC"));
        assert!(validate(&Space { name: " ".into(), key: "NUE".into(), ..Default::default() }, &spaces).is_err());
        assert!(validate(&Space { name: "Nuevo".into(), key: "x".into(), ..Default::default() }, &spaces).is_err());
        assert!(validate(&Space { name: "Nuevo".into(), key: "NUE".into(), parent_id: "nada".into(), ..Default::default() }, &spaces).is_err());
        let mut pbr = spaces[1].clone();
        pbr.parent_id = "space_lan".into();
        assert!(validate(&pbr, &spaces).unwrap_err().contains("subdivisiones"), "sin ciclos");
        let mut renamed = spaces[1].clone();
        renamed.name = "Patryk BioHacker Pro".into();
        assert!(validate(&renamed, &spaces).is_ok(), "editar sin cambiar la clave no choca consigo mismo");
    }

    #[test]
    fn create_archive_move_and_delete() {
        let db = LocalDb::open_in_memory().unwrap();
        db.ensure_spaces().unwrap();
        let pbr = db.list_spaces().unwrap().into_iter().find(|s| s.id == SPACE_PBR).unwrap();
        let mut lan = Space::child_of(&pbr);
        lan.name = "Lanzamiento".into();
        lan.key = "lan".into();
        let lan = db.save_space_checked(lan).unwrap();
        assert_eq!(lan.key, "LAN");
        assert!(db.save_space_checked(Space { name: "Otro".into(), key: "LAN".into(), ..Default::default() }).is_err());

        let p = db.save_project(project("", &lan.id)).unwrap();
        db.save_task(Task { id: String::new(), project_id: p.id.clone(), title: "t".into(), ..Default::default() }).unwrap();
        let mut gasto = Expense { id: String::new(), ..Default::default() };
        gasto.set_space_id(&lan.id);
        db.save_expense(gasto).unwrap();
        let usage = db.space_usage(&lan.id).unwrap();
        assert_eq!((usage.projects, usage.tasks, usage.expenses), (1, 1, 1));
        assert_eq!(usage.summary(), "1 proyecto, 1 tarea y 1 gasto");
        assert_eq!((color_name(color_hex("teal")), color_name("nada"), color_name("pink")), ("teal", "gray", "pink"));
        assert!(db.delete_space(&lan.id).unwrap_err().contains("1 proyecto"));
        assert!(db.space_usage(SPACE_PBR).unwrap().subspaces == 1);

        db.set_space_archived(&lan.id, true).unwrap();
        assert!(ordered(&db.list_spaces().unwrap()).iter().all(|s| s.id != lan.id));
        db.set_space_archived(&lan.id, false).unwrap();

        assert!(db.move_space_contents(SPACE_PBR, &lan.id).is_err(), "no dentro de su propia subdivisión");
        db.save_space_filter(&SpaceFilter::One(lan.id.clone())).unwrap();
        assert_eq!(db.move_space_contents(&lan.id, SPACE_FFH).unwrap(), 2);
        let t = db.list_tasks().unwrap().remove(0);
        assert_eq!(t.space_id(), SPACE_FFH, "las tareas siguen a su proyecto");
        let other = db.save_project(project("", SPACE_TSM)).unwrap();
        db.move_task(&t.id, &other.id).unwrap();
        assert_eq!(db.list_tasks().unwrap().remove(0).space_id(), SPACE_TSM, "mover la tarea de proyecto la cambia de espacio");
        assert!(db.space_usage(&lan.id).unwrap().is_empty());
        db.delete_space(&lan.id).unwrap();
        assert!(db.list_spaces().unwrap().iter().all(|s| s.id != lan.id));
        assert_eq!(db.load_space_filter(), SpaceFilter::All, "el filtro vuelve a «Todos»");
    }
}

