// Estudio de gráficos: el dibujo.
//
// Un diseño tiene páginas; cada página, un fondo y una lista de piezas (textos,
// teléfonos, iconos, fichas, formas y adornos) con su sitio, su tamaño y su giro.
// `renderPage` pinta una página en un lienzo 2D, y es lo único que dibuja: el
// editor, las miniaturas y el archivo que se descarga salen de aquí, así que lo
// que se ve es exactamente lo que se exporta.
//
// Las piezas guardan su centro (x, y) y su tamaño (w, h) en píxeles del formato.
// Los adornos y las formas están en adornos.js.

import { paintDeco, paintShape } from './adornos.js';
import { FORMATS, SHOT_RATIO, backgroundOf, clamp, fontOf, lineGradient, paletteOf, luminance, rgba, rr, turn, weightOf } from './base.js';

export * from './base.js';
export { DECOS } from './adornos.js';

export const formatOf = (id) => FORMATS.find((f) => f.id === id) || FORMATS[0];

const asked = new Map();
/** Trae las letras que usa el lienzo. Se resuelve cuando ya se puede dibujar con ellas. */
export function loadFonts(ids) {
  return Promise.all([...new Set(ids)].map((id) => {
    if (!asked.has(id)) {
      const f = fontOf(id);
      asked.set(id, new Promise((done) => {
        const link = document.createElement('link');
        link.rel = 'stylesheet';
        link.href = `https://fonts.googleapis.com/css2?family=${f.g}&display=block`;
        link.onload = () => Promise.all(f.weights.map((w) => document.fonts.load(`${w} 64px ${f.css}`, 'Aáñ¿1'))).then(done, done);
        link.onerror = done;
        document.head.append(link);
      }));
    }
    return asked.get(id);
  }));
}

function cover(ctx, img, x, y, w, h, fy = 0.5, zoom = 1, fx = 0.5) {
  const iw = img.naturalWidth || img.width;
  const ih = img.naturalHeight || img.height;
  const s = Math.max(w / iw, h / ih) * Math.max(1, zoom);
  const sw = w / s;
  const sh = h / s;
  ctx.drawImage(img, (iw - sw) * clamp(fx, 0, 1), (ih - sh) * clamp(fy, 0, 1), sw, sh, x, y, w, h);
}

// ── Fondo ──

let grainTile = null;
function grain() {
  if (grainTile) return grainTile;
  grainTile = document.createElement('canvas');
  grainTile.width = grainTile.height = 160;
  const g = grainTile.getContext('2d');
  const data = g.createImageData(160, 160);
  // Siempre el mismo grano: la miniatura y lo exportado tienen que coincidir.
  let seed = 7;
  for (let i = 0; i < data.data.length; i += 4) {
    seed = (seed * 16807) % 2147483647;
    data.data[i] = data.data[i + 1] = data.data[i + 2] = seed % 255;
    data.data[i + 3] = 255;
  }
  g.putImageData(data, 0, 0);
  return grainTile;
}

function paintBackground(ctx, W, H, page, env) {
  const b = page.bg || {};
  if (b.kind === 'imagen') {
    const img = env.image(b.image);
    ctx.fillStyle = '#12161b';
    ctx.fillRect(0, 0, W, H);
    if (img) {
      const pad = (b.blur || 0) * 2;
      ctx.save();
      if (b.blur) ctx.filter = `blur(${b.blur * (ctx.getTransform().a || 1)}px)`;
      cover(ctx, img, -pad, -pad, W + pad * 2, H + pad * 2, b.fy ?? 0.5, b.zoom || 1);
      ctx.restore();
    }
    ctx.fillStyle = rgba(b.dimColor || '#000000', b.dim ?? 0.45);
    ctx.fillRect(0, 0, W, H);
  } else {
    const { stops, angle, blobs } = backgroundOf(b);
    ctx.fillStyle = lineGradient(ctx, W, H, stops, angle);
    ctx.fillRect(0, 0, W, H);
    for (const [color, cx, cy, r, k = 0.55] of blobs || []) {
      const g = ctx.createRadialGradient(cx * W, cy * H, 0, cx * W, cy * H, r * Math.max(W, H));
      g.addColorStop(0, rgba(color, k));
      g.addColorStop(1, rgba(color, 0));
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, W, H);
    }
  }
  if (b.grain) {
    ctx.save();
    ctx.globalAlpha = b.grain;
    ctx.globalCompositeOperation = 'overlay';
    ctx.fillStyle = ctx.createPattern(grain(), 'repeat');
    ctx.fillRect(0, 0, W, H);
    ctx.restore();
  }
}

