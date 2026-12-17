// Estudio de gráficos: dónde se guardan los diseños y de dónde salen las imágenes.
//
// Los diseños y lo que subes viven en este navegador (IndexedDB, base «graficos»).
// Las capturas y los iconos de cada app vienen del sitio (contenido.js › urlOf).

import { urlOf } from './contenido.js';
import { newId } from './plantillas.js';

let opening = null;
function db() {
  opening ||= new Promise((done, fail) => {
    const req = indexedDB.open('graficos', 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('designs', { keyPath: 'id' });
      req.result.createObjectStore('images', { keyPath: 'id' });
    };
    req.onsuccess = () => done(req.result);
    req.onerror = () => fail(req.error);
  });
  return opening;
}
async function tx(store, mode, work) {
  const base = await db();
  return new Promise((done, fail) => {
    const t = base.transaction(store, mode);
    const req = work(t.objectStore(store));
    t.oncomplete = () => done(req?.result);
    t.onerror = () => fail(t.error);
  });
}

export const listDesigns = async () => (await tx('designs', 'readonly', (s) => s.getAll())).sort((a, b) => b.updatedAt - a.updatedAt);
export const getDesign = (id) => tx('designs', 'readonly', (s) => s.get(id));
export const saveDesign = (design) => tx('designs', 'readwrite', (s) => s.put({ ...design, updatedAt: Date.now() }));
export const deleteDesign = (id) => tx('designs', 'readwrite', (s) => s.delete(id));

/** Guarda una imagen del equipo, ya reducida si es enorme. Devuelve su ficha. */
export async function addUpload(file) {
  const bmp = await createImageBitmap(file);
  const max = 2600;
  const k = Math.min(1, max / Math.max(bmp.width, bmp.height));
  let blob = file;
  if (k < 1) {
    const c = new OffscreenCanvas(Math.round(bmp.width * k), Math.round(bmp.height * k));
    c.getContext('2d').drawImage(bmp, 0, 0, c.width, c.height);
    blob = await c.convertToBlob({ type: 'image/webp', quality: 0.92 });
  }
  const item = { id: `up:${newId()}`, name: file.name || 'Imagen', blob, w: Math.round(bmp.width * k), h: Math.round(bmp.height * k), at: Date.now() };
  bmp.close();
  await tx('images', 'readwrite', (s) => s.put(item));
  return item;
}
export const listUploads = async () => (await tx('images', 'readonly', (s) => s.getAll())).sort((a, b) => b.at - a.at);
export const deleteUpload = (id) => tx('images', 'readwrite', (s) => s.delete(id));

/** Una app sin icono todavía: su inicial sobre su color, como en el panel. */
function letterTile(app) {
  if (!app) return null;
  const c = Object.assign(document.createElement('canvas'), { width: 512, height: 512 });
  const ctx = c.getContext('2d');
  ctx.fillStyle = app.color || '#00b8d4';
  ctx.fillRect(0, 0, 512, 512);
  ctx.fillStyle = '#ffffff';
  ctx.font = "600 260px 'Inter', sans-serif";
  ctx.textAlign = 'center';
  ctx.fillText((app.name || '·')[0].toUpperCase(), 256, 348);
  return c;
}

/**
 * Las imágenes que pide el lienzo. `image(id)` da la imagen o null y, si falta, la
 * empieza a traer; al llegar avisa a quien esté mirando para que repinte.
 */
export function createImages(apps) {
  const ready = new Map();
  const loading = new Map();
  const watchers = new Set();
  const tell = () => watchers.forEach((fn) => fn());

  async function fetchImage(id) {
    if (id.startsWith('up:')) {
      const item = await tx('images', 'readonly', (s) => s.get(id));
      return item ? createImageBitmap(item.blob) : null;
    }
    const url = urlOf(id, apps);
    if (!url) return id.startsWith('icon:') ? letterTile(apps.find((a) => a.id === id.slice(5))) : null;
    // onload y no decode(): en una pestaña que no está a la vista, decode() puede no acabar.
    return new Promise((done, fail) => {
      const img = new Image();
      img.onload = () => done(img);
      img.onerror = fail;
      img.src = url;
    });
  }
  function load(id) {
    if (!id) return Promise.resolve(null);
    if (!loading.has(id)) {
      loading.set(id, fetchImage(id).catch(() => null).then((img) => {
        ready.set(id, img);
        tell();
        return img;
      }));
    }
    return loading.get(id);
  }
  return {
    image(id) {
      if (!id) return null;
      if (!ready.has(id)) load(id);
      return ready.get(id) || null;
    },
    load,
    loadAll: (ids) => Promise.all(ids.map(load)),
    watch(fn) {
      watchers.add(fn);
      return () => watchers.delete(fn);
    },
  };
}
