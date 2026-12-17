// Página /portal/ (Schwarck Studio · Mi proyecto):
// - Selector «Vista cliente» / «Vista estudio» en el teléfono del hero.
// - Galería de pantallas.
// - Carga en vivo de /api/portal-app/version para botón APK, Google Play, SHA-256 y novedades.

import { initStrips } from './strip.js';

const modes = [...document.querySelectorAll('[data-pp-mode]')];
const views = [...document.querySelectorAll('[data-pp-view]')];
const frameLabel = document.querySelector('[data-pp-label]');
const frameMeta = document.querySelector('[data-pp-meta]');
let currentVersion = '1.2.1';

function setPreviewMode(mode) {
  for (const b of modes) {
    const on = b.dataset.ppMode === mode;
    b.classList.toggle('is-on', on);
    b.setAttribute('aria-pressed', String(on));
  }
  for (const v of views) {
    const on = v.dataset.ppView === mode;
    v.classList.toggle('is-on', on);
    v.setAttribute('aria-hidden', String(!on));
  }
  if (frameLabel) {
    frameLabel.textContent = mode === 'studio' ? 'studio / negocio.app' : 'studio / mi-proyecto.app';
  }
  if (frameMeta) {
    frameMeta.textContent = mode === 'studio' ? `modo estudio · v${currentVersion}` : `android · v${currentVersion}`;
  }
}

initStrips();

for (const b of modes) {
  b.addEventListener('click', () => setPreviewMode(b.dataset.ppMode));
}

function fmtMb(bytes) {
  const n = Number(bytes);
  if (!Number.isFinite(n) || n <= 0) return '';
  return `${(n / 1048576).toFixed(1).replace('.', ',')} MB`;
}

function applyRelease(rel) {
  if (!rel || typeof rel !== 'object') return;
  const ver = String(rel.versionName || '').trim() || '1.2.1';
  const code = Number(rel.versionCode) || 4;
  const size = fmtMb(rel.sizeBytes);
  currentVersion = ver;

  for (const el of document.querySelectorAll('[data-pa-badge]')) {
    el.textContent = `v${ver}`;
  }
  for (const el of document.querySelectorAll('[data-pa-ver]')) {
    el.textContent = `Versión ${ver}`;
  }
  const info = document.querySelector('[data-pa-info]');
  if (info) {
    info.textContent = ['android 7.0+', `build ${code}`, size].filter(Boolean).join(' · ');
  }
  if (frameMeta) {
    const activeStudio = modes.some((b) => b.dataset.ppMode === 'studio' && b.classList.contains('is-on'));
    frameMeta.textContent = activeStudio ? `modo estudio · v${ver}` : `android · v${ver}`;
  }

  const playLink = document.querySelector('[data-pa-play]');
  if (playLink && typeof rel.playUrl === 'string' && rel.playUrl.startsWith('https://')) {
    playLink.href = rel.playUrl;
  }

  const apkLink = document.querySelector('[data-pa-apk]');
  const apkLabel = document.querySelector('[data-pa-apk-label]');
  if (apkLink && apkLabel) {
    if (typeof rel.apkUrl === 'string' && rel.apkUrl.startsWith('https://')) {
      apkLink.href = rel.apkUrl;
      apkLink.target = '_blank';
      apkLink.rel = 'noopener';
      apkLabel.textContent = size ? `Descargar APK (${size})` : `Descargar APK v${ver}`;
    } else {
      apkLink.href = `mailto:soporte@schwarckdev.com?subject=${encodeURIComponent(`Descargar APK Schwarck Mi proyecto v${ver}`)}`;
      apkLink.removeAttribute('target');
      apkLink.removeAttribute('rel');
      apkLabel.textContent = 'Pedir enlace APK directo';
    }
  }

  const sha = String(rel.sha256 || '').trim().toLowerCase();
  const shaBox = document.querySelector('[data-pa-sha-box]');
  const shaEl = document.querySelector('[data-pa-sha]');
  const shaCopy = document.querySelector('[data-pa-sha-copy]');
  if (shaBox && shaEl && /^[a-f0-9]{64}$/.test(sha)) {
    shaEl.textContent = sha;
    shaBox.hidden = false;
    if (shaCopy && !shaCopy.dataset.bound) {
      shaCopy.dataset.bound = '1';
      shaCopy.addEventListener('click', async () => {
        try {
          await navigator.clipboard.writeText(shaEl.textContent);
          shaCopy.textContent = 'copiado';
          setTimeout(() => { shaCopy.textContent = 'copiar'; }, 2000);
        } catch {
          shaCopy.textContent = 'error';
          setTimeout(() => { shaCopy.textContent = 'copiar'; }, 2000);
        }
      });
    }
  }

  const notesEl = document.querySelector('[data-pa-notes]');
  if (notesEl && Array.isArray(rel.notes) && rel.notes.length > 0) {
    notesEl.replaceChildren(
      ...rel.notes.map((line) => Object.assign(document.createElement('li'), { textContent: String(line) })),
    );
  }
}

fetch('/api/portal-app/version')
  .then((res) => (res.ok ? res.json() : null))
  .then(applyRelease)
  .catch(() => {
    // Sin conexión o en vista previa estática se mantienen los textos del HTML.
  });
