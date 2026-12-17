// Estudio de gráficos: las plantillas. Cada una devuelve las piezas de una página
// ya colocadas; a partir de ahí todo se mueve, se reescribe o se borra en el lienzo.
//
// t = { W, H, u, kit, copy: { badge, title, subtitle }, shots: [ids], n }
//   u: el lado corto partido por 1080, para que las medidas valgan en cualquier formato.
// Los papeles (role) dicen qué es cada texto: al cambiar de plantilla se conservan.

import { brandWidth, chipSize, fitText, layoutText, phoneHeight } from './motor.js';
import { otherShot } from './contenido.js';

let serial = 0;
export const newId = () => `${Date.now().toString(36)}${(serial++).toString(36)}`;

// ── Piezas ──

const text = (o) => ({ id: newId(), type: 'text', font: 'inter', weight: 700, size: 60, lh: 1.08, tracking: -0.025, align: 'left', ...o });
const phone = (o) => ({ id: newId(), type: 'phone', frame: 'dark', rot: 0, ...o });
const chip = (o) => ({ id: newId(), type: 'chip', look: 'pill', size: 30, ...o });
const shape = (o) => ({ id: newId(), type: 'shape', shape: 'rect', ...o });
const deco = (o) => ({ id: newId(), type: 'deco', strength: 0.5, ...o });
export const PIECES = { text, phone, chip, shape, deco };

const iconOf = (kit, o) => ({ id: newId(), type: 'image', role: 'icon', src: kit.icon, fit: kit.iconFit, fill: kit.iconFill, zoom: kit.iconFit === 'contain' ? 0.82 : 1, radius: 0.24, ...o });
const brandOf = (kit, o) => ({ id: newId(), type: 'brand', role: 'brand', src: kit.icon, fit: kit.iconFit, fill: kit.iconFill, text: kit.app.name, font: 'inter', weight: 600, w: 10, h: 60, ...o });

/** Un teléfono por su borde de arriba. */
const phoneAt = ({ top, cx, w, ...o }) => phone({ x: cx, y: top + phoneHeight(w, o.frame) / 2, w, ...o });

/**
 * Etiqueta, titular y subtítulo apilados. Cuelgan de `top` o se apoyan en `bottom`;
 * x es el borde izquierdo del bloque. Devuelve las piezas y dónde acaba.
 */
function stack(t, { x, top, bottom, w, align = 'left', size = 104, lines = 3, font = 'inter', weight = 700, badge = true, subtitle = true, maxH, upper, subSize, gap = 1 }) {
  const { u, copy } = t;
  const anton = font === 'anton' || font === 'bebas';
  const s = size * u;
  const title = fitText(text({ role: 'title', text: copy.title, font, weight, size: s, w, align, upper, lh: anton ? 1.12 : 1.05, tracking: anton ? 0.004 : -0.032, x: 0, y: 0 }), lines, maxH);
  const sub = subtitle && copy.subtitle ? fitText(text({ role: 'subtitle', text: copy.subtitle, font: anton ? 'inter' : font, weight: 400, size: subSize ? subSize * u : Math.max(26 * u, title.size * (anton ? 0.3 : 0.4)), w, align, lh: 1.3, tracking: -0.01, x: 0, y: 0 }), 3) : null;
  const tag = badge && copy.badge ? chip({ role: 'badge', text: copy.badge, size: Math.max(22 * u, title.size * 0.28), x: 0, y: 0 }) : null;
  const th = layoutText(title).h;
  const sh = sub ? layoutText(sub).h : 0;
  const bh = tag ? tag.size * 2.1 : 0;
  const g1 = tag ? title.size * 0.34 * gap : 0;
  const g2 = sub ? title.size * 0.26 * gap : 0;
  const all = bh + g1 + th + g2 + sh;
  let y = bottom != null ? bottom - all : top;
  const cx = x + w / 2;
  const out = [];
  if (tag) {
    // La ficha se mide sola: en los bloques alineados a un lado se apoya en ese borde.
    const tw = chipSize(tag).w;
    out.push({ ...tag, x: align === 'center' ? cx : align === 'right' ? x + w - tw / 2 : x + tw / 2, y: y + bh / 2 });
    y += bh + g1;
  }
  out.push({ ...title, x: cx, y: y + th / 2 });
  y += th;
  if (sub) {
    y += g2;
    out.push({ ...sub, x: cx, y: y + sh / 2 });
    y += sh;
  }
  return { els: out, end: y };
}

