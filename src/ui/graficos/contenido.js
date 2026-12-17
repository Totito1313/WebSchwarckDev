// Estudio de gráficos: lo propio de cada app. Las plantillas no saben de qué app
// son: piden aquí los textos, las fichas y las capturas, así ninguna enseña datos
// de otra. Una app creada en el panel sale con textos hechos de su nombre y su
// descripción, listos para reescribir.

const cerofiaoShots = [
  ['home', 'Inicio'], ['cuentas', 'Cuentas'], ['historial', 'Historial'], ['tasas', 'Tasas'], ['conversor', 'Conversor'], ['deudas', 'Deudas'],
  ['analiticas', 'Analíticas'], ['ahorros', 'Ahorros'], ['carrito', 'Carrito'], ['escaner', 'Escáner'], ['datos', 'Respaldo'],
];
const studioShots = [
  ['inicio', 'Inicio'], ['marketing', 'Marketing'], ['pieza', 'Pieza para aprobar'], ['resultados', 'Resultados'],
  ['peticiones', 'Peticiones'], ['documentos', 'Documentos'], ['cronologia', 'Cronología'], ['estudio', 'Modo estudio'],
];

const KITS = {
  cerofiao: {
    base: '/img/cerofiao/store',
    shots: cerofiaoShots,
    slogan: 'Tus cuentas, en la moneda que sea',
    copy: [
      { shot: 'home', badge: 'Todo en uno', title: 'Tus cuentas, en la moneda que sea', subtitle: 'Bolívares, dólares, euros y USDT' },
      { shot: 'conversor', badge: 'Al día', title: 'La tasa del día, sin buscarla', subtitle: 'Dólar y euro BCV, USDT y EURI' },
      { shot: 'deudas', badge: 'Deudas', title: 'Quién te debe y a quién le debes', subtitle: 'Con cuotas, vencimientos y mora' },
      { shot: 'escaner', badge: 'Sin Internet', title: 'Escanea la factura', subtitle: 'Se lee en tu teléfono' },
      { shot: 'carrito', badge: 'De compras', title: 'Suma la compra antes de pagar', subtitle: 'Precios en dólares o en bolívares' },
      { shot: 'ahorros', badge: 'Metas', title: 'Ahorra con metas y Baúl', subtitle: 'Aparta y mira cuánto falta' },
      { shot: 'analiticas', badge: 'Analíticas', title: 'Tu mes, de un vistazo', subtitle: 'Ingresos, gastos y cierre proyectado' },
      { shot: 'datos', badge: 'Privado', title: 'Tus datos se quedan contigo', subtitle: 'Sin cuenta, sin anuncios y con respaldo' },
    ],
    fichas: [
      { text: 'Dólar BCV', value: 'Bs 875,65' }, { text: 'Te deben', value: '$310,32', color: '#37d67a' }, { text: 'Flujo del mes', value: '+$220,05', color: '#37d67a' },
      { text: 'Meta de viaje', value: '68 %' }, { text: 'Próximo pago', value: 'Vie 18' },
    ],
    features: ['Varias monedas a la vez', 'Tasas oficiales al día', 'Deudas con recordatorio', 'Funciona sin Internet'],
    number: ['4', 'monedas en una sola app'],
    quote: ['Por fin sé cuánto tengo de verdad, sin hacer cuentas en una servilleta.', 'Una persona que lo usa a diario'],
    tip: 'Tres formas de no perderte con el cambio',
  },
  studio: {
    base: '/img/studio/store',
    shots: studioShots,
    slogan: 'Tu proyecto, siempre al día',
    copy: [
      { shot: 'inicio', badge: 'Tu proyecto', title: 'Tu proyecto, siempre al día', subtitle: 'Avances, avisos y lo que falta, en un vistazo' },
      { shot: 'marketing', badge: 'Calendario', title: 'Cada publicación, en su día', subtitle: 'Tu calendario de contenido completo' },
      { shot: 'pieza', badge: 'Aprobaciones', title: 'Aprueba con un toque', subtitle: 'O pide cambios con una nota' },
      { shot: 'resultados', badge: 'Resultados', title: 'Cómo le va a tu marca', subtitle: 'Alcance, seguidores, leads y ventas' },
      { shot: 'peticiones', badge: 'Entregas', title: 'Lo que hace falta, claro', subtitle: 'Responde y envía archivos desde el teléfono' },
      { shot: 'documentos', badge: 'Documentos', title: 'Propuestas y facturas a mano', subtitle: 'Todo en un solo sitio' },
      { shot: 'cronologia', badge: 'Cronología', title: 'Mira qué se hizo hoy', subtitle: 'El reporte del equipo, día por día' },
      { shot: 'estudio', badge: 'Modo estudio', title: 'Y para el estudio, todo junto', subtitle: 'Tus clientes y tu negocio en una app' },
    ],
    fichas: [
      { text: 'Por aprobar', value: '2 piezas', color: '#22d3ee' }, { text: 'Alcance del mes', value: '+38 %', color: '#37d67a' }, { text: 'Avance del proyecto', value: '72 %' },
      { text: 'Próxima reunión', value: 'Jue 10:00' }, { text: 'Leads nuevos', value: '38', color: '#37d67a' },
    ],
    features: ['Avances del día', 'Calendario de contenido', 'Aprobaciones con un toque', 'Facturas y propuestas'],
    number: ['1', 'sitio para todo tu proyecto'],
    quote: ['Dejé de buscar archivos entre chats. Abro la app y ahí está todo.', 'Un cliente del estudio'],
    tip: 'Así se aprueba un mes de contenido en cinco minutos',
  },
  lion: {
    slogan: 'Entrena con intención',
    copy: [
      { badge: 'Muy pronto', title: 'Entrena con intención', subtitle: 'Tu plan, tus series y tu progreso' },
      { badge: 'Rutinas', title: 'Tu plan, listo al llegar', subtitle: 'Abre, elige y empieza' },
      { badge: 'Progreso', title: 'Cada kilo cuenta', subtitle: 'Mira cómo subes semana a semana' },
      { badge: 'Constancia', title: 'Una racha que se ve', subtitle: 'Los días que entrenas, juntos' },
    ],
    fichas: [{ text: 'Racha', value: '12 días', color: '#37d67a' }, { text: 'Sentadilla', value: '+5 kg' }, { text: 'Esta semana', value: '4 de 5' }, { text: 'Descanso', value: '1:30' }, { text: 'Hoy toca', value: 'Espalda' }],
    features: ['Rutinas a tu medida', 'Series y descansos', 'Progreso por ejercicio', 'Rachas semanales'],
    number: ['5', 'días que cambian tu semana'],
    quote: ['Llego, miro qué toca y entreno. Nada más que pensar.', 'Alguien que entrena cada día'],
    tip: 'Tres errores que frenan tu progreso',
  },
};

