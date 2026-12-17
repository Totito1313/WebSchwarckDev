// Apps del panel: qué es cada una y en qué punto está. Lo usan Inicio, Apps y el
// estudio de gráficos. Aquí va lo que viene de fábrica; lo que se edita desde el
// panel (y las apps nuevas) se guarda en el Worker y va encima (`mergeApps`).

export const APPS = [
  {
    id: 'cerofiao',
    name: 'CeroFiao',
    kind: 'Tus cuentas en bolívares, dólares, euros y USDT',
    icon: '/img/cerofiao/icon.webp',
    color: '#00b8f0',
    pkg: 'com.schwarckdev.cerofiao',
    category: 'Finanzas',
    support: 'soporte@schwarckdev.com',
    page: '/cerofiao/',
    privacy: '/cerofiao/privacidad/',
    deletion: '',
  },
  {
    id: 'studio',
    name: 'Schwarck Studio',
    full: 'Schwarck · Mi proyecto',
    kind: 'Portal de clientes y modo estudio',
    icon: '/cliente/icon-192.png',
    color: '#14b8a6',
    pkg: 'com.schwarckdev.portal',
    category: 'Empresas',
    support: 'soporte@schwarckdev.com',
    page: '/portal/',
    privacy: '/portal/privacidad/',
    deletion: '/portal/privacidad/#eliminar-cuenta',
    // La primera serie, hecha con el estudio de gráficos (public/img/studio/play/).
    shots: [
      ['01-inicio', 'Inicio del cliente'],
      ['02-marketing', 'Calendario de marketing'],
      ['03-pieza', 'Pieza para aprobar'],
      ['04-resultados', 'Resultados del mes'],
      ['05-peticiones', 'Peticiones'],
      ['06-documentos', 'Facturas y documentos'],
      ['07-cronologia', 'Cronología'],
      ['08-estudio', 'Modo estudio'],
    ],
    texts: [
      ['Nombre', 30, 'Schwarck · Mi proyecto'],
      ['Descripción breve', 80, 'Sigue tu proyecto, aprueba contenido y envía material a Schwarck Developer.'],
      ['Descripción completa', 4000, `Schwarck · Mi proyecto es el portal privado de clientes de Schwarck Developer. Reúne en un solo lugar el seguimiento de tus proyectos, tu calendario de contenido, tus entregas y los documentos de tu negocio, sin perder tiempo buscando archivos entre correos o chats.

QUÉ PUEDES HACER EN LA APP

• Resumen y cronología al día
Consulta de un vistazo los avances diarios, hitos completados, anuncios del estudio y próximas reuniones, con sincronización en tiempo real.

• Calendario de marketing y aprobaciones
Explora las piezas programadas con su vista previa y galería de imágenes. Aprueba publicaciones, solicita ajustes con notas claras o deja comentarios en cada pieza con un solo toque.

• Métricas y leads
Revisa el rendimiento de tus campañas y publicaciones, y lleva el control de los contactos recibidos.

• Peticiones y entregas rápidas
Responde a lo que el estudio necesita (textos, enlaces, fotos o archivos) directamente desde tu teléfono y revisa el historial de entregas completadas.

• Recursos y documentos
Accede a enlaces, archivos compartidos, propuestas, cotizaciones y facturas vinculadas a tu portal.

• Diseñada para tu tranquilidad
- Modo claro, oscuro AMOLED o automático según tu teléfono.
- Carga rápida con caché local y aviso de estado sin conexión.
- Bloqueo biométrico opcional (huella o reconocimiento facial) y sesión cifrada en el dispositivo.
- Configuración de categorías de avisos y horario de no molestar.
- Modo demo integrado para explorar la experiencia antes de iniciar sesión.

NOTA SOBRE EL ACCESO
Esta aplicación está dirigida a clientes de Schwarck Developer y al equipo del estudio. Las cuentas se entregan por invitación del estudio. Si quieres probar la interfaz antes de iniciar sesión, puedes usar el modo Demo desde la pantalla de acceso.`],
      ['Acceso para el revisor', 500, 'No se requiere cuenta para revisar la interfaz: en la pantalla de inicio de sesión, toca "Cliente" o "Estudio" en «O explora el portal sin cuenta».'],
    ],
  },
  {
    id: 'lion',
    name: 'Lion Fitness',
    kind: 'App de entrenamiento, en desarrollo',
    icon: '/img/lionfitness/logo.webp',
    // La cabeza de león va suelta: se le pone fondo y aire.
    iconFit: 'contain',
    color: '#1fb3c4',
    pkg: '',
    category: 'Salud y bienestar',
    support: 'soporte@schwarckdev.com',
    page: '/lionfitness/',
    privacy: '',
    deletion: '',
  },
];
export const BUILTIN = APPS.map((a) => a.id);

