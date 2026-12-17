//! Formularios de los modales con la forma de `FormModal` (`src/ui/negocio/fields.jsx`):
//! cada `ModalKind` declara sus campos con las etiquetas, textos de ayuda, marcadores y errores
//! de su pantalla web (`CustomerForm` en `Clientes.jsx`, `NewLead` en `Leads.jsx`, `ServiceForm`
//! en `Catalogo.jsx`, `ExpenseForm` en `Gastos.jsx`, `ProjectForm` en `Proyectos.jsx`, `PayForm`
//! en `Ajustes.jsx`, `CampaignForm` en `MarketingMas.jsx`). La app solo pinta y guarda.

use std::collections::BTreeMap;

use gpui::SharedString;

use crate::ModalKind;

/// De dónde salen las opciones de un `Select`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Options {
    Static(&'static [(&'static str, &'static str)]),
    Customers,
    Projects,
    /// `sortedCategories()`: las categorías activas, por orden.
    ExpenseCategories,
    /// Los proveedores guardados (el `ComboBox` de «Proveedor»).
    Vendors,
    /// Las categorías que ya se usan en el catálogo (el `ComboBox` de «Categoría»).
    CatalogCategories,
    /// `brands()`: las marcas de Marketing.
    Brands,
    /// Los objetivos de una campaña (`campaigns::OBJECTIVES`).
    Objectives,
    /// Las publicaciones de la campaña del anuncio que se edita, con «Ninguna» delante.
    CampaignPosts,
    /// Formas de cobro guardadas (`tpl:<id>`) y después los métodos (`PaymentForm`).
    PayMethods,
    /// Dónde va un espacio: «Ninguno (primer nivel)» y los demás en árbol, sin el propio ni sus
    /// subdivisiones (`__self` en los valores del formulario).
    Spaces,
    /// A qué espacio pasar lo de uno que se quita: los demás, sin él ni sus subdivisiones.
    SpaceTargets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// `TextField` + `Input`.
    Text,
    /// `Input` enmascarado (contraseña).
    Password,
    /// `AmountField` (`NumberField`): se escribe con coma o punto y se guarda como número.
    Amount,
    /// `TextField` + `TextArea rows={n}`.
    Area(usize),
    /// `SelectField`.
    Select(Options),
    /// `CurrencyPicker` (`ToggleButtonGroup` con las monedas).
    Currency,
    /// `DateInput` (`DatePicker`), en ISO.
    Date,
    /// `SwitchField`.
    Switch,
    /// `RadioGroup` con su `Label` y un `Radio` por opción (clave, texto y `Description`).
    Radio(&'static [(&'static str, &'static str, &'static str)]),
    /// La foto de `ServiceForm`: miniatura `size-16`, `UploadButton` («Subir foto» o «Cambiar foto»),
    /// «Quitar» y la nota `text-xs text-muted`. Guarda la URL (o nada) en el valor del campo.
    Photo,
    /// `ComboBox allowsCustomValue`: se escribe libre y propone lo que ya hay (`InputGroup` con su
    /// `Trigger`, y el `ListBox` con «Se crea al guardar.» si nada coincide).
    Combo(Options),
    /// «Recibo» de `ExpenseForm`: «Subir foto o PDF» (o «Cambiar»), «Ver» y «Quitar». El valor es el
    /// recibo en JSON (`{ id, type, name, size }`) o nada.
    Receipt,
    /// El color de `CampaignForm`: un `radiogroup` de círculos `size-8`; el elegido con
    /// `ring-2 ring-foreground ring-offset-2`.
    Swatches(&'static [&'static str]),
    /// La marca de un espacio o una campaña (`marks.rs`): su vista previa sobre el color del campo
    /// `color`, la rejilla de iconos y «Subir imagen» (se recorta a un cuadrado de 96 px).
    Mark,
    /// Varias opciones a la vez (`ToggleButton` de cada una): las redes de una publicación. El
    /// valor son las claves elegidas, separadas por comas.
    Multi(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Debug)]
pub struct FieldSpec {
    pub key: &'static str,
    pub label: SharedString,
    pub kind: FieldKind,
    pub required: bool,
    /// `sm:col-span-2`.
    pub full: bool,
    pub placeholder: SharedString,
    pub description: SharedString,
    /// Texto de `FieldError` cuando falta un obligatorio (vacío: solo el borde rojo).
    pub missing: SharedString,
    /// `className="font-mono uppercase"` del `Input` (la Clave de un proyecto).
    pub mono: bool,
}

impl FieldSpec {
    pub(crate) fn new(key: &'static str, label: impl Into<SharedString>, kind: FieldKind) -> Self {
        Self {
            key,
            label: label.into(),
            kind,
            required: false,
            full: false,
            placeholder: SharedString::default(),
            description: SharedString::default(),
            missing: SharedString::default(),
            mono: false,
        }
    }
    pub(crate) fn req(mut self, missing: &'static str) -> Self {
        self.required = true;
        self.missing = missing.into();
        self
    }
    pub(crate) fn full(mut self) -> Self {
        self.full = true;
        self
    }
    pub(crate) fn ph(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub(crate) fn desc(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }
    pub(crate) fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
}

#[derive(Clone, Debug)]
pub struct FormSpec {
    pub title: SharedString,
    pub submit: SharedString,
    /// `sm:max-w-[…]` del `Modal.Dialog`.
    pub width: f32,
    /// 2 = `grid gap-4 sm:grid-cols-2`; 1 = `flex flex-col gap-4` (`NewLead`).
    pub columns: u8,
    /// `Modal.CloseTrigger` arriba a la derecha (`NewLead` no lo lleva).
    pub close_trigger: bool,
    /// `Description` suelta al final del cuerpo (`NewLead`).
    pub note: Option<SharedString>,
    /// `true`: cada obligatorio vacío muestra su `FieldError`; `false`: el primero va al párrafo
    /// `text-sm text-danger sm:col-span-2` del final (`ProjectForm`, `ExpenseForm`).
    pub inline_errors: bool,
    /// `.modal__header + .modal__body { mt-2 }`: 8, o 0 cuando el `<Form>` queda en medio (`CustomerForm`).
    pub header_gap: f32,
    /// Relleno del cuerpo dentro de su `-mx-[3px]`: 3 (`p-[3px]`) o 4 en `FormModal`
    /// (`Modal.Body px-0` + rejilla `px-1`).
    pub body_pad_x: f32,
    /// Arriba y abajo: 3 (`p-[3px]`) o 7 en `FormModal` (3 + rejilla `py-1`).
    pub body_pad_y: f32,
    pub fields: Vec<FieldSpec>,
    /// Párrafo `rounded-2xl bg-surface-secondary p-3 text-sm sm:col-span-2` al final (el resumen de
    /// «Facturar horas»); `true` cuando no hay nada que facturar (`text-muted`, que ya hereda de
    /// `Modal.Body`, así que se pinta igual).
    pub callout: Option<(SharedString, bool)>,
    /// `extra` del pie: el `ConfirmButton` de la papelera (`danger-soft`, solo icono) a la izquierda.
    pub delete: Option<SharedString>,
}

/// Dónde vive el valor de cada campo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Input(usize),
    Area(usize),
    Password,
    Value,
}

/// Cuántos `InputState` y `TextareaState` reserva la app para los formularios.
pub const INPUT_SLOTS: usize = 12;
pub const AREA_SLOTS: usize = 3;

/// Reparte los campos entre los controles de la app, en el orden del formulario.
pub fn slots(spec: &FormSpec) -> Vec<Slot> {
    let (mut i, mut a) = (0usize, 0usize);
    spec.fields
        .iter()
        .map(|f| match f.kind {
            FieldKind::Text | FieldKind::Amount | FieldKind::Combo(_) if i < INPUT_SLOTS => {
                i += 1;
                Slot::Input(i - 1)
            }
            FieldKind::Area(_) if a < AREA_SLOTS => {
                a += 1;
                Slot::Area(a - 1)
            }
            FieldKind::Password => Slot::Password,
            _ => Slot::Value,
        })
        .collect()
}

/// `SOURCES`, su clave y su texto viven en `schwarck-core` (los usa también `leadToCustomer`).
pub use schwarck_core::models::{LEAD_SOURCES, lead_source_key, lead_source_label};

