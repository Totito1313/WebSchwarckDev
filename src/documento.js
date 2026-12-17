// Página pública de un documento: lo que abre el cliente con el enlace.
//
// El token va después de # en la dirección (/documento/#token): así no viaja
// en los registros de ningún servidor ni en la cabecera Referer. Desde aquí se
// lee el documento y, si es una cotización o una propuesta, se acepta y se firma.

import { initTheme } from './theme.js';
import { el, icon, toast, totals, dateText, safeLink, seg, todayISO } from './negocio-core.js';
import { renderSheet, DOC_TITLE } from './negocio-sheet.js';
import { SUPABASE_KEY, SUPABASE_URL } from './portal/config.js';

initTheme();

const PUBLIC_DOC_URL = `${SUPABASE_URL}/functions/v1/public-doc`;
const app = document.querySelector('[data-app]');
const token = location.hash.slice(1);
// Abierto por el dueño desde su panel («Abrir»): no cuenta como visita del cliente.
const own = new URLSearchParams(location.search).get('vista') === 'panel';
// «#ejemplo-factura»: un documento inventado, para enseñar cómo lo recibe un cliente.
const sample = /^ejemplo-([a-z]+)$/.exec(token)?.[1] || '';
let password = '';
// Durante la ventana de transición (30 días), si el token aún vive solo en KV se usa el Worker como respaldo.
let useLegacyFallback = false;
let currentData = null;
let pollTimer = 0;
let polling = false;
let isSignFormBusy = () => false;

