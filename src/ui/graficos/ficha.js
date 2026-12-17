// Estudio de gráficos: las imágenes de la ficha de cada app, guardadas en el panel.
// Cada app tiene hasta 8 capturas (shot-1 … shot-8) y su gráfico de funciones (feature).
import { mergeApps, playOf } from '../../apps-data.js';

async function call(path, init = {}) {
  let res;
  try {
    res = await fetch(`/api/admin${path}`, { credentials: 'same-origin', ...init });
  } catch {
    throw new Error('No se pudo conectar. Revisa tu conexión.');
  }
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(res.status === 401 ? 'Inicia sesión en el panel para guardar en la ficha.' : data.error || 'No se pudo completar.'), { status: res.status });
  return data;
}

/** Las apps del panel (con las creadas por ti) y si hay sesión abierta. */
export async function loadApps() {
  try {
    return { apps: mergeApps((await call('/apps')).apps), authed: true };
  } catch {
    return { apps: mergeApps(), authed: false };
  }
}

export const mediaUrl = (app, slot, meta) => `/api/admin/apps/media/${app}/${slot}?v=${encodeURIComponent(meta?.updatedAt || '')}`;
export const loadMedia = async (app) => (await call(`/apps/media/${app}`)).media;
export const removeMedia = async (app, slot) => (await call(`/apps/media/${app}/${slot}`, { method: 'DELETE' })).media;
export const putMedia = async (app, slot, blob) => (await call(`/apps/media/${app}/${slot}`, { method: 'PUT', headers: { 'content-type': blob.type }, body: blob })).media;

/** Deja el paso de la ficha como listo, sin tocar los demás. */
async function markStep(app, step) {
  const { play } = await call('/apps/play');
  const steps = playOf(app, play[app]);
  if (steps[step] === 'done') return;
  await call('/apps/play', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ app, steps: { ...steps, [step]: 'done' } }) });
}

/**
 * Pone estas imágenes en la ficha: las capturas sustituyen a todas las que hubiera y
 * el gráfico, al anterior. `onStep(hechas, total)` para la barra de progreso. Devuelve
 * cómo queda la ficha con lo que se acaba de subir (el listado del servidor tarda).
 */
export async function assign(app, kind, blobs, onStep) {
  let media = await loadMedia(app);
  if (kind === 'feature') {
    media = { ...media, ...(await putMedia(app, 'feature', blobs[0])) };
    onStep?.(1, 1);
    await markStep(app, 'grafico');
    return media;
  }
  for (const [i, blob] of blobs.entries()) {
    media = { ...media, ...(await putMedia(app, `shot-${i + 1}`, blob)) };
    onStep?.(i + 1, blobs.length);
  }
  for (let i = blobs.length + 1; i <= 8; i++) {
    if (!media[`shot-${i}`]) continue;
    await removeMedia(app, `shot-${i}`);
    delete media[`shot-${i}`];
  }
  if (blobs.length >= 2) await markStep(app, 'capturas');
  return media;
}

/** Pone en la ficha las imágenes que ya vienen hechas con la app (apps-data.js › ready). */
export async function assignReady(app) {
  const blobs = await Promise.all([app.ready.feature, ...app.ready.shots].map(async (url) => {
    const res = await fetch(url);
    if (!res.ok) throw new Error('No se pudo leer una de las imágenes.');
    return res.blob();
  }));
  const first = await assign(app.id, 'feature', blobs.slice(0, 1));
  return { ...first, ...(await assign(app.id, 'shots', blobs.slice(1))) };
}