/// Etiqueta y color de un `StatusChip` (`parts.jsx`: `Chip size="sm" variant="soft"`).
pub type StatusTag = (&'static str, schwarck_ui::Tone);

/// Opciones de estado para el `StatusPill` de Propuestas y Cotizaciones.
pub const PROPOSAL_STATUS_CHOICES: &[(&str, &str, schwarck_ui::Tone)] = &[
    ("draft", "Borrador", schwarck_ui::Tone::Default),
    ("sent", "Enviada", schwarck_ui::Tone::Accent),
    ("viewed", "Vista", schwarck_ui::Tone::Accent),
    ("accepted", "Aceptada", schwarck_ui::Tone::Success),
    ("declined", "Rechazada", schwarck_ui::Tone::Danger),
    ("void", "Anulada", schwarck_ui::Tone::Default),
];

/// Opciones de etapa para el `StatusPill` de Leads (en el orden oficial de `LEAD_STAGES`).
pub const LEAD_STAGE_CHOICES: &[(&str, &str, schwarck_ui::Tone)] = &[
    ("new", "Nuevo", schwarck_ui::Tone::Default),
    ("contacted", "Contactado", schwarck_ui::Tone::Accent),
    ("qualified", "Calificado", schwarck_ui::Tone::Accent),
    ("proposal", "Propuesta", schwarck_ui::Tone::Warning),
    ("negotiation", "Negociación", schwarck_ui::Tone::Warning),
    ("won", "Ganado", schwarck_ui::Tone::Success),
    ("lost", "Perdido", schwarck_ui::Tone::Danger),
];

/// Opciones de estado para el `StatusPill` de Tareas (`TASK_ORDER`).
pub const TASK_STATUS_CHOICES: &[(&str, &str, schwarck_ui::Tone)] = &[
    ("request", "Solicitud", schwarck_ui::Tone::Accent),
    ("todo", "Por hacer", schwarck_ui::Tone::Default),
    ("doing", "En curso", schwarck_ui::Tone::Accent),
    ("review", "Revisión", schwarck_ui::Tone::Warning),
    ("done", "Hecho", schwarck_ui::Tone::Success),
];

/// `DOC_STATUS` de `domain.js:34`, con el estado calculado de `docStatus` (`finance::doc_status`).
pub fn doc_status(status: &str) -> StatusTag {
    use schwarck_ui::Tone;
    match status {
        "pending" => ("Por cobrar", Tone::Warning),
        "partial" => ("Pago parcial", Tone::Accent),
        "overdue" => ("Vencida", Tone::Danger),
        "paid" => ("Pagada", Tone::Success),
        "void" => ("Anulada", Tone::Default),
        "sent" => ("Enviada", Tone::Accent),
        "viewed" => ("Vista", Tone::Accent),
        "accepted" => ("Aceptada", Tone::Success),
        "declined" => ("Rechazada", Tone::Danger),
        "expired" => ("Caducada", Tone::Warning),
        "issued" => ("Emitido", Tone::Accent),
        _ => ("Borrador", Tone::Default),
    }
}

/// `LEAD_STAGES` de `domain.js:188`; una etapa desconocida cuenta como «Nuevo».
pub fn lead_stage(stage: &str) -> StatusTag {
    use schwarck_ui::Tone;
    match stage {
        "contacted" => ("Contactado", Tone::Accent),
        "qualified" => ("Calificado", Tone::Accent),
        "proposal" => ("Propuesta", Tone::Warning),
        "negotiation" => ("Negociación", Tone::Warning),
        "won" => ("Ganado", Tone::Success),
        "lost" => ("Perdido", Tone::Danger),
        _ => ("Nuevo", Tone::Default),
    }
}

/// `STAGE_ICON` de `Leads.jsx:209`: visto al ganar, aspa al perder y círculo en el resto.
pub fn lead_stage_icon(stage: &str) -> schwarck_ui::IconName {
    use schwarck_ui::IconName;
    match stage {
        "won" => IconName::CircleCheck,
        "lost" => IconName::CircleXmark,
        _ => IconName::Circle,
    }
}

/// Opciones de estado de un proyecto en orden de menú (para [`schwarck_ui::StatusPill`]).
pub const PROJECT_STATUS_CHOICES: &[(&str, &str, schwarck_ui::Tone)] = &[
    ("pending", "Pendiente", schwarck_ui::Tone::Warning),
    ("active", "En curso", schwarck_ui::Tone::Accent),
    ("paused", "En pausa", schwarck_ui::Tone::Default),
    ("completed", "Completado", schwarck_ui::Tone::Success),
];

/// `PROJECT_STATUS` (`negocio-work.js:14`) con `STATUS_COLOR` de `Proyectos.jsx:55`.
pub fn project_status(status: &str) -> StatusTag {
    use schwarck_ui::Tone;
    match status {
        "active" => ("En curso", Tone::Accent),
        "paused" => ("En pausa", Tone::Default),
        "completed" | "done" => ("Completado", Tone::Success),
        _ => ("Pendiente", Tone::Warning),
    }
}

/// `TASK_STATUS` (`negocio-work.js:21`) con `COLOR` de `Tareas.jsx:60`.
pub fn task_status(status: &str) -> StatusTag {
    use schwarck_ui::Tone;
    match status {
        "request" => ("Solicitud", Tone::Accent),
        "doing" => ("En curso", Tone::Accent),
        "review" => ("Revisión", Tone::Warning),
        "done" => ("Hecho", Tone::Success),
        _ => ("Por hacer", Tone::Default),
    }
}

/// `CAMPAIGN_STATUS` (`negocio-contenido.js:212`) con el color del chip de `CAMPAIGN_CHIP`
/// (`MarketingMas.jsx:59`): planificada en gris, en marcha en acento y terminada en verde.
/// Un estado vacío o desconocido cuenta como «Planificada», igual que `c.status || 'planned'`.
pub fn campaign_status(status: &str) -> StatusTag {
    match status {
        "active" => ("En marcha", schwarck_ui::Tone::Accent),
        "paused" => ("En pausa", schwarck_ui::Tone::Warning),
        "done" => ("Terminada", schwarck_ui::Tone::Success),
        _ => ("Planificada", schwarck_ui::Tone::Default),
    }
}

/// `METHODS` de `negocio-core.js`.
pub const PAY_METHODS: &[(&str, &str)] = &[
    ("pagomovil", "Pago Móvil"),
    ("transfer", "Transferencia en Bs"),
    ("zelle", "Zelle"),
    ("binance", "Binance Pay"),
    ("usdt", "USDT en red"),
    ("wise", "Wise"),
    ("paypal", "PayPal"),
    ("cash", "Efectivo"),
    ("other", "Otro"),
];

/// `SOURCES` de `negocio-gastos.js`: de dónde sale la tasa de un pago.
pub const RATE_SOURCES: &[(&str, &str)] =
    &[("BCV", "BCV"), ("Paralelo", "Paralelo"), ("Binance P2P", "Binance P2P"), ("Banco", "Banco"), ("Acordada", "Acordada")];

/// `strongest` de `negocio-core.js`: la moneda que vale más (`EUR > USD > USDT > VES`); empate, la primera.
pub fn strongest<'a>(a: &'a str, b: &'a str) -> &'a str {
    let s = |c: &str| match c {
        "EUR" => 4,
        "USD" => 3,
        "USDT" => 2,
        "VES" => 1,
        _ => 0,
    };
    if s(a) >= s(b) { a } else { b }
}

/// `unitName`: cómo se nombra la moneda junto a una tasa («1 USD = 36,50 Bs»).
pub fn unit_name(code: &str) -> &str {
    if code == "VES" { "Bs" } else { code }
}

/// `methodLabel`: el texto del método, o el texto antiguo tal cual.
pub fn pay_method_label(m: &str) -> String {
    PAY_METHODS
        .iter()
        .find(|(k, l)| k.eq_ignore_ascii_case(m.trim()) || l.eq_ignore_ascii_case(m.trim()))
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| if m.trim().is_empty() { "Otro".into() } else { m.trim().to_string() })
}

/// `PRIORITY` de `negocio-work.js` (`normal` es la clave antigua de «Media»).
pub const TASK_PRIORITIES: &[(&str, &str)] = &[("low", "Baja"), ("medium", "Media"), ("high", "Alta")];

/// Clave web de la prioridad (`normal` era la «Media» antigua de la app).
pub fn task_priority_key(p: &str) -> &str {
    if p == "normal" { "medium" } else { p }
}

