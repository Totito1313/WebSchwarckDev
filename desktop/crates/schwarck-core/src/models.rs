//! Modelos de dominio CRM tipados para Schwarck Desktop (`schwarck-core`).
//! Compatibles 1:1 con los JSON de `crm_*` en Supabase y `mobile/src/lib/negocio-types.ts`.

use crate::Result;
use crate::db::LocalDb;
use crate::finance::{
    DocDiscount, DocInput, DocItem, DocPayment, DocShipping, DocTax, DocTotals, DocWithholding,
    convert, doc_status, doc_totals, round2,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

static ID_SEQ: AtomicU64 = AtomicU64::new(1);

/// Genera un ID ordenado por tiempo compatible con `CRM_ID = /^[A-Za-z0-9_-]{6,64}$/`.
pub fn gen_crm_id(prefix: &str) -> String {
    let ms = Utc::now().timestamp_millis() as u64;
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("m{prefix}_{ms:x}_{seq:x}")
}

pub fn today_iso() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Customer {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(rename = "taxId", default)]
    pub tax_id: String,
    /// `CustomerForm` web: «Web» (`empresa.com`).
    #[serde(default)]
    pub website: String,
    /// `CustomerForm` web: «Dirección» (hasta 400 caracteres).
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub notes: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Lead {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub stage: String, // "new" | "contacted" | "proposal" | "won" | "lost"
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub interest: String,
    #[serde(default)]
    pub probability: Option<u8>,
    #[serde(rename = "createdOn", default)]
    pub created_on: String,
    #[serde(rename = "nextAt", default)]
    pub next_at: Option<String>,
    #[serde(rename = "nextNote", default)]
    pub next_note: String,
    #[serde(rename = "convertedCustomerId", default)]
    pub converted_customer_id: Option<String>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "customerId", default)]
    pub customer_id: String,
    #[serde(default)]
    pub status: String, // "active" | "paused" | "done"
    #[serde(default)]
    pub budget: f64,
    #[serde(rename = "hourlyRate", default)]
    pub hourly_rate: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(rename = "dueDate", default)]
    pub due_date: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    #[serde(rename = "projectId", default)]
    pub project_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub status: String, // "todo" | "doing" | "done"
    #[serde(default)]
    pub priority: String, // "low" | "normal" | "high"
    #[serde(rename = "dueDate", default)]
    pub due_date: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimeEntry {
    pub id: String,
    #[serde(rename = "projectId", default)]
    pub project_id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub minutes: u64,
    #[serde(default)]
    pub rate: f64,
    #[serde(default)]
    pub billable: bool,
    #[serde(rename = "billedDocId", default)]
    pub billed_doc_id: Option<String>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Expense {
    pub id: String,
    #[serde(default)]
    pub concept: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(rename = "projectId", default)]
    pub project_id: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocLineItem {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub qty: f64,
    #[serde(default)]
    pub price: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocPaymentRecord {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocRecord {
    pub id: String,
    #[serde(rename = "type", default)]
    pub doc_type: String, // "invoice" | "quote" | "proposal" | "receipt"
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub number: String,
    #[serde(rename = "customerId", default)]
    pub customer_id: String,
    #[serde(rename = "projectId", default)]
    pub project_id: String,
    #[serde(default)]
    pub currency: String,
    #[serde(rename = "issueDate", default)]
    pub issue_date: String,
    #[serde(rename = "dueDate", default)]
    pub due_date: Option<String>,
    #[serde(rename = "validUntil", default)]
    pub valid_until: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub items: Vec<DocLineItem>,
    #[serde(default)]
    pub discount: Option<DocDiscount>,
    #[serde(default)]
    pub tax: Option<DocTax>,
    #[serde(default)]
    pub withholding: Option<DocWithholding>,
    #[serde(default)]
    pub shipping: Option<DocShipping>,
    #[serde(default)]
    pub payments: Vec<DocPaymentRecord>,
    #[serde(rename = "shareToken", default)]
    pub share_token: Option<String>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

impl DocRecord {
    pub fn to_doc_input(&self) -> DocInput {
        DocInput {
            doc_type: self.doc_type.clone(),
            status: self.status.clone(),
            due_date: self.due_date.clone(),
            valid_until: self.valid_until.clone(),
            items: self
                .items
                .iter()
                .map(|i| DocItem {
                    qty: i.qty,
                    price: i.price,
                })
                .collect(),
            discount: self.discount.clone(),
            tax: self.tax.clone(),
            withholding: self.withholding.clone(),
            shipping: self.shipping.clone(),
            payments: self
                .payments
                .iter()
                .map(|p| DocPayment { amount: p.amount })
                .collect(),
        }
    }

    pub fn totals(&self) -> DocTotals {
        doc_totals(&self.to_doc_input())
    }

    pub fn computed_status(&self) -> String {
        doc_status(&self.to_doc_input(), &today_iso(), None)
    }

    pub fn type_label(&self) -> &'static str {
        match self.doc_type.as_str() {
            "invoice" => "Factura",
            "quote" => "Cotización",
            "proposal" => "Propuesta",
            "receipt" => "Recibo",
            _ => "Documento",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Campaign {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub status: String, // "planned" | "active" | "paused" | "done"
    #[serde(default)]
    pub budget: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub blocks: Vec<Value>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomerStatement {
    pub customer: Customer,
    pub invoices: Vec<DocRecord>,
    pub total_invoiced_usd: f64,
    pub total_paid_usd: f64,
    pub total_due_usd: f64,
    pub bcv_rate: f64,
    pub total_due_ves: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentReminder {
    pub id: String,
    pub doc_id: Option<String>,
    pub customer_id: String,
    pub channel: String,
    pub amount_usd: f64,
    pub bcv_rate: f64,
    pub amount_ves: f64,
    pub message: String,
    pub sent_at: String,
}

pub fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Construye el mensaje y enlace WhatsApp 1-toque con el saldo en USD y equivalente en VES (tasa BCV).
pub fn build_whatsapp_reminder(st: &CustomerStatement) -> (String, String) {
    let msg = format!(
        "Hola {}, te compartimos tu estado de cuenta actualizado con Schwarck Developer.\nSaldo pendiente: USD {:.2} (equivalente a Bs. {:.2} a tasa BCV {:.2}).\nQuedamos atentos para cualquier consulta.",
        st.customer.name, st.total_due_usd, st.total_due_ves, st.bcv_rate
    );
    let digits: String = st
        .customer
        .phone
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let encoded = encode_uri_component(&msg);
    let url = if digits.is_empty() {
        format!("https://wa.me/?text={encoded}")
    } else {
        format!("https://wa.me/{digits}?text={encoded}")
    };
    (msg, url)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PayTemplate {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub details: String,
    #[serde(rename = "isDefault", default)]
    pub is_default: bool,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonthlyPoint {
    pub key: String,   // "YYYY-MM"
    pub label: String, // "ene", "feb", ...
    pub collected: f64,
    pub billed: f64,
    pub spent: f64,
}

#[derive(Debug, Clone, Default)]
pub struct AgingSummary {
    pub current: f64,
    pub days_1_30: f64,
    pub days_31_60: f64,
    pub days_60_plus: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeWidgetSlot {
    pub id: String,
    pub size: String, // "s" | "m" | "l" | "xl"
}

/// Disposición oficial por defecto de `Inicio` (`src/ui/negocio/home/widgets.jsx:DEFAULT_LAYOUT`).
pub fn default_home_layout() -> Vec<HomeWidgetSlot> {
    vec![
        HomeWidgetSlot { id: "kpis".into(), size: "xl".into() },
        HomeWidgetSlot { id: "cashflow".into(), size: "l".into() },
        HomeWidgetSlot { id: "shortcuts".into(), size: "s".into() },
        HomeWidgetSlot { id: "tasks".into(), size: "s".into() },
        HomeWidgetSlot { id: "receivable".into(), size: "s".into() },
        HomeWidgetSlot { id: "followups".into(), size: "s".into() },
        HomeWidgetSlot { id: "categories".into(), size: "s".into() },
        HomeWidgetSlot { id: "activity".into(), size: "s".into() },
    ]
}

/// Accesos directos por defecto (`src/ui/negocio/home/widgets.jsx:DEFAULT_SHORTCUTS`).
pub fn default_home_shortcuts() -> Vec<String> {
    vec![
        "factura".into(),
        "horas".into(),
        "tarea".into(),
        "gasto".into(),
        "lead".into(),
        "pagina".into(),
    ]
}

#[derive(Debug, Clone, Default)]
pub struct DashboardSnapshot {
    pub customers: Vec<Customer>,
    pub leads: Vec<Lead>,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub time_entries: Vec<TimeEntry>,
    pub expenses: Vec<Expense>,
    pub docs: Vec<DocRecord>,
    pub catalog: Vec<CatalogItem>,
    pub pay_templates: Vec<PayTemplate>,
    pub campaigns: Vec<Campaign>,
    pub pages: Vec<Page>,
    pub monthly_12m: Vec<MonthlyPoint>,
    pub aging: AgingSummary,
    pub docs_count: usize,
    pub collected_total: f64,
    pub invoiced_total: f64,
    pub receivable_total: f64,
    pub overdue_count: usize,
    pub pipeline_value: f64,
    pub unbilled_hours: f64,
    pub unbilled_amount: f64,
    pub total_expenses: f64,
}

impl LocalDb {
    pub fn list_customers(&self) -> Result<Vec<Customer>> {
        parse_rows(self.list_crm_rows("crm_customers")?)
    }

    pub fn save_customer(&self, mut c: Customer) -> Result<Customer> {
        if c.id.is_empty() {
            c.id = gen_crm_id("cus");
        }
        if c.currency.is_empty() {
            c.currency = "USD".into();
        }
        c.updated_at = now_iso();
        self.upsert_crm_local("crm_customers", &c.id, &serde_json::to_value(&c)?)?;
        Ok(c)
    }

    pub fn list_leads(&self) -> Result<Vec<Lead>> {
        parse_rows(self.list_crm_rows("crm_leads")?)
    }

    pub fn save_lead(&self, mut l: Lead) -> Result<Lead> {
        if l.id.is_empty() {
            l.id = gen_crm_id("led");
        }
        if l.stage.is_empty() {
            l.stage = "new".into();
        }
        if l.currency.is_empty() {
            l.currency = "USD".into();
        }
        l.updated_at = now_iso();
        self.upsert_crm_local("crm_leads", &l.id, &serde_json::to_value(&l)?)?;
        Ok(l)
    }

    /// Conversión rápida F1: crea un `Customer` a partir de un `Lead` y marca el lead como `won`.
    pub fn convert_lead_to_customer(&self, lead_id: &str) -> Result<Option<Customer>> {
        let leads = self.list_leads()?;
        let Some(mut lead) = leads.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        let customer = self.save_customer(Customer {
            id: gen_crm_id("cus"),
            name: lead.name.clone(),
            company: lead.company.clone(),
            email: lead.email.clone(),
            phone: lead.phone.clone(),
            currency: if lead.currency.is_empty() {
                "USD".into()
            } else {
                lead.currency.clone()
            },
            notes: format!("Convertido desde lead ({})", lead.source),
            ..Default::default()
        })?;
        lead.stage = "won".into();
        lead.converted_customer_id = Some(customer.id.clone());
        self.save_lead(lead)?;
        Ok(Some(customer))
    }

    pub fn set_lead_stage(&self, lead_id: &str, stage: &str) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        lead.stage = stage.to_string();
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn set_lead_followup(
        &self,
        lead_id: &str,
        next_at: Option<String>,
        next_note: Option<String>,
    ) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        lead.next_at = next_at;
        if let Some(n) = next_note {
            lead.next_note = n;
        }
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn set_lead_source(&self, lead_id: &str, source: &str) -> Result<Option<Lead>> {
        let Some(mut lead) = self.list_leads()?.into_iter().find(|l| l.id == lead_id) else {
            return Ok(None);
        };
        lead.source = source.to_string();
        Ok(Some(self.save_lead(lead)?))
    }

    pub fn list_catalog(&self) -> Result<Vec<CatalogItem>> {
        parse_rows(self.list_crm_rows("crm_catalog")?)
    }

    pub fn save_catalog_item(&self, mut item: CatalogItem) -> Result<CatalogItem> {
        if item.id.is_empty() {
            item.id = gen_crm_id("cat");
        }
        if item.currency.is_empty() {
            item.currency = "USD".into();
        }
        item.updated_at = now_iso();
        self.upsert_crm_local("crm_catalog", &item.id, &serde_json::to_value(&item)?)?;
        Ok(item)
    }

    pub fn list_pay_templates(&self) -> Result<Vec<PayTemplate>> {
        parse_rows(self.list_crm_rows("crm_paytemplates")?)
    }

    pub fn save_pay_template(&self, mut tpl: PayTemplate) -> Result<PayTemplate> {
        if tpl.id.is_empty() {
            tpl.id = gen_crm_id("payt");
        }
        tpl.updated_at = now_iso();
        self.upsert_crm_local("crm_paytemplates", &tpl.id, &serde_json::to_value(&tpl)?)?;
        Ok(tpl)
    }

    pub fn set_task_status(&self, task_id: &str, status: &str) -> Result<Option<Task>> {
        let Some(mut task) = self.list_tasks()?.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.status = status.to_string();
        Ok(Some(self.save_task(task)?))
    }

    pub fn add_doc_line_item(&self, doc_id: &str, item: DocLineItem) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.items.push(item);
        Ok(Some(self.save_doc(doc)?))
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        parse_rows(self.list_crm_rows("crm_projects")?)
    }

    pub fn save_project(&self, mut p: Project) -> Result<Project> {
        if p.id.is_empty() {
            p.id = gen_crm_id("prj");
        }
        if p.status.is_empty() {
            p.status = "active".into();
        }
        if p.currency.is_empty() {
            p.currency = "USD".into();
        }
        p.updated_at = now_iso();
        self.upsert_crm_local("crm_projects", &p.id, &serde_json::to_value(&p)?)?;
        Ok(p)
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>> {
        parse_rows(self.list_crm_rows("crm_tasks")?)
    }

    pub fn save_task(&self, mut t: Task) -> Result<Task> {
        if t.id.is_empty() {
            t.id = gen_crm_id("tsk");
        }
        if t.status.is_empty() {
            t.status = "todo".into();
        }
        if t.priority.is_empty() {
            t.priority = "normal".into();
        }
        t.updated_at = now_iso();
        self.upsert_crm_local("crm_tasks", &t.id, &serde_json::to_value(&t)?)?;
        Ok(t)
    }

    pub fn cycle_task_status(&self, task_id: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.status = match task.status.as_str() {
            "todo" => "doing".into(),
            "doing" => "review".into(),
            "review" => "done".into(),
            _ => "todo".into(),
        };
        Ok(Some(self.save_task(task)?))
    }

    pub fn set_task_priority(&self, task_id: &str, priority: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.priority = priority.into();
        Ok(Some(self.save_task(task)?))
    }

    pub fn set_task_due_date(&self, task_id: &str, due_date: &str) -> Result<Option<Task>> {
        let tasks = self.list_tasks()?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };
        task.due_date = due_date.into();
        Ok(Some(self.save_task(task)?))
    }

    pub fn list_time_entries(&self) -> Result<Vec<TimeEntry>> {
        parse_rows(self.list_crm_rows("crm_time_entries")?)
    }

    pub fn save_time_entry(&self, mut e: TimeEntry) -> Result<TimeEntry> {
        if e.id.is_empty() {
            e.id = gen_crm_id("tim");
        }
        if e.date.is_empty() {
            e.date = today_iso();
        }
        e.updated_at = now_iso();
        self.upsert_crm_local("crm_time_entries", &e.id, &serde_json::to_value(&e)?)?;
        Ok(e)
    }

    /// `billWork`: agrupa horas facturables sin facturar de un proyecto en un borrador de factura `crm_docs`.
    pub fn bill_unbilled_hours(&self, project_id: &str) -> Result<Option<String>> {
        let projects = self.list_projects()?;
        let Some(project) = projects.into_iter().find(|p| p.id == project_id) else {
            return Ok(None);
        };
        let entries: Vec<TimeEntry> = self
            .list_time_entries()?
            .into_iter()
            .filter(|e| e.project_id == project_id && e.billable && e.billed_doc_id.is_none() && e.minutes > 0)
            .collect();
        if entries.is_empty() {
            return Ok(None);
        }

        let doc_id = gen_crm_id("doc");
        let items: Vec<Value> = entries
            .iter()
            .map(|e| {
                let hrs = ((e.minutes as f64 / 60.0) * 100.0).round() / 100.0;
                let rate = if e.rate > 0.0 { e.rate } else { project.hourly_rate.max(45.0) };
                json!({
                    "description": format!("{} ({})", e.description, e.date),
                    "qty": hrs,
                    "price": rate,
                })
            })
            .collect();

        let doc = json!({
            "id": doc_id,
            "type": "invoice",
            "status": "draft",
            "number": "",
            "customerId": project.customer_id,
            "projectId": project.id,
            "currency": if project.currency.is_empty() { "USD" } else { &project.currency },
            "issueDate": today_iso(),
            "items": items,
            "payments": [],
            "updatedAt": now_iso(),
        });
        self.upsert_crm_local("crm_docs", &doc_id, &doc)?;

        for mut entry in entries {
            entry.billed_doc_id = Some(doc_id.clone());
            self.save_time_entry(entry)?;
        }
        Ok(Some(doc_id))
    }

    pub fn list_expenses(&self) -> Result<Vec<Expense>> {
        parse_rows(self.list_crm_rows("crm_expenses")?)
    }

    pub fn save_expense(&self, mut x: Expense) -> Result<Expense> {
        if x.id.is_empty() {
            x.id = gen_crm_id("exp");
        }
        if x.date.is_empty() {
            x.date = today_iso();
        }
        if x.currency.is_empty() {
            x.currency = "USD".into();
        }
        x.updated_at = now_iso();
        self.upsert_crm_local("crm_expenses", &x.id, &serde_json::to_value(&x)?)?;
        Ok(x)
    }

    pub fn list_docs(&self) -> Result<Vec<DocRecord>> {
        parse_rows(self.list_crm_rows("crm_docs")?)
    }

    pub fn save_doc(&self, mut d: DocRecord) -> Result<DocRecord> {
        if d.id.is_empty() {
            d.id = gen_crm_id("doc");
        }
        if d.doc_type.is_empty() {
            d.doc_type = "invoice".into();
        }
        if d.status.is_empty() {
            d.status = "draft".into();
        }
        if d.currency.is_empty() {
            d.currency = "USD".into();
        }
        if d.issue_date.is_empty() {
            d.issue_date = today_iso();
        }
        d.updated_at = now_iso();
        self.upsert_crm_local("crm_docs", &d.id, &serde_json::to_value(&d)?)?;
        Ok(d)
    }

    /// Registra un cobro append-only (`crm_doc_payments`) y actualiza el documento en SQLite + outbox.
    pub fn record_doc_payment(&self, doc_id: &str, amount: f64, method: &str) -> Result<Option<DocRecord>> {
        if !(amount > 0.0 && amount.is_finite()) {
            return Ok(None);
        }
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        let pay = DocPaymentRecord {
            id: gen_crm_id("pay"),
            amount,
            date: today_iso(),
            method: method.to_string(),
            note: "Registrado desde Schwarck Desktop".into(),
        };
        self.upsert_crm_local(
            "crm_doc_payments",
            &pay.id,
            &json!({
                "id": pay.id,
                "doc_id": doc.id,
                "amount": pay.amount,
                "date": pay.date,
                "method": pay.method,
                "note": pay.note,
            }),
        )?;
        doc.payments.push(pay);
        if doc.status == "draft" {
            doc.status = "sent".into();
        }
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Genera o reutiliza el enlace público `/documento/#token` (tabla `crm_doc_shares`).
    pub fn ensure_doc_share_url(&self, doc_id: &str) -> Result<Option<String>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        let token = if let Some(existing) = doc.share_token.clone().filter(|t| !t.is_empty()) {
            existing
        } else {
            let fresh = format!("tok_{}", gen_crm_id("shr"));
            doc.share_token = Some(fresh.clone());
            self.upsert_crm_local(
                "crm_doc_shares",
                &fresh,
                &json!({
                    "id": fresh,
                    "doc_id": doc.id,
                    "token": fresh,
                    "created_at": now_iso(),
                }),
            )?;
            let _ = self.save_doc(doc)?;
            fresh
        };
        Ok(Some(format!("https://schwarckdev.com/documento/#{token}")))
    }

    /// Duplica un documento como borrador limpio (misma regla que `src/ui/negocio/editor/Editor.jsx:96`).
    pub fn duplicate_doc(&self, doc_id: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.id = String::new();
        doc.number = String::new();
        doc.status = "draft".into();
        doc.issue_date = today_iso();
        doc.payments.clear();
        doc.share_token = None;
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Convierte una propuesta o cotización en una factura borrador lista para emitir.
    pub fn convert_doc_to_invoice(&self, doc_id: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.id = String::new();
        doc.doc_type = "invoice".into();
        doc.number = String::new();
        doc.status = "draft".into();
        doc.issue_date = today_iso();
        doc.payments.clear();
        doc.share_token = None;
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Actualiza el estado de un documento (`draft`, `sent`, `accepted`, `declined`, `void`).
    pub fn set_doc_status(&self, doc_id: &str, status: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.status = status.into();
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Elimina una línea de concepto de un documento por índice.
    pub fn remove_doc_line_item(&self, doc_id: &str, idx: usize) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        if idx < doc.items.len() {
            doc.items.remove(idx);
        }
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Cambia el cliente asignado a un documento.
    pub fn set_doc_customer(&self, doc_id: &str, customer_id: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.customer_id = customer_id.into();
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Cambia la moneda (`USD` / `VES`) de un documento.
    pub fn set_doc_currency(&self, doc_id: &str, currency: &str) -> Result<Option<DocRecord>> {
        let Some(mut doc) = self.list_docs()?.into_iter().find(|d| d.id == doc_id) else {
            return Ok(None);
        };
        doc.currency = currency.into();
        let saved = self.save_doc(doc)?;
        Ok(Some(saved))
    }

    /// Carga la disposición personalizable de widgets de `Inicio` (`ui:home_layout:v1`).
    pub fn load_home_layout(&self) -> Vec<HomeWidgetSlot> {
        self.get_meta("ui:home_layout:v1")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Vec<HomeWidgetSlot>>(&raw).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(default_home_layout)
    }

    /// Guarda la disposición personalizable de widgets de `Inicio` en SQLite.
    pub fn save_home_layout(&self, layout: &[HomeWidgetSlot]) -> Result<()> {
        let json = serde_json::to_string(layout)?;
        self.set_meta("ui:home_layout:v1", &json)
    }

    /// Carga la lista personalizada de accesos directos de `Inicio` (`ui:home_shortcuts:v1`).
    pub fn load_home_shortcuts(&self) -> Vec<String> {
        self.get_meta("ui:home_shortcuts:v1")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(default_home_shortcuts)
    }

    /// Guarda los accesos directos elegidos en el `ShortcutPicker` de `Inicio`.
    pub fn save_home_shortcuts(&self, shortcuts: &[String]) -> Result<()> {
        let json = serde_json::to_string(shortcuts)?;
        self.set_meta("ui:home_shortcuts:v1", &json)
    }

    /// Carga las notas rápidas del widget `Notas` (`ui:home_notes:v1`).
    pub fn load_home_notes(&self) -> String {
        self.get_meta("ui:home_notes:v1")
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Guarda las notas rápidas del widget `Notas` en SQLite.
    pub fn save_home_notes(&self, notes: &str) -> Result<()> {
        self.set_meta("ui:home_notes:v1", notes)
    }

    pub fn list_campaigns(&self) -> Result<Vec<Campaign>> {
        parse_rows(self.list_crm_rows("crm_campaigns")?)
    }

    pub fn save_campaign(&self, mut c: Campaign) -> Result<Campaign> {
        if c.id.is_empty() {
            c.id = gen_crm_id("cmp");
        }
        if c.status.is_empty() {
            c.status = "active".into();
        }
        if c.currency.is_empty() {
            c.currency = "USD".into();
        }
        c.updated_at = now_iso();
        self.upsert_crm_local("crm_campaigns", &c.id, &serde_json::to_value(&c)?)?;
        Ok(c)
    }

    pub fn list_pages(&self) -> Result<Vec<Page>> {
        parse_rows(self.list_crm_rows("crm_pages")?)
    }

    pub fn save_page(&self, mut p: Page) -> Result<Page> {
        if p.id.is_empty() {
            p.id = gen_crm_id("pag");
        }
        if p.icon.is_empty() {
            p.icon = "article".into();
        }
        p.updated_at = now_iso();
        self.upsert_crm_local("crm_pages", &p.id, &serde_json::to_value(&p)?)?;
        Ok(p)
    }

    pub fn load_bcv_rate(&self) -> Result<f64> {
        let rate = self
            .get_meta("f4:bcv_rate:v1")?
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|r| *r > 0.0 && r.is_finite())
            .unwrap_or(52.40);
        Ok(rate)
    }

    pub fn save_bcv_rate(&self, rate: f64) -> Result<f64> {
        let safe = if rate > 0.0 && rate.is_finite() {
            round2(rate)
        } else {
            52.40
        };
        self.set_meta("f4:bcv_rate:v1", &format!("{safe:.2}"))?;
        let _ = self.upsert_crm_local(
            "crm_settings",
            "default",
            &json!({ "id": "default", "bcv_rate": safe, "updatedAt": now_iso() }),
        );
        Ok(safe)
    }

    pub fn customer_statement(&self, customer_id: &str) -> Result<Option<CustomerStatement>> {
        let Some(customer) = self
            .list_customers()?
            .into_iter()
            .find(|c| c.id == customer_id)
        else {
            return Ok(None);
        };
        let bcv_rate = self.load_bcv_rate()?;
        let invoices: Vec<DocRecord> = self
            .list_docs()?
            .into_iter()
            .filter(|d| d.customer_id == customer_id && d.doc_type == "invoice" && d.status != "void")
            .collect();

        let mut total_invoiced_usd = 0.0;
        let mut total_paid_usd = 0.0;
        let mut total_due_usd = 0.0;
        for inv in &invoices {
            let t = inv.totals();
            total_invoiced_usd += t.total;
            total_paid_usd += t.paid;
            total_due_usd += t.due;
        }
        let total_invoiced_usd = round2(total_invoiced_usd);
        let total_paid_usd = round2(total_paid_usd);
        let total_due_usd = round2(total_due_usd);
        let total_due_ves = round2(convert(total_due_usd, "USD", "VES", bcv_rate).unwrap_or(0.0));

        Ok(Some(CustomerStatement {
            customer,
            invoices,
            total_invoiced_usd,
            total_paid_usd,
            total_due_usd,
            bcv_rate,
            total_due_ves,
        }))
    }

    /// Registra un recordatorio append-only en `crm_payment_reminders` + outbox.
    pub fn log_payment_reminder(
        &self,
        st: &CustomerStatement,
        channel: &str,
        message: &str,
    ) -> Result<PaymentReminder> {
        let rem = PaymentReminder {
            id: gen_crm_id("rem"),
            doc_id: st.invoices.first().map(|d| d.id.clone()),
            customer_id: st.customer.id.clone(),
            channel: channel.into(),
            amount_usd: st.total_due_usd,
            bcv_rate: st.bcv_rate,
            amount_ves: st.total_due_ves,
            message: message.into(),
            sent_at: now_iso(),
        };
        self.upsert_crm_local("crm_payment_reminders", &rem.id, &serde_json::to_value(&rem)?)?;
        Ok(rem)
    }

    /// Exporta una copia de seguridad completa de todas las tablas CRM en JSON formateado.
    pub fn export_json_backup(&self) -> Result<String> {
        let backup = json!({
            "version": "2.0.0",
            "exportedAt": now_iso(),
            "customers": self.list_crm_rows("crm_customers")?,
            "leads": self.list_crm_rows("crm_leads")?,
            "projects": self.list_crm_rows("crm_projects")?,
            "tasks": self.list_crm_rows("crm_tasks")?,
            "time": self.list_crm_rows("crm_time_entries")?,
            "expenses": self.list_crm_rows("crm_expenses")?,
            "docs": self.list_crm_rows("crm_docs")?,
            "campaigns": self.list_crm_rows("crm_campaigns")?,
            "pages": self.list_crm_rows("crm_pages")?,
        });
        Ok(serde_json::to_string_pretty(&backup)?)
    }

    /// Calcula el snapshot operativo completo desde SQLite local (< 1 ms, 100 % offline).
    pub fn dashboard_snapshot(&self) -> Result<DashboardSnapshot> {
        let customers = self.list_customers()?;
        let leads = self.list_leads()?;
        let projects = self.list_projects()?;
        let tasks = self.list_tasks()?;
        let time_entries = self.list_time_entries()?;
        let expenses = self.list_expenses()?;
        let docs = self.list_docs()?;
        let catalog = self.list_catalog()?;
        let pay_templates = self.list_pay_templates()?;
        let campaigns = self.list_campaigns()?;
        let pages = self.list_pages()?;
        let today = today_iso();

        let mut collected_total = 0.0;
        let mut invoiced_total = 0.0;
        let mut receivable_total = 0.0;
        let mut overdue_count = 0usize;
        let mut aging = AgingSummary::default();

        // Serie de los últimos 12 meses (para ComposedChart de Inicio y Cobros)
        let mut monthly_12m = last_12_month_buckets();

        for doc in &docs {
            let input = doc.to_doc_input();
            if input.doc_type == "invoice" && input.status != "void" && input.status != "draft" {
                let t = doc_totals(&input);
                invoiced_total += t.total;
                collected_total += t.paid;
                receivable_total += t.due;
                if doc.issue_date.len() >= 7 {
                    if let Some(m) = monthly_12m.iter_mut().find(|m| m.key == &doc.issue_date[..7]) {
                        m.billed = round2(m.billed + t.total);
                    }
                }
                for pay in &doc.payments {
                    let ym = if pay.date.len() >= 7 { &pay.date[..7] } else { "" };
                    if let Some(m) = monthly_12m.iter_mut().find(|m| m.key == ym) {
                        m.collected = round2(m.collected + pay.amount);
                    }
                }
                if doc_status(&input, &today, None) == "overdue" {
                    overdue_count += 1;
                    aging.days_31_60 = round2(aging.days_31_60 + t.due);
                } else if t.due > 0.0 {
                    aging.current = round2(aging.current + t.due);
                }
            }
        }
        for exp in &expenses {
            if exp.date.len() >= 7 {
                if let Some(m) = monthly_12m.iter_mut().find(|m| m.key == &exp.date[..7]) {
                    m.spent = round2(m.spent + exp.amount);
                }
            }
        }

        let pipeline_value: f64 = leads
            .iter()
            .filter(|l| !matches!(l.stage.as_str(), "won" | "lost"))
            .map(|l| l.value)
            .sum();

        let (unbilled_mins, unbilled_amount) = time_entries
            .iter()
            .filter(|t| t.billable && t.billed_doc_id.is_none())
            .fold((0u64, 0.0f64), |(mins, amt), t| {
                let hrs = t.minutes as f64 / 60.0;
                (mins + t.minutes, amt + hrs * t.rate)
            });

        let total_expenses: f64 = expenses.iter().map(|e| e.amount).sum();

        let docs_count = docs.len();
        Ok(DashboardSnapshot {
            customers,
            leads,
            projects,
            tasks,
            time_entries,
            expenses,
            docs,
            catalog,
            pay_templates,
            campaigns,
            pages,
            monthly_12m,
            aging,
            docs_count,
            collected_total: round2(collected_total),
            invoiced_total: round2(invoiced_total),
            receivable_total: round2(receivable_total),
            overdue_count,
            pipeline_value,
            unbilled_hours: (unbilled_mins as f64) / 60.0,
            unbilled_amount,
            total_expenses,
        })
    }

    /// Carga datos de demostración locales (sin ensuciar `outbox`) solo si la BD está vacía.
    pub fn seed_demo_if_empty(&self) -> Result<bool> {
        if self.stats()?.crm_active_rows > 0 {
            return Ok(false);
        }
        let now = now_iso();
        let today = today_iso();

        let c1 = Customer {
            id: "m_demo_cus_1".into(),
            name: "Elena Rojas".into(),
            company: "Café Ávila Roasters".into(),
            email: "elena@cafeavila.ve".into(),
            phone: "+58 412 555 0142".into(),
            tax_id: "J-40918273-1".into(),
            currency: "USD".into(),
            notes: "Retainer mensual de branding y pauta".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        let c2 = Customer {
            id: "m_demo_cus_2".into(),
            name: "Carlos Mendoza".into(),
            company: "Clínica Dental Sonrisa+".into(),
            email: "direccion@sonrisaplus.com".into(),
            phone: "+58 414 555 0198".into(),
            tax_id: "J-50112233-4".into(),
            currency: "USD".into(),
            notes: "Web + automatización WhatsApp".into(),
            updated_at: now.clone(),
            ..Default::default()
        };
        self.apply_remote_crm_row("crm_customers", &c1.id, &serde_json::to_value(&c1)?, &now, None)?;
        self.apply_remote_crm_row("crm_customers", &c2.id, &serde_json::to_value(&c2)?, &now, None)?;

        let l1 = Lead {
            id: "m_demo_led_1".into(),
            name: "Andrea Silva".into(),
            company: "Norte Logística C.A.".into(),
            email: "andrea@nortelogistica.ve".into(),
            phone: "+58 424 555 0110".into(),
            stage: "proposal".into(),
            source: "Instagram".into(),
            value: 1450.0,
            currency: "USD".into(),
            notes: "Interesada en rediseño web + CRM".into(),
            interest: "Rediseño web + CRM".into(),
            probability: Some(70),
            created_on: today.clone(),
            next_at: Some(today.clone()),
            next_note: "Enviar propuesta revisada".into(),
            converted_customer_id: None,
            updated_at: now.clone(),
        };
        let l2 = Lead {
            id: "m_demo_led_2".into(),
            name: "Mateo Vargas".into(),
            company: "Bistró Maracaibo".into(),
            email: "mateo@bistromcbo.com".into(),
            phone: "+58 412 555 0177".into(),
            stage: "contacted".into(),
            source: "Referido".into(),
            value: 850.0,
            currency: "USD".into(),
            notes: "Menú QR + fotografía de producto".into(),
            interest: "Menú QR + fotografía".into(),
            probability: Some(40),
            created_on: today.clone(),
            next_at: None,
            next_note: String::new(),
            converted_customer_id: None,
            updated_at: now.clone(),
        };
        self.apply_remote_crm_row("crm_leads", &l1.id, &serde_json::to_value(&l1)?, &now, None)?;
        self.apply_remote_crm_row("crm_leads", &l2.id, &serde_json::to_value(&l2)?, &now, None)?;

        let p1 = Project {
            id: "m_demo_prj_1".into(),
            name: "Rebranding + Tienda Online".into(),
            customer_id: c1.id.clone(),
            status: "active".into(),
            budget: 1800.0,
            hourly_rate: 55.0,
            currency: "USD".into(),
            due_date: today.clone(),
            updated_at: now.clone(),
        };
        let p2 = Project {
            id: "m_demo_prj_2".into(),
            name: "Embudo WhatsApp + Landing".into(),
            customer_id: c2.id.clone(),
            status: "active".into(),
            budget: 1200.0,
            hourly_rate: 50.0,
            currency: "USD".into(),
            due_date: today.clone(),
            updated_at: now.clone(),
        };
        self.apply_remote_crm_row("crm_projects", &p1.id, &serde_json::to_value(&p1)?, &now, None)?;
        self.apply_remote_crm_row("crm_projects", &p2.id, &serde_json::to_value(&p2)?, &now, None)?;

        let tasks = [
            Task {
                id: "m_demo_tsk_1".into(),
                project_id: p1.id.clone(),
                title: "Definir paleta y tipografía final".into(),
                status: "done".into(),
                priority: "high".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
            },
            Task {
                id: "m_demo_tsk_2".into(),
                project_id: p1.id.clone(),
                title: "Integrar pasarela de pagos USD/VES".into(),
                status: "doing".into(),
                priority: "high".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
            },
            Task {
                id: "m_demo_tsk_3".into(),
                project_id: p2.id.clone(),
                title: "Configurar webhook de citas en Kapso".into(),
                status: "todo".into(),
                priority: "normal".into(),
                due_date: today.clone(),
                updated_at: now.clone(),
            },
        ];
        for t in tasks {
            self.apply_remote_crm_row("crm_tasks", &t.id, &serde_json::to_value(&t)?, &now, None)?;
        }

        let t1 = TimeEntry {
            id: "m_demo_tim_1".into(),
            project_id: p1.id.clone(),
            description: "Arquitectura de catálogo y diseño Figma".into(),
            date: today.clone(),
            minutes: 150,
            rate: 55.0,
            billable: true,
            billed_doc_id: None,
            updated_at: now.clone(),
        };
        self.apply_remote_crm_row("crm_time_entries", &t1.id, &serde_json::to_value(&t1)?, &now, None)?;

        let exp = Expense {
            id: "m_demo_exp_1".into(),
            concept: "Renovación dominio y servidor Supabase Pro".into(),
            category: "Infraestructura".into(),
            vendor: "Cloudflare / Supabase".into(),
            date: today.clone(),
            amount: 45.0,
            currency: "USD".into(),
            project_id: p1.id.clone(),
            updated_at: now.clone(),
        };
        self.apply_remote_crm_row("crm_expenses", &exp.id, &serde_json::to_value(&exp)?, &now, None)?;

        let doc_demo = json!({
            "id": "m_demo_doc_1",
            "type": "invoice",
            "status": "sent",
            "number": "FAC-2026-0041",
            "customerId": c1.id,
            "projectId": p1.id,
            "currency": "USD",
            "issueDate": today,
            "dueDate": "2026-12-20",
            "items": [
                { "description": "Sprint 1 — Identidad y Diseño UI", "qty": 1, "price": 900.0 }
            ],
            "tax": { "rate": 16.0 },
            "payments": [
                { "amount": 500.0 }
            ],
            "updatedAt": now,
        });
        self.apply_remote_crm_row("crm_docs", "m_demo_doc_1", &doc_demo, &now, None)?;

        let cmp = Campaign {
            id: "m_demo_cmp_1".into(),
            name: "Lanzamiento Apps Nativas 2026".into(),
            channel: "Instagram + WhatsApp".into(),
            status: "active".into(),
            budget: 350.0,
            currency: "USD".into(),
            updated_at: now.clone(),
        };
        self.apply_remote_crm_row("crm_campaigns", &cmp.id, &serde_json::to_value(&cmp)?, &now, None)?;

        let pg = Page {
            id: "m_demo_pag_1".into(),
            title: "SOP — Onboarding de Clientes".into(),
            icon: String::new(),
            summary: "Checklist estándar de arranque: briefing, contrato, anticipo 50 % y alta en Portal.".into(),
            blocks: vec![],
            updated_at: now,
        };
        self.apply_remote_crm_row("crm_pages", &pg.id, &serde_json::to_value(&pg)?, &pg.updated_at, None)?;

        Ok(true)
    }
}

fn last_12_month_buckets() -> Vec<MonthlyPoint> {
    use chrono::Datelike;
    const ES_MONTHS: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let now = Utc::now();
    let cur_year = now.year();
    let cur_month = now.month() as i32; // 1..=12
    let mut out = Vec::with_capacity(12);
    for back in (0..12).rev() {
        let total = cur_year * 12 + (cur_month - 1) - back;
        let y = total.div_euclid(12);
        let m0 = total.rem_euclid(12) as usize;
        out.push(MonthlyPoint {
            key: format!("{y:04}-{:02}", m0 + 1),
            label: ES_MONTHS[m0].to_string(),
            collected: 0.0,
            billed: 0.0,
            spent: 0.0,
        });
    }
    out
}

fn parse_rows<T: for<'de> Deserialize<'de>>(rows: Vec<Value>) -> Result<Vec<T>> {
    let mut out = Vec::with_capacity(rows.len());
    for v in rows {
        if let Ok(parsed) = serde_json::from_value::<T>(v) {
            out.push(parsed);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lead_conversion_and_bill_work_end_to_end() {
        let db = LocalDb::open_in_memory().expect("db");
        assert!(db.seed_demo_if_empty().expect("seed"));
        assert!(!db.seed_demo_if_empty().expect("idempotent seed"));

        let snap = db.dashboard_snapshot().expect("snap");
        assert_eq!(snap.customers.len(), 2);
        assert_eq!(snap.leads.len(), 2);
        assert!(snap.unbilled_hours > 2.0);
        assert!(snap.receivable_total > 500.0);

        // Conversión F1 Lead -> Cliente
        let converted = db
            .convert_lead_to_customer("m_demo_led_1")
            .expect("convert")
            .expect("customer");
        assert_eq!(converted.name, "Andrea Silva");
        assert_eq!(db.list_customers().expect("customers").len(), 3);

        // billWork -> genera factura borrador en crm_docs y marca las horas como facturadas
        let doc_id = db
            .bill_unbilled_hours("m_demo_prj_1")
            .expect("bill")
            .expect("doc_id");
        assert!(doc_id.starts_with("mdoc_"));
        let snap2 = db.dashboard_snapshot().expect("snap2");
        assert_eq!(snap2.unbilled_hours, 0.0);
        assert_eq!(snap2.docs_count, 2);
        assert!(db.stats().expect("stats").pending_outbox >= 3);

        // Fase P2: duplicar documento, eliminar línea y guardar layout personalizable de Inicio
        let dup = db.duplicate_doc(&doc_id).expect("dup").expect("doc");
        assert_eq!(dup.status, "draft");
        assert!(dup.number.is_empty());
        let mut custom = default_home_layout();
        assert_eq!(custom.len(), 8);
        custom.push(HomeWidgetSlot { id: "pipeline".into(), size: "m".into() });
        db.save_home_layout(&custom).expect("save layout");
        assert_eq!(db.load_home_layout().len(), custom.len());
        db.save_home_shortcuts(&["factura".into(), "go:cobros".into()]).expect("save shortcuts");
        assert_eq!(db.load_home_shortcuts(), vec!["factura".to_string(), "go:cobros".to_string()]);
        db.save_home_notes("Llamar a cliente mañana").expect("save notes");
        assert_eq!(db.load_home_notes(), "Llamar a cliente mañana");
    }
}
