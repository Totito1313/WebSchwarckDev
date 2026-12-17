// Apps del panel: qué es cada una y en qué punto está.
// Lo usan /apps/ (sus pestañas) y el Inicio del panel («Lo que te toca»).
// Lo que cambia con el día a día (la ficha de Google Play) se guarda en el
// Worker; aquí solo queda lo fijo y el punto de partida de cada paso.

export const APPS = [
  {
    id: 'cerofiao',
    name: 'CeroFiao',
    short: 'CF',
    kind: 'Tus cuentas en bolívares, dólares, euros y USDT',
    pkg: 'com.schwarckdev.cerofiao',
    page: '/cerofiao/',
    privacy: '/cerofiao/privacidad/',
    deletion: '',
    live: false,
    facts: [
      ['Nombre', 'CeroFiao'],
      ['Paquete', 'com.schwarckdev.cerofiao'],
      ['Categoría', 'Finanzas'],
      ['Página', '/cerofiao/'],
      ['Privacidad', '/cerofiao/privacidad/'],
    ],
  },
  {
    id: 'studio',
    name: 'Schwarck Studio',
    full: 'Schwarck · Mi proyecto',
    short: 'S',
    kind: 'Portal de clientes y modo estudio',
    pkg: 'com.schwarckdev.portal',
    page: '/portal/',
    privacy: '/portal/privacidad/',
    deletion: '/portal/privacidad/#eliminar-cuenta',
    live: true,
    facts: [
      ['Nombre en Play', 'Schwarck · Mi proyecto'],
      ['Paquete', 'com.schwarckdev.portal'],
      ['Categoría', 'Empresas'],
      ['Correo de soporte', 'soporte@schwarckdev.com'],
      ['Página', '/portal/'],
      ['Privacidad', '/portal/privacidad/'],
      ['Borrar la cuenta', '/portal/privacidad/#eliminar-cuenta'],
      ['Ficha completa', 'mobile/GOOGLE_PLAY_FICHA.md'],
    ],
    // Las capturas de la demo, listas para subir a la ficha (public/img/studio/play/).
    shots: [
      ['01-inicio', 'Inicio del cliente'],
      ['02-marketing', 'Calendario de marketing'],
      ['03-pieza', 'Pieza para aprobar'],
      ['04-resultados', 'Resultados del mes'],
      ['05-peticiones', 'Peticiones'],
      ['06-documentos', 'Facturas y documentos'],
      ['07-oscuro', 'Modo oscuro'],
      ['08-estudio', 'Modo estudio'],
    ],
  },
  {
    id: 'lion',
    name: 'Lion Fitness',
    short: 'LF',
    kind: 'App de entrenamiento · en desarrollo',
    pkg: 'Por definir',
    page: '/lionfitness/',
    privacy: '',
    deletion: '',
    live: false,
    facts: [
      ['Nombre', 'Lion Fitness'],
      ['Paquete', 'Por definir'],
      ['Categoría', 'Salud y bienestar'],
      ['Página', '/lionfitness/'],
    ],
  },
];

export const appById = (id) => APPS.find((a) => a.id === id) || APPS[0];

/** Estados de un paso de la ficha. */
export const STATES = [
  ['none', 'Sin empezar'],
  ['doing', 'En curso'],
  ['done', 'Listo'],
];

/** Los pasos de la ficha de Google Play y de sus pistas de prueba. */
export const PLAY_STEPS = [
  { id: 'textos', what: 'Textos de la ficha', note: 'Nombre, descripción breve y completa, notas de la versión' },
  { id: 'icono', what: 'Icono 512 × 512', note: 'PNG de 32 bits, hasta 1 MB' },
  { id: 'privacidad', what: 'Política de privacidad', note: 'Una página pública, con cómo borrar la cuenta' },
  { id: 'acceso', what: 'Acceso para la revisión', note: 'Cómo entra el revisor de Google' },
  { id: 'capturas', what: 'Capturas de teléfono', note: 'De 2 a 8, a 1080 × 1920' },
  { id: 'grafico', what: 'Gráfico de funciones', note: '1024 × 500, se hace en Gráficos para Play' },
  { id: 'contenido', what: 'Clasificación y seguridad de datos', note: 'Se rellenan en Play Console' },
];
export const PLAY_TRACKS = [
  { id: 'interna', what: 'Prueba interna', note: 'Hasta 100 correos' },
  { id: 'cerrada', what: 'Prueba cerrada', note: '12 testers, 14 días' },
  { id: 'produccion', what: 'Producción', note: 'Pública en Google Play' },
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
  grafico: 'Hacer el gráfico de funciones 1024 × 500',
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