/// `PRIORITY[t.priority][0]`: «Baja», «Media» o «Alta»; sin prioridad, nada.
pub fn task_priority_label(p: &str) -> Option<&'static str> {
    let k = task_priority_key(p);
    TASK_PRIORITIES.iter().find(|(key, _)| *key == k).map(|(_, l)| *l)
}

/// `plain` del buscador web (`App.jsx`): minúsculas y sin diacríticos, para que «facturacion»
/// encuentre «Facturación» y «nino» encuentre «Niño».
pub fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Una plantilla de `PROPOSAL_TEMPLATES` (`negocio-propuesta.js`): clave, etiqueta, título de la hoja
/// y las líneas de precio (`[nombre, descripción]`, a cantidad 1 y precio 0).
pub type ProposalTemplate = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

pub const PROPOSAL_TEMPLATES: &[ProposalTemplate] = &[
    (
        "app",
        "App para Android",
        "Tu app para Android, de la idea a Google Play",
        &[
            ("Diseño de la app", "Flujos y pantallas en claro y en oscuro"),
            ("Desarrollo para Android", "Kotlin y Jetpack Compose"),
            ("Publicación en Google Play", "Ficha, capturas y primera versión"),
        ],
    ),
    (
        "web",
        "Sitio web",
        "Diseño y desarrollo de tu sitio web",
        &[
            ("Estrategia y estructura", "Mapa del sitio y contenidos"),
            ("Diseño", "Páginas principales en claro y en oscuro"),
            ("Desarrollo y publicación", "Sitio rápido, accesible y en línea"),
        ],
    ),
    (
        "brand",
        "Identidad de marca",
        "Identidad de marca",
        &[
            ("Logotipo e isotipo", "Versiones y archivos finales"),
            ("Sistema visual", "Colores, tipografía y aplicaciones"),
            ("Manual de marca", "Guía de uso en PDF"),
        ],
    ),
    ("blank", "En blanco", "", &[]),
];

/// `PROPOSAL_TEMPLATES[kind] || PROPOSAL_TEMPLATES.blank`.
pub fn proposal_template(key: &str) -> ProposalTemplate {
    PROPOSAL_TEMPLATES.iter().copied().find(|t| t.0 == key).unwrap_or(PROPOSAL_TEMPLATES[PROPOSAL_TEMPLATES.len() - 1])
}

/// «Una línea por» de `BillHours`: clave de `billWork`, texto y `Description` de cada `Radio`.
pub const BILL_GROUPS: &[(&str, &str, &str)] = &[
    ("task", "Tarea", "Las horas de cada tarea juntas."),
    ("day", "Día", "El trabajo de cada día."),
    ("entry", "Entrada", "Cada registro de horas por separado."),
];

/// `CAMPAIGN_STATUS` de `negocio-contenido.js` + `paused` (Meta Ads).
pub const CAMPAIGN_STATUS: &[(&str, &str)] = &[("planned", "Planificada"), ("active", "En marcha"), ("paused", "En pausa"), ("done", "Terminada")];

