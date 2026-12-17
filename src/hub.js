// Panel › Inicio: saluda, enseña las apps con su punto actual y junta lo que
// toca hacer en todas (reseñas por revisar y pasos pendientes de Google Play).
import { api, session, wireLogin } from './panel-shell.js';
import { initTheme } from './theme.js';
import { APPS, PLAY_STEPS, PLAY_TRACKS, PLAY_TODO, playOf, playStarted } from './apps-data.js';

initTheme();

const hour = new Date().getHours();
document.querySelector('[data-greet]').textContent = hour < 12 ? 'Buenos días' : hour < 19 ? 'Buenas tardes' : 'Buenas noches';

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
const GO = '<svg class="go" viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3.5 4.5 4.5L6 12.5"/></svg>';
const ico = (app, size = '') => el('span', { className: `pg-ico ${size}`.trim(), textContent: app.short, dataset: { app: app.id } });
const stat = (label, value) => el('div', { className: 'pg-stat' }, el('span', { textContent: label }), el('b', { textContent: value }));

/** El estado de la ficha en pocas palabras. */
function playLine(play) {
  if (!play || !playStarted(play)) return 'Sin subir';
  if (play.produccion === 'done') return 'Publicada';
  const done = PLAY_STEPS.filter((s) => play[s.id] === 'done').length;
  return `Ficha: ${done} de ${PLAY_STEPS.length}`;
}

function drawApps(data = {}) {
  const box = document.querySelector('[data-apps]');
  box.replaceChildren(...APPS.map((app) => {
    const play = data.play ? playOf(app.id, data.play[app.id]) : null;
    let second;
    if (app.id === 'cerofiao') second = stat('Reseñas por revisar', data.pending == null ? '—' : String(data.pending));
    else if (app.id === 'studio') second = stat('APK directo', data.apk ? `v${data.apk}` : '—');
    else second = stat('Página', app.page);
    return el('a', { className: 'pg-card', href: `/apps/#${app.id}` },
      el('div', { className: 'pg-who' }, ico(app), el('div', {}, el('h3', { textContent: app.name }), el('p', { textContent: app.kind }))),
      el('div', { className: 'pg-stats' }, stat('Google Play', play ? playLine(play) : '—'), second),
    );
  }));
}

function drawTodo(data) {
  const box = document.querySelector('[data-todo]');
  const items = [];
  for (const app of APPS) {
    if (app.id === 'cerofiao' && data.pending > 0) {
      items.push({ app, what: `Revisar ${data.pending} ${data.pending === 1 ? 'reseña nueva' : 'reseñas nuevas'}`, where: `${app.name} › Reseñas`, href: `/apps/#${app.id}/resenas` });
    }
    const play = playOf(app.id, data.play?.[app.id]);
    if (!playStarted(play)) continue;
    for (const step of [...PLAY_STEPS, ...PLAY_TRACKS]) {
      if (play[step.id] === 'done') continue;
      const tab = step.id === 'grafico' ? 'graficos' : 'play';
      items.push({ app, what: PLAY_TODO[step.id], where: `${app.name} › ${tab === 'graficos' ? 'Gráficos para Play' : 'Google Play'}`, href: `/apps/#${app.id}/${tab}`, doing: play[step.id] === 'doing' });
    }
  }
  // Lo que ya está en curso va primero.
  items.sort((a, b) => Number(Boolean(b.doing)) - Number(Boolean(a.doing)));
  if (!items.length) {
    box.replaceChildren(el('p', { className: 'pg-note', textContent: 'Nada pendiente. Todo al día.' }));
    return;
  }
  box.replaceChildren(...items.slice(0, 6).map((t) => {
    const row = el('a', { className: 'pg-row', href: t.href },
      ico(t.app, 'is-sm'),
      el('div', {}, el('b', { textContent: t.what }), el('small', { textContent: t.doing ? `${t.where} · en curso` : t.where })),
    );
    row.insertAdjacentHTML('beforeend', GO);
    return row;
  }));
}

async function load() {
  const [reviews, apk, play, perfil] = await Promise.all([
    api('/reviews').catch(() => null),
    api('/portal-app').catch(() => null),
    api('/apps/play').catch(() => null),
    api('/perfil').catch(() => null),
  ]);
  const data = {
    pending: reviews ? reviews.reviews.filter((r) => r.status === 'pending').length : null,
    apk: apk?.versionName || '',
    play: play?.play || {},
  };
  drawApps(data);
  drawTodo(data);
  const photo = document.querySelector('[data-photo]');
  if (perfil) {
    photo.textContent = perfil.photo ? 'Foto puesta' : 'Sin foto';
    photo.dataset.tone = perfil.photo ? 'ok' : 'wait';
  }
}

drawApps();
session.then(async (s) => {
  const kicker = document.querySelector('[data-session]');
  const text = document.querySelector('[data-session-text]');
  kicker.classList.toggle('is-on', Boolean(s?.authed));
  text.textContent = s?.authed ? 'Sesión abierta' : 'Panel del estudio';
  if (s?.authed) {
    await load();
    return;
  }
  document.querySelector('[data-todo]').replaceChildren();
  const form = document.querySelector('[data-login]');
  if (!s?.configured) {
    document.querySelector('[data-todo]').replaceChildren(el('p', { className: 'pg-note', textContent: 'Falta definir la contraseña del panel en Cloudflare (ADMIN_PASSWORD).' }));
    return;
  }
  form.hidden = false;
  wireLogin(form, async () => {
    form.hidden = true;
    kicker.classList.add('is-on');
    text.textContent = 'Sesión abierta';
    await load();
  });
});