// ── Texto ──

let probe = null;
const measurer = () => (probe ||= document.createElement('canvas').getContext('2d'));
function setFont(ctx, font, weight, size, tracking = 0) {
  ctx.font = `${weightOf(font, weight)} ${size}px ${fontOf(font).css}`;
  if ('letterSpacing' in ctx) ctx.letterSpacing = `${(tracking * size).toFixed(2)}px`;
}
const shown = (el) => (el.upper ? String(el.text ?? '').toLocaleUpperCase('es') : String(el.text ?? ''));

function wrap(ctx, para, max) {
  const lines = [];
  let line = '';
  for (const word of para.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (line && ctx.measureText(next).width > max) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  lines.push(line);
  return lines;
}
/** Las mismas líneas, pero de largo parecido: sin una palabra suelta al final. */
function balanced(ctx, para, max) {
  const base = wrap(ctx, para, max);
  if (base.length < 2 || base.length > 6) return base;
  let lo = max / 2;
  let hi = max;
  let best = base;
  for (let i = 0; i < 9; i++) {
    const mid = (lo + hi) / 2;
    const lines = wrap(ctx, para, mid);
    const fits = lines.length === base.length && lines.every((l) => ctx.measureText(l).width <= mid + 0.5);
    if (fits) {
      best = lines;
      hi = mid;
    } else lo = mid;
  }
  return best;
}

/** Las líneas de un texto dentro de su ancho, y lo que ocupa de alto. */
export function layoutText(el) {
  const ctx = measurer();
  setFont(ctx, el.font, el.weight, el.size, el.tracking);
  const max = Math.max(20, el.w);
  const lines = shown(el).split('\n').flatMap((para) => (el.balance === false ? wrap : balanced)(ctx, para, max));
  const widest = Math.max(...lines.map((l) => ctx.measureText(l).width), 0);
  const lh = el.size * (el.lh ?? 1.1);
  return { lines, lh, h: Math.max(lh, lines.length * lh), widest };
}

/** Baja el cuerpo de un texto hasta que quepa en `maxLines` líneas y en su ancho. */
export function fitText(el, maxLines, maxHeight = Infinity) {
  let size = el.size;
  for (let i = 0; i < 24; i++) {
    const t = layoutText({ ...el, size });
    if (t.lines.length <= maxLines && t.widest <= el.w && t.h <= maxHeight) break;
    size *= 0.94;
  }
  return { ...el, size: Math.round(size) };
}

const ASCENT = { anton: 0.97, bebas: 0.86, archivo: 0.86 };
function paintText(ctx, el, ink) {
  const { lines, lh, h } = layoutText(el);
  setFont(ctx, el.font, el.weight, el.size, el.tracking);
  const color = el.color || (el.role === 'subtitle' ? ink.sub : ink.title);
  ctx.textBaseline = 'alphabetic';
  ctx.textAlign = el.align || 'left';
  const x = el.align === 'center' ? 0 : el.align === 'right' ? el.w / 2 : -el.w / 2;
  let fill = color;
  if (el.color2) {
    fill = ctx.createLinearGradient(-el.w / 2, 0, el.w / 2, 0);
    fill.addColorStop(0, color);
    fill.addColorStop(1, el.color2);
  }
  const k = turn(ctx);
  const up = (lh - el.size) / 2 + el.size * (ASCENT[el.font] ?? 0.82);
  lines.forEach((line, i) => {
    const top = -h / 2 + i * lh;
    if (el.mark && line) {
      // Resaltado: una banda detrás de cada línea.
      const wide = ctx.measureText(line).width;
      const left = el.align === 'center' ? -wide / 2 : el.align === 'right' ? el.w / 2 - wide : -el.w / 2;
      ctx.fillStyle = el.mark;
      rr(ctx, left - el.size * 0.18, top + (lh - el.size * 1.12) / 2, wide + el.size * 0.36, el.size * 1.12, el.size * 0.16);
      ctx.fill();
    }
    ctx.save();
    if (el.shadow) {
      ctx.shadowColor = 'rgba(0, 0, 0, 0.5)';
      ctx.shadowBlur = el.size * 0.35 * k;
      ctx.shadowOffsetY = el.size * 0.06 * k;
    }
    ctx.fillStyle = fill;
    ctx.fillText(line, x, top + up);
    ctx.restore();
  });
  if ('letterSpacing' in ctx) ctx.letterSpacing = '0px';
}

// ── Teléfono ──

export function phoneHeight(w, frame = 'dark') {
  const bezel = frame === 'none' ? 0 : w * 0.03;
  return (w - bezel * 2) * SHOT_RATIO + bezel * 2;
}
const FRAMES = {
  dark: ['#5b616b', '#1b1d21', '#0c0d10', '#363a42'],
  light: ['#f4f6f8', '#c5cbd3', '#a9b0ba', '#e9ecef'],
  gold: ['#f3dcb8', '#c79f67', '#a37c48', '#ecd2a5'],
  blue: ['#8fb0d9', '#3c5e8c', '#274268', '#7095c4'],
};
function paintPhone(ctx, el, env) {
  const { w } = el;
  const frame = el.frame || 'dark';
  const none = frame === 'none';
  const bezel = none ? 0 : w * 0.03;
  const sw = w - bezel * 2;
  const sh = sw * SHOT_RATIO;
  const h = sh + bezel * 2;
  const radius = w * (none ? 0.085 : 0.15);
  const k = turn(ctx);
  ctx.translate(-w / 2, -h / 2);
  if (el.shadow !== false) {
    ctx.save();
    ctx.shadowColor = 'rgba(0, 8, 18, 0.5)';
    ctx.shadowBlur = w * 0.16 * k;
    ctx.shadowOffsetY = w * 0.07 * k;
    rr(ctx, 0, 0, w, h, radius);
    ctx.fillStyle = '#0c0d10';
    ctx.fill();
    ctx.restore();
  }
  if (!none) {
    const body = ctx.createLinearGradient(0, 0, w, h);
    [0, 0.18, 0.55, 1].forEach((at, i) => body.addColorStop(at, (FRAMES[frame] || FRAMES.dark)[i]));
    rr(ctx, 0, 0, w, h, radius);
    ctx.fillStyle = body;
    ctx.fill();
    const lip = w * 0.012;
    rr(ctx, lip, lip, w - lip * 2, h - lip * 2, radius - lip);
    ctx.fillStyle = '#0b0c0e';
    ctx.fill();
  }
  ctx.save();
  rr(ctx, bezel, bezel, sw, sh, w * (none ? 0.085 : 0.122));
  ctx.clip();
  const img = env.image(el.shot);
  if (img && String(el.shot).startsWith('icon:')) {
    // Sin captura todavía: la pantalla de arranque de la app, con su icono.
    const g = ctx.createLinearGradient(0, bezel, 0, bezel + sh);
    g.addColorStop(0, '#1b2129');
    g.addColorStop(1, '#0b0d10');
    ctx.fillStyle = g;
    ctx.fillRect(bezel, bezel, sw, sh);
    ctx.save();
    ctx.translate(w / 2, bezel + sh * 0.4);
    paintImage(ctx, { src: el.shot, w: sw * 0.36, h: sw * 0.36, radius: 0.24, fit: 'contain' }, env);
    ctx.restore();
  } else if (img) cover(ctx, img, bezel, bezel, sw, sh, el.fy ?? 0);
  else {
    ctx.fillStyle = '#23272e';
    ctx.fillRect(bezel, bezel, sw, sh);
  }
  ctx.restore();
  if (none) {
    rr(ctx, 0, 0, w, h, radius);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.16)';
    ctx.lineWidth = Math.max(1, w * 0.005);
    ctx.stroke();
  } else {
    ctx.beginPath();
    ctx.arc(w / 2, w * 0.075, w * 0.017, 0, Math.PI * 2);
    ctx.fillStyle = '#0d0e11';
    ctx.fill();
  }
}