/** Lo de fábrica con lo guardado encima, y detrás las apps creadas en el panel. */
export function mergeApps(saved = []) {
  const byId = new Map(saved.map((a) => [a.id, a]));
  const withIcon = (a) => (a.iconAt ? { ...a, icon: `/api/apps/icono/${a.id}?v=${encodeURIComponent(a.iconAt)}`, iconFit: 'cover' } : a);
  const clean = (o) => Object.fromEntries(Object.entries(o || {}).filter(([, v]) => v !== undefined && v !== null));
  return [
    ...APPS.map((a) => withIcon({ ...a, ...clean(byId.get(a.id)) })),
    ...saved.filter((a) => !BUILTIN.includes(a.id)).map((a) => withIcon({ color: '#00b8d4', kind: '', pkg: '', page: '', privacy: '', deletion: '', category: '', support: '', custom: true, ...a })),
  ];
}

/** Estados de un paso de la ficha. */
export const STATES = [
  ['none', 'Sin empezar'],
  ['doing', 'En curso'],
  ['done', 'Listo'],
];

/** Los pasos de la ficha de Google Play y de sus pistas de prueba. */
export const PLAY_STEPS = [
  { id: 'textos', what: 'Textos de la ficha', note: 'Nombre, descripciones y notas de la versión' },
  { id: 'icono', what: 'Icono 512 × 512', note: 'PNG de 32 bits, hasta 1 MB' },
  { id: 'privacidad', what: 'Política de privacidad', note: 'Página pública, con cómo borrar la cuenta' },
  { id: 'acceso', what: 'Acceso para la revisión', note: 'Cómo entra el revisor de Google' },
  { id: 'capturas', what: 'Capturas de teléfono', note: 'De 2 a 8, a 1080 × 1920' },
  { id: 'grafico', what: 'Gráfico de funciones', note: '1024 × 500, se hace en Gráficos' },
  { id: 'contenido', what: 'Clasificación y seguridad de datos', note: 'Se rellenan en Play Console' },
];
export const PLAY_TRACKS = [
  { id: 'interna', what: 'Prueba interna', note: 'Hasta 100 correos, al momento' },
  { id: 'cerrada', what: 'Prueba cerrada', note: '12 testers durante 14 días' },
  { id: 'produccion', what: 'Producción', note: 'Para todo el mundo' },
];

/** El punto de partida de cada app, antes de tocar nada en el panel. */
export const PLAY_DEFAULTS = {
  studio: {
    textos: 'done', icono: 'done', privacidad: 'done', acceso: 'done', capturas: 'done',
    grafico: 'none', contenido: 'none', interna: 'doing', cerrada: 'none', produccion: 'none',
  },
};

/** Qué hay que hacer en cada paso cuando no está listo (para «Lo que te toca»). */
export const PLAY_TODO = {
  textos: 'Escribir los textos de la ficha',
  icono: 'Preparar el icono de 512 × 512',
  privacidad: 'Publicar la política de privacidad',
  acceso: 'Explicar al revisor cómo entrar',
  capturas: 'Sacar las capturas de teléfono',
  grafico: 'Hacer el gráfico de funciones',
  contenido: 'Rellenar clasificación y seguridad de datos',
  interna: 'Subir el .aab a la prueba interna',
  cerrada: 'Abrir la prueba cerrada con 12 testers',
  produccion: 'Pasar a Producción',
};

/** La ficha de una app con lo guardado encima de su punto de partida. */
export function playOf(id, saved = {}) {
  const base = PLAY_DEFAULTS[id] || {};
  const out = {};
  for (const s of [...PLAY_STEPS, ...PLAY_TRACKS]) out[s.id] = saved?.[s.id] || base[s.id] || 'none';
  return out;
}

/** ¿Se empezó la ficha de esta app? (si no, «Lo que te toca» no la cuenta). */
export const playStarted = (play) => Object.values(play).some((v) => v !== 'none');
export const playDone = (play) => PLAY_STEPS.filter((s) => play[s.id] === 'done').length;

/** El estado de la ficha en pocas palabras: [texto, color del chip]. */
export function playLine(play) {
  if (play.produccion === 'done') return ['Publicada', 'success'];
  if (!playStarted(play)) return ['Sin empezar', 'default'];
  if (play.cerrada === 'done' || play.cerrada === 'doing') return ['Prueba cerrada', 'accent'];
  if (play.interna === 'done') return ['Prueba interna', 'accent'];
  return [`Ficha ${playDone(play)} de ${PLAY_STEPS.length}`, 'warning'];
}
