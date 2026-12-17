// Estudio de gráficos: formas y adornos. Cada uno se dibuja centrado en (0, 0)
// dentro de su caja (w × h); el motor ya lo colocó y lo giró.

import { clamp, lineGradient, rgba, rr, turn } from './base.js';

export function paintShape(ctx, el, ink) {
  const { w, h } = el;
  const base = el.fill || ink.tone;
  ctx.save();
  let fill = el.a1 != null ? rgba(base, el.a1) : base;
  if (el.fill2) {
    // El degradado se calcula desde la esquina de la forma.
    ctx.translate(-w / 2, -h / 2);
    fill = lineGradient(ctx, w, h, [rgba(base, el.a1 ?? 1), rgba(el.fill2, el.a2 ?? 1)], el.angle ?? 180);
  }
  const cx = el.fill2 ? w / 2 : 0;
  const cy = el.fill2 ? h / 2 : 0;
  ctx.beginPath();
  if (el.shape === 'ellipse') ctx.ellipse(cx, cy, w / 2, h / 2, 0, 0, Math.PI * 2);
  else if (el.shape === 'triangle') {
    ctx.moveTo(cx, cy - h / 2);
    ctx.lineTo(cx + w / 2, cy + h / 2);
    ctx.lineTo(cx - w / 2, cy + h / 2);
    ctx.closePath();
  } else ctx.roundRect(cx - w / 2, cy - h / 2, w, h, clamp((el.radius ?? 0) * Math.min(w, h), 0, Math.min(w, h) / 2));
  if (el.shadow) {
    const k = turn(ctx);
    ctx.shadowColor = 'rgba(0, 8, 18, 0.35)';
    ctx.shadowBlur = 40 * k;
    ctx.shadowOffsetY = 14 * k;
  }
  if (!el.outline) {
    ctx.fillStyle = fill;
    ctx.fill();
  }
  ctx.shadowColor = 'transparent';
  if (el.stroke) {
    ctx.lineWidth = el.stroke;
    ctx.strokeStyle = el.strokeColor || base;
    ctx.stroke();
  }
  ctx.restore();
}

export const DECOS = [
  { id: 'resplandor', name: 'Resplandor' },
  { id: 'disco', name: 'Disco' },
  { id: 'anillos', name: 'Anillos' },
  { id: 'puntos', name: 'Puntos' },
  { id: 'rejilla', name: 'Rejilla' },
  { id: 'franjas', name: 'Franjas' },
  { id: 'ondas', name: 'Ondas' },
  { id: 'rayos', name: 'Rayos' },
  { id: 'mancha', name: 'Mancha' },
  { id: 'arcos', name: 'Arcos' },
  { id: 'cruces', name: 'Cruces' },
  { id: 'destellos', name: 'Destellos' },
  { id: 'bokeh', name: 'Luces' },
  { id: 'topografia', name: 'Curvas' },
  { id: 'confeti', name: 'Confeti' },
  { id: 'marco', name: 'Marco' },
  { id: 'subrayado', name: 'Subrayado', wide: true },
  { id: 'flecha', name: 'Flecha', wide: true },
  { id: 'comillas', name: 'Comillas', wide: true },
  { id: 'cinta', name: 'Cinta', wide: true },
];

/** Azar que siempre sale igual con la misma semilla: así el adorno no cambia al exportar. */
const seeded = (n) => {
  let s = n;
  return () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;
};

