// Panel: la sesión y los datos, una vez para todas las secciones. Al entrar se
// carga todo de golpe, así pasar de Inicio a Apps no vuelve a esperar a nadie.
// Habla con /api/admin/*; la sesión va en una cookie que este código no puede leer.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { toast } from '@heroui/react';
import { mergeApps } from '../../apps-data.js';

const Ctx = createContext(null);
export const usePanel = () => useContext(Ctx);

export class ApiError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function call(path, { method = 'GET', body, blob } = {}) {
  let res;
  try {
    res = await fetch(`/api/admin${path}`, {
      method,
      headers: body ? { 'content-type': 'application/json' } : blob ? { 'content-type': blob.type } : undefined,
      body: body ? JSON.stringify(body) : blob,
      credentials: 'same-origin',
    });
  } catch {
    throw new ApiError(0, 'No se pudo conectar. Revisa tu conexión.');
  }
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, data.error || 'No se pudo completar.');
  return data;
}

const EMPTY = { saved: [], entries: [], reviews: [], download: null, apk: null, play: {}, photo: null };

export function PanelProvider({ children }) {
  // loading | setup | login | ready | error
  const [phase, setPhase] = useState('loading');
  const [why, setWhy] = useState('');
  const [data, setData] = useState(EMPTY);
  const playQueue = useRef(Promise.resolve());

  const load = useCallback(async () => {
    const [log, revs, download, apk, play, perfil, apps] = await Promise.all([
      call('/changelog'), call('/reviews'), call('/download'), call('/portal-app'), call('/apps/play'), call('/perfil'), call('/apps'),
    ]);
    setData({ saved: apps.apps, entries: log.entries, reviews: revs.reviews, download, apk, play: play.play, photo: perfil.photo });
    setPhase('ready');
  }, []);

  const start = useCallback(async () => {
    setPhase('loading');
    try {
      const s = await call('/session');
      if (!s.configured || !s.storage) {
        setWhy(s.configured ? 'almacen' : 'clave');
        setPhase('setup');
      } else if (s.authed) await load();
      else setPhase('login');
    } catch (err) {
      setWhy(err.message);
      setPhase(err.status === 401 ? 'login' : 'error');
    }
  }, [load]);

  useEffect(() => void start(), [start]);

  const apps = useMemo(() => mergeApps(data.saved), [data.saved]);

  const value = useMemo(() => {
    /** Ejecuta un cambio; si la sesión caducó, vuelve a pedir la contraseña. Devuelve true si salió bien. */
    const run = async (work, ok) => {
      try {
        await work();
        if (ok) toast.success(ok);
        return true;
      } catch (err) {
        if (err.status === 401) setPhase('login');
        toast.danger(err.message);
        return false;
      }
    };
    const patch = (p) => setData((d) => ({ ...d, ...(typeof p === 'function' ? p(d) : p) }));
    return {
      phase,
      why,
      ...data,
      apps,
      retry: start,
      async login(password) {
        await call('/login', { method: 'POST', body: { password } });
        await load();
      },
      async logout() {
        await call('/logout', { method: 'POST' }).catch(() => {});
        setData(EMPTY);
        setPhase('login');
      },
      saveEntries: (entries, ok = 'Novedades guardadas') => run(async () => {
        const res = await call('/changelog', { method: 'PUT', body: { entries } });
        patch({ entries: res.entries });
      }, ok),
      setReview: (id, status) => run(async () => {
        await call(`/reviews/${id}`, { method: 'POST', body: { status } });
        patch((d) => ({ reviews: d.reviews.map((r) => (r.id === id ? { ...r, status } : r)) }));
      }, status === 'approved' ? 'Reseña aprobada: ya sale en la página' : 'Reseña rechazada'),
      deleteReview: (id) => run(async () => {
        await call(`/reviews/${id}`, { method: 'DELETE' });
        patch((d) => ({ reviews: d.reviews.filter((r) => r.id !== id) }));
      }, 'Reseña eliminada'),
      saveDownload: (download) => run(async () => patch({ download: await call('/download', { method: 'PUT', body: download }) }), 'Guardado: la página lo enseña en un minuto'),
      saveApk: (apk) => run(async () => patch({ apk: await call('/portal-app', { method: 'PUT', body: apk }) }), 'Versión publicada: la app la verá en un minuto'),
      // Cada paso se ve al momento y se guarda en orden, sin esperar al anterior.
      savePlay(app, steps) {
        patch((d) => ({ play: { ...d.play, [app]: steps } }));
        playQueue.current = playQueue.current.then(() => run(() => call('/apps/play', { method: 'PUT', body: { app, steps } })));
      },
      /** Guarda los datos de una app (nueva o no) y, si se da, su icono. */
      saveApp: (id, fields, icon, ok = 'Datos guardados') => run(async () => {
        let res = await call(`/apps/app/${id}`, { method: 'PUT', body: fields });
        if (icon) res = await call(`/apps/app/${id}/icono`, { method: 'PUT', blob: icon });
        patch({ saved: res.apps });
      }, ok),
      removeApp: (id) => run(async () => patch({ saved: (await call(`/apps/app/${id}`, { method: 'DELETE' })).apps }), 'App quitada del panel'),
      savePhoto: (blob) => run(async () => patch({ photo: (await call('/perfil/foto', { method: 'PUT', blob })).photo }), 'Foto lista: la portada la enseña en cinco minutos'),
      deletePhoto: () => run(async () => {
        await call('/perfil/foto', { method: 'DELETE' });
        patch({ photo: null });
      }, 'Foto quitada'),
    };
  }, [phase, why, data, apps, start, load]);

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Abre una imagen del equipo, la reduce y la devuelve en WebP (o JPG si el navegador no sabe). */
export async function shrinkImage(file, { side = 1400, square = false, max = 2_000_000 } = {}) {
  if (!/^image\//.test(file.type)) throw new Error('Eso no es una imagen.');
  const bmp = await createImageBitmap(file).catch(() => {
    throw new Error('No se pudo leer esa imagen. Prueba con un JPG o un PNG.');
  });
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  if (square) {
    const s = Math.min(bmp.width, bmp.height);
    canvas.width = canvas.height = Math.min(side, s);
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bmp, (bmp.width - s) / 2, (bmp.height - s) / 2, s, s, 0, 0, canvas.width, canvas.height);
  } else {
    const k = Math.min(1, side / Math.max(bmp.width, bmp.height));
    canvas.width = Math.round(bmp.width * k);
    canvas.height = Math.round(bmp.height * k);
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bmp, 0, 0, canvas.width, canvas.height);
  }
  bmp.close();
  const encode = (type, q) => new Promise((done) => canvas.toBlob(done, type, q));
  let blob = await encode('image/webp', 0.88);
  if (blob?.type !== 'image/webp') blob = await encode('image/jpeg', 0.88);
  if (blob && blob.size > max) blob = await encode('image/jpeg', 0.7);
  if (!blob || blob.size > max) throw new Error('La imagen pesa demasiado. Prueba con otra.');
  return blob;
}
