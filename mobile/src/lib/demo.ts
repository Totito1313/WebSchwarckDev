import type { PortalDataset, PortalEntry } from "./types";

function offsetIso(days: number, hour = 10, min = 0): string {
  const d = new Date();
  d.setDate(d.getDate() + days);
  d.setHours(hour, min, 0, 0);
  return d.toISOString();
}

function offsetDay(days: number): string {
  const d = new Date();
  d.setDate(d.getDate() + days);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function offsetMonth(back: number): string {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth() - back, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-01`;
}

/** Las piezas de ejemplo, dibujadas para la demo; están en la web (`public/img/demo`). */
const demoPics = (...names: string[]) =>
  names.map((n) => ({ path: `https://schwarckdev.com/img/demo/${n}.jpg`, kind: "image" }));

export function buildDemoPortals(studio: boolean): {
  entries: PortalEntry[];
  datasets: Record<string, PortalDataset>;
} {
  const c1 = "demo-cafe-aroma";
  const c2 = "demo-altitud";

  const client1 = {
    id: c1,
    name: "Café Aroma",
    accent: "#c26a3d",
    welcome:
      "Aquí verás cada avance, el calendario de publicaciones, cómo le va a tu marca y lo que necesitamos de ti.",
    industry: "Cafetería de especialidad",
    website: "https://cafearoma.example",
    instagram: "@cafearoma",
    phone: "+58 412 555 0101",
    address: "Av. Principal de Las Mercedes, Caracas",
    hours: "Lun–Sáb 7:00–21:00",
    description: "Café de especialidad tostado en casa.",
    crm_customer_id: "dcus-aroma",
    // «Colaborar»: en la demo, quien hace de cliente también propone publicaciones y sube archivos.
    perms: { "content.propose": true, "posts.create": true, "resources.upload": true, "leads.add": true, "leads.edit": true },
    brand: { accent2: "#3b2416", font: "fraunces", radius: "suave", hero: "degradado", theme: "auto", cover: "", app_name: "Café Aroma" },
  };

  const client2 = {
    id: c2,
    name: "Gimnasio Altitud",
    accent: "#7c4dff",
    welcome: "Tu portal de proyecto y seguimiento mensual.",
    industry: "Gimnasio",
    instagram: "@gimnasioaltitud",
    brand: { accent2: "#111111", font: "space-grotesk", radius: "recto", hero: "liso", theme: "dark", cover: "", app_name: "Gimnasio Altitud" },
  };

  const memberClient = {
    client_id: c1,
    user_id: "demo-user",
    email: "laura@cafearoma.example",
    name: "Laura Méndez",
    position: "Dueña",
    phone: "+58 414 555 0199",
    last_seen_at: offsetIso(-2, 9),
    role: "owner",
    studio: false,
  };

  const memberStudio = {
    user_id: "demo-admin",
    email: "admin@schwarckdev.com",
    name: "Schwarck",
    role: "admin",
    studio: true,
  };

  const dataset1: PortalDataset = {
    client: client1,
    members: [
      memberClient,
      {
        client_id: c1,
        user_id: "demo-2",
        email: "carlos@cafearoma.example",
        name: "Carlos Ruiz",
        position: "Encargado",
        role: "member",
      },
    ],
    posts: [
      {
        id: "post-1",
        client_id: c1,
        kind: "announcement",
        pinned: true,
        title: "Arrancamos la campaña del mes",
        body: "Esta semana dejamos listo el calendario y las primeras piezas. Revísalas en Marketing y apruébalas cuando puedas.",
        occurred_at: offsetIso(-1, 9),
      },
      {
        id: "post-5",
        client_id: c1,
        kind: "announcement",
        origin: "client",
        author: "Carlos Ruiz",
        title: "El sábado cerramos a las 15:00",
        body: "Por inventario. Si hay que publicar algo ese día, que sea temprano.",
        occurred_at: offsetIso(-2, 18),
      },
      {
        id: "post-2",
        client_id: c1,
        kind: "delivery",
        title: "Entregado: kit de plantillas para historias",
        body: "Lo tienes disponible en Recursos, editable en Canva y en PNG.",
        occurred_at: offsetIso(-3, 16),
      },
      {
        id: "post-3",
        client_id: c1,
        kind: "milestone",
        title: "Etapa completada: identidad visual",
        body: "Cerramos logotipo, paleta de colores y tipografía oficial.",
        occurred_at: offsetIso(-8, 12),
      },
      {
        id: "post-4",
        client_id: c1,
        kind: "report",
        title: "Resultados del mes anterior",
        body: "Alcance +38 % frente al mes previo. Los reels de proceso siguen siendo el formato líder.",
        occurred_at: offsetIso(-12, 10),
      },
    ],
    work: [
      {
        id: "work-1",
        client_id: c1,
        title: "Editar el reel de tostado artesanal",
        status: "doing",
        day: offsetDay(0),
        minutes: 0,
        category: "Vídeo",
      },
      {
        id: "work-2",
        client_id: c1,
        title: "Ajustar la paleta de color de la marca",
        status: "done",
        day: offsetDay(0),
        minutes: 45,
        category: "Diseño",
      },
      {
        id: "work-3",
        client_id: c1,
        title: "Plantilla de historias destacadas",
        status: "done",
        day: offsetDay(0),
        minutes: 90,
        category: "Diseño",
      },
      {
        id: "work-4",
        client_id: c1,
        title: "Programar las 3 publicaciones de la semana",
        status: "done",
        day: offsetDay(0),
        minutes: 30,
        category: "Redes",
      },
      {
        id: "work-5",
        client_id: c1,
        title: "Sesión de fotos de producto",
        status: "done",
        day: offsetDay(-1),
        minutes: 180,
        category: "Fotografía",
      },
      {
        id: "work-6",
        client_id: c1,
        title: "Responder comentarios y mensajes",
        status: "done",
        day: offsetDay(-1),
        minutes: 40,
        category: "Comunidad",
      },
    ],
    reports: [
      {
        client_id: c1,
        day: offsetDay(-1),
        author: "Equipo Schwarck",
        sent_at: "16:15",
        notes: "Las fotos de producto quedaron muy bien: las usamos en la campaña del mes.",
      },
    ],
    content: [
      {
        id: "cnt-1",
        client_id: c1,
        assets: demoPics("reel"),
        title: "Reel: así tostamos el café",
        date: offsetDay(1),
        time: "18:30",
        channel: "instagram",
        channels: ["instagram", "tiktok"],
        format: "Reel",
        status: "review",
        funnel: "atraccion",
        pillar: "Proceso",
        objective: "Mostrar el cuidado artesanal y ganar alcance con un formato que ya funciona.",
        cta: "Visítanos y pide un café del lote de la semana",
        caption:
          "Del grano a tu taza. Así tostamos cada lote, a mano y en pequeñas cantidades.\n\n¿Lo sabías? Cada tostado dura 12 minutos exactos.",
        hashtags: "#cafedeespecialidad #tostadoartesanal #caracas #coffeelover",
        script:
          "0–3 s: grano verde cayendo al tambor.\n3–8 s: el tostador revisa el color.\n8–15 s: el café sale humeando.\n15–20 s: taza servida + logo.",
        duration: "20 s",
        campaign: "Noviembre",
        notes: "Música suave, sin voz.",
        client_verdict: null,
      },
      {
        id: "cnt-2",
        client_id: c1,
        assets: demoPics("carrusel-1", "carrusel-2", "carrusel-3", "carrusel-4", "carrusel-5", "carrusel-6"),
        title: "Carrusel: 4 métodos de preparación",
        date: offsetDay(3),
        time: "12:00",
        channel: "instagram",
        format: "Carrusel",
        status: "approved",
        funnel: "autoridad",
        pillar: "Educación",
        objective: "Posicionarnos como expertos.",
        cta: "Guárdalo para tu próximo café",
        caption: "V60, prensa francesa, moka… ¿cuál es tu favorito?",
        hashtags: "#metodosdecafe #v60",
        client_verdict: "approved",
      },
      {
        id: "cnt-3",
        client_id: c1,
        assets: demoPics("promo"),
        title: "Promo 2x1 los lunes",
        date: offsetDay(5),
        time: "09:00",
        channel: "facebook",
        format: "Post",
        status: "production",
        funnel: "conversion",
        pillar: "Promociones",
        caption: "Los lunes son menos lunes con un 2x1 en capuchinos.",
      },
      {
        id: "cnt-4",
        client_id: c1,
        assets: demoPics("historia"),
        title: "Historia: encuesta de sabores",
        date: offsetDay(0),
        time: "20:00",
        channel: "instagram",
        format: "Historia",
        status: "scheduled",
        funnel: "comunidad",
        pillar: "Comunidad",
      },
      {
        id: "cnt-5",
        client_id: c1,
        assets: demoPics("equipo"),
        title: "Post: nuestro equipo",
        date: offsetDay(-2),
        time: "11:00",
        channel: "instagram",
        format: "Post",
        status: "published",
        funnel: "comunidad",
        pillar: "Comunidad",
        caption: "Ellos hacen tu café cada mañana.",
        client_verdict: "approved",
      },
      {
        id: "cnt-6",
        client_id: c1,
        title: "Vídeo: cata guiada",
        date: offsetDay(9),
        time: "19:00",
        channel: "tiktok",
        format: "Vídeo",
        status: "idea",
        funnel: "atraccion",
      },
    ],
    resources: [
      {
        id: "res-1",
        client_id: c1,
        title: "Kit de plantillas para historias",
        kind: "link",
        category: "Diseño",
        description: "Editable directamente en Canva.",
        url: "https://www.canva.com/",
        created_at: offsetIso(-3, 16),
      },
      {
        id: "res-2",
        client_id: c1,
        title: "Manual de marca",
        kind: "doc",
        category: "Marca",
        description: "Logotipo, colores, usos y tipografía.",
        url: "https://schwarckdev.com/",
        created_at: offsetIso(-8, 12),
      },
      {
        id: "res-3",
        client_id: c1,
        title: "Guía para grabar reels con el móvil",
        kind: "video",
        category: "Guías",
        description: "4 minutos · Luz, encuadre y sonido limpio.",
        url: "https://www.youtube.com/",
        created_at: offsetIso(-10),
      },
      {
        id: "res-4",
        client_id: c1,
        title: "Fotos de producto (sesión 1)",
        kind: "image",
        category: "Fotos",
        description: "24 fotografías editadas en alta resolución.",
        url: "https://schwarckdev.com/",
        created_at: offsetIso(-15),
      },
    ],
    tasks: [
      {
        id: "task-1",
        client_id: c1,
        title: "Mándanos el logo en vectorial",
        description: "En .ai, .svg o .pdf. Si no lo tienes, una foto nítida también sirve.",
        due_date: offsetDay(1),
        expects: "file",
        priority: "high",
        status: "pending",
      },
      {
        id: "task-2",
        client_id: c1,
        title: "Fotos del local por la mañana",
        description: "Unas 10 fotos con luz natural, antes de abrir.",
        due_date: offsetDay(6),
        expects: "file",
        priority: "normal",
        status: "pending",
      },
      {
        id: "task-3",
        client_id: c1,
        title: "Horario de apertura de diciembre",
        due_date: offsetDay(-1),
        expects: "text",
        status: "submitted",
        submitted_at: offsetIso(-1, 15),
        client_note: "Te lo mandé por mensaje.",
        priority: "normal",
      },
      {
        id: "task-4",
        client_id: c1,
        title: "Acceso a la cuenta de Instagram",
        description: "Como colaborador desde Meta Business Suite.",
        due_date: offsetDay(-6),
        expects: "none",
        status: "done",
        done_at: offsetIso(-6, 17),
        priority: "normal",
      },
    ],
    submissions: [
      {
        id: "sub-1",
        client_id: c1,
        kind: "message",
        body: "Diciembre: abrimos de 7:00 a 21:00, cerrado el 25.",
        author: "Laura Méndez",
        created_at: offsetIso(-1, 15),
        seen_at: null,
      },
    ],
    metrics: [
      ...[0, 1, 2, 3, 4, 5].map((back) => ({
        id: `met-${back}`,
        client_id: c1,
        month: offsetMonth(back),
        channel: "total",
        reach: [41200, 29800, 22400, 18100, 15300, 12900][back],
        impressions: [88000, 64000, 51000, 40500, 33000, 28800][back],
        engagement: [3900, 2700, 2050, 1600, 1350, 1100][back],
        followers: [4820, 4510, 4280, 4090, 3950, 3840][back],
        new_followers: [310, 230, 190, 140, 110, 95][back],
        clicks: [620, 480, 350, 300, 240, 210][back],
        leads: [38, 27, 21, 17, 12, 10][back],
        sales: [2900, 2100, 1650, 1300, 990, 820][back],
        spend: [180, 150, 150, 120, 100, 100][back],
        posts: [18, 16, 15, 14, 12, 12][back],
      })),
      { id: "met-ch-ig", client_id: c1, month: offsetMonth(0), channel: "instagram", reach: 24800, engagement: 2450, leads: 21 },
      { id: "met-ch-tt", client_id: c1, month: offsetMonth(0), channel: "tiktok", reach: 10900, engagement: 1020, leads: 10 },
      { id: "met-ch-fb", client_id: c1, month: offsetMonth(0), channel: "facebook", reach: 3800, engagement: 310, leads: 5 },
      { id: "met-ch-wb", client_id: c1, month: offsetMonth(0), channel: "web", reach: 1700, engagement: 120, leads: 2 },
    ],
    leads: [
      {
        id: "lead-1",
        client_id: c1,
        name: "Andrea Paz",
        contact: "+58 414 555 1122",
        source: "instagram",
        stage: "ganado",
        value: 120,
        date: offsetDay(-2),
        campaign: "Noviembre",
        notes: "Pedido para oficina, 20 cafés semanales.",
      },
      {
        id: "lead-2",
        client_id: c1,
        name: "Oficinas Altamira",
        contact: "compras@altamira.example",
        source: "web",
        stage: "propuesta",
        value: 450,
        date: offsetDay(-3),
        campaign: "Corporativo",
      },
      {
        id: "lead-3",
        client_id: c1,
        name: "Jorge Rivas",
        source: "whatsapp",
        stage: "contactado",
        value: 40,
        date: offsetDay(-1),
      },
      {
        id: "lead-4",
        client_id: c1,
        name: "María Gómez",
        source: "instagram",
        stage: "nuevo",
        date: offsetDay(0),
      },
      {
        id: "lead-5",
        client_id: c1,
        name: "Evento Feria Gastronómica",
        source: "referido",
        stage: "calificado",
        value: 900,
        date: offsetDay(-6),
      },
      {
        id: "lead-6",
        client_id: c1,
        name: "Luis Ortega",
        source: "tiktok",
        stage: "perdido",
        date: offsetDay(-9),
        notes: "Buscaba algo más barato.",
      },
    ],
    comments: [
      {
        id: "com-chat-1",
        client_id: c1,
        target: "portal",
        target_id: c1,
        author: "Equipo Schwarck",
        from_studio: true,
        body: "¡Hola Laura! Ya subimos el calendario de noviembre y el reel de tostado para tu revisión.",
        created_at: offsetIso(-1, 10, 15),
      },
      {
        id: "com-chat-2",
        client_id: c1,
        target: "portal",
        target_id: c1,
        author: "Laura Méndez",
        from_studio: false,
        body: "Buenísimo, hoy en la tarde reviso las piezas y les confirmo el horario para la reunión de Navidad.",
        created_at: offsetIso(-1, 11, 40),
      },
      {
        id: "com-chat-3",
        client_id: c1,
        target: "portal",
        target_id: c1,
        author: "Equipo Schwarck",
        from_studio: true,
        body: "Perfecto. Cualquier detalle o archivo que necesites compartirnos puedes dejarlo directo por aquí.",
        created_at: offsetIso(0, 9, 20),
      },
      {
        id: "com-1",
        client_id: c1,
        target: "content",
        target_id: "cnt-1",
        author: "Laura Méndez",
        from_studio: false,
        body: "¿Podemos poner el precio del lote al final?",
        created_at: offsetIso(-1, 16),
      },
      {
        id: "com-2",
        client_id: c1,
        target: "content",
        target_id: "cnt-1",
        author: "Schwarck",
        from_studio: true,
        body: "Claro, lo añadimos como texto en los últimos 3 segundos.",
        created_at: offsetIso(-1, 17),
      },
    ],
    projects: [
      {
        id: "proj-1",
        client_id: c1,
        name: "Marca y redes de Café Aroma",
        code: "CAF",
        status: "active",
        stages: [
          { name: "Arranque", done: true },
          { name: "Identidad visual", done: true },
          { name: "Contenido y redes", done: false },
          { name: "Entrega final", done: false },
        ],
        tasks_done: 18,
        tasks_total: 27,
        minutes_month: 1710,
        minutes_total: 4920,
        start_date: offsetDay(-34),
        due_date: offsetDay(21),
        upcoming: [
          { title: "Guion del carrusel «5 métodos»", due: offsetDay(1), status: "todo" },
          { title: "Edición final del reel de tostado", due: offsetDay(2), status: "doing" },
          { title: "Informe de resultados del mes", due: offsetDay(6), status: "todo" },
        ],
        description: "Identidad visual, calendario de contenido y gestión mensual de redes.",
      },
    ],
    documents: [
      {
        id: "doc-2",
        client_id: c1,
        type: "proposal",
        number: "PRO-2026-0006",
        title: "Campaña de Navidad",
        issue_date: offsetDay(-2),
        due_date: offsetDay(12),
        currency: "USD",
        total: 780,
        paid: 0,
        status: "viewed",
        url: null,
      },
      {
        id: "doc-1",
        client_id: c1,
        type: "invoice",
        number: "FAC-2026-0014",
        title: "Gestión de redes · noviembre",
        issue_date: offsetDay(-5),
        due_date: offsetDay(2),
        currency: "USD",
        total: 450,
        paid: 0,
        status: "open",
        url: null,
      },
      {
        id: "doc-4",
        client_id: c1,
        type: "receipt",
        number: "REC-2026-0009",
        title: "Pago de FAC-2026-0011",
        issue_date: offsetDay(-12),
        currency: "USD",
        total: 900,
        paid: 900,
        status: "paid",
      },
      {
        id: "doc-3",
        client_id: c1,
        type: "invoice",
        number: "FAC-2026-0011",
        title: "Identidad visual",
        issue_date: offsetDay(-26),
        due_date: offsetDay(-11),
        currency: "USD",
        total: 900,
        paid: 900,
        status: "paid",
      },
    ],
    meetings: [
      {
        id: "meet-1",
        client_id: c1,
        origin: "studio",
        topic: "Revisión del calendario del próximo mes",
        notes: "Repasamos las piezas clave y el presupuesto de anuncios.",
        mode: "video",
        starts_at: offsetIso(2, 15),
        duration: 45,
        status: "confirmed",
        link: "https://meet.google.com/",
      },
      {
        id: "meet-2",
        client_id: c1,
        origin: "client",
        author: "Laura Méndez",
        topic: "Ideas para la campaña de Navidad",
        notes: "Queremos revisar promociones y presupuesto.",
        mode: "in_person",
        duration: 60,
        options: [offsetIso(3, 10), offsetIso(4, 16)],
        place: "Cafetería principal · Sala Norte",
        status: "requested",
      },
    ],
    ratings: [
      {
        client_id: c1,
        month: offsetMonth(1),
        user_id: "demo-user",
        author: "Laura Méndez",
        score: 5,
        comment: "Muy contentos con los reels: se nota en las ventas.",
        created_at: offsetIso(-24, 18),
      },
    ],
    syncedAt: new Date().toISOString(),
  };

  const dataset2: PortalDataset = {
    client: client2,
    members: [],
    posts: [
      {
        id: "post-ga-1",
        client_id: c2,
        kind: "announcement",
        title: "Plan de lanzamientos activos",
        body: "Estamos preparando los reels de entrenadores y la campaña de membresías.",
        occurred_at: offsetIso(-1, 11),
      },
    ],
    work: [
      {
        id: "work-ga-1",
        client_id: c2,
        title: "Diseño de banners para promo mensual",
        status: "doing",
        day: offsetDay(0),
        minutes: 60,
        category: "Diseño",
      },
    ],
    reports: [],
    content: [
      {
        id: "cnt-ga-1",
        client_id: c2,
        title: "Reel: rutina express 15 min",
        date: offsetDay(2),
        time: "17:00",
        channel: "instagram",
        format: "Reel",
        status: "review",
        funnel: "atraccion",
        caption: "Sin excusas: 15 minutos bastan para activar el día.",
      },
    ],
    resources: [
      {
        id: "res-ga-1",
        client_id: c2,
        title: "Logos oficiales Gimnasio Altitud",
        kind: "doc",
        category: "Marca",
        url: "https://schwarckdev.com/",
      },
    ],
    tasks: [
      {
        id: "task-ga-1",
        client_id: c2,
        title: "Enviar horarios actualizados de clases",
        due_date: offsetDay(2),
        expects: "text",
        priority: "high",
        status: "pending",
      },
    ],
    submissions: [],
    metrics: [
      {
        id: "met-ga-0",
        client_id: c2,
        month: offsetMonth(0),
        channel: "total",
        reach: 26400,
        engagement: 2150,
        followers: 3120,
        leads: 29,
        sales: 1850,
      },
    ],
    leads: [],
    comments: [
      {
        id: "com-ga-1",
        client_id: c2,
        target: "portal",
        target_id: c2,
        author: "Equipo Schwarck",
        from_studio: true,
        body: "Hola equipo Gimnasio Altitud, ya tienen listo el reel express en Marketing para revisión.",
        created_at: offsetIso(-1, 14, 10),
      },
    ],
    projects: [],
    documents: [],
    meetings: [],
    ratings: [],
    syncedAt: new Date().toISOString(),
  };

  const c3 = "demo-boreal";
  const c4 = "demo-boreal-fisio";
  const client3 = {
    id: c3,
    name: "Nutrición Boreal",
    accent: "#0f9d8a",
    welcome: "Recetas, microcursos y comunidad.",
    industry: "Nutrición",
    instagram: "@nutricionboreal",
    crm_customer_id: "dcus-boreal",
    brand: { accent2: "#0b3d36", font: "outfit", radius: "redondo", hero: "degradado", theme: "auto", cover: "", app_name: "Boreal" },
  };
  const client4 = {
    id: c4,
    name: "Boreal Fisioterapia",
    accent: "#2f6fed",
    welcome: "La clínica de fisioterapia: pacientes, contenido y reservas.",
    industry: "Fisioterapia",
    instagram: "@borealfisio",
    crm_customer_id: "dcus-boreal",
    brand: { accent2: "#9cc3ff", font: "dm-sans", radius: "suave", hero: "degradado", theme: "light", cover: "", app_name: "Boreal Fisioterapia" },
  };
  /** Un proyecto más a partir de otro: mismo contenido, con sus nombres e identificadores. */
  const cloneFor = (base: PortalDataset, client: typeof client3, tag: string): PortalDataset => {
    const text = JSON.stringify(base)
      .split(base.client.id)
      .join(client.id)
      .split(base.client.name)
      .join(client.name)
      .replace(/"id":"([^"]+)"/g, (_m, id: string) => `"id":"${tag}-${id}"`);
    return { ...(JSON.parse(text) as PortalDataset), client, syncedAt: new Date().toISOString() };
  };
  const dataset3 = cloneFor(dataset2, client3, "nb");
  const dataset4 = cloneFor(dataset2, client4, "bf");

  const entries: PortalEntry[] = studio
    ? [
        { client: client1, member: memberStudio, alerts: 3 },
        { client: client2, member: memberStudio, alerts: 1 },
        { client: client3, member: memberStudio, alerts: 0 },
        { client: client4, member: memberStudio, alerts: 2 },
      ]
    : [{ client: client1, member: memberClient, alerts: 0 }];

  return {
    entries,
    datasets: {
      [c1]: dataset1,
      [c2]: dataset2,
      [c3]: dataset3,
      [c4]: dataset4,
    },
  };
}