const DRAW = {
  resplandor(ctx, { w, h }, c, k) {
    ctx.scale(1, h / w);
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, w / 2);
    g.addColorStop(0, rgba(c, k));
    g.addColorStop(0.5, rgba(c, k * 0.32));
    g.addColorStop(1, rgba(c, 0));
    ctx.fillStyle = g;
    ctx.fillRect(-w / 2, -w / 2, w, w);
  },
  disco(ctx, { w, h }, c, k) {
    const g = ctx.createLinearGradient(0, -h / 2, 0, h / 2);
    g.addColorStop(0, rgba(c, k * 0.5));
    g.addColorStop(1, rgba(c, k * 0.06));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.ellipse(0, 0, w / 2, h / 2, 0, 0, Math.PI * 2);
    ctx.fill();
  },
  anillos(ctx, { w, h }, c, k, u) {
    ctx.lineWidth = Math.max(1, u * 0.004);
    for (let i = 1; i <= 7; i++) {
      ctx.strokeStyle = rgba(c, k * 0.75 * (1.06 - i / 8));
      ctx.beginPath();
      ctx.ellipse(0, 0, (w / 14) * i, (h / 14) * i, 0, 0, Math.PI * 2);
      ctx.stroke();
    }
  },
  puntos(ctx, { w, h }, c, k, u) {
    const step = u * 0.055;
    for (let y = -h / 2 + step / 2; y < h / 2; y += step) {
      for (let x = -w / 2 + step / 2; x < w / 2; x += step) {
        const d = Math.hypot(x / (w / 2), y / (h / 2));
        ctx.fillStyle = rgba(c, k * clamp(1.15 - d, 0, 1));
        ctx.beginPath();
        ctx.arc(x, y, step * 0.1, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  },
  rejilla(ctx, { w, h }, c, k, u) {
    const step = u * 0.09;
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, Math.max(w, h) * 0.55);
    g.addColorStop(0, rgba(c, k * 0.6));
    g.addColorStop(1, rgba(c, 0));
    ctx.strokeStyle = g;
    ctx.lineWidth = Math.max(1, u * 0.0018);
    ctx.beginPath();
    for (let x = -Math.floor(w / 2 / step) * step; x <= w / 2; x += step) {
      ctx.moveTo(x, -h / 2);
      ctx.lineTo(x, h / 2);
    }
    for (let y = -Math.floor(h / 2 / step) * step; y <= h / 2; y += step) {
      ctx.moveTo(-w / 2, y);
      ctx.lineTo(w / 2, y);
    }
    ctx.stroke();
  },
  franjas(ctx, { w, h }, c, k, u) {
    rr(ctx, -w / 2, -h / 2, w, h, 0);
    ctx.clip();
    ctx.rotate((-24 * Math.PI) / 180);
    for (const [at, size, f] of [[-0.62, 0.2, 0.5], [-0.3, 0.34, 1], [0.16, 0.12, 0.7], [0.4, 0.26, 0.4]]) {
      ctx.fillStyle = rgba(c, k * 0.16 * f);
      ctx.fillRect(-w * 2, at * u, w * 4, size * u);
    }
  },
  ondas(ctx, { w, h }, c, k, u) {
    ctx.lineWidth = Math.max(1.5, u * 0.006);
    for (let i = 0; i < 6; i++) {
      ctx.strokeStyle = rgba(c, k * (1 - i / 7));
      ctx.beginPath();
      const y0 = -h / 2 + (h / 6) * (i + 0.5);
      for (let s = 0; s <= 60; s++) {
        const x = -w / 2 + (w / 60) * s;
        const y = y0 + Math.sin((s / 60) * Math.PI * 3 + i * 0.7) * h * 0.06;
        if (s) ctx.lineTo(x, y);
        else ctx.moveTo(x, y);
      }
      ctx.stroke();
    }
  },
  rayos(ctx, { w, h }, c, k) {
    const R = Math.hypot(w, h) / 2;
    const g = ctx.createRadialGradient(0, 0, 0, 0, 0, Math.min(w, h) / 2);
    g.addColorStop(0, rgba(c, k * 0.45));
    g.addColorStop(1, rgba(c, 0));
    ctx.fillStyle = g;
    for (let i = 0; i < 24; i += 2) {
      const a = (i / 24) * Math.PI * 2;
      const b = ((i + 1) / 24) * Math.PI * 2;
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(Math.cos(a) * R, Math.sin(a) * R);
      ctx.lineTo(Math.cos(b) * R, Math.sin(b) * R);
      ctx.closePath();
      ctx.fill();
    }
  },
  mancha(ctx, { w, h }, c, k, u, rnd) {
    const n = 8;
    const pts = Array.from({ length: n }, (_, i) => {
      const a = (i / n) * Math.PI * 2;
      const f = 0.72 + rnd() * 0.28;
      return [Math.cos(a) * (w / 2) * f, Math.sin(a) * (h / 2) * f];
    });
    const mid = (p, q) => [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
    ctx.beginPath();
    ctx.moveTo(...mid(pts[n - 1], pts[0]));
    pts.forEach((p, i) => ctx.quadraticCurveTo(...p, ...mid(p, pts[(i + 1) % n])));
    ctx.closePath();
    ctx.fillStyle = rgba(c, k);
    ctx.fill();
  },
  arcos(ctx, { w, h }, c, k, u) {
    ctx.lineWidth = u * 0.045;
    for (let i = 0; i < 4; i++) {
      ctx.strokeStyle = rgba(c, k * (1 - i * 0.2));
      ctx.beginPath();
      ctx.ellipse(0, h / 2, (w / 2) * (1 - i * 0.22) - ctx.lineWidth / 2, h * (1 - i * 0.22) - ctx.lineWidth / 2, 0, Math.PI, 0);
      ctx.stroke();
    }
  },
  cruces(ctx, { w, h }, c, k, u) {
    const step = u * 0.16;
    const s = step * 0.13;
    ctx.lineWidth = Math.max(1.5, u * 0.007);
    ctx.strokeStyle = rgba(c, k);
    ctx.beginPath();
    for (let y = -h / 2 + step / 2; y < h / 2; y += step) {
      for (let x = -w / 2 + step / 2; x < w / 2; x += step) {
        ctx.moveTo(x - s, y);
        ctx.lineTo(x + s, y);
        ctx.moveTo(x, y - s);
        ctx.lineTo(x, y + s);
      }
    }
    ctx.stroke();
  },
  destellos(ctx, { w, h }, c, k, u, rnd) {
    for (let i = 0; i < 7; i++) {
      const x = (rnd() - 0.5) * w * 0.9;
      const y = (rnd() - 0.5) * h * 0.9;
      const s = u * (0.03 + rnd() * 0.07);
      ctx.fillStyle = rgba(c, k * (0.5 + rnd() * 0.5));
      ctx.beginPath();
      ctx.moveTo(x, y - s);
      ctx.quadraticCurveTo(x, y, x + s, y);
      ctx.quadraticCurveTo(x, y, x, y + s);
      ctx.quadraticCurveTo(x, y, x - s, y);
      ctx.quadraticCurveTo(x, y, x, y - s);
      ctx.fill();
    }
  },
  bokeh(ctx, { w, h }, c, k, u, rnd) {
    for (let i = 0; i < 16; i++) {
      const x = (rnd() - 0.5) * w;
      const y = (rnd() - 0.5) * h;
      const r = u * (0.02 + rnd() * 0.09);
      const g = ctx.createRadialGradient(x, y, r * 0.2, x, y, r);
      g.addColorStop(0, rgba(c, k * 0.35));
      g.addColorStop(0.85, rgba(c, k * 0.22));
      g.addColorStop(1, rgba(c, 0));
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fill();
    }
  },
  topografia(ctx, { w, h }, c, k, u) {
    ctx.lineWidth = Math.max(1, u * 0.003);
    for (let i = 1; i <= 9; i++) {
      ctx.strokeStyle = rgba(c, k * 0.8 * (1.05 - i / 10));
      ctx.beginPath();
      for (let a = 0; a <= 72; a++) {
        const t = (a / 72) * Math.PI * 2;
        const f = (i / 9) * (1 + 0.13 * Math.sin(t * 3 + i * 0.35) + 0.07 * Math.cos(t * 5 - i * 0.5)) * 0.84;
        const x = Math.cos(t) * (w / 2) * f;
        const y = Math.sin(t) * (h / 2) * f;
        if (a) ctx.lineTo(x, y);
        else ctx.moveTo(x, y);
      }
      ctx.closePath();
      ctx.stroke();
    }
  },
  confeti(ctx, { w, h }, c, k, u, rnd) {
    const colors = [c, '#fbbf24', '#f472b6', '#60a5fa'];
    for (let i = 0; i < 46; i++) {
      ctx.save();
      ctx.translate((rnd() - 0.5) * w, (rnd() - 0.5) * h);
      ctx.rotate(rnd() * Math.PI);
      ctx.fillStyle = rgba(colors[i % 4], k + 0.3);
      const s = u * (0.012 + rnd() * 0.014);
      if (i % 3) ctx.fillRect(-s, -s / 2.6, s * 2, s / 1.3);
      else {
        ctx.beginPath();
        ctx.arc(0, 0, s * 0.7, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }
  },
  marco(ctx, { w, h }, c, k, u) {
    const lw = Math.max(2, u * 0.008);
    ctx.lineWidth = lw;
    ctx.strokeStyle = rgba(c, k);
    rr(ctx, -w / 2 + lw, -h / 2 + lw, w - lw * 2, h - lw * 2, u * 0.06);
    ctx.stroke();
  },
  subrayado(ctx, { w, h }, c, k) {
    ctx.lineWidth = h * 0.28;
    ctx.strokeStyle = rgba(c, k + 0.35);
    ctx.beginPath();
    ctx.moveTo(-w / 2 + h * 0.2, h * 0.12);
    ctx.bezierCurveTo(-w * 0.2, -h * 0.35, w * 0.12, h * 0.4, w / 2 - h * 0.2, -h * 0.12);
    ctx.stroke();
  },
  flecha(ctx, { w, h }, c, k, u) {
    ctx.lineWidth = u * 0.09;
    ctx.strokeStyle = rgba(c, k + 0.35);
    ctx.beginPath();
    ctx.moveTo(-w / 2 + u * 0.08, h * 0.3);
    ctx.quadraticCurveTo(-w * 0.05, -h * 0.6, w / 2 - u * 0.14, h * 0.1);
    ctx.moveTo(w / 2 - u * 0.42, h * 0.12);
    ctx.lineTo(w / 2 - u * 0.12, h * 0.14);
    ctx.lineTo(w / 2 - u * 0.1, -h * 0.2);
    ctx.stroke();
  },
  comillas(ctx, { h }, c, k) {
    ctx.fillStyle = rgba(c, k + 0.2);
    ctx.font = `400 ${h * 1.9}px 'Anton', sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'alphabetic';
    ctx.fillText('“', 0, h * 1.18);
  },
  cinta(ctx, { w, h }, c, k) {
    ctx.fillStyle = rgba(c, k + 0.3);
    ctx.beginPath();
    ctx.moveTo(-w / 2, -h / 2);
    ctx.lineTo(w / 2, -h / 2);
    ctx.lineTo(w / 2 - h * 0.45, 0);
    ctx.lineTo(w / 2, h / 2);
    ctx.lineTo(-w / 2, h / 2);
    ctx.closePath();
    ctx.fill();
  },
};

export function paintDeco(ctx, el, ink) {
  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  DRAW[el.deco]?.(ctx, el, el.color || ink.tone, el.strength ?? 0.5, Math.min(el.w, el.h), seeded(el.seed || 11));
  ctx.restore();
}
