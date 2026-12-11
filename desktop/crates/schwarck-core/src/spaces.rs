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
            order: 0.0,
            invoicing: true,
            internal: false,
            currency: String::new(),
            rate: None,
            monthly_budget: 0.0,
            customer_id: String::new(),
            billing_profile_id: String::new(),
            archived: false,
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
    pub fn allows(&self, space_id: &str) -> bool {
        match self {
            Self::All => true,
            Self::One(id) => id == space_id,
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

/// Los espacios ordenados para la barra: sin los archivados, por `order` y nombre.
pub fn ordered(spaces: &[Space]) -> Vec<&Space> {
    let mut list: Vec<&Space> = spaces.iter().filter(|s| !s.archived).collect();
    list.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name)));
    list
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

/// El snapshot de un solo espacio: proyectos, tareas, horas, documentos, gastos, leads, campañas,
/// publicaciones y páginas de ese espacio, con sus cifras vueltas a calcular. Clientes, catálogo,
/// formas de cobro, proveedores, categorías y marcas se quedan todos (son del negocio entero).
/// Con «Todos» devuelve el snapshot tal cual.
pub fn filter_snapshot(snap: &DashboardSnapshot, filter: &SpaceFilter, settings: &crate::editor::Settings) -> DashboardSnapshot {
    if filter.is_all() {
        return snap.clone();
    }
    let ok = |space: String| filter.allows(&space);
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
}
