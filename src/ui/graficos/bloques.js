// Estudio de gráficos: bloques de texto ya compuestos, para añadir a cualquier
// página. Cada uno devuelve sus piezas repartidas alrededor del centro (0, 0);
// `placeBlock` las lleva al sitio y al tamaño de la página.

import { PIECES, newId } from './plantillas.js';
import { brandWidth, chipSize, layoutText } from './motor.js';

const { text, chip, shape, deco } = PIECES;
const ANTON = { font: 'anton', weight: 400, upper: true, lh: 1.12, tracking: 0.004 };

/** Apila piezas en vertical, centradas en 0. Cada una: [pieza, separación con la anterior]. */
function column(rows) {
  const heights = rows.map(([el]) => (el.type === 'text' ? layoutText(el).h : el.type === 'chip' ? chipSize(el).h : el.h));
  const total = heights.reduce((s, h, i) => s + h + (i ? rows[i][1] || 0 : 0), 0);
  let y = -total / 2;
  return rows.map(([el, gap = 0], i) => {
    y += (i ? gap : 0) + heights[i] / 2;
    const out = { ...el, x: el.x ?? 0, y };
    y += heights[i] / 2;
    return out;
  });
}
const left = (el, w = 860) => ({ ...el, x: -w / 2 + (el.type === 'chip' ? chipSize(el).w : el.type === 'brand' ? brandWidth(el) : el.w) / 2 });

export const BLOCKS = [
  { id: 'titular', name: 'Titular y frase', make: ({ copy }) => column([[text({ text: copy.title, size: 92, w: 860, align: 'center' })], [text({ text: copy.subtitle, size: 42, weight: 400, w: 800, align: 'center', lh: 1.3, role: 'subtitle' }), 26]]) },
  { id: 'etiqueta', name: 'Etiqueta y titular', make: ({ copy }) => column([[left(chip({ text: copy.badge, size: 32 }))], [text({ text: copy.title, size: 92, w: 860 }), 30]]) },
  { id: 'cartel', name: 'Cartel', make: ({ copy }) => column([[text({ text: copy.title, size: 170, w: 900, align: 'center', ...ANTON })]]) },
  { id: 'cifra', name: 'Cifra', make: ({ kit }) => column([[text({ text: kit.number[0], size: 360, w: 860, align: 'center', font: 'anton', weight: 400, lh: 1, tracking: 0 })], [text({ text: kit.number[1], size: 48, weight: 600, w: 760, align: 'center' }), 10]]) },
  {
    id: 'ventajas', name: 'Lista de ventajas',
    make: ({ kit }) => kit.features.slice(0, 4).flatMap((f, i) => {
      const y = (i - 1.5) * 110;
      return [shape({ shape: 'ellipse', x: -390, y, w: 60, h: 60, fill: kit.color }), text({ text: String(i + 1), font: 'anton', weight: 400, size: 34, w: 60, align: 'center', tracking: 0, color: '#06131d', x: -390, y }), text({ text: f, size: 46, weight: 600, w: 740, x: 40, y })];
    }),
  },
  { id: 'frase', name: 'Testimonio', make: ({ kit }) => [deco({ deco: 'comillas', x: -340, y: -270, w: 150, h: 110, color: kit.color, strength: 0.8 }), ...column([[text({ text: kit.quote[0], font: 'fraunces', weight: 600, size: 70, lh: 1.2, tracking: -0.015, w: 840 })], [text({ text: kit.quote[1], size: 34, weight: 500, w: 840, role: 'subtitle' }), 34]])] },
  { id: 'accion', name: 'Llamada a la acción', make: ({ copy }) => column([[text({ text: copy.title, size: 80, w: 820, align: 'center' })], [chip({ look: 'boton', text: 'Descárgala gratis', size: 38, fill: '#ffffff' }), 44]]) },
  { id: 'fichas', name: 'Fichas de datos', make: ({ kit }) => kit.fichas.slice(0, 3).map((f, i) => chip({ look: 'ficha', ...f, size: 46, x: [-250, 230, -120][i], y: [-150, 10, 170][i], rot: [-4, 4, 3][i] })) },
  { id: 'manuscrito', name: 'Nota a mano', make: ({ copy, kit }) => column([[text({ text: copy.subtitle, font: 'caveat', weight: 700, size: 110, lh: 1, w: 780, align: 'center', tracking: 0 })], [deco({ deco: 'subrayado', w: 420, h: 46, color: kit.color, strength: 0.6 }), 14]]) },
  {
    id: 'antes', name: 'Antes y después',
    make: ({ kit }) => [
      shape({ x: -230, y: 0, w: 420, h: 420, radius: 0.12, fill: '#ffffff', a1: 0.08 }), shape({ x: 230, y: 0, w: 420, h: 420, radius: 0.12, fill: kit.color, a1: 0.9 }),
      text({ text: 'Antes', size: 34, weight: 600, w: 340, x: -230, y: -150, role: 'subtitle' }), text({ text: 'Ahora', size: 34, weight: 600, w: 340, x: 230, y: -150, color: '#06131d' }),
      text({ text: 'Escribe cómo era', size: 52, w: 340, x: -230, y: 20 }), text({ text: 'Escribe cómo es', size: 52, w: 340, x: 230, y: 20, color: '#06131d' }),
    ],
  },
  { id: 'fecha', name: 'Fecha o evento', make: ({ kit }) => [shape({ x: -300, y: 0, w: 230, h: 250, radius: 0.16, fill: kit.color }), text({ text: '18', font: 'anton', weight: 400, size: 130, lh: 1, tracking: 0, w: 230, align: 'center', color: '#06131d', x: -300, y: -20 }), text({ text: 'DIC', size: 34, weight: 700, w: 230, align: 'center', color: '#06131d', tracking: 0.08, x: -300, y: 82 }), text({ text: 'Nombre del evento', size: 60, w: 560, x: 130, y: -30 }), text({ text: 'Hora y lugar', size: 38, weight: 400, w: 560, x: 130, y: 60, role: 'subtitle' })] },
  { id: 'firma', name: 'Marca y enlace', make: ({ kit }) => column([[{ id: newId(), type: 'brand', src: kit.icon, fit: kit.iconFit, fill: kit.iconFill, text: kit.app.name, weight: 600, w: 10, h: 84 }], [text({ text: 'schwarckdev.com', size: 36, weight: 500, w: 700, align: 'center', role: 'subtitle' }), 28]]) },
];

/** Las piezas de un bloque, ya en la página. Dentro de un bloque los papeles no cuentan. */
export function placeBlock(block, format, kit, n = 0, k = Math.min(format.w, format.h) / 1080) {
  return block.make({ kit, copy: kit.copy[n % kit.copy.length] }).map((el) => {
    const out = { ...el, x: format.w / 2 + el.x * k, y: format.h / 2 + el.y * k };
    for (const p of ['w', 'h', 'size']) if (out[p]) out[p] *= k;
    if (out.role !== 'subtitle') delete out.role;
    return out;
  });
}
