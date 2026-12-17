// Panel: la barra de arriba, la misma en todas sus páginas (Inicio, Apps,
// Negocio y Sitio web). Se pinta al importar este módulo, antes de que
// theme.js busque el botón del tema, así que va el primero en cada página.
//
// La sección activa sale de <body data-panel="…">. En el teléfono la barra
// esconde las secciones y aparecen debajo, en una fila propia (.adm-switch).
// También da la sesión (`session`) y `api()`, el acceso a /api/admin/*.

export const SECTIONS = [
  { id: 'inicio', label: 'Inicio', href: '/admin/' },
  { id: 'apps', label: 'Apps', href: '/apps/' },
  { id: 'negocio', label: 'Negocio', href: '/admin/negocio/' },
  { id: 'sitio', label: 'Sitio web', href: '/admin/sitio/' },
];

const MOON = '<svg class="moon" viewBox="0 0 20 20" aria-hidden="true"><path d="M16.5 11.6A6.5 6.5 0 0 1 8.4 3.5a6.5 6.5 0 1 0 8.1 8.1Z"/></svg>';
const SUN = '<svg class="sun" viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="3.4"/><path d="M10 2.5v1.8M10 15.7v1.8M2.5 10h1.8M15.7 10h1.8M4.7 4.7 6 6M14 14l1.3 1.3M4.7 15.3 6 14M14 6l1.3-1.3"/></svg>';

const active = document.body.dataset.panel || '';

function links() {
  const frag = document.createDocumentFragment();
  for (const s of SECTIONS) {
    const a = document.createElement('a');
    a.href = s.href;
    a.textContent = s.label;
    if (s.id === active) a.setAttribute('aria-current', 'page');
    frag.append(a);
  }
  return frag;
}

function mount() {
  if (document.querySelector('[data-shell]')) return;
  const header = document.createElement('header');
  header.className = 'top adm-top';
  header.dataset.shell = '';
  header.innerHTML = `<div class="wrap">
    <a class="brand" href="/admin/"><span class="mark"></span>Panel</a>
    <nav class="top-nav" aria-label="Secciones del panel"></nav>
    <div class="top-end">
      <button class="theme-btn" type="button" data-theme-toggle hidden aria-label="Cambiar entre claro y oscuro">${MOON}${SUN}</button>
      <button class="btn soft pill" type="button" data-logout hidden>Salir</button>
    </div>
  </div>`;
  header.querySelector('.top-nav').append(links());
  document.body.prepend(header);

  // En el teléfono: las secciones, en su fila, al principio de la página.
  const phone = document.createElement('nav');
  phone.className = 'adm-switch';
  phone.setAttribute('aria-label', 'Secciones del panel');
  phone.append(links());
  (document.querySelector('main') || document.body).prepend(phone);
}

mount();

/** Pide algo a /api/admin. Con 401 avisa a la página (evento «panel:login»). */
export async function api(path, options = {}) {
  const res = await fetch(`/api/admin${path}`, {
    method: options.method || 'GET',
    headers: options.body ? { 'content-type': 'application/json' } : undefined,
    body: options.body ? JSON.stringify(options.body) : undefined,
    credentials: 'same-origin',
  });
  const data = await res.json().catch(() => ({}));
  if (res.status === 401 && path !== '/login') dispatchEvent(new Event('panel:login'));
  if (!res.ok) throw new Error(data.error || 'No se pudo completar.');
  return data;
}

/** La sesión: { configured, storage, authed }, o null sin conexión. */
export const session = fetch('/api/admin/session', { credentials: 'same-origin' })
  .then((r) => (r.ok ? r.json() : null))
  .catch(() => null);

const logout = document.querySelector('[data-logout]');
/** Enseña u oculta «Salir»; las páginas lo llaman al entrar o al salir. */
export function setAuthed(on) {
  if (logout) logout.hidden = !on;
}
session.then((s) => setAuthed(Boolean(s?.authed)));
logout?.addEventListener('click', async () => {
  await fetch('/api/admin/logout', { method: 'POST', credentials: 'same-origin' }).catch(() => {});
  location.reload();
});

/**
 * Conecta un formulario de entrada (campo «password», un botón y un [data-login-msg]).
 * Al entrar llama a `done()`.
 */
export function wireLogin(form, done) {
  const msg = form.querySelector('[data-login-msg]');
  const say = (text, kind = '') => {
    if (!msg) return;
    msg.textContent = text;
    msg.dataset.kind = kind;
  };
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = form.querySelector('button');
    button.disabled = true;
    say('Comprobando…');
    try {
      await api('/login', { method: 'POST', body: { password: form.elements.password.value } });
      say('');
      setAuthed(true);
      await done();
    } catch (err) {
      say(err.message, 'error');
    } finally {
      form.elements.password.value = '';
      button.disabled = false;
    }
  });
}