const bgOf = (id, extra) => ({ kind: 'galeria', id, ...extra });

// ══ Verticales: capturas de Google Play, historias y portadas de reel ══

const V = [
  {
    id: 'v-clasico', name: 'Clásico', shots: 1, bg: 'estudio',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, align: 'center', size: 100 });
      return [deco({ deco: 'resplandor', x: W / 2, y: H * 0.62, w: W * 1.5, h: W * 1.5, strength: 0.34, color: t.kit.color }), ...s.els, phoneAt({ cx: W / 2, top: Math.max(s.end + H * 0.045, H * 0.3), w: W * 0.7, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-inclinado', name: 'Inclinado', shots: 1, bg: 'aurora',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, size: 108 });
      return [deco({ deco: 'franjas', x: W / 2, y: H / 2, w: W, h: H, strength: 0.5 }), ...s.els, phoneAt({ cx: W * 0.58, top: Math.max(s.end + H * 0.06, H * 0.33), w: W * 0.82, rot: -9, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-fichas', name: 'Con fichas', shots: 1, bg: 'estudio',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.065, w: W - m * 2, align: 'center', size: 96 });
      const top = Math.max(s.end + H * 0.05, H * 0.3);
      const [a, b, c] = [0, 1, 2].map((i) => kit.fichas[(t.n + i) % kit.fichas.length]);
      return [
        deco({ deco: 'anillos', x: W / 2, y: top + H * 0.3, w: W * 1.35, h: W * 1.35, strength: 0.42, color: kit.color }), ...s.els,
        phoneAt({ cx: W / 2, top, w: W * 0.64, shot: shots[0], role: 'shot0' }),
        chip({ look: 'ficha', ...a, size: 44 * u, x: W * 0.2, y: top + H * 0.17, rot: -4 }),
        chip({ look: 'ficha', ...b, size: 44 * u, x: W * 0.81, y: top + H * 0.3, rot: 4 }),
        chip({ look: 'ficha', ...c, size: 44 * u, x: W * 0.21, y: top + H * 0.44, rot: 3 }),
      ];
    },
  },
  {
    id: 'v-titular', name: 'Titular grande', shots: 1, bg: 'noche',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.075;
      const s = stack(t, { x: m, top: H * 0.06, w: W - m * 2, size: 178, lines: 4, font: 'anton', upper: true, maxH: H * 0.36 });
      return [...s.els, deco({ deco: 'rejilla', x: W / 2, y: H * 0.7, w: W * 1.4, h: H * 0.8, strength: 0.6 }), phoneAt({ cx: W * 0.63, top: Math.max(s.end + H * 0.04, H * 0.42), w: W * 0.66, rot: 7, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-duo', name: 'Dúo', shots: 2, bg: 'abismo',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, align: 'center', size: 98 });
      const top = Math.max(s.end + H * 0.055, H * 0.31);
      return [deco({ deco: 'puntos', x: W / 2, y: H * 0.65, w: W * 1.2, h: H * 0.7, strength: 0.55 }), ...s.els, phoneAt({ cx: W * 0.71, top, w: W * 0.54, rot: 6, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.35, top: top + H * 0.07, w: W * 0.58, rot: -5, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-abanico', name: 'Abanico', shots: 3, bg: 'violeta',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, align: 'center', size: 98 });
      const top = Math.max(s.end + H * 0.06, H * 0.32);
      return [...s.els, phoneAt({ cx: W * 0.22, top: top + H * 0.06, w: W * 0.46, rot: -11, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.78, top: top + H * 0.06, w: W * 0.46, rot: 11, shot: shots[2], role: 'shot2' }), phoneAt({ cx: W / 2, top, w: W * 0.54, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-arriba', name: 'Desde arriba', shots: 1, bg: 'grafito',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, bottom: H * 0.94, w: W - m * 2, align: 'center', size: 100, maxH: H * 0.2 });
      const first = s.els[0];
      const w = W * 0.72;
      const textTop = first.type === 'chip' ? first.y - first.size * 1.05 : first.y - layoutText(first).h / 2;
      return [deco({ deco: 'disco', x: W / 2, y: H * 0.3, w: W * 1.25, h: W * 1.25, strength: 0.3 }), phone({ x: W / 2, y: textTop - H * 0.05 - phoneHeight(w) / 2, w, shot: shots[0], role: 'shot0', fy: 0 }), ...s.els];
    },
  },
  {
    id: 'v-asomado', name: 'Asomado', shots: 1, bg: 'turquesa',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W * 0.8, size: 112 });
      return [deco({ deco: 'ondas', x: W / 2, y: H * 0.75, w: W * 1.2, h: H * 0.5, strength: 0.32 }), ...s.els, phoneAt({ cx: W * 0.76, top: Math.max(s.end + H * 0.05, H * 0.33), w: W * 0.88, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-tarjeta', name: 'Tarjeta', shots: 1, bg: 'marca',
    make(t) {
      const { W, H, shots } = t;
      const p = W * 0.045;
      const m = W * 0.115;
      const s = stack(t, { x: m, top: H * 0.085, w: W - m * 2, size: 94 });
      return [shape({ x: W / 2, y: H / 2, w: W - p * 2, h: H - p * 2, radius: 0.08, fill: '#ffffff', a1: 0.14, stroke: 2, strokeColor: 'rgba(255,255,255,0.28)' }), ...s.els, phoneAt({ cx: W / 2, top: Math.max(s.end + H * 0.045, H * 0.33), w: W * 0.64, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-diagonal', name: 'En diagonal', shots: 2, bg: 'brasa',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, size: 104 });
      const top = Math.max(s.end + H * 0.08, H * 0.34);
      return [...s.els, phoneAt({ cx: W * 0.9, top: top - H * 0.03, w: W * 0.6, rot: -14, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.35, top: top + H * 0.08, w: W * 0.6, rot: -14, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-fundido', name: 'Fundido', shots: 1, bg: 'tinta',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, bottom: H * 0.935, w: W - m * 2, align: 'left', size: 108, maxH: H * 0.22 });
      return [deco({ deco: 'resplandor', x: W / 2, y: H * 0.2, w: W * 1.6, h: W * 1.4, strength: 0.4, color: t.kit.color }), phoneAt({ cx: W / 2, top: H * 0.06, w: W * 0.8, shot: shots[0], role: 'shot0' }), shape({ name: 'Fundido', locked: true, x: W / 2, y: H * 0.73, w: W, h: H * 0.56, fill: '#0b0d10', fill2: '#0b0d10', a1: 0, a2: 1, angle: 180 }), shape({ name: 'Base', locked: true, x: W / 2, y: H * 0.94, w: W, h: H * 0.14, fill: '#0b0d10' }), ...s.els];
    },
  },
  {
    id: 'v-claro', name: 'Claro', shots: 1, bg: 'cielo',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.07, w: W - m * 2, align: 'center', size: 100 });
      return [deco({ deco: 'topografia', x: W / 2, y: H * 0.64, w: W * 1.5, h: W * 1.5, strength: 0.4 }), ...s.els, phoneAt({ cx: W / 2, top: Math.max(s.end + H * 0.045, H * 0.3), w: W * 0.7, frame: 'light', shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-editorial', name: 'Editorial', shots: 1, bg: 'crema',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.09;
      const s = stack(t, { x: m, top: H * 0.075, w: W - m * 2, size: 116, font: 'fraunces', weight: 600 });
      return [...s.els, deco({ deco: 'mancha', x: W * 0.66, y: H * 0.7, w: W * 1.1, h: W * 1.1, strength: 0.85, color: '#e4a672', seed: 5 }), phoneAt({ cx: W * 0.6, top: Math.max(s.end + H * 0.05, H * 0.35), w: W * 0.68, rot: 5, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'v-marca', name: 'Solo la marca', shots: 0, bg: 'estudio',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.1;
      const s = stack(t, { x: m, top: H * 0.56, w: W - m * 2, align: 'center', size: 104, badge: false });
      return [deco({ deco: 'anillos', x: W / 2, y: H * 0.37, w: W * 1.3, h: W * 1.3, strength: 0.5, color: kit.color }), iconOf(kit, { x: W / 2, y: H * 0.37, w: 300 * u, h: 300 * u, shadow: true }), ...s.els, chip({ look: 'boton', text: 'Disponible para Android', size: 34 * u, x: W / 2, y: H * 0.87, fill: '#ffffff' })];
    },
  },
  {
    id: 'v-lista', name: 'Lista de ventajas', shots: 0, bg: 'noche',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.09;
      const s = stack(t, { x: m, top: H * 0.1, w: W - m * 2, size: 116 });
      const top = Math.max(s.end + H * 0.06, H * 0.42);
      const row = H * 0.105;
      return [
        deco({ deco: 'resplandor', x: W, y: H * 0.1, w: W * 1.4, h: W * 1.4, strength: 0.35, color: kit.color }), ...s.els,
        ...kit.features.slice(0, 4).flatMap((f, i) => [
          shape({ x: W / 2, y: top + i * row + row * 0.42, w: W - m * 2, h: row * 0.84, radius: 0.3, fill: '#ffffff', a1: 0.08 }),
          shape({ shape: 'ellipse', x: m + row * 0.42, y: top + i * row + row * 0.42, w: row * 0.4, h: row * 0.4, fill: kit.color }),
          text({ text: String(i + 1), font: 'anton', weight: 400, size: 40 * u, w: row * 0.4, align: 'center', x: m + row * 0.42, y: top + i * row + row * 0.42, color: '#06131d', tracking: 0 }),
          text({ text: f, size: 46 * u, weight: 600, w: W - m * 2 - row * 1.1, x: W / 2 + row * 0.42, y: top + i * row + row * 0.42 }),
        ]),
        brandOf(kit, { x: W / 2, y: H * 0.93, h: 64 * u }),
      ];
    },
  },
];

// ══ Horizontales: gráfico de funciones y portadas ══

const F = [
  {
    id: 'f-marca', name: 'Marca y lema', shots: 2, bg: 'estudio',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.34, w: W * 0.49, size: 125, lines: 3, badge: false, maxH: H * 0.36 });
      return [deco({ deco: 'resplandor', x: W * 0.78, y: H * 0.5, w: H * 1.7, h: H * 1.7, strength: 0.42, color: kit.color }), brandLeft(kit, m, H * 0.19, 112 * u), ...s.els, phoneAt({ cx: W * 0.885, top: H * 0.26, w: W * 0.2, rot: 8, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.735, top: H * 0.12, w: W * 0.235, rot: -7, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'f-fichas', name: 'Con fichas', shots: 1, bg: 'aurora',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.33, w: W * 0.4, size: 112, badge: false, maxH: H * 0.4 });
      const [a, b, c] = kit.fichas;
      return [brandLeft(kit, m, H * 0.18, 100 * u), ...s.els, deco({ deco: 'anillos', x: W * 0.745, y: H * 0.52, w: H * 1.5, h: H * 1.5, strength: 0.45, color: kit.color }), phoneAt({ cx: W * 0.745, top: H * 0.1, w: W * 0.235, shot: shots[0], role: 'shot0' }), chip({ look: 'ficha', ...a, size: 48 * u, x: W * 0.585, y: H * 0.32, rot: -3 }), chip({ look: 'ficha', ...b, size: 48 * u, x: W * 0.905, y: H * 0.44, rot: 3 }), chip({ look: 'ficha', ...c, size: 48 * u, x: W * 0.595, y: H * 0.76, rot: 2 })];
    },
  },
  {
    id: 'f-tres', name: 'Tres pantallas', shots: 3, bg: 'noche',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.33, w: W * 0.39, size: 112, badge: false, maxH: H * 0.4 });
      return [deco({ deco: 'puntos', x: W * 0.75, y: H / 2, w: W * 0.7, h: H * 1.2, strength: 0.6 }), brandLeft(kit, m, H * 0.18, 100 * u), ...s.els, phoneAt({ cx: W * 0.575, top: H * 0.27, w: W * 0.172, rot: -7, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.915, top: H * 0.27, w: W * 0.172, rot: 7, shot: shots[2], role: 'shot2' }), phoneAt({ cx: W * 0.745, top: H * 0.13, w: W * 0.195, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'f-titular', name: 'Titular', shots: 1, bg: 'marca',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.27, w: W * 0.58, size: 215, lines: 3, font: 'anton', upper: true, badge: false, maxH: H * 0.5 });
      return [deco({ deco: 'franjas', x: W / 2, y: H / 2, w: W, h: H, strength: 0.7 }), brandLeft(kit, m, H * 0.15, 84 * u), ...s.els, phoneAt({ cx: W * 0.83, top: H * 0.13, w: W * 0.245, rot: 8, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'f-centro', name: 'Centrado', shots: 2, bg: 'violeta',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const s = stack(t, { x: W * 0.25, top: H * 0.42, w: W * 0.5, align: 'center', size: 108, badge: false, maxH: H * 0.34 });
      return [phoneAt({ cx: W * 0.115, top: H * 0.19, w: W * 0.23, rot: -10, shot: shots[0], role: 'shot0' }), phoneAt({ cx: W * 0.885, top: H * 0.19, w: W * 0.23, rot: 10, shot: shots[1], role: 'shot1' }), iconOf(kit, { x: W / 2, y: H * 0.24, w: 190 * u, h: 190 * u, shadow: true }), ...s.els];
    },
  },
  {
    id: 'f-icono', name: 'Icono grande', shots: 0, bg: 'estudio',
    make(t) {
      const { W, H, u, kit } = t;
      const s = stack(t, { x: W * 0.4, top: H * 0.3, w: W * 0.54, size: 140, badge: false, maxH: H * 0.4 });
      return [deco({ deco: 'topografia', x: W * 0.2, y: H / 2, w: H * 1.9, h: H * 1.9, strength: 0.5, color: kit.color }), iconOf(kit, { x: W * 0.2, y: H / 2, w: 520 * u, h: 520 * u, shadow: true }), ...s.els];
    },
  },
  {
    id: 'f-muro', name: 'Muro de pantallas', shots: 5, bg: 'abismo',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.34, w: W * 0.4, size: 112, badge: false, maxH: H * 0.4 });
      const w = W * 0.145;
      const h = phoneHeight(w, 'none');
      const wall = [];
      for (let c = 0; c < 4; c++) {
        for (let r = 0; r < 2; r++) wall.push(phone({ frame: 'none', w, rot: -12, shot: shots[(c * 2 + r) % shots.length], x: W * 0.53 + c * w * 1.16 + r * h * 0.22, y: H * 0.06 + r * h * 1.03 + (c % 2 ? h * 0.2 : -h * 0.08) - c * w * 0.22 }));
      }
      return [...wall, shape({ name: 'Velo', locked: true, x: W * 0.36, y: H / 2, w: W * 0.72, h: H, fill: '#05070d', fill2: '#05070d', a1: 1, a2: 0, angle: 90 }), brandLeft(kit, m, H * 0.19, 100 * u), ...s.els];
    },
  },
  {
    id: 'f-fila', name: 'Fila de pantallas', shots: 5, bg: 'grafito',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.1, w: W * 0.6, size: 92, lines: 2, badge: false, maxH: H * 0.22 });
      const w = W * 0.165;
      const step = (W - m * 2 - w) / 4;
      return [...s.els, iconOf(kit, { x: W - m - 60 * u, y: H * 0.19, w: 120 * u, h: 120 * u }), ...[0, 1, 2, 3, 4].map((i) => phoneAt({ cx: m + w / 2 + i * step, top: H * 0.46 + Math.abs(i - 2) * H * 0.035, w, shot: shots[[1, 2, 0, 3, 4][i] % shots.length], role: `shot${[1, 2, 0, 3, 4][i]}` }))];
    },
  },
  {
    id: 'f-claro', name: 'Claro', shots: 2, bg: 'perla',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.055;
      const s = stack(t, { x: m, top: H * 0.34, w: W * 0.47, size: 118, badge: false, maxH: H * 0.38 });
      return [brandLeft(kit, m, H * 0.19, 104 * u), ...s.els, deco({ deco: 'disco', x: W * 0.77, y: H * 0.55, w: H * 1.15, h: H * 1.15, strength: 0.36, color: kit.color }), phoneAt({ cx: W * 0.87, top: H * 0.24, w: W * 0.2, rot: 6, frame: 'light', shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.7, top: H * 0.13, w: W * 0.225, rot: -6, frame: 'light', shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'f-mosaico', name: 'Mosaico', shots: 2, bg: 'tinta',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const g = H * 0.045;
      const card = (x, y, w, h, o) => shape({ x: x + w / 2, y: y + h / 2, w, h, radius: 0.13, fill: '#ffffff', a1: 0.07, ...o });
      const lw = W * 0.5 - g * 1.5;
      const rw = (W - lw - g * 4) / 2;
      const s = stack(t, { x: g + 46 * u, top: g + 180 * u, w: lw - 92 * u, size: 100, badge: false, maxH: H * 0.34 });
      const [a, b] = kit.fichas;
      return [
        card(g, g, lw, H - g * 2), card(lw + g * 2, g, rw, H - g * 2, { fill: kit.color, a1: 0.9 }), card(lw + rw + g * 3, g, rw, H - g * 2),
        brandLeft(kit, g + 46 * u, g + 98 * u, 88 * u), ...s.els,
        phoneAt({ cx: lw + g * 2 + rw / 2, top: H * 0.16, w: rw * 0.76, shot: shots[0], role: 'shot0' }), phoneAt({ cx: lw + rw + g * 3 + rw / 2, top: H * 0.3, w: rw * 0.76, shot: shots[1], role: 'shot1' }),
        chip({ look: 'ficha', ...a, size: 40 * u, x: lw + g * 2 + rw * 0.95, y: H * 0.17 }), chip({ look: 'ficha', ...b, size: 40 * u, x: g + 46 * u + 150 * u, y: H - g - 100 * u }),
      ];
    },
  },
];
/** La marca, apoyada en el margen izquierdo. */
function brandLeft(kit, x, y, h) {
  const b = brandOf(kit, { y, h });
  return { ...b, x: x + brandWidth(b) / 2 };
}

// ══ Publicaciones: 4:5 y cuadradas ══

const P = [
  {
    id: 'p-telefono', name: 'Teléfono', shots: 1, bg: 'estudio',
    make(t) {
      const { W, H, kit, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.075, w: W - m * 2, align: 'center', size: 92, lines: 2 });
      return [deco({ deco: 'resplandor', x: W / 2, y: H * 0.75, w: W * 1.4, h: W * 1.4, strength: 0.42, color: kit.color }), ...s.els, phoneAt({ cx: W / 2, top: Math.max(s.end + H * 0.05, H * 0.35), w: W * 0.6, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'p-lado', name: 'Texto y teléfono', shots: 1, bg: 'aurora',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.07;
      const s = stack(t, { x: m, top: H * 0.3, w: W * 0.46, size: 88, lines: 5, maxH: H * 0.42 });
      return [brandLeft(kit, m, H * 0.1, 74 * u), ...s.els, phoneAt({ cx: W * 0.79, top: H * 0.14, w: W * 0.52, rot: 8, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'p-titular', name: 'Solo titular', shots: 0, bg: 'noche',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.22, w: W - m * 2, size: 190, lines: 5, font: 'anton', upper: true, maxH: H * 0.48 });
      return [deco({ deco: 'rejilla', x: W / 2, y: H / 2, w: W * 1.3, h: H * 1.1, strength: 0.6 }), brandLeft(kit, m, H * 0.1, 70 * u), ...s.els, deco({ deco: 'flecha', x: W * 0.86, y: H * 0.935, w: 150 * u, h: 76 * u, color: kit.color, strength: 0.65 })];
    },
  },
  {
    id: 'p-numero', name: 'Cifra', shots: 0, bg: 'electrico',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.08;
      const [n, label] = kit.number;
      return [deco({ deco: 'disco', x: W * 0.72, y: H * 0.36, w: W * 1.05, h: W * 1.05, strength: 0.36 }), text({ role: 'title', text: n, font: 'anton', weight: 400, size: 560 * u, lh: 1, tracking: 0, w: W - m * 2, x: W / 2, y: H * 0.4 }), text({ role: 'subtitle', text: label, size: 72 * u, weight: 600, w: W - m * 2, x: W / 2, y: H * 0.74, color: '#ffffff' }), brandLeft(kit, m, H * 0.91, 66 * u)];
    },
  },
  {
    id: 'p-lista', name: 'Lista', shots: 0, bg: 'tinta',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.09, w: W - m * 2, size: 92, lines: 2, subtitle: false });
      const top = s.end + H * 0.05;
      const row = (H * 0.88 - top) / 4;
      return [...s.els, ...kit.features.slice(0, 4).flatMap((f, i) => [
        shape({ x: W / 2, y: top + i * row + row * 0.44, w: W - m * 2, h: row * 0.86, radius: 0.28, fill: '#ffffff', a1: 0.07 }),
        text({ text: `0${i + 1}`, font: 'anton', weight: 400, size: 54 * u, w: 110 * u, x: m + 85 * u, y: top + i * row + row * 0.44, color: kit.color, tracking: 0 }),
        text({ text: f, size: 44 * u, weight: 600, w: W - m * 2 - 190 * u, x: W / 2 + 70 * u, y: top + i * row + row * 0.44 }),
      ]), brandLeft(kit, m, H * 0.94, 56 * u)];
    },
  },
  {
    id: 'p-frase', name: 'Testimonio', shots: 0, bg: 'grafito',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.1;
      const [q, who] = kit.quote;
      const body = fitText(text({ role: 'title', text: q, font: 'fraunces', weight: 600, size: 86 * u, lh: 1.2, tracking: -0.015, w: W - m * 2, x: W / 2, y: H * 0.52 }), 7, H * 0.46);
      return [deco({ deco: 'comillas', x: m + 70 * u, y: H * 0.17, w: 150 * u, h: 110 * u, color: kit.color, strength: 0.8 }), body, text({ role: 'subtitle', text: who, size: 38 * u, weight: 500, w: W - m * 2, x: W / 2, y: H * 0.82 }), brandLeft(kit, m, H * 0.91, 60 * u)];
    },
  },
  {
    id: 'p-portada', name: 'Portada de carrusel', shots: 1, bg: 'marca',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.08;
      const tt = { ...t, copy: { ...t.copy, title: t.copy.title || kit.tip } };
      const s = stack(tt, { x: m, top: H * 0.1, w: W - m * 2, size: 108, lines: 3 });
      return [deco({ deco: 'ondas', x: W / 2, y: H * 0.7, w: W * 1.2, h: H * 0.6, strength: 0.4 }), ...s.els, phoneAt({ cx: W * 0.67, top: Math.max(s.end + H * 0.06, H * 0.44), w: W * 0.62, rot: -8, shot: shots[0], role: 'shot0' }), chip({ look: 'boton', text: 'Desliza', size: 34 * u, fill: '#ffffff', x: m + 105 * u, y: H * 0.92 })];
    },
  },
  {
    id: 'p-duo', name: 'Dos pantallas', shots: 2, bg: 'violeta',
    make(t) {
      const { W, H, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.075, w: W - m * 2, align: 'center', size: 88, lines: 2 });
      const top = Math.max(s.end + H * 0.055, H * 0.34);
      return [...s.els, phoneAt({ cx: W * 0.7, top, w: W * 0.48, rot: 7, shot: shots[1], role: 'shot1' }), phoneAt({ cx: W * 0.34, top: top + H * 0.06, w: W * 0.5, rot: -6, shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'p-anuncio', name: 'Anuncio', shots: 0, bg: 'estudio',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.1;
      const s = stack(t, { x: m, top: H * 0.5, w: W - m * 2, align: 'center', size: 96, badge: false, lines: 2 });
      return [deco({ deco: 'rayos', x: W / 2, y: H * 0.3, w: W * 1.3, h: W * 1.3, strength: 0.5, color: kit.color }), iconOf(kit, { x: W / 2, y: H * 0.3, w: 280 * u, h: 280 * u, shadow: true }), ...s.els, chip({ look: 'boton', text: 'Ya disponible', size: 36 * u, fill: '#ffffff', x: W / 2, y: H * 0.88 })];
    },
  },
  {
    id: 'p-foto', name: 'Foto con texto', shots: 0, bg: 'carbon',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, bottom: H * 0.9, w: W - m * 2, size: 96, maxH: H * 0.3 });
      return [{ id: newId(), type: 'image', role: 'photo', name: 'Tu foto', src: t.shots[0], x: W / 2, y: H / 2, w: W, h: H, radius: 0, fy: 0.2 }, shape({ name: 'Velo de arriba', locked: true, x: W / 2, y: H * 0.14, w: W, h: H * 0.28, fill: '#000000', fill2: '#000000', a1: 0.85, a2: 0, angle: 180 }), shape({ name: 'Velo', locked: true, x: W / 2, y: H * 0.65, w: W, h: H * 0.7, fill: '#000000', fill2: '#000000', a1: 0, a2: 0.92, angle: 180 }), ...s.els, brandLeft(kit, m, H * 0.08, 60 * u)];
    },
  },
  {
    id: 'p-claro', name: 'Claro y limpio', shots: 1, bg: 'papel',
    make(t) {
      const { W, H, u, kit, shots } = t;
      const m = W * 0.08;
      const s = stack(t, { x: m, top: H * 0.16, w: W - m * 2, size: 88, lines: 2 });
      return [brandLeft(kit, m, H * 0.085, 62 * u), ...s.els, shape({ x: W / 2, y: H * 0.77, w: W - m * 2, h: H * 0.6, radius: 0.1, fill: kit.color, a1: 0.16 }), phoneAt({ cx: W / 2, top: Math.max(s.end + H * 0.07, H * 0.5), w: W * 0.54, frame: 'light', shot: shots[0], role: 'shot0' })];
    },
  },
  {
    id: 'p-editorial', name: 'Editorial', shots: 0, bg: 'crema',
    make(t) {
      const { W, H, u, kit } = t;
      const m = W * 0.09;
      const s = stack(t, { x: m, bottom: H * 0.82, w: W - m * 2, size: 128, lines: 4, font: 'fraunces', weight: 600, maxH: H * 0.48 });
      return [deco({ deco: 'mancha', x: W * 0.78, y: H * 0.2, w: W * 0.7, h: W * 0.6, color: '#e4a672', strength: 0.85, seed: 8 }), ...s.els, deco({ deco: 'subrayado', x: m + 170 * u, y: H * 0.865, w: 340 * u, h: 46 * u, color: '#c2410c', strength: 0.6 }), brandLeft(kit, m, H * 0.93, 58 * u)];
    },
  },
];

const FAMILY = { 'play-phone': V, 'ig-story': V, 'play-feature': F, wide: F, 'ig-post': P, 'ig-square': P };
export const templatesFor = (format) => FAMILY[format.id] || V;

/**
 * Monta una página con una plantilla. `keep`: lo que se conserva de la página de
 * antes (textos, capturas y, si se pide, el fondo).
 */
export function buildPage(template, format, kit, { n = 0, keep, dark = true, keepBg = false } = {}) {
  const { w: W, h: H } = format;
  const base = kit.copy[n % kit.copy.length];
  const copy = { badge: base.badge, title: base.title, subtitle: base.subtitle, ...keep?.copy };
  const own = kit.shots.map((s) => otherShot(s.id, dark));
  const main = keep?.shots?.[0] || (base.shot ? otherShot(base.shot, dark) : own[0] || kit.icon);
  // La principal y detrás las siguientes de la lista, sin repetir.
  const at = Math.max(0, own.indexOf(main));
  const shots = [...new Set([main, ...own.slice(at + 1), ...own.slice(0, at)])].slice(0, 5).map((s, i) => keep?.shots?.[i] || s);
  while (shots.length < 5) shots.push(shots[0]);
  const els = template.make({ W, H, u: Math.min(W, H) / 1080, kit, copy, shots, n });
  return { id: newId(), template: template.id, bg: keepBg && keep?.bg ? keep.bg : bgOf(template.bg), els };
}

/** Lo que dice una página, para pasarlo a otra plantilla. */
export function contentOf(page) {
  const by = (role) => page.els.find((e) => e.role === role);
  const copy = {};
  for (const role of ['badge', 'title', 'subtitle']) if (by(role)) copy[role] = by(role).text;
  const shots = [];
  for (const el of page.els) {
    const m = /^shot(\d)$/.exec(el.role || '');
    if (m) shots[Number(m[1])] = el.shot;
  }
  return { copy, shots, bg: page.bg };
}
