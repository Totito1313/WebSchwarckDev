// Estudio de gráficos: formatos, letras, fondos y utilidades de color y dibujo.

export const FORMATS = [
  { id: 'play-phone', name: 'Captura de teléfono', group: 'Google Play', w: 1080, h: 1920, max: 8, file: 'captura' },
  { id: 'play-feature', name: 'Gráfico de funciones', group: 'Google Play', w: 1024, h: 500, max: 1, file: 'grafico-de-funciones' },
  { id: 'ig-post', name: 'Publicación 4:5', group: 'Instagram', w: 1080, h: 1350, max: 10, file: 'publicacion' },
  { id: 'ig-square', name: 'Publicación cuadrada', group: 'Instagram', w: 1080, h: 1080, max: 10, file: 'cuadrada' },
  { id: 'ig-story', name: 'Historia o portada de reel', group: 'Instagram', w: 1080, h: 1920, max: 10, file: 'historia' },
  { id: 'wide', name: 'Portada horizontal 16:9', group: 'Otros', w: 1600, h: 900, max: 10, file: 'portada' },
];

export const SHOT_RATIO = 2992 / 1344; // alto entre ancho de una captura del teléfono

export const FONTS = [
  { id: 'inter', name: 'Inter', css: "'Inter', sans-serif", weights: [400, 500, 600, 700, 800], g: 'Inter:wght@400;500;600;700;800' },
  { id: 'anton', name: 'Anton', css: "'Anton', sans-serif", weights: [400], g: 'Anton' },
  { id: 'dm', name: 'DM Sans', css: "'DM Sans', sans-serif", weights: [400, 500, 700], g: 'DM+Sans:wght@400;500;700' },
  { id: 'sora', name: 'Sora', css: "'Sora', sans-serif", weights: [400, 600, 800], g: 'Sora:wght@400;600;800' },
  { id: 'archivo', name: 'Archivo Black', css: "'Archivo Black', sans-serif", weights: [400], g: 'Archivo+Black' },
  { id: 'bebas', name: 'Bebas Neue', css: "'Bebas Neue', sans-serif", weights: [400], g: 'Bebas+Neue' },
  { id: 'playfair', name: 'Playfair Display', css: "'Playfair Display', serif", weights: [400, 600, 800], g: 'Playfair+Display:wght@400;600;800' },
  { id: 'fraunces', name: 'Fraunces', css: "'Fraunces', serif", weights: [400, 600, 800], g: 'Fraunces:wght@400;600;800' },
  { id: 'caveat', name: 'Caveat', css: "'Caveat', cursive", weights: [500, 700], g: 'Caveat:wght@500;700' },
  { id: 'mono', name: 'JetBrains Mono', css: "'JetBrains Mono', monospace", weights: [400, 500, 700], g: 'JetBrains+Mono:wght@400;500;700' },
];
export const fontOf = (id) => FONTS.find((f) => f.id === id) || FONTS[0];
/** El grosor más parecido de los que tiene esa letra. */
export const weightOf = (font, weight = 600) => fontOf(font).weights.reduce((best, w) => (Math.abs(w - weight) < Math.abs(best - weight) ? w : best));

// ── Colores ──