/// El formulario de cada ventana. `editing` distingue «Nuevo…» de «Editar…»; `values` permite
/// etiquetas que dependen de lo elegido (la moneda en «Presupuesto (USD)»).
pub fn form_spec(kind: ModalKind, editing: bool, values: &BTreeMap<&'static str, String>) -> FormSpec {
    use FieldKind::*;
    let cur = values.get("currency").map(String::as_str).filter(|c| !c.is_empty()).unwrap_or("USD").to_string();
    let base = |title: &str, submit: &str, width: f32, fields: Vec<FieldSpec>| FormSpec {
        title: SharedString::from(title.to_string()),
        submit: SharedString::from(submit.to_string()),
        width,
        columns: 2,
        close_trigger: true,
        note: None,
        inline_errors: true,
        header_gap: 8.0,
        body_pad_x: 4.0,
        body_pad_y: 7.0,
        fields,
        callout: None,
        delete: None,
    };
    match kind {
        ModalKind::Login => FormSpec {
            columns: 1,
            ..base(
                "Conectar con Supabase",
                "Entrar y sincronizar",
                440.0,
                vec![
                    FieldSpec::new("email", "Correo", Text).req("Escribe tu correo.").ph("tu@correo.com"),
                    FieldSpec::new("password", "Contraseña", Password).req("Escribe tu contraseña."),
                ],
            )
        },
        // `CustomerForm` (`Clientes.jsx:33-113`).
        ModalKind::NewCustomer | ModalKind::EditCustomer => FormSpec {
            header_gap: 0.0,
            body_pad_x: 3.0,
            body_pad_y: 3.0,
            ..base(
            if editing { "Editar cliente" } else { "Nuevo cliente" },
            if editing { "Guardar" } else { "Crear cliente" },
            560.0,
            vec![
                FieldSpec::new("name", "Nombre", Text).req("Escribe su nombre.").ph("María Pérez"),
                FieldSpec::new("company", "Empresa", Text).ph("Empresa C.A."),
                FieldSpec::new("email", "Correo", Text),
                FieldSpec::new("phone", "Teléfono", Text),
                FieldSpec::new("website", "Web", Text).ph("empresa.com"),
                FieldSpec::new("tax_id", "RIF, cédula o NIF", Text).ph("J-12345678-9"),
                FieldSpec::new("address", "Dirección", Area(2)).full(),
                FieldSpec::new("currency", "Moneda en la que le facturas", Currency).full(),
                FieldSpec::new("notes", "Notas", Area(2)).full().desc("Solo las ves tú."),
            ],
        )
        },
        // `NewLead` (`Leads.jsx:813-876`): lo mínimo, una columna y sin botón de cerrar.
        ModalKind::NewLead => FormSpec {
            columns: 1,
            close_trigger: false,
            body_pad_x: 3.0,
            body_pad_y: 3.0,
            note: Some("El primer contacto queda para hoy. Lo demás se completa en su ficha.".into()),
            ..base(
                "Nuevo lead",
                "Crear lead",
                440.0,
                vec![
                    FieldSpec::new("name", "Nombre o empresa", Text).req("Escribe cómo se llama.").ph("Laura Díaz"),
                    FieldSpec::new("interest", "Qué le interesa", Text).ph("Una app para su panadería"),
                    FieldSpec::new("source", "De dónde llegó", Select(Options::Static(LEAD_SOURCES))),
                ],
            )
        },
        // `ServiceForm` (`Catalogo.jsx:17-65`).
        ModalKind::NewCatalogItem | ModalKind::EditCatalogItem => base(
            if editing { "Editar servicio" } else { "Nuevo servicio" },
            if editing { "Guardar" } else { "Añadir al catálogo" },
            600.0,
            vec![
                FieldSpec::new("image", "Foto", Photo).full(),
                FieldSpec::new("name", "Nombre", Text).req("").full().ph("Diseño de interfaz"),
                FieldSpec::new("description", "Descripción", Area(2)).full().ph("Lo que incluye, en una línea."),
                FieldSpec::new("category", "Categoría", Combo(Options::CatalogCategories)).ph("Diseño"),
                FieldSpec::new("unit", "Cómo se cobra", Select(Options::Static(schwarck_core::catalog::UNIT_OPTIONS))),
                FieldSpec::new("price", "Precio", Amount),
                FieldSpec::new("currency", "Moneda", Currency).full(),
                FieldSpec::new("taxed", values.get("__tax").map_or("Lleva impuesto".to_string(), |t| format!("Lleva {t}")), Switch)
                    .full()
                    .desc("Al ponerlo en una factura o cotización sin impuesto, se le añade solo."),
            ],
        ),
        // `ProjectForm` (`Proyectos.jsx:77-164`): solo para editar; crear es el asistente `NuevoProyecto`.
        ModalKind::EditProject => {
            let code = values.get("code").map(|c| schwarck_core::work::clean_code(c)).filter(|c| !c.is_empty()).unwrap_or_else(|| "WEB".into());
            FormSpec {
                inline_errors: false,
                ..base(
                    "Editar proyecto",
                    "Guardar",
                    560.0,
                    vec![
                        FieldSpec::new("name", "Nombre", Text).req("").ph("Rediseño de la web"),
                        FieldSpec::new("code", "Clave", Text).mono().ph("WEB").desc(format!("Las tareas se numeran con ella: {code}-12.")),
                        FieldSpec::new("customer", "Cliente", Select(Options::Customers)).ph("¿De quién es?"),
                        FieldSpec::new("currency", "Moneda", Currency).full(),
                        FieldSpec::new("budget", format!("Presupuesto ({cur})"), Amount),
                        FieldSpec::new("rate", format!("Tarifa por hora ({cur})"), Amount).desc("La de sus tareas y horas, si no tienen otra."),
                        FieldSpec::new("start", "Empieza", Date),
                        FieldSpec::new("due", "Entrega", Date),
                        FieldSpec::new("description", "Descripción", Area(2)).full(),
                    ],
                )
            }
        }
        // Negocio › Espacios: todo lo que se puede cambiar de un espacio, con los datos fiscales con
        // los que factura a su cliente (si el cliente factura con varias empresas, cada espacio la suya).
        ModalKind::NewSpace | ModalKind::EditSpace => {
            let sub = values.get("parent").is_some_and(|v| !v.is_empty());
            let title = if editing {
                "Editar espacio"
            } else if sub {
                "Nueva subdivisión"
            } else {
                "Nuevo espacio"
            };
            FormSpec {
                delete: editing.then(|| "Quitar espacio".into()),
                ..base(
                    title,
                    if editing { "Guardar" } else { "Crear espacio" },
                    600.0,
                    vec![
                        FieldSpec::new("name", "Nombre", Text).req("Ponle un nombre.").ph("Patryk BioHacker"),
                        FieldSpec::new("key", "Clave", Text).req("Pon una clave de 2 a 4 letras.").mono().ph("PBR").desc("De 2 a 4 letras; identifica el espacio en la barra y los proyectos."),
                        FieldSpec::new("parent", "Dentro de", Select(Options::Spaces)).ph("Ninguno (primer nivel)").desc("Para subdivisiones: lo de aquí también se ve al elegir el de arriba."),
                        FieldSpec::new("group", "Grupo", Text).ph("Patricio Fernández").desc("Para juntar varios en la barra."),
                        FieldSpec::new("color", "Color", Swatches(&schwarck_core::spaces::SPACE_SWATCHES)).full(),
                        FieldSpec::new("icon", "Icono", Mark).full().desc("Para reconocerlo de un vistazo en la barra, los menús y las listas."),
                        FieldSpec::new("invoicing", "Se factura desde la app", Switch).desc("Apágalo para solo tareas y horas, como en GTC."),
                        FieldSpec::new("internal", "Trabajo interno", Switch).desc("Productos propios del estudio."),
                        FieldSpec::new("currency", "Moneda", Currency).full(),
                        FieldSpec::new("rate", format!("Tarifa por hora ({cur})"), Amount).desc("Vacío: la general."),
                        FieldSpec::new("budget", format!("Presupuesto de gasto al mes ({cur})"), Amount),
                        FieldSpec::new("customer", "Cliente al que se factura", Select(Options::Customers)).ph("Ninguno").full(),
                        FieldSpec::new("legal_name", "Razón social", Text).ph("FisioForHealth C.A.").desc("Con la que salen sus facturas; vacío: la del cliente."),
                        FieldSpec::new("tax_id", "RIF o identificación fiscal", Text).ph("J-12345678-9"),
                        FieldSpec::new("fiscal_address", "Dirección fiscal", Area(2)).full(),
                        FieldSpec::new("billing_email", "Correo de facturación", Text).full(),
                        FieldSpec::new("archived", "Archivado", Switch).full().desc("No sale en la barra ni en los menús; lo suyo se sigue viendo con «Todos»."),
                    ],
                )
            }
        }
        ModalKind::MoveSpace => {
            let name = values.get("__name").cloned().unwrap_or_default();
            let summary = values.get("__summary").cloned().unwrap_or_default();
            FormSpec {
                callout: Some((format!("Tiene {summary}. Pasa todo a otro espacio y después se quita.").into(), false)),
                ..base(
                    &format!("Quitar {name}"),
                    "Pasar y quitar",
                    480.0,
                    vec![FieldSpec::new("target", "Pasar lo suyo a", Select(Options::SpaceTargets)).req("Elige a qué espacio pasa.").ph("Elegir…").full()],
                )
            }
        }
        // `BillHours` (`Proyectos.jsx:276-319`): el tramo, cómo agrupar y el resumen de lo que entra.
        ModalKind::BillHours => {
            let name = values.get("__project").cloned().unwrap_or_default();
            let summary = values.get("__summary").cloned().unwrap_or_default();
            let nothing = values.get("__nothing").is_some_and(|v| !v.is_empty());
            FormSpec {
                callout: Some((summary.into(), nothing)),
                ..base(
                    &format!("Facturar horas de {name}"),
                    "Crear la factura",
                    560.0,
                    vec![
                        FieldSpec::new("period", "Qué horas", Select(Options::Static(&schwarck_core::work::BILL_PERIODS))).full(),
                        FieldSpec::new("group", "Una línea por", Radio(BILL_GROUPS)).full(),
                    ],
                )
            }
        }
        // La web crea la tarea en el tablero y abre su ficha (`Tarea.jsx`); aquí se piden sus datos.
        ModalKind::NewTask => base(
            "Nueva tarea",
            "Crear tarea",
            560.0,
            vec![
                FieldSpec::new("title", "Título", Text).req("Escribe qué hay que hacer.").full().ph("¿Qué hay que hacer?"),
                FieldSpec::new("project", "Proyecto", Select(Options::Projects)).req("Elige el proyecto.").ph("Elegir…"),
                FieldSpec::new("priority", "Prioridad", Select(Options::Static(TASK_PRIORITIES))),
                FieldSpec::new("due", "Fecha límite", Date),
            ],
        ),
        ModalKind::NewDoc(t) => base(
            match t {
                "quote" => "Nueva cotización",
                "proposal" => "Nueva propuesta",
                _ => "Nueva factura",
            },
            "Crear",
            560.0,
            vec![
                FieldSpec::new("description", "Concepto", Text).req("").full(),
                FieldSpec::new("price", "Importe", Amount),
                FieldSpec::new("tax", "IVA (%)", Amount),
                FieldSpec::new("notes", "Notas", Area(2)).full(),
            ],
        ),
        ModalKind::AddDocLine => base(
            "Añadir línea",
            "Añadir",
            560.0,
            vec![
                FieldSpec::new("description", "Descripción", Text).req("").full(),
                FieldSpec::new("qty", "Cantidad", Amount),
                FieldSpec::new("price", "Precio", Amount),
            ],
        ),
        // `ExpenseForm` (`Gastos.jsx:73-229`): la tasa y su fuente salen cuando la moneda no es la
        // principal; editando, la papelera del pie lo borra.
        ModalKind::NewExpense | ModalKind::EditExpense => {
            let home = schwarck_core::models::BASE_CURRENCY;
            let v = |k: &str| values.get(k).map(String::as_str).unwrap_or("");
            let mut fields = vec![
                FieldSpec::new("title", "Concepto", Text).req("Escribe el concepto.").full().ph("Suscripción de Figma"),
                FieldSpec::new("amount", "Importe", Amount),
                FieldSpec::new("currency", "Moneda", Currency).full(),
            ];
            if cur != home {
                let strong = strongest(&cur, home);
                let other = if strong == cur { home } else { cur.as_str() };
                let amount = parse_amount_es(v("amount")).unwrap_or(0.0);
                let rate = parse_amount_es(v("rate")).unwrap_or(0.0);
                let desc = match schwarck_core::finance::convert(amount, &cur, home, rate) {
                    Some(x) => format!("Son {}.", schwarck_core::models::money(schwarck_core::finance::round2(x), home)),
                    None => "Con ella se pasa a tu moneda principal; no cambia aunque cambie la tasa.".to_string(),
                };
                fields.push(FieldSpec::new("rate", format!("Tasa del día: 1 {} = … {}", unit_name(strong), unit_name(other)), Amount).desc(desc));
                fields.push(FieldSpec::new("source", "Fuente de la tasa", Select(Options::Static(RATE_SOURCES))));
            }
            fields.extend([
                FieldSpec::new("date", "Fecha del pago", Date),
                FieldSpec::new("category", "Categoría", Select(Options::ExpenseCategories)).ph("Sin categoría"),
                FieldSpec::new("vendor", "Proveedor", Combo(Options::Vendors)).ph("Figma"),
                FieldSpec::new("domain", "Web del proveedor", Text).ph("figma.com").desc("Con ella se ve su logo."),
                FieldSpec::new("method", "Forma de pago", Text).ph("Tarjeta, Zelle, efectivo…"),
                FieldSpec::new("recurrence", "Repetición", Select(Options::Static(&schwarck_core::dinero::EXPENSE_RECURRENCE))).desc("Suscripciones, hosting, mantenimiento…"),
                FieldSpec::new("receipt", "Recibo", Receipt),
                FieldSpec::new("notes", "Notas", Area(2)).full(),
            ]);
            let editing = kind == ModalKind::EditExpense;
            FormSpec {
                inline_errors: false,
                delete: editing.then(|| SharedString::from("Eliminar gasto")),
                ..base(if editing { "Editar gasto" } else { "Nuevo gasto" }, "Guardar gasto", 560.0, fields)
            }
        }
        // «Cambiar categoría» de la barra de acciones: `Categoría de N gastos`.
        ModalKind::RecatExpenses => {
            let n: usize = values.get("__n").and_then(|x| x.parse().ok()).unwrap_or(0);
            base(
                &format!("Categoría de {}", if n == 1 { "1 gasto".to_string() } else { format!("{n} gastos") }),
                "Cambiar",
                560.0,
                vec![FieldSpec::new("category", "Categoría", Select(Options::ExpenseCategories)).full()],
            )
        }
        // `CampaignForm` (`MarketingMas.jsx:466-549`); editando, la papelera del pie.
        ModalKind::NewCampaign | ModalKind::EditCampaign => {
            let editing = kind == ModalKind::EditCampaign;
            FormSpec {
                delete: editing.then(|| SharedString::from("Eliminar campaña")),
                ..base(
                    if editing { "Editar campaña" } else { "Nueva campaña" },
                    if editing { "Guardar" } else { "Crear campaña" },
                    640.0,
                    vec![
                        FieldSpec::new("name", "Nombre", Text).req("").full().ph("Lanzamiento de la versión 2"),
                        FieldSpec::new("brand", "Marca", Select(Options::Brands)),
                        FieldSpec::new("status", "Estado", Select(Options::Static(CAMPAIGN_STATUS))),
                        FieldSpec::new("platform", "Plataforma", Select(Options::Static(&schwarck_core::campaigns::PLATFORMS))).ph("Elegir…"),
                        FieldSpec::new("campaign_type", "Tipo de campaña", Select(Options::Static(&schwarck_core::campaigns::CAMPAIGN_KINDS))).ph("Elegir…"),
                        FieldSpec::new("goal", "Qué quieres conseguir", Area(2)).full().ph("50 descargas, 10 clientes nuevos…"),
                        FieldSpec::new("objective", "Objetivo", Select(Options::Objectives)).ph("Elegir…").desc("Los mismos de Meta Ads."),
                        FieldSpec::new("url", "Enlace", Text).ph("schwarck.com/app").desc("A dónde llevan sus publicaciones y anuncios."),
                        FieldSpec::new("color", "Color", Swatches(&schwarck_core::marketing::CAMPAIGN_COLORS)).full(),
                        FieldSpec::new("icon", "Icono", Mark).full().desc("Para reconocerla en el calendario, el tablero y el feed."),
                        FieldSpec::new("start", "Empieza", Date),
                        FieldSpec::new("end", "Termina", Date),
                        FieldSpec::new("budget", "Presupuesto", Amount),
                        FieldSpec::new("budget_type", "Tipo de presupuesto", Select(Options::Static(&schwarck_core::campaigns::BUDGET_TYPES))).ph("Toda la campaña"),
                        FieldSpec::new("spent", "Gastado hasta hoy", Amount).desc("Todo: anuncios, diseño…"),
                        FieldSpec::new("currency", "Moneda", Currency),
                        FieldSpec::new("target", "Leads que esperas", Amount).desc("Para ver el avance y el coste por lead."),
                        FieldSpec::new("per_week", "Publicaciones por semana", Amount).desc("El ritmo de la campaña; el reparto se ajusta en su ficha."),
                        FieldSpec::new("message", "Mensaje clave", Area(2)).full().ph("La idea que repiten todas las piezas: «Ahorra sin pensarlo»."),
                        FieldSpec::new("notes", "Notas", Area(2)).full(),
                    ],
                )
            }
        }
        // Un anuncio de una campaña. Los números son los del exportable de Meta Ads u otra red.
        ModalKind::NewAd | ModalKind::EditAd => base(
            if kind == ModalKind::EditAd { "Editar anuncio" } else { "Nuevo anuncio" },
            if kind == ModalKind::EditAd { "Guardar" } else { "Crear anuncio" },
            680.0,
            vec![
                FieldSpec::new("name", "Nombre", Text).req("").full().ph("Reel de lanzamiento, 25 a 40 años"),
                FieldSpec::new("post", "Publicación que promociona", Select(Options::CampaignPosts)).full(),
                FieldSpec::new("channel", "Red", Select(Options::Static(&schwarck_core::marketing::CHANNELS))),
                FieldSpec::new("status", "Estado", Select(Options::Static(&schwarck_core::campaigns::AD_STATUS))),
                FieldSpec::new("url", "Enlace", Text).full().ph("El de la campaña").desc("Solo si este anuncio lleva a otra página."),
                FieldSpec::new("budget", "Presupuesto", Amount),
                FieldSpec::new("spent", "Importe gastado", Amount).desc("Se suma solo a lo gastado en la campaña."),
                FieldSpec::new("impressions", "Impresiones", Amount).desc("Veces que se mostró el anuncio."),
                FieldSpec::new("reach", "Alcance", Amount).desc("Personas que lo vieron."),
                FieldSpec::new("results", "Resultados", Amount).desc("Leads, registros, visitas al perfil o compras."),
                FieldSpec::new("cost_per_result", "Coste por resultado", Amount).desc("Vacío: se calcula automáticamente."),
                FieldSpec::new("link_clicks", "Clics en el enlace", Amount),
                FieldSpec::new("clicks", "Clics (todos)", Amount),
                FieldSpec::new("cpc", "CPC (clic en enlace)", Amount).desc("Vacío: se calcula automáticamente."),
                FieldSpec::new("cost_per_lpv", "Coste visita pág. destino", Amount),
                FieldSpec::new("purchases", "Compras atribuidas", Amount),
                FieldSpec::new("notes", "Notas del anuncio", Area(2)).full(),
            ],
        ),
        // Una llave de la API de Negocio: para qué es y qué puede hacer.
        ModalKind::NewApiKey => {
            use schwarck_core::api_keys::{PRESETS, SCOPES};
            let mut fields = vec![
                FieldSpec::new("name", "Para qué aplicación es", Text).req("").full().ph("Conector del estudio"),
                FieldSpec::new("preset", "Qué puede hacer", Radio(&PRESETS)).full(),
            ];
            if values.get("preset").is_some_and(|p| p == "custom") {
                fields.extend(SCOPES.iter().map(|&(k, label, desc)| FieldSpec::new(k, label, Switch).desc(desc)));
            }
            base("Nueva conexión", "Crear conexión", 600.0, fields)
        }
        // `AssetForm` de la ficha de una marca.
        ModalKind::AddBrandAsset => base(
            "Añadir imagen por dirección",
            "Añadir",
            560.0,
            vec![
                FieldSpec::new("title", "Nombre", Text).req("").full().ph("Pantalla de inicio"),
                FieldSpec::new("url", "Dirección de la imagen", Text).req("").full().ph("/img/… o https://…").desc("Una ruta del sitio (/img/…) o una dirección https."),
                FieldSpec::new("darkUrl", "Versión oscura", Text).full().ph("Opcional").desc("Si la tiene, se usa al ver los recursos en oscuro."),
            ],
        ),
        // `SvgForm`.
        ModalKind::AddBrandSvg => base(
            "Añadir SVG",
            "Añadir",
            640.0,
            vec![
                FieldSpec::new("title", "Nombre", Text).req("").full().ph("Logo en blanco"),
                FieldSpec::new("code", "Código", Area(8)).req("").full().ph("<svg …>…</svg>").desc("Pega el código completo, desde <svg hasta </svg>."),
            ],
        ),
        ModalKind::NewPage => base(
            "Nueva página",
            "Crear página",
            560.0,
            vec![
                FieldSpec::new("title", "Título", Text).req("").full().ph("Sin título"),
                FieldSpec::new("summary", "Resumen", Area(3)).full(),
            ],
        ),
        ModalKind::NewChat => base(
            "Nuevo mensaje",
            "Enviar",
            560.0,
            vec![
                FieldSpec::new("author", "Autor", Text).full().ph("Schwarck Estudio"),
                FieldSpec::new("body", "Mensaje", Area(3)).req("").full(),
            ],
        ),
        // Como la tasa de `payments.jsx:108-113`: «Tasa del día: 1 USD = … Bs».
        ModalKind::SetBcvRate => FormSpec {
            columns: 1,
            ..base(
                "Tasa del día",
                "Guardar",
                440.0,
                vec![FieldSpec::new("rate", "Tasa del día: 1 USD = … Bs", Amount)
                    .req("Escribe una tasa mayor que cero.")
                    .desc("Con ella se pasan a bolívares los estados de cuenta y los recordatorios.")],
            )
        },
        // `PaymentForm` (`payments.jsx:56-133`). Lo que no es un campo llega en `__…`: el número,
        // la moneda, el saldo, si es borrador y si ya se avisó de que sobra.
        ModalKind::RecordPayment => {
            let v = |k: &str| values.get(k).map(String::as_str).unwrap_or("");
            let home = schwarck_core::models::BASE_CURRENCY;
            let cur = if v("__cur").is_empty() { home } else { v("__cur") };
            let due: f64 = v("__due").parse().unwrap_or(0.0);
            let amount = parse_amount_es(v("amount")).unwrap_or(0.0);
            let over = amount > due + 0.005;
            let number = if v("__number").is_empty() { "Factura" } else { v("__number") };
            let submit = if over && v("__confirm").is_empty() {
                "Registrar igual".to_string()
            } else {
                format!("Registrar {}", schwarck_core::models::money(amount, cur))
            };
            let mut fields = vec![
                FieldSpec::new("amount", format!("Importe ({cur})"), Amount).desc(format!("Saldo: {}", schwarck_core::models::money(due, cur))),
                FieldSpec::new("date", "Fecha", Date),
            ];
            if cur != home {
                let strong = strongest(cur, home);
                let other = if strong == cur { home } else { cur };
                let rate = parse_amount_es(v("rate")).unwrap_or(0.0);
                let desc = match schwarck_core::finance::convert(amount, cur, home, rate) {
                    Some(x) => format!("Son {} en tu moneda principal.", schwarck_core::models::money(schwarck_core::finance::round2(x), home)),
                    None => format!("Con ella el pago pasa a {home} en los informes."),
                };
                fields.push(FieldSpec::new("rate", format!("Tasa del día: 1 {} = … {}", unit_name(strong), unit_name(other)), Amount).desc(desc));
                fields.push(FieldSpec::new("source", "Fuente de la tasa", Select(Options::Static(RATE_SOURCES))));
            }
            fields.push(FieldSpec::new("method", "Forma de pago", Select(Options::PayMethods)));
            fields.push(FieldSpec::new("note", "Referencia", Text).ph("Opcional"));
            fields.push(FieldSpec::new("receipt", "Generar recibo", Switch).full().desc(if v("__draft").is_empty() {
                "Queda en Facturas, enlazado a este pago."
            } else {
                "Al registrar un pago, la factura deja de ser borrador."
            }));
            FormSpec { inline_errors: false, ..base(&format!("Registrar pago · {number}"), &submit, 560.0, fields) }
        }
        // Lo de cada portal (calendario, peticiones, tablón, reporte, recursos, reuniones, cifras y leads).
        ModalKind::PortalItem(f) => {
            let (title, submit, width, fields, note) = crate::portal_cliente::form_fields(f, values);
            FormSpec { note: note.map(SharedString::from), ..base(&title, &submit, width, fields) }
        }
        ModalKind::CommandPalette
        | ModalKind::WidgetGallery
        | ModalKind::ProposalTemplates
        | ModalKind::LostLead
        | ModalKind::LeadOnboarding
        | ModalKind::NewProject
        | ModalKind::HoursEntry
        | ModalKind::PortalPerms
        | ModalKind::PortalNew
        | ModalKind::PortalCreds
        | ModalKind::PortalNewUser
        | ModalKind::PortalClaude
        | ModalKind::NewPayTemplate
        | ModalKind::LibEdit
        | ModalKind::PayEdit
        | ModalKind::TaskSummary
        | ModalKind::BusinessBrief
        | ModalKind::NewPost => base("", "", 560.0, vec![]),
    }
}

