// Panel › Apps: una app a la vez (CeroFiao, Schwarck Studio o Lion Fitness) y,
// de cada una, siete partes: Google Play, Versiones y APK, Novedades, Reseñas,
// Gráficos para Play, Página pública y Datos.
//
// La app y la parte van en la dirección (/apps/#studio/play), así se puede
// volver, compartir o enlazar desde el Inicio. Los editores que ya existían
// (src/admin.js) siguen igual: aquí solo se decide dónde se ven. Lo nuevo
// (la ficha de Google Play, los datos, los vacíos) se pinta en [data-gen].

import { api } from './panel-shell.js';
import { ready } from './admin.js';
import { APPS, STATES, PLAY_STEPS, PLAY_TRACKS, playOf, playStarted } from './apps-data.js';

const TABS = ['play', 'apk', 'novedades', 'resenas', 'graficos', 'pagina', 'datos'];
const LAST = 'apps:last';

const gen = document.querySelector('[data-gen]');
const hero = document.querySelector('[data-hero]');
const banner = document.querySelector('[data-banner]');
const el = (tag, props = {}, ...children) => {
  const { dataset, ...rest } = props;
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(rest)) {
    if (k.includes('-') || k === 'role') node.setAttribute(k, v);
    else node[k] = v;
  }
  if (dataset) Object.assign(node.dataset, dataset);
  node.append(...children.filter((c) => c != null && c !== false));
  return node;
};
const ico = (app, size = '') => el('img', { className: `pg-ico ${size}`.trim(), src: app.icon, alt: '', dataset: { app: app.id } });
const chip = (text, tone) => el('span', { className: 'pg-chip', textContent: text, dataset: tone ? { tone } : {} });
const card = (...children) => el('section', { className: 'pg-card' }, ...children);
const title = (h, note) => el('div', { className: 'pg-title' }, el('h2', { textContent: h }), note ? el('p', { textContent: note }) : null);
const empty = (app, h, text) => card(el('div', { className: 'pg-empty' }, ico(app), el('h2', { textContent: h }), el('p', { textContent: text })));

// Lo que llega del Worker: lo de admin.js («panel:ready») y la ficha de Play.
const data = { ready: false, play: {}, portalApp: null, reviews: [] };

function parse() {
  const [a, t] = location.hash.slice(1).split('/');
  let last = {};
  try {
    last = JSON.parse(localStorage.getItem(LAST) || '{}');
  } catch {
    // Sin almacenamiento se empieza por Schwarck Studio.
  }
  const app = APPS.some((x) => x.id === a) ? a : last.app || 'studio';
  const tab = TABS.includes(t) ? t : (a ? 'play' : last.tab || 'play');
  return { app, tab };
}

