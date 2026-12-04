// Portal nuevo · los datos. Son los del portal de siempre: src/portal/data.js habla
// con Supabase (o con la demostración, ?demo) y src/portal/state.js guarda lo que
// se ve y deriva la cronología, lo pendiente y los permisos. Aquí solo se arranca
// todo y se avisa a React para repintar.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { FONTS, applyBrand } from '../../portal/brand.js';
import { createBackend } from '../../portal/data.js';
import { app, collectPaths, signPaths, upsertLocal, urlOf } from '../../portal/state.js';

function contrastOn(hex) {
  const raw = String(hex || '').replace('#', '').trim();
  const full = raw.length === 3 ? raw.split('').map((c) => c + c).join('') : raw;
  if (full.length !== 6) return '#ffffff';
  const r = parseInt(full.slice(0, 2), 16) / 255;
  const g = parseInt(full.slice(2, 4), 16) / 255;
  const b = parseInt(full.slice(4, 6), 16) / 255;
  if ([r, g, b].some(Number.isNaN)) return '#ffffff';
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.62 ? '#0b0b0c' : '#ffffff';
}

const DEFAULT_FONT = "'One UI Sans', 'Inter', system-ui, -apple-system, 'Segoe UI', sans-serif";

/** Aplica la identidad del portal (color, contraste, tipografía, tema y título) sobre HeroUI. */
export function applyPortalBrand(client, { coverSrc, forceTheme = false } = {}) {
  if (!client) return;
  const root = document.documentElement;
  const cover = coverSrc !== undefined ? coverSrc : urlOf(client?.brand?.cover);
  const b = applyBrand(root, client, cover);
  const accent = client?.accent || '#00b8d4';
  root.style.setProperty('--accent', accent);
  root.style.setProperty('--accent-foreground', contrastOn(accent));
  root.style.setProperty('--focus', accent);
  const family = FONTS[b.font]?.[0];
  if (family && b.font !== 'inter') {
    root.style.setProperty('--font-sans', `'${family}', ${DEFAULT_FONT}`);
  } else {
    root.style.setProperty('--font-sans', DEFAULT_FONT);
  }
  document.title = b.app_name || (client?.name ? `${client.name} · Schwarck` : 'Mi proyecto · Schwarck');

  // En /cliente-nuevo/ HeroUI guarda la elección del usuario en heroui-theme.
  let chosen = null;
  try {
    chosen = localStorage.getItem('heroui-theme');
  } catch {
    // sin almacenamiento
  }
  if (forceTheme || !chosen || chosen === 'system') {
    const resolved =
      b.theme === 'light' || b.theme === 'dark'
        ? b.theme
        : matchMedia('(prefers-color-scheme: dark)').matches
          ? 'dark'
          : 'light';
    root.setAttribute('data-theme', resolved);
    root.classList.remove('light', 'dark');
    root.classList.add(resolved);
  }
}

let version = 0;
const listeners = new Set();
export const refresh = () => {
  version += 1;
  for (const l of listeners) l();
};
const subscribe = (fn) => {
  listeners.add(fn);
  return () => listeners.delete(fn);
};

/** El estado del portal (app) y un número que sube con cada cambio. */
export function usePortal() {
  const v = useSyncExternalStore(subscribe, () => version);
  return [app, v];
}

const remember = (key, value) => {
  try {
    if (value === undefined) return localStorage.getItem(key);
    localStorage.setItem(key, value);
  } catch {
    return null;
  }
  return value;
};

async function loadData() {
  const data = await app.backend.load(app.client.id);
  app.data = data;
  app.client = { ...app.client, ...data.client };
  if (!app.studio) app.member = { ...app.member, ...(data.members.find((m) => m.user_id === app.user.id) || {}) };
  await signPaths(collectPaths(data));
  applyPortalBrand(app.client);
}

export async function openPortal(p) {
  app.unwatch?.();
  app.client = p.client;
  app.member = p.member;
  remember('portal:client', p.client.id);
  await loadData();
  let timer = 0;
  app.unwatch =
    app.backend.watch?.(
      app.client.id,
      (table) => {
        if (table === 'any') return;
        clearTimeout(timer);
        timer = setTimeout(() => loadData().then(refresh).catch(() => {}), 450);
      },
      { studio: app.studio },
    ) || null;
  refresh();
}

/**
 * Arranque: el backend (Supabase o la demostración), quién entra y sus portales.
 * Fases: booting, login, empty, ready, error.
 */