/** Textos para una app que todavía no tiene los suyos. */
function generic(app) {
  const kind = app.kind || 'Una app hecha para ti';
  return {
    slogan: kind,
    copy: [
      { badge: 'Nueva', title: kind, subtitle: `Descubre ${app.name}` },
      { badge: app.category || 'Fácil', title: 'Empieza en segundos', subtitle: 'Abre la app y listo' },
      { badge: 'A tu manera', title: 'Hecha para tu día a día', subtitle: 'Lo importante, primero' },
      { badge: 'Muy pronto', title: `${app.name}, en tu teléfono`, subtitle: 'Disponible para Android' },
    ],
    fichas: [{ text: 'Hoy', value: '3 de 5' }, { text: 'Esta semana', value: '+12 %', color: '#37d67a' }, { text: 'Siguiente', value: '10:30' }, { text: 'Completado', value: '80 %' }, { text: 'Nuevo', value: 'Listo' }],
    features: ['Rápida de abrir', 'Clara desde el primer día', 'Con tus datos a salvo', 'Siempre mejorando'],
    number: ['1', `app: ${app.name}`],
    quote: ['Escribe aquí lo que dice alguien que la usa.', 'Nombre'],
    tip: 'Tres cosas que puedes hacer hoy',
  };
}

/** Lo que usan las plantillas y los paneles del editor para una app. */
export function kitOf(app) {
  const own = KITS[app.id] || {};
  const base = generic(app);
  const shots = (own.shots || []).map(([id, name]) => ({ id: `app:${app.id}/${id}`, name }));
  return {
    ...base,
    ...own,
    app,
    icon: `icon:${app.id}`,
    iconFit: app.iconFit || 'cover',
    iconFill: app.iconFit === 'contain' ? '#0b1417' : undefined,
    color: app.color || '#00b8d4',
    shots,
    copy: (own.copy || base.copy).map((c) => ({ ...c, shot: c.shot ? `app:${app.id}/${c.shot}` : shots[0]?.id })),
  };
}

/** Dirección de una imagen por su id (las que subes están en el equipo: almacen.js). */
export function urlOf(id, apps) {
  if (id.startsWith('app:')) {
    const [app, shot] = id.slice(4).split('/');
    const kit = KITS[app];
    return kit?.base ? `${kit.base}/${shot}.webp` : null;
  }
  if (id.startsWith('icon:')) return apps.find((a) => a.id === id.slice(5))?.icon || null;
  return null;
}
/** Cada captura tiene su pareja clara u oscura: «home» y «home-dark». */
export const isDarkShot = (id) => /-dark$/.test(id || '');
const DARK_ONLY = new Set(['app:studio/marketing', 'app:studio/pieza']);
export function otherShot(id, dark) {
  if (!id?.startsWith('app:')) return id;
  const plain = id.replace(/-dark$/, '');
  return dark || DARK_ONLY.has(plain) ? `${plain}-dark` : plain;
}
export const thumbOf = (id, apps) => (id.startsWith('app:') ? urlOf(id, apps).replace(/\.webp$/, '-thumb.webp') : urlOf(id, apps));