function go(app, tab) {
  const hash = `#${app}/${tab}`;
  if (location.hash !== hash) history.replaceState(null, '', hash);
  render();
  // Si se había bajado mucho, se vuelve a la fila de pestañas: lo nuevo empieza ahí.
  const bar = document.querySelector('.pg-bar');
  const top = bar.getBoundingClientRect().top + scrollY - 96;
  if (scrollY > top) scrollTo({ top, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
}

/** El estado de la ficha en pocas palabras. */
function playLine(play) {
  if (!playStarted(play)) return ['Sin subir', ''];
  if (play.produccion === 'done') return ['Publicada', 'ok'];
  const done = PLAY_STEPS.filter((s) => play[s.id] === 'done').length;
  return [`Ficha: ${done} de ${PLAY_STEPS.length}`, 'wait'];
}

function drawHero(app) {
  const play = playOf(app.id, data.play[app.id]);
  const [playText, playTone] = playLine(play);
  const version = app.id === 'studio' && data.portalApp?.versionName ? `Versión ${data.portalApp.versionName}` : app.id === 'lion' ? 'En desarrollo' : '';
  const page = el('a', { className: 'btn soft', href: app.page, target: '_blank', rel: 'noopener', textContent: 'Ver la página' });
  hero.replaceChildren(
    el('div', { className: 'pg-who' }, ico(app, 'is-lg'), el('div', {}, el('h2', { textContent: app.full || app.name }), el('p', { textContent: `${app.kind} · ${app.pkg}` }))),
    el('div', { className: 'pg-chips' }, version ? chip(version) : null, chip(`Google Play: ${playText.toLowerCase()}`, playTone)),
    page,
  );
}

// ── Google Play: la ficha y sus pistas, con el estado de cada paso ──
let saving = Promise.resolve();
function stepRow(app, play, step) {
  const select = el('select', { 'aria-label': `Estado de «${step.what}»` },
    ...STATES.map(([value, label]) => el('option', { value, textContent: label, selected: play[step.id] === value })));
  const dot = el('span', { className: 'pg-dot', dataset: { state: play[step.id] } });
  select.addEventListener('change', () => {
    play[step.id] = select.value;
    dot.dataset.state = select.value;
    data.play[app.id] = { ...play };
    drawHero(app);
    meter();
    saving = saving.then(() => api('/apps/play', { method: 'PUT', body: { app: app.id, steps: play } }))
      .then((res) => {
        data.play = res.play;
        say('Guardado.');
      })
      .catch((err) => say(err.message, 'error'));
  });
  return el('div', { className: 'pg-row' }, dot, el('div', {}, el('b', { textContent: step.what }), el('small', { textContent: noteOf(app, step) })), select);
}
let msg = null;
function say(text, kind = '') {
  if (!msg) return;
  msg.textContent = text;
  msg.dataset.kind = kind;
}
let meter = () => {};

function noteOf(app, step) {
  if (app.id !== 'studio') return step.note;
  return {
    textos: 'Listos en mobile/GOOGLE_PLAY_FICHA.md',
    icono: 'public/cliente/icon-512.png',
    privacidad: 'schwarckdev.com/portal/privacidad/',
    acceso: 'El revisor entra con «Probar demo cliente»',
    capturas: '8 capturas de la demo, abajo',
  }[step.id] || step.note;
}

function drawPlay(app) {
  const play = playOf(app.id, data.play[app.id]);
  msg = el('p', { className: 'adm-msg', role: 'status' });
  const fill = el('i');
  const count = el('p');
  meter = () => {
    const done = PLAY_STEPS.filter((s) => play[s.id] === 'done').length;
    fill.style.width = `${(done / PLAY_STEPS.length) * 100}%`;
    count.textContent = `${done} de ${PLAY_STEPS.length} listos`;
  };
  meter();
  const head = el('div', { className: 'pg-title' }, el('h2', { textContent: 'Ficha de Google Play' }), count);
  const shots = app.shots
    ? el('div', { className: 'pg-shots' }, ...app.shots.map(([file, label]) => el('figure', {},
      el('a', { href: `/img/studio/play/${file}.jpg`, download: `schwarck-studio-${file}.jpg`, title: 'Descargar a 1080 × 1920' },
        el('img', { src: `/img/studio/play/${file}.jpg`, alt: label, loading: 'lazy', width: 1080, height: 1920 })),
      el('figcaption', { textContent: label }))))
    : el('div', { className: 'pg-shots' }, ...['Inicio', 'Pantalla 2', 'Pantalla 3', 'Pantalla 4', 'Pantalla 5', 'Pantalla 6']
      .map((label) => el('figure', {}, el('div', { className: 'pg-shot-slot', textContent: 'Captura' }), el('figcaption', { textContent: label }))));
  return [
    el('div', { className: 'pg-split' },
      el('section', { className: 'pg-card pg-main' }, head, el('div', { className: 'pg-meter' }, fill),
        el('div', { className: 'pg-rows' }, ...PLAY_STEPS.map((s) => stepRow(app, play, s))), msg),
      el('div', { className: 'pg-side' },
        card(el('h2', { textContent: 'Pistas de prueba' }), el('div', { className: 'pg-rows' }, ...PLAY_TRACKS.map((s) => stepRow(app, play, s))),
          el('p', { textContent: 'A Google Play se sube la edición play (.aab), nunca la APK directa.' }))),
    ),
    card(title('Capturas de teléfono · 1080 × 1920', app.shots ? 'De la demo, sin datos de clientes reales. Toca una para descargarla.' : 'Se sacan de la app cuando toque.'), shots),
  ];
}

// ── Las demás partes ──
function drawApk(app) {
  return [card(el('div', { className: 'pg-title' }, el('h2', { textContent: 'APK directo' }), chip('Sin activar')),
    el('p', { textContent: `Cuando ${app.name} lo tenga, la app avisa de cada versión nueva y se instala sola, como Schwarck Studio. Hace falta que la app traiga el actualizador y un enlace HTTPS al .apk.` }))];
}

function drawStudioNews() {
  const rel = data.portalApp || {};
  const notes = Array.isArray(rel.notes) ? rel.notes : [];
  return [
    card(el('div', { className: 'pg-title' }, el('h2', { textContent: `Versión ${rel.versionName || '—'}` }), chip('Sale en la página y en el aviso de la app', 'ok')),
      notes.length
        ? el('ul', { className: 'pg-list' }, ...notes.map((n) => el('li', { textContent: n })))
        : el('p', { textContent: 'Esta versión no tiene novedades escritas.' }),
      el('p', {}, 'Se escriben al publicar una versión, en ', el('a', { href: '#studio/apk', textContent: 'Versiones y APK' }), '.')),
  ];
}

function drawGraphics(app) {
  return [card(title('Gráficos para Google Play', 'Capturas a 1080 × 1920 y gráfico de funciones a 1024 × 500'),
    el('p', { textContent: app.id === 'cerofiao'
      ? 'Compón las imágenes de la ficha con las capturas de CeroFiao y descárgalas en el tamaño exacto que pide Play. Todo se dibuja en tu navegador.'
      : 'Compón las imágenes de la ficha con las capturas de la demo de Schwarck Studio. Falta el gráfico de funciones de 1024 × 500.' }))];
}

function drawPage(app) {
  const url = `https://schwarckdev.com${app.page}`;
  const copy = el('button', { className: 'btn soft', type: 'button', textContent: 'Copiar enlace' });
  copy.addEventListener('click', async () => {
    await navigator.clipboard?.writeText(url).catch(() => {});
    copy.textContent = 'Copiado';
    setTimeout(() => (copy.textContent = 'Copiar enlace'), 1600);
  });
  const row = (label, value) => el('div', { className: 'pg-kv' }, el('span', { textContent: label }), value ? el('b', { textContent: value }) : chip('Falta', 'wait'));
  const where = {
    cerofiao: 'Las novedades y las reseñas que apruebas salen aquí; el botón de descarga, abajo.',
    studio: 'Los botones de descarga, la huella del APK y las novedades salen de Versiones y APK.',
    lion: 'Una página de presentación mientras la app está en desarrollo.',
  }[app.id];
  return [
    el('div', { className: 'pg-grid', style: '--min: 320px' },
      card(el('div', { className: 'pg-title' }, el('h2', { textContent: 'La página' }), chip('Publicada', 'ok')),
        el('p', { className: 'pg-url', textContent: url.replace('https://', '') }), el('p', { textContent: where }), el('div', { className: 'pg-chips' }, copy)),
      card(el('h2', { textContent: 'Privacidad' }), el('div', {}, row('Política', app.privacy), row('Borrar la cuenta', app.deletion)),
        el('p', { textContent: 'Google Play pide las dos direcciones en la ficha.' }))),
  ];
}

function drawData(app) {
  const approved = data.reviews.filter((r) => r.status === 'approved').length;
  const stats = [
    ['Instalaciones', '—'],
    ['Valoración en Play', '—'],
    app.id === 'cerofiao' ? ['Reseñas en la página', String(approved)] : ['Reseñas', '—'],
    app.id === 'studio' ? ['Versión del APK', data.portalApp?.versionName || '—'] : ['Versión', '—'],
  ];
  return [
    el('div', { className: 'pg-stats is-wide' }, ...stats.map(([k, v]) => el('div', { className: 'pg-stat' }, el('span', { textContent: k }), el('b', { className: 'pg-big', textContent: v })))),
    card(el('div', { className: 'pg-title' }, el('h2', { textContent: 'Ficha de la app' }), el('p', { textContent: 'Las cifras de Google Play llegan cuando la app esté publicada allí.' })),
      el('div', {}, ...[['Nombre', app.full || app.name], ['Paquete', app.pkg || 'Por definir'], ['Categoría', app.category], ['Correo de soporte', app.support], ['Página', app.page], ['Privacidad', app.privacy], ['Borrar la cuenta', app.deletion]].filter(([, v]) => v).map(([k, v]) => el('div', { className: 'pg-kv' }, el('span', { textContent: k }), el('b', { textContent: v }))))),
  ];
}

/** Qué se ve en cada app y parte: piezas nuevas, editores de siempre y herramientas. */
function plan(app, tab) {
  const id = app.id;
  const out = { gen: [], panes: [], tools: [], banner: '' };
  if (tab === 'play') {
    out.gen = drawPlay(app);
    out.tools = ['play'];
    if (app.id !== 'studio') out.banner = `${app.name} todavía no está en Google Play. La ficha queda armada para cuando la subas.`;
  } else if (tab === 'apk') {
    if (id === 'studio') {
      out.panes = ['studio-apk'];
      out.tools = ['studio-apk'];
    } else {
      out.gen = drawApk(app);
      out.banner = `${app.name} todavía no tiene APK directo. Queda armado para cuando lo necesites.`;
    }
  } else if (tab === 'novedades') {
    if (id === 'cerofiao') {
      out.panes = ['cerofiao-novedades'];
      out.tools = ['cerofiao-novedades'];
    } else if (id === 'studio') out.gen = drawStudioNews();
    else out.gen = [empty(app, 'Sin novedades todavía', 'Cuando Lion Fitness tenga su primera versión, sus novedades se escriben aquí y salen en su página.')];
  } else if (tab === 'resenas') {
    if (id === 'cerofiao') {
      out.panes = ['cerofiao-resenas'];
      out.tools = ['cerofiao-resenas'];
    } else out.gen = [empty(app, 'Sin reseñas todavía', `La página de ${app.name} todavía no pide reseñas. De momento solo CeroFiao tiene el formulario.`)];
  } else if (tab === 'graficos') {
    if (id === 'lion') out.gen = [empty(app, 'Aún no empezamos con Lion Fitness', 'Cuando haya capturas de la app, aquí compones las imágenes de su ficha de Google Play.')];
    else {
      out.gen = drawGraphics(app);
      out.tools = ['graficos'];
    }
  } else if (tab === 'pagina') {
    out.gen = drawPage(app);
    out.tools = ['pagina'];
    if (id === 'cerofiao') {
      out.panes = ['cerofiao-pagina'];
      out.tools.push('cerofiao-pagina');
    }
  } else if (tab === 'datos') out.gen = drawData(app);
  return out;
}

function render() {
  if (!data.ready) return;
  const { app: appId, tab } = parse();
  const app = APPS.find((a) => a.id === appId) || APPS[0];
  try {
    localStorage.setItem(LAST, JSON.stringify({ app: appId, tab }));
  } catch {
    // Sin almacenamiento no se recuerda la última vista.
  }
  for (const b of document.querySelectorAll('[data-app]:is(button)')) b.setAttribute('aria-pressed', String(b.dataset.app === appId));
  for (const b of document.querySelectorAll('[data-tab]')) b.setAttribute('aria-selected', String(b.dataset.tab === tab));
  drawHero(app);
  const p = plan(app, tab);
  gen.replaceChildren(...p.gen);
  gen.hidden = !p.gen.length;
  for (const pane of document.querySelectorAll('[data-pane]')) pane.hidden = !p.panes.includes(pane.dataset.pane);
  for (const t of document.querySelectorAll('[data-tools]')) t.hidden = !p.tools.includes(t.dataset.tools);
  banner.textContent = p.banner;
  banner.hidden = !p.banner;
  document.querySelector('[data-graphics-link]').href = `/apps/tienda/?app=${appId}`;
  document.querySelector('[data-page-link]').href = app.page;
  document.title = `${app.name} · Apps | Schwarck`;
}

for (const b of document.querySelectorAll('[data-app]:is(button)')) {
  b.addEventListener('click', () => go(b.dataset.app, parse().tab));
}
for (const b of document.querySelectorAll('[data-tab]')) {
  b.addEventListener('click', () => go(parse().app, b.dataset.tab));
}
addEventListener('hashchange', render);

async function start(detail) {
  data.portalApp = detail.portalApp;
  data.reviews = detail.reviews || [];
  data.play = (await api('/apps/play').catch(() => null))?.play || {};
  data.ready = true;
  render();
}
addEventListener('panel:ready', (event) => start(event.detail));
// Con la sesión abierta, admin.js ya cargó todo antes de que este módulo escuchara.
if (ready) start(ready);