// ── Imágenes y marca ──

function paintImage(ctx, el, env) {
  const img = env.image(el.src);
  const r = (el.radius ?? 0) * Math.min(el.w, el.h);
  if (el.shadow) {
    const k = turn(ctx);
    ctx.save();
    ctx.shadowColor = 'rgba(0, 8, 18, 0.45)';
    ctx.shadowBlur = Math.min(el.w, el.h) * 0.12 * k;
    ctx.shadowOffsetY = Math.min(el.w, el.h) * 0.05 * k;
    rr(ctx, -el.w / 2, -el.h / 2, el.w, el.h, r);
    ctx.fillStyle = '#000';
    ctx.fill();
    ctx.restore();
  }
  ctx.save();
  rr(ctx, -el.w / 2, -el.h / 2, el.w, el.h, r);
  ctx.clip();
  if (el.fill) {
    ctx.fillStyle = el.fill;
    ctx.fillRect(-el.w / 2, -el.h / 2, el.w, el.h);
  }
  if (img && el.fit === 'contain') {
    const iw = img.naturalWidth || img.width;
    const ih = img.naturalHeight || img.height;
    const s = Math.min(el.w / iw, el.h / ih) * (el.zoom || 1);
    ctx.drawImage(img, (-iw * s) / 2, (-ih * s) / 2, iw * s, ih * s);
  } else if (img) cover(ctx, img, -el.w / 2, -el.h / 2, el.w, el.h, el.fy ?? 0.5, el.zoom || 1, el.fx ?? 0.5);
  else if (!el.fill) {
    ctx.fillStyle = 'rgba(127, 135, 145, 0.35)';
    ctx.fillRect(-el.w / 2, -el.h / 2, el.w, el.h);
  }
  ctx.restore();
}