/// Año y mes de una fecha ISO (`2026-12-06` → `(2026, 12)`), para abrir el calendario en su mes.
pub fn iso_year_month(iso: &str) -> Option<(i32, u32)> {
    let mut it = iso.trim().splitn(3, '-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    (1..=12).contains(&m).then_some((y, m))
}

/// Hoy en el reloj del equipo, como `todayISO()` de la web (fecha local, no UTC).
pub fn local_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Un importe como lo escribe `NumberField` en `es-VE` (`maximumFractionDigits: 4`): «1.234,5».
pub fn amount_text_es(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let neg = v < 0.0;
    let s = format!("{:.4}", v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = frac.trim_end_matches('0');
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let mut out = if neg { format!("-{grouped}") } else { grouped };
    if !frac.is_empty() {
        out.push(',');
        out.push_str(frac);
    }
    out
}

/// `NumberField` en `es-VE`: acepta «1.234,56», «1234,56» y «1234.56». Los puntos que solo
/// separan grupos de tres cifras («26.500», «1.000.000», como los escribe `amount_text_es`) son
/// de miles, igual que en el formato del país; un punto con una, dos o más de tres cifras detrás
/// («52.40») se toma como decimal.
pub fn parse_amount_es(text: &str) -> Option<f64> {
    let t: String = text.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let grouped = |s: &str| {
        let digits = s.strip_prefix('-').unwrap_or(s);
        let mut parts = digits.split('.');
        let head = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        !rest.is_empty()
            && (1..=3).contains(&head.len())
            && head.chars().all(|c| c.is_ascii_digit())
            && rest.iter().all(|g| g.len() == 3 && g.chars().all(|c| c.is_ascii_digit()))
    };
    let normalized = match (t.rfind(','), t.rfind('.')) {
        (Some(c), Some(d)) if c > d => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(_), None) => t.replace(',', "."),
        (None, Some(_)) if grouped(&t) => t.replace('.', ""),
        _ => t,
    };
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_tags_follow_web_maps() {
        use schwarck_ui::Tone;
        assert_eq!(doc_status("pending"), ("Por cobrar", Tone::Warning));
        assert_eq!(doc_status("partial"), ("Pago parcial", Tone::Accent));
        assert_eq!(doc_status("expired"), ("Caducada", Tone::Warning));
        assert_eq!(doc_status("draft"), ("Borrador", Tone::Default));
        assert_eq!(lead_stage("contacted"), ("Contactado", Tone::Accent));
        assert_eq!(lead_stage("proposal"), ("Propuesta", Tone::Warning));
        assert_eq!(lead_stage("raro"), ("Nuevo", Tone::Default));
        assert_eq!(project_status("active"), ("En curso", Tone::Accent));
        assert_eq!(project_status("completed"), ("Completado", Tone::Success));
        assert_eq!(task_status("done"), ("Hecho", Tone::Success));
        assert_eq!(task_status("review"), ("Revisión", Tone::Warning));
    }

    #[test]
    fn campaign_status_matches_web_labels_and_colors() {
        use schwarck_ui::Tone;
        assert_eq!(campaign_status("active"), ("En marcha", Tone::Accent));
        assert_eq!(campaign_status("paused"), ("En pausa", Tone::Warning));
        assert_eq!(campaign_status("done"), ("Terminada", Tone::Success));
        assert_eq!(campaign_status("planned"), ("Planificada", Tone::Default));
        assert_eq!(campaign_status(""), ("Planificada", Tone::Default));
    }

    #[test]
    fn proposal_template_falls_back_to_blank() {
        assert_eq!(proposal_template("web").1, "Sitio web");
        assert_eq!(proposal_template("web").3.len(), 3);
        let blank = proposal_template("no-existe");
        assert_eq!(blank.0, "blank");
        assert!(blank.3.is_empty());
    }

    #[test]
    fn plain_strips_accents_and_case() {
        assert_eq!(plain("Facturación"), "facturacion");
        assert_eq!(plain("NIÑO Pingüino"), "nino pinguino");
        assert!(plain("Catálogo · Ventas").contains(&plain("catalogo")));
    }

    #[test]
    fn customer_form_matches_clientes_jsx() {
        let spec = form_spec(ModalKind::NewCustomer, false, &BTreeMap::new());
        assert_eq!(spec.title.as_ref(), "Nuevo cliente");
        assert_eq!(spec.submit.as_ref(), "Crear cliente");
        let keys: Vec<_> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, ["name", "company", "email", "phone", "website", "tax_id", "address", "currency", "notes"]);
        assert!(spec.fields[0].required);
        assert_eq!(spec.fields[0].missing.as_ref(), "Escribe su nombre.");
        assert_eq!(
            slots(&spec),
            [
                Slot::Input(0),
                Slot::Input(1),
                Slot::Input(2),
                Slot::Input(3),
                Slot::Input(4),
                Slot::Input(5),
                Slot::Area(0),
                Slot::Value,
                Slot::Area(1),
            ]
        );
        let edit = form_spec(ModalKind::EditCustomer, true, &BTreeMap::new());
        assert_eq!((edit.title.as_ref(), edit.submit.as_ref()), ("Editar cliente", "Guardar"));
    }

    #[test]
    fn new_lead_is_one_column_without_close_trigger() {
        let spec = form_spec(ModalKind::NewLead, false, &BTreeMap::new());
        assert_eq!(spec.columns, 1);
        assert!(!spec.close_trigger);
        assert_eq!(spec.width, 440.0);
        assert_eq!(spec.fields[2].kind, FieldKind::Select(Options::Static(LEAD_SOURCES)));
    }

    #[test]
    fn project_form_follows_proyectos_jsx() {
        let mut v = BTreeMap::new();
        v.insert("currency", "VES".to_string());
        v.insert("code", "cafe1".to_string());
        let spec = form_spec(ModalKind::EditProject, true, &v);
        assert_eq!(spec.title.as_ref(), "Editar proyecto");
        assert_eq!(spec.submit.as_ref(), "Guardar");
        assert!(!spec.inline_errors);
        let keys: Vec<&str> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, ["name", "code", "customer", "currency", "budget", "rate", "start", "due", "description"]);
        assert!(spec.fields[1].mono);
        assert_eq!(spec.fields[1].description.as_ref(), "Las tareas se numeran con ella: CAFE1-12.");
        assert_eq!(spec.fields[4].label.as_ref(), "Presupuesto (VES)");
        assert_eq!(spec.fields[5].label.as_ref(), "Tarifa por hora (VES)");
        assert!(spec.fields[0].required && !spec.fields[2].required);
        assert!(spec.fields[3].full && spec.fields[8].full);
        // Sin clave escrita, la ayuda usa «WEB».
        let blank = form_spec(ModalKind::EditProject, true, &BTreeMap::new());
        assert_eq!(blank.fields[1].description.as_ref(), "Las tareas se numeran con ella: WEB-12.");
    }

    #[test]
    fn bill_hours_form_follows_bill_hours_jsx() {
        let mut v = BTreeMap::new();
        v.insert("__project", "Tienda".to_string());
        v.insert("__summary", "No hay nada pendiente de facturar en ese tramo.".to_string());
        v.insert("__nothing", "1".to_string());
        let spec = form_spec(ModalKind::BillHours, false, &v);
        assert_eq!(spec.title.as_ref(), "Facturar horas de Tienda");
        assert_eq!(spec.submit.as_ref(), "Crear la factura");
        assert_eq!(spec.width, 560.0);
        assert_eq!(spec.fields[0].kind, FieldKind::Select(Options::Static(&schwarck_core::work::BILL_PERIODS)));
        assert_eq!(spec.fields[1].kind, FieldKind::Radio(BILL_GROUPS));
        assert_eq!(spec.callout, Some(("No hay nada pendiente de facturar en ese tramo.".into(), true)));
        assert_eq!(BILL_GROUPS.iter().map(|g| g.0).collect::<Vec<_>>(), ["task", "day", "entry"]);
    }

    #[test]
    fn service_form_follows_catalogo_jsx() {
        let v = BTreeMap::new();
        let new = form_spec(ModalKind::NewCatalogItem, false, &v);
        assert_eq!(new.title.as_ref(), "Nuevo servicio");
        assert_eq!(new.submit.as_ref(), "Añadir al catálogo");
        let keys: Vec<&str> = new.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, ["image", "name", "description", "category", "unit", "price", "currency", "taxed"]);
        // La foto abre la ventana, ocupa las dos columnas y vive fuera de los `InputState` (no gasta
        // una ranura); lo mismo la unidad y el impuesto.
        let photo = &new.fields[0];
        assert_eq!(photo.kind, FieldKind::Photo);
        assert!(photo.full);
        assert_eq!(slots(&new)[0], Slot::Value);
        assert_eq!(slots(&new).last(), Some(&Slot::Value));
        assert_eq!(new.fields[3].kind, FieldKind::Combo(Options::CatalogCategories));
        let with_tax = form_spec(ModalKind::NewCatalogItem, false, &BTreeMap::from([("__tax", "IVA 16 %".to_string())]));
        assert_eq!(with_tax.fields.last().unwrap().label.as_ref(), "Lleva IVA 16 %");
        let edit = form_spec(ModalKind::EditCatalogItem, true, &v);
        assert_eq!(edit.title.as_ref(), "Editar servicio");
        assert_eq!(edit.submit.as_ref(), "Guardar");
    }

    #[test]
    fn expense_form_follows_gastos_jsx() {
        use schwarck_core::models::money;
        let mut v = BTreeMap::new();
        v.insert("currency", "USD".to_string());
        let spec = form_spec(ModalKind::NewExpense, false, &v);
        let keys: Vec<&str> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, vec!["title", "amount", "currency", "date", "category", "vendor", "domain", "method", "recurrence", "receipt", "notes"]);
        assert_eq!((spec.title.as_ref(), spec.submit.as_ref()), ("Nuevo gasto", "Guardar gasto"));
        assert!(!spec.inline_errors && spec.delete.is_none());
        assert_eq!(spec.fields[5].kind, FieldKind::Combo(Options::Vendors));
        assert_eq!(spec.fields[6].description.as_ref(), "Con ella se ve su logo.");
        // En otra moneda salen la tasa (nombrada desde la fuerte) y su fuente.
        v.insert("currency", "VES".to_string());
        v.insert("amount", "3650".to_string());
        let spec = form_spec(ModalKind::EditExpense, true, &v);
        let keys: Vec<&str> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(&keys[..5], &["title", "amount", "currency", "rate", "source"]);
        assert_eq!(spec.fields[3].label.as_ref(), "Tasa del día: 1 USD = … Bs");
        assert_eq!(spec.fields[3].description.as_ref(), "Con ella se pasa a tu moneda principal; no cambia aunque cambie la tasa.");
        v.insert("rate", "36,5".to_string());
        let spec = form_spec(ModalKind::EditExpense, true, &v);
        assert_eq!(spec.fields[3].description.to_string(), format!("Son {}.", money(100.0, "USD")));
        assert_eq!(spec.title.as_ref(), "Editar gasto");
        assert!(spec.delete.is_some());
        // Los campos de texto se reparten por orden: con la tasa, el proveedor cambia de casilla.
        let vendor_slot = |spec: &FormSpec| slots(spec)[spec.fields.iter().position(|f| f.key == "vendor").unwrap_or(0)];
        assert_eq!(vendor_slot(&spec), Slot::Input(3));
        assert_eq!(vendor_slot(&form_spec(ModalKind::NewExpense, false, &BTreeMap::new())), Slot::Input(2));

        let recat = form_spec(ModalKind::RecatExpenses, false, &BTreeMap::from([("__n", "3".to_string())]));
        assert_eq!((recat.title.as_ref(), recat.submit.as_ref()), ("Categoría de 3 gastos", "Cambiar"));
        let one = form_spec(ModalKind::RecatExpenses, false, &BTreeMap::from([("__n", "1".to_string())]));
        assert_eq!(one.title.as_ref(), "Categoría de 1 gasto");
    }

    #[test]
    fn campaign_and_brand_forms_follow_marketing_mas() {
        let spec = form_spec(ModalKind::NewCampaign, false, &BTreeMap::new());
        let keys: Vec<&str> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(
            keys,
            vec![
                "name", "brand", "status", "platform", "campaign_type", "goal", "objective", "url",
                "color", "icon", "start", "end", "budget", "budget_type", "spent", "currency",
                "target", "per_week", "message", "notes",
            ]
        );
        assert_eq!((spec.title.as_ref(), spec.submit.as_ref(), spec.width), ("Nueva campaña", "Crear campaña", 640.0));
        assert!(spec.delete.is_none());
        assert_eq!(spec.fields.iter().find(|f| f.key == "spent").unwrap().description.as_ref(), "Todo: anuncios, diseño…");
        let ad = form_spec(ModalKind::NewAd, false, &BTreeMap::new());
        assert_eq!(
            ad.fields.iter().map(|f| f.key).collect::<Vec<_>>(),
            vec!["name", "post", "channel", "status", "url", "budget", "spent", "impressions", "reach", "results", "cost_per_result", "link_clicks", "clicks", "cpc", "cost_per_lpv", "purchases", "notes"]
        );
        assert_eq!(form_spec(ModalKind::EditAd, false, &BTreeMap::new()).submit.as_ref(), "Guardar");
        let edit = form_spec(ModalKind::EditCampaign, true, &BTreeMap::new());
        assert_eq!((edit.title.as_ref(), edit.submit.as_ref()), ("Editar campaña", "Guardar"));
        assert!(edit.delete.is_some());
        let asset = form_spec(ModalKind::AddBrandAsset, false, &BTreeMap::new());
        assert_eq!(asset.fields.iter().map(|f| f.key).collect::<Vec<_>>(), vec!["title", "url", "darkUrl"]);
        assert_eq!(asset.title.as_ref(), "Añadir imagen por dirección");
        let svg = form_spec(ModalKind::AddBrandSvg, false, &BTreeMap::new());
        assert_eq!((svg.title.as_ref(), svg.width, svg.fields[1].kind), ("Añadir SVG", 640.0, FieldKind::Area(8)));
    }

    #[test]
    fn payment_form_follows_payments_jsx() {
        use schwarck_core::models::money;
        let mut v = BTreeMap::new();
        v.insert("__number", "F-0005".to_string());
        v.insert("__cur", "VES".to_string());
        v.insert("__due", "26500".to_string());
        v.insert("amount", "36500".to_string());
        v.insert("rate", "36,5".to_string());
        let spec = form_spec(ModalKind::RecordPayment, false, &v);
        let keys: Vec<&str> = spec.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, vec!["amount", "date", "rate", "source", "method", "note", "receipt"]);
        assert_eq!(spec.title.as_ref(), "Registrar pago · F-0005");
        assert_eq!(spec.fields[0].label.as_ref(), "Importe (VES)");
        assert_eq!(spec.fields[0].description.to_string(), format!("Saldo: {}", money(26500.0, "VES")));
        // La tasa se nombra desde la moneda fuerte: «1 USD = … Bs».
        assert_eq!(spec.fields[2].label.as_ref(), "Tasa del día: 1 USD = … Bs");
        assert_eq!(spec.fields[2].description.to_string(), format!("Son {} en tu moneda principal.", money(1000.0, "USD")));
        assert_eq!(spec.fields[6].description.as_ref(), "Queda en Facturas, enlazado a este pago.");
        // Sobra: primero «Registrar igual»; ya avisado, el importe.
        assert_eq!(spec.submit.as_ref(), "Registrar igual");
        v.insert("__confirm", "1".to_string());
        assert_eq!(form_spec(ModalKind::RecordPayment, false, &v).submit.to_string(), format!("Registrar {}", money(36500.0, "VES")));

        // En la moneda principal no hay tasa; sin tasa válida, la descripción lo dice.
        let mut usd = BTreeMap::new();
        usd.insert("__cur", "USD".to_string());
        usd.insert("__due", "600".to_string());
        usd.insert("amount", "600".to_string());
        usd.insert("__draft", "1".to_string());
        let spec = form_spec(ModalKind::RecordPayment, false, &usd);
        assert_eq!(spec.fields.iter().map(|f| f.key).collect::<Vec<_>>(), vec!["amount", "date", "method", "note", "receipt"]);
        assert_eq!(spec.title.as_ref(), "Registrar pago · Factura");
        assert_eq!(spec.fields[4].description.as_ref(), "Al registrar un pago, la factura deja de ser borrador.");
        let mut eur = usd.clone();
        eur.insert("__cur", "EUR".to_string());
        let spec = form_spec(ModalKind::RecordPayment, false, &eur);
        assert_eq!(spec.fields[2].label.as_ref(), "Tasa del día: 1 EUR = … USD");
        assert_eq!(spec.fields[2].description.as_ref(), "Con ella el pago pasa a USD en los informes.");
    }

    #[test]
    fn amounts_parse_like_es_ve_number_field() {
        assert_eq!(parse_amount_es("1.234,56"), Some(1234.56));
        assert_eq!(parse_amount_es("1234,5"), Some(1234.5));
        assert_eq!(parse_amount_es("52.40"), Some(52.4));
        assert_eq!(parse_amount_es("1,234.56"), Some(1234.56));
        assert_eq!(parse_amount_es(""), None);
        assert_eq!(parse_amount_es("abc"), None);
        assert_eq!(amount_text_es(1234.5), "1.234,5");
        assert_eq!(iso_year_month("2026-12-06"), Some((2026, 12)));
        assert_eq!(iso_year_month(""), None);
        assert_eq!(amount_text_es(52.4), "52,4");
        assert_eq!(amount_text_es(1_000_000.0), "1.000.000");
        assert_eq!(parse_amount_es(&amount_text_es(98765.4321)), Some(98765.4321));
        // Lo que escribe `amount_text_es` vuelve igual: «26.500» son veintiséis mil quinientos.
        assert_eq!(parse_amount_es("26.500"), Some(26500.0));
        assert_eq!(parse_amount_es("1.000.000"), Some(1_000_000.0));
        assert_eq!(parse_amount_es("-1.250"), Some(-1250.0));
        assert_eq!(parse_amount_es(&amount_text_es(26500.0)), Some(26500.0));
        assert_eq!(parse_amount_es("1.5"), Some(1.5));
        assert_eq!(parse_amount_es("0.1234"), Some(0.1234));
    }

    #[test]
    fn labels_for_web_keys_and_legacy_texts() {
        assert_eq!(lead_source_label("referral"), "Recomendación");
        assert_eq!(lead_source_label("Instagram"), "Instagram");
        assert_eq!(lead_source_label(""), "Otro");
        assert_eq!(lead_source_label("Referido"), "Recomendación");
        assert_eq!(lead_source_label("Feria local"), "Feria local");
        assert_eq!(lead_source_key("Directo"), Some("other"));
        assert_eq!(lead_source_key("WhatsApp"), Some("whatsapp"));
        assert_eq!(task_priority_label("normal"), Some("Media"));
        assert_eq!(task_priority_label("high"), Some("Alta"));
        assert_eq!(task_priority_label(""), None);
        assert_eq!(pay_method_label("pagomovil"), "Pago Móvil");
        assert_eq!(pay_method_label("Transferencia"), "Transferencia");
    }

    #[test]
    fn space_form_fits_and_offers_delete_when_editing() {
        let spec = form_spec(ModalKind::EditSpace, true, &BTreeMap::new());
        assert!(spec.delete.is_some());
        let inputs = slots(&spec).iter().filter(|s| matches!(s, Slot::Input(_))).count();
        let texts = spec.fields.iter().filter(|f| matches!(f.kind, FieldKind::Text | FieldKind::Amount)).count();
        assert_eq!(inputs, texts, "cada campo de texto tiene su casilla");
        let new_sub = form_spec(ModalKind::NewSpace, false, &BTreeMap::from([("parent", "space_pbr".to_string())]));
        assert_eq!(new_sub.title.as_ref(), "Nueva subdivisión");
        assert!(new_sub.delete.is_none());
        let mv = form_spec(ModalKind::MoveSpace, false, &BTreeMap::from([("__name", "LAN".to_string()), ("__summary", "2 proyectos".to_string())]));
        assert_eq!(mv.title.as_ref(), "Quitar LAN");
        assert!(mv.fields[0].required);
    }
}
