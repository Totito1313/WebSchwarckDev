// Datos de ejemplo de Negocio para el modo demostración del estudio. Las fechas
// se calculan desde hoy, así el resumen, los vencimientos y la actividad siempre
// tienen algo que mostrar.

import { addDaysIso, todayIso } from "./format";
import { DEFAULT_CATEGORIES, DEFAULT_STAGES } from "./negocio-calc";
import { PROPOSAL_TEMPLATES } from "./negocio-proposals";
import type {
  NgBrand,
  NgCampaign,
  NgCategory,
  NgCustomer,
  NgData,
  NgDoc,
  NgExpense,
  NgLead,
  NgLeadActivity,
  NgPost,
  NgProject,
  NgTask,
  NgTimeEntry,
  NgVendor,
} from "./negocio-types";

const at = (day: string, hh = 10, mm = 0): string => {
  const d = new Date(`${day}T${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}:00`);
  return d.toISOString();
};

export function buildNegocioDemo(): NgData {
  const today = todayIso();
  const day = (n: number) => addDaysIso(today, n);

  const customers: NgCustomer[] = [
    {
      id: "dcus-aroma",
      name: "María Fernández",
      company: "Café Aroma",
      email: "hola@cafearoma.example",
      phone: "+58 412 555 0101",
      website: "cafearoma.example",
      taxId: "J-40123456-7",
      address: "Av. Principal de Las Mercedes, local 4, Caracas",
      currency: "USD",
      notes: "Prefiere WhatsApp por la mañana. Paga por Zelle o transferencia.",
    },
    { id: "dcus-lumen", name: "Andrés Rivas", company: "Estudio Lumen", email: "andres@lumen.studio", currency: "USD" },
    { id: "dcus-vida", name: "Dra. Paola Méndez", company: "Clínica Vida", email: "admin@clinicavida.example", phone: "+58 414 555 0202", currency: "USD" },
    { id: "dcus-rosa", name: "Rosa Hernández", company: "Panadería Doña Rosa", email: "ventas@donarosa.example", currency: "VES" },
  ];

  const categories: NgCategory[] = DEFAULT_CATEGORIES.map(([name, color], order) => ({
    id: `dcat-${order}`,
    name,
    color,
    order,
    archived: false,
  }));
  const cat = (name: string) => categories.find((c) => c.name === name)?.id || categories[7].id;

  const vendors: NgVendor[] = [
    { id: "dven-figma", name: "Figma", domain: "figma.com", categoryId: cat("Software y suscripciones") },
    { id: "dven-cf", name: "Cloudflare", domain: "cloudflare.com", categoryId: cat("Nube y servidores") },
    { id: "dven-meta", name: "Meta Ads", domain: "meta.com", categoryId: cat("Publicidad") },
    { id: "dven-adobe", name: "Adobe", domain: "adobe.com", categoryId: cat("Software y suscripciones") },
    { id: "dven-cantv", name: "Inter", domain: "inter.com.ve", categoryId: cat("Oficina e internet") },
    { id: "dven-supa", name: "Supabase", domain: "supabase.com", categoryId: cat("Nube y servidores") },
  ];

  const stagesFrom = (doneCount: number, startOffset: number) =>
    DEFAULT_STAGES.map((name, i) => ({
      id: `dstg-${startOffset}-${i}`,
      name,
      done: i < doneCount,
      doneAt: i < doneCount ? at(day(startOffset + i * 9), 17, 30) : "",
    }));

  const projects: NgProject[] = [
    {
      id: "dprj-web",
      name: "Sitio web Café Aroma",
      code: "WEB",
      customerId: "dcus-aroma",
      status: "active",
      currency: "USD",
      budget: 1800,
      rate: 25,
      startDate: day(-42),
      dueDate: day(12),
      description: "Rediseño completo, tienda de pedidos y menú digital.",
      stages: stagesFrom(2, -42),
      log: [{ at: at(day(-33), 11), kind: "status", text: "Pasó a «En curso»" }],
      createdAt: at(day(-42), 9),
    },
    {
      id: "dprj-app",
      name: "App de citas Clínica Vida",
      code: "CV",
      customerId: "dcus-vida",
      status: "active",
      currency: "USD",
      budget: 4200,
      rate: 30,
      startDate: day(-25),
      dueDate: day(40),
      description: "Agenda de pacientes, recordatorios por WhatsApp y panel para recepción.",
      stages: stagesFrom(1, -25),
      createdAt: at(day(-25), 10),
    },
    {
      id: "dprj-brand",
      name: "Identidad Estudio Lumen",
      code: "LUM",
      customerId: "dcus-lumen",
      status: "completed",
      currency: "USD",
      budget: 950,
      rate: 25,
      startDate: day(-80),
      dueDate: day(-30),
      description: "Logo, paleta, tipografías y manual de marca.",
      stages: stagesFrom(4, -80),
      log: [{ at: at(day(-35), 16), kind: "status", text: "Pasó a «Completado»" }],
      createdAt: at(day(-80), 9),
    },
    {
      id: "dprj-ads",
      name: "Campañas Doña Rosa",
      code: "DR",
      customerId: "dcus-rosa",
      status: "pending",
      currency: "VES",
      budget: 0,
      rate: 0,
      startDate: day(5),
      dueDate: day(35),
      description: "Pauta de temporada navideña en Instagram y Facebook.",
      stages: stagesFrom(0, 5),
      createdAt: at(day(-4), 15),
    },
  ];

  const task = (t: Partial<NgTask> & { id: string; title: string; status: string }): NgTask => ({
    priority: "",
    checklist: [],
    comments: [],
    links: [],
    refs: [],
    description: "",
    value: 0,
    rate: null,
    invoiceId: "",
    parentId: "",
    ...t,
  });

  const tasks: NgTask[] = [
    task({ id: "dtsk-1", num: 1, projectId: "dprj-web", title: "Maqueta de la portada", status: "done", priority: "high", order: 1, doneAt: at(day(-20), 18), createdAt: at(day(-40), 10) }),
    task({ id: "dtsk-2", num: 2, projectId: "dprj-web", title: "Catálogo de productos con filtros", status: "doing", priority: "high", order: 1, dueDate: day(3), createdAt: at(day(-18), 9),
      checklist: [
        { id: "dck-1", text: "Fichas de producto", done: true },
        { id: "dck-2", text: "Filtros por categoría", done: true },
        { id: "dck-3", text: "Búsqueda", done: false },
      ],
      description: "Listado con fotos, precio y botón de pedir por WhatsApp." }),
    task({ id: "dtsk-3", num: 3, projectId: "dprj-web", title: "Formulario de pedidos", status: "todo", priority: "medium", order: 1, dueDate: day(7), createdAt: at(day(-10), 11) }),
    task({ id: "dtsk-4", num: 4, projectId: "dprj-web", title: "Revisión de textos con el cliente", status: "review", priority: "medium", order: 1, dueDate: day(1), createdAt: at(day(-6), 16) }),
    task({ id: "dtsk-5", num: 1, projectId: "dprj-app", title: "Modelo de datos de citas", status: "done", priority: "high", order: 2, doneAt: at(day(-9), 13), createdAt: at(day(-24), 10) }),
    task({ id: "dtsk-6", num: 2, projectId: "dprj-app", title: "Pantalla de agenda semanal", status: "doing", priority: "high", order: 2, dueDate: day(5), createdAt: at(day(-12), 10) }),
    task({ id: "dtsk-7", num: 3, projectId: "dprj-app", title: "Recordatorios por WhatsApp", status: "todo", priority: "medium", order: 2, dueDate: day(14), createdAt: at(day(-8), 12) }),
    task({ id: "dtsk-8", num: 4, projectId: "dprj-app", title: "Integrar pasarela de pago", status: "request", priority: "low", order: 1, createdAt: at(day(-2), 17), description: "La clínica pidió cobrar la reserva por adelantado." }),
    task({ id: "dtsk-9", num: 1, projectId: "dprj-ads", title: "Calendario de piezas de diciembre", status: "todo", priority: "medium", order: 3, dueDate: day(6), createdAt: at(day(-3), 10) }),
    task({ id: "dtsk-10", num: 1, projectId: "", title: "Renovar dominio schwarckdev.com", status: "todo", priority: "low", order: 4, dueDate: day(-1), createdAt: at(day(-15), 9) }),
    task({ id: "dtsk-11", num: 2, projectId: "", title: "Preparar propuesta de mantenimiento anual", status: "doing", priority: "medium", order: 3, dueDate: day(2), createdAt: at(day(-5), 9) }),
  ];

  const entry = (e: Partial<NgTimeEntry> & { id: string; date: string; minutes: number }): NgTimeEntry => ({
    projectId: "",
    taskId: "",
    note: "",
    start: at(e.date, 9),
    end: at(e.date, 9 + Math.ceil(e.minutes / 60)),
    running: false,
    accMs: 0,
    resumedAt: "",
    rate: null,
    billable: true,
    invoiceId: "",
    ...e,
  });

  const time: NgTimeEntry[] = [
    entry({ id: "dtim-1", date: day(0), minutes: 95, projectId: "dprj-web", taskId: "dtsk-2", note: "Filtros por categoría" }),
    entry({ id: "dtim-2", date: day(-1), minutes: 150, projectId: "dprj-app", taskId: "dtsk-6", note: "Vista semanal y arrastre" }),
    entry({ id: "dtim-3", date: day(-1), minutes: 45, projectId: "dprj-web", taskId: "dtsk-4", note: "Llamada de revisión" }),
    entry({ id: "dtim-4", date: day(-2), minutes: 210, projectId: "dprj-app", taskId: "dtsk-5", note: "Tablas y permisos" }),
    entry({ id: "dtim-5", date: day(-3), minutes: 120, projectId: "dprj-web", taskId: "dtsk-2", note: "Fichas de producto" }),
    entry({ id: "dtim-6", date: day(-4), minutes: 60, projectId: "", taskId: "dtsk-11", note: "Borrador de propuesta", billable: false }),
    entry({ id: "dtim-7", date: day(-6), minutes: 180, projectId: "dprj-web", taskId: "dtsk-1", note: "Ajustes de portada", invoiceId: "ddoc-inv2" }),
    entry({ id: "dtim-8", date: day(-8), minutes: 135, projectId: "dprj-app", note: "Reunión de arranque y requisitos" }),
    entry({ id: "dtim-9", date: day(-11), minutes: 240, projectId: "dprj-web", taskId: "dtsk-1", note: "Maqueta inicial", invoiceId: "ddoc-inv2" }),
    entry({ id: "dtim-10", date: day(-15), minutes: 90, projectId: "dprj-brand", note: "Manual de marca final", invoiceId: "ddoc-inv1" }),
  ];

  const item = (id: string, name: string, qty: number, price: number) => ({ id, name, qty, price, description: "" });

  const docs: NgDoc[] = [
    {
      id: "ddoc-inv1",
      type: "invoice",
      status: "sent",
      number: `FAC-${today.slice(0, 4)}-0012`,
      issueDate: day(-48),
      dueDate: day(-33),
      currency: "USD",
      customerId: "dcus-lumen",
      customer: { name: "Andrés Rivas", company: "Estudio Lumen" },
      projectId: "dprj-brand",
      items: [item("dit-1", "Identidad visual completa", 1, 850), item("dit-2", "Manual de marca (PDF)", 1, 100)],
      payments: [
        { id: "dpay-1", date: day(-45), amount: 475, method: "Zelle" },
        { id: "dpay-2", date: day(-31), amount: 475, method: "Zelle" },
      ],
      createdAt: at(day(-48), 10),
    },
    {
      id: "ddoc-inv2",
      type: "invoice",
      status: "sent",
      number: `FAC-${today.slice(0, 4)}-0013`,
      issueDate: day(-21),
      dueDate: day(-6),
      currency: "USD",
      customerId: "dcus-aroma",
      customer: { name: "María Fernández", company: "Café Aroma" },
      projectId: "dprj-web",
      items: [item("dit-3", "Anticipo 50 % sitio web", 1, 900)],
      payments: [{ id: "dpay-3", date: day(-12), amount: 500, method: "Transferencia" }],
      createdAt: at(day(-21), 9),
    },
    {
      id: "ddoc-inv3",
      type: "invoice",
      status: "sent",
      number: `FAC-${today.slice(0, 4)}-0014`,
      issueDate: day(-9),
      dueDate: day(6),
      currency: "USD",
      customerId: "dcus-vida",
      customer: { name: "Dra. Paola Méndez", company: "Clínica Vida" },
      projectId: "dprj-app",
      items: [item("dit-4", "Anticipo 30 % app de citas", 1, 1260)],
      payments: [{ id: "dpay-4", date: day(-4), amount: 1260, method: "Zelle" }],
      createdAt: at(day(-9), 11),
    },
    {
      id: "ddoc-inv4",
      type: "invoice",
      status: "sent",
      number: `FAC-${today.slice(0, 4)}-0015`,
      issueDate: day(-2),
      dueDate: day(13),
      currency: "USD",
      customerId: "dcus-aroma",
      customer: { name: "María Fernández", company: "Café Aroma" },
      items: [item("dit-5", "Mantenimiento mensual", 1, 120), item("dit-6", "Horas extra de soporte", 3, 25)],
      payments: [],
      createdAt: at(day(-2), 15),
    },
    {
      id: "ddoc-inv5",
      type: "invoice",
      status: "draft",
      number: "",
      issueDate: day(0),
      dueDate: day(15),
      currency: "USD",
      customerId: "dcus-vida",
      customer: { name: "Dra. Paola Méndez", company: "Clínica Vida" },
      items: [item("dit-7", "Segunda cuota app de citas", 1, 1470)],
      payments: [],
      createdAt: at(day(0), 8, 40),
    },
    {
      id: "ddoc-quo1",
      type: "quote",
      status: "sent",
      number: `COT-${today.slice(0, 4)}-0021`,
      issueDate: day(-5),
      validUntil: day(10),
      currency: "VES",
      customerId: "dcus-rosa",
      customer: { name: "Rosa Hernández", company: "Panadería Doña Rosa" },
      items: [item("dit-8", "Gestión de pauta (1 mes)", 1, 9500), item("dit-9", "Diseño de 12 piezas", 12, 850)],
      payments: [],
      createdAt: at(day(-5), 12),
    },
    {
      id: "ddoc-pro1",
      type: "proposal",
      status: "viewed",
      number: `PRO-${today.slice(0, 4)}-0007`,
      title: "Mantenimiento anual del sitio",
      blocks: PROPOSAL_TEMPLATES.web.blocks().map((b) =>
        b.kind === "intro"
          ? { ...b, title: "Hola, María", body: "Esta propuesta cubre el cuidado del sitio de Café Aroma durante un año: actualizaciones, copias de seguridad, soporte y un informe cada trimestre." }
          : b,
      ),
      issueDate: day(-3),
      validUntil: day(12),
      currency: "USD",
      customerId: "dcus-aroma",
      customer: { name: "María Fernández", company: "Café Aroma" },
      items: [item("dit-10", "Plan anual de mantenimiento", 12, 110), item("dit-11", "Informe trimestral", 4, 60)],
      payments: [],
      createdAt: at(day(-3), 10),
    },
    {
      id: "ddoc-pro2",
      type: "proposal",
      status: "accepted",
      number: `PRO-${today.slice(0, 4)}-0006`,
      title: "App de citas",
      blocks: PROPOSAL_TEMPLATES.app.blocks(),
      issueDate: day(-30),
      validUntil: day(-15),
      currency: "USD",
      customerId: "dcus-vida",
      customer: { name: "Dra. Paola Méndez", company: "Clínica Vida" },
      projectId: "dprj-app",
      items: [item("dit-12", "Desarrollo app de citas", 1, 4200)],
      payments: [],
      createdAt: at(day(-30), 9),
    },
  ];

  const exp = (e: Partial<NgExpense> & { id: string; title: string; amount: number; date: string }): NgExpense => ({
    currency: "USD",
    rate: 0,
    rateSource: "BCV",
    vendorId: "",
    vendor: "",
    categoryId: cat("Otros"),
    method: "Tarjeta",
    notes: "",
    receipt: null,
    createdAt: at(e.date, 13),
    ...e,
  });

  const expenses: NgExpense[] = [
    exp({ id: "dexp-1", title: "Suscripción Figma", amount: 15, date: day(-1), vendorId: "dven-figma", vendor: "Figma", categoryId: cat("Software y suscripciones") }),
    exp({ id: "dexp-2", title: "Workers y dominios", amount: 25, date: day(-3), vendorId: "dven-cf", vendor: "Cloudflare", categoryId: cat("Nube y servidores") }),
    exp({ id: "dexp-3", title: "Pauta de prueba Lumen", amount: 60, date: day(-7), vendorId: "dven-meta", vendor: "Meta Ads", categoryId: cat("Publicidad") }),
    exp({ id: "dexp-4", title: "Creative Cloud", amount: 59.99, date: day(-12), vendorId: "dven-adobe", vendor: "Adobe", categoryId: cat("Software y suscripciones") }),
    exp({ id: "dexp-5", title: "Internet de la oficina", amount: 1460, currency: "VES", rate: 48.5, rateBase: "USD", date: day(-14), vendorId: "dven-cantv", vendor: "Inter", categoryId: cat("Oficina e internet"), method: "Pago Móvil" }),
    exp({ id: "dexp-6", title: "Base de datos Pro", amount: 25, date: day(-18), vendorId: "dven-supa", vendor: "Supabase", categoryId: cat("Nube y servidores") }),
    exp({ id: "dexp-7", title: "Comisión Zelle y banco", amount: 8.5, date: day(-31), categoryId: cat("Impuestos y comisiones"), method: "Transferencia" }),
    exp({ id: "dexp-8", title: "Suscripción Figma", amount: 15, date: day(-31), vendorId: "dven-figma", vendor: "Figma", categoryId: cat("Software y suscripciones") }),
    exp({ id: "dexp-9", title: "Teclado mecánico", amount: 89, date: day(-46), categoryId: cat("Equipos") }),
    exp({ id: "dexp-10", title: "Workers y dominios", amount: 25, date: day(-34), vendorId: "dven-cf", vendor: "Cloudflare", categoryId: cat("Nube y servidores") }),
    exp({ id: "dexp-11", title: "Asesoría contable", amount: 40, date: day(-62), categoryId: cat("Servicios profesionales"), method: "Zelle" }),
    exp({ id: "dexp-12", title: "Suscripción Figma", amount: 15, date: day(-62), vendorId: "dven-figma", vendor: "Figma", categoryId: cat("Software y suscripciones") }),
    exp({ id: "dexp-13", title: "Pauta Doña Rosa (adelanto)", amount: 45, date: day(-95), vendorId: "dven-meta", vendor: "Meta Ads", categoryId: cat("Publicidad") }),
    exp({ id: "dexp-14", title: "Creative Cloud", amount: 59.99, date: day(-120), vendorId: "dven-adobe", vendor: "Adobe", categoryId: cat("Software y suscripciones") }),
  ];

  // Cobros de meses anteriores para que el gráfico de 6 meses tenga historia.
  const history: NgDoc[] = [
    { m: -150, a: 1100 },
    { m: -122, a: 1650 },
    { m: -90, a: 980 },
    { m: -66, a: 1320 },
  ].map(({ m, a }, i) => ({
    id: `ddoc-old${i}`,
    type: "invoice",
    status: "sent",
    number: `FAC-${addDaysIso(today, m).slice(0, 4)}-00${String(i + 6).padStart(2, "0")}`,
    issueDate: day(m - 4),
    dueDate: day(m + 11),
    currency: "USD",
    customerId: i % 2 ? "dcus-lumen" : "dcus-aroma",
    customer: i % 2 ? { name: "Andrés Rivas", company: "Estudio Lumen" } : { name: "María Fernández", company: "Café Aroma" },
    items: [item(`dit-old${i}`, "Servicios del mes", 1, a)],
    payments: [{ id: `dpay-old${i}`, date: day(m), amount: a, method: "Zelle" }],
    createdAt: at(day(m - 4), 10),
  }));

  // ── Leads, con sus marcas, campañas y publicaciones de origen ──
  const brands: NgBrand[] = [
    {
      id: "dbr-sch", name: "Schwarck Developer", order: 0, handle: "@schwarckdev",
      industry: "Estudio de webs y apps para negocios",
      colors: { primary: "#0b0b0f", secondary: "#387aff", accent: "#5eead4" },
      tone: "Directo y artesanal: cuenta cómo se hacen las cosas, sin humo ni jerga.",
      audience: "Dueños de negocios locales que venden por Instagram y WhatsApp y quieren su propia web o app.",
      pillars: "Antes y después de proyectos\nConsejos para vender por internet\nDetrás de cámaras del estudio\nTestimonios de clientes",
      hashtags: "#SchwarckDev #DiseñoWeb #NegociosLocales #Emprendedores",
      hashtagSets: "Web: #PaginaWeb #TiendaEnLinea #DiseñoWeb\nVenezuela: #Caracas #Venezuela #HechoEnVenezuela",
      cadence: 3, followers: 2480, cta: "Escríbenos por WhatsApp desde el enlace del perfil", link: "https://schwarckdev.com/",
      guidelines: "Negro y blanco con el azul del logo como único color. Capturas reales de los proyectos y mucho aire.",
      assets: [],
    },
    {
      id: "dbr-cf", name: "Cero Fiao", order: 1, handle: "@cerofiao",
      industry: "App de finanzas personales para Venezuela",
      colors: { primary: "#0e3b2e", secondary: "#26a17b", accent: "#f5c542" },
      tone: "Claro, práctico y cercano. Habla de tú y sin tecnicismos.",
      audience: "Venezolanos de 22 a 45 años que cobran o gastan en varias monedas y quieren saber cuánto tienen de verdad.",
      pillars: "Tasas del día y conversión\nCuentas en varias monedas\nDeudas y metas de ahorro\nPrivacidad: tus datos se quedan en tu teléfono",
      hashtags: "#CeroFiao #FinanzasPersonales #Venezuela #DólarBCV",
      hashtagSets: "Ahorro: #Ahorro #MetasDeAhorro #Presupuesto",
      cadence: 4, followers: 960, cta: "Descárgala gratis desde el enlace del perfil", link: "https://schwarckdev.com/cerofiao/",
      guidelines: "Capturas reales de la app, en claro y en oscuro. Cifras grandes y pocas palabras.",
      assets: [],
    },
  ];
  const campaigns: NgCampaign[] = [
    {
      id: "dcmp-web", name: "Webs para negocios locales", brandId: "dbr-sch", status: "active", start: day(-35), end: day(10),
      goal: "Diez negocios con web nueva antes de fin de año.", budget: 120, spent: 96, currency: "USD", leadsTarget: 8, color: "#0071bc",
      notes: "Anuncios en Instagram y Facebook dirigidos a Caracas y Valencia.",
    },
    {
      id: "dcmp-cf", name: "Lanzamiento Cero Fiao", brandId: "dbr-cf", status: "active", start: day(-14), end: day(16),
      goal: "500 descargas en el primer mes.", budget: 80, spent: 42, currency: "USD", leadsTarget: 5, color: "#1f9d46",
    },
    {
      id: "dcmp-fin", name: "Fin de año: web y dominio", brandId: "dbr-sch", status: "planned", start: day(10), end: day(40),
      goal: "Cerrar seis webs con dominio incluido.", budget: 150, spent: 0, currency: "USD", leadsTarget: 6, color: "#f97316",
    },
    {
      id: "dcmp-port", name: "Portafolio de apps", brandId: "dbr-sch", status: "done", start: day(-100), end: day(-70),
      goal: "Mostrar las apps del estudio.", budget: 60, spent: 60, currency: "USD", leadsTarget: 3, color: "#8e5bd6",
    },
  ];
  const mt = (reach: number, likes: number, comments: number, saves: number, shares: number, clicks = 0, follows = 0) => ({
    reach, likes, comments, saves, shares, ...(clicks ? { clicks } : null), ...(follows ? { follows } : null),
  });
  const SCH_TAGS = "#SchwarckDev #DiseñoWeb #NegociosLocales #Emprendedores";
  const CF_TAGS = "#CeroFiao #FinanzasPersonales #Venezuela #DólarBCV";
  const posts: NgPost[] = [
    {
      id: "dpst-1", title: "Antes y después de una web", brandId: "dbr-sch", campaignId: "dcmp-web", date: day(-9), time: "18:30",
      format: "reel", category: "Producto", role: "tof", status: "publicado", color: "#0071bc", pillar: "Antes y después de proyectos",
      copyIg: "Así estaba la web de El Tornillo… y así quedó. 🔧\n\nCatálogo, botón de WhatsApp y carga en un segundo.\n\n👉 Escríbenos por WhatsApp desde el enlace del perfil",
      hashtags: SCH_TAGS, metrics: mt(4200, 310, 42, 96, 38, 61, 54),
    },
    {
      id: "dpst-2", title: "5 errores de tu Instagram que espantan clientes", brandId: "dbr-sch", date: day(-16), time: "12:00",
      format: "carrusel", category: "Educativo", role: "mof", status: "publicado", color: "#1d2126", pillar: "Consejos para vender por internet",
      copyIg: "¿Tu Instagram vende o solo decora? Estos 5 errores te cuestan clientes cada día.\n\nGuárdalo para revisarlo con calma. 📌",
      hashtags: SCH_TAGS, metrics: mt(2600, 140, 18, 210, 44, 0, 21),
    },
    {
      id: "dpst-3", title: "Tus ventas del día en 10 segundos", brandId: "dbr-cf", campaignId: "dcmp-cf", date: day(-4), time: "19:00",
      format: "reel", category: "Lanzamiento", role: "bof", status: "publicado", color: "#1f9d46", pillar: "Cuentas en varias monedas",
      copyIg: "Cuánto vendiste hoy, en bolívares y en dólares, sin calculadora. 💸\n\n👉 Descárgala gratis desde el enlace del perfil",
      hashtags: CF_TAGS, metrics: mt(6800, 520, 64, 180, 95, 140, 120),
    },
    {
      id: "dpst-4", title: "Detrás de cámaras: así diseñamos una app", brandId: "dbr-sch", date: day(-3), time: "17:00",
      format: "imagen", category: "Detrás de cámaras", role: "com", status: "publicado", color: "#8e5bd6", pillar: "Detrás de cámaras del estudio",
      copyIg: "Antes de escribir una línea de código, papel y lápiz. ✏️ Así empieza cada app del estudio.",
      hashtags: SCH_TAGS,
    },
    {
      id: "dpst-11", title: "La tasa del día sin abrir tres apps", brandId: "dbr-cf", date: day(-11), time: "08:00",
      format: "carrusel", category: "Educativo", role: "tof", status: "publicado", color: "#00b8d4", pillar: "Tasas del día y conversión",
      copyIg: "BCV, paralelo y USDT en una sola pantalla. Desliza para ver cómo. 👉",
      hashtags: CF_TAGS, metrics: mt(3100, 190, 25, 75, 30, 22, 35),
    },
    {
      id: "dpst-15", title: "Una app de citas para una clínica", brandId: "dbr-sch", campaignId: "dcmp-port", date: day(-80), time: "18:00",
      format: "reel", category: "Producto", role: "bof", status: "publicado", color: "#0071bc",
      copyIg: "Clínica Vida ya no pierde citas: sus pacientes reservan solos desde el teléfono.", hashtags: SCH_TAGS,
      metrics: mt(1900, 120, 14, 40, 12, 18, 9),
    },
    {
      id: "dpst-5", title: "Testimonio: Café Aroma vende por su web", brandId: "dbr-sch", campaignId: "dcmp-web", date: day(1), time: "18:30",
      format: "reel", category: "Testimonio", role: "bof", status: "programado", color: "#f97316", pillar: "Testimonios de clientes",
      visualScript: "Plano 1: María en el café · Plano 2: pedido entrando en el teléfono · Texto: «Ahora vendo mientras duermo».",
      copyIg: "«Ahora vendo mientras duermo». María, de Café Aroma, nos cuenta cómo le cambió su web. ☕\n\n👉 Escríbenos por WhatsApp desde el enlace del perfil",
      copyFb: "«Ahora vendo mientras duermo». María, de Café Aroma, nos cuenta cómo le cambió su web. ☕\n\n👉 Escríbenos por WhatsApp: https://schwarckdev.com/",
      hashtags: SCH_TAGS,
    },
    {
      id: "dpst-6", title: "Cuánto cuesta una web en 2027", brandId: "dbr-sch", date: day(3), time: "12:00",
      format: "carrusel", category: "Educativo", role: "mof", status: "aprobado", color: "#1d2126", pillar: "Consejos para vender por internet",
      copyIg: "La pregunta que más nos hacen: ¿cuánto cuesta una web? Te lo explicamos sin letra pequeña. 👇",
      hashtags: SCH_TAGS,
    },
    {
      id: "dpst-7", title: "Webs que cargan en un segundo", brandId: "dbr-sch", date: day(6), time: "18:00",
      format: "reel", category: "Tendencia", role: "tof", status: "diseno", color: "#00b8d4", assignee: "Alan",
    },
    {
      id: "dpst-8", title: "Preguntas y respuestas", brandId: "dbr-sch", date: day(8), time: "20:00",
      format: "historia", category: "Comunidad", role: "com", status: "guion", color: "#8e5bd6",
    },
    {
      id: "dpst-9", title: "Oferta de fin de año: web y dominio", brandId: "dbr-sch", campaignId: "dcmp-fin", date: day(12), time: "12:00",
      format: "imagen", category: "Promoción", role: "bof", status: "idea", color: "#e0352b",
    },
    {
      id: "dpst-10", title: "Tres fotos de producto con el teléfono", brandId: "dbr-sch", date: day(0), time: "19:00",
      format: "historia", category: "Educativo", role: "tof", status: "programado", color: "#d9a406",
      copyIg: "Luz de ventana, fondo liso y nada de zoom. 📸", hashtags: SCH_TAGS,
    },
    {
      id: "dpst-12", title: "Tus datos se quedan en tu teléfono", brandId: "dbr-cf", campaignId: "dcmp-cf", date: day(2), time: "19:00",
      format: "imagen", category: "Producto", role: "mof", status: "programado", color: "#1d2126", pillar: "Privacidad: tus datos se quedan en tu teléfono",
      copyIg: "Sin cuentas, sin nube, sin vender tus datos. Tu plata es asunto tuyo. 🔒\n\n👉 Descárgala gratis desde el enlace del perfil",
      hashtags: CF_TAGS,
    },
    {
      id: "dpst-13", title: "Metas de ahorro en dólares", brandId: "dbr-cf", campaignId: "dcmp-cf", date: day(5), time: "19:00",
      format: "reel", category: "Producto", role: "tof", status: "diseno", color: "#1f9d46", pillar: "Deudas y metas de ahorro",
    },
    {
      id: "dpst-14", title: "Encuesta: ¿en qué moneda ahorras?", brandId: "dbr-cf", date: day(9), time: "21:00",
      format: "historia", category: "Comunidad", role: "com", status: "idea", color: "#d9a406",
    },
  ];
  const act = (id: string, type: string, text: string, d: number, hh = 11): NgLeadActivity => ({ id, type, text, at: at(day(d), hh) });
  const leads: NgLead[] = [
    {
      id: "dld-1", name: "Luis Carrasco", company: "Ferretería El Tornillo", phone: "0414 555 0311", email: "",
      source: "instagram", brandId: "dbr-sch", campaignId: "dcmp-web", postId: "dpst-1",
      interest: "Una web con catálogo y botón de WhatsApp", value: 650, currency: "USD", stage: "new",
      nextAt: day(0), nextNote: "Primer contacto", createdOn: day(0), stageAt: at(day(0), 9), activities: [],
    },
    {
      id: "dld-2", name: "Gabriela Rojas", company: "Gaby Nails Studio", phone: "+58 424 555 0412",
      source: "whatsapp", brandId: "dbr-sch", interest: "Agenda en línea con recordatorios", value: 400, currency: "USD",
      stage: "contacted", nextAt: day(-2), nextNote: "Mandarle ejemplos de agendas", createdOn: day(-6), stageAt: at(day(-5), 10),
      activities: [
        act("dla-21", "stage", "Nuevo → Contactado", -5, 10),
        act("dla-22", "message", "Le escribí por WhatsApp: quiere que sus clientas reserven solas.", -5, 10),
      ],
    },
    {
      id: "dld-3", name: "Carlos Pérez", company: "Taller CP Motors", email: "carlos@cpmotors.example",
      source: "google", brandId: "dbr-sch", interest: "Landing para sus anuncios de Google", value: 450, currency: "USD",
      stage: "qualified", nextAt: day(1), nextNote: "Mandarle la cotización", createdOn: day(-12), stageAt: at(day(-7), 16),
      activities: [
        act("dla-31", "stage", "Contactado → Calificado", -7, 16),
        act("dla-32", "call", "Llamada de 20 min: tiene presupuesto y lo quiere para el mes que viene.", -7, 16),
        act("dla-33", "stage", "Nuevo → Contactado", -11, 9),
      ],
    },
    {
      id: "dld-4", name: "Valentina Díaz", company: "Boutique Valentina", phone: "0412 555 0544", email: "vale@boutiquevalentina.example",
      source: "referral", brandId: "dbr-sch", interest: "Tienda en línea con pagos", value: 1200, currency: "USD",
      stage: "proposal", nextAt: day(0), nextNote: "Llamarla para resolver dudas de la propuesta", createdOn: day(-20), stageAt: at(day(-4), 12),
      notes: "La recomendó María de Café Aroma. Quiere vender por Instagram y la web a la vez.",
      activities: [
        act("dla-41", "stage", "Calificado → Propuesta", -4, 12),
        act("dla-42", "meeting", "Reunión por Meet: le mostré Café Aroma como ejemplo.", -6, 15),
        act("dla-43", "stage", "Contactado → Calificado", -6, 15),
      ],
    },
    {
      id: "dld-5", name: "José Medina", company: "Restaurante La Brasa", phone: "0416 555 0655",
      source: "facebook", brandId: "dbr-sch", campaignId: "dcmp-web", interest: "Menú digital y reservas", value: 900, currency: "USD",
      stage: "negotiation", nextAt: day(3), nextNote: "Cerrar el anticipo del 50 %", createdOn: day(-30), stageAt: at(day(-2), 18),
      activities: [
        act("dla-51", "stage", "Propuesta → Negociación", -2, 18),
        act("dla-52", "message", "Pide pagar en dos partes. Le dije que sí con anticipo.", -2, 18),
      ],
    },
    {
      id: "dld-6", name: "Ana Torres", company: "Floristería Lirio", phone: "0414 555 0766",
      source: "instagram", brandId: "dbr-cf", campaignId: "dcmp-cf", postId: "dpst-3",
      interest: "Cero Fiao para llevar sus ventas", value: 60, currency: "USD",
      stage: "contacted", nextAt: day(2), nextNote: "Enviarle el enlace de prueba", createdOn: day(-3), stageAt: at(day(-2), 11),
      activities: [act("dla-61", "stage", "Nuevo → Contactado", -2, 11)],
    },
    {
      id: "dld-7", name: "Patricia León", company: "Inmobiliaria Horizonte", email: "patricia@horizonte.example",
      source: "web", brandId: "dbr-sch", campaignId: "dcmp-web", interest: "Portal de inmuebles con filtros", value: 1500, currency: "USD",
      stage: "won", nextAt: "", createdOn: day(-40), stageAt: at(day(-8), 17), wonAt: at(day(-8), 17),
      activities: [
        act("dla-71", "stage", "Negociación → Ganado", -8, 17),
        act("dla-72", "call", "Aceptó la propuesta por teléfono.", -8, 17),
      ],
    },
    {
      id: "dld-8", name: "Dra. Paola Méndez", company: "Clínica Vida", email: "admin@clinicavida.example", phone: "+58 414 555 0202",
      source: "referral", brandId: "dbr-sch", interest: "App de citas para pacientes", value: 3200, currency: "USD",
      stage: "won", customerId: "dcus-vida", nextAt: "", createdOn: day(-48), stageAt: at(day(-27), 10), wonAt: at(day(-27), 10),
      activities: [
        act("dla-81", "note", "Ahora es cliente: Dra. Paola Méndez", -27, 10),
        act("dla-82", "stage", "Negociación → Ganado", -27, 10),
      ],
    },
    {
      id: "dld-9", name: "Pedro Gómez", company: "Gym Fuerza Total", phone: "0424 555 0899",
      source: "tiktok", brandId: "dbr-sch", interest: "Web con planes y pagos", value: 300, currency: "USD",
      stage: "lost", lostReason: "Precio", lostFrom: "proposal", nextAt: "", createdOn: day(-25), stageAt: at(day(-10), 9), lostAt: at(day(-10), 9),
      activities: [act("dla-91", "stage", "Propuesta → Perdido · Precio", -10, 9)],
    },
    {
      id: "dld-10", name: "Andrés Rivas", company: "Estudio Lumen", email: "andres@lumen.studio",
      source: "event", brandId: "dbr-sch", campaignId: "dcmp-port", interest: "Rediseño de su portafolio", value: 800, currency: "USD",
      stage: "won", customerId: "dcus-lumen", nextAt: "", createdOn: day(-95), stageAt: at(day(-72), 12), wonAt: at(day(-72), 12),
      activities: [act("dla-101", "stage", "Negociación → Ganado", -72, 12)],
    },
    {
      id: "dld-11", name: "Rosa Hernández", company: "Panadería Doña Rosa", email: "ventas@donarosa.example",
      source: "whatsapp", brandId: "dbr-sch", interest: "Pedidos por WhatsApp desde la web", value: 18000, currency: "VES",
      stage: "won", customerId: "dcus-rosa", nextAt: "", createdOn: day(-130), stageAt: at(day(-110), 12), wonAt: at(day(-110), 12),
      activities: [act("dla-111", "stage", "Propuesta → Ganado", -110, 12)],
    },
    {
      id: "dld-12", name: "Daniel Ortiz", company: "Barbería Clase Alta", phone: "0412 555 0912",
      source: "instagram", brandId: "dbr-sch", campaignId: "dcmp-web", interest: "Reservas en línea", value: 350, currency: "USD",
      stage: "lost", lostReason: "No respondió", lostFrom: "contacted", nextAt: "", createdOn: day(-58), stageAt: at(day(-44), 9), lostAt: at(day(-44), 9),
      activities: [act("dla-121", "stage", "Contactado → Perdido · No respondió", -44, 9)],
    },
  ];

  return {
    settings: {
      name: "Schwarck Developer",
      currency: "USD",
      hourlyRate: 25,
      dueDays: 15,
      quoteDays: 15,
      website: "schwarckdev.com",
      notes: "Gracias por tu confianza.",
    },
    customers,
    catalog: [
      { id: "dcat-i1", name: "Mantenimiento mensual del sitio", description: "Actualizaciones, copias y soporte", price: 120, currency: "USD" },
      { id: "dcat-i2", name: "Hora de desarrollo", description: "Trabajo a medida", price: 25, currency: "USD" },
      { id: "dcat-i3", name: "Diseño de pieza para redes", description: "Post o historia con dos rondas de ajustes", price: 18, currency: "USD" },
      { id: "dcat-i4", name: "Landing page", description: "Una página con formulario y analítica", price: 450, currency: "USD" },
    ],
    paytemplates: [
      { id: "dpt-zelle", method: "zelle", name: "Zelle", fields: [{ label: "Titular", value: "Schwarck Developer" }], isDefault: true },
      { id: "dpt-pm", method: "pagomovil", name: "Pago Móvil", fields: [{ label: "Banco", value: "Banesco" }] },
    ],
    docs: [...docs, ...history],
    projects,
    tasks,
    time,
    expenses,
    vendors,
    categories,
    pages: [
      {
        id: "dpag-1",
        title: "Guía de onboarding de clientes",
        icon: "📚",
        order: 1,
        updatedAt: at(day(-2), 19),
        blocks: [
          { id: "dpb-1", kind: "p", text: "Cómo recibimos a un cliente nuevo, desde la **primera llamada** hasta su primer informe." },
          { id: "dpb-2", kind: "callout", emoji: "💡", text: "Antes de empezar, revisa la [[Checklist de lanzamiento web]] si el proyecto incluye sitio." },
          { id: "dpb-3", kind: "h2", text: "Primera semana" },
          { id: "dpb-4", kind: "number", text: "Llamada de arranque y brief (ver WEB-4 como ejemplo de revisión)." },
          { id: "dpb-5", kind: "number", text: "Alta en el portal y acceso para su equipo." },
          { id: "dpb-6", kind: "number", text: "Primera factura de anticipo, como FAC-" + today.slice(0, 4) + "-0013." },
          { id: "dpb-7", kind: "h2", text: "Pendientes del estudio" },
          { id: "dpb-8", kind: "todo", text: "Plantilla de bienvenida en el portal", checked: true },
          { id: "dpb-9", kind: "todo", text: "Video corto explicando el chat y las aprobaciones", checked: false },
          { id: "dpb-10", kind: "quote", text: "Un cliente que entiende el proceso aprueba más rápido." },
        ],
      },
      {
        id: "dpag-2",
        title: "Checklist de lanzamiento web",
        icon: "🚀",
        projectId: "dprj-web",
        order: 2,
        updatedAt: at(day(-6), 12),
        blocks: [
          { id: "dpc-1", kind: "h2", text: "Antes" },
          { id: "dpc-2", kind: "todo", text: "Catálogo terminado (WEB-2)", checked: false },
          { id: "dpc-3", kind: "todo", text: "Textos revisados con el cliente (WEB-4)", checked: false },
          { id: "dpc-4", kind: "todo", text: "Pruebas en teléfonos reales", checked: true },
          { id: "dpc-5", kind: "divider", text: "" },
          { id: "dpc-6", kind: "h2", text: "El día" },
          { id: "dpc-7", kind: "todo", text: "Publicar y avisar por el portal", checked: false },
          { id: "dpc-8", kind: "link", target: "task", ref: "dtsk-3", text: "" },
        ],
      },
      {
        id: "dpag-3",
        title: "Acta: arranque app Clínica Vida",
        icon: "🤝",
        parentId: "dpag-1",
        projectId: "dprj-app",
        order: 3,
        updatedAt: at(day(-24), 17),
        blocks: [
          { id: "dpd-1", kind: "h2", text: "Acuerdos" },
          { id: "dpd-2", kind: "bullet", text: "Agenda semanal como pantalla principal (CV-2)." },
          { id: "dpd-3", kind: "bullet", text: "Recordatorios por WhatsApp un día antes (CV-3)." },
          { id: "dpd-4", kind: "h2", text: "Próximos pasos" },
          { id: "dpd-5", kind: "todo", text: "Enviar la propuesta firmada PRO-" + today.slice(0, 4) + "-0006", checked: true },
        ],
      },
    ],
    leads,
    brands,
    campaigns,
    posts,
    spaces: [],
  };
}