/** Ancho de «icono + nombre» a la altura que tiene. */
export function brandWidth(el) {
  const ctx = measurer();
  setFont(ctx, el.font || 'inter', el.weight || 600, el.h * 0.62, -0.02);
  return el.h * 1.32 + ctx.measureText(el.text || '').width;
}
function paintBrand(ctx, el, env, ink) {
  const { h } = el;
  ctx.save();
  ctx.translate(-el.w / 2 + h / 2, 0);
  paintImage(ctx, { src: el.src, w: h, h, radius: 0.24, fit: el.fit, fill: el.fill, zoom: el.fit === 'contain' ? 0.82 : 1 }, env);
  ctx.restore();
  setFont(ctx, el.font || 'inter', el.weight || 600, h * 0.62, -0.02);
  ctx.textAlign = 'left';
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = el.color || ink.title;
  ctx.fillText(el.text || '', -el.w / 2 + h * 1.32, h * 0.225);
  if ('letterSpacing' in ctx) ctx.letterSpacing = '0px';
}

// ── Fichas: una píldora con texto, o una tarjeta con etiqueta y valor ──

export function chipSize(el) {
  const ctx = measurer();
  const s = el.size;
  if (el.look === 'ficha') {
    setFont(ctx, 'inter', 600, s, -0.02);
    const a = ctx.measureText(el.value || '').width;
    setFont(ctx, 'inter', 500, s * 0.62, 0);
    const b = ctx.measureText(el.text || '').width;
    return { w: Math.max(a, b) + s * 1.7, h: s * 3.05 };
  }
  setFont(ctx, el.font || 'inter', 600, s, 0);
  return { w: ctx.measureText(shown(el)).width + s * (el.look === 'boton' ? 2.6 : 1.9), h: s * (el.look === 'boton' ? 2.5 : 2.1) };
}
function paintChip(ctx, el, ink) {
  const { w, h } = chipSize(el);
  const s = el.size;
  const k = turn(ctx);
  const over = el.fill && (luminance(el.fill) > 0.45 ? '#12161b' : '#ffffff');
  ctx.textBaseline = 'alphabetic';
  if (el.look === 'ficha') {
    ctx.save();
    ctx.shadowColor = 'rgba(0, 8, 18, 0.35)';
    ctx.shadowBlur = s * 1.25 * k;
    ctx.shadowOffsetY = s * 0.45 * k;
    rr(ctx, -w / 2, -h / 2, w, h, s * 0.86);
    ctx.fillStyle = el.fill || ink.card;
    ctx.fill();
    ctx.restore();
    ctx.textAlign = 'left';
    setFont(ctx, 'inter', 500, s * 0.62, 0);
    ctx.fillStyle = el.fill ? rgba(over, 0.72) : ink.cardSub;
    ctx.fillText(el.text || '', -w / 2 + s * 0.85, -h / 2 + s * 1.18);
    setFont(ctx, 'inter', 600, s, -0.02);
    ctx.fillStyle = el.color || over || ink.cardText;
    ctx.fillText(el.value || '', -w / 2 + s * 0.85, -h / 2 + s * 2.32);
  } else {
    rr(ctx, -w / 2, -h / 2, w, h, h / 2);
    ctx.fillStyle = el.fill || ink.soft;
    ctx.fill();
    setFont(ctx, el.font || 'inter', 600, s, 0);
    ctx.textAlign = 'center';
    ctx.fillStyle = el.color || over || ink.title;
    ctx.fillText(shown(el), 0, s * 0.36);
  }
  if ('letterSpacing' in ctx) ctx.letterSpacing = '0px';
}