export function useBoot() {
  const [phase, setPhase] = useState('booting');
  const [message, setMessage] = useState('');

  const start = async () => {
    setPhase('booting');
    try {
      app.backend ||= await createBackend();
      app.user = await app.backend.user();
      if (!app.user) return setPhase('login');
      app.studio = app.backend.isAdmin(app.user);
      app.portals = await app.backend.portals(app.user);
      if (!app.portals.length) {
        setMessage(app.studio ? 'Todavía no hay portales. Créalos desde Negocio › Portal de clientes.' : 'Tu cuenta todavía no tiene un proyecto asignado. Escríbele a Schwarck.');
        return setPhase('empty');
      }
      const wanted = new URLSearchParams(location.search).get('p') || remember('portal:client');
      const pick = app.portals.find((x) => x.client.id === wanted) || app.portals.find((x) => !x.client.archived) || app.portals[0];
      await openPortal(pick);
      setPhase('ready');
    } catch (err) {
      setMessage(err.message || 'No se pudo cargar la app. Revisa tu conexión y recarga.');
      setPhase('error');
    }
  };

  useEffect(() => {
    start();
    // El cambio de pestaña o de sesión en otro sitio vuelve a arrancar.
  }, []);

  // Vista previa en vivo desde Negocio › Portal de clientes › Identidad (?demo&preview).
  useEffect(() => {
    if (!new URLSearchParams(location.search).has('preview')) return undefined;
    const onMessage = (e) => {
      if (e.origin !== location.origin || e.data?.type !== 'portal:preview' || !e.data.client) return;
      app.client = { ...(app.client || {}), ...e.data.client };
      if (e.data.logoSrc && app.client.logo_url) app.urls[app.client.logo_url] = e.data.logoSrc;
      if (e.data.coverSrc && app.client.brand?.cover) app.urls[app.client.brand.cover] = e.data.coverSrc;
      applyPortalBrand(app.client, { coverSrc: e.data.coverSrc, forceTheme: true });
      refresh();
    };
    addEventListener('message', onMessage);
    if (window.parent !== window) {
      window.parent.postMessage({ type: 'portal:preview-ready' }, location.origin);
    }
    return () => removeEventListener('message', onMessage);
  }, []);

  const signIn = async (email, password) => {
    await app.backend.signIn(email, password);
    await start();
  };
  const signOut = async () => {
    app.unwatch?.();
    await app.backend.signOut();
    location.reload();
  };
  return { phase, message, signIn, signOut, demo: app.backend?.mode === 'demo' };
}

/** Guarda una fila (alta o cambio) y la pone en los datos locales al momento. */
export async function save(table, row) {
  const saved = await app.backend.save(table, row);
  upsertLocal(table, saved);
  refresh();
  return saved;
}

/** Las rutas que se abren encima de la pantalla en la que se estaba (como hojas). */
export const OVERLAYS = new Set(['hilo', 'chat', 'enviar', 'buscar', 'novedades', 'valorar', 'revisar', 'todos']);

export function useRoute() {
  const read = () => location.hash.replace(/^#\/?/, '').split('?')[0].split('/').map(decodeURIComponent);
  const [parts, setParts] = useState(read);
  useEffect(() => {
    // La pantalla que queda debajo de las hojas: abrir una hoja o volver de ella a esa
    // misma pantalla no la mueve; ir a otra sí empieza arriba.
    let base = OVERLAYS.has(read()[0]) ? null : read().join('/');
    let fromSheet = OVERLAYS.has(read()[0]);
    const on = () => {
      const next = read();
      setParts(next);
      if (OVERLAYS.has(next[0])) {
        fromSheet = true;
        return;
      }
      const key = next.join('/');
      // Al cerrarse, la hoja devuelve el desplazamiento que había: subir después de eso.
      if (key !== base) {
        if (fromSheet) setTimeout(() => window.scrollTo({ top: 0 }), 80);
        else window.scrollTo({ top: 0 });
      }
      base = key;
      fromSheet = false;
    };
    addEventListener('hashchange', on);
    return () => removeEventListener('hashchange', on);
  }, []);
  return parts;
}

export const go = (hash) => {
  location.hash = hash;
};

/** Marca como visto todo lo que había (el punto de la campana y la insignia del icono). */
export async function markSeen() {
  app.member = { ...app.member, last_seen_at: new Date().toISOString() };
  refresh();
  navigator.clearAppBadge?.().catch(() => {});
  await app.backend.markSeen(app.client.id).catch(() => {});
}