async function callLegacy(action = '', body = {}, { silent = false } = {}) {
  const isOwn = own || silent;
  const res = await fetch(`/api/public/doc/${token}${action ? `/${action}` : ''}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ ...body, password, ...(isOwn && !action ? { own: true } : {}) }),
  });
  const data = await res.json().catch(() => ({}));
  return { ok: res.ok, status: res.status, data };
}

async function call(action = '', body = {}, { silent = false } = {}) {
  // En un ejemplo, firmar o rechazar se ve igual que de verdad, pero no se manda nada.
  if (sample) return { ok: true, status: 200, data: {} };
  const isOwn = own || silent;
  if (useLegacyFallback) return callLegacy(action, body, { silent });
  try {
    const res = await fetch(PUBLIC_DOC_URL, {
      method: 'POST',
      headers: { 'content-type': 'application/json', apikey: SUPABASE_KEY },
      body: JSON.stringify({ token, action, ...body, password, ...(isOwn && !action ? { own: true } : {}) }),
    });
    const data = await res.json().catch(() => ({}));
    if ((res.status === 404 || res.status === 410) && !action && !silent) {
      const legacy = await callLegacy(action, body, { silent });
      if (legacy.ok || legacy.status === 401) {
        useLegacyFallback = true;
        return legacy;
      }
    }
    return { ok: res.ok, status: res.status, data };
  } catch (err) {
    if (silent || currentData) throw err;
    useLegacyFallback = true;
    return callLegacy(action, body, { silent });
  }
}

function card(...kids) {
  return el('section', { class: 'dc-gate' }, el('div', { class: 'ng-gate-card' }, kids));
}

function gone(text) {
  document.title = 'Documento no disponible';
  app.replaceChildren(card(
    el('span', { class: 'dc-gate-ico' }, icon('link')),
    el('h1', { text: 'Este enlace no está disponible' }),
    el('p', { text }),
  ));
}

function gate(error = '') {
  document.title = 'Documento protegido';
  const box = el('input', { type: 'password', autocomplete: 'off', required: true, 'aria-label': 'Contraseña' });
  const msg = el('p', { class: 'ng-msg', role: 'status', text: error, data: { kind: error ? 'error' : '' } });
  const form = el('form', { class: 'ng-form' },
    el('label', { class: 'ng-field' }, el('span', { text: 'Contraseña' }), box),
    el('button', { type: 'submit', class: 'pill lg', text: 'Ver el documento' }),
    msg,
  );
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    password = box.value;
    msg.textContent = 'Comprobando…';
    load();
  });
  app.replaceChildren(card(
    el('span', { class: 'dc-gate-ico' }, icon('lock')),
    el('h1', { text: 'Documento protegido' }),
    el('p', { text: 'Escribe la contraseña que te dieron junto con el enlace.' }),
    form,
  ));
  box.focus();
}

/** Estado en palabras para la barra: lo que el cliente necesita saber. */
function statusOf(doc, response) {
  if (response?.acceptedAt || doc.status === 'accepted') return ['Aceptada', 'var(--income)'];
  if (response?.declinedAt) return ['Rechazada', 'var(--expense)'];
  if (doc.status === 'void') return ['Anulada', 'var(--body)'];
  if (doc.status === 'declined') return ['Rechazada', 'var(--expense)'];
  if (doc.type === 'invoice') {
    const t = totals(doc);
    if (t.total > 0 && t.paid >= t.total - 0.005) return ['Pagada', 'var(--income)'];
    if (doc.dueDate && doc.dueDate < todayISO()) return ['Vencida', 'var(--expense)'];
    return [t.paid > 0 ? 'Pago parcial' : 'Pendiente de pago', 'var(--usdt)'];
  }
  if (doc.type === 'receipt') return ['Pago recibido', 'var(--income)'];
  if (doc.validUntil && doc.validUntil < todayISO()) return ['Vencida', 'var(--bs)'];
  return ['Esperando tu respuesta', 'var(--blue)'];
}

// ── Firma ──

function signPad() {
  const canvas = el('canvas', { class: 'dc-pad', 'aria-label': 'Espacio para dibujar la firma' });
  let ink = false;
  let drawing = false;
  const ctx = canvas.getContext('2d');
  // Cambiar el tamaño del lienzo lo borra. En el móvil, abrir o cerrar el teclado
  // dispara `resize` sin cambiar el ancho: solo se rehace si cambia de verdad, y
  // lo dibujado se copia al lienzo nuevo.
  let width = 0;
  const pen = () => {
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 2.4;
    ctx.strokeStyle = '#16181b';
  };
  const fit = (keep = true) => {
    const r = canvas.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return;
    if (keep && Math.round(r.width) === width) return;
    width = Math.round(r.width);
    const ratio = Math.min(2, Math.max(1, devicePixelRatio || 1));
    const old = keep && ink && canvas.width ? Object.assign(document.createElement('canvas'), { width: canvas.width, height: canvas.height }) : null;
    old?.getContext('2d').drawImage(canvas, 0, 0);
    canvas.width = Math.round(r.width * ratio);
    canvas.height = Math.round(r.height * ratio);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (old) ctx.drawImage(old, 0, 0, canvas.width, canvas.height);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    pen();
    if (!old) ink = false;
  };
  const wipe = () => {
    width = 0;
    ink = false;
    fit(false);
  };
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  canvas.addEventListener('pointerdown', (e) => {
    if (canvas.width === 0) fit(false);
    drawing = true;
    canvas.setPointerCapture(e.pointerId);
    const pt = at(e);
    ctx.beginPath();
    ctx.moveTo(pt[0], pt[1]);
    ctx.lineTo(pt[0] + 0.01, pt[1] + 0.01);
    ctx.stroke();
    ink = true;
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!drawing) return;
    ctx.lineTo(...at(e));
    ctx.stroke();
    ink = true;
  });
  const end = () => { drawing = false; };
  canvas.addEventListener('pointerup', end);
  canvas.addEventListener('pointercancel', end);
  const onResize = () => {
    if (!canvas.isConnected) {
      removeEventListener('resize', onResize);
      return;
    }
    fit(true);
  };
  requestAnimationFrame(() => fit(false));
  addEventListener('resize', onResize);
  return {
    canvas,
    clear: wipe,
    resize: () => fit(true),
    hasInk: () => ink,
    /** Firma nítida hasta 2x (tope 1000 px de ancho), sin fondo para que pese poco. */
    image() {
      const r = canvas.getBoundingClientRect();
      const baseW = Math.max(1, r.width || canvas.width || 400);
      const baseH = Math.max(1, r.height || canvas.height || 180);
      const scale = Math.min(2, Math.max(1, devicePixelRatio || 1), 1000 / baseW);
      const out = Object.assign(document.createElement('canvas'), {
        width: Math.max(1, Math.round(baseW * scale)),
        height: Math.max(1, Math.round(baseH * scale)),
      });
      out.getContext('2d').drawImage(canvas, 0, 0, out.width, out.height);
      return out.toDataURL('image/png');
    },
  };
}

function signCard(doc) {
  const word = doc.type === 'proposal' ? 'propuesta' : 'cotización';
  let mode = 'typed';
  const name = el('input', { type: 'text', autocomplete: 'name', maxLength: 80, required: true, placeholder: 'Tu nombre y apellido', 'aria-label': 'Tu nombre completo' });
  const typed = el('div', { class: 'dc-typed', 'aria-hidden': 'true', text: 'Tu firma' });
  name.addEventListener('input', () => { typed.textContent = name.value.trim() || 'Tu firma'; });
  const pad = signPad();
  const padBox = el('div', { class: 'dc-padbox', hidden: true }, pad.canvas, el('button', { type: 'button', class: 'pill ghost sm', text: 'Borrar', onclick: () => pad.clear() }));
  const agree = el('input', { type: 'checkbox' });
  const msg = el('p', { class: 'ng-msg', role: 'status' });
  const say = (text, kind = '') => {
    msg.textContent = text;
    msg.dataset.kind = kind;
  };

  const accept = el('button', { type: 'submit', class: 'pill lg' }, icon('pen'), 'Aceptar y firmar');
  const declineToggle = el('button', { type: 'button', class: 'pill ghost', text: 'Rechazar', onclick: () => { declineBox.hidden = !declineBox.hidden; } });
  const form = el('form', { class: 'dc-sign-form' },
    el('div', { class: 'ng-field' }, el('span', { text: 'Cómo quieres firmar' }), seg([['typed', 'Escribir mi nombre'], ['drawn', 'Dibujar mi firma']], mode, (v) => {
      mode = v;
      typed.hidden = v !== 'typed';
      padBox.hidden = v !== 'drawn';
      if (v === 'drawn') requestAnimationFrame(() => pad.resize());
    }, 'Forma de firmar')),
    el('label', { class: 'ng-field' }, el('span', { text: 'Nombre completo' }), name),
    typed,
    padBox,
    el('label', { class: 'dc-agree' }, agree, el('span', { text: `He leído esta ${word} y la acepto con sus condiciones.` })),
    el('div', { class: 'dc-sign-actions' }, accept, declineToggle),
    msg,
  );
  const reason = el('textarea', { rows: 3, maxLength: 500, placeholder: 'Si quieres, cuéntanos por qué (opcional).', 'aria-label': 'Motivo del rechazo' });
  const declineBtn = el('button', {
    type: 'button',
    class: 'pill ghost danger',
    text: `Rechazar la ${word}`,
    onclick: async () => {
      accept.disabled = true;
      declineToggle.disabled = true;
      declineBtn.disabled = true;
      say('Enviando…');
      let res;
      try {
        res = await call('decline', { reason: reason.value });
      } catch {
        res = { ok: false, data: {} };
      }
      if (!res.ok) {
        accept.disabled = false;
        declineToggle.disabled = false;
        declineBtn.disabled = false;
        return say(res.data?.error || 'No se pudo enviar. Inténtalo de nuevo.', 'error');
      }
      const nowIso = new Date().toISOString();
      const next = {
        ...currentData,
        doc: { ...currentData.doc, status: res.data?.status || 'declined', updatedAt: res.data?.updatedAt || nowIso },
        response: res.data?.response || { acceptedAt: '', name: '', mode: '', declinedAt: nowIso, reason: reason.value.trim() },
      };
      toast('Gracias. Hemos avisado de tu respuesta.');
      applyAndScroll(next);
    },
  });
  const declineBox = el('div', { class: 'dc-decline', hidden: true },
    el('label', { class: 'ng-field' }, el('span', { text: 'Motivo' }), reason),
    declineBtn,
  );

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (name.value.trim().length < 2) return say('Escribe tu nombre completo.', 'error');
    if (mode === 'drawn' && !pad.hasInk()) return say('Dibuja tu firma en el recuadro.', 'error');
    if (!agree.checked) return say('Marca la casilla para aceptar.', 'error');
    const padImage = mode === 'drawn' ? pad.image() : undefined;
    accept.disabled = true;
    declineToggle.disabled = true;
    declineBtn.disabled = true;
    say('Firmando…');
    let res;
    try {
      res = await call('accept', { name: name.value.trim(), mode, agree: true, image: padImage });
    } catch {
      res = { ok: false, data: {} };
    }
    if (!res.ok) {
      accept.disabled = false;
      declineToggle.disabled = false;
      declineBtn.disabled = false;
      return say(res.data?.error || 'No se pudo firmar. Inténtalo de nuevo.', 'error');
    }
    const nowIso = new Date().toISOString();
    const next = {
      ...currentData,
      doc: { ...currentData.doc, status: res.data?.status || 'accepted', updatedAt: res.data?.updatedAt || nowIso },
      response: res.data?.response || { acceptedAt: nowIso, name: name.value.trim(), mode, declinedAt: '', reason: '' },
      drawn: res.data?.drawn ?? (mode === 'drawn' ? padImage : currentData.drawn),
    };
    toast('Firmado. Gracias.');
    applyAndScroll(next);
  });

  const section = el('section', { class: 'dc-sign no-print' },
    el('header', {}, el('h2', { text: `¿Te parece bien? Acepta la ${word}` }), el('p', { text: `Firma aquí y quedará registrado con la fecha y la hora. Validez hasta el ${dateText(doc.validUntil) || 'cierre del acuerdo'}.` })),
    form,
    declineBox,
  );
  isSignFormBusy = () =>
    section.isConnected &&
    (accept.disabled ||
      name.value.trim().length > 0 ||
      pad.hasInk() ||
      agree.checked ||
      !declineBox.hidden ||
      section.contains(document.activeElement));
  return section;
}

// ── La página ──

async function printSheet() {
  try {
    const imgs = [...document.querySelectorAll('.ng-sheet img')];
    for (const img of imgs) img.loading = 'eager';
    await Promise.race([
      Promise.all([
        document.fonts?.ready ?? Promise.resolve(),
        ...imgs.map((img) =>
          img.complete
            ? (typeof img.decode === 'function' ? img.decode().catch(() => {}) : Promise.resolve())
            : new Promise((resolve) => {
                img.addEventListener('load', resolve, { once: true });
                img.addEventListener('error', resolve, { once: true });
              }),
        ),
      ]),
      new Promise((resolve) => setTimeout(resolve, 1800)),
    ]);
  } catch {
    // Imprimir igualmente aunque una imagen tarde.
  }
  window.print();
}

function stateKey(data) {
  if (!data) return '';
  const r = data.response || {};
  return [
    data.doc?.status || '',
    data.doc?.updatedAt || '',
    r.acceptedAt || '',
    r.declinedAt || '',
    r.reason || '',
    data.drawn ? '1' : '0',
  ].join('|');
}

function applyAndScroll(next) {
  render(next);
  requestAnimationFrame(() => {
    document.querySelector('.sh-accept')?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  });
}

const EXTRA_FONTS = {
  dm: 'https://fonts.googleapis.com/css2?family=DM+Sans:wght@400;500;700&display=swap',
  mono: 'https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&display=swap',
};
const loadedFonts = new Set();
function ensureDocFont(fontKey) {
  const href = EXTRA_FONTS[fontKey];
  if (!href || loadedFonts.has(fontKey)) return;
  loadedFonts.add(fontKey);
  document.head.appendChild(el('link', { rel: 'stylesheet', href }));
}

function render(payload) {
  currentData = payload;
  const { doc, business = {}, response = {}, drawn = null } = payload;
  ensureDocFont(doc?.style?.font);
  isSignFormBusy = () => false;
  const title = `${DOC_TITLE[doc.type] || 'Documento'} ${doc.number || ''}`.trim();
  document.title = [doc.type === 'proposal' && doc.title ? doc.title : title, business.name].filter(Boolean).join(' · ');
  const [statusText, statusColor] = statusOf(doc, response);
  // Una factura anulada no se cobra, y lo anulado o rechazado ya no se firma.
  const closed = doc.status === 'void' || doc.status === 'declined';
  const link = doc.type === 'invoice' && !closed && totals(doc).due > 0.004 ? safeLink(doc.payment?.link) : '';
  const signable = (doc.type === 'quote' || doc.type === 'proposal') && !closed && !response.acceptedAt && !response.declinedAt && doc.status !== 'accepted' && !(doc.validUntil && doc.validUntil < todayISO());

  const brand = el('span', { class: 'ng-gchip dc-brand' },
    business.logo && el('img', { src: business.logo, alt: '', decoding: 'async' }),
    el('span', { text: business.name || 'Documento' }),
  );
  const bar = el('header', { class: 'ng-ebar dc-bar no-print' },
    el('div', { class: 'dc-bar-inner' },
      el('div', { class: 'ng-ebar-side' }, brand, el('span', { class: 'ng-gchip dc-docnum', text: title }), el('span', { class: 'ng-tag', style: { '--c': statusColor }, text: statusText })),
      el('div', { class: 'ng-ebar-side is-end' },
        el('button', { type: 'button', class: 'ng-gbtn is-wide', onclick: printSheet }, icon('printer'), el('span', { text: 'Imprimir o PDF' })),
        link && el('a', { class: 'pill', href: link, target: '_blank', rel: 'noopener' }, icon('dollar'), 'Pagar en línea'),
      ),
    ),
  );

  const bizName = (business.name || '').trim();
  const footLabel = bizName && !bizName.toLowerCase().includes('schwarck studio')
    ? `Documento enviado por ${bizName} con Schwarck Studio.`
    : 'Documento enviado con Schwarck Studio.';
  app.replaceChildren(el('div', { class: 'ng-canvas dc-canvas' },
    el('div', { class: 'ng-sky', 'aria-hidden': 'true' }, el('i'), el('i'), el('i')),
    bar,
    el('div', { class: 'ng-stage' }, el('div', { class: 'ng-sheet-wrap' }, renderSheet(doc, { logo: business.logo, response, drawnSrc: drawn || '' }))),
    signable && signCard(doc),
    el('p', { class: 'dc-foot no-print', text: footLabel }),
  ));
  scheduleRefresh();
}

async function refreshSilent() {
  if (polling || sample || !currentData || document.visibilityState !== 'visible' || isSignFormBusy()) return;
  polling = true;
  try {
    const { ok, status, data } = await call('', {}, { silent: true });
    if (ok && data?.doc && stateKey(data) !== stateKey(currentData)) {
      render(data);
    } else if (status === 410 && data?.error) {
      stopRefresh();
      gone(data.error);
    }
  } catch {
    // Error puntual de red: se mantiene la vista actual.
  } finally {
    polling = false;
  }
}

function stopRefresh() {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = 0;
  }
}

function scheduleRefresh() {
  stopRefresh();
  if (!currentData || sample) return;
  const st = currentData.doc?.status;
  if (st === 'void' || st === 'paid') return;
  pollTimer = setInterval(refreshSilent, 25_000);
}

async function load() {
  if (sample) {
    const { ejemplo } = await import('./documento-ejemplos.js');
    // El panel pide el ejemplo con su propio tema.
    const tema = new URLSearchParams(location.search).get('tema');
    if (tema === 'dark' || tema === 'light') document.documentElement.dataset.theme = tema;
    const data = ejemplo(sample);
    if (data) render(data);
    else gone('Ese ejemplo no existe.');
    return;
  }
  if (!/^[A-Za-z0-9_-]{32}$/.test(token)) {
    gone('La dirección está incompleta. Copia el enlace entero desde el mensaje que recibiste.');
    return;
  }
  let res;
  try {
    res = await call();
  } catch {
    gone('No se pudo conectar. Revisa tu conexión y recarga la página.');
    return;
  }
  const { ok, status, data } = res;
  if (status === 401 && data.needsPassword) {
    gate(data.error || '');
    return;
  }
  if (!ok) {
    gone(data.error || 'Pide un enlace nuevo a quien te lo envió.');
    return;
  }
  render(data);
}

document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') refreshSilent();
});
addEventListener('hashchange', () => location.reload());
load();