// ── La página ──

/** Lo que ocupa una pieza sin girar (textos, fichas y teléfonos calculan su alto). */
export function sizeOf(el) {
  if (el.type === 'text') return { w: el.w, h: layoutText(el).h };
  if (el.type === 'chip') return chipSize(el);
  if (el.type === 'phone') return { w: el.w, h: phoneHeight(el.w, el.frame) };
  if (el.type === 'brand') return { w: brandWidth(el), h: el.h };
  return { w: el.w, h: el.h };
}

/**
 * Pinta la página en `ctx`, que puede ser más pequeño que el formato (se escala solo).
 * env.image(id) devuelve la imagen cargada o null. `skip`: la pieza que no se pinta
 * (el texto que se está escribiendo encima).
 */
export function renderPage(ctx, page, format, env, { skip } = {}) {
  const { w: W, h: H } = format;
  const k = ctx.canvas.width / W;
  ctx.setTransform(k, 0, 0, k, 0, 0);
  ctx.clearRect(0, 0, W, H);
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, W, H);
  ctx.clip();
  paintBackground(ctx, W, H, page, env);
  const ink = paletteOf(page);
  for (const el of page.els) {
    if (el.hidden || el.id === skip) continue;
    ctx.save();
    ctx.translate(el.x, el.y);
    if (el.rot) ctx.rotate((el.rot * Math.PI) / 180);
    ctx.globalAlpha = el.opacity ?? 1;
    if (el.type === 'text') paintText(ctx, el, ink);
    else if (el.type === 'phone') paintPhone(ctx, el, env);
    else if (el.type === 'image') paintImage(ctx, el, env);
    else if (el.type === 'brand') paintBrand(ctx, { ...el, w: brandWidth(el) }, env, ink);
    else if (el.type === 'chip') paintChip(ctx, el, ink);
    else if (el.type === 'shape') paintShape(ctx, el, ink);
    else if (el.type === 'deco') paintDeco(ctx, el, ink);
    ctx.restore();
  }
  ctx.restore();
}

/** Las imágenes que hacen falta para pintar esas páginas. */
export function imagesOf(pages) {
  const ids = new Set();
  for (const p of pages) {
    if (p.bg?.kind === 'imagen' && p.bg.image) ids.add(p.bg.image);
    for (const el of p.els) {
      if (el.shot) ids.add(el.shot);
      if (el.src) ids.add(el.src);
    }
  }
  return [...ids];
}
export const fontsOf = (pages) => [...new Set(['inter', 'anton', ...pages.flatMap((p) => p.els.map((e) => e.font).filter(Boolean))])];