export const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
export function hexToRgb(hex) {
  const h = String(hex || '#000000').replace('#', '');
  const full = h.length === 3 ? [...h].map((c) => c + c).join('') : h.padEnd(6, '0');
  return [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) || 0);
}
export const rgba = (hex, a) => `rgba(${hexToRgb(hex).join(', ')}, ${clamp(a, 0, 1)})`;
export function luminance(hex) {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// ── Fondos ──
// stops: los colores del degradado, con su ángulo como en CSS; blobs: manchas
// [color, x, y, radio, fuerza] en fracciones de la página.

const bg = (id, name, stops, angle = 180, blobs) => ({ id, name, stops, angle, blobs });
export const BACKGROUNDS = [
  bg('estudio', 'Estudio', ['#071a1c', '#05080a'], 165, [['#14b8a6', 0.82, 0.12, 0.55], ['#0284c7', 0.05, 0.85, 0.6]]),
  bg('aurora', 'Aurora', ['#06131d', '#0b0d10'], 180, [['#0e7f9a', 0.12, 0.34, 0.62], ['#2a54c9', 0.92, 0.5, 0.58], ['#00d5f0', 0.5, 1.02, 0.42]]),
  bg('noche', 'Noche', ['#0a2638', '#0b0d10']),
  bg('abismo', 'Abismo', ['#05070d', '#0a1030'], 160, [['#1d4ed8', 0.8, 0.9, 0.55]]),
  bg('tinta', 'Tinta', ['#0b0d10', '#0b0d10']),
  bg('carbon', 'Carbón', ['#262a31', '#131519']),
  bg('grafito', 'Grafito', ['#17171a', '#000000'], 200, [['#3a3a42', 0.2, 0.05, 0.6]]),
  bg('violeta', 'Violeta', ['#1a0b2e', '#090512'], 170, [['#9333ea', 0.85, 0.2, 0.55], ['#2563eb', 0.1, 0.8, 0.5]]),
  bg('brasa', 'Brasa', ['#1c0a05', '#0a0504'], 170, [['#f97316', 0.85, 0.15, 0.5], ['#e11d48', 0.1, 0.9, 0.5]]),
  bg('bosque', 'Bosque', ['#06170f', '#040806'], 170, [['#22c55e', 0.15, 0.15, 0.5], ['#0d9488', 0.9, 0.85, 0.5]]),
  bg('oro', 'Oro', ['#1a1305', '#090704'], 170, [['#eab308', 0.8, 0.12, 0.45], ['#b45309', 0.15, 0.9, 0.5]]),
  bg('marca', 'Marca', ['#0071bc', '#00c2e0'], 135),
  bg('oceano', 'Océano', ['#0b3a66', '#0a8fb0'], 160),
  bg('turquesa', 'Turquesa', ['#0d9488', '#5eead4'], 145),
  bg('electrico', 'Eléctrico', ['#1d4ed8', '#7c3aed'], 140),
  bg('magenta', 'Magenta', ['#be185d', '#7c3aed'], 145),
  bg('coral', 'Coral', ['#fb7185', '#f97316'], 150),
  bg('lima', 'Lima', ['#65a30d', '#bef264'], 150),
  bg('cielo', 'Cielo', ['#cfe9f8', '#fff8ec']),
  bg('nube', 'Nube', ['#eef4f9', '#dbe8f0']),
  bg('papel', 'Papel', ['#ffffff', '#f1f3f5']),
  bg('crema', 'Crema', ['#fbf3e4', '#f2e3c9'], 165),
  bg('menta', 'Menta', ['#d9f6e5', '#f6fbe9'], 165),
  bg('atardecer', 'Atardecer', ['#ffdcc6', '#e9defe'], 150),
  bg('cian', 'Cian', ['#7fe3f2', '#d8fbf4'], 160),
  bg('rosa', 'Rosa', ['#ffe1ec', '#fff5f0'], 160),
  bg('lavanda', 'Lavanda', ['#e6e4ff', '#f7f2ff'], 160),
  bg('perla', 'Perla', ['#f7f8fa', '#e9ecf2'], 170, [['#a5d8ff', 0.1, 0.1, 0.5], ['#ffd6e7', 0.95, 0.9, 0.5]]),
];
export const backgroundOf = (b) => {
  if (b?.kind === 'propio') return { stops: b.stops?.length ? b.stops : ['#0a2638', '#0b0d10'], angle: b.angle ?? 180 };
  return BACKGROUNDS.find((x) => x.id === b?.id) || BACKGROUNDS[0];
};
/** El mismo fondo en CSS, para las muestras del panel. */
export const backgroundCss = ({ stops, angle = 180, blobs = [] }) =>
  [...blobs.map(([c, x, y, r, k = 0.55]) => `radial-gradient(circle at ${x * 100}% ${y * 100}%, ${rgba(c, k)}, transparent ${r * 100}%)`), `linear-gradient(${angle}deg, ${stops.length > 1 ? stops.join(', ') : `${stops[0]}, ${stops[0]}`})`].join(', ');

/** ¿Lo escrito sobre esta página va claro u oscuro? */
export function inkOf(page) {
  const b = page.bg || {};
  if (b.ink === 'light' || b.ink === 'dark') return b.ink;
  if (b.kind === 'imagen') return luminance(b.dimColor || '#000000') > 0.5 ? 'dark' : 'light';
  return lightOf(b) > 0.4 ? 'dark' : 'light';
}
/** Cuánta luz tiene el fondo, de 0 (negro) a 1 (blanco). */
const lightOf = (b) => {
  if (b?.kind === 'imagen') return 0;
  const { stops } = backgroundOf(b);
  return stops.reduce((s, c) => s + luminance(c), 0) / stops.length;
};
/** Los colores de lo escrito sobre esta página. En los fondos vivos el gris no se lee: ahí el subtítulo va del color del titular. */
export function paletteOf(page) {
  const kind = inkOf(page);
  const light = lightOf(page.bg);
  const vivid = kind === 'dark' ? light < 0.72 : light > 0.08;
  return vivid ? { ...INKS[kind], sub: kind === 'dark' ? '#1f2d33' : '#e6f1f7' } : INKS[kind];
}
export const INKS = {
  dark: { title: '#12161b', sub: '#55606b', soft: 'rgba(18, 22, 27, 0.08)', card: '#ffffff', cardText: '#12161b', cardSub: '#66707a', tone: '#0071bc' },
  light: { title: '#f7fafc', sub: '#b4c0ca', soft: 'rgba(255, 255, 255, 0.14)', card: '#191e25', cardText: '#f7fafc', cardSub: '#9aa5b0', tone: '#ffffff' },
};

// ── Dibujo ──

export function rr(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, clamp(r, 0, Math.min(Math.abs(w), Math.abs(h)) / 2));
}
/** La escala real del lienzo ahora mismo (las sombras no la siguen solas). */
export function turn(ctx) {
  const { a, b } = ctx.getTransform();
  return Math.hypot(a, b) || 1;
}
export function lineGradient(ctx, W, H, stops, angle) {
  const a = ((angle ?? 180) * Math.PI) / 180;
  const dx = Math.sin(a);
  const dy = -Math.cos(a);
  const len = Math.abs(W * dx) + Math.abs(H * dy);
  const g = ctx.createLinearGradient(W / 2 - (dx * len) / 2, H / 2 - (dy * len) / 2, W / 2 + (dx * len) / 2, H / 2 + (dy * len) / 2);
  stops.forEach((c, i) => g.addColorStop(stops.length === 1 ? 0 : i / (stops.length - 1), c));
  return g;
}
